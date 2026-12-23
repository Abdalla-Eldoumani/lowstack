//! What people are told when their program does not build.

use lowstack_engine::{build, Lang};

/// The line that is pointed at, and pieces of the message and the hint.
#[track_caller]
fn says(lang: Lang, src: &str, line: u32, message: &str, hint: &str) {
    let p = build(src, lang).err().unwrap_or_else(|| panic!("this should not build:\n{src}"));
    assert_eq!(p.line, line, "{p:?}");
    assert!(p.message.contains(message), "{p:?}");
    assert!(p.hint.as_deref().unwrap_or_default().contains(hint), "{p:?}");
}

#[test]
fn slips_in_c() {
    use Lang::C;
    says(C, "int main(void) {\n    int n = 3\n    return n;\n}\n", 2, "semicolon", "");
    says(C, "int main(void) {\n    int count = 1;\n    return cuont;\n}\n", 3, "cuont", "count");
    says(C, "int main(void) {\n    int total = 1;\n    return totl;\n}\n", 3, "totl", "total");
    says(C, "int main(void) {\n    int total = 1;\n    return x;\n}\n", 3, "variable called x", "Declare it first");
    says(C, "int main(void) {\n    printf(\"hi\");\n    return 0;\n}\n", 2, "stdio.h", "#include <stdio.h>");
    says(C, "int add(int a, int b) {\n    return a + b;\n}\n", 1, "no main", "int main(void)");
    says(
        C,
        "#include <stdio.h>\nint main(void) {\n    FILE *f = fopen(\"a\", \"r\");\n    return 0;\n}\n",
        3,
        "no files",
        "scanf",
    );
    says(
        C,
        "struct point { int x; int y; }\nint main(void) { return 0; }\n",
        1,
        "semicolon is missing after this }",
        "};",
    );
    says(C, "struct s { unsigned on : 1; };\nint main(void) { return 0; }\n", 1, "number of bits", "&");
    says(C, "int main(void) {\n    for (int i = 0, i < 3, i++) { }\n    return 0;\n}\n", 2, "semicolons", "i < n");
    says(C, "int main(void) {\n    int x = 1; }\n    return x;\n}\n", 3, "found return", "too early");
    says(C, "int main(void) {\n    char c = \"a\";\n    return c;\n}\n", 2, "one char", "'a'");
    says(C, "int main(void) {\n    double x = 5.5;\n    return x % 2;\n}\n", 3, "whole numbers", "fmod");
    says(
        C,
        "#include <stdio.h>\nint main(void) {\n    char b[8];\n    gets(b);\n    return 0;\n}\n",
        4,
        "gets",
        "fgets",
    );
    says(C, "#include <iostream>\nint main() { return 0; }\n", 1, "iostream", "C++");
    says(C, "#include <pthread.h>\nint main() { return 0; }\n", 1, "pthread.h", "stdio.h");
}

/// What people type who come from another language, another system or a bigger library.
#[test]
fn names_from_elsewhere() {
    use Lang::C;
    for (line, message, hint) in [
        ("if (x == 1 and x < 3) x = 2;", "and is not a word of C", "&&"),
        ("elseif (x == 2) x = 3;", "elseif", "else if"),
        ("int *p = new int[5];", "new", "malloc"),
        ("string s = \"a\";", "string", "char name[20]"),
        ("int64_t y = 1;", "no 64-bit integers", "int32_t"),
        ("int p = fork();", "Only one program", "processes"),
        ("sleep(1);", "does not have sleep", "MILLIS"),
        ("x = x ** 2;", "no ** for powers", "pow"),
        ("char *s = \"a\" + \"b\";", "+ does not work", "strcat"),
        ("int[] a = {1, 2};", "brackets go behind", "int a[5]"),
        ("int f(int y) { return y; }", "f starts here, inside main", "ends main is missing"),
        ("x = 3 \u{2013} 1;", "does not use the character", "minus"),
        ("\u{a0}x = 2;", "special kind of space", "normal one"),
    ] {
        let source = format!("#include <stdio.h>\nint main(void) {{\n    int x = 1;\n    {line}\n    return x;\n}}\n");
        says(C, &source, 4, message, hint);
    }
}

#[test]
fn functions_that_are_missing_something() {
    use Lang::C;
    says(C, "main() {\n    return 0;\n}\n", 1, "found main", "int main(...)");
    says(C, "int mian(void) {\n    return 0;\n}\n", 1, "no main", "instead of mian");
    says(C, "int[] f(void) {\n    return 0;\n}\n", 1, "cannot return an array", "malloc");
    says(
        C,
        "int main(void) {\n    return twice(2);\n}\nint twice(int x) {\n    return 2 * x;\n}\n",
        2,
        "twice is defined on line 4",
        "Move twice above",
    );
    says(
        C,
        "int main(void) {\n    if (1) {\n        return 1;\n    return 0;\n}\nint f(int x) {\n    return x;\n}\n",
        6,
        "f starts here, inside main",
        "ends main",
    );
}

