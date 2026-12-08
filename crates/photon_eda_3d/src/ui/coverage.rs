//! Non-overlapping 3D Viewport HUD bounded cleanly to the active 3D sub-viewport rect.

use crate::app_state::{
    CameraPreset, EdaState, GdsSceneSource, HeatmapKind, Scene3dMode, TransformTool, UiState,
};
use crate::ui::theme;
use crate::worker::WorkerBridge;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{self, Color32, Margin, RichText, Rounding, Stroke};
use bevy_egui::EguiContexts;

pub fn coverage_panel_system(
    mut contexts: EguiContexts,
    mut eda: ResMut<EdaState>,
    mut ui_state: ResMut<UiState>,
    mut worker: ResMut<WorkerBridge>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    if !crate::ui::primary_window_ready(&windows) {
        return;
    }
    let Some([vx0, vy0, vx1, vy1]) = ui_state.viewport_3d_rect else {
        return; // Full 2D KLayout mode active; keep HUD off the 2D CAD canvas
    };
    let vp = egui::Rect::from_min_max(egui::pos2(vx0, vy0), egui::pos2(vx1, vy1));
    if vp.width() < 200.0 || vp.height() < 110.0 {
        return;
    }

    let ctx = contexts.ctx_mut();
    let pal = theme::palette(ui_state.theme_mode);
    let hud_frame = egui::Frame::none()
        .fill(pal.hud_fill)
        .stroke(Stroke::new(1.0_f32, pal.border_strong))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(8.0, 4.0));

    // Top 3D Viewport Bar bounded cleanly inside [vx0..vx1] so nothing ever overlaps across sub-widths
    egui::Area::new(egui::Id::new("viewport_hud_top"))
        .fixed_pos(egui::pos2(vp.min.x + 10.0, vp.min.y + 8.0))
        .show(ctx, |ui| {
            ui.set_max_width((vp.width() - 20.0).max(160.0));
            hud_frame.show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for sm in [Scene3dMode::Chip3D, Scene3dMode::DieStack3D, Scene3dMode::Quantum3D] {
                        let sel = ui_state.scene_3d_mode == sm;
                        if ui
                            .selectable_label(
                                sel,
                                RichText::new(sm.label())
                                    .size(10.0)
                                    .strong()
                                    .color(if sel { pal.cyan } else { pal.text_muted }),
                            )
                            .clicked()
                        {
                            ui_state.scene_3d_mode = sm;
                        }
                    }
                    ui.separator();

                    if ui_state.scene_3d_mode == Scene3dMode::Chip3D {
                        ui.label(
                            RichText::new("LAYOUT:")
                                .size(10.0)
                                .strong()
                                .color(pal.text_muted),
                        );
                        let cur_lbl = eda.gds_source.label();
                        egui::ComboBox::from_id_salt("gds_source_combo")
                            .width(165.0)
                            .selected_text(RichText::new(&cur_lbl).size(10.0).color(pal.cyan))
                            .show_ui(ui, |ui| {
                                let choices = [
                                    GdsSceneSource::SynthesizedQft4Qpu,
                                    GdsSceneSource::WorkspaceFile("native_rust_photonic_qpu.gds".into()),
                                    GdsSceneSource::WorkspaceFile("pennylane_photonic_qpu.gds".into()),
                                    GdsSceneSource::WorkspaceFile("photonic_qpu_chip.gds".into()),
                                    GdsSceneSource::WorkspaceFile("work/production_soc_layout.gds".into()),
                                    GdsSceneSource::WorkspaceFile(
                                        "crates/diff_photonic_pdk/target/clements_4x4_qpu.gds".into(),
                                    ),
                                    GdsSceneSource::DemoSoc,
                                ];
                                for src in choices {
                                    let label = src.label();
                                    if ui
                                        .selectable_label(
                                            eda.gds_source == src,
                                            RichText::new(&label).size(10.5),
                                        )
                                        .clicked()
                                    {
                                        eda.gds_source = src;
                                        eda.gds_reload_requested = true;
                                    }
                                }
                            });

                        let therm_col = if eda.thermal_overlay_active {
                            pal.amber
                        } else {
                            pal.text_secondary
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Thermal").size(10.0).color(therm_col))
                                    .fill(if eda.thermal_overlay_active {
                                        Color32::from_rgba_unmultiplied(pal.amber.r(), pal.amber.g(), pal.amber.b(), 36)
                                    } else {
                                        pal.bg_input
                                    }),
                            )
                            .clicked()
                        {
                            eda.toggle_thermal();
                        }

                        // 3D Hold/Move Mode Quick Pill
                        for (t, l) in [
                            (TransformTool::Select, "Pick"),
                            (TransformTool::MoveXY, "Hold/Move"),
                        ] {
                            let sel = ui_state.transform_tool == t;
                            if ui
                                .selectable_label(
                                    sel,
                                    RichText::new(l).size(10.0).color(if sel { pal.emerald } else { pal.text_primary }),
                                )
                                .clicked()
                            {
                                ui_state.transform_tool = t;
                            }
                        }

                        ui.separator();
                    }
                    for (preset, lbl) in [
                        (CameraPreset::Iso3D, "Iso"),
                        (CameraPreset::Top2D, "Top"),
                        (CameraPreset::CrossSection, "Cross"),
                        (CameraPreset::Reset, "Reset"),
                    ] {
                        if ui
                            .small_button(RichText::new(lbl).size(10.0).color(pal.text_primary))
                            .clicked()
                        {
                            ui_state.camera_preset_req = Some(preset);
                        }
                    }
                });
            });
        });

    // Bottom 3D Viewport Telemetry Bar
    if vp.height() > 140.0 {
        let t_bar = eda.current_bar_transmission();
        let t_cross = eda.current_cross_transmission();
        let peak_t = eda.current_peak_temp_c();
        let pex_ps = eda.current_pex_delay_ps();
        egui::Area::new(egui::Id::new("viewport_hud_bottom"))
            .fixed_pos(egui::pos2(vp.min.x + 10.0, vp.max.y - 34.0))
            .show(ctx, |ui| {
                ui.set_max_width((vp.width() - 20.0).max(160.0));
                hud_frame.show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(job) = worker.active_jobs.first() {
                            let ms = job.started_at.elapsed().as_millis();
                            theme::status_pill(
                                ui,
                                &format!("Running {} ({} ms)", job.label, ms),
                                pal.amber,
                            );
                            if ui
                                .small_button(RichText::new("Cancel").size(10.0).color(pal.coral))
                                .clicked()
                            {
                                worker.cancel_all();
                                eda.push_log("[Worker] Cancelled active background solver.");
                            }
                        } else if eda.active_heatmap != HeatmapKind::None {
                            theme::status_pill(
                                ui,
                                &format!("Map: {}", eda.active_heatmap.label()),
                                pal.violet,
                            );
                        }
                        ui.label(
                            RichText::new(format!(
                                "T_bar {:.3} | T_cross {:.3} | Peak {:.1} C | PEX {:.1} ps | Shapes {} | LMB Pick / RMB Orbit",
                                t_bar,
                                t_cross,
                                peak_t,
                                pex_ps,
                                eda.gds_stats.box_count + eda.gds_stats.polygon_count
                            ))
                            .size(10.0)
                            .monospace()
                            .color(pal.text_secondary),
                        );
                    });
                });
            });
    }
}
