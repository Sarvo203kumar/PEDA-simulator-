// ==============================================================================
// Module: cdc_synchronizer.v
// Purpose: Dual-Stage (2-FF) Clock Domain Crossing (CDC) synchronizer with
//          synthesis placement attributes to maximize MTBF.
// ==============================================================================

`timescale 1ns/1ps

module cdc_synchronizer #(
    parameter int WIDTH = 1
)(
    input  wire             dest_clk,
    input  wire             dest_rst_n,
    input  wire [WIDTH-1:0] async_in,
    output wire [WIDTH-1:0] sync_out
);

    // Synthesis attribute prevents tools from optimizing away or placing
    // the two flip-flops far apart on the silicon die.
    (* ASYNC_REG = "TRUE" *) reg [WIDTH-1:0] stage1_reg;
    (* ASYNC_REG = "TRUE" *) reg [WIDTH-1:0] stage2_reg;

    always @(posedge dest_clk or negedge dest_rst_n) begin
        if (!dest_rst_n) begin
            stage1_reg <= {WIDTH{1'b0}};
            stage2_reg <= {WIDTH{1'b0}};
        end else begin
            stage1_reg <= async_in;
            stage2_reg <= stage1_reg;
        end
    end

    assign sync_out = stage2_reg;

endmodule

// ==============================================================================
// Module: reset_synchronizer.v
// Purpose: Asynchronous assert, synchronous deassert reset generator.
// ==============================================================================

module reset_synchronizer (
    input  wire clk,
    input  wire async_rst_n,
    output wire sync_rst_n
);

    (* ASYNC_REG = "TRUE" *) reg rst_ff1;
    (* ASYNC_REG = "TRUE" *) reg rst_ff2;

    always @(posedge clk or negedge async_rst_n) begin
        if (!async_rst_n) begin
            rst_ff1 <= 1'b0;
            rst_ff2 <= 1'b0;
        end else begin
            rst_ff1 <= 1'b1;
            rst_ff2 <= rst_ff1;
        end
    end

    assign sync_rst_n = rst_ff2;

endmodule

