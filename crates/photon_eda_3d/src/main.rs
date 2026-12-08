//! Photon-EDA 3D: Unified Photonic, Quantum, Physical CAD & IEEE 1800-2023 HDL Desktop Workbench.

mod app_state;
mod camera;
mod materials;
mod scenes;
mod ui;
mod worker;
mod workspace_paths;

use bevy::prelude::*;
use bevy::render::{pipelined_rendering::PipelinedRenderingPlugin, view::ExtractedWindows, Render, RenderApp, RenderSet};
use bevy::window::PrimaryWindow;
use bevy_egui::{EguiPlugin, EguiPostUpdateSet, EguiRenderOutput};
use bevy_panorbit_camera::PanOrbitCameraPlugin;
use clap::Parser;

#[derive(Parser, Debug)]
#[command(
    name = "photon_eda_3d",
    about = "Unified Offline Workbench for EDA, Photonics, Quantum & 2D/3D Physical CAD"
)]
struct CliArgs {
    /// Optional path to photon_eda.toml project manifest
    manifest: Option<String>,
    /// Optional layout file (.gds, .oas, .def, .lef) to load on startup
    #[arg(long)]
    layout: Option<String>,
    /// Optional custom SystemVerilog/Verilog DUT source (.sv / .v) for pure-electronics or custom runs
    #[arg(long)]
    hdl: Option<String>,
    /// Optional testbench SystemVerilog/Verilog source (.sv / .v) paired with --hdl
    #[arg(long)]
    tb: Option<String>,
    /// Start directly in built-in Pure Electronics AMBA APB protocol verification mode
    #[arg(long)]
    apb: bool,
    /// Initial color theme preset: black (dark obsidian) or white (light lab)
    #[arg(long, default_value = "black")]
    theme: String,
    /// Execute without opening the GPU desktop window (CI / batch mode)
    #[arg(long)]
    headless: bool,
    /// Run simulation for N nanoseconds on startup
    #[arg(long)]
    run_ns: Option<u64>,
    /// Batch workbench CLI commands to execute (repeatable)
    #[arg(long = "cmd")]
    commands: Vec<String>,
}

/// Clears queued egui paint jobs whenever the primary OS window is minimized or tiny
/// so stale scissor rectangles are never carried across minimize transitions.
fn clear_egui_when_minimized(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut egui_outputs: Query<&mut EguiRenderOutput>,
) {
    if !ui::primary_window_ready(&windows) {
        for mut out in &mut egui_outputs {
            out.paint_jobs.clear();
        }
    }
}

/// Keeps ExtractedWindow dimensions synchronized to the live wgpu SurfaceTexture size and
/// detaches swapchain views on minimized (1x1 / <8px) textures so RenderPass scissor rects never panic.
fn sanitize_minimized_render_windows(
    mut extracted_windows: ResMut<ExtractedWindows>,
    mut egui_outputs: Query<&mut EguiRenderOutput>,
) {
    let mut any_tiny = false;
    for win in extracted_windows.windows.values_mut() {
        if let Some(ref tex) = win.swap_chain_texture {
            let sz = tex.texture.size();
            if sz.width != win.physical_width || sz.height != win.physical_height {
                win.physical_width = sz.width.max(1);
                win.physical_height = sz.height.max(1);
            }
            if sz.width < 8 || sz.height < 8 {
                win.swap_chain_texture_view = None;
                any_tiny = true;
            }
        } else if win.physical_width < 8 || win.physical_height < 8 {
            win.swap_chain_texture_view = None;
            any_tiny = true;
        }
    }
    if any_tiny {
        for mut out in &mut egui_outputs {
            out.paint_jobs.clear();
        }
    }
}

fn main() {
    let cli = CliArgs::parse();
    let mut eda_state = app_state::EdaState::from_cli_args(
        cli.manifest.as_deref(),
        cli.layout.as_deref(),
        cli.hdl.as_deref(),
        cli.tb.as_deref(),
        cli.apb,
    );
    let mut ui_state = app_state::UiState::default();
    ui_state.theme_mode = ui::theme::parse_theme_arg(&cli.theme);

    if let Some(ns) = cli.run_ns {
        eda_state.run_ns(ns);
    }
    for cmd in &cli.commands {
        eda_state.exec_cli(cmd);
    }
    eda_state.flush_pending_workers_sync();

    if cli.headless {
        for line in &eda_state.transcript {
            println!("{line}");
        }
        return;
    }

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Photon-EDA 3D — Unified Electro-Photonic, Quantum & 2D/3D CAD Workbench".into(),
                    resolution: (1600_f32, 960_f32).into(),
                    ..default()
                }),
                ..default()
            })
            .disable::<PipelinedRenderingPlugin>(),
    )
    .add_plugins(EguiPlugin)
    .add_plugins(PanOrbitCameraPlugin)
    .insert_resource(eda_state)
    .insert_resource(ui_state)
    .init_resource::<worker::WorkerBridge>()
    .init_resource::<scenes::chip_layout::SceneAssetRegistry>()
    .add_systems(
        Startup,
        (
            camera::setup_camera,
            camera::setup_lighting,
            scenes::chip_layout::spawn_demo_chip,
        ),
    )
    .add_systems(
        Update,
        (
            (
                ui::menu_bar::menu_bar_system,
                ui::transcript::transcript_panel_system,
                ui::hierarchy::hierarchy_panel_system,
                ui::properties::properties_panel_system,
                ui::waveform::waveform_panel_system,
                ui::klayout_2d::klayout_2d_panel_system,
                ui::coverage::coverage_panel_system,
            )
                .chain(),
            camera::camera_preset_system,
            camera::sync_camera_theme_and_viewport_system,
            worker::worker_pump_system,
            scenes::sync_scene_mode_system,
            scenes::chip_layout::chip_scene_sync_system,
            scenes::chip_layout::layer_visibility_system,
            scenes::chip_layout::picking_and_flow_3d_system,
            scenes::chip_layout::heatmap_3d_overlay_system,
            scenes::die_stack::die_stack_3d_system,
            scenes::quantum_viz::quantum_3d_system,
        ),
    )
    .add_systems(
        PostUpdate,
        clear_egui_when_minimized.after(EguiPostUpdateSet::ProcessOutput),
    );

    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app.add_systems(
            Render,
            sanitize_minimized_render_windows.in_set(RenderSet::PrepareResources),
        );
    }

    app.run();
}
