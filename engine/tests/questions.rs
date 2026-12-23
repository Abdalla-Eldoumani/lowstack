//! The questions have to be right about the run, and their wrong options have to come from the
//! ideas they claim to come from.

use lowstack_engine::ideas::idea;
use lowstack_engine::machine::{Arg, Call, Inputs, Limits, Run};
use lowstack_engine::questions::{Ask, Form, Kind, Question};
use lowstack_engine::{build, build_for, Lang};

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
    has(&q, "line 5", &[("line 2", "only-what-it-names")]);
}

#[test]
fn assembly() {
    let src = ".data\nv: .word 10, 20, 30\n.text\nla a0, v\nlw t0, 4(a0)\nslli t1, t0, 3\nsw t1, 8(a0)\nbeqz t0, out\nli t2, 1\nout: nop\n";
    has(&ask(src, Kind::Value, 4, ""), "0x6000", &[("10", "la-gives-value")]);
    has(&ask(src, Kind::Value, 5, ""), "20", &[("0x6004", "load-gives-address")]);
    has(&ask(src, Kind::Value, 6, ""), "160", &[("60", "shift-multiplies")]);
    has(&ask(src, Kind::Changes, 7, ""), "v[2], at 0x6008", &[("t1", "store-is-load")]);
    has(&ask(src, Kind::Next, 8, ""), "line 9", &[]);
}

#[test]
fn the_way_back() {
    let once = "main:\n li a0, 5\n call double\n ret\ndouble:\n add a0, a0, a0\n ret\n";
    has(&ask(once, Kind::Next, 7, ""), "line 4", &[("none, the program is over", "ret-knows")]);
    // main has lost its own way back, so its ret leads to itself.
    let q = ask(once, Kind::Next, 4, "");
    has(&q, "line 4", &[("none, the program is over", "ret-knows")]);
    assert!(!q.prompt.contains("time"), "{} says that the line runs again", q.prompt);
}

