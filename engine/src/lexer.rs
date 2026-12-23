//! Tokens for C, with `#include` checked, `#if` decided and `#define` expanded.

use crate::Problem;
use std::collections::HashMap;

#[derive(Clone, PartialEq, Debug)]
pub enum Tok {
    Ident(String),
    Num(i64, bool),
    /// With an f at the end it is a float.
    Real(f64, bool),
    Char(i64),
    Str(Vec<u8>),
    Punct(&'static str),
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
    pub col: u32,
    pub len: u32,
}

const PUNCT: &[&str] = &[
    "...", "<<=", ">>=", "->", "++", "--", "<<", ">>", "<=", ">=", "==", "!=", "&&", "||", "+=", "-=", "*=", "/=",
    "%=", "&=", "|=", "^=", "{", "}", "(", ")", "[", "]", ";", ",", ".", "&", "*", "+", "-", "~", "!", "/", "%", "<",
    ">", "^", "|", "?", ":", "=", "##", "#",
];

const HEADERS: &[&str] = &[
    "stdio.h",
    "stdlib.h",
    "string.h",
    "stdint.h",
    "inttypes.h",
    "stdbool.h",
    "stddef.h",
    "limits.h",
    "ctype.h",
    "assert.h",
    "errno.h",
    "time.h",
    "math.h",
    "float.h",
    "board.h",
];

/// What the `...` of a macro is called in its body.
const REST: &str = "__VA_ARGS__";

struct Macro {
    params: Option<Vec<String>>,
    body: Vec<Token>,
}

/// An `#if` that is still open.
struct Branch {
    /// The part that is being read counts.
    on: bool,
    /// One of its parts has counted already, or the whole thing sits in a part that does not.
    done: bool,
    line: u32,
}

pub struct Lexed {
    pub tokens: Vec<Token>,
    pub headers: Vec<String>,
    /// Where a macro is used whose text ends in a semicolon, and its name.
    pub ends: HashMap<(u32, u32), String>,
}

pub fn lex(src: &str) -> Result<Lexed, Problem> {
    // Some editors begin a file with a mark that nobody sees.
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let b = src.as_bytes();
    let mut raw: Vec<Token> = Vec::new();
    let mut headers = Vec::new();
    let mut macros: HashMap<String, Macro> = HashMap::new();
    let mut branches: Vec<Branch> = Vec::new();
    let (mut i, mut line, mut start) = (0usize, 1u32, 0usize);
    let mut line_has_token = false;

    while i < b.len() {
        let c = b[i];
        let col = (i - start) as u32 + 1;
        if c == b'\n' {
            i += 1;
            line += 1;
            start = i;
            line_has_token = false;
            continue;
        }
        if c == b' ' || c == b'\t' || c == b'\r' || c == b'\\' && ends_line(b, i + 1) {
            i += 1;
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'*') {
            let (l0, c0) = (line, col);
            i += 2;
            loop {
                if i + 1 >= b.len() {
                    return Err(Problem::new(l0, c0, 2, "This comment is never closed.")
                        .hint("Add */ where the comment should end."));
                }
                if b[i] == b'*' && b[i + 1] == b'/' {
                    i += 2;
                    break;
                }
                if b[i] == b'\n' {
                    line += 1;
                    start = i + 1;
                }
                i += 1;
            }
            continue;
        }
        if c == b'#' && !line_has_token {
            // A backslash at the end of a line makes the next one part of it.
            let mut j = i;
            while j < b.len() && (b[j] != b'\n' || b[..j].ends_with(b"\\") || b[..j].ends_with(b"\\\r")) {
                j += 1;
            }
            let text = src[i..j].replace("\\\r\n", "   ").replace("\\\n", "  ");
            directive(text.trim_end(), &src[i..j], line, col, &mut headers, &mut macros, &mut branches)?;
            line += b[i..j].iter().filter(|c| **c == b'\n').count() as u32;
            i = j;
            continue;
        }
        if branches.last().is_some_and(|x| !x.on) {
            i += 1;
            line_has_token = true;
            continue;
        }
        line_has_token = true;
        let (tok, len) = one(src, i, line, col)?;
        raw.push(Token { tok, line, col, len: len as u32 });
        if let Some(k) = b[i..i + len].iter().rposition(|c| *c == b'\n') {
            line += b[i..i + len].iter().filter(|c| **c == b'\n').count() as u32;
            start = i + k + 1;
        }
        i += len;
    }
    if let Some(x) = branches.last() {
        return Err(Problem::new(x.line, 1, 1, "This #if is never closed.").hint("Add #endif where it should end."));
    }
    let mut tokens = Vec::with_capacity(raw.len() + 1);
    let mut expander = Expander { src, macros: &macros, active: vec![], ends: HashMap::new() };
    expander.expand(&raw, &mut tokens)?;
    let ends = expander.ends;
    tokens.push(Token { tok: Tok::Eof, line, col: (b.len() - start.min(b.len())) as u32 + 1, len: 1 });
    // Neighbouring string literals are one string.
    let mut joined: Vec<Token> = Vec::with_capacity(tokens.len());
    for t in tokens {
        if let (Tok::Str(more), Some(Token { tok: Tok::Str(prev), .. })) = (&t.tok, joined.last_mut()) {
            prev.extend_from_slice(more);
            continue;
        }
        joined.push(t);
    }
    Ok(Lexed { tokens: joined, headers, ends })
}

/// Whether nothing but a line break follows.
fn ends_line(b: &[u8], i: usize) -> bool {
    matches!(b.get(i), Some(b'\n')) || b[i..].starts_with(b"\r\n")
}

/// `PRIu32` and its relatives, which stand for what follows the % of a type with a fixed size.
fn format_letters(macros: &mut HashMap<String, Macro>) {
    for c in ["d", "i", "o", "u", "x", "X"] {
        for (size, short) in [("8", "hh"), ("16", "h"), ("32", ""), ("PTR", "")] {
            for (kind, text) in [("PRI", c.to_string()), ("SCN", format!("{short}{c}"))] {
                let body = vec![Token { tok: Tok::Str(text.into_bytes()), line: 0, col: 0, len: 0 }];
                macros.insert(format!("{kind}{c}{size}"), Macro { params: None, body });
            }
        }
    }
}

fn directive(
    text: &str,
    raw: &str,
    line: u32,
    col: u32,
    headers: &mut Vec<String>,
    macros: &mut HashMap<String, Macro>,
    branches: &mut Vec<Branch>,
) -> Result<(), Problem> {
    let body = text[1..].trim_start();
    let len = raw.lines().next().unwrap_or_default().trim_end().len() as u32;
    let (word, rest) = body.split_at(body.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(body.len()));
    let off = (text.len() - rest.len()) as u32;
    let on = branches.last().is_none_or(|x| x.on);
    match word {
        "if" | "ifdef" | "ifndef" => {
            let yes = on && truth(word, rest, macros, line, col + off)?;
            branches.push(Branch { on: yes, done: yes || !on, line });
            return Ok(());
        }
        "elif" | "else" | "endif" => {
            let Some(x) = branches.last_mut() else {
                return Err(Problem::new(line, col, len, format!("This #{word} has no #if above it.")));
            };
            if word == "endif" {
                branches.pop();
            } else {
                x.on = !x.done && (word == "else" || truth(word, rest, macros, line, col + off)?);
                x.done |= x.on;
            }
            return Ok(());
        }
        _ if !on => return Ok(()),
        "undef" => {
            macros.remove(rest.trim());
            return Ok(());
        }
        "pragma" => return Ok(()),
        "error" => {
            return Err(Problem::new(line, col, len, format!("The program stops itself here: {}", rest.trim()))
                .hint("An #if above this line has decided that this part counts."))
        }
        _ => {}
    }
    if word == "include" {
        let named = rest.trim_start();
        let end = if named.starts_with('<') { '>' } else { '"' };
        // Whatever follows the name, such as a comment, is not part of it.
        let Some(name) = named.strip_prefix(['<', '"']).and_then(|n| n.split_once(end)).map(|n| n.0.trim().to_string())
        else {
            return Err(Problem::new(line, col, len, "The name of a header stands between < and >.")
                .hint("Write it like this: #include <stdio.h>"));
        };
        if !HEADERS.contains(&name.as_str()) {
            return Err(Problem::new(line, col, len, format!("Lowstack does not have the header {name}.")).hint(
                if name.contains('.') {
                    format!("The headers here are {}.", HEADERS.join(", "))
                } else {
                    "A header without .h belongs to C++, and Lowstack runs C.".to_string()
                },
            ));
        }
        if name == "inttypes.h" {
            headers.push("stdint.h".into());
            format_letters(macros);
        }
        headers.push(name);
        return Ok(());
    }
    if word == "define" {
        let toks = pieces(rest, line, col + off)?;
        let Some(Token { tok: Tok::Ident(name), col: ncol, len: nlen, .. }) = toks.first() else {
            return Err(
                Problem::new(line, col, len, "#define needs a name.").hint("Write it like this: #define SIZE 4")
            );
        };
        let mut params = None;
        let mut at = 1;
        // Only `NAME(` with no space between is a function-like macro.
        if let Some(t) = toks.get(1) {
            if t.tok == Tok::Punct("(") && t.col == ncol + nlen {
                let mut ps = Vec::new();
                at = 2;
                while at < toks.len() {
                    match &toks[at].tok {
                        Tok::Ident(p) => ps.push(p.clone()),
                        Tok::Punct("...") => ps.push(REST.into()),
                        Tok::Punct(",") => {}
                        Tok::Punct(")") => break,
                        _ => {
                            return Err(Problem::new(
                                line,
                                col,
                                len,
                                "This macro's parameter list is not written correctly.",
                            ))
                        }
                    }
                    at += 1;
                }
                at += 1;
                params = Some(ps);
            }
        }
        let body = toks[at.min(toks.len())..].to_vec();
        if let [Token { tok: Tok::Punct("="), .. }, value, ..] = body.as_slice() {
            let value = &rest[(value.col - col - off) as usize..];
            return Err(Problem::new(
                line,
                col,
                len,
                format!("#define has no equals sign, so {name} would stand for = {value}"),
            )
            .hint(format!("Write it like this: #define {name} {value}")));
        }
        macros.insert(name.clone(), Macro { params, body });
        return Ok(());
    }
    Err(Problem::new(line, col, len, format!("C has no #{word}.")).hint("The common ones are #include and #define."))
}

/// The tokens of what follows the word after a `#`.
fn pieces(rest: &str, line: u32, col: u32) -> Result<Vec<Token>, Problem> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < rest.len() && !rest[i..].starts_with("//") {
        if let Some(comment) = rest[i..].strip_prefix("/*") {
            i += comment.find("*/").map_or(rest.len(), |n| n + 4);
            continue;
        }
        if rest.as_bytes()[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let (tok, l) = one(rest, i, line, col + i as u32)?;
        v.push(Token { tok, line, col: col + i as u32, len: l as u32 });
        i += l;
    }
    Ok(v)
}

/// Whether the part after an `#if`, `#ifdef`, `#ifndef` or `#elif` counts.
fn truth(word: &str, rest: &str, macros: &HashMap<String, Macro>, line: u32, col: u32) -> Result<bool, Problem> {
    let raw = pieces(rest, line, col)?;
    let bad = || Problem::new(line, col, rest.len().max(1) as u32, format!("This #{word} cannot be decided."));
    if word.starts_with("ifd") || word.starts_with("ifn") {
        let Some(Tok::Ident(n)) = raw.first().map(|t| &t.tok) else { return Err(bad()) };
        return Ok(macros.contains_key(n) == (word == "ifdef"));
    }
    // `defined X` is answered before X can be replaced.
    let mut asked = Vec::new();
    let mut k = 0;
    while k < raw.len() {
        let name = |t: Option<&Token>| match t.map(|t| &t.tok) {
            Some(Tok::Ident(n)) => Some(n.clone()),
            _ => None,
        };
        let t = raw[k].clone();
        if t.tok != Tok::Ident("defined".into()) {
            asked.push(t);
            k += 1;
            continue;
        }
        let brackets = raw.get(k + 1).is_some_and(|t| t.tok == Tok::Punct("("));
        let n = name(raw.get(k + 1 + brackets as usize)).ok_or_else(bad)?;
        asked.push(Token { tok: Tok::Num(macros.contains_key(&n) as i64, false), ..t });
        k += if brackets { 4 } else { 2 };
    }
    let mut tokens = Vec::new();
    Expander { src: rest, macros, active: vec![], ends: HashMap::new() }.expand(&asked, &mut tokens)?;
    let mut at = 0;
    let v = decide(&tokens, &mut at, 0).filter(|_| at == tokens.len()).ok_or_else(bad)?;
    Ok(v != 0)
}

/// Works out the whole number after an `#if`. A name nobody has defined counts as 0.
fn decide(t: &[Token], at: &mut usize, min: u8) -> Option<i64> {
    let tok = t.get(*at)?.tok.clone();
    *at += 1;
    let mut v = match tok {
        Tok::Num(v, _) | Tok::Char(v) => v,
        Tok::Ident(_) => 0,
        Tok::Punct("!") => (decide(t, at, 11)? == 0) as i64,
        Tok::Punct("-") => -decide(t, at, 11)?,
        Tok::Punct("(") => {
            let v = decide(t, at, 0)?;
            *at += 1;
            t.get(*at - 1).is_some_and(|t| t.tok == Tok::Punct(")")).then_some(v)?
        }
        _ => return None,
    };
    while let Some(Token { tok: Tok::Punct(op), .. }) = t.get(*at) {
        let Some(p) = crate::parser::prec(op).filter(|p| *p >= min) else { break };
        *at += 1;
        let r = decide(t, at, p + 1)?;
        v = match *op {
            "||" => (v != 0 || r != 0) as i64,
            "&&" => (v != 0 && r != 0) as i64,
            "|" => v | r,
            "^" => v ^ r,
            "&" => v & r,
            "==" => (v == r) as i64,
            "!=" => (v != r) as i64,
            "<" => (v < r) as i64,
            "<=" => (v <= r) as i64,
            ">" => (v > r) as i64,
            ">=" => (v >= r) as i64,
            "<<" => v.checked_shl(r as u32)?,
            ">>" => v.checked_shr(r as u32)?,
            "+" => v.checked_add(r)?,
            "-" => v.checked_sub(r)?,
            "*" => v.checked_mul(r)?,
            "/" => v.checked_div(r)?,
            _ => v.checked_rem(r)?,
        };
    }
    Some(v)
}

/// Replaces macros by what they stand for.
struct Expander<'a> {
    src: &'a str,
    macros: &'a HashMap<String, Macro>,
    /// The macros being replaced, which are left alone inside themselves.
    active: Vec<String>,
    ends: HashMap<(u32, u32), String>,
}

