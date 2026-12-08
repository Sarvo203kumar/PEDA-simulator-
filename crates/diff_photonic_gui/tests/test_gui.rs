//! Integration Tests for Photonic EDA Native GUI Workbench (Milestone 8).

use diff_photonic_gui::{
    FdtdTopologyRenderer, JsaPlotRenderer, PhotonicWorkbench, PixelBuffer, Rgba,
    SpectralPlotRenderer, ViewTab, WignerPlotRenderer,
};
use diff_photonic_quantum::{SfwmRingSource, WignerEvaluator};
use diff_photonic_solvers::TopologyOptimizationResult;

#[test]
fn test_pixel_buffer_and_bmp_export() {
    let mut buf = PixelBuffer::new(200, 150, Rgba::DARK_BG);
    buf.draw_line(0, 0, 199, 149, Rgba::CYAN);
    buf.draw_rect(20, 20, 60, 40, Rgba::WHITE, Some(Rgba::RED));
    buf.draw_text(30, 30, "TEST", Rgba::YELLOW);

    let bmp_bytes = buf.to_bmp_bytes();

    // Verify BMP magic header
    assert_eq!(&bmp_bytes[0..2], b"BM");

    // Verify file size in header matches buffer length
    let file_size = u32::from_le_bytes(bmp_bytes[2..6].try_into().unwrap()) as usize;
    assert_eq!(file_size, bmp_bytes.len());

    // Verify width & height in DIB header
    let width = i32::from_le_bytes(bmp_bytes[18..22].try_into().unwrap());
    let height = i32::from_le_bytes(bmp_bytes[22..26].try_into().unwrap());
    assert_eq!(width, 200);
    assert_eq!(height, 150);
}

#[test]
fn test_inferno_and_viridis_colormaps() {
    // Inferno: 0.0 is dark purple/black, 1.0 is bright yellow
    let c0 = Rgba::inferno(0.0);
    let c1 = Rgba::inferno(1.0);
    assert!(c0.r < 10 && c0.g < 10 && c0.b < 20); // very dark
    assert!(c1.r > 240 && c1.g > 240);            // bright yellow

    // Viridis: 0.0 is purple, 1.0 is yellow
    let v0 = Rgba::viridis(0.0);
    let v1 = Rgba::viridis(1.0);
    assert!(v0.b > 50 && v0.r < 80);
    assert!(v1.r > 200 && v1.g > 200);
}

#[test]
fn test_spectral_plot_renderer() {
    let mut buf = PixelBuffer::new(400, 300, Rgba::PANEL_BG);
    let wavelengths: Vec<f64> = (0..50).map(|i| 1.53e-6 + i as f64 * (0.04e-6 / 49.0)).collect();
    let mut plot = SpectralPlotRenderer::new("TEST SPECTRUM", &wavelengths);

    let vals1: Vec<f64> = (0..50).map(|i| -((i as f64 - 25.0) / 10.0).powi(2)).collect();
    plot.add_curve("PORT 1", Rgba::CYAN, vals1);

    plot.render(&mut buf);

    // Verify non-empty rendering by checking that some pixels differ from background
    let drawn_pixels = buf.pixels.iter().filter(|&&p| p != Rgba::PANEL_BG).count();
    assert!(drawn_pixels > 1000, "Expected plot to render visible pixels");
}

#[test]
fn test_workbench_navigation_and_tab_switching() {
    let mut wb = PhotonicWorkbench::new(600, 400);
    let mut buf = PixelBuffer::new(600, 400, Rgba::DARK_BG);

    // Tab 1: Circuit Spectrum
    wb.set_tab(ViewTab::CircuitSpectrum);
    wb.render_frame(&mut buf);
    let bmp1 = buf.to_bmp_bytes();
    assert!(!bmp1.is_empty());

    // Tab 2: Mode Profile
    wb.set_tab(ViewTab::ModeProfile);
    wb.render_frame(&mut buf);
    let bmp2 = buf.to_bmp_bytes();
    assert!(!bmp2.is_empty());

    // Tab 3: Quantum HOM
    wb.set_tab(ViewTab::QuantumHom);
    wb.render_frame(&mut buf);
    let bmp3 = buf.to_bmp_bytes();
    assert!(!bmp3.is_empty());
}

#[test]
fn test_phase5_jsa_and_wigner_gui_renderers() {
    let mut buf = PixelBuffer::new(500, 350, Rgba::DARK_BG);

    // 1. JSA Plot Renderer
    let ring = SfwmRingSource::new(10.0e-6, 1550e-9).with_q_factor(20_000.0);
    let jsa = ring.compute_jsa(20, 3.0);
    let jsa_renderer = JsaPlotRenderer::new(jsa);
    jsa_renderer.render(&mut buf);
    let drawn1 = buf.pixels.iter().filter(|&&p| p != Rgba::DARK_BG).count();
    assert!(drawn1 > 2000, "JSA plot must draw visible pixels");
    let bmp_jsa = buf.to_bmp_bytes();
    assert_eq!(&bmp_jsa[0..2], b"BM");

    // 2. Wigner Plot Renderer
    buf.clear(Rgba::DARK_BG);
    let grid = WignerEvaluator::evaluate_fock_state(1, -3.0, 3.0, -3.0, 3.0, 25);
    let wigner_renderer = WignerPlotRenderer::new(grid);
    wigner_renderer.render(&mut buf);
    let drawn2 = buf.pixels.iter().filter(|&&p| p != Rgba::DARK_BG).count();
    assert!(drawn2 > 2000, "Wigner plot must draw visible pixels");
    let bmp_wigner = buf.to_bmp_bytes();
    assert_eq!(&bmp_wigner[0..2], b"BM");
}

#[test]
fn test_phase6_fdtd_topology_gui_renderer() {
    let mut buf = PixelBuffer::new(500, 350, Rgba::DARK_BG);
    let nx = 32;
    let ny = 32;
    let mut eps_r = vec![1.444 * 1.444; nx * ny];
    for i in 0..20 {
        for j in 12..20 {
            eps_r[i * ny + j] = 2.8 * 2.8;
        }
    }
    let topo = TopologyOptimizationResult {
        iterations_run: 10,
        initial_objective: 0.05,
        final_objective: 0.85,
        initial_transmission: 0.14,
        final_transmission: 0.86,
        binary_fraction: 0.96,
        objective_history: vec![0.05, 0.85],
        final_rho_projected: vec![],
        final_eps_r: eps_r,
        polygons_um: vec![vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]],
    };
    let renderer = FdtdTopologyRenderer::from_topology_result(nx, ny, &topo);
    renderer.render(&mut buf);
    let drawn = buf.pixels.iter().filter(|&&p| p != Rgba::DARK_BG).count();
    assert!(drawn > 2000, "Topology plot must draw visible pixels");
    let bmp = buf.to_bmp_bytes();
    assert_eq!(&bmp[0..2], b"BM");
}
