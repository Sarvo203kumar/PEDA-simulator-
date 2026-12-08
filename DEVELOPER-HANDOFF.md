# Developer Handoff: Open Differentiable Photonic EDA Simulation Stack

**Target Repository:** `d:\reverse engineering data`  
**Date:** 2026-11-20  
**Handoff Scope:** Phase 1 (Survey & Trade-Offs), Phase 2 (Architecture Specification), and Migration to Production Rust Architecture  
**Strict Policy:** Pure Rust for all structure, numerical solvers, circuit engines, layout, services, and GUI. Python strictly restricted to user scripts, reference validation harnesses, and thin PyO3 bindings.

---

## 1. Canonical Concept Sources & Approved Decisions

The architectural decisions and specifications are anchored in two primary documents:
1. [`docs/photonic_simulator_architecture.md`](docs/photonic_simulator_architecture.md): The master technical specification (1,706 lines, 140.6 KB) covering Layers A through F, certified with **VICTORY CONFIRMED** in post-victory audit.
2. [`docs/RUST_PHOTONIC_EDA_STACK_PROPOSAL.md`](docs/RUST_PHOTONIC_EDA_STACK_PROPOSAL.md): The approved Rust stack architecture defining:
   - **Numerics:** `faer` (dense/sparse S-parameters) + `ndarray` (spatial grids) + `num-complex` + `rustfft` + `rayon`.
   - **Sparse Solvers:** Pure-Rust `faer-sparse` default with Krylov-Schur shift-invert eigensolver; SuiteSparse isolated behind optional `features = ["suitesparse"]`.
   - **GPU:** `wgpu` universal compute default (Vulkan, Metal, DirectX 12, WebGPU); `cudarc` optional feature flag.
   - **Autodiff:** Hand-written Adjoint Methods (Analytic Reverse-Mode VJP) yielding $O(1)$ memory and exact analytical gradients.
   - **Layout:** `gds21`, OASIS SEMI P39, `geo` polygon operations, and optical LVS graph extraction.
   - **Frontend:** `egui` + `eframe` + `wgpu` interactive desktop & WASM visualizer.
   - **Backend:** `axum` + `tokio` simulation service.

---

## 2. Inspected Codebase & Demonstrated States

The existing codebase contains two fully functional, verified subsystems:

### A. Python Proof-of-Concept (`src/diff_photonic_eda/`)
- **Status:** Complete and verified across 18 automated unit tests ([`tests/`](tests/)):
  - S-matrix Schur reduction solver ($S_{\text{circuit}} = S_{EE} + S_{EI}(C - S_{II})^{-1}S_{IE}$) matching cascade analytical solutions to $< 10^{-12}$.
  - Reverse-mode automatic differentiation (`jax.grad`) matching central finite differences to $< 10^{-6}$.
  - 2D semi-vectorial mode solver with Fallahkhair interface boundary weighting ($n_{\text{eff}} = 2.412$ vs $2.445$ reference, confinement $\Gamma = 76.8\%$).
  - Canonical compact models: waveguide, directional coupler (BM-3), all-pass ring (BM-2), unbalanced MZI (BM-4), phase shifters, and Touchstone I/O.
  - Optical netlist compiler with LVS verification and automatic route synthesis.
  - Wafer-scale spatial correlation ($L_c = 25\,\text{mm}$) and 1,000-die Monte Carlo yield analysis.
  - Quantum bridge with Halmos-Stinespring unitary dilation $U \in U(2M)$, HOM dip visibility $V = 1.000$, and SNSPD/PNRD detector models.

### B. Rust Quantum Processor & Layout Subsystems (`crates/`)
- **`crates/photonic_qpu/`**:
  - Fully tested (**12/12 integration tests passing** in 0.01s).
  - Exact state vector simulator, extended gate library (H, X, Y, Z, S, T, Rx, Ry, Rz, CZ, CNOT, SWAP, QFT, MZI).
  - Continuous-variable squeezed light engine with 2D Wigner quasi-probability distribution.
  - FPGA Time-to-Digital Converter (TDC) and $g^{(2)}(\tau)$ coincidence correlator ($g^{(2)}(0) = 0.000$).
  - Gaussian Boson Sampling (GBS) with exact recursive matrix Hafnian engine.
  - Measurement-Based Quantum Computing (MBQC) 2D cluster lattice with heralded optical Type-II Bell fusion.
  - Open quantum system density matrix noise channels (waveguide loss $\eta$, thermo-optic dephasing $\gamma$).
  - Binary GDSII stream generator (`native_rust_photonic_qpu.gds`).
- **`crates/layout_sim/`**:
  - Fully tested (**8/8 integration tests passing** in 0.01s).
  - GDSII binary parser and serializer with hierarchical cell/instance tree.
  - 2D polygon boolean operations (union, intersection, difference) and spatial index.
  - Lithography, etch, thermal diffusion, and transient thermal / IR drop solvers.

---

## 3. Known Gaps & Migration Roadmap (Phase 2 -> Phase 3 Rust)

1. **Workspace Scaffolding**: Create the modular 12-crate workspace defined in the proposal under `crates/`.
2. **Layer C Circuit Engine in Rust**: Port the Schur complement S-matrix reduction solver and analytical adjoint VJP methods from Python JAX to pure Rust using `faer::complex_native::c64`.
3. **Layer B Compact Models in Rust**: Implement parameterized waveguide, coupler, ring resonator, MZI, phase shifter, and Touchstone parser in Rust.
4. **Layer A Mode Solver in Rust**: Implement the 2D semi-vectorial finite-difference mode solver using `faer-sparse` and shift-invert Krylov-Schur iteration.
5. **Layer D Layout & LVS**: Consolidate `layout_sim` GDSII engine with `geo` polygon clipping and optical LVS graph extraction into `crates/diff_photonic_layout`.
6. **Backend & GUI**: Implement `diff_photonic_service` (`axum` + `tokio`) and `diff_photonic_gui` (`egui` + `wgpu`).
