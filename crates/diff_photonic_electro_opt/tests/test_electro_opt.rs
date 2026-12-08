//! Comprehensive Integration Tests for Electro-Optic Co-Simulation Engine (Milestone 6).

use diff_photonic_core::Complex;
use diff_photonic_electro_opt::{
    ElectroOpticMziModulator, FosterThermalNetwork, OptPotential, Position2D, SorefBennettModel,
    StabilizedPhaseShifter, ThermalCrosstalkEngine, ThermalHeaterChannel,
};

#[test]
fn test_verilog_a_disciplines() {
    let c = Complex::new(0.6, 0.8);
    let opt = OptPotential::from_complex(c);
    assert!((opt.power_watts() - 1.0).abs() < 1e-12);
    assert!((opt.phase_rad() - 0.8_f64.atan2(0.6)).abs() < 1e-12);

    let h = Complex::new(0.0, 1.0); // 90 deg phase rotation
    let rot = opt.apply_transfer(h);
    assert!((rot.re - (-0.8)).abs() < 1e-12);
    assert!((rot.im - 0.6).abs() < 1e-12);
    assert!((rot.power_watts() - 1.0).abs() < 1e-12);
}

#[test]
fn test_soref_bennett_carrier_dispersion_and_clamping() {
    let sb = SorefBennettModel::silicon_1550nm();

    // Known point: Delta Ne = 1e18 cm^-3, Delta Nh = 1e18 cm^-3
    let pert = sb.evaluate(1.0e18, 1.0e18);

    // Delta n = -8.8e-22 * 1e18 - 8.5e-18 * (1e18)^0.8
    // (1e18)^0.8 = 10^(14.4) = 2.51188643e14
    // Delta n = -8.8e-4 - 8.5e-18 * 2.51188643e14 = -8.8e-4 - 2.1351e-3 = -3.0151e-3
    assert!(
        (pert.delta_n - (-0.0030151)).abs() < 1.0e-5,
        "delta_n expected ~ -3.015e-3, got {}",
        pert.delta_n
    );

    // Delta alpha = 8.5e-18 * 1e18 + 6.0e-18 * 1e18 = 8.5 + 6.0 = 14.5 cm^-1
    assert!(
        (pert.delta_alpha_per_cm - 14.5).abs() < 1.0e-6,
        "delta_alpha expected 14.5 cm^-1, got {}",
        pert.delta_alpha_per_cm
    );

    // Verify domain clamping on unphysical negative carrier density
    let clamped_pert = sb.evaluate(-5.0e17, -2.0e18);
    assert_eq!(clamped_pert.delta_n, 0.0);
    assert_eq!(clamped_pert.delta_alpha_per_cm, 0.0);

    // Verify analytical sensitivities against numerical central finite differences
    let ne0 = 2.5e17;
    let nh0 = 4.0e17;
    let sens = sb.evaluate_sensitivities(ne0, nh0);

    let eps = 1.0e12; // small carrier perturbation
    let p_plus_e = sb.evaluate(ne0 + eps, nh0);
    let p_minus_e = sb.evaluate(ne0 - eps, nh0);
    let fd_dn_dne = (p_plus_e.delta_n - p_minus_e.delta_n) / (2.0 * eps);
    let fd_dalpha_dne = (p_plus_e.delta_alpha_per_cm - p_minus_e.delta_alpha_per_cm) / (2.0 * eps);

    assert!(
        ((sens.d_dn_d_ne - fd_dn_dne) / sens.d_dn_d_ne).abs() < 1.0e-5,
        "Sensitivity d_dn_d_ne relative error too large"
    );
    assert!(
        ((sens.d_dalpha_d_ne - fd_dalpha_dne) / sens.d_dalpha_d_ne).abs() < 1.0e-5,
        "Sensitivity d_dalpha_d_ne relative error too large"
    );

    let p_plus_h = sb.evaluate(ne0, nh0 + eps);
    let p_minus_h = sb.evaluate(ne0, nh0 - eps);
    let fd_dn_dnh = (p_plus_h.delta_n - p_minus_h.delta_n) / (2.0 * eps);
    let fd_dalpha_dnh = (p_plus_h.delta_alpha_per_cm - p_minus_h.delta_alpha_per_cm) / (2.0 * eps);

    assert!(
        ((sens.d_dn_d_nh - fd_dn_dnh) / sens.d_dn_d_nh).abs() < 1.0e-5,
        "Sensitivity d_dn_d_nh relative error too large"
    );
    assert!(
        ((sens.d_dalpha_d_nh - fd_dalpha_dnh) / sens.d_dalpha_d_nh).abs() < 1.0e-5,
        "Sensitivity d_dalpha_d_nh relative error too large"
    );
}

