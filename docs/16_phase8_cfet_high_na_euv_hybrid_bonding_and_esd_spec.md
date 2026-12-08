# Phase 8 Specification: Complementary FET (CFET) Monolithic 3D, High-NA EUV Anamorphic Litho & Stochastics, Sub-Micron Hybrid Bonding, and Transient ESD Verification

**Document ID**: `DOC-EDA-PHASE8-SPEC-001`  
**Status**: APPROVED & ACTIVE  
**Engine Target**: Pure Rust `crates/layout_sim` & `crates/sim_gui`  
**Verification Target**: Siemens QuestaSim 10.4e DPI-C + Rust Integration Suite  

---

## 1. Executive Summary & Architectural Scope

Phase 8 elevates the native pure Rust KLayout reconstruction (`crates/layout_sim`) to the Angstrom era (A14, A10, and 10A nodes), covering next-generation monolithic transistor stacking, ultra-high numerical aperture anamorphic lithography, direct Cu-Cu fusion bonding, and sub-nanosecond ESD transient protection:

1. **Complementary FET (CFET) Monolithic 3D Transistor Stacking**:
   - Vertically stacks n-channel nanosheets directly above or below p-channel nanosheets.
   - Standard cell track scaling from 5T/6T down to 3T/4T cells (yielding 40-50% standard cell footprint reduction).
   - Middle Dielectric Isolation (MDI: 15-25 nm $\text{SiN}_x$/low-$k$) separating n-sheet and p-sheet channels.
   - Vertical thermal isolation: top nanosheet heat must conduct through MDI dielectric, creating thermal accumulation ($\Delta T_{\text{top}} > \Delta T_{\text{bottom}}$).

2. **High-NA Extreme Ultraviolet (EUV) Lithography (0.55 NA Anamorphic Optics & Stochastics)**:
   - High-NA EUV ($\lambda = 13.5\,\text{nm}$, $\text{NA} = 0.55$) utilizing anamorphic magnification ($4\times$ in X, $8\times$ in Y) to preserve 6-degree reticle chief ray angle without mirror shadowing.
   - Asymmetric point spread function (PSF) and optical aerial image contrast.
   - Photon shot noise stochastics at low EUV exposure dose ($25\text{--}40\,\text{mJ/cm}^2$, $\sim 20\,\text{photons/nm}^2$).
   - Statistical line-edge roughness (LER), line-width roughness (LWR), and nano-bridging/pinch-off defect probability ($P_{\text{defect}}$).

3. **Sub-Micron Pitch Hybrid Bonding (Cu-Cu & Dielectric Direct Fusion)**:
   - Direct dielectric ($\text{SiO}_2/\text{SiCN}$) and Cu-Cu fusion bonding at $0.5\text{--}2.0\,\mu\text{m}$ pitch ($> 10^6\,\text{pads/mm}^2$).
   - CMP surface dishing ($\Delta h_{\text{dish}} \approx 2\text{--}4\,\text{nm}$) and thermo-compression expansion dynamics during post-bond thermal anneal.
   - Contact interface resistance ($R_{\text{bond}} \approx 8\text{--}18\,\text{m}\Omega$) and misalignment overlay tolerance verification ($< 100\,\text{nm}$).

4. **Transient Electrostatic Discharge (ESD) & Transmission Line Pulse (TLP) Verification**:
   - Fast transient discharge modeling: Charged Device Model (CDM: $1\text{--}5\,\text{A}$ sub-nanosecond pulse with $150\,\text{ps}$ rise time) and Human Body Model (HBM: $2\,\text{kV}, 1.33\,\text{A}$).
   - Inductive voltage overshoot: $V_{\text{peak}} = V_{t1} + I_{\text{ESD}} \cdot R_{\text{on}} + L_{\text{loop}} \frac{dI}{dt}$.
   - Gate oxide dielectric breakdown margin ($E_{\text{ox}} > 10\,\text{MV/cm} \implies V_{\text{breakdown}} \approx 2.1\,\text{V}$) and secondary thermal breakdown current limit ($I_{t2}$).

---

## 2. Mathematical Formulations & Physics Models

