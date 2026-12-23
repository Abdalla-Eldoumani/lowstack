//! Parses C and checks types in one pass. Stops at the first problem and says what to do.

use crate::ast::*;
use crate::lexer::{lex, Tok, Token};
use crate::libc;
use crate::types::*;
use crate::Problem;
use std::collections::HashMap;
use std::sync::Arc;

type R<T> = Result<T, Problem>;

#[derive(Clone)]
enum Sym {
    Local(usize),
    Global(usize),
    Func(usize),
    Typedef(Ty),
    Const(i64, bool),
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    unit: Unit,
    scopes: Vec<HashMap<String, Sym>>,
    tags: Vec<HashMap<String, usize>>,
    headers: Vec<String>,
    warnings: Vec<Problem>,
    // The function being read.
    locals: Vec<Local>,
    ret: Ty,
    fname: String,
    blocks: Vec<usize>,
    next_block: usize,
    loops: usize,
    switches: usize,
    /// Array parameters, whose sizeof surprises people.
    array_params: Vec<usize>,
    /// Whether the last declarator had a `*`, and whether `const` followed the last one.
    star: (bool, bool),
}

pub fn parse(src: &str) -> R<(Unit, Vec<Problem>)> {
    let lx = lex(src)?;
    let mut p = Parser {
        toks: lx.tokens,
        pos: 0,
        unit: Unit::default(),
        scopes: vec![HashMap::new()],
        tags: vec![HashMap::new()],
        headers: lx.headers,
        warnings: Vec::new(),
        locals: Vec::new(),
        ret: Ty::Void,
        fname: String::new(),
        blocks: Vec::new(),
        next_block: 1,
        loops: 0,
        switches: 0,
        array_params: Vec::new(),
        star: (false, false),
    };
    p.install_headers();
    p.program()?;
    Ok((p.unit, p.warnings))
}

fn b(e: Expr) -> Box<Expr> {
    Box::new(e)
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("{n} {word}")
    } else {
        format!("{n} {word}s")
    }
}

impl Parser {
    fn install_headers(&mut self) {
        let hs = self.headers.clone();
        for h in &hs {
            for (n, v, u) in libc::header_consts(h) {
                self.scopes[0].insert(n.to_string(), Sym::Const(*v, *u));
            }
            for f in libc::LIB.iter().filter(|f| f.header == h) {
                if self.unit.fns.iter().any(|x| x.name == f.name) {
                    continue;
                }
                self.unit.fns.push(FnSym { name: f.name.into(), ty: libc::ty(f), lib: true, defined: true, line: 0 });
                self.scopes[0].insert(f.name.into(), Sym::Func(self.unit.fns.len() - 1));
            }
        }
        // Struct copies and large initial values compile to these, included or not.
        for n in ["memcpy", "memset"] {
            if !self.unit.fns.iter().any(|f| f.name == n) {
                let f = &libc::LIB[libc::index(n).expect("listed")];
                self.unit.fns.push(FnSym { name: n.into(), ty: libc::ty(f), lib: true, defined: true, line: 0 });
            }
        }
        for (n, t) in [
            ("size_t", Ty::UInt),
            ("ptrdiff_t", Ty::Int),
            ("int8_t", Ty::Char),
            ("uint8_t", Ty::UChar),
            ("int16_t", Ty::Short),
            ("uint16_t", Ty::UShort),
            ("int32_t", Ty::Int),
            ("uint32_t", Ty::UInt),
            ("intptr_t", Ty::Int),
            ("uintptr_t", Ty::UInt),
        ] {
            let needs_stdint = n.ends_with("_t") && n != "size_t" && n != "ptrdiff_t";
            if !needs_stdint || hs.iter().any(|h| h == "stdint.h") {
                self.scopes[0].insert(n.into(), Sym::Typedef(t));
            }
        }
        if hs.iter().any(|h| h == "stdbool.h") {
            self.scopes[0].insert("bool".into(), Sym::Typedef(Ty::Bool));
        }
    }

    // ---- tokens

