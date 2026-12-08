//! Native Pure-Rust GDSII Binary Stream Generator for Silicon Photonic Chips.

use std::fs::File;
use std::io::{BufWriter, Write};
use crate::circuit::PhotonicCircuit;
use crate::gates::PhotonicGate;

pub const LAYER_WG: u16 = 1;       // Silicon Strip Waveguide
pub const LAYER_HEATER: u16 = 2;   // TiN Thermo-optic Heater
pub const LAYER_VIA: u16 = 3;      // Contact Vias
pub const LAYER_METAL: u16 = 4;    // Metal Wirebonding Pads
pub const LAYER_GRATING: u16 = 5;  // Fiber Grating Couplers
pub const LAYER_TEXT: u16 = 10;    // Annotations

pub struct GdsWriter {
    writer: BufWriter<File>,
    scale: f64, // 1000 db units per um
}

impl GdsWriter {
    const HEADER: u16 = 0x0002;
    const BGNLIB: u16 = 0x0102;
    const LIBNAME: u16 = 0x0206;
    const UNITS: u16 = 0x0305;
    const ENDLIB: u16 = 0x0400;
    const BGNSTR: u16 = 0x0502;
    const STRNAME: u16 = 0x0606;
    const ENDSTR: u16 = 0x0700;
    const BOUNDARY: u16 = 0x0800;
    const PATH: u16 = 0x0900;
    const WIDTH: u16 = 0x0F03;
    const LAYER: u16 = 0x0D02;
    const DATATYPE: u16 = 0x0E02;
    const XY: u16 = 0x1003;
    const ENDEL: u16 = 0x1100;
    const TEXT: u16 = 0x0C00;
    const TEXTTYPE: u16 = 0x1602;
    const STRING: u16 = 0x1906;

    pub fn new(path: &str, lib_name: &str) -> std::io::Result<Self> {
        let file = File::create(path)?;
        let mut gds = Self {
            writer: BufWriter::new(file),
            scale: 1000.0, // 1 um = 1000 nm
        };
        gds.init_library(lib_name)?;
        Ok(gds)
    }

    fn write_record(&mut self, record_type: u16, data: &[u8]) -> std::io::Result<()> {
        let rec_len = (data.len() + 4) as u16;
        self.writer.write_all(&rec_len.to_be_bytes())?;
        self.writer.write_all(&record_type.to_be_bytes())?;
        self.writer.write_all(data)?;
        Ok(())
    }

    fn init_library(&mut self, lib_name: &str) -> std::io::Result<()> {
        // HEADER
        self.write_record(Self::HEADER, &7u16.to_be_bytes())?;
        // BGNLIB
        let now_bytes = [0u8; 24];
        self.write_record(Self::BGNLIB, &now_bytes)?;
        // LIBNAME
        let mut name_bytes = lib_name.as_bytes().to_vec();
        if name_bytes.len() % 2 != 0 {
            name_bytes.push(0);
        }
        self.write_record(Self::LIBNAME, &name_bytes)?;
        // UNITS
        let mut units_data = Vec::with_capacity(16);
        units_data.extend_from_slice(&(0.001f64).to_be_bytes()); // user unit in m (1e-6 / 1e-3)
        units_data.extend_from_slice(&(1e-9f64).to_be_bytes());  // db unit in m (1 nm)
        self.write_record(Self::UNITS, &units_data)?;
        Ok(())
    }

    pub fn start_structure(&mut self, struct_name: &str) -> std::io::Result<()> {
        let now_bytes = [0u8; 24];
        self.write_record(Self::BGNSTR, &now_bytes)?;
        let mut name_bytes = struct_name.as_bytes().to_vec();
        if name_bytes.len() % 2 != 0 {
            name_bytes.push(0);
        }
        self.write_record(Self::STRNAME, &name_bytes)?;
        Ok(())
    }

    pub fn end_structure(&mut self) -> std::io::Result<()> {
        self.write_record(Self::ENDSTR, &[])
    }

    pub fn add_box(&mut self, layer: u16, x1: f64, y1: f64, x2: f64, y2: f64) -> std::io::Result<()> {
        let pts = [(x1, y1), (x2, y1), (x2, y2), (x1, y2), (x1, y1)];
        self.add_polygon(layer, &pts)
    }

    pub fn add_polygon(&mut self, layer: u16, points: &[(f64, f64)]) -> std::io::Result<()> {
        self.write_record(Self::BOUNDARY, &[])?;
        self.write_record(Self::LAYER, &layer.to_be_bytes())?;
        self.write_record(Self::DATATYPE, &0u16.to_be_bytes())?;

        let mut xy_bytes = Vec::with_capacity(points.len() * 8);
        for &(x, y) in points {
            let xi = (x * self.scale).round() as i32;
            let yi = (y * self.scale).round() as i32;
            xy_bytes.extend_from_slice(&xi.to_be_bytes());
            xy_bytes.extend_from_slice(&yi.to_be_bytes());
        }
        self.write_record(Self::XY, &xy_bytes)?;
        self.write_record(Self::ENDEL, &[])?;
        Ok(())
    }

