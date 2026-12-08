"""
Stage 2 Test ID : S2_SCALE_010
Pillar          : scaling
Domain          : cv_gaussian
Scale / Tag     : scale_cvg_12m
Description     : 12-mode photonic Gaussian Clements mesh scaling benchmark (47 optical ops, 24x24 covariance).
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

TEST_ID = 'S2_SCALE_010'
PILLAR = 'scaling'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'scale_cvg_12m'
EXPECTED = 0.1610159478
RTOL = 0.0001
ATOL = 1e-06

N_MODES = 12
OPS = [('Displacement', [0.1455, 1.9143], [0]), ('Squeezing', [0.1753, -1.0693], [0]), ('Displacement', [0.3034, -1.7939], [1]), ('Squeezing', [0.2751, 0.0224], [1]), ('Displacement', [0.2384, 2.1231], [2]), ('Squeezing', [0.1706, 1.2985], [2]), ('Displacement', [0.4762, 1.3272], [3]), ('Squeezing', [0.2871, 1.2382], [3]), ('Displacement', [0.1115, -2.3243], [4]), ('Squeezing', [0.2613, -1.7736], [4]), ('Displacement', [0.3674, -0.0817], [5]), ('Squeezing', [0.1629, 2.2407], [5]), ('Displacement', [0.3109, -1.3378], [6]), ('Squeezing', [0.2114, -0.8689], [6]), ('Displacement', [0.4795, 0.315], [7]), ('Squeezing', [0.2501, 1.7127], [7]), ('Displacement', [0.3361, -0.3447], [8]), ('Squeezing', [0.0654, -2.6578], [8]), ('Displacement', [0.2643, -1.7528], [9]), ('Squeezing', [0.1258, 1.9712], [9]), ('Displacement', [0.1785, -1.8817], [10]), ('Squeezing', [0.1394, 2.306], [10]), ('Displacement', [0.2063, -2.7698], [11]), ('Squeezing', [0.345, 0.3555], [11]), ('Beamsplitter', [0.6708, -2.7676], [0, 1]), ('Beamsplitter', [0.251, 2.0478], [2, 3]), ('Beamsplitter', [1.1003, -1.7623], [4, 5]), ('Beamsplitter', [0.1055, 1.8478], [6, 7]), ('Beamsplitter', [0.3624, 2.0268], [8, 9]), ('Beamsplitter', [0.3503, -1.9076], [10, 11]), ('Beamsplitter', [0.6711, -2.0], [1, 2]), ('Beamsplitter', [0.9741, 0.4488], [3, 4]), ('Beamsplitter', [0.2553, 1.4885], [5, 6]), ('Beamsplitter', [1.1866, -2.5213], [7, 8]), ('Beamsplitter', [0.1208, -0.1251], [9, 10]), ('Beamsplitter', [0.4021, -2.2324], [0, 1]), ('Beamsplitter', [0.8095, -1.698], [2, 3]), ('Beamsplitter', [0.8127, 0.7696], [4, 5]), ('Beamsplitter', [0.3104, 2.1602], [6, 7]), ('Beamsplitter', [0.2248, -0.9562], [8, 9]), ('Beamsplitter', [1.2486, 1.8864], [10, 11]), ('Beamsplitter', [0.3675, 1.6279], [1, 2]), ('Beamsplitter', [0.3456, 1.2388], [3, 4]), ('Beamsplitter', [0.468, 0.379], [5, 6]), ('Beamsplitter', [0.9253, -2.5986], [7, 8]), ('Beamsplitter', [0.5082, -0.1414], [9, 10]), ('TwoModeSqueezing', [0.25, 0.4], [0, 11])]
MEAS = ('mean_photon', 11)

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
