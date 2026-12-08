# Rust Photonics Simulator

This workspace contains photonic and quantum simulation code, a larger HDL/EDA stack, Python bindings, and several desktop workbenches. The photonic code evaluates complex scattering matrices, connects components into circuits, solves a limited 2D TE mode problem, and provides electro-optic, quantum, layout, and service APIs.

**Read this first:** a successful build or test does not prove physical accuracy. This is not a verified replacement for Siemens QuestaSim, an IEEE-complete simulator, or a foundry signoff tool. Some CLI tools and UI views are demonstrations or placeholders.

## Requirements

Observed during this review:

- Windows with Rust/Cargo `1.100.0` and the `stable-x86_64-pc-windows-gnu` toolchain.
- A linker/toolchain compatible with that Rust GNU target. The exact minimum supported Rust version is **NOT VERIFIED**.
- An x86-64 CPU supporting the selected native instructions. `.cargo/config.toml` enables AVX2, FMA, BMI1, and BMI2.
- Python 3.10 or newer for the Python package. The existing virtual environment used Python 3.12.12.
- Python dependencies declared in `pyproject.toml`: NumPy, SciPy, and JAX. PennyLane is optional; pytest is needed for Python tests.
- Native Windows and Bevy/egui applications require a suitable Windows desktop and graphics environment. Interactive GPU behavior is **NOT VERIFIED** by this review.

Additional scripts reference QuestaSim, Icarus, Cocotb, Yosys, OpenLane/sky130A, KLayout, Perceval, Visual Studio Build Tools, and `vswhere`. These are not all declared in `pyproject.toml`; their installation and compatibility are **NOT VERIFIED**.

## Installation

From the existing checkout, open PowerShell in the repository root:

```powershell
cd 'D:\reverse engineering data'
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup override set stable-x86_64-pc-windows-gnu
cargo build --workspace
```

For Python development, use the existing `.venv` when available, or create one and install the package:

```powershell
python -m venv .venv
& '.\.venv\Scripts\python.exe' -m pip install -e .
& '.\.venv\Scripts\python.exe' -m pip install pytest
```

Package installation can download dependencies and was **not** performed during this review.

## Build and test

Use these exact commands from the repository root:

```powershell
cargo build --workspace
cargo test --workspace --no-fail-fast
& '.\.venv\Scripts\python.exe' -m pytest
```

Observed results:

| Command | Result |
|---|---|
| `cargo build --workspace` | Succeeded with dead-code and unused-dependency warnings |
| `cargo test --workspace --no-fail-fast` | **288 passed, 1 failed, 0 ignored** |
| `& '.\.venv\Scripts\python.exe' -m pytest` | **47 passed** in 74.02 seconds |

The failing Rust test is `diff_photonic_service::test_live_tcp_http_request`. It performs one TCP read and expects the complete HTTP response. A diagnostic request showed that the first read contained only `HTTP/1.1 200 OK`; reading the remaining bytes returned valid JSON with `"status": "healthy"`. The server responded correctly in this probe, but the test is unreliable. The test was **not fixed**.

## Run a local calculation

The service binary supports in-memory route dispatch. The following command does not start a listener or make a network request:

```powershell
& '.\target\debug\diff_photonic_service.exe' --route /api/v1/quantum/hom --body '{\"split_ratio\":0.5,\"coherence_time_seconds\":1e-12,\"distinguishability\":0,\"num_delay_points\":3,\"max_delay_seconds\":5e-12}'
```

Inputs:

- 50:50 splitter (`split_ratio = 0.5`)
- 1 ps coherence time
- Indistinguishable photons
- Three delays from -5 ps to +5 ps

Actual output from this command:

```json
{
  "delays_seconds": [
    -5e-12,
    0.0,
    5e-12
  ],
  "coincidence_probabilities": [
    0.4999981366734142,
    0.0,
    0.4999981366734142
  ],
  "hom_visibility": 1.0,
  "p_min": 0.0,
  "p_max": 0.5000000000000002
}
```

This demonstrates execution of the implemented HOM formula. It is not independent validation of the model.

To start the HTTP service instead, run:

```powershell
cargo run -p diff_photonic_service --bin diff_photonic_service
```

The source binds `127.0.0.1:8080` by default and runs indefinitely. `HOST` and `PORT` select another address. Starting a listener was not part of the example above.

## Other entry points

These commands come from the manifests and entry-point source; their interactive behavior was not exercised during this review:

```powershell
cargo run -p sim_gui
cargo run -p photon_eda_3d
cargo run -p unified_shell --bin photon_eda_gui
cargo run -p unified_shell --bin photon_eda -- --help
```

