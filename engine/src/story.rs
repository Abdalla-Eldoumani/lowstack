//! Says in a sentence what a step did.

use crate::float::show_real;
use crate::isa::{any_reg, Fmt, A0, F, FA0, RA, SP};
use crate::machine::{End, Obj, Run};
use crate::program::*;
use crate::questions::place;
use crate::types::Ty;
use crate::view::{show_value, PointState};
use crate::Lang;

impl Run {
    /// What step `k` did. The machine has to be at the state after it.
    pub(crate) fn story(&self, k: usize) -> String {
        let s = self.steps[k];
        let after = self.steps[k + 1];
        let Some(point) = self.p.points.get(s.point as usize) else { return String::new() };
        let mut say: Vec<String> = vec![];
        if self.p.lang == Lang::Asm {
            return self.asm_story(k);
        }
        let entered = self
            .frames
            .iter()
            .rposition(|f| f.entered as usize == k && f.parent.is_some() && after.frame as usize != usize::MAX)
            .filter(|i| after.frame == *i as u32);
        // What changed, named from where the step ran.
        for (name, _, now) in self.changed_variables(k) {
            if entered.is_none() {
                say.push(format!("{} {now}.", place(&name)));
            }
        }
        for b in self.blocks.iter().filter(|b| b.freed == Some(k as u32)) {
            say.push(format!(
                "The block from line {} is given back. Pointers to it still hold its address, and must not be used.",
                b.line
            ));
        }
        if after.out > s.out {
            say.push(printed(&self.out[s.out as usize..after.out as usize]));
        }
        if let (PointKind::Cond(kind), Some(yes)) = (self.p.points[point.parent].kind, s.taken) {
            let what = self.p.text(self.p.points[point.parent].span).to_string();
            let next = match (kind, yes) {
                (CondKind::If, true) => "so the part under it runs",
                (CondKind::If, false) => "so the part under it is skipped",
                (_, true) => "so the loop runs its body",
                (_, false) => "so the loop is over",
            };
            say.push(format!("`{what}` is {yes}, {next}."));
        }
        if let Some(i) = entered {
            say.push(self.call_story(i as u32, k));
        }
        let left: Vec<usize> =
            self.frames.iter().enumerate().filter(|(_, f)| f.left == Some(k as u32)).map(|(i, _)| i).collect();
        for i in left {
            let f = &self.p.funcs[self.frames[i].func];
            if f.ret == Ty::Void {
                say.push(format!("`{}` is finished, and its variables are gone.", f.name));
            } else {
                say.push(format!("`{}` gives back {}.", f.name, self.returned(i, k)));
            }
        }
        if k + 2 == self.steps.len() && matches!(self.end, End::Exit { .. }) {
            say.push("The program ends.".into());
        }
        say.join(" ")
    }

    /// Name, old text and new text ("is now 5") of every variable a step changed.
    pub(crate) fn changed_variables(&self, k: usize) -> Vec<(String, u32, String)> {
        let words = self.changes(k).1;
        let mut out: Vec<(String, u32, String)> = vec![];
        let here = self.steps[k].frame;
        let mut look = |ty: &Ty, name: &str, base: u32, suffix: &str| {
            if let Some(all) = self.whole_array(k, ty, base) {
                out.push((format!("{name}{suffix}"), base, format!("is now {all}")));
                return;
            }
            self.scalars_touched(ty, base, &words, &mut |t, a| {
                let size = t.size(&self.p.structs);
                if !self.is_set(a, size) || !self.touched(k, a, size) {
                    return;
                }
                let path = self.path(ty, name.to_string(), a - base) + suffix;
                let now = match t {
                    Ty::Ptr(t) => match self.points(self.peek(a, 4), self.peek_obj(a), k + 1, Some(t)) {
                        Some(p) if p.state == PointState::Null => "is now NULL".to_string(),
                        Some(p) if p.state == PointState::Wild => format!("now holds {:#06x}", p.addr),
                        Some(p) => format!("now points to {}", place(&p.to)),
                        None => "changed".into(),
                    },
                    _ => format!("is now {}", self.show(t, a)),
                };
                out.push((path, a, now));
            });
        };
        for id in self.chain(k) {
            let f = &self.frames[id as usize];
            let func = &self.p.funcs[f.func];
            let suffix = if id == here { String::new() } else { format!(" in {}", func.name) };
            for l in func.locals.iter().filter(|l| !l.hidden) {
                look(&l.ty, &l.name, f.top.wrapping_add(l.off as u32), &suffix);
            }
        }
        for g in &self.p.globals {
            look(&g.ty, &g.name, g.addr, "");
        }
        for (i, b) in self.blocks.iter().enumerate().filter(|(_, b)| b.freed.is_none_or(|f| f as usize > k)) {
            let hit = words.iter().find(|w| **w + 4 > b.start && **w < b.start + b.size && self.touched(k, **w, 4));
            let (Some(w), true) = (hit, out.is_empty()) else { continue };
            // A block has no name of its own, so use the words the line used for it.
            let name = self
                .stored_expression(k)
                .unwrap_or_else(|| self.target_name(Obj::Block(i as u32), (*w).max(b.start), k, None));
            let now = match self.points(self.peek(*w, 4), self.peek_obj(*w), k + 1, None) {
                Some(p) if matches!(p.state, PointState::Ok | PointState::End) => {
                    format!("now points to {}", place(&p.to))
                }
                _ => format!("is now {}", self.peek(*w, 4) as i32),
            };
            out.push((name, *w, now));
        }
        if out.len() > 6 {
            let n = out.len();
            out.truncate(1);
            out[0].2 = format!("changed, and {} other values with it", n - 1);
        }
        out
    }

