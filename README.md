# Pure Rust Siemens QuestaSim Recreated Toolchain & Desktop Workbench

A complete, 100% native Pure Rust recreation of Siemens QuestaSim (`C:\questasim64_10.4e`), featuring a **Native Windows Desktop GUI Workbench** with an **interactive live HDL code editor**, a multi-cursor waveform viewer, an SVA verification monitor, Accellera UCIS coverage tracking, and the complete QuestaSim command-line toolchain suite (`vlog`, `vsim`, `vlib`, `vmap`, `vopt`, `vcom`, `vcover`, etc.) built with **zero C/C++ dependencies and zero license manager requirements**.

---

## 1. Quick Launch: Native Desktop GUI Workbench

To launch the graphical workbench, double-click [`run_gui.bat`](file:///d:/reverse%20engineering%20data/run_gui.bat) or run:

```cmd
.\target\release\sim_gui.exe
```

### Key GUI Features:
- **Live HDL Code Editor (`[Source]` Tab)**:
  - Multiline editor with crisp `Consolas` monospace font and dark-mode styling (`rgb(24, 24, 30)`).
  - Edit Verilog / SystemVerilog code in real-time.
  - Click **`[Compile]`** (or press `Ctrl+B` or type `vlog` in console) to instantly parse and re-elaborate your module on the fly!
  - Click **`[Save]`** (or press `Ctrl+S` or type `save` in console) to save your code to disk.
- **Waveform Viewer (`[Wave]` Tab)**:
  - Dual timing markers: **Cursor 1 (C1, Yellow)** and **Marker 2 (M2, Cyan)** with real-time delta $\Delta t$ and frequency $f = 1/\Delta t$.
  - Radix formatting: `Hexadecimal`, `Decimal`, `Binary`, and `ASCII`.
  - Zoom controls: `Zoom In`, `Zoom Out`, and `Zoom Full`.
- **Accellera UCIS Coverage & SVA Monitor (`[Coverage]` Tab)**:
  - Real-time progress bars for statement, branch, toggle, and FSM coverage.
  - SVA assertion table tracking active, pass, fail, and vacuous evaluations.
- **Command Input Bar (`VSIM >`)**:
  - Interactive simulator prompt supporting:
    `run 100ns`, `run -all`, `step`, `restart`, `examine <signal>`, `vlog`, `save`, `radix <hex|dec|bin>`, `view <wave|source|coverage>`, `clear`, `help`.

---

## 2. Recreated QuestaSim Command-Line Toolchain (`target\release\`)

All core executables from `C:\questasim64_10.4e\win64` have been recreated in pure Rust and compiled into [`target\release\`](file:///d:/reverse%20engineering%20data/target/release/):

| Tool | Binary Path | QuestaSim Role | Example Usage |
| :--- | :--- | :--- | :--- |
| **`vlib`** | [`target/release/vlib.exe`](file:///d:/reverse%20engineering%20data/target/release/vlib.exe) | Design library creator & `_info` manager | `vlib work` |
| **`vmap`** | [`target/release/vmap.exe`](file:///d:/reverse%20engineering%20data/target/release/vmap.exe) | `modelsim.ini` library mapping utility | `vmap work ./work` |
| **`vdir`** | [`target/release/vdir.exe`](file:///d:/reverse%20engineering%20data/target/release/vdir.exe) | Library unit directory inspector | `vdir work` |
| **`vdel`** | [`target/release/vdel.exe`](file:///d:/reverse%20engineering%20data/target/release/vdel.exe) | Library design unit remover | `vdel -lib work -all` |
| **`vlog`** | [`target/release/vlog.exe`](file:///d:/reverse%20engineering%20data/target/release/vlog.exe) | IEEE 1800-2023 SystemVerilog compiler | `vlog -sv -work work fifo_controller.sv` |
| **`vcom`** | [`target/release/vcom.exe`](file:///d:/reverse%20engineering%20data/target/release/vcom.exe) | IEEE 1076 VHDL compiler (87/93/2002/2008) | `vcom -2008 -work work counter.vhd` |
| **`vopt`** | [`target/release/vopt.exe`](file:///d:/reverse%20engineering%20data/target/release/vopt.exe) | Design flattener & `+acc` optimizer | `vopt work.fifo_controller -o opt_top +acc` |
| **`vsim`** | [`target/release/vsim.exe`](file:///d:/reverse%20engineering%20data/target/release/vsim.exe) | Stratified DES engine (CLI batch or GUI) | `vsim -c work.opt_top -do "run 100ns; quit"` |
| **`wlf2vcd`** | [`target/release/wlf2vcd.exe`](file:///d:/reverse%20engineering%20data/target/release/wlf2vcd.exe) | WLF to standard IEEE 1364 VCD converter | `wlf2vcd vsim.wlf -o vsim.vcd` |
| **`vcd2wlf`** | [`target/release/vcd2wlf.exe`](file:///d:/reverse%20engineering%20data/target/release/vcd2wlf.exe) | VCD to QuestaSim WLF converter | `vcd2wlf vsim.vcd vsim.wlf` |
| **`vcover`** | [`target/release/vcover.exe`](file:///d:/reverse%20engineering%20data/target/release/vcover.exe) | Accellera UCIS coverage reporter | `vcover report -summary -details vsim.ucdb` |
| **`verror`** | [`target/release/verror.exe`](file:///d:/reverse%20engineering%20data/target/release/verror.exe) | Diagnostic error code lookup utility | `verror 3001` |
| **`vish`** | [`target/release/vish.exe`](file:///d:/reverse%20engineering%20data/target/release/vish.exe) | Visual Shell / GUI host launcher | `vish` |
| **`questasim`**| [`target/release/questasim.exe`](file:///d:/reverse%20engineering%20data/target/release/questasim.exe)| Master QuestaSim launcher | `questasim` |

---

# Complete Pre-Silicon Validation & Open-Source Silicon Reference Suite

This repository contains the complete end-to-end framework for **Pre-Silicon (Pre-Si) Validation**, verification vector extraction, formal proofs, timing simulation, and automated physical implementation targeting **OASIS (`.oas`) / GDSII (`.gds`)** foundry tapeouts.

---

## 1. Full Pre-Silicon Validation Architecture

The suite covers all 8 verification gates mandated by top-tier semiconductor companies before tapeout signoff:

```mermaid
flowchart TD
    subgraph S1 ["Phase 1: RTL Functional DV & Static Checks"]
        RTL["Synthesizable RTL"] --> LINT["Static Lint (Verilator)"]
        RTL --> CDC["CDC & Reset Sync (Guide 07)"]
        RTL --> UVM["Functional DV / UVM / Cocotb (Guide 01, 02)"]
        RTL --> SVA["Assertion-Based Verification (Guide 06)"]
    end

    subgraph S2 ["Phase 2: Formal Signoff & Synthesis"]
        UVM --> SYNTH["Logic Synthesis (Yosys)"]
        SYNTH --> LEC["Logical Equivalence Checking / LEC (Guide 06)"]
    end

    subgraph S3 ["Phase 3: Physical Implementation & Timing"]
        SYNTH --> PNR["Place & Route / CTS (OpenROAD)"]
        PNR --> STA["Static Timing Analysis (OpenSTA)"]
        STA --> SDF["SDF Timing Extraction (Guide 05)"]
        SDF --> GLS["Gate-Level Simulation / GLS (Guide 05)"]
    end

    subgraph S4 ["Phase 4: Physical Signoff & Tapeout"]
        PNR --> PV["DRC & LVS Signoff (Magic & KLayout)"]
        PV --> OASIS["OASIS (.oas) Mask Layout (Guide 03)"]
        OASIS --> FAB["Foundry Tapeout (SkyWater / GF)"]
    end
```

---

## 2. Repository Directory Structure

```
d:/reverse engineering data/
├── README.md                                 # Master architecture & pre-silicon signoff index
├── docs/
│   ├── 01_questasim_data_extraction_guide.md # Waveforms (VCD/WLF), SAIF, UCDB, and DPI-C extraction
│   ├── 02_opensource_simulation_and_replay.md # Vector replay with Verilator, Icarus, and Cocotb
│   ├── 03_rtl_to_oasis_tapeout_flow.md       # Open-source ASIC physical design to OASIS/GDSII
│   ├── 04_pre_silicon_validation_master_plan.md # Master verification plan & 8-gate signoff matrix
│   ├── 05_gls_and_sdf_backannotation.md      # Gate-Level Simulation (GLS) with SDF timing
│   ├── 06_formal_verification_and_lec.md     # Formal SVA property checking & Yosys LEC proofs
│   └── 07_cdc_and_static_linting.md          # Clock Domain Crossing (CDC), RDC, and static linting
├── scripts/
│   ├── extract_questasim_data.tcl            # Batch TCL script to dump VCD & SAIF in QuestaSim
│   ├── export_ucdb_coverage.bat              # Batch script to export UCDB coverage to HTML/Text
│   ├── run_lec_equivalence.ys                # Formal Logical Equivalence Checking (LEC) via Yosys
│   ├── run_gate_level_sim.bat                # Automated GLS timing-annotated simulation runner
│   └── convert_gds_to_oasis_klayout.py       # Python script for KLayout OASIS stream generation
└── templates/
    ├── testbench_vector_dumper.sv            # RTL sniffer dumping interface transactions to JSON
    ├── cocotb_replay_tb.py                   # Python testbench replaying golden vectors in Cocotb
    ├── sva_protocol_checker.sv               # Production SystemVerilog Assertions (SVA) module
    ├── cdc_synchronizer.v                    # Dual-stage 2-FF & reset synchronizers with ASYNC_REG
    └── openlane_config.json                  # OpenLane physical design configuration (SkyWater 130nm)
```

---

## 3. VLSI Domain Mapping

| VLSI Domain | Engineering Role | Deliverable / File |
| :--- | :--- | :--- |
| **RTL Architecture** | Microarchitecture, FSMs, pipelines | [07_cdc_and_static_linting.md](file:///d:/reverse%20engineering%20data/docs/07_cdc_and_static_linting.md)<br>[cdc_synchronizer.v](file:///d:/reverse%20engineering%20data/templates/cdc_synchronizer.v) |
| **Design Verification (DV)** | Testbench architecture, stimulus, coverage | [01_questasim_data_extraction_guide.md](file:///d:/reverse%20engineering%20data/docs/01_questasim_data_extraction_guide.md)<br>[02_opensource_simulation_and_replay.md](file:///d:/reverse%20engineering%20data/docs/02_opensource_simulation_and_replay.md)<br>[cocotb_replay_tb.py](file:///d:/reverse%20engineering%20data/templates/cocotb_replay_tb.py) |
| **Formal Verification** | SVA assertion proofs & LEC equivalence | [06_formal_verification_and_lec.md](file:///d:/reverse%20engineering%20data/docs/06_formal_verification_and_lec.md)<br>[run_lec_equivalence.ys](file:///d:/reverse%20engineering%20data/scripts/run_lec_equivalence.ys)<br>[sva_protocol_checker.sv](file:///d:/reverse%20engineering%20data/templates/sva_protocol_checker.sv) |
| **Power Analysis** | Dynamic power & switching activity | [extract_questasim_data.tcl](file:///d:/reverse%20engineering%20data/scripts/extract_questasim_data.tcl) (`activity.saif`) |
| **Gate-Level Simulation (GLS)** | Post-layout timing check & X-propagation | [05_gls_and_sdf_backannotation.md](file:///d:/reverse%20engineering%20data/docs/05_gls_and_sdf_backannotation.md)<br>[run_gate_level_sim.bat](file:///d:/reverse%20engineering%20data/scripts/run_gate_level_sim.bat) |
| **Static Timing Analysis (STA)** | Setup/hold timing closure, clock skew | [03_rtl_to_oasis_tapeout_flow.md](file:///d:/reverse%20engineering%20data/docs/03_rtl_to_oasis_tapeout_flow.md)<br>[openlane_config.json](file:///d:/reverse%20engineering%20data/templates/openlane_config.json) |
| **Physical Design (PD)** | Floorplan, Placement, CTS, Routing | [03_rtl_to_oasis_tapeout_flow.md](file:///d:/reverse%20engineering%20data/docs/03_rtl_to_oasis_tapeout_flow.md)<br>[openlane_config.json](file:///d:/reverse%20engineering%20data/templates/openlane_config.json) |
| **Physical Verification (PV)** | DRC, LVS, Antenna checks | [openlane_config.json](file:///d:/reverse%20engineering%20data/templates/openlane_config.json) (`RUN_KLAYOUT_DRC`, `RUN_LVS`) |
| **Mask Tapeout (OASIS)** | SEMI P39 mask stream generation | [convert_gds_to_oasis_klayout.py](file:///d:/reverse%20engineering%20data/scripts/convert_gds_to_oasis_klayout.py) |

---

## 4. Pre-Silicon Signoff Checklist

Before submitting the design to a foundry:
1. [ ] **Code Coverage:** Statement, branch, toggle, and FSM coverage $\ge 100\%$ ([export_ucdb_coverage.bat](file:///d:/reverse%20engineering%20data/scripts/export_ucdb_coverage.bat)).
2. [ ] **Functional Coverage:** 100% of defined covergroups hit with zero unreached bins.
3. [ ] **CDC & Lint:** Verilator `-Wall` produces 0 critical errors; all clock crossings use [cdc_synchronizer.v](file:///d:/reverse%20engineering%20data/templates/cdc_synchronizer.v).
4. [ ] **Formal Equivalence:** Yosys LEC confirms 0 unproven equivalence points ([run_lec_equivalence.ys](file:///d:/reverse%20engineering%20data/scripts/run_lec_equivalence.ys)).
5. [ ] **Static Timing (STA):** Worst Negative Slack (WNS) $\ge 0.0$ ps across all PVT corners.
6. [ ] **Gate-Level Simulation (GLS):** Full test suite passes with SDF back-annotation ([run_gate_level_sim.bat](file:///d:/reverse%20engineering%20data/scripts/run_gate_level_sim.bat)).
7. [ ] **Physical Verification:** KLayout & Magic report 0 DRC errors, 0 LVS mismatches.
8. [ ] **OASIS Generation:** Valid compressed `.oas` file generated ([convert_gds_to_oasis_klayout.py](file:///d:/reverse%20engineering%20data/scripts/convert_gds_to_oasis_klayout.py)).
