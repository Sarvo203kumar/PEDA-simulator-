//! Docked Lower-Center Multi-Domain Scope:
//! - Tab 1: UltraSim Logic4 + Mixed-Signal Analog Waveform Viewer with dual C1/M2 markers
//! - Tab 2: Photonic & Quantum Plots (Live MZI Spectrum + ModeSolver2D Heatmap + HOM Coincidence Dip)
//! - Tab 3: Live SystemVerilog RTL Source Editor with one-click UltraSim re-compilation
//! - Tab 4: Research Tracks R1-R4, R6-R9 & Pre-Silicon Signoff Gates G1-G8

use crate::app_state::{
    BottomScopeTab, EdaState, PhotonicSubTab, RtlSourceKind, UiState, WaveRadix, WorkspaceTab,
};
use crate::ui::theme;
use crate::workspace_paths;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{self, Color32, Pos2, Rect, RichText, Rounding, Stroke, Vec2};
use bevy_egui::EguiContexts;

pub fn waveform_panel_system(
    mut contexts: EguiContexts,
    mut eda: ResMut<EdaState>,
    mut ui_state: ResMut<UiState>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    if !ui_state.show_bottom_scope || !crate::ui::primary_window_ready(&windows) {
        return;
    }

    let ctx = contexts.ctx_mut();
    let pal = theme::palette(ui_state.theme_mode);
    egui::TopBottomPanel::bottom("scope_lower_dock")
        .resizable(true)
        .default_height(260.0)
        .min_height(185.0)
        .max_height(460.0)
        .frame(
            egui::Frame::none()
                .fill(pal.bg_panel)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .inner_margin(egui::Margin::same(8.0)),
        )
        .show(ctx, |ui| {
            // Sub-tab Header Strip
            ui.horizontal_wrapped(|ui| {
                for (tab, label) in [
                    (BottomScopeTab::Waveform, "Waveform (UltraSim)"),
                    (BottomScopeTab::FsmViewer, "FSM Graph"),
                    (BottomScopeTab::PhotonicPlots, "Photonic & Quantum"),
                    (BottomScopeTab::RtlEditor, "RTL Source (.sv)"),
                    (BottomScopeTab::ResearchGates, "Research R1-R4, R6-R9 & Signoff"),
                ] {
                    let active = ui_state.bottom_tab == tab;
                    let fill = if active { pal.bg_selected } else { pal.bg_elevated };
                    let col = if active { pal.cyan } else { pal.text_secondary };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(label).size(11.0).color(col))
                                .fill(fill)
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if active { pal.cyan } else { pal.border_subtle },
                                ))
                                .rounding(Rounding::same(5.0)),
                        )
                        .clicked()
                    {
                        ui_state.bottom_tab = tab;
                        match tab {
                            BottomScopeTab::Waveform => {
                                ui_state.workspace_tab = WorkspaceTab::HdlWaveform;
                            }
                            BottomScopeTab::PhotonicPlots => {
                                ui_state.workspace_tab = WorkspaceTab::PhotonicQuantum;
                            }
                            BottomScopeTab::ResearchGates => {
                                ui_state.workspace_tab = WorkspaceTab::ResearchSignoff;
                            }
                            BottomScopeTab::FsmViewer | BottomScopeTab::RtlEditor => {}
                        }
                    }
                }

                ui.separator();

                match ui_state.bottom_tab {
                    BottomScopeTab::Waveform => {
                        ui.label(RichText::new("Radix:").size(10.5).color(pal.text_muted));
                        for r in [WaveRadix::Hex, WaveRadix::Dec, WaveRadix::Bin] {
                            if ui
                                .selectable_label(
                                    ui_state.wave_radix == r,
                                    RichText::new(r.label()).size(10.5).monospace(),
                                )
                                .clicked()
                            {
                                ui_state.wave_radix = r;
                            }
                        }
                        ui.separator();
                        if ui.small_button("Zoom -").clicked() {
                            ui_state.wave_zoom = (ui_state.wave_zoom * 0.78).max(0.25);
                        }
                        if ui.small_button("1x").clicked() {
                            ui_state.wave_zoom = 1.0;
                            ui_state.wave_scroll_ns = 0.0;
                        }
                        if ui.small_button("Zoom +").clicked() {
                            ui_state.wave_zoom = (ui_state.wave_zoom * 1.28).min(8.0);
                        }
                        let total_ns = eda.sim_time_ns.max(20.0);
                        let view_span = (total_ns / ui_state.wave_zoom as f64).max(10.0);
                        let max_scroll = (total_ns - view_span).max(0.0);
                        if max_scroll > 0.1 {
                            ui.separator();
                            if ui.small_button("<").on_hover_text("Pan left").clicked() {
                                ui_state.wave_scroll_ns = (ui_state.wave_scroll_ns - view_span * 0.25).max(0.0);
                            }
                            ui.add(
                                egui::Slider::new(&mut ui_state.wave_scroll_ns, 0.0..=max_scroll)
                                    .show_value(false),
                            )
                            .on_hover_text("Scroll waveform time window");
                            if ui.small_button(">").on_hover_text("Pan right").clicked() {
                                ui_state.wave_scroll_ns = (ui_state.wave_scroll_ns + view_span * 0.25).min(max_scroll);
                            }
                        } else {
                            ui_state.wave_scroll_ns = 0.0;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let dt = (ui_state.cursor2_ns - ui_state.cursor1_ns).abs();
                            let freq_txt = if dt > 1e-4 {
                                format!("{:.1} MHz", 1000.0 / dt)
                            } else {
                                "--".to_string()
                            };
                            ui.label(
                                RichText::new(format!(
                                    "C1 {:.1}ns | M2 {:.1}ns | dt {:.1}ns ({})",
                                    ui_state.cursor1_ns, ui_state.cursor2_ns, dt, freq_txt
                                ))
                                .size(10.5)
                                .monospace()
                                .color(pal.amber),
                            );
                        });
                    }
                    BottomScopeTab::FsmViewer => {
                        if let Some(ref engine) = eda.ultra_engine {
                            let fsm_names: Vec<String> = engine.ucdb.fsm_db.fsms.keys().cloned().collect();
                            if !fsm_names.is_empty() {
                                let default_name = fsm_names
                                    .iter()
                                    .find(|n| n.ends_with("current_state") || n.ends_with("apb_state") || n.ends_with("state"))
                                    .unwrap_or(&fsm_names[0])
                                    .clone();
                                let cur_sel = ui_state
                                    .selected_fsm
                                    .as_ref()
                                    .filter(|s| engine.ucdb.fsm_db.fsms.contains_key(*s))
                                    .cloned()
                                    .unwrap_or(default_name);
                                ui_state.selected_fsm = Some(cur_sel.clone());
                                egui::ComboBox::from_id_salt("fsm_selector_combo")
                                    .width(235.0)
                                    .selected_text(RichText::new(&cur_sel).size(10.5).color(pal.cyan))
                                    .show_ui(ui, |ui| {
                                        for name in &fsm_names {
                                            ui.selectable_value(&mut ui_state.selected_fsm, Some(name.clone()), name);
                                        }
                                    });
                            }
                        }
                        ui.checkbox(&mut ui_state.fsm_show_all_pairs, RichText::new("Show Unhit Targets").size(10.0));
                        if ui.small_button(RichText::new("APB Preset").color(pal.emerald)).clicked() {
                            eda.load_apb_preset();
                            ui_state.selected_fsm = None;
                        }
                        if ui.small_button(RichText::new("FIFO+QPU").color(pal.cyan)).clicked() {
                            eda.load_fifo_qpu_preset();
                            ui_state.selected_fsm = None;
                        }
                    }
                    BottomScopeTab::PhotonicPlots => {
                        for (sub, lbl) in [
                            (PhotonicSubTab::MziMode, "MZI & Mode"),
                            (PhotonicSubTab::FockQft, "Fock / QFT"),
                            (PhotonicSubTab::VqeQaoa, "VQE & QAOA"),
                            (PhotonicSubTab::WignerGkpRhg, "Wigner / GKP / RHG"),
                        ] {
                            let active = ui_state.photonic_subtab == sub;
                            if ui.selectable_label(active, RichText::new(lbl).size(10.5)).clicked() {
                                ui_state.photonic_subtab = sub;
                            }
                        }
                        ui.separator();
                        let scale_lbl = if ui_state.plot_db_scale { "Scale: dB" } else { "Scale: Linear" };
                        if ui.small_button(scale_lbl).clicked() {
                            ui_state.plot_db_scale = !ui_state.plot_db_scale;
                        }
                        ui.label(RichText::new("WG:").size(10.5).color(pal.text_muted));
                        let changed = ui
                            .add(
                                egui::Slider::new(&mut eda.selected_waveguide_width_um, 0.30..=0.80)
                                    .max_decimals(2),
                            )
                            .changed();
                        if changed {
                            eda.queue_mode_2d();
                        }
                        if ui
                            .small_button(RichText::new("Run QPU Suite").color(pal.violet))
                            .clicked()
                        {
                            eda.queue_qpu_suite(ui_state.qpu_vqe_steps, ui_state.qpu_qaoa_layers);
                        }
                    }
                    BottomScopeTab::RtlEditor => {
                        if ui
                            .small_button(RichText::new("FIFO+QPU").color(pal.cyan))
                            .on_hover_text("Load default Electro-Photonic FIFO + QPU design")
                            .clicked()
                        {
                            eda.load_fifo_qpu_preset();
                            ui_state.selected_fsm = None;
                        }
                        if ui
                            .small_button(RichText::new("AMBA APB (Electronics)").color(pal.emerald))
                            .on_hover_text("Load Pure-Electronics AMBA APB Slave + Master Testbench + SVA + FSM")
                            .clicked()
                        {
                            eda.load_apb_preset();
                            ui_state.selected_fsm = None;
                        }
                        ui.separator();
                        for src_kind in [
                            RtlSourceKind::SvDut,
                            RtlSourceKind::SvTestbench,
                            RtlSourceKind::DacDriverSv,
                            RtlSourceKind::VhdlCtrl,
                        ] {
                            let active = eda.active_source_kind == src_kind;
                            if ui
                                .selectable_label(active, RichText::new(src_kind.label()).size(10.5))
                                .clicked()
                            {
                                eda.switch_rtl_source(src_kind);
                            }
                        }
                        let btn_lbl = if eda.active_source_kind == RtlSourceKind::VhdlCtrl {
                            "Parse VHDL + Mix"
                        } else {
                            "Compile & Run"
                        };
                        if ui
                            .button(RichText::new(btn_lbl).size(11.0).color(pal.cyan))
                            .clicked()
                        {
                            eda.compile_current_rtl(true);
                            if eda.active_source_kind != RtlSourceKind::VhdlCtrl {
                                eda.run_ns(180);
                            }
                        }
                        if ui.small_button("Elaborate SV+VHDL").clicked() {
                            eda.elaborate_mixed_lang();
                        }
                        let reload_lbl = format!("Reload {}", eda.rtl_file);
                        if ui.small_button(&reload_lbl).clicked() {
                            let path = workspace_paths::resolve_input_path(&eda.workspace_root, &eda.rtl_file);
                            match std::fs::read_to_string(&path) {
                                Ok(src) => {
                                    match eda.active_source_kind {
                                        RtlSourceKind::SvDut => eda.rtl_code = src,
                                        RtlSourceKind::SvTestbench => eda.tb_code = src,
                                        RtlSourceKind::DacDriverSv => eda.dac_driver_code = src,
                                        RtlSourceKind::VhdlCtrl => eda.vhdl_code = src,
                                    }
                                    eda.compile_current_rtl(true);
                                }
                                Err(e) => {
                                    eda.push_log(format!("[ERROR] Failed to reload '{}': {e}", path.display()));
                                }
                            }
                        }
                    }
                    BottomScopeTab::ResearchGates => {
                        if ui
                            .button(RichText::new("Run All Research R1-R4, R6-R9").size(11.0).color(pal.amber))
                            .clicked()
                        {
                            eda.queue_research("all");
                        }
                        if ui
                            .button(RichText::new("Run Full Signoff G1-G8").size(11.0).color(pal.emerald))
                            .clicked()
                        {
                            eda.queue_signoff();
                        }
                    }
                }
            });

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);

            match ui_state.bottom_tab {
                BottomScopeTab::Waveform => render_waveform_tab(ui, &eda, &mut ui_state, &pal),
                BottomScopeTab::FsmViewer => render_fsm_viewer_tab(ui, &eda, &ui_state, &pal),
                BottomScopeTab::PhotonicPlots => render_photonic_tab(ui, &mut eda, &mut ui_state, &pal),
                BottomScopeTab::RtlEditor => render_rtl_tab(ui, &mut eda, &pal),
                BottomScopeTab::ResearchGates => render_research_tab(ui, &mut eda, &pal),
            }
        });
}

