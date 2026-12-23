//! Notices what C leaves undefined and explains it in terms of the program's own names.

use crate::ast::Span;
use crate::isa::{Op, REGS, S0, SP};
use crate::machine::{End, Obj, Res, Run, Stop};
use crate::program::*;
use crate::types::Ty;
use crate::Lang;
use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// The machine could not go on.
    Stop,
    Error,
    Note,
}

#[derive(Clone, Debug, Serialize)]
pub struct Finding {
    pub kind: &'static str,
    pub level: Level,
    pub step: u32,
    pub line: u32,
    pub col: u32,
    pub len: u32,
    pub message: String,
    pub detail: String,
    /// The memory it is about: address and size.
    pub at: Option<(u32, u32)>,
    pub times: u32,
}

impl Finding {
    pub fn stop(kind: &'static str, message: String, detail: String) -> Finding {
        Finding { kind, level: Level::Stop, step: 0, line: 0, col: 0, len: 0, message, detail, at: None, times: 1 }
    }
    pub(crate) fn error(kind: &'static str, message: String, detail: String) -> Finding {
        Finding { level: Level::Error, ..Finding::stop(kind, message, detail) }
    }
    pub(crate) fn note(kind: &'static str, message: String, detail: String) -> Finding {
        Finding { level: Level::Note, ..Finding::stop(kind, message, detail) }
    }
    pub(crate) fn past_text(message: String, detail: String, at: (u32, u32)) -> Finding {
        Finding { at: Some(at), ..Finding::error("past-end", message, detail) }
    }
    pub(crate) fn overlap() -> Finding {
        Finding::error(
            "overlap",
            "memcpy is given two ranges that overlap.".into(),
            "It may copy bytes it has already replaced. memmove does the same job and allows it.".into(),
        )
    }
    pub(crate) fn twice(line: u32) -> Finding {
        Finding::error("freed-twice", format!("This block was already freed on line {line}."), "By now its memory may belong to someone else. On Linux the program is stopped for this. Set the pointer to NULL after freeing it: freeing NULL does nothing.".into())
    }
    pub(crate) fn bad_free(what: String) -> Finding {
        Finding::error(
            "bad-free",
            "free is given something that malloc did not return.".into(),
            format!("{what} Only an address that came from malloc, calloc or realloc can be freed."),
        )
    }
}

pub fn count(n: u32, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

fn verb(write: bool) -> &'static str {
    if write {
        "writes"
    } else {
        "reads"
    }
}

impl Run {
    pub(crate) fn push_finding(&mut self, f: Finding) {
        self.report(f, Meta::default());
    }

    pub(crate) fn report(&mut self, mut f: Finding, m: Meta) {
        let step = self.now();
        let here = self.span_at(step as usize);
        let sp = self.blamed(m).unwrap_or(here);
        if let Some(old) =
            self.findings.iter_mut().find(|o| o.kind == f.kind && o.line == sp.line && o.message == f.message)
        {
            old.times += 1;
            return;
        }
        // The same mistake at the next index is the same mistake.
        if self.findings.iter().filter(|o| o.kind == f.kind && o.line == sp.line).count() >= 3
            || self.findings.len() >= 40
        {
            return;
        }
        (f.step, f.line, f.col, f.len) = (step, sp.line, sp.col, sp.len);
        self.findings.push(f);
    }

    fn blamed(&self, m: Meta) -> Option<Span> {
        self.p.spans.get((m.span as usize).wrapping_sub(1)).copied()
    }

    fn fatal(&mut self, f: Finding, m: Meta) -> Stop {
        self.report(f, m);
        self.end_with(End::Fault)
    }

    /// Everything a load or a store has to pass.
    pub(crate) fn check(&mut self, at: u32, size: u32, write: bool, obj: u32, base: u8, m: Meta) -> Res<()> {
        self.touch(at, write);
        let obj = Obj::unpack(obj);
        let own = self.p.lang == Lang::C && (base == S0 || base == SP);
        if let Some((lo, n)) = self.extent(obj) {
            if !self.alive(obj, u32::MAX as usize) {
                self.gone(obj, write, at, size, m);
            } else if at < lo || at.wrapping_add(size) > lo + n {
                self.outside(obj, at, size, write, m);
            }
        }
        self.reachable(at, size, write, m)?;
        if self.p.lang == Lang::Asm {
            self.check_asm(at, size, write, base, m)?;
        } else if obj == Obj::Nothing && !own && (HEAP..STACK_TOP).contains(&at) && self.whose(at).is_none() {
            self.report(
                Finding {
                    at: Some((at, size)),
                    ..Finding::error(
                        "wild",
                        format!("This {} address {at:#06x}, which belongs to nothing in the program.", verb(write)),
                        "Check where this pointer got its value.".into(),
                    )
                },
                m,
            );
        }
        if !write && !m.copy && !self.is_set(at, size) {
            self.not_set(at, size, m);
        }
        Ok(())
    }

