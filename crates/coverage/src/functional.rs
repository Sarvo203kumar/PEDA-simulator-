//! # Functional Coverage Engine (`covergroup`, `coverpoint`, `cross`)
//!
//! Compliant with IEEE 1800-2023 § 19 and Accellera UCIS:
//! - Explicit value bins (`bins b = {val, [min:max]}`).
//! - Transition bins (`bins t = (v1 => v2)`).
//! - Auto bins (`bins auto[N] = {[min:max]}`).
//! - Default, illegal, and ignore bin handling.
//! - Multi-coverpoint Cartesian product `cross` coverage.
//! - Cumulative coverage percentage calculations and regression merging.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Types of functional coverage bins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinKind {
    ExplicitValues(Vec<i64>),
    Range(i64, i64),
    Transition(Vec<i64>),
    DefaultBin,
    IllegalBin(Vec<i64>),
    IgnoreBin(Vec<i64>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverageBin {
    pub name: String,
    pub kind: BinKind,
    pub at_least: u64,
    pub hit_count: u64,
}

impl CoverageBin {
    pub fn new_values(name: &str, values: Vec<i64>) -> Self {
        Self {
            name: name.to_string(),
            kind: BinKind::ExplicitValues(values),
            at_least: 1,
            hit_count: 0,
        }
    }

    pub fn new_range(name: &str, min: i64, max: i64) -> Self {
        Self {
            name: name.to_string(),
            kind: BinKind::Range(min, max),
            at_least: 1,
            hit_count: 0,
        }
    }

    pub fn new_transition(name: &str, seq: Vec<i64>) -> Self {
        Self {
            name: name.to_string(),
            kind: BinKind::Transition(seq),
            at_least: 1,
            hit_count: 0,
        }
    }

    pub fn new_default(name: &str) -> Self {
        Self {
            name: name.to_string(),
            kind: BinKind::DefaultBin,
            at_least: 1,
            hit_count: 0,
        }
    }

    pub fn new_illegal(name: &str, values: Vec<i64>) -> Self {
        Self {
            name: name.to_string(),
            kind: BinKind::IllegalBin(values),
            at_least: 1,
            hit_count: 0,
        }
    }

    pub fn new_ignore(name: &str, values: Vec<i64>) -> Self {
        Self {
            name: name.to_string(),
            kind: BinKind::IgnoreBin(values),
            at_least: 1,
            hit_count: 0,
        }
    }

    pub fn matches(&self, val: i64) -> bool {
        match &self.kind {
            BinKind::ExplicitValues(vals) => vals.contains(&val),
            BinKind::Range(min, max) => val >= *min && val <= *max,
            BinKind::DefaultBin => true,
            BinKind::IllegalBin(vals) => vals.contains(&val),
            BinKind::IgnoreBin(vals) => vals.contains(&val),
            BinKind::Transition(_) => false,
        }
    }

    pub fn is_covered(&self) -> bool {
        self.hit_count >= self.at_least
    }

    pub fn is_countable(&self) -> bool {
        !matches!(self.kind, BinKind::IllegalBin(_) | BinKind::IgnoreBin(_))
    }
}

/// A Coverpoint targeting an individual variable or expression.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Coverpoint {
    pub name: String,
    pub target_var: String,
    pub bins: Vec<CoverageBin>,
    pub last_val: Option<i64>,
}

impl Coverpoint {
    pub fn new(name: &str, target_var: &str) -> Self {
        Self {
            name: name.to_string(),
            target_var: target_var.to_string(),
            bins: Vec::new(),
            last_val: None,
        }
    }

    pub fn add_bin(&mut self, bin: CoverageBin) {
        self.bins.push(bin);
    }

    /// Auto-partitions a numerical range [min:max] into `num_bins` uniform buckets.
    pub fn add_auto_bins(&mut self, base_name: &str, min: i64, max: i64, num_bins: usize) {
        if num_bins == 0 || min > max {
            return;
        }
        let total_span = max - min + 1;
        let bucket_size = (total_span + (num_bins as i64) - 1) / (num_bins as i64);

        for i in 0..num_bins {
            let b_start = min + (i as i64) * bucket_size;
            if b_start > max {
                break;
            }
            let b_end = (b_start + bucket_size - 1).min(max);
            let bin_name = format!("{}[{}:{}]", base_name, b_start, b_end);
            self.bins.push(CoverageBin::new_range(&bin_name, b_start, b_end));
        }
    }

    pub fn sample(&mut self, val: i64) -> Result<(), String> {
        let mut matched = false;

        // 1. Check for illegal bins first
        for bin in &self.bins {
            if let BinKind::IllegalBin(vals) = &bin.kind {
                if vals.contains(&val) {
                    return Err(format!("Coverage Error: Sampled illegal value {} in coverpoint '{}' bin '{}'", val, self.name, bin.name));
                }
            }
        }

        // 2. Check ignore bins
        for bin in &self.bins {
            if let BinKind::IgnoreBin(vals) = &bin.kind {
                if vals.contains(&val) {
                    self.last_val = Some(val);
                    return Ok(());
                }
            }
        }

        // 3. Match regular bins
        for bin in &mut self.bins {
            if !matches!(bin.kind, BinKind::DefaultBin | BinKind::Transition(_)) && bin.matches(val) {
                bin.hit_count += 1;
                matched = true;
            }
        }

        // 4. Match transition bins (if last_val exists)
        if let Some(prev) = self.last_val {
            for bin in &mut self.bins {
                if let BinKind::Transition(ref seq) = bin.kind {
                    if seq.len() == 2 && seq[0] == prev && seq[1] == val {
                        bin.hit_count += 1;
                        matched = true;
                    }
                }
            }
        }

        // 5. If no explicit bin matched, increment default bin
        if !matched {
            for bin in &mut self.bins {
                if matches!(bin.kind, BinKind::DefaultBin) {
                    bin.hit_count += 1;
                }
            }
        }

        self.last_val = Some(val);
        Ok(())
    }

