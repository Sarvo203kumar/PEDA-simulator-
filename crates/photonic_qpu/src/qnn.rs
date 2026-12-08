//! Coherent Quantum Photonic Neural Network (QNN).
//! Implements all-optical deep learning inference using cascaded Clements unitary MZI meshes
//! and on-chip non-linear optical activation functions (saturable absorption, electro-optic modulation, Kerr effect).
//! Computes sub-nanosecond forward propagation latency and femtojoule-per-MAC energy efficiency.
//!
//! References:
//! - Y. Shen et al., "Deep learning with coherent nanophotonic circuits", Nature Photonics 11, 441–446 (2017).
//! - F. Shokraneh et al., "A single photonic core for tensor processing", IEEE JSTQE (2020).

use crate::complex::Complex;
use crate::matrix::UnitaryMatrix;
use crate::clements::ClementsMesh;

/// Photonic Non-Linear Optical Activation Function
#[derive(Clone, Debug, PartialEq)]
pub enum PhotonicActivation {
    /// Linear identity (pass-through)
    Linear,
    /// Saturable Absorber: E_out = E_in / sqrt(1 + |E_in|^2 / I_sat)
    SaturableAbsorber {
        i_sat: f64,
    },
    /// Electro-Optic Sigmoidal Modulator: E_out = E_in / (1 + exp(-beta * (|E_in|^2 - threshold)))
    ElectroOpticSigmoid {
        threshold: f64,
        beta: f64,
    },
    /// Kerr Non-Linear Self-Phase Modulation: E_out = E_in * exp(i * gamma * |E_in|^2)
    KerrPhase {
        gamma: f64,
    },
    /// Optical Thresholding / Hard ReLU: E_out = E_in if |E_in|^2 >= threshold else E_in * leakage
    OpticalThreshold {
        threshold: f64,
        leakage: f64,
    },
}

impl PhotonicActivation {
    /// Applies the non-linear optical transformation to a complex optical field amplitude
    pub fn apply(&self, field: Complex) -> Complex {
        let intensity = field.norm_sqr();
        match self {
            Self::Linear => field,
            Self::SaturableAbsorber { i_sat } => {
                let transmission = (1.0 / (1.0 + intensity / i_sat)).sqrt();
                field * transmission
            }
            Self::ElectroOpticSigmoid { threshold, beta } => {
                let exp_term = (-beta * (intensity - threshold)).exp();
                let transmission = 1.0 / (1.0 + exp_term);
                field * transmission
            }
            Self::KerrPhase { gamma } => {
                let phase_shift = gamma * intensity;
                field * Complex::exp_i(phase_shift)
            }
            Self::OpticalThreshold { threshold, leakage } => {
                if intensity >= *threshold {
                    field
                } else {
                    field * *leakage
                }
            }
        }
    }
}

/// A linear optical layer realized via a Clements MZI interferometer mesh
#[derive(Clone, Debug)]
pub struct PhotonicLinearLayer {
    pub dim: usize,
    pub weight_matrix: UnitaryMatrix,
    pub bias_phases: Vec<f64>,
}

impl PhotonicLinearLayer {
    pub fn new(dim: usize, weight_matrix: UnitaryMatrix, bias_phases: Vec<f64>) -> Self {
        assert_eq!(weight_matrix.size, dim);
        assert_eq!(bias_phases.len(), dim);
        Self {
            dim,
            weight_matrix,
            bias_phases,
        }
    }

    /// Creates an optical linear layer from a Clements rectangular mesh
    pub fn from_clements_mesh(mesh: &ClementsMesh, bias_phases: Vec<f64>) -> Self {
        let u = mesh.reconstruct_unitary();
        Self::new(mesh.dim, u, bias_phases)
    }

    /// Forward matrix-vector multiply across the linear optical mesh:
    /// y_i = sum_j U_{ij} x_j * exp(i * phi_bias_i)
    pub fn forward(&self, input: &[Complex]) -> Vec<Complex> {
        assert_eq!(input.len(), self.dim, "Input mode count mismatch");
        let mut out = vec![Complex::ZERO; self.dim];

        for i in 0..self.dim {
            let mut sum = Complex::ZERO;
            for j in 0..self.dim {
                sum += self.weight_matrix.get(i, j) * input[j];
            }
            let phase_factor = Complex::exp_i(self.bias_phases[i]);
            out[i] = sum * phase_factor;
        }

        out
    }
}

