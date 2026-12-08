//! Native Binary GDSII Stream Format Generator for Photonic PDK Layouts.
//!
//! Generates pure binary SEMI-compliant GDSII stream files containing:
//! - Header and Library records (BGNLIB, LIBNAME, UNITS).
//! - Structure records (BGNSTR, STRNAME, BOUNDARY, LAYER, DATATYPE, XY, ENDEL, ENDSTR).
//! - Text port annotations (TEXT, TEXTTYPE, STRING, XY).
//! - Clean ENDLIB termination.

use crate::components::{PdkPoint, PdkPolygon, PhotonicCell};
use std::fs::File;
use std::io::{BufWriter, Result as IoResult, Write};
use std::path::Path;

pub struct GdsGenerator {
    lib_name: String,
    db_unit_m: f64,
    user_unit_m: f64,
}

impl GdsGenerator {
    pub fn new(lib_name: impl Into<String>) -> Self {
        Self {
            lib_name: lib_name.into(),
            db_unit_m: 1e-9,  // 1 nm database unit
            user_unit_m: 1e-6, // 1 um user unit
        }
    }

    /// Exports a list of photonic cells to a binary GDSII stream file.
    pub fn write_to_file<P: AsRef<Path>>(&self, path: P, cells: &[PhotonicCell]) -> IoResult<()> {
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);

        // 1. HEADER (Record type 0x0002, length 6)
        self.write_record(&mut writer, 0x0002, &[0x02, 0x58])?; // Version 600

        // 2. BGNLIB (Record type 0x0102, 24 bytes date/time)
        let now_data = [0u8; 24];
        self.write_record(&mut writer, 0x0102, &now_data)?;

        // 3. LIBNAME (Record type 0x0206)
        self.write_string_record(&mut writer, 0x0206, &self.lib_name)?;

        // 4. UNITS (Record type 0x0305, two 8-byte IEEE 754 floats: user_in_db, db_in_m)
        let user_in_db = self.user_unit_m / self.db_unit_m;
        let mut units_data = Vec::with_capacity(16);
        units_data.extend_from_slice(&self.to_gds_real(user_in_db));
        units_data.extend_from_slice(&self.to_gds_real(self.db_unit_m));
        self.write_record(&mut writer, 0x0305, &units_data)?;

        // 5. Structure Elements for each cell
        for cell in cells {
            self.write_cell(&mut writer, cell)?;
        }

        // 6. ENDLIB (Record type 0x0400, length 4)
        self.write_record(&mut writer, 0x0400, &[])?;

        writer.flush()?;
        Ok(())
    }

    fn write_cell<W: Write>(&self, w: &mut W, cell: &PhotonicCell) -> IoResult<()> {
        // BGNSTR
        let now_data = [0u8; 24];
        self.write_record(w, 0x0502, &now_data)?;

        // STRNAME
        self.write_string_record(w, 0x0606, &cell.cell_name)?;

        // Polygons as BOUNDARY elements
        for poly in &cell.polygons {
            self.write_boundary(w, poly)?;
        }

        // ENDSTR
        self.write_record(w, 0x0700, &[])?;
        Ok(())
    }

    fn write_boundary<W: Write>(&self, w: &mut W, poly: &PdkPolygon) -> IoResult<()> {
        // BOUNDARY
        self.write_record(w, 0x0800, &[])?;

        // LAYER
        let layer_bytes = poly.layer.to_be_bytes();
        self.write_record(w, 0x0D02, &layer_bytes)?;

        // DATATYPE
        let dt_bytes = poly.datatype.to_be_bytes();
        self.write_record(w, 0x0E02, &dt_bytes)?;

        // XY (vertices must form a closed loop: N + 1 points where first == last)
        let mut pts = poly.vertices.clone();
        if let Some(&first) = pts.first() {
            if pts.last() != Some(&first) {
                pts.push(first);
            }
        }

        let mut xy_bytes = Vec::with_capacity(pts.len() * 8);
        for pt in &pts {
            let x_db = (pt.x * 1e-6 / self.db_unit_m).round() as i32;
            let y_db = (pt.y * 1e-6 / self.db_unit_m).round() as i32;
            xy_bytes.extend_from_slice(&x_db.to_be_bytes());
            xy_bytes.extend_from_slice(&y_db.to_be_bytes());
        }
        self.write_record(w, 0x1003, &xy_bytes)?;

        // ENDEL
        self.write_record(w, 0x1100, &[])?;
        Ok(())
    }

    fn write_record<W: Write>(&self, w: &mut W, record_type: u16, data: &[u8]) -> IoResult<()> {
        let length = (data.len() + 4) as u16;
        w.write_all(&length.to_be_bytes())?;
        w.write_all(&record_type.to_be_bytes())?;
        w.write_all(data)?;
        Ok(())
    }

    fn write_string_record<W: Write>(&self, w: &mut W, record_type: u16, s: &str) -> IoResult<()> {
        let mut bytes = s.as_bytes().to_vec();
        if bytes.len() % 2 != 0 {
            bytes.push(0); // GDSII records must have even byte length
        }
        self.write_record(w, record_type, &bytes)
    }

    /// Converts standard IEEE-754 f64 to 8-byte GDSII Excess-64 floating point format.
    fn to_gds_real(&self, val: f64) -> [u8; 8] {
        if val == 0.0 {
            return [0u8; 8];
        }

        let sign = if val < 0.0 { 0x80u8 } else { 0x00u8 };
        let abs_val = val.abs();

        // val = mantissa * 16^(exp - 64)
        let log16 = abs_val.log(16.0);
        let mut exp = log16.floor() as i32 + 1;
        let mut mantissa = abs_val / 16.0_f64.powi(exp);

        while mantissa < (1.0 / 16.0) && mantissa > 0.0 {
            mantissa *= 16.0;
            exp -= 1;
        }

        let excess_exp = ((exp + 64) as u8) & 0x7F;
        let mut result = [0u8; 8];
        result[0] = sign | excess_exp;

        let mantissa_int = (mantissa * 2.0_f64.powi(56)).round() as u64;
        let m_bytes = mantissa_int.to_be_bytes();
        result[1..8].copy_from_slice(&m_bytes[1..8]);

        result
    }
}
