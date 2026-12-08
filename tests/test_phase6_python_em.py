"""
Phase 6 Python Validation Suite:
Full-Wave EME Star Product, 2D FDTD Propagation, Maxwell Adjoint Inverse Design,
Displaced Loop Hafnian GBS, and chi(2) PPLN SPDC via Native C-ABI Bridge.

Validates Golden Benchmark Gates:
- BM-18: EME Adiabatic Taper Star Product & Unitarity
- BM-19: 2D FDTD Yee-Grid Propagation & DFT Flux
- BM-20: Adjoint EM 90-Degree Silicon Bend Inverse Design
- BM-21: Displaced Coherent Loop Hafnian & PPLN SPDC JSA
"""

import math
import os
import sys

sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "python")))

from diff_photonic.native import (
    PyEmeSolver,
    PyFdtdSolver,
    PyGaussianState,
    PyInverseDesigner,
    PySpdcSource,
)


def test_bm18_eme_taper_python():
    res = PyEmeSolver.solve_taper(
        wavelength_m=1.55e-6,
        total_length_m=15.0e-6,
        width_start_m=0.45e-6,
        width_end_m=1.10e-6,
        num_slices=10,
        num_modes=12,
    )
    print(f"\n[BM-18 Python EME] T00 = {res['fundamental_transmission']:.4f}, err = {res['unitarity_error']:.2e}")
    assert res["fundamental_transmission"] > 0.95
    assert res["unitarity_error"] < 1e-10


def test_bm19_fdtd_straight_python():
    res = PyFdtdSolver.solve_straight_waveguide(nx=64, ny=56, num_steps=320)
    print(f"\n[BM-19 Python FDTD] dt = {res['dt_s']:.3e}, flux = {res['guided_flux']:.3e}")
    assert res["dt_s"] > 0.0
    assert res["max_field_abs"] > 0.0
    assert res["guided_flux"] > 0.0


def test_bm20_adjoint_inverse_design_python():
    res = PyInverseDesigner.optimize_90deg_bend(
        wavelength_m=1.55e-6,
        max_iters=35,
        learning_rate=0.14,
    )
    print(
        f"\n[BM-20 Python Inverse Design] init_T = {res['initial_transmission']:.4f}, "
        f"final_T = {res['final_transmission']:.4f}, polys = {res['polygon_count']}"
    )
    assert res["final_transmission"] > 0.78
    assert res["final_objective"] > res["initial_objective"] * 1.5
    assert res["polygon_count"] > 0


def test_bm21_displaced_loop_hafnian_and_spdc_python():
    alpha = 0.70 + 0.40j
    state = PyGaussianState(num_modes=1)
    state.displace(0, alpha)

    mean_n = abs(alpha) ** 2
    for n in range(5):
        p_exact = math.exp(-mean_n) * (mean_n ** n) / math.factorial(n)
        p_lhaf = state.hafnian_probability([n])
        assert abs(p_lhaf - p_exact) < 1e-10

    spdc = PySpdcSource.compute_jsa(length_m=10e-3, pump_wavelength_m=775e-9, num_points=24)
    print(
        f"\n[BM-21 Python SPDC] QPM period = {spdc['poling_period_m']*1e6:.2f} um, "
        f"purity = {spdc['spectral_purity']:.4f}"
    )
    assert spdc["poling_period_m"] > 1e-6
    assert 0.0 < spdc["spectral_purity"] <= 1.0
    assert abs(float(spdc["jsi"].sum()) - 1.0) < 1e-6
