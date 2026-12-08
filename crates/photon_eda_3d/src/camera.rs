//! 3D Orbit Camera, Adaptive Light/Dark Backdrop Lighting, Split Viewport & Presets.

use crate::app_state::{CameraPreset, ChipLayer, EdaState, UiState};
use crate::materials::grid_floor_material;
use crate::ui::theme::{self, ThemeMode};
use bevy::core_pipeline::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::camera::Viewport;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiContexts;
use bevy_panorbit_camera::PanOrbitCamera;

pub fn setup_camera(mut commands: Commands) {
    let pal = theme::palette(ThemeMode::Black);
    commands.insert_resource(ClearColor(Color::srgb_u8(
        pal.viewport_clear_rgb[0],
        pal.viewport_clear_rgb[1],
        pal.viewport_clear_rgb[2],
    )));

    commands.spawn((
        Camera3d::default(),
        Camera {
            hdr: true,
            ..default()
        },
        Bloom {
            intensity: 0.18,
            low_frequency_boost: 0.55,
            high_pass_frequency: 0.9,
            ..Bloom::NATURAL
        },
        Transform::from_xyz(8.5, 7.5, 9.5).looking_at(Vec3::ZERO, Vec3::Y),
        PanOrbitCamera {
            focus: Vec3::ZERO,
            target_focus: Vec3::ZERO,
            target_yaw: 0.72,
            target_pitch: 0.62,
            target_radius: 13.5,
            button_orbit: MouseButton::Right,
            button_pan: MouseButton::Middle,
            orbit_sensitivity: 0.85,
            pan_sensitivity: 0.85,
            zoom_sensitivity: 0.55,
            ..default()
        },
    ));
}

