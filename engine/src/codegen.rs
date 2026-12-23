//! C to RV32IM, in the shape of `gcc -O0`: every variable lives in memory and statements are
//! compiled one at a time, so the assembly can be read next to the C.

use crate::ast::*;
use crate::isa::{hi_lo, Ins, Op, A0, A7, RA, REGS, S0, SP, T6, ZERO};
use crate::program::*;
use crate::types::Ty;
use crate::{Lang, Problem};
use std::collections::HashMap;
use std::sync::Arc;

type R<T> = Result<T, Problem>;
type Label = usize;

/// Registers that hold values while an expression is worked out, in order of use.
const POOL: [u8; 12] = [5, 6, 7, 28, 29, 30, 17, 16, 15, 14, 13, 12];
/// From here on the pool borrows argument registers, which a call is about to overwrite.
const POOL_ARGS: usize = 6;

#[derive(Clone, Copy)]
enum Fix {
    Branch,
    Jump,
    Hi,
    Lo,
}

#[derive(Clone, Copy, PartialEq)]
enum Base {
    /// Offset from s0.
    Frame,
    /// The offset is the address.
    Data,
    /// Offset from the pool register the place was worked out in.
    Reg,
}

#[derive(Clone)]
struct Place {
    base: Base,
    off: i32,
    root: Make,
    /// Size, element size and name of an array inside a struct.
    narrow: Option<(u32, u32, String)>,
}

#[derive(Default)]
struct Switch {
    labels: Vec<Label>,
    next: usize,
}

struct Gen<'a> {
    src: Vec<&'a str>,
    u: &'a Unit,
    code: Vec<Ins>,
    meta: Vec<Meta>,
    marks: Vec<Vec<Mark>>,
    points: Vec<Point>,
    exprs: HashMap<usize, Expr>,
    spans: Vec<Span>,
    lines: Vec<AsmLine>,
    labels: Vec<Option<usize>>,
    fixes: Vec<(usize, Label, Fix)>,
    narrow: Vec<Narrow>,
    used: Vec<bool>,
    global_addr: Vec<u32>,
    string_addr: Vec<u32>,
    /// Branches cannot reach: go around a long jump.
    long: bool,
    twist: Option<&'static str>,
    /// The last instruction jumped away and nothing jumps here.
    dead: bool,
    next_point: Option<usize>,
    next_marks: Vec<Mark>,
    // The function being generated.
    f: &'a Function,
    fi: usize,
    offs: Vec<i32>,
    spill: [i32; POOL.len()],
    low: i32,
    ret: Label,
    ret_slot: i32,
    line: u32,
    point: usize,
    visible: u128,
    loops: Vec<(Label, Option<Label>)>,
    switches: Vec<Switch>,
}

pub fn generate(src: &str, u: Unit, warnings: Vec<Problem>) -> R<Program> {
    let u = Arc::new(u);
    let mut p = generate_as(src, &u, None)?;
    p.warnings = warnings;
    Ok(p)
}

/// Compiles the program as someone with a wrong idea believes it works. Running the result shows
/// what that person expects to see.
pub fn generate_as(src: &str, u: &Arc<Unit>, twist: Option<&'static str>) -> R<Program> {
    // A branch reaches 4 KB. A function longer than that is generated again with long jumps.
    match run(src, u, false, twist)? {
        Some(p) => Ok(p),
        None => Ok(run(src, u, true, twist)?.expect("long jumps reach all of the code")),
    }
}

