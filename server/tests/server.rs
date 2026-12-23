//! The server as a browser meets it: requests go in, and nothing else is touched.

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
struct Visitor {
    app: Router,
    cookie: String,
}

impl Visitor {
    async fn raw(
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
    async fn send(&self, method: Method, path: &str, body: Value) -> (StatusCode, Value) {
        let (status, _, text) = self.raw(method, path, (!body.is_null()).then_some(body)).await;
        (status, serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }
    async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.send(Method::GET, path, Value::Null).await
    }
    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.send(Method::POST, path, body).await
    }
    /// For steps that have to work before the interesting part begins.
    async fn does(&self, path: &str, body: Value) -> Value {
        let (status, v) = self.post(path, body).await;
        assert_eq!(status, StatusCode::OK, "{path}: {v}");
        v
    }
}

struct World {
    app: App,
    router: Router,
}

async fn world() -> World {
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
    fn stranger(&self) -> Visitor {
        Visitor { app: self.router.clone(), cookie: String::new() }
    }
    async fn person(&self, name: &str) -> Visitor {
        let mut v = self.stranger();
        let body = json!({ "email": format!("{name}@example.ca"), "name": name, "password": "correct horse battery" });
        let (status, headers, text) = v.raw(Method::POST, "/register", Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let cookie = headers[header::SET_COOKIE].to_str().unwrap();
        v.cookie = cookie.split(';').next().unwrap().to_string();
        v
    }
}

const DOUBLE: &str = "#include <stdio.h>\nint main(void) {\n    int n;\n    scanf(\"%d\", &n);\n    int twice = n * 2;\n    int *p = &twice;\n    *p = *p + 0;\n    printf(\"%d\\n\", twice);\n    return 0;\n}\n";
const TRIPLE: &str = "#include <stdio.h>\nint main(void) {\n    int n;\n    scanf(\"%d\", &n);\n    printf(\"%d\\n\", n * 3);\n    return 0;\n}\n";

/// A class with one instructor, one student, and one assignment with a hidden check.
async fn class(w: &World) -> (Visitor, Visitor, String, String) {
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

#[tokio::test]
async fn accounts() {
    let w = world().await;
    let ada = w.person("ada").await;
    let (_, me) = ada.get("/me").await;
    assert_eq!(me["user"]["email"], "ada@example.ca");
    assert_eq!(w.stranger().get("/me").await, (StatusCode::OK, json!({ "user": null, "classes": [] })));
    assert_eq!(w.stranger().get("/me/export").await.0, StatusCode::UNAUTHORIZED);

    // The same address with other capitals is the same person.
    let again = json!({ "email": "ADA@example.ca", "name": "x", "password": "correct horse battery" });
    assert_eq!(w.stranger().post("/register", again).await.0, StatusCode::CONFLICT);
    let short = json!({ "email": "b@example.ca", "name": "b", "password": "short" });
    assert_eq!(w.stranger().post("/register", short).await.0, StatusCode::BAD_REQUEST);

    // Nobody learns from the reply whether an address is known.
    let wrong = w.stranger().post("/login", json!({ "email": "ada@example.ca", "password": "nope nope nope" })).await;
    let unknown = w.stranger().post("/login", json!({ "email": "eve@example.ca", "password": "nope nope nope" })).await;
    assert_eq!(wrong, unknown);

    let (status, headers, _) = w
        .stranger()
        .raw(Method::POST, "/login", Some(json!({ "email": "Ada@Example.ca", "password": "correct horse battery" })))
        .await;
    assert_eq!(status, StatusCode::OK);
    let cookie = headers[header::SET_COOKIE].to_str().unwrap();
    for part in ["HttpOnly", "Secure", "SameSite=Lax"] {
        assert!(cookie.contains(part), "{cookie}");
    }
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");

    ada.does("/logout", json!({})).await;
    assert_eq!(ada.get("/me").await.1["user"], Value::Null);
}

#[tokio::test]
async fn a_new_password_ends_every_other_session() {
    let w = world().await;
    let ada = w.person("ada").await;
    let mut elsewhere = w.stranger();
    let old = json!({ "email": "ada@example.ca", "password": "correct horse battery" });
    let (_, headers, _) = elsewhere.raw(Method::POST, "/login", Some(old.clone())).await;
    elsewhere.cookie = headers[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_string();
    assert_eq!(elsewhere.get("/me").await.1["user"]["name"], "ada");

    let change = |old: &str, new: &str| json!({ "old": old, "new": new });
    assert_eq!(ada.post("/password", change("not this one", "a staple is new")).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(ada.post("/password", change("correct horse battery", "short")).await.0, StatusCode::BAD_REQUEST);
    ada.does("/password", change("correct horse battery", "a staple is new")).await;

    assert_eq!(ada.get("/me").await.1["user"]["name"], "ada", "whoever changed it stays signed in");
    assert_eq!(elsewhere.get("/me").await.1["user"], Value::Null);
    assert_eq!(w.stranger().post("/login", old).await.0, StatusCode::BAD_REQUEST);
    let new = json!({ "email": "ada@example.ca", "password": "a staple is new" });
    assert_eq!(w.stranger().post("/login", new).await.0, StatusCode::OK);
}

#[tokio::test]
async fn guessing_a_password_is_slowed_down() {
    let w = world().await;
    w.person("ada").await;
    let mut seen = StatusCode::OK;
    for _ in 0..12 {
        seen = w.stranger().post("/login", json!({ "email": "ada@example.ca", "password": "nope nope nope" })).await.0;
    }
    assert_eq!(seen, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn other_websites_cannot_press_buttons_here() {
    let w = world().await;
    let ada = w.person("ada").await;
    let r = Request::post("/api/classes")
        .header("host", "lowstack.test")
        .header("origin", "https://evil.example")
        .header("sec-fetch-site", "cross-site")
        .header(header::COOKIE, &ada.cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"name":"x","term":"y"}"#))
        .unwrap();
    assert_eq!(w.router.clone().oneshot(r).await.unwrap().status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn classes_are_closed_to_everybody_else() {
    let w = world().await;
    let (teacher, student, class, a) = class(&w).await;
    let eve = w.person("eve").await;
    for path in [format!("/classes/{class}"), format!("/assignments/{a}"), format!("/assignments/{a}/grades.csv")] {
        assert_eq!(eve.get(&path).await.0, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(eve.post("/classes/join", json!({ "code": "ZZZZZZ" })).await.0, StatusCode::BAD_REQUEST);

    // A student sees the class, but neither its code nor the others in it.
    let (_, seen) = student.get(&format!("/classes/{class}")).await;
    assert_eq!(seen["teaches"], false);
    assert!(seen.get("code").is_none() && seen.get("people").is_none(), "{seen}");
    let new = json!({ "title": "x", "text": "x", "start": "", "exercise": { "lang": "c", "checks": [{ "name": "x", "kind": "clean" }] } });
    assert_eq!(student.post(&format!("/classes/{class}/assignments"), new).await.0, StatusCode::NOT_FOUND);
    for path in [
        format!("/assignments/{a}/grades.csv"),
        format!("/assignments/{a}/submissions/1"),
        format!("/assignments/{a}/sittings/1"),
    ] {
        assert_eq!(student.get(&path).await.0, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(
        student.post(&format!("/assignments/{a}/check"), json!({ "minutes": 5, "questions": 2 })).await.0,
        StatusCode::NOT_FOUND
    );

    let (_, mine) = teacher.get(&format!("/classes/{class}")).await;
    assert_eq!(mine["people"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn an_assignment_can_be_changed_and_taken_into_the_next_term() {
    let w = world().await;
    let (teacher, student, class, a) = class(&w).await;
    ready(&teacher, &student, &a).await;

    let path = format!("/assignments/{a}");
    let later = json!({ "title": "Twice", "text": "One week more.", "due": 4_000_600_000i64 });
    assert_eq!(student.send(Method::PUT, &path, later.clone()).await.0, StatusCode::NOT_FOUND);
    let empty = json!({ "title": " ", "text": "x", "due": null });
    assert_eq!(teacher.send(Method::PUT, &path, empty).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(teacher.send(Method::PUT, &path, later).await.0, StatusCode::OK);
    let (_, seen) = student.get(&path).await;
    assert_eq!((&seen["title"], &seen["text"]), (&json!("Twice"), &json!("One week more.")));
    assert_eq!(seen["due"], 4_000_600_000i64);
    assert_eq!(seen["mine"]["source"], DOUBLE, "what was handed in stays");

    let next = teacher.does("/classes", json!({ "name": "Systems", "term": "Fall 2027" })).await;
    let copy = format!("/classes/{}/assignments/copy", next["id"].as_str().unwrap());
    assert_eq!(student.post(&copy, json!({ "from": class })).await.0, StatusCode::NOT_FOUND);
    let other = w.person("other").await;
    let hers = other.does("/classes", json!({ "name": "Networks", "term": "Fall 2027" })).await;
    let into = format!("/classes/{}/assignments/copy", hers["id"].as_str().unwrap());
    assert_eq!(
        other.post(&into, json!({ "from": class })).await.0,
        StatusCode::NOT_FOUND,
        "not from a stranger's class"
    );

    assert_eq!(teacher.does(&copy, json!({ "from": class })).await["copied"], 1);
    let (_, now) = teacher.get(&format!("/classes/{}", next["id"].as_str().unwrap())).await;
    let new = &now["assignments"][0];
    assert_eq!((&new["title"], &new["due"], &new["handedIn"]), (&json!("Twice"), &Value::Null, &json!(0)));
    let (_, new) = teacher.get(&format!("/assignments/{}", new["id"].as_str().unwrap())).await;
    assert_eq!((&new["hidden"], new["exercise"]["checks"].as_array().unwrap().len()), (&json!([1]), 3));
    assert!(new["check"].is_null(), "and no lab check is open");
}

#[tokio::test]
async fn programs_are_graded_here() {
    let w = world().await;
    let (teacher, student, _, a) = class(&w).await;
    let path = format!("/assignments/{a}/submissions");

    // The student is told that there is a hidden check, and never what it does.
    let (_, seen) = student.get(&format!("/assignments/{a}")).await;
    assert_eq!(seen["hiddenChecks"], 1);
    assert!(!seen.to_string().contains("negative"), "{seen}");

    // Whatever else a browser claims, only the program counts.
    let r = student.does(&path, json!({ "source": TRIPLE, "passed": 3, "report": { "passed": true } })).await;
    assert_eq!(r["report"]["passed"], false);
    assert!(!r.to_string().contains("-12"), "a hidden check gives nothing away: {r}");
    // One result for each check the student sees, in the same order, and a number for the rest.
    let shown =
        |r: &Value| r["report"]["results"].as_array().unwrap().iter().map(|o| o["passed"] == true).collect::<Vec<_>>();
    assert_eq!((shown(&r), r["report"]["hiddenPassed"].as_i64()), (vec![false, true], Some(0)), "{r}");
    let r = student.does(&path, json!({ "source": DOUBLE })).await;
    assert_eq!(r["report"]["passed"], true, "{r}");
    assert_eq!((shown(&r), r["report"]["hiddenPassed"].as_i64()), (vec![true, true], Some(1)), "{r}");

    let (_, t) = teacher.get(&format!("/assignments/{a}")).await;
    assert_eq!((t["students"][0]["passed"].as_i64(), t["students"][0]["total"].as_i64()), (Some(3), Some(3)), "{t}");
    let (_, read) = teacher.get(&format!("/assignments/{a}/submissions/{}", t["students"][0]["id"])).await;
    assert_eq!(read["source"], DOUBLE);

    let r = student.does(&path, json!({ "source": "int main(void) { return 0 }" })).await;
    assert!(r["report"]["problem"].is_object(), "{r}");
    let (_, t) = teacher.get(&format!("/assignments/{a}")).await;
    assert_eq!((t["students"][0]["passed"].as_i64(), t["students"][0]["total"].as_i64()), (Some(0), Some(3)));
}

#[tokio::test]
async fn a_program_that_never_ends_costs_little() {
    let w = world().await;
    let (_, student, _, a) = class(&w).await;
    let began = std::time::Instant::now();
    let busy = "int main(void) { unsigned int i = 0; while (1) { i = i * 7 + 1; } return 0; }";
    let r = student.does(&format!("/assignments/{a}/submissions"), json!({ "source": busy })).await;
    assert_eq!(r["report"]["passed"], false);
    assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
}

/// Hands in, opens the check, and gives back its code.
async fn ready(teacher: &Visitor, student: &Visitor, a: &str) -> String {
    student.does(&format!("/assignments/{a}/submissions"), json!({ "source": DOUBLE })).await;
    let r = teacher.does(&format!("/assignments/{a}/check"), json!({ "minutes": 5, "questions": 3 })).await;
    r["code"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn a_check_asks_about_the_student_s_own_program() {
    let w = world().await;
    let (teacher, student, _, a) = class(&w).await;
    let sit = format!("/assignments/{a}/sitting");
    assert_eq!(student.post(&sit, json!({ "code": "AAAAA" })).await.0, StatusCode::CONFLICT, "it is not open yet");
    let code = ready(&teacher, &student, &a).await;
    assert_eq!(student.post(&sit, json!({ "code": "wrong" })).await.0, StatusCode::BAD_REQUEST);

    let mut now = student.does(&sit, json!({ "code": code.to_lowercase() })).await;
    let id = now["id"].as_str().unwrap().to_string();
    let total = now["total"].as_i64().unwrap();
    assert!((1..=3).contains(&total), "{now}");
    assert_eq!(now["source"], DOUBLE);
    assert_eq!(
        now["given"],
        json!({ "call": null, "stdin": "21" }),
        "nobody can say what a run does without its input"
    );
    for n in 0..total {
        assert_eq!(now["n"], n, "{now}");
        let q = now["question"].as_object().unwrap();
        assert!(!q.contains_key("answer") && !q.contains_key("wrong") && !q.contains_key("why"), "{now}");
        if let Some(p) = now["picture"].as_object() {
            let step = p["step"].as_i64().unwrap();
            let lanes = p["lanes"].as_array().unwrap();
            assert!(
                lanes.is_empty() || lanes.iter().any(|l| l["to"].as_i64().unwrap() > step),
                "a row has a name only while its variable is there: {now}"
            );
            let changes = lanes.iter().flat_map(|l| l["changes"].as_array().unwrap());
            assert!(changes.clone().all(|c| c[0].as_i64().unwrap() <= step), "and nobody sees what comes next: {now}");
        }
        // Going back to the page changes nothing.
        assert_eq!(student.get(&format!("/sittings/{id}")).await.1["n"], n);
        let given = now["options"].get(0).cloned().unwrap_or(json!("1"));
        now = student.does(&format!("/sittings/{id}"), json!({ "n": n, "given": given })).await;
        // Sending the same answer again, or another one, changes nothing either.
        student.does(&format!("/sittings/{id}"), json!({ "n": n, "given": "something else" })).await;
    }
    assert_eq!(now["done"], true);
    assert!(now.get("review").is_none(), "answers wait until the check is closed: {now}");
    let (_, again) = student.post(&sit, json!({ "code": code })).await;
    assert_eq!(again["done"], true, "nobody sits twice");

    teacher.send(Method::DELETE, &format!("/assignments/{a}/check"), Value::Null).await;
    let (_, after) = student.get(&format!("/sittings/{id}")).await;
    assert_eq!(after["review"].as_array().unwrap().len() as i64, total);
    let who = teacher.get(&format!("/assignments/{a}")).await.1["students"][0]["id"].clone();
    let (_, seen) = teacher.get(&format!("/assignments/{a}/sittings/{who}")).await;
    assert_eq!(seen["review"], after["review"]);

    // The power went out: the instructor gives the student another go.
    let path = format!("/assignments/{a}/sittings/{who}");
    assert_eq!(teacher.send(Method::DELETE, &path, Value::Null).await.0, StatusCode::OK);
    assert_eq!(teacher.get(&path).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn many_tabs_are_one_sitting() {
    let w = world().await;
    let (teacher, student, _, a) = class(&w).await;
    let code = ready(&teacher, &student, &a).await;
    let all = (0..8).map(|_| {
        let (s, a, code) = (student.clone(), a.clone(), code.clone());
        tokio::spawn(async move { s.does(&format!("/assignments/{a}/sitting"), json!({ "code": code })).await })
    });
    let mut ids = vec![];
    for t in all.collect::<Vec<_>>() {
        ids.push(t.await.unwrap()["id"].clone());
    }
    assert!(ids.iter().all(|i| *i == ids[0]), "{ids:?}");
    let id = ids[0].as_str().unwrap();
    let all = (0..8).map(|i| {
        let (s, path) = (student.clone(), format!("/sittings/{id}"));
        tokio::spawn(async move { s.does(&path, json!({ "n": 0, "given": i.to_string() })).await })
    });
    for t in all.collect::<Vec<_>>() {
        t.await.unwrap();
    }
    let n: i64 = w.app.db.now(|c| Ok(c.query_row("SELECT count(*) FROM answers", [], |r| r.get(0))?)).unwrap();
    assert_eq!(n, 1);
}

#[tokio::test]
async fn time_runs_out() {
    let w = world().await;
    let (teacher, student, _, a) = class(&w).await;
    let code = ready(&teacher, &student, &a).await;
    let now = student.does(&format!("/assignments/{a}/sitting"), json!({ "code": code })).await;
    w.app.db.now(|c| Ok(c.execute("UPDATE sittings SET until = until - 1000", [])?)).unwrap();
    let id = now["id"].as_str().unwrap();
    let late = student.does(&format!("/sittings/{id}"), json!({ "n": 0, "given": "1" })).await;
    assert_eq!((late["done"].as_bool(), late["right"].as_i64()), (Some(true), Some(0)), "{late}");
    let kept: i64 = w.app.db.now(|c| Ok(c.query_row("SELECT count(*) FROM answers", [], |r| r.get(0))?)).unwrap();
    assert_eq!(kept, 0, "an answer that came too late was kept");
}

#[tokio::test]
async fn some_people_get_more_time() {
    let w = world().await;
    let (teacher, student, class, a) = class(&w).await;
    let code = ready(&teacher, &student, &a).await;
    let who = teacher.get(&format!("/assignments/{a}")).await.1["students"][0]["id"].clone();
    let path = format!("/classes/{class}/people/{who}");
    let minutes = async || student.get(&format!("/assignments/{a}")).await.1["check"]["minutes"].clone();
    let left = |s: &Value| s["until"].as_i64().unwrap() - s["now"].as_i64().unwrap();

    assert_eq!(minutes().await, 5);
    assert_eq!(student.send(Method::PUT, &path, json!({ "extra": 100 })).await.0, StatusCode::NOT_FOUND);
    assert_eq!(teacher.send(Method::PUT, &path, json!({ "extra": 301 })).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(teacher.send(Method::PUT, &path, json!({ "extra": 50 })).await.0, StatusCode::OK);
    assert_eq!(minutes().await, 8, "seven and a half, rounded up");
    let seen = teacher.get(&format!("/assignments/{a}")).await.1;
    assert_eq!((&seen["check"]["minutes"], &seen["check"]["longer"]), (&json!(5), &json!(1)));

    let now = student.does(&format!("/assignments/{a}/sitting"), json!({ "code": code })).await;
    assert!((475..=480).contains(&left(&now)), "{now}");
    // Somebody was forgotten and is in the middle of it.
    assert_eq!(teacher.send(Method::PUT, &path, json!({ "extra": 100 })).await.0, StatusCode::OK);
    let now = student.get(&format!("/sittings/{}", now["id"].as_str().unwrap())).await.1;
    assert!((590..=600).contains(&left(&now)), "{now}");

    assert_eq!(student.get("/me/export").await.1["classes"][0]["moreTimePercent"], 100);
    let people = teacher.get(&format!("/classes/{class}")).await.1["people"].clone();
    assert_eq!((&people[0]["extra"], &people[1]["extra"]), (&json!(0), &json!(100)));
    assert!(!student.get(&format!("/assignments/{a}")).await.1.to_string().contains("longer"));
}

#[tokio::test]
async fn grades_go_into_other_gradebooks() {
    let w = world().await;
    let (teacher, student, class, a) = class(&w).await;
    // A name can be anything, also something that a spreadsheet would run.
    let bob = w.stranger();
    let (_, headers, _) = bob
        .raw(
            Method::POST,
            "/register",
            Some(json!({ "email": "bob@example.ca", "name": "=1+1, \"Bob\"", "password": "correct horse battery" })),
        )
        .await;
    let cookie = headers[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_string();
    let bob = Visitor { cookie, ..bob };
    let code = teacher.get(&format!("/classes/{class}")).await.1["code"].clone();
    bob.does("/classes/join", json!({ "code": code })).await;
    ready(&teacher, &student, &a).await;

    let csv = |shape: &'static str| {
        let (t, a) = (teacher.clone(), a.clone());
        async move { t.raw(Method::GET, &format!("/assignments/{a}/grades.csv?for={shape}"), None).await.2 }
    };
    let plain = csv("").await;
    assert_eq!(plain.lines().count(), 3, "{plain}");
    assert!(plain.contains("\"'=1+1, \"\"Bob\"\"\",bob@example.ca,0,0,,0,0"), "{plain}");
    assert_eq!(
        csv("brightspace").await,
        "Username,Twice please check Points Grade,End-of-Line Indicator\nbob,0,#\nstudent,0,#\n"
    );
    let canvas = csv("canvas").await;
    assert!(
        canvas.starts_with("Student,ID,SIS User ID,SIS Login ID,Section,Twice please check\nPoints Possible,,,,,100\n"),
        "{canvas}"
    );
}

#[tokio::test]
async fn people_can_take_their_data_and_go() {
    let w = world().await;
    let (teacher, student, class, a) = class(&w).await;
    ready(&teacher, &student, &a).await;
    let (_, mine) = student.get("/me/export").await;
    assert_eq!(mine["submissions"][0]["source"], DOUBLE);

    assert_eq!(
        teacher.send(Method::DELETE, "/me", Value::Null).await.0,
        StatusCode::CONFLICT,
        "a class would be left without an instructor"
    );
    assert_eq!(student.send(Method::DELETE, "/me", Value::Null).await.0, StatusCode::OK);
    assert_eq!(student.get("/me").await.1["user"], Value::Null);
    let left: i64 = w.app.db.now(|c| Ok(c.query_row("SELECT count(*) FROM submissions", [], |r| r.get(0))?)).unwrap();
    assert_eq!(left, 0);
    assert_eq!(teacher.get(&format!("/classes/{class}")).await.1["people"].as_array().unwrap().len(), 1);
    assert_eq!(
        teacher.send(Method::DELETE, "/me", Value::Null).await.0,
        StatusCode::OK,
        "an empty class goes with its instructor"
    );
}

#[tokio::test]
async fn a_second_instructor() {
    let w = world().await;
    let (teacher, student, class, a) = class(&w).await;
    let people = teacher.get(&format!("/classes/{class}")).await.1["people"].clone();
    let id = |teaches: bool| people.as_array().unwrap().iter().find(|p| p["teaches"] == teaches).unwrap()["id"].clone();
    let path = format!("/classes/{class}/people/{}", id(false));
    assert_eq!(student.send(Method::PUT, &path, json!({ "teaches": true })).await.0, StatusCode::NOT_FOUND);
    assert_eq!(teacher.send(Method::PUT, &path, json!({ "teaches": true })).await.0, StatusCode::OK);
    assert_eq!(student.get(&format!("/assignments/{a}/grades.csv")).await.0, StatusCode::OK);
    let own = format!("/classes/{class}/people/{}", id(true));
    assert_eq!(teacher.send(Method::PUT, &own, json!({ "teaches": false })).await.0, StatusCode::CONFLICT);
}
