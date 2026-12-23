//! The machine: RV32IMFD with 64 KB of memory. It keeps an undo log, so a run can be read
//! backwards, and it remembers what every pointer was made from, so a stray write is caught
//! even when it lands in another variable.

use crate::ast::Span;
use crate::findings::Finding;
use crate::flow::Flow;
use crate::isa::{callee_saved, caller_saved, Fmt, Ins, Op, A0, F, FA0, RA, REGS, SP};
use crate::program::*;
use crate::types::{FnTy, Ty};
use crate::Lang;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const WORDS: usize = (MEM_SIZE / 4) as usize;
/// The whole state is one row of cells, so a single log can undo any of it.
const REG: usize = 0;
const REG_OBJ: usize = 32;
const MEM: usize = 64;
const MEM_OBJ: usize = MEM + WORDS;
/// One bit per byte of memory: has anything been stored there?
const SET: usize = MEM_OBJ + WORDS;
/// The floating-point registers, in two halves each.
const FREG: usize = SET + (MEM_SIZE / 32) as usize;
const CELLS: usize = FREG + 64;

/// What a pointer points into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Obj {
    Nothing,
    Local { frame: u32, var: u32 },
    Global(u32),
    Str(u32),
    Block(u32),
    Func(u32),
    Part(u32),
}

