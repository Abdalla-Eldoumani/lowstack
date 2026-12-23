//! Rewrites a program into what someone with a wrong idea believes it says. Compiling and running
//! the result gives the answer that person would give. The ideas that concern calls and copies
//! are acted out in `codegen`; the ones about a single expression or loop are here.

use crate::ast::*;
use crate::libc;
use crate::types::Ty;

/// Every idea that can be acted out, here or in the code generator.
pub const TWISTS: [&str; 39] = [
    "only-what-it-names",
    "stays-inside",
    "locals-last",
    "mine-after-free",
    "free-clears",
    "starts-over",
    "by-reference",
    "never-reaches",
    "stays-linked",
    "all-at-once",
    "arrow-copies-value",
    "counts-from-one",
    "new-value-first",
    "keeps-fraction",
    "tenth-is-exact",
    "cast-rounds",
    "left-to-right",
    "bits-are-logic",
    "hat-is-power",
    "remainder-is-quotient",
    "adds-is-sets",
    "never-wraps",
    "minus-is-small",
    "big-end-first",
    "one-too-many",
    "equals-asks",
    "between",
    "every-else-runs",
    "case-stops",
    "break-is-continue",
    "both-sides-run",
    "bits-come-first",
    "starts-fresh",
    "text-compares",
    "same-is-one",
    "counts-the-zero",
    "star-plus",
    "columns-first",
    "bytes-are-positive",
];

/// The unit as the idea reads it, or nothing when the idea has nothing to say about it.
pub fn rewrite(u: &Unit, idea: &str, src: &str) -> Option<Unit> {
    if matches!(
        idea,
        "only-what-it-names"
            | "stays-inside"
            | "locals-last"
            | "mine-after-free"
            | "by-reference"
            | "never-reaches"
            | "stays-linked"
            | "all-at-once"
    ) {
        return Some(u.clone());
    }
    if matches!(idea, "cast-rounds" | "tenth-is-exact") {
        return (src.contains("double") || src.contains("float")).then(|| u.clone());
    }
    if idea == "bytes-are-positive" {
        return src.contains("char").then(|| u.clone());
    }
    if idea == "big-end-first" {
        // Numbers among the globals are laid out before the program starts, so leave those programs alone.
        let plain = u
            .globals
            .iter()
            .all(|g| g.data.iter().all(|b| *b == 0) || g.ty.pointee().is_some_and(|t| t.size(&[]) == 1));
        return (plain && src.contains("char *)")).then(|| u.clone());
    }
    let mut u = u.clone();
    let mut called = |name: &str| {
        u.fns.iter().position(|f| f.lib && f.name == name).or_else(|| {
            (idea == "text-compares" && name == "strcmp").then(|| {
                let f = &libc::LIB[libc::index(name).expect("listed")];
                let ty = libc::ty(f, &Ty::Void);
                u.fns.push(FnSym { name: name.into(), ty, lib: true, defined: true, line: 0 });
                u.fns.len() - 1
            })
        })
    };
    let (free, strlen, strcmp) = (called("free"), called("strlen"), called("strcmp"));
    let mut t = Twist { grouped: u.grouped.clone(), free, strlen, strcmp, ..Twist::new(idea) };
    let (globals, fns) = (&u.globals, &u.fns);
    for f in &mut u.funcs {
        if idea == "starts-fresh" {
            // The variables are set again before the first line of every call.
            for (i, g) in globals.iter().enumerate() {
                let start = g.data.iter().rev().fold(0i64, |v, b| v << 8 | *b as i64);
                if g.within == Some(f.sym) && g.ty.is_int() && g.relocs.is_empty() {
                    let sp = Span::default();
                    let var = Expr { k: EK::Global(i), ty: g.ty.clone(), sp };
                    let set = EK::Assign(Box::new(var), Box::new(Expr { k: EK::Num(start), ty: g.ty.clone(), sp }));
                    f.body.insert(0, Stmt { k: SK::Expr(Expr { k: set, ty: g.ty.clone(), sp }), sp });
                    t.changed = fns[f.sym].name != "main";
                }
            }
        }
        if idea == "never-wraps" {
            // Small variables get all the room of an int.
            t.wide = f.locals.iter().map(|l| l.ty.is_int() && !matches!(l.ty, Ty::Int | Ty::UInt | Ty::Bool)).collect();
            f.locals.iter_mut().zip(&t.wide).filter(|(_, w)| **w).for_each(|(l, _)| l.ty = Ty::Int);
        }
        if idea == "starts-over" {
            // The call to itself comes last, as if it were a jump back to the top.
            let me = f.sym;
            let own = |s: &Stmt| matches!(&s.k, SK::Expr(Expr { k: EK::Call { f, .. }, .. }) if matches!(f.k, EK::Func(i) if i == me));
            if let Some(i) = f.body.iter().position(own).filter(|i| i + 1 < f.body.len()) {
                let call = f.body.remove(i);
                f.body.push(call);
                t.changed = true;
            }
        }
        f.body.iter_mut().for_each(|s| t.stmt(s));
    }
    t.changed.then_some(u)
}

