"""Quantum photonic bridge module (Layer F)."""

from diff_photonic_eda.quantum.stinespring import (
    stinespring_unitary_dilation,
    verify_bosonic_commutation,
)
from diff_photonic_eda.quantum.hom_interference import (
    compute_two_photon_state,
    hom_interference_dip,
)
from diff_photonic_eda.quantum.povm_detector import (
    SNSPDDetector,
    PNRDDetector,
)

__all__ = [
    "stinespring_unitary_dilation",
    "verify_bosonic_commutation",
    "compute_two_photon_state",
    "hom_interference_dip",
    "SNSPDDetector",
    "PNRDDetector",
]

