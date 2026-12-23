//! Assembly as it is written in different courses, and as compilers write it.

use lowstack_engine::machine::{End, Inputs, Limits, Run};
use lowstack_engine::{build, Lang};

#[track_caller]
fn run_with(source: &str, inputs: Inputs) -> Run {
    let p = build(source, Lang::Asm).unwrap_or_else(|e| panic!("line {}: {} {:?}", e.line, e.message, e.hint));
    Run::new(p, inputs, Limits::default(), true)
}

/// Runs without a complaint and prints this.
#[track_caller]
fn prints(source: &str, stdin: &str, want: &str) -> Run {
    let r = run_with(source, Inputs { stdin: stdin.into(), ..Inputs::default() });
    assert_eq!(String::from_utf8_lossy(&r.out), want);
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    r
}

#[test]
fn the_number_of_a_system_call_in_a7() {
    prints(
        "    .data\nask: .asciz \"How many? \"\nlist: .word 3, 1, 4\nlen: .word 3\n    .eqv PRINT, 1\n    .text\n    .globl main\n\
         main:\n    la a0, ask\n    li a7, 4\n    ecall\n    li a7, 5\n    ecall\n    mv s0, a0\n    la t0, list\n    lw t1, len\n\
         loop: blez t1, done\n    lw t2, 0(t0)\n    add s0, s0, t2\n    addi t0, t0, 4\n    addi t1, t1, -1\n    j loop\n\
         done: mv a0, s0\n    li a7, PRINT\n    ecall\n    li a7, 10\n    ecall\n",
        "100\n",
        "How many? 108",
    );
}

#[test]
fn the_number_of_a_system_call_in_a0() {
    prints(
        ".data\nlist: .word 3, 1, 4, 0\n.text\nmain:\n    la s0, list\nloop:\n    lw t0, 0(s0)\n    beq t0, x0, exit\n\
         addi a0, x0, 1\n    add a1, x0, t0\n    ecall\n    addi a0, x0, 11\n    addi a1, x0, ' '\n    ecall\n\
         addi s0, s0, 4\n    jal x0, loop\nexit:\n    addi a0, x0, 10\n    ecall\n",
        "",
        "3 1 4 ",
    );
}

#[test]
fn the_system_calls_of_linux() {
    let r = prints(
        "    .section .rodata\nmsg: .ascii \"hello\\n\"\nlen = . - msg\n    .bss\nbuf: .space 8\n    .text\n    .globl _start\n\
         _start:\n    li a0, 0\n    la a1, buf\n    li a2, 8\n    li a7, 63\n    ecall\n    mv a2, a0\n    li a0, 1\n    la a1, buf\n\
         li a7, 64\n    ecall\n    li a0, 1\n    la a1, msg\n    li a2, len\n    li a7, 64\n    ecall\n    li a0, 3\n    li a7, 93\n    ecall\n",
        "abc\ndef\n",
        "abc\nhello\n",
    );
    assert!(matches!(r.end, End::Exit { code: 3 }), "{:?}", r.end);
}

/// A sum over an array, as GCC writes it.
#[test]
fn what_a_compiler_writes() {
    prints(
        "\t.file\t\"t.c\"\n\t.option nopic\n\t.attribute arch, \"rv32i2p1_m2p0\"\n\t.text\n\t.align\t2\n\t.globl\tsum\n\t.type\tsum, @function\n\
         sum:\n.LFB0:\n\t.cfi_startproc\n\tble\ta1,zero,.L4\n\tslli\ta1,a1,2\n\tadd\ta3,a0,a1\n\tli\ta5,0\n\
         .L3:\n\tlw\ta4,0(a0)\n\taddi\ta0,a0,4\n\tadd\ta5,a5,a4\n\tbne\ta0,a3,.L3\n\tmv\ta0,a5\n\tret\n\
         .L4:\n\tli\ta5,0\n\tmv\ta0,a5\n\tret\n\t.cfi_endproc\n.LFE0:\n\t.size\tsum, .-sum\n\
         \t.section\t.text.startup,\"ax\",@progbits\n\t.align\t2\n\t.globl\tmain\n\t.type\tmain, @function\n\
         main:\n\taddi\tsp,sp,-16\n\tli\ta1,4\n\tlla\ta0,.LANCHOR0\n\tsw\tra,12(sp)\n\tcall\tsum\n\tmv\ta1,a0\n\tlla\ta0,.LC0\n\tcall\tprintf\n\
         \tlw\tra,12(sp)\n\tli\ta0,0\n\taddi\tsp,sp,16\n\tjr\tra\n\t.size\tmain, .-main\n\
         \t.section\t.rodata.str1.4,\"aMS\",@progbits,1\n\t.align\t2\n.LC0:\n\t.string\t\"%d\\303\\251\\n\"\n\
         \t.data\n\t.align\t2\n\t.set\t.LANCHOR0,. + 0\n\t.type\tdata, @object\n\t.size\tdata, 16\n\
         data:\n\t.word\t10\n\t.word\t20\n\t.word\t30\n\t.word\t40\n\t.ident\t\"GCC: 13.2.0\"\n\t.section\t.note.GNU-stack,\"\",@progbits\n",
        "",
        "100é\n",
    );
}

