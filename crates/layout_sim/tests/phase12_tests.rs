//! # Phase 12 Integration Tests: Sub-1nm Atomistic TCAD & 3D NEGF Quantum Transport
//! Verifies:
//! 1. 3D NEGF self-consistent Poisson-Schrodinger solver convergence.
//! 2. Ballistic vs dissipative transport under acoustic and optical phonon scattering.
//! 3. Monolayer 2D MoS2 channel quantum transmission and subthreshold swing (SS < 70 mV/dec).
//! 4. 3.0T CFET ribbon ballistic current scaling and tunneling leakage suppression.

use layout_sim::{
    NegfDeviceKind, PhononScatteringModel, NegfConfig, NegfEngine,
};

#[test]
fn test_phase12_mos2_negf_quantum_transport() {
    let mut config = NegfConfig::default();
    config.device_kind = NegfDeviceKind::MoS2Monolayer2D;
    config.channel_length_nm = 5.0;
    config.channel_width_nm = 10.0;
    config.v_ds = 0.70;
    config.v_gs = 0.70;
    config.scattering = PhononScatteringModel::FullInelastic;

    let report = NegfEngine::simulate(&config);

    // Verify self-consistent Poisson convergence
    assert!(report.poisson_iterations_converged > 0);
    assert!(report.poisson_iterations_converged <= 12);

    // Dissipative current must be positive and degraded relative to ballistic by phonon scattering
    assert!(report.ballistic_current_u_a > report.dissipative_current_u_a);
    assert!(report.dissipative_current_u_a > 1.0, "5nm MoS2 must conduct > 1.0 uA drive current");

    // Mean free path for MoS2 monolayer at 300K ~ 15-25 nm
    assert!(report.mean_free_path_nm > 5.0 && report.mean_free_path_nm < 30.0);
    assert!(report.phonon_scattering_rate_thz > 4.0, "Inelastic scattering must be > 4 THz");

    // Subthreshold Swing must be near the thermal limit for ultra-thin body 2D MoS2
    assert!(report.subthreshold_swing_mv_per_dec < 70.0, "Subthreshold swing must be < 70 mV/dec");
    assert!(report.ion_ioff_ratio > 1.0e6, "Ion/Ioff ratio must exceed 10^6");
}

#[test]
fn test_phase12_cfet_ribbon_negf_ballistic_limit() {
    let mut config = NegfConfig::default();
    config.device_kind = NegfDeviceKind::RibbonCfet3D;
    config.channel_length_nm = 7.0;
    config.channel_width_nm = 15.0;
    config.body_thickness_nm = 3.0; // 3nm Si ribbon
    config.v_ds = 0.70;
    config.v_gs = 0.70;
    config.scattering = PhononScatteringModel::Ballistic;

    let report = NegfEngine::simulate(&config);

    // In ballistic mode, dissipative equals ballistic current
    assert!((report.ballistic_current_u_a - report.dissipative_current_u_a).abs() < 1e-6);
    assert!(report.ballistic_current_u_a > 5.0, "CFET ribbon in ballistic mode must deliver > 5 uA");
    assert_eq!(report.phonon_scattering_rate_thz, 0.0);
    assert_eq!(report.mean_free_path_nm, 100.0);
}

#[test]
fn test_phase12_quantum_tunneling_suppression_scaling() {
    // Compare 3nm gate length vs 7nm gate length tunneling leakage
    let mut config_short = NegfConfig::default();
    config_short.channel_length_nm = 3.0;
    config_short.v_gs = 0.10; // subthreshold bias
    let report_short = NegfEngine::simulate(&config_short);

    let mut config_long = NegfConfig::default();
    config_long.channel_length_nm = 7.0;
    config_long.v_gs = 0.10;
    let report_long = NegfEngine::simulate(&config_long);

    // 7nm channel must have significantly lower tunneling leakage than 3nm channel
    assert!(report_short.quantum_tunneling_leakage_u_a > report_long.quantum_tunneling_leakage_u_a);
}
