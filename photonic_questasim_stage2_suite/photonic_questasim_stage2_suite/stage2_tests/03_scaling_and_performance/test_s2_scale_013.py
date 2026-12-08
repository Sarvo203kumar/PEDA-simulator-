"""
Stage 2 Test ID : S2_SCALE_013
Pillar          : scaling
Domain          : cv_gaussian
Scale / Tag     : scale_cvg_32m
Description     : 32-mode photonic Gaussian Clements mesh scaling benchmark (127 optical ops, 64x64 covariance).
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

TEST_ID = 'S2_SCALE_013'
PILLAR = 'scaling'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'scale_cvg_32m'
EXPECTED = 1.0000000000
RTOL = 0.0001
ATOL = 1e-06

N_MODES = 32
OPS = [('Displacement', [0.2891, 0.5163], [0]), ('Squeezing', [0.1967, -2.9308], [0]), ('Displacement', [0.3173, 0.29], [1]), ('Squeezing', [0.1199, -1.1642], [1]), ('Displacement', [0.3307, 3.0919], [2]), ('Squeezing', [0.1487, 2.0959], [2]), ('Displacement', [0.4714, 1.9842], [3]), ('Squeezing', [0.1556, -0.5513], [3]), ('Displacement', [0.3934, -0.5318], [4]), ('Squeezing', [0.2341, -2.1459], [4]), ('Displacement', [0.3781, 1.7604], [5]), ('Squeezing', [0.3132, -3.0721], [5]), ('Displacement', [0.2143, 0.4992], [6]), ('Squeezing', [0.2025, 0.7383], [6]), ('Displacement', [0.3845, -2.0737], [7]), ('Squeezing', [0.071, 1.3863], [7]), ('Displacement', [0.2582, 0.5624], [8]), ('Squeezing', [0.1735, -1.5376], [8]), ('Displacement', [0.3434, 2.9732], [9]), ('Squeezing', [0.1677, -1.4946], [9]), ('Displacement', [0.1081, 0.2815], [10]), ('Squeezing', [0.0935, -2.3807], [10]), ('Displacement', [0.1232, 1.0257], [11]), ('Squeezing', [0.0893, 2.1064], [11]), ('Displacement', [0.3899, 0.0616], [12]), ('Squeezing', [0.2301, 0.1335], [12]), ('Displacement', [0.3031, -2.1494], [13]), ('Squeezing', [0.3414, 1.5563], [13]), ('Displacement', [0.1631, -1.5255], [14]), ('Squeezing', [0.3219, 2.2251], [14]), ('Displacement', [0.2642, 1.8682], [15]), ('Squeezing', [0.3275, -2.4147], [15]), ('Displacement', [0.2198, -1.5792], [16]), ('Squeezing', [0.1382, -0.232], [16]), ('Displacement', [0.1625, 2.5082], [17]), ('Squeezing', [0.2059, -2.5653], [17]), ('Displacement', [0.1089, 0.3339], [18]), ('Squeezing', [0.1256, -0.9961], [18]), ('Displacement', [0.1276, -1.2869], [19]), ('Squeezing', [0.3369, 1.7612], [19]), ('Displacement', [0.2712, 2.6992], [20]), ('Squeezing', [0.3315, 3.0589], [20]), ('Displacement', [0.4416, 2.3266], [21]), ('Squeezing', [0.3122, -1.046], [21]), ('Displacement', [0.2641, 0.4505], [22]), ('Squeezing', [0.1953, 0.6011], [22]), ('Displacement', [0.1787, 0.3585], [23]), ('Squeezing', [0.1346, -3.0388], [23]), ('Displacement', [0.1538, 2.3522], [24]), ('Squeezing', [0.215, -0.4864], [24]), ('Displacement', [0.3533, 2.5792], [25]), ('Squeezing', [0.2409, -2.6469], [25]), ('Displacement', [0.1565, 0.4099], [26]), ('Squeezing', [0.1761, 2.2367], [26]), ('Displacement', [0.3413, 0.1936], [27]), ('Squeezing', [0.2279, 1.588], [27]), ('Displacement', [0.4909, -0.9235], [28]), ('Squeezing', [0.1264, 2.7888], [28]), ('Displacement', [0.1358, 1.3285], [29]), ('Squeezing', [0.0524, -1.3954], [29]), ('Displacement', [0.2776, -1.709], [30]), ('Squeezing', [0.3267, -1.885], [30]), ('Displacement', [0.2617, 2.9802], [31]), ('Squeezing', [0.2709, 2.5576], [31]), ('Beamsplitter', [0.3187, 1.8016], [0, 1]), ('Beamsplitter', [0.3596, 1.9437], [2, 3]), ('Beamsplitter', [0.6408, -2.7968], [4, 5]), ('Beamsplitter', [0.916, 1.5693], [6, 7]), ('Beamsplitter', [0.2255, -1.7827], [8, 9]), ('Beamsplitter', [0.9543, -0.7373], [10, 11]), ('Beamsplitter', [0.3143, -2.2969], [12, 13]), ('Beamsplitter', [1.0039, -0.4694], [14, 15]), ('Beamsplitter', [1.219, 0.9687], [16, 17]), ('Beamsplitter', [0.7361, 1.1052], [18, 19]), ('Beamsplitter', [0.5732, -2.4108], [20, 21]), ('Beamsplitter', [0.3738, -1.0264], [22, 23]), ('Beamsplitter', [0.2167, -2.2773], [24, 25]), ('Beamsplitter', [0.767, 1.7348], [26, 27]), ('Beamsplitter', [0.1516, -2.7971], [28, 29]), ('Beamsplitter', [0.1, 2.2975], [30, 31]), ('Beamsplitter', [0.9618, 0.7838], [1, 2]), ('Beamsplitter', [0.4098, -1.3619], [3, 4]), ('Beamsplitter', [0.7539, -0.9151], [5, 6]), ('Beamsplitter', [0.7637, -1.1061], [7, 8]), ('Beamsplitter', [0.6199, -1.7667], [9, 10]), ('Beamsplitter', [0.6111, 0.7974], [11, 12]), ('Beamsplitter', [0.6425, 0.1743], [13, 14]), ('Beamsplitter', [1.1593, 0.9099], [15, 16]), ('Beamsplitter', [1.2774, 1.3695], [17, 18]), ('Beamsplitter', [0.9481, -0.3036], [19, 20]), ('Beamsplitter', [1.1166, -3.0975], [21, 22]), ('Beamsplitter', [0.4715, 1.0836], [23, 24]), ('Beamsplitter', [0.2792, 1.4289], [25, 26]), ('Beamsplitter', [0.1265, 2.5495], [27, 28]), ('Beamsplitter', [1.2573, -2.7177], [29, 30]), ('Beamsplitter', [1.0445, 0.4372], [0, 1]), ('Beamsplitter', [0.6736, -2.8498], [2, 3]), ('Beamsplitter', [0.6157, 1.3048], [4, 5]), ('Beamsplitter', [0.9323, 1.2829], [6, 7]), ('Beamsplitter', [0.1627, -2.1976], [8, 9]), ('Beamsplitter', [0.5946, -1.4416], [10, 11]), ('Beamsplitter', [0.505, -1.1986], [12, 13]), ('Beamsplitter', [1.0306, 2.0989], [14, 15]), ('Beamsplitter', [0.8003, -2.5696], [16, 17]), ('Beamsplitter', [0.5725, -1.0622], [18, 19]), ('Beamsplitter', [0.6252, 2.3263], [20, 21]), ('Beamsplitter', [1.0988, -0.5445], [22, 23]), ('Beamsplitter', [0.3555, -0.8816], [24, 25]), ('Beamsplitter', [0.482, 2.0376], [26, 27]), ('Beamsplitter', [0.9823, -1.4966], [28, 29]), ('Beamsplitter', [0.6724, 0.3803], [30, 31]), ('Beamsplitter', [0.8196, -0.7812], [1, 2]), ('Beamsplitter', [1.2201, 0.1089], [3, 4]), ('Beamsplitter', [0.5325, -0.5635], [5, 6]), ('Beamsplitter', [1.1151, 1.0578], [7, 8]), ('Beamsplitter', [1.1625, -1.0316], [9, 10]), ('Beamsplitter', [1.0937, -0.8061], [11, 12]), ('Beamsplitter', [0.1912, -2.6009], [13, 14]), ('Beamsplitter', [0.6699, 0.0709], [15, 16]), ('Beamsplitter', [0.2858, -1.9214], [17, 18]), ('Beamsplitter', [0.3829, -2.3532], [19, 20]), ('Beamsplitter', [0.7926, -0.4228], [21, 22]), ('Beamsplitter', [0.5222, 2.0917], [23, 24]), ('Beamsplitter', [0.1965, 0.7673], [25, 26]), ('Beamsplitter', [0.1608, -3.0035], [27, 28]), ('Beamsplitter', [1.0253, -1.5365], [29, 30]), ('TwoModeSqueezing', [0.25, 0.4], [0, 31])]
MEAS = ('purity', None)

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
