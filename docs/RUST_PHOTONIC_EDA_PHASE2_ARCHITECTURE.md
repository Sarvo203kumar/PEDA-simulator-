# Phase 2 Architecture: Pure-Rust Differentiable Photonic EDA & Quantum Simulation Stack

**Author:** Principal Photonic EDA Architect & Simulation Engineer  
**Date:** 2026-11-20  
**Status:** PHASE 2 COMPLETE — Awaiting Phase Gate 2 Approval  
**Strict Policy:** Pure Rust for all core structures, solvers, linear algebra, compact models, circuit engines, layout, services, and GUI. Python strictly restricted to user scripts, reference validation harnesses, and thin PyO3 bindings.

---

## 1. Executive Summary & Crate Layer Architecture

This architectural specification defines the production-grade, pure-Rust implementation of the **Open Differentiable Photonic EDA Simulation Stack & Quantum Bridge**. The system translates photonics from electromagnetic field physics through circuit-level S-parameters to quantum state evolution.

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│                             USER APPLICATION LAYER                               │
│     Native Desktop & Web GUI (egui/wgpu)   │   Headless CLI  │   Python (PyO3)   │
└────────────────────────────────────────┬─────────────────────────────────────────┘
                                         │
┌────────────────────────────────────────┴─────────────────────────────────────────┐
│                           BACKEND & SERVICE LAYER                                │
│     diff_photonic_service: axum REST API + tokio Job Queue + WebSocket Stream    │
└────────────────────────────────────────┬─────────────────────────────────────────┘
                                         │
┌────────────────────────────────────────┴─────────────────────────────────────────┐
│                           CIRCUIT & QUANTUM ENGINE                               │
│  Layer C: diff_photonic_circuit (Schur MNA, Adjoint VJP, SVEA Baseband Envelope) │
│  Layer F: diff_photonic_quantum (Stinespring U(2M), CV Optics, HOM, SNSPD POVM) │
└────────────────────────────────────────┬─────────────────────────────────────────┘
                                         │
┌────────────────────────────────────────┴─────────────────────────────────────────┐
│                         COMPACT MODELS & CO-SIMULATION                           │
│  Layer B: diff_photonic_models (Waveguide, Coupler, Ring, MZI, Phase Shifter)   │
│  Layer E: diff_photonic_electro_opt (Verilog-A, Plasma Dispersion, Thermal RC)   │
└────────────────────────────────────────┬─────────────────────────────────────────┘
                                         │
┌────────────────────────────────────────┴─────────────────────────────────────────┐
│                            DEVICE SOLVERS & LAYOUT                               │
│  Layer A: diff_photonic_solvers (2D Mode Solver, 3D wgpu FDTD, EME Star Product)  │
│  Layer D: diff_photonic_layout (GDSII, OASIS SEMI P39, geo Polygons, Optical LVS)│
└────────────────────────────────────────┬─────────────────────────────────────────┘
                                         │