### 2.1 CFET Monolithic 3D Architecture
A CFET cell places an n-channel nanosheet stack directly over a p-channel nanosheet stack:

1. **Cell Footprint & Track Scaling**:
   $$A_{\text{CFET}} \approx A_{\text{GAAFET}} \times (1 - \eta_{\text{stack}}), \quad \eta_{\text{stack}} \approx 0.45\text{--}0.50$$
   Standard cell height reduces from $H_{\text{cell}} \approx 5 \times P_{\text{track}}$ to $H_{\text{cell}} \approx 3 \times P_{\text{track}}$.

2. **Middle Dielectric Isolation (MDI) Capacitance & Thermal Resistance**:
   $$C_{\text{MDI}} = \frac{\epsilon_0 \kappa_{\text{MDI}} A_{\text{sheet}}}{T_{\text{MDI}}}$$
   $$R_{\text{th,MDI}} = \frac{T_{\text{MDI}}}{\kappa_{\text{th,MDI}} A_{\text{sheet}}}$$
   For $T_{\text{MDI}} = 20\,\text{nm}$, $\kappa_{\text{th,MDI}} = 1.4\,\text{W/(m}\cdot\text{K)}$ ($\text{SiO}_2/\text{SiN}$), the thermal impedance between top and bottom sheets creates a vertical temperature gradient:
   $$T_{\text{top}} = T_{\text{bottom}} + P_{\text{top}} \cdot R_{\text{th,MDI}}$$

---

### 2.2 High-NA EUV (0.55 NA) Anamorphic Lithography & Stochastics

1. **Anamorphic Aerial Image Kernel**:
   Magnification $M_x = 4\times$, $M_y = 8\times$. The effective numerical aperture and Abbe resolution limit are asymmetric:
   $$k_1 = \frac{\text{CD} \cdot \text{NA}}{\lambda}$$
   $$\text{Resolution limit} = \frac{k_1 \lambda}{\text{NA}} = \frac{0.30 \times 13.5\,\text{nm}}{0.55} \approx 7.36\,\text{nm}$$
   Gaussian PSF spread: $\sigma_x = 4.5\,\text{nm}$, $\sigma_y = 6.8\,\text{nm}$ (incorporating anamorphic asymmetry).

2. **Photon Shot Noise & Stochastic Defect Probability**:
   At dose $D_{\text{dose}}$ ($\text{mJ/cm}^2$), the average number of EUV photons ($\lambda = 13.5\,\text{nm}$, $E_{\text{photon}} = 1.472 \times 10^{-17}\,\text{J}$) per unit pixel area $A_{\text{px}}$ is:
   $$\bar{N}_{\text{photon}} = \frac{D_{\text{dose}} \cdot A_{\text{px}}}{E_{\text{photon}}}$$
   Photon noise follows Poisson statistics with relative fluctuation:
   $$\frac{\sigma_N}{\bar{N}} = \frac{1}{\sqrt{\bar{N}_{\text{photon}}}}$$
   Defect probability for stochastic pinch-off / nano-bridge:
   $$P_{\text{defect}} = \frac{1}{2} \text{erfc}\left(\frac{\text{CD} - \text{CD}_{\text{critical}}}{\sqrt{2} \cdot \sigma_{\text{LWR}}}\right)$$

---

### 2.3 Sub-Micron Direct Cu-Cu Hybrid Bonding

1. **CMP Surface Dishing**:
   During CMP polish, copper pads dish below the surrounding $\text{SiO}_2/\text{SiCN}$ bonding dielectric:
   $$h_{\text{dish}} = k_{\text{CMP}} \cdot W_{\text{pad}} \cdot \sqrt{\text{Density}}$$
   Typical dishing: $2.5\text{--}4.0\,\text{nm}$.

2. **Thermal Anneal Elastic/Plastic Closure**:
   Upon heating to annealing temperature $T_{\text{anneal}} \approx 250\text{--}300\,^\circ\text{C}$, differential thermal expansion $\Delta \alpha = \alpha_{\text{Cu}} - \alpha_{\text{dielectric}} \approx 14.5\,\text{ppm/K}$ closes the gap:
   $$\Delta h_{\text{thermal}} = \Delta \alpha \cdot \Delta T \cdot t_{\text{pad}}$$
   Condition for atomic Cu-Cu contact: $\Delta h_{\text{thermal}} \ge h_{\text{dish}}$.

