//! Interactive KLayout-Style 2D CAD Canvas + Dynamic 2D/3D Split Viewport Arbiter.

use crate::app_state::{
    DiagnosticSeverity, EdaState, HeatmapKind, TransformTool, UiState, ViewMode,
};
use crate::ui::theme;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2,
};
use bevy_egui::EguiContexts;
use layout_sim::{Box2D, Layout, Point, Transform as LayoutTransform};

const MAX_2D_PRIMS: usize = 8_000;

fn compose_tf_2d(parent: &LayoutTransform, child: &LayoutTransform) -> LayoutTransform {
    use layout_sim::Orientation;
    let disp = parent.apply_point(child.displacement);
    let px = parent.apply_point(child.apply_point(Point::new(1, 0)));
    let py = parent.apply_point(child.apply_point(Point::new(0, 1)));
    let orient = match ((px.x - disp.x, px.y - disp.y), (py.x - disp.x, py.y - disp.y)) {
        ((1, 0), (0, 1)) => Orientation::R0,
        ((0, 1), (-1, 0)) => Orientation::R90,
        ((-1, 0), (0, -1)) => Orientation::R180,
        ((0, -1), (1, 0)) => Orientation::R270,
        ((1, 0), (0, -1)) => Orientation::M0,
        ((0, -1), (-1, 0)) => Orientation::M90,
        ((-1, 0), (0, 1)) => Orientation::M180,
        ((0, 1), (1, 0)) => Orientation::M270,
        _ => Orientation::R0,
    };
    LayoutTransform::new(disp.x, disp.y, orient)
}

#[allow(clippy::too_many_arguments)]
fn draw_layout_cell_2d(
    painter: &egui::Painter,
    layout: &Layout,
    cell_idx: usize,
    acc_tf: LayoutTransform,
    depth: usize,
    dbu_to_screen: &impl Fn(f64, f64) -> Pos2,
    layer_styles: &[(bool, Color32)],
    view_world_clip: &Rect,
    drawn: &mut usize,
) {
    if depth > 6 || *drawn >= MAX_2D_PRIMS {
        return;
    }
    let Some(cell) = layout.cells.get(cell_idx) else {
        return;
    };
    for (l_idx, store) in cell.layer_shapes.iter().enumerate() {
        if *drawn >= MAX_2D_PRIMS {
            break;
        }
        let (vis, base_col) = layer_styles
            .get(l_idx)
            .copied()
            .unwrap_or((true, Color32::from_rgb(56, 189, 248)));
        if !vis {
            continue;
        }
        let fill = Color32::from_rgba_unmultiplied(base_col.r(), base_col.g(), base_col.b(), 64);
        let stroke = Stroke::new(1.0_f32, base_col);

        for b in &store.boxes.boxes {
            if *drawn >= MAX_2D_PRIMS {
                break;
            }
            let tb = acc_tf.apply_bbox(*b);
            let p_min = dbu_to_screen(tb.min.x as f64, tb.max.y as f64);
            let p_max = dbu_to_screen(tb.max.x as f64, tb.min.y as f64);
            let rect = Rect::from_two_pos(p_min, p_max);
            if !rect.intersects(*view_world_clip) || (rect.width() < 0.7 && rect.height() < 0.7) {
                continue;
            }
            painter.rect(rect, Rounding::ZERO, fill, stroke);
            // KLayout-style crisp layer-dependent stipple hatch when zoomed in enough
            if rect.width() >= 10.0 && rect.height() >= 10.0 {
                let step = 8.0_f32;
                let mut offset = 0.0_f32;
                let hatch_col = Color32::from_rgba_unmultiplied(
                    base_col.r(),
                    base_col.g(),
                    base_col.b(),
                    95,
                );
                if l_idx % 2 == 0 {
                    while offset < rect.width() + rect.height() && offset < 240.0 {
                        let sx = (rect.left() + offset).min(rect.right());
                        let sy = rect.top() + (offset - rect.width()).max(0.0);
                        let ex = rect.left() + (offset - rect.height()).max(0.0);
                        let ey = (rect.top() + offset).min(rect.bottom());
                        painter.line_segment([Pos2::new(sx, sy), Pos2::new(ex, ey)], Stroke::new(0.8_f32, hatch_col));
                        offset += step;
                    }
                } else {
                    while offset < rect.width() && offset < 240.0 {
                        let x = rect.left() + offset;
                        painter.line_segment(
                            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                            Stroke::new(0.7_f32, hatch_col),
                        );
                        offset += step;
                    }
                }
            }
            *drawn += 1;
        }

        for slice in store.polygon_slices() {
            if *drawn >= MAX_2D_PRIMS {
                break;
            }
            let s = slice.offset as usize;
            let e = s + slice.len as usize;
            let verts = &store.polygons.vertex_pool[s..e];
            if verts.len() < 3 {
                continue;
            }
            let screen_pts: Vec<Pos2> = verts
                .iter()
                .map(|v| {
                    let tv = acc_tf.apply_point(*v);
                    dbu_to_screen(tv.x as f64, tv.y as f64)
                })
                .collect();
            let bbox = Rect::from_points(&screen_pts);
            if !bbox.intersects(*view_world_clip) {
                continue;
            }
            painter.add(egui::Shape::closed_line(screen_pts, stroke));
            *drawn += 1;
        }
    }

    for inst in &cell.instances {
        if *drawn >= MAX_2D_PRIMS {
            break;
        }
        let next_tf = compose_tf_2d(&acc_tf, &inst.transform);
        draw_layout_cell_2d(
            painter,
            layout,
            inst.cell_index,
            next_tf,
            depth + 1,
            dbu_to_screen,
            layer_styles,
            view_world_clip,
            drawn,
        );
    }
}

