//! 3D-IC Multi-Die Packaging & TSV Array Scene
//!
//! Powered by `layout_sim::packaging_3d::{MultiDiePackage, DieLayer3D, TsvSpec}`:
//! - Solves vertical 1D thermal stack junction temperatures & TSV R/C parasitics
//! - Renders stacked translucent dies color-coded by temperature
//! - Batches 64+ copper TSV pillars and gold micro-bumps into minimal draw calls
//! - Animates rising heat convection + vertical TSV signal pulses

use crate::app_state::{EdaState, Scene3dMode, UiState};
use crate::ui::theme;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use layout_sim::packaging_3d::{DieLayer3D, MultiDiePackage, TsvSpec};

#[derive(Component)]
pub struct DieStackEntity;

#[derive(Default)]
pub struct DieStackCache {
    pub built: bool,
    pub last_dac_key: u32,
    pub die_temps_c: Vec<f64>,
    pub tsv_r_mohm: f64,
    pub tsv_c_ff: f64,
}

fn build_package_model(heater_power_w: f64) -> (MultiDiePackage, Vec<f64>, f64, f64) {
    let tsv = TsvSpec {
        diameter_um: 5.0,
        height_um: 50.0,
        liner_thickness_nm: 200.0,
        pitch_um: 20.0,
    };
    let mut pkg = MultiDiePackage::new(tsv, 512);
    pkg.add_die(DieLayer3D::new("Si Interposer (TSV Carrier)", 100.0, 1.5));
    pkg.add_die(DieLayer3D::new("Photonic QPU Die (SiN/Si)", 60.0, 4.0 + heater_power_w));
    pkg.add_die(DieLayer3D::new("CMOS DAC & SerDes Control", 80.0, 18.0));
    pkg.add_die(DieLayer3D::new("HBM3 SRAM Cache Die", 70.0, 12.5));

    let temps = pkg.solve_thermal_stack(25.0);
    let pars = pkg.extract_tsv_parasitics();
    (pkg, temps, pars.resistance_mohm, pars.capacitance_ff)
}