/// A single expression the way someone with an idea reads it, or nothing if that makes no difference.
pub fn reread(e: &Expr, idea: &str, grouped: &[Span]) -> Option<Expr> {
    let mut e = e.clone();
    let mut t = Twist { grouped: grouped.to_vec(), ..Twist::new(idea) };
    t.expr(&mut e);
    t.changed.then_some(e)
}

struct Twist<'a> {
    idea: &'a str,
    grouped: Vec<Span>,
    changed: bool,
    free: Option<usize>,
    strlen: Option<usize>,
    strcmp: Option<usize>,
    wide: Vec<bool>,
    /// Inside a switch, where `break` belongs to the switch and not to a loop.
    in_switch: bool,
}

impl Twist<'_> {
    fn new(idea: &str) -> Twist<'_> {
        Twist {
            idea,
            grouped: vec![],
            changed: false,
            free: None,
            strlen: None,
            strcmp: None,
            wide: vec![],
            in_switch: false,
        }
    }

    fn stmt(&mut self, s: &mut Stmt) {
        self.reshape(s);
        match &mut s.k {
            SK::Expr(e) | SK::Return(Some(e)) => self.expr(e),
            SK::Decl { init, var, .. } => {
                let wide = self.wide.get(*var).copied().unwrap_or(false);
                for i in init.iter_mut() {
                    self.expr(&mut i.e);
                    if wide {
                        i.ty = Ty::Int;
                        widen(&mut i.e);
                    }
                }
            }
            SK::If(c, a, b) => {
                self.asked(c);
                self.expr(c);
                self.stmt(a);
                if let Some(b) = b {
                    self.stmt(b);
                }
            }
            SK::While(c, b) | SK::DoWhile(b, c) => {
                self.bound(c);
                self.asked(c);
                self.expr(c);
                self.within(false, b);
            }
            SK::For(init, c, inc, b) => {
                init.iter_mut().for_each(|s| self.stmt(s));
                if let Some(c) = c {
                    self.bound(c);
                    self.asked(c);
                    self.expr(c);
                }
                if let Some(e) = inc {
                    self.expr(e);
                }
                self.within(false, b);
            }
            SK::Switch(e, b) => {
                self.expr(e);
                self.within(true, b);
            }
            SK::Block(b, _) => b.iter_mut().for_each(|s| self.stmt(s)),
            _ => {}
        }
    }

    fn within(&mut self, switch: bool, body: &mut Stmt) {
        let outside = std::mem::replace(&mut self.in_switch, switch);
        self.stmt(body);
        self.in_switch = outside;
    }

    /// The ideas about which lines run next.
    fn reshape(&mut self, s: &mut Stmt) {
        let is_if = |b: &Option<Box<Stmt>>| b.as_ref().is_some_and(|b| matches!(b.k, SK::If(..)));
        match (self.idea, &mut s.k) {
            ("every-else-runs", SK::If(_, _, b)) if is_if(b) => {
                let rest = b.take().expect("it was there a moment ago");
                let first = Stmt { sp: s.sp, k: std::mem::replace(&mut s.k, SK::Empty) };
                s.k = SK::Block(vec![first, *rest], 0);
            }
            ("case-stops", SK::Switch(_, body)) => {
                let SK::Block(items, _) = &mut body.k else { return };
                let runs_on = |s: &Stmt| {
                    !matches!(s.k, SK::Case(_) | SK::Default | SK::Break | SK::Continue | SK::Return(_) | SK::Goto(_))
                };
                let ends: Vec<usize> = (1..items.len())
                    .filter(|i| matches!(items[*i].k, SK::Case(_) | SK::Default) && runs_on(&items[i - 1]))
                    .collect();
                if ends.is_empty() {
                    return;
                }
                ends.iter().rev().for_each(|i| items.insert(*i, Stmt { k: SK::Break, sp: items[*i].sp }));
            }
            ("break-is-continue", k @ (SK::Break | SK::Continue)) if !self.in_switch => {
                *k = if matches!(k, SK::Break) { SK::Continue } else { SK::Break };
            }
            _ => return,
        }
        self.changed = true;
    }

    /// In a condition, `x = 3` looks like a question.
    fn asked(&mut self, c: &mut Expr) {
        if self.idea != "equals-asks" || self.grouped.contains(&c.sp) {
            return;
        }
        match &mut c.k {
            EK::LogAnd(a, b) | EK::LogOr(a, b) => {
                self.asked(a);
                self.asked(b);
            }
            EK::Assign(l, r) => {
                c.k = EK::Bin(BinOp::Eq, l.clone(), r.clone());
                c.ty = Ty::Int;
                self.changed = true;
            }
            _ => {}
        }
    }

    /// The loop goes one round too far, or stops one short.
    fn bound(&mut self, c: &mut Expr) {
        if let (true, EK::Bin(op, ..)) = (self.idea == "one-too-many", &mut c.k) {
            let to = match op {
                BinOp::Lt => BinOp::Le,
                BinOp::Le => BinOp::Lt,
                BinOp::Gt => BinOp::Ge,
                BinOp::Ge => BinOp::Gt,
                _ => return,
            };
            *op = to;
            self.changed = true;
        }
    }

    fn is_wide(&self, e: &Expr) -> bool {
        matches!(e.k, EK::Local(v) if self.wide.get(v).copied().unwrap_or(false))
    }

    /// Every place in a table is looked for from the outside in, or its two numbers would be swapped twice.
    fn columns(&mut self, e: &mut Expr) {
        let (place, value) = match &mut e.k {
            EK::Deref(p) if e.ty.is_scalar() => (turned(p), Some(p)),
            EK::PtrAdd { .. } => (turned(e), None),
            _ => (None, None),
        };
        match (place, value) {
            (Some(place), Some(p)) => **p = place,
            (Some(place), None) => *e = place,
            _ => return each_child(e, &mut |x| self.columns(x)),
        }
        self.changed = true;
    }

    fn expr(&mut self, e: &mut Expr) {
        if self.idea == "columns-first" {
            return self.columns(e);
        }
        if let ("keeps-fraction", EK::Cast(x), true) = (self.idea, &e.k, e.ty.is_real()) {
            // Whole numbers on their way to a double are taken for doubles all along.
            if x.ty.is_int() && divides(x) {
                *e = with_fractions(x, &e.ty);
                self.changed = true;
            }
        }
        each_child(e, &mut |x| self.expr(x));
        if self.is_wide(e) {
            e.ty = Ty::Int;
            return;
        }
        match &mut e.k {
            EK::Assign(l, r) if self.is_wide(l) => {
                widen(r);
                e.ty = Ty::Int;
                self.changed = true;
            }
            EK::AssignOp { lhs, .. } | EK::IncDec { lhs, .. } if self.is_wide(lhs) => {
                e.ty = Ty::Int;
                self.changed = true;
            }
            _ => {}
        }
        let (sp, ty) = (e.sp, e.ty.clone());
        let old = std::mem::replace(&mut e.k, EK::Num(0));
        let hit = |k| (k, true);
        let same = |k| (k, false);
        let (k, changed) = match (self.idea, old) {
            ("arrow-copies-value", EK::Assign(l, x))
                if ty.is_ptr() && is_var(&l) && is_var(&x) && target(&ty) == target(&x.ty) =>
            {
                let follow = |p: Box<Expr>| {
                    let t = p.ty.pointee().cloned().expect("a pointer");
                    Box::new(Expr { sp: p.sp, ty: t, k: EK::Deref(p) })
                };
                hit(EK::Assign(follow(l), follow(x)))
            }
            ("counts-from-one", EK::PtrAdd { p, i, scale, sub: false })
                if matches!(p.k, EK::Decay(_)) && i.ty.is_int() =>
            {
                let one = Expr { k: EK::Num(1), ty: i.ty.clone(), sp: i.sp };
                let i = Expr { ty: i.ty.clone(), sp: i.sp, k: EK::Bin(BinOp::Sub, i, Box::new(one)) };
                hit(EK::PtrAdd { p, i: Box::new(i), scale, sub: false })
            }
            ("new-value-first", EK::IncDec { lhs, delta, post: true }) => hit(EK::IncDec { lhs, delta, post: false }),
            ("keeps-fraction", EK::Bin(BinOp::Div, a, b)) if ty.is_int() => {
                let bin = |op, x: Box<Expr>, y: Box<Expr>| Box::new(Expr { ty: ty.clone(), sp, k: EK::Bin(op, x, y) });
                let twice = |x: Box<Expr>| {
                    let two = Box::new(Expr { k: EK::Num(2), ty: ty.clone(), sp });
                    bin(BinOp::Mul, x, two)
                };
                hit(EK::Bin(BinOp::Div, bin(BinOp::Add, twice(a), b.clone()), twice(b)))
            }
            ("left-to-right", EK::Bin(op @ (BinOp::Add | BinOp::Sub), a, b)) => {
                let parens = self.grouped.contains(&b.sp);
                match *b {
                    Expr { k: EK::Bin(inner @ (BinOp::Mul | BinOp::Div | BinOp::Rem), x, y), .. } if !parens => {
                        let first = Expr { ty: ty.clone(), sp, k: EK::Bin(op, a, x) };
                        hit(EK::Bin(inner, Box::new(first), y))
                    }
                    other => same(EK::Bin(op, a, Box::new(other))),
                }
            }
            ("minus-is-small", EK::Bin(op @ (BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge), a, b))
                if a.ty == Ty::UInt =>
            {
                let signed = |x: Box<Expr>| Box::new(Expr { ty: Ty::Int, sp: x.sp, k: EK::Cast(x) });
                hit(EK::Bin(op, signed(a), signed(b)))
            }
            ("bits-are-logic", EK::Bin(BinOp::And, a, b)) => hit(EK::LogAnd(a, b)),
            ("bits-are-logic", EK::Bin(BinOp::Or, a, b)) => hit(EK::LogOr(a, b)),
            ("hat-is-power", EK::Bin(BinOp::Xor, a, b)) => match b.k {
                EK::Num(n @ 2..=4) if is_var(under_cast(&a)) => {
                    let times =
                        |l: Expr, _| Expr { sp, ty: ty.clone(), k: EK::Bin(BinOp::Mul, Box::new(l), a.clone()) };
                    hit((1..n).fold((*a).clone(), times).k)
                }
                _ => same(EK::Bin(BinOp::Xor, a, b)),
            },
            ("remainder-is-quotient", EK::Bin(BinOp::Rem, a, b)) => hit(EK::Bin(BinOp::Div, a, b)),
            ("adds-is-sets", EK::AssignOp { op, lhs, rhs, calc, scale }) => {
                if lhs.ty.is_ptr() || matches!(op, BinOp::Shl | BinOp::Shr) {
                    same(EK::AssignOp { op, lhs, rhs, calc, scale })
                } else {
                    let to = lhs.ty.clone();
                    let value = Expr { sp: rhs.sp, ty: to, k: EK::Cast(rhs) };
                    hit(EK::Assign(lhs, Box::new(value)))
                }
            }
            ("free-clears", EK::Call { f, args, tmp }) => {
                let given = args.first().map(under_cast).filter(|a| is_var(a)).cloned();
                match given {
                    Some(p) if matches!(f.k, EK::Func(i) if Some(i) == self.free) => {
                        let zero = Expr { k: EK::Num(0), ty: p.ty.clone(), sp };
                        let clear = Expr { ty: p.ty.clone(), sp, k: EK::Assign(Box::new(p), Box::new(zero)) };
                        let call = Expr { k: EK::Call { f, args, tmp }, ty: ty.clone(), sp };
                        e.ty = clear.ty.clone();
                        hit(EK::Comma(Box::new(call), Box::new(clear)))
                    }
                    _ => same(EK::Call { f, args, tmp }),
                }
            }
            ("between", EK::Bin(op, a, b)) if orders(op) => match *a {
                Expr { k: EK::Bin(first, x, y), ty, sp } if orders(first) && !self.grouped.contains(&sp) => {
                    let left = Expr { k: EK::Bin(first, x, y.clone()), ty: ty.clone(), sp };
                    hit(EK::LogAnd(Box::new(left), Box::new(Expr { k: EK::Bin(op, y, b), ty, sp })))
                }
                other => same(EK::Bin(op, Box::new(other), b)),
            },
            (
                "bits-come-first",
                EK::Bin(op @ (BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Shl | BinOp::Shr), a, b),
            ) => {
                let parens = self.grouped.contains(&b.sp);
                match *b {
                    Expr { k: EK::Bin(inner, x, y), ty: t, .. } if !parens && loses_to(op, inner) => {
                        let first = Expr { ty: a.ty.clone(), sp, k: EK::Bin(op, a, x) };
                        e.ty = t;
                        hit(EK::Bin(inner, Box::new(first), y))
                    }
                    other => same(EK::Bin(op, a, Box::new(other))),
                }
            }
            ("both-sides-run", EK::LogAnd(a, b)) if acts(&b) => hit(EK::Bin(BinOp::And, truth(a), truth(b))),
            ("both-sides-run", EK::LogOr(a, b)) if acts(&b) => hit(EK::Bin(BinOp::Or, truth(a), truth(b))),
            ("text-compares", EK::Bin(op @ (BinOp::Eq | BinOp::Ne), a, b)) => match self.strcmp {
                Some(i) if [&a, &b].iter().all(|x| under_cast(x).ty.pointee() == Some(&Ty::Char)) => {
                    let whole = |k| Box::new(Expr { k, ty: Ty::Int, sp });
                    let f = Box::new(Expr { k: EK::Func(i), ty: Ty::Int, sp });
                    let args = vec![under_cast(&a).clone(), under_cast(&b).clone()];
                    let call = whole(EK::Call { f, args, tmp: None });
                    hit(EK::Bin(op, call, whole(EK::Num(0))))
                }
                _ => same(EK::Bin(op, a, b)),
            },
            (idea @ ("counts-the-zero" | "same-is-one"), EK::Call { f, args, tmp }) => {
                let (about, op, n) =
                    if idea == "same-is-one" { (self.strcmp, BinOp::Eq, 0) } else { (self.strlen, BinOp::Add, 1) };
                let meant = matches!(f.k, EK::Func(i) if Some(i) == about);
                let call = EK::Call { f, args, tmp };
                if meant {
                    let whole = |k| Box::new(Expr { k, ty: ty.clone(), sp });
                    hit(EK::Bin(op, whole(call), whole(EK::Num(n))))
                } else {
                    same(call)
                }
            }
            ("star-plus", EK::Deref(p)) => match *p {
                Expr { k: EK::IncDec { lhs, delta, post: true }, .. } if ty.is_int() => {
                    let there = Expr { ty: ty.clone(), sp: lhs.sp, k: EK::Deref(lhs) };
                    hit(EK::IncDec { lhs: Box::new(there), delta: delta.signum(), post: true })
                }
                other => same(EK::Deref(Box::new(other))),
            },
            (_, k) => same(k),
        };
        self.changed |= changed;
        e.k = k;
    }
}