fn run(src: &str, u: &Arc<Unit>, long: bool, twist: Option<&'static str>) -> R<Option<Program>> {
    let mut d = lay_out_data(u)?;
    let mut g = Gen {
        src: src.lines().collect(),
        u,
        code: vec![],
        meta: vec![],
        marks: vec![],
        points: vec![],
        exprs: HashMap::new(),
        spans: vec![],
        lines: vec![],
        labels: (0..u.fns.len()).map(|_| None).collect(),
        fixes: vec![],
        narrow: vec![],
        used: vec![false; u.fns.len()],
        global_addr: d.globals,
        string_addr: d.strings,
        long,
        twist,
        dead: false,
        next_point: None,
        next_marks: vec![],
        f: &u.funcs[0],
        fi: 0,
        offs: vec![],
        spill: [0; POOL.len()],
        low: 0,
        ret: 0,
        ret_slot: 0,
        line: 0,
        point: 0,
        visible: 0,
        loops: vec![],
        switches: vec![],
    };
    for (_, r) in u.globals.iter().flat_map(|g| &g.relocs) {
        if let Reloc::Func(i) = r {
            g.used[*i] = true;
        }
    }
    let mut funcs = Vec::new();
    for (fi, f) in u.funcs.iter().enumerate() {
        g.fi = fi;
        g.f = f;
        funcs.push(g.function()?);
    }
    g.line = 0;
    let entry = g.pc();
    let main = u.fns.iter().position(|f| f.name == "main").expect("the parser requires main");
    g.name("_start");
    g.call_fn(main);
    g.li(A7, 93);
    g.op(Op::Ecall, 0, 0, 0, 0);
    funcs.push(runtime("_start", entry, g.pc()));
    for (i, f) in u.fns.iter().enumerate().filter(|(i, _)| g.used[*i]).collect::<Vec<_>>() {
        if f.lib {
            let start = g.pc();
            g.labels[i] = Some(g.code.len());
            g.name(&f.name);
            g.op(Op::Ecall, 0, 0, 0, 0);
            g.note("the C library takes over");
            g.op_as(Op::Jalr, ZERO, RA, 0, 0, "ret".into());
            funcs.push(runtime(&f.name, start, g.pc()));
        } else if !f.defined {
            return Err(Problem::new(
                f.line,
                1,
                1,
                format!("{} is declared here and used below, but it is never written.", f.name),
            )
            .hint("Write the function with its body in { }."));
        }
    }
    if g.pc() > DATA {
        return Err(Problem::new(1, 1, 1, "This program is too long for the 20 KB this machine has for code.")
            .hint("Shorten it, or split it into two programs."));
    }
    for (at, l, kind) in &g.fixes {
        let target = TEXT as i32 + 4 * g.labels[*l].expect("every label is placed") as i32;
        let rel = target - (TEXT as i32 + 4 * *at as i32);
        let (hi, lo) = hi_lo(target);
        g.code[*at].imm = match kind {
            Fix::Branch if !(-4096..4096).contains(&rel) => return Ok(None),
            Fix::Branch | Fix::Jump => rel,
            Fix::Hi => hi,
            Fix::Lo => lo,
        };
    }
    let named: Vec<String> = g.fixes.iter().map(|f| format!(".L{}:", f.1)).collect();
    g.lines.retain(|l| !l.label || !l.text.starts_with(".L") || named.contains(&l.text));
    for (gi, gl) in u.globals.iter().enumerate() {
        for (off, r) in &gl.relocs {
            let v = match r {
                Reloc::Global(i, a) => g.global_addr[*i].wrapping_add(*a as u32),
                Reloc::Str(i, a) => g.string_addr[*i].wrapping_add(*a as u32),
                Reloc::Func(i) => TEXT + 4 * g.labels[*i].expect("a used function is placed") as u32,
            };
            let at = (g.global_addr[gi] + off - DATA) as usize;
            d.bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    let global = |(x, a): (&Global, &u32)| GlobalVar {
        name: x.name.clone(),
        ty: x.ty.clone(),
        addr: *a,
        size: x.ty.size(&u.structs),
        line: x.line,
    };
    Ok(Some(Program {
        lang: Lang::C,
        source: src.to_string(),
        ins: g.code,
        meta: g.meta,
        marks: g.marks,
        points: g.points,
        exprs: g.exprs,
        spans: g.spans,
        data: d.bytes,
        data_ptrs: d.ptrs,
        read_only: d.read_only,
        entry,
        exit_at: entry + 4,
        stop_at: 0,
        funcs,
        globals: u.globals.iter().zip(&g.global_addr).map(global).collect(),
        strings: u.strings.iter().zip(&g.string_addr).map(|(s, a)| (*a, s.len() as u32 + 1)).collect(),
        structs: u.structs.clone(),
        narrow: g.narrow,
        listing: g.lines,
        unit: Some(u.clone()),
        warnings: vec![],
    }))
}

fn runtime(name: &str, start: u32, end: u32) -> Func {
    Func { name: name.into(), start, end, locals: vec![], ret: Ty::Int, line: 0, end_line: 0, lib: true, frame: 0 }
}

struct Data {
    bytes: Vec<u8>,
    ptrs: Vec<(u32, Make)>,
    globals: Vec<u32>,
    strings: Vec<u32>,
    read_only: u32,
}

fn lay_out_data(u: &Unit) -> R<Data> {
    let mut d = Data { bytes: vec![], ptrs: vec![], globals: vec![], strings: vec![], read_only: 0 };
    for g in &u.globals {
        let a = slot_align(&g.ty, u) as usize;
        d.bytes.resize(d.bytes.len().div_ceil(a) * a, 0);
        let at = DATA + d.bytes.len() as u32;
        d.globals.push(at);
        d.bytes.extend_from_slice(&g.data);
        d.ptrs.extend(g.relocs.iter().map(|(off, r)| {
            let to = match r {
                Reloc::Global(i, _) => Make::Global(*i as u16),
                Reloc::Str(i, _) => Make::Str(*i as u16),
                Reloc::Func(i) => Make::Func(*i as u16),
            };
            (at + off, to)
        }));
    }
    d.bytes.resize(d.bytes.len().div_ceil(4) * 4, 0);
    d.read_only = DATA + d.bytes.len() as u32;
    for s in &u.strings {
        d.strings.push(DATA + d.bytes.len() as u32);
        d.bytes.extend_from_slice(s);
        d.bytes.push(0);
    }
    if DATA + d.bytes.len() as u32 > HEAP {
        return Err(Problem::new(
            1,
            1,
            1,
            "The global variables and strings need more than the 8 KB this machine has for them.",
        )
        .hint("Make the arrays smaller."));
    }
    Ok(d)
}

/// Arrays and structs start on a word, which keeps memory drawings in tidy rows.
fn slot_align(t: &Ty, u: &Unit) -> u32 {
    match t {
        Ty::Array(..) | Ty::Struct(_) => t.align(&u.structs).max(4),
        _ => t.align(&u.structs),
    }
}

fn round_up(n: i32, a: i32) -> i32 {
    (n + a - 1) / a * a
}

fn fits(n: i32) -> bool {
    (-2048..2048).contains(&n)
}

fn is_cmp(op: BinOp) -> bool {
    matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne)
}

fn negate(op: BinOp) -> BinOp {
    match op {
        BinOp::Lt => BinOp::Ge,
        BinOp::Ge => BinOp::Lt,
        BinOp::Gt => BinOp::Le,
        BinOp::Le => BinOp::Gt,
        BinOp::Eq => BinOp::Ne,
        _ => BinOp::Eq,
    }
}

fn is_struct(t: &Ty) -> bool {
    matches!(t, Ty::Struct(_))
}

fn is_lvalue(e: &Expr) -> bool {
    match &e.k {
        EK::Local(_) | EK::Global(_) | EK::Str(_) | EK::Deref(_) => true,
        EK::Member(x, _) => is_lvalue(x),
        _ => false,
    }
}

/// Can be put in any register without touching another one.
fn is_simple(e: &Expr) -> bool {
    match &e.k {
        EK::Num(_) | EK::Func(_) => true,
        EK::Local(_) | EK::Global(_) => !is_struct(&e.ty),
        EK::Addr(x) | EK::Decay(x) => matches!(x.k, EK::Local(_) | EK::Global(_) | EK::Str(_)),
        EK::Cast(x) => is_simple(x) && !needs_code(&x.ty, &e.ty),
        _ => false,
    }
}

/// Whether converting between these types changes the register.
fn needs_code(from: &Ty, to: &Ty) -> bool {
    match to {
        Ty::Bool => *from != Ty::Bool,
        Ty::Char => !matches!(from, Ty::Char | Ty::Bool),
        Ty::UChar => !matches!(from, Ty::UChar | Ty::Bool),
        Ty::Short => !matches!(from, Ty::Char | Ty::UChar | Ty::Short | Ty::Bool),
        Ty::UShort => !matches!(from, Ty::UChar | Ty::UShort | Ty::Bool),
        _ => false,
    }
}

impl<'a> Gen<'a> {
    fn pc(&self) -> u32 {
        TEXT + 4 * self.code.len() as u32
    }
    fn size(&self, t: &Ty) -> u32 {
        t.size(&self.u.structs)
    }
    fn text(&self, sp: Span) -> String {
        let l = self.src.get(sp.line as usize - 1).copied().unwrap_or("");
        l.get(sp.col as usize - 1..(sp.col + sp.len) as usize - 1).unwrap_or("").to_string()
    }
    fn r(&self, d: usize, sp: Span) -> R<u8> {
        POOL.get(d).copied().ok_or_else(|| {
            Problem::new(sp.line, sp.col, sp.len, "This expression is nested too deeply for the machine's registers.")
                .hint("Split it into two statements.")
        })
    }

    // ---- writing instructions

    fn push(&mut self, i: Ins, text: Option<String>) {
        if let Some(text) = text {
            self.lines.push(AsmLine { addr: self.pc(), text, line: self.line, label: false });
        }
        let mut m = Meta::default();
        if let Some(p) = self.next_point.take() {
            m.point = p as u32 + 1;
        }
        if !self.next_marks.is_empty() {
            self.marks.push(std::mem::take(&mut self.next_marks));
            m.marks = self.marks.len() as u32;
        }
        self.code.push(i);
        self.meta.push(m);
        self.dead = i.op == Op::Jal && i.rd == ZERO;
    }
    fn op(&mut self, op: Op, rd: u8, rs1: u8, rs2: u8, imm: i32) {
        let i = Ins::new(op, rd, rs1, rs2, imm);
        let t = i.show(self.pc());
        self.push(i, Some(t));
    }
    fn op_as(&mut self, op: Op, rd: u8, rs1: u8, rs2: u8, imm: i32, text: String) {
        self.push(Ins::new(op, rd, rs1, rs2, imm), Some(text));
    }
    fn note(&mut self, s: &str) {
        if let Some(l) = self.lines.last_mut().filter(|l| !s.is_empty() && !l.label) {
            l.text = format!("{:<20} # {s}", l.text);
        }
    }
    fn make(&mut self, m: Make) {
        self.meta.last_mut().expect("an instruction made this pointer").make = m;
    }
    fn label(&mut self) -> Label {
        self.labels.push(None);
        self.labels.len() - 1
    }
    fn bind(&mut self, l: Label) {
        self.labels[l] = Some(self.code.len());
        self.name(&format!(".L{l}"));
        self.dead = false;
    }
    fn name(&mut self, n: &str) {
        self.lines.push(AsmLine { addr: self.pc(), text: format!("{n}:"), line: self.line, label: true });
    }
    fn li(&mut self, rd: u8, v: i32) {
        let text = format!("li {}, {v}", REGS[rd as usize]);
        let (hi, lo) = hi_lo(v);
        if hi == 0 {
            self.op_as(Op::Addi, rd, ZERO, 0, lo, text);
        } else {
            self.op_as(Op::Lui, rd, 0, 0, hi, text);
            if lo != 0 {
                self.push(Ins::new(Op::Addi, rd, rd, 0, lo), None);
            }
        }
    }
    fn mv(&mut self, rd: u8, rs: u8) {
        if rd != rs {
            self.op_as(Op::Addi, rd, rs, 0, 0, format!("mv {}, {}", REGS[rd as usize], REGS[rs as usize]));
        }
    }
    fn nop(&mut self) {
        self.op_as(Op::Addi, ZERO, ZERO, 0, 0, "nop".into());
    }
    fn la_data(&mut self, rd: u8, p: &Place) {
        let (hi, lo) = hi_lo(p.off);
        let name = self.data_name(p);
        self.op_as(Op::Lui, rd, 0, 0, hi, format!("la {}, {name}", REGS[rd as usize]));
        self.push(Ins::new(Op::Addi, rd, rd, 0, lo), None);
        self.make(p.root);
    }
    fn data_name(&self, p: &Place) -> String {
        let (name, at) = match p.root {
            Make::Global(i) => (self.u.globals[i as usize].name.clone(), self.global_addr[i as usize]),
            Make::Str(i) => (format!(".str{i}"), self.string_addr[i as usize]),
            _ => (format!("{:#x}", p.off), p.off as u32),
        };
        match p.off as u32 - at {
            0 => name,
            n => format!("{name}+{n}"),
        }
    }
    fn la_fn(&mut self, rd: u8, i: usize) {
        self.used[i] = true;
        self.fixes.push((self.code.len(), i, Fix::Hi));
        self.op_as(Op::Lui, rd, 0, 0, 0, format!("la {}, {}", REGS[rd as usize], self.u.fns[i].name));
        self.fixes.push((self.code.len(), i, Fix::Lo));
        self.push(Ins::new(Op::Addi, rd, rd, 0, 0), None);
        self.make(Make::Func(i as u16));
    }
    fn call_fn(&mut self, i: usize) {
        self.used[i] = true;
        self.fixes.push((self.code.len(), i, Fix::Jump));
        self.op_as(Op::Jal, RA, 0, 0, 0, format!("call {}", self.u.fns[i].name));
    }
    fn jump(&mut self, l: Label) {
        self.fixes.push((self.code.len(), l, Fix::Jump));
        self.op_as(Op::Jal, ZERO, 0, 0, 0, format!("j .L{l}"));
    }
    fn branch(&mut self, op: BinOp, unsigned: bool, a: u8, b: u8, l: Label) {
        if self.long {
            let over = self.label();
            self.branch_near(negate(op), unsigned, a, b, over);
            self.jump(l);
            self.bind(over);
        } else {
            self.branch_near(op, unsigned, a, b, l);
        }
    }
    fn branch_near(&mut self, op: BinOp, unsigned: bool, a: u8, b: u8, l: Label) {
        let (name, ins) = match op {
            BinOp::Eq => ("beq", Ins::new(Op::Beq, 0, a, b, 0)),
            BinOp::Ne => ("bne", Ins::new(Op::Bne, 0, a, b, 0)),
            BinOp::Lt => ("blt", Ins::new(Op::Blt, 0, a, b, 0)),
            BinOp::Ge => ("bge", Ins::new(Op::Bge, 0, a, b, 0)),
            BinOp::Gt => ("bgt", Ins::new(Op::Blt, 0, b, a, 0)),
            _ => ("ble", Ins::new(Op::Bge, 0, b, a, 0)),
        };
        let eq = matches!(op, BinOp::Eq | BinOp::Ne);
        let ins = match ins.op {
            Op::Blt if unsigned => Ins { op: Op::Bltu, ..ins },
            Op::Bge if unsigned => Ins { op: Op::Bgeu, ..ins },
            _ => ins,
        };
        let (x, y) = (REGS[a as usize], REGS[b as usize]);
        let text = if b == ZERO && (eq || !unsigned) {
            format!("{name}z {x}, .L{l}")
        } else {
            format!("{name}{} {x}, {y}, .L{l}", if unsigned && !eq { "u" } else { "" })
        };
        self.fixes.push((self.code.len(), l, Fix::Branch));
        self.push(ins, Some(text));
    }
    /// Loads or stores `r` at an offset from s0.
    fn frame_op(&mut self, op: Op, r: u8, off: i32, note: &str) {
        let (base, o) = if fits(off) {
            (S0, off)
        } else {
            self.li(T6, off);
            self.op(Op::Add, T6, S0, T6, 0);
            (T6, 0)
        };
        self.mem_op(op, r, base, o);
        self.note(note);
    }
    fn mem_op(&mut self, op: Op, r: u8, base: u8, off: i32) {
        if matches!(op, Op::Sb | Op::Sh | Op::Sw) {
            self.op(op, 0, base, r, off);
        } else {
            self.op(op, r, base, 0, off);
        }
    }
    fn slot(&mut self, d: usize) -> i32 {
        if self.spill[d] == 0 {
            self.low = -round_up(-self.low + 4, 4);
            self.spill[d] = self.low;
        }
        self.spill[d]
    }

    // ---- steps

    fn new_point(&mut self, span: Span, kind: PointKind) -> usize {
        let i = self.points.len();
        let parent = if kind == PointKind::Resume { self.point } else { i };
        self.points.push(Point { span, func: self.fi, kind, parent, visible: self.visible });
        i
    }
    fn begin(&mut self, p: usize) {
        self.point = self.points[p].parent;
        self.line = self.points[p].span.line;
        self.next_point = Some(p);
    }
    fn step(&mut self, span: Span, kind: PointKind) -> usize {
        let p = self.new_point(span, kind);
        self.begin(p);
        p
    }

    fn step_for(&mut self, span: Span, kind: PointKind, e: &Expr) -> usize {
        let p = self.step(span, kind);
        self.exprs.insert(p, e.clone());
        p
    }

    // ---- functions

    /// Where each variable goes, from the caller's stack pointer, and how far down that reaches.
    fn layout(&self, f: &Function) -> (Vec<i32>, i32) {
        let Ty::Func(ft) = &self.u.fns[f.sym].ty else { unreachable!("functions have function types") };
        // The first variable declared sits closest to the return address, as gcc does it, so an
        // array that is written past its end reaches what a real one would reach.
        let mut low = -8;
        let mut offs = vec![0; f.locals.len()];
        let rank = |l: &Local| if l.hidden { 2 } else { l.param as u8 };
        let in_regs = 8 - is_struct(&ft.ret) as usize;
        for (k, &i) in f.params.iter().enumerate().skip(in_regs) {
            offs[i] = (k - in_regs) as i32 * 4;
        }
        for pass in 0..3 {
            for (i, l) in f
                .locals
                .iter()
                .enumerate()
                .filter(|(i, l)| rank(l) == pass && !f.params.iter().skip(in_regs).any(|p| p == i))
            {
                low = -round_up(-low + self.size(&l.ty) as i32, slot_align(&l.ty, self.u) as i32);
                offs[i] = low;
            }
        }
        (offs, low)
    }

    fn function(&mut self) -> R<Func> {
        let f = self.f;
        let sym = &self.u.fns[f.sym];
        let Ty::Func(ft) = &sym.ty else { unreachable!("functions have function types") };
        if f.locals.len() > 120 {
            return Err(Problem::new(
                f.line,
                1,
                1,
                format!("{} has more variables than Lowstack can follow.", sym.name),
            )
            .hint("Move some of its work into another function."));
        }
        let (offs, mut low) = self.layout(f);
        self.offs = offs;
        if self.twist == Some("stays-linked") {
            link_copies(&f.body, &f.locals, &mut self.offs);
        }
        if is_struct(&ft.ret) {
            low = -round_up(-low + 4, 4);
            self.ret_slot = low;
        }
        let mut frame = round_up(-low, 16);
        let start = self.pc();
        loop {
            let mark = (
                self.code.len(),
                self.lines.len(),
                self.labels.len(),
                self.fixes.len(),
                self.points.len(),
                self.marks.len(),
                self.narrow.len(),
                self.spans.len(),
            );
            let need = self.body(low, frame, is_struct(&ft.ret))?;
            if need <= frame {
                break;
            }
            // It needed room to park values around calls: generate again with a larger frame.
            frame = need;
            self.code.truncate(mark.0);
            self.meta.truncate(mark.0);
            self.lines.truncate(mark.1);
            self.labels.truncate(mark.2);
            self.fixes.truncate(mark.3);
            self.points.truncate(mark.4);
            self.marks.truncate(mark.5);
            self.narrow.truncate(mark.6);
            self.spans.truncate(mark.7);
        }
        Ok(Func {
            name: sym.name.clone(),
            start,
            end: self.pc(),
            locals: f
                .locals
                .iter()
                .zip(&self.offs)
                .map(|(l, o)| LocalVar {
                    name: l.name.clone(),
                    ty: l.ty.clone(),
                    off: *o,
                    size: self.size(&l.ty),
                    param: l.param,
                    line: l.line,
                    hidden: l.hidden,
                })
                .collect(),
            ret: ft.ret.clone(),
            line: f.line,
            end_line: f.end.line,
            lib: false,
            frame: frame as u32,
        })
    }

    fn body(&mut self, low: i32, frame: i32, returns_struct: bool) -> R<i32> {
        let f = self.f;
        self.low = low;
        self.spill = [0; POOL.len()];
        self.line = f.line;
        self.ret = self.label();
        self.labels[f.sym] = Some(self.code.len());
        self.dead = false;
        let is_main = self.u.fns[f.sym].name == "main";
        self.name(&self.u.fns[f.sym].name);
        let big = frame > 2032;
        let first = if big { 16 } else { frame };
        self.op(Op::Addi, SP, SP, 0, -first);
        self.op(Op::Sw, 0, SP, RA, first - 4);
        self.op(Op::Sw, 0, SP, S0, first - 8);
        self.op(Op::Addi, S0, SP, 0, first);
        if big {
            self.li(T6, first - frame);
            self.op(Op::Add, SP, SP, T6, 0);
        }
        self.visible = 0;
        if returns_struct {
            self.frame_op(Op::Sw, A0, self.ret_slot, "where to put the result");
        }
        for (k, &i) in f.params.iter().enumerate() {
            let r = A0 + (k + returns_struct as usize) as u8;
            let l = &f.locals[i];
            self.visible |= 1 << i;
            if r > A7 {
                if is_struct(&l.ty) {
                    return Err(Problem::new(l.line, 1, 1, "A struct has to be among the first 8 parameters here.")
                        .hint("Pass a pointer to it instead."));
                }
                continue;
            }
            if is_struct(&l.ty) {
                self.copy(S0, self.offs[i], r, 0, self.size(&l.ty), 0)?;
            } else {
                self.frame_op(store_op(&l.ty), r, self.offs[i], &l.name);
            }
        }
        self.stmts(&f.body)?;
        let falls_off = !self.dead;
        self.drop_last_jump();
        let returns_early = self.fixes.iter().any(|x| x.1 == self.ret);
        if falls_off {
            self.visible = f.params.iter().fold(0, |m, i| m | 1 << i) | self.top_level_locals();
            self.step(f.end, PointKind::End);
            if is_main {
                self.li(A0, 0);
            } else if returns_early {
                self.nop();
            }
        }
        self.bind(self.ret);
        self.line = f.end.line;
        if self.twisted("locals-last") && !is_main {
            // The memory of this call is never handed to another one.
            self.op(Op::Lw, RA, S0, 0, -4);
            self.op(Op::Lw, S0, S0, 0, -8);
            self.op_as(Op::Jalr, ZERO, RA, 0, 0, "ret".into());
            return Ok(round_up(-self.low, 16));
        }
        if big || self.twisted("locals-last") {
            self.op(Op::Addi, SP, S0, 0, -first);
        }
        self.op(Op::Lw, RA, SP, 0, first - 4);
        self.op(Op::Lw, S0, SP, 0, first - 8);
        self.op(Op::Addi, SP, SP, 0, first);
        self.op_as(Op::Jalr, ZERO, RA, 0, 0, "ret".into());
        Ok(round_up(-self.low, 16))
    }

    fn top_level_locals(&self) -> u128 {
        self.f.locals.iter().enumerate().filter(|(_, l)| l.block == 0 && !l.hidden).fold(0, |m, (i, _)| m | 1 << i)
    }

    /// `return` as the last statement needs no jump to the exit right below it.
    fn drop_last_jump(&mut self) {
        let at = self.code.len().wrapping_sub(1);
        let bound_here = self.labels.iter().any(|l| *l == Some(at + 1));
        let is_ret = matches!(self.fixes.last(), Some((i, l, Fix::Jump)) if *i == at && *l == self.ret);
        if is_ret && !bound_here && self.meta[at].point == 0 && self.meta[at].marks == 0 {
            self.code.pop();
            self.meta.pop();
            self.fixes.pop();
            self.lines.pop();
        }
    }

    // ---- statements

    fn stmts(&mut self, items: &'a [Stmt]) -> R<()> {
        let mut at = 0;
        while at < items.len() {
            let row = items[at..].iter().take(4).take_while(|s| plain_assignment(s)).count();
            if self.twisted("all-at-once") && row > 1 {
                self.together(&items[at..at + row])?;
                at += row;
            } else {
                self.stmt(&items[at])?;
                at += 1;
            }
        }
        Ok(())
    }

    fn stmt(&mut self, s: &'a Stmt) -> R<()> {
        self.line = s.sp.line;
        match &s.k {
            SK::Empty => {}
            SK::Block(items, _) => {
                let v = self.visible;
                self.stmts(items)?;
                self.visible = v;
            }
            SK::Decl { var, init, zero } => {
                self.visible |= 1 << var;
                if init.is_empty() {
                    if !self.loops.is_empty() {
                        self.next_marks.push(Mark::Kill(*var as u16));
                        self.nop();
                    }
                    return Ok(());
                }
                let p = self.step(s.sp, PointKind::Decl);
                if let ([it], false) = (init.as_slice(), zero) {
                    let l = &self.f.locals[*var];
                    let to = Expr { k: EK::Local(*var), ty: l.ty.clone(), sp: s.sp };
                    self.exprs.insert(
                        p,
                        Expr { k: EK::Assign(Box::new(to), Box::new(it.e.clone())), ty: l.ty.clone(), sp: s.sp },
                    );
                }
                self.init_local(*var, init, *zero)?;
            }
            SK::Expr(e) => {
                self.step_for(s.sp, PointKind::Stmt, e);
                self.effect(e, true)?;
            }
            SK::If(c, then, other) => {
                let p = self.step_for(c.sp, PointKind::Cond(CondKind::If), c);
                let no = self.label();
                self.jump_if(c, false, no, 0)?;
                self.next_marks.push(Mark::Taken(p as u32, true));
                self.stmt(then)?;
                match other {
                    Some(o) => {
                        let end = self.label();
                        if !self.dead {
                            self.jump(end);
                        }
                        self.bind(no);
                        self.next_marks.push(Mark::Taken(p as u32, false));
                        self.stmt(o)?;
                        self.bind(end);
                    }
                    None => {
                        self.bind(no);
                        self.next_marks.push(Mark::Taken(p as u32, false));
                    }
                }
            }
            SK::While(c, body) => {
                let (top, end) = (self.label(), self.label());
                self.bind(top);
                let p = self.step_for(c.sp, PointKind::Cond(CondKind::While), c);
                self.jump_if(c, false, end, 0)?;
                self.next_marks.push(Mark::Taken(p as u32, true));
                self.loop_body(body, end, top)?;
                self.line = c.sp.line;
                self.jump(top);
                self.bind(end);
                self.next_marks.push(Mark::Taken(p as u32, false));
            }
            SK::DoWhile(body, c) => {
                let (top, again, end) = (self.label(), self.label(), self.label());
                let p = self.new_point(c.sp, PointKind::Cond(CondKind::DoWhile));
                self.exprs.insert(p, c.clone());
                self.bind(top);
                self.next_marks.push(Mark::Taken(p as u32, true));
                self.loop_body(body, end, again)?;
                self.bind(again);
                self.begin(p);
                self.jump_if(c, true, top, 0)?;
                self.bind(end);
                self.next_marks.push(Mark::Taken(p as u32, false));
            }
            SK::For(init, cond, inc, body) => {
                self.stmts(init)?;
                let (top, again, end) = (self.label(), self.label(), self.label());
                self.bind(top);
                let p = match cond {
                    Some(c) => {
                        let p = self.step_for(c.sp, PointKind::Cond(CondKind::For), c);
                        self.jump_if(c, false, end, 0)?;
                        self.next_marks.push(Mark::Taken(p as u32, true));
                        Some(p)
                    }
                    None => None,
                };
                self.loop_body(body, end, again)?;
                self.bind(again);
                self.line = s.sp.line;
                if let Some(e) = inc {
                    self.step_for(e.sp, PointKind::Stmt, e);
                    self.effect(e, true)?;
                }
                self.jump(top);
                self.bind(end);
                if let Some(p) = p {
                    self.next_marks.push(Mark::Taken(p as u32, false));
                }
            }
            SK::Switch(e, body) => self.switch(e, body)?,
            SK::Case(_) | SK::Default => {
                let sw = self.switches.last_mut().expect("case is inside a switch");
                let l = sw.labels[sw.next];
                sw.next += 1;
                self.bind(l);
            }
            SK::Return(e) => {
                let p = self.step(s.sp, PointKind::Return);
                if let Some(e) = e {
                    self.exprs.insert(p, e.clone());
                }
                match e {
                    Some(e) if is_struct(&e.ty) => {
                        self.gen(e, 0)?;
                        self.frame_op(Op::Lw, POOL[1], self.ret_slot, "");
                        self.copy(POOL[1], 0, POOL[0], 0, self.size(&e.ty), 2)?;
                    }
                    Some(e) if is_simple(e) => self.into(e, A0)?,
                    Some(e) => {
                        self.gen(e, 0)?;
                        self.mv(A0, POOL[0]);
                    }
                    None => {}
                }
                self.jump(self.ret);
            }
            SK::Break => {
                self.step(s.sp, PointKind::Stmt);
                self.jump(self.loops.last().expect("break is inside a loop or switch").0);
            }
            SK::Continue => {
                self.step(s.sp, PointKind::Stmt);
                let to = self.loops.iter().rev().find_map(|l| l.1).expect("continue is inside a loop");
                self.jump(to);
            }
        }
        Ok(())
    }

    fn loop_body(&mut self, body: &'a Stmt, end: Label, again: Label) -> R<()> {
        self.loops.push((end, Some(again)));
        self.stmt(body)?;
        self.loops.pop();
        Ok(())
    }

    fn switch(&mut self, e: &'a Expr, body: &'a Stmt) -> R<()> {
        let mut cases = Vec::new();
        collect_cases(body, &mut cases);
        let end = self.label();
        let mut sw = Switch::default();
        self.step_for(e.sp, PointKind::Cond(CondKind::Switch), e);
        self.gen(e, 0)?;
        let mut other = end;
        for (i, (v, sp)) in cases.iter().enumerate() {
            let l = self.label();
            sw.labels.push(l);
            if cases[..i].iter().any(|c| c.0 == *v) {
                let what = v.map_or("defaults".into(), |v| format!("cases for {v}"));
                return Err(Problem::new(sp.line, sp.col, sp.len, format!("This switch has two {what}.")));
            }
            match v {
                None => other = l,
                Some(0) => self.branch(BinOp::Eq, false, POOL[0], ZERO, l),
                Some(v) => {
                    self.li(POOL[1], *v as i32);
                    self.branch(BinOp::Eq, false, POOL[0], POOL[1], l);
                }
            }
        }
        self.jump(other);
        self.switches.push(sw);
        self.loops.push((end, None));
        self.stmt(body)?;
        self.loops.pop();
        self.switches.pop();
        self.bind(end);
        Ok(())
    }

    fn init_local(&mut self, var: usize, init: &'a [InitItem], zero: bool) -> R<()> {
        let l = &self.f.locals[var];
        let off = self.offs[var];
        let name = l.name.clone();
        if let ([it], false) = (init, zero) {
            if is_struct(&it.ty) {
                self.gen(&it.e, 0)?;
                return self.copy(S0, off, POOL[0], 0, self.size(&it.ty), 1);
            }
            let zero_reg = matches!(it.e.k, EK::Num(0));
            if !zero_reg {
                self.gen(strip(&it.e), 0)?;
            }
            self.frame_op(store_op(&it.ty), if zero_reg { ZERO } else { POOL[0] }, off + it.off as i32, &name);
            return Ok(());
        }
        // Build the bytes that are known now, write them a word at a time, then the rest.
        let size = self.size(&l.ty) as usize;
        let mut image = vec![0u8; size];
        let mut later = Vec::new();
        for it in init {
            match crate::parser::fold(&it.e) {
                Some(v) => {
                    let n = self.size(&it.ty) as usize;
                    image[it.off as usize..it.off as usize + n].copy_from_slice(&(v as u32).to_le_bytes()[..n]);
                }
                None => later.push(it),
            }
        }
        let sparse = size > 64 && image.iter().filter(|b| **b != 0).count() * 4 < size;
        if sparse {
            let place = Place { base: Base::Frame, off, root: Make::Local(var as u16), narrow: None };
            self.address(&place, 0, A0)?;
            self.li(A0 + 1, 0);
            self.li(A0 + 2, size as i32);
            let i = self.lib("memset");
            self.call_fn(i);
        }
        let mut at = 0;
        while at < size {
            let n = if at + 4 <= size { 4 } else { 1 };
            let mut w = [0u8; 4];
            w[..n].copy_from_slice(&image[at..at + n]);
            let v = i32::from_le_bytes(w);
            if v != 0 || !sparse {
                if v != 0 {
                    self.li(POOL[0], v);
                }
                self.frame_op(
                    if n == 4 { Op::Sw } else { Op::Sb },
                    if v == 0 { ZERO } else { POOL[0] },
                    off + at as i32,
                    &name,
                );
            }
            at += n;
        }
        for it in later {
            self.gen(if is_struct(&it.ty) { &it.e } else { strip(&it.e) }, 0)?;
            if is_struct(&it.ty) {
                self.copy(S0, off + it.off as i32, POOL[0], 0, self.size(&it.ty), 1)?;
            } else {
                self.frame_op(store_op(&it.ty), POOL[0], off + it.off as i32, &name);
            }
        }
        Ok(())
    }

    fn lib(&mut self, name: &str) -> usize {
        // memset and memcpy may be needed by the compiler itself, whatever is included.
        self.u.fns.iter().position(|f| f.name == name && f.lib).expect("the parser always declares memset and memcpy")
    }

    // ---- places in memory

    fn place(&mut self, e: &'a Expr, d: usize) -> R<Place> {
        let reg = |off| Place { base: Base::Reg, off, root: Make::Nothing, narrow: None };
        let mut p = match &e.k {
            EK::Local(i) => Place { base: Base::Frame, off: self.offs[*i], root: Make::Local(*i as u16), narrow: None },
            EK::Global(i) => Place {
                base: Base::Data,
                off: self.global_addr[*i] as i32,
                root: Make::Global(*i as u16),
                narrow: None,
            },
            EK::Str(i) => {
                Place { base: Base::Data, off: self.string_addr[*i] as i32, root: Make::Str(*i as u16), narrow: None }
            }
            EK::Member(x, off) => {
                let mut p = if is_lvalue(x) {
                    self.place(x, d)?
                } else {
                    self.gen(x, d)?;
                    reg(0)
                };
                p.off += *off as i32;
                p.narrow = match &e.ty {
                    Ty::Array(t, _) => Some((self.size(&e.ty), self.size(t), self.text(e.sp))),
                    _ => None,
                };
                p
            }
            EK::Deref(ptr) => match &ptr.k {
                EK::Decay(a) => {
                    let mut p = self.place(a, d)?;
                    p.narrow = None;
                    p
                }
                EK::PtrAdd { p: q, i, scale, sub } if matches!(i.k, EK::Num(_)) => {
                    let EK::Num(n) = i.k else { unreachable!() };
                    let n = if *sub { -n } else { n };
                    let by = (n as i32).wrapping_mul(*scale as i32);
                    match &q.k {
                        // A constant index inside the array needs no arithmetic. One outside it
                        // goes the long way round, where the machine can catch it.
                        EK::Decay(a) if matches!(a.ty, Ty::Array(_, len) if (0..len as i64).contains(&n)) => {
                            let mut p = self.place(a, d)?;
                            p.off += by;
                            p.narrow = None;
                            p
                        }
                        _ => {
                            self.gen(q, d)?;
                            reg(by)
                        }
                    }
                }
                _ => {
                    self.gen(ptr, d)?;
                    reg(0)
                }
            },
            _ => {
                self.gen(e, d)?;
                reg(0)
            }
        };
        if p.base == Base::Reg && !fits(p.off) {
            let r = self.r(d, e.sp)?;
            self.li(T6, p.off);
            self.op(Op::Add, r, r, T6, 0);
            p.off = 0;
        }
        Ok(p)
    }

    /// Puts the address of a place in `rd`.
    fn address(&mut self, p: &Place, d: usize, rd: u8) -> R<()> {
        match p.base {
            Base::Frame => {
                if fits(p.off) {
                    self.op(Op::Addi, rd, S0, 0, p.off);
                } else {
                    self.li(rd, p.off);
                    self.op(Op::Add, rd, S0, rd, 0);
                }
                self.make(p.root);
                if let Make::Local(i) = p.root {
                    let n = self.f.locals[i as usize].name.clone();
                    self.note(&if n.is_empty() { String::new() } else { format!("&{n}") });
                }
            }
            Base::Data => self.la_data(rd, p),
            Base::Reg if p.off != 0 || rd != POOL[d] => {
                if p.off != 0 {
                    self.op(Op::Addi, rd, POOL[d], 0, p.off);
                } else {
                    self.mv(rd, POOL[d]);
                }
            }
            Base::Reg => {}
        }
        if let Some((size, element, name)) = &p.narrow {
            // With no instruction of its own, the narrowing rides on the one that made the
            // pointer, unless code from two branches meets here.
            let meets = self.labels.contains(&Some(self.code.len()));
            let last = self.meta.last().expect("an instruction made this pointer");
            if !meets && (p.base != Base::Reg || last.make == Make::Nothing) {
                self.narrow.push(Narrow { size: *size, element: *element, name: name.clone(), root: p.root });
                self.make(Make::Narrow(self.narrow.len() as u16 - 1));
            }
        }
        Ok(())
    }

    /// Remembers which expression the last instruction reads or writes for.
    fn blame(&mut self, sp: Span) {
        self.spans.push(sp);
        self.meta.last_mut().expect("an instruction touched memory").span = self.spans.len() as u32;
    }

    fn load(&mut self, p: &Place, e: &Expr, d: usize, rd: u8) {
        let op = load_op(&e.ty);
        match p.base {
            Base::Frame => {
                let n = self.frame_name(p);
                self.frame_op(op, rd, p.off, &n);
            }
            Base::Data => {
                self.la_data(rd, p);
                self.mem_op(op, rd, rd, 0);
            }
            Base::Reg => self.mem_op(op, rd, POOL[d], p.off),
        }
        self.blame(e.sp);
    }
    fn store(&mut self, p: &Place, e: &Expr, d: usize, rs: u8) {
        if self.twisted("never-reaches") && through_param(e, self.f) {
            return self.nop();
        }
        let op = store_op(&e.ty);
        match p.base {
            Base::Frame => {
                let n = self.frame_name(p);
                self.frame_op(op, rs, p.off, &n);
            }
            Base::Data => {
                self.la_data(T6, p);
                self.mem_op(op, rs, T6, 0);
            }
            Base::Reg => self.mem_op(op, rs, POOL[d], p.off),
        }
        self.blame(e.sp);
    }
    fn frame_name(&self, p: &Place) -> String {
        let Make::Local(i) = p.root else { return String::new() };
        let (l, at) = (&self.f.locals[i as usize], (p.off - self.offs[i as usize]) as u32);
        match &l.ty {
            Ty::Array(t, _) if !matches!(**t, Ty::Array(..) | Ty::Struct(_)) => {
                format!("{}[{}]", l.name, at / self.size(t))
            }
            Ty::Struct(s) => match self.u.structs[*s].fields.iter().find(|f| f.off == at) {
                Some(f) => format!("{}.{}", l.name, f.name),
                None => l.name.clone(),
            },
            _ => l.name.clone(),
        }
    }

    /// Copies a struct a word at a time through t6. `live` pool registers survive.
    fn copy(&mut self, to: u8, to_off: i32, from: u8, from_off: i32, size: u32, live: usize) -> R<()> {
        if size > 96 || !fits(to_off + size as i32) || !fits(to_off) {
            self.save(live);
            // `to` may be a1 already when a parameter is copied, so t6 carries it across.
            self.li(T6, to_off);
            self.op(Op::Add, T6, to, T6, 0);
            self.mv(A0 + 1, from);
            self.mv(A0, T6);
            self.li(A0 + 2, size as i32);
            let i = self.lib("memcpy");
            self.call_fn(i);
            self.restore(live);
            return Ok(());
        }
        let mut at = 0;
        while at < size {
            let n = if at + 4 <= size { 4 } else { 1 };
            let (l, s) = if n == 4 { (Op::Lw, Op::Sw) } else { (Op::Lb, Op::Sb) };
            for (op, base, off) in [(l, from, from_off), (s, to, to_off)] {
                self.mem_op(op, T6, base, off + at as i32);
                self.meta.last_mut().expect("just written").copy = true;
            }
            at += n;
        }
        Ok(())
    }

    fn save(&mut self, live: usize) {
        for (k, r) in POOL.iter().enumerate().take(live) {
            let s = self.slot(k);
            self.frame_op(Op::Sw, *r, s, "keep across the call");
        }
    }
    fn restore(&mut self, live: usize) {
        for (k, r) in POOL.iter().enumerate().take(live) {
            let s = self.slot(k);
            self.frame_op(Op::Lw, *r, s, "");
        }
    }

    // ---- expressions

    /// Runs an expression for what it does, not for its value.
    fn effect(&mut self, e: &'a Expr, last: bool) -> R<()> {
        match &e.k {
            EK::Assign(l, r) => self.assign(l, r, 0, false),
            EK::AssignOp { .. } | EK::IncDec { .. } => self.update(e, 0, false),
            EK::Call { .. } => self.call(e, 0, false, last),
            EK::Comma(a, b) => {
                self.effect(a, false)?;
                self.effect(b, last)
            }
            EK::Cast(x) if e.ty == Ty::Void => self.effect(x, last),
            EK::Cond(c, x, y) => {
                let (no, end) = (self.label(), self.label());
                self.jump_if(c, false, no, 0)?;
                self.effect(x, false)?;
                self.jump(end);
                self.bind(no);
                self.effect(y, false)?;
                self.bind(end);
                Ok(())
            }
            _ => self.gen(e, 0),
        }
    }

    /// A simple expression straight into `rd`.
    fn into(&mut self, e: &'a Expr, rd: u8) -> R<()> {
        match &e.k {
            EK::Num(v) => self.li(rd, *v as i32),
            EK::Func(i) => self.la_fn(rd, *i),
            EK::Cast(x) => self.into(x, rd)?,
            EK::Addr(x) | EK::Decay(x) => {
                let p = self.place(x, 0)?;
                self.address(&p, 0, rd)?;
            }
            _ => {
                let p = self.place(e, 0)?;
                self.load(&p, e, 0, rd);
            }
        }
        Ok(())
    }

    /// The value of `e` in pool register `d`. For a struct, its address.
    fn gen(&mut self, e: &'a Expr, d: usize) -> R<()> {
        let r = self.r(d, e.sp)?;
        if is_simple(e) {
            return self.into(e, r);
        }
        match &e.k {
            EK::Num(_) | EK::Func(_) => unreachable!("simple"),
            EK::Str(_) | EK::Local(_) | EK::Global(_) | EK::Member(..) | EK::Deref(_) => {
                let p = self.place(e, d)?;
                if is_struct(&e.ty) || matches!(e.ty, Ty::Array(..)) {
                    self.address(&p, d, r)?;
                } else {
                    self.load(&p, e, d, r);
                }
            }
            EK::Addr(x) | EK::Decay(x) => {
                let mut p = self.place(x, d)?;
                if matches!(e.k, EK::Addr(_)) {
                    p.narrow = None;
                }
                self.address(&p, d, r)?;
            }
            EK::Neg(x) => {
                self.gen(x, d)?;
                self.op_as(Op::Sub, r, ZERO, r, 0, format!("neg {0}, {0}", REGS[r as usize]));
            }
            EK::BitNot(x) => {
                self.gen(x, d)?;
                self.op_as(Op::Xori, r, r, 0, -1, format!("not {0}, {0}", REGS[r as usize]));
            }
            EK::LogNot(x) => {
                self.gen(x, d)?;
                self.op_as(Op::Sltiu, r, r, 0, 1, format!("seqz {0}, {0}", REGS[r as usize]));
            }
            EK::Bin(op, a, b) => {
                self.gen(a, d)?;
                if let EK::Num(n) = b.k {
                    if self.with_constant(*op, a.ty.is_unsigned(), r, n as i32) {
                        return Ok(());
                    }
                }
                self.gen(b, d + 1)?;
                self.arith(*op, a.ty.is_unsigned(), r, r, POOL[d + 1]);
            }
            EK::PtrAdd { p, i, scale, sub } => {
                self.gen(p, d)?;
                if let EK::Num(n) = i.k {
                    let by = (if *sub { -n } else { n } as i32).wrapping_mul(*scale as i32);
                    if fits(by) {
                        self.op(Op::Addi, r, r, 0, by);
                        return Ok(());
                    }
                }
                self.gen(i, d + 1)?;
                self.scale(POOL[d + 1], *scale);
                self.op(if *sub { Op::Sub } else { Op::Add }, r, r, POOL[d + 1], 0);
            }
            EK::PtrDiff { a, b, scale } => {
                self.gen(a, d)?;
                self.gen(b, d + 1)?;
                self.op(Op::Sub, r, r, POOL[d + 1], 0);
                if scale.is_power_of_two() {
                    if *scale > 1 {
                        self.op(Op::Srai, r, r, 0, scale.trailing_zeros() as i32);
                    }
                } else {
                    self.li(T6, *scale as i32);
                    self.op(Op::Div, r, r, T6, 0);
                }
            }
            EK::LogAnd(..) | EK::LogOr(..) => {
                let (no, end) = (self.label(), self.label());
                self.jump_if(e, false, no, d)?;
                self.li(r, 1);
                self.jump(end);
                self.bind(no);
                self.li(r, 0);
                self.bind(end);
            }
            EK::Cond(c, x, y) => {
                let (no, end) = (self.label(), self.label());
                self.jump_if(c, false, no, d)?;
                self.gen(x, d)?;
                self.jump(end);
                self.bind(no);
                self.gen(y, d)?;
                self.bind(end);
            }
            EK::Cast(x) => {
                self.gen(x, d)?;
                self.convert(&x.ty, &e.ty, r);
            }
            EK::Comma(a, b) => {
                // The left side may use every register, so anything already waiting is parked.
                self.save(d);
                self.effect(a, false)?;
                self.restore(d);
                self.gen(b, d)?;
            }
            EK::Assign(l, x) => self.assign(l, x, d, true)?,
            EK::AssignOp { .. } | EK::IncDec { .. } => self.update(e, d, true)?,
            EK::Call { .. } => self.call(e, d, true, false)?,
        }
        Ok(())
    }

    fn signed(&mut self, on: bool) {
        self.meta.last_mut().expect("follows an instruction").signed = on;
    }

    fn scale(&mut self, r: u8, by: u32) {
        if by.is_power_of_two() {
            if by > 1 {
                self.op(Op::Slli, r, r, 0, by.trailing_zeros() as i32);
            }
        } else {
            self.li(T6, by as i32);
            self.op(Op::Mul, r, r, T6, 0);
        }
    }

    fn convert(&mut self, from: &Ty, to: &Ty, r: u8) {
        if !needs_code(from, to) {
            return;
        }
        let n = REGS[r as usize];
        match to {
            Ty::Bool => self.op_as(Op::Sltu, r, ZERO, r, 0, format!("snez {n}, {n}")),
            Ty::UChar => self.op(Op::Andi, r, r, 0, 255),
            _ => {
                let by = if *to == Ty::Char { 24 } else { 16 };
                self.op(Op::Slli, r, r, 0, by);
                self.op(if *to == Ty::UShort { Op::Srli } else { Op::Srai }, r, r, 0, by);
            }
        }
    }

    /// `r = r op n` in one or two instructions, when the instruction set allows it.
    fn with_constant(&mut self, op: BinOp, unsigned: bool, r: u8, n: i32) -> bool {
        let n12 = fits(n);
        let name = REGS[r as usize];
        match op {
            BinOp::Add if n12 => {
                self.op(Op::Addi, r, r, 0, n);
                self.signed(!unsigned);
            }
            BinOp::Sub if fits(n.wrapping_neg()) && n != i32::MIN => {
                self.op(Op::Addi, r, r, 0, -n);
                self.signed(!unsigned);
            }
            BinOp::And if n12 => self.op(Op::Andi, r, r, 0, n),
            BinOp::Or if n12 => self.op(Op::Ori, r, r, 0, n),
            BinOp::Xor if n12 => self.op(Op::Xori, r, r, 0, n),
            BinOp::Shl if (0..32).contains(&n) => self.op(Op::Slli, r, r, 0, n),
            BinOp::Shr if (0..32).contains(&n) => self.op(if unsigned { Op::Srli } else { Op::Srai }, r, r, 0, n),
            BinOp::Lt if n12 => self.op(if unsigned { Op::Sltiu } else { Op::Slti }, r, r, 0, n),
            BinOp::Eq | BinOp::Ne if fits(n.wrapping_neg()) && n != i32::MIN => {
                if n != 0 {
                    self.op(Op::Addi, r, r, 0, -n);
                }
                if op == BinOp::Eq {
                    self.op_as(Op::Sltiu, r, r, 0, 1, format!("seqz {name}, {name}"));
                } else {
                    self.op_as(Op::Sltu, r, ZERO, r, 0, format!("snez {name}, {name}"));
                }
            }
            _ => return false,
        }
        true
    }

    fn arith(&mut self, op: BinOp, unsigned: bool, rd: u8, a: u8, b: u8) {
        let slt = if unsigned { Op::Sltu } else { Op::Slt };
        let n = REGS[rd as usize];
        match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                let ins = match op {
                    BinOp::Add => Op::Add,
                    BinOp::Sub => Op::Sub,
                    BinOp::Mul => Op::Mul,
                    BinOp::Div if unsigned => Op::Divu,
                    BinOp::Div => Op::Div,
                    _ if unsigned => Op::Remu,
                    _ => Op::Rem,
                };
                self.op(ins, rd, a, b, 0);
                self.signed(!unsigned);
            }
            BinOp::And => self.op(Op::And, rd, a, b, 0),
            BinOp::Or => self.op(Op::Or, rd, a, b, 0),
            BinOp::Xor => self.op(Op::Xor, rd, a, b, 0),
            BinOp::Shl => self.op(Op::Sll, rd, a, b, 0),
            BinOp::Shr => self.op(if unsigned { Op::Srl } else { Op::Sra }, rd, a, b, 0),
            BinOp::Lt => self.op(slt, rd, a, b, 0),
            BinOp::Gt => self.op(slt, rd, b, a, 0),
            BinOp::Le | BinOp::Ge => {
                let (x, y) = if op == BinOp::Le { (b, a) } else { (a, b) };
                self.op(slt, rd, x, y, 0);
                self.op(Op::Xori, rd, rd, 0, 1);
            }
            BinOp::Eq => {
                self.op(Op::Sub, rd, a, b, 0);
                self.op_as(Op::Sltiu, rd, rd, 0, 1, format!("seqz {n}, {n}"));
            }
            BinOp::Ne => {
                self.op(Op::Sub, rd, a, b, 0);
                self.op_as(Op::Sltu, rd, ZERO, rd, 0, format!("snez {n}, {n}"));
            }
        }
    }

    /// Jumps to `l` when the truth of `e` is `want`, and falls through otherwise.
    fn jump_if(&mut self, e: &'a Expr, want: bool, l: Label, d: usize) -> R<()> {
        match &e.k {
            EK::Num(v) => {
                if (*v != 0) == want {
                    self.jump(l);
                }
            }
            EK::LogNot(x) => self.jump_if(x, !want, l, d)?,
            EK::LogAnd(a, b) | EK::LogOr(a, b) => {
                // `a && b` is settled as soon as one side is false, `a || b` as soon as one is true.
                let settles = matches!(e.k, EK::LogOr(..));
                if want == settles {
                    self.jump_if(a, want, l, d)?;
                    self.jump_if(b, want, l, d)?;
                } else {
                    let skip = self.label();
                    self.jump_if(a, settles, skip, d)?;
                    self.jump_if(b, want, l, d)?;
                    self.bind(skip);
                }
            }
            EK::Bin(op, a, b) if is_cmp(*op) => {
                self.gen(a, d)?;
                let rb = if matches!(b.k, EK::Num(0)) {
                    ZERO
                } else {
                    self.gen(b, d + 1)?;
                    POOL[d + 1]
                };
                self.branch(if want { *op } else { negate(*op) }, a.ty.is_unsigned(), POOL[d], rb, l);
            }
            _ => {
                self.gen(e, d)?;
                self.branch(if want { BinOp::Ne } else { BinOp::Eq }, false, POOL[d], ZERO, l);
            }
        }
        Ok(())
    }

    fn assign(&mut self, l: &'a Expr, x: &'a Expr, d: usize, want: bool) -> R<()> {
        let p = self.place(l, d)?;
        // A place worked out in a register keeps that register busy.
        let v = d + (p.base == Base::Reg) as usize;
        if is_struct(&l.ty) {
            self.gen(x, v)?;
            let (base, off) = match p.base {
                Base::Frame => (S0, p.off),
                Base::Reg => (POOL[d], p.off),
                Base::Data => {
                    let r = self.r(v + 1, l.sp)?;
                    self.la_data(r, &p);
                    (r, 0)
                }
            };
            self.copy(base, off, POOL[v], 0, self.size(&l.ty), v + 1)?;
            if want {
                let r = self.r(d, l.sp)?;
                self.address(&p, d, r)?;
            }
            return Ok(());
        }
        let zero = !want && matches!(x.k, EK::Num(0));
        if !zero {
            self.gen(if want { x } else { strip(x) }, v)?;
        }
        let rv = if zero { ZERO } else { self.r(v, x.sp)? };
        self.store(&p, l, d, rv);
        if want {
            self.mv(POOL[d], rv);
        }
        Ok(())
    }

    /// `x += e`, `x++` and their relatives: load, change, store.
    fn update(&mut self, e: &'a Expr, d: usize, want: bool) -> R<()> {
        let (EK::AssignOp { lhs, .. } | EK::IncDec { lhs, .. }) = &e.k else { unreachable!("only updates come here") };
        let p = self.place(lhs, d)?;
        let v = d + (p.base == Base::Reg) as usize;
        let rv = self.r(v, e.sp)?;
        match &e.k {
            EK::IncDec { delta, post, .. } => {
                self.load(&p, lhs, d, rv);
                let keep_old = *post && want;
                let rn = if keep_old { self.r(v + 1, e.sp)? } else { rv };
                if fits(*delta) {
                    self.op(Op::Addi, rn, rv, 0, *delta);
                    self.signed(lhs.ty == Ty::Int);
                } else {
                    self.li(T6, *delta);
                    self.op(Op::Add, rn, rv, T6, 0);
                }
                if want && !keep_old {
                    self.convert(&Ty::Int, &lhs.ty, rn);
                }
                self.store(&p, lhs, d, rn);
            }
            EK::AssignOp { op, rhs, calc, scale, .. } => {
                let constant = match rhs.k {
                    EK::Num(n) => Some((n as i32).wrapping_mul(*scale as i32)),
                    _ => None,
                };
                let easy = |n: i32| {
                    matches!(op, BinOp::Add | BinOp::And | BinOp::Or | BinOp::Xor) && fits(n)
                        || matches!(op, BinOp::Shl | BinOp::Shr)
                        || *op == BinOp::Sub && fits(n.wrapping_neg())
                };
                match constant.filter(|n| easy(*n)) {
                    Some(n) => {
                        self.load(&p, lhs, d, rv);
                        if !self.with_constant(*op, calc.is_unsigned(), rv, n) {
                            self.li(T6, n);
                            self.arith(*op, calc.is_unsigned(), rv, rv, T6);
                        }
                    }
                    None => {
                        let rx = self.r(v + 1, e.sp)?;
                        self.gen(rhs, v + 1)?;
                        self.scale(rx, *scale);
                        self.load(&p, lhs, d, rv);
                        self.arith(*op, calc.is_unsigned(), rv, rv, rx);
                    }
                }
                if want || lhs.ty == Ty::Bool {
                    self.convert(&Ty::Int, &lhs.ty, rv);
                }
                self.store(&p, lhs, d, rv);
            }
            _ => unreachable!("only updates come here"),
        }
        if want {
            self.mv(POOL[d], rv);
        }
        Ok(())
    }

    fn call(&mut self, e: &'a Expr, d: usize, want: bool, last: bool) -> R<()> {
        let EK::Call { f, args, tmp } = &e.k else { unreachable!("only calls come here") };
        let direct = if let EK::Func(i) = f.k { Some(i) } else { None };
        let mut k = d;
        if direct.is_none() {
            if d >= POOL_ARGS {
                self.r(POOL.len(), e.sp)?;
            }
            self.gen(f, k)?;
            k += 1;
        }
        // The first eight words travel in a0 to a7, the rest on the stack.
        let shift = tmp.is_some() as usize;
        let mut held = Vec::new();
        for (i, a) in args.iter().enumerate().filter(|(_, a)| !is_simple(a)) {
            self.gen(a, k)?;
            held.push((i + shift, k));
            k += 1;
        }
        self.save(d);
        for (_, p) in held.iter().filter(|h| h.1 >= POOL_ARGS) {
            let s = self.slot(*p);
            self.frame_op(Op::Sw, POOL[*p], s, "");
        }
        let pushed = round_up((args.len() + shift).saturating_sub(8) as i32 * 4, 16);
        if pushed > 0 {
            self.op(Op::Addi, SP, SP, 0, -pushed);
            for (i, a) in args.iter().enumerate().skip(8 - shift) {
                let at = (i + shift - 8) as i32 * 4;
                let r = match held.iter().find(|h| h.0 == i + shift) {
                    Some((_, p)) if *p < POOL_ARGS => POOL[*p],
                    Some((_, p)) => {
                        let s = self.slot(*p);
                        self.frame_op(Op::Lw, T6, s, "");
                        T6
                    }
                    None => {
                        self.into(a, T6)?;
                        T6
                    }
                };
                self.op(Op::Sw, 0, SP, r, at);
            }
        }
        for (i, p) in held.into_iter().filter(|h| h.0 < 8) {
            let r = A0 + i as u8;
            if p >= POOL_ARGS {
                let s = self.slot(p);
                self.frame_op(Op::Lw, r, s, "");
            } else {
                self.mv(r, POOL[p]);
            }
        }
        for (i, a) in args.iter().enumerate().take(8 - shift).filter(|(_, a)| is_simple(a)) {
            self.into(a, A0 + (i + shift) as u8)?;
        }
        if let Some(t) = tmp {
            let p = Place { base: Base::Frame, off: self.offs[*t], root: Make::Local(*t as u16), narrow: None };
            self.address(&p, 0, A0)?;
        }
        match direct {
            Some(i) => self.call_fn(i),
            None => self.op_as(Op::Jalr, RA, POOL[d], 0, 0, format!("jalr {}", REGS[POOL[d] as usize])),
        }
        let own = direct.is_none_or(|i| !self.u.fns[i].lib);
        if own && !(last && !want) {
            let sp = self.points[self.point].span;
            let p = self.new_point(sp, PointKind::Resume);
            self.next_point = Some(p);
        }
        if let (Some("by-reference"), Some(i)) = (self.twist, direct) {
            self.copy_back(i, args);
        }
        if pushed > 0 {
            self.op(Op::Addi, SP, SP, 0, pushed);
        }
        self.restore(d);
        if want {
            let r = self.r(d, e.sp)?;
            match tmp {
                Some(t) => {
                    let p = Place { base: Base::Frame, off: self.offs[*t], root: Make::Local(*t as u16), narrow: None };
                    self.address(&p, d, r)?;
                }
                None => self.mv(r, A0),
            }
        }
        Ok(())
    }
}

