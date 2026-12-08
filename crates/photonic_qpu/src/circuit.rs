//! Circuit composition and ASCII schematic diagram rendering.

use crate::gates::PhotonicGate;
use crate::matrix::UnitaryMatrix;

#[derive(Clone, Debug)]
pub struct PhotonicCircuit {
    pub modes: usize,
    pub gates: Vec<PhotonicGate>,
}

impl PhotonicCircuit {
    pub fn new(modes: usize) -> Self {
        Self {
            modes,
            gates: Vec::new(),
        }
    }

    pub fn add(&mut self, gate: PhotonicGate) -> &mut Self {
        self.gates.push(gate);
        self
    }

    /// Computes the overall unitary transfer matrix of the circuit
    pub fn compile_unitary(&self) -> UnitaryMatrix {
        let mut u = UnitaryMatrix::identity(self.modes);
        for gate in &self.gates {
            let gate_u = gate.to_unitary(self.modes);
            u = gate_u.matmul(&u);
        }
        u
    }

    /// Renders an interactive ASCII circuit diagram
    pub fn render_ascii(&self) -> String {
        let mut lines: Vec<String> = (0..self.modes)
            .map(|m| format!("Mode {:2}: ──", m))
            .collect();

        for gate in &self.gates {
            let label = gate.name();
            let pad_len = label.len().max(6);

            match gate {
                PhotonicGate::BeamSplitter5050 { mode_a, mode_b }
                | PhotonicGate::BeamSplitter { mode_a, mode_b, .. }
                | PhotonicGate::MZI { mode_a, mode_b, .. } => {
                    let min_m = (*mode_a).min(*mode_b);
                    let max_m = (*mode_a).max(*mode_b);

                    for m in 0..self.modes {
                        if m == min_m {
                            lines[m].push_str(&format!("──[{:^width$}]──", label, width = pad_len));
                        } else if m == max_m {
                            lines[m].push_str(&format!("──[{:^width$}]──", "───────", width = pad_len));
                        } else if m > min_m && m < max_m {
                            lines[m].push_str(&format!("──│{:^width$}│──", " ", width = pad_len));
                        } else {
                            lines[m].push_str(&format!("────{:^width$}────", "─", width = pad_len));
                        }
                    }
                }

                PhotonicGate::PhaseShift { mode, phi } => {
                    for m in 0..self.modes {
                        if m == *mode {
                            let text = format!("PS({:.2})", phi);
                            lines[m].push_str(&format!("──[{:^width$}]──", text, width = pad_len));
                        } else {
                            lines[m].push_str(&format!("────{:^width$}────", "─", width = pad_len));
                        }
                    }
                }

                PhotonicGate::QubitHadamard { qubit }
                | PhotonicGate::QubitPauliX { qubit }
                | PhotonicGate::QubitPauliY { qubit }
                | PhotonicGate::QubitPauliZ { qubit }
                | PhotonicGate::QubitS { qubit }
                | PhotonicGate::QubitT { qubit }
                | PhotonicGate::QubitRz { qubit, .. }
                | PhotonicGate::QubitRx { qubit, .. }
                | PhotonicGate::QubitRy { qubit, .. } => {
                    let m0 = qubit * 2;
                    let m1 = qubit * 2 + 1;
                    for m in 0..self.modes {
                        if m == m0 {
                            lines[m].push_str(&format!("──[{:^width$}]──", label, width = pad_len));
                        } else if m == m1 {
                            lines[m].push_str(&format!("──[{:^width$}]──", "dual-rail", width = pad_len));
                        } else {
                            lines[m].push_str(&format!("────{:^width$}────", "─", width = pad_len));
                        }
                    }
                }

                PhotonicGate::CZ { ctrl_qubit, target_qubit }
                | PhotonicGate::CNOT { ctrl_qubit, target_qubit } => {
                    let c = ctrl_qubit * 2;
                    let t = target_qubit * 2;
                    for m in 0..self.modes {
                        if m == c {
                            lines[m].push_str(&format!("──●──[{:^width$}]──", "Ctrl", width = pad_len));
                        } else if m == t {
                            lines[m].push_str(&format!("──⊕──[{:^width$}]──", label, width = pad_len));
                        } else {
                            lines[m].push_str(&format!("──────{:^width$}────", "─", width = pad_len));
                        }
                    }
                }

                _ => {
                    for m in 0..self.modes {
                        lines[m].push_str(&format!("──[{:^width$}]──", label, width = pad_len));
                    }
                }
            }
        }

        // Add detector symbols at the end
        for m in 0..self.modes {
            lines[m].push_str("──[ D ]");
        }

        lines.join("\n")
    }
}
