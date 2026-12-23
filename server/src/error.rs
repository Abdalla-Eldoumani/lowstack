//! What can go wrong with a request, and how it is said.

use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

#[derive(Debug)]
pub enum Error {
    /// Nobody is signed in.
    SignIn,
    /// Also given for things that exist and belong to somebody else, so that nobody can probe for them.
    NotFound,
    /// The request makes no sense, and this says why.
    Bad(String),
    /// It made sense, but not any more, or not twice.
    Conflict(String),
    TooOften,
    /// More work is waiting than can be done in time.
    Busy,
    /// Our fault. The detail goes to the log and not to the visitor.
    Broken(String),
}

impl Error {
    pub fn bad(why: impl Into<String>) -> Error {
        Error::Bad(why.into())
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, text) = match self {
            Error::SignIn => (StatusCode::UNAUTHORIZED, "Sign in first.".to_string()),
            Error::NotFound => (StatusCode::NOT_FOUND, "There is nothing here that you can see.".into()),
            Error::Bad(why) => (StatusCode::BAD_REQUEST, why),
            Error::Conflict(why) => (StatusCode::CONFLICT, why),
            Error::TooOften => {
                (StatusCode::TOO_MANY_REQUESTS, "That was too often. Wait a minute and try again.".into())
            }
            Error::Busy => (StatusCode::SERVICE_UNAVAILABLE, "The server is busy. Try again in a few seconds.".into()),
            Error::Broken(detail) => {
                eprintln!("error: {detail}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Something broke on the server. Nothing was saved.".into())
            }
        };
        let wait = matches!(status, StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE);
        let mut answer = (status, Json(json!({ "error": text }))).into_response();
        if wait {
            answer.headers_mut().insert(header::RETRY_AFTER, "10".parse().expect("a number is a header"));
        }
        answer
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Error {
        match e {
            rusqlite::Error::QueryReturnedNoRows => Error::NotFound,
            e => Error::Broken(format!("database: {e}")),
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Error {
        Error::Broken(format!("json: {e}"))
    }
}
