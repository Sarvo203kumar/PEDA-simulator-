//! Physically-Based Rendering (PBR) Materials, PDK-Driven Layer Stack, and Thermal Shader Helpers.

use bevy::prelude::*;
use diff_photonic_pdk::{LayerPurpose, PhotonicPdk};

/// Photonic & CMOS GDSII/OASIS/DEF Layer PBR Configuration.
#[derive(Clone, Debug)]
pub struct LayerConfig {
    pub layer_id: i16,
    pub name: String,
    pub is_optical: bool,
    pub is_substrate: bool,
    pub purpose: Option<LayerPurpose>,
    pub color: Color,
    pub metallic: f32,
    pub roughness: f32,
    pub alpha: f32,
    pub z_base: f32,
    pub thickness: f32,
    pub emissive: Color,
}

fn purpose_visuals(purpose: LayerPurpose) -> (&'static str, bool, bool, Color, f32, f32, f32, f32, f32, Color) {
    match purpose {
        LayerPurpose::WaveguideCore => (
            "WG Core (Si)",
            true,
            false,
            Color::srgb(0.08, 0.72, 0.88),
            0.12,
            0.18,
            0.96,
            0.08,
            0.14,
            Color::srgb(0.02, 0.14, 0.20),
        ),
        LayerPurpose::SlabEtch => (
            "Slab / Partial Etch",
            true,
            false,
            Color::srgb(0.20, 0.48, 0.92),
            0.10,
            0.42,
            0.72,
            0.02,
            0.08,
            Color::BLACK,
        ),
        LayerPurpose::WaveguideClad => (
            "WG Cladding (SiO2)",
            true,
            false,
            Color::srgb(0.32, 0.56, 0.72),
            0.05,
            0.55,
            0.28,
            0.01,
            0.16,
            Color::BLACK,
        ),
        LayerPurpose::HeaterDoped | LayerPurpose::HeaterMetal => (
            "TiN / Doped Heater",
            true,
            false,
            Color::srgb(0.95, 0.68, 0.12),
            0.68,
            0.28,
            0.98,
            0.32,
            0.10,
            Color::srgb(0.30, 0.16, 0.02),
        ),
        LayerPurpose::ViaContact => (
            "Via / Contact",
            false,
            false,
            Color::srgb(0.80, 0.82, 0.88),
            0.90,
            0.22,
            1.0,
            0.44,
            0.16,
            Color::BLACK,
        ),
        LayerPurpose::MetalPad => (
            "Metal Pad / TopMetal",
            false,
            false,
            Color::srgb(0.88, 0.56, 0.20),
            0.92,
            0.18,
            0.94,
            0.62,
            0.18,
            Color::BLACK,
        ),
        LayerPurpose::DeepTrench => (
            "Oxide Trench / Undercut",
            false,
            true,
            Color::srgb(0.16, 0.22, 0.34),
            0.05,
            0.65,
            0.38,
            -0.05,
            0.12,
            Color::BLACK,
        ),
        LayerPurpose::PinRec => (
            "Optical Pin",
            true,
            false,
            Color::srgb(0.18, 0.78, 0.58),
            0.15,
            0.30,
            0.85,
            0.20,
            0.05,
            Color::BLACK,
        ),
        LayerPurpose::DevRec => (
            "Device Bounds",
            false,
            false,
            Color::srgb(0.45, 0.52, 0.64),
            0.05,
            0.60,
            0.20,
            0.01,
            0.04,
            Color::BLACK,
        ),
        LayerPurpose::TextAnnotation => (
            "Annotation",
            false,
            false,
            Color::srgb(0.38, 0.72, 0.95),
            0.10,
            0.35,
            0.65,
            0.22,
            0.04,
            Color::BLACK,
        ),
    }
}

