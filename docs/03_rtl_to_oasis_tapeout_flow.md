# Guide 03: The Open-Source RTL-to-OASIS/GDSII Tapeout Flow

This document outlines the complete process for converting synthesizable Verilog/SystemVerilog RTL into an **OASIS (`.oas`)** or **GDSII (`.gds`)** stream format suitable for manufacturing a physical silicon chip at a semiconductor foundry.

---

## 1. What is an OASIS File?

* **OASIS** stands for **Open Artwork System Interchange Standard** (SEMI standard P39).
* It was designed by the semiconductor industry to replace the legacy **GDSII** format (developed in 1978).
* **Key Advantages of OASIS over GDSII:**
  * **File Size:** Typically **10x to 50x smaller** than the equivalent GDSII file.
  * **Coordinate Precision:** Uses 64-bit integers and variable-byte encoding instead of fixed 32-bit words.
  * **Modal Repetition:** Efficiently describes repetitive structures (e.g., standard cell arrays, memory banks, dummy metal fill) without duplicating geometric polygon records.
  * **Native Support:** Supported by modern foundries (TSMC, GlobalFoundries, SkyWater, Intel Foundry) for mask tapeout.

---

## 2. Complete Open-Source ASIC Pipeline

The open-source physical design toolchain takes your RTL and produces a manufacturing-ready OASIS file without requiring multi-million dollar commercial EDA software licenses:

```
                      +-----------------------------+
                      | Synthesizable Verilog (RTL) |
                      +-----------------------------+
                                     |
                                     v
                      +-----------------------------+
                      |   Logic Synthesis (Yosys)   | <--- Foundry Standard Cell Library (.lib)
                      +-----------------------------+
                                     | Gate-Level Netlist
                                     v
                      +-----------------------------+
                      |   Floorplan & PDN Grid      | <--- Tech LEF / LEF rules
                      |      (OpenROAD)             |
                      +-----------------------------+
                                     |
                                     v
                      +-----------------------------+
                      | Global & Detailed Placement |
                      |      (OpenROAD)             |
                      +-----------------------------+
                                     |
                                     v
                      +-----------------------------+
                      | Clock Tree Synthesis (CTS)  |
                      |      (TritonCTS)            |
                      +-----------------------------+
                                     |
                                     v
                      +-----------------------------+
                      | Global & Detailed Routing   |
                      |   (FastRoute / TritonRoute) |
                      +-----------------------------+
                                     |
                                     v
                      +-----------------------------+
                      |  Static Timing Analysis     | <--- SDC Constraints
                      |         (OpenSTA)           |
                      +-----------------------------+
                                     |
                                     v
                      +-----------------------------+
                      | Physical Verification       | <--- DRC & LVS Deck
                      |    (Magic & KLayout)        |
                      +-----------------------------+
                                     |
                                     v
                      +-----------------------------+
                      | Final Stream Export         |
                      | OASIS (.oas) / GDSII (.gds) |
                      |         (KLayout)           |
                      +-----------------------------+
                                     |
                                     v
                      +-----------------------------+
                      | Foundry Tapeout             |
                      | (SkyWater / GlobalFoundries)|
                      +-----------------------------+
```

---

## 3. Open Process Design Kits (Open PDKs)

To build a physical layout, you must target an open-source Process Design Kit:

1. **SkyWater 130nm (`sky130`):**
   * Process: 130nm CMOS, 1 internal 1.8V supply, 5V I/O.
   * Standard Cell Library: `sky130_fd_sc_hd` (High Density).
   * Backed by: Google, SkyWater Technology, NIST.
2. **GlobalFoundries 180nm (`gf180mcu`):**
   * Process: 180nm MCU, 3.3V / 5.0V native devices.
   * Well-suited for mixed-signal, power management, and educational chips.
3. **IHP 130nm BiCMOS (`sg13g2`):**
   * High-performance European process (German Leibniz Institute for High Performance Microelectronics) featuring SiGe HBTs for RF and high-speed analog.

---

## 4. Running the Flow with OpenLane

**OpenLane** is an automated flow orchestrator that bundles Yosys, OpenROAD, OpenSTA, Magic, and KLayout into a single reproducible Dockerized container.

### Step 1: Create a Design Configuration (`config.json`)
```json
{
  "DESIGN_NAME": "my_digital_chip",
  "VERILOG_FILES": "dir::src/my_digital_chip.v",
  "CLOCK_PORT": "clk",
  "CLOCK_PERIOD": 10.0,
  "DESIGN_IS_CORE": 1,
  "FP_SIZING": "absolute",
  "DIE_AREA": "0 0 1000 1000",
  "PL_TARGET_DENSITY": 0.55,
  "RUN_KLAYOUT": 1,
  "MAGIC_GENERATE_GDS": 1,
  "KLAYOUT_GENERATE_OASIS": 1
}
```

### Step 2: Execute OpenLane
```bash
# Run the automated flow from RTL to GDS/OASIS
flow.tcl -design my_digital_chip -tag run_tapeout_01
```

### Step 3: Verify the Output
After the run finishes, your deliverables are in the `runs/run_tapeout_01/results/final/` directory:
* `final/oas/my_digital_chip.oas`: The **OASIS** layout stream.
* `final/gds/my_digital_chip.gds`: The **GDSII** layout stream.
* `final/reports/drc.rpt`: Design Rule Check report (must show `0 violations`).
* `final/reports/lvs.rpt`: Layout Versus Schematic report (must show `LVS MATCH`).

---

## 5. Converting and Viewing OASIS in KLayout

**KLayout** is the industry-standard open-source layout viewer and geometry engine.

### Viewing the OASIS Layout:
```bash
klayout -l sky130A.lyp my_digital_chip.oas
```

### Converting GDSII to OASIS via KLayout Python API:
If your flow outputs GDSII, you can instantly convert it to a clean, compressed OASIS file using a Python script:
```python
import pya

layout = pya.Layout()
layout.read("my_chip.gds")

# Write to OASIS with standard compression
save_options = pya.SaveLayoutOptions()
save_options.format = "OASIS"
layout.write("my_chip.oas", save_options)
print("Conversion to OASIS (.oas) complete!")
```

---

## 6. How to Submit Your OASIS File for Real Fabrication

### Program A: Tiny Tapeout
* **Target Audience:** Beginners, students, hobbyists, small digital IP creators.
* **Process:** SkyWater 130nm.
* **Cost:** Very low (typically under \$300-\$500 per design slot including a tested PCB).
* **Process:**
  1. Fork the Tiny Tapeout GitHub repository.
  2. Put your Verilog code into `src/project.v`.
  3. GitHub Actions automatically runs OpenLane and generates the OASIS/GDS layout.
  4. Hundreds of designs are packed into a single chip die, wire-bonded into a QFN carrier board, and shipped to you.

### Program B: Efabless ChipIgnite
* **Target Audience:** Commercial startups, research labs, universities.
* **Process:** Dedicated 10 mm² die area on SkyWater 130nm or GF 180nm.
* **Deliverable:** You submit the final OASIS/GDSII file along with automated DRC/LVS reports. Efabless handles mask generation, wafer fab, packaging, and delivers tested silicon parts in ceramic packages.