#[test]
fn test_foster_thermal_network_step_response_and_rk4() {
    let network = FosterThermalNetwork::typical_silicon_microheater();
    let r_tot = network.total_thermal_resistance();
    assert_eq!(r_tot, 800.0 + 1200.0 + 500.0); // 2500 K/W

    let p_step = 0.020; // 20 mW heater dissipation
    let steady_t_rise = r_tot * p_step; // 2500 * 0.020 = 50.0 K
    let expected_t_inf = 300.0 + steady_t_rise; // 350.0 K

    // Check analytical asymptotic response
    let t_inf = network.analytical_step_response(p_step, 10.0); // after 10 s >> 150 us
    assert!((t_inf - expected_t_inf).abs() < 1.0e-3);

    // Simulate dynamically with RK4 over 500 us (transient to near-steady-state)
    let n_steps = 1000;
    let t_final = 500.0e-6; // 500 us
    let dt = t_final / n_steps as f64;
    let t_span: Vec<f64> = (0..=n_steps).map(|i| i as f64 * dt).collect();
    let power_profile: Vec<f64> = vec![p_step; t_span.len()];

    let traj = network.simulate_dynamic(&t_span, &power_profile);

    // Verify RK4 trajectory agrees with analytical step response at intermediate and end times
    for (i, &t) in t_span.iter().enumerate().step_by(100) {
        let expected = network.analytical_step_response(p_step, t);
        let actual = traj[i];
        let rel_err = (actual - expected).abs() / expected;
        assert!(
            rel_err < 0.001,
            "Mismatch at t = {:.2e} s: actual = {}, expected = {}",
            t,
            actual,
            expected
        );
    }
}

#[test]
fn test_spatial_thermal_crosstalk_and_inverse_synthesis() {
    // 3 phase shifters spaced along x-axis at 0 um, 40 um, and 80 um
    let channels = vec![
        ThermalHeaterChannel::new("ps0", Position2D::new(0.0, 0.0), 200.0e-6, 2500.0),
        ThermalHeaterChannel::new("ps1", Position2D::new(40.0, 0.0), 200.0e-6, 2500.0),
        ThermalHeaterChannel::new("ps2", Position2D::new(80.0, 0.0), 200.0e-6, 2500.0),
    ];

    let engine = ThermalCrosstalkEngine::new(channels);
    let k_mat = engine.coupling_matrix();

    // Verify diagonal is self-resistance
    assert_eq!(k_mat[0][0], 2500.0);
    assert_eq!(k_mat[1][1], 2500.0);
    assert_eq!(k_mat[2][2], 2500.0);

    // Verify symmetric off-diagonal crosstalk decays with distance
    // d(ps0, ps1) = 40 um, d(ps0, ps2) = 80 um
    assert!(k_mat[0][1] > 0.0);
    assert!((k_mat[0][1] - k_mat[1][0]).abs() < 1e-12);
    assert!(k_mat[0][1] > k_mat[0][2]); // 40 um has more crosstalk than 80 um

    // Test inverse crosstalk synthesis:
    // Want phase shifts [pi, 0.0, pi/2] on the 3 channels
    let target_phases = vec![
        std::f64::consts::PI,
        0.0,
        std::f64::consts::FRAC_PI_2,
    ];
    let wavelength_m = 1.55e-6;

    let synthesized_powers = engine
        .synthesize_heater_powers(&target_phases, wavelength_m)
        .expect("Synthesis must succeed");

    // Re-evaluate forward phase shifts with synthesized powers
    let evaluated_phases = engine.evaluate_phase_shifts(&synthesized_powers, wavelength_m);

    for ch in 0..3 {
        let err = (evaluated_phases[ch] - target_phases[ch]).abs();
        assert!(
            err < 1.0e-9,
            "Channel {} phase error = {:.4e} rad (expected {}, got {})",
            ch,
            err,
            target_phases[ch],
            evaluated_phases[ch]
        );
    }
}

