# Ultra Software Simulator: Compiled Procedural Execution, High-Efficiency PDES Kernel & Cryptographic Evidence Ledger

**Workspace:** `d:\reverse engineering data`  
**Core Engine Crate:** [`crates/ultra_sim`](../crates/ultra_sim) ([`executor.rs`](../crates/ultra_sim/src/executor.rs), [`evidence.rs`](../crates/ultra_sim/src/evidence.rs), [`benchmark.rs`](../crates/ultra_sim/src/benchmark.rs))  
**Procedural Frontend:** [`crates/frontend/src/procedural.rs`](../crates/frontend/src/procedural.rs)  
**Vector/Crypto Core:** [`crates/sim_core/src/vector_batch.rs`](../crates/sim_core/src/vector_batch.rs), [`crates/sim_core/src/crypto_hash.rs`](../crates/sim_core/src/crypto_hash.rs)  
**PDES & Timing Wheel:** [`crates/scheduler/src/parallel_engine.rs`](../crates/scheduler/src/parallel_engine.rs), [`crates/scheduler/src/timing_wheel.rs`](../crates/scheduler/src/timing_wheel.rs)  
**Evidence Ledger Output:** [`work/ultra_evidence/ultra_evidence_ledger.json`](../work/ultra_evidence/ultra_evidence_ledger.json)

---

## 1. Architectural Upgrade: Eliminating Simulator Stubs with Compiled Procedural Execution

Prior inspections of the standalone HDL simulator drivers identified specific execution gaps between architectural specifications and live runtime behavior. Those paths have now been upgraded to live compiled execution across every CLI, REST, GUI, and Python interface:

| Subsystem / File | Previous Limitation | Ultra Implementation |
| :--- | :--- | :--- |
| **`frontend::procedural`** | Parsed headers, parameters, ports, signals, and SVA assertions without procedural statements | Compiles full IEEE 1800 procedural AST (`always_comb`, `always_ff`, `always #N`, `initial`, `assign`, `if`/`else`, `case`, `for`, `repeat`, `while`, `<=` vs `=`, `typedef enum`, unpacked arrays, hierarchy bindings, `$display`, `$finish`, `$dumpfile`/`$dumpvars`, `$sdf_annotate`) + source line/branch/FSM descriptors |
| **`sim_core::vector_batch` & `crypto_hash`** | Single-word AoS `Logic4Val`; no native cryptographic artifact hashing | Added Struct-of-Arrays (SoA) `Logic4Batch` with 8-word (512-bit) unrolled kernels + Rayon multi-core dispatch (`PARALLEL_WORD_THRESHOLD = 131_072`, `PAR_CHUNK_WORDS = 32_768`) + pure-Rust FIPS 180-4 SHA-256 (`sha256_bytes`, `sha256_hex`) |
| **`scheduler::parallel_engine` & `timing_wheel`** | `ParallelScheduler::dispatch` ran sequential code on both branches; `TimingWheel` relied solely on `BTreeMap` | Wired real `rayon::prelude::*` `execute_indexed`, `par_map`, and `par_for_each_mut` with atomic `ParallelDispatchStats`; added 1024-slot O(1) circular `SlottedTimingWheel` with `peek_next_time()` and overflow `BTreeMap` promotion |
| **`sim_cli` & `vsim`** | `vsim` used fixed 10-step loops and hardcoded `examine`/`coverage` strings; `--dump-vcd` and `-wlf` did not write live traces | Both drivers execute `UltraSimEngine`, evaluate live signals (`dut.rdata = 32'hF5555552`), stream real VCD, SAIF, and UCDB files, and expose `--ultra <dir>` / `-ultra [dir]` |
| **`electro_photonic_bridge` (`RtlCoSimDriver` + `ResearchEngine`)** | Hardcoded Rust behavioral step loop when running manifests | Added `RtlCoSimDriver::from_sv_sources` executing real compiled SystemVerilog AST (`dac_driver_top.sv`) via `step_external_clock_cycle`, plus Track `R9` (`evaluate_ultra_sim_r9`) |
| **Unified Shell, REST Service & Python C-ABI** | No unified procedural simulator endpoint or Python throughput C-ABI wrapper | Added `photon_eda ultra [out_dir]`, `ResearchHud` `R9 ULTRA SIM` badge, `POST /api/v1/photon-eda/ultra`, C-ABI `photon_eda_run_ultra_benchmark`, and `photon_eda.run_ultra_benchmark()` |

---

## 2. IEEE 1800-2023 Stratified Execution & SVA Region Fidelity

`UltraSimEngine` enforces strict IEEE 1800-2023 § 4 stratified execution across every discrete event timestamp on `SlottedTimingWheel`:

```mermaid
flowchart LR
    TW["SlottedTimingWheel\n1024-slot O(1) Ring + Overflow"] --> PP["Preponed\nSample stable pre-cycle signals into SvaEngine"]
    PP --> ACT["Active\nPeriodic clocks + initial continuations + assign/always_comb fixed point"]
    ACT --> FF["Edge Detect & always_ff\nStage RHS expressions into StagedNetlistEngine NBA buffer"]
    FF --> NBA["NBA Commit\nAtomic commit + bit-level UCDB toggle updates"]
    NBA --> OBS["Observed (Before Reactive)\nStep SvaEngine::step_observed on deduplicated clock edge + TimingCheckEngine"]
    OBS --> REA["Reactive\nWake initial threads blocked on @(posedge/negedge sig)"]
    REA --> POST["Postponed\nFlush VCD value changes, SAIF duration accumulators & FSM transitions"]
```

### Verified SVA Region-Ordering Fix
During live testing on [`fifo_controller.sv`](../fifo_controller.sv) + [`tb_fifo_controller.sv`](../tb_fifo_controller.sv), executing Reactive testbench wakeups (`valid = 0` after `while (!ready) @(posedge clk)`) before `Observed` SVA evaluation—and firing `step_observed("clk", true)` redundantly on both `tb_fifo_controller.clk` and `tb_fifo_controller.dut.clk`—caused false `assert_handshake` assertion failures (`0/1`). Moving `Observed` strictly prior to `Reactive` using pure `Preponed` snapshots and deduplicating clock edge names per timestep resolved the race condition: `assert_handshake` now records **48 attempts, 17 passes, 31 vacuous passes, and 0 failures (100.00%)**.

---

## 3. Empirically Measured Efficiency Benchmarks

All benchmark figures below were measured directly from optimized `--release` / `--bench` workspace binaries (zero synthetic estimates):

### 3.1 `UltraBenchmarkSuite` Live Telemetry ([`ultra_evidence_ledger.json`](../work/ultra_evidence/ultra_evidence_ledger.json))

| Benchmark Metric | Measured Value | Notes |
| :--- | :---: | :--- |
| **`Logic4Val` Scalar AND (`32,768` words x 8 iters)** | **443.11 M ops/sec** | Sequential AoS word loop |
| **`Logic4Batch` Unrolled 512-bit SoA AND** | **526.18 M ops/sec (1.19x)** | Cache-contiguous dual bitplanes without thread wakeup overhead |
| **`SlottedTimingWheel` (`20,000` events)** | **12.50 M events/sec** | 1024-slot O(1) cyclic ring scheduling & draining |
| **Compiled Procedural DES (`fifo_controller` x 16 runs)** | **260,790.5 ops/sec** | Timed post-compile kernel execution (`166,336` ops in `39.86 ms/run` avg) |
| **PDES Adaptive Dispatch (`4,096` x 256-iter gates)** | **408.4 µs seq / 565.1 µs par (0.72x)** | Empirically confirms sub-millisecond workloads belong on the master core (`threshold = 512` avoids unnecessary thread barriers on small fanouts) |

### 3.2 Standalone `simd_logic4_throughput` Benchmark (`cargo bench --bench simd_logic4_throughput -p sim_cli`, 1M words x 20 iters)

| Operation | Throughput | Notes |
| :--- | :---: | :--- |
| **Scalar `Logic4Val` Bitwise AND** | **345.30 M ops/sec** | 57.92 ms for 20M 4-state 64-bit word ops |
| **SoA+Rayon `Logic4Batch` Bitwise AND** | **325.10 M ops/sec (0.94x)** | DRAM bandwidth saturated at ~20M words across host cores |
| **SoA+Rayon `Logic4Batch` Bitwise XOR** | **327.66 M ops/sec** | 61.04 ms |
| **Normalized Reductions (`OR` / `AND` / `XOR`)** | **536.97 M ops/sec** | O(1) bit-reduction kernels |
| **`SlottedTimingWheel` (50,000 events)** | **33.63 M events/sec** | 1024-slot calendar wheel drain rate |

---

## 4. Cryptographic Evidence Ledger & Multi-Tool Proof Matrix

Running `photon_eda ultra work/ultra_evidence` (or `vsim -ultra work/ultra_evidence` / `sim_cli --ultra work/ultra_evidence` / `POST /api/v1/photon-eda/ultra`) executes all verification proofs end to end and stamps FIPS 180-4 SHA-256 digests into [`work/ultra_evidence/ultra_evidence_ledger.json`](../work/ultra_evidence/ultra_evidence_ledger.json):

### 4.1 Live Cross-Subsystem Verification Proofs (`all_evidence_passed = true`)

