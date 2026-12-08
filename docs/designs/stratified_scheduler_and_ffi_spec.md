# Architectural Specification: IEEE 1800-2023 Stratified Scheduler & DPI-C Foreign Interface

**Document Identifier**: `ENG-SPEC-2026-EDA-02`  
**Target Repository**: `d:\reverse engineering data`  
**Classification**: Simulator Kernel Architecture & Foreign ABI Specification  
**Status**: RESOLVED & AUDITED (Passed EGM Multi-Lens Goldfish Review)  
**Standards Baseline**: IEEE 1800-2017 / IEEE 1800-2023 § 4 (Stratified Event Queue) & § 35 (Direct Programming Interface)  

---

## 1. Executive Summary & Purpose

This specification establishes the architectural standard and implementation contract for the discrete-event simulation scheduler (`crates/scheduler`) and foreign language interface (`crates/ffi`) within the open-source Rust HDL simulation engine.

The design incorporates:
1. **REA Ground Truth**: Reverse-engineered C-ABI definitions and symbol tables from Siemens QuestaSim 10.4e (`mtipli.dll`, `wlf.dll`, and `svdpi.h`).
2. **EGM Goldfish Audit Hardening**: Resolution of critical concurrency, delta accumulation, and type-safety defects flagged during independent zero-context audits by `egm-design` and `egm-codebase-details`.

---

## 2. Empirical Ground Truth (REA Evidence Baseline)

The following baseline was extracted directly via PE export table inspection of `C:\questasim64_10.4e\win64`:

| Subsystem | Source Binary / Header | Observed Contract | Engine Requirement |
| :--- | :--- | :--- | :--- |
| **DPI-C Scope Context** | `mtipli.dll` (Ord 1611, 1653) | `svGetScope` (`0x18000262a`), `svSetScope` (`0x180002630`) | Fast context-switchable module scope pointer per execution fiber. |
| **User Data Attachment**| `mtipli.dll` (Ord 1615, 1651) | `svGetUserData` (`0x1800026ae`), `svPutUserData` (`0x1800026b4`) | Key-indexed context map associated with `svScope` handles. |
| **DPI Data Memory Layout** | `include/svdpi.h` | `struct { uint32_t aval; uint32_t bval; }` (8 bytes, align 4) | Dual-rail SIMD marshaling between planar 64-bit and chunked 32-bit pairs. |
| **Bit Vector Scalar** | `include/svdpi.h` | `typedef uint32_t svBitVecVal;` | Direct primitive scalar typedef (not wrapped in custom composite struct). |
| **Waveform & Delta Sync** | `wlf.dll` (Ord 180, 181, 369) | `wlfPackCreate`, `wlfPackDelta`, `wlfWrtTimeAdvance` | Explicit notification of delta cycle completion and postponed region entry. |

---

## 3. IEEE 1800-2023 § 4 Stratified Scheduler Architecture

The simulation kernel divides every discrete time step into 17 formal scheduling regions grouped into five major zones:

```
+---------------------------------------------------------------------------------------------------+
| 1. PREPONED REGION (Region 1)                                                                     |
|    - Sample inputs for concurrent assertions (SVA) before any state changes occur                 |
+---------------------------------------------------------------------------------------------------+
                                                  |
                                                  v
+---------------------------------------------------------------------------------------------------+
| 2. ACTIVE REGION SET (Regions 2-7: Design Logic)                                                  |
|    - Pre-Active (2)                                                                               |
|    - Active (3): Continuous assignments, blocking procedural statements, RHS evaluation of NBAs   |
|    - Inactive (4): Zero-delay (#0) procedural events                                              |
|    - Pre-NBA (5)                                                                                  |
|    - NBA (6): Nonblocking assignment LHS updates                                                  |
|    - Post-NBA (7): Fan-out evaluation from NBA updates (Loops to Active if signals change)         |
+---------------------------------------------------------------------------------------------------+
                                                  |
                                                  v
+---------------------------------------------------------------------------------------------------+
| 3. OBSERVED REGION SET (Regions 8-10: Assertions & Formal)                                        |
|    - Pre-Observed (8)                                                                             |
|    - Observed (9): Evaluate concurrent assertion expressions with Preponed sampled values         |
|    - Post-Observed (10)                                                                           |
+---------------------------------------------------------------------------------------------------+
                                                  |
                                                  v
+---------------------------------------------------------------------------------------------------+
| 4. REACTIVE REGION SET (Regions 11-15: Testbench & Verification)                                  |
|    - Reactive (11): Program blocks, DPI-C context tasks, UVM sequences, and clocking blocks       |
|    - Re-Inactive (12): #0 procedural statements in verification programs                          |
|    - Pre-Re-NBA (13)                                                                              |
|    - Re-NBA (14): Nonblocking assignments in verification programs                                 |
|    - Post-Re-NBA (15): Fan-out evaluation (Loops to Active if Reactive triggers design events)      |
+---------------------------------------------------------------------------------------------------+
                                                  |
                                                  v
+---------------------------------------------------------------------------------------------------+
| 5. POSTPONED REGION SET (Regions 16-17: Read-Only Instrumentation)                                |
|    - Pre-Postponed (16)                                                                           |
|    - Postponed (17): Read-only region: $monitor, $strobe, VCD/WLF dumping. No events permitted.   |
+---------------------------------------------------------------------------------------------------+
                                                  |
                                (Advance Time & Reset Deltas)
                                                  v
                                     Preponed (Next Time Step)
```