/// The address of `a[c][r]` from that of `a[r][c]`. An index of 0 leaves no trace in the tree.
fn turned(e: &Expr) -> Option<Expr> {
    let step = |e: &Expr| match &e.k {
        EK::PtrAdd { p, i, sub: false, .. } => ((**p).clone(), Some(i.clone())),
        _ => (e.clone(), None),
    };
    let add = |p: Expr, i: Option<Box<Expr>>| {
        let Some(i) = i else { return p };
        let scale = p.ty.pointee().map_or(1, |t| t.size(&[]));
        Expr { ty: p.ty.clone(), sp: e.sp, k: EK::PtrAdd { p: Box::new(p), i, scale, sub: false } }
    };
    let (row, across) = step(e);
    let EK::Decay(line) = &row.k else { return None };
    let EK::Deref(from) = &line.k else { return None };
    let (table, down) = step(from);
    // In a table that is not square, one of the two would lie outside. Structs would need their sizes
    // looked up, and a table of them is rare.
    let square = match (&table.k, &line.ty) {
        (EK::Decay(t), Ty::Array(of, n)) => of.is_scalar() && matches!(&t.ty, Ty::Array(_, m) if m == n),
        _ => false,
    };
    if !square || across.is_none() && down.is_none() {
        return None;
    }
    let line = Expr { k: EK::Deref(Box::new(add(table, across))), ..(**line).clone() };
    Some(add(Expr { k: EK::Decay(Box::new(line)), ..row.clone() }, down))
}

