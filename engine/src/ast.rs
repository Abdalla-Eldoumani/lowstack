use crate::types::{StructDef, Ty};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Span {
    pub line: u32,
    pub col: u32,
    pub len: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub k: EK,
    pub ty: Ty,
    pub sp: Span,
}

#[derive(Clone, Debug)]
pub enum EK {
    Num(i64),
    /// A number with a fraction. For a float it is rounded to one already.
    Real(f64),
    Str(usize),
    Local(usize),
    Global(usize),
    Func(usize),
    Neg(Box<Expr>),
    BitNot(Box<Expr>),
    LogNot(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    PtrAdd {
        p: Box<Expr>,
        i: Box<Expr>,
        scale: u32,
        sub: bool,
    },
    PtrDiff {
        a: Box<Expr>,
        b: Box<Expr>,
        scale: u32,
    },
    LogAnd(Box<Expr>, Box<Expr>),
    LogOr(Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    Assign(Box<Expr>, Box<Expr>),
    /// `lhs op= rhs`; the arithmetic happens in type `calc`. A pointer lhs scales rhs.
    AssignOp {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        calc: Ty,
        scale: u32,
    },
    IncDec {
        lhs: Box<Expr>,
        delta: i32,
        post: bool,
    },
    Deref(Box<Expr>),
    Addr(Box<Expr>),
    Decay(Box<Expr>),
    Member(Box<Expr>, u32),
    Cast(Box<Expr>),
    /// `tmp` is the local that receives a struct result.
    Call {
        f: Box<Expr>,
        args: Vec<Expr>,
        tmp: Option<usize>,
    },
    Comma(Box<Expr>, Box<Expr>),
    /// `(int[]){1, 2}`: a variable without a name, filled in every time it is reached.
    Literal {
        var: usize,
        init: Vec<InitItem>,
        zero: bool,
    },
}

#[derive(Clone, Debug)]
pub struct InitItem {
    pub off: u32,
    pub ty: Ty,
    pub e: Expr,
}

#[derive(Clone, Debug)]
pub struct Stmt {
    pub k: SK,
    pub sp: Span,
}

#[derive(Clone, Debug)]
pub enum SK {
    Expr(Expr),
    Decl { var: usize, init: Vec<InitItem>, zero: bool },
    If(Expr, Box<Stmt>, Option<Box<Stmt>>),
    While(Expr, Box<Stmt>),
    DoWhile(Box<Stmt>, Expr),
    For(Vec<Stmt>, Option<Expr>, Option<Expr>, Box<Stmt>),
    Switch(Expr, Box<Stmt>),
    Case(i64),
    Default,
    Return(Option<Expr>),
    Break,
    Continue,
    Label(usize),
    Goto(usize),
    Block(Vec<Stmt>, usize),
    Empty,
}

#[derive(Clone, Debug)]
pub struct Local {
    pub name: String,
    pub ty: Ty,
    pub param: bool,
    pub is_const: bool,
    /// Declared as a pointer to const: what it points to is not to be changed.
    pub to_const: bool,
    pub line: u32,
    /// Block that declares it; 0 is the whole function.
    pub block: usize,
    /// Compiler-made storage that the student never sees.
    pub hidden: bool,
}

#[derive(Clone, Debug)]
pub enum Reloc {
    Global(usize, i32),
    Str(usize, i32),
    Func(usize),
}

#[derive(Clone, Debug)]
pub struct Global {
    pub name: String,
    pub ty: Ty,
    pub data: Vec<u8>,
    pub relocs: Vec<(u32, Reloc)>,
    pub is_const: bool,
    pub to_const: bool,
    pub line: u32,
    pub defined: bool,
    /// The function a `static` variable was declared in.
    pub within: Option<usize>,
    /// A device: it has its address already, and takes no room in the data.
    pub device: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct FnSym {
    pub name: String,
    pub ty: Ty,
    pub lib: bool,
    pub defined: bool,
    pub line: u32,
}

#[derive(Clone, Debug)]
pub struct Function {
    pub sym: usize,
    pub params: Vec<usize>,
    pub locals: Vec<Local>,
    /// How many labels there are for goto.
    pub labels: usize,
    pub body: Vec<Stmt>,
    pub line: u32,
    /// The closing brace.
    pub end: Span,
}

#[derive(Clone, Debug, Default)]
pub struct Unit {
    pub structs: Vec<StructDef>,
    pub globals: Vec<Global>,
    pub fns: Vec<FnSym>,
    pub funcs: Vec<Function>,
    pub strings: Vec<Vec<u8>>,
    /// The expressions with parentheses of their own around them.
    pub grouped: Vec<Span>,
    /// Lines on which C does not say what is worked out first, and the result depends on it.
    pub open: Vec<u32>,
}