fn render_waveform_tab(
    ui: &mut egui::Ui,
    eda: &EdaState,
    ui_state: &mut UiState,
    pal: &theme::ThemePalette,
) {
    let total_ns = eda.sim_time_ns.max(20.0);
    let view_span_ns = (total_ns / ui_state.wave_zoom as f64).max(10.0);
    let t_start = ui_state.wave_scroll_ns.clamp(0.0, (total_ns - view_span_ns).max(0.0));
    let t_end = t_start + view_span_ns;

    let label_col_w = 198.0f32;
    let row_h = 24.0f32;
    let ruler_h = 20.0f32;

    let avail = ui.available_size();
    let canvas_w = (avail.x - label_col_w - 14.0).max(200.0);

    // Filter row strip
    ui.horizontal(|ui| {
        ui.label(RichText::new("Filter:").size(10.0).color(pal.text_muted));
        ui.add_sized(
            [140.0, 18.0],
            egui::TextEdit::singleline(&mut ui_state.wave_filter).font(egui::TextStyle::Monospace),
        );
        ui.label(
            RichText::new("LMB drag = C1 (Amber) | Shift+LMB / RMB = M2 (Cyan)")
                .size(10.0)
                .color(pal.text_muted),
        );
    });

    ui.add_space(2.0);
    let filt = ui_state.wave_filter.to_ascii_lowercase();
    let visible_traces: Vec<_> = eda
        .traces
        .iter()
        .filter(|t| filt.is_empty() || t.name.to_ascii_lowercase().contains(&filt))
        .collect();

    egui::ScrollArea::vertical()
        .id_salt("waveform_rows_scroll")
        .show(ui, |ui| {
            let total_h = ruler_h + visible_traces.len() as f32 * row_h + 6.0;
            let (full_rect, resp) = ui.allocate_exact_size(
                Vec2::new(label_col_w + canvas_w, total_h.max(60.0)),
                egui::Sense::click_and_drag(),
            );
            let painter = ui.painter_at(full_rect);

            let wave_x0 = full_rect.min.x + label_col_w;
            let wave_rect = Rect::from_min_max(
                Pos2::new(wave_x0, full_rect.min.y),
                full_rect.max,
            );

            // Backgrounds
            painter.rect_filled(full_rect, Rounding::same(4.0), pal.bg_input);
            painter.rect_filled(
                Rect::from_min_max(
                    full_rect.min,
                    Pos2::new(wave_x0, full_rect.max.y),
                ),
                Rounding::ZERO,
                pal.bg_panel,
            );

            // Handle cursor placement (LMB -> C1, Shift+LMB / RMB -> M2)
            if let Some(pos) = resp.interact_pointer_pos() {
                if wave_rect.contains(pos) {
                    let frac = ((pos.x - wave_x0) / wave_rect.width()).clamp(0.0, 1.0) as f64;
                    let t_hit = t_start + frac * (t_end - t_start);
                    let shift = ui.input(|i| i.modifiers.shift);
                    let rmb = ui.input(|i| i.pointer.secondary_down());
                    if shift || rmb {
                        ui_state.cursor2_ns = t_hit;
                    } else if resp.clicked() || resp.dragged() {
                        ui_state.cursor1_ns = t_hit;
                    }
                }
            }

            // Time ruler & vertical gridlines
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(wave_x0, full_rect.min.y),
                    Pos2::new(wave_rect.max.x, full_rect.min.y + ruler_h),
                ),
                Rounding::ZERO,
                pal.bg_elevated,
            );
            let ticks = 8usize;
            for k in 0..=ticks {
                let frac = k as f32 / ticks as f32;
                let x = wave_x0 + frac * wave_rect.width();
                let t_val = t_start + frac as f64 * (t_end - t_start);
                painter.line_segment(
                    [Pos2::new(x, full_rect.min.y + ruler_h), Pos2::new(x, full_rect.max.y)],
                    Stroke::new(1.0_f32, pal.border_subtle),
                );
                if k < ticks {
                    painter.text(
                        Pos2::new(x + 3.0, full_rect.min.y + 4.0),
                        egui::Align2::LEFT_TOP,
                        format!("{t_val:.0}ns"),
                        egui::FontId::monospace(9.5),
                        pal.text_muted,
                    );
                }
            }

            // Signal rows
            for (idx, trace) in visible_traces.iter().enumerate() {
                let y0 = full_rect.min.y + ruler_h + idx as f32 * row_h;
                let y1 = y0 + row_h;

                if idx % 2 == 1 {
                    let stripe = if pal.is_dark {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 6)
                    } else {
                        Color32::from_rgba_unmultiplied(15, 23, 42, 8)
                    };
                    painter.rect_filled(
                        Rect::from_min_max(Pos2::new(full_rect.min.x, y0), Pos2::new(wave_rect.max.x, y1)),
                        Rounding::ZERO,
                        stripe,
                    );
                }

                painter.line_segment(
                    [Pos2::new(full_rect.min.x, y1), Pos2::new(wave_rect.max.x, y1)],
                    Stroke::new(0.6_f32, pal.border_subtle),
                );

                // Label + current C1 value on the left column
                let c1_val = trace.format_at(ui_state.cursor1_ns, ui_state.wave_radix);
                let val_col = if c1_val.contains('X') {
                    pal.coral
                } else if trace.is_analog {
                    pal.amber
                } else {
                    pal.cyan
                };

                painter.text(
                    Pos2::new(full_rect.min.x + 6.0, y0 + 5.0),
                    egui::Align2::LEFT_TOP,
                    &trace.name,
                    egui::FontId::monospace(10.5),
                    pal.text_primary,
                );
                painter.text(
                    Pos2::new(wave_x0 - 6.0, y0 + 5.0),
                    egui::Align2::RIGHT_TOP,
                    &c1_val,
                    egui::FontId::monospace(10.0),
                    val_col,
                );

                // Waveform plot inside row
                let row_inner_y0 = y0 + 4.0;
                let row_inner_y1 = y1 - 4.0;
                let to_x = |t: f64| -> f32 {
                    let f = ((t - t_start) / (t_end - t_start)).clamp(0.0, 1.0) as f32;
                    wave_x0 + f * wave_rect.width()
                };

                let max_segs = (wave_rect.width().max(64.0) as usize) * 2;
                if trace.is_analog {
                    let pts = &trace.analog_samples;
                    if pts.len() >= 2 {
                        let span = (trace.analog_max - trace.analog_min).max(1e-6);
                        let stroke_col = if trace.name.contains("dac") {
                            pal.amber
                        } else if trace.name.contains("vdd") {
                            pal.violet
                        } else {
                            pal.cyan
                        };
                        let i0 = pts.partition_point(|&(t, _)| t < t_start).saturating_sub(1);
                        let i1 = pts.partition_point(|&(t, _)| t <= t_end).min(pts.len());
                        let stride = ((i1.saturating_sub(i0)) / max_segs).max(1);
                        let mut prev_pos: Option<Pos2> = None;
                        let mut idx = i0;
                        while idx < i1 {
                            let (t, v) = pts[idx];
                            let n = ((v - trace.analog_min) / span).clamp(0.0, 1.0) as f32;
                            let py = row_inner_y1 - n * (row_inner_y1 - row_inner_y0);
                            let p = Pos2::new(to_x(t), py);
                            if let Some(p0) = prev_pos {
                                painter.line_segment([p0, p], Stroke::new(1.6_f32, stroke_col));
                            }
                            prev_pos = Some(p);
                            idx += stride;
                        }
                    }
                } else if trace.width <= 1 {
                    let pts = &trace.samples;
                    if !pts.is_empty() {
                        let i0 = pts.partition_point(|&(t, _, _)| t < t_start).saturating_sub(1);
                        let i1 = pts.partition_point(|&(t, _, _)| t <= t_end).min(pts.len());
                        let stride = ((i1.saturating_sub(i0)) / max_segs).max(1);
                        let mut i = i0;
                        while i < i1 {
                            let (ts, av, bv) = pts[i];
                            let next_i = (i + stride).min(pts.len());
                            let te = if next_i < pts.len() { pts[next_i].0 } else { total_ns };
                            let x0 = to_x(ts);
                            let x1 = to_x(te).max(x0 + 1.0);
                            let (line_y, col) = match (av & 1, bv & 1) {
                                (1, 0) => (row_inner_y0, pal.emerald),
                                (0, 0) => (row_inner_y1, pal.cyan),
                                (1, 1) => ((row_inner_y0 + row_inner_y1) * 0.5, pal.coral),
                                _ => ((row_inner_y0 + row_inner_y1) * 0.5, pal.amber),
                            };
                            painter.line_segment(
                                [Pos2::new(x0, line_y), Pos2::new(x1, line_y)],
                                Stroke::new(1.8_f32, col),
                            );
                            if next_i < i1 {
                                let (_, nav, nbv) = pts[next_i];
                                if (nav & 1, nbv & 1) != (av & 1, bv & 1) {
                                    let ny = match (nav & 1, nbv & 1) {
                                        (1, 0) => row_inner_y0,
                                        (0, 0) => row_inner_y1,
                                        _ => (row_inner_y0 + row_inner_y1) * 0.5,
                                    };
                                    painter.line_segment(
                                        [Pos2::new(x1, line_y), Pos2::new(x1, ny)],
                                        Stroke::new(1.2_f32, col),
                                    );
                                }
                            }
                            i = next_i;
                        }
                    }
                } else {
                    // Multi-bit bus bands with hex/dec labels (O(log N) window slice)
                    let pts = &trace.samples;
                    if !pts.is_empty() {
                        let mid_y = (row_inner_y0 + row_inner_y1) * 0.5;
                        let i0 = pts.partition_point(|&(t, _, _)| t < t_start).saturating_sub(1);
                        let i1 = pts.partition_point(|&(t, _, _)| t <= t_end).min(pts.len());
                        let stride = ((i1.saturating_sub(i0)) / max_segs).max(1);
                        let mut i = i0;
                        while i < i1 {
                            let (ts, av, bv) = pts[i];
                            let next_i = (i + stride).min(pts.len());
                            let te = if next_i < pts.len() { pts[next_i].0 } else { total_ns };
                            let x0 = to_x(ts);
                            let x1 = to_x(te).max(x0 + 2.0);
                            let is_x = bv != 0;
                            let col = if is_x { pal.coral } else { pal.blue };
                            let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 32);
                            painter.rect_filled(
                                Rect::from_min_max(Pos2::new(x0, row_inner_y0), Pos2::new(x1, row_inner_y1)),
                                Rounding::same(2.0),
                                fill,
                            );
                            painter.line_segment(
                                [Pos2::new(x0, row_inner_y0), Pos2::new(x1, row_inner_y0)],
                                Stroke::new(1.1_f32, col),
                            );
                            painter.line_segment(
                                [Pos2::new(x0, row_inner_y1), Pos2::new(x1, row_inner_y1)],
                                Stroke::new(1.1_f32, col),
                            );
                            if i > i0 {
                                painter.line_segment(
                                    [Pos2::new(x0, row_inner_y0), Pos2::new(x0, mid_y)],
                                    Stroke::new(1.0_f32, col),
                                );
                                painter.line_segment(
                                    [Pos2::new(x0, row_inner_y1), Pos2::new(x0, mid_y)],
                                    Stroke::new(1.0_f32, col),
                                );
                            }
                            if x1 - x0 > 34.0 {
                                let label =
                                    crate::app_state::TraceEntry::format_logic4(av, bv, trace.width, ui_state.wave_radix);
                                painter.text(
                                    Pos2::new(x0 + 5.0, mid_y),
                                    egui::Align2::LEFT_CENTER,
                                    label,
                                    egui::FontId::monospace(9.5),
                                    pal.text_primary,
                                );
                            }
                            i = next_i;
                        }
                    }
                }
            }

            // Divider between label column and waveform canvas
            painter.line_segment(
                [Pos2::new(wave_x0, full_rect.min.y), Pos2::new(wave_x0, full_rect.max.y)],
                Stroke::new(1.2_f32, pal.border_strong),
            );

            // C1 & M2 vertical cursor lines
            for (c_t, col, name) in [
                (ui_state.cursor1_ns, pal.amber, "C1"),
                (ui_state.cursor2_ns, pal.cyan, "M2"),
            ] {
                if c_t >= t_start && c_t <= t_end {
                    let frac = ((c_t - t_start) / (t_end - t_start)) as f32;
                    let cx = wave_x0 + frac * wave_rect.width();
                    painter.line_segment(
                        [Pos2::new(cx, full_rect.min.y), Pos2::new(cx, full_rect.max.y)],
                        Stroke::new(1.4_f32, col),
                    );
                    painter.text(
                        Pos2::new(cx + 3.0, full_rect.min.y + 4.0),
                        egui::Align2::LEFT_TOP,
                        name,
                        egui::FontId::monospace(9.5),
                        col,
                    );
                }
            }
        });
}

