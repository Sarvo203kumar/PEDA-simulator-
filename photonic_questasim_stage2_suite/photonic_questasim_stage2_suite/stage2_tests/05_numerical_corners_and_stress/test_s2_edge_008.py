"""
Stage 2 Test ID : S2_EDGE_008
Pillar          : corners
Domain          : cv_gaussian
Scale / Tag     : edge_deep120_cvg_1
Description     : 120-gate deep 6-mode CV Gaussian U^dag U = I symplectic drift test.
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

TEST_ID = 'S2_EDGE_008'
PILLAR = 'corners'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'edge_deep120_cvg_1'
EXPECTED = 1.0000000000
RTOL = 0.0001
ATOL = 1e-05

N_MODES = 6
OPS = [('Displacement', [0.18391, 1.0694], [0]), ('Rotation', [2.95544], [1]), ('Beamsplitter', [0.58432, -0.39091], [2, 3]), ('Displacement', [0.1355, -0.57101], [3]), ('Rotation', [0.31889], [4]), ('Beamsplitter', [0.60875, -1.77693], [0, 1]), ('Displacement', [0.19041, 0.38606], [1]), ('Rotation', [-2.08599], [2]), ('Beamsplitter', [0.51149, 0.64415], [3, 4]), ('Displacement', [0.20282, -0.26689], [4]), ('Rotation', [-0.14774], [0]), ('Beamsplitter', [0.29846, -2.2911], [1, 2]), ('Displacement', [0.16224, 0.54065], [2]), ('Rotation', [-2.6536], [3]), ('Beamsplitter', [0.42748, -0.49142], [4, 5]), ('Displacement', [0.05285, -2.56612], [0]), ('Rotation', [-2.3874], [1]), ('Beamsplitter', [0.43374, -2.86501], [2, 3]), ('Displacement', [0.1686, 1.43137], [3]), ('Rotation', [-1.24923], [4]), ('Beamsplitter', [0.15431, 0.99089], [0, 1]), ('Displacement', [0.15525, 1.09278], [1]), ('Rotation', [-2.48903], [2]), ('Beamsplitter', [0.13011, -0.24963], [3, 4]), ('Displacement', [0.1665, 1.13837], [4]), ('Rotation', [2.55912], [0]), ('Beamsplitter', [0.71347, 0.687], [1, 2]), ('Displacement', [0.06081, -2.65003], [2]), ('Rotation', [-1.00795], [3]), ('Beamsplitter', [0.73446, 0.9475], [4, 5]), ('Displacement', [0.07184, 0.16241], [0]), ('Rotation', [-1.93684], [1]), ('Beamsplitter', [0.71414, -2.25025], [2, 3]), ('Displacement', [0.06062, 0.33482], [3]), ('Rotation', [-1.00882], [4]), ('Beamsplitter', [0.76372, -0.69774], [0, 1]), ('Displacement', [0.07671, 2.9971], [1]), ('Rotation', [0.22011], [2]), ('Beamsplitter', [0.4887, 2.36785], [3, 4]), ('Displacement', [0.11876, 0.92783], [4]), ('Rotation', [3.10595], [0]), ('Beamsplitter', [0.35873, 2.94937], [1, 2]), ('Displacement', [0.0956, 3.11372], [2]), ('Rotation', [-0.94071], [3]), ('Beamsplitter', [0.73977, -0.11607], [4, 5]), ('Displacement', [0.07242, 0.36836], [0]), ('Rotation', [-1.28489], [1]), ('Beamsplitter', [0.44201, -1.40997], [2, 3]), ('Displacement', [0.13649, -0.11938], [3]), ('Rotation', [2.19139], [4]), ('Beamsplitter', [0.69265, 1.68109], [0, 1]), ('Displacement', [0.18086, -2.66695], [1]), ('Rotation', [-0.63238], [2]), ('Beamsplitter', [0.37423, -2.77484], [3, 4]), ('Displacement', [0.17822, -0.44776], [4]), ('Rotation', [2.02765], [0]), ('Beamsplitter', [0.24078, -0.58706], [1, 2]), ('Displacement', [0.15587, -1.07467], [2]), ('Rotation', [1.06479], [3]), ('Beamsplitter', [0.71916, -2.6922], [4, 5]), ('Beamsplitter', [-0.71916, -2.6922], [4, 5]), ('Rotation', [-1.06479], [3]), ('Displacement', [-0.15587, -1.07467], [2]), ('Beamsplitter', [-0.24078, -0.58706], [1, 2]), ('Rotation', [-2.02765], [0]), ('Displacement', [-0.17822, -0.44776], [4]), ('Beamsplitter', [-0.37423, -2.77484], [3, 4]), ('Rotation', [0.63238], [2]), ('Displacement', [-0.18086, -2.66695], [1]), ('Beamsplitter', [-0.69265, 1.68109], [0, 1]), ('Rotation', [-2.19139], [4]), ('Displacement', [-0.13649, -0.11938], [3]), ('Beamsplitter', [-0.44201, -1.40997], [2, 3]), ('Rotation', [1.28489], [1]), ('Displacement', [-0.07242, 0.36836], [0]), ('Beamsplitter', [-0.73977, -0.11607], [4, 5]), ('Rotation', [0.94071], [3]), ('Displacement', [-0.0956, 3.11372], [2]), ('Beamsplitter', [-0.35873, 2.94937], [1, 2]), ('Rotation', [-3.10595], [0]), ('Displacement', [-0.11876, 0.92783], [4]), ('Beamsplitter', [-0.4887, 2.36785], [3, 4]), ('Rotation', [-0.22011], [2]), ('Displacement', [-0.07671, 2.9971], [1]), ('Beamsplitter', [-0.76372, -0.69774], [0, 1]), ('Rotation', [1.00882], [4]), ('Displacement', [-0.06062, 0.33482], [3]), ('Beamsplitter', [-0.71414, -2.25025], [2, 3]), ('Rotation', [1.93684], [1]), ('Displacement', [-0.07184, 0.16241], [0]), ('Beamsplitter', [-0.73446, 0.9475], [4, 5]), ('Rotation', [1.00795], [3]), ('Displacement', [-0.06081, -2.65003], [2]), ('Beamsplitter', [-0.71347, 0.687], [1, 2]), ('Rotation', [-2.55912], [0]), ('Displacement', [-0.1665, 1.13837], [4]), ('Beamsplitter', [-0.13011, -0.24963], [3, 4]), ('Rotation', [2.48903], [2]), ('Displacement', [-0.15525, 1.09278], [1]), ('Beamsplitter', [-0.15431, 0.99089], [0, 1]), ('Rotation', [1.24923], [4]), ('Displacement', [-0.1686, 1.43137], [3]), ('Beamsplitter', [-0.43374, -2.86501], [2, 3]), ('Rotation', [2.3874], [1]), ('Displacement', [-0.05285, -2.56612], [0]), ('Beamsplitter', [-0.42748, -0.49142], [4, 5]), ('Rotation', [2.6536], [3]), ('Displacement', [-0.16224, 0.54065], [2]), ('Beamsplitter', [-0.29846, -2.2911], [1, 2]), ('Rotation', [0.14774], [0]), ('Displacement', [-0.20282, -0.26689], [4]), ('Beamsplitter', [-0.51149, 0.64415], [3, 4]), ('Rotation', [2.08599], [2]), ('Displacement', [-0.19041, 0.38606], [1]), ('Beamsplitter', [-0.60875, -1.77693], [0, 1]), ('Rotation', [-0.31889], [4]), ('Displacement', [-0.1355, -0.57101], [3]), ('Beamsplitter', [-0.58432, -0.39091], [2, 3]), ('Rotation', [-2.95544], [1]), ('Displacement', [-0.18391, 1.0694], [0])]
MEAS = ('var_X', 0)

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    return float(be.run_cv_gaussian(N_MODES, OPS, MEAS))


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