`photon_eda` also provides `run`, `verify`, `verify-qpu`, `signoff`, `research`, `ultra`, `serve`, `gui`, `dashboard`, and `shell` subcommands. Several can write files or run for a long time. Inspect the selected command and output path before running it.

## Folder map

- `crates/diff_photonic_core` — complex values, dense matrices, S-matrices, and physical constants.
- `crates/diff_photonic_models` — waveguide, coupler, ring, MZI, phase-shifter, and Touchstone models.
- `crates/diff_photonic_circuit` — netlists, Schur reduction, adjoint sensitivities, and cavity time stepping.
- `crates/diff_photonic_solvers` — finite-difference fundamental-TE mode solver.
- `crates/diff_photonic_quantum` — HOM, detectors, Clements meshes, boson sampling, Gaussian states, and Wigner functions.
- `crates/diff_photonic_electro_opt` — carrier, thermal, electro-optic, crosstalk, and PID models.
- `crates/diff_photonic_service` — HTTP parser/server, JSON schemas, and calculation routes.
- `crates/diff_photonic_gui` — software framebuffer renderers and a small workbench.
- `crates/photon_eda_3d` — Bevy/egui 2D/3D workbench and background workers.
- `crates/diff_photonic_layout`, `diff_photonic_pdk`, `layout_sim` — layout extraction, GDS/OASIS, PDK, DRC/LVS, and physical models.
- `crates/photonic_qpu`, `diff_photonic_qec`, `diff_photonic_cpo`, `photonic_neuromorphic` — additional quantum and device models.
- `crates/pennylane_rust`, `diff_photonic_pyo3` — native C ABI libraries. Despite its name, `diff_photonic_pyo3` does not use PyO3.
- `crates/sim_core`, `scheduler`, `frontend`, `sva`, `uvm`, `coverage`, `ffi`, `eda_solver`, `ultra_sim` — HDL parsing, execution, assertions, coverage, FFI, and constraint solving.
- `crates/sim_cli`, `sim_gui`, `unified_shell`, `electro_photonic_bridge`, `photon_eda_project` — command-line tools, desktop shells, manifests, and cross-domain orchestration.
- `src/diff_photonic_eda` — Python/JAX photonic reference package.
- `python` — native and HTTP Python clients and PennyLane bridge code.
- `tests`, crate-local `tests`, `benches` — integration tests and benchmarks.
- `examples`, `templates`, `scripts`, `include`, `lib` — example designs, verification collateral, scripts, and ABI/library files.
- `dist`, `work` — packaged executables and generated simulation artifacts, not clean source-only content.

## Features and tested status

| Feature | Status observed |
|---|---|
| Complex arithmetic and dense matrix solve | Implemented; exercised indirectly by passing circuit tests |
| Coupler, ring, MZI, and thermo-optic models | Implemented; five compact-model tests passed; important limitations remain |
| Circuit Schur reduction | Implemented; single-device, cascade, and MZI tests passed |
| Adjoint VJP | Partial; one waveguide-length gradient matched finite difference |
| Cavity time stepping | Partial; qualitative test passed; code is fixed-step RK4, not adaptive RK45 |
| Fundamental-TE mode solver | Partial; selected test passed; convergence and independent accuracy are unverified |
| HOM, SNSPD, and PNRD | Implemented; selected analytical tests passed |
| Unitary dilation and boson sampling | Partial; selected tests passed; general/non-diagonal cases remain problematic |
| Gaussian states, hafnians, and SFWM | Partial; selected tests passed; broader validity is unverified |
| Electro-optic and thermal models | Partial; six tests passed; transient MZI reuses one steady temperature |
| REST calculations | Partial; 10 of 11 service tests passed; live TCP test is brittle |
| Small and 3D GUIs | Partial; renderer/state tests passed; full interactive behavior is not verified |
| Layout, GDS, PDK DRC, and LVS | Partial; selected tests passed; no foundry-signoff equivalence is established |
| HDL/UVM/SVA/FFI stack | Partial; many tests passed; substantial language and semantic gaps remain |
| Python/JAX models | 47 tests passed; full Rust/Python parity is not established |

## Known problems and limitations

