//! Arbitrary-width (>64-bit) 4-state logic vector (`WideLogic4Val`).
//!
//! Stored in a sparse side-table on `StagedNetlistEngine` so the 1..64-bit
//! `Logic4Val` fast path remains 16-byte `Copy` with zero overhead.

use crate::logic4::Logic4Val;

#[inline]
fn word_mask(bits: u32) -> u64 {
    if bits >= 64 {
        u64::MAX
    } else if bits == 0 {
        0
    } else {
        (1u64 << bits) - 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WideLogic4Val {
    /// LSB-first 64-bit chunks: `words[0]` holds bits `[63:0]`.
    pub words: Vec<Logic4Val>,
    pub width: u32,
}

impl WideLogic4Val {
    pub fn word_count(width: u32) -> usize {
        ((width.max(1) as usize) + 63) / 64
    }

    pub fn zero(width: u32) -> Self {
        let w = width.max(1);
        Self {
            words: vec![Logic4Val::ZERO; Self::word_count(w)],
            width: w,
        }
    }

    pub fn all_x(width: u32) -> Self {
        let w = width.max(1);
        let mut out = Self {
            words: vec![Logic4Val::X; Self::word_count(w)],
            width: w,
        };
        out.truncate();
        out
    }

    pub fn from_logic4(v: Logic4Val, width: u32) -> Self {
        let w = width.max(1);
        let mut words = vec![Logic4Val::ZERO; Self::word_count(w)];
        words[0] = v;
        let mut out = Self { words, width: w };
        out.truncate();
        out
    }

    pub fn from_words(mut words: Vec<Logic4Val>, width: u32) -> Self {
        let w = width.max(1);
        let needed = Self::word_count(w);
        words.resize(needed, Logic4Val::ZERO);
        let mut out = Self { words, width: w };
        out.truncate();
        out
    }

    #[inline]
    pub fn low64(&self) -> Logic4Val {
        self.words.first().copied().unwrap_or(Logic4Val::ZERO)
    }

    pub fn truncate(&mut self) {
        let w = self.width.max(1);
        let needed = Self::word_count(w);
        self.words.resize(needed, Logic4Val::ZERO);
        let rem = w % 64;
        if rem != 0 {
            let m = word_mask(rem);
            if let Some(last) = self.words.last_mut() {
                last.aval &= m;
                last.bval &= m;
            }
        }
    }

    #[inline]
    pub fn get_bit(&self, idx: usize) -> (u64, u64) {
        let wi = idx / 64;
        let bi = idx % 64;
        if let Some(w) = self.words.get(wi) {
            ((w.aval >> bi) & 1, (w.bval >> bi) & 1)
        } else {
            (0, 0)
        }
    }

    #[inline]
    pub fn set_bit(&mut self, idx: usize, a: u64, b: u64) {
        let wi = idx / 64;
        let bi = idx % 64;
        if let Some(w) = self.words.get_mut(wi) {
            let m = 1u64 << bi;
            w.aval = (w.aval & !m) | ((a & 1) << bi);
            w.bval = (w.bval & !m) | ((b & 1) << bi);
        }
    }

    pub fn slice(&self, lsb: usize, width: usize) -> Self {
        let out_w = width.max(1) as u32;
        let mut out = Self::zero(out_w);
        if lsb % 64 == 0 {
            let start_w = lsb / 64;
            for (dst_i, dst_w) in out.words.iter_mut().enumerate() {
                if let Some(src_w) = self.words.get(start_w + dst_i) {
                    *dst_w = *src_w;
                }
            }
            out.truncate();
            return out;
        }
        let word_shift = lsb / 64;
        let bit_shift = lsb % 64;
        for i in 0..out.words.len() {
            let lo = self.words.get(word_shift + i).copied().unwrap_or(Logic4Val::ZERO);
            let hi = self
                .words
                .get(word_shift + i + 1)
                .copied()
                .unwrap_or(Logic4Val::ZERO);
            out.words[i] = Logic4Val::new(
                (lo.aval >> bit_shift) | (hi.aval << (64 - bit_shift)),
                (lo.bval >> bit_shift) | (hi.bval << (64 - bit_shift)),
            );
        }
        out.truncate();
        out
    }

    pub fn write_slice(&mut self, lsb: usize, width: usize, val: &Self) {
        let max_bits = self.width as usize;
        let n = width.min(max_bits.saturating_sub(lsb));
        for i in 0..n {
            let (a, b) = val.get_bit(i);
            self.set_bit(lsb + i, a, b);
        }
        self.truncate();
    }

    pub fn case_eq(&self, other: &Self) -> bool {
        let n = self.words.len().max(other.words.len());
        for i in 0..n {
            let a = self.words.get(i).copied().unwrap_or(Logic4Val::ZERO);
            let b = other.words.get(i).copied().unwrap_or(Logic4Val::ZERO);
            if a != b {
                return false;
            }
        }
        true
    }

    pub fn eq_4state(&self, other: &Self) -> Logic4Val {
        let n = self.words.len().max(other.words.len());
        let mut any_diff = false;
        let mut any_unknown = false;
        for i in 0..n {
            let a = self.words.get(i).copied().unwrap_or(Logic4Val::ZERO);
            let b = other.words.get(i).copied().unwrap_or(Logic4Val::ZERO);
            if a.bval != 0 || b.bval != 0 {
                any_unknown = true;
            }
            if ((a.aval ^ b.aval) & !a.bval & !b.bval) != 0 {
                any_diff = true;
            }
        }
        if any_diff {
            Logic4Val::SCALAR_0
        } else if any_unknown {
            Logic4Val::SCALAR_X
        } else {
            Logic4Val::SCALAR_1
        }
    }

    pub fn to_hex_string(&self) -> String {
        let w = self.width.max(1) as usize;
        let nibbles = (w + 3) / 4;
        let mut out = String::with_capacity(nibbles);
        for ni in (0..nibbles).rev() {
            let base = ni * 4;
            let mut a_nib = 0u8;
            let mut b_nib = 0u8;
            for b in 0..4 {
                if base + b < w {
                    let (av, bv) = self.get_bit(base + b);
                    a_nib |= (av as u8) << b;
                    b_nib |= (bv as u8) << b;
                }
            }
            if b_nib == 0 {
                out.push(std::char::from_digit(a_nib as u32, 16).unwrap_or('0'));
            } else if b_nib == 0xF && a_nib == 0xF {
                out.push('x');
            } else if b_nib == 0xF && a_nib == 0 {
                out.push('z');
            } else if (a_nib & b_nib) != 0 {
                out.push('X');
            } else {
                out.push('Z');
            }
        }
        out
    }

    pub fn to_bin_string(&self) -> String {
        let w = self.width.max(1) as usize;
        let mut out = String::with_capacity(w);
        for i in (0..w).rev() {
            let (a, b) = self.get_bit(i);
            out.push(match (a, b) {
                (0, 0) => '0',
                (1, 0) => '1',
                (1, 1) => 'x',
                _ => 'z',
            });
        }
        out
    }
}
