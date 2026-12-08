//! Electro-Optic Co-Simulation Engine & Transient MZI Modulator.
//!
//! Bridges time-domain electrical driving voltages and thermal dissipation
//! into optical circuit envelope transmission, extinction ratio, and eye metrics.

use crate::disciplines::OptPotential;
use crate::soref_bennett::PnJunctionDepletionModel;
use crate::thermal_network::FosterThermalNetwork;
use diff_photonic_core::Complex;
use serde::{Deserialize, Serialize};

/// High-speed electro-optic Mach-Zehnder Modulator (MZM).
///
/// Features:
/// - RF carrier-depletion phase shifter in Arm 1 driven by transient voltage $V(t)$
/// - Thermal phase shifter in Arm 2 driven by heater power $P_{\text{dc}}$ for quadrature bias point tuning
/// - Insertion loss and passive phase delay balance
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ElectroOpticMziModulator {
    pub rf_pn_junction: PnJunctionDepletionModel,
    pub thermal_network: FosterThermalNetwork,
    pub passive_arm_length_m: f64,
    pub heater_power_watts: f64,
    pub excess_loss_db: f64,
    pub dn_dt: f64, // Silicon thermo-optic coefficient
}

impl ElectroOpticMziModulator {
    pub fn new(active_length_m: f64) -> Self {
        Self {
            rf_pn_junction: PnJunctionDepletionModel::new(
                0.85,    // V_bi = 0.85 V
                4.0e17,  // 4e17 cm^-3 doping
                0.70,    // 70% optical overlap
                active_length_m,
            ),
            thermal_network: FosterThermalNetwork::typical_silicon_microheater(),
            passive_arm_length_m: active_length_m,
            heater_power_watts: 0.0,
            excess_loss_db: 1.5,
            dn_dt: 1.86e-4,
        }
    }

    /// Set DC heater power for operating point bias (e.g. quadrature bias point).
    pub fn with_dc_heater_power(mut self, power_watts: f64) -> Self {
        self.heater_power_watts = power_watts;
        self
    }

    /// Set operating point to quadrature bias ($\Delta\phi = \pi/2$) at wavelength $\lambda_0$.
    pub fn tune_to_quadrature(&mut self, wavelength_m: f64) {
        let k0 = 2.0 * std::f64::consts::PI / wavelength_m;
        let r_tot = self.thermal_network.total_thermal_resistance();
        // Delta phi = k0 * dn/dT * L * Delta T = k0 * dn/dT * L * (R_th * P) = pi/2
        let target_phase = std::f64::consts::FRAC_PI_2;
        let p_quad = target_phase / (k0 * self.dn_dt * self.passive_arm_length_m * r_tot);
        self.heater_power_watts = p_quad.max(0.0);
    }

    /// Single time-step evaluation of the optical transfer function:
    /// returns complex transmission coefficient $H(t)$ from input to bar/cross output.
    pub fn evaluate_transmission(
        &self,
        rf_voltage_volts: f64,
        wavelength_m: f64,
        arm2_temp_k: f64,
    ) -> (Complex, Complex) {
        // Arm 1: RF PN junction phase and attenuation
        let (phi_rf, loss_rf_db) = self
            .rf_pn_junction
            .optical_response(rf_voltage_volts, wavelength_m);
        let amp_rf = 10.0_f64.powf(-loss_rf_db / 20.0);
        let t_arm1 = amp_rf * Complex::exp_i(phi_rf);

        // Arm 2: Thermal bias phase
        let k0 = 2.0 * std::f64::consts::PI / wavelength_m;
        let delta_t = arm2_temp_k - self.thermal_network.ambient_temp_k;
        let phi_thermal = k0 * self.dn_dt * self.passive_arm_length_m * delta_t;
        let t_arm2 = Complex::exp_i(phi_thermal);

        // Ideal 50:50 splitters:
        // Bar output (cross-interference): 0.5 * (t_arm1 - t_arm2)
        // Cross output (constructive at zero): 0.5 * (t_arm1 + t_arm2)
        let pass_loss = 10.0_f64.powf(-self.excess_loss_db / 20.0);
        let t_bar = pass_loss * 0.5 * (t_arm1 - t_arm2);
        let t_cross = pass_loss * 0.5 * (t_arm1 + t_arm2);

        (t_bar, t_cross)
    }

    /// Simulate transient response to time-varying RF voltage waveform $V_{\text{rf}}(t)$.
    pub fn simulate_transient(
        &self,
        t_span_seconds: &[f64],
        voltage_waveform_volts: &[f64],
        wavelength_m: f64,
        optical_input_envelope: &[OptPotential],
    ) -> TransientSimulationResult {
        assert_eq!(
            t_span_seconds.len(),
            voltage_waveform_volts.len(),
            "Time and voltage waveform lengths must match"
        );
        assert_eq!(
            t_span_seconds.len(),
            optical_input_envelope.len(),
            "Time and optical input envelope lengths must match"
        );

        let n = t_span_seconds.len();
        // Arm 2 steady-state or dynamic temperature under constant DC heater power
        let steady_temp = self
            .thermal_network
            .analytical_step_response(self.heater_power_watts, 1.0); // Equilibrium reached

        let mut out_bar = Vec::with_capacity(n);
        let mut out_cross = Vec::with_capacity(n);
        let mut power_bar = Vec::with_capacity(n);
        let mut power_cross = Vec::with_capacity(n);

        for i in 0..n {
            let v_rf = voltage_waveform_volts[i];
            let (h_bar, h_cross) = self.evaluate_transmission(v_rf, wavelength_m, steady_temp);

            let e_in = optical_input_envelope[i].to_complex();
            let e_bar = e_in * h_bar;
            let e_cross = e_in * h_cross;

            let opt_bar = OptPotential::from_complex(e_bar);
            let opt_cross = OptPotential::from_complex(e_cross);

            power_bar.push(opt_bar.power_watts());
            power_cross.push(opt_cross.power_watts());
            out_bar.push(opt_bar);
            out_cross.push(opt_cross);
        }

        // Extinction ratio on cross output: P_max / P_min
        let max_cross = power_cross.iter().copied().fold(0.0_f64, f64::max);
        let min_cross = power_cross.iter().copied().fold(f64::INFINITY, f64::min);
        let extinction_ratio_db = if min_cross > 1e-18 {
            10.0 * (max_cross / min_cross).log10()
        } else {
            100.0
        };

        TransientSimulationResult {
            time_seconds: t_span_seconds.to_vec(),
            voltage_volts: voltage_waveform_volts.to_vec(),
            optical_out_bar: out_bar,
            optical_out_cross: out_cross,
            optical_power_bar_watts: power_bar,
            optical_power_cross_watts: power_cross,
            extinction_ratio_db,
        }
    }
}

/// Results of electro-optic transient co-simulation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransientSimulationResult {
    pub time_seconds: Vec<f64>,
    pub voltage_volts: Vec<f64>,
    pub optical_out_bar: Vec<OptPotential>,
    pub optical_out_cross: Vec<OptPotential>,
    pub optical_power_bar_watts: Vec<f64>,
    pub optical_power_cross_watts: Vec<f64>,
    pub extinction_ratio_db: f64,
}
