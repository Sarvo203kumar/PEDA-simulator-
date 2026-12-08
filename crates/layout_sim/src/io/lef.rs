//! # LEF 5.8 (Library Exchange Format) Parser & Data Structures
//! Implements IEEE / Cadence standard LEF 5.8 parsing for standard cell libraries,
//! macros, metal layers, pins, and obstructions.

use std::collections::HashMap;
use crate::geometry::{Point, Box2D, Polygon};
use crate::database::Layout;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LefPinDirection {
    Input,
    Output,
    Inout,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LefPinUse {
    Signal,
    Power,
    Ground,
    Clock,
    Unknown,
}

#[derive(Debug, Clone, Default)]
pub struct LefPort {
    pub layer: String,
    pub layer_idx: usize,
    pub rectangles: Vec<Box2D>,
    pub polygons: Vec<Polygon>,
}

#[derive(Debug, Clone, Default)]
pub struct LefPin {
    pub name: String,
    pub direction: LefPinDirection,
    pub use_type: LefPinUse,
    pub ports: Vec<LefPort>,
}

impl Default for LefPinDirection {
    fn default() -> Self {
        LefPinDirection::Unknown
    }
}

impl Default for LefPinUse {
    fn default() -> Self {
        LefPinUse::Unknown
    }
}

#[derive(Debug, Clone, Default)]
pub struct LefMacro {
    pub name: String,
    pub class: String,
    pub origin: Point,
    pub size_microns: (f64, f64),
    pub symmetry: Vec<String>,
    pub pins: HashMap<String, LefPin>,
    pub obstructions: Vec<Box2D>,
}

#[derive(Debug, Clone)]
pub struct LefLayer {
    pub name: String,
    pub layer_type: String, // ROUTING, CUT, MASTERSLICE
    pub pitch: Option<f64>,
    pub width: Option<f64>,
    pub direction: Option<String>, // HORIZONTAL, VERTICAL
}

#[derive(Debug, Clone)]
pub struct LefLibrary {
    pub version: String,
    pub units_distance_microns: u32,
    pub layers: Vec<LefLayer>,
    pub macros: HashMap<String, LefMacro>,
}

impl Default for LefLibrary {
    fn default() -> Self {
        Self {
            version: "5.8".to_string(),
            units_distance_microns: 1000,
            layers: Vec::new(),
            macros: HashMap::new(),
        }
    }
}

impl LefLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolve a LEF/DEF layer name into a canonical `Layout` layer index and record its name.
    pub fn resolve_layer_index(&self, layout: &mut Layout, layer_name: &str, fallback_gds_layer: i16) -> usize {
        if let Some(pos) = self
            .layers
            .iter()
            .position(|l| l.name.eq_ignore_ascii_case(layer_name))
        {
            let gds_layer = (pos as i16) + 5; // CMOS routing layers M1=5..
            let idx = layout.get_or_create_layer(gds_layer, 0);
            layout.layer_names.insert(idx, layer_name.to_string());
            return idx;
        }
        let parsed = layer_name
            .trim_start_matches(|c: char| !c.is_numeric())
            .parse::<i16>()
            .unwrap_or(fallback_gds_layer);
        let idx = layout.get_or_create_layer(parsed, 0);
        if !layer_name.is_empty() {
            layout.layer_names.insert(idx, layer_name.to_string());
        }
        idx
    }

    /// Converts all LEF macros into layout `Cell` templates in the target `Layout`.
    pub fn populate_layout_cells(&self, layout: &mut Layout) {
        for (macro_name, m) in &self.macros {
            let cell_idx = layout.create_cell(macro_name.clone());
            let mut has_geom = false;
            for (_pin_name, pin) in &m.pins {
                for port in &pin.ports {
                    let layer_idx = if !port.layer.is_empty() {
                        self.resolve_layer_index(layout, &port.layer, 5)
                    } else {
                        layout.get_or_create_layer(port.layer_idx.max(1) as i16, 0)
                    };
                    let cell = layout.cell_mut(cell_idx).unwrap();
                    let shape_store = cell.ensure_layer(layer_idx);
                    for rect in &port.rectangles {
                        shape_store.insert_box(*rect);
                        has_geom = true;
                    }
                    for poly in &port.polygons {
                        shape_store.insert_polygon(poly);
                        has_geom = true;
                    }
                }
            }
            if !has_geom && (m.size_microns.0 > 0.0 && m.size_microns.1 > 0.0) {
                let u = self.units_distance_microns.max(1) as f64;
                let w = (m.size_microns.0 * u).round() as i64;
                let h = (m.size_microns.1 * u).round() as i64;
                let outline_layer = layout.get_or_create_layer(68, 0);
                let cell = layout.cell_mut(cell_idx).unwrap();
                cell.ensure_layer(outline_layer)
                    .insert_box(Box2D::from_coords(0, 0, w, h));
            }
        }
    }
}

