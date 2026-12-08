"""
Stage 2 Test ID : S2_SVA_016
Pillar          : invariants
Domain          : dv_loqc
Scale / Tag     : loqc_sum1_4m_2p
Description     : DV LOQC exhaustive Fock-sector probability conservation sum(P) = 1.0 (4 modes, 2 photons, 10 states).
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

TEST_ID = 'S2_SVA_016'
PILLAR = 'invariants'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'loqc_sum1_4m_2p'
EXPECTED = 1.0000000002
RTOL = 1e-05
ATOL = 1e-06

N_MODES = 4
COMPONENTS = [('Unitary', [[[0.0991332928, -0.6066507198, 0.0763943814, 0.584931195], [0.5853688258, 0.0902794459, -0.6245363955, -0.1495243835], [0.0235860684, -0.3704247083, -0.2781869005, -0.1649109768], [-0.6377898575, 0.3797553828, -0.4020984882, 0.2764709123]], [[-0.2824335727, -0.3228686539, -0.2154176467, 0.2091631825], [-0.1675770628, -0.0697463462, -0.4279136075, -0.1439896826], [0.3601815409, 0.4544844035, -0.0157397507, 0.6489307327], [0.0510116245, -0.1634965353, -0.3678103937, 0.2151111313]]], [0, 1, 2, 3])]
INPUT_STATE = [1, 0, 1, 0]
ALL_OUTPUTS = [[0, 0, 0, 2], [0, 0, 1, 1], [0, 0, 2, 0], [0, 1, 0, 1], [0, 1, 1, 0], [0, 2, 0, 0], [1, 0, 0, 1], [1, 0, 1, 0], [1, 1, 0, 0], [2, 0, 0, 0]]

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
