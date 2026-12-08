"""
Stage 2 Test ID : S2_EDGE_009
Pillar          : corners
Domain          : cv_gaussian
Scale / Tag     : edge_deep120_cvg_2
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

TEST_ID = 'S2_EDGE_009'
PILLAR = 'corners'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'edge_deep120_cvg_2'
EXPECTED = -0.0000000000
RTOL = 0.0001
ATOL = 1e-05

N_MODES = 6
OPS = [('Displacement', [0.24807, -1.98777], [0]), ('Rotation', [0.93431], [1]), ('Beamsplitter', [0.36448, 2.59435], [2, 3]), ('Displacement', [0.07367, -0.52532], [3]), ('Rotation', [-0.81516], [4]), ('Beamsplitter', [0.38096, -2.99246], [0, 1]), ('Displacement', [0.22582, 0.16893], [1]), ('Rotation', [-1.06228], [2]), ('Beamsplitter', [0.35394, 1.5827], [3, 4]), ('Displacement', [0.14071, 1.70038], [4]), ('Rotation', [2.76639], [0]), ('Beamsplitter', [0.67071, 1.07486], [1, 2]), ('Displacement', [0.17945, 0.53573], [2]), ('Rotation', [3.05708], [3]), ('Beamsplitter', [0.58085, -2.83707], [4, 5]), ('Displacement', [0.15545, -0.35532], [0]), ('Rotation', [-0.71511], [1]), ('Beamsplitter', [0.18699, -2.20922], [2, 3]), ('Displacement', [0.23096, 2.85823], [3]), ('Rotation', [-2.49371], [4]), ('Beamsplitter', [0.41406, -0.81828], [0, 1]), ('Displacement', [0.07701, -3.09703], [1]), ('Rotation', [-0.52333], [2]), ('Beamsplitter', [0.44556, 0.60643], [3, 4]), ('Displacement', [0.11938, 2.08219], [4]), ('Rotation', [-2.35753], [0]), ('Beamsplitter', [0.48697, 2.07727], [1, 2]), ('Displacement', [0.22629, 2.40857], [2]), ('Rotation', [2.97819], [3]), ('Beamsplitter', [0.11915, -1.29327], [4, 5]), ('Displacement', [0.09288, 1.74406], [0]), ('Rotation', [0.44499], [1]), ('Beamsplitter', [0.46313, -0.18784], [2, 3]), ('Displacement', [0.11754, 1.18921], [3]), ('Rotation', [0.34077], [4]), ('Beamsplitter', [0.59883, 2.42019], [0, 1]), ('Displacement', [0.20529, 3.08297], [1]), ('Rotation', [2.92007], [2]), ('Beamsplitter', [0.28524, 2.08908], [3, 4]), ('Displacement', [0.20269, -2.57658], [4]), ('Rotation', [-2.68582], [0]), ('Beamsplitter', [0.26144, -0.65231], [1, 2]), ('Displacement', [0.15906, 1.37052], [2]), ('Rotation', [2.91931], [3]), ('Beamsplitter', [0.33959, -0.53159], [4, 5]), ('Displacement', [0.05853, 2.94148], [0]), ('Rotation', [0.91162], [1]), ('Beamsplitter', [0.6981, 2.12335], [2, 3]), ('Displacement', [0.19872, 2.48779], [3]), ('Rotation', [-0.10787], [4]), ('Beamsplitter', [0.7933, 1.39387], [0, 1]), ('Displacement', [0.07246, -0.48004], [1]), ('Rotation', [-2.28459], [2]), ('Beamsplitter', [0.40309, -0.58369], [3, 4]), ('Displacement', [0.14058, -1.48088], [4]), ('Rotation', [-0.31778], [0]), ('Beamsplitter', [0.28219, 2.70226], [1, 2]), ('Displacement', [0.24833, 0.10291], [2]), ('Rotation', [0.8712], [3]), ('Beamsplitter', [0.20082, -0.24944], [4, 5]), ('Beamsplitter', [-0.20082, -0.24944], [4, 5]), ('Rotation', [-0.8712], [3]), ('Displacement', [-0.24833, 0.10291], [2]), ('Beamsplitter', [-0.28219, 2.70226], [1, 2]), ('Rotation', [0.31778], [0]), ('Displacement', [-0.14058, -1.48088], [4]), ('Beamsplitter', [-0.40309, -0.58369], [3, 4]), ('Rotation', [2.28459], [2]), ('Displacement', [-0.07246, -0.48004], [1]), ('Beamsplitter', [-0.7933, 1.39387], [0, 1]), ('Rotation', [0.10787], [4]), ('Displacement', [-0.19872, 2.48779], [3]), ('Beamsplitter', [-0.6981, 2.12335], [2, 3]), ('Rotation', [-0.91162], [1]), ('Displacement', [-0.05853, 2.94148], [0]), ('Beamsplitter', [-0.33959, -0.53159], [4, 5]), ('Rotation', [-2.91931], [3]), ('Displacement', [-0.15906, 1.37052], [2]), ('Beamsplitter', [-0.26144, -0.65231], [1, 2]), ('Rotation', [2.68582], [0]), ('Displacement', [-0.20269, -2.57658], [4]), ('Beamsplitter', [-0.28524, 2.08908], [3, 4]), ('Rotation', [-2.92007], [2]), ('Displacement', [-0.20529, 3.08297], [1]), ('Beamsplitter', [-0.59883, 2.42019], [0, 1]), ('Rotation', [-0.34077], [4]), ('Displacement', [-0.11754, 1.18921], [3]), ('Beamsplitter', [-0.46313, -0.18784], [2, 3]), ('Rotation', [-0.44499], [1]), ('Displacement', [-0.09288, 1.74406], [0]), ('Beamsplitter', [-0.11915, -1.29327], [4, 5]), ('Rotation', [-2.97819], [3]), ('Displacement', [-0.22629, 2.40857], [2]), ('Beamsplitter', [-0.48697, 2.07727], [1, 2]), ('Rotation', [2.35753], [0]), ('Displacement', [-0.11938, 2.08219], [4]), ('Beamsplitter', [-0.44556, 0.60643], [3, 4]), ('Rotation', [0.52333], [2]), ('Displacement', [-0.07701, -3.09703], [1]), ('Beamsplitter', [-0.41406, -0.81828], [0, 1]), ('Rotation', [2.49371], [4]), ('Displacement', [-0.23096, 2.85823], [3]), ('Beamsplitter', [-0.18699, -2.20922], [2, 3]), ('Rotation', [0.71511], [1]), ('Displacement', [-0.15545, -0.35532], [0]), ('Beamsplitter', [-0.58085, -2.83707], [4, 5]), ('Rotation', [-3.05708], [3]), ('Displacement', [-0.17945, 0.53573], [2]), ('Beamsplitter', [-0.67071, 1.07486], [1, 2]), ('Rotation', [-2.76639], [0]), ('Displacement', [-0.14071, 1.70038], [4]), ('Beamsplitter', [-0.35394, 1.5827], [3, 4]), ('Rotation', [1.06228], [2]), ('Displacement', [-0.22582, 0.16893], [1]), ('Beamsplitter', [-0.38096, -2.99246], [0, 1]), ('Rotation', [0.81516], [4]), ('Displacement', [-0.07367, -0.52532], [3]), ('Beamsplitter', [-0.36448, 2.59435], [2, 3]), ('Rotation', [-0.93431], [1]), ('Displacement', [-0.24807, -1.98777], [0])]
MEAS = ('mean_photon', 3)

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
