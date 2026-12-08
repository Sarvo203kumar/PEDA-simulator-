# 12. Phase 4: LVS Equivalence, Optical Proximity Correction (OPC), 3D-IC Packaging & QuestaSim DPI-C Co-Simulation

**Target Crates**: `crates/layout_sim` & `crates/sim_gui`  
**Baseline**: Phase 1-3 Foundation (Integer DBU Geometry, GDSII/OASIS Stream Engines, 3-Pillar Multiphysics, 3D PEX, IR-Drop & EM, Transient Thermal, Scanline Booleans, L2N, DRC, IEEE 1497 SDF)  
**Objective**: Elevate the native Rust EDA platform to signoff tapeout readiness by implementing Layout Versus Schematic (LVS) formal graph isomorphism, Optical Proximity Correction (OPC/ILT) for sub-45nm lithography, 3D-IC Through-Silicon Via (TSV) multi-die thermal packaging, and direct SystemVerilog DPI-C in-flight co-simulation with commercial Siemens QuestaSim.

---

## 1. Phase 4 Closed-Loop System Architecture

```mermaid
flowchart TD
    subgraph Design_Input [Design Sources & Mask Stream]
        VERILOG[Golden Verilog / SPICE Schematic]
        MASK[Physical Mask: GDSII / OASIS]
    end

    subgraph Phase4_Engines [Phase 4 Advanced EDA Engines]
        L2N[L2N Extracted Netlist]
        LVS[LVS Graph Isomorphism Engine\nWeisfeiler-Lehman Topological Coloring\nShort/Open/Mismatch Detection]
        OPC[Optical Proximity Correction - OPC\nCorner Serifs & Line-End Hammerheads\nEdge Placement Error EPE Minimization]
        PKG3D[3D-IC Heterogeneous Packaging\nTSV Parasitics R_tsv, C_tsv\nMulti-Die Thermal Bleeding]
        DPI[QuestaSim SystemVerilog DPI-C Bridge\nLive Cycle-Accurate Voltage/Thermal Feedback]
    end

    subgraph Verification_Signoff [Physical Signoff & Hardware Verification]
        LVS_REP[LVS Formal Equivalence Report]
        CORRECTED_MASK[OPC-Corrected Mask Stream]
        WAFER_SIM[EPE Post-Litho Printed Contour]
        MULTI_DIE_MAP[3D-IC Interposer Thermal Stack]
        QUESTA_LIVE[Live QuestaSim 10.4e Co-Simulation Run]
        GUI[Win32 GUI Workbench\nLVS Match & OPC Mask/Wafer Overlay]
    end

    MASK --> L2N
    L2N --> LVS
    VERILOG --> LVS
    LVS --> LVS_REP
    MASK --> OPC
    OPC --> CORRECTED_MASK
    CORRECTED_MASK --> WAFER_SIM
    MASK --> PKG3D
    PKG3D --> MULTI_DIE_MAP
    QUESTA_LIVE <--> DPI
    DPI <--> PKG3D
    LVS_REP --> GUI
    WAFER_SIM --> GUI
    MULTI_DIE_MAP --> GUI
```

---

## 2. Mathematical & Algorithmic Formulations

### 2.1 LVS (Layout Versus Schematic) Graph Isomorphism
* **Bipartite Netlist Representation**:
  Let $G = (V_D \cup V_N, E)$ where $V_D$ is the set of device nodes (e.g. MOSFETs, diodes) and $V_N$ is the set of electrical nets. An edge $(d, n) \in E$ indicates device terminal connection.
* **Weisfeiler-Lehman (WL) Color Refinement**:
  Each node $u$ begins with an initial color signature $C^{(0)}(u)$ determined by device type (NMOS, PMOS) or terminal degree for nets.
  At iteration $k+1$, colors are updated by hashing the multi-set of neighbor colors:
  $$C^{(k+1)}(u) = \text{Hash}\left( C^{(k)}(u), \{\!\!\{ C^{(k)}(v) \mid v \in \mathcal{N}(u) \}\!\} \right)$$