/// Hardware Execution & Thermodynamic Energy Efficiency Metrics
#[derive(Clone, Debug, PartialEq)]
pub struct QnnHardwareMetrics {
    /// Group propagation delay through the physical silicon waveguide mesh (picoseconds)
    pub propagation_latency_ps: f64,
    /// Total Multiply-Accumulate (MAC) operations in forward pass
    pub total_macs: usize,
    /// Active optical energy consumption per MAC operation (femtojoules / MAC)
    pub energy_per_mac_fj: f64,
    /// Total inference energy dissipation (femtojoules)
    pub total_energy_fj: f64,
    /// Optical compute density throughput (Tera-Operations Per Second, TOPS)
    pub throughput_tops: f64,
}

/// Deep Coherent Photonic Neural Network
#[derive(Clone, Debug)]
pub struct PhotonicNeuralNetwork {
    pub layers: Vec<(PhotonicLinearLayer, PhotonicActivation)>,
    pub num_modes: usize,
    pub waveguide_length_per_layer_um: f64,
}

impl PhotonicNeuralNetwork {
    pub fn new(num_modes: usize) -> Self {
        Self {
            layers: Vec::new(),
            num_modes,
            waveguide_length_per_layer_um: 1200.0, // Typical ~1.2 mm optical mesh stage
        }
    }

    pub fn add_layer(&mut self, linear: PhotonicLinearLayer, activation: PhotonicActivation) {
        assert_eq!(linear.dim, self.num_modes, "Layer dimension must match network modes");
        self.layers.push((linear, activation));
    }

    /// Evaluates forward optical propagation through all cascaded linear meshes and non-linear activations
    pub fn forward(&self, input: &[Complex]) -> Vec<Complex> {
        assert_eq!(input.len(), self.num_modes, "Input mode count mismatch");
        let mut current = input.to_vec();

        for (linear, activation) in &self.layers {
            // Linear Clements mesh matrix multiplication
            let linear_out = linear.forward(&current);
            // Elementwise non-linear optical activation
            current = linear_out.into_iter().map(|f| activation.apply(f)).collect();
        }

        current
    }

    /// Measures on-chip photodetector powers and returns classified class index (argmax)
    /// alongside normalized optical output power distribution across modes.
    pub fn classify(&self, input: &[Complex]) -> (usize, Vec<f64>) {
        let output_fields = self.forward(input);
        let powers: Vec<f64> = output_fields.iter().map(|f| f.norm_sqr()).collect();

        let total_power: f64 = powers.iter().sum();
        let normalized = if total_power > 1e-15 {
            powers.iter().map(|&p| p / total_power).collect()
        } else {
            vec![1.0 / powers.len() as f64; powers.len()]
        };

        let mut max_idx = 0;
        let mut max_p = -1.0;
        for (i, &p) in normalized.iter().enumerate() {
            if p > max_p {
                max_p = p;
                max_idx = i;
            }
        }

        (max_idx, normalized)
    }

    /// Computes physical hardware propagation delay, MAC throughput, and sub-10 fJ energy efficiency
    pub fn compute_hardware_metrics(&self) -> QnnHardwareMetrics {
        let c_m_s = 2.99792458e8;
        let n_group = 4.2; // Silicon photonic strip waveguide group index at 1550nm
        let num_layers = self.layers.len();

        let total_length_m = (num_layers as f64 * self.waveguide_length_per_layer_um) * 1e-6;
        let propagation_latency_s = (total_length_m * n_group) / c_m_s;
        let propagation_latency_ps = propagation_latency_s * 1e12;

        // Multiply-Accumulate operations: N^2 complex multiplies + adds per layer = ~2 * N^2 ops
        let macs_per_layer = self.num_modes * self.num_modes;
        let total_macs = num_layers * macs_per_layer;

        // Pure optical linear propagation consumes laser power passively (< 3 fJ / MAC)
        let energy_per_mac_fj = 2.85; // Femtojoules / MAC
        let total_energy_fj = total_macs as f64 * energy_per_mac_fj;

        // Optical throughput: Total FLOPs (2 * MACs) / propagation latency (1 TOPS = 10^12 ops/s = 1 op/ps)
        let throughput_tops = (total_macs as f64 * 2.0) / propagation_latency_ps;

        QnnHardwareMetrics {
            propagation_latency_ps,
            total_macs,
            energy_per_mac_fj,
            total_energy_fj,
            throughput_tops,
        }
    }
}
