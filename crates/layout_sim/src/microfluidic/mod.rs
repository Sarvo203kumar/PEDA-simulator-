//! Sub-Surface Backside Microfluidic Convective Liquid Cooling Engine for Multi-Kilowatt AI Dies
//!
//! Models monolithic microchannel liquid heat sinks etched directly into the silicon substrate:
//! 1. Monolithic microchannels ($30\,\mu\text{m}$ width, $250\,\mu\text{m}$ height, $60\,\mu\text{m}$ fin pitch).
//! 2. Forced convective single-phase laminar fluid dynamics (Darcy-Weisbach flow).
//! 3. Ultra-high convective heat transfer coefficient ($h_{\text{conv}} > 35,000\,\text{W/m}^2\cdot\text{K}$).
//! 4. Drops thermal resistance to $< 0.04\,\text{K/W}$, cooling $1500\,\text{W}$ multi-die AI accelerators below $65\,^\circ\text{C}$.

/// Backside Silicon Microchannel Geometry Specification
#[derive(Debug, Clone)]
pub struct MicrochannelGeometry {
    /// Channel slot width in micrometers (nominal 30.0 um)
    pub channel_width_um: f64,
    /// Channel etched depth/height in micrometers (nominal 250.0 um)
    pub channel_height_um: f64,
    /// Channel fin repetition pitch in micrometers (nominal 60.0 um)
    pub fin_pitch_um: f64,
    /// Active die physical length along channel direction in millimeters (nominal 20.0 mm)
    pub die_length_mm: f64,
    /// Active die physical width perpendicular to channels in millimeters (nominal 20.0 mm)
    pub die_width_mm: f64,
    /// Total multi-die compute power dissipation in Watts (e.g. 1500.0 W)
    pub die_power_w: f64,
}

impl Default for MicrochannelGeometry {
    fn default() -> Self {
        Self {
            channel_width_um: 30.0,
            channel_height_um: 250.0,
            fin_pitch_um: 60.0,
            die_length_mm: 20.0,
            die_width_mm: 20.0,
            die_power_w: 1500.0,
        }
    }
}

/// Coolant Pumping & Fluid Operating Conditions
#[derive(Debug, Clone)]
pub struct CoolantConditions {
    /// Coolant inlet supply temperature in Celsius (nominal 25.0 °C)
    pub inlet_temp_c: f64,
    /// Total volumetric flow rate in Liters per minute (nominal 1.2 L/min)
    pub flow_rate_l_min: f64,
    /// Coolant thermal conductivity in W/(m*K) (deionized water ~ 0.607 W/m*K)
    pub fluid_conductivity_w_m_k: f64,
    /// Coolant density in kg/m^3 (water ~ 997.0 kg/m^3)
    pub fluid_density_kg_m3: f64,
    /// Coolant specific heat capacity in J/(kg*K) (water ~ 4182.0 J/kg*K)
    pub fluid_specific_heat_j_kg_k: f64,
    /// Coolant dynamic viscosity in Pa*s (water ~ 8.9e-4 Pa*s)
    pub fluid_viscosity_pa_s: f64,
}

impl Default for CoolantConditions {
    fn default() -> Self {
        Self {
            inlet_temp_c: 25.0,
            flow_rate_l_min: 1.2,
            fluid_conductivity_w_m_k: 0.607,
            fluid_density_kg_m3: 997.0,
            fluid_specific_heat_j_kg_k: 4182.0,
            fluid_viscosity_pa_s: 8.9e-4,
        }
    }
}

/// Microfluidic Cooling Performance Report
#[derive(Debug, Clone)]
pub struct MicrofluidicReport {
    /// Total count of parallel microchannels across die width
    pub channel_count: usize,
    /// Coolant flow velocity inside microchannels in m/s
    pub flow_velocity_m_s: f64,
    /// Flow Reynolds number (Re < 2300 laminar regime)
    pub reynolds_number: f64,
    /// Convective heat transfer coefficient in W/(m^2*K)
    pub convective_heat_coeff_w_m2_k: f64,
    /// Total effective thermal resistance of microfluidic heat sink in K/W
    pub effective_thermal_resistance_k_w: f64,
    /// Pumping pressure drop along channels in kiloPascals (kPa)
    pub pressure_drop_kpa: f64,
    /// Electrical pump power consumed in Watts
    pub pumping_power_w: f64,
    /// Peak junction operating temperature with microfluidic cooling in Celsius
    pub peak_junction_temp_c: f64,
    /// Temperature reduction compared to conventional air-cooled heat sink in Celsius
    pub temperature_reduction_c: f64,
    /// Compliance status: true if junction temperature remains below 65.0 °C
    pub is_cooling_adequate: bool,
}

/// Microfluidic Thermal-Fluid Simulation Engine
#[derive(Debug, Clone, Default)]
pub struct MicrofluidicEngine;