fn render_photonic_tab(
    ui: &mut egui::Ui,
    eda: &mut EdaState,
    ui_state: &mut UiState,
    pal: &theme::ThemePalette,
) {
    match ui_state.photonic_subtab {
        PhotonicSubTab::MziMode => render_photonic_mzi_mode_cards(ui, eda, ui_state, pal),
        PhotonicSubTab::FockQft => render_fock_qft_subtab(ui, eda, ui_state, pal),
        PhotonicSubTab::VqeQaoa => render_vqe_qaoa_subtab(ui, eda, ui_state, pal),
        PhotonicSubTab::WignerGkpRhg => render_wigner_gkp_subtab(ui, eda, ui_state, pal),
    }
}

fn render_fock_qft_subtab(
    ui: &mut egui::Ui,
    eda: &mut EdaState,
    ui_state: &mut UiState,
    pal: &theme::ThemePalette,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Preset:").size(10.5).color(pal.text_muted));
        for preset in ["qft4", "bell", "ghz"] {
            if ui
                .selectable_label(eda.qpu_preset == preset, preset)
                .clicked()
            {
                eda.qpu_preset = preset.to_string();
                eda.queue_qpu_suite(ui_state.qpu_vqe_steps, ui_state.qpu_qaoa_layers);
            }
        }
        ui.separator();
        ui.label(
            RichText::new("Interactive Fock safety ceiling: modes <= 6, photons <= 4")
                .size(10.0)
                .color(pal.amber),
        );
    });
    ui.add_space(4.0);
    theme::well_frame_p(pal).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(ref qpu) = eda.qpu_report {
            ui.label(
                RichText::new(format!(
                    "{} ({} modes, {} photons, {} shots, clamped={})",
                    qpu.preset_name, qpu.modes, qpu.photons, qpu.total_shots, qpu.mode_limit_clamped
                ))
                .size(11.0)
                .monospace()
                .color(pal.cyan),
            );
            for (basis, prob) in qpu.fock_probs.iter().take(6) {
                theme::metric_bar_p(ui, pal, basis, prob * 100.0, &format!("{:.3}", prob), pal.violet);
                ui.add_space(2.0);
            }
        } else {
            ui.label(
                RichText::new("Click 'Run QPU Suite' above to evaluate exact permanent Fock amplitudes.")
                    .size(11.0)
                    .color(pal.text_secondary),
            );
        }
    });
}