    fn reachable(&mut self, at: u32, size: u32, write: bool, m: Meta) -> Res<()> {
        let end = at as u64 + size as u64;
        let within = |a: u32, b: u32| at >= a && end <= b as u64;
        let data_end = DATA + self.p.data.len() as u32;
        let what = self.blamed(m).map(|s| self.p.text(s).to_string()).unwrap_or_default();
        let v = verb(write);
        if at < TEXT {
            let detail = "Nothing is stored at address 0, on purpose, so the machine stops here. On Linux this is a segmentation fault. Check that the pointer is not NULL before using it.";
            return Err(self.fatal(
                Finding {
                    at: Some((at, size)),
                    ..Finding::stop("null", format!("This {v} through a NULL pointer."), detail.into())
                },
                m,
            ));
        }
        if write && within(TEXT, self.p.text_end()) {
            return Err(self.fatal(
                Finding::stop(
                    "code",
                    format!("This writes over the program's own instructions, at {at:#06x}."),
                    "The machine protects them. Check where this pointer got its value.".into(),
                ),
                m,
            ));
        }
        if write && at >= self.p.read_only && at < data_end {
            let detail = "Text in double quotes cannot be changed. To get a copy you can change, make an array: char s[] = \"...\";";
            return Err(self.fatal(
                Finding {
                    at: Some((at, size)),
                    ..Finding::stop(
                        "read-only",
                        "This writes into text that was written in double quotes.".into(),
                        detail.into(),
                    )
                },
                m,
            ));
        }
        if within(TEXT, self.p.text_end())
            || within(DATA, data_end)
            || within(HEAP, STACK_TOP)
            || within(DEVICES, DEVICES_END)
            || within(SCREEN, SCREEN_END)
        {
            return Ok(());
        }
        let place = if what.is_empty() || self.p.lang == Lang::Asm { String::new() } else { format!(" for {what}") };
        let detail = if at >= MEM_SIZE {
            "This machine's addresses go from 0x0000 to 0xffff. The pointer holds something that is not an address, so it was probably never set, or was overwritten."
        } else {
            "Nothing was ever put in this part of memory. Check the index or the pointer."
        };
        Err(self.fatal(
            Finding {
                at: Some((at, size)),
                ..Finding::stop(
                    "unmapped",
                    format!("This {v} address {at:#06x}{place}, and there is no memory there."),
                    detail.into(),
                )
            },
            m,
        ))
    }

    fn check_asm(&mut self, at: u32, size: u32, write: bool, base: u8, m: Meta) -> Res<()> {
        if !at.is_multiple_of(size) {
            let name = match size {
                8 => "fld and fsd need an address that is a multiple of 8",
                4 => "lw and sw need an address that is a multiple of 4",
                _ => "lh, lhu and sh need an even address",
            };
            return Err(self.fatal(
                Finding {
                    at: Some((at, size)),
                    ..Finding::stop(
                        "misaligned",
                        format!("{name}, and this one is {at:#06x}."),
                        "Check the offset, or how much is added to the register each time.".into(),
                    )
                },
                m,
            ));
        }
        let sp = self.reg(SP);
        if at < sp && at >= STACK {
            let detail = "Memory below sp is free for anyone to use, so a value there can disappear at any moment. Lower sp first, then store.";
            self.report(
                Finding {
                    at: Some((at, size)),
                    ..Finding::error(
                        "below-sp",
                        format!("This {} memory below sp, using {}.", verb(write), REGS[base as usize]),
                        detail.into(),
                    )
                },
                m,
            );
        }
        Ok(())
    }

    // ---- mistakes with memory

