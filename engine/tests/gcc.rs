//! Runs the same C through GCC and QEMU and through this engine, and compares what comes out.
//! The programs are the files in `c/` and a stream of random ones. Needs
//! `riscv64-unknown-elf-gcc`, picolibc and `qemu-riscv32`; without them the tests say so and pass.
//! `FUZZ=2000 cargo test --release --test gcc` runs more random programs than the default.

use lowstack_engine::machine::{End, Inputs, Limits, Run};
use lowstack_engine::{build, Lang};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PICOLIBC: &str = "/usr/lib/picolibc/riscv64-unknown-elf";

fn here(p: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(p)
}

fn have_tools() -> bool {
    let ok = |c: &str| Command::new(c).arg("--version").output().is_ok_and(|o| o.status.success());
    let all = ok("riscv64-unknown-elf-gcc") && ok("qemu-riscv32") && Path::new(PICOLIBC).exists();
    if !all {
        eprintln!("skipped: riscv64-unknown-elf-gcc, picolibc or qemu-riscv32 is not installed");
    }
    all
}

/// Output and exit code from the real compiler, run by QEMU. Nothing if GCC itself crashes, as
/// version 13 does at `if ((_Bool)(1, 2) + 0u)`.
fn reference(name: &str, source: &Path, opt: &str, stdin: &str) -> Option<(String, i32)> {
    let elf = std::env::temp_dir().join(format!("lowstack-{}-{name}{opt}.elf", std::process::id()));
    let gcc = Command::new("riscv64-unknown-elf-gcc")
        // char is signed here, as it is on the x86 machines most courses use.
        .args([opt, "-march=rv32im", "-mabi=ilp32", "-fsigned-char", "-ffp-contract=off", "-w", "-nostdlib"])
        .args(["-isystem", &format!("{PICOLIBC}/include"), "-Wl,--defsym=_ctype_b=_ctype_-127", "-o"])
        .args([elf.as_path(), &here("runtime.c"), source])
        .args(["libm.a", "libc.a"].map(|l| format!("{PICOLIBC}/lib/rv32im/ilp32/{l}")))
        .arg("-lgcc")
        .output()
        .expect("gcc runs");
    let said = String::from_utf8_lossy(&gcc.stderr);
    if said.contains("internal compiler error") {
        return None;
    }
    assert!(gcc.status.success(), "{name}: {said}");
    let mut child =
        Command::new("qemu-riscv32").arg(&elf).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("qemu runs");
    child.stdin.take().expect("piped").write_all(stdin.as_bytes()).ok();
    let out = child.wait_with_output().expect("qemu ends");
    std::fs::remove_file(&elf).ok();
    Some((String::from_utf8_lossy(&out.stdout).into_owned(), out.status.code().unwrap_or(-1)))
}

fn ours(name: &str, source: &str, stdin: &str) -> (String, i32, Run) {
    let p = build(source, Lang::C)
        .unwrap_or_else(|e| panic!("{name}:{}:{}: {} {:?}\n{source}", e.line, e.col, e.message, e.hint));
    let limits = Limits { steps: 2_000_000, instructions: 200_000_000, ..Limits::default() };
    let r = Run::new(p, Inputs { stdin: stdin.into(), ..Inputs::default() }, limits, false);
    let code = match r.end {
        End::Exit { code } => code & 255,
        ref e => panic!("{name} ended with {e:?}: {:?}", r.findings),
    };
    (String::from_utf8_lossy(&r.out).into_owned(), code, r)
}

#[test]
fn written_programs_agree() {
    if !have_tools() {
        return;
    }
    let stdin = "12 34 word\nrest of it\n";
    for f in std::fs::read_dir(here("c")).expect("test programs") {
        let path = f.expect("entry").path();
        let name = path.file_stem().expect("name").to_string_lossy().into_owned();
        let source = std::fs::read_to_string(&path).expect("readable");
        let (out, code, run) = ours(&name, &source, stdin);
        for opt in ["-O0", "-O2"] {
            assert_eq!(Some((out.clone(), code)), reference(&name, &path, opt, stdin), "{name} {opt}");
        }
        let wrong: Vec<_> = run.findings.iter().filter(|f| f.kind != "leak").collect();
        assert!(wrong.is_empty(), "{name} is correct C, but: {wrong:?}");
    }
}

