//! Frequency-domain Modified Nodal Analysis (MNA) & Schur Complement S-Matrix Solver.

use crate::circuit::CircuitNetlist;
use diff_photonic_core::{Complex, MatrixC64, PhotonicError, Result, SMatrix};
use std::collections::{HashMap, HashSet};

/// Compiled circuit topology indices for fast frequency sweeps.
pub struct CompiledCircuit {
    pub external_names: Vec<String>,
    pub internal_names: Vec<String>,
    pub external_indices: Vec<usize>,
    pub internal_indices: Vec<usize>,
    pub c_matrix: MatrixC64,
    pub global_port_to_idx: HashMap<String, usize>,
}

impl CompiledCircuit {
    /// Compiles circuit netlist topology into port index partitions and internal connection matrix C.
    pub fn compile(netlist: &CircuitNetlist, component_ports: &HashMap<String, Vec<String>>) -> Result<Self> {
        let mut all_ports: Vec<String> = Vec::new();
        let mut global_port_to_idx: HashMap<String, usize> = HashMap::new();

        // Enumerate all component ports in deterministic order
        let mut sorted_comp_ids: Vec<String> = netlist.components.keys().cloned().collect();
        sorted_comp_ids.sort();

        for comp_id in &sorted_comp_ids {
            let ports = component_ports.get(comp_id).ok_or_else(|| {
                PhotonicError::PortNotFound(format!("Ports for component '{comp_id}' not provided"))
            })?;
            for p in ports {
                let full_name = format!("{comp_id}.{p}");
                let idx = all_ports.len();
                global_port_to_idx.insert(full_name.clone(), idx);
                all_ports.push(full_name);
            }
        }

        // Determine external ports
        let mut external_names = Vec::new();
        let mut external_indices = Vec::new();
        let mut external_set = HashSet::new();

        for ext in &netlist.external_ports {
            let full_name = &ext.maps_to;
            let idx = *global_port_to_idx
                .get(full_name)
                .ok_or_else(|| PhotonicError::PortNotFound(full_name.clone()))?;
            external_names.push(ext.name.clone());
            external_indices.push(idx);
            external_set.insert(idx);
        }

        // Determine internal ports (those connected via netlist connections)
        let mut internal_names = Vec::new();
        let mut internal_indices = Vec::new();
        let mut internal_set = HashSet::new();

        for conn in &netlist.connections {
            let idx_from = *global_port_to_idx
                .get(&conn.from)
                .ok_or_else(|| PhotonicError::PortNotFound(conn.from.clone()))?;
            let idx_to = *global_port_to_idx
                .get(&conn.to)
                .ok_or_else(|| PhotonicError::PortNotFound(conn.to.clone()))?;

            if external_set.contains(&idx_from) || external_set.contains(&idx_to) {
                return Err(PhotonicError::IllegalConnection(format!(
                    "Port cannot be both internal connection and external pin: '{}' <-> '{}'",
                    conn.from, conn.to
                )));
            }

            if internal_set.insert(idx_from) {
                internal_indices.push(idx_from);
                internal_names.push(conn.from.clone());
            }
            if internal_set.insert(idx_to) {
                internal_indices.push(idx_to);
                internal_names.push(conn.to.clone());
            }
        }

        // Build internal connection permutation matrix C
        let num_internal = internal_indices.len();
        let internal_idx_map: HashMap<usize, usize> = internal_indices
            .iter()
            .enumerate()
            .map(|(loc, &glob)| (glob, loc))
            .collect();

        let mut c_mat = MatrixC64::zeros(num_internal, num_internal);
        for conn in &netlist.connections {
            let glob_from = global_port_to_idx[&conn.from];
            let glob_to = global_port_to_idx[&conn.to];
            let loc_from = internal_idx_map[&glob_from];
            let loc_to = internal_idx_map[&glob_to];

            c_mat.set(loc_from, loc_to, Complex::ONE);
            c_mat.set(loc_to, loc_from, Complex::ONE);
        }

        Ok(Self {
            external_names,
            internal_names,
            external_indices,
            internal_indices,
            c_matrix: c_mat,
            global_port_to_idx,
        })
    }

    /// Solves the Schur complement reduction for a given component S-matrix dictionary at wavelength lambda.
    pub fn solve(&self, component_s_matrices: &HashMap<String, MatrixC64>, wavelength_m: f64) -> Result<SMatrix> {
        let total_ports = self.global_port_to_idx.len();
        let mut s_global = MatrixC64::zeros(total_ports, total_ports);

        // Populate block diagonal global S-matrix
        for (comp_id, mat) in component_s_matrices {
            let mut port_indices = Vec::new();
            let mut p_idx = 0;
            while let Some(&idx) = self.global_port_to_idx.get(&format!("{comp_id}.port_{p_idx}")) {
                port_indices.push(idx);
                p_idx += 1;
            }
            if port_indices.is_empty() {
                // Try looking up with component ports directly
                let prefix = format!("{comp_id}.");
                let mut matches: Vec<(String, usize)> = self
                    .global_port_to_idx
                    .iter()
                    .filter(|(k, _)| k.starts_with(&prefix))
                    .map(|(k, &v)| (k.clone(), v))
                    .collect();
                matches.sort_by_key(|m| m.1);
                port_indices = matches.into_iter().map(|m| m.1).collect();
            }

            assert_eq!(
                mat.rows,
                port_indices.len(),
                "Component S-matrix size mismatch for '{comp_id}'"
            );

            for (local_r, &glob_r) in port_indices.iter().enumerate() {
                for (local_c, &glob_c) in port_indices.iter().enumerate() {
                    s_global.set(glob_r, glob_c, mat.get(local_r, local_c));
                }
            }
        }

        // Submatrix extraction: S_EE, S_EI, S_IE, S_II
        let s_ee = s_global.submatrix(&self.external_indices, &self.external_indices);
        let s_ei = s_global.submatrix(&self.external_indices, &self.internal_indices);
        let s_ie = s_global.submatrix(&self.internal_indices, &self.external_indices);
        let s_ii = s_global.submatrix(&self.internal_indices, &self.internal_indices);

        // If there are no internal ports, circuit S-matrix is simply S_EE
        if self.internal_indices.is_empty() {
            return SMatrix::new(self.external_names.clone(), wavelength_m, s_ee);
        }

        // Solve (C - S_II) * X = S_IE
        let c_minus_s_ii = self.c_matrix.sub(&s_ii)?;
        let x = c_minus_s_ii.solve(&s_ie)?;

        // S_circuit = S_EE + S_EI * X
        let s_ei_x = s_ei.matmul(&x);
        let s_circuit_mat = s_ee.add(&s_ei_x)?;

        SMatrix::new(self.external_names.clone(), wavelength_m, s_circuit_mat)
    }
}
