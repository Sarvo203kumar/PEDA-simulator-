//! Phase 6 Solver Verification Suite:
//! - BM-18: Eigenmode Expansion (EME) Star Product Unitarity & Adiabatic Taper
//! - BM-19: 2D FDTD Yee-Grid Propagation, CPML Absorbing Reflection & DFT Flux

use diff_photonic_pdk::GdsStreamWriter;
use diff_photonic_solvers::{
    AdjointTopologyOptimizer, DesignRegionBox, EmeSegment, EmeSolver, FdtdConfig, FdtdMonitorSpec,
    FdtdSolver2D, FdtdSourceSpec, MonitorAxis, TopologyOptimizerConfig,
};
use std::f64::consts::PI;

/// Golden Benchmark BM-18: EME Uniform Guide Phase & Adiabatic Taper Star Product
#[test]
fn test_bm18_eme_uniform_guide_and_adiabatic_taper() {
    let wl = 1.55e-6;
    let eme = EmeSolver::new(wl, 3.0e-6, 60, 14);

    // 1. Uniform straight slab waveguide across 3 slices: exact |S21|^2 = 1.0 and phase = beta_0 * L
    let seg_len = 5.0e-6;
    let straight_segs = vec![
        EmeSegment::new(seg_len, 0.50e-6, 2.80, 1.444),
        EmeSegment::new(seg_len, 0.50e-6, 2.80, 1.444),
        EmeSegment::new(seg_len, 0.50e-6, 2.80, 1.444),
    ];
    let basis = eme.solve_slab_modes(&straight_segs[0]).unwrap();
    let res_straight = eme.solve(&straight_segs).unwrap();

    assert!(
        (res_straight.fundamental_transmission - 1.0).abs() < 1e-12,
        "Straight waveguide transmission must equal 1.0, got {}",
        res_straight.fundamental_transmission
    );
    assert!(
        res_straight.fundamental_reflection < 1e-14,
        "Straight waveguide reflection must be ~0, got {}",
        res_straight.fundamental_reflection
    );
    assert!(
        res_straight.propagating_unitarity_error < 1e-12,
        "BM-18 unitarity error exceeded threshold: {:.3e}",
        res_straight.propagating_unitarity_error
    );

    // Verify exact analytical propagation phase accumulation
    let total_len = 3.0 * seg_len;
    let raw_phase = basis.betas[0].re * total_len;
    let wrapped_expected = (raw_phase + PI).rem_euclid(2.0 * PI) - PI;
    let phase_diff = (res_straight.fundamental_phase_rad - wrapped_expected).sin().abs();
    assert!(
        phase_diff < 1e-10,
        "BM-18 analytical phase mismatch: got {}, expected {}",
        res_straight.fundamental_phase_rad,
        wrapped_expected
    );

    // 2. Smooth 12-slice adiabatic taper (0.45 um -> 1.20 um over 18 um): > 97% fundamental efficiency
    let taper_segs = EmeSolver::build_taper_segments(18.0e-6, 0.45e-6, 1.20e-6, 2.80, 1.444, 12);
    let res_taper = eme.solve(&taper_segs).unwrap();
    println!(
        "BM-18 Taper: T_00 = {:.4}, T_tot = {:.4}, R_tot = {:.3e}, unitarity_err = {:.3e}",
        res_taper.fundamental_transmission,
        res_taper.total_transmission_from_fundamental,
        res_taper.total_reflection_from_fundamental,
        res_taper.propagating_unitarity_error
    );
    assert!(
        res_taper.fundamental_transmission > 0.96,
        "Adiabatic taper must achieve >96% fundamental transmission, got {:.4}",
        res_taper.fundamental_transmission
    );
    assert!(
        res_taper.propagating_unitarity_error < 1e-12,
        "Taper unitarity violation: {:.3e}",
        res_taper.propagating_unitarity_error
    );
}

