"""
Differentiable S-Parameter Scattering Matrix Core (Layer C).
Clean-room implementation of Schur complement S-matrix reduction and passivity checks.
Reference:
- R. C. Compton et al., "Pencil: An interactive computer program for CAD of microwave circuits", 1987.
- A. Yariv, "Universal relations for coupling of optical power between ring resonators and waveguides", 2000.
"""

from typing import Tuple, Optional
import jax
import jax.numpy as jnp


def schur_complement_reduction(
    S: jnp.ndarray,
    external_indices: jnp.ndarray,
    internal_indices: jnp.ndarray,
    connection_matrix: jnp.ndarray,
) -> jnp.ndarray:
    """
    Computes the reduced external S-matrix of an interconnected circuit via Schur complement.

    Formula:
        S_ext = S_EE + S_EI @ (C - S_II)^(-1) @ S_IE
    where:
        - S_EE is external-to-external scattering
        - S_EI is internal-to-external scattering
        - S_IE is external-to-internal scattering
        - S_II is internal-to-internal scattering
        - C is the symmetric connection permutation matrix (C_ij = C_ji = 1 for linked ports)

    Args:
        S: Composite block-diagonal S-matrix of all components.
           Shape (..., N, N) where N is total ports.
        external_indices: 1D array of indices corresponding to circuit external ports.
        internal_indices: 1D array of indices corresponding to connected internal ports.
        connection_matrix: (M, M) adjacency matrix where M = len(internal_indices).

    Returns:
        S_ext: Reduced external S-matrix of shape (..., E, E) where E = len(external_indices).
    """
    if len(internal_indices) == 0:
        # No internal connections; entire matrix is external
        return S

    # Partition composite S-matrix using index meshgrids
    # Sub-block S_EE: (..., E, E)
    S_EE = S[..., external_indices[:, None], external_indices[None, :]]
    # Sub-block S_EI: (..., E, I)
    S_EI = S[..., external_indices[:, None], internal_indices[None, :]]
    # Sub-block S_IE: (..., I, E)
    S_IE = S[..., internal_indices[:, None], external_indices[None, :]]
    # Sub-block S_II: (..., I, I)
    S_II = S[..., internal_indices[:, None], internal_indices[None, :]]

    # Matrix to solve: (C - S_II) X = S_IE
    # In batched cases, C is broadcast across leading dimensions
    A = connection_matrix - S_II

    # Compute (C - S_II)^(-1) @ S_IE via jnp.linalg.solve (numerically stable LU)
    X = jnp.linalg.solve(A, S_IE)

    # Compute S_EE + S_EI @ X
    S_ext = S_EE + jnp.matmul(S_EI, X)
    return S_ext


def check_passivity(S: jnp.ndarray, tolerance: float = 1e-6) -> Tuple[jnp.ndarray, jnp.ndarray]:
    """
    Verifies the energy conservation / passivity of an S-matrix:
        sigma_max(S) <= 1.0 + tolerance

    Args:
        S: S-matrix of shape (..., N, N).
        tolerance: Numerical threshold for floating-point tolerance.

    Returns:
        is_passive: Boolean array indicating whether passivity holds for each batch item.
        max_singular_value: Array of maximum singular values sigma_max.
    """
    # Singular values of S
    s_vals = jnp.linalg.svd(S, compute_uv=False)
    sigma_max = jnp.max(s_vals, axis=-1)
    is_passive = sigma_max <= (1.0 + tolerance)
    return is_passive, sigma_max


def project_passivity(S: jnp.ndarray) -> jnp.ndarray:
    """
    Projects a non-passive S-matrix onto the nearest passive matrix in the 2-norm:
        S_proj = U @ min(Sigma, 1.0) @ V^H

    Args:
        S: S-matrix of shape (..., N, N).

    Returns:
        S_passive: Projected passive S-matrix with sigma_max <= 1.0.
    """
    u, s_vals, vh = jnp.linalg.svd(S, full_matrices=False)
    s_clipped = jnp.clip(s_vals, 0.0, 1.0)
    # Reconstruct matrix
    return jnp.matmul(u * s_clipped[..., None, :], vh)


def check_reciprocity(S: jnp.ndarray, tolerance: float = 1e-6) -> Tuple[jnp.ndarray, jnp.ndarray]:
    """
    Checks Lorentz reciprocity condition for non-magnetic optical networks:
        S = S^T

    Args:
        S: S-matrix of shape (..., N, N).
        tolerance: Maximum acceptable asymmetry.

    Returns:
        is_reciprocal: Boolean array.
        max_asymmetry: Array of max|S - S^T|.
    """
    S_T = jnp.swapaxes(S, -1, -2)
    asymmetry = jnp.max(jnp.abs(S - S_T), axis=(-1, -2))
    is_reciprocal = asymmetry <= tolerance
    return is_reciprocal, asymmetry

