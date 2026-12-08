//! Spectral Bode Plot Renderer (Transmission vs Wavelength).
//!
//! Visualizes optical circuit transmission spectra in linear or logarithmic (dB) scale
//! with automated axis scaling, grid ticks, multi-curve legends, and resonance annotations.

use crate::color::Rgba;
use crate::framebuffer::PixelBuffer;

/// Spectral Curve Data for plotting.
#[derive(Clone, Debug)]
pub struct SpectralCurve {
    pub label: String,
    pub color: Rgba,
    pub values: Vec<f64>, // e.g. Transmission power |S_ij|^2 or loss in dB
}

/// Renderer for high-precision optical spectra plots.
pub struct SpectralPlotRenderer {
    pub title: String,
    pub x_label: String,
    pub y_label: String,
    pub wavelengths_um: Vec<f64>,
    pub curves: Vec<SpectralCurve>,
    pub y_min: Option<f64>,
    pub y_max: Option<f64>,
}

impl SpectralPlotRenderer {
    pub fn new(title: impl Into<String>, wavelengths_m: &[f64]) -> Self {
        let wl_um: Vec<f64> = wavelengths_m.iter().map(|&w| w * 1e6).collect();
        Self {
            title: title.into(),
            x_label: "WAVELENGTH (UM)".into(),
            y_label: "TRANSMISSION (DB)".into(),
            wavelengths_um: wl_um,
            curves: Vec::new(),
            y_min: None,
            y_max: None,
        }
    }

    pub fn add_curve(&mut self, label: impl Into<String>, color: Rgba, values: Vec<f64>) {
        self.curves.push(SpectralCurve {
            label: label.into(),
            color,
            values,
        });
    }

    /// Render plot into target pixel buffer.
    pub fn render(&self, buf: &mut PixelBuffer) {
        let pad_left = 65;
        let pad_right = 30;
        let pad_top = 40;
        let pad_bottom = 45;

        let plot_w = buf.width as i32 - pad_left - pad_right;
        let plot_h = buf.height as i32 - pad_top - pad_bottom;

        if plot_w <= 10 || plot_h <= 10 || self.wavelengths_um.is_empty() {
            return;
        }

        // Draw title
        buf.draw_text(pad_left, 15, &self.title, Rgba::WHITE);

        // Background of plot area
        buf.draw_rect(
            pad_left,
            pad_top,
            plot_w,
            plot_h,
            Rgba::GRID_LINE,
            Some(Rgba::DARK_BG),
        );

        // Determine X & Y bounds
        let x_min = self.wavelengths_um.first().copied().unwrap_or(1.50);
        let x_max = self.wavelengths_um.last().copied().unwrap_or(1.60);
        let x_span = (x_max - x_min).max(1e-9);

        let mut computed_y_min = self.y_min.unwrap_or(f64::INFINITY);
        let mut computed_y_max = self.y_max.unwrap_or(f64::NEG_INFINITY);

        if self.y_min.is_none() || self.y_max.is_none() {
            for c in &self.curves {
                for &v in &c.values {
                    if v.is_finite() {
                        computed_y_min = computed_y_min.min(v);
                        computed_y_max = computed_y_max.max(v);
                    }
                }
            }
            if !computed_y_min.is_finite() {
                computed_y_min = -30.0;
            }
            if !computed_y_max.is_finite() {
                computed_y_max = 0.0;
            }
            if (computed_y_max - computed_y_min).abs() < 1e-6 {
                computed_y_max += 1.0;
                computed_y_min -= 1.0;
            }
        }

        let y_span = (computed_y_max - computed_y_min).max(1e-9);

        // Draw Grid Lines (5 horizontal, 5 vertical)
        let num_ticks = 5;
        for i in 0..=num_ticks {
            let frac = i as f64 / num_ticks as f64;

            // Horizontal grid
            let y_pos = pad_top + (plot_h as f64 * (1.0 - frac)) as i32;
            buf.draw_line(pad_left, y_pos, pad_left + plot_w, y_pos, Rgba::GRID_LINE);
            let y_val = computed_y_min + frac * y_span;
            let tick_label = format!("{:.1}", y_val);
            buf.draw_text(pad_left - 45, y_pos - 3, &tick_label, Rgba::GRAY);

            // Vertical grid
            let x_pos = pad_left + (plot_w as f64 * frac) as i32;
            buf.draw_line(x_pos, pad_top, x_pos, pad_top + plot_h, Rgba::GRID_LINE);
            let x_val = x_min + frac * x_span;
            let tick_label = format!("{:.3}", x_val);
            buf.draw_text(x_pos - 15, pad_top + plot_h + 8, &tick_label, Rgba::GRAY);
        }

        // Axis labels
        buf.draw_text(pad_left + plot_w / 2 - 40, pad_top + plot_h + 25, &self.x_label, Rgba::WHITE);
        buf.draw_text(5, pad_top - 18, &self.y_label, Rgba::WHITE);

        // Plot curves
        for curve in &self.curves {
            let n_pts = self.wavelengths_um.len().min(curve.values.len());
            let mut prev_pt: Option<(i32, i32)> = None;

            for i in 0..n_pts {
                let x_val = self.wavelengths_um[i];
                let y_val = curve.values[i];
                if !y_val.is_finite() {
                    prev_pt = None;
                    continue;
                }

                let px = pad_left + ((x_val - x_min) / x_span * plot_w as f64).round() as i32;
                let py = pad_top
                    + ((computed_y_max - y_val) / y_span * plot_h as f64)
                        .clamp(0.0, plot_h as f64)
                        .round() as i32;

                if let Some((x0, y0)) = prev_pt {
                    buf.draw_line(x0, y0, px, py, curve.color);
                }
                prev_pt = Some((px, py));
            }
        }

        // Draw Legend in top-right corner of plot
        let mut legend_y = pad_top + 10;
        let legend_x = pad_left + plot_w - 120;
        for curve in &self.curves {
            buf.draw_rect(legend_x, legend_y, 10, 10, curve.color, Some(curve.color));
            buf.draw_text(legend_x + 15, legend_y + 1, &curve.label, Rgba::WHITE);
            legend_y += 16;
        }
    }
}