#[test]
fn test_transient_electro_optic_mzm_modulation() {
    let mut mzm = ElectroOpticMziModulator::new(1000.0e-6); // 1 mm active length
    let lambda = 1.55e-6;

    // Tune arm 2 to quadrature
    mzm.tune_to_quadrature(lambda);

    // Simulate 0 to -3V square pulse over 1 ns
    let n_points = 200;
    let t_total = 1.0e-9;
    let dt = t_total / (n_points - 1) as f64;
    let time_span: Vec<f64> = (0..n_points).map(|i| i as f64 * dt).collect();

    // Voltage waveform: 0V for first 400 ps, -3.0V for next 400 ps, 0V for last 200 ps
    let voltage_waveform: Vec<f64> = time_span
        .iter()
        .map(|&t| {
            if t >= 0.4e-9 && t <= 0.8e-9 {
                -3.0 // Reverse bias pulse
            } else {
                0.0 // Zero bias
            }
        })
        .collect();

    // Continuous wave 1 mW (0 dBm) optical input: |A|^2 = 1e-3 W => |A| = sqrt(1e-3)
    let a_in = (1.0e-3_f64).sqrt();
    let opt_input: Vec<OptPotential> = vec![OptPotential::new(a_in, 0.0); n_points];

    let result = mzm.simulate_transient(&time_span, &voltage_waveform, lambda, &opt_input);

    assert_eq!(result.time_seconds.len(), n_points);
    assert_eq!(result.optical_power_cross_watts.len(), n_points);

    // Optical power should modulate significantly when voltage changes from 0 to -3V
    let p_at_0v = result.optical_power_cross_watts[50]; // at t = 250 ps (0V)
    let p_at_neg3v = result.optical_power_cross_watts[120]; // at t = 600 ps (-3V)

    assert!(
        (p_at_0v - p_at_neg3v).abs() > 0.05 * p_at_0v,
        "Electro-optic modulation depth insufficient: P(0V) = {}, P(-3V) = {}",
        p_at_0v,
        p_at_neg3v
    );

    println!(
        "MZM Co-Simulation: P(0V) = {:.4e} W, P(-3V) = {:.4e} W, Extinction Ratio = {:.2} dB",
        p_at_0v, p_at_neg3v, result.extinction_ratio_db
    );
}

/// Benchmark BM-12: Closed-Loop Thermal PID Phase Stabilization under Ambient Swings & Crosstalk
#[test]
fn test_bm12_closed_loop_thermal_pid_stabilization() {
    let mut shifter = StabilizedPhaseShifter::typical_silicon_shifter();

    // Simulation grid: 500 points over 5 milliseconds (dt = 10 us)
    let n_steps = 500;
    let t_total = 5.0e-3; // 5 ms
    let dt = t_total / (n_steps - 1) as f64;
    let t_span: Vec<f64> = (0..n_steps).map(|i| i as f64 * dt).collect();

    // Target setpoint: pi phase shift = 3.14159265 rad (provides thermal bias headroom for bidirectional regulation)
    let phi_setpoint = std::f64::consts::PI;

    // Ambient temperature swing: 300 K base +- 3 K drift at 2 Hz (typical fast lab/chassis drift)
    let ambient_profile: Vec<f64> = t_span
        .iter()
        .map(|&t| 300.0 + 3.0 * (2.0 * std::f64::consts::PI * 2.0 * t).sin())
        .collect();

    // Neighbor heater thermal crosstalk disturbance: 20 mW step starting at 1.0 ms
    let crosstalk_power_profile: Vec<f64> = t_span
        .iter()
        .map(|&t| if t >= 1.0e-3 { 0.020 } else { 0.0 })
        .collect();

    let crosstalk_gain = 250.0; // 250 K/W crosstalk coupling

    // Run closed-loop PID thermal stabilization simulation
    let sim_result = shifter.simulate_stabilization(
        phi_setpoint,
        &t_span,
        &ambient_profile,
        &crosstalk_power_profile,
        crosstalk_gain,
    );

    // 1. Actuator power limits strictly respected
    for &p in &sim_result.heater_power_w {
        assert!(p >= 0.0, "Heater power cannot be negative");
        assert!(p <= 0.080 + 1e-9, "Heater power exceeded max limit: {p}");
    }

    // 2. Steady-state error evaluation in settled regime (t in [2.5 ms, 5.0 ms])
    let ss_error = sim_result.max_error_in_range(2.5e-3, 5.0e-3);
    println!(
        "BM-12 PID Stabilization: Setpoint = {:.6} rad, Settled SS Error = {:.6e} rad",
        phi_setpoint, ss_error
    );
    for idx in [400, 420, 440, 460, 480, 490, 495, 498, 499] {
        println!(
            "Step {:3}: t = {:.4e} s, meas_phi = {:.6} rad, err = {:.6} rad, P = {:.4e} W",
            idx, sim_result.time_points[idx], sim_result.measured_phase[idx],
            sim_result.phase_error[idx], sim_result.heater_power_w[idx]
        );
    }

    assert!(
        ss_error < 1.0e-3,
        "BM-12 Phase stabilization error exceeded 1e-3 rad: got {:.6e}",
        ss_error
    );

    // 3. Verify open-loop uncontrolled phase drift is orders of magnitude worse
    let open_loop_max_phase_drift = shifter.thermo_optic_coeff_rad_per_k * (3.0 + 250.0 * 0.020);
    assert!(
        open_loop_max_phase_drift > 1.0,
        "Open-loop drift should be large (> 1 rad) to demonstrate PID suppression"
    );

    let suppression_factor = open_loop_max_phase_drift / ss_error;
    println!(
        "BM-12 Thermal Disturbance Suppression Ratio: {:.1}x (from {:.3} rad open-loop to {:.4e} rad closed-loop)",
        suppression_factor, open_loop_max_phase_drift, ss_error
    );
    assert!(
        suppression_factor > 1000.0,
        "PID controller must provide > 1000x disturbance rejection"
    );
}
