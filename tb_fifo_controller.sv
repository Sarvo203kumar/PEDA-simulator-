`timescale 1ns / 1ps

module tb_fifo_controller;
    parameter int ADDR_WIDTH = 32;
    parameter int DATA_WIDTH = 32;

    logic                   clk;
    logic                   rst_n;
    logic                   valid;
    logic                   ready;
    logic [ADDR_WIDTH-1:0]  addr;
    logic [DATA_WIDTH-1:0]  wdata;
    logic [DATA_WIDTH-1:0]  rdata;
    logic [2:0]             state;

    // Instantiate DUT
    fifo_controller #(
        .ADDR_WIDTH(ADDR_WIDTH),
        .DATA_WIDTH(DATA_WIDTH),
        .FIFO_DEPTH(16)
    ) dut (
        .clk(clk),
        .rst_n(rst_n),
        .valid(valid),
        .ready(ready),
        .addr(addr),
        .wdata(wdata),
        .rdata(rdata),
        .state(state)
    );

    // 100 MHz Clock Generation (10ns period)
    always #5 clk = ~clk;

    // Optional SDF Back-Annotation for GLS
    `ifdef BACKANNOTATE_SDF
    initial begin
        $display("[QUESTASIM GLS] Back-annotating extracted layout timing: work/extracted_soc_timing.sdf");
        $sdf_annotate("work/extracted_soc_timing.sdf", dut);
    end
    `endif

    // Safety watchdog timeout
    initial begin
        #5000;
        $display("[QUESTASIM TB] Safety Watchdog Timeout reached.");
        $finish;
    end

    initial begin
        $display("[QUESTASIM TB] Starting IEEE 1800-2023 Verification...");
        $dumpfile("work/vsim.vcd");
        $dumpvars(0, tb_fifo_controller);

        clk   = 0;
        rst_n = 0;
        valid = 0;
        addr  = 0;
        wdata = 0;

        // Reset sequence (20 ns)
        #20;
        rst_n = 1;
        $display("[QUESTASIM TB] Reset released at %0t ps", $time);

        // Transaction 1: Write to address 0x10
        @(posedge clk);
        valid = 1;
        addr  = 32'h0000_0010;
        wdata = 32'hDEAD_BEEF;
        @(posedge clk);
        while (!ready) @(posedge clk);
        valid = 0;

        // Transaction 2: Write to address 0x14
        repeat(2) @(posedge clk);
        valid = 1;
        addr  = 32'h0000_0014;
        wdata = 32'hCAFE_BABE;
        @(posedge clk);
        while (!ready) @(posedge clk);
        valid = 0;

        // Transaction 3: Burst Writes
        for (int i = 0; i < 8; i++) begin
            @(posedge clk);
            valid = 1;
            addr  = 32'h0000_0020 + (i * 4);
            wdata = 32'hA000_0000 + i;
            @(posedge clk);
            while (!ready) @(posedge clk);
            valid = 0;
        end

        repeat(10) @(posedge clk);
        $display("[QUESTASIM TB] Simulation completed successfully at %0t ps", $time);
        $finish;
    end

endmodule
