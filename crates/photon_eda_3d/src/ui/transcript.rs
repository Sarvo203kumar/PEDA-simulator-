//! Bottom Dock: Engine Transcript & Interactive `PHOTON-EDA >` Command Bar (Theme-Adaptive).

use crate::app_state::{EdaState, UiState};
use crate::ui::theme;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{self, Color32, RichText, Rounding, Stroke};
use bevy_egui::EguiContexts;

pub fn transcript_panel_system(
    mut contexts: EguiContexts,
    mut eda: ResMut<EdaState>,
    ui_state: Res<UiState>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    if !ui_state.show_transcript || !crate::ui::primary_window_ready(&windows) {
        return;
    }

    let ctx = contexts.ctx_mut();
    let pal = theme::palette(ui_state.theme_mode);

    egui::TopBottomPanel::bottom("transcript_bottom_dock")
        .resizable(true)
        .default_height(126.0)
        .min_height(84.0)
        .max_height(260.0)
        .frame(
            egui::Frame::none()
                .fill(pal.bg_panel)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .inner_margin(egui::Margin::symmetric(10.0, 6.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("TRANSCRIPT & CONSOLE")
                        .size(10.5)
                        .strong()
                        .color(pal.text_muted),
                );
                ui.add_space(6.0);

                for (label, cmd, col) in [
                    ("ultra", "ultra", pal.cyan),
                    ("qft4 qpu", "verify_qpu qft4", pal.violet),
                    ("phys/drc", "phys", pal.emerald),
                    ("uvm+crv", "crv", pal.violet),
                    ("vcd", "export_vcd", pal.blue),
                    ("ucdb", "export_ucdb", pal.blue),
                    ("research", "research all", pal.amber),
                ] {
                    if ui
                        .add(
                            egui::Button::new(RichText::new(label).size(10.0).color(col))
                                .fill(pal.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                .rounding(Rounding::same(4.0)),
                        )
                        .clicked()
                    {
                        eda.exec_cli(cmd);
                        eda.flush_pending_workers_sync();
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button(RichText::new("Clear").size(10.0).color(pal.text_muted))
                        .clicked()
                    {
                        eda.transcript.clear();
                    }
                    let ev = eda
                        .ultra_engine
                        .as_ref()
                        .map(|e| e.total_events_executed)
                        .unwrap_or(0);
                    theme::status_pill(ui, &format!("EVENTS: {ev} | SHA-256"), pal.cyan);
                });
            });

            ui.add_space(4.0);

            let log_h = (ui.available_height() - 28.0).max(32.0);
            theme::well_frame_p(&pal).show(ui, |ui| {
                ui.set_min_height(log_h);
                egui::ScrollArea::vertical()
                    .id_salt("transcript_lines_scroll")
                    .max_height(log_h)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &eda.transcript {
                            let col = classify_log_color(line, &pal);
                            ui.label(
                                RichText::new(line)
                                    .size(11.0)
                                    .monospace()
                                    .color(col),
                            );
                        }
                    });
            });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("PHOTON-EDA >")
                        .size(11.0)
                        .monospace()
                        .strong()
                        .color(pal.cyan),
                );
                let resp = ui.add_sized(
                    [ui.available_width() - 62.0, 22.0],
                    egui::TextEdit::singleline(&mut eda.cli_input)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("compile | run 100ns | set_dac 0 32768 | phys | uvm | crv | vhdl | qpu | signoff | gds native"),
                );
                let run_clicked = ui
                    .button(RichText::new("Run").size(11.0).color(pal.cyan))
                    .clicked();
                let enter_pressed =
                    resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if run_clicked || enter_pressed {
                    let cmd = std::mem::take(&mut eda.cli_input);
                    eda.exec_cli(&cmd);
                    eda.flush_pending_workers_sync();
                    resp.request_focus();
                }
            });
        });
}

fn classify_log_color(line: &str, pal: &theme::ThemePalette) -> Color32 {
    if line.contains("ERROR") || line.contains("FAIL") || line.contains("VIOL") {
        pal.coral
    } else if line.contains("WARN") || line.contains("TIMING") {
        pal.amber
    } else if line.contains("PASS") || line.contains("CLEAN") || line.contains("$finish") || line.contains("verified") {
        pal.emerald
    } else if line.starts_with("PHOTON-EDA >") {
        pal.cyan
    } else {
        pal.text_secondary
    }
}
