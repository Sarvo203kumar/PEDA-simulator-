//! Constant-Time 1-Bit Scalar Normalized Reductions
//!
//! Implements IEEE 1800-2023 § 11.4.9 reduction operators:
//! - Reduction OR  (`|A`)
//! - Reduction AND (`&A`)
//! - Reduction XOR (`^A`)
//! Strictly normalizes the multi-bit vector to a 1-bit scalar result in O(1) constant time.

use crate::logic4::Logic4Val;

/// Normalized constant-time Reduction OR (`|A`)
#[inline]
pub fn reduction_or(val: &Logic4Val, mask: u64) -> Logic4Val {
    let masked_a = val.aval & mask;
    let masked_b = val.bval & mask;
    let has_one = (masked_a & !masked_b) != 0;
    if has_one {
        Logic4Val::SCALAR_1
    } else if masked_b != 0 {
        Logic4Val::SCALAR_X
    } else {
        Logic4Val::SCALAR_0
    }
}

/// Normalized constant-time Reduction AND (`&A`)
#[inline]
pub fn reduction_and(val: &Logic4Val, mask: u64) -> Logic4Val {
    let masked_a = val.aval & mask;
    let masked_b = val.bval & mask;
    let has_zero = (!masked_a & !masked_b) & mask;
    if has_zero != 0 {
        Logic4Val::SCALAR_0
    } else if masked_b != 0 {
        Logic4Val::SCALAR_X
    } else {
        Logic4Val::SCALAR_1
    }
}

/// Normalized constant-time Reduction XOR (`^A`)
#[inline]
pub fn reduction_xor(val: &Logic4Val, mask: u64) -> Logic4Val {
    let masked_a = val.aval & mask;
    let masked_b = val.bval & mask;
    if masked_b != 0 {
        Logic4Val::SCALAR_X
    } else {
        let ones = masked_a.count_ones();
        if ones % 2 == 1 {
            Logic4Val::SCALAR_1
        } else {
            Logic4Val::SCALAR_0
        }
    }
}