    /// The text of an array that a step filled from end to end.
    fn whole_array(&self, k: usize, ty: &Ty, base: u32) -> Option<String> {
        let Ty::Array(t, n) = ty else { return None };
        let size = t.size(&self.p.structs);
        if *n < 2 || !t.is_scalar() || !(0..*n).all(|i| self.touched(k, base + i * size, size)) {
            return None;
        }
        if **t == Ty::Char {
            let bytes: Vec<u8> = (0..*n).map(|i| self.peek(base + i, 1) as u8).take_while(|c| *c != 0).collect();
            return Some(format!("{:?}", String::from_utf8_lossy(&bytes)));
        }
        let some: Vec<String> = (0..(*n).min(8)).map(|i| self.show(t, base + i * size)).collect();
        Some(format!("{{{}{}}}", some.join(", "), if *n > 8 { ", ..." } else { "" }))
    }

    /// The expression a step stored through, as the source writes it: `n->next`.
    fn stored_expression(&self, k: usize) -> Option<String> {
        let from = ((self.steps[k].pc - TEXT) / 4) as usize;
        let len = self.p.meta[from + 1..].iter().take_while(|m| m.point == 0).count() + 1;
        (from..from + len)
            .find(|i| self.p.ins[*i].stores() && self.p.meta[*i].span != 0)
            .map(|i| self.p.text(self.p.spans[self.p.meta[i].span as usize - 1]).to_string())
    }

    fn scalars_touched(&self, ty: &Ty, at: u32, words: &[u32], f: &mut dyn FnMut(&Ty, u32)) {
        let size = ty.size(&self.p.structs);
        if !words.iter().any(|w| at < w + 4 && at + size > *w) {
            return;
        }
        match ty {
            Ty::Array(t, n) => {
                let s = t.size(&self.p.structs);
                (0..*n).for_each(|i| self.scalars_touched(t, at + i * s, words, f));
            }
            Ty::Struct(i) => {
                self.p.structs[*i].fields.iter().for_each(|m| self.scalars_touched(&m.ty, at + m.off, words, f))
            }
            _ => f(ty, at),
        }
    }

    fn call_story(&self, i: u32, _k: usize) -> String {
        let f = &self.frames[i as usize];
        let func = &self.p.funcs[f.func];
        let args: Vec<String> = func
            .locals
            .iter()
            .filter(|l| l.param)
            .map(|l| {
                let a = f.top.wrapping_add(l.off as u32);
                match &l.ty {
                    Ty::Ptr(t) => match self.points(self.peek(a, 4), self.peek_obj(a), usize::MAX >> 1, Some(t)) {
                        Some(p) if p.state == PointState::Null => format!("`{}` as NULL", l.name),
                        Some(p) => {
                            // Callers like to use the same name for the thing itself.
                            let same = p.to.split(['.', '[']).next() == Some(&l.name);
                            let whose = match self.peek_obj(a) {
                                Obj::Local { frame, .. } if same => {
                                    format!(" in `{}`", self.p.funcs[self.frames[frame as usize].func].name)
                                }
                                _ => String::new(),
                            };
                            format!("`{}` pointing to {}{whose}", l.name, place(&p.to))
                        }
                        None => format!("`{}`", l.name),
                    },
                    t if t.is_scalar() => format!("`{}` = {}", l.name, self.show(t, a)),
                    _ => format!("its own copy of `{}`", l.name),
                }
            })
            .collect();
        match args.as_slice() {
            [] => format!("`{}` starts.", func.name),
            [one] => format!("`{}` starts with {one}.", func.name),
            [most @ .., last] => format!("`{}` starts with {} and {last}.", func.name, most.join(", ")),
        }
    }

