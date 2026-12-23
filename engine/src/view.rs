//! What a screen needs to draw one moment of a run, in the program's own names.

use crate::findings::{count, Finding};
use crate::float::show_real;
use crate::grade::show_call;
use crate::isa::{any_reg, Op, F, RA, SP};
use crate::machine::{End, Obj, Run, Work};
use crate::program::*;
use crate::types::Ty;
use crate::Lang;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Overview<'a> {
    pub steps: usize,
    pub end: &'a End,
    pub findings: &'a [Finding],
    pub output: String,
    pub pins: &'a [(u64, u32)],
    pub levels: &'a [(u32, i32)],
    pub micros: u64,
    pub board: bool,
    pub screen: bool,
    pub work: Work,
    pub scopes: Vec<Scope>,
    /// How the run began, such as `largest({3, 9}, 2)`, when it did not begin at main.
    pub call: Option<String>,
}

/// The lines in which a set of names means these variables. The first one is the globals.
#[derive(Clone, Debug, Serialize)]
pub struct Scope {
    pub func: String,
    pub from: u32,
    pub to: u32,
    pub names: Vec<String>,
}

/// Four bytes of the stack, and whom they belong to.
#[derive(Clone, Debug, Serialize)]
pub struct Bytes {
    pub addr: u32,
    pub func: String,
    pub owner: String,
    pub bytes: [Option<u8>; 4],
}

