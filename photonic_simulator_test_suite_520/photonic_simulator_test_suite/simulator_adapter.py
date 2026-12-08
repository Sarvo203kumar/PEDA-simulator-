"""
Unified Adapter for Photonic & Quantum Simulator Differential Testing.

Supported backends:
  - "numpy_ref"  : Built-in exact NumPy/SciPy reference engine (CV Gaussian, CV Fock,
                   DV Linear Optics / Boson Sampling permanents, Qubit statevector).
  - "local"      : Plug your custom local photonic simulator into LocalPhotonicSimulator below.
  - "pennylane"  : Live differential check against PennyLane (default.qubit / default.gaussian).
  - "perceval"   : Live differential check against Quandela Perceval (DV Linear Optics).
  - "sf"         : Live differential check against Xanadu Strawberry Fields (CV Gaussian / Fock).
"""

import ctypes
import math
import os
import numpy as np
from scipy.linalg import expm

HBAR = 2.0

_REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))


def _load_dll(name):
    for cfg in ("release", "debug"):
        p = os.path.join(_REPO_ROOT, "target", cfg, name)
        if os.path.exists(p):
            return ctypes.CDLL(p)
    raise FileNotFoundError(f"Could not find {name} in {_REPO_ROOT}\\target\\{{release,debug}}")


_PHOTONIC_LIB = None
_PENNYLANE_LIB = None


def _get_photonic_lib():
    global _PHOTONIC_LIB
    if _PHOTONIC_LIB is not None:
        return _PHOTONIC_LIB
    lib = _load_dll("diff_photonic_native.dll")
    c_dp = ctypes.POINTER(ctypes.c_double)
    c_sp = ctypes.POINTER(ctypes.c_size_t)

    lib.diff_photonic_gaussian_state_create.argtypes = [ctypes.c_size_t]
    lib.diff_photonic_gaussian_state_create.restype = ctypes.c_void_p
    lib.diff_photonic_gaussian_state_free.argtypes = [ctypes.c_void_p]
    lib.diff_photonic_gaussian_state_free.restype = None
    lib.diff_photonic_gaussian_state_displace.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_double, ctypes.c_double]
    lib.diff_photonic_gaussian_state_displace.restype = ctypes.c_int
    lib.diff_photonic_gaussian_state_rotate.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_double]
    lib.diff_photonic_gaussian_state_rotate.restype = ctypes.c_int
    lib.diff_photonic_gaussian_state_beamsplitter.argtypes = [
        ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, ctypes.c_double, ctypes.c_double
    ]
    lib.diff_photonic_gaussian_state_beamsplitter.restype = ctypes.c_int
    lib.diff_photonic_gaussian_state_thermal.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_double]
    lib.diff_photonic_gaussian_state_thermal.restype = ctypes.c_int
    lib.diff_photonic_gaussian_state_purity.argtypes = [ctypes.c_void_p, c_dp]
    lib.diff_photonic_gaussian_state_purity.restype = ctypes.c_int
    lib.diff_photonic_gbs_hafnian_prob.argtypes = [ctypes.c_void_p, c_sp, c_dp]
    lib.diff_photonic_gbs_hafnian_prob.restype = ctypes.c_int
    lib.diff_photonic_gaussian_state_squeeze.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_double, ctypes.c_double]
    lib.diff_photonic_gaussian_state_squeeze.restype = ctypes.c_int
    lib.diff_photonic_gaussian_state_two_mode_squeeze.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, ctypes.c_double, ctypes.c_double]
    lib.diff_photonic_gaussian_state_two_mode_squeeze.restype = ctypes.c_int
    lib.diff_photonic_gaussian_state_passive_unitary.argtypes = [ctypes.c_void_p, ctypes.c_size_t, c_dp, c_dp]
    lib.diff_photonic_gaussian_state_passive_unitary.restype = ctypes.c_int
    lib.diff_photonic_gaussian_state_get_cov.argtypes = [ctypes.c_void_p, c_dp, c_dp]
    lib.diff_photonic_gaussian_state_get_cov.restype = ctypes.c_int

    lib.diff_photonic_boson_sampling.argtypes = [
        ctypes.c_size_t, c_dp, c_dp, c_sp, c_sp, ctypes.c_double, c_dp, c_dp, c_dp
    ]
    lib.diff_photonic_boson_sampling.restype = ctypes.c_int

    lib.diff_photonic_fock_state_create.argtypes = [
        ctypes.c_size_t, ctypes.c_size_t, c_sp, ctypes.c_double
    ]
    lib.diff_photonic_fock_state_create.restype = ctypes.c_void_p
    lib.diff_photonic_fock_state_free.argtypes = [ctypes.c_void_p]
    lib.diff_photonic_fock_state_free.restype = None
    lib.diff_photonic_fock_state_apply_op.argtypes = [
        ctypes.c_void_p, ctypes.c_uint32, ctypes.c_size_t, ctypes.c_size_t,
        ctypes.c_double, ctypes.c_double,
    ]
    lib.diff_photonic_fock_state_apply_op.restype = ctypes.c_int
    lib.diff_photonic_fock_state_measure.argtypes = [
        ctypes.c_void_p, ctypes.c_uint32, c_sp, ctypes.c_size_t, c_dp
    ]
    lib.diff_photonic_fock_state_measure.restype = ctypes.c_int

    _PHOTONIC_LIB = lib
    return lib


