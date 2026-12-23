//! A server without a network, and people who visit it.
// Each file of tests uses its own part of this.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use lowstack_server::app::{router, App};
use lowstack_server::auth::seal;
use lowstack_server::db::Db;
use lowstack_server::limits::Workers;
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

/// One visitor with a cookie of their own.
#[derive(Clone)]
pub struct Visitor {
    pub app: Router,
    pub cookie: String,
}

impl Visitor {
    pub async fn raw(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> (StatusCode, axum::http::HeaderMap, String) {
        let mut r = Request::builder().method(method).uri(format!("/api{path}")).header("host", "lowstack.test");
        if !self.cookie.is_empty() {
            r = r.header(header::COOKIE, &self.cookie);
        }
        let body = match body {
            Some(v) => {
                r = r.header(header::CONTENT_TYPE, "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
        let answer = self.app.clone().oneshot(r.body(body).unwrap()).await.unwrap();
        let (status, headers) = (answer.status(), answer.headers().clone());
        let bytes = answer.into_body().collect().await.unwrap().to_bytes();
        (status, headers, String::from_utf8_lossy(&bytes).into_owned())
    }
    pub async fn send(&self, method: Method, path: &str, body: Value) -> (StatusCode, Value) {
        let (status, _, text) = self.raw(method, path, (!body.is_null()).then_some(body)).await;
        (status, serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }
    pub async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.send(Method::GET, path, Value::Null).await
    }
    pub async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.send(Method::POST, path, body).await
    }
    /// For steps that have to work before the interesting part begins.
    pub async fn does(&self, path: &str, body: Value) -> Value {
        let (status, v) = self.post(path, body).await;
        assert_eq!(status, StatusCode::OK, "{path}: {v}");
        v
    }
}

pub struct World {
    pub app: App,
    pub router: Router,
}

pub async fn world() -> World {
    let mut app = App {
        db: Db::open(None).unwrap(),
        workers: Workers::new(2),
        limiter: Arc::default(),
        nobody: "".into(),
        secure: true,
        proxy: false,
    };
    app.nobody = seal(&app, "a password of nobody".into()).await.unwrap().into();
    World { router: router(app.clone(), None), app }
}

impl World {
    pub fn stranger(&self) -> Visitor {
        Visitor { app: self.router.clone(), cookie: String::new() }
    }
    pub async fn person(&self, name: &str) -> Visitor {
        let mut v = self.stranger();
        let body = json!({ "email": format!("{name}@example.ca"), "name": name, "password": "correct horse battery" });
        let (status, headers, text) = v.raw(Method::POST, "/register", Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let cookie = headers[header::SET_COOKIE].to_str().unwrap();
        v.cookie = cookie.split(';').next().unwrap().to_string();
        v
    }
}

pub const DOUBLE: &str = "#include <stdio.h>\nint main(void) {\n    int n;\n    scanf(\"%d\", &n);\n    int twice = n * 2;\n    int *p = &twice;\n    *p = *p + 0;\n    printf(\"%d\\n\", twice);\n    return 0;\n}\n";
pub const TRIPLE: &str = "#include <stdio.h>\nint main(void) {\n    int n;\n    scanf(\"%d\", &n);\n    printf(\"%d\\n\", n * 3);\n    return 0;\n}\n";

/// A class with one instructor, one student, and one assignment with a hidden check.
pub async fn class(w: &World) -> (Visitor, Visitor, String, String) {
    let teacher = w.person("teacher").await;
    let made = teacher.does("/classes", json!({ "name": "Systems", "term": "Winter 2027" })).await;
    let student = w.person("student").await;
    let joined = student.does("/classes/join", json!({ "code": made["code"].as_str().unwrap().to_lowercase() })).await;
    assert_eq!(joined["id"], made["id"]);
    let class = made["id"].as_str().unwrap().to_string();
    let a = teacher
        .does(
            &format!("/classes/{class}/assignments"),
            json!({
                "title": "Twice, please", "text": "Read a number and print it doubled.", "start": "", "due": 4_000_000_000i64, "hidden": [1],
                "exercise": { "lang": "c", "inputs": { "stdin": "21" }, "checks": [
                    { "name": "21 gives 42", "kind": "prints", "stdin": "21", "text": "42" },
                    { "name": "a negative number", "kind": "prints", "stdin": "-4", "text": "-8" },
                    { "name": "nothing goes wrong", "kind": "clean" } ] } }),
        )
        .await;
    (teacher, student, class, a["id"].as_str().unwrap().to_string())
}

/// Hands in, opens the check, and gives back its code.
pub async fn ready(teacher: &Visitor, student: &Visitor, a: &str) -> String {
    student.does(&format!("/assignments/{a}/submissions"), json!({ "source": DOUBLE })).await;
    let r = teacher.does(&format!("/assignments/{a}/check"), json!({ "minutes": 5, "questions": 3 })).await;
    r["code"].as_str().unwrap().to_string()
}
