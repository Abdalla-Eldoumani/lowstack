//! The timeline has to say where every value came from, because students read it as the truth.

use lowstack_engine::lanes::Lane;
use lowstack_engine::machine::{Inputs, Limits, Run};
use lowstack_engine::{build, Lang};

fn lanes(source: &str, lang: Lang) -> Vec<Lane> {
    let p = build(source, lang).unwrap_or_else(|e| panic!("line {}: {}", e.line, e.message));
    Run::new(p, Inputs::default(), Limits::default(), true).lanes(0, 1000)
}

/// Every value of one variable and the names of what it was made from: "3 < a, 9 < b".
fn story(lanes: &[Lane], func: &str, name: &str) -> String {
    let lane = lanes.iter().find(|l| l.func == func && l.name == name).unwrap_or_else(|| panic!("no lane for {name}"));
    let named = |id: &String| lanes.iter().find(|l| l.id == *id).map_or("?", |l| l.name.as_str()).to_string();
    let one = |c: &lowstack_engine::lanes::Change| {
        let from: Vec<String> = c.3.iter().map(named).collect();
        if from.is_empty() {
            c.1.clone()
        } else {
            format!("{} < {}", c.1, from.join(" "))
        }
    };
    lane.changes.iter().filter(|c| c.2).map(one).collect::<Vec<_>>().join(", ")
}

#[test]
fn a_swap_that_does_not_swap() {
    let l = lanes("void swap(int a, int b) {\n int t = a;\n a = b;\n b = t;\n}\nint main(void) {\n int x = 3;\n int y = 9;\n swap(x, y);\n return x - y;\n}", Lang::C);
    assert_eq!(story(&l, "swap", "a"), "3 < x, 9 < b");
    assert_eq!(story(&l, "swap", "b"), "9 < y, 3 < t");
    assert_eq!(story(&l, "swap", "t"), "3 < a");
    assert_eq!(story(&l, "main", "x"), "3");
    assert_eq!(story(&l, "main", "y"), "9");
}

#[test]
fn through_a_pointer() {
    let l = lanes("void swap(int *a, int *b) {\n int t = *a;\n *a = *b;\n *b = t;\n}\nint main(void) {\n int x = 3;\n int y = 9;\n swap(&x, &y);\n return x - y;\n}", Lang::C);
    assert_eq!(story(&l, "main", "x"), "3, 9 < y");
    assert_eq!(story(&l, "main", "y"), "9, 3 < t");
    let a = l.iter().find(|l| l.func == "swap" && l.name == "a").expect("a lane");
    let x = l.iter().find(|l| l.name == "x").expect("a lane");
    assert_eq!(a.changes[0].4.as_ref(), Some(&x.id));
}

#[test]
fn what_a_function_gives_back() {
    let l = lanes("int twice(int n) {\n int r = n * 2;\n return r;\n}\nint main(void) {\n int x = 4;\n int y = 1;\n int z = twice(x) + y;\n return z;\n}", Lang::C);
    assert_eq!(story(&l, "twice", "r"), "8 < n");
    assert_eq!(story(&l, "main", "z"), "9 < y r");
}

#[test]
fn elements_of_an_array() {
    let l = lanes("int main(void) {\n int a[3] = {5, 6, 7};\n int s = 0;\n for (int i = 0; i < 3; i++)\n  s += a[i];\n return s;\n}", Lang::C);
    assert_eq!(story(&l, "main", "s"), "0, 5 < a[0], 11 < a[1], 18 < a[2]");
    // The counter only feeds itself, and a wire from a variable to itself says nothing.
    assert_eq!(story(&l, "main", "i"), "0, 1, 2, 3");
}

#[test]
fn registers_are_lanes_too() {
    let src = ".data\nv: .word 12, -3\n.text\nmain:\n la t0, v\n lw t1, 0(t0)\n lw t2, 4(t0)\n add a0, t1, t2\n ret\n";
    let l = lanes(src, Lang::Asm);
    assert_eq!(story(&l, "", "t1"), "12 < v[0]");
    assert_eq!(story(&l, "", "a0"), "9 < t1 t2");
    assert!(!l.iter().any(|l| l.name == "a7"), "a7 is only used to leave the program");
}

#[test]
fn the_way_back_is_in_the_bytes() {
    let src = "#include <string.h>\nvoid f(void) {\n char name[8];\n strcpy(name, \"Bartholomew the\");\n}\nint main(void) {\n f();\n return 0;\n}";
    let p = build(src, Lang::C).unwrap_or_else(|e| panic!("{}", e.message));
    let mut r = Run::new(p, Inputs::default(), Limits::default(), true);
    let rows = r.stack_bytes(2);
    let owners: Vec<&str> = rows.iter().filter(|b| b.func == "f").map(|b| b.owner.as_str()).collect();
    assert_eq!(owners, ["name[0]", "name[4]", "the saved frame pointer of f", "the return address of f"]);
    let back = rows.iter().find(|b| b.owner == "the return address of f").expect("a return address");
    assert_eq!(back.bytes, [b't', b'h', b'e', 0].map(Some));
}
