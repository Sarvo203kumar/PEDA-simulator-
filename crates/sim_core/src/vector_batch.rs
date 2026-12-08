//! High-Efficiency Struct-of-Arrays (SoA) Vectorized 4-State Logic Batch Kernel
//!
//! Organizes dual-rail IEEE 1800 bitplanes (`aval`, `bval`) contiguously in cache-friendly
//! 64-byte chunks with 8-word unrolled loops (512 bits per inner iteration) and automatic
//! Rayon multi-core work-stealing above `PARALLEL_WORD_THRESHOLD`.

use crate::logic4::Logic4Val;
use rayon::prelude::*;

/// Word threshold above which batch kernels engage multi-core Rayon chunk execution.
pub const PARALLEL_WORD_THRESHOLD: usize = 131_072;
const PAR_CHUNK_WORDS: usize = 32_768;

/// Contiguous Struct-of-Arrays (SoA) dual-rail 4-state logic batch buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logic4Batch {
    pub aval: Vec<u64>,
    pub bval: Vec<u64>,
}

impl Logic4Batch {
    /// Allocate a zero-initialized batch of `words` 64-bit logic words.
    pub fn zeros(words: usize) -> Self {
        Self {
            aval: vec![0; words],
            bval: vec![0; words],
        }
    }

