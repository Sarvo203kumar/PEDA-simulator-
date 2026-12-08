//! # UCIS Coverage Engine Unit Tests
//!
//! Validates:
//! - Line, branch, toggle, and FSM code coverage metrics.
//! - Functional coverage (`covergroup`, `coverpoint`, `cross`, bins).
//! - Native `.ucdb` binary persistence and multi-seed regression merging.
//! - Automated 8-Gate Pre-Silicon Signoff Verification (G1 - G8).

use coverage::line_coverage::FileLineCoverage;
use coverage::branch_coverage::{BranchPoint, FileBranchCoverage};
use coverage::toggle_coverage::ToggleCoverageDatabase;
use coverage::fsm_coverage::{FsmCoverageDatabase, FsmCoverageInstance};
use coverage::functional::{CoverageBin, Covergroup, Coverpoint, CrossCoverage};
use coverage::ucis::UcisDatabase;
use coverage::signoff::{GateStatus, SignoffChecker};

#[test]
fn test_line_and_branch_coverage() {
    let mut file_line = FileLineCoverage::new("rtl/fifo_ctrl.sv");
    file_line.register_line(10, "always @(posedge clk) begin");
    file_line.register_line(11, "    if (rst_n == 1'b0) begin");
    file_line.register_line(12, "        wr_ptr <= 0;");
    file_line.register_line(13, "    end else if (wr_en) begin");
    file_line.register_line(14, "        wr_ptr <= wr_ptr + 1;");
    file_line.register_line(15, "    end");
    file_line.register_line(16, "end");

    file_line.record_hit(10);
    file_line.record_hit(11);
    file_line.record_hit(12);
    file_line.record_hit(13);
    file_line.record_hit(14);
    file_line.record_hit(16);

    assert_eq!(file_line.total_lines(), 7);
    assert_eq!(file_line.covered_lines(), 6);
    assert!((file_line.coverage_percentage() - 85.71).abs() < 0.1);
    assert_eq!(file_line.uncovered_lines().len(), 1);
    assert_eq!(file_line.uncovered_lines()[0].line_number, 15);

    // Branch coverage
    let mut file_branch = FileBranchCoverage::new("rtl/fifo_ctrl.sv");
    let mut bp1 = BranchPoint::new_binary(1, "rtl/fifo_ctrl.sv", 11, "rst_n == 1'b0");
    bp1.record_hit(0); // TRUE hit
    bp1.record_hit(1); // FALSE hit
    assert!(bp1.is_fully_covered());

    let mut bp2 = BranchPoint::new_case(2, "rtl/fifo_ctrl.sv", 25, "fsm_state", &["IDLE", "WRITE", "READ", "FULL"]);
    bp2.record_hit(0); // IDLE
    bp2.record_hit(1); // WRITE
    bp2.record_hit(2); // READ
    assert!(!bp2.is_fully_covered()); // FULL missed

    file_branch.add_branch(bp1);
    file_branch.add_branch(bp2);
    assert_eq!(file_branch.total_arms(), 6);
    assert_eq!(file_branch.covered_arms(), 5);
    assert!((file_branch.coverage_percentage() - 83.33).abs() < 0.1);
}

#[test]
fn test_toggle_and_fsm_coverage() {
    let mut toggle_db = ToggleCoverageDatabase::new();
    toggle_db.register_signal("top.dut.req", 1);
    toggle_db.register_signal("top.dut.data[3:0]", 4);

    // Toggle req: 0->1 and 1->0
    toggle_db.record_transition("top.dut.req", 0, 0, 1);
    toggle_db.record_transition("top.dut.req", 0, 1, 0);

    // Toggle data bit 0: only 0->1
    toggle_db.record_transition("top.dut.data[3:0]", 0, 0, 1);

    assert_eq!(toggle_db.total_transitions(), 10); // 1 bit + 4 bits = 5 bits * 2 = 10 transitions
    assert_eq!(toggle_db.covered_transitions(), 3);
    assert_eq!(toggle_db.coverage_percentage(), 30.0);

    // FSM coverage
    let mut fsm_db = FsmCoverageDatabase::new();
    let fsm = FsmCoverageInstance::new(
        "top.dut.arbiter_fsm",
        &["IDLE", "GRANT0", "GRANT1", "WAIT"],
        &[
            ("IDLE", "GRANT0"),
            ("IDLE", "GRANT1"),
            ("GRANT0", "WAIT"),
            ("GRANT1", "WAIT"),
            ("WAIT", "IDLE"),
        ],
    );
    fsm_db.register_fsm(fsm);

    fsm_db.transition("top.dut.arbiter_fsm", "IDLE");
    fsm_db.transition("top.dut.arbiter_fsm", "GRANT0");
    fsm_db.transition("top.dut.arbiter_fsm", "WAIT");
    fsm_db.transition("top.dut.arbiter_fsm", "IDLE");

    let (visited, total_states, state_pct) = fsm_db.overall_state_coverage();
    assert_eq!(visited, 3); // IDLE, GRANT0, WAIT (GRANT1 missed)
    assert_eq!(total_states, 4);
    assert_eq!(state_pct, 75.0);

    let (cov_trans, tot_trans, trans_pct) = fsm_db.overall_transition_coverage();
    assert_eq!(cov_trans, 3); // IDLE->GRANT0, GRANT0->WAIT, WAIT->IDLE
    assert_eq!(tot_trans, 5);
    assert_eq!(trans_pct, 60.0);
}

