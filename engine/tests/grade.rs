//! What a student reads when a check fails, and what counts as a pass.

use lowstack_engine::grade::{grade, show_call, Exercise};
use lowstack_engine::machine::{Arg, Call};

fn exercise(checks: &str) -> Exercise {
    serde_json::from_str(&format!(r#"{{"lang":"c","checks":{checks}}}"#)).expect("a well-formed exercise")
}

fn details(source: &str, checks: &str) -> Vec<(bool, String)> {
    let r = grade(source, &exercise(checks));
    assert!(r.problem.is_none(), "{:?}", r.problem);
    r.results.into_iter().map(|o| (o.passed, o.detail)).collect()
}

const SWAPPED: &str =
    r#"[{"name":"swaps","kind":"leaves","call":{"name":"swap","args":[[-4],[80]]},"arg":0,"want":[80]}]"#;

#[test]
fn a_variable_somebody_points_to_is_called_by_a_name() {
    let broken = "void swap(int *a, int *b) { int *t = a; a = b; b = t; }";
    let text = "swap(&x, &y) with x = -4 and y = 80 should leave x at 80, and leaves it at -4.";
    assert_eq!(details(broken, SWAPPED), [(false, text.to_string())]);
    let right = "void swap(int *a, int *b) { int t = *a; *a = *b; *b = t; }";
    assert!(details(right, SWAPPED)[0].0);
}

/// A task about functions can be handed in without main, and one that prints cannot.
#[test]
fn functions_need_no_main() {
    let twice = r#"[{"name":"twice","kind":"returns","call":{"name":"twice","args":[4]},"value":8},{"name":"clean","kind":"clean"}]"#;
    let source = "int twice(int x) { return 2 * x; }\n";
    assert_eq!(details(source, twice)[0], (true, "twice(4) gives 8.".into()));
    let with_main = format!("{source}int main(void) {{ return twice(3); }}\n");
    assert_eq!(details(&with_main, twice)[0], (true, "twice(4) gives 8.".into()));
    let problem = |source: &str, checks: &str| grade(source, &exercise(checks)).problem.map(|p| p.message);
    assert_eq!(problem("", twice).as_deref(), Some("There is no function here yet."));
    let prints = r#"[{"name":"hi","kind":"prints","text":"hi"}]"#;
    assert_eq!(problem(source, prints).as_deref(), Some("This program has no main function."));
}

#[test]
fn an_array_is_written_out() {
    let clear =
        r#"[{"name":"clears","kind":"leaves","call":{"name":"clear","args":[[5,6,7],3]},"arg":0,"want":[0,0,0]}]"#;
    let short = "void clear(int *a, int n) { for (int i = 1; i < n; i++) a[i] = 0; }";
    assert_eq!(
        details(short, clear),
        [(false, "clear({5, 6, 7}, 3) should leave {0, 0, 0}, and leaves {5, 0, 0}.".to_string())]
    );
    let one = Call { name: "largest".into(), args: vec![Arg::Ints(vec![5]), Arg::Int(1)] };
    assert_eq!(show_call(&one), "largest({5}, 1)");
}

#[test]
fn a_function_that_never_returns_fails_and_says_why() {
    let checks = r#"[{"name":"counts","kind":"returns","call":{"name":"count","args":[3]},"value":3}]"#;
    let r = &details("int count(int n) { while (n > 0) { } return n; }", checks)[0];
    assert!(!r.0);
    assert!(r.1.starts_with("count(3): "), "{}", r.1);
}

#[test]
fn a_right_result_with_a_memory_error_is_not_clean() {
    let checks = r#"[{"name":"adds","kind":"returns","call":{"name":"sum","args":[[1,2,3],3]},"value":6},{"name":"clean","kind":"clean"}]"#;
    let source = "int sum(int *a, int n) { int s = 0; for (int i = 0; i <= n; i++) if (i < n || a[i] < 0) s += i < n ? a[i] : 0; return s; }";
    let r = details(source, checks);
    assert!(r[0].0, "{}", r[0].1);
    assert!(!r[1].0, "reading a[3] went unnoticed");
}

#[test]
fn spaces_at_the_end_of_a_line_do_not_count_and_others_do() {
    let checks = r#"[{"name":"prints","kind":"prints","text":"7 3\n"}]"#;
    let main = |s: &str| format!("#include <stdio.h>\nint main(void) {{ printf(\"{s}\"); return 0; }}");
    assert!(details(&main("7 3  \\n"), checks)[0].0);
    assert!(details(&main("7 3"), checks)[0].0);
    assert!(!details(&main("7  3\\n"), checks)[0].0);
}

#[test]
fn numbers_with_a_fraction_go_in_and_come_out() {
    let checks = r#"[
        {"name":"mean","kind":"returns","call":{"name":"mean","args":[[7,8,9,6],4]},"value":7.5},
        {"name":"half","kind":"returns","call":{"name":"half","args":[3]},"value":1.5},
        {"name":"scales","kind":"leaves","call":{"name":"scale","args":[[1.5,-2.0],2,2.0]},"arg":0,"want":[3.0,-4]}]"#;
    let right = "double mean(int *a, int n) { double s = 0; for (int i = 0; i < n; i++) s += a[i]; return s / n; }
        float half(float x) { return x / 2; }
        void scale(double *a, int n, double by) { for (int i = 0; i < n; i++) a[i] *= by; }";
    assert!(details(right, checks).iter().all(|r| r.0), "{:?}", details(right, checks));
    let wrong = "int mean(int *a, int n) { int s = 0; for (int i = 0; i < n; i++) s += a[i]; return s / n; }
        float half(int x) { return x / 2; }
        void scale(double *a, int n, double by) { a[0] *= by; }";
    let said: Vec<String> = details(wrong, checks).into_iter().map(|r| r.1).collect();
    assert_eq!(
        said,
        [
            "mean({7, 8, 9, 6}, 4) should give 7.5, and gives 7.",
            "half(3) should give 1.5, and gives 1.0.",
            "scale({1.5, -2.0}, 2, 2.0) should leave {3.0, -4.0}, and leaves {3.0, -2.0}.",
        ]
    );
}

#[test]
fn a_note_from_the_compiler_costs_nothing_and_arrives() {
    let checks = r#"[{"name":"f","kind":"returns","call":{"name":"f","args":[1]},"value":3}]"#;
    let r = grade("int f(int x) { return x + (2 ^ 0); }\nint main(void) { return 0; }", &exercise(checks));
    assert!(r.passed);
    assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
}

#[test]
fn a_program_that_does_not_compile_gets_no_marks() {
    let r = grade("int swap(int *a) { return a }", &exercise(SWAPPED));
    assert!(!r.passed && r.results.is_empty());
    assert_eq!(r.problem.map(|p| p.line), Some(1));
}

#[test]
fn a_comparison_that_stops_early_takes_different_times() {
    let checks = r#"[{"name": "even", "kind": "even", "calls": [
        {"name": "same", "args": ["aaaa", "door"]}, {"name": "same", "args": ["doaa", "door"]}]}]"#;
    let early = "int same(char *a, char *b) {
        for (int i = 0; i < 4; i++) if (a[i] != b[i]) return 0;
        return 1;
    }";
    let whole = "int same(char *a, char *b) {
        int other = 0;
        for (int i = 0; i < 4; i++) other |= a[i] ^ b[i];
        return other == 0;
    }";
    let (passed, why) = details(early, checks).remove(0);
    assert!(!passed && why.contains("takes"), "{why}");
    assert!(details(whole, checks).remove(0).0);
}

#[test]
fn a_sign_can_be_forbidden_and_a_counter_still_counts() {
    let checks = r#"[{"name": "no plus", "kind": "avoids", "word": "+ - +="}]"#;
    let count = "int main(void) { int a = 0; for (int i = 0; i < 3; i++) a |= 1 << i; return a; }";
    assert!(details(count, checks).remove(0).0);
    let (passed, why) = details("int main(void) { int a = 1; return a + 1; }", checks).remove(0);
    assert!(!passed && why.contains('+'), "{why}");
}

#[test]
fn a_board_that_never_rests_is_checked_to_the_end() {
    let source = r#"#include "board.h"
    int main(void) { while (1) LEDS = MILLIS / 1000 % 2; }"#;
    let checks = r#"[{"name": "lights", "kind": "leds", "at": [[500, 0], [1500, 1], [4500, 0]]}]"#;
    let mut ex = exercise(checks);
    ex.millis = 5000;
    let report = grade(source, &ex);
    assert!(report.passed, "{:?}", report.results);
}
