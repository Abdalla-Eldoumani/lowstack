//! What a screen needs to draw one moment of a run, in the program's own names.

use crate::findings::{count, Finding};
use crate::isa::{Fmt, REGS, SP};
use crate::machine::{End, Obj, Run};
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
    pub micros: u64,
    pub board: bool,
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
    pub changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<Points>,
}

/// One variable over time.
#[derive(Clone, Debug, Serialize)]
pub struct Lane {
    pub id: String,
    pub name: String,
    pub func: String,
    pub from: usize,
    pub to: usize,
    /// Step, value, and whether it had been given one.
    pub changes: Vec<(usize, String, bool)>,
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
            micros: self.micros,
            board: self.board,
        }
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
                let name = b.given.clone().unwrap_or_else(|| format!("line {}", b.line));
                self.var(format!("h{i}"), name, &ty.array(n), b.start, false, &changed, k)
            })
            .collect();
        let regs = (0..32u8)
            .map(|r| RegView {
                name: REGS[r as usize],
                value: self.reg(r),
                changed: regs.contains(&r),
                points: self
                    .points(self.reg(r), self.reg_obj(r), k)
                    .filter(|p| p.state != PointState::Null && p.state != PointState::Wild),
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
        Var { id, name, ty: ty.show(&self.p.structs), addr, size, cells, more, text, param }
    }

    fn shown_text(&self, addr: u32, n: u32) -> Option<String> {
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
                    self.cells(&f.ty, format!("{path}.{}", f.name), addr + f.off, out, more, changed, k);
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
                    points: if ty.is_ptr() && set {
                        self.points(self.peek(addr, 4), self.peek_obj(addr), k)
                    } else {
                        None
                    },
                });
            }
        }
    }

    /// The value at an address as its type reads it.
    pub fn show(&self, ty: &Ty, addr: u32) -> String {
        let v = self.peek(addr, ty.size(&self.p.structs).min(4));
        show_value(ty, v)
    }

    /// What a pointer with this value leads to.
    pub fn points(&self, v: u32, o: Obj, k: usize) -> Option<Points> {
        if v == 0 && o == Obj::Nothing {
            return Some(Points { addr: 0, state: PointState::Null, to: "NULL".into() });
        }
        let Some((lo, n)) = self.extent(o) else {
            return Some(Points { addr: v, state: PointState::Wild, to: format!("{v:#06x}") });
        };
        if let Obj::Func(i) = o {
            return Some(Points { addr: v, state: PointState::Ok, to: self.p.funcs[i as usize].name.clone() });
        }
        let to = self.target_name(o, v, k);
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
    pub fn target_name(&self, o: Obj, v: u32, k: usize) -> String {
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
                let name = if inside { self.path_of(&l.ty, &l.name, v - lo) } else { l.name.clone() };
                let here = self.steps[k.min(self.steps.len() - 1)].frame == frame;
                past(if here { name } else { format!("{name} in {}", f.name) })
            }
            Obj::Global(i) => {
                let g = &self.p.globals[i as usize];
                past(if inside { self.path_of(&g.ty, &g.name, v - lo) } else { g.name.clone() })
            }
            Obj::Part(i) => {
                let p = &self.parts[i as usize];
                let nar = &self.p.narrow[p.name as usize];
                past(if inside { format!("{}[{}]", nar.name, (v - lo) / nar.element) } else { nar.name.clone() })
            }
            Obj::Block(i) => {
                let name = self.name_of(o);
                let ty = self.block_type(i, k).unwrap_or(Ty::Int);
                let el = ty.size(&self.p.structs).max(1);
                let (item, off) = ((v - lo) / el, (v - lo) % el);
                let field = match &ty {
                    Ty::Struct(_) if off > 0 => self.path(&ty, String::new(), off).trim_start_matches('.').to_string(),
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

    /// Like `path`, but an array is named by itself when the pointer is to its start.
    fn path_of(&self, ty: &Ty, name: &str, off: u32) -> String {
        self.path(ty, name.to_string(), off)
    }

    /// What a heap block holds, told by the type of a pointer to it.
    fn block_type(&self, i: u32, k: usize) -> Option<Ty> {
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
        // Linked structures: a block pointed to from inside another block.
        for (j, b) in
            self.blocks.iter().enumerate().filter(|(j, b)| *j as u32 != i && b.freed.is_none_or(|f| f as usize >= k))
        {
            for s in (0..self.p.structs.len()).filter(|s| self.p.structs[*s].size == b.size) {
                if let Some(t) = hit(&Ty::Struct(s), self.blocks[j].start) {
                    return Some(t);
                }
            }
        }
        None
    }

    fn each_scalar(&self, ty: &Ty, at: u32, f: &mut dyn FnMut(&Ty, u32)) {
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
        let sp = self.reg(SP) & !3;
        (sp.max(STACK)..STACK_TOP)
            .step_by(4)
            .take(MOST_CELLS)
            .map(|a| {
                let v = self.peek(a, 4);
                Cell {
                    path: self.stored_from(a, k).unwrap_or_default(),
                    addr: a,
                    size: 4,
                    value: (v as i32).to_string(),
                    set: self.is_set(a, 4),
                    changed: changed(a, 4),
                    points: self.points(v, self.peek_obj(a), k).filter(|p| p.state == PointState::Ok),
                }
            })
            .collect()
    }

    /// The register a stack word was stored from.
    fn stored_from(&self, addr: u32, k: usize) -> Option<String> {
        let at = (0..k).rev().find(|i| self.changes(*i).1.contains(&addr))?;
        let pc = self.steps[at].pc;
        let ins = self.p.ins.get(((pc - TEXT) / 4) as usize)?;
        (ins.fmt() == Fmt::Store).then(|| REGS[ins.rs2 as usize].to_string())
    }

    // ---- over time

    /// Every scalar variable between two steps, with each value it took.
    pub fn lanes(&mut self, from: usize, to: usize) -> Vec<Lane> {
        let back = self.at;
        let last = self.steps.len() - 1;
        let to = to.min(last);
        let mut lanes: Vec<(Lane, Ty, u32)> = vec![];
        let mut seen: Vec<u32> = vec![];
        for k in from..=to {
            self.seek(k);
            let chain = self.chain(k);
            for l in lanes.iter_mut().filter(|l| l.0.to == usize::MAX) {
                let frame: Option<u32> = l.0.id.split('.').next().and_then(|f| f.parse().ok());
                if frame.is_some_and(|f| !chain.contains(&f)) {
                    l.0.to = k;
                }
            }
            if k == from {
                for (i, g) in self.p.globals.iter().enumerate() {
                    self.open_lanes(&mut lanes, format!("g{i}"), g.name.clone(), String::new(), &g.ty, g.addr, k);
                }
            }
            for id in &chain {
                if seen.contains(id) {
                    continue;
                }
                seen.push(*id);
                let f = &self.frames[*id as usize];
                let func = &self.p.funcs[f.func];
                for (v, l) in func.locals.iter().enumerate().filter(|(_, l)| !l.hidden) {
                    self.open_lanes(
                        &mut lanes,
                        format!("{id}.{v}"),
                        l.name.clone(),
                        func.name.clone(),
                        &l.ty,
                        f.top.wrapping_add(l.off as u32),
                        k,
                    );
                }
            }
            for (l, ty, at) in lanes.iter_mut().filter(|l| l.0.to == usize::MAX) {
                let now = (self.show(ty, *at), self.is_set(*at, ty.size(&self.p.structs)));
                let name = if let (Ty::Ptr(_), true) = (&*ty, now.1) {
                    self.points(self.peek(*at, 4), self.peek_obj(*at), k).map(|p| p.to)
                } else {
                    None
                };
                let text = name.map_or(now.0, |n| if n == "NULL" { n } else { format!("→ {n}") });
                if l.changes.last().is_none_or(|c| c.1 != text || c.2 != now.1) {
                    l.changes.push((k, text, now.1));
                }
            }
        }
        self.seek(back);
        lanes
            .into_iter()
            .map(|(mut l, _, _)| {
                l.to = l.to.min(to);
                l
            })
            .filter(|l| l.changes.iter().any(|c| c.2))
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn open_lanes(
        &self,
        lanes: &mut Vec<(Lane, Ty, u32)>,
        id: String,
        name: String,
        func: String,
        ty: &Ty,
        at: u32,
        k: usize,
    ) {
        let mut n = 0;
        self.each_scalar(ty, at, &mut |t, a| {
            n += 1;
            if n <= 16 && lanes.len() < 400 {
                let off = a - at;
                let name = self.path(ty, name.clone(), off);
                lanes.push((
                    Lane {
                        id: format!("{id}+{off}"),
                        name,
                        func: func.clone(),
                        from: k,
                        to: usize::MAX,
                        changes: vec![],
                    },
                    t.clone(),
                    a,
                ));
            }
        });
    }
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
        Ty::UChar => (v as u8).to_string(),
        Ty::Short => (v as i16).to_string(),
        Ty::UShort => (v as u16).to_string(),
        Ty::UInt => v.to_string(),
        Ty::Ptr(_) => format!("{v:#06x}"),
        _ => (v as i32).to_string(),
    }
}

/// "3 lines", "1 line".
pub fn lines(n: u32) -> String {
    count(n, "line")
}