fn render_vqe_qaoa_subtab(
    ui: &mut egui::Ui,
    eda: &mut EdaState,
    ui_state: &mut UiState,
    pal: &theme::ThemePalette,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Steps:").size(10.5).color(pal.text_muted));
        ui.add(egui::Slider::new(&mut ui_state.qpu_vqe_steps, 4..=24));
        ui.label(RichText::new("QAOA p:").size(10.5).color(pal.text_muted));
        ui.add(egui::Slider::new(&mut ui_state.qpu_qaoa_layers, 1..=3));
        if ui.small_button("Re-Run VQE+QAOA").clicked() {
            eda.queue_qpu_suite(ui_state.qpu_vqe_steps, ui_state.qpu_qaoa_layers);
        }
    });
    ui.add_space(4.0);
    theme::well_frame_p(pal).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(ref qpu) = eda.qpu_report {
            ui.label(
                RichText::new(format!(
                    "H2 VQE: E_min={:.5} Ha vs exact {:.5} Ha (|err|={:.5}) | QAOA C4 Max-Cut Ratio={:.3} (C_max={:.1})",
                    qpu.vqe_min_energy_hartree,
                    qpu.vqe_exact_energy_hartree,
                    qpu.vqe_error_hartree,
                    qpu.qaoa_approx_ratio,
                    qpu.qaoa_max_cut
                ))
                .size(11.0)
                .monospace()
                .color(pal.emerald),
            );
            let rect_size = Vec2::new(ui.available_width().max(240.0), 100.0);
            let (rect, _) = ui.allocate_exact_size(rect_size, egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, Rounding::same(4.0), pal.bg_canvas);
            if qpu.vqe_trace.len() >= 2 {
                let n = qpu.vqe_trace.len() - 1;
                let e_min = qpu.vqe_exact_energy_hartree.min(-1.2);
                let e_max = 0.4f64;
                let pts: Vec<Pos2> = qpu
                    .vqe_trace
                    .iter()
                    .enumerate()
                    .map(|(i, (_, e))| {
                        let fx = i as f32 / n as f32;
                        let fy = ((*e - e_min) / (e_max - e_min).max(1e-6)).clamp(0.0, 1.0) as f32;
                        Pos2::new(
                            rect.left() + 8.0 + fx * (rect.width() - 16.0),
                            rect.bottom() - 8.0 - fy * (rect.height() - 16.0),
                        )
                    })
                    .collect();
                painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, pal.cyan)));
            }
            if qpu.qaoa_trace.len() >= 2 {
                let n = qpu.qaoa_trace.len() - 1;
                let pts: Vec<Pos2> = qpu
                    .qaoa_trace
                    .iter()
                    .enumerate()
                    .map(|(i, (_, ratio))| {
                        let fx = i as f32 / n as f32;
                        let fy = ratio.clamp(0.0, 1.0) as f32;
                        Pos2::new(
                            rect.left() + 8.0 + fx * (rect.width() - 16.0),
                            rect.bottom() - 8.0 - fy * (rect.height() - 16.0),
                        )
                    })
                    .collect();
                painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, pal.amber)));
            }
        } else {
            ui.label(
                RichText::new("Click 'Run QPU Suite' or 'Re-Run VQE+QAOA' to compute trajectories.")
                    .size(11.0)
                    .color(pal.text_secondary),
            );
        }
    });
}

