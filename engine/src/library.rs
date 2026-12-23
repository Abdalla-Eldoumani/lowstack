//! The C library and the assembler's system calls, run by the host. Each one touches memory
//! through the same checks as the program does.

use crate::findings::{count, Finding};
use crate::isa::{A0, A7, SP};
use crate::libc::{self, LIB};
use crate::machine::{End, Obj, Res, Run};
use crate::program::Meta;

const NO_BASE: u8 = 255;
/// `EOF`, and what several functions return for "none".
const MINUS_ONE: u32 = u32::MAX;

impl Run {
    /// Argument `i`: in a register up to a7, then on the stack.
    fn arg(&self, i: u8) -> (u32, u32) {
        if i < 8 {
            return (self.reg(A0 + i), self.reg_obj(A0 + i).pack());
        }
        let at = self.reg(SP).wrapping_add((i as u32 - 8) * 4);
        (self.peek(at, 4), self.peek_obj(at).pack())
    }

    pub(crate) fn system_call(&mut self) -> Res<()> {
        if let Some(f) = self.in_library {
            let i = libc::index(&self.p.funcs[f].name).expect("only library functions are entered this way");
            return self.library(LIB[i].name);
        }
        let n = self.reg(A7) as i32;
        let (a, obj) = self.arg(0);
        let text = match n {
            1 => (a as i32).to_string().into_bytes(),
            4 => self.text(a, obj, u32::MAX, "print string")?,
            11 => vec![a as u8],
            34 => format!("{a:#010x}").into_bytes(),
            35 => format!("{a:#034b}").into_bytes(),
            36 => a.to_string().into_bytes(),
            5 => {
                let v = self.scan_int(10)?.unwrap_or(0);
                self.set_reg(A0, v as u32, 0);
                return Ok(());
            }
            12 => {
                let c = self.next_input()?.map_or(MINUS_ONE, |c| c as u32);
                self.set_reg(A0, c, 0);
                return Ok(());
            }
            9 => {
                let line = self.line();
                let p = self.allocate(a, line, None);
                self.give_block(p);
                return Ok(());
            }
            10 => return Err(self.end_with(End::Exit { code: 0 })),
            17 | 93 => return Err(self.end_with(End::Exit { code: a as i32 })),
            30 => {
                let ms = (self.micros / 1000) as u32;
                self.set_reg(A0, ms, 0);
                return Ok(());
            }
            32 => {
                self.micros += a as u64 * 1000;
                return Ok(());
            }
            _ => {
                let detail = "The number goes in a7: 1 prints the int in a0, 4 prints the string a0 points to, 11 prints one character, 5 reads an int, 10 ends the program.";
                self.push_finding(Finding::stop(
                    "ecall",
                    format!("ecall number {n} does not exist here."),
                    detail.into(),
                ));
                return Err(self.end_with(End::Fault));
            }
        };
        self.print(&text)
    }