#[test]
fn test_functional_covergroups_and_cross() {
    let mut cg = Covergroup::new("axi4_trans_cg");

    // Coverpoint 1: Address ranges
    let mut cp_addr = Coverpoint::new("cp_addr", "addr");
    cp_addr.add_bin(CoverageBin::new_range("low_mem", 0x0000, 0x0FFF));
    cp_addr.add_bin(CoverageBin::new_range("mid_mem", 0x1000, 0x7FFF));
    cp_addr.add_bin(CoverageBin::new_range("high_mem", 0x8000, 0xFFFF));
    cp_addr.add_bin(CoverageBin::new_illegal("reserved", vec![0xFFFF_FFFF]));

    // Coverpoint 2: Burst type
    let mut cp_burst = Coverpoint::new("cp_burst", "burst");
    cp_burst.add_bin(CoverageBin::new_values("FIXED", vec![0]));
    cp_burst.add_bin(CoverageBin::new_values("INCR", vec![1]));
    cp_burst.add_bin(CoverageBin::new_values("WRAP", vec![2]));

    // Cross: cp_addr x cp_burst (3 countable x 3 countable = 9 cross bins)
    let cross = CrossCoverage::new("cross_addr_burst", &cp_addr, &cp_burst);
    assert_eq!(cross.total_bins(), 9);

    cg.add_coverpoint(cp_addr);
    cg.add_coverpoint(cp_burst);
    cg.add_cross(cross);

    // Sample
    assert!(cg.sample_point("cp_addr", 0x0500).is_ok()); // low_mem
    assert!(cg.sample_point("cp_addr", 0x2000).is_ok()); // mid_mem
    assert!(cg.sample_point("cp_burst", 1).is_ok());      // INCR
    assert!(cg.sample_point("cp_burst", 2).is_ok());      // WRAP

    // Sample illegal bin -> must return Err
    assert!(cg.sample_point("cp_addr", 0xFFFF_FFFF).is_err());

    cg.sample_cross("cross_addr_burst", "low_mem", "INCR");
    cg.sample_cross("cross_addr_burst", "mid_mem", "WRAP");

    assert_eq!(cg.coverpoints["cp_addr"].covered_bins(), 2);
    assert_eq!(cg.coverpoints["cp_addr"].total_countable_bins(), 3);
    assert_eq!(cg.coverpoints["cp_burst"].covered_bins(), 2);
    assert_eq!(cg.coverpoints["cp_burst"].total_countable_bins(), 3);
    assert_eq!(cg.crosses["cross_addr_burst"].covered_bins(), 2);
}

