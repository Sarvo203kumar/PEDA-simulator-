//! Comprehensive integration tests for diff_photonic_circuit:
//! Schur complement reduction, MZI interference, and adjoint VJP gradient verification.

use diff_photonic_circuit::{
    CircuitNetlist, CompiledCircuit, ComponentInstance, InputPulse, OpticalCavityODE,
};
use diff_photonic_core::{Complex, MatrixC64};
use std::collections::HashMap;

/// Helper to generate a 2-port waveguide S-matrix given length, effective index, and loss.
fn make_waveguide_s(length_m: f64, neff: f64, loss_db_per_cm: f64, wavelength_m: f64) -> MatrixC64 {
    let beta = 2.0 * std::f64::consts::PI * neff / wavelength_m;
    let alpha_lin = loss_db_per_cm * 100.0 / (10.0 * std::f64::consts::LOG10_E);
    let t = (-alpha_lin * length_m / 2.0).exp() * Complex::exp_i(-beta * length_m);

    let mut mat = MatrixC64::zeros(2, 2);
    mat.set(0, 1, t);
    mat.set(1, 0, t);
    mat
}

/// Helper to generate a 4-port 50:50 directional coupler S-matrix.
fn make_coupler_50_50() -> MatrixC64 {
    let s02 = Complex::real((0.5_f64).sqrt());
    let s03 = Complex::imag(-(0.5_f64).sqrt());

    let mut mat = MatrixC64::zeros(4, 4);
    // Port 0 connections
    mat.set(0, 2, s02);
    mat.set(0, 3, s03);
    // Port 1 connections
    mat.set(1, 2, s03);
    mat.set(1, 3, s02);
    // Port 2 connections
    mat.set(2, 0, s02);
    mat.set(2, 1, s03);
    // Port 3 connections
    mat.set(3, 0, s03);
    mat.set(3, 1, s02);
    mat
}

#[test]
fn test_single_waveguide_schur_reduction() {
    let mut netlist = CircuitNetlist::new("single_waveguide_test");
    netlist
        .add_component(ComponentInstance::new("wg1", "Waveguide", vec!["in".into(), "out".into()]))
        .unwrap();
    netlist.expose_port("in0", "wg1.in").unwrap();
    netlist.expose_port("out0", "wg1.out").unwrap();

    let mut comp_ports = HashMap::new();
    comp_ports.insert("wg1".into(), vec!["in".into(), "out".into()]);

    let compiled = CompiledCircuit::compile(&netlist, &comp_ports).unwrap();

    let lambda = 1.55e-6;
    let wg_s = make_waveguide_s(100e-6, 2.445, 1.5, lambda);
    let mut comp_s = HashMap::new();
    comp_s.insert("wg1".into(), wg_s.clone());

    let circuit_s = compiled.solve(&comp_s, lambda).unwrap();
    assert_eq!(circuit_s.num_ports(), 2);

    let s12 = circuit_s.s("out0", "in0").unwrap();
    let expected_s12 = wg_s.get(1, 0);
    assert!((s12 - expected_s12).norm() < 1e-12);
}

#[test]
fn test_waveguide_cascade_schur_reduction() {
    let mut netlist = CircuitNetlist::new("cascade_test");
    netlist
        .add_component(ComponentInstance::new("wg1", "Waveguide", vec!["in".into(), "out".into()]))
        .unwrap();
    netlist
        .add_component(ComponentInstance::new("wg2", "Waveguide", vec!["in".into(), "out".into()]))
        .unwrap();

    netlist.connect("wg1.out", "wg2.in").unwrap();
    netlist.expose_port("in0", "wg1.in").unwrap();
    netlist.expose_port("out0", "wg2.out").unwrap();

    let mut comp_ports = HashMap::new();
    comp_ports.insert("wg1".into(), vec!["in".into(), "out".into()]);
    comp_ports.insert("wg2".into(), vec!["in".into(), "out".into()]);

    let compiled = CompiledCircuit::compile(&netlist, &comp_ports).unwrap();

    let lambda = 1.55e-6;
    let l1 = 50e-6;
    let l2 = 75e-6;
    let neff = 2.445;
    let loss = 1.5;

    let wg1_s = make_waveguide_s(l1, neff, loss, lambda);
    let wg2_s = make_waveguide_s(l2, neff, loss, lambda);

    let mut comp_s = HashMap::new();
    comp_s.insert("wg1".into(), wg1_s);
    comp_s.insert("wg2".into(), wg2_s);

    let circuit_s = compiled.solve(&comp_s, lambda).unwrap();

    // Cascaded analytical transmission
    let total_s = make_waveguide_s(l1 + l2, neff, loss, lambda);
    let analytical_t = total_s.get(1, 0);

    let simulated_t = circuit_s.s("out0", "in0").unwrap();
    let err = (simulated_t - analytical_t).norm();
    assert!(
        err < 1e-10,
        "Cascaded transmission mismatch: simulated {simulated_t}, analytical {analytical_t}, err {err}"
    );
}

