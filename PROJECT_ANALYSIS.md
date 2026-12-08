# Project Analysis

## Scope and evidence

The root `Cargo.toml` declares a 32-member Cargo workspace. The code review concentrated on all manifests and crate module maps, the primary photonic calculation modules, service handlers and routing, selected UI calculation paths, and photonic tests. The repository also contains 375 Rust source files under `crates`; I did not inspect every file line by line. Unreviewed source and configuration contents are **NOT VERIFIED**. Existing README and design/review documents were not used as proof of behavior.

Commands executed:

- `cargo build` — exited successfully; dev profile finished in 3m 56s.
- `cargo test` — exited with status 1 after 65 tests passed and 1 failed in the targets that ran. The failing test was `crates/diff_photonic_service/tests/test_service.rs::test_live_tcp_http_request`; 10 other tests in that integration target passed. Cargo stopped at this crate, so later workspace tests did not run.
- `cargo run -p diff_photonic_service --bin diff_photonic_service -- --route /api/v1/quantum/hom --body '{"split_ratio":0.5,"coherence_time_seconds":1e-12,"distinguishability":0,"num_delay_points":3,"max_delay_seconds":5e-12}'` — completed and returned an HOM JSON response. `--route` uses the in-memory dispatcher in `main.rs`; this was not a live TCP request.

Build warnings included dead code in `frontend::procedural::parse_file_modules`; `photon_eda_3d` dead code for `GdsStats::{truncated,dropped_shapes}`, `DiagnosticSeverity::Info`, `TransformTool::label`, selected `PhysicalFieldReport` fields, `UvmCrvReport::seed`, `EdaState::{from_cli_options,recompute_te_mode}`, `LayerConfig::layer_id`, UI helpers `section_header`, `well_frame`, `metric_bar`, `WorkerResponse::{Mode2DReady.wavelength_nm,ClosedLoopReady.converged}`, and `WorkerBridge::is_busy`. Cargo also warned about dependencies not referenced by source: `coverage→scheduler`, `diff_photonic_core→serde_json`, `diff_photonic_layout→diff_photonic_models`, `eda_solver→sim_core`, `photonic_neuromorphic→serde,serde_json`, `sva→scheduler`, and `uvm→scheduler`. The workspace-level Rust lints include a warning for undocumented unsafe blocks; the executed build did not report an unsafe-block warning in the captured output.

## Folders and important files

At the root, `Cargo.toml` defines the workspace, `Cargo.lock` pins dependency resolution, `.cargo/config.toml` selects native CPU flags, and `rust-toolchain.toml` selects the Windows GNU stable toolchain. `crates/` contains all 32 workspace members. `tests/` and crate-local `tests/` contain Rust integration tests; `benches/` and crate-local `benches/` contain benchmark targets; `examples/` and crate-local `examples/` contain sample code. Other root folders include Python bindings/wrappers, HDL, docs, scripts, external simulator distribution and run artifacts. `target/`, `.git/`, and third-party source archives were excluded from review inventory.

| Crate / folder | Role visible in source and manifest |
|---|---|
| `diff_photonic_core` | Complex scalar, dense matrix, optical port and S-matrix primitives |
| `diff_photonic_models` | Waveguide, coupler, MZI, ring, phase shifters, Touchstone reader/writer |
| `diff_photonic_circuit` | Netlist, internal connection reduction, adjoint VJP, cavity time-domain path |
| `diff_photonic_solvers` | 2D semi-vectorial finite-difference fundamental TE mode calculation |
| `diff_photonic_quantum` | HOM, detector models, unitary dilation, boson sampling, Gaussian mechanics, hafnian, sources and Wigner calculations |
| `diff_photonic_electro_opt` | Free-carrier, thermal and electro-optic modulator models |
| `diff_photonic_layout` | Optical layout extraction and layout-versus-schematic checks |
| `diff_photonic_pdk` | PDK descriptions, GDSII emission, DRC/LVS and QPU mesh layout |
| `diff_photonic_service` | Request schemas, HTTP parser/server, route dispatcher and calculation handlers |
| `diff_photonic_gui` | Pixel-buffer renderers for spectrum, mode, JSA, Wigner and HOM views |
| `photon_eda_3d` | Bevy/egui desktop workbench, worker bridge, UI panels and 3D scenes |
| `photonic_qpu` | Broad photonic QPU, circuits, states, hardware and quantum algorithm modules |
| `photonic_neuromorphic` | Photonic MVM, activation, PCM and training modules |
| `diff_photonic_qec` | GKP, RHG, decoder and distillation modules |
| `diff_photonic_cpo` | CPO UCIe PHY, DWDM link and thermal cross-talk models |
| `pennylane_rust` | State-vector and photonic bridge library with C ABI |
| `sim_core`, `scheduler`, `sva`, `uvm`, `ffi`, `eda_solver`, `frontend`, `coverage`, `sim_cli`, `sim_gui`, `layout_sim`, `ultra_sim` | HDL simulator, scheduling, assertion, UVM, FFI, parser, coverage, command-line and physical layout functionality |
| `electro_photonic_bridge` | Cross-domain link among digital state, electro-optics, photonics and physical layout |
| `photon_eda_project` | Project manifest parsing and session configuration |
| `unified_shell` | Desktop shell, CLI binaries, panels and cross-domain workbench |
| Root `python`, `src`, `gui`, `include`, `lib`, `scripts`, `templates`, `docs`, `dist`, `work` | Python/HDL integration, support headers/libraries, scripts, documents, simulator distribution and generated run artifacts; not all folders belong to the Cargo workspace |

