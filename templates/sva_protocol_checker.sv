// ==============================================================================
// Module: sva_protocol_checker.sv
// Purpose: Production-grade SystemVerilog Assertions (SVA) checker block for
//          protocol compliance, handshake verification, and stability checks.
// ==============================================================================

`timescale 1ns/1ps

module sva_protocol_checker #(
    parameter int DATA_WIDTH = 32
)(
    input logic                  clk,
    input logic                  rst_n,
    input logic                  valid_in,
    input logic [DATA_WIDTH-1:0] data_in,
    input logic                  ready_in,
    input logic                  valid_out,
    input logic [DATA_WIDTH-1:0] data_out
);

    // ==========================================================================
    // 1. Reset Property: While reset is asserted, outputs must remain quiescent
    // ==========================================================================
    property p_reset_quiescent;
        @(posedge clk) !rst_n |-> (valid_out == 1'b0);
    endproperty
    a_reset_quiescent: assert property (p_reset_quiescent)
        else $error("[SVA ERROR] valid_out was active while rst_n is low!");

    // ==========================================================================
    // 2. Handshake Stability: Once VALID is asserted, it MUST stay high until READY
    // ==========================================================================
    property p_valid_hold_until_ready;
        @(posedge clk) disable iff (!rst_n)
        (valid_in && !ready_in) |=> valid_in;
    endproperty
    a_valid_hold: assert property (p_valid_hold_until_ready)
        else $error("[SVA ERROR] valid_in dropped before ready_in was asserted!");

    // ==========================================================================
    // 3. Data Stability: Payload data MUST NOT change while waiting for READY
    // ==========================================================================
    property p_data_stable_during_backpressure;
        @(posedge clk) disable iff (!rst_n)
        (valid_in && !ready_in) |=> $stable(data_in);
    endproperty
    a_data_stable: assert property (p_data_stable_during_backpressure)
        else $error("[SVA ERROR] data_in changed value while waiting for handshake!");

    // ==========================================================================
    // 4. Unknown State Detection: No inputs or outputs should contain X or Z
    // ==========================================================================
    property p_no_unknown_valid;
        @(posedge clk) disable iff (!rst_n)
        !$isunknown(valid_in) && !$isunknown(valid_out);
    endproperty
    a_no_unknown: assert property (p_no_unknown_valid)
        else $error("[SVA ERROR] Unknown value (X or Z) detected on valid signals!");

    // ==========================================================================
    // 5. Functional Coverage: Record handshake scenarios
    // ==========================================================================
    // Coverage of single-cycle transfer vs. backpressured transfer
    c_single_cycle_transfer: cover property (
        @(posedge clk) disable iff (!rst_n) valid_in && ready_in
    );

    c_backpressured_transfer: cover property (
        @(posedge clk) disable iff (!rst_n) valid_in && !ready_in ##[1:10] ready_in
    );

endmodule