    fn library(&mut self, name: &str) -> Res<()> {
        let (a, ao) = self.arg(0);
        let (b, bo) = self.arg(1);
        let (c, _) = self.arg(2);
        let letter = |yes: bool| yes as u32;
        let ch = a as u8;
        let result = match name {
            "printf" => {
                let s = self.format(a, ao, 1, name)?;
                self.print(&s)?;
                s.len() as u32
            }
            "sprintf" => {
                let s = self.format(b, bo, 2, name)?;
                self.put_text(a, ao, &s, name)?;
                s.len() as u32
            }
            "snprintf" => {
                let (f, fo) = self.arg(2);
                let s = self.format(f, fo, 3, name)?;
                if b > 0 {
                    self.put_text(a, ao, &s[..s.len().min(b as usize - 1)], name)?;
                }
                s.len() as u32
            }
            "puts" => {
                let mut s = self.text(a, ao, u32::MAX, name)?;
                s.push(b'\n');
                self.print(&s)?;
                s.len() as u32
            }
            "putchar" => {
                self.print(&[ch])?;
                ch as u32
            }
            "getchar" => self.next_input()?.map_or(MINUS_ONE, |c| c as u32),
            "scanf" => self.scan(a, ao)?,
            "malloc" | "calloc" => {
                let size = if name == "calloc" { a.saturating_mul(b) } else { a };
                let line = self.line();
                let p = self.allocate(size, line, None);
                if name == "calloc" {
                    if let Some(i) = p {
                        let at = self.blocks[i as usize].start;
                        (0..size).for_each(|k| self.write(at + k, 1, 0, 0));
                    }
                }
                self.give_block(p);
                return Ok(());
            }
            "realloc" => return self.realloc(a, ao, b),
            "free" => {
                self.free(a);
                return Ok(());
            }
            "strdup" => {
                let s = self.text(a, ao, u32::MAX, name)?;
                let line = self.line();
                let p = self.allocate(s.len() as u32 + 1, line, None);
                if let Some(i) = p {
                    let at = self.blocks[i as usize].start;
                    self.put_text(at, Obj::Block(i).pack(), &s, name)?;
                }
                self.give_block(p);
                return Ok(());
            }
            "exit" => return Err(self.end_with(End::Exit { code: a as i32 })),
            "abs" => (a as i32).wrapping_abs() as u32,
            "atoi" => {
                let s = self.text(a, ao, u32::MAX, name)?;
                parse_int(&s, 10).map_or(0, |(v, _)| v as u32)
            }
            "rand" => {
                // The generator printed in the C standard.
                self.seed = self.seed.wrapping_mul(1103515245).wrapping_add(12345);
                self.stir();
                self.seed / 65536 % 32768
            }
            "srand" => {
                self.seed = a;
                self.stir();
                return Ok(());
            }
            "strlen" => self.text(a, ao, u32::MAX, name)?.len() as u32,
            "strcpy" | "strncpy" | "strcat" | "strncat" => {
                let limit = if name.contains('n') { c } else { u32::MAX };
                let mut s = self.text(b, bo, limit, name)?;
                if name.ends_with("cat") {
                    let old = self.text(a, ao, u32::MAX, name)?.len() as u32;
                    self.put_text(a + old, ao, &s, name)?;
                } else if name == "strncpy" {
                    // Fills up with zeros, and leaves the zero out when there is no room for it.
                    s.resize(c as usize, 0);
                    self.put(a, ao, &s, name)?;
                } else {
                    self.put_text(a, ao, &s, name)?;
                }
                return Ok(());
            }
            "strcmp" | "strncmp" => {
                let limit = if name == "strncmp" { c } else { u32::MAX };
                let (x, y) = (self.text(a, ao, limit, name)?, self.text(b, bo, limit, name)?);
                let at = |s: &[u8], i: usize| s.get(i).copied().unwrap_or(0) as i32;
                let i = (0..x.len().max(y.len())).find(|i| at(&x, *i) != at(&y, *i)).unwrap_or(x.len());
                (at(&x, i) - at(&y, i)) as u32
            }
            "strchr" => {
                let mut s = self.text(a, ao, u32::MAX, name)?;
                s.push(0);
                match s.iter().position(|x| *x == b as u8) {
                    Some(i) => {
                        self.set_reg(A0, a + i as u32, ao);
                        return Ok(());
                    }
                    None => 0,
                }
            }
            "memcpy" | "memmove" => {
                if name == "memcpy" && c > 0 && a != b && a.abs_diff(b) < c {
                    self.push_finding(Finding::overlap());
                }
                self.range(b, bo, c, false, name)?;
                self.range(a, ao, c, true, name)?;
                self.move_bytes(a, b, c);
                return Ok(());
            }
            "memset" => {
                self.range(a, ao, c, true, name)?;
                (0..c).for_each(|k| self.write(a + k, 1, b, 0));
                return Ok(());
            }
            "memcmp" => {
                self.range(a, ao, c, false, name)?;
                self.range(b, bo, c, false, name)?;
                let byte = |r: &Run, at: u32| r.peek(at, 1) as i32;
                let i = (0..c).find(|k| byte(self, a + k) != byte(self, b + k));
                i.map_or(0, |k| (byte(self, a + k) - byte(self, b + k)) as u32)
            }
            "isdigit" => letter(ch.is_ascii_digit()),
            "isalpha" => letter(ch.is_ascii_alphabetic()),
            "isalnum" => letter(ch.is_ascii_alphanumeric()),
            "isspace" => letter(ch.is_ascii_whitespace() || ch == 11),
            "isupper" => letter(ch.is_ascii_uppercase()),
            "islower" => letter(ch.is_ascii_lowercase()),
            "toupper" => ch.to_ascii_uppercase() as u32,
            "tolower" => ch.to_ascii_lowercase() as u32,
            "assert" => {
                if a == 0 {
                    let text = self.p.text(self.span_at(self.now() as usize)).to_string();
                    self.push_finding(Finding::stop("assert", format!("{text} is false, so the program stops."), "An assert states something that must be true at that point. Work back from here to where it stopped being true.".into()));
                    return Err(self.end_with(End::Fault));
                }
                return Ok(());
            }
            "sleep_ms" => {
                self.micros += a as u64 * 1000;
                self.board = true;
                return Ok(());
            }
            _ => unreachable!("every library function is handled"),
        };
        self.set_reg(A0, result, 0);
        self.flow.forget(A0);
        Ok(())
    }

