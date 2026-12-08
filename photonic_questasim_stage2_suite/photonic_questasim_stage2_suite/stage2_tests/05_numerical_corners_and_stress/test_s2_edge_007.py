"""
Stage 2 Test ID : S2_EDGE_007
Pillar          : corners
Domain          : qubit
Scale / Tag     : edge_deep100_qubit_2
Description     : 100-gate deep 4-qubit U^dag U = I floating-point drift accumulation test.
"""
import math
import os
import sys
import time
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from stage2_adapter_loader import get_backend

TEST_ID = 'S2_EDGE_007'
PILLAR = 'corners'
DOMAIN = 'qubit'
SCALE_TAG = 'edge_deep100_qubit_2'
EXPECTED = 1.0000000000
RTOL = 0.0001
ATOL = 1e-05

N_WIRES = 4
OPS = [('RX', [1.97264], [0]), ('RY', [0.79024], [1]), ('CNOT', [], [2, 3]), ('RX', [0.37731], [3]), ('RY', [0.40748], [0]), ('CNOT', [], [1, 2]), ('RX', [0.84919], [2]), ('RY', [-0.33702], [3]), ('CNOT', [], [0, 1]), ('RX', [0.44249], [1]), ('RY', [-1.22694], [2]), ('CNOT', [], [3, 0]), ('RX', [1.41903], [0]), ('RY', [0.96707], [1]), ('CNOT', [], [2, 3]), ('RX', [-1.56931], [3]), ('RY', [1.36053], [0]), ('CNOT', [], [1, 2]), ('RX', [-0.47545], [2]), ('RY', [-0.88239], [3]), ('CNOT', [], [0, 1]), ('RX', [0.3288], [1]), ('RY', [0.30984], [2]), ('CNOT', [], [3, 0]), ('RX', [0.67604], [0]), ('RY', [1.12478], [1]), ('CNOT', [], [2, 3]), ('RX', [0.61169], [3]), ('RY', [-1.9913], [0]), ('CNOT', [], [1, 2]), ('RX', [-0.98907], [2]), ('RY', [-0.54468], [3]), ('CNOT', [], [0, 1]), ('RX', [0.60439], [1]), ('RY', [-1.06424], [2]), ('CNOT', [], [3, 0]), ('RX', [-1.32414], [0]), ('RY', [0.93059], [1]), ('CNOT', [], [2, 3]), ('RX', [-0.50066], [3]), ('RY', [0.72635], [0]), ('CNOT', [], [1, 2]), ('RX', [0.60901], [2]), ('RY', [-1.01711], [3]), ('CNOT', [], [0, 1]), ('RX', [1.71382], [1]), ('RY', [0.46764], [2]), ('CNOT', [], [3, 0]), ('RX', [0.66111], [0]), ('RY', [-1.37507], [1]), ('RY', [1.37507], [1]), ('RX', [-0.66111], [0]), ('CNOT', [], [3, 0]), ('RY', [-0.46764], [2]), ('RX', [-1.71382], [1]), ('CNOT', [], [0, 1]), ('RY', [1.01711], [3]), ('RX', [-0.60901], [2]), ('CNOT', [], [1, 2]), ('RY', [-0.72635], [0]), ('RX', [0.50066], [3]), ('CNOT', [], [2, 3]), ('RY', [-0.93059], [1]), ('RX', [1.32414], [0]), ('CNOT', [], [3, 0]), ('RY', [1.06424], [2]), ('RX', [-0.60439], [1]), ('CNOT', [], [0, 1]), ('RY', [0.54468], [3]), ('RX', [0.98907], [2]), ('CNOT', [], [1, 2]), ('RY', [1.9913], [0]), ('RX', [-0.61169], [3]), ('CNOT', [], [2, 3]), ('RY', [-1.12478], [1]), ('RX', [-0.67604], [0]), ('CNOT', [], [3, 0]), ('RY', [-0.30984], [2]), ('RX', [-0.3288], [1]), ('CNOT', [], [0, 1]), ('RY', [0.88239], [3]), ('RX', [0.47545], [2]), ('CNOT', [], [1, 2]), ('RY', [-1.36053], [0]), ('RX', [1.56931], [3]), ('CNOT', [], [2, 3]), ('RY', [-0.96707], [1]), ('RX', [-1.41903], [0]), ('CNOT', [], [3, 0]), ('RY', [1.22694], [2]), ('RX', [-0.44249], [1]), ('CNOT', [], [0, 1]), ('RY', [0.33702], [3]), ('RX', [-0.84919], [2]), ('CNOT', [], [1, 2]), ('RY', [-0.40748], [0]), ('RX', [-0.37731], [3]), ('CNOT', [], [2, 3]), ('RY', [-0.79024], [1]), ('RX', [-1.97264], [0])]
MEAS = ('expval', [('Z', 0), ('Z', 3)])

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    return float(be.run_qubit(N_WIRES, OPS, MEAS))


def test_case(backend=None, adapter_path=None):
    actual = evaluate(backend=backend, adapter_path=adapter_path)
    assert np.isfinite(actual), f"{TEST_ID}: non-finite output {actual}"
    assert np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL), (
        f"{TEST_ID} failed: actual={actual:.10f}, expected={EXPECTED:.10f}, err={abs(actual-EXPECTED):.3e}"
    )


if __name__ == "__main__":
    be_name = sys.argv[1] if len(sys.argv) > 1 else None
    t_s = time.perf_counter()
    actual = evaluate(backend=be_name)
    dt_ms = (time.perf_counter() - t_s) * 1000.0
    ok = bool(np.isfinite(actual) and np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL))
    print(f"[{'PASS' if ok else 'FAIL'}] {TEST_ID} ({SCALE_TAG}) | actual={actual:.8f} | expected={EXPECTED:.8f} | {dt_ms:.2f} ms")
    sys.exit(0 if ok else 1)
