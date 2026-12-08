//! Hardened Generational Netlist Arena
//!
//! Provides disjoint mutable slice borrows (`get_disjoint_mut`) with three security guards:
//! 1. Index collision guard (prevents aliased `&mut` on identical index)
//! 2. Bounds check (prevents out-of-bounds memory access)
//! 3. Generational ABA guard (validates that handle generation matches slot generation)

use crate::logic4::Logic4Val;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NetId {
    pub index: u32,
    pub generation: u32,
}

pub struct NetlistArena {
    slots: Vec<Logic4Val>,
    generations: Vec<u32>,
}

impl NetlistArena {
    pub fn new(capacity: usize) -> Self {
        Self {
            slots: vec![Logic4Val::SCALAR_X; capacity],
            generations: vec![1; capacity],
        }
    }

    pub fn allocate(&mut self, initial: Logic4Val) -> NetId {
        let index = self.slots.len() as u32;
        self.slots.push(initial);
        self.generations.push(1);
        NetId { index, generation: 1 }
    }

    #[inline]
    pub fn get(&self, id: NetId) -> Option<&Logic4Val> {
        let idx = id.index as usize;
        if idx < self.slots.len() && self.generations[idx] == id.generation {
            Some(&self.slots[idx])
        } else {
            None
        }
    }

    #[inline]
    pub fn get_mut(&mut self, id: NetId) -> Option<&mut Logic4Val> {
        let idx = id.index as usize;
        if idx < self.slots.len() && self.generations[idx] == id.generation {
            Some(&mut self.slots[idx])
        } else {
            None
        }
    }

    /// Disjoint mutable borrow on two distinct arena indices.
    /// Returns None if indices collide, are out of bounds, or fail generational check.
    pub fn get_disjoint_mut(
        &mut self,
        id1: NetId,
        id2: NetId,
    ) -> Option<(&mut Logic4Val, &mut Logic4Val)> {
        // Guard 1: Index collision check
        if id1.index == id2.index {
            return None;
        }

        let len = self.slots.len();
        let idx1 = id1.index as usize;
        let idx2 = id2.index as usize;

        // Guard 2: Bounds check
        if idx1 >= len || idx2 >= len {
            return None;
        }

        // Guard 3: Generational check
        if self.generations[idx1] != id1.generation || self.generations[idx2] != id2.generation {
            return None;
        }

        // Disjoint borrow via split_at_mut
        if idx1 < idx2 {
            let (head, tail) = self.slots.split_at_mut(idx2);
            Some((&mut head[idx1], &mut tail[0]))
        } else {
            let (head, tail) = self.slots.split_at_mut(idx1);
            Some((&mut tail[0], &mut head[idx2]))
        }
    }
}