    /// `a` holds `n` things of a type: what one of them is called, and how many.
    fn elements(&self, o: Obj) -> Option<(u32, u32)> {
        let ty = match o {
            Obj::Local { frame, var } => &self.p.funcs[self.frames[frame as usize].func].locals[var as usize].ty,
            Obj::Global(i) => &self.p.globals[i as usize].ty,
            Obj::Part(i) => {
                let p = &self.parts[i as usize];
                let el = self.p.narrow[p.name as usize].element;
                return Some((el, p.size / el));
            }
            _ => return None,
        };
        match ty {
            Ty::Array(t, n) => Some((t.size(&self.p.structs), *n)),
            _ => None,
        }
    }

    pub(crate) fn outside(&mut self, o: Obj, at: u32, size: u32, write: bool, m: Meta) {
        let Some((lo, n)) = self.extent(o) else { return };
        let name = self.name_of(o);
        let off = at.wrapping_sub(lo) as i32;
        let v = verb(write);
        let message = match (o, self.elements(o)) {
            (_, Some((el, len))) if self.p.lang == Lang::C => {
                let i = off.div_euclid(el as i32);
                let range =
                    if len == 1 { "just the one, number 0".to_string() } else { format!("numbered 0 to {}", len - 1) };
                format!("{name} has {}, {range}. This {v} {name}[{i}].", count(len, "element"))
            }
            (Obj::Block(_), _) => {
                let past = if off < 0 {
                    format!("{} before it", count(-off as u32, "byte"))
                } else {
                    format!("byte {off}, past its end")
                };
                format!("{} is {}. This {v} {past}.", cap(&name), count(n, "byte"))
            }
            _ => {
                let past = if off < 0 {
                    format!("{} before it", count(-off as u32, "byte"))
                } else {
                    "past the end of it".to_string()
                };
                format!("{name} is {}. This {v} {past}.", count(n, "byte"))
            }
        };
        let hit = self.whose(at).filter(|h| *h != name);
        let detail = match (write, hit) {
            (true, Some(h)) if h.starts_with("the ") => {
                format!("That spot holds {h}, so it changes although this line never mentions it.")
            }
            (true, Some(h)) => format!("That spot belongs to {h}, so {h} changes although this line never mentions it."),
            (true, None) => "Nothing with a name is stored there, so nothing looks wrong yet. In another program, something would be.".into(),
            (false, Some(h)) if h.starts_with("the ") => format!("That spot holds {h}, and that is what this gets."),
            (false, Some(h)) => format!("That spot belongs to {h}, and that is what this gets."),
            (false, None) => "This gets whatever happens to be lying there.".into(),
        };
        let kind = if off < 0 { "before-start" } else { "past-end" };
        self.report(Finding { at: Some((at, size)), ..Finding::error(kind, message, detail) }, m);
    }

    fn gone(&mut self, o: Obj, write: bool, at: u32, size: u32, m: Meta) {
        let v = verb(write);
        let root = self.root(o);
        let f = match root {
            Obj::Block(i) => {
                let b = &self.blocks[i as usize];
                let detail = "Once a block is freed, the next malloc may hand the same memory to someone else. Set the pointer to NULL when you free it, and you will catch this at once.";
                Finding::error(
                    "freed",
                    format!("This {v} memory that was freed on line {}.", b.freed_line),
                    detail.into(),
                )
            }
            Obj::Local { frame, var } => {
                let f = &self.p.funcs[self.frames[frame as usize].func];
                let name = &f.locals[var as usize].name;
                let detail = "A function's variables last only until it returns. After that, the next call reuses the same memory.";
                Finding::error(
                    "gone",
                    format!("This {v} {name}, which stopped existing when {} returned.", f.name),
                    detail.into(),
                )
            }
            _ => return,
        };
        self.report(Finding { at: Some((at, size)), ..f }, m);
    }

    fn not_set(&mut self, at: u32, size: u32, m: Meta) {
        let name = self.whose(at);
        let text = self.blamed(m).map(|s| self.p.text(s).to_string()).filter(|t| !t.is_empty());
        let on_heap = (HEAP..STACK).contains(&at);
        let (message, detail) = match (text, name) {
            (Some(t), Some(n)) if n == t || on_heap => {
                (format!("{t} is used here before it has been given a value."), None)
            }
            (Some(t), Some(n)) => (format!("{t} is {n} here, and nothing has been stored in it yet."), None),
            (Some(t), None) => (format!("{t} is used here before anything has been stored there."), None),
            (None, Some(n)) => (format!("{n} is used here before it has been given a value."), None),
            (None, None) => ("This loads from memory where nothing has been stored yet.".into(), None::<String>),
        };
        let detail = detail.unwrap_or_else(|| {
            if self.p.lang == Lang::Asm {
                "Check the offset: it should be the one you stored with.".into()
            } else if on_heap {
                "malloc gives you memory as it was left, not cleared. Store something first, or use calloc.".into()
            } else {
                "It holds whatever was left in that memory by something else, so the answer can change from run to run."
                    .into()
            }
        });
        self.report(Finding { at: Some((at, size)), ..Finding::error("not-set", message, detail) }, m);
    }

