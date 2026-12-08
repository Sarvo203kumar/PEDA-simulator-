# Phase 7 Specification: Backside Power Delivery (BSPDN), Cryogenic CMOS (4K/77K), Statistical Static Timing (SSTA/POCV), and Piezoresistive Stress-Mobility Modulation

**Document ID**: `DOC-EDA-PHASE7-SPEC-001`  
**Status**: APPROVED & ACTIVE  
**Engine Target**: Pure Rust `crates/layout_sim` & `crates/sim_gui`  
**Verification Target**: Siemens QuestaSim 10.4e DPI-C + Rust Integration Suite  

---

## 1. Executive Summary & Architectural Scope

Phase 7 expands the native pure Rust KLayout reconstruction (`crates/layout_sim`) to address sub-2nm advanced node scaling challenges (TSMC A16, Intel 14A/18A PowerVia), quantum controller co-integration (Cryo-CMOS), statistical manufacturing variations, and multi-physics thermo-mechanical stress effects:

1. **Backside Power Delivery Network (BSPDN / PowerVia / Buried Power Rail BPR)**:
   - Decouples signal interconnects (frontside BEOL) from power delivery (backside).
   - Sub-100nm Nano-TSVs (nTSVs) through thinned silicon substrate directly contacting Buried Power Rails (Ru/W BPR).
   - Evaluation of frontside routing track recovery (-30% congestion), 6x IR-drop reduction, and backside substrate thermal dissipation penalty.

2. **Cryogenic CMOS Modeling for Quantum Control & Cryo-HPC (4K / 77K)**:
   - Physics-based carrier freeze-out ($n_c(T)$) and incomplete ionization.
   - Subthreshold swing steepening down to the physical quantum saturation floor ($S_{\text{sat}} \approx 8\text{--}12\,\text{mV/dec}$ at $4\,\text{K}$).
   - Ballistic velocity overshoot (+80% electron mobility boost) reducing intrinsic inverter delay by 35-45%.
   - Temperature-dependent thermal conductivity $\kappa(T)$ with phonon Casimir boundary scattering.

3. **Statistical Static Timing Analysis (SSTA / POCV) & Spatial Correlation**:
   - Parametric-On-Chip-Variation (POCV) with Gaussian random field delay propagation.
   - Spatial covariance kernel $\rho(r) = \exp(-r / L_{\text{corr}})$ with lithographic correlation length $L_{\text{corr}} = 25\,\mu\text{m}$.
   - Pelgrom-law Random Dopant Fluctuation (RDF) and Line-Edge Roughness (LER) $\Delta L_g$ distribution.
   - Full statistical timing closure ($3\sigma$ signoff margin, timing yield estimation).

4. **Piezoresistive Stress-Mobility Modulation Engine (Silicon [110] Tensor)**:
   - Piezoresistive tensor coupling mechanical stress fields ($\sigma_{xx}, \sigma_{yy}, \sigma_{zz}$) from thermal expansion and TSV arrays.
   - Anisotropic NMOS/PMOS mobility shifts ($\frac{\Delta \mu}{\mu} = \pi_{\parallel} \sigma_{\parallel} + \pi_{\perp} \sigma_{\perp}$).
   - Dynamic logic cell drive current and propagation delay skew calculation.

---

## 2. Mathematical Formulations & Physics Models

### 2.1 Backside Power Delivery Network (BSPDN & BPR)
The network models a backside metal grid (BM1, BM2) connecting to frontside active transistors through nano-TSVs (nTSVs) and Buried Power Rails (BPR):

1. **Nano-TSV Resistance and Capacitance**:
   $$R_{\text{nTSV}} = \frac{4 \rho_{\text{metal}} h_{\text{nTSV}}}{\pi d_{\text{nTSV}}^2}$$
   $$C_{\text{nTSV}} = \frac{2 \pi \epsilon_0 \kappa_{\text{liner}} h_{\text{nTSV}}}{\ln\left(1 + \frac{2 t_{\text{liner}}}{d_{\text{nTSV}}}\right)}$$
   where $d_{\text{nTSV}} \approx 50\,\text{nm}$, $h_{\text{nTSV}} \approx 200\,\text{nm}$, and $t_{\text{liner}} \approx 5\,\text{nm}$.

2. **Backside vs Frontside IR-Drop Advantage**:
   $$V_{\text{drop,BSPDN}} = I_{\text{cell}} \cdot (R_{\text{BM}} + R_{\text{nTSV}} + R_{\text{BPR}})$$
   Because backside metals can be fabricated significantly thicker without capacitive cross-talk to frontside signal wires, effective resistance drops by $75\text{--}85\%$.

3. **Substrate Thermal Impedance Modification**:
   Wafer thinning down to $T_{\text{sub}} \approx 200\,\text{nm}$ bonded to a low-conductivity dielectric interface layer ($\text{SiO}_2$ / polymer bond layer $\kappa \approx 1.2\,\text{W/m}\cdot\text{K}$) increases the thermal resistance to backside heat extraction:
   $$R_{\text{th,penalty}} = \frac{t_{\text{bond}}}{\kappa_{\text{bond}} \cdot A_{\text{die}}}$$

---

### 2.2 Cryogenic CMOS Modeling (4K & 77K)

1. **Carrier Freeze-Out & Incomplete Ionization**:
   $$N_D^+(T) = \frac{N_D}{1 + g_D \exp\left(\frac{E_F - E_D}{k_B T}\right)}$$
   At $77\,\text{K}$, freeze-out is moderate ($\sim 15\text{--}25\%$). At $4\,\text{K}$, bulk carriers freeze out into impurity bands, confining active conduction strictly to field-induced surface 2DEG inversion layers.

