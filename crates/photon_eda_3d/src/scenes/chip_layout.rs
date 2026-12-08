//! 3D Photonic & CMOS Chip Layout Extruder:
//! - Multi-format ingestion (`GDSII` RT_BOUNDARY/RT_PATH/SREF/AREF/STRANS, `OASIS`, `LEF`/`DEF`)
//! - Concave-safe 2D ear-clipping triangulation & outward side-wall winding
//! - Batched `(layer, datatype, tile)` meshes with explicit GPU handle GC & PDK layer resolution
//! - Retained `active_layout` + `PackedSpatialIndex` for 2D/3D picking & XY-grid repositioning

use crate::app_state::{
    ChipLayer, DiagnosticSeverity, EdaState, GdsSceneSource, GdsStats, HeatmapKind, LayerVis,
    Scene3dMode, SceneInstanceMeta, TransformTool, UiState,
};
use crate::materials::{build_layer_material, get_layer_config_for_pdk, grid_floor_material, LayerConfig};
use crate::ui::theme;
use crate::workspace_paths;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiContexts;
use diff_photonic_pdk::PhotonicPdk;
use layout_sim::io::{DefParser, GdsReader, LefLibrary, LefParser, OasisReader};
use layout_sim::{Box2D, Layout, Orientation, PackedSpatialIndex, Point, Transform as LayoutTransform};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;

const TARGET_WORLD_SPAN: f32 = 10.5;
const MAX_TOTAL_PRIMS: usize = 150_000;
const MAX_HIERARCHY_DEPTH: usize = 16;
const SPATIAL_TILE_WORLD: f32 = 4.0;

#[derive(Resource, Default)]
pub struct SceneAssetRegistry {
    pub mesh_handles: Vec<Handle<Mesh>>,
    pub material_handles: Vec<Handle<StandardMaterial>>,
}

impl SceneAssetRegistry {
    fn clear_assets(&mut self, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
        for h in self.mesh_handles.drain(..) {
            meshes.remove(&h);
        }
        for h in self.material_handles.drain(..) {
            materials.remove(&h);
        }
    }
}

pub fn spawn_demo_chip(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut registry: ResMut<SceneAssetRegistry>,
    mut eda: ResMut<EdaState>,
    ui_state: Res<UiState>,
) {
    let dark_mode = theme::palette(ui_state.canvas_bg_override.unwrap_or(ui_state.theme_mode)).is_dark;
    rebuild_chip_scene(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut registry,
        &mut eda,
        dark_mode,
    );
}

/// Reloads 3D chip geometry whenever layout sources change and updates materials live on thermal/DAC edits.
pub fn chip_scene_sync_system(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut registry: ResMut<SceneAssetRegistry>,
    mut eda: ResMut<EdaState>,
    ui_state: Res<UiState>,
    existing: Query<Entity, With<ChipLayer>>,
    mut mat_query: Query<(&ChipLayer, &MeshMaterial3d<StandardMaterial>)>,
) {
    let dark_mode = theme::palette(ui_state.canvas_bg_override.unwrap_or(ui_state.theme_mode)).is_dark;
    if eda.gds_reload_requested {
        eda.gds_reload_requested = false;
        eda.scene_rebuild_needed = false;
        for entity in &existing {
            commands.entity(entity).despawn_recursive();
        }
        registry.clear_assets(&mut meshes, &mut materials);
        rebuild_chip_scene(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut registry,
            &mut eda,
            dark_mode,
        );
        return;
    }

    if eda.scene_rebuild_needed {
        eda.scene_rebuild_needed = false;
        if let Some(layout) = eda.active_layout.clone() {
            for entity in &existing {
                commands.entity(entity).despawn_recursive();
            }
            registry.clear_assets(&mut meshes, &mut materials);
            let floor_mat = materials.add(grid_floor_material(dark_mode));
            let floor_mesh = meshes.add(Plane3d::default().mesh().size(18.0, 18.0));
            registry.material_handles.push(floor_mat.clone());
            registry.mesh_handles.push(floor_mesh.clone());
            commands.spawn((
                Mesh3d(floor_mesh),
                MeshMaterial3d(floor_mat),
                Transform::from_xyz(0.0, -0.38, 0.0),
                ChipLayer {
                    layer_id: -1,
                    datatype: 0,
                    layer_name: "Carrier Baseplate".into(),
                    is_grid: true,
                },
            ));
            rebuild_active_layout_scene(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut registry,
                &mut eda,
                layout,
            );
            return;
        }
    }

    if eda.thermal_dirty {
        eda.thermal_dirty = false;
        let intensity = normalized_heater_intensity(&eda);
        let overlay = eda.thermal_overlay_active;
        let pdk = eda.active_pdk();
        for (layer, handle) in &mut mat_query {
            if layer.is_grid {
                continue;
            }
            if let Some(mat) = materials.get_mut(&handle.0) {
                let cfg = get_layer_config_for_pdk(&pdk, layer.layer_id, layer.datatype);
                *mat = build_layer_material(&cfg, overlay, intensity);
            }
        }
    }
}