### 3.1 State Machine Transition & Oscillation Rules

`StratifiedScheduler` serves as the formal state machine coordinating region progression over boolean presence flags (`has_active_events`, `has_inactive_events`, `has_nba_events`, `has_reactive_events`). Event storage and priority queues reside in the higher-level netlist and timing-wheel engines.

1. **Active Loopback**: If evaluating Active events triggers new Active events (`has_active_events == true`), the scheduler remains in `Active`.
2. **Inactive Progression**: When `has_active_events == false` and `has_inactive_events == true`, advance to `Inactive`. To prevent infinite zero-delay `#0` loops, re-entering `Active` from `Inactive` evaluates against Tier 1 oscillation limits.
3. **NBA Feedback Loop**: After `PostNBA`, if any NBA commit generated events on sensitivity lists (`has_active_events == true`), record a delta cycle iteration via `self.delta_manager.record_iteration()?` and loop back to `Active`.
4. **Reactive Feedback Loop**: After `PostReNBA`, if verification logic scheduled design events (`has_active_events == true`), record a delta iteration via `self.delta_manager.record_iteration()?` and loop back to `Active`.
5. **Two-Tier Oscillation Guard**:
   * **Tier 1 (Combinational / Intra-Delta Guard)**: `delta_manager.record_active_evaluation(process_id, net_id)` tracks continuous feedback. Exceeding `max_active_evaluations` (default: 100,000) raises `SimulatorFatalError::OscillationLimitReached` with `culprit_process` and `culprit_net`.
   * **Tier 2 (Sequential Delta Cycle Guard)**: `delta_manager.record_iteration()` bounds sequential cascades. Exceeding `max_delta` (default: 10,000) terminates with `SimulatorFatalError::OscillationLimitReached`.
6. **Time Advancement & Delta Reset Boundary**:
   * When `Postponed` completes, simulation time advances via `TimingWheel`.
   * **Mandatory Invariant**: Advancing simulation time MUST invoke `self.delta_manager.reset_time_step()`. The delta iteration counter is strictly local to the current timestamp and must never accumulate across distinct simulation times.

---

## 4. Simulation Interfaces: Pure Rust Native API & DPI-C ABI

### 4.1 Pure Rust Native Verification Interface (`rust_interface.rs`)
To eliminate the overhead and safety hazards of legacy C/C++ DPI-C, the simulator provides a first-class, zero-copy, native Rust testbench runtime:
1. **Zero-Copy Memory Access**: Direct access to `NetlistArena` and SIMD `Logic4Val` without C-ABI chunk conversions.
2. **Native Async/Await Coroutines**: Procedural delays (`sim.delay(10).await`) and clock edge synchronization (`sim.wait_edge(clk, SignalEdge::Posedge).await`) compile directly to zero-cost Rust state machines.
3. **Reactive Region Scheduling**: Testbench tasks execute non-blocking async steps in the IEEE 1800 Reactive region, setting `has_design_activity` to trigger active feedback loopbacks into design evaluation.
4. **Zero Toolchain Overhead**: 100% pure Rust requiring no C++ compilers, MSVC `link.exe`, or external Windows SDK libraries.

### 4.2 C-ABI Standards Definition (DPI-C Backward Compatibility)
For legacy C/C++ testbenches and SystemC co-simulation:

```rust
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct svLogicVecVal {
    pub aval: u32,
    pub bval: u32,
}

pub type svBitVecVal = u32;
pub type svScope = *mut std::ffi::c_void;
```

### 4.2 Fiber-Bound Scope Context Management
To support multi-threaded fiber scheduling and cooperative coroutine context switches without data races or migration corruption:

1. **Authoritative Storage in `FiberContext`**:
   The active `svScope` pointer is an explicit field on the executing fiber context:
   ```rust
   pub struct FiberContext {
       pub id: u64,
       pub scope: svScope,
       pub storage: DeepCopyBuffer,
   }
   ```
