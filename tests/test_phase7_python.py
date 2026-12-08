"""
Phase 7 Python Validation Suite:
Broadband Fabrication-Robust 1x2 Inverse Design, Conformal Euler Bend EME,
Lossy Heralded TMSV Non-Gaussian Wigner Function, and chi(3) Kerr Cavity Bistability
via Native Rust C-ABI Bridge.

Validates Golden Benchmark Gates:
- BM-22: Multi-Wavelength Lithography-Robust 1x2 Splitter Adjoint Inverse Design
- BM-23: Clothoid Euler vs Circular Bend Conformal EME Loss Comparison
- BM-24: Lossy PNRD-Heralded TMSV Wigner Negativity & 50% Efficiency Threshold
- BM-25: Kerr chi(3) Cavity SVEA Optical Bistability Hysteresis Loop
"""

import math
import os
import sys

sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "python")))

from diff_photonic.native import (
    PyBendAnalyzer,
    PyInverseDesigner,
    PyKerrCavity,
    PyWigner,
)


def test_bm22_robust_multiwavelength_1x2_splitter_python():
    res = PyInverseDesigner.optimize_robust_1x2_splitter(
        wavelength_m=1.55e-6,
        extra_wavelengths_m=[1.53e-6, 1.57e-6],
        max_iters=22,
        learning_rate=0.14,
    )
    print(
        f"\n[BM-22 Python Robust Splitter] nom={res['nominal_total_transmission']:.4f}, "
        f"ero={res['eroded_total_transmission']:.4f}, dil={res['dilated_total_transmission']:.4f}, "
        f"worst={res['worst_corner_transmission']:.4f}, imbal={res['channel_imbalance_pct']:.4f}%, "
        f"polys={res['polygon_count']}"
    )
    assert res["worst_corner_transmission"] > 0.72
    assert res["channel_imbalance_pct"] < 3.0
    assert res["polygon_count"] > 0


def test_bm23_conformal_euler_bend_python():
    res = PyBendAnalyzer.compare_circular_vs_euler(
        wavelength_m=1.55e-6,
        eff_radius_um=2.2,
        core_width_m=0.45e-6,
        n_core=2.80,
        n_clad=1.444,
        num_bend_slices=24,
        num_modes=10,
    )
    print(
        f"\n[BM-23 Python Bend EME] circ_T={res['circular_transmission']:.4f} "
        f"({res['circular_loss_db']:.3f} dB), euler_T={res['euler_transmission']:.4f} "
        f"({res['euler_loss_db']:.3f} dB)"
    )
    assert res["euler_transmission"] > res["circular_transmission"]
    assert res["euler_loss_db"] < res["circular_loss_db"]


def test_bm24_lossy_heralded_tmsv_wigner_python():
    res_pure = PyWigner.heralded_tmsv(r_squeeze=0.15, eta_signal=0.99, eta_idler=0.99, herald_photons=1)
    res_high = PyWigner.heralded_tmsv(r_squeeze=0.25, eta_signal=0.85, eta_idler=0.85, herald_photons=1)
    res_low = PyWigner.heralded_tmsv(r_squeeze=0.25, eta_signal=0.45, eta_idler=0.85, herald_photons=1)

    inv_pi = -1.0 / math.pi
    print(
        f"\n[BM-24 Python Heralded Wigner] pure W(0)={res_pure['origin_value']:.4f} "
        f"(-1/pi={inv_pi:.4f}), high W(0)={res_high['origin_value']:.4f} "
        f"(neg={res_high['negativity_volume']:.4f}), low W(0)={res_low['origin_value']:.4f}"
    )
    assert abs(res_pure["origin_value"] - inv_pi) < 0.05
    assert res_high["origin_value"] < -0.15 and res_high["negativity_volume"] > 0.05
    assert res_low["origin_value"] > 0.0 and res_low["negativity_volume"] == 0.0


def test_bm25_kerr_cavity_bistability_python():
    res = PyKerrCavity.evaluate_bistability(
        gamma_tot=1.0,
        gamma_in=0.5,
        detuning=2.5,
        g_kerr=1.0,
        p_min=0.0,
        p_max=7.0,
        num_steps_per_direction=41,
        dt=0.05,
        settle_steps=2000,
    )
    print(
        f"\n[BM-25 Python Kerr Bistability] lower_mid={res['lower_branch_energy_at_mid']:.4f}, "
        f"upper_mid={res['upper_branch_energy_at_mid']:.4f}, "
        f"max_steady_res={res['max_steady_residual']:.3e}"
    )
    assert res["upper_branch_energy_at_mid"] > res["lower_branch_energy_at_mid"] + 0.5
    assert res["max_steady_residual"] < 5e-4
