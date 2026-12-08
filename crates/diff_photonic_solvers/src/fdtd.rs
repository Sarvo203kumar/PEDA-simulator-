//! 2D Finite-Difference Time-Domain (FDTD) Electromagnetic Solver with CPML & DFT Monitors.
//!
//! Solves Maxwell's curl equations on a 2D TMz staggered Yee grid (Ez, Hx, Hy) with:
//! - Roden-Gedney Convolutional Perfectly Matched Layer (CPML) absorbing boundaries
//! - Soft modal/Gaussian pulsed excitation
//! - Discrete Fourier Transform (DFT) frequency-domain monitors & Poynting power flux
//! - Full 2D interior DFT field capture for two-simulation Maxwell Adjoint Inverse Design

use diff_photonic_core::{Complex, PhotonicError, Result};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const EPS0: f64 = 8.854_187_817e-12;
const MU0: f64 = 4.0 * PI * 1.0e-7;
const C0: f64 = 299_792_458.0;

/// Axis direction of a 1D line monitor inside the 2D FDTD domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonitorAxis {
    VerticalX,   // Constant x = pos_idx, spans y in [start..end], measures S_x = -0.5 Re(Ez * Hy*)
    HorizontalY, // Constant y = pos_idx, spans x in [start..end], measures S_y = +0.5 Re(Ez * Hx*)
}

/// Specification of a frequency-domain DFT flux monitor.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FdtdMonitorSpec {
    pub name: String,
    pub axis: MonitorAxis,
    pub pos_idx: usize,
    pub span_start: usize,
    pub span_end: usize,
}

/// Specification of a modal/line soft Ez source.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FdtdSourceSpec {
    pub x_idx: usize,
    pub y_center_idx: usize,
    pub half_width_cells: f64,
    pub wavelength_m: f64,
    pub pulse_width_fs: f64,
    pub delay_fs: f64,
    pub amplitude: f64,
    /// Optional custom spatial weights along y in [0..ny]; if empty, uses Gaussian profile.
    pub custom_profile: Vec<f64>,
    /// Optional explicit list of `(ix, jy, weight)` source points (overrides line injection if non-empty).
    #[serde(default)]
    pub point_weights: Vec<(usize, usize, f64)>,
    /// If true, injects as symmetric current density `ez -= coeff_e * (pulse / dt) * 1e-3 * weight`
    /// so the Helmholtz operator A(eps_r) remains strictly symmetric for exact Maxwell adjoints.
    #[serde(default)]
    pub is_current_source: bool,
}

/// Configuration of a 2D FDTD simulation grid.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FdtdConfig {
    pub nx: usize,
    pub ny: usize,
    pub dx_m: f64,
    pub pml_cells: usize,
    pub courant: f64,
    pub num_steps: usize,
    pub wavelength_m: f64,
    pub record_interior_dft: bool,
    /// Optional additional target wavelengths [m] recorded simultaneously in a single FDTD pass.
    #[serde(default)]
    pub extra_wavelengths_m: Vec<f64>,
}

impl FdtdConfig {
    pub fn new(nx: usize, ny: usize, dx_m: f64, wavelength_m: f64, num_steps: usize) -> Self {
        Self {
            nx,
            ny,
            dx_m,
            pml_cells: 10,
            courant: 0.5,
            num_steps,
            wavelength_m,
            record_interior_dft: false,
            extra_wavelengths_m: Vec::new(),
        }
    }

    pub fn with_extra_wavelengths(mut self, wavelengths_m: Vec<f64>) -> Self {
        self.extra_wavelengths_m = wavelengths_m;
        self
    }

    pub fn dt_seconds(&self) -> f64 {
        self.courant * self.dx_m / C0
    }
}

