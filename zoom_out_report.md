# Goldfish Review Report — Stage 5 (Initial Zoom Out Review)

**Target:** `d:\reverse engineering data\docs\designs\obsidian_simulator_ui_design.md` (`Lines 1-226`, `full file`)  
**Standard:** `resources/document_standards/zoom-out-standard.md`  
**Preset:** Feature spec only (evaluate design without considering implementation)

## Reviewer Status

| Reviewer | Instance | Status |
| --- | --- | --- |
| `egm-zoom-out` | `Zoom-Out Auditor A` (`5f7799a2`) | completed |
| `egm-zoom-out` | `Zoom-Out Auditor B` (`4df233f6`) | completed |

**Summary:** 1 Blocker, 6 Major, 2 Nits (Fail / Architectural Simplification Needed)

---

## Prioritized Findings (Blockers -> Major -> Nits)

### 1. Uncoupled Dual Simulation Pipelines & Duplicated Engine Coordinators — Severity: Blocker
*   **Reviewer Lens:** `egm-zoom-out` (Auditors A & B)
*   **Affected Scope:** `Overview` (line 14), `The Problem` (line 24), `Goals G2-G3` (lines 33-34), `Technical Plan` (lines 90-116), `Detailed Implementation Plan §4 & §8` (lines 177-179, 200-202)
*   **Discrepancy Description:** `EdaState` ([crates/photon_eda_3d/src/app_state.rs](file:///d:/reverse%20engineering%20data/crates/photon_eda_3d/src/app_state.rs)) holds both `workbench: UnifiedWorkbench` (running `dac_driver_top.sv` via `RtlCoSimDriver`) and a separate `ultra_engine: Option<UltraSimEngine>` (compiled from `fifo_controller.sv` + `tb_fifo_controller.sv`). `step_delta` and `run_ns` step both independently without electrical/optical coupling, while `sample_engine_state` computes `v(dac_analog_out)` and `i(vdd_core_current)` from `fifo_controller`'s `dut.wdata` and plots them next to `opt(mzi_bar_T)` from `dac_driver_top.heater_dac_*`. Simultaneously, `app_state.rs` duplicates `SimCoordinator` ([crates/sim_gui/src/sim_bridge.rs](file:///d:/reverse%20engineering%20data/crates/sim_gui/src/sim_bridge.rs)) and radix formatting (`crates/sim_gui/src/waveform.rs`), including brittle string checks (`contains("initial")`, `contains("module fifo_controller")`).
*   **Rationale & Recommendation:** Extract one shared simulation/trace session abstraction (either unifying via `ultra_sim` + `electro_photonic_bridge::CoSimTraceRecorder` or extracting a shared coordinator) so UI clients display one causally connected co-simulation state without duplicate compilation/export/trace code.

---

### 2. Divergent Photonic Physics & Reimplemented 2D Plotting — Severity: Major
*   **Reviewer Lens:** `egm-zoom-out` (Auditors A & B)
*   **Affected Scope:** `Overview` (lines 14-16), `Open Question 4` (line 54), `CUJ 2` (line 70), `Technical Plan` (lines 90-116), `Detailed Implementation Plan §2, §7 & §9` (lines 171, 196, 204-206)
*   **Discrepancy Description:** Inline spectral sweep code in `photon_eda_3d/src/ui/waveform.rs` (`render_photonic_tab`) computes `t_bar = 0.5 * (1.0 + phase.cos())` over `1.50-1.60 um` using `dphi = phi0 - phi1` and fallback `ng = 4.2`, whereas `crates/diff_photonic_gui/src/workbench.rs` computes `bar = 0.5 * (1.0 - phi.cos())` over `1.53-1.57 um` with `ng = 4.18` (matching `ElectroPhotonicBridge::solve_2mode_mzi_schur`, where `phi = 0` yields `T_bar ~ 0`). Meanwhile, `photon_eda_3d/src/ui/waveform.rs` implements a bespoke `plasma_ramp` colormap rather than reusing `diff_photonic_gui`'s colormaps/solvers, and `app_state.rs` imports `diff_photonic_gui::ViewTab` only for an unused field write (`active_tab = ViewTab::ModeProfile`).
*   **Rationale & Recommendation:** Evaluate optical transfer spectra directly through `ElectroPhotonicBridge` (already a dependency of both `unified_shell` and `photon_eda_3d`) or share one canonical physics/colormap helper instead of leaving formula drift in Open Question 4.

---

### 3. Inverted Dependency Layering & Overlapping Interactive Desktop Shells (YAGNI) — Severity: Major
*   **Reviewer Lens:** `egm-zoom-out` (Auditors A & B)
*   **Affected Scope:** `Overview` (lines 14-16), `Non-Goals NG3` (line 44), `CUJ 2 & CUJ 3` (lines 66-76), `Technical Plan` (lines 90-115), `Alternatives Considered B` (lines 135-139), `Detailed Implementation Plan §2, §4, §9` (lines 171, 179, 204-206)
*   **Discrepancy Description:** `UnifiedWorkbench` in `crates/unified_shell/src/workbench.rs` bundles backend multi-domain orchestration (`ElectroPhotonicBridge`, `ClosedLoopVerifier`, `UnifiedSignoffEngine`, `ResearchEngine`) together with `diff_photonic_gui` software-framebuffer UI panels (`HdlSimPanel`, `PhotonicPanel`, `PhysicalLayoutPanel`). Reusing `UnifiedWorkbench` in `photon_eda_3d` forces the Bevy app to pull in `diff_photonic_gui` and maintain hidden offscreen UI buffers. Furthermore, actively maintaining two full multi-domain interactive GUIs (`photon_eda_gui` via `win32_host.rs` + manual hit-testing alongside `photon_eda_3d`), while `photon_eda_3d` also reimplements `sim_gui`'s RTL/waveform/UCIS/SVA views, violates YAGNI.
*   **Rationale & Recommendation:** Separate pure co-simulation orchestration (in `electro_photonic_bridge` or a UI-free backend struct) from framebuffer rendering (`diff_photonic_gui`), and clarify whether `photon_eda_gui` (`win32_host.rs`) is deprecated in favor of `photon_eda_3d` plus headless CI rendering (`photon_eda.exe`) and standalone `sim_gui`.

---

### 4. Unsynchronized Figma Root Dependency & Copy-Pasted Token Constants — Severity: Major
*   **Reviewer Lens:** `egm-zoom-out` (Auditors A & B)
*   **Affected Scope:** `Overview` (lines 11-16), `Goals G1` (line 32), `Non-Goals NG4` (line 45), `Technical Plan` (lines 83-87), `Detailed Implementation Plan §5, §7-§9` (lines 181-206), `Verification Plan` (line 221)
*   **Discrepancy Description:** The Technical Plan portrays Figma (`SZ4i1HRZaRvmPdQ6ImdNpW`) as an architectural root node even though no automated Figma-to-Rust token export exists (`NG4` notes Figma Starter constraints and Open Question 3 notes unused `IBM Plex` fonts). In code, Obsidian color values are copy-pasted across `photon_eda_3d/src/ui/theme.rs`, `camera.rs`, `materials.rs`, `diff_photonic_gui/src/color.rs`, `unified_shell/src/{win32_host.rs,panels.rs}`, and `sim_gui/src/{main.rs,layout_view.rs}`. Several spots remain out of sync (`sim_gui/src/main.rs` line 1834 `rgb(30, 30, 42)` and `sim_gui/src/layout_view.rs` `rgb(24, 26, 36)`), and `diff_photonic_gui/src/framebuffer.rs` omits `'J'` and `'K'` glyphs referenced by `quantum_view.rs` (`"SCHMIDT K="`).
*   **Rationale & Recommendation:** Define one canonical dependency-free Rust theme/color token source shared across all native UI targets rather than manual cross-crate constant syncing, and treat Figma strictly as a design mock rather than an architectural runtime root.

---

### 5. Per-Entity 3D GDSII Dead-End & Unresolved Runtime Bottlenecks — Severity: Major
*   **Reviewer Lens:** `egm-zoom-out` (Auditors A & B)
*   **Affected Scope:** `Open Questions 1-3` (lines 51-53), `Architectural Invariant 3` (line 122), `Non-Functional Requirements` (lines 151-154), `Detailed Implementation Plan §6` (line 187)
*   **Discrepancy Description:** `crates/photon_eda_3d/src/scenes/chip_layout.rs` spawns one Bevy `Entity` and `Mesh` per individual GDSII `Box2D` or `Polygon`, forcing a hard `MAX_SHAPES = 3500` cutoff that silently truncates larger layouts, relies on centroid-fan extrusion (broken for concave polygons), ignores `Instance::transform` rotation/magnification, rebuilds shared `StandardMaterial`s per entity, and triggers `layer_visibility_system` on every `EdaState` mutation. In addition, Open Questions 1-2 defer synchronous solver UI stalls (`run_signoff`, `run_research`, `run_qft4_qpu`) and unbounded trace `Vec` growth (despite `CoSimTraceRecorder::max_samples` already existing), while proposing speculative complexity ("decimation pyramid", `include_bytes!` `IBM Plex` TTF bundling).
*   **Rationale & Recommendation:** Merge triangles into one mesh per GDSII layer (~14 entities total) and apply full hierarchical transforms; resolve synchronous vs. worker-thread solver execution directly in the design; and reuse `CoSimTraceRecorder` buffering semantics instead of speculative pyramids.

---

### 6. Pervasive Altitude Drops (Implementation Weeds in High-Level Sections) & Misplaced Module Scope — Severity: Major
*   **Reviewer Lens:** `egm-zoom-out` (Auditors A & B)
*   **Affected Scope:** `Overview` (lines 13-16), `The Problem` (lines 24-26), `Goals` (lines 32-36), `Open Questions` (lines 51-54), `CUJs` (lines 60-76), `Architectural Invariants` (lines 118-123), `Detailed Implementation Plan` (lines 161-222)
*   **Discrepancy Description:** High-level specification sections embed code-level minutiae rather than architectural boundaries and behavior: hex codes (`#0A0D14`..`#A78BFA`), `Cargo.toml` version history (`bevy_egui 0.34` vs `0.32`), exact method names (`GdsReader::read()`/`load_layout()`, `EdaState::run_signoff`, `.chain()`, `ctx.available_rect()`), `_f32` literal suffixes, all 14 integer GDS layer IDs, test assertion values (`dut.rdata == 0xF5555552`, `495.00 ns`), and individual punctuation glyphs. Additionally, center 3D viewport HUD overlays live in `crates/photon_eda_3d/src/ui/coverage.rs` (`coverage_panel_system`) while actual coverage sits in `ui/properties.rs`; `WorkspaceTab` duplicates `BottomScopeTab`; `app_state.rs` hardcodes `.gds` file paths and fallback estimates (`25.0 + p_mw * 0.85` C, `14.8 ps`); and CUJ 1 claims GUI-triggered exports (`export_vcd`/`export_saif`/`export_ucdb`) even though neither GUI wires interactive menu/toolbar export handlers (`sim_gui` menu ID `104` has no handler in `handle_command_action`).
*   **Rationale & Recommendation:** Strip code-level syntax, constants, and changelog framing from Overview/Problem/Goals/CUJs/Invariants; keep high-level sections focused on component responsibilities and interfaces; rename or relocate the 3D HUD out of `ui/coverage.rs`; and align CUJ claims with wired UI actions.

---

### 7. Hardcoded Launcher Assumptions & Doc/Test Boundary Gaps — Severity: Nit
*   **Reviewer Lens:** `egm-zoom-out` (Auditors A & B)
*   **Affected Scope:** `Overview` (lines 9-17), `Detailed Implementation Plan §10` (lines 208-210), `Verification Plan` (lines 212-222)
*   **Discrepancy Description:** Plan §10 lists `run_photon_eda_3d.bat` as `(Create)` in a forward-looking plan written after implementation; `README.md` is out of date regarding the 4th `Layout & Multiphysics` tab in `sim_gui` and missing `ASCII` radix / `[Save]` button parity in `photon_eda_3d`; and the Verification Plan specifies exact hardcoded test counts with no automated GUI rendering or `photon_eda_3d` 3D-scene/layer tests.
*   **Rationale & Recommendation:** Update cross-crate feature matrix documentation (`README.md`) cleanly, drop static test-count assertions in favor of behavioral verification criteria, and treat target files accurately according to stage.
