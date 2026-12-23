//! What a student reads when a check fails, and what counts as a pass.

use lowstack_engine::grade::{grade, show_call, Exercise};
use lowstack_engine::machine::{Arg, Call};

fn exercise(checks: &str) -> Exercise {
    serde_json::from_str(&format!(r#"{{"lang":"c","checks":{checks}}}"#)).expect("a well-formed exercise")
}

fn details(source: &str, checks: &str) -> Vec<(bool, String)> {
    let main = if source.contains("main") { "" } else { "\nint main(void) { return 0; }" };
    let r = grade(&format!("{source}{main}"), &exercise(checks));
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
fn a_program_that_does_not_compile_gets_no_marks() {
    let r = grade("int swap(int *a) { return a }", &exercise(SWAPPED));
    assert!(!r.passed && r.results.is_empty());
    assert_eq!(r.problem.map(|p| p.line), Some(1));
}
