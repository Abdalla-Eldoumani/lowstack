//! A RISC-V assembler that accepts what RARS and the GNU assembler accept, and says what is
//! wrong in terms of what the student was probably trying to write.

use crate::ast::Span;
use crate::isa::{find, freg, hi_lo, reg, Fmt, Ins, Op, A7, DYN, RA, REGS, ROUND, T6, ZERO};
use crate::program::*;
use crate::types::{Field, StructDef, Ty};
use crate::{libc, Lang, Problem};
use std::collections::{HashMap, HashSet};

type R<T> = Result<T, Problem>;

#[derive(Clone, Debug, PartialEq)]
enum T {
    Word(String),
    Num(i64),
    Real(f64),
    Str(Vec<u8>),
    Sym(char),
}

#[derive(Clone, Debug)]
struct Tk {
    t: T,
    sp: Span,
}

/// A value that may need a label's address.
#[derive(Clone, Debug)]
struct Val {
    sym: Option<String>,
    add: i64,
    part: Half,
    sp: Span,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Half {
    All,
    Hi,
    Lo,
}

#[derive(Clone, Debug)]
enum Arg {
    Reg(u8),
    FReg(u8),
    Val(Val),
    Mem(Val, u8),
}

struct Line {
    name: String,
    args: Vec<(Arg, Span)>,
    sp: Span,
    addr: u32,
}

struct Asm {
    consts: HashMap<String, i64>,
    labels: HashMap<String, u32>,
    label_line: HashMap<String, u32>,
    /// `1:` may appear many times; `1b` is the last one before, `1f` the next one after.
    numbered: Vec<(String, u32)>,
    lines: Vec<Line>,
    text: u32,
    data: Vec<u8>,
    /// Name, line and address.
    data_labels: Vec<(String, u32, u32)>,
    /// What each line of data puts where.
    pieces: Vec<(u32, Ty)>,
    /// Said to be functions with `.type`.
    functions: HashSet<String>,
    words: Vec<(u32, Val)>,
    globl: HashSet<String>,
}

fn err<T>(sp: Span, m: impl Into<String>) -> R<T> {
    Err(Problem::new(sp.line, sp.col, sp.len, m))
}
fn errh<T>(sp: Span, m: impl Into<String>, h: impl Into<String>) -> R<T> {
    Err(Problem::new(sp.line, sp.col, sp.len, m).hint(h))
}

fn tokens(text: &str, line: u32) -> R<Vec<Tk>> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'#' || (c == b'/' && b.get(i + 1) == Some(&b'/')) || (c == b';' && out.is_empty()) {
            break;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let from = i;
        let sp = |to: usize| Span { line, col: from as u32 + 1, len: (to - from).max(1) as u32 };
        let t = if c.is_ascii_alphabetic() || matches!(c, b'_' | b'.' | b'$' | b'%') {
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'_' | b'.' | b'$')) {
                i += 1;
            }
            T::Word(text[from..i].to_string())
        } else if c.is_ascii_digit() {
            let sign = |i: usize| matches!(b[i], b'+' | b'-') && matches!(b[i - 1], b'e' | b'E');
            while i < b.len() && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'_' | b'.') || i > from && sign(i)) {
                i += 1;
            }
            let s = text[from..i].replace('_', "").to_ascii_lowercase();
            if let (false, true, Ok(v)) = (s.starts_with("0x"), s.contains(['.', 'e']), s.parse()) {
                out.push(Tk { t: T::Real(v), sp: sp(i) });
                continue;
            }
            let radix =
                [("0x", 16), ("0b", 2)].iter().find_map(|(p, r)| s.strip_prefix(p).map(|d| (d.to_string(), *r)));
            let (digits, r) = radix.unwrap_or((s.clone(), 10));
            match i64::from_str_radix(&digits, r) {
                Ok(v) => T::Num(v),
                // 1f and 1b: the nearest label 1 ahead or behind.
                Err(_) if s.ends_with('f') || s.ends_with('b') => T::Word(s),
                Err(_) => return err(sp(i), format!("{} is not a number.", &text[from..i])),
            }
        } else if c == b'"' {
            i += 1;
            let mut s = Vec::new();
            loop {
                match b.get(i) {
                    None => return err(sp(i), "This text is never closed. Add a \" at the end."),
                    Some(b'"') => break,
                    Some(b'\\') => {
                        i += 1;
                        s.push(match b.get(i) {
                            Some(b'n') => b'\n',
                            Some(b't') => b'\t',
                            Some(b'r') => b'\r',
                            // Up to three digits, as in \0 or \033.
                            Some(b'0'..=b'7') => {
                                let n = b[i..].iter().take(3).take_while(|c| matches!(c, b'0'..=b'7')).count();
                                i += n - 1;
                                b[i + 1 - n..=i].iter().fold(0u32, |v, c| v * 8 + (c - b'0') as u32) as u8
                            }
                            Some(c) => *c,
                            None => b'\\',
                        });
                    }
                    Some(c) => s.push(*c),
                }
                i += 1;
            }
            i += 1;
            T::Str(s)
        } else if c == b'\'' {
            let (v, n) = match (b.get(i + 1), b.get(i + 2)) {
                (Some(b'\\'), Some(e)) => (
                    match e {
                        b'n' => 10,
                        b't' => 9,
                        b'0' => 0,
                        c => *c as i64,
                    },
                    4,
                ),
                (Some(c), _) => (*c as i64, 3),
                _ => return err(sp(i + 1), "A character goes in single quotes, like 'a'."),
            };
            if b.get(i + n - 1) != Some(&b'\'') {
                return err(sp(i + n), "A character goes in single quotes, like 'a'.");
            }
            i += n;
            T::Num(v)
        } else {
            i += 1;
            T::Sym(text[from..].chars().next().unwrap_or('?'))
        };
        out.push(Tk { t, sp: sp(i) });
        if let T::Sym(c) = out.last().expect("just pushed").t {
            i = from + c.len_utf8();
        }
    }
    Ok(out)
}

/// What the source is written in, if it is not RISC-V. People paste what their own course uses.
pub fn foreign(src: &str) -> Option<&'static str> {
    if src.contains("#include") || src.contains("int main(") {
        return Some("This looks like C, and here the machine expects RISC-V assembly.");
    }
    for line in src.lines() {
        let line = line.rsplit(':').next().unwrap_or_default();
        let mut words = line.split(|c: char| c.is_whitespace() || ",[](){}".contains(c)).filter(|w| !w.is_empty());
        let first = words.next().unwrap_or_default();
        if ["stp", "ldp", "ldr", "ldrb", "ldrsw", "str", "strb", "adrp", "svc", "bl", "cbz", "cbnz"].contains(&first) {
            return Some("This looks like ARM. Lowstack runs RISC-V, which is a different instruction set.");
        }
        for w in words {
            if ["rbp", "rsp", "rax", "rdi", "eax", "ebp", "esp", "edi"].contains(&w.trim_start_matches('%')) {
                return Some("This looks like x86. Lowstack runs RISC-V, which is a different instruction set.");
            }
            if w.strip_prefix('$').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphanumeric())) {
                return Some("This looks like MIPS. RISC-V is close to it, but no register there begins with $.");
            }
        }
    }
    None
}

