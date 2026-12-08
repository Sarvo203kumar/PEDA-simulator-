"""
Ring Resonator Compact Model and Analytical Metrics (Layer B).
All-Pass and Add-Drop configurations based on Yariv (2000) coupled-mode theory.
"""

from typing import Tuple, Dict
import jax.numpy as jnp


def all_pass_ring(
    wavelength: jnp.ndarray,
    radius: float = 10e-6,
    coupling_ratio: float = 0.05,
    loss_dB_per_cm: float = 1.5,
    neff0: float = 2.445,
    ng: float = 4.2,
    wl0: float = 1.55e-6,
    dneff_dT: float = 1.86e-4,
    delta_T: float = 0.0,
) -> jnp.ndarray:
    """
    Computes the 2-port S-matrix of an All-Pass Optical Ring Resonator.

    Ports:
        Port 0: in
        Port 1: out

    Args:
        wavelength: Array of wavelengths in meters.
        radius: Ring radius in meters.
        coupling_ratio: Power coupling ratio kappa^2 between bus and ring.
        loss_dB_per_cm: Waveguide propagation loss inside ring in dB/cm.
        neff0: Nominal effective index at wl0.
        ng: Group index at wl0.
        wl0: Reference wavelength in meters.
        dneff_dT: Thermo-optic coefficient in 1/K.
        delta_T: Temperature deviation in K.

    Returns:
        S: Complex scattering matrix of shape (K, 2, 2) or (2, 2).
    """
    wavelength = jnp.atleast_1d(wavelength)
    K = wavelength.shape[0]

    # Roundtrip circumference
    L = 2.0 * jnp.pi * radius

    # Effective index with group dispersion and temperature
    dispersion_slope = -(ng - neff0) / wl0
    neff = neff0 + dispersion_slope * (wavelength - wl0) + dneff_dT * delta_T

    # Phase constant beta = 2*pi*neff / wl
    beta = 2.0 * jnp.pi * neff / wavelength
    phi = beta * L

    # Roundtrip loss: a = exp(-alpha*L/2)
    alpha_lin = loss_dB_per_cm * (jnp.log(10.0) / 10.0) * 100.0
    a = jnp.exp(-0.5 * alpha_lin * L)

    # Self-coupling coefficient tau = sqrt(1 - kappa^2)
    tau = jnp.sqrt(jnp.clip(1.0 - coupling_ratio, 0.0, 1.0))

    # Complex roundtrip propagation term: z = a * exp(-j * phi)
    z = a * (jnp.cos(phi) - 1.0j * jnp.sin(phi))

    # All-pass transmission field: t_ring = (tau - z) / (1 - tau * z)
    t_ring = (tau - z) / (1.0 - tau * z)

    zeros = jnp.zeros(K, dtype=jnp.complex128)
    row0 = jnp.stack([zeros, t_ring], axis=-1)
    row1 = jnp.stack([t_ring, zeros], axis=-1)
    S = jnp.stack([row0, row1], axis=-2)

    if K == 1:
        return jnp.squeeze(S, axis=0)
    return S


all_pass_ring_ports = ["in", "out"]


