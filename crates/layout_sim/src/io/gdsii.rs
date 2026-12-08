use std::io::{Error, ErrorKind, Read, Result, Write};
use crate::database::{ArrayInstance, Cell, Instance, Layout, TextLabel};
use crate::geometry::{Box2D, Orientation, Point, Polygon, Transform};

// GDSII Record Constants (record_type << 8 | data_type)
const RT_HEADER: u16 = 0x0002;
const RT_BGNLIB: u16 = 0x0102;
const RT_LIBNAME: u16 = 0x0206;
const RT_UNITS: u16 = 0x0305;
const RT_ENDLIB: u16 = 0x0400;
const RT_BGNSTR: u16 = 0x0502;
const RT_STRNAME: u16 = 0x0606;
const RT_ENDSTR: u16 = 0x0700;
const RT_BOUNDARY: u16 = 0x0800;
const RT_PATH: u16 = 0x0900;
const RT_SREF: u16 = 0x0A00;
const RT_AREF: u16 = 0x0B00;
const RT_TEXT: u16 = 0x0C00;
const RT_LAYER: u16 = 0x0D02;
const RT_DATATYPE: u16 = 0x0E02;
const RT_WIDTH: u16 = 0x0F03;
const RT_XY: u16 = 0x1003;
const RT_ENDEL: u16 = 0x1100;
const RT_SNAME: u16 = 0x1206;
const RT_COLROW: u16 = 0x1302;
const RT_TEXTTYPE: u16 = 0x1602;
const RT_STRING: u16 = 0x1906;
const RT_STRANS: u16 = 0x1A01;
const RT_MAG: u16 = 0x1B05;
const RT_ANGLE: u16 = 0x1C05;
const RT_PATHTYPE: u16 = 0x2102;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveElement {
    None,
    Boundary,
    Path,
    Sref,
    Aref,
    Text,
}

/// Decodes an 8-byte GDSII REAL8 float (IBM System/360 excess-64 base-16).
pub fn decode_ibm_real8(bytes: &[u8; 8]) -> f64 {
    if bytes.iter().all(|&b| b == 0) {
        return 0.0;
    }
    let sign = if (bytes[0] & 0x80) != 0 { -1.0 } else { 1.0 };
    let exp = (bytes[0] & 0x7F) as i32 - 64;
    let mut mantissa = 0u64;
    for &b in &bytes[1..8] {
        mantissa = (mantissa << 8) | (b as u64);
    }
    // mantissa represents a fraction in [0, 1) scaled by 2^56
    let frac = (mantissa as f64) / ((1u64 << 56) as f64);
    sign * frac * 16.0_f64.powi(exp)
}

fn decode_gds_real8(bytes: &[u8; 8], use_ieee: bool) -> f64 {
    if use_ieee {
        f64::from_be_bytes(*bytes)
    } else {
        decode_ibm_real8(bytes)
    }
}

fn gds_transform(
    strans: u16,
    angle_deg: f64,
    mag: f64,
    dx: i64,
    dy: i64,
) -> Transform {
    let mirrored = (strans & 0x8000) != 0;
    let norm_deg = ((angle_deg.round() as i64).rem_euclid(360)) as i32;
    let orient = match (mirrored, norm_deg) {
        (false, 45..=134) => Orientation::R90,
        (false, 135..=224) => Orientation::R180,
        (false, 225..=314) => Orientation::R270,
        (false, _) => Orientation::R0,
        (true, 45..=134) => Orientation::M90,
        (true, 135..=224) => Orientation::M180,
        (true, 225..=314) => Orientation::M270,
        (true, _) => Orientation::M0,
    };
    Transform {
        displacement: Point::new(dx, dy),
        orientation: orient,
        magnification: mag.round().max(1.0) as i64,
    }
}