#[test]
fn random_programs_agree() {
    if !have_tools() {
        return;
    }
    let n: u64 = std::env::var("FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(25);
    let first: u64 = std::env::var("SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    for seed in first..first + n {
        let source = Maker::program(seed);
        // Twelve values in flight at once is more than the compiler keeps. It says so.
        if build(&source, Lang::C).is_err_and(|e| e.message.contains("nested too deeply")) {
            continue;
        }
        let path = std::env::temp_dir().join(format!("lowstack-fuzz-{}-{seed}.c", std::process::id()));
        std::fs::write(&path, &source).expect("writable");
        let (out, code, run) = ours(&format!("seed {seed}"), &source, "");
        let opt = if seed % 2 == 0 { "-O0" } else { "-O2" };
        let Some(want) = reference(&format!("seed{seed}"), &path, opt, "") else {
            continue;
        };
        assert_eq!((out, code), want, "seed {seed} {opt}\n{source}");
        assert!(run.findings.is_empty(), "seed {seed} is correct C, but: {:?}\n{source}", run.findings);
        let open = run.p.warnings.iter().find(|w| w.message.contains("C does not say"));
        assert!(open.is_none(), "seed {seed} leaves nothing open, but: {open:?}\n{source}");
        std::fs::remove_file(&path).ok();
    }
}

#[test]
fn assembler_encodes_like_gnu() {
    if !have_tools() {
        return;
    }
    let path = here("asm/every.s");
    let o = std::env::temp_dir().join(format!("lowstack-{}-every", std::process::id()));
    let object = o.with_extension("o");
    let binary = o.with_extension("bin");
    let run = |c: &mut Command| assert!(c.status().expect("binutils runs").success());
    // Without -mno-relax the GNU assembler leaves branches for the linker to finish.
    run(Command::new("riscv64-unknown-elf-as")
        .args(["-march=rv32imfd", "-mabi=ilp32", "-mno-relax", "-o"])
        .args([&object, &path]));
    run(Command::new("riscv64-unknown-elf-objcopy").args(["-O", "binary", "-j", ".text"]).args([&object, &binary]));
    let want: Vec<u32> = std::fs::read(&binary)
        .expect("readable")
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes(c.try_into().expect("four bytes")))
        .collect();
    let source = std::fs::read_to_string(&path).expect("readable");
    let p = build(&source, Lang::Asm).unwrap_or_else(|e| panic!("line {}: {}", e.line, e.message));
    for (i, w) in want.iter().enumerate() {
        let pc = lowstack_engine::program::TEXT + 4 * i as u32;
        assert_eq!(p.ins[i].encode(), *w, "instruction {i}, here {}", p.ins[i].show(pc));
    }
    std::fs::remove_file(object).ok();
    std::fs::remove_file(binary).ok();
}

/// Writes random C with no undefined or unspecified behaviour in it.
struct Maker {
    seed: u64,
    out: String,
    /// Loop counters in scope, which nothing else may change.
    counters: usize,
    /// Extra block variables in scope.
    extra: usize,
    in_function: bool,
    /// In a function whose only whole number is y.
    in_real: bool,
}

macro_rules! put {
    ($m:expr, $($t:tt)*) => {{
        let line = format!($($t)*);
        $m.line(line)
    }};
}

const TYPES: [&str; 7] = ["int", "unsigned", "char", "unsigned char", "short", "unsigned short", "bool"];

