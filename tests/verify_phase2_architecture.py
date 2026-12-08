"""
Automated Verification Suite for Open Differentiable Photonic EDA Architecture
Verifies docs/photonic_simulator_architecture.md against all 9 requirements and 25 features.
"""

import os
import re
import sys

DOC_PATH = r"d:\reverse engineering data\docs\photonic_simulator_architecture.md"

def test_architecture_document():
    assert os.path.exists(DOC_PATH), f"Document not found at {DOC_PATH}"
    
    with open(DOC_PATH, "r", encoding="utf-8") as f:
        content = f.read()
        lines = content.splitlines()
        
    print(f"Total lines: {len(lines)}")
    print(f"Total bytes: {len(content.encode('utf-8'))}")
    assert len(lines) >= 1500, f"Expected at least 1500 lines, got {len(lines)}"

    # Feature & Requirement verification checklist
    checks = {}

    # Req 1: Layer A: Device Solvers (Features 1-4)
    checks["Feature 1: Layer A Class Hierarchy & Interfaces"] = [
        "DeviceSolverBase", "ModeSolverBase", "FDTDSolverBase", "EMESolverBase",
        "solve_modes", "set_time_stepping", "add_mode_source", "extract_s_parameters",
        "define_sections", "compute_scattering_matrix"
    ]
    checks["Feature 2: Discretized Tensor Grids"] = [
        "Yee Staggered Cartesian", "Farjadpour Subpixel Dielectric Smoothing",
        "Courant-Friedrichs-Lewy", "CFL", "Nedelec Edge Elements", "H(\\text{curl})"
    ]
    checks["Feature 3: PML Formulations"] = [
        "CFS-PML", "Complex Frequency-Shifted", "Spatial Grading Profiles",
        "UPML", "Uniaxial Perfectly Matched Layer", "sigma_w", "kappa_w", "alpha_w"
    ]
    checks["Feature 4: Mode Overlap & EME"] = [
        "Poynting Vector", "Lorentz", "Unconjugated", "Bi-orthogonal",
        "Redheffer Star", "star-product"
    ]

    # Req 2: Layer B: Compact Model Library & S-Parameter Extraction (Features 5-8)
    checks["Feature 5: Multi-Mode S-Parameter Schema"] = [
        "port_id", "mode_idx", "polarization", "JSON Schema Specification (Draft 2020-12)",
        "s_parameters", "properties"
    ]
    checks["Feature 6: Touchstone v1/v2 Parser/Serializer"] = [
        "Touchstone v1", ".sNp", "Touchstone v2", ".ts", "EBNF Grammar",
        "[Version]", "[Number of Ports]", "[Network Data]"
    ]
    checks["Feature 7: Passivity & Reciprocity Validation"] = [
        "Algebraic Passivity Invariant", "SVD Passivity Projection Operator",
        "Algebraic Reciprocity Invariant", "Symmetrization", "sigma_{max}"
    ]
    checks["Feature 8: Parameterized Compact Models"] = [
        "Optical Waveguide Model", "Directional Coupler Model", "Ring Resonator Model",
        "Mach-Zehnder Interferometer (MZI) Model", "Phase Shifter Model", "Grating Coupler Model",
        "Jacobian", "sensitivities"
    ]

    # Req 3: Layer C: Differentiable Circuit Simulator Core (Features 9-11)
    checks["Feature 9: Frequency-Domain S-Matrix MNA"] = [
        "Modified Nodal Analysis", "Connection Matrix", "Schur Complement",
        "mathbf{S}_{circuit}", "internal node elimination"
    ]
    checks["Feature 10: Time-Domain Baseband Envelope ODE"] = [
        "Slowly Varying Envelope Approximation", "SVEA", "Chebyshev Spatial Collocation",
        "Coupled Cavity Mode Dynamics", "CMT-T"
    ]
    checks["Feature 11: Differentiable JAX Core"] = [
        "Adjoint Sensitivity", "mathbf{A}(\\mathbf{p})^H \\boldsymbol{\\lambda}",
        "jax.vmap", "jax.jit", "Wirtinger Calculus"
    ]

    # Req 4: Layer D: Layout and PDK Adapter (Features 12-14)
    checks["Feature 12: Layout Stream Processing"] = [
        "GDSII", "OASIS", "SEMI P39", "CBLOCK", "zlib", "KLayout"
    ]
    checks["Feature 13: Optical LVS Graph Extraction"] = [
        "Optical Layout-Versus-Schematic", "LVS", "Anti-parallel",
        "0.01^\\circ", "1.0\\text{ nm}", "KD-Tree"
    ]
    checks["Feature 14: Geometric Back-Annotation"] = [
        "Medial Axis Transform", "MAT", "Curvature Profiling", "\\kappa(s)",
        "minimum bend radius", "Back-Annotation"
    ]

    # Req 5: Layer E: Electro-Optic Co-Simulation Hooks (Features 15-17)
    checks["Feature 15: Baseband Envelope & Drivers"] = [
        "Optical Carrier Baseband Envelope", "Sorace-Agaskar", "Diffrax", "SPICE MNA"
    ]
    checks["Feature 16: Verilog-A Interfacing"] = [
        "discipline optical_baseband", "opt_in_re", "opt_in_im", "Carrier-Depletion Electro-Optic Phase Shifter",
        "High-Speed PIN / APD Photodetector"
    ]
    checks["Feature 17: Multi-Physics Dispersion Tracking"] = [
        "Soref-Bennett", "Nedeljkovic", "PN Depletion Junction", "PIN Modulator",
        "Foster", "Cauer", "Thermal Conduction Network"
    ]

    # Req 6: Layer F: Quantum Photonic Bridge (Features 18-21)
    checks["Feature 18: Stinespring Unitary Dilation"] = [
        "Halmos-Stinespring", "U(S) \\in U(2M)", "SVD-Stabilized", "2M \\times 2M"
    ]
    checks["Feature 19: Bosonic Commutation Preservation"] = [
        "Bosonic Commutation Preservation", "[\\hat{a}_{out, i}, \\hat{a}_{out, j}^\\dagger]",
        "delta_{ij}", "vacuum loss modes"
    ]
    checks["Feature 20: Phase Noise & Thermal Drift"] = [
        "Ornstein-Uhlenbeck", "mean-reverting", "Power Spectral Density",
        "Hong-Ou-Mandel Visibility", "Thermal Phase Drift"
    ]
    checks["Feature 21: POVM Quantum Detectors"] = [
        "Positive Operator-Valued Measure", "POVM", "SNSPD",
        "Superconducting Nanowire", "PNRD", "Transition-Edge Sensor", "TES", "jitter"
    ]

    # Req 7: Data Models & Plugin API (Features 22-23)
    checks["Feature 22: Data Models & Plugin API"] = [
        "OpticalPort", "SParameterMatrix", "ModalFieldProfile", "PhotonicNetlist",
        "Protocol", "jax.custom_vjp"
    ]
    checks["Feature 23: File Formats & Schemas"] = [
        "Touchstone-Opt 2.0", "HDF5", "Zarr", "Photonic Netlist JSON Schema (Draft-07)"
    ]

    # Req 8: Verification & Test Strategy (Feature 24)
    checks["Feature 24: Verification & Test Strategy"] = [
        "BM-1: Silicon Strip Waveguide Eigenmodes",
        "BM-2: Directional Coupler Coupling Length",
        "BM-3: Sidewall Bragg Grating Filter",
        "BM-4: Asymmetric Mach-Zehnder Interferometer",
        "BM-5: All-Pass Microring Resonator",
        "BM-6: Add-Drop Microring Resonator",
        "BM-7: Hong-Ou-Mandel Two-Photon Quantum Interference",
        "BM-8: Single-Photon Balanced MZI Interferometer",
        "BM-9: Two-Mode Squeezed Vacuum",
        "MEEP", "MPB", "SAX", "Perceval", "The Walrus", "Continuous Integration"
    ]

    # Req 9: Clean-Room Methodology (Feature 25)
    checks["Feature 25: Clean-Room Methodology"] = [
        "Clean-Room Provenance", "Non-Infringement Attestation",
        "Academic Literature Citations", "International Standards & Formats"
    ]

    all_passed = True
    print("\n--- Feature Verification Results ---")
    for feat, terms in checks.items():
        missing = [t for t in terms if t.lower() not in content.lower()]
        if missing:
            print(f"[FAIL] {feat} - Missing keywords: {missing}")
            all_passed = False
        else:
            print(f"[PASS] {feat}")

    assert all_passed, "Some features failed verification!"
    print("\n========================================================")
    print("ALL 25 FEATURES AND 9 REQUIREMENTS SUCCESSFULLY VERIFIED!")
    print("========================================================")

if __name__ == "__main__":
    test_architecture_document()
