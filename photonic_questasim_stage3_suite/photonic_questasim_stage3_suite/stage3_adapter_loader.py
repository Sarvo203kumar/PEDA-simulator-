"""
Stage 3 Adapter Loader & High-Scale Reference Engine for Photonics QuestaSim.

Connects seamlessly to your existing Stage 1 `simulator_adapter.py` (`LocalPhotonicSimulator`)
with zero API changes required. Also detects optional native Stage 3 methods if present:
  - `sample_qubit(n_wires, ops, shots, seed)`
  - `sample_dv_loqc(n_modes, components, input_state, shots, seed)`
  - `sample_cv_gaussian(n_modes, ops, wire, shots, seed)`
"""

import importlib.util
import math
import os
import numpy as np
from scipy.linalg import expm

HBAR = 2.0
_CACHED_LOCAL = None
_CACHED_REF = None


class Stage3ReferenceBackend:
    """Fast exact NumPy/SciPy reference engine supporting Tier-2 scales."""

    def run_cv_gaussian(self, n_modes, ops, measurement, hbar=2.0):
        d = np.zeros(2 * n_modes, dtype=float)
        V = (hbar / 2.0) * np.eye(2 * n_modes, dtype=float)
        for name, params, wires in ops:
            if name == "Displacement":
                r, phi = params
                w = wires[0]
                scale = math.sqrt(2.0 * hbar)
                d[w] += scale * r * math.cos(phi)
                d[n_modes + w] += scale * r * math.sin(phi)
                continue

            if name == "Rotation":
                phi = params[0]
                w = wires[0]
                c, s = math.cos(phi), math.sin(phi)
                idx = [w, n_modes + w]
                B = np.array([[c, -s], [s, c]], dtype=float)
            elif name == "Squeezing":
                r, phi = params
                w = wires[0]
                ch, sh = math.cosh(r), math.sinh(r)
                cp, sp = math.cos(phi), math.sin(phi)
                idx = [w, n_modes + w]
                B = np.array([[ch - sh * cp, -sh * sp], [-sh * sp, ch + sh * cp]], dtype=float)
            elif name == "Beamsplitter":
                theta, phi = params
                w0, w1 = wires
                ct, st = math.cos(theta), math.sin(theta)
                cp, sp = math.cos(phi), math.sin(phi)
                idx = [w0, w1, n_modes + w0, n_modes + w1]
                B = np.array([
                    [ct, st * cp, 0.0, -st * sp],
                    [-st * cp, ct, -st * sp, 0.0],
                    [0.0, st * sp, ct, st * cp],
                    [st * sp, 0.0, -st * cp, ct],
                ], dtype=float)
            elif name == "TwoModeSqueezing":
                r, phi = params
                w0, w1 = wires
                ch, sh = math.cosh(r), math.sinh(r)
                cp, sp = math.cos(phi), math.sin(phi)
                idx = [w0, w1, n_modes + w0, n_modes + w1]
                B = np.array([
                    [ch, sh * cp, 0.0, sh * sp],
                    [sh * cp, ch, sh * sp, 0.0],
                    [0.0, sh * sp, ch, -sh * cp],
                    [sh * sp, 0.0, -sh * cp, ch],
                ], dtype=float)
            else:
                raise ValueError(f"Unsupported CVG gate: {name}")

            d[idx] = B @ d[idx]
            V[idx, :] = B @ V[idx, :]
            V[:, idx] = V[:, idx] @ B.T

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
            sign, logdet = np.linalg.slogdet((2.0 / hbar) * V)
            if sign <= 0:
                return float("nan")
            return float(math.exp(-0.5 * logdet))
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
            a1[n - 1, n] = math.sqrt(n)
        ad1 = a1.conj().T
        n_op1 = ad1 @ a1
        x_op1 = math.sqrt(hbar / 2.0) * (a1 + ad1)

        def apply1_mode(st, U1, w):
            shape = [cutoff] * n_modes
            t = np.tensordot(U1, st.reshape(shape), axes=([1], [w]))
            return np.moveaxis(t, 0, w).reshape(-1)

        for name, params, wires in ops:
            if name == "Displacement":
                r, phi = params
                alpha = r * np.exp(1j * phi)
                state = apply1_mode(state, expm(alpha * ad1 - np.conj(alpha) * a1), wires[0])
            elif name == "Rotation":
                phi = params[0]
                U1 = np.diag(np.exp(1j * phi * np.arange(cutoff)))
                state = apply1_mode(state, U1, wires[0])
            elif name == "Squeezing":
                r, phi = params
                z = r * np.exp(1j * phi)
                state = apply1_mode(state, expm(0.5 * (np.conj(z) * (a1 @ a1) - z * (ad1 @ ad1))), wires[0])
            elif name == "Kerr":
                kappa = params[0]
                U1 = np.diag(np.exp(1j * kappa * (np.arange(cutoff) ** 2)))
                state = apply1_mode(state, U1, wires[0])
            elif name == "CubicPhase":
                gamma = params[0]
                state = apply1_mode(state, expm(1j * (gamma / (3.0 * hbar)) * (x_op1 @ x_op1 @ x_op1)), wires[0])
            elif name == "Beamsplitter":
                theta, phi = params
                assert n_modes == 2
                a0 = np.kron(a1, np.eye(cutoff))
                a1m = np.kron(np.eye(cutoff), a1)
                gen = theta * (np.exp(1j * phi) * (a0.conj().T @ a1m) - np.exp(-1j * phi) * (a0 @ a1m.conj().T))
                state = expm(gen) @ state
            elif name == "CrossKerr":
                kappa = params[0]
                assert n_modes == 2
                ns = np.arange(cutoff)
                phases = np.exp(1j * kappa * np.outer(ns, ns)).reshape(-1)
                state = phases * state
            else:
                raise ValueError(f"Unsupported Fock gate: {name}")

        m_type, target = measurement
        if m_type == "fock_prob":
            t_idx = 0
            for f in target:
                t_idx = t_idx * cutoff + f
            return float(np.abs(state[t_idx]) ** 2)
        if m_type == "mean_photon":
            st2 = apply1_mode(state, n_op1, target)
            return float(np.real(np.vdot(state, st2)))
        if m_type == "expval_X":
            st2 = apply1_mode(state, x_op1, target)
            return float(np.real(np.vdot(state, st2)))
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
        row_sums = np.zeros(n, dtype=complex)
        total = 0.0 + 0.0j
        old_gray = 0
        sign = -1 if (n % 2 == 1) else 1
        for k in range(1, 1 << n):
            gray = k ^ (k >> 1)
            diff = gray ^ old_gray
            col = diff.bit_length() - 1
            if gray & diff:
                row_sums += M[:, col]
            else:
                row_sums -= M[:, col]
            old_gray = gray
            sign = -sign
            total += sign * np.prod(row_sums)
        return total

    def run_dv_loqc(self, n_modes, components, input_state, output_state):
        U = np.eye(n_modes, dtype=complex)
        for name, params, modes in components:
            if name == "PS":
                U[modes[0], :] *= np.exp(1j * params[0])
            elif name == "BS":
                c, s = math.cos(params[0] / 2.0), math.sin(params[0] / 2.0)
                m0, m1 = modes
                blk = np.array([[c, 1j * s], [1j * s, c]], dtype=complex)
                U[[m0, m1], :] = blk @ U[[m0, m1], :]
            elif name == "BS_H":
                c, s = math.cos(params[0] / 2.0), math.sin(params[0] / 2.0)
                m0, m1 = modes
                blk = np.array([[c, s], [s, -c]], dtype=complex)
                U[[m0, m1], :] = blk @ U[[m0, m1], :]
            elif name == "MZI":
                theta, phi = params
                m0, m1 = modes
                bs = np.array([[1, 1j], [1j, 1]], dtype=complex) / math.sqrt(2.0)
                blk = bs @ np.diag([np.exp(1j * theta), 1.0]) @ bs @ np.diag([np.exp(1j * phi), 1.0])
                U[[m0, m1], :] = blk @ U[[m0, m1], :]
            elif name == "Unitary":
                G = np.array(params[0], dtype=float) + 1j * np.array(params[1], dtype=float)
                U = G @ U
            else:
                raise ValueError(f"Unsupported LO component: {name}")

        in_m, out_m = [], []
        for m, c in enumerate(input_state): in_m.extend([m] * c)
        for m, c in enumerate(output_state): out_m.extend([m] * c)
        if len(in_m) != len(out_m):
            return 0.0
        perm = self._permanent(U[np.ix_(out_m, in_m)])
        denom = 1.0
        for c in input_state: denom *= math.factorial(c)
        for c in output_state: denom *= math.factorial(c)
        return float(np.abs(perm / math.sqrt(denom)) ** 2)

    def run_qubit(self, n_wires, ops, measurement):
        I2 = np.eye(2, dtype=complex)
        X2 = np.array([[0, 1], [1, 0]], dtype=complex)
        Y2 = np.array([[0, -1j], [1j, 0]], dtype=complex)
        Z2 = np.array([[1, 0], [0, -1]], dtype=complex)
        H2 = np.array([[1, 1], [1, -1]], dtype=complex) / math.sqrt(2.0)
        S2 = np.array([[1, 0], [0, 1j]], dtype=complex)
        T2 = np.array([[1, 0], [0, np.exp(1j * math.pi / 4.0)]], dtype=complex)
        rx = lambda t: np.array([[math.cos(t/2), -1j*math.sin(t/2)], [-1j*math.sin(t/2), math.cos(t/2)]], dtype=complex)
        ry = lambda t: np.array([[math.cos(t/2), -math.sin(t/2)], [math.sin(t/2), math.cos(t/2)]], dtype=complex)
        rz = lambda t: np.array([[np.exp(-1j*t/2), 0], [0, np.exp(1j*t/2)]], dtype=complex)

        def apply1(st, U, w):
            s = st.reshape(1 << w, 2, 1 << (n_wires - 1 - w))
            out = np.einsum("ij,ajb->aib", U, s, optimize=True)
            return out.reshape(-1)

        def apply_ctrl(st, U, ctrl, targ):
            ten = st.reshape([2] * n_wires)
            out = ten.copy()
            sl = [slice(None)] * n_wires
            sl[ctrl] = 1
            sub = ten[tuple(sl)]
            at = targ if targ < ctrl else targ - 1
            if U is X2:
                out[tuple(sl)] = np.flip(sub, axis=at)
            else:
                out[tuple(sl)] = np.moveaxis(np.tensordot(U, sub, axes=([1], [at])), 0, at)
            return out.reshape(-1)

        state = np.zeros(1 << n_wires, dtype=complex)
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
            elif name == "SWAP": state = np.swapaxes(state.reshape([2] * n_wires), wires[0], wires[1]).reshape(-1)
            elif name == "Toffoli":
                ten = state.reshape([2] * n_wires); out = ten.copy()
                sl = [slice(None)] * n_wires; sl[wires[0]] = 1; sl[wires[1]] = 1
                at = wires[2] - sum(1 for c in (wires[0], wires[1]) if c < wires[2])
                out[tuple(sl)] = np.flip(ten[tuple(sl)], axis=at)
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
                if p != "I":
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


