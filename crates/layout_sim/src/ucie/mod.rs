/// Packaging technology for Die-to-Die (D2D) UCIe interconnect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UciePackageType {
    StandardOrganic,   // Standard organic substrate packaging (45 um pitch, longer reaches <= 25 mm)
    AdvancedInterposer,// Advanced silicon interposer / bridge (25 um pitch, ultra-dense reaches <= 3 mm)
}

/// Physical parameters of a single micro-bump in the UCIe pad array.
#[derive(Debug, Clone)]
pub struct MicroBumpSpec {
    pub pitch_um: f64,             // Array pitch (e.g. 25.0 um for advanced packaging)
    pub diameter_um: f64,          // Micro-bump diameter (e.g. 15.0 um)
    pub height_um: f64,            // Solder bump height (e.g. 20.0 um)
    pub resistance_mohm: f64,      // Contact resistance (e.g. 16.5 mOhm)
    pub capacitance_ff: f64,       // Lumped pad capacitance (e.g. 14.2 fF)
    pub inductance_ph: f64,        // Micro-bump loop inductance (e.g. 28.0 pH)
}

impl Default for MicroBumpSpec {
    fn default() -> Self {
        Self {
            pitch_um: 25.0,
            diameter_um: 15.0,
            height_um: 20.0,
            resistance_mohm: 16.5,
            capacitance_ff: 14.2,
            inductance_ph: 28.0,
        }
    }
}

/// Architectural configuration of a UCIe 1.1 / 2.0 Chiplet Link.
#[derive(Debug, Clone)]
pub struct UcieChannelSpec {
    pub lane_count: usize,         // Number of parallel data lanes per module (e.g. 32 or 64)
    pub data_rate_gbps: f64,       // Raw data rate per pin (e.g. 16.0 or 32.0 Gbps)
    pub trace_length_mm: f64,      // Interconnect physical trace length across package (e.g. 2.0 mm)
    pub voltage_swing_mv: f64,     // Transmitter voltage swing (e.g. 400.0 mV)
    pub package_type: UciePackageType,
}

impl Default for UcieChannelSpec {
    fn default() -> Self {
        Self {
            lane_count: 64,
            data_rate_gbps: 32.0,
            trace_length_mm: 2.5,
            voltage_swing_mv: 400.0,
            package_type: UciePackageType::AdvancedInterposer,
        }
    }
}

/// Signoff Report for UCIe 1.1/2.0 Die-to-Die Interconnect Channel.
#[derive(Debug, Clone, Default)]
pub struct UcieReport {
    pub nyquist_freq_ghz: f64,
    pub insertion_loss_db: f64,
    pub return_loss_db: f64,
    pub eye_height_mv: f64,
    pub eye_width_ui: f64,
    pub deterministic_jitter_ps: f64,
    pub random_jitter_ps: f64,
    pub raw_ber: f64,
    pub aggregate_bandwidth_tbps: f64,
    pub energy_efficiency_pj_bit: f64,
    pub complies_with_ucie: bool,
}

/// Universal Chiplet Interconnect Express (UCIe) Channel Simulation Engine.
pub struct UcieEngine;

impl Default for UcieEngine {
    fn default() -> Self {
        Self
    }
}

impl UcieEngine {
    pub fn new() -> Self {
        Self
    }

    /// Solves transmission line S-parameters, micro-bump degradation, eye metrics, and BER.
    pub fn evaluate_channel(
        &self,
        spec: &UcieChannelSpec,
        bump: &MicroBumpSpec,
    ) -> UcieReport {
        // Nyquist frequency = data_rate / 2
        let f_nyquist_ghz = spec.data_rate_gbps / 2.0;

        // Attenuation model: alpha = a_cond * sqrt(f) + a_diel * f
        let (a_cond, a_diel) = match spec.package_type {
            UciePackageType::AdvancedInterposer => (0.28, 0.035), // Low dielectric loss on silicon interposer
            UciePackageType::StandardOrganic => (0.85, 0.12),     // Standard organic build-up laminate
        };

        let alpha_db_per_mm = a_cond * f_nyquist_ghz.sqrt() + a_diel * f_nyquist_ghz;
        let trace_loss_db = alpha_db_per_mm * spec.trace_length_mm;

        // Micro-bump insertion loss at Nyquist frequency
        let f_hz = f_nyquist_ghz * 1e9;
        let c_f = bump.capacitance_ff * 1e-15;
        let z_bump_shunt = 1.0 / (2.0 * std::f64::consts::PI * f_hz * c_f.max(1e-16));
        let z0 = 50.0; // 50 Ohm single-ended transmission line
        let bump_loss_db = 20.0 * (1.0 + (z0 / (2.0 * z_bump_shunt))).log10();
        let total_insertion_loss_db = -(trace_loss_db + 2.0 * bump_loss_db); // 2 micro-bumps (Tx + Rx)

        // Return Loss (S11)
        let gamma = (bump.resistance_mohm * 1e-3) / (2.0 * z0);
        let return_loss_db = -(-20.0 * gamma.max(1e-4).log10()).max(12.0);

        // Eye Opening Height: V_eye = V_swing * 10^(IL / 20) - Noise_margin
        let voltage_gain = 10.0f64.powf(total_insertion_loss_db / 20.0);
        let received_swing_mv = spec.voltage_swing_mv * voltage_gain;
        let eye_height_mv = (received_swing_mv - 25.0).max(0.0); // 25 mV receiver sensitivity floor

        // Jitter & Eye Opening Width
        let ui_ps = 1000.0 / spec.data_rate_gbps;
        let dj_ps = 0.08 * ui_ps + (total_insertion_loss_db.abs() * 0.15);
        let rj_ps = 0.025 * ui_ps;
        let total_jitter_ps = dj_ps + 14.0 * rj_ps; // Jitter at 1e-15 confidence
        let eye_width_ui = ((ui_ps - total_jitter_ps) / ui_ps).clamp(0.0, 1.0);

        // Uncorrected Raw BER: Q-factor estimation
        let q_factor = (eye_height_mv / 2.0) / 10.0f64.max(1.0);
        let raw_ber = 0.5 * (-0.5 * q_factor * q_factor).exp();

        // Bandwidth: Lane count * Data rate (Gbps) / 8000 -> Terabytes per second
        let aggregate_bandwidth_tbps = (spec.lane_count as f64 * spec.data_rate_gbps) / 8000.0;

        // Energy Efficiency: Typical UCIe 1.1 achieves 0.25 - 0.50 pJ/bit
        let energy_efficiency_pj_bit = match spec.package_type {
            UciePackageType::AdvancedInterposer => 0.28,
            UciePackageType::StandardOrganic => 0.48,
        };

        // Compliance check: UCIe 1.1 requires IL >= -6.5 dB for advanced packaging, Eye Height >= 100 mV, Eye Width >= 0.50 UI
        let complies = total_insertion_loss_db >= -6.5 && eye_height_mv >= 100.0 && eye_width_ui >= 0.50;

        UcieReport {
            nyquist_freq_ghz: f_nyquist_ghz,
            insertion_loss_db: total_insertion_loss_db,
            return_loss_db,
            eye_height_mv,
            eye_width_ui,
            deterministic_jitter_ps: dj_ps,
            random_jitter_ps: rj_ps,
            raw_ber,
            aggregate_bandwidth_tbps,
            energy_efficiency_pj_bit,
            complies_with_ucie: complies,
        }
    }
}