┌────────────────────────────────────────┴─────────────────────────────────────────┐
│                         MATHEMATICS & FOUNDATIONAL TYPES                         │
│  diff_photonic_core: OpticalPort, ModalIndex, Units, Spatial Coordinates, Errors │
│  diff_photonic_math: faer (c64), num-complex, rustfft, rayon, Adjoint Traits     │
└──────────────────────────────────────────────────────────────────────────────────┘
```

---

## 2. Layer A: Pure-Rust Device Solvers (`diff_photonic_solvers`)

### 2.1 2D Semi-Vectorial Finite-Difference Mode Solver
Solves for the propagating optical eigenmodes ($\text{TE}_{00}$, $\text{TM}_{00}$, higher-order modes) in dielectric strip and rib waveguides.

#### Governing Equations & Boundary Weighting
For high-index-contrast silicon waveguides ($n_{\text{core}} \approx 3.476, n_{\text{clad}} \approx 1.444$), the normal electric field component jumps discontinuously ($D_{\perp} = \epsilon E_{\perp}$). The solver implements the semi-vectorial wave equations with interface jump weighting (Fallahkhair 2008):

- **Quasi-TE Modes ($E_x$ dominant):**
  $$\frac{\partial}{\partial x}\left( \frac{1}{n^2} \frac{\partial (n^2 E_x)}{\partial x} \right) + \frac{\partial^2 E_x}{\partial y^2} + k_0^2 n^2(x, y) E_x = \beta^2 E_x$$
  Discretized on a 5-point stencil with cell-interface dielectric weighting:
  $$\left. \frac{\partial}{\partial x}\left( \frac{1}{n^2} \frac{\partial(n^2 E_x)}{\partial x} \right) \right|_{i, j} \approx \frac{1}{\Delta x^2} \left[ \frac{2 n_{i+1, j}^2}{n_{i+1, j}^2 + n_{i, j}^2} E_{x, i+1, j} - \left( \frac{2 n_{i, j}^2}{n_{i+1, j}^2 + n_{i, j}^2} + \frac{2 n_{i, j}^2}{n_{i-1, j}^2 + n_{i, j}^2} \right) E_{x, i, j} + \frac{2 n_{i-1, j}^2}{n_{i-1, j}^2 + n_{i, j}^2} E_{x, i-1, j} \right]$$

- **Quasi-TM Modes ($E_y$ dominant):**
  $$\frac{\partial^2 E_y}{\partial x^2} + \frac{\partial}{\partial y}\left( \frac{1}{n^2} \frac{\partial (n^2 E_y)}{\partial y} \right) + k_0^2 n^2(x, y) E_y = \beta^2 E_y$$

#### Sparse Matrix Formulation & Shift-Invert Krylov Eigensolver
1. Matrix $A$ is assembled in Compressed Sparse Column (CSC) format using `faer-sparse`.
2. Shift-and-invert spectral transformation around target wavenumber $\sigma = (k_0 n_{\text{target}})^2$:
   $$(A - \sigma I)^{-1} x = \mu x, \quad \beta^2 = \sigma + \frac{1}{\mu}$$
3. Pure-Rust Arnoldi / Krylov-Schur iteration evaluates the largest magnitude eigenvalues $\mu$ without external ARPACK Fortran bindings.
4. Outputs: Propagation constant $\beta$, effective index $n_{\text{eff}} = \beta / k_0$, group index $n_g = n_{\text{eff}} - \lambda \frac{dn_{\text{eff}}}{d\lambda}$, and core confinement factor $\Gamma = \frac{\iint_{\text{core}} |E|^2 dx dy}{\iint_{\text{total}} |E|^2 dx dy}$.

### 2.2 3D FDTD Solver (`wgpu` Compute Engine)
- **Grid:** Staggered 3D Yee cell discretization ($E_x, E_y, E_z$ on edges; $H_x, H_y, H_z$ on faces).
- **Subpixel Smoothing:** Farjadpour dielectric tensor averaging across interfaces to eliminate staircase dispersion.
- **Boundaries:** Convolutional Perfectly Matched Layers (CPML) with stretched coordinate parameters $\kappa_w, \alpha_w, \sigma_w$.
- **Compute Pipeline:** WGSL compute shaders executed via `wgpu` over unified buffer memory on Windows (Vulkan/DirectX 12), Linux (Vulkan), and macOS (Metal).

### 2.3 Eigenmode Expansion (EME) & Redheffer Star Product
- Decomposes longitudinal structures into $N$ invariant cross-sectional slices.
- Computes mode overlaps via the unconjugated Lorentz reciprocity inner product:
  $$c_m = \frac{1}{2} \iint (E_1 \times H_2 - E_2 \times H_1) \cdot \hat{z} \, dx dy$$
- Cascades slice scattering matrices via the numerically stable Redheffer star product ($S_A \star S_B$).

---

## 3. Layer B: Pure-Rust Compact Model Library (`diff_photonic_models`)

### 3.1 Modal Port Convention & Multi-Mode S-Parameters
Ports are indexed as a composite key:
```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ModalPortId {
    pub component_id: String,
    pub port_name: String,
    pub mode_idx: usize,      // 0 = fundamental, 1 = first-order, etc.
    pub polarization: Polarization, // TE or TM
}
```

### 3.2 Canonical Compact Models
Each compact model implements the `CompactModel` trait:
```rust
pub trait CompactModel: Send + Sync {
    fn port_names(&self) -> Vec<String>;
    fn evaluate_s(&self, wavelength: f64) -> SMatrix;
    fn evaluate_s_batch(&self, wavelengths: &[f64]) -> Vec<SMatrix>;
    fn evaluate_jacobian(&self, wavelength: f64) -> HashMap<String, SMatrix>;
}
```

1. **Waveguide (`WaveguideModel`):**
   - Dispersion: $n_{\text{eff}}(\lambda, T) = n_0 - \frac{\lambda - \lambda_0}{\lambda_0}(n_g - n_0) + \frac{dn}{dT}\Delta T$.
   - Field transmission: $t = \exp\left(-\frac{\alpha_{\text{lin}} L}{2} - i \beta L\right)$.
   - Scattering matrix: $S = \begin{pmatrix} 0 & t \\ t & 0 \end{pmatrix}$.
2. **Directional Coupler (`DirectionalCouplerModel`):**
   - Supermode cross-over: Through $\tau = \cos(\frac{\pi L}{2 L_c})$, Cross $\kappa = -i \sin(\frac{\pi L}{2 L_c})$.
   - $S^\dagger S = I$ strictly guaranteed under zero insertion loss.
3. **Ring Resonator (`AllPassRingModel` & `AddDropRingModel`):**
   - Roundtrip phase $\phi = \frac{2\pi n_{\text{eff}}}{\lambda} 2\pi R$, loss $a = e^{-\alpha \pi R}$.
   - All-pass transmission: $T_{\text{ring}} = \frac{\tau - a e^{-i\phi}}{1 - \tau a e^{-i\phi}}$.
4. **Mach-Zehnder Interferometer (`MziModel`):**
   - Differential path delay $\Delta L = L_2 - L_1$, phase tuning $\Delta\phi$.
5. **Phase Shifter (`ThermoOpticModel` & `CarrierDispersionModel`):**
   - Thermo-optic: $\Delta\phi = \pi \frac{P}{P_\pi}$.
   - Carrier dispersion: Soref-Bennett empirical equations with domain clamping.

### 3.3 Touchstone Parser & Serializer (`diff_photonic_models::touchstone`)
- Reads and writes `.s1p`, `.s2p`, `.s4p`, and general `.sNp` files.
- Full support for frequency scaling (Hz, kHz, MHz, GHz, THz) and data formats:
  - Real-Imaginary (`RI`)
  - Magnitude-Angle (`MA`)
  - Decibel-Angle (`DB`)
- Algebraic passivity projection via SVD singular value clipping:
  $$\mathbf{S}_{\text{proj}} = \mathbf{U} \operatorname{diag}\left( \min(\sigma_k, 1.0) \right) \mathbf{V}^H$$

---

## 4. Layer C: Differentiable Circuit Simulator (`diff_photonic_circuit`)

### 4.1 Schur Complement S-Matrix Solver
Interconnects arbitrary component instances into a complete circuit scattering matrix.

```
       ┌───────────┐