pub fn assemble_program(src: &str) -> R<Program> {
    let mut a = Asm {
        consts: HashMap::new(),
        labels: HashMap::new(),
        label_line: HashMap::new(),
        numbered: vec![],
        lines: vec![],
        text: TEXT,
        data: vec![],
        data_labels: vec![],
        pieces: vec![],
        functions: HashSet::new(),
        words: vec![],
        globl: HashSet::new(),
    };
    a.read(src)?;
    a.build(src)
}

impl Asm {
    // ---- first pass: sizes and labels

    fn read(&mut self, src: &str) -> R<()> {
        let mut in_data = false;
        let mut waiting: Vec<(String, u32)> = vec![];
        for (n, text) in src.lines().enumerate() {
            let line = n as u32 + 1;
            let mut t = tokens(text, line)?;
            while let [Tk { t: name, sp }, Tk { t: T::Sym(':'), .. }, ..] = t.as_slice() {
                let sp = *sp;
                match name {
                    T::Num(v) => self.numbered.push((v.to_string(), self.text)),
                    T::Word(w) => {
                        if let Some(l) = self.label_line.insert(w.clone(), line) {
                            return errh(
                                sp,
                                format!("There is already a label called {w}, on line {l}."),
                                "Every label needs its own name.",
                            );
                        }
                        if in_data {
                            waiting.push((w.clone(), line));
                        } else {
                            self.labels.insert(w.clone(), self.text);
                        }
                    }
                    _ => return err(sp, "A label is a name followed by a colon."),
                }
                t.drain(..2);
            }
            let Some(Tk { t: first, sp }) = t.first().cloned() else { continue };
            let T::Word(name) = first else {
                return err(sp, "A line starts with an instruction, a directive or a label.");
            };
            let rest = &t[1..];
            if matches!(rest.first(), Some(Tk { t: T::Sym('='), .. })) {
                self.define(name, &rest[1..], sp, in_data, &mut waiting)?;
                continue;
            }
            if let Some(d) = name.strip_prefix('.') {
                match d {
                    "text" => in_data = false,
                    "data" | "rodata" | "bss" => in_data = true,
                    "section" => in_data = !matches!(rest.first(), Some(Tk { t: T::Word(w), .. }) if w.starts_with(".text")),
                    "globl" | "global" => {
                        self.globl.extend(rest.iter().filter_map(|t| if let T::Word(w) = &t.t { Some(w.clone()) } else { None }));
                    }
                    "equ" | "eqv" | "set" => {
                        let [Tk { t: T::Word(n), .. }, more @ ..] = rest else {
                            return errh(sp, format!(".{d} needs a name and a value."), format!("Write it like this: .{d} SIZE, 4"));
                        };
                        let more = if matches!(more.first(), Some(Tk { t: T::Sym(','), .. })) { &more[1..] } else { more };
                        self.define(n.clone(), more, sp, in_data, &mut waiting)?;
                    }
                    // Memory for a variable without a value, wherever the line stands.
                    "comm" => {
                        let mut parts = rest.split(|t| t.t == T::Sym(','));
                        let (Some([Tk { t: T::Word(n), .. }]), Some(size)) = (parts.next(), parts.next()) else {
                            return errh(sp, ".comm needs a name and a size.", "Write it like this: .comm buffer, 16");
                        };
                        let to = parts.next().map_or(Ok(4), |p| self.number(p, sp))?.clamp(1, 16) as usize;
                        self.data.resize(self.data.len().div_ceil(to) * to, 0);
                        self.datum("zero", size, sp, &mut vec![(n.clone(), line)])?;
                    }
                    "align" | "p2align" | "balign" if in_data => {
                        let n = self.number(rest, sp)?.clamp(0, 12);
                        let to = if d == "balign" { n.max(1) as usize } else { 1 << n };
                        self.data.resize(self.data.len().div_ceil(to) * to, 0);
                    }
                    "word" | "half" | "byte" | "ascii" | "asciz" | "string" | "space" | "zero" | "skip" | "float" | "double" => {
                        if !in_data {
                            return errh(sp, format!(".{d} puts data in memory, and this is the code section."), "Put .data on a line above it, and .text above the code.");
                        }
                        self.datum(d, rest, sp, &mut waiting)?;
                    }
                    // What compilers write down for the linker and the debugger.
                    "type" => {
                        if let [Tk { t: T::Word(n), .. }, .., Tk { t: T::Word(what), .. }] = rest {
                            if what.ends_with("function") {
                                self.functions.insert(n.clone());
                            }
                        }
                    }
                    "align" | "p2align" | "balign" | "option" | "size" | "file" | "attribute" | "ident" => {}
                    "local" | "weak" | "hidden" | "loc" | "addrsig" | "addrsig_sym" => {}
                    _ if d.starts_with("cfi_") => {}
                    "import" | "include" => return errh(sp, "A program here is one file, so nothing can be brought in.", "Paste the lines of the other file in here."),
                    "macro" => return errh(sp, "Macros are not available here.", "Write the instructions out, or make a function."),
                    _ => return errh(sp, format!("There is no directive called .{d} here."), "The ones here are .data, .text, .globl, .word, .half, .byte, .float, .double, .asciz, .ascii, .space, .align and .equ."),
                }
                continue;
            }
            if in_data {
                return errh(
                    sp,
                    format!("{name} is an instruction, and this is the data section."),
                    "Put .text on a line above the code.",
                );
            }
            let args = self.args(rest)?;
            let whole = Span { len: t.last().map_or(sp.len, |l| l.sp.col + l.sp.len - sp.col), ..sp };
            let mut name = name.to_ascii_lowercase();
            if name == "lla" {
                name = "la".into();
            }
            let line = Line { name, args, sp: whole, addr: self.text };
            self.text += 4 * self.length(&line)?;
            self.lines.push(line);
        }
        // The streams of stdio.h, for code that asks for them by name.
        for (i, name) in libc::STREAMS.iter().enumerate() {
            let used =
                |l: &Line| l.args.iter().any(|(a, _)| matches!(a, Arg::Val(Val { sym: Some(s), .. }) if s == name));
            if !self.labels.contains_key(*name) && self.lines.iter().any(used) {
                let value = [Tk { t: T::Num(i as i64 + 1), sp: Span { line: 1, col: 1, len: 1 } }];
                self.datum("word", &value, value[0].sp, &mut vec![(name.to_string(), 0)])?;
            }
        }
        if let Some((w, line)) = waiting.into_iter().next() {
            return errh(
                Span { line, col: 1, len: w.len() as u32 },
                format!("Nothing follows the label {w}."),
                "Give it something to name, such as .word 0",
            );
        }
        if self.lines.is_empty() {
            return errh(Span { line: 1, col: 1, len: 1 }, "There are no instructions here yet.", "Try li a0, 5");
        }
        Ok(())
    }

