//! A built program: machine code plus everything needed to explain it in source terms.

use crate::ast::{Expr, Span, Unit};
use crate::isa::Ins;
use crate::types::{StructDef, Ty};
use crate::{Lang, Problem};
use std::collections::HashMap;
use std::sync::Arc;

/// 64 KB, so every address is four hex digits. The first page is left empty to catch NULL.
pub const TEXT: u32 = 0x1000;
pub const DATA: u32 = 0x6000;
pub const HEAP: u32 = 0x8000;
pub const STACK: u32 = 0xb000;
pub const STACK_TOP: u32 = 0xf000;
pub const DEVICES: u32 = 0xf000;
pub const DEVICES_END: u32 = 0xf014;
pub const MEM_SIZE: u32 = 0x10000;

/// Microseconds it takes to read a button, the clock or the sensor.
pub const DEVICE_READ: u64 = 50;
pub const LEDS: u32 = 0xf000;
pub const BUTTONS: u32 = 0xf004;
pub const MILLIS: u32 = 0xf008;
pub const SERIAL: u32 = 0xf00c;
pub const SENSOR: u32 = 0xf010;
/// The screen: a byte for every dot, row by row.
pub const SCREEN: u32 = 0xf400;
pub const SCREEN_SIDE: u32 = 32;
pub const SCREEN_END: u32 = SCREEN + SCREEN_SIDE * SCREEN_SIDE;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CondKind {
    If,
    While,
    For,
    DoWhile,
    Switch,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PointKind {
    Stmt,
    Decl,
    Cond(CondKind),
    Return,
    /// The closing brace of a function that falls off its end.
    End,
    /// Back in a statement after a function it called returned.
    Resume,
    Ins,
}

/// A place where one visible step starts.
#[derive(Clone, Debug)]
pub struct Point {
    pub span: Span,
    pub func: usize,
    pub kind: PointKind,
    /// The statement this belongs to: itself, except for `Resume`.
    pub parent: usize,
    /// Which locals exist here, one bit each.
    pub visible: u128,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    /// A declaration without a value runs again: what the variable held is gone.
    Kill(u16),
    /// The condition of this point came out true or false.
    Taken(u32, bool),
}

/// The object a new pointer points into.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Make {
    #[default]
    Nothing,
    Local(u16),
    Global(u16),
    Str(u16),
    Func(u16),
    /// An array inside a struct: stay inside it, not just inside the struct.
    Narrow(u16),
}

#[derive(Clone, Debug)]
pub struct Narrow {
    pub size: u32,
    pub element: u32,
    pub name: String,
    /// The object it is part of, or `Nothing` when only the register knows.
    pub root: Make,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Meta {
    /// Index + 1 of the point that starts here.
    pub point: u32,
    /// Index + 1 of the marks to apply before this instruction.
    pub marks: u32,
    pub make: Make,
    /// Copies a struct, so bytes that were never set may pass through.
    pub copy: bool,
    /// Arithmetic on signed ints, where C gives overflow no meaning.
    pub signed: bool,
    /// Index + 1 of the source expression a load or store comes from.
    pub span: u32,
    /// Assembly: a function begins here, so nothing should run into it from above.
    pub starts: bool,
}

#[derive(Clone, Debug)]
pub struct LocalVar {
    pub name: String,
    pub ty: Ty,
    /// From the caller's stack pointer.
    pub off: i32,
    pub size: u32,
    pub param: bool,
    pub line: u32,
    pub hidden: bool,
}

#[derive(Clone, Debug)]
pub struct Func {
    pub name: String,
    pub start: u32,
    pub end: u32,
    pub locals: Vec<LocalVar>,
    pub ret: Ty,
    pub line: u32,
    pub end_line: u32,
    pub lib: bool,
    pub frame: u32,
}

#[derive(Clone, Debug)]
pub struct GlobalVar {
    pub name: String,
    pub ty: Ty,
    pub addr: u32,
    pub size: u32,
    pub line: u32,
}

impl GlobalVar {
    /// Part of the board, which is drawn on its own and not as a variable.
    pub fn is_device(&self) -> bool {
        self.addr >= DEVICES
    }
}

#[derive(Clone, Debug)]
pub struct AsmLine {
    pub addr: u32,
    pub text: String,
    /// Source line, or 0.
    pub line: u32,
    pub label: bool,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub lang: Lang,
    pub source: String,
    pub ins: Vec<Ins>,
    pub meta: Vec<Meta>,
    pub marks: Vec<Vec<Mark>>,
    pub points: Vec<Point>,
    /// What each C statement works out, for asking questions about it.
    pub exprs: HashMap<usize, Expr>,
    /// The C it was compiled from, to compile it again as someone else might read it.
    pub unit: Option<Arc<Unit>>,
    pub spans: Vec<Span>,
    pub data: Vec<u8>,
    /// Pointers stored in the data: address and what they point into.
    pub data_ptrs: Vec<(u32, Make)>,
    /// Where string literals start; writing at or above it is a fault.
    pub read_only: u32,
    pub entry: u32,
    /// Exits with whatever is in a0. A function that is tested on its own returns here.
    pub exit_at: u32,
    /// The end of the code in assembly, for a program that runs off it. 0 for C.
    pub stop_at: u32,
    /// The number of a system call is in a0 and what it is about in a1, as in the simulator Venus.
    /// Everybody else puts them in a7 and a0.
    pub asks_in_a0: bool,
    pub funcs: Vec<Func>,
    pub globals: Vec<GlobalVar>,
    pub strings: Vec<(u32, u32)>,
    pub structs: Vec<StructDef>,
    pub narrow: Vec<Narrow>,
    pub listing: Vec<AsmLine>,
    pub warnings: Vec<Problem>,
}

impl Program {
    pub fn text_end(&self) -> u32 {
        TEXT + 4 * self.ins.len() as u32
    }
    pub fn func_at(&self, pc: u32) -> Option<usize> {
        self.funcs.iter().position(|f| pc >= f.start && pc < f.end)
    }
    /// The source text a span covers.
    pub fn text(&self, sp: Span) -> &str {
        let line = self.source.lines().nth((sp.line as usize).saturating_sub(1)).unwrap_or("");
        let from = (sp.col as usize).saturating_sub(1);
        line.get(from..from + sp.len as usize).unwrap_or("")
    }
    pub fn func_named(&self, name: &str) -> Option<usize> {
        self.funcs.iter().position(|f| f.name == name)
    }
}
