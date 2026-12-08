# Rust Photonic EDA Simulation Stack: Technical Architecture & Trade-Off Proposal

**Author:** Principal Photonic EDA Architect & Simulation Engineer  
**Date:** November 2026  
**Status:** PROPOSED (Phase Gate 1 Review)  
**Strict Policy:** Pure Rust core structure, solvers, models, layout, services, and GUI. Python strictly restricted to user scripts, test harnesses, and thin PyO3 bindings.

---

## 1. Executive Summary & Architectural Vision

This proposal defines the complete, end-to-end architecture for an open, differentiable photonic electronic design automation (EDA) simulation stack implemented **strictly in Rust**, with architectural extensibility toward photonic quantum computing hardware (propagation loss, laser phase noise, thermal drift, and single-photon detector/source models).

Following the strict language policy:
- **Rust is the primary language for ALL structure:** Core solvers, linear algebra, compact models, circuit engine, layout/GDS streaming, CLI, backend daemon, and interactive GUI.
- **Python is restricted to scripts:** Reference-data validation (cross-checking MEEP, SAX, Perceval), plotting, and thin PyO3 user bindings.

---

## 2. Technology Stack Evaluation & Trade-Off Analysis

### 2.1 Numerics & Linear Algebra

| Option | Pros | Cons | Recommendation |
| :--- | :--- | :--- | :--- |
| **`faer`** (Dense & Sparse) | State-of-the-art pure Rust linear algebra; multi-threaded; native complex numbers (`Complex<f64>`); faster than OpenBLAS without external C/Fortran toolchains; comprehensive LU, QR, Cholesky, SVD, and Schur complement. | 2D matrix focus; not designed for arbitrary $N$-D tensor slicing. | **Primary Linear Algebra Engine** for Layer B, C, F. |
| **`ndarray`** | $N$-dimensional array slicing, striding, broadcasting; familiar NumPy-style mental model for spatial grids ($x, y, z$). | Linear algebra requires external BLAS/LAPACK linking (`openblas`, `mkl`), which is notoriously fragile on Windows. | **Grid & Tensor Container** for Layer A (FDTD/FEM spatial grids). |
| **`nalgebra`** | Pure Rust; strong geometric transformations; statically sized vector/matrix optimizations. | Optimized for small fixed dimensions (graphics/robotics). High-dimensional complex sparse matrices are unergonomic and slower. | Used only for 2D/3D layout transformations. |
| **`num-complex`** | Industry standard Rust representation for complex numbers (`Complex64`, `Complex32`). Compatible with `faer` and `ndarray`. | None. | **Universal Complex Primitive**. |
| **`rustfft`** | Pure Rust, ultra-fast AVX2/SSE accelerated FFT; zero C dependencies. | None. | **Time-to-Frequency Envelope Engine** (Layer E/C). |
| **`rayon`** | Work-stealing data parallelism; trivial multi-threading across independent wavelength channels $\vec{\lambda}$ and Monte Carlo parameter sweeps. | Thread synchronization overhead if task slices are too small. | **Universal Multi-Core Engine**. |

**Decision:** Adopt a **hybrid numerics core**:
- `faer` + `num-complex` for all S-matrix circuit solutions, Schur complement reductions, SVD passivity projections, and Stinespring dilations.
- `ndarray` for multidimensional FDTD/mode solver spatial grid storage.
- `rustfft` for optical carrier baseband modulation.
- `rayon` for multi-wavelength and wafer-scale Monte Carlo parallelism.

---

### 2.2 Sparse Direct Solvers: Pure Rust vs FFI

The 2D mode solver and 3D frequency-domain field solvers (FDFD/FEM) require solving large sparse linear systems $A x = b$ and generalized eigenvalue problems $A \psi = \beta^2 \psi$.

#### Trade-Off Analysis:
1. **`faer-sparse` (Pure Rust):**
   - *Strengths:* Pure Rust, memory safe, compiles out of the box on Windows (MSVC), Linux, macOS, and WASM. Zero external build tooling.
   - *Limitations:* While dense `faer` is mature, `faer-sparse` direct LU/Cholesky is optimal for systems up to $N \sim 10^5$. It currently lacks distributed MPI solving and out-of-core factorization.
2. **`SuiteSparse` (UMFPACK / KLU) / `MUMPS` via FFI:**
   - *Strengths:* Industry standard for $N > 10^6$ degrees of freedom; nested dissection reordering.
   - *Risk Analysis (HIGH RISK):*
     - Fragile compilation on Windows: Requires CMake, MSVC, Fortran compiler (`gfortran` / `ifort`), OpenMP, and BLAS.
     - Causes severe build failures across developer environments.
     - Incompatible with WebAssembly (WASM) deployment.