#[derive(Clone, Debug, Serialize)]
pub struct State {
    pub step: usize,
    pub line: u32,
    pub col: u32,
    pub len: u32,
    pub func: String,
    /// Outermost call first.
    pub frames: Vec<FrameView>,
    pub globals: Vec<Var>,
    pub heap: Vec<Var>,
    pub regs: Vec<RegView>,
    pub stack: Vec<Cell>,
    pub pc: u32,
    /// How much of the output has been printed so far.
    pub printed: u32,
    pub micros: u64,
    pub leds: u32,
    /// What the step before this one did, in a sentence or two.
    pub story: String,
    pub findings: Vec<usize>,
    pub done: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct FrameView {
    pub id: u32,
    pub name: String,
    pub vars: Vec<Var>,
    pub line: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Var {
    pub id: String,
    pub name: String,
    pub ty: String,
    pub addr: u32,
    pub size: u32,
    pub cells: Vec<Cell>,
    /// Cells that were left out of a large array.
    pub more: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub param: bool,
    /// The line of the malloc that made it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Cell {
    pub path: String,
    pub addr: u32,
    pub size: u32,
    pub value: String,
    pub set: bool,
    pub changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<Points>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Points {
    pub addr: u32,
    pub state: PointState,
    /// `x`, `a[2]`, `the block from line 5`.
    pub to: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PointState {
    Ok,
    Null,
    /// Just past the end, which C allows as long as nobody follows it.
    End,
    /// What it pointed to is gone.
    Dead,
    Wild,
}

#[derive(Clone, Debug, Serialize)]
pub struct RegView {
    pub name: &'static str,
    pub value: u32,
    /// The number with a fraction that a floating-point register holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub real: Option<String>,
    /// False for what was left in it before the program began.
    pub set: bool,
    /// For ra: the line that `ret` goes back to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<Points>,
}

const MOST_CELLS: usize = 40;

impl Run {
    pub fn overview(&self) -> Overview<'_> {
        Overview {
            steps: self.steps.len() - 1,
            end: &self.end,
            findings: &self.findings,
            output: String::from_utf8_lossy(&self.out).into_owned(),
            pins: &self.pins,
            levels: &self.levels,
            micros: self.micros,
            board: self.board,
            screen: self.p.globals.iter().any(|g| g.is_device()),
            work: self.work,
            scopes: self.scopes(),
            call: self.inputs.call.as_ref().map(show_call),
        }
    }

    /// The bytes of every running call at step `k`, from low addresses to high, with what is kept
    /// between the variables: the saved frame pointer and the way back.
    pub fn stack_bytes(&mut self, k: usize) -> Vec<Bytes> {
        self.seek(k);
        let mut out: Vec<Bytes> = vec![];
        for id in self.chain(self.at).into_iter().rev() {
            let f = &self.frames[id as usize];
            let func = &self.p.funcs[f.func];
            let low = func.locals.iter().filter(|l| !l.hidden).map(|l| l.off).min().unwrap_or(-8).min(-8);
            for at in (f.top.wrapping_add_signed(low) & !3..f.top).step_by(4) {
                let mine = func.locals.iter().filter(|l| !l.hidden).find_map(|l| {
                    let lo = f.top.wrapping_add(l.off as u32);
                    (lo..lo + l.size).contains(&at).then(|| self.path(&l.ty, l.name.clone(), at - lo))
                });
                let owner = match mine {
                    Some(name) => name,
                    None if at == f.top - 4 => format!("the return address of {}", func.name),
                    None if at == f.top - 8 => format!("the saved frame pointer of {}", func.name),
                    None => String::new(),
                };
                let byte = |i| if self.is_set(at + i, 1) { Some(self.peek(at + i, 1) as u8) } else { None };
                out.push(Bytes {
                    addr: at,
                    func: func.name.clone(),
                    owner,
                    bytes: [byte(0), byte(1), byte(2), byte(3)],
                });
            }
        }
        out
    }

    fn scopes(&self) -> Vec<Scope> {
        let globals = self.p.globals.iter().filter(|g| !g.is_device()).map(|g| g.name.clone()).collect();
        let whole = Scope { func: String::new(), from: 1, to: u32::MAX, names: globals };
        let funcs = self.p.unit.iter().flat_map(|u| u.funcs.iter().map(move |f| (u, f)));
        let inner = funcs.map(|(u, f)| Scope {
            func: u.fns[f.sym].name.clone(),
            from: f.line,
            to: f.end.line,
            names: f.locals.iter().filter(|l| !l.hidden).map(|l| l.name.clone()).collect(),
        });
        std::iter::once(whole).chain(inner).collect()
    }

    /// The moment before step `k`; the last one is after everything.
    pub fn state(&mut self, k: usize) -> State {
        self.seek(k);
        let k = self.at;
        let s = self.steps[k];
        let words = if k > 0 { self.changes(k - 1).1 } else { vec![] };
        let regs = if k > 0 { self.changes(k - 1).0 } else { vec![] };
        let point = self.p.points.get(s.point as usize);
        let sp = point.map(|p| p.span).unwrap_or_default();
        let visible = self.visible_at(k);
        let changed = |at: u32, size: u32| words.iter().any(|w| at < w + 4 && at + size > *w);
        let chain = self.chain(k);
        let c = self.p.lang == Lang::C;
        let frames = chain
            .iter()
            .enumerate()
            .map(|(i, &id)| {
                let f = &self.frames[id as usize];
                let func = &self.p.funcs[f.func];
                let top = i + 1 == chain.len();
                let shown = |v: usize| {
                    if top {
                        visible >> v & 1 == 1
                    } else {
                        self.visible_in_caller(chain[i + 1]) >> v & 1 == 1
                    }
                };
                FrameView {
                    id,
                    name: func.name.clone(),
                    line: if top {
                        sp.line
                    } else {
                        self.line_of_pc(self.frames[chain[i + 1] as usize].ret.wrapping_sub(4)).unwrap_or(0)
                    },
                    vars: func
                        .locals
                        .iter()
                        .enumerate()
                        .filter(|(v, l)| !l.hidden && shown(*v))
                        .map(|(v, l)| {
                            self.var(
                                format!("{id}.{v}"),
                                l.name.clone(),
                                &l.ty,
                                f.top.wrapping_add(l.off as u32),
                                l.param,
                                &changed,
                                k,
                            )
                        })
                        .collect(),
                }
            })
            .collect();
        let globals = self
            .p
            .globals
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.is_device())
            .map(|(i, g)| self.var(format!("g{i}"), g.name.clone(), &g.ty, g.addr, false, &changed, k))
            .collect();
        let heap = self
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| (b.born as usize) < k && b.freed.is_none_or(|f| f as usize >= k) || b.given.is_some())
            .map(|(i, b)| {
                let ty = self.block_type(i as u32, k).unwrap_or(Ty::Int);
                let n = b.size / ty.size(&self.p.structs).max(1);
                let ty = if n == 1 { ty } else { ty.array(n) };
                let made = b.given.is_none().then_some(b.line);
                Var { line: made, ..self.var(format!("h{i}"), self.block_name(i), &ty, b.start, false, &changed, k) }
            })
            .collect();
        let fractions = !c && self.p.ins.iter().any(|i| i.writes() >= F);
        let regs = (0..if fractions { F + 32 } else { F })
            .map(|r| {
                let whole = r < F;
                RegView {
                    name: any_reg(r),
                    value: if whole { self.reg(r) } else { 0 },
                    real: (!whole).then(|| self.show_freg(r - F)),
                    set: self.holds(r, k),
                    note: self.way_back(r),
                    changed: regs.contains(&r),
                    points: (whole.then(|| self.points(self.reg(r), self.reg_obj(r), k, None)).flatten())
                        .filter(|p| p.state != PointState::Null && p.state != PointState::Wild),
                }
            })
            .collect();
        let stack = if c { vec![] } else { self.stack_words(&changed, k) };
        State {
            step: k,
            line: sp.line,
            col: sp.col,
            len: sp.len,
            func: chain.last().map_or(String::new(), |i| self.p.funcs[self.frames[*i as usize].func].name.clone()),
            frames,
            globals,
            heap,
            regs,
            stack,
            pc: s.pc,
            printed: s.out,
            micros: s.micros,
            leds: self.peek(LEDS, 4),
            story: if k > 0 { self.story(k - 1) } else { String::new() },
            findings: self
                .findings
                .iter()
                .enumerate()
                .filter(|(_, f)| k > 0 && f.step as usize == k - 1)
                .map(|(i, _)| i)
                .collect(),
            done: k + 1 == self.steps.len(),
        }
    }

    /// Whether a register holds something the program can rely on. sp and ra do from the start.
    pub(crate) fn holds(&self, r: u8, k: usize) -> bool {
        r == 0 || r == SP || r == RA && self.reg(r) != 0 || self.flow.wrote(r, k)
    }

    /// Where `ret` would go right now, if `r` is the register it uses.
    pub(crate) fn way_back(&self, r: u8) -> Option<String> {
        if r != RA || self.reg(r) == 0 {
            return None;
        }
        let v = self.reg(r);
        if v == self.p.exit_at {
            return Some("the end".into());
        }
        self.line_of_pc(v).map(|line| format!("line {line}"))
    }

    /// Frames that exist before step `k`, outermost first.
    pub fn chain(&self, k: usize) -> Vec<u32> {
        let k = k.min(self.steps.len() - 1);
        let mut out = vec![];
        let mut at = Some(self.steps[k].frame).filter(|i| (*i as usize) < self.frames.len());
        // The end of the run still shows the function it ended in.
        while let Some(i) = at {
            if self.frames[i as usize].entered as usize <= k {
                out.push(i);
            }
            at = self.frames[i as usize].parent;
        }
        out.reverse();
        out
    }

    pub(crate) fn visible_at(&self, k: usize) -> u128 {
        let frame = self.steps[k].frame;
        // The end of the run has no statement of its own, so it shows what the last one could see.
        (0..=k)
            .rev()
            .find_map(|i| self.p.points.get(self.steps[i].point as usize).filter(|_| self.steps[i].frame == frame))
            .map_or(0, |p| p.visible)
    }
    fn visible_in_caller(&self, callee: u32) -> u128 {
        let k = self.frames[callee as usize].entered as usize;
        self.steps.get(k).and_then(|s| self.p.points.get(s.point as usize)).map_or(0, |p| p.visible)
    }

    #[allow(clippy::too_many_arguments)]
    fn var(
        &self,
        id: String,
        name: String,
        ty: &Ty,
        addr: u32,
        param: bool,
        changed: &dyn Fn(u32, u32) -> bool,
        k: usize,
    ) -> Var {
        let mut cells = vec![];
        let mut more = 0;
        self.cells(ty, String::new(), addr, &mut cells, &mut more, changed, k);
        let size = ty.size(&self.p.structs);
        let text = match ty {
            Ty::Array(t, n) if matches!(**t, Ty::Char) && *n > 1 => self.shown_text(addr, *n),
            _ => None,
        };
        Var { id, name, ty: ty.show(&self.p.structs), addr, size, cells, more, text, param, line: None }
    }

    /// The text in some bytes, in quotes, if they hold one and nothing else.
    pub(crate) fn shown_text(&self, addr: u32, n: u32) -> Option<String> {
        let bytes: Vec<u8> = (0..n).map(|i| self.peek(addr + i, 1) as u8).take_while(|c| *c != 0).collect();
        let ended = (bytes.len() as u32) < n && self.is_set(addr, bytes.len() as u32 + 1);
        (ended && bytes.iter().all(|c| (32..127).contains(c) || *c == b'\n' || *c == b'\t'))
            .then(|| format!("{:?}", String::from_utf8_lossy(&bytes)))
    }

    #[allow(clippy::too_many_arguments)]
    fn cells(
        &self,
        ty: &Ty,
        path: String,
        addr: u32,
        out: &mut Vec<Cell>,
        more: &mut u32,
        changed: &dyn Fn(u32, u32) -> bool,
        k: usize,
    ) {
        match ty {
            Ty::Array(t, n) => {
                let s = t.size(&self.p.structs);
                for i in 0..*n {
                    self.cells(t, format!("{path}[{i}]"), addr + i * s, out, more, changed, k);
                }
            }
            Ty::Struct(i) => {
                for f in &self.p.structs[*i].fields {
                    let (addr, size) = (addr + f.off, f.ty.size(&self.p.structs));
                    let blank = (0..size).all(|b| !self.is_set(addr + b, 1));
                    let text = if blank { Some(String::new()) } else { self.shown_text(addr, size) };
                    match text.filter(|_| is_text(&f.ty) && out.len() < MOST_CELLS) {
                        Some(value) => out.push(Cell {
                            path: f.of(&path),
                            addr,
                            size,
                            value,
                            set: !blank,
                            changed: changed(addr, size),
                            points: None,
                        }),
                        None => self.cells(&f.ty, f.of(&path), addr, out, more, changed, k),
                    }
                }
            }
            _ if out.len() >= MOST_CELLS => *more += 1,
            _ => {
                let size = ty.size(&self.p.structs);
                let set = self.is_set(addr, size);
                out.push(Cell {
                    path,
                    addr,
                    size,
                    value: self.show(ty, addr),
                    set,
                    changed: changed(addr, size),
                    points: match ty {
                        Ty::Ptr(t) if set => self.points(self.peek(addr, 4), self.peek_obj(addr), k, Some(t)),
                        _ => None,
                    },
                });
            }
        }
    }

    /// The value at an address as its type reads it.
    pub fn show(&self, ty: &Ty, addr: u32) -> String {
        match ty {
            Ty::Double => show_real(f64::from_bits(self.peek_wide(addr)), false),
            _ => show_value(ty, self.peek(addr, ty.size(&self.p.structs).min(4))),
        }
    }

    /// What a pointer with this value leads to. The start of a struct is also the start of its first
    /// field, and `ty`, what the pointer is declared to point to, tells which of them is meant.
    pub fn points(&self, v: u32, o: Obj, k: usize, ty: Option<&Ty>) -> Option<Points> {
        if v == 0 && o == Obj::Nothing {
            return Some(Points { addr: 0, state: PointState::Null, to: "NULL".into() });
        }
        let Some((lo, n)) = self.extent(o) else {
            return Some(Points { addr: v, state: PointState::Wild, to: format!("{v:#06x}") });
        };
        if let Obj::Func(i) = o {
            return Some(Points { addr: v, state: PointState::Ok, to: self.p.funcs[i as usize].name.clone() });
        }
        let to = self.target_name(o, v, k, ty);
        let state = if !self.alive(o, k) {
            PointState::Dead
        } else if v >= lo && v < lo + n.max(1) {
            PointState::Ok
        } else if v == lo + n {
            PointState::End
        } else {
            PointState::Wild
        };
        Some(Points { addr: v, state, to })
    }

    /// `x`, `a[2]`, `p in main`, named as seen from step `k`.
    pub fn target_name(&self, o: Obj, v: u32, k: usize, ty: Option<&Ty>) -> String {
        let Some((lo, n)) = self.extent(o) else { return format!("{v:#06x}") };
        let inside = v >= lo && v < lo + n;
        let v = if inside { v } else { v.max(lo) };
        let past = |s: String| {
            if inside {
                s
            } else if v == lo + n {
                format!("just past the end of {s}")
            } else {
                format!("outside {s}")
            }
        };
        match o {
            Obj::Local { frame, var } => {
                let f = &self.p.funcs[self.frames[frame as usize].func];
                let l = &f.locals[var as usize];
                let name = if inside { self.path_to(&l.ty, l.name.clone(), v - lo, ty) } else { l.name.clone() };
                let here = self.steps[k.min(self.steps.len() - 1)].frame == frame;
                past(if here { name } else { format!("{name} in {}", f.name) })
            }
            Obj::Global(i) => {
                let g = &self.p.globals[i as usize];
                past(if inside { self.path_to(&g.ty, g.name.clone(), v - lo, ty) } else { g.name.clone() })
            }
            Obj::Part(i) => {
                let p = &self.parts[i as usize];
                let nar = &self.p.narrow[p.name as usize];
                past(if inside { format!("{}[{}]", nar.name, (v - lo) / nar.element) } else { nar.name.clone() })
            }
            Obj::Block(i) => {
                let name = self.name_of(o);
                let ty = self.block_type(i, k);
                let el = ty.as_ref().map_or(n, |t| t.size(&self.p.structs)).max(1);
                let (item, off) = ((v - lo) / el, (v - lo) % el);
                let field = match &ty {
                    Some(t @ Ty::Struct(_)) if off > 0 => {
                        self.path(t, String::new(), off).trim_start_matches('.').to_string()
                    }
                    None if off > 0 => format!("byte {off}"),
                    _ => String::new(),
                };
                past(match (inside, n > el, field.is_empty()) {
                    (false, ..) | (_, false, true) => name,
                    (_, true, true) => format!("item {item} of {name}"),
                    (_, false, false) => format!("{field} in {name}"),
                    (_, true, false) => format!("{field} of item {item} in {name}"),
                })
            }
            // Partway into a string, a pointer stands for the rest of it.
            Obj::Str(_) if inside => format!(
                "the text {:?}",
                String::from_utf8_lossy(&(v..lo + n - 1).map(|a| self.peek(a, 1) as u8).collect::<Vec<_>>())
            ),
            _ => past(self.name_of(o)),
        }
    }

    /// Like `path`, but it stops at what a pointer of this type points to. One that says little about
    /// its target, such as `void *` or a register, means a whole struct.
    pub(crate) fn path_to(&self, ty: &Ty, name: String, off: u32, want: Option<&Ty>) -> String {
        let here = match want {
            None | Some(Ty::Void | Ty::Char | Ty::SChar | Ty::UChar) => matches!(ty, Ty::Struct(_)),
            Some(w) => w == ty,
        };
        if off == 0 && here {
            return name;
        }
        match ty {
            Ty::Array(t, _) => {
                let s = t.size(&self.p.structs).max(1);
                self.path_to(t, format!("{name}[{}]", off / s), off % s, want)
            }
            Ty::Struct(i) => match self.p.structs[*i].fields.iter().rev().find(|f| f.off <= off) {
                Some(f) => self.path_to(&f.ty, f.of(&name), off - f.off, want),
                None => name,
            },
            _ => name,
        }
    }

    /// What a pointer leads to, in few letters: `x`, `block 2`, `block 1[3]`.
    pub(crate) fn short_name(&self, o: Obj, v: u32, k: usize, ty: Option<&Ty>) -> String {
        match (o, self.extent(o)) {
            (Obj::Block(i), Some((lo, n))) => {
                let name = self.block_name(i as usize);
                let ty = self.block_type(i, k);
                let el = ty.as_ref().map_or(n, |t| t.size(&self.p.structs)).max(1);
                if v < lo || v >= lo + n {
                    return if v == lo + n { format!("past {name}") } else { format!("outside {name}") };
                }
                let item = if n > el { format!("[{}]", (v - lo) / el) } else { String::new() };
                let field = match &ty {
                    Some(t @ Ty::Struct(_)) if !(v - lo).is_multiple_of(el) => {
                        self.path(t, String::new(), (v - lo) % el)
                    }
                    _ => String::new(),
                };
                format!("{name}{item}{field}")
            }
            _ => self.target_name(o, v, k, ty),
        }
    }

    fn block_name(&self, i: usize) -> String {
        let made = || self.blocks[..=i].iter().filter(|b| b.given.is_none()).count();
        self.blocks[i].given.as_ref().map_or_else(|| format!("block {}", made()), |g| g.short.clone())
    }

    /// What a heap block holds.
    fn block_type(&self, i: u32, k: usize) -> Option<Ty> {
        self.kinds.get(i as usize).cloned().flatten().or_else(|| self.kind_now(i, k))
    }

    /// The type of a pointer that leads to a block right now.
    pub(crate) fn kind_now(&self, i: u32, k: usize) -> Option<Ty> {
        let want = Obj::Block(i);
        let hit = |ty: &Ty, at: u32| -> Option<Ty> {
            let mut found = None;
            self.each_scalar(ty, at, &mut |t, a| {
                if let (Ty::Ptr(to), None) = (t, &found) {
                    if self.is_set(a, 4) && self.peek_obj(a) == want && **to != Ty::Void {
                        found = Some((**to).clone());
                    }
                }
            });
            found
        };
        for id in self.chain(k).into_iter().rev() {
            let f = &self.frames[id as usize];
            for l in &self.p.funcs[f.func].locals {
                if let Some(t) = hit(&l.ty, f.top.wrapping_add(l.off as u32)) {
                    return Some(t);
                }
            }
        }
        if let Some(t) = self.p.globals.iter().find_map(|g| hit(&g.ty, g.addr)) {
            return Some(t);
        }
        // Linked structures and lists of pointers: a block pointed to from inside another block.
        for (j, b) in
            self.blocks.iter().enumerate().filter(|(j, b)| *j as u32 != i && b.freed.is_none_or(|f| f as usize >= k))
        {
            if let Some(Some(t)) = self.kinds.get(j) {
                let s = t.size(&self.p.structs).max(1);
                if let Some(t) = (0..(b.size / s).min(64)).find_map(|n| hit(t, b.start + n * s)) {
                    return Some(t);
                }
                continue;
            }
            for s in (0..self.p.structs.len()).filter(|s| self.p.structs[*s].size == b.size) {
                if let Some(t) = hit(&Ty::Struct(s), self.blocks[j].start) {
                    return Some(t);
                }
            }
        }
        None
    }

    /// The same for what gets a line of its own over time. The text in a struct stays in one piece.
    pub(crate) fn each_piece(&self, ty: &Ty, at: u32, f: &mut dyn FnMut(&Ty, u32)) {
        match ty {
            Ty::Array(t, n) => {
                let s = t.size(&self.p.structs);
                (0..(*n).min(64)).for_each(|i| self.each_piece(t, at + i * s, f));
            }
            Ty::Struct(i) => {
                for m in &self.p.structs[*i].fields {
                    if is_text(&m.ty) {
                        f(&m.ty, at + m.off);
                    } else {
                        self.each_piece(&m.ty, at + m.off, f);
                    }
                }
            }
            _ => f(ty, at),
        }
    }

    pub(crate) fn each_scalar(&self, ty: &Ty, at: u32, f: &mut dyn FnMut(&Ty, u32)) {
        match ty {
            Ty::Array(t, n) => {
                let s = t.size(&self.p.structs);
                (0..(*n).min(64)).for_each(|i| self.each_scalar(t, at + i * s, f));
            }
            Ty::Struct(i) => self.p.structs[*i].fields.iter().for_each(|m| self.each_scalar(&m.ty, at + m.off, f)),
            _ => f(ty, at),
        }
    }

    /// Assembly has no variables on the stack, so it shows the words above sp.
    fn stack_words(&self, changed: &dyn Fn(u32, u32) -> bool, k: usize) -> Vec<Cell> {
        let mut a = (self.reg(SP) & !3).max(STACK);
        let mut out = vec![];
        while a < STACK_TOP && out.len() < MOST_CELLS {
            let from = self.stored_from(a, k);
            // A double takes two words, and one of them may have held the same bits before.
            let both = [from, self.stored_from(a + 4, k)].into_iter().flatten().max();
            let v = self.peek(a, 4);
            let (from, size, value) = match (both, from) {
                (Some((_, 8, _)), _) if a.is_multiple_of(8) => (both, 8, self.show(&Ty::Double, a)),
                (_, Some((_, 4, F..))) => (from, 4, self.show(&Ty::Float, a)),
                _ => (from, 4, (v as i32).to_string()),
            };
            out.push(Cell {
                path: from.map_or(String::new(), |s| any_reg(s.2).into()),
                addr: a,
                size,
                value,
                set: self.is_set(a, size),
                changed: changed(a, size),
                points: self.points(v, self.peek_obj(a), k, None).filter(|p| p.state == PointState::Ok),
            });
            a += size;
        }
        out
    }

    /// When a stack word was stored, how many bytes were stored with it, and from which register.
    fn stored_from(&self, addr: u32, k: usize) -> Option<(usize, u32, u8)> {
        let at = (0..k).rev().find(|i| self.changes(*i).1.contains(&addr))?;
        let ins = self.p.ins.get(((self.steps[at].pc - TEXT) / 4) as usize).filter(|i| i.stores())?;
        Some((at, if ins.op == Op::Fsd { 8 } else { 4 }, ins.reads()[1]))
    }

    // ---- over time
}

/// An array of characters, which is a text most of the time.
pub(crate) fn is_text(ty: &Ty) -> bool {
    matches!(ty, Ty::Array(t, n) if **t == Ty::Char && *n > 1)
}

pub fn show_value(ty: &Ty, v: u32) -> String {
    match ty {
        Ty::Bool => if v & 1 == 1 { "true" } else { "false" }.into(),
        Ty::Char => match v as u8 {
            0 => "'\\0'".into(),
            b'\n' => "'\\n'".into(),
            b'\t' => "'\\t'".into(),
            c @ 32..=126 => format!("'{}'", c as char),
            c => (c as i8).to_string(),
        },
        Ty::SChar => (v as i8).to_string(),
        Ty::UChar => (v as u8).to_string(),
        Ty::Short => (v as i16).to_string(),
        Ty::UShort => (v as u16).to_string(),
        Ty::UInt => v.to_string(),
        Ty::Float => show_real(f32::from_bits(v) as f64, true),
        Ty::Ptr(_) => format!("{v:#06x}"),
        _ => (v as i32).to_string(),
    }
}

/// "3 lines", "1 line".
pub fn lines(n: u32) -> String {
    count(n, "line")
}