    /// `SIZE = 4`, `len = . - text`, and `here = .`, which is a label written differently.
    fn define(
        &mut self,
        name: String,
        value: &[Tk],
        sp: Span,
        in_data: bool,
        waiting: &mut Vec<(String, u32)>,
    ) -> R<()> {
        let here = if in_data { DATA + self.data.len() as u32 } else { self.text };
        let place = match value {
            [Tk { t: T::Word(w), .. }]
            | [Tk { t: T::Word(w), .. }, Tk { t: T::Sym('+'), .. }, Tk { t: T::Num(0), .. }] => w == ".",
            _ => false,
        };
        if place {
            self.label_line.insert(name.clone(), sp.line);
            if in_data {
                waiting.push((name, sp.line));
            } else {
                self.labels.insert(name, self.text);
            }
            return Ok(());
        }
        let known = |t: &Tk| match &t.t {
            T::Word(w) if w == "." => Tk { t: T::Num(here as i64), sp: t.sp },
            T::Word(w) => self.labels.get(w).map_or(t.clone(), |a| Tk { t: T::Num(*a as i64), sp: t.sp }),
            _ => t.clone(),
        };
        let v = self.number(&value.iter().map(known).collect::<Vec<_>>(), sp)?;
        self.consts.insert(name, v);
        Ok(())
    }

    fn number(&self, t: &[Tk], sp: Span) -> R<i64> {
        let v = self.value(t, sp)?;
        match v.sym {
            None => Ok(v.add),
            Some(s) => err(v.sp, format!("{s} is not a number that is known here.")),
        }
    }

    /// `5`, `-SIZE`, `label`, `label + 4`, `%lo(label)`.
    fn value(&self, t: &[Tk], at: Span) -> R<Val> {
        let (Some(first), Some(last)) = (t.first(), t.last()) else {
            return err(at, "A value is missing here.");
        };
        let sp = Span { len: last.sp.col + last.sp.len - first.sp.col, ..first.sp };
        if let (T::Word(w), Some(T::Sym('(')), T::Sym(')')) = (&first.t, t.get(1).map(|t| &t.t), &last.t) {
            let part = match w.as_str() {
                "%hi" => Half::Hi,
                "%lo" => Half::Lo,
                _ => return err(first.sp, format!("Only %hi( ) and %lo( ) can be used like this, not {w}( ).")),
            };
            return Ok(Val { part, sp, ..self.value(&t[2..t.len() - 1], sp)? });
        }
        let mut v = Val { sym: None, add: 0, part: Half::All, sp };
        let mut sign = 1;
        let mut need = true;
        for k in t {
            match &k.t {
                T::Sym('-') => {
                    sign = if need { -sign } else { -1 };
                    need = true;
                }
                T::Sym('+') => {
                    if !need {
                        sign = 1;
                    }
                    need = true;
                }
                T::Num(n) if need => {
                    v.add += sign * n;
                    (need, sign) = (false, 1);
                }
                T::Word(w) if need && v.sym.is_none() => {
                    match self.consts.get(w) {
                        Some(c) => v.add += sign * c,
                        None if reg(w).is_some() => {
                            return err(k.sp, format!("{w} is a register, and a number or a label is needed here."))
                        }
                        None => v.sym = Some(w.clone()),
                    }
                    (need, sign) = (false, 1);
                }
                _ => return err(k.sp, "This is not a value the assembler understands."),
            }
        }
        if need {
            return err(sp, "A value is missing here.");
        }
        Ok(v)
    }

    fn args(&self, t: &[Tk]) -> R<Vec<(Arg, Span)>> {
        let mut out = Vec::new();
        if t.is_empty() {
            return Ok(out);
        }
        for part in t.split(|t| t.t == T::Sym(',')) {
            let (Some(first), Some(last)) = (part.first(), part.last()) else {
                let sp = t.iter().find(|t| t.t == T::Sym(',')).map_or(t[0].sp, |t| t.sp);
                return err(sp, "Something is missing next to this comma.");
            };
            let sp = Span { len: last.sp.col + last.sp.len - first.sp.col, ..first.sp };
            let arg = match part {
                [Tk { t: T::Word(w), .. }] if reg(w).is_some() => Arg::Reg(reg(w).expect("checked")),
                [Tk { t: T::Word(w), .. }] if freg(w).is_some() => Arg::FReg(freg(w).expect("checked")),
                [Tk { t: T::Word(w), sp }] if looks_like_reg(w) && !self.consts.contains_key(w) => {
                    return errh(
                        *sp,
                        format!("There is no register called {w}."),
                        "The registers are zero, ra, sp, gp, tp, t0 to t6, s0 to s11 and a0 to a7.",
                    );
                }
                [off @ .., Tk { t: T::Sym('('), .. }, Tk { t: T::Word(w), sp: rsp }, Tk { t: T::Sym(')'), .. }]
                    if !matches!(off.first(), Some(Tk { t: T::Word(p), .. }) if p.starts_with('%') && off.len() == 1) =>
                {
                    let Some(r) = reg(w) else {
                        return errh(
                            *rsp,
                            format!("There is no register called {w}."),
                            "The brackets hold the register with the address, as in 0(a0).",
                        );
                    };
                    let v = if off.is_empty() {
                        Val { sym: None, add: 0, part: Half::All, sp }
                    } else {
                        self.value(off, sp)?
                    };
                    Arg::Mem(v, r)
                }
                _ => {
                    if let Some(two) = part
                        .windows(2)
                        .find(|w| matches!((&w[0].t, &w[1].t), (T::Word(_) | T::Num(_), T::Word(_) | T::Num(_))))
                    {
                        return err(two[1].sp, "A comma is missing before this.");
                    }
                    Arg::Val(self.value(part, sp)?)
                }
            };
            out.push((arg, sp));
        }
        Ok(out)
    }

