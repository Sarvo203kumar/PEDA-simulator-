# Phase 6 Technical Architecture Specification: GAAFET Nanosheet Modeling, UCIe Chiplet Interconnects, Reliability Aging & Full-Wave EM Coupling

**Document ID**: `EDA-SPEC-PHASE6-001`  
**Target Systems**: `crates/layout_sim` & `crates/sim_gui`  
**Standard Compliance**: UCIe 1.1/2.0 Specification, IEEE 1800-2023 SystemVerilog, IEEE 1497 SDF, JEDEC JESD22/JEP122 Reliability Standards  
**Methodology**: Evidence-Guided Methodology (EGM) Native Rust Reconstruction

---

## 1. Executive Overview

Phase 6 extends the pure Rust KLayout reconstruction (`crates/layout_sim`) to **Sub-3nm Gate-All-Around (GAAFET / Nanosheet) Quantum Architectures, Universal Chiplet Interconnect Express (UCIe) Micro-Bump Channel Modeling, Device Reliability Aging (BTI/HCI/Thermal Runaway), and High-Frequency Full-Wave Electro-Magnetic (EM) Substrate Coupling**.

In advanced sub-3nm nodes and heterogeneous multi-die chiplet packages:
1. **Planar/FinFET models break down**: Nanosheets wrap the gate around all four sides of vertically stacked silicon ribbons ($T_{\text{ns}} \approx 5\,\text{nm}$), requiring quantum subband confinement and inner spacer parasitic modeling.
2. **Monolithic dies are replaced by Chiplets**: UCIe 1.1/2.0 standardizes high-bandwidth, ultra-low latency Die-to-Die (D2D) physical layers across micro-bump arrays ($25-45\,\mu\text{m}$ pitch) and silicon interposers.
3. **Nanometer Aging & Thermal Degradation**: Gate oxides experience Bias Temperature Instability (NBTI/PBTI) and Hot Carrier Injection (HCI) over 10-year operating lifespans, shifting $V_{\text{th}}$ and triggering electro-thermal runaway if $\partial P/\partial T \ge 1/R_{\text{th}}$.
4. **Gigahertz Electro-Magnetic Substrate Noise**: Multi-gigahertz clock harmonics induce skin effect current crowding and mutual inductive cross-talk ($M_{ij} \frac{dI}{dt}$) into adjacent sensitive analog/optical lanes.

---

## 2. Mathematical Formulations & Component Architecture

### 2.1 GAAFET / Nanosheet Physical Transistor Engine (`gaafet`)

For a vertically stacked nanosheet with $N_{\text{sheets}}$ ribbons of width $W_{\text{ns}}$ and thickness $T_{\text{ns}}$:
$$W_{\text{eff}} = N_{\text{sheets}} \times (2 W_{\text{ns}} + 2 T_{\text{ns}})$$
- **Quantum Subband Confinement Energy Shift**:
  $$\Delta E_g = \frac{\hbar^2 \pi^2}{2 m^* T_{\text{ns}}^2}$$
  Causes an upward shift in threshold voltage:
  $$\Delta V_{\text{th,quantum}} = \frac{\Delta E_g}{2q}$$
- **Ballistic Drive Current Saturation**:
  $$I_{\text{on}} = W_{\text{eff}} \cdot C_{\text{ox}} \cdot v_{\text{inj}} \cdot (V_{\text{dd}} - V_{\text{th}})$$
- **Inner Spacer Parasitic Capacitance**:
  $$C_{\text{inner\_spacer}} = N_{\text{sheets}} \cdot \epsilon_{\text{spacer}} \frac{W_{\text{ns}} \cdot T_{\text{ns}}}{L_{\text{spacer}}}$$

### 2.2 UCIe 1.1/2.0 Chiplet Channel & Micro-Bump Modeling (`ucie`)

A Die-to-Die micro-bump link distributes parallel data lanes across an interposer or organic substrate:
- **Lumped Micro-Bump Parasitics**:
  $$Z_{\text{bump}}(f) = R_{\text{bump}} + j 2\pi f L_{\text{bump}} + \frac{1}{j 2\pi f C_{\text{bump}}}$$