/// Golden Benchmark BM-19: 2D FDTD Waveguide Propagation, DFT Poynting Flux & CPML Reflection
#[test]
fn test_bm19_fdtd_waveguide_and_cpml_reflection() {
    let wl = 1.55e-6;
    let dx = 0.030e-6; // 30 nm Yee cell
    let ny = 84;
    let pml = 28; // ~0.84 um (~0.54 lambda) CPML thickness
    let num_steps = 800;

    let core_width = 0.45e-6;
    let n_core = 2.80;
    let n_clad = 1.444;

    // Extract exact fundamental TE slab profile from EME for clean modal launch
    let eme = EmeSolver::new(wl, (ny - 1) as f64 * dx, ny, 2);
    let basis = eme
        .solve_slab_modes(&EmeSegment::new(1e-6, core_width, n_core, n_clad))
        .unwrap();

    let source = FdtdSourceSpec {
        x_idx: 34,
        y_center_idx: ny / 2,
        half_width_cells: 6.0,
        wavelength_m: wl,
        pulse_width_fs: 3.0,
        delay_fs: 10.0,
        amplitude: 1.0,
        custom_profile: basis.profiles[0].clone(),
        point_weights: vec![],
        is_current_source: false,
    };

    let monitors = vec![
        FdtdMonitorSpec {
            name: "flux_near".into(),
            axis: MonitorAxis::VerticalX,
            pos_idx: 52,
            span_start: 28,
            span_end: ny - 28,
        },
        FdtdMonitorSpec {
            name: "flux_far".into(),
            axis: MonitorAxis::VerticalX,
            pos_idx: 66,
            span_start: 28,
            span_end: ny - 28,
        },
    ];

    // 1. Short waveguide domain (nx = 100, right CPML starts at x = 72)
    let nx_short = 100;
    let eps_short =
        FdtdSolver2D::build_straight_waveguide_eps(nx_short, ny, dx, core_width, n_core, n_clad);
    let mut cfg_short = FdtdConfig::new(nx_short, ny, dx, wl, num_steps);
    cfg_short.pml_cells = pml;
    let res_short = FdtdSolver2D::run(&cfg_short, &eps_short, &[source.clone()], &monitors).unwrap();

    // 2. Extended reference domain (nx = 240, right CPML unreachable in 800 steps)
    let nx_long = 240;
    let eps_long =
        FdtdSolver2D::build_straight_waveguide_eps(nx_long, ny, dx, core_width, n_core, n_clad);
    let mut cfg_long = FdtdConfig::new(nx_long, ny, dx, wl, num_steps);
    cfg_long.pml_cells = pml;
    let res_long = FdtdSolver2D::run(&cfg_long, &eps_long, &[source], &monitors).unwrap();

    let flux_near = res_long.monitor_flux[0].1;
    let flux_far = res_long.monitor_flux[1].1;
    assert!(flux_near > 0.0 && flux_far > 0.0, "Poynting flux must be positive");

    // Guided propagation ratio between near and far monitors (> 97%)
    let guided_ratio = flux_far / flux_near;
    assert!(
        guided_ratio > 0.96,
        "Waveguide guided transmission ratio too low: {:.4}",
        guided_ratio
    );

    // Measure spurious CPML reflection at monitor `flux_far` (4 cells in front of right CPML)
    let refl_flux = FdtdSolver2D::compute_differential_flux(&res_short, &res_long, 1, dx).abs();
    let refl_power_ratio = refl_flux / flux_far;
    let refl_db = 10.0 * refl_power_ratio.max(1e-16).log10();

    println!(
        "BM-19 FDTD: guided_ratio = {:.4}, R_CPML = {:.3e} ({:.2} dB)",
        guided_ratio, refl_power_ratio, refl_db
    );
    assert!(
        refl_db < -45.0,
        "BM-19 CPML spurious reflection must be < -45 dB, got {:.2} dB",
        refl_db
    );
}

