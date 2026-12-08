"""
Mach-Zehnder Interferometer (MZI) Compact Model (Layer B).
Includes balanced and unbalanced configurations, phase tuning, and analytical FSR.
"""

from typing import Dict, Optional
import jax.numpy as jnp


def mzi(
    wavelength: jnp.ndarray,
    length1: float = 100e-6,
    length2: float = 150e-6,
    coupling_ratio1: float = 0.5,
    coupling_ratio2: float = 0.5,
    loss_dB_per_cm: float = 1.5,
    neff0: float = 2.445,
    ng: float = 4.2,
    wl0: float = 1.55e-6,
    phase_shift: float = 0.0,
) -> jnp.ndarray:
    """
    Computes the 4-port S-matrix of an unbalanced Mach-Zehnder Interferometer.

    Ports:
        Port 0: in1 (top input)
        Port 1: in2 (bottom input)
        Port 2: out1 (top output / bar port)
        Port 3: out2 (bottom output / cross port)

    Args:
        wavelength: Array of wavelengths in meters.
        length1: Upper arm length in meters.
        length2: Lower arm length in meters (delta_L = length2 - length1).
        coupling_ratio1: Power split ratio of input coupler (default 0.5 for 3dB).
        coupling_ratio2: Power split ratio of output coupler (default 0.5 for 3dB).
        loss_dB_per_cm: Waveguide loss in dB/cm.
        neff0: Effective index at wl0.
        ng: Group index at wl0.
        wl0: Reference wavelength in meters.
        phase_shift: External phase tuning applied to upper arm in radians.

    Returns:
        S: Complex scattering matrix of shape (K, 4, 4) or (4, 4).
    """
    wavelength = jnp.atleast_1d(wavelength)
    K = wavelength.shape[0]

    dispersion_slope = -(ng - neff0) / wl0
    neff = neff0 + dispersion_slope * (wavelength - wl0)
    beta = 2.0 * jnp.pi * neff / wavelength

    alpha_lin = loss_dB_per_cm * (jnp.log(10.0) / 10.0) * 100.0

    # Arm 1 propagation
    att1 = jnp.exp(-0.5 * alpha_lin * length1)
    phase1 = -beta * length1 + phase_shift
    t1_arm = att1 * (jnp.cos(phase1) + 1.0j * jnp.sin(phase1))

    # Arm 2 propagation
    att2 = jnp.exp(-0.5 * alpha_lin * length2)
    phase2 = -beta * length2
    t2_arm = att2 * (jnp.cos(phase2) + 1.0j * jnp.sin(phase2))

    # Coupler 1
    k1 = jnp.sqrt(coupling_ratio1)
    tau1 = jnp.sqrt(1.0 - coupling_ratio1)

    # Coupler 2
    k2 = jnp.sqrt(coupling_ratio2)
    tau2 = jnp.sqrt(1.0 - coupling_ratio2)

    # Transfer matrix from in1/in2 to out1/out2
    # Field at coupler 1 outputs (upper/lower):
    # E_upper = tau1 * E_in1 - j*k1 * E_in2
    # E_lower = -j*k1 * E_in1 + tau1 * E_in2
    #
    # Propagate through arms:
    # E_arm_upper = t1_arm * E_upper
    # E_arm_lower = t2_arm * E_lower
    #
    # Field at coupler 2 outputs:
    # E_out1 = tau2 * E_arm_upper - j*k2 * E_arm_lower
    # E_out2 = -j*k2 * E_arm_upper + tau2 * E_arm_lower

    # in1 -> out1: tau1 * t1_arm * tau2 + (-j*k1) * t2_arm * (-j*k2)
    #             = tau1 * tau2 * t1_arm - k1 * k2 * t2_arm
    s20 = tau1 * tau2 * t1_arm - k1 * k2 * t2_arm

    # in1 -> out2: tau1 * t1_arm * (-j*k2) + (-j*k1) * t2_arm * tau2
    #             = -j * (tau1 * k2 * t1_arm + k1 * tau2 * t2_arm)
    s30 = -1.0j * (tau1 * k2 * t1_arm + k1 * tau2 * t2_arm)

    # in2 -> out1: (-j*k1) * t1_arm * tau2 + tau1 * t2_arm * (-j*k2)
    #             = -j * (k1 * tau2 * t1_arm + tau1 * k2 * t2_arm)
    s21 = -1.0j * (k1 * tau2 * t1_arm + tau1 * k2 * t2_arm)

    # in2 -> out2: (-j*k1) * t1_arm * (-j*k2) + tau1 * t2_arm * tau2
    #             = -k1 * k2 * t1_arm + tau1 * tau2 * t2_arm
    s31 = -k1 * k2 * t1_arm + tau1 * tau2 * t2_arm

    zeros = jnp.zeros(K, dtype=jnp.complex128)

    row0 = jnp.stack([zeros, zeros, s20, s30], axis=-1)
    row1 = jnp.stack([zeros, zeros, s21, s31], axis=-1)
    row2 = jnp.stack([s20, s21, zeros, zeros], axis=-1)
    row3 = jnp.stack([s30, s31, zeros, zeros], axis=-1)

    S = jnp.stack([row0, row1, row2, row3], axis=-2)
    if K == 1:
        return jnp.squeeze(S, axis=0)
    return S


mzi_ports = ["in1", "in2", "out1", "out2"]


def analytical_mzi_metrics(
    delta_length: float,
    ng: float = 4.2,
    wl0: float = 1.55e-6,
) -> Dict[str, float]:
    """Analytical FSR for unbalanced MZI."""
    import numpy as np

    fsr_m = (wl0**2) / (ng * abs(delta_length))
    return {
        "delta_length_um": abs(delta_length) * 1e6,
        "fsr_nm": fsr_m * 1e9,
    }

