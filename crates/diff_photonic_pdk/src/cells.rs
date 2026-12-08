//! Parameterized Standard Cells for Photonic Foundries.
//!
//! Provides geometric layout generation, GDSII polygon construction,
//! and optical/electrical pin definitions for:
//! - Silicon Strip Waveguides (`StripWaveguideCell`)
//! - 50:50 Directional Couplers (`DirectionalCoupler5050Cell`)
//! - Thermo-Optic Phase Shifters with Metal Pads (`ThermalPhaseShifterCell`)
//! - Fiber Grating Couplers (`GratingCouplerCell`)
//! - Clements Balanced 2-Mode MZI Cell (`MziClementsCell`)

use crate::gds_stream::GdsStreamWriter;
use crate::pdk_spec::{LayerPurpose, PhotonicPdk};
use diff_photonic_layout::PlacedCell;

/// Parameterized straight optical strip waveguide.
pub struct StripWaveguideCell {
    pub length_um: f64,
    pub width_um: f64,
}

impl StripWaveguideCell {
    pub fn new(length_um: f64, width_um: f64) -> Self {
        Self { length_um, width_um }
    }

    pub fn draw(&self, gds: &mut GdsStreamWriter, pdk: &PhotonicPdk, origin_x: f64, origin_y: f64) {
        let (layer, dt) = pdk.get_layer(LayerPurpose::WaveguideCore).unwrap_or((1, 0));
        let half_w = self.width_um / 2.0;
        gds.add_box(
            layer,
            dt,
            origin_x,
            origin_y - half_w,
            origin_x + self.length_um,
            origin_y + half_w,
        );
    }

    pub fn to_placed_cell(&self, id: &str, origin_x: f64, origin_y: f64) -> PlacedCell {
        let mut cell = PlacedCell::new(id, "Waveguide")
            .with_param("length_m", self.length_um * 1e-6)
            .with_param("width_m", self.width_um * 1e-6);

        // in0 at left, out0 at right
        cell.add_pin("in0", origin_x, origin_y, 180.0, self.width_um);
        cell.add_pin("out0", origin_x + self.length_um, origin_y, 0.0, self.width_um);
        cell
    }
}

/// Parameterized 50:50 Directional Coupler.
///
/// Features:
/// - Coupling region length $L_c = 18.5\,\mu\text{m}$, strip width $0.50\,\mu\text{m}$, gap $0.20\,\mu\text{m}$.
/// - Input/output S-bends expanding waveguide pitch from $0.70\,\mu\text{m}$ to $4.0\,\mu\text{m}$.
pub struct DirectionalCoupler5050Cell {
    pub coupling_length_um: f64,
    pub width_um: f64,
    pub gap_um: f64,
    pub fan_length_um: f64,
    pub port_pitch_um: f64,
}

impl Default for DirectionalCoupler5050Cell {
    fn default() -> Self {
        Self {
            coupling_length_um: 18.5,
            width_um: 0.50,
            gap_um: 0.20,
            fan_length_um: 20.0,
            port_pitch_um: 4.0,
        }
    }
}

impl DirectionalCoupler5050Cell {
    pub fn total_length_um(&self) -> f64 {
        self.coupling_length_um + 2.0 * self.fan_length_um
    }