    // ---- mistakes with arithmetic

    pub(crate) fn overflowed(&mut self, a: u32, b: u32, op: &str, got: u32, m: Meta) {
        let (x, y) = (a as i32 as i64, b as i32 as i64);
        let (y, exact) = match op {
            "+" => (y, x + y),
            "*" => (y, x * y),
            // A subtraction of a constant is an addition of its negative by now.
            _ if y < 0 && x + y < i32::MIN as i64 => (-y, x + y),
            _ => (y, x - y),
        };
        let detail = format!("An int holds -2147483648 to 2147483647. The machine kept the low 32 bits, which is {}. C promises nothing at all about this case.", got as i32);
        self.report(
            Finding::error("overflow", format!("{x} {op} {y} is {exact}, and that does not fit in an int."), detail),
            m,
        );
    }

    pub(crate) fn divided_by_zero(&mut self, op: Op, m: Meta) {
        let what = if matches!(op, Op::Div | Op::Divu) { "answers -1" } else { "gives back the number itself" };
        let detail = format!("C says nothing about what happens next. A RISC-V chip {what} and carries on. An Intel chip stops the program. Check the divisor first.");
        self.report(Finding::error("divide", "This divides by zero.".into(), detail), m);
    }

    // ---- mistakes with control

    pub(crate) fn endless(&mut self) {
        let detail = "It came back to the same place with every variable exactly as before, so it will do the same thing for ever. Something inside the loop has to change what the condition tests.";
        self.report(Finding::stop("endless", "This loop never ends.".into(), detail.into()), Meta::default());
    }

    pub(crate) fn stack_full(&mut self) {
        let f = self.frames.get(self.top_frame() as usize).map(|f| f.func);
        let same = self.live_frames().filter(|i| Some(self.frames[*i as usize].func) == f).count();
        let detail = match f.map(|f| self.p.funcs[f].name.clone()) {
            Some(n) if same > 8 => format!("{n} has called itself {same} times without coming back. Check the case that is meant to stop it."),
            _ => "The functions running right now need more than the 16 KB this machine has for them. Make the arrays inside them smaller.".into(),
        };
        self.report(Finding::stop("stack-full", "The stack has run out of room.".into(), detail), Meta::default());
        self.end_with(End::Fault);
    }

    pub(crate) fn wrong_return(&mut self, frame: u32, target: u32, _pc: u32) {
        let f = &self.frames[frame as usize];
        let (name, top) = (self.p.funcs[f.func].name.clone(), f.top);
        let went = match self.p.func_at(target) {
            Some(g) => format!("the program carries on inside {}", self.p.funcs[g].name),
            None => "there is no code at that address".into(),
        };
        if self.p.lang == Lang::Asm {
            let call = self.line_of_pc(target.wrapping_sub(4));
            let own = self.p.func_at(target) == Some(f.func);
            let (message, detail) = match call.filter(|_| own) {
                Some(l) => (
                    format!("ret goes back to line {}, inside {name}, not to the caller.", l + 1),
                    format!("The call on line {l} put its own return address in ra. Store ra on the stack before the call, and load it back before ret."),
                ),
                None => (format!("{name} returns to {target:#06x}, not to its caller."), format!("Something changed ra, and {went}. Load ra back from the stack before ret.")),
            };
            self.report(Finding::error("return", message, detail), Meta::default());
            return;
        }
        let when = self.last_write(top - 4).map(|k| self.span_at(k).line);
        let on = when.map_or(String::new(), |l| format!(" on line {l}"));
        self.report(
            Finding {
                at: Some((top - 4, 4)),
                ..Finding::error(
                    "return",
                    format!("{name} does not return to the line that called it."),
                    format!("Its return address was overwritten{on}. It now says {target:#x}, and {went}."),
                )
            },
            Meta::default(),
        );
    }