#### Proposed Architecture & Risk Mitigation:
Define a clean, decoupled sparse solver abstraction:
```rust
pub trait SparseDirectSolver<T> {
    fn factorize(&mut self, matrix: &SparseColMat<usize, T>) -> Result<(), SolverError>;
    fn solve(&self, rhs: &[T], solution: &mut [T]) -> Result<(), SolverError>;
}
```
- **Default Engine:** Pure Rust `FaerSparseSolver`.
- **Eigensolver:** Pure Rust shift-invert Krylov-Schur / Arnoldi iteration implemented directly over `SparseDirectSolver`, eliminating the need for external ARPACK Fortran libraries.
- **Optional Feature:** Feature-gated `features = ["suitesparse"]` allowing advanced users with C/Fortran environments to link UMFPACK/KLU for massive 3D problems without compromising base portability.

---

### 2.3 GPU Acceleration: `wgpu` vs `cudarc`

| Option | Portability | Performance | Developer Experience | Recommendation |
| :--- | :--- | :--- | :--- | :--- |
| **`wgpu`** (Universal) | 100% cross-platform (Vulkan, Metal, DirectX 12, WebGPU). Runs on Windows, macOS (Apple Silicon), Linux, and Web Browsers. | Near-native compute shader throughput using WGSL compute pipelines. | Pure Rust API, no driver SDKs required; safe GPU resource management. | **Default GPU Layer** |
| **`cudarc`** (NVIDIA Only) | Locked to NVIDIA GPUs on Windows/Linux. Fails on macOS, AMD, Intel, and Web. | Maximum throughput; supports FP64 tensor cores and custom PTX inline assembly. | Requires CUDA Toolkit installed on host machine. | **Optional High-Performance Feature (`features = ["cuda"]`)** |

**Decision:**
- Use **`wgpu`** as the default compute pipeline for hardware-accelerated 3D FDTD Yee grid updates, matrix-vector kernels, and live GUI field rendering.
- Encapsulate FDTD GPU pipelines behind a `ComputeDevice` trait, with an optional `features = ["cuda"]` backend via `cudarc` for high-performance Linux/Windows NVIDIA cluster nodes.

---

### 2.4 Differentiability Strategy (Automatic Differentiation)

Photonic inverse design and circuit parameter optimization require exact reverse-mode derivatives $\partial \mathcal{L} / \partial \mathbf{p}$.

#### Trade-Off Analysis:
1. **Option A: Hand-Written Adjoint Methods (Analytic Reverse-Mode AD)**
   - *Mechanism:* Tellegen's theorem and electromagnetic Lorentz reciprocity allow computing exact S-matrix gradients with **a single adjoint linear solve**:
     $$\mathbf{S}_{\text{circuit}} = \mathbf{S}_{ee} + \mathbf{S}_{ei} (\mathbf{C} - \mathbf{S}_{ii})^{-1} \mathbf{S}_{ie}$$
     Given an output seed $\bar{\mathbf{S}}$, the parameter Jacobian is computed by solving $(\mathbf{C} - \mathbf{S}_{ii})^H \mathbf{v} = \mathbf{S}_{ei}^H \bar{\mathbf{S}} \mathbf{a}_{\text{in}}$, taking $O(1)$ memory and identical compute time to a single forward pass.
   - *Pros:* Zero tape allocation, 10x–50x faster than general autodiff, exact analytical precision, zero compiler plugins, 100% safe Rust.
   - *Cons:* Requires deriving the VJP for each compact model and solver (which we have already derived and benchmarked in Phase 2).
2. **Option B: General-Purpose Rust Autodiff (`burn` / `dfdx`)**
   - *Pros:* Automatic computation graph tracing.
   - *Cons:* Designed for neural networks (dense real tensors). Lacks native support for complex sparse matrix LU solves, shift-invert eigensolvers, and S-parameter reduction. High memory overhead from operation tapes.
3. **Option C: LLVM-level Autodiff (`enzyme`)**
   - *Risk Analysis (EXTREME RISK):* Requires nightly rustc internal LLVM plugins, unstable compiler hooks, breaks frequently with Rust updates, and is virtually unmaintainable on Windows.

