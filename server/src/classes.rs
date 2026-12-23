//! Classes, and who is in them.

use crate::app::App;
use crate::auth::User;
use crate::db::{name, now};
use crate::error::Error;
use axum::extract::{Path, State};
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

/// Whether somebody teaches a class. Not being in it looks the same as the class not existing.
pub fn teaches(c: &Connection, class: &str, user: i64) -> Result<bool, Error> {
    c.query_row("SELECT teaches FROM members WHERE class = ? AND user = ?", params![class, user], |r| r.get(0))
        .optional()?
        .ok_or(Error::NotFound)
}

/// For everything that only instructors may do.
pub fn must_teach(c: &Connection, class: &str, user: i64) -> Result<(), Error> {
    if teaches(c, class, user)? {
        Ok(())
    } else {
        Err(Error::NotFound)
    }
}

pub fn tidy(text: &str, most: usize, what: &str) -> Result<String, Error> {
    let t = text.trim();
    if t.is_empty() {
        return Err(Error::bad(format!("The {what} is empty.")));
    }
    if t.len() > most {
        return Err(Error::bad(format!("The {what} is too long. {most} characters is the most.")));
    }
    Ok(t.to_string())
}

#[derive(Deserialize)]
pub struct NewClass {
    name: String,
    term: String,
}

/// Whoever makes a class teaches it.
pub async fn create(State(app): State<App>, user: User, Json(j): Json<NewClass>) -> Result<Json<Value>, Error> {
    app.limiter.take(format!("class {}", user.id), 20, 2)?;
    let (title, term) = (tidy(&j.name, 120, "name")?, tidy(&j.term, 40, "term")?);
    let (id, code) = (name(12)?, name(6)?);
    let answer = json!({ "id": id, "code": code });
    app.db
        .call(move |c| {
            let t = c.transaction()?;
            t.execute("INSERT INTO classes VALUES (?, ?, ?, ?, ?)", params![id, title, term, code, now()])?;
            t.execute("INSERT INTO members VALUES (?, ?, 1, ?)", params![id, user.id, now()])?;
            Ok(t.commit()?)
        })
        .await?;
    Ok(Json(answer))
}

#[derive(Deserialize)]
pub struct Code {
    code: String,
}

pub async fn join(State(app): State<App>, user: User, Json(j): Json<Code>) -> Result<Json<Value>, Error> {
    // Six letters are a billion codes, and at this rate nobody finds one by trying.
    app.limiter.take(format!("join {}", user.id), 10, 5)?;
    let code = j.code.trim().to_uppercase();
    let class = app
        .db
        .call(move |c| {
            let class: String = c
                .query_row("SELECT id FROM classes WHERE code = ?", [code], |r| r.get(0))
                .optional()?
                .ok_or_else(|| Error::bad("No class has this code. Check it with your instructor."))?;
            // Joining twice changes nothing, least of all for an instructor.
            c.execute(
                "INSERT INTO members VALUES (?, ?, 0, ?) ON CONFLICT DO NOTHING",
                params![class, user.id, now()],
            )?;
            Ok(class)
        })
        .await?;
    Ok(Json(json!({ "id": class })))
}

/// A class as its member sees it.
pub async fn show(State(app): State<App>, user: User, Path(id): Path<String>) -> Result<Json<Value>, Error> {
    app.db
        .call(move |c| {
            let teacher = teaches(c, &id, user.id)?;
            let (name, term, code): (String, String, String) =
                c.query_row("SELECT name, term, code FROM classes WHERE id = ?", [&id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            let mut q = c.prepare_cached(
                "SELECT a.id, a.title, a.due,
                    (SELECT count(DISTINCT user) FROM submissions WHERE assignment = a.id),
                    (SELECT count(*) FROM sittings WHERE assignment = a.id AND done IS NOT NULL),
                    coalesce((SELECT open FROM checks WHERE assignment = a.id), 0),
                    (SELECT passed || '/' || total FROM submissions WHERE assignment = a.id AND user = ?2 ORDER BY id DESC LIMIT 1),
                    (SELECT done IS NOT NULL FROM sittings WHERE assignment = a.id AND user = ?2)
                 FROM assignments a WHERE class = ?1 ORDER BY a.made",
            )?;
            let assignments: Vec<Value> = q
                .query_map(params![id, user.id], |r| {
                    let mut a = json!({ "id": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?, "due": r.get::<_, Option<i64>>(2)?,
                                        "open": r.get::<_, bool>(5)?, "mine": r.get::<_, Option<String>>(6)?, "sat": r.get::<_, Option<bool>>(7)? });
                    if teacher {
                        a["handedIn"] = r.get::<_, i64>(3)?.into();
                        a["checked"] = r.get::<_, i64>(4)?.into();
                    }
                    Ok(a)
                })?
                .collect::<Result<_, _>>()?;
            let mut out = json!({ "id": id, "name": name, "term": term, "teaches": teacher, "assignments": assignments });
            if teacher {
                let mut q = c.prepare_cached(
                    "SELECT users.id, name, email, teaches FROM members JOIN users ON users.id = members.user WHERE class = ? ORDER BY teaches DESC, name",
                )?;
                let people: Vec<Value> = q
                    .query_map([&id], |r| {
                        Ok(json!({ "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "email": r.get::<_, String>(2)?, "teaches": r.get::<_, bool>(3)? }))
                    })?
                    .collect::<Result<_, _>>()?;
                out["code"] = code.into();
                out["people"] = people.into();
            }
            Ok(Json(out))
        })
        .await
}

#[derive(Deserialize)]
pub struct Role {
    teaches: bool,
}

/// Lets somebody in the class teach it too, or takes that back.
pub async fn promote(
    State(app): State<App>,
    user: User,
    Path((id, who)): Path<(String, i64)>,
    Json(j): Json<Role>,
) -> Result<Json<Value>, Error> {
    app.db
        .call(move |c| {
            must_teach(c, &id, user.id)?;
            if who == user.id {
                return Err(Error::Conflict("Ask another instructor to change your own role.".into()));
            }
            let n =
                c.execute("UPDATE members SET teaches = ? WHERE class = ? AND user = ?", params![j.teaches, id, who])?;
            if n == 0 {
                return Err(Error::NotFound);
            }
            Ok(Json(json!({})))
        })
        .await
}

/// Takes somebody out of a class, with their work in it. People may take themselves out.
pub async fn remove(
    State(app): State<App>,
    user: User,
    Path((id, who)): Path<(String, i64)>,
) -> Result<Json<Value>, Error> {
    app.db
        .call(move |c| {
            let teacher = teaches(c, &id, user.id)?;
            if who != user.id && !teacher {
                return Err(Error::NotFound);
            }
            if who == user.id && teacher {
                return Err(Error::Conflict(
                    "An instructor cannot walk out of a class. Delete it, or let another instructor take you out."
                        .into(),
                ));
            }
            let t = c.transaction()?;
            t.execute(
                "DELETE FROM submissions WHERE user = ? AND assignment IN (SELECT id FROM assignments WHERE class = ?)",
                params![who, id],
            )?;
            let n = t.execute("DELETE FROM members WHERE class = ? AND user = ?", params![id, who])?;
            t.commit()?;
            if n == 0 {
                return Err(Error::NotFound);
            }
            Ok(Json(json!({})))
        })
        .await
}

pub async fn delete(State(app): State<App>, user: User, Path(id): Path<String>) -> Result<Json<Value>, Error> {
    app.db
        .call(move |c| {
            must_teach(c, &id, user.id)?;
            c.execute("DELETE FROM classes WHERE id = ?", [id])?;
            Ok(Json(json!({})))
        })
        .await
}
