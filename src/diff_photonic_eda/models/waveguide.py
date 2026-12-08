"""
Waveguide Compact Model (Layer B).
Includes optical dispersion, loss, and thermo-optic temperature dependence.
"""

from typing import Optional
import jax.numpy as jnp


def waveguide(
    wavelength: jnp.ndarray,
    length: float = 100e-6,
    loss_dB_per_cm: float = 1.5,
    neff0: float = 2.445,
    ng: float = 4.2,
    wl0: float = 1.55e-6,
    dneff_dT: float = 1.86e-4,
    delta_T: float = 0.0,
) -> jnp.ndarray:
    """
    Computes the 2-port S-matrix of an optical waveguide.

    Ports:
        Port 0: "in"
        Port 1: "out"

    Args:
        wavelength: Array of wavelengths in meters. Shape (K,) or scalar.
        length: Physical length of the waveguide in meters.
        loss_dB_per_cm: Propagation loss in dB/cm.
        neff0: Nominal effective index at reference wavelength wl0 and delta_T = 0.
        ng: Group index at reference wavelength wl0.
        wl0: Reference wavelength in meters (default 1.55 um).
        dneff_dT: Thermo-optic coefficient in 1/K (default 1.86e-4 for Silicon).
        delta_T: Temperature offset from nominal in Kelvin.

    Returns:
        S: Complex scattering matrix of shape (K, 2, 2) or (2, 2).
    """
    wavelength = jnp.atleast_1d(wavelength)
    K = wavelength.shape[0]

    # Effective index with group dispersion and thermal shift:
    # neff(wl) = neff0 - (wl - wl0)/wl0 * (ng - neff0) + dneff_dT * delta_T
    dispersion_slope = -(ng - neff0) / wl0
    neff = neff0 + dispersion_slope * (wavelength - wl0) + dneff_dT * delta_T

    # Phase constant beta = 2*pi*neff / wl
    beta = 2.0 * jnp.pi * neff / wavelength

    # Attenuation: alpha_linear in 1/meter
    # loss_dB = 10 * log10(P_in/P_out) = 10 * log10(e^(alpha * L)) = 4.343 * alpha * L
    # alpha (1/m) = loss_dB_per_cm * (ln(10) / 10) * 100
    alpha_lin = loss_dB_per_cm * (jnp.log(10.0) / 10.0) * 100.0

    # Complex transmission factor t = exp(-alpha*L/2 - j*beta*L)
    attenuation = jnp.exp(-0.5 * alpha_lin * length)
    phase = -beta * length
    t = attenuation * (jnp.cos(phase) + 1.0j * jnp.sin(phase))

    # Assemble 2-port S-matrix: [[0, t], [t, 0]]
    zeros = jnp.zeros(K, dtype=jnp.complex128)
    # Shape (K, 2, 2)
    row0 = jnp.stack([zeros, t], axis=-1)
    row1 = jnp.stack([t, zeros], axis=-1)
    S = jnp.stack([row0, row1], axis=-2)

    if K == 1:
        return jnp.squeeze(S, axis=0)
    return S


waveguide_ports = ["in", "out"]

