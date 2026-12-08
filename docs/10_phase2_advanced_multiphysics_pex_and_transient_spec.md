# 10. Phase 2: Advanced 3D Parasitic Extraction (PEX), Transient Electro-Thermal, and IR-Drop Simulator

**Target Crate**: `crates/layout_sim` & `crates/sim_gui`  
**Baseline**: Phase 1 Foundation (Integer DBU Geometry, GDSII Stream I/O, Steady-State Multiphysics, QuestaSim Coupling)  
**Objective**: Elevate the native Rust EDA platform from static layout analysis to dynamic 3D multi-layer signoff and transient electro-thermal co-simulation.

---

## 1. Phase 2 Architectural Pillars

```mermaid
flowchart TD
    subgraph Input [Layout & Dynamic Inputs]
        GDS[GDSII Binary Stream\nMulti-layer Mask Database]
        VCD[QuestaSim VCD Waveforms\nCycle-Accurate Signal Toggles]
    end

    subgraph Phase2_Core [Phase 2 Advanced Engines]
        PEX[3D Parasitic Extraction\nResistance, Area & Fringing Capacitance]
        TRANSIENT[Transient Thermal Diffusion\nC_th * dT/dt = div(k grad T) + P(t)]
        IR[Power Mesh IR-Drop & EM\nVoltage Sag & Current Density J = sigma * E]
        BOOL[Exact Polygon Boolean Engine\nAND, OR, NOT, XOR Scanline Clipper]
    end

    subgraph Output [Verification & GUI Signoff]
        SPICE[Extracted RC Netlist]
        THERMAL_MOVIE[Transient Thermal Hotspot Evolution]
        IR_MAP[Static & Dynamic IR-Drop Map]
        GUI[Interactive Pan/Zoom Canvas\nLayer Toggles & Hotspot Inspection]
    end

    GDS --> PEX
    GDS --> BOOL
    PEX --> IR
    VCD --> TRANSIENT
    IR --> TRANSIENT
    BOOL --> PEX
    PEX --> SPICE
    TRANSIENT --> THERMAL_MOVIE
    IR --> IR_MAP
    THERMAL_MOVIE --> GUI
    IR_MAP --> GUI
```

---

## 2. Mathematical Formulations

### 2.1 3D Parasitic Extraction (PEX)
* **Wire Resistance**:
  $$R = R_{\text{sheet}} \cdot \frac{L}{W} = \frac{\rho}{t} \cdot \frac{L}{W}$$
  where $R_{\text{sheet}}$ is sheet resistance ($\Omega/\square$), $L$ is wire length, $W$ is wire width, and $t$ is metal thickness.
* **Parasitic Capacitance (Area + Fringe)**:
  $$C_{\text{total}} = C_{\text{area}} + C_{\text{fringe}} = \frac{\epsilon_{\text{ox}}}{t_{\text{ox}}} \cdot (W \cdot L) + 2 \cdot \epsilon_{\text{ox}} \cdot \left[ \frac{t}{s} + \frac{2\pi}{\ln(1 + \pi s / t)} \right] \cdot L$$
  where $s$ is intra-layer wire spacing and $t_{\text{ox}}$ is interlayer dielectric (ILD) thickness.

### 2.2 Transient Heat Diffusion Equation
* Dynamic temperature evolution over time $t$ with volumetric heat capacity $C_v = \rho c_p$:
  $$C_v \frac{\partial T(x, y, t)}{\partial t} = \nabla \cdot (k_{\text{eff}}(x, y) \nabla T(x, y, t)) + Q(x, y, t)$$
  Discretized via forward/backward Euler time-stepping:
  $$T^{n+1}(i, j) = T^n(i, j) + \frac{\Delta t}{C_v} \left( \sum_{\text{faces}} k_{f} \frac{T_{\text{neighbor}} - T_{i,j}}{\Delta x^2} + Q^n(i, j) \right)$$

### 2.3 Power Mesh IR-Drop & Electromigration (EM)
* For a power delivery network (PDN) modeled as a resistive mesh $G \cdot V = I_{\text{dyn}}$:
  $$V_{\text{drop}}(x, y) = V_{\text{DD}} - V(x, y)$$
* Electromigration Current Density:
  $$J = \frac{I}{W \cdot t} \le J_{\text{EM,limit}} \approx 1\text{ to }2\,\text{mA}/\mu\text{m}^2$$

---

## 3. Subsystem Breakdown for `crates/layout_sim`

1. `crates/layout_sim/src/pex/mod.rs`:
   * Layer stack technology definition (sheet resistances, ILD thicknesses, dielectric constants).
   * Polygon geometry to lumped/distributed RC network extraction.
2. `crates/layout_sim/src/simulator/transient_thermal.rs`:
   * Time-dependent transient thermal solver with variable $\Delta t$.
   * Dynamic power streaming from QuestaSim toggle rates.
3. `crates/layout_sim/src/simulator/ir_drop.rs`:
   * 2D resistive mesh solver for $V_{\text{drop}}$ and current density $J$.
4. `crates/layout_sim/src/region/boolean_ops.rs`:
   * Exact scanline-based polygon-polygon Boolean operations (Intersection, Union, Difference, XOR).
5. `crates/sim_gui/src/layout_view.rs`:
   * Interactive canvas navigation (Pan, Zoom, Layer toggles, Live IR-drop & Transient heatmap display).
