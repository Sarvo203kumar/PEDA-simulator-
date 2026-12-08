# Goldfish Review Report — Stage 7 (Critic Review)

**Target:** `d:\reverse engineering data\docs\designs\obsidian_simulator_ui_design.md` (`FeatureRange: Lines 1-226`)  
**Standard:** `resources/document_standards/feature-spec-standard.md` (with `agents/style.md`)  
**Preset:** Feature spec only (evaluate design without considering implementation)

## Reviewer Status

| Reviewer | Instance | Status |
| --- | --- | --- |
| `egm-design` | `Stage 7 Design Critic Goldfish` (`51201e14`) | completed |
| `egm-structural` | `Stage 7 Structural Goldfish` (`5e0934d5`) | completed |
| `egm-style` | `Stage 7 Style Goldfish` (`1e2ac6b9`) | completed |

**Summary:** 5 Blockers, 9 Major, 5 Nits

---

## Prioritized Findings (Blockers -> Major -> Nits)

### 1. Missing Mandatory `Risks & Limits` / `Risks & Mitigations` Section and Security Path Gaps — Severity: Blocker
*   **Reviewer Lens:** `egm-structural` (#1), `egm-design` (#1)
*   **Affected Scope:** Document-wide / `## Open Questions` (lines 49–55), `## Non-Functional Requirements` (lines 149–158); [crates/photon_eda_3d/src/app_state.rs](file:///d:/reverse%20engineering%20data/crates/photon_eda_3d/src/app_state.rs#L883-L924), [crates/sim_gui/src/sim_bridge.rs](file:///d:/reverse%20engineering%20data/crates/sim_gui/src/sim_bridge.rs#L549-L583), [crates/unified_shell/src/win32_host.rs](file:///d:/reverse%20engineering%20data/crates/unified_shell/src/win32_host.rs)
*   **Discrepancy Description:** `feature-spec-standard.md` mandates an explicit `Risks & Limits` / `Risks & Mitigations` section documenting constraints, failure modes, security implications, and scalability limits. The specification omits this section and leaves four major architectural failures unresolved inside `## Open Questions` (render-thread solver stalls, unbounded trace buffers, font drift, dual spectrum implementations). Furthermore, lines 155–157 misstate that artifacts are written only inside `work/` on explicit export, whereas CLI export handlers pass unvalidated user paths directly to `fs::write`, startup enables VCD capture automatically, and Win32 callbacks in `sim_gui` and `win32_host.rs` call `.lock().unwrap()` across FFI boundaries (panic UB on lock poison).
*   **Rationale & Recommendation:** Add a structured `## Risks & Limits` section detailing mitigations for background worker offloads with cancellation, bounded trace buffering, canonicalized export path confinement inside `work/`, and non-panicking `catch_unwind` / lock handling across Win32 callbacks.

---

### 2. Scope & Altitude Violation (`## Detailed Implementation Plan` Inside Feature Spec Scope) — Severity: Blocker
*   **Reviewer Lens:** `egm-structural` (#2), `egm-style` (#12)
*   **Affected Scope:** `## Detailed Implementation Plan` (lines 161–222, including `### Target Files to Create/Modify` and `### Verification Plan`)
*   **Discrepancy Description:** `feature-spec-standard.md` defines a pre-implementation feature specification bar. Embedding a detailed file-by-file change manifest (~27% of the document) with `H4` entries (`1.`–`10.`), Cargo manifests, exact symbols, and static `cargo` test counts creates a temporal and structural contradiction with `Status: In Review` (line 4)—for instance, labeling `run_photon_eda_3d.bat` as `(Create)` on line 208 while linking to it as existing on line 222 and shifting from future-plan tense to present-tense bug descriptions.
*   **Rationale & Recommendation:** Separate per-file implementation manifests and detailed checklists into an implementation plan document; keep the feature spec focused on problem framing, CUJs, architecture, alternatives, and risks/limits.

---

### 3. Disconnected Dual RTL Simulation Worlds, Time Skew & QFT-4 Binding Gap — Severity: Blocker
*   **Reviewer Lens:** `egm-design` (#2)
*   **Affected Scope:** `Overview` (line 14), `The Problem` (line 24), `Goals G2-G3` (lines 33–34), `CUJ 1-3` (lines 60–76), `Technical Plan` (lines 80–116), `app_state.rs` (lines 280–281, 310–367, 520–571, 649–756, 779–786)
*   **Discrepancy Description:** `EdaState` runs two decoupled HDL engines: `UnifiedWorkbench` (`dac_driver_top.sv`, 10 ns clock period) and `ultra_engine` (`fifo_controller.sv`, 5 ns half-cycle `step_delta`). `step_delta()` introduces a 2:1 simulation clock skew between engines; `sample_engine_state()` synthesizes `v(dac_analog_out)` and `i(vdd_core_current)` from `fifo_controller` `dut.wdata` rather than `dac_driver_top.heater_dac_*`; changing `HEATER_DAC_0/1` does not update `opt(mzi_bar_T)` after `$finish` (`495 ns`); `compile_current_rtl()` only attaches a testbench when `"module fifo_controller"` matches; and clicking `Synthesize QFT-4` populates `last_multimode_optimization` (4 modes / 12 heaters) while UI sliders, `T_bar`, `T_cross`, `MZI Spectrum`, and `HongOuMandelEngine` remain pinned to 2-mode `photonic_panel.last_snapshot`.
*   **Rationale & Recommendation:** Unify `EdaState` on a single active co-simulation timeline and engine (`RtlCoSimDriver` / `UltraSimEngine`), bind DAC/analog telemetry to the active CMOS-photonic registers, and support multi-channel heater controls for synthesized QFT-4 meshes.

---

### 4. 3D GDSII Geometry Loss (`RT_PATH`), Inverted Extrusion Winding & PDK Layer Mismatch — Severity: Blocker
*   **Reviewer Lens:** `egm-design` (#3)
*   **Affected Scope:** `G3` (line 34), `CUJ 2` (line 70), `Invariant 3` (line 122), `Implementation Plan §5-§6` (lines 183, 187); `crates/photon_eda_3d/src/{scenes/chip_layout.rs, materials.rs, ui/hierarchy.rs}`, `crates/layout_sim/src/io/gdsii.rs`, `crates/diff_photonic_pdk/src/cells.rs`
*   **Discrepancy Description:**
    1. `DirectionalCoupler5050Cell::draw` emits coupler S-bends via GDSII `PATH` (`0x0900`) records, but `GdsReader::load_layout()` skips `RT_PATH`, silently dropping S-bend waveguides from `SynthesizedQft4Qpu`.
    2. `extrude_polygon` (`chip_layout.rs:408-470`) uses a centroid fan (corrupting concave/bend polygons) and constructs side-wall quad indices with inverted winding opposite to vertex normals, causing Bevy PBR back-face culling to invert polygon side walls.
    3. `spawn_cell_recursive` propagates only `displacement.{x,y}` while ignoring `orientation` (`R90..M270`), `magnification`, and `array_instances`.
    4. `materials.rs` and `hierarchy.rs` hardcode SiEPIC layers (`1, 2, 11, 12, 13`), whereas `photon_eda.toml` and `ClosedLoopVerifier::run_multimode_closed_loop` use `aim_photonics` (`20, 21, 40, 50`), colliding layer `21` (`Si_Rib` vs `Oxide_Undercut`) and breaking thermal / `"Optics Only"` highlights after QFT-4 synthesis. Meanwhile, `current_peak_temp_c()` returns a stale cached multiphysics scalar unresponsive to subsequent DAC edits.
*   **Rationale & Recommendation:** Add `RT_PATH` handling in `GdsReader`, use ear-clipping with corrected outward side-wall winding, apply full `Transform` and `ArrayInstance` propagation, derive layer visualization from active `PhotonicPdk` `LayerPurpose` definitions, and recompute or invalidate thermal data when DAC voltages change.

---

### 5. Inverted MZI Spectrum Formula (`0.5*(1+cos)` vs `0.5*(1-cos)`) & Physics Drift — Severity: Blocker
*   **Reviewer Lens:** `egm-design` (#4)
*   **Affected Scope:** `Overview` (line 16), `Question 4` (line 54), `CUJ 2` (line 70), `Implementation Plan §7 & §9` (lines 196, 206); `crates/photon_eda_3d/src/ui/waveform.rs` (lines 529–549), `crates/diff_photonic_gui/src/workbench.rs` (lines 84–123), `crates/unified_shell/src/panels.rs` (lines 238–241)
*   **Discrepancy Description:** `ElectroPhotonicBridge::solve_2mode_mzi_schur` and `diff_photonic_gui/src/workbench.rs` yield `T_bar = 0.0` (`0.5 * (1 - cos(phi))`) and `T_cross = 1.0` at zero phase difference, whereas `photon_eda_3d/src/ui/waveform.rs` computes `t_bar = 0.5 * (1 + phase.cos())`. Thus `MZI SPECTRUM` at `1550 nm` displays `T_bar = 1.0` at `dphi = 0`, directly contradicting the adjacent `Properties` panel (`T_bar = 0.000`). In addition, `panels.rs` passes only `phase_angles_rad[0]` (ignoring `HEATER_DAC_1` and thermal drift), and `diff_photonic_gui` retains hardcoded static waveguide/HOM stubs for `ModeProfile` and `QuantumHom`.
*   **Rationale & Recommendation:** Centralize spectral sweep physics in a shared library helper (`diff_photonic_models` / `electro_photonic_bridge`), correct `waveform.rs` sign inversion, add labeled numeric axes to `MZI SPECTRUM`, and pass multi-channel live matrices into `PhotonicWorkbench`.

---

### 6. Uncalibrated Accuracy & Causal Claims Across `G3`, `G5`, `CUJ 1-3` and `NFRs` — Severity: Major
*   **Reviewer Lens:** `egm-style` (#1, #2, #3, #4, #5, #6, #7, #8)
*   **Affected Scope:** `Goals G3 & G5` (lines 34, 36), `Non-Goals NG3` (line 44), `CUJ 1-3` (lines 60–76), `Architectural Invariants 3` (line 122), `NFRs` (lines 151–157), `Verification Plan` (lines 212–222)
*   **Discrepancy Description:** Multiple statements in the specification outrun actual code behavior (`CALIBRATE`):
    *   `ResearchEngine` implements 8 tracks (`R1-R4, R6-R9`), not 9 contiguous tracks (`R5` does not exist).
    *   `G3` and `CUJ 2` falsely claim DAC slider changes drive `ModeSolver2D` (driven solely by waveguide width slider), `PDK DRC`, `UnifiedSignoffEngine`, `ResearchEngine`, and `unified_shell`'s `QuantumHom` (static 50:50 matrix).
    *   `CUJ 1` asserts `$finish` (`495 ns`) and `0xF5555552` after arbitrary user RTL edits, states `"picosecond/nanosecond steps"` (actual: fixed `1_000 ps` / `5_000 ps`), and claims `"standard"` UCDB format (actual: `UCDB\x01\x00` magic header + JSON).
    *   `CUJ 3` attributes `photon_eda_3d` controls to `photon_eda_gui` (where `Research` only switches views) and implies external foundry DRC/tapeout equivalence rather than internal model checks.
    *   `NFRs` overstate `"work/"` write containment (ignoring `./work` library metadata on compile, RTL file overwrite on `CMD_SAVE_SOURCE`, CWD exports in `workbench.rs`, and `work/ultra_evidence/*`), misstate the `2000 ns` clamp (`app_state.rs` clamps CLI and buttons, whereas `sim_gui` has no `2000 ns` cap), and assert `"remain interactive"` without frame-time metrics.
    *   `G5` and `NG3` falsely claim `diff_photonic_gui` has a launch script / executable, claim `sim_gui` is `"zero-dependency"`, omit `cargo test --release`, and cite unmeasured binary size (`> 50 MB`, whereas release `photon_eda_3d.exe` includes debuginfo) and startup speed.
*   **Rationale & Recommendation:** Recalibrate every workflow, export format, UI trigger, and NFR claim to match verified code behavior and observed evidence.

---

### 7. Alternatives Rule Violations & Misattributed Open Questions — Severity: Major
*   **Reviewer Lens:** `egm-structural` (#3, #4), `egm-design` (#6), `egm-style` (#8, #9)
*   **Affected Scope:** `Overview` (lines 13–16), `Open Questions` (lines 49–55), `Alternatives Considered` (lines 127–146)
*   **Discrepancy Description:** `Alternatives A, B, C` attribute rejections to `"Rejected by author"` and `"users requested"` without linking any issue/discussion/PR (`feature-spec-standard.md` violation); `Alternative B` transposes numbered crate IDs (`sim_gui (1)`, `photon_eda_3d (3)`, `unified_shell (4)`) relative to `Overview` (`1=Figma`, `2=photon_eda_3d`, `3=sim_gui`, `4=unified_shell`); `Alternative C` attacks a non-compiling strawman instead of real architectural alternatives; and `Question 4` misattributes the MZI formula to `plot_view.rs` instead of `diff_photonic_gui/src/workbench.rs`, while `Question 1` proposes `crossbeam` (an undeclared dependency) and `Question 2` misdescribes a FIFO `Vec` (`samples.remove(0)`) as a ring buffer.
*   **Rationale & Recommendation:** Document genuine engineering trade-offs (e.g., async worker vs sync Update, shared optical solver vs inline plots, merged layer meshes vs entity-per-shape), fix crate numbering/attribution, and correct file and dependency references in `Open Questions`.

---

### 8. Performance Scaling Dead-Ends, Asset Leaks & Unbounded State — Severity: Major
*   **Reviewer Lens:** `egm-design` (#5)
*   **Affected Scope:** `Open Questions 1-2`, `Invariant 3`, `NFRs`, `chip_layout.rs` (lines 34–41, 268–341), `waveform.rs` (lines 87–96, 181–185, 349–453), `menu_bar.rs` (lines 20–31), `hierarchy.rs` (line 122), `ultra_sim/src/executor.rs`
*   **Discrepancy Description:** `chip_layout.rs` allocates separate `Mesh` assets per shape (up to 3,500) without pruning obsolete `Assets<Mesh>` / `StandardMaterial` handles on reload, and silently drops shapes above `3500` with no UI warning. `Play` steps `step_delta()` + 81-point `HongOuMandelEngine` every frame unlocked from wall-clock time; `waveform.rs` scans all trace samples in `O(N)` per draw and exposes no UI control for `wave_scroll_ns` (making `>1x` zoomed waveforms impossible to pan); `hierarchy.rs` clones the tree every frame; and `TraceEntry` / `vcd_body` grow without cap.
*   **Rationale & Recommendation:** Batch triangles per GDS layer, surface truncation badges when capped, add horizontal scroll/pan for `wave_scroll_ns`, slice visible waveforms via binary search, throttle `Play` via `Time<Fixed>`, and bound trace/VCD memory.

---

### 9. Link Formatting Inconsistencies, Font Glyphs, Win32 Polish & Verification Blind Spots — Severity: Major
*   **Reviewer Lens:** `egm-structural` (#5), `egm-design` (#6, #7)
*   **Affected Scope:** Links (lines 13, 32, 53–54, 68, 84, 152, 221–222), `Verification Plan` (lines 212–223); `diff_photonic_gui/src/{framebuffer.rs, plot_view.rs}`, `sim_gui/src/{main.rs, layout_view.rs}`, `photon_eda_3d/src/ui/coverage.rs`, `.bat` launchers
*   **Discrepancy Description:** File links mix non-portable Windows URIs (`file:///d:/reverse%20engineering%20data/...`), inconsistent path prefixes, unlinked files (`theme.rs`, `framebuffer.rs`, `photon_eda.toml`), and an unlinked Figma ID (`SZ4i1HRZaRvmPdQ6ImdNpW`). In implementation: `framebuffer.rs` still lacks `'J'` and `'K'` glyphs (`"JOINT"`, `"SCHMIDT K="`); `sim_gui/src/layout_view.rs` retains legacy bright colors, overflowing Phase 1–10 text, and `TextOutW` NUL byte `wide.len()`; `plot_view.rs` underflows legends when narrow and oscillates down to `-120 dB`; `ui/coverage.rs` (misnamed for the 3D HUD) overlaps top-left/right HUD panels under ~660 px width; and `.bat` scripts lack `cd /d "%~dp0"`. Finally, the Verification Plan relies on zero GUI/3D geometry tests (`extrude_polygon`, PDK layers, `MAX_SHAPES`, ASCII glyph coverage) and unquantified visual checks.
*   **Rationale & Recommendation:** Standardize portable relative workspace links and external Figma URL; fix the Win32/framebuffer/HUD defects; and add concrete automated tests and quantitative visual/frame-time gates.

---

### 10. Formatting Symmetry, Bold Colon Alignment & Minor UI/Text Polish — Severity: Nit
*   **Reviewer Lens:** `egm-structural` (#6, #7), `egm-style` (#10, #11, #12), `egm-design` (#8)
*   **Affected Scope:** Metadata header (lines 3–5), `Overview` (lines 11–16), `The Problem` (lines 24–25), `Non-Goals NG1` (line 42), `NFRs` (line 154), `Detailed Implementation Plan` (lines 165–210); `photon_eda_3d` UI modules & `diff_photonic_gui/src/color.rs`
*   **Discrepancy Description:** Lines 3–5 place colons inside bold tags (`**Author:**`) unlike lines 32–222 (`**Given**:`); `####` headings lack trailing blank lines before bullets; `Overview` says `"four GUI/workbench crates"` when item 1 is Figma and item 4 lists two crates; `The Problem` line 25 attributes a Rust method call (`GdsReader::read`) to `Cargo.toml`; `NG1` implies 3D optical fields exist alongside 3D thermal modulation; line 154 omits `run_qft4_qpu`, `run_closed_loop`, and `run_drc` from the blocking caveat; `Alternatives Considered` uses redundant `"real"`, `"fake synthetic"`, and wordy `"Rejected by author"` phrasing; and in UI code, clicking bottom scope tabs desyncs `workspace_tab`, `properties.rs` lacks consistent strokes on `Thermal`/`Run PDK DRC` buttons, and `photon_eda_3d` ignores CLI manifest arguments.
*   **Rationale & Recommendation:** Normalize Markdown formatting, heading grammar, caveat parity, and UI synchronization/styling consistency.
