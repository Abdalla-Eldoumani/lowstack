//! Floating point: what the F and D instructions do, and how such a number is written.

use crate::findings::Finding;
use crate::isa::{Fmt, Ins, Op, DYN, TO_ZERO};
use crate::machine::{Res, Run};
use crate::program::Meta;
use crate::Lang;

/// The upper half of a register that holds a float.
const BOX: u64 = 0xffff_ffff << 32;

/// The one NaN that RISC-V hands out. Its sign bit is clear, so it prints as `nan`.
fn clean(v: f64) -> f64 {
    if v.is_nan() {
        f64::from_bits(0x7ff8 << 48)
    } else {
        v
    }
}

fn rounded(v: f64, how: i32) -> f64 {
    match how {
        TO_ZERO => v.trunc(),
        2 => v.floor(),
        3 => v.ceil(),
        4 => v.round(),
        _ => v.round_ties_even(),
    }
}

/// The smaller of two numbers. A NaN loses, and -0 is smaller than 0.
fn least(x: f64, y: f64) -> f64 {
    if x < y || y.is_nan() || x == y && x.is_sign_negative() {
        x
    } else {
        y
    }
}

/// The shortest text that reads back as the same number, always recognizable as one with a fraction.
pub fn show_real(v: f64, single: bool) -> String {
    match v {
        v if v.is_nan() => "nan".into(),
        v if single => format!("{:?}", v as f32),
        v => format!("{v:?}"),
    }
}

impl Run {
    /// What a floating-point register holds, and whether it is a float rather than a double.
    pub fn real(&self, r: u8) -> (f64, bool) {
        let v = self.freg(r);
        if v & BOX == BOX {
            (f32::from_bits(v as u32) as f64, true)
        } else {
            (f64::from_bits(v), false)
        }
    }

    /// What is in a floating-point register, written as C writes it.
    pub fn show_freg(&self, r: u8) -> String {
        let (v, single) = self.real(r);
        show_real(v, single)
    }

    pub(crate) fn set_real(&mut self, r: u8, v: f64, single: bool) {
        let v = clean(v);
        self.set_freg(r, if single { BOX | (v as f32).to_bits() as u64 } else { v.to_bits() });
    }

    pub(crate) fn float(&mut self, ins: Ins, at: u32, obj: u32, m: Meta) -> Res<()> {
        use Op::*;
        let Ins { op, rd, rs1, rs2, imm } = ins;
        match op {
            Flw | Fld => {
                self.check(at, if op == Flw { 4 } else { 8 }, false, obj, rs1, m)?;
                let v = if op == Flw { BOX | self.peek(at, 4) as u64 } else { self.peek_wide(at) };
                self.set_freg(rd, v);
                return Ok(());
            }
            Fsw | Fsd => {
                let size = if op == Fsw { 4 } else { 8 };
                if self.may_store(at, size, obj, rs1, m)? {
                    let v = self.freg(rs2);
                    if op == Fsw {
                        self.write(at, 4, v as u32, 0);
                    } else {
                        self.write_wide(at, v);
                    }
                }
                return Ok(());
            }
            _ => {}
        }
        let floats = (FaddS as usize..=FmvWX as usize).contains(&(op as usize));
        let (from_float, to_float) = (floats || op == FcvtDS, floats || op == FcvtSD);
        let bits = |i: u8| self.freg(i) | if from_float { BOX } else { 0 };
        let number = |v: u64| if from_float { f32::from_bits(v as u32) as f64 } else { f64::from_bits(v) };
        let (p, q) = (bits(rs1), bits(rs2));
        let (x, y) = (number(p), number(q));
        let a = self.reg(rs1);
        let sign = if from_float { 1 << 31 } else { 1 << 63 };
        // Every float is a double too, and one operation on doubles, rounded once more, gives
        // exactly what the same operation on floats would.
        let real = match op {
            FaddS | FaddD => x + y,
            FsubS | FsubD => x - y,
            FmulS | FmulD => x * y,
            FdivS | FdivD => x / y,
            FsqrtS | FsqrtD => x.sqrt(),
            FminS | FminD => least(x, y),
            FmaxS | FmaxD => -least(-x, -y),
            FcvtSW | FcvtDW => a as i32 as f64,
            FcvtSWu | FcvtDWu => a as f64,
            FcvtSD | FcvtDS => x,
            FsgnjS | FsgnjD => return self.done_f(rd, p & !sign | q & sign),
            FsgnjnS | FsgnjnD => return self.done_f(rd, p & !sign | !q & sign),
            FsgnjxS | FsgnjxD => return self.done_f(rd, p ^ q & sign),
            FmvWX => return self.done_f(rd, BOX | a as u64),
            _ => {
                let v = match op {
                    FmvXW => p as u32,
                    FeqS | FeqD => (x == y) as u32,
                    FltS | FltD => (x < y) as u32,
                    FleS | FleD => (x <= y) as u32,
                    FcvtWuS | FcvtWuD => {
                        let v = rounded(x, imm);
                        self.must_fit(x, (0.0..=u32::MAX as f64).contains(&v), "an unsigned int", m);
                        if v.is_nan() {
                            u32::MAX
                        } else {
                            v as u32
                        }
                    }
                    _ => {
                        let v = rounded(x, imm);
                        self.must_fit(x, (i32::MIN as f64..=i32::MAX as f64).contains(&v), "an int", m);
                        if v.is_nan() {
                            i32::MAX as u32
                        } else {
                            v as i32 as u32
                        }
                    }
                };
                self.set_reg(rd, v, 0);
                return Ok(());
            }
        };
        debug_assert!(matches!(ins.fmt(), Fmt::FFF | Fmt::FF | Fmt::FX) && (0..=DYN).contains(&imm));
        self.set_real(rd, real, to_float);
        Ok(())
    }

    fn done_f(&mut self, rd: u8, v: u64) -> Res<()> {
        self.set_freg(rd, v);
        Ok(())
    }

    fn must_fit(&mut self, v: f64, fits: bool, what: &str, m: Meta) {
        if fits || self.p.lang == Lang::Asm {
            return;
        }
        let detail = "C promises nothing about this case. This machine gives the nearest number that does fit, and an Intel chip gives -2147483648.";
        let message = format!("{} does not fit in {what}.", show_real(v, false));
        self.report(Finding::error("overflow", message, detail.into()), m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_short_and_with_a_point() {
        let all = [(0.1, "0.1"), (3.0, "3.0"), (1e21, "1e21"), (f64::INFINITY, "inf"), (-0.0, "-0.0")];
        for (v, text) in all {
            assert_eq!(show_real(v, false), text);
        }
        assert_eq!(show_real(0.1f32 as f64, true), "0.1");
    }

    #[test]
    fn halves_go_where_the_mode_says() {
        for (how, want) in [(0, -2.0), (1, -2.0), (2, -3.0), (3, -2.0), (4, -3.0), (DYN, -2.0)] {
            assert_eq!(rounded(-2.5, how), want, "mode {how}");
        }
    }
}