- The complete Rust test suite does not currently pass because of the single-read TCP test.
- The mode solver uses a hardcoded spectral target near `n_eff = 2.445`. Its service and C ABI ignore requested `nx`/`ny` values. It returns no residual or convergence proof.
- `MziModel::loss_db_per_cm` is unused. `AllPassRingModel` has a phase-sign error in its analytical Jacobian, and its radius derivative omits attenuation dependence.
- General unitary dilation uses only diagonal entries above 2×2, so non-diagonal loss defects are not handled exactly.
- Gaussian physicality checks are incomplete, mixed threshold-click patterns are not generally evaluated, and displaced-state GBS is not implemented by the reviewed path.
- `ClementsMesh::to_circuit_netlist` creates an incomplete, disconnected circuit description.
- `ElectroOpticMziModulator::simulate_transient` evaluates arm-2 temperature once at one second and reuses it for every time sample.
- The `photonic_qpu` CZ/CNOT gates do not implement the required logical `|11>` nonlinear phase. Its GDS writer uses IEEE-754 bytes for UNITS rather than standard GDSII real encoding.
- Some CLI programs are placeholders: `wlf2vcd` writes a fixed waveform, `vcd2wlf` writes only a magic string, and `interconnect` ignores the design file and does not write the advertised CSV. `vopt`, `xrun`, and `xsim` print claims not established by their processing.
- `vcover report` and `vcover signoff` can substitute hardcoded databases when input loading fails. Do not treat those reports as measured coverage.
- GUI tabs are not all live general-purpose simulators. Some values are fixed demonstrations, fallbacks, self-consistency checks, or heuristic analog traces. No visual/GPU verification was performed.
- The HTML `gui/index.html` generates local demonstration values and has no simulator connection.
- The C ABI cannot validate caller buffer capacities or pointer lifetimes. Actual PyO3 integration is absent.
- Native CPU flags reduce binary portability. GNU/MSVC setup differs between local configuration, setup scripts, and CI.
- The custom UCDB representation and external Accellera UCIS interoperability are **NOT VERIFIED**.
- Generated GDS/VCD/UCDB files and prebuilt executables were not independently validated.

## Validation plan

Expected values below come from analytical identities or standard physical models, not from this simulator's output. Tolerances are starting points and should be adjusted for discretization and reference accuracy.

| Test | Inputs | Expected | Allowed error |
|---|---|---|---|
| Lossless 50:50 coupler | `length = coupling_length / 2`, zero loss | Through and cross powers are each 0.5; matrix is unitary | Power and unitarity max error ≤ 1e-10 |
| Waveguide attenuation | Length `L` cm and loss `a` dB/cm | `P_out/P_in = 10^(-aL/10)`; phase `-2π n_eff L/λ` | Relative power error ≤ 1e-8; phase error ≤ 1e-8 rad |
| Ring FSR | `R = 10 µm`, `n_g = 4.18`, `λ = 1550 nm` | `Δλ ≈ λ²/(n_g 2πR) ≈ 9.147 nm` | ≤ 1% after approximation checks |
| Unbalanced MZI FSR | `ΔL = 50 µm`, `n_g = 4.18`, `λ = 1550 nm` | `Δλ ≈ λ²/(n_g ΔL) ≈ 11.495 nm` | ≤ 1% |
| MZI loss | Two equal 1 cm arms, `a = 1.5 dB/cm`, balanced phase | Power includes `10^(-aL/10)` attenuation | Relative power error ≤ 1e-8 |
| Thermo-optic phase | Heater power `P = Pπ` | `Δφ = π` | Absolute error ≤ 1e-10 rad |
| Ring phase Jacobian | Non-resonant lossless ring; central finite difference | `dt/dφ = i z (1-τ²)/(1-τz)²`, `z = ae^(-iφ)` | Relative error ≤ 1e-5 |
| Ideal HOM | Balanced unitary splitter, indistinguishable single photons | Zero-delay coincidence 0; large-delay coincidence 0.5; visibility 1 | Absolute probability error ≤ 1e-10 |
| Passive dilation | Contractive matrices, including non-diagonal defects larger than 2×2 | `UU† = I` | Maximum matrix error ≤ 1e-10 |
| Mode-solver convergence | Silicon strip at 1550 nm; refine grid and margins | Stable effective index between cladding and core; then compare an independent solver | Grid-to-grid change ≤ 0.5% after convergence; external error NOT VERIFIED |
| GBS mixed click pattern | Two-mode squeezed vacuum; `[click, no-click]` and `[no-click, click]` | Joint probabilities match an independent Gaussian-state reference | Absolute error ≤ 1e-6 |

## What to test first

First make the service TCP test read the complete HTTP response and parse `Content-Length`, then run:

```powershell
cargo test -p diff_photonic_service --test test_service
cargo test --workspace --no-fail-fast
```

After that, prioritize independent physics checks for the ring Jacobian, MZI loss, general unitary dilation, mixed GBS click patterns, and mode-solver convergence. Do not use the simulator's own hardcoded target as its only reference.

## Review completeness

All assigned text source/configuration files were reviewed in this analysis. Prebuilt executables, DLLs, GDS/VCD/UCDB outputs, generated `work/` artifacts, and third-party dependency contents were not independently verified. Any file that could not be read is listed explicitly in `PROJECT_ANALYSIS.md`.
