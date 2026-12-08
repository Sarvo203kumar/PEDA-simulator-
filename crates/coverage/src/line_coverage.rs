//! # Line / Statement Coverage Model
//!
//! Compliant with Accellera UCIS standard:
//! - Tracks hit counts per executable source code line.
//! - Aggregates file-level and block-level line coverage metrics.
//! - Identifies unexecuted dead code lines for pre-silicon audit.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineCoveragePoint {
    pub line_number: u32,
    pub source_line: String,
    pub hit_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileLineCoverage {
    pub file_path: String,
    pub lines: BTreeMap<u32, LineCoveragePoint>,
}

impl FileLineCoverage {
    pub fn new(file_path: &str) -> Self {
        Self {
            file_path: file_path.to_string(),
            lines: BTreeMap::new(),
        }
    }

    pub fn register_line(&mut self, line_number: u32, source_line: &str) {
        self.lines.insert(
            line_number,
            LineCoveragePoint {
                line_number,
                source_line: source_line.to_string(),
                hit_count: 0,
            },
        );
    }

    pub fn record_hit(&mut self, line_number: u32) {
        if let Some(entry) = self.lines.get_mut(&line_number) {
            entry.hit_count += 1;
        }
    }

    pub fn record_hits(&mut self, line_number: u32, count: u64) {
        if let Some(entry) = self.lines.get_mut(&line_number) {
            entry.hit_count += count;
        }
    }

    pub fn covered_lines(&self) -> usize {
        self.lines.values().filter(|l| l.hit_count > 0).count()
    }

    pub fn total_lines(&self) -> usize {
        self.lines.len()
    }

    pub fn coverage_percentage(&self) -> f64 {
        if self.lines.is_empty() {
            100.0
        } else {
            (self.covered_lines() as f64 / self.total_lines() as f64) * 100.0
        }
    }

    pub fn uncovered_lines(&self) -> Vec<&LineCoveragePoint> {
        self.lines.values().filter(|l| l.hit_count == 0).collect()
    }

    pub fn merge(&mut self, other: &FileLineCoverage) {
        for (line_num, other_point) in &other.lines {
            if let Some(our_point) = self.lines.get_mut(line_num) {
                our_point.hit_count += other_point.hit_count;
            } else {
                self.lines.insert(*line_num, other_point.clone());
            }
        }
    }
}
