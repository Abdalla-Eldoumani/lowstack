//! Finds what C leaves open: two parts of one expression whose result depends on which of them is
//! worked out first. Lowstack takes the left one, and other compilers choose for themselves.

use crate::ast::*;
use crate::parser::join;
use crate::Problem;
use std::collections::BTreeSet;

/// A piece of memory, as far as the source has a name for it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Place {
    /// A variable of the function, or one that every function can see.
    Own(usize),
    Shared(usize),
    /// Whatever the pointer in such a variable leads to. In what is known about a function, the
    /// number is that of a parameter.
    PastOwn(usize),
    PastShared(usize),
    /// What is printed, and what is typed in.
    Output,
    Input,
}
use Place::*;

type Places = BTreeSet<Place>;

#[derive(Clone, Default, PartialEq)]
struct Use {
    reads: Places,
    changes: Places,
    /// Counted up or down, with nobody looking at the result: two of those can go in any order.
    counts: Places,
}

impl Use {
    fn add(&mut self, o: &Use) {
        self.reads.extend(&o.reads);
        self.changes.extend(&o.changes);
        self.counts.extend(&o.counts);
    }

    /// Something that comes out differently when the two change places.
    fn clash(&self, o: &Use) -> Option<Place> {
        let one = |a: &Use, b: &Use| {
            let late = a.changes.iter().find(|p| [&b.reads, &b.changes, &b.counts].iter().any(|s| s.contains(p)));
            late.or_else(|| a.counts.iter().find(|p| b.reads.contains(p))).copied()
        };
        one(self, o).or_else(|| one(o, self))
    }
}

/// What working out an expression does.
#[derive(Clone, Default)]
struct Parts {
    /// By itself. Of the changes only those of whole variables, because `a[i]` and `a[j]` may differ.
    own: Use,
    /// Through the functions it calls.
    called: Use,
    /// Changes that may still be on their way when the value is there already.
    loose: Places,
    /// Everything it stores to, elements too.
    stores: Places,
}

impl Parts {
    fn add(&mut self, o: Parts) {
        self.own.add(&o.own);
        self.called.add(&o.called);
        self.loose.extend(o.loose);
        self.stores.extend(o.stores);
    }
    fn with(mut self, o: Parts) -> Parts {
        self.add(o);
        self
    }
    fn all(&self) -> Use {
        let mut u = self.own.clone();
        u.add(&self.called);
        u
    }
}

struct Checker<'a> {
    unit: &'a Unit,
    /// What each function does to things outside of it.
    known: Vec<Use>,
    locals: &'a [Local],
    /// The line on which the statement being read starts.
    line: u32,
    found: Vec<Problem>,
    lines: Vec<u32>,
}

/// The places in a program where the order matters and C does not fix it, and the lines on which
/// those statements start.
pub fn check(unit: &Unit) -> (Vec<Problem>, Vec<u32>) {
    let known = vec![Use::default(); unit.fns.len()];
    let mut c = Checker { unit, known, locals: &[], line: 0, found: vec![], lines: vec![] };
    // Functions call each other, so go around until nothing new turns up.
    for _ in 0..8 {
        c.found.clear();
        c.lines.clear();
        let before = c.known.clone();
        for f in &unit.funcs {
            c.function(f);
        }
        if c.known == before {
            break;
        }
    }
    (c.found, c.lines)
}

/// The memory that something with a place in memory occupies.
fn place(e: &Expr) -> Option<Place> {
    match &e.k {
        EK::Local(i) => Some(Own(*i)),
        EK::Global(i) => Some(Shared(*i)),
        EK::Member(x, _) => place(x),
        EK::Deref(p) => target(p),
        _ => None,
    }
}

/// The memory a pointer leads to.
fn target(p: &Expr) -> Option<Place> {
    match &p.k {
        EK::Decay(x) | EK::Addr(x) => place(x),
        EK::PtrAdd { p, .. } => target(p),
        EK::Cast(x) | EK::IncDec { lhs: x, .. } => target(x),
        EK::Local(_) | EK::Global(_) | EK::Deref(_) | EK::Member(..) => place(p).map(|p| match p {
            Own(i) => PastOwn(i),
            Shared(i) => PastShared(i),
            p => p,
        }),
        _ => None,
    }
}

