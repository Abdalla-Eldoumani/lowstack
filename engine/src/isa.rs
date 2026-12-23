//! RV32IMFD: names, encoding, decoding and disassembly.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[rustfmt::skip]
pub enum Op {
    Lui, Auipc, Jal, Jalr,
    Beq, Bne, Blt, Bge, Bltu, Bgeu,
    Lb, Lh, Lw, Lbu, Lhu, Sb, Sh, Sw,
    Addi, Slti, Sltiu, Xori, Ori, Andi, Slli, Srli, Srai,
    Add, Sub, Sll, Slt, Sltu, Xor, Srl, Sra, Or, And,
    Mul, Mulh, Mulhsu, Mulhu, Div, Divu, Rem, Remu,
    Fence, Ecall, Ebreak,
    Flw, Fld, Fsw, Fsd,
    FaddS, FsubS, FmulS, FdivS, FsqrtS, FsgnjS, FsgnjnS, FsgnjxS, FminS, FmaxS, FeqS, FltS, FleS,
    FcvtWS, FcvtWuS, FcvtSW, FcvtSWu, FmvXW, FmvWX,
    FaddD, FsubD, FmulD, FdivD, FsqrtD, FsgnjD, FsgnjnD, FsgnjxD, FminD, FmaxD, FeqD, FltD, FleD,
    FcvtWD, FcvtWuD, FcvtDW, FcvtDWu, FcvtSD, FcvtDS,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fmt {
    R,
    I,
    Shift,
    Load,
    Store,
    Branch,
    U,
    J,
    Jalr,
    Sys,
    // Floating point. F stands for a floating-point register and X for an ordinary one.
    FLoad,
    FStore,
    FFF,
    FF,
    XFF,
    XF,
    FX,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ins {
    pub op: Op,
    pub rd: u8,
    pub rs1: u8,
    pub rs2: u8,
    pub imm: i32,
}

/// Name, format, opcode, funct3, funct7 for every instruction. Where the second operand is part of
/// the name, as in `fcvt.wu.d`, it stands above funct7. With opcode 0x53, a funct3 of 7 means that
/// `imm` holds how to round.
#[rustfmt::skip]
pub const TABLE: &[(Op, &str, Fmt, u32, u32, u32)] = &[
    (Op::Lui, "lui", Fmt::U, 0x37, 0, 0), (Op::Auipc, "auipc", Fmt::U, 0x17, 0, 0),
    (Op::Jal, "jal", Fmt::J, 0x6f, 0, 0), (Op::Jalr, "jalr", Fmt::Jalr, 0x67, 0, 0),
    (Op::Beq, "beq", Fmt::Branch, 0x63, 0, 0), (Op::Bne, "bne", Fmt::Branch, 0x63, 1, 0),
    (Op::Blt, "blt", Fmt::Branch, 0x63, 4, 0), (Op::Bge, "bge", Fmt::Branch, 0x63, 5, 0),
    (Op::Bltu, "bltu", Fmt::Branch, 0x63, 6, 0), (Op::Bgeu, "bgeu", Fmt::Branch, 0x63, 7, 0),
    (Op::Lb, "lb", Fmt::Load, 0x03, 0, 0), (Op::Lh, "lh", Fmt::Load, 0x03, 1, 0),
    (Op::Lw, "lw", Fmt::Load, 0x03, 2, 0), (Op::Lbu, "lbu", Fmt::Load, 0x03, 4, 0),
    (Op::Lhu, "lhu", Fmt::Load, 0x03, 5, 0),
    (Op::Sb, "sb", Fmt::Store, 0x23, 0, 0), (Op::Sh, "sh", Fmt::Store, 0x23, 1, 0),
    (Op::Sw, "sw", Fmt::Store, 0x23, 2, 0),
    (Op::Addi, "addi", Fmt::I, 0x13, 0, 0), (Op::Slti, "slti", Fmt::I, 0x13, 2, 0),
    (Op::Sltiu, "sltiu", Fmt::I, 0x13, 3, 0), (Op::Xori, "xori", Fmt::I, 0x13, 4, 0),
    (Op::Ori, "ori", Fmt::I, 0x13, 6, 0), (Op::Andi, "andi", Fmt::I, 0x13, 7, 0),
    (Op::Slli, "slli", Fmt::Shift, 0x13, 1, 0), (Op::Srli, "srli", Fmt::Shift, 0x13, 5, 0),
    (Op::Srai, "srai", Fmt::Shift, 0x13, 5, 0x20),
    (Op::Add, "add", Fmt::R, 0x33, 0, 0), (Op::Sub, "sub", Fmt::R, 0x33, 0, 0x20),
    (Op::Sll, "sll", Fmt::R, 0x33, 1, 0), (Op::Slt, "slt", Fmt::R, 0x33, 2, 0),
    (Op::Sltu, "sltu", Fmt::R, 0x33, 3, 0), (Op::Xor, "xor", Fmt::R, 0x33, 4, 0),
    (Op::Srl, "srl", Fmt::R, 0x33, 5, 0), (Op::Sra, "sra", Fmt::R, 0x33, 5, 0x20),
    (Op::Or, "or", Fmt::R, 0x33, 6, 0), (Op::And, "and", Fmt::R, 0x33, 7, 0),
    (Op::Mul, "mul", Fmt::R, 0x33, 0, 1), (Op::Mulh, "mulh", Fmt::R, 0x33, 1, 1),
    (Op::Mulhsu, "mulhsu", Fmt::R, 0x33, 2, 1), (Op::Mulhu, "mulhu", Fmt::R, 0x33, 3, 1),
    (Op::Div, "div", Fmt::R, 0x33, 4, 1), (Op::Divu, "divu", Fmt::R, 0x33, 5, 1),
    (Op::Rem, "rem", Fmt::R, 0x33, 6, 1), (Op::Remu, "remu", Fmt::R, 0x33, 7, 1),
    (Op::Fence, "fence", Fmt::Sys, 0x0f, 0, 0), (Op::Ecall, "ecall", Fmt::Sys, 0x73, 0, 0),
    (Op::Ebreak, "ebreak", Fmt::Sys, 0x73, 0, 0),
    (Op::Flw, "flw", Fmt::FLoad, 0x07, 2, 0), (Op::Fld, "fld", Fmt::FLoad, 0x07, 3, 0),
    (Op::Fsw, "fsw", Fmt::FStore, 0x27, 2, 0), (Op::Fsd, "fsd", Fmt::FStore, 0x27, 3, 0),
    (Op::FaddS, "fadd.s", Fmt::FFF, 0x53, 7, 0x00), (Op::FsubS, "fsub.s", Fmt::FFF, 0x53, 7, 0x04),
    (Op::FmulS, "fmul.s", Fmt::FFF, 0x53, 7, 0x08), (Op::FdivS, "fdiv.s", Fmt::FFF, 0x53, 7, 0x0c),
    (Op::FsqrtS, "fsqrt.s", Fmt::FF, 0x53, 7, 0x2c),
    (Op::FsgnjS, "fsgnj.s", Fmt::FFF, 0x53, 0, 0x10), (Op::FsgnjnS, "fsgnjn.s", Fmt::FFF, 0x53, 1, 0x10),
    (Op::FsgnjxS, "fsgnjx.s", Fmt::FFF, 0x53, 2, 0x10),
    (Op::FminS, "fmin.s", Fmt::FFF, 0x53, 0, 0x14), (Op::FmaxS, "fmax.s", Fmt::FFF, 0x53, 1, 0x14),
    (Op::FeqS, "feq.s", Fmt::XFF, 0x53, 2, 0x50), (Op::FltS, "flt.s", Fmt::XFF, 0x53, 1, 0x50),
    (Op::FleS, "fle.s", Fmt::XFF, 0x53, 0, 0x50),
    (Op::FcvtWS, "fcvt.w.s", Fmt::XF, 0x53, 7, 0x60), (Op::FcvtWuS, "fcvt.wu.s", Fmt::XF, 0x53, 7, 0x60 | 1 << 7),
    (Op::FcvtSW, "fcvt.s.w", Fmt::FX, 0x53, 7, 0x68), (Op::FcvtSWu, "fcvt.s.wu", Fmt::FX, 0x53, 7, 0x68 | 1 << 7),
    (Op::FmvXW, "fmv.x.w", Fmt::XF, 0x53, 0, 0x70), (Op::FmvWX, "fmv.w.x", Fmt::FX, 0x53, 0, 0x78),
    (Op::FaddD, "fadd.d", Fmt::FFF, 0x53, 7, 0x01), (Op::FsubD, "fsub.d", Fmt::FFF, 0x53, 7, 0x05),
    (Op::FmulD, "fmul.d", Fmt::FFF, 0x53, 7, 0x09), (Op::FdivD, "fdiv.d", Fmt::FFF, 0x53, 7, 0x0d),
    (Op::FsqrtD, "fsqrt.d", Fmt::FF, 0x53, 7, 0x2d),
    (Op::FsgnjD, "fsgnj.d", Fmt::FFF, 0x53, 0, 0x11), (Op::FsgnjnD, "fsgnjn.d", Fmt::FFF, 0x53, 1, 0x11),
    (Op::FsgnjxD, "fsgnjx.d", Fmt::FFF, 0x53, 2, 0x11),
    (Op::FminD, "fmin.d", Fmt::FFF, 0x53, 0, 0x15), (Op::FmaxD, "fmax.d", Fmt::FFF, 0x53, 1, 0x15),
    (Op::FeqD, "feq.d", Fmt::XFF, 0x53, 2, 0x51), (Op::FltD, "flt.d", Fmt::XFF, 0x53, 1, 0x51),
    (Op::FleD, "fle.d", Fmt::XFF, 0x53, 0, 0x51),
    (Op::FcvtWD, "fcvt.w.d", Fmt::XF, 0x53, 7, 0x61), (Op::FcvtWuD, "fcvt.wu.d", Fmt::XF, 0x53, 7, 0x61 | 1 << 7),
    (Op::FcvtDW, "fcvt.d.w", Fmt::FX, 0x53, 0, 0x69), (Op::FcvtDWu, "fcvt.d.wu", Fmt::FX, 0x53, 0, 0x69 | 1 << 7),
    (Op::FcvtSD, "fcvt.s.d", Fmt::FF, 0x53, 7, 0x20 | 1 << 7), (Op::FcvtDS, "fcvt.d.s", Fmt::FF, 0x53, 0, 0x21),
];

pub const REGS: [&str; 32] = [
    "zero", "ra", "sp", "gp", "tp", "t0", "t1", "t2", "s0", "s1", "a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "s2",
    "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "t3", "t4", "t5", "t6",
];

pub const FREGS: [&str; 32] = [
    "ft0", "ft1", "ft2", "ft3", "ft4", "ft5", "ft6", "ft7", "fs0", "fs1", "fa0", "fa1", "fa2", "fa3", "fa4", "fa5",
    "fa6", "fa7", "fs2", "fs3", "fs4", "fs5", "fs6", "fs7", "fs8", "fs9", "fs10", "fs11", "ft8", "ft9", "ft10", "ft11",
];

/// How a result is rounded when it lies between two numbers. The last one leaves it to the machine,
/// which takes the nearest.
pub const ROUND: [&str; 8] = ["rne", "rtz", "rdn", "rup", "rmm", "", "", "dyn"];
pub const TO_ZERO: i32 = 1;
pub const DYN: i32 = 7;

pub const ZERO: u8 = 0;
pub const RA: u8 = 1;
pub const SP: u8 = 2;
pub const S0: u8 = 8;
pub const A0: u8 = 10;
pub const FA0: u8 = 10;
pub const A7: u8 = 17;
pub const T6: u8 = 31;

pub fn reg(name: &str) -> Option<u8> {
    if name == "fp" {
        return Some(S0);
    }
    if let Some(i) = REGS.iter().position(|r| *r == name) {
        return Some(i as u8);
    }
    let n: u8 = name.strip_prefix('x')?.parse().ok()?;
    (n < 32 && !(name.len() > 2 && name.as_bytes()[1] == b'0')).then_some(n)
}

pub fn freg(name: &str) -> Option<u8> {
    if let Some(i) = FREGS.iter().position(|r| *r == name) {
        return Some(i as u8);
    }
    let n: u8 = name.strip_prefix('f')?.parse().ok()?;
    (n < 32 && !(name.len() > 2 && name.as_bytes()[1] == b'0')).then_some(n)
}

/// The name of a register that `reads` or `writes` gave.
pub fn any_reg(r: u8) -> &'static str {
    if r < F {
        REGS[r as usize]
    } else {
        FREGS[(r - F) as usize]
    }
}

/// Where the floating-point registers start when all 64 are numbered in one row.
pub const F: u8 = 32;

/// t0-t6 and a0-a7: a function may leave anything in them.
pub fn caller_saved(r: u8) -> bool {
    matches!(r, 5..=7 | 10..=17 | 28..=31)
}

/// s0-s11 and sp: a function must hand these back unchanged.
pub fn callee_saved(r: u8) -> bool {
    matches!(r, 2 | 8 | 9 | 18..=27)
}

fn row(op: Op) -> &'static (Op, &'static str, Fmt, u32, u32, u32) {
    &TABLE[op as usize]
}