* **Equivalence Criterion**:
  Layout graph $G_L$ matches schematic graph $G_S$ if the sorted color partition distributions are identical ($\text{Hist}(C_L) = \text{Hist}(C_S)$) and corresponding device parameters ($W, L$) satisfy:
  $$\frac{|W_L - W_S|}{W_S} \le \epsilon_W \quad \text{and} \quad \frac{|L_L - L_S|}{L_S} \le \epsilon_L$$

### 2.2 Optical Proximity Correction (OPC) & EPE Minimization
* **Diffraction Distortion**:
  At 193 nm immersion optical lithography, high-frequency spatial components are lost, causing:
  1. Corner rounding: convex outer corners round inwards.
  2. Line-end shortening: wire edges pull back from target contacts.
* **Serif & Hammerhead Modification**:
  * For each convex $90^\circ$ outer corner, add an assist serif rectangle of size $S_{\text{outer}} = \frac{1}{3} \lambda / \text{NA}$.
  * For each concave $90^\circ$ inner corner, add a recess notch to prevent photoresist bridging.
  * For line ends of width $W$, attach a hammerhead extension of length $\Delta L = 0.25 W$ and width $W + 2 \Delta W$.
* **Edge Placement Error (EPE)**:
  $$\text{EPE}(s) = d(\mathbf{x}_{\text{printed}}(s), \mathbf{x}_{\text{target}}(s))$$
  Target: $\max |\text{EPE}| < 2.0\text{ nm}$.

### 2.3 3D-IC Packaging & Through-Silicon Via (TSV) Modeling
* **TSV Electrical Parasitics**:
  $$R_{\text{TSV}} = \rho_{\text{Cu}} \frac{h_{\text{TSV}}}{\pi (d_{\text{TSV}}/2)^2}$$
  $$C_{\text{TSV}} = \frac{2\pi \epsilon_{\text{ox}} h_{\text{TSV}}}{\ln((d_{\text{TSV}} + 2 t_{\text{liner}}) / d_{\text{TSV}})}$$
* **Multi-Die Vertical Thermal Conduction**:
  Between stacked Die 1 (Compute Core) and Die 2 (HBM Memory / Silicon Interposer):
  $$Q_{\text{vertical}} = \frac{T_1(x, y) - T_2(x, y)}{R_{\text{th,interface}}}$$
  where $R_{\text{th,interface}}$ accounts for micro-bump array pitch and underfill thermal conductance.

### 2.4 QuestaSim DPI-C Direct Runtime Co-Simulation
* Standard SystemVerilog `import "DPI-C"` interface avoiding filesystem polling:
  * Clock-by-clock signal toggle streaming directly from SystemVerilog testbench memory into the Rust thermal & IR-drop solver.
  * Runtime voltage sag feedback ($V_{\text{sag}}$) dynamically fed back to QuestaSim to model power supply noise jitter and setup timing derating in flight.

---

## 3. Subsystem Breakdown

1. `crates/layout_sim/src/lvs/mod.rs`:
   * Graph representation, WL color refinement, device parameter comparison, discrepancy diagnostics.
2. `crates/layout_sim/src/opc/mod.rs`:
   * Corner serif generation, line-end hammerhead extension, iterative EPE measurement against `LithoSimulator`.
3. `crates/layout_sim/src/packaging_3d/mod.rs`:
   * TSV physical definitions, $R_{\text{TSV}}, C_{\text{TSV}}$ parasitic extraction, 3D multi-die vertical thermal transfer.
4. `crates/layout_sim/src/dpi/mod.rs`:
   * C-ABI `extern "C"` exports (`layout_dpi_init`, `layout_dpi_cycle_step`, `layout_dpi_get_thermal_feedback`, `layout_dpi_shutdown`) and SV package wrapper.
5. `crates/sim_gui/src/layout_view.rs`:
   * Visual LVS status pill, OPC mask vs printed wafer view overlay, 3D-IC interposer thermal stack display.
