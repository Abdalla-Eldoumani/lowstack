//! Each mistake below is one a student makes. The machine has to notice it, on the right line,
//! and name the right variable.

use lowstack_engine::findings::Level;
use lowstack_engine::machine::{End, Inputs, Limits, Run};
use lowstack_engine::{build, Lang};

fn run(source: &str, lang: Lang) -> Run {
    let p = build(source, lang).unwrap_or_else(|e| panic!("line {}: {} {:?}", e.line, e.message, e.hint));
    Run::new(p, Inputs::default(), Limits::default(), true)
}

/// Runs C and checks the first finding: its kind, its line, and words its text must hold.
#[track_caller]
fn finds(source: &str, kind: &str, line: u32, words: &[&str]) -> Run {
    let r = run(&format!("#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n{source}"), Lang::C);
    check(&r, kind, line + 3, words);
    r
}

#[track_caller]
fn check(r: &Run, kind: &str, line: u32, words: &[&str]) {
    let f = r.findings.iter().find(|f| f.kind == kind).unwrap_or_else(|| panic!("no {kind} in {:#?}", r.findings));
    let text = format!("{} {}", f.message, f.detail);
    assert_eq!(f.line, line, "{text}");
    for w in words {
        assert!(text.contains(w), "{w:?} is missing from: {text}");
    }
}

#[test]
fn writing_past_an_array_names_the_victim() {
    finds(
        "int main(void) {\n int total = 7;\n int a[4];\n for (int i = 0; i <= 4; i++)\n  a[i] = 0;\n return total;\n}",
        "past-end",
        5,
        &["a has 4 elements", "a[4]", "total"],
    );
}

#[test]
fn writing_before_an_array() {
    finds(
        "int main(void) {\n int a[4];\n int low = 3;\n int i = -1;\n a[i] = 9;\n return low;\n}",
        "before-start",
        5,
        &["a[-1]", "low"],
    );
}

#[test]
fn reading_past_an_array() {
    finds("int main(void) {\n int a[3] = {1, 2, 3};\n int i = 5;\n return a[i];\n}", "past-end", 4, &["reads a[5]"]);
}

#[test]
fn a_string_without_room_for_its_zero() {
    finds(
        "int main(void) {\n int ok = 1;\n char s[5];\n strcpy(s, \"hello\");\n return ok;\n}",
        "past-end",
        4,
        &["strcpy writes 6 bytes", "room for 5"],
    );
}

#[test]
fn a_string_that_never_ends() {
    finds("int main(void) {\n char s[3] = {'a', 'b', 'c'};\n return strlen(s);\n}", "past-end", 3, &["zero byte", "s"]);
}

#[test]
fn an_array_inside_a_struct_has_its_own_bounds() {
    finds("struct user { char name[4]; int admin; };\nint main(void) {\n struct user u = {\"bob\", 0};\n int i = 4;\n u.name[i] = 1;\n return u.admin;\n}", "past-end", 5, &["u.name has 4 elements", "u.admin"]);
}

#[test]
fn using_memory_after_free() {
    finds(
        "int main(void) {\n int *p = malloc(8);\n *p = 1;\n free(p);\n return *p;\n}",
        "freed",
        5,
        &["freed on line 7"],
    );
}

#[test]
fn freeing_twice_and_freeing_a_local() {
    finds(
        "int main(void) {\n int *p = malloc(8);\n free(p);\n free(p);\n return 0;\n}",
        "freed-twice",
        4,
        &["already freed on line 6"],
    );
    finds("int main(void) {\n int x;\n free(&x);\n return 0;\n}", "bad-free", 3, &["address of x"]);
}

#[test]
fn losing_a_block() {
    finds(
        "int main(void) {\n int *p = malloc(8);\n p = NULL;\n return p == NULL;\n}",
        "leak",
        2,
        &["8 bytes from line 5"],
    );
}

#[test]
fn a_pointer_to_a_variable_that_is_gone() {
    finds(
        "int *f(void) {\n int n = 5;\n int *p = &n;\n return p;\n}\nint main(void) {\n int *p = f();\n return *p;\n}",
        "gone",
        8,
        &["n", "when f returned"],
    );
}

#[test]
fn a_variable_with_no_value() {
    finds("int main(void) {\n int n;\n int m = n + 1;\n return m;\n}", "not-set", 3, &["n is used here before"]);
    finds(
        "int main(void) {\n int *p = malloc(4);\n int m = *p;\n free(p);\n return m;\n}",
        "not-set",
        3,
        &["malloc gives you memory as it was left"],
    );
}

#[test]
fn a_loop_variable_is_new_every_round() {
    finds("int main(void) {\n int s = 0;\n for (int i = 0; i < 3; i++) {\n  int t;\n  if (i == 0) t = 1;\n  s += t;\n }\n return s;\n}", "not-set", 6, &["t"]);
}

#[test]
fn following_null() {
    let r = finds("int main(void) {\n int *p = NULL;\n *p = 1;\n return 0;\n}", "null", 3, &["NULL"]);
    assert_eq!(r.end, End::Fault);
}

