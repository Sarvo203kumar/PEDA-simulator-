//! Unit tests for Mixed-Language Co-Simulation Synchronizer & Dual-Kernel Engine
//! Part of Phase 6: Mixed-Language IEEE 1076 VHDL Integration & Co-Simulation

use sim_core::logic4::Logic4Val;
use sim_core::logic9::{StdLogic, Logic9Vec};
use sim_core::cross_logic_bridge::CrossLogicBridge;
use scheduler::mixed_kernel::{MixedLanguageEngine, BoundaryDirection};

#[test]
fn test_ieee1164_logic9_resolution_and_gates() {
    // 1. Multi-driver resolution tests
    assert_eq!(StdLogic::resolve(StdLogic::Zero, StdLogic::Zero), StdLogic::Zero);
    assert_eq!(StdLogic::resolve(StdLogic::One, StdLogic::One), StdLogic::One);
    assert_eq!(StdLogic::resolve(StdLogic::Zero, StdLogic::One), StdLogic::X);
    assert_eq!(StdLogic::resolve(StdLogic::Z, StdLogic::One), StdLogic::One);
    assert_eq!(StdLogic::resolve(StdLogic::Z, StdLogic::Zero), StdLogic::Zero);
    assert_eq!(StdLogic::resolve(StdLogic::L, StdLogic::H), StdLogic::W);
    assert_eq!(StdLogic::resolve(StdLogic::U, StdLogic::One), StdLogic::U);
    assert_eq!(StdLogic::resolve(StdLogic::DontCare, StdLogic::Zero), StdLogic::X);

    // 2. Logic Gates tests
    assert_eq!(StdLogic::Zero.not(), StdLogic::One);
    assert_eq!(StdLogic::One.not(), StdLogic::Zero);
    assert_eq!(StdLogic::X.not(), StdLogic::X);

    assert_eq!(StdLogic::Zero.and(StdLogic::One), StdLogic::Zero);
    assert_eq!(StdLogic::One.and(StdLogic::One), StdLogic::One);
    assert_eq!(StdLogic::Zero.and(StdLogic::X), StdLogic::Zero); // In VHDL: 0 and X = 0

    assert_eq!(StdLogic::One.or(StdLogic::X), StdLogic::One);   // In VHDL: 1 or X = 1
    assert_eq!(StdLogic::Zero.or(StdLogic::One), StdLogic::One);

    assert_eq!(StdLogic::One.xor(StdLogic::One), StdLogic::Zero);
    assert_eq!(StdLogic::One.xor(StdLogic::Zero), StdLogic::One);
}

#[test]
fn test_cross_logic_bridge_bidirectional() {
    // 1. Scalar translations
    assert_eq!(CrossLogicBridge::std_logic_to_logic4(StdLogic::Zero), Logic4Val::SCALAR_0);
    assert_eq!(CrossLogicBridge::std_logic_to_logic4(StdLogic::One), Logic4Val::SCALAR_1);
    assert_eq!(CrossLogicBridge::std_logic_to_logic4(StdLogic::Z), Logic4Val::SCALAR_Z);
    assert_eq!(CrossLogicBridge::std_logic_to_logic4(StdLogic::X), Logic4Val::SCALAR_X);
    assert_eq!(CrossLogicBridge::std_logic_to_logic4(StdLogic::L), Logic4Val::SCALAR_0);
    assert_eq!(CrossLogicBridge::std_logic_to_logic4(StdLogic::H), Logic4Val::SCALAR_1);
    assert_eq!(CrossLogicBridge::std_logic_to_logic4(StdLogic::U), Logic4Val::SCALAR_X);

    assert_eq!(CrossLogicBridge::logic4_to_std_logic(Logic4Val::SCALAR_0), StdLogic::Zero);
    assert_eq!(CrossLogicBridge::logic4_to_std_logic(Logic4Val::SCALAR_1), StdLogic::One);
    assert_eq!(CrossLogicBridge::logic4_to_std_logic(Logic4Val::SCALAR_Z), StdLogic::Z);
    assert_eq!(CrossLogicBridge::logic4_to_std_logic(Logic4Val::SCALAR_X), StdLogic::X);

    // 2. Vector translations
    let vec16 = Logic9Vec::from_u64(0xA5C3, 16);
    let l4_16 = CrossLogicBridge::vec9_to_logic4(&vec16);
    assert_eq!(l4_16.to_u64(), Some(0xA5C3));

    let roundtrip_vec16 = CrossLogicBridge::logic4_to_vec9(l4_16, 16);
    assert_eq!(roundtrip_vec16.to_u64(), Some(0xA5C3));
    assert_eq!(roundtrip_vec16, vec16);

    let vec32 = Logic9Vec::from_u64(0x1234_5678, 32);
    let l4_32 = CrossLogicBridge::vec9_to_logic4(&vec32);
    assert_eq!(l4_32.to_u64(), Some(0x1234_5678));
}