#[test]
fn test_ucis_database_persistence_and_regression_merge() {
    let mut db1 = UcisDatabase::new("axi_dma_top", 100);
    let mut fl1 = FileLineCoverage::new("rtl/dma.sv");
    fl1.register_line(1, "assign a = 1;");
    fl1.register_line(2, "assign b = 2;");
    fl1.record_hit(1);
    db1.file_lines.insert("rtl/dma.sv".to_string(), fl1);
    db1.toggle_db.register_signal("top.dma_req", 1);
    db1.toggle_db.record_transition("top.dma_req", 0, 0, 1); // Only 0->1

    let mut db2 = UcisDatabase::new("axi_dma_top", 200);
    let mut fl2 = FileLineCoverage::new("rtl/dma.sv");
    fl2.register_line(1, "assign a = 1;");
    fl2.register_line(2, "assign b = 2;");
    fl2.record_hit(2);
    db2.file_lines.insert("rtl/dma.sv".to_string(), fl2);
    db2.toggle_db.register_signal("top.dma_req", 1);
    db2.toggle_db.record_transition("top.dma_req", 0, 1, 0); // Only 1->0

    // Save and load db1
    let temp_file = "test_db1.ucdb";
    assert!(db1.save_to_file(temp_file).is_ok());
    let loaded_db1 = UcisDatabase::load_from_file(temp_file).expect("Failed to load UCDB");
    assert_eq!(loaded_db1.seed, 100);
    assert_eq!(loaded_db1.design_name, "axi_dma_top");
    let _ = std::fs::remove_file(temp_file);

    // Merge db2 into db1
    db1.merge(&db2);

    // After merge:
    // Line 1 had hit in db1; Line 2 had hit in db2 -> Both lines now covered (100% line coverage)!
    let (l_cov, l_tot, l_pct) = db1.line_coverage_summary();
    assert_eq!(l_cov, 2);
    assert_eq!(l_tot, 2);
    assert_eq!(l_pct, 100.0);

    // Toggle: db1 had 0->1, db2 had 1->0 -> Both transitions seen, full toggle achieved (100%)!
    let (t_cov, t_tot, t_pct) = db1.toggle_coverage_summary();
    assert_eq!(t_cov, 2);
    assert_eq!(t_tot, 2);
    assert_eq!(t_pct, 100.0);
}

#[test]
fn test_pre_silicon_signoff_matrix_evaluation() {
    let mut ucdb = UcisDatabase::new("enterprise_soc", 42);

    // Setup 100% line coverage
    let mut fl = FileLineCoverage::new("rtl/core.sv");
    fl.register_line(1, "reg [31:0] pc;");
    fl.record_hit(1);
    ucdb.file_lines.insert("rtl/core.sv".to_string(), fl);

    // Setup 100% branch coverage
    let mut fb = FileBranchCoverage::new("rtl/core.sv");
    let mut bp = BranchPoint::new_binary(1, "rtl/core.sv", 5, "valid");
    bp.record_hit(0);
    bp.record_hit(1);
    fb.add_branch(bp);
    ucdb.file_branches.insert("rtl/core.sv".to_string(), fb);

    // Setup 100% toggle coverage
    ucdb.toggle_db.register_signal("core.clk", 1);
    ucdb.toggle_db.record_transition("core.clk", 0, 0, 1);
    ucdb.toggle_db.record_transition("core.clk", 0, 1, 0);

    // Setup 100% FSM coverage
    let mut fsm = FsmCoverageInstance::new("core.fsm", &["RUN", "HALT"], &[("RUN", "HALT"), ("HALT", "RUN")]);
    fsm.set_initial_state("RUN");
    fsm.transition_to("HALT");
    fsm.transition_to("RUN");
    ucdb.fsm_db.register_fsm(fsm);

    // Setup 100% functional covergroup
    let mut cg = Covergroup::new("cg_test");
    let mut cp = Coverpoint::new("cp1", "v");
    cp.add_bin(CoverageBin::new_values("b1", vec![1]));
    assert!(cp.sample(1).is_ok());
    cg.add_coverpoint(cp);
    ucdb.covergroups.insert("cg_test".to_string(), cg);

    // Setup assertions
    ucdb.assertion_metrics.total_assertions = 10;
    ucdb.assertion_metrics.passed_assertions = 10;
    ucdb.assertion_metrics.failed_assertions = 0;

    let checker = SignoffChecker::new();

    // 1. All Gates Passing
    let report_pass = checker.evaluate_signoff(
        &ucdb,
        0,    // 0 CDC violations
        0,    // 0 LEC errors
        15.5, // WNS = +15.5 ps (STA pass)
        0.0,  // TNS = 0.0 ps
        0,    // 0 GLS timing violations
        0,    // 0 DRC errors
        0,    // 0 LVS mismatches
    );
    assert!(report_pass.tapeout_approved);
    for g in &report_pass.gates {
        assert_eq!(g.status, GateStatus::Pass);
    }

    // 2. Gate 6 Failure: Negative Slack (WNS < 0)
    let report_fail = checker.evaluate_signoff(
        &ucdb,
        0,
        0,
        -45.2, // WNS negative!
        -120.0,
        0,
        0,
        0,
    );
    assert!(!report_fail.tapeout_approved);
    let g6 = report_fail.gates.iter().find(|g| g.gate_id == "G6").unwrap();
    assert_eq!(g6.status, GateStatus::Fail);
}