/// What a library function does with what its arguments lead to.
fn library(name: &str, args: usize) -> Use {
    let past = |from: usize, to: usize| (from..to.max(from)).map(PastOwn);
    let (first_changed, last_changed) = match name {
        "strcpy" | "strncpy" | "strcat" | "strncat" | "strtok" | "memcpy" | "memmove" | "memset" | "sprintf"
        | "snprintf" | "fgets" | "qsort" => (0, 1),
        "scanf" => (1, args),
        "sscanf" | "fscanf" => (2, args),
        _ => (0, 0),
    };
    let mut u = Use { reads: past(0, args).collect(), ..Use::default() };
    u.changes.extend(past(first_changed, last_changed));
    match name {
        "printf" | "fprintf" | "puts" | "fputs" | "putchar" | "putc" | "fputc" | "fwrite" | "perror" => {
            u.changes.insert(Output);
        }
        "scanf" | "fscanf" | "getchar" | "getc" | "fgetc" | "fgets" => {
            u.changes.insert(Input);
        }
        _ => {}
    }
    u
}

impl<'a> Checker<'a> {
    fn function(&mut self, f: &'a Function) {
        self.locals = &f.locals;
        let mut does = Use::default();
        f.body.iter().for_each(|s| self.statement(s, &mut does));
        // Its own variables are gone when it returns. What its parameters point to is not.
        let outside = |s: &Places| -> Places {
            s.iter()
                .filter_map(|p| match p {
                    Own(_) => None,
                    PastOwn(i) => f.params.iter().position(|q| q == i).map(PastOwn),
                    p => Some(*p),
                })
                .collect()
        };
        self.known[f.sym] =
            Use { reads: outside(&does.reads), changes: outside(&does.changes), counts: outside(&does.counts) };
    }

    fn statement(&mut self, s: &Stmt, does: &mut Use) {
        self.line = s.sp.line;
        match &s.k {
            SK::Expr(e) => self.alone(e, does),
            SK::Decl { init, .. } => init.iter().for_each(|i| self.whole(&i.e, does)),
            SK::If(c, a, b) => {
                self.whole(c, does);
                self.statement(a, does);
                b.iter().for_each(|b| self.statement(b, does));
            }
            SK::While(c, b) | SK::DoWhile(b, c) | SK::Switch(c, b) => {
                self.whole(c, does);
                self.statement(b, does);
            }
            SK::For(first, c, step, b) => {
                first.iter().for_each(|s| self.statement(s, does));
                c.iter().for_each(|c| self.whole(c, does));
                step.iter().for_each(|e| self.alone(e, does));
                self.statement(b, does);
            }
            SK::Return(e) => e.iter().for_each(|e| self.whole(e, does)),
            SK::Block(b, _) => b.iter().for_each(|s| self.statement(s, does)),
            _ => {}
        }
    }

    /// An expression whose value nobody uses.
    fn alone(&mut self, e: &Expr, does: &mut Use) {
        let (counter, by) = match &e.k {
            EK::IncDec { lhs, .. } => (place(lhs), None),
            EK::AssignOp { op: BinOp::Add | BinOp::Sub, lhs, rhs, .. } => (place(lhs), Some(rhs)),
            _ => (None, None),
        };
        match counter {
            Some(p @ Shared(_)) => {
                by.iter().for_each(|e| self.whole(e, does));
                does.counts.insert(p);
            }
            _ => self.whole(e, does),
        }
    }

    fn whole(&mut self, e: &Expr, does: &mut Use) {
        let p = self.look(e);
        does.add(&p.called);
        does.reads.extend(&p.own.reads);
        does.changes.extend(&p.stores);
    }

    /// Works out the address of something, without reading it.
    fn address(&mut self, e: &Expr) -> Parts {
        match &e.k {
            EK::Local(_) | EK::Global(_) => Parts::default(),
            EK::Member(x, _) => self.address(x),
            EK::Deref(p) => self.look(p),
            _ => self.look(e),
        }
    }