    fn datum(&mut self, d: &str, rest: &[Tk], sp: Span, waiting: &mut Vec<(String, u32)>) -> R<()> {
        let unit = match d {
            "double" => 8,
            "word" | "float" => 4,
            "half" => 2,
            _ => 1,
        };
        self.data.resize(self.data.len().div_ceil(unit) * unit, 0);
        let start = self.data.len();
        match d {
            "ascii" | "asciz" | "string" => {
                for t in rest.iter().filter(|t| t.t != T::Sym(',')) {
                    let T::Str(s) = &t.t else {
                        return errh(
                            t.sp,
                            format!(".{d} needs text in double quotes."),
                            format!("Write it like this: .{d} \"hello\""),
                        );
                    };
                    self.data.extend_from_slice(s);
                    if d != "ascii" {
                        self.data.push(0);
                    }
                }
                if rest.is_empty() {
                    return errh(
                        sp,
                        format!(".{d} needs text in double quotes."),
                        format!("Write it like this: .{d} \"hello\""),
                    );
                }
            }
            "space" | "zero" | "skip" => {
                let n = self.number(rest, sp)?;
                if !(0..=8192).contains(&n) {
                    return err(sp, format!(".{d} can reserve from 0 to 8192 bytes, not {n}."));
                }
                self.data.resize(start + n as usize, 0);
            }
            "float" | "double" => {
                for part in rest.split(|t| t.t == T::Sym(',')) {
                    let v = match part {
                        [Tk { t: T::Real(v), .. }] => *v,
                        [Tk { t: T::Sym('-'), .. }, Tk { t: T::Real(v), .. }] => -v,
                        _ => self.number(part, sp)? as f64,
                    };
                    if d == "float" {
                        self.data.extend_from_slice(&(v as f32).to_le_bytes());
                    } else {
                        self.data.extend_from_slice(&v.to_le_bytes());
                    }
                }
            }
            _ => {
                for part in rest.split(|t| t.t == T::Sym(',')) {
                    let v = self.value(part, sp)?;
                    let at = DATA + self.data.len() as u32;
                    let bits = unit as u32 * 8;
                    if v.sym.is_none() && !(-(1i64 << (bits - 1))..1i64 << bits).contains(&v.add) {
                        return err(
                            v.sp,
                            format!("{} does not fit in {} byte{}.", v.add, unit, if unit == 1 { "" } else { "s" }),
                        );
                    }
                    if v.sym.is_some() && unit != 4 {
                        return err(v.sp, "An address needs a whole .word.");
                    }
                    self.data.extend_from_slice(&(v.add as u32).to_le_bytes()[..unit]);
                    if v.sym.is_some() {
                        self.words.push((at, v));
                    }
                }
            }
        }
        if DATA + self.data.len() as u32 > HEAP {
            return err(sp, "The data section is larger than the 8 KB this machine has for it.");
        }
        let count = ((self.data.len() - start) / unit) as u32;
        let el = match unit {
            8 => Ty::Double,
            4 if d == "float" => Ty::Float,
            4 => Ty::Int,
            2 => Ty::Short,
            _ => Ty::Char,
        };
        let ty = if count == 1 { el } else { el.array(count) };
        for (w, line) in waiting.drain(..) {
            self.labels.insert(w.clone(), DATA + start as u32);
            self.data_labels.push((w, line, DATA + start as u32));
        }
        self.pieces.push((DATA + start as u32, ty));
        Ok(())
    }

    /// The labels in the data as variables. Each one names everything up to the next label.
    fn variables(&self, starts: &[(u32, &str)]) -> (Vec<GlobalVar>, Vec<StructDef>) {
        let mut structs: Vec<StructDef> = vec![];
        // Words that are given as labels hold addresses.
        let leads = |at: u32| {
            let word = self.words.iter().find(|w| w.0 == at).and_then(|w| w.1.sym.as_deref());
            word.is_some_and(|s| self.object(s, starts) != Make::Nothing)
        };
        let typed = |(at, ty): &(u32, Ty)| {
            let size = ty.size(&[]);
            let all = matches!(ty, Ty::Int) || matches!(ty, Ty::Array(el, _) if **el == Ty::Int);
            match (ty, all && (*at..at + size).step_by(4).all(leads)) {
                (Ty::Array(_, n), true) => (*at, Ty::Void.ptr().array(*n)),
                (_, true) => (*at, Ty::Void.ptr()),
                _ => (*at, ty.clone()),
            }
        };
        let pieces: Vec<(u32, Ty)> = self.pieces.iter().map(typed).collect();
        let globals = self.data_labels.iter().map(|(name, line, addr)| {
            let end = self.data_labels.iter().map(|l| l.2).filter(|a| a > addr).min().unwrap_or(u32::MAX);
            let mine: Vec<_> = pieces.iter().filter(|p| (*addr..end).contains(&p.0)).collect();
            let parts = |ty: &Ty| match ty {
                Ty::Array(el, n) => ((**el).clone(), *n),
                ty => (ty.clone(), 1),
            };
            let (first, _) = parts(&mine[0].1);
            let alike = mine.iter().all(|p| parts(&p.1).0 == first)
                && mine.windows(2).all(|w| w[0].0 + w[0].1.size(&[]) == w[1].0);
            let ty = match mine.as_slice() {
                [(_, ty)] => ty.clone(),
                all if alike => first.array(all.iter().map(|p| parts(&p.1).1).sum()),
                all => {
                    let field = |(at, ty): &&(u32, Ty)| Field {
                        name: format!("+{}", at - addr),
                        ty: ty.clone(),
                        off: at - addr,
                    };
                    let (last, ty) = all.last().expect("more than one");
                    structs.push(StructDef {
                        fields: all.iter().map(field).collect(),
                        size: last + ty.size(&[]) - addr,
                        align: 1,
                        complete: true,
                        ..StructDef::default()
                    });
                    Ty::Struct(structs.len() - 1)
                }
            };
            GlobalVar { name: name.clone(), size: ty.size(&structs), ty, addr: *addr, line: *line }
        });
        (globals.collect(), structs)
    }

    /// How many machine instructions a line becomes.
    fn length(&self, l: &Line) -> R<u32> {
        Ok(match (l.name.as_str(), l.args.as_slice()) {
            ("li", [_, (Arg::Val(v), _)]) if v.sym.is_none() => {
                let (hi, lo) = hi_lo(v.add as i32);
                if hi != 0 && lo != 0 {
                    2
                } else {
                    1
                }
            }
            ("la", _) => 2,
            (
                n,
                [_, (Arg::Val(Val { sym: Some(_), .. }), _)]
                | [_, (Arg::Val(Val { sym: Some(_), .. }), _), (Arg::Reg(_), _)],
            ) if matches!(find(n), Some((_, Fmt::Load | Fmt::Store | Fmt::FLoad | Fmt::FStore))) => 2,
            _ => 1,
        })
    }

