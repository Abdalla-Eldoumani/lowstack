# Every instruction this assembler and the GNU one encode the same way.
        .text
start:  lui   t0, 0x12345
        auipc a0, 1
        jal   ra, forward
        jal   t1, start
        jal   forward
        jalr  ra, 8(a0)
        jalr  t2
        jr    a5
        beq   a0, a1, forward
        bne   s0, s11, start
        blt   t3, t4, forward
        bge   t5, t6, start
        bltu  a2, a3, forward
        bgeu  a4, a5, start
        lb    a0, -1(sp)
        lh    a1, 2(gp)
        lw    a2, 2047(tp)
        lbu   a3, -2048(s1)
        lhu   a4, (s2)
        sb    s3, 1(s4)
        sh    s5, -2(s6)
        sw    s7, 2044(s8)
        addi  s9, s10, -2048
        slti  a0, a1, 5
        sltiu a2, a3, 2047
        xori  a4, a5, -1
        ori   a6, a7, 0x7ff
        andi  t0, t1, 0b1010
        slli  t2, t3, 31
        srli  t4, t5, 1
        srai  t6, s0, 16
        add   a0, a1, a2
        sub   a3, a4, a5
        sll   a6, a7, t0
        slt   t1, t2, t3
        sltu  t4, t5, t6
        xor   s0, s1, s2
        srl   s3, s4, s5
        sra   s6, s7, s8
        or    s9, s10, s11
        and   x5, x31, x1
        mul   a0, a1, a2
        mulh  a3, a4, a5
        mulhsu a6, a7, t0
        mulhu t1, t2, t3
        div   t4, t5, t6
        divu  s0, s1, s2
        rem   s3, s4, s5
        remu  s6, s7, s8
        ecall
        ebreak
        nop
        li    a0, 0
        li    a1, -1
        li    a2, 2048
        li    a3, 0x12345678
        li    a4, 0x10000
        li    a5, 'A'
        mv    a0, s1
        not   a1, s2
        neg   a2, s3
        seqz  a3, s4
        snez  a4, s5
        sltz  a5, s6
        sgtz  a6, s7
        beqz  a0, forward
        bnez  a1, start
        bltz  a2, forward
        bgez  a3, start
        blez  a4, forward
        bgtz  a5, start
        bgt   a0, a1, forward
        ble   a2, a3, start
        bgtu  a4, a5, forward
        bleu  a6, a7, start
        j     forward
1:      bnez  t0, 1b
        beqz  t0, 1f
1:      ret
forward:
        sgt   a0, a1, a2
        lw    fp, 0(fp)