## Data flow

1. A caller supplies optical component parameters and wavelength. Service requests use JSON schemas in `diff_photonic_service::schemas`; Rust callers can construct model structs directly.
2. `CompactModel::evaluate_s` returns an `SMatrix`. The model implementations form complex transmission/reflection coefficients, typically in SI units (meters, seconds, watts) with loss often supplied in dB/cm or dB.
3. `CircuitNetlist` records component ports, connections and external ports. `CompiledCircuit::compile` indexes ports and forms a connection permutation matrix. `CompiledCircuit::solve` constructs the block-diagonal component S-matrix, partitions external/internal ports, solves `(C-S_II)X=S_IE`, and returns `S_EE + S_EI X`.
4. Optional paths apply Jacobians and an adjoint VJP, solve a transverse mode, calculate quantum statistics, evaluate an electro-optic waveform, or translate layout/PDK data.
5. The REST handlers serialize computed values. In the 3D app, UI actions queue `WorkerRequest`s; `worker_pump_system` runs and applies results. The simpler `diff_photonic_gui` workbench renders calculated or hard-coded demonstration cases into pixel buffers.

## Feature evidence

| Feature | Source file and function | Status | Tested? | Evidence |
|---|---|---|---|---|
| Complex arithmetic and dense matrix solve | `diff_photonic_core/src/complex.rs` arithmetic methods; `matrix.rs::solve` | Implemented | Partially: used by circuit and quantum tests | Direct source; `test_circuit_core` and `test_quantum_bridge` passed before workspace stop |
| Compact waveguide S-matrix | `diff_photonic_models/src/waveguide.rs::evaluate_s` | Implemented | Indirectly | Formula `exp(-αL/2) exp(-iβL)`; circuit cascades passed |
| Directional coupler | `diff_photonic_models/src/coupler.rs::evaluate_s` | Implemented | Yes | 50:50 power, phase and unitarity test passed |
| Ring and MZI compact models | `ring.rs::evaluate_s`; `mzi.rs::evaluate_s` | Implemented | Yes | FSR and transmission tests passed |
| Thermo-optic and carrier phase shifts | `phase_shifter.rs::evaluate_s` | Implemented | Yes for thermo-optic and carrier clamping | `test_bm5_thermo_optic_phase_shifter`; electro-optic model tests passed |
| Touchstone RI/MA/DB conversion | `touchstone.rs::parse`, `to_string` | Partial | Yes for tested RI round trip | Code handles basic data lines; multi-line rows are skipped instead of accumulated, so stated full format support is not verified |
| Circuit scattering and Schur reduction | `diff_photonic_circuit/src/schur.rs::compile`, `solve` | Implemented | Yes | Single device, cascade and MZI tests passed |
| Adjoint VJP | `diff_photonic_circuit/src/adjoint.rs::backward_vjp` | Implemented | Yes for one length gradient | Test compared with central finite difference at 1 nm perturbation |
| Cavity transient | `diff_photonic_circuit/src/time_domain.rs::OpticalCavityODE::simulate` | Partial | Yes for qualitative pulse-up/decay | It executes RK4 at fixed `dt`; RK45/adaptive documentation does not match code |
| 2D mode solver | `diff_photonic_solvers/src/mode_solver.rs::solve_fundamental_te` | Partial | Yes, selected test and service endpoint passed | Fundamental TE only; finite grid and iterative tolerances are not independently benchmarked here |
| HOM interference | `diff_photonic_quantum/src/hom.rs::simulate_dip` | Implemented | Yes | Ideal balanced splitter test passed; service endpoint passed |
| SNSPD/PNRD detector probabilities | `diff_photonic_quantum/src/detector.rs` | Implemented | Yes for formulas and PNRD completeness | Tests passed; no timing-jitter convolution is visible in the shown click formula |
| Lossy unitary dilation | `diff_photonic_quantum/src/dilation.rs::from_s_matrix` | Partial | Yes for a 2x2 case | For dimensions above two, `matrix_sqrt_hermitian` uses a diagonal approximation, so general non-diagonal defects are not verified |
| Boson sampling | `diff_photonic_quantum/src/boson_sampling.rs::transition_probability` | Partial | Yes, selected distribution test | The code interpolates indistinguishable and distinguishable probabilities linearly using a scalar; applicability to general partial distinguishability is not verified |
| Gaussian states and GBS | `gaussian.rs`; `hafnian.rs::GaussianBosonSampler::probability` | Partial | Yes, Gaussian suite passed | Formula in implementation uses absolute real hafnian divided by determinant/factorial factors; independent probability agreement is NOT VERIFIED |
| SFWM ring JSA | `diff_photonic_quantum/src/sources.rs::SfwmRingSource::compute_jsa` | Partial | Yes, selected source test | Numeric output tested against code-defined constraints; physical calibration is NOT VERIFIED |
| Electro-optic transient | `diff_photonic_electro_opt/src/co_sim.rs::simulate_transient` | Partial | Yes | Tests passed; thermal temperature is evaluated as a steady-state response at 1 second, not evolved with the provided time vector |
| 3D UI calculation hookup | `photon_eda_3d/src/app_state.rs::queue_mode_2d`, worker request handling; `worker.rs::worker_pump_system` | Implemented connection | Indirectly | Source dispatches solver work and applies results; no GUI automation/visual verification was done |
| Small photonic GUI calculations | `diff_photonic_gui/src/workbench.rs::render_frame` | Partial | Renderer tested | Spectrum uses direct MZI helper; mode view calls mode solver; HOM view uses a fixed 50:50 matrix. UI tests check pixel rendering, not result accuracy |
| REST calculations | `diff_photonic_service/src/server.rs::dispatch`; `handlers.rs` route handlers | Partial | 10/11 service tests passed | In-memory endpoints include circuit, sweep, mode, HOM and quantum routes; live TCP health response assertion failed |
| Hard-coded research endpoint | `diff_photonic_service/src/handlers.rs::handle_photon_eda_research` | Implemented call, result not validated | No run observed | It calls `ResearchEngine::run_all_research_tracks`; the endpoint is not itself a hard-coded response |