3. **Contact Resistance & Interfacial Quality**:
   $$R_{\text{bond}} = \frac{\rho_{\text{Cu}} t_{\text{pad}}}{A_{\text{pad}} \cdot \eta_{\text{contact}}} + R_{\text{constriction}}$$
   At pitch $P = 1.0\,\mu\text{m}$, contact resistance per pad is $10\text{--}18\,\text{m}\Omega$.

---

### 2.4 Transient ESD & Transmission Line Pulse (TLP) Verification

1. **Fast Transient Inductive Overshoot**:
   During a CDM event ($I_{\text{peak}} \approx 3.5\,\text{A}$, rise time $t_r = 150\,\text{ps}$, $\frac{dI}{dt} \approx 23.3\,\text{A/ns}$):
   $$V_{\text{clamp\_pad}} = V_{t1} + I_{\text{CDM}} \cdot R_{\text{dynamic}} + L_{\text{bus}} \frac{dI}{dt}$$
   where $L_{\text{bus}}$ is the parasitic inductance of the power/ground discharge rail.

2. **Thin-Oxide Gate Dielectric Rupture**:
   $$V_{\text{margin}} = V_{\text{breakdown}} - V_{\text{clamp\_pad}}$$
   Safe condition: $V_{\text{margin}} > 0.4\,\text{V}$ (maintaining gate dielectric integrity).

3. **Thermal Failure Limit ($I_{t2}$)**:
   Silicon junction melting occurs if dissipated ESD energy exceeds critical adiabatic enthalpy threshold:
   $$I_{\text{t2\_safe}} = J_{\text{max}} \cdot W_{\text{clamp}} \cdot \sqrt{\frac{1}{t_{\text{pulse}}}}$$

---

## 3. Subsystem Architecture

The following new modules will be implemented in `crates/layout_sim/src/`:
- `crates/layout_sim/src/cfet/mod.rs`: Monolithic 3D CFET device geometry, MDI parasitics, cell footprint scaling, vertical thermal trapping.
- `crates/layout_sim/src/high_na_euv/mod.rs`: 0.55 NA anamorphic optical transfer function, photon shot noise stochastics, LER/LWR, defectivity rate.
- `crates/layout_sim/src/hybrid_bonding/mod.rs`: Sub-micron Cu-Cu direct hybrid bonding, CMP dishing and thermo-compression expansion, misalignment overlay.
- `crates/layout_sim/src/esd/mod.rs`: Fast transient ESD clamp model, CDM/HBM inductive overshoot, thin-oxide breakdown margin, $I_{t2}$ failure check.

---

## 4. Verification Plan

1. **Unit & Integration Tests (`phase8_tests.rs`)**:
   - `test_cfet_monolithic_3d_stacking_and_thermal_trapping`: Validates 3T footprint reduction, MDI parasitics, and top-sheet vertical thermal gradient.
   - `test_high_na_euv_anamorphic_optics_and_shot_noise`: Tests $0.55\,\text{NA}$ anamorphic PSF, photon shot noise statistics, and defect rate ($P_{\text{defect}} < 10^{-9}$).
   - `test_sub_micron_hybrid_bonding_dishing_and_contact`: Verifies CMP dishing closure at $250\,^\circ\text{C}$, $< 100\,\text{nm}$ overlay margin, and $R_{\text{bond}} < 20\,\text{m}\Omega$.
   - `test_transient_esd_cdm_inductive_overshoot_and_dielectric_margin`: Simulates $3.5\,\text{A}$ CDM transient pulse, calculates $L \frac{dI}{dt}$ overshoot, and verifies oxide breakdown safety margin.
2. **Coupled QuestaSim & End-to-End Multiphysics Pipeline**:
   - `run_gds_simulation_pipeline.rs` updated with Phase 8 execution and report sections.
   - `sim_gui` updated with Phase 8 visualizer metrics.
   - Batch runner `run_questasim_coupled_sim.bat` verification.
