//! The library functions a program may call, with the header each one needs.

use crate::types::{FnTy, Ty};
use std::sync::Arc;

pub struct LibFn {
    pub name: &'static str,
    pub header: &'static str,
    /// Return type then parameters: v void, i int, u unsigned, d double, g float, p void*,
    /// s char*, f FILE*, I int*, S char**, c a function that compares two things, . variadic.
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
    LibFn { name: "fprintf", header: "stdio.h", sig: "ifs." },
    LibFn { name: "fputs", header: "stdio.h", sig: "isf" },
    LibFn { name: "fputc", header: "stdio.h", sig: "iif" },
    LibFn { name: "fwrite", header: "stdio.h", sig: "upuuf" },
    LibFn { name: "putc", header: "stdio.h", sig: "iif" },
    LibFn { name: "fflush", header: "stdio.h", sig: "if" },
    LibFn { name: "perror", header: "stdio.h", sig: "vs" },
    LibFn { name: "fgets", header: "stdio.h", sig: "ssif" },
    LibFn { name: "fgetc", header: "stdio.h", sig: "if" },
    LibFn { name: "getc", header: "stdio.h", sig: "if" },
    LibFn { name: "feof", header: "stdio.h", sig: "if" },
    LibFn { name: "sscanf", header: "stdio.h", sig: "iss." },
    LibFn { name: "fscanf", header: "stdio.h", sig: "ifs." },
    LibFn { name: "malloc", header: "stdlib.h", sig: "pu" },
    LibFn { name: "calloc", header: "stdlib.h", sig: "puu" },
    LibFn { name: "realloc", header: "stdlib.h", sig: "ppu" },
    LibFn { name: "free", header: "stdlib.h", sig: "vp" },
    LibFn { name: "exit", header: "stdlib.h", sig: "vi" },
    LibFn { name: "abort", header: "stdlib.h", sig: "v" },
    LibFn { name: "abs", header: "stdlib.h", sig: "ii" },
    LibFn { name: "labs", header: "stdlib.h", sig: "ii" },
    LibFn { name: "atoi", header: "stdlib.h", sig: "is" },
    LibFn { name: "atol", header: "stdlib.h", sig: "is" },
    LibFn { name: "strtol", header: "stdlib.h", sig: "isSi" },
    LibFn { name: "strtoul", header: "stdlib.h", sig: "usSi" },
    LibFn { name: "atof", header: "stdlib.h", sig: "ds" },
    LibFn { name: "strtod", header: "stdlib.h", sig: "dsS" },
    LibFn { name: "qsort", header: "stdlib.h", sig: "vpuuc" },
    LibFn { name: "bsearch", header: "stdlib.h", sig: "pppuuc" },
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
    LibFn { name: "strrchr", header: "string.h", sig: "ssi" },
    LibFn { name: "strstr", header: "string.h", sig: "sss" },
    LibFn { name: "strtok", header: "string.h", sig: "sss" },
    LibFn { name: "strspn", header: "string.h", sig: "uss" },
    LibFn { name: "strcspn", header: "string.h", sig: "uss" },
    LibFn { name: "strpbrk", header: "string.h", sig: "sss" },
    LibFn { name: "strdup", header: "string.h", sig: "ss" },
    LibFn { name: "strerror", header: "string.h", sig: "si" },
    LibFn { name: "memcpy", header: "string.h", sig: "pppu" },
    LibFn { name: "memmove", header: "string.h", sig: "pppu" },
    LibFn { name: "memset", header: "string.h", sig: "ppiu" },
    LibFn { name: "memcmp", header: "string.h", sig: "ippu" },
    LibFn { name: "memchr", header: "string.h", sig: "ppiu" },
    LibFn { name: "isdigit", header: "ctype.h", sig: "ii" },
    LibFn { name: "isalpha", header: "ctype.h", sig: "ii" },
    LibFn { name: "isalnum", header: "ctype.h", sig: "ii" },
    LibFn { name: "isspace", header: "ctype.h", sig: "ii" },
    LibFn { name: "isupper", header: "ctype.h", sig: "ii" },
    LibFn { name: "islower", header: "ctype.h", sig: "ii" },
    LibFn { name: "isxdigit", header: "ctype.h", sig: "ii" },
    LibFn { name: "ispunct", header: "ctype.h", sig: "ii" },
    LibFn { name: "isprint", header: "ctype.h", sig: "ii" },
    LibFn { name: "isgraph", header: "ctype.h", sig: "ii" },
    LibFn { name: "iscntrl", header: "ctype.h", sig: "ii" },
    LibFn { name: "isblank", header: "ctype.h", sig: "ii" },
    LibFn { name: "toupper", header: "ctype.h", sig: "ii" },
    LibFn { name: "tolower", header: "ctype.h", sig: "ii" },
    LibFn { name: "assert", header: "assert.h", sig: "vi" },
    LibFn { name: "time", header: "time.h", sig: "iI" },
    LibFn { name: "clock", header: "time.h", sig: "i" },
    LibFn { name: "difftime", header: "time.h", sig: "dii" },
    LibFn { name: "sqrt", header: "math.h", sig: "dd" },
    LibFn { name: "fabs", header: "math.h", sig: "dd" },
    LibFn { name: "floor", header: "math.h", sig: "dd" },
    LibFn { name: "ceil", header: "math.h", sig: "dd" },
    LibFn { name: "round", header: "math.h", sig: "dd" },
    LibFn { name: "trunc", header: "math.h", sig: "dd" },
    LibFn { name: "sin", header: "math.h", sig: "dd" },
    LibFn { name: "cos", header: "math.h", sig: "dd" },
    LibFn { name: "tan", header: "math.h", sig: "dd" },
    LibFn { name: "asin", header: "math.h", sig: "dd" },
    LibFn { name: "acos", header: "math.h", sig: "dd" },
    LibFn { name: "atan", header: "math.h", sig: "dd" },
    LibFn { name: "sinh", header: "math.h", sig: "dd" },
    LibFn { name: "cosh", header: "math.h", sig: "dd" },
    LibFn { name: "tanh", header: "math.h", sig: "dd" },
    LibFn { name: "exp", header: "math.h", sig: "dd" },
    LibFn { name: "log", header: "math.h", sig: "dd" },
    LibFn { name: "log10", header: "math.h", sig: "dd" },
    LibFn { name: "log2", header: "math.h", sig: "dd" },
    LibFn { name: "cbrt", header: "math.h", sig: "dd" },
    LibFn { name: "pow", header: "math.h", sig: "ddd" },
    LibFn { name: "fmod", header: "math.h", sig: "ddd" },
    LibFn { name: "atan2", header: "math.h", sig: "ddd" },
    LibFn { name: "hypot", header: "math.h", sig: "ddd" },
    LibFn { name: "fmin", header: "math.h", sig: "ddd" },
    LibFn { name: "fmax", header: "math.h", sig: "ddd" },
    LibFn { name: "sqrtf", header: "math.h", sig: "gg" },
    LibFn { name: "fabsf", header: "math.h", sig: "gg" },
    LibFn { name: "floorf", header: "math.h", sig: "gg" },
    LibFn { name: "ceilf", header: "math.h", sig: "gg" },
    LibFn { name: "roundf", header: "math.h", sig: "gg" },
    LibFn { name: "sinf", header: "math.h", sig: "gg" },
    LibFn { name: "cosf", header: "math.h", sig: "gg" },
    LibFn { name: "tanf", header: "math.h", sig: "gg" },
    LibFn { name: "expf", header: "math.h", sig: "gg" },
    LibFn { name: "logf", header: "math.h", sig: "gg" },
    LibFn { name: "powf", header: "math.h", sig: "ggg" },
    LibFn { name: "fmodf", header: "math.h", sig: "ggg" },
    LibFn { name: "isnan", header: "math.h", sig: "id" },
    LibFn { name: "isinf", header: "math.h", sig: "id" },
    LibFn { name: "sleep_ms", header: "board.h", sig: "vi" },
];

