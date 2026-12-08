# Guide 01: Extracting Simulation & Verification Data from QuestaSim

This document details how to extract all verifiable data from Siemens QuestaSim (ModelSim) using standard, documented interfaces and IEEE formats. This data forms the golden reference needed to reproduce or migrate test setups to open-source tools.

---

## 1. Waveform & Signal-Level Data Extraction

Waveform traces capture every bit-level transition across simulation time.

### Option A: Direct IEEE VCD Dump via Testbench
Standard SystemVerilog system tasks supported across all simulators:
```systemverilog
initial begin
  // 0 means record all levels of hierarchy below top_tb
  $dumpfile("sim_trace.vcd");
  $dumpvars(0, top_tb);
end
```

### Option B: VCD Dump via QuestaSim TCL Console
You can enable dumping without modifying HDL code by passing TCL commands to `vsim`:
```tcl
# Open VCD file
vcd file sim_trace.vcd

# Recursively record signals for the DUT
vcd add -r /top_tb/dut/*

# Run simulation
run -all

# Flush and close
vcd flush
quit -sim
```

### Option C: Converting Native WLF to VCD
QuestaSim records native `.wlf` (Wave Log Format) files by default when `log -r /*` is executed. You can convert `.wlf` files into standard `.vcd` files using the `wlf2vcd` CLI utility bundled with QuestaSim:
```bash
# Basic conversion
wlf2vcd vsim.wlf -o sim_trace.vcd

# Filter specific signals using a signal definition file
wlf2vcd -f signals.txt vsim.wlf -o filtered_trace.vcd
```

---

## 2. Power & Switching Activity Extraction (SAIF)

Switching Activity Interchange Format (SAIF) records toggle rates, static probability, and activity factors for power estimation.

### Generating SAIF in QuestaSim:
```tcl
# Start power monitoring on the design under test
power add -r /top_tb/dut/*

# Run your test stimulus
run -all

# Generate the backward SAIF file
power report -all -bsaif activity.saif
```
* **Use Case:** The resulting `activity.saif` file can be fed into open-source power analysis tools or synthesis tools (like Yosys/OpenROAD) to evaluate dynamic power dissipation accurately.

---

## 3. Coverage Database Extraction (UCDB)

QuestaSim stores code coverage (statement, branch, condition, toggle, FSM) and functional coverage (covergroups, coverpoints, assertions) in its proprietary Unified Coverage Database (`.ucdb`).

### Saving Coverage in Simulation:
Run simulation with coverage collection enabled:
```tcl
vsim -coverage -cvgperinstance top_tb
run -all
coverage save -onexit my_test_coverage.ucdb
```

### Merging Multiple Test Runs:
```bash
vcover merge merged_coverage.ucdb run1.ucdb run2.ucdb run3.ucdb
```

### Exporting UCDB to Readable Text / HTML / XML:
QuestaSim provides the `vcover report` command to export raw data:
```bash
# 1. Detailed Plain Text Report
vcover report -text -verbose -output coverage_summary.txt merged_coverage.ucdb

# 2. Detailed HTML Interactive Report
vcover report -html -htmldir html_coverage_report merged_coverage.ucdb

# 3. Code Coverage by Source File
vcover report -source -output coverage_source.txt merged_coverage.ucdb

# 4. XML / CSV Output for Programmatic Parsing
vcover report -xml -output coverage_data.xml merged_coverage.ucdb
```

---

## 4. Transaction-Level Extraction (UVM & DPI-C)

For complex testbenches (e.g., PCIe, AXI, Ethernet), dumping every gate transition produces gigabytes of VCD data. Exporting high-level transactions is much cleaner and faster.

### Method A: JSON Export from UVM Monitors
Add serialization inside your monitor or scoreboard:
```systemverilog
class axi_stream_monitor extends uvm_monitor;
  int log_file;

  virtual function void build_phase(uvm_phase phase);
    super.build_phase(phase);
    log_file = $fopen("stimulus_log.json", "w");
    $fdisplay(log_file, "[");
  endfunction

  virtual task run_phase(uvm_phase phase);
    forever begin
      @(posedge vif.clk);
      if (vif.tvalid && vif.tready) begin
        $fdisplay(log_file, 
          "  {\"time\": %0t, \"data\": \"0x%0h\", \"last\": %0b},",
          $time, vif.tdata, vif.tlast
        );
      end
    end
  endtask

  virtual function void final_phase(uvm_phase phase);
    $fdisplay(log_file, "  {\"time\": %0t, \"event\": \"EOF\"}\n]", $time);
    $fclose(log_file);
  endfunction
endclass
```

### Method B: Streaming via DPI-C
Export vectors directly to an external C/C++ or Python process:
```systemverilog
// In SystemVerilog:
import "DPI-C" function void record_transaction(
  input longint sim_time, 
  input int addr, 
  input int data, 
  input bit is_write
);

// Call whenever a transaction completes:
record_transaction($time, vif.addr, vif.data, vif.write_en);
```
```c
// In C (compiled into a shared library .so/.dll):
#include <stdio.h>
#include "svdpi.h"

void record_transaction(long long sim_time, int addr, int data, unsigned char is_write) {
    static FILE *f = NULL;
    if (!f) f = fopen("dpi_transactions.csv", "w");
    fprintf(f, "%lld,%u,%u,%d\n", sim_time, addr, data, (int)is_write);
    fflush(f);
}
```

---

## Summary of Outputs for Open-Source Migration

1. **`sim_trace.vcd`:** Used to cross-check signal timing and waveforms against Verilator/Icarus in GTKWave.
2. **`stimulus_log.json` / `transactions.csv`:** Used as test vectors for replay in Cocotb or C++ testbenches.
3. **`coverage_summary.txt`:** Used to establish the coverage target for open-source regression suites.

