//! Adjoint Electromagnetic Topology Optimization (Inverse Design).
//!
//! Performs density-based inverse design over 2D photonic permittivity distributions using:
//! - Exact two-simulation Maxwell Adjoint gradients via `FdtdSolver2D`
//! - Conic spatial density filtering (enforcing minimum fabrication feature size)
//! - Continuation tanh Heaviside projection for binary Si/SiO2 convergence
//! - Adam gradient ascent and GDSII boundary polygon extraction

use crate::fdtd::{FdtdConfig, FdtdMonitorSpec, FdtdSolver2D, FdtdSourceSpec, MonitorAxis};
use diff_photonic_core::{Complex, Result};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const EPS0: f64 = 8.854_187_817e-12;
const C0: f64 = 299_792_458.0;

/// Rectangular sub-domain of the FDTD grid whose permittivity is optimized.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct DesignRegionBox {
    pub x_start: usize,
    pub x_end: usize,
    pub y_start: usize,
    pub y_end: usize,
}

impl DesignRegionBox {
    pub fn width(&self) -> usize {
        self.x_end.saturating_sub(self.x_start)
    }

    pub fn height(&self) -> usize {
        self.y_end.saturating_sub(self.y_start)
    }

    pub fn num_vars(&self) -> usize {
        self.width() * self.height()
    }
}

/// Configuration for 2D Electromagnetic Topology Optimization.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TopologyOptimizerConfig {
    pub nx: usize,
    pub ny: usize,
    pub dx_m: f64,
    pub pml_cells: usize,
    pub num_steps: usize,
    pub wavelength_m: f64,
    pub n_core: f64,
    pub n_clad: f64,
    pub design_box: DesignRegionBox,
    pub filter_radius_cells: f64,
    pub beta_start: f64,
    pub beta_end: f64,
    pub max_iters: usize,
    pub learning_rate: f64,
}

/// Result of Adjoint EM Topology Optimization.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TopologyOptimizationResult {
    pub iterations_run: usize,
    pub initial_objective: f64,
    pub final_objective: f64,
    pub initial_transmission: f64,
    pub final_transmission: f64,
    pub binary_fraction: f64,
    pub objective_history: Vec<f64>,
    pub final_rho_projected: Vec<f64>, // Flattened design_box width * height in [0, 1]
    pub final_eps_r: Vec<f64>,         // Flattened nx * ny permittivity grid
    pub polygons_um: Vec<Vec<(f64, f64)>>, // Extracted core polygons for GDSII tape-out
}

/// Result of Fabrication-Robust Multi-Wavelength 1x2 Splitter Optimization (Phase 7).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RobustSplitterResult {
    pub wavelengths_m: Vec<f64>,
    pub nominal_total_transmission: f64,
    pub eroded_total_transmission: f64,
    pub dilated_total_transmission: f64,
    pub worst_corner_transmission: f64,
    pub channel_imbalance_pct: f64,
    pub binary_fraction: f64,
    pub final_eps_r: Vec<f64>,
    pub polygons_um: Vec<Vec<(f64, f64)>>,
}

/// Pure-Rust Maxwell Adjoint Topology Optimizer.
pub struct AdjointTopologyOptimizer;

impl AdjointTopologyOptimizer {
    /// Applies normalized 2D conic spatial filter W * rho inside the design region.
    pub fn apply_conic_filter(
        rho: &[f64],
        w_cells: usize,
        h_cells: usize,
        radius_cells: f64,
    ) -> Vec<f64> {
        if radius_cells <= 1.0 {
            return rho.to_vec();
        }
        let r_ceil = radius_cells.ceil() as isize;
        let mut out = vec![0.0; w_cells * h_cells];

        for ix in 0..w_cells {
            for iy in 0..h_cells {
                let mut sum_w = 0.0;
                let mut sum_wr = 0.0;
                for dx in -r_ceil..=r_ceil {
                    let nx_i = ix as isize + dx;
                    if nx_i < 0 || nx_i >= w_cells as isize {
                        continue;
                    }
                    for dy in -r_ceil..=r_ceil {
                        let ny_i = iy as isize + dy;
                        if ny_i < 0 || ny_i >= h_cells as isize {
                            continue;
                        }
                        let dist = ((dx * dx + dy * dy) as f64).sqrt();
                        if dist < radius_cells {
                            let w = radius_cells - dist;
                            sum_w += w;
                            sum_wr += w * rho[nx_i as usize * h_cells + ny_i as usize];
                        }
                    }
                }
                out[ix * h_cells + iy] = sum_wr / sum_w.max(1e-12);
            }
        }
        out
    }