impl Expander<'_> {
    fn expand(&mut self, input: &[Token], out: &mut Vec<Token>) -> Result<(), Problem> {
        let mut i = 0;
        while i < input.len() {
            let t = &input[i];
            i += 1;
            let Tok::Ident(name) = &t.tok else {
                out.push(t.clone());
                continue;
            };
            let Some(m) = self.macros.get(name).filter(|_| !self.active.contains(name)) else {
                let tok = match name.as_str() {
                    "__LINE__" => Tok::Num(t.line as i64, false),
                    "__FILE__" => Tok::Str(b"main.c".to_vec()),
                    _ => t.tok.clone(),
                };
                out.push(Token { tok, ..t.clone() });
                continue;
            };
            let mut body = match &m.params {
                None => m.body.clone(),
                Some(_) if input.get(i).is_none_or(|x| x.tok != Tok::Punct("(")) => {
                    out.push(t.clone());
                    continue;
                }
                Some(ps) => {
                    let args = arguments(name, ps, t, input, &mut i)?;
                    self.fill_in(&m.body, ps, &args)?
                }
            };
            for b in &mut body {
                (b.line, b.col, b.len) = (t.line, t.col, t.len);
            }
            if body.last().is_some_and(|b| b.tok == Tok::Punct(";")) {
                self.ends.insert((t.line, t.col), name.clone());
            }
            self.active.push(name.clone());
            self.expand(&body, out)?;
            self.active.pop();
        }
        Ok(())
    }

    /// The body of a macro with its arguments in place.
    fn fill_in(&mut self, body: &[Token], ps: &[String], args: &[Vec<Token>]) -> Result<Vec<Token>, Problem> {
        let arg = |t: Option<&Token>| match t.map(|t| &t.tok) {
            Some(Tok::Ident(p)) => ps.iter().position(|q| q == p).map(|k| &args[k]),
            _ => None,
        };
        let mut out: Vec<Token> = Vec::new();
        let mut i = 0;
        while i < body.len() {
            let t = &body[i];
            i += 1;
            match (&t.tok, arg(Some(t)), arg(body.get(i))) {
                // `#x` is the text of the argument.
                (Tok::Punct("#"), _, Some(a)) => {
                    out.push(Token { tok: Tok::Str(self.spelled(a).into_bytes()), ..t.clone() });
                    i += 1;
                }
                // `a ## b` makes one name of two pieces, and drops a comma when nothing follows it.
                (Tok::Punct("##"), _, next) => {
                    let right = next.cloned().unwrap_or_else(|| body.get(i).cloned().into_iter().collect());
                    i += 1;
                    match (out.last_mut().map(|t| &mut t.tok), right.first().map(|t| &t.tok)) {
                        (Some(Tok::Punct(",")), None) => drop(out.pop()),
                        (Some(Tok::Ident(l)), Some(Tok::Ident(r))) => {
                            l.push_str(r);
                            out.extend_from_slice(&right[1..]);
                        }
                        (Some(Tok::Ident(l)), Some(Tok::Num(r, _))) => {
                            l.push_str(&r.to_string());
                            out.extend_from_slice(&right[1..]);
                        }
                        _ => out.extend(right),
                    }
                }
                (_, Some(a), _) if body.get(i).is_some_and(|t| t.tok == Tok::Punct("##")) => out.extend_from_slice(a),
                (_, Some(a), _) => self.expand(a, &mut out)?,
                _ => out.push(t.clone()),
            }
        }
        Ok(out)
    }

    /// The source of an argument, as it was typed.
    fn spelled(&self, a: &[Token]) -> String {
        let (Some(first), Some(last)) = (a.first(), a.last()) else { return String::new() };
        let line = self.src.lines().nth(first.line as usize - 1).unwrap_or_default();
        let typed = line.get(first.col as usize - 1..(last.col + last.len) as usize - 1).unwrap_or_default();
        let word = |t: &Token| match &t.tok {
            Tok::Ident(n) => n.clone(),
            Tok::Num(v, _) => v.to_string(),
            Tok::Real(v, _) => format!("{v:?}"),
            Tok::Punct(p) => p.to_string(),
            _ => String::new(),
        };
        // What came out of another macro sits where that one was called, so its words are put together.
        let number =
            matches!(first.tok, Tok::Num(..) | Tok::Real(..)) && typed.starts_with(|c: char| c.is_ascii_digit());
        if number || typed.starts_with(&word(first)) && (a.len() == 1 || first.col != last.col) {
            return typed.to_string();
        }
        a.iter().map(word).collect()
    }
}

