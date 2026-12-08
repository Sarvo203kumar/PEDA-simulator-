//! IEEE 1800-2023 Deterministic Pseudo-Random Number Generator (PRNG)
//!
//! Provides 100% reproducible random sequences for testbench randomization
//! based on SplitMix64 initialization and Xoshiro256** state progression.

/// 256-bit state deterministic PRNG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prng {
    s: [u64; 4],
}

impl Default for Prng {
    fn default() -> Self {
        Self::new(0xDEAD_BEEF_CAFE_BABE)
    }
}

impl Prng {
    /// Creates a new PRNG initialized deterministically from a 64-bit seed.
    pub fn new(seed: u64) -> Self {
        let mut sm = SplitMix64::new(seed);
        let s0 = sm.next_u64();
        let s1 = sm.next_u64();
        let s2 = sm.next_u64();
        let s3 = sm.next_u64();
        Self { s: [s0, s1, s2, s3] }
    }

    /// Re-seeds the PRNG.
    pub fn set_seed(&mut self, seed: u64) {
        *self = Self::new(seed);
    }

    /// Generates next 64-bit pseudo-random unsigned integer.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let result = (self.s[1].wrapping_mul(5)).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;

        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];

        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);

        result
    }

    /// Generates next random integer in inclusive range [min, max].
    pub fn next_in_range(&mut self, min: i64, max: i64) -> i64 {
        if min >= max {
            return min;
        }
        let span = (max - min) as u64 + 1;
        let rand_val = self.next_u64() % span;
        min + rand_val as i64
    }

    /// Selects an item from a list of weighted options: `[(value, weight)]`.
    pub fn choose_weighted(&mut self, options: &[(i64, u32)]) -> Option<i64> {
        let total_weight: u64 = options.iter().map(|(_, w)| *w as u64).sum();
        if total_weight == 0 {
            return options.first().map(|(val, _)| *val);
        }

        let mut roll = self.next_u64() % total_weight;
        for (val, weight) in options {
            let w = *weight as u64;
            if roll < w {
                return Some(*val);
            }
            roll -= w;
        }

        options.last().map(|(val, _)| *val)
    }

    /// Shuffles a slice in-place using Fisher-Yates.
    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        let len = slice.len();
        if len <= 1 {
            return;
        }
        for i in (1..len).rev() {
            let j = (self.next_u64() % (i as u64 + 1)) as usize;
            slice.swap(i, j);
        }
    }
}

/// Helper SplitMix64 generator used to seed Xoshiro256**.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}
