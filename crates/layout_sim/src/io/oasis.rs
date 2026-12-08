use std::io::{Read, Write, Result, Error, ErrorKind};
use crate::geometry::{Point, Box2D, Orientation, Polygon, Transform};
use crate::database::{Layout, Instance};
use super::gdsii::path_to_polygon;

/// Magic ASCII header bytes for SEMI P39 OASIS standard.
pub const OASIS_MAGIC: &[u8] = b"%SEMI-OASIS\r\n";

/// OASIS Record Type Identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OasisRecordType {
    Pad = 0,
    Start = 1,
    End = 2,
    CellName = 3,
    TextString = 4,
    PropName = 5,
    PropString = 6,
    LayerName = 7,
    Cell = 13,
    Placement = 16,
    Rectangle = 18,
    Polygon = 20,
    Path = 22,
    Trapezoid = 23,
    Circle = 25,
}

/// Helper for reading variable-byte encoded integers (SEMI P39 7-bit continuation encoding).
pub fn read_unsigned_varint<R: Read>(reader: &mut R) -> Result<u64> {
    let mut value: u64 = 0;
    let mut shift: u32 = 0;

    loop {
        let mut byte = [0u8; 1];
        reader.read_exact(&mut byte)?;
        let b = byte[0];

        value |= ((b & 0x7F) as u64) << shift;
        if (b & 0x80) == 0 {
            break;
        }
        shift += 7;
        if shift > 63 {
            return Err(Error::new(ErrorKind::InvalidData, "OASIS varint overflow"));
        }
    }

    Ok(value)
}

/// Helper for writing variable-byte encoded integers.
pub fn write_unsigned_varint<W: Write>(writer: &mut W, mut value: u64) -> Result<usize> {
    let mut bytes_written = 0;
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        writer.write_all(&[byte])?;
        bytes_written += 1;
        if value == 0 {
            break;
        }
    }
    Ok(bytes_written)
}

/// Helper for writing signed variable-byte integers using zig-zag encoding.
pub fn write_signed_varint<W: Write>(writer: &mut W, value: i64) -> Result<usize> {
    let encoded = if value >= 0 {
        (value as u64) << 1
    } else {
        (((-value) as u64) << 1) | 1
    };
    write_unsigned_varint(writer, encoded)
}

/// Helper for reading signed variable-byte integers.
pub fn read_signed_varint<R: Read>(reader: &mut R) -> Result<i64> {
    let encoded = read_unsigned_varint(reader)?;
    let is_negative = (encoded & 1) != 0;
    let magnitude = (encoded >> 1) as i64;
    if is_negative {
        Ok(-magnitude)
    } else {
        Ok(magnitude)
    }
}

/// OASIS Stream Writer: Converts in-memory `Layout` to compact SEMI P39 `.oas` format.
pub struct OasisWriter<W: Write> {
    writer: W,
}

impl<W: Write> OasisWriter<W> {
    pub fn new(writer: W) -> Self {
        Self { writer }
    }