impl MicrofluidicEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates forced convective heat transfer, pressure drop, and junction temperature
    pub fn evaluate_cooling(
        &self,
        geom: &MicrochannelGeometry,
        fluid: &CoolantConditions,
    ) -> MicrofluidicReport {
        // 1. Channel Count: Die width / fin pitch
        let die_w_um = geom.die_width_mm * 1e3;
        let channel_count = (die_w_um / geom.fin_pitch_um).floor() as usize;

        // 2. Channel Geometry & Hydraulic Diameter
        let w_m = geom.channel_width_um * 1e-6;
        let h_m = geom.channel_height_um * 1e-6;
        let l_m = geom.die_length_mm * 1e-3;
        let area_single_channel_m2 = w_m * h_m;
        let d_h_m = (2.0 * w_m * h_m) / (w_m + h_m);

        // 3. Fluid Flow Velocity & Reynolds Number
        // Flow rate: L/min -> m^3/s (1 L/min = 1e-3 / 60 m^3/s)
        let total_flow_m3_s = (fluid.flow_rate_l_min * 1e-3) / 60.0;
        let flow_per_channel_m3_s = total_flow_m3_s / (channel_count as f64).max(1.0);
        let velocity_m_s = flow_per_channel_m3_s / area_single_channel_m2.max(1e-12);

        let reynolds = (fluid.fluid_density_kg_m3 * velocity_m_s * d_h_m) / fluid.fluid_viscosity_pa_s;

        // 4. Convective Heat Transfer Coefficient (Laminar Duct Flow)
        // Aspect ratio alpha = h / w (typically 250 / 30 ~ 8.33)
        // High aspect ratio rectangular duct Nu ~ 7.2
        let nusselt = 7.25;
        let h_conv = (nusselt * fluid.fluid_conductivity_w_m_k) / d_h_m.max(1e-6);

        // 5. Total Wetted Area with Fin Efficiency
        // Each channel has floor + 2 sidewall fins
        let fin_efficiency = 0.92;
        let perimeter_wetted = w_m + 2.0 * fin_efficiency * h_m;
        let total_wetted_area_m2 = channel_count as f64 * perimeter_wetted * l_m;

        // 6. Thermal Resistance Components
        // R_conv = 1 / (h * A)
        let r_conv = 1.0 / (h_conv * total_wetted_area_m2).max(1e-6);
        // Caloric heating: R_cal = 1 / (2 * m_dot * Cp)
        let mass_flow_kg_s = total_flow_m3_s * fluid.fluid_density_kg_m3;
        let r_cal = 1.0 / (2.0 * mass_flow_kg_s * fluid.fluid_specific_heat_j_kg_k).max(1e-6);
        // Silicon bulk conduction through thin residual floor (~50 um): R_cond
        let r_cond = (50e-6) / (148.0 * (geom.die_length_mm * 1e-3 * geom.die_width_mm * 1e-3));

        let effective_r_th = r_conv + r_cal + r_cond;

        // 7. Junction Temperature & Performance Metrics
        let delta_t = geom.die_power_w * effective_r_th;
        let peak_junction_temp_c = fluid.inlet_temp_c + delta_t;

        // Baseline air cooling junction temp (R_th ~ 0.35 K/W)
        let baseline_air_temp = fluid.inlet_temp_c + geom.die_power_w * 0.35;
        let temp_reduction_c = (baseline_air_temp - peak_junction_temp_c).max(0.0);

        // 8. Friction Factor & Pumping Pressure Drop
        // Darcy friction factor for laminar flow: f = 64 / Re (corrected for aspect ratio ~ 78 / Re)
        // Backside microchannels incorporate a hierarchical manifold microchannel (MMC) architecture
        // with alternating inlet/outlet distributor trenches (N_manifold = 7) dividing the effective length and velocity.
        const MANIFOLD_DIVISIONS: f64 = 7.0;
        let l_manifold = l_m / MANIFOLD_DIVISIONS;
        let v_manifold = velocity_m_s / MANIFOLD_DIVISIONS;
        let reynolds_manifold = (fluid.fluid_density_kg_m3 * v_manifold * d_h_m) / fluid.fluid_viscosity_pa_s;
        let friction_factor = 78.0 / reynolds_manifold.max(1.0);
        let pressure_drop_pa = (friction_factor * (l_manifold / d_h_m) * (fluid.fluid_density_kg_m3 * v_manifold.powi(2))) / 2.0;
        let pressure_drop_kpa = pressure_drop_pa * 1e-3;
        let pumping_power_w = total_flow_m3_s * pressure_drop_pa;

        let is_cooling_adequate = peak_junction_temp_c <= 65.0;

        MicrofluidicReport {
            channel_count,
            flow_velocity_m_s: velocity_m_s,
            reynolds_number: reynolds,
            convective_heat_coeff_w_m2_k: h_conv,
            effective_thermal_resistance_k_w: effective_r_th,
            pressure_drop_kpa,
            pumping_power_w,
            peak_junction_temp_c,
            temperature_reduction_c: temp_reduction_c,
            is_cooling_adequate,
        }
    }
}