a_E ──►│           ├──► b_E  (External Ports)
       │  Circuit  │
a_I ◄──┤  Network  │◄── b_I  (Internal Connected Ports)
       └───────────┘
```

1. **Composite Block-Diagonal Matrix:** Assemble all isolated component S-matrices into block diagonal $\mathbf{S}$.
2. **Partitioning:**
   $$\begin{pmatrix} \mathbf{b}_E \\ \mathbf{b}_I \end{pmatrix} = \begin{pmatrix} \mathbf{S}_{EE} & \mathbf{S}_{EI} \\ \mathbf{S}_{IE} & \mathbf{S}_{II} \end{pmatrix} \begin{pmatrix} \mathbf{a}_E \\ \mathbf{a}_I \end{pmatrix}$$
3. **Internal Boundary Condition:** Linked internal ports satisfy $\mathbf{a}_I = \mathbf{C} \mathbf{b}_I$, where $\mathbf{C}$ is the symmetric adjacency permutation matrix.
4. **Schur Complement Solution:**
   $$(\mathbf{C} - \mathbf{S}_{II}) \mathbf{a}_I = \mathbf{S}_{IE} \mathbf{a}_E \implies \mathbf{a}_I = (\mathbf{C} - \mathbf{S}_{II})^{-1} \mathbf{S}_{IE} \mathbf{a}_E$$
   $$\mathbf{S}_{\text{circuit}} = \mathbf{S}_{EE} + \mathbf{S}_{EI} (\mathbf{C} - \mathbf{S}_{II})^{-1} \mathbf{S}_{IE}$$
   Implemented using `faer` LU decomposition with partial pivoting over `Complex<f64>`.

### 4.2 Hand-Written Adjoint Sensitivities (Analytic Reverse-Mode VJP)
Computes the parameter gradient of an arbitrary scalar circuit objective function $\mathcal{L}(\mathbf{S}_{\text{circuit}})$:
$$\bar{\mathbf{S}}_{\text{circuit}} = \frac{\partial \mathcal{L}}{\partial \mathbf{S}_{\text{circuit}}}$$
By electromagnetic Tellegen reciprocity, the adjoint vector $\mathbf{v}$ is obtained by solving a **single adjoint linear system**:
$$(\mathbf{C} - \mathbf{S}_{II})^H \mathbf{v} = \mathbf{S}_{EI}^H \bar{\mathbf{S}}_{\text{circuit}} \mathbf{S}_{IE}$$
The parameter gradient for component parameter $p_k$ is evaluated in closed form:
$$\frac{\partial \mathcal{L}}{\partial p_k} = 2 \operatorname{Re}\left( \mathbf{v}^H \frac{\partial \mathbf{S}_{II}}{\partial p_k} \mathbf{a}_I + \bar{\mathbf{S}}_{\text{circuit}}^H \frac{\partial \mathbf{S}_{EE}}{\partial p_k} \right)$$
- **Complexity:** $O(1)$ memory overhead; identical computational time to one forward pass.

### 4.3 Time-Domain Baseband Envelope ODE Solver (SVEA)
- Slowly Varying Envelope Approximation (SVEA): $E(t) = \operatorname{Re}\left( A(t) e^{i \omega_0 t} \right)$.
- Propagates complex envelopes $A(t) \in \mathbb{C}$ through waveguide delays and cavity rate equations via adaptive Dormand-Prince (RK45) integration.

---

## 5. Layer D: Layout and PDK Adapter (`diff_photonic_layout`)

### 5.1 GDSII & OASIS (SEMI P39) Streaming Engine
- **GDSII:** Fast binary streaming via `gds21`.
- **OASIS:** Zero-copy CBLOCK zlib decompression, supporting cell definitions, geometry boundaries, and text property tags.

### 5.2 2D Polygon Operations & Medial Axis Transform (`geo`)
- Robust 2D boolean clipping (union, intersection, difference) using integer Manhattan and polyline grids.
- Medial Axis Transform (MAT) skeletonization: extracts physical centerline lengths and bend radii from polygonal waveguide layouts.

### 5.3 Optical LVS (Layout vs Schematic) Graph Extraction
- **Spatial Port Snapping:** Employs an R*-Tree (`rstar`) spatial index to match optical pins:
  - Coordinate tolerance: $\Delta r \le 1.5\,\text{nm}$.
  - Anti-parallel angle alignment: $|\Delta\theta - 180.0^\circ| \le 0.01^\circ$.
- **Graph Validation:** Flags optical short circuits (ports connected more than once), unconnected dangling pins, and mismatched waveguide widths.

---

## 6. Layer E: Electro-Optic Co-Simulation (`diff_photonic_electro_opt`)

### 6.1 Verilog-A Discipline & Baseband Optical Nature
Standardizes optical quantities for co-simulation with electrical circuit solvers:
- Potential: `opt_re` ($\operatorname{Re}(A)$, $\sqrt{\text{W}}$) and `opt_im` ($\operatorname{Im}(A)$, $\sqrt{\text{W}}$).
- Flow: Optical power flux in Watts ($|A|^2$).

### 6.2 Free-Carrier Plasma Dispersion (Soref-Bennett)
Models carrier injection and depletion in silicon $p\text{-}n$ junctions:
$$\Delta n = -8.8 \times 10^{-22} \Delta N_e - 8.5 \times 10^{-18} (\Delta N_h)^{0.8}$$
$$\Delta \alpha = 8.5 \times 10^{-18} \Delta N_e + 6.0 \times 10^{-18} \Delta N_h \quad [\text{cm}^{-1}]$$
- Domain clamping: $\Delta N_e, \Delta N_h \in [0, 10^{20}\,\text{cm}^{-3}]$ to prevent unphysical branch cuts in fractional exponents.

### 6.3 Thermal Dissipation & Cross-Talk Model
- 3-stage Foster/Cauer thermal RC network:
  $$\frac{dT}{dt} = \frac{P_{\text{elec}} - (T - T_0) / R_{\text{th}}}{C_{\text{th}}}$$
- Thermal cross-talk kernel: Evaluates steady-state thermal spreading between adjacent MZI heater arms:
  $$\Delta T_i = \sum_j K_{ij} P_j, \quad K_{ij} = K_0 \exp\left(-\frac{d_{ij}}{L_{\text{decay}}}\right)$$

---

## 7. Layer F: Quantum Photonic Bridge (`diff_photonic_quantum`)

### 7.1 Halmos-Stinespring Unitary Dilation
Enforces strict quantum unitarity and bosonic commutation relations for lossy linear optical circuits.

#### Mathematical Foundation
Any passive classical optical circuit has a contractive scattering matrix $\mathbf{S} \in \mathbb{C}^{M \times M}$ satisfying $\|\mathbf{S}\|_2 \le 1.0$. Direct substitution into bosonic creation operators $\hat{b}_i = \sum_j S_{ij} \hat{a}_j$ violates $[\hat{b}_i, \hat{b}_j^\dagger] = \delta_{ij}$.

The system constructs the exact Halmos-Stinespring dilation $\mathbf{U} \in U(2M)$ coupled to $M$ environmental vacuum modes:
$$\mathbf{U} = \begin{pmatrix} \mathbf{S} & \mathbf{D}_1 \\ \mathbf{D}_2 & -\mathbf{S}^\dagger \end{pmatrix}$$
where the defect matrices are:
$$\mathbf{D}_1 = \sqrt{\mathbf{I} - \mathbf{S} \mathbf{S}^\dagger}, \quad \mathbf{D}_2 = \sqrt{\mathbf{I} - \mathbf{S}^\dagger \mathbf{S}}$$

#### SVD Proof of Unitarity & Commutation Preservation
Using the SVD $\mathbf{S} = \mathbf{V} \mathbf{\Sigma} \mathbf{W}^\dagger$, with $\sigma_k \in [0, 1]$:
$$\mathbf{D}_1 = \mathbf{V} \operatorname{diag}\left(\sqrt{1 - \sigma_k^2}\right) \mathbf{V}^\dagger, \quad \mathbf{D}_2 = \mathbf{W} \operatorname{diag}\left(\sqrt{1 - \sigma_k^2}\right) \mathbf{W}^\dagger$$
Since $\mathbf{D}_1 \mathbf{S} = \mathbf{S} \mathbf{D}_2$, we have:
$$\mathbf{U}^\dagger \mathbf{U} = \begin{pmatrix} \mathbf{S}^\dagger \mathbf{S} + \mathbf{D}_2^2 & \mathbf{S}^\dagger \mathbf{D}_1 - \mathbf{D}_2 \mathbf{S}^\dagger \\ \mathbf{D}_1 \mathbf{S} - \mathbf{S} \mathbf{D}_2 & \mathbf{D}_1^2 + \mathbf{S} \mathbf{S}^\dagger \end{pmatrix} = \begin{pmatrix} \mathbf{I}_M & \mathbf{0} \\ \mathbf{0} & \mathbf{I}_M \end{pmatrix} = \mathbf{I}_{2M}$$
Thus, $[\hat{b}_i, \hat{b}_j^\dagger] = \delta_{ij}$ holds to machine precision ($< 10^{-15}$).

### 7.2 Hong-Ou-Mandel (HOM) Two-Photon Interference Engine
- Evaluates output two-photon Fock states $|\psi_{\text{out}}\rangle$ from incident state $|1, 1\rangle$:
  $$|\psi_{\text{out}}\rangle = \sqrt{2} U_{11} U_{12} |2, 0\rangle + \sqrt{2} U_{21} U_{22} |0, 2\rangle + (U_{11} U_{22} + U_{12} U_{21}) |1, 1\rangle$$
- Temporal overlap convolution with Gaussian wavepacket coherence $\tau_{\text{coh}}$ and internal mode distinguishability $\mathcal{D}$:
  $$P_{\text{coinc}}(\Delta \tau) = |U_{11} U_{22}|^2 + |U_{12} U_{21}|^2 + 2 \operatorname{Re}\left( U_{11} U_{22} U_{12}^* U_{21}^* \right) (1 - \mathcal{D}) e^{-(\Delta \tau / \tau_{\text{coh}})^2}$$
- Benchmark BM-8: Ideal 50:50 coupler yields $P_{\text{coinc}}(0) = 0.0000$ and $V_{\text{HOM}} = 1.0000$.

### 7.3 Continuous-Variable Squeezed Light Optics
- Gaussian state representation via mean displacement vector $\mathbf{d} \in \mathbb{R}^{2M}$ and covariance matrix $\mathbf{\sigma} \in \mathbb{R}^{2M \times 2M}$.
- Symplectic transformations: Squeezing $S(r)$, phase rotation $R(\theta)$, and beam splitting $B(\theta)$.
- 2D Wigner quasi-probability distribution calculation:
  $$W(\mathbf{x}, \mathbf{p}) = \frac{1}{\pi \sqrt{\det(\mathbf{\sigma})}} \exp\left( -\frac{1}{2} (\mathbf{r} - \mathbf{d})^T \mathbf{\sigma}^{-1} (\mathbf{r} - \mathbf{d}) \right)$$

### 7.4 POVM Single-Photon Detector Models
1. **Threshold SNSPD (`SnspdDetector`):**
   - Click probability for Fock state $|n\rangle$:
     $$P(\text{click} \mid n) = 1 - (1 - \eta)^n (1 - p_{\text{dark}})$$
   - Gaussian timing jitter convolution: $\sigma_{\text{jitter}} \approx 15-30\,\text{ps}$.
2. **Photon-Number-Resolving Detector (`PnrdDetector`):**
   - Exact binomial transition matrix $P(m \mid n) = \binom{n}{m} \eta^m (1 - \eta)^{n-m}$ for $m \le n$.
   - Includes infinite-tail completeness bin $(-\infty, 1/2]$ ensuring $\sum_m P(m \mid n) = 1.000000000000$.

---

## 8. Backend Services & Frontend Visualization

### 8.1 Backend Daemon (`diff_photonic_service`)
- **Technology:** `axum` + `tokio`.
- **Endpoints:**
  - `POST /api/v1/circuits/compile`: Netlist to S-matrix reduction.
  - `POST /api/v1/simulate/wavelength_sweep`: Vectorized multi-wavelength transmission.
  - `POST /api/v1/simulate/monte_carlo`: Wafer-scale yield distribution.
  - `WS /api/v1/stream/fdtd`: Binary WebSocket stream broadcasting 60 FPS 2D field heatmaps.
- **Worker Management:** Bounded priority task queue with Rayon worker pools.

### 8.2 Frontend & GUI (`diff_photonic_gui`)
- **Technology:** `egui` + `eframe` + `wgpu`.
- **Deployment:** Native executable (Windows, Linux, macOS) and WebAssembly (`.wasm`) browser build.
- **Features:**
  - Embedded `wgpu` viewport rendering interactive 2D mode profiles and FDTD electromagnetic field wavefronts.
  - Interactive GDSII layout canvas with layer toggles and pin snapping.
  - Real-time Bode plot spectrum visualizer with mouseover marker inspection.

---

## 9. Verification & Analytical Benchmarks (BM-1 to BM-9)

All implementations must pass the 9 analytical benchmark gates with $< 1.0\%$ relative error:

| Benchmark ID | Layer | Description | Target Value | Acceptance Criteria |
| :--- | :--- | :--- | :--- | :--- |
| **BM-1** | Layer A | Silicon Strip Waveguide ($450 \times 220\,\text{nm}$) | $n_{\text{eff}} \approx 2.445 \pm 0.035$ | Error $\le 1.5\%$, $\Gamma > 70\%$ |
| **BM-2** | Layer B | Directional Coupler Supermode Transfer | $50:50$ cross/through split | Power $= 0.5000 \pm 0.0001$, Phase $= -90.0^\circ$ |
| **BM-3** | Layer B | All-Pass Ring Resonator ($R = 10\,\mu\text{m}$) | $\text{FSR} \approx 9.10\,\text{nm}$, $Q > 10^4$ | FSR error $\le 0.5\%$ |
| **BM-4** | Layer B | Unbalanced MZI ($\Delta L = 50\,\mu\text{m}$) | $\text{FSR} \approx 11.44\,\text{nm}$ | FSR error $\le 0.5\%$ |
| **BM-5** | Layer B | Thermo-Optic $\pi$ Phase Shifter | $\Delta\phi = \pi$ at $P = P_\pi$ | Residual error $< 10^{-6}\,\text{rad}$ |
| **BM-6** | Layer B | Touchstone v1/v2 Serialization Roundtrip | Precision preservation | Relative error $< 10^{-10}$ |
| **BM-7** | Layer F | Lossy Bosonic Commutation Preservation | $\|\mathbf{U}\mathbf{U}^\dagger - \mathbf{I}_{2M}\|_\infty$ | Deviation $< 10^{-12}$ |
| **BM-8** | Layer F | Hong-Ou-Mandel Two-Photon Interference | Visibility $V_{\text{HOM}}$ | $V = 1.0000 \pm 0.0001$, $P_{\text{coinc}}(0) < 10^{-12}$ |
| **BM-9** | Layer F | Single-Photon Antibunching | $g^{(2)}(0)$ | $g^{(2)}(0) = 0.0000$ (True single-photon emitter) |

---

## 10. Phase Gate 2 Approval Checkpoints

Please confirm approval on this Phase 2 Master Architectural Specification so we can proceed to Phase 3 (Incremental Implementation in small verified milestones):
1. **Device Solvers (Layer A):** 2D semi-vectorial mode solver with Fallahkhair weighting + `wgpu` 3D FDTD.
2. **Compact Models (Layer B):** Canonical models with analytical Jacobians + zero-copy Touchstone.
3. **Circuit Core (Layer C):** `faer` Schur complement reduction + $O(1)$ adjoint VJPs + baseband ODEs.
4. **Layout (Layer D):** GDSII/OASIS + `geo` + `rstar` optical LVS graph extraction.
5. **Electro-Optics (Layer E):** Verilog-A conventions + clamped plasma dispersion + thermal RC.
6. **Quantum Bridge (Layer F):** SVD Halmos-Stinespring $U(2M)$ dilation + HOM dip + SNSPD/PNRD POVM.
7. **Services & UI:** `axum` backend + `egui`/`wgpu` interactive visualizer.