fn render_wigner_gkp_subtab(
    ui: &mut egui::Ui,
    eda: &mut EdaState,
    ui_state: &mut UiState,
    pal: &theme::ThemePalette,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Sqz r:").size(10.5).color(pal.text_muted));
        ui.add(egui::Slider::new(&mut eda.qpu_squeezing_r, 0.0..=1.5).max_decimals(2));
        ui.label(RichText::new("GKP delta:").size(10.5).color(pal.text_muted));
        ui.add(egui::Slider::new(&mut eda.qpu_gkp_delta, 0.12..=0.45).max_decimals(2));
        if ui.small_button("Eval W(x,p)+GKP").clicked() {
            eda.queue_qpu_suite(ui_state.qpu_vqe_steps, ui_state.qpu_qaoa_layers);
        }
    });
    ui.add_space(4.0);
    theme::well_frame_p(pal).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(ref qpu) = eda.qpu_report {
            ui.horizontal(|ui| {
                let g = qpu.wigner_grid_n.max(1);
                let side = 115.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::hover());
                let painter = ui.painter_at(rect);
                let max_w = qpu.wigner_grid.iter().copied().fold(1e-6f64, f64::max);
                let cw = rect.width() / g as f32;
                let ch = rect.height() / g as f32;
                for gy in 0..g {
                    for gx in 0..g {
                        let w = qpu.wigner_grid[gy * g + gx];
                        let t = (w / max_w).clamp(0.0, 1.0) as f32;
                        let r = Rect::from_min_size(
                            Pos2::new(rect.left() + gx as f32 * cw, rect.top() + gy as f32 * ch),
                            Vec2::new(cw + 0.5, ch + 0.5),
                        );
                        painter.rect_filled(r, Rounding::ZERO, theme::scientific_colormap(t, pal.is_dark));
                    }
                }
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "CV Squeezing: {:.2} dB (anti {:.2} dB)\nGKP V_neg: {:.4} (min W={:.4})\nGKP Homodyne Syndrome: {}\nRHG Braiding Winding: {:.2} rad",
                            qpu.squeezing_db,
                            qpu.anti_squeezing_db,
                            qpu.gkp_negativity_vol,
                            qpu.gkp_min_wigner,
                            if qpu.gkp_syndrome_ok { "CORRECTED" } else { "OUT_OF_RANGE" },
                            qpu.rhg_braid_winding
                        ))
                        .size(11.0)
                        .monospace()
                        .color(pal.text_primary),
                    );
                });
            });
        } else {
            ui.label(
                RichText::new("Click 'Eval W(x,p)+GKP' to sample Gaussian Wigner, GKP negativity & RHG lattice.")
                    .size(11.0)
                    .color(pal.text_secondary),
            );
        }
    });
}

