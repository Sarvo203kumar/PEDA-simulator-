"""
Stage 2 Test ID : S2_EDGE_010
Pillar          : corners
Domain          : dv_loqc
Scale / Tag     : edge_deep80_loqc
Description     : 80-component deep 4-mode DV LOQC U^dag U = I multi-photon fidelity test.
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

TEST_ID = 'S2_EDGE_010'
PILLAR = 'corners'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'edge_deep80_loqc'
EXPECTED = 1.0000000000
RTOL = 0.0001
ATOL = 1e-05

N_MODES = 4
COMPONENTS = [('PS', [-1.97582], [0]), ('BS', [0.36725], [1, 2]), ('PS', [-1.73563], [2]), ('BS', [1.95061], [0, 1]), ('PS', [-2.84398], [1]), ('BS', [0.11908], [2, 3]), ('PS', [-3.07711], [0]), ('BS', [2.05446], [1, 2]), ('PS', [0.71748], [2]), ('BS', [2.16028], [0, 1]), ('PS', [-0.30119], [1]), ('BS', [1.15151], [2, 3]), ('PS', [-0.65373], [0]), ('BS', [1.67491], [1, 2]), ('PS', [0.84926], [2]), ('BS', [0.96093], [0, 1]), ('PS', [0.79734], [1]), ('BS', [2.12522], [2, 3]), ('PS', [3.0324], [0]), ('BS', [0.54149], [1, 2]), ('PS', [1.90923], [2]), ('BS', [0.85316], [0, 1]), ('PS', [1.67167], [1]), ('BS', [2.03065], [2, 3]), ('PS', [-2.30615], [0]), ('BS', [2.16228], [1, 2]), ('PS', [-0.2627], [2]), ('BS', [0.22195], [0, 1]), ('PS', [-2.15805], [1]), ('BS', [1.58896], [2, 3]), ('PS', [1.12572], [0]), ('BS', [0.59465], [1, 2]), ('PS', [1.18861], [2]), ('BS', [0.82951], [0, 1]), ('PS', [0.70918], [1]), ('BS', [0.33462], [2, 3]), ('PS', [-0.09348], [0]), ('BS', [0.8574], [1, 2]), ('PS', [-1.78545], [2]), ('BS', [0.40664], [0, 1]), ('BS', [-0.40664], [0, 1]), ('PS', [1.78545], [2]), ('BS', [-0.8574], [1, 2]), ('PS', [0.09348], [0]), ('BS', [-0.33462], [2, 3]), ('PS', [-0.70918], [1]), ('BS', [-0.82951], [0, 1]), ('PS', [-1.18861], [2]), ('BS', [-0.59465], [1, 2]), ('PS', [-1.12572], [0]), ('BS', [-1.58896], [2, 3]), ('PS', [2.15805], [1]), ('BS', [-0.22195], [0, 1]), ('PS', [0.2627], [2]), ('BS', [-2.16228], [1, 2]), ('PS', [2.30615], [0]), ('BS', [-2.03065], [2, 3]), ('PS', [-1.67167], [1]), ('BS', [-0.85316], [0, 1]), ('PS', [-1.90923], [2]), ('BS', [-0.54149], [1, 2]), ('PS', [-3.0324], [0]), ('BS', [-2.12522], [2, 3]), ('PS', [-0.79734], [1]), ('BS', [-0.96093], [0, 1]), ('PS', [-0.84926], [2]), ('BS', [-1.67491], [1, 2]), ('PS', [0.65373], [0]), ('BS', [-1.15151], [2, 3]), ('PS', [0.30119], [1]), ('BS', [-2.16028], [0, 1]), ('PS', [-0.71748], [2]), ('BS', [-2.05446], [1, 2]), ('PS', [3.07711], [0]), ('BS', [-0.11908], [2, 3]), ('PS', [2.84398], [1]), ('BS', [-1.95061], [0, 1]), ('PS', [1.73563], [2]), ('BS', [-0.36725], [1, 2]), ('PS', [1.97582], [0])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    return float(be.run_dv_loqc(N_MODES, COMPONENTS, [1, 1, 0, 0], [1, 1, 0, 0]))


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