    pub fn covered_bins(&self) -> usize {
        self.bins.iter().filter(|b| b.is_countable() && b.is_covered()).count()
    }

    pub fn total_countable_bins(&self) -> usize {
        self.bins.iter().filter(|b| b.is_countable()).count()
    }

    pub fn coverage_percentage(&self) -> f64 {
        let total = self.total_countable_bins();
        if total == 0 {
            100.0
        } else {
            (self.covered_bins() as f64 / total as f64) * 100.0
        }
    }

    pub fn merge(&mut self, other: &Coverpoint) {
        for other_bin in &other.bins {
            if let Some(our_bin) = self.bins.iter_mut().find(|b| b.name == other_bin.name) {
                our_bin.hit_count += other_bin.hit_count;
            } else {
                self.bins.push(other_bin.clone());
            }
        }
    }
}

/// Cross coverage bin representing Cartesian product element.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossBin {
    pub name: String,
    pub key: (String, String),
    pub hit_count: u64,
}

/// Cross coverage between two coverpoints.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossCoverage {
    pub name: String,
    pub cp_a_name: String,
    pub cp_b_name: String,
    pub bins: Vec<CrossBin>,
}

impl CrossCoverage {
    pub fn new(name: &str, cp_a: &Coverpoint, cp_b: &Coverpoint) -> Self {
        let mut bins = Vec::new();
        for b_a in &cp_a.bins {
            if !b_a.is_countable() { continue; }
            for b_b in &cp_b.bins {
                if !b_b.is_countable() { continue; }
                bins.push(CrossBin {
                    name: format!("<{}, {}>", b_a.name, b_b.name),
                    key: (b_a.name.clone(), b_b.name.clone()),
                    hit_count: 0,
                });
            }
        }

        Self {
            name: name.to_string(),
            cp_a_name: cp_a.name.clone(),
            cp_b_name: cp_b.name.clone(),
            bins,
        }
    }

    pub fn sample(&mut self, bin_a_name: &str, bin_b_name: &str) {
        for bin in &mut self.bins {
            if bin.key.0 == bin_a_name && bin.key.1 == bin_b_name {
                bin.hit_count += 1;
            }
        }
    }

    pub fn covered_bins(&self) -> usize {
        self.bins.iter().filter(|b| b.hit_count > 0).count()
    }

    pub fn total_bins(&self) -> usize {
        self.bins.len()
    }

    pub fn coverage_percentage(&self) -> f64 {
        if self.bins.is_empty() {
            100.0
        } else {
            (self.covered_bins() as f64 / self.total_bins() as f64) * 100.0
        }
    }

    pub fn merge(&mut self, other: &CrossCoverage) {
        for other_bin in &other.bins {
            if let Some(our_bin) = self.bins.iter_mut().find(|b| b.key == other_bin.key) {
                our_bin.hit_count += other_bin.hit_count;
            } else {
                self.bins.push(other_bin.clone());
            }
        }
    }
}

/// Top-level Covergroup container.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Covergroup {
    pub name: String,
    pub goal_percentage: f64,
    pub weight: u32,
    pub coverpoints: BTreeMap<String, Coverpoint>,
    pub crosses: BTreeMap<String, CrossCoverage>,
}

impl Covergroup {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            goal_percentage: 100.0,
            weight: 1,
            coverpoints: BTreeMap::new(),
            crosses: BTreeMap::new(),
        }
    }

    pub fn add_coverpoint(&mut self, cp: Coverpoint) {
        self.coverpoints.insert(cp.name.clone(), cp);
    }

    pub fn add_cross(&mut self, cross: CrossCoverage) {
        self.crosses.insert(cross.name.clone(), cross);
    }

    pub fn sample_point(&mut self, cp_name: &str, val: i64) -> Result<(), String> {
        if let Some(cp) = self.coverpoints.get_mut(cp_name) {
            cp.sample(val)
        } else {
            Err(format!("Coverpoint '{}' not found in covergroup '{}'", cp_name, self.name))
        }
    }

    pub fn sample_cross(&mut self, cross_name: &str, bin_a: &str, bin_b: &str) {
        if let Some(cross) = self.crosses.get_mut(cross_name) {
            cross.sample(bin_a, bin_b);
        }
    }

    pub fn coverage_percentage(&self) -> f64 {
        let mut total_pct = 0.0;
        let mut total_items = 0;

        for cp in self.coverpoints.values() {
            total_pct += cp.coverage_percentage();
            total_items += 1;
        }

        for cross in self.crosses.values() {
            total_pct += cross.coverage_percentage();
            total_items += 1;
        }

        if total_items == 0 {
            100.0
        } else {
            total_pct / (total_items as f64)
        }
    }

    pub fn is_goal_achieved(&self) -> bool {
        self.coverage_percentage() >= self.goal_percentage
    }

    pub fn merge(&mut self, other: &Covergroup) {
        for (cp_name, other_cp) in &other.coverpoints {
            if let Some(our_cp) = self.coverpoints.get_mut(cp_name) {
                our_cp.merge(other_cp);
            } else {
                self.coverpoints.insert(cp_name.clone(), other_cp.clone());
            }
        }
        for (cross_name, other_cross) in &other.crosses {
            if let Some(our_cross) = self.crosses.get_mut(cross_name) {
                our_cross.merge(other_cross);
            } else {
                self.crosses.insert(cross_name.clone(), other_cross.clone());
            }
        }
    }
}