    pub(crate) fn not_restored(&mut self, func: usize, regs: &[u8]) {
        let name = self.p.funcs[func].name.clone();
        if self.p.lang == Lang::C {
            self.report(
                Finding::error("frame", format!("{name} hands back a damaged frame pointer."), "The copy it kept on the stack was overwritten. From here on, its caller looks for its own variables in the wrong place.".into()),
                Meta::default(),
            );
            return;
        }
        let list = |r: &[&str]| match r {
            [one] => one.to_string(),
            [most @ .., last] => format!("{} and {last}", most.join(", ")),
            [] => String::new(),
        };
        let names: Vec<&str> = regs.iter().map(|r| REGS[*r as usize]).collect();
        let detail = if regs == [SP] {
            "Before ret, add back exactly what was taken from sp at the start.".to_string()
        } else {
            "The caller relies on sp and s0 to s11 being as they were. Store them on the stack at the start, and load them back before ret.".into()
        };
        self.report(
            Finding::error("saved", format!("{name} returns with {} changed.", list(&names)), detail),
            Meta::default(),
        );
    }

    pub(crate) fn read_stale(&mut self, r: u8, from: Option<(String, u32)>) {
        let n = REGS[r as usize];
        let f = match from {
            Some((f, _)) => Finding::error(
                "spoiled",
                format!("{n} is used after the call to {f}, which was free to change it."),
                "Any function may overwrite t0 to t6 and a0 to a7. Keep the value in an s register, or on the stack, across the call.".into(),
            ),
            None => Finding::error("not-set", format!("{n} is used here before anything has been put in it."), "Load it, or set it with li, first.".into()),
        };
        self.report(f, Meta::default());
    }

    pub(crate) fn lost(&mut self, pc: u32) -> Res<()> {
        let detail = "There are no instructions at that address. A function pointer was never set, or a return address was overwritten.";
        let message = if pc == 0 {
            "The program jumps to address 0.".to_string()
        } else {
            format!("The program jumps to {pc:#x}.")
        };
        Err(self.fatal(Finding::stop("jump", message, detail.into()), Meta::default()))
    }

    /// `ebreak`, or the end of an assembly program's code.
    pub(crate) fn breakpoint(&mut self) -> Res<()> {
        let inside = self.live_frames().next().map(|i| self.frames[i as usize].func);
        if let (true, Some(f)) = (self.pc == self.p.stop_at, inside) {
            let name = self.p.funcs[f].name.clone();
            return Err(self.fatal(
                Finding::stop(
                    "no-ret",
                    format!("{name} runs past its last line."),
                    "Nothing told it to go back to its caller. End the function with ret.".into(),
                ),
                Meta::default(),
            ));
        }
        Err(self.end_with(End::Exit { code: 0 }))
    }

    pub(crate) fn ran_into(&mut self, pc: u32) {
        let Some(name) = self.p.func_at(pc).map(|f| self.p.funcs[f].name.clone()) else { return };
        let detail = "The machine carries on with the next line until something stops it. End the part above with ret, or with li a7, 10 and ecall if it is the whole program.";
        self.report(
            Finding::error(
                "fell-into",
                format!("The code above runs straight on into {name}, without calling it."),
                detail.into(),
            ),
            Meta::default(),
        );
    }

    pub(crate) fn report_leaks(&mut self) {
        if !matches!(self.end, End::Exit { .. }) || self.p.lang != Lang::C || self.inputs.call.is_some() {
            return;
        }
        let mut lines: Vec<(u32, u32, u32)> = vec![];
        for b in self.blocks.iter().filter(|b| b.freed.is_none() && b.given.is_none()) {
            match lines.iter_mut().find(|l| l.0 == b.line) {
                Some(l) => {
                    l.1 += b.size;
                    l.2 += 1;
                }
                None => lines.push((b.line, b.size, 1)),
            }
        }
        for (line, bytes, n) in lines {
            let detail = "The system takes it back when the program ends, so nothing breaks here. A program that runs for days would slowly run out.";
            let what = if n == 1 { String::new() } else { format!(" in {n} blocks") };
            self.findings.push(Finding {
                level: Level::Note,
                line,
                step: self.now(),
                ..Finding::stop(
                    "leak",
                    format!("{}{what} from line {line} never freed.", count(bytes, "byte")),
                    detail.into(),
                )
            });
        }
    }

    // ---- names

    pub(crate) fn root(&self, o: Obj) -> Obj {
        match o {
            Obj::Part(i) => self.root(self.parts[i as usize].root),
            o => o,
        }
    }