    pub fn draw(&self, gds: &mut GdsStreamWriter, pdk: &PhotonicPdk, origin_x: f64, origin_y: f64) {
        let (layer, dt) = pdk.get_layer(LayerPurpose::WaveguideCore).unwrap_or((1, 0));
        let coupling_pitch = self.width_um + self.gap_um; // e.g. 0.70 um
        let half_w = self.width_um / 2.0;

        // 1. Straight coupling section
        let c_start_x = origin_x + self.fan_length_um;
        let c_end_x = c_start_x + self.coupling_length_um;
        let y_arm0 = origin_y + coupling_pitch / 2.0;
        let y_arm1 = origin_y - coupling_pitch / 2.0;

        gds.add_box(layer, dt, c_start_x, y_arm0 - half_w, c_end_x, y_arm0 + half_w);
        gds.add_box(layer, dt, c_start_x, y_arm1 - half_w, c_end_x, y_arm1 + half_w);

        // 2. Input fan-out S-bends
        let y_in0 = origin_y + self.port_pitch_um / 2.0;
        let y_in1 = origin_y - self.port_pitch_um / 2.0;

        let n_pts = 16;
        let mut path_in0 = Vec::with_capacity(n_pts + 1);
        let mut path_in1 = Vec::with_capacity(n_pts + 1);
        for i in 0..=n_pts {
            let u = i as f64 / n_pts as f64;
            let x = origin_x + u * self.fan_length_um;
            // Cosine S-bend profile
            let s = 0.5 * (1.0 - (std::f64::consts::PI * u).cos());
            let y0 = y_in0 + s * (y_arm0 - y_in0);
            let y1 = y_in1 + s * (y_arm1 - y_in1);
            path_in0.push((x, y0));
            path_in1.push((x, y1));
        }
        gds.add_path(layer, dt, self.width_um, &path_in0);
        gds.add_path(layer, dt, self.width_um, &path_in1);

        // 3. Output fan-out S-bends
        let x_out_end = c_end_x + self.fan_length_um;
        let y_out0 = origin_y + self.port_pitch_um / 2.0;
        let y_out1 = origin_y - self.port_pitch_um / 2.0;

        let mut path_out0 = Vec::with_capacity(n_pts + 1);
        let mut path_out1 = Vec::with_capacity(n_pts + 1);
        for i in 0..=n_pts {
            let u = i as f64 / n_pts as f64;
            let x = c_end_x + u * self.fan_length_um;
            let s = 0.5 * (1.0 - (std::f64::consts::PI * u).cos());
            let y0 = y_arm0 + s * (y_out0 - y_arm0);
            let y1 = y_arm1 + s * (y_out1 - y_arm1);
            path_out0.push((x, y0));
            path_out1.push((x, y1));
        }
        gds.add_path(layer, dt, self.width_um, &path_out0);
        gds.add_path(layer, dt, self.width_um, &path_out1);

        // 4. PinRec markers
        if let Some((pin_layer, pin_dt)) = pdk.get_layer(LayerPurpose::PinRec) {
            let pin_len = 0.5;
            gds.add_box(pin_layer, pin_dt, origin_x, y_in0 - half_w, origin_x + pin_len, y_in0 + half_w);
            gds.add_box(pin_layer, pin_dt, origin_x, y_in1 - half_w, origin_x + pin_len, y_in1 + half_w);
            gds.add_box(pin_layer, pin_dt, x_out_end - pin_len, y_out0 - half_w, x_out_end, y_out0 + half_w);
            gds.add_box(pin_layer, pin_dt, x_out_end - pin_len, y_out1 - half_w, x_out_end, y_out1 + half_w);
        }
    }

    pub fn to_placed_cell(&self, id: &str, origin_x: f64, origin_y: f64) -> PlacedCell {
        let mut cell = PlacedCell::new(id, "DirectionalCoupler")
            .with_param("coupling_length_m", self.coupling_length_um * 1e-6)
            .with_param("gap_m", self.gap_um * 1e-6);

        let y_in0 = origin_y + self.port_pitch_um / 2.0;
        let y_in1 = origin_y - self.port_pitch_um / 2.0;
        let x_out = origin_x + self.total_length_um();

        cell.add_pin("in0", origin_x, y_in0, 180.0, self.width_um);
        cell.add_pin("in1", origin_x, y_in1, 180.0, self.width_um);
        cell.add_pin("out0", x_out, y_in0, 0.0, self.width_um);
        cell.add_pin("out1", x_out, y_in1, 0.0, self.width_um);
        cell
    }
}

/// Parameterized Thermo-Optic Phase Shifter Cell with TiN Heater & Metal Pads.
pub struct ThermalPhaseShifterCell {
    pub length_um: f64,
    pub width_um: f64,
    pub heater_width_um: f64,
    pub pad_size_um: f64,
}

impl Default for ThermalPhaseShifterCell {
    fn default() -> Self {
        Self {
            length_um: 150.0,
            width_um: 0.50,
            heater_width_um: 2.50,
            pad_size_um: 80.0,
        }
    }
}

