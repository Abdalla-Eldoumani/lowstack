//! Questions about a run, with answers read off the machine. The wrong options are not random:
//! each is what the line would give under one of the ideas in `ideas.rs`.

use crate::ast::{BinOp, Expr, EK};
use crate::codegen::generate_as;
use crate::findings::{count, ordinal, Level};
use crate::float::show_real;
use crate::ideas::{idea, Idea};
use crate::isa::{Fmt, Op, A0, F, FA0, REGS};
use crate::machine::{End, Limits, Obj, Run};
use crate::parser::{is_constant, loses};
use crate::program::*;
use crate::twist::{reread, rewrite, TWISTS};
use crate::types::Ty;
use crate::view::{show_value, PointState};
use crate::Lang;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// What a variable, or a register, holds after a line.
    Value,
    /// What a pointer points to after a line.
    Target,
    /// Which variable a line changes.
    Changes,
    /// What a caller's variable holds after a call.
    Caller,
    /// Which line runs next.
    Next,
    /// How often a line runs.
    Times,
    /// What a line prints.
    Prints,
    /// The address after pointer arithmetic.
    Address,
    /// A byte of a number in memory.
    Byte,
    /// How big a struct is.
    Size,
    /// How many calls of a function are waiting.
    Depth,
    /// Which line gave a variable its value.
    Culprit,
    /// What a function gives back.
    Returns,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    Choice,
    Number,
    Text,
    Line,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Wrong {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idea: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Question {
    pub kind: Kind,
    pub form: Form,
    /// Show the code and nothing else: the machine would give the answer away.
    #[serde(default)]
    pub blind: bool,
    pub prompt: String,
    pub line: u32,
    /// The moment to show with the question.
    pub step: usize,
    /// The moment that shows the answer.
    pub shows: usize,
    pub answer: String,
    pub wrong: Vec<Wrong>,
    pub why: String,
}

/// A question picked by hand: a kind, a line, and the variable if there is a choice.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ask {
    pub kind: Option<Kind>,
    pub line: u32,
    /// Which time the line runs, from 1.
    pub time: u32,
    pub name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Verdict {
    pub right: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idea: Option<&'static Idea>,
}

impl Question {
    /// Marks an answer. Numbers may be typed in decimal, hex or as a character.
    pub fn mark(&self, given: &str) -> Verdict {
        let same = |a: &str, b: &str| match self.form {
            Form::Number | Form::Line => number(a).is_some() && number(a) == number(b),
            Form::Text => tidy(a) == tidy(b),
            Form::Choice => a.trim() == b.trim(),
        };
        let right = same(given, &self.answer);
        let idea = self.wrong.iter().find(|w| !right && same(given, &w.text)).and_then(|w| idea(w.idea.as_deref()?));
        Verdict { right, idea }
    }

    /// The answer and the wrong options in an order fixed by `seed`.
    pub fn options(&self, seed: u64) -> Vec<String> {
        let mut all: Vec<String> =
            std::iter::once(self.answer.clone()).chain(self.wrong.iter().map(|w| w.text.clone())).collect();
        let mut dice = Dice(seed ^ 0x5bd1_e995);
        for i in (1..all.len()).rev() {
            all.swap(i, dice.below(i as u64 + 1) as usize);
        }
        // Numbers in order are easier to scan, and give nothing away.
        if all.iter().all(|a| number(a).is_some()) {
            all.sort_by(|a, b| number(a).partial_cmp(&number(b)).expect("numbers have an order"));
        }
        all
    }
}

fn number(s: &str) -> Option<f64> {
    let s = s.trim().trim_start_matches("line ").trim();
    if let Some(c) = s.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        return Some(match c {
            "\\0" => 0.0,
            "\\n" => 10.0,
            "\\t" => 9.0,
            _ => c.bytes().next().filter(|_| c.len() == 1)? as f64,
        });
    }
    let (neg, d) = s.strip_prefix('-').map_or((false, s), |d| (true, d));
    let v = match d.strip_prefix("0x").or(d.strip_prefix("0X")) {
        Some(h) => i64::from_str_radix(h, 16).ok()? as f64,
        None => d.parse().ok().filter(|_| d.starts_with(|c: char| c.is_ascii_digit() || c == '.'))?,
    };
    Some(if neg { -v } else { v })
}

