//! Lab checks: a few questions to every student about the program they handed in themselves. The
//! answers are worked out here and stay here until the check is closed.

use crate::app::App;
use crate::auth::User;
use crate::classes::{minutes_for, must_teach, teaches};
use crate::db::{name, now, random};
use crate::error::Error;
use crate::work::assignment;
use axum::extract::{Path, State};
use axum::Json;
use lowstack_engine::build_for;
use lowstack_engine::grade::Exercise;
use lowstack_engine::machine::{Limits, Run};
use lowstack_engine::questions::{Form, Question};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// A slow network costs nobody an answer.
const GRACE: i64 = 10;

/// Enough for any program a student hands in, and a bound on what one press of a button can cost.
const LIMITS: Limits =
    Limits { steps: 30_000, instructions: 3_000_000, millis: 20_000, output: 10_000, believes: "", forget: false };

#[derive(Deserialize)]
pub struct Open {
    minutes: u32,
    questions: u32,
}

/// Opens the check with a new code, which the instructor writes on the board.
pub async fn open(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
    Json(j): Json<Open>,
) -> Result<Json<Value>, Error> {
    if !(1..=90).contains(&j.minutes) || !(1..=8).contains(&j.questions) {
        return Err(Error::bad("A check lasts 1 to 90 minutes and has 1 to 8 questions."));
    }
    let code = name(5)?;
    let answer = json!({ "code": code });
    app.db
        .call(move |c| {
            must_teach(c, &assignment(c, &id)?.class, user.id)?;
            c.execute(
                "INSERT INTO checks VALUES (?1, ?2, ?3, ?4, 1)
                 ON CONFLICT (assignment) DO UPDATE SET code = ?2, minutes = ?3, questions = ?4, open = 1",
                params![id, code, j.minutes, j.questions],
            )?;
            Ok(())
        })
        .await?;
    Ok(Json(answer))
}

/// Closes it. Whoever is in the middle may finish, and nobody else can begin.
pub async fn close(State(app): State<App>, user: User, Path(id): Path<String>) -> Result<Json<Value>, Error> {
    app.db
        .call(move |c| {
            must_teach(c, &assignment(c, &id)?.class, user.id)?;
            c.execute("UPDATE checks SET open = 0 WHERE assignment = ?", [id])?;
            Ok(Json(json!({})))
        })
        .await
}

/// What a student gets when the check begins. It is written down once and never worked out again.
#[derive(Serialize, Deserialize)]
struct Paper {
    given: Given,
    items: Vec<Item>,
}

/// What the run was given. Nobody can say what a program does without knowing it.
#[derive(Serialize, Deserialize)]
struct Given {
    call: Option<String>,
    stdin: String,
}

/// A question and what may be looked at while it is open.
#[derive(Serialize, Deserialize)]
struct Item {
    question: Question,
    /// The machine at that moment, and nothing of what comes after.
    #[serde(skip_serializing_if = "Option::is_none")]
    picture: Option<Value>,
}

/// Runs a program and asks about it.
fn prepare(source: &str, ex: &Exercise, seed: u64, count: usize) -> Result<Paper, Error> {
    let inputs = ex.given();
    let program = build_for(source, ex.lang, &inputs).map_err(|_| {
        Error::bad("Your last version does not build, so there is nothing to ask about. Hand in one that does.")
    })?;
    let mut run = Run::new(program, inputs, LIMITS, true);
    let questions = run.quiz(seed, count);
    let given = Given { call: run.overview().call, stdin: ex.inputs.stdin.clone() };
    let items = questions
        .into_iter()
        .map(|q| {
            let picture = (!q.blind).then(|| {
                let step = q.step;
                let lines: Vec<u32> = (0..=step).map(|k| run.span_at(k).line).collect();
                let scopes = json!(run.overview())["scopes"].take();
                // One step more shows which variables are still there. What it did to them is taken out again.
                let mut lanes = run.lanes(0, step + 1);
                for l in &mut lanes {
                    l.changes.retain(|c| c.0 <= step);
                }
                lanes.retain(|l| l.from <= step && l.changes.iter().any(|c| c.2));
                json!({ "step": step, "lines": lines, "state": run.state(step), "lanes": lanes, "scopes": scopes })
            });
            Item { question: q, picture }
        })
        .collect();
    Ok(Paper { given, items })
}

#[derive(Deserialize)]
pub struct Code {
    code: String,
}

