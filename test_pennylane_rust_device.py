"""
test_pennylane_rust_device.py
End-to-end verification script for PennyLane executing directly on the native Rust engine.
"""

import numpy as np
import pennylane as qml
from pennylane_rust_device import RustQubitDevice, decompose_optical_unitary_to_mzi

def test_bell_state():
    print("=" * 60)
    print("1. PennyLane QNode -> Native Rust Device (Bell State)")
    print("=" * 60)

    dev = RustQubitDevice(wires=2)

    @qml.qnode(dev)
    def bell_circuit():
        qml.Hadamard(wires=0)
        qml.CNOT(wires=[0, 1])
        return qml.state()

    state = bell_circuit()
    probs = np.abs(state) ** 2
    print(f"State Vector:\n{state}")
    print(f"Probabilities (|00>, |01>, |10>, |11>):\n{probs}")

    assert np.isclose(probs[0], 0.5, atol=1e-7), f"Expected P(|00>)=0.5, got {probs[0]}"
    assert np.isclose(probs[3], 0.5, atol=1e-7), f"Expected P(|11>)=0.5, got {probs[3]}"
    assert np.isclose(probs[1], 0.0, atol=1e-7), f"Expected P(|01>)=0.0, got {probs[1]}"
    assert np.isclose(probs[2], 0.0, atol=1e-7), f"Expected P(|10>)=0.0, got {probs[2]}"
    print(">>> PASS: Bell state matches quantum theoretical predictions!\n")

def test_adjoint_gradient():
    print("=" * 60)
    print("2. Native Rust Analytical Adjoint Differentiation")
    print("=" * 60)

    dev = RustQubitDevice(wires=1)
    theta = 0.785398  # pi / 4

    @qml.qnode(dev)
    def rotation_circuit():
        qml.RX(theta, wires=0)
        return qml.expval(qml.PauliZ(0))

    # Forward evaluation
    expval = rotation_circuit()
    print(f"Expectation value <Z> at theta={theta:.4f}: {expval:.6f}")
    expected_expval = np.cos(theta)
    assert np.isclose(expval, expected_expval, atol=1e-6)

    # Compute analytical adjoint gradient via Rust
    tape = qml.workflow.construct_tape(rotation_circuit)()
    grads = dev.compute_derivatives(tape)
    adjoint_grad = grads[0]
    expected_grad = -np.sin(theta)

    print(f"Rust Adjoint Gradient:   {adjoint_grad:.8f}")
    print(f"Expected Gradient (-sin): {expected_grad:.8f}")

    assert np.isclose(adjoint_grad, expected_grad, atol=1e-6), "Adjoint gradient mismatch"
    print(">>> PASS: Analytical adjoint differentiation verified in native Rust!\n")

def test_photonic_mzi_mesh():
    print("=" * 60)
    print("3. Photonic Quantum Hardware Bridge (Clements Decomposition)")
    print("=" * 60)

    # Define a 4x4 random unitary matrix (e.g. from QR decomposition)
    np.random.seed(42)
    x = np.random.randn(4, 4) + 1j * np.random.randn(4, 4)
    q, _ = np.linalg.qr(x)

    # Decompose into physical MZI mesh via Rust
    cells = decompose_optical_unitary_to_mzi(q)
    print(f"Target Unitary: 4x4 spatial modes")
    print(f"Decomposed into {len(cells)} physical Mach-Zehnder Interferometers (MZIs):")
    for idx, c in enumerate(cells):
        print(f"  MZI {idx+1}: Modes ({c['mode_a']}, {c['mode_b']}) | "
              f"theta={c['theta_rad']:.3f} rad (DAC: {c['v_theta_volts']:.3f} V) | "
              f"phi={c['phi_rad']:.3f} rad (DAC: {c['v_phi_volts']:.3f} V)")

    assert len(cells) > 0, "Expected non-zero MZI cells"
    print(">>> PASS: Photonic optical unitary compiled to physical DAC voltages!\n")

def test_automated_gdsii_export():
    import os
    print("=" * 60)
    print("4. Automated Silicon Photonic GDSII Lithography Mask Export")
    print("=" * 60)

    dev = RustQubitDevice(wires=4)
    np.random.seed(42)
    x = np.random.randn(4, 4) + 1j * np.random.randn(4, 4)
    q, _ = np.linalg.qr(x)

    export_res = dev.export_photonic_gds(q, filename="pennylane_photonic_qpu.gds")
    print(f"GDSII Output Path:  {export_res['gds_path']}")
    print(f"GDSII File Size:    {export_res['gds_size_bytes']} bytes")
    print(f"MZIs Synthesized:   {export_res['num_mzis']}")
    print(f"Heaters Calibrated: {len(export_res['drive_table'])}")
    for h_id, spec in list(export_res['drive_table'].items())[:3]:
        print(f"  {h_id}: Voltage={spec['drive_voltage_v']} V, DAC={spec['dac_hex']}, Power={spec['power_mw']} mW")

    assert os.path.exists(export_res['gds_path']), "GDS file was not generated"
    assert export_res['gds_size_bytes'] > 0, "GDS file is empty"
    print(">>> PASS: Automated GDSII chip mask and DAC tables generated from PennyLane!\n")

if __name__ == "__main__":
    test_bell_state()
    test_adjoint_gradient()
    test_photonic_mzi_mesh()
    test_automated_gdsii_export()
    print("=" * 60)
    print("ALL PENNYLANE NATIVE RUST VERIFICATION TESTS PASSED SUCCESSFULLY!")
    print("=" * 60)