fn tidy(s: &str) -> String {
    let s = s.replace("\\n", "\n");
    let s = s.trim().trim_matches('"').trim();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub struct Dice(pub u64);
impl Dice {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (self.0 ^ self.0 >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        (x ^ x >> 31) % n.max(1)
    }
}

/// Collects wrong options, dropping repeats and anything that is right after all.
struct Options {
    answer: String,
    wrong: Vec<Wrong>,
}
impl Options {
    fn new(answer: String) -> Options {
        Options { answer, wrong: vec![] }
    }
    fn add(&mut self, text: impl Into<String>, idea: &str) {
        let text = text.into();
        let clash = |t: &str| t == text || number(t).is_some() && number(t) == number(&text);
        if !text.is_empty() && !clash(&self.answer) && !self.wrong.iter().any(|w| clash(&w.text)) {
            self.wrong.push(Wrong { text, idea: Some(idea.to_string()).filter(|i| !i.is_empty()) });
        }
    }
    /// Options with an idea behind them first, at most three.
    fn done(mut self) -> Vec<Wrong> {
        self.wrong.sort_by_key(|w| w.idea.is_none());
        self.wrong.truncate(3);
        self.wrong
    }
}

/// Whether an expression can only be 0 or 1.
fn yes_or_no(e: &Expr) -> bool {
    matches!(
        strip_cast(e).k,
        EK::LogNot(_)
            | EK::LogAnd(..)
            | EK::LogOr(..)
            | EK::Bin(BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne, ..)
    )
}

/// Fills up the options with numbers close to the right one.
fn near(o: &mut Options, answer: &str, ty: &Ty, yes_or_no: bool) {
    if yes_or_no {
        o.add(if answer == "0" { "1" } else { "0" }, "");
    } else if let Ok(v) = answer.parse::<i64>() {
        for d in [1, -1, 2] {
            o.add((v + d).to_string(), "");
        }
    } else if let (true, Ok(v)) = (ty.is_real(), answer.parse::<f64>()) {
        for v in [v.trunc(), v * 2.0, v + 1.0, v - 0.5] {
            o.add(show_real(v, *ty == Ty::Float), "");
        }
    }
}

impl Run {
    // ---- choosing

    /// The question an author asked for.
    pub fn ask(&mut self, a: &Ask) -> Option<Question> {
        let kind = a.kind?;
        if kind == Kind::Size {
            return self.make(kind, self.occurrences(a.line).first().copied().unwrap_or(0), &a.name);
        }
        let all = self.occurrences(a.line);
        if a.time > 0 {
            return self.make(kind, *all.get(a.time as usize - 1)?, &a.name);
        }
        all.into_iter().find_map(|k| self.make(kind, k, &a.name))
    }

    /// `n` questions that suit this run, as different from each other as it allows.
    pub fn quiz(&mut self, seed: u64, n: usize) -> Vec<Question> {
        use Kind::*;
        let mut dice = Dice(seed);
        let last = self.steps.len() - 1;
        let mut found: Vec<(u64, Question)> = vec![];
        let kinds = [Value, Target, Changes, Caller, Next, Times, Prints, Address, Byte, Size, Depth, Culprit, Returns];
        // One candidate per kind and statement, at a time picked by the dice.
        let mut by_point: Vec<(u32, Vec<usize>)> = vec![];
        for k in 0..last.min(5000) {
            let point = self.steps[k].point;
            match by_point.iter_mut().find(|p| p.0 == point) {
                Some(p) => p.1.push(k),
                None => by_point.push((point, vec![k])),
            }
        }
        for (_, ks) in by_point.iter().take(120) {
            // Early rounds are the ones a person can follow by hand.
            let k = ks[dice.below(ks.len().min(5) as u64) as usize];
            // What a device gives depends on when it is read, and nobody can work that out from the code.
            let text = self.p.text(self.span_at(k));
            if ["BUTTONS", "SENSOR", "MILLIS"].iter().any(|d| text.contains(d)) {
                continue;
            }
            for kind in kinds {
                if let Some(q) = self.make(kind, k, "") {
                    let ideas = q.wrong.iter().filter(|w| w.idea.is_some()).count() as u64;
                    let rare = match kind {
                        Caller | Culprit | Changes => 5,
                        Target | Address | Depth | Byte => 4,
                        Value | Prints | Returns => 2,
                        Times | Size => 1,
                        Next => 0,
                    };
                    found.push((ideas * 6 + rare * 3 + dice.below(9), q));
                }
            }
        }
        found.sort_by_key(|f| std::cmp::Reverse(f.0));
        let mut out: Vec<Question> = vec![];
        for most in 1..=n.max(1) {
            for (_, q) in &found {
                let used = out.iter().filter(|o| o.kind == q.kind).count();
                // Counting rounds and following jumps are fine once or twice, and dull after that.
                let cap = if matches!(q.kind, Times | Next | Size) { most.min(1 + n / 8) } else { most };
                if out.len() < n
                    && used < cap
                    && !out.iter().any(|o| o.prompt == q.prompt || o.line == q.line && most == 1)
                {
                    out.push(q.clone());
                }
            }
        }
        out.sort_by_key(|q| q.step);
        out
    }

    /// Steps at which a statement on this line starts.
    fn occurrences(&self, line: u32) -> Vec<usize> {
        (0..self.steps.len() - 1)
            .filter(|k| self.point(*k).is_some_and(|p| p.span.line == line && p.kind != PointKind::Resume))
            .collect()
    }

    fn point(&self, k: usize) -> Option<&Point> {
        self.p.points.get(self.steps.get(k)?.point as usize)
    }

    /// "Line 7 is about to run for the third time." A line can hold more than one statement, as the
    /// first line of a `for` does. Then this says which of them is meant.
    fn about(&self, k: usize) -> String {
        let point = self.steps[k].point;
        let span = self.span_at(k);
        let line = span.line;
        let shared = self.p.points.iter().filter(|p| p.span.line == line && p.kind != PointKind::Resume).count() > 1;
        let tested = shared && self.point(k).is_some_and(|p| matches!(p.kind, PointKind::Cond(_)));
        let what = if shared {
            format!("`{}` on line {line}", self.p.text(span).trim_end_matches(';'))
        } else {
            format!("Line {line}")
        };
        let runs = if tested { "is about to be tested" } else { "is about to run" };
        let same: Vec<usize> = (0..self.steps.len() - 1).filter(|i| self.steps[*i].point == point).collect();
        if same.len() < 2 {
            return format!("{what} {runs}.");
        }
        format!("{what} {runs} for the {} time.", ordinal(same.iter().position(|i| *i == k).unwrap_or(0) + 1))
    }

    /// The step at which the statement started at `k` is finished, calls and all.
    fn finish(&self, k: usize) -> usize {
        let frame = self.steps[k].frame;
        (k + 1..self.steps.len() - 1)
            .find(|m| {
                self.steps[*m].frame == frame && self.point(*m).is_some_and(|p| p.kind != PointKind::Resume)
                    || self.frames.get(frame as usize).is_some_and(|f| f.left.is_some_and(|l| (l as usize) < *m))
            })
            .unwrap_or(self.steps.len() - 1)
    }

    fn make(&mut self, kind: Kind, k: usize, name: &str) -> Option<Question> {
        let p = self.point(k)?;
        // Where C leaves the order open there is no right answer to ask for.
        let open = self.p.unit.as_ref().is_some_and(|u| u.open.contains(&p.span.line));
        if p.kind == PointKind::Resume || open {
            return None;
        }
        self.seek(k);
        if self.p.lang == Lang::Asm {
            return match kind {
                Kind::Value => self.asm_value(k),
                Kind::Changes => self.asm_changes(k),
                Kind::Next => self.next_line(k),
                Kind::Times => self.times(k),
                _ => None,
            };
        }
        match kind {
            Kind::Value => self.value(k),
            Kind::Target => self.target(k),
            Kind::Changes => self.changes_what(k),
            Kind::Caller => self.caller(k, name),
            Kind::Next => self.next_line(k),
            Kind::Times => self.times(k),
            Kind::Prints => self.prints(k),
            Kind::Address => self.new_address(k),
            Kind::Byte => self.byte_of(k, name),
            Kind::Size => self.size_of(k, name),
            Kind::Depth => self.depth(k),
            Kind::Culprit => self.culprit(k, name),
            Kind::Returns => self.given_back(k),
        }
    }

    // ---- C

    /// The variable a statement stores in, and the value it works out if it is a plain `=`.
    fn stored(&self, k: usize) -> Option<(&Expr, Option<&Expr>)> {
        let e = self.p.exprs.get(&(self.steps[k].point as usize))?;
        match &e.k {
            EK::Assign(l, r) => Some((l, Some(r))),
            EK::AssignOp { lhs, .. } | EK::IncDec { lhs, .. } => Some((lhs, None)),
            _ => None,
        }
    }

    fn value(&mut self, k: usize) -> Option<Question> {
        let (lhs, rhs) = self.stored(k)?;
        if !lhs.ty.is_num() || rhs.is_some_and(|r| is_constant(r) && !loses(r)) {
            return None;
        }
        let (ty, sp) = (lhs.ty.clone(), lhs.sp);
        let (lhs, rhs) = (lhs.clone(), rhs.cloned());
        let whole = self.p.exprs[&(self.steps[k].point as usize)].clone();
        let at = self.address_of(&lhs)?;
        let name = match lhs.k {
            EK::Local(_) | EK::Global(_) => self.name_at(&lhs)?,
            _ => self.p.text(sp).to_string(),
        };
        let was = self.is_set(at, ty.size(&self.p.structs)).then(|| self.show(&ty, at));
        let counts = matches!(whole.k, EK::IncDec { .. });
        let source = rhs.as_ref().unwrap_or(&whole);
        let mut guesses = self.guesses(source, &ty, counts);
        if let (EK::AssignOp { rhs, .. }, None) = (&whole.k, &rhs) {
            guesses.extend(self.written(rhs, &ty).map(|t| (t, "adds-is-sets")));
        }
        if ty.is_int() && (ty.size(&self.p.structs) < 4 || ty == Ty::UInt) {
            let step = if let EK::IncDec { delta, post: true, .. } = whole.k { delta as i64 } else { 0 };
            if let Some(v) = self.eval(source, Some("never-wraps")) {
                guesses.push(((v + step).to_string(), "never-wraps"));
            }
        }
        let facts = self.facts(rhs.as_ref().unwrap_or(&whole));
        let plain = self.written(rhs.as_ref().unwrap_or(&whole), &ty);
        let called = rhs
            .as_ref()
            .map(strip_cast)
            .filter(|r| matches!(r.k, EK::Call { .. }))
            .map(|r| self.p.text(r.sp).to_string());
        let end = self.finish(k);
        self.seek(end);
        let answer = self.show(&ty, at);
        // Nobody works out sixteen digits by hand.
        if ty.is_real() && !short(&answer) {
            return None;
        }
        let mut o = Options::new(answer.clone());
        // Side effects can make an expression do more than `eval` follows. Then its guesses mean nothing.
        let followed = plain.as_ref() == Some(&answer) || counts;
        for (text, id) in guesses
            .into_iter()
            .filter(|g| followed && Some(&g.0) != plain.as_ref() || g.1 == "never-wraps" || g.1 == "adds-is-sets")
        {
            o.add(text, id);
        }
        let blank = o.wrong.is_empty();
        o.add(was.unwrap_or_default(), "");
        near(&mut o, &answer, &ty, yes_or_no(rhs.as_ref().unwrap_or(&whole)));
        if blank
            && rhs.as_ref().is_some_and(|r| matches!(r.k, EK::Local(_) | EK::Global(_)))
            && self.point(k)?.kind == PointKind::Decl
        {
            return None;
        }
        let line = self.span_at(k).line;
        let text = self.p.text(self.span_at(k)).trim_end_matches(';').to_string();
        Some(Question {
            kind: Kind::Value,
            form: if number(&answer).is_some() { Form::Number } else { Form::Choice },
            blind: false,
            prompt: format!("{} What does `{name}` hold after it?", self.about(k)),
            line,
            step: k,
            shows: end,
            why: match called {
                Some(call) => format!("`{call}` gives back {answer}, and that goes into `{name}`."),
                None => format!("`{text}`{facts}. That leaves {answer} in `{name}`."),
            },
            answer,
            wrong: o.done(),
        })
    }

    /// What each wrong idea would make of an expression. A single variable that is counted up or
    /// down leaves most of them nothing to be wrong about.
    fn guesses(&self, source: &Expr, ty: &Ty, counts: bool) -> Vec<(String, &'static str)> {
        let mut out: Vec<(String, &str)> = vec![];
        for id in [
            "stays-linked",
            "one-byte-step",
            "counts-from-one",
            "new-value-first",
            "keeps-fraction",
            "tenth-is-exact",
            "cast-rounds",
            "left-to-right",
            "address-for-value",
            "value-for-address",
            "minus-is-small",
            "bits-are-logic",
            "hat-is-power",
            "and-gives-value",
            "digit-is-number",
            "remainder-is-quotient",
            "shift-multiplies",
            "bytes-are-positive",
        ] {
            if ty.is_real() {
                let v = self.eval_real(source, Some(id)).filter(|v| v.abs() < 1e6 && !counts);
                out.extend(v.map(|v| (show_real(v, *ty == Ty::Float), id)));
                continue;
            }
            // A stray read can give any number at all, and an absurd one is no temptation.
            if let Some(v) = self.eval(source, Some(id)).filter(|v| v.abs() < 100_000 && !counts) {
                let text = if id == "address-for-value" && self.eval(source, None) != Some(v) && v > 0x5fff {
                    format!("{v:#06x}")
                } else {
                    show_value(ty, v as u32)
                };
                out.push((text, id));
            }
        }
        let grouped = self.p.unit.as_ref().map_or(vec![], |u| u.grouped.clone());
        for id in ["between", "bits-come-first", "columns-first"] {
            let seen = reread(source, id, &grouped).filter(|_| ty.is_int());
            out.extend(seen.and_then(|e| self.eval(&e, None)).map(|v| (show_value(ty, v as u32), id)));
        }
        out
    }

    /// Asked where a function is about to leave with something it still has to work out.
    fn given_back(&mut self, k: usize) -> Option<Question> {
        let e = self.p.exprs.get(&(self.steps[k].point as usize))?.clone();
        let p = self.point(k)?;
        let func = &self.p.funcs[p.func];
        let bare = strip_cast(&e);
        let plain_read = is_constant(bare) || matches!(bare.k, EK::Local(_) | EK::Global(_));
        if p.kind != PointKind::Return || func.name == "main" || !func.ret.is_num() || plain_read {
            return None;
        }
        let (name, ty) = (func.name.clone(), func.ret.clone());
        // The step after its last one, when what it gives back is on its way. The outermost
        // function never leaves, and what it gives back is there at the end.
        let last = self.steps.len() - 1;
        let left = match self.frames.get(self.steps[k].frame as usize)?.left {
            Some(l) => l as usize + 1,
            None if matches!(self.end, End::Exit { .. }) => last,
            None => return None,
        };
        let guesses = self.guesses(&e, &ty, false);
        let (facts, plain) = (self.facts(&e), self.written(&e, &ty));
        let begun = self.about(k);
        self.seek(left);
        let answer = match self.real(FA0) {
            (v, float) if ty.is_real() => show_real(v, float),
            _ => show_value(&ty, self.reg(A0)),
        };
        // Nobody works out nine digits by hand.
        if ty.is_real() && !short(&answer) || number(&answer).is_some_and(|v| v.abs() >= 100_000.0) {
            return None;
        }
        let mut o = Options::new(answer.clone());
        for (text, id) in guesses.into_iter().filter(|g| plain.as_ref() == Some(&answer) && g.0 != answer) {
            o.add(text, id);
        }
        near(&mut o, &answer, &ty, yes_or_no(&e));
        let line = self.span_at(k).line;
        let text = self.p.text(self.span_at(k)).trim_end_matches(';').to_string();
        Some(Question {
            kind: Kind::Returns,
            form: if number(&answer).is_some() { Form::Number } else { Form::Choice },
            blind: false,
            prompt: format!("{begun} What does `{name}` give back?"),
            line,
            step: k,
            shows: left,
            why: format!("`{text}`{facts}. So `{name}` gives back {answer}."),
            answer,
            wrong: o.done(),
        })
    }

    /// ": i is 2 and a[i] is 3 at that moment"
    fn facts(&self, e: &Expr) -> String {
        self.facts_of(std::slice::from_ref(e))
    }
    fn facts_of(&self, es: &[Expr]) -> String {
        let mut names: Vec<(String, String)> = vec![];
        es.iter().for_each(|e| self.leaves(e, &mut names));
        names.dedup();
        names.truncate(4);
        let said: Vec<String> = names.iter().map(|(n, v)| format!("`{n}` is {v}")).collect();
        match said.as_slice() {
            [] => String::new(),
            [one] => format!(": {one} at that moment"),
            [most @ .., last] => format!(": at that moment {} and {last}", most.join(", ")),
        }
    }

    fn leaves(&self, e: &Expr, out: &mut Vec<(String, String)>) {
        match &e.k {
            EK::Local(_) | EK::Global(_) | EK::Member(..) | EK::Deref(_) => {
                if let EK::Deref(p) = &e.k {
                    if let EK::PtrAdd { i, .. } = &p.k {
                        self.leaves(i, out);
                    }
                }
                let Some(at) = self.address_of(e) else { return };
                let size = e.ty.size(&self.p.structs);
                if e.ty.is_num() && self.is_set(at, size) {
                    let t = self.p.text(e.sp).to_string();
                    if !out.iter().any(|o| o.0 == t) {
                        out.push((t, self.show(&e.ty, at)));
                    }
                }
            }
            EK::Neg(x) | EK::BitNot(x) | EK::LogNot(x) | EK::Cast(x) => self.leaves(x, out),
            EK::Bin(_, a, b) | EK::LogAnd(a, b) | EK::LogOr(a, b) | EK::Comma(a, b) => {
                self.leaves(a, out);
                self.leaves(b, out);
            }
            EK::Cond(a, b, c) => [a, b, c].into_iter().for_each(|x| self.leaves(x, out)),
            EK::Assign(_, r) => self.leaves(r, out),
            EK::AssignOp { lhs, rhs, .. } => {
                self.leaves(lhs, out);
                self.leaves(rhs, out);
            }
            EK::IncDec { lhs, .. } => self.leaves(lhs, out),
            EK::Call { args, .. } => args.iter().for_each(|a| self.leaves(a, out)),
            _ => {}
        }
    }

    fn target(&mut self, k: usize) -> Option<Question> {
        let (lhs, rhs) = self.stored(k)?;
        let Ty::Ptr(ty) = lhs.ty.clone() else { return None };
        let ty = Some(&*ty);
        let name = self.p.text(lhs.sp).to_string();
        let name = if matches!(lhs.k, EK::Local(_)) { self.name_at(lhs)? } else { name };
        let at = self.address_of(lhs)?;
        let rhs = rhs.cloned();
        let was = self.points(self.peek(at, 4), self.peek_obj(at), k, ty).filter(|_| self.is_set(at, 4)).map(|p| p.to);
        let others = self.names_in_view(k);
        let resized = rhs.as_ref().and_then(|r| self.resized(r)).and_then(|(a, o)| self.points(a, o, k, ty));
        let end = self.finish(k);
        self.seek(end);
        let to = self.points(self.peek(at, 4), self.peek_obj(at), end, ty)?;
        if to.state == PointState::Wild {
            return None;
        }
        let answer = to.to.clone();
        let mut o = Options::new(answer.clone());
        // p = q makes p point where q points, not at q.
        if let Some(r) = rhs.as_ref().filter(|r| r.ty.is_ptr() && matches!(r.k, EK::Local(_) | EK::Global(_))) {
            o.add(self.p.text(r.sp), "address-for-value");
        }
        if let Some(old) = resized {
            o.add(old.to, "grows-in-place");
        }
        // p++ moves by a whole element.
        if let Some(w) = was {
            o.add(w, if rhs.is_none() { "one-byte-step" } else { "" });
        }
        if let (Some(i), true) = (index_in(&answer), answer.ends_with(']')) {
            let base = &answer[..answer.rfind('[').unwrap_or(0)];
            o.add(format!("{base}[{}]", i + 1), "counts-from-one");
            if i > 0 {
                o.add(format!("{base}[{}]", i - 1), "");
            }
        }
        if to.state != PointState::Null {
            o.add("NULL", "");
        }
        others.into_iter().for_each(|n| o.add(n, ""));
        let text = self.p.text(self.span_at(k)).trim_end_matches(';').to_string();
        Some(Question {
            kind: Kind::Target,
            form: Form::Choice,
            blind: false,
            prompt: format!("{} What does `{name}` point to after it?", self.about(k)),
            line: self.span_at(k).line,
            step: k,
            shows: end,
            why: if to.state == PointState::Null {
                format!("`{text}` stores 0 in `{name}`, and a pointer that holds 0 points to nothing.")
            } else {
                let spot = if to.state == PointState::End { "" } else { "the address of " };
                format!("`{text}` stores {:#06x} in `{name}`, which is {spot}{}.", to.addr, place(&answer))
            },
            answer,
            wrong: o.done(),
        })
    }

    fn changes_what(&mut self, k: usize) -> Option<Question> {
        let (lhs, _) = self.stored(k)?;
        // Only worth asking when the line does not name what it changes.
        let pointer = reached_through(lhs)?.clone();
        let text = self.p.text(lhs.sp).to_string();
        let at = self.address_of(lhs)?;
        let name = self.p.text(pointer.sp).to_string();
        let o_at = self.address_of(&pointer).unwrap_or(0);
        let to = self.peek_obj(o_at);
        // A heap block has no name to give as an answer.
        if matches!(self.root(to), Obj::Block(_)) {
            return None;
        }
        let answer = self.points(at, to, k, Some(&lhs.ty)).filter(|p| p.state == PointState::Ok).map(|p| p.to)?;
        if answer == text {
            return None;
        }
        let mut o = Options::new(answer.clone());
        o.add(name.clone(), "moves-pointer");
        if let (Some(i), true) = (index_in(&answer), answer.ends_with(']')) {
            let base = &answer[..answer.rfind('[').unwrap_or(0)];
            o.add(format!("{base}[{}]", i + 1), "counts-from-one");
        }
        self.names_in_view(k).into_iter().for_each(|n| o.add(n, ""));
        o.add("nothing", "never-reaches");
        // `a[2]` is reached from wherever a points, which is rarely a[2] itself.
        let held = self.peek(o_at, 4);
        let ty = if let Ty::Ptr(t) = &pointer.ty { Some(&**t) } else { None };
        let from = self.points(held, to, k, ty).filter(|p| p.state == PointState::Ok).map(|p| p.to);
        let way = match from {
            Some(from) if from != answer => {
                format!(
                    "`{name}` holds the address of {}. From there, `{text}` leads to {}.",
                    place(&from),
                    place(&answer)
                )
            }
            _ => format!("`{name}` holds the address of {0}, so `{text}` is another way to write {0}.", place(&answer)),
        };
        let why = format!("{way} `{name}` itself stays as it is.");
        let end = self.finish(k);
        Some(Question {
            kind: Kind::Changes,
            form: Form::Choice,
            blind: false,
            prompt: format!("{} Which variable does it change?", self.about(k)),
            line: self.span_at(k).line,
            step: k,
            shows: end,
            why,
            answer,
            wrong: o.done(),
        })
    }

    /// Variables given to a call: does the caller's copy change?
    fn caller(&mut self, k: usize, want: &str) -> Option<Question> {
        let e = self.p.exprs.get(&(self.steps[k].point as usize))?.clone();
        let call = find_call(&e)?;
        let EK::Call { args, .. } = &call.k else { return None };
        let frame = self.steps[k].frame;
        let inner = (0..self.frames.len())
            .find(|i| self.frames[*i].entered as usize == k && self.frames[*i].parent == Some(frame))?;
        let left = self.frames[inner].left? as usize;
        let func = self.frames[inner].func;
        let f_name = self.p.funcs[func].name.clone();
        let params: Vec<LocalVar> = self.p.funcs[func].locals.iter().filter(|l| l.param).cloned().collect();
        for (a, p) in args.iter().zip(&params) {
            let arg = strip_cast(a);
            // Either the variable itself, or its address.
            let (var, by_address) = match &arg.k {
                EK::Local(_) if arg.ty.is_num() => (arg.clone(), false),
                EK::Addr(x) if matches!(x.k, EK::Local(_)) && x.ty.is_num() => ((**x).clone(), true),
                _ => continue,
            };
            let name = self.p.text(var.sp).to_string();
            if !want.is_empty() && want != name {
                continue;
            }
            self.seek(k);
            let at = self.address_of(&var)?;
            if !self.is_set(at, var.ty.size(&self.p.structs)) {
                continue;
            }
            let before = self.show(&var.ty, at);
            self.seek(left);
            let copy = self.show(&p.ty, self.frames[inner].top.wrapping_add(p.off as u32));
            let end = self.finish(k);
            self.seek(end);
            let answer = self.show(&var.ty, at);
            if [&before, &copy, &answer].iter().any(|t| !short(t)) {
                continue;
            }
            // Nothing to get wrong if the function leaves its copy alone.
            if !by_address && copy == before || by_address && answer == before {
                continue;
            }
            let mut o = Options::new(answer.clone());
            if by_address {
                o.add(before.clone(), "never-reaches");
            } else {
                o.add(copy.clone(), "by-reference");
            }
            for q in args.iter().map(strip_cast) {
                if let (EK::Local(_), true) = (&q.k, q.ty.is_num()) {
                    let v = self.address_of(q).map(|a| self.show(&q.ty, a)).unwrap_or_default();
                    o.add(v, if by_address { "" } else { "by-reference" });
                }
            }
            o.add("0", "");
            let why = if by_address {
                format!("`{f_name}` was given the address of `{name}`, so `*` in `{f_name}` reaches `{name}` itself. It went from {before} to {answer}.")
            } else {
                format!("`{f_name}` was given the value {before}, not `{name}`. Its own `{}` became {copy}, and disappeared when `{f_name}` returned.", p.name)
            };
            return Some(Question {
                kind: Kind::Caller,
                form: Form::Number,
                blind: false,
                prompt: format!("{} When `{f_name}` has finished, what does `{name}` hold?", self.about(k)),
                line: self.span_at(k).line,
                step: k,
                shows: end,
                answer,
                wrong: o.done(),
                why,
            });
        }
        None
    }

    /// Asked with only the code in view, so the whole run has to be followed by hand. The wrong
    /// options come from running the program the way each wrong idea reads it.
    fn prints(&mut self, k: usize) -> Option<Question> {
        let e = self.p.exprs.get(&(self.steps[k].point as usize))?.clone();
        let EK::Call { args, .. } = &e.k else { return None };
        let end = self.finish(k);
        // Only what this line prints itself, so nothing from functions it calls.
        if end != k + 1 || args.len() < 2 {
            return None;
        }
        let line = self.span_at(k).line;
        let mine = self.printed_lines();
        let out = self.text_of_step(k);
        if out.is_empty() || out.len() > 40 || out.contains('\n') {
            return None;
        }
        let before = (0..k).filter(|i| self.span_at(*i).line == line && !self.text_of_step(*i).is_empty()).count();
        let times = mine.iter().filter(|p| p.0 == line).count();
        let mut o = Options::new(out.clone());
        for id in TWISTS {
            if let Some(t) =
                self.printed_under(id).and_then(|p| p.iter().filter(|p| p.0 == line).nth(before).map(|p| p.1.clone()))
            {
                if !t.contains('\n') && t.len() <= 60 {
                    o.add(t, id);
                }
            }
        }
        // Right line, wrong round.
        for (_, t) in mine.iter().filter(|p| p.0 == line) {
            o.add(t, "");
        }
        // The other end of `x == y ? "yes" : "no"`.
        for a in &args[1..] {
            if let EK::Cond(_, x, y) = &a.k {
                if let (Some(x), Some(y)) = (self.literal(x), self.literal(y)) {
                    let (is, other) = if out.contains(&x) { (x, y) } else { (y, x) };
                    o.add(out.replacen(&is, &other, 1), "");
                }
            }
        }
        if let (true, Ok(v)) = (o.wrong.is_empty(), out.parse::<i64>()) {
            o.add((v - 1).to_string(), "");
            o.add((v + 1).to_string(), "");
        }
        let facts = self.facts_of(&args[1..]);
        if o.wrong.is_empty() && facts.is_empty() {
            return None;
        }
        let when = if times > 1 { format!(" the {} time it runs", ordinal(before + 1)) } else { String::new() };
        Some(Question {
            kind: Kind::Prints,
            form: Form::Text,
            blind: true,
            prompt: format!("What does line {line} print{when}?"),
            line,
            step: 0,
            shows: end,
            why: format!("It prints {out}{facts}."),
            answer: out,
            wrong: o.done(),
        })
    }

    /// A text that stands in the program as it is.
    fn literal(&self, e: &Expr) -> Option<String> {
        match &e.k {
            EK::Decay(x) => self.literal(x),
            EK::Str(i) => {
                let s = self.p.unit.as_ref()?.strings.get(*i)?;
                Some(String::from_utf8_lossy(s).trim_end_matches('\0').to_string()).filter(|s| !s.is_empty())
            }
            _ => None,
        }
    }

    fn text_of_step(&self, k: usize) -> String {
        let to = self.steps.get(k + 1).map_or(self.out.len(), |s| s.out as usize);
        String::from_utf8_lossy(&self.out[self.steps[k].out as usize..to]).trim_end().to_string()
    }

    /// Every step that printed something: its line and the text.
    fn printed_lines(&self) -> Vec<(u32, String)> {
        (0..self.steps.len() - 1)
            .map(|k| (self.span_at(k).line, self.text_of_step(k)))
            .filter(|p| !p.1.is_empty())
            .collect()
    }

    /// The same for the program as an idea reads it, if that is a program that runs properly.
    fn printed_under(&mut self, id: &'static str) -> Option<&Vec<(u32, String)>> {
        if !self.twisted.contains_key(id) {
            let made = self.p.unit.clone().and_then(|u| {
                let u = rewrite(&u, id, &self.p.source)?;
                let p = generate_as(&self.p.source, &Arc::new(u), Some(id)).ok()?;
                let limits = Limits { steps: 20_000, believes: id, ..Limits::default() };
                let r = Run::new(p, self.inputs.clone(), limits, false);
                // Reading past an array gives noise, and nobody predicts noise.
                let harmless = matches!(id, "only-what-it-names" | "stays-inside" | "locals-last" | "mine-after-free")
                    || !r.findings.iter().any(|f| f.level != Level::Note);
                let sound = matches!(r.end, End::Exit { .. }) && harmless;
                sound.then(|| r.printed_lines())
            });
            self.twisted.insert(id, made);
        }
        self.twisted.get(id)?.as_ref()
    }

    fn new_address(&mut self, k: usize) -> Option<Question> {
        let e = self.p.exprs.get(&(self.steps[k].point as usize))?.clone();
        // p++, p += n, p = q + n
        let (base, n, scale) = match &e.k {
            EK::IncDec { lhs, delta, .. } if lhs.ty.is_ptr() => {
                ((**lhs).clone(), delta.signum() as i64, delta.unsigned_abs())
            }
            EK::AssignOp { op, lhs, rhs, scale, .. } if lhs.ty.is_ptr() => {
                let n = self.eval(rhs, None)?;
                ((**lhs).clone(), if *op == BinOp::Sub { -n } else { n }, *scale)
            }
            EK::Assign(_, r) => match &strip_cast(r).k {
                EK::PtrAdd { p, i, scale, sub } if matches!(p.k, EK::Local(_)) => {
                    let n = self.eval(i, None)?;
                    ((**p).clone(), if *sub { -n } else { n }, *scale)
                }
                _ => return None,
            },
            _ => return None,
        };
        if scale < 2 || n == 0 {
            return None;
        }
        let from = self.peek(self.address_of(&base)?, 4);
        let (name, el) = (self.p.text(base.sp).to_string(), base.ty.pointee()?.show(&self.p.structs));
        let to = from.wrapping_add((n as u32).wrapping_mul(scale));
        let hex = |v: u32| format!("{v:#06x}");
        let mut o = Options::new(hex(to));
        o.add(hex(from.wrapping_add(n as u32)), "one-byte-step");
        o.add(hex(from), "");
        o.add(hex(from.wrapping_add(((2 * n) as u32).wrapping_mul(scale))), "");
        let to_name = match &e.k {
            EK::Assign(l, _) => self.p.text(l.sp).to_string(),
            _ => name.clone(),
        };
        let to_name = to_name
            .trim_start_matches(|c: char| c != '*' && !c.is_whitespace())
            .trim_start_matches([' ', '*'])
            .to_string();
        let shown = if let EK::Assign(l, _) = &e.k { self.name_at(l).unwrap_or(to_name) } else { name.clone() };
        Some(Question {
            kind: Kind::Address,
            form: Form::Number,
            blind: false,
            prompt: format!("{} `{name}` holds {}. What address does `{shown}` hold after it?", self.about(k), hex(from)),
            line: self.span_at(k).line,
            step: k,
            shows: self.finish(k),
            why: format!("`{name}` points to `{el}`, and one `{el}` is {} wide. Moving by {n} is {n} × {scale} = {} bytes, so {} becomes {}.", count(scale, "byte"), n * scale as i64, hex(from), hex(to)),
            answer: hex(to),
            wrong: o.done(),
        })
    }

    fn byte_of(&mut self, k: usize, want: &str) -> Option<Question> {
        let end = self.finish(k);
        self.seek(end);
        let frame = self.steps[k].frame as usize;
        let f = self.frames.get(frame)?;
        let l = self.p.funcs[f.func].locals.iter().find(|l| {
            let at = f.top.wrapping_add(l.off as u32);
            let v = self.peek(at, 4);
            let named = if want.is_empty() { v & 0xff != v >> 24 && v as i32 > 0xffff } else { l.name == want };
            named && matches!(l.ty, Ty::Int | Ty::UInt) && self.is_set(at, 4) && self.touched(k, at, 4)
        })?;
        let at = f.top.wrapping_add(l.off as u32);
        let v = self.peek(at, 4);
        let byte = |b: u32| format!("{b:#04x}");
        let mut o = Options::new(byte(v & 0xff));
        o.add(byte(v >> 24), "big-end-first");
        o.add(byte(v >> 8 & 0xff), "");
        o.add(byte(v >> 16 & 0xff), "");
        Some(Question {
            kind: Kind::Byte,
            form: Form::Choice,
            blind: false,
            prompt: format!("After line {}, `{}` is {v:#010x}. It takes up the 4 bytes from {at:#06x} on. Which byte is at {at:#06x}?", self.span_at(k).line, l.name),
            line: self.span_at(k).line,
            step: end,
            shows: end,
            why: format!("The lowest byte goes at the lowest address. In memory `{}` reads {:02x} {:02x} {:02x} {:02x}.", l.name, v & 255, v >> 8 & 255, v >> 16 & 255, v >> 24),
            answer: byte(v & 0xff),
            wrong: o.done(),
        })
    }

    fn size_of(&mut self, k: usize, want: &str) -> Option<Question> {
        let s = self
            .p
            .structs
            .iter()
            .find(|s| {
                s.complete
                    && !s.is_union
                    && (want.is_empty() || s.name == want)
                    && s.fields.len() > 1
                    && s.name != "{...}"
            })?
            .clone();
        let sum: u32 = s.fields.iter().map(|f| f.ty.size(&self.p.structs)).sum();
        if sum == s.size {
            return None;
        }
        let line = self.p.source.lines().position(|l| l.contains(&format!("struct {}", s.name)))? as u32 + 1;
        let mut o = Options::new(s.size.to_string());
        o.add(sum.to_string(), "no-padding");
        o.add((s.fields.len() * 4).to_string(), "");
        o.add((s.size + 4).to_string(), "");
        o.add(s.fields.len().to_string(), "");
        let mut parts = vec![];
        let mut at = 0;
        for f in &s.fields {
            if f.off > at {
                parts.push(format!("{} unused", f.off - at));
            }
            at = f.off + f.ty.size(&self.p.structs);
            parts.push(format!("{} for `{}`", at - f.off, f.name));
        }
        if s.size > at {
            parts.push(format!("{} unused at the end", s.size - at));
        }
        Some(Question {
            kind: Kind::Size,
            form: Form::Number,
            blind: false,
            prompt: format!("How many bytes does one `struct {}` take up?", s.name),
            line,
            step: k,
            shows: k,
            why: format!("In order: {}. That is {} in all.", parts.join(", "), s.size),
            answer: s.size.to_string(),
            wrong: o.done(),
        })
    }

    fn depth(&mut self, k: usize) -> Option<Question> {
        let chain = self.chain(k);
        let func = self.frames[*chain.last()? as usize].func;
        let same = chain.iter().filter(|i| self.frames[**i as usize].func == func).count();
        // Ask at the deepest point, where the first call to return is about to.
        let deepest = self.frames.iter().filter(|f| f.func == func).map(|f| f.depth).max()?;
        if same < 3 || self.frames[*chain.last()? as usize].depth != deepest || self.point(k)?.kind != PointKind::Return
        {
            return None;
        }
        let name = self.p.funcs[func].name.clone();
        let mut o = Options::new(same.to_string());
        o.add("1", "one-call-only");
        o.add((same - 1).to_string(), "");
        o.add((same + 1).to_string(), "");
        Some(Question {
            kind: Kind::Depth,
            form: Form::Number,
            blind: false,
            prompt: format!("{} Counting this one, how many calls of `{name}` have started and not yet returned?", self.about(k)),
            line: self.span_at(k).line,
            step: k,
            shows: k,
            why: format!("Each `{name}` waits for the one it called. There are {same} of them on the stack, each with its own variables."),
            answer: same.to_string(),
            wrong: o.done(),
        })
    }

    /// A variable that something reached without naming it: which line was it?
    fn culprit(&mut self, k: usize, want: &str) -> Option<Question> {
        let hit = self
            .findings
            .iter()
            .find(|f| f.step as usize == k && matches!(f.kind, "past-end" | "before-start") && f.at.is_some())?
            .clone();
        let at = hit.at?.0;
        let name = self.whose(at)?;
        if name.starts_with("the ") || !want.is_empty() && want != name {
            return None;
        }
        let line = hit.line;
        let end = self.finish(k);
        let before = self.peek(at & !3, 4);
        self.seek(end);
        if self.peek(at & !3, 4) == before {
            return None;
        }
        let root = name.split(['[', '.', ' ']).next()?.to_string();
        let mut o = Options::new(format!("line {line}"));
        for (i, l) in self.p.source.lines().enumerate() {
            let n = i as u32 + 1;
            let names = l.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == root);
            if names && n != line {
                o.add(format!("line {n}"), "only-what-it-names");
            }
        }
        for n in [line + 1, line.saturating_sub(1), line + 2] {
            o.add(format!("line {n}"), "");
        }
        Some(Question {
            kind: Kind::Culprit,
            form: Form::Line,
            blind: true,
            prompt: format!(
                "While the program runs, `{name}` gets a value nobody meant to give it. Which line does that?"
            ),
            line,
            step: 0,
            shows: end,
            answer: format!("line {line}"),
            wrong: o.done(),
            why: format!("{} {}", hit.message, hit.detail),
        })
    }

    // ---- both languages

    fn next_line(&mut self, k: usize) -> Option<Question> {
        let here = self.point(k)?.clone();
        if self.p.lang == Lang::Asm && self.asm_text(k) == "ret" {
            return self.after_ret(k);
        }
        let asks = match self.p.lang {
            Lang::C => {
                matches!(here.kind, PointKind::Cond(_))
                    || self.frames.iter().any(|f| f.entered as usize == k && f.parent.is_some())
            }
            Lang::Asm => self.p.ins[((self.steps[k].pc - TEXT) / 4) as usize].fmt() == Fmt::Branch,
        };
        let next = self.span_at(k + 1).line;
        if !asks || next == 0 || next == here.span.line {
            return None;
        }
        let calls = self.frames.iter().any(|f| f.entered as usize == k && f.parent.is_some());
        let mut o = Options::new(format!("line {next}"));
        // The line this same condition led to on another round.
        if let Some(m) = (0..self.steps.len() - 1)
            .find(|m| self.steps[*m].point == self.steps[k].point && self.steps[*m].taken != self.steps[k].taken)
        {
            o.add(
                format!("line {}", self.span_at(m + 1).line),
                if self.p.lang == Lang::Asm { "branch-inverted" } else { "one-too-many" },
            );
        }
        if self.p.lang == Lang::Asm {
            let i = (self.steps[k].pc - TEXT) / 4;
            let to = i.wrapping_add_signed(self.p.ins[i as usize].imm / 4) as usize;
            if let Some(p) = self.p.meta.get(to).filter(|m| m.point > 0).map(|m| &self.p.points[m.point as usize - 1]) {
                o.add(format!("line {}", p.span.line), "branch-inverted");
            }
        }
        let mut lines: Vec<u32> = self.p.points.iter().map(|p| p.span.line).filter(|l| *l > 0).collect();
        lines.sort_unstable();
        lines.dedup();
        let after = lines.iter().copied().find(|l| *l > here.span.line);
        if let Some(l) = after {
            o.add(
                format!("line {l}"),
                if calls {
                    "call-is-a-line"
                } else if self.p.lang == Lang::Asm {
                    "branch-inverted"
                } else if self.steps[k].taken == Some(false) && self.nearly(k) {
                    "tenth-is-exact"
                } else {
                    ""
                },
            );
        }
        for l in lines.iter().copied().filter(|l| *l > here.span.line).skip(1).take(3) {
            o.add(format!("line {l}"), "");
        }
        if o.wrong.len() < 2 {
            lines.iter().rev().filter(|l| **l < here.span.line).take(2).for_each(|l| o.add(format!("line {l}"), ""));
        }
        self.seek(k + 1);
        let why = self.story(k);
        Some(Question {
            kind: Kind::Next,
            form: Form::Line,
            blind: false,
            prompt: format!("{} Which line runs after it?", self.about(k)),
            line: here.span.line,
            step: k,
            shows: k + 1,
            answer: format!("line {next}"),
            wrong: o.done(),
            why,
        })
    }

    /// Whether a condition would come out the other way if a double held 0.1 exactly.
    fn nearly(&self, k: usize) -> bool {
        let Some(e) = self.p.exprs.get(&(self.steps[k].point as usize)) else { return false };
        let truth = |idea| self.eval(e, idea).map(|v| v != 0);
        matches!((truth(None), truth(Some("tenth-is-exact"))), (Some(a), Some(b)) if a != b)
    }

    /// `ret` goes where ra says, which is not always where its author thinks.
    fn after_ret(&mut self, k: usize) -> Option<Question> {
        const OVER: &str = "none, the program is over";
        let here = self.span_at(k).line;
        let next = self.span_at(k + 1).line;
        let ra = self.reg(crate::isa::RA);
        let say = |l: u32| if l == 0 { OVER.to_string() } else { format!("line {l}") };
        let mut o = Options::new(say(next));
        o.add(OVER, "ret-knows");
        // Saying that it is the first of many times would give the answer away.
        let first = !self.steps[..k].iter().any(|s| s.point == self.steps[k].point);
        let about = if first { format!("Line {here} is about to run.") } else { self.about(k) };
        let mut lines: Vec<u32> = self.p.points.iter().map(|p| p.span.line).filter(|l| *l > 0).collect();
        lines.sort_unstable();
        lines.dedup();
        // The call itself, the line after this one, and the lines around where it lands.
        lines
            .iter()
            .filter(|l| **l + 1 == next || **l > here || **l == next + 1)
            .take(3)
            .for_each(|l| o.add(say(*l), ""));
        self.seek(k + 1);
        Some(Question {
            kind: Kind::Next,
            form: Form::Choice,
            blind: false,
            prompt: format!("{about} Which line runs after it?"),
            line: here,
            step: k,
            shows: k + 1,
            answer: say(next),
            wrong: o.done(),
            why: if next == 0 {
                "`ra` still holds the address that `main` was given at the start, so `ret` ends the program.".into()
            } else {
                format!("`ra` holds {ra:#06x}, and that is the address of line {next}. The last call put it there.")
            },
        })
    }

    fn times(&mut self, k: usize) -> Option<Question> {
        let here = self.point(k)?.clone();
        let count_of = |r: &Run, line: u32, cond: bool| {
            (0..r.steps.len() - 1)
                .filter(|i| {
                    r.point(*i).is_some_and(|p| {
                        p.span.line == line
                            && p.kind != PointKind::Resume
                            && matches!(p.kind, PointKind::Cond(_)) == cond
                    })
                })
                .count()
        };
        let loop_test = matches!(here.kind, PointKind::Cond(CondKind::For | CondKind::While));
        let line = here.span.line;
        let n = count_of(self, line, loop_test);
        let per_round = self
            .p
            .points
            .iter()
            .filter(|p| {
                p.span.line == line && p.kind != PointKind::Resume && matches!(p.kind, PointKind::Cond(_)) == loop_test
            })
            .count()
            .max(1);
        // Nobody thinks of a closing bracket as something that runs.
        if per_round != 1
            || self.p.text(here.span) == "}"
            || !(2..=30).contains(&n)
            || matches!(self.end, crate::machine::End::Steps | crate::machine::End::Loop | crate::machine::End::Time)
        {
            return None;
        }
        let mut o = Options::new(n.to_string());
        o.add((n - 1).to_string(), "one-too-many");
        o.add((n + 1).to_string(), "one-too-many");
        o.add((n * 2).to_string(), "");
        let what = self.p.text(here.span).to_string();
        let (prompt, why) = if loop_test {
            let misses = (0..self.steps.len() - 1)
                .filter(|i| self.steps[*i].point == self.steps[k].point && self.steps[*i].taken == Some(false))
                .count();
            (
                format!("In the whole run, how many times is `{what}` on line {line} tested?"),
                format!(
                    "It is tested {n} times: {} it is true and the body runs, and {} it is false and the loop ends.",
                    times_word(n - misses),
                    times_word(misses)
                ),
            )
        } else {
            (
                format!("In the whole run, how many times does line {line} run?"),
                format!("Counting every call and every round, line {line} runs {n} times."),
            )
        };
        Some(Question {
            kind: Kind::Times,
            form: Form::Number,
            blind: true,
            prompt,
            line,
            step: 0,
            shows: k,
            answer: n.to_string(),
            wrong: o.done(),
            why,
        })
    }

    // ---- assembly

    fn asm_value(&mut self, k: usize) -> Option<Question> {
        let ins = self.p.ins[((self.steps[k].pc - TEXT) / 4) as usize];
        let is_la =
            self.p.meta[((self.steps[k].pc - TEXT) / 4) as usize + 1].make != Make::Nothing && ins.op == Op::Lui;
        if ins.rd == 0
            || ins.rd == crate::isa::RA
            || ins.writes() >= F
            || matches!(
                ins.fmt(),
                Fmt::Branch | Fmt::Store | Fmt::FStore | Fmt::Sys | Fmt::J | Fmt::Jalr | Fmt::XF | Fmt::XFF
            )
            || ins.op == Op::Addi && ins.rs1 == 0
            || ins.op == Op::Lui && !is_la
        {
            return None;
        }
        let (a, b, imm) = (self.reg(ins.rs1), self.reg(ins.rs2), ins.imm);
        let was = self.reg(ins.rd);
        let show = |v: u32, r: &Run| {
            if (DATA..STACK_TOP).contains(&v) && r.reg_obj(ins.rd) != Obj::Nothing || ins.rd == crate::isa::SP {
                format!("{v:#06x}")
            } else {
                (v as i32).to_string()
            }
        };
        let mut guesses: Vec<(String, &str)> = vec![];
        if let (Fmt::R, Some((x, y))) = (ins.fmt(), self.before_call(k, ins.rs1, ins.rs2).filter(|v| *v != (a, b))) {
            let v = match ins.op {
                Op::Add => Some(x.wrapping_add(y)),
                Op::Sub => Some(x.wrapping_sub(y)),
                Op::Mul => Some(x.wrapping_mul(y)),
                _ => None,
            };
            guesses.extend(v.map(|v| ((v as i32).to_string(), "t-survives")));
        }
        match ins.op {
            Op::Lw | Op::Lh | Op::Lb | Op::Lhu | Op::Lbu if ins.rs1 != ins.rd || self.span_len(k) == 1 => {
                let at = a.wrapping_add(imm as u32);
                guesses.push((format!("{at:#06x}"), "load-gives-address"));
                if imm > 0 && ins.op == Op::Lw && self.is_set(a.wrapping_add(imm as u32 * 4), 4) {
                    guesses
                        .push(((self.peek(a.wrapping_add(imm as u32 * 4), 4) as i32).to_string(), "offset-is-index"));
                }
                if imm == 0 && self.is_set(at.wrapping_sub(4), 4) {
                    guesses.push(((self.peek(at - 4, 4) as i32).to_string(), "counts-from-one"));
                }
                if ins.op == Op::Lb && self.peek(at, 1) > 127 {
                    guesses.push((self.peek(at, 1).to_string(), "bytes-are-positive"));
                }
                // What is stored next to it.
                if ins.op == Op::Lw {
                    for n in [at.wrapping_sub(4), at + 4].into_iter().filter(|n| self.is_set(*n, 4)) {
                        guesses.push(((self.peek(n, 4) as i32).to_string(), ""));
                    }
                }
            }
            Op::Sub => guesses.push(((b.wrapping_sub(a) as i32).to_string(), "sub-backwards")),
            Op::Slli => guesses.push(((a.wrapping_mul(imm as u32) as i32).to_string(), "shift-multiplies")),
            Op::Addi if self.reg_obj(ins.rs1) != Obj::Nothing && imm % 4 == 0 => {
                guesses.push((format!("{:#06x}", a.wrapping_add(imm as u32 / 4)), "one-byte-step"))
            }
            Op::Rem | Op::Remu if b != 0 => guesses.push(((a as i32 / b as i32).to_string(), "remainder-is-quotient")),
            Op::Div if b != 0 && a as i32 > 0 && b as i32 > 0 => {
                guesses.push((((2 * a + b) / (2 * b)).to_string(), "keeps-fraction"))
            }
            _ => {}
        }
        self.seek(k + 1);
        let v = self.reg(ins.rd);
        let answer = show(v, self);
        if is_la && self.is_set(v, 4) {
            guesses.push(((self.peek(v, 4) as i32).to_string(), "la-gives-value"));
        }
        let mut o = Options::new(answer.clone());
        guesses.into_iter().for_each(|(t, i)| o.add(t, i));
        for v in [was, a, v.wrapping_add(1), v.wrapping_add(4)] {
            let place = (DATA..STACK_TOP).contains(&v);
            if place == answer.starts_with("0x") {
                o.add(if place { format!("{v:#06x}") } else { (v as i32).to_string() }, "");
            }
        }
        let name = REGS[ins.rd as usize];
        let text = self.asm_text(k);
        let why = format!("`{text}`: {}", self.asm_why(&ins, a, b, v));
        Some(Question {
            kind: Kind::Value,
            form: Form::Number,
            blind: false,
            prompt: format!("{} What does `{name}` hold after it?", self.about(k)),
            line: self.span_at(k).line,
            step: k,
            shows: k + 1,
            answer,
            wrong: o.done(),
            why,
        })
    }

    /// What two registers would hold if the last call from this function had left the t registers alone.
    fn before_call(&mut self, k: usize, a: u8, b: u8) -> Option<(u32, u32)> {
        let frame = self.steps[k].frame;
        let call = (0..k).rev().find(|m| self.steps[*m].frame == frame && self.steps[m + 1].frame != frame)?;
        let now = (self.reg(a), self.reg(b));
        self.seek(call);
        let then = (self.reg(a), self.reg(b));
        self.seek(k);
        let kept = |r: u8| REGS[r as usize].starts_with('t');
        Some((if kept(a) { then.0 } else { now.0 }, if kept(b) { then.1 } else { now.1 }))
    }

    fn span_len(&self, k: usize) -> usize {
        let i = ((self.steps[k].pc - TEXT) / 4) as usize;
        self.p.meta[i + 1..].iter().take_while(|m| m.point == 0).count() + 1
    }

    fn asm_text(&self, k: usize) -> String {
        self.p.text(self.span_at(k)).split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn asm_why(&self, ins: &crate::isa::Ins, a: u32, b: u32, v: u32) -> String {
        let n = |r: u8| REGS[r as usize];
        let (x, y) = (a as i32, b as i32);
        match ins.fmt() {
            Fmt::Load => {
                let at = a.wrapping_add(ins.imm as u32);
                let place = match self.whose(at) {
                    Some(w) if w.starts_with("the ") => format!(", which is in {w}"),
                    Some(w) => format!(", which is {}", place(&w)),
                    None => String::new(),
                };
                format!(
                    "`{}` holds {a:#06x}. Adding {} gives {at:#06x}{place}, and {} is stored there.",
                    n(ins.rs1),
                    ins.imm,
                    v as i32
                )
            }
            Fmt::R if ins.rs1 != ins.rs2 => {
                format!("`{}` is {x} and `{}` is {y}, so `{}` becomes {}.", n(ins.rs1), n(ins.rs2), n(ins.rd), v as i32)
            }
            Fmt::U => format!("`{}` becomes the address of the label, {v:#06x}.", n(ins.rd)),
            _ if self.reg_obj(ins.rd) != Obj::Nothing || ins.rd == crate::isa::SP => {
                format!("`{}` is {a:#06x}, so `{}` becomes {v:#06x}.", n(ins.rs1), n(ins.rd))
            }
            _ => format!("`{}` is {x}, so `{}` becomes {}.", n(ins.rs1), n(ins.rd), v as i32),
        }
    }

    fn asm_changes(&mut self, k: usize) -> Option<Question> {
        let ins = self.p.ins[((self.steps[k].pc - TEXT) / 4) as usize];
        if ins.fmt() != Fmt::Store {
            return None;
        }
        let at = self.reg(ins.rs1).wrapping_add(ins.imm as u32);
        let mem = |a: u32| match self.whose(a) {
            Some(n) if !n.contains(' ') => format!("{n}, at {a:#06x}"),
            _ => format!("the word at {a:#06x}"),
        };
        let mut o = Options::new(mem(at));
        o.add(REGS[ins.rs2 as usize], "store-is-load");
        o.add(REGS[ins.rs1 as usize], "");
        if ins.imm != 0 {
            o.add(mem(at.wrapping_add(ins.imm as u32 * 3)), "offset-is-index");
        } else {
            o.add(mem(at + 4), "");
        }
        Some(Question {
            kind: Kind::Changes,
            form: Form::Choice,
            blind: false,
            prompt: format!(
                "{} `{}` holds {:#06x}. What does this line change?",
                self.about(k),
                REGS[ins.rs1 as usize],
                self.reg(ins.rs1)
            ),
            line: self.span_at(k).line,
            step: k,
            shows: k + 1,
            answer: mem(at),
            wrong: o.done(),
            why: format!(
                "`{}`: it copies `{}` into memory at `{}` + {}. No register changes.",
                self.asm_text(k),
                REGS[ins.rs2 as usize],
                REGS[ins.rs1 as usize],
                ins.imm
            ),
        })
    }

    // ---- working things out, rightly or wrongly

    /// Names of the variables that can be seen from step `k`.
    /// The block handed to `realloc`, as a pointer and where it came from.
    fn resized(&self, e: &Expr) -> Option<(u32, Obj)> {
        let EK::Call { f, args, .. } = &find_call(e)?.k else { return None };
        let EK::Func(i) = f.k else { return None };
        let at = self
            .address_of(strip_cast(args.first()?))
            .filter(|_| self.p.unit.as_ref().is_some_and(|u| u.fns[i].name == "realloc"))?;
        Some((self.peek(at, 4), self.peek_obj(at)))
    }

    fn names_in_view(&self, k: usize) -> Vec<String> {
        let visible = self.visible_at(k);
        let chain = self.chain(k);
        let Some(top) = chain.last().map(|i| &self.frames[*i as usize]) else { return vec![] };
        let mut names: Vec<String> = self.p.funcs[top.func]
            .locals
            .iter()
            .enumerate()
            .filter(|(i, l)| visible >> i & 1 == 1 && !l.hidden && !matches!(l.ty, Ty::Struct(_)))
            .map(|(_, l)| l.name.clone())
            .collect();
        names.reverse();
        if let Some(up) = chain.iter().rev().nth(1).map(|i| &self.frames[*i as usize]) {
            let f = &self.p.funcs[up.func];
            names.extend(
                f.locals.iter().filter(|l| !l.hidden && l.ty.is_int()).map(|l| format!("{} in {}", l.name, f.name)),
            );
        }
        names
    }

    fn name_at(&self, e: &Expr) -> Option<String> {
        match &e.k {
            EK::Local(i) => {
                let f = self.frames.get(self.steps[self.at].frame as usize)?;
                self.p.funcs[f.func].locals.get(*i).map(|l| l.name.clone())
            }
            EK::Global(i) => self.p.globals.get(*i).map(|g| g.name.clone()),
            _ => Some(self.p.text(e.sp).to_string()),
        }
    }

    /// The variable whose value a local was last given, if the last thing stored in it was a copy.
    fn copied_from(&self, local: usize) -> Option<Expr> {
        let frame = self.steps[self.at].frame;
        let (_, rhs) = (0..self.at)
            .rev()
            .filter(|k| self.steps[*k].frame == frame)
            .find_map(|k| self.stored(k).filter(|(l, _)| matches!(l.k, EK::Local(i) if i == local)))?;
        rhs.filter(|r| matches!(r.k, EK::Local(_)) && r.ty.is_int()).cloned()
    }

    /// Where an expression's value is kept, at the moment the machine shows.
    fn address_of(&self, e: &Expr) -> Option<u32> {
        self.address_with(e, None)
    }

    fn address_with(&self, e: &Expr, idea: Option<&str>) -> Option<u32> {
        match &e.k {
            EK::Local(i) => {
                let f = self.frames.get(self.steps[self.at].frame as usize)?;
                Some(f.top.wrapping_add(self.p.funcs[f.func].locals.get(*i)?.off as u32))
            }
            EK::Global(i) => Some(self.p.globals.get(*i)?.addr),
            EK::Str(i) => Some(self.p.strings.get(*i)?.0),
            EK::Member(x, off) => Some(self.address_with(x, idea)? + off),
            EK::Deref(p) => self.eval(p, idea).map(|v| v as u32),
            _ => None,
        }
    }

    /// The value of an expression at this moment. With an idea, the value someone who holds it
    /// would work out. `None` when it cannot be told without running, or the idea has no say.
    fn eval(&self, e: &Expr, idea: Option<&str>) -> Option<i64> {
        let is = |i: &str| idea == Some(i);
        let ev = |x: &Expr| self.eval(x, idea);
        let v = match &e.k {
            EK::Num(v) => {
                let t = self.p.text(e.sp);
                match t.strip_prefix('\'').and_then(|t| t.bytes().next()) {
                    Some(c) if is("digit-is-number") && c.is_ascii_digit() => (c - b'0') as i64,
                    _ => *v,
                }
            }
            EK::Local(_) | EK::Global(_) | EK::Member(..) | EK::Deref(_) => {
                if let (EK::Local(i), true) = (&e.k, is("stays-linked")) {
                    if let Some(from) = self.copied_from(*i) {
                        return self.eval(&from, None);
                    }
                }
                if let (EK::Deref(p), true) = (&e.k, is("address-for-value")) {
                    // Reads the pointer and stops there.
                    if !matches!(p.k, EK::PtrAdd { .. } | EK::Decay(_)) {
                        return self.eval(p, None);
                    }
                }
                let at = self.address_with(e, idea)?;
                let size = e.ty.size(&self.p.structs).min(4);
                if !self.is_set(at, size) {
                    return None;
                }
                let v = self.peek(at, size);
                match e.ty {
                    Ty::Char if is("digit-is-number") && (v as u8).is_ascii_digit() => (v as u8 - b'0') as i64,
                    Ty::Char | Ty::SChar if !is("bytes-are-positive") => v as i8 as i64,
                    Ty::Short => v as i16 as i64,
                    Ty::Int => v as i32 as i64,
                    _ => v as i64,
                }
            }
            EK::Addr(x) => {
                if is("value-for-address") && x.ty.is_int() {
                    return self.eval(x, None);
                }
                self.address_with(x, idea)? as i64
            }
            EK::Decay(x) => self.address_with(x, idea)? as i64,
            EK::Neg(x) => -ev(x)?,
            EK::BitNot(x) => !ev(x)?,
            EK::LogNot(x) => (ev(x)? == 0) as i64,
            EK::Cast(x) if x.ty.is_real() => {
                let v = self.eval_real(x, idea)?;
                let v = match idea {
                    Some("cast-rounds") => v.round(),
                    Some("tenth-is-exact") => (v as f32).trunc() as f64,
                    _ => v.trunc(),
                };
                Some(v).filter(|v| (-2147483648.0..=4294967295.0).contains(v))? as i64
            }
            EK::Cast(x) => {
                let v = ev(x)?;
                if is("never-wraps") {
                    v
                } else {
                    match e.ty {
                        Ty::Bool => (v != 0) as i64,
                        Ty::Char | Ty::SChar => v as i8 as i64,
                        Ty::UChar => v as u8 as i64,
                        Ty::Short => v as i16 as i64,
                        Ty::UShort => v as u16 as i64,
                        Ty::Int => v as i32 as i64,
                        _ => v as u32 as i64,
                    }
                }
            }
            EK::PtrAdd { p, i, scale, sub } => {
                let (b, n) = (ev(p)?, ev(i)?);
                let n = if is("counts-from-one") && matches!(p.k, EK::Decay(_)) { n - 1 } else { n };
                let by = n * if is("one-byte-step") && *scale > 1 { 1 } else { *scale as i64 };
                b + if *sub { -by } else { by }
            }
            EK::PtrDiff { a, b, scale } => {
                let d = ev(a)? - ev(b)?;
                if is("one-byte-step") {
                    d
                } else {
                    d / *scale as i64
                }
            }
            EK::LogAnd(a, b) => {
                let (x, y) = (ev(a)?, ev(b)?);
                if is("and-gives-value") {
                    if x != 0 {
                        y
                    } else {
                        x
                    }
                } else {
                    (x != 0 && y != 0) as i64
                }
            }
            EK::LogOr(a, b) => {
                let (x, y) = (ev(a)?, ev(b)?);
                if is("and-gives-value") {
                    if x != 0 {
                        x
                    } else {
                        y
                    }
                } else {
                    (x != 0 || y != 0) as i64
                }
            }
            EK::Cond(c, x, y) => {
                if ev(c)? != 0 {
                    ev(x)?
                } else {
                    ev(y)?
                }
            }
            EK::IncDec { lhs, delta, post } => {
                let v = self.eval(lhs, None)?;
                if *post && !is("new-value-first") {
                    v
                } else {
                    v + *delta as i64
                }
            }
            EK::AssignOp { calc, .. } if calc.is_real() => self.eval_real(e, idea)?.trunc() as i64,
            EK::AssignOp { op, lhs, rhs, .. } => self.arith(*op, ev(lhs)?, ev(rhs)?, lhs.ty.is_unsigned(), idea)?,
            EK::Bin(op, a, b) if a.ty.is_real() => {
                let (x, y) = (self.eval_real(a, idea)?, self.eval_real(b, idea)?);
                let (x, y) = if is("tenth-is-exact") { (x as f32 as f64, y as f32 as f64) } else { (x, y) };
                (match op {
                    BinOp::Lt => x < y,
                    BinOp::Le => x <= y,
                    BinOp::Gt => x > y,
                    BinOp::Ge => x >= y,
                    BinOp::Eq => x == y,
                    _ => x != y,
                }) as i64
            }
            EK::Bin(op, a, b) => {
                // a + b * c, taken in the order it is written.
                if let (true, BinOp::Add | BinOp::Sub, EK::Bin(inner @ (BinOp::Mul | BinOp::Div | BinOp::Rem), x, y)) =
                    (is("left-to-right"), op, &b.k)
                {
                    if !self.grouped(b) {
                        let first = self.arith(*op, ev(a)?, ev(x)?, false, None)?;
                        return self.arith(*inner, first, ev(y)?, false, None);
                    }
                }
                self.arith(*op, ev(a)?, ev(b)?, a.ty == Ty::UInt, idea)?
            }
            _ => return None,
        };
        Some(v)
    }

    fn grouped(&self, e: &Expr) -> bool {
        self.p.unit.as_ref().is_some_and(|u| u.grouped.contains(&e.sp))
    }

    /// The same for a number with a fraction. A whole number is taken as one.
    fn eval_real(&self, e: &Expr, idea: Option<&str>) -> Option<f64> {
        if !e.ty.is_real() {
            if let (Some("keeps-fraction"), EK::Bin(op, a, b)) = (idea, &e.k) {
                if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div) && e.ty.is_int() {
                    return real_arith(*op, self.eval_real(a, idea)?, self.eval_real(b, idea)?);
                }
            }
            return self.eval(e, idea).map(|v| v as f64);
        }
        let ev = |x: &Expr| self.eval_real(x, idea);
        let v = match &e.k {
            EK::Real(v) => *v,
            EK::Local(_) | EK::Global(_) | EK::Member(..) | EK::Deref(_) => {
                let at = self.address_with(e, idea)?;
                if !self.is_set(at, e.ty.size(&self.p.structs)) {
                    return None;
                }
                match e.ty {
                    Ty::Float => f32::from_bits(self.peek(at, 4)) as f64,
                    _ => f64::from_bits(self.peek_wide(at)),
                }
            }
            EK::Neg(x) => -ev(x)?,
            EK::Cast(x) => ev(x)?,
            EK::Cond(c, x, y) => {
                if self.eval(c, idea)? != 0 {
                    ev(x)?
                } else {
                    ev(y)?
                }
            }
            EK::AssignOp { op, lhs, rhs, .. } => real_arith(*op, ev(lhs)?, ev(rhs)?)?,
            EK::IncDec { lhs, delta, post } => {
                let by = if *post && idea != Some("new-value-first") { 0.0 } else { *delta as f64 };
                self.eval_real(lhs, None)? + by
            }
            EK::Bin(op, a, b) => {
                if let (Some("left-to-right"), BinOp::Add | BinOp::Sub, EK::Bin(inner, x, y)) = (idea, op, &b.k) {
                    if matches!(inner, BinOp::Mul | BinOp::Div) && !self.grouped(b) {
                        return real_arith(*inner, real_arith(*op, ev(a)?, ev(x)?)?, ev(y)?);
                    }
                }
                real_arith(*op, ev(a)?, ev(b)?)?
            }
            _ => return None,
        };
        Some(if e.ty == Ty::Float { v as f32 as f64 } else { v }).filter(|v| v.is_finite())
    }

    /// The value of an expression as a variable of type `ty` shows it.
    fn written(&self, e: &Expr, ty: &Ty) -> Option<String> {
        if ty.is_real() {
            self.eval_real(e, None).map(|v| show_real(v, *ty == Ty::Float))
        } else if e.ty.is_real() {
            self.eval_real(e, None).map(|v| show_value(ty, v.trunc() as i64 as u32))
        } else {
            self.eval(e, None).map(|v| show_value(ty, v as u32))
        }
    }

    fn arith(&self, op: BinOp, a: i64, b: i64, unsigned: bool, idea: Option<&str>) -> Option<i64> {
        let is = |i: &str| idea == Some(i);
        let (a, b) = if unsigned && !is("minus-is-small") {
            (a as u32 as i64, b as u32 as i64)
        } else if unsigned {
            (a as i32 as i64, b as i32 as i64)
        } else {
            (a, b)
        };
        let v = match op {
            BinOp::Add => a + b,
            BinOp::Sub => a - b,
            BinOp::Mul => a.wrapping_mul(b),
            BinOp::Div | BinOp::Rem if b == 0 => return None,
            BinOp::Div if is("keeps-fraction") && a > 0 && b > 0 => (2 * a + b) / (2 * b),
            BinOp::Div => a / b,
            BinOp::Rem if is("remainder-is-quotient") => a / b,
            BinOp::Rem => a % b,
            BinOp::And if is("bits-are-logic") => (a != 0 && b != 0) as i64,
            BinOp::Or if is("bits-are-logic") => (a != 0 || b != 0) as i64,
            BinOp::And => a & b,
            BinOp::Or => a | b,
            BinOp::Xor if is("hat-is-power") => a.checked_pow(u32::try_from(b).ok()?)?,
            BinOp::Xor => a ^ b,
            BinOp::Shl if is("shift-multiplies") => a * b,
            BinOp::Shl => a << (b & 31),
            BinOp::Shr => a >> (b & 31),
            BinOp::Lt => (a < b) as i64,
            BinOp::Le => (a <= b) as i64,
            BinOp::Gt => (a > b) as i64,
            BinOp::Ge => (a >= b) as i64,
            BinOp::Eq => (a == b) as i64,
            BinOp::Ne => (a != b) as i64,
        };
        Some(match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul if is("never-wraps") => v,
            _ if unsigned => v as u32 as i64,
            _ => v as i32 as i64,
        })
    }
}