/// Converts an open polyline path + stroke width into a watertight closed `Polygon` ribbon.
pub fn path_to_polygon(pts: &[Point], width_dbu: i64, pathtype: i16) -> Option<Polygon> {
    if pts.len() < 2 {
        return None;
    }
    // Deduplicate consecutive identical vertices
    let mut spine: Vec<(f64, f64)> = Vec::with_capacity(pts.len());
    for p in pts {
        let fx = p.x as f64;
        let fy = p.y as f64;
        if let Some(&(lx, ly)) = spine.last() {
            if (fx - lx).abs() < 1e-6 && (fy - ly).abs() < 1e-6 {
                continue;
            }
        }
        spine.push((fx, fy));
    }
    if spine.len() < 2 {
        return None;
    }

    let hw = (width_dbu.abs().max(20) as f64) * 0.5;
    if pathtype == 2 {
        // Extended half-width caps at start & end
        let (x0, y0) = spine[0];
        let (x1, y1) = spine[1];
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        spine[0] = (x0 - (dx / len) * hw, y0 - (dy / len) * hw);

        let n = spine.len();
        let (xa, ya) = spine[n - 2];
        let (xb, yb) = spine[n - 1];
        let edx = xb - xa;
        let edy = yb - ya;
        let elen = (edx * edx + edy * edy).sqrt().max(1e-6);
        spine[n - 1] = (xb + (edx / elen) * hw, yb + (edy / elen) * hw);
    }

    let n = spine.len();
    let seg_normal = |a: (f64, f64), b: (f64, f64)| -> (f64, f64) {
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let len = (dx * dx + dy * dy).sqrt().max(1e-6);
        (-dy / len, dx / len)
    };

    let mut left_side = Vec::with_capacity(n);
    let mut right_side = Vec::with_capacity(n);

    for i in 0..n {
        let (nx, ny) = if i == 0 {
            seg_normal(spine[0], spine[1])
        } else if i + 1 == n {
            seg_normal(spine[n - 2], spine[n - 1])
        } else {
            let n0 = seg_normal(spine[i - 1], spine[i]);
            let n1 = seg_normal(spine[i], spine[i + 1]);
            let sx = n0.0 + n1.0;
            let sy = n0.1 + n1.1;
            let slen = (sx * sx + sy * sy).sqrt();
            if slen < 1e-4 {
                n0
            } else {
                let mx = sx / slen;
                let my = sy / slen;
                let cos_half = (n0.0 * mx + n0.1 * my).abs().max(0.35);
                let miter = 1.0 / cos_half;
                (mx * miter, my * miter)
            }
        };
        let (px, py) = spine[i];
        left_side.push(Point::new(
            (px + nx * hw).round() as i64,
            (py + ny * hw).round() as i64,
        ));
        right_side.push(Point::new(
            (px - nx * hw).round() as i64,
            (py - ny * hw).round() as i64,
        ));
    }

    let mut poly_pts = left_side;
    poly_pts.extend(right_side.into_iter().rev());
    Some(Polygon::new(poly_pts))
}

fn orientation_to_gds(orient: Orientation) -> (u16, f64) {
    match orient {
        Orientation::R0 => (0x0000, 0.0),
        Orientation::R90 => (0x0000, 90.0),
        Orientation::R180 => (0x0000, 180.0),
        Orientation::R270 => (0x0000, 270.0),
        Orientation::M0 => (0x8000, 0.0),
        Orientation::M90 => (0x8000, 90.0),
        Orientation::M180 => (0x8000, 180.0),
        Orientation::M270 => (0x8000, 270.0),
    }
}

/// Binary GDSII Stream Writer
pub struct GdsWriter<W: Write> {
    writer: W,
}

impl<W: Write> GdsWriter<W> {
    pub fn new(writer: W) -> Self {
        Self { writer }
    }

    fn write_record(&mut self, record_id: u16, data: &[u8]) -> Result<()> {
        let length = (data.len() + 4) as u16;
        self.writer.write_all(&length.to_be_bytes())?;
        self.writer.write_all(&record_id.to_be_bytes())?;
        self.writer.write_all(data)?;
        Ok(())
    }

