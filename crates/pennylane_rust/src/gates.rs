//! Quantum Logic Gates & Parallelized Vectorized Application Kernels.

use crate::statevector::AlignedStateVector;
use diff_photonic_core::Complex;
use rayon::prelude::*;
use std::f64::consts::PI;

/// Represents an abstract quantum gate with parameters and target wires.
#[derive(Clone, Debug, PartialEq)]
pub enum Gate {
    // Single Qubit
    PauliX { wire: usize },
    PauliY { wire: usize },
    PauliZ { wire: usize },
    Hadamard { wire: usize },
    S { wire: usize },
    T { wire: usize },
    PhaseShift { wire: usize, phi: f64 },
    RX { wire: usize, theta: f64 },
    RY { wire: usize, theta: f64 },
    RZ { wire: usize, theta: f64 },
    Rot { wire: usize, phi: f64, theta: f64, omega: f64 },

    // Two Qubit
    CNOT { control: usize, target: usize },
    CY { control: usize, target: usize },
    CZ { control: usize, target: usize },
    SWAP { wire0: usize, wire1: usize },
    ISWAP { wire0: usize, wire1: usize },
    CRX { control: usize, target: usize, theta: f64 },
    CRY { control: usize, target: usize, theta: f64 },
    CRZ { control: usize, target: usize, theta: f64 },
    ControlledPhaseShift { control: usize, target: usize, phi: f64 },
    IsingXX { wire0: usize, wire1: usize, theta: f64 },
    IsingYY { wire0: usize, wire1: usize, theta: f64 },
    IsingZZ { wire0: usize, wire1: usize, theta: f64 },

    // Multi-Qubit
    Toffoli { control0: usize, control1: usize, target: usize },
}

impl Gate {
    /// Applies the gate to the given state vector in place.
    pub fn apply(&self, sv: &mut AlignedStateVector) {
        match *self {
            Gate::PauliX { wire } => apply_pauli_x(sv, wire),
            Gate::PauliY { wire } => apply_pauli_y(sv, wire),
            Gate::PauliZ { wire } => apply_pauli_z(sv, wire),
            Gate::Hadamard { wire } => apply_hadamard(sv, wire),
            Gate::S { wire } => apply_s(sv, wire),
            Gate::T { wire } => apply_t(sv, wire),
            Gate::PhaseShift { wire, phi } => apply_phase_shift(sv, wire, phi),
            Gate::RX { wire, theta } => apply_rx(sv, wire, theta),
            Gate::RY { wire, theta } => apply_ry(sv, wire, theta),
            Gate::RZ { wire, theta } => apply_rz(sv, wire, theta),
            Gate::Rot { wire, phi, theta, omega } => apply_rot(sv, wire, phi, theta, omega),

            Gate::CNOT { control, target } => apply_cnot(sv, control, target),
            Gate::CY { control, target } => apply_cy(sv, control, target),
            Gate::CZ { control, target } => apply_cz(sv, control, target),
            Gate::SWAP { wire0, wire1 } => apply_swap(sv, wire0, wire1),
            Gate::ISWAP { wire0, wire1 } => apply_iswap(sv, wire0, wire1),
            Gate::CRX { control, target, theta } => apply_crx(sv, control, target, theta),
            Gate::CRY { control, target, theta } => apply_cry(sv, control, target, theta),
            Gate::CRZ { control, target, theta } => apply_crz(sv, control, target, theta),
            Gate::ControlledPhaseShift { control, target, phi } => {
                apply_controlled_phase_shift(sv, control, target, phi)
            }
            Gate::IsingXX { wire0, wire1, theta } => apply_ising_xx(sv, wire0, wire1, theta),
            Gate::IsingYY { wire0, wire1, theta } => apply_ising_yy(sv, wire0, wire1, theta),
            Gate::IsingZZ { wire0, wire1, theta } => apply_ising_zz(sv, wire0, wire1, theta),

            Gate::Toffoli { control0, control1, target } => {
                apply_toffoli(sv, control0, control1, target)
            }
        }
    }
}

// ============================================================================
// Single Qubit Matrix Application Engine
// ============================================================================

