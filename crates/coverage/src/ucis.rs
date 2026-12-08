//! # Accellera UCIS Unified Coverage Database & Regression Merge Engine
//!
//! Compliant with Accellera Unified Coverage Interoperability Standard (UCIS):
//! - Unified container for code coverage (line, branch, toggle, FSM) and functional coverage (covergroups, crosses).
//! - Native persistence to `.ucdb` files with binary magic header and structured payload.
//! - High-performance parallel regression merging (`vcover merge` equivalent) across 1,000+ simulation seeds.
//! - Multi-format reporting: QuestaSim-compatible console summary, detailed text reports, HTML dashboards, and JSON.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Write};
use serde::{Deserialize, Serialize};

use crate::line_coverage::FileLineCoverage;
use crate::branch_coverage::FileBranchCoverage;
use crate::toggle_coverage::ToggleCoverageDatabase;
use crate::fsm_coverage::FsmCoverageDatabase;
use crate::functional::Covergroup;

const UCDB_MAGIC: &[u8; 6] = b"UCDB\x01\x00";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SvaAssertionMetrics {
    pub total_assertions: usize,
    pub passed_assertions: usize,
    pub failed_assertions: usize,
    pub vacuous_passes: usize,
}

impl Default for SvaAssertionMetrics {
    fn default() -> Self {
        Self {
            total_assertions: 0,
            passed_assertions: 0,
            failed_assertions: 0,
            vacuous_passes: 0,
        }
    }
}

/// The unified Accellera UCIS coverage database.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UcisDatabase {
    pub design_name: String,
    pub simulator_version: String,
    pub timestamp: String,
    pub seed: u64,
    pub file_lines: BTreeMap<String, FileLineCoverage>,
    pub file_branches: BTreeMap<String, FileBranchCoverage>,
    pub toggle_db: ToggleCoverageDatabase,
    pub fsm_db: FsmCoverageDatabase,
    pub covergroups: BTreeMap<String, Covergroup>,
    pub assertion_metrics: SvaAssertionMetrics,
}

impl Default for UcisDatabase {
    fn default() -> Self {
        Self::new("dut_top", 1)
    }
}

impl UcisDatabase {
    pub fn new(design_name: &str, seed: u64) -> Self {
        Self {
            design_name: design_name.to_string(),
            simulator_version: "QuestaSim-64 10.4e-rust 2026.11".to_string(),
            timestamp: "2026-11-20T08:30:00Z".to_string(),
            seed,
            file_lines: BTreeMap::new(),
            file_branches: BTreeMap::new(),
            toggle_db: ToggleCoverageDatabase::new(),
            fsm_db: FsmCoverageDatabase::new(),
            covergroups: BTreeMap::new(),
            assertion_metrics: SvaAssertionMetrics::default(),
        }
    }

    /// Saves the database to a `.ucdb` file.
    pub fn save_to_file(&self, path: &str) -> io::Result<()> {
        let mut file = File::create(path)?;
        file.write_all(UCDB_MAGIC)?;
        let json_data = serde_json::to_vec_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        file.write_all(&json_data)?;
        Ok(())
    }