/// Resolves a `(gds_layer, datatype)` pair dynamically against the active `PhotonicPdk`
/// (`SiEPIC`, `AIM Photonics`, `GF Fotonix`) with CMOS layer fallback.
pub fn get_layer_config_for_pdk(
    pdk: &PhotonicPdk,
    layer_id: i16,
    datatype: i16,
) -> LayerConfig {
    let u_layer = layer_id.max(0) as u16;
    let u_dt = datatype.max(0) as u16;

    // 1. Exact PDK (layer, datatype) match first
    for (&purpose, def) in &pdk.layers {
        if def.layer == u_layer && def.datatype == u_dt {
            let (fallback_lbl, is_opt, is_sub, col, met, rough, alpha, z_base, thick, emis) =
                purpose_visuals(purpose);
            let lbl = if def.name.is_empty() {
                fallback_lbl.to_string()
            } else {
                def.name.clone()
            };
            return LayerConfig {
                layer_id,
                name: lbl,
                is_optical: is_opt,
                is_substrate: is_sub,
                purpose: Some(purpose),
                color: col,
                metallic: met,
                roughness: rough,
                alpha,
                z_base,
                thickness: thick,
                emissive: emis,
            };
        }
    }
    // 2. Match PDK layer number even if datatype differs
    for (&purpose, def) in &pdk.layers {
        if def.layer == u_layer {
            let (fallback_lbl, is_opt, is_sub, col, met, rough, alpha, z_base, thick, emis) =
                purpose_visuals(purpose);
            let lbl = if def.name.is_empty() {
                fallback_lbl.to_string()
            } else {
                def.name.clone()
            };
            return LayerConfig {
                layer_id,
                name: lbl,
                is_optical: is_opt,
                is_substrate: is_sub,
                purpose: Some(purpose),
                color: col,
                metallic: met,
                roughness: rough,
                alpha,
                z_base,
                thickness: thick,
                emissive: emis,
            };
        }
    }

    // 3. Fallback CMOS / standard GDSII routing stack (fixes photonic_qpu 2/3/4/5 and LEF/DEF layers)
    match layer_id {
        0 => LayerConfig {
            layer_id,
            name: "Substrate (Si)".into(),
            is_optical: false,
            is_substrate: true,
            purpose: None,
            color: Color::srgb(0.14, 0.18, 0.26),
            metallic: 0.20,
            roughness: 0.85,
            alpha: 1.0,
            z_base: -0.25,
            thickness: 0.22,
            emissive: Color::BLACK,
        },
        3 => LayerConfig {
            layer_id,
            name: "Poly-Si Gate".into(),
            is_optical: false,
            is_substrate: false,
            purpose: None,
            color: Color::srgb(0.58, 0.45, 0.94),
            metallic: 0.30,
            roughness: 0.40,
            alpha: 0.88,
            z_base: 0.14,
            thickness: 0.12,
            emissive: Color::BLACK,
        },
        4 => LayerConfig {
            layer_id,
            name: "Contact".into(),
            is_optical: false,
            is_substrate: false,
            purpose: Some(LayerPurpose::ViaContact),
            color: Color::srgb(0.76, 0.78, 0.84),
            metallic: 0.82,
            roughness: 0.28,
            alpha: 1.0,
            z_base: 0.26,
            thickness: 0.16,
            emissive: Color::BLACK,
        },
        5 => LayerConfig {
            layer_id,
            name: "Metal-1".into(),
            is_optical: false,
            is_substrate: false,
            purpose: None,
            color: Color::srgb(0.20, 0.58, 0.94),
            metallic: 0.85,
            roughness: 0.22,
            alpha: 0.90,
            z_base: 0.44,
            thickness: 0.14,
            emissive: Color::BLACK,
        },
        6 => LayerConfig {
            layer_id,
            name: "Via-1".into(),
            is_optical: false,
            is_substrate: false,
            purpose: Some(LayerPurpose::ViaContact),
            color: Color::srgb(0.60, 0.66, 0.76),
            metallic: 0.88,
            roughness: 0.24,
            alpha: 1.0,
            z_base: 0.58,
            thickness: 0.16,
            emissive: Color::BLACK,
        },
        7 => LayerConfig {
            layer_id,
            name: "Metal-2".into(),
            is_optical: false,
            is_substrate: false,
            purpose: Some(LayerPurpose::MetalPad),
            color: Color::srgb(0.18, 0.76, 0.56),
            metallic: 0.85,
            roughness: 0.22,
            alpha: 0.88,
            z_base: 0.76,
            thickness: 0.18,
            emissive: Color::BLACK,
        },
        _ => LayerConfig {
            layer_id,
            name: format!("Layer_{layer_id}_{datatype}"),
            is_optical: layer_id == 1 || layer_id == 2,
            is_substrate: false,
            purpose: None,
            color: Color::srgb(0.42, 0.60, 0.82),
            metallic: 0.45,
            roughness: 0.40,
            alpha: 0.85,
            z_base: (layer_id.max(0) as f32 * 0.06).min(1.4),
            thickness: 0.10,
            emissive: Color::BLACK,
        },
    }
}

