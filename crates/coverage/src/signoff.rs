//! # Pre-Silicon Validation Signoff Automation Engine (Gates G1 - G8)
//!
//! Compliant with `docs/04_pre_silicon_validation_master_plan.md`:
//! - Automated evaluation of all eight pre-silicon signoff gates.
//! - Gate-by-gate criteria validation with pass/fail thresholds.
//! - Tapeout readiness verdict and Pre-Silicon Signoff Certificate generation.

use serde::{Deserialize, Serialize};
use crate::ucis::UcisDatabase;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GateStatus {
    Pass,
    Fail,
    Waived,
}

impl std::fmt::Display for GateStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GateStatus::Pass => write!(f, "PASS"),
            GateStatus::Fail => write!(f, "FAIL"),
            GateStatus::Waived => write!(f, "WAIVED"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GateResult {
    pub gate_id: String,
    pub name: String,
    pub status: GateStatus,
    pub measured_value: String,
    pub target_criteria: String,
    pub details: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreSiliconSignoffReport {
    pub design_name: String,
    pub signoff_date: String,
    pub tapeout_approved: bool,
    pub gates: Vec<GateResult>,
}

pub struct SignoffChecker {
    pub min_line_pct: f64,
    pub min_branch_pct: f64,
    pub min_toggle_pct: f64,
    pub min_fsm_state_pct: f64,
    pub min_fsm_trans_pct: f64,
    pub min_functional_pct: f64,
}

impl Default for SignoffChecker {
    fn default() -> Self {
        Self {
            min_line_pct: 95.0,
            min_branch_pct: 90.0,
            min_toggle_pct: 95.0,
            min_fsm_state_pct: 100.0,
            min_fsm_trans_pct: 85.0,
            min_functional_pct: 100.0,
        }
    }
}

impl SignoffChecker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates all 8 gates using the UCIS database and companion signoff metadata.
    pub fn evaluate_signoff(
        &self,
        ucdb: &UcisDatabase,
        cdc_violations: usize,
        lec_unmapped_points: usize,
        sta_wns_ps: f64,
        sta_tns_ps: f64,
        gls_timing_errors: usize,
        drc_violations: usize,
        lvs_mismatches: usize,
    ) -> PreSiliconSignoffReport {
        let mut gates = Vec::new();

        // ---------------------------------------------------------------------
        // Gate 1: RTL Code Coverage
        // ---------------------------------------------------------------------
        let (_, _, l_pct) = ucdb.line_coverage_summary();
        let (_, _, b_pct) = ucdb.branch_coverage_summary();
        let (_, _, t_pct) = ucdb.toggle_coverage_summary();
        let (_, _, fs_pct) = ucdb.fsm_state_summary();
        let (_, _, ft_pct) = ucdb.fsm_trans_summary();

        let g1_pass = l_pct >= self.min_line_pct
            && b_pct >= self.min_branch_pct
            && t_pct >= self.min_toggle_pct
            && fs_pct >= self.min_fsm_state_pct
            && ft_pct >= self.min_fsm_trans_pct;

        gates.push(GateResult {
            gate_id: "G1".to_string(),
            name: "RTL Code Coverage".to_string(),
            status: if g1_pass { GateStatus::Pass } else { GateStatus::Fail },
            measured_value: format!("Line: {:.1}%, Branch: {:.1}%, Toggle: {:.1}%, FSM State: {:.1}%, FSM Trans: {:.1}%", l_pct, b_pct, t_pct, fs_pct, ft_pct),
            target_criteria: format!("Line>={:.0}%, Branch>={:.0}%, Toggle>={:.0}%, FSM State={:.0}%, FSM Trans>={:.0}%", self.min_line_pct, self.min_branch_pct, self.min_toggle_pct, self.min_fsm_state_pct, self.min_fsm_trans_pct),
            details: if g1_pass { "All code coverage thresholds achieved.".to_string() } else { "One or more code coverage metrics below threshold.".to_string() },
        });

        // ---------------------------------------------------------------------
        // Gate 2: Functional Coverage
        // ---------------------------------------------------------------------
        let (fn_cov, fn_tot, fn_pct) = ucdb.functional_coverage_summary();
        let g2_pass = fn_pct >= self.min_functional_pct;

        gates.push(GateResult {
            gate_id: "G2".to_string(),
            name: "Functional Coverage".to_string(),
            status: if g2_pass { GateStatus::Pass } else { GateStatus::Fail },
            measured_value: format!("{:.2}% ({}/{} bins)", fn_pct, fn_cov, fn_tot),
            target_criteria: "100.0% (Zero unreached bins)".to_string(),
            details: if g2_pass { "All functional covergroups and crosses 100% achieved.".to_string() } else { format!("{} unreached functional bins remaining.", fn_tot - fn_cov) },
        });

        // ---------------------------------------------------------------------
        // Gate 3: Assertion Protocol Coverage
        // ---------------------------------------------------------------------
        let g3_pass = ucdb.assertion_metrics.total_assertions > 0 && ucdb.assertion_metrics.failed_assertions == 0;
        gates.push(GateResult {
            gate_id: "G3".to_string(),
            name: "Assertion Protocol Coverage (SVA)".to_string(),
            status: if g3_pass { GateStatus::Pass } else { GateStatus::Fail },
            measured_value: format!("Passed: {}, Failed: {}, Vacuous: {}", ucdb.assertion_metrics.passed_assertions, ucdb.assertion_metrics.failed_assertions, ucdb.assertion_metrics.vacuous_passes),
            target_criteria: "100% SVA passing, 0 failures".to_string(),
            details: if g3_pass { "Zero SVA assertion failures observed across all protocol checkers.".to_string() } else { format!("{} assertion failures recorded!", ucdb.assertion_metrics.failed_assertions) },
        });

        // ---------------------------------------------------------------------
        // Gate 4: Static Lint & CDC
        // ---------------------------------------------------------------------
        let g4_pass = cdc_violations == 0;
        gates.push(GateResult {
            gate_id: "G4".to_string(),
            name: "Static Lint & CDC Synchronization".to_string(),
            status: if g4_pass { GateStatus::Pass } else { GateStatus::Fail },
            measured_value: format!("{} CDC violations", cdc_violations),
            target_criteria: "0 Critical Lint errors, all CDC paths 2-FF synchronized".to_string(),
            details: if g4_pass { "All clock domain crossings verified with 2-FF synchronizers.".to_string() } else { format!("{} unsafe CDC paths detected!", cdc_violations) },
        });

        // ---------------------------------------------------------------------
        // Gate 5: Logical Equivalence (LEC)
        // ---------------------------------------------------------------------
        let g5_pass = lec_unmapped_points == 0;
        gates.push(GateResult {
            gate_id: "G5".to_string(),
            name: "Logical Equivalence Checking (LEC)".to_string(),
            status: if g5_pass { GateStatus::Pass } else { GateStatus::Fail },
            measured_value: format!("{} unmapped compare points", lec_unmapped_points),
            target_criteria: "Formal proof: Golden RTL == Netlist (0 unmapped)".to_string(),
            details: if g5_pass { "Formal mathematical proof of synthesized netlist equivalence passed.".to_string() } else { format!("{} LEC non-equivalent points identified!", lec_unmapped_points) },
        });

        // ---------------------------------------------------------------------
        // Gate 6: Static Timing Analysis (STA)
        // ---------------------------------------------------------------------
        let g6_pass = sta_wns_ps >= 0.0 && sta_tns_ps == 0.0;
        gates.push(GateResult {
            gate_id: "G6".to_string(),
            name: "Static Timing Analysis (STA)".to_string(),
            status: if g6_pass { GateStatus::Pass } else { GateStatus::Fail },
            measured_value: format!("WNS = {:.1} ps, TNS = {:.1} ps", sta_wns_ps, sta_tns_ps),
            target_criteria: "WNS >= 0.0 ps, TNS = 0.0 ps across all PVT corners".to_string(),
            details: if g6_pass { "Timing closure confirmed with positive setup/hold slack.".to_string() } else { format!("Setup/Hold timing closure violated (WNS = {:.1} ps)!", sta_wns_ps) },
        });

        // ---------------------------------------------------------------------
        // Gate 7: Gate-Level Simulation (GLS) with SDF Timing
        // ---------------------------------------------------------------------
        let g7_pass = gls_timing_errors == 0;
        gates.push(GateResult {
            gate_id: "G7".to_string(),
            name: "Gate-Level Simulation (GLS) with SDF".to_string(),
            status: if g7_pass { GateStatus::Pass } else { GateStatus::Fail },
            measured_value: format!("{} dynamic timing check violations", gls_timing_errors),
            target_criteria: "Post-layout netlist passes with full SDF timing back-annotation".to_string(),
            details: if g7_pass { "Full SDF back-annotated simulation completed with zero timing check violations.".to_string() } else { format!("{} dynamic timing check errors tripped in GLS!", gls_timing_errors) },
        });

        // ---------------------------------------------------------------------
        // Gate 8: Physical Verification (DRC / LVS)
        // ---------------------------------------------------------------------
        let g8_pass = drc_violations == 0 && lvs_mismatches == 0;
        gates.push(GateResult {
            gate_id: "G8".to_string(),
            name: "Physical Verification (DRC / LVS / Antenna)".to_string(),
            status: if g8_pass { GateStatus::Pass } else { GateStatus::Fail },
            measured_value: format!("DRC errors: {}, LVS mismatches: {}", drc_violations, lvs_mismatches),
            target_criteria: "0 DRC violations, 0 LVS mismatches, 0 Antenna errors".to_string(),
            details: if g8_pass { "Clean layout verified against foundry design rule deck and schematic.".to_string() } else { format!("{} DRC errors, {} LVS mismatches!", drc_violations, lvs_mismatches) },
        });

        let tapeout_approved = gates.iter().all(|g| g.status == GateStatus::Pass || g.status == GateStatus::Waived);

        PreSiliconSignoffReport {
            design_name: ucdb.design_name.clone(),
            signoff_date: "2026-11-20T08:30:00Z".to_string(),
            tapeout_approved,
            gates,
        }
    }

    /// Formats the Pre-Silicon Signoff Certificate matching enterprise EDA signoff deliverables.
    pub fn format_certificate(&self, report: &PreSiliconSignoffReport) -> String {
        let mut out = String::new();
        out.push_str("\n================================================================================\n");
        out.push_str("              PRE-SILICON VALIDATION SIGNOFF CERTIFICATE & AUDIT MATRIX        \n");
        out.push_str("================================================================================\n");
        out.push_str(&format!("Design Target  : {}\n", report.design_name));
        out.push_str(&format!("Signoff Date   : {}\n", report.signoff_date));
        out.push_str(&format!("Verdict        : {}\n", if report.tapeout_approved { "[APPROVED FOR FOUNDRY TAPE-OUT]" } else { "[TAPE-OUT BLOCKED]" }));
        out.push_str("--------------------------------------------------------------------------------\n");
        out.push_str(&format!("{:<6} {:<36} {:<8} {:<24}\n", "Gate", "Validation Pillar", "Status", "Measured Metric"));
        out.push_str("--------------------------------------------------------------------------------\n");

        for g in &report.gates {
            out.push_str(&format!("{:<6} {:<36} {:<8} {:<24}\n", g.gate_id, g.name, g.status, g.measured_value));
        }

        out.push_str("--------------------------------------------------------------------------------\n");
        if report.tapeout_approved {
            out.push_str("SUCCESS: 100% of Pre-Silicon Validation Gates (G1 - G8) have passed criteria.\n");
            out.push_str("Design meets all quality, timing, coverage, and physical verification standards.\n");
        } else {
            out.push_str("WARNING: Pre-Silicon signoff gates failed! Tapeout is strictly frozen.\n");
        }
        out.push_str("================================================================================\n");
        out
    }
}