2. **Steep Subthreshold Swing ($S$)**:
   $$S(T) = \max\left(\ln(10) \cdot \frac{m k_B T}{q}, S_{\text{floor}}\right)$$
   where $S_{\text{floor}} \approx 9.5\,\text{mV/dec}$ at $4\,\text{K}$ due to band-tail localized state hopping and zero-point thermal fluctuation limits.

3. **Cryogenic Mobility & Velocity Saturation Boost**:
   Due to suppressed acoustic and optical phonon scattering:
   $$\mu(T) = \mu_0 \cdot \left(\frac{300}{T}\right)^{\alpha_{\mu}}, \quad \alpha_{\mu} \approx 0.8\text{--}1.2$$
   Saturation velocity increases by $\sim 30\%$, boosting drive current $I_{\text{on}}$ and reducing gate propagation delay:
   $$\tau_{\text{cryo}}(T) = \tau_{300} \cdot \left[1 - \beta_{\tau} \cdot \left(1 - \frac{T}{300}\right)\right]$$

---

### 2.3 Statistical Static Timing Analysis (SSTA / POCV)

1. **Spatial Correlation Matrix**:
   For two logic gates at coordinates $\vec{r}_i = (x_i, y_i)$ and $\vec{r}_j = (x_j, y_j)$:
   $$d_{ij} = \|\vec{r}_i - \vec{r}_j\|_2$$
   $$\rho_{ij} = \exp\left(-\frac{d_{ij}}{L_{\text{corr}}}\right)$$

2. **Path Delay Distribution**:
   For a path containing $N$ logic gates where gate $i$ has nominal delay $D_i$ and variation sensitivity $\sigma_i = c_{\text{pocv}} \cdot D_i$:
   $$\mu_{\text{path}} = \sum_{i=1}^N D_i$$
   $$\sigma_{\text{path}}^2 = \sum_{i=1}^N \sum_{j=1}^N \rho_{ij} \sigma_i \sigma_j$$
   $$\text{Delay}_{3\sigma} = \mu_{\text{path}} + 3 \cdot \sigma_{\text{path}}$$

3. **Timing Yield Calculation**:
   Given clock period $T_{\text{clk}}$:
   $$Z_{\text{margin}} = \frac{T_{\text{clk}} - \mu_{\text{path}}}{\sigma_{\text{path}}}$$
   $$\text{Yield} = \Phi(Z_{\text{margin}}) = \frac{1}{2} \left[1 + \text{erf}\left(\frac{Z_{\text{margin}}}{\sqrt{2}}\right)\right]$$

---

### 2.4 Piezoresistive Stress-Mobility Modulation

1. **Silicon [110] Piezoresistive Coefficients**:
   - NMOS: $\pi_{11}' = -31.6 \times 10^{-11}\,\text{Pa}^{-1}$, $\pi_{12}' = -17.6 \times 10^{-11}\,\text{Pa}^{-1}$
   - PMOS: $\pi_{11}' = +71.8 \times 10^{-11}\,\text{Pa}^{-1}$, $\pi_{12}' = -66.3 \times 10^{-11}\,\text{Pa}^{-1}$

2. **Mobility and Current Modulation**:
   $$\left(\frac{\Delta \mu}{\mu}\right) = \pi_{11}' \sigma_{xx} + \pi_{12}' \sigma_{yy}$$
   $$\Delta I_{\text{on}} = I_{\text{on},0} \cdot \left(\frac{\Delta \mu}{\mu}\right)$$
   $$\Delta t_{\text{delay}} \approx -t_{\text{delay},0} \cdot \left(\frac{\Delta \mu}{\mu}\right)$$

---

## 3. Subsystem Architecture

The following new modules will be implemented within `crates/layout_sim/src/`:
- `crates/layout_sim/src/bspdn/mod.rs`: Backside power delivery, nTSV and BPR models, frontside congestion relief, and thermal resistance penalty.
- `crates/layout_sim/src/cryo/mod.rs`: Cryogenic CMOS operation (4K/77K/300K), carrier freeze-out, subthreshold swing floor, and delay boost.
- `crates/layout_sim/src/ssta/mod.rs`: Parametric on-chip variation, spatial covariance kernel, $3\sigma$ path delay, and timing yield.
- `crates/layout_sim/src/piezo/mod.rs`: Piezoresistive stress-mobility tensor, longitudinal/transverse stress effects, and drive current shifts.

---

## 4. Verification Plan

1. **Unit & Integration Tests**:
   - `test_bspdn_ntsv_and_ir_drop_reduction`: Verifies nTSV resistance, $>5\times$ IR-drop reduction vs frontside, and congestion recovery.
   - `test_cryogenic_cmos_subthreshold_and_delay_boost`: Tests 4K/77K subthreshold swing steepening ($<15\,\text{mV/dec}$) and $>35\%$ gate speedup.
   - `test_ssta_spatial_correlation_and_timing_yield`: Evaluates POCV path delay $\mu, \sigma$ under spatial correlation, and timing yield.
   - `test_piezoresistive_stress_mobility_modulation`: Tests anisotropic NMOS/PMOS mobility modulation under thermal stress.
2. **Coupled QuestaSim & End-to-End Pipeline**:
   - `run_gds_simulation_pipeline.rs` updated with Phase 7 execution and signoff sections.
   - `sim_gui` updated with Phase 7 live metrics and rendering.
   - Batch runner `run_questasim_coupled_sim.bat` verification.
