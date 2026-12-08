// ==============================================================================
// Module: testbench_vector_dumper.sv
// Purpose: Reusable SystemVerilog interface sniffer that logs clock-synchronized
//          stimulus and response vectors into a JSON file for open-source replay.
// ==============================================================================

`timescale 1ns/1ps

module testbench_vector_dumper #(
    parameter string LOG_FILE_PATH = "stimulus_log.json",
    parameter int    DATA_WIDTH    = 32
)(
    input  logic                  clk,
    input  logic                  rst_n,
    input  logic                  valid_in,
    input  logic [DATA_WIDTH-1:0] data_in,
    input  logic                  ready_in,
    input  logic                  valid_out,
    input  logic [DATA_WIDTH-1:0] data_out
);

    int file_fd;
    bit first_entry = 1;

    initial begin
        file_fd = $fopen(LOG_FILE_PATH, "w");
        if (!file_fd) begin
            $display("[ERROR] Failed to open vector dump file: %s", LOG_FILE_PATH);
            $finish;
        end
        $fdisplay(file_fd, "[");
    end

    // Sample signals on every active clock edge
    always @(posedge clk) begin
        if (rst_n) begin
            // Record when valid transactions occur
            if (valid_in || valid_out) begin
                if (!first_entry) begin
                    $fdisplay(file_fd, ",");
                end
                first_entry = 0;

                $fdisplay(file_fd, "  {");
                $fdisplay(file_fd, "    \"time\": %0t,", $time);
                $fdisplay(file_fd, "    \"valid_in\": %0b,", valid_in);
                $fdisplay(file_fd, "    \"data_in\": \"0x%0h\",", data_in);
                $fdisplay(file_fd, "    \"ready_in\": %0b,", ready_in);
                $fdisplay(file_fd, "    \"valid_out\": %0b,", valid_out);
                $fdisplay(file_fd, "    \"data_out\": \"0x%0h\"", data_out);
                $fwrite(file_fd,   "  }");
            end
        end
    end

    // Close JSON array on simulation completion
    final begin
        $fdisplay(file_fd, "\n]");
        $fclose(file_fd);
        $display("[INFO] Vector dump successfully written to %s", LOG_FILE_PATH);
    end

endmodule