/// Output captured from a 2D FDTD simulation at target wavelength.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FdtdResult {
    pub nx: usize,
    pub ny: usize,
    pub dt_s: f64,
    pub num_steps: usize,
    pub max_field_abs: f64,
    /// Signed Poynting power flux through each configured monitor [W/m equivalent].
    pub monitor_flux: Vec<(String, f64)>,
    /// Complex Ez DFT fields along each monitor line (for adjoint target mode overlap).
    pub monitor_ez_re: Vec<Vec<f64>>,
    pub monitor_ez_im: Vec<Vec<f64>>,
    /// Complex H_perp DFT fields along each monitor line (-Hy for VerticalX, +Hx for HorizontalY).
    pub monitor_ht_re: Vec<Vec<f64>>,
    pub monitor_ht_im: Vec<Vec<f64>>,
    /// Full 2D interior DFT Ez field (flattened nx * ny) when `record_interior_dft == true`.
    pub interior_ez_re: Vec<f64>,
    pub interior_ez_im: Vec<f64>,
    /// Snapshot of Ez intensity |Ez|^2 at the end of time-stepping (flattened nx * ny).
    pub final_ez_sqr: Vec<f64>,
    /// DFT value of the primary source current waveform for exact adjoint normalization.
    pub primary_source_dft_re: f64,
    pub primary_source_dft_im: f64,
    /// Multi-frequency DFT results indexed by extra wavelength index `f`.
    pub extra_monitor_flux: Vec<Vec<(String, f64)>>,
    pub extra_monitor_ez_re: Vec<Vec<Vec<f64>>>,
    pub extra_monitor_ez_im: Vec<Vec<Vec<f64>>>,
    pub extra_interior_ez_re: Vec<Vec<f64>>,
    pub extra_interior_ez_im: Vec<Vec<f64>>,
    pub extra_source_dft_re: Vec<f64>,
    pub extra_source_dft_im: Vec<f64>,
}

/// 1D Convolutional PML coefficients along one coordinate axis.
struct CpmlAxis {
    b_e: Vec<f64>,
    a_e: Vec<f64>,
    inv_kappa_e: Vec<f64>,
    b_h: Vec<f64>,
    a_h: Vec<f64>,
    inv_kappa_h: Vec<f64>,
}

impl CpmlAxis {
    fn new(len: usize, pml_cells: usize, d: f64, dt: f64, _n_eff_ref: f64) -> Self {
        let m: f64 = 3.5;
        let kappa_max: f64 = 6.0;
        let alpha_max: f64 = 0.05;
        let eta0 = (MU0 / EPS0).sqrt();
        let l_pml = (pml_cells.max(1) as f64) * d;
        let r0: f64 = 1.0e-3;
        let sigma_max = -(m + 1.0) * r0.ln() / (2.0 * eta0 * l_pml);

        let mut b_e = vec![0.0; len];
        let mut a_e = vec![0.0; len];
        let mut inv_kappa_e = vec![1.0; len];
        let mut b_h = vec![0.0; len];
        let mut a_h = vec![0.0; len];
        let mut inv_kappa_h = vec![1.0; len];

        let pml_f = pml_cells.max(1) as f64;

        let eval_coeff = |depth: f64| -> (f64, f64, f64) {
            if depth <= 0.0 {
                return (0.0, 0.0, 1.0);
            }
            let ratio = (depth / pml_f).clamp(0.0, 1.0);
            let sigma = sigma_max * ratio.powf(m);
            let kappa = 1.0 + (kappa_max - 1.0) * ratio.powf(m);
            let alpha = alpha_max * (1.0 - ratio);
            let b = (-((sigma / kappa) + alpha) * dt / EPS0).exp();
            let denom = sigma * kappa + kappa * kappa * alpha;
            let a = if denom > 1e-30 {
                (sigma / denom) * (b - 1.0)
            } else {
                0.0
            };
            (b, a, 1.0 / kappa)
        };

        for i in 0..len {
            let depth_e = if i < pml_cells {
                (pml_cells - i) as f64
            } else if i >= len.saturating_sub(pml_cells) {
                (i + 1 - (len - pml_cells)) as f64
            } else {
                0.0
            };
            let (be, ae, ike) = eval_coeff(depth_e);
            b_e[i] = be;
            a_e[i] = ae;
            inv_kappa_e[i] = ike;

            let pos_h = i as f64 + 0.5;
            let depth_h = if pos_h < pml_f {
                pml_f - pos_h
            } else if pos_h > (len - pml_cells) as f64 {
                pos_h - (len - pml_cells) as f64
            } else {
                0.0
            };
            let (bh, ah, ikh) = eval_coeff(depth_h);
            b_h[i] = bh;
            a_h[i] = ah;
            inv_kappa_h[i] = ikh;
        }

        Self {
            b_e,
            a_e,
            inv_kappa_e,
            b_h,
            a_h,
            inv_kappa_h,
        }
    }
}