/// The arguments of a call to a macro, with `i` moved past its closing parenthesis.
fn arguments(name: &str, ps: &[String], t: &Token, input: &[Token], i: &mut usize) -> Result<Vec<Vec<Token>>, Problem> {
    let mut args: Vec<Vec<Token>> = vec![Vec::new()];
    let mut depth = 1;
    loop {
        *i += 1;
        let Some(x) = input.get(*i) else {
            let message = format!("The call to the macro {name} is missing a closing parenthesis.");
            return Err(Problem::new(t.line, t.col, t.len, message));
        };
        match &x.tok {
            Tok::Punct("(") => depth += 1,
            Tok::Punct(")") => depth -= 1,
            // The last parameter of a macro with ... takes everything that is left, commas too.
            Tok::Punct(",") if depth == 1 && !(args.len() == ps.len() && ps.last().is_some_and(|p| p == REST)) => {
                args.push(Vec::new());
                continue;
            }
            _ => {}
        }
        if depth == 0 {
            break;
        }
        args.last_mut().expect("starts with one").push(x.clone());
    }
    *i += 1;
    if ps.is_empty() && args[0].is_empty() {
        args.clear();
    }
    if args.len() + 1 == ps.len() && ps.last().is_some_and(|p| p == REST) {
        args.push(Vec::new());
    }
    if args.len() != ps.len() {
        let message = format!("The macro {name} takes {} arguments and this gives it {}.", ps.len(), args.len());
        return Err(Problem::new(t.line, t.col, t.len, message));
    }
    Ok(args)
}