pub fn setup_lighting(mut commands: Commands) {
    commands.insert_resource(AmbientLight {
        color: Color::srgb(0.55, 0.68, 0.90),
        brightness: 380.0,
    });

    commands.spawn((
        DirectionalLight {
            illuminance: 9500.0,
            shadows_enabled: true,
            color: Color::srgb(0.96, 0.98, 1.0),
            ..default()
        },
        Transform::from_xyz(12.0, 18.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn((
        PointLight {
            intensity: 45_000.0,
            color: Color::srgb(0.13, 0.83, 0.93),
            range: 45.0,
            ..default()
        },
        Transform::from_xyz(-8.0, 6.0, -7.0),
    ));

    commands.spawn((
        PointLight {
            intensity: 28_000.0,
            color: Color::srgb(0.98, 0.75, 0.25),
            range: 40.0,
            ..default()
        },
        Transform::from_xyz(8.0, 4.0, 8.0),
    ));
}

/// Applies camera preset requests and diagnostic-location jumps cleanly to the 3D orbit controller.
pub fn camera_preset_system(
    eda: Res<EdaState>,
    mut ui: ResMut<UiState>,
    mut cameras: Query<&mut PanOrbitCamera>,
) {
    if let Some(bbox) = ui.jump_to_bbox_req {
        // Mirror jump location onto 3D focus when active layout exists (2D canvas consumes req or clears next frame)
        let wx = (((bbox.min.x + bbox.max.x) as f64 * 0.5 - eda.layout_xform_cx) as f32)
            * eda.layout_xform_scale;
        let wz = (((bbox.min.y + bbox.max.y) as f64 * 0.5 - eda.layout_xform_cy) as f32)
            * eda.layout_xform_scale;
        for mut cam in &mut cameras {
            cam.target_focus = Vec3::new(wx, 0.25, wz);
            cam.target_radius = cam.target_radius.min(5.5);
            cam.force_update = true;
        }
    }

    let Some(preset) = ui.camera_preset_req.take() else {
        return;
    };

    for mut cam in &mut cameras {
        match preset {
            CameraPreset::Iso3D | CameraPreset::Reset => {
                cam.target_focus = Vec3::ZERO;
                cam.target_yaw = 0.72;
                cam.target_pitch = 0.62;
                cam.target_radius = 13.5;
            }
            CameraPreset::Top2D => {
                cam.target_focus = Vec3::ZERO;
                cam.target_yaw = 0.0;
                cam.target_pitch = std::f32::consts::FRAC_PI_2 - 0.02;
                cam.target_radius = 14.0;
            }
            CameraPreset::CrossSection => {
                cam.target_focus = Vec3::new(0.0, 0.35, 0.0);
                cam.target_yaw = 0.0;
                cam.target_pitch = 0.06;
                cam.target_radius = 11.5;
            }
        }
        cam.force_update = true;
    }
}

/// Synchronizes 3D clear color, lighting, floorplate material, Camera::viewport split rect,
/// and prevents Orbit/Zoom from intercepting pointer events over 2D KLayout or egui docks.
#[allow(clippy::too_many_arguments)]
pub fn sync_camera_theme_and_viewport_system(
    ui_state: Res<UiState>,
    mut cache: Local<Option<ThemeMode>>,
    mut clear_color: ResMut<ClearColor>,
    mut ambient: ResMut<AmbientLight>,
    mut contexts: EguiContexts,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut floor_mats: Query<(&ChipLayer, &MeshMaterial3d<StandardMaterial>)>,
    mut cameras: Query<(&mut Camera, &mut PanOrbitCamera)>,
) {
    let canvas_mode = ui_state.canvas_bg_override.unwrap_or(ui_state.theme_mode);
    if *cache != Some(canvas_mode) {
        *cache = Some(canvas_mode);
        let pal = theme::palette(canvas_mode);
        clear_color.0 = Color::srgb_u8(
            pal.viewport_clear_rgb[0],
            pal.viewport_clear_rgb[1],
            pal.viewport_clear_rgb[2],
        );
        if pal.is_dark {
            ambient.color = Color::srgb(0.55, 0.68, 0.90);
            ambient.brightness = 380.0;
        } else {
            ambient.color = Color::srgb(0.95, 0.97, 1.0);
            ambient.brightness = 760.0;
        }
        for (layer, handle) in &mut floor_mats {
            if layer.is_grid {
                if let Some(m) = materials.get_mut(&handle.0) {
                    *m = grid_floor_material(pal.is_dark);
                }
            }
        }
    }

    let Ok(win) = windows.get_single() else {
        return;
    };
    let raw_w = win.physical_width();
    let raw_h = win.physical_height();
    if raw_w < 16 || raw_h < 16 {
        for (mut cam, mut orbit) in &mut cameras {
            cam.is_active = false;
            cam.viewport = None;
            orbit.enabled = false;
        }
        return;
    }
    let win_w = raw_w;
    let win_h = raw_h;
    let sf = win.scale_factor().max(0.5);
    let ctx = contexts.ctx_mut();
    let pointer_logical = win.cursor_position();
    let pointer_over_ui = ctx.is_pointer_over_area() || ctx.wants_pointer_input();

    for (mut cam, mut orbit) in &mut cameras {
        if let Some([x0, y0, x1, y1]) = ui_state.viewport_3d_rect {
            let px = (x0 * sf).round().clamp(0.0, (win_w - 1) as f32) as u32;
            let py = (y0 * sf).round().clamp(0.0, (win_h - 1) as f32) as u32;
            let pw = ((x1 - x0) * sf).round().max(1.0) as u32;
            let ph = ((y1 - y0) * sf).round().max(1.0) as u32;
            let pw_clamped = pw.min(win_w.saturating_sub(px)).max(1);
            let ph_clamped = ph.min(win_h.saturating_sub(py)).max(1);
            cam.is_active = true;
            cam.viewport = Some(Viewport {
                physical_position: UVec2::new(px, py),
                physical_size: UVec2::new(pw_clamped, ph_clamped),
                depth: 0.0..1.0,
            });
            let cursor_in_3d = pointer_logical
                .map(|p| p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1)
                .unwrap_or(false);
            orbit.enabled = cursor_in_3d && !pointer_over_ui && !ui_state.command_palette_open;
        } else {
            cam.is_active = false;
            orbit.enabled = false;
        }
    }
}