def _get_pennylane_lib():
    global _PENNYLANE_LIB
    if _PENNYLANE_LIB is not None:
        return _PENNYLANE_LIB
    lib = _load_dll("pennylane_rust.dll")
    c_dp = ctypes.POINTER(ctypes.c_double)

    lib.pl_statevector_new.argtypes = [ctypes.c_size_t]
    lib.pl_statevector_new.restype = ctypes.c_void_p
    lib.pl_statevector_free.argtypes = [ctypes.c_void_p]
    lib.pl_statevector_free.restype = None
    lib.pl_statevector_get_amplitudes.argtypes = [ctypes.c_void_p, c_dp, c_dp]
    lib.pl_statevector_get_amplitudes.restype = ctypes.c_size_t
    lib.pl_statevector_apply_gate.argtypes = [
        ctypes.c_void_p, ctypes.c_uint32,
        ctypes.c_size_t, ctypes.c_size_t, ctypes.c_size_t,
        ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ]
    lib.pl_statevector_apply_gate.restype = ctypes.c_int
    lib.pl_statevector_expval_pauli.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_size_t]
    lib.pl_statevector_expval_pauli.restype = ctypes.c_double

    _PENNYLANE_LIB = lib
    return lib


# ==============================================================================
# USER HOOK: WIRE YOUR LOCAL PHOTONIC SIMULATOR HERE
# ==============================================================================
class LocalPhotonicSimulator:
    """
    Wired to the local Rust photonic & quantum simulator DLLs:
      - diff_photonic_native.dll (CV Gaussian + DV Linear Optics / Boson Sampling)
      - pennylane_rust.dll       (Qubit Statevector Engine)
    """

    def run_cv_gaussian(self, n_modes, ops, measurement, hbar=2.0):
        lib = _get_photonic_lib()
        ptr = lib.diff_photonic_gaussian_state_create(n_modes)
        try:
            for name, params, wires in ops:
                if name == "Displacement":
                    r, phi = params
                    rc = lib.diff_photonic_gaussian_state_displace(
                        ptr, wires[0], float(r * np.cos(phi)), float(r * np.sin(phi))
                    )
                elif name == "Rotation":
                    rc = lib.diff_photonic_gaussian_state_rotate(ptr, wires[0], float(params[0]))
                elif name == "Squeezing":
                    r, phi = params
                    rc = lib.diff_photonic_gaussian_state_squeeze(ptr, wires[0], float(r), float(phi))
                elif name == "Beamsplitter":
                    theta, phi = params
                    rc = lib.diff_photonic_gaussian_state_beamsplitter(
                        ptr, wires[0], wires[1], float(theta), float(phi)
                    )
                elif name == "TwoModeSqueezing":
                    r, phi = params
                    rc = lib.diff_photonic_gaussian_state_two_mode_squeeze(
                        ptr, wires[0], wires[1], float(r), float(phi)
                    )
                elif name == "ThermalState":
                    rc = lib.diff_photonic_gaussian_state_thermal(ptr, wires[0], float(params[0]))
                else:
                    raise ValueError(f"Unsupported CVG gate: {name}")
                if rc != 0:
                    raise RuntimeError(f"diff_photonic_gaussian_state op {name} failed with {rc}")

            m_type, w = measurement
            if m_type == "purity":
                out_p = ctypes.c_double(0.0)
                rc = lib.diff_photonic_gaussian_state_purity(ptr, ctypes.byref(out_p))
                if rc != 0:
                    raise RuntimeError(f"diff_photonic_gaussian_state_purity failed with {rc}")
                return float(out_p.value)
            if m_type == "fock_prob":
                f_arr = np.ascontiguousarray(w, dtype=np.uintp)
                out_p = ctypes.c_double(0.0)
                rc = lib.diff_photonic_gbs_hafnian_prob(
                    ptr, f_arr.ctypes.data_as(ctypes.POINTER(ctypes.c_size_t)), ctypes.byref(out_p)
                )
                if rc != 0:
                    raise RuntimeError(f"diff_photonic_gbs_hafnian_prob failed with {rc}")
                return float(out_p.value)

            dim = 2 * n_modes
            cov = np.zeros((dim, dim), dtype=np.float64)
            d = np.zeros(dim, dtype=np.float64)
            rc = lib.diff_photonic_gaussian_state_get_cov(
                ptr,
                cov.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
                d.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            )
            if rc != 0:
                raise RuntimeError(f"diff_photonic_gaussian_state_get_cov failed with {rc}")
        finally:
            lib.diff_photonic_gaussian_state_free(ptr)

        # Rust GaussianState uses hbar=1.0 in interleaved (x0, p0, x1, p1, ...) basis.
        d = d * np.sqrt(hbar)
        cov = cov * hbar

        if m_type == "expval_X": return float(d[2 * w])
        if m_type == "expval_P": return float(d[2 * w + 1])
        if m_type == "var_X": return float(cov[2 * w, 2 * w])
        if m_type == "var_P": return float(cov[2 * w + 1, 2 * w + 1])
        if m_type == "expval_quad":
            wire, phi = w
            return float(np.cos(phi) * d[2 * wire] + np.sin(phi) * d[2 * wire + 1])
        if m_type == "var_quad":
            wire, phi = w
            c, s = np.cos(phi), np.sin(phi)
            vx = cov[2 * wire, 2 * wire]
            vp = cov[2 * wire + 1, 2 * wire + 1]
            vxp = cov[2 * wire, 2 * wire + 1]
            return float(c * c * vx + 2.0 * c * s * vxp + s * s * vp)
        if m_type == "mean_photon":
            return float((cov[2 * w, 2 * w] + cov[2 * w + 1, 2 * w + 1] + d[2 * w]**2 + d[2 * w + 1]**2) / (2.0 * hbar) - 0.5)
        if m_type == "cov_XX":
            return float(cov[2 * w[0], 2 * w[1]])
        raise ValueError(f"Unsupported CVG measurement: {m_type}")

    def run_cv_fock(self, n_modes, cutoff, init_fock, ops, measurement, hbar=2.0):
        lib = _get_photonic_lib()
        init_arr = np.ascontiguousarray(init_fock, dtype=np.uintp)
        ptr = lib.diff_photonic_fock_state_create(
            n_modes,
            cutoff,
            init_arr.ctypes.data_as(ctypes.POINTER(ctypes.c_size_t)),
            float(hbar),
        )
        if not ptr:
            raise RuntimeError("diff_photonic_fock_state_create failed")
        op_map = {
            "Displacement": 1,
            "Rotation": 2,
            "Squeezing": 3,
            "Kerr": 4,
            "CubicPhase": 5,
            "Beamsplitter": 6,
            "CrossKerr": 7,
        }
        try:
            for name, params, wires in ops:
                op_id = op_map.get(name)
                if op_id is None:
                    raise ValueError(f"Unsupported Fock gate: {name}")
                m0 = wires[0] if len(wires) > 0 else 0
                m1 = wires[1] if len(wires) > 1 else 0
                p0 = float(params[0]) if len(params) > 0 else 0.0
                p1 = float(params[1]) if len(params) > 1 else 0.0
                rc = lib.diff_photonic_fock_state_apply_op(ptr, op_id, m0, m1, p0, p1)
                if rc != 0:
                    raise RuntimeError(f"diff_photonic_fock_state_apply_op({name}) failed with {rc}")

            m_type, target = measurement
            out_val = ctypes.c_double(0.0)
            if m_type == "fock_prob":
                t_arr = np.ascontiguousarray(target, dtype=np.uintp)
                rc = lib.diff_photonic_fock_state_measure(
                    ptr, 1, t_arr.ctypes.data_as(ctypes.POINTER(ctypes.c_size_t)), len(target), ctypes.byref(out_val)
                )
            elif m_type == "mean_photon":
                rc = lib.diff_photonic_fock_state_measure(ptr, 2, None, int(target), ctypes.byref(out_val))
            elif m_type == "expval_X":
                rc = lib.diff_photonic_fock_state_measure(ptr, 3, None, int(target), ctypes.byref(out_val))
            elif m_type == "norm":
                rc = lib.diff_photonic_fock_state_measure(ptr, 4, None, 0, ctypes.byref(out_val))
            else:
                raise ValueError(f"Unsupported Fock measurement: {m_type}")
            if rc != 0:
                raise RuntimeError(f"diff_photonic_fock_state_measure({m_type}) failed with {rc}")
            return float(out_val.value)
        finally:
            lib.diff_photonic_fock_state_free(ptr)

    def run_dv_loqc(self, n_modes, components, input_state, output_state):
        lib = _get_photonic_lib()
        U = np.eye(n_modes, dtype=complex)
        for name, params, modes in components:
            G = np.eye(n_modes, dtype=complex)
            if name == "PS":
                G[modes[0], modes[0]] = np.exp(1j * params[0])
            elif name == "BS":
                c, s = np.cos(params[0] / 2.0), np.sin(params[0] / 2.0)
                m0, m1 = modes
                G[m0, m0] = c; G[m0, m1] = 1j * s
                G[m1, m0] = 1j * s; G[m1, m1] = c
            elif name == "BS_H":
                c, s = np.cos(params[0] / 2.0), np.sin(params[0] / 2.0)
                m0, m1 = modes
                G[m0, m0] = c; G[m0, m1] = s
                G[m1, m0] = s; G[m1, m1] = -c
            elif name == "MZI":
                theta, phi = params
                m0, m1 = modes
                bs = np.array([[1, 1j], [1j, 1]], dtype=complex) / np.sqrt(2.0)
                blk = bs @ np.diag([np.exp(1j * theta), 1.0]) @ bs @ np.diag([np.exp(1j * phi), 1.0])
                G[m0, m0] = blk[0, 0]; G[m0, m1] = blk[0, 1]
                G[m1, m0] = blk[1, 0]; G[m1, m1] = blk[1, 1]
            elif name == "Unitary":
                G = np.array(params[0], dtype=float) + 1j * np.array(params[1], dtype=float)
            else:
                raise ValueError(f"Unsupported LO component: {name}")
            U = G @ U

        if sum(input_state) != sum(output_state):
            return 0.0

        u_re = np.ascontiguousarray(U.real, dtype=np.float64)
        u_im = np.ascontiguousarray(U.imag, dtype=np.float64)
        in_arr = np.ascontiguousarray(input_state, dtype=np.uintp)
        out_arr = np.ascontiguousarray(output_state, dtype=np.uintp)
        p_q = ctypes.c_double(0.0)
        p_c = ctypes.c_double(0.0)
        p_a = ctypes.c_double(0.0)
        rc = lib.diff_photonic_boson_sampling(
            n_modes,
            u_re.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            u_im.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            in_arr.ctypes.data_as(ctypes.POINTER(ctypes.c_size_t)),
            out_arr.ctypes.data_as(ctypes.POINTER(ctypes.c_size_t)),
            0.0,
            ctypes.byref(p_q),
            ctypes.byref(p_c),
            ctypes.byref(p_a),
        )
        if rc != 0:
            raise RuntimeError(f"diff_photonic_boson_sampling failed with {rc}")
        return float(p_q.value)

    def run_qubit(self, n_wires, ops, measurement):
        lib = _get_pennylane_lib()
        ptr = lib.pl_statevector_new(n_wires)
        gate_ids = {
            "PauliX": 1, "PauliY": 2, "PauliZ": 3, "Hadamard": 4,
            "S": 5, "T": 6, "PhaseShift": 7, "RX": 8, "RY": 9, "RZ": 10, "Rot": 11,
            "CNOT": 20, "CY": 21, "CZ": 22, "SWAP": 23, "ISWAP": 24,
            "CRX": 25, "CRY": 26, "CRZ": 27, "ControlledPhaseShift": 28,
            "IsingXX": 29, "IsingYY": 30, "IsingZZ": 31, "Toffoli": 40,
        }
        try:
            for name, params, wires in ops:
                gid = gate_ids.get(name)
                if gid is None:
                    raise ValueError(f"Unsupported Qubit gate: {name}")
                w0 = wires[0] if len(wires) > 0 else 0
                w1 = wires[1] if len(wires) > 1 else 0
                w2 = wires[2] if len(wires) > 2 else 0
                p0 = float(params[0]) if len(params) > 0 else 0.0
                p1 = float(params[1]) if len(params) > 1 else 0.0
                p2 = float(params[2]) if len(params) > 2 else 0.0
                rc = lib.pl_statevector_apply_gate(ptr, gid, w0, w1, w2, p0, p1, p2)
                if rc != 0:
                    raise RuntimeError(f"pl_statevector_apply_gate({name}) failed with {rc}")

            m_type, target = measurement
            if m_type == "expval" and len(target) == 1:
                pmap = {"X": 1, "Y": 2, "Z": 3, "I": 0}
                return float(lib.pl_statevector_expval_pauli(ptr, pmap[target[0][0]], target[0][1]))

            dim = 1 << n_wires
            re_buf = np.zeros(dim, dtype=np.float64)
            im_buf = np.zeros(dim, dtype=np.float64)
            lib.pl_statevector_get_amplitudes(
                ptr,
                re_buf.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
                im_buf.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            )
            state = re_buf + 1j * im_buf
        finally:
            lib.pl_statevector_free(ptr)

        if m_type == "prob_bitstring":
            return float(np.abs(state[int(target[::-1], 2)]) ** 2)

        I2 = np.eye(2, dtype=complex)
        X2 = np.array([[0, 1], [1, 0]], dtype=complex)
        Y2 = np.array([[0, -1j], [1j, 0]], dtype=complex)
        Z2 = np.array([[1, 0], [0, -1]], dtype=complex)
        pmap_mat = {"X": X2, "Y": Y2, "Z": Z2, "I": I2}

        def apply1(st, U, w):
            ax = n_wires - 1 - w
            ten = st.reshape([2] * n_wires)
            out = np.tensordot(U, ten, axes=([1], [ax]))
            return np.moveaxis(out, 0, ax).reshape(-1)

        def expval_terms(terms):
            s2 = state.copy()
            for p, w in terms:
                s2 = apply1(s2, pmap_mat[p], w)
            return float(np.real(np.vdot(state, s2)))

        if m_type == "expval":
            return expval_terms(target)
        if m_type == "hamiltonian":
            return float(sum(c * expval_terms(t) for c, t in target))
        raise ValueError(f"Unsupported Qubit measurement: {m_type}")


