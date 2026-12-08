"""Circuit simulation module."""

from diff_photonic_eda.circuit.s_matrix import (
    schur_complement_reduction,
    check_passivity,
    project_passivity,
    check_reciprocity,
)
from diff_photonic_eda.circuit.circuit import Circuit

__all__ = [
    "schur_complement_reduction",
    "check_passivity",
    "project_passivity",
    "check_reciprocity",
    "Circuit",
]