/// Maps a layer config + thermal overlay + optical intensity into a PBR material.
pub fn build_layer_material(
    cfg: &LayerConfig,
    thermal_overlay: bool,
    thermal_intensity: f32,
) -> StandardMaterial {
    if thermal_overlay {
        let t = thermal_intensity.clamp(0.0, 1.0);
        if matches!(
            cfg.purpose,
            Some(LayerPurpose::HeaterDoped) | Some(LayerPurpose::HeaterMetal)
        ) {
            let base = Color::srgb(0.95 + 0.05 * t, 0.65 * (1.0 - 0.55 * t), 0.18 + 0.26 * t);
            return StandardMaterial {
                base_color: base,
                metallic: 0.45,
                perceptual_roughness: 0.25,
                emissive: LinearRgba::rgb(0.8 + 1.4 * t, 0.25 + 0.15 * (1.0 - t), 0.05),
                alpha_mode: AlphaMode::Opaque,
                ..default()
            };
        } else if cfg.is_optical {
            let base = Color::srgb(0.15 + 0.65 * t, 0.78 - 0.28 * t, 0.92 - 0.55 * t);
            return StandardMaterial {
                base_color: base,
                metallic: 0.12,
                perceptual_roughness: 0.22,
                emissive: LinearRgba::rgb(0.25 * t, 0.12, 0.18 * (1.0 - t)),
                alpha_mode: AlphaMode::Blend,
                ..default()
            };
        }
    }

    let base_color = cfg.color.with_alpha(cfg.alpha);
    StandardMaterial {
        base_color,
        metallic: cfg.metallic,
        perceptual_roughness: cfg.roughness,
        emissive: cfg.emissive.into(),
        alpha_mode: if cfg.alpha < 0.99 {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        },
        ..default()
    }
}

pub fn grid_floor_material(dark_mode: bool) -> StandardMaterial {
    if dark_mode {
        StandardMaterial {
            base_color: Color::srgb_u8(14, 18, 28),
            metallic: 0.05,
            perceptual_roughness: 0.92,
            ..default()
        }
    } else {
        StandardMaterial {
            base_color: Color::srgb_u8(216, 222, 232),
            metallic: 0.04,
            perceptual_roughness: 0.88,
            ..default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pdk_layer_21_disambiguation_between_siepic_and_aim() {
        let siepic = PhotonicPdk::siepic_ubc();
        let aim = PhotonicPdk::aim_photonics();
        let cfg_s = get_layer_config_for_pdk(&siepic, 21, 0);
        let cfg_a = get_layer_config_for_pdk(&aim, 21, 0);
        assert_eq!(cfg_s.purpose, Some(LayerPurpose::DeepTrench));
        assert!(cfg_s.is_substrate);
        assert_eq!(cfg_a.purpose, Some(LayerPurpose::SlabEtch));
        assert!(cfg_a.is_optical);
        assert!(!cfg_a.is_substrate);
    }
}