pub fn index(name: &str) -> Option<usize> {
    LIB.iter().position(|f| f.name == name)
}

/// What `stdin`, `stdout` and `stderr` are as pointers: 1, 2 and 3.
pub const STREAMS: [&str; 3] = ["stdin", "stdout", "stderr"];

/// The type of a library function. `file` is what the program calls `FILE`.
pub fn ty(f: &LibFn, file: &Ty) -> Ty {
    let one = |c: char| match c {
        'v' => Ty::Void,
        'i' => Ty::Int,
        'u' => Ty::UInt,
        'd' => Ty::Double,
        'g' => Ty::Float,
        'p' => Ty::Void.ptr(),
        'f' => file.clone().ptr(),
        'I' => Ty::Int.ptr(),
        'S' => Ty::Char.ptr().ptr(),
        'c' => {
            let params = vec![Ty::Void.ptr(), Ty::Void.ptr()];
            Ty::Func(Arc::new(FnTy { ret: Ty::Int, params, variadic: false })).ptr()
        }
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

/// What `errno` can say here, in words. The last one is for every other number.
pub const ERRORS: &[(u32, &str)] = &[
    (0, "Success"),
    (2, "No such file or directory"),
    (12, "Cannot allocate memory"),
    (22, "Invalid argument"),
    (33, "Numerical argument out of domain"),
    (34, "Numerical result out of range"),
    (u32::MAX, "Unknown error"),
];
pub const ENOMEM: u32 = 12;
pub const EDOM: u32 = 33;
pub const ERANGE: u32 = 34;

pub fn error_words(n: u32) -> &'static str {
    ERRORS.iter().find(|e| e.0 == n).unwrap_or(&ERRORS[ERRORS.len() - 1]).1
}

/// Macros and constants that come with a header.
pub fn header_consts(h: &str) -> &'static [(&'static str, i64, bool)] {
    match h {
        "limits.h" => &[
            ("INT_MAX", 2147483647, false),
            ("INT_MIN", -2147483648, false),
            ("UINT_MAX", 4294967295, true),
            ("LONG_MAX", 2147483647, false),
            ("LONG_MIN", -2147483648, false),
            ("ULONG_MAX", 4294967295, true),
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
            ("INT16_MIN", -32768, false),
            ("UINT16_MAX", 65535, false),
            ("INT8_MAX", 127, false),
            ("INT8_MIN", -128, false),
            ("UINT8_MAX", 255, false),
            ("SIZE_MAX", 4294967295, true),
        ],
        "stdlib.h" => &[("EXIT_SUCCESS", 0, false), ("EXIT_FAILURE", 1, false), ("RAND_MAX", 32767, false)],
        "stdio.h" => &[("EOF", -1, false)],
        "stdbool.h" => &[("true", 1, false), ("false", 0, false)],
        "errno.h" => &[
            ("ENOENT", 2, false),
            ("ENOMEM", 12, false),
            ("EINVAL", 22, false),
            ("EDOM", 33, false),
            ("ERANGE", 34, false),
        ],
        "time.h" => &[("CLOCKS_PER_SEC", 1_000_000, false)],
        "float.h" => &[("DBL_DIG", 15, false), ("FLT_DIG", 6, false)],
        _ => &[],
    }
}