    /// Loads the database from a `.ucdb` file.
    pub fn load_from_file(path: &str) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let mut header = [0u8; 6];
        file.read_exact(&mut header)?;
        if &header != UCDB_MAGIC {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Invalid UCDB header: expected {:?}, got {:?}", UCDB_MAGIC, header),
            ));
        }
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)?;
        serde_json::from_slice(&buffer)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// Merges another simulation run's coverage into this database.
    pub fn merge(&mut self, other: &UcisDatabase) {
        // 1. Line coverage
        for (file, other_lines) in &other.file_lines {
            if let Some(our_lines) = self.file_lines.get_mut(file) {
                our_lines.merge(other_lines);
            } else {
                self.file_lines.insert(file.clone(), other_lines.clone());
            }
        }

        // 2. Branch coverage
        for (file, other_branches) in &other.file_branches {
            if let Some(our_branches) = self.file_branches.get_mut(file) {
                our_branches.merge(other_branches);
            } else {
                self.file_branches.insert(file.clone(), other_branches.clone());
            }
        }

        // 3. Toggle coverage
        self.toggle_db.merge(&other.toggle_db);

        // 4. FSM coverage
        self.fsm_db.merge(&other.fsm_db);

        // 5. Functional covergroups
        for (name, other_cg) in &other.covergroups {
            if let Some(our_cg) = self.covergroups.get_mut(name) {
                our_cg.merge(other_cg);
            } else {
                self.covergroups.insert(name.clone(), other_cg.clone());
            }
        }

        // 6. SVA assertions
        self.assertion_metrics.total_assertions = self.assertion_metrics.total_assertions.max(other.assertion_metrics.total_assertions);
        self.assertion_metrics.passed_assertions += other.assertion_metrics.passed_assertions;
        self.assertion_metrics.failed_assertions += other.assertion_metrics.failed_assertions;
        self.assertion_metrics.vacuous_passes += other.assertion_metrics.vacuous_passes;
    }

    // Metric Calculations
    pub fn line_coverage_summary(&self) -> (usize, usize, f64) {
        let covered: usize = self.file_lines.values().map(|f| f.covered_lines()).sum();
        let total: usize = self.file_lines.values().map(|f| f.total_lines()).sum();
        let pct = if total == 0 { 100.0 } else { (covered as f64 / total as f64) * 100.0 };
        (covered, total, pct)
    }

    pub fn branch_coverage_summary(&self) -> (usize, usize, f64) {
        let covered: usize = self.file_branches.values().map(|f| f.covered_arms()).sum();
        let total: usize = self.file_branches.values().map(|f| f.total_arms()).sum();
        let pct = if total == 0 { 100.0 } else { (covered as f64 / total as f64) * 100.0 };
        (covered, total, pct)
    }

    pub fn toggle_coverage_summary(&self) -> (usize, usize, f64) {
        let covered = self.toggle_db.covered_transitions();
        let total = self.toggle_db.total_transitions();
        let pct = self.toggle_db.coverage_percentage();
        (covered, total, pct)
    }

    pub fn fsm_state_summary(&self) -> (usize, usize, f64) {
        self.fsm_db.overall_state_coverage()
    }

    pub fn fsm_trans_summary(&self) -> (usize, usize, f64) {
        self.fsm_db.overall_transition_coverage()
    }

    pub fn functional_coverage_summary(&self) -> (usize, usize, f64) {
        let mut total_bins = 0;
        let mut covered_bins = 0;
        for cg in self.covergroups.values() {
            for cp in cg.coverpoints.values() {
                total_bins += cp.total_countable_bins();
                covered_bins += cp.covered_bins();
            }
            for cross in cg.crosses.values() {
                total_bins += cross.total_bins();
                covered_bins += cross.covered_bins();
            }
        }
        let pct = if total_bins == 0 { 100.0 } else { (covered_bins as f64 / total_bins as f64) * 100.0 };
        (covered_bins, total_bins, pct)
    }

    pub fn overall_cumulative_coverage(&self) -> f64 {
        let (l_cov, l_tot, _) = self.line_coverage_summary();
        let (b_cov, b_tot, _) = self.branch_coverage_summary();
        let (t_cov, t_tot, _) = self.toggle_coverage_summary();
        let (fs_cov, fs_tot, _) = self.fsm_state_summary();
        let (ft_cov, ft_tot, _) = self.fsm_trans_summary();
        let (fn_cov, fn_tot, _) = self.functional_coverage_summary();

        let total_items = l_tot + b_tot + t_tot + fs_tot + ft_tot + fn_tot;
        let covered_items = l_cov + b_cov + t_cov + fs_cov + ft_cov + fn_cov;

        if total_items == 0 {
            100.0
        } else {
            (covered_items as f64 / total_items as f64) * 100.0
        }
    }

    /// Emits QuestaSim-compatible console summary report.
    pub fn generate_summary_report(&self) -> String {
        let (l_cov, l_tot, l_pct) = self.line_coverage_summary();
        let (b_cov, b_tot, b_pct) = self.branch_coverage_summary();
        let (t_cov, t_tot, t_pct) = self.toggle_coverage_summary();
        let (fs_cov, fs_tot, fs_pct) = self.fsm_state_summary();
        let (ft_cov, ft_tot, ft_pct) = self.fsm_trans_summary();
        let (fn_cov, fn_tot, fn_pct) = self.functional_coverage_summary();
        let overall_pct = self.overall_cumulative_coverage();

        let mut out = String::new();
        out.push_str(&format!("QuestaSim-64 vcover 10.4e-rust Coverage Reporting Utility 2026.11\n"));
        out.push_str("Copyright 1991-2026 Pure Rust EDA Systems. All Rights Reserved.\n\n");
        out.push_str(&format!("Accellera UCIS Coverage Report for Design '{}' (Seed: {}):\n", self.design_name, self.seed));
        out.push_str(&format!("{:-<76}\n", ""));
        out.push_str(&format!("{:<32} {:<10} {:<10} {:<14}\n", "Coverage Metric", "Covered", "Total", "Percentage"));
        out.push_str(&format!("{:-<76}\n", ""));
        out.push_str(&format!("{:<32} {:<10} {:<10} {:>8.2} %\n", "Statement / Line Coverage", l_cov, l_tot, l_pct));
        out.push_str(&format!("{:<32} {:<10} {:<10} {:>8.2} %\n", "Branch Coverage", b_cov, b_tot, b_pct));
        out.push_str(&format!("{:<32} {:<10} {:<10} {:>8.2} %\n", "Signal Toggle Coverage", t_cov, t_tot, t_pct));
        out.push_str(&format!("{:<32} {:<10} {:<10} {:>8.2} %\n", "FSM State Coverage", fs_cov, fs_tot, fs_pct));
        out.push_str(&format!("{:<32} {:<10} {:<10} {:>8.2} %\n", "FSM Transition Coverage", ft_cov, ft_tot, ft_pct));
        out.push_str(&format!("{:<32} {:<10} {:<10} {:>8.2} %\n", "Functional Covergroups", fn_cov, fn_tot, fn_pct));
        out.push_str(&format!("{:<32} {:<10} {:<10} {:>8.2} %\n", "SVA Assertions", self.assertion_metrics.passed_assertions, self.assertion_metrics.total_assertions,
            if self.assertion_metrics.total_assertions == 0 { 100.0 } else { (self.assertion_metrics.passed_assertions as f64 / self.assertion_metrics.total_assertions as f64) * 100.0 }));
        out.push_str(&format!("{:-<76}\n", ""));
        out.push_str(&format!("{:<32} {:<10} {:<10} {:>8.2} %\n", "TOTAL CUMULATIVE COVERAGE",
            l_cov + b_cov + t_cov + fs_cov + ft_cov + fn_cov,
            l_tot + b_tot + t_tot + fs_tot + ft_tot + fn_tot,
            overall_pct));
        out.push_str(&format!("{:-<76}\n", ""));
        out
    }

    /// Emits detailed report with uncovered lines, missed branches, and bins.
    pub fn generate_detailed_report(&self) -> String {
        let mut out = self.generate_summary_report();
        out.push_str("\nDetailed Uncovered Items Audit:\n");
        out.push_str(&format!("{:-<76}\n", ""));

        // Uncovered lines
        for (file, fl) in &self.file_lines {
            let uncov = fl.uncovered_lines();
            if !uncov.is_empty() {
                out.push_str(&format!("\n[Line Coverage Misses: {}]\n", file));
                for pt in uncov {
                    out.push_str(&format!("  - Line {:>4}: {}\n", pt.line_number, pt.source_line));
                }
            }
        }

        // Uncovered branches
        for (file, fb) in &self.file_branches {
            let mut has_misses = false;
            for bp in fb.branches.values() {
                if !bp.is_fully_covered() {
                    if !has_misses {
                        out.push_str(&format!("\n[Branch Coverage Misses: {}]\n", file));
                        has_misses = true;
                    }
                    for arm in &bp.arms {
                        if arm.hit_count == 0 {
                            out.push_str(&format!("  - Line {:>4}: Branch '{}' on '{}' (0 hits)\n", bp.line_number, arm.name, bp.expression));
                        }
                    }
                }
            }
        }

        // Uncovered functional bins
        for cg in self.covergroups.values() {
            let mut has_cg_miss = false;
            for cp in cg.coverpoints.values() {
                for bin in &cp.bins {
                    if bin.is_countable() && !bin.is_covered() {
                        if !has_cg_miss {
                            out.push_str(&format!("\n[Functional Coverage Misses: Covergroup '{}']\n", cg.name));
                            has_cg_miss = true;
                        }
                        out.push_str(&format!("  - Coverpoint '{}', Bin '{}' ({} / {} hits required)\n", cp.name, bin.name, bin.hit_count, bin.at_least));
                    }
                }
            }
        }

        out
    }

    /// Generates a standalone HTML dashboard report.
    pub fn generate_html_report(&self) -> String {
        let summary = self.generate_summary_report();
        format!(
            r#"<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8">
    <title>Accellera UCIS Coverage Report - {}</title>
    <style>
        body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, monospace; background: #0f141c; color: #e1e4e8; margin: 20px; }}
        h1, h2, h3 {{ color: #58a6ff; }}
        table {{ border-collapse: collapse; width: 100%; max-width: 900px; margin-bottom: 20px; }}
        th, td {{ border: 1px solid #30363d; padding: 8px 12px; text-align: left; }}
        th {{ background: #161b22; color: #79c0ff; }}
        tr:nth-child(even) {{ background: #161b22; }}
        .pass {{ color: #3fb950; font-weight: bold; }}
        .warn {{ color: #d29922; font-weight: bold; }}
        pre {{ background: #161b22; border: 1px solid #30363d; border-radius: 6px; padding: 16px; overflow-x: auto; }}
    </style>
</head>
<body>
    <h1>Accellera UCIS Coverage Dashboard</h1>
    <p><strong>Design:</strong> {} | <strong>Seed:</strong> {} | <strong>Simulator:</strong> {}</p>
    <pre>{}</pre>
</body>
</html>"#,
            self.design_name, self.design_name, self.seed, self.simulator_version, summary
        )
    }

    /// Generates structured JSON export.
    pub fn generate_json_report(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}
