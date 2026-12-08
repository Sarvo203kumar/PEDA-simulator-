# Phase 9 Specification: 2D-Material Monolayer FETs (MoS2), Curvilinear Inverse Lithography (ILT), Sub-Surface Microfluidic Liquid Cooling, and Substrate Latch-up Verification

**Document ID**: `DOC-EDA-PHASE9-SPEC-001`  
**Status**: APPROVED & ACTIVE  
**Engine Target**: Pure Rust `crates/layout_sim` & `crates/sim_gui`  
**Verification Target**: Siemens QuestaSim 10.4e DPI-C + Rust Integration Suite  

---

## 1. Executive Summary & Architectural Scope

Phase 9 pushes the native pure Rust KLayout reconstruction (`crates/layout_sim`) to the atom-scale frontier of advanced semiconductor design and extreme-scale AI accelerators (Sub-1nm Angstrom nodes, 1500W+ high-density compute dies):

1. **2D-Material Monolayer Channel Transistors (Transition Metal Dichalcogenides - MoS2 / WSe2)**:
   - Atomically-thin 2D monolayer $\text{MoS}_2$ (physical thickness $t_{\text{2D}} = 0.65\,\text{nm}$) for sub-1nm gate length scaling ($L_g = 8.0\,\text{nm}$).
   - High out-of-plane effective mass ($m^* \approx 0.55 m_0$) suppressing source-to-drain quantum tunneling.
   - Atomically flat van der Waals interface eliminating surface roughness scattering.
   - Contact resistance at metal/2D Schottky junction ($R_c \approx 150\,\Omega\cdot\mu\text{m}$) and field-effect mobility ($\mu_{\text{FE}} \approx 45\,\text{cm}^2/\text{V}\cdot\text{s}$).

2. **Full Curvilinear Inverse Lithography Technology (ILT) & Level-Set Mask Synthesis**:
   - Transcends Manhattan orthogonal polygon layout constraints with smooth curvilinear masks.
   - Level-Set contour evolution minimizing 2D aerial image edge placement error:
     $$\frac{\partial \phi}{\partial t} + F |\nabla \phi| = 0$$
   - Parametric B-spline curvilinear contour representation with $C^2$ continuity.
   - $> 85\%$ EPE reduction compared to rule-based Manhattan OPC, with zero corner stress concentrations.

3. **Sub-Surface Microfluidic Liquid Cooling for Multi-Kilowatt AI Dies**:
   - Monolithic microchannel heat sinks etched directly into the backside silicon substrate for 1500W+ AI processors.
   - Microchannel geometry: width $w_{\text{ch}} = 30\,\mu\text{m}$, height $h_{\text{ch}} = 250\,\mu\text{m}$, fin pitch $p = 60\,\mu\text{m}$.
   - Forced convective laminar fluid dynamics (Darcy-Weisbach flow): convective heat transfer coefficient $h_{\text{conv}} \approx 35,000\,\text{W/m}^2\cdot\text{K}$.
   - Slashing thermal junction resistance from $0.35\,\text{K/W}$ down to $< 0.04\,\text{K/W}$, maintaining die hotspot temperature $< 65\,^\circ\text{C}$ under full compute load.

4. **Substrate Transient Noise & Parasitic Thyristor Latch-up Verification**:
   - Massive switching $dI/dt$ transient currents from GEMM/Tensor arrays injecting minority carriers into the p-substrate/n-well.
   - Parasitic p-n-p-n regenerative thyristor latch-up loop triggering analysis.
   - Guard ring holding voltage criterion ($V_{\text{holding}} > V_{\text{DD}}$) and maximum substrate well tap impedance ($R_{\text{well}} \cdot I_{\text{inject}} < 0.55\,\text{V}$).

---

## 2. Mathematical Formulations & Physics Models

### 2.1 2D Monolayer MoS2 Channel Physics
At ultra-short gate lengths ($L_g < 10\,\text{nm}$), source-to-drain direct quantum tunneling is governed by the Wentzel-Kramers-Brillouin (WKB) transmission probability:

$$T_{\text{WKB}} \approx \exp\left(-2 \int_0^{L_g} \sqrt{\frac{2 m^* (U(x) - E)}{\hbar^2}} dx\right)$$

Because $\text{MoS}_2$ has an isotropic effective mass $m^* = 0.55 m_0$ (vs $m^* \approx 0.19 m_0$ in Silicon), $T_{\text{WKB}}$ drops by orders of magnitude, suppressing off-state leakage $I_{\text{off}} < 10^{-12}\,\text{A}/\mu\text{m}$ at $L_g = 8\,\text{nm}$.

Drain saturation current:
$$I_{\text{on}} = W \cdot v_{\text{sat}} \cdot C_{\text{ox}} (V_{\text{GS}} - V_{\text{th}})$$
with contact resistance penalty:
$$V_{\text{eff}} = V_{\text{DS}} - 2 I_{\text{DS}} R_c$$

---

### 2.2 Curvilinear Level-Set Inverse Lithography (ILT)
The inverse lithography problem minimizes the cost functional:
$$\mathcal{J}(M) = \iint \left| I_{\text{aerial}}(x, y; M) - I_{\text{target}}(x, y) \right|^2 dx dy + \gamma \oint_{\partial M} \kappa(s)^2 ds$$
where $\kappa(s)$ is the local boundary curvature and $\gamma$ is a smoothing regularization weight.

