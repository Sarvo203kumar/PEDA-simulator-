#!/usr/bin/env python3
"""
Adapter & runner for official PennyLane device validation tests
(`test_default_qubit.py` and `test_default_gaussian.py`) against
our local Rust photonic & quantum simulator (`LocalPhotonicSimulator`).
"""
import importlib.util
import json
import os
import sys
import types
import numpy as np
import pytest

ROOT = os.path.dirname(os.path.abspath(__file__))
ADAPTER_PATH = os.path.join(
    ROOT,
    "photonic_simulator_test_suite_520",
    "photonic_simulator_test_suite",
    "simulator_adapter.py",
)
spec = importlib.util.spec_from_file_location("simulator_adapter", ADAPTER_PATH)
adapter_mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(adapter_mod)
LOCAL_SIM = adapter_mod.LocalPhotonicSimulator()

SUPPORTED_QUBIT_GATES = {
    "PauliX", "PauliY", "PauliZ", "Hadamard", "S", "T", "PhaseShift",
    "RX", "RY", "RZ", "Rot", "CNOT", "CY", "CZ", "SWAP", "ISWAP",
    "CRX", "CRY", "CRZ", "ControlledPhaseShift",
    "IsingXX", "IsingYY", "IsingZZ", "Toffoli",
}
SUPPORTED_CVG_GATES = {
    "Displacement", "Rotation", "Squeezing", "Beamsplitter", "TwoModeSqueezing",
}

UNSUPPORTED_LOG = []
_ORIG_DQ_EXECUTE = None
_ORIG_DG_APPLY = None
_ORIG_DG_EXPVAL = None
_ORIG_DG_VAR = None


def _obs_to_terms(obs):
    name = getattr(obs, "name", None)
    if name in ("PauliX", "PauliY", "PauliZ", "Identity"):
        p = {"PauliX": "X", "PauliY": "Y", "PauliZ": "Z", "Identity": "I"}[name]
        return ("expval", [(p, int(obs.wires[0]))])
    if name == "Prod":
        terms = []
        for f in obs.operands:
            sub = _obs_to_terms(f)
            if sub is None or sub[0] != "expval":
                return None
            terms.extend(sub[1])
        return ("expval", terms)
    if name == "Sum":
        ham = []
        for f in obs.operands:
            sub = _obs_to_terms(f)
            if sub is None:
                return None
            if sub[0] == "expval":
                ham.append((1.0, sub[1]))
            elif sub[0] == "hamiltonian":
                ham.extend(sub[1])
        return ("hamiltonian", ham)
    if name == "SProd":
        sub = _obs_to_terms(obs.base)
        if sub is None:
            return None
        c = float(obs.scalar)
        if sub[0] == "expval":
            return ("hamiltonian", [(c, sub[1])])
        if sub[0] == "hamiltonian":
            return ("hamiltonian", [(c * sc, t) for sc, t in sub[1]])
    return None


def _try_run_tape_local_qubit(tape):
    if tape.shots:
        return None, f"shots={tape.shots} (analytic only)"
    if len(tape.wires) == 0:
        return None, "0 wires"
    wire_map = {w: i for i, w in enumerate(tape.wires)}
    ops = []
    for op in tape.operations:
        if op.name not in SUPPORTED_QUBIT_GATES:
            return None, f"unsupported gate '{op.name}'"
        params = [float(np.asarray(p)) for p in op.data]
        wires = [wire_map[w] for w in op.wires]
        ops.append((op.name, params, wires))

    results = []
    for mp in tape.measurements:
        mtype = type(mp).__name__
        if mtype == "ExpectationMP":
            parsed = _obs_to_terms(mp.obs)
            if parsed is None:
                return None, f"unsupported observable '{type(mp.obs).__name__}'"
            kind, data = parsed
            if kind == "expval":
                remapped = [(p, wire_map[w] if w in wire_map else w) for p, w in data]
                val = LOCAL_SIM.run_qubit(len(tape.wires), ops, ("expval", remapped))
            else:
                remapped = [
                    (c, [(p, wire_map[w] if w in wire_map else w) for p, w in t])
                    for c, t in data
                ]
                val = LOCAL_SIM.run_qubit(len(tape.wires), ops, ("hamiltonian", remapped))
            results.append(np.float64(val))
        else:
            return None, f"unsupported measurement '{mtype}'"

    if len(results) == 1:
        return results[0], None
    return tuple(results), None


