//! Phase 7 Solver Verification Suite:
//! - BM-22: Multi-Wavelength Lithography-Robust 1x2 Photonic Splitter Adjoint Inverse Design

use diff_photonic_solvers::{AdjointTopologyOptimizer, DesignRegionBox, TopologyOptimizerConfig};

/// Golden Benchmark BM-22: Broadband C-Band Fabrication-Robust 1x2 Symmetric Y-Splitter
#[test]
fn test_bm22_robust_multiwavelength_1x2_splitter() {
    let cfg = TopologyOptimizerConfig {
        nx: 72,
        ny: 72,
        dx_m: 0.040e-6, // 40 nm grid
        pml_cells: 16,
        num_steps: 440,
        wavelength_m: 1.55e-6,
        n_core: 2.80,
        n_clad: 1.444,
        design_box: DesignRegionBox {
            x_start: 24,
            x_end: 46,
            y_start: 20,
            y_end: 52,
        },
        filter_radius_cells: 1.8,
        beta_start: 1.0,
        beta_end: 8.0,
        max_iters: 22,
        learning_rate: 0.14,
    };

    let extra_wls = vec![1.53e-6, 1.57e-6];
    let res = AdjointTopologyOptimizer::optimize_robust_1x2_splitter(&cfg, &extra_wls).unwrap();

    println!(
        "BM-22 Robust Splitter: nom={:.4}, ero={:.4}, dil={:.4}, worst={:.4}, imbal={:.4}%, bin={:.1}%, polys={}",
        res.nominal_total_transmission,
        res.eroded_total_transmission,
        res.dilated_total_transmission,
        res.worst_corner_transmission,
        res.channel_imbalance_pct,
        res.binary_fraction * 100.0,
        res.polygons_um.len()
    );

    assert!(
        res.nominal_total_transmission > 0.78,
        "Nominal broadband splitter transmission must exceed 78%, got {:.4}",
        res.nominal_total_transmission
    );
    assert!(
        res.worst_corner_transmission > 0.72,
        "Worst-case litho corner (eroded/dilated) transmission must exceed 72%, got {:.4}",
        res.worst_corner_transmission
    );
    assert!(
        res.channel_imbalance_pct < 3.0,
        "50:50 splitter channel imbalance must be < 3%, got {:.4}%",
        res.channel_imbalance_pct
    );
    assert!(!res.polygons_um.is_empty());
}

#[test]
fn test_bm23_conformal_circular_vs_euler_bend_eme() {
    use diff_photonic_solvers::EmeSolver;

    let solver = EmeSolver::new(1.55e-6, 3.0e-6, 56, 10);
    let cmp = solver
        .compare_circular_vs_euler_bend(2.2, 0.45e-6, 2.80, 1.444, 24)
        .expect("BM-23 conformal EME bend comparison failed");

    println!(
        "BM-23 Bend EME (R=2.2um): circ_T={:.4} (loss={:.3} dB, xt={:.4}), euler_T={:.4} (loss={:.3} dB, xt={:.4})",
        cmp.circular_transmission,
        cmp.circular_loss_db,
        cmp.circular_higher_order_crosstalk,
        cmp.euler_transmission,
        cmp.euler_loss_db,
        cmp.euler_higher_order_crosstalk
    );

    assert!(
        cmp.euler_transmission > cmp.circular_transmission,
        "Euler bend must preserve higher fundamental transmission than abrupt circular bend"
    );
    assert!(
        cmp.euler_loss_db < cmp.circular_loss_db,
        "Euler bend must yield lower insertion loss than circular bend"
    );
}
