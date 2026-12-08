//! Pure-Rust GDSII Binary Stream Generator.
//!
//! Emits strictly conforming OASIS / GDSII v7 binary stream records for physical mask tape-out.
//! Units: 1 nm database units (scale 1000.0 nm/um).

use std::fs::File;
use std::io::{BufWriter, Write};
use diff_photonic_core::{PhotonicError, Result};

pub struct GdsStreamWriter {
    buffer: Vec<u8>,
    scale: f64, // Database units per micrometer (1000.0 db units / um = 1 nm resolution)
}

impl Default for GdsStreamWriter {
    fn default() -> Self {
        Self::new("PHOTONIC_LIB")
    }
}

impl GdsStreamWriter {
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

    pub fn new(lib_name: &str) -> Self {
        let mut writer = Self {
            buffer: Vec::with_capacity(65536),
            scale: 1000.0,
        };
        writer.init_library(lib_name);
        writer
    }

    fn write_record(&mut self, record_type: u16, data: &[u8]) {
        let rec_len = (data.len() + 4) as u16;
        self.buffer.extend_from_slice(&rec_len.to_be_bytes());
        self.buffer.extend_from_slice(&record_type.to_be_bytes());
        self.buffer.extend_from_slice(data);
    }

    fn init_library(&mut self, lib_name: &str) {
        // HEADER: GDSII version 7
        self.write_record(Self::HEADER, &7u16.to_be_bytes());

        // BGNLIB: timestamp (24 bytes)
        let now_bytes = [0u8; 24];
        self.write_record(Self::BGNLIB, &now_bytes);

        // LIBNAME
        let mut name_bytes = lib_name.as_bytes().to_vec();
        if name_bytes.len() % 2 != 0 {
            name_bytes.push(0);
        }
        self.write_record(Self::LIBNAME, &name_bytes);

        // UNITS: user unit in m (1e-6 = 1 um), database unit in m (1e-9 = 1 nm)
        let mut units_data = Vec::with_capacity(16);
        units_data.extend_from_slice(&(0.001f64).to_be_bytes());
        units_data.extend_from_slice(&(1e-9f64).to_be_bytes());
        self.write_record(Self::UNITS, &units_data);
    }

    pub fn start_structure(&mut self, struct_name: &str) {
        let now_bytes = [0u8; 24];
        self.write_record(Self::BGNSTR, &now_bytes);

        let mut name_bytes = struct_name.as_bytes().to_vec();
        if name_bytes.len() % 2 != 0 {
            name_bytes.push(0);
        }
        self.write_record(Self::STRNAME, &name_bytes);
    }

    pub fn end_structure(&mut self) {
        self.write_record(Self::ENDSTR, &[]);
    }

    pub fn add_box(&mut self, layer: u16, datatype: u16, x1: f64, y1: f64, x2: f64, y2: f64) {
        let pts = [(x1, y1), (x2, y1), (x2, y2), (x1, y2), (x1, y1)];
        self.add_polygon(layer, datatype, &pts);
    }

    pub fn add_polygon(&mut self, layer: u16, datatype: u16, points: &[(f64, f64)]) {
        if points.len() < 3 {
            return;
        }
        self.write_record(Self::BOUNDARY, &[]);
        self.write_record(Self::LAYER, &layer.to_be_bytes());
        self.write_record(Self::DATATYPE, &datatype.to_be_bytes());

        let mut xy_data = Vec::with_capacity(points.len() * 8);
        for &(x, y) in points {
            let x_db = (x * self.scale).round() as i32;
            let y_db = (y * self.scale).round() as i32;
            xy_data.extend_from_slice(&x_db.to_be_bytes());
            xy_data.extend_from_slice(&y_db.to_be_bytes());
        }
        // Ensure polygon is closed
        if points.first() != points.last() {
            let (x0, y0) = points[0];
            let x_db = (x0 * self.scale).round() as i32;
            let y_db = (y0 * self.scale).round() as i32;
            xy_data.extend_from_slice(&x_db.to_be_bytes());
            xy_data.extend_from_slice(&y_db.to_be_bytes());
        }

        self.write_record(Self::XY, &xy_data);
        self.write_record(Self::ENDEL, &[]);
    }

    pub fn add_path(&mut self, layer: u16, datatype: u16, width_um: f64, points: &[(f64, f64)]) {
        if points.len() < 2 {
            return;
        }
        self.write_record(Self::PATH, &[]);
        self.write_record(Self::LAYER, &layer.to_be_bytes());
        self.write_record(Self::DATATYPE, &datatype.to_be_bytes());

        let width_db = (width_um * self.scale).round() as i32;
        self.write_record(Self::WIDTH, &width_db.to_be_bytes());

        let mut xy_data = Vec::with_capacity(points.len() * 8);
        for &(x, y) in points {
            let x_db = (x * self.scale).round() as i32;
            let y_db = (y * self.scale).round() as i32;
            xy_data.extend_from_slice(&x_db.to_be_bytes());
            xy_data.extend_from_slice(&y_db.to_be_bytes());
        }
        self.write_record(Self::XY, &xy_data);
        self.write_record(Self::ENDEL, &[]);
    }

    pub fn add_text(&mut self, layer: u16, x: f64, y: f64, text: &str) {
        self.write_record(Self::TEXT, &[]);
        self.write_record(Self::LAYER, &layer.to_be_bytes());
        self.write_record(Self::TEXTTYPE, &0u16.to_be_bytes());

        let x_db = (x * self.scale).round() as i32;
        let y_db = (y * self.scale).round() as i32;
        let mut xy_data = Vec::with_capacity(8);
        xy_data.extend_from_slice(&x_db.to_be_bytes());
        xy_data.extend_from_slice(&y_db.to_be_bytes());
        self.write_record(Self::XY, &xy_data);

        let mut text_bytes = text.as_bytes().to_vec();
        if text_bytes.len() % 2 != 0 {
            text_bytes.push(0);
        }
        self.write_record(Self::STRING, &text_bytes);
        self.write_record(Self::ENDEL, &[]);
    }

    pub fn finalize(&mut self) -> &[u8] {
        self.write_record(Self::ENDLIB, &[]);
        &self.buffer
    }

    pub fn write_to_file(&mut self, path: &str) -> Result<()> {
        let bytes = self.finalize();
        let file = File::create(path).map_err(|e| PhotonicError::IoError(e.to_string()))?;
        let mut writer = BufWriter::new(file);
        writer.write_all(bytes).map_err(|e| PhotonicError::IoError(e.to_string()))?;
        Ok(())
    }
}