#[test]
fn test_mach_zehnder_interferometer_schur() {
    let mut netlist = CircuitNetlist::new("mzi");
    netlist
        .add_component(ComponentInstance::new(
            "dc_in",
            "DirectionalCoupler",
            vec!["in0".into(), "in1".into(), "out0".into(), "out1".into()],
        ))
        .unwrap();
    netlist
        .add_component(ComponentInstance::new(
            "wg_top",
            "Waveguide",
            vec!["in".into(), "out".into()],
        ))
        .unwrap();
    netlist
        .add_component(ComponentInstance::new(
            "wg_bot",
            "Waveguide",
            vec!["in".into(), "out".into()],
        ))
        .unwrap();
    netlist
        .add_component(ComponentInstance::new(
            "dc_out",
            "DirectionalCoupler",
            vec!["in0".into(), "in1".into(), "out0".into(), "out1".into()],
        ))
        .unwrap();

    // Connect input coupler to arms
    netlist.connect("dc_in.out0", "wg_top.in").unwrap();
    netlist.connect("dc_in.out1", "wg_bot.in").unwrap();

    // Connect arms to output coupler
    netlist.connect("wg_top.out", "dc_out.in0").unwrap();
    netlist.connect("wg_bot.out", "dc_out.in1").unwrap();

    // Expose external pins
    netlist.expose_port("in0", "dc_in.in0").unwrap();
    netlist.expose_port("in1", "dc_in.in1").unwrap();
    netlist.expose_port("out0", "dc_out.out0").unwrap();
    netlist.expose_port("out1", "dc_out.out1").unwrap();

    let mut comp_ports = HashMap::new();
    comp_ports.insert("dc_in".into(), vec!["in0".into(), "in1".into(), "out0".into(), "out1".into()]);
    comp_ports.insert("wg_top".into(), vec!["in".into(), "out".into()]);
    comp_ports.insert("wg_bot".into(), vec!["in".into(), "out".into()]);
    comp_ports.insert("dc_out".into(), vec!["in0".into(), "in1".into(), "out0".into(), "out1".into()]);

    let compiled = CompiledCircuit::compile(&netlist, &comp_ports).unwrap();

    let lambda = 1.55e-6;
    let neff = 2.445;
    let dc = make_coupler_50_50();

    // Balanced MZI arms: L1 = L2 = 100 um
    let l_arm = 100e-6;
    let wg_top = make_waveguide_s(l_arm, neff, 0.0, lambda);
    let wg_bot = make_waveguide_s(l_arm, neff, 0.0, lambda);

    let mut comp_s = HashMap::new();
    comp_s.insert("dc_in".into(), dc.clone());
    comp_s.insert("wg_top".into(), wg_top);
    comp_s.insert("wg_bot".into(), wg_bot);
    comp_s.insert("dc_out".into(), dc.clone());

    let res_balanced = compiled.solve(&comp_s, lambda).unwrap();
    let t_bar = res_balanced.s("out0", "in0").unwrap().norm_sqr();
    let t_cross = res_balanced.s("out1", "in0").unwrap().norm_sqr();

    // For 50:50 DC with -90 deg cross coupling, two cascaded 50:50 couplers route 100% to cross port
    assert!(
        (t_cross - 1.0).abs() < 1e-10,
        "Expected balanced MZI cross transmission 1.0, got {t_cross}"
    );
    assert!(
        t_bar < 1e-10,
        "Expected balanced MZI bar transmission 0.0, got {t_bar}"
    );

    // Now introduce a pi phase shift in the bottom arm
    let delta_l = lambda / (2.0 * neff); // induces Delta phi = pi
    let wg_bot_pi = make_waveguide_s(l_arm + delta_l, neff, 0.0, lambda);
    comp_s.insert("wg_bot".into(), wg_bot_pi);

    let res_pi = compiled.solve(&comp_s, lambda).unwrap();
    let t_bar_pi = res_pi.s("out0", "in0").unwrap().norm_sqr();
    let t_cross_pi = res_pi.s("out1", "in0").unwrap().norm_sqr();

    // Transmission should completely invert to bar port!
    assert!(
        (t_bar_pi - 1.0).abs() < 1e-10,
        "Expected pi-shifted MZI bar transmission 1.0, got {t_bar_pi}"
    );
    assert!(
        t_cross_pi < 1e-10,
        "Expected pi-shifted MZI cross transmission 0.0, got {t_cross_pi}"
    );
}