impl Maker {
    fn program(seed: u64) -> String {
        let mut m = Maker {
            seed: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
            out: String::new(),
            counters: 0,
            extra: 0,
            in_function: false,
            in_real: false,
        };
        m.out.push_str(
            "#include <math.h>\n#include <stdio.h>\n#include <stdbool.h>\nstruct pair { char c; int n; unsigned short h; int list[3]; };\n\
             int i0 = 3, i1 = -7, i2;\nunsigned u0 = 9, u1 = 0xdeadbeef;\nchar c0 = 'x';\nunsigned char b0 = 200;\nshort s0 = -300;\nunsigned short h0 = 65000;\n\
             int a[8] = {1, -2, 3, -4};\nunsigned char b[8];\nshort s[4][3];\nstruct pair g[3] = {{1, 2, 3, {4, 5, 6}}};\n\
             struct mixed { char c; double v; float f; int n; };\ndouble d0 = 1.5, d1 = -0.25, d[4] = {1.25, -2, 0.1};\n\
             float e0 = 3.1f;\nstruct mixed m[2] = {{1, 0.5, 2.5f, 3}};\n\
             double fit(double x) { return x > 1e6 || x < -1e6 || x != x ? 1 : x; }\n\
             struct pair both(int x, int y) { return (struct pair){x, y, x ^ y, {y}}; }\n\n",
        );
        for f in 0..3 {
            m.function(f);
            m.real_function(f);
        }
        for p in 0..2 {
            put!(m, "void act{p}(int x, unsigned y, int *q, struct pair *r) {{");
            m.block(1, 3, p);
            m.out.push_str("}\n\n");
        }
        m.out.push_str(
            "int main(void) {\n    int x = 5;\n    unsigned y = 77;\n    int *q = a;\n    struct pair *r = g;\n",
        );
        m.block(1, 9, 2);
        m.out.push_str(
            "    printf(\"%d %d %d %u %u %d %d %d %d\\n\", i0, i1, i2, u0, u1, c0, b0, s0, h0);\n\
             \x20   for (int k = 0; k < 8; k++) printf(\"%d %d \", a[k], b[k]);\n\
             \x20   for (int k = 0; k < 12; k++) printf(\"%d \", s[k / 3][k % 3]);\n\
             \x20   for (int k = 0; k < 3; k++) printf(\"%d %d %d %d %d %d \", g[k].c, g[k].n, g[k].h, g[k].list[0], g[k].list[1], g[k].list[2]);\n\
             \x20   printf(\"%.15g %.15g %.9g \", d0, d1, e0);\n\
             \x20   for (int k = 0; k < 4; k++) printf(\"%.15g \", d[k]);\n\
             \x20   for (int k = 0; k < 2; k++) printf(\"%d %.15g %.9g %d \", m[k].c, m[k].v, m[k].f, m[k].n);\n\
             \x20   printf(\"%d %u\\n\", x, y);\n    return i0 & 63;\n}\n",
        );
        m.out
    }

    fn line(&mut self, s: String) {
        self.out.push_str(&s);
        self.out.push('\n');
    }

