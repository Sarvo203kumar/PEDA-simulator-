# Obsidian Multi-Domain Simulator UI and Core Engine Integration

*   **Author:** saravana
*   **Status:** In Review
*   **Date:** 2026-11-27

--------------------------------------------------------------------------------

## Overview

This design defines the dark-mode instrumentation user interface and direct simulation engine wiring across the workspace's four GUI/workbench crates:

1.  **Figma Design System (`SZ4i1HRZaRvmPdQ6ImdNpW`)**: Shared dark Obsidian tokens (`Color`, `Spacing`, `Radii`, typography, and reusable components) across three starter pages covering component foundations, `photon_eda_3d`, `sim_gui`, and `unified_shell`.
2.  **3D Electro-Photonic and HDL Workbench (`crates/photon_eda_3d`)**: Bevy 0.15 + `bevy_egui` 0.32 docked desktop workbench integrating 3D GDSII layer extrusion, live thermal overlays, `UltraSimEngine`, `UnifiedWorkbench`, `ModeSolver2D`, and `HongOuMandelEngine`.
3.  **Standalone HDL Workbench (`crates/sim_gui`)**: Native Win32 (`CreateWindowExW` / GDI) QuestaSim workbench wired to real `UltraSimEngine` procedural simulation, `sva::SvaEngine`, Accellera UCIS coverage (`ucdb`), mixed-signal traces, and VCD/SAIF/UCDB export.
4.  **Unified Electro-Photonic Shell (`crates/unified_shell` & `crates/diff_photonic_gui`)**: Software framebuffer + Win32 host updated with matching Obsidian palette tokens, missing 5x7 font glyphs, progress bar drawing, and live phase-shifted MZI spectra (`phase_offset_rad`).

--------------------------------------------------------------------------------

## The Problem

Before this change, the simulator UIs suffered from three concrete gaps:

1.  **Disconnected Static Stubs**: `crates/photon_eda_3d` and `crates/sim_gui` rendered hardcoded demo square waves, static coverage numbers, and unreactive `sim_time_ns += 100.0` stubs rather than invoking the repository's real simulation kernels (`UltraSimEngine`, `ElectroPhotonicBridge`, `ModeSolver2D`, `HongOuMandelEngine`).
2.  **Broken Crate/Version Alignment**: `crates/photon_eda_3d/Cargo.toml` mixed `bevy = "0.15"` and `bevy_panorbit_camera = "0.22"` (which requires `bevy_egui = "0.32"` / `egui = "0.30"`) with `bevy_egui = "0.34"` (Bevy 0.16 / `egui = "0.31"`), preventing `photon_eda_3d` from compiling, and called nonexistent `GdsReader::read()` instead of `GdsReader::load_layout()`.
3.  **Visual Fragmentation and Missing Glyph Coverage**: Each simulator used ad-hoc colors, floating overlapping `egui::Window` panes occluding the 3D die viewport, Win32 light/washed backgrounds, and an incomplete 5x7 bitmap font in `crates/diff_photonic_gui/src/framebuffer.rs` that rendered checkerboard glyphs for brackets, punctuation, and underscores.

--------------------------------------------------------------------------------

## Goals

*   **G1 — Shared Obsidian Token Language**: Align surfaces, borders, text hierarchy, and domain semantic accents (`#0A0D14` canvas, `#111622` panel, `#181F2E` elevated, `#22D3EE` cyan, `#3B82F6` blue, `#34D399` emerald, `#FBBF24` amber, `#F87171` coral, `#A78BFA` violet) across Figma (`SZ4i1HRZaRvmPdQ6ImdNpW`), `photon_eda_3d`, `unified_shell`, `diff_photonic_gui`, and `sim_gui`.
*   **G2 — Live IEEE 1800-2023 Procedural Kernel Wiring**: Drive waveform capture, bus radix decoding, X/Z highlighting, `sva::SvaEngine` pass/fail/vacuous counters, Accellera UCIS coverage (`line`, `branch`, `toggle`, `fsm_state`, `fsm_trans`, `sva`), and VCD/SAIF/UCDB exports directly from `UltraSimEngine`.
*   **G3 — Interactive Electro-Photonic & 3D GDSII Integration**: Connect 16-bit DAC register controls (`dac_driver_top.heater_dac_0` / `heater_dac_1`) in `photon_eda_3d` and `unified_shell` to live MZI transmission (`T_bar`, `T_cross`), `ModeSolver2D` TE eigenmode fields, `HongOuMandelEngine` coincidence dips, Pdk DRC, `UnifiedSignoffEngine`, `ResearchEngine` tracks R1-R9, and dynamic 3D Bevy GDSII scene loading (`QpuMeshLayoutSynthesizer` QFT-4 QPU, workspace `.gds` files, or fallback SoC) with live thermal material coloring.
*   **G4 — Conflict-Free Docked Viewport Layout**: Replace floating `egui::Window` overlays in `photon_eda_3d` with ordered panel docking (`.chain()` system execution) and edge-anchored translucent viewport HUD overlays computed from `ctx.available_rect()`.
*   **G5 — Verifiable Offline Builds and Tests**: Ensure all four simulator GUI crates compile and pass automated tests offline in debug and release builds with launch batch scripts.