    // ---- memory, through the checks

    fn byte(&mut self, at: u32, obj: u32) -> Res<u8> {
        self.check(at, 1, false, obj, NO_BASE, Meta::default())?;
        Ok(self.peek(at, 1) as u8)
    }

    /// Reads a string up to its zero byte, or `max` bytes.
    fn text(&mut self, at: u32, obj: u32, max: u32, who: &str) -> Res<Vec<u8>> {
        let mut s = Vec::new();
        let bounds = self.extent(Obj::unpack(obj)).filter(|_| self.alive(Obj::unpack(obj), u32::MAX as usize));
        while (s.len() as u32) < max.min(0x10000) {
            let p = at.wrapping_add(s.len() as u32);
            let c = match bounds {
                Some((lo, n)) if p >= lo + n && p > at => {
                    if self.limits.believes == "stays-inside" {
                        break;
                    }
                    if p == lo + n {
                        let name = self.name_of(Obj::unpack(obj));
                        let detail = format!("A string ends at its first zero byte, and there is none in the {} of {name}. Leave room for one more and store '\\0' in it.", count(n, "byte"));
                        self.push_finding(Finding::past_text(
                            format!("{who} reads past the end of {name}, still looking for the end of the string."),
                            detail,
                            (p, 1),
                        ));
                    }
                    self.byte(p, 0)?
                }
                _ => self.byte(p, obj)?,
            };
            if c == 0 {
                break;
            }
            s.push(c);
        }
        Ok(s)
    }

    /// Checks a whole range at once, so the message can talk about all of it.
    fn range(&mut self, at: u32, obj: u32, n: u32, write: bool, who: &str) -> Res<()> {
        if n == 0 {
            return Ok(());
        }
        let o = Obj::unpack(obj);
        let inside = self.extent(o).filter(|_| self.alive(o, u32::MAX as usize));
        let mut checked = obj;
        if let Some((lo, size)) = inside {
            if at >= lo && at.wrapping_add(n) > lo + size {
                let room = lo + size - at.min(lo + size);
                let name = self.name_of(o);
                let first = lo + size;
                let does = if write { "writes" } else { "reads" };
                let place = if at == lo { name.clone() } else { format!("what is left of {name}") };
                let into = if write { "into" } else { "from" };
                let detail = match self.whose(first) {
                    Some(w) if write => format!("The rest lands in {w}, which changes although this line never mentions it."),
                    Some(w) => format!("The rest comes out of {w}."),
                    None if write => "Nothing with a name is stored right after it, so nothing looks wrong yet. In another program, something would be.".into(),
                    None => "The rest is whatever happens to be lying there.".into(),
                };
                self.push_finding(Finding::past_text(
                    format!("{who} {does} {} {into} {place}, which has room for {room}.", count(n, "byte")),
                    detail,
                    (first, at + n - first),
                ));
                checked = 0;
            }
        }
        // Past the end the object no longer vouches for the bytes, but the memory must exist.
        self.check_each(at, n, write, checked, inside.map(|(lo, size)| lo + size))
    }

    fn check_each(&mut self, at: u32, n: u32, write: bool, obj: u32, end: Option<u32>) -> Res<()> {
        let mut said = self.findings.len();
        for k in 0..n {
            let p = at.wrapping_add(k);
            if obj == 0 && end.is_some() {
                self.check(p, 1, write, 0, SP, Meta { copy: true, ..Meta::default() })?;
            } else {
                self.check(p, 1, write, obj, NO_BASE, Meta { copy: !write, ..Meta::default() })?;
            }
            // One report for the range is enough.
            if self.findings.len() > said {
                said = usize::MAX;
            }
        }
        Ok(())
    }

