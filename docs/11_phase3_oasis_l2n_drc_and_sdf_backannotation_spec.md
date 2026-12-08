# 11. Phase 3: OASIS Stream Engine, Layout-to-Netlist (L2N), DRC Engine & QuestaSim SDF Back-Annotation

**Target Crates**: `crates/layout_sim` & `crates/sim_gui`  
**Baseline**: Phase 1 Foundation & Phase 2 Multiphysics Signoff (PEX, IR-Drop, Transient Thermal, Scanline Booleans)  
**Objective**: Complete the closed-loop physical signoff flow by implementing SEMI P39 OASIS stream I/O, Layout-to-Netlist (L2N) transistor extraction, Design Rule Checking (DRC), and automated IEEE 1497 Standard Delay Format (SDF) back-annotation into commercial QuestaSim gate-level simulation (GLS).

---

## 1. Phase 3 Closed-Loop System Architecture

```mermaid
flowchart TD
    subgraph Mask_Formats [Mask Stream I/O]
        GDS[GDSII Binary Stream]
        OAS[OASIS SEMI P39 Stream\nVariable-Byte & Modal Repetitions]
    end

    subgraph Phase3_Core [Phase 3 Physical Verification & Extraction Engine]
        DRC[Design Rule Checking - DRC\nMin Width, Min Spacing, Enclosure]
        L2N[Layout-to-Netlist - L2N\nMOS Gate Extraction Poly AND Diff\nChannel W/L & Pin Connectivity]
        PEX[3D Parasitic Extractor\nR, C_area, C_fringe]
        SDF_GEN[IEEE 1497 SDF Generator\nINTERCONNECT & IOPATH Back-Annotation]
    end

    subgraph Verification_Signoff [Closed-Loop Verification & QuestaSim GLS]
        RDB[DRC Error Database\nViolation Markers & BBoxes]
        SPICE[Extracted SPICE Netlist .sp\nMOS Transistors + Extracted RC]
        SDF[Standard Delay Format .sdf]
        QUESTA[QuestaSim 10.4e GLS Engine\n$sdf_annotate for Timing Closure]
        GUI[Win32 GUI Workbench\nDRC Marker Overlays & OASIS Viewer]
    end

    OAS --> L2N
    GDS --> L2N
    OAS --> DRC
    GDS --> DRC
    DRC --> RDB
    L2N --> SPICE
    L2N --> PEX
    PEX --> SDF_GEN
    SDF_GEN --> SDF
    SDF --> QUESTA
    RDB --> GUI
    QUESTA --> GUI
```

---

## 2. Mathematical & Algorithmic Formulations

### 2.1 SEMI P39 OASIS (Open Artwork System Interchange Standard)
* Variable-byte unsigned integer decoding (`7-bit continuation bit encoding`).
* Modal state machine maintaining previous coordinates, layer numbers, and shape metrics ($dx, dy, w, h$).
* Modal repetitions:
  * Regular arrays (Grid / AREF): `REPEAT_TYPE 1` (nx, ny, step_x, step_y).
  * 1D Linear arrays: `REPEAT_TYPE 2/3` (n, step).

### 2.2 Layout-to-Netlist (L2N) Device Recognition
* **MOSFET Channel Gate Region**:
  $$\text{Gate} = \text{Polysilicon} \cap \text{Diffusion}$$
  Computed using exact scanline intersection:
  $$\text{Region}_{\text{Gate}} = \text{Region}_{\text{Poly}} \cap \text{Region}_{\text{Diff}}$$
* **Effective Channel Width & Length**:
  * For Manhattan gate rectangle $[x_0, y_0, x_1, y_1]$:
    $$L = \min(x_1 - x_0, y_1 - y_0)$$
    $$W = \max(x_1 - x_0, y_1 - y_0)$$
* **Source & Drain Terminals**:
  $$\text{Region}_{\text{S/D}} = \text{Region}_{\text{Diff}} \setminus \text{Region}_{\text{Gate}}$$
* **Connectivity Graph**:
  * Vias & Contacts: $\text{Contact} \cap \text{Diffusion}$ and $\text{Contact} \cap \text{Polysilicon}$ and $\text{Contact} \cap \text{Metal1}$.
  * Connected components merged via Disjoint-Set Union (DSU) to extract circuit node net IDs.

### 2.3 2D Design Rule Checking (DRC)
* **Minimum Width**:
  For all polygons in layer, edge pairs opposing each other must satisfy distance $d \ge W_{\min}$.
* **Minimum Spacing**:
  For distinct polygons $P_1, P_2$, the separation $d(P_1, P_2) \ge S_{\min}$.
* **Enclosure**:
  Outer layer $A$ must enclose inner layer $B$ with margin $E_{\min}$:
  $$(B \text{ sized by } E_{\min}) \subseteq A \iff (B \text{ sized by } E_{\min}) \setminus A = \emptyset$$

### 2.4 IEEE 1497 Standard Delay Format (SDF) Generation
* Emits IEEE 1497 timing records:
  ```text
  (DELAYFILE
    (SDFVERSION "3.0")
    (TIMESCALE 1ps)
    (CELL
      (CELLTYPE "SOC_TOP")
      (INSTANCE *)
      (DELAY
        (ABSOLUTE
          (INTERCONNECT net_name dest_pin (delay_min:delay_typ:delay_max))
        )
      )
    )
  )
  ```
* Back-annotates interconnect delays calculated from extracted physical RC distributed networks into QuestaSim.

---

## 3. Subsystem Breakdown

1. `crates/layout_sim/src/io/oasis.rs`:
   * Variable-byte integers and 2-byte record headers.
   * Native OASIS stream reader (`OasisReader`) and writer (`OasisWriter`).
2. `crates/layout_sim/src/l2n/mod.rs`:
   * Device extractor (`MosfetExtractor`), circuit netlist generator, SPICE output.
3. `crates/layout_sim/src/drc/mod.rs`:
   * Rule definitions (`DrcRule::MinWidth`, `DrcRule::MinSpacing`, `DrcRule::Enclosure`).
   * Violation report generator (`DrcReport`, `DrcViolation`).
4. `crates/layout_sim/src/sdf/mod.rs`:
   * IEEE 1497 SDF file generator (`SdfWriter`) converting extracted PEX nets to QuestaSim-compatible SDF back-annotations.
5. `crates/sim_gui/src/layout_view.rs`:
   * Dynamic DRC violation marker display and device extraction inspector.
