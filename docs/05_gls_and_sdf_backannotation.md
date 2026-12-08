# Guide 05: Gate-Level Simulation (GLS) & SDF Back-Annotation

Gate-Level Simulation (GLS) is a mandatory phase of **Pre-Silicon Validation**. While RTL simulation verifies functional intent, GLS simulates the actual mapped logic gates and physical standard cells with realistic silicon delays.

---

## 1. Why GLS is Critical Before Tapeout

RTL simulation operates under idealized zero-delay or delta-cycle models. It **cannot** catch physical timing hazards that will destroy a manufactured chip:

* **Real Setup & Hold Violations:** Verifies whether synchronous flops violate minimum setup/hold windows under dynamic operational conditions.
* **X-Propagation & Reset Races:** Detects uninitialized flip-flops or registers that power up in unknown (`X`) states.
* **Glitches on Asynchronous Resets:** Verifies that combinational logic driving asynchronous reset pins does not glitch and reset state machines mid-operation.
* **Multi-Cycle & False Path Validation:** Proves whether timing exceptions declared in SDC files (e.g. `set_false_path`, `set_multicycle_path`) were actually safe or if they cause functional failure.

---

## 2. The SDF (Standard Delay Format) Mechanism

The physical layout flow (OpenROAD or commercial PnR) extracts parasitic resistances and capacitances (RC) from the routed metal wires and generates an **SDF file (IEEE 1497 standard)**:

* **IOPATH:** Delay from gate input to gate output.
* **INTERCONNECT:** Delay along metal routing wires between cells.
* **SETUP / HOLD:** Timing check requirements for flip-flops and latches.

### Example SDF Segment:
```text
(DELAYFILE
  (SDFVERSION "3.0")
  (DESIGN "chip_top")
  (DATE "Nov 12 2026")
  (VENDOR "SkyWater 130nm")
  (PROGRAM "OpenROAD")
  (TIMESCALE 1ps)
  (CELL
    (CELLTYPE "sky130_fd_sc_hd__dfxtp_1")
    (INSTANCE dut.reg_q_reg)
    (DELAY
      (ABSOLUTE
        (IOPATH CLK Q (120:150:180) (110:140:170))
      )
    )
    (TIMINGCHECK
      (SETUP D (posedge CLK) (45:60:75))
      (HOLD  D (posedge CLK) (10:15:20))
    )
  )
)
```

---

## 3. Back-Annotating SDF in the Testbench

In your top-level testbench, attach the SDF file to the design under test instance:

```systemverilog
`timescale 1ns/1ps

module top_tb_gls;
  // Signals
  logic clk, rst_n, valid_in, ready_in, valid_out;
  logic [31:0] data_in, data_out;

  // Instantiate Synthesized / Post-PnR Gate-Level Netlist
  chip_top dut (
    .clk(clk),
    .rst_n(rst_n),
    .valid_in(valid_in),
    .data_in(data_in),
    .ready_in(ready_in),
    .valid_out(valid_out),
    .data_out(data_out)
  );

  // SDF Back-Annotation Block
  initial begin
    `ifdef USE_SDF
      $display("[GLS INFO] Annotating SDF timing delays from chip_layout.sdf...");
      // Arguments: ("sdf_file", instance, "config_file", "log_file", "MTM_SPEC")
      $sdf_annotate("chip_layout.sdf", top_tb_gls.dut, , "sdf_annotate.log", "MAXIMUM");
    `else
      $display("[GLS INFO] Running unannotated unit-delay gate simulation.");
    `endif
  end

  // Clocks and stimulus replay from stimulus_log.json
  // ...
endmodule
```

---

## 4. Running GLS in QuestaSim and Icarus Verilog

### Running GLS in QuestaSim:
Include the foundry standard cell simulation models (Verilog functional models for gates like NAND, NOR, D-FlipFlops):
```bash
# 1. Compile foundry standard cell models
vlog -work work /path/to/pdk/sky130_fd_sc_hd.v

# 2. Compile post-PnR gate netlist
vlog -work work chip_top_gls.v

# 3. Compile GLS testbench
vlog -work work top_tb_gls.sv

# 4. Simulate with timing checks enabled
vsim -t 1ps -voptargs="+acc" +sdf_verbose +notimingchecks=0 -sdfmax /top_tb_gls/dut=chip_layout.sdf top_tb_gls
```

### Running GLS in Open-Source Icarus Verilog:
```bash
# Compile with standard cell models and gate netlist
iverilog -g2012 -Ttyp -o gls_sim.vvp \
  /path/to/pdk/sky130_fd_sc_hd.v \
  chip_top_gls.v \
  top_tb_gls.sv

# Run simulation
vvp gls_sim.vvp
```

---

## 5. GLS Debugging Strategy: Resolving Unknowns (`X`)

1. **Check Reset Deassertion:** Ensure that `rst_n` deasserts on the falling edge of `clk` or satisfies the reset recovery/removal timing checks.
2. **Setup/Hold Notifiers:** When a timing violation occurs in GLS, flip-flop simulation models typically drive `X` on their `Q` outputs. Check the simulation transcript for:
   ```text
   ** Error: /path/to/pdk/sky130_fd_sc_hd.v(1452): $setuphold violation at time 12450 ps
   ```
3. **Trace back from `X`:** Use VCD waveforms in GTKWave to trace the first gate whose output transitioned from `0/1` to `X`.