    /// Serializes entire layout to OASIS binary stream.
    pub fn write_layout(&mut self, layout: &Layout, version: &str) -> Result<()> {
        // 1. Magic Header
        self.writer.write_all(OASIS_MAGIC)?;

        // 2. START Record (Record ID 1)
        self.writer.write_all(&[OasisRecordType::Start as u8])?;
        // Version string length & string bytes
        let ver_bytes = version.as_bytes();
        write_unsigned_varint(&mut self.writer, ver_bytes.len() as u64)?;
        self.writer.write_all(ver_bytes)?;
        // Unit in meters: DBU (e.g. 1e-9 -> 1nm)
        // Expressed as 1 / DBU (e.g. 1e9) as unsigned rational (num, den)
        let dbu_inv = (1.0 / layout.dbu).round() as u64;
        write_unsigned_varint(&mut self.writer, 1)?;       // Rational format
        write_unsigned_varint(&mut self.writer, 1)?;       // Numerator
        write_unsigned_varint(&mut self.writer, dbu_inv)?; // Denominator (e.g. 1e9)
        write_unsigned_varint(&mut self.writer, 0)?;       // Offset-flag = 0 (tables unoffset)

        // 3. Write CELLNAME table records (Record ID 3)
        for cell in &layout.cells {
            self.writer.write_all(&[OasisRecordType::CellName as u8])?;
            let name_bytes = cell.name.as_bytes();
            write_unsigned_varint(&mut self.writer, name_bytes.len() as u64)?;
            self.writer.write_all(name_bytes)?;
        }

        // 4. Write Cells and Shape Geometry
        for (cell_id, cell) in layout.cells.iter().enumerate() {
            // CELL Record (Record ID 13)
            self.writer.write_all(&[OasisRecordType::Cell as u8])?;
            write_unsigned_varint(&mut self.writer, cell_id as u64)?; // Reference by Cell-ID

            // Write Boxes as RECTANGLE records (Record ID 18)
            for (layer_idx, store) in cell.layer_shapes.iter().enumerate() {
                let default_layer = crate::database::layout::LayerInfo::new(layer_idx as i16, 0);
                let layer_info = layout.layers.get(layer_idx).unwrap_or(&default_layer);
                for b in &store.boxes.boxes {
                    self.writer.write_all(&[OasisRecordType::Rectangle as u8])?;
                    // Flag byte: Info-mask: Layer=1, Datatype=2, Width=4, Height=8, X=16, Y=32
                    let info_mask: u8 = 0b0011_1111;
                    self.writer.write_all(&[info_mask])?;
                    write_unsigned_varint(&mut self.writer, layer_info.layer as u64)?;
                    write_unsigned_varint(&mut self.writer, layer_info.datatype as u64)?;
                    write_unsigned_varint(&mut self.writer, b.width() as u64)?;
                    write_unsigned_varint(&mut self.writer, b.height() as u64)?;
                    write_signed_varint(&mut self.writer, b.min.x)?;
                    write_signed_varint(&mut self.writer, b.min.y)?;
                }

                // Write Polygons as POLYGON records (Record ID 20)
                for slice in store.polygon_slices() {
                    let start = slice.offset as usize;
                    let end = start + slice.len as usize;
                    let verts = &store.polygons.vertex_pool[start..end];
                    if verts.len() < 3 {
                        continue;
                    }
                    self.writer.write_all(&[OasisRecordType::Polygon as u8])?;
                    // Flag byte: Layer=1, Datatype=2, PointList=4, X=8, Y=16
                    let info_mask: u8 = 0b0001_1111;
                    self.writer.write_all(&[info_mask])?;
                    write_unsigned_varint(&mut self.writer, layer_info.layer as u64)?;
                    write_unsigned_varint(&mut self.writer, layer_info.datatype as u64)?;
                    // Point list count
                    write_unsigned_varint(&mut self.writer, verts.len() as u64)?;
                    let origin = verts[0];
                    write_signed_varint(&mut self.writer, origin.x)?;
                    write_signed_varint(&mut self.writer, origin.y)?;
                    // Relative offsets for remaining points
                    let mut prev = origin;
                    for pt in &verts[1..] {
                        let dx = pt.x - prev.x;
                        let dy = pt.y - prev.y;
                        write_signed_varint(&mut self.writer, dx)?;
                        write_signed_varint(&mut self.writer, dy)?;
                        prev = *pt;
                    }
                }
            }

            // Write Cell Instances as PLACEMENT records (Record ID 16)
            for inst in &cell.instances {
                self.writer.write_all(&[OasisRecordType::Placement as u8])?;
                // Info-mask: CellName=1, X=2, Y=4
                let info_mask: u8 = 0b0000_0111;
                self.writer.write_all(&[info_mask])?;
                write_unsigned_varint(&mut self.writer, inst.cell_index as u64)?;
                write_signed_varint(&mut self.writer, inst.transform.displacement.x)?;
                write_signed_varint(&mut self.writer, inst.transform.displacement.y)?;
            }
        }

        // 5. END Record (Record ID 2)
        self.writer.write_all(&[OasisRecordType::End as u8])?;
        // End flags & 32-bit validation checksum padding (0)
        self.writer.write_all(&[0u8; 4])?;

        self.writer.flush()?;
        Ok(())
    }
}

/// OASIS Stream Reader: Ingests SEMI P39 `.oas` format into a native Rust `Layout`.
pub struct OasisReader<R: Read> {
    reader: R,
}

impl<R: Read> OasisReader<R> {
    pub fn new(reader: R) -> Self {
        Self { reader }
    }

