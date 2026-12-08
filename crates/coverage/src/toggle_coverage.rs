//! # Toggle Coverage Model
//!
//! Compliant with Accellera UCIS standard:
//! - Tracks bit transitions on design ports, nets, and registers.
//! - Records both rising (`0 -> 1`) and falling (`1 -> 0`) transitions for each bit.
//! - A bit achieves full toggle coverage only when both directions have transitioned.
//! - Merges seamlessly across multiple regression seeds using logical OR aggregation.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BitToggleState {
    pub toggled_01: bool,
    pub toggled_10: bool,
    pub count_01: u64,
    pub count_10: u64,
}

impl Default for BitToggleState {
    fn default() -> Self {
        Self::new()
    }
}

impl BitToggleState {
    pub fn new() -> Self {
        Self {
            toggled_01: false,
            toggled_10: false,
            count_01: 0,
            count_10: 0,
        }
    }

    pub fn is_fully_toggled(&self) -> bool {
        self.toggled_01 && self.toggled_10
    }

    pub fn transitions_covered(&self) -> usize {
        (self.toggled_01 as usize) + (self.toggled_10 as usize)
    }

    pub fn merge(&mut self, other: &BitToggleState) {
        self.toggled_01 |= other.toggled_01;
        self.toggled_10 |= other.toggled_10;
        self.count_01 += other.count_01;
        self.count_10 += other.count_10;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalTogglePoint {
    pub signal_name: String,
    pub width: u32,
    pub bits: Vec<BitToggleState>,
}

impl SignalTogglePoint {
    pub fn new(signal_name: &str, width: u32) -> Self {
        Self {
            signal_name: signal_name.to_string(),
            width,
            bits: vec![BitToggleState::new(); width as usize],
        }
    }

    pub fn record_transition(&mut self, bit_idx: usize, from_val: u8, to_val: u8) {
        if let Some(bit) = self.bits.get_mut(bit_idx) {
            if from_val == 0 && to_val == 1 {
                bit.toggled_01 = true;
                bit.count_01 += 1;
            } else if from_val == 1 && to_val == 0 {
                bit.toggled_10 = true;
                bit.count_10 += 1;
            }
        }
    }

    pub fn covered_transitions(&self) -> usize {
        self.bits.iter().map(|b| b.transitions_covered()).sum()
    }

    pub fn total_transitions(&self) -> usize {
        self.bits.len() * 2
    }

    pub fn fully_toggled_bits(&self) -> usize {
        self.bits.iter().filter(|b| b.is_fully_toggled()).count()
    }

    pub fn coverage_percentage(&self) -> f64 {
        let total = self.total_transitions();
        if total == 0 {
            100.0
        } else {
            (self.covered_transitions() as f64 / total as f64) * 100.0
        }
    }

    pub fn merge(&mut self, other: &SignalTogglePoint) {
        for (i, other_bit) in other.bits.iter().enumerate() {
            if let Some(our_bit) = self.bits.get_mut(i) {
                our_bit.merge(other_bit);
            }
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToggleCoverageDatabase {
    pub signals: BTreeMap<String, SignalTogglePoint>,
}

impl ToggleCoverageDatabase {
    pub fn new() -> Self {
        Self {
            signals: BTreeMap::new(),
        }
    }

    pub fn register_signal(&mut self, name: &str, width: u32) {
        self.signals.insert(name.to_string(), SignalTogglePoint::new(name, width));
    }

    pub fn record_transition(&mut self, name: &str, bit_idx: usize, from_val: u8, to_val: u8) {
        if let Some(sig) = self.signals.get_mut(name) {
            sig.record_transition(bit_idx, from_val, to_val);
        }
    }

    pub fn covered_transitions(&self) -> usize {
        self.signals.values().map(|s| s.covered_transitions()).sum()
    }

    pub fn total_transitions(&self) -> usize {
        self.signals.values().map(|s| s.total_transitions()).sum()
    }

    pub fn coverage_percentage(&self) -> f64 {
        let total = self.total_transitions();
        if total == 0 {
            100.0
        } else {
            (self.covered_transitions() as f64 / total as f64) * 100.0
        }
    }

    pub fn merge(&mut self, other: &ToggleCoverageDatabase) {
        for (name, other_sig) in &other.signals {
            if let Some(our_sig) = self.signals.get_mut(name) {
                our_sig.merge(other_sig);
            } else {
                self.signals.insert(name.clone(), other_sig.clone());
            }
        }
    }
}
