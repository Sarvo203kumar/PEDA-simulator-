//! Right Obsidian Dock: Selected Object Inspector, Electro-Photonic DAC Control,
//! Closed-Loop / Physical / QPU Actions, Accellera UCIS Coverage, and SVA Assertions.

use crate::app_state::{DiagnosticSeverity, EdaState, HeatmapKind, TransformTool, UiState, WaveRadix};
use crate::ui::theme;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{self, RichText, Rounding, Stroke, Vec2};
use bevy_egui::EguiContexts;

pub fn properties_panel_system(
    mut contexts: EguiContexts,
    mut eda: ResMut<EdaState>,
    mut ui_state: ResMut<UiState>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    if !ui_state.show_right_panel || !crate::ui::primary_window_ready(&windows) {
        return;
    }

    let ctx = contexts.ctx_mut();
    let pal = theme::palette(ui_state.theme_mode);
    egui::SidePanel::right("properties_right_dock")
        .resizable(true)
        .default_width(305.0)
        .min_width(250.0)
        .max_width(420.0)
        .frame(
            egui::Frame::none()
                .fill(pal.bg_panel)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .inner_margin(egui::Margin::same(10.0)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("properties_right_scroll")
                .show(ui, |ui| {
                    // 1. Selected Signal / Cell / CAD Instance Inspector Card
                    theme::section_header_p(ui, &pal, "INSPECTOR & CAD EDIT", None);
                    ui.add_space(4.0);
                    theme::card_frame_p(&pal).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let cell_name = ui_state
                            .selected_cell
                            .as_deref()
                            .unwrap_or(&eda.gds_stats.top_cell);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Top / Cell:").size(10.5).color(pal.text_muted));
                            ui.label(
                                RichText::new(cell_name)
                                    .size(11.0)
                                    .monospace()
                                    .color(pal.cyan),
                            );
                        });
                        if let Some(ref sig_name) = ui_state.selected_signal {
                            let val = eda
                                .traces
                                .iter()
                                .find(|t| t.name == *sig_name)
                                .map(|t| t.format_at(ui_state.cursor1_ns, ui_state.wave_radix))
                                .unwrap_or_else(|| "--".to_string());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Net @ C1:").size(10.5).color(pal.text_muted));
                                ui.label(
                                    RichText::new(format!("{sig_name} = {val}"))
                                        .size(11.0)
                                        .monospace()
                                        .color(pal.emerald),
                                );
                            });
                        }
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} cells | {} layers | {} boxes | {} polys | {:.1} um",
                                    eda.gds_stats.cell_count,
                                    eda.gds_stats.layer_count,
                                    eda.gds_stats.box_count,
                                    eda.gds_stats.polygon_count,
                                    eda.gds_stats.span_um
                                ))
                                .size(10.0)
                                .monospace()
                                .color(pal.text_secondary),
                            );
                        });

                        // Interactive CAD Picking / Move / Rotate / Pin / Undo / Redo Controls
                        ui.separator();
                        let dbu_nm = eda
                            .active_layout
                            .as_ref()
                            .map(|l| (l.dbu * 1e9).max(0.001))
                            .unwrap_or(1.0);
                        let sel_meta = ui_state
                            .selected_instance_id
                            .and_then(|id| eda.scene_instances.iter().find(|m| m.id == id))
                            .or_else(|| eda.scene_instances.first())
                            .cloned();

                        if let Some(meta) = sel_meta.clone() {
                            if ui_state.selected_instance_id.is_none() {
                                ui_state.selected_instance_id = Some(meta.id);
                            }
                            let x_um = meta.dx_dbu as f64 * dbu_nm * 1e-3;
                            let y_um = meta.dy_dbu as f64 * dbu_nm * 1e-3;
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Inst #{}: {} ({x_um:.2}, {y_um:.2} um, {:?})",
                                        meta.id, meta.cell_name, meta.orientation
                                    ))
                                    .size(10.0)
                                    .monospace()
                                    .color(if meta.pinned { pal.violet } else { pal.amber }),
                                );
                                if meta.pinned {
                                    theme::status_pill(ui, "PINNED", pal.violet);
                                }
                            });
                        } else {
                            ui.label(
                                RichText::new("Click any 2D/3D component to inspect & move.")
                                    .size(10.0)
                                    .color(pal.text_muted),
                            );
                        }

                        ui.horizontal_wrapped(|ui| {
                            for (tool, lbl) in [
                                (TransformTool::Select, "Select"),
                                (TransformTool::MoveXY, "Hold/Move"),
                                (TransformTool::Ruler, "Ruler"),
                            ] {
                                if ui
                                    .selectable_label(ui_state.transform_tool == tool, RichText::new(lbl).size(10.0))
                                    .clicked()
                                {
                                    ui_state.transform_tool = tool;
                                }
                            }
                            ui.separator();
                            for snap in [50, 100, 500] {
                                if ui
                                    .selectable_label(
                                        ui_state.grid_snap_nm == snap,
                                        RichText::new(format!("{snap}nm")).size(10.0),
                                    )
                                    .clicked()
                                {
                                    ui_state.grid_snap_nm = snap;
                                }
                            }
                        });

                        let step_dbu = ((ui_state.grid_snap_nm as f64 / dbu_nm).round() as i64).max(1);
                        let active_id = sel_meta.as_ref().map(|m| m.id);
                        let is_pinned = sel_meta.as_ref().map(|m| m.pinned).unwrap_or(true);
                        let can_transform = active_id.is_some() && !is_pinned;

                        ui.horizontal_wrapped(|ui| {
                            for (lbl, dx, dy) in [
                                ("<-X", -step_dbu, 0),
                                ("+X->", step_dbu, 0),
                                ("+Y^", 0, step_dbu),
                                ("-Yv", 0, -step_dbu),
                            ] {
                                let b = ui
                                    .add_enabled(can_transform, egui::Button::new(RichText::new(lbl).size(10.0)))
                                    .on_disabled_hover_text("Select an unpinned component first.");
                                if b.clicked() {
                                    if let Some(id) = active_id {
                                        eda.move_instance_by_dbu(id, dx, dy, ui_state.grid_snap_nm);
                                    }
                                }
                            }
                            if ui
                                .add_enabled(can_transform, egui::Button::new(RichText::new("Rot90").size(10.0)))
                                .on_disabled_hover_text("Select an unpinned component to rotate 90 deg.")
                                .clicked()
                            {
                                if let Some(id) = active_id {
                                    eda.rotate_instance_90(id);
                                }
                            }
                            if ui
                                .add_enabled(
                                    active_id.is_some(),
                                    egui::Button::new(RichText::new(if is_pinned { "Unpin" } else { "Pin" }).size(10.0)),
                                )
                                .on_disabled_hover_text("Select a component to pin/unpin placement.")
                                .clicked()
                            {
                                if let Some(id) = active_id {
                                    eda.toggle_pin_instance(id);
                                }
                            }
                        });

                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(
                                    !eda.undo_stack.is_empty(),
                                    egui::Button::new(RichText::new("Undo").size(10.0)),
                                )
                                .on_disabled_hover_text("No placement edits to undo.")
                                .clicked()
                            {
                                eda.undo_layout_edit();
                            }
                            if ui
                                .add_enabled(
                                    !eda.redo_stack.is_empty(),
                                    egui::Button::new(RichText::new("Redo").size(10.0)),
                                )
                                .on_disabled_hover_text("No undone placement edits to redo.")
                                .clicked()
                            {
                                eda.redo_layout_edit();
                            }
                            if ui
                                .small_button(RichText::new("Re-Verify DRC").size(10.0).color(pal.emerald))
                                .clicked()
                            {
                                eda.queue_physical_analysis();
                            }
                            if ui
                                .small_button(RichText::new("Copy CLI").size(10.0).color(pal.cyan))
                                .clicked()
                            {
                                let cmd = eda.equivalent_cli_command(ui_state.theme_mode);
                                ctx.copy_text(cmd.clone());
                                eda.push_log(format!("[Clipboard] {cmd}"));
                            }
                        });
                    });

                    ui.add_space(8.0);

                    // 2. Electro-Photonic CMOS DAC Bridge Control
                    let t_bar = eda.current_bar_transmission();
                    let t_cross = eda.current_cross_transmission();

                    theme::section_header_p(
                        ui,
                        &pal,
                        "ELECTRO-PHOTONIC DAC",
                        Some((&format!("Tbar {:.3}", t_bar), pal.cyan)),
                    );
                    ui.add_space(4.0);

                    theme::card_frame_p(&pal).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let num_ch = eda.dac_codes.len().max(2);
                        let mut updates: Vec<(usize, u16)> = Vec::new();
                        egui::ScrollArea::vertical()
                            .id_salt("dac_channels_scroll")
                            .max_height(if num_ch > 3 { 210.0 } else { 150.0 })
                            .show(ui, |ui| {
                                for ch in 0..num_ch {
                                    let mut code = eda.dac_codes.get(ch).copied().unwrap_or(0) as i32;
                                    let (phi, volt) = eda.channel_phase_voltage(ch);
                                    let mut new_val: Option<u16> = None;
                                    let lbl_col = if ch % 2 == 0 { pal.cyan } else { pal.blue };
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("HEATER_DAC_{ch}"))
                                                .size(11.0)
                                                .monospace()
                                                .strong()
                                                .color(lbl_col),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(
                                                RichText::new(format!("{volt:.2}V | {phi:.3} rad"))
                                                    .size(10.5)
                                                    .monospace()
                                                    .color(pal.text_secondary),
                                            );
                                        });
                                    });
                                    ui.horizontal(|ui| {
                                        if ui.small_button("-2k").clicked() {
                                            new_val = Some((code - 2048).clamp(0, 65535) as u16);
                                        }
                                        if ui
                                            .add(
                                                egui::Slider::new(&mut code, 0..=65535)
                                                    .show_value(true)
                                                    .integer(),
                                            )
                                            .changed()
                                        {
                                            new_val = Some(code.clamp(0, 65535) as u16);
                                        }
                                        if ui.small_button("+2k").clicked() {
                                            new_val = Some((code + 2048).clamp(0, 65535) as u16);
                                        }
                                    });
                                    if let Some(v) = new_val {
                                        updates.push((ch, v));
                                    }
                                    if ch + 1 < num_ch {
                                        ui.add_space(4.0);
                                    }
                                }
                            });
                        for (ch, v) in updates {
                            eda.set_dac_code(ch, v);
                        }

                        ui.add_space(6.0);
                        theme::metric_bar_p(ui, &pal, "Bar Port Transmission (T00)", t_bar * 100.0, "", pal.cyan);
                        ui.add_space(3.0);
                        theme::metric_bar_p(ui, &pal, "Cross Port Coupling (T10)", t_cross * 100.0, "", pal.violet);
                    });

                    ui.add_space(8.0);

                    // 3. Closed-Loop, QPU & Physical Action Deck
                    theme::section_header_p(ui, &pal, "SOLVERS & VERIFICATION", None);
                    ui.add_space(4.0);

                    theme::card_frame_p(&pal).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if ui
                                .add_sized(
                                    Vec2::new((ui.available_width() - 6.0) * 0.5, 24.0),
                                    egui::Button::new(
                                        RichText::new("Verify VJP Loop")
                                            .size(11.0)
                                            .color(pal.cyan),
                                    )
                                    .fill(pal.bg_selected)
                                    .stroke(Stroke::new(1.0_f32, pal.cyan))
                                    .rounding(Rounding::same(5.0)),
                                )
                                .clicked()
                            {
                                eda.queue_closed_loop();
                            }
                            if ui
                                .add_sized(
                                    Vec2::new(ui.available_width(), 24.0),
                                    egui::Button::new(
                                        RichText::new("Synthesize QFT-4 + QPU")
                                            .size(11.0)
                                            .color(pal.violet),
                                    )
                                    .fill(pal.bg_input)
                                    .stroke(Stroke::new(1.0_f32, pal.violet))
                                    .rounding(Rounding::same(5.0)),
                                )
                                .clicked()
                            {
                                eda.run_qft4_qpu();
                            }
                        });

                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            let therm_lbl = if eda.thermal_overlay_active {
                                "Thermal: ON"
                            } else {
                                "Thermal: OFF"
                            };
                            let therm_col = if eda.thermal_overlay_active {
                                pal.amber
                            } else {
                                pal.text_secondary
                            };
                            if ui
                                .add_sized(
                                    Vec2::new((ui.available_width() - 6.0) * 0.5, 23.0),
                                    egui::Button::new(RichText::new(therm_lbl).size(11.0).color(therm_col))
                                        .fill(pal.bg_input),
                                )
                                .clicked()
                            {
                                eda.toggle_thermal();
                            }
                            if ui
                                .add_sized(
                                    Vec2::new(ui.available_width(), 23.0),
                                    egui::Button::new(
                                        RichText::new("Run Phys/DRC/PEX")
                                            .size(11.0)
                                            .color(pal.emerald),
                                    )
                                    .fill(pal.bg_input),
                                )
                                .clicked()
                            {
                                eda.queue_physical_analysis();
                            }
                        });

                        ui.add_space(4.0);

                        if ui
                            .add_sized(
                                Vec2::new(ui.available_width(), 24.0),
                                egui::Button::new(
                                    RichText::new("Full Signoff G1-G8 (QEC+CPO+ONN)")
                                        .size(11.0)
                                        .color(pal.emerald),
                                )
                                .fill(pal.bg_input)
                                .stroke(Stroke::new(1.0_f32, pal.border_strong)),
                            )
                            .clicked()
                        {
                            eda.queue_signoff();
                        }

                        if let Some(ref mm) = eda.workbench.last_multimode_optimization {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "QPU {}x{}: Fid {:.4} -> {:.5} (HDL {:.5})",
                                    mm.num_modes,
                                    mm.num_modes,
                                    mm.uncalibrated_fidelity,
                                    mm.calibrated_fidelity,
                                    mm.verified_hdl_fidelity
                                ))
                                .size(10.5)
                                .monospace()
                                .color(if mm.closed_loop_passed {
                                    pal.emerald
                                } else {
                                    pal.amber
                                }),
                            );
                        }

                        // Heatmap Field Overlay selector + active multiphysics summary
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Map:").size(10.0).color(pal.text_muted));
                            for kind in [
                                HeatmapKind::None,
                                HeatmapKind::Thermal,
                                HeatmapKind::IrDrop,
                                HeatmapKind::Voltage,
                                HeatmapKind::AerialLitho,
                                HeatmapKind::MetalDensity,
                            ] {
                                let sel = eda.active_heatmap == kind;
                                if ui
                                    .selectable_label(
                                        sel,
                                        RichText::new(kind.label()).size(10.0),
                                    )
                                    .clicked()
                                {
                                    eda.active_heatmap = kind;
                                    eda.heatmap_dirty = true;
                                    if kind != HeatmapKind::None && eda.physical_report.is_none() {
                                        eda.queue_physical_analysis();
                                    }
                                }
                            }
                        });
                        if let Some(ref phys) = eda.physical_report {
                            ui.label(
                                RichText::new(format!(
                                    "T_max {:.1}C | IR {:.2}mV | DRC {} | PEX {:.1}ps | LVS {}",
                                    phys.peak_temp_c,
                                    phys.max_ir_drop_mv,
                                    phys.drc_violations,
                                    phys.pex_max_rc_ps,
                                    if phys.lvs_matched { "OK" } else { "ERR" }
                                ))
                                .size(10.0)
                                .monospace()
                                .color(pal.cyan),
                            );
                        }
                    });

                    ui.add_space(8.0);

                    // 4. UVM 1.2 + CRV Constraint Stimulus Generator
                    theme::section_header_p(
                        ui,
                        &pal,
                        "UVM 1.2 & CRV STIMULUS",
                        eda.uvm_crv_report
                            .as_ref()
                            .map(|r| (r.crv_tier.as_str(), pal.violet)),
                    );
                    ui.add_space(4.0);
                    theme::card_frame_p(&pal).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if ui
                                .add_sized(
                                    Vec2::new((ui.available_width() - 6.0) * 0.5, 22.0),
                                    egui::Button::new(
                                        RichText::new("Run UVM + CRV").size(10.5).color(pal.violet),
                                    )
                                    .fill(pal.bg_input),
                                )
                                .clicked()
                            {
                                eda.queue_uvm_and_crv();
                            }
                            let apply_btn = ui
                                .add_enabled(
                                    eda.uvm_crv_report.is_some(),
                                    egui::Button::new(
                                        RichText::new("Apply to DUT").size(10.5).color(pal.emerald),
                                    )
                                    .fill(pal.bg_input),
                                )
                                .on_disabled_hover_text("Run UVM + CRV first to solve constrained DAC codes.");
                            if apply_btn.clicked() {
                                eda.apply_crv_stimulus();
                            }
                        });
                        if let Some(ref uvm_rep) = eda.uvm_crv_report {
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(format!(
                                    "Phases: {}/9 ({} comps) | DAC[0..2]={:?}",
                                    uvm_rep.uvm_phases.len(),
                                    uvm_rep.uvm_components,
                                    &uvm_rep.dac_codes[..uvm_rep.dac_codes.len().min(3)]
                                ))
                                .size(10.0)
                                .monospace()
                                .color(pal.text_secondary),
                            );
                        }
                    });

                    ui.add_space(8.0);

                    // 5. Accellera UCIS Live Coverage Summary + Functional Covergroups
                    let overall_cov = eda
                        .ultra_engine
                        .as_ref()
                        .map(|e| e.ucdb.overall_cumulative_coverage())
                        .unwrap_or(0.0);
                    theme::section_header_p(
                        ui,
                        &pal,
                        "ACCELLERA UCIS COVERAGE",
                        Some((&format!("{overall_cov:.1}%"), pal.emerald)),
                    );
                    ui.add_space(4.0);

                    theme::card_frame_p(&pal).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for cov in &eda.coverage_metrics {
                            let bar_col = if cov.percentage >= 85.0 {
                                pal.emerald
                            } else if cov.percentage >= 50.0 {
                                pal.cyan
                            } else {
                                pal.amber
                            };
                            let detail = format!("{}/{}", cov.covered, cov.total);
                            theme::metric_bar_p(ui, &pal, cov.label, cov.percentage, &detail, bar_col);
                            ui.add_space(4.0);
                        }
                        if !eda.functional_coverpoints.is_empty() {
                            ui.separator();
                            for (cp_name, c, t, pct) in &eda.functional_coverpoints {
                                theme::metric_bar_p(
                                    ui,
                                    &pal,
                                    cp_name,
                                    *pct,
                                    &format!("{c}/{t}"),
                                    pal.violet,
                                );
                                ui.add_space(2.0);
                            }
                        }
                        ui.horizontal(|ui| {
                            if ui.small_button("Save UCDB").clicked() {
                                let p = eda.ucdb_merge_path.clone();
                                eda.save_ucdb_to(&p);
                            }
                            if ui.small_button("Merge UCDB").clicked() {
                                let p = eda.ucdb_merge_path.clone();
                                eda.load_or_merge_ucdb(&p, true);
                            }
                        });
                    });

                    ui.add_space(8.0);

                    // 6. Structured Diagnostics (Jump-to-Location + JSON Export)
                    theme::section_header_p(
                        ui,
                        &pal,
                        "DIAGNOSTICS",
                        Some((&format!("{}", eda.diagnostics.len()), pal.amber)),
                    );
                    ui.add_space(4.0);
                    theme::card_frame_p(&pal).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let exp = ui
                                .add_enabled(
                                    !eda.diagnostics.is_empty(),
                                    egui::Button::new(RichText::new("Export JSON").size(10.0)),
                                )
                                .on_disabled_hover_text("Run Phys/DRC/PEX first to collect diagnostics.");
                            if exp.clicked() {
                                eda.export_diagnostics_bundle("work/diagnostics.json");
                            }
                        });
                        if eda.diagnostics.is_empty() {
                            ui.label(
                                RichText::new("No DRC/IR/Thermal/LVS violations recorded.")
                                    .size(10.0)
                                    .color(pal.text_muted),
                            );
                        } else {
                            let diags = eda.diagnostics.clone();
                            for (idx, d) in diags.iter().take(12).enumerate() {
                                let sev_col = match d.severity {
                                    DiagnosticSeverity::Error => pal.coral,
                                    DiagnosticSeverity::Warning => pal.amber,
                                    DiagnosticSeverity::Info => pal.cyan,
                                };
                                let sel = eda.selected_diagnostic == Some(idx);
                                if ui
                                    .selectable_label(
                                        sel,
                                        RichText::new(format!("[{}] L{}: {}", d.domain, d.layer_id, d.rule))
                                            .size(10.0)
                                            .monospace()
                                            .color(sev_col),
                                    )
                                    .on_hover_text(&d.message)
                                    .clicked()
                                {
                                    eda.selected_diagnostic = Some(idx);
                                    ui_state.jump_to_bbox_req = Some(d.world_bbox_dbu);
                                    eda.push_log(format!(
                                        "[Jump #{}] {} L{} @({}..{}, {}..{}) ps={} d={}: {}",
                                        d.id,
                                        d.domain,
                                        d.layer_id,
                                        d.world_bbox_dbu.min.x,
                                        d.world_bbox_dbu.max.x,
                                        d.world_bbox_dbu.min.y,
                                        d.world_bbox_dbu.max.y,
                                        d.sim_time_ps,
                                        d.delta_cycle,
                                        d.message
                                    ));
                                }
                            }
                        }
                    });

                    ui.add_space(8.0);

                    // 7. Live SVA Assertions
                    theme::section_header_p(
                        ui,
                        &pal,
                        "SVA ASSERTION MONITOR",
                        Some((&format!("{} RULES", eda.sva_assertions.len()), pal.blue)),
                    );
                    ui.add_space(4.0);

                    theme::card_frame_p(&pal).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if eda.sva_assertions.is_empty() {
                            ui.label(
                                RichText::new("No SVA directives elaborated yet.")
                                    .size(10.5)
                                    .color(pal.text_muted),
                            );
                        } else {
                            for sva in &eda.sva_assertions {
                                let (badge, col) = if sva.fail_count > 0 {
                                    ("FAIL", pal.coral)
                                } else if sva.pass_count > 0 {
                                    ("PASS", pal.emerald)
                                } else if sva.vacuous_count > 0 {
                                    ("VAC", pal.amber)
                                } else {
                                    ("ARMED", pal.text_muted)
                                };
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("[{}] {}", sva.kind, sva.name))
                                            .size(10.5)
                                            .monospace()
                                            .color(pal.text_primary),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            theme::status_pill(ui, badge, col);
                                            ui.label(
                                                RichText::new(format!("{}x", sva.pass_count))
                                                    .size(10.0)
                                                    .monospace()
                                                    .color(pal.text_muted),
                                            );
                                        },
                                    );
                                });
                            }
                        }
                    });

                    // Suppress unused warning when radix enum is imported
                    let _ = WaveRadix::Hex;
                });
        });
}