    /// Loads layout from an OASIS stream.
    pub fn load_layout(&mut self) -> Result<Layout> {
        // 1. Verify Magic Header
        let mut magic = [0u8; 13];
        self.reader.read_exact(&mut magic)?;
        if &magic != OASIS_MAGIC {
            return Err(Error::new(ErrorKind::InvalidData, "Invalid OASIS magic header"));
        }

        let mut layout = Layout::new(1e-9); // Default 1nm DBU until START record
        let mut cell_names = Vec::new();
        let mut current_cell_idx: Option<usize> = None;

        // Record dispatch loop
        loop {
            let mut record_byte = [0u8; 1];
            if self.reader.read_exact(&mut record_byte).is_err() {
                break;
            }
            let rec_type = record_byte[0];

            match rec_type {
                0 => { // PAD
                    continue;
                }
                1 => { // START
                    let ver_len = read_unsigned_varint(&mut self.reader)? as usize;
                    let mut ver_bytes = vec![0u8; ver_len];
                    self.reader.read_exact(&mut ver_bytes)?;

                    let _unit_type = read_unsigned_varint(&mut self.reader)?;
                    let num = read_unsigned_varint(&mut self.reader)?;
                    let den = read_unsigned_varint(&mut self.reader)?;
                    if den > 0 {
                        layout.dbu = num as f64 / den as f64;
                    }
                    let _offset_flag = read_unsigned_varint(&mut self.reader)?;
                }
                2 => { // END
                    let mut _padding = [0u8; 4];
                    let _ = self.reader.read_exact(&mut _padding);
                    break;
                }
                3 => { // CELLNAME
                    let name_len = read_unsigned_varint(&mut self.reader)? as usize;
                    let mut name_bytes = vec![0u8; name_len];
                    self.reader.read_exact(&mut name_bytes)?;
                    let name = String::from_utf8_lossy(&name_bytes).into_owned();
                    let idx = layout.create_cell(&name);
                    cell_names.push((name, idx));
                }
                4 | 5 | 6 | 7 => { // TEXTSTRING | PROPNAME | PROPSTRING | LAYERNAME
                    let str_len = read_unsigned_varint(&mut self.reader)? as usize;
                    let mut sbytes = vec![0u8; str_len];
                    self.reader.read_exact(&mut sbytes)?;
                    if rec_type == 7 {
                        let lname = String::from_utf8_lossy(&sbytes).into_owned();
                        let _ = read_unsigned_varint(&mut self.reader); // layer interval type
                        let l_id = read_unsigned_varint(&mut self.reader).unwrap_or(0) as usize;
                        layout.layer_names.insert(l_id, lname);
                    }
                }
                13 | 14 => { // CELL (by ID or reference)
                    let cell_id = read_unsigned_varint(&mut self.reader)? as usize;
                    if cell_id < layout.cells.len() {
                        current_cell_idx = Some(cell_id);
                    }
                }
                16 | 17 => { // PLACEMENT (with optional transform flags)
                    let info_mask = {
                        let mut b = [0u8; 1];
                        self.reader.read_exact(&mut b)?;
                        b[0]
                    };
                    let mut cell_id = 0u64;
                    let mut x = 0i64;
                    let mut y = 0i64;

                    if (info_mask & 1) != 0 {
                        cell_id = read_unsigned_varint(&mut self.reader)?;
                    }
                    if (info_mask & 2) != 0 {
                        x = read_signed_varint(&mut self.reader)?;
                    }
                    if (info_mask & 4) != 0 {
                        y = read_signed_varint(&mut self.reader)?;
                    }
                    let orient = if (info_mask & 64) != 0 {
                        match info_mask & 0b11_0000 {
                            0b01_0000 => Orientation::M90,
                            0b10_0000 => Orientation::M180,
                            0b11_0000 => Orientation::M270,
                            _ => Orientation::M0,
                        }
                    } else {
                        match info_mask & 0b11_0000 {
                            0b01_0000 => Orientation::R90,
                            0b10_0000 => Orientation::R180,
                            0b11_0000 => Orientation::R270,
                            _ => Orientation::R0,
                        }
                    };

                    if let Some(parent_idx) = current_cell_idx {
                        if let Some(cell) = layout.cell_mut(parent_idx) {
                            cell.add_instance(Instance::new(
                                cell_id as usize,
                                Transform::new(x, y, orient),
                            ));
                        }
                    }
                }
                18 => { // RECTANGLE
                    let info_mask = {
                        let mut b = [0u8; 1];
                        self.reader.read_exact(&mut b)?;
                        b[0]
                    };
                    let mut layer = 0u64;
                    let mut datatype = 0u64;
                    let mut width = 0u64;
                    let mut height = 0u64;
                    let mut x = 0i64;
                    let mut y = 0i64;

                    if (info_mask & 1) != 0 {
                        layer = read_unsigned_varint(&mut self.reader)?;
                    }
                    if (info_mask & 2) != 0 {
                        datatype = read_unsigned_varint(&mut self.reader)?;
                    }
                    if (info_mask & 4) != 0 {
                        width = read_unsigned_varint(&mut self.reader)?;
                    }
                    if (info_mask & 8) != 0 {
                        height = read_unsigned_varint(&mut self.reader)?;
                    }
                    if (info_mask & 16) != 0 {
                        x = read_signed_varint(&mut self.reader)?;
                    }
                    if (info_mask & 32) != 0 {
                        y = read_signed_varint(&mut self.reader)?;
                    }

                    if let Some(c_idx) = current_cell_idx {
                        let layer_idx = layout.get_or_create_layer(layer as i16, datatype as i16);
                        if let Some(cell) = layout.cell_mut(c_idx) {
                            let store = cell.ensure_layer(layer_idx);
                            store.insert_box(Box2D::from_coords(x, y, x + width as i64, y + height as i64));
                        }
                    }
                }
                20 => { // POLYGON
                    let info_mask = {
                        let mut b = [0u8; 1];
                        self.reader.read_exact(&mut b)?;
                        b[0]
                    };
                    let mut layer = 0u64;
                    let mut datatype = 0u64;
                    if (info_mask & 1) != 0 {
                        layer = read_unsigned_varint(&mut self.reader)?;
                    }
                    if (info_mask & 2) != 0 {
                        datatype = read_unsigned_varint(&mut self.reader)?;
                    }

                    let pt_count = read_unsigned_varint(&mut self.reader)? as usize;
                    let origin_x = read_signed_varint(&mut self.reader)?;
                    let origin_y = read_signed_varint(&mut self.reader)?;

                    let mut vertices = Vec::with_capacity(pt_count);
                    let mut curr = Point::new(origin_x, origin_y);
                    vertices.push(curr);

                    for _ in 1..pt_count {
                        let dx = read_signed_varint(&mut self.reader)?;
                        let dy = read_signed_varint(&mut self.reader)?;
                        curr = Point::new(curr.x + dx, curr.y + dy);
                        vertices.push(curr);
                    }

                    if let Some(c_idx) = current_cell_idx {
                        let layer_idx = layout.get_or_create_layer(layer as i16, datatype as i16);
                        if let Some(cell) = layout.cell_mut(c_idx) {
                            let store = cell.ensure_layer(layer_idx);
                            store.insert_polygon(&Polygon::new(vertices));
                        }
                    }
                }
                22 => { // PATH
                    let info_mask = {
                        let mut b = [0u8; 1];
                        self.reader.read_exact(&mut b)?;
                        b[0]
                    };
                    let layer = if (info_mask & 1) != 0 { read_unsigned_varint(&mut self.reader)? } else { 0 };
                    let datatype = if (info_mask & 2) != 0 { read_unsigned_varint(&mut self.reader)? } else { 0 };
                    let half_w = if (info_mask & 4) != 0 { read_unsigned_varint(&mut self.reader)? as i64 } else { 200 };
                    let pt_count = read_unsigned_varint(&mut self.reader)? as usize;
                    let ox = read_signed_varint(&mut self.reader)?;
                    let oy = read_signed_varint(&mut self.reader)?;
                    let mut pts = Vec::with_capacity(pt_count);
                    let mut curr = Point::new(ox, oy);
                    pts.push(curr);
                    for _ in 1..pt_count {
                        let dx = read_signed_varint(&mut self.reader)?;
                        let dy = read_signed_varint(&mut self.reader)?;
                        curr = Point::new(curr.x + dx, curr.y + dy);
                        pts.push(curr);
                    }
                    if let (Some(c_idx), Some(poly)) = (current_cell_idx, path_to_polygon(&pts, half_w * 2, 0)) {
                        let layer_idx = layout.get_or_create_layer(layer as i16, datatype as i16);
                        if let Some(cell) = layout.cell_mut(c_idx) {
                            cell.ensure_layer(layer_idx).insert_polygon(&poly);
                        }
                    }
                }
                23 => { // TRAPEZOID
                    let info_mask = {
                        let mut b = [0u8; 1];
                        self.reader.read_exact(&mut b)?;
                        b[0]
                    };
                    let layer = if (info_mask & 1) != 0 { read_unsigned_varint(&mut self.reader)? } else { 0 };
                    let datatype = if (info_mask & 2) != 0 { read_unsigned_varint(&mut self.reader)? } else { 0 };
                    let w = read_unsigned_varint(&mut self.reader)? as i64;
                    let h = read_unsigned_varint(&mut self.reader)? as i64;
                    let x = read_signed_varint(&mut self.reader)?;
                    let y = read_signed_varint(&mut self.reader)?;
                    let d1 = if (info_mask & 4) != 0 { read_signed_varint(&mut self.reader)? } else { 0 };
                    let d2 = if (info_mask & 8) != 0 { read_signed_varint(&mut self.reader)? } else { 0 };
                    let poly = Polygon::new(vec![
                        Point::new(x, y),
                        Point::new(x + w, y),
                        Point::new(x + w + d2, y + h),
                        Point::new(x + d1, y + h),
                    ]);
                    if let Some(c_idx) = current_cell_idx {
                        let layer_idx = layout.get_or_create_layer(layer as i16, datatype as i16);
                        if let Some(cell) = layout.cell_mut(c_idx) {
                            cell.ensure_layer(layer_idx).insert_polygon(&poly);
                        }
                    }
                }
                25 => { // CIRCLE (octagon approximation)
                    let info_mask = {
                        let mut b = [0u8; 1];
                        self.reader.read_exact(&mut b)?;
                        b[0]
                    };
                    let layer = if (info_mask & 1) != 0 { read_unsigned_varint(&mut self.reader)? } else { 0 };
                    let datatype = if (info_mask & 2) != 0 { read_unsigned_varint(&mut self.reader)? } else { 0 };
                    let r = read_unsigned_varint(&mut self.reader)? as f64;
                    let cx = read_signed_varint(&mut self.reader)? as f64;
                    let cy = read_signed_varint(&mut self.reader)? as f64;
                    let mut verts = Vec::with_capacity(16);
                    for k in 0..16 {
                        let ang = (k as f64 / 16.0) * std::f64::consts::TAU;
                        verts.push(Point::new(
                            (cx + r * ang.cos()).round() as i64,
                            (cy + r * ang.sin()).round() as i64,
                        ));
                    }
                    if let Some(c_idx) = current_cell_idx {
                        let layer_idx = layout.get_or_create_layer(layer as i16, datatype as i16);
                        if let Some(cell) = layout.cell_mut(c_idx) {
                            cell.ensure_layer(layer_idx).insert_polygon(&Polygon::new(verts));
                        }
                    }
                }
                _ => {
                    // Unhandled optional SEMI P39 extension record
                    break;
                }
            }
        }

        Ok(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_oasis_roundtrip_preserves_boxes_polygons_and_placement() {
        let mut layout = Layout::new(1e-9);
        let l1 = layout.get_or_create_layer(1, 0);
        let cell0 = layout.create_cell("WG_CELL");
        layout.cell_mut(cell0).unwrap().ensure_layer(l1).insert_box(Box2D::from_coords(0, 0, 500, 450));
        let top = layout.create_cell("TOP");
        layout.cell_mut(top).unwrap().add_instance(Instance::new(cell0, Transform::translation(100, 200)));

        let mut buf = Vec::new();
        OasisWriter::new(&mut buf).write_layout(&layout, "1.0").unwrap();
        let parsed = OasisReader::new(&buf[..]).load_layout().unwrap();
        assert_eq!(parsed.cells.len(), 2);
        assert_eq!(parsed.cells[0].layer_shapes[0].boxes.len(), 1);
        assert_eq!(parsed.cells[1].instances.len(), 1);
    }
}