**Recommendation:** **Option A (Hand-Written Adjoint Methods)** as the primary differentiable engine.
- Define a standard trait:
  ```rust
  pub trait DifferentiableComponent {
      fn evaluate_s(&self, wl: f64) -> SMatrix;
      fn vjp(&self, wl: f64, s_seed: &SMatrix) -> ParameterGradients;
  }
  ```
- Expose parameter gradients directly to external optimizers (L-BFGS, ADAM, or PyTorch via PyO3).

---

### 2.5 Layout & File I/O

- **GDSII:** Leverage `gds21` for robust, serde-backed GDSII record parsing and serialization.
- **OASIS (SEMI P39):** Implement a zero-copy streaming OASIS parser/writer with CBLOCK zlib compression, modal port property tags, and optical pin metadata.
- **Geometry & Spatial Queries:** Use `geo` crate for 2D polygon operations (boolean unions/differences, boundary clipping, Medial Axis Transform skeletonization). Use `rstar` (R*-Tree) for spatial optical port snapping ($|\Delta r| \le 1.5\,\text{nm}, |\Delta\theta - 180^\circ| \le 0.01^\circ$).
- **Touchstone:** Implement a high-performance zero-copy Touchstone v1/v2 reader/writer (`.s1p` to `.sNp`) supporting RI, MA, and DB formats with frequency normalization.
- **Serialization:** Full `serde` implementation with `serde_json` for netlists and `rkyv` / `bincode` for zero-copy binary state persistence.

---

### 2.6 Backend Services & Job Queue

- **HTTP / WebSocket Daemon:** `axum` + `tokio`.
- **Architecture:**
  - REST endpoints for job submission (`POST /api/v1/simulate`), netlist compilation, and status queries.
  - WebSocket channel (`GET /api/v1/stream`) for streaming live FDTD time-step field heatmaps and optical spectrum sweeps to connected frontends.
- **Job Scheduling:** In-process asynchronous worker pool using bounded `tokio::sync::mpsc` channels and priority queues, preventing out-of-memory crashes under heavy 3D simulations.
- **Persistence:** Local chunked storage using memory-mapped binary files.

---

### 2.7 Frontend & Visualization: `egui` vs `Leptos` vs `Dioxus`

| Framework | Architecture | GPU Integration | WASM / Desktop | Recommendation |
| :--- | :--- | :--- | :--- | :--- |
| **`egui` / `eframe`** | Immediate-mode pure Rust GUI. | Native `wgpu` render pass inside GUI window. Zero IPC overhead. | Compiles natively to standalone desktop executable AND to WebAssembly (`.wasm`) for web browsers. | **Recommended Frontend** |
| **`Dioxus`** | React-style declarative UI (WebView on desktop). | Renders via WebView or Wry; transferring 60 FPS GPU field buffers requires base64 IPC encoding. | Good desktop/web support, but IPC bottleneck for simulation data. | Not recommended for high-rate field rendering. |
| **`Leptos`** | Fine-grained reactive web framework. | Requires WebGL/WebGPU bridge in browser. | Web-only (needs Tauri wrapper for desktop). | Excellent for pure web, but extra layers for native desktop. |

**Decision:** **`egui` + `eframe` + `wgpu` viewport**.
- Single codebase provides both a native Windows/Linux/macOS desktop application and an in-browser WebAssembly application.
- Embeds a custom `wgpu` render viewport for high-speed, 60 FPS interactive rendering of:
  - 2D/3D mode field distributions ($E_x, E_y, H_z$).
  - GDSII/OASIS layout geometry with interactive zoom and layer toggles.
  - S-parameter Bode plots, transmission spectra, and live Monte Carlo yield histograms.

---

### 2.8 Python Bridge (`diff-photonic-py`)

- **Tooling:** `pyo3` + `maturin`.
- **Language Policy Compliance:** Strictly a **thin wrapper** exposing Rust structures to Python:
  - Exposes `Circuit`, `Waveguide`, `RingResonator`, `ModeSolver`, and `QuantumBridge` classes.
  - S-parameters and fields converted directly to `numpy` arrays using `numpy` C-API zero-copy buffers.
  - Zero simulation or numerical logic in Python; Python only orchestrates batch runs, plots results, and executes reference validation against MEEP/SAX/Perceval.

---

## 3. Modular Cargo Workspace Architecture

The repository will be structured as a decoupled Cargo workspace with small, focused crates:

```text
crates/
├── diff_photonic_core/       # Fundamental types, Units, OpticalPort, ModalIndex, Error types
├── diff_photonic_math/       # faer linear algebra, Complex64, rustfft, Adjoint VJP traits
├── diff_photonic_solvers/    # Layer A: 2D Semi-Vectorial Mode Solver, FDTD (CPU + wgpu), EME
├── diff_photonic_models/     # Layer B: Compact models (waveguide, coupler, ring, MZI, phase shifter)
├── diff_photonic_circuit/    # Layer C: Schur complement S-matrix solver, SVEA baseband ODE solver
├── diff_photonic_layout/     # Layer D: GDSII/OASIS parser/writer, geo polygon ops, optical LVS
├── diff_photonic_electro_opt/# Layer E: Verilog-A electro-optic co-sim, plasma dispersion, thermal ODEs
├── diff_photonic_quantum/    # Layer F: Halmos-Stinespring U(2M) dilation, HOM dip, SNSPD/PNRD POVM
├── diff_photonic_service/    # Backend: axum + tokio simulation daemon, job queue, WebSocket streaming
├── diff_photonic_gui/        # Frontend: egui + eframe + wgpu interactive desktop & WASM visualizer
├── diff_photonic_cli/        # CLI: Headless batch simulator, test runner, netlist compiler
└── diff_photonic_pyo3/       # Python bridge: thin PyO3 bindings for user scripting
```

---

## 4. Verification & Testing Strategy

1. **`cargo test`**: Comprehensive unit and integration test suite across all crates.
2. **`proptest`**: Property-based testing for mathematical invariants:
   - Passivity: $\sigma_{\max}(\mathbf{S}) \le 1.0 + 10^{-12}$ under arbitrary random physical parameters.
   - Reciprocity: $\|\mathbf{S} - \mathbf{S}^T\|_\infty \le 10^{-14}$ for all non-magnetic components.
   - Bosonic Commutation: $\|\mathbf{U}\mathbf{U}^\dagger - \mathbf{I}_{2M}\|_\infty \le 10^{-14}$ for Stinespring dilation.
3. **`criterion`**: High-resolution microbenchmarking for:
   - S-matrix Schur complement solve time across 100-component optical mesh networks.
   - 2D mode solver sparse eigenvalue convergence time.
   - SVD passivity projection throughput.
4. **Golden-File Analytical Benchmarks (BM-1 through BM-9)**:
   - Validated within $< 1.0\%$ relative error against exact theoretical closed forms and cross-checked against MEEP/SAX/Perceval reference scripts.

---

## 5. Implementation Roadmap & Phased Gates

```mermaid
flowchart TD
    G0["Phase Gate 0: Stack & Trade-Off Approval"] --> M1["Milestone 1: Core Workspace & Linear Algebra (faer, Complex64)"]
    M1 --> M2["Milestone 2: S-Parameter Circuit Engine (Schur Complement, Adjoint VJP)"]
    M2 --> M3["Milestone 3: Canonical Compact Model Library & Touchstone IO"]
    M3 --> M4["Milestone 4: 2D Semi-Vectorial Mode Solver (Sparse Eigensolver)"]
    M4 --> M5["Milestone 5: Quantum Bridge (Stinespring U(2M), HOM Dip, POVM)"]
    M5 --> M6["Milestone 6: Layout & Optical LVS (GDSII, OASIS, geo)"]
    M6 --> M7["Milestone 7: axum Service, egui/wgpu GUI, PyO3 Bindings"]
    M7 --> G1["Final Acceptance & Benchmark Golden Verification"]
```

---

## 6. Decision Checkpoints Awaiting User Approval

Before committing to crate scaffolding and implementation, please review and confirm the following key design decisions:

1. **Numerics:** Confirm hybrid **`faer`** (dense/sparse S-parameters) + **`ndarray`** (multidimensional grid tensors) + **`rayon`** (wavelength/Monte Carlo parallelism).
2. **Sparse Solvers:** Confirm **pure Rust `faer-sparse`** as the default direct solver, with external SuiteSparse isolated behind an optional feature flag (`features = ["suitesparse"]`) to preserve zero-friction Windows compilation.
3. **GPU Compute:** Confirm **`wgpu`** as the universal portable default across Windows/Linux/macOS/WASM, with `cudarc` as an optional NVIDIA accelerator flag.
4. **Differentiability:** Confirm **Hand-Written Adjoint Sensitivities (Analytic Reverse-Mode VJP)** as the primary $O(1)$ memory gradient engine over heavy tracing libraries.
5. **Frontend / GUI:** Confirm **`egui` / `eframe` + `wgpu`** native/WASM visualizer.
6. **Cargo Workspace:** Confirm the multi-crate workspace division outlined in Section 3.