impl Obj {
    pub(crate) fn pack(self) -> u32 {
        match self {
            Obj::Nothing => 0,
            Obj::Local { frame, var } => 1 << 28 | frame << 7 | var,
            Obj::Global(i) => 2 << 28 | i,
            Obj::Str(i) => 3 << 28 | i,
            Obj::Block(i) => 4 << 28 | i,
            Obj::Func(i) => 5 << 28 | i,
            Obj::Part(i) => 6 << 28 | i,
        }
    }
    pub(crate) fn unpack(v: u32) -> Obj {
        let i = v & 0x0fff_ffff;
        match v >> 28 {
            1 => Obj::Local { frame: i >> 7, var: i & 127 },
            2 => Obj::Global(i),
            3 => Obj::Str(i),
            4 => Obj::Block(i),
            5 => Obj::Func(i),
            6 => Obj::Part(i),
            _ => Obj::Nothing,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Part {
    pub root: Obj,
    pub start: u32,
    pub size: u32,
    pub name: u32,
}

#[derive(Clone, Debug)]
pub struct Frame {
    pub func: usize,
    /// The caller's stack pointer. Locals sit below it.
    pub top: u32,
    pub ret: u32,
    pub parent: Option<u32>,
    pub entered: u32,
    pub left: Option<u32>,
    pub depth: u32,
}

/// Memory that was there before the program began, such as an array in a test or the command line.
#[derive(Clone, Debug)]
pub struct Given {
    /// In a sentence: `the array given as a`.
    pub name: String,
    /// Next to its box: `array`.
    pub short: String,
}

/// A heap block.
#[derive(Clone, Debug)]
pub struct Block {
    pub start: u32,
    pub size: u32,
    pub line: u32,
    pub born: u32,
    pub freed: Option<u32>,
    pub freed_line: u32,
    pub given: Option<Given>,
}

#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub point: u32,
    pub pc: u32,
    pub frame: u32,
    pub out: u32,
    pub blocks: u32,
    pub micros: u64,
    pub taken: Option<bool>,
    log: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum End {
    Exit {
        code: i32,
    },
    /// The last finding stopped it.
    Fault,
    /// Provably going around the same loop for ever.
    Loop,
    /// The same, on a board, where that is how a program waits.
    Idle,
    Steps,
    Time,
    Output,
    /// Waiting for input that was not given.
    Input,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Inputs {
    pub stdin: String,
    /// Stop and ask when input runs out, rather than report the end of it.
    pub wait: bool,
    /// What follows the name of the program on the command line.
    pub args: Vec<String>,
    pub events: Vec<Event>,
    /// What the sensor measures, when that is something the lights act on.
    pub world: Option<World>,
    /// Call this function instead of main.
    pub call: Option<Call>,
    /// Call this one when there is no main.
    pub trial: Option<Call>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Event {
    pub ms: u32,
    pub buttons: Option<u32>,
    pub sensor: Option<u32>,
}

/// Something outside the board that the program can change and measure.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum World {
    /// A room, in tenths of a degree. Light 0 is the heater, which could make it `power` warmer than
    /// outside if it stayed on for ever. After `slow` milliseconds it is two thirds of the way there.
    Room { start: i32, outside: i32, power: i32, slow: i32, noise: i32 },
    /// A cart on a rail of a metre, in millimetres. Light 0 drives it forwards and light 1 backwards,
    /// both with `force` millimetres per second more every second. Left alone it rolls out in about
    /// `slow` milliseconds.
    Cart { start: i32, force: i32, slow: i32, noise: i32 },
}

/// The world in motion: up to which millisecond it is worked out, where it is, and how fast it moves.
#[derive(Clone, Copy, Debug, Default)]
struct Motion {
    ms: u64,
    at: i64,
    speed: i64,
}
/// Whole numbers all the way, so that every computer gets the same world.
const FINE: i64 = 1 << 32;
const RAIL: i64 = 1000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Call {
    pub name: String,
    pub args: Vec<Arg>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Arg {
    Int(i32),
    Real(f64),
    Ints(Vec<i32>),
    Reals(Vec<f64>),
    Text(String),
}

impl Arg {
    /// Every number in it, or nothing for a text.
    pub fn numbers(&self) -> Option<Vec<f64>> {
        Some(match self {
            Arg::Int(v) => vec![*v as f64],
            Arg::Real(v) => vec![*v],
            Arg::Ints(v) => v.iter().map(|v| *v as f64).collect(),
            Arg::Reals(v) => v.clone(),
            Arg::Text(_) => return None,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub steps: u32,
    pub instructions: u64,
    pub millis: u32,
    pub output: u32,
    /// The wrong idea this run acts out, or nothing.
    pub believes: &'static str,
    /// Remember only the present. Such a run takes no room, so a board may be busy for as long as
    /// `millis` allows. Nobody can look back at it.
    pub forget: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { steps: 100_000, instructions: 20_000_000, millis: 60_000, output: 20_000, believes: "", forget: false }
    }
}

/// What a run cost, by the machine's own count.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Work {
    pub instructions: u64,
    pub reads: u32,
    pub writes: u32,
    /// Those of them that had to go all the way to memory, because the processor did not have the
    /// line any more.
    pub misses: u32,
}

/// Asking the clock over and over is what a board does while it waits, so it may do more of it.
const BUSY_BOARD: u64 = 40_000_000;

/// A processor keeps the lines of memory it used last. Real ones keep more of them.
const LINE: u32 = 64;
const LINES_KEPT: usize = 16;

/// Stops the run; `Run::end` says why.
pub struct Stop;
pub type Res<T> = Result<T, Stop>;

/// A program and everything that happened when it ran.
pub struct Run {
    pub p: Program,
    pub inputs: Inputs,
    pub limits: Limits,
    pub steps: Vec<Step>,
    /// How many steps there have been, also when they were not kept.
    taken: u32,
    pub frames: Vec<Frame>,
    pub blocks: Vec<Block>,
    /// What each block holds, told by the first pointer that kept its address.
    pub(crate) kinds: Vec<Option<Ty>>,
    pub parts: Vec<Part>,
    pub findings: Vec<Finding>,
    pub out: Vec<u8>,
    /// Every change of the LEDs: when, and to what.
    pub pins: Vec<(u64, u32)>,
    /// Every change on the screen: when, which dot, and its new colour.
    pub dots: Vec<(u64, u32, u8)>,
    /// What there really was to measure: from which millisecond on, and the value.
    pub levels: Vec<(u32, i32)>,
    pub work: Work,
    pub end: End,
    /// Which state the cells hold: before step `at`, or the end.
    pub at: usize,
    cells: Vec<u32>,
    log: Vec<(u32, u32)>,
    logged: Vec<u32>,
    keep_log: bool,
    pub(crate) pc: u32,
    pub(crate) time: u64,
    pub(crate) micros: u64,
    pub(crate) input_at: usize,
    pub(crate) seed: u32,
    pub(crate) board: bool,
    pub(crate) clock_read: bool,
    /// Input was asked for after its end.
    pub(crate) dry: bool,
    /// Where the program keeps `errno`, or 0, and what it would be without that.
    errno: (u32, u32),
    /// Where `strtok` goes on.
    pub(crate) rest: (u32, u32),
    live: Vec<Live>,
    /// The library function that was called, until it returns.
    pub(crate) in_library: Option<usize>,
    /// It was jumped to, so it returns for the function that did.
    handed_over: bool,
    part_ids: HashMap<(u32, u32, u32), u32>,
    /// What each line prints when the program is read with a wrong idea, worked out on demand.
    pub(crate) twisted: HashMap<&'static str, Option<Vec<(u32, String)>>>,
    /// The lines of memory that are close by, the last one used first.
    near: [u32; LINES_KEPT],
    motion: Motion,
    copied: u32,
    /// Assembly only: registers whose value cannot be relied on, and the call that spoiled them.
    stale: u32,
    pub(crate) came_from: u32,
    pub(crate) flow: Flow,
    called: bool,
    stale_from: Option<(String, u32)>,
    // Loop detection: a hash of the state, compared at every jump backwards.
    hash: u64,
    seen: (u64, u32),
    laps: u32,
    lap_limit: u32,
    /// A live run that has not stopped yet.
    on: bool,
}

struct Live {
    frame: u32,
    /// sp and s0-s11 as the caller left them.
    saved: [u32; 32],
}

fn mix(cell: usize, v: u32) -> u64 {
    let x = ((cell as u64) << 32 | v as u64).wrapping_add(0x9e37_79b9_7f4a_7c15);
    let x = (x ^ x >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ x >> 31
}

impl Run {
    /// Runs to the end, or to a limit. With `keep_log` the run can be stepped through after.
    pub fn new(p: Program, inputs: Inputs, limits: Limits, keep_log: bool) -> Run {
        let mut r = Run::blank(p, inputs, limits, keep_log);
        r.load();
        if r.start().is_ok() {
            while r.instruction().is_ok() {}
        }
        r.conclude();
        r
    }

    /// A run that goes on for as long as somebody is watching. It remembers nothing but the present.
    pub fn live(p: Program, inputs: Inputs) -> Run {
        let limits =
            Limits { steps: u32::MAX, instructions: u64::MAX, millis: u32::MAX, forget: true, ..Limits::default() };
        let mut r = Run::blank(p, inputs, limits, false);
        r.load();
        r.on = r.start().is_ok();
        r
    }

    /// Lets a live run go on until `micros` after its start, with these buttons down. It is false when
    /// the program has stopped.
    pub fn advance(&mut self, micros: u64, buttons: u32) -> bool {
        const MOST_CALLS: usize = 1_500_000;
        self.inputs.events = vec![Event { ms: 0, buttons: Some(buttons), sensor: None }];
        while self.on && self.micros < micros {
            self.on = self.instruction().is_ok() && self.frames.len() < MOST_CALLS;
        }
        self.pass_time();
        self.on
    }

    fn blank(p: Program, inputs: Inputs, limits: Limits, keep_log: bool) -> Run {
        Run {
            p,
            inputs,
            limits,
            steps: vec![],
            taken: 0,
            frames: vec![],
            blocks: vec![],
            kinds: vec![],
            parts: vec![],
            findings: vec![],
            out: vec![],
            pins: vec![],
            dots: vec![],
            levels: vec![],
            work: Work::default(),
            end: End::Fault,
            at: 0,
            cells: vec![0; CELLS],
            log: vec![],
            logged: vec![0; CELLS],
            keep_log,
            pc: 0,
            time: 0,
            micros: 0,
            input_at: 0,
            seed: 1,
            board: false,
            clock_read: false,
            dry: false,
            errno: (0, 0),
            rest: (0, 0),
            live: vec![],
            in_library: None,
            handed_over: false,
            part_ids: HashMap::new(),
            twisted: HashMap::new(),
            near: [u32::MAX; LINES_KEPT],
            motion: Motion::default(),
            copied: 0,
            stale: 0,
            came_from: 0,
            flow: Flow::new(keep_log),
            called: false,
            stale_from: None,
            hash: 0,
            seen: (0, 0),
            laps: 0,
            lap_limit: 1,
            on: false,
        }
    }

    fn load(&mut self) {
        // Memory nobody has written holds leftovers on a real machine, so it does here too.
        for (i, c) in self.cells[MEM..MEM_OBJ].iter_mut().enumerate() {
            let at = i as u32 * 4;
            if (HEAP..STACK_TOP).contains(&at) {
                *c = mix(i, 0xdead) as u32;
            }
        }
        for (i, ins) in self.p.ins.iter().enumerate() {
            self.cells[MEM + (TEXT / 4) as usize + i] = ins.encode();
        }
        for (i, b) in self.p.data.iter().enumerate() {
            let at = DATA as usize + i;
            let sh = at % 4 * 8;
            let c = &mut self.cells[MEM + at / 4];
            *c = *c & !(255 << sh) | (*b as u32) << sh;
        }
        for (at, m) in self.p.data_ptrs.clone() {
            let to = self.cells[MEM + at as usize / 4];
            self.cells[MEM_OBJ + at as usize / 4] = self.object(m, to).pack();
        }
        for (from, to) in [
            (TEXT, self.p.text_end()),
            (DATA, DATA + self.p.data.len() as u32),
            (DEVICES, DEVICES_END),
            (SCREEN, SCREEN_END),
        ] {
            self.set_bits(from, to - from, true);
        }
        if let Some(World::Room { start, .. } | World::Cart { start, .. }) = self.inputs.world {
            self.motion.at = start as i64 * FINE;
            self.levels.push((0, start));
        }
        let (sensor, _) = self.input_now();
        self.cells[MEM + (SENSOR / 4) as usize] = sensor;
        // The one from errno.h stands on no line of the program.
        self.errno.0 = self.p.globals.iter().find(|g| g.name == "errno" && g.line == 0).map_or(0, |g| g.addr);
        self.log.clear();
        self.hash = 0;
    }

    /// The number of the last thing that went wrong in the library.
    pub(crate) fn errno(&self) -> u32 {
        match self.errno {
            (0, n) => n,
            (at, _) => self.peek(at, 4),
        }
    }

    pub(crate) fn fail(&mut self, n: u32) {
        match self.errno {
            (0, _) => self.errno.1 = n,
            (at, _) => self.write(at, 4, n, 0),
        }
    }

    fn start(&mut self) -> Res<()> {
        self.set_reg(SP, STACK_TOP, 0);
        self.pc = self.p.entry;
        if self.p.lang == Lang::Asm {
            self.stale = (0..32).filter(|r| caller_saved(*r)).fold(0, |m, r| m | 1 << r);
        }
        if self.inputs.call.is_none() && self.p.func_named("main").is_none() {
            self.inputs.call = self.inputs.trial.take();
        }
        let Some(call) = self.inputs.call.clone() else {
            self.pass_arguments();
            return Ok(());
        };
        let Some(f) = self.p.func_named(&call.name).filter(|f| !self.p.funcs[*f].lib) else {
            self.push_finding(Finding::stop(
                "missing",
                format!("There is no function called {} to test.", call.name),
                format!("Write {} with exactly that name.", call.name),
            ));
            return Err(Stop);
        };
        let (mut whole, mut real) = (A0, FA0);
        for (i, a) in call.args.iter().enumerate() {
            if let Arg::Int(_) | Arg::Real(_) = a {
                let v = a.numbers().map_or(0.0, |v| v[0]);
                match self.parameter(i).unwrap_or(if let Arg::Real(_) = a { Ty::Double } else { Ty::Int }) {
                    t if t.is_real() => {
                        self.set_real(real, v, t == Ty::Float);
                        real += 1;
                    }
                    _ => {
                        self.set_reg(whole, v as i64 as u32, 0);
                        whole += 1;
                    }
                }
                continue;
            }
            let ty = self.element(i, a);
            let n = ty.size(&[]) as usize;
            let bytes: Vec<u8> = match a {
                Arg::Text(s) => s.bytes().chain([0]).collect(),
                _ => (a.numbers().unwrap_or_default().into_iter())
                    .flat_map(|v| {
                        let bits = match ty {
                            Ty::Double => v.to_bits(),
                            Ty::Float => (v as f32).to_bits() as u64,
                            _ => v as i64 as u64,
                        };
                        bits.to_le_bytes().into_iter().take(n)
                    })
                    .collect(),
            };
            let what = if matches!(a, Arg::Text(_)) { "text" } else { "array" };
            let name = match self.p.funcs[f].locals.iter().filter(|l| l.param).nth(i) {
                Some(l) => format!("the {what} given as {}", l.name),
                None => format!("the {what} passed in {}", REGS[whole as usize]),
            };
            let short = match call.args.iter().filter(|a| !matches!(a, Arg::Int(_) | Arg::Real(_))).count() {
                1 => what.into(),
                _ => format!("{what} {}", self.blocks.len() + 1),
            };
            let given = Given { name, short };
            let r = whole;
            whole += 1;
            let Some(b) = self.allocate(bytes.len() as u32, 0, Some(given)) else { continue };
            let at = self.blocks[b as usize].start;
            for (k, v) in bytes.iter().enumerate() {
                self.write(at + k as u32, 1, *v as u32, 0);
            }
            self.set_reg(r, at, Obj::Block(b).pack());
        }
        let back = self.p.exit_at;
        self.set_reg(RA, back, 0);
        self.enter(f, back);
        self.pc = self.p.funcs[f].start;
        Ok(())
    }

    /// Gives a `main` that asks for them its `argc` and `argv`.
    fn pass_arguments(&mut self) {
        let main = self.p.func_named("main").map(|f| &self.p.funcs[f]);
        // Assembly does not say whether main wants them, so there they come only if there are any.
        let wanted = match self.p.lang {
            Lang::C => main.is_some_and(|f| f.locals.iter().any(|l| l.param)),
            Lang::Asm => !self.inputs.args.is_empty(),
        };
        if !wanted {
            return;
        }
        let words: Vec<String> = std::iter::once("./program".into()).chain(self.inputs.args.clone()).collect();
        let n = words.len() as u32;
        let Some(list) =
            self.allocate(4 * n + 4, 0, Some(Given { name: "the command line".into(), short: "words".into() }))
        else {
            return;
        };
        let start = self.blocks[list as usize].start;
        self.write(start + 4 * n, 4, 0, 0);
        for (i, w) in words.iter().enumerate() {
            let Some(b) = self.allocate(
                w.len() as u32 + 1,
                0,
                Some(Given { name: format!("word {i} of the command line"), short: format!("word {i}") }),
            ) else {
                continue;
            };
            let at = self.blocks[b as usize].start;
            for (k, c) in w.bytes().chain([0]).enumerate() {
                self.write(at + k as u32, 1, c as u32, 0);
            }
            self.write(start + 4 * i as u32, 4, at, Obj::Block(b).pack());
        }
        self.set_reg(A0, n, 0);
        self.set_reg(A0 + 1, start, Obj::Block(list).pack());
        self.stale &= !(1 << A0 | 1 << (A0 + 1));
    }

    /// The type of the function under test. Assembly has none.
    pub(crate) fn under_test(&self) -> Option<&FnTy> {
        let name = self.inputs.call.as_ref().map(|c| c.name.as_str());
        let sym = self.p.unit.as_ref()?.fns.iter().find(|f| Some(f.name.as_str()) == name)?;
        if let Ty::Func(t) = &sym.ty {
            Some(t)
        } else {
            None
        }
    }

    fn parameter(&self, i: usize) -> Option<Ty> {
        self.under_test()?.params.get(i).cloned()
    }

    /// What an array given as parameter `i` is made of.
    pub(crate) fn element(&self, i: usize, a: &Arg) -> Ty {
        let known = self.parameter(i).and_then(|p| p.pointee().cloned()).filter(|p| p.is_num());
        known.unwrap_or(if let Arg::Reals(_) = a { Ty::Double } else { Ty::Int })
    }

    fn conclude(&mut self) {
        let frame = self.live.first().map_or(0, |_| self.top_frame());
        self.begin_step(u32::MAX, self.pc, frame);
        self.pass_time();
        self.work.instructions = self.time;
        self.at = self.steps.len() - 1;
        self.report_leaks();
        self.logged = vec![];
        if self.keep_log && self.p.lang == Lang::C {
            self.name_kinds();
        }
    }

    /// Nobody tells malloc what the bytes are for, so it is looked up once, in the steps after each
    /// call. A view that jumps to any step then shows the same block the same way.
    fn name_kinds(&mut self) {
        const MOST: usize = 200;
        const PATIENCE: usize = 60;
        let end = self.at;
        let spans: Vec<_> = self.blocks.iter().take(MOST).map(|b| (b.born, b.freed)).collect();
        for (i, (born, freed)) in spans.into_iter().enumerate() {
            let from = born as usize + 1;
            let to = freed.map_or(end, |f| f as usize).min(from + PATIENCE);
            let kind = (from..=to).find_map(|k| {
                self.seek(k);
                self.kind_now(i as u32, k)
            });
            self.kinds.push(kind);
        }
        self.seek(end);
    }

    // ---- state

    fn cell(&mut self, i: usize, v: u32) {
        let old = self.cells[i];
        if old == v {
            return;
        }
        let now = self.steps.len() as u32 + 1;
        if self.keep_log && self.logged[i] != now {
            self.logged[i] = now;
            self.log.push((i as u32, old));
        }
        self.hash ^= mix(i, old) ^ mix(i, v);
        self.cells[i] = v;
    }

    /// Moves to the state before step `k`; the last one is the end of the run.
    pub fn seek(&mut self, k: usize) {
        let k = k.min(self.steps.len() - 1);
        let (from, to) = (self.steps[self.at].log as usize, self.steps[k].log as usize);
        let mut swap = |e: &mut (u32, u32)| std::mem::swap(&mut self.cells[e.0 as usize], &mut e.1);
        if to < from {
            self.log[to..from].iter_mut().rev().for_each(&mut swap);
        } else {
            self.log[from..to].iter_mut().for_each(&mut swap);
        }
        self.at = k;
    }

    pub fn reg(&self, r: u8) -> u32 {
        self.cells[REG + r as usize]
    }
    pub fn reg_obj(&self, r: u8) -> Obj {
        Obj::unpack(self.cells[REG_OBJ + r as usize])
    }
    pub(crate) fn set_reg(&mut self, r: u8, v: u32, obj: u32) {
        if r != 0 {
            self.cell(REG + r as usize, v);
            self.cell(REG_OBJ + r as usize, obj);
            self.stale &= !(1 << r);
        }
    }
    /// The 64 bits of a floating-point register.
    pub fn freg(&self, r: u8) -> u64 {
        let i = FREG + 2 * r as usize;
        self.cells[i] as u64 | (self.cells[i + 1] as u64) << 32
    }
    pub(crate) fn set_freg(&mut self, r: u8, v: u64) {
        let i = FREG + 2 * r as usize;
        self.cell(i, v as u32);
        self.cell(i + 1, (v >> 32) as u32);
    }
    /// The eight bytes at `addr`.
    pub fn peek_wide(&self, addr: u32) -> u64 {
        self.peek(addr, 4) as u64 | (self.peek(addr.wrapping_add(4), 4) as u64) << 32
    }
    pub(crate) fn write_wide(&mut self, addr: u32, v: u64) {
        self.write(addr, 4, v as u32, 0);
        self.write(addr + 4, 4, (v >> 32) as u32, 0);
    }
    /// The bytes at `addr`, whatever they are. Addresses past the end read as zero.
    pub fn peek(&self, addr: u32, size: u32) -> u32 {
        let byte = |a: u32| if a < MEM_SIZE { self.cells[MEM + a as usize / 4] >> (a % 4 * 8) & 255 } else { 0 };
        if size == 4 && addr.is_multiple_of(4) && addr < MEM_SIZE {
            return self.cells[MEM + addr as usize / 4];
        }
        (0..size).fold(0, |v, k| v | byte(addr.wrapping_add(k)) << (8 * k))
    }
    pub fn peek_obj(&self, addr: u32) -> Obj {
        if addr.is_multiple_of(4) && addr < MEM_SIZE {
            Obj::unpack(self.cells[MEM_OBJ + addr as usize / 4])
        } else {
            Obj::Nothing
        }
    }
    pub fn is_set(&self, addr: u32, size: u32) -> bool {
        (addr..addr + size).all(|a| a < MEM_SIZE && self.cells[SET + a as usize / 32] >> (a % 32) & 1 == 1)
    }
    pub(crate) fn set_bits(&mut self, addr: u32, size: u32, on: bool) {
        let (mut a, end) = (addr, addr + size);
        while a < end {
            let n = (32 - a % 32).min(end - a);
            let mask = (((1u64 << n) - 1) << (a % 32)) as u32;
            let i = SET + a as usize / 32;
            let old = self.cells[i];
            self.cell(i, if on { old | mask } else { old & !mask });
            a += n;
        }
    }
    pub(crate) fn write(&mut self, addr: u32, size: u32, v: u32, obj: u32) {
        if (SCREEN..SCREEN_END).contains(&addr) {
            self.draw(addr, v, size);
        } else if addr == LEDS {
            self.pass_time();
        }
        let i = addr as usize / 4;
        if size == 4 && addr.is_multiple_of(4) {
            self.cell(MEM + i, v);
            self.cell(MEM_OBJ + i, obj);
        } else {
            for k in 0..size {
                let a = (addr + k) as usize;
                let sh = a % 4 * 8;
                let old = self.cells[MEM + a / 4];
                self.cell(MEM + a / 4, old & !(255 << sh) | (v >> (8 * k) & 255) << sh);
                self.cell(MEM_OBJ + a / 4, 0);
            }
        }
        self.set_bits(addr, size, true);
    }

    // ---- objects

    fn object(&mut self, m: Make, at: u32) -> Obj {
        match m {
            Make::Nothing => Obj::Nothing,
            Make::Local(i) => Obj::Local { frame: self.top_frame(), var: i as u32 },
            Make::Global(i) => Obj::Global(i as u32),
            Make::Str(i) => Obj::Str(i as u32),
            Make::Func(_) => self.p.func_at(at).map_or(Obj::Nothing, |i| Obj::Func(i as u32)),
            Make::Narrow(i) => {
                let n = &self.p.narrow[i as usize];
                let (size, root) = (n.size, n.root);
                let root = self.object(root, at);
                self.part(root, at, size, i as u32)
            }
        }
    }
    fn part(&mut self, root: Obj, start: u32, size: u32, name: u32) -> Obj {
        let next = self.parts.len() as u32;
        let id = *self.part_ids.entry((root.pack(), start, size)).or_insert(next);
        if id == next {
            self.parts.push(Part { root, start, size, name });
        }
        Obj::Part(id)
    }

    /// Where an object starts and how big it is.
    pub fn extent(&self, o: Obj) -> Option<(u32, u32)> {
        Some(match o {
            Obj::Nothing => return None,
            Obj::Local { frame, var } => {
                let f = &self.frames[frame as usize];
                let v = self.p.funcs[f.func].locals.get(var as usize)?;
                (f.top.wrapping_add(v.off as u32), v.size)
            }
            Obj::Global(i) => (self.p.globals[i as usize].addr, self.p.globals[i as usize].size),
            Obj::Str(i) => self.p.strings[i as usize],
            Obj::Block(i) => (self.blocks[i as usize].start, self.blocks[i as usize].size),
            Obj::Func(i) => {
                let f = self.p.funcs.get(i as usize)?;
                (f.start, f.end - f.start)
            }
            Obj::Part(i) => (self.parts[i as usize].start, self.parts[i as usize].size),
        })
    }

    /// Whether the object still exists at the start of step `k`.
    pub fn alive(&self, o: Obj, k: usize) -> bool {
        let k = k as u32;
        match o {
            Obj::Local { frame, .. } => self.frames[frame as usize].left.is_none_or(|l| l >= k),
            Obj::Block(i) => self.blocks[i as usize].freed.is_none_or(|l| l >= k),
            Obj::Part(i) => self.alive(self.parts[i as usize].root, k as usize),
            _ => true,
        }
    }

    pub(crate) fn top_frame(&self) -> u32 {
        self.live.last().map_or(0, |l| l.frame)
    }
    pub(crate) fn live_frames(&self) -> impl Iterator<Item = u32> + '_ {
        self.live.iter().rev().map(|l| l.frame)
    }
    pub(crate) fn frames_live(&self) -> usize {
        self.live.len()
    }

    /// First fit, with an eight-byte gap where a real allocator keeps its own notes.
    pub(crate) fn allocate(&mut self, size: u32, line: u32, given: Option<Given>) -> Option<u32> {
        let mut held: Vec<(u32, u32)> = self
            .blocks
            .iter()
            .filter(|b| b.freed.is_none() || self.limits.believes == "mine-after-free")
            .map(|b| (b.start, b.size))
            .collect();
        held.sort_unstable();
        let mut at = HEAP + 8;
        for (s, n) in held {
            if at + size.max(1) + 8 <= s {
                break;
            }
            at = at.max((s + n.max(1)).next_multiple_of(8) + 8);
        }
        if size > STACK - HEAP || at + size > STACK {
            return None;
        }
        self.blocks.push(Block { start: at, size, line, born: self.now(), freed: None, freed_line: 0, given });
        self.set_bits(at, size, false);
        self.hash = self.hash.wrapping_add(0x9e37_79b9);
        Some(self.blocks.len() as u32 - 1)
    }

    /// The step being run.
    pub(crate) fn now(&self) -> u32 {
        self.steps.len().saturating_sub(1) as u32
    }

    // ---- running

    pub(crate) fn begin_step(&mut self, point: u32, pc: u32, frame: u32) {
        if self.limits.forget {
            self.steps.clear();
        }
        self.taken += 1;
        self.steps.push(Step {
            point,
            pc,
            frame,
            out: self.out.len() as u32,
            blocks: self.blocks.len() as u32,
            micros: self.micros,
            taken: None,
            log: self.log.len() as u32,
        });
    }

    fn stop(&mut self, end: End) -> Res<()> {
        self.end = end;
        Err(Stop)
    }

    pub(crate) fn instruction(&mut self) -> Res<()> {
        let pc = self.pc;
        if pc < TEXT || pc >= self.p.text_end() || !pc.is_multiple_of(4) {
            return self.lost(pc);
        }
        let i = ((pc - TEXT) / 4) as usize;
        let m = self.p.meta[i];
        if m.marks != 0 {
            for k in 0..self.p.marks[m.marks as usize - 1].len() {
                self.mark(self.p.marks[m.marks as usize - 1][k]);
            }
        }
        if m.point != 0 {
            if self.taken >= self.limits.steps && !(self.limits.forget && self.board) {
                return self.stop(End::Steps);
            }
            if self.micros / 1000 >= self.limits.millis as u64 {
                return self.stop(End::Time);
            }
            self.begin_step(m.point - 1, pc, self.top_frame());
            if m.starts && self.time > 0 && !std::mem::take(&mut self.called) {
                let from = self.p.ins[((self.came_from - TEXT) / 4) as usize];
                // Falling in from the line above, or coming back from a call to the line above.
                let fell = self.came_from == pc - 4 && !matches!(from.op, Op::Jal | Op::Jalr);
                if fell || from.op == Op::Jalr && from.rs1 == RA {
                    self.ran_into(pc);
                }
            }
        }
        self.came_from = pc;
        self.time += 1;
        // One instruction a microsecond: a 1 MHz clock, which keeps delays easy to work out.
        self.micros += 1;
        self.execute(self.p.ins[i], m, pc)
    }

    fn mark(&mut self, m: Mark) {
        match m {
            Mark::Kill(v) => {
                if let Some((at, size)) = self.extent(Obj::Local { frame: self.top_frame(), var: v as u32 }) {
                    self.set_bits(at, size, false);
                }
            }
            Mark::Taken(point, yes) => {
                let here = self.steps.last().map(|s| s.point as usize).filter(|p| *p < self.p.points.len());
                if here.is_some_and(|p| self.p.points[p].parent == point as usize) {
                    self.steps.last_mut().expect("a step is running").taken = Some(yes);
                }
            }
        }
    }

    fn execute(&mut self, ins: Ins, m: Meta, pc: u32) -> Res<()> {
        let Ins { op, rd, rs1, rs2, imm } = ins;
        if self.stale != 0 && self.p.lang == Lang::Asm {
            self.check_stale(ins);
        }
        let (a, b) = (self.reg(rs1), self.reg(rs2));
        let at = if ins.loads() || ins.stores() { a.wrapping_add(imm as u32) } else { 0 };
        // The few instructions around main are not the student's.
        if self.p.lang == Lang::C || pc < self.p.stop_at {
            self.flow.follow((self.steps.len() as u32).saturating_sub(1), ins, at, self.p.lang);
        }
        let (oa, ob) = (self.cells[REG_OBJ + rs1 as usize], self.cells[REG_OBJ + rs2 as usize]);
        let mut next = pc + 4;
        if op as usize >= Op::Flw as usize {
            self.pc = next;
            return self.float(ins, at, oa, m);
        }
        let flag = |v: bool| v as u32;
        // The value for rd, and the object it points into if it is still a pointer.
        let (v, obj) = match op {
            Op::Lui => (imm as u32, 0),
            Op::Auipc => (pc.wrapping_add(imm as u32), 0),
            Op::Jal => {
                next = pc.wrapping_add(imm as u32);
                if rd == RA {
                    self.set_reg(RA, pc + 4, 0);
                    self.pc = next;
                    self.arrive(next, pc + 4);
                    return Ok(());
                }
                self.turn(pc, next)?;
                self.hand_over(next);
                (pc + 4, 0)
            }
            Op::Jalr => {
                next = a.wrapping_add(imm as u32) & !1;
                if rd == 0 && rs1 == RA {
                    self.pc = next;
                    return self.leave(next, pc);
                }
                if rd == RA {
                    self.set_reg(RA, pc + 4, 0);
                    self.pc = next;
                    self.arrive(next, pc + 4);
                    return Ok(());
                }
                self.hand_over(next);
                (pc + 4, 0)
            }
            Op::Beq | Op::Bne | Op::Blt | Op::Bge | Op::Bltu | Op::Bgeu => {
                let yes = match op {
                    Op::Beq => a == b,
                    Op::Bne => a != b,
                    Op::Blt => (a as i32) < b as i32,
                    Op::Bge => a as i32 >= b as i32,
                    Op::Bltu => a < b,
                    _ => a >= b,
                };
                if self.p.lang == Lang::Asm {
                    self.steps.last_mut().expect("a step is running").taken = Some(yes);
                }
                if yes {
                    next = pc.wrapping_add(imm as u32);
                    self.turn(pc, next)?;
                }
                (0, 0)
            }
            Op::Lb | Op::Lh | Op::Lw | Op::Lbu | Op::Lhu => {
                let at = a.wrapping_add(imm as u32);
                let size = match op {
                    Op::Lw => 4,
                    Op::Lh | Op::Lhu => 2,
                    _ => 1,
                };
                self.check(at, size, false, oa, rs1, m)?;
                self.refresh_device(at);
                let v = self.turned(self.peek(at, size), size, at);
                if m.copy {
                    self.copied = (0..size).fold(0, |s, k| s | (self.is_set(at + k, 1) as u32) << k);
                }
                let obj = if size == 4 { self.peek_obj(at).pack() } else { 0 };
                let v = match op {
                    Op::Lb if self.limits.believes != "bytes-are-positive" => v as i8 as u32,
                    Op::Lh => v as i16 as u32,
                    _ => v,
                };
                (v, obj)
            }
            Op::Sb | Op::Sh | Op::Sw => {
                let at = a.wrapping_add(imm as u32);
                let size = match op {
                    Op::Sw => 4,
                    Op::Sh => 2,
                    _ => 1,
                };
                if !self.may_store(at, size, oa, rs1, m)? {
                    self.pc = next;
                    return Ok(());
                }
                self.write(at, size, self.turned(b, size, at), ob);
                if m.copy {
                    let copied = self.copied;
                    for k in (0..size).filter(|k| copied >> k & 1 == 0) {
                        self.set_bits(at + k, 1, false);
                    }
                }
                self.device_written(at)?;
                (0, 0)
            }
            Op::Addi => {
                let v = a.wrapping_add(imm as u32);
                if m.signed && (a as i32).checked_add(imm).is_none() {
                    self.overflowed(a, imm as u32, if imm < 0 { "-" } else { "+" }, v, m);
                }
                if rd == SP && rs1 == SP && v < a {
                    self.grow_stack(v, a)?;
                }
                (v, oa)
            }
            Op::Slti => (flag((a as i32) < imm), 0),
            Op::Sltiu => (flag(a < imm as u32), 0),
            Op::Xori => (a ^ imm as u32, 0),
            Op::Ori => (a | imm as u32, oa),
            Op::Andi => (a & imm as u32, if imm < 0 { oa } else { 0 }),
            Op::Slli => (a << imm, 0),
            Op::Srli => (a >> imm, 0),
            Op::Srai => ((a as i32 >> imm) as u32, 0),
            Op::Add => {
                let v = a.wrapping_add(b);
                if m.signed && (a as i32).checked_add(b as i32).is_none() {
                    self.overflowed(a, b, "+", v, m);
                }
                if rd == SP && rs1 == SP && v < a {
                    self.grow_stack(v, a)?;
                }
                (
                    v,
                    if oa == 0 {
                        ob
                    } else if ob == 0 {
                        oa
                    } else {
                        0
                    },
                )
            }
            Op::Sub => {
                let v = a.wrapping_sub(b);
                if m.signed && (a as i32).checked_sub(b as i32).is_none() {
                    self.overflowed(a, b, "-", v, m);
                }
                (v, if ob == 0 { oa } else { 0 })
            }
            Op::Sll => (a << (b & 31), 0),
            Op::Slt => (flag((a as i32) < b as i32), 0),
            Op::Sltu => (flag(a < b), 0),
            Op::Xor => (a ^ b, 0),
            Op::Srl => (a >> (b & 31), 0),
            Op::Sra => ((a as i32 >> (b & 31)) as u32, 0),
            Op::Or => (a | b, 0),
            Op::And => (a & b, if ob == 0 { oa } else { 0 }),
            Op::Mul => {
                let v = a.wrapping_mul(b);
                if m.signed && (a as i32).checked_mul(b as i32).is_none() {
                    self.overflowed(a, b, "*", v, m);
                }
                (v, 0)
            }
            Op::Mulh => (((a as i32 as i64 * b as i32 as i64) >> 32) as u32, 0),
            Op::Mulhsu => (((a as i32 as i64 * b as i64) >> 32) as u32, 0),
            Op::Mulhu => (((a as u64 * b as u64) >> 32) as u32, 0),
            Op::Div | Op::Divu | Op::Rem | Op::Remu => {
                if b == 0 {
                    self.divided_by_zero(op, m);
                }
                let (x, y) = (a as i32, b as i32);
                let v = match (op, b) {
                    (Op::Div | Op::Divu, 0) => u32::MAX,
                    (_, 0) => a,
                    (Op::Div, _) => x.wrapping_div(y) as u32,
                    (Op::Divu, _) => a / b,
                    (Op::Rem, _) => x.wrapping_rem(y) as u32,
                    _ => a % b,
                };
                (v, 0)
            }
            Op::Fence => (0, 0),
            Op::Ecall => {
                self.pc = next;
                return self.system_call();
            }
            Op::Ebreak => return self.breakpoint(),
            _ => unreachable!("floating point has gone its own way"),
        };
        if !matches!(ins.fmt(), Fmt::Branch | Fmt::Store | Fmt::Sys) {
            self.set_reg(rd, v, obj);
            if m.make != Make::Nothing {
                let made = match m.make {
                    // Without a root of its own, the part belongs to what the register points into.
                    Make::Narrow(i) if self.p.narrow[i as usize].root == Make::Nothing => {
                        let size = self.p.narrow[i as usize].size;
                        self.part(Obj::unpack(obj), v, size, i as u32)
                    }
                    make => self.object(make, v),
                };
                self.cell(REG_OBJ + rd as usize, made.pack());
            }
        }
        self.pc = next;
        Ok(())
    }

    /// Checks a store. For someone who believes that a write past the end does nothing, it does nothing.
    pub(crate) fn may_store(&mut self, at: u32, size: u32, obj: u32, base: u8, m: Meta) -> Res<bool> {
        let clean = self.findings.len();
        self.check(at, size, true, obj, base, m)?;
        let ignored = self.limits.believes == "only-what-it-names" && self.findings.len() > clean;
        if ignored {
            self.findings.truncate(clean);
        }
        Ok(!ignored)
    }

    /// The bytes of a value in the order that someone expects who thinks the big end comes first.
    fn turned(&self, v: u32, size: u32, at: u32) -> u32 {
        if self.limits.believes == "big-end-first" && at < STACK_TOP {
            v.swap_bytes() >> (32 - 8 * size)
        } else {
            v
        }
    }

    /// Called on every jump. Going back to the same place in the same state means for ever.
    fn turn(&mut self, from: u32, to: u32) -> Res<()> {
        if to > from {
            return Ok(());
        }
        let most = if self.limits.forget && self.board { BUSY_BOARD } else { 0 };
        if self.time > self.limits.instructions.max(most) {
            return self.stop(End::Steps);
        }
        if self.clock_read {
            return Ok(());
        }
        if self.seen == (self.hash, to) {
            if self.board {
                return self.stop(End::Idle);
            }
            self.endless();
            return self.stop(End::Loop);
        }
        // Brent's method: remember one state, for twice as long each time.
        self.laps += 1;
        if self.laps == self.lap_limit {
            self.seen = (self.hash, to);
            self.laps = 0;
            self.lap_limit = self.lap_limit.saturating_mul(2);
        }
        Ok(())
    }

    pub(crate) fn arrive(&mut self, target: u32, back: u32) {
        match self.p.func_at(target) {
            Some(f) if self.p.funcs[f].lib => self.in_library = Some(f),
            Some(f) => {
                self.called = true;
                self.enter(f, back);
            }
            None => {}
        }
    }

    /// A jump to a library function, which then returns for the function that jumped.
    fn hand_over(&mut self, target: u32) {
        if self.p.lang == Lang::Asm && target > self.p.stop_at {
            self.in_library = self.p.func_at(target).filter(|f| self.p.funcs[*f].lib);
            self.handed_over = self.in_library.is_some();
        }
    }

    fn enter(&mut self, func: usize, ret: u32) {
        let parent = self.live.last().map(|l| l.frame);
        let depth = parent.map_or(0, |p| self.frames[p as usize].depth + 1);
        self.frames.push(Frame { func, top: self.reg(SP), ret, parent, entered: self.now(), left: None, depth });
        let mut saved = [0; 32];
        saved.copy_from_slice(&self.cells[REG..REG + 32]);
        self.live.push(Live { frame: self.frames.len() as u32 - 1, saved });
    }

    fn leave(&mut self, target: u32, pc: u32) -> Res<()> {
        if self.in_library.take().is_some() && !std::mem::take(&mut self.handed_over) {
            return Ok(());
        }
        let Some(l) = self.live.last() else { return Ok(()) };
        let (frame, saved) = (l.frame, l.saved);
        let (func, ret) = (self.frames[frame as usize].func, self.frames[frame as usize].ret);
        if target != ret {
            self.wrong_return(frame, target, pc);
        } else {
            let changed: Vec<u8> = (0..32).filter(|r| callee_saved(*r) && self.reg(*r) != saved[*r as usize]).collect();
            if !changed.is_empty() {
                self.not_restored(func, &changed);
            }
        }
        // main stays: its variables are what there is to look at when the program has ended.
        if self.live.len() > 1 {
            self.frames[frame as usize].left = Some(self.now());
            self.live.pop();
        }
        if self.p.lang == Lang::Asm {
            // Everything a function may change is now unreliable, except what it returned.
            self.stale = (0..32).filter(|r| caller_saved(*r) && *r != A0 && *r != A0 + 1).fold(0, |m, r| m | 1 << r);
            self.stale_from = Some((self.p.funcs[func].name.clone(), self.line()));
        }
        Ok(())
    }

    fn check_stale(&mut self, ins: Ins) {
        let reads = ins.reads().into_iter().filter(|r| *r < F).fold(0, |m, r| m | 1u32 << r);
        let bad = reads & self.stale;
        if bad != 0 {
            let from = self.stale_from.clone();
            self.read_stale(bad.trailing_zeros() as u8, from);
            self.stale &= !bad;
        }
    }

    fn grow_stack(&mut self, to: u32, from: u32) -> Res<()> {
        if to < STACK || to > from {
            self.stack_full();
            return Err(Stop);
        }
        self.set_bits(to, from.min(STACK_TOP) - to, false);
        Ok(())
    }

    // ---- the board

    pub(crate) fn input_now(&mut self) -> (u32, u32) {
        let ms = self.micros / 1000;
        let (mut sensor, mut buttons) = (512, 0);
        for e in self.inputs.events.iter().take_while(|e| e.ms as u64 <= ms) {
            sensor = e.sensor.unwrap_or(sensor);
            buttons = e.buttons.unwrap_or(buttons);
        }
        if let Some(World::Room { noise, .. } | World::Cart { noise, .. }) = self.inputs.world {
            self.pass_time();
            let off = (mix(ms as usize, 0x5e50) % (2 * noise.max(0) as u64 + 1)) as i32 - noise;
            sensor = ((self.motion.at / FINE) as i32 + off).max(0) as u32;
        }
        (sensor, buttons)
    }

    /// Moves the world on to the present, with the lights as they have been since the last time.
    fn pass_time(&mut self) {
        let Some(world) = self.inputs.world else { return };
        let lights = self.peek(LEDS, 4);
        let on = |b: u32| (lights >> b & 1) as i64;
        let m = &mut self.motion;
        while m.ms < self.micros / 1000 {
            m.ms += 1;
            match world {
                World::Room { outside, power, slow, .. } => {
                    let goal = (outside as i64 + on(0) * power as i64) * FINE;
                    m.at += (goal - m.at) / slow.max(1) as i64;
                }
                World::Cart { force, slow, .. } => {
                    m.speed += (on(0) - on(1)) * (force as i64 * FINE / 1_000_000) - m.speed / slow.max(1) as i64;
                    m.at += m.speed;
                    if !(0..=RAIL * FINE).contains(&m.at) {
                        (m.at, m.speed) = (m.at.clamp(0, RAIL * FINE), 0);
                    }
                }
            }
            let v = (m.at / FINE) as i32;
            if self.levels.last().is_none_or(|l| l.1 != v) {
                self.levels.push((m.ms as u32, v));
            }
        }
    }

    fn refresh_device(&mut self, at: u32) {
        if !(DEVICES..DEVICES_END).contains(&at) {
            return;
        }
        self.board = true;
        let (sensor, buttons) = self.input_now();
        let v = match at & !3 {
            BUTTONS => buttons,
            MILLIS => (self.micros / 1000) as u32,
            SENSOR => sensor,
            _ => return,
        };
        self.clock_read = true;
        // Asking a device takes much longer than an instruction, as it does on a real board.
        self.micros += DEVICE_READ;
        self.cell(MEM + (at / 4) as usize, v);
    }

    /// Counts an access to memory, and whether the processor still had that line.
    pub(crate) fn touch(&mut self, at: u32, write: bool) {
        if at >= STACK_TOP {
            return;
        }
        *(if write { &mut self.work.writes } else { &mut self.work.reads }) += 1;
        let line = at / LINE;
        if self.near[0] == line {
            return;
        }
        let i = self.near.iter().position(|l| *l == line).unwrap_or_else(|| {
            self.work.misses += 1;
            LINES_KEPT - 1
        });
        self.near[..=i].rotate_right(1);
        self.near[0] = line;
    }

    /// Notes which dots are about to change.
    fn draw(&mut self, addr: u32, v: u32, size: u32) {
        self.board = true;
        for k in 0..size {
            let (now, colour) = (self.peek(addr + k, 1), v >> (8 * k) & 255);
            if now != colour {
                self.dots.push((self.micros, addr + k - SCREEN, colour as u8));
            }
        }
    }

    fn device_written(&mut self, at: u32) -> Res<()> {
        if !(DEVICES..DEVICES_END).contains(&at) {
            return Ok(());
        }
        self.board = true;
        match at & !3 {
            LEDS => {
                let v = self.peek(LEDS, 4);
                if self.pins.last().map_or(0, |p| p.1) != v {
                    self.pins.push((self.micros, v));
                }
                Ok(())
            }
            SERIAL => {
                let c = self.peek(SERIAL, 1) as u8;
                self.print(&[c])
            }
            _ => Ok(()),
        }
    }

    pub(crate) fn print(&mut self, s: &[u8]) -> Res<()> {
        self.out.extend_from_slice(s);
        if self.out.len() as u32 > self.limits.output {
            self.out.truncate(self.limits.output as usize);
            return self.stop(End::Output);
        }
        Ok(())
    }

    pub(crate) fn end_with(&mut self, end: End) -> Stop {
        self.end = end;
        Stop
    }

    /// Marks something the hash cannot see as changed, so that no loop is called endless for it.
    pub(crate) fn stir(&mut self) {
        self.hash = self.hash.wrapping_add(0x9e37_79b9_7f4a_7c15);
    }

    // ---- where we are

    /// The source span of the step being run, or of `k`.
    pub fn span_at(&self, k: usize) -> Span {
        self.steps.get(k).and_then(|s| self.p.points.get(s.point as usize)).map(|p| p.span).unwrap_or_default()
    }
    pub(crate) fn line(&self) -> u32 {
        self.span_at(self.now() as usize).line
    }

    /// The last step before the end that changed the word at `addr`.
    pub(crate) fn last_write(&self, addr: u32) -> Option<usize> {
        let cell = (MEM + addr as usize / 4) as u32;
        let at = self.log.iter().rposition(|e| e.0 == cell)? as u32;
        Some(self.steps.partition_point(|s| s.log <= at) - 1)
    }

    /// Whether step `k` stored anything in these bytes, even the value they already had.
    pub(crate) fn touched(&self, k: usize, addr: u32, size: u32) -> bool {
        let (from, to) = (self.steps[k].log as usize, self.steps.get(k + 1).map_or(self.log.len(), |s| s.log as usize));
        self.log[from..to].iter().any(|(c, old)| {
            let c = *c as usize;
            let set = c >= SET && (addr..addr + size).any(|a| c == SET + a as usize / 32 && old >> (a % 32) & 1 == 0);
            // The log holds what the word was. Compare just the bytes asked about.
            let word = (MEM..MEM_OBJ).contains(&c) && {
                let w = (c - MEM) as u32 * 4;
                (addr..addr + size)
                    .any(|a| a >= w && a < w + 4 && old >> (a % 4 * 8) & 255 != self.cells[c] >> (a % 4 * 8) & 255)
            };
            set || word
        })
    }

    /// The cells that changed during step `k`, as registers in one row of 64 and memory words.
    pub fn changes(&self, k: usize) -> (Vec<u8>, Vec<u32>) {
        let (from, to) = (self.steps[k].log as usize, self.steps.get(k + 1).map_or(self.log.len(), |s| s.log as usize));
        let (mut regs, mut words) = (vec![], vec![]);
        for (c, _) in &self.log[from..to] {
            match *c as usize {
                c if c < REG_OBJ => regs.push(c as u8),
                c if (MEM..MEM_OBJ).contains(&c) => words.push((c - MEM) as u32 * 4),
                c if c >= FREG => regs.push(F + ((c - FREG) / 2) as u8),
                _ => {}
            }
        }
        (regs, words)
    }
}
