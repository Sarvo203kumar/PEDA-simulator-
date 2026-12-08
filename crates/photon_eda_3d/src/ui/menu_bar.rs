//! Top Workbench Navigation Bar: Perspectives, 2D/3D Switcher, White/Black Theme,
//! Simulation Transport, Time Scrubber, Reduced Motion, and `Ctrl+K` Command Palette.

use crate::app_state::{
    BottomScopeTab, EdaState, Scene3dMode, TransformTool, UiState, ViewMode, WorkspaceTab,
};
use crate::ui::theme::{self, ThemeMode};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{self, RichText, Rounding, Stroke, Vec2};
use bevy_egui::EguiContexts;

fn apply_perspective_defaults(tab: WorkspaceTab, ui_state: &mut UiState) {
    ui_state.workspace_tab = tab;
    match tab {
        WorkspaceTab::Composite3d => {
            ui_state.view_mode = ViewMode::Split2d3d;
            ui_state.show_left_panel = true;
            ui_state.show_right_panel = true;
            ui_state.show_bottom_scope = true;
        }
        WorkspaceTab::HdlWaveform => {
            ui_state.show_bottom_scope = true;
            ui_state.bottom_tab = BottomScopeTab::Waveform;
        }
        WorkspaceTab::PhotonicQuantum => {
            ui_state.show_bottom_scope = true;
            ui_state.bottom_tab = BottomScopeTab::PhotonicPlots;
        }
        WorkspaceTab::PhysicalPdk => {
            ui_state.view_mode = ViewMode::Split2d3d;
            ui_state.show_left_panel = true;
            ui_state.show_right_panel = true;
        }
        WorkspaceTab::ResearchSignoff => {
            ui_state.show_bottom_scope = true;
            ui_state.bottom_tab = BottomScopeTab::ResearchGates;
        }
    }
}