fn snap_dbu(val_dbu: i64, dbu_nm: f64, snap_nm: i64) -> i64 {
    let step = ((snap_nm as f64 / dbu_nm).round() as i64).max(1);
    ((val_dbu as f64 / step as f64).round() as i64) * step
}

fn render_klayout_canvas(
    ui: &mut egui::Ui,
    eda: &mut EdaState,
    ui_state: &mut UiState,
    pal: &theme::ThemePalette,
) {
    // 2D CAD Sub-Toolbar
    ui.horizontal_wrapped(|ui| {
        theme::status_pill(ui, "KLAYOUT 2D CAD", pal.cyan);
        for (tool, lbl) in [
            (TransformTool::Select, "Select / Pan"),
            (TransformTool::MoveXY, "Move XY"),
            (TransformTool::Ruler, "Ruler"),
        ] {
            let active = ui_state.transform_tool == tool;
            if ui
                .selectable_label(active, RichText::new(lbl).size(10.5).color(if active { pal.cyan } else { pal.text_primary }))
                .clicked()
            {
                ui_state.transform_tool = tool;
            }
        }
        ui.separator();
        ui.label(RichText::new("Grid:").size(10.0).color(pal.text_muted));
        for snap in [50, 100, 500] {
            if ui
                .selectable_label(ui_state.grid_snap_nm == snap, RichText::new(format!("{snap}nm")).size(10.0))
                .clicked()
            {
                ui_state.grid_snap_nm = snap;
            }
        }
        if ui.small_button("Fit").clicked() {
            ui_state.layout_2d_fit_req = true;
        }
        let has_ruler = ui_state.ruler_p1_dbu.is_some();
        if ui
            .add_enabled(has_ruler, egui::Button::new(RichText::new("Clr Ruler").size(10.0)))
            .on_disabled_hover_text("Draw a measurement with the Ruler tool first.")
            .clicked()
        {
            ui_state.ruler_p1_dbu = None;
            ui_state.ruler_p2_dbu = None;
        }
    });
    ui.separator();

    let avail = ui.available_size();
    let canvas_size = Vec2::new(avail.x.max(120.0), avail.y.max(120.0));
    let (rect, resp) = ui.allocate_exact_size(canvas_size, Sense::click_and_drag());
    let bg_mode = ui_state.canvas_bg_override.unwrap_or(ui_state.theme_mode);
    let canvas_pal = theme::palette(bg_mode);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Rounding::same(4.0), canvas_pal.bg_canvas);

    let Some(ref layout) = eda.active_layout.clone() else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "No active Layout loaded.",
            FontId::proportional(13.0),
            canvas_pal.text_secondary,
        );
        return;
    };

    let tops = layout.top_cells();
    let top_idx = tops.first().copied().unwrap_or(0);
    let mut layout_clone = layout.clone();
    let mut bbox = layout_clone.compute_cell_bbox(top_idx);
    if bbox.width() <= 0 || bbox.height() <= 0 {
        bbox = Box2D::from_coords(0, 0, 100_000, 100_000);
    }

    if let Some(target_box) = ui_state.jump_to_bbox_req.take() {
        ui_state.layout_2d_center_dbu = [
            (target_box.min.x + target_box.max.x) as f64 * 0.5,
            (target_box.min.y + target_box.max.y) as f64 * 0.5,
        ];
        let bw = target_box.width().max(200) as f32;
        let bh = target_box.height().max(200) as f32;
        ui_state.layout_2d_zoom = ((rect.width() * 0.45 / bw).min(rect.height() * 0.45 / bh)).clamp(1e-5, 2.0);
    } else if ui_state.layout_2d_fit_req {
        ui_state.layout_2d_center_dbu = [
            (bbox.min.x + bbox.max.x) as f64 * 0.5,
            (bbox.min.y + bbox.max.y) as f64 * 0.5,
        ];
        let bw = bbox.width().max(100) as f32;
        let bh = bbox.height().max(100) as f32;
        ui_state.layout_2d_zoom =
            ((rect.width() * 0.84 / bw).min(rect.height() * 0.84 / bh)).clamp(1e-5, 2.0);
        ui_state.layout_2d_fit_req = false;
    }

    let dbu_nm = (layout.dbu * 1e9).max(0.001);
    let center_screen = rect.center();

    // Pointer Zoom & Coordinate transforms
    if resp.hovered() {
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll.abs() > 0.1 {
            let factor = (1.0 + scroll * 0.0015).clamp(0.75, 1.35);
            ui_state.layout_2d_zoom = (ui_state.layout_2d_zoom * factor).clamp(1e-5, 5.0);
        }
    }

    let zoom = ui_state.layout_2d_zoom;
    let cx = ui_state.layout_2d_center_dbu[0];
    let cy = ui_state.layout_2d_center_dbu[1];

    let dbu_to_screen = |dx: f64, dy: f64| -> Pos2 {
        Pos2::new(
            center_screen.x + ((dx - cx) as f32) * zoom,
            center_screen.y - ((dy - cy) as f32) * zoom,
        )
    };
    let screen_to_dbu = |pos: Pos2| -> (i64, i64) {
        let dx = cx + ((pos.x - center_screen.x) / zoom) as f64;
        let dy = cy - ((pos.y - center_screen.y) / zoom) as f64;
        (dx.round() as i64, dy.round() as i64)
    };

    // Draw background coordinate grid (~80 px spacing)
    let target_grid_px = 64.0_f64;
    let raw_step_um = (target_grid_px / zoom as f64) * dbu_nm * 1e-3;
    let pow10 = 10.0_f64.powf(raw_step_um.max(1e-3).log10().floor());
    let grid_um = pow10 * if raw_step_um / pow10 > 5.0 { 5.0 } else if raw_step_um / pow10 > 2.0 { 2.0 } else { 1.0 };
    let grid_dbu = (grid_um * 1000.0 / dbu_nm).max(1.0);
    let (vis_min_x, vis_max_y) = screen_to_dbu(rect.left_top());
    let (vis_max_x, vis_min_y) = screen_to_dbu(rect.right_bottom());
    let gx0 = (vis_min_x as f64 / grid_dbu).floor() as i64;
    let gx1 = (vis_max_x as f64 / grid_dbu).ceil() as i64;
    let gy0 = (vis_min_y as f64 / grid_dbu).floor() as i64;
    let gy1 = (vis_max_y as f64 / grid_dbu).ceil() as i64;
    if (gx1 - gx0) < 60 && (gy1 - gy0) < 60 {
        for gx in gx0..=gx1 {
            let wx = gx as f64 * grid_dbu;
            let sp = dbu_to_screen(wx, cy);
            painter.line_segment(
                [Pos2::new(sp.x, rect.top()), Pos2::new(sp.x, rect.bottom())],
                Stroke::new(0.6_f32, canvas_pal.grid_line),
            );
        }
        for gy in gy0..=gy1 {
            let wy = gy as f64 * grid_dbu;
            let sp = dbu_to_screen(cx, wy);
            painter.line_segment(
                [Pos2::new(rect.left(), sp.y), Pos2::new(rect.right(), sp.y)],
                Stroke::new(0.6_f32, canvas_pal.grid_line),
            );
        }
    }

    // Optional GPU Grid2D Multiphysics Heatmap Field (Thermal / IR Drop / Litho / Metal Fill)
    if eda.active_heatmap != HeatmapKind::None {
        if let Some(ref phys) = eda.physical_report {
            if let Some((grid, _units)) = phys.active_grid(eda.active_heatmap) {
                let gw = phys.grid_width.max(1);
                let gh = phys.grid_height.max(1);
                let lb = phys.layout_bbox_dbu;
                let min_v = grid.iter().copied().fold(f64::MAX, f64::min);
                let max_v = grid.iter().copied().fold(f64::MIN, f64::max);
                let span_v = (max_v - min_v).max(1e-6);
                let cw = lb.width() as f64 / gw as f64;
                let ch = lb.height() as f64 / gh as f64;
                for gy in 0..gh {
                    for gx in 0..gw {
                        let val = grid[gy * gw + gx];
                        let t = ((val - min_v) / span_v) as f32;
                        let x0 = lb.min.x as f64 + gx as f64 * cw;
                        let y0 = lb.min.y as f64 + gy as f64 * ch;
                        let p0 = dbu_to_screen(x0, y0 + ch);
                        let p1 = dbu_to_screen(x0 + cw, y0);
                        let cell_rect = Rect::from_two_pos(p0, p1);
                        if cell_rect.intersects(rect) {
                            painter.rect_filled(
                                cell_rect,
                                Rounding::ZERO,
                                theme::scientific_colormap(t, canvas_pal.is_dark),
                            );
                        }
                    }
                }
            }
        }
    }

    // Build Layer style lookup from `eda.layer_visibility` paired with `layout.layers`
    let layer_styles: Vec<(bool, Color32)> = layout
        .layers
        .iter()
        .map(|info| {
            if let Some(lv) = eda
                .layer_visibility
                .iter()
                .find(|l| l.layer_id == info.layer && l.datatype == info.datatype)
                .or_else(|| eda.layer_visibility.iter().find(|l| l.layer_id == info.layer))
            {
                let c = Color32::from_rgb(
                    (lv.color[0] * 255.0).clamp(0.0, 255.0) as u8,
                    (lv.color[1] * 255.0).clamp(0.0, 255.0) as u8,
                    (lv.color[2] * 255.0).clamp(0.0, 255.0) as u8,
                );
                (lv.visible, c)
            } else {
                (true, canvas_pal.cyan)
            }
        })
        .collect();

    let mut drawn = 0usize;
    draw_layout_cell_2d(
        &painter,
        layout,
        top_idx,
        LayoutTransform::default(),
        0,
        &dbu_to_screen,
        &layer_styles,
        &rect,
        &mut drawn,
    );

    // Instance boundaries & labels
    for meta in &eda.scene_instances {
        let b = meta.world_bbox_dbu;
        let r = Rect::from_two_pos(
            dbu_to_screen(b.min.x as f64, b.max.y as f64),
            dbu_to_screen(b.max.x as f64, b.min.y as f64),
        );
        if !r.intersects(rect) {
            continue;
        }
        let is_sel = ui_state.selected_instance_id == Some(meta.id);
        let col = if is_sel {
            canvas_pal.amber
        } else if meta.pinned {
            canvas_pal.violet
        } else {
            Color32::from_rgba_unmultiplied(canvas_pal.text_muted.r(), canvas_pal.text_muted.g(), canvas_pal.text_muted.b(), 140)
        };
        painter.rect_stroke(r, Rounding::ZERO, Stroke::new(if is_sel { 2.0_f32 } else { 0.8_f32 }, col));
        if r.width() > 36.0 && r.height() > 16.0 {
            let tag = if meta.pinned {
                format!("{} [PIN]", meta.cell_name)
            } else {
                meta.cell_name.clone()
            };
            painter.text(
                r.left_top() + Vec2::new(4.0, 2.0),
                Align2::LEFT_TOP,
                tag,
                FontId::monospace(9.5),
                col,
            );
        }
    }

    // Active drag ghost preview in MoveXY
    if let (Some((inst_id, _, _)), Some((dx_dbu, dy_dbu))) =
        (ui_state.layout_2d_dragging_inst, ui_state.drag_preview_dbu)
    {
        if let Some(meta) = eda.scene_instances.iter().find(|m| m.id == inst_id) {
            let sdx = snap_dbu(dx_dbu, dbu_nm, ui_state.grid_snap_nm);
            let sdy = snap_dbu(dy_dbu, dbu_nm, ui_state.grid_snap_nm);
            let b = meta.world_bbox_dbu;
            let gr = Rect::from_two_pos(
                dbu_to_screen((b.min.x + sdx) as f64, (b.max.y + sdy) as f64),
                dbu_to_screen((b.max.x + sdx) as f64, (b.min.y + sdy) as f64),
            );
            painter.rect(
                gr,
                Rounding::ZERO,
                Color32::from_rgba_unmultiplied(canvas_pal.emerald.r(), canvas_pal.emerald.g(), canvas_pal.emerald.b(), 40),
                Stroke::new(2.0_f32, canvas_pal.emerald),
            );
        }
    }

    // DRC / IR / LVS Violation Markers
    for (idx, d) in eda.diagnostics.iter().enumerate() {
        let b = d.world_bbox_dbu;
        let dr = Rect::from_two_pos(
            dbu_to_screen(b.min.x as f64, b.max.y as f64),
            dbu_to_screen(b.max.x as f64, b.min.y as f64),
        );
        if !dr.intersects(rect) {
            continue;
        }
        let col = match d.severity {
            DiagnosticSeverity::Error => canvas_pal.coral,
            DiagnosticSeverity::Warning => canvas_pal.amber,
            DiagnosticSeverity::Info => canvas_pal.cyan,
        };
        let sw = if eda.selected_diagnostic == Some(idx) { 2.4_f32 } else { 1.4_f32 };
        painter.rect_stroke(dr.expand(3.0), Rounding::same(2.0), Stroke::new(sw, col));
        painter.line_segment([dr.left_top(), dr.right_bottom()], Stroke::new(sw, col));
        painter.line_segment([dr.right_top(), dr.left_bottom()], Stroke::new(sw, col));
    }

    // DX/DY Ruler Overlay
    if let (Some(p1), Some(p2)) = (ui_state.ruler_p1_dbu, ui_state.ruler_p2_dbu) {
        let s1 = dbu_to_screen(p1.0 as f64, p1.1 as f64);
        let s2 = dbu_to_screen(p2.0 as f64, p2.1 as f64);
        let rcol = canvas_pal.ruler_color;
        painter.line_segment([s1, s2], Stroke::new(1.8_f32, rcol));
        painter.circle_filled(s1, 3.5_f32, rcol);
        painter.circle_filled(s2, 3.5_f32, rcol);
        let dx_um = (p2.0 - p1.0) as f64 * dbu_nm * 1e-3;
        let dy_um = (p2.1 - p1.1) as f64 * dbu_nm * 1e-3;
        let dist = dx_um.hypot(dy_um);
        painter.text(
            s2 + Vec2::new(8.0, -8.0),
            Align2::LEFT_BOTTOM,
            format!("dX={dx_um:.2} dY={dy_um:.2} | L={dist:.2} um"),
            FontId::monospace(10.5),
            rcol,
        );
    }

    // Pointer Interaction: Pan / Click-Select / MoveXY / Ruler
    let shift_down = ui.input(|i| i.modifiers.shift);
    if resp.dragged_by(egui::PointerButton::Middle)
        || (resp.dragged_by(egui::PointerButton::Primary)
            && (shift_down || ui_state.transform_tool == TransformTool::Select))
    {
        let delta = resp.drag_delta();
        ui_state.layout_2d_center_dbu[0] -= (delta.x / zoom) as f64;
        ui_state.layout_2d_center_dbu[1] += (delta.y / zoom) as f64;
    }

    if let Some(pointer_pos) = resp.interact_pointer_pos() {
        let (px_dbu, py_dbu) = screen_to_dbu(pointer_pos);
        let cursor_um_x = px_dbu as f64 * dbu_nm * 1e-3;
        let cursor_um_y = py_dbu as f64 * dbu_nm * 1e-3;
        painter.text(
            Pos2::new(rect.left() + 8.0, rect.bottom() - 8.0),
            Align2::LEFT_BOTTOM,
            format!(
                "({cursor_um_x:.2}, {cursor_um_y:.2}) um | grid {:.0}nm | {drawn} shapes | {}",
                ui_state.grid_snap_nm,
                if eda.active_heatmap == HeatmapKind::None { "Mask View" } else { eda.active_heatmap.label() }
            ),
            FontId::monospace(10.0),
            canvas_pal.text_secondary,
        );

        match ui_state.transform_tool {
            TransformTool::Select => {
                if resp.clicked() {
                    let qbox = Box2D::from_coords(px_dbu - 10, py_dbu - 10, px_dbu + 10, py_dbu + 10);
                    let hits = eda.active_spatial_index.query_intersecting(&qbox);
                    let hit_id = hits.first().copied().or_else(|| {
                        eda.scene_instances
                            .iter()
                            .find(|m| m.world_bbox_dbu.intersects(&qbox))
                            .map(|m| m.id)
                    });
                    if let Some(id) = hit_id {
                        ui_state.selected_instance_id = Some(id);
                        if let Some(meta) = eda.scene_instances.iter().find(|m| m.id == id) {
                            ui_state.selected_cell = Some(meta.cell_name.clone());
                        }
                    }
                }
            }
            TransformTool::MoveXY => {
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    let qbox = Box2D::from_coords(px_dbu - 15, py_dbu - 15, px_dbu + 15, py_dbu + 15);
                    if let Some(hit_id) = eda
                        .active_spatial_index
                        .query_intersecting(&qbox)
                        .first()
                        .copied()
                        .or(ui_state.selected_instance_id)
                    {
                        ui_state.selected_instance_id = Some(hit_id);
                        ui_state.layout_2d_dragging_inst = Some((hit_id, px_dbu, py_dbu));
                        ui_state.drag_preview_dbu = Some((0, 0));
                    }
                } else if resp.dragged_by(egui::PointerButton::Primary) {
                    if let Some((_, sx, sy)) = ui_state.layout_2d_dragging_inst {
                        ui_state.drag_preview_dbu = Some((px_dbu - sx, py_dbu - sy));
                    }
                }
            }
            TransformTool::Ruler => {
                let sx = snap_dbu(px_dbu, dbu_nm, ui_state.grid_snap_nm);
                let sy = snap_dbu(py_dbu, dbu_nm, ui_state.grid_snap_nm);
                if resp.drag_started_by(egui::PointerButton::Primary) || resp.clicked() {
                    if !ui_state.ruler_active_drag && resp.clicked() && ui_state.ruler_p1_dbu.is_some() {
                        ui_state.ruler_p2_dbu = Some((sx, sy));
                    } else {
                        ui_state.ruler_p1_dbu = Some((sx, sy));
                        ui_state.ruler_p2_dbu = Some((sx, sy));
                        ui_state.ruler_active_drag = resp.drag_started_by(egui::PointerButton::Primary);
                    }
                } else if resp.dragged_by(egui::PointerButton::Primary) {
                    ui_state.ruler_p2_dbu = Some((sx, sy));
                }
            }
        }
    }

    if resp.drag_stopped() {
        if let Some((inst_id, sx, sy)) = ui_state.layout_2d_dragging_inst.take() {
            if let Some((dx, dy)) = ui_state.drag_preview_dbu.take() {
                let _ = (sx, sy);
                eda.move_instance_by_dbu(inst_id, dx, dy, ui_state.grid_snap_nm);
            }
        }
        ui_state.ruler_active_drag = false;
    }
}

