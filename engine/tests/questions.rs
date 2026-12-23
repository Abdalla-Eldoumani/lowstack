//! The questions have to be right about the run, and their wrong options have to come from the
//! ideas they claim to come from.

use lowstack_engine::ideas::idea;
use lowstack_engine::machine::{Inputs, Limits, Run};
use lowstack_engine::questions::{Ask, Form, Kind, Question};
use lowstack_engine::{build, Lang};

fn run(source: &str, lang: Lang) -> Run {
    let p = build(source, lang).unwrap_or_else(|e| panic!("line {}: {} {:?}", e.line, e.message, e.hint));
    Run::new(p, Inputs::default(), Limits::default(), true)
}

#[track_caller]
fn ask(source: &str, kind: Kind, line: u32, name: &str) -> Question {
    let lang = if source.contains("main(") { Lang::C } else { Lang::Asm };
    run(source, lang)
        .ask(&Ask { kind: Some(kind), line, name: name.into(), time: 0 })
        .unwrap_or_else(|| panic!("no question about line {line}"))
}

#[track_caller]
fn has(q: &Question, answer: &str, wrong: &[(&str, &str)]) {
    assert_eq!(q.answer, answer, "{}", q.prompt);
    for (text, id) in wrong {
        let v = q.mark(text);
        assert!(!v.right);
        assert_eq!(v.idea.map(|i| i.id), Some(*id), "{} answered {text}: {:?}", q.prompt, q.wrong);
    }
}

#[test]
fn passing_by_value() {
    let q = ask("void swap(int a, int b) { int t = a; a = b; b = t; }\nint main(void) {\n int x = 3, y = 9;\n swap(x, y);\n return x;\n}", Kind::Caller, 4, "x");
    has(&q, "3", &[("9", "by-reference")]);
}

#[test]
fn passing_an_address() {
    let q = ask(
        "void bump(int *p) { *p += 4; }\nint main(void) {\n int x = 3;\n bump(&x);\n return x;\n}",
        Kind::Caller,
        4,
        "x",
    );
    has(&q, "7", &[("3", "never-reaches")]);
}

#[test]
fn moving_a_pointer() {
    let q =
        ask("int main(void) {\n int a[4] = {5, 6, 7, 8};\n int *p = a;\n p++;\n return *p;\n}", Kind::Address, 4, "");
    let from = u32::from_str_radix(&q.answer[2..], 16).expect("hex") - 4;
    has(&q, &format!("{:#06x}", from + 4), &[(&format!("{:#06x}", from + 1), "one-byte-step")]);
    assert!(q.mark(&format!("{}", from + 4)).right, "decimal is fine too");
}

#[test]
fn working_out_values() {
    let q = ask(
        "int main(void) {\n int a[4] = {5, 6, 7, 8};\n int i = 1;\n int x = a[i++];\n return x + i;\n}",
        Kind::Value,
        4,
        "",
    );
    has(&q, "6", &[("5", "counts-from-one"), ("7", "new-value-first")]);
    let q = ask("int main(void) {\n int a = 2, b = 3, c = 4;\n int x = a + b * c;\n return x;\n}", Kind::Value, 3, "");
    has(&q, "14", &[("20", "left-to-right")]);
    let q =
        ask("int main(void) {\n int a = 2, b = 3, c = 4;\n int x = a + (b * c);\n return x;\n}", Kind::Value, 3, "");
    assert!(q.wrong.iter().all(|w| w.idea.as_deref() != Some("left-to-right")), "parentheses leave no room for it");
    let q = ask("int main(void) {\n int a = 7, b = 4;\n int x = a / b;\n return x;\n}", Kind::Value, 3, "");
    has(&q, "1", &[("2", "keeps-fraction")]);
    let q = ask("int main(void) {\n char c = 100;\n c = c + 100;\n return c;\n}", Kind::Value, 3, "");
    has(&q, "-56", &[("200", "never-wraps")]);
    let q = ask("int main(void) {\n int a = 6, b = 3;\n int x = a & b;\n return x;\n}", Kind::Value, 3, "");
    has(&q, "2", &[("1", "bits-are-logic")]);
    let q = ask(
        "int main(void) {\n int n = -1;\n unsigned u = 5;\n int less = n < u;\n return less;\n}",
        Kind::Value,
        4,
        "",
    );
    has(&q, "0", &[("1", "minus-is-small")]);
    let q = ask("int main(void) {\n int x = 10;\n x += 3;\n return x;\n}", Kind::Value, 3, "");
    has(&q, "13", &[("3", "adds-is-sets")]);
}

#[test]
fn following_pointers() {
    let src = "int main(void) {\n int x = 1, y = 2;\n int *p = &x;\n int *q = &y;\n *p = 5;\n p = q;\n *p = 6;\n return x + y;\n}";
    has(&ask(src, Kind::Changes, 5, ""), "x", &[("p", "moves-pointer")]);
    has(&ask(src, Kind::Target, 6, ""), "y", &[("q", "address-for-value")]);
    has(&ask(src, Kind::Changes, 7, ""), "y", &[]);
}

#[test]
fn what_a_number_looks_like_in_memory() {
    let q = ask("int main(void) {\n int n = 0x12345678;\n return n;\n}", Kind::Byte, 2, "n");
    has(&q, "0x78", &[("0x12", "big-end-first")]);
    let q = ask(
        "struct s { char a; int b; char c; };\nint main(void) {\n struct s v = {1, 2, 3};\n return v.b;\n}",
        Kind::Size,
        3,
        "",
    );
    has(&q, "12", &[("6", "no-padding")]);
}