    // ---- second pass: instructions

    fn build(self, src: &str) -> R<Program> {
        // Labels that are called, exported or named main are functions; the rest are places to jump to.
        let mut called: HashSet<&str> = HashSet::from(["main"]);
        called.extend(self.globl.iter().map(|s| s.as_str()));
        // Without a main, the code is the function its first label names.
        let top = self.labels.iter().find(|(_, a)| **a == TEXT).map(|(n, _)| n.as_str());
        if !self.labels.contains_key("main") {
            called.extend(top);
        }
        for l in &self.lines {
            if let ("call" | "tail" | "jal", Some((Arg::Val(Val { sym: Some(s), .. }), _))) =
                (l.name.as_str(), l.args.last())
            {
                if l.name != "jal" || l.args.len() == 1 || matches!(l.args[0].0, Arg::Reg(RA)) {
                    called.insert(s);
                }
            }
        }
        called.extend(self.functions.iter().map(|s| s.as_str()));
        // A function can also be called through its address. Names with a dot are places inside one.
        if self.lines.iter().any(|l| l.name == "jalr") {
            let taken = self.lines.iter().filter(|l| l.name == "la").filter_map(|l| match l.args.last() {
                Some((Arg::Val(v), _)) => v.sym.as_deref(),
                _ => None,
            });
            let stored = self.words.iter().filter_map(|(_, v)| v.sym.as_deref());
            called.extend(taken.chain(stored).filter(|s| !s.starts_with('.')));
        }
        let user_end = self.text;
        let mut starts: Vec<(u32, &str)> = self
            .labels
            .iter()
            .filter(|(n, a)| called.contains(n.as_str()) && **a >= TEXT && **a < user_end)
            .map(|(n, a)| (*a, n.as_str()))
            .collect();
        starts.sort_unstable();
        let mut ins: Vec<Ins> = vec![];
        let mut meta: Vec<Meta> = vec![];
        let (mut points, mut spans) = (vec![], vec![]);
        let mut library: Vec<&'static str> = vec![];
        for l in &self.lines {
            let func = starts.iter().rposition(|s| s.0 <= l.addr).unwrap_or(usize::MAX);
            points.push(Point { span: l.sp, func, kind: PointKind::Ins, parent: points.len(), visible: 0 });
            spans.push(l.sp);
            let from = ins.len();
            self.line(l, &mut ins, &mut library, user_end)?;
            for i in from..ins.len() {
                meta.push(Meta { span: spans.len() as u32, ..Meta::default() });
                if i == from {
                    meta[i].point = points.len() as u32;
                }
            }
            debug_assert_eq!(TEXT + 4 * from as u32, l.addr);
            if let ("la", Some((Arg::Val(Val { sym: Some(s), .. }), _))) = (l.name.as_str(), l.args.get(1)) {
                meta.last_mut().expect("la is two instructions").make = self.object(s, &starts);
            }
            // The address part of `lw a0, label` is also a pointer to that label.
            if ins.len() - from == 2
                && matches!(l.args.get(1), Some((Arg::Val(Val { sym: Some(_), .. }), _)))
                && l.name != "la"
            {
                let Some((Arg::Val(Val { sym: Some(s), .. }), _)) = l.args.get(1) else { unreachable!() };
                meta[from].make = self.object(s, &starts);
            }
        }
        for (a, _) in &starts {
            meta[((a - TEXT) / 4) as usize].starts = true;
        }
        // A program that never sets a7 cannot mean to ask with it.
        let asks_in_a0 = !ins.iter().any(|i| i.writes() == A7);
        let stop_at = TEXT + 4 * ins.len() as u32;
        ins.push(Ins::new(Op::Ebreak, 0, 0, 0, 0));
        let entry = stop_at + 4;
        let main = self.labels.get("main").copied();
        let back = main.unwrap_or(TEXT) as i32 - entry as i32;
        ins.push(Ins::new(Op::Jal, RA, 0, 0, back));
        ins.push(Ins::new(Op::Addi, A7, ZERO, 0, 93));
        ins.push(Ins::new(Op::Ecall, 0, 0, 0, 0));
        let mut funcs: Vec<Func> = starts
            .iter()
            .enumerate()
            .map(|(i, (a, n))| {
                let end = starts.get(i + 1).map_or(user_end, |s| s.0);
                let line = self.label_line.get(*n).copied().unwrap_or(0);
                Func {
                    name: n.to_string(),
                    start: *a,
                    end,
                    locals: vec![],
                    ret: Ty::Int,
                    line,
                    end_line: 0,
                    lib: false,
                    frame: 0,
                }
            })
            .collect();
        let runtime = |name: &str, start: u32, end: u32| Func {
            name: name.into(),
            start,
            end,
            locals: vec![],
            ret: Ty::Int,
            line: 0,
            end_line: 0,
            lib: true,
            frame: 0,
        };
        funcs.push(runtime("_start", stop_at, TEXT + 4 * ins.len() as u32));
        for name in &library {
            let at = TEXT + 4 * ins.len() as u32;
            ins.push(Ins::new(Op::Ecall, 0, 0, 0, 0));
            ins.push(Ins::new(Op::Jalr, ZERO, RA, 0, 0));
            funcs.push(runtime(name, at, at + 8));
        }
        meta.resize(ins.len(), Meta::default());
        if TEXT + 4 * ins.len() as u32 > DATA {
            return err(
                Span { line: 1, col: 1, len: 1 },
                "This program is too long for the 20 KB this machine has for code.",
            );
        }
        let mut data = self.data.clone();
        let mut data_ptrs = vec![];
        for (at, v) in &self.words {
            let a = self.address(v, *at)?;
            let i = (at - DATA) as usize;
            data[i..i + 4].copy_from_slice(&a.to_le_bytes());
            data_ptrs.push((*at, self.object(v.sym.as_deref().unwrap_or(""), &starts)));
        }
        let (globals, structs) = self.variables(&starts);
        Ok(Program {
            lang: Lang::Asm,
            source: src.to_string(),
            listing: self
                .lines
                .iter()
                .map(|l| AsmLine { addr: l.addr, text: String::new(), line: l.sp.line, label: false })
                .collect(),
            ins,
            meta,
            marks: vec![],
            points,
            exprs: HashMap::new(),
            unit: None,
            spans,
            data_ptrs,
            read_only: u32::MAX,
            entry: if main.or(top.map(|_| TEXT)).is_some() { entry } else { TEXT },
            exit_at: entry + 4,
            stop_at,
            asks_in_a0,
            funcs,
            globals,
            data,
            strings: vec![],
            structs,
            narrow: vec![],
            warnings: vec![],
        })
    }

