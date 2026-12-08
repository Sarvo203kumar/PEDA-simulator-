use std::collections::HashMap;
use super::cell::Cell;
use crate::geometry::{Box2D, Point};

/// Physical layout text label (`GDSII RT_TEXT` / `OASIS TEXT`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextLabel {
    pub cell_index: usize,
    pub layer_idx: usize,
    pub position: Point,
    pub text: String,
}

/// Layer specification (Layer Number, Datatype).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayerInfo {
    pub layer: i16,
    pub datatype: i16,
}

impl LayerInfo {
    #[inline]
    pub const fn new(layer: i16, datatype: i16) -> Self {
        Self { layer, datatype }
    }
}

/// The top-level hierarchical layout database.
#[derive(Debug, Clone)]
pub struct Layout {
    /// Database Unit in meters (e.g., 1e-9 for 1 nm)
    pub dbu: f64,
    pub cells: Vec<Cell>,
    pub cell_map: HashMap<String, usize>,
    pub layers: Vec<LayerInfo>,
    pub layer_map: HashMap<LayerInfo, usize>,
    pub layer_names: HashMap<usize, String>,
    pub text_labels: Vec<TextLabel>,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new(1e-9) // 1 nm DBU
    }
}

impl Layout {
    pub fn new(dbu: f64) -> Self {
        Self {
            dbu,
            cells: Vec::new(),
            cell_map: HashMap::new(),
            layers: Vec::new(),
            layer_map: HashMap::new(),
            layer_names: HashMap::new(),
            text_labels: Vec::new(),
        }
    }

    /// Registers or retrieves a layer index by layer and datatype.
    pub fn get_or_create_layer(&mut self, layer: i16, datatype: i16) -> usize {
        let info = LayerInfo::new(layer, datatype);
        if let Some(&idx) = self.layer_map.get(&info) {
            idx
        } else {
            let idx = self.layers.len();
            self.layers.push(info);
            self.layer_map.insert(info, idx);
            idx
        }
    }

    /// Creates a new cell and returns its index.
    pub fn create_cell(&mut self, name: impl Into<String>) -> usize {
        let name_str = name.into();
        if let Some(&idx) = self.cell_map.get(&name_str) {
            return idx;
        }
        let idx = self.cells.len();
        self.cells.push(Cell::new(name_str.clone()));
        self.cell_map.insert(name_str, idx);
        idx
    }

    #[inline]
    pub fn cell(&self, index: usize) -> Option<&Cell> {
        self.cells.get(index)
    }

    #[inline]
    pub fn cell_mut(&mut self, index: usize) -> Option<&mut Cell> {
        self.cells.get_mut(index)
    }

    #[inline]
    pub fn cell_by_name(&self, name: &str) -> Option<usize> {
        self.cell_map.get(name).copied()
    }

    /// Finds top-level cells (cells that are not instanced by any other cell).
    pub fn top_cells(&self) -> Vec<usize> {
        let mut is_instanced = vec![false; self.cells.len()];
        for cell in &self.cells {
            for inst in &cell.instances {
                if inst.cell_index < is_instanced.len() {
                    is_instanced[inst.cell_index] = true;
                }
            }
            for arr in &cell.array_instances {
                if arr.cell_index < is_instanced.len() {
                    is_instanced[arr.cell_index] = true;
                }
            }
        }
        is_instanced
            .into_iter()
            .enumerate()
            .filter_map(|(idx, inst)| if !inst { Some(idx) } else { None })
            .collect()
    }

    /// Computes full hierarchical bounding box of a cell (including instances).
    pub fn compute_cell_bbox(&mut self, cell_idx: usize) -> Box2D {
        if let Some(cached) = self.cells[cell_idx].bbox_cache {
            return cached;
        }

        let mut bbox = self.cells[cell_idx].compute_intrinsic_bbox();

        // Collect instance references to avoid borrowing self mutably
        let instances: Vec<_> = self.cells[cell_idx].instances.clone();
        let array_instances: Vec<_> = self.cells[cell_idx].array_instances.clone();

        for inst in instances {
            let child_bbox = self.compute_cell_bbox(inst.cell_index);
            let transformed = inst.transform.apply_bbox(child_bbox);
            bbox = bbox.union(&transformed);
        }

        for arr in array_instances {
            let child_bbox = self.compute_cell_bbox(arr.cell_index);
            let arr_bbox = arr.compute_bbox(&child_bbox);
            bbox = bbox.union(&arr_bbox);
        }

        self.cells[cell_idx].bbox_cache = Some(bbox);
        bbox
    }
}