fn render_photonic_mzi_mode_cards(
    ui: &mut egui::Ui,
    eda: &EdaState,
    ui_state: &UiState,
    pal: &theme::ThemePalette,
) {
    let avail = ui.available_size();
    let card_w = ((avail.x - 16.0) / 3.0).max(160.0);
    let card_h = (avail.y - 6.0).max(120.0);

    ui.horizontal(|ui| {
        // Card 1: Live MZI Transmission Spectrum (wavelength sweep driven by DAC phase)
        theme::well_frame_p(pal).show(ui, |ui| {
            let sz = Vec2::new(card_w, card_h);
            ui.set_min_size(sz);
            ui.set_max_size(sz);
            let (phi0, phi1) = eda.current_phases_rad();
            let dphi = phi0 - phi1;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("MZI SPECTRUM (1.50-1.60 um)")
                        .size(10.5)
                        .strong()
                        .color(pal.cyan),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("dphi={dphi:.2} rad"))
                            .size(10.0)
                            .monospace()
                            .color(pal.amber),
                    );
                });
            });

            let plot_size = Vec2::new(ui.available_width(), (card_h - 30.0).max(60.0));
            let (rect, _) = ui.allocate_exact_size(plot_size, egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, Rounding::same(4.0), pal.bg_canvas);

            for g in 1..4 {
                let gy = rect.min.y + rect.height() * (g as f32 / 4.0);
                painter.line_segment(
                    [Pos2::new(rect.min.x, gy), Pos2::new(rect.max.x, gy)],
                    Stroke::new(0.7_f32, pal.border_subtle),
                );
            }

            let n_pts = 96;
            let ng = eda.mode_2d.as_ref().map(|m| m.group_index).unwrap_or(4.18);
            let n_eff_0 = eda.mode_2d.as_ref().map(|m| m.effective_index).unwrap_or(2.445);
            let dl_m = 50e-6;
            let mut prev_bar: Option<Pos2> = None;
            let mut prev_cross: Option<Pos2> = None;

            for i in 0..=n_pts {
                let frac = i as f64 / n_pts as f64;
                let wl_m = 1.50e-6 + frac * 0.10e-6;
                let (t_bar_raw, t_cross_raw) = diff_photonic_core::evaluate_2mode_mzi_transmission(
                    wl_m, dphi, dl_m, n_eff_0, ng, 1.55e-6,
                );
                let t_bar = t_bar_raw.clamp(1e-4, 1.0);
                let t_cross = t_cross_raw.clamp(1e-4, 1.0);

                let map_y = |v: f64| -> f32 {
                    let norm = if ui_state.plot_db_scale {
                        ((10.0 * v.log10()) + 30.0) / 30.0
                    } else {
                        v
                    };
                    rect.max.y - 6.0 - (norm.clamp(0.0, 1.0) as f32) * (rect.height() - 12.0)
                };
                let px = rect.min.x + 6.0 + frac as f32 * (rect.width() - 12.0);
                let pb = Pos2::new(px, map_y(t_bar));
                let pc = Pos2::new(px, map_y(t_cross));
                if let Some(p0) = prev_bar {
                    painter.line_segment([p0, pb], Stroke::new(1.8_f32, pal.cyan));
                }
                if let Some(p0) = prev_cross {
                    painter.line_segment([p0, pc], Stroke::new(1.6_f32, pal.violet));
                }
                prev_bar = Some(pb);
                prev_cross = Some(pc);
            }

            // 1.55 um marker line
            let mx = rect.center().x;
            painter.line_segment(
                [Pos2::new(mx, rect.min.y), Pos2::new(mx, rect.max.y)],
                Stroke::new(1.0_f32, pal.amber),
            );
            painter.text(
                Pos2::new(rect.min.x + 6.0, rect.min.y + 4.0),
                egui::Align2::LEFT_TOP,
                "Cyan: Bar | Violet: Cross @ 1550 nm",
                egui::FontId::monospace(9.5),
                pal.text_muted,
            );
        });

        // Card 2: 2D Semi-Vectorial TE Waveguide Eigenmode Profile
        theme::well_frame_p(pal).show(ui, |ui| {
            let sz = Vec2::new(card_w, card_h);
            ui.set_min_size(sz);
            ui.set_max_size(sz);
            if let Some(ref mode) = eda.mode_2d {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("TE00 MODE PROFILE")
                            .size(10.5)
                            .strong()
                            .color(pal.blue),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("neff={:.4} | G={:.0}%", mode.effective_index, mode.confinement_factor * 100.0))
                                .size(10.0)
                                .monospace()
                                .color(pal.emerald),
                        );
                    });
                });

                let plot_size = Vec2::new(ui.available_width(), (card_h - 30.0).max(60.0));
                let (rect, _) = ui.allocate_exact_size(plot_size, egui::Sense::hover());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, Rounding::same(4.0), pal.bg_canvas);

                let stride_x = (mode.nx / 42).max(1);
                let stride_y = (mode.ny / 26).max(1);
                let cols = (mode.nx / stride_x).max(1);
                let rows = (mode.ny / stride_y).max(1);
                let cw = rect.width() / cols as f32;
                let ch = rect.height() / rows as f32;
                let max_i = mode
                    .field
                    .iter()
                    .map(|&v| v * v)
                    .fold(1e-12f64, f64::max);

                for r in 0..rows {
                    let sy = r * stride_y;
                    for c in 0..cols {
                        let sx = c * stride_x;
                        let v = mode.field.get(sy * mode.nx + sx).copied().unwrap_or(0.0);
                        let norm = ((v * v) / max_i).sqrt().clamp(0.0, 1.0) as f32;
                        let col = theme::scientific_colormap(norm, pal.is_dark);
                        let cell = Rect::from_min_size(
                            Pos2::new(rect.min.x + c as f32 * cw, rect.min.y + r as f32 * ch),
                            Vec2::new(cw + 0.5, ch + 0.5),
                        );
                        painter.rect_filled(cell, Rounding::ZERO, col);
                    }
                }
            } else {
                ui.label("ModeSolver2D unavailable.");
            }
        });

        // Card 3: Hong-Ou-Mandel Two-Photon Coincidence Dip
        theme::well_frame_p(pal).show(ui, |ui| {
            let sz = Vec2::new(ui.available_width(), card_h);
            ui.set_min_size(sz);
            ui.set_max_size(sz);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("QUANTUM HOM DIP")
                        .size(10.5)
                        .strong()
                        .color(pal.violet),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("V_HOM={:.3}", eda.hom_result.visibility))
                            .size(10.0)
                            .monospace()
                            .color(pal.emerald),
                    );
                });
            });

            let plot_size = Vec2::new(ui.available_width(), (card_h - 30.0).max(60.0));
            let (rect, _) = ui.allocate_exact_size(plot_size, egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, Rounding::same(4.0), pal.bg_canvas);

            let hom = &eda.hom_result;
            let n = hom.delays_ps.len().min(hom.coincidence_curve.len());
            if n >= 2 {
                let d_min = hom.delays_ps.first().copied().unwrap_or(-3.0);
                let d_max = hom.delays_ps.last().copied().unwrap_or(3.0);
                let p_max = hom
                    .coincidence_curve
                    .iter()
                    .copied()
                    .fold(0.55f64, f64::max)
                    .max(0.1);
                let mut prev: Option<Pos2> = None;
                for i in 0..n {
                    let fx = ((hom.delays_ps[i] - d_min) / (d_max - d_min).max(1e-6)) as f32;
                    let fy = (hom.coincidence_curve[i] / p_max).clamp(0.0, 1.0) as f32;
                    let pt = Pos2::new(
                        rect.min.x + 8.0 + fx * (rect.width() - 16.0),
                        rect.max.y - 8.0 - fy * (rect.height() - 16.0),
                    );
                    if let Some(p0) = prev {
                        painter.line_segment([p0, pt], Stroke::new(2.0_f32, pal.emerald));
                    }
                    prev = Some(pt);
                }
            }
            painter.text(
                Pos2::new(rect.min.x + 6.0, rect.min.y + 4.0),
                egui::Align2::LEFT_TOP,
                &format!("P_coinc(0) = {:.4}", hom.p_coinc_zero_delay),
                egui::FontId::monospace(9.5),
                pal.text_muted,
            );
        });
    });
}

