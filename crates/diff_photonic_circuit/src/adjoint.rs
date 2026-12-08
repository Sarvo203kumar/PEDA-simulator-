//! Hand-written Adjoint Sensitivities (Analytic Reverse-Mode Vector-Jacobian Product).
//!
//! Based on Tellegen electromagnetic reciprocity and adjoint state methods.
//! Evaluates exact parameter gradients of arbitrary scalar circuit loss functions
//! with O(1) memory and single-solve computational overhead.

use crate::schur::CompiledCircuit;
use diff_photonic_core::{Complex, MatrixC64, Result};
use std::collections::HashMap;

/// Result of a forward solve storing state matrices needed for reverse-mode VJP.
pub struct ForwardState {
    pub s_circuit: MatrixC64,
    pub x_internal: MatrixC64, // X = (C - S_II)^-1 * S_IE
    pub s_ii: MatrixC64,
    pub s_ei: MatrixC64,
    pub s_ie: MatrixC64,
    pub s_ee: MatrixC64,
}

impl CompiledCircuit {
    /// Perform forward solve returning internal wave states for subsequent adjoint evaluation.
    pub fn forward_with_state(
        &self,
        component_s_matrices: &HashMap<String, MatrixC64>,
    ) -> Result<ForwardState> {
        let total_ports = self.global_port_to_idx.len();
        let mut s_global = MatrixC64::zeros(total_ports, total_ports);

        for (comp_id, mat) in component_s_matrices {
            let prefix = format!("{comp_id}.");
            let mut matches: Vec<(String, usize)> = self
                .global_port_to_idx
                .iter()
                .filter(|(k, _)| k.starts_with(&prefix))
                .map(|(k, &v)| (k.clone(), v))
                .collect();
            matches.sort_by_key(|m| m.1);
            let port_indices: Vec<usize> = matches.into_iter().map(|m| m.1).collect();

            for (local_r, &glob_r) in port_indices.iter().enumerate() {
                for (local_c, &glob_c) in port_indices.iter().enumerate() {
                    s_global.set(glob_r, glob_c, mat.get(local_r, local_c));
                }
            }
        }

        let s_ee = s_global.submatrix(&self.external_indices, &self.external_indices);
        let s_ei = s_global.submatrix(&self.external_indices, &self.internal_indices);
        let s_ie = s_global.submatrix(&self.internal_indices, &self.external_indices);
        let s_ii = s_global.submatrix(&self.internal_indices, &self.internal_indices);

        if self.internal_indices.is_empty() {
            return Ok(ForwardState {
                s_circuit: s_ee.clone(),
                x_internal: MatrixC64::zeros(0, self.external_indices.len()),
                s_ii,
                s_ei,
                s_ie,
                s_ee,
            });
        }

        let c_minus_s_ii = self.c_matrix.sub(&s_ii)?;
        let x_internal = c_minus_s_ii.solve(&s_ie)?;
        let s_circuit = s_ee.add(&s_ei.matmul(&x_internal))?;

        Ok(ForwardState {
            s_circuit,
            x_internal,
            s_ii,
            s_ei,
            s_ie,
            s_ee,
        })
    }

