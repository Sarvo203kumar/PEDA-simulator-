/// Geometric dimensions of a Gate-All-Around (GAAFET / Nanosheet) transistor stack.
#[derive(Debug, Clone)]
pub struct NanosheetGeometry {
    pub sheet_count: usize,            // Number of vertically stacked nanosheets (e.g. 3)
    pub sheet_width_nm: f64,           // Width of each horizontal sheet ribbon (e.g. 30.0 nm)
    pub sheet_thickness_nm: f64,       // Physical thickness of each sheet ribbon (e.g. 5.0 nm)
    pub sheet_pitch_nm: f64,           // Vertical center-to-center pitch (e.g. 12.0 nm)
    pub gate_length_nm: f64,           // Gate length L_g (e.g. 12.0 nm)
    pub eot_nm: f64,                   // Equivalent Oxide Thickness EOT (e.g. 0.80 nm)
    pub inner_spacer_length_nm: f64,   // Inner spacer length L_sp (e.g. 4.0 nm)
    pub inner_spacer_dielectric_k: f64,// Inner spacer dielectric constant (e.g. 4.4 for SiBCN)
}

impl Default for NanosheetGeometry {
    fn default() -> Self {
        Self {
            sheet_count: 3,
            sheet_width_nm: 30.0,
            sheet_thickness_nm: 5.0,
            sheet_pitch_nm: 12.0,
            gate_length_nm: 12.0,
            eot_nm: 0.80,
            inner_spacer_length_nm: 4.0,
            inner_spacer_dielectric_k: 4.4,
        }
    }
}

/// A GAAFET NanoSheet Transistor Instance.
#[derive(Debug, Clone)]
pub struct GaafetDevice {
    pub name: String,
    pub geometry: NanosheetGeometry,
    pub is_p_type: bool,
    pub nominal_vth_v: f64,            // Unconfined flatband threshold voltage (e.g. 0.22 V)
    pub supply_voltage_v: f64,         // V_dd (e.g. 0.75 V)
}

impl GaafetDevice {
    pub fn new(name: impl Into<String>, is_p_type: bool, geometry: NanosheetGeometry) -> Self {
        Self {
            name: name.into(),
            geometry,
            is_p_type,
            nominal_vth_v: if is_p_type { -0.22 } else { 0.22 },
            supply_voltage_v: 0.75,
        }
    }
}

/// Quantum and Electrical Extraction Report for a GAAFET Device.
#[derive(Debug, Clone, Default)]
pub struct GaafetReport {
    pub effective_width_nm: f64,
    pub quantum_confinement_d_eg_ev: f64,
    pub quantum_vth_shift_mv: f64,
    pub total_vth_v: f64,
    pub inner_spacer_cap_ff: f64,
    pub drive_current_on_ma: f64,
    pub subthreshold_swing_mv_per_dec: f64,
    pub transconductance_ms: f64,
}

/// Sub-3nm Gate-All-Around (GAAFET) Quantum Confinement & Device Modeling Engine.
pub struct GaafetEngine;

impl Default for GaafetEngine {
    fn default() -> Self {
        Self
    }
}

impl GaafetEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates GAAFET nanosheet 4-sided gate wrap, quantum confinement energy shift, and drive current.
    pub fn evaluate_device(&self, dev: &GaafetDevice) -> GaafetReport {
        let g = &dev.geometry;
        let n = g.sheet_count as f64;

        // 1. Effective Channel Width: W_eff = N * (2 * W_ns + 2 * T_ns)
        let per_sheet_perimeter = 2.0 * g.sheet_width_nm + 2.0 * g.sheet_thickness_nm;
        let w_eff_nm = n * per_sheet_perimeter;

        // 2. 1D Quantum Confinement in Ultra-Thin Nanosheet:
        // Delta E_g = (hbar^2 * pi^2) / (2 * m_eff * T_ns^2)
        const HBAR: f64 = 1.054571817e-34; // J*s
        const Q: f64 = 1.602176634e-19;    // Coulombs
        const M0: f64 = 9.10938370e-31;    // kg
        let m_eff = if dev.is_p_type { 0.29 * M0 } else { 0.19 * M0 }; // Effective mass
        let t_m = g.sheet_thickness_nm * 1e-9;

        let delta_eg_joules = (HBAR * HBAR * std::f64::consts::PI * std::f64::consts::PI) / (2.0 * m_eff * t_m * t_m);
        let delta_eg_ev = delta_eg_joules / Q;

        // Threshold voltage shift: Delta V_th = Delta E_g / (2 * q)
        let delta_vth_v = delta_eg_ev / 2.0;
        let delta_vth_mv = delta_vth_v * 1000.0;
        let total_vth = if dev.is_p_type {
            dev.nominal_vth_v - delta_vth_v
        } else {
            dev.nominal_vth_v + delta_vth_v
        };

        // 3. Inner Spacer Parasitic Capacitance:
        // C_spacer = N * eps_spacer * (W_ns * T_ns) / L_spacer
        const EPS_0: f64 = 8.8541878e-12; // F/m
        let eps_sp = g.inner_spacer_dielectric_k * EPS_0;
        let area_sp_m2 = (g.sheet_width_nm * 1e-9) * (g.sheet_thickness_nm * 1e-9);
        let l_sp_m = g.inner_spacer_length_nm * 1e-9;
        let c_spacer_per_sheet_f = eps_sp * area_sp_m2 / l_sp_m.max(1e-10);
        let inner_spacer_cap_ff = (n * c_spacer_per_sheet_f * 2.0) * 1e15; // 2 spacers (Source & Drain)

        // 4. Quasi-Ballistic Drive Current Saturation:
        // I_on = W_eff * C_ox * v_inj * (V_dd - |V_th|)
        const EPS_SIO2: f64 = 3.9 * EPS_0;
        let c_ox_f_per_m2 = EPS_SIO2 / (g.eot_nm * 1e-9);
        let v_inj = 1.35e5; // 1.35e7 cm/s ballistic injection velocity
        let v_overdrive = (dev.supply_voltage_v - total_vth.abs()).max(0.0);
        let w_eff_m = w_eff_nm * 1e-9;
        let i_on_amps = w_eff_m * c_ox_f_per_m2 * v_inj * v_overdrive;
        let drive_current_ma = i_on_amps * 1000.0;

        // 5. Gate-All-Around Subthreshold Swing: Near-ideal ~64 mV/dec due to 4-sided electrostatic control
        let ss_mv_dec = 60.0 * (1.0 + (g.eot_nm / (g.sheet_thickness_nm * 2.0)));
        let gm_ms = (w_eff_m * c_ox_f_per_m2 * v_inj) * 1000.0;

        GaafetReport {
            effective_width_nm: w_eff_nm,
            quantum_confinement_d_eg_ev: delta_eg_ev,
            quantum_vth_shift_mv: delta_vth_mv,
            total_vth_v: total_vth,
            inner_spacer_cap_ff,
            drive_current_on_ma: drive_current_ma,
            subthreshold_swing_mv_per_dec: ss_mv_dec,
            transconductance_ms: gm_ms,
        }
    }
}
