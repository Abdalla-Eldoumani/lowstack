//! One SQLite file. A class writes a few times a second at most, so one connection behind a lock is
//! plenty, and there is no second machine to keep in step.

use crate::error::Error;
use rusqlite::Connection;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Every change to the tables, oldest first. A released step is never edited, only followed.
const STEPS: &[&str] = &[
    "
CREATE TABLE users (
    id INTEGER PRIMARY KEY,
    email TEXT NOT NULL UNIQUE COLLATE NOCASE,
    name TEXT NOT NULL,
    password TEXT NOT NULL,
    made INTEGER NOT NULL
) STRICT;

-- The key is a hash of the cookie, so a copy of this file lets nobody in.
CREATE TABLE sessions (
    token BLOB PRIMARY KEY,
    user INTEGER NOT NULL REFERENCES users ON DELETE CASCADE,
    until INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX sessions_user ON sessions (user);

CREATE TABLE classes (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    term TEXT NOT NULL,
    code TEXT NOT NULL UNIQUE,
    made INTEGER NOT NULL
) STRICT;

CREATE TABLE members (
    class TEXT NOT NULL REFERENCES classes ON DELETE CASCADE,
    user INTEGER NOT NULL REFERENCES users ON DELETE CASCADE,
    teaches INTEGER NOT NULL CHECK (teaches IN (0, 1)),
    made INTEGER NOT NULL,
    PRIMARY KEY (class, user)
) STRICT, WITHOUT ROWID;
CREATE INDEX members_user ON members (user);

CREATE TABLE assignments (
    id TEXT PRIMARY KEY,
    class TEXT NOT NULL REFERENCES classes ON DELETE CASCADE,
    title TEXT NOT NULL,
    text TEXT NOT NULL,
    start TEXT NOT NULL,
    -- What the engine grades with, and which of its checks students are not told about.
    exercise TEXT NOT NULL,
    hidden TEXT NOT NULL,
    due INTEGER,
    made INTEGER NOT NULL
) STRICT;
CREATE INDEX assignments_class ON assignments (class);

CREATE TABLE submissions (
    id INTEGER PRIMARY KEY,
    assignment TEXT NOT NULL REFERENCES assignments ON DELETE CASCADE,
    user INTEGER NOT NULL REFERENCES users ON DELETE CASCADE,
    source TEXT NOT NULL,
    passed INTEGER NOT NULL,
    total INTEGER NOT NULL,
    report TEXT NOT NULL,
    made INTEGER NOT NULL
) STRICT;
CREATE INDEX submissions_whose ON submissions (assignment, user, id);
CREATE INDEX submissions_user ON submissions (user);

CREATE TABLE checks (
    assignment TEXT PRIMARY KEY REFERENCES assignments ON DELETE CASCADE,
    code TEXT NOT NULL,
    minutes INTEGER NOT NULL CHECK (minutes BETWEEN 1 AND 90),
    questions INTEGER NOT NULL CHECK (questions BETWEEN 1 AND 8),
    open INTEGER NOT NULL CHECK (open IN (0, 1))
) STRICT, WITHOUT ROWID;

-- One sitting for each student, also when two tabs press the button at the same moment.
CREATE TABLE sittings (
    id TEXT PRIMARY KEY,
    assignment TEXT NOT NULL REFERENCES assignments ON DELETE CASCADE,
    user INTEGER NOT NULL REFERENCES users ON DELETE CASCADE,
    submission INTEGER NOT NULL REFERENCES submissions ON DELETE CASCADE,
    seed INTEGER NOT NULL,
    questions TEXT NOT NULL,
    total INTEGER NOT NULL,
    began INTEGER NOT NULL,
    until INTEGER NOT NULL,
    done INTEGER,
    UNIQUE (assignment, user)
) STRICT, WITHOUT ROWID;
CREATE INDEX sittings_user ON sittings (user);
CREATE INDEX sittings_submission ON sittings (submission);

-- The key makes an answer final.
CREATE TABLE answers (
    sitting TEXT NOT NULL REFERENCES sittings ON DELETE CASCADE,
    n INTEGER NOT NULL,
    given TEXT NOT NULL,
    correct INTEGER NOT NULL CHECK (correct IN (0, 1)),
    idea TEXT,
    made INTEGER NOT NULL,
    PRIMARY KEY (sitting, n)
) STRICT, WITHOUT ROWID;
",
    "
-- How much more time somebody has in every check, in percent. Nobody is asked for the reason.
ALTER TABLE members ADD COLUMN extra INTEGER NOT NULL DEFAULT 0 CHECK (extra BETWEEN 0 AND 300);
",
];

#[derive(Clone)]
pub struct Db(Arc<Mutex<Connection>>);

impl Db {
    pub fn open(path: Option<&Path>) -> Result<Db, Error> {
        let mut c = match path {
            Some(p) => Connection::open(p)?,
            None => Connection::open_in_memory()?,
        };
        c.busy_timeout(Duration::from_secs(5))?;
        // A write is on the disk before it is confirmed. WAL lets backups read meanwhile.
        c.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON;")?;
        let have: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        for (i, step) in STEPS.iter().enumerate().skip(have as usize) {
            let t = c.transaction()?;
            t.execute_batch(step)?;
            t.pragma_update(None, "user_version", i as i64 + 1)?;
            t.commit()?;
        }
        Ok(Db(Arc::new(Mutex::new(c))))
    }

    /// Runs `f` on a thread that is allowed to wait for the disk.
    pub async fn call<T, F>(&self, f: F) -> Result<T, Error>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T, Error> + Send + 'static,
    {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.now(f)).await.map_err(|e| Error::Broken(e.to_string()))?
    }

    pub fn now<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T, Error>) -> Result<T, Error> {
        // A panic while the lock was held has rolled its transaction back, so the data is sound.
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Seconds since 1970.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Letters and digits that nobody confuses when they are read out in a classroom.
const LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// A random name of `n` characters, five bits each.
pub fn name(n: usize) -> Result<String, Error> {
    Ok(random::<32>()?.iter().take(n).map(|b| LETTERS[(b & 31) as usize] as char).collect())
}

pub fn random<const N: usize>() -> Result<[u8; N], Error> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|e| Error::Broken(format!("no randomness: {e}")))?;
    Ok(b)
}