#[test]
fn test_adjoint_vjp_gradient_accuracy() {
    let mut netlist = CircuitNetlist::new("adjoint_test");
    netlist
        .add_component(ComponentInstance::new("wg1", "Waveguide", vec!["in".into(), "out".into()]))
        .unwrap();
    netlist
        .add_component(ComponentInstance::new("wg2", "Waveguide", vec!["in".into(), "out".into()]))
        .unwrap();

    netlist.connect("wg1.out", "wg2.in").unwrap();
    netlist.expose_port("in0", "wg1.in").unwrap();
    netlist.expose_port("out0", "wg2.out").unwrap();

    let mut comp_ports = HashMap::new();
    comp_ports.insert("wg1".into(), vec!["in".into(), "out".into()]);
    comp_ports.insert("wg2".into(), vec!["in".into(), "out".into()]);

    let compiled = CompiledCircuit::compile(&netlist, &comp_ports).unwrap();

    let lambda = 1.55e-6;
    let neff = 2.445;
    let loss = 2.0; // dB/cm
    let l1 = 100e-6;
    let l2 = 150e-6;

    let wg1_s = make_waveguide_s(l1, neff, loss, lambda);
    let wg2_s = make_waveguide_s(l2, neff, loss, lambda);

    let mut comp_s = HashMap::new();
    comp_s.insert("wg1".into(), wg1_s);
    comp_s.insert("wg2".into(), wg2_s);

    // Forward pass with state retention
    let forward_state = compiled.forward_with_state(&comp_s).unwrap();

    // Objective function: Loss = |S_out0,in0|^2 (Transmitted power)
    // S_out0,in0 is at index (1, 0)
    let s_val = forward_state.s_circuit.get(1, 0);

    // d(Loss)/d(S_ij) = 2 * S_ij
    let mut loss_grad = MatrixC64::zeros(2, 2);
    loss_grad.set(1, 0, Complex::new(2.0 * s_val.re, 2.0 * s_val.im));

    // Analytical Jacobian of wg1 with respect to length L1:
    // t(L) = exp(-alpha*L/2 - i*beta*L) => dt/dL = (-alpha/2 - i*beta) * t
    let alpha_lin = loss * 100.0 / (10.0 * std::f64::consts::LOG10_E);
    let beta = 2.0 * std::f64::consts::PI * neff / lambda;
    let prop_const = Complex::new(-alpha_lin / 2.0, -beta);

    let t1 = make_waveguide_s(l1, neff, loss, lambda).get(1, 0);
    let dt1_dl1 = prop_const * t1;

    let mut ds_dl1 = MatrixC64::zeros(2, 2);
    ds_dl1.set(0, 1, dt1_dl1);
    ds_dl1.set(1, 0, dt1_dl1);

    let mut comp_jacobians = HashMap::new();
    let mut wg1_params = HashMap::new();
    wg1_params.insert("length".into(), ds_dl1);
    comp_jacobians.insert("wg1".into(), wg1_params);

    // Evaluate reverse-mode VJP gradient
    let gradients = compiled
        .backward_vjp(&forward_state, &loss_grad, &comp_jacobians)
        .unwrap();
    let adjoint_grad = gradients["wg1.length"];

    // Finite difference check: dL/dL1 approx (L(L1 + eps) - L(L1 - eps)) / (2 * eps)
    let eps = 1e-9; // 1 nm perturbation
    let wg1_plus = make_waveguide_s(l1 + eps, neff, loss, lambda);
    let wg1_minus = make_waveguide_s(l1 - eps, neff, loss, lambda);

    let mut comp_s_plus = comp_s.clone();
    comp_s_plus.insert("wg1".into(), wg1_plus);
    let s_plus = compiled.solve(&comp_s_plus, lambda).unwrap();
    let loss_plus = s_plus.s("out0", "in0").unwrap().norm_sqr();

    let mut comp_s_minus = comp_s.clone();
    comp_s_minus.insert("wg1".into(), wg1_minus);
    let s_minus = compiled.solve(&comp_s_minus, lambda).unwrap();
    let loss_minus = s_minus.s("out0", "in0").unwrap().norm_sqr();

    let fd_grad = (loss_plus - loss_minus) / (2.0 * eps);

    let rel_err = (adjoint_grad - fd_grad).abs() / fd_grad.abs();
    assert!(
        rel_err < 1e-6,
        "Adjoint gradient error too large: adjoint = {adjoint_grad:.8e}, finite_diff = {fd_grad:.8e}, rel_err = {rel_err:.2e}"
    );
}