fn render_fsm_viewer_tab(
    ui: &mut egui::Ui,
    eda: &EdaState,
    ui_state: &UiState,
    pal: &theme::ThemePalette,
) {
    let Some(ref engine) = eda.ultra_engine else {
        ui.label(
            RichText::new("No active UltraSimEngine compiled yet.")
                .size(11.0)
                .color(pal.text_secondary),
        );
        return;
    };

    if engine.ucdb.fsm_db.fsms.is_empty() {
        ui.label(
            RichText::new(
                "No FSM state registers detected in current RTL. Use `typedef enum` or `localparam` + `case (state)` (try 'AMBA APB (Electronics)' or 'FIFO+QPU').",
            )
            .size(11.0)
            .color(pal.text_secondary),
        );
        return;
    }

    let fsm_key = ui_state
        .selected_fsm
        .as_ref()
        .filter(|k| engine.ucdb.fsm_db.fsms.contains_key(*k))
        .cloned()
        .or_else(|| {
            engine
                .ucdb
                .fsm_db
                .fsms
                .keys()
                .find(|n| n.ends_with("current_state") || n.ends_with("apb_state") || n.ends_with("state"))
                .cloned()
        })
        .unwrap_or_else(|| engine.ucdb.fsm_db.fsms.keys().next().cloned().unwrap());

    let Some(fsm) = engine.ucdb.fsm_db.fsms.get(&fsm_key) else {
        return;
    };

    let state_codes: std::collections::HashMap<String, i64> = engine
        .system
        .modules
        .values()
        .flat_map(|m| {
            m.enum_constants
                .iter()
                .chain(m.parameters.iter())
                .map(|(k, &v)| (k.clone(), v))
        })
        .collect();

    let last_edge = eda
        .fsm_history
        .iter()
        .rev()
        .find(|(_, name, _, _)| name == &fsm_key)
        .map(|(_, _, from, to)| (from.as_str(), to.as_str()));

    let avail = ui.available_size();
    let diagram_w = (avail.x * 0.60).clamp(240.0, 900.0);
    let diagram_h = avail.y.max(130.0);

    ui.horizontal_top(|ui| {
        // Left: State Transition Diagram Canvas
        theme::well_frame_p(pal).show(ui, |ui| {
            let sz = Vec2::new(diagram_w, (diagram_h - 10.0).max(120.0));
            ui.set_min_size(sz);
            ui.set_max_size(sz);

            ui.horizontal(|ui| {
                theme::status_pill(ui, &fsm.name, pal.cyan);
                if let Some(ref cur) = fsm.current_state {
                    theme::status_pill(ui, &format!("CUR: {cur}"), pal.emerald);
                }
                ui.label(
                    RichText::new(format!(
                        "States {}/{} ({:.0}%) | Transitions hit {}",
                        fsm.visited_states.len(),
                        fsm.states.len(),
                        fsm.state_coverage_percentage(),
                        fsm.covered_transitions()
                    ))
                    .size(10.5)
                    .monospace()
                    .color(pal.text_secondary),
                );
            });

            let canvas_sz = Vec2::new(ui.available_width(), (ui.available_height() - 4.0).max(90.0));
            let (rect, _) = ui.allocate_exact_size(canvas_sz, egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, Rounding::same(4.0), pal.bg_canvas);

            let n = fsm.states.len().max(1);
            let cx = rect.center().x;
            let cy = rect.center().y + 4.0;
            let rx = (rect.width() * 0.34).max(40.0);
            let ry = (rect.height() * 0.32).max(28.0);
            let mut node_centers: Vec<(String, Pos2)> = Vec::with_capacity(n);
            for (idx, st) in fsm.states.iter().enumerate() {
                let theta = -std::f32::consts::FRAC_PI_2
                    + (idx as f32 / n as f32) * std::f32::consts::TAU;
                let pos = Pos2::new(cx + rx * theta.cos(), cy + ry * theta.sin());
                node_centers.push((st.clone(), pos));
            }
            let pos_of = |name: &str| -> Option<Pos2> {
                node_centers.iter().find(|(s, _)| s == name).map(|(_, p)| *p)
            };

            // Draw transitions
            for tr in fsm.transitions.values() {
                if tr.hit_count == 0 && !ui_state.fsm_show_all_pairs {
                    continue;
                }
                let (Some(p0), Some(p1)) = (pos_of(&tr.from_state), pos_of(&tr.to_state)) else {
                    continue;
                };
                let delta = p1 - p0;
                let len = delta.length().max(1.0);
                let dir = delta / len;
                let perp = Vec2::new(-dir.y, dir.x);
                let is_latest = last_edge
                    .map(|(f, t)| f == tr.from_state && t == tr.to_state)
                    .unwrap_or(false);
                let (col, width) = if is_latest {
                    (pal.amber, 2.4_f32)
                } else if tr.hit_count > 0 {
                    (pal.cyan, 1.8_f32)
                } else {
                    (
                        Color32::from_rgba_unmultiplied(pal.text_muted.r(), pal.text_muted.g(), pal.text_muted.b(), 65),
                        0.9_f32,
                    )
                };

                let bow = (len * 0.16).clamp(10.0, 28.0);
                let ctrl = Pos2::new((p0.x + p1.x) * 0.5, (p0.y + p1.y) * 0.5) + perp * bow;
                let start_off = p0 + dir * 28.0;
                let end_off = p1 - dir * 32.0;

                let steps = 12usize;
                let mut prev_pt = start_off;
                for k in 1..=steps {
                    let t = k as f32 / steps as f32;
                    let mt = 1.0 - t;
                    let pt = Pos2::new(
                        mt * mt * start_off.x + 2.0 * mt * t * ctrl.x + t * t * end_off.x,
                        mt * mt * start_off.y + 2.0 * mt * t * ctrl.y + t * t * end_off.y,
                    );
                    painter.line_segment([prev_pt, pt], Stroke::new(width, col));
                    prev_pt = pt;
                }

                // Arrowhead at end_off
                let tangent = (end_off - ctrl).normalized();
                let t_perp = Vec2::new(-tangent.y, tangent.x);
                let tip = end_off;
                let a1 = tip - tangent * 8.0 + t_perp * 4.5;
                let a2 = tip - tangent * 8.0 - t_perp * 4.5;
                painter.add(egui::Shape::convex_polygon(vec![tip, a1, a2], col, Stroke::NONE));

                if tr.hit_count > 0 {
                    let badge_pos = Pos2::new(
                        0.25 * start_off.x + 0.5 * ctrl.x + 0.25 * end_off.x,
                        0.25 * start_off.y + 0.5 * ctrl.y + 0.25 * end_off.y,
                    );
                    painter.text(
                        badge_pos,
                        egui::Align2::CENTER_CENTER,
                        format!("{}x", tr.hit_count),
                        egui::FontId::monospace(9.5),
                        if is_latest { pal.amber } else { pal.text_primary },
                    );
                }
            }

            // Draw state capsules
            for (st_name, center) in &node_centers {
                let is_cur = fsm.current_state.as_deref() == Some(st_name.as_str());
                let is_vis = fsm.visited_states.contains(st_name);
                let node_rect = Rect::from_center_size(*center, Vec2::new(82.0, 34.0));
                let fill = if is_cur {
                    pal.bg_selected
                } else if is_vis {
                    pal.bg_elevated
                } else {
                    pal.bg_panel
                };
                let stroke = if is_cur {
                    Stroke::new(2.2_f32, pal.amber)
                } else if is_vis {
                    Stroke::new(1.5_f32, pal.emerald)
                } else {
                    Stroke::new(1.0_f32, pal.border_subtle)
                };
                if is_cur {
                    painter.rect_stroke(
                        node_rect.expand(3.5),
                        Rounding::same(10.0),
                        Stroke::new(1.2_f32, pal.cyan),
                    );
                }
                painter.rect(node_rect, Rounding::same(8.0), fill, stroke);
                let code_str = state_codes
                    .get(st_name)
                    .map(|v| format!("{st_name} [{v}]"))
                    .unwrap_or_else(|| st_name.clone());
                painter.text(
                    Pos2::new(center.x, center.y - if is_cur { 5.0 } else { 0.0 }),
                    egui::Align2::CENTER_CENTER,
                    code_str,
                    egui::FontId::monospace(10.5),
                    if is_cur {
                        pal.cyan
                    } else if is_vis {
                        pal.text_primary
                    } else {
                        pal.text_muted
                    },
                );
                if is_cur {
                    painter.text(
                        Pos2::new(center.x, center.y + 8.5),
                        egui::Align2::CENTER_CENTER,
                        "ACTIVE",
                        egui::FontId::proportional(8.5),
                        pal.amber,
                    );
                }
            }
        });

        // Right: Transition Ledger & Live History
        theme::well_frame_p(pal).show(ui, |ui| {
            ui.set_min_size(Vec2::new((ui.available_width() - 4.0).max(160.0), (diagram_h - 10.0).max(120.0)));
            ui.label(
                RichText::new("TRANSITION HIT LEDGER & TRACE")
                    .size(10.5)
                    .strong()
                    .color(pal.cyan),
            );
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("fsm_ledger_scroll")
                .show(ui, |ui| {
                    let hit_list: Vec<_> = fsm
                        .transitions
                        .values()
                        .filter(|t| t.hit_count > 0)
                        .collect();
                    if hit_list.is_empty() {
                        ui.label(
                            RichText::new("No transitions recorded yet; click Step or 100 ns.")
                                .size(10.0)
                                .color(pal.text_muted),
                        );
                    } else {
                        for tr in hit_list {
                            ui.label(
                                RichText::new(format!(
                                    "{} -> {}  ({} hits)",
                                    tr.from_state, tr.to_state, tr.hit_count
                                ))
                                .size(10.5)
                                .monospace()
                                .color(pal.emerald),
                            );
                        }
                    }
                    ui.separator();
                    ui.label(
                        RichText::new("RECENT TRANSITIONS")
                            .size(10.0)
                            .strong()
                            .color(pal.text_muted),
                    );
                    for (t_ns, name, prev, cur) in eda.fsm_history.iter().rev().take(24) {
                        if name == &fsm_key {
                            ui.label(
                                RichText::new(format!("{t_ns:>6.1}ns | {prev} -> {cur}"))
                                    .size(10.0)
                                    .monospace()
                                    .color(pal.text_primary),
                            );
                        }
                    }
                });
        });
    });
}

