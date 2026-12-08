"""
Phase Shifter Compact Model (Layer B).
Includes thermo-optic and electro-optic (Soref-Bennett carrier dispersion) mechanisms.
"""

from typing import Optional
import jax.numpy as jnp


def thermo_optic_phase_shifter(
    wavelength: jnp.ndarray,
    length: float = 200e-6,
    power: float = 0.0,
    p_pi: float = 15e-3,
    loss_dB_per_cm: float = 2.0,
    neff0: float = 2.445,
    ng: float = 4.2,
    wl0: float = 1.55e-6,
) -> jnp.ndarray:
    """
    Computes 2-port S-matrix of a thermo-optic phase shifter.

    Args:
        wavelength: Array of wavelengths in meters.
        length: Physical length in meters.
        power: Electrical heater power in Watts.
        p_pi: Power required for pi phase shift in Watts (default 15 mW).
        loss_dB_per_cm: Passive optical loss in dB/cm.
        neff0: Nominal effective index.
        ng: Group index.
        wl0: Reference wavelength.

    Returns:
        S: Complex scattering matrix of shape (K, 2, 2) or (2, 2).
    """
    wavelength = jnp.atleast_1d(wavelength)
    K = wavelength.shape[0]

    # Optical dispersion
    dispersion_slope = -(ng - neff0) / wl0
    neff = neff0 + dispersion_slope * (wavelength - wl0)
    beta0 = 2.0 * jnp.pi * neff / wavelength

    # Thermal phase shift: delta_phi = pi * (power / p_pi)
    delta_phi = jnp.pi * (power / p_pi)

    # Attenuation
    alpha_lin = loss_dB_per_cm * (jnp.log(10.0) / 10.0) * 100.0
    attenuation = jnp.exp(-0.5 * alpha_lin * length)

    # Complex transmission
    total_phase = -beta0 * length + delta_phi
    t = attenuation * (jnp.cos(total_phase) + 1.0j * jnp.sin(total_phase))

    zeros = jnp.zeros(K, dtype=jnp.complex128)
    row0 = jnp.stack([zeros, t], axis=-1)
    row1 = jnp.stack([t, zeros], axis=-1)
    S = jnp.stack([row0, row1], axis=-2)

    if K == 1:
        return jnp.squeeze(S, axis=0)
    return S


def electro_optic_carrier_phase_shifter(
    wavelength: jnp.ndarray,
    length: float = 1000e-6,
    delta_Ne: float = 0.0,
    delta_Nh: float = 0.0,
    loss_dB_per_cm: float = 2.5,
    neff0: float = 2.445,
    ng: float = 4.2,
    wl0: float = 1.55e-6,
) -> jnp.ndarray:
    """
    Computes 2-port S-matrix of an electro-optic silicon carrier-depletion/injection phase shifter.
    Uses Soref-Bennett empirical equations at 1550 nm:
        delta_n = -8.8e-22 * delta_Ne - 8.5e-18 * (delta_Nh)^0.8
        delta_alpha = 8.5e-18 * delta_Ne + 6.0e-18 * delta_Nh  (in 1/cm)

    Args:
        wavelength: Array of wavelengths in meters.
        length: Physical active diode length in meters.
        delta_Ne: Electron density change in 1/cm^3.
        delta_Nh: Hole density change in 1/cm^3.
        loss_dB_per_cm: Passive waveguide loss.
        neff0: Nominal effective index.
        ng: Group index.
        wl0: Reference wavelength.

    Returns:
        S: Complex scattering matrix of shape (K, 2, 2) or (2, 2).
    """
    wavelength = jnp.atleast_1d(wavelength)
    K = wavelength.shape[0]

    # Soref-Bennett equations
    delta_n = -8.8e-22 * delta_Ne - 8.5e-18 * jnp.power(jnp.maximum(delta_Nh, 0.0), 0.8)
    delta_alpha_cm = 8.5e-18 * delta_Ne + 6.0e-18 * delta_Nh  # in 1/cm
    delta_alpha_m = delta_alpha_cm * 100.0  # in 1/m

    # Base dispersion
    dispersion_slope = -(ng - neff0) / wl0
    neff = neff0 + dispersion_slope * (wavelength - wl0) + delta_n
    beta = 2.0 * jnp.pi * neff / wavelength

    # Total loss
    alpha_lin = loss_dB_per_cm * (jnp.log(10.0) / 10.0) * 100.0 + delta_alpha_m
    attenuation = jnp.exp(-0.5 * alpha_lin * length)

    total_phase = -beta * length
    t = attenuation * (jnp.cos(total_phase) + 1.0j * jnp.sin(total_phase))

    zeros = jnp.zeros(K, dtype=jnp.complex128)
    row0 = jnp.stack([zeros, t], axis=-1)
    row1 = jnp.stack([t, zeros], axis=-1)
    S = jnp.stack([row0, row1], axis=-2)

    if K == 1:
        return jnp.squeeze(S, axis=0)
    return S


phase_shifter_ports = ["in", "out"]

