//! Quantum Key Distribution (QKD) & Photonic Cryptography Engine.
//! Simulates the BB84 protocol over telecom optical fiber channels,
//! modeling attenuation, detector dark counts, and Shor-Preskill eavesdropping detection (11% QBER limit).

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum QkdBasis {
    Rectilinear, // Z-basis: |0> (|1, 0>) and |1> (|0, 1>)
    Diagonal,    // X-basis: |+> and |->
}

#[derive(Clone, Debug)]
pub struct QkdReport {
    pub raw_bits_sent: usize,
    pub fiber_distance_km: f64,
    pub fiber_loss_db: f64,
    pub transmission_efficiency: f64,
    pub sifted_key_length: usize,
    pub sample_checked_bits: usize,
    pub error_bits_found: usize,
    pub measured_qber: f64,
    pub eavesdropper_present: bool,
    pub protocol_aborted: bool,
    pub final_secret_key_bits: usize,
}

pub struct QkdSimulator;

impl QkdSimulator {
    /// Runs a full BB84 QKD simulation between Alice and Bob over optical fiber
    pub fn simulate_bb84(
        raw_bit_count: usize,
        distance_km: f64,
        eavesdropper_active: bool,
        seed: u64,
    ) -> QkdReport {
        let mut rng = seed;
        let mut next_rand = || -> f64 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((rng >> 32) as f64) / ((1u64 << 32) as f64)
        };

        // Fiber parameters (SMF-28 telecom fiber at 1550 nm)
        let loss_db = distance_km * 0.20; // 0.2 dB/km
        let transmission = 10.0f64.powf(-loss_db / 10.0);
        let dark_count_prob = 1e-4;

        let mut alice_bits = Vec::with_capacity(raw_bit_count);
        let mut alice_bases = Vec::with_capacity(raw_bit_count);
        let mut bob_bases = Vec::with_capacity(raw_bit_count);
        let mut bob_measured_bits = Vec::with_capacity(raw_bit_count);
        let mut photons_detected = Vec::with_capacity(raw_bit_count);

        for _ in 0..raw_bit_count {
            let a_bit = if next_rand() < 0.5 { 0u8 } else { 1u8 };
            let a_basis = if next_rand() < 0.5 { QkdBasis::Rectilinear } else { QkdBasis::Diagonal };
            let b_basis = if next_rand() < 0.5 { QkdBasis::Rectilinear } else { QkdBasis::Diagonal };

            alice_bits.push(a_bit);
            alice_bases.push(a_basis);
            bob_bases.push(b_basis);

            // Fiber transmission: photon reaches Bob or dark count fires
            let transmitted = next_rand() < transmission || next_rand() < dark_count_prob;
            photons_detected.push(transmitted);

            if !transmitted {
                bob_measured_bits.push(None);
                continue;
            }

            // Eavesdropping channel (Eve intercept-resend attack)
            let mut photon_state_bit = a_bit;
            let mut photon_basis = a_basis;

            if eavesdropper_active {
                let eve_basis = if next_rand() < 0.5 { QkdBasis::Rectilinear } else { QkdBasis::Diagonal };
                if eve_basis != photon_basis {
                    // Eve measures in wrong basis: outcome randomizes
                    photon_state_bit = if next_rand() < 0.5 { 0 } else { 1 };
                }
                photon_basis = eve_basis; // Eve reprepairs photon in her basis
            }

            // Bob's measurement
            let b_measured = if b_basis == photon_basis {
                photon_state_bit
            } else {
                // Bob measures in non-commuting basis: 50% random outcome
                if next_rand() < 0.5 { 0 } else { 1 }
            };

            bob_measured_bits.push(Some(b_measured));
        }

        // Sifting: Keep events where photon was detected AND Alice & Bob used matching bases
        let mut sifted_alice = Vec::new();
        let mut sifted_bob = Vec::new();

        for i in 0..raw_bit_count {
            if photons_detected[i] && alice_bases[i] == bob_bases[i] {
                if let Some(b_bit) = bob_measured_bits[i] {
                    sifted_alice.push(alice_bits[i]);
                    sifted_bob.push(b_bit);
                }
            }
        }

        let sifted_len = sifted_alice.len();

        // Sample 30% of sifted bits for QBER parameter estimation
        let sample_size = (sifted_len as f64 * 0.30).round() as usize;
        let mut errors = 0;

        for i in 0..sample_size {
            if sifted_alice[i] != sifted_bob[i] {
                errors += 1;
            }
        }

        let qber = if sample_size > 0 {
            errors as f64 / sample_size as f64
        } else {
            0.0
        };

        // Shor-Preskill security bound for BB84: threshold is 11.0%
        let threshold = 0.110;
        let protocol_aborted = qber > threshold;
        let final_secret_key_bits = if protocol_aborted {
            0
        } else {
            sifted_len.saturating_sub(sample_size)
        };

        QkdReport {
            raw_bits_sent: raw_bit_count,
            fiber_distance_km: distance_km,
            fiber_loss_db: loss_db,
            transmission_efficiency: transmission,
            sifted_key_length: sifted_len,
            sample_checked_bits: sample_size,
            error_bits_found: errors,
            measured_qber: qber,
            eavesdropper_present: eavesdropper_active,
            protocol_aborted,
            final_secret_key_bits,
        }
    }
}
