# Phase 5 Technical Architecture Specification: Advanced Physical Verification, Yield, Clocking & Co-Packaged Optics

**Document ID**: `EDA-SPEC-PHASE5-001`  
**Target Systems**: `crates/layout_sim` & `crates/sim_gui`  
**Standard Compliance**: SEMI P39, IEEE 1800-2023 SystemVerilog, IEEE 1497 SDF, TSMC/GlobalFoundries CMP Guidelines  
**Methodology**: Evidence-Guided Methodology (EGM) Native Rust Reconstruction

---

## 1. Executive Overview

Phase 5 elevates the native pure Rust KLayout reconstruction (`crates/layout_sim`) from structural physical verification into **Yield Optimization, Deep Nanometer Clocking Integrity, and Silicon Photonics / Co-Packaged Optics (CPO) Multiphysics Co-Design**.

Phase 5 addresses four critical physical realities in sub-45nm nanometer nodes and heterogeneous packaging:
1. **Chemical-Mechanical Planarization (CMP) Topography & Dummy Fill**: Severe oxide dishing and dielectric erosion occur when metal pattern densities fluctuate. Phase 5 introduces sliding-window density checking and automated halo-buffered dummy metal fill synthesis.
2. **Clock Tree Synthesis (CTS) & Multiphysics Thermal Jitter**: Clock networks experience skew and thermal-gradient-induced phase jitter due to spatial temperature variations ($\Delta T_{\text{die}}$) across the substrate.
3. **Antenna Rule Verification (Plasma-Induced Gate Oxide Breakdown)**: Reactive Ion Etching (RIE) plasma collects charge on long metal interconnects during manufacturing, threatening thin gate dielectric puncture. Phase 5 evaluates cumulative antenna ratios ($A_{\text{metal}} / A_{\text{gate}}$) and flags vulnerable gates.
4. **Co-Packaged Optics (CPO) Thermo-Optic Multiphysics Coupling**: Modern heterogeneous SoCs place silicon photonics transceivers directly beside multi-hundred-watt compute cores. Spatial thermal heat diffusion shifts silicon refractive indices ($dn/dT = 1.86 \times 10^{-4}\,\text{K}^{-1}$), detuning microring resonators and Mach-Zehnder optical modulators.

---

## 2. Mathematical Formulations & Architectural Components

### 2.1 Automated Dummy Metal Fill Synthesis & CMP Planarity (`fill`)

Chemical-Mechanical Planarization requires local metal density $\rho_{\text{metal}}$ within strict bounds:
$$\rho_{\min} \le \rho_{\text{window}}(x, y) = \frac{\sum A_{\text{metal}}}{\text{Area}_{\text{window}}} \le \rho_{\max}$$
Typically, $\rho_{\min} = 0.20$ (20%) and $\rho_{\max} = 0.70$ (70%) over a sliding window $W \times W$ (e.g., $20\,\mu\text{m} \times 20\,\mu\text{m}$).

- **Keep-Out Buffer (Halo)**: Fill tiles must not be placed within distance $d_{\text{halo}}$ (e.g. $1000\text{ nm}$) of active signal nets to prevent capacitive coupling degradation ($C_{\text{cross-talk}}$).
- **Staggered Tile Placement**: Regular arrays of rectangular tiles (e.g. $1200\text{ nm} \times 1200\text{ nm}$ with $800\text{ nm}$ pitch) are clipped against the active keep-out region and inserted into the target layer.

### 2.2 Clock Tree Synthesis (CTS) & Thermal Skew/Jitter (`cts`)

A balanced H-Tree topology distributes clock signals from a single root to $M$ spatial sinks:
1. **Branch Delay**: Each branch segment has length $L_b$, resistance $R_b = r_{\text{sheet}} \frac{L_b}{W_b}$, and capacitance $C_b = c_{\text{unit}} L_b$.
2. **Buffer Delay**:
   $$t_{\text{buf}} = t_{\text{intrinsic}} + R_{\text{buf}} \cdot C_{\text{load}}$$