def add_drop_ring(
    wavelength: jnp.ndarray,
    radius: float = 10e-6,
    coupling_ratio_in: float = 0.05,
    coupling_ratio_drop: float = 0.05,
    loss_dB_per_cm: float = 1.5,
    neff0: float = 2.445,
    ng: float = 4.2,
    wl0: float = 1.55e-6,
    dneff_dT: float = 1.86e-4,
    delta_T: float = 0.0,
) -> jnp.ndarray:
    """
    Computes the 4-port S-matrix of an Add-Drop Optical Ring Resonator.

    Ports:
        Port 0: in
        Port 1: through
        Port 2: add
        Port 3: drop

    Args:
        wavelength: Array of wavelengths in meters.
        radius: Ring radius in meters.
        coupling_ratio_in: Input bus power coupling kappa1^2.
        coupling_ratio_drop: Drop bus power coupling kappa2^2.
        loss_dB_per_cm: Waveguide propagation loss in dB/cm.
        neff0: Nominal effective index.
        ng: Group index.
        wl0: Reference wavelength.
        dneff_dT: Thermo-optic coefficient in 1/K.
        delta_T: Temperature deviation in K.

    Returns:
        S: Complex scattering matrix of shape (K, 4, 4) or (4, 4).
    """
    wavelength = jnp.atleast_1d(wavelength)
    K = wavelength.shape[0]

    L = 2.0 * jnp.pi * radius
    dispersion_slope = -(ng - neff0) / wl0
    neff = neff0 + dispersion_slope * (wavelength - wl0) + dneff_dT * delta_T
    beta = 2.0 * jnp.pi * neff / wavelength
    phi = beta * L

    alpha_lin = loss_dB_per_cm * (jnp.log(10.0) / 10.0) * 100.0
    a = jnp.exp(-0.5 * alpha_lin * L)

    k1 = jnp.sqrt(jnp.clip(coupling_ratio_in, 0.0, 1.0))
    t1 = jnp.sqrt(jnp.clip(1.0 - coupling_ratio_in, 0.0, 1.0))

    k2 = jnp.sqrt(jnp.clip(coupling_ratio_drop, 0.0, 1.0))
    t2 = jnp.sqrt(jnp.clip(1.0 - coupling_ratio_drop, 0.0, 1.0))

    # Half-roundtrip propagation
    half_a = jnp.sqrt(a)
    half_phase = 0.5 * phi
    z_half = half_a * (jnp.cos(half_phase) - 1.0j * jnp.sin(half_phase))
    z_full = z_half * z_half

    denom = 1.0 - t1 * t2 * z_full

    # S_through (in -> through): (t1 - t2 * z_full) / denom
    s_through = (t1 - t2 * z_full) / denom
    # S_drop (in -> drop): -k1 * k2 * z_half / denom
    s_drop = -(k1 * k2 * z_half) / denom

    zeros = jnp.zeros(K, dtype=jnp.complex128)

    # 4x4 S-matrix:
    # in (0):      [0,         s_through, 0,         s_drop   ]
    # through (1): [s_through, 0,         s_drop,    0        ]
    # add (2):     [0,         s_drop,    0,         s_through]
    # drop (3):    [s_drop,    0,         s_through, 0        ]
    row0 = jnp.stack([zeros, s_through, zeros, s_drop], axis=-1)
    row1 = jnp.stack([s_through, zeros, s_drop, zeros], axis=-1)
    row2 = jnp.stack([zeros, s_drop, zeros, s_through], axis=-1)
    row3 = jnp.stack([s_drop, zeros, s_through, zeros], axis=-1)

    S = jnp.stack([row0, row1, row2, row3], axis=-2)
    if K == 1:
        return jnp.squeeze(S, axis=0)
    return S


add_drop_ring_ports = ["in", "through", "add", "drop"]


def analytical_ring_metrics(
    radius: float,
    coupling_ratio: float,
    loss_dB_per_cm: float = 1.5,
    neff: float = 2.445,
    ng: float = 4.2,
    wl0: float = 1.55e-6,
) -> Dict[str, float]:
    """
    Computes exact analytical metrics for an All-Pass Ring Resonator.
    Used for analytical benchmark verification (BM-2).

    Returns:
        Dictionary containing:
            - fsr_nm: Free Spectral Range in nm
            - q_factor: Loaded Quality Factor Q
            - fwhm_pm: Full Width at Half Maximum in picometers
            - finesse: Cavity Finesse
            - extinction_ratio_dB: On/off resonance extinction ratio in dB
            - roundtrip_loss_a: Linear roundtrip amplitude transmission a
            - self_coupling_tau: Linear self-coupling tau
    """
    import numpy as np

    L = 2.0 * np.pi * radius
    alpha_lin = loss_dB_per_cm * (np.log(10.0) / 10.0) * 100.0
    a = float(np.exp(-0.5 * alpha_lin * L))
    tau = float(np.sqrt(1.0 - coupling_ratio))

    # FSR = lambda_0^2 / (ng * L)
    fsr_m = (wl0**2) / (ng * L)
    fsr_nm = fsr_m * 1e9

    # FWHM = (1 - tau * a) * lambda_0^2 / (pi * ng * L * sqrt(tau * a))
    fwhm_m = ((1.0 - tau * a) * (wl0**2)) / (np.pi * ng * L * np.sqrt(tau * a))
    fwhm_pm = fwhm_m * 1e12

    # Loaded Q = lambda_0 / FWHM
    q_factor = wl0 / fwhm_m

    # Finesse = FSR / FWHM = pi * sqrt(tau * a) / (1 - tau * a)
    finesse = fsr_m / fwhm_m

    # Extinction ratio:
    # T_min = ((tau - a) / (1 - tau * a))^2
    # T_max = ((tau + a) / (1 + tau * a))^2
    t_min = ((tau - a) / (1.0 - tau * a)) ** 2
    t_max = ((tau + a) / (1.0 + tau * a)) ** 2
    if t_min <= 1e-15:
        er_db = 100.0  # critical coupling cutoff
    else:
        er_db = float(10.0 * np.log10(t_max / t_min))

    return {
        "fsr_nm": fsr_nm,
        "q_factor": q_factor,
        "fwhm_pm": fwhm_pm,
        "finesse": finesse,
        "extinction_ratio_dB": er_db,
        "roundtrip_loss_a": a,
        "self_coupling_tau": tau,
    }