impl<'a> Gen<'a> {
    fn twisted(&self, idea: &str) -> bool {
        self.twist == Some(idea)
    }

    /// Acts out "by-reference": what the function did to its copies happens to the originals.
    fn copy_back(&mut self, callee: usize, args: &'a [Expr]) {
        let Some(f) = self.u.funcs.iter().find(|f| f.sym == callee) else { return };
        let (offs, _) = self.layout(f);
        for (a, p) in args.iter().zip(&f.params) {
            let a = if let EK::Cast(x) = &a.k { x } else { a };
            let EK::Local(v) = a.k else { continue };
            if a.ty.is_int() {
                self.mem_op(load_op(&f.locals[*p].ty), T6, SP, offs[*p]);
                self.frame_op(store_op(&a.ty), T6, self.offs[v], "");
            } else if is_struct(&a.ty) {
                for at in (0..self.size(&a.ty) as i32).step_by(4) {
                    self.mem_op(Op::Lw, T6, SP, offs[*p] + at);
                    self.frame_op(Op::Sw, T6, self.offs[v] + at, "");
                }
            }
        }
    }

    /// Acts out "all-at-once": a row of assignments that all read the values from before the row.
    fn together(&mut self, row: &'a [Stmt]) -> R<()> {
        for (i, s) in row.iter().enumerate() {
            let SK::Expr(Expr { k: EK::Assign(_, x), .. }) = &s.k else { unreachable!("checked by the caller") };
            self.gen(x, i)?;
        }
        for (i, s) in row.iter().enumerate() {
            let SK::Expr(Expr { k: EK::Assign(l, _), .. }) = &s.k else { unreachable!("checked by the caller") };
            self.step(s.sp, PointKind::Stmt);
            let p = self.place(l, POOL.len() - 1)?;
            self.store(&p, l, i, POOL[i]);
        }
        Ok(())
    }
}

