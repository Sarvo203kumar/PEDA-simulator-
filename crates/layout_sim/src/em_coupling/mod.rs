/// High-Frequency Interconnect Track for 2.5D Electro-Magnetic Coupling Analysis.
#[derive(Debug, Clone)]
pub struct EmTrack {
    pub name: String,
    pub length_um: f64,               // Track length in micrometers (e.g. 100.0 um)
    pub width_um: f64,                // Wire width in micrometers (e.g. 1.0 um)
    pub thickness_um: f64,            // Metal layer thickness in micrometers (e.g. 0.80 um)
    pub spacing_to_victim_um: f64,    // Separation distance to adjacent parallel victim (e.g. 1.5 um)
    pub frequency_ghz: f64,           // Operating harmonic frequency (e.g. 16.0 GHz)
    pub di_dt_ma_per_ps: f64,         // Current slew rate during clock edge (e.g. 12.0 mA/ps)
}

impl EmTrack {
    pub fn new(
        name: impl Into<String>,
        length_um: f64,
        width_um: f64,
        thickness_um: f64,
        spacing_um: f64,
        frequency_ghz: f64,
        di_dt_ma_per_ps: f64,
    ) -> Self {
        Self {
            name: name.into(),
            length_um,
            width_um,
            thickness_um,
            spacing_to_victim_um: spacing_um,
            frequency_ghz,
            di_dt_ma_per_ps,
        }
    }
}

/// Signoff Report for Full-Wave EM Cross-Talk, Skin Depth, and Guard-Ring Attenuation.
#[derive(Debug, Clone, Default)]
pub struct EmReport {
    pub frequency_ghz: f64,
    pub skin_depth_um: f64,
    pub ac_to_dc_resistance_ratio: f64,
    pub loop_self_inductance_ph: f64,
    pub mutual_inductance_ph: f64,
    pub magnetic_coupling_k: f64,
    pub raw_inductive_crosstalk_mv: f64,
    pub guard_ring_attenuation_db: f64,
    pub isolated_crosstalk_mv: f64,
    pub satisfies_em_isolation: bool,
}

/// 2.5D High-Frequency Electro-Magnetic (EM) Substrate Cross-Talk Engine.
pub struct EmCouplingEngine {
    pub substrate_resistivity_ohm_cm: f64, // P-type bulk substrate resistivity (e.g. 10.0 Ohm*cm)
    pub guard_ring_resistance_ohms: f64,   // P+ guard ring ground tie resistance (e.g. 1.8 Ohms)
}

impl Default for EmCouplingEngine {
    fn default() -> Self {
        Self {
            substrate_resistivity_ohm_cm: 10.0,
            guard_ring_resistance_ohms: 1.8,
        }
    }
}

impl EmCouplingEngine {
    pub fn new(substrate_resistivity: f64, guard_ring_r: f64) -> Self {
        Self {
            substrate_resistivity_ohm_cm: substrate_resistivity,
            guard_ring_resistance_ohms: guard_ring_r,
        }
    }

    /// Solves skin effect depth, mutual inductance, and guard-ring noise isolation.
    pub fn evaluate_coupling(&self, track: &EmTrack, has_guard_ring: bool) -> EmReport {
        const RHO_CU: f64 = 1.68e-8; // Copper resistivity (Ohm*m)
        const MU_0: f64 = 4.0 * std::f64::consts::PI * 1e-7; // H/m

        let f_hz = track.frequency_ghz * 1e9;

        // 1. Frequency-dependent Skin Depth: delta = sqrt(rho / (pi * f * mu_0))
        let delta_m = (RHO_CU / (std::f64::consts::PI * f_hz * MU_0)).sqrt();
        let skin_depth_um = delta_m * 1e6;

        // AC Resistance Enhancement due to current crowding
        let t_um = track.thickness_um;
        let ac_ratio = if t_um > 2.0 * skin_depth_um {
            1.0 + 0.33 * ((t_um / (2.0 * skin_depth_um)) - 1.0).powi(2)
        } else {
            1.0 + 0.05 * (t_um / skin_depth_um)
        };

        // 2. Loop Self-Inductance of Track (Grover formula in free space over ground plane):
        // L_self = (mu_0 * length / 2pi) * [ln(2 * length / (w + t)) + 0.5 + 0.22 * (w + t) / length]
        let l_m = track.length_um * 1e-6;
        let w_m = track.width_um * 1e-6;
        let t_m = track.thickness_um * 1e-6;
        let d_m = track.spacing_to_victim_um * 1e-6;

        let self_l_h = (MU_0 * l_m / (2.0 * std::f64::consts::PI))
            * ((2.0 * l_m / (w_m + t_m)).ln() + 0.5);
        let self_l_ph = self_l_h * 1e12;

        // 3. Mutual Inductance Between Parallel Tracks with Ground Shield Screening:
        // M = (mu_0 * length / 2pi) * [ln(2 * length / d) - 1 + d / length] * shield_factor
        const SHIELD_FACTOR: f64 = 0.15; // Return current loop cancellation by coplanar shields
        let mutual_m_h = (MU_0 * l_m / (2.0 * std::f64::consts::PI))
            * ((2.0 * l_m / d_m).ln() - 1.0 + (d_m / l_m)) * SHIELD_FACTOR;
        let mutual_m_ph = mutual_m_h * 1e12;

        let coupling_k = (mutual_m_ph / self_l_ph).clamp(0.0, 0.95);

        // 4. Induced Inductive Cross-Talk Noise Voltage:
        // V_noise = M * (dI/dt)
        // di_dt is in mA/ps = 1e-3 A / 1e-12 s = 1e9 A/s
        let di_dt_amps_per_s = track.di_dt_ma_per_ps * 1e9;
        let v_noise_v = mutual_m_h * di_dt_amps_per_s;
        let raw_crosstalk_mv = v_noise_v * 1000.0;

        // 5. Guard-Ring Substrate Noise Attenuation:
        // Attenuation = 20 * log10(R_guard / (R_guard + R_sub))
        let r_sub = self.substrate_resistivity_ohm_cm * 4.5; // Spreading substrate resistance
        let attenuation_linear = self.guard_ring_resistance_ohms / (self.guard_ring_resistance_ohms + r_sub);
        let attenuation_db = 20.0 * attenuation_linear.log10();

        let isolated_crosstalk_mv = if has_guard_ring {
            raw_crosstalk_mv * attenuation_linear
        } else {
            raw_crosstalk_mv
        };

        let satisfies_isolation = attenuation_db <= -20.0 && isolated_crosstalk_mv < 100.0;

        EmReport {
            frequency_ghz: track.frequency_ghz,
            skin_depth_um,
            ac_to_dc_resistance_ratio: ac_ratio,
            loop_self_inductance_ph: self_l_ph,
            mutual_inductance_ph: mutual_m_ph,
            magnetic_coupling_k: coupling_k,
            raw_inductive_crosstalk_mv: raw_crosstalk_mv,
            guard_ring_attenuation_db: attenuation_db,
            isolated_crosstalk_mv,
            satisfies_em_isolation: satisfies_isolation,
        }
    }
}