fn render_rtl_tab(ui: &mut egui::Ui, eda: &mut EdaState, pal: &theme::ThemePalette) {
    ui.horizontal_wrapped(|ui| {
        theme::status_pill(
            ui,
            if eda.electronics_only { "PURE ELECTRONICS" } else { "ELECTRO-PHOTONIC" },
            if eda.electronics_only { pal.emerald } else { pal.cyan },
        );
        ui.label(RichText::new("DUT:").size(10.0).color(pal.text_muted));
        ui.add_sized(
            [185.0, 18.0],
            egui::TextEdit::singleline(&mut eda.custom_dut_path)
                .font(egui::TextStyle::Monospace)
                .hint_text("path/to/apb_slave.sv"),
        );
        ui.label(RichText::new("TB (opt):").size(10.0).color(pal.text_muted));
        ui.add_sized(
            [185.0, 18.0],
            egui::TextEdit::singleline(&mut eda.custom_tb_path)
                .font(egui::TextStyle::Monospace)
                .hint_text("path/to/tb_apb.sv"),
        );
        if ui
            .small_button(RichText::new("Load Files & Run").color(pal.amber))
            .clicked()
        {
            let dut = eda.custom_dut_path.clone();
            let tb = eda.custom_tb_path.clone();
            eda.load_hdl_paths(&dut, if tb.trim().is_empty() { None } else { Some(&tb) });
        }
    });
    ui.add_space(4.0);

    let cols = if eda.mixed_lang_report.nodes.is_empty() { 1 } else { 2 };
    ui.columns(cols, |columns| {
        theme::well_frame_p(pal).show(&mut columns[0], |ui| {
            egui::ScrollArea::vertical()
                .id_salt("rtl_editor_scroll")
                .show(ui, |ui| {
                    let buf = match eda.active_source_kind {
                        RtlSourceKind::SvDut => &mut eda.rtl_code,
                        RtlSourceKind::SvTestbench => &mut eda.tb_code,
                        RtlSourceKind::DacDriverSv => &mut eda.dac_driver_code,
                        RtlSourceKind::VhdlCtrl => &mut eda.vhdl_code,
                    };
                    ui.add(
                        egui::TextEdit::multiline(buf)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .desired_rows(12),
                    );
                });
        });

        if cols == 2 {
            theme::well_frame_p(pal).show(&mut columns[1], |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!(
                        "MIXED SV + VHDL ELABORATION ({} entities)",
                        eda.mixed_lang_report.vhdl_entities
                    ))
                    .size(10.5)
                    .strong()
                    .color(pal.cyan),
                );
                if let Some(ref err) = eda.mixed_lang_report.parse_error {
                    ui.label(RichText::new(err).size(10.5).color(pal.coral));
                } else {
                    for (inst, unit, lang) in &eda.mixed_lang_report.nodes {
                        ui.label(
                            RichText::new(format!("[{lang}] {inst} : {unit}"))
                                .size(10.5)
                                .monospace()
                                .color(pal.text_primary),
                        );
                    }
                    ui.separator();
                    for (sv_p, dir, v_p, w) in eda.mixed_lang_report.boundary_ports.iter().take(6) {
                        ui.label(
                            RichText::new(format!("{sv_p} ({dir} [{w}]) <-> {v_p}"))
                                .size(10.0)
                                .monospace()
                                .color(pal.text_secondary),
                        );
                    }
                }
            });
        }
    });
}

fn render_research_tab(ui: &mut egui::Ui, eda: &mut EdaState, pal: &theme::ThemePalette) {
    ui.horizontal_wrapped(|ui| {
        for (id, desc) in [
            ("r1", "R1 Cryo-CMOS 4.2K + Nb CPW"),
            ("r2", "R2 SMT Formal DAC Synthesis"),
            ("r3", "R3 Curvilinear ILT Unitary"),
            ("r4", "R4 QEM ZNE + Vibronic"),
            ("r6", "R6 UVM Scoreboard + X-Prop"),
            ("r7", "R7 3D-IC Microfluidics + SSTA"),
            ("r8", "R8 SystemVerilog DPI-C"),
            ("r9", "R9 UltraSim Procedural + SoA"),
        ] {
            if ui
                .add(
                    egui::Button::new(RichText::new(desc).size(10.5).color(pal.text_primary))
                        .fill(pal.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, pal.border_subtle)),
                )
                .clicked()
            {
                eda.queue_research(id);
            }
        }
    });

    ui.add_space(6.0);
    theme::well_frame_p(pal).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(ref rep) = eda.signoff_report {
            ui.label(
                RichText::new(format!(
                    "Pre-Silicon Signoff G1-G8 ({}) | Approved={} | Note: G3-G6 baseline without netlist STA/LEC",
                    rep.design_name, rep.tapeout_approved
                ))
                .size(10.5)
                .strong()
                .color(if rep.tapeout_approved { pal.emerald } else { pal.amber }),
            );
            ui.horizontal_wrapped(|ui| {
                for g in &rep.gates {
                    let col = match g.status {
                        coverage::GateStatus::Pass => pal.emerald,
                        coverage::GateStatus::Fail => pal.coral,
                        coverage::GateStatus::Waived => pal.amber,
                    };
                    ui.label(
                        RichText::new(format!("{}:{} ({})", g.gate_id, g.status, g.measured_value))
                            .size(10.0)
                            .monospace()
                            .color(col),
                    )
                    .on_hover_text(format!("{} | Target: {} | {}", g.name, g.target_criteria, g.details));
                }
            });
            ui.separator();
        }
        if let Some(ref res) = eda.workbench.last_research {
            ui.label(
                RichText::new(format!(
                    "Research Suite: R1(Cryo)={} | R2(SMT)={} | R3(ILT Fid {:.4}) | R4(QEM)={} | Overall={}",
                    res.r1_cryo.satisfies_cryo_spec,
                    res.r2_formal_smt.formal_safety_passed,
                    res.r3_litho_unitary.curvilinear_unitary_fidelity,
                    res.r4_qem_vibronic.qem_passed,
                    res.all_tracks_passed
                ))
                .size(11.0)
                .monospace()
                .color(if res.all_tracks_passed { pal.emerald } else { pal.amber }),
            );
        } else if !eda.workbench.last_track_outputs.is_empty() {
            for (track, summary) in &eda.workbench.last_track_outputs {
                ui.label(
                    RichText::new(format!("{track}: {summary}"))
                        .size(10.5)
                        .monospace()
                        .color(pal.cyan),
                );
            }
        } else {
            ui.label(
                RichText::new("Click any Research Track button (R1-R4, R6-R9) or 'Run Full Signoff G1-G8' to execute benchmarks off-thread.")
                    .size(11.0)
                    .color(pal.text_secondary),
            );
        }
    });
}
