use super::shapes::ShapeStore;
use super::instance::{Instance, ArrayInstance};
use crate::geometry::Box2D;

/// A Cell (or Struct/Macro) in the hierarchical layout.
#[derive(Debug, Clone, Default)]
pub struct Cell {
    pub name: String,
    /// Shape stores indexed by layer id
    pub layer_shapes: Vec<ShapeStore>,
    pub instances: Vec<Instance>,
    pub array_instances: Vec<ArrayInstance>,
    pub bbox_cache: Option<Box2D>,
}

impl Cell {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            layer_shapes: Vec::new(),
            instances: Vec::new(),
            array_instances: Vec::new(),
            bbox_cache: None,
        }
    }

    /// Ensures the layer shape store exists for this layer index.
    pub fn ensure_layer(&mut self, layer_idx: usize) -> &mut ShapeStore {
        if self.layer_shapes.len() <= layer_idx {
            self.layer_shapes.resize_with(layer_idx + 1, ShapeStore::new);
        }
        &mut self.layer_shapes[layer_idx]
    }

    #[inline]
    pub fn add_instance(&mut self, inst: Instance) {
        self.instances.push(inst);
        self.bbox_cache = None;
    }

    #[inline]
    pub fn add_array_instance(&mut self, arr: ArrayInstance) {
        self.array_instances.push(arr);
        self.bbox_cache = None;
    }

    /// Computes local intrinsic bounding box (excluding child instances).
    pub fn compute_intrinsic_bbox(&self) -> Box2D {
        let mut bbox = Box2D::default();
        let mut first = true;

        for store in &self.layer_shapes {
            if store.total_shapes() == 0 {
                continue;
            }
            let store_bbox = store.compute_bbox();
            if first {
                bbox = store_bbox;
                first = false;
            } else {
                bbox = bbox.union(&store_bbox);
            }
        }

        bbox
    }
}