/// Pure-Rust 2D TMz FDTD Maxwell Solver.
pub struct FdtdSolver2D;

impl FdtdSolver2D {
    /// Builds a uniform straight slab waveguide permittivity grid `eps_r` (flattened nx * ny).
    pub fn build_straight_waveguide_eps(
        nx: usize,
        ny: usize,
        dx_m: f64,
        core_width_m: f64,
        n_core: f64,
        n_clad: f64,
    ) -> Vec<f64> {
        let eps_core = n_core * n_core;
        let eps_clad = n_clad * n_clad;
        let y_mid = 0.5 * (ny - 1) as f64;
        let half_w = 0.5 * core_width_m;
        let mut eps_r = vec![eps_clad; nx * ny];
        for i in 0..nx {
            for j in 0..ny {
                let y = (j as f64 - y_mid) * dx_m;
                if y.abs() <= half_w {
                    eps_r[i * ny + j] = eps_core;
                }
            }
        }
        eps_r
    }

    /// Runs a forward or adjoint 2D FDTD simulation with multiple soft sources.
    pub fn run(
        config: &FdtdConfig,
        eps_r: &[f64],
        sources: &[FdtdSourceSpec],
        monitors: &[FdtdMonitorSpec],
    ) -> Result<FdtdResult> {
        let nx = config.nx;
        let ny = config.ny;
        if eps_r.len() != nx * ny {
            return Err(PhotonicError::DimensionMismatch {
                expected: nx * ny,
                found: eps_r.len(),
            });
        }
        if nx < 8 || ny < 8 {
            return Err(PhotonicError::SimulationError("FDTD grid must be at least 8x8".into()));
        }

        let d = config.dx_m;
        let inv_d = 1.0 / d;
        let dt = config.dt_seconds();
        let coeff_h = dt / MU0;
        let omega = 2.0 * PI * C0 / config.wavelength_m;

        // Relative permittivity coefficient for Ez update: dt / (eps0 * eps_r)
        let coeff_e: Vec<f64> = eps_r.iter().map(|&er| dt / (EPS0 * er.max(1.0))).collect();

        let cpml_x = CpmlAxis::new(nx, config.pml_cells, d, dt, 1.5);
        let cpml_y = CpmlAxis::new(ny, config.pml_cells, d, dt, 1.5);

        let n_tot = nx * ny;
        let mut ez = vec![0.0; n_tot];
        let mut hx = vec![0.0; n_tot];
        let mut hy = vec![0.0; n_tot];

        let mut psi_ez_x = vec![0.0; n_tot];
        let mut psi_ez_y = vec![0.0; n_tot];
        let mut psi_hy_x = vec![0.0; n_tot];
        let mut psi_hx_y = vec![0.0; n_tot];

        // Precompute spatial profiles for sources
        let src_profiles: Vec<Vec<f64>> = sources
            .iter()
            .map(|src| {
                if src.custom_profile.len() == ny {
                    src.custom_profile.clone()
                } else {
                    let mut p = vec![0.0; ny];
                    let w = src.half_width_cells.max(1.0);
                    for j in 0..ny {
                        let dy = j as f64 - src.y_center_idx as f64;
                        p[j] = (-(dy * dy) / (2.0 * w * w)).exp();
                    }
                    p
                }
            })
            .collect();

        // Unified multi-frequency DFT setup (index 0 = primary wavelength_m)
        let mut omegas = Vec::with_capacity(1 + config.extra_wavelengths_m.len());
        omegas.push(omega);
        for &wl_extra in &config.extra_wavelengths_m {
            omegas.push(2.0 * PI * C0 / wl_extra);
        }
        let n_freqs = omegas.len();

        let mut all_mon_ez_re: Vec<Vec<Vec<f64>>> = (0..n_freqs)
            .map(|_| {
                monitors
                    .iter()
                    .map(|m| vec![0.0; m.span_end.saturating_sub(m.span_start)])
                    .collect()
            })
            .collect();
        let mut all_mon_ez_im = all_mon_ez_re.clone();
        let mut all_mon_ht_re = all_mon_ez_re.clone();
        let mut all_mon_ht_im = all_mon_ez_re.clone();

        let mut all_interior_ez_re: Vec<Vec<f64>> = (0..n_freqs)
            .map(|_| {
                if config.record_interior_dft {
                    vec![0.0; n_tot]
                } else {
                    Vec::new()
                }
            })
            .collect();
        let mut all_interior_ez_im = all_interior_ez_re.clone();

        let mut max_field_abs = 0.0f64;
        let mut all_s_dft_re = vec![0.0f64; n_freqs];
        let mut all_s_dft_im = vec![0.0f64; n_freqs];

        for step in 0..config.num_steps {
            let t = step as f64 * dt;

            // 1. Update Hx and Hy at half step (t + dt/2)
            for i in 0..nx {
                let b_xh = cpml_x.b_h[i];
                let a_xh = cpml_x.a_h[i];
                let ik_xh = cpml_x.inv_kappa_h[i];
                let row_off = i * ny;
                for j in 0..(ny - 1) {
                    let idx = row_off + j;
                    let dez_dy = (ez[idx + 1] - ez[idx]) * inv_d;
                    let psi_y = cpml_y.b_h[j] * psi_hx_y[idx] + cpml_y.a_h[j] * dez_dy;
                    psi_hx_y[idx] = psi_y;
                    hx[idx] -= coeff_h * (cpml_y.inv_kappa_h[j] * dez_dy + psi_y);
                }
                if i + 1 < nx {
                    for j in 0..ny {
                        let idx = row_off + j;
                        let dez_dx = (ez[idx + ny] - ez[idx]) * inv_d;
                        let psi_x = b_xh * psi_hy_x[idx] + a_xh * dez_dx;
                        psi_hy_x[idx] = psi_x;
                        hy[idx] += coeff_h * (ik_xh * dez_dx + psi_x);
                    }
                }
            }

            // 2. Update Ez at full step (t + dt)
            for i in 1..(nx - 1) {
                let b_xe = cpml_x.b_e[i];
                let a_xe = cpml_x.a_e[i];
                let ik_xe = cpml_x.inv_kappa_e[i];
                let row_off = i * ny;
                for j in 1..(ny - 1) {
                    let idx = row_off + j;
                    let dhy_dx = (hy[idx] - hy[idx - ny]) * inv_d;
                    let dhx_dy = (hx[idx] - hx[idx - 1]) * inv_d;

                    let p_x = b_xe * psi_ez_x[idx] + a_xe * dhy_dx;
                    let p_y = cpml_y.b_e[j] * psi_ez_y[idx] + cpml_y.a_e[j] * dhx_dy;
                    psi_ez_x[idx] = p_x;
                    psi_ez_y[idx] = p_y;

                    let curl_h = (ik_xe * dhy_dx + p_x) - (cpml_y.inv_kappa_e[j] * dhx_dy + p_y);
                    ez[idx] += coeff_e[idx] * curl_h;
                }
            }

            // 3. Inject soft electric current sources
            let mut primary_s_val = 0.0f64;
            for (s_idx, src) in sources.iter().enumerate() {
                let omega_s = 2.0 * PI * C0 / src.wavelength_m;
                let tau_s = src.pulse_width_fs * 1e-15;
                let t0_s = src.delay_fs * 1e-15;
                let env = if tau_s > 0.0 {
                    (-((t - t0_s).powi(2)) / (2.0 * tau_s * tau_s)).exp()
                } else {
                    1.0
                };
                let pulse_val = src.amplitude * env * (omega_s * (t - t0_s)).sin();

                if src.is_current_source {
                    let j_t = (pulse_val / dt) * 1.0e-3;
                    if s_idx == 0 {
                        primary_s_val = j_t;
                    }
                    if !src.point_weights.is_empty() {
                        for &(ix, jy, wt) in &src.point_weights {
                            if ix > 0 && ix < nx - 1 && jy > 0 && jy < ny - 1 {
                                let idx = ix * ny + jy;
                                ez[idx] -= coeff_e[idx] * j_t * wt;
                            }
                        }
                    } else {
                        let x_i = src.x_idx.min(nx - 2).max(1);
                        let prof = &src_profiles[s_idx];
                        for j in 1..(ny - 1) {
                            let idx = x_i * ny + j;
                            ez[idx] -= coeff_e[idx] * j_t * prof[j];
                        }
                    }
                } else {
                    if s_idx == 0 {
                        primary_s_val = pulse_val;
                    }
                    if !src.point_weights.is_empty() {
                        for &(ix, jy, wt) in &src.point_weights {
                            if ix > 0 && ix < nx - 1 && jy > 0 && jy < ny - 1 {
                                let idx = ix * ny + jy;
                                ez[idx] += pulse_val * wt;
                            }
                        }
                    } else {
                        let x_i = src.x_idx.min(nx - 2).max(1);
                        let prof = &src_profiles[s_idx];
                        for j in 1..(ny - 1) {
                            let idx = x_i * ny + j;
                            ez[idx] += pulse_val * prof[j];
                        }
                    }
                }
            }

            // Track max field amplitude
            for &val in &ez {
                let a = val.abs();
                if a > max_field_abs {
                    max_field_abs = a;
                }
            }

            // 4. Accumulate multi-frequency DFT phasors: exp(-i * omega_f * t) * dt
            for (f_idx, &w_f) in omegas.iter().enumerate() {
                let phase = w_f * t;
                let cos_w = phase.cos() * dt;
                let sin_w = -phase.sin() * dt;

                all_s_dft_re[f_idx] += primary_s_val * cos_w;
                all_s_dft_im[f_idx] += primary_s_val * sin_w;

                for (m_idx, mon) in monitors.iter().enumerate() {
                    match mon.axis {
                        MonitorAxis::VerticalX => {
                            let ix = mon.pos_idx.min(nx - 2).max(1);
                            for (k, jy) in (mon.span_start..mon.span_end.min(ny)).enumerate() {
                                let idx = ix * ny + jy;
                                let ez_v = ez[idx];
                                let hy_v = 0.5 * (hy[idx] + hy[idx - ny]);
                                let ht_v = -hy_v;

                                all_mon_ez_re[f_idx][m_idx][k] += ez_v * cos_w;
                                all_mon_ez_im[f_idx][m_idx][k] += ez_v * sin_w;
                                all_mon_ht_re[f_idx][m_idx][k] += ht_v * cos_w;
                                all_mon_ht_im[f_idx][m_idx][k] += ht_v * sin_w;
                            }
                        }
                        MonitorAxis::HorizontalY => {
                            let jy = mon.pos_idx.min(ny - 2).max(1);
                            for (k, ix) in (mon.span_start..mon.span_end.min(nx)).enumerate() {
                                let idx = ix * ny + jy;
                                let ez_v = ez[idx];
                                let hx_v = 0.5 * (hx[idx] + hx[idx - 1]);
                                let ht_v = hx_v;

                                all_mon_ez_re[f_idx][m_idx][k] += ez_v * cos_w;
                                all_mon_ez_im[f_idx][m_idx][k] += ez_v * sin_w;
                                all_mon_ht_re[f_idx][m_idx][k] += ht_v * cos_w;
                                all_mon_ht_im[f_idx][m_idx][k] += ht_v * sin_w;
                            }
                        }
                    }
                }

                if config.record_interior_dft {
                    let int_re = &mut all_interior_ez_re[f_idx];
                    let int_im = &mut all_interior_ez_im[f_idx];
                    for idx in 0..n_tot {
                        let e = ez[idx];
                        int_re[idx] += e * cos_w;
                        int_im[idx] += e * sin_w;
                    }
                }
            }
        }

        // Compute integrated Poynting flux per monitor across all frequencies
        let mut all_monitor_flux = Vec::with_capacity(n_freqs);
        for f_idx in 0..n_freqs {
            let mut flux_list = Vec::with_capacity(monitors.len());
            for (m_idx, mon) in monitors.iter().enumerate() {
                let mut flux = 0.0;
                for k in 0..all_mon_ez_re[f_idx][m_idx].len() {
                    let e = Complex::new(all_mon_ez_re[f_idx][m_idx][k], all_mon_ez_im[f_idx][m_idx][k]);
                    let ht = Complex::new(all_mon_ht_re[f_idx][m_idx][k], all_mon_ht_im[f_idx][m_idx][k]);
                    flux += 0.5 * (e * ht.conj()).re * d;
                }
                flux_list.push((mon.name.clone(), flux));
            }
            all_monitor_flux.push(flux_list);
        }

        let final_ez_sqr = ez.iter().map(|&v| v * v).collect();

        Ok(FdtdResult {
            nx,
            ny,
            dt_s: dt,
            num_steps: config.num_steps,
            max_field_abs,
            monitor_flux: all_monitor_flux.remove(0),
            monitor_ez_re: all_mon_ez_re.remove(0),
            monitor_ez_im: all_mon_ez_im.remove(0),
            monitor_ht_re: all_mon_ht_re.remove(0),
            monitor_ht_im: all_mon_ht_im.remove(0),
            interior_ez_re: all_interior_ez_re.remove(0),
            interior_ez_im: all_interior_ez_im.remove(0),
            final_ez_sqr,
            primary_source_dft_re: all_s_dft_re[0],
            primary_source_dft_im: all_s_dft_im[0],
            extra_monitor_flux: all_monitor_flux,
            extra_monitor_ez_re: all_mon_ez_re,
            extra_monitor_ez_im: all_mon_ez_im,
            extra_interior_ez_re: all_interior_ez_re,
            extra_interior_ez_im: all_interior_ez_im,
            extra_source_dft_re: all_s_dft_re.drain(1..).collect(),
            extra_source_dft_im: all_s_dft_im.drain(1..).collect(),
        })
    }

    /// Computes reflected Poynting power flux subtracting a reference incident field.
    /// Useful for measuring spurious CPML boundary reflection (BM-19).
    pub fn compute_differential_flux(
        device: &FdtdResult,
        reference: &FdtdResult,
        mon_idx: usize,
        dx_m: f64,
    ) -> f64 {
        let mut flux = 0.0;
        let len = device.monitor_ez_re[mon_idx].len();
        for k in 0..len {
            let de = Complex::new(
                device.monitor_ez_re[mon_idx][k] - reference.monitor_ez_re[mon_idx][k],
                device.monitor_ez_im[mon_idx][k] - reference.monitor_ez_im[mon_idx][k],
            );
            let dht = Complex::new(
                device.monitor_ht_re[mon_idx][k] - reference.monitor_ht_re[mon_idx][k],
                device.monitor_ht_im[mon_idx][k] - reference.monitor_ht_im[mon_idx][k],
            );
            flux += 0.5 * (de * dht.conj()).re * dx_m;
        }
        flux
    }
}
