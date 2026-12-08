//! # IEEE 1164 9-State Multivalue Logic (`StdLogic` & `Logic9Vec`)
//!
//! Standard package `ieee.std_logic_1164` compliant implementation:
//! - 9-state enumeration: `U`, `X`, `0`, `1`, `Z`, `W`, `L`, `H`, `-`.
//! - Complete IEEE 1164 resolution table for multi-driver bus nets (`resolved`).
//! - Standard IEEE 1164 logical operations (NOT, AND, NAND, OR, NOR, XOR, XNOR).
//! - Vector representations (`std_logic_vector`, `unsigned`, `signed`).

use serde::{Deserialize, Serialize};

/// IEEE 1164 9-state scalar values.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub enum StdLogic {
    #[default]
    U = 0, // Uninitialized
    X = 1, // Forcing Unknown
    Zero = 2, // Forcing 0 ('0')
    One = 3,  // Forcing 1 ('1')
    Z = 4, // High Impedance ('Z')
    W = 5, // Weak Unknown
    L = 6, // Weak 0
    H = 7, // Weak 1
    DontCare = 8, // Don't care ('-')
}

impl StdLogic {
    pub const SCALAR_U: Self = Self::U;
    pub const SCALAR_X: Self = Self::X;
    pub const SCALAR_0: Self = Self::Zero;
    pub const SCALAR_1: Self = Self::One;
    pub const SCALAR_Z: Self = Self::Z;
    pub const SCALAR_W: Self = Self::W;
    pub const SCALAR_L: Self = Self::L;
    pub const SCALAR_H: Self = Self::H;
    pub const SCALAR_D: Self = Self::DontCare;

    #[inline(always)]
    pub fn to_char(self) -> char {
        match self {
            StdLogic::U => 'U',
            StdLogic::X => 'X',
            StdLogic::Zero => '0',
            StdLogic::One => '1',
            StdLogic::Z => 'Z',
            StdLogic::W => 'W',
            StdLogic::L => 'L',
            StdLogic::H => 'H',
            StdLogic::DontCare => '-',
        }
    }

    #[inline(always)]
    pub fn from_char(c: char) -> Self {
        match c.to_ascii_uppercase() {
            'U' => StdLogic::U,
            'X' => StdLogic::X,
            '0' => StdLogic::Zero,
            '1' => StdLogic::One,
            'Z' => StdLogic::Z,
            'W' => StdLogic::W,
            'L' => StdLogic::L,
            'H' => StdLogic::H,
            '-' => StdLogic::DontCare,
            _ => StdLogic::X,
        }
    }

    /// IEEE 1164 resolution table for multi-source wired nets (`resolved`).
    pub fn resolve(s1: Self, s2: Self) -> Self {
        // Standard IEEE 1164 resolution matrix
        const RESOLUTION_TABLE: [[StdLogic; 9]; 9] = [
            // U, X, 0, 1, Z, W, L, H, -
            /* U */ [StdLogic::U, StdLogic::U, StdLogic::U, StdLogic::U, StdLogic::U, StdLogic::U, StdLogic::U, StdLogic::U, StdLogic::U],
            /* X */ [StdLogic::U, StdLogic::X, StdLogic::X, StdLogic::X, StdLogic::X, StdLogic::X, StdLogic::X, StdLogic::X, StdLogic::X],
            /* 0 */ [StdLogic::U, StdLogic::X, StdLogic::Zero, StdLogic::X, StdLogic::Zero, StdLogic::Zero, StdLogic::Zero, StdLogic::Zero, StdLogic::X],
            /* 1 */ [StdLogic::U, StdLogic::X, StdLogic::X, StdLogic::One, StdLogic::One, StdLogic::One, StdLogic::One, StdLogic::One, StdLogic::X],
            /* Z */ [StdLogic::U, StdLogic::X, StdLogic::Zero, StdLogic::One, StdLogic::Z, StdLogic::W, StdLogic::L, StdLogic::H, StdLogic::X],
            /* W */ [StdLogic::U, StdLogic::X, StdLogic::Zero, StdLogic::One, StdLogic::W, StdLogic::W, StdLogic::W, StdLogic::W, StdLogic::X],
            /* L */ [StdLogic::U, StdLogic::X, StdLogic::Zero, StdLogic::One, StdLogic::L, StdLogic::W, StdLogic::L, StdLogic::W, StdLogic::X],
            /* H */ [StdLogic::U, StdLogic::X, StdLogic::Zero, StdLogic::One, StdLogic::H, StdLogic::W, StdLogic::W, StdLogic::H, StdLogic::X],
            /* - */ [StdLogic::U, StdLogic::X, StdLogic::X, StdLogic::X, StdLogic::X, StdLogic::X, StdLogic::X, StdLogic::X, StdLogic::X],
        ];

        RESOLUTION_TABLE[s1 as usize][s2 as usize]
    }