The mask contour is embedded as the zero-level set of a higher-dimensional function $\phi(x, y, t) = 0$. The contour evolves along its normal direction $\vec{n} = -\frac{\nabla \phi}{|\nabla \phi|}$ with speed:
$$F = -\frac{\delta \mathcal{J}}{\delta M}$$
yielding smooth, continuous, non-Manhattan curvilinear shapes that maximize optical contrast while eliminating sharp corner diffraction singularities.

---

### 2.3 Sub-Surface Backside Microfluidic Convective Cooling
For rectangular microchannels of width $w_{\text{ch}}$, height $h_{\text{ch}}$, hydraulic diameter is:
$$D_h = \frac{2 w_{\text{ch}} h_{\text{ch}}}{w_{\text{ch}} + h_{\text{ch}}}$$

1. **Laminar Flow Heat Transfer**:
   For fully developed laminar flow in rectangular channels with aspect ratio $\alpha = h_{\text{ch}} / w_{\text{ch}}$:
   $$\text{Nu} \approx 8.235 \left(1 - \frac{1.883}{\alpha} + \frac{3.76}{\alpha^2} - \frac{5.814}{\alpha^3} + \dots\right)$$
   $$h_{\text{conv}} = \frac{\text{Nu} \cdot k_{\text{fluid}}}{D_h}$$
   For deionized water / glycol coolant ($k_{\text{fluid}} = 0.60\,\text{W/m}\cdot\text{K}$):
   $$h_{\text{conv}} \approx 32,000\text{--}45,000\,\text{W/m}^2\cdot\text{K}$$

2. **Total Effective Thermal Resistance**:
   $$R_{\text{th,fluid}} = \frac{1}{h_{\text{conv}} A_{\text{wetted}}} + \frac{1}{2 \dot{m} C_p}$$
   $$T_{\text{junction}} = T_{\text{fluid,in}} + P_{\text{die}} \cdot R_{\text{th,fluid}}$$
   For a $1500\,\text{W}$ die, $R_{\text{th}} = 0.025\,\text{K/W}$ maintains junction temperature at $T = 25 + 1500 \times 0.025 = 62.5\,^\circ\text{C}$!

3. **Pumping Pressure Drop**:
   $$\Delta P = \frac{f \cdot L \cdot \rho \cdot v^2}{2 D_h}, \quad f = \frac{64}{\text{Re}}$$

---

### 2.4 Substrate Transient Latch-up & Guard Ring Extraction
The four-layer p-n-p-n thyristor loop triggers when:
$$\beta_{\text{npn}} \cdot \beta_{\text{pnp}} \ge 1 \quad \text{and} \quad I_{\text{sub}} \cdot R_{\text{sub\_tap}} \ge V_{\text{BE,on}} \approx 0.65\,\text{V}$$

1. **Substrate Tap Resistance**:
   $$R_{\text{tap}} = \frac{\rho_{\text{substrate}} \cdot d_{\text{guard}}}{A_{\text{tap}}}$$
2. **Safe Latch-up Condition**:
   Guard ring taps placed within distance $d_{\text{guard}} \le 15\,\mu\text{m}$ reduce $R_{\text{tap}} < 25\,\Omega$, so that injected currents up to $15\,\text{mA}$ cannot forward-bias the parasitic base-emitter junction:
   $$V_{\text{parasitic}} = I_{\text{inject}} \cdot R_{\text{tap}} < 0.40\,\text{V} < 0.65\,\text{V}$$

---

## 3. Subsystem Architecture

The following new modules will be implemented in `crates/layout_sim/src/`:
- `crates/layout_sim/src/tmd_2d/mod.rs`: Monolayer $\text{MoS}_2$ channel physics, WKB tunneling suppression, Schottky contact resistance, ballistic on-current.
- `crates/layout_sim/src/curvilinear_ilt/mod.rs`: Level-set curvilinear mask evolution, continuous B-spline contour synthesis, curvature regularization, and EPE reduction.
- `crates/layout_sim/src/microfluidic/mod.rs`: Backside microchannel thermal-fluid solver, convective heat transfer coefficient, pressure drop, and junction temperature.
- `crates/layout_sim/src/latchup/mod.rs`: Parasitic thyristor loop verification, substrate minority carrier injection, guard ring spacing, and tap resistance.

---

## 4. Verification Plan

1. **Unit & Integration Tests (`phase9_tests.rs`)**:
   - `test_tmd_2d_mos2_quantum_tunneling_and_drive_current`: Validates WKB tunneling suppression, Schottky contact resistance, and ballistic drive current.
   - `test_curvilinear_ilt_level_set_mask_evolution`: Tests continuous curvilinear mask evolution, curvature regularization, and $> 80\%$ EPE reduction.
   - `test_microfluidic_liquid_cooling_multi_kilowatt_thermal_relief`: Verifies $h_{\text{conv}} > 30,000\,\text{W/m}^2\cdot\text{K}$, $R_{\text{th}} < 0.04\,\text{K/W}$, and $1500\,\text{W}$ cooling $< 65\,^\circ\text{C}$.
   - `test_substrate_transient_latchup_guard_ring_compliance`: Simulates $10\,\text{mA}$ minority carrier injection, confirms $V_{\text{parasitic}} < 0.50\,\text{V}$, and validates latch-up immunity.
2. **Coupled QuestaSim & End-to-End Multiphysics Pipeline**:
   - `run_gds_simulation_pipeline.rs` updated with Phase 9 execution (Step 11) and report export (Step 12).
   - `sim_gui` updated with Phase 9 visualizer metrics and rendering.
   - Batch runner `run_questasim_coupled_sim.bat` verification.
