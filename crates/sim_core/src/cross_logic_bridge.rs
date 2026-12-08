//! # Cross-Language Boundary Logic Type Bridge
//!
//! Provides bidirectional, high-performance logic translation between:
//! - IEEE 1164 9-state logic (`StdLogic`, `Logic9Vec`) used in VHDL.
//! - IEEE 1800 4-state dual-rail logic (`Logic4Val`) used in SystemVerilog.
//!
//! Mapping Semantics:
//! - VHDL '0', 'L' -> SV 1'b0
//! - VHDL '1', 'H' -> SV 1'b1
//! - VHDL 'Z'      -> SV 1'bz
//! - VHDL 'U', 'X', 'W', '-' -> SV 1'bx
//!
//! - SV 1'b0 -> VHDL '0'
//! - SV 1'b1 -> VHDL '1'
//! - SV 1'bz -> VHDL 'Z'
//! - SV 1'bx -> VHDL 'X'

use crate::logic4::Logic4Val;
use crate::logic9::{Logic9Vec, StdLogic};

pub struct CrossLogicBridge;

impl CrossLogicBridge {
    /// Translates an IEEE 1164 9-state scalar into an IEEE 1800 4-state dual-rail scalar.
    #[inline(always)]
    pub fn std_logic_to_logic4(s: StdLogic) -> Logic4Val {
        match s {
            StdLogic::Zero | StdLogic::L => Logic4Val::SCALAR_0,
            StdLogic::One | StdLogic::H => Logic4Val::SCALAR_1,
            StdLogic::Z => Logic4Val::SCALAR_Z,
            StdLogic::U | StdLogic::X | StdLogic::W | StdLogic::DontCare => Logic4Val::SCALAR_X,
        }
    }

    /// Translates an IEEE 1800 4-state dual-rail scalar into an IEEE 1164 9-state scalar.
    #[inline(always)]
    pub fn logic4_to_std_logic(l: Logic4Val) -> StdLogic {
        let a = l.aval & 1;
        let b = l.bval & 1;
        match (a, b) {
            (0, 0) => StdLogic::Zero,
            (1, 0) => StdLogic::One,
            (0, 1) => StdLogic::Z,
            _ => StdLogic::X,
        }
    }

    /// Translates a VHDL `std_logic_vector` (`Logic9Vec`) into a packed SystemVerilog `Logic4Val` (up to 64 bits).
    pub fn vec9_to_logic4(vec9: &Logic9Vec) -> Logic4Val {
        let mut aval = 0u64;
        let mut bval = 0u64;
        let width = vec9.elements.len().min(64);

        for i in 0..width {
            let shift = (width - 1 - i) as u64;
            match vec9.elements[i] {
                StdLogic::Zero | StdLogic::L => {
                    // aval = 0, bval = 0
                }
                StdLogic::One | StdLogic::H => {
                    aval |= 1u64 << shift;
                    // bval = 0
                }
                StdLogic::Z => {
                    bval |= 1u64 << shift;
                }
                StdLogic::U | StdLogic::X | StdLogic::W | StdLogic::DontCare => {
                    aval |= 1u64 << shift;
                    bval |= 1u64 << shift;
                }
            }
        }

        Logic4Val { aval, bval }
    }

    /// Translates a packed SystemVerilog `Logic4Val` into a VHDL `Logic9Vec` with the given bit width.
    pub fn logic4_to_vec9(l4: Logic4Val, width: usize) -> Logic9Vec {
        let mut elements = Vec::with_capacity(width);
        for i in (0..width).rev() {
            let a = (l4.aval >> i) & 1;
            let b = (l4.bval >> i) & 1;
            let std = match (a, b) {
                (0, 0) => StdLogic::Zero,
                (1, 0) => StdLogic::One,
                (0, 1) => StdLogic::Z,
                _ => StdLogic::X,
            };
            elements.push(std);
        }
        Logic9Vec { elements }
    }
}
