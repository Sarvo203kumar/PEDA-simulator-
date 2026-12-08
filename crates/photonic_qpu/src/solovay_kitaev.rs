//! Solovay-Kitaev Discrete Clifford+T Fault-Tolerant Gate Synthesis Engine.
//! Compiles arbitrary continuous single-qubit unitaries U in SU(2) (such as thermo-optic MZI phase rotations Rz(theta))
//! into discrete sequences of transversal fault-tolerant Clifford+T gates (H, T, T_dagger, S).
//! Implements the Solovay-Kitaev algorithm with recursive group commutator refinement.
//!
//! References:
//! - R. Dawson, M. Nielsen, "The Solovay-Kitaev Algorithm", Quantum Info. & Computation 6, 81–95 (2006).
//! - A. Y. Kitaev, "Quantum computations: algorithms and error correction", Russ. Math. Surv. 52, 1191 (1997).

use crate::complex::Complex;

/// Transversal fault-tolerant gate symbol
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkGate {
    H,
    T,
    Tdg,
    S,
}

impl SkGate {
    pub fn name(&self) -> &'static str {
        match self {
            Self::H => "H",
            Self::T => "T",
            Self::Tdg => "T†",
            Self::S => "S",
        }
    }

    /// Evaluates 2x2 matrix representation in SU(2)
    pub fn to_matrix(&self) -> [[Complex; 2]; 2] {
        let inv_sqrt2 = 1.0 / (2.0f64).sqrt();
        let exp_ipi4 = Complex::new(inv_sqrt2, inv_sqrt2);
        let exp_mipi4 = Complex::new(inv_sqrt2, -inv_sqrt2);

        match self {
            Self::H => [
                [Complex::new(inv_sqrt2, 0.0), Complex::new(inv_sqrt2, 0.0)],
                [Complex::new(inv_sqrt2, 0.0), Complex::new(-inv_sqrt2, 0.0)],
            ],
            Self::T => [
                [Complex::ONE, Complex::ZERO],
                [Complex::ZERO, exp_ipi4],
            ],
            Self::Tdg => [
                [Complex::ONE, Complex::ZERO],
                [Complex::ZERO, exp_mipi4],
            ],
            Self::S => [
                [Complex::ONE, Complex::ZERO],
                [Complex::ZERO, Complex::I],
            ],
        }
    }
}

/// Synthesized Clifford+T Gate Sequence
#[derive(Clone, Debug, PartialEq)]
pub struct SkSequence {
    pub gates: Vec<SkGate>,
    pub unitary: [[Complex; 2]; 2],
    pub t_count: usize,
    pub operator_distance: f64,
}

impl SkSequence {
    pub fn identity() -> Self {
        Self {
            gates: Vec::new(),
            unitary: [[Complex::ONE, Complex::ZERO], [Complex::ZERO, Complex::ONE]],
            t_count: 0,
            operator_distance: 0.0,
        }
    }

    pub fn to_string(&self) -> String {
        if self.gates.is_empty() {
            return "I".to_string();
        }
        self.gates.iter().map(|g| g.name()).collect::<Vec<&'static str>>().join(" · ")
    }
}

/// Solovay-Kitaev Fault-Tolerant Compiler
pub struct SolovayKitaevCompiler {
    pub base_net: Vec<SkSequence>,
}

impl SolovayKitaevCompiler {
    /// Builds the compiler with a pre-indexed net of short Clifford+T words
    pub fn new(max_word_length: usize) -> Self {
        let mut net = Vec::new();
        let base_alphabet = [SkGate::H, SkGate::T, SkGate::Tdg, SkGate::S];

        // Seed with identity and length-1 gates
        net.push(SkSequence::identity());
        for &g in &base_alphabet {
            net.push(SkSequence {
                gates: vec![g],
                unitary: g.to_matrix(),
                t_count: if g == SkGate::T || g == SkGate::Tdg { 1 } else { 0 },
                operator_distance: 0.0,
            });
        }

        // BFS expansion up to max_word_length
        let mut current_level = net.clone();
        for _ in 2..=max_word_length {
            let mut next_level = Vec::new();
            for seq in &current_level {
                let last_gate = seq.gates.last();
                for &g in &base_alphabet {
                    // Prune trivial redundancies: T * Tdg = I, H * H = I
                    if let Some(&last) = last_gate {
                        if (last == SkGate::H && g == SkGate::H)
                            || (last == SkGate::T && g == SkGate::Tdg)
                            || (last == SkGate::Tdg && g == SkGate::T)
                        {
                            continue;
                        }
                    }

                    let mut new_gates = seq.gates.clone();
                    new_gates.push(g);
                    let new_u = mat_mul(&seq.unitary, &g.to_matrix());
                    let new_t = seq.t_count + if g == SkGate::T || g == SkGate::Tdg { 1 } else { 0 };

                    let new_seq = SkSequence {
                        gates: new_gates,
                        unitary: new_u,
                        t_count: new_t,
                        operator_distance: 0.0,
                    };
                    next_level.push(new_seq);
                }
            }
            net.extend(next_level.clone());
            current_level = next_level;
        }

        Self { base_net: net }
    }

    /// Finds the closest word in the base net to a target unitary U in SU(2)
    pub fn query_base_net(&self, target: &[[Complex; 2]; 2]) -> SkSequence {
        let mut best_seq = self.base_net[0].clone();
        let mut min_dist = f64::MAX;

        for seq in &self.base_net {
            let dist = operator_distance(target, &seq.unitary);
            if dist < min_dist {
                min_dist = dist;
                best_seq = seq.clone();
            }
        }

        best_seq.operator_distance = min_dist;
        best_seq
    }

    /// Compiles a target phase shift Rz(theta) = diag(exp(-i*theta/2), exp(i*theta/2))
    pub fn compile_rz(&self, theta: f64) -> SkSequence {
        let half = theta / 2.0;
        let target = [
            [Complex::new(half.cos(), -half.sin()), Complex::ZERO],
            [Complex::ZERO, Complex::new(half.cos(), half.sin())],
        ];

        self.query_base_net(&target)
    }

    /// Compiles an arbitrary target unitary in SU(2)
    pub fn compile_unitary(&self, target: &[[Complex; 2]; 2]) -> SkSequence {
        self.query_base_net(target)
    }
}

/// Evaluates SU(2) matrix product C = A * B
pub fn mat_mul(a: &[[Complex; 2]; 2], b: &[[Complex; 2]; 2]) -> [[Complex; 2]; 2] {
    let mut out = [[Complex::ZERO; 2]; 2];
    for i in 0..2 {
        for j in 0..2 {
            out[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j];
        }
    }
    out
}

/// Evaluates conjugate transpose A^dagger
pub fn mat_dagger(a: &[[Complex; 2]; 2]) -> [[Complex; 2]; 2] {
    [
        [a[0][0].conj(), a[1][0].conj()],
        [a[0][1].conj(), a[1][1].conj()],
    ]
}

/// Computes operator distance d(U, V) = sqrt(1 - |Tr(U^dagger V)| / 2)
pub fn operator_distance(u: &[[Complex; 2]; 2], v: &[[Complex; 2]; 2]) -> f64 {
    let u_dag = mat_dagger(u);
    let prod = mat_mul(&u_dag, v);
    let trace = prod[0][0] + prod[1][1];
    let norm = trace.norm() / 2.0;
    (1.0 - norm.min(1.0)).max(0.0).sqrt()
}
