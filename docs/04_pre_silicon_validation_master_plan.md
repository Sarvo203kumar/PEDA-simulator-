# Guide 04: Pre-Silicon Validation Master Plan & Signoff Matrix

This document defines the comprehensive **Pre-Silicon (Pre-Si) Validation Methodology** required to guarantee that a digital integrated circuit functions correctly, meets timing, and is free of functional bugs before committing to physical photomask fabrication (tapeout).

---

## 1. What is Pre-Silicon Validation?

Pre-Silicon validation is the rigorous verification of the chip's microarchitecture, RTL logic, clocking, power, and physical netlists **in simulation, formal engines, and emulation** before manufacturing. 

Finding a bug in pre-silicon costs hours of engineering time. Finding a bug post-silicon costs **\$500,000 to \$5,000,000+** in mask re-spins (shuttle respins) and 3 to 6 months of foundry delay.

```
+-----------------------------------------------------------------------------------------+
|                              PRE-SILICON VALIDATION PILLARS                             |
+-------------------+--------------------+--------------------+---------------------------+
| 1. Functional DV  | 2. Formal (ABV/LEC)| 3. Timing & Power  | 4. CDC & Structural       |
| - UVM / Cocotb    | - SVA Assertions   | - STA (OpenSTA)    | - Static Linting          |
| - Constrained Rnd | - SymbiYosys       | - GLS + SDF Timing | - 2-FF Sync Verification  |
| - 100% Coverage   | - Yosys LEC        | - SAIF Power Sim   | - Reset Synchronization   |
+-------------------+--------------------+--------------------+---------------------------+
```

---

## 2. Pre-Silicon Validation Signoff Checklist

Before approving a chip for foundry mask tapeout, the design must achieve **100% signoff** across all eight validation gates:

| # | Validation Gate | Criteria for Signoff | Tooling Used |
| :--- | :--- | :--- | :--- |
| **G1** | **RTL Code Coverage** | 100% Line, 100% Branch, 100% Toggle, 100% FSM State/Transition. | QuestaSim (`.ucdb`) / Verilator |
| **G2** | **Functional Coverage** | 100% Covergroup and Cross-Coverage targets hit; zero unreached bins. | UVM / Cocotb / QuestaSim |
| **G3** | **Assertion Coverage** | 100% Protocol SVA assertions pass without a single failure. | SVA (`assert property`) |
| **G4** | **Static Lint & CDC** | 0 Critical Lint errors; all clock domain crossings have verified 2-FF synchronizers. | Verilator (`-Wall`) / SpyGlass / Yosys |
| **G5** | **Logical Equivalence (LEC)** | Formal proof that Synthesized Netlist $\equiv$ Golden RTL (zero unmapped points). | Yosys (`equiv_make`) / Formality |
| **G6** | **Static Timing Analysis (STA)**| Worst Negative Slack (WNS) $\ge 0.0$ ps, Total Negative Slack (TNS) $= 0.0$ ps across all PVT corners. | OpenSTA |
| **G7** | **Gate-Level Simulation (GLS)**| Post-PnR netlist passes full regression suite with SDF timing back-annotation (`$sdf_annotate`). | Icarus / QuestaSim |
| **G8** | **Physical Verification** | 0 DRC (Design Rule) violations; 0 LVS (Layout vs Schematic) mismatches; 0 Antenna violations. | Magic VLSI / KLayout |

---

## 3. Pre-Silicon Bug Classification & Severity

| Severity Level | Definition | Action Required |
| :--- | :--- | :--- |
| **P1 - Blocker** | System hang, data corruption, lockup, deadlocks, timing violations (WNS < 0), or DRC errors. | Immediate freeze. **Tapeout blocked.** |
| **P2 - Major** | Performance degradation, loss of non-critical feature, incorrect status register readback. | Must be fixed or approved with signed-off software workaround. |
| **P3 - Minor** | Minor telemetry inaccuracy, unoptimized toggle rate, benign lint warning. | Evaluated for risk vs. fix-impact before tapeout. |

---

## 4. Pre-Silicon Validation Workflow Diagram

```mermaid
flowchart TD
    RTL["Synthesizable RTL (SystemVerilog)"] --> LINT["1. Static Lint & CDC Audit"]
    LINT --> DV["2. Dynamic Functional DV (UVM / Cocotb)"]
    DV --> SVA["3. Assertion-Based Verification (SVA)"]
    SVA --> SYNTH["4. Logic Synthesis (Yosys)"]
    SYNTH --> LEC["5. Formal Equivalence Checking (LEC)"]
    SYNTH --> PNR["6. Place & Route (OpenROAD)"]
    PNR --> STA["7. Static Timing Analysis (OpenSTA)"]
    STA --> SDF["8. Generate Standard Delay Format (SDF)"]
    SDF --> GLS["9. Gate-Level Simulation (GLS) with Timing"]
    GLS --> DRC["10. DRC / LVS Physical Verification (KLayout)"]
    DRC --> TAPE["11. Foundry Mask Tapeout (OASIS / GDSII)"]
```

