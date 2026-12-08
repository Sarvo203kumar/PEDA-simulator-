"""
Stage 3 Test ID : S3_TRAIN_003
Pillar          : variational_training
Domain          : qubit
Scale / Tag     : gradvec_qubit_8q_24p
Sim Calls       : 48
Description     : 8-qubit variational circuit full 24-parameter gradient vector L2 norm (48 evals).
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

TEST_ID = 'S3_TRAIN_003'
PILLAR = 'variational_training'
DOMAIN = 'qubit'
SCALE_TAG = 'gradvec_qubit_8q_24p'
SIM_CALLS = 48
EXPECTED = 0.0904188197
RTOL = 0.0001
ATOL = 1e-05

N_WIRES = 8
N_LAYERS = 3
THETA = [0.9068, -1.5046, 1.4752, -0.2272, 0.5878, 0.9133, 1.5968, -1.4584, 0.6503, -1.8388, -1.4057, -0.1892, 0.6357, 1.9924, -1.0288, -1.4046, 1.5625, 0.0212, 0.6158, 0.2134, 0.8839, -1.7177, 0.5365, 0.981]
MEAS = ('hamiltonian', [(0.5, [('Z', 0), ('Z', 7)]), (-0.4, [('X', 1), ('Z', 2)]), (0.3, [('Z', 4)])])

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