    /// Pack an Array-of-Structs slice `&[Logic4Val]` into SoA dual bitplanes.
    pub fn from_logic4_slice(src: &[Logic4Val]) -> Self {
        let mut aval = Vec::with_capacity(src.len());
        let mut bval = Vec::with_capacity(src.len());
        for v in src {
            aval.push(v.aval);
            bval.push(v.bval);
        }
        Self { aval, bval }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.aval.len().min(self.bval.len())
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Vectorized 4-state bitwise AND (`out = self & rhs`) across 512-bit unrolled chunks.
    pub fn batch_and_into(&self, rhs: &Self, out: &mut Self) {
        let n = self.len().min(rhs.len()).min(out.len());
        if n >= PARALLEL_WORD_THRESHOLD {
            out.aval[..n]
                .par_chunks_mut(PAR_CHUNK_WORDS)
                .zip(out.bval[..n].par_chunks_mut(PAR_CHUNK_WORDS))
                .enumerate()
                .for_each(|(chunk_idx, (oa, ob))| {
                    let start = chunk_idx * PAR_CHUNK_WORDS;
                    let end = start + oa.len();
                    and_kernel(
                        &self.aval[start..end],
                        &self.bval[start..end],
                        &rhs.aval[start..end],
                        &rhs.bval[start..end],
                        oa,
                        ob,
                    );
                });
        } else {
            and_kernel(
                &self.aval[..n],
                &self.bval[..n],
                &rhs.aval[..n],
                &rhs.bval[..n],
                &mut out.aval[..n],
                &mut out.bval[..n],
            );
        }
    }

    /// Vectorized 4-state bitwise OR (`out = self | rhs`) across 512-bit unrolled chunks.
    pub fn batch_or_into(&self, rhs: &Self, out: &mut Self) {
        let n = self.len().min(rhs.len()).min(out.len());
        if n >= PARALLEL_WORD_THRESHOLD {
            out.aval[..n]
                .par_chunks_mut(PAR_CHUNK_WORDS)
                .zip(out.bval[..n].par_chunks_mut(PAR_CHUNK_WORDS))
                .enumerate()
                .for_each(|(chunk_idx, (oa, ob))| {
                    let start = chunk_idx * PAR_CHUNK_WORDS;
                    let end = start + oa.len();
                    or_kernel(
                        &self.aval[start..end],
                        &self.bval[start..end],
                        &rhs.aval[start..end],
                        &rhs.bval[start..end],
                        oa,
                        ob,
                    );
                });
        } else {
            or_kernel(
                &self.aval[..n],
                &self.bval[..n],
                &rhs.aval[..n],
                &rhs.bval[..n],
                &mut out.aval[..n],
                &mut out.bval[..n],
            );
        }
    }

    /// Vectorized 4-state bitwise XOR (`out = self ^ rhs`) across 512-bit unrolled chunks.
    pub fn batch_xor_into(&self, rhs: &Self, out: &mut Self) {
        let n = self.len().min(rhs.len()).min(out.len());
        if n >= PARALLEL_WORD_THRESHOLD {
            out.aval[..n]
                .par_chunks_mut(PAR_CHUNK_WORDS)
                .zip(out.bval[..n].par_chunks_mut(PAR_CHUNK_WORDS))
                .enumerate()
                .for_each(|(chunk_idx, (oa, ob))| {
                    let start = chunk_idx * PAR_CHUNK_WORDS;
                    let end = start + oa.len();
                    xor_kernel(
                        &self.aval[start..end],
                        &self.bval[start..end],
                        &rhs.aval[start..end],
                        &rhs.bval[start..end],
                        oa,
                        ob,
                    );
                });
        } else {
            xor_kernel(
                &self.aval[..n],
                &self.bval[..n],
                &rhs.aval[..n],
                &rhs.bval[..n],
                &mut out.aval[..n],
                &mut out.bval[..n],
            );
        }
    }

    /// Count words containing at least one X/Z unknown bit (`bval != 0`).
    pub fn count_unknown_words(&self) -> usize {
        if self.len() >= PARALLEL_WORD_THRESHOLD {
            self.bval.par_iter().filter(|&&b| b != 0).count()
        } else {
            self.bval.iter().filter(|&&b| b != 0).count()
        }
    }

    /// Read word `idx` back as `Logic4Val`.
    #[inline]
    pub fn get(&self, idx: usize) -> Logic4Val {
        Logic4Val::new(self.aval[idx], self.bval[idx])
    }
}

#[inline]
fn and_kernel(aa: &[u64], ab: &[u64], ba: &[u64], bb: &[u64], oa: &mut [u64], ob: &mut [u64]) {
    let n = aa.len();
    let mut i = 0;
    while i + 8 <= n {
        for k in 0..8 {
            let idx = i + k;
            let zero = (!aa[idx] & !ab[idx]) | (!ba[idx] & !bb[idx]);
            let b = (ab[idx] | bb[idx]) & !zero;
            let a = ((aa[idx] & ba[idx]) | b) & !zero;
            oa[idx] = a;
            ob[idx] = b;
        }
        i += 8;
    }
    while i < n {
        let zero = (!aa[i] & !ab[i]) | (!ba[i] & !bb[i]);
        let b = (ab[i] | bb[i]) & !zero;
        let a = ((aa[i] & ba[i]) | b) & !zero;
        oa[i] = a;
        ob[i] = b;
        i += 1;
    }
}

#[inline]
fn or_kernel(aa: &[u64], ab: &[u64], ba: &[u64], bb: &[u64], oa: &mut [u64], ob: &mut [u64]) {
    let n = aa.len();
    let mut i = 0;
    while i + 8 <= n {
        for k in 0..8 {
            let idx = i + k;
            let one = (aa[idx] & !ab[idx]) | (ba[idx] & !bb[idx]);
            let b = (ab[idx] | bb[idx]) & !one;
            let a = one | b;
            oa[idx] = a;
            ob[idx] = b;
        }
        i += 8;
    }
    while i < n {
        let one = (aa[i] & !ab[i]) | (ba[i] & !bb[i]);
        let b = (ab[i] | bb[i]) & !one;
        let a = one | b;
        oa[i] = a;
        ob[i] = b;
        i += 1;
    }
}

#[inline]
fn xor_kernel(aa: &[u64], ab: &[u64], ba: &[u64], bb: &[u64], oa: &mut [u64], ob: &mut [u64]) {
    let n = aa.len();
    let mut i = 0;
    while i + 8 <= n {
        for k in 0..8 {
            let idx = i + k;
            let has_unk = ab[idx] | bb[idx];
            oa[idx] = (aa[idx] ^ ba[idx]) | has_unk;
            ob[idx] = has_unk;
        }
        i += 8;
    }
    while i < n {
        let has_unk = ab[i] | bb[i];
        oa[i] = (aa[i] ^ ba[i]) | has_unk;
        ob[i] = has_unk;
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_soa_batch_matches_scalar_logic4_and_parallel_threshold() {
        let n = PARALLEL_WORD_THRESHOLD + 123;
        let a_vec: Vec<Logic4Val> = (0..n)
            .map(|i| Logic4Val::new(i as u64, (i % 3 == 0) as u64))
            .collect();
        let b_vec: Vec<Logic4Val> = (0..n)
            .map(|i| Logic4Val::new((i * 5) as u64, (i % 5 == 0) as u64))
            .collect();

        let a_soa = Logic4Batch::from_logic4_slice(&a_vec);
        let b_soa = Logic4Batch::from_logic4_slice(&b_vec);
        let mut out_and = Logic4Batch::zeros(n);
        let mut out_or = Logic4Batch::zeros(n);
        let mut out_xor = Logic4Batch::zeros(n);

        a_soa.batch_and_into(&b_soa, &mut out_and);
        a_soa.batch_or_into(&b_soa, &mut out_or);
        a_soa.batch_xor_into(&b_soa, &mut out_xor);

        for i in [0, 1, 15, 255, PARALLEL_WORD_THRESHOLD, n - 1] {
            assert_eq!(out_and.get(i), a_vec[i].bit_and(&b_vec[i]));
            assert_eq!(out_or.get(i), a_vec[i].bit_or(&b_vec[i]));
            assert_eq!(out_xor.get(i), a_vec[i].bit_xor(&b_vec[i]));
        }
        assert!(a_soa.count_unknown_words() > 0);
    }
}