/// A label names everything up to the next one, however many lines that is.
#[test]
fn data_on_several_lines() {
    let source = "    .data\ngrid: .word 1, 2, 3\n      .word 4, 5, 6\nnode: .word 7\n      .asciz \"abc\"\n      .align 2\n      .word grid\nlast: .word 9\n    .text\n\
                  main:\n    la t0, grid\n    lw t1, 20(t0)\n    la t0, node\n    lb t2, 5(t0)\n    lw t3, 8(t0)\n    lw t4, 0(t3)\n    add a0, t1, t4\n    ret\n";
    let mut r = prints(source, "", "");
    assert!(matches!(r.end, End::Exit { code: 7 }), "{:?}", r.end);
    let s = r.state(r.steps.len() - 1);
    let seen: Vec<(&str, u32)> = s.globals.iter().map(|g| (g.name.as_str(), g.size)).collect();
    assert_eq!(seen, [("grid", 24), ("node", 12), ("last", 4)]);
    assert_eq!(s.globals[0].ty, "int[6]");
    let paths: Vec<&str> = s.globals[1].cells.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["+0", "+4", "+8"]);
    assert_eq!(s.globals[1].cells[1].value, "\"abc\"");
    assert_eq!(s.globals[1].cells[2].points.as_ref().map(|p| p.to.as_str()), Some("grid[0]"));

    let past = run_with(&source.replace("lw t1, 20(t0)", "lw t1, 24(t0)"), Inputs::default());
    assert!(past.findings.iter().any(|f| f.kind == "past-end"), "{:?}", past.findings);
}

#[test]
fn functions_that_are_called_by_address() {
    prints(
        "    .text\n    .globl main\ndouble: slli a0, a0, 1\n    ret\nsquare: mul a0, a0, a0\n    ret\n\
         main:\n    addi sp, sp, -16\n    sw ra, 12(sp)\n    sw s0, 8(sp)\n    la s0, table\n    li a0, 5\n    lw t0, 0(s0)\n    jalr t0\n\
         lw t0, 4(s0)\n    jalr ra, t0, 0\n    mv a1, a0\n    la a0, text\n    call printf\n    li a0, 0\n\
         lw ra, 12(sp)\n    lw s0, 8(sp)\n    addi sp, sp, 16\n    ret\n\
         .data\ntable: .word double, square\ntext: .asciz \"%d\\n\"\n",
        "",
        "100\n",
    );
}

/// `tail` leaves the function for good, and the library returns to whoever called it.
#[test]
fn a_function_that_ends_in_another() {
    let r = prints(
        "say:\n    la a0, text\n    tail puts\nmain:\n    addi sp, sp, -16\n    sw ra, 12(sp)\n    call say\n    call say\n    li a0, 4\n\
         lw ra, 12(sp)\n    addi sp, sp, 16\n    ret\n    .data\ntext: .asciz \"hi\"\n",
        "",
        "hi\nhi\n",
    );
    assert!(matches!(r.end, End::Exit { code: 4 }), "{:?}", r.end);
    assert!(r.frames.iter().skip(1).all(|f| f.depth == 1 && f.left.is_some()), "{:?}", r.frames);
}

#[test]
fn words_of_the_command_line() {
    let source = "main:\n    mv t0, a0\n    lw a0, 4(a1)\n    mv a0, t0\n    ret\n";
    let r = run_with(source, Inputs { args: vec!["one".into()], ..Inputs::default() });
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    assert!(matches!(r.end, End::Exit { code: 2 }), "{:?}", r.end);
    let r = run_with("main:\n    mv t0, a0\n    ret\n", Inputs::default());
    assert!(r.findings.iter().any(|f| f.kind == "not-set"), "{:?}", r.findings);
}
