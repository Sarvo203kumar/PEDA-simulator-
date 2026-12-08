//! Integration Test: IEEE 1800-2023 VPI Cycle-Accurate Golden Replay Test
//!
//! Validates:
//! 1. Registration of hardware signals (`clk`, `rst_n`, `valid_in`, `data_in`, `ready_in`, `valid_out`, `data_out`).
//! 2. VPI value driving (`vpi_put_value`) with hex and int formats.
//! 3. Posedge clock callback (`cbValueChange`) triggering pipeline stage evaluation and NBA commit.
//! 4. Verification of output values with `vpi_get_value`.

use ffi::vpi::*;
use sim_core::logic4::Logic4Val;
use std::ffi::{c_char, CString};

static mut PIPE_VALID: u32 = 0;
static mut PIPE_DATA: u32 = 0;
static mut DUT_CLK: vpiHandle = std::ptr::null_mut();
static mut DUT_RST_N: vpiHandle = std::ptr::null_mut();
static mut DUT_VALID_IN: vpiHandle = std::ptr::null_mut();
static mut DUT_DATA_IN: vpiHandle = std::ptr::null_mut();
static mut DUT_READY_IN: vpiHandle = std::ptr::null_mut();
static mut DUT_VALID_OUT: vpiHandle = std::ptr::null_mut();
static mut DUT_DATA_OUT: vpiHandle = std::ptr::null_mut();

unsafe extern "C" fn hardware_clock_edge_cb(cb_data: *mut s_cb_data) -> i32 {
    unsafe {
        if cb_data.is_null() {
            return 0;
        }
        let mut clk_val = s_vpi_value {
            format: vpiIntVal,
            value: u_vpi_value { integer: 0 },
        };
        vpi_get_value(DUT_CLK, &mut clk_val);

        // Only evaluate on rising edge (0 -> 1)
        if clk_val.value.integer == 1 {
            let mut rst_val = s_vpi_value {
                format: vpiIntVal,
                value: u_vpi_value { integer: 0 },
            };
            vpi_get_value(DUT_RST_N, &mut rst_val);

            if rst_val.value.integer == 0 {
                PIPE_VALID = 0;
                PIPE_DATA = 0;
                let mut zero_val = s_vpi_value {
                    format: vpiIntVal,
                    value: u_vpi_value { integer: 0 },
                };
                vpi_put_value(DUT_VALID_OUT, &mut zero_val, std::ptr::null_mut(), vpiNoDelay);
                vpi_put_value(DUT_DATA_OUT, &mut zero_val, std::ptr::null_mut(), vpiNoDelay);
            } else {
                // Commit previous cycle's pipeline output
                let mut out_valid = s_vpi_value {
                    format: vpiIntVal,
                    value: u_vpi_value {
                        integer: PIPE_VALID as i32,
                    },
                };
                let mut out_data = s_vpi_value {
                    format: vpiIntVal,
                    value: u_vpi_value {
                        integer: PIPE_DATA as i32,
                    },
                };
                vpi_put_value(DUT_VALID_OUT, &mut out_valid, std::ptr::null_mut(), vpiNoDelay);
                vpi_put_value(DUT_DATA_OUT, &mut out_data, std::ptr::null_mut(), vpiNoDelay);

                // Sample current inputs for next cycle
                let mut vin_val = s_vpi_value {
                    format: vpiIntVal,
                    value: u_vpi_value { integer: 0 },
                };
                let mut din_val = s_vpi_value {
                    format: vpiIntVal,
                    value: u_vpi_value { integer: 0 },
                };
                let mut rdy_val = s_vpi_value {
                    format: vpiIntVal,
                    value: u_vpi_value { integer: 0 },
                };

                vpi_get_value(DUT_VALID_IN, &mut vin_val);
                vpi_get_value(DUT_DATA_IN, &mut din_val);
                vpi_get_value(DUT_READY_IN, &mut rdy_val);

                if vin_val.value.integer == 1 && rdy_val.value.integer == 1 {
                    PIPE_VALID = 1;
                    PIPE_DATA = din_val.value.integer as u32;
                } else {
                    PIPE_VALID = 0;
                }
            }
        }
    }
    0
}

