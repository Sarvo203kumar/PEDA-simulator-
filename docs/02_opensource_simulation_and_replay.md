# Guide 02: Open-Source Simulation & Golden Vector Replay

This document explains how to set up an open-source verification environment using **Verilator**, **Icarus Verilog**, and **Cocotb**, and how to replay the test vectors extracted from QuestaSim to verify design equivalence.

---

## 1. Comparing Simulators

| Feature | QuestaSim | Verilator | Icarus Verilog | Cocotb (Python) |
| :--- | :--- | :--- | :--- | :--- |
| **License** | Proprietary Commercial | Open Source (LGPL) | Open Source (GPL) | Open Source (BSD) |
| **Model** | Event-driven (IEEE 1800) | Cycle-accurate 2-state compiler | Event-driven 4-state interpreter | Testbench framework (uses VPI) |
| **Speed** | Moderate to Fast | **Ultra-Fast (10x-100x)** | Moderate | Depends on backend simulator |
| **Best For** | Full UVM / SVA / Mixed-Signal | Regressions, Linting, Software Co-sim | Unit tests, quick VCD generation | Pythonic agile verification & replay |

---

## 2. Using Icarus Verilog (`iverilog`)

Icarus Verilog is ideal for simple event-driven simulations and generating VCD traces without requiring C++ compilation.

### Step 1: Compile and Simulate
```bash
# Compile Verilog sources and testbench
iverilog -g2012 -o sim.vvp top_tb.sv dut.sv

# Execute the simulation engine
vvp sim.vvp

# Optional: View generated VCD trace
gtkwave sim_trace.vcd
```

---

## 3. Using Verilator for High-Speed Verification

Verilator converts your synthesizable SystemVerilog code directly into high-performance multi-threaded C++ code.

### Step 1: Linting and C++ Code Generation
```bash
verilator -Wall --trace --cc dut.sv --exe tb_main.cpp
```
* `--trace`: Enables VCD/FST waveform generation.
* `--cc`: Compiles to C++.
* `--exe tb_main.cpp`: Links your C++ testbench wrapper.

### Step 2: C++ Wrapper (`tb_main.cpp`)
```cpp
#include <iostream>
#include "Vdut.h"
#include "verilated.h"
#include "verilated_vcd_c.h"

int main(int argc, char** argv) {
    Verilated::commandArgs(argc, argv);
    Vdut* top = new Vdut;

    // Enable tracing
    Verilated::traceEverOn(true);
    VerilatedVcdC* tfp = new VerilatedVcdC;
    top->trace(tfp, 99);
    tfp->open("verilator_trace.vcd");

    vluint64_t main_time = 0;
    while (!Verilated::gotFinish() && main_time < 1000) {
        // Toggle clock every 5 time units
        if ((main_time % 5) == 0) {
            top->clk = !top->clk;
        }

        // Evaluate model
        top->eval();
        tfp->dump(main_time);
        main_time++;
    }

    tfp->close();
    delete top;
    return 0;
}
```

### Step 3: Build & Execute
```bash
make -C obj_dir -f Vdut.mk Vdut
./obj_dir/Vdut
```

---

## 4. Replaying QuestaSim Vectors with Cocotb

Cocotb allows you to write testbenches in Python. By reading the JSON or CSV stimulus files exported from QuestaSim, Cocotb can drive the exact same inputs into the DUT and verify that the outputs match QuestaSim's responses.

### Python Cocotb Replay Script (`test_replay.py`):
```python
import cocotb
from cocotb.triggers import RisingEdge, Timer
from cocotb.clock import Clock
import json

@cocotb.test()
async def replay_questasim_vectors(dut):
    """Replays stimulus vectors dumped from QuestaSim."""
    
    # Start a 100MHz clock (10ns period)
    clock = Clock(dut.clk, 10, units="ns")
    cocotb.start_soon(clock.start())

    # Apply reset
    dut.rst_n.value = 0
    dut.in_valid.value = 0
    dut.in_data.value = 0
    await Timer(20, units="ns")
    await RisingEdge(dut.clk)
    dut.rst_n.value = 1
    await RisingEdge(dut.clk)

    # Load vectors exported from QuestaSim
    with open("templates/stimulus_log.json", "r") as f:
        vectors = json.load(f)

    for item in vectors:
        if item.get("event") == "EOF":
            break

        # Drive DUT inputs based on recorded stimulus
        await RisingEdge(dut.clk)
        dut.in_valid.value = 1
        dut.in_data.value = int(item["data"], 16)
        
        # Verify response matches expected golden outputs
        await RisingEdge(dut.clk)
        if "expected_out" in item:
            expected = int(item["expected_out"], 16)
            actual = dut.out_data.value.integer
            assert actual == expected, (
                f"Mismatch at time {cocotb.utils.get_sim_time('ns')}ns! "
                f"Expected: {hex(expected)}, Actual: {hex(actual)}"
            )

    dut._log.info("Replay completed successfully with 100% vector match!")
```

### Running Cocotb with Icarus or Verilator:
Using a standard `Makefile`:
```makefile
SIM ?= icarus
TOPLEVEL_LANG ?= verilog

VERILOG_SOURCES = $(PWD)/dut.sv
TOPLEVEL = dut
MODULE = test_replay

include $(shell cocotb-config --makefiles)/Makefile.sim
```
Run simulation:
```bash
make SIM=icarus
```

