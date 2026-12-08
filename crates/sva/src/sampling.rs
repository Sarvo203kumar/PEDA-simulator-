//! Preponed Region Signal Value Sampling & History
//!
//! Implements IEEE 1800-2023 § 16.5.1 Preponed value sampling semantics and
//! built-in system functions: `$sampled`, `$rose`, `$fell`, `$stable`, `$past`, and `$isunknown`.

use std::collections::HashMap;
use sim_core::logic4::Logic4Val;
use crate::ast::SvaExpr;

/// Ring buffer / history tracker for a single signal.
#[derive(Debug, Clone)]
pub struct SignalHistory {
    pub current: Logic4Val,
    pub past: Vec<Logic4Val>,
    pub max_depth: usize,
}

impl SignalHistory {
    pub fn new(initial: Logic4Val, max_depth: usize) -> Self {
        Self {
            current: initial,
            past: Vec::with_capacity(max_depth),
            max_depth,
        }
    }

    /// Pushes a new Preponed sample, sliding previous values into history.
    pub fn sample(&mut self, val: Logic4Val) {
        self.past.push(self.current);
        if self.past.len() > self.max_depth {
            self.past.remove(0);
        }
        self.current = val;
    }

    /// Access past sampled value `cycles` ticks ago.
    pub fn get_past(&self, cycles: usize) -> Logic4Val {
        if cycles == 0 {
            return self.current;
        }
        let len = self.past.len();
        if cycles <= len {
            self.past[len - cycles]
        } else {
            // Uninitialized past defaults to X
            Logic4Val::SCALAR_X
        }
    }

    #[inline]
    pub fn rose(&self) -> bool {
        self.current == Logic4Val::SCALAR_1 && self.get_past(1) == Logic4Val::SCALAR_0
    }

    #[inline]
    pub fn fell(&self) -> bool {
        self.current == Logic4Val::SCALAR_0 && self.get_past(1) == Logic4Val::SCALAR_1
    }

    #[inline]
    pub fn stable(&self) -> bool {
        self.current == self.get_past(1)
    }

    #[inline]
    pub fn is_unknown(&self) -> bool {
        self.current == Logic4Val::SCALAR_X || self.current == Logic4Val::SCALAR_Z
    }
}

/// Central database storing Preponed samples across all design signals.
#[derive(Debug, Clone, Default)]
pub struct SampledDatabase {
    signals: HashMap<String, SignalHistory>,
    max_history_depth: usize,
}

impl SampledDatabase {
    pub fn new(max_history_depth: usize) -> Self {
        Self {
            signals: HashMap::new(),
            max_history_depth: max_history_depth.max(8),
        }
    }

    /// Samples all registered signals in the Preponed region.
    pub fn sample_signal(&mut self, name: &str, val: Logic4Val) {
        let max_depth = self.max_history_depth;
        self.signals
            .entry(name.to_string())
            .or_insert_with(|| SignalHistory::new(val, max_depth))
            .sample(val);
    }

    /// Registers an initial signal value without advancing past history.
    pub fn register_signal(&mut self, name: &str, val: Logic4Val) {
        let max_depth = self.max_history_depth;
        self.signals
            .entry(name.to_string())
            .or_insert_with(|| SignalHistory::new(val, max_depth));
    }

    /// Returns the Preponed sampled value of a signal.
    pub fn get_sampled(&self, name: &str) -> Logic4Val {
        self.signals
            .get(name)
            .map(|h| h.current)
            .unwrap_or(Logic4Val::SCALAR_X)
    }

    /// `$rose(name)`: true if signal changed from 0 to 1 at this clock edge.
    pub fn rose(&self, name: &str) -> bool {
        self.signals.get(name).map(|h| h.rose()).unwrap_or(false)
    }

    /// `$fell(name)`: true if signal changed from 1 to 0 at this clock edge.
    pub fn fell(&self, name: &str) -> bool {
        self.signals.get(name).map(|h| h.fell()).unwrap_or(false)
    }

    /// `$stable(name)`: true if signal value is unchanged from previous clock edge.
    pub fn stable(&self, name: &str) -> bool {
        self.signals.get(name).map(|h| h.stable()).unwrap_or(false)
    }

