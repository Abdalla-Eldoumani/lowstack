//! The C library and the assembler's system calls, run by the host. Each one touches memory
//! through the same checks as the program does.

use crate::findings::{count, Finding};
use crate::float::show_real;
use crate::isa::{A0, A7, F, FA0, RA, SP};
use crate::libc::{self, LIB};
use crate::machine::{End, Obj, Res, Run};
use crate::program::{Meta, PointKind};

const NO_BASE: u8 = 255;
/// `EOF`, and what several functions return for "none".
const MINUS_ONE: u32 = u32::MAX;
/// What `time` says when a program begins: 15 January 2027. The same every time, so that a run can
/// be repeated.
const BEGAN: u32 = 1_800_000_000;

/// A few bytes of memory on their way somewhere else, with what is known about them.
struct Lifted {
    at: u32,
    size: u32,
    value: u32,
    obj: u32,
    unset: u32,
}

impl Run {
    /// Number `i` among the arguments with a fraction, for the functions that name them.
    fn real_arg(&self, i: u8) -> f64 {
        self.real(FA0 + i).0
    }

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
        // The code that ends a program after main always uses a7.
        let first = (self.p.asks_in_a0 && self.came_from < self.p.stop_at) as u8;
        let n = self.reg(if first == 1 { A0 } else { A7 }) as i32;
        let (a, obj) = self.arg(first);
        let text = match n {
            1 => (a as i32).to_string().into_bytes(),
            2 | 3 => {
                let v = self.freg(FA0);
                let v = if n == 2 { f32::from_bits(v as u32) as f64 } else { f64::from_bits(v) };
                show_real(v, n == 2).into_bytes()
            }
            6 | 7 => {
                self.skip_spaces()?;
                let (v, used) = parse_real(&self.inputs.stdin.as_bytes()[self.input_at..], n == 6).unwrap_or((0.0, 0));
                self.input_at += used;
                self.set_real(FA0, v, n == 6);
                return Ok(());
            }
            4 => self.text(a, obj, u32::MAX, "print string")?,
            11 => vec![a as u8],
            34 => format!("{a:#010x}").into_bytes(),
            35 => format!("{a:#034b}").into_bytes(),
            36 => a.to_string().into_bytes(),
            5 => {
                self.skip_spaces()?;
                let (v, n) = parse_int(&self.inputs.stdin.as_bytes()[self.input_at..], 10).unwrap_or((0, 0));
                self.input_at += n;
                self.set_reg(A0, v as u32, 0);
                return Ok(());
            }
            12 => {
                let c = self.next_input()?.map_or(MINUS_ONE, |c| c as u32);
                self.set_reg(A0, c, 0);
                return Ok(());
            }
            8 => {
                let s = self.typed_line(self.arg(first + 1).0)?;
                return self.put_text(a, obj, &s, "read string");
            }
            // The two that Linux has, for a file that is always the terminal.
            63 | 64 => {
                let ((at, obj), (most, _)) = (self.arg(first + 1), self.arg(first + 2));
                let s = if n == 64 {
                    (0..most.min(0x10000)).map(|i| self.byte(at + i, obj)).collect::<Res<Vec<u8>>>()?
                } else {
                    self.typed_line(most.min(0x10000) + 1)?
                };
                self.set_reg(A0, s.len() as u32, 0);
                return if n == 64 { self.print(&s) } else { self.put(at, obj, &s, "read") };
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
            "fprintf" => {
                self.stream(a, false, name)?;
                let s = self.format(b, bo, 2, name)?;
                self.print(&s)?;
                s.len() as u32
            }
            "fwrite" => {
                self.stream(self.arg(3).0, false, name)?;
                let s =
                    (0..b.saturating_mul(c).min(0x10000)).map(|i| self.byte(a + i, ao)).collect::<Res<Vec<u8>>>()?;
                self.print(&s)?;
                c
            }
            "fputs" => {
                self.stream(b, false, name)?;
                let s = self.text(a, ao, u32::MAX, name)?;
                self.print(&s)?;
                s.len() as u32
            }
            "fputc" | "putc" => {
                self.stream(b, false, name)?;
                self.print(&[ch])?;
                ch as u32
            }
            "fflush" => 0,
            "perror" => {
                let mut s = self.text(a, ao, u32::MAX, name)?;
                s.extend_from_slice(format!(": {}\n", libc::error_words(self.errno())).as_bytes());
                return self.print(&s);
            }
            "getchar" => self.next_input()?.map_or(MINUS_ONE, |c| c as u32),
            "fgetc" | "getc" => {
                self.stream(a, true, name)?;
                self.next_input()?.map_or(MINUS_ONE, |c| c as u32)
            }
            "fgets" => {
                self.stream(c, true, name)?;
                let s = self.typed_line(b)?;
                if !s.is_empty() {
                    return self.put_text(a, ao, &s, name);
                }
                0
            }
            "feof" => {
                self.stream(a, true, name)?;
                letter(self.dry)
            }
            "scanf" => self.scan(a, ao, 1, name)?,
            "fscanf" => {
                self.stream(a, true, name)?;
                self.scan(b, bo, 2, name)?
            }
            "sscanf" => {
                // The text stands in for what somebody types.
                let text = String::from_utf8_lossy(&self.text(a, ao, u32::MAX, name)?).into_owned();
                let kept = (std::mem::replace(&mut self.inputs.stdin, text), self.input_at, self.inputs.wait, self.dry);
                (self.input_at, self.inputs.wait) = (0, false);
                let n = self.scan(b, bo, 2, name);
                (self.inputs.stdin, self.input_at, self.inputs.wait, self.dry) = kept;
                n?
            }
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
            "strerror" => {
                let words = libc::error_words(a).as_bytes();
                let holds = |(at, n): &(u32, u32)| {
                    *n as usize == words.len() + 1
                        && words.iter().zip(*at..).all(|(c, at)| self.peek(at, 1) == *c as u32)
                };
                let i = self.p.strings.iter().position(holds).expect("the parser stores these texts");
                self.set_reg(A0, self.p.strings[i].0, Obj::Str(i as u32).pack());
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
            "abort" => return Err(self.end_with(End::Exit { code: 134 })),
            "abs" | "labs" => (a as i32).wrapping_abs() as u32,
            "atoi" | "atol" => {
                let s = self.text(a, ao, u32::MAX, name)?;
                parse_int(&s, 10).map_or(0, |(v, _)| v as u32)
            }
            "strtol" | "strtoul" => {
                let s = self.text(a, ao, u32::MAX, name)?;
                let (v, n) = parse_int(&s, c).unwrap_or((0, 0));
                if b != 0 {
                    self.check(b, 4, true, bo, NO_BASE, Meta::default())?;
                    self.write(b, 4, a + n as u32, ao);
                }
                let most = if name == "strtol" { i32::MAX as i64 } else { u32::MAX as i64 };
                let fits = v.clamp(i32::MIN as i64, most);
                if fits != v {
                    self.fail(libc::ERANGE);
                }
                fits as u32
            }
            "atof" | "strtod" => {
                let s = self.text(a, ao, u32::MAX, name)?;
                let (v, n) = parse_real(&s, false).unwrap_or((0.0, 0));
                if name == "strtod" && b != 0 {
                    self.check(b, 4, true, bo, NO_BASE, Meta::default())?;
                    self.write(b, 4, a + n as u32, ao);
                }
                self.set_real(FA0, v, false);
                self.flow.forget(F + FA0);
                return Ok(());
            }
            "difftime" => {
                self.set_real(FA0, a as i32 as f64 - b as i32 as f64, false);
                return Ok(());
            }
            "isnan" => letter(self.real_arg(0).is_nan()),
            "isinf" => letter(self.real_arg(0).is_infinite()),
            "qsort" => return self.sort(),
            "bsearch" => return self.find_in_order(),
            "time" => {
                let now = BEGAN + (self.micros / 1_000_000) as u32;
                self.clock_read = true;
                if a != 0 {
                    self.check(a, 4, true, ao, NO_BASE, Meta::default())?;
                    self.write(a, 4, now, 0);
                }
                now
            }
            "clock" => {
                self.clock_read = true;
                self.micros as u32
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
            "strchr" | "strrchr" | "strstr" | "strpbrk" => {
                let mut s = self.text(a, ao, u32::MAX, name)?;
                let hit = match name {
                    "strstr" => {
                        let w = self.text(b, bo, u32::MAX, name)?;
                        (0..=s.len()).find(|i| s[*i..].starts_with(&w))
                    }
                    "strpbrk" => {
                        let any = self.text(b, bo, u32::MAX, name)?;
                        s.iter().position(|x| any.contains(x))
                    }
                    _ => {
                        s.push(0);
                        let same = |x: &u8| *x == b as u8;
                        if name == "strchr" {
                            s.iter().position(same)
                        } else {
                            s.iter().rposition(same)
                        }
                    }
                };
                return self.give_place(hit.map(|i| (a + i as u32, ao)));
            }
            "strspn" | "strcspn" => {
                let s = self.text(a, ao, u32::MAX, name)?;
                let set = self.text(b, bo, u32::MAX, name)?;
                s.iter().take_while(|x| set.contains(x) == (name == "strspn")).count() as u32
            }
            "strtok" => {
                let (at, obj) = if a == 0 { self.rest } else { (a, ao) };
                let any = self.text(b, bo, u32::MAX, name)?;
                let s = if at == 0 { vec![] } else { self.text(at, obj, u32::MAX, name)? };
                let Some(from) = s.iter().position(|c| !any.contains(c)) else {
                    self.rest = (0, 0);
                    return self.give_place(None);
                };
                let to = s[from..].iter().position(|c| any.contains(c)).map(|n| from + n);
                if let Some(to) = to {
                    self.put(at + to as u32, obj, &[0], name)?;
                }
                self.rest = to.map_or((0, 0), |to| (at + to as u32 + 1, obj));
                return self.give_place(Some((at + from as u32, obj)));
            }
            "memchr" => {
                self.range(a, ao, c, false, name)?;
                let hit = (0..c).find(|k| self.peek(a + k, 1) == b & 255);
                return self.give_place(hit.map(|k| (a + k, ao)));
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
            "isxdigit" => letter(ch.is_ascii_hexdigit()),
            "ispunct" => letter(ch.is_ascii_punctuation()),
            "isprint" => letter(ch.is_ascii_graphic() || ch == b' '),
            "isgraph" => letter(ch.is_ascii_graphic()),
            "iscntrl" => letter(ch.is_ascii_control()),
            "isblank" => letter(ch == b' ' || ch == b'\t'),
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
            _ => {
                self.maths(name);
                return Ok(());
            }
        };
        self.set_reg(A0, result, 0);
        self.flow.forget(A0);
        Ok(())
    }

    fn maths(&mut self, name: &str) {
        let single = name.ends_with('f');
        let (x, y) = (self.real_arg(0), self.real_arg(1));
        let base = if single { name.trim_end_matches('f') } else { name };
        let v = match base {
            "sqrt" => libm::sqrt(x),
            "fabs" => x.abs(),
            "floor" => libm::floor(x),
            "ceil" => libm::ceil(x),
            "round" => libm::round(x),
            "trunc" => libm::trunc(x),
            "sin" => libm::sin(x),
            "cos" => libm::cos(x),
            "tan" => libm::tan(x),
            "asin" => libm::asin(x),
            "acos" => libm::acos(x),
            "atan" => libm::atan(x),
            "sinh" => libm::sinh(x),
            "cosh" => libm::cosh(x),
            "tanh" => libm::tanh(x),
            "exp" => libm::exp(x),
            "log" => libm::log(x),
            "log10" => libm::log10(x),
            "log2" => libm::log2(x),
            "cbrt" => libm::cbrt(x),
            "pow" => libm::pow(x, y),
            "fmod" => libm::fmod(x, y),
            "atan2" => libm::atan2(x, y),
            "hypot" => libm::hypot(x, y),
            "fmin" => libm::fmin(x, y),
            "fmax" => libm::fmax(x, y),
            _ => unreachable!("every library function is handled"),
        };
        let two = libc::index(name).is_some_and(|i| LIB[i].sig.len() == 3);
        if v.is_infinite() && x.is_finite() && !(two && y.is_infinite()) {
            self.fail(libc::ERANGE);
        }
        if v.is_nan() && !x.is_nan() && !(two && y.is_nan()) {
            self.fail(libc::EDOM);
            let given =
                if two { format!("{}, {}", show_real(x, single), show_real(y, single)) } else { show_real(x, single) };
            self.push_finding(Finding::error(
                "no-answer",
                format!("{name}({given}) has no answer, so this gives nan."),
                "nan means \"not a number\", and whatever is worked out with it is nan too. Check the value before the call.".into(),
            ));
        }
        self.set_real(FA0, v, single);
        self.flow.blend(F + FA0, if two { F + FA0 + 1 } else { 0 });
    }

    // ---- memory, through the checks

    /// The library is not made of instructions here, so each byte it touches counts as one.
    fn charge(&mut self, bytes: u32) {
        self.time += bytes as u64;
        self.micros += bytes as u64;
    }

    fn byte(&mut self, at: u32, obj: u32) -> Res<u8> {
        self.charge(1);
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
        self.charge(n);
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
        let lifted = self.lift(from, n, to.is_multiple_of(4) && from.is_multiple_of(4));
        self.put_down(to, lifted);
    }

    fn lift(&self, from: u32, n: u32, whole: bool) -> Vec<Lifted> {
        let mut out = vec![];
        let mut at = 0;
        while at < n {
            let size = if whole && n - at >= 4 { 4 } else { 1 };
            let unset = (0..size).filter(|b| !self.is_set(from + at + b, 1)).fold(0, |m, b| m | 1 << b);
            let obj = if size == 4 { self.peek_obj(from + at).pack() } else { 0 };
            out.push(Lifted { at, size, value: self.peek(from + at, size), obj, unset });
            at += size;
        }
        out
    }

    fn put_down(&mut self, to: u32, bytes: Vec<Lifted>) {
        for Lifted { at, size, value, obj, unset } in bytes {
            self.write(to + at, size, value, obj);
            for b in (0..size).filter(|b| unset >> b & 1 == 1) {
                self.set_bits(to + at + b, 1, false);
            }
        }
    }

    // ---- functions that call back

    /// Calls a function of the program with two pointers, from inside a library function.
    fn compare(&mut self, f: u32, a: (u32, u32), b: (u32, u32), again: Option<u32>) -> Res<i32> {
        let (back, ra, me, depth) = (self.pc, self.reg(RA), self.in_library.take(), self.frames_live());
        self.set_reg(A0, a.0, a.1);
        self.set_reg(A0 + 1, b.0, b.1);
        self.set_reg(RA, back, 0);
        self.pc = f;
        self.arrive(f, back);
        while self.pc != back || self.frames_live() > depth {
            self.instruction()?;
        }
        let answer = self.reg(A0) as i32;
        self.set_reg(RA, ra, 0);
        self.in_library = me;
        // What happens next is the work of the line with the call.
        if let Some(p) = again {
            self.begin_step(p, back, self.top_frame());
        }
        Ok(answer)
    }

    /// The point to go back to after each call of the function that a line hands to the library.
    fn again(&self) -> Option<u32> {
        let here = self.steps.last()?.point as usize;
        let parent = self.p.points.get(here)?.parent;
        let mine = |q: &crate::program::Point| q.kind == PointKind::Resume && q.parent == parent;
        self.p.points.iter().position(mine).map(|i| i as u32)
    }

    /// `qsort`: takes each item in turn and slides it back to its place among those before it, so
    /// items that compare equal stay in order.
    fn sort(&mut self) -> Res<()> {
        let ((base, obj), (n, _), (size, _), (f, _)) = (self.arg(0), self.arg(1), self.arg(2), self.arg(3));
        self.range(base, obj, n.saturating_mul(size), true, "qsort")?;
        let again = self.again();
        let whole = base.is_multiple_of(4) && size.is_multiple_of(4);
        for i in 1..n {
            let item = base + i * size;
            let (mut lo, mut hi) = (0, i);
            while lo < hi {
                let mid = (lo + hi) / 2;
                if self.compare(f, (base + mid * size, obj), (item, obj), again)? > 0 {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
            if lo < i {
                let to = base + lo * size;
                let (held, row) = (self.lift(item, size, whole), self.lift(to, (i - lo) * size, whole));
                self.put_down(to + size, row);
                self.put_down(to, held);
            }
        }
        Ok(())
    }

    fn find_in_order(&mut self) -> Res<()> {
        let (key, (base, obj), (n, _), (size, _)) = (self.arg(0), self.arg(1), self.arg(2), self.arg(3));
        let (f, _) = self.arg(4);
        self.range(base, obj, n.saturating_mul(size), false, "bsearch")?;
        let again = self.again();
        let (mut lo, mut hi) = (0, n);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let at = base + mid * size;
            match self.compare(f, key, (at, obj), again)? {
                0 => return self.give_place(Some((at, obj))),
                c if c < 0 => hi = mid,
                _ => lo = mid + 1,
            }
        }
        self.give_place(None)
    }

    /// Returns a pointer into something that exists, or NULL.
    fn give_place(&mut self, at: Option<(u32, u32)>) -> Res<()> {
        let (at, obj) = at.unwrap_or((0, 0));
        self.set_reg(A0, at, obj);
        Ok(())
    }

    // ---- the heap

    fn give_block(&mut self, p: Option<u32>) {
        match p {
            Some(i) => self.set_reg(A0, self.blocks[i as usize].start, Obj::Block(i).pack()),
            None => {
                self.fail(libc::ENOMEM);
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

    /// What is typed up to the end of the line, if it leaves room for one more.
    fn typed_line(&mut self, room: u32) -> Res<Vec<u8>> {
        let mut s = Vec::new();
        while (s.len() as i32) < room as i32 - 1 && s.last() != Some(&b'\n') {
            let Some(c) = self.next_input()? else { break };
            s.push(c);
        }
        Ok(s)
    }

    fn next_input(&mut self) -> Res<Option<u8>> {
        self.stir();
        match self.inputs.stdin.as_bytes().get(self.input_at).copied() {
            Some(c) => {
                self.input_at += 1;
                Ok(Some(c))
            }
            None if self.inputs.wait => Err(self.end_with(End::Input)),
            None => {
                self.dry = true;
                Ok(None)
            }
        }
    }
    /// The next character, which stays where it is.
    fn see_input(&mut self) -> Res<Option<u8>> {
        let c = self.next_input()?;
        self.input_at -= c.is_some() as usize;
        Ok(c)
    }
    /// Whether this is a stream that `who` can use.
    fn stream(&mut self, at: u32, reads: bool, who: &str) -> Res<()> {
        let named = libc::STREAMS.get((at as usize).wrapping_sub(1));
        if named.is_some() && (at == 1) == reads {
            return Ok(());
        }
        let message = match named {
            Some(s) if reads => format!("{who} reads, and {s} is for printing."),
            Some(s) => format!("{who} prints, and {s} is for reading."),
            None => format!("{who} is not given a stream here."),
        };
        let detail = "There are three: stdin is what somebody types, stdout is the screen, and stderr is the screen again, for messages about problems.";
        self.push_finding(Finding::stop("stream", message, detail.into()));
        Err(self.end_with(End::Fault))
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

    /// Reads input as the format asks, and stores it where the arguments from `arg` on point to.
    fn scan(&mut self, at: u32, obj: u32, mut arg: u8, who: &str) -> Res<u32> {
        let f = self.text(at, obj, u32::MAX, who)?;
        let (mut i, mut done) = (0, 0u32);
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
            let skips = c == b'%' && f.get(i) == Some(&b'*');
            i += skips as usize;
            let (mut width, mut size, mut wide) = (0usize, 4, false);
            while let (b'%', Some(m)) = (c, f.get(i)) {
                match m {
                    b'0'..=b'9' => width = width * 10 + (m - b'0') as usize,
                    b'h' => size /= 2,
                    b'l' => wide = true,
                    b'z' => {}
                    _ => break,
                }
                i += 1;
            }
            let conv = if c == b'%' { f.get(i).copied().unwrap_or(b'%') } else { 0 };
            i += (c == b'%') as usize;
            if !matches!(conv, 0 | b'c' | b'[') {
                self.skip_spaces()?;
            }
            let Some(next) = self.see_input()? else { return Ok(if done == 0 { MINUS_ONE } else { done }) };
            if matches!(conv, 0 | b'%') {
                if next != c {
                    break;
                }
                self.input_at += 1;
                continue;
            }
            let most = if width == 0 { usize::MAX } else { width };
            let rest = self.inputs.stdin.as_bytes()[self.input_at..].to_vec();
            let (to, to_obj) = if skips { (0, 0) } else { self.arg(arg) };
            arg += !skips as u8;
            let used = match conv {
                b'c' => {
                    let n = width.max(1).min(rest.len());
                    if !skips {
                        self.put(to, to_obj, &rest[..n], who)?;
                    }
                    n
                }
                b's' | b'[' => {
                    let not = conv == b'[' && f.get(i) == Some(&b'^');
                    i += not as usize;
                    let from = i;
                    if conv == b'[' {
                        // A ] right at the start stands for itself.
                        i += 1 + f[(i + 1).min(f.len())..].iter().take_while(|c| **c != b']').count();
                    }
                    let set = &f[from.min(f.len())..i.min(f.len())];
                    i += (conv == b'[') as usize;
                    let fits = |c: &u8| match conv {
                        b's' => !c.is_ascii_whitespace(),
                        _ => in_set(set, *c) != not,
                    };
                    let n = rest.iter().take(most).take_while(|c| fits(c)).count();
                    if n == 0 {
                        break;
                    }
                    if !skips {
                        self.put_text(to, to_obj, &rest[..n], who)?;
                    }
                    n
                }
                b'f' | b'e' | b'g' | b'F' | b'E' | b'G' => {
                    let Some((v, n)) = parse_real(&rest[..rest.len().min(most)], !wide) else { break };
                    if !skips {
                        self.check(to, if wide { 8 } else { 4 }, true, to_obj, NO_BASE, Meta::default())?;
                        if wide {
                            self.write_wide(to, v.to_bits());
                        } else {
                            self.write(to, 4, (v as f32).to_bits(), 0);
                        }
                    }
                    n
                }
                _ => {
                    let radix = match conv {
                        b'x' | b'X' | b'p' => 16,
                        b'o' => 8,
                        b'i' => 0,
                        _ => 10,
                    };
                    let Some((v, n)) = parse_int(&rest[..rest.len().min(most)], radix) else { break };
                    if !skips {
                        self.check(to, size, true, to_obj, NO_BASE, Meta::default())?;
                        self.write(to, size, v as u32, 0);
                    }
                    n
                }
            };
            self.input_at += used;
            done += !skips as u32;
        }
        Ok(done)
    }

    // ---- printf

    fn format(&mut self, at: u32, obj: u32, first: u8, who: &str) -> Res<Vec<u8>> {
        let f = self.text(at, obj, u32::MAX, who)?;
        let mut out = Vec::new();
        let (mut i, mut words) = (0, Words(first));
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
            let mut number = |r: &Run, i: &mut usize| {
                if f.get(*i) == Some(&b'*') {
                    *i += 1;
                    return Some(words.next(r).0 as i32);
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
            let real = matches!(conv, b'f' | b'F' | b'e' | b'E' | b'g' | b'G');
            let wide = if real { words.next_real(self) } else { 0.0 };
            let (v, vo) = if real { (1, 0) } else { words.next(self) };
            let narrow = |v: u32| match short {
                1 => (v as i16 as u32, v as u16 as u32),
                2 => (v as i8 as u32, v as u8 as u32),
                _ => (v, v),
            };
            let sign = |minus: bool| match (minus, plus, space) {
                (true, ..) => "-",
                (_, true, _) => "+",
                (_, _, true) => " ",
                _ => "",
            };
            let (sign, mut digits) = match conv {
                b'd' | b'i' => {
                    let v = narrow(v).0 as i32;
                    (sign(v < 0), v.unsigned_abs().to_string().into_bytes())
                }
                _ if real => {
                    let minus = wide.is_sign_negative() && !wide.is_nan();
                    (sign(minus), real_text(wide.abs(), conv, precision.unwrap_or(6), alt).into_bytes())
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
            if zero && (is_number && precision.is_none() || real && wide.is_finite()) {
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

/// The arguments that the format of printf goes through, counted in words.
struct Words(u8);

impl Words {
    fn next(&mut self, r: &Run) -> (u32, u32) {
        self.0 = self.0.saturating_add(1);
        r.arg(self.0 - 1)
    }
    /// A double takes two words, and starts at an even one.
    fn next_real(&mut self, r: &Run) -> f64 {
        self.0 = self.0.saturating_add(self.0 % 2);
        let (lo, hi) = (self.next(r).0, self.next(r).0);
        f64::from_bits(lo as u64 | (hi as u64) << 32)
    }
}

/// What `%f`, `%e` and `%g` make of a number that is not negative.
fn real_text(v: f64, conv: u8, precision: usize, alt: bool) -> String {
    let lower = conv.to_ascii_lowercase();
    // 1.5e0 the way C writes it, 1.5e+00.
    let with_power = |p: usize| {
        let s = format!("{v:.p$e}");
        let (digits, power) = s.split_once('e').expect("written with a power");
        let power: i32 = power.parse().expect("a whole number");
        (digits.to_string(), power)
    };
    let power_text = |n: i32| format!("e{}{:02}", if n < 0 { '-' } else { '+' }, n.abs());
    let short = |s: String| {
        if alt || !s.contains('.') {
            s
        } else {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    };
    let text = match lower {
        _ if v.is_nan() => "nan".into(),
        _ if v.is_infinite() => "inf".into(),
        b'f' => format!("{v:.precision$}"),
        b'e' => {
            let (digits, n) = with_power(precision);
            digits + &power_text(n)
        }
        _ => {
            let p = precision.max(1);
            let (digits, n) = with_power(p - 1);
            if n < -4 || n >= p as i32 {
                short(digits) + &power_text(n)
            } else {
                short(format!("{v:.0$}", (p as i32 - 1 - n) as usize))
            }
        }
    };
    let text = if alt && precision == 0 && lower == b'f' && v.is_finite() { text + "." } else { text };
    if conv == lower {
        text
    } else {
        text.to_ascii_uppercase()
    }
}

/// The number with a fraction at the start of `s`, and how many characters it takes.
fn parse_real(s: &[u8], single: bool) -> Option<(f64, usize)> {
    let from = s.iter().take_while(|c| c.is_ascii_whitespace()).count();
    let digits = |i: usize| s[i.min(s.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
    let sign = |i: usize| matches!(s.get(i), Some(b'-' | b'+')) as usize;
    let mut i = from + sign(from);
    let whole = digits(i);
    i += whole;
    let part = if s.get(i) == Some(&b'.') { digits(i + 1) } else { 0 };
    if whole + part == 0 {
        return None;
    }
    i += (s.get(i) == Some(&b'.')) as usize + part;
    if matches!(s.get(i), Some(b'e' | b'E')) {
        let at = i + 1 + sign(i + 1);
        if digits(at) > 0 {
            i = at + digits(at);
        }
    }
    let text = std::str::from_utf8(&s[from..i]).ok()?;
    let v = if single { text.parse::<f32>().ok()? as f64 } else { text.parse().ok()? };
    Some((v, i))
}

/// The number at the start of `s`, and how many characters it takes. Radix 0 goes by how it is written.
fn parse_int(s: &[u8], radix: u32) -> Option<(i64, usize)> {
    let mut i = s.iter().take_while(|c| c.is_ascii_whitespace()).count();
    let neg = s.get(i) == Some(&b'-');
    if neg || s.get(i) == Some(&b'+') {
        i += 1;
    }
    let hex = matches!(s[i..], [b'0', b'x' | b'X', d, ..] if d.is_ascii_hexdigit());
    let radix = match radix {
        0 if hex => 16,
        0 if s.get(i) == Some(&b'0') => 8,
        r @ 2..=36 => r,
        _ => 10,
    };
    if radix == 16 && hex {
        i += 2;
    }
    let from = i;
    let mut v = 0i64;
    while let Some(d) = s.get(i).and_then(|c| (*c as char).to_digit(radix)) {
        v = v.saturating_mul(radix as i64).saturating_add(d as i64);
        i += 1;
    }
    (i > from).then_some((if neg { -v } else { v }, i))
}

/// Whether the inside of a `%[a-z_]` has room for `c`.
fn in_set(set: &[u8], c: u8) -> bool {
    let range = |w: &[u8]| w[1] == b'-' && (w[0]..=w[2]).contains(&c);
    set.contains(&c) || set.windows(3).any(range)
}
