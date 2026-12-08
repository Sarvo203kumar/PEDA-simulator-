/// Physical Specification of a Through-Silicon Via (TSV).
#[derive(Debug, Clone)]
pub struct TsvSpec {
    pub diameter_um: f64,          // e.g. 5.0 um
    pub height_um: f64,            // e.g. 50.0 um substrate depth
    pub liner_thickness_nm: f64,   // e.g. 200.0 nm SiO2 dielectric isolation liner
    pub pitch_um: f64,             // e.g. 20.0 um array pitch
}

impl Default for TsvSpec {
    fn default() -> Self {
        Self {
            diameter_um: 5.0,
            height_um: 50.0,
            liner_thickness_nm: 200.0,
            pitch_um: 20.0,
        }
    }
}

/// Extracted Lumped Electrical & Thermal Parasitics of a TSV.
#[derive(Debug, Clone, Copy)]
pub struct TsvParasitics {
    pub resistance_mohm: f64,      // DC Resistance in milli-Ohms
    pub capacitance_ff: f64,       // Substrate capacitance in femto-Farads
    pub thermal_conductance_w_k: f64, // Thermal conductance in W/K
}

/// A Die Layer within a 3D-IC / 2.5D Heterogeneous Packaging Stack.
#[derive(Debug, Clone)]
pub struct DieLayer3D {
    pub name: String,
    pub thickness_um: f64,
    pub power_dissipation_w: f64,
    pub base_temperature_c: f64,
}

impl DieLayer3D {
    pub fn new(name: impl Into<String>, thickness_um: f64, power_w: f64) -> Self {
        Self {
            name: name.into(),
            thickness_um,
            power_dissipation_w: power_w,
            base_temperature_c: 25.0,
        }
    }
}

/// 3D-IC Multi-Die Heterogeneous Packaging & TSV Engine.
pub struct MultiDiePackage {
    pub tsv_spec: TsvSpec,
    pub dies: Vec<DieLayer3D>,
    pub tsv_count: usize,
    pub underfill_thermal_conductivity_w_mk: f64, // e.g. 0.8 W/(m*K)
    pub heatsink_thermal_resistance_c_w: f64,     // e.g. 0.25 °C/W
}

impl Default for MultiDiePackage {
    fn default() -> Self {
        Self {
            tsv_spec: TsvSpec::default(),
            dies: Vec::new(),
            tsv_count: 512, // 512 high-density TSVs between interposer and compute die
            underfill_thermal_conductivity_w_mk: 0.85,
            heatsink_thermal_resistance_c_w: 0.35,
        }
    }
}

impl MultiDiePackage {
    pub fn new(tsv_spec: TsvSpec, tsv_count: usize) -> Self {
        Self {
            tsv_spec,
            tsv_count,
            ..Default::default()
        }
    }

    pub fn add_die(&mut self, die: DieLayer3D) {
        self.dies.push(die);
    }

    /// Computes electrical parasitics (R_tsv, C_tsv) and thermal conductance per TSV.
    pub fn extract_tsv_parasitics(&self) -> TsvParasitics {
        const RHO_CU: f64 = 1.68e-8; // Copper resistivity (Ohm*m)
        const EPS_0: f64 = 8.8541878e-12; // F/m
        const EPS_OX: f64 = 3.9 * EPS_0; // SiO2 permittivity
        const K_CU: f64 = 385.0; // Copper thermal conductivity W/(m*K)

        let d_m = self.tsv_spec.diameter_um * 1e-6;
        let h_m = self.tsv_spec.height_um * 1e-6;
        let t_liner_m = self.tsv_spec.liner_thickness_nm * 1e-9;

        let radius_m = d_m / 2.0;
        let area_m2 = std::f64::consts::PI * radius_m * radius_m;

        // DC Resistance: R = rho * (h / Area)
        let r_ohms = RHO_CU * (h_m / area_m2);
        let r_mohm = r_ohms * 1e3;

        // Cylindrical Capacitance: C = 2 * pi * eps_ox * h / ln(r_out / r_in)
        let r_out = radius_m + t_liner_m;
        let c_farads = (2.0 * std::f64::consts::PI * EPS_OX * h_m) / (r_out / radius_m).ln();
        let c_ff = c_farads * 1e15;

        // Thermal Conductance: G_th = k * Area / h
        let g_th = K_CU * area_m2 / h_m;

        TsvParasitics {
            resistance_mohm: r_mohm,
            capacitance_ff: c_ff,
            thermal_conductance_w_k: g_th,
        }
    }

    /// Solves 1D vertical thermal network across stacked dies and interposer.
    /// Computes junction temperatures: T_j = T_ambient + sum(P_i * R_th_i).
    pub fn solve_thermal_stack(&mut self, ambient_temp_c: f64) -> Vec<f64> {
        let n = self.dies.len();
        if n == 0 {
            return Vec::new();
        }

        let tsv_parasitics = self.extract_tsv_parasitics();
        // Total TSV array vertical thermal conductance in W/K
        let tsv_total_g_th = tsv_parasitics.thermal_conductance_w_k * (self.tsv_count as f64);
        let tsv_thermal_resistance = 1.0 / tsv_total_g_th.max(1e-4);

        let mut temperatures = vec![ambient_temp_c; n];
        let accumulated_thermal_resistance = self.heatsink_thermal_resistance_c_w;

        // Total power dissipated in stack
        let total_power: f64 = self.dies.iter().map(|d| d.power_dissipation_w).sum();

        // Base package junction temperature
        let base_temp = ambient_temp_c + total_power * accumulated_thermal_resistance;

        // Upward propagation through die stack
        let mut curr_t = base_temp;
        for i in 0..n {
            // Thermal resistance of current die substrate + interface to next die
            let r_die = (self.dies[i].thickness_um * 1e-6) / (148.0 * 1e-4); // ~1 cm^2 die area
            let r_interface = if i > 0 { tsv_thermal_resistance } else { 0.05 };

            curr_t += self.dies[i].power_dissipation_w * (r_die + r_interface);
            self.dies[i].base_temperature_c = curr_t;
            temperatures[i] = curr_t;
        }

        temperatures
    }
}