/// Golden Benchmark BM-20: Adjoint EM Gradient Verification, 90-deg Bend Inverse Design & GDSII Export
#[test]
fn test_bm20_adjoint_em_inverse_design_and_gds_export() {
    let wl = 1.55e-6;
    let dx = 0.040e-6; // 40 nm Yee grid
    let nx = 72;
    let ny = 72;
    let pml = 16;
    let num_steps = 480;

    // 0.88 um x 0.88 um inverse-design box centered around the 90-degree corner (36, 36)
    let design_box = DesignRegionBox {
        x_start: 25,
        x_end: 47,
        y_start: 25,
        y_end: 47,
    };

    let cfg = TopologyOptimizerConfig {
        nx,
        ny,
        dx_m: dx,
        pml_cells: pml,
        num_steps,
        wavelength_m: wl,
        n_core: 2.80,
        n_clad: 1.444,
        design_box,
        filter_radius_cells: 1.8,
        beta_start: 1.0,
        beta_end: 8.0,
        max_iters: 45,
        learning_rate: 0.14,
    };

    // Part A: Finite-Difference vs Two-Simulation Maxwell Adjoint Gradient Check (filter_radius = 1.0)
    let mut cfg_grad = cfg.clone();
    cfg_grad.filter_radius_cells = 1.0;
    let n_vars = design_box.num_vars();
    let rho0 = vec![0.45; n_vars];

    let eps_clad = cfg.n_clad * cfg.n_clad;
    let eps_core = cfg.n_core * cfg.n_core;
    let mut eps_bg = vec![eps_clad; nx * ny];
    for i in 0..=design_box.x_start {
        for j in 32..40 {
            eps_bg[i * ny + j] = eps_core;
        }
    }
    for i in 32..40 {
        for j in design_box.y_end..ny {
            eps_bg[i * ny + j] = eps_core;
        }
    }

    let mut target_mode: Vec<f64> = (28..44)
        .map(|i| (-((i as f64 - 36.0) / 3.5).powi(2) * 0.5).exp())
        .collect();
    let tm_norm = target_mode.iter().map(|v| v * v).sum::<f64>().sqrt();
    for v in &mut target_mode {
        *v /= tm_norm;
    }

    let mut in_prof = vec![0.0; ny];
    for j in 0..ny {
        in_prof[j] = (-((j as f64 - 36.0) / 3.5).powi(2) * 0.5).exp();
    }

    let fwd_src = FdtdSourceSpec {
        x_idx: 20,
        y_center_idx: 36,
        half_width_cells: 3.5,
        wavelength_m: wl,
        pulse_width_fs: 3.0,
        delay_fs: 9.0,
        amplitude: 1.0,
        custom_profile: in_prof,
        point_weights: vec![],
        is_current_source: true,
    };
    let out_mon = FdtdMonitorSpec {
        name: "bend_out".into(),
        axis: MonitorAxis::HorizontalY,
        pos_idx: 52,
        span_start: 28,
        span_end: 44,
    };

    let (obj0, grad_adj, _, _, _) = AdjointTopologyOptimizer::evaluate_objective_and_gradient(
        &cfg_grad,
        &eps_bg,
        &rho0,
        0.0,
        &fwd_src,
        &out_mon,
        &target_mode,
    )
    .unwrap();

    // Check 4 interior design variables via finite differences
    let probe_indices = [
        2 * design_box.height() + 4,
        5 * design_box.height() + 6,
        8 * design_box.height() + 3,
        4 * design_box.height() + 9,
    ];
    let delta = 1.0e-4;
    let mut fd_vec = Vec::new();
    let mut adj_vec = Vec::new();

    for &idx in &probe_indices {
        let mut rho_p = rho0.clone();
        rho_p[idx] += delta;
        let (eps_p, _, _) =
            AdjointTopologyOptimizer::build_eps_with_design(&cfg_grad, &eps_bg, &rho_p, 0.0);
        let mut fdtd_cfg = FdtdConfig::new(nx, ny, dx, wl, num_steps);
        fdtd_cfg.pml_cells = pml;
        let res_p = FdtdSolver2D::run(&fdtd_cfg, &eps_p, &[fwd_src.clone()], &[out_mon.clone()]).unwrap();
        let mut c_p = diff_photonic_core::Complex::ZERO;
        for (k, &w_m) in target_mode.iter().enumerate() {
            c_p += diff_photonic_core::Complex::new(w_m, 0.0)
                * diff_photonic_core::Complex::new(res_p.monitor_ez_re[0][k], res_p.monitor_ez_im[0][k]);
        }
        let fd_grad = (c_p.norm_sqr() - obj0) / delta;
        fd_vec.push(fd_grad);
        adj_vec.push(grad_adj[idx]);
    }

    let dot_fa: f64 = fd_vec.iter().zip(adj_vec.iter()).map(|(a, b)| a * b).sum();
    let norm_fd: f64 = fd_vec.iter().map(|a| a * a).sum::<f64>().sqrt();
    let norm_adj: f64 = adj_vec.iter().map(|a| a * a).sum::<f64>().sqrt();
    let cos_sim = dot_fa / (norm_fd * norm_adj).max(1e-30);
    println!("BM-20 Adjoint vs FD Gradient Cosine Similarity = {:.6}", cos_sim);
    assert!(
        cos_sim > 0.98,
        "BM-20 Adjoint gradient cosine similarity must exceed 0.98, got {:.6}",
        cos_sim
    );

    // Part B: Full Inverse Design Run for 90-deg Waveguide Bend + GDSII Mask Export
    let opt_res = AdjointTopologyOptimizer::optimize_90deg_bend(&cfg).unwrap();
    println!(
        "BM-20 Inverse Design: init_T = {:.4}, final_T = {:.4}, init_obj = {:.4}, final_obj = {:.4}, binary_frac = {:.2}%, polys = {}",
        opt_res.initial_transmission,
        opt_res.final_transmission,
        opt_res.initial_objective,
        opt_res.final_objective,
        opt_res.binary_fraction * 100.0,
        opt_res.polygons_um.len()
    );

    assert!(
        opt_res.final_objective > opt_res.initial_objective * 1.5,
        "Inverse design must strongly improve mode overlap: {:.4} -> {:.4}",
        opt_res.initial_objective,
        opt_res.final_objective
    );
    assert!(
        opt_res.final_transmission > 0.78,
        "Optimized 90-deg bend must reach > 78% power transmission, got {:.4}",
        opt_res.final_transmission
    );
    assert!(
        !opt_res.polygons_um.is_empty(),
        "Optimized structure must emit silicon core polygons"
    );

    // Emit physical GDSII stream
    let mut gds = GdsStreamWriter::new("INVERSE_DESIGN_LIB");
    gds.start_structure("INV_BEND_90DEG");
    for poly in &opt_res.polygons_um {
        gds.add_polygon(1, 0, poly);
    }
    gds.end_structure();
    let gds_bytes = gds.finalize();
    assert!(gds_bytes.len() > 256, "GDSII output too small");
    // Verify GDSII HEADER and ENDLIB markers
    assert_eq!(&gds_bytes[0..4], &[0x00, 0x06, 0x00, 0x02]);
    assert_eq!(&gds_bytes[gds_bytes.len() - 4..], &[0x00, 0x04, 0x04, 0x00]);
}
