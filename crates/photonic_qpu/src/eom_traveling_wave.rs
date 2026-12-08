//! # High-Speed Thin-Film Lithium Niobate (TFLN) Traveling-Wave EOM Physics
//!
//! Models ultra-broadband electro-optic phase and amplitude modulators on $\text{LiNbO}_3$:
//! - Traveling-wave coplanar waveguide (CPW) RF electrodes
//! - Microwave-optical velocity matching: $\Delta n = n_\mu - n_{g, \text{opt}}$
//! - Conductor skin effect & dielectric loss: $\alpha_{\text{RF}}(f) = \alpha_0 \sqrt{f} + \alpha_d f$
//! - Small-signal electro-optic frequency response $S_{21, \text{EO}}(f)$
//! - 3-dB electro-optic bandwidth extraction ($f_{\text{3dB}} > 70\ \text{GHz}$)
//! - Half-wave voltage-length product $V_\pi \cdot L$ and picosecond in-flight quantum phase switching

use crate::complex::Complex;

/// Physical configuration of a Thin-Film Lithium Niobate (TFLN) traveling-wave modulator.
#[derive(Debug, Clone)]
pub struct TflnModulatorConfig {
    /// Active interaction length in centimeters (e.g. 1.0 cm).
    pub interaction_length_cm: f64,
    /// Optical group refractive index $n_{g, \text{opt}}$ at 1550 nm (nominal 2.25).
    pub n_opt_group: f64,
    /// Microwave effective phase index $n_\mu$ at 50 GHz (nominal 2.25 for velocity matching).
    pub n_rf_phase: f64,
    /// RF conductor skin-effect attenuation coefficient in $\text{dB}/(\text{cm}\cdot\sqrt{\text{GHz}})$ (nominal 0.38).
    pub alpha_cond_db_per_cm_sqrt_ghz: f64,
    /// RF dielectric loss coefficient in $\text{dB}/(\text{cm}\cdot\text{GHz})$ (nominal 0.04).
    pub alpha_diel_db_per_cm_ghz: f64,
    /// Half-wave voltage-length product $V_\pi \cdot L$ in $\text{V}\cdot\text{cm}$ (nominal 1.80).
    pub v_pi_l_v_cm: f64,
    /// Characteristic RF transmission line impedance in Ohms (nominal 50.0).
    pub z_rf_ohms: f64,
}

impl Default for TflnModulatorConfig {
    fn default() -> Self {
        Self {
            interaction_length_cm: 1.0,
            n_opt_group: 2.250,
            n_rf_phase: 2.245, // near-perfect velocity match: delta_n = -0.005
            alpha_cond_db_per_cm_sqrt_ghz: 0.38,
            alpha_diel_db_per_cm_ghz: 0.04,
            v_pi_l_v_cm: 1.80,
            z_rf_ohms: 50.0,
        }
    }
}

impl TflnModulatorConfig {
    /// Velocity mismatch parameter $\Delta n = n_\mu - n_{g, \text{opt}}$.
    pub fn velocity_mismatch(&self) -> f64 {
        self.n_rf_phase - self.n_opt_group
    }

    /// Half-wave voltage $V_\pi = (V_\pi \cdot L) / L$ in Volts.
    pub fn v_pi_volts(&self) -> f64 {
        self.v_pi_l_v_cm / self.interaction_length_cm
    }

    /// Calculate RF attenuation $\alpha(f)$ in Nepers/cm at frequency $f$ in GHz.
    ///
    /// $\alpha_{\text{Np}} = \alpha_{\text{dB}} / 8.686$
    pub fn rf_attenuation_nepers_per_cm(&self, f_ghz: f64) -> f64 {
        let f = f_ghz.max(0.001);
        let alpha_db = self.alpha_cond_db_per_cm_sqrt_ghz * f.sqrt() + self.alpha_diel_db_per_cm_ghz * f;
        alpha_db / 8.685889638
    }

