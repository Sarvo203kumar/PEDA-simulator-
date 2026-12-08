//! # Branch Coverage Model
//!
//! Compliant with Accellera UCIS standard:
//! - Tracks binary decisions (`if / else`, ternary `?:`) and multi-way decisions (`case / casez / casex`).
//! - Records execution counts for True and False branches or each case arm.
//! - Computes branch coverage metrics and identifies unexercised decision paths.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchArm {
    pub name: String,
    pub hit_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchPoint {
    pub id: u32,
    pub file_path: String,
    pub line_number: u32,
    pub expression: String,
    pub arms: Vec<BranchArm>,
}

impl BranchPoint {
    pub fn new_binary(id: u32, file_path: &str, line_number: u32, expression: &str) -> Self {
        Self {
            id,
            file_path: file_path.to_string(),
            line_number,
            expression: expression.to_string(),
            arms: vec![
                BranchArm { name: "TRUE".to_string(), hit_count: 0 },
                BranchArm { name: "FALSE".to_string(), hit_count: 0 },
            ],
        }
    }

    pub fn new_case(id: u32, file_path: &str, line_number: u32, expression: &str, arm_names: &[&str]) -> Self {
        Self {
            id,
            file_path: file_path.to_string(),
            line_number,
            expression: expression.to_string(),
            arms: arm_names.iter().map(|&a| BranchArm { name: a.to_string(), hit_count: 0 }).collect(),
        }
    }

    pub fn record_hit(&mut self, arm_index: usize) {
        if let Some(arm) = self.arms.get_mut(arm_index) {
            arm.hit_count += 1;
        }
    }

    pub fn covered_arms(&self) -> usize {
        self.arms.iter().filter(|a| a.hit_count > 0).count()
    }

    pub fn total_arms(&self) -> usize {
        self.arms.len()
    }

    pub fn is_fully_covered(&self) -> bool {
        self.covered_arms() == self.total_arms()
    }

    pub fn merge(&mut self, other: &BranchPoint) {
        for (i, other_arm) in other.arms.iter().enumerate() {
            if let Some(our_arm) = self.arms.get_mut(i) {
                our_arm.hit_count += other_arm.hit_count;
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileBranchCoverage {
    pub file_path: String,
    pub branches: BTreeMap<u32, BranchPoint>,
}

impl FileBranchCoverage {
    pub fn new(file_path: &str) -> Self {
        Self {
            file_path: file_path.to_string(),
            branches: BTreeMap::new(),
        }
    }

    pub fn add_branch(&mut self, branch: BranchPoint) {
        self.branches.insert(branch.id, branch);
    }

    pub fn record_hit(&mut self, branch_id: u32, arm_index: usize) {
        if let Some(bp) = self.branches.get_mut(&branch_id) {
            bp.record_hit(arm_index);
        }
    }

    pub fn covered_arms(&self) -> usize {
        self.branches.values().map(|b| b.covered_arms()).sum()
    }

    pub fn total_arms(&self) -> usize {
        self.branches.values().map(|b| b.total_arms()).sum()
    }

    pub fn coverage_percentage(&self) -> f64 {
        let total = self.total_arms();
        if total == 0 {
            100.0
        } else {
            (self.covered_arms() as f64 / total as f64) * 100.0
        }
    }

    pub fn merge(&mut self, other: &FileBranchCoverage) {
        for (id, other_bp) in &other.branches {
            if let Some(our_bp) = self.branches.get_mut(id) {
                our_bp.merge(other_bp);
            } else {
                self.branches.insert(*id, other_bp.clone());
            }
        }
    }
}
