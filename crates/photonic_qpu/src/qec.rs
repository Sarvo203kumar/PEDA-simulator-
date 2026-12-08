//! Photonic Quantum Error Correction (QEC) & Dual-Rail Erasure Decoding.
//! Exploits the erasure conversion property of linear optics: photon loss results in |0, 0> vacuum,
//! converting unknown Pauli errors into heralded erasures with a theoretical 50% fault-tolerance threshold.

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DualRailQubit {
    Zero,       // |1, 0> mode occupation
    One,        // |0, 1> mode occupation
    Erasure,    // |0, 0> photon loss (erasure)
    Leakage,    // Multi-photon injection (>1 photon)
}

#[derive(Clone, Debug)]
pub struct ErasureSyndrome {
    pub physical_states: Vec<DualRailQubit>,
    pub erasure_indices: Vec<usize>,
    pub decoded_logical_bit: Option<u8>,
    pub corrected_successfully: bool,
}

pub struct PhotonicErasureCode;

impl PhotonicErasureCode {
    /// Encodes a logical bit into a 3-qubit dual-rail erasure code:
    /// |0>_L = |0>|0>|0>  (|10, 10, 10>)
    /// |1>_L = |1>|1>|1>  (|01, 01, 01>)
    pub fn encode(logical_bit: u8) -> Vec<DualRailQubit> {
        let q = if logical_bit == 0 { DualRailQubit::Zero } else { DualRailQubit::One };
        vec![q, q, q]
    }

    /// Simulates optical photon loss channel with probability p_loss on each dual-rail physical qubit.
    /// Dual-rail encoding converts loss into an erasure (|0, 0>) with zero phase ambiguity.
    pub fn inject_loss_channel(code: &[DualRailQubit], p_loss: f64, seed: u64) -> Vec<DualRailQubit> {
        let mut out = code.to_vec();
        let mut state = seed;
        for q in out.iter_mut() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let rand_val = ((state >> 32) as f64) / ((1u64 << 32) as f64);
            if rand_val < p_loss {
                *q = DualRailQubit::Erasure;
            }
        }
        out
    }

    /// Measures syndromes and decodes the logical bit from heralded erasures.
    /// Because erasures are heralded (we know which photons vanished),
    /// a distance-3 code corrects up to 2 erasures!
    pub fn decode(code: &[DualRailQubit], expected_bit: u8) -> ErasureSyndrome {
        let mut erasure_indices = Vec::new();
        let mut surviving_votes = Vec::new();

        for (idx, &q) in code.iter().enumerate() {
            match q {
                DualRailQubit::Erasure => erasure_indices.push(idx),
                DualRailQubit::Zero => surviving_votes.push(0),
                DualRailQubit::One => surviving_votes.push(1),
                DualRailQubit::Leakage => erasure_indices.push(idx),
            }
        }

        let num_erasures = erasure_indices.len();
        let (decoded_logical_bit, corrected_successfully) = if num_erasures < code.len() {
            // As long as at least 1 photon survived, its value gives the exact logical qubit!
            let bit = surviving_votes[0];
            let success = bit == expected_bit;
            (Some(bit), success)
        } else {
            // All 3 photons were lost: unrecoverable logical erasure
            (None, false)
        };

        ErasureSyndrome {
            physical_states: code.to_vec(),
            erasure_indices,
            decoded_logical_bit,
            corrected_successfully,
        }
    }

    /// Evaluates the logical failure rate P_L vs physical loss rate p_loss across N Monte-Carlo trials.
    pub fn benchmark_erasure_threshold(p_loss: f64, trials: usize) -> f64 {
        let mut failures = 0;
        let mut seed: u64 = 0xDEADBEEF;

        for _ in 0..trials {
            seed = seed.wrapping_add(0x1337);
            let encoded = Self::encode(1);
            let noisy = Self::inject_loss_channel(&encoded, p_loss, seed);
            let syndrome = Self::decode(&noisy, 1);
            if !syndrome.corrected_successfully {
                failures += 1;
            }
        }

        failures as f64 / trials as f64
    }
}