#[test]
fn test_mixed_kernel_delta_synchronization() {
    let mut engine = MixedLanguageEngine::new();

    // Setup SV and VHDL signals
    engine.register_sv_net("tb_clk", Logic4Val::SCALAR_0);
    engine.register_sv_net("tb_rst_n", Logic4Val::SCALAR_1);
    engine.register_sv_net("tb_data_in", Logic4Val::from_u64(42));
    engine.register_sv_net("tb_data_out", Logic4Val::from_u64(0));

    engine.register_vhdl_scalar("dut_clk", StdLogic::Zero);
    engine.register_vhdl_scalar("dut_rst_n", StdLogic::One);
    engine.register_vhdl_vector("dut_data_in", Logic9Vec::new(16, StdLogic::Zero));
    engine.register_vhdl_vector("dut_data_out", Logic9Vec::new(32, StdLogic::Zero));

    // Bind boundaries
    engine.bind_boundary("tb_clk", "dut_clk", BoundaryDirection::SvDrivesVhdl, 1);
    engine.bind_boundary("tb_rst_n", "dut_rst_n", BoundaryDirection::SvDrivesVhdl, 1);
    engine.bind_boundary("tb_data_in", "dut_data_in", BoundaryDirection::SvDrivesVhdl, 16);
    engine.bind_boundary("tb_data_out", "dut_data_out", BoundaryDirection::VhdlDrivesSv, 32);

    // Register a simple VHDL clocked multiplier process: data_out <= data_in * 3
    engine.register_vhdl_process("proc_mult", &["dut_clk"], |scalars, vectors, _new_scalars, new_vectors| {
        let clk = scalars.get("dut_clk").cloned().unwrap_or(StdLogic::Zero);
        let rst_n = scalars.get("dut_rst_n").cloned().unwrap_or(StdLogic::One);

        if rst_n == StdLogic::Zero {
            new_vectors.insert("dut_data_out".to_string(), Logic9Vec::from_u64(0, 32));
        } else if clk == StdLogic::One {
            if let Some(din_vec) = vectors.get("dut_data_in") {
                if let Some(din_val) = din_vec.to_u64() {
                    let result = din_val * 3;
                    new_vectors.insert("dut_data_out".to_string(), Logic9Vec::from_u64(result, 32));
                }
            }
        }
    });

    // Cycle 1: Drive clock rising edge from SV side
    engine.drive_sv_net("tb_clk", Logic4Val::SCALAR_1);
    engine.drive_sv_net("tb_data_in", Logic4Val::from_u64(15));

    // Step delta cycles until settled
    let mut deltas = 0;
    while engine.step_delta_cycle().expect("Delta cycle execution error") {
        deltas += 1;
        assert!(deltas < 10, "Too many delta cycles in synchronous step");
    }

    // Verify VHDL side received inputs
    assert_eq!(engine.get_vhdl_scalar("dut_clk"), Some(StdLogic::One));
    assert_eq!(engine.get_vhdl_vector("dut_data_in").and_then(|v| v.to_u64()), Some(15));

    // Verify VHDL output computed (15 * 3 = 45) and propagated back to SV net
    assert_eq!(engine.get_vhdl_vector("dut_data_out").and_then(|v| v.to_u64()), Some(45));
    assert_eq!(engine.get_sv_net("tb_data_out").and_then(|v| v.to_u64()), Some(45));

    // Cycle 2: Advance time 10ns, drive clock falling edge
    engine.advance_time(10_000);
    engine.drive_sv_net("tb_clk", Logic4Val::SCALAR_0);

    while engine.step_delta_cycle().expect("Delta cycle error") {}
    assert_eq!(engine.get_vhdl_scalar("dut_clk"), Some(StdLogic::Zero));
    // Data out should hold 45
    assert_eq!(engine.get_sv_net("tb_data_out").and_then(|v| v.to_u64()), Some(45));
}

#[test]
fn test_mixed_kernel_delta_oscillation_guard() {
    let mut engine = MixedLanguageEngine::new();
    engine.max_delta_threshold = 20;

    engine.register_sv_net("sig_sv", Logic4Val::SCALAR_0);
    engine.register_vhdl_scalar("sig_vhdl", StdLogic::Zero);

    // Cross connect in infinite combinational inversion loop:
    // SV drives VHDL, VHDL process inverts and drives SV, which triggers SV drives VHDL...
    engine.bind_boundary("sig_sv", "sig_vhdl", BoundaryDirection::SvDrivesVhdl, 1);

    engine.register_vhdl_process("inverter", &["sig_vhdl"], |scalars, _, new_scalars, _| {
        if let Some(val) = scalars.get("sig_vhdl") {
            new_scalars.insert("sig_vhdl".to_string(), val.not());
        }
    });

    engine.drive_sv_net("sig_sv", Logic4Val::SCALAR_1);

    // Step delta cycles until threshold is tripped
    let mut tripped = false;
    for _ in 0..30 {
        match engine.step_delta_cycle() {
            Ok(has_more) => {
                if !has_more {
                    break;
                }
            }
            Err(e) => {
                assert!(e.contains("Delta Oscillation Guard Tripped"));
                tripped = true;
                break;
            }
        }
    }

    assert!(tripped, "Expected delta oscillation guard to trip on infinite combinational loop");
}