# ==============================================================================
# BUILT-IN EXACT NUMPY/SCIPY REFERENCE BACKEND
# ==============================================================================
class NumpyReferenceBackend:
    def run_cv_gaussian(self, n_modes, ops, measurement, hbar=2.0):
        d = np.zeros(2 * n_modes, dtype=float)
        V = (hbar / 2.0) * np.eye(2 * n_modes, dtype=float)
        for name, params, wires in ops:
            S = np.eye(2 * n_modes, dtype=float)
            disp = np.zeros(2 * n_modes, dtype=float)
            if name == "Displacement":
                r, phi = params
                w = wires[0]
                scale = np.sqrt(2.0 * hbar)
                disp[w] = scale * r * np.cos(phi)
                disp[n_modes + w] = scale * r * np.sin(phi)
            elif name == "Rotation":
                phi = params[0]
                w = wires[0]
                c, s = np.cos(phi), np.sin(phi)
                S[w, w] = c; S[w, n_modes + w] = -s
                S[n_modes + w, w] = s; S[n_modes + w, n_modes + w] = c
            elif name == "Squeezing":
                r, phi = params
                w = wires[0]
                ch, sh = np.cosh(r), np.sinh(r)
                cp, sp = np.cos(phi), np.sin(phi)
                S[w, w] = ch - sh * cp; S[w, n_modes + w] = -sh * sp
                S[n_modes + w, w] = -sh * sp; S[n_modes + w, n_modes + w] = ch + sh * cp
            elif name == "Beamsplitter":
                theta, phi = params
                w0, w1 = wires
                ct, st = np.cos(theta), np.sin(theta)
                cp, sp = np.cos(phi), np.sin(phi)
                S[w0, w0] = ct; S[w0, w1] = st * cp; S[w0, n_modes + w1] = -st * sp
                S[n_modes + w0, n_modes + w0] = ct; S[n_modes + w0, w1] = st * sp; S[n_modes + w0, n_modes + w1] = st * cp
                S[w1, w0] = -st * cp; S[w1, n_modes + w0] = -st * sp; S[w1, w1] = ct
                S[n_modes + w1, w0] = st * sp; S[n_modes + w1, n_modes + w0] = -st * cp; S[n_modes + w1, n_modes + w1] = ct
            elif name == "TwoModeSqueezing":
                r, phi = params
                w0, w1 = wires
                ch, sh = np.cosh(r), np.sinh(r)
                cp, sp = np.cos(phi), np.sin(phi)
                S[w0, w0] = ch; S[n_modes + w0, n_modes + w0] = ch
                S[w1, w1] = ch; S[n_modes + w1, n_modes + w1] = ch
                S[w0, w1] = sh * cp; S[w0, n_modes + w1] = sh * sp
                S[n_modes + w0, w1] = sh * sp; S[n_modes + w0, n_modes + w1] = -sh * cp
                S[w1, w0] = sh * cp; S[w1, n_modes + w0] = sh * sp
                S[n_modes + w1, w0] = sh * sp; S[n_modes + w1, n_modes + w0] = -sh * cp
            else:
                raise ValueError(f"Unsupported CVG gate: {name}")
            d = S @ d + disp
            V = S @ V @ S.T

        m_type, w = measurement
        if m_type == "expval_X": return float(d[w])
        if m_type == "expval_P": return float(d[n_modes + w])
        if m_type == "var_X": return float(V[w, w])
        if m_type == "var_P": return float(V[n_modes + w, n_modes + w])
        if m_type == "mean_photon":
            return float((V[w, w] + V[n_modes + w, n_modes + w] + d[w]**2 + d[n_modes + w]**2) / (2.0 * hbar) - 0.5)
        if m_type == "cov_XX":
            return float(V[w[0], w[1]])
        if m_type == "purity":
            det_val = np.linalg.det((2.0 / hbar) * V)
            return float(1.0 / np.sqrt(max(det_val, 1e-12)))
        raise ValueError(f"Unsupported CVG measurement: {m_type}")

    def run_cv_fock(self, n_modes, cutoff, init_fock, ops, measurement, hbar=2.0):
        dim = cutoff ** n_modes
        state = np.zeros(dim, dtype=complex)
        idx = 0
        for f in init_fock:
            idx = idx * cutoff + f
        state[idx] = 1.0 + 0.0j

        a1 = np.zeros((cutoff, cutoff), dtype=complex)
        for n in range(1, cutoff):
            a1[n - 1, n] = np.sqrt(n)
        ad1 = a1.conj().T
        n_op1 = ad1 @ a1
        x_op1 = np.sqrt(hbar / 2.0) * (a1 + ad1)

        def embed(U1, w):
            mats = [np.eye(cutoff, dtype=complex) for _ in range(n_modes)]
            mats[w] = U1
            res = mats[0]
            for m in mats[1:]:
                res = np.kron(res, m)
            return res

        for name, params, wires in ops:
            if name == "Displacement":
                r, phi = params
                alpha = r * np.exp(1j * phi)
                U = embed(expm(alpha * ad1 - np.conj(alpha) * a1), wires[0])
            elif name == "Rotation":
                phi = params[0]
                U = embed(np.diag(np.exp(1j * phi * np.arange(cutoff))), wires[0])
            elif name == "Squeezing":
                r, phi = params
                z = r * np.exp(1j * phi)
                U = embed(expm(0.5 * (np.conj(z) * (a1 @ a1) - z * (ad1 @ ad1))), wires[0])
            elif name == "Kerr":
                kappa = params[0]
                U = embed(np.diag(np.exp(1j * kappa * (np.arange(cutoff) ** 2))), wires[0])
            elif name == "CubicPhase":
                gamma = params[0]
                U = embed(expm(1j * (gamma / (3.0 * hbar)) * (x_op1 @ x_op1 @ x_op1)), wires[0])
            elif name == "Beamsplitter":
                theta, phi = params
                a0 = np.kron(a1, np.eye(cutoff))
                a1m = np.kron(np.eye(cutoff), a1)
                gen = theta * (np.exp(1j * phi) * (a0.conj().T @ a1m) - np.exp(-1j * phi) * (a0 @ a1m.conj().T))
                U = expm(gen)
            elif name == "CrossKerr":
                kappa = params[0]
                n0 = np.kron(n_op1, np.eye(cutoff))
                n1 = np.kron(np.eye(cutoff), n_op1)
                U = expm(1j * kappa * (n0 @ n1))
            else:
                raise ValueError(f"Unsupported Fock gate: {name}")
            state = U @ state

        m_type, target = measurement
        if m_type == "fock_prob":
            t_idx = 0
            for f in target:
                t_idx = t_idx * cutoff + f
            return float(np.abs(state[t_idx]) ** 2)
        if m_type == "mean_photon":
            return float(np.real(np.vdot(state, embed(n_op1, target) @ state)))
        if m_type == "expval_X":
            return float(np.real(np.vdot(state, embed(x_op1, target) @ state)))
        if m_type == "norm":
            return float(np.real(np.vdot(state, state)))
        raise ValueError(f"Unsupported Fock measurement: {m_type}")

    @staticmethod
    def _permanent(M):
        M = np.asarray(M, dtype=complex)
        n = M.shape[0]
        if n == 0: return 1.0 + 0.0j
        if n == 1: return M[0, 0]
        if n == 2: return M[0, 0] * M[1, 1] + M[0, 1] * M[1, 0]
        total = 0.0 + 0.0j
        for mask in range(1, 1 << n):
            cols = [j for j in range(n) if (mask >> j) & 1]
            row_sums = np.sum(M[:, cols], axis=1)
            total += ((-1) ** (n - len(cols))) * np.prod(row_sums)
        return total

    def run_dv_loqc(self, n_modes, components, input_state, output_state):
        U = np.eye(n_modes, dtype=complex)
        for name, params, modes in components:
            G = np.eye(n_modes, dtype=complex)
            if name == "PS":
                G[modes[0], modes[0]] = np.exp(1j * params[0])
            elif name == "BS":
                c, s = np.cos(params[0] / 2.0), np.sin(params[0] / 2.0)
                m0, m1 = modes
                G[m0, m0] = c; G[m0, m1] = 1j * s
                G[m1, m0] = 1j * s; G[m1, m1] = c
            elif name == "BS_H":
                c, s = np.cos(params[0] / 2.0), np.sin(params[0] / 2.0)
                m0, m1 = modes
                G[m0, m0] = c; G[m0, m1] = s
                G[m1, m0] = s; G[m1, m1] = -c
            elif name == "MZI":
                theta, phi = params
                m0, m1 = modes
                bs = np.array([[1, 1j], [1j, 1]], dtype=complex) / np.sqrt(2.0)
                blk = bs @ np.diag([np.exp(1j * theta), 1.0]) @ bs @ np.diag([np.exp(1j * phi), 1.0])
                G[m0, m0] = blk[0, 0]; G[m0, m1] = blk[0, 1]
                G[m1, m0] = blk[1, 0]; G[m1, m1] = blk[1, 1]
            elif name == "Unitary":
                G = np.array(params[0], dtype=float) + 1j * np.array(params[1], dtype=float)
            else:
                raise ValueError(f"Unsupported LO component: {name}")
            U = G @ U

        in_m, out_m = [], []
        for m, c in enumerate(input_state): in_m.extend([m] * c)
        for m, c in enumerate(output_state): out_m.extend([m] * c)
        if len(in_m) != len(out_m):
            return 0.0
        perm = self._permanent(U[np.ix_(out_m, in_m)])
        denom = 1.0
        for c in input_state: denom *= math.factorial(c)
        for c in output_state: denom *= math.factorial(c)
        return float(np.abs(perm / np.sqrt(denom)) ** 2)

    def run_qubit(self, n_wires, ops, measurement):
        I2 = np.eye(2, dtype=complex)
        X2 = np.array([[0, 1], [1, 0]], dtype=complex)
        Y2 = np.array([[0, -1j], [1j, 0]], dtype=complex)
        Z2 = np.array([[1, 0], [0, -1]], dtype=complex)
        H2 = np.array([[1, 1], [1, -1]], dtype=complex) / np.sqrt(2.0)
        S2 = np.array([[1, 0], [0, 1j]], dtype=complex)
        T2 = np.array([[1, 0], [0, np.exp(1j * np.pi / 4.0)]], dtype=complex)
        rx = lambda t: np.array([[np.cos(t/2), -1j*np.sin(t/2)], [-1j*np.sin(t/2), np.cos(t/2)]], dtype=complex)
        ry = lambda t: np.array([[np.cos(t/2), -np.sin(t/2)], [np.sin(t/2), np.cos(t/2)]], dtype=complex)
        rz = lambda t: np.array([[np.exp(-1j*t/2), 0], [0, np.exp(1j*t/2)]], dtype=complex)

        def apply1(st, U, w):
            t = np.tensordot(U, st.reshape([2] * n_wires), axes=([1], [w]))
            return np.moveaxis(t, 0, w).reshape(-1)

        def apply_ctrl(st, U, ctrl, targ):
            ten = st.reshape([2] * n_wires)
            out = ten.copy()
            sl = [slice(None)] * n_wires
            sl[ctrl] = 1
            sub = ten[tuple(sl)]
            at = targ if targ < ctrl else targ - 1
            out[tuple(sl)] = np.moveaxis(np.tensordot(U, sub, axes=([1], [at])), 0, at)
            return out.reshape(-1)

        state = np.zeros(2 ** n_wires, dtype=complex)
        state[0] = 1.0
        for name, params, wires in ops:
            if name == "RX": state = apply1(state, rx(params[0]), wires[0])
            elif name == "RY": state = apply1(state, ry(params[0]), wires[0])
            elif name == "RZ": state = apply1(state, rz(params[0]), wires[0])
            elif name == "Rot": state = apply1(state, rz(params[2]) @ ry(params[1]) @ rz(params[0]), wires[0])
            elif name == "Hadamard": state = apply1(state, H2, wires[0])
            elif name == "PauliX": state = apply1(state, X2, wires[0])
            elif name == "PauliY": state = apply1(state, Y2, wires[0])
            elif name == "PauliZ": state = apply1(state, Z2, wires[0])
            elif name == "S": state = apply1(state, S2, wires[0])
            elif name == "T": state = apply1(state, T2, wires[0])
            elif name == "CNOT": state = apply_ctrl(state, X2, wires[0], wires[1])
            elif name == "CZ": state = apply_ctrl(state, Z2, wires[0], wires[1])
            elif name == "CRX": state = apply_ctrl(state, rx(params[0]), wires[0], wires[1])
            elif name == "CRY": state = apply_ctrl(state, ry(params[0]), wires[0], wires[1])
            elif name == "CRZ": state = apply_ctrl(state, rz(params[0]), wires[0], wires[1])
            elif name == "SWAP": state = np.swapaxes(state.reshape([2]*n_wires), wires[0], wires[1]).reshape(-1)
            elif name == "Toffoli":
                ten = state.reshape([2]*n_wires); out = ten.copy()
                sl = [slice(None)]*n_wires; sl[wires[0]] = 1; sl[wires[1]] = 1
                at = wires[2] - sum(1 for c in (wires[0], wires[1]) if c < wires[2])
                out[tuple(sl)] = np.moveaxis(np.tensordot(X2, ten[tuple(sl)], axes=([1], [at])), 0, at)
                state = out.reshape(-1)
            elif name == "IsingZZ":
                state = apply_ctrl(state, X2, wires[0], wires[1])
                state = apply1(state, rz(params[0]), wires[1])
                state = apply_ctrl(state, X2, wires[0], wires[1])
            else:
                raise ValueError(f"Unsupported Qubit gate: {name}")

        pmap = {"X": X2, "Y": Y2, "Z": Z2, "I": I2}
        def expval_terms(terms):
            s2 = state.copy()
            for p, w in terms:
                s2 = apply1(s2, pmap[p], w)
            return float(np.real(np.vdot(state, s2)))

        m_type, target = measurement
        if m_type == "expval":
            return expval_terms(target)
        if m_type == "hamiltonian":
            return float(sum(c * expval_terms(t) for c, t in target))
        if m_type == "prob_bitstring":
            return float(np.abs(state[int(target, 2)]) ** 2)
        raise ValueError(f"Unsupported Qubit measurement: {m_type}")


