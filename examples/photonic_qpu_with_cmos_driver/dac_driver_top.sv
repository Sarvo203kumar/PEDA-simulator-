`timescale 1ns/1ps

module dac_driver_top #(
    parameter logic [15:0] DAC_INIT_0 = 16'h4865,
    parameter logic [15:0] DAC_INIT_1 = 16'h0000
) (
    input  logic        clk,
    input  logic        rst_n,
    input  logic        det_out_0,
    output logic [15:0] heater_dac_0,
    output logic [15:0] heater_dac_1
);

    always_ff @(posedge clk or negedge rst_n) begin
        if (!rst_n) begin
            heater_dac_0 <= DAC_INIT_0;
            heater_dac_1 <= DAC_INIT_1;
        end else if (det_out_0) begin
            // Closed-loop feedback increment upon single-photon click
            heater_dac_0 <= heater_dac_0 + 16'd1;
        end
    end

endmodule