    fn t(&self) -> &Token {
        &self.toks[self.pos]
    }
    fn sp(&self) -> Span {
        let t = self.t();
        Span { line: t.line, col: t.col, len: t.len }
    }
    fn prev_sp(&self) -> Span {
        let t = &self.toks[self.pos.saturating_sub(1)];
        Span { line: t.line, col: t.col, len: t.len }
    }
    fn err<T>(&self, sp: Span, m: impl Into<String>) -> R<T> {
        Err(Problem::new(sp.line, sp.col, sp.len, m))
    }
    fn errh<T>(&self, sp: Span, m: impl Into<String>, h: impl Into<String>) -> R<T> {
        Err(Problem::new(sp.line, sp.col, sp.len, m).hint(h))
    }
    fn warn(&mut self, sp: Span, m: impl Into<String>, h: impl Into<String>) {
        self.warnings.push(Problem::new(sp.line, sp.col, sp.len, m).hint(h));
    }
    fn is(&self, p: &str) -> bool {
        matches!(&self.t().tok, Tok::Punct(q) if *q == p)
    }
    fn is_kw(&self, k: &str) -> bool {
        matches!(&self.t().tok, Tok::Ident(q) if q == k)
    }
    fn eat(&mut self, p: &str) -> bool {
        if self.is(p) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn eat_kw(&mut self, k: &str) -> bool {
        if self.is_kw(k) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn show_tok(&self) -> String {
        match &self.t().tok {
            Tok::Ident(s) => s.clone(),
            Tok::Num(n, _) => n.to_string(),
            Tok::Char(_) => "a character".into(),
            Tok::Str(_) => "a string".into(),
            Tok::Punct(p) => p.to_string(),
            Tok::Eof => "the end of the file".into(),
        }
    }
    fn expect(&mut self, p: &'static str, after: &str) -> R<()> {
        if self.eat(p) {
            return Ok(());
        }
        if p == ";" {
            // Point at the end of the previous token: that is where it belongs.
            let s = self.prev_sp();
            let at = Span { line: s.line, col: s.col + s.len, len: 1 };
            return self.errh(at, format!("A semicolon is missing {after}."), "Add ; at the end of this line.");
        }
        let found = self.show_tok();
        self.err(self.sp(), format!("Expected {p} {after}, but found {found}."))
    }
    fn ident(&mut self, what: &str) -> R<(String, Span)> {
        let sp = self.sp();
        if let Tok::Ident(s) = &self.t().tok {
            let s = s.clone();
            if KEYWORDS.contains(&s.as_str()) {
                return self.errh(
                    sp,
                    format!("{s} is a word C keeps for itself, so it cannot be {what}."),
                    "Choose a different name.",
                );
            }
            self.pos += 1;
            return Ok((s, sp));
        }
        let found = self.show_tok();
        self.err(sp, format!("Expected {what}, but found {found}."))
    }

    fn find(&self, n: &str) -> Option<&Sym> {
        self.scopes.iter().rev().find_map(|s| s.get(n))
    }
    fn size(&self, t: &Ty) -> u32 {
        t.size(&self.unit.structs)
    }
    fn show(&self, t: &Ty) -> String {
        t.show(&self.unit.structs)
    }

    // ---- types

    fn starts_type(&self) -> bool {
        match &self.t().tok {
            Tok::Ident(s) => TYPE_WORDS.contains(&s.as_str()) || matches!(self.find(s), Some(Sym::Typedef(_))),
            _ => false,
        }
    }

    fn specifiers(&mut self) -> R<(Ty, Storage)> {
        let mut st = Storage::default();
        let (mut signed, mut unsigned, mut short, mut long) = (false, false, false, 0);
        let mut base: Option<Ty> = None;
        let start = self.sp();
        loop {
            let sp = self.sp();
            let Tok::Ident(w) = self.t().tok.clone() else { break };
            match w.as_str() {
                "const" => st.is_const = true,
                "volatile" | "register" | "inline" | "restrict" => {}
                "static" => st.is_static = true,
                "extern" => st.is_extern = true,
                "typedef" => st.is_typedef = true,
                "signed" => signed = true,
                "unsigned" => unsigned = true,
                "short" => short = true,
                "long" => long += 1,
                "int" => {
                    if base.is_none() {
                        base = Some(Ty::Int)
                    }
                }
                "char" => base = Some(Ty::Char),
                "void" => base = Some(Ty::Void),
                "_Bool" => base = Some(Ty::Bool),
                "float" | "double" => {
                    return self.errh(
                        sp,
                        format!("This machine has no floating-point numbers, so {w} is not available."),
                        "Use int. To keep two decimals of a price, store it in cents.",
                    )
                }
                "struct" | "union" => {
                    self.pos += 1;
                    base = Some(self.struct_spec(w == "union")?);
                    continue;
                }
                "enum" => {
                    self.pos += 1;
                    self.enum_spec()?;
                    base = Some(Ty::Int);
                    continue;
                }
                _ => {
                    if base.is_none() && !signed && !unsigned && !short && long == 0 {
                        if let Some(Sym::Typedef(t)) = self.find(&w) {
                            base = Some(t.clone());
                            self.pos += 1;
                            continue;
                        }
                    }
                    break;
                }
            }
            self.pos += 1;
        }
        if long > 1 {
            return self.errh(
                start,
                "This machine has no 64-bit integers, so long long is not available.",
                "int and long are both 32 bits here.",
            );
        }
        let ty = match (base, unsigned) {
            (Some(Ty::Char), true) => Ty::UChar,
            (Some(Ty::Int) | None, true) if short => Ty::UShort,
            (Some(Ty::Int) | None, false) if short => Ty::Short,
            (Some(Ty::Int) | None, true) => Ty::UInt,
            (None, false) if signed || long > 0 => Ty::Int,
            (Some(t), _) => t,
            (None, false) => {
                let found = self.show_tok();
                return self.err(start, format!("Expected a type, but found {found}."));
            }
        };
        Ok((ty, st))
    }

    fn struct_spec(&mut self, is_union: bool) -> R<Ty> {
        let kw = if is_union { "union" } else { "struct" };
        let sp = self.sp();
        let name = if self.is("{") { None } else { Some(self.ident(&format!("a {kw} name"))?.0) };
        let id = match &name {
            Some(n) => {
                let here = self.tags.last().unwrap().get(n).copied();
                let any = self.tags.iter().rev().find_map(|t| t.get(n)).copied();
                match if self.is("{") { here } else { any } {
                    Some(i) => i,
                    None => {
                        let i = self.unit.structs.len();
                        self.unit.structs.push(StructDef { name: n.clone(), is_union, ..Default::default() });
                        self.tags.last_mut().unwrap().insert(n.clone(), i);
                        i
                    }
                }
            }
            None => {
                self.unit.structs.push(StructDef { name: "{...}".into(), is_union, ..Default::default() });
                self.unit.structs.len() - 1
            }
        };
        if self.eat("{") {
            if self.unit.structs[id].complete {
                return self.err(sp, format!("{kw} {} is defined twice.", self.unit.structs[id].name));
            }
            let (mut fields, mut off, mut align) = (Vec::<Field>::new(), 0u32, 1u32);
            let mut size = 0;
            while !self.eat("}") {
                if self.t().tok == Tok::Eof {
                    return self.errh(sp, format!("This {kw} is never closed."), "Add }; after its last member.");
                }
                let (base, _) = self.specifiers()?;
                loop {
                    let (fname, ty, fsp) = self.declarator(base.clone())?;
                    self.complete(&ty, fsp)?;
                    if fields.iter().any(|f| f.name == fname) {
                        return self.err(fsp, format!("This {kw} already has a member called {fname}."));
                    }
                    let (s, a) = (self.size(&ty), ty.align(&self.unit.structs));
                    let at = if is_union { 0 } else { off.div_ceil(a) * a };
                    fields.push(Field { name: fname, ty, off: at });
                    off = at + s;
                    size = size.max(off);
                    align = align.max(a);
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect(";", "after this member")?;
            }
            let d = &mut self.unit.structs[id];
            d.fields = fields;
            d.size = size.div_ceil(align) * align;
            d.align = align;
            d.complete = true;
        }
        Ok(Ty::Struct(id))
    }

    fn enum_spec(&mut self) -> R<()> {
        if !self.is("{") {
            self.ident("an enum name")?;
        }
        if self.eat("{") {
            let mut v = 0i64;
            while !self.eat("}") {
                let (n, _) = self.ident("a name for this value")?;
                if self.eat("=") {
                    v = self.const_expr("an enum value")?;
                }
                self.scopes.last_mut().unwrap().insert(n, Sym::Const(v, false));
                v += 1;
                if !self.eat(",") && !self.is("}") {
                    let f = self.show_tok();
                    return self.err(self.sp(), format!("Expected , or }} in this enum, but found {f}."));
                }
            }
        }
        Ok(())
    }

    fn complete(&self, ty: &Ty, sp: Span) -> R<()> {
        match ty {
            Ty::Void => self.errh(sp, "A variable cannot have type void.", "void means no value. Did you mean void *?"),
            Ty::Struct(i) if !self.unit.structs[*i].complete => self.errh(
                sp,
                format!("struct {} has not been defined yet, so its size is unknown.", self.unit.structs[*i].name),
                "Define it above this line, or use a pointer to it.",
            ),
            Ty::Array(t, _) => self.complete(t, sp),
            _ => Ok(()),
        }
    }

    fn declarator(&mut self, base: Ty) -> R<(String, Ty, Span)> {
        let (n, t, s) = self.declarator_opt(base)?;
        match n {
            Some(n) => Ok((n, t, s)),
            None => {
                let found = self.show_tok();
                self.err(self.sp(), format!("Expected a name here, but found {found}."))
            }
        }
    }

    fn declarator_opt(&mut self, mut base: Ty) -> R<(Option<String>, Ty, Span)> {
        self.star = (false, false);
        while self.eat("*") {
            base = base.ptr();
            self.star = (true, false);
            loop {
                if self.eat_kw("const") {
                    self.star.1 = true;
                } else if !(self.eat_kw("volatile") || self.eat_kw("restrict")) {
                    break;
                }
            }
        }
        if self.is("(") {
            let save = self.pos;
            self.pos += 1;
            let nested = self.is("*") || self.is("(") || (matches!(self.t().tok, Tok::Ident(_)) && !self.starts_type());
            if nested {
                // Read past the inner part, take the suffix, then read the inner part again on top of it.
                self.declarator_opt(Ty::Int)?;
                self.expect(")", "to close this declaration")?;
                let outer = self.suffix(base)?;
                let end = self.pos;
                self.pos = save + 1;
                let r = self.declarator_opt(outer)?;
                self.pos = end;
                return Ok(r);
            }
            self.pos = save;
        }
        let sp = self.sp();
        let name = if matches!(self.t().tok, Tok::Ident(_)) { Some(self.ident("a name")?.0) } else { None };
        let ty = self.suffix(base)?;
        Ok((name, ty, sp))
    }

    fn suffix(&mut self, base: Ty) -> R<Ty> {
        if self.eat("[") {
            let sp = self.sp();
            let n = if self.is("]") {
                UNSIZED
            } else {
                let e = self.conditional()?;
                match fold(&e) {
                    Some(v) if v > 0 && v <= 60000 => v as u32,
                    Some(v) if v <= 0 => return self.err(sp, format!("An array cannot have {v} elements.")),
                    Some(_) => {
                        return self.errh(
                            sp,
                            "This array is too large for a machine with 64 KB of memory.",
                            "Try a few hundred elements.",
                        )
                    }
                    None => {
                        return self.errh(
                            sp,
                            "The size of an array has to be a constant here.",
                            "Use a number or a #define. For a size decided while running, use malloc.",
                        )
                    }
                }
            };
            self.expect("]", "after the array size")?;
            let inner = self.suffix(base)?;
            return Ok(inner.array(n));
        }
        if self.is("(") {
            self.pos += 1;
            let (params, variadic) = self.params()?;
            return Ok(Ty::Func(Arc::new(FnTy {
                ret: base,
                params: params.into_iter().map(|p| p.ty).collect(),
                variadic,
            })));
        }
        Ok(base)
    }

    /// Parameters up to and including `)`.
    fn params(&mut self) -> R<(Vec<Param>, bool)> {
        let mut out = Vec::new();
        if self.eat(")") {
            return Ok((out, false));
        }
        if self.is_kw("void") && matches!(self.toks[self.pos + 1].tok, Tok::Punct(")")) {
            self.pos += 2;
            return Ok((out, false));
        }
        loop {
            if self.eat("...") {
                return self.errh(
                    self.prev_sp(),
                    "Functions of your own cannot take ... here.",
                    "Give the function a fixed list of parameters.",
                );
            }
            if !self.starts_type() {
                let f = self.show_tok();
                return self.errh(
                    self.sp(),
                    format!("Expected the type of a parameter, but found {f}."),
                    "Write each parameter as a type and a name, like int n.",
                );
            }
            let (base, st) = self.specifiers()?;
            let (name, t, sp) = self.declarator_opt(base)?;
            let mut consts = self.constness(st);
            let (ty, array) = match t {
                Ty::Array(e, _) => {
                    consts = (false, consts.0);
                    (Ty::Ptr(e), true)
                }
                Ty::Func(_) => (t.ptr(), false),
                t => (t, false),
            };
            if ty == Ty::Void {
                return self.err(sp, "A parameter cannot have type void.");
            }
            out.push(Param { name, ty, sp, array, consts });
            if self.eat(")") {
                break;
            }
            self.expect(",", "between parameters")?;
        }
        Ok((out, false))
    }

    /// `const char *p` may move but not write; `char *const p` may write but not move.
    fn constness(&self, st: Storage) -> (bool, bool) {
        if self.star.0 {
            (self.star.1, st.is_const)
        } else {
            (st.is_const, false)
        }
    }

    // ---- top level

    fn program(&mut self) -> R<()> {
        while self.t().tok != Tok::Eof {
            if self.eat(";") {
                continue;
            }
            self.external()?;
        }
        match self.unit.fns.iter().position(|f| f.name == "main") {
            Some(i) if self.unit.fns[i].defined => {}
            _ => {
                return self.errh(
                    Span { line: 1, col: 1, len: 1 },
                    "This program has no main function.",
                    "A C program starts at int main(void) { ... }.",
                );
            }
        }
        Ok(())
    }

    fn external(&mut self) -> R<()> {
        let start = self.sp();
        if !self.starts_type() {
            let f = self.show_tok();
            let hint = match &self.t().tok {
                Tok::Ident(s) if s == "bool" => "Add #include <stdbool.h> at the top.".to_string(),
                Tok::Ident(s) if s.ends_with("_t") => "Add #include <stdint.h> at the top.".to_string(),
                Tok::Punct("}") => "There is one } too many above this line.".to_string(),
                _ => "Outside a function there can only be functions, variables, structs and typedefs.".to_string(),
            };
            return self.errh(start, format!("Expected a type here, but found {f}."), hint);
        }
        let (base, st) = self.specifiers()?;
        if self.eat(";") {
            return Ok(());
        }
        // A function needs its parameter names, so read the declarator by hand first.
        let save = self.pos;
        let mut ret = base.clone();
        while self.eat("*") {
            ret = ret.ptr();
            self.eat_kw("const");
        }
        if let (Tok::Ident(_), Some(Tok::Punct("("))) =
            (&self.t().tok, self.toks.get(self.pos + 1).map(|t| t.tok.clone()))
        {
            if !st.is_typedef {
                let (name, nsp) = self.ident("a function name")?;
                self.pos += 1;
                let (params, _) = self.params()?;
                return self.function(name, nsp, ret, params);
            }
        }
        self.pos = save;
        loop {
            let (name, ty, sp) = self.declarator(base.clone())?;
            if st.is_typedef {
                self.scopes.last_mut().unwrap().insert(name, Sym::Typedef(ty));
            } else if let Ty::Func(_) = ty {
                self.declare_fn(&name, ty, sp, false)?;
            } else {
                self.global(name, ty, sp, st)?;
            }
            if !self.eat(",") {
                break;
            }
        }
        self.expect(";", "after this declaration")
    }

    fn declare_fn(&mut self, name: &str, ty: Ty, sp: Span, define: bool) -> R<usize> {
        if let Some(i) = self.unit.fns.iter().position(|f| f.name == name) {
            let f = &self.unit.fns[i];
            if f.lib && !self.scopes[0].contains_key(name) {
                return self.errh(
                    sp,
                    format!("{name} is the name of a C library function."),
                    "Give yours another name.",
                );
            }
            if f.lib {
                return self.errh(sp, format!("{name} is already a library function."), "Give yours another name.");
            }
            if f.ty != ty {
                let (l, a, c) = (f.line, self.show(&f.ty), self.show(&ty));
                return self.errh(
                    sp,
                    format!("{name} was declared differently on line {l}."),
                    format!("It was {a} and here it is {c}. Make them match."),
                );
            }
            if define && f.defined {
                return self.err(sp, format!("There are two functions called {name}."));
            }
            if define {
                self.unit.fns[i].defined = true;
                self.unit.fns[i].line = sp.line;
            }
            return Ok(i);
        }
        self.unit.fns.push(FnSym { name: name.into(), ty, lib: false, defined: define, line: sp.line });
        let i = self.unit.fns.len() - 1;
        self.scopes[0].insert(name.into(), Sym::Func(i));
        Ok(i)
    }

    fn function(&mut self, name: String, nsp: Span, ret: Ty, params: Vec<Param>) -> R<()> {
        if matches!(ret, Ty::Array(..)) {
            return self.err(nsp, "A function cannot return an array.");
        }
        let ty = Ty::Func(Arc::new(FnTy {
            ret: ret.clone(),
            params: params.iter().map(|p| p.ty.clone()).collect(),
            variadic: false,
        }));
        if self.eat(";") {
            self.declare_fn(&name, ty, nsp, false)?;
            return Ok(());
        }
        if !self.is("{") {
            let f = self.show_tok();
            return self.errh(
                self.sp(),
                format!("Expected {{ to start {name}, or ; to only declare it, but found {f}."),
                "A function body goes in { }.",
            );
        }
        if params.len() > 16 {
            return self.err(nsp, "A function here can take at most 16 parameters.");
        }
        let sym = self.declare_fn(&name, ty, nsp, true)?;
        self.locals = Vec::new();
        self.array_params.clear();
        self.ret = ret.clone();
        self.fname = name.clone();
        self.blocks = vec![0];
        self.next_block = 1;
        self.scopes.push(HashMap::new());
        self.tags.push(HashMap::new());
        let mut ps = Vec::new();
        for Param { name, ty, sp, array, consts } in params {
            let Some(name) = name else {
                return self.err(sp, "This parameter needs a name.");
            };
            self.complete(&ty, sp)?;
            let i = self.add_local(name, ty, sp, true, consts)?;
            if array {
                self.array_params.push(i);
            }
            ps.push(i);
        }
        self.pos += 1;
        let body = self.block_items(nsp)?;
        let end = self.prev_sp();
        self.scopes.pop();
        self.tags.pop();
        if ret != Ty::Void && name != "main" && !always_returns(&body) {
            let s = self.prev_sp();
            self.warn(
                s,
                format!("{name} can reach its end without returning a value."),
                format!("It promises to return {}. Add a return statement here.", self.show(&ret)),
            );
        }
        self.unit.funcs.push(Function {
            sym,
            params: ps,
            locals: std::mem::take(&mut self.locals),
            body,
            line: nsp.line,
            end,
        });
        Ok(())
    }

    fn global(&mut self, name: String, mut ty: Ty, sp: Span, st: Storage) -> R<()> {
        let (is_const, to_const) = self.constness(st);
        let existing = match self.scopes[0].get(&name) {
            Some(Sym::Global(i)) if !self.unit.globals[*i].defined => Some(*i),
            Some(Sym::Global(i)) if !self.is("=") && self.unit.globals[*i].ty == ty => return Ok(()),
            Some(_) => return self.err(sp, format!("{name} is already declared.")),
            None => None,
        };
        let i = existing.unwrap_or_else(|| {
            self.unit.globals.push(Global {
                name: name.clone(),
                ty: ty.clone(),
                data: Vec::new(),
                relocs: Vec::new(),
                is_const,
                to_const,
                line: sp.line,
                defined: false,
            });
            self.unit.globals.len() - 1
        });
        self.scopes[0].insert(name.clone(), Sym::Global(i));
        let init = if self.eat("=") { Some(self.initializer(&mut ty)?) } else { None };
        if matches!(ty, Ty::Array(_, UNSIZED)) {
            return self.errh(
                sp,
                format!("The array {name} needs a size."),
                "Write a number between [ and ], or give it an initial value.",
            );
        }
        self.complete(&ty, sp)?;
        self.finish_global(i, ty, init, st)
    }

    fn finish_global(&mut self, i: usize, ty: Ty, init: Option<Vec<InitItem>>, st: Storage) -> R<()> {
        let size = self.size(&ty) as usize;
        let mut data = vec![0u8; size];
        let mut relocs = Vec::new();
        for it in init.iter().flatten() {
            let n = self.size(&it.ty) as usize;
            let at = it.off as usize;
            if let Some(v) = fold(&it.e) {
                data[at..at + n].copy_from_slice(&(v as u32).to_le_bytes()[..n]);
            } else if let Some(r) = address_const(&it.e) {
                relocs.push((it.off, r));
            } else {
                return self.errh(
                    it.e.sp,
                    "A variable outside a function can only start with a constant.",
                    "Set it inside main instead.",
                );
            }
        }
        let g = &mut self.unit.globals[i];
        g.ty = ty;
        g.data = data;
        g.relocs = relocs;
        g.defined = !st.is_extern || init.is_some();
        Ok(())
    }

    // ---- statements

    fn add_local(
        &mut self,
        name: String,
        ty: Ty,
        sp: Span,
        param: bool,
        (is_const, to_const): (bool, bool),
    ) -> R<usize> {
        if self.scopes.last().unwrap().contains_key(&name) {
            return self.errh(
                sp,
                format!("There is already a variable called {name} here."),
                "Drop the type to give the existing one a new value, or pick another name.",
            );
        }
        self.locals.push(Local {
            name: name.clone(),
            ty,
            param,
            is_const,
            to_const,
            line: sp.line,
            block: *self.blocks.last().unwrap(),
            hidden: false,
        });
        let i = self.locals.len() - 1;
        self.scopes.last_mut().unwrap().insert(name, Sym::Local(i));
        Ok(i)
    }

    fn hidden_local(&mut self, ty: Ty, sp: Span) -> usize {
        self.locals.push(Local {
            name: String::new(),
            ty,
            param: false,
            is_const: false,
            to_const: false,
            line: sp.line,
            block: 0,
            hidden: true,
        });
        self.locals.len() - 1
    }

    fn open(&mut self) -> usize {
        let id = self.next_block;
        self.next_block += 1;
        self.blocks.push(id);
        self.scopes.push(HashMap::new());
        self.tags.push(HashMap::new());
        id
    }
    fn close(&mut self) {
        self.blocks.pop();
        self.scopes.pop();
        self.tags.pop();
    }

    fn block_items(&mut self, open: Span) -> R<Vec<Stmt>> {
        let mut out = Vec::new();
        while !self.eat("}") {
            if self.t().tok == Tok::Eof {
                return self.errh(
                    open,
                    "This { is never closed.",
                    "Count the braces from here down: one } is missing.",
                );
            }
            self.item(&mut out)?;
        }
        Ok(out)
    }

    fn item(&mut self, out: &mut Vec<Stmt>) -> R<()> {
        let label = matches!(
            (&self.t().tok, self.toks.get(self.pos + 1).map(|t| &t.tok)),
            (Tok::Ident(_), Some(Tok::Punct(":")))
        );
        if self.starts_type() && !label {
            self.declaration(out)
        } else {
            out.push(self.statement()?);
            Ok(())
        }
    }

    fn declaration(&mut self, out: &mut Vec<Stmt>) -> R<()> {
        let start = self.sp();
        let (base, st) = self.specifiers()?;
        if self.eat(";") {
            return Ok(());
        }
        let mut from = start;
        loop {
            let (name, mut ty, sp) = self.declarator(base.clone())?;
            if st.is_typedef {
                self.scopes.last_mut().unwrap().insert(name, Sym::Typedef(ty));
            } else if let Ty::Func(_) = ty {
                self.declare_fn(&name, ty, sp, false)?;
            } else if st.is_static {
                let (is_const, to_const) = self.constness(st);
                self.unit.globals.push(Global {
                    name: name.clone(),
                    ty: ty.clone(),
                    data: vec![],
                    relocs: vec![],
                    is_const,
                    to_const,
                    line: sp.line,
                    defined: false,
                });
                let i = self.unit.globals.len() - 1;
                if self.scopes.last().unwrap().contains_key(&name) {
                    return self.err(sp, format!("There is already a variable called {name} here."));
                }
                self.scopes.last_mut().unwrap().insert(name, Sym::Global(i));
                let init = if self.eat("=") { Some(self.initializer(&mut ty)?) } else { None };
                self.complete(&ty, sp)?;
                self.finish_global(i, ty, init, st)?;
            } else {
                if self.is("=") || !matches!(ty, Ty::Array(_, UNSIZED)) {
                    self.complete(&ty, sp)?;
                }
                let consts = self.constness(st);
                let i = self.add_local(name.clone(), ty.clone(), sp, false, consts)?;
                let init = if self.eat("=") { self.initializer(&mut ty)? } else { Vec::new() };
                if matches!(ty, Ty::Array(_, UNSIZED)) {
                    return self.errh(
                        sp,
                        format!("The array {name} needs a size."),
                        "Write a number between [ and ], or give it an initial value.",
                    );
                }
                if self.size(&ty) > 12000 {
                    return self.errh(
                        sp,
                        format!("{name} is too large for the stack, which is 16 KB here."),
                        "Use a smaller array.",
                    );
                }
                self.locals[i].ty = ty.clone();
                let zero = !init.is_empty() && matches!(ty, Ty::Array(..) | Ty::Struct(_)) && !whole_copy(&init, &ty);
                out.push(Stmt { k: SK::Decl { var: i, init, zero }, sp: join(from, self.prev_sp()) });
            }
            if !self.eat(",") {
                break;
            }
            from = self.sp();
        }
        self.expect(";", "after this declaration")
    }

    /// Reads `= ...`. Gives an unsized array its length.
    fn initializer(&mut self, ty: &mut Ty) -> R<Vec<InitItem>> {
        let mut out = Vec::new();
        self.init_into(ty, 0, &mut out)?;
        Ok(out)
    }

    fn init_into(&mut self, ty: &mut Ty, off: u32, out: &mut Vec<InitItem>) -> R<()> {
        let sp = self.sp();
        match ty.clone() {
            Ty::Array(el, n) => {
                if el.is_int() && self.size(&el) == 1 {
                    let braced = self.is("{") && matches!(self.toks[self.pos + 1].tok, Tok::Str(_));
                    if braced {
                        self.pos += 1;
                    }
                    if let Tok::Str(s) = self.t().tok.clone() {
                        self.pos += 1;
                        let len = s.len() as u32 + 1;
                        let n = if n == UNSIZED { len } else { n };
                        *ty = Ty::Array(el.clone(), n);
                        if s.len() as u32 > n {
                            return self.errh(sp, format!("This string needs {len} bytes and the array has {n}."), "Every string ends with a hidden zero byte. Make the array bigger, or leave the size out.");
                        }
                        for (k, c) in s.iter().chain(std::iter::once(&0)).enumerate().take(n as usize) {
                            out.push(InitItem {
                                off: off + k as u32,
                                ty: (*el).clone(),
                                e: num(*c as i8 as i64, Ty::Int, sp),
                            });
                        }
                        if braced {
                            self.expect("}", "to close this initial value")?;
                        }
                        return Ok(());
                    }
                }
                if !self.eat("{") {
                    return self.errh(
                        sp,
                        "An array is given its first values in braces.",
                        "Write it like this: int a[3] = {1, 2, 3};",
                    );
                }
                let es = self.size(&el);
                let (mut i, mut max) = (0u32, 0u32);
                while !self.eat("}") {
                    if self.eat("[") {
                        let isp = self.sp();
                        i = self.const_expr("an index")? as u32;
                        self.expect("]", "after this index")?;
                        self.expect("=", "after this index")?;
                        if n != UNSIZED && i >= n {
                            return self.err(isp, format!("This array has {n} elements, numbered 0 to {}.", n - 1));
                        }
                    }
                    if n != UNSIZED && i >= n {
                        return self.errh(
                            self.sp(),
                            format!("There are more values here than the {n} elements of the array."),
                            "Remove some, or make the array bigger.",
                        );
                    }
                    let mut et = (*el).clone();
                    self.init_into(&mut et, off + i * es, out)?;
                    i += 1;
                    max = max.max(i);
                    if !self.eat(",") && !self.is("}") {
                        let f = self.show_tok();
                        return self.err(self.sp(), format!("Expected , or }} here, but found {f}."));
                    }
                }
                if n == UNSIZED {
                    *ty = Ty::Array(el, max);
                }
                if out.is_empty() {
                    // `= {}` still means every byte is zero.
                    out.push(InitItem { off, ty: Ty::Char, e: num(0, Ty::Int, sp) });
                }
                Ok(())
            }
            Ty::Struct(id) if self.is("{") => {
                self.pos += 1;
                self.complete(ty, sp)?;
                let fields = self.unit.structs[id].fields.clone();
                let mut i = 0;
                while !self.eat("}") {
                    if self.eat(".") {
                        let (fname, fsp) = self.ident("a member name")?;
                        i = match fields.iter().position(|f| f.name == fname) {
                            Some(i) => i,
                            None => return self.no_member(id, &fname, fsp),
                        };
                        self.expect("=", "after this member")?;
                    }
                    let Some(f) = fields.get(i) else {
                        return self.err(
                            self.sp(),
                            format!(
                                "struct {} only has {}.",
                                self.unit.structs[id].name,
                                plural(fields.len(), "member")
                            ),
                        );
                    };
                    let mut ft = f.ty.clone();
                    self.init_into(&mut ft, off + f.off, out)?;
                    i += 1;
                    if !self.eat(",") && !self.is("}") {
                        let f = self.show_tok();
                        return self.err(self.sp(), format!("Expected , or }} here, but found {f}."));
                    }
                }
                if out.is_empty() {
                    out.push(InitItem { off, ty: Ty::Char, e: num(0, Ty::Int, sp) });
                }
                Ok(())
            }
            t => {
                let braced = self.eat("{");
                let e = self.assignment()?;
                let e = self.assign_conv(e, &t, "start it with")?;
                out.push(InitItem { off, ty: t, e });
                if braced {
                    self.eat(",");
                    self.expect("}", "to close this initial value")?;
                }
                Ok(())
            }
        }
    }

    fn condition(&mut self, word: &str) -> R<Expr> {
        self.expect("(", &format!("after {word}"))?;
        let e = self.expr()?;
        self.expect(")", &format!("to close the condition of this {word}"))?;
        if let EK::Assign(l, _) = &e.k {
            if let EK::Local(_) | EK::Global(_) = l.k {
                self.warn(
                    e.sp,
                    "This sets the variable instead of comparing it.",
                    "To compare, use two equals signs: ==",
                );
            }
        }
        self.scalar(e)
    }

    fn scalar(&mut self, e: Expr) -> R<Expr> {
        let e = self.rv(e)?;
        if !e.ty.is_scalar() {
            let t = self.show(&e.ty);
            return self.err(e.sp, format!("This needs a number or a pointer, and this is {t}."));
        }
        Ok(e)
    }

    fn body(&mut self, word: &str) -> R<Stmt> {
        let sp = self.sp();
        if self.is(";") && self.sp().line == self.prev_sp().line {
            self.warn(
                sp,
                format!("This semicolon is the whole body of the {word}."),
                "The lines below it are not part of it. Remove the semicolon if they should be.",
            );
        }
        if self.starts_type() {
            return self.errh(
                sp,
                format!("A declaration cannot be the only body of this {word}."),
                "Put it in braces.",
            );
        }
        self.statement()
    }

    fn statement(&mut self) -> R<Stmt> {
        let sp = self.sp();
        let mk = |k| Ok(Stmt { k, sp });
        if self.eat(";") {
            return mk(SK::Empty);
        }
        if self.eat("{") {
            let id = self.open();
            let items = self.block_items(sp)?;
            self.close();
            return mk(SK::Block(items, id));
        }
        if self.eat_kw("if") {
            let c = self.condition("if")?;
            let then = self.body("if")?;
            let other = if self.eat_kw("else") { Some(Box::new(self.body("else")?)) } else { None };
            return mk(SK::If(c, Box::new(then), other));
        }
        if self.is_kw("else") {
            return self.errh(sp, "This else has no if.", "Check for a missing brace or an extra semicolon above it.");
        }
        if self.eat_kw("while") {
            let c = self.condition("while")?;
            self.loops += 1;
            let body = self.body("while")?;
            self.loops -= 1;
            return mk(SK::While(c, Box::new(body)));
        }
        if self.eat_kw("do") {
            self.loops += 1;
            let body = self.statement()?;
            self.loops -= 1;
            if !self.eat_kw("while") {
                return self.err(self.sp(), "A do block has to be followed by while (...).");
            }
            let c = self.condition("while")?;
            self.expect(";", "after do ... while (...)")?;
            return mk(SK::DoWhile(Box::new(body), c));
        }
        if self.eat_kw("for") {
            self.expect("(", "after for")?;
            let id = self.open();
            let mut init = Vec::new();
            if !self.eat(";") {
                if self.starts_type() {
                    self.declaration(&mut init)?;
                } else {
                    let e = self.expr()?;
                    self.expect(";", "after the first part of this for")?;
                    init.push(Stmt { sp: e.sp, k: SK::Expr(e) });
                }
            }
            let cond = if self.is(";") {
                None
            } else {
                let e = self.expr()?;
                Some(self.scalar(e)?)
            };
            self.expect(";", "after the condition of this for")?;
            let inc = if self.is(")") { None } else { Some(self.expr()?) };
            self.expect(")", "to close this for")?;
            self.loops += 1;
            let body = self.body("for")?;
            self.loops -= 1;
            self.close();
            return mk(SK::Block(vec![Stmt { k: SK::For(init, cond, inc, Box::new(body)), sp }], id));
        }
        if self.eat_kw("switch") {
            self.expect("(", "after switch")?;
            let e = self.expr()?;
            let e = self.rv(e)?;
            if !e.ty.is_int() {
                return self.err(e.sp, "switch works on whole numbers only.");
            }
            let e = self.promote(e);
            self.expect(")", "to close this switch")?;
            self.switches += 1;
            let body = self.statement()?;
            self.switches -= 1;
            return mk(SK::Switch(e, Box::new(body)));
        }
        if self.is_kw("case") || self.is_kw("default") {
            let is_case = self.is_kw("case");
            self.pos += 1;
            if self.switches == 0 {
                return self.err(sp, "case and default only belong inside a switch.");
            }
            let k = if is_case { SK::Case(self.const_expr("a case")?) } else { SK::Default };
            self.expect(":", "after this case")?;
            return mk(k);
        }
        if self.eat_kw("return") {
            if self.eat(";") {
                if self.ret != Ty::Void && self.fname != "main" {
                    let t = self.show(&self.ret);
                    return self.err(sp, format!("{} has to return {t}, and this returns nothing.", self.fname));
                }
                return mk(SK::Return(None));
            }
            let e = self.expr()?;
            if self.ret == Ty::Void {
                return self.errh(
                    e.sp,
                    format!("{} is a void function, so it cannot return a value.", self.fname),
                    "Change void to the type you want to return.",
                );
            }
            if let EK::Addr(x) = &e.k {
                if let EK::Local(i) = x.k {
                    let n = self.locals[i].name.clone();
                    self.warn(
                        e.sp,
                        format!("This returns the address of {n}, which stops existing when the function returns."),
                        "Return the value itself, or use malloc.",
                    );
                }
            }
            if let (EK::Local(i), Ty::Array(..)) = (&e.k, &e.ty) {
                let n = self.locals[*i].name.clone();
                self.warn(
                    e.sp,
                    format!(
                        "This returns the address of the array {n}, which stops existing when the function returns."
                    ),
                    "Let the caller pass an array in, or use malloc.",
                );
            }
            let r = self.ret.clone();
            let e = self.assign_conv(e, &r, "return")?;
            let sp = join(sp, self.prev_sp());
            self.expect(";", "after this return")?;
            return Ok(Stmt { k: SK::Return(Some(e)), sp });
        }
        if self.eat_kw("break") {
            if self.loops == 0 && self.switches == 0 {
                return self.err(sp, "break only works inside a loop or a switch.");
            }
            self.expect(";", "after break")?;
            return mk(SK::Break);
        }
        if self.eat_kw("continue") {
            if self.loops == 0 {
                return self.err(sp, "continue only works inside a loop.");
            }
            self.expect(";", "after continue")?;
            return mk(SK::Continue);
        }
        if self.is_kw("goto") {
            return self.errh(sp, "goto is not available in Lowstack.", "Use a loop, break or a function.");
        }
        let e = self.expr()?;
        match &e.k {
            EK::Bin(BinOp::Eq, ..) => self.warn(
                e.sp,
                "This compares two values and throws the answer away.",
                "To store a value, use a single equals sign: =",
            ),
            EK::Num(_) | EK::Local(_) | EK::Global(_) | EK::Bin(..) | EK::Deref(_) => self.warn(
                e.sp,
                "This line works something out and then throws it away.",
                "Store the result in a variable, or remove the line.",
            ),
            EK::Func(i) => {
                let n = self.unit.fns[*i].name.clone();
                self.warn(e.sp, format!("This names {n} without calling it."), format!("Write {n}() to call it."));
            }
            _ => {}
        }
        let sp = join(sp, self.prev_sp());
        self.expect(";", "after this statement")?;
        Ok(Stmt { k: SK::Expr(e), sp })
    }

    // ---- expressions

    fn const_expr(&mut self, what: &str) -> R<i64> {
        let e = self.conditional()?;
        match fold(&e) {
            Some(v) => Ok(v),
            None => self.err(e.sp, format!("{} has to be a constant.", cap(what))),
        }
    }

    fn expr(&mut self) -> R<Expr> {
        let mut e = self.assignment()?;
        while self.eat(",") {
            let r = self.assignment()?;
            let r = self.rv(r)?;
            let (ty, sp) = (r.ty.clone(), join(e.sp, r.sp));
            e = Expr { k: EK::Comma(b(e), b(r)), ty, sp };
        }
        Ok(e)
    }

    /// Arrays become pointers to their first element, functions become pointers.
    fn rv(&mut self, e: Expr) -> R<Expr> {
        let sp = e.sp;
        match e.ty.clone() {
            Ty::Array(t, _) => Ok(Expr { k: EK::Decay(b(e)), ty: Ty::Ptr(t), sp }),
            Ty::Func(_) => {
                let ty = e.ty.clone().ptr();
                Ok(Expr { k: e.k, ty, sp })
            }
            _ => Ok(e),
        }
    }

    fn promote(&self, e: Expr) -> Expr {
        match e.ty {
            Ty::Bool | Ty::Char | Ty::UChar | Ty::Short | Ty::UShort => cast(e, Ty::Int),
            _ => e,
        }
    }

    fn usual(&self, l: Expr, r: Expr) -> (Expr, Expr, Ty) {
        let (l, r) = (self.promote(l), self.promote(r));
        let t = if l.ty == Ty::UInt || r.ty == Ty::UInt { Ty::UInt } else { Ty::Int };
        (cast(l, t.clone()), cast(r, t.clone()), t)
    }

    fn is_null(e: &Expr) -> bool {
        matches!(e.k, EK::Num(0)) || matches!(&e.k, EK::Cast(x) if e.ty == Ty::Void.ptr() && matches!(x.k, EK::Num(0)))
    }

    fn assign_conv(&mut self, e: Expr, to: &Ty, verb: &str) -> R<Expr> {
        let e = self.rv(e)?;
        let (f, t) = (self.show(&e.ty), self.show(to));
        if e.ty == *to {
            return Ok(e);
        }
        if e.ty.is_int() && to.is_int() {
            return Ok(cast(e, to.clone()));
        }
        if to.is_ptr() {
            if Self::is_null(&e) {
                return Ok(cast(e, to.clone()));
            }
            if let Ty::Ptr(from) = &e.ty {
                let Ty::Ptr(want) = to else { unreachable!() };
                if **from == Ty::Void || **want == Ty::Void {
                    return Ok(cast(e, to.clone()));
                }
                if let Ty::Ptr(inner) = &**from {
                    if **inner == **want {
                        return self.errh(
                            e.sp,
                            format!("This is {f}, and {t} is needed here."),
                            "There is one & too many, or one * too few.",
                        );
                    }
                }
                return self.errh(e.sp, format!("This is {f}, and {t} is needed here."), format!("They point at different types, so reading through it would misread the bytes. Add a cast, ({t}), only if you mean to."));
            }
            if e.ty.is_int() {
                let want = to.pointee().cloned().unwrap_or(Ty::Void);
                let h = match &e.k {
                    EK::Local(i) if self.locals[*i].ty == want => {
                        format!("To pass its address, write &{}.", self.locals[*i].name)
                    }
                    EK::Global(i) if self.unit.globals[*i].ty == want => {
                        format!("To pass its address, write &{}.", self.unit.globals[*i].name)
                    }
                    _ => "A pointer holds an address, such as &x or the result of malloc.".into(),
                };
                return self.errh(e.sp, format!("This is a number ({f}), and an address ({t}) is needed here."), h);
            }
        }
        if e.ty.is_ptr() && to.is_int() {
            if *to == Ty::Bool {
                return Ok(cast(e, Ty::Bool));
            }
            return self.errh(
                e.sp,
                format!("This is an address ({f}), and a number ({t}) is needed here."),
                "To use the value it points to, put * in front.",
            );
        }
        if e.ty == Ty::Void {
            return self.err(e.sp, format!("This call returns nothing, so there is nothing to {verb}."));
        }
        self.err(e.sp, format!("This is {f}, and {t} is needed here."))
    }

    fn lvalue(&self, e: &Expr, what: &str) -> R<()> {
        let mut root = e;
        loop {
            match &root.k {
                EK::Local(i) => {
                    if self.locals[*i].is_const {
                        return self.err(e.sp, format!("{} is const, so it cannot be changed.", self.locals[*i].name));
                    }
                    break;
                }
                EK::Global(i) => {
                    if self.unit.globals[*i].is_const {
                        return self
                            .err(e.sp, format!("{} is const, so it cannot be changed.", self.unit.globals[*i].name));
                    }
                    break;
                }
                EK::Member(x, _) => root = x,
                EK::Deref(p) => {
                    if let Some(n) = self.points_to_const(p) {
                        return self
                            .err(e.sp, format!("{n} points to const data, so what it points to cannot be changed."));
                    }
                    break;
                }
                _ => {
                    return self.errh(
                        e.sp,
                        format!("{what} needs a variable on this side."),
                        "Only something with a place in memory can be given a value.",
                    )
                }
            }
        }
        if let Ty::Array(..) = e.ty {
            return self.errh(
                e.sp,
                "A whole array cannot be assigned at once.",
                "Copy its elements in a loop, or use memcpy. For text, use strcpy.",
            );
        }
        Ok(())
    }

    fn points_to_const(&self, p: &Expr) -> Option<String> {
        match &p.k {
            EK::Local(i) => Some(&self.locals[*i]).filter(|l| l.to_const).map(|l| l.name.clone()),
            EK::Global(i) => Some(&self.unit.globals[*i]).filter(|g| g.to_const).map(|g| g.name.clone()),
            EK::Decay(x) => match &x.k {
                EK::Local(i) => Some(&self.locals[*i]).filter(|l| l.is_const).map(|l| l.name.clone()),
                EK::Global(i) => Some(&self.unit.globals[*i]).filter(|g| g.is_const).map(|g| g.name.clone()),
                _ => None,
            },
            EK::PtrAdd { p, .. } => self.points_to_const(p),
            EK::IncDec { lhs, .. } => self.points_to_const(lhs),
            _ => None,
        }
    }

    fn assignment(&mut self) -> R<Expr> {
        let l = self.conditional()?;
        let sp0 = self.sp();
        let Tok::Punct(op) = self.t().tok.clone() else { return Ok(l) };
        if op == "=" {
            self.pos += 1;
            self.lvalue(&l, "=")?;
            let r = self.assignment()?;
            let r = self.assign_conv(r, &l.ty, "store")?;
            let (ty, sp) = (l.ty.clone(), join(l.sp, r.sp));
            return Ok(Expr { k: EK::Assign(b(l), b(r)), ty, sp });
        }
        let bop = match op {
            "+=" => BinOp::Add,
            "-=" => BinOp::Sub,
            "*=" => BinOp::Mul,
            "/=" => BinOp::Div,
            "%=" => BinOp::Rem,
            "&=" => BinOp::And,
            "|=" => BinOp::Or,
            "^=" => BinOp::Xor,
            "<<=" => BinOp::Shl,
            ">>=" => BinOp::Shr,
            _ => return Ok(l),
        };
        self.pos += 1;
        self.lvalue(&l, op)?;
        let r = self.assignment()?;
        let r = self.rv(r)?;
        let (ty, sp) = (l.ty.clone(), join(l.sp, r.sp));
        if l.ty.is_ptr() {
            if !matches!(bop, BinOp::Add | BinOp::Sub) || !r.ty.is_int() {
                return self.err(sp0, format!("{op} does not work on a pointer."));
            }
            let scale = self.pointee_size(&l.ty, l.sp)?;
            let r = self.promote(r);
            return Ok(Expr { k: EK::AssignOp { op: bop, lhs: b(l), rhs: b(r), calc: Ty::UInt, scale }, ty, sp });
        }
        if !l.ty.is_int() || !r.ty.is_int() {
            return self.err(sp0, format!("{op} works on numbers only."));
        }
        let calc = if matches!(bop, BinOp::Shl | BinOp::Shr) {
            if l.ty == Ty::UInt {
                Ty::UInt
            } else {
                Ty::Int
            }
        } else if l.ty == Ty::UInt || r.ty == Ty::UInt {
            Ty::UInt
        } else {
            Ty::Int
        };
        let r = cast(self.promote(r), calc.clone());
        Ok(Expr { k: EK::AssignOp { op: bop, lhs: b(l), rhs: b(r), calc, scale: 1 }, ty, sp })
    }

    fn conditional(&mut self) -> R<Expr> {
        let c = self.binary(0)?;
        if !self.eat("?") {
            return Ok(c);
        }
        let c = self.scalar(c)?;
        let x = self.expr()?;
        let x = self.rv(x)?;
        self.expect(":", "in this ? : expression")?;
        let y = self.conditional()?;
        let y = self.rv(y)?;
        let sp = join(c.sp, y.sp);
        let (x, y, ty) = if x.ty.is_int() && y.ty.is_int() {
            self.usual(x, y)
        } else if x.ty == y.ty {
            let t = x.ty.clone();
            (x, y, t)
        } else if x.ty.is_ptr() && Self::is_null(&y) {
            let t = x.ty.clone();
            (x, cast(y, t.clone()), t)
        } else if y.ty.is_ptr() && Self::is_null(&x) {
            let t = y.ty.clone();
            (cast(x, t.clone()), y, t)
        } else {
            return self.err(
                sp,
                format!(
                    "The two sides of this ? : have different types, {} and {}.",
                    self.show(&x.ty),
                    self.show(&y.ty)
                ),
            );
        };
        Ok(Expr { k: EK::Cond(b(c), b(x), b(y)), ty, sp })
    }

    fn pointee_size(&self, t: &Ty, sp: Span) -> R<u32> {
        let p = t.pointee().cloned().unwrap_or(Ty::Void);
        if p == Ty::Void {
            return self.errh(
                sp,
                "A void * has no element size, so it cannot be moved or indexed.",
                "Cast it to the type it points at first.",
            );
        }
        self.complete(&p, sp)?;
        Ok(self.size(&p))
    }

    fn binary(&mut self, min: u8) -> R<Expr> {
        let mut l = self.unary()?;
        loop {
            let Tok::Punct(op) = self.t().tok.clone() else { return Ok(l) };
            let Some(prec) = prec(op) else { return Ok(l) };
            if prec < min {
                return Ok(l);
            }
            let osp = self.sp();
            self.pos += 1;
            let r = self.binary(prec + 1)?;
            l = self.make_binary(op, osp, l, r)?;
        }
    }

    fn make_binary(&mut self, op: &'static str, osp: Span, l: Expr, r: Expr) -> R<Expr> {
        let sp = join(l.sp, r.sp);
        // `a & b == c` reads as `a & (b == c)`.
        if matches!(op, "&" | "|" | "^") {
            for side in [&l, &r] {
                if let EK::Bin(BinOp::Eq | BinOp::Ne, ..) = side.k {
                    if side.sp != sp && !self.in_parens(side.sp) {
                        self.warn(
                            side.sp,
                            format!("C compares before it applies {op}."),
                            "Put parentheses around the part you want done first.",
                        );
                    }
                }
            }
        }
        if matches!(op, "&&" | "||") {
            let (l, r) = (self.scalar(l)?, self.scalar(r)?);
            let k = if op == "&&" { EK::LogAnd(b(l), b(r)) } else { EK::LogOr(b(l), b(r)) };
            return Ok(Expr { k, ty: Ty::Int, sp });
        }
        let (l, r) = (self.rv(l)?, self.rv(r)?);
        if l.ty == Ty::Void || r.ty == Ty::Void {
            return self.err(
                if l.ty == Ty::Void { l.sp } else { r.sp },
                "This call returns nothing, so there is no value to use here.",
            );
        }
        let bop = match op {
            "+" => BinOp::Add,
            "-" => BinOp::Sub,
            "*" => BinOp::Mul,
            "/" => BinOp::Div,
            "%" => BinOp::Rem,
            "&" => BinOp::And,
            "|" => BinOp::Or,
            "^" => BinOp::Xor,
            "<<" => BinOp::Shl,
            ">>" => BinOp::Shr,
            "<" => BinOp::Lt,
            "<=" => BinOp::Le,
            ">" => BinOp::Gt,
            ">=" => BinOp::Ge,
            "==" => BinOp::Eq,
            _ => BinOp::Ne,
        };
        let cmp = matches!(bop, BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne);
        if l.ty.is_ptr() || r.ty.is_ptr() {
            if cmp {
                let ok = l.ty == r.ty
                    || Self::is_null(&l)
                    || Self::is_null(&r)
                    || l.ty == Ty::Void.ptr()
                    || r.ty == Ty::Void.ptr();
                if !ok {
                    let (a, c) = (self.show(&l.ty), self.show(&r.ty));
                    let h = if l.ty.is_int() || r.ty.is_int() {
                        "To compare the value it points to, put * in front of the pointer."
                    } else {
                        "They point at different types."
                    };
                    return self.errh(sp, format!("This compares {a} with {c}."), h);
                }
                return Ok(Expr { k: EK::Bin(bop, b(cast(l, Ty::UInt)), b(cast(r, Ty::UInt))), ty: Ty::Int, sp });
            }
            if bop == BinOp::Sub && l.ty.is_ptr() && l.ty == r.ty {
                let scale = self.pointee_size(&l.ty, l.sp)?;
                return Ok(Expr { k: EK::PtrDiff { a: b(l), b: b(r), scale }, ty: Ty::Int, sp });
            }
            if (bop == BinOp::Add || bop == BinOp::Sub) && l.ty.is_ptr() && r.ty.is_int() {
                let scale = self.pointee_size(&l.ty, l.sp)?;
                let ty = l.ty.clone();
                let r = self.promote(r);
                return Ok(Expr { k: EK::PtrAdd { p: b(l), i: b(r), scale, sub: bop == BinOp::Sub }, ty, sp });
            }
            if bop == BinOp::Add && l.ty.is_int() && r.ty.is_ptr() {
                let scale = self.pointee_size(&r.ty, r.sp)?;
                let ty = r.ty.clone();
                let l = self.promote(l);
                return Ok(Expr { k: EK::PtrAdd { p: b(r), i: b(l), scale, sub: false }, ty, sp });
            }
            return self.errh(
                osp,
                format!("{op} does not work on {} and {}.", self.show(&l.ty), self.show(&r.ty)),
                "To use the value a pointer points to, put * in front of it.",
            );
        }
        if !l.ty.is_int() || !r.ty.is_int() {
            let bad = if l.ty.is_int() { &r } else { &l };
            return self.err(bad.sp, format!("{op} works on numbers, and this is {}.", self.show(&bad.ty)));
        }
        if matches!(bop, BinOp::Div | BinOp::Rem) && matches!(r.k, EK::Num(0)) {
            return self.err(r.sp, "This divides by zero.");
        }
        if matches!(bop, BinOp::Shl | BinOp::Shr) {
            let l = self.promote(l);
            let r = self.promote(r);
            if let EK::Num(n) = r.k {
                if !(0..32).contains(&n) {
                    self.warn(
                        r.sp,
                        format!("Shifting a 32-bit number by {n} has no defined result in C."),
                        "Shift by 0 to 31.",
                    );
                }
            }
            let ty = l.ty.clone();
            return Ok(simplify(Expr { k: EK::Bin(bop, b(l), b(r)), ty, sp }));
        }
        let signed_mix = cmp
            && ((l.ty == Ty::UInt && r.ty == Ty::Int && !matches!(r.k, EK::Num(n) if n >= 0))
                || (r.ty == Ty::UInt && l.ty == Ty::Int && !matches!(l.k, EK::Num(n) if n >= 0)));
        if signed_mix && !matches!(bop, BinOp::Eq | BinOp::Ne) {
            self.warn(
                sp,
                "This compares a signed int with an unsigned one.",
                "C turns the int into unsigned first, so -1 becomes 4294967295. Make both the same type.",
            );
        }
        let (l, r, t) = self.usual(l, r);
        Ok(simplify(Expr { k: EK::Bin(bop, b(l), b(r)), ty: if cmp { Ty::Int } else { t }, sp }))
    }

    fn in_parens(&self, sp: Span) -> bool {
        self.toks.iter().any(|t| t.line == sp.line && t.col < sp.col && t.tok == Tok::Punct("(") && t.col + 1 == sp.col)
    }

    fn unary(&mut self) -> R<Expr> {
        let sp = self.sp();
        let Tok::Punct(op) = self.t().tok.clone() else {
            if self.is_kw("sizeof") {
                self.pos += 1;
                return self.size_of(sp);
            }
            return self.postfix();
        };
        match op {
            "-" | "+" | "~" => {
                self.pos += 1;
                let e = self.unary()?;
                let e = self.rv(e)?;
                if !e.ty.is_int() {
                    return self.err(e.sp, format!("{op} works on numbers, and this is {}.", self.show(&e.ty)));
                }
                let e = self.promote(e);
                let (ty, s) = (e.ty.clone(), join(sp, e.sp));
                Ok(match op {
                    "+" => e,
                    "-" => simplify(Expr { k: EK::Neg(b(e)), ty, sp: s }),
                    _ => simplify(Expr { k: EK::BitNot(b(e)), ty, sp: s }),
                })
            }
            "!" => {
                self.pos += 1;
                let e = self.unary()?;
                let e = self.scalar(e)?;
                let s = join(sp, e.sp);
                Ok(Expr { k: EK::LogNot(b(e)), ty: Ty::Int, sp: s })
            }
            "&" => {
                self.pos += 1;
                let e = self.unary()?;
                let s = join(sp, e.sp);
                if let EK::Func(_) = e.k {
                    let ty = e.ty.clone().ptr();
                    return Ok(Expr { k: e.k, ty, sp: s });
                }
                let ok = matches!(e.k, EK::Local(_) | EK::Global(_) | EK::Deref(_) | EK::Member(..) | EK::Str(_));
                if !ok {
                    return self.errh(
                        e.sp,
                        "Only something stored in memory has an address.",
                        "Put the value in a variable first, then take the address of that.",
                    );
                }
                let ty = e.ty.clone().ptr();
                if let EK::Deref(p) = e.k {
                    return Ok(Expr { k: p.k, ty, sp: s });
                }
                Ok(Expr { k: EK::Addr(b(e)), ty, sp: s })
            }
            "*" => {
                self.pos += 1;
                let e = self.unary()?;
                let e = self.rv(e)?;
                self.deref(e, sp)
            }
            "++" | "--" => {
                self.pos += 1;
                let e = self.unary()?;
                self.inc_dec(e, op, false, sp)
            }
            "(" => {
                self.pos += 1;
                if self.starts_type() {
                    let (base, _) = self.specifiers()?;
                    let (n, ty, _) = self.declarator_opt(base)?;
                    if n.is_some() {
                        return self.err(self.sp(), "A cast holds only a type, not a name.");
                    }
                    self.expect(")", "to close this cast")?;
                    let e = self.unary()?;
                    let e = self.rv(e)?;
                    if ty == Ty::Void {
                        let s = join(sp, e.sp);
                        return Ok(Expr { k: EK::Cast(b(e)), ty, sp: s });
                    }
                    if !e.ty.is_scalar() || !ty.is_scalar() {
                        return self.err(
                            join(sp, e.sp),
                            format!("{} cannot be cast to {}.", cap(&self.show(&e.ty)), self.show(&ty)),
                        );
                    }
                    let mut c = cast(e, ty);
                    c.sp = join(sp, c.sp);
                    return Ok(c);
                }
                self.pos -= 1;
                self.postfix()
            }
            _ => self.postfix(),
        }
    }

    fn size_of(&mut self, sp: Span) -> R<Expr> {
        if self.is("(") {
            self.pos += 1;
            if self.starts_type() {
                let (base, _) = self.specifiers()?;
                let (_, ty, tsp) = self.declarator_opt(base)?;
                self.expect(")", "to close sizeof")?;
                self.complete(&ty, tsp)?;
                return Ok(num(self.size(&ty) as i64, Ty::UInt, join(sp, self.prev_sp())));
            }
            self.pos -= 1;
        }
        let e = self.unary()?;
        if let EK::Local(i) = e.k {
            if self.array_params.contains(&i) {
                let n = self.locals[i].name.clone();
                self.warn(
                    e.sp,
                    format!("Inside this function {n} is a pointer, so its size is 4 however long the array is."),
                    "Pass the length in as another parameter.",
                );
            }
        }
        self.complete(&e.ty, e.sp)?;
        Ok(num(self.size(&e.ty) as i64, Ty::UInt, join(sp, e.sp)))
    }

    fn deref(&self, e: Expr, sp: Span) -> R<Expr> {
        let s = join(sp, e.sp);
        match e.ty.clone() {
            Ty::Ptr(t) => {
                if *t == Ty::Void {
                    return self.errh(
                        s,
                        "A void * does not say what it points at, so it cannot be read.",
                        "Cast it first, for example *(int *)p.",
                    );
                }
                if let Ty::Func(_) = *t {
                    return Ok(Expr { k: e.k, ty: (*t).clone(), sp: s });
                }
                self.complete(&t, e.sp)?;
                if let EK::Addr(x) = e.k {
                    return Ok(*x);
                }
                Ok(Expr { k: EK::Deref(b(e)), ty: (*t).clone(), sp: s })
            }
            t => self.errh(
                s,
                format!("* follows a pointer, and this is {}.", self.show(&t)),
                "Remove the *, or check which variable holds the address.",
            ),
        }
    }

    fn inc_dec(&mut self, e: Expr, op: &str, post: bool, sp: Span) -> R<Expr> {
        self.lvalue(&e, op)?;
        let s = if post { join(e.sp, sp) } else { join(sp, e.sp) };
        let d = if op == "++" { 1 } else { -1 };
        let delta = if e.ty.is_ptr() { d * self.pointee_size(&e.ty, e.sp)? as i32 } else { d };
        if !e.ty.is_scalar() {
            return self.err(s, format!("{op} works on numbers and pointers only."));
        }
        let ty = e.ty.clone();
        Ok(Expr { k: EK::IncDec { lhs: b(e), delta, post }, ty, sp: s })
    }

    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        loop {
            let sp = self.sp();
            if self.eat("[") {
                let i = self.expr()?;
                self.expect("]", "after this index")?;
                let end = self.prev_sp();
                let (l, r) = (self.rv(e)?, self.rv(i)?);
                let (p, i) = if l.ty.is_ptr() { (l, r) } else { (r, l) };
                if !p.ty.is_ptr() {
                    return self
                        .err(p.sp, format!("[ ] needs an array or a pointer, and this is {}.", self.show(&p.ty)));
                }
                if !i.ty.is_int() {
                    return self.err(i.sp, "An index has to be a whole number.");
                }
                let scale = self.pointee_size(&p.ty, p.sp)?;
                if let (EK::Decay(a), EK::Num(n)) = (&p.k, &i.k) {
                    if let Ty::Array(_, len) = a.ty {
                        if *n < 0 || *n >= len as i64 {
                            let name = self.name_of(a);
                            self.warn(
                                i.sp,
                                format!("{name} has {}, numbered 0 to {}.", plural(len as usize, "element"), len - 1),
                                format!("Index {n} is outside it."),
                            );
                        }
                    }
                }
                let (ty, s) = (p.ty.clone(), join(p.sp, end));
                let i = self.promote(i);
                let add = if matches!(i.k, EK::Num(0)) {
                    p
                } else {
                    Expr { k: EK::PtrAdd { p: b(p), i: b(i), scale, sub: false }, ty, sp: s }
                };
                e = self.deref(add, s)?;
                e.sp = s;
                continue;
            }
            if self.eat(".") {
                let (n, nsp) = self.ident("a member name")?;
                if let Ty::Ptr(t) = &e.ty {
                    if let Ty::Struct(_) = **t {
                        return self.errh(
                            sp,
                            "This is a pointer to a struct, so . does not reach its members.",
                            format!("Use -> instead: ->{n}"),
                        );
                    }
                }
                e = self.member(e, &n, nsp)?;
                continue;
            }
            if self.eat("->") {
                let (n, nsp) = self.ident("a member name")?;
                if let Ty::Struct(_) = e.ty {
                    return self.errh(
                        sp,
                        "This is the struct itself, not a pointer to it.",
                        format!("Use . instead: .{n}"),
                    );
                }
                let p = self.rv(e)?;
                let s = p.sp;
                let d = self.deref(p, s)?;
                e = self.member(d, &n, nsp)?;
                continue;
            }
            if self.is("++") || self.is("--") {
                let op = if self.is("++") { "++" } else { "--" };
                self.pos += 1;
                e = self.inc_dec(e, op, true, sp)?;
                continue;
            }
            if self.is("(") {
                e = self.call(e)?;
                continue;
            }
            return Ok(e);
        }
    }

    fn name_of(&self, e: &Expr) -> String {
        match &e.k {
            EK::Local(i) => self.locals[*i].name.clone(),
            EK::Global(i) => self.unit.globals[*i].name.clone(),
            _ => "This array".into(),
        }
    }

    fn no_member<T>(&self, id: usize, n: &str, sp: Span) -> R<T> {
        let d = &self.unit.structs[id];
        let names: Vec<_> = d.fields.iter().map(|f| f.name.as_str()).collect();
        self.errh(
            sp,
            format!("struct {} has no member called {n}.", d.name),
            format!("Its members are {}.", names.join(", ")),
        )
    }

    fn member(&mut self, e: Expr, n: &str, nsp: Span) -> R<Expr> {
        let Ty::Struct(id) = e.ty else {
            return self.err(nsp, format!("Only a struct has members, and this is {}.", self.show(&e.ty)));
        };
        self.complete(&e.ty, e.sp)?;
        let Some(f) = self.unit.structs[id].fields.iter().find(|f| f.name == n).cloned() else {
            return self.no_member(id, n, nsp);
        };
        let sp = join(e.sp, nsp);
        Ok(Expr { k: EK::Member(b(e), f.off), ty: f.ty, sp })
    }

    fn call(&mut self, f: Expr) -> R<Expr> {
        self.pos += 1;
        let mut args = Vec::new();
        while !self.eat(")") {
            args.push(self.assignment()?);
            if !self.eat(",") && !self.is(")") {
                let t = self.show_tok();
                return self.err(self.sp(), format!("Expected , or ) in this call, but found {t}."));
            }
        }
        let sp = join(f.sp, self.prev_sp());
        let fty = match &f.ty {
            Ty::Func(t) => t.clone(),
            Ty::Ptr(p) => match &**p {
                Ty::Func(t) => t.clone(),
                _ => return self.err(f.sp, "This is not a function, so it cannot be called."),
            },
            _ => return self.err(f.sp, "This is not a function, so it cannot be called."),
        };
        let name = match &f.k {
            EK::Func(i) => self.unit.fns[*i].name.clone(),
            _ => "This function".into(),
        };
        if args.len() < fty.params.len() || (args.len() > fty.params.len() && !fty.variadic) {
            let ps: Vec<_> = fty.params.iter().map(|p| self.show(p)).collect();
            let takes = if ps.is_empty() {
                "no arguments".into()
            } else {
                format!("{} ({})", plural(ps.len(), "argument"), ps.join(", "))
            };
            return self.err(sp, format!("{name} takes {takes}, and this gives it {}.", args.len()));
        }
        if args.len() > 32 {
            return self.err(sp, "A call here can pass at most 32 arguments.");
        }
        if fty.variadic {
            self.check_format(&name, &args)?;
        }
        let mut out = Vec::new();
        for (i, a) in args.into_iter().enumerate() {
            out.push(match fty.params.get(i) {
                Some(t) => self.assign_conv(a, t, "pass")?,
                None => {
                    let a = self.rv(a)?;
                    if !a.ty.is_scalar() {
                        return self.err(a.sp, format!("{} cannot be passed to {name}.", cap(&self.show(&a.ty))));
                    }
                    self.promote(a)
                }
            });
        }
        let tmp = matches!(fty.ret, Ty::Struct(_)).then(|| self.hidden_local(fty.ret.clone(), sp));
        Ok(Expr { k: EK::Call { f: b(f), args: out, tmp }, ty: fty.ret.clone(), sp })
    }

    /// Checks the arguments of printf and scanf against the format string.
    fn check_format(&mut self, name: &str, args: &[Expr]) -> R<()> {
        let at = match name {
            "sprintf" => 1,
            "snprintf" => 2,
            _ => 0,
        };
        let Some(Expr { k: EK::Str(si), sp: fsp, .. }) = args.get(at) else { return Ok(()) };
        let (fmt, fsp) = (self.unit.strings[*si].clone(), *fsp);
        let is_scan = name == "scanf";
        let mut k = at + 1;
        let mut i = 0;
        while i < fmt.len() {
            if fmt[i] != b'%' {
                i += 1;
                continue;
            }
            let from = i;
            i += 1;
            while i < fmt.len()
                && matches!(fmt[i], b'-' | b'+' | b' ' | b'#' | b'0'..=b'9' | b'.' | b'*' | b'l' | b'h' | b'z')
            {
                // A star takes the number from the arguments.
                if fmt[i] == b'*' && !is_scan {
                    if args.get(k).is_none_or(|a| !a.ty.is_int()) {
                        return self.err(fsp, "The * in this format needs an int of its own, in front of the value.");
                    }
                    k += 1;
                }
                i += 1;
            }
            let Some(&c) = fmt.get(i) else {
                return self.err(fsp, "This format string ends in the middle of a %.");
            };
            i += 1;
            if c == b'%' {
                continue;
            }
            let spec = String::from_utf8_lossy(&fmt[from..i]).to_string();
            if matches!(c, b'f' | b'g' | b'e') {
                return self.errh(
                    fsp,
                    format!("{spec} prints a floating-point number, and this machine has none."),
                    "Use %d with an int.",
                );
            }
            if !matches!(c, b'd' | b'i' | b'u' | b'x' | b'X' | b'c' | b's' | b'p' | b'o') {
                return self.err(fsp, format!("{spec} is not a format {name} knows."));
            }
            let Some(a) = args.get(k) else {
                return self.errh(
                    fsp,
                    format!("The format string asks for more values than {name} is given."),
                    format!("{spec} has no value to go with it."),
                );
            };
            k += 1;
            let shown = self.show(&a.ty);
            let is_text = |t: &Ty| matches!(t.pointee(), Some(Ty::Char | Ty::UChar));
            if is_scan {
                let want_text = c == b's';
                if a.ty.is_int() {
                    return self.errh(
                        a.sp,
                        format!("{name} needs the address of the variable to fill in."),
                        "Put & in front of it.",
                    );
                }
                if want_text && !is_text(&a.ty) {
                    self.warn(
                        a.sp,
                        format!("{spec} reads text into a char array, and this is {shown}."),
                        "Match the format to the variable.",
                    );
                }
                continue;
            }
            let bad = match c {
                b's' => !is_text(&a.ty),
                b'p' => !matches!(a.ty, Ty::Ptr(_) | Ty::Array(..) | Ty::Func(_)),
                _ => !a.ty.is_int(),
            };
            if bad {
                let want = match c {
                    b's' => "text (char *)",
                    b'p' => "an address",
                    b'c' => "a character",
                    _ => "a whole number",
                };
                let hint = match (c, &a.ty) {
                    (b's', Ty::Char | Ty::UChar) => "Use %c for a single character.".into(),
                    (b's', t) if t.is_int() => "Use %d for a number.".into(),
                    (_, t) if is_text(t) => "Use %s for text.".into(),
                    (_, Ty::Ptr(_) | Ty::Array(..)) => {
                        "Use %p for an address, or put * in front to print the value it points to.".to_string()
                    }
                    _ => "Match the format to the value.".into(),
                };
                self.warn(a.sp, format!("{spec} prints {want}, and this is {shown}."), hint);
            }
        }
        if k < args.len() {
            let a = &args[k];
            self.warn(
                a.sp,
                format!("{name} is given this value, and nothing in the format string prints it."),
                "Add a % for it, such as %d.",
            );
        }
        Ok(())
    }

    fn primary(&mut self) -> R<Expr> {
        let sp = self.sp();
        match self.t().tok.clone() {
            Tok::Num(v, u) => {
                self.pos += 1;
                Ok(num(v, if u { Ty::UInt } else { Ty::Int }, sp))
            }
            Tok::Char(v) => {
                self.pos += 1;
                Ok(num(v, Ty::Int, sp))
            }
            Tok::Str(s) => {
                self.pos += 1;
                let n = s.len() as u32 + 1;
                let i = self.unit.strings.iter().position(|x| *x == s).unwrap_or_else(|| {
                    self.unit.strings.push(s);
                    self.unit.strings.len() - 1
                });
                Ok(Expr { k: EK::Str(i), ty: Ty::Char.array(n), sp })
            }
            Tok::Punct("(") => {
                self.pos += 1;
                let mut e = self.expr()?;
                self.expect(")", "to match the ( before it")?;
                e.sp = join(sp, self.prev_sp());
                Ok(e)
            }
            Tok::Ident(n) => {
                if KEYWORDS.contains(&n.as_str()) {
                    return self.err(sp, format!("Expected a value, but found {n}."));
                }
                self.pos += 1;
                match self.find(&n).cloned() {
                    Some(Sym::Local(i)) => Ok(Expr { k: EK::Local(i), ty: self.locals[i].ty.clone(), sp }),
                    Some(Sym::Global(i)) => Ok(Expr { k: EK::Global(i), ty: self.unit.globals[i].ty.clone(), sp }),
                    Some(Sym::Func(i)) => Ok(Expr { k: EK::Func(i), ty: self.unit.fns[i].ty.clone(), sp }),
                    Some(Sym::Const(v, u)) => Ok(num(v, if u { Ty::UInt } else { Ty::Int }, sp)),
                    Some(Sym::Typedef(_)) => self.err(sp, format!("{n} is a type, and a value is needed here.")),
                    None => self.unknown(&n, sp),
                }
            }
            _ => {
                let f = self.show_tok();
                self.err(sp, format!("Expected a value, but found {f}."))
            }
        }
    }

    fn unknown(&mut self, n: &str, sp: Span) -> R<Expr> {
        if n == "NULL"
            && self.headers.iter().any(|h| matches!(h.as_str(), "stdio.h" | "stdlib.h" | "string.h" | "stddef.h"))
        {
            return Ok(cast(num(0, Ty::Int, sp), Ty::Void.ptr()));
        }
        if let (Some(at), true) = (libc::device(n), self.headers.iter().any(|h| h == "board.h")) {
            let p = Expr { k: EK::Cast(b(num(at as i64, Ty::UInt, sp))), ty: Ty::UInt.ptr(), sp };
            return Ok(Expr { k: EK::Deref(b(p)), ty: Ty::UInt, sp });
        }
        if let Some(h) = libc::header_for(n) {
            return self.errh(
                sp,
                format!("{n} comes from {h}, which this program does not include."),
                format!("Add #include <{h}> at the top."),
            );
        }
        if n == "FILE" {
            return self.errh(
                sp,
                "This machine has no files.",
                "A program can read what somebody types, with scanf, getchar or fgets.",
            );
        }
        let is_call = self.is("(");
        let mut names: Vec<String> = self.scopes.iter().flat_map(|s| s.keys().cloned()).collect();
        names.sort();
        let near = names.into_iter().filter(|c| near(c, n)).min_by_key(|c| c.len().abs_diff(n.len()));
        let msg = if is_call {
            format!("There is no function called {n} above this line.")
        } else {
            format!("There is no variable called {n} here.")
        };
        match near {
            Some(c) => self.errh(sp, msg, format!("Did you mean {c}?")),
            None if is_call => {
                self.errh(sp, msg, "C reads from top to bottom: define the function above, or declare it there.")
            }
            None => self.errh(sp, msg, "Declare it first, for example int x;"),
        }
    }
}

struct Param {
    name: Option<String>,
    ty: Ty,
    sp: Span,
    array: bool,
    /// The parameter is const; what it points to is.
    consts: (bool, bool),
}

#[derive(Clone, Copy, Default)]
struct Storage {
    is_const: bool,
    is_static: bool,
    is_extern: bool,
    is_typedef: bool,
}

const TYPE_WORDS: &[&str] = &[
    "int", "char", "void", "short", "long", "signed", "unsigned", "float", "double", "struct", "union", "enum",
    "const", "volatile", "static", "extern", "typedef", "register", "inline", "_Bool",
];
const KEYWORDS: &[&str] = &[
    "int", "char", "void", "short", "long", "signed", "unsigned", "float", "double", "struct", "union", "enum",
    "const", "volatile", "static", "extern", "typedef", "register", "inline", "_Bool", "if", "else", "while", "do",
    "for", "switch", "case", "default", "return", "break", "continue", "goto", "sizeof",
];

fn prec(op: &str) -> Option<u8> {
    Some(match op {
        "||" => 1,
        "&&" => 2,
        "|" => 3,
        "^" => 4,
        "&" => 5,
        "==" | "!=" => 6,
        "<" | "<=" | ">" | ">=" => 7,
        "<<" | ">>" => 8,
        "+" | "-" => 9,
        "*" | "/" | "%" => 10,
        _ => return None,
    })
}

fn num(v: i64, ty: Ty, sp: Span) -> Expr {
    Expr { k: EK::Num(v), ty, sp }
}

pub fn join(a: Span, c: Span) -> Span {
    if a.line != c.line || c.col < a.col {
        return a;
    }
    Span { line: a.line, col: a.col, len: c.col + c.len - a.col }
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// One letter too many, too few or wrong, or two that have changed places.
fn near(a: &str, c: &str) -> bool {
    if a.eq_ignore_ascii_case(c) {
        return true;
    }
    let (mut a, mut c) = (a.as_bytes(), c.as_bytes());
    if a.len().min(c.len()) < 3 {
        return false;
    }
    while let ([x, rest_a @ ..], [y, rest_c @ ..]) = (a, c) {
        if x != y {
            break;
        }
        (a, c) = (rest_a, rest_c);
    }
    while let ([rest_a @ .., x], [rest_c @ .., y]) = (a, c) {
        if x != y {
            break;
        }
        (a, c) = (rest_a, rest_c);
    }
    a.len() <= 1 && c.len() <= 1 || matches!((a, c), ([p, q], [r, s]) if p == s && q == r)
}

/// Converts a value to another scalar type, folding constants.
fn cast(e: Expr, ty: Ty) -> Expr {
    if e.ty == ty {
        return e;
    }
    if let (EK::Num(v), true) = (&e.k, ty.is_int()) {
        return Expr { k: EK::Num(wrap(*v, &ty)), ty, sp: e.sp };
    }
    let sp = e.sp;
    Expr { k: EK::Cast(b(e)), ty, sp }
}

fn wrap(v: i64, ty: &Ty) -> i64 {
    match ty {
        Ty::Bool => (v != 0) as i64,
        Ty::Char => v as i8 as i64,
        Ty::UChar => v as u8 as i64,
        Ty::Short => v as i16 as i64,
        Ty::UShort => v as u16 as i64,
        Ty::Int => v as i32 as i64,
        Ty::UInt => v as u32 as i64,
        _ => v,
    }
}

fn simplify(e: Expr) -> Expr {
    match fold(&e) {
        Some(v) => Expr { k: EK::Num(v), ty: e.ty, sp: e.sp },
        None => e,
    }
}

/// The value of a constant expression.
pub fn fold(e: &Expr) -> Option<i64> {
    let v = match &e.k {
        EK::Num(v) => *v,
        EK::Neg(x) => -fold(x)?,
        EK::BitNot(x) => !fold(x)?,
        EK::LogNot(x) => (fold(x)? == 0) as i64,
        EK::Cast(x) if e.ty.is_int() => fold(x)?,
        EK::LogAnd(a, c) => (fold(a)? != 0 && fold(c)? != 0) as i64,
        EK::LogOr(a, c) => (fold(a)? != 0 || fold(c)? != 0) as i64,
        EK::Cond(c, x, y) => {
            if fold(c)? != 0 {
                fold(x)?
            } else {
                fold(y)?
            }
        }
        EK::Bin(op, l, r) => {
            let un = l.ty == Ty::UInt;
            let (a, c) = (fold(l)?, fold(r)?);
            match op {
                BinOp::Add => a + c,
                BinOp::Sub => a - c,
                BinOp::Mul => a.wrapping_mul(c),
                BinOp::Div if c == 0 => return None,
                BinOp::Rem if c == 0 => return None,
                BinOp::Div => a / c,
                BinOp::Rem => a % c,
                BinOp::And => a & c,
                BinOp::Or => a | c,
                BinOp::Xor => a ^ c,
                BinOp::Shl | BinOp::Shr if !(0..32).contains(&c) => return None,
                BinOp::Shl => (a as u32 as i64) << c,
                BinOp::Shr if un => ((a as u32) >> c) as i64,
                BinOp::Shr => ((a as i32) >> c) as i64,
                BinOp::Lt => (a < c) as i64,
                BinOp::Le => (a <= c) as i64,
                BinOp::Gt => (a > c) as i64,
                BinOp::Ge => (a >= c) as i64,
                BinOp::Eq => (a == c) as i64,
                BinOp::Ne => (a != c) as i64,
            }
        }
        _ => return None,
    };
    Some(wrap(v, &e.ty))
}

fn address_const(e: &Expr) -> Option<Reloc> {
    fn shift(r: Reloc, n: i32) -> Reloc {
        match r {
            Reloc::Global(i, a) => Reloc::Global(i, a + n),
            Reloc::Str(i, a) => Reloc::Str(i, a + n),
            f => f,
        }
    }
    match &e.k {
        EK::Global(i) => Some(Reloc::Global(*i, 0)),
        EK::Str(i) => Some(Reloc::Str(*i, 0)),
        EK::Func(i) => Some(Reloc::Func(*i)),
        EK::Addr(x) | EK::Decay(x) => address_const(x),
        EK::Cast(x) if e.ty.is_ptr() => address_const(x),
        EK::Member(x, off) => address_const(x).map(|r| shift(r, *off as i32)),
        EK::PtrAdd { p, i, scale, sub } => {
            let n = fold(i)? as i32 * *scale as i32;
            address_const(p).map(|r| shift(r, if *sub { -n } else { n }))
        }
        EK::Deref(x) => address_const(x),
        _ => None,
    }
}

fn whole_copy(init: &[InitItem], ty: &Ty) -> bool {
    init.len() == 1 && init[0].ty == *ty
}

fn always_returns(body: &[Stmt]) -> bool {
    body.iter().any(|s| match &s.k {
        SK::Return(_) => true,
        SK::Block(b, _) => always_returns(b),
        SK::If(_, t, Some(e)) => always_returns(std::slice::from_ref(t)) && always_returns(std::slice::from_ref(e)),
        SK::While(c, _) => fold(c).is_some_and(|v| v != 0),
        SK::For(_, None, _, _) => true,
        SK::Switch(_, b) => match &b.k {
            SK::Block(items, _) => items.iter().any(|s| matches!(s.k, SK::Default)) && always_returns(items),
            _ => false,
        },
        _ => false,
    })
}
