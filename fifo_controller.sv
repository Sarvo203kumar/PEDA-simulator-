// ====================================================================
// Module: fifo_controller.sv (IEEE 1800-2023 SystemVerilog)
// ====================================================================
`timescale 1ns / 1ps

module fifo_controller #(
    parameter int ADDR_WIDTH = 32,
    parameter int DATA_WIDTH = 32,
    parameter int FIFO_DEPTH = 16
)(
    input  logic                   clk,
    input  logic                   rst_n,
    input  logic                   valid,
    output logic                   ready,
    input  logic [ADDR_WIDTH-1:0]  addr,
    input  logic [DATA_WIDTH-1:0]  wdata,
    output logic [DATA_WIDTH-1:0]  rdata,
    output logic [2:0]             state
);

    typedef enum logic [2:0] { IDLE=3'b000, REQ=3'b001, WAIT=3'b010, ACK=3'b011 } fsm_t;
    fsm_t current_state, next_state;
    logic [DATA_WIDTH-1:0] mem_array [0:FIFO_DEPTH-1];

    // Combinational Next-State Logic
    always_comb begin
        next_state = current_state;
        case (current_state)
            IDLE: if (valid) next_state = REQ;
            REQ:  next_state = WAIT;
            WAIT: next_state = ACK;
            ACK:  next_state = IDLE;
            default: next_state = IDLE;
        endcase
    end

    // Clocked Sequential FSM State Transition
    always_ff @(posedge clk or negedge rst_n) begin
        if (!rst_n) begin
            current_state <= IDLE;
            ready         <= 1'b0;
            rdata         <= '0;
        end else begin
            current_state <= next_state;
            case (current_state)
                IDLE: begin
                    ready <= 1'b1;
                end
                REQ: begin
                    mem_array[addr[5:2]] <= wdata;
                    ready <= 1'b0;
                end
                WAIT: begin
                    ready <= 1'b0;
                end
                ACK: begin
                    rdata <= mem_array[addr[5:2]] ^ 32'h55555555;
                    ready <= 1'b1;
                end
                default: ready <= 1'b0;
            endcase
        end
    end

    // SVA Assertion Checkers
    property p_handshake;
        @(posedge clk) disable iff (!rst_n)
        valid && !ready |=> valid;
    endproperty
    assert_handshake: assert property (p_handshake);

endmodule
