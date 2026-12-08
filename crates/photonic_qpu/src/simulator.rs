//! Quantum Photonic State Simulator and Monte-Carlo Sampler.

use std::collections::BTreeMap;
use crate::complex::Complex;
use crate::fock::FockState;
use crate::matrix::UnitaryMatrix;

#[derive(Clone, Debug)]
pub struct SimulationResult {
    pub amplitudes: BTreeMap<FockState, Complex>,
    pub probabilities: BTreeMap<FockState, f64>,
}

impl SimulationResult {
    /// Formats the quantum state vector as a mathematical superposition string
    pub fn format_state_vector(&self) -> String {
        let mut terms = Vec::new();
        for (state, amp) in &self.amplitudes {
            if amp.norm() > 1e-4 {
                terms.push(format!("({}) * {}", amp, state));
            }
        }
        if terms.is_empty() {
            "|0>".to_string()
        } else {
            terms.join(" + \n  ")
        }
    }

    /// Renders an interactive ASCII bar chart of probabilities
    pub fn render_bar_chart(&self, width: usize) -> String {
        let mut output = String::new();
        for (state, &prob) in &self.probabilities {
            let filled = (prob * width as f64).round() as usize;
            let bar = "█".repeat(filled) + &" ".repeat(width.saturating_sub(filled));
            output.push_str(&format!("  {} : [{}] {:5.1}%\n", state, bar, prob * 100.0));
        }
        output
    }
}

pub struct QuantumSimulator;

impl QuantumSimulator {
    /// Simulates exact state evolution of in_state through unitary matrix U
    pub fn simulate(u: &UnitaryMatrix, in_state: &FockState) -> SimulationResult {
        let n_photons = in_state.total_photons();
        let m_modes = in_state.num_modes();
        let basis = FockState::generate_basis(m_modes, n_photons);

        let mut amplitudes = BTreeMap::new();
        let mut probabilities = BTreeMap::new();

        for out_state in basis {
            let amp = u.transition_amplitude(in_state, &out_state);
            let prob = amp.norm_sqr();
            amplitudes.insert(out_state.clone(), amp);
            probabilities.insert(out_state, prob);
        }

        SimulationResult {
            amplitudes,
            probabilities,
        }
    }

    /// Performs pseudo-random Monte-Carlo sampling of detection events
    pub fn sample(result: &SimulationResult, num_shots: usize) -> BTreeMap<FockState, usize> {
        let mut counts: BTreeMap<FockState, usize> = BTreeMap::new();
        for state in result.probabilities.keys() {
            counts.insert(state.clone(), 0);
        }

        // Cumulative distribution
        let mut cumulative: Vec<(f64, &FockState)> = Vec::new();
        let mut sum = 0.0;
        for (state, &prob) in &result.probabilities {
            sum += prob;
            cumulative.push((sum, state));
        }

        // Linear Congruential Generator for deterministic, zero-dependency fast pseudo-randomness
        let mut rng_state: u64 = 0x853c49e6748fea9b;
        for _ in 0..num_shots {
            rng_state = rng_state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let r = ((rng_state >> 33) as f64) / ((1u64 << 31) as f64);

            for &(cum_prob, state) in &cumulative {
                if r <= cum_prob {
                    *counts.entry(state.clone()).or_insert(0) += 1;
                    break;
                }
            }
        }

        counts
    }
}