    pub fn add_path(&mut self, layer: u16, points: &[(f64, f64)], width: f64) -> std::io::Result<()> {
        self.write_record(Self::PATH, &[])?;
        self.write_record(Self::LAYER, &layer.to_be_bytes())?;
        self.write_record(Self::DATATYPE, &0u16.to_be_bytes())?;
        let width_db = (width * self.scale).round() as i32;
        self.write_record(Self::WIDTH, &width_db.to_be_bytes())?;

        let mut xy_bytes = Vec::with_capacity(points.len() * 8);
        for &(x, y) in points {
            let xi = (x * self.scale).round() as i32;
            let yi = (y * self.scale).round() as i32;
            xy_bytes.extend_from_slice(&xi.to_be_bytes());
            xy_bytes.extend_from_slice(&yi.to_be_bytes());
        }
        self.write_record(Self::XY, &xy_bytes)?;
        self.write_record(Self::ENDEL, &[])?;
        Ok(())
    }

    pub fn add_text(&mut self, layer: u16, text: &str, x: f64, y: f64) -> std::io::Result<()> {
        self.write_record(Self::TEXT, &[])?;
        self.write_record(Self::LAYER, &layer.to_be_bytes())?;
        self.write_record(Self::TEXTTYPE, &0u16.to_be_bytes())?;
        let xi = (x * self.scale).round() as i32;
        let yi = (y * self.scale).round() as i32;
        let mut xy_bytes = Vec::with_capacity(8);
        xy_bytes.extend_from_slice(&xi.to_be_bytes());
        xy_bytes.extend_from_slice(&yi.to_be_bytes());
        self.write_record(Self::XY, &xy_bytes)?;

        let mut text_bytes = text.as_bytes().to_vec();
        if text_bytes.len() % 2 != 0 {
            text_bytes.push(0);
        }
        self.write_record(Self::STRING, &text_bytes)?;
        self.write_record(Self::ENDEL, &[])?;
        Ok(())
    }

    pub fn finish(&mut self) -> std::io::Result<()> {
        self.write_record(Self::ENDLIB, &[])?;
        self.writer.flush()
    }
}