#[test]
fn test_cavity_time_domain_ode() {
    let photon_lifetime = 10e-12; // 10 ps
    let coupling_rate = 1.0 / photon_lifetime;
    let cavity = OpticalCavityODE::new(photon_lifetime, coupling_rate, 0.0);

    let pulse = InputPulse::Gaussian {
        peak_amplitude: 1.0,
        t0_s: 20e-12,
        fwhm_s: 5e-12,
    };

    let result = cavity.simulate((0.0, 80e-12), 0.1e-12, &pulse).unwrap();

    assert!(!result.time_points_s.is_empty());
    let max_energy = result
        .intracavity_energies
        .iter()
        .cloned()
        .fold(0.0, f64::max);
    assert!(
        max_energy > 0.0,
        "Intracavity energy should build up during pulse arrival"
    );

    // At late time (80 ps), cavity energy must have decayed toward zero
    let final_energy = *result.intracavity_energies.last().unwrap();
    assert!(
        final_energy < max_energy * 1e-2,
        "Cavity energy should exponentially decay: final {final_energy}, max {max_energy}"
    );
}

#[test]
fn test_bm25_kerr_cavity_optical_bistability() {
    use diff_photonic_circuit::KerrCavityODE;

    // Detuning / (gamma_tot / 2) = 2.5 / 0.5 = 5.0 > sqrt(3) -> optical bistability
    // Bistable window for these parameters is P_in in [1.24, 5.06]; midpoint P = 3.5 lies cleanly inside.
    let kerr = KerrCavityODE::new(1.0, 0.5, 2.5, 1.0);
    let res = kerr.evaluate_bistability_hysteresis(0.0, 7.0, 41, 0.05, 2000);

    println!(
        "BM-25 Kerr Bistability: lower_mid={:.4}, upper_mid={:.4}, max_steady_res={:.4e}",
        res.lower_branch_energy_at_mid,
        res.upper_branch_energy_at_mid,
        res.max_steady_residual
    );

    assert!(
        res.upper_branch_energy_at_mid > res.lower_branch_energy_at_mid + 0.5,
        "Expected clear optical bistability hysteresis loop between backward and forward sweeps"
    );
    assert!(
        res.max_steady_residual < 5e-4,
        "All steady-state RK4 sweep points must satisfy analytical cubic residual < 5e-4, got {:.4e}",
        res.max_steady_residual
    );
}