    fn object(&self, sym: &str, starts: &[(u32, &str)]) -> Make {
        if let Some(i) = self.data_labels.iter().position(|d| d.0 == sym) {
            return Make::Global(i as u16);
        }
        starts.iter().position(|s| s.1 == sym).map_or(Make::Nothing, |i| Make::Func(i as u16))
    }

    fn address(&self, v: &Val, here: u32) -> R<u32> {
        let Some(s) = &v.sym else { return Ok(v.add as u32) };
        let base = if let Some(a) = self.labels.get(s) {
            *a
        } else if let Some(n) = s.strip_suffix('b').filter(|n| n.parse::<u32>().is_ok()) {
            match self.numbered.iter().rev().find(|l| l.0 == n && l.1 <= here) {
                Some(l) => l.1,
                None => return err(v.sp, format!("There is no label {n}: above this line.")),
            }
        } else if let Some(n) = s.strip_suffix('f').filter(|n| n.parse::<u32>().is_ok()) {
            match self.numbered.iter().find(|l| l.0 == n && l.1 > here) {
                Some(l) => l.1,
                None => return err(v.sp, format!("There is no label {n}: below this line.")),
            }
        } else {
            let near = self
                .labels
                .keys()
                .find(|l| l.eq_ignore_ascii_case(s) || l.trim_start_matches('.') == s.trim_start_matches('.'));
            let h = near.map_or("A label is a name with a colon after it, on the line it marks.".into(), |n| {
                format!("Did you mean {n}?")
            });
            return errh(v.sp, format!("There is no label called {s}."), h);
        };
        Ok(base.wrapping_add(v.add as u32))
    }

