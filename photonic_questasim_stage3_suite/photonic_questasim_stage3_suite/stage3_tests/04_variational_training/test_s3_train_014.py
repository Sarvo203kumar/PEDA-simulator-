"""
Stage 3 Test ID : S3_TRAIN_014
Pillar          : variational_training
Domain          : qubit
Scale / Tag     : train_loop_qubit_vqe_4q
Sim Calls       : 66
Description     : 4-qubit Transverse-Field Ising VQE closed-loop 8-step gradient descent convergence.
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

TEST_ID = 'S3_TRAIN_014'
PILLAR = 'variational_training'
DOMAIN = 'qubit'
SCALE_TAG = 'train_loop_qubit_vqe_4q'
SIM_CALLS = 66
EXPECTED = -2.8170348786
RTOL = 0.0001
ATOL = 1e-05

N_WIRES = 4
TH0 = [0.6, 0.8, 1.0, 1.2000000000000002]
HAM = [(0.7, [('Z', 0), ('Z', 1)]), (0.7, [('Z', 1), ('Z', 2)]), (0.7, [('Z', 2), ('Z', 3)]), (0.7, [('Z', 3), ('Z', 0)]), (-0.5, [('X', 0)]), (-0.5, [('X', 1)]), (-0.5, [('X', 2)]), (-0.5, [('X', 3)])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    th = list(TH0)
    lr = 0.25
    s = math.pi / 2.0
    def ops_of(t):
        return [("RY", [t[w]], [w]) for w in range(N_WIRES)] + [("CNOT", [], [w, w + 1]) for w in range(N_WIRES - 1)]
    e_init = be.run_qubit(N_WIRES, ops_of(th), ("hamiltonian", HAM))
    for _ in range(8):
        g = []
        for j in range(N_WIRES):
            tp = list(th); tp[j] += s
            tm = list(th); tm[j] -= s
            g.append(0.5 * (be.run_qubit(N_WIRES, ops_of(tp), ("hamiltonian", HAM)) - be.run_qubit(N_WIRES, ops_of(tm), ("hamiltonian", HAM))))
        th = [th[j] - lr * g[j] for j in range(N_WIRES)]
    e_fin = be.run_qubit(N_WIRES, ops_of(th), ("hamiltonian", HAM))
    assert e_fin < e_init - 0.1, f"VQE failed to reduce energy: {e_init} -> {e_fin}"
    return float(e_fin)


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
