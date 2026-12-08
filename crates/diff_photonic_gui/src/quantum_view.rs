//! Hong-Ou-Mandel Quantum Dip Visualizer.
//!
//! Renders two-photon interference coincidence curves with visibility badges and zero-delay markers.

use crate::color::Rgba;
use crate::framebuffer::PixelBuffer;
use diff_photonic_quantum::{HomResult, JointSpectralAmplitude, WignerGrid2D};

/// Renderer for Hong-Ou-Mandel coincidence dips.
pub struct HomPlotRenderer {
    pub result: HomResult,
}

impl HomPlotRenderer {
    pub fn new(result: HomResult) -> Self {
        Self { result }
    }

    pub fn render(&self, buf: &mut PixelBuffer) {
        let pad_left = 60;
        let pad_right = 160;
        let pad_top = 40;
        let pad_bottom = 45;

        let plot_w = buf.width as i32 - pad_left - pad_right;
        let plot_h = buf.height as i32 - pad_top - pad_bottom;

        if plot_w <= 10 || plot_h <= 10 || self.result.delays_ps.is_empty() {
            return;
        }

        // Title
        buf.draw_text(
            pad_left,
            15,
            "HONG-OU-MANDEL (HOM) TWO-PHOTON COINCIDENCE DIP",
            Rgba::WHITE,
        );

        // Plot Box
        buf.draw_rect(
            pad_left,
            pad_top,
            plot_w,
            plot_h,
            Rgba::GRID_LINE,
            Some(Rgba::DARK_BG),
        );

        let t_min = self.result.delays_ps.first().copied().unwrap_or(-3.0);
        let t_max = self.result.delays_ps.last().copied().unwrap_or(3.0);
        let t_span = (t_max - t_min).max(1e-6);

        let y_max = 0.55; // maximum coincidence for 50:50 beam splitter is 0.50
        let y_min = 0.00;

        // Draw Center Zero-Delay Dashed Line
        let x_zero = pad_left + ((-t_min) / t_span * plot_w as f64).round() as i32;
        buf.draw_line(x_zero, pad_top, x_zero, pad_top + plot_h, Rgba::new(80, 80, 110, 255));

        // Draw Dip Curve
        let mut prev_pt: Option<(i32, i32)> = None;
        let n = self.result.delays_ps.len();
        for i in 0..n {
            let t = self.result.delays_ps[i];
            let p = self.result.coincidence_curve[i];

            let px = pad_left + ((t - t_min) / t_span * plot_w as f64).round() as i32;
            let py = pad_top + ((y_max - p) / (y_max - y_min) * plot_h as f64).round() as i32;

            if let Some((x0, y0)) = prev_pt {
                buf.draw_line(x0, y0, px, py, Rgba::CYAN);
            }
            prev_pt = Some((px, py));
        }

        // Axis ticks & labels
        buf.draw_text(pad_left + plot_w / 2 - 30, pad_top + plot_h + 20, "DELAY (PS)", Rgba::WHITE);
        buf.draw_text(5, pad_top - 18, "COINCIDENCE P", Rgba::WHITE);

        // Metrics Panel on Right
        let panel_x = pad_left + plot_w + 20;
        let mut text_y = pad_top + 10;

        buf.draw_text(panel_x, text_y, "QUANTUM METRICS", Rgba::YELLOW);
        text_y += 24;

        let vis_str = format!("V_HOM = {:.2}%", self.result.visibility * 100.0);
        buf.draw_text(panel_x, text_y, &vis_str, Rgba::GREEN);
        text_y += 20;

        let p_zero_str = format!("P(0)  = {:.4e}", self.result.p_coinc_zero_delay);
        buf.draw_text(panel_x, text_y, &p_zero_str, Rgba::WHITE);
        text_y += 20;

        let p_inf_str = format!("P(INF)= {:.4}", self.result.p_coinc_infinite_delay);
        buf.draw_text(panel_x, text_y, &p_inf_str, Rgba::WHITE);
        text_y += 20;

        let status_str = if self.result.visibility > 0.999 {
            "PERFECT BUNCHING"
        } else {
            "PARTIAL COHERENCE"
        };
        buf.draw_text(panel_x, text_y, status_str, Rgba::CYAN);
    }
}

/// Renderer for 2D Joint Spectral Intensity (JSI) Heatmap from Nonlinear Photon Pair Sources.
pub struct JsaPlotRenderer {
    pub jsa: JointSpectralAmplitude,
}

impl JsaPlotRenderer {
    pub fn new(jsa: JointSpectralAmplitude) -> Self {
        Self { jsa }
    }