#[test]
fn slips_with_the_preprocessor_and_with_labels() {
    use Lang::C;
    says(C, "#define N = 5\nint main(void) { return N; }\n", 1, "no equals sign", "#define N 5");
    says(
        C,
        "#define N 5;\nint main(void) {\n    int a[N];\n    return 0;\n}\n",
        3,
        "after the array size",
        "semicolon at its end",
    );
    says(C, "#if 1\nint main(void) { return 0; }\n", 1, "never closed", "#endif");
    says(C, "int main(void) { return 0; }\n#endif\n", 2, "no #if above", "");
    says(
        C,
        "#ifndef SIZE\n#error SIZE is missing\n#endif\nint main(void) { return 0; }\n",
        2,
        "SIZE is missing",
        "#if",
    );
    says(C, "int main(void) {\nagain:\n    goto agian;\n}\n", 3, "no label called agian", "again");
}

/// A comment behind a header, and the mark that some editors put at the start of a file.
#[test]
fn harmless_things_are_left_alone() {
    for source in [
        "#include <stdio.h> // for printf\n#include <stdlib.h>\t/* exit */\nint main(void) { exit(0); }\n",
        "\u{feff}int main(void) { return 0; }\n",
        "extern char tail[];\nint main(void) { return tail[0]; }\nchar tail[] = \"end\";\n",
    ] {
        assert!(build(source, Lang::C).is_ok_and(|p| p.warnings.is_empty()), "{source}");
    }
}

/// Programs that run, and in which something is odd.
#[test]
fn notes_on_programs_that_run() {
    let main = |body: &str| {
        format!("#include <stdio.h>\n#include <string.h>\nint main(void) {{\n    int n = 3;\n    double d = 2.5;\n    char s[4] = \"abc\";\n    {body}\n    return n + (int)d + s[0];\n}}\n")
    };
    let notes = |body: &str| build(&main(body), Lang::C).expect(body).warnings;
    for (body, says) in [
        ("n = 3.7;", "becomes 3"),
        ("printf(\"%d\\n\", d);", "prints a whole number"),
        ("printf(\"%f\\n\", n);", "prints a double"),
        ("scanf(\"%f\", &d);", "fills in a float"),
        ("if (n = 4) n = 5;", "sets the variable"),
        ("if (n == 4); n = 5;", "whole body of the if"),
        ("for (n = 0; n < 3; n++); { n = 5; }", "whole body of the for"),
        ("if (s == \"abc\") n = 5;", "where two texts are"),
        ("if (1 < n < 3) n = 5;", "first comparison gives 1 or 0"),
        ("n = 2 ^ 3;", "not a power"),
        ("if (n & 1 == 0) n = 5;", "compares before"),
        ("switch (n) { case 1: n = 2; break; defualt: n = 3; }", "nothing jumps to defualt"),
    ] {
        let found = notes(body);
        assert!(found.iter().any(|w| w.line == 7 && w.message.contains(says)), "{body}: {found:?}");
    }
    for body in [
        "n = (int)3.7;",
        "printf(\"%d %f\\n\", n, d);",
        "if (n & (1 == 0)) n = 5;",
        "if ((1 < n) < 3) n = 5;",
        "n = n ^ 3;",
        "while ((n = n - 1)) d = n;",
        "while (n-- > 0);",
        "for (n = 0; s[n]; n++);",
    ] {
        assert!(notes(body).is_empty(), "{body}: {:?}", notes(body));
    }
}

#[test]
fn slips_in_assembly() {
    use Lang::Asm;
    says(Asm, "main:\n    addd a0, a0, a1\n    ret\n", 2, "no instruction called addd", "spelling");
    says(Asm, "main:\n    subi a0, a0, 1\n    ret\n", 2, "subi", "addi");
    says(Asm, "str:\n    li a0, 1\nstr:\n    ret\n", 3, "already a label", "own name");
}

#[test]
fn other_languages_are_recognized() {
    use Lang::Asm;
    says(Asm, "#include <stdio.h>\nint main(void) {\n    return 0;\n}\n", 2, "", "looks like C");
    says(Asm, "main:\n    stp x29, x30, [sp, -16]!\n    mov w0, 0\n    ret\n", 2, "", "ARM");
    says(Asm, "loop: ldr x0, [x1]\n    ret\n", 1, "", "ARM");
    says(Asm, "main:\n    pushq %rbp\n    movl $0, %eax\n    ret\n", 2, "", "x86");
    says(Asm, "main:\n    mov eax, 1\n    ret\n", 2, "", "x86");
    says(Asm, "main:\n    li $v0, 10\n    syscall\n", 2, "", "MIPS");
}
