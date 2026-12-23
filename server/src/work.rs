//! Assignments, and the programs students hand in.

use crate::app::App;
use crate::auth::User;
use crate::classes::{minutes_for, must_teach, teaches, tidy};
use crate::db::{name, now};
use crate::error::Error;
use axum::extract::{Path, State};
use axum::Json;
use lowstack_engine::grade::{grade, Exercise, Report};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

pub const LONGEST: usize = 40_000;
const MOST_CHECKS: usize = 30;
const MOST_ASSIGNMENTS: usize = 200;

#[derive(Deserialize)]
pub struct NewAssignment {
    title: String,
    text: String,
    start: String,
    exercise: Exercise,
    /// Which checks are counted but not shown.
    #[serde(default)]
    hidden: Vec<usize>,
    due: Option<i64>,
}

pub async fn create(
    State(app): State<App>,
    user: User,
    Path(class): Path<String>,
    Json(j): Json<NewAssignment>,
) -> Result<Json<Value>, Error> {
    app.limiter.take(format!("assignment {}", user.id), 60, 10)?;
    let title = tidy(&j.title, 160, "title")?;
    let text = tidy(&j.text, 20_000, "description")?;
    if j.start.len() > LONGEST {
        return Err(Error::bad("The first version of the program is too long."));
    }
    let checks = j.exercise.checks.len();
    if checks == 0 || checks > MOST_CHECKS {
        return Err(Error::bad(format!("An assignment needs between 1 and {MOST_CHECKS} checks.")));
    }
    if j.exercise.checks.iter().any(|c| c.name.trim().is_empty()) {
        return Err(Error::bad("Every check needs a name, so that students know what it wants."));
    }
    let hidden: Vec<usize> = j.hidden.into_iter().filter(|h| *h < checks).collect::<HashSet<_>>().into_iter().collect();
    if hidden.len() == checks {
        return Err(Error::bad("At least one check has to be visible."));
    }
    let id = name(12)?;
    let answer = json!({ "id": id });
    let (exercise, hidden) = (serde_json::to_string(&j.exercise)?, serde_json::to_string(&hidden)?);
    app.db
        .call(move |c| {
            must_teach(c, &class, user.id)?;
            let there: i64 = c.query_row("SELECT count(*) FROM assignments WHERE class = ?", [&class], |r| r.get(0))?;
            if there >= MOST_ASSIGNMENTS as i64 {
                return Err(Error::Conflict(format!("A class can have {MOST_ASSIGNMENTS} assignments and no more.")));
            }
            c.execute(
                "INSERT INTO assignments VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![id, class, title, text, j.start, exercise, hidden, j.due, now()],
            )?;
            Ok(())
        })
        .await?;
    Ok(Json(answer))
}

/// An assignment as the database keeps it.
pub struct Assignment {
    pub class: String,
    pub title: String,
    pub text: String,
    pub start: String,
    pub exercise: Exercise,
    pub hidden: Vec<usize>,
    pub due: Option<i64>,
}

pub fn assignment(c: &Connection, id: &str) -> Result<Assignment, Error> {
    let (class, title, text, start, exercise, hidden, due) = c.query_row(
        "SELECT class, title, text, start, exercise, hidden, due FROM assignments WHERE id = ?",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?, r.get(6)?)),
    )?;
    Ok(Assignment {
        class,
        title,
        text,
        start,
        exercise: serde_json::from_str(&exercise)?,
        hidden: serde_json::from_str(&hidden)?,
        due,
    })
}

/// What a student may know: the checks that are shown, in their order, and how many of the others passed.
fn cover(mut report: Report, hidden: &[usize]) -> Value {
    let mut unseen = 0;
    let mut n = 0;
    report.results.retain(|r| {
        let covered = hidden.contains(&n);
        unseen += usize::from(covered && r.passed);
        n += 1;
        !covered
    });
    let mut out = json!(report);
    out["hiddenPassed"] = unseen.into();
    out
}