fn plain_assignment(s: &Stmt) -> bool {
    matches!(&s.k, SK::Expr(Expr { k: EK::Assign(l, x), .. }) if matches!(l.k, EK::Local(_)) && is_simple(x) && l.ty.is_int())
}

/// Acts out "stays-linked": a variable that was copied from another shares its place.
fn link_copies(body: &[Stmt], locals: &[Local], offs: &mut [i32]) {
    for s in body {
        let pair = match &s.k {
            SK::Decl { var, init, .. } => init.first().map(|i| (*var, &i.e)),
            SK::Expr(Expr { k: EK::Assign(l, x), .. }) => match l.k {
                EK::Local(v) => Some((v, &**x)),
                _ => None,
            },
            SK::Block(b, _) => {
                link_copies(b, locals, offs);
                None
            }
            _ => None,
        };
        if let Some((to, Expr { k: EK::Local(from), .. })) = pair {
            if locals[to].ty.is_int() && locals[to].ty == locals[*from].ty && to != *from {
                offs[to] = offs[*from];
            }
        }
    }
}

/// The parameter an lvalue goes through, as in `*p = 1` or `p->x = 1`.
fn through_param(e: &Expr, f: &Function) -> bool {
    match &e.k {
        EK::Member(x, _) => through_param(x, f),
        EK::Deref(p) => match &p.k {
            EK::Local(i) => f.locals[*i].param,
            EK::PtrAdd { p, .. } => matches!(p.k, EK::Local(i) if f.locals[i].param),
            _ => false,
        },
        _ => false,
    }
}