#[test]
fn following_the_flow() {
    let src = "int sum(int n) {\n if (n == 0)\n  return 0;\n return n + sum(n - 1);\n}\nint main(void) {\n int s = 0;\n for (int i = 0; i < 3; i++)\n  s += i;\n s = sum(3);\n return s;\n}";
    has(&ask(src, Kind::Depth, 3, ""), "4", &[("1", "one-call-only")]);
    has(&ask(src, Kind::Times, 9, ""), "3", &[("4", "one-too-many")]);
    has(&ask(src, Kind::Next, 10, ""), "line 2", &[("line 11", "call-is-a-line")]);
}

#[test]
fn finding_the_line_to_blame() {
    let q = ask("int main(void) {\n int count = 0;\n int a[2] = {1, 1};\n for (int i = 0; i <= 2; i++)\n  a[i] = 9;\n return count;\n}", Kind::Culprit, 5, "");
    has(&q, "line 5", &[("line 2", "count-is-last-index")]);
}

#[test]
fn assembly() {
    let src = ".data\nv: .word 10, 20, 30\n.text\nla a0, v\nlw t0, 4(a0)\nslli t1, t0, 3\nsw t1, 8(a0)\nbeqz t0, out\nli t2, 1\nout: nop\n";
    has(&ask(src, Kind::Value, 4, ""), "0x6000", &[("10", "la-gives-value")]);
    has(&ask(src, Kind::Value, 5, ""), "20", &[("0x6004", "load-gives-address")]);
    has(&ask(src, Kind::Value, 6, ""), "160", &[("60", "shift-multiplies")]);
    has(&ask(src, Kind::Changes, 7, ""), "the word at 0x6008", &[("t1", "store-is-load")]);
    has(&ask(src, Kind::Next, 8, ""), "line 9", &[]);
}

#[test]
fn printed_answers_forgive_spacing() {
    let q = ask(
        "#include <stdio.h>\nint main(void) {\n int a = 17, b = 5;\n printf(\"%d left\\n\", a % b);\n return 0;\n}",
        Kind::Prints,
        4,
        "",
    );
    has(&q, "2 left", &[("3 left", "remainder-is-quotient")]);
    assert_eq!(q.form, Form::Text);
    assert!(q.mark(" \"2  left\\n\" ").right);
}

#[test]
fn a_wrong_idea_followed_to_the_end() {
    let swap = "#include <stdio.h>\nvoid swap(int a, int b) {\n int t = a;\n a = b;\n b = t;\n}\nint main(void) {\n int x = 3, y = 9;\n swap(x, y);\n printf(\"%d %d\\n\", x, y);\n return 0;\n}";
    has(&ask(swap, Kind::Prints, 10, ""), "3 9", &[("9 3", "by-reference")]);
    let trade = "#include <stdio.h>\nint main(void) {\n int l = 3, r = 7;\n l = r;\n r = l;\n printf(\"%d %d\\n\", l, r);\n return 0;\n}";
    has(&ask(trade, Kind::Prints, 6, ""), "7 7", &[("7 3", "all-at-once")]);
    let copy = "#include <stdio.h>\nint main(void) {\n int a = 4;\n int b = a;\n a = a + 2;\n printf(\"%d %d\\n\", a, b);\n return 0;\n}";
    has(&ask(copy, Kind::Prints, 6, ""), "6 4", &[("6 6", "stays-linked")]);
    let arrows = "#include <stdio.h>\nint main(void) {\n int x = 1, y = 2;\n int *p = &x, *q = &y;\n p = q;\n *p = 9;\n printf(\"%d %d\\n\", x, y);\n return 0;\n}";
    has(&ask(arrows, Kind::Prints, 7, ""), "1 9", &[("9 2", "arrow-copies-value")]);
    let sum = "#include <stdio.h>\nint main(void) {\n int s = 0;\n for (int i = 1; i < 5; i++)\n  s += i;\n printf(\"%d\\n\", s);\n return 0;\n}";
    has(&ask(sum, Kind::Prints, 6, ""), "10", &[("15", "one-too-many"), ("4", "adds-is-sets")]);
    let bump = "#include <stdio.h>\nvoid bump(int *n) {\n *n = *n + 1;\n}\nint main(void) {\n int x = 5;\n bump(&x);\n printf(\"%d\\n\", x);\n return 0;\n}";
    has(&ask(bump, Kind::Prints, 8, ""), "6", &[("5", "never-reaches")]);
}

/// Whatever the program, a quiz never contradicts itself.
#[test]
fn quizzes_hold_together() {
    for file in ["pointers", "structs", "control", "numbers", "library", "deep"] {
        let source =
            std::fs::read_to_string(format!("{}/tests/c/{file}.c", env!("CARGO_MANIFEST_DIR"))).expect("readable");
        let mut r = run(&source, Lang::C);
        let quiz = r.quiz(3, 12);
        assert!(quiz.len() >= 6, "{file} gives only {}", quiz.len());
        for q in &quiz {
            assert!(q.mark(&q.answer).right, "{q:?}");
            for w in &q.wrong {
                assert!(!q.mark(&w.text).right, "{q:?}");
                assert!(w.idea.as_deref().is_none_or(|i| idea(i).is_some()), "{q:?}");
            }
            let mut o = q.options(5);
            assert!(o.contains(&q.answer));
            o.dedup();
            assert_eq!(o.len(), q.wrong.len() + 1, "{q:?}");
            assert!(!q.why.is_empty());
        }
        let again: Vec<String> = r.quiz(3, 12).into_iter().map(|q| q.prompt).collect();
        assert_eq!(
            again,
            quiz.iter().map(|q| q.prompt.clone()).collect::<Vec<_>>(),
            "the same seed gives the same quiz"
        );
    }
}
