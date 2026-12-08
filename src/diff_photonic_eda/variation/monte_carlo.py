"""
Wafer-Scale Statistical Multi-Physics and Monte Carlo Simulation (Milestone 5).
Models spatially correlated process variations (waveguide width, thickness, temperature)
and performs statistical yield analysis for photonic circuits.
Reference:
- Z. Lu et al., "Yield analysis of silicon photonic ring resonators with spatial variation", IEEE JSTQE, 2017.
- W. Bogaerts et al., "Silicon Photonics Circuit Design: Methods, Tools and Challenges", 2012.
"""

from typing import Dict, List, Tuple, Optional
import numpy as np
import jax
import jax.numpy as jnp


class WaferVariationMap:
    """
    Spatially correlated wafer variation model.
    Generates correlated wafer-level shifts across a 300 mm semiconductor wafer.
    """

    def __init__(
        self,
        wafer_radius_mm: float = 150.0,
        correlation_length_mm: float = 25.0,
        sigma_width_nm: float = 2.0,
        sigma_height_nm: float = 1.5,
        sigma_temp_k: float = 1.0,
        seed: Optional[int] = 42,
    ):
        self.wafer_radius_mm = wafer_radius_mm
        self.correlation_length_mm = correlation_length_mm
        self.sigma_width_nm = sigma_width_nm
        self.sigma_height_nm = sigma_height_nm
        self.sigma_temp_k = sigma_temp_k
        self.rng = np.random.default_rng(seed)

    def sample_die_locations(self, num_dies: int) -> np.ndarray:
        """Generates random die coordinates (x, y) uniformly distributed inside circular wafer."""
        r = self.wafer_radius_mm * np.sqrt(self.rng.uniform(0.0, 1.0, num_dies))
        theta = self.rng.uniform(0.0, 2.0 * np.pi, num_dies)
        x = r * np.cos(theta)
        y = r * np.sin(theta)
        return np.column_stack([x, y])

    def generate_correlated_variations(
        self, die_coords_mm: np.ndarray
    ) -> Tuple[np.ndarray, np.ndarray, np.ndarray]:
        """
        Computes correlated Delta_W (nm), Delta_H (nm), and Delta_T (K) at die coordinates
        using squared-exponential spatial Gaussian process covariance.
        """
        N = len(die_coords_mm)
        # Pairwise distance matrix
        diff = die_coords_mm[:, np.newaxis, :] - die_coords_mm[np.newaxis, :, :]
        dist_sq = np.sum(diff**2, axis=-1)

        # Covariance kernel
        K = np.exp(-dist_sq / (2.0 * self.correlation_length_mm**2)) + 1e-6 * np.eye(N)

        # Cholesky decomposition for correlated sampling
        L = np.linalg.cholesky(K)

        z_w = self.rng.standard_normal(N)
        z_h = self.rng.standard_normal(N)
        z_t = self.rng.standard_normal(N)

        delta_w_nm = self.sigma_width_nm * (L @ z_w)
        delta_h_nm = self.sigma_height_nm * (L @ z_h)
        delta_t_k = self.sigma_temp_k * (L @ z_t)

        return delta_w_nm, delta_h_nm, delta_t_k


def run_monte_carlo_ring_yield(
    num_samples: int = 1000,
    radius: float = 10e-6,
    target_resonance_wl: float = 1.55e-6,
    tolerance_window_nm: float = 0.5,
    wafer_map: Optional[WaferVariationMap] = None,
) -> Dict[str, float]:
    """
    Simulates statistical yield of a ring resonator over wafer-scale process variations.

    Sensitivity coefficients for standard 450x220 nm strip waveguide:
        d(neff)/dW ~ 1.2e-3 nm^-1
        d(neff)/dH ~ 1.5e-3 nm^-1
        d(neff)/dT ~ 1.86e-4 K^-1

    Returns:
        Statistical metrics: mean_shift_pm, std_shift_pm, yield_percentage, max_shift_nm.
    """
    if wafer_map is None:
        wafer_map = WaferVariationMap(seed=123)

    die_coords = wafer_map.sample_die_locations(num_samples)
    delta_w_nm, delta_h_nm, delta_t_k = wafer_map.generate_correlated_variations(die_coords)

    # Effective index perturbations
    dneff_dw = 1.2e-3  # 1/nm
    dneff_dh = 1.5e-3  # 1/nm
    dneff_dt = 1.86e-4  # 1/K

    delta_neff = (
        dneff_dw * delta_w_nm + dneff_dh * delta_h_nm + dneff_dt * delta_t_k
    )

    # Resonance wavelength shift:
    # lambda_res = (neff * L) / m
    # delta_lambda / lambda = delta_neff / ng
    ng = 4.2
    delta_lambda_nm = (target_resonance_wl / ng) * delta_neff * 1e9

    # Yield criteria: within tolerance_window_nm (+/- tolerance_window_nm)
    is_within_spec = np.abs(delta_lambda_nm) <= tolerance_window_nm
    yield_pct = 100.0 * np.mean(is_within_spec)

    return {
        "num_samples": num_samples,
        "mean_shift_pm": float(np.mean(delta_lambda_nm) * 1e3),
        "std_shift_pm": float(np.std(delta_lambda_nm) * 1e3),
        "min_shift_nm": float(np.min(delta_lambda_nm)),
        "max_shift_nm": float(np.max(delta_lambda_nm)),
        "yield_percentage": float(yield_pct),
        "delta_lambda_nm": delta_lambda_nm,
    }