    fn line(&self, l: &Line, out: &mut Vec<Ins>, library: &mut Vec<&'static str>, user_end: u32) -> R<()> {
        let n = l.name.as_str();
        let here = l.addr;
        let want = |shape: &str| -> R<()> {
            errh(l.sp, format!("{n} is written like this: {n} {shape}"), shape_hint(n, &l.args))
        };
        let imm = |v: &Val, lo: i64, hi: i64| -> R<i32> {
            let a = match (v.part, &v.sym) {
                (Half::All, None) => v.add,
                _ => {
                    let (h, w) = hi_lo(self.address(v, here)? as i32);
                    match v.part {
                        Half::Lo => w as i64,
                        Half::Hi => (h as u32 >> 12) as i64,
                        Half::All => {
                            return errh(
                                v.sp,
                                format!("{n} needs a number here, not a label."),
                                "To get a label's address, use la.",
                            )
                        }
                    }
                }
            };
            if !(lo..=hi).contains(&a) {
                let h = match n {
                    "addi" | "andi" | "ori" | "xori" | "slti" | "sltiu" => format!(
                        "Put it in a register first with li, then use {}.",
                        n.trim_end_matches('i').trim_end_matches("iu")
                    ),
                    "slli" | "srli" | "srai" => "A register has 32 bits, so shift by 0 to 31.".into(),
                    _ => "Add it to the register first.".into(),
                };
                return errh(v.sp, format!("{a} does not fit here. {n} has room for {lo} to {hi}."), h);
            }
            Ok(a as i32)
        };
        let jump = |v: &Val, near: bool| -> R<i32> {
            let d = self.address(v, here)? as i64 - here as i64;
            if near && !(-4096..4096).contains(&d) {
                return errh(
                    v.sp,
                    "This label is too far away for a branch, which reaches 4 KB.",
                    "Branch the other way around a j instruction.",
                );
            }
            Ok(d as i32)
        };
        let mut push = |op, rd, rs1, rs2, imm| out.push(Ins::new(op, rd, rs1, rs2, imm));
        let a: Vec<&Arg> = l.args.iter().map(|a| &a.0).collect();
        use Arg::{FReg, Mem, Reg, Val as V};
        // `rtz` at the end of an instruction says how to round.
        let mode = match a.last() {
            Some(V(Val { sym: Some(s), .. })) => ROUND.iter().position(|r| r == s && !r.is_empty()),
            _ => None,
        };
        let a = if mode.is_some() { &a[..a.len() - 1] } else { &a[..] };
        let rounds = mode.map_or(DYN, |m| m as i32);
        // Pseudo-instructions first: some share a name with a real one but take fewer operands.
        match (n, a) {
            ("fmv.s", [FReg(d), FReg(s)]) => push(Op::FsgnjS, *d, *s, *s, 0),
            ("fmv.d", [FReg(d), FReg(s)]) => push(Op::FsgnjD, *d, *s, *s, 0),
            ("fneg.s", [FReg(d), FReg(s)]) => push(Op::FsgnjnS, *d, *s, *s, 0),
            ("fneg.d", [FReg(d), FReg(s)]) => push(Op::FsgnjnD, *d, *s, *s, 0),
            ("fabs.s", [FReg(d), FReg(s)]) => push(Op::FsgnjxS, *d, *s, *s, 0),
            ("fabs.d", [FReg(d), FReg(s)]) => push(Op::FsgnjxD, *d, *s, *s, 0),
            ("fmv.s.x", [FReg(d), Reg(s)]) => push(Op::FmvWX, *d, *s, 0, 0),
            ("fmv.x.s", [Reg(d), FReg(s)]) => push(Op::FmvXW, *d, *s, 0, 0),
            ("fgt.s", [Reg(d), FReg(s), FReg(t)]) => push(Op::FltS, *d, *t, *s, 0),
            ("fgt.d", [Reg(d), FReg(s), FReg(t)]) => push(Op::FltD, *d, *t, *s, 0),
            ("fge.s", [Reg(d), FReg(s), FReg(t)]) => push(Op::FleS, *d, *t, *s, 0),
            ("fge.d", [Reg(d), FReg(s), FReg(t)]) => push(Op::FleD, *d, *t, *s, 0),
            ("nop", []) => push(Op::Addi, 0, 0, 0, 0),
            ("ret", []) => push(Op::Jalr, 0, RA, 0, 0),
            ("li", [Reg(d), V(v)]) => {
                if v.sym.is_some() {
                    return errh(v.sp, "li loads a number, not a label.", "To get a label's address, use la.");
                }
                if !(-(1i64 << 31)..1i64 << 32).contains(&v.add) {
                    return err(v.sp, format!("{} does not fit in a 32-bit register.", v.add));
                }
                let (hi, lo) = hi_lo(v.add as i32);
                if hi == 0 {
                    push(Op::Addi, *d, ZERO, 0, lo);
                } else {
                    push(Op::Lui, *d, 0, 0, hi);
                    if lo != 0 {
                        push(Op::Addi, *d, *d, 0, lo);
                    }
                }
            }
            ("la", [Reg(d), V(v)]) => {
                let (hi, lo) = hi_lo(self.address(v, here)? as i32);
                push(Op::Lui, *d, 0, 0, hi);
                push(Op::Addi, *d, *d, 0, lo);
            }
            ("mv", [Reg(d), Reg(s)]) => push(Op::Addi, *d, *s, 0, 0),
            ("not", [Reg(d), Reg(s)]) => push(Op::Xori, *d, *s, 0, -1),
            ("neg", [Reg(d), Reg(s)]) => push(Op::Sub, *d, 0, *s, 0),
            ("seqz", [Reg(d), Reg(s)]) => push(Op::Sltiu, *d, *s, 0, 1),
            ("snez", [Reg(d), Reg(s)]) => push(Op::Sltu, *d, 0, *s, 0),
            ("sltz", [Reg(d), Reg(s)]) => push(Op::Slt, *d, *s, 0, 0),
            ("sgtz", [Reg(d), Reg(s)]) => push(Op::Slt, *d, 0, *s, 0),
            ("sgt", [Reg(d), Reg(s), Reg(t)]) => push(Op::Slt, *d, *t, *s, 0),
            ("beqz", [Reg(s), V(v)]) => push(Op::Beq, 0, *s, 0, jump(v, true)?),
            ("bnez", [Reg(s), V(v)]) => push(Op::Bne, 0, *s, 0, jump(v, true)?),
            ("bltz", [Reg(s), V(v)]) => push(Op::Blt, 0, *s, 0, jump(v, true)?),
            ("bgez", [Reg(s), V(v)]) => push(Op::Bge, 0, *s, 0, jump(v, true)?),
            ("blez", [Reg(s), V(v)]) => push(Op::Bge, 0, 0, *s, jump(v, true)?),
            ("bgtz", [Reg(s), V(v)]) => push(Op::Blt, 0, 0, *s, jump(v, true)?),
            ("bgt", [Reg(s), Reg(t), V(v)]) => push(Op::Blt, 0, *t, *s, jump(v, true)?),
            ("ble", [Reg(s), Reg(t), V(v)]) => push(Op::Bge, 0, *t, *s, jump(v, true)?),
            ("bgtu", [Reg(s), Reg(t), V(v)]) => push(Op::Bltu, 0, *t, *s, jump(v, true)?),
            ("bleu", [Reg(s), Reg(t), V(v)]) => push(Op::Bgeu, 0, *t, *s, jump(v, true)?),
            ("jr", [Reg(s)]) => push(Op::Jalr, 0, *s, 0, 0),
            ("jalr", [Reg(s)]) => push(Op::Jalr, RA, *s, 0, 0),
            ("call" | "jal" | "j" | "tail" | "b", [V(v)]) => {
                let link = if matches!(n, "call" | "jal") { RA } else { ZERO };
                let name = v.sym.as_deref().unwrap_or("");
                let off = match libc::index(name).filter(|_| !self.labels.contains_key(name)) {
                    Some(i) => {
                        let f = libc::LIB[i].name;
                        let k = library.iter().position(|x| *x == f).unwrap_or_else(|| {
                            library.push(f);
                            library.len() - 1
                        });
                        // Library functions sit after the start-up code, two instructions each.
                        (user_end + 16 + 8 * k as u32) as i32 - here as i32
                    }
                    None => jump(v, false)?,
                };
                push(Op::Jal, link, 0, 0, off);
            }
            _ => {
                if let Some((_, shape)) = PSEUDO.iter().find(|p| p.0 == n) {
                    return want(shape);
                }
                let Some((op, fmt)) = find(n) else { return unknown(n, l.sp) };
                match (fmt, a) {
                    (Fmt::FFF, [FReg(d), FReg(s), FReg(t)]) => push(op, *d, *s, *t, rounds),
                    (Fmt::XFF, [Reg(d), FReg(s), FReg(t)]) => push(op, *d, *s, *t, 0),
                    (Fmt::FF, [FReg(d), FReg(s)]) => push(op, *d, *s, 0, rounds),
                    (Fmt::XF, [Reg(d), FReg(s)]) => push(op, *d, *s, 0, rounds),
                    (Fmt::FX, [FReg(d), Reg(s)]) => push(op, *d, *s, 0, rounds),
                    (Fmt::FLoad, [FReg(d), Mem(v, s)]) => push(op, *d, *s, 0, imm(v, -2048, 2047)?),
                    (Fmt::FStore, [FReg(t), Mem(v, s)]) => push(op, 0, *s, *t, imm(v, -2048, 2047)?),
                    // `fld ft0, label, t0` names the register to work the address out in.
                    (Fmt::FLoad | Fmt::FStore, [FReg(r), V(v), rest @ ..]) if v.sym.is_some() && rest.len() < 2 => {
                        let t = if let [Reg(t)] = rest { *t } else { T6 };
                        let (hi, lo) = hi_lo(self.address(v, here)? as i32);
                        push(Op::Lui, t, 0, 0, hi);
                        if fmt == Fmt::FLoad {
                            push(op, *r, t, 0, lo);
                        } else {
                            push(op, 0, t, *r, lo);
                        }
                    }
                    (Fmt::R, [Reg(d), Reg(s), Reg(t)]) => push(op, *d, *s, *t, 0),
                    (Fmt::I, [Reg(d), Reg(s), V(v)]) => push(op, *d, *s, 0, imm(v, -2048, 2047)?),
                    (Fmt::Shift, [Reg(d), Reg(s), V(v)]) => push(op, *d, *s, 0, imm(v, 0, 31)?),
                    (Fmt::Load, [Reg(d), Mem(v, s)]) => push(op, *d, *s, 0, imm(v, -2048, 2047)?),
                    (Fmt::Store, [Reg(t), Mem(v, s)]) => push(op, 0, *s, *t, imm(v, -2048, 2047)?),
                    (Fmt::Load | Fmt::Store, [Reg(r), V(v)]) if v.sym.is_some() => {
                        let (hi, lo) = hi_lo(self.address(v, here)? as i32);
                        if fmt == Fmt::Load {
                            push(Op::Lui, *r, 0, 0, hi);
                            push(op, *r, *r, 0, lo);
                        } else {
                            push(Op::Lui, T6, 0, 0, hi);
                            push(op, 0, T6, *r, lo);
                        }
                    }
                    (Fmt::Branch, [Reg(s), Reg(t), V(v)]) => push(op, 0, *s, *t, jump(v, true)?),
                    (Fmt::U, [Reg(d), V(v)]) => push(op, *d, 0, 0, imm(v, 0, 0xfffff)? << 12),
                    (Fmt::J, [Reg(d), V(v)]) => push(op, *d, 0, 0, jump(v, false)?),
                    (Fmt::Jalr, [Reg(d), Mem(v, s)]) => push(op, *d, *s, 0, imm(v, -2048, 2047)?),
                    (Fmt::Jalr, [Reg(d), Reg(s), V(v)]) => push(op, *d, *s, 0, imm(v, -2048, 2047)?),
                    (Fmt::Sys, _) => push(op, 0, 0, 0, 0),
                    (Fmt::FFF, _) => return want("fd, fs1, fs2"),
                    (Fmt::XFF, _) => return want("rd, fs1, fs2"),
                    (Fmt::FF, _) => return want("fd, fs"),
                    (Fmt::XF, _) => return want("rd, fs"),
                    (Fmt::FX, _) => return want("fd, rs"),
                    (Fmt::FLoad, _) => return want("fd, offset(rs1)"),
                    (Fmt::FStore, _) => return want("fs, offset(rs1)"),
                    (Fmt::R, _) => return want("rd, rs1, rs2"),
                    (Fmt::I, _) => return want("rd, rs1, number"),
                    (Fmt::Shift, _) => return want("rd, rs1, amount"),
                    (Fmt::Load, _) => return want("rd, offset(rs1)"),
                    (Fmt::Store, _) => return want("rs2, offset(rs1)"),
                    (Fmt::Branch, _) => return want("rs1, rs2, label"),
                    (Fmt::U, _) => return want("rd, number"),
                    (Fmt::J, _) => return want("rd, label"),
                    (Fmt::Jalr, _) => return want("rd, offset(rs1)"),
                }
            }
        }
        Ok(())
    }
}