pub struct LefParser;

impl LefParser {
    pub fn parse(content: &str) -> Result<LefLibrary, String> {
        let mut lib = LefLibrary::new();
        let tokens: Vec<&str> = content
            .lines()
            .map(|l| {
                if let Some(idx) = l.find('#') {
                    &l[..idx]
                } else {
                    l
                }
            })
            .flat_map(|l| l.split_whitespace())
            .collect();

        let mut i = 0;
        while i < tokens.len() {
            match tokens[i] {
                "VERSION" => {
                    if i + 1 < tokens.len() {
                        lib.version = tokens[i + 1].trim_end_matches(';').to_string();
                        i += 2;
                        continue;
                    }
                }
                "UNITS" => {
                    i += 1;
                    while i < tokens.len() && tokens[i] != "END" {
                        if tokens[i] == "DATABASE" && i + 2 < tokens.len() && tokens[i + 1] == "MICRONS" {
                            if let Ok(u) = tokens[i + 2].trim_end_matches(';').parse::<u32>() {
                                lib.units_distance_microns = u;
                            }
                            i += 3;
                            continue;
                        }
                        i += 1;
                    }
                    if i < tokens.len() && tokens[i] == "END" {
                        i += 1;
                    }
                }
                "LAYER" => {
                    if i + 1 < tokens.len() {
                        let layer_name = tokens[i + 1].to_string();
                        i += 2;
                        let mut layer_type = "ROUTING".to_string();
                        let mut pitch = None;
                        let mut width = None;
                        let mut direction = None;

                        while i < tokens.len() {
                            if tokens[i] == "END" && i + 1 < tokens.len() && tokens[i + 1] == layer_name {
                                i += 2;
                                break;
                            }
                            match tokens[i] {
                                "TYPE" => {
                                    if i + 1 < tokens.len() {
                                        layer_type = tokens[i + 1].trim_end_matches(';').to_string();
                                        i += 2;
                                        continue;
                                    }
                                }
                                "PITCH" => {
                                    if i + 1 < tokens.len() {
                                        pitch = tokens[i + 1].trim_end_matches(';').parse::<f64>().ok();
                                        i += 2;
                                        continue;
                                    }
                                }
                                "WIDTH" => {
                                    if i + 1 < tokens.len() {
                                        width = tokens[i + 1].trim_end_matches(';').parse::<f64>().ok();
                                        i += 2;
                                        continue;
                                    }
                                }
                                "DIRECTION" => {
                                    if i + 1 < tokens.len() {
                                        direction = Some(tokens[i + 1].trim_end_matches(';').to_string());
                                        i += 2;
                                        continue;
                                    }
                                }
                                _ => {}
                            }
                            i += 1;
                        }
                        lib.layers.push(LefLayer {
                            name: layer_name,
                            layer_type,
                            pitch,
                            width,
                            direction,
                        });
                        continue;
                    }
                }
                "MACRO" => {
                    if i + 1 < tokens.len() {
                        let macro_name = tokens[i + 1].to_string();
                        i += 2;
                        let mut m = LefMacro {
                            name: macro_name.clone(),
                            ..Default::default()
                        };

                        while i < tokens.len() {
                            if tokens[i] == "END" && i + 1 < tokens.len() && tokens[i + 1] == macro_name {
                                i += 2;
                                break;
                            }
                            match tokens[i] {
                                "CLASS" => {
                                    if i + 1 < tokens.len() {
                                        m.class = tokens[i + 1].trim_end_matches(';').to_string();
                                        i += 2;
                                        continue;
                                    }
                                }
                                "ORIGIN" => {
                                    if i + 2 < tokens.len() {
                                        let ox = tokens[i + 1].parse::<f64>().unwrap_or(0.0);
                                        let oy = tokens[i + 2].trim_end_matches(';').parse::<f64>().unwrap_or(0.0);
                                        m.origin = Point::new(
                                            (ox * lib.units_distance_microns as f64) as i64,
                                            (oy * lib.units_distance_microns as f64) as i64,
                                        );
                                        i += 3;
                                        continue;
                                    }
                                }
                                "SIZE" => {
                                    if i + 3 < tokens.len() && tokens[i + 2] == "BY" {
                                        let w = tokens[i + 1].parse::<f64>().unwrap_or(0.0);
                                        let h = tokens[i + 3].trim_end_matches(';').parse::<f64>().unwrap_or(0.0);
                                        m.size_microns = (w, h);
                                        i += 4;
                                        continue;
                                    }
                                }
                                "PIN" => {
                                    if i + 1 < tokens.len() {
                                        let pin_name = tokens[i + 1].to_string();
                                        i += 2;
                                        let mut pin = LefPin {
                                            name: pin_name.clone(),
                                            ..Default::default()
                                        };

                                        while i < tokens.len() {
                                            if tokens[i] == "END" && i + 1 < tokens.len() && tokens[i + 1] == pin_name {
                                                i += 2;
                                                break;
                                            }
                                            match tokens[i] {
                                                "DIRECTION" => {
                                                    if i + 1 < tokens.len() {
                                                        pin.direction = match tokens[i + 1].trim_end_matches(';') {
                                                            "INPUT" => LefPinDirection::Input,
                                                            "OUTPUT" => LefPinDirection::Output,
                                                            "INOUT" => LefPinDirection::Inout,
                                                            _ => LefPinDirection::Unknown,
                                                        };
                                                        i += 2;
                                                        continue;
                                                    }
                                                }
                                                "USE" => {
                                                    if i + 1 < tokens.len() {
                                                        pin.use_type = match tokens[i + 1].trim_end_matches(';') {
                                                            "SIGNAL" => LefPinUse::Signal,
                                                            "POWER" => LefPinUse::Power,
                                                            "GROUND" => LefPinUse::Ground,
                                                            "CLOCK" => LefPinUse::Clock,
                                                            _ => LefPinUse::Unknown,
                                                        };
                                                        i += 2;
                                                        continue;
                                                    }
                                                }
                                                "PORT" => {
                                                    i += 1;
                                                    let mut port = LefPort::default();
                                                    while i < tokens.len() && tokens[i] != "END" {
                                                        match tokens[i] {
                                                            "LAYER" => {
                                                                if i + 1 < tokens.len() {
                                                                    port.layer = tokens[i + 1].trim_end_matches(';').to_string();
                                                                    port.layer_idx = port.layer.trim_start_matches(|c: char| !c.is_numeric()).parse::<usize>().unwrap_or(1);
                                                                    i += 2;
                                                                    continue;
                                                                }
                                                            }
                                                            "RECT" => {
                                                                if i + 4 < tokens.len() {
                                                                    let x1 = tokens[i + 1].parse::<f64>().unwrap_or(0.0);
                                                                    let y1 = tokens[i + 2].parse::<f64>().unwrap_or(0.0);
                                                                    let x2 = tokens[i + 3].parse::<f64>().unwrap_or(0.0);
                                                                    let y2 = tokens[i + 4].trim_end_matches(';').parse::<f64>().unwrap_or(0.0);
                                                                    let u = lib.units_distance_microns as f64;
                                                                    port.rectangles.push(Box2D::from_coords(
                                                                        (x1 * u) as i64,
                                                                        (y1 * u) as i64,
                                                                        (x2 * u) as i64,
                                                                        (y2 * u) as i64,
                                                                    ));
                                                                    i += 5;
                                                                    continue;
                                                                }
                                                            }
                                                            _ => {}
                                                        }
                                                        i += 1;
                                                    }
                                                    if i < tokens.len() && tokens[i] == "END" {
                                                        i += 1;
                                                    }
                                                    pin.ports.push(port);
                                                    continue;
                                                }
                                                _ => {}
                                            }
                                            i += 1;
                                        }
                                        m.pins.insert(pin_name, pin);
                                        continue;
                                    }
                                }
                                "OBS" => {
                                    i += 1;
                                    while i < tokens.len() && tokens[i] != "END" {
                                        if tokens[i] == "RECT" && i + 4 < tokens.len() {
                                            let x1 = tokens[i + 1].parse::<f64>().unwrap_or(0.0);
                                            let y1 = tokens[i + 2].parse::<f64>().unwrap_or(0.0);
                                            let x2 = tokens[i + 3].parse::<f64>().unwrap_or(0.0);
                                            let y2 = tokens[i + 4].trim_end_matches(';').parse::<f64>().unwrap_or(0.0);
                                            let u = lib.units_distance_microns as f64;
                                            m.obstructions.push(Box2D::from_coords(
                                                (x1 * u) as i64,
                                                (y1 * u) as i64,
                                                (x2 * u) as i64,
                                                (y2 * u) as i64,
                                            ));
                                            i += 5;
                                            continue;
                                        }
                                        i += 1;
                                    }
                                    if i < tokens.len() && tokens[i] == "END" {
                                        i += 1;
                                    }
                                    continue;
                                }
                                _ => {}
                            }
                            i += 1;
                        }
                        lib.macros.insert(macro_name, m);
                        continue;
                    }
                }
                _ => {}
            }
            i += 1;
        }

        Ok(lib)
    }
}
