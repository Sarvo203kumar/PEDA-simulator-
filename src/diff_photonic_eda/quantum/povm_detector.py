"""
Single-Photon Detector POVM Models (Layer F).
Includes Superconducting Nanowire Single-Photon Detectors (SNSPD) and
Photon-Number Resolving Detectors (PNRD/TES).
Reference:
- R. H. Hadfield, "Single-photon detectors for optical quantum information applications", Nature Photonics, 2009.
"""

from typing import Dict, Tuple
import numpy as np
import scipy.special


class SNSPDDetector:
    """
    Threshold Superconducting Nanowire Single-Photon Detector (SNSPD) model.
    Models quantum efficiency, dark count probability, and Gaussian timing jitter.
    """

    def __init__(
        self,
        efficiency: float = 0.90,
        dark_count_rate_hz: float = 50.0,
        timing_jitter_ps: float = 20.0,
        gate_window_ns: float = 1.0,
    ):
        self.efficiency = efficiency
        self.dark_count_rate_hz = dark_count_rate_hz
        self.timing_jitter_ps = timing_jitter_ps
        self.gate_window_ns = gate_window_ns

        # Dark count probability in gate window
        self.p_dark = 1.0 - np.exp(-dark_count_rate_hz * (gate_window_ns * 1e-9))

    def detection_probability(self, n_photons: int) -> float:
        """
        Computes the click probability P(click | n) for an incident Fock state |n>:
            P(no-click) = (1 - eta)^n * (1 - p_dark)
            P(click) = 1 - P(no-click)
        """
        p_no_click = ((1.0 - self.efficiency) ** n_photons) * (1.0 - self.p_dark)
        return float(1.0 - p_no_click)

    def sample_detection_time(self, nominal_arrival_time_ps: float, seed: int = None) -> float:
        """Samples the measured detection timestamp including Gaussian timing jitter."""
        rng = np.random.default_rng(seed)
        return float(nominal_arrival_time_ps + rng.normal(0.0, self.timing_jitter_ps))


class PNRDDetector:
    """
    Photon-Number-Resolving Detector (PNRD / Transition-Edge Sensor) model.
    Computes exact POVM transition matrices P(m detected | n incident).
    """

    def __init__(self, efficiency: float = 0.85, max_photons: int = 5):
        self.efficiency = efficiency
        self.max_photons = max_photons

    def povm_matrix(self) -> np.ndarray:
        """
        Constructs the conditional probability matrix P(m | n) of shape (max_photons+1, max_photons+1).
            P(m | n) = binom(n, m) * eta^m * (1 - eta)^(n - m)  for m <= n
        """
        M = self.max_photons + 1
        P = np.zeros((M, M), dtype=np.float64)

        for n in range(M):
            for m in range(n + 1):
                comb = scipy.special.comb(n, m)
                P[m, n] = comb * (self.efficiency**m) * ((1.0 - self.efficiency) ** (n - m))

        return P

