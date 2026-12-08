#!/usr/bin/env python3
"""
Master Test Runner for the 520-File Photonic & Quantum Simulator Test Suite.

Usage examples:
  python run_suite.py --backend numpy_ref
  python run_suite.py --backend local --domain cv_gaussian
  python run_suite.py --backend pennylane --domain qubit
  python run_suite.py --backend perceval --domain dv_loqc
  python run_suite.py --backend local --report regression_report.json
"""
import argparse
import importlib.util
import json
import os
import sys
import time
import numpy as np


def main():
    parser = argparse.ArgumentParser(description="Run Photonic Simulator 520-File Validation Suite")
    parser.add_argument("--backend", default="numpy_ref",
                        choices=["numpy_ref", "local", "pennylane", "perceval", "sf"],
                        help="Target simulator backend (default: numpy_ref)")
    parser.add_argument("--domain", default="all",
                        choices=["all", "cv_gaussian", "cv_fock", "dv_loqc", "qubit"],
                        help="Filter by physics domain")
    parser.add_argument("--tol", type=float, default=None,
                        help="Override relative tolerance (default: per-file 1e-4)")
    parser.add_argument("--report", default=None,
                        help="Optional path to save detailed JSON pass/fail report")
    parser.add_argument("--stop-on-fail", action="store_true",
                        help="Stop immediately on first failure")
    args = parser.parse_args()

    root = os.path.dirname(os.path.abspath(__file__))
    if root not in sys.path:
        sys.path.insert(0, root)

    with open(os.path.join(root, "manifest.json"), "r") as f:
        manifest = json.load(f)

    entries = [e for e in manifest if args.domain == "all" or e["domain"] == args.domain]
    print(f"Running {len(entries)} test files on backend='{args.backend}' (domain='{args.domain}')...")

    t0 = time.time()
    passed, failed, errors = 0, 0, 0
    domain_stats = {}
    results = []

    for idx, entry in enumerate(entries, 1):
        dom = entry["domain"]
        domain_stats.setdefault(dom, {"pass": 0, "fail": 0, "error": 0})
        fpath = os.path.join(root, entry["file"])
        try:
            spec = importlib.util.spec_from_file_location(f"tc_{idx}", fpath)
            mod = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(mod)
            actual = mod.evaluate(args.backend)
            expected = mod.EXPECTED
            rtol = args.tol if args.tol is not None else mod.RTOL
            atol = mod.ATOL
            ok = bool(np.isclose(actual, expected, rtol=rtol, atol=atol))
            if ok:
                passed += 1
                domain_stats[dom]["pass"] += 1
                status = "PASS"
            else:
                failed += 1
                domain_stats[dom]["fail"] += 1
                status = "FAIL"
                print(f"  [FAIL] {entry['id']} ({entry['file']}): actual={actual:.8f}, expected={expected:.8f}")
            results.append({
                "id": entry["id"], "file": entry["file"], "domain": dom,
                "status": status, "actual": actual, "expected": expected,
                "abs_err": abs(actual - expected)
            })
            if not ok and args.stop_on_fail:
                break
        except Exception as exc:
            errors += 1
            domain_stats[dom]["error"] += 1
            print(f"  [ERROR] {entry['id']} ({entry['file']}): {type(exc).__name__}: {exc}")
            results.append({
                "id": entry["id"], "file": entry["file"], "domain": dom,
                "status": "ERROR", "error": f"{type(exc).__name__}: {exc}"
            })
            if args.stop_on_fail:
                break

    elapsed = time.time() - t0
    print("\n" + "=" * 68)
    print(f"SUMMARY | Backend: {args.backend} | Elapsed: {elapsed:.2f}s")
    print(f"TOTAL: {len(results)} | PASS: {passed} | FAIL: {failed} | ERROR: {errors}")
    for dom, st in domain_stats.items():
        print(f"  - {dom:14s}: PASS={st['pass']:3d} | FAIL={st['fail']:3d} | ERROR={st['error']:3d}")
    print("=" * 68)

    if args.report:
        with open(args.report, "w") as rf:
            json.dump({"backend": args.backend, "elapsed_sec": elapsed,
                       "summary": domain_stats, "results": results}, rf, indent=2)
        print(f"Detailed report saved to {args.report}")

    sys.exit(0 if (failed == 0 and errors == 0) else 1)


if __name__ == "__main__":
    main()