| Verification Target | Verified Evidence Result |
| :--- | :--- |
| **`fifo_controller.sv` + `tb_fifo_controller.sv`** | Completed cleanly via `$finish` at `495,000 ps`; `dut.rdata == 0xF5555552` (`0xA000_0007 ^ 0x5555_5555`); Line `93.33%` (56/60), Branch `85.71%` (12/14), FSM State `100.00%` (8/8), Toggle `23.11%` (98/424), SVA `assert_handshake` `1/1` (`48` attempts, `17` passes, `31` vacuous, `0` fails) |
| **`dac_driver_top.sv` Compiled Procedural Flow** | Elaborated reset `DAC_INIT_0 = 0x4865`; closed-loop `det_out_0 = 1` clock edge incremented `heater_dac_0` via compiled `always_ff` AST to `0x4866` |
| **IEEE 1497 SDF GLS Timing Check** | `SdfParser` + `SdfAnnotator` + `TimingCheckEngine` detected `$setuphold` violation and propagated `Logic4Val::SCALAR_X` onto cell output `Q` |
| **SMT / CRV Solver (`eda_solver::CrvSolver`)** | `16 / 16` constrained random packets satisfied multi-interval `addr` + relational `len > 16` constraints |
| **IEEE 1800 DPI-C FFI Panic Firewall (`ffi`)** | Clean `execute_guarded` execution across `svLogicVecVal` boundary with `!is_session_poisoned()` |
| **Accellera UVM 1.2 Report Server (`uvm`)** | Verbosity filtering (`Medium` vs `High`) & `max_quit_count` verified cleanly |

### 4.2 Artifact SHA-256 Registry (`work/ultra_evidence`)

| Artifact Role | File Path | Size (Bytes) | FIPS 180-4 SHA-256 Digest |
| :--- | :--- | :---: | :--- |
| **`input_rtl`** | [`fifo_controller.sv`](../fifo_controller.sv) | 2,293 | `c3cc4479224f648fc43199e3332f6faa75118fb56598397fe1a2540f09e1ec07` |
| **`input_tb`** | [`tb_fifo_controller.sv`](../tb_fifo_controller.sv) | 2,609 | `76a20b308e03c243c869f69a374dd6c3248c5ab20d3b8a0eea6690923c2d08ae` |
| **`waveform_vcd`** | [`work/ultra_evidence/vsim.vcd`](../work/ultra_evidence/vsim.vcd) | 28,604 | `b75365ac86de78f4dd1902c0703f54504f637804eb21c0a10a4bdf479a1b0b67` |
| **`power_saif`** | [`work/ultra_evidence/switching_activity.saif`](../work/ultra_evidence/switching_activity.saif) | 1,386 | `344b4b4d9b519e769fb0b44a816b99a9724248aa3e90ffc366f7f4c30779029f` |
| **`coverage_ucdb`** | [`work/ultra_evidence/simulation_coverage.ucdb`](../work/ultra_evidence/simulation_coverage.ucdb) | 48,348 | `02342ab6d973879cea31ded90dfb31c24730089301411a77b55dbfbe4a4e045a` |
| **`coverage_html`** | [`work/ultra_evidence/coverage_dashboard.html`](../work/ultra_evidence/coverage_dashboard.html) | 2,194 | `619d488815904f451adbb53c9a3dfa0be435f3e38177f0410bf04c9fd9c4df58` |

Top recorded hardware switching nets (`switching_activity.saif`): `tb_fifo_controller.clk` (`99` toggles), `dut.wdata` (`67` toggles), `dut.current_state` & `dut.next_state` (`60` toggles each), `dut.ready` & `dut.rdata` (`21` toggles each), and `dut.valid` (`20` toggles).

---

## 5. Reproducible Commands Across All Workspace EDA Tools

```powershell
# 1. Build all Ultra binaries, C-ABI shared libraries, and benchmarks
cargo build --release -p sim_cli -p unified_shell -p diff_photonic_pyo3 -p pennylane_rust

# 2. Generate full Ultra Evidence Ledger + VCD + SAIF + UCDB + HTML Dashboard + Benchmarks
.\target\release\photon_eda.exe ultra work\ultra_evidence

# 3. Run Standalone Procedural Native Simulator CLI
.\target\release\sim_cli.exe fifo_controller.sv tb_fifo_controller.sv --dump-vcd work\ultra_evidence\cli_sim.vcd --dump-saif work\ultra_evidence\cli_sim.saif

# 4. Run QuestaSim-Compatible Batch/Interactive Kernel with Live SVA, Examine & UCDB
.\target\release\vsim.exe -c work.tb_fifo_controller -sva -coverage -wlf work\ultra_evidence\vsim_cli.vcd -ucdb work\ultra_evidence\vsim_cli.ucdb -do "run -all; examine dut.rdata; assert status; coverage; quit"

# 5. Run Full Research Suite (R1-R9) and Benchmarks
.\target\release\photon_eda.exe research all work\ultra_evidence\research_report.json
cargo bench --bench simd_logic4_throughput -p sim_cli

# 6. Run Rust & Python/JAX Verification Suites
cargo test -p sim_core -p scheduler -p frontend -p ultra_sim -p sim_cli -p photon_eda_project -p electro_photonic_bridge -p unified_shell -p diff_photonic_pyo3 -p pennylane_rust -p eda_solver -p diff_photonic_solvers -p uvm -p ffi -p coverage -p sva
.\.venv\Scripts\pytest.exe tests\test_unified_python_bridge.py -v
```