# ==============================================================================
# OPTIONAL LIVE THIRD-PARTY REFERENCE BACKENDS (PennyLane, Perceval, SF)
# ==============================================================================
class PennyLaneBackend(NumpyReferenceBackend):
    """Uses PennyLane default.qubit & default.gaussian when installed."""
    def run_qubit(self, n_wires, ops, measurement):
        import pennylane as qml
        dev = qml.device("default.qubit", wires=n_wires)
        pmap = {"X": qml.PauliX, "Y": qml.PauliY, "Z": qml.PauliZ, "I": qml.Identity}

        def build_obs(terms):
            obs = pmap[terms[0][0]](terms[0][1])
            for p, w in terms[1:]:
                obs = obs @ pmap[p](w)
            return obs

        @qml.qnode(dev)
        def circuit():
            for name, params, wires in ops:
                getattr(qml, name)(*params, wires=wires)
            m_type, target = measurement
            if m_type == "expval":
                return qml.expval(build_obs(target))
            if m_type == "hamiltonian":
                coeffs = [c for c, _ in target]
                obs_list = [build_obs(t) for _, t in target]
                return qml.expval(qml.Hamiltonian(coeffs, obs_list))
            if m_type == "prob_bitstring":
                return qml.probs(wires=list(range(n_wires)))
            raise ValueError(m_type)

        out = circuit()
        if measurement[0] == "prob_bitstring":
            return float(out[int(measurement[1], 2)])
        return float(out)

    def run_cv_gaussian(self, n_modes, ops, measurement, hbar=2.0):
        import pennylane as qml
        m_type, w = measurement
        if m_type in ("cov_XX", "purity"):
            return super().run_cv_gaussian(n_modes, ops, measurement, hbar=hbar)
        dev = qml.device("default.gaussian", wires=n_modes, hbar=hbar)

        @qml.qnode(dev)
        def circuit():
            for name, params, wires in ops:
                getattr(qml, name)(*params, wires=wires)
            if m_type == "expval_X": return qml.expval(qml.QuadX(w))
            if m_type == "expval_P": return qml.expval(qml.QuadP(w))
            if m_type == "var_X": return qml.var(qml.QuadX(w))
            if m_type == "var_P": return qml.var(qml.QuadP(w))
            if m_type == "mean_photon": return qml.expval(qml.NumberOperator(w))
            raise ValueError(m_type)

        return float(circuit())