fn real_arith(op: BinOp, a: f64, b: f64) -> Option<f64> {
    Some(match op {
        BinOp::Add => a + b,
        BinOp::Sub => a - b,
        BinOp::Mul => a * b,
        BinOp::Div => a / b,
        _ => return None,
    })
}

/// A number that somebody can work out and type.
fn short(s: &str) -> bool {
    s.starts_with("0x") || !s.contains('e') && s.split_once('.').is_none_or(|(_, after)| after.len() <= 3)
}

/// A place in a sentence. Its name is code, and the words around the name are not.
pub(crate) fn place(s: &str) -> String {
    if let Some(of) = s.strip_prefix("just past the end of ") {
        return format!("just past the end of {}", place(of));
    }
    let (name, owner) = s.split_once(" in ").map_or((s, ""), |(n, o)| (n, o));
    match (name.contains(' '), owner) {
        // Heap blocks have no name, only a description.
        (true, _) => s.to_string(),
        (_, "") => format!("`{name}`"),
        (_, o) if o.contains(' ') => format!("`{name}` in {o}"),
        (_, o) => format!("`{name}` in `{o}`"),
    }
}

fn times_word(n: usize) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{n} times"),
    }
}

fn index_in(name: &str) -> Option<u32> {
    name.strip_suffix(']')?.rsplit('[').next()?.parse().ok()
}

fn strip_cast(e: &Expr) -> &Expr {
    match &e.k {
        EK::Cast(x) => strip_cast(x),
        _ => e,
    }
}

/// The pointer variable an lvalue goes through: `p` in `*p`, `p->x` and `p[i]`.
fn reached_through(e: &Expr) -> Option<&Expr> {
    match &e.k {
        EK::Member(x, _) => reached_through(x),
        EK::Deref(p) => match &p.k {
            EK::Local(_) | EK::Global(_) => Some(p),
            EK::PtrAdd { p, .. } if matches!(p.k, EK::Local(_) | EK::Global(_)) => Some(p),
            _ => None,
        },
        _ => None,
    }
}

fn find_call(e: &Expr) -> Option<&Expr> {
    match &e.k {
        EK::Call { .. } => Some(e),
        EK::Assign(_, r) | EK::Cast(r) => find_call(r),
        _ => None,
    }
}
