//! # Accellera SCE-MI 2.x Co-Emulation Integration Tests
//!
//! Validates:
//! - Transaction streaming pipes (Host Software <-> Hardware Emulator)
//! - EOM (End-Of-Message) packet delineation and multi-element framing
//! - Controlled clock (cclock) domain stepping and cycle synchronization
//! - C-ABI compatibility functions (`scemi_init`, `scemi_pipe_c_open`, `scemi_pipe_c_send`, `scemi_pipe_c_receive`)

use ffi::scemi::*;
use std::ffi::CString;
use std::ptr;

#[test]
fn test_scemi_rust_pipes_and_clock() {
    let scemi = SceMi::new("2.4".to_string(), None, ptr::null_mut());

    // 1. Open Input Transaction Pipe (Software -> Hardware, 32-bit words, depth 16)
    let in_pipe = scemi.open_pipe("top.dut.rx_pipe", 4, 16, SceMiPipeDirection::Input);
    assert_eq!(in_pipe.occupancy(), 0);

    // Send 4 x 32-bit transactions
    let tx_words: [u32; 4] = [0xDEADBEEF, 0xCAFEBABE, 0x01020304, 0x12345678];
    let tx_bytes: &[u8] = unsafe {
        std::slice::from_raw_parts(tx_words.as_ptr() as *const u8, 16)
    };

    let sent = in_pipe.send(tx_bytes, 4, true);
    assert_eq!(sent, 4);
    assert_eq!(in_pipe.occupancy(), 4);

    // Hardware emulator side consumes transactions
    for expected in &tx_words {
        let elem = in_pipe.hardware_consume().expect("Element should be available");
        let word = u32::from_ne_bytes(elem.data[0..4].try_into().unwrap());
        assert_eq!(word, *expected);
    }
    assert_eq!(in_pipe.occupancy(), 0);

    // 2. Open Output Transaction Pipe (Hardware -> Software, 32-bit words, depth 8)
    let out_pipe = scemi.open_pipe("top.dut.tx_pipe", 4, 8, SceMiPipeDirection::Output);

    // Hardware emulator emits response
    let rx_words: [u32; 2] = [0xAABBCCDD, 0x55AA55AA];
    out_pipe.hardware_emit(&rx_words[0].to_ne_bytes(), false);
    out_pipe.hardware_emit(&rx_words[1].to_ne_bytes(), true); // EOM = true

    let mut rx_buf = [0u8; 8];
    let (received_count, eom) = out_pipe.receive(&mut rx_buf, 2);
    assert_eq!(received_count, 2);
    assert!(eom, "EOM flag must be set on the last message");

    let w0 = u32::from_ne_bytes(rx_buf[0..4].try_into().unwrap());
    let w1 = u32::from_ne_bytes(rx_buf[4..8].try_into().unwrap());
    assert_eq!(w0, 0xAABBCCDD);
    assert_eq!(w1, 0x55AA55AA);

    // 3. Controlled Clock (cclock) testing
    scemi.register_clock("clk_100mhz", 10_000, 5_000); // 100MHz (10ns = 10,000ps)
    assert_eq!(scemi.get_clock_cycle("clk_100mhz"), 0);

    let cur = scemi.advance_clock("clk_100mhz", 250);
    assert_eq!(cur, 250);
    assert_eq!(scemi.get_clock_cycle("clk_100mhz"), 250);

    let cur2 = scemi.advance_clock("clk_100mhz", 150);
    assert_eq!(cur2, 400);
}

#[test]
fn test_scemi_c_abi_foreign_interface() {
    unsafe {
        let version_cstr = CString::new("2.4").unwrap();
        let handle = scemi_init(version_cstr.as_ptr(), None, ptr::null_mut());
        assert!(!handle.is_null());

        let pipe_name = CString::new("tb.dut.stream_in").unwrap();
        let pipe = scemi_pipe_c_open(handle, pipe_name.as_ptr(), 4, 32, SceMiPipeDirection::Input);
        assert!(!pipe.is_null());

        let test_data: [u32; 3] = [0x11111111, 0x22222222, 0x33333333];
        let sent = scemi_pipe_c_send(pipe, test_data.as_ptr() as *const _, 3, 1);
        assert_eq!(sent, 3);

        let clk_name = CString::new("emu_cclock").unwrap();
        let reg_rc = scemi_clock_register(handle, clk_name.as_ptr(), 5000, 2500);
        assert_eq!(reg_rc, 0);

        scemi_clock_advance(handle, clk_name.as_ptr(), 100);
        let cyc = scemi_clock_current_cycle(handle, clk_name.as_ptr());
        assert_eq!(cyc, 100);

        let svc_rc = scemi_service_loop(handle);
        assert_eq!(svc_rc, 0);

        scemi_pipe_c_close(pipe);
        scemi_shutdown(handle);
    }
}