    fn write_transform_records(&mut self, tf: &Transform) -> Result<()> {
        let (strans, angle) = orientation_to_gds(tf.orientation);
        let mag = tf.magnification.max(1) as f64;
        if strans != 0 || angle.abs() > 1e-6 || (mag - 1.0).abs() > 1e-6 {
            self.write_record(RT_STRANS, &strans.to_be_bytes())?;
            if (mag - 1.0).abs() > 1e-6 {
                self.write_record(RT_MAG, &mag.to_be_bytes())?;
            }
            if angle.abs() > 1e-6 {
                self.write_record(RT_ANGLE, &angle.to_be_bytes())?;
            }
        }
        Ok(())
    }

    pub fn write_layout(&mut self, layout: &Layout, lib_name: &str) -> Result<()> {
        // HEADER: version 600
        self.write_record(RT_HEADER, &600i16.to_be_bytes())?;

        // BGNLIB: 12 date/time integers
        let time_buf = [0u8; 24];
        self.write_record(RT_BGNLIB, &time_buf)?;

        // LIBNAME
        let mut name_bytes = lib_name.as_bytes().to_vec();
        if name_bytes.len() % 2 != 0 {
            name_bytes.push(0);
        }
        self.write_record(RT_LIBNAME, &name_bytes)?;

        // UNITS: user units (1.0) and db units in meters (layout.dbu)
        let mut units_data = [0u8; 16];
        units_data[0..8].copy_from_slice(&1.0f64.to_be_bytes());
        units_data[8..16].copy_from_slice(&layout.dbu.to_be_bytes());
        self.write_record(RT_UNITS, &units_data)?;

        // Write each cell
        for cell in &layout.cells {
            self.write_record(RT_BGNSTR, &time_buf)?;
            let mut str_name = cell.name.as_bytes().to_vec();
            if str_name.len() % 2 != 0 {
                str_name.push(0);
            }
            self.write_record(RT_STRNAME, &str_name)?;

            // Write shapes per layer
            for (layer_idx, store) in cell.layer_shapes.iter().enumerate() {
                if store.total_shapes() == 0 {
                    continue;
                }
                let layer_info = layout
                    .layers
                    .get(layer_idx)
                    .copied()
                    .unwrap_or(crate::database::LayerInfo::new(0, 0));

                // Write boxes as 5-point closed polygons
                for b in &store.boxes.boxes {
                    self.write_record(RT_BOUNDARY, &[])?;
                    self.write_record(RT_LAYER, &layer_info.layer.to_be_bytes())?;
                    self.write_record(RT_DATATYPE, &layer_info.datatype.to_be_bytes())?;

                    let pts = [
                        (b.min.x as i32, b.min.y as i32),
                        (b.max.x as i32, b.min.y as i32),
                        (b.max.x as i32, b.max.y as i32),
                        (b.min.x as i32, b.max.y as i32),
                        (b.min.x as i32, b.min.y as i32),
                    ];
                    let mut xy_bytes = Vec::with_capacity(pts.len() * 8);
                    for (x, y) in pts {
                        xy_bytes.extend_from_slice(&x.to_be_bytes());
                        xy_bytes.extend_from_slice(&y.to_be_bytes());
                    }
                    self.write_record(RT_XY, &xy_bytes)?;
                    self.write_record(RT_ENDEL, &[])?;
                }

                // Write polygons
                for slice in store.polygon_slices() {
                    let start = slice.offset as usize;
                    let end = start + slice.len as usize;
                    let verts = &store.polygons.vertex_pool[start..end];
                    if verts.len() < 3 {
                        continue;
                    }

                    self.write_record(RT_BOUNDARY, &[])?;
                    self.write_record(RT_LAYER, &layer_info.layer.to_be_bytes())?;
                    self.write_record(RT_DATATYPE, &layer_info.datatype.to_be_bytes())?;

                    let mut xy_bytes = Vec::with_capacity((verts.len() + 1) * 8);
                    for p in verts {
                        xy_bytes.extend_from_slice(&(p.x as i32).to_be_bytes());
                        xy_bytes.extend_from_slice(&(p.y as i32).to_be_bytes());
                    }
                    if verts.first() != verts.last() {
                        let p0 = verts[0];
                        xy_bytes.extend_from_slice(&(p0.x as i32).to_be_bytes());
                        xy_bytes.extend_from_slice(&(p0.y as i32).to_be_bytes());
                    }
                    self.write_record(RT_XY, &xy_bytes)?;
                    self.write_record(RT_ENDEL, &[])?;
                }
            }

            // Write SREF instances (preserving orientation & magnification)
            for inst in &cell.instances {
                if let Some(target_cell) = layout.cell(inst.cell_index) {
                    self.write_record(RT_SREF, &[])?;
                    let mut target_name = target_cell.name.as_bytes().to_vec();
                    if target_name.len() % 2 != 0 {
                        target_name.push(0);
                    }
                    self.write_record(RT_SNAME, &target_name)?;
                    self.write_transform_records(&inst.transform)?;

                    let mut xy_bytes = [0u8; 8];
                    xy_bytes[0..4].copy_from_slice(&(inst.transform.displacement.x as i32).to_be_bytes());
                    xy_bytes[4..8].copy_from_slice(&(inst.transform.displacement.y as i32).to_be_bytes());
                    self.write_record(RT_XY, &xy_bytes)?;
                    self.write_record(RT_ENDEL, &[])?;
                }
            }

            // Write AREF array instances
            for arr in &cell.array_instances {
                if let Some(target_cell) = layout.cell(arr.cell_index) {
                    self.write_record(RT_AREF, &[])?;
                    let mut target_name = target_cell.name.as_bytes().to_vec();
                    if target_name.len() % 2 != 0 {
                        target_name.push(0);
                    }
                    self.write_record(RT_SNAME, &target_name)?;
                    self.write_transform_records(&arr.transform)?;

                    let mut cr_bytes = [0u8; 4];
                    cr_bytes[0..2].copy_from_slice(&(arr.columns as i16).to_be_bytes());
                    cr_bytes[2..4].copy_from_slice(&(arr.rows as i16).to_be_bytes());
                    self.write_record(RT_COLROW, &cr_bytes)?;

                    let p0 = arr.transform.displacement;
                    let p1 = Point::new(
                        p0.x + arr.columns as i64 * arr.col_step.x,
                        p0.y + arr.columns as i64 * arr.col_step.y,
                    );
                    let p2 = Point::new(
                        p0.x + arr.rows as i64 * arr.row_step.x,
                        p0.y + arr.rows as i64 * arr.row_step.y,
                    );
                    let mut xy_bytes = Vec::with_capacity(24);
                    for p in [p0, p1, p2] {
                        xy_bytes.extend_from_slice(&(p.x as i32).to_be_bytes());
                        xy_bytes.extend_from_slice(&(p.y as i32).to_be_bytes());
                    }
                    self.write_record(RT_XY, &xy_bytes)?;
                    self.write_record(RT_ENDEL, &[])?;
                }
            }

            self.write_record(RT_ENDSTR, &[])?;
        }

        self.write_record(RT_ENDLIB, &[])?;
        self.writer.flush()?;
        Ok(())
    }
}