    /// Compute the electro-optic modulation transfer function $m(f)$ and response in dB:
    /// $$m(f) = \left| \frac{1 - e^{-(\alpha(f) + i \frac{2\pi f}{c} \Delta n) L}}{(\alpha(f) + i \frac{2\pi f}{c} \Delta n) L} \right|$$
    pub fn evaluate_s21_eo_response(&self, f_ghz: f64) -> (f64, f64) {
        if f_ghz <= 1e-4 {
            return (1.0, 0.0);
        }

        const C_CM_PER_S: f64 = 2.99792458e10; // speed of light in cm/s
        let f_hz = f_ghz * 1e9;
        let alpha = self.rf_attenuation_nepers_per_cm(f_ghz);
        let delta_n = self.velocity_mismatch();
        let l = self.interaction_length_cm;

        let beta_mismatch = (2.0 * std::f64::consts::PI * f_hz / C_CM_PER_S) * delta_n;

        // Complex propagation parameter gamma = alpha + i * beta_mismatch
        let gamma_l = Complex::new(alpha * l, beta_mismatch * l);

        // Numerator = 1 - exp(-gamma * L)
        let exp_neg_gamma_l = Complex::from_polar((-alpha * l).exp(), -beta_mismatch * l);
        let numer = Complex::new(1.0, 0.0) - exp_neg_gamma_l;

        // m(f) = |numer / gamma_l|
        let m_mag = (numer / gamma_l).norm();
        let s21_db = 20.0 * m_mag.max(1e-12).log10();

        (m_mag, s21_db)
    }

    /// Extract 3-dB electro-optic bandwidth $f_{\text{3dB}}$ in GHz via binary search.
    pub fn compute_3db_bandwidth_ghz(&self) -> f64 {
        let mut low = 1.0;
        let mut high = 200.0;

        for _ in 0..30 {
            let mid = (low + high) / 2.0;
            let (_, s21_db) = self.evaluate_s21_eo_response(mid);
            if s21_db > -3.0 {
                low = mid;
            } else {
                high = mid;
            }
        }

        (low + high) / 2.0
    }

    /// Simulate dynamic in-flight phase modulation on a passing single photon:
    /// $$\Delta\phi(t) = \pi \frac{V(t)}{V_\pi}$$
    pub fn simulate_in_flight_phase_shift(&self, applied_voltage: f64) -> InFlightPhaseResult {
        let v_pi = self.v_pi_volts();
        let phase_shift_rad = std::f64::consts::PI * (applied_voltage / v_pi);

        // Optical switching extinction ratio for an MZI amplitude modulator:
        // ER = 10 * log10(1 / sin^2(delta_phi / 2))
        let sin_half = (phase_shift_rad / 2.0).sin();
        let transmission = sin_half.powi(2).clamp(1e-6, 1.0);
        let extinction_ratio_db = -10.0 * (1.0 - transmission).max(1e-6).log10();

        InFlightPhaseResult {
            applied_voltage_v: applied_voltage,
            v_pi_v: v_pi,
            phase_shift_rad,
            phase_shift_deg: phase_shift_rad.to_degrees(),
            mzi_transmission: transmission,
            extinction_ratio_db,
        }
    }
}

/// Result of in-flight dynamic phase modulation.
#[derive(Debug, Clone)]
pub struct InFlightPhaseResult {
    pub applied_voltage_v: f64,
    pub v_pi_v: f64,
    pub phase_shift_rad: f64,
    pub phase_shift_deg: f64,
    pub mzi_transmission: f64,
    pub extinction_ratio_db: f64,
}

/// Summary report of the traveling-wave modulator physics.
#[derive(Debug, Clone)]
pub struct EomPhysicsReport {
    pub v_pi_volts: f64,
    pub velocity_mismatch_delta_n: f64,
    pub f_3db_ghz: f64,
    pub s21_at_40ghz_db: f64,
    pub s21_at_70ghz_db: f64,
    pub s21_at_100ghz_db: f64,
    pub in_flight_switching_at_v_pi: InFlightPhaseResult,
}

impl TflnModulatorConfig {
    /// Generate complete modulator performance report.
    pub fn generate_report(&self) -> EomPhysicsReport {
        let f_3db = self.compute_3db_bandwidth_ghz();
        let (_, s21_40) = self.evaluate_s21_eo_response(40.0);
        let (_, s21_70) = self.evaluate_s21_eo_response(70.0);
        let (_, s21_100) = self.evaluate_s21_eo_response(100.0);
        let in_flight = self.simulate_in_flight_phase_shift(self.v_pi_volts());

        EomPhysicsReport {
            v_pi_volts: self.v_pi_volts(),
            velocity_mismatch_delta_n: self.velocity_mismatch(),
            f_3db_ghz: f_3db,
            s21_at_40ghz_db: s21_40,
            s21_at_70ghz_db: s21_70,
            s21_at_100ghz_db: s21_100,
            in_flight_switching_at_v_pi: in_flight,
        }
    }
}