    /// Reverse-mode adjoint sensitivity:
    /// Computes d(Loss)/d(p_k) for all design parameters given the upstream loss gradient seed d(Loss)/d(S_circuit).
    pub fn backward_vjp(
        &self,
        forward: &ForwardState,
        loss_grad_s: &MatrixC64, // S_bar = d(Loss)/d(S_circuit)
        component_jacobians: &HashMap<String, HashMap<String, MatrixC64>>, // comp_id -> { param_name -> dS/dp }
    ) -> Result<HashMap<String, f64>> {
        let mut param_gradients: HashMap<String, f64> = HashMap::new();

        // If no internal ports, gradient is directly Tr(S_bar^H * dS_EE/dp)
        if self.internal_indices.is_empty() {
            for (comp_id, params) in component_jacobians {
                for (param_name, ds_dp) in params {
                    let mut grad = 0.0;
                    for r in 0..loss_grad_s.rows {
                        for c in 0..loss_grad_s.cols {
                            grad += (loss_grad_s.get(r, c).conj() * ds_dp.get(r, c)).re;
                        }
                    }
                    param_gradients.insert(format!("{comp_id}.{param_name}"), grad);
                }
            }
            return Ok(param_gradients);
        }

        // Solve adjoint linear system: (C - S_II)^H * V = S_EI^H * S_bar
        // Note: (C - S_II)^H = C^T - S_II^H = C - S_II^H (since C is real symmetric)
        let c_minus_s_ii_dagger = self.c_matrix.sub(&forward.s_ii.dagger())?;
        let rhs_adjoint = forward.s_ei.dagger().matmul(loss_grad_s);
        let v_adjoint = c_minus_s_ii_dagger.solve(&rhs_adjoint)?;

        // Now for each component parameter p_k, compute the exact trace differential:
        // dL/dp = Re( Tr( S_bar^H * dS_EE + S_bar^H * dS_EI * X + V^H * dS_IE + V^H * dS_II * X ) )
        let x = &forward.x_internal;
        let v_dagger = v_adjoint.dagger();
        let s_bar_dagger = loss_grad_s.dagger();

        let total_ports = self.global_port_to_idx.len();

        for (comp_id, params) in component_jacobians {
            let prefix = format!("{comp_id}.");
            let mut matches: Vec<(String, usize)> = self
                .global_port_to_idx
                .iter()
                .filter(|(k, _)| k.starts_with(&prefix))
                .map(|(k, &v)| (k.clone(), v))
                .collect();
            matches.sort_by_key(|m| m.1);
            let port_indices: Vec<usize> = matches.into_iter().map(|m| m.1).collect();

            for (param_name, ds_local) in params {
                // Embed local dS/dp into global coordinates
                let mut ds_global = MatrixC64::zeros(total_ports, total_ports);
                for (local_r, &glob_r) in port_indices.iter().enumerate() {
                    for (local_c, &glob_c) in port_indices.iter().enumerate() {
                        ds_global.set(glob_r, glob_c, ds_local.get(local_r, local_c));
                    }
                }

                let ds_ee = ds_global.submatrix(&self.external_indices, &self.external_indices);
                let ds_ei = ds_global.submatrix(&self.external_indices, &self.internal_indices);
                let ds_ie = ds_global.submatrix(&self.internal_indices, &self.external_indices);
                let ds_ii = ds_global.submatrix(&self.internal_indices, &self.internal_indices);

                // Term 1: Tr(S_bar^H * dS_EE)
                let term1 = trace_prod(&s_bar_dagger, &ds_ee);

                // Term 2: Tr(S_bar^H * dS_EI * X) = Tr(X * S_bar^H * dS_EI)
                let ds_ei_x = ds_ei.matmul(x);
                let term2 = trace_prod(&s_bar_dagger, &ds_ei_x);

                // Term 3: Tr(V^H * dS_IE)
                let term3 = trace_prod(&v_dagger, &ds_ie);

                // Term 4: Tr(V^H * dS_II * X)
                let ds_ii_x = ds_ii.matmul(x);
                let term4 = trace_prod(&v_dagger, &ds_ii_x);

                let total_grad = (term1 + term2 + term3 + term4).re;
                param_gradients.insert(format!("{comp_id}.{param_name}"), total_grad);
            }
        }

        Ok(param_gradients)
    }
}

/// Computes Tr(A * B) without forming the full matrix product.
#[inline(always)]
fn trace_prod(a: &MatrixC64, b: &MatrixC64) -> Complex {
    assert_eq!(a.cols, b.rows, "Matrix dimension mismatch in trace_prod");
    let mut tr = Complex::ZERO;
    let n = a.rows.min(b.cols);
    for i in 0..n {
        for k in 0..a.cols {
            tr += a.get(i, k) * b.get(k, i);
        }
    }
    tr
}