/// Begins the check, or carries on with it after a crash or a lost connection.
pub async fn sit(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
    Json(j): Json<Code>,
) -> Result<Json<Value>, Error> {
    app.limiter.take(format!("sit {}", user.id), 10, 6)?;
    let find = id.clone();
    let given = j.code.trim().to_uppercase();
    let (known, a, minutes, count, work) = app
        .db
        .call(move |c| {
            let a = assignment(c, &find)?;
            teaches(c, &a.class, user.id)?;
            let known: Option<String> = c
                .query_row("SELECT id FROM sittings WHERE assignment = ? AND user = ?", params![find, user.id], |r| {
                    r.get(0)
                })
                .optional()?;
            let (code, minutes, count, open): (String, u32, u32, bool) = c
                .query_row("SELECT code, minutes, questions, open FROM checks WHERE assignment = ?", [&find], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })
                .optional()?
                .ok_or_else(|| Error::Conflict("This check is not open yet.".into()))?;
            if known.is_none() && !open {
                return Err(Error::Conflict("This check is closed.".into()));
            }
            if known.is_none() && code != given {
                return Err(Error::bad("That is not the code. It is the one your instructor has just given you."));
            }
            let work: Option<(i64, String)> = c
                .query_row(
                    "SELECT id, source FROM submissions WHERE assignment = ? AND user = ? ORDER BY id DESC LIMIT 1",
                    params![find, user.id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let minutes = minutes_for(c, &a.class, user.id, minutes)?;
            Ok((known, a, minutes, count, work))
        })
        .await?;
    let sitting = match known {
        Some(s) => s,
        None => {
            let (submission, source) =
                work.ok_or_else(|| Error::bad("Hand in a program first. The questions are about yours."))?;
            let seed = u64::from_le_bytes(random()?) >> 1;
            let paper = app.workers.run(move || prepare(&source, &a.exercise, seed, count as usize)).await??;
            if paper.items.is_empty() {
                return Err(Error::Conflict("Your program is too short to ask about. Tell your instructor.".into()));
            }
            let (new, text, total) = (name(20)?, serde_json::to_string(&paper)?, paper.items.len() as i64);
            app.db
                .call(move |c| {
                    // Two tabs may get here together. The first one counts, and both see its questions.
                    c.execute(
                        "INSERT INTO sittings (id, assignment, user, submission, seed, questions, total, began, until)
                         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (assignment, user) DO NOTHING",
                        params![
                            new,
                            id,
                            user.id,
                            submission,
                            seed as i64,
                            text,
                            total,
                            now(),
                            now() + i64::from(minutes) * 60
                        ],
                    )?;
                    Ok(c.query_row(
                        "SELECT id FROM sittings WHERE assignment = ? AND user = ?",
                        params![id, user.id],
                        |r| r.get(0),
                    )?)
                })
                .await?
        }
    };
    app.db.call(move |c| view(c, &sitting, user.id)).await
}

struct Sitting {
    assignment: String,
    source: String,
    seed: i64,
    paper: Paper,
    until: i64,
    done: Option<i64>,
    answered: i64,
}

fn load(c: &Connection, id: &str, user: i64) -> Result<Sitting, Error> {
    let (assignment, source, seed, questions, until, done, answered) = c.query_row(
        "SELECT s.assignment, source, seed, questions, until, done, (SELECT count(*) FROM answers WHERE sitting = s.id)
         FROM sittings s JOIN submissions ON submissions.id = s.submission WHERE s.id = ? AND s.user = ?",
        params![id, user],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
    )?;
    Ok(Sitting { assignment, source, seed, paper: serde_json::from_str(&questions)?, until, done, answered })
}

/// The next question, or how it went once there is none.
fn view(c: &Connection, id: &str, user: i64) -> Result<Json<Value>, Error> {
    let mut s = load(c, id, user)?;
    if s.done.is_none() && now() > s.until + GRACE {
        c.execute("UPDATE sittings SET done = until WHERE id = ? AND done IS NULL", [id])?;
        s.done = Some(s.until);
    }
    let items = &s.paper.items;
    let a = assignment(c, &s.assignment)?;
    let mut out = json!({ "id": id, "assignment": s.assignment, "title": a.title, "total": items.len(), "source": s.source,
                          "lang": a.exercise.lang, "given": s.paper.given });
    if s.done.is_none() {
        let item = items.get(s.answered as usize).ok_or(Error::NotFound)?;
        let q = &item.question;
        out["n"] = s.answered.into();
        out["until"] = s.until.into();
        out["now"] = now().into();
        out["question"] = json!({ "kind": q.kind, "form": q.form, "blind": q.blind, "prompt": q.prompt, "line": q.line, "step": q.step });
        if q.form == Form::Choice {
            out["options"] = q.options(s.seed as u64 ^ s.answered as u64).into();
        }
        out["picture"] = item.picture.clone().unwrap_or_default();
        return Ok(Json(out));
    }
    let open: bool = c
        .query_row("SELECT open FROM checks WHERE assignment = ?", [&s.assignment], |r| r.get(0))
        .optional()?
        .unwrap_or(false);
    out["done"] = true.into();
    out["right"] = c
        .query_row("SELECT count(*) FROM answers WHERE sitting = ? AND correct = 1", [id], |r| r.get::<_, i64>(0))?
        .into();
    // The answers could help somebody who is still at it, so they wait until the check is closed.
    if !open {
        out["review"] = review(c, id, items)?.into();
    }
    Ok(Json(out))
}

fn review(c: &Connection, id: &str, items: &[Item]) -> Result<Vec<Value>, Error> {
    let mut q = c.prepare_cached("SELECT n, given, correct, idea FROM answers WHERE sitting = ? ORDER BY n")?;
    let given: Vec<(i64, String, bool, Option<String>)> =
        q.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
    Ok(items
        .iter()
        .enumerate()
        .map(|(n, item)| {
            let a = given.iter().find(|a| a.0 == n as i64);
            json!({ "question": item.question, "given": a.map(|a| &a.1), "right": a.is_some_and(|a| a.2),
                    "idea": a.and_then(|a| lowstack_engine::ideas::idea(a.3.as_deref()?)) })
        })
        .collect())
}

pub async fn show(State(app): State<App>, user: User, Path(id): Path<String>) -> Result<Json<Value>, Error> {
    app.db.call(move |c| view(c, &id, user.id)).await
}

#[derive(Deserialize)]
pub struct Answer {
    n: i64,
    given: String,
}

/// Takes an answer. It cannot be changed afterwards.
pub async fn answer(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
    Json(j): Json<Answer>,
) -> Result<Json<Value>, Error> {
    if j.given.len() > 2000 {
        return Err(Error::bad("That answer is too long."));
    }
    app.db
        .call(move |c| {
            let s = load(c, &id, user.id)?;
            if s.done.is_some() || now() > s.until + GRACE {
                return view(c, &id, user.id);
            }
            // An answer that was sent twice because the first reply got lost is not an answer to the next question.
            if j.n != s.answered {
                return view(c, &id, user.id);
            }
            let item = s.paper.items.get(j.n as usize).ok_or(Error::NotFound)?;
            let v = item.question.mark(&j.given);
            let t = c.transaction()?;
            t.execute(
                "INSERT INTO answers VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
                params![id, j.n, j.given, v.right, v.idea.map(|i| i.id), now()],
            )?;
            if j.n as usize + 1 == s.paper.items.len() {
                t.execute("UPDATE sittings SET done = ? WHERE id = ? AND done IS NULL", params![now(), id])?;
            }
            t.commit()?;
            view(c, &id, user.id)
        })
        .await
}

/// One student's answers, for the instructor.
pub async fn inspect(
    State(app): State<App>,
    user: User,
    Path((id, who)): Path<(String, i64)>,
) -> Result<Json<Value>, Error> {
    app.db
        .call(move |c| {
            must_teach(c, &assignment(c, &id)?.class, user.id)?;
            let sitting: String = c.query_row("SELECT id FROM sittings WHERE assignment = ? AND user = ?", params![id, who], |r| r.get(0))?;
            let s = load(c, &sitting, who)?;
            Ok(Json(json!({ "source": s.source, "given": s.paper.given, "until": s.until, "done": s.done, "review": review(c, &sitting, &s.paper.items)? })))
        })
        .await
}

/// Lets a student sit the check again, for the day when the power goes out.
pub async fn reset(
    State(app): State<App>,
    user: User,
    Path((id, who)): Path<(String, i64)>,
) -> Result<Json<Value>, Error> {
    app.db
        .call(move |c| {
            must_teach(c, &assignment(c, &id)?.class, user.id)?;
            match c.execute("DELETE FROM sittings WHERE assignment = ? AND user = ?", params![id, who])? {
                0 => Err(Error::NotFound),
                _ => Ok(Json(json!({}))),
            }
        })
        .await
}
