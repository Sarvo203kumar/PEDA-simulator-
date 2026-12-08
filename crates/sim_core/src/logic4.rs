//! 4-State Dual-Rail Logic Vector (`Logic4Val`)
//!
//! Binary layout matches IEEE 1800-2023 § 35 DPI-C `svLogicVecVal`.
//! State encoding:
//! - 0: (aval = 0, bval = 0)
//! - 1: (aval = 1, bval = 0)
//! - X: (aval = 1, bval = 1)
//! - Z: (aval = 0, bval = 1)

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Logic4Val {
    pub aval: u64,
    pub bval: u64,
}

impl Logic4Val {
    pub const ZERO: Self = Self { aval: 0, bval: 0 };
    pub const ONE: Self = Self { aval: !0, bval: 0 };
    pub const X: Self = Self { aval: !0, bval: !0 };
    pub const Z: Self = Self { aval: 0, bval: !0 };

    pub const SCALAR_0: Self = Self { aval: 0, bval: 0 };
    pub const SCALAR_1: Self = Self { aval: 1, bval: 0 };
    pub const SCALAR_X: Self = Self { aval: 1, bval: 1 };
    pub const SCALAR_Z: Self = Self { aval: 0, bval: 1 };

    #[inline(always)]
    pub const fn new(aval: u64, bval: u64) -> Self {
        Self { aval, bval }
    }

    #[inline(always)]
    pub const fn scalar_bool(b: bool) -> Self {
        if b {
            Self::SCALAR_1
        } else {
            Self::SCALAR_0
        }
    }

    #[inline(always)]
    pub const fn is_2state(&self) -> bool {
        self.bval == 0
    }

    #[inline(always)]
    pub const fn is_unknown(&self) -> bool {
        self.bval != 0
    }

    #[inline(always)]
    pub const fn is_highz(&self) -> bool {
        (self.aval == 0) && (self.bval != 0)
    }

    /// IEEE 1800 4-State Bitwise NOT
    /// ~0 -> 1, ~1 -> 0, ~X -> X, ~Z -> X
    #[inline(always)]
    pub fn bit_not(&self) -> Self {
        Self {
            aval: (!self.aval) | self.bval,
            bval: self.bval,
        }
    }

    /// IEEE 1800 4-State Bitwise AND
    /// 0 & any = 0; 1 & 1 = 1; 1 & X/Z = X; X/Z & X/Z = X
    #[inline(always)]
    pub fn bit_and(&self, other: &Self) -> Self {
        let zero = (!self.aval & !self.bval) | (!other.aval & !other.bval);
        let b = (self.bval | other.bval) & !zero;
        let a = ((self.aval & other.aval) | b) & !zero;
        Self { aval: a, bval: b }
    }

    /// IEEE 1800 4-State Bitwise OR
    /// 1 | any = 1; 0 | 0 = 0; 0 | X/Z = X; X/Z | X/Z = X
    #[inline(always)]
    pub fn bit_or(&self, other: &Self) -> Self {
        let one = (self.aval & !self.bval) | (other.aval & !other.bval);
        let b = (self.bval | other.bval) & !one;
        let a = one | b;
        Self { aval: a, bval: b }
    }

    /// IEEE 1800 4-State Bitwise XOR
    /// 0 ^ 0 = 0, 0 ^ 1 = 1, 1 ^ 1 = 0; any X/Z operand -> X
    #[inline(always)]
    pub fn bit_xor(&self, other: &Self) -> Self {
        let has_unknown = self.bval | other.bval;
        let a = (self.aval ^ other.aval) | has_unknown;
        let b = has_unknown;
        Self { aval: a, bval: b }
    }

    /// Construct 2-state vector from u64
    #[inline(always)]
    pub const fn from_u64(val: u64) -> Self {
        Self { aval: val, bval: 0 }
    }

    /// Extract 2-state u64 value if no unknown/high-Z bits
    #[inline(always)]
    pub const fn to_u64(&self) -> Option<u64> {
        if self.bval == 0 {
            Some(self.aval)
        } else {
            None
        }
    }
}