pub fn menu_bar_system(
    mut contexts: EguiContexts,
    mut eda: ResMut<EdaState>,
    mut ui_state: ResMut<UiState>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    if !crate::ui::primary_window_ready(&windows) {
        return;
    }
    let ctx = contexts.ctx_mut();
    if !ui_state.theme_initialized || ui_state.last_applied_theme != Some(ui_state.theme_mode) {
        theme::apply_theme(ctx, ui_state.theme_mode);
        ui_state.theme_initialized = true;
        ui_state.last_applied_theme = Some(ui_state.theme_mode);
    }
    let pal = theme::palette(ui_state.theme_mode);

    // Global keyboard shortcuts: Ctrl+K / Ctrl+Shift+P Palette, Ctrl+Z Undo, Ctrl+Y Redo
    ctx.input(|i| {
        let cmd_palette_hit = (i.modifiers.ctrl && i.key_pressed(egui::Key::K))
            || (i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::P));
        if cmd_palette_hit {
            ui_state.command_palette_open = !ui_state.command_palette_open;
        }
        if ui_state.command_palette_open && i.key_pressed(egui::Key::Escape) {
            ui_state.command_palette_open = false;
        }
        if i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z) {
            eda.undo_layout_edit();
        }
        if (i.modifiers.ctrl && i.key_pressed(egui::Key::Y))
            || (i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::Z))
        {
            eda.redo_layout_edit();
        }
    });

    // Advance live co-sim when playing (bounded cleanly at testbench $finish)
    if eda.playing && ui_state.timeline_scrub_pct.is_none() {
        let finished = eda
            .ultra_engine
            .as_ref()
            .map(|e| e.finished)
            .unwrap_or(true);
        if finished {
            eda.playing = false;
        } else {
            eda.step_delta();
        }
    }

    egui::TopBottomPanel::top("top_toolbar")
        .frame(
            egui::Frame::none()
                .fill(pal.bg_panel)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .inner_margin(egui::Margin::symmetric(10.0, 6.0)),
        )
        .show(ctx, |ui| {
            // Strip 1: Brand, Perspectives, 2D/3D View Switcher, Black/White Theme, Command Palette, Panels
            ui.horizontal_wrapped(|ui| {
                egui::Frame::none()
                    .fill(pal.bg_selected)
                    .stroke(Stroke::new(1.0_f32, pal.cyan))
                    .rounding(Rounding::same(5.0))
                    .inner_margin(egui::Margin::symmetric(8.0, 3.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("PHOTON-EDA 3D")
                                .size(11.5)
                                .strong()
                                .color(pal.cyan),
                        );
                    });

                ui.label(
                    RichText::new(format!("{} | {}", eda.project_title, eda.manifest_label))
                        .size(10.5)
                        .color(pal.text_muted),
                );
                ui.separator();

                for tab in [
                    WorkspaceTab::Composite3d,
                    WorkspaceTab::HdlWaveform,
                    WorkspaceTab::PhotonicQuantum,
                    WorkspaceTab::PhysicalPdk,
                    WorkspaceTab::ResearchSignoff,
                ] {
                    let selected = ui_state.workspace_tab == tab;
                    let fill = if selected { pal.bg_selected } else { pal.bg_elevated };
                    let stroke = Stroke::new(1.0_f32, if selected { pal.cyan } else { pal.border_subtle });
                    let txt_color = if selected { pal.cyan } else { pal.text_secondary };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(tab.label()).size(10.5).color(txt_color))
                                .fill(fill)
                                .stroke(stroke)
                                .rounding(Rounding::same(5.0)),
                        )
                        .clicked()
                    {
                        apply_perspective_defaults(tab, &mut ui_state);
                    }
                }

                ui.separator();

                if ui
                    .button(
                        RichText::new(if ui_state.bottom_tab == BottomScopeTab::FsmViewer {
                            "FSM Active"
                        } else {
                            "FSM Graph"
                        })
                        .size(10.5)
                        .color(if ui_state.bottom_tab == BottomScopeTab::FsmViewer {
                            pal.amber
                        } else {
                            pal.cyan
                        }),
                    )
                    .on_hover_text("Inspect live RTL State Transition Diagram & transition coverage")
                    .clicked()
                {
                    ui_state.show_bottom_scope = true;
                    ui_state.bottom_tab = BottomScopeTab::FsmViewer;
                }

                if ui
                    .button(
                        RichText::new(if eda.electronics_only {
                            "APB Electronics"
                        } else {
                            "Try APB Code"
                        })
                        .size(10.5)
                        .color(pal.emerald),
                    )
                    .on_hover_text("Load Pure-Electronics AMBA APB Slave + Master TB + SVA + FSM")
                    .clicked()
                {
                    eda.load_apb_preset();
                    ui_state.selected_fsm = None;
                    ui_state.show_bottom_scope = true;
                    ui_state.bottom_tab = BottomScopeTab::FsmViewer;
                }

                // 2D KLayout / 3D Stack / Split Switcher
                for mode in [ViewMode::Split2d3d, ViewMode::Layout2D, ViewMode::Stack3D] {
                    let sel = ui_state.view_mode == mode;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(mode.label())
                                    .size(10.5)
                                    .color(if sel { pal.violet } else { pal.text_secondary }),
                            )
                            .fill(if sel { pal.bg_selected } else { pal.bg_elevated })
                            .stroke(Stroke::new(1.0_f32, if sel { pal.violet } else { pal.border_subtle }))
                            .rounding(Rounding::same(5.0)),
                        )
                        .clicked()
                    {
                        ui_state.view_mode = mode;
                    }
                }

                ui.separator();

                // White / Black Theme Toggle
                for mode in [ThemeMode::Black, ThemeMode::White] {
                    let sel = ui_state.theme_mode == mode;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if mode == ThemeMode::White { "White" } else { "Black" })
                                    .size(10.5)
                                    .color(if sel { pal.cyan } else { pal.text_secondary }),
                            )
                            .fill(if sel { pal.bg_selected } else { pal.bg_elevated })
                            .stroke(Stroke::new(1.0_f32, if sel { pal.cyan } else { pal.border_subtle }))
                            .rounding(Rounding::same(5.0)),
                        )
                        .on_hover_text("Switch whole UI, plots, 2D KLayout & 3D scene between Black & White themes")
                        .clicked()
                    {
                        ui_state.theme_mode = mode;
                        ui_state.canvas_bg_override = None;
                    }
                }

                if ui
                    .button(RichText::new("Cmd (Ctrl+K)").size(10.5).color(pal.amber))
                    .clicked()
                {
                    ui_state.command_palette_open = !ui_state.command_palette_open;
                }

                ui.separator();
                for (idx, lbl, active) in [
                    (0usize, "Hier", ui_state.show_left_panel),
                    (1usize, "Props", ui_state.show_right_panel),
                    (2usize, "Scope", ui_state.show_bottom_scope),
                    (3usize, "Log", ui_state.show_transcript),
                ] {
                    if ui
                        .add_sized(
                            Vec2::new(42_f32, 21_f32),
                            egui::Button::new(
                                RichText::new(lbl)
                                    .size(10.0)
                                    .color(if active { pal.cyan } else { pal.text_muted }),
                            )
                            .fill(if active { pal.bg_selected } else { pal.bg_input })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active { pal.blue } else { pal.border_subtle },
                            )),
                        )
                        .clicked()
                    {
                        match idx {
                            0 => ui_state.show_left_panel = !ui_state.show_left_panel,
                            1 => ui_state.show_right_panel = !ui_state.show_right_panel,
                            2 => ui_state.show_bottom_scope = !ui_state.show_bottom_scope,
                            _ => ui_state.show_transcript = !ui_state.show_transcript,
                        }
                    }
                }
            });

            ui.add_space(3.0);

            // Strip 2: UltraSim Transport, Wavepacket Flow Speed, Scrubber, Telemetry & Badges
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(RichText::new("Compile").size(10.5).color(pal.text_primary))
                    .on_hover_text("Compile active RTL / VHDL with frontend + UltraSimEngine")
                    .clicked()
                {
                    eda.compile_current_rtl(true);
                }

                if ui
                    .button(RichText::new("Step").size(10.5).color(pal.cyan))
                    .on_hover_text("Advance one half-cycle + electro-photonic co-sim step")
                    .clicked()
                {
                    ui_state.timeline_scrub_pct = None;
                    eda.step_delta();
                }

                if ui
                    .button(RichText::new("100 ns").size(10.5).color(pal.emerald))
                    .on_hover_text("Run UltraSim + Photonic bridge for 100 ns")
                    .clicked()
                {
                    ui_state.timeline_scrub_pct = None;
                    eda.run_ns(100);
                }

                if ui
                    .button(RichText::new("-All").size(10.5).color(pal.emerald))
                    .on_hover_text("Run until testbench $finish")
                    .clicked()
                {
                    ui_state.timeline_scrub_pct = None;
                    eda.run_until_finish();
                }

                let play_label = if eda.playing { "Pause" } else { "Play Flow" };
                let play_color = if eda.playing { pal.amber } else { pal.text_primary };
                if ui
                    .button(RichText::new(play_label).size(10.5).color(play_color))
                    .on_hover_text("Toggle live co-simulation & wavepacket signal flow")
                    .clicked()
                {
                    ui_state.timeline_scrub_pct = None;
                    eda.playing = !eda.playing;
                }

                if ui
                    .button(RichText::new("Reset").size(10.5).color(pal.text_secondary))
                    .clicked()
                {
                    ui_state.timeline_scrub_pct = None;
                    eda.restart();
                }

                ui.separator();
                ui.label(RichText::new("Flow:").size(10.0).color(pal.text_muted));
                for spd in [0.25_f32, 1.0_f32, 4.0_f32] {
                    let sel = (ui_state.flow_speed - spd).abs() < 0.05;
                    if ui
                        .selectable_label(sel, RichText::new(format!("{spd}x")).size(10.0))
                        .clicked()
                    {
                        ui_state.flow_speed = spd;
                    }
                }
                let mut scrub = ui_state.timeline_scrub_pct.unwrap_or(1.0);
                ui.label(RichText::new("Scrub:").size(10.0).color(pal.text_muted));
                if ui
                    .add(egui::Slider::new(&mut scrub, 0.0..=1.0).show_value(false))
                    .on_hover_text("Scrub historical wavepacket & trace cursor position")
                    .changed()
                {
                    eda.playing = false;
                    ui_state.timeline_scrub_pct = Some(scrub);
                    eda.scrub_timeline_to_pct(scrub);
                }

                if ui
                    .selectable_label(ui_state.reduced_motion, RichText::new("Reduced Motion").size(10.0))
                    .clicked()
                {
                    ui_state.reduced_motion = !ui_state.reduced_motion;
                }

                ui.separator();

                egui::Frame::none()
                    .fill(pal.bg_input)
                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                    .rounding(Rounding::same(4.0))
                    .inner_margin(egui::Margin::symmetric(8.0, 2.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("{:.2} ns | d{}", eda.sim_time_ns, eda.delta_cycle))
                                .size(10.5)
                                .monospace()
                                .color(pal.cyan),
                        );
                    });

                let (drc_text, drc_col) = if let Some(ref phys) = eda.physical_report {
                    if phys.drc_violations == 0 {
                        ("DRC CLEAN", pal.emerald)
                    } else {
                        ("DRC VIOL", pal.coral)
                    }
                } else if let Some(ref rep) = eda.workbench.physical_panel.last_drc {
                    if rep.is_clean {
                        ("DRC CLEAN", pal.emerald)
                    } else {
                        ("DRC VIOL", pal.coral)
                    }
                } else {
                    ("DRC N/R", pal.text_muted)
                };
                theme::status_pill(ui, drc_text, drc_col);

                let sva_total = eda.sva_assertions.len();
                let sva_fails: u64 = eda.sva_assertions.iter().map(|s| s.fail_count).sum();
                if sva_fails > 0 {
                    theme::status_pill(ui, &format!("SVA {sva_fails} FAIL"), pal.coral);
                } else {
                    theme::status_pill(ui, &format!("SVA {sva_total} OK"), pal.emerald);
                }
            });
        });

    if ui_state.command_palette_open {
        render_command_palette(ctx, &mut eda, &mut ui_state, &pal);
    }
}