    fn look(&mut self, e: &Expr) -> Parts {
        match &e.k {
            EK::Num(_) | EK::Real(_) | EK::Str(_) | EK::Func(_) => Parts::default(),
            EK::Local(_) | EK::Global(_) | EK::Deref(_) | EK::Member(..) => {
                let mut p = self.address(e);
                p.own.reads.extend(place(e));
                p
            }
            EK::Neg(x) | EK::BitNot(x) | EK::LogNot(x) | EK::Cast(x) => self.look(x),
            EK::Addr(x) | EK::Decay(x) => self.address(x),
            EK::Bin(op, l, r) => {
                let (a, b) = (self.look(l), self.look(r));
                let turns = !matches!(op, BinOp::Add | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor);
                if !self.apart(&a, &b, e.sp) && turns && a.called.clash(&b.called).is_some_and(|p| p != Output) {
                    self.calls(join(l.sp, r.sp), "another compiler may start with the right one");
                }
                a.with(b)
            }
            EK::PtrAdd { p, i, .. } | EK::PtrDiff { a: p, b: i, .. } => {
                let (a, b) = (self.look(p), self.look(i));
                self.apart(&a, &b, e.sp);
                a.with(b)
            }
            // The left side is finished before the right one starts.
            EK::LogAnd(l, r) | EK::LogOr(l, r) | EK::Comma(l, r) => {
                let mut a = self.look(l);
                a.loose.clear();
                let b = self.look(r);
                a.with(b)
            }
            EK::Cond(c, x, y) => {
                let mut a = self.look(c);
                a.loose.clear();
                a.with(self.look(x)).with(self.look(y))
            }
            EK::Assign(l, r) => {
                let (a, b) = (self.address(l), self.look(r));
                self.apart(&a, &b, e.sp);
                self.store(l, a, b, e.sp)
            }
            EK::AssignOp { lhs, rhs, .. } => {
                let (a, b) = (self.look(lhs), self.look(rhs));
                self.apart(&a, &b, e.sp);
                self.store(lhs, a, b, e.sp)
            }
            EK::IncDec { lhs, .. } => {
                let a = self.look(lhs);
                self.store(lhs, a, Parts::default(), e.sp)
            }
            EK::Literal { init, .. } => {
                let mut p = Parts::default();
                init.iter().for_each(|i| p.add(self.look(&i.e)));
                p
            }
            EK::Call { f, args, .. } => self.call(f, args),
        }
    }

    /// The end of `l = r`, when the value goes in.
    fn store(&mut self, l: &Expr, mut a: Parts, b: Parts, sp: Span) -> Parts {
        a.add(b);
        let p = place(l);
        a.stores.extend(p);
        if let (Some(p), EK::Local(_) | EK::Global(_)) = (p, &l.k) {
            if a.loose.contains(&p) {
                let n = self.name(p);
                self.tell(sp, format!("{n} is changed twice here, and C does not say which change comes last."));
            }
            a.own.changes.insert(p);
            a.loose.insert(p);
        }
        a
    }

    fn call(&mut self, f: &Expr, args: &[Expr]) -> Parts {
        let looked: Vec<Parts> = args.iter().map(|a| self.look(a)).collect();
        for j in 1..looked.len() {
            for i in 0..j {
                let sp = join(args[i].sp, args[j].sp);
                if self.apart(&looked[i], &looked[j], sp) {
                    continue;
                }
                if looked[i].all().clash(&looked[j].all()).is_some() {
                    self.calls(sp, "GCC on a PC often starts with the right one");
                }
            }
        }
        let mut p = self.look(f);
        looked.into_iter().for_each(|a| p.add(a));
        // By the time the function runs, its arguments are there and their changes are made.
        p.loose.clear();
        if let EK::Func(i) = f.k {
            let sym = &self.unit.fns[i];
            let does = if sym.lib { library(&sym.name, args.len()) } else { self.known[i].clone() };
            let here = |s: &Places| -> Places {
                let arg = |p: &Place| match p {
                    PastOwn(k) => args.get(*k).and_then(target),
                    p => Some(*p),
                };
                s.iter().filter_map(arg).collect()
            };
            p.called.add(&Use { reads: here(&does.reads), changes: here(&does.changes), counts: here(&does.counts) });
        }
        p
    }

    /// Says so when one side changes a variable that the other side uses.
    fn apart(&mut self, a: &Parts, b: &Parts, sp: Span) -> bool {
        let Some(p) = a.own.clash(&b.own) else { return false };
        let n = self.name(p);
        let twice = a.own.changes.contains(&p) && b.own.changes.contains(&p);
        self.tell(
            sp,
            if twice {
                format!("{n} is changed twice here, and C does not say which change comes last.")
            } else {
                format!("{n} is changed here and also used, and C does not say what comes first.")
            },
        );
        true
    }

    fn tell(&mut self, sp: Span, message: String) {
        self.note(sp, message, "Another compiler can get another result. Put the change on a line of its own.".into());
    }

    fn calls(&mut self, sp: Span, others: &str) {
        self.note(
            sp,
            "C does not say which of these two is worked out first.".into(),
            format!("Here it is the left one, and {others}. If the order matters, give each a line of its own."),
        );
    }

    /// One note for a line is enough.
    fn note(&mut self, sp: Span, message: String, hint: String) {
        if self.found.last().is_none_or(|f| f.line != sp.line) {
            self.found.push(Problem::new(sp.line, sp.col, sp.len, message).hint(hint));
            self.lines.extend([sp.line, self.line]);
        }
    }

    fn name(&self, p: Place) -> String {
        match p {
            Own(i) => self.locals[i].name.clone(),
            Shared(i) => self.unit.globals[i].name.clone(),
            _ => "This".into(),
        }
    }
}