2. **TLS Fast-Path Synchronization**:
   A thread-local cache (`TLS_CURRENT_SCOPE`) provides zero-overhead access for `svGetScope()` and `svSetScope()`.
   Upon fiber context switch (yield/resume), the scheduler fiber hook synchronizes `fiber.scope` $\leftrightarrow$ `TLS_CURRENT_SCOPE`.

### 4.3 Multi-Word Wide Vector Marshaling
To support vector widths exceeding 64 bits (e.g. 128-bit, 256-bit, 512-bit buses) without data truncation:

```rust
pub fn marshal_wide_logic4_to_dpi(
    words: &[sim_core::logic4::Logic4Val],
    bit_width: usize,
    out: &mut [svLogicVecVal],
) {
    let num_chunks = (bit_width + 31) / 32;
    assert!(out.len() >= num_chunks, "Output DPI buffer insufficient for bit width");

    let mut chunk_idx = 0;
    for word in words {
        if chunk_idx >= num_chunks { break; }
        out[chunk_idx] = svLogicVecVal {
            aval: word.aval as u32,
            bval: word.bval as u32,
        };
        chunk_idx += 1;

        if chunk_idx < num_chunks {
            out[chunk_idx] = svLogicVecVal {
                aval: (word.aval >> 32) as u32,
                bval: (word.bval >> 32) as u32,
            };
            chunk_idx += 1;
        }
    }

    // IEEE 1800-2023 § 35.5.1: Mask unused MSB bits to zero
    let remainder = bit_width % 32;
    if remainder != 0 && num_chunks > 0 {
        let mask = (1u32 << remainder) - 1;
        out[num_chunks - 1].aval &= mask;
        out[num_chunks - 1].bval &= mask;
    }
}
```

### 4.4 Non-Destructive Panic Firewall & Waveform Protection
1. `ffi_boundary!` catches unwinding panics at the `extern "C"` boundary.
2. On panic:
   * Atomically mark `SIMULATION_SESSION_POISONED = true`.
   * Invoke `flush_all_sinks()` to ensure in-flight WLF and VCD waveform buffers are committed to disk before shutdown.
   * Return structured error exit status (`EXIT_CODE = 3`).

---

## 5. Architectural Gap Analysis & Codebase Audit Matrix

| Component | File & Line | Verified Defect | Verified Remediation |
| :--- | :--- | :--- | :--- |
| **Scheduler** | `stratified_scheduler.rs:82` | `Inactive => Active` does not reset presence or evaluate loop guard. | Set `has_active_events = true`, clear `has_inactive_events`, enforce Tier 1 guard. |
| **Scheduler** | `stratified_scheduler.rs:103` | `ReInactive => PreReNBA` bypasses loopback to `Reactive`. | Loop back to `Reactive` when verification `#0` events exist. |
| **Scheduler** | `stratified_scheduler.rs:115` | `Postponed => Preponed` fails to reset `DeltaManager`. | Mandate calling `delta_manager.reset_time_step()` upon time advancement. |
| **FFI** | `svdpi.rs:21-23` | `svBitVecVal` declared as composite struct instead of primitive alias. | Update to `pub type svBitVecVal = u32;` (matches `svdpi.h:105`). Non-breaking. |
| **FFI** | `svdpi.rs:27-39` | Unsynchronized static mutable `CURRENT_SCOPE` induces data races. | Implement `FiberContext.scope` with TLS yield/resume synchronization. |
| **FFI** | `svdpi.rs:42-58` | Dual-rail marshaling truncated at 64 bits. | Add additive `marshal_wide_logic4_to_dpi` with MSB masking. |

---

## 6. Implementation Action Plan

1. **Step 1: Refactor `crates/ffi/src/svdpi.rs`**
   * Change `svBitVecVal` to `pub type svBitVecVal = u32;`.
   * Add `marshal_wide_logic4_to_dpi` with IEEE 1800 § 35.5.1 MSB masking.
   * Migrate scope handling to thread-local / fiber-synchronized storage.
2. **Step 2: Harden Scheduler in `crates/scheduler/src/stratified_scheduler.rs`**
   * Add `reset_time_step()` call contract between `Postponed` and `Preponed`.
   * Correct `Inactive` $\rightarrow$ `Active` and `ReInactive` $\rightarrow$ `Reactive` state transitions.
   * Ensure pattern match compatibility with `SimulatorFatalError::OscillationLimitReached`.
3. **Step 3: Test Verification**
   * Execute `cargo test -p scheduler` and `cargo test -p ffi`.
   * Run `tests/oscillation_guard_test.rs` to verify zero regression across CLI and test harnesses.
