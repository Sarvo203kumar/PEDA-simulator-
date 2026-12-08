`timescale 1ns/1ps
module gls_smoke_top (input logic clk, input logic rst_n, output logic dac_ok);
    wire buf_net;
    sky130_smoke_buf u0 (.A(rst_n), .X(buf_net));
    assign dac_ok = buf_net;
endmodule