/// Builds a batched mesh of an `n x n` array of hexagonal/octagonal pillars (for TSVs or micro-bumps).
pub fn build_pillar_array_mesh(
    grid_n: usize,
    span: f32,
    radius: f32,
    y_bot: f32,
    y_top: f32,
    sides: usize,
) -> Mesh {
    let sides = sides.max(6);
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for gx in 0..grid_n {
        let fx = if grid_n <= 1 {
            0.0
        } else {
            gx as f32 / (grid_n - 1) as f32 - 0.5
        };
        let cx = fx * span;
        for gz in 0..grid_n {
            let fz = if grid_n <= 1 {
                0.0
            } else {
                gz as f32 / (grid_n - 1) as f32 - 0.5
            };
            let cz = fz * span;

            for s in 0..sides {
                let a0 = (s as f32 / sides as f32) * std::f32::consts::TAU;
                let a1 = ((s + 1) as f32 / sides as f32) * std::f32::consts::TAU;
                let (s0, c0) = a0.sin_cos();
                let (s1, c1) = a1.sin_cos();
                let p0b = [cx + radius * c0, y_bot, cz + radius * s0];
                let p1b = [cx + radius * c1, y_bot, cz + radius * s1];
                let p1t = [cx + radius * c1, y_top, cz + radius * s1];
                let p0t = [cx + radius * c0, y_top, cz + radius * s0];
                let mid = (a0 + a1) * 0.5;
                let n = [mid.cos(), 0.0, mid.sin()];

                let idx = positions.len() as u32;
                positions.extend_from_slice(&[p0b, p1b, p1t, p0t]);
                normals.extend_from_slice(&[n, n, n, n]);
                indices.extend_from_slice(&[idx, idx + 2, idx + 1, idx, idx + 3, idx + 2]);
            }

            // Top and bottom caps
            let cap_bot = positions.len() as u32;
            positions.push([cx, y_bot, cz]);
            normals.push([0.0, -1.0, 0.0]);
            let cap_top = positions.len() as u32;
            positions.push([cx, y_top, cz]);
            normals.push([0.0, 1.0, 0.0]);

            for s in 0..sides {
                let a0 = (s as f32 / sides as f32) * std::f32::consts::TAU;
                let a1 = ((s + 1) as f32 / sides as f32) * std::f32::consts::TAU;
                let v0 = positions.len() as u32;
                positions.push([cx + radius * a0.cos(), y_top, cz + radius * a0.sin()]);
                normals.push([0.0, 1.0, 0.0]);
                positions.push([cx + radius * a1.cos(), y_top, cz + radius * a1.sin()]);
                normals.push([0.0, 1.0, 0.0]);
                indices.extend_from_slice(&[cap_top, v0 + 1, v0]);

                let b0 = positions.len() as u32;
                positions.push([cx + radius * a0.cos(), y_bot, cz + radius * a0.sin()]);
                normals.push([0.0, -1.0, 0.0]);
                positions.push([cx + radius * a1.cos(), y_bot, cz + radius * a1.sin()]);
                normals.push([0.0, -1.0, 0.0]);
                indices.extend_from_slice(&[cap_bot, b0, b0 + 1]);
            }
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

#[allow(clippy::too_many_arguments)]
pub fn die_stack_3d_system(
    mut commands: Commands,
    mut eda: ResMut<EdaState>,
    ui_state: Res<UiState>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut gizmos: Gizmos,
    mut entities: Query<(Entity, &mut Visibility), With<DieStackEntity>>,
    mut cache: Local<DieStackCache>,
) {
    let active = ui_state.scene_3d_mode == Scene3dMode::DieStack3D;
    if !active {
        for (_, mut vis) in &mut entities {
            *vis = Visibility::Hidden;
        }
        return;
    }

    let dac_sum: u32 = eda.dac_codes.iter().map(|&c| c as u32).sum();
    let needs_rebuild = !cache.built || cache.last_dac_key != dac_sum;

    if needs_rebuild {
        for (ent, _) in &entities {
            commands.entity(ent).despawn_recursive();
        }
        let dac_frac = if eda.dac_codes.is_empty() {
            0.25
        } else {
            dac_sum as f64 / (eda.dac_codes.len() as f64 * 65535.0)
        };
        let (pkg, temps, r_mohm, c_ff) = build_package_model(1.5 + 9.0 * dac_frac);
        cache.built = true;
        cache.last_dac_key = dac_sum;
        cache.die_temps_c = temps.clone();
        cache.tsv_r_mohm = r_mohm;
        cache.tsv_c_ff = c_ff;

        // Package base substrate carrier
        let sub_mesh = meshes.add(Cuboid::new(8.2, 0.22, 8.2));
        let sub_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.08, 0.16, 0.14),
            metallic: 0.25,
            perceptual_roughness: 0.65,
            ..default()
        });
        commands.spawn((
            Mesh3d(sub_mesh),
            MeshMaterial3d(sub_mat),
            Transform::from_xyz(0.0, -0.35, 0.0),
            Visibility::Visible,
            DieStackEntity,
        ));

        // 4 Stacked translucent dies colored by solved temperature
        let tier_y = [0.05_f32, 0.85, 1.65, 2.45];
        let tier_dims = [
            (7.2_f32, 0.20_f32, 7.2_f32),
            (6.4, 0.18, 6.4),
            (6.0, 0.20, 6.0),
            (5.4, 0.22, 5.4),
        ];

        for (i, _die) in pkg.dies.iter().enumerate() {
            let temp = temps.get(i).copied().unwrap_or(30.0);
            let t_norm = ((temp - 25.0) / 35.0).clamp(0.0, 1.0) as f32;
            let col = theme::scientific_colormap(t_norm, true);
            let (sx, sy, sz) = tier_dims[i.min(3)];
            let die_mesh = meshes.add(Cuboid::new(sx, sy, sz));
            let die_mat = materials.add(StandardMaterial {
                base_color: Color::srgba(
                    col.r() as f32 / 255.0,
                    col.g() as f32 / 255.0,
                    col.b() as f32 / 255.0,
                    0.78,
                ),
                emissive: LinearRgba::rgb(
                    (col.r() as f32 / 255.0) * 0.45 * t_norm,
                    (col.g() as f32 / 255.0) * 0.20 * t_norm,
                    (col.b() as f32 / 255.0) * 0.15,
                ),
                metallic: 0.38,
                perceptual_roughness: 0.22,
                alpha_mode: AlphaMode::Blend,
                ..default()
            });
            commands.spawn((
                Mesh3d(die_mesh),
                MeshMaterial3d(die_mat),
                Transform::from_xyz(0.0, tier_y[i.min(3)], 0.0),
                Visibility::Visible,
                DieStackEntity,
            ));
        }

        // Batched 8x8 Copper TSV pillar array across Interposer -> Photonic -> CMOS
        let tsv_mesh = meshes.add(build_pillar_array_mesh(8, 4.8, 0.045, 0.14, 1.56, 8));
        let cu_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.92, 0.54, 0.26),
            emissive: LinearRgba::rgb(0.18, 0.07, 0.02),
            metallic: 0.94,
            perceptual_roughness: 0.18,
            ..default()
        });
        commands.spawn((
            Mesh3d(tsv_mesh),
            MeshMaterial3d(cu_mat),
            Transform::IDENTITY,
            Visibility::Visible,
            DieStackEntity,
        ));

        // Batched 8x8 Gold Micro-Bump array between CMOS Control and HBM3 Cache
        let bump_mesh = meshes.add(build_pillar_array_mesh(8, 4.2, 0.065, 1.75, 2.34, 6));
        let au_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.98, 0.80, 0.22),
            emissive: LinearRgba::rgb(0.20, 0.14, 0.02),
            metallic: 0.95,
            perceptual_roughness: 0.16,
            ..default()
        });
        commands.spawn((
            Mesh3d(bump_mesh),
            MeshMaterial3d(au_mat),
            Transform::IDENTITY,
            Visibility::Visible,
            DieStackEntity,
        ));

        eda.push_log(format!(
            "[3D-IC Stack] Solved 4-die stack ({:.1}..{:.1} C), {} TSVs (R={:.2} mOhm, C={:.1} fF).",
            temps.first().copied().unwrap_or(25.0),
            temps.last().copied().unwrap_or(25.0),
            pkg.tsv_count,
            r_mohm,
            c_ff
        ));
    } else {
        for (_, mut vis) in &mut entities {
            *vis = Visibility::Visible;
        }
    }

    // Animated thermal convection plumes & vertical TSV pulses
    let t = time.elapsed_secs() * ui_state.flow_speed.max(0.25);
    for idx in 0..16 {
        let fx = ((idx % 4) as f32 - 1.5) * 1.4;
        let fz = ((idx / 4) as f32 - 1.5) * 1.4;
        let u = (t * 0.55 + idx as f32 * 0.17) % 1.0;
        let y_pulse = 0.15 + u * 2.35;
        gizmos.cuboid(
            Transform::from_translation(Vec3::new(fx, y_pulse, fz)).with_scale(Vec3::splat(0.085)),
            Color::srgb(0.18, 0.88, 0.98),
        );
        // Rising heat shimmer above top HBM die
        let y_heat = 2.60 + u * 1.15;
        let heat_col = Color::srgba(1.0, 0.42 * (1.0 - u), 0.12, 0.85 * (1.0 - u));
        gizmos.line(
            Vec3::new(fx * 0.9, y_heat, fz * 0.9),
            Vec3::new(fx * 0.9, y_heat + 0.18, fz * 0.9),
            heat_col,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::VertexAttributeValues;

    #[test]
    fn test_die_stack_thermal_and_tsv_mesh() {
        let (_pkg, temps, r_mohm, c_ff) = build_package_model(4.0);
        assert_eq!(temps.len(), 4);
        assert!(temps[3] > temps[0] && temps[0] > 25.0);
        assert!(r_mohm > 0.0 && c_ff > 0.0);

        let mesh = build_pillar_array_mesh(4, 4.0, 0.05, 0.0, 1.0, 8);
        let pos = match mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
            VertexAttributeValues::Float32x3(v) => v,
            _ => panic!("expected Float32x3"),
        };
        assert!(!pos.is_empty());
    }
}
