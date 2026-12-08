//! Staged Netlist Engine with In-Place NBA Commit
//!
//! Provides immutable slice access in the Active simulation region,
//! stages Non-Blocking Assignments (NBA) to deferred update buffers,
//! and commits updates in-place during the NBA region, eliminating 2-cycle state reversion.

use std::collections::HashMap;

use crate::logic4::Logic4Val;
use crate::wide_logic4::WideLogic4Val;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FlatNetId(pub u32);

pub struct StagedNetlistEngine {
    current_values: Vec<Logic4Val>,
    nba_staging: Vec<(FlatNetId, Logic4Val)>,
    wide_values: HashMap<FlatNetId, WideLogic4Val>,
    wide_nba_staging: Vec<(FlatNetId, WideLogic4Val)>,
}

impl StagedNetlistEngine {
    pub fn new(capacity: usize) -> Self {
        Self {
            current_values: vec![Logic4Val::SCALAR_X; capacity],
            nba_staging: Vec::with_capacity(capacity / 4),
            wide_values: HashMap::new(),
            wide_nba_staging: Vec::new(),
        }
    }

    #[inline]
    pub fn read_net(&self, net: FlatNetId) -> Logic4Val {
        self.current_values[net.0 as usize]
    }

    #[inline]
    pub fn current_values(&self) -> &[Logic4Val] {
        &self.current_values
    }

    #[inline]
    pub fn stage_nba_update(&mut self, net: FlatNetId, val: Logic4Val) {
        self.nba_staging.push((net, val));
    }

    /// Commits all staged updates directly into `current_values` in-place.
    /// Returns the number of net values that actually changed.
    pub fn commit_nba_updates(&mut self) -> usize {
        let mut changed_count = 0;
        for (net, val) in self.nba_staging.drain(..) {
            let idx = net.0 as usize;
            if idx < self.current_values.len() && self.current_values[idx] != val {
                self.current_values[idx] = val;
                changed_count += 1;
            }
        }
        for (net, wval) in self.wide_nba_staging.drain(..) {
            let idx = net.0 as usize;
            let low = wval.low64();
            if idx < self.current_values.len() {
                self.current_values[idx] = low;
            }
            let changed = match self.wide_values.get(&net) {
                Some(prev) => prev != &wval,
                None => true,
            };
            if changed {
                self.wide_values.insert(net, wval);
                changed_count += 1;
            }
        }
        changed_count
    }

    /// Commits all staged updates directly into `current_values` in-place and increments toggle counts.
    pub fn commit_nba_with_toggles(&mut self, toggle_counts: &mut [u64]) -> usize {
        let mut changed_count = 0;
        for (net, val) in self.nba_staging.drain(..) {
            let idx = net.0 as usize;
            if idx < self.current_values.len() && self.current_values[idx] != val {
                let prev = self.current_values[idx];
                self.current_values[idx] = val;
                if let Some(cnt) = toggle_counts.get_mut(idx) {
                    let toggled_bits = (prev.aval ^ val.aval) | (prev.bval ^ val.bval);
                    *cnt += toggled_bits.count_ones() as u64;
                }
                changed_count += 1;
            }
        }
        for (net, wval) in self.wide_nba_staging.drain(..) {
            let idx = net.0 as usize;
            let low = wval.low64();
            if idx < self.current_values.len() {
                let prev = self.current_values[idx];
                self.current_values[idx] = low;
                if let Some(cnt) = toggle_counts.get_mut(idx) {
                    let toggled_bits = (prev.aval ^ low.aval) | (prev.bval ^ low.bval);
                    *cnt += toggled_bits.count_ones() as u64;
                }
            }
            let changed = match self.wide_values.get(&net) {
                Some(prev) => prev != &wval,
                None => true,
            };
            if changed {
                self.wide_values.insert(net, wval);
                changed_count += 1;
            }
        }
        changed_count
    }

    #[inline]
    pub fn pending_nba_len(&self) -> usize {
        self.nba_staging.len()
    }

    #[inline]
    pub fn set_active_direct(&mut self, net: FlatNetId, val: Logic4Val) -> bool {
        let idx = net.0 as usize;
        if idx < self.current_values.len() && self.current_values[idx] != val {
            self.current_values[idx] = val;
            true
        } else {
            false
        }
    }

    pub fn read_wide_net(&self, net: FlatNetId, width: u32) -> WideLogic4Val {
        if let Some(w) = self.wide_values.get(&net) {
            if w.width == width {
                return w.clone();
            }
            let mut resized = w.clone();
            resized.width = width.max(1);
            resized.truncate();
            return resized;
        }
        let low = self
            .current_values
            .get(net.0 as usize)
            .copied()
            .unwrap_or(Logic4Val::SCALAR_X);
        if low == Logic4Val::SCALAR_X && width > 64 {
            WideLogic4Val::all_x(width)
        } else {
            WideLogic4Val::from_logic4(low, width)
        }
    }

    pub fn set_wide_direct(&mut self, net: FlatNetId, mut val: WideLogic4Val) -> bool {
        val.truncate();
        let idx = net.0 as usize;
        let low = val.low64();
        if idx < self.current_values.len() {
            self.current_values[idx] = low;
        }
        let changed = match self.wide_values.get(&net) {
            Some(prev) => prev != &val,
            None => true,
        };
        if changed {
            self.wide_values.insert(net, val);
        }
        changed
    }

    pub fn stage_wide_nba(&mut self, net: FlatNetId, mut val: WideLogic4Val) {
        val.truncate();
        self.wide_nba_staging.push((net, val));
    }
}