    fn put(&mut self, at: u32, obj: u32, s: &[u8], who: &str) -> Res<()> {
        let said = self.findings.len();
        self.range(at, obj, s.len() as u32, true, who)?;
        let mut room = u32::MAX;
        if self.limits.believes == "only-what-it-names" && self.findings.len() > said {
            self.findings.truncate(said);
            room = self.extent(Obj::unpack(obj)).map_or(0, |(lo, n)| lo + n);
        }
        for (k, c) in s.iter().enumerate().filter(|(k, _)| at + (*k as u32) < room) {
            self.write(at + k as u32, 1, *c as u32, 0);
        }
        Ok(())
    }
    fn put_text(&mut self, at: u32, obj: u32, s: &[u8], who: &str) -> Res<()> {
        let mut s = s.to_vec();
        s.push(0);
        self.put(at, obj, &s, who)
    }

    /// Moves bytes along with what is known about them: which are set, and which are pointers.
    fn move_bytes(&mut self, to: u32, from: u32, n: u32) {
        let whole = to.is_multiple_of(4) && from.is_multiple_of(4);
        let step = if whole { 4 } else { 1 };
        let mut at: Vec<(u32, u32)> = vec![];
        let mut k = 0;
        while k < n {
            let size = if n - k >= step { step } else { 1 };
            at.push((k, size));
            k += size;
        }
        if to > from {
            at.reverse();
        }
        for (k, size) in at {
            let v = self.peek(from + k, size);
            let obj = if size == 4 { self.peek_obj(from + k).pack() } else { 0 };
            let unset: Vec<u32> = (0..size).filter(|b| !self.is_set(from + k + b, 1)).collect();
            self.write(to + k, size, v, obj);
            for b in unset {
                self.set_bits(to + k + b, 1, false);
            }
        }
    }

    // ---- the heap

    fn give_block(&mut self, p: Option<u32>) {
        match p {
            Some(i) => self.set_reg(A0, self.blocks[i as usize].start, Obj::Block(i).pack()),
            None => {
                self.push_finding(Finding::note(
                    "no-room",
                    "There is no memory left, so this gives back NULL.".into(),
                    "The heap here is 12 KB. Free what you no longer need, and always check for NULL.".into(),
                ));
                self.set_reg(A0, 0, 0);
            }
        }
    }

    fn free(&mut self, at: u32) -> bool {
        if at == 0 {
            return true;
        }
        let line = self.line();
        let found = self.blocks.iter().rposition(|b| b.start == at);
        match found {
            Some(i) if self.blocks[i].freed.is_none() && self.blocks[i].given.is_none() => {
                let now = self.now();
                self.blocks[i].freed = Some(now);
                self.blocks[i].freed_line = line;
                self.stir();
                return true;
            }
            Some(i) if self.blocks[i].freed.is_some() => {
                let was = self.blocks[i].freed_line;
                self.push_finding(Finding::twice(was));
            }
            _ => {
                let what = match self.whose(at) {
                    Some(w) if w.starts_with("the block") => format!("This address is inside {w}, not at its start."),
                    Some(w) => format!("This is the address of {w}, which malloc knows nothing about."),
                    None => "malloc never gave out this address.".into(),
                };
                self.push_finding(Finding::bad_free(what));
            }
        }
        false
    }

    fn realloc(&mut self, at: u32, obj: u32, size: u32) -> Res<()> {
        let line = self.line();
        let old = self.blocks.iter().rposition(|b| b.start == at && b.freed.is_none());
        if at != 0 && old.is_none() {
            self.free(at);
            self.set_reg(A0, 0, 0);
            return Ok(());
        }
        let _ = obj;
        let p = self.allocate(size, line, None);
        if let (Some(i), Some(o)) = (p, old) {
            let n = self.blocks[o].size.min(size);
            let to = self.blocks[i as usize].start;
            self.move_bytes(to, at, n);
            self.free(at);
        }
        self.give_block(p);
        Ok(())
    }

    // ---- input