    fn pick(&mut self, n: u64) -> u64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 20) % n
    }

    /// A function that only looks at its arguments, so it can be called anywhere.
    fn function(&mut self, f: usize) {
        self.in_function = true;
        put!(self, "int f{f}(int x, unsigned y, char z) {{");
        put!(self, "    int v = {};", self.expr(2));
        put!(self, "    for (int k0 = 0; k0 < {}; k0++) {{", self.pick(4) + 1);
        self.counters = 1;
        put!(self, "        if ({}) v = {};", self.expr(2), self.expr(2));
        put!(self, "        x = {};\n    }}", self.expr(2));
        self.counters = 0;
        put!(self, "    return {};\n}}\n", self.expr(2));
        self.in_function = false;
    }

    /// The same for numbers with a fraction.
    fn real_function(&mut self, f: usize) {
        (self.in_function, self.in_real) = (true, true);
        put!(self, "double mean{f}(double x, int y, float z) {{");
        put!(self, "    double v = {};", self.real(2));
        put!(self, "    for (int k0 = 0; k0 < {}; k0++) {{", self.pick(3) + 1);
        put!(self, "        if ({} < {}) v = {};", self.real(1), self.real(1), self.real(2));
        put!(self, "        z = {};\n    }}", self.real(2));
        put!(self, "    return fit(v) + {};\n}}\n", self.real(2));
        (self.in_function, self.in_real) = (false, false);
    }

    fn block(&mut self, depth: usize, n: u64, level: usize) {
        for _ in 0..self.pick(n) + 1 {
            self.statement(depth, level);
        }
    }

    fn statement(&mut self, depth: usize, level: usize) {
        let pad = "    ".repeat(depth);
        let deep = depth > 3;
        match self.pick(if deep { 7 } else { 20 }) {
            14 => {
                let (l, e) = (self.real_place(), self.real(3));
                put!(self, "{pad}{l} = fit({e});");
            }
            15 => {
                let (l, e) = (["d0", "d1", "e0", "m[1].v", "m[0].f"][self.pick(5) as usize], self.real(1));
                match self.pick(4) {
                    0 => put!(self, "{pad}{l}++;"),
                    1 => put!(self, "{pad}{} = {l}--;", if l == "d1" { "d0" } else { "d1" }),
                    k => put!(self, "{pad}{l} {} {e};", ["+=", "*="][k as usize - 2]),
                }
                put!(self, "{pad}{l} = fit({l});");
            }
            16 => {
                let (l, e) = (self.place(), self.real(2));
                match self.pick(3) {
                    0 => put!(
                        self,
                        "{pad}i1 = {} & 0xffff; i1 {}= {}.75;",
                        self.expr(1),
                        ["+", "-", "*"][self.pick(3) as usize],
                        self.pick(9)
                    ),
                    _ => put!(self, "{pad}{l} = (int)fit({e});"),
                }
            }
            17 => {
                let (x, y) = (self.real(2), self.real(1));
                put!(
                    self,
                    "{pad}if ({x} {} {y}) printf(\"%.9g\\n\", {});",
                    ["<", ">=", "==", "&&"][self.pick(4) as usize],
                    self.real(2)
                );
            }
            18 => {
                let (l, i, e) = (self.pair_literal(2), self.expr(1), self.expr(1));
                match self.pick(3) {
                    0 => put!(self, "{pad}g[({i}) & 1] = {l};"),
                    1 => put!(self, "{pad}*r = {l};"),
                    _ => put!(self, "{pad}g[2] = both({i}, {e});"),
                }
            }
            19 => {
                // Lists without the braces of their inner parts, and with some values left out.
                let kind = self.pick(3);
                let n = self.pick(if kind == 2 { 4 } else { 6 }) + 1;
                let list: Vec<String> = (0..n).map(|_| self.expr(1)).collect();
                let (list, i) = (list.join(", "), self.expr(1));
                match kind {
                    0 => put!(self, "{pad}{{ int t[2][3] = {{{list}}}; i1 = t[({i}) & 1][{}]; }}", self.pick(3)),
                    1 => put!(self, "{pad}{{ struct pair t[2] = {{{list}}}; i1 = t[({i}) & 1].n; g[0] = t[0]; }}"),
                    _ => put!(self, "{pad}{{ int t[3][2] = {{{{{i}}}, {list}}}; i2 = t[{}][1]; }}", self.pick(3)),
                }
            }
            0..=2 => {
                let (l, e) = (self.place(), self.expr(3));
                put!(self, "{pad}{l} = {e};");
            }
            3 | 4 => {
                let l = self.place();
                // Unsigned on the right keeps every one of these free of signed overflow.
                let (op, e) = match self.pick(9) {
                    0 => ("+=", format!("(unsigned)({})", self.expr(2))),
                    1 => ("-=", format!("(unsigned)({})", self.expr(2))),
                    2 => ("*=", format!("(unsigned)({})", self.expr(1))),
                    3 => ("&=", self.expr(2)),
                    4 => ("|=", self.expr(2)),
                    5 => ("^=", self.expr(2)),
                    6 => ("/=", format!("(({}) & 15) + 1u", self.expr(1))),
                    7 => ("%=", format!("(({}) & 15) + 1u", self.expr(1))),
                    _ => (">>=", format!("({}) & 7", self.expr(1))),
                };
                put!(self, "{pad}{l} {op} {e};");
            }
            5 => {
                let l = ["u0", "u1", "b0", "h0", "c0", "s0", "b[3]", "g[1].h", "y"][self.pick(9) as usize];
                let op = ["++", "--"][self.pick(2) as usize];
                if self.pick(2) == 0 {
                    put!(self, "{pad}{l}{op};")
                } else {
                    put!(self, "{pad}i2 = {op}{l};")
                };
            }
            6 => {
                match self.pick(3) {
                    0 => put!(self, "{pad}g[{}] = g[{}];", self.pick(3), self.pick(3)),
                    1 => put!(self, "{pad}q = &a[({}) & 7];", self.expr(1)),
                    _ => put!(self, "{pad}r = g + (({}) & 1);", self.expr(1)),
                };
            }
            7 | 8 => {
                let c = self.expr(3);
                put!(self, "{pad}if ({c}) {{");
                self.block(depth + 1, 2, level);
                if self.pick(2) == 0 {
                    put!(self, "{pad}}} else {{");
                    self.block(depth + 1, 2, level);
                }
                put!(self, "{pad}}}");
            }
            9 | 10 => {
                let k = self.counters;
                put!(self, "{pad}for (int k{k} = 0; k{k} < {}; k{k}++) {{", self.pick(5) + 1);
                self.counters += 1;
                self.block(depth + 1, 3, level);
                if self.pick(3) == 0 {
                    let word = ["break", "continue"][self.pick(2) as usize];
                    let c = self.expr(1);
                    put!(self, "{pad}    if ({c}) {word};");
                    self.statement(depth + 1, level);
                }
                self.counters -= 1;
                put!(self, "{pad}}}");
            }
            11 => {
                let e = self.expr(2);
                put!(self, "{pad}switch (({e}) & 3) {{");
                for c in 0..3 {
                    put!(self, "{pad}case {c}:");
                    self.statement(depth + 1, level);
                    if self.pick(3) > 0 {
                        put!(self, "{pad}    break;");
                    }
                }
                put!(self, "{pad}default:");
                self.statement(depth + 1, level);
                put!(self, "{pad}}}");
            }
            12 => {
                let (t, v) = (TYPES[self.pick(7) as usize], self.extra);
                let e = self.expr(2);
                put!(self, "{pad}{{\n{pad}    {t} w{v} = {e};");
                self.extra += 1;
                self.block(depth + 1, 2, level);
                self.extra -= 1;
                put!(self, "{pad}    i1 = w{v};\n{pad}}}");
            }
            _ if level > 0 => {
                let (x, y) = (self.expr(2), self.expr(2));
                put!(
                    self,
                    "{pad}act{}({x}, {y}, &a[{}], &g[{}]);",
                    self.pick(level as u64),
                    self.pick(8),
                    self.pick(3)
                );
            }
            _ => {
                let e = self.expr(3);
                put!(self, "{pad}printf(\"%d\\n\", (int)({e}));");
            }
        }
    }

    fn place(&mut self) -> String {
        match self.pick(17) {
            0 => "i0".into(),
            1 => "i1".into(),
            2 => "u0".into(),
            3 => "u1".into(),
            4 => "c0".into(),
            5 => "b0".into(),
            6 => "s0".into(),
            7 => "h0".into(),
            8 => format!("a[({}) & 7]", self.expr(1)),
            9 => format!("b[({}) & 7]", self.expr(1)),
            10 => format!("s[({}) & 3][{}]", self.expr(1), self.pick(3)),
            11 => format!("g[{}].{}", self.pick(3), ["c", "n", "h"][self.pick(3) as usize]),
            12 => format!("r->list[({}) & 1]", self.expr(1)),
            13 => "*q".into(),
            14 => "r->n".into(),
            15 => "x".into(),
            _ => "y".into(),
        }
    }

    fn real_place(&mut self) -> String {
        match self.pick(7) {
            0 | 1 => "d0".into(),
            2 => "d1".into(),
            3 => "e0".into(),
            4 => format!("m[{}].v", self.pick(2)),
            5 => format!("m[{}].f", self.pick(2)),
            _ => format!("d[({}) & 3]", self.expr(1)),
        }
    }

    fn pair_literal(&mut self, depth: usize) -> String {
        let (x, y, z) = (self.expr(depth), self.expr(depth), self.expr(depth));
        match self.pick(3) {
            0 => format!("(struct pair){{{x}, {y}, {z}, {{{}, 5}}}}", self.pick(9)),
            1 => format!("(struct pair){{.n = {x}, .h = {y}, .list[1] = {z}}}"),
            _ => format!("(struct pair){{{x}, {y}}}"),
        }
    }

    fn real_leaf(&mut self) -> String {
        match self.pick(7) {
            0 => format!("{}.{}", self.pick(100), self.pick(100)),
            1 => ["0.5f", "1e3", "(-2.0)", "0.1", "3.3f", "(-1e-3)"][self.pick(6) as usize].into(),
            2 => format!("(double){}", self.leaf()),
            _ if self.in_real => ["x", "z", "(double)y"][self.pick(3) as usize].into(),
            _ if self.in_function => ["(double)x", "(double)y"][self.pick(2) as usize].into(),
            _ => self.real_place(),
        }
    }

    fn real(&mut self, depth: usize) -> String {
        if depth == 0 || self.pick(6) == 0 {
            return self.real_leaf();
        }
        let d = depth - 1;
        let (l, r) = (self.real(d), self.real(d));
        match self.pick(13) {
            0 | 1 => format!("({l} + {r})"),
            2 => format!("({l} - {r})"),
            3 | 4 => format!("({l} * {r})"),
            5 => format!("({l} / ({r} * {r} + 1))"),
            6 => format!("(-{l})"),
            7 => format!("((float){l})"),
            8 => format!("({l} < {r} ? {l} : {r})"),
            9 => format!("(({} & 0xfff) * 0.5)", self.expr(d)),
            10 => format!("({l} + ({} & 0x3ff))", self.expr(d)),
            11 => format!("sqrt({l} * {l} + 1)"),
            _ if !self.in_function => format!("mean{}({l}, {}, {r})", self.pick(3), self.leaf()),
            _ => format!("(!{l} + {r})"),
        }
    }

    fn leaf(&mut self) -> String {
        if self.pick(3) == 0 {
            return match self.pick(8) {
                0 => "0".into(),
                1 => format!("{}u", self.pick(1 << 32)),
                2 => format!("({})", self.pick(1 << 31) as i64 - (1 << 30)),
                3 => format!("'{}'", (b'a' + self.pick(26) as u8) as char),
                _ => self.pick(100).to_string(),
            };
        }
        if self.counters > 0 && self.pick(3) == 0 {
            return format!("k{}", self.pick(self.counters as u64));
        }
        if self.extra > 0 && self.pick(3) == 0 {
            return format!("w{}", self.pick(self.extra as u64));
        }
        if self.in_function {
            return if self.in_real { "y" } else { ["x", "y", "z", "x"][self.pick(4) as usize] }.into();
        }
        match self.pick(10) {
            0 => "i2".into(),
            1 => format!("a[{}]", self.pick(8)),
            2 => "q[0]".into(),
            3 => format!("(*r).list[{}]", self.pick(3)),
            _ => self.place(),
        }
    }

    fn expr(&mut self, depth: usize) -> String {
        if depth == 0 || self.pick(6) == 0 {
            return self.leaf();
        }
        let d = depth - 1;
        let (l, r) = (self.expr(d), self.expr(d));
        match self.pick(29) {
            25 => format!("({l}, {r})"),
            26 => format!("{}.{}", self.pair_literal(d), ["c", "n", "h", "list[1]"][self.pick(4) as usize]),
            27 => format!("both({l}, {r}).{}", ["c", "n", "h", "list[0]"][self.pick(4) as usize]),
            28 => format!("((int[]){{{l}, {r}, 7}})[({}) & 1]", self.expr(d)),
            0 | 1 => format!("((unsigned){l} + {r})"),
            2 => format!("({l} - (unsigned){r})"),
            3 => format!("((unsigned){l} * {r})"),
            4 => format!("(({l} & 0xfff) + ({r} & 0x7ff))"),
            5 => format!("(({l} & 0xff) * (({r} & 0x7f) - 60))"),
            6 => format!("({l} / (({r} & 15) + 1))"),
            7 => format!("({l} % (({r} & 15) + 1))"),
            8 => format!("({l} & {r})"),
            9 => format!("({l} | {r})"),
            10 => format!("({l} ^ {r})"),
            11 => format!("((unsigned){l} << ({r} & 31))"),
            12 => format!("({l} >> ({r} & 15))"),
            13 => format!("({l} {} {r})", ["<", "<=", ">", ">=", "==", "!="][self.pick(6) as usize]),
            14 => format!("({l} && {r})"),
            15 => format!("({l} || {r})"),
            16 => format!("({l} ? {r} : {})", self.expr(d)),
            17 => format!("(({}){l})", TYPES[self.pick(7) as usize]),
            18 => format!("(~{l})"),
            19 => format!("(!{l})"),
            20 => format!("(-({l} & 0xffff))"),
            21 if !self.in_function => format!("f{}({l}, {r}, {})", self.pick(3), self.leaf()),
            23 if self.pick(2) == 0 => format!("({} < {})", self.real(d), self.real(d)),
            22 => format!(
                "(({}){l} {} ({}){r})",
                TYPES[self.pick(7) as usize],
                ["<", ">", "=="][self.pick(3) as usize],
                TYPES[self.pick(7) as usize]
            ),
            _ => format!("({l} + 0u)"),
        }
    }
}
