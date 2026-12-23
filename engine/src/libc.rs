//! The library functions a program may call, with the header each one needs.

use crate::types::{FnTy, Ty};
use std::sync::Arc;

pub struct LibFn {
    pub name: &'static str,
    pub header: &'static str,
    /// Return type then parameters: v void, i int, u unsigned, p void*, s char*, . variadic.
    pub sig: &'static str,
}

pub const LIB: &[LibFn] = &[
    LibFn { name: "printf", header: "stdio.h", sig: "is." },
    LibFn { name: "puts", header: "stdio.h", sig: "is" },
    LibFn { name: "putchar", header: "stdio.h", sig: "ii" },
    LibFn { name: "getchar", header: "stdio.h", sig: "i" },
    LibFn { name: "scanf", header: "stdio.h", sig: "is." },
    LibFn { name: "sprintf", header: "stdio.h", sig: "iss." },
    LibFn { name: "snprintf", header: "stdio.h", sig: "isus." },
    LibFn { name: "malloc", header: "stdlib.h", sig: "pu" },
    LibFn { name: "calloc", header: "stdlib.h", sig: "puu" },
    LibFn { name: "realloc", header: "stdlib.h", sig: "ppu" },
    LibFn { name: "free", header: "stdlib.h", sig: "vp" },
    LibFn { name: "exit", header: "stdlib.h", sig: "vi" },
    LibFn { name: "abs", header: "stdlib.h", sig: "ii" },
    LibFn { name: "atoi", header: "stdlib.h", sig: "is" },
    LibFn { name: "rand", header: "stdlib.h", sig: "i" },
    LibFn { name: "srand", header: "stdlib.h", sig: "vu" },
    LibFn { name: "strlen", header: "string.h", sig: "us" },
    LibFn { name: "strcpy", header: "string.h", sig: "sss" },
    LibFn { name: "strncpy", header: "string.h", sig: "sssu" },
    LibFn { name: "strcat", header: "string.h", sig: "sss" },
    LibFn { name: "strncat", header: "string.h", sig: "sssu" },
    LibFn { name: "strcmp", header: "string.h", sig: "iss" },
    LibFn { name: "strncmp", header: "string.h", sig: "issu" },
    LibFn { name: "strchr", header: "string.h", sig: "ssi" },
    LibFn { name: "strdup", header: "string.h", sig: "ss" },
    LibFn { name: "memcpy", header: "string.h", sig: "pppu" },
    LibFn { name: "memmove", header: "string.h", sig: "pppu" },
    LibFn { name: "memset", header: "string.h", sig: "ppiu" },
    LibFn { name: "memcmp", header: "string.h", sig: "ippu" },
    LibFn { name: "isdigit", header: "ctype.h", sig: "ii" },
    LibFn { name: "isalpha", header: "ctype.h", sig: "ii" },
    LibFn { name: "isalnum", header: "ctype.h", sig: "ii" },
    LibFn { name: "isspace", header: "ctype.h", sig: "ii" },
    LibFn { name: "isupper", header: "ctype.h", sig: "ii" },
    LibFn { name: "islower", header: "ctype.h", sig: "ii" },
    LibFn { name: "toupper", header: "ctype.h", sig: "ii" },
    LibFn { name: "tolower", header: "ctype.h", sig: "ii" },
    LibFn { name: "assert", header: "assert.h", sig: "vi" },
    LibFn { name: "sleep_ms", header: "board.h", sig: "vi" },
];

pub fn index(name: &str) -> Option<usize> {
    LIB.iter().position(|f| f.name == name)
}

pub fn ty(f: &LibFn) -> Ty {
    let one = |c: char| match c {
        'v' => Ty::Void,
        'i' => Ty::Int,
        'u' => Ty::UInt,
        'p' => Ty::Void.ptr(),
        _ => Ty::Char.ptr(),
    };
    let mut cs = f.sig.chars();
    let ret = one(cs.next().unwrap());
    let mut params = Vec::new();
    let mut variadic = false;
    for c in cs {
        if c == '.' {
            variadic = true;
        } else {
            params.push(one(c));
        }
    }
    Ty::Func(Arc::new(FnTy { ret, params, variadic }))
}

/// Macros and constants that come with a header.
pub fn header_consts(h: &str) -> &'static [(&'static str, i64, bool)] {
    match h {
        "limits.h" => &[
            ("INT_MAX", 2147483647, false),
            ("INT_MIN", -2147483648, false),
            ("UINT_MAX", 4294967295, true),
            ("LONG_MAX", 2147483647, false),
            ("CHAR_BIT", 8, false),
            ("CHAR_MAX", 127, false),
            ("CHAR_MIN", -128, false),
            ("UCHAR_MAX", 255, false),
            ("SHRT_MAX", 32767, false),
            ("SHRT_MIN", -32768, false),
            ("USHRT_MAX", 65535, false),
        ],
        "stdint.h" => &[
            ("INT32_MAX", 2147483647, false),
            ("INT32_MIN", -2147483648, false),
            ("UINT32_MAX", 4294967295, true),
            ("INT16_MAX", 32767, false),
            ("UINT16_MAX", 65535, false),
            ("INT8_MAX", 127, false),
            ("UINT8_MAX", 255, false),
        ],
        "stdlib.h" => &[("EXIT_SUCCESS", 0, false), ("EXIT_FAILURE", 1, false), ("RAND_MAX", 32767, false)],
        "stdio.h" => &[("EOF", -1, false)],
        "stdbool.h" => &[("true", 1, false), ("false", 0, false)],
        _ => &[],
    }
}

/// The board's registers. Each is one word at a fixed address.
pub fn device(name: &str) -> Option<u32> {
    use crate::program::*;
    Some(match name {
        "LEDS" => LEDS,
        "BUTTONS" => BUTTONS,
        "MILLIS" => MILLIS,
        "SERIAL" => SERIAL,
        "SENSOR" => SENSOR,
        _ => return None,
    })
}

/// Where a name lives, for the message about a missing include.
pub fn header_for(name: &str) -> Option<&'static str> {
    if let Some(i) = index(name) {
        return Some(LIB[i].header);
    }
    if name == "NULL" {
        return Some("stddef.h");
    }
    if device(name).is_some() {
        return Some("board.h");
    }
    if name == "bool" {
        return Some("stdbool.h");
    }
    ["limits.h", "stdint.h", "stdlib.h", "stdio.h", "stdbool.h"]
        .into_iter()
        .find(|h| header_consts(h).iter().any(|c| c.0 == name))
}