def install_patches():
    global _ORIG_DQ_EXECUTE, _ORIG_DG_APPLY, _ORIG_DG_EXPVAL, _ORIG_DG_VAR
    import pennylane as qml
    from pennylane.devices import DefaultQubit
    from pennylane.devices.default_gaussian import DefaultGaussian

    if not hasattr(qml, "DeviceError"):
        qml.DeviceError = qml.exceptions.DeviceError

    # Alias pennylane2 -> pennylane so HEAD test_default_qubit.py imports cleanly
    sys.modules.setdefault("pennylane2", qml)
    for mod_name, mod_obj in list(sys.modules.items()):
        if mod_name.startswith("pennylane."):
            sys.modules.setdefault("pennylane2." + mod_name[len("pennylane."):], mod_obj)

    _ORIG_DQ_EXECUTE = DefaultQubit.execute

    def patched_dq_execute(self, circuits, execution_config=None):
        is_single = not isinstance(circuits, (list, tuple))
        tapes = [circuits] if is_single else list(circuits)
        local_results = []
        all_supported = True
        for t in tapes:
            res, reason = _try_run_tape_local_qubit(t)
            if reason is not None:
                UNSUPPORTED_LOG.append({"domain": "qubit", "reason": reason})
                all_supported = False
                break
            local_results.append(res)
        if all_supported:
            return local_results[0] if is_single else tuple(local_results)
        return _ORIG_DQ_EXECUTE(self, circuits, execution_config=execution_config)

    DefaultQubit.execute = patched_dq_execute

    _ORIG_DG_APPLY = DefaultGaussian.apply
    _ORIG_DG_EXPVAL = DefaultGaussian.expval
    _ORIG_DG_VAR = DefaultGaussian.var

    def patched_dg_apply(self, operation, wires, par):
        if not hasattr(self, "_local_cvg_ops"):
            self._local_cvg_ops = []
        if operation in SUPPORTED_CVG_GATES:
            if self._local_cvg_ops is not None:
                if operation == "Displacement" and len(par) == 2 and np.iscomplexobj(par[0]):
                    c = complex(par[0])
                    p = [abs(c), float(np.angle(c))]
                elif operation == "Displacement" and len(par) == 1 and np.iscomplexobj(par[0]):
                    c = complex(par[0])
                    p = [abs(c), float(np.angle(c))]
                else:
                    p = [float(np.real(x)) for x in par]
                self._local_cvg_ops.append((operation, p, [int(w) for w in wires]))
        elif operation == "CoherentState" and len(par) == 1:
            c = complex(par[0])
            self._local_cvg_ops = [("Displacement", [abs(c), float(np.angle(c))], [int(wires[0])])]
        elif operation == "SqueezedState":
            self._local_cvg_ops = [("Squeezing", [float(par[0]), float(par[1])], [int(wires[0])])]
        elif operation == "DisplacedSqueezedState":
            self._local_cvg_ops = [
                ("Squeezing", [float(par[2]), float(par[3])], [int(wires[0])]),
                ("Displacement", [float(par[0]), float(par[1])], [int(wires[0])]),
            ]
        elif operation == "ThermalState":
            if self._local_cvg_ops is None:
                self._local_cvg_ops = []
            self._local_cvg_ops.append(("ThermalState", [float(par[0])], [int(wires[0])]))
        else:
            self._local_cvg_ops = None
            UNSUPPORTED_LOG.append({"domain": "cv_gaussian", "reason": f"unsupported op '{operation}'"})
        return _ORIG_DG_APPLY(self, operation, wires, par)

    def patched_dg_expval(self, observable, wires, par):
        ops = getattr(self, "_local_cvg_ops", None)
        if ops is not None:
            w = int(wires[0])
            if observable == "QuadX":
                return LOCAL_SIM.run_cv_gaussian(self.num_wires, ops, ("expval_X", w), hbar=self.hbar)
            if observable == "QuadP":
                return LOCAL_SIM.run_cv_gaussian(self.num_wires, ops, ("expval_P", w), hbar=self.hbar)
            if observable == "QuadOperator":
                return LOCAL_SIM.run_cv_gaussian(
                    self.num_wires, ops, ("expval_quad", (w, float(par[0]))), hbar=self.hbar
                )
            if observable == "NumberOperator":
                return LOCAL_SIM.run_cv_gaussian(self.num_wires, ops, ("mean_photon", w), hbar=self.hbar)
            if observable == "FockStateProjector":
                return LOCAL_SIM.run_cv_gaussian(
                    self.num_wires, ops, ("fock_prob", [int(x) for x in par[0]]), hbar=self.hbar
                )
            if observable == "Identity":
                return 1.0
            UNSUPPORTED_LOG.append({"domain": "cv_gaussian", "reason": f"unsupported expval '{observable}'"})
        return _ORIG_DG_EXPVAL(self, observable, wires, par)

    def patched_dg_var(self, observable, wires, par):
        ops = getattr(self, "_local_cvg_ops", None)
        if ops is not None:
            w = int(wires[0])
            if observable == "QuadX":
                return LOCAL_SIM.run_cv_gaussian(self.num_wires, ops, ("var_X", w), hbar=self.hbar)
            if observable == "QuadP":
                return LOCAL_SIM.run_cv_gaussian(self.num_wires, ops, ("var_P", w), hbar=self.hbar)
            if observable == "QuadOperator":
                return LOCAL_SIM.run_cv_gaussian(
                    self.num_wires, ops, ("var_quad", (w, float(par[0]))), hbar=self.hbar
                )
            UNSUPPORTED_LOG.append({"domain": "cv_gaussian", "reason": f"unsupported var '{observable}'"})
        return _ORIG_DG_VAR(self, observable, wires, par)

    DefaultGaussian.apply = patched_dg_apply
    DefaultGaussian.expval = patched_dg_expval
    DefaultGaussian.var = patched_dg_var


