"""
Halmos-Stinespring Unitary Dilation for Lossy Photonic Circuits (Layer F).
Dilates arbitrary lossy classical multi-mode S-matrices into unitary operators in U(2M),
injecting environmental vacuum noise to strictly preserve canonical bosonic commutation relations.
Reference:
- P. R. Halmos, "Normal dilations and extensions of operators", 1950.
- W. F. Stinespring, "Positive functions on C*-algebras", 1955.
- C. M. Caves, "Quantum limits on noise in linear amplifiers", Phys. Rev. D, 1982.
"""

from typing import Tuple
import numpy as np
import jax.numpy as jnp


def stinespring_unitary_dilation(S: jnp.ndarray, tolerance: float = 1e-12) -> jnp.ndarray:
    """
    Constructs the exact Halmos-Stinespring unitary dilation U in U(2M) of an M-mode lossy S-matrix:

        U = [   S       D_1   ]
            [  D_2     -S^H   ]

    where:
        D_1 = sqrt(I - S @ S^H)  (environmental coupling to system outputs)
        D_2 = sqrt(I - S^H @ S)  (system input coupling to environmental reservoirs)

    U satisfies U^H @ U = U @ U^H = I_(2M), rigorously preserving bosonic commutation relations:
        [b_i, b_j^H] = delta_ij

    Args:
        S: Complex scattering matrix of shape (M, M) or batched (..., M, M) with sigma_max(S) <= 1.0.
        tolerance: Numerical threshold for singular value truncation.

    Returns:
        U: Unitary dilated matrix of shape (2M, 2M) or (..., 2M, 2M).
    """
    S_np = np.asarray(S)
    batch_shape = S_np.shape[:-2]
    M = S_np.shape[-1]

    # Handle batched S-matrices
    if len(batch_shape) > 0:
        S_flat = S_np.reshape((-1, M, M))
        K = S_flat.shape[0]
        U_flat = np.zeros((K, 2 * M, 2 * M), dtype=np.complex128)
        for k in range(K):
            U_flat[k] = _single_stinespring_dilation(S_flat[k], tolerance)
        U_np = U_flat.reshape(batch_shape + (2 * M, 2 * M))
    else:
        U_np = _single_stinespring_dilation(S_np, tolerance)

    return jnp.array(U_np, dtype=jnp.complex128)


def _single_stinespring_dilation(S: np.ndarray, tolerance: float) -> np.ndarray:
    """Computes dilation for a single (M, M) matrix using robust SVD."""
    M = S.shape[0]

    # Singular Value Decomposition: S = V @ diag(sigma) @ W^H
    V, sigma, Wh = np.linalg.svd(S, full_matrices=False)
    # Clip singular values to [0.0, 1.0] to guarantee physical passivity
    sigma_clipped = np.clip(sigma, 0.0, 1.0)

    # Defect singular values: sqrt(1 - sigma^2)
    defects = np.sqrt(np.maximum(1.0 - sigma_clipped**2, 0.0))

    # D_1 = V @ diag(defects) @ V^H
    D1 = V @ np.diag(defects) @ V.conj().T

    # D_2 = W @ diag(defects) @ W^H
    W = Wh.conj().T
    D2 = W @ np.diag(defects) @ Wh

    # Assemble 2M x 2M unitary matrix
    U = np.zeros((2 * M, 2 * M), dtype=np.complex128)
    U[:M, :M] = S
    U[:M, M:] = D1
    U[M:, :M] = D2
    U[M:, M:] = -S.conj().T

    return U


def verify_bosonic_commutation(U: jnp.ndarray, tolerance: float = 1e-10) -> Tuple[bool, float]:
    """
    Verifies that the dilated matrix U strictly preserves canonical bosonic commutation relations:
        [b_i, b_j^H] = delta_ij  <==>  U @ U^H = I_(2M)

    Returns:
        (is_preserved, max_deviation_from_identity)
    """
    U_arr = np.asarray(U)
    N = U_arr.shape[-1]
    identity = np.eye(N, dtype=np.complex128)

    prod = U_arr @ U_arr.conj().swapaxes(-1, -2)
    deviation = np.max(np.abs(prod - identity))
    return bool(deviation <= tolerance), float(deviation)

