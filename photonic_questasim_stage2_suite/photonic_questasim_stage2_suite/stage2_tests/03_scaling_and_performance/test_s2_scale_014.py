"""
Stage 2 Test ID : S2_SCALE_014
Pillar          : scaling
Domain          : cv_gaussian
Scale / Tag     : scale_cvg_48m
Description     : 48-mode photonic Gaussian Clements mesh scaling benchmark (191 optical ops, 96x96 covariance).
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

TEST_ID = 'S2_SCALE_014'
PILLAR = 'scaling'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'scale_cvg_48m'
EXPECTED = 1.0000000000
RTOL = 0.0001
ATOL = 1e-06

N_MODES = 48
OPS = [('Displacement', [0.3705, 1.0077], [0]), ('Squeezing', [0.084, 3.0251], [0]), ('Displacement', [0.2027, -0.1512], [1]), ('Squeezing', [0.2573, 0.3619], [1]), ('Displacement', [0.319, 0.2956], [2]), ('Squeezing', [0.3111, -0.4862], [2]), ('Displacement', [0.2507, -0.322], [3]), ('Squeezing', [0.0632, -1.4259], [3]), ('Displacement', [0.143, -1.8241], [4]), ('Squeezing', [0.1365, -0.2852], [4]), ('Displacement', [0.3852, -2.8635], [5]), ('Squeezing', [0.0807, -1.2616], [5]), ('Displacement', [0.1264, 2.7157], [6]), ('Squeezing', [0.1697, -0.2389], [6]), ('Displacement', [0.2354, -1.9025], [7]), ('Squeezing', [0.1183, -2.6483], [7]), ('Displacement', [0.2868, 1.3199], [8]), ('Squeezing', [0.2089, 0.81], [8]), ('Displacement', [0.1335, -1.2539], [9]), ('Squeezing', [0.1322, 0.2346], [9]), ('Displacement', [0.1757, -2.9495], [10]), ('Squeezing', [0.3499, -3.0137], [10]), ('Displacement', [0.4332, -0.6447], [11]), ('Squeezing', [0.0685, 0.8699], [11]), ('Displacement', [0.3124, 0.1161], [12]), ('Squeezing', [0.2655, -1.6592], [12]), ('Displacement', [0.2093, -2.5543], [13]), ('Squeezing', [0.0941, 0.7086], [13]), ('Displacement', [0.1177, -1.9983], [14]), ('Squeezing', [0.2088, 1.4062], [14]), ('Displacement', [0.1551, -1.1647], [15]), ('Squeezing', [0.2457, 2.5674], [15]), ('Displacement', [0.3893, 2.277], [16]), ('Squeezing', [0.1424, 1.5693], [16]), ('Displacement', [0.1835, 0.3398], [17]), ('Squeezing', [0.2069, 0.5981], [17]), ('Displacement', [0.4543, 0.5425], [18]), ('Squeezing', [0.0612, 1.8124], [18]), ('Displacement', [0.2127, -1.6666], [19]), ('Squeezing', [0.1192, 0.8175], [19]), ('Displacement', [0.3538, -2.3495], [20]), ('Squeezing', [0.3205, -0.7883], [20]), ('Displacement', [0.2274, 1.7668], [21]), ('Squeezing', [0.1086, 1.7399], [21]), ('Displacement', [0.4765, 0.0476], [22]), ('Squeezing', [0.189, 1.4309], [22]), ('Displacement', [0.3539, -2.1305], [23]), ('Squeezing', [0.1186, -2.3168], [23]), ('Displacement', [0.4809, -0.7123], [24]), ('Squeezing', [0.2627, -2.9159], [24]), ('Displacement', [0.2162, 2.7611], [25]), ('Squeezing', [0.3445, -0.8474], [25]), ('Displacement', [0.1024, 2.4707], [26]), ('Squeezing', [0.198, -1.7844], [26]), ('Displacement', [0.2274, 2.3493], [27]), ('Squeezing', [0.1575, 2.5221], [27]), ('Displacement', [0.2593, 1.0765], [28]), ('Squeezing', [0.0596, 0.455], [28]), ('Displacement', [0.4081, 1.8277], [29]), ('Squeezing', [0.2649, -2.9093], [29]), ('Displacement', [0.4711, -2.3184], [30]), ('Squeezing', [0.0869, 0.6301], [30]), ('Displacement', [0.3043, 1.2219], [31]), ('Squeezing', [0.2654, -2.7622], [31]), ('Displacement', [0.191, 2.6452], [32]), ('Squeezing', [0.1297, -0.1993], [32]), ('Displacement', [0.4721, -1.715], [33]), ('Squeezing', [0.1967, 0.446], [33]), ('Displacement', [0.2741, -1.9942], [34]), ('Squeezing', [0.2554, 2.7204], [34]), ('Displacement', [0.4621, 2.0163], [35]), ('Squeezing', [0.2684, 0.0208], [35]), ('Displacement', [0.1707, -0.8019], [36]), ('Squeezing', [0.1243, -1.7385], [36]), ('Displacement', [0.2537, 1.7435], [37]), ('Squeezing', [0.3116, -2.9209], [37]), ('Displacement', [0.1569, -0.1908], [38]), ('Squeezing', [0.3494, -2.8039], [38]), ('Displacement', [0.349, -2.5644], [39]), ('Squeezing', [0.0978, 1.3948], [39]), ('Displacement', [0.1359, 2.8383], [40]), ('Squeezing', [0.3175, -2.3765], [40]), ('Displacement', [0.1056, 0.8997], [41]), ('Squeezing', [0.2438, -2.06], [41]), ('Displacement', [0.157, 2.5667], [42]), ('Squeezing', [0.208, -2.6788], [42]), ('Displacement', [0.4367, 1.6347], [43]), ('Squeezing', [0.309, 1.9903], [43]), ('Displacement', [0.3291, 1.7963], [44]), ('Squeezing', [0.3426, -0.8786], [44]), ('Displacement', [0.342, 1.637], [45]), ('Squeezing', [0.11, -0.8698], [45]), ('Displacement', [0.2923, -0.8879], [46]), ('Squeezing', [0.2388, -2.5762], [46]), ('Displacement', [0.4526, -1.9933], [47]), ('Squeezing', [0.1919, -2.2098], [47]), ('Beamsplitter', [0.9467, 1.0657], [0, 1]), ('Beamsplitter', [0.3563, -2.165], [2, 3]), ('Beamsplitter', [1.2677, -1.2072], [4, 5]), ('Beamsplitter', [1.0842, -1.5738], [6, 7]), ('Beamsplitter', [1.1313, 0.7633], [8, 9]), ('Beamsplitter', [0.2182, -1.6405], [10, 11]), ('Beamsplitter', [0.7108, -2.0855], [12, 13]), ('Beamsplitter', [0.2972, 2.34], [14, 15]), ('Beamsplitter', [1.2332, -1.6757], [16, 17]), ('Beamsplitter', [0.7529, 0.1179], [18, 19]), ('Beamsplitter', [0.3821, 2.2745], [20, 21]), ('Beamsplitter', [0.624, -1.8355], [22, 23]), ('Beamsplitter', [0.603, 1.4804], [24, 25]), ('Beamsplitter', [0.5375, -0.4378], [26, 27]), ('Beamsplitter', [0.1357, 0.1638], [28, 29]), ('Beamsplitter', [0.5871, -1.4795], [30, 31]), ('Beamsplitter', [0.5145, -0.281], [32, 33]), ('Beamsplitter', [0.355, 0.2771], [34, 35]), ('Beamsplitter', [0.174, -2.2481], [36, 37]), ('Beamsplitter', [0.2186, 2.2099], [38, 39]), ('Beamsplitter', [0.3761, 0.2642], [40, 41]), ('Beamsplitter', [1.1767, 1.8679], [42, 43]), ('Beamsplitter', [0.3261, -2.2378], [44, 45]), ('Beamsplitter', [0.1843, 1.4731], [46, 47]), ('Beamsplitter', [0.6592, -1.2977], [1, 2]), ('Beamsplitter', [0.977, 1.4075], [3, 4]), ('Beamsplitter', [1.0602, 3.0199], [5, 6]), ('Beamsplitter', [0.2432, 0.2718], [7, 8]), ('Beamsplitter', [0.7574, 1.2604], [9, 10]), ('Beamsplitter', [0.2805, -0.149], [11, 12]), ('Beamsplitter', [0.7248, 1.6222], [13, 14]), ('Beamsplitter', [0.7622, 1.5944], [15, 16]), ('Beamsplitter', [0.6796, -0.3169], [17, 18]), ('Beamsplitter', [0.2408, -0.8783], [19, 20]), ('Beamsplitter', [1.2177, -1.2725], [21, 22]), ('Beamsplitter', [0.2693, 2.1787], [23, 24]), ('Beamsplitter', [0.4357, 0.2082], [25, 26]), ('Beamsplitter', [0.1751, 2.7032], [27, 28]), ('Beamsplitter', [0.6105, -2.1133], [29, 30]), ('Beamsplitter', [0.2362, 2.7164], [31, 32]), ('Beamsplitter', [0.3538, 3.0211], [33, 34]), ('Beamsplitter', [0.9557, -0.578], [35, 36]), ('Beamsplitter', [0.6982, -1.8371], [37, 38]), ('Beamsplitter', [0.8506, -1.9596], [39, 40]), ('Beamsplitter', [0.83, -2.0233], [41, 42]), ('Beamsplitter', [0.5213, -1.1134], [43, 44]), ('Beamsplitter', [0.9606, -1.6749], [45, 46]), ('Beamsplitter', [0.2079, 1.8219], [0, 1]), ('Beamsplitter', [0.6171, -3.1132], [2, 3]), ('Beamsplitter', [0.5785, 1.8252], [4, 5]), ('Beamsplitter', [0.6595, -0.0883], [6, 7]), ('Beamsplitter', [0.8649, -3.0237], [8, 9]), ('Beamsplitter', [1.0298, 2.79], [10, 11]), ('Beamsplitter', [1.2976, 1.7669], [12, 13]), ('Beamsplitter', [1.0657, -0.0377], [14, 15]), ('Beamsplitter', [0.7123, 2.5392], [16, 17]), ('Beamsplitter', [0.4896, 2.9516], [18, 19]), ('Beamsplitter', [1.1815, -2.1745], [20, 21]), ('Beamsplitter', [0.4364, -1.6609], [22, 23]), ('Beamsplitter', [0.6957, 0.8624], [24, 25]), ('Beamsplitter', [0.748, 2.8641], [26, 27]), ('Beamsplitter', [0.8103, -0.1387], [28, 29]), ('Beamsplitter', [0.4903, 0.8611], [30, 31]), ('Beamsplitter', [1.0744, -0.2142], [32, 33]), ('Beamsplitter', [0.5452, -2.0885], [34, 35]), ('Beamsplitter', [0.1067, -1.8024], [36, 37]), ('Beamsplitter', [0.7436, 2.8618], [38, 39]), ('Beamsplitter', [0.5093, -0.5603], [40, 41]), ('Beamsplitter', [0.6929, 2.7175], [42, 43]), ('Beamsplitter', [0.3814, -3.0217], [44, 45]), ('Beamsplitter', [1.1817, 1.2601], [46, 47]), ('Beamsplitter', [0.3528, 1.9917], [1, 2]), ('Beamsplitter', [1.0117, -0.4763], [3, 4]), ('Beamsplitter', [0.2005, -0.9843], [5, 6]), ('Beamsplitter', [0.6333, 0.8273], [7, 8]), ('Beamsplitter', [0.7635, 1.6525], [9, 10]), ('Beamsplitter', [1.2016, -0.2472], [11, 12]), ('Beamsplitter', [1.2247, -2.8174], [13, 14]), ('Beamsplitter', [1.2357, 0.2877], [15, 16]), ('Beamsplitter', [0.4493, 1.3626], [17, 18]), ('Beamsplitter', [1.1459, -2.7007], [19, 20]), ('Beamsplitter', [0.6758, -0.2304], [21, 22]), ('Beamsplitter', [0.2888, 0.5581], [23, 24]), ('Beamsplitter', [0.908, 1.2187], [25, 26]), ('Beamsplitter', [1.2957, 0.9234], [27, 28]), ('Beamsplitter', [0.5254, 0.0652], [29, 30]), ('Beamsplitter', [1.1975, 1.4072], [31, 32]), ('Beamsplitter', [0.4728, -1.6174], [33, 34]), ('Beamsplitter', [0.9593, -3.0826], [35, 36]), ('Beamsplitter', [0.5975, -2.1603], [37, 38]), ('Beamsplitter', [0.9016, 1.3627], [39, 40]), ('Beamsplitter', [1.1506, -0.6904], [41, 42]), ('Beamsplitter', [0.4711, -0.6842], [43, 44]), ('Beamsplitter', [1.2157, -2.303], [45, 46]), ('TwoModeSqueezing', [0.25, 0.4], [0, 47])]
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
