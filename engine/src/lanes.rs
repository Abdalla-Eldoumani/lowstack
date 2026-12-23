//! The timeline: every variable from the moment it exists to the moment it is gone, each value it
//! had, and which variables that value was made from.

use crate::float::show_real;
use crate::isa::{any_reg, F, SP};
use crate::machine::{Obj, Run};
use crate::types::Ty;
use crate::view::{is_text, PointState};
use crate::Lang;
use serde::Serialize;

/// One variable over time.
#[derive(Clone, Debug, Serialize)]
pub struct Lane {
    pub id: String,
    pub name: String,
    pub func: String,
    pub from: usize,
    pub to: usize,
    pub changes: Vec<Change>,
}

/// Written as an array, because a long run has thousands of them: step, text, whether it holds a
/// value at all, the lanes it was made from, and the lane it points to.
#[derive(Clone, Debug, Serialize)]
pub struct Change(pub usize, pub String, pub bool, pub Vec<String>, pub Option<String>);

struct Track {
    lane: Lane,
    ty: Ty,
    /// Where it is kept, or the number of a register.
    at: u32,
    size: u32,
    open: bool,
}

/// Elements of one array that get a lane, and lanes in all.
const MOST_ELEMENTS: usize = 16;
const MOST_LANES: usize = 400;
/// Below this a place is a register and not an address.
const PLACES: u32 = 64;