class PercevalBackend(NumpyReferenceBackend):
    """Uses Quandela Perceval SLOS backend for DV Linear Optics when installed."""
    def run_dv_loqc(self, n_modes, components, input_state, output_state):
        import perceval as pcvl
        c = pcvl.Circuit(n_modes)
        for name, params, modes in components:
            if name == "PS":
                c.add(modes[0], pcvl.PS(phi=params[0]))
            elif name == "BS":
                c.add(tuple(modes), pcvl.BS.Rx(theta=params[0]))
            elif name == "BS_H":
                c.add(tuple(modes), pcvl.BS.H(theta=params[0]))
            elif name == "MZI":
                theta, phi = params
                m0, m1 = modes
                c.add(m0, pcvl.PS(phi=phi))
                c.add((m0, m1), pcvl.BS.Rx(theta=math.pi / 2.0))
                c.add(m0, pcvl.PS(phi=theta))
                c.add((m0, m1), pcvl.BS.Rx(theta=math.pi / 2.0))
            elif name == "Unitary":
                U = np.array(params[0], dtype=float) + 1j * np.array(params[1], dtype=float)
                c.add(tuple(range(n_modes)), pcvl.Unitary(pcvl.Matrix(U)))
            else:
                raise ValueError(name)
        backend = pcvl.BackendFactory.get_backend("SLOS")
        backend.set_circuit(c)
        backend.set_input_state(pcvl.BasicState(input_state))
        return float(backend.probability(pcvl.BasicState(output_state)))


