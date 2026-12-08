//! 64-bit Hierarchical & O(1) Slotted Calendar Timing Wheel
//!
//! Manages discrete simulation time steps from 1 femtosecond (1e-15 s) up to days:
//! - `TimingWheel<T>`: Sparse `BTreeMap`-indexed event wheel for variable-spacing delays.
//! - `SlottedTimingWheel<T>`: Hybrid O(1) 1024-slot circular ring buffer (`granularity = 1`)
//!   with overflow `BTreeMap` promotion for far-horizon delays (> 1023 ticks ahead).

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SimTime(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventId(pub u64);

pub struct TimingWheel<T> {
    current_time: SimTime,
    wheel: BTreeMap<SimTime, Vec<(EventId, T)>>,
    next_event_id: u64,
}

impl<T> Default for TimingWheel<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> TimingWheel<T> {
    pub fn new() -> Self {
        Self {
            current_time: SimTime(0),
            wheel: BTreeMap::new(),
            next_event_id: 1,
        }
    }

    #[inline]
    pub fn current_time(&self) -> SimTime {
        self.current_time
    }

    pub fn schedule_event(&mut self, delay: u64, payload: T) -> EventId {
        let target_time = SimTime(self.current_time.0 + delay);
        let id = EventId(self.next_event_id);
        self.next_event_id += 1;

        self.wheel.entry(target_time).or_default().push((id, payload));
        id
    }

    pub fn advance_to_next_time(&mut self) -> Option<(SimTime, Vec<(EventId, T)>)> {
        if let Some((&time, _)) = self.wheel.iter().next() {
            let events = self.wheel.remove(&time).unwrap();
            self.current_time = time;
            Some((time, events))
        } else {
            None
        }
    }

    #[inline]
    pub fn has_pending_events(&self) -> bool {
        !self.wheel.is_empty()
    }
}

const RING_SLOTS: usize = 1024;
const RING_MASK: usize = RING_SLOTS - 1;
const RING_OCC_WORDS: usize = RING_SLOTS / 64;

/// High-Efficiency O(1) Slotted Calendar Timing Wheel with Overflow Promotion.
pub struct SlottedTimingWheel<T> {
    current_time: SimTime,
    tick_unit: u64,
    ring: Vec<Vec<(u64, EventId, T)>>,
    ring_occ: [u64; RING_OCC_WORDS],
    ring_pending: usize,
    cached_min_ring: Option<u64>,
    overflow: BTreeMap<u64, Vec<(EventId, T)>>,
    next_event_id: u64,
    pub total_scheduled: u64,
    pub total_dispatched: u64,
}

impl<T> Default for SlottedTimingWheel<T> {
    fn default() -> Self {
        Self::new(1)
    }
}

impl<T> SlottedTimingWheel<T> {
    /// Create a slotted timing wheel with base slot granularity `tick_unit` (minimum 1).
    pub fn new(tick_unit: u64) -> Self {
        let mut ring = Vec::with_capacity(RING_SLOTS);
        for _ in 0..RING_SLOTS {
            ring.push(Vec::new());
        }
        Self {
            current_time: SimTime(0),
            tick_unit: tick_unit.max(1),
            ring,
            ring_occ: [0; RING_OCC_WORDS],
            ring_pending: 0,
            cached_min_ring: None,
            overflow: BTreeMap::new(),
            next_event_id: 1,
            total_scheduled: 0,
            total_dispatched: 0,
        }
    }

    #[inline]
    pub fn current_time(&self) -> SimTime {
        self.current_time
    }

    #[inline]
    pub fn has_pending_events(&self) -> bool {
        self.ring_pending > 0 || !self.overflow.is_empty()
    }

    /// Inspect the earliest pending timestamp without removing events from the wheel.
    #[inline]
    pub fn peek_next_time(&self) -> Option<SimTime> {
        let earliest_ring = self.find_earliest_ring_time();
        let earliest_overflow = self.overflow.keys().next().copied();
        match (earliest_ring, earliest_overflow) {
            (Some(r), Some(o)) => Some(SimTime(r.min(o))),
            (Some(r), None) => Some(SimTime(r)),
            (None, Some(o)) => Some(SimTime(o)),
            (None, None) => None,
        }
    }

    /// Schedule an event at `current_time + delay` in O(1) if within the near-horizon window.
    pub fn schedule_event(&mut self, delay: u64, payload: T) -> EventId {
        let abs_time = self.current_time.0.saturating_add(delay);
        let id = EventId(self.next_event_id);
        self.next_event_id += 1;
        self.total_scheduled += 1;

        let cur_tick = self.current_time.0 / self.tick_unit;
        let target_tick = abs_time / self.tick_unit;
        let aligned = target_tick * self.tick_unit == abs_time;

        if aligned && target_tick >= cur_tick && (target_tick - cur_tick) < RING_SLOTS as u64 {
            let slot = (target_tick as usize) & RING_MASK;
            self.ring[slot].push((abs_time, id, payload));
            self.ring_occ[slot >> 6] |= 1u64 << (slot & 63);
            self.ring_pending += 1;
            self.cached_min_ring = Some(self.cached_min_ring.map_or(abs_time, |m| m.min(abs_time)));
        } else {
            self.overflow.entry(abs_time).or_default().push((id, payload));
        }
        id
    }

    /// Advance simulation clock to the earliest pending timestamp and pop all events at that timestamp.
    pub fn advance_to_next_time(&mut self) -> Option<(SimTime, Vec<(EventId, T)>)> {
        let earliest_ring = self.find_earliest_ring_time();
        let earliest_overflow = self.overflow.keys().next().copied();

        let next_abs = match (earliest_ring, earliest_overflow) {
            (Some(r), Some(o)) => r.min(o),
            (Some(r), None) => r,
            (None, Some(o)) => o,
            (None, None) => return None,
        };

        self.current_time = SimTime(next_abs);
        let mut out = Vec::new();

        // Drain overflow entries matching next_abs
        if let Some(mut ov) = self.overflow.remove(&next_abs) {
            out.append(&mut ov);
        }

        // Drain ring slot matching next_abs
        let target_tick = next_abs / self.tick_unit;
        let slot = (target_tick as usize) & RING_MASK;
        let bucket = &mut self.ring[slot];
        if !bucket.is_empty() {
            let mut keep = Vec::new();
            for (t, id, payload) in bucket.drain(..) {
                if t == next_abs {
                    self.ring_pending = self.ring_pending.saturating_sub(1);
                    out.push((id, payload));
                } else {
                    keep.push((t, id, payload));
                }
            }
            *bucket = keep;
            if bucket.is_empty() {
                self.ring_occ[slot >> 6] &= !(1u64 << (slot & 63));
            }
            self.cached_min_ring = None;
        }

        self.total_dispatched += out.len() as u64;
        Some((SimTime(next_abs), out))
    }

    fn find_earliest_ring_time(&self) -> Option<u64> {
        if self.ring_pending == 0 {
            return None;
        }
        if let Some(cached) = self.cached_min_ring {
            return Some(cached);
        }
        let start_slot = ((self.current_time.0 / self.tick_unit) as usize) & RING_MASK;
        let base_word = start_slot >> 6;
        let base_bit = start_slot & 63;

        let first_w = self.ring_occ[base_word] >> base_bit;
        if first_w != 0 {
            let slot = (base_word << 6) + base_bit + first_w.trailing_zeros() as usize;
            if let Some(min_t) = self.ring[slot].iter().map(|(t, _, _)| *t).min() {
                return Some(min_t);
            }
        }
        for k in 1..RING_OCC_WORDS {
            let w_idx = (base_word + k) & (RING_OCC_WORDS - 1);
            let w = self.ring_occ[w_idx];
            if w != 0 {
                let slot = (w_idx << 6) + w.trailing_zeros() as usize;
                if let Some(min_t) = self.ring[slot].iter().map(|(t, _, _)| *t).min() {
                    return Some(min_t);
                }
            }
        }
        if base_bit > 0 {
            let tail_w = self.ring_occ[base_word] & ((1u64 << base_bit) - 1);
            if tail_w != 0 {
                let slot = (base_word << 6) + tail_w.trailing_zeros() as usize;
                if let Some(min_t) = self.ring[slot].iter().map(|(t, _, _)| *t).min() {
                    return Some(min_t);
                }
            }
        }
        // Fallback linear scan if unaligned slot exists
        self.ring
            .iter()
            .flat_map(|b| b.iter().map(|(t, _, _)| *t))
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slotted_timing_wheel_o1_ring_and_overflow_ordering() {
        let mut wheel = SlottedTimingWheel::new(1);
        wheel.schedule_event(5000, "far");
        wheel.schedule_event(10, "t10_a");
        wheel.schedule_event(5, "t5");
        wheel.schedule_event(10, "t10_b");

        let (t1, e1) = wheel.advance_to_next_time().unwrap();
        assert_eq!(t1.0, 5);
        assert_eq!(e1.len(), 1);
        assert_eq!(e1[0].1, "t5");

        let (t2, e2) = wheel.advance_to_next_time().unwrap();
        assert_eq!(t2.0, 10);
        assert_eq!(e2.len(), 2);

        let (t3, e3) = wheel.advance_to_next_time().unwrap();
        assert_eq!(t3.0, 5000);
        assert_eq!(e3[0].1, "far");
        assert!(!wheel.has_pending_events());
    }
}
