//! 3D Quantum State Visualization Scene
//!
//! Powered by live `EdaState::qpu_report` (`diff_photonic_quantum`):
//! - 3D Height-Mapped Wigner Quasi-Probability Surface W(x, p) with signed coloring
//!   (cyan/emerald positive peaks & glowing crimson/magenta negative interference valleys)
//! - 3D Fock State Probability Towers
//! - Animated 3D Bloch Sphere wireframe + precessing quantum state vector

use crate::app_state::{EdaState, Scene3dMode, UiState};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

#[derive(Component)]
pub struct Quantum3dEntity;

#[derive(Default)]
pub struct Quantum3dCache {
    pub last_key: Option<(String, usize, i64)>,
}

/// Builds a signed 3D Wigner quasi-probability surface mesh (`n x n`).
pub fn build_wigner_3d_mesh(
    wigner_grid: &[f64],
    n: usize,
    span: f32,
    height_scale: f32,
) -> Option<Mesh> {
    if n < 2 || wigner_grid.len() < n * n {
        return None;
    }
    let max_abs = wigner_grid
        .iter()
        .map(|v| v.abs())
        .fold(1e-6_f64, f64::max);

    let norm_w = |gx: usize, gz: usize| -> f32 {
        let v = wigner_grid.get(gz * n + gx).copied().unwrap_or(0.0);
        (v / max_abs).clamp(-1.0, 1.0) as f32
    };

    let mut positions = Vec::with_capacity(n * n);
    let mut normals = Vec::with_capacity(n * n);
    let mut colors = Vec::with_capacity(n * n);
    let d_world = span / (n - 1) as f32;
    let base_y = 0.65_f32;

    for gz in 0..n {
        let wz = (gz as f32 / (n - 1) as f32 - 0.5) * span;
        for gx in 0..n {
            let wx = (gx as f32 / (n - 1) as f32 - 0.5) * span - 1.6;
            let w = norm_w(gx, gz);
            let wy = base_y + w * height_scale;
            positions.push([wx, wy, wz]);

            // Signed quantum colormap: positive -> cyan/emerald, negative -> crimson/magenta
            let col = if w >= 0.0 {
                [
                    0.08 + 0.12 * w,
                    0.45 + 0.55 * w,
                    0.75 + 0.25 * w,
                    0.92,
                ]
            } else {
                let neg = -w;
                [
                    0.75 + 0.25 * neg,
                    0.10 + 0.15 * (1.0 - neg),
                    0.35 + 0.50 * neg,
                    0.94,
                ]
            };
            colors.push(col);

            let xm = if gx > 0 { norm_w(gx - 1, gz) } else { w };
            let xp = if gx + 1 < n { norm_w(gx + 1, gz) } else { w };
            let zm = if gz > 0 { norm_w(gx, gz - 1) } else { w };
            let zp = if gz + 1 < n { norm_w(gx, gz + 1) } else { w };
            let ddx = (xp - xm) * height_scale / (2.0 * d_world.max(1e-4));
            let ddz = (zp - zm) * height_scale / (2.0 * d_world.max(1e-4));
            let nrm = Vec3::new(-ddx, 1.0, -ddz).normalize_or_zero();
            normals.push([nrm.x, nrm.y, nrm.z]);
        }
    }

    let mut indices = Vec::with_capacity((n - 1) * (n - 1) * 6);
    for gz in 0..(n - 1) {
        for gx in 0..(n - 1) {
            let i00 = (gz * n + gx) as u32;
            let i10 = (gz * n + gx + 1) as u32;
            let i01 = ((gz + 1) * n + gx) as u32;
            let i11 = ((gz + 1) * n + gx + 1) as u32;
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

#[allow(clippy::too_many_arguments)]
pub fn quantum_3d_system(
    mut commands: Commands,
    mut eda: ResMut<EdaState>,
    ui_state: Res<UiState>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut gizmos: Gizmos,
    mut entities: Query<(Entity, &mut Visibility), With<Quantum3dEntity>>,
    mut cache: Local<Quantum3dCache>,
) {
    let active = ui_state.scene_3d_mode == Scene3dMode::Quantum3D;
    if !active {
        for (_, mut vis) in &mut entities {
            *vis = Visibility::Hidden;
        }
        return;
    }

    // Ensure QPU suite data exists as soon as the user enters 3D Quantum mode
    if eda.qpu_report.is_none() {
        eda.run_qft4_qpu();
    }

    if let Some(ref qpu) = eda.qpu_report {
        let key = (
            qpu.preset_name.clone(),
            qpu.wigner_grid_n,
            (qpu.gkp_negativity_vol * 10000.0).round() as i64,
        );
        if cache.last_key.as_ref() != Some(&key) {
            cache.last_key = Some(key);
            for (ent, _) in &entities {
                commands.entity(ent).despawn_recursive();
            }

            // Optical bench reference baseplate at W = 0
            let bench_mesh = meshes.add(Plane3d::default().mesh().size(11.5, 8.0));
            let bench_mat = materials.add(StandardMaterial {
                base_color: Color::srgba(0.07, 0.11, 0.18, 0.55),
                metallic: 0.25,
                perceptual_roughness: 0.7,
                alpha_mode: AlphaMode::Blend,
                ..default()
            });
            commands.spawn((
                Mesh3d(bench_mesh),
                MeshMaterial3d(bench_mat),
                Transform::from_xyz(0.0, 0.65, 0.0),
                Visibility::Visible,
                Quantum3dEntity,
            ));

            // 3D Wigner Quasi-Probability Surface
            if let Some(wig_mesh) =
                build_wigner_3d_mesh(&qpu.wigner_grid, qpu.wigner_grid_n, 5.4, 1.85)
            {
                let wig_mat = materials.add(StandardMaterial {
                    base_color: Color::WHITE,
                    emissive: LinearRgba::rgb(0.05, 0.14, 0.20),
                    metallic: 0.18,
                    perceptual_roughness: 0.30,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    ..default()
                });
                commands.spawn((
                    Mesh3d(meshes.add(wig_mesh)),
                    MeshMaterial3d(wig_mat),
                    Transform::IDENTITY,
                    Visibility::Visible,
                    Quantum3dEntity,
                ));
            }

            // 3D Fock Probability Bar Towers
            let n_bars = qpu.fock_probs.len().min(10);
            let max_p = qpu
                .fock_probs
                .iter()
                .take(n_bars)
                .map(|(_, p)| *p)
                .fold(0.05_f64, f64::max);
            for (i, (_ket, prob)) in qpu.fock_probs.iter().take(n_bars).enumerate() {
                let h = ((*prob / max_p) as f32 * 2.2).max(0.06);
                let bx = -4.2 + i as f32 * 0.56;
                let bar_mesh = meshes.add(Cuboid::new(0.34, h, 0.34));
                let frac = (*prob / max_p).clamp(0.0, 1.0) as f32;
                let bar_mat = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.10 + 0.15 * frac, 0.65 + 0.30 * frac, 0.96),
                    emissive: LinearRgba::rgb(0.08 * frac, 0.55 * frac, 0.95 * frac),
                    metallic: 0.65,
                    perceptual_roughness: 0.20,
                    ..default()
                });
                commands.spawn((
                    Mesh3d(bar_mesh),
                    MeshMaterial3d(bar_mat),
                    Transform::from_xyz(bx, 0.65 + h * 0.5, -3.35),
                    Visibility::Visible,
                    Quantum3dEntity,
                ));
            }
        } else {
            for (_, mut vis) in &mut entities {
                *vis = Visibility::Visible;
            }
        }
    }

    // Animated 3D Bloch Sphere beside the Wigner surface
    let bloch_center = Vec3::new(3.25, 1.65, 0.0);
    let r = 1.35_f32;
    let ring_col = Color::srgba(0.28, 0.68, 0.95, 0.55);
    gizmos.circle(
        Isometry3d::new(bloch_center, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        r,
        ring_col,
    );
    gizmos.circle(
        Isometry3d::new(bloch_center, Quat::IDENTITY),
        r,
        Color::srgba(0.28, 0.68, 0.95, 0.35),
    );
    gizmos.circle(
        Isometry3d::new(bloch_center, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
        r,
        Color::srgba(0.28, 0.68, 0.95, 0.35),
    );

    // Axes |0> / |1>, |+>, |i>
    gizmos.line(
        bloch_center - Vec3::Y * (r * 1.15),
        bloch_center + Vec3::Y * (r * 1.15),
        Color::srgb(0.45, 0.85, 0.65),
    );
    gizmos.line(
        bloch_center - Vec3::X * (r * 1.1),
        bloch_center + Vec3::X * (r * 1.1),
        Color::srgba(0.7, 0.7, 0.8, 0.4),
    );
    gizmos.line(
        bloch_center - Vec3::Z * (r * 1.1),
        bloch_center + Vec3::Z * (r * 1.1),
        Color::srgba(0.7, 0.7, 0.8, 0.4),
    );

    // Precessing quantum state vector driven by live MZI T_bar & time
    let t_bar = eda.current_bar_transmission().clamp(0.0, 1.0) as f32;
    let theta = (1.0 - 2.0 * t_bar).acos();
    let phi = if eda.playing && !ui_state.reduced_motion {
        time.elapsed_secs() * ui_state.flow_speed.max(0.25) * 1.4
    } else {
        eda.flow_phase * 0.4
    };
    let dir = Vec3::new(
        theta.sin() * phi.cos(),
        theta.cos(),
        theta.sin() * phi.sin(),
    );
    let tip = bloch_center + dir * r;
    gizmos.line(bloch_center, tip, Color::srgb(1.0, 0.78, 0.16));
    gizmos.cuboid(
        Transform::from_translation(tip).with_scale(Vec3::splat(0.14)),
        Color::srgb(0.20, 1.0, 0.85),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::VertexAttributeValues;

    #[test]
    fn test_wigner_3d_surface_mesh_signed_heights() {
        let mut w = vec![0.0_f64; 12 * 12];
        w[3 * 12 + 3] = 1.0;
        w[8 * 12 + 8] = -0.6;
        let mesh = build_wigner_3d_mesh(&w, 12, 5.0, 1.5).expect("valid wigner mesh");
        let pos = match mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
            VertexAttributeValues::Float32x3(v) => v,
            _ => panic!("expected Float32x3"),
        };
        assert_eq!(pos.len(), 144);
        let max_y = pos.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        let min_y = pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!(max_y > 0.65 && min_y < 0.65);
    }
}