fn render_command_palette(
    ctx: &egui::Context,
    eda: &mut EdaState,
    ui_state: &mut UiState,
    pal: &theme::ThemePalette,
) {
    let mut open = ui_state.command_palette_open;
    egui::Window::new("Command Palette (Ctrl+K)")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 88.0))
        .fixed_size(Vec2::new(440.0, 320.0))
        .show(ctx, |ui| {
            let resp = ui.add_sized(
                Vec2::new(ui.available_width(), 24.0),
                egui::TextEdit::singleline(&mut ui_state.command_palette_query)
                    .hint_text("Type action (e.g. white, klayout, qpu, uvm, undo, cli)..."),
            );
            resp.request_focus();
            ui.separator();

            let q = ui_state.command_palette_query.trim().to_ascii_lowercase();
            let items: Vec<(&str, &str)> = vec![
                ("preset_apb", "HDL Mode: Load Pure-Electronics AMBA APB (+FSM & SVA)"),
                ("preset_fifo", "HDL Mode: Load Electro-Photonic FIFO + QPU"),
                ("view_fsm", "View: Open Interactive FSM State Transition Diagram"),
                ("theme_white", "Theme: Switch to White Light Theme"),
                ("theme_black", "Theme: Switch to Black Obsidian Theme"),
                ("view_split", "View: Split 2D KLayout + 3D Stack"),
                ("view_2d", "View: Full 2D KLayout CAD Canvas"),
                ("view_3d", "View: Full 3D Chip Stack"),
                ("scene_chip", "3D Scene: Chip Layout & Thermal Terrain"),
                ("scene_3dic", "3D Scene: 3D-IC Die Stack & TSV Array"),
                ("scene_quantum", "3D Scene: Quantum Wigner Surface & Bloch Sphere"),
                ("tool_select", "CAD Tool: Select / Pan"),
                ("tool_move", "CAD Tool: Move Component XY (Grid Snapped)"),
                ("tool_ruler", "CAD Tool: DX / DY Ruler"),
                ("fit_2d", "CAD 2D: Fit View to Die Area"),
                ("undo", "CAD: Undo Placement Edit (Ctrl+Z)"),
                ("redo", "CAD: Redo Placement Edit (Ctrl+Y)"),
                ("qpu", "Quantum: Run Photonic QPU Suite (Fock+VQE+QAOA+Wigner)"),
                ("phys", "Physical: Run Thermal + IR-Drop + Litho + DRC + PEX"),
                ("uvm", "Verification: Run UVM 1.2 Phases + CRV Solver"),
                ("signoff", "Signoff: Run Pre-Silicon Gates G1-G8"),
                ("research", "Research: Run All Tracks R1-R4, R6-R9"),
                ("copy_cli", "Reproducibility: Copy Equivalent Headless CLI Command"),
            ];

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (action_id, label) in items {
                    if !q.is_empty() && !label.to_ascii_lowercase().contains(&q) {
                        continue;
                    }
                    if ui
                        .add_sized(
                            Vec2::new(ui.available_width(), 22.0),
                            egui::Button::new(RichText::new(label).size(11.0).color(pal.text_primary))
                                .fill(pal.bg_input),
                        )
                        .clicked()
                    {
                        match action_id {
                            "preset_apb" => {
                                eda.load_apb_preset();
                                ui_state.selected_fsm = None;
                                ui_state.show_bottom_scope = true;
                                ui_state.bottom_tab = BottomScopeTab::FsmViewer;
                            }
                            "preset_fifo" => {
                                eda.load_fifo_qpu_preset();
                                ui_state.selected_fsm = None;
                            }
                            "view_fsm" => {
                                ui_state.show_bottom_scope = true;
                                ui_state.bottom_tab = BottomScopeTab::FsmViewer;
                            }
                            "theme_white" => ui_state.theme_mode = ThemeMode::White,
                            "theme_black" => ui_state.theme_mode = ThemeMode::Black,
                            "view_split" => ui_state.view_mode = ViewMode::Split2d3d,
                            "view_2d" => ui_state.view_mode = ViewMode::Layout2D,
                            "view_3d" => ui_state.view_mode = ViewMode::Stack3D,
                            "scene_chip" => {
                                if ui_state.view_mode == ViewMode::Layout2D {
                                    ui_state.view_mode = ViewMode::Split2d3d;
                                }
                                ui_state.scene_3d_mode = Scene3dMode::Chip3D;
                            }
                            "scene_3dic" => {
                                if ui_state.view_mode == ViewMode::Layout2D {
                                    ui_state.view_mode = ViewMode::Split2d3d;
                                }
                                ui_state.scene_3d_mode = Scene3dMode::DieStack3D;
                            }
                            "scene_quantum" => {
                                if ui_state.view_mode == ViewMode::Layout2D {
                                    ui_state.view_mode = ViewMode::Split2d3d;
                                }
                                ui_state.scene_3d_mode = Scene3dMode::Quantum3D;
                            }
                            "tool_select" => ui_state.transform_tool = TransformTool::Select,
                            "tool_move" => ui_state.transform_tool = TransformTool::MoveXY,
                            "tool_ruler" => ui_state.transform_tool = TransformTool::Ruler,
                            "fit_2d" => ui_state.layout_2d_fit_req = true,
                            "undo" => {
                                eda.undo_layout_edit();
                            }
                            "redo" => {
                                eda.redo_layout_edit();
                            }
                            "qpu" => eda.queue_qpu_suite(ui_state.qpu_vqe_steps, ui_state.qpu_qaoa_layers),
                            "phys" => eda.queue_physical_analysis(),
                            "uvm" => eda.queue_uvm_and_crv(),
                            "signoff" => eda.queue_signoff(),
                            "research" => eda.queue_research("all"),
                            "copy_cli" => {
                                let cli = eda.equivalent_cli_command(ui_state.theme_mode);
                                ctx.copy_text(cli.clone());
                                eda.push_log(format!("[Clipboard] {cli}"));
                            }
                            _ => {}
                        }
                        ui_state.command_palette_open = false;
                    }
                }
            });
        });
    ui_state.command_palette_open = open;
}