def _discover_adapter_path(explicit_path=None):
    candidates = []
    if explicit_path:
        candidates.append(explicit_path)
    if os.environ.get("SIMULATOR_ADAPTER_PATH"):
        candidates.append(os.environ["SIMULATOR_ADAPTER_PATH"])
    here = os.path.dirname(os.path.abspath(__file__))
    candidates.extend([
        os.path.join(here, "simulator_adapter.py"),
        os.path.join(os.path.dirname(here), "simulator_adapter.py"),
        os.path.join(os.path.dirname(here), "photonic_simulator_test_suite", "simulator_adapter.py"),
        os.path.join(os.getcwd(), "simulator_adapter.py"),
    ])
    for p in candidates:
        if p and os.path.isfile(p):
            return os.path.abspath(p)
    return None


def get_backend(name=None, adapter_path=None):
    global _CACHED_LOCAL, _CACHED_REF
    be_name = (name or os.environ.get("SIMULATOR_BACKEND", "numpy_ref")).lower()
    if be_name == "numpy_ref":
        if _CACHED_REF is None:
            _CACHED_REF = Stage3ReferenceBackend()
        return _CACHED_REF
    if be_name == "local":
        if _CACHED_LOCAL is not None and adapter_path is None:
            return _CACHED_LOCAL
        found = _discover_adapter_path(adapter_path)
        if not found:
            raise FileNotFoundError(
                "Could not locate `simulator_adapter.py` containing LocalPhotonicSimulator.\n"
                "Copy `simulator_adapter.py` into this folder or pass `--adapter-path /path/to/simulator_adapter.py`."
            )
        spec = importlib.util.spec_from_file_location("user_simulator_adapter_s3", found)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        _CACHED_LOCAL = mod.LocalPhotonicSimulator()
        return _CACHED_LOCAL
    raise ValueError(f"Unknown Stage 3 backend: {be_name}. Use 'local' or 'numpy_ref'.")


def detect_optional_capabilities(be):
    """Inspect whether the backend exposes optional native Stage 3 sampling / batch APIs."""
    return {
        "native_sample_qubit": callable(getattr(be, "sample_qubit", None)),
        "native_sample_dv_loqc": callable(getattr(be, "sample_dv_loqc", None)),
        "native_sample_cv_gaussian": callable(getattr(be, "sample_cv_gaussian", None)),
        "native_run_batch": callable(getattr(be, "run_batch", None)),
        "native_grad_circuit": callable(getattr(be, "grad_circuit", None)),
    }
