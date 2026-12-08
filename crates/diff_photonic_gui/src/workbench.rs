//! Photonic EDA Desktop Workbench State Machine & UI Manager.

use crate::color::Rgba;
use crate::framebuffer::PixelBuffer;
use crate::mode_view::ModeProfileRenderer;
use crate::plot_view::SpectralPlotRenderer;
use crate::quantum_view::HomPlotRenderer;
use diff_photonic_quantum::HongOuMandelEngine;
use diff_photonic_solvers::ModeSolver2D;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewTab {
    CircuitSpectrum,
    ModeProfile,
    QuantumHom,
}

/// Master Photonic EDA Interactive GUI Workbench.
pub struct PhotonicWorkbench {
    pub active_tab: ViewTab,
    pub width: usize,
    pub height: usize,
    pub status_text: String,
    pub phase_offset_rad: f64,
}

impl PhotonicWorkbench {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            active_tab: ViewTab::CircuitSpectrum,
            width,
            height,
            status_text: "READY - SIMULATION ENGINE IDLE".into(),
            phase_offset_rad: 0.0,
        }
    }

    pub fn set_tab(&mut self, tab: ViewTab) {
        self.active_tab = tab;
        self.status_text = match tab {
            ViewTab::CircuitSpectrum => "VIEW: CIRCUIT TRANSMISSION SPECTRUM".into(),
            ViewTab::ModeProfile => "VIEW: 2D WAVEGUIDE MODE PROFILE".into(),
            ViewTab::QuantumHom => "VIEW: QUANTUM HOM TWO-PHOTON INTERFERENCE".into(),
        };
    }

    /// Render master workbench frame into pixel buffer.
    pub fn render_frame(&self, buf: &mut PixelBuffer) {
        buf.clear(Rgba::PANEL_BG);

        // Top Navigation Bar
        let bar_h = 32;
        buf.draw_rect(0, 0, buf.width as i32, bar_h, Rgba::GRID_LINE, Some(Rgba::DARK_BG));

        let tab_w = 160;
        let tabs = [
            (ViewTab::CircuitSpectrum, "1: CIRCUIT SPECTRUM"),
            (ViewTab::ModeProfile, "2: 2D MODE SOLVER"),
            (ViewTab::QuantumHom, "3: QUANTUM HOM DIP"),
        ];

        for (i, &(tab, label)) in tabs.iter().enumerate() {
            let tx = 10 + i as i32 * (tab_w + 5);
            let is_active = self.active_tab == tab;
            let bg_col = if is_active { Rgba::SELECTED_BG } else { Rgba::ELEVATED_BG };
            let border_col = if is_active { Rgba::CYAN } else { Rgba::GRID_LINE };

            buf.draw_rect(tx, 4, tab_w, 24, border_col, Some(bg_col));
            buf.draw_text(tx + 12, 11, label, if is_active { Rgba::CYAN } else { Rgba::GRAY });
        }

        // Bottom Status Bar
        let status_y = buf.height as i32 - 22;
        buf.draw_rect(0, status_y, buf.width as i32, 22, Rgba::GRID_LINE, Some(Rgba::ELEVATED_BG));
        buf.draw_text(10, status_y + 6, &self.status_text, Rgba::GREEN);

        // Active Viewport in center
        let mut viewport = PixelBuffer::new(buf.width, buf.height - 56, Rgba::DARK_BG);

        match self.active_tab {
            ViewTab::CircuitSpectrum => {
                // Generate live thermo-optic MZI spectral sweep driven by phase_offset_rad
                let wavelengths: Vec<f64> = (0..60).map(|i| 1.53e-6 + i as f64 * (0.04e-6 / 59.0)).collect();
                let mut plot = SpectralPlotRenderer::new("MZI TRANSMISSION SPECTRUM (LIVE BRIDGE PHASE)", &wavelengths);

                let n_eff_0 = 2.445;
                let ng = 4.18;
                let delta_l = 50.0e-6;
                let lambda_0 = 1.55e-6;
                let bar_vals: Vec<f64> = wavelengths
                    .iter()
                    .map(|&w| {
                        let (t_bar, _) = diff_photonic_core::evaluate_2mode_mzi_transmission(
                            w,
                            self.phase_offset_rad,
                            delta_l,
                            n_eff_0,
                            ng,
                            lambda_0,
                        );
                        t_bar.max(1e-12).log10() * 10.0
                    })
                    .collect();
                let cross_vals: Vec<f64> = wavelengths
                    .iter()
                    .map(|&w| {
                        let (_, t_cross) = diff_photonic_core::evaluate_2mode_mzi_transmission(
                            w,
                            self.phase_offset_rad,
                            delta_l,
                            n_eff_0,
                            ng,
                            lambda_0,
                        );
                        t_cross.max(1e-12).log10() * 10.0
                    })
                    .collect();

                plot.add_curve("BAR (OUT0)", Rgba::CYAN, bar_vals);
                plot.add_curve("CROSS (OUT1)", Rgba::YELLOW, cross_vals);
                plot.render(&mut viewport);
            }
            ViewTab::ModeProfile => {
                let solver = ModeSolver2D::new(1.55e-6, 0.45e-6, 0.22e-6, 3.476, 1.444, 1.444);
                if let Ok(mode) = solver.solve_fundamental_te() {
                    let renderer = ModeProfileRenderer::new(mode, 0.450, 0.220, 1.450, 1.220);
                    renderer.render(&mut viewport);
                }
            }
            ViewTab::QuantumHom => {
                let mut u = diff_photonic_core::MatrixC64::zeros(2, 2);
                let sq2 = (0.5_f64).sqrt();
                u.set(0, 0, diff_photonic_core::Complex::new(sq2, 0.0));
                u.set(0, 1, diff_photonic_core::Complex::new(0.0, sq2));
                u.set(1, 0, diff_photonic_core::Complex::new(0.0, sq2));
                u.set(1, 1, diff_photonic_core::Complex::new(sq2, 0.0));

                let dip = HongOuMandelEngine::simulate_dip(&u, 1.0, 0.0, (-3.0, 3.0), 61);
                let renderer = HomPlotRenderer::new(dip);
                renderer.render(&mut viewport);
            }
        }

        // Blit viewport into master buffer
        for vy in 0..viewport.height {
            let dest_y = bar_h + vy as i32;
            if dest_y < status_y {
                for vx in 0..viewport.width {
                    if let Some(px) = viewport.get_pixel(vx as i32, vy as i32) {
                        buf.set_pixel(vx as i32, dest_y, px);
                    }
                }
            }
        }
    }
}
