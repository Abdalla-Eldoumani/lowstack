//! Where values come from. Every register remembers the places its value was read from, so that a
//! store can say which variables fed it. The timeline draws these as wires.
//!
//! A place is an address. In assembly the registers are places too, numbered 1 to 31, which no
//! variable can have as an address.

use crate::isa::{Fmt, Ins, Op};
use crate::Lang;

/// Up to three places. More than that is a tangle on the screen, and says nothing.
pub(crate) type Places = [u32; 3];

const MOST_STORES: usize = 200_000;

#[derive(Default)]
pub(crate) struct Flow {
    regs: [Places; 32],
    /// Step, where to, and where from.
    pub stores: Vec<(u32, u32, Places)>,
    /// The step that first wrote each register, plus one. 0 means none did.
    first: [u32; 32],
    off: bool,
}

fn join(a: Places, b: Places) -> Places {
    let mut out = a;
    for p in b.into_iter().filter(|p| *p != 0) {
        if !out.contains(&p) {
            if let Some(free) = out.iter_mut().find(|o| **o == 0) {
                *free = p;
            }
        }
    }
    out
}

impl Flow {
    pub fn new(on: bool) -> Flow {
        Flow { off: !on, ..Flow::default() }
    }

    fn put(&mut self, step: u32, to: u32, from: Places) {
        if let Some(first) = self.first.get_mut(to as usize).filter(|f| **f == 0) {
            *first = step + 1;
        }
        if self.stores.len() < MOST_STORES {
            self.stores.push((step, to, from));
        }
    }

    /// Whether the program has written register `r` before step `k`.
    pub fn wrote(&self, r: u8, k: usize) -> bool {
        (1..=k).contains(&(self.first[r as usize] as usize))
    }

    /// Follows one instruction. `at` is the address a load or store uses.
    pub fn follow(&mut self, step: u32, ins: Ins, at: u32, lang: Lang) {
        if self.off {
            return;
        }
        let (rd, a, b) = (ins.rd as usize, ins.rs1 as usize, ins.rs2 as usize);
        if lang == Lang::Asm {
            let regs = |x: usize, y: usize| join([x as u32, 0, 0], [y as u32, 0, 0]);
            match ins.fmt() {
                Fmt::Store => self.put(step, at, regs(b, 0)),
                Fmt::Load => self.put(step, rd as u32, [at, 0, 0]),
                Fmt::R => self.put(step, rd as u32, regs(a, b)),
                Fmt::I | Fmt::Shift => self.put(step, rd as u32, regs(a, 0)),
                Fmt::Branch | Fmt::Sys => {}
                _ => self.put(step, rd as u32, [0; 3]),
            }
            return;
        }
        match ins.fmt() {
            Fmt::Store => self.put(step, at, self.regs[b]),
            Fmt::Load => self.regs[rd] = [at, 0, 0],
            Fmt::R => self.regs[rd] = join(self.regs[a], self.regs[b]),
            // An address on the stack is worked out from sp or s0, which come from nowhere.
            Fmt::I | Fmt::Shift => self.regs[rd] = self.regs[a],
            Fmt::Branch | Fmt::Sys => {}
            _ => self.regs[rd] = [0; 3],
        }
        self.regs[0] = [0; 3];
    }

    /// A library call leaves its answer in a0, made from nothing we follow.
    pub fn forget(&mut self, r: u8) {
        self.regs[r as usize] = [0; 3];
    }

    /// The places that fed whatever was stored in `lo..hi` during a step.
    pub fn fed(&self, step: u32, lo: u32, hi: u32) -> Places {
        let from = self.stores.partition_point(|s| s.0 < step);
        self.stores[from..]
            .iter()
            .take_while(|s| s.0 == step)
            .filter(|s| (lo..hi).contains(&s.1))
            .fold([0; 3], |all, s| join(all, s.2))
    }

    /// The last store to a place before a step has ended.
    pub fn before(&self, step: u32, at: u32) -> Option<(u32, Places)> {
        let end = self.stores.partition_point(|s| s.0 <= step);
        self.stores[..end].iter().rev().take(4000).find(|s| s.1 == at).map(|s| (s.0, s.2))
    }
}

/// Whether an instruction reads or writes memory, and the size of what it moves.
pub(crate) fn touches(ins: Ins) -> bool {
    matches!(ins.op, Op::Lb | Op::Lh | Op::Lw | Op::Lbu | Op::Lhu | Op::Sb | Op::Sh | Op::Sw)
}
