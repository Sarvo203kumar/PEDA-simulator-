//! Parametric Foundry Photonic Component Models and Standard Cells.
//!
//! Generates physical mask geometries, optical S-parameter compact models,
//! and pin port definitions compliant with foundry PDK rules.

use crate::pdk_spec::{LayerPurpose, PhotonicPdk};
use diff_photonic_core::{Complex, SMatrix};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Optical I/O Port Definition on a Photonic Component.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentPort {
    pub name: String,
    pub x_um: f64,
    pub y_um: f64,
    pub orientation_deg: f64,
    pub width_nm: f64,
}

/// 2D Point in micrometer layout coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PdkPoint {
    pub x: f64,
    pub y: f64,
}

impl PdkPoint {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Polygonal geometry element associated with a GDSII layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PdkPolygon {
    pub layer: u16,
    pub datatype: u16,
    pub vertices: Vec<PdkPoint>,
}

/// A standard parametric cell with mask geometries and ports.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PhotonicCell {
    pub cell_name: String,
    pub ports: Vec<ComponentPort>,
    pub polygons: Vec<PdkPolygon>,
}

pub struct PdkComponentFactory;

impl PdkComponentFactory {
    /// Generates a straight strip waveguide standard cell.
    pub fn create_waveguide(
        pdk: &PhotonicPdk,
        length_um: f64,
        width_nm: f64,
    ) -> Result<PhotonicCell, String> {
        if width_nm < pdk.rules.min_waveguide_width_nm {
            return Err(format!(
                "Waveguide width {:.1} nm violates PDK min width {:.1} nm",
                width_nm, pdk.rules.min_waveguide_width_nm
            ));
        }

        let (core_layer, core_dt) = pdk
            .get_layer(LayerPurpose::WaveguideCore)
            .ok_or("WaveguideCore layer undefined in PDK")?;

        let w_um = width_nm * 1e-3;
        let half_w = w_um * 0.5;

        let vertices = vec![
            PdkPoint::new(0.0, -half_w),
            PdkPoint::new(length_um, -half_w),
            PdkPoint::new(length_um, half_w),
            PdkPoint::new(0.0, half_w),
        ];

        let ports = vec![
            ComponentPort {
                name: "opt1".to_string(),
                x_um: 0.0,
                y_um: 0.0,
                orientation_deg: 180.0,
                width_nm,
            },
            ComponentPort {
                name: "opt2".to_string(),
                x_um: length_um,
                y_um: 0.0,
                orientation_deg: 0.0,
                width_nm,
            },
        ];

        Ok(PhotonicCell {
            cell_name: format!("WAVEGUIDE_{:.0}um", length_um),
            ports,
            polygons: vec![PdkPolygon {
                layer: core_layer,
                datatype: core_dt,
                vertices,
            }],
        })
    }

    /// Generates a 2x2 directional coupler standard cell.
    pub fn create_directional_coupler(
        pdk: &PhotonicPdk,
        coupling_length_um: f64,
        gap_nm: f64,
        width_nm: f64,
    ) -> Result<PhotonicCell, String> {
        if gap_nm < pdk.rules.min_coupling_gap_nm {
            return Err(format!(
                "Coupler gap {:.1} nm violates PDK min gap {:.1} nm",
                gap_nm, pdk.rules.min_coupling_gap_nm
            ));
        }

        let (core_layer, core_dt) = pdk
            .get_layer(LayerPurpose::WaveguideCore)
            .ok_or("WaveguideCore layer undefined in PDK")?;

        let w_um = width_nm * 1e-3;
        let gap_um = gap_nm * 1e-3;
        let pitch_um = w_um + gap_um;

        // Waveguide 0 (bottom)
        let poly0 = PdkPolygon {
            layer: core_layer,
            datatype: core_dt,
            vertices: vec![
                PdkPoint::new(0.0, -pitch_um * 0.5 - w_um * 0.5),
                PdkPoint::new(coupling_length_um, -pitch_um * 0.5 - w_um * 0.5),
                PdkPoint::new(coupling_length_um, -pitch_um * 0.5 + w_um * 0.5),
                PdkPoint::new(0.0, -pitch_um * 0.5 + w_um * 0.5),
            ],
        };

        // Waveguide 1 (top)
        let poly1 = PdkPolygon {
            layer: core_layer,
            datatype: core_dt,
            vertices: vec![
                PdkPoint::new(0.0, pitch_um * 0.5 - w_um * 0.5),
                PdkPoint::new(coupling_length_um, pitch_um * 0.5 - w_um * 0.5),
                PdkPoint::new(coupling_length_um, pitch_um * 0.5 + w_um * 0.5),
                PdkPoint::new(0.0, pitch_um * 0.5 + w_um * 0.5),
            ],
        };

        let ports = vec![
            ComponentPort {
                name: "in0".to_string(),
                x_um: 0.0,
                y_um: -pitch_um * 0.5,
                orientation_deg: 180.0,
                width_nm,
            },
            ComponentPort {
                name: "in1".to_string(),
                x_um: 0.0,
                y_um: pitch_um * 0.5,
                orientation_deg: 180.0,
                width_nm,
            },
            ComponentPort {
                name: "out0".to_string(),
                x_um: coupling_length_um,
                y_um: -pitch_um * 0.5,
                orientation_deg: 0.0,
                width_nm,
            },
            ComponentPort {
                name: "out1".to_string(),
                x_um: coupling_length_um,
                y_um: pitch_um * 0.5,
                orientation_deg: 0.0,
                width_nm,
            },
        ];

        Ok(PhotonicCell {
            cell_name: format!("DC_2X2_L{:.0}G{:.0}", coupling_length_um, gap_nm),
            ports,
            polygons: vec![poly0, poly1],
        })
    }

