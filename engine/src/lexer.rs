//! Tokens for C, with `#include` checked and `#define` expanded.

use crate::Problem;
use std::collections::HashMap;

#[derive(Clone, PartialEq, Debug)]
pub enum Tok {
    Ident(String),
    Num(i64, bool),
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
    ">", "^", "|", "?", ":", "=", "#",
];

const HEADERS: &[&str] = &[
    "stdio.h",
    "stdlib.h",
    "string.h",
    "stdint.h",
    "stdbool.h",
    "stddef.h",
    "limits.h",
    "ctype.h",
    "assert.h",
    "board.h",
];

struct Macro {
    params: Option<Vec<String>>,
    body: Vec<Token>,
}

pub struct Lexed {
    pub tokens: Vec<Token>,
    pub headers: Vec<String>,
}

pub fn lex(src: &str) -> Result<Lexed, Problem> {
    let b = src.as_bytes();
    let mut raw: Vec<Token> = Vec::new();
    let mut headers = Vec::new();
    let mut macros: HashMap<String, Macro> = HashMap::new();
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
        if c == b' ' || c == b'\t' || c == b'\r' {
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
            let mut j = i;
            while j < b.len() && b[j] != b'\n' {
                j += 1;
            }
            let text = src[i..j].trim_end();
            directive(text, line, col, &mut headers, &mut macros)?;
            i = j;
            continue;
        }
        line_has_token = true;
        let (tok, len) = one(src, i, line, col)?;
        raw.push(Token { tok, line, col, len: len as u32 });
        i += len;
    }
    let mut tokens = Vec::with_capacity(raw.len() + 1);
    expand(&raw, &macros, &mut Vec::new(), &mut tokens)?;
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
    Ok(Lexed { tokens: joined, headers })
}

fn directive(
    text: &str,
    line: u32,
    col: u32,
    headers: &mut Vec<String>,
    macros: &mut HashMap<String, Macro>,
) -> Result<(), Problem> {
    let body = text[1..].trim_start();
    let len = text.len() as u32;
    if let Some(rest) = body.strip_prefix("include") {
        let name = rest.trim().trim_matches(|c| c == '<' || c == '>' || c == '"').to_string();
        if !HEADERS.contains(&name.as_str()) {
            return Err(Problem::new(line, col, len, format!("Lowstack does not have the header {name}.")).hint(
                if name.contains('.') {
                    format!("The headers here are {}.", HEADERS.join(", "))
                } else {
                    "A header without .h belongs to C++, and Lowstack runs C.".to_string()
                },
            ));
        }
        headers.push(name);
        return Ok(());
    }
    if let Some(rest) = body.strip_prefix("define") {
        let off = (text.len() - rest.len()) as u32;
        let toks = {
            let mut v = Vec::new();
            let rb = rest.as_bytes();
            let mut i = 0;
            while i < rb.len() {
                if rb[i].is_ascii_whitespace() {
                    i += 1;
                    continue;
                }
                if rb[i] == b'/' && rb.get(i + 1) == Some(&b'/') {
                    break;
                }
                let (tok, l) = one(rest, i, line, col + off + i as u32)?;
                v.push(Token { tok, line, col: col + off + i as u32, len: l as u32 });
                i += l;
            }
            v
        };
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
        macros.insert(name.clone(), Macro { params, body: toks[at.min(toks.len())..].to_vec() });
        return Ok(());
    }
    Err(Problem::new(line, col, len, "Lowstack only understands #include and #define.")
        .hint("Remove this line, or write the code it chooses between directly."))
}

fn expand(
    input: &[Token],
    macros: &HashMap<String, Macro>,
    active: &mut Vec<String>,
    out: &mut Vec<Token>,
) -> Result<(), Problem> {
    let mut i = 0;
    while i < input.len() {
        let t = &input[i];
        if let Tok::Ident(name) = &t.tok {
            if let Some(m) = macros.get(name).filter(|_| !active.contains(name)) {
                let mut body = Vec::new();
                match &m.params {
                    None => {
                        body.extend(m.body.iter().cloned());
                        i += 1;
                    }
                    Some(ps) => {
                        if input.get(i + 1).map(|x| &x.tok) != Some(&Tok::Punct("(")) {
                            out.push(t.clone());
                            i += 1;
                            continue;
                        }
                        let mut args: Vec<Vec<Token>> = vec![Vec::new()];
                        let mut depth = 1;
                        let mut j = i + 2;
                        while j < input.len() {
                            match &input[j].tok {
                                Tok::Punct("(") => depth += 1,
                                Tok::Punct(")") => {
                                    depth -= 1;
                                    if depth == 0 {
                                        break;
                                    }
                                }
                                Tok::Punct(",") if depth == 1 => {
                                    args.push(Vec::new());
                                    j += 1;
                                    continue;
                                }
                                _ => {}
                            }
                            args.last_mut().unwrap().push(input[j].clone());
                            j += 1;
                        }
                        if depth != 0 {
                            return Err(Problem::new(
                                t.line,
                                t.col,
                                t.len,
                                format!("The call to the macro {name} is missing a closing parenthesis."),
                            ));
                        }
                        if ps.len() == 1 || args.len() == ps.len() {
                            for bt in &m.body {
                                match &bt.tok {
                                    Tok::Ident(p) if ps.contains(p) => {
                                        let k = ps.iter().position(|q| q == p).unwrap();
                                        expand(&args[k], macros, active, &mut body)?;
                                    }
                                    _ => body.push(bt.clone()),
                                }
                            }
                        } else {
                            return Err(Problem::new(
                                t.line,
                                t.col,
                                t.len,
                                format!(
                                    "The macro {name} takes {} arguments and this gives it {}.",
                                    ps.len(),
                                    args.len()
                                ),
                            ));
                        }
                        i = j + 1;
                    }
                }
                for b in &mut body {
                    b.line = t.line;
                    b.col = t.col;
                    b.len = t.len;
                }
                active.push(name.clone());
                expand(&body, macros, active, out)?;
                active.pop();
                continue;
            }
        }
        out.push(t.clone());
        i += 1;
    }
    Ok(())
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
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'.') {
                j += 1;
            }
            return Err(Problem::new(line, col, (j - i) as u32, "This machine has no floating-point numbers.")
                .hint("Use an int. To keep two decimals of a price, store it in cents."));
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
        _ => "Delete it, or check what you meant to type.",
    };
    Err(Problem::new(line, col, 1, format!("C does not use the character {ch}.")).hint(hint))
}
