# Photon-EDA: Unified Architecture & Documentation Index

**Entry Point:** `d:\reverse engineering data`  
**Unified CLI / Workbench Binary:** `photon_eda` (`crates/unified_shell`)  
**Project Manifest Format:** `photon_eda.toml` / `photon_eda.json` (`crates/photon_eda_project`)

---

## 1. System Architecture Map

Photon-EDA unifies the full workspace across Phases 0–9 through `photon_eda_project` manifests, `electro_photonic_bridge` co-simulation & research engines, `diff_photonic_service` REST APIs, `diff_photonic_pyo3` (`photon_eda` + JAX/PennyLane Python SDK), and `unified_shell` (`photon_eda` CLI + `photon_eda_gui` Win32 cockpit):

```
[photon_eda.toml] ──> [unified_shell (photon_eda / photon_eda_gui)]
                           ├── HdlSimPanel         ──> frontend / sim_core / scheduler / sva / uvm / ffi (DPI-C) / eda_solver (SMT)
                           ├── ElectroPhotonicBridge
                           │     ├── Logic4Val (DAC reg) ──> V (DAC) ──> phi (heater / cryo EO) ──> S-Matrix / Fock
                           │     ├── SNSPD detector probability ──> Logic4Val (HDL input) & CoSimTraceRecorder (VCD/CSV)
                           │     ├── ClosedLoopVerifier: VJP/Clements (4-16+ modes, JSON) -> SV pkg -> SVA -> GDS/DRC
                           │     ├── UnifiedSignoffEngine: QEC + CPO + Neuromorphic + UCIS Gates G1-G8
                           │     └── ResearchEngine (R1-R8): Cryo 4.2K + SMT + Curvilinear ILT + QEM/GBS + UVM + 3D-IC/NEGF + FFI DPI-C
                           ├── PhotonicPanel       ──> diff_photonic_* / photonic_qpu / pennylane_rust / diff_photonic_service
                           └── PhysicalLayoutPanel ──> diff_photonic_pdk / layout_sim (Thermal, IR-Drop, PEX, LVS, DRC, Microfluidic, SSTA)
```

---

## 2. Quick Start Commands

```bash
# Build unified workbench, desktop GUI, simulator CLI, and Python C-ABI libraries
cargo build --release -p unified_shell -p sim_cli -p diff_photonic_pyo3 -p pennylane_rust

# Run live elaborated RTL + Photonic + Thermal/DRC co-simulation project
.\target\release\photon_eda.exe run examples\photonic_qpu_with_cmos_driver\photon_eda.toml

# Run closed-loop adjoint VJP or N-mode Clements optimization -> SV/SVA -> GDS/DRC
.\target\release\photon_eda.exe verify examples\photonic_qpu_with_cmos_driver\photon_eda.toml
.\target\release\photon_eda.exe verify-qpu qft8 out_qft8

# Run Phase 6 Tapeout Signoff (G1-G8 + QEC + CPO + Neuromorphic), Research Suite (R1-R9) & Ultra Evidence Suite
.\target\release\photon_eda.exe signoff qft4 out_signoff
.\target\release\photon_eda.exe research all out_research.json
.\target\release\photon_eda.exe ultra work\ultra_evidence

# Launch native Windows unified desktop cockpit or embedded HTTP/1.1 REST API daemon
.\target\release\photon_eda_gui.exe examples\photonic_qpu_with_cmos_driver\photon_eda.toml
.\target\release\photon_eda.exe serve 127.0.0.1:8080

# Run cross-domain integration tests & Python/JAX autodiff tests
cargo test -p photon_eda_project -p electro_photonic_bridge -p unified_shell -p diff_photonic_pyo3 -p uvm -p ffi -p diff_photonic_service
.\.venv\Scripts\pytest.exe tests\test_unified_python_bridge.py -v
```

---

## 3. Documentation Directory

### A. Unified Platform & Integration
- [`docs/ULTRA_SIMULATOR_PROCEDURAL_AND_EVIDENCE.md`](ULTRA_SIMULATOR_PROCEDURAL_AND_EVIDENCE.md) — **Master Ultra Procedural Execution, PDES/SoA Efficiency & Cryptographic Evidence Ledger (`ultra_sim` / `photon_eda ultra` / `vsim`)**
- [`UNIFIED_INTEGRATION_PLAN.md`](../UNIFIED_INTEGRATION_PLAN.md) — Architectural gap analysis & phased unification roadmap
- [`examples/photonic_qpu_with_cmos_driver/photon_eda.toml`](../examples/photonic_qpu_with_cmos_driver/photon_eda.toml) — Canonical multi-domain project manifest

### B. Island 1: Pure Rust HDL Simulator (QuestaSim Recreation)
- [`README.md`](../README.md) — QuestaSim CLI & GUI workbench overview
- [`RUST_SIMULATOR_FEASIBILITY_AND_ARCHITECTURE.md`](../RUST_SIMULATOR_FEASIBILITY_AND_ARCHITECTURE.md) — 17-region DES kernel, SIMD 4-state logic, SVA, UVM, DPI-C specs
- [`DEVELOPER_HANDOFF_PLAN.md`](../DEVELOPER_HANDOFF_PLAN.md) — Phased simulator roadmap

### C. Island 2: Photonic Quantum Computing & Differentiable Photonic EDA
- [`design_draft.md`](../design_draft.md) — 15-phase Photonic QPU specification (`crates/photonic_qpu`)
- [`DEVELOPER-HANDOFF.md`](../DEVELOPER-HANDOFF.md) — Differentiable Photonic EDA handoff (`crates/diff_photonic_*`)
- [`docs/photonic_simulator_architecture.md`](photonic_simulator_architecture.md) — Layers A–F photonic EDA specification
- [`docs/RUST_PHOTONIC_EDA_STACK_PROPOSAL.md`](RUST_PHOTONIC_EDA_STACK_PROPOSAL.md) — Rust photonic crate stack architecture

### D. Island 3: Pre-Silicon VLSI Validation & Physical Multiphysics
- Guides `01`–`07`: Data extraction, replay, RTL-to-OASIS, pre-Si signoff, GLS/SDF, formal/LEC, CDC/lint
- Guides `08`–`18`: KLayout multiphysics reconstruction, PEX, LVS, OPC, 3D-IC, GAAFET, BSPDN, CFET, cryo-CMOS
