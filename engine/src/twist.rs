//! Rewrites a program into what someone with a wrong idea believes it says. Compiling and running
//! the result gives the answer that person would give. The ideas that concern calls and copies
//! are acted out in `codegen`; the ones about a single expression or loop are here.

use crate::ast::*;
use crate::types::Ty;

/// Every idea that can be acted out, here or in the code generator.
pub const TWISTS: [&str; 22] = [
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
    "left-to-right",
    "bits-are-logic",
    "remainder-is-quotient",
    "adds-is-sets",
    "never-wraps",
    "minus-is-small",
    "big-end-first",
    "one-too-many",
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
    if idea == "big-end-first" {
        // Numbers among the globals are laid out before the program starts, so leave those programs alone.
        let plain = u
            .globals
            .iter()
            .all(|g| g.data.iter().all(|b| *b == 0) || g.ty.pointee().is_some_and(|t| t.size(&[]) == 1));
        return (plain && src.contains("char *)")).then(|| u.clone());
    }
    let mut u = u.clone();
    let free = u.fns.iter().position(|f| f.lib && f.name == "free");
    let mut t = Twist { idea, src: src.lines().collect(), changed: false, free, wide: vec![] };
    for f in &mut u.funcs {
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

struct Twist<'a> {
    idea: &'a str,
    src: Vec<&'a str>,
    changed: bool,
    free: Option<usize>,
    wide: Vec<bool>,
}

impl Twist<'_> {
    fn stmt(&mut self, s: &mut Stmt) {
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
                self.expr(c);
                self.stmt(a);
                if let Some(b) = b {
                    self.stmt(b);
                }
            }
            SK::While(c, b) | SK::DoWhile(b, c) => {
                self.bound(c);
                self.expr(c);
                self.stmt(b);
            }
            SK::For(init, c, inc, b) => {
                init.iter_mut().for_each(|s| self.stmt(s));
                if let Some(c) = c {
                    self.bound(c);
                    self.expr(c);
                }
                if let Some(e) = inc {
                    self.expr(e);
                }
                self.stmt(b);
            }
            SK::Switch(e, b) => {
                self.expr(e);
                self.stmt(b);
            }
            SK::Block(b, _) => b.iter_mut().for_each(|s| self.stmt(s)),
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

    fn in_parens(&self, sp: Span) -> bool {
        let line = self.src.get(sp.line as usize - 1).copied().unwrap_or("");
        line.as_bytes().get(sp.col as usize - 1) == Some(&b'(')
    }

    fn is_wide(&self, e: &Expr) -> bool {
        matches!(e.k, EK::Local(v) if self.wide.get(v).copied().unwrap_or(false))
    }

    fn expr(&mut self, e: &mut Expr) {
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
            ("keeps-fraction", EK::Bin(BinOp::Div, a, b)) => {
                let bin = |op, x: Box<Expr>, y: Box<Expr>| Box::new(Expr { ty: ty.clone(), sp, k: EK::Bin(op, x, y) });
                let twice = |x: Box<Expr>| {
                    let two = Box::new(Expr { k: EK::Num(2), ty: ty.clone(), sp });
                    bin(BinOp::Mul, x, two)
                };
                hit(EK::Bin(BinOp::Div, bin(BinOp::Add, twice(a), b.clone()), twice(b)))
            }
            ("left-to-right", EK::Bin(op @ (BinOp::Add | BinOp::Sub), a, b)) => {
                let parens = self.in_parens(b.sp);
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
            (_, k) => same(k),
        };
        self.changed |= changed;
        e.k = k;
    }
}

/// Takes away the cast that would cut a value to a byte or two.
fn widen(e: &mut Expr) {
    if matches!(e.k, EK::Cast(_)) && !matches!(e.ty, Ty::Int | Ty::UInt | Ty::Ptr(_)) {
        e.ty = Ty::Int;
    }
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
        EK::Num(_) | EK::Str(_) | EK::Local(_) | EK::Global(_) | EK::Func(_) => {}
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
    }
}