#[test]
fn registers_after_a_call() {
    let src = "main:\n addi sp, sp, -16\n sw ra, 12(sp)\n li t0, 100\n li a0, 7\n call square\n add a0, a0, t0\n lw ra, 12(sp)\n addi sp, sp, 16\n ret\nsquare:\n mul t0, a0, a0\n mv a0, t0\n ret\n";
    has(&ask(src, Kind::Value, 7, ""), "98", &[("149", "t-survives")]);
    let src = "main:\n li a0, 10\n li a1, 4\n sub a0, a0, a1\n ret\n";
    has(&ask(src, Kind::Value, 4, ""), "6", &[("-6", "sub-backwards")]);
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

/// The last line of `body` prints. Returns what it prints and what each wrong idea expects.
fn printed(body: &str) -> Question {
    let src = format!("#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n{body}");
    let line = src.lines().position(|l| l.contains("printf")).expect("a printf") as u32 + 1;
    ask(&src, Kind::Prints, line, "")
}

#[test]
fn ideas_about_memory_acted_out() {
    let q = printed("int main(void) {\n int *a = malloc(4);\n *a = 40;\n free(a);\n int *b = malloc(4);\n *b = 3;\n printf(\"%d\\n\", *a);\n free(b);\n return 0;\n}");
    has(&q, "3", &[("40", "mine-after-free")]);
    let q = printed("int main(void) {\n int *a = malloc(4);\n free(a);\n printf(\"%s\\n\", a == NULL ? \"NULL\" : \"an address\");\n return 0;\n}");
    has(&q, "an address", &[("NULL", "free-clears")]);
    let q = printed("int *f(void) {\n int n = 7;\n int *p = &n;\n return p;\n}\nint g(void) {\n int a = 1000;\n return a;\n}\nint main(void) {\n int *p = f();\n g();\n printf(\"%d\\n\", *p);\n return 0;\n}");
    has(&q, "1000", &[("7", "locals-last")]);
    let q = printed("int main(void) {\n int open = 0;\n char name[8];\n strcpy(name, \"Alexandra\");\n printf(\"%d\\n\", open != 0);\n return 0;\n}");
    has(&q, "1", &[("0", "only-what-it-names")]);
    let q = printed("struct s { char a[4]; char b[4]; };\nint main(void) {\n struct s s;\n memcpy(s.a, \"abcd\", 4);\n strcpy(s.b, \"xyz\");\n printf(\"%s\\n\", s.a);\n return 0;\n}");
    has(&q, "abcdxyz", &[("abcd", "stays-inside")]);
}

#[test]
fn ideas_about_numbers_acted_out() {
    let q = printed("int main(void) {\n unsigned char c = 250;\n for (int i = 0; i < 6; i++)\n  c++;\n printf(\"%d\\n\", c);\n return 0;\n}");
    has(&q, "0", &[("256", "never-wraps")]);
    let q = printed("int main(void) {\n unsigned int room = 3;\n int want = -1;\n printf(\"%s\\n\", want < room ? \"fits\" : \"too big\");\n return 0;\n}");
    has(&q, "too big", &[("fits", "minus-is-small")]);
    let q = printed("int main(void) {\n int year = 2026;\n unsigned char *p = (unsigned char *)&year;\n printf(\"%d %d\\n\", p[0], p[1]);\n return 0;\n}");
    has(&q, "234 7", &[("0 0", "big-end-first")]);
}

#[test]
fn ideas_about_fractions() {
    let mean = "int main(void) {\n int sum = 30, n = 4;\n double m = sum / n;\n return m > 7;\n}";
    has(&ask(mean, Kind::Value, 3, ""), "7.0", &[("7.5", "keeps-fraction")]);
    let heat = "int main(void) {\n int c = 25;\n double f = 9 / 5 * c + 32;\n return f > 60;\n}";
    has(&ask(heat, Kind::Value, 3, ""), "57.0", &[("77", "keeps-fraction")]);
    let half = "int main(void) {\n double half = 1 / 2;\n return half > 0;\n}";
    has(&ask(half, Kind::Value, 2, ""), "0.0", &[("0.5", "keeps-fraction")]);
    let cut = "int main(void) {\n double x = 2.75;\n int n = x;\n return n;\n}";
    has(&ask(cut, Kind::Value, 3, ""), "2", &[("3", "cast-rounds")]);
    let q = printed("int main(void) {\n double price = 19.99;\n int cents = price * 100;\n printf(\"%d\\n\", cents);\n return 0;\n}");
    has(&q, "1998", &[("1999", "tenth-is-exact")]);
    let q = printed("int main(void) {\n double s = 0.1 + 0.2;\n printf(\"%s\\n\", s == 0.3 ? \"same\" : \"different\");\n return 0;\n}");
    has(&q, "different", &[("same", "tenth-is-exact")]);
    let q = printed("int main(void) {\n int side = 5;\n printf(\"%d\\n\", side ^ 2);\n return 0;\n}");
    has(&q, "7", &[("25", "hat-is-power")]);
    let grow = "void grow(double x) { x = x * 2; }\nint main(void) {\n double p = 1.5;\n grow(p);\n return p > 2;\n}";
    has(&ask(grow, Kind::Caller, 4, "p"), "1.5", &[("3", "by-reference")]);
}

#[test]
fn nobody_is_asked_for_sixteen_digits() {
    let third = "int main(void) {\n double x = 1;\n double y = x / 3;\n y = y + 0.1;\n return y > 0;\n}";
    let mut r = run(third, Lang::C);
    assert!(r.ask(&Ask { kind: Some(Kind::Value), line: 3, name: String::new(), time: 0 }).is_none());
    let loads = ".data\nv: .double 0.5, 0.25\n.text\nmain:\n la t0, v\n fld ft0, 0(t0)\n fld ft1, 8(t0)\n fadd.d fa0, ft0, ft1\n fsd fa0, 0(t0)\n li a0, 0\n ret\n";
    let mut r = run(loads, Lang::Asm);
    for q in (0..40).flat_map(|seed| r.quiz(seed, 5)) {
        assert!(!(6..=8).contains(&q.line) || q.kind != Kind::Value, "{}: {}", q.prompt, q.answer);
    }
}

#[test]
fn a_function_that_calls_itself_is_not_a_loop() {
    let q = printed("void show(int n) {\n if (n == 0)\n  return;\n show(n - 1);\n printf(\"%d \", n);\n}\nint main(void) {\n show(4);\n return 0;\n}");
    has(&q, "1", &[("4", "starts-over")]);
}

#[test]
fn a_question_says_which_statement_it_means() {
    // The first line of a `for` holds three. "Line 3 for the first time" could be any of them.
    let sum = "int main(void) {\n int s = 0;\n for (int i = 0; i < 4; i++)\n  s += i;\n return s;\n}";
    let mut r = run(sum, Lang::C);
    let all: Vec<Question> = (0..60).flat_map(|seed| r.quiz(seed, 4)).filter(|q| q.line == 3).collect();
    let steps: Vec<&Question> = all.iter().filter(|q| q.kind == Kind::Value).collect();
    assert!(steps.iter().any(|q| q.prompt.starts_with("`i++` on line 3 is about to run for the ")), "{steps:?}");
    let tests: Vec<&Question> = all.iter().filter(|q| q.kind == Kind::Next).collect();
    assert!(tests.iter().all(|q| q.prompt.starts_with("`i < 4` on line 3 is about to be tested ")), "{tests:?}");
}

#[test]
fn a_pointer_to_a_struct_leads_to_all_of_it() {
    let up = "struct spot { int x; int y; };\nvoid up(struct spot *p) {\n p->y = 5;\n}\nint main(void) {\n struct spot a = {1, 2};\n int *first = &a.x;\n up(&a);\n return *first;\n}";
    let q = ask(up, Kind::Changes, 3, "");
    has(&q, "a.y in main", &[]);
    assert!(q.why.contains("`p` holds the address of `a` in `main`"), "{}", q.why);
    has(&ask(up, Kind::Target, 7, ""), "a.x", &[]);
}

#[test]
fn nobody_can_know_when_a_button_is_read() {
    let press = "#include <board.h>\nint main(void) {\n int n = 0;\n for (int i = 0; i < 5; i++) {\n  if (BUTTONS & 1)\n   n++;\n  sleep_ms(10);\n }\n return n;\n}";
    let mut r = run(press, Lang::C);
    for q in (0..40).flat_map(|seed| r.quiz(seed, 5)) {
        assert_ne!(q.line, 5, "{}", q.prompt);
    }
}

/// What line `line` prints, and what somebody with the idea would expect there.
#[track_caller]
fn expects(source: &str, line: u32, answer: &str, wrong: &str, id: &str) {
    has(&ask(&format!("#include <stdio.h>\n{source}"), Kind::Prints, line, ""), answer, &[(wrong, id)]);
}

#[test]
fn questions_that_store_or_are_answered_twice() {
    let source = "int main(void) {\n int x = 5, n = 0;\n if (x = 3)\n  n = 1;\n printf(\"%d %d\\n\", x, n);\n}";
    expects(source, 6, "3 1", "5 0", "equals-asks");
    let source = "int main(void) {\n int x = 9;\n if (0 < x < 5)\n  x = 1;\n printf(\"%d\\n\", x);\n}";
    expects(source, 6, "1", "9", "between");
    let q = ask("int main(void) {\n int x = 9;\n int in = 0 < x < 5;\n return in;\n}", Kind::Value, 3, "");
    has(&q, "1", &[("0", "between")]);
    let source = "int main(void) {\n int s = 90, p = 0;\n if (s >= 80) p += 1;\n else if (s >= 60) p += 2;\n else if (s >= 40) p += 4;\n printf(\"%d\\n\", p);\n}";
    expects(source, 7, "1", "7", "every-else-runs");
}

#[test]
fn where_a_switch_and_a_loop_go_on() {
    let source = "int main(void) {\n int n = 0;\n switch (1) {\n case 1: n += 1;\n case 2: n += 2;\n break;\n case 3: n += 4;\n }\n printf(\"%d\\n\", n);\n}";
    expects(source, 10, "3", "1", "case-stops");
    let source = "int main(void) {\n int n = 0;\n for (int i = 0; i < 6; i++) {\n if (i == 2) continue;\n n += i;\n }\n printf(\"%d\\n\", n);\n}";
    expects(source, 8, "13", "1", "break-is-continue");
    let source = "int main(void) {\n int n = 0, a[2] = {0, 7};\n if (a[0] && n++) n = 9;\n printf(\"%d\\n\", n);\n}";
    expects(source, 5, "0", "1", "both-sides-run");
}

#[test]
fn bits_and_bytes_read_wrongly() {
    let q = ask("int main(void) {\n int x = 3;\n int off = x & 4 == 0;\n return off;\n}", Kind::Value, 3, "");
    has(&q, "0", &[("1", "bits-come-first")]);
    let q = ask("int main(void) {\n int n = 3;\n int x = 1 << n + 1;\n return x;\n}", Kind::Value, 3, "");
    has(&q, "16", &[("9", "bits-come-first")]);
    let q = ask("int main(void) {\n int n = 3;\n int x = 1 << (n + 1);\n return x;\n}", Kind::Value, 3, "");
    assert!(q.wrong.iter().all(|w| w.idea.as_deref() != Some("bits-come-first")), "parentheses leave no room for it");
    let source = "int main(void) {\n char c[2] = \"\\xf0\";\n printf(\"%d\\n\", c[0]);\n}";
    expects(source, 4, "-16", "240", "bytes-are-positive");
    let q = ask(".data\nb: .byte 200\n.text\nmain:\n la t0, b\n lb a0, 0(t0)\n ret\n", Kind::Value, 6, "");
    has(&q, "-56", &[("200", "bytes-are-positive")]);
}

#[test]
fn texts_and_tables_read_wrongly() {
    let source = "#include <string.h>\nint main(void) {\n char a[] = \"cat\", b[] = \"cat\";\n int same = a == b;\n printf(\"%d\\n\", same);\n}";
    expects(source, 6, "0", "1", "text-compares");
    let without = source.replace("#include <string.h>\n", "\n");
    expects(&without, 6, "0", "1", "text-compares");
    let source = "#include <string.h>\nint main(void) {\n int n = strlen(\"cat\");\n printf(\"%d\\n\", n);\n}";
    expects(source, 5, "3", "4", "counts-the-zero");
    let source = "#include <string.h>\nint main(void) {\n int same = strcmp(\"cat\", \"cat\") == 0;\n printf(\"%d\\n\", same);\n}";
    expects(source, 5, "1", "0", "same-is-one");
    let source = "int main(void) {\n int a[3] = {5, 6, 7};\n int *p = a;\n *p++;\n printf(\"%d %d\\n\", a[0], *p);\n}";
    expects(source, 6, "5 6", "6 6", "star-plus");
    let source = "int main(void) {\n int a[3][3] = {{1, 2, 3}, {4, 5, 6}, {7, 8, 9}};\n printf(\"%d\\n\", a[0][2]);\n}";
    expects(source, 4, "3", "7", "columns-first");
    let q =
        ask("int main(void) {\n int a[2][2] = {{1, 2}, {3, 4}};\n int x = a[1][0];\n return x;\n}", Kind::Value, 3, "");
    has(&q, "3", &[("2", "columns-first")]);
}

#[test]
fn a_static_variable_keeps_its_value() {
    let source = "int next(void) {\n static int n = 4;\n n++;\n return n;\n}\nint main(void) {\n next();\n next();\n printf(\"%d\\n\", next());\n}";
    let source = source.replace("printf(\"%d\\n\", next());", "int x = next();\n printf(\"%d\\n\", x);");
    expects(&source, 11, "7", "5", "starts-fresh");
}

#[test]
fn what_a_function_gives_back() {
    let q = ask(
        "int middle(int a, int b) {\n return a + (b - a) / 2;\n}\nint main(void) {\n return middle(10, 21);\n}",
        Kind::Returns,
        2,
        "",
    );
    has(&q, "15", &[]);
    assert_eq!(q.prompt, "Line 2 is about to run. What does `middle` give back?");
    assert_eq!(q.why, "`return a + (b - a) / 2`: at that moment `a` is 10 and `b` is 21. So `middle` gives back 15.");
    let q = ask(
        "int tens(int n) {\n return (n >> 4) * 10 + (n & 15);\n}\nint main(void) {\n return tens(0x59);\n}",
        Kind::Returns,
        2,
        "",
    );
    has(&q, "59", &[]);
    let q = ask(
        "double mean(int sum, int n) {\n return sum / n;\n}\nint main(void) {\n double m = mean(7, 2);\n return m;\n}",
        Kind::Returns,
        2,
        "",
    );
    has(&q, "3.0", &[("3.5", "keeps-fraction")]);
    // The answer of a call that waits for another one is there all the same.
    let mut r = run(
        "int f(int n) {\n if (n == 0) return 1;\n return n * f(n - 1);\n}\nint main(void) {\n return f(4);\n}",
        Lang::C,
    );
    let q = r.ask(&Ask { kind: Some(Kind::Returns), line: 3, name: String::new(), time: 2 }).expect("a question");
    has(&q, "6", &[]);
    // A function that is tried out on its own has nobody to go back to.
    let call = Call { name: "half".into(), args: vec![Arg::Int(9)] };
    let inputs = Inputs { trial: Some(call), ..Inputs::default() };
    let source = "int half(int n) {\n return n / 2 + 1;\n}\n";
    let p = build_for(source, Lang::C, &inputs).unwrap();
    let mut r = Run::new(p, inputs, Limits::default(), true);
    let q =
        r.quiz(1, 2).into_iter().find(|q| q.kind == Kind::Returns).expect("a question about the only line there is");
    has(&q, "5", &[]);
    // Nothing to work out, and more than anybody wants to work out.
    for f in ["return n;", "return 7;", "return n * 1000000;"] {
        let source = format!("int f(int n) {{\n {f}\n}}\nint main(void) {{\n return f(2) > 0;\n}}");
        assert!(run(&source, Lang::C)
            .ask(&Ask { kind: Some(Kind::Returns), line: 2, name: String::new(), time: 0 })
            .is_none());
    }
}
