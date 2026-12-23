//! The screen, the work a run takes, and the world outside the board.

use lowstack_engine::grade::{grade, Exercise};
use lowstack_engine::machine::{End, Inputs, Limits, Run};
use lowstack_engine::{build, Lang};

fn program(source: &str) -> String {
    format!("#include <board.h>\n#include <string.h>\n{source}")
}

fn run(source: &str, inputs: &str, millis: u32) -> Run {
    let p = build(&program(source), Lang::C).unwrap_or_else(|e| panic!("line {}: {}", e.line, e.message));
    let inputs: Inputs = serde_json::from_str(inputs).expect("inputs");
    Run::new(p, inputs, Limits { millis, ..Limits::default() }, true)
}

fn check(source: &str, inputs: &str, millis: u32, checks: &str) -> Vec<(bool, String)> {
    let e = format!(r#"{{"lang":"c","inputs":{inputs},"millis":{millis},"checks":{checks}}}"#);
    let e: Exercise = serde_json::from_str(&e).expect("a well-formed exercise");
    let r = grade(&program(source), &e);
    assert!(r.problem.is_none(), "{:?}", r.problem);
    r.results.into_iter().map(|o| (o.passed, o.detail)).collect()
}

#[test]
fn a_dot_is_a_byte() {
    let source = "int main(void) {\n SCREEN[0][1] = 4;\n SCREEN[31][31] = 15;\n sleep_ms(5);\n unsigned char *p = SCREEN[1];\n p[2] = SCREEN[0][1];\n return SCREEN[1][2];\n}";
    let r = run(source, "{}", 1000);
    assert_eq!(r.end, End::Exit { code: 4 });
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    let dots: Vec<_> = r.dots.iter().map(|d| (d.1, d.2)).collect();
    assert_eq!(dots, [(1, 4), (1023, 15), (34, 4)]);
    assert_eq!((r.screen_at(1)[1], r.screen_at(4)[34], r.screen_at(6)[34]), (4, 0, 4));
    assert!(r.overview().screen);
}

#[test]
fn drawing_beside_the_screen_is_caught() {
    let r = run("int main(void) {\n for (int x = 0; x <= 32; x++) SCREEN[31][x] = 1;\n return 0;\n}", "{}", 1000);
    assert!(r.findings[0].message.contains("SCREEN"), "{}", r.findings[0].message);
    // Setting a dot to the colour it has already changes nothing, and neither does clearing twice.
    let r = run("int main(void) {\n SCREEN[3][3] = 7;\n memset(SCREEN, 0, sizeof SCREEN);\n memset(SCREEN, 0, sizeof SCREEN);\n return sizeof SCREEN / 4;\n}", "{}", 1000);
    assert_eq!((r.dots.len(), r.end), (2, End::Exit { code: 256 }));
}

#[test]
fn a_picture_is_checked_dot_by_dot() {
    let source = "int main(void) {\n for (int i = 0; i < 3; i++) SCREEN[i][i] = 12;\n return 0;\n}";
    let right = r#"[{"name":"line","kind":"screen","ms":50,"rows":["c..",".c.","?.c"]}]"#;
    assert!(check(source, "{}", 100, right)[0].0);
    let wrong = r#"[{"name":"line","kind":"screen","ms":50,"rows":["c..",".4."]}]"#;
    let text = "After 50 ms the dot at SCREEN[1][1] should be 4, which is red, and it is 12, which is bright red.";
    assert_eq!(check(source, "{}", 100, wrong), [(false, text.to_string())]);
}

/// Along the rows a line of memory is used 16 times before the next one is needed, and down the
/// columns only once.
#[test]
fn walking_down_the_columns_goes_to_memory_every_time() {
    let sum = |cell: &str| {
        run(&format!("int a[32][32];\nint main(void) {{\n int s = 0;\n for (int i = 0; i < 32; i++)\n for (int j = 0; j < 32; j++) s += {cell};\n return s;\n}}"), "{}", 1000).work
    };
    let (rows, columns) = (sum("a[i][j]"), sum("a[j][i]"));
    assert_eq!((rows.instructions, rows.reads), (columns.instructions, columns.reads));
    assert!((64..70).contains(&rows.misses), "{}", rows.misses);
    assert!((1024..1030).contains(&columns.misses), "{}", columns.misses);
}

#[test]
fn work_has_a_limit() {
    let slow =
        "int length(const char *s) {\n int n = 0;\n for (unsigned i = 0; i < strlen(s); i++) n++;\n return n;\n}";
    let fast = "int length(const char *s) {\n return strlen(s);\n}";
    let checks = r#"[{"name":"fast","kind":"work","call":{"name":"length","args":["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"]},"instructions":200}]"#;
    let r = check(slow, "{}", 100, checks);
    assert!(!r[0].0 && r[0].1.starts_with("It takes 2,") && r[0].1.ends_with("get by with 200."), "{}", r[0].1);
    assert!(check(fast, "{}", 100, checks)[0].0);
}

const ROOM: &str = r#"{"world":{"kind":"room","start":150,"outside":100,"power":300,"slow":4000,"noise":3}}"#;

#[test]
fn a_heater_warms_the_room() {
    let keep =
        |body: &str| format!("int main(void) {{\n while (1) {{\n int t = SENSOR;\n {body}\n sleep_ms(10);\n }}\n}}");
    let checks = r#"[{"name":"warm","kind":"keeps","from":4000,"to":20000,"low":185,"high":215},{"name":"calm","kind":"switches","most":45}]"#;
    let nervous = check(&keep("LEDS = t < 200;"), ROOM, 20_000, checks);
    assert!(nervous[0].0, "{}", nervous[0].1);
    assert!(!nervous[1].0, "{}", nervous[1].1);
    let calm = check(&keep("if (t < 190) LEDS = 1; if (t > 210) LEDS = 0;"), ROOM, 20_000, checks);
    assert!(calm.iter().all(|c| c.0), "{calm:?}");
    let cold = check(&keep("LEDS = 0;"), ROOM, 20_000, checks);
    assert!(cold[0].1.starts_with("After 4000 ms the sensor is at 11"), "{}", cold[0].1);
}

#[test]
fn a_cart_rolls_on() {
    let world = r#"{"world":{"kind":"cart","start":100,"force":400,"slow":1500,"noise":0}}"#;
    let r = run("int main(void) {\n LEDS = 1;\n sleep_ms(1000);\n LEDS = 0;\n int here = SENSOR;\n sleep_ms(3000);\n return SENSOR - here;\n}", world, 9000);
    let at = |ms: u32| r.levels.iter().rev().find(|l| l.0 <= ms).expect("a level").1;
    assert!(at(500) > 130 && at(1000) > 200 && at(4000) > at(1000) + 200, "{} {} {}", at(500), at(1000), at(4000));
    assert_eq!(r.end, End::Exit { code: at(4000) - at(1000) });
}

/// Watching live shows the same as a run that is worked out in one go.
#[test]
fn a_live_run_does_the_same() {
    let source = "int main(void) {\n int x = 0;\n while (1) {\n if (BUTTONS & 1) { SCREEN[0][x] = 0; x = (x + 1) % 32; }\n SCREEN[0][x] = 7;\n LEDS = x;\n sleep_ms(20);\n }\n}";
    let whole = run(source, r#"{"events":[{"ms":0,"buttons":1}]}"#, 1000);
    let p = build(&program(source), Lang::C).expect("it builds");
    let mut live = Run::live(p, Inputs::default());
    for ms in (16..=1000).step_by(16) {
        assert!(live.advance(ms * 1000, 1));
    }
    assert!(live.steps.len() < 3, "nothing is kept");
    let seen = |r: &Run| r.dots.iter().filter(|d| d.0 < 980_000).copied().collect::<Vec<_>>();
    assert_eq!(seen(&live), seen(&whole));
    assert!(!whole.dots.is_empty());
}