pub fn apply_single_qubit_unitary(
    sv: &mut AlignedStateVector,
    target_wire: usize,
    u00: Complex,
    u01: Complex,
    u10: Complex,
    u11: Complex,
) {
    let bit_mask = 1usize << target_wire;
    let half_len = sv.len() >> 1;
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..half_len).into_par_iter().for_each(|i| {
        let low = i & (bit_mask - 1);
        let high = (i & !(bit_mask - 1)) << 1;
        let k0 = high | low;
        let k1 = k0 | bit_mask;

        unsafe {
            let ptr = ptr_addr as *mut Complex;
            let c0 = *ptr.add(k0);
            let c1 = *ptr.add(k1);

            *ptr.add(k0) = u00 * c0 + u01 * c1;
            *ptr.add(k1) = u10 * c0 + u11 * c1;
        }
    });
}

#[inline]
pub fn apply_pauli_x(sv: &mut AlignedStateVector, wire: usize) {
    let bit_mask = 1usize << wire;
    let half_len = sv.len() >> 1;
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..half_len).into_par_iter().for_each(|i| {
        let low = i & (bit_mask - 1);
        let high = (i & !(bit_mask - 1)) << 1;
        let k0 = high | low;
        let k1 = k0 | bit_mask;

        unsafe {
            let ptr = ptr_addr as *mut Complex;
            let tmp = *ptr.add(k0);
            *ptr.add(k0) = *ptr.add(k1);
            *ptr.add(k1) = tmp;
        }
    });
}

#[inline]
pub fn apply_pauli_y(sv: &mut AlignedStateVector, wire: usize) {
    let bit_mask = 1usize << wire;
    let half_len = sv.len() >> 1;
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..half_len).into_par_iter().for_each(|i| {
        let low = i & (bit_mask - 1);
        let high = (i & !(bit_mask - 1)) << 1;
        let k0 = high | low;
        let k1 = k0 | bit_mask;

        unsafe {
            let ptr = ptr_addr as *mut Complex;
            let c0 = *ptr.add(k0);
            let c1 = *ptr.add(k1);

            *ptr.add(k0) = -Complex::I * c1;
            *ptr.add(k1) = Complex::I * c0;
        }
    });
}

#[inline]
pub fn apply_pauli_z(sv: &mut AlignedStateVector, wire: usize) {
    let bit_mask = 1usize << wire;
    let half_len = sv.len() >> 1;
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..half_len).into_par_iter().for_each(|i| {
        let low = i & (bit_mask - 1);
        let high = (i & !(bit_mask - 1)) << 1;
        let k1 = (high | low) | bit_mask;

        unsafe {
            let ptr = ptr_addr as *mut Complex;
            let c1 = *ptr.add(k1);
            *ptr.add(k1) = -c1;
        }
    });
}

#[inline]
pub fn apply_hadamard(sv: &mut AlignedStateVector, wire: usize) {
    let inv_sqrt2 = 1.0 / std::f64::consts::SQRT_2;
    let h = Complex::new(inv_sqrt2, 0.0);
    apply_single_qubit_unitary(sv, wire, h, h, h, -h);
}

#[inline]
pub fn apply_s(sv: &mut AlignedStateVector, wire: usize) {
    apply_single_qubit_unitary(sv, wire, Complex::ONE, Complex::ZERO, Complex::ZERO, Complex::I);
}

#[inline]
pub fn apply_t(sv: &mut AlignedStateVector, wire: usize) {
    let phase = Complex::exp_i(PI / 4.0);
    apply_single_qubit_unitary(sv, wire, Complex::ONE, Complex::ZERO, Complex::ZERO, phase);
}

#[inline]
pub fn apply_phase_shift(sv: &mut AlignedStateVector, wire: usize, phi: f64) {
    let phase = Complex::exp_i(phi);
    apply_single_qubit_unitary(sv, wire, Complex::ONE, Complex::ZERO, Complex::ZERO, phase);
}

#[inline]
pub fn apply_rx(sv: &mut AlignedStateVector, wire: usize, theta: f64) {
    let half_theta = theta * 0.5;
    let c = Complex::new(half_theta.cos(), 0.0);
    let s = Complex::new(0.0, -half_theta.sin());
    apply_single_qubit_unitary(sv, wire, c, s, s, c);
}

#[inline]
pub fn apply_ry(sv: &mut AlignedStateVector, wire: usize, theta: f64) {
    let half_theta = theta * 0.5;
    let c = Complex::new(half_theta.cos(), 0.0);
    let s = Complex::new(half_theta.sin(), 0.0);
    apply_single_qubit_unitary(sv, wire, c, -s, s, c);
}