class StrawberryFieldsBackend(NumpyReferenceBackend):
    """Uses Xanadu Strawberry Fields for CV Gaussian / Fock when installed."""
    def run_cv_fock(self, n_modes, cutoff, init_fock, ops, measurement, hbar=2.0):
        import strawberryfields as sf
        from strawberryfields import ops as sfops
        prog = sf.Program(n_modes)
        with prog.context as q:
            for m, n in enumerate(init_fock):
                if n > 0:
                    sfops.Fock(n) | q[m]
            for name, params, wires in ops:
                if name == "Displacement": sfops.Dgate(params[0], params[1]) | q[wires[0]]
                elif name == "Rotation": sfops.Rgate(params[0]) | q[wires[0]]
                elif name == "Squeezing": sfops.Sgate(params[0], params[1]) | q[wires[0]]
                elif name == "Kerr": sfops.Kgate(params[0]) | q[wires[0]]
                elif name == "CubicPhase": sfops.Vgate(params[0]) | q[wires[0]]
                elif name == "Beamsplitter": sfops.BSgate(params[0], params[1]) | (q[wires[0]], q[wires[1]])
                elif name == "CrossKerr": sfops.CKgate(params[0]) | (q[wires[0]], q[wires[1]])
        eng = sf.Engine("fock", backend_options={"cutoff_dim": cutoff, "hbar": hbar})
        state = eng.run(prog).state
        m_type, target = measurement
        if m_type == "fock_prob": return float(state.fock_prob(target))
        if m_type == "mean_photon": return float(state.mean_photon(target)[0])
        if m_type == "expval_X": return float(state.quad_expectation(target, phi=0.0)[0])
        if m_type == "norm": return float(state.trace())
        raise ValueError(m_type)


def get_backend(name=None):
    name = (name or os.environ.get("SIMULATOR_BACKEND", "numpy_ref")).lower()
    if name == "numpy_ref": return NumpyReferenceBackend()
    if name == "local": return LocalPhotonicSimulator()
    if name == "pennylane": return PennyLaneBackend()
    if name == "perceval": return PercevalBackend()
    if name in ("sf", "strawberryfields"): return StrawberryFieldsBackend()
    raise ValueError(f"Unknown backend: {name}")