fn escape(b: &[u8], i: &mut usize) -> Option<u8> {
    let c = *b.get(*i)?;
    *i += 1;
    Some(match c {
        b'n' => b'\n',
        b't' => b'\t',
        b'r' => b'\r',
        b'0'..=b'7' => {
            let mut v = (c - b'0') as u32;
            for _ in 0..2 {
                match b.get(*i) {
                    Some(d @ b'0'..=b'7') => {
                        v = v * 8 + (*d - b'0') as u32;
                        *i += 1;
                    }
                    _ => break,
                }
            }
            v as u8
        }
        b'x' => {
            let mut v = 0u32;
            while let Some(d) = b.get(*i).and_then(|d| (*d as char).to_digit(16)) {
                v = v * 16 + d;
                *i += 1;
            }
            v as u8
        }
        b'\\' | b'\'' | b'"' | b'?' => c,
        b'a' => 7,
        b'b' => 8,
        _ => return None,
    })
}

fn one(src: &str, i: usize, line: u32, col: u32) -> Result<(Tok, usize), Problem> {
    let b = src.as_bytes();
    let c = b[i];
    if c.is_ascii_alphabetic() || c == b'_' {
        let mut j = i;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
            j += 1;
        }
        return Ok((Tok::Ident(src[i..j].to_string()), j - i));
    }
    if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
        let mut j = i;
        let mut radix = 10;
        if c == b'0' && matches!(b.get(i + 1), Some(b'x' | b'X')) {
            radix = 16;
            j += 2;
        } else if c == b'0' && matches!(b.get(i + 1), Some(b'b' | b'B')) {
            radix = 2;
            j += 2;
        } else if c == b'0' && b.get(i + 1).is_some_and(|d| d.is_ascii_digit()) {
            radix = 8;
        }
        let d0 = j;
        while j < b.len() && (b[j] as char).is_digit(16.min(if radix == 16 { 16 } else { 10 })) {
            j += 1;
        }
        if j < b.len() && (b[j] == b'.' || (radix == 10 && matches!(b[j], b'e' | b'E'))) {
            while j < b.len()
                && (b[j].is_ascii_alphanumeric()
                    || b[j] == b'.'
                    || matches!(b[j], b'+' | b'-') && matches!(b[j - 1], b'e' | b'E'))
            {
                j += 1;
            }
            let text = &src[i..j];
            let digits = text.trim_end_matches(['f', 'F', 'l', 'L']);
            let single = text.ends_with(['f', 'F']);
            let v = if single { digits.parse::<f32>().map(f64::from) } else { digits.parse::<f64>() };
            return match v {
                Ok(v) if text.len() - digits.len() < 2 => Ok((Tok::Real(v, single), j - i)),
                _ => Err(Problem::new(line, col, (j - i) as u32, format!("{text} is not a number C can read."))),
            };
        }
        let digits = &src[d0..j];
        let v = u64::from_str_radix(digits, radix).map_err(|_| {
            Problem::new(line, col, (j - i) as u32, format!("{} is not a number C can read.", &src[i..j]))
        })?;
        let mut unsigned = false;
        while j < b.len() && matches!(b[j], b'u' | b'U' | b'l' | b'L') {
            unsigned |= matches!(b[j], b'u' | b'U');
            j += 1;
        }
        if j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            return Err(Problem::new(
                line,
                col,
                (j - i) as u32,
                format!("{} is neither a name nor a number.", &src[i..j]),
            )
            .hint("A name cannot start with a digit."));
        }
        if v > u32::MAX as u64 {
            return Err(Problem::new(line, col, (j - i) as u32, "This number does not fit in 32 bits.")
                .hint("The largest unsigned int is 4294967295."));
        }
        unsigned |= v > i32::MAX as u64;
        return Ok((Tok::Num(v as i64, unsigned), j - i));
    }
    if c == b'"' {
        let mut j = i + 1;
        let mut out = Vec::new();
        loop {
            match b.get(j) {
                None | Some(b'\n') => {
                    return Err(Problem::new(line, col, (j - i) as u32, "This string is never closed.")
                        .hint("Add a closing \" on the same line."))
                }
                Some(b'"') => {
                    j += 1;
                    break;
                }
                Some(b'\\') if ends_line(b, j + 1) => j += 1 + b[j..].iter().take_while(|c| **c != b'\n').count(),
                Some(b'\\') => {
                    j += 1;
                    let at = j;
                    let ch = escape(b, &mut j).ok_or_else(|| {
                        Problem::new(line, col + (at - i) as u32 - 1, 2, "C has no such escape sequence.")
                            .hint("The common ones are \\n for a new line, \\t for a tab, \\0 for zero and \\\\ for a backslash.")
                    })?;
                    out.push(ch);
                }
                Some(ch) => {
                    out.push(*ch);
                    j += 1;
                }
            }
        }
        return Ok((Tok::Str(out), j - i));
    }
    if c == b'\'' {
        let mut j = i + 1;
        let bad = |len: usize| {
            Problem::new(line, col, len as u32, "A character in single quotes must be exactly one character.")
                .hint("Text of more than one character goes in double quotes.")
        };
        let v = match b.get(j) {
            Some(b'\\') => {
                j += 1;
                escape(b, &mut j).ok_or_else(|| bad(3))?
            }
            Some(b'\'') | Some(b'\n') | None => return Err(bad(2)),
            Some(ch) => {
                j += 1;
                *ch
            }
        };
        if b.get(j) != Some(&b'\'') {
            return Err(bad(3));
        }
        return Ok((Tok::Char(v as i8 as i64), j + 1 - i));
    }
    for p in PUNCT {
        if src[i..].starts_with(p) {
            return Ok((Tok::Punct(p), p.len()));
        }
    }
    let ch = src[i..].chars().next().unwrap_or('?');
    let hint = match ch {
        '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{2019}' => {
            "These are curly quotes from a word processor. Type straight quotes instead."
        }
        '\u{2013}' | '\u{2014}' | '\u{2212}' => "This is a dash from a word processor. Type a minus sign instead.",
        '\u{a0}' | '\u{2007}' | '\u{202f}' | '\u{200b}' | '\u{3000}' => {
            return Err(Problem::new(line, col, 1, "This is a special kind of space, and C does not know it.")
                .hint("It often comes along when code is copied from a web page. Delete it and type a normal one."))
        }
        _ => "Delete it, or check what you meant to type.",
    };
    Err(Problem::new(line, col, 1, format!("C does not use the character {ch}.")).hint(hint))
}