#[inline]
pub fn apply_rz(sv: &mut AlignedStateVector, wire: usize, theta: f64) {
    let half_theta = theta * 0.5;
    let u00 = Complex::exp_i(-half_theta);
    let u11 = Complex::exp_i(half_theta);
    apply_single_qubit_unitary(sv, wire, u00, Complex::ZERO, Complex::ZERO, u11);
}

#[inline]
pub fn apply_rot(sv: &mut AlignedStateVector, wire: usize, phi: f64, theta: f64, omega: f64) {
    apply_rz(sv, wire, phi);
    apply_ry(sv, wire, theta);
    apply_rz(sv, wire, omega);
}

// ============================================================================
// Two Qubit & Controlled Gates
// ============================================================================

#[inline]
pub fn apply_cnot(sv: &mut AlignedStateVector, control: usize, target: usize) {
    let ctrl_mask = 1usize << control;
    let tgt_mask = 1usize << target;
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        if (k & ctrl_mask) != 0 && (k & tgt_mask) == 0 {
            let k1 = k | tgt_mask;
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                let tmp = *ptr.add(k);
                *ptr.add(k) = *ptr.add(k1);
                *ptr.add(k1) = tmp;
            }
        }
    });
}

#[inline]
pub fn apply_cy(sv: &mut AlignedStateVector, control: usize, target: usize) {
    let ctrl_mask = 1usize << control;
    let tgt_mask = 1usize << target;
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        if (k & ctrl_mask) != 0 && (k & tgt_mask) == 0 {
            let k1 = k | tgt_mask;
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                let c0 = *ptr.add(k);
                let c1 = *ptr.add(k1);
                *ptr.add(k) = -Complex::I * c1;
                *ptr.add(k1) = Complex::I * c0;
            }
        }
    });
}

#[inline]
pub fn apply_cz(sv: &mut AlignedStateVector, control: usize, target: usize) {
    let mask = (1usize << control) | (1usize << target);
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        if (k & mask) == mask {
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                *ptr.add(k) = -*ptr.add(k);
            }
        }
    });
}

#[inline]
pub fn apply_swap(sv: &mut AlignedStateVector, wire0: usize, wire1: usize) {
    let mask0 = 1usize << wire0;
    let mask1 = 1usize << wire1;
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        if (k & mask0) != 0 && (k & mask1) == 0 {
            let k_swapped = (k & !mask0) | mask1;
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                let tmp = *ptr.add(k);
                *ptr.add(k) = *ptr.add(k_swapped);
                *ptr.add(k_swapped) = tmp;
            }
        }
    });
}

#[inline]
pub fn apply_iswap(sv: &mut AlignedStateVector, wire0: usize, wire1: usize) {
    let mask0 = 1usize << wire0;
    let mask1 = 1usize << wire1;
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        if (k & mask0) != 0 && (k & mask1) == 0 {
            let k_swapped = (k & !mask0) | mask1;
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                let c0 = *ptr.add(k);
                let c1 = *ptr.add(k_swapped);
                *ptr.add(k) = Complex::I * c1;
                *ptr.add(k_swapped) = Complex::I * c0;
            }
        }
    });
}

#[inline]
pub fn apply_crx(sv: &mut AlignedStateVector, control: usize, target: usize, theta: f64) {
    let ctrl_mask = 1usize << control;
    let tgt_mask = 1usize << target;
    let half_theta = theta * 0.5;
    let c = Complex::new(half_theta.cos(), 0.0);
    let s = Complex::new(0.0, -half_theta.sin());
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        if (k & ctrl_mask) != 0 && (k & tgt_mask) == 0 {
            let k1 = k | tgt_mask;
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                let c0 = *ptr.add(k);
                let c1 = *ptr.add(k1);
                *ptr.add(k) = c * c0 + s * c1;
                *ptr.add(k1) = s * c0 + c * c1;
            }
        }
    });
}

#[inline]
pub fn apply_cry(sv: &mut AlignedStateVector, control: usize, target: usize, theta: f64) {
    let ctrl_mask = 1usize << control;
    let tgt_mask = 1usize << target;
    let half_theta = theta * 0.5;
    let c = Complex::new(half_theta.cos(), 0.0);
    let s = Complex::new(half_theta.sin(), 0.0);
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        if (k & ctrl_mask) != 0 && (k & tgt_mask) == 0 {
            let k1 = k | tgt_mask;
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                let c0 = *ptr.add(k);
                let c1 = *ptr.add(k1);
                *ptr.add(k) = c * c0 - s * c1;
                *ptr.add(k1) = s * c0 + c * c1;
            }
        }
    });
}

