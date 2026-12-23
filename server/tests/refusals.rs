//! What the server says no to. Whoever takes one of its checks away should hear about it here.

mod world;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;
use world::*;

fn task(checks: Value, more: Value) -> Value {
    let mut t = json!({ "title": "x", "text": "x", "start": "", "exercise": { "lang": "c", "checks": checks } });
    t.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    t
}
fn clean(n: usize) -> Value {
    (0..n).map(|i| json!({ "name": format!("check {i}"), "kind": "clean" })).collect()
}

#[tokio::test]
async fn only_instructors_may() {
    let w = world().await;
    let (teacher, student, class, a) = class(&w).await;
    let code = ready(&teacher, &student, &a).await;
    let sitting = student.does(&format!("/assignments/{a}/sitting"), json!({ "code": code })).await;
    let sitting = format!("/sittings/{}", sitting["id"].as_str().unwrap());
    let people = teacher.get(&format!("/classes/{class}")).await.1["people"].clone();
    let (boss, who) = (people[0]["id"].clone(), people[1]["id"].clone());
    // Eve teaches too, but not here.
    let eve = w.person("eve").await;
    let own =
        eve.does("/classes", json!({ "name": "Elsewhere", "term": "x" })).await["id"].as_str().unwrap().to_string();

    let actions = [
        (Method::GET, format!("/assignments/{a}/grades.csv"), Value::Null),
        (Method::GET, format!("/assignments/{a}/submissions/{who}"), Value::Null),
        (Method::GET, format!("/assignments/{a}/sittings/{who}"), Value::Null),
        (Method::POST, format!("/classes/{class}/assignments"), task(clean(1), json!({}))),
        (Method::POST, format!("/classes/{class}/assignments/copy"), json!({ "from": class })),
        (Method::PUT, format!("/assignments/{a}"), json!({ "title": "y", "text": "y", "due": null })),
        (Method::PUT, format!("/classes/{class}/people/{who}"), json!({ "extra": 50 })),
        (Method::POST, format!("/assignments/{a}/check"), json!({ "minutes": 9, "questions": 3 })),
        (Method::DELETE, format!("/assignments/{a}/check"), Value::Null),
        (Method::DELETE, format!("/assignments/{a}/sittings/{who}"), Value::Null),
        (Method::DELETE, format!("/assignments/{a}"), Value::Null),
        (Method::DELETE, format!("/classes/{class}/people/{who}"), Value::Null),
        (Method::DELETE, format!("/classes/{class}"), Value::Null),
    ];
    for (method, path, body) in &actions {
        // A student may leave a class, which is the same request.
        if *path != format!("/classes/{class}/people/{who}") || *method != Method::DELETE {
            assert_eq!(
                student.send(method.clone(), path, body.clone()).await.0,
                StatusCode::NOT_FOUND,
                "student: {method} {path}"
            );
        }
        assert_eq!(eve.send(method.clone(), path, body.clone()).await.0, StatusCode::NOT_FOUND, "eve: {method} {path}");
        let status = w.stranger().send(method.clone(), path, body.clone()).await.0;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "nobody: {method} {path}");
    }
    let out = format!("/classes/{class}/people/{boss}");
    assert_eq!(student.send(Method::DELETE, &out, Value::Null).await.0, StatusCode::NOT_FOUND);
    // Taking tasks out of a class needs both of them, and so does putting them into one.
    assert_eq!(
        eve.post(&format!("/classes/{own}/assignments/copy"), json!({ "from": class })).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        eve.post(&format!("/classes/{class}/assignments/copy"), json!({ "from": own })).await.0,
        StatusCode::NOT_FOUND
    );

    // What a student of the class may do, somebody else may not, even with the code from the board.
    assert_eq!(
        eve.post(&format!("/assignments/{a}/submissions"), json!({ "source": DOUBLE })).await.0,
        StatusCode::NOT_FOUND
    );
    // A wrong code gets the same answer as the right one, so nobody finds out that there is a check.
    for code in [&code, "AAAAA"] {
        let r = eve.post(&format!("/assignments/{a}/sitting"), json!({ "code": code })).await;
        assert_eq!(r.0, StatusCode::NOT_FOUND, "{code}: {}", r.1);
    }
    assert_eq!(eve.get(&sitting).await.0, StatusCode::NOT_FOUND);
    assert_eq!(eve.post(&sitting, json!({ "n": 0, "given": "1" })).await.0, StatusCode::NOT_FOUND);

    // How many have handed in is for the instructor.
    let list = student.get(&format!("/classes/{class}")).await.1["assignments"][0].clone();
    assert!(list.get("handedIn").is_none() && list.get("checked").is_none(), "{list}");

    // None of that left a trace, and whoever teaches here may do all of it.
    assert_eq!(student.get(&sitting).await.1["n"], 0);
    for (method, path, body) in &actions {
        assert_eq!(
            teacher.send(method.clone(), path, body.clone()).await.0,
            StatusCode::OK,
            "teacher: {method} {path}"
        );
    }
}