/// Manages Central 2D KLayout / 3D / Split Viewport rects and draws the 2D CAD view when active.
pub fn klayout_2d_panel_system(
    mut contexts: EguiContexts,
    mut eda: ResMut<EdaState>,
    mut ui_state: ResMut<UiState>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    if !crate::ui::primary_window_ready(&windows) {
        ui_state.viewport_3d_rect = None;
        return;
    }
    let ctx = contexts.ctx_mut();
    let pal = theme::palette(ui_state.theme_mode);
    let avail = ctx.available_rect();

    match ui_state.view_mode {
        ViewMode::Stack3D => {
            ui_state.viewport_3d_rect = Some([avail.min.x, avail.min.y, avail.max.x, avail.max.y]);
        }
        ViewMode::Layout2D => {
            ui_state.viewport_3d_rect = None;
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(pal.bg_panel)
                        .inner_margin(egui::Margin::same(6.0)),
                )
                .show(ctx, |ui| {
                    render_klayout_canvas(ui, &mut eda, &mut ui_state, &pal);
                });
        }
        ViewMode::Split2d3d => {
            let split_w = (avail.width() * 0.48).clamp(240.0, (avail.width() - 220.0).max(240.0));
            let panel_resp = egui::SidePanel::left("klayout_split_2d_dock")
                .resizable(true)
                .default_width(split_w)
                .min_width(220.0)
                .max_width((avail.width() - 200.0).max(260.0))
                .frame(
                    egui::Frame::none()
                        .fill(pal.bg_panel)
                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                        .inner_margin(egui::Margin::same(6.0)),
                )
                .show(ctx, |ui| {
                    render_klayout_canvas(ui, &mut eda, &mut ui_state, &pal);
                });
            let after = ctx.available_rect();
            let left_x = panel_resp.response.rect.max.x.max(after.min.x);
            if after.max.x > left_x + 40.0 {
                ui_state.viewport_3d_rect = Some([left_x, after.min.y, after.max.x, after.max.y]);
            } else {
                ui_state.viewport_3d_rect = None;
            }
        }
    }
}