    /// Generates a Bragg Grating Fiber Coupler standard cell.
    pub fn create_grating_coupler(
        pdk: &PhotonicPdk,
        grating_pitch_nm: f64,
        num_teeth: usize,
    ) -> Result<PhotonicCell, String> {
        let (core_layer, core_dt) = pdk
            .get_layer(LayerPurpose::WaveguideCore)
            .ok_or("WaveguideCore layer undefined")?;
        let (slab_layer, slab_dt) = pdk
            .get_layer(LayerPurpose::SlabEtch)
            .ok_or("SlabEtch layer undefined")?;

        let mut polygons = Vec::new();
        let pitch_um = grating_pitch_nm * 1e-3;
        let duty_cycle = 0.50;
        let tooth_w = pitch_um * duty_cycle;
        let coupler_len = num_teeth as f64 * pitch_um;
        let coupler_w = 12.0; // 12 um wide fiber aperture

        // Base strip/slab region
        polygons.push(PdkPolygon {
            layer: core_layer,
            datatype: core_dt,
            vertices: vec![
                PdkPoint::new(0.0, -coupler_w * 0.5),
                PdkPoint::new(coupler_len, -coupler_w * 0.5),
                PdkPoint::new(coupler_len, coupler_w * 0.5),
                PdkPoint::new(0.0, coupler_w * 0.5),
            ],
        });

        // Etched teeth in slab layer
        for i in 0..num_teeth {
            let x0 = i as f64 * pitch_um;
            let x1 = x0 + tooth_w;
            polygons.push(PdkPolygon {
                layer: slab_layer,
                datatype: slab_dt,
                vertices: vec![
                    PdkPoint::new(x0, -coupler_w * 0.5),
                    PdkPoint::new(x1, -coupler_w * 0.5),
                    PdkPoint::new(x1, coupler_w * 0.5),
                    PdkPoint::new(x0, coupler_w * 0.5),
                ],
            });
        }

        let ports = vec![ComponentPort {
            name: "opt_in".to_string(),
            x_um: 0.0,
            y_um: 0.0,
            orientation_deg: 180.0,
            width_nm: 500.0,
        }];

        Ok(PhotonicCell {
            cell_name: format!("GRATING_P{:.0}N{}", grating_pitch_nm, num_teeth),
            ports,
            polygons,
        })
    }

    /// Evaluates optical S-matrix for a directional coupler at nominal wavelength.
    pub fn evaluate_coupler_s_matrix(
        coupling_length_um: f64,
        lc_um: f64,
        insertion_loss_db: f64,
    ) -> SMatrix {
        let alpha = 10.0_f64.powf(-insertion_loss_db / 20.0);
        let theta = (PI * 0.5) * (coupling_length_um / lc_um);
        let t = alpha * theta.cos();
        let k = alpha * theta.sin();

        // 4-port S-matrix: Ports 0,1 (inputs) -> Ports 2,3 (outputs)
        let mut s = SMatrix::new(4);
        s.set(2, 0, Complex::new(t, 0.0));
        s.set(0, 2, Complex::new(t, 0.0));
        s.set(3, 0, Complex::new(0.0, k));
        s.set(0, 3, Complex::new(0.0, k));

        s.set(2, 1, Complex::new(0.0, k));
        s.set(1, 2, Complex::new(0.0, k));
        s.set(3, 1, Complex::new(t, 0.0));
        s.set(1, 3, Complex::new(t, 0.0));

        s
    }
}