## Physics models: equations, units, assumptions, limits

**Waveguide propagation.** The source uses `β=2πn_eff/λ`, converts loss from dB/cm to an amplitude attenuation coefficient as `α = loss_dB_per_cm × 100/(10 log10(e))`, and computes `t = exp(-αL/2) exp(-iβL)`. `L` and `λ` are meters, `α` is m⁻¹, `β` is rad/m. The power ratio implied by this convention is `exp(-αL)`. Assumptions: scalar effective index, uniform propagation and wavelength-independent loss; dispersion is first-order in wavelength around `λ0`, and thermal change is `dn/dT × ΔT`. No reflection or mode conversion is modeled by this two-port ideal waveguide.

**Directional coupler.** It uses `θ=πL/(2L_c)`, through amplitude `cos θ`, cross amplitude `-i sin θ`, and multiplies both by `10^(-loss_dB/20)`. `L` and `L_c` are meters; loss is dB. It assumes a symmetric, reciprocal, uniform coupler with a fixed coupling length. Wavelength dependence is not represented by the implementation.

**MZI.** The model uses `β=2πn_eff/λ`, path phases `φ1=βL_base` and `φ2=β(L_base+ΔL)`, then a common phase times sine/cosine of half the phase difference. FSR is approximated by `λ0²/(n_g ΔL)`. Length and wavelength are meters, index is dimensionless, and phase is radians. It assumes ideal balanced couplers; the compact model has no separate arm loss or heater parameter.

