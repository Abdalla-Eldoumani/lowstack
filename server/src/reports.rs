//! What an instructor sees of a whole class.

use crate::app::App;
use crate::auth::User;
use crate::classes::must_teach;
use crate::error::Error;
use crate::work::assignment;
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use lowstack_engine::ideas::idea;
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};

/// One line of the class list: the newest program, and how the check went.
struct Line {
    id: i64,
    name: String,
    email: String,
    handed_in: Option<i64>,
    passed: i64,
    total: i64,
    right: i64,
    asked: Option<i64>,
    done: bool,
}

fn lines(c: &Connection, id: &str, class: &str) -> Result<Vec<Line>, Error> {
    let mut q = c.prepare_cached(
        "SELECT u.id, u.name, u.email, s.made, coalesce(s.passed, 0), coalesce(s.total, 0),
            (SELECT count(*) FROM answers WHERE sitting = t.id AND correct = 1), t.total, coalesce(t.done IS NOT NULL, 0)
         FROM members m JOIN users u ON u.id = m.user
         LEFT JOIN submissions s ON s.id = (SELECT max(id) FROM submissions WHERE assignment = ?1 AND user = u.id)
         LEFT JOIN sittings t ON t.assignment = ?1 AND t.user = u.id
         WHERE m.class = ?2 AND m.teaches = 0 ORDER BY u.name COLLATE NOCASE",
    )?;
    let rows = q.query_map(params![id, class], |r| {
        Ok(Line {
            id: r.get(0)?,
            name: r.get(1)?,
            email: r.get(2)?,
            handed_in: r.get(3)?,
            passed: r.get(4)?,
            total: r.get(5)?,
            right: r.get(6)?,
            asked: r.get(7)?,
            done: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn students(c: &Connection, id: &str, class: &str) -> Result<Vec<Value>, Error> {
    Ok(lines(c, id, class)?
        .into_iter()
        .map(|l| {
            json!({ "id": l.id, "name": l.name, "email": l.email, "handedIn": l.handed_in, "passed": l.passed, "total": l.total,
                    "check": l.asked.map(|asked| json!({ "right": l.right, "asked": asked, "done": l.done })) })
        })
        .collect())
}

/// The wrong ideas behind the wrong answers, and how many students had each. No names: this is what
/// to talk about in the next lecture, not who to talk to.
pub fn ideas(c: &Connection, id: &str) -> Result<Vec<Value>, Error> {
    let mut q = c.prepare_cached(
        "SELECT idea, count(DISTINCT user) AS n FROM answers JOIN sittings ON sittings.id = answers.sitting
         WHERE assignment = ? AND idea IS NOT NULL GROUP BY idea ORDER BY n DESC, idea",
    )?;
    let rows =
        q.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows.into_iter().filter_map(|(id, n)| Some(json!({ "idea": idea(&id)?, "students": n }))).collect())
}

#[derive(Deserialize)]
pub struct Shape {
    /// `brightspace`, `canvas`, or anything else for a plain table.
    #[serde(default)]
    r#for: String,
}

/// A cell for a spreadsheet. Excel runs text that begins like a formula, also when it is a name.
fn cell(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.to_string() };
    if s.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

pub async fn gradebook(
    State(app): State<App>,
    user: User,
    Path(id): Path<String>,
    Query(shape): Query<Shape>,
) -> Result<Response, Error> {
    let (title, due, lines) = app
        .db
        .call(move |c| {
            let a = assignment(c, &id)?;
            must_teach(c, &a.class, user.id)?;
            Ok((a.title, a.due, lines(c, &id, &a.class)?))
        })
        .await?;
    // The part before the @ is what most universities use as the login name.
    let login = |l: &Line| cell(l.email.split('@').next().unwrap_or_default());
    let title = title.replace(',', "");
    let points = |l: &Line| {
        l.asked.map_or("0".to_string(), |asked| format!("{:.2}", 100.0 * l.right as f64 / asked.max(1) as f64))
    };
    let mut out = String::new();
    match shape.r#for.as_str() {
        "brightspace" => {
            out += &format!("Username,{},End-of-Line Indicator\n", cell(&format!("{title} check Points Grade")));
            for l in &lines {
                out += &format!("{},{},#\n", login(l), points(l));
            }
        }
        "canvas" => {
            out += &format!("Student,ID,SIS User ID,SIS Login ID,Section,{}\n", cell(&format!("{title} check")));
            out += "Points Possible,,,,,100\n";
            for l in &lines {
                out += &format!("{},,,{},,{}\n", cell(&l.name), login(l), points(l));
            }
        }
        _ => {
            out += "Name,Email,Checks passed,Of,Late,Answers right,Asked\n";
            for l in &lines {
                let late = matches!((l.handed_in, due), (Some(h), Some(d)) if h > d);
                out += &format!(
                    "{},{},{},{},{},{},{}\n",
                    cell(&l.name),
                    cell(&l.email),
                    l.passed,
                    l.total,
                    if late { "yes" } else { "" },
                    l.right,
                    l.asked.unwrap_or(0)
                );
            }
        }
    }
    let file = format!("attachment; filename=\"grades{}.csv\"", if shape.r#for.is_empty() { "" } else { "-import" });
    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, file)], out)
        .into_response())
}