    fn returned(&self, frame: usize, k: usize) -> String {
        let ty = &self.p.funcs[self.frames[frame].func].ret;
        let v = self.reg(A0);
        match ty {
            t if t.is_real() => show_real(self.real(FA0).0, *t == Ty::Float),
            Ty::Ptr(t) => match self.points(v, self.reg_obj(A0), k + 1, Some(t)) {
                Some(p) if p.state == PointState::Null => "NULL".into(),
                Some(p) if p.state == PointState::Wild => format!("{v:#06x}"),
                Some(p) => format!("the address of {}", place(&p.to)),
                None => format!("{v:#06x}"),
            },
            Ty::Struct(_) => "a struct".into(),
            t => show_value(t, v),
        }
    }

    // ---- assembly

    fn asm_story(&self, k: usize) -> String {
        let s = self.steps[k];
        let Some(ins) = self.p.ins.get(((s.pc.wrapping_sub(TEXT)) / 4) as usize).copied() else { return String::new() };
        let next = self.steps[k + 1];
        let line = |pc| self.line_of_pc(pc).unwrap_or(0);
        let name = any_reg;
        let mut say = vec![];
        match ins.fmt() {
            Fmt::Store | Fmt::FStore => {
                let at = self.reg(ins.rs1).wrapping_add(ins.imm as u32);
                let to =
                    self.whose(at).map_or(format!("memory at {at:#06x}"), |w| format!("{}, at {at:#06x}", place(&w)));
                say.push(format!("`{}` goes into {to}.", name(ins.reads()[1])));
            }
            Fmt::Branch => {
                let is = |r: u8| format!("`{}` is {}", name(r), self.reg(r) as i32);
                let facts = match (ins.rs1, ins.rs2) {
                    (a, 0) | (0, a) => is(a),
                    (a, b) => format!("{} and {}", is(a), is(b)),
                };
                say.push(match s.taken {
                    Some(true) => format!("{facts}, so it jumps to line {}.", line(next.pc)),
                    _ => format!("{facts}, so it does not jump."),
                });
            }
            Fmt::J | Fmt::Jalr if ins.rd == RA => {
                let f = self
                    .p
                    .func_at(next.pc)
                    .map_or(format!("{:#06x}", next.pc), |f| format!("`{}`", self.p.funcs[f].name));
                if self.frames.iter().any(|f| f.entered as usize == k) {
                    say.push(format!("{f} starts. `ra` keeps the address to come back to, {:#06x}.", self.reg(RA)));
                }
            }
            Fmt::Jalr if ins.rs1 == RA => say.push(format!(
                "It goes back to the address in `ra`{}.",
                if next.point == u32::MAX { String::new() } else { format!(", which is line {}", line(next.pc)) }
            )),
            Fmt::J | Fmt::Jalr => say.push(format!("It jumps to line {}.", line(next.pc))),
            Fmt::Sys => {}
            _ if ins.writes() >= F => {
                let r = ins.writes();
                let (v, single) = self.real(r - F);
                let still = if self.changes(k).0.contains(&r) { "is now" } else { "is still" };
                say.push(format!("`{}` {still} {}.", name(r), show_real(v, single)));
            }
            _ => {
                let (r, v) = (ins.rd, self.reg(ins.rd));
                let to = self
                    .points(v, self.reg_obj(r), k + 1, None)
                    .filter(|p| p.state == PointState::Ok || p.state == PointState::End)
                    .map(|p| p.to);
                let still = if self.changes(k).0.contains(&r) { "is now" } else { "is still" };
                say.push(match to {
                    _ if r == 0 => String::new(),
                    Some(t) => format!("`{}` {still} {v:#06x}, the address of {}.", name(r), place(&t)),
                    None if r == SP => format!("`sp` {still} {v:#06x}."),
                    None => format!("`{}` {still} {}.", name(r), v as i32),
                });
            }
        }
        if next.out > s.out {
            say.push(printed(&self.out[s.out as usize..next.out as usize]));
        }
        say.join(" ")
    }
}

fn printed(bytes: &[u8]) -> String {
    let s = String::from_utf8_lossy(bytes);
    let t = s.trim_end_matches('\n');
    if t.is_empty() {
        "It prints a new line.".into()
    } else {
        format!("It prints {t:?}.")
    }
}