#[inline]
pub fn apply_crz(sv: &mut AlignedStateVector, control: usize, target: usize, theta: f64) {
    let ctrl_mask = 1usize << control;
    let tgt_mask = 1usize << target;
    let half_theta = theta * 0.5;
    let u0 = Complex::exp_i(-half_theta);
    let u1 = Complex::exp_i(half_theta);
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        if (k & ctrl_mask) != 0 {
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                if (k & tgt_mask) == 0 {
                    *ptr.add(k) = u0 * *ptr.add(k);
                } else {
                    *ptr.add(k) = u1 * *ptr.add(k);
                }
            }
        }
    });
}

#[inline]
pub fn apply_controlled_phase_shift(
    sv: &mut AlignedStateVector,
    control: usize,
    target: usize,
    phi: f64,
) {
    let mask = (1usize << control) | (1usize << target);
    let phase = Complex::exp_i(phi);
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        if (k & mask) == mask {
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                *ptr.add(k) = phase * *ptr.add(k);
            }
        }
    });
}

#[inline]
pub fn apply_ising_xx(sv: &mut AlignedStateVector, wire0: usize, wire1: usize, theta: f64) {
    let half = theta * 0.5;
    let c = Complex::new(half.cos(), 0.0);
    let s = Complex::new(0.0, -half.sin());
    let mask0 = 1usize << wire0;
    let mask1 = 1usize << wire1;
    let mask_both = mask0 | mask1;
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        let flipped = k ^ mask_both;
        if k < flipped {
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                let v0 = *ptr.add(k);
                let v1 = *ptr.add(flipped);
                *ptr.add(k) = c * v0 + s * v1;
                *ptr.add(flipped) = s * v0 + c * v1;
            }
        }
    });
}

#[inline]
pub fn apply_ising_yy(sv: &mut AlignedStateVector, wire0: usize, wire1: usize, theta: f64) {
    let half = theta * 0.5;
    let c = Complex::new(half.cos(), 0.0);
    let is = Complex::new(0.0, half.sin());
    let mask0 = 1usize << wire0;
    let mask1 = 1usize << wire1;
    let mask_both = mask0 | mask1;
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        let flipped = k ^ mask_both;
        if k < flipped {
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                let v0 = *ptr.add(k);
                let v1 = *ptr.add(flipped);
                let b0 = (k & mask0) != 0;
                let b1 = (k & mask1) != 0;
                let sign = if b0 == b1 { 1.0 } else { -1.0 };
                *ptr.add(k) = c * v0 + is * (sign * v1);
                *ptr.add(flipped) = is * (sign * v0) + c * v1;
            }
        }
    });
}

#[inline]
pub fn apply_ising_zz(sv: &mut AlignedStateVector, wire0: usize, wire1: usize, theta: f64) {
    let half = theta * 0.5;
    let u_same = Complex::exp_i(-half);
    let u_diff = Complex::exp_i(half);
    let mask0 = 1usize << wire0;
    let mask1 = 1usize << wire1;
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        let b0 = (k & mask0) != 0;
        let b1 = (k & mask1) != 0;
        unsafe {
            let ptr = ptr_addr as *mut Complex;
            if b0 == b1 {
                *ptr.add(k) = u_same * *ptr.add(k);
            } else {
                *ptr.add(k) = u_diff * *ptr.add(k);
            }
        }
    });
}

#[inline]
pub fn apply_toffoli(sv: &mut AlignedStateVector, control0: usize, control1: usize, target: usize) {
    let ctrl_mask = (1usize << control0) | (1usize << control1);
    let tgt_mask = 1usize << target;
    let len = sv.len();
    let ptr_addr = sv.as_mut_slice().as_mut_ptr() as usize;

    (0..len).into_par_iter().for_each(|k| {
        if (k & ctrl_mask) == ctrl_mask && (k & tgt_mask) == 0 {
            let k1 = k | tgt_mask;
            unsafe {
                let ptr = ptr_addr as *mut Complex;
                let tmp = *ptr.add(k);
                *ptr.add(k) = *ptr.add(k1);
                *ptr.add(k1) = tmp;
            }
        }
    });
}