**All-pass ring.** Round-trip length `L_rt=2πR`; amplitude transmission `a=exp(-αL_rt/2)`; self-coupling amplitude `τ=sqrt(1-k²)`; `t=(τ-a exp(-iφ))/(1-τa exp(-iφ))`, with `φ=βL_rt`. FSR uses `λ0²/(n_g L_rt)`. Radius is meters, power coupling is dimensionless, loss is dB/cm. This is a single-mode scalar all-pass model; fabrication, backscattering, higher-order modes, and thermal dynamics are not represented.

**Thermo-optic phase shifter.** The code uses `Δφ=πP/Pπ`; transmission amplitude is `10^(-IL_dB/20) exp(-iΔφ)`. `P` and `Pπ` are watts, insertion loss is dB, phase is radians. The linear `P→phase` rule is an assumed calibration and does not solve heat flow.

**Carrier dispersion.** At 1550 nm, the implementation uses empirical changes `Δn=-8.8e-22 ΔNe - 8.5e-18 ΔNh^0.8` and `Δα=8.5e-18 ΔNe+6.0e-18 ΔNh`, with concentrations in cm⁻³; `Δα` is cm⁻¹ then converted to m⁻¹. Transfer is `exp(-Δα L/2) exp(-i(2πΔn/λ)L)`. Inputs are clamped to nonnegative carrier density. It is a model of incremental effects, not a full PN junction/device solve, and the implementation labels its coefficient use at 1550 nm.

**2D TE mode solver.** It builds a scalar finite-difference transverse operator from the refractive-index-squared grid and estimates `β²` by a Rayleigh quotient; `n_eff=β/k0`, `k0=2π/λ`. It uses SI geometry and wavelength, dimensionless refractive indices, a 12 nm default grid, and `n_sub` below the core. Group index is a centered finite difference: `n_g=n_eff-λ dn_eff/dλ`. The return path is explicitly fundamental TE; no TM solve API is exposed. Limits include finite box/margins, mesh error, fixed shift target, capped iterations, ignored BiCGSTAB convergence status and no returned residual/error estimate.

**HOM.** The code computes `P∞=|U00 U11|²+|U01 U10|²`, interference cross term `2 Re(U00 U11 (U01 U10)*)`, and attenuates the interference with `exp(-½(delay/τ)^2)(1-distinguishability)`. Delay and coherence time are ps internally; probabilities and distinguishability are dimensionless. Ideal 50:50 balanced beam splitter and indistinguishable photons give the standard zero-delay dip. Assumptions include a Gaussian temporal overlap and scalar distinguishability; arbitrary wavepacket shapes are not modeled.

**SNSPD and PNRD.** SNSPD click probability is `1-(1-η)^n(1-p_dark)`. PNRD implements the binomial transition `C(n,m)η^m(1-η)^(n-m)`. Efficiency and dark-count probability are unitless; timing jitter is stored in ps but is not used in the displayed click-probability method. The tests verify PNRD completeness for selected photon counts.

**Loss dilation.** For passive `S`, the source constructs `U=[[S,D1],[D2,-Sᴴ]]`, where `D1=sqrt(I-SSᴴ)` and `D2=sqrt(I-SᴴS)`. It rejects norm above `1+1e-6` and applies a global singular-value scaling if `S` is slightly non-passive. `S` is dimensionless. The square root implementation is exact only for 1x1 and 2x2 branches; for larger matrices it takes square roots of diagonal entries only. Therefore exact commutator/unitarity preservation above two modes is NOT VERIFIED.

**Gaussian boson sampling.** `GaussianState` stores quadrature means/covariance with vacuum initialized at `V=0.5I`, applies symplectic transforms, and models loss as `V'=ηV+(1-η)I/2`. The probability path forms `Q=V+I/2`, transforms to ladder basis and builds a repeated-index matrix for a hafnian. The code returns `abs(Re(Haf)/[sqrt(det Q)∏n_k!])`. Its own comments state this equation; this review did not independently validate it. The commonly used GBS expression involves the squared modulus of a hafnian with normalization, so this implementation must be checked against a primary reference and independently computed small states before treating values as physical. Exact recursive hafnians scale super-exponentially in photon count.