pub fn find(name: &str) -> Option<(Op, Fmt)> {
    TABLE.iter().find(|r| r.1 == name).map(|r| (r.0, r.2))
}

impl Ins {
    pub fn new(op: Op, rd: u8, rs1: u8, rs2: u8, imm: i32) -> Ins {
        Ins { op, rd, rs1, rs2, imm }
    }
    pub fn name(&self) -> &'static str {
        row(self.op).1
    }
    pub fn fmt(&self) -> Fmt {
        row(self.op).2
    }
    /// The registers it reads, in one row of 64. `zero` means none.
    pub fn reads(&self) -> [u8; 2] {
        let (a, b) = (self.rs1, self.rs2);
        match self.fmt() {
            Fmt::R | Fmt::Store | Fmt::Branch => [a, b],
            Fmt::I | Fmt::Shift | Fmt::Load | Fmt::Jalr | Fmt::FLoad | Fmt::FX => [a, 0],
            Fmt::FStore => [a, F + b],
            Fmt::FFF | Fmt::XFF => [F + a, F + b],
            Fmt::FF | Fmt::XF => [F + a, 0],
            Fmt::U | Fmt::J | Fmt::Sys => [0, 0],
        }
    }
    /// The register it writes, in one row of 64. `zero` means none.
    pub fn writes(&self) -> u8 {
        match self.fmt() {
            Fmt::Store | Fmt::FStore | Fmt::Branch | Fmt::Sys => 0,
            Fmt::FLoad | Fmt::FFF | Fmt::FF | Fmt::FX => F + self.rd,
            _ => self.rd,
        }
    }
    pub fn stores(&self) -> bool {
        matches!(self.fmt(), Fmt::Store | Fmt::FStore)
    }
    pub fn loads(&self) -> bool {
        matches!(self.fmt(), Fmt::Load | Fmt::FLoad)
    }

    pub fn encode(&self) -> u32 {
        let (_, _, fmt, opc, f3, f7) = *row(self.op);
        let (rd, rs1, rs2) = (self.rd as u32, self.rs1 as u32, self.rs2 as u32);
        let i = self.imm as u32;
        let rounds = opc == 0x53 && f3 == 7;
        let base = opc | if rounds { i & 7 } else { f3 } << 12;
        match fmt {
            Fmt::FFF | Fmt::XFF => base | rd << 7 | rs1 << 15 | rs2 << 20 | f7 << 25,
            Fmt::FF | Fmt::XF | Fmt::FX => base | rd << 7 | rs1 << 15 | (f7 >> 7) << 20 | (f7 & 127) << 25,
            Fmt::R => base | rd << 7 | rs1 << 15 | rs2 << 20 | f7 << 25,
            Fmt::I | Fmt::Load | Fmt::FLoad | Fmt::Jalr => base | rd << 7 | rs1 << 15 | i << 20,
            Fmt::Shift => base | rd << 7 | rs1 << 15 | (i & 31) << 20 | f7 << 25,
            Fmt::Store | Fmt::FStore => base | (i & 31) << 7 | rs1 << 15 | rs2 << 20 | (i >> 5 & 127) << 25,
            Fmt::Branch => {
                base | (i >> 11 & 1) << 7
                    | (i >> 1 & 15) << 8
                    | rs1 << 15
                    | rs2 << 20
                    | (i >> 5 & 63) << 25
                    | (i >> 12 & 1) << 31
            }
            Fmt::U => base | rd << 7 | (i & 0xfffff000),
            Fmt::J => {
                base | rd << 7 | (i & 0xff000) | (i >> 11 & 1) << 20 | (i >> 1 & 1023) << 21 | (i >> 20 & 1) << 31
            }
            Fmt::Sys => match self.op {
                Op::Ebreak => 0x0010_0073,
                Op::Fence => 0x0ff0_000f,
                _ => base,
            },
        }
    }

    pub fn decode(w: u32) -> Option<Ins> {
        let (opc, f3, f7) = (w & 127, w >> 12 & 7, w >> 25);
        let r = TABLE.iter().find(|r| {
            r.3 == opc
                && match r.2 {
                    Fmt::U | Fmt::J => true,
                    Fmt::R | Fmt::Shift => r.4 == f3 && r.5 == f7,
                    Fmt::FFF | Fmt::XFF => (r.4 == f3 || r.4 == 7) && r.5 == f7,
                    Fmt::FF | Fmt::XF | Fmt::FX => (r.4 == f3 || r.4 == 7) && r.5 == f7 | (w >> 20 & 31) << 7,
                    Fmt::Sys => match r.0 {
                        Op::Ecall => w == 0x73,
                        Op::Ebreak => w == 0x0010_0073,
                        _ => f3 == 0,
                    },
                    _ => r.4 == f3,
                }
        })?;
        let s = w as i32;
        let (rd, rs1, rs2) = ((w >> 7 & 31) as u8, (w >> 15 & 31) as u8, (w >> 20 & 31) as u8);
        Some(match r.2 {
            Fmt::R => Ins::new(r.0, rd, rs1, rs2, 0),
            Fmt::FFF | Fmt::XFF => Ins::new(r.0, rd, rs1, rs2, if r.4 == 7 { f3 as i32 } else { 0 }),
            Fmt::FF | Fmt::XF | Fmt::FX => Ins::new(r.0, rd, rs1, 0, if r.4 == 7 { f3 as i32 } else { 0 }),
            Fmt::I | Fmt::Load | Fmt::FLoad | Fmt::Jalr => Ins::new(r.0, rd, rs1, 0, s >> 20),
            Fmt::Shift => Ins::new(r.0, rd, rs1, 0, rs2 as i32),
            Fmt::Store | Fmt::FStore => Ins::new(r.0, 0, rs1, rs2, (s >> 25 << 5) | rd as i32),
            Fmt::Branch => {
                let i = (s >> 31 << 12)
                    | ((w >> 7 & 1) << 11) as i32
                    | ((w >> 25 & 63) << 5) as i32
                    | ((w >> 8 & 15) << 1) as i32;
                Ins::new(r.0, 0, rs1, rs2, i)
            }
            Fmt::U => Ins::new(r.0, rd, 0, 0, (w & 0xfffff000) as i32),
            Fmt::J => {
                let i = (s >> 31 << 20)
                    | (w & 0xff000) as i32
                    | ((w >> 20 & 1) << 11) as i32
                    | ((w >> 21 & 1023) << 1) as i32;
                Ins::new(r.0, rd, 0, 0, i)
            }
            Fmt::Sys => Ins::new(r.0, 0, 0, 0, 0),
        })
    }

    /// Text without symbols; branch targets are absolute addresses.
    pub fn show(&self, pc: u32) -> String {
        let n = self.name();
        let r = |i: u8| REGS[i as usize];
        let f = |i: u8| FREGS[i as usize];
        let round = match self.imm {
            i @ 0..=4 if row(self.op).4 == 7 => format!(", {}", ROUND[i as usize]),
            _ => String::new(),
        };
        match self.fmt() {
            Fmt::FLoad => format!("{n} {}, {}({})", f(self.rd), self.imm, r(self.rs1)),
            Fmt::FStore => format!("{n} {}, {}({})", f(self.rs2), self.imm, r(self.rs1)),
            Fmt::FFF => format!("{n} {}, {}, {}{round}", f(self.rd), f(self.rs1), f(self.rs2)),
            Fmt::XFF => format!("{n} {}, {}, {}", r(self.rd), f(self.rs1), f(self.rs2)),
            Fmt::FF => format!("{n} {}, {}{round}", f(self.rd), f(self.rs1)),
            Fmt::XF => format!("{n} {}, {}{round}", r(self.rd), f(self.rs1)),
            Fmt::FX => format!("{n} {}, {}{round}", f(self.rd), r(self.rs1)),
            Fmt::R => format!("{n} {}, {}, {}", r(self.rd), r(self.rs1), r(self.rs2)),
            Fmt::I | Fmt::Shift => format!("{n} {}, {}, {}", r(self.rd), r(self.rs1), self.imm),
            Fmt::Load | Fmt::Jalr => format!("{n} {}, {}({})", r(self.rd), self.imm, r(self.rs1)),
            Fmt::Store => format!("{n} {}, {}({})", r(self.rs2), self.imm, r(self.rs1)),
            Fmt::Branch => format!("{n} {}, {}, {:#x}", r(self.rs1), r(self.rs2), pc.wrapping_add(self.imm as u32)),
            Fmt::U => format!("{n} {}, {:#x}", r(self.rd), self.imm as u32 >> 12),
            Fmt::J => format!("{n} {}, {:#x}", r(self.rd), pc.wrapping_add(self.imm as u32)),
            Fmt::Sys => n.to_string(),
        }
    }
}

