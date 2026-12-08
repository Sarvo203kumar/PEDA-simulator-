//! Left Obsidian Dock: Design Hierarchy, 3D PBR GDSII Layer Stack, and Live Net Watchlist.

use crate::app_state::{EdaState, HierarchyKind, HierarchyNode, UiState};
use crate::ui::theme;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{self, RichText, Rounding, Stroke, Vec2};
use bevy_egui::EguiContexts;

pub fn hierarchy_panel_system(
    mut contexts: EguiContexts,
    mut eda: ResMut<EdaState>,
    mut ui_state: ResMut<UiState>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    if !ui_state.show_left_panel || !crate::ui::primary_window_ready(&windows) {
        return;
    }

    let ctx = contexts.ctx_mut();
    let pal = theme::palette(ui_state.theme_mode);
    egui::SidePanel::left("hierarchy_left_dock")
        .resizable(true)
        .default_width(256.0)
        .min_width(210.0)
        .max_width(360.0)
        .frame(
            egui::Frame::none()
                .fill(pal.bg_panel)
                .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                .inner_margin(egui::Margin::same(10.0)),
        )
        .show(ctx, |ui| {
            // Section 1: CAD Layer Stack Visibility & Palette
            let vis_count = eda.layer_visibility.iter().filter(|l| l.visible).count();
            let tot_layers = eda.layer_visibility.len();
            theme::section_header_p(
                ui,
                &pal,
                "3D PBR LAYER STACK",
                Some((&format!("{vis_count}/{tot_layers} ON"), pal.cyan)),
            );
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                if ui
                    .small_button(RichText::new("All On").size(10.5))
                    .clicked()
                {
                    for l in &mut eda.layer_visibility {
                        l.visible = true;
                    }
                }
                if ui
                    .small_button(RichText::new("Optics Only").size(10.5))
                    .clicked()
                {
                    for l in &mut eda.layer_visibility {
                        l.visible = l.is_optical;
                    }
                }
                if ui
                    .small_button(RichText::new("Hide Sub").size(10.5))
                    .clicked()
                {
                    for l in &mut eda.layer_visibility {
                        if l.is_substrate {
                            l.visible = false;
                        }
                    }
                }
            });
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .id_salt("layer_stack_scroll")
                .max_height(195.0)
                .show(ui, |ui| {
                    for layer in &mut eda.layer_visibility {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut layer.visible, "");
                            let col = egui::Color32::from_rgb(
                                (layer.color[0] * 255.0) as u8,
                                (layer.color[1] * 255.0) as u8,
                                (layer.color[2] * 255.0) as u8,
                            );
                            let (dot_rect, _) = ui
                                .allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                            ui.painter().rect_filled(dot_rect, Rounding::same(3.0), col);
                            ui.label(
                                RichText::new(&layer.name)
                                    .size(11.0)
                                    .color(if layer.visible {
                                        pal.text_primary
                                    } else {
                                        pal.text_muted
                                    }),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("{}", layer.shape_count))
                                            .size(10.0)
                                            .monospace()
                                            .color(pal.text_muted),
                                    );
                                },
                            );
                        });
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            // Section 2: Unified Hierarchy Tree (UltraSim + Photonic QPU)
            theme::section_header_p(ui, &pal, "UNIFIED DESIGN HIERARCHY", None);
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .id_salt("hierarchy_tree_scroll")
                .max_height(210.0)
                .show(ui, |ui| {
                    let mut picked: Option<(bool, String)> = None;
                    for node in &eda.hierarchy_tree {
                        render_hierarchy_node(ui, node, &ui_state, &pal, &mut picked);
                    }
                    if let Some((is_net, name)) = picked {
                        if is_net {
                            ui_state.selected_signal = Some(name);
                        } else {
                            ui_state.selected_cell = Some(name);
                        }
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            // Section 3: Live Signal Watchlist
            theme::section_header_p(
                ui,
                &pal,
                "LIVE SIGNAL WATCH",
                Some((ui_state.wave_radix.label(), pal.blue)),
            );
            ui.add_space(4.0);

            let radix = ui_state.wave_radix;
            egui::ScrollArea::vertical()
                .id_salt("watch_signals_scroll")
                .show(ui, |ui| {
                    for trace in &eda.traces {
                        let is_sel = ui_state.selected_signal.as_deref() == Some(trace.name.as_str());
                        let val_str = trace.format_latest(radix);
                        let val_col = if val_str.contains('X') || val_str.contains('?') {
                            pal.coral
                        } else if trace.is_analog {
                            pal.amber
                        } else {
                            pal.cyan
                        };

                        let resp = egui::Frame::none()
                            .fill(if is_sel {
                                pal.bg_selected
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .rounding(Rounding::same(4.0))
                            .inner_margin(egui::Margin::symmetric(5.0, 2.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&trace.name)
                                            .size(10.5)
                                            .monospace()
                                            .color(if is_sel {
                                                pal.text_primary
                                            } else {
                                                pal.text_secondary
                                            }),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(&val_str)
                                                    .size(10.5)
                                                    .monospace()
                                                    .strong()
                                                    .color(val_col),
                                            );
                                        },
                                    );
                                });
                            });
                        if resp.response.interact(egui::Sense::click()).clicked() {
                            ui_state.selected_signal = Some(trace.name.clone());
                        }
                    }
                });
        });
}

fn render_hierarchy_node(
    ui: &mut egui::Ui,
    node: &HierarchyNode,
    ui_state: &UiState,
    pal: &theme::ThemePalette,
    picked: &mut Option<(bool, String)>,
) {
    let tag_color = match node.kind {
        HierarchyKind::Module => pal.cyan,
        HierarchyKind::PhotonicsBlock => pal.amber,
        HierarchyKind::VerilogBlock => pal.blue,
        HierarchyKind::SvaGroup => pal.emerald,
        HierarchyKind::Net(_) => pal.text_secondary,
    };

    if node.children.is_empty() {
        let selected = ui_state.selected_signal.as_deref() == Some(node.name.as_str())
            || ui_state.selected_cell.as_deref() == Some(node.name.as_str());
        if ui
            .selectable_label(
                selected,
                RichText::new(&node.name).size(11.0).color(tag_color),
            )
            .clicked()
        {
            *picked = Some((matches!(node.kind, HierarchyKind::Net(_)), node.name.clone()));
        }
    } else {
        egui::CollapsingHeader::new(RichText::new(&node.name).size(11.0).strong().color(tag_color))
            .default_open(true)
            .show(ui, |ui| {
                for child in &node.children {
                    render_hierarchy_node(ui, child, ui_state, pal, picked);
                }
            });
    }
}
