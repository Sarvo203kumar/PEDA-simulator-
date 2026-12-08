//! 2D Optical Waveguide Mode Heatmap Visualizer.
//!
//! Renders false-color field intensity maps $|E_x(x,y)|^2$ with waveguide core boundary overlay
//! and modal metrics (effective index n_eff, confinement factor Gamma, group index n_g).

use crate::color::Rgba;
use crate::framebuffer::PixelBuffer;
use diff_photonic_solvers::{Mode2D, TopologyOptimizationResult};

/// Renderer for 2D optical mode field profiles.
pub struct ModeProfileRenderer {
    pub mode: Mode2D,
    pub core_width_um: f64,
    pub core_height_um: f64,
    pub domain_width_um: f64,
    pub domain_height_um: f64,
}

impl ModeProfileRenderer {
    pub fn new(
        mode: Mode2D,
        core_width_um: f64,
        core_height_um: f64,
        domain_width_um: f64,
        domain_height_um: f64,
    ) -> Self {
        Self {
            mode,
            core_width_um,
            core_height_um,
            domain_width_um,
            domain_height_um,
        }
    }

    /// Render mode profile into target pixel buffer.
    pub fn render(&self, buf: &mut PixelBuffer) {
        let pad_left = 30;
        let pad_top = 40;
        let view_w = (buf.width as i32 - 200).max(100);
        let view_h = (buf.height as i32 - 60).max(100);

        // Title
        buf.draw_text(
            pad_left,
            15,
            "2D SEMI-VECTORIAL QUASI-TE MODE PROFILE |E_X|^2",
            Rgba::WHITE,
        );

        // Find max field intensity for normalization
        let max_intensity = self
            .mode
            .field
            .iter()
            .map(|&f| f * f)
            .fold(0.0_f64, f64::max)
            .max(1e-15);

        let nx = self.mode.nx;
        let ny = self.mode.ny;

        // Render False-Color Heatmap using Inferno Colormap
        for vy in 0..view_h {
            let gy = ((vy as f64 / view_h as f64) * (ny - 1) as f64).round() as usize;
            let py = pad_top + vy;

            for vx in 0..view_w {
                let gx = ((vx as f64 / view_w as f64) * (nx - 1) as f64).round() as usize;
                let px = pad_left + vx;

                let f = self.mode.field[gy * nx + gx];
                let norm_val = (f * f) / max_intensity;
                let color = Rgba::inferno(norm_val);
                buf.set_pixel(px, py, color);
            }
        }

        // Draw Waveguide Core Boundary Box in Cyan
        let cx = pad_left + view_w / 2;
        let cy = pad_top + view_h / 2;
        let core_w_px = ((self.core_width_um / self.domain_width_um) * view_w as f64).round() as i32;
        let core_h_px = ((self.core_height_um / self.domain_height_um) * view_h as f64).round() as i32;

        let core_x0 = cx - core_w_px / 2;
        let core_y0 = cy - core_h_px / 2;
        buf.draw_rect(core_x0, core_y0, core_w_px, core_h_px, Rgba::CYAN, None);

        // Outer boundary frame
        buf.draw_rect(pad_left, pad_top, view_w, view_h, Rgba::WHITE, None);

        // Draw Metrics Side Panel on Right
        let panel_x = pad_left + view_w + 20;
        let mut text_y = pad_top + 10;

        buf.draw_text(panel_x, text_y, "MODAL METRICS", Rgba::YELLOW);
        text_y += 24;

        let neff_str = format!("N_EFF = {:.4}", self.mode.effective_index);
        buf.draw_text(panel_x, text_y, &neff_str, Rgba::WHITE);
        text_y += 18;

        let gamma_str = format!("GAMMA = {:.1}%", self.mode.confinement_factor * 100.0);
        buf.draw_text(panel_x, text_y, &gamma_str, Rgba::WHITE);
        text_y += 18;

        let ng_str = format!("N_G   = {:.2}", self.mode.group_index);
        buf.draw_text(panel_x, text_y, &ng_str, Rgba::WHITE);
        text_y += 18;

        let wl_str = format!("WL    = {:.0} NM", self.mode.wavelength_m * 1e9);
        buf.draw_text(panel_x, text_y, &wl_str, Rgba::WHITE);
        text_y += 30;

        // Draw Inferno Colorbar
        buf.draw_text(panel_x, text_y, "INTENSITY", Rgba::GRAY);
        text_y += 14;
        let bar_h = 100;
        let bar_w = 20;
        for by in 0..bar_h {
            let frac = 1.0 - (by as f64 / bar_h as f64);
            let col = Rgba::inferno(frac);
            for bx in 0..bar_w {
                buf.set_pixel(panel_x + bx, text_y + by, col);
            }
        }
        buf.draw_rect(panel_x, text_y, bar_w, bar_h, Rgba::WHITE, None);
        buf.draw_text(panel_x + bar_w + 6, text_y, "1.0 MAX", Rgba::GRAY);
        buf.draw_text(panel_x + bar_w + 6, text_y + bar_h - 7, "0.0 MIN", Rgba::GRAY);
    }
}

