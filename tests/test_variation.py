"""
Unit Tests for Wafer-Scale Variation and Monte Carlo Yield (Milestone 5).
Verifies spatial correlation, Gaussian process wafer mapping, and statistical circuit yield.
"""

import pytest
import numpy as np
from diff_photonic_eda.variation import WaferVariationMap, run_monte_carlo_ring_yield


def test_wafer_spatial_correlation_and_bounds():
    """Verifies that die coordinates lie within wafer boundary and spatial correlation is preserved."""
    wafer = WaferVariationMap(wafer_radius_mm=150.0, correlation_length_mm=25.0, seed=42)
    coords = wafer.sample_die_locations(500)

    # All points must be within wafer radius 150 mm
    radii = np.hypot(coords[:, 0], coords[:, 1])
    assert np.all(radii <= 150.0)

    dw, dh, dt = wafer.generate_correlated_variations(coords)
    assert len(dw) == 500
    assert len(dh) == 500
    assert len(dt) == 500

    # Two neighboring dies (< 5 mm apart) should have highly correlated width variation
    diffs = coords[:, np.newaxis, :] - coords[np.newaxis, :, :]
    dists = np.sqrt(np.sum(diffs**2, axis=-1))

    # Find closest pair
    np.fill_diagonal(dists, 1e9)
    min_idx = np.unravel_index(np.argmin(dists), dists.shape)
    idx1, idx2 = min_idx[0], min_idx[1]

    # Adjacent dies must have similar width variations
    assert abs(dw[idx1] - dw[idx2]) < 2.0 * wafer.sigma_width_nm


def test_monte_carlo_ring_yield_simulation():
    """Verifies Monte Carlo yield analysis across wafer-scale variations."""
    # Run 1000 die Monte Carlo
    results = run_monte_carlo_ring_yield(
        num_samples=1000,
        radius=10e-6,
        target_resonance_wl=1.55e-6,
        tolerance_window_nm=1.0,
    )

    assert results["num_samples"] == 1000
    # Standard deviation of resonance wavelength should be around 0.5 - 2.5 nm
    std_nm = results["std_shift_pm"] / 1000.0
    assert 0.3 <= std_nm <= 3.0, f"Unphysical resonance variation sigma: {std_nm} nm"

    # Strict tolerance (0.2 nm) must yield lower than loose tolerance (2.0 nm)
    res_tight = run_monte_carlo_ring_yield(
        num_samples=500, tolerance_window_nm=0.1
    )
    res_loose = run_monte_carlo_ring_yield(
        num_samples=500, tolerance_window_nm=2.0
    )

    assert res_tight["yield_percentage"] < res_loose["yield_percentage"]
    assert res_loose["yield_percentage"] > 70.0