pub async fn show(State(app): State<App>, user: User, Path(id): Path<String>) -> Result<Json<Value>, Error> {
    app.db
        .call(move |c| {
            let a = assignment(c, &id)?;
            let teacher = teaches(c, &a.class, user.id)?;
            let class: String = c.query_row("SELECT name FROM classes WHERE id = ?", [&a.class], |r| r.get(0))?;
            let mut check: Option<(String, u32, u32, bool)> = c
                .query_row("SELECT code, minutes, questions, open FROM checks WHERE assignment = ?", [&id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })
                .optional()?;
            if let (false, Some(k)) = (teacher, &mut check) {
                k.1 = minutes_for(c, &a.class, user.id, k.1)?;
            }
            let mut exercise = a.exercise.clone();
            if !teacher {
                let mut n = 0;
                exercise.checks.retain(|_| {
                    n += 1;
                    !a.hidden.contains(&(n - 1))
                });
            }
            let mine: Option<(String, String, i64)> = c
                .query_row("SELECT source, report, made FROM submissions WHERE assignment = ? AND user = ? ORDER BY id DESC LIMIT 1", params![id, user.id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .optional()?;
            let mine = match mine {
                Some((source, report, made)) => {
                    let report: Report = serde_json::from_str(&report)?;
                    let report = if teacher { json!(report) } else { cover(report, &a.hidden) };
                    json!({ "source": source, "report": report, "made": made })
                }
                None => Value::Null,
            };
            let sat: Option<(String, Option<i64>)> = c
                .query_row("SELECT id, done FROM sittings WHERE assignment = ? AND user = ?", params![id, user.id], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let mut out = json!({
                "id": id, "class": { "id": a.class, "name": class }, "teaches": teacher, "title": a.title, "text": a.text,
                "start": a.start, "exercise": exercise, "hiddenChecks": a.hidden.len(), "due": a.due, "mine": mine,
                "check": check.as_ref().map(|k| json!({ "minutes": k.1, "questions": k.2, "open": k.3 })),
                "sitting": sat.map(|(id, done)| json!({ "id": id, "done": done.is_some() })),
            });
            if teacher {
                out["hidden"] = json!(a.hidden);
                if let Some((code, _, _, true)) = check {
                    out["check"]["code"] = code.into();
                    out["check"]["longer"] = c
                        .query_row("SELECT count(*) FROM members WHERE class = ? AND extra > 0", [&a.class], |r| r.get::<_, i64>(0))?
                        .into();
                }
                out["students"] = crate::reports::students(c, &id, &a.class)?.into();
                out["ideas"] = crate::reports::ideas(c, &id)?.into();
            }
            Ok(Json(out))
        })
        .await
}

#[derive(Deserialize)]
pub struct Change {
    title: String,
    text: String,
    due: Option<i64>,
}

/// New words, or another date. The checks stay as they are, because programs have been graded with them.
pub async fn change(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
    Json(j): Json<Change>,
) -> Result<Json<Value>, Error> {
    let (title, text) = (tidy(&j.title, 160, "title")?, tidy(&j.text, 20_000, "description")?);
    app.db
        .call(move |c| {
            must_teach(c, &assignment(c, &id)?.class, user.id)?;
            c.execute(
                "UPDATE assignments SET title = ?, text = ?, due = ? WHERE id = ?",
                params![title, text, j.due, id],
            )?;
            Ok(Json(json!({})))
        })
        .await
}

#[derive(Deserialize)]
pub struct Copy {
    from: String,
}

/// Takes over the assignments of another class, for a new term. Their dates stay behind.
pub async fn copy(
    State(app): State<App>,
    user: User,
    Path(class): Path<String>,
    Json(j): Json<Copy>,
) -> Result<Json<Value>, Error> {
    app.limiter.take(format!("copy {}", user.id), 10, 2)?;
    app.db
        .call(move |c| {
            must_teach(c, &class, user.id)?;
            must_teach(c, &j.from, user.id)?;
            let t = c.transaction()?;
            let all = |class: &str| -> rusqlite::Result<Vec<String>> {
                let mut q = t.prepare_cached("SELECT id FROM assignments WHERE class = ? ORDER BY made, rowid")?;
                let ids = q.query_map([class], |r| r.get(0))?.collect();
                ids
            };
            let ids = all(&j.from)?;
            if all(&class)?.len() + ids.len() > MOST_ASSIGNMENTS {
                return Err(Error::Conflict(format!("A class can have {MOST_ASSIGNMENTS} assignments and no more.")));
            }
            for id in &ids {
                t.execute(
                    "INSERT INTO assignments
                     SELECT ?, ?, title, text, start, exercise, hidden, NULL, ? FROM assignments WHERE id = ?",
                    params![name(12)?, class, now(), id],
                )?;
            }
            t.commit()?;
            Ok(Json(json!({ "copied": ids.len() })))
        })
        .await
}

pub async fn delete(State(app): State<App>, user: User, Path(id): Path<String>) -> Result<Json<Value>, Error> {
    app.db
        .call(move |c| {
            must_teach(c, &assignment(c, &id)?.class, user.id)?;
            c.execute("DELETE FROM assignments WHERE id = ?", [id])?;
            Ok(Json(json!({})))
        })
        .await
}

#[derive(Deserialize)]
pub struct Source {
    source: String,
}

/// Grades a program and keeps it. The browser has shown the student the same result already, but a
/// browser can be told to say anything, so what counts is worked out here.
pub async fn submit(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
    Json(j): Json<Source>,
) -> Result<Json<Value>, Error> {
    app.limiter.take(format!("submit {}", user.id), 12, 12)?;
    if j.source.trim().is_empty() || j.source.len() > LONGEST {
        return Err(Error::bad(format!("A program has between 1 and {LONGEST} characters.")));
    }
    let find = id.clone();
    let a = app
        .db
        .call(move |c| {
            let a = assignment(c, &find)?;
            teaches(c, &a.class, user.id)?;
            Ok(a)
        })
        .await?;
    // A program that does not build has no results, and still fails every check.
    let total = a.exercise.checks.len();
    let (source, exercise) = (j.source.clone(), a.exercise);
    let report = app.workers.run(move || grade(&source, &exercise)).await?;
    let passed = report.results.iter().filter(|r| r.passed).count();
    let text = serde_json::to_string(&report)?;
    app.db
        .call(move |c| {
            c.execute(
                "INSERT INTO submissions (assignment, user, source, passed, total, report, made) VALUES (?, ?, ?, ?, ?, ?, ?)",
                params![id, user.id, j.source, passed as i64, total as i64, text, now()],
            )?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "report": cover(report, &a.hidden) })))
}

/// One student's newest program, for the instructor to read.
pub async fn read(
    State(app): State<App>,
    user: User,
    Path((id, who)): Path<(String, i64)>,
) -> Result<Json<Value>, Error> {
    app.db
        .call(move |c| {
            must_teach(c, &assignment(c, &id)?.class, user.id)?;
            let (source, report, made): (String, String, i64) = c.query_row(
                "SELECT source, report, made FROM submissions WHERE assignment = ? AND user = ? ORDER BY id DESC LIMIT 1",
                params![id, who],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            let report: Report = serde_json::from_str(&report)?;
            Ok(Json(json!({ "source": source, "report": report, "made": made })))
        })
        .await
}
