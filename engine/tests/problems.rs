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
    says(C, "int main(void) {\n    double x = 2.5;\n    return 0;\n}\n", 2, "floating-point", "int");
    says(
        C,
        "#include <stdio.h>\nint main(void) {\n    FILE *f = fopen(\"a\", \"r\");\n    return 0;\n}\n",
        3,
        "no files",
        "scanf",
    );
    says(C, "#include <iostream>\nint main() { return 0; }\n", 1, "iostream", "C++");
    says(C, "#include <pthread.h>\nint main() { return 0; }\n", 1, "pthread.h", "stdio.h");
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
