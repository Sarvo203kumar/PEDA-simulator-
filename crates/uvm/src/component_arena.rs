//! Generational Component Arena (`SlotMap`)
//!
//! Manages the UVM component hierarchy as an index-based entity tree,
//! eliminating cyclic `Rc<RefCell<T>>` overhead and preventing ABA index reuse hazards.

use slotmap::{new_key_type, SlotMap};

new_key_type! {
    pub struct ComponentId;
}

pub struct UvmNode {
    pub name: String,
    pub parent: Option<ComponentId>,
    pub children: Vec<ComponentId>,
}

pub struct ComponentArena {
    nodes: SlotMap<ComponentId, UvmNode>,
}

impl Default for ComponentArena {
    fn default() -> Self {
        Self::new()
    }
}

impl ComponentArena {
    pub fn new() -> Self {
        Self {
            nodes: SlotMap::with_key(),
        }
    }

    pub fn insert_root(&mut self, name: &str) -> ComponentId {
        self.nodes.insert(UvmNode {
            name: name.to_string(),
            parent: None,
            children: Vec::new(),
        })
    }

    pub fn insert_child(&mut self, parent_id: ComponentId, name: &str) -> Option<ComponentId> {
        if !self.nodes.contains_key(parent_id) {
            return None;
        }

        let child_id = self.nodes.insert(UvmNode {
            name: name.to_string(),
            parent: Some(parent_id),
            children: Vec::new(),
        });

        if let Some(parent_node) = self.nodes.get_mut(parent_id) {
            parent_node.children.push(child_id);
        }

        Some(child_id)
    }

    pub fn get_node(&self, id: ComponentId) -> Option<&UvmNode> {
        self.nodes.get(id)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}