class ReportPlugin:
    def __init__(self):
        self.results = []
        self.counts = {"passed": 0, "failed": 0, "skipped": 0, "error": 0}

    @pytest.fixture
    def tol(self):
        return 1e-5

    def pytest_runtest_logreport(self, report):
        if report.when == "call" or (report.when == "setup" and report.failed):
            status = "passed" if report.passed else ("skipped" if report.skipped else ("error" if report.when == "setup" else "failed"))
            self.counts[status] += 1
            rec = {"nodeid": report.nodeid, "status": status, "duration_s": round(report.duration, 4)}
            if report.failed:
                rec["message"] = str(report.longrepr).splitlines()[-1] if report.longrepr else ""
            self.results.append(rec)


def main():
    install_patches()
    plugin = ReportPlugin()

    targets = [
        os.path.join(ROOT, "external_tests", "pennylane", "tests", "devices", "default_qubit", "test_default_qubit.py"),
        os.path.join(ROOT, "external_tests", "pennylane", "tests", "devices", "test_default_gaussian.py"),
    ]
    # Run core gate, state, and expectation-value tests from both files
    k_filter = (
        "test_basic_circuit_numpy "
        "or TestGates or TestStates "
        "or test_apply_displacement or test_apply_squeezedstate "
        "or test_expectation or test_variance_coherent_homodyne "
        "or test_gaussian_circuit or test_gaussian_identity"
    )
    rc = pytest.main(["-q", "-k", k_filter, "--tb=short", *targets], plugins=[plugin])

    # Deduplicate unsupported reasons
    reason_counts = {}
    for item in UNSUPPORTED_LOG:
        key = f"{item['domain']}: {item['reason']}"
        reason_counts[key] = reason_counts.get(key, 0) + 1

    report_path = os.path.join(ROOT, "official_pennylane_report.json")
    with open(report_path, "w") as f:
        json.dump(
            {
                "exit_code": rc,
                "counts": plugin.counts,
                "unsupported_fallbacks": reason_counts,
                "results": plugin.results,
            },
            f,
            indent=2,
        )
    print(f"\nSaved official PennyLane report to {report_path}")
    print("Counts:", plugin.counts)
    if reason_counts:
        print("Unsupported gate/observable fallbacks:", reason_counts)
    sys.exit(rc)


if __name__ == "__main__":
    main()
