"""
Stage 3 Test ID : S3_TRAIN_001
Pillar          : variational_training
Domain          : qubit
Scale / Tag     : gradvec_qubit_6q_12p
Sim Calls       : 24
Description     : 6-qubit variational circuit full 12-parameter gradient vector L2 norm (24 evals).
"""
import math
import os
import sys
import time
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from stage3_adapter_loader import get_backend

TEST_ID = 'S3_TRAIN_001'
PILLAR = 'variational_training'
DOMAIN = 'qubit'
SCALE_TAG = 'gradvec_qubit_6q_12p'
SIM_CALLS = 24
EXPECTED = 0.1015169096
RTOL = 0.0001
ATOL = 1e-05

N_WIRES = 6
N_LAYERS = 2
THETA = [-1.0843, -1.4767, -0.9003, -1.6499, 1.3528, 0.4024, 0.9954, 0.5989, 1.2863, 1.641, -1.0359, -0.8279]
MEAS = ('hamiltonian', [(0.5, [('Z', 0), ('Z', 5)]), (-0.4, [('X', 1), ('Z', 2)]), (0.3, [('Z', 3)])])

def build_ops(th):
    o = []
    idx = 0
    for l in range(N_LAYERS):
        for w in range(N_WIRES):
            o.append(("RY" if l % 2 == 0 else "RX", [th[idx]], [w]))
            idx += 1
        for w in range(N_WIRES - 1):
            o.append(("CNOT", [], [w, w + 1]))
    return o

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    s = math.pi / 2.0
    grads = []
    for j in range(len(THETA)):
        tp = list(THETA); tp[j] += s
        tm = list(THETA); tm[j] -= s
        grads.append(0.5 * (be.run_qubit(N_WIRES, build_ops(tp), MEAS) - be.run_qubit(N_WIRES, build_ops(tm), MEAS)))
    return float(np.linalg.norm(grads))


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
