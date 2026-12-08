# 2026-11-20 Drift Detection Report

**Scope:** Comparison of active design specifications (`docs/photonic_simulator_architecture.md`, `docs/RUST_PHOTONIC_EDA_STACK_PROPOSAL.md`, `design_draft.md`, `concepts_brief.md`) against current codebase implementations (`src/diff_photonic_eda/`, `crates/photonic_qpu/`, `crates/layout_sim/`, `crates/diff_photonic_core/`).

---

## docs/photonic_simulator_architecture.md

* **Language Divergence (Python PoC vs Rust Spec)**: The document specifies mathematical architectures for Layers A–F. While fully validated in Python/JAX (`src/diff_photonic_eda/`), the production Rust workspace has only implemented Layer F (`crates/photonic_qpu/`) and partial Layer D/E thermal/litho (`crates/layout_sim/`). Layers A, B, and C remain to be migrated to pure Rust under the strict language policy.
* **Missing Pure-Rust Mode Solver (Layer A)**: The 2D semi-vectorial mode solver with Fallahkhair interface boundary weighting exists in `src/diff_photonic_eda/solvers/mode_solver_2d.py`, but has not yet been ported to `crates/diff_photonic_solvers/` in Rust.
* **Missing Pure-Rust Circuit Schur Solver (Layer C)**: The differentiable Schur complement reduction solver ($S_{\text{ext}} = S_{ee} + S_{ei}(C - S_{ii})^{-1}S_{ie}$) is implemented in Python JAX (`src/diff_photonic_eda/circuit/s_matrix.py`), but the `faer`-based native Rust implementation in `crates/diff_photonic_circuit/` is not yet scaffolded.
* **Missing OASIS SEMI P39 Decompressor (Layer D)**: GDSII reading and writing is implemented in both Python (`tiny_gds.py`) and Rust (`crates/layout_sim/src/io/gdsii.rs` and `crates/photonic_qpu/src/gds.rs`), but OASIS CBLOCK zlib decompression is absent from the Rust codebase.
* **Missing Touchstone v2 Parser (Layer B)**: Touchstone parsing is implemented in Python (`src/diff_photonic_eda/models/touchstone.py`), but no native Rust parser exists in `crates/`.

---

## docs/RUST_PHOTONIC_EDA_STACK_PROPOSAL.md

* **Missing Workspace Crates**: The proposal mandates 12 modular crates under `crates/`. Currently only `crates/diff_photonic_core`, `crates/photonic_qpu`, and `crates/layout_sim` exist on disk. The following 9 crates are absent:
  * `crates/diff_photonic_math`
  * `crates/diff_photonic_solvers`
  * `crates/diff_photonic_models`
  * `crates/diff_photonic_circuit`
  * `crates/diff_photonic_layout`
  * `crates/diff_photonic_electro_opt`
  * `crates/diff_photonic_service`
  * `crates/diff_photonic_gui`
  * `crates/diff_photonic_pyo3`
* **Numerics Dependency Drift**: `Cargo.toml` in workspace root does not yet declare `faer`, `rustfft`, `geo`, or `wgpu` as workspace dependencies.
* **Empty `diff_photonic_core` Crate**: Directory `crates/diff_photonic_core/` exists but contains no `Cargo.toml` or `src/lib.rs`.

---

## design_draft.md & concepts_brief.md

* **Exqalibur / SLOS Permanent Backend**: The design brief mentions evaluating matrix permanents via external `exqalibur`/`SLOS` C++ libraries for Quandela Cloud parity. The current Rust implementation in `crates/photonic_qpu/src/matrix.rs` uses a custom recursive Ryser/Glynn algorithm in pure Rust without external library binding.
* **Dynamic PDK Foundries**: The GDS generation in `photonic_chip_layout.py` and `crates/photonic_qpu/src/gds.rs` uses hardcoded layer numbers (Layers 1, 2, 3, 4, 5) rather than dynamic PDK mapping files (e.g. AIM Photonics vs IMEC layer maps).
