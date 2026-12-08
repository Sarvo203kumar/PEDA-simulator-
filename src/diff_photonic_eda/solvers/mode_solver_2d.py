"""
2D Semi-Vectorial Finite-Difference Mode Solver (Layer A).
Solves full semi-vectorial wave equations with dielectric interface boundary conditions
for high-index-contrast integrated photonic waveguides.
Reference:
- K. S. Chiang, "Review of numerical methods for optical waveguide analysis", J. Lightwave Technol., 1996.
- A. B. Fallahkhair et al., "Vector Finite Difference Modesolver for Anisotropic Dielectric Waveguides", J. Lightwave Technol., 2008.
"""

from typing import Tuple, Dict, Optional
import numpy as np
import scipy.sparse as sp
import scipy.sparse.linalg as spla


def solve_waveguide_mode_2d(
    wavelength: float = 1.55e-6,
    width: float = 0.45e-6,
    height: float = 0.22e-6,
    n_core: float = 3.476,
    n_clad: float = 1.444,
    n_sub: float = 1.444,
    dx: float = 0.010e-6,
    dy: float = 0.010e-6,
    margin_x: float = 0.5e-6,
    margin_y: float = 0.5e-6,
    mode: str = "te",
    num_modes: int = 1,
) -> Dict[str, any]:
    """
    Solves 2D dielectric waveguide modes using semi-vectorial finite-difference wave equation.

    For quasi-TE modes (Ex dominant):
        d/dx( 1/n^2 d(n^2 Ex)/dx ) + d^2 Ex / dy^2 + k0^2 n^2 Ex = beta^2 Ex
    For quasi-TM modes (Ey dominant):
        d^2 Ey / dx^2 + d/dy( 1/n^2 d(n^2 Ey)/dy ) + k0^2 n^2 Ey = beta^2 Ey

    Args:
        wavelength: Free-space wavelength in meters.
        width: Waveguide core width in meters (default 450 nm).
        height: Waveguide core height in meters (default 220 nm).
        n_core: Core index (default 3.476).
        n_clad: Cladding index (default 1.444).
        n_sub: Substrate index (default 1.444).
        dx: Grid resolution in x in meters.
        dy: Grid resolution in y in meters.
        margin_x: Domain margin in x beyond core.
        margin_y: Domain margin in y beyond core.
        mode: "te" (quasi-TE) or "tm" (quasi-TM).
        num_modes: Number of modes to solve.

    Returns:
        Dictionary with neff, beta, field, confinement, x_grid, y_grid, index_map.
    """
    k0 = 2.0 * np.pi / wavelength

    x_half = (width / 2.0) + margin_x
    y_half = (height / 2.0) + margin_y

    x = np.arange(-x_half, x_half + dx / 2.0, dx)
    y = np.arange(-y_half, y_half + dy / 2.0, dy)
    Nx = len(x)
    Ny = len(y)
    N = Nx * Ny

    X, Y = np.meshgrid(x, y)

    # 2D index distribution n(x, y)
    core_mask = (np.abs(X) <= width / 2.0) & (np.abs(Y) <= height / 2.0)
    n_map = np.full((Ny, Nx), n_clad, dtype=np.float64)
    n_map[Y < -height / 2.0] = n_sub
    n_map[core_mask] = n_core

    n_sq = n_map**2  # shape (Ny, Nx)
    k0_sq_n_sq = (k0 * n_map) ** 2

    inv_dx2 = 1.0 / (dx**2)
    inv_dy2 = 1.0 / (dy**2)

    # Padding n_sq for edge calculation
    n_sq_pad = np.pad(n_sq, ((1, 1), (1, 1)), mode="edge")

    if mode.lower() == "te":
        # x is normal direction (discontinuous across vertical sidewalls)
        n_sq_xp = n_sq_pad[1:-1, 2:]  # (i+1, j)
        n_sq_xm = n_sq_pad[1:-1, :-2]  # (i-1, j)
        n_sq_c = n_sq_pad[1:-1, 1:-1]  # (i, j)

        coeff_xp = 2.0 * inv_dx2 * (n_sq_xp / (n_sq_xp + n_sq_c))
        coeff_xm = 2.0 * inv_dx2 * (n_sq_xm / (n_sq_xm + n_sq_c))
        center_x = -inv_dx2 * (2.0 * n_sq_c / (n_sq_xp + n_sq_c) + 2.0 * n_sq_c / (n_sq_xm + n_sq_c))

        coeff_yp = np.full((Ny, Nx), inv_dy2)
        coeff_ym = np.full((Ny, Nx), inv_dy2)
        center_y = -2.0 * inv_dy2
    else:
        # y is normal direction (discontinuous across horizontal interfaces)
        n_sq_yp = n_sq_pad[2:, 1:-1]  # (i, j+1)
        n_sq_ym = n_sq_pad[:-2, 1:-1]  # (i, j-1)
        n_sq_c = n_sq_pad[1:-1, 1:-1]

        coeff_yp = 2.0 * inv_dy2 * (n_sq_yp / (n_sq_yp + n_sq_c))
        coeff_ym = 2.0 * inv_dy2 * (n_sq_ym / (n_sq_ym + n_sq_c))
        center_y = -inv_dy2 * (2.0 * n_sq_c / (n_sq_yp + n_sq_c) + 2.0 * n_sq_c / (n_sq_ym + n_sq_c))

        coeff_xp = np.full((Ny, Nx), inv_dx2)
        coeff_xm = np.full((Ny, Nx), inv_dx2)
        center_x = -2.0 * inv_dx2

    center_total = center_x + center_y + k0_sq_n_sq

    # Assemble sparse matrix
    diag_c = center_total.flatten()

    xp_flat = coeff_xp.flatten()
    xm_flat = coeff_xm.flatten()

    diag_p1 = xp_flat[:-1].copy()
    diag_p1[np.arange(Nx - 1, N - 1, Nx)] = 0.0

    diag_m1 = xm_flat[1:].copy()
    diag_m1[np.arange(Nx - 1, N - 1, Nx)] = 0.0

    yp_flat = coeff_yp.flatten()
    ym_flat = coeff_ym.flatten()

    diag_pNx = yp_flat[:-Nx].copy()
    diag_mNx = ym_flat[Nx:].copy()

    diagonals = [diag_c, diag_p1, diag_m1, diag_pNx, diag_mNx]
    offsets = [0, 1, -1, Nx, -Nx]

    A = sp.diags(diagonals, offsets, shape=(N, N), format="csc", dtype=np.float64)

    # Shift-invert solver targeting fundamental mode
    neff_target = 2.445
    sigma = (k0 * neff_target) ** 2

    try:
        evals, evecs = spla.eigs(A, k=num_modes, sigma=sigma, which="LM")
    except Exception:
        evals, evecs = spla.eigs(A, k=num_modes, which="LR")

    evals = np.real(evals)
    sort_idx = np.argsort(evals)[::-1]
    evals = evals[sort_idx]
    evecs = np.real(evecs[:, sort_idx])

    betas = np.sqrt(np.maximum(evals, 0.0))
    neffs = betas / k0

    fields = np.zeros((num_modes, Ny, Nx), dtype=np.float64)
    confinements = np.zeros(num_modes, dtype=np.float64)

    for m in range(num_modes):
        f = evecs[:, m].reshape((Ny, Nx))
        if np.max(f) < np.abs(np.min(f)):
            f = -f
        total_p = np.sum(f**2) * dx * dy
        if total_p > 0:
            f = f / np.sqrt(total_p)
        fields[m] = f

        core_p = np.sum(f[core_mask] ** 2) * dx * dy
        confinements[m] = core_p / (total_p if total_p > 0 else 1.0)

    return {
        "neff": neffs,
        "beta": betas,
        "field": fields,
        "confinement": confinements,
        "x_grid": x,
        "y_grid": y,
        "index_map": n_map,
    }


def compute_group_index(
    wavelength: float = 1.55e-6,
    delta_wl: float = 2e-9,
    **kwargs,
) -> Tuple[float, float, float]:
    """
    Computes effective index and group index n_g via numerical differentiation:
        n_g = n_eff - lambda * (dn_eff / d_lambda)

    Returns:
        (neff_center, ng, dneff_dwl)
    """
    res_center = solve_waveguide_mode_2d(wavelength=wavelength, **kwargs)
    res_plus = solve_waveguide_mode_2d(wavelength=wavelength + delta_wl, **kwargs)
    res_minus = solve_waveguide_mode_2d(wavelength=wavelength - delta_wl, **kwargs)

    neff_center = float(res_center["neff"][0])
    neff_plus = float(res_plus["neff"][0])
    neff_minus = float(res_minus["neff"][0])

    dneff_dwl = (neff_plus - neff_minus) / (2.0 * delta_wl)
    ng = neff_center - wavelength * dneff_dwl

    return neff_center, ng, dneff_dwl
