//! Accounts and sessions.

use crate::app::App;
use crate::db::{now, random};
use crate::error::Error;
use argon2::password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::Json;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const COOKIE: &str = "lowstack";
const DAYS: i64 = 30;

/// Whoever sent the request. Asking for this in a handler is what makes it need an account.
#[derive(Clone, Debug, Serialize)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub name: String,
}

fn cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

fn hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

impl FromRequestParts<App> for User {
    type Rejection = Error;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<User, Error> {
        let token = hash(cookie(&parts.headers).ok_or(Error::SignIn)?);
        app.db
            .call(move |c| {
                c.query_row(
                    "SELECT id, email, name FROM sessions JOIN users ON users.id = sessions.user WHERE token = ? AND until > ?",
                    params![token, now()],
                    |r| Ok(User { id: r.get(0)?, email: r.get(1)?, name: r.get(2)? }),
                )
                .optional()?
                .ok_or(Error::SignIn)
            })
            .await
    }
}

/// Starts a session and hands over its cookie.
async fn enter(app: &App, user: i64, email: String, name: String) -> Result<Response, Error> {
    let token: String = random::<32>()?.iter().map(|b| format!("{b:02x}")).collect();
    let key = hash(&token);
    app.db
        .call(move |c| {
            c.execute("DELETE FROM sessions WHERE until <= ?", [now()])?;
            c.execute("INSERT INTO sessions VALUES (?, ?, ?)", params![key, user, now() + DAYS * 86_400])?;
            Ok(())
        })
        .await?;
    let mut answer = Json(json!({ "id": user, "email": email, "name": name })).into_response();
    set_cookie(app, &mut answer, &token, DAYS * 86_400);
    Ok(answer)
}

fn set_cookie(app: &App, answer: &mut Response, token: &str, seconds: i64) {
    let secure = if app.secure { "; Secure" } else { "" };
    let text = format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={seconds}{secure}");
    if let Ok(v) = HeaderValue::from_str(&text) {
        answer.headers_mut().append(header::SET_COOKIE, v);
    }
}

#[derive(Deserialize)]
pub struct Join {
    email: String,
    name: String,
    password: String,
}

/// Long enough that guessing is hopeless, and no rules about which characters it needs.
const SHORTEST: usize = 10;

pub async fn register(State(app): State<App>, from: crate::app::From, Json(j): Json<Join>) -> Result<Response, Error> {
    app.limiter.take(format!("register {}", from.0), 300, 60)?;
    let email = j.email.trim().to_string();
    let name = j.name.split_whitespace().collect::<Vec<_>>().join(" ");
    let (user, host) = email.split_once('@').unwrap_or_default();
    if user.is_empty() || !host.contains('.') || email.len() > 200 || email.contains(char::is_whitespace) {
        return Err(Error::bad("That does not look like an email address."));
    }
    if name.is_empty() || name.chars().count() > 80 {
        return Err(Error::bad("Write your name as your instructor knows it."));
    }
    if j.password.chars().count() < SHORTEST || j.password.len() > 500 {
        return Err(Error::bad(format!(
            "A password needs at least {SHORTEST} characters. A few words in a row are easy to remember."
        )));
    }
    let password = seal(&app, j.password).await?;
    let (e, n) = (email.clone(), name.clone());
    let id = app
        .db
        .call(move |c| {
            let made = c.execute(
                "INSERT INTO users (email, name, password, made) VALUES (?, ?, ?, ?) ON CONFLICT (email) DO NOTHING",
                params![e, n, password, now()],
            )?;
            if made == 0 {
                return Err(Error::Conflict("There is an account with this email already. Sign in instead.".into()));
            }
            Ok(c.last_insert_rowid())
        })
        .await?;
    enter(&app, id, email, name).await
}

/// Hashing is made to be slow, so it queues with the other heavy work.
pub async fn seal(app: &App, password: String) -> Result<String, Error> {
    app.workers
        .run(move || Argon2::default().hash_password(password.as_bytes()).map(|h: PasswordHash| h.to_string()))
        .await?
        .map_err(|e| Error::Broken(format!("hashing: {e}")))
}

#[derive(Deserialize)]
pub struct Enter {
    email: String,
    password: String,
}

pub async fn login(State(app): State<App>, from: crate::app::From, Json(j): Json<Enter>) -> Result<Response, Error> {
    let email = j.email.trim().to_lowercase();
    app.limiter.take(format!("login {email}"), 10, 5)?;
    app.limiter.take(format!("logins {}", from.0), 400, 120)?;
    let found = app
        .db
        .call(move |c| {
            Ok(c.query_row("SELECT id, email, name, password FROM users WHERE email = ?", [email], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))
            })
            .optional()?)
        })
        .await?;
    // Unknown addresses are checked too, against a password nobody has. They take as long as known
    // ones, so the clock does not tell which addresses have an account.
    let sealed = found.as_ref().map_or_else(|| app.nobody.to_string(), |f| f.3.clone());
    let good = app
        .workers
        .run(move || Argon2::default().verify_password(j.password.as_bytes(), sealed.as_str()).is_ok())
        .await?;
    match found {
        Some((id, email, name, _)) if good => enter(&app, id, email, name).await,
        _ => Err(Error::bad("The email or the password is wrong.")),
    }
}

pub async fn logout(State(app): State<App>, headers: HeaderMap) -> Result<Response, Error> {
    if let Some(token) = cookie(&headers).map(hash) {
        app.db.call(move |c| Ok(c.execute("DELETE FROM sessions WHERE token = ?", [token])?)).await?;
    }
    let mut answer = Json(json!({})).into_response();
    set_cookie(&app, &mut answer, "", 0);
    Ok(answer)
}

#[derive(Deserialize)]
pub struct Change {
    old: String,
    new: String,
}

