//! Waveguide Centerline Geometry, Clothoid Euler Bends & Curvature Profiling.
//!
//! Generates C2-continuous Clothoid (Euler) photonic waveguide bends with zero curvature jump
//! at straight-to-bend junctions, suppressing modal transition loss and radiation crosstalk
//! relative to conventional constant-radius circular arcs.

use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;

/// Sampled centerline point along a 2D planar waveguide path.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct WaveguidePathSample {
    pub x_um: f64,
    pub y_um: f64,
    pub tangent_angle_rad: f64,
    pub curvature_inv_um: f64,
    pub arc_len_um: f64,
}

/// Summary comparison of bend centerline geometry properties.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BendGeometrySummary {
    pub samples: Vec<WaveguidePathSample>,
    pub total_arc_length_um: f64,
    pub max_curvature_inv_um: f64,
    pub endpoint_x_um: f64,
    pub endpoint_y_um: f64,
    pub junction_curvature_jump_inv_um: f64,
}

/// Planar photonic bend path generator.
pub struct BendGeometry;

impl BendGeometry {
    /// Generates a 90-degree constant-radius circular bend starting along +x at (0, 0).
    pub fn circular_90deg(radius_um: f64, num_points: usize) -> BendGeometrySummary {
        let n = num_points.max(3);
        let r = radius_um.max(0.1);
        let total_len = FRAC_PI_2 * r;
        let kappa = 1.0 / r;
        let mut samples = Vec::with_capacity(n);

        for i in 0..n {
            let frac = i as f64 / (n - 1) as f64;
            let theta = FRAC_PI_2 * frac;
            samples.push(WaveguidePathSample {
                x_um: r * theta.sin(),
                y_um: r * (1.0 - theta.cos()),
                tangent_angle_rad: theta,
                curvature_inv_um: kappa,
                arc_len_um: total_len * frac,
            });
        }

        BendGeometrySummary {
            endpoint_x_um: r,
            endpoint_y_um: r,
            total_arc_length_um: total_len,
            max_curvature_inv_um: kappa,
            junction_curvature_jump_inv_um: kappa, // Abrupt 0 -> 1/R jump at s=0
            samples,
        }
    }

    /// Generates a symmetric 90-degree Clothoid (Euler) bend with linear curvature ramp
    /// scaled to match the exact effective bounding footprint `(eff_radius_um, eff_radius_um)`.
    /// Curvature starts and ends smoothly at 0, peaking at mid-bend.
    pub fn euler_90deg(eff_radius_um: f64, num_points: usize) -> BendGeometrySummary {
        let n = num_points.max(5);
        let target_r = eff_radius_um.max(0.1);

        // Unscaled Fresnel parameter with total turn angle pi/2 and s in [0, 1]:
        // theta(u) = pi * u^2        for u in [0, 0.5]  => theta(0.5) = pi/4
        // theta(u) = pi/2 - pi*(1-u)^2 for u in [0.5, 1] => theta(1) = pi/2
        let euler_theta = |u: f64| -> f64 {
            if u <= 0.5 {
                std::f64::consts::PI * u * u
            } else {
                FRAC_PI_2 - std::f64::consts::PI * (1.0 - u) * (1.0 - u)
            }
        };
        let euler_kappa_unit = |u: f64| -> f64 {
            if u <= 0.5 {
                2.0 * std::f64::consts::PI * u
            } else {
                2.0 * std::f64::consts::PI * (1.0 - u)
            }
        };

        // Composite Simpson quadrature to find unscaled endpoint (x_end, y_end) (symmetric: x_end == y_end)
        let sub_steps = 200usize;
        let du = 1.0 / (n - 1) as f64;
        let mut raw_x = Vec::with_capacity(n);
        let mut raw_y = Vec::with_capacity(n);
        raw_x.push(0.0);
        raw_y.push(0.0);

        let mut cur_x = 0.0;
        let mut cur_y = 0.0;
        let sub = (sub_steps / (n - 1)).max(4);
        let sub_even = if sub % 2 == 1 { sub + 1 } else { sub };

        for i in 0..(n - 1) {
            let u0 = i as f64 * du;
            let h = du / sub_even as f64;
            let mut sx = 0.0;
            let mut sy = 0.0;
            for k in 0..=sub_even {
                let u = u0 + k as f64 * h;
                let th = euler_theta(u);
                let wt = if k == 0 || k == sub_even {
                    1.0
                } else if k % 2 == 1 {
                    4.0
                } else {
                    2.0
                };
                sx += wt * th.cos();
                sy += wt * th.sin();
            }
            cur_x += sx * (h / 3.0);
            cur_y += sy * (h / 3.0);
            raw_x.push(cur_x);
            raw_y.push(cur_y);
        }

        // Scale arc length S so endpoint_x == target_r (and by symmetry endpoint_y == target_r)
        let total_s = target_r / raw_x[n - 1].max(1e-12);
        let mut samples = Vec::with_capacity(n);
        for i in 0..n {
            let u = i as f64 * du;
            samples.push(WaveguidePathSample {
                x_um: raw_x[i] * total_s,
                y_um: raw_y[i] * total_s,
                tangent_angle_rad: euler_theta(u),
                curvature_inv_um: euler_kappa_unit(u) / total_s,
                arc_len_um: u * total_s,
            });
        }

        let max_k = std::f64::consts::PI / total_s;
        BendGeometrySummary {
            endpoint_x_um: raw_x[n - 1] * total_s,
            endpoint_y_um: raw_y[n - 1] * total_s,
            total_arc_length_um: total_s,
            max_curvature_inv_um: max_k,
            junction_curvature_jump_inv_um: 0.0, // C2 continuous!
            samples,
        }
    }
}