**Electro-optic MZI and thermal networks.** `co_sim.rs` combines a PN junction response and a thermo-optic arm with ideal 50:50 recombination. The optical output amplitudes are `0.5(t1−t2)` and `0.5(t1+t2)` times insertion loss. Thermal network modules use K/W, J/K, seconds, watts, kelvin and RK4; crosstalk uses `Kij=K0 exp(-d/L_decay)` and phase `Δφ=(2π/λ)(dn/dT)LΔT`. The transient MZI method uses a steady temperature computed at 1 s for all sample times; it does not use the dynamic thermal solution for each waveform timestamp. Results are therefore not a fully coupled transient electrothermal model.

## Duplicate, unused, and unclear items

- Compiler identified unused function `frontend/src/procedural.rs::parse_file_modules`.
- Cargo warned about unused dependencies: `coverage→scheduler`, `diff_photonic_core→serde_json`, `diff_photonic_layout→diff_photonic_models`, `eda_solver→sim_core`, `photonic_neuromorphic→serde, serde_json`, `sva→scheduler`, and `uvm→scheduler`.
- `OpticalCavityODE::simulate` says Dormand–Prince RK45 in its comment but is RK4 in code.
- `diff_photonic_quantum` documentation describes generic unitary dilation and Gaussian probabilities more strongly than the implementations support; see the model sections above.
- `TouchstoneData::parse` skips short data lines as potential multiline rows but does not join following lines; multiline Touchstone data is therefore unclear/unsupported by this path.
- `photon_eda_3d` has multiple compile-time dead-code warnings for fields/methods/UI helpers. Whether they are intentionally reserved for future UI paths is unclear.
- Search hits for placeholder/mock/stub terms: `sim_cli/src/bin/vcover.rs` falls back to a hard-coded UCIS baseline (`axi4_memory_controller`, seed 42, 4 assertions/3 passed) if the requested file cannot be loaded; `ffi/src/loader.rs` explicitly returns an error for dynamic library loading off Windows; `uvm/tests/uvm_base_tests.rs` uses a mock driver in a unit test; `layout_sim/src/io/gdsii.rs` mentions preserving placeholder cell references. These are not evidence that photonic calculation routes return mock physics values.
- The simple `diff_photonic_gui` spectrum fixes MZI parameters and wavelengths in `render_frame`; its HOM tab uses a fixed 50:50 matrix. The 3D app also has fallback/default values and a HOM fallback matrix. These are demo/default behavior; not every displayed value is wired to user-editable physical inputs.
- `diff_photonic_service`'s research route calls `ResearchEngine::run_all_research_tracks`; it is not a static placeholder response. `handle_photon_eda_bridge_eval` and service model factories use hard-coded defaults when request fields are omitted.
- The repository root includes two packaged third-party source archives, simulator binaries, run outputs, previous reports and multiple GUI/Python/HDL routes. Their relationship to the active Rust workspace is unclear; they are not evidence of Rust feature behavior.
- No wholly unused photonic module was established by this review. Public `pub mod` declarations alone do not prove a module is used, while public library modules can be API surface without internal call sites.

## Files not individually inspected

The list below contains Rust files under `crates` that were not fully inspected, including files cited above that were only read in part. Files reviewed end-to-end are excluded. Their detailed contents are **NOT VERIFIED**. All `Cargo.toml` files and the root Rust configuration were read. The separate list of non-Rust source/configuration files appears below.