/// Instructions the assembler makes out of real ones, and how each is written.
#[rustfmt::skip]
const PSEUDO: &[(&str, &str)] = &[
    ("li", "rd, number"), ("la", "rd, label"), ("mv", "rd, rs"), ("not", "rd, rs"), ("neg", "rd, rs"),
    ("seqz", "rd, rs"), ("snez", "rd, rs"), ("sltz", "rd, rs"), ("sgtz", "rd, rs"), ("sgt", "rd, rs1, rs2"),
    ("beqz", "rs, label"), ("bnez", "rs, label"), ("bltz", "rs, label"), ("bgez", "rs, label"),
    ("blez", "rs, label"), ("bgtz", "rs, label"), ("bgt", "rs1, rs2, label"), ("ble", "rs1, rs2, label"),
    ("bgtu", "rs1, rs2, label"), ("bleu", "rs1, rs2, label"), ("j", "label"), ("tail", "label"),
    ("jr", "rs"), ("call", "label"), ("ret", "with nothing after it"), ("nop", "with nothing after it"),
    ("fmv.s", "fd, fs"), ("fmv.d", "fd, fs"), ("fneg.s", "fd, fs"), ("fneg.d", "fd, fs"), ("fabs.s", "fd, fs"),
    ("fabs.d", "fd, fs"), ("fmv.s.x", "fd, rs"), ("fmv.x.s", "rd, fs"), ("fgt.s", "rd, fs1, fs2"),
    ("fgt.d", "rd, fs1, fs2"), ("fge.s", "rd, fs1, fs2"), ("fge.d", "rd, fs1, fs2"),
];

fn looks_like_reg(w: &str) -> bool {
    let (Some(c), rest) = (w.chars().next(), &w[1..]) else { return false };
    matches!(c, 'a' | 't' | 's' | 'x' | 'r')
        && !rest.is_empty()
        && rest.len() < 3
        && rest.bytes().all(|b| b.is_ascii_digit())
}

/// What went wrong, guessed from the operands that were given.
fn shape_hint(n: &str, a: &[(Arg, Span)]) -> String {
    let three_regs = matches!(find(n), Some((_, Fmt::R)));
    match a.last().map(|a| &a.0) {
        Some(Arg::Val(v)) if three_regs && v.sym.is_none() => match n {
            "sub" => format!(
                "sub takes registers only. To subtract a number, add its negative: addi {}",
                reg_list(a, -v.add)
            ),
            "add" | "and" | "or" | "xor" | "slt" | "sll" | "srl" | "sra" => {
                format!("{n} takes registers only. With a number, use {n}i.")
            }
            _ => format!("{n} takes registers only. Put the number in one first with li."),
        },
        Some(Arg::Reg(r)) if matches!(find(n), Some((_, Fmt::Load | Fmt::Store))) => {
            format!("The address goes in brackets: 0({}).", REGS[*r as usize])
        }
        Some(Arg::Reg(_)) if matches!(find(n), Some((_, Fmt::I))) => {
            format!("{n} needs a number at the end. With three registers, use {}.", n.trim_end_matches('i'))
        }
        _ => match a.len() {
            0 => "The operands are missing.".into(),
            1 => "This has 1 operand.".into(),
            k => format!("This has {k} operands."),
        },
    }
}

fn reg_list(a: &[(Arg, Span)], v: i64) -> String {
    let rs: Vec<String> = a
        .iter()
        .filter_map(|x| if let Arg::Reg(r) = x.0 { Some(REGS[r as usize].to_string()) } else { None })
        .collect();
    format!("{}, {v}", rs.join(", "))
}

fn unknown(n: &str, sp: Span) -> R<()> {
    let h = match n {
        "mov" | "movi" | "move" => "RISC-V copies a register with mv, and loads a number with li.",
        "push" | "pop" => "RISC-V has no push or pop. Move sp with addi, then use sw or lw.",
        "cmp" | "test" => "RISC-V compares and branches in one instruction: beq, bne, blt, bge.",
        "jmp" | "goto" => "To jump, use j.",
        "ldr" | "load" | "ld" => "To load a word from memory, use lw.",
        "str" | "store" | "sd" => "To store a word in memory, use sw.",
        "subi" => "There is no subi. Use addi with a negative number.",
        "inc" | "dec" => "Use addi to add 1 or -1.",
        "bl" | "blr" => "To call a function, use call.",
        "bx" | "return" => "To return from a function, use ret.",
        "be" | "je" | "jz" => "To branch when two registers are equal, use beq.",
        "syscall" | "svc" | "int" => "To ask the system for something, use ecall.",
        "muli" | "divi" => "There is no version with a number. Load it with li, then use mul or div.",
        "lwu" | "addw" | "addiw" => "That one belongs to 64-bit RISC-V. This machine is 32-bit.",
        _ => "Check the spelling. If it is meant to be a label, it needs a colon after it.",
    };
    errh(Span { len: n.len() as u32, ..sp }, format!("RISC-V has no instruction called {n}."), h)
}
