"""
Unit Tests and Benchmark BM-1 for 2D Finite-Difference Mode Solver (Milestone 3).
Verifies effective index n_eff, group index n_g, and core confinement factor against published silicon waveguide literature.
"""

import pytest
import numpy as np
from diff_photonic_eda.solvers import solve_waveguide_mode_2d, compute_group_index


def test_bm1_silicon_strip_waveguide_fundamental_mode():
    """
    BM-1: Silicon Strip Waveguide Fundamental Mode Benchmark.
    Parameters:
        W = 450 nm, H = 220 nm, lambda = 1550 nm, n_core = 3.476, n_clad = 1.444
    Published Reference:
        n_eff ~ 2.445 +/- 0.04
        Confinement factor Gamma > 70%
        Group index n_g ~ 4.2 +/- 0.4
    """
    wl = 1.55e-6
    W = 0.45e-6
    H = 0.22e-6
    n_si = 3.476
    n_sio2 = 1.444

    # Run solver with 12 nm mesh resolution
    res = solve_waveguide_mode_2d(
        wavelength=wl,
        width=W,
        height=H,
        n_core=n_si,
        n_clad=n_sio2,
        dx=0.012e-6,
        dy=0.012e-6,
        margin_x=0.5e-6,
        margin_y=0.5e-6,
        num_modes=1,
    )

    neff = float(res["neff"][0])
    confinement = float(res["confinement"][0])

    # Literature benchmark value
    neff_ref = 2.445

    # Check effective index within 2% of literature reference
    rel_error = abs(neff - neff_ref) / neff_ref
    assert rel_error < 0.02, (
        f"BM-1 Effective index {neff:.4f} deviates from reference {neff_ref} "
        f"by {rel_error * 100:.2f}% (exceeds 2.0% threshold)"
    )

    # Check physical confinement in the sub-micron silicon core
    assert confinement > 0.70, f"Core confinement factor {confinement:.2%} is lower than 70%"

    # Check group index
    neff_c, ng, dneff_dwl = compute_group_index(
        wavelength=wl,
        width=W,
        height=H,
        n_core=n_si,
        n_clad=n_sio2,
        dx=0.015e-6,
        dy=0.015e-6,
        margin_x=0.45e-6,
        margin_y=0.45e-6,
        delta_wl=5e-9,
    )

    # Silicon strip group index is typically 4.0 - 4.5 due to strong waveguide dispersion
    assert 3.8 <= ng <= 4.6, f"Computed group index {ng:.3f} outside expected physical range [3.8, 4.6]"
    assert dneff_dwl < 0, "Normal waveguide dispersion requires dneff/dwl < 0"