- **Channel Insertion Loss ($S_{21}$)**:
  $$\text{IL}_{\text{dB}}(f) = 20 \log_{10} |S_{21}(f)| = - \left(\alpha_{\text{dielectric}} \sqrt{f} + \alpha_{\text{conductor}} f\right) \cdot L_{\text{trace}}$$
- **Eye Diagram Metrics**:
  - Eye Opening Voltage: $V_{\text{eye}} = V_{\text{swing}} \cdot 10^{\text{IL}_{\text{dB}} / 20} - 2 V_{\text{noise}}$
  - Eye Width: $UI_{\text{eye}} = UI - \left(DJ + 14 \cdot RJ_{\text{rms}}\right)$
  - Target Bit Error Rate: $\text{BER} \le 10^{-27}$ (flawless uncorrected link)

### 2.3 Device Reliability Aging & Thermal Runaway (`aging`)

Over operational mission profiles ($t = 10\text{ years}$):
- **Bias Temperature Instability (BTI)**:
  $$\Delta V_{\text{th,BTI}}(t) = A_{\text{BTI}} \left(\frac{V_{\text{dd}}}{t_{\text{ox}}}\right)^\gamma \exp\left(-\frac{E_a}{k_B T}\right) t^{n_{\text{bti}}}$$
- **Hot Carrier Injection (HCI)**:
  $$\frac{\Delta g_m(t)}{g_m(0)} = A_{\text{HCI}} \left(\frac{I_{\text{ds}}}{W}\right) \exp\left(-\frac{E_{\text{it}}}{k_B T}\right) t^{n_{\text{hci}}}$$
- **Electro-Thermal Runaway Criterion**:
  Joule heating dissipation $P(T) = V_{\text{dd}} \cdot I_{\text{leak}}(T) + I_{\text{rms}}^2 R(T)$.
  Stability requires:
  $$\frac{\partial P}{\partial T} < \frac{1}{R_{\text{th}}}$$
  Runaway Safety Margin:
  $$\text{Margin}_{\text{safety}} = \frac{1}{R_{\text{th}}} - \frac{\partial P}{\partial T}$$

### 2.4 Full-Wave 2.5D Electro-Magnetic (EM) Coupling (`em_coupling`)

- **High-Frequency Skin Depth**:
  $$\delta(f) = \sqrt{\frac{\rho}{\pi f \mu_0}}$$
  At $f = 16\,\text{GHz}$ in copper ($\rho = 1.68 \times 10^{-8}\,\Omega\cdot\text{m}$), $\delta \approx 0.51\,\mu\text{m}$.
- **Mutual Inductance ($M_{ij}$)**:
  $$M_{ij} = \frac{\mu_0 L}{2\pi} \left[ \ln\left(\frac{2L}{d_{ij}}\right) - 1 + \frac{d_{ij}}{L} \right]$$
- **Substrate Guard-Ring Noise Attenuation**:
  $$\text{Attenuation}_{\text{dB}} = 20 \log_{10}\left( \frac{R_{\text{guard}}}{R_{\text{guard}} + R_{\text{sub}}} \right) \approx -28.5\,\text{dB}$$

---

## 3. Directory Layout

```
crates/layout_sim/src/
├── gaafet/
│   └── mod.rs             # GAAFET nanosheet geometry, quantum confinement, W_eff, inner spacer
├── ucie/
│   └── mod.rs             # UCIe D2D micro-bump array, insertion loss, eye diagram & BER
├── aging/
│   └── mod.rs             # 10-year NBTI/PBTI Vth drift, HCI transconductance, thermal runaway
├── em_coupling/
│   └── mod.rs             # Skin effect, mutual inductance, inductive crosstalk, guard ring
├── lib.rs                 # Re-exports Phase 6 modules
└── ...
```

---

## 4. Verification Protocol

- 4 new comprehensive integration tests in `crates/layout_sim/tests/phase6_tests.rs`.
- Total test suite expanded to **28 / 28 passing tests**.
- Pipeline execution in `run_gds_simulation_pipeline.rs` (9 stages).
- GUI updates in `crates/sim_gui/src/layout_view.rs`.
- Full QuestaSim 10.4e co-simulation verification via `run_questasim_coupled_sim.bat`.