    fn next_input(&mut self) -> Res<Option<u8>> {
        self.stir();
        match self.inputs.stdin.as_bytes().get(self.input_at).copied() {
            Some(c) => {
                self.input_at += 1;
                Ok(Some(c))
            }
            None if self.inputs.wait => Err(self.end_with(End::Input)),
            None => Ok(None),
        }
    }
    fn skip_spaces(&mut self) -> Res<bool> {
        loop {
            match self.next_input()? {
                Some(c) if c.is_ascii_whitespace() => {}
                Some(_) => {
                    self.input_at -= 1;
                    return Ok(true);
                }
                None => return Ok(false),
            }
        }
    }
    fn scan_int(&mut self, radix: u32) -> Res<Option<i32>> {
        if !self.skip_spaces()? {
            return Ok(None);
        }
        let rest = &self.inputs.stdin.as_bytes()[self.input_at..];
        Ok(parse_int(rest, radix).map(|(v, n)| {
            self.input_at += n;
            v
        }))
    }

    fn scan(&mut self, at: u32, obj: u32) -> Res<u32> {
        let f = self.text(at, obj, u32::MAX, "scanf")?;
        let (mut i, mut arg, mut done) = (0, 1u8, 0u32);
        while i < f.len() {
            let c = f[i];
            i += 1;
            if c.is_ascii_whitespace() {
                // Trailing space in the format would wait for input that may never come.
                if i < f.len() {
                    self.skip_spaces()?;
                }
                continue;
            }
            if c != b'%' {
                if !self.skip_spaces()? {
                    break;
                }
                if self.next_input()? != Some(c) {
                    self.input_at -= 1;
                    break;
                }
                continue;
            }
            let mut width = 0;
            while i < f.len() && (f[i].is_ascii_digit() || matches!(f[i], b'l' | b'h')) {
                if f[i].is_ascii_digit() {
                    width = width * 10 + (f[i] - b'0') as u32;
                }
                i += 1;
            }
            let Some(&conv) = f.get(i) else { break };
            i += 1;
            let (to, to_obj) = self.arg(arg);
            arg += 1;
            match conv {
                b'c' => {
                    let Some(c) = self.next_input()? else { return Ok(if done == 0 { MINUS_ONE } else { done }) };
                    self.put(to, to_obj, &[c], "scanf")?;
                }
                b's' => {
                    if !self.skip_spaces()? {
                        return Ok(if done == 0 { MINUS_ONE } else { done });
                    }
                    let mut s = Vec::new();
                    while width == 0 || (s.len() as u32) < width {
                        match self.inputs.stdin.as_bytes().get(self.input_at) {
                            Some(c) if !c.is_ascii_whitespace() => s.push(*c),
                            _ => break,
                        }
                        self.input_at += 1;
                    }
                    self.put_text(to, to_obj, &s, "scanf")?;
                }
                _ => {
                    let before = self.input_at;
                    let v = self.scan_int(if conv == b'x' { 16 } else { 10 })?;
                    let Some(v) = v else {
                        let empty = self.inputs.stdin.len() <= self.input_at.max(before);
                        return Ok(if done == 0 && empty { MINUS_ONE } else { done });
                    };
                    self.check(to, 4, true, to_obj, NO_BASE, Meta::default())?;
                    self.write(to, 4, v as u32, 0);
                }
            }
            done += 1;
        }
        Ok(done)
    }

    // ---- printf