/// Drops a conversion that the store does anyway.
fn strip(e: &Expr) -> &Expr {
    match &e.k {
        EK::Cast(x) if e.ty != Ty::Bool && x.ty.is_int() && e.ty.is_int() => x,
        _ => e,
    }
}

fn load_op(t: &Ty) -> Op {
    match t {
        Ty::Char => Op::Lb,
        Ty::UChar | Ty::Bool => Op::Lbu,
        Ty::Short => Op::Lh,
        Ty::UShort => Op::Lhu,
        _ => Op::Lw,
    }
}

fn store_op(t: &Ty) -> Op {
    match t {
        Ty::Char | Ty::UChar | Ty::Bool => Op::Sb,
        Ty::Short | Ty::UShort => Op::Sh,
        _ => Op::Sw,
    }
}

/// The cases of this switch in source order, `None` for default.
fn collect_cases(s: &Stmt, out: &mut Vec<(Option<i64>, Span)>) {
    match &s.k {
        SK::Case(v) => out.push((Some(*v), s.sp)),
        SK::Default => out.push((None, s.sp)),
        SK::Block(b, _) => b.iter().for_each(|s| collect_cases(s, out)),
        SK::If(_, t, e) => {
            collect_cases(t, out);
            if let Some(e) = e {
                collect_cases(e, out);
            }
        }
        SK::While(_, b) | SK::DoWhile(b, _) | SK::For(_, _, _, b) => collect_cases(b, out),
        _ => {}
    }
}
