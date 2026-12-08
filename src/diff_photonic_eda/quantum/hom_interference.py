"""
Hong-Ou-Mandel (HOM) Two-Photon Quantum Interference (Layer F).
Computes two-photon Fock state propagation, coincidence probabilities, and HOM dip visibility (Benchmark BM-8).
Reference:
- C. K. Hong, Z. Y. Ou, and L. Mandel, "Measurement of subpicosecond time intervals between two photons by interference", PRL, 1987.
"""

from typing import Tuple, Dict, Optional
import numpy as np
import jax.numpy as jnp


def compute_two_photon_state(U_2x2: np.ndarray) -> Dict[str, complex]:
    """
    Computes the output two-photon Fock state amplitudes from input state |1, 1>
    passing through a 2-mode linear optical unitary matrix U.

    Output State:
        |psi_out> = c_20 |2, 0> + c_02 |0, 2> + c_11 |1, 1>

    where:
        c_20 = sqrt(2) * U_00 * U_01
        c_02 = sqrt(2) * U_10 * U_11
        c_11 = U_00 * U_11 + U_01 * U_10
    """
    u00 = U_2x2[0, 0]
    u01 = U_2x2[0, 1]
    u10 = U_2x2[1, 0]
    u11 = U_2x2[1, 1]

    c_20 = np.sqrt(2.0) * u00 * u01
    c_02 = np.sqrt(2.0) * u10 * u11
    c_11 = u00 * u11 + u01 * u10

    p_20 = abs(c_20) ** 2
    p_02 = abs(c_02) ** 2
    p_11 = abs(c_11) ** 2

    return {
        "c_20": c_20,
        "c_02": c_02,
        "c_11": c_11,
        "p_20": p_20,
        "p_02": p_02,
        "p_11": p_11,
        "p_total": p_20 + p_02 + p_11,
    }


def hom_interference_dip(
    U_2x2: np.ndarray,
    time_delays_ps: np.ndarray,
    coherence_time_ps: float = 1.0,
    distinguishability: float = 0.0,
) -> Dict[str, any]:
    """
    Calculates the Hong-Ou-Mandel coincidence rate as a function of relative time delay Delta_tau:

        P_coinc(tau) = |u00*u11|^2 + |u01*u10|^2 + 2 * Re(u00*u11 * conj(u01*u10)) * (1 - distinguishability) * exp(-(tau / tau_c)^2)

    For ideal 50:50 beamsplitter and indistinguishable photons (distinguishability = 0):
        P_coinc(0) = 0.0
        P_coinc(inf) = 0.5
        Visibility V = 1.000 (Benchmark BM-8)

    Args:
        U_2x2: 2x2 complex transfer matrix (from input ports to output ports).
        time_delays_ps: 1D array of optical time delays in picoseconds.
        coherence_time_ps: Photon coherence time (envelope width) in picoseconds.
        distinguishability: Internal degree of freedom mismatch (0 = indistinguishable, 1 = orthogonal).

    Returns:
        Dictionary containing:
            - time_delays_ps: Array of delays.
            - p_coincidence: Array of coincidence detection probabilities.
            - visibility: HOM dip visibility V = (P_inf - P_0) / P_inf.
            - min_coincidence: P_coinc(0).
            - max_coincidence: P_coinc(inf).
    """
    u00 = U_2x2[0, 0]
    u01 = U_2x2[0, 1]
    u10 = U_2x2[1, 0]
    u11 = U_2x2[1, 1]

    term_class = abs(u00 * u11) ** 2 + abs(u01 * u10) ** 2
    term_interf = 2.0 * np.real(u00 * u11 * np.conj(u01 * u10))

    # Wavepacket temporal overlap envelope
    temporal_overlap = (1.0 - distinguishability) * np.exp(
        -((time_delays_ps / coherence_time_ps) ** 2)
    )

    p_coincidence = term_class + term_interf * temporal_overlap

    p_min = float(np.min(p_coincidence))
    p_max = float(term_class)

    visibility = (p_max - p_min) / p_max if p_max > 0 else 0.0

    return {
        "time_delays_ps": time_delays_ps,
        "p_coincidence": p_coincidence,
        "visibility": float(visibility),
        "min_coincidence": p_min,
        "max_coincidence": p_max,
    }