/// Binary GDSII Stream Reader supporting `BOUNDARY`, `PATH`, `SREF`, `AREF`, `TEXT`, `STRANS`, `MAG`, `ANGLE`.
pub struct GdsReader<R: Read> {
    reader: R,
}

impl<R: Read> GdsReader<R> {
    pub fn new(reader: R) -> Self {
        Self { reader }
    }

    pub fn load_layout(&mut self) -> Result<Layout> {
        let mut layout = Layout::default();
        let mut current_cell: Option<Cell> = None;
        let mut current_cell_idx: Option<usize> = None;
        let mut elem = ActiveElement::None;
        let mut cur_layer = 0i16;
        let mut cur_datatype = 0i16;
        let mut cur_width: i32 = 0;
        let mut cur_pathtype: i16 = 0;
        let mut cur_strans: u16 = 0;
        let mut cur_mag: f64 = 1.0;
        let mut cur_angle: f64 = 0.0;
        let mut cur_colrow: (u16, u16) = (1, 1);
        let mut sref_cell_name = String::new();
        let mut cur_text = String::new();
        let mut real8_is_ieee = true;

        let mut header_buf = [0u8; 4];
        while self.reader.read_exact(&mut header_buf).is_ok() {
            let length = u16::from_be_bytes([header_buf[0], header_buf[1]]) as usize;
            if length < 4 {
                return Err(Error::new(ErrorKind::InvalidData, "Invalid GDSII record length"));
            }
            let record_id = u16::from_be_bytes([header_buf[2], header_buf[3]]);
            let data_len = length - 4;
            let mut data = vec![0u8; data_len];
            self.reader.read_exact(&mut data)?;

            match record_id {
                RT_UNITS => {
                    if data.len() >= 16 {
                        let raw: [u8; 8] = data[8..16].try_into().unwrap();
                        let ieee_val = f64::from_be_bytes(raw);
                        if ieee_val.is_finite() && (1e-12..=1e-4).contains(&ieee_val) {
                            real8_is_ieee = true;
                            layout.dbu = ieee_val;
                        } else {
                            let ibm_val = decode_ibm_real8(&raw);
                            real8_is_ieee = false;
                            if ibm_val.is_finite() && ibm_val > 0.0 {
                                layout.dbu = ibm_val;
                            }
                        }
                    }
                }
                RT_BGNSTR => {
                    current_cell = Some(Cell::default());
                    current_cell_idx = None;
                }
                RT_STRNAME => {
                    let name = String::from_utf8_lossy(&data).trim_matches('\0').to_string();
                    let idx = layout.create_cell(&name);
                    current_cell_idx = Some(idx);
                    if let Some(cell) = &mut current_cell {
                        cell.name = name;
                    }
                }
                RT_BOUNDARY => {
                    elem = ActiveElement::Boundary;
                    cur_layer = 0;
                    cur_datatype = 0;
                }
                RT_PATH => {
                    elem = ActiveElement::Path;
                    cur_layer = 0;
                    cur_datatype = 0;
                    cur_width = 0;
                    cur_pathtype = 0;
                }
                RT_SREF => {
                    elem = ActiveElement::Sref;
                    sref_cell_name.clear();
                    cur_strans = 0;
                    cur_mag = 1.0;
                    cur_angle = 0.0;
                }
                RT_AREF => {
                    elem = ActiveElement::Aref;
                    sref_cell_name.clear();
                    cur_strans = 0;
                    cur_mag = 1.0;
                    cur_angle = 0.0;
                    cur_colrow = (1, 1);
                }
                RT_TEXT => {
                    elem = ActiveElement::Text;
                    cur_layer = 0;
                    cur_datatype = 0;
                    cur_text.clear();
                }
                RT_SNAME => {
                    sref_cell_name = String::from_utf8_lossy(&data).trim_matches('\0').to_string();
                }
                RT_STRING => {
                    cur_text = String::from_utf8_lossy(&data).trim_matches('\0').to_string();
                }
                RT_LAYER => {
                    if data.len() >= 2 {
                        cur_layer = i16::from_be_bytes([data[0], data[1]]);
                    }
                }
                RT_DATATYPE | RT_TEXTTYPE => {
                    if data.len() >= 2 {
                        cur_datatype = i16::from_be_bytes([data[0], data[1]]);
                    }
                }
                RT_WIDTH => {
                    if data.len() >= 4 {
                        cur_width = i32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                    }
                }
                RT_PATHTYPE => {
                    if data.len() >= 2 {
                        cur_pathtype = i16::from_be_bytes([data[0], data[1]]);
                    }
                }
                RT_STRANS => {
                    if data.len() >= 2 {
                        cur_strans = u16::from_be_bytes([data[0], data[1]]);
                    }
                }
                RT_MAG => {
                    if data.len() >= 8 {
                        let raw: [u8; 8] = data[0..8].try_into().unwrap();
                        let val = decode_gds_real8(&raw, real8_is_ieee);
                        if val.is_finite() && val > 0.0 {
                            cur_mag = val;
                        }
                    }
                }
                RT_ANGLE => {
                    if data.len() >= 8 {
                        let raw: [u8; 8] = data[0..8].try_into().unwrap();
                        let val = decode_gds_real8(&raw, real8_is_ieee);
                        if val.is_finite() {
                            cur_angle = val;
                        }
                    }
                }
                RT_COLROW => {
                    if data.len() >= 4 {
                        let cols = i16::from_be_bytes([data[0], data[1]]).max(1) as u16;
                        let rows = i16::from_be_bytes([data[2], data[3]]).max(1) as u16;
                        cur_colrow = (cols, rows);
                    }
                }
                RT_XY => {
                    let num_pts = data.len() / 8;
                    let mut pts = Vec::with_capacity(num_pts);
                    for i in 0..num_pts {
                        let x = i32::from_be_bytes([data[i * 8], data[i * 8 + 1], data[i * 8 + 2], data[i * 8 + 3]]) as i64;
                        let y = i32::from_be_bytes([data[i * 8 + 4], data[i * 8 + 5], data[i * 8 + 6], data[i * 8 + 7]]) as i64;
                        pts.push(Point::new(x, y));
                    }

                    match elem {
                        ActiveElement::Boundary => {
                            if let Some(cell) = &mut current_cell {
                                let layer_idx = layout.get_or_create_layer(cur_layer, cur_datatype);
                                let store = cell.ensure_layer(layer_idx);
                                if pts.len() == 5
                                    && pts[0] == pts[4]
                                    && ((pts[0].x == pts[1].x && pts[1].y == pts[2].y && pts[2].x == pts[3].x && pts[3].y == pts[0].y)
                                        || (pts[0].y == pts[1].y && pts[1].x == pts[2].x && pts[2].y == pts[3].y && pts[3].x == pts[0].x))
                                {
                                    let min_x = pts[0].x.min(pts[2].x);
                                    let max_x = pts[0].x.max(pts[2].x);
                                    let min_y = pts[0].y.min(pts[2].y);
                                    let max_y = pts[0].y.max(pts[2].y);
                                    store.insert_box(Box2D::from_coords(min_x, min_y, max_x, max_y));
                                } else {
                                    store.insert_polygon(&Polygon::new(pts));
                                }
                            }
                        }
                        ActiveElement::Path => {
                            if let Some(cell) = &mut current_cell {
                                if let Some(poly) = path_to_polygon(&pts, cur_width as i64, cur_pathtype) {
                                    let layer_idx = layout.get_or_create_layer(cur_layer, cur_datatype);
                                    let store = cell.ensure_layer(layer_idx);
                                    store.insert_polygon(&poly);
                                }
                            }
                        }
                        ActiveElement::Sref if !pts.is_empty() => {
                            let target_idx = layout.create_cell(sref_cell_name.clone());
                            let tf = gds_transform(cur_strans, cur_angle, cur_mag, pts[0].x, pts[0].y);
                            let inst = Instance::new(target_idx, tf);
                            if let Some(cell) = &mut current_cell {
                                cell.add_instance(inst);
                            }
                        }
                        ActiveElement::Aref if pts.len() >= 3 => {
                            let target_idx = layout.create_cell(sref_cell_name.clone());
                            let tf = gds_transform(cur_strans, cur_angle, cur_mag, pts[0].x, pts[0].y);
                            let cols = cur_colrow.0.max(1) as u32;
                            let rows = cur_colrow.1.max(1) as u16 as u32;
                            let col_step = Point::new(
                                (pts[1].x - pts[0].x) / cols as i64,
                                (pts[1].y - pts[0].y) / cols as i64,
                            );
                            let row_step = Point::new(
                                (pts[2].x - pts[0].x) / rows as i64,
                                (pts[2].y - pts[0].y) / rows as i64,
                            );
                            let arr = ArrayInstance::new(target_idx, tf, cols, rows, col_step, row_step);
                            if let Some(cell) = &mut current_cell {
                                cell.add_array_instance(arr);
                            }
                        }
                        ActiveElement::Text if !pts.is_empty() && !cur_text.is_empty() => {
                            let layer_idx = layout.get_or_create_layer(cur_layer, cur_datatype);
                            if let Some(cidx) = current_cell_idx {
                                layout.text_labels.push(TextLabel {
                                    cell_index: cidx,
                                    layer_idx,
                                    position: pts[0],
                                    text: cur_text.clone(),
                                });
                            }
                        }
                        _ => {}
                    }
                }
                RT_ENDEL => {
                    elem = ActiveElement::None;
                }
                RT_ENDSTR => {
                    if let Some(mut cell) = current_cell.take() {
                        let idx = layout.create_cell(cell.name.clone());
                        // Preserve any placeholder references without clobbering
                        if cell.name.is_empty() {
                            cell.name = layout.cells[idx].name.clone();
                        }
                        layout.cells[idx] = cell;
                    }
                    current_cell_idx = None;
                }
                RT_ENDLIB => {
                    break;
                }
                _ => {}
            }
        }

        Ok(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gds_path_transform_and_aref_roundtrip() {
        let mut layout = Layout::new(1e-9);
        let wg_layer = layout.get_or_create_layer(1, 0);
        let child = layout.create_cell("UNIT_CELL");
        layout.cell_mut(child).unwrap().ensure_layer(wg_layer).insert_box(Box2D::from_coords(0, 0, 100, 50));

        let top = layout.create_cell("TOP");
        layout.cell_mut(top).unwrap().add_instance(Instance::new(
            child,
            Transform::new(1000, 2000, Orientation::R90),
        ));
        layout.cell_mut(top).unwrap().add_array_instance(ArrayInstance::new(
            child,
            Transform::translation(3000, 4000),
            2,
            3,
            Point::new(500, 0),
            Point::new(0, 500),
        ));

        let mut buf = Vec::new();
        GdsWriter::new(&mut buf).write_layout(&layout, "TEST").unwrap();

        let decoded = GdsReader::new(&buf[..]).load_layout().unwrap();
        let dec_top = decoded.cell(decoded.cell_by_name("TOP").unwrap()).unwrap();
        assert_eq!(dec_top.instances[0].transform.orientation, Orientation::R90);
        assert_eq!(dec_top.array_instances.len(), 1);
        assert_eq!(dec_top.array_instances[0].columns, 2);
        assert_eq!(dec_top.array_instances[0].rows, 3);
    }

    #[test]
    fn test_gds_rt_path_s_bend_decodes_to_polygon() {
        // Synthesize raw GDSII stream containing RT_PATH S-bend
        let mut stream = Vec::new();
        let mut emit = |id: u16, data: &[u8]| {
            let len = (data.len() + 4) as u16;
            stream.extend_from_slice(&len.to_be_bytes());
            stream.extend_from_slice(&id.to_be_bytes());
            stream.extend_from_slice(data);
        };
        emit(RT_HEADER, &600i16.to_be_bytes());
        emit(RT_BGNLIB, &[0u8; 24]);
        emit(RT_LIBNAME, b"WG");
        let mut units = [0u8; 16];
        units[0..8].copy_from_slice(&1.0f64.to_be_bytes());
        units[8..16].copy_from_slice(&1e-9f64.to_be_bytes());
        emit(RT_UNITS, &units);
        emit(RT_BGNSTR, &[0u8; 24]);
        emit(RT_STRNAME, b"SBEND\0");
        emit(RT_PATH, &[]);
        emit(RT_LAYER, &20i16.to_be_bytes());
        emit(RT_DATATYPE, &0i16.to_be_bytes());
        emit(RT_WIDTH, &450i32.to_be_bytes());
        let mut xy = Vec::new();
        for (x, y) in [(0i32, 0i32), (5000, 1500), (10000, 5000)] {
            xy.extend_from_slice(&x.to_be_bytes());
            xy.extend_from_slice(&y.to_be_bytes());
        }
        emit(RT_XY, &xy);
        emit(RT_ENDEL, &[]);
        emit(RT_ENDSTR, &[]);
        emit(RT_ENDLIB, &[]);

        let decoded = GdsReader::new(&stream[..]).load_layout().unwrap();
        let sbend = decoded.cell(decoded.cell_by_name("SBEND").unwrap()).unwrap();
        assert_eq!(sbend.layer_shapes[0].polygons.len(), 1);
    }
}
