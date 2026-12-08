"""
Stage 2 Test ID : S2_SCALE_011
Pillar          : scaling
Domain          : cv_gaussian
Scale / Tag     : scale_cvg_16m
Description     : 16-mode photonic Gaussian Clements mesh scaling benchmark (63 optical ops, 32x32 covariance).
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

TEST_ID = 'S2_SCALE_011'
PILLAR = 'scaling'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'scale_cvg_16m'
EXPECTED = 1.0000000000
RTOL = 0.0001
ATOL = 1e-06

N_MODES = 16
OPS = [('Displacement', [0.1568, -2.2143], [0]), ('Squeezing', [0.15, -0.8749], [0]), ('Displacement', [0.122, -2.3847], [1]), ('Squeezing', [0.173, 0.9766], [1]), ('Displacement', [0.4698, 0.362], [2]), ('Squeezing', [0.1106, -2.6366], [2]), ('Displacement', [0.4108, -3.1315], [3]), ('Squeezing', [0.3101, 1.485], [3]), ('Displacement', [0.1979, -0.8752], [4]), ('Squeezing', [0.1187, -2.0227], [4]), ('Displacement', [0.3914, 0.0711], [5]), ('Squeezing', [0.2761, 2.2138], [5]), ('Displacement', [0.345, 0.7331], [6]), ('Squeezing', [0.3164, -2.9065], [6]), ('Displacement', [0.1037, 0.555], [7]), ('Squeezing', [0.1552, -0.1475], [7]), ('Displacement', [0.3767, -0.3369], [8]), ('Squeezing', [0.1703, -2.6268], [8]), ('Displacement', [0.2647, -2.8269], [9]), ('Squeezing', [0.2395, -2.6918], [9]), ('Displacement', [0.2696, -0.8979], [10]), ('Squeezing', [0.2574, -1.4328], [10]), ('Displacement', [0.3123, -0.1122], [11]), ('Squeezing', [0.3175, -1.26], [11]), ('Displacement', [0.1657, 1.5196], [12]), ('Squeezing', [0.0776, 2.6828], [12]), ('Displacement', [0.2639, -1.0733], [13]), ('Squeezing', [0.2648, 2.9889], [13]), ('Displacement', [0.2847, -1.5115], [14]), ('Squeezing', [0.1685, -1.6436], [14]), ('Displacement', [0.4139, 1.5073], [15]), ('Squeezing', [0.0649, -3.0535], [15]), ('Beamsplitter', [1.1761, 1.8001], [0, 1]), ('Beamsplitter', [0.4309, 1.3856], [2, 3]), ('Beamsplitter', [0.5789, 1.3599], [4, 5]), ('Beamsplitter', [0.2169, 1.3902], [6, 7]), ('Beamsplitter', [0.773, -2.8176], [8, 9]), ('Beamsplitter', [1.0293, -1.0768], [10, 11]), ('Beamsplitter', [0.9361, -2.8997], [12, 13]), ('Beamsplitter', [0.2989, 2.0389], [14, 15]), ('Beamsplitter', [1.1124, 1.3946], [1, 2]), ('Beamsplitter', [0.3576, -2.6349], [3, 4]), ('Beamsplitter', [0.8416, 0.1089], [5, 6]), ('Beamsplitter', [0.3236, -1.7421], [7, 8]), ('Beamsplitter', [0.3213, -1.0292], [9, 10]), ('Beamsplitter', [1.0265, 2.8367], [11, 12]), ('Beamsplitter', [1.0558, 0.5622], [13, 14]), ('Beamsplitter', [0.252, -1.1052], [0, 1]), ('Beamsplitter', [0.9834, -1.3713], [2, 3]), ('Beamsplitter', [0.602, 2.6748], [4, 5]), ('Beamsplitter', [0.1144, 0.4435], [6, 7]), ('Beamsplitter', [1.2316, -1.3746], [8, 9]), ('Beamsplitter', [0.7722, 1.6609], [10, 11]), ('Beamsplitter', [0.3799, 1.2163], [12, 13]), ('Beamsplitter', [0.147, -2.1271], [14, 15]), ('Beamsplitter', [0.8332, 1.9782], [1, 2]), ('Beamsplitter', [0.3485, -0.3558], [3, 4]), ('Beamsplitter', [0.8932, 1.5797], [5, 6]), ('Beamsplitter', [0.681, -2.2564], [7, 8]), ('Beamsplitter', [1.2923, 1.036], [9, 10]), ('Beamsplitter', [0.8856, -0.097], [11, 12]), ('Beamsplitter', [0.5964, -2.912], [13, 14]), ('TwoModeSqueezing', [0.25, 0.4], [0, 15])]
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