| Crate | Files not individually inspected |
|---|---|
| `coverage` | `ucdb.rs`, `signoff.rs`, `signoff_matrix.rs` |
| `diff_photonic_circuit` | `circuit.rs`, `schur.rs`, `time_domain.rs`, `adjoint.rs` (module headers only) |
| `diff_photonic_core` | `complex.rs`, `matrix.rs`, `smatrix.rs`, `types.rs` (module headers only) |
| `diff_photonic_cpo` | `ucie_phy.rs`, `dwdm_link.rs`, `thermal_crosstalk.rs` |
| `diff_photonic_electro_opt` | `free_carrier.rs`, `thermal.rs`, `co_sim.rs`, `verilog_a.rs` |
| `diff_photonic_gui` | `framebuffer.rs`, `mode_view.rs`, `plot_view.rs`, `quantum_view.rs`, `workbench.rs` (module headers only) |
| `diff_photonic_layout` | `extractor.rs`, `lvs.rs` (module headers only) |
| `diff_photonic_models` | `waveguide.rs`, `coupler.rs`, `mzi.rs`, `ring.rs`, `phase_shifter.rs`, `touchstone.rs`, `traits.rs` (module headers only) |
| `diff_photonic_pdk` | `cells.rs`, `drc_lvs.rs`, `gds_stream.rs`, `pdk_spec.rs`, `qpu_mesh_layout.rs` (module headers only) |
| `diff_photonic_pyo3` | `bridge.rs`, `native_api.rs` |
| `diff_photonic_qec` | `gkp.rs`, `rhg.rs`, `decoder.rs`, `distillation.rs` |
| `diff_photonic_quantum` | `boson_sampling.rs`, `clements.rs`, `detector.rs`, `dilation.rs`, `gaussian.rs`, `hafnian.rs`, `hom.rs`, `sources.rs`, `wigner.rs` (module headers only) |
| `diff_photonic_solvers` | `mode_solver.rs` (module header only) |
| `electro_photonic_bridge` | `bridge.rs`, `closed_loop_opt.rs`, `coupling.rs`, `multiphysics.rs`, `research_tracks.rs`, `rtl_runtime.rs`, `signal_registry.rs`, `signoff_suite.rs`, `trace.rs` (module headers only) |
| `ffi` | `loader.rs`, `dpi.rs`, `callback.rs` |
| `frontend` | `parser.rs`, `elaborate.rs`, `procedural.rs` (procedural.rs partially scanned for dead code) |
| `layout_sim` | `geometry`, `database`, `spatial`, `io`, `region`, `pex`, `l2n`, `drc`, `sdf`, `lvs`, `opc`, `packaging_3d`, `dpi`, `fill`, `cts`, `antenna`, `cpo`, `gaafet`, `ucie`, `aging`, `em_coupling`, `bspdn`, `cryo`, `ssta`, `piezo`, `cfet`, `high_na_euv`, `hybrid_bonding`, `esd`, `tmd_2d`, `curvilinear_ilt`, `microfluidic`, `latchup`, `fefet`, `mram`, `euv_pellicle`, `superconducting`, `negf_3d`, `simulator` — all module headers only |
| `pennylane_rust` | `state_vector.rs`, `bridge.rs`, `c_abi.rs` |
| `photonic_neuromorphic` | `mvm.rs`, `activation.rs`, `pcm.rs`, `training.rs` |
| `photonic_qpu` | 80+ modules listed in lib.rs; only lib.rs module map was read |
| `photon_eda_3d` | `app_state.rs`, `camera.rs`, `materials.rs`, `scenes/*.rs`, `ui/*.rs`, `worker.rs`, `workspace_paths.rs` (module headers only; app_state.rs partially scanned for dead code) |
| `scheduler` | `calendar_wheel.rs`, `stratified.rs`, `delta.rs`, `event.rs`, `pdes.rs` |
| `sim_cli` | `bin/*.rs` (selected main.rs read) |
| `sim_core` | `logic4.rs`, `logic9.rs`, `cross_logic_bridge.rs`, `crypto_hash.rs`, `reductions.rs`, `drive_strength.rs`, `netlist_engine.rs`, `netlist_arena.rs`, `vector_batch.rs` |
| `sim_gui` | `sim_bridge.rs`, `waveform.rs`, `win32.rs`, `layout_view.rs` (module headers only; main.rs read) |
| `sva` | `engine.rs`, `directive.rs`, `expression.rs`, `sampler.rs` |
| `ultra_sim` | `executor.rs`, `evidence.rs`, `benchmark.rs` (module headers only) |
| `unified_shell` | `win32_host.rs`, `panels.rs`, `workbench.rs` (module headers only) |
| `uvm` | `base.rs`, `sequence.rs`, `factory.rs`, `scoreboard.rs`, `phase.rs`, `report_server.rs` |

### Non-Rust source/configuration files not individually inspected

| Path | Note |
|---|---|
| `python/` | Python bindings/wrappers; not Cargo workspace members |
| `src/` | Appears to be Python reference/validation code (`diff_photonic_eda/`), not the production Rust path |
| `scripts/` | Batch/Python automation scripts |
| `templates/` | HDL/Python/SystemVerilog templates |
| `docs/` | 35+ markdown specifications; not code |
| `include/`, `lib/`, `dist/` | External headers, prebuilt libraries, simulator distribution |
| `tests/*.rs` (root) | 25 integration test files; some read in test output, not source |
| `benches/` | Benchmark targets; not run |
| `examples/` | Example code; not run |
| `*.bat`, `*.py` (root) | Launch and pipeline scripts |
| `*.gds`, `*.vcd`, `work/` | Generated artifacts |
| `ivtest-master/`, `verilator-master/`, `*.zip` | Third-party source distributions |