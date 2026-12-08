"""
Stage 2 Test ID : S2_SVA_015
Pillar          : invariants
Domain          : dv_loqc
Scale / Tag     : loqc_sum1_3m_2p
Description     : DV LOQC exhaustive Fock-sector probability conservation sum(P) = 1.0 (3 modes, 2 photons, 6 states).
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

TEST_ID = 'S2_SVA_015'
PILLAR = 'invariants'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'loqc_sum1_3m_2p'
EXPECTED = 1.0000000001
RTOL = 1e-05
ATOL = 1e-06

N_MODES = 3
COMPONENTS = [('Unitary', [[[-0.0334861053, -0.3161265087, -0.4373558356], [0.8799149159, 0.3556660258, -0.2365843192], [-0.4042892173, 0.4291718239, -0.2027240884]], [[0.2100894449, -0.2997224694, 0.7574242212], [-0.0681640809, 0.1487317884, 0.1284982181], [-0.1113316379, 0.6909577054, 0.3484930904]]], [0, 1, 2])]
INPUT_STATE = [1, 1, 0]
ALL_OUTPUTS = [[0, 0, 2], [0, 1, 1], [0, 2, 0], [1, 0, 1], [1, 1, 0], [2, 0, 0]]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    total = 0.0
    for out_s in ALL_OUTPUTS:
        p = be.run_dv_loqc(N_MODES, COMPONENTS, INPUT_STATE, out_s)
        assert p >= -1e-12, f"Negative probability {p} for {out_s}"
        total += p
    return float(total)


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
