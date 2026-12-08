"""
Python SDK for Open Differentiable Photonic EDA & Quantum QPU Simulation Stack.
Provides:
- Native zero-copy C-ABI wrappers (PyModeSolver, PyQuantumQpu, PyPdk, PyThermal)
- REST API / CLI Simulation Daemon Client (PhotonicClient, PhotonicServiceError)
"""

from diff_photonic.client import PhotonicClient, PhotonicServiceError
from diff_photonic.native import (
    PyModeSolver,
    PyQuantumQpu,
    PyPdk,
    PyThermal,
    PySfwmRingSource,
    PySpdcSource,
    PyGaussianState,
    PyWigner,
    PyEmeSolver,
    PyFdtdSolver,
    PyInverseDesigner,
    PyBendAnalyzer,
    PyKerrCavity,
    native_version,
)

__version__ = "0.1.0"
__all__ = [
    "PhotonicClient",
    "PhotonicServiceError",
    "PyModeSolver",
    "PyQuantumQpu",
    "PyPdk",
    "PyThermal",
    "PySfwmRingSource",
    "PySpdcSource",
    "PyGaussianState",
    "PyWigner",
    "PyEmeSolver",
    "PyFdtdSolver",
    "PyInverseDesigner",
    "PyBendAnalyzer",
    "PyKerrCavity",
    "native_version",
]