fn orders(op: BinOp) -> bool {
    matches!(op, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
}

/// Whether C works out `inner` before `op`, where people expect the bits to come first.
fn loses_to(op: BinOp, inner: BinOp) -> bool {
    match op {
        BinOp::Shl | BinOp::Shr => matches!(inner, BinOp::Add | BinOp::Sub),
        _ => orders(inner) || matches!(inner, BinOp::Eq | BinOp::Ne),
    }
}

/// Whether working an expression out changes anything.
fn acts(e: &Expr) -> bool {
    let mut found = matches!(e.k, EK::Assign(..) | EK::AssignOp { .. } | EK::IncDec { .. } | EK::Call { .. });
    each_child(&mut e.clone(), &mut |x| found |= acts(x));
    found
}

/// 1 for anything but 0.
fn truth(e: Box<Expr>) -> Box<Expr> {
    let not = |x: Box<Expr>| Box::new(Expr { ty: Ty::Int, sp: x.sp, k: EK::LogNot(x) });
    not(not(e))
}

/// Takes away the cast that would cut a value to a byte or two.
fn widen(e: &mut Expr) {
    if matches!(e.k, EK::Cast(_)) && !matches!(e.ty, Ty::Int | Ty::UInt | Ty::Ptr(_)) {
        e.ty = Ty::Int;
    }
}

/// Whether an expression divides whole numbers somewhere on its way.
fn divides(e: &Expr) -> bool {
    match &e.k {
        EK::Bin(BinOp::Div, ..) => true,
        EK::Bin(BinOp::Add | BinOp::Sub | BinOp::Mul, a, b) => divides(a) || divides(b),
        EK::Neg(x) => divides(x),
        _ => false,
    }
}

/// The same calculation with every number turned into `ty` before it begins.
fn with_fractions(e: &Expr, ty: &Ty) -> Expr {
    let sub = |x: &Expr| Box::new(with_fractions(x, ty));
    let k = match &e.k {
        EK::Bin(op @ (BinOp::Div | BinOp::Add | BinOp::Sub | BinOp::Mul), a, b) => EK::Bin(*op, sub(a), sub(b)),
        EK::Neg(x) => EK::Neg(sub(x)),
        _ => EK::Cast(Box::new(e.clone())),
    };
    Expr { k, ty: ty.clone(), sp: e.sp }
}

fn under_cast(e: &Expr) -> &Expr {
    match &e.k {
        EK::Cast(x) => under_cast(x),
        _ => e,
    }
}

fn is_var(e: &Expr) -> bool {
    matches!(e.k, EK::Local(_) | EK::Global(_))
}

fn target(t: &Ty) -> Option<&Ty> {
    t.pointee().filter(|t| t.is_scalar())
}

fn each_child(e: &mut Expr, f: &mut dyn FnMut(&mut Expr)) {
    match &mut e.k {
        EK::Num(_) | EK::Real(_) | EK::Str(_) | EK::Local(_) | EK::Global(_) | EK::Func(_) => {}
        EK::Neg(x)
        | EK::BitNot(x)
        | EK::LogNot(x)
        | EK::Deref(x)
        | EK::Addr(x)
        | EK::Decay(x)
        | EK::Member(x, _)
        | EK::Cast(x) => f(x),
        EK::IncDec { lhs, .. } => f(lhs),
        EK::Bin(_, a, b) | EK::LogAnd(a, b) | EK::LogOr(a, b) | EK::Assign(a, b) | EK::Comma(a, b) => {
            f(a);
            f(b);
        }
        EK::PtrAdd { p, i, .. } => {
            f(p);
            f(i);
        }
        EK::PtrDiff { a, b, .. } => {
            f(a);
            f(b);
        }
        EK::AssignOp { lhs, rhs, .. } => {
            f(lhs);
            f(rhs);
        }
        EK::Cond(a, b, c) => {
            f(a);
            f(b);
            f(c);
        }
        EK::Call { f: g, args, .. } => {
            f(g);
            args.iter_mut().for_each(f);
        }
        EK::Literal { init, .. } => init.iter_mut().for_each(|i| f(&mut i.e)),
    }
}