/// Compiles a PhotonicCircuit into a physical Silicon Photonic GDSII chip layout
pub fn compile_circuit_to_gds(circuit: &PhotonicCircuit, filename: &str) -> std::io::Result<usize> {
    let mut gds = GdsWriter::new(filename, "RUST_PHOTONIC_QPU")?;
    gds.start_structure("TOP_PHOTONIC_CHIP")?;

    let modes = circuit.modes;
    let wg_width = 0.5;    // 500 nm silicon strip waveguide
    let fiber_pitch = 127.0; // Standard 127 um fiber pitch
    let chip_pitch = 20.0;   // 20 um on-chip routing pitch

    let mut x_cursor = 0.0;

    // 1. Input Grating Couplers
    for m in 0..modes {
        let y = -(m as f64) * fiber_pitch;
        gds.add_box(LAYER_GRATING, x_cursor - 15.0, y - 5.0, x_cursor, y + 5.0)?;
        gds.add_text(LAYER_TEXT, &format!("OPT_IN_{}", m), x_cursor - 35.0, y - 2.0)?;
        gds.add_path(LAYER_WG, &[(x_cursor, y), (x_cursor + 50.0, y)], wg_width)?;
    }
    x_cursor += 50.0;

    // 2. S-Bends from Fiber Pitch to Chip Pitch
    let s_bend_len = 100.0;
    for m in 0..modes {
        let y_start = -(m as f64) * fiber_pitch;
        let y_end = -(m as f64) * chip_pitch;
        let steps = 20;
        let mut pts = Vec::with_capacity(steps + 1);
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            let x = x_cursor + t * s_bend_len;
            let interp = 3.0 * t * t - 2.0 * t * t * t;
            let y = y_start + (y_end - y_start) * interp;
            pts.push((x, y));
        }
        gds.add_path(LAYER_WG, &pts, wg_width)?;
    }
    x_cursor += s_bend_len;

    // 3. Components
    for gate in &circuit.gates {
        match gate {
            PhotonicGate::BeamSplitter5050 { mode_a, mode_b }
            | PhotonicGate::BeamSplitter { mode_a, mode_b, .. } => {
                let m1 = *mode_a.min(mode_b) as f64;
                let m2 = *mode_a.max(mode_b) as f64;
                let y1 = -m1 * chip_pitch;
                let y2 = -m2 * chip_pitch;
                let y_mid = (y1 + y2) / 2.0;

                let gap = 0.2; // 200 nm coupling gap
                let coupler_len = 15.0;
                let bend_len = 20.0;

                let y_c1 = y_mid + (wg_width / 2.0) + (gap / 2.0);
                let y_c2 = y_mid - (wg_width / 2.0) - (gap / 2.0);

                // Lead in
                gds.add_path(LAYER_WG, &[(x_cursor, y1), (x_cursor + 10.0, y1)], wg_width)?;
                gds.add_path(LAYER_WG, &[(x_cursor, y2), (x_cursor + 10.0, y2)], wg_width)?;
                x_cursor += 10.0;

                // Converge
                gds.add_path(LAYER_WG, &[(x_cursor, y1), (x_cursor + bend_len, y_c1)], wg_width)?;
                gds.add_path(LAYER_WG, &[(x_cursor, y2), (x_cursor + bend_len, y_c2)], wg_width)?;
                x_cursor += bend_len;

                // Coupler body
                gds.add_path(LAYER_WG, &[(x_cursor, y_c1), (x_cursor + coupler_len, y_c1)], wg_width)?;
                gds.add_path(LAYER_WG, &[(x_cursor, y_c2), (x_cursor + coupler_len, y_c2)], wg_width)?;
                x_cursor += coupler_len;

                // Diverge
                gds.add_path(LAYER_WG, &[(x_cursor, y_c1), (x_cursor + bend_len, y1)], wg_width)?;
                gds.add_path(LAYER_WG, &[(x_cursor, y_c2), (x_cursor + bend_len, y2)], wg_width)?;
                x_cursor += bend_len;
            }

            PhotonicGate::PhaseShift { mode, .. } => {
                let y = -(*mode as f64) * chip_pitch;
                let heater_len = 50.0;
                let heater_w = 2.0;

                gds.add_path(LAYER_WG, &[(x_cursor, y), (x_cursor + heater_len, y)], wg_width)?;
                gds.add_box(LAYER_HEATER, x_cursor, y - heater_w / 2.0, x_cursor + heater_len, y + heater_w / 2.0)?;

                // Vias & Metal contact pads
                let pad_y = y + 35.0;
                gds.add_box(LAYER_VIA, x_cursor + 5.0, y - 1.0, x_cursor + 9.0, y + 1.0)?;
                gds.add_box(LAYER_VIA, x_cursor + heater_len - 9.0, y - 1.0, x_cursor + heater_len - 5.0, y + 1.0)?;
                gds.add_box(LAYER_METAL, x_cursor, pad_y, x_cursor + 50.0, pad_y + 50.0)?;
                gds.add_text(LAYER_TEXT, &format!("HEATER_M{}", mode), x_cursor + 5.0, pad_y + 10.0)?;

                x_cursor += heater_len;
            }

            _ => {
                // Generic component block
                for m in 0..modes {
                    let y = -(m as f64) * chip_pitch;
                    gds.add_path(LAYER_WG, &[(x_cursor, y), (x_cursor + 30.0, y)], wg_width)?;
                }
                x_cursor += 30.0;
            }
        }
    }

    // 4. S-Bends to Output Fiber Pitch
    for m in 0..modes {
        let y_start = -(m as f64) * chip_pitch;
        let y_end = -(m as f64) * fiber_pitch;
        let steps = 20;
        let mut pts = Vec::with_capacity(steps + 1);
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            let x = x_cursor + t * s_bend_len;
            let interp = 3.0 * t * t - 2.0 * t * t * t;
            let y = y_start + (y_end - y_start) * interp;
            pts.push((x, y));
        }
        gds.add_path(LAYER_WG, &pts, wg_width)?;
    }
    x_cursor += s_bend_len;

    // 5. Output Grating Couplers
    for m in 0..modes {
        let y = -(m as f64) * fiber_pitch;
        gds.add_path(LAYER_WG, &[(x_cursor, y), (x_cursor + 50.0, y)], wg_width)?;
        gds.add_box(LAYER_GRATING, x_cursor + 50.0, y - 5.0, x_cursor + 65.0, y + 5.0)?;
        gds.add_text(LAYER_TEXT, &format!("OPT_OUT_{}", m), x_cursor + 70.0, y - 2.0)?;
    }

    // Chip Boundary
    let chip_w = x_cursor + 120.0;
    let chip_h = (modes as f64) * fiber_pitch + 80.0;
    gds.add_box(LAYER_TEXT, -60.0, 40.0, chip_w, -chip_h)?;
    gds.add_text(LAYER_TEXT, "NATIVE RUST PHOTONIC QPU (1550nm SOI)", 0.0, 20.0)?;

    gds.end_structure()?;
    gds.finish()?;

    let metadata = std::fs::metadata(filename)?;
    Ok(metadata.len() as usize)
}