3. **Thermal Jitter & Skew**: Wire resistivity increases with local temperature:
   $$\rho(T) = \rho_0 [1 + \alpha (T - T_0)], \quad \alpha_{\text{copper}} \approx 0.00393\,\text{K}^{-1}$$
   Sinks traversing hotter substrate zones experience additional propagation delay, generating thermal clock skew:
   $$t_{\text{skew}} = \max_{i}(t_{\text{sink}, i}) - \min_{j}(t_{\text{sink}, j})$$

### 2.3 Antenna Rule Verification (`antenna`)

During metal plasma etching, exposed metal tracks act as antennas collecting charge $Q_{\text{plasma}}$:
$$\text{Antenna Ratio} = \frac{\sum_{\text{connected}} A_{\text{metal}}}{A_{\text{gate oxide}}} \le \text{Ratio}_{\max}$$
- If $\text{Ratio} > \text{Ratio}_{\max}$ (e.g. $250:1$ on M1, $400:1$ on M2/M3), the gate oxide experiences dielectric breakdown (PID).
- Recommended fixes:
  1. **Diode Insertion**: Grounded reverse-biased diode provides a discharge leakage path to the substrate.
  2. **Metal Jumper**: Routing the wire to an upper metal layer breaks the antenna line on the lower layer during etching.

### 2.4 Co-Packaged Optics (CPO) Thermo-Optic Simulator (`cpo`)

In Silicon Photonics, the refractive index of silicon is strongly temperature-dependent:
$$n(T) = n_0 + \frac{dn}{dT} \cdot (T - T_0), \quad \frac{dn}{dT} = 1.86 \times 10^{-4}\,\text{K}^{-1}$$
For a microring resonator of radius $R$ and nominal resonant wavelength $\lambda_0$:
$$\Delta \lambda_{\text{res}} = \frac{\lambda_0}{n_g} \cdot \Delta n_{\text{eff}}$$
For an optical path of length $L$ in a Mach-Zehnder Modulator (MZM):
$$\Delta \phi = \frac{2\pi}{\lambda_0} \cdot \Delta n_{\text{eff}} \cdot L$$
Local thermal dissipation from the adjacent compute die heats the silicon waveguide, shifting the resonance by several gigahertz or nanometers, requiring thermal phase tuning ($\text{Power}_{\text{heater}} = \Delta T_{\text{tune}} / R_{\text{th}}$).

---

## 3. Module File Layout

```
crates/layout_sim/src/
├── fill/
│   └── mod.rs             # Dummy metal fill generator, CMP density windowing, halo keep-outs
├── cts/
│   └── mod.rs             # Balanced H-Tree clock generator, buffer delay, thermal skew & jitter
├── antenna/
│   └── mod.rs             # Plasma-induced damage (PID) antenna ratio rule checker
├── cpo/
│   └── mod.rs             # Co-packaged optics, silicon waveguide routing, thermo-optic drift
├── lib.rs                 # Re-exports Phase 5 modules
└── ...
```

---

## 4. Verification & Validation Protocol

1. **Unit & Integration Tests (`tests/phase5_tests.rs`)**:
   - `test_dummy_metal_fill_and_cmp_density`: Verify sliding window density calculation and halo keep-out enforcement.
   - `test_clock_tree_synthesis_and_thermal_skew`: Verify H-Tree latency, skew, and thermal jitter calculation.
   - `test_antenna_ratio_rule_checking`: Verify detection of antenna ratio violations on thin gate oxides.
   - `test_co_packaged_optics_thermo_optic_drift`: Verify wavelength resonance shift under thermal gradients.
2. **End-to-End Pipeline**: Wire Phase 5 into `crates/layout_sim/examples/run_gds_simulation_pipeline.rs`.
3. **Win32 Visualizer**: Display CMP fill density, CTS clock skew, antenna clean status, and CPO optical phase shift in `crates/sim_gui/src/layout_view.rs`.
4. **QuestaSim Coupled Co-Simulation**: Run batch validation with `run_questasim_coupled_sim.bat`.