/// Splits a constant for `lui` + `addi`, whose immediate is signed.
pub fn hi_lo(v: i32) -> (i32, i32) {
    let lo = v << 20 >> 20;
    (v.wrapping_sub(lo), lo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_in_enum_order() {
        for (i, r) in TABLE.iter().enumerate() {
            assert_eq!(r.0 as usize, i, "{}", r.1);
        }
    }

    #[test]
    fn decode_undoes_encode() {
        for r in TABLE {
            let imms: &[i32] = match r.2 {
                Fmt::R | Fmt::Sys => &[0],
                Fmt::FFF | Fmt::FF | Fmt::XFF | Fmt::XF | Fmt::FX if r.4 == 7 => &[0, 1, 7],
                Fmt::FFF | Fmt::FF | Fmt::XFF | Fmt::XF | Fmt::FX => &[0],
                Fmt::Shift => &[0, 1, 31],
                Fmt::I | Fmt::Load | Fmt::Store | Fmt::Jalr | Fmt::FLoad | Fmt::FStore => &[0, 1, -1, 2047, -2048],
                Fmt::Branch => &[0, 2, -2, 4094, -4096],
                Fmt::U => &[0, 0x1000, -4096, 0x7ffff000],
                Fmt::J => &[0, 2, -2, 1048574, -1048576],
            };
            for &imm in imms {
                let (rd, rs1, rs2) = match r.2 {
                    Fmt::R | Fmt::FFF | Fmt::XFF => (3, 17, 31),
                    Fmt::Store | Fmt::FStore | Fmt::Branch => (0, 17, 31),
                    Fmt::U | Fmt::J => (3, 0, 0),
                    Fmt::Sys => (0, 0, 0),
                    _ => (3, 17, 0),
                };
                let i = Ins::new(r.0, rd, rs1, rs2, imm);
                assert_eq!(Ins::decode(i.encode()), Some(i), "{}", r.1);
            }
        }
    }

    #[test]
    fn known_words() {
        // From the RISC-V assembler: addi sp,sp,-32 / sw ra,28(sp) / mul a0,a0,a1 / ret.
        assert_eq!(Ins::new(Op::Addi, 2, 2, 0, -32).encode(), 0xfe010113);
        assert_eq!(Ins::new(Op::Sw, 0, 2, 1, 28).encode(), 0x00112e23);
        assert_eq!(Ins::new(Op::Mul, 10, 10, 11, 0).encode(), 0x02b50533);
        assert_eq!(Ins::new(Op::Jalr, 0, 1, 0, 0).encode(), 0x00008067);
    }
}