#[test]
fn test_vpi_cycle_accurate_cocotb_replay() {
    with_vpi_engine(|eng| {
        eng.register_module("dut");
        eng.register_signal("dut.clk", 1, vpiInput, false, Logic4Val::ZERO);
        eng.register_signal("dut.rst_n", 1, vpiInput, false, Logic4Val::ZERO);
        eng.register_signal("dut.valid_in", 1, vpiInput, false, Logic4Val::ZERO);
        eng.register_signal("dut.data_in", 32, vpiInput, false, Logic4Val::ZERO);
        eng.register_signal("dut.ready_in", 1, vpiInput, false, Logic4Val::ONE);
        eng.register_signal("dut.valid_out", 1, vpiOutput, true, Logic4Val::ZERO);
        eng.register_signal("dut.data_out", 32, vpiOutput, true, Logic4Val::ZERO);
    });

    unsafe {
        DUT_CLK = vpi_handle_by_name(c"dut.clk".as_ptr(), std::ptr::null_mut());
        DUT_RST_N = vpi_handle_by_name(c"dut.rst_n".as_ptr(), std::ptr::null_mut());
        DUT_VALID_IN = vpi_handle_by_name(c"dut.valid_in".as_ptr(), std::ptr::null_mut());
        DUT_DATA_IN = vpi_handle_by_name(c"dut.data_in".as_ptr(), std::ptr::null_mut());
        DUT_READY_IN = vpi_handle_by_name(c"dut.ready_in".as_ptr(), std::ptr::null_mut());
        DUT_VALID_OUT = vpi_handle_by_name(c"dut.valid_out".as_ptr(), std::ptr::null_mut());
        DUT_DATA_OUT = vpi_handle_by_name(c"dut.data_out".as_ptr(), std::ptr::null_mut());

        assert!(!DUT_CLK.is_null());
        assert!(!DUT_RST_N.is_null());

        let mut cb_record = s_cb_data {
            reason: cbValueChange,
            cb_rtn: Some(hardware_clock_edge_cb),
            obj: DUT_CLK,
            time: std::ptr::null_mut(),
            value: std::ptr::null_mut(),
            index: 0,
            user_data: std::ptr::null_mut(),
        };
        let cb_h = vpi_register_cb(&mut cb_record);
        assert!(!cb_h.is_null());

        // Helper closures to drive clock
        let step_clock = || {
            let mut val_0 = s_vpi_value {
                format: vpiIntVal,
                value: u_vpi_value { integer: 0 },
            };
            let mut val_1 = s_vpi_value {
                format: vpiIntVal,
                value: u_vpi_value { integer: 1 },
            };
            vpi_put_value(DUT_CLK, &mut val_0, std::ptr::null_mut(), vpiNoDelay);
            vpi_put_value(DUT_CLK, &mut val_1, std::ptr::null_mut(), vpiNoDelay);
        };

        // 1. Reset DUT
        let mut rst_0 = s_vpi_value {
            format: vpiIntVal,
            value: u_vpi_value { integer: 0 },
        };
        let mut rst_1 = s_vpi_value {
            format: vpiIntVal,
            value: u_vpi_value { integer: 1 },
        };
        vpi_put_value(DUT_RST_N, &mut rst_0, std::ptr::null_mut(), vpiNoDelay);
        vpi_put_value(DUT_READY_IN, &mut rst_1, std::ptr::null_mut(), vpiNoDelay);
        step_clock();
        step_clock();
        vpi_put_value(DUT_RST_N, &mut rst_1, std::ptr::null_mut(), vpiNoDelay);
        step_clock();

        // 2. Drive Vector 0: valid_in=1, data_in=0x12345678
        let hex_0 = CString::new("12345678").unwrap();
        let mut data_vec0 = s_vpi_value {
            format: vpiHexStrVal,
            value: u_vpi_value {
                str: hex_0.as_ptr() as *mut c_char,
            },
        };
        let mut vin_1 = s_vpi_value {
            format: vpiIntVal,
            value: u_vpi_value { integer: 1 },
        };
        vpi_put_value(DUT_VALID_IN, &mut vin_1, std::ptr::null_mut(), vpiNoDelay);
        vpi_put_value(DUT_DATA_IN, &mut data_vec0, std::ptr::null_mut(), vpiNoDelay);
        step_clock();

        // 3. Drive Vector 1: valid_in=1, data_in=0xCAFEBABE. Check Vector 0 output!
        let hex_1 = CString::new("CAFEBABE").unwrap();
        let mut data_vec1 = s_vpi_value {
            format: vpiHexStrVal,
            value: u_vpi_value {
                str: hex_1.as_ptr() as *mut c_char,
            },
        };
        vpi_put_value(DUT_DATA_IN, &mut data_vec1, std::ptr::null_mut(), vpiNoDelay);
        step_clock();

        let mut read_dout = s_vpi_value {
            format: vpiIntVal,
            value: u_vpi_value { integer: 0 },
        };
        vpi_get_value(DUT_DATA_OUT, &mut read_dout);
        assert_eq!(
            read_dout.value.integer as u32, 0x12345678,
            "Vector 0 output must equal 0x12345678"
        );

        // 4. Drive Vector 2: valid_in=1, data_in=0xDEADBEEF. Check Vector 1 output!
        let hex_2 = CString::new("DEADBEEF").unwrap();
        let mut data_vec2 = s_vpi_value {
            format: vpiHexStrVal,
            value: u_vpi_value {
                str: hex_2.as_ptr() as *mut c_char,
            },
        };
        vpi_put_value(DUT_DATA_IN, &mut data_vec2, std::ptr::null_mut(), vpiNoDelay);
        step_clock();

        vpi_get_value(DUT_DATA_OUT, &mut read_dout);
        assert_eq!(
            read_dout.value.integer as u32, 0xCAFEBABE,
            "Vector 1 output must equal 0xCAFEBABE"
        );

        // 5. Drive Vector 3: valid_in=0. Check Vector 2 output!
        let mut vin_0 = s_vpi_value {
            format: vpiIntVal,
            value: u_vpi_value { integer: 0 },
        };
        vpi_put_value(DUT_VALID_IN, &mut vin_0, std::ptr::null_mut(), vpiNoDelay);
        step_clock();

        vpi_get_value(DUT_DATA_OUT, &mut read_dout);
        assert_eq!(
            read_dout.value.integer as u32, 0xDEADBEEF,
            "Vector 2 output must equal 0xDEADBEEF"
        );

        vpi_remove_cb(cb_h);
        vpi_free_object(DUT_CLK);
        vpi_free_object(DUT_RST_N);
        vpi_free_object(DUT_VALID_IN);
        vpi_free_object(DUT_DATA_IN);
        vpi_free_object(DUT_READY_IN);
        vpi_free_object(DUT_VALID_OUT);
        vpi_free_object(DUT_DATA_OUT);
    }
}