    fn format(&mut self, at: u32, obj: u32, first: u8, who: &str) -> Res<Vec<u8>> {
        let f = self.text(at, obj, u32::MAX, who)?;
        let mut out = Vec::new();
        let (mut i, mut arg) = (0, first);
        while i < f.len() {
            if f[i] != b'%' {
                out.push(f[i]);
                i += 1;
                continue;
            }
            i += 1;
            let (mut left, mut plus, mut space, mut alt, mut zero) = (false, false, false, false, false);
            while let Some(c) = f.get(i) {
                match c {
                    b'-' => left = true,
                    b'+' => plus = true,
                    b' ' => space = true,
                    b'#' => alt = true,
                    b'0' => zero = true,
                    _ => break,
                }
                i += 1;
            }
            let mut next = |r: &Run| {
                arg = arg.saturating_add(1);
                r.arg(arg - 1)
            };
            let mut number = |r: &Run, i: &mut usize| {
                if f.get(*i) == Some(&b'*') {
                    *i += 1;
                    return Some(next(r).0 as i32);
                }
                let from = *i;
                while f.get(*i).is_some_and(|c| c.is_ascii_digit()) {
                    *i += 1;
                }
                std::str::from_utf8(&f[from..*i]).ok()?.parse().ok()
            };
            let mut width = number(self, &mut i).unwrap_or(0);
            if width < 0 {
                left = true;
                width = -width;
            }
            let mut precision = None;
            if f.get(i) == Some(&b'.') {
                i += 1;
                // A negative one counts as none at all.
                precision = usize::try_from(number(self, &mut i).unwrap_or(0)).ok();
            }
            let mut short = 0;
            while matches!(f.get(i), Some(b'l' | b'h' | b'z')) {
                short += (f[i] == b'h') as u32;
                i += 1;
            }
            let Some(&conv) = f.get(i) else { break };
            i += 1;
            if conv == b'%' {
                out.push(b'%');
                continue;
            }
            let (v, vo) = next(self);
            let narrow = |v: u32| match short {
                1 => (v as i16 as u32, v as u16 as u32),
                2 => (v as i8 as u32, v as u8 as u32),
                _ => (v, v),
            };
            let (sign, mut digits) = match conv {
                b'd' | b'i' => {
                    let v = narrow(v).0 as i32;
                    let sign = if v < 0 {
                        "-"
                    } else if plus {
                        "+"
                    } else if space {
                        " "
                    } else {
                        ""
                    };
                    (sign, v.unsigned_abs().to_string().into_bytes())
                }
                b'u' => ("", narrow(v).1.to_string().into_bytes()),
                b'x' => (if alt && v != 0 { "0x" } else { "" }, format!("{:x}", narrow(v).1).into_bytes()),
                b'X' => (if alt && v != 0 { "0X" } else { "" }, format!("{:X}", narrow(v).1).into_bytes()),
                b'o' => (if alt && v != 0 { "0" } else { "" }, format!("{:o}", narrow(v).1).into_bytes()),
                b'p' if v == 0 => ("", b"(nil)".to_vec()),
                b'p' => ("0x", format!("{v:x}").into_bytes()),
                b'c' => ("", vec![v as u8]),
                b's' if v == 0 => ("", b"(null)".to_vec()),
                b's' => ("", self.text(v, vo, precision.map_or(u32::MAX, |p| p as u32), who)?),
                _ => ("", vec![b'%', conv]),
            };
            let is_number = matches!(conv, b'd' | b'i' | b'u' | b'x' | b'X' | b'o');
            if let (true, Some(p)) = (is_number, precision) {
                while digits.len() < p {
                    digits.insert(0, b'0');
                }
                if p == 0 && v == 0 {
                    digits.clear();
                }
            }
            let mut pad = (width as usize).saturating_sub(sign.len() + digits.len());
            if left {
                out.extend_from_slice(sign.as_bytes());
                out.extend_from_slice(&digits);
                out.resize(out.len() + pad, b' ');
                continue;
            }
            if zero && is_number && precision.is_none() {
                digits.splice(0..0, std::iter::repeat_n(b'0', pad));
                pad = 0;
            }
            out.resize(out.len() + pad, b' ');
            out.extend_from_slice(sign.as_bytes());
            out.extend_from_slice(&digits);
        }
        Ok(out)
    }
}

/// The number at the start of `s`, and how many characters it takes.
fn parse_int(s: &[u8], radix: u32) -> Option<(i32, usize)> {
    let mut i = s.iter().take_while(|c| c.is_ascii_whitespace()).count();
    let neg = s.get(i) == Some(&b'-');
    if neg || s.get(i) == Some(&b'+') {
        i += 1;
    }
    if radix == 16 && s[i.min(s.len())..].starts_with(b"0x") {
        i += 2;
    }
    let from = i;
    let mut v = 0i64;
    while let Some(d) = s.get(i).and_then(|c| (*c as char).to_digit(radix)) {
        v = v.saturating_mul(radix as i64).saturating_add(d as i64);
        i += 1;
    }
    (i > from).then_some((if neg { -v } else { v } as i32, i))
}