--------------------------------------------------------------------------------

## Non-Goals

*   **NG1 — GPU Raytracing / Custom WGSL Shaders**: Thermal and optical field views use Bevy `StandardMaterial` color/emissive modulation in 3D and `egui::Painter` / software framebuffer plotting in 2D rather than custom WGSL compute shaders for 3D field volume rendering.
*   **NG2 — Multi-Window OS Chrome or Docking Persistence**: Panel visibility toggles are runtime session state; saving layout geometry across process restarts is out of scope.
*   **NG3 — Merging `sim_gui` into `photon_eda_3d`**: Keeping `sim_gui` as a zero-dependency native Win32/GDI binary alongside `photon_eda_3d` (Bevy/GPU) and `photon_eda_gui` (Win32 + software framebuffer) preserves standalone HDL startup speed and headless CI testability.
*   **NG4 — Non-Starter Figma Multi-Mode Variables**: Due to Figma Starter plan limits (max 3 pages, 1 mode per variable collection), multi-theme variable modes (Light/High-Contrast) are out of scope.

--------------------------------------------------------------------------------

## Open Questions

*   **Question 1 — Async Worker Thread vs. Synchronous UI Updates for Heavy Solvers**: Long actions triggered from the UI (`Run Full Signoff G1-G8`, `Run All Research R1-R9`, or `Synthesize QFT-4`) currently run synchronously inside Bevy `Update` systems (`EdaState::run_signoff`, `EdaState::run_research`, `EdaState::run_qft4_qpu`), which stalls UI frames while executing multi-second numerical solvers. Should these be moved to background worker tasks communicating over crossbeam channels with a progress indicator?
*   **Question 2 — Unbounded Time-Series Trace Growth**: `EdaState::sample_engine_state` appends digital and analog points into `Vec` buffers (`TraceEntry::samples`, `TraceEntry::analog_samples`) without a ring-buffer cap (unlike `CoSimTraceRecorder::max_samples`). Should `photon_eda_3d` enforce a rolling sample budget or decimation pyramid for microsecond-scale simulations?
*   **Question 3 — Font Parity (`IBM Plex Sans` / `IBM Plex Mono`)**: The Figma specification defines `IBM Plex Sans` and `IBM Plex Mono`, whereas `photon_eda_3d/src/ui/theme.rs` configures `egui` default built-in fonts (`FontFamily::Proportional` and `FontFamily::Monospace`). Should `.ttf` font assets be embedded via `include_bytes!` to guarantee exact metric parity?
*   **Question 4 — Dual 2D Spectrum Plot Implementations**: MZI spectral sweep rendering exists both in software framebuffer form ([diff_photonic_gui/src/plot_view.rs](file:///d:/reverse%20engineering%20data/crates/diff_photonic_gui/src/plot_view.rs)) and natively in `egui::Painter` ([photon_eda_3d/src/ui/waveform.rs](file:///d:/reverse%20engineering%20data/crates/photon_eda_3d/src/ui/waveform.rs)). Should shared optical curve evaluation helpers live in a pure-math helper crate/module to prevent formula drift between the two renderers?

--------------------------------------------------------------------------------

## Critical User Journeys (CUJs)

### CUJ 1: SystemVerilog Compilation, Live Waveform Inspection & Verification Export (`sim_gui` & `photon_eda_3d`)

*   **Given**: The user opens `sim_gui.exe` or `photon_eda_3d.exe` with default `fifo_controller.sv` and `tb_fifo_controller.sv` loaded.
*   **When**: The user edits RTL in the source tab, clicks `Compile` (or executes `compile` / `run 100ns` / `run -all`), scrubs cursor `C1` / `M2`, switches radix (`HEX` / `DEC` / `BIN`), and runs `export_vcd`, `export_saif`, or `export_ucdb`.
*   **Then**: `UltraSimEngine::from_sources` elaborates the SystemVerilog source, advances simulation timestamps in picosecond/nanosecond steps up to `$finish` (`495.00 ns`, verifying `dut.rdata == 0xF5555552`), updates live SVA pass/fail badges and UCDB coverage progress bars, renders 4-state digital (0/1/X/Z) and bus waveforms, and writes standard VCD/SAIF/UCDB files into `work/`.

### CUJ 2: Electro-Photonic DAC Tuning, Live 3D GDSII Inspection & Optical Plots (`photon_eda_3d` & `unified_shell`)

*   **Given**: The user opens `photon_eda_3d.exe` initialized with `examples/photonic_qpu_with_cmos_driver/photon_eda.toml` (`dac_driver_top`).
*   **When**: The user adjusts `HEATER_DAC_0` / `HEATER_DAC_1` sliders (`0..65535`) or types `set_dac 0 32768`, switches the 3D GDSII scene selector (`Synthesized QFT-4 QPU`, `native_rust_photonic_qpu.gds`, `pennylane_photonic_qpu.gds`, `work/production_soc_layout.gds`, etc.), toggles `Thermal Heatmap`, or opens the `Photonic & Quantum` scope tab.
*   **Then**: `UnifiedWorkbench` propagates the DAC code through `ElectroPhotonicBridge` to recompute heater voltages, thermo-optic phase shifts (`phi0`, `phi1`), `T_bar` / `T_cross`, `HongOuMandelEngine` coincidence curves, and `ModeSolver2D` TE00 confinement plots; `chip_scene_sync_system` updates Bevy PBR emissive/thermal colors or re-extrudes GDSII `Box2D` and `Polygon` geometry normalized into `TARGET_WORLD_SPAN = 10.5` world units.

### CUJ 3: Closed-Loop Unitary QPU Synthesis & Multi-Physics Tapeout Signoff (`photon_eda_3d` & `unified_shell`)

*   **Given**: An active `UnifiedWorkbench` session in either `photon_eda_3d` or `photon_eda_gui`.
*   **When**: The user triggers `Verify VJP Loop`, `Synthesize QFT-4`, `Run PDK DRC`, `Full Signoff G1-G8`, or `Research R1-R9`.
*   **Then**: The underlying solver computes optimized DAC codes, calibrated unitary fidelity, foundry PDK DRC results, and tapeout gate outcomes; when QFT-4 synthesis runs in `photon_eda_3d`, `gds_reload_requested` re-renders the synthesized Clements QPU mesh in the 3D Bevy viewport and prints solver summaries to the transcript.

--------------------------------------------------------------------------------

## Technical Plan (Architecture)

```text
+------------------------------------------------------------------------------+
| Figma Design Spec (SZ4i1HRZaRvmPdQ6ImdNpW: Color, Spacing, Radii, Text)      |
+--------------------------------------+---------------------------------------+
                                       | Shared Obsidian Palette (#0A0D14 .. #A78BFA)
         +-----------------------------+-----------------------------+
         |                             |                             |
         v                             v                             v
+--------------------+     +-----------------------+     +--------------------+
| sim_gui (Win32)    |     | photon_eda_3d (Bevy)  |     | unified_shell      |
| - SimCoordinator   |     | - EdaState / UiState  |     | + diff_photonic_gui|
| - Dark GDI panes   |     | - Docked egui panels  |     | - Win32 + RGBA FB  |
| - Wave + SVA/UCIS  |     | - Bevy PBR 3D GDSII   |     | - Live MZI phase   |
+---------+----------+     +--+--------+--------+--+     +---------+----------+
          |                   |        |        |                  |
          v                   v        |        v                  v
+----------------------------------+   |   +-----------------------------------+
| ultra_sim::UltraSimEngine        |   |   | unified_shell::UnifiedWorkbench   |
| - compile_sv_source / run_until  |   |   | - ElectroPhotonicBridge           |
| - SvaEngine + UcisDatabase       |   |   | - ClosedLoopVerifier (VJP/QFT-4)  |
| - VCD / SAIF / UCDB exporters    |   |   | - PhysicalMultiphysicsEngine      |
+----------------------------------+   |   | - UnifiedSignoffEngine (G1-G8)    |
                                       |   | - ResearchEngine (R1-R9)          |
                                       |   +-----------------------------------+
                                       v
         +--------------------------------------------------------+
         | Direct Photonic & Layout Crates                        |
         | - diff_photonic_solvers::ModeSolver2D                  |
         | - diff_photonic_quantum::{ClementsMesh,                |
         |     HongOuMandelEngine}                                |
         | - diff_photonic_pdk::{PhotonicPdk,                     |
         |     QpuMeshLayoutSynthesizer}                          |
         | - layout_sim::io::GdsReader                            |
         +--------------------------------------------------------+
```

### Architectural Invariants

1.  **Consistent Panel Docking Order**: `crates/photon_eda_3d/src/main.rs` chains the six UI systems in deterministic order (`menu_bar_system` -> `transcript_panel_system` -> `hierarchy_panel_system` -> `properties_panel_system` -> `waveform_panel_system` -> `coverage_panel_system`) so outer top/bottom/side docks reserve space before the lower-center scope and center 3D HUD overlays (`ctx.available_rect()`).
2.  **Egui Input Isolation**: Enabling `bevy_panorbit_camera = { version = "0.22", features = ["bevy_egui"] }` prevents right/middle/scroll camera gestures from orbiting the 3D die while dragging sliders, editing SystemVerilog, or scrubbing waveform cursors inside `egui`.
3.  **Matching Coordinate Normalization**: Any GDSII hierarchy loaded via `GdsReader::load_layout()` computes the top cell bounding box and scales/centers vertices around `(0, 0)` into `TARGET_WORLD_SPAN = 10.5` world units, capped at `MAX_SHAPES = 3500` Bevy mesh entities to avoid unbounded GPU spawn stalls.
4.  **Canonical Register Binding**: `EdaState` reads DAC codes using `{top_module}.heater_dac_{0|1}` matching `UnifiedWorkbench::execute_command("set_dac ...")`, preventing UI slider state resets on refresh.

--------------------------------------------------------------------------------

## Alternatives Considered

### Alternative A: Electron / Tauri WebView Frontend Communicating Over HTTP/IPC

*   **Pros**: Full CSS/HTML styling parity with Figma CSS exports; native web fonts (`IBM Plex`) without manual Rust bundling; web charting libraries.
*   **Cons**: Duplicates state serialization across JSON/WebSocket boundaries on every nanosecond simulation tick; introduces Chromium/Node runtime weight; splits 3D CAD rendering (Three.js/WebGL) away from the native Rust `layout_sim` memory structures.
*   **Reason for Rejection**: Rejected by author (technical rationale: the repository already invested in native Rust UI targets—Bevy 0.15 + Win32 GDI + `diff_photonic_gui` framebuffer—and in-process engine execution eliminates serialization overhead while keeping offline self-contained executables).

### Alternative B: Rewrite All Simulators Inside a Single Bevy Executable

*   **Pros**: Eliminates palette/glyph synchronization across `sim_gui`, `unified_shell`, and `photon_eda_3d`.
*   **Cons**: Forces GPU/Bevy initialization latency (`> 50 MB` binary, wgpu context startup) onto quick standalone RTL waveform checks and software-rendered CI tests (`diff_photonic_gui` headless PixelBuffer tests).
*   **Reason for Rejection**: Rejected by author (technical rationale: users requested preserving `sim_gui` (`1`), `photon_eda_3d` (`3`), and `unified_shell` (`4`) as distinct targets sharing visual tokens and core engines).

### Alternative C: Keep Floating `egui::Window` Overlays and Mock Traces Inside `photon_eda_3d`

*   **Pros**: Zero changes needed to Bevy dependencies (`egui_extras` removal or `bevy_egui` downgrade) or panel geometry.
*   **Cons**: Pre-existing `Cargo.toml` (`bevy 0.15` + `bevy_egui 0.34`) failed to compile, floating `Waveform`/`Coverage` windows covered the 3D die viewport, and fake synthetic sine waves misled verification users.
*   **Reason for Rejection**: Rejected by author (fails core functionality and real engine integration goals).

--------------------------------------------------------------------------------

## Non-Functional Requirements

*   **Performance & Latency**:
    *   3D entity spawning is capped at `MAX_SHAPES = 3500` in [crates/photon_eda_3d/src/scenes/chip_layout.rs](file:///d:/reverse%20engineering%20data/crates/photon_eda_3d/src/scenes/chip_layout.rs) so large GDSII layouts remain interactive.
    *   Waveform sampling advances in `1_000 ps` (1 ns) increments in `run_ns`, capped at `2000 ns` per button invocation.
    *   Known limitation: Heavy signoff (`run_signoff`) and research (`run_research`) invocations block the Bevy render thread synchronously while computing (tracked in Open Question 1).
*   **Security & Evidence Integrity**:
    *   All analysis flows read RTL, `.toml` manifests, and `.gds` files non-destructively; artifacts are written only on explicit export or simulation VCD/SAIF/UCDB actions inside `work/`.
    *   Build and test workflows execute cleanly with `--offline` after Cargo crate caching.

--------------------------------------------------------------------------------

## Detailed Implementation Plan

### Target Files to Create/Modify

#### 1. `Cargo.toml` (Modify)
*   **Type / Scope**: Workspace Manifest
*   **Changes**: Include `"crates/photon_eda_3d"` in `workspace.members` and expose `unified_shell` and `diff_photonic_gui` under `[workspace.dependencies]`.

#### 2. `crates/photon_eda_3d/Cargo.toml` (Modify)
*   **Type / Scope**: Package Manifest
*   **Changes**: Align `bevy = "0.15"`, `bevy_egui = "0.32"`, and `bevy_panorbit_camera = { version = "0.22", features = ["bevy_egui"] }`; remove unused `egui_extras` and `frontend` direct dependencies; add workspace crates `ultra_sim`, `sva`, `electro_photonic_bridge`, `diff_photonic_core`, `diff_photonic_solvers`, `diff_photonic_quantum`, `diff_photonic_pdk`, `unified_shell`, `diff_photonic_gui`.

#### 3. `crates/photon_eda_3d/src/main.rs` (Modify)
*   **Type / Scope**: Bevy Application Entrypoint
*   **Changes**: Configure `1600x960` primary window (`_f32` typed), attach `EguiPlugin` and `PanOrbitCameraPlugin`, schedule ordered `.chain()` UI systems alongside `camera::camera_preset_system`, `scenes::chip_layout::chip_scene_sync_system`, and `scenes::chip_layout::layer_visibility_system`.

#### 4. `crates/photon_eda_3d/src/app_state.rs` (Modify)
*   **Type / Scope**: Simulator Coordinator Resource & Unit Tests
*   **Changes**: Define `WorkspaceTab`, `BottomScopeTab`, `CameraPreset`, `WaveRadix`, `GdsSceneSource`, `GdsStats`, `TraceEntry` (digital 4-state + analog), `SvaEntry`, `CoverageEntry`, `EdaState`, and `UiState`. Bind `UnifiedWorkbench`, `UltraSimEngine` (embedding `fifo_controller.sv` + `tb_fifo_controller.sv` fallback), `ModeSolver2D`, `HongOuMandelEngine`, and `QpuMeshLayoutSynthesizer`; implement `read_dac_codes` resolving `{top_module}.heater_dac_{0|1}`, `exec_cli`, and unit tests (`test_eda_state_real_engines_bootstrap_and_step`, `test_eda_state_closed_loop_and_cli`).

#### 5. `crates/photon_eda_3d/src/materials.rs` & `crates/photon_eda_3d/src/camera.rs` (Modify)
*   **Type / Scope**: 3D PBR Materials & Orbit Camera Systems
*   **Changes**: Define `LAYER_PALETTE` entries (`0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 13, 21, 68`), `build_layer_material(layer_id, thermal_overlay, thermal_intensity)` modulating TiN heaters and silicon waveguides thermally, `ClearColor(Color::srgb_u8(10, 13, 20))`, and `camera_preset_system` applying `Iso3D`, `Top2D`, `CrossSection`, and `Reset` transitions to `PanOrbitCamera`.

#### 6. `crates/photon_eda_3d/src/scenes/chip_layout.rs` (Modify)
*   **Type / Scope**: Dynamic 3D GDSII Extruder
*   **Changes**: Fix `GdsReader::new(&bytes[..]).load_layout()` and `inst.transform.displacement.{x,y}`; add `chip_scene_sync_system` for in-memory synthesized QFT-4 GDSII, workspace `.gds` files, or fallback SoC extrusion with `TARGET_WORLD_SPAN = 10.5` normalization, `MAX_SHAPES = 3500` entity budget, and live thermal material updates.

#### 7. `crates/photon_eda_3d/src/ui/{mod.rs,theme.rs,menu_bar.rs,hierarchy.rs,properties.rs,waveform.rs,coverage.rs,transcript.rs}` (Create/Modify)
*   **Type / Scope**: Obsidian `egui` Inspector, Scope, Photonic Plotter & HUD
*   **Changes**:
    *   `ui/theme.rs`: Shared Obsidian `Color32` palette constants, `apply_obsidian_theme`, `section_header`, `status_pill`, `card_frame`, `well_frame`, and `metric_bar`.
    *   `ui/menu_bar.rs`: Workspace mode tabs, `Compile`/`Step`/`100 ns`/`-All`/`Play`/`Reset` transport, clock pill, `DRC`/`SVA` status badges, and dock toggles.
    *   `ui/hierarchy.rs`: 3D PBR layer toggles, hierarchical RTL+QPU tree, and live net watch rows.
    *   `ui/properties.rs`: Inspector card, `HEATER_DAC_0`/`1` sliders and steppers, Bar/Cross metrics, closed-loop/QFT-4/DRC/Thermal/Signoff actions, UCIS bars, and SVA monitor.
    *   `ui/waveform.rs`: Docked 4-tab scope (`Waveform (UltraSim)` with C1/M2 markers + radix + analog traces; `Photonic & Quantum` with MZI spectrum + TE00 heatmap + HOM dip; `RTL Source (.sv)` editor + compile button; `Research R1-R9 & Signoff`).
    *   `ui/coverage.rs`: Viewport-aware center 3D HUD overlays (`ctx.available_rect()`) for GDSII source dropdown, thermal toggle, camera presets, and telemetry strip.
    *   `ui/transcript.rs`: Color-classified log view and interactive `PHOTON-EDA >` CLI input.

#### 8. `crates/sim_gui/{Cargo.toml,src/sim_bridge.rs,src/main.rs,src/layout_view.rs}` (Modify)
*   **Type / Scope**: Standalone Win32 QuestaSim Workbench
*   **Changes**: Wire `SimCoordinator` in `sim_bridge.rs` to `ultra_sim`, `sva`, and `coverage` crates (`init_default_testbench`, `compile_sv_source`, `step_delta`, `run_ns`, `export_vcd_to`, `export_saif_to`, `export_ucdb_to`) with test `test_sim_coordinator_runs_real_ultra_sim_engine`; apply Obsidian dark colors and Win32 dark control brushing across `main.rs` and `layout_view.rs`.

#### 9. `crates/diff_photonic_gui/src/{color.rs,framebuffer.rs,workbench.rs}` & `crates/unified_shell/src/{panels.rs,workbench.rs,win32_host.rs}` (Modify)
*   **Type / Scope**: Unified Desktop Photonic/Multiphysics Shell & Software Framebuffer
*   **Changes**: Update `Rgba` Obsidian tokens; extend 5x7 glyph bitmap coverage in `framebuffer.rs` (`[`, `]`, `_`, `,`, `;`, `|`, `!`, `?`, `*`, `&`, `'`, `"`, `#`, `@`, `<`); wire `PhotonicWorkbench::phase_offset_rad` from `PhotonicPanel::update_from_cosim` for live phase-shifted spectrum plots; update Win32 dark brushes/text colors in `win32_host.rs`.

#### 10. `run_photon_eda_3d.bat` (Create)
*   **Type / Scope**: Windows Launch Script
*   **Changes**: Launch `target\release\photon_eda_3d.exe` (with debug fallback).

### Verification Plan

*   **Compilation & Release Build**:
    *   `cargo check -p photon_eda_3d -p unified_shell -p diff_photonic_gui -p sim_gui --offline --tests`
    *   `cargo build --release -p sim_gui -p unified_shell -p photon_eda_3d --offline`
*   **Unit & Cross-Domain Integration Tests**:
    *   `cargo test -p sim_gui -p diff_photonic_gui -p unified_shell -p photon_eda_3d --offline`
    *   Verify passing execution across `sim_gui` (1 unit test verifying `dut.rdata == 0xF5555552` and `$finish`), `diff_photonic_gui` (5 GUI/plot tests), `photon_eda_3d` (2 real-engine coordinator & CLI/DAC tests), and `unified_shell` (15 `cross_domain_integration_test` cases).
*   **Interactive Visual Checks**:
    *   Verify Figma component & workbench boards visually (`SZ4i1HRZaRvmPdQ6ImdNpW`, 3 pages).
    *   Verify desktop binary launch paths ([run_gui.bat](file:///d:/reverse%20engineering%20data/run_gui.bat), [run_photon_eda_gui.bat](file:///d:/reverse%20engineering%20data/run_photon_eda_gui.bat), [run_photon_eda_3d.bat](file:///d:/reverse%20engineering%20data/run_photon_eda_3d.bat)).

--------------------------------------------------------------------------------

*Drafted with EGM*
