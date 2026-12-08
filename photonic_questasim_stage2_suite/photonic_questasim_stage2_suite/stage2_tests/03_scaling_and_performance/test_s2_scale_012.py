"""
Stage 2 Test ID : S2_SCALE_012
Pillar          : scaling
Domain          : cv_gaussian
Scale / Tag     : scale_cvg_24m
Description     : 24-mode photonic Gaussian Clements mesh scaling benchmark (95 optical ops, 48x48 covariance).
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

TEST_ID = 'S2_SCALE_012'
PILLAR = 'scaling'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'scale_cvg_24m'
EXPECTED = 0.1401847952
RTOL = 0.0001
ATOL = 1e-06

N_MODES = 24
OPS = [('Displacement', [0.1025, 2.2787], [0]), ('Squeezing', [0.0978, -0.5908], [0]), ('Displacement', [0.3048, 0.5717], [1]), ('Squeezing', [0.07, 3.0978], [1]), ('Displacement', [0.3117, -0.4956], [2]), ('Squeezing', [0.1195, -2.0543], [2]), ('Displacement', [0.2586, -2.2916], [3]), ('Squeezing', [0.325, 0.1434], [3]), ('Displacement', [0.1128, -0.4024], [4]), ('Squeezing', [0.2017, -0.6637], [4]), ('Displacement', [0.3369, 1.4583], [5]), ('Squeezing', [0.1268, -1.7533], [5]), ('Displacement', [0.4192, 1.1524], [6]), ('Squeezing', [0.0711, 2.3838], [6]), ('Displacement', [0.334, -2.6046], [7]), ('Squeezing', [0.2319, -2.9723], [7]), ('Displacement', [0.2176, 1.1029], [8]), ('Squeezing', [0.2246, -0.3672], [8]), ('Displacement', [0.1103, -0.363], [9]), ('Squeezing', [0.1246, -0.8321], [9]), ('Displacement', [0.4208, -2.6332], [10]), ('Squeezing', [0.1373, 0.9129], [10]), ('Displacement', [0.2716, 2.7617], [11]), ('Squeezing', [0.1729, 1.3399], [11]), ('Displacement', [0.208, 0.5073], [12]), ('Squeezing', [0.2615, -0.3754], [12]), ('Displacement', [0.1939, -1.8404], [13]), ('Squeezing', [0.0688, -1.8066], [13]), ('Displacement', [0.175, 2.5026], [14]), ('Squeezing', [0.0915, 2.469], [14]), ('Displacement', [0.4542, 0.4246], [15]), ('Squeezing', [0.233, 2.6736], [15]), ('Displacement', [0.3004, 0.7342], [16]), ('Squeezing', [0.2591, -0.7138], [16]), ('Displacement', [0.4198, -1.1931], [17]), ('Squeezing', [0.3266, -1.5418], [17]), ('Displacement', [0.4016, 2.7427], [18]), ('Squeezing', [0.0787, 1.8109], [18]), ('Displacement', [0.2499, 0.4332], [19]), ('Squeezing', [0.0797, -1.4054], [19]), ('Displacement', [0.4159, -0.2035], [20]), ('Squeezing', [0.3048, -2.2782], [20]), ('Displacement', [0.2596, -1.3873], [21]), ('Squeezing', [0.1917, 2.8473], [21]), ('Displacement', [0.3095, 1.589], [22]), ('Squeezing', [0.1996, 1.6197], [22]), ('Displacement', [0.4162, -0.3436], [23]), ('Squeezing', [0.1612, 0.7526], [23]), ('Beamsplitter', [0.8237, 0.5154], [0, 1]), ('Beamsplitter', [0.229, 1.3979], [2, 3]), ('Beamsplitter', [0.4558, 1.5716], [4, 5]), ('Beamsplitter', [0.8337, -1.2485], [6, 7]), ('Beamsplitter', [0.8304, -1.2352], [8, 9]), ('Beamsplitter', [0.488, 1.8704], [10, 11]), ('Beamsplitter', [0.9386, -1.3302], [12, 13]), ('Beamsplitter', [0.2573, -1.3641], [14, 15]), ('Beamsplitter', [0.1511, -0.3904], [16, 17]), ('Beamsplitter', [1.1388, -1.7186], [18, 19]), ('Beamsplitter', [0.3172, -0.0708], [20, 21]), ('Beamsplitter', [0.5336, 1.5851], [22, 23]), ('Beamsplitter', [0.59, -2.1089], [1, 2]), ('Beamsplitter', [1.0173, -0.3787], [3, 4]), ('Beamsplitter', [0.9671, -2.1683], [5, 6]), ('Beamsplitter', [0.7839, 0.5687], [7, 8]), ('Beamsplitter', [1.13, 0.8366], [9, 10]), ('Beamsplitter', [0.8786, 1.8664], [11, 12]), ('Beamsplitter', [0.7393, -0.0797], [13, 14]), ('Beamsplitter', [0.8323, 0.8523], [15, 16]), ('Beamsplitter', [0.987, 1.9608], [17, 18]), ('Beamsplitter', [0.4332, -1.0167], [19, 20]), ('Beamsplitter', [0.5147, -0.3093], [21, 22]), ('Beamsplitter', [0.1745, -1.2773], [0, 1]), ('Beamsplitter', [0.3057, -2.2645], [2, 3]), ('Beamsplitter', [0.6408, 2.2354], [4, 5]), ('Beamsplitter', [1.1218, 2.8132], [6, 7]), ('Beamsplitter', [0.8326, -0.3687], [8, 9]), ('Beamsplitter', [0.2925, -1.333], [10, 11]), ('Beamsplitter', [0.4252, 0.9658], [12, 13]), ('Beamsplitter', [0.5735, 2.8527], [14, 15]), ('Beamsplitter', [0.9966, -1.3623], [16, 17]), ('Beamsplitter', [0.2965, -1.0884], [18, 19]), ('Beamsplitter', [0.7474, -0.0617], [20, 21]), ('Beamsplitter', [0.8964, 2.4469], [22, 23]), ('Beamsplitter', [0.6333, -1.6764], [1, 2]), ('Beamsplitter', [0.2229, -0.8706], [3, 4]), ('Beamsplitter', [0.3924, 0.283], [5, 6]), ('Beamsplitter', [0.2131, 0.482], [7, 8]), ('Beamsplitter', [1.0491, -0.4131], [9, 10]), ('Beamsplitter', [0.3414, -2.1807], [11, 12]), ('Beamsplitter', [0.9925, 1.1993], [13, 14]), ('Beamsplitter', [0.2908, -1.6911], [15, 16]), ('Beamsplitter', [0.5407, 0.716], [17, 18]), ('Beamsplitter', [1.0463, -2.5333], [19, 20]), ('Beamsplitter', [0.4776, 1.7605], [21, 22]), ('TwoModeSqueezing', [0.25, 0.4], [0, 23])]
MEAS = ('mean_photon', 23)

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
