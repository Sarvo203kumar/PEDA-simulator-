//! Transactional Phase Staging Queue
//!
//! Enables dynamic child component instantiation during `build_phase` without borrow
//! checker conflicts on the central component arena:
//! - Requests are staged in `pending_children`
//! - Committed in batch after the parent component's `build_phase` method returns.

use crate::component_arena::{ComponentArena, ComponentId};

pub struct ChildCreationRequest {
    pub parent_id: ComponentId,
    pub name: String,
}

pub struct TransactionalPhaseContext {
    pending_children: Vec<ChildCreationRequest>,
}

impl Default for TransactionalPhaseContext {
    fn default() -> Self {
        Self::new()
    }
}

impl TransactionalPhaseContext {
    pub fn new() -> Self {
        Self {
            pending_children: Vec::new(),
        }
    }

    /// Stages child component creation to be committed after current phase method.
    pub fn stage_child(&mut self, parent_id: ComponentId, name: &str) {
        self.pending_children.push(ChildCreationRequest {
            parent_id,
            name: name.to_string(),
        });
    }

    /// Commits all pending child creation requests into the component arena.
    /// Returns the list of created ComponentIds.
    pub fn commit_staged_creations(
        &mut self,
        arena: &mut ComponentArena,
    ) -> Vec<ComponentId> {
        let mut committed = Vec::with_capacity(self.pending_children.len());
        for req in self.pending_children.drain(..) {
            if let Some(child_id) = arena.insert_child(req.parent_id, &req.name) {
                committed.push(child_id);
            }
        }
        committed
    }
}