    pub fn name_of(&self, o: Obj) -> String {
        match o {
            Obj::Nothing => "nothing".into(),
            Obj::Local { frame, var } => {
                let f = &self.p.funcs[self.frames[frame as usize].func];
                let n = &f.locals[var as usize].name;
                if n.is_empty() {
                    "a temporary value".into()
                } else if frame == self.top_frame() {
                    n.clone()
                } else {
                    format!("{n} in {}", f.name)
                }
            }
            Obj::Global(i) => self.p.globals[i as usize].name.clone(),
            Obj::Str(i) => {
                let (at, n) = self.p.strings[i as usize];
                format!(
                    "the text {:?}",
                    String::from_utf8_lossy(&(0..n - 1).map(|k| self.peek(at + k, 1) as u8).collect::<Vec<_>>())
                )
            }
            Obj::Block(i) => {
                let b = &self.blocks[i as usize];
                b.given.as_ref().map(|g| g.name.clone()).unwrap_or_else(|| {
                    // A line in a loop makes many blocks, so say which one.
                    let same = |b: &&crate::machine::Block| b.line == self.blocks[i as usize].line && b.given.is_none();
                    let total = self.blocks.iter().filter(same).count();
                    let before = self.blocks[..i as usize].iter().filter(same).count();
                    if total > 1 {
                        format!("the {} block from line {}", ordinal(before + 1), b.line)
                    } else {
                        format!("the block from line {}", b.line)
                    }
                })
            }
            Obj::Func(i) => self.p.funcs.get(i as usize).map_or("a function".into(), |f| f.name.clone()),
            Obj::Part(i) => self.p.narrow[self.parts[i as usize].name as usize].name.clone(),
        }
    }

    /// What is stored at an address, as the program would name it.
    pub fn whose(&self, at: u32) -> Option<String> {
        let top = self.top_frame();
        for i in self.live_frames() {
            let f = &self.frames[i as usize];
            let func = &self.p.funcs[f.func];
            for v in func.locals.iter().filter(|v| !v.hidden) {
                let lo = f.top.wrapping_add(v.off as u32);
                if at >= lo && at < lo + v.size {
                    let n = self.path(&v.ty, v.name.clone(), at - lo);
                    return Some(if i == top { n } else { format!("{n} in {}", func.name) });
                }
            }
            if self.p.lang == Lang::C && at < f.top && at >= f.top.wrapping_sub(8) {
                let what = if at >= f.top - 4 { "return address" } else { "saved frame pointer" };
                return Some(format!("the {what} of {}", func.name));
            }
        }
        if let Some(g) = self.p.globals.iter().find(|g| at >= g.addr && at < g.addr + g.size) {
            return Some(self.path(&g.ty, g.name.clone(), at - g.addr));
        }
        let b = self.blocks.iter().position(|b| b.freed.is_none() && at >= b.start && at < b.start + b.size)?;
        Some(self.name_of(Obj::Block(b as u32)))
    }

    /// `name[2].x` for the scalar at `off` bytes into a variable.
    pub fn path(&self, ty: &Ty, name: String, off: u32) -> String {
        match ty {
            Ty::Array(t, _) => {
                let s = t.size(&self.p.structs).max(1);
                self.path(t, format!("{name}[{}]", off / s), off % s)
            }
            Ty::Struct(i) => match self.p.structs[*i].fields.iter().rev().find(|f| f.off <= off) {
                Some(f) => self.path(&f.ty, f.of(&name), off - f.off),
                None => name,
            },
            _ => name,
        }
    }

    pub(crate) fn line_of_pc(&self, pc: u32) -> Option<u32> {
        let i = (pc.checked_sub(TEXT)? / 4) as usize;
        let p = self.p.meta.get(..=i)?.iter().rev().find(|m| m.point != 0)?.point as usize - 1;
        Some(self.p.points[p].span.line)
    }
}

pub fn ordinal(n: usize) -> String {
    const WORDS: [&str; 10] =
        ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];
    match (n, n % 10, n % 100) {
        (1..=10, ..) => WORDS[n - 1].into(),
        (_, 1, t) if t != 11 => format!("{n}st"),
        (_, 2, t) if t != 12 => format!("{n}nd"),
        (_, 3, t) if t != 13 => format!("{n}rd"),
        _ => format!("{n}th"),
    }
}

pub fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
