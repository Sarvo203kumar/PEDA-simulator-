//! Integration Test: Pure Rust Native Verification Testbench
//!
//! Validates:
//! 1. Zero C/C++ FFI overhead: Direct Rust testbench driving hardware nets.
//! 2. Asynchronous edge detection (`Posedge`, `Negedge`) on simulated clock.
//! 3. 4-state logic driving and readback verification.
//! 4. Activity detection for the Stratified Scheduler Reactive region.

use ffi::rust_interface::{SignalEdge, SimDriver};
use sim_core::logic4::Logic4Val;

#[test]
fn test_pure_rust_hardware_testbench_flow() {
    let mut sim = SimDriver::new(32);

    // 1. Instantiate hardware design nets
    let clk = sim.allocate_net(Logic4Val::ZERO);
    let rst_n = sim.allocate_net(Logic4Val::ZERO);
    let data_in = sim.allocate_net(Logic4Val::ZERO);
    let data_out = sim.allocate_net(Logic4Val::SCALAR_X);

    // Initial state check
    assert_eq!(sim.get_net(clk), Logic4Val::ZERO);
    assert_eq!(sim.get_net(rst_n), Logic4Val::ZERO);
    assert_eq!(sim.get_net(data_out), Logic4Val::SCALAR_X);

    // 2. Drive Reset sequence
    sim.set_net(rst_n, Logic4Val::ZERO);
    sim.advance_time(10_000); // 10 ns
    sim.set_net(rst_n, Logic4Val::ONE);
    assert_eq!(sim.get_net(rst_n), Logic4Val::ONE);

    // 3. Generate Clock Transitions & Validate Posedge Detection
    let old_clk = sim.get_net(clk);
    sim.set_net(clk, Logic4Val::ONE);
    let new_clk = sim.get_net(clk);
    assert!(SignalEdge::Posedge.matches(old_clk, new_clk));

    // 4. Drive 64-bit Payload into Design
    let test_payload = Logic4Val::new(0xFEED_FACE_CAFE_BEEF, 0);
    sim.set_net(data_in, test_payload);
    assert_eq!(sim.get_net(data_in), test_payload);

    // Simulate DUT registering the input to output on clock edge
    sim.set_net(data_out, sim.get_net(data_in));
    assert_eq!(sim.get_net(data_out), test_payload);

    // 5. Verify Negative Edge
    let pre_fall = sim.get_net(clk);
    sim.set_net(clk, Logic4Val::ZERO);
    let post_fall = sim.get_net(clk);
    assert!(SignalEdge::Negedge.matches(pre_fall, post_fall));

    // 6. Verify Scheduler Feedback Hook
    assert!(sim.take_design_activity(), "Driving nets must flag design activity for Stratified Scheduler");
    assert!(!sim.take_design_activity(), "Activity flag must clear after consumption");
}