    /// Adjoint (transpose) of the conic spatial density filter: dJ/d(rho) = W^T * dJ/d(rho_tilde).
    pub fn apply_conic_filter_transpose(
        grad_tilde: &[f64],
        w_cells: usize,
        h_cells: usize,
        radius_cells: f64,
    ) -> Vec<f64> {
        if radius_cells <= 1.0 {
            return grad_tilde.to_vec();
        }
        let r_ceil = radius_cells.ceil() as isize;
        let mut norm_weights = vec![0.0; w_cells * h_cells];

        for ix in 0..w_cells {
            for iy in 0..h_cells {
                let mut sum_w = 0.0;
                for dx in -r_ceil..=r_ceil {
                    let nx_i = ix as isize + dx;
                    if nx_i < 0 || nx_i >= w_cells as isize {
                        continue;
                    }
                    for dy in -r_ceil..=r_ceil {
                        let ny_i = iy as isize + dy;
                        if ny_i < 0 || ny_i >= h_cells as isize {
                            continue;
                        }
                        let dist = ((dx * dx + dy * dy) as f64).sqrt();
                        if dist < radius_cells {
                            sum_w += radius_cells - dist;
                        }
                    }
                }
                norm_weights[ix * h_cells + iy] = sum_w.max(1e-12);
            }
        }

        let mut grad_rho = vec![0.0; w_cells * h_cells];
        for ix in 0..w_cells {
            for iy in 0..h_cells {
                let g_scaled = grad_tilde[ix * h_cells + iy] / norm_weights[ix * h_cells + iy];
                for dx in -r_ceil..=r_ceil {
                    let nx_i = ix as isize + dx;
                    if nx_i < 0 || nx_i >= w_cells as isize {
                        continue;
                    }
                    for dy in -r_ceil..=r_ceil {
                        let ny_i = iy as isize + dy;
                        if ny_i < 0 || ny_i >= h_cells as isize {
                            continue;
                        }
                        let dist = ((dx * dx + dy * dy) as f64).sqrt();
                        if dist < radius_cells {
                            grad_rho[nx_i as usize * h_cells + ny_i as usize] +=
                                (radius_cells - dist) * g_scaled;
                        }
                    }
                }
            }
        }
        grad_rho
    }

    /// Smooth Heaviside tanh projection & derivative with respect to filtered density.
    #[inline]
    pub fn project_tanh(rho_tilde: f64, beta: f64) -> (f64, f64) {
        Self::project_tanh_threshold(rho_tilde, beta, 0.5)
    }

    /// Lithography-bias-aware Heaviside tanh projection at arbitrary threshold `eta` in (0, 1).
    /// eta > 0.5 corresponds to over-etching (eroded silicon), eta < 0.5 to under-etching (dilated silicon).
    #[inline]
    pub fn project_tanh_threshold(rho_tilde: f64, beta: f64, eta: f64) -> (f64, f64) {
        if beta < 1e-3 {
            return (rho_tilde.clamp(0.0, 1.0), 1.0);
        }
        let denom = (beta * eta).tanh() + (beta * (1.0 - eta)).tanh();
        let rho_bar = ((beta * eta).tanh() + (beta * (rho_tilde - eta)).tanh()) / denom.max(1e-12);
        let sech = 1.0 / (beta * (rho_tilde - eta)).cosh();
        let deriv = (beta * sech * sech) / denom.max(1e-12);
        (rho_bar.clamp(0.0, 1.0), deriv)
    }

    /// Builds full FDTD permittivity grid at explicit threshold bias `eta`.
    pub fn build_eps_with_threshold(
        cfg: &TopologyOptimizerConfig,
        eps_bg: &[f64],
        rho: &[f64],
        beta: f64,
        eta: f64,
    ) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let w = cfg.design_box.width();
        let h = cfg.design_box.height();
        let rho_tilde = Self::apply_conic_filter(rho, w, h, cfg.filter_radius_cells);

        let eps_clad = cfg.n_clad * cfg.n_clad;
        let eps_core = cfg.n_core * cfg.n_core;
        let delta_eps = eps_core - eps_clad;

        let mut rho_proj = Vec::with_capacity(w * h);
        let mut d_proj = Vec::with_capacity(w * h);
        let mut eps_r = eps_bg.to_vec();

        for ix in 0..w {
            for iy in 0..h {
                let local_idx = ix * h + iy;
                let (p, dp) = Self::project_tanh_threshold(rho_tilde[local_idx], beta, eta);
                rho_proj.push(p);
                d_proj.push(dp);
                let gx = cfg.design_box.x_start + ix;
                let gy = cfg.design_box.y_start + iy;
                eps_r[gx * cfg.ny + gy] = eps_clad + p * delta_eps;
            }
        }