impl Run {
    /// The lanes for the steps from `from` to `to`, both included.
    pub fn lanes(&mut self, from: usize, to: usize) -> Vec<Lane> {
        let back = self.at;
        let to = to.min(self.steps.len() - 1);
        let mut tracks: Vec<Track> = vec![];
        let mut seen: Vec<u32> = vec![];
        for k in from..=to {
            self.seek(k);
            let chain = self.chain(k);
            for t in tracks.iter_mut().filter(|t| t.open) {
                let frame: Option<u32> = t.lane.id.split('.').next().and_then(|f| f.parse().ok());
                if frame.is_some_and(|f| !chain.contains(&f)) {
                    t.open = false;
                    t.lane.to = k;
                }
            }
            if k == from {
                for (i, g) in self.p.globals.iter().enumerate().filter(|(_, g)| !g.is_device()) {
                    self.open(&mut tracks, format!("g{i}"), &g.name, "", &g.ty, g.addr, k);
                }
                if self.p.lang == Lang::Asm {
                    self.open_registers(&mut tracks, k, to);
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
                    let at = f.top.wrapping_add(l.off as u32);
                    self.open(&mut tracks, format!("{id}.{v}"), &l.name, &func.name, &l.ty, at, k);
                }
            }
            for i in 0..tracks.len() {
                if tracks[i].open {
                    let change = self.change(&tracks, i, k);
                    tracks[i].lane.changes.extend(change);
                }
            }
        }
        self.seek(back);
        tracks
            .into_iter()
            .map(|t| Lane { to: t.lane.to.min(to), ..t.lane })
            .filter(|l| l.changes.iter().any(|c| c.2))
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn open(&self, tracks: &mut Vec<Track>, id: String, name: &str, func: &str, ty: &Ty, at: u32, k: usize) {
        let mut n = 0;
        self.each_piece(ty, at, &mut |t, a| {
            n += 1;
            if n <= MOST_ELEMENTS && tracks.len() < MOST_LANES {
                let off = a - at;
                let lane = Lane {
                    id: format!("{id}+{off}"),
                    name: if is_text(t) {
                        self.path_to(ty, name.to_string(), off, Some(t))
                    } else {
                        self.path(ty, name.to_string(), off)
                    },
                    func: func.to_string(),
                    from: k,
                    to: usize::MAX,
                    changes: vec![],
                };
                tracks.push(Track { lane, ty: t.clone(), at: a, size: t.size(&self.p.structs).max(1), open: true });
            }
        });
    }

    /// A lane for each register the program writes, in the order it first does so.
    fn open_registers(&self, tracks: &mut Vec<Track>, from: usize, to: usize) {
        let mut used: Vec<u32> = vec![];
        for s in self.flow.stores.iter().filter(|s| (from..to).contains(&(s.0 as usize)) && (1..PLACES).contains(&s.1))
        {
            if !used.contains(&s.1) {
                used.push(s.1);
            }
        }
        for r in used {
            let name = any_reg(r as u8).to_string();
            let lane = Lane { id: format!("r{r}"), name, func: String::new(), from, to: usize::MAX, changes: vec![] };
            tracks.push(Track { lane, ty: Ty::Int, at: r, size: 1, open: true });
        }
    }

    /// What is new in a lane at step `k`, if anything is.
    fn change(&self, tracks: &[Track], i: usize, k: usize) -> Option<Change> {
        let t = &tracks[i];
        let fed = |step: u32| self.flow.fed(step, t.at, t.at + t.size);
        let (text, set, held) = if (F as u32..PLACES).contains(&t.at) {
            let r = t.at as u8;
            let (v, single) = self.real(r - F);
            (show_real(v, single), self.holds(r, k), (0, Obj::Nothing))
        } else if t.at < PLACES {
            let r = t.at as u8;
            let v = self.reg(r);
            let obj = self.reg_obj(r);
            let plain = match self.way_back(r) {
                Some(line) => format!("→ {line}"),
                None if obj != Obj::Nothing || r == SP => format!("{v:#06x}"),
                None => (v as i32).to_string(),
            };
            let written = self.holds(r, k);
            (plain, written, (v, obj))
        } else if is_text(&t.ty) {
            let text = self.shown_text(t.at, t.size).unwrap_or_else(|| self.letters(t.at, t.size));
            (text, self.is_set(t.at, 1), (0, Obj::Nothing))
        } else {
            let set = self.is_set(t.at, t.size);
            (self.show(&t.ty, t.at), set, (self.peek(t.at, 4), self.peek_obj(t.at)))
        };
        let leads_to = if let Ty::Ptr(to) = &t.ty { Some(&**to) } else { None };
        let pointer = set && (t.at < F as u32 || leads_to.is_some());
        let target = pointer
            .then(|| self.points(held.0, held.1, k, leads_to))
            .flatten()
            .filter(|p| t.at >= PLACES || p.state != PointState::Wild);
        let (text, to) = match target {
            Some(p) if p.to != "NULL" => {
                let to = tracks.iter().find(|o| o.open && o.at >= PLACES && o.at == held.0).map(|o| o.lane.id.clone());
                (format!("→ {}", self.short_name(held.1, held.0, k, leads_to)), to)
            }
            Some(p) if t.at >= PLACES => (p.to, None),
            _ => (text, None),
        };
        let last = t.lane.changes.last();
        let stored = k > 0 && last.is_some() && fed(k as u32 - 1) != [0; 3];
        if last.is_some_and(|c| c.1 == text && c.2 == set) && !stored {
            return None;
        }
        let from = if k > 0 && set { self.sources(tracks, i, k as u32 - 1, fed(k as u32 - 1)) } else { vec![] };
        if last.is_some_and(|c| c.1 == text && c.2 == set) && from.is_empty() {
            return None;
        }
        Some(Change(k, text, set, from, to))
    }

    /// The first few bytes of what is not a text, or not one yet.
    fn letters(&self, at: u32, n: u32) -> String {
        let letter = |i: u32| match self.peek(at + i, 1) as u8 {
            c @ 32..=126 if self.is_set(at + i, 1) => c as char,
            _ => '.',
        };
        format!("{}…", (0..n.min(6)).map(letter).collect::<String>())
    }

    /// The lanes behind a set of places, looking through anything the compiler put in between.
    fn sources(&self, tracks: &[Track], me: usize, step: u32, places: [u32; 3]) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        let mut left: Vec<(u32, u32, u8)> = places.into_iter().filter(|p| *p != 0).map(|p| (p, step, 0)).collect();
        while let Some((at, step, deep)) = left.pop() {
            // A function that has just returned still counts: its result was read before it left.
            let lane = tracks.iter().enumerate().rev().find(|(_, t)| {
                (t.at..t.at + t.size).contains(&at)
                    && t.lane.from <= step as usize + 1
                    && (t.open || t.lane.to + 1 >= step as usize)
            });
            match lane {
                Some((i, t)) if i != me => {
                    if !out.contains(&t.lane.id) {
                        out.push(t.lane.id.clone());
                    }
                }
                Some(_) => {}
                None if deep < 4 && at >= PLACES => {
                    if let Some((s, from)) = self.flow.before(step, at) {
                        left.extend(from.into_iter().filter(|p| *p != 0 && *p != at).map(|p| (p, s, deep + 1)));
                    }
                }
                None => {}
            }
        }
        out.sort();
        out
    }
}
