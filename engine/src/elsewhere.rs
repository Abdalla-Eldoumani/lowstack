//! Names from other languages, other systems and bigger libraries, and what to say to somebody
//! who uses one here.

const FILES: &[&str] =
    &["fopen", "fclose", "fread", "fseek", "ftell", "rewind", "remove", "open", "close", "read", "write"];

const PROCESSES: &[&str] = &[
    "fork",
    "wait",
    "waitpid",
    "execl",
    "execlp",
    "execv",
    "execve",
    "execvp",
    "pipe",
    "dup2",
    "kill",
    "signal",
    "sigaction",
    "alarm",
    "getpid",
    "system",
    "getenv",
    "pthread_create",
    "pthread_join",
    "pthread_exit",
    "pthread_mutex_lock",
    "pthread_mutex_unlock",
];

const WIDE: &[&str] = &[
    "int64_t",
    "uint64_t",
    "intmax_t",
    "uintmax_t",
    "INT64_MAX",
    "INT64_MIN",
    "UINT64_MAX",
    "LLONG_MAX",
    "LLONG_MIN",
    "ULLONG_MAX",
    "PRId64",
    "PRIu64",
    "PRIx64",
];

const LIBRARY: &[&str] = &[
    "getline",
    "strsep",
    "strcasecmp",
    "strncasecmp",
    "atexit",
    "setjmp",
    "longjmp",
    "va_start",
    "va_arg",
    "va_end",
    "vprintf",
    "vfprintf",
    "vsnprintf",
    "ungetc",
    "itoa",
    "strrev",
    "random",
    "srandom",
    "localtime",
    "gmtime",
    "strftime",
    "ctime",
    "asctime",
    "mktime",
    "gettimeofday",
    "getch",
    "clrscr",
    "kbhit",
    "div",
    "mmap",
    "sbrk",
];

/// A message and a hint, for a name that means something somewhere else.
pub fn explain(name: &str) -> Option<(String, &'static str)> {
    let here = |what: &'static str| Some((format!("{name} is not a word of C."), what));
    if FILES.contains(&name) {
        return Some((
            format!("This machine has no files, so there is no {name}."),
            "A program can read what somebody types, with scanf, getchar or fgets.",
        ));
    }
    if PROCESSES.contains(&name) {
        return Some((
            format!("Only one program runs on this machine, so there is no {name}."),
            "Lowstack has no processes, threads or signals.",
        ));
    }
    if WIDE.contains(&name) {
        return Some((
            format!("This machine has no 64-bit integers, so there is no {name}."),
            "int32_t and uint32_t are the widest here. A double holds whole numbers of up to 15 digits.",
        ));
    }
    if LIBRARY.contains(&name) {
        return Some((
            format!("Lowstack does not have {name}."),
            "It has what first courses use of stdio.h, stdlib.h, string.h, ctype.h, math.h and time.h.",
        ));
    }
    match name {
        "gets" => Some((
            "gets was taken out of C, because it cannot know how big the array is.".into(),
            "Use fgets and say how many characters fit: fgets(line, sizeof line, stdin).",
        )),
        "sleep" | "usleep" | "nanosleep" | "delay" => Some((
            format!("Lowstack does not have {name}."),
            "With board.h, MILLIS holds the milliseconds since the start, and a loop can wait for it.",
        )),
        "and" => here("Two conditions that both have to hold are joined with &&."),
        "or" => here("Two conditions of which one is enough are joined with ||."),
        "not" => here("Write ! in front of what should not hold."),
        "elif" | "elseif" | "elsif" => here("Write else if, in two words."),
        "then" => here("What belongs to an if follows right after its closing parenthesis."),
        "foreach" => here("Count through the elements: for (int i = 0; i < n; i++)"),
        "try" | "catch" | "throw" => here("A function tells its caller about a problem with the value it returns."),
        "let" | "var" => here("A variable starts with its type, as in int x = 5;"),
        "def" | "func" | "fn" | "function" => {
            here("A function starts with the type of what it returns, as in int add(int a, int b)")
        }
        "class" | "public" | "private" => here("A struct groups variables, and functions stand on their own."),
        "import" | "using" | "namespace" => here("Headers are read with #include."),
        "new" => here("Memory comes from malloc, as in malloc(5 * sizeof(int))."),
        "delete" => here("Memory is given back with free."),
        "string" | "String" => {
            here("A text is an array of characters, such as char name[20], or a pointer to one: char *name.")
        }
        "cout" | "print" | "println" | "System" | "console" => here("Printing is done with printf."),
        "cin" => here("Reading is done with scanf."),
        "endl" => here("The end of a line is \\n, inside the text."),
        "boolean" => here("The type is called bool, and it comes from stdbool.h."),
        "True" | "False" | "TRUE" | "FALSE" => {
            here("true and false are written in small letters, and they come from stdbool.h.")
        }
        "null" | "Null" | "nullptr" | "None" | "nil" => {
            here("The pointer to nothing is called NULL, in capital letters.")
        }
        _ => None,
    }
}