pub fn layer_visibility_system(
    eda: Res<EdaState>,
    ui_state: Res<UiState>,
    mut query: Query<(&ChipLayer, &mut Visibility)>,
) {
    if !eda.is_changed() && !ui_state.is_changed() {
        return;
    }
    let in_chip_mode = ui_state.scene_3d_mode == Scene3dMode::Chip3D;
    for (chip_layer, mut vis) in &mut query {
        let _ = &chip_layer.layer_name;
        if !in_chip_mode {
            *vis = Visibility::Hidden;
            continue;
        }
        if chip_layer.is_grid {
            *vis = Visibility::Visible;
            continue;
        }
        if let Some(cfg) = eda
            .layer_visibility
            .iter()
            .find(|l| l.layer_id == chip_layer.layer_id && l.datatype == chip_layer.datatype)
        {
            *vis = if cfg.visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
    }
}

fn normalized_heater_intensity(eda: &EdaState) -> f32 {
    let temp = eda.current_peak_temp_c();
    ((temp - 25.0) / 55.0).clamp(0.0, 1.0) as f32
}

fn rebuild_chip_scene(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    registry: &mut SceneAssetRegistry,
    eda: &mut EdaState,
    dark_mode: bool,
) {
    let floor_mat = materials.add(grid_floor_material(dark_mode));
    let floor_mesh = meshes.add(Plane3d::default().mesh().size(18.0, 18.0));
    registry.material_handles.push(floor_mat.clone());
    registry.mesh_handles.push(floor_mesh.clone());

    commands.spawn((
        Mesh3d(floor_mesh),
        MeshMaterial3d(floor_mat),
        Transform::from_xyz(0.0, -0.38, 0.0),
        ChipLayer {
            layer_id: -1,
            datatype: 0,
            layer_name: "Carrier Baseplate".into(),
            is_grid: true,
        },
    ));

    let layout = load_selected_layout(eda);
    spawn_layout_into_scene(commands, meshes, materials, registry, eda, layout);
}

fn load_selected_layout(eda: &mut EdaState) -> Layout {
    match &eda.gds_source {
        GdsSceneSource::SynthesizedQft4Qpu => {
            let bytes = eda.synthesize_active_qpu_gds_bytes();
            let mut reader = GdsReader::new(&bytes[..]);
            match reader.load_layout() {
                Ok(layout) if !layout.cells.is_empty() => {
                    eda.push_log(format!(
                        "[CAD Scene] Loaded synthesized QPU GDSII ({} bytes, {} cells).",
                        bytes.len(),
                        layout.cells.len()
                    ));
                    return layout;
                }
                Ok(_) => {
                    eda.push_log("[CAD Scene WARN] QPU GDSII decode note: empty cell stream.".to_string());
                }
                Err(e) => {
                    eda.push_log(format!("[CAD Scene WARN] QPU GDSII decode note: {}", e));
                }
            }
        }
        GdsSceneSource::WorkspaceFile(raw_path) => {
            let resolved = workspace_paths::resolve_input_path(&eda.workspace_root, raw_path);
            let ext = resolved
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            match ext.as_str() {
                "oas" => {
                    if let Ok(bytes) = fs::read(&resolved) {
                        let mut reader = OasisReader::new(&bytes[..]);
                        match reader.load_layout() {
                            Ok(layout) if !layout.cells.is_empty() => {
                                eda.push_log(format!(
                                    "[CAD Scene] Loaded OASIS '{}' ({} bytes, {} cells).",
                                    resolved.display(),
                                    bytes.len(),
                                    layout.cells.len()
                                ));
                                return layout;
                            }
                            Ok(_) | Err(_) => {
                                eda.push_log(format!(
                                    "[CAD Scene WARN] Failed to decode OASIS '{}'; using fallback SoC.",
                                    resolved.display()
                                ));
                            }
                        }
                    } else {
                        eda.push_log(format!(
                            "[CAD Scene WARN] Could not open OASIS '{}'; using fallback SoC.",
                            resolved.display()
                        ));
                    }
                }
                "def" => {
                    if let Ok(def_txt) = fs::read_to_string(&resolved) {
                        match DefParser::parse(&def_txt) {
                            Ok(def) => {
                                let lef = find_sibling_lef(&resolved).unwrap_or_default();
                                let layout = def.to_layout(&lef);
                                if !layout.cells.is_empty() {
                                    eda.push_log(format!(
                                        "[CAD Scene] Loaded DEF '{}' ({} comps, {} nets).",
                                        resolved.display(),
                                        def.components.len(),
                                        def.nets.len()
                                    ));
                                    return layout;
                                }
                            }
                            Err(e) => {
                                eda.push_log(format!(
                                    "[CAD Scene WARN] DEF parse error in '{}': {e}",
                                    resolved.display()
                                ));
                            }
                        }
                    } else {
                        eda.push_log(format!(
                            "[CAD Scene WARN] Could not open DEF '{}'; using fallback SoC.",
                            resolved.display()
                        ));
                    }
                }
                _ => {
                    if let Ok(bytes) = fs::read(&resolved) {
                        let mut reader = GdsReader::new(&bytes[..]);
                        match reader.load_layout() {
                            Ok(layout) if !layout.cells.is_empty() => {
                                eda.push_log(format!(
                                    "[CAD Scene] Loaded GDSII '{}' ({} bytes, {} cells).",
                                    resolved.display(),
                                    bytes.len(),
                                    layout.cells.len()
                                ));
                                return layout;
                            }
                            Ok(_) | Err(_) => {
                                eda.push_log(format!(
                                    "[CAD Scene WARN] Failed to parse GDSII '{}'; using fallback SoC.",
                                    resolved.display()
                                ));
                            }
                        }
                    } else {
                        eda.push_log(format!(
                            "[CAD Scene WARN] Could not open '{}'; using fallback SoC.",
                            resolved.display()
                        ));
                    }
                }
            }
        }
        GdsSceneSource::DemoSoc => {}
    }

    build_fallback_photonic_soc_layout()
}

fn find_sibling_lef(def_path: &Path) -> Option<LefLibrary> {
    let lef_same = def_path.with_extension("lef");
    if let Ok(txt) = fs::read_to_string(&lef_same) {
        if let Ok(lib) = LefParser::parse(&txt) {
            return Some(lib);
        }
    }
    if let Some(dir) = def_path.parent() {
        if let Ok(entries) = fs::read_dir(dir) {
            for ent in entries.flatten() {
                let p = ent.path();
                if p.extension().and_then(|e| e.to_str()).map(|s| s.eq_ignore_ascii_case("lef")).unwrap_or(false) {
                    if let Ok(txt) = fs::read_to_string(&p) {
                        if let Ok(lib) = LefParser::parse(&txt) {
                            return Some(lib);
                        }
                    }
                }
            }
        }
    }
    None
}

#[derive(Clone)]
struct GeoTransform {
    cx: f64,
    cy: f64,
    scale: f32,
}

#[derive(Default)]
struct MeshBatch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl MeshBatch {
    fn push_box(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, y_bot: f32, height: f32) {
        let min_x = x0.min(x1);
        let max_x = x0.max(x1);
        let min_z = z0.min(z1);
        let max_z = z0.max(z1);
        let dx = (max_x - min_x).max(0.012);
        let dz = (max_z - min_z).max(0.012);
        let cx = (min_x + max_x) * 0.5;
        let cz = (min_z + max_z) * 0.5;
        let lx0 = cx - dx * 0.5;
        let lx1 = cx + dx * 0.5;
        let lz0 = cz - dz * 0.5;
        let lz1 = cz + dz * 0.5;
        let y_top = y_bot + height;

        // 6 faces * 4 vertices with explicit outward normals
        let faces: [([[f32; 3]; 4], [f32; 3]); 6] = [
            // +Y Top
            ([[lx0, y_top, lz1], [lx1, y_top, lz1], [lx1, y_top, lz0], [lx0, y_top, lz0]], [0.0, 1.0, 0.0]),
            // -Y Bottom
            ([[lx0, y_bot, lz0], [lx1, y_bot, lz0], [lx1, y_bot, lz1], [lx0, y_bot, lz1]], [0.0, -1.0, 0.0]),
            // +Z Front
            ([[lx0, y_bot, lz1], [lx1, y_bot, lz1], [lx1, y_top, lz1], [lx0, y_top, lz1]], [0.0, 0.0, 1.0]),
            // -Z Back
            ([[lx1, y_bot, lz0], [lx0, y_bot, lz0], [lx0, y_top, lz0], [lx1, y_top, lz0]], [0.0, 0.0, -1.0]),
            // +X Right
            ([[lx1, y_bot, lz1], [lx1, y_bot, lz0], [lx1, y_top, lz0], [lx1, y_top, lz1]], [1.0, 0.0, 0.0]),
            // -X Left
            ([[lx0, y_bot, lz0], [lx0, y_bot, lz1], [lx0, y_top, lz1], [lx0, y_top, lz0]], [-1.0, 0.0, 0.0]),
        ];

        for (quad, n) in faces {
            let base = self.positions.len() as u32;
            self.positions.extend_from_slice(&quad);
            for _ in 0..4 {
                self.normals.push(n);
            }
            self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    fn push_polygon(&mut self, world_ring: &[[f32; 2]], y_bot: f32, height: f32) {
        let mut ring = world_ring.to_vec();
        if ring.len() > 3 && ring.first() == ring.last() {
            ring.pop();
        }
        // Remove collinear/duplicate consecutive vertices
        let mut clean: Vec<[f32; 2]> = Vec::with_capacity(ring.len());
        for p in ring {
            if let Some(last) = clean.last() {
                if (p[0] - last[0]).abs() < 1e-5 && (p[1] - last[1]).abs() < 1e-5 {
                    continue;
                }
            }
            clean.push(p);
        }
        if clean.len() >= 3 {
            let first = clean[0];
            let last = *clean.last().unwrap();
            if (first[0] - last[0]).abs() < 1e-5 && (first[1] - last[1]).abs() < 1e-5 {
                clean.pop();
            }
        }
        let n = clean.len();
        if n < 3 {
            return;
        }

        // Normalize ring orientation to CCW in the 2D (x, z) math plane (`signed_area > 0`),
        // where looking down from +Y maps CCW math -> CW screen.
        let area2 = signed_area_xz(&clean);
        if area2.abs() < 1e-9 {
            return;
        }
        if area2 < 0.0 {
            clean.reverse();
        }

        let tris = ear_clip_triangulate(&clean);
        if tris.is_empty() {
            return;
        }

        let y_top = y_bot + height;

        // Top cap (+Y normal): because +X cross +Z = -Y in Bevy right-handed coords,
        // (+Z -> +X, i.e. reverse winding of CCW (x,z)) points +Y!
        let top_base = self.positions.len() as u32;
        for &[px, pz] in &clean {
            self.positions.push([px, y_top, pz]);
            self.normals.push([0.0, 1.0, 0.0]);
        }
        for &[a, b, c] in &tris {
            self.indices.extend_from_slice(&[top_base + a as u32, top_base + c as u32, top_base + b as u32]);
        }

        // Bottom cap (-Y normal): CCW in (x,z) gives (v1-v0)x(v2-v0) pointing -Y.
        let bot_base = self.positions.len() as u32;
        for &[px, pz] in &clean {
            self.positions.push([px, y_bot, pz]);
            self.normals.push([0.0, -1.0, 0.0]);
        }
        for &[a, b, c] in &tris {
            self.indices.extend_from_slice(&[bot_base + a as u32, bot_base + b as u32, bot_base + c as u32]);
        }

        // Side walls: for CCW (x, z), outward normal of edge (i -> j) is (+dz, 0, -dx).
        // Quad corners v0=(i,bot), v1=(i,top), v2=(j,top), v3=(j,bot):
        // (v1 - v0) x (v2 - v0) = (0, h, 0) x (dx, h, dz) = (h*dz, 0, -h*dx) -> +outward normal!
        for i in 0..n {
            let j = (i + 1) % n;
            let dx = clean[j][0] - clean[i][0];
            let dz = clean[j][1] - clean[i][1];
            let len = (dx * dx + dz * dz).sqrt();
            if len < 1e-6 {
                continue;
            }
            let nx = dz / len;
            let nz = -dx / len;
            let base = self.positions.len() as u32;
            self.positions.push([clean[i][0], y_bot, clean[i][1]]);
            self.positions.push([clean[i][0], y_top, clean[i][1]]);
            self.positions.push([clean[j][0], y_top, clean[j][1]]);
            self.positions.push([clean[j][0], y_bot, clean[j][1]]);
            for _ in 0..4 {
                self.normals.push([nx, 0.0, nz]);
            }
            self.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    fn into_mesh(self) -> Option<Mesh> {
        if self.positions.is_empty() || self.indices.is_empty() {
            return None;
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_indices(Indices::U32(self.indices));
        Some(mesh)
    }
}

fn signed_area_xz(pts: &[[f32; 2]]) -> f32 {
    let n = pts.len();
    let mut area = 0.0f32;
    for i in 0..n {
        let j = (i + 1) % n;
        area += pts[i][0] * pts[j][1] - pts[j][0] * pts[i][1];
    }
    area
}

/// Concave-safe O(N^2) ear-clipping triangulator for simple CCW 2D polygons.
pub fn ear_clip_triangulate(ccw_pts: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let n = ccw_pts.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 3 {
        return vec![[0, 1, 2]];
    }

    let mut indices: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n - 2);
    let mut guard = n * n;

    let mut i = 0usize;
    while indices.len() > 3 && guard > 0 {
        guard -= 1;
        let m = indices.len();
        let prev_i = indices[(i + m - 1) % m];
        let curr_i = indices[i % m];
        let next_i = indices[(i + 1) % m];

        let a = ccw_pts[prev_i];
        let b = ccw_pts[curr_i];
        let c = ccw_pts[next_i];

        let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if cross > 1e-8 {
            let mut contains_other = false;
            for &other_idx in &indices {
                if other_idx == prev_i || other_idx == curr_i || other_idx == next_i {
                    continue;
                }
                if point_in_tri_2d(ccw_pts[other_idx], a, b, c) {
                    contains_other = true;
                    break;
                }
            }
            if !contains_other {
                tris.push([prev_i, curr_i, next_i]);
                indices.remove(i % m);
                continue;
            }
        }
        i = (i + 1) % m;
    }

    if indices.len() == 3 {
        tris.push([indices[0], indices[1], indices[2]]);
    }
    tris
}

fn point_in_tri_2d(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let c1 = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let c2 = (c[0] - b[0]) * (p[1] - b[1]) - (c[1] - b[1]) * (p[0] - b[0]);
    let c3 = (a[0] - c[0]) * (p[1] - c[1]) - (a[1] - c[1]) * (p[0] - c[0]);
    c1 >= -1e-7 && c2 >= -1e-7 && c3 >= -1e-7
}

fn apply_tf_chain(stack: &[LayoutTransform], p: Point) -> Point {
    let mut cur = p;
    for tf in stack.iter().rev() {
        cur = tf.apply_point(cur);
    }
    cur
}

fn transform_bbox_chain(stack: &[LayoutTransform], b: Box2D) -> Box2D {
    let corners = [
        apply_tf_chain(stack, b.min),
        apply_tf_chain(stack, Point::new(b.max.x, b.min.y)),
        apply_tf_chain(stack, b.max),
        apply_tf_chain(stack, Point::new(b.min.x, b.max.y)),
    ];
    let mut out = Box2D::new(corners[0], corners[0]);
    for c in &corners[1..] {
        out.include_point(c);
    }
    out
}

pub fn rebuild_active_layout_scene(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    registry: &mut SceneAssetRegistry,
    eda: &mut EdaState,
    layout: Layout,
) {
    spawn_layout_into_scene(commands, meshes, materials, registry, eda, layout);
}

fn spawn_layout_into_scene(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    registry: &mut SceneAssetRegistry,
    eda: &mut EdaState,
    mut layout: Layout,
) {
    let top_indices = layout.top_cells();
    let top_idx = top_indices.first().copied().unwrap_or(0);
    let top_name = layout
        .cells
        .get(top_idx)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "TOP".to_string());

    let bbox = if layout.cells.is_empty() {
        Box2D::from_coords(-5000, -5000, 5000, 5000)
    } else {
        layout.compute_cell_bbox(top_idx)
    };
    let dx = (bbox.max.x - bbox.min.x).max(1) as f64;
    let dy = (bbox.max.y - bbox.min.y).max(1) as f64;
    let max_span_dbu = dx.max(dy);
    let xform = GeoTransform {
        cx: (bbox.min.x + bbox.max.x) as f64 * 0.5,
        cy: (bbox.min.y + bbox.max.y) as f64 * 0.5,
        scale: TARGET_WORLD_SPAN / max_span_dbu as f32,
    };

    eda.layout_xform_cx = xform.cx;
    eda.layout_xform_cy = xform.cy;
    eda.layout_xform_scale = xform.scale;

    let overlay = eda.thermal_overlay_active;
    let intensity = normalized_heater_intensity(eda);
    let pdk = eda.active_pdk();

    let mut batches: BTreeMap<(i16, i16, i32, i32), MeshBatch> = BTreeMap::new();
    let mut layer_configs: BTreeMap<(i16, i16), (LayerConfig, usize)> = BTreeMap::new();
    let mut box_count = 0usize;
    let mut polygon_count = 0usize;
    let mut dropped_shapes = 0usize;
    let mut total_prims = 0usize;

    let old_pinned: HashSet<(usize, usize)> = eda
        .scene_instances
        .iter()
        .filter(|m| m.pinned)
        .map(|m| (m.parent_cell_idx, m.inst_idx))
        .collect();
    let mut spatial_idx = PackedSpatialIndex::new();
    let mut scene_instances = Vec::new();

    let top_instances: Vec<_> = layout
        .cells
        .get(top_idx)
        .map(|c| c.instances.clone())
        .unwrap_or_default();
    if layout.cells.get(top_idx).is_some() {
        // Register pickable top-level instances
        for (inst_idx, inst) in top_instances.into_iter().enumerate() {
            if let Some(child_name) = layout.cells.get(inst.cell_index).map(|c| c.name.clone()) {
                let cbox = layout.compute_cell_bbox(inst.cell_index);
                let wbox = inst.transform.apply_bbox(cbox);
                let id = scene_instances.len() as u32;
                spatial_idx.insert(wbox, id);
                scene_instances.push(SceneInstanceMeta {
                    id,
                    parent_cell_idx: top_idx,
                    inst_idx,
                    cell_name: child_name,
                    world_bbox_dbu: wbox,
                    orientation: inst.transform.orientation,
                    dx_dbu: inst.transform.displacement.x,
                    dy_dbu: inst.transform.displacement.y,
                    pinned: old_pinned.contains(&(top_idx, inst_idx)),
                });
            }
        }
        // Fallback: if top cell has no sub-instances (flat SoC), register top cell itself as selectable
        if scene_instances.is_empty() {
            spatial_idx.insert(bbox, 0);
            scene_instances.push(SceneInstanceMeta {
                id: 0,
                parent_cell_idx: top_idx,
                inst_idx: 0,
                cell_name: top_name.clone(),
                world_bbox_dbu: bbox,
                orientation: Orientation::R0,
                dx_dbu: 0,
                dy_dbu: 0,
                pinned: old_pinned.contains(&(top_idx, 0)),
            });
        }
        spatial_idx.build();

        let mut tf_stack = Vec::new();
        collect_cell_recursive(
            &layout,
            top_idx,
            0,
            &mut tf_stack,
            &xform,
            &pdk,
            &mut batches,
            &mut layer_configs,
            &mut box_count,
            &mut polygon_count,
            &mut total_prims,
            &mut dropped_shapes,
        );
    }

    // Spawn one batched Bevy entity per (layer, datatype, spatial tile)
    let mut layer_mats: HashMap<(i16, i16), Handle<StandardMaterial>> = HashMap::new();
    for ((gds_layer, dt, _tx, _ty), batch) in batches {
        let Some(mesh) = batch.into_mesh() else {
            continue;
        };
        let cfg = layer_configs
            .get(&(gds_layer, dt))
            .map(|(c, _)| c.clone())
            .unwrap_or_else(|| get_layer_config_for_pdk(&pdk, gds_layer, dt));
        let mat_handle = layer_mats
            .entry((gds_layer, dt))
            .or_insert_with(|| {
                let h = materials.add(build_layer_material(&cfg, overlay, intensity));
                registry.material_handles.push(h.clone());
                h
            })
            .clone();

        let mesh_handle = meshes.add(mesh);
        registry.mesh_handles.push(mesh_handle.clone());

        commands.spawn((
            Mesh3d(mesh_handle),
            MeshMaterial3d(mat_handle),
            Transform::default(),
            ChipLayer {
                layer_id: gds_layer,
                datatype: dt,
                layer_name: cfg.name.clone(),
                is_grid: false,
            },
        ));
    }

    let prev_vis: HashMap<(i16, i16), bool> = eda
        .layer_visibility
        .iter()
        .map(|l| ((l.layer_id, l.datatype), l.visible))
        .collect();

    eda.layer_visibility = layer_configs
        .into_iter()
        .map(|((layer_id, datatype), (cfg, shape_count))| {
            let srgb = cfg.color.to_srgba();
            let vis = prev_vis
                .get(&(layer_id, datatype))
                .copied()
                .unwrap_or(true);
            LayerVis {
                layer_id,
                datatype,
                name: if datatype == 0 {
                    format!("L{}: {}", layer_id, cfg.name)
                } else {
                    format!("L{}/{}: {}", layer_id, datatype, cfg.name)
                },
                is_optical: cfg.is_optical,
                is_substrate: cfg.is_substrate,
                visible: vis,
                color: [srgb.red, srgb.green, srgb.blue],
                shape_count,
            }
        })
        .collect();

    if dropped_shapes > 0 {
        eda.push_log(format!(
            "[CAD Scene WARN] Layout exceeded {} primitives; truncated {} outer shapes.",
            MAX_TOTAL_PRIMS, dropped_shapes
        ));
    }

    eda.gds_stats = GdsStats {
        top_cell: top_name,
        cell_count: layout.cells.len(),
        box_count,
        polygon_count,
        layer_count: eda.layer_visibility.len(),
        span_um: max_span_dbu * layout.dbu * 1e6,
        truncated: dropped_shapes > 0,
        dropped_shapes,
    };
    eda.active_spatial_index = spatial_idx;
    eda.scene_instances = scene_instances;
    eda.active_layout = Some(layout);
}

#[allow(clippy::too_many_arguments)]
fn collect_cell_recursive(
    layout: &Layout,
    cell_idx: usize,
    depth: usize,
    tf_stack: &mut Vec<LayoutTransform>,
    xform: &GeoTransform,
    pdk: &PhotonicPdk,
    batches: &mut BTreeMap<(i16, i16, i32, i32), MeshBatch>,
    layer_configs: &mut BTreeMap<(i16, i16), (LayerConfig, usize)>,
    box_count: &mut usize,
    polygon_count: &mut usize,
    total_prims: &mut usize,
    dropped_shapes: &mut usize,
) {
    if depth > MAX_HIERARCHY_DEPTH {
        return;
    }
    let Some(cell) = layout.cells.get(cell_idx) else {
        return;
    };

    for (layer_idx, store) in cell.layer_shapes.iter().enumerate() {
        let info = layout
            .layers
            .get(layer_idx)
            .copied()
            .unwrap_or(layout_sim::LayerInfo::new(layer_idx as i16, 0));
        let mut cfg = get_layer_config_for_pdk(pdk, info.layer, info.datatype);
        if let Some(explicit_name) = layout.layer_names.get(&layer_idx) {
            if cfg.purpose.is_none() {
                cfg.name = explicit_name.clone();
            }
        }
        let lc_entry = layer_configs
            .entry((info.layer, info.datatype))
            .or_insert_with(|| (cfg.clone(), 0));

        for b in &store.boxes.boxes {
            if *total_prims >= MAX_TOTAL_PRIMS {
                *dropped_shapes += 1;
                continue;
            }
            let tb = transform_bbox_chain(tf_stack, *b);
            let x0 = ((tb.min.x as f64 - xform.cx) as f32) * xform.scale;
            let x1 = ((tb.max.x as f64 - xform.cx) as f32) * xform.scale;
            let z0 = ((tb.min.y as f64 - xform.cy) as f32) * xform.scale;
            let z1 = ((tb.max.y as f64 - xform.cy) as f32) * xform.scale;
            let tile_x = ((x0 + x1) * 0.5 / SPATIAL_TILE_WORLD).floor() as i32;
            let tile_y = ((z0 + z1) * 0.5 / SPATIAL_TILE_WORLD).floor() as i32;
            let batch = batches.entry((info.layer, info.datatype, tile_x, tile_y)).or_default();
            batch.push_box(x0, x1, z0, z1, lc_entry.0.z_base, lc_entry.0.thickness);
            lc_entry.1 += 1;
            *box_count += 1;
            *total_prims += 1;
        }

        for slice in store.polygon_slices() {
            if *total_prims >= MAX_TOTAL_PRIMS {
                *dropped_shapes += 1;
                continue;
            }
            let start = slice.offset as usize;
            let end = start + slice.len as usize;
            if end > store.polygons.vertex_pool.len() || slice.len < 3 {
                continue;
            }
            let raw_pts = &store.polygons.vertex_pool[start..end];
            let world_ring: Vec<[f32; 2]> = raw_pts
                .iter()
                .map(|p| {
                    let tp = apply_tf_chain(tf_stack, *p);
                    [
                        ((tp.x as f64 - xform.cx) as f32) * xform.scale,
                        ((tp.y as f64 - xform.cy) as f32) * xform.scale,
                    ]
                })
                .collect();
            if let Some(&first) = world_ring.first() {
                let tile_x = (first[0] / SPATIAL_TILE_WORLD).floor() as i32;
                let tile_y = (first[1] / SPATIAL_TILE_WORLD).floor() as i32;
                let batch = batches.entry((info.layer, info.datatype, tile_x, tile_y)).or_default();
                batch.push_polygon(&world_ring, lc_entry.0.z_base, lc_entry.0.thickness);
                lc_entry.1 += 1;
                *polygon_count += 1;
                *total_prims += 1;
            }
        }
    }

    for inst in &cell.instances {
        tf_stack.push(inst.transform);
        collect_cell_recursive(
            layout,
            inst.cell_index,
            depth + 1,
            tf_stack,
            xform,
            pdk,
            batches,
            layer_configs,
            box_count,
            polygon_count,
            total_prims,
            dropped_shapes,
        );
        tf_stack.pop();
    }

    for arr in &cell.array_instances {
        let max_c = arr.columns.min(64);
        let max_r = arr.rows.min(64);
        for c in 0..max_c {
            for r in 0..max_r {
                let mut tf = arr.transform;
                tf.displacement = Point::new(
                    tf.displacement.x + c as i64 * arr.col_step.x + r as i64 * arr.row_step.x,
                    tf.displacement.y + c as i64 * arr.col_step.y + r as i64 * arr.row_step.y,
                );
                tf_stack.push(tf);
                collect_cell_recursive(
                    layout,
                    arr.cell_index,
                    depth + 1,
                    tf_stack,
                    xform,
                    pdk,
                    batches,
                    layer_configs,
                    box_count,
                    polygon_count,
                    total_prims,
                    dropped_shapes,
                );
                tf_stack.pop();
            }
        }
    }
}

/// Procedural fallback layout combining CMOS logic transistors + Silicon Photonic MZI waveguides.
fn build_fallback_photonic_soc_layout() -> Layout {
    let mut layout = Layout::new(1e-9);
    let l_sub = layout.get_or_create_layer(0, 0);
    let l_wg = layout.get_or_create_layer(1, 0);
    let l_poly = layout.get_or_create_layer(3, 0);
    let l_m1 = layout.get_or_create_layer(5, 0);
    let l_via = layout.get_or_create_layer(6, 0);
    let l_m2 = layout.get_or_create_layer(7, 0);
    let l_heat = layout.get_or_create_layer(11, 0);
    let l_pad = layout.get_or_create_layer(13, 0);

    let top = layout.create_cell("PHOTONIC_SOC_FALLBACK");
    let c = layout.cell_mut(top).unwrap();

    c.ensure_layer(l_sub)
        .insert_box(Box2D::from_coords(-12000, -9000, 12000, 9000));
    c.ensure_layer(l_wg)
        .insert_box(Box2D::from_coords(-10000, -1800, 10000, -1100));
    c.ensure_layer(l_wg)
        .insert_box(Box2D::from_coords(-10000, 1100, 10000, 1800));
    c.ensure_layer(l_heat)
        .insert_box(Box2D::from_coords(-4000, 900, 4000, 2000));
    c.ensure_layer(l_heat)
        .insert_box(Box2D::from_coords(-4000, -2000, 4000, -900));

    for i in 0..4 {
        let ox = -8000 + i * 4800;
        c.ensure_layer(l_poly)
            .insert_box(Box2D::from_coords(ox, -6500, ox + 1200, -3500));
        c.ensure_layer(l_m1)
            .insert_box(Box2D::from_coords(ox - 400, -6800, ox + 1800, -5600));
        c.ensure_layer(l_via)
            .insert_box(Box2D::from_coords(ox + 200, -6400, ox + 700, -5900));
        c.ensure_layer(l_m2)
            .insert_box(Box2D::from_coords(ox - 600, 4500, ox + 1800, 7200));
    }
    c.ensure_layer(l_pad)
        .insert_box(Box2D::from_coords(-9000, 5200, -6500, 7800));
    c.ensure_layer(l_pad)
        .insert_box(Box2D::from_coords(6500, 5200, 9000, 7800));

    layout
}

#[derive(Default)]
pub struct FlowLanesCache {
    pub key: (usize, usize, i64, i64),
    pub optical_segments: Vec<(Vec3, Vec3)>,
    pub metal_segments: Vec<(Vec3, Vec3)>,
}

fn dbu_box_to_world_center_and_extents(eda: &EdaState, b: Box2D) -> (Vec3, Vec3) {
    let scale = eda.layout_xform_scale.max(1e-7);
    let x0 = ((b.min.x as f64 - eda.layout_xform_cx) as f32) * scale;
    let x1 = ((b.max.x as f64 - eda.layout_xform_cx) as f32) * scale;
    let z0 = ((b.min.y as f64 - eda.layout_xform_cy) as f32) * scale;
    let z1 = ((b.max.y as f64 - eda.layout_xform_cy) as f32) * scale;
    let cx = (x0 + x1) * 0.5;
    let cz = (z0 + z1) * 0.5;
    let sx = (x1 - x0).abs().max(0.12);
    let sz = (z1 - z0).abs().max(0.12);
    (Vec3::new(cx, 0.25, cz), Vec3::new(sx, 0.42, sz))
}

/// Handles Left-Click 3D picking against `active_spatial_index`, snapped XY drag movement,
/// diagnostic violation wireframe highlights, and live optical wavepacket + CMOS electrical flow.
#[allow(clippy::too_many_arguments)]
pub fn picking_and_flow_3d_system(
    mut eda: ResMut<EdaState>,
    mut ui_state: ResMut<UiState>,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut contexts: EguiContexts,
    mut gizmos: Gizmos,
    mut drag_state: Local<Option<(u32, i64, i64, i64, i64)>>,
    mut lanes: Local<FlowLanesCache>,
) {
    if ui_state.scene_3d_mode != Scene3dMode::Chip3D {
        *drag_state = None;
        return;
    }

    // Rebuild wavepacket & CMOS bus flow lanes only when layout changes
    let first_dx = eda.scene_instances.first().map(|m| m.dx_dbu).unwrap_or(0);
    let cache_key = (
        eda.gds_stats.cell_count,
        eda.gds_stats.box_count,
        first_dx,
        eda.layer_visibility.len() as i64,
    );
    if lanes.key != cache_key {
        lanes.key = cache_key;
        lanes.optical_segments.clear();
        lanes.metal_segments.clear();
        if let Some(ref layout) = eda.active_layout {
            let pdk = eda.active_pdk();
            let top_idx = layout.top_cells().first().copied().unwrap_or(0);
            if let Some(cell) = layout.cells.get(top_idx) {
                for (l_idx, store) in cell.layer_shapes.iter().enumerate() {
                    let info = layout.layers.get(l_idx);
                    let l_id = info.map(|i| i.layer).unwrap_or(l_idx as i16);
                    let dt = info.map(|i| i.datatype).unwrap_or(0);
                    let cfg = get_layer_config_for_pdk(&pdk, l_id, dt);
                    if cfg.is_substrate {
                        continue;
                    }
                    let y = cfg.z_base + cfg.thickness * 0.5 + 0.04;
                    for b in store.boxes.boxes.iter().take(48) {
                        let (mut c, ext) = dbu_box_to_world_center_and_extents(&eda, *b);
                        c.y = y;
                        let (s, e) = if ext.x >= ext.z {
                            (
                                Vec3::new(c.x - ext.x * 0.48, y, c.z),
                                Vec3::new(c.x + ext.x * 0.48, y, c.z),
                            )
                        } else {
                            (
                                Vec3::new(c.x, y, c.z - ext.z * 0.48),
                                Vec3::new(c.x, y, c.z + ext.z * 0.48),
                            )
                        };
                        if cfg.is_optical {
                            if lanes.optical_segments.len() < 32 {
                                lanes.optical_segments.push((s, e));
                            }
                        } else if lanes.metal_segments.len() < 32 {
                            lanes.metal_segments.push((s, e));
                        }
                    }
                }
            }
            if lanes.optical_segments.is_empty() {
                lanes
                    .optical_segments
                    .push((Vec3::new(-4.5, 0.25, -0.6), Vec3::new(4.5, 0.25, -0.6)));
                lanes
                    .optical_segments
                    .push((Vec3::new(-4.5, 0.25, 0.6), Vec3::new(4.5, 0.25, 0.6)));
            }
            if lanes.metal_segments.is_empty() {
                lanes
                    .metal_segments
                    .push((Vec3::new(-3.2, 0.45, -2.2), Vec3::new(0.0, 0.45, 0.0)));
                lanes
                    .metal_segments
                    .push((Vec3::new(3.2, 0.45, 2.2), Vec3::new(0.0, 0.45, 0.0)));
            }
        }
    }

    // 1. Raycast pointer into 3D viewport for Left-Click Picking / XY-Move
    if let (Some([vx0, vy0, vx1, vy1]), Ok(win)) = (ui_state.viewport_3d_rect, windows.get_single())
    {
        let ctx = contexts.ctx_mut();
        let over_ui = ctx.is_pointer_over_area() || ctx.wants_pointer_input() || ui_state.command_palette_open;
        if let Some(cursor) = win.cursor_position() {
            let in_3d = cursor.x >= vx0 && cursor.x <= vx1 && cursor.y >= vy0 && cursor.y <= vy1;
            if in_3d && !over_ui {
                if let Ok((cam, cam_tf)) = cameras.get_single() {
                    if cam.is_active {
                        let local = Vec2::new(cursor.x - vx0, cursor.y - vy0);
                        if let Ok(ray) = cam.viewport_to_world(cam_tf, local) {
                            let denom = ray.direction.y;
                            if denom.abs() > 1e-4 {
                                let t = (0.25 - ray.origin.y) / denom;
                                if t > 0.0 && t < 500.0 {
                                    let hit = ray.origin + ray.direction * t;
                                    let inv_scale = 1.0 / eda.layout_xform_scale.max(1e-7);
                                    let px_dbu =
                                        (eda.layout_xform_cx + (hit.x * inv_scale) as f64).round() as i64;
                                    let py_dbu =
                                        (eda.layout_xform_cy + (hit.z * inv_scale) as f64).round() as i64;

                                    if mouse.just_pressed(MouseButton::Left) {
                                        let qbox = Box2D::from_coords(
                                            px_dbu - 120,
                                            py_dbu - 120,
                                            px_dbu + 120,
                                            py_dbu + 120,
                                        );
                                        let hit_id = eda
                                            .active_spatial_index
                                            .query_intersecting(&qbox)
                                            .first()
                                            .copied()
                                            .or_else(|| {
                                                eda.scene_instances
                                                    .iter()
                                                    .find(|m| m.world_bbox_dbu.intersects(&qbox))
                                                    .map(|m| m.id)
                                            });
                                        if let Some(id) = hit_id {
                                            ui_state.selected_instance_id = Some(id);
                                            if let Some(meta) =
                                                eda.scene_instances.iter().find(|m| m.id == id)
                                            {
                                                ui_state.selected_cell = Some(meta.cell_name.clone());
                                            }
                                            if ui_state.transform_tool == TransformTool::MoveXY {
                                                *drag_state = Some((id, px_dbu, py_dbu, px_dbu, py_dbu));
                                            }
                                        }
                                    } else if mouse.pressed(MouseButton::Left) {
                                        if let Some(ref mut ds) = *drag_state {
                                            ds.3 = px_dbu;
                                            ds.4 = py_dbu;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if mouse.just_released(MouseButton::Left) {
        if let Some((id, sx, sy, ex, ey)) = drag_state.take() {
            eda.move_instance_by_dbu(id, ex - sx, ey - sy, ui_state.grid_snap_nm);
        }
    }

    if ui_state.viewport_3d_rect.is_none() {
        return;
    }

    // 2. Highlight Selected Component & Active Drag Preview in 3D Gizmos
    if let Some(sel_id) = ui_state.selected_instance_id {
        if let Some(meta) = eda.scene_instances.iter().find(|m| m.id == sel_id) {
            let (center, ext) = dbu_box_to_world_center_and_extents(&eda, meta.world_bbox_dbu);
            let col = if meta.pinned {
                Color::srgb(0.65, 0.54, 0.98)
            } else {
                Color::srgb(0.98, 0.75, 0.14)
            };
            gizmos.cuboid(Transform::from_translation(center).with_scale(ext), col);

            if let Some((did, sx, sy, ex, ey)) = *drag_state {
                if did == sel_id {
                    let s = eda.layout_xform_scale;
                    let off = Vec3::new((ex - sx) as f32 * s, 0.06, (ey - sy) as f32 * s);
                    gizmos.cuboid(
                        Transform::from_translation(center + off).with_scale(ext),
                        Color::srgb(0.2, 0.9, 0.55),
                    );
                }
            }
        }
    }

    // 3. Diagnostic Jump / DRC / LVS 3D Wireframes
    for (idx, d) in eda.diagnostics.iter().take(24).enumerate() {
        let (center, mut ext) = dbu_box_to_world_center_and_extents(&eda, d.world_bbox_dbu);
        ext.x = ext.x.max(0.25);
        ext.z = ext.z.max(0.25);
        let col = match d.severity {
            DiagnosticSeverity::Error => Color::srgb(0.97, 0.44, 0.44),
            DiagnosticSeverity::Warning => Color::srgb(0.98, 0.75, 0.14),
            DiagnosticSeverity::Info => Color::srgb(0.13, 0.83, 0.93),
        };
        if eda.selected_diagnostic == Some(idx) {
            gizmos.cuboid(Transform::from_translation(center + Vec3::Y * 0.1).with_scale(ext * 1.15), col);
        } else {
            gizmos.cuboid(Transform::from_translation(center).with_scale(ext), col);
        }
    }

    // 4. Live Wavepacket & CMOS Signal Flow Animation along Optical & Metal Paths
    if eda.playing && !ui_state.reduced_motion && ui_state.timeline_scrub_pct.is_none() {
        eda.flow_phase = (eda.flow_phase + time.delta_secs() * ui_state.flow_speed) % 100.0;
    }
    let t_bar = eda.current_bar_transmission() as f32;
    let t_cross = eda.current_cross_transmission() as f32;
    let phase = eda.flow_phase;

    for (idx, &(p0, p1)) in lanes.optical_segments.iter().enumerate() {
        let split_weight = if idx % 2 == 0 { t_bar } else { t_cross };
        let base_col = if idx % 2 == 0 {
            Color::srgba(0.13, 0.85, 0.96, 0.45 + 0.5 * split_weight)
        } else {
            Color::srgba(0.68, 0.52, 0.98, 0.45 + 0.5 * split_weight)
        };
        gizmos.line(p0, p1, base_col);
        if split_weight > 0.04 {
            for k in 0..2 {
                let u = ((phase * 0.65 + (k as f32 * 0.5) + idx as f32 * 0.13) % 1.0).abs();
                let pos = p0.lerp(p1, u);
                let sz = 0.07 + 0.09 * split_weight;
                gizmos.cuboid(
                    Transform::from_translation(pos).with_scale(Vec3::splat(sz)),
                    base_col,
                );
            }
        }
    }

    let avg_dac = if eda.dac_codes.is_empty() {
        0.2
    } else {
        eda.dac_codes.iter().map(|&c| c as f32 / 65535.0).sum::<f32>()
            / eda.dac_codes.len() as f32
    };
    for (idx, &(p0, p1)) in lanes.metal_segments.iter().enumerate() {
        let m_col = Color::srgba(0.20, 0.86, 0.58, 0.35 + 0.6 * avg_dac);
        gizmos.line(p0, p1, m_col);
        if avg_dac > 0.02 {
            let u = ((phase * 0.9 + idx as f32 * 0.21) % 1.0).abs();
            let pos = p0.lerp(p1, u);
            gizmos.cuboid(
                Transform::from_translation(pos).with_scale(Vec3::splat(0.06 + 0.05 * avg_dac)),
                Color::srgb(0.98, 0.75, 0.14),
            );
        }
    }
}

#[derive(Component)]
pub struct HeatmapOverlayPlane;

/// Builds a 3D height-mapped terrain surface mesh with vertex colors and smooth normals
/// from a normalized 2D physical scalar field (`gw x gh`).
pub fn build_heightfield_mesh(
    grid: &[f64],
    gw: usize,
    gh: usize,
    span_x: f32,
    span_z: f32,
    base_y: f32,
    height_scale: f32,
    dark_bg: bool,
) -> Option<Mesh> {
    if gw < 2 || gh < 2 || grid.len() < gw * gh {
        return None;
    }
    let min_v = grid.iter().copied().fold(f64::MAX, f64::min);
    let max_v = grid.iter().copied().fold(f64::MIN, f64::max);
    let span_v = (max_v - min_v).max(1e-6);

    let norm_val = |gx: usize, gy: usize| -> f32 {
        let val = grid.get(gy * gw + gx).copied().unwrap_or(min_v);
        ((val - min_v) / span_v).clamp(0.0, 1.0) as f32
    };

    let mut positions = Vec::with_capacity(gw * gh);
    let mut colors = Vec::with_capacity(gw * gh);
    let mut normals = Vec::with_capacity(gw * gh);

    let dx_world = span_x / (gw - 1) as f32;
    let dz_world = span_z / (gh - 1) as f32;

    for gy in 0..gh {
        let v_frac = gy as f32 / (gh - 1) as f32;
        let wz = (v_frac - 0.5) * span_z;
        for gx in 0..gw {
            let u_frac = gx as f32 / (gw - 1) as f32;
            let wx = (u_frac - 0.5) * span_x;
            let t = norm_val(gx, gy);
            let wy = base_y + t * height_scale;
            positions.push([wx, wy, wz]);

            let c = theme::scientific_colormap(t, dark_bg);
            let alpha = 0.62 + 0.30 * t;
            colors.push([
                c.r() as f32 / 255.0,
                c.g() as f32 / 255.0,
                c.b() as f32 / 255.0,
                alpha,
            ]);

            // Central-difference normal
            let xm = if gx > 0 { norm_val(gx - 1, gy) } else { t };
            let xp = if gx + 1 < gw { norm_val(gx + 1, gy) } else { t };
            let zm = if gy > 0 { norm_val(gx, gy - 1) } else { t };
            let zp = if gy + 1 < gh { norm_val(gx, gy + 1) } else { t };
            let ddx = (xp - xm) * height_scale / (2.0 * dx_world.max(1e-4));
            let ddz = (zp - zm) * height_scale / (2.0 * dz_world.max(1e-4));
            let n = Vec3::new(-ddx, 1.0, -ddz).normalize_or_zero();
            normals.push([n.x, n.y, n.z]);
        }
    }

    let mut indices = Vec::with_capacity((gw - 1) * (gh - 1) * 6);
    for gy in 0..(gh - 1) {
        for gx in 0..(gw - 1) {
            let i00 = (gy * gw + gx) as u32;
            let i10 = (gy * gw + gx + 1) as u32;
            let i01 = ((gy + 1) * gw + gx) as u32;
            let i11 = ((gy + 1) * gw + gx + 1) as u32;
            indices.extend_from_slice(&[i00, i01, i10, i10, i01, i11]);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    Some(mesh)
}

/// Maintains a 3D height-mapped `Grid2D` thermal / IR-drop / litho terrain surface over the 3D chip stack.
#[allow(clippy::too_many_arguments)]
pub fn heatmap_3d_overlay_system(
    mut commands: Commands,
    mut eda: ResMut<EdaState>,
    ui_state: Res<UiState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut plane_q: Query<(&mut Mesh3d, &mut Transform, &mut Visibility), With<HeatmapOverlayPlane>>,
    mut handles: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>, bool, Scene3dMode)>>,
) {
    let dark_bg = theme::palette(ui_state.canvas_bg_override.unwrap_or(ui_state.theme_mode)).is_dark;
    let theme_flipped = handles.as_ref().map(|h| h.2 != dark_bg).unwrap_or(false);
    let mode_flipped = handles
        .as_ref()
        .map(|h| h.3 != ui_state.scene_3d_mode)
        .unwrap_or(false);
    if !eda.heatmap_dirty && !theme_flipped && !mode_flipped {
        return;
    }
    eda.heatmap_dirty = false;

    let want_show = ui_state.scene_3d_mode == Scene3dMode::Chip3D
        && eda.active_heatmap != HeatmapKind::None
        && eda.physical_report.is_some();
    if !want_show {
        if let Some(ref mut h) = *handles {
            h.3 = ui_state.scene_3d_mode;
        }
        for (_, _, mut vis) in &mut plane_q {
            *vis = Visibility::Hidden;
        }
        return;
    }

    let Some(ref phys) = eda.physical_report else {
        return;
    };
    let Some((grid, _)) = phys.active_grid(eda.active_heatmap) else {
        return;
    };
    let gw = phys.grid_width.max(2);
    let gh = phys.grid_height.max(2);
    let (center, ext) = dbu_box_to_world_center_and_extents(&eda, phys.layout_bbox_dbu);
    let Some(terrain_mesh) =
        build_heightfield_mesh(grid, gw, gh, ext.x, ext.z, 0.50, 1.15, dark_bg)
    else {
        return;
    };
    let plane_tf = Transform::from_xyz(center.x, 0.0, center.z);

    if let Some((ref mut mesh_h, ref _mat_h, ref mut last_dark, ref mut last_mode)) = *handles {
        *last_dark = dark_bg;
        *last_mode = ui_state.scene_3d_mode;
        let new_h = meshes.add(terrain_mesh);
        let old_h = std::mem::replace(mesh_h, new_h.clone());
        meshes.remove(&old_h);
        if let Ok((mut m3d, mut tf, mut vis)) = plane_q.get_single_mut() {
            m3d.0 = new_h;
            *tf = plane_tf;
            *vis = Visibility::Visible;
        }
    } else {
        let mesh_h = meshes.add(terrain_mesh);
        let mat_h = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(0.06, 0.05, 0.05),
            perceptual_roughness: 0.42,
            metallic: 0.10,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        });
        commands.spawn((
            Mesh3d(mesh_h.clone()),
            MeshMaterial3d(mat_h.clone()),
            plane_tf,
            Visibility::Visible,
            HeatmapOverlayPlane,
        ));
        *handles = Some((mesh_h, mat_h, dark_bg, ui_state.scene_3d_mode));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::VertexAttributeValues;

    #[test]
    fn test_concave_l_shape_ear_clip_and_outward_winding() {
        // Concave L-shape polygon in XZ
        let l_ring = [
            [0.0, 0.0],
            [2.0, 0.0],
            [2.0, 0.6],
            [0.6, 0.6],
            [0.6, 2.0],
            [0.0, 2.0],
        ];
        let mut batch = MeshBatch::default();
        batch.push_polygon(&l_ring, 0.0, 0.5);
        batch.push_box(0.0, 1.0, 0.0, 1.0, 0.0, 0.5);
        let mesh = batch.into_mesh().expect("non-empty L mesh");

        let pos = match mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
            VertexAttributeValues::Float32x3(v) => v,
            _ => panic!("expected Float32x3"),
        };
        let norm = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap() {
            VertexAttributeValues::Float32x3(v) => v,
            _ => panic!("expected Float32x3"),
        };
        let idx = match mesh.indices().unwrap() {
            Indices::U32(v) => v,
            _ => panic!("expected U32 indices"),
        };
        assert_eq!(idx.len() % 3, 0);

        for tri in idx.chunks_exact(3) {
            let v0 = Vec3::from(pos[tri[0] as usize]);
            let v1 = Vec3::from(pos[tri[1] as usize]);
            let v2 = Vec3::from(pos[tri[2] as usize]);
            let n0 = Vec3::from(norm[tri[0] as usize]);
            let face_normal = (v1 - v0).cross(v2 - v0);
            assert!(
                face_normal.dot(n0) > 0.0,
                "triangle winding inverted! face={face_normal:?}, expected={n0:?}"
            );
        }
    }

    #[test]
    fn test_heatmap_heightfield_mesh_valid() {
        let mut grid = vec![25.0_f64; 16 * 16];
        grid[8 * 16 + 8] = 85.0;
        let mesh = build_heightfield_mesh(&grid, 16, 16, 8.0, 8.0, 0.5, 1.15, true)
            .expect("valid heightfield mesh");
        let pos = match mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
            VertexAttributeValues::Float32x3(v) => v,
            _ => panic!("expected Float32x3"),
        };
        assert_eq!(pos.len(), 256);
        let peak_y = pos.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        let min_y = pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!(peak_y > min_y + 1.0, "expected displaced thermal peak");
    }
}