impl ThermalPhaseShifterCell {
    pub fn draw(&self, gds: &mut GdsStreamWriter, pdk: &PhotonicPdk, origin_x: f64, origin_y: f64) {
        // Waveguide Core
        let (wg_layer, wg_dt) = pdk.get_layer(LayerPurpose::WaveguideCore).unwrap_or((1, 0));
        let half_w = self.width_um / 2.0;
        gds.add_box(
            wg_layer,
            wg_dt,
            origin_x,
            origin_y - half_w,
            origin_x + self.length_um,
            origin_y + half_w,
        );

        // Heater Stripe
        if let Some((h_layer, h_dt)) = pdk.get_layer(LayerPurpose::HeaterDoped) {
            let h_margin = 5.0; // 5 um inset at ends
            let half_hw = self.heater_width_um / 2.0;
            gds.add_box(
                h_layer,
                h_dt,
                origin_x + h_margin,
                origin_y - half_hw,
                origin_x + self.length_um - h_margin,
                origin_y + half_hw,
            );
        }

        // Metal Contact Pads for Wirebonding
        if let Some((m_layer, m_dt)) = pdk.get_layer(LayerPurpose::MetalPad) {
            let _half_pad = self.pad_size_um / 2.0;
            let pad_y_offset = 60.0; // 60 um above waveguide
            // Pad 1 (Ground / Return)
            gds.add_box(
                m_layer,
                m_dt,
                origin_x + 10.0,
                origin_y + pad_y_offset,
                origin_x + 10.0 + self.pad_size_um,
                origin_y + pad_y_offset + self.pad_size_um,
            );
            // Pad 2 (Signal / Drive)
            gds.add_box(
                m_layer,
                m_dt,
                origin_x + self.length_um - 10.0 - self.pad_size_um,
                origin_y + pad_y_offset,
                origin_x + self.length_um - 10.0,
                origin_y + pad_y_offset + self.pad_size_um,
            );
        }
    }

    pub fn to_placed_cell(&self, id: &str, origin_x: f64, origin_y: f64) -> PlacedCell {
        let mut cell = PlacedCell::new(id, "ThermoOptic")
            .with_param("length_m", self.length_um * 1e-6)
            .with_param("resistance_ohm", 100.0);

        cell.add_pin("in0", origin_x, origin_y, 180.0, self.width_um);
        cell.add_pin("out0", origin_x + self.length_um, origin_y, 0.0, self.width_um);
        cell
    }
}

/// Clements Balanced 2-Mode MZI Cell.
///
/// Combines:
/// - Directional Coupler 1
/// - Arm 0 Phase Shifter (theta) & Arm 1 Reference
/// - Directional Coupler 2
/// - External Mode 0 Phase Shifter (phi)
pub struct MziClementsCell {
    pub coupler: DirectionalCoupler5050Cell,
    pub shifter: ThermalPhaseShifterCell,
}

impl Default for MziClementsCell {
    fn default() -> Self {
        Self {
            coupler: DirectionalCoupler5050Cell::default(),
            shifter: ThermalPhaseShifterCell::default(),
        }
    }
}

impl MziClementsCell {
    pub fn total_length_um(&self) -> f64 {
        // External phase shifter + Coupler 1 + Internal phase shifter + Coupler 2
        self.shifter.length_um + self.coupler.total_length_um() + self.shifter.length_um + self.coupler.total_length_um()
    }

    pub fn draw(&self, gds: &mut GdsStreamWriter, pdk: &PhotonicPdk, origin_x: f64, origin_y: f64) {
        let mut cur_x = origin_x;
        let y0 = origin_y + self.coupler.port_pitch_um / 2.0;
        let y1 = origin_y - self.coupler.port_pitch_um / 2.0;

        // 1. External Phase Shifter on Arm 0 (phi)
        self.shifter.draw(gds, pdk, cur_x, y0);
        // Passive reference waveguide on Arm 1
        StripWaveguideCell::new(self.shifter.length_um, self.coupler.width_um).draw(gds, pdk, cur_x, y1);
        cur_x += self.shifter.length_um;

        // 2. Coupler 1 (50:50)
        self.coupler.draw(gds, pdk, cur_x, origin_y);
        cur_x += self.coupler.total_length_um();

        // 3. Internal Phase Shifter on Arm 0 (theta)
        self.shifter.draw(gds, pdk, cur_x, y0);
        StripWaveguideCell::new(self.shifter.length_um, self.coupler.width_um).draw(gds, pdk, cur_x, y1);
        cur_x += self.shifter.length_um;

        // 4. Coupler 2 (50:50)
        self.coupler.draw(gds, pdk, cur_x, origin_y);
    }

    pub fn to_placed_cell(&self, id: &str, origin_x: f64, origin_y: f64) -> PlacedCell {
        let mut cell = PlacedCell::new(id, "MZI")
            .with_param("delta_length_m", 50.0e-6);

        let y0 = origin_y + self.coupler.port_pitch_um / 2.0;
        let y1 = origin_y - self.coupler.port_pitch_um / 2.0;
        let x_out = origin_x + self.total_length_um();

        cell.add_pin("in0", origin_x, y0, 180.0, self.coupler.width_um);
        cell.add_pin("in1", origin_x, y1, 180.0, self.coupler.width_um);
        cell.add_pin("out0", x_out, y0, 0.0, self.coupler.width_um);
        cell.add_pin("out1", x_out, y1, 0.0, self.coupler.width_um);
        cell
    }
}
