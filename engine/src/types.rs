//! C types for a 32-bit machine: `int`, `long` and pointers are 4 bytes.

use std::sync::Arc;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Ty {
    Void,
    Bool,
    Char,
    /// A `signed char` or an `int8_t`: as large as a `char`, but meant as a number.
    SChar,
    UChar,
    Short,
    UShort,
    Int,
    UInt,
    Float,
    Double,
    Ptr(Arc<Ty>),
    Array(Arc<Ty>, u32),
    Struct(usize),
    Func(Arc<FnTy>),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FnTy {
    pub ret: Ty,
    pub params: Vec<Ty>,
    pub variadic: bool,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub ty: Ty,
    pub off: u32,
}

#[derive(Clone, Debug, Default)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<Field>,
    pub size: u32,
    pub align: u32,
    pub complete: bool,
    pub is_union: bool,
}

impl Field {
    /// What this member of `whole` is called. In assembly a part is known by how far in it is.
    pub fn of(&self, whole: &str) -> String {
        let dot = if self.name.starts_with('+') { "" } else { "." };
        format!("{whole}{dot}{}", self.name)
    }
}

/// An `int a[]` parameter or initialised array whose length is not written.
pub const UNSIZED: u32 = u32::MAX;

impl Ty {
    pub fn ptr(self) -> Ty {
        Ty::Ptr(Arc::new(self))
    }
    pub fn array(self, n: u32) -> Ty {
        Ty::Array(Arc::new(self), n)
    }
    pub fn is_int(&self) -> bool {
        matches!(self, Ty::Bool | Ty::Char | Ty::SChar | Ty::UChar | Ty::Short | Ty::UShort | Ty::Int | Ty::UInt)
    }
    pub fn is_ptr(&self) -> bool {
        matches!(self, Ty::Ptr(_))
    }
    /// A number with a fraction.
    pub fn is_real(&self) -> bool {
        matches!(self, Ty::Float | Ty::Double)
    }
    pub fn is_num(&self) -> bool {
        self.is_int() || self.is_real()
    }
    pub fn is_scalar(&self) -> bool {
        self.is_num() || self.is_ptr()
    }
    pub fn is_unsigned(&self) -> bool {
        matches!(self, Ty::Bool | Ty::UChar | Ty::UShort | Ty::UInt | Ty::Ptr(_))
    }
    pub fn pointee(&self) -> Option<&Ty> {
        match self {
            Ty::Ptr(t) | Ty::Array(t, _) => Some(t),
            _ => None,
        }
    }
    pub fn size(&self, structs: &[StructDef]) -> u32 {
        match self {
            Ty::Void | Ty::Func(_) => 1,
            Ty::Bool | Ty::Char | Ty::SChar | Ty::UChar => 1,
            Ty::Short | Ty::UShort => 2,
            Ty::Int | Ty::UInt | Ty::Float | Ty::Ptr(_) => 4,
            Ty::Double => 8,
            Ty::Array(t, n) => t.size(structs).saturating_mul(if *n == UNSIZED { 0 } else { *n }),
            Ty::Struct(i) => structs[*i].size,
        }
    }
    pub fn align(&self, structs: &[StructDef]) -> u32 {
        match self {
            Ty::Array(t, _) => t.align(structs),
            Ty::Struct(i) => structs[*i].align.max(1),
            _ => self.size(structs),
        }
    }
    /// The type as a C programmer would write it.
    pub fn show(&self, structs: &[StructDef]) -> String {
        self.show_with(structs, String::new())
    }
    fn show_with(&self, structs: &[StructDef], inner: String) -> String {
        let base = |s: &str| {
            if inner.is_empty() {
                s.to_string()
            } else if inner.starts_with('[') {
                format!("{s}{inner}")
            } else {
                format!("{s} {inner}")
            }
        };
        match self {
            Ty::Void => base("void"),
            Ty::Bool => base("bool"),
            Ty::Char => base("char"),
            Ty::SChar => base("signed char"),
            Ty::UChar => base("unsigned char"),
            Ty::Short => base("short"),
            Ty::UShort => base("unsigned short"),
            Ty::Int => base("int"),
            Ty::UInt => base("unsigned"),
            Ty::Float => base("float"),
            Ty::Double => base("double"),
            Ty::Struct(i) => {
                let d = &structs[*i];
                match d.name.as_str() {
                    "" => base("mixed data"),
                    "FILE" => base("FILE"),
                    n => base(&format!("{} {n}", if d.is_union { "union" } else { "struct" })),
                }
            }
            Ty::Ptr(t) => {
                let s = format!("*{inner}");
                match **t {
                    Ty::Array(..) | Ty::Func(_) => t.show_with(structs, format!("({s})")),
                    _ => t.show_with(structs, s),
                }
            }
            Ty::Array(t, n) => {
                let dim = if *n == UNSIZED { "[]".to_string() } else { format!("[{n}]") };
                t.show_with(structs, format!("{inner}{dim}"))
            }
            Ty::Func(f) => {
                let ps: Vec<String> = f.params.iter().map(|p| p.show(structs)).collect();
                f.ret.show_with(structs, format!("{inner}({})", ps.join(", ")))
            }
        }
    }
}