    pub fn render(&self, buf: &mut PixelBuffer) {
        let pad_left = 60;
        let pad_right = 160;
        let pad_top = 40;
        let pad_bottom = 45;

        let plot_w = buf.width as i32 - pad_left - pad_right;
        let plot_h = buf.height as i32 - pad_top - pad_bottom;

        if plot_w <= 10 || plot_h <= 10 || self.jsa.omega_s.is_empty() {
            return;
        }

        buf.draw_text(
            pad_left,
            15,
            "JOINT SPECTRAL INTENSITY |F(WS, WI)|^2",
            Rgba::WHITE,
        );

        let jsi = self.jsa.joint_spectral_intensity();
        let n_s = self.jsa.omega_s.len();
        let n_i = self.jsa.omega_i.len();

        let mut max_jsi = 0.0;
        for row in &jsi {
            for &val in row {
                if val > max_jsi {
                    max_jsi = val;
                }
            }
        }
        let max_jsi = max_jsi.max(1e-12);

        // Render 2D Heatmap Grid
        for py in 0..plot_h {
            let frac_y = (plot_h - 1 - py) as f64 / plot_h as f64;
            let s_idx = (frac_y * (n_s - 1) as f64).round() as usize;

            for px in 0..plot_w {
                let frac_x = px as f64 / plot_w as f64;
                let i_idx = (frac_x * (n_i - 1) as f64).round() as usize;

                let val = jsi[s_idx.min(n_s - 1)][i_idx.min(n_i - 1)];
                let norm = (val / max_jsi).clamp(0.0, 1.0);
                let col = Rgba::inferno(norm);

                buf.set_pixel(pad_left + px, pad_top + py, col);
            }
        }

        buf.draw_rect(pad_left, pad_top, plot_w, plot_h, Rgba::GRID_LINE, None);

        // Labels
        buf.draw_text(pad_left + plot_w / 2 - 40, pad_top + plot_h + 20, "IDLER FREQUENCY", Rgba::WHITE);
        buf.draw_text(5, pad_top - 18, "SIGNAL FREQ", Rgba::WHITE);

        // Metrics Panel
        let panel_x = pad_left + plot_w + 20;
        let mut text_y = pad_top + 10;
        buf.draw_text(panel_x, text_y, "SPECTRAL PURITY", Rgba::YELLOW);
        text_y += 24;

        let p_str = format!("PURITY P = {:.4}", self.jsa.spectral_purity);
        buf.draw_text(panel_x, text_y, &p_str, Rgba::GREEN);
        text_y += 20;

        let k_str = format!("SCHMIDT K= {:.3}", self.jsa.schmidt_number_k);
        buf.draw_text(panel_x, text_y, &k_str, Rgba::WHITE);
        text_y += 20;

        let status = if self.jsa.spectral_purity > 0.90 {
            "UNENTANGLED / PURE"
        } else {
            "FREQ ENTANGLED"
        };
        buf.draw_text(panel_x, text_y, status, Rgba::CYAN);
    }
}

/// Renderer for 2D Wigner Quasi-Probability Distribution.
pub struct WignerPlotRenderer {
    pub grid: WignerGrid2D,
}

impl WignerPlotRenderer {
    pub fn new(grid: WignerGrid2D) -> Self {
        Self { grid }
    }

    pub fn render(&self, buf: &mut PixelBuffer) {
        let pad_left = 60;
        let pad_right = 160;
        let pad_top = 40;
        let pad_bottom = 45;

        let plot_w = buf.width as i32 - pad_left - pad_right;
        let plot_h = buf.height as i32 - pad_top - pad_bottom;

        if plot_w <= 10 || plot_h <= 10 || self.grid.x.is_empty() {
            return;
        }

        buf.draw_text(
            pad_left,
            15,
            "WIGNER QUASI-PROBABILITY PHASE SPACE W(X, P)",
            Rgba::WHITE,
        );

        let n_x = self.grid.x.len();
        let n_p = self.grid.p.len();
        let abs_max = self.grid.max_value.abs().max(self.grid.min_value.abs()).max(1e-6);

        // Render Coolwarm 2D Grid
        for py in 0..plot_h {
            let frac_y = (plot_h - 1 - py) as f64 / plot_h as f64;
            let p_idx = (frac_y * (n_p - 1) as f64).round() as usize;

            for px in 0..plot_w {
                let frac_x = px as f64 / plot_w as f64;
                let x_idx = (frac_x * (n_x - 1) as f64).round() as usize;

                let val = self.grid.values[x_idx.min(n_x - 1)][p_idx.min(n_p - 1)];
                // Normalized to [0.0, 1.0] with 0.5 as zero
                let norm = (0.5 + 0.5 * (val / abs_max)).clamp(0.0, 1.0);
                let col = Rgba::coolwarm(norm);

                buf.set_pixel(pad_left + px, pad_top + py, col);
            }
        }

        buf.draw_rect(pad_left, pad_top, plot_w, plot_h, Rgba::GRID_LINE, None);

        // Crosshairs at (0, 0)
        let mid_x = pad_left + plot_w / 2;
        let mid_y = pad_top + plot_h / 2;
        buf.draw_line(mid_x, pad_top, mid_x, pad_top + plot_h, Rgba::new(70, 75, 90, 255));
        buf.draw_line(pad_left, mid_y, pad_left + plot_w, mid_y, Rgba::new(70, 75, 90, 255));

        buf.draw_text(pad_left + plot_w / 2 - 30, pad_top + plot_h + 20, "X QUADRATURE", Rgba::WHITE);
        buf.draw_text(5, pad_top - 18, "P QUADRATURE", Rgba::WHITE);

        // Metrics Panel
        let panel_x = pad_left + plot_w + 20;
        let mut text_y = pad_top + 10;
        buf.draw_text(panel_x, text_y, "NON-GAUSSIANITY", Rgba::YELLOW);
        text_y += 24;

        let delta_str = format!("NEG VOL  = {:.4}", self.grid.negativity_volume);
        let delta_col = if self.grid.negativity_volume > 0.001 { Rgba::GREEN } else { Rgba::GRAY };
        buf.draw_text(panel_x, text_y, &delta_str, delta_col);
        text_y += 20;

        let min_str = format!("W_MIN    = {:.4}", self.grid.min_value);
        buf.draw_text(panel_x, text_y, &min_str, Rgba::WHITE);
        text_y += 20;

        let status = if self.grid.negativity_volume > 0.001 {
            "NON-GAUSSIAN"
        } else {
            "GAUSSIAN CLASS"
        };
        buf.draw_text(panel_x, text_y, status, Rgba::CYAN);
    }
}
