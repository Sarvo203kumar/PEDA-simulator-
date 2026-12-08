//! 64-Byte Aligned Quantum State-Vector Storage and Fundamental Linear Algebra.
//! Guarantees optimal cache alignment for AVX-512 / AVX2 vectorization.

use diff_photonic_core::Complex;
use std::alloc::{alloc_zeroed, dealloc, Layout};
use std::fmt;

/// 64-Byte memory aligned complex state vector for N-qubit quantum simulation.
pub struct AlignedStateVector {
    ptr: *mut Complex,
    len: usize,
    layout: Layout,
    num_qubits: usize,
}

impl AlignedStateVector {
    /// Creates a new N-qubit state vector initialized to ground state |0...0>.
    pub fn new(num_qubits: usize) -> Self {
        assert!(num_qubits <= 30, "Qubit count exceeds 30 (requires >16 GB RAM)");
        let len = 1usize << num_qubits;
        let bytes = len * std::mem::size_of::<Complex>();

        // 64-byte alignment guarantees clean AVX-512 and AVX2 vector loads without penalties
        let layout = Layout::from_size_align(bytes, 64)
            .expect("Invalid layout parameters for AlignedStateVector");

        let ptr = unsafe {
            let p = alloc_zeroed(layout) as *mut Complex;
            assert!(!p.is_null(), "Allocation failed: Out of host memory");
            // Ground state: amplitude[0] = 1.0 + 0.0i
            *p = Complex::ONE;
            p
        };

        Self {
            ptr,
            len,
            layout,
            num_qubits,
        }
    }

    /// Creates an N-qubit state vector from an existing slice of complex amplitudes.
    pub fn from_amplitudes(num_qubits: usize, amplitudes: &[Complex]) -> Self {
        let mut sv = Self::new(num_qubits);
        assert_eq!(amplitudes.len(), sv.len, "Amplitude slice length does not match 2^num_qubits");
        sv.as_mut_slice().copy_from_slice(amplitudes);
        sv
    }

    #[inline(always)]
    pub fn num_qubits(&self) -> usize {
        self.num_qubits
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline(always)]
    pub fn as_slice(&self) -> &[Complex] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }

    #[inline(always)]
    pub fn as_mut_slice(&mut self) -> &mut [Complex] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }

    /// Resets the state vector to ground state |0...0>.
    pub fn reset(&mut self) {
        let slice = self.as_mut_slice();
        slice.fill(Complex::ZERO);
        slice[0] = Complex::ONE;
    }

    /// Sets the state vector to a specific computational basis state |index>.
    pub fn set_basis_state(&mut self, index: usize) {
        assert!(index < self.len, "Basis state index {} out of range for 2^{}", index, self.num_qubits);
        let slice = self.as_mut_slice();
        slice.fill(Complex::ZERO);
        slice[index] = Complex::ONE;
    }

    /// Calculates the squared norm ||psi||^2 = sum_k |c_k|^2.
    pub fn norm_squared(&self) -> f64 {
        self.as_slice()
            .iter()
            .map(|c| c.norm_sqr())
            .sum()
    }

    /// Calculates the norm ||psi||.
    pub fn norm(&self) -> f64 {
        self.norm_squared().sqrt()
    }

    /// Normalizes the state vector such that ||psi|| = 1.
    pub fn normalize(&mut self) {
        let norm = self.norm();
        if norm > 1e-15 {
            let inv_norm = 1.0 / norm;
            for c in self.as_mut_slice().iter_mut() {
                c.re *= inv_norm;
                c.im *= inv_norm;
            }
        }
    }

    /// Computes the inner product <phi | psi>.
    pub fn inner_product(&self, other: &Self) -> Complex {
        assert_eq!(self.len, other.len, "State vectors must have identical dimensions");
        let a = self.as_slice();
        let b = other.as_slice();
        let mut sum = Complex::ZERO;
        for i in 0..self.len {
            // <phi | psi> = sum phi_i^* * psi_i
            sum += a[i].conj() * b[i];
        }
        sum
    }

    /// Computes the state fidelity |<phi | psi>|^2.
    pub fn fidelity(&self, other: &Self) -> f64 {
        self.inner_product(other).norm_sqr()
    }

    /// Returns the computational basis measurement probabilities: P(k) = |c_k|^2.
    pub fn probabilities(&self) -> Vec<f64> {
        self.as_slice().iter().map(|c| c.norm_sqr()).collect()
    }
}

impl Clone for AlignedStateVector {
    fn clone(&self) -> Self {
        let mut cloned = Self::new(self.num_qubits);
        cloned.as_mut_slice().copy_from_slice(self.as_slice());
        cloned
    }
}

impl Drop for AlignedStateVector {
    fn drop(&mut self) {
        unsafe {
            dealloc(self.ptr as *mut u8, self.layout);
        }
    }
}

// Guaranteed thread-safety for Rayon parallel operations
unsafe impl Send for AlignedStateVector {}
unsafe impl Sync for AlignedStateVector {}

impl fmt::Debug for AlignedStateVector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AlignedStateVector")
            .field("num_qubits", &self.num_qubits)
            .field("dimension", &self.len)
            .field("norm", &self.norm())
            .finish()
    }
}
