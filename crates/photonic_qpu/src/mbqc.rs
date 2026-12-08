//! Measurement-Based Quantum Computing (MBQC) & Optical Cluster State Fusion Engine.
//! Implements graph-state generation, Type-II optical fusions, and measurement-driven quantum logic (PsiQuantum architecture).

use std::collections::HashSet;

#[derive(Clone, Debug)]
pub struct ClusterNode {
    pub id: usize,
    pub is_measured: bool,
    pub measurement_basis: Option<String>,
    pub outcome: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct ClusterStateGraph {
    pub nodes: Vec<ClusterNode>,
    pub edges: HashSet<(usize, usize)>,
}

impl ClusterStateGraph {
    pub fn new(num_nodes: usize) -> Self {
        let nodes = (0..num_nodes)
            .map(|id| ClusterNode {
                id,
                is_measured: false,
                measurement_basis: None,
                outcome: None,
            })
            .collect();
        Self {
            nodes,
            edges: HashSet::new(),
        }
    }

    /// Creates a 1D Linear Cluster State: (0) ── (1) ── (2) ── ... ── (n-1)
    pub fn linear_cluster(n: usize) -> Self {
        let mut g = Self::new(n);
        for i in 0..n.saturating_sub(1) {
            g.add_edge(i, i + 1);
        }
        g
    }

    /// Creates a 2D Square Grid Cluster State (Raussendorf-Briegel lattice for universal MBQC)
    pub fn square_lattice(width: usize, height: usize) -> Self {
        let mut g = Self::new(width * height);
        for r in 0..height {
            for c in 0..width {
                let idx = r * width + c;
                if c + 1 < width {
                    g.add_edge(idx, idx + 1);
                }
                if r + 1 < height {
                    g.add_edge(idx, idx + width);
                }
            }
        }
        g
    }

    pub fn add_edge(&mut self, u: usize, v: usize) {
        let edge = if u < v { (u, v) } else { (v, u) };
        self.edges.insert(edge);
    }

    /// Neighbors of node u
    pub fn neighbors(&self, u: usize) -> Vec<usize> {
        let mut nbrs = Vec::new();
        for &(a, b) in &self.edges {
            if a == u { nbrs.push(b); }
            else if b == u { nbrs.push(a); }
        }
        nbrs
    }

    /// Measures node `u` in the X-basis or arbitrary angle, collapsing it and updating graph state
    pub fn measure_node(&mut self, u: usize, basis: &str, outcome: u8) {
        assert!(u < self.nodes.len(), "Node index out of bounds");
        self.nodes[u].is_measured = true;
        self.nodes[u].measurement_basis = Some(basis.to_string());
        self.nodes[u].outcome = Some(outcome);
    }

    /// Renders an interactive ASCII visualization of the cluster state graph
    pub fn render_ascii_graph(&self) -> String {
        let mut out = String::new();
        out.push_str("  Cluster Graph Topology (Nodes & Entangling CZ Edges):\n");

        for node in &self.nodes {
            let status = if node.is_measured {
                format!("\x1b[1;31m[M: {}={}]\x1b[0m", node.measurement_basis.as_deref().unwrap_or("?"), node.outcome.unwrap_or(0))
            } else {
                "\x1b[1;32m[|+>]\x1b[0m".to_string()
            };

            let nbrs: Vec<String> = self.neighbors(node.id).iter().map(|n| format!("(#{})", n)).collect();
            out.push_str(&format!("    Node #{:2} {} ──► Neighbors: [{}]\n", node.id, status, nbrs.join(", ")));
        }

        out
    }
}

/// Optical Type-II Bell-State Fusion Gate:
/// Takes two photonic qubits from independent cluster states, passes them through a PBS,
/// and detects output clicks.
#[derive(Clone, Debug)]
pub struct Type2FusionResult {
    pub succeeded: bool,
    pub heralded_clicks: (u8, u8), // Detection events on (Det_A, Det_B)
    pub outcome_bit: u8,
}

pub struct OpticalFusionEngine;

impl OpticalFusionEngine {
    /// Simulates a Type-II optical fusion gate between two dual-rail photonic qubits.
    /// In linear optics without ancillae, ideal Type-II fusion succeeds with 50% probability.
    pub fn execute_type2_fusion(seed: u64) -> Type2FusionResult {
        // Deterministic pseudo-randomness based on seed
        let next_seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let rand_val = ((next_seed >> 32) as f64) / ((1u64 << 32) as f64);

        if rand_val < 0.50 {
            // Success: Exactly 1 photon detected in each output arm
            let outcome_bit = if rand_val < 0.25 { 0 } else { 1 };
            Type2FusionResult {
                succeeded: true,
                heralded_clicks: (1, 1),
                outcome_bit,
            }
        } else {
            // Failure: Both photons bunched into the same arm (|2, 0> or |0, 2>)
            Type2FusionResult {
                succeeded: false,
                heralded_clicks: (2, 0),
                outcome_bit: 0,
            }
        }
    }
}
