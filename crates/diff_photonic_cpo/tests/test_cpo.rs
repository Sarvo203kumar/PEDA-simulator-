//! # Phase 15 Integration Tests: Co-Packaged Optics & 3D Heterogeneous Multi-Die Interconnect
//! Verifies:
//! 1. UCIe-A electrical-to-optical PHY eye opening, jitter decomposition, and BER < 10^-12.
//! 2. Multi-die 1500 W compute die thermal crosstalk and micro-heater PID lock within 5 pm.
//! 3. 64-channel DWDM optical link budget with > 5 dB margin and OSNR > 25 dB.

use diff_photonic_cpo::{
    ModulationFormat, UciePhyConfig, UciePhyEngine,
    ThermalCpoConfig, ThermalCpoEngine,
    DwdmLinkConfig, DwdmLinkEngine,
};

#[test]
fn test_phase15_ucie_phy_eye_diagram_and_ber() {
    let mut config = UciePhyConfig::default();
    config.lane_data_rate_gbps = 32.0;
    config.num_lanes = 16;
    config.modulation = ModulationFormat::Nrz;

    let report = UciePhyEngine::evaluate(&config);

    assert_eq!(report.total_bandwidth_tbps, 0.512, "16 lanes @ 32 Gbps = 0.512 Tbps");
    assert!((report.unit_interval_ps - 31.25).abs() < 0.01, "32 Gbps UI must be 31.25 ps");
    assert!(report.eye_height_mv > 400.0, "Eye opening height must exceed 400 mV");
    assert!(report.eye_width_ps > 10.0, "Eye width opening must exceed 10 ps");
    assert!(report.q_factor > 7.0, "Q-factor must exceed 7.0 for BER < 10^-12");
    assert!(report.bit_error_rate < 1.0e-12, "UCIe-A optical link BER must be < 10^-12");
    assert!(report.energy_per_bit_pj < 1.0, "Optical interconnect energy must be sub-pJ/bit");
}

#[test]
fn test_phase15_multi_die_thermal_crosstalk_and_closed_loop_heater() {
    let mut config = ThermalCpoConfig::default();
    config.compute_die_power_w = 1500.0;
    config.die_to_pe_distance_mm = 2.0;
    config.microchannel_cooling_active = true;

    let report = ThermalCpoEngine::simulate(&config);

    // Temperature rise of photonic engine must be modest with microchannel cooling
    assert!(report.photonic_engine_temp_c > 25.0);
    assert!(report.photonic_engine_temp_c < 60.0);

    // Uncompensated thermal drift is significant (~ 135 pm, much larger than the 5 pm resonance window)
    assert!(report.uncompensated_thermal_shift_nm > 0.10);

    // Closed-loop micro-heater locks the resonance
    assert!(report.is_locked, "Micro-heater controller must lock microring resonance");
    assert!(report.residual_wavelength_error_pm < 5.0, "Residual error must be < 5 pm");
    assert!(report.closed_loop_heater_power_mw < 20.0, "Heater power must be < 20 mW");
    assert!(report.optical_penalty_db < 0.10, "Optical detuning penalty must be < 0.1 dB");
}

#[test]
fn test_phase15_dwdm_optical_link_budget_64_channels() {
    let mut config = DwdmLinkConfig::default();
    config.num_channels = 64;
    config.laser_power_dbm = 10.0;

    let report = DwdmLinkEngine::evaluate(&config);

    assert_eq!(report.total_optical_throughput_tbps, 2.048, "64 channels @ 32 Gbps = 2.048 Tbps");
    assert!(report.total_link_loss_db < 15.0, "Total link insertion loss must be < 15 dB");
    assert!(report.link_margin_db > 5.0, "Link margin above sensitivity must exceed 5 dB");
    assert!(report.osnr_db > 25.0, "Optical SNR must exceed 25 dB");
    assert!(report.is_link_viable, "64-channel DWDM optical link must be fully viable");
}