/// Constants with a fraction.
pub fn header_reals(h: &str) -> &'static [(&'static str, f64)] {
    use std::f64::consts::*;
    match h {
        "math.h" => &[
            ("M_PI", PI),
            ("M_PI_2", FRAC_PI_2),
            ("M_E", E),
            ("M_SQRT2", SQRT_2),
            ("INFINITY", f64::INFINITY),
            ("HUGE_VAL", f64::INFINITY),
            ("NAN", f64::NAN),
        ],
        "float.h" => &[
            ("DBL_MAX", f64::MAX),
            ("DBL_MIN", f64::MIN_POSITIVE),
            ("DBL_EPSILON", f64::EPSILON),
            ("FLT_MAX", f32::MAX as f64),
            ("FLT_MIN", f32::MIN_POSITIVE as f64),
            ("FLT_EPSILON", f32::EPSILON as f64),
        ],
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
    if device(name).is_some() || name == "SCREEN" {
        return Some("board.h");
    }
    match name {
        "bool" => return Some("stdbool.h"),
        "FILE" => return Some("stdio.h"),
        "errno" => return Some("errno.h"),
        "time_t" | "clock_t" => return Some("time.h"),
        _ if STREAMS.contains(&name) => return Some("stdio.h"),
        _ => {}
    }
    ["limits.h", "stdint.h", "stdlib.h", "stdio.h", "stdbool.h", "errno.h", "time.h", "math.h", "float.h"]
        .into_iter()
        .find(|h| header_consts(h).iter().any(|c| c.0 == name) || header_reals(h).iter().any(|c| c.0 == name))
}
