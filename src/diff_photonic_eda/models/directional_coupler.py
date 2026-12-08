"""
Directional Coupler Compact Model (Layer B).
4-port optical beam splitter / coupler with supermode phase relation.
"""

from typing import Optional
import jax.numpy as jnp


def directional_coupler(
    wavelength: jnp.ndarray,
    coupling_ratio: float = 0.5,
    length: Optional[float] = None,
    coupling_length: Optional[float] = None,
    insertion_loss_dB: float = 0.0,
) -> jnp.ndarray:
    """
    Computes the 4-port S-matrix of a directional coupler.

    Port Configuration:
        Port 0: in1 (top input)
        Port 1: in2 (bottom input)
        Port 2: out1 (top through)
        Port 3: out2 (bottom cross)

    Args:
        wavelength: Array of wavelengths in meters.
        coupling_ratio: Power coupling ratio (0.0 to 1.0). Default 0.5 (3 dB splitter).
        length: Optional physical length of coupling region.
        coupling_length: Optional L_pi coupling length for 100% power cross-over.
                         If length and coupling_length are provided, coupling_ratio = sin(pi * length / (2 * coupling_length))^2.
        insertion_loss_dB: Optical insertion loss in dB.

    Returns:
        S: Complex scattering matrix of shape (K, 4, 4) or (4, 4).
    """
    wavelength = jnp.atleast_1d(wavelength)
    K = wavelength.shape[0]

    if length is not None and coupling_length is not None and coupling_length > 0:
        kappa = jnp.sin(0.5 * jnp.pi * length / coupling_length)
        tau = jnp.cos(0.5 * jnp.pi * length / coupling_length)
    else:
        # coupling_ratio is power cross-coupling kappa^2
        kappa = jnp.sqrt(jnp.clip(coupling_ratio, 0.0, 1.0))
        tau = jnp.sqrt(jnp.clip(1.0 - coupling_ratio, 0.0, 1.0))

    # Apply insertion loss: IL_lin = 10^(-IL_dB / 20) in field amplitude
    field_transmission = jnp.power(10.0, -insertion_loss_dB / 20.0)
    tau = tau * field_transmission
    kappa = kappa * field_transmission

    # Transmission coefficients
    # Through: tau
    # Cross: -j * kappa (standard 90-degree phase shift in coupled mode theory)
    t_val = tau + 0.0j
    k_val = -1.0j * kappa

    zeros = jnp.zeros(K, dtype=jnp.complex128)
    t_arr = jnp.full(K, t_val, dtype=jnp.complex128)
    k_arr = jnp.full(K, k_val, dtype=jnp.complex128)

    # 4x4 S-matrix:
    # row 0 (in1):  [0,     0,     t,     -j*k]
    # row 1 (in2):  [0,     0,     -j*k,  t   ]
    # row 2 (out1): [t,     -j*k,  0,     0   ]
    # row 3 (out2): [-j*k,  t,     0,     0   ]
    row0 = jnp.stack([zeros, zeros, t_arr, k_arr], axis=-1)
    row1 = jnp.stack([zeros, zeros, k_arr, t_arr], axis=-1)
    row2 = jnp.stack([t_arr, k_arr, zeros, zeros], axis=-1)
    row3 = jnp.stack([k_arr, t_arr, zeros, zeros], axis=-1)

    S = jnp.stack([row0, row1, row2, row3], axis=-2)

    if K == 1:
        return jnp.squeeze(S, axis=0)
    return S


directional_coupler_ports = ["in1", "in2", "out1", "out2"]