/// A new password ends every session but this one.
pub async fn password(
    State(app): State<App>,
    user: User,
    headers: HeaderMap,
    Json(j): Json<Change>,
) -> Result<Json<Value>, Error> {
    app.limiter.take(format!("login {}", user.email.to_lowercase()), 10, 5)?;
    if j.new.chars().count() < SHORTEST || j.new.len() > 500 {
        return Err(Error::bad(format!("The new password needs at least {SHORTEST} characters.")));
    }
    let id = user.id;
    let sealed: String =
        app.db.call(move |c| Ok(c.query_row("SELECT password FROM users WHERE id = ?", [id], |r| r.get(0))?)).await?;
    if !app.workers.run(move || Argon2::default().verify_password(j.old.as_bytes(), sealed.as_str()).is_ok()).await? {
        return Err(Error::bad("The old password is wrong."));
    }
    let new = seal(&app, j.new).await?;
    let this = cookie(&headers).map(hash).unwrap_or_default();
    app.db
        .call(move |c| {
            let t = c.transaction()?;
            t.execute("UPDATE users SET password = ? WHERE id = ?", params![new, id])?;
            t.execute("DELETE FROM sessions WHERE user = ? AND token <> ?", params![id, this])?;
            Ok(t.commit()?)
        })
        .await?;
    Ok(Json(json!({})))
}

/// Who is signed in, and their classes. Every page of a class begins by asking, so nobody is an answer too.
pub async fn me(State(app): State<App>, user: Result<User, Error>) -> Result<Json<Value>, Error> {
    let user = match user {
        Err(Error::SignIn) => return Ok(Json(json!({ "user": null, "classes": [] }))),
        user => user?,
    };
    let id = user.id;
    let classes = app
        .db
        .call(move |c| {
            let mut q = c.prepare_cached(
                "SELECT classes.id, name, term, teaches, (SELECT count(*) FROM members m WHERE m.class = classes.id AND m.teaches = 0)
                 FROM members JOIN classes ON classes.id = members.class WHERE user = ? ORDER BY classes.made DESC",
            )?;
            let rows = q.query_map([id], |r| {
                Ok(json!({ "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "term": r.get::<_, String>(2)?,
                           "teaches": r.get::<_, bool>(3)?, "students": r.get::<_, i64>(4)? }))
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .await?;
    Ok(Json(json!({ "user": user, "classes": classes })))
}

/// Everything the server keeps about somebody, for them to take away.
pub async fn export(State(app): State<App>, user: User) -> Result<Json<Value>, Error> {
    let id = user.id;
    let (classes, submissions, sittings) = app
        .db
        .call(move |c| {
            let list = |c: &Connection, sql: &str, names: &[&str]| -> Result<Vec<Value>, Error> {
                let mut q = c.prepare(sql)?;
                let rows = q.query_map([id], |r| {
                    let mut o = serde_json::Map::new();
                    for (i, n) in names.iter().enumerate() {
                        let v = match r.get_ref(i)? {
                            rusqlite::types::ValueRef::Integer(v) => v.into(),
                            rusqlite::types::ValueRef::Text(t) => String::from_utf8_lossy(t).into(),
                            _ => Value::Null,
                        };
                        o.insert((*n).to_string(), v);
                    }
                    Ok(Value::Object(o))
                })?;
                Ok(rows.collect::<Result<_, _>>()?)
            };
            Ok((
                list(
                    c,
                    "SELECT name, term, teaches, extra, members.made FROM members JOIN classes ON classes.id = members.class
                     WHERE user = ? ORDER BY members.made",
                    &["class", "term", "teaches", "moreTimePercent", "at"],
                )?,
                list(
                    c,
                    "SELECT title, source, passed, total, submissions.made FROM submissions
                     JOIN assignments ON assignments.id = submissions.assignment WHERE user = ? ORDER BY submissions.id",
                    &["assignment", "source", "passed", "of", "at"],
                )?,
                list(
                    c,
                    "SELECT title, n + 1, given, correct, idea, answers.made FROM answers JOIN sittings ON sittings.id = answers.sitting
                     JOIN assignments ON assignments.id = sittings.assignment WHERE user = ? ORDER BY answers.made",
                    &["assignment", "question", "answer", "right", "idea", "at"],
                )?,
            ))
        })
        .await?;
    Ok(Json(json!({ "user": user, "classes": classes, "submissions": submissions, "answers": sittings })))
}

/// Deletes an account and everything that hangs on it.
pub async fn leave(State(app): State<App>, user: User) -> Result<Response, Error> {
    let id = user.id;
    app.db
        .call(move |c| {
            let t = c.transaction()?;
            let alone: Option<String> = t
                .query_row(
                    "SELECT name FROM classes JOIN members m ON m.class = classes.id WHERE m.user = ? AND m.teaches = 1
                     AND NOT EXISTS (SELECT 1 FROM members o WHERE o.class = classes.id AND o.teaches = 1 AND o.user <> ?1)
                     AND EXISTS (SELECT 1 FROM members s WHERE s.class = classes.id AND s.teaches = 0) LIMIT 1",
                    [id],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(name) = alone {
                return Err(Error::Conflict(format!("You are the only instructor of {name}. Delete the class first, or add a second instructor.")));
            }
            t.execute("DELETE FROM classes WHERE id IN (SELECT class FROM members WHERE user = ? AND teaches = 1) AND NOT EXISTS (SELECT 1 FROM members o WHERE o.class = classes.id AND o.user <> ?1)", [id])?;
            t.execute("DELETE FROM users WHERE id = ?", [id])?;
            Ok(t.commit()?)
        })
        .await?;
    let mut answer = Json(json!({})).into_response();
    set_cookie(&app, &mut answer, "", 0);
    Ok(answer)
}