#[tokio::test]
async fn forms_that_make_no_sense() {
    let w = world().await;
    let (teacher, student, class, a) = class(&w).await;
    let bad = StatusCode::BAD_REQUEST;

    let password = "correct horse battery";
    let long = format!("{}@example.ca", "x".repeat(200));
    for email in ["", "x", "x@", "@example.ca", "x@example", "a b@example.ca", &long] {
        let r = w.stranger().post("/register", json!({ "email": email, "name": "x", "password": password })).await;
        assert_eq!(r.0, bad, "{email}: {}", r.1);
    }
    for name in ["", "   ", &"x".repeat(81)] {
        let r = w
            .stranger()
            .post("/register", json!({ "email": "x@example.ca", "name": name, "password": password }))
            .await;
        assert_eq!(r.0, bad, "{name}: {}", r.1);
    }

    for (name, term) in [("", "x"), ("x", " "), (&*"x".repeat(121), "x"), ("x", &*"x".repeat(41))] {
        assert_eq!(teacher.post("/classes", json!({ "name": name, "term": term })).await.0, bad, "{name}, {term}");
    }

    let new = format!("/classes/{class}/assignments");
    for (what, t) in [
        ("no check", task(json!([]), json!({}))),
        ("too many checks", task(clean(31), json!({}))),
        ("a check without a name", task(json!([{ "name": " ", "kind": "clean" }]), json!({}))),
        ("nothing to see", task(clean(2), json!({ "hidden": [0, 1] }))),
        ("a long first version", task(clean(1), json!({ "start": "x".repeat(40_001) }))),
        ("a long description", task(clean(1), json!({ "text": "x".repeat(20_001) }))),
    ] {
        assert_eq!(teacher.post(&new, t).await.0, bad, "{what}");
    }

    let hand_in = format!("/assignments/{a}/submissions");
    for source in [" \n", &"x".repeat(40_001)] {
        assert_eq!(student.post(&hand_in, json!({ "source": source })).await.0, bad);
    }
    for (minutes, questions) in [(0, 3), (91, 3), (5, 0), (5, 9)] {
        let r = teacher
            .post(&format!("/assignments/{a}/check"), json!({ "minutes": minutes, "questions": questions }))
            .await;
        assert_eq!(r.0, bad, "{minutes} minutes, {questions} questions: {}", r.1);
    }

    let r = student.post(&hand_in, json!({ "source": DOUBLE, "more": "x".repeat(200_000) })).await;
    assert_eq!(r.0, StatusCode::PAYLOAD_TOO_LARGE);

    // People who are not in the class cannot be changed or removed, and the only instructor cannot leave.
    let nobody = format!("/classes/{class}/people/999999");
    assert_eq!(teacher.send(Method::PUT, &nobody, json!({ "extra": 50 })).await.0, StatusCode::NOT_FOUND);
    assert_eq!(teacher.send(Method::DELETE, &nobody, Value::Null).await.0, StatusCode::NOT_FOUND);
    let boss = teacher.get(&format!("/classes/{class}")).await.1["people"][0]["id"].clone();
    let own = format!("/classes/{class}/people/{boss}");
    assert_eq!(teacher.send(Method::DELETE, &own, Value::Null).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn a_class_has_an_end() {
    let w = world().await;
    let (teacher, _, class, _) = class(&w).await;
    let fill = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 199)
                INSERT INTO assignments SELECT 'filler' || i, class, title, text, start, exercise, hidden, due, made FROM n, (SELECT * FROM assignments LIMIT 1)";
    assert_eq!(w.app.db.now(move |c| Ok(c.execute(fill, [])?)).unwrap(), 199);
    assert_eq!(
        teacher.post(&format!("/classes/{class}/assignments"), task(clean(1), json!({}))).await.0,
        StatusCode::CONFLICT
    );
    let next =
        teacher.does("/classes", json!({ "name": "Next", "term": "x" })).await["id"].as_str().unwrap().to_string();
    let copy = format!("/classes/{next}/assignments/copy");
    assert_eq!(teacher.does(&copy, json!({ "from": class })).await["copied"], 200);
    assert_eq!(teacher.post(&copy, json!({ "from": class })).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn a_check_is_taken_in_order_and_while_it_is_open() {
    let w = world().await;
    let (teacher, student, class, a) = class(&w).await;
    let code = ready(&teacher, &student, &a).await;
    let sit = format!("/assignments/{a}/sitting");
    let mut now = student.does(&sit, json!({ "code": code })).await;
    let path = format!("/sittings/{}", now["id"].as_str().unwrap());
    let kept =
        || w.app.db.now(|c| Ok(c.query_row("SELECT count(*) FROM answers", [], |r| r.get::<_, i64>(0))?)).unwrap();

    // The second question cannot be answered before the first one.
    assert_eq!(student.does(&path, json!({ "n": 1, "given": "1" })).await["n"], 0);
    assert_eq!(student.post(&path, json!({ "n": 0, "given": "x".repeat(2001) })).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(kept(), 0);
    // A question with choices comes with its choices, and no other one does.
    let mut forms = vec![];
    while now["done"] != true {
        let choice = now["question"]["form"] == "choice";
        assert_eq!(now["options"].is_array(), choice, "{now}");
        forms.push(choice);
        now = student.does(&path, json!({ "n": now["n"], "given": "1" })).await;
    }
    assert_eq!(kept(), forms.len() as i64);
    assert!(forms.contains(&true), "this program should lead to a question with choices: {forms:?}");

    // Bob comes after the check was closed, and Zoe has handed in nothing worth a question.
    let join = teacher.get(&format!("/classes/{class}")).await.1["code"].clone();
    let (bob, zoe) = (w.person("bob").await, w.person("zoe").await);
    for v in [&bob, &zoe] {
        v.does("/classes/join", json!({ "code": join })).await;
    }
    assert_eq!(bob.post(&sit, json!({ "code": code })).await.0, StatusCode::BAD_REQUEST, "nothing handed in");
    zoe.does(&format!("/assignments/{a}/submissions"), json!({ "source": "int main(void) { return 0; }" })).await;
    assert_eq!(zoe.post(&sit, json!({ "code": code })).await.0, StatusCode::CONFLICT, "too short to ask about");
    bob.does(&format!("/assignments/{a}/submissions"), json!({ "source": DOUBLE })).await;
    teacher.send(Method::DELETE, &format!("/assignments/{a}/check"), Value::Null).await;
    assert_eq!(bob.post(&sit, json!({ "code": code })).await.0, StatusCode::CONFLICT, "closed");
}

#[tokio::test]
async fn nobody_can_do_things_all_the_time() {
    let w = world().await;
    let (teacher, student, class, a) = class(&w).await;
    let id = |v: &Visitor| {
        let v = v.clone();
        async move { v.get("/me").await.1["user"]["id"].as_i64().unwrap() }
    };
    let (boss, who) = (id(&teacher).await, id(&student).await);
    let mail = json!({ "email": "new@example.ca", "name": "x", "password": "correct horse battery" });
    let limits = [
        ("register ".to_string(), 300, w.stranger(), "/register".to_string(), mail.clone()),
        ("logins ".into(), 400, w.stranger(), "/login".into(), mail),
        (
            "login student@example.ca".into(),
            10,
            student.clone(),
            "/password".into(),
            json!({ "old": "x", "new": "correct horse battery" }),
        ),
        (format!("class {boss}"), 20, teacher.clone(), "/classes".into(), json!({ "name": "x", "term": "x" })),
        (format!("join {who}"), 10, student.clone(), "/classes/join".into(), json!({ "code": "ZZZZZZ" })),
        (
            format!("assignment {boss}"),
            60,
            teacher.clone(),
            format!("/classes/{class}/assignments"),
            task(clean(1), json!({})),
        ),
        (
            format!("copy {boss}"),
            10,
            teacher.clone(),
            format!("/classes/{class}/assignments/copy"),
            json!({ "from": class }),
        ),
        (
            format!("submit {who}"),
            12,
            student.clone(),
            format!("/assignments/{a}/submissions"),
            json!({ "source": DOUBLE }),
        ),
        (format!("sit {who}"), 10, student.clone(), format!("/assignments/{a}/sitting"), json!({ "code": "AAAAA" })),
    ];
    for (key, burst, visitor, path, body) in limits {
        // Somebody has been here just now, as often as is allowed.
        while w.app.limiter.take(key.clone(), burst, 0).is_ok() {}
        let (status, headers, _) = visitor.raw(Method::POST, &path, Some(body)).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{key}: {path}");
        assert_eq!(headers["retry-after"], "10");
    }
}

#[tokio::test]
async fn an_address_is_counted_where_it_is() {
    let mut w = world().await;
    w.app.proxy = true;
    let router = lowstack_server::app::router(w.app.clone(), None);
    let ask = |said: &str| {
        let r = Request::post("/api/login")
            .header("host", "lowstack.test")
            .header("x-forwarded-for", said)
            .header("content-type", "application/json")
            .body(Body::from(r#"{"email":"x@example.ca","password":"x"}"#))
            .unwrap();
        let router = router.clone();
        async move { router.oneshot(r).await.unwrap().status() }
    };
    for place in ["203.0.113.7", "2001:db8:1:2::"] {
        while w.app.limiter.take(format!("logins {place}"), 400, 0).is_ok() {}
    }
    let (often, wrong) = (StatusCode::TOO_MANY_REQUESTS, StatusCode::BAD_REQUEST);
    assert_eq!(ask("203.0.113.7").await, often);
    assert_eq!(ask("198.51.100.1, 203.0.113.7").await, often, "only our own proxy is believed");
    assert_eq!(ask("::ffff:203.0.113.7").await, often, "the same address, written in another way");
    assert_eq!(ask("2001:db8:1:2:aaaa::1").await, often, "one home has many addresses");
    assert_eq!(ask("2001:db8:1:3::1").await, wrong);
    assert_eq!(ask("203.0.113.8").await, wrong);
}
