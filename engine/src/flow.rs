//! Where values come from. Every register remembers the places its value was read from, so that a
//! store can say which variables fed it. The timeline draws these as wires.
//!
//! A place is an address. In assembly the registers are places too, numbered 1 to 63, which no
//! variable can have as an address.

use crate::isa::{Fmt, Ins};
use crate::Lang;

/// Up to three places. More than that is a tangle on the screen, and says nothing.
pub(crate) type Places = [u32; 3];

const MOST_STORES: usize = 200_000;

#[derive(Default)]
pub(crate) struct Flow {
    regs: Vec<Places>,
    /// Step, where to, and where from.
    pub stores: Vec<(u32, u32, Places)>,
    /// The step that first wrote each register, plus one. 0 means none did.
    first: Vec<u32>,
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
        Flow { off: !on, regs: vec![[0; 3]; 64], first: vec![0; 64], ..Flow::default() }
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
        let ([a, b], to) = (ins.reads(), ins.writes());
        let made = !matches!(ins.fmt(), Fmt::U | Fmt::J | Fmt::Jalr);
        if lang == Lang::Asm {
            if ins.stores() {
                self.put(step, at, [b as u32, 0, 0]);
            } else if to != 0 {
                let from = join([a as u32, 0, 0], [b as u32, 0, 0]);
                self.put(
                    step,
                    to as u32,
                    if ins.loads() {
                        [at, 0, 0]
                    } else if made {
                        from
                    } else {
                        [0; 3]
                    },
                );
            }
            return;
        }
        if ins.stores() {
            self.put(step, at, self.regs[b as usize]);
        } else if to != 0 {
            // An address on the stack is worked out from sp or s0, which come from nowhere.
            let from = join(self.regs[a as usize], self.regs[b as usize]);
            self.regs[to as usize] = if ins.loads() {
                [at, 0, 0]
            } else if made {
                from
            } else {
                [0; 3]
            };
        }
    }

    /// A library call leaves its answer in a0, made from nothing we follow.
    pub fn forget(&mut self, r: u8) {
        self.regs[r as usize] = [0; 3];
    }

    /// An answer in `r` that was made from it and from what `other` holds.
    pub fn blend(&mut self, r: u8, other: u8) {
        self.regs[r as usize] = join(self.regs[r as usize], self.regs[other as usize]);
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