/// Renderer for 2D FDTD permittivity topologies and inverse-designed silicon cores.
pub struct FdtdTopologyRenderer {
    pub nx: usize,
    pub ny: usize,
    pub eps_r: Vec<f64>,
    pub initial_transmission: f64,
    pub final_transmission: f64,
    pub binary_fraction: f64,
    pub polygon_count: usize,
}

impl FdtdTopologyRenderer {
    pub fn from_topology_result(nx: usize, ny: usize, res: &TopologyOptimizationResult) -> Self {
        Self {
            nx,
            ny,
            eps_r: res.final_eps_r.clone(),
            initial_transmission: res.initial_transmission,
            final_transmission: res.final_transmission,
            binary_fraction: res.binary_fraction,
            polygon_count: res.polygons_um.len(),
        }
    }

    pub fn render(&self, buf: &mut PixelBuffer) {
        let pad_left = 30;
        let pad_top = 40;
        let view_w = (buf.width as i32 - 200).max(80);
        let view_h = (buf.height as i32 - 60).max(80);

        buf.draw_text(
            pad_left,
            15,
            "ADJOINT EM INVERSE DESIGN DIELECTRIC TOPOLOGY EPS(X, Y)",
            Rgba::WHITE,
        );

        let min_eps = self.eps_r.iter().copied().fold(f64::INFINITY, f64::min);
        let max_eps = self.eps_r.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let span = (max_eps - min_eps).max(1e-6);

        for vy in 0..view_h {
            let gy = (((view_h - 1 - vy) as f64 / view_h as f64) * (self.ny - 1) as f64).round() as usize;
            let py = pad_top + vy;
            for vx in 0..view_w {
                let gx = ((vx as f64 / view_w as f64) * (self.nx - 1) as f64).round() as usize;
                let px = pad_left + vx;
                let norm = ((self.eps_r[gx * self.ny + gy] - min_eps) / span).clamp(0.0, 1.0);
                buf.set_pixel(px, py, Rgba::viridis(norm));
            }
        }

        buf.draw_rect(pad_left, pad_top, view_w, view_h, Rgba::WHITE, None);

        let panel_x = pad_left + view_w + 20;
        let mut text_y = pad_top + 10;
        buf.draw_text(panel_x, text_y, "INVERSE DESIGN", Rgba::YELLOW);
        text_y += 24;
        buf.draw_text(panel_x, text_y, &format!("T_INIT = {:.1}%", self.initial_transmission * 100.0), Rgba::GRAY);
        text_y += 18;
        buf.draw_text(panel_x, text_y, &format!("T_OPT  = {:.1}%", self.final_transmission * 100.0), Rgba::GREEN);
        text_y += 18;
        buf.draw_text(panel_x, text_y, &format!("BINARY = {:.1}%", self.binary_fraction * 100.0), Rgba::WHITE);
        text_y += 18;
        buf.draw_text(panel_x, text_y, &format!("POLYS  = {}", self.polygon_count), Rgba::CYAN);
    }
}