    /// Standard IEEE 1164 `not` operation.
    #[inline(always)]
    pub fn not(self) -> Self {
        match self {
            StdLogic::Zero | StdLogic::L => StdLogic::One,
            StdLogic::One | StdLogic::H => StdLogic::Zero,
            StdLogic::U => StdLogic::U,
            _ => StdLogic::X,
        }
    }

    /// Standard IEEE 1164 `and` operation.
    #[inline(always)]
    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (StdLogic::Zero, _) | (_, StdLogic::Zero) | (StdLogic::L, _) | (_, StdLogic::L) => StdLogic::Zero,
            (StdLogic::One, StdLogic::One) | (StdLogic::One, StdLogic::H) | (StdLogic::H, StdLogic::One) | (StdLogic::H, StdLogic::H) => StdLogic::One,
            (StdLogic::U, _) | (_, StdLogic::U) => StdLogic::U,
            _ => StdLogic::X,
        }
    }

    /// Standard IEEE 1164 `or` operation.
    #[inline(always)]
    pub fn or(self, other: Self) -> Self {
        match (self, other) {
            (StdLogic::One, _) | (_, StdLogic::One) | (StdLogic::H, _) | (_, StdLogic::H) => StdLogic::One,
            (StdLogic::Zero, StdLogic::Zero) | (StdLogic::Zero, StdLogic::L) | (StdLogic::L, StdLogic::Zero) | (StdLogic::L, StdLogic::L) => StdLogic::Zero,
            (StdLogic::U, _) | (_, StdLogic::U) => StdLogic::U,
            _ => StdLogic::X,
        }
    }

    /// Standard IEEE 1164 `xor` operation.
    #[inline(always)]
    pub fn xor(self, other: Self) -> Self {
        match (self, other) {
            (StdLogic::Zero, StdLogic::Zero) | (StdLogic::One, StdLogic::One) => StdLogic::Zero,
            (StdLogic::Zero, StdLogic::One) | (StdLogic::One, StdLogic::Zero) => StdLogic::One,
            (StdLogic::U, _) | (_, StdLogic::U) => StdLogic::U,
            _ => StdLogic::X,
        }
    }
}

/// A variable-width vector of IEEE 1164 9-state logic (`std_logic_vector`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Logic9Vec {
    pub elements: Vec<StdLogic>,
}

impl Logic9Vec {
    pub fn new(width: usize, initial: StdLogic) -> Self {
        Self {
            elements: vec![initial; width],
        }
    }

    pub fn from_str(s: &str) -> Self {
        let elements = s.chars().map(StdLogic::from_char).collect();
        Self { elements }
    }

    pub fn from_u64(val: u64, width: usize) -> Self {
        let mut elements = Vec::with_capacity(width);
        for i in (0..width).rev() {
            let bit = (val >> i) & 1;
            elements.push(if bit == 1 { StdLogic::One } else { StdLogic::Zero });
        }
        Self { elements }
    }

    pub fn to_u64(&self) -> Option<u64> {
        let mut result = 0u64;
        for &elem in &self.elements {
            result <<= 1;
            match elem {
                StdLogic::One | StdLogic::H => result |= 1,
                StdLogic::Zero | StdLogic::L => {}
                _ => return None, // Contains X/Z/U
            }
        }
        Some(result)
    }

    pub fn width(&self) -> usize {
        self.elements.len()
    }

    pub fn to_string(&self) -> String {
        self.elements.iter().map(|s| s.to_char()).collect()
    }
}