    /// `$past(name, cycles)`: returns sampled value `cycles` clock cycles ago.
    pub fn past(&self, name: &str, cycles: usize) -> Logic4Val {
        self.signals
            .get(name)
            .map(|h| h.get_past(cycles))
            .unwrap_or(Logic4Val::SCALAR_X)
    }

    /// `$isunknown(name)`: true if signal is X or Z.
    pub fn is_unknown(&self, name: &str) -> bool {
        self.signals
            .get(name)
            .map(|h| h.is_unknown())
            .unwrap_or(true)
    }

    /// Evaluates a boolean/sampled expression using Preponed values.
    pub fn eval_expr(&self, expr: &SvaExpr) -> Logic4Val {
        match expr {
            SvaExpr::Literal(val) => *val,
            SvaExpr::Signal(name) => self.get_sampled(name),
            SvaExpr::Sampled(inner) => self.eval_expr(inner),
            SvaExpr::Not(inner) => {
                let v = self.eval_expr(inner);
                if v == Logic4Val::SCALAR_1 {
                    Logic4Val::SCALAR_0
                } else if v == Logic4Val::SCALAR_0 {
                    Logic4Val::SCALAR_1
                } else {
                    Logic4Val::SCALAR_X
                }
            }
            SvaExpr::And(left, right) => {
                let l = self.eval_expr(left);
                let r = self.eval_expr(right);
                if l == Logic4Val::SCALAR_0 || r == Logic4Val::SCALAR_0 {
                    Logic4Val::SCALAR_0
                } else if l == Logic4Val::SCALAR_1 && r == Logic4Val::SCALAR_1 {
                    Logic4Val::SCALAR_1
                } else {
                    Logic4Val::SCALAR_X
                }
            }
            SvaExpr::Or(left, right) => {
                let l = self.eval_expr(left);
                let r = self.eval_expr(right);
                if l == Logic4Val::SCALAR_1 || r == Logic4Val::SCALAR_1 {
                    Logic4Val::SCALAR_1
                } else if l == Logic4Val::SCALAR_0 && r == Logic4Val::SCALAR_0 {
                    Logic4Val::SCALAR_0
                } else {
                    Logic4Val::SCALAR_X
                }
            }
            SvaExpr::Eq(left, right) => {
                let l = self.eval_expr(left);
                let r = self.eval_expr(right);
                if l == Logic4Val::SCALAR_X || l == Logic4Val::SCALAR_Z
                    || r == Logic4Val::SCALAR_X || r == Logic4Val::SCALAR_Z
                {
                    Logic4Val::SCALAR_X
                } else if l == r {
                    Logic4Val::SCALAR_1
                } else {
                    Logic4Val::SCALAR_0
                }
            }
            SvaExpr::Neq(left, right) => {
                let eq = self.eval_expr(&SvaExpr::Eq(left.clone(), right.clone()));
                if eq == Logic4Val::SCALAR_1 {
                    Logic4Val::SCALAR_0
                } else if eq == Logic4Val::SCALAR_0 {
                    Logic4Val::SCALAR_1
                } else {
                    Logic4Val::SCALAR_X
                }
            }
            SvaExpr::Rose(name) => {
                if self.rose(name) {
                    Logic4Val::SCALAR_1
                } else {
                    Logic4Val::SCALAR_0
                }
            }
            SvaExpr::Fell(name) => {
                if self.fell(name) {
                    Logic4Val::SCALAR_1
                } else {
                    Logic4Val::SCALAR_0
                }
            }
            SvaExpr::Stable(name) => {
                if self.stable(name) {
                    Logic4Val::SCALAR_1
                } else {
                    Logic4Val::SCALAR_0
                }
            }
            SvaExpr::Past(name, cycles) => self.past(name, *cycles),
            SvaExpr::IsUnknown(name) => {
                if self.is_unknown(name) {
                    Logic4Val::SCALAR_1
                } else {
                    Logic4Val::SCALAR_0
                }
            }
        }
    }
}