#[test]
fn changing_text_in_quotes() {
    let r =
        finds("int main(void) {\n char *s = \"hi\";\n s[0] = 'H';\n return 0;\n}", "read-only", 3, &["double quotes"]);
    assert_eq!(r.end, End::Fault);
}

#[test]
fn numbers_that_do_not_fit() {
    finds(
        "int main(void) {\n int n = 2147483647;\n n = n + 1;\n return n < 0;\n}",
        "overflow",
        3,
        &["2147483647 + 1 is 2147483648", "-2147483648"],
    );
    finds("int main(void) {\n int a = 5, b = 0;\n return a / b;\n}", "divide", 3, &["divides by zero", "answers -1"]);
}

#[test]
fn unsigned_numbers_may_wrap() {
    let r = run(
        "int main(void) {\n unsigned n = 4294967295u;\n n = n + 1;\n char c = 100;\n c = c + 100;\n return n;\n}",
        Lang::C,
    );
    assert!(r.findings.is_empty(), "{:?}", r.findings);
}

#[test]
fn a_loop_that_cannot_end() {
    let r = finds(
        "int main(void) {\n int i = 0;\n while (i < 3) {\n  int j = i;\n  j++;\n }\n return 0;\n}",
        "endless",
        5,
        &["never ends"],
    );
    assert_eq!(r.end, End::Loop);
}

#[test]
fn recursion_that_never_stops() {
    let r = finds(
        "int f(int n) {\n return f(n + 1);\n}\nint main(void) { return f(0); }",
        "stack-full",
        2,
        &["f has called itself"],
    );
    assert_eq!(r.end, End::Fault);
}

#[test]
fn an_overwritten_return_address() {
    finds("void secret(void) { printf(\"in\\n\"); exit(0); }\nvoid greet(void) {\n int a[2];\n int i = 3;\n a[i] = (int)secret;\n}\nint main(void) { greet(); return 0; }", "return", 6, &["greet does not return", "line 8", "inside secret"]);
}

#[test]
fn correct_code_is_left_alone() {
    let r = run(
        "#include <stdlib.h>\nint main(void) {\n int a[4];\n int *end = a + 4;\n for (int *p = a; p != end; p++) *p = 1;\n int *h = malloc(16);\n if (!h) return 1;\n for (int i = 0; i < 4; i++) h[i] = a[i];\n free(h);\n free(NULL);\n return 0;\n}",
        Lang::C,
    );
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    assert_eq!(r.end, End::Exit { code: 0 });
}

#[test]
fn assembly_that_breaks_the_calling_convention() {
    let r = run("main:\n addi sp, sp, -16\n sw ra, 0(sp)\n li t0, 5\n call f\n add a0, a0, t0\n lw ra, 0(sp)\n addi sp, sp, 16\n ret\nf:\n li s1, 3\n li a0, 1\n ret\n", Lang::Asm);
    check(&r, "saved", 13, &["f returns with s1 changed"]);
    check(&r, "spoiled", 6, &["t0", "call to f"]);
}

#[test]
fn assembly_that_loses_its_way_back() {
    let r = run("main:\n call f\n li a0, 0\n ret\nf:\n ret\n", Lang::Asm);
    check(&r, "return", 4, &["line 3", "The call on line 2"]);
}

#[test]
fn assembly_that_runs_on() {
    let r = run(" li a0, 1\n call f\nf:\n addi a0, a0, 1\n ret\n", Lang::Asm);
    check(&r, "fell-into", 4, &["into f"]);
    let r = run(" li t0, 1\ng: li a0, 2\n ret\nh: call g\n ret\n", Lang::Asm);
    check(&r, "fell-into", 2, &["into g"]);
    let r = run("main:\n li a0, 1\n", Lang::Asm);
    check(&r, "no-ret", 2, &["main runs past"]);
}

#[test]
fn stepping_back_restores_everything() {
    let mut r = run("#include <stdlib.h>\nint g;\nint f(int n) { g += n; return n ? f(n - 1) : g; }\nint main(void) {\n int *p = malloc(8);\n p[1] = f(5);\n int a = p[1];\n free(p);\n return a;\n}", Lang::C);
    let last = r.steps.len() - 1;
    let forward: Vec<String> = (0..=last).map(|k| serde_json::to_string(&r.state(k)).expect("serialises")).collect();
    for k in (0..=last).rev() {
        assert_eq!(serde_json::to_string(&r.state(k)).expect("serialises"), forward[k], "step {k}");
    }
    for k in [last / 2, 0, last, 3, last - 1, 1] {
        assert_eq!(serde_json::to_string(&r.state(k)).expect("serialises"), forward[k], "step {k}");
    }
}

#[test]
fn notes_are_not_errors() {
    let r = run("#include <stdlib.h>\nint main(void) { malloc(4); return 0; }", Lang::C);
    assert!(r.findings.iter().all(|f| f.level == Level::Note), "{:?}", r.findings);
}