        (eps_r, rho_proj, d_proj)
    }

    /// Builds full FDTD permittivity grid by embedding projected densities into the design box.
    pub fn build_eps_with_design(
        cfg: &TopologyOptimizerConfig,
        eps_bg: &[f64],
        rho: &[f64],
        beta: f64,
    ) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let w = cfg.design_box.width();
        let h = cfg.design_box.height();
        let rho_tilde = Self::apply_conic_filter(rho, w, h, cfg.filter_radius_cells);

        let eps_clad = cfg.n_clad * cfg.n_clad;
        let eps_core = cfg.n_core * cfg.n_core;
        let delta_eps = eps_core - eps_clad;

        let mut rho_proj = Vec::with_capacity(w * h);
        let mut d_proj = Vec::with_capacity(w * h);
        let mut eps_r = eps_bg.to_vec();

        for ix in 0..w {
            for iy in 0..h {
                let local_idx = ix * h + iy;
                let (p, dp) = Self::project_tanh(rho_tilde[local_idx], beta);
                rho_proj.push(p);
                d_proj.push(dp);
                let gx = cfg.design_box.x_start + ix;
                let gy = cfg.design_box.y_start + iy;
                eps_r[gx * cfg.ny + gy] = eps_clad + p * delta_eps;
            }
        }

        (eps_r, rho_proj, d_proj)
    }

    /// Computes exact modal-overlap objective |c|^2 and Maxwell adjoint gradient d(|c|^2)/d(rho)
    /// using exactly TWO FDTD simulations (forward + unit-current adjoint).
    pub fn evaluate_objective_and_gradient(
        cfg: &TopologyOptimizerConfig,
        eps_bg: &[f64],
        rho: &[f64],
        beta: f64,
        fwd_src: &FdtdSourceSpec,
        out_mon: &FdtdMonitorSpec,
        target_mode_weights: &[f64],
    ) -> Result<(f64, Vec<f64>, Vec<f64>, Vec<f64>, f64)> {
        let (eps_r, rho_proj, d_proj) = Self::build_eps_with_design(cfg, eps_bg, rho, beta);

        let mut fdtd_cfg = FdtdConfig::new(cfg.nx, cfg.ny, cfg.dx_m, cfg.wavelength_m, cfg.num_steps);
        fdtd_cfg.pml_cells = cfg.pml_cells;
        fdtd_cfg.record_interior_dft = true;

        // 1. Forward FDTD Simulation
        let fwd_res = FdtdSolver2D::run(
            &fdtd_cfg,
            &eps_r,
            &[fwd_src.clone()],
            &[out_mon.clone()],
        )?;

        let span_len = out_mon.span_end.saturating_sub(out_mon.span_start);
        assert_eq!(target_mode_weights.len(), span_len);

        let mut c = Complex::ZERO;
        for k in 0..span_len {
            let e_k = Complex::new(fwd_res.monitor_ez_re[0][k], fwd_res.monitor_ez_im[0][k]);
            c += Complex::new(target_mode_weights[k], 0.0) * e_k;
        }
        let obj = c.norm_sqr();
        let out_flux = fwd_res.monitor_flux[0].1;

        // 2. Construct Adjoint Current Source along output monitor weighted by target_mode_weights
        let mut adj_pts = Vec::with_capacity(span_len);
        for k in 0..span_len {
            let (ix, jy) = match out_mon.axis {
                MonitorAxis::VerticalX => (out_mon.pos_idx, out_mon.span_start + k),
                MonitorAxis::HorizontalY => (out_mon.span_start + k, out_mon.pos_idx),
            };
            adj_pts.push((ix, jy, target_mode_weights[k]));
        }

        let mut adj_src = fwd_src.clone();
        adj_src.point_weights = adj_pts;
        adj_src.is_current_source = true;

        let adj_res = FdtdSolver2D::run(&fdtd_cfg, &eps_r, &[adj_src], &[])?;

        // 3. Exact Maxwell Adjoint Sensitivity:
        // d(|c|^2)/d(eps_r) = Re( (2 * i * omega * EPS0 / S_dft) * c^* * Ez_fwd * Ez_adj )
        let omega = 2.0 * PI * C0 / cfg.wavelength_m;
        let s_dft = Complex::new(adj_res.primary_source_dft_re, adj_res.primary_source_dft_im);
        let kappa = Complex::new(0.0, 2.0 * omega * EPS0) / s_dft;
        let prefactor = kappa * c.conj();

        let w = cfg.design_box.width();
        let h = cfg.design_box.height();
        let delta_eps = cfg.n_core * cfg.n_core - cfg.n_clad * cfg.n_clad;

        let mut grad_tilde = vec![0.0; w * h];
        for ix in 0..w {
            for iy in 0..h {
                let local_idx = ix * h + iy;
                let gx = cfg.design_box.x_start + ix;
                let gy = cfg.design_box.y_start + iy;
                let g_idx = gx * cfg.ny + gy;

                let e_f = Complex::new(fwd_res.interior_ez_re[g_idx], fwd_res.interior_ez_im[g_idx]);
                let e_a = Complex::new(adj_res.interior_ez_re[g_idx], adj_res.interior_ez_im[g_idx]);
                let d_obj_d_eps = (prefactor * e_f * e_a).re;

                grad_tilde[local_idx] = d_obj_d_eps * delta_eps * d_proj[local_idx];
            }
        }

        let grad_rho = Self::apply_conic_filter_transpose(&grad_tilde, w, h, cfg.filter_radius_cells);
        Ok((obj, grad_rho, rho_proj, eps_r, out_flux))
    }

    /// Runs full Adam inverse-design optimization for a compact 90-degree silicon waveguide bend.
    pub fn optimize_90deg_bend(cfg: &TopologyOptimizerConfig) -> Result<TopologyOptimizationResult> {
        let eps_clad = cfg.n_clad * cfg.n_clad;
        let eps_core = cfg.n_core * cfg.n_core;
        let mut eps_bg = vec![eps_clad; cfg.nx * cfg.ny];

        // Straight reference waveguide for transmission normalization
        let wg_half_cells = 4usize; // ~320-360 nm slab core on 40 nm grid
        let y_mid = cfg.ny / 2;
        let x_mid = cfg.nx / 2;

        // Input horizontal waveguide up to design box, output vertical waveguide out of design box
        for i in 0..=cfg.design_box.x_start {
            for j in (y_mid - wg_half_cells)..(y_mid + wg_half_cells) {
                eps_bg[i * cfg.ny + j] = eps_core;
            }
        }
        for i in (x_mid - wg_half_cells)..(x_mid + wg_half_cells) {
            for j in cfg.design_box.y_end..cfg.ny {
                eps_bg[i * cfg.ny + j] = eps_core;
            }
        }

        // Compute normalization reference on a straight horizontal waveguide
        let eps_straight = FdtdSolver2D::build_straight_waveguide_eps(
            cfg.nx,
            cfg.ny,
            cfg.dx_m,
            (2 * wg_half_cells) as f64 * cfg.dx_m,
            cfg.n_core,
            cfg.n_clad,
        );

        let src_x = (cfg.pml_cells + 4).min(cfg.design_box.x_start.saturating_sub(2));
        let mon_y = (cfg.ny - cfg.pml_cells - 4).max(cfg.design_box.y_end + 2);
        let mon_span_start = x_mid.saturating_sub(8);
        let mon_span_end = (x_mid + 8).min(cfg.nx);

        let mut fwd_src = FdtdSourceSpec {
            x_idx: src_x,
            y_center_idx: y_mid,
            half_width_cells: 3.5,
            wavelength_m: cfg.wavelength_m,
            pulse_width_fs: 3.0,
            delay_fs: 9.0,
            amplitude: 1.0,
            custom_profile: vec![],
            point_weights: vec![],
            is_current_source: true,
        };
        let span_len = mon_span_end - mon_span_start;
        let mut target_mode = Vec::with_capacity(span_len);
        for i in mon_span_start..mon_span_end {
            let d_cell = i as f64 - x_mid as f64;
            target_mode.push((-(d_cell * d_cell) / (2.0 * 3.5 * 3.5)).exp());
        }
        let norm_m = target_mode.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
        for v in &mut target_mode {
            *v /= norm_m;
        }
        // Also normalize input profile
        let mut in_prof = vec![0.0; cfg.ny];
        for j in 0..cfg.ny {
            let d_cell = j as f64 - y_mid as f64;
            in_prof[j] = (-(d_cell * d_cell) / (2.0 * 3.5 * 3.5)).exp();
        }
        fwd_src.custom_profile = in_prof;

        let out_mon = FdtdMonitorSpec {
            name: "bend_out".into(),
            axis: MonitorAxis::HorizontalY,
            pos_idx: mon_y,
            span_start: mon_span_start,
            span_end: mon_span_end,
        };

        // Reference straight transmission flux along an equivalent propagation distance
        let mut ref_cfg = FdtdConfig::new(cfg.nx, cfg.ny, cfg.dx_m, cfg.wavelength_m, cfg.num_steps);
        ref_cfg.pml_cells = cfg.pml_cells;
        let ref_mon = FdtdMonitorSpec {
            name: "ref_out".into(),
            axis: MonitorAxis::VerticalX,
            pos_idx: (src_x + (mon_y - y_mid) + (x_mid - src_x)).min(cfg.nx - cfg.pml_cells - 2),
            span_start: y_mid.saturating_sub(8),
            span_end: (y_mid + 8).min(cfg.ny),
        };
        let ref_res = FdtdSolver2D::run(&ref_cfg, &eps_straight, &[fwd_src.clone()], &[ref_mon])?;
        let ref_flux = ref_res.monitor_flux[0].1.abs().max(1e-30);

        let mut c_ref = Complex::ZERO;
        for (k, &w_m) in target_mode.iter().enumerate() {
            if k < ref_res.monitor_ez_re[0].len() {
                c_ref += Complex::new(w_m, 0.0)
                    * Complex::new(ref_res.monitor_ez_re[0][k], ref_res.monitor_ez_im[0][k]);
            }
        }
        let obj_scale = 1.0 / c_ref.norm_sqr().max(1e-30);

        // Initialize design variables: uniform 0.45 density inside design region
        let n_vars = cfg.design_box.num_vars();
        let mut rho = vec![0.45; n_vars];

        // Adam optimizer state
        let mut m_adam = vec![0.0; n_vars];
        let mut v_adam = vec![0.0; n_vars];
        let beta1 = 0.9;
        let beta2 = 0.999;
        let eps_adam = 1e-8;

        let mut history = Vec::with_capacity(cfg.max_iters);
        let mut init_obj = 0.0;
        let mut init_trans = 0.0;
        let mut final_obj = 0.0;
        let mut final_trans = 0.0;
        let mut last_proj = vec![0.0; n_vars];
        let mut last_eps = eps_bg.clone();

        for iter in 0..cfg.max_iters {
            let frac = if cfg.max_iters <= 1 {
                1.0
            } else {
                iter as f64 / (cfg.max_iters - 1) as f64
            };
            let beta = cfg.beta_start + (cfg.beta_end - cfg.beta_start) * frac;

            let (obj_raw, grad_raw, proj, eps_r, out_flux) =
                Self::evaluate_objective_and_gradient(
                    cfg,
                    &eps_bg,
                    &rho,
                    beta,
                    &fwd_src,
                    &out_mon,
                    &target_mode,
                )?;

            let norm_obj = obj_raw * obj_scale;
            let norm_trans = out_flux.abs() / ref_flux;
            if iter == 0 {
                init_obj = norm_obj;
                init_trans = norm_trans;
            }
            final_obj = norm_obj;
            final_trans = norm_trans;
            history.push(norm_obj);
            last_proj = proj;
            last_eps = eps_r;

            // Normalize gradient magnitude for smooth Adam step stability
            let grad_norm = grad_raw.iter().map(|g| g * g).sum::<f64>().sqrt().max(1e-30);
            let t_step = (iter + 1) as i32;
            for idx in 0..n_vars {
                let g = grad_raw[idx] / grad_norm * (n_vars as f64).sqrt();
                m_adam[idx] = beta1 * m_adam[idx] + (1.0 - beta1) * g;
                v_adam[idx] = beta2 * v_adam[idx] + (1.0 - beta2) * g * g;
                let m_hat = m_adam[idx] / (1.0 - beta1.powi(t_step));
                let v_hat = v_adam[idx] / (1.0 - beta2.powi(t_step));
                rho[idx] = (rho[idx] + cfg.learning_rate * m_hat / (v_hat.sqrt() + eps_adam))
                    .clamp(0.0, 1.0);
            }
        }

        let bin_count = last_proj
            .iter()
            .filter(|&&p| p <= 0.1 || p >= 0.9)
            .count();
        let binary_fraction = bin_count as f64 / n_vars.max(1) as f64;

        let polygons_um = Self::extract_core_polygons_um(
            &last_proj,
            &cfg.design_box,
            cfg.dx_m,
            0.5,
        );

        Ok(TopologyOptimizationResult {
            iterations_run: cfg.max_iters,
            initial_objective: init_obj,
            final_objective: final_obj,
            initial_transmission: init_trans,
            final_transmission: final_trans,
            binary_fraction,
            objective_history: history,
            final_rho_projected: last_proj,
            final_eps_r: last_eps,
            polygons_um,
        })
    }

    /// Extracts merged rectilinear core polygons (in um) from binarized density pixels (`rho >= threshold`)
    /// ready for `GdsStreamWriter::add_polygon(1, 0, &poly)`.
    pub fn extract_core_polygons_um(
        rho_proj: &[f64],
        box_rect: &DesignRegionBox,
        dx_m: f64,
        threshold: f64,
    ) -> Vec<Vec<(f64, f64)>> {
        let w = box_rect.width();
        let h = box_rect.height();
        let dx_um = dx_m * 1e6;
        let mut polygons = Vec::new();

        // Run-length merge contiguous y-segments in each x-column for clean GDSII stream representation
        for ix in 0..w {
            let mut iy = 0;
            while iy < h {
                if rho_proj[ix * h + iy] >= threshold {
                    let y0 = iy;
                    while iy < h && rho_proj[ix * h + iy] >= threshold {
                        iy += 1;
                    }
                    let y1 = iy;
                    let x0_um = (box_rect.x_start + ix) as f64 * dx_um;
                    let x1_um = (box_rect.x_start + ix + 1) as f64 * dx_um;
                    let y0_um = (box_rect.y_start + y0) as f64 * dx_um;
                    let y1_um = (box_rect.y_start + y1) as f64 * dx_um;
                    polygons.push(vec![
                        (x0_um, y0_um),
                        (x1_um, y0_um),
                        (x1_um, y1_um),
                        (x0_um, y1_um),
                    ]);
                } else {
                    iy += 1;
                }
            }
        }
        polygons
    }

    /// Runs Multi-Wavelength Lithography-Robust Adjoint Optimization (minimax across Eroded/Nominal/Dilated
    /// projection thresholds eta in {0.60, 0.50, 0.40}) for a symmetric 1x2 silicon Y-splitter.
    pub fn optimize_robust_1x2_splitter(
        cfg: &TopologyOptimizerConfig,
        extra_wavelengths_m: &[f64],
    ) -> Result<RobustSplitterResult> {
        let eps_clad = cfg.n_clad * cfg.n_clad;
        let eps_core = cfg.n_core * cfg.n_core;
        let mut eps_bg = vec![eps_clad; cfg.nx * cfg.ny];

        let wg_half = 4usize; // 320 nm core on 40 nm grid
        let y_mid = cfg.ny / 2;
        let arm_offset = 10usize;
        let y_bot = y_mid - arm_offset;
        let y_top = y_mid + arm_offset;

        // Input waveguide (left -> design_box) & Dual output arms (design_box -> right)
        for i in 0..=cfg.design_box.x_start {
            for j in (y_mid - wg_half)..(y_mid + wg_half) {
                eps_bg[i * cfg.ny + j] = eps_core;
            }
        }
        for i in cfg.design_box.x_end..cfg.nx {
            for j in (y_top - wg_half)..(y_top + wg_half) {
                eps_bg[i * cfg.ny + j] = eps_core;
            }
            for j in (y_bot - wg_half)..(y_bot + wg_half) {
                eps_bg[i * cfg.ny + j] = eps_core;
            }
        }

        let src_x = (cfg.pml_cells + 3).min(cfg.design_box.x_start.saturating_sub(2));
        let mon_x = (cfg.nx - cfg.pml_cells - 4).max(cfg.design_box.x_end + 2);

        let mut fwd_src = FdtdSourceSpec {
            x_idx: src_x,
            y_center_idx: y_mid,
            half_width_cells: 3.5,
            wavelength_m: cfg.wavelength_m,
            pulse_width_fs: 2.5,
            delay_fs: 8.0,
            amplitude: 1.0,
            custom_profile: vec![],
            point_weights: vec![],
            is_current_source: true,
        };

        let mut in_prof = vec![0.0; cfg.ny];
        for j in 0..cfg.ny {
            let d = j as f64 - y_mid as f64;
            in_prof[j] = (-0.5 * (d / 3.5).powi(2)).exp();
        }
        fwd_src.custom_profile = in_prof;

        let span_top_s = y_top.saturating_sub(6);
        let span_top_e = (y_top + 6).min(cfg.ny);
        let span_bot_s = y_bot.saturating_sub(6);
        let span_bot_e = (y_bot + 6).min(cfg.ny);

        let mon_top = FdtdMonitorSpec {
            name: "top_arm".into(),
            axis: MonitorAxis::VerticalX,
            pos_idx: mon_x,
            span_start: span_top_s,
            span_end: span_top_e,
        };
        let mon_bot = FdtdMonitorSpec {
            name: "bot_arm".into(),
            axis: MonitorAxis::VerticalX,
            pos_idx: mon_x,
            span_start: span_bot_s,
            span_end: span_bot_e,
        };

        let span_len = span_top_e - span_top_s;
        let mut arm_mode: Vec<f64> = (span_top_s..span_top_e)
            .map(|j| (-0.5 * ((j as f64 - y_top as f64) / 3.5).powi(2)).exp())
            .collect();
        let am_norm = arm_mode.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
        for v in &mut arm_mode {
            *v /= am_norm;
        }

        // Reference straight transmission across all frequencies simultaneously
        let eps_straight = FdtdSolver2D::build_straight_waveguide_eps(
            cfg.nx,
            cfg.ny,
            cfg.dx_m,
            (2 * wg_half) as f64 * cfg.dx_m,
            cfg.n_core,
            cfg.n_clad,
        );
        let mut ref_cfg = FdtdConfig::new(cfg.nx, cfg.ny, cfg.dx_m, cfg.wavelength_m, cfg.num_steps)
            .with_extra_wavelengths(extra_wavelengths_m.to_vec());
        ref_cfg.pml_cells = cfg.pml_cells;
        let ref_mon = FdtdMonitorSpec {
            name: "ref".into(),
            axis: MonitorAxis::VerticalX,
            pos_idx: mon_x,
            span_start: y_mid.saturating_sub(6),
            span_end: (y_mid + 6).min(cfg.ny),
        };
        let ref_res = FdtdSolver2D::run(&ref_cfg, &eps_straight, &[fwd_src.clone()], &[ref_mon])?;

        let mut wavelengths = vec![cfg.wavelength_m];
        wavelengths.extend_from_slice(extra_wavelengths_m);
        let n_freqs = wavelengths.len();

        let mut ref_flux_per_freq = Vec::with_capacity(n_freqs);
        let mut obj_scale_per_freq = Vec::with_capacity(n_freqs);
        for f in 0..n_freqs {
            let (flux, ez_re, ez_im) = if f == 0 {
                (
                    ref_res.monitor_flux[0].1.abs().max(1e-30),
                    &ref_res.monitor_ez_re[0],
                    &ref_res.monitor_ez_im[0],
                )
            } else {
                (
                    ref_res.extra_monitor_flux[f - 1][0].1.abs().max(1e-30),
                    &ref_res.extra_monitor_ez_re[f - 1][0],
                    &ref_res.extra_monitor_ez_im[f - 1][0],
                )
            };
            ref_flux_per_freq.push(flux);
            let mut c_ref = Complex::ZERO;
            for k in 0..span_len.min(ez_re.len()) {
                c_ref += Complex::new(arm_mode[k], 0.0) * Complex::new(ez_re[k], ez_im[k]);
            }
            obj_scale_per_freq.push(1.0 / c_ref.norm_sqr().max(1e-30));
        }

        let w = cfg.design_box.width();
        let h = cfg.design_box.height();
        let n_vars = w * h;
        let mut rho = vec![0.50; n_vars];

        // Symmetric Y-splitter adjoint point source along top arm
        let adj_pts: Vec<(usize, usize, f64)> = (0..span_len)
            .map(|k| (mon_x, span_top_s + k, arm_mode[k]))
            .collect();

        let etas = [0.40_f64, 0.50_f64, 0.60_f64]; // Dilated, Nominal, Eroded
        let delta_eps = eps_core - eps_clad;

        let mut m_adam = vec![0.0; n_vars];
        let mut v_adam = vec![0.0; n_vars];
        let mut fdtd_cfg = FdtdConfig::new(cfg.nx, cfg.ny, cfg.dx_m, cfg.wavelength_m, cfg.num_steps)
            .with_extra_wavelengths(extra_wavelengths_m.to_vec());
        fdtd_cfg.pml_cells = cfg.pml_cells;
        fdtd_cfg.record_interior_dft = true;

        let evaluate_corner = |rho_vec: &[f64], beta: f64, eta: f64, need_grad: bool| -> Result<(f64, f64, f64, Vec<f64>, Vec<f64>, Vec<f64>)> {
            let (eps_r, rho_proj, d_proj) =
                Self::build_eps_with_threshold(cfg, &eps_bg, rho_vec, beta, eta);
            let fwd = FdtdSolver2D::run(
                &fdtd_cfg,
                &eps_r,
                &[fwd_src.clone()],
                &[mon_top.clone(), mon_bot.clone()],
            )?;

            let mut adj_src = fwd_src.clone();
            adj_src.point_weights = adj_pts.clone();
            adj_src.is_current_source = true;
            let adj_opt = if need_grad {
                Some(FdtdSolver2D::run(&fdtd_cfg, &eps_r, &[adj_src], &[])?)
            } else {
                None
            };

            let mut total_obj_norm = 0.0;
            let mut total_trans_top = 0.0;
            let mut total_trans_bot = 0.0;
            let mut grad_tilde = vec![0.0; n_vars];

            for f in 0..n_freqs {
                let (ez_top_re, ez_top_im, f_top, f_bot, int_f_re, int_f_im) = if f == 0 {
                    (
                        &fwd.monitor_ez_re[0],
                        &fwd.monitor_ez_im[0],
                        fwd.monitor_flux[0].1.abs(),
                        fwd.monitor_flux[1].1.abs(),
                        &fwd.interior_ez_re,
                        &fwd.interior_ez_im,
                    )
                } else {
                    (
                        &fwd.extra_monitor_ez_re[f - 1][0],
                        &fwd.extra_monitor_ez_im[f - 1][0],
                        fwd.extra_monitor_flux[f - 1][0].1.abs(),
                        fwd.extra_monitor_flux[f - 1][1].1.abs(),
                        &fwd.extra_interior_ez_re[f - 1],
                        &fwd.extra_interior_ez_im[f - 1],
                    )
                };

                let mut c_top = Complex::ZERO;
                for k in 0..span_len {
                    c_top += Complex::new(arm_mode[k], 0.0) * Complex::new(ez_top_re[k], ez_top_im[k]);
                }
                // Twice single-arm normalized overlap (due to y-mirror symmetry: top == bot)
                total_obj_norm += 2.0 * c_top.norm_sqr() * obj_scale_per_freq[f];
                total_trans_top += f_top / ref_flux_per_freq[f];
                total_trans_bot += f_bot / ref_flux_per_freq[f];

                if let Some(ref adj) = adj_opt {
                    let (s_re, s_im, int_a_re, int_a_im) = if f == 0 {
                        (
                            adj.primary_source_dft_re,
                            adj.primary_source_dft_im,
                            &adj.interior_ez_re,
                            &adj.interior_ez_im,
                        )
                    } else {
                        (
                            adj.extra_source_dft_re[f - 1],
                            adj.extra_source_dft_im[f - 1],
                            &adj.extra_interior_ez_re[f - 1],
                            &adj.extra_interior_ez_im[f - 1],
                        )
                    };
                    let omega_f = 2.0 * PI * C0 / wavelengths[f];
                    let kappa = Complex::new(0.0, 2.0 * omega_f * EPS0) / Complex::new(s_re, s_im);
                    let pref = kappa * c_top.conj() * Complex::new(obj_scale_per_freq[f], 0.0);

                    for ix in 0..w {
                        for iy in 0..h {
                            let l_idx = ix * h + iy;
                            let gx = cfg.design_box.x_start + ix;
                            let gy = cfg.design_box.y_start + iy;
                            let g_idx = gx * cfg.ny + gy;
                            let e_f = Complex::new(int_f_re[g_idx], int_f_im[g_idx]);
                            let e_a = Complex::new(int_a_re[g_idx], int_a_im[g_idx]);
                            grad_tilde[l_idx] += (pref * e_f * e_a).re * delta_eps * d_proj[l_idx];
                        }
                    }
                }
            }

            let grad_rho = if need_grad {
                let g_raw = Self::apply_conic_filter_transpose(&grad_tilde, w, h, cfg.filter_radius_cells);
                // Enforce exact y-mirror symmetry on gradient so top and bottom arms remain matched
                let mut g_sym = vec![0.0; n_vars];
                for ix in 0..w {
                    for iy in 0..h {
                        let iy_mir = h - 1 - iy;
                        g_sym[ix * h + iy] = 0.5 * (g_raw[ix * h + iy] + g_raw[ix * h + iy_mir]);
                    }
                }
                g_sym
            } else {
                Vec::new()
            };

            Ok((
                total_obj_norm / n_freqs as f64,
                total_trans_top / n_freqs as f64,
                total_trans_bot / n_freqs as f64,
                grad_rho,
                rho_proj,
                eps_r,
            ))
        };

        for iter in 0..cfg.max_iters {
            let frac = if cfg.max_iters <= 1 { 1.0 } else { iter as f64 / (cfg.max_iters - 1) as f64 };
            let beta = cfg.beta_start + (cfg.beta_end - cfg.beta_start) * frac;

            let mut corner_objs = [0.0; 3];
            let mut corner_grads: Vec<Vec<f64>> = Vec::with_capacity(3);
            for (c_idx, &eta) in etas.iter().enumerate() {
                let (obj, _, _, g, _, _) = evaluate_corner(&rho, beta, eta, true)?;
                corner_objs[c_idx] = obj;
                corner_grads.push(g);
            }

            // Smooth minimax weighting (soft-min with temperature alpha = 10.0) across the 3 litho corners
            let min_obj = corner_objs.iter().copied().fold(f64::INFINITY, f64::min);
            let mut weights = [0.0; 3];
            let mut sum_w = 0.0;
            for c_idx in 0..3 {
                let w_c = (-10.0 * (corner_objs[c_idx] - min_obj)).exp();
                weights[c_idx] = w_c;
                sum_w += w_c;
            }

            let mut grad_combined = vec![0.0; n_vars];
            for c_idx in 0..3 {
                let wn = weights[c_idx] / sum_w.max(1e-12);
                for idx in 0..n_vars {
                    grad_combined[idx] += wn * corner_grads[c_idx][idx];
                }
            }

            let g_norm = grad_combined.iter().map(|g| g * g).sum::<f64>().sqrt().max(1e-30);
            let t_step = (iter + 1) as i32;
            for idx in 0..n_vars {
                let g = grad_combined[idx] / g_norm * (n_vars as f64).sqrt();
                m_adam[idx] = 0.9 * m_adam[idx] + 0.1 * g;
                v_adam[idx] = 0.999 * v_adam[idx] + 0.001 * g * g;
                let mh = m_adam[idx] / (1.0 - 0.9_f64.powi(t_step));
                let vh = v_adam[idx] / (1.0 - 0.999_f64.powi(t_step));
                rho[idx] = (rho[idx] + cfg.learning_rate * mh / (vh.sqrt() + 1e-8)).clamp(0.0, 1.0);
            }
        }

        // Final evaluation across all 3 litho corners at beta_end
        let (_, d_top, d_bot, _, _, _) = evaluate_corner(&rho, cfg.beta_end, 0.40, false)?;
        let (_, n_top, n_bot, _, nom_proj, nom_eps) = evaluate_corner(&rho, cfg.beta_end, 0.50, false)?;
        let (_, e_top, e_bot, _, _, _) = evaluate_corner(&rho, cfg.beta_end, 0.60, false)?;

        let dil_tot = d_top + d_bot;
        let nom_tot = n_top + n_bot;
        let ero_tot = e_top + e_bot;
        let worst = dil_tot.min(nom_tot).min(ero_tot);
        let imbalance_pct = ((n_top - n_bot).abs() / nom_tot.max(1e-12)) * 100.0;

        let bin_count = nom_proj.iter().filter(|&&p| p <= 0.1 || p >= 0.9).count();
        let binary_fraction = bin_count as f64 / n_vars.max(1) as f64;
        let polygons_um = Self::extract_core_polygons_um(&nom_proj, &cfg.design_box, cfg.dx_m, 0.5);

        Ok(RobustSplitterResult {
            wavelengths_m: wavelengths,
            nominal_total_transmission: nom_tot,
            eroded_total_transmission: ero_tot,
            dilated_total_transmission: dil_tot,
            worst_corner_transmission: worst,
            channel_imbalance_pct: imbalance_pct,
            binary_fraction,
            final_eps_r: nom_eps,
            polygons_um,
        })
    }
}
