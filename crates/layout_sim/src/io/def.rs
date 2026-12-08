//! # DEF 5.8 (Design Exchange Format) Parser, Serializer & Hierarchy Builder
//! Implements IEEE / Cadence standard DEF 5.8 for physical design netlists, standard cell placements,
//! routing segments, die boundaries, and full hierarchical synthesis into `Layout`.

use std::fmt::Write as FmtWrite;
use crate::geometry::{Point, Box2D, Orientation, Transform};
use crate::database::{Layout, Instance};
use super::lef::LefLibrary;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefOrientation {
    N,   // North (R0)
    S,   // South (R180)
    W,   // West (R90)
    E,   // East (R270)
    FN,  // Flipped North (MY)
    FS,  // Flipped South (MX)
    FW,  // Flipped West
    FE,  // Flipped East
}

impl Default for DefOrientation {
    fn default() -> Self {
        DefOrientation::N
    }
}

impl DefOrientation {
    pub fn from_str(s: &str) -> Self {
        match s {
            "N" => DefOrientation::N,
            "S" => DefOrientation::S,
            "W" => DefOrientation::W,
            "E" => DefOrientation::E,
            "FN" => DefOrientation::FN,
            "FS" => DefOrientation::FS,
            "FW" => DefOrientation::FW,
            "FE" => DefOrientation::FE,
            _ => DefOrientation::N,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            DefOrientation::N => "N",
            DefOrientation::S => "S",
            DefOrientation::W => "W",
            DefOrientation::E => "E",
            DefOrientation::FN => "FN",
            DefOrientation::FS => "FS",
            DefOrientation::FW => "FW",
            DefOrientation::FE => "FE",
        }
    }
    pub fn to_orientation(&self) -> Orientation {
        match self {
            DefOrientation::N => Orientation::R0,
            DefOrientation::W => Orientation::R90,
            DefOrientation::S => Orientation::R180,
            DefOrientation::E => Orientation::R270,
            DefOrientation::FN => Orientation::M0,
            DefOrientation::FW => Orientation::M90,
            DefOrientation::FS => Orientation::M180,
            DefOrientation::FE => Orientation::M270,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefPlacementStatus {
    Placed,
    Fixed,
    Unplaced,
    Cover,
}

impl Default for DefPlacementStatus {
    fn default() -> Self {
        DefPlacementStatus::Placed
    }
}

#[derive(Debug, Clone, Default)]
pub struct DefComponent {
    pub name: String,
    pub macro_name: String,
    pub placement: Point,
    pub orientation: DefOrientation,
    pub status: DefPlacementStatus,
}

#[derive(Debug, Clone, Default)]
pub struct DefRouteSegment {
    pub layer: String,
    pub layer_idx: usize,
    pub points: Vec<Point>,
    pub width: i64,
}

#[derive(Debug, Clone, Default)]
pub struct DefNet {
    pub name: String,
    pub connections: Vec<(String, String)>, // (component_name, pin_name)
    pub routes: Vec<DefRouteSegment>,
}

#[derive(Debug, Clone, Default)]
pub struct DefPin {
    pub name: String,
    pub net_name: String,
    pub layer: String,
    pub placement: Point,
    pub orientation: DefOrientation,
}

#[derive(Debug, Clone)]
pub struct DefDesign {
    pub version: String,
    pub design_name: String,
    pub units_distance_microns: u32,
    pub die_area: Box2D,
    pub components: Vec<DefComponent>,
    pub nets: Vec<DefNet>,
    pub pins: Vec<DefPin>,
}

impl Default for DefDesign {
    fn default() -> Self {
        Self {
            version: "5.8".to_string(),
            design_name: "top".to_string(),
            units_distance_microns: 1000,
            die_area: Box2D::from_coords(0, 0, 100_000, 100_000),
            components: Vec::new(),
            nets: Vec::new(),
            pins: Vec::new(),
        }
    }
}

impl DefDesign {
    pub fn new(design_name: impl Into<String>) -> Self {
        Self {
            design_name: design_name.into(),
            ..Default::default()
        }
    }

    /// Converts this DEF design and associated LEF library into a concrete hierarchical `Layout`.
    pub fn to_layout(&self, lef: &LefLibrary) -> Layout {
        let dbu = 1.0 / (self.units_distance_microns as f64 * 1e6);
        let mut layout = Layout::new(dbu);
        // Reserve Layer 0 (0/0) for substrate / DIEAREA boundary before macro layers allocate indices.
        let sub_layer = layout.get_or_create_layer(0, 0);
        layout.layer_names.insert(sub_layer, "diearea".to_string());

        // 1. Populate standard cell macro definitions from LEF
        lef.populate_layout_cells(&mut layout);

        // 2. Create the top cell for the design
        let top_idx = layout.create_cell(self.design_name.clone());

        // Add DIEAREA boundary on Substrate layer (0/0)
        {
            let top_cell = layout.cell_mut(top_idx).unwrap();
            let boundary_shapes = top_cell.ensure_layer(sub_layer);
            boundary_shapes.insert_box(self.die_area);
        }

        // 3. Add components as instances (preserving DEF orientation)
        for comp in &self.components {
            if let Some(cell_idx) = layout.cell_by_name(&comp.macro_name) {
                let tf = Transform::new(
                    comp.placement.x,
                    comp.placement.y,
                    comp.orientation.to_orientation(),
                );
                let inst = Instance::new(cell_idx, tf);
                let top_cell = layout.cell_mut(top_idx).unwrap();
                top_cell.add_instance(inst);
            }
        }

        // 4. Add net routing segments into shape stores (reconciled with LEF layers)
        for net in &self.nets {
            for seg in &net.routes {
                let layer_idx = if !seg.layer.is_empty() {
                    lef.resolve_layer_index(&mut layout, &seg.layer, seg.layer_idx as i16 + 4)
                } else {
                    layout.get_or_create_layer(seg.layer_idx as i16 + 4, 0)
                };
                let half_w = (seg.width / 2).max(10);
                for w in seg.points.windows(2) {
                    let p1 = w[0];
                    let p2 = w[1];
                    let bbox = Box2D::from_coords(
                        p1.x.min(p2.x) - half_w,
                        p1.y.min(p2.y) - half_w,
                        p1.x.max(p2.x) + half_w,
                        p1.y.max(p2.y) + half_w,
                    );
                    let top_cell = layout.cell_mut(top_idx).unwrap();
                    let shape_store = top_cell.ensure_layer(layer_idx);
                    shape_store.insert_box(bbox);
                }
            }
        }

        layout
    }

    /// Serializes this design to valid ASCII DEF 5.8 format.
    pub fn to_def_string(&self) -> String {
        let mut out = String::new();
        writeln!(out, "VERSION {} ;", self.version).unwrap();
        writeln!(out, "DIVIDERCHAR \"/\" ;").unwrap();
        writeln!(out, "BUSBITCHARS \"[]\" ;").unwrap();
        writeln!(out, "DESIGN {} ;", self.design_name).unwrap();
        writeln!(out, "UNITS DISTANCE MICRONS {} ;", self.units_distance_microns).unwrap();
        writeln!(out, "DIEAREA ( {} {} ) ( {} {} ) ;",
            self.die_area.min.x, self.die_area.min.y,
            self.die_area.max.x, self.die_area.max.y).unwrap();

        // Components
        writeln!(out, "COMPONENTS {} ;", self.components.len()).unwrap();
        for c in &self.components {
            let status_str = match c.status {
                DefPlacementStatus::Placed => "PLACED",
                DefPlacementStatus::Fixed => "FIXED",
                DefPlacementStatus::Unplaced => "UNPLACED",
                DefPlacementStatus::Cover => "COVER",
            };
            writeln!(out, "  - {} {} + {} ( {} {} ) {} ;",
                c.name, c.macro_name, status_str,
                c.placement.x, c.placement.y, c.orientation.as_str()).unwrap();
        }
        writeln!(out, "END COMPONENTS").unwrap();

        // Pins
        if !self.pins.is_empty() {
            writeln!(out, "PINS {} ;", self.pins.len()).unwrap();
            for p in &self.pins {
                writeln!(out, "  - {} + NET {} + LAYER {} + PLACED ( {} {} ) {} ;",
                    p.name, p.net_name, p.layer, p.placement.x, p.placement.y, p.orientation.as_str()).unwrap();
            }
            writeln!(out, "END PINS").unwrap();
        }

        // Nets
        writeln!(out, "NETS {} ;", self.nets.len()).unwrap();
        for net in &self.nets {
            write!(out, "  - {}", net.name).unwrap();
            for (comp, pin) in &net.connections {
                write!(out, " ( {} {} )", comp, pin).unwrap();
            }
            if !net.routes.is_empty() {
                for r in &net.routes {
                    write!(out, " + ROUTED {}", r.layer).unwrap();
                    for pt in &r.points {
                        write!(out, " ( {} {} )", pt.x, pt.y).unwrap();
                    }
                }
            }
            writeln!(out, " ;").unwrap();
        }
        writeln!(out, "END NETS").unwrap();
        writeln!(out, "END DESIGN").unwrap();
        out
    }
}

pub struct DefParser;

impl DefParser {
    pub fn parse(content: &str) -> Result<DefDesign, String> {
        let mut design = DefDesign::default();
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
                        design.version = tokens[i + 1].trim_end_matches(';').to_string();
                        i += 2;
                        continue;
                    }
                }
                "DESIGN" => {
                    if i + 1 < tokens.len() {
                        design.design_name = tokens[i + 1].trim_end_matches(';').to_string();
                        i += 2;
                        continue;
                    }
                }
                "UNITS" => {
                    if i + 3 < tokens.len() && tokens[i + 1] == "DISTANCE" && tokens[i + 2] == "MICRONS" {
                        if let Ok(u) = tokens[i + 3].trim_end_matches(';').parse::<u32>() {
                            design.units_distance_microns = u;
                        }
                        i += 4;
                        continue;
                    }
                }
                "DIEAREA" => {
                    let mut coords = Vec::new();
                    i += 1;
                    while i < tokens.len() && tokens[i] != ";" {
                        if let Ok(c) = tokens[i].trim_matches(|p| p == '(' || p == ')').parse::<i64>() {
                            coords.push(c);
                        }
                        i += 1;
                    }
                    if coords.len() >= 4 {
                        design.die_area = Box2D::from_coords(
                            coords[0], coords[1],
                            coords[2], coords[3],
                        );
                    }
                }
                "COMPONENTS" => {
                    i += 1;
                    while i < tokens.len() && tokens[i] != "END" {
                        if tokens[i] == "-" && i + 2 < tokens.len() {
                            let comp_name = tokens[i + 1].to_string();
                            let macro_name = tokens[i + 2].to_string();
                            i += 3;

                            let mut comp = DefComponent {
                                name: comp_name,
                                macro_name,
                                ..Default::default()
                            };

                            while i < tokens.len() && tokens[i] != ";" && tokens[i] != "END" {
                                if tokens[i] == "+" {
                                    i += 1;
                                    continue;
                                }
                                match tokens[i] {
                                    "PLACED" | "FIXED" | "UNPLACED" | "COVER" => {
                                        comp.status = match tokens[i] {
                                            "FIXED" => DefPlacementStatus::Fixed,
                                            "UNPLACED" => DefPlacementStatus::Unplaced,
                                            "COVER" => DefPlacementStatus::Cover,
                                            _ => DefPlacementStatus::Placed,
                                        };
                                        i += 1;
                                        let mut nums = Vec::new();
                                        while i < tokens.len() && tokens[i] != ";" && tokens[i] != "END" && !tokens[i].starts_with('+') {
                                            let clean = tokens[i].trim_matches(|p| p == '(' || p == ')');
                                            if let Ok(v) = clean.parse::<i64>() {
                                                nums.push(v);
                                            } else if !tokens[i].contains('(') && !tokens[i].contains(')') {
                                                comp.orientation = DefOrientation::from_str(tokens[i].trim_end_matches(';'));
                                            }
                                            i += 1;
                                            if nums.len() == 2 && comp.orientation != DefOrientation::N {
                                                break;
                                            }
                                        }
                                        if nums.len() >= 2 {
                                            comp.placement = Point::new(nums[0], nums[1]);
                                        }
                                        continue;
                                    }
                                    _ => {}
                                }
                                i += 1;
                            }
                            design.components.push(comp);
                            if i < tokens.len() && tokens[i] == ";" {
                                i += 1;
                            }
                            continue;
                        }
                        if tokens[i] == "END" {
                            break;
                        }
                        i += 1;
                    }
                    if i < tokens.len() && tokens[i] == "END" {
                        if i + 1 < tokens.len() && tokens[i + 1] == "COMPONENTS" {
                            i += 2;
                        } else {
                            i += 1;
                        }
                        continue;
                    }
                }
                "NETS" => {
                    i += 1;
                    while i < tokens.len() && tokens[i] != "END" {
                        if tokens[i] == "-" && i + 1 < tokens.len() {
                            let net_name = tokens[i + 1].to_string();
                            i += 2;
                            let mut net = DefNet {
                                name: net_name,
                                ..Default::default()
                            };

                            while i < tokens.len() && tokens[i] != ";" && tokens[i] != "END" {
                                if tokens[i] == "(" && i + 2 < tokens.len() {
                                    let comp = tokens[i + 1].to_string();
                                    let pin = tokens[i + 2].trim_matches(|p| p == '(' || p == ')').to_string();
                                    net.connections.push((comp, pin));
                                    i += 3;
                                    while i < tokens.len() && tokens[i] == ")" {
                                        i += 1;
                                    }
                                    continue;
                                }
                                if tokens[i] == "+ROUTED" || tokens[i] == "ROUTED" || (tokens[i] == "+" && i + 1 < tokens.len() && tokens[i + 1] == "ROUTED") {
                                    if tokens[i] == "+" {
                                        i += 1;
                                    }
                                    if i + 1 < tokens.len() {
                                        let layer = tokens[i + 1].to_string();
                                        let layer_idx = layer.trim_start_matches(|c: char| !c.is_numeric()).parse::<usize>().unwrap_or(2);
                                        i += 2;
                                        let mut seg = DefRouteSegment {
                                            layer,
                                            layer_idx,
                                            points: Vec::new(),
                                            width: 40,
                                        };

                                        let mut current_pt = Vec::new();
                                        while i < tokens.len() && tokens[i] != ";" && tokens[i] != "END" && !tokens[i].starts_with('+') {
                                            let clean = tokens[i].trim_matches(|p| p == '(' || p == ')');
                                            if let Ok(v) = clean.parse::<i64>() {
                                                current_pt.push(v);
                                                if current_pt.len() == 2 {
                                                    seg.points.push(Point::new(current_pt[0], current_pt[1]));
                                                    current_pt.clear();
                                                }
                                            }
                                            i += 1;
                                        }
                                        net.routes.push(seg);
                                        continue;
                                    }
                                }
                                i += 1;
                            }
                            design.nets.push(net);
                            if i < tokens.len() && tokens[i] == ";" {
                                i += 1;
                            }
                            continue;
                        }
                        if tokens[i] == "END" {
                            break;
                        }
                        i += 1;
                    }
                    if i < tokens.len() && tokens[i] == "END" {
                        if i + 1 < tokens.len() && tokens[i + 1] == "NETS" {
                            i += 2;
                        } else {
                            i += 1;
                        }
                        continue;
                    }
                }
                _ => {}
            }
            i += 1;
        }

        Ok(design)
    }
}
