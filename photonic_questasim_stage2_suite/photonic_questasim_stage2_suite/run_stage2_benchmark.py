#!/usr/bin/env python3
"""
Photonics QuestaSim — Stage 2 Advanced Verification & Performance Benchmark Runner.

Evaluates your local photonic engine (`LocalPhotonicSimulator` / `diff_photonic_native.dll`)
across 120 advanced tests spanning 5 EDA verification pillars:
  1. invariants  : Photonic SVA (Heisenberg uncertainty, symplectic purity, norm/photon conservation,
                   Tichy/Sylvester zero-suppression, CHSH Bell Tsirelson bound 2*sqrt(2)).
  2. gradients   : Analytic parameter-shift, finite-difference convergence & 2nd-order Hessians.
  3. scaling     : High-scale performance stress (up to 18 qubits, 64 CVG modes, 12-mode/9-photon
                   Boson Sampling permanents, 48-cutoff Fock spaces).
  4. hardware    : Silicon Photonics impairments (dB insertion loss, MZI DC ratio errors, thermal
                   drift & crosstalk, HOM visibility, Ralph CNOT phase mismatch).
  5. corners     : Numerical extremes (r=4.0 squeezing, 120-gate drift, 10000*pi phase wrap,
                   6-photon bunching factorials, CVG <-> Fock cross-engine parity).

Usage:
  python run_stage2_benchmark.py --backend local --adapter-path ../simulator_adapter.py --report stage2_report.json
  python run_stage2_benchmark.py --backend local --compare-speedup --csv stage2_scaling.csv --report stage2_report.json
  python run_stage2_benchmark.py --backend numpy_ref
"""

import argparse
import csv
import importlib.util
import json
import os
import sys
import time
import numpy as np


def compute_grade(passed, total, pillar_stats, max_err):
    if total == 0:
        return "NO-RUN"
    rate = passed / total
    inv_ok = (pillar_stats.get("invariants", {}).get("fail", 0) == 0 and
              pillar_stats.get("invariants", {}).get("error", 0) == 0)
    if rate == 1.0 and inv_ok and max_err < 1e-4:
        return "QUESTASIM-GRADE (Tier-1 Verified)"
    if rate >= 0.95 and inv_ok:
        return "PRODUCTION-READY (Minor Corner Tuning Needed)"
    if rate >= 0.80:
        return "BETA-ENGINE (Needs Stability/Gradient Fixes)"
    return "ALPHA-PROTOTYPE (Core Fixes Required)"


def load_module(fpath, mod_name):
    spec = importlib.util.spec_from_file_location(mod_name, fpath)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def main():
    parser = argparse.ArgumentParser(description="Photonics QuestaSim Stage 2 Verification & Benchmark Runner")
    parser.add_argument("--backend", default="numpy_ref", choices=["local", "numpy_ref"],
                        help="Simulator backend to evaluate (default: numpy_ref)")
    parser.add_argument("--adapter-path", default=None,
                        help="Explicit path to your Stage 1 simulator_adapter.py (for --backend local)")
    parser.add_argument("--pillar", default="all",
                        choices=["all", "invariants", "gradients", "scaling", "hardware", "corners"],
                        help="Filter by Stage 2 verification pillar")
    parser.add_argument("--domain", default="all",
                        choices=["all", "cv_gaussian", "cv_fock", "dv_loqc", "qubit"],
                        help="Filter by physics domain")
    parser.add_argument("--compare-speedup", action="store_true",
                        help="Also time numpy_ref on every executed test to compute native speedup (x)")
    parser.add_argument("--report", default=None, help="Export rich JSON report path")
    parser.add_argument("--csv", default=None, help="Export per-test latency/error CSV path")
    parser.add_argument("--stop-on-fail", action="store_true", help="Halt on first failure/error")
    args = parser.parse_args()

    root = os.path.dirname(os.path.abspath(__file__))
    if root not in sys.path:
        sys.path.insert(0, root)

    with open(os.path.join(root, "manifest_stage2.json"), "r") as f:
        manifest = json.load(f)

    entries = [
        e for e in manifest
        if (args.pillar == "all" or e["pillar"] == args.pillar)
        and (args.domain == "all" or e["domain"] == args.domain)
    ]

    print("=" * 78)
    print(f"PHOTONICS QUESTASIM — STAGE 2 BENCHMARK | backend={args.backend} | tests={len(entries)}")
    print("=" * 78)

    t_suite_0 = time.perf_counter()
    passed, failed, errors = 0, 0, 0
    pillar_stats = {}
    domain_stats = {}
    latencies_ms = []
    max_abs_err = 0.0
    records = []

    for idx, entry in enumerate(entries, 1):
        pil = entry["pillar"]
        dom = entry["domain"]
        pillar_stats.setdefault(pil, {"pass": 0, "fail": 0, "error": 0, "ms": []})
        domain_stats.setdefault(dom, {"pass": 0, "fail": 0, "error": 0, "ms": []})
        fpath = os.path.join(root, entry["file"])

        rec = {
            "id": entry["id"],
            "pillar": pil,
            "domain": dom,
            "scale_tag": entry["scale_tag"],
            "file": entry["file"],
        }

        try:
            mod = load_module(fpath, f"s2_tc_{idx}")
            t0 = time.perf_counter()
            actual = float(mod.evaluate(backend=args.backend, adapter_path=args.adapter_path))
            elapsed_ms = (time.perf_counter() - t0) * 1000.0
            expected = float(mod.EXPECTED)
            abs_err = abs(actual - expected)
            ok = bool(np.isfinite(actual) and np.isclose(actual, expected, rtol=mod.RTOL, atol=mod.ATOL))

            latencies_ms.append(elapsed_ms)
            pillar_stats[pil]["ms"].append(elapsed_ms)
            domain_stats[dom]["ms"].append(elapsed_ms)

            ref_ms = None
            speedup = None
            if args.compare_speedup and args.backend != "numpy_ref":
                tr0 = time.perf_counter()
                mod.evaluate(backend="numpy_ref")
                ref_ms = (time.perf_counter() - tr0) * 1000.0
                speedup = ref_ms / max(elapsed_ms, 1e-6)

            if ok:
                passed += 1
                pillar_stats[pil]["pass"] += 1
                domain_stats[dom]["pass"] += 1
                status = "PASS"
                if abs_err > max_abs_err:
                    max_abs_err = abs_err
            else:
                failed += 1
                pillar_stats[pil]["fail"] += 1
                domain_stats[dom]["fail"] += 1
                status = "FAIL"
                print(
                    f"  [FAIL] {entry['id']:12s} ({entry['scale_tag']:28s}) | "
                    f"actual={actual:.8f} expected={expected:.8f} err={abs_err:.2e} ({elapsed_ms:.1f} ms)"
                )

            rec.update({
                "status": status,
                "actual": actual,
                "expected": expected,
                "abs_err": abs_err,
                "elapsed_ms": round(elapsed_ms, 3),
                "ref_ms": round(ref_ms, 3) if ref_ms is not None else None,
                "speedup_x": round(speedup, 2) if speedup is not None else None,
            })

            if pil == "scaling" and ok:
                sp_txt = f" | speedup={speedup:.2f}x (ref {ref_ms:.1f} ms)" if speedup is not None else ""
                print(
                    f"  [PERF] {entry['id']:12s} ({entry['scale_tag']:24s}) | "
                    f"err={abs_err:.2e} | time={elapsed_ms:7.2f} ms{sp_txt}"
                )

            records.append(rec)
            if not ok and args.stop_on_fail:
                break

        except Exception as exc:
            errors += 1
            pillar_stats[pil]["error"] += 1
            domain_stats[dom]["error"] += 1
            print(f"  [ERROR] {entry['id']:12s} ({entry['scale_tag']}): {type(exc).__name__}: {exc}")
            rec.update({"status": "ERROR", "error": f"{type(exc).__name__}: {exc}"})
            records.append(rec)
            if args.stop_on_fail:
                break

    total_sec = time.perf_counter() - t_suite_0
    p50 = float(np.percentile(latencies_ms, 50)) if latencies_ms else 0.0
    p95 = float(np.percentile(latencies_ms, 95)) if latencies_ms else 0.0
    pmax = float(np.max(latencies_ms)) if latencies_ms else 0.0
    grade = compute_grade(passed, len(records), pillar_stats, max_abs_err)

    print("\n" + "=" * 78)
    print(f"QUESTASIM STAGE 2 SCORECARD | Backend: {args.backend} | Total Time: {total_sec:.2f}s")
    print(f"OVERALL: {passed}/{len(records)} PASS | FAIL: {failed} | ERROR: {errors} | MAX ERR (PASS): {max_abs_err:.3e}")
    print(f"LATENCY: P50={p50:.2f} ms | P95={p95:.2f} ms | MAX={pmax:.2f} ms")
    print(f"GRADE  : {grade}")
    print("-" * 78)
    print("PILLAR BREAKDOWN:")
    for pil, st in pillar_stats.items():
        avg_ms = float(np.mean(st["ms"])) if st["ms"] else 0.0
        print(f"  - {pil:12s}: PASS={st['pass']:3d} | FAIL={st['fail']:3d} | ERR={st['error']:3d} | avg={avg_ms:7.2f} ms")
    print("DOMAIN BREAKDOWN:")
    for dom, st in domain_stats.items():
        avg_ms = float(np.mean(st["ms"])) if st["ms"] else 0.0
        print(f"  - {dom:12s}: PASS={st['pass']:3d} | FAIL={st['fail']:3d} | ERR={st['error']:3d} | avg={avg_ms:7.2f} ms")
    print("=" * 78)

    if args.report:
        summary_out = {
            "backend": args.backend,
            "elapsed_sec": round(total_sec, 4),
            "grade": grade,
            "totals": {"total": len(records), "pass": passed, "fail": failed, "error": errors},
            "accuracy": {"max_abs_err_passing": max_abs_err},
            "latency_ms": {"p50": round(p50, 3), "p95": round(p95, 3), "max": round(pmax, 3)},
            "pillars": {k: {"pass": v["pass"], "fail": v["fail"], "error": v["error"],
                            "avg_ms": round(float(np.mean(v["ms"])), 3) if v["ms"] else 0.0}
                        for k, v in pillar_stats.items()},
            "domains": {k: {"pass": v["pass"], "fail": v["fail"], "error": v["error"],
                            "avg_ms": round(float(np.mean(v["ms"])), 3) if v["ms"] else 0.0}
                        for k, v in domain_stats.items()},
            "results": records,
        }
        with open(args.report, "w") as rf:
            json.dump(summary_out, rf, indent=2)
        print(f"JSON benchmark report saved to: {args.report}")

    if args.csv:
        fieldnames = ["id", "pillar", "domain", "scale_tag", "status", "actual", "expected", "abs_err", "elapsed_ms", "ref_ms", "speedup_x"]
        with open(args.csv, "w", newline="") as cf:
            writer = csv.DictWriter(cf, fieldnames=fieldnames, extrasaction="ignore")
            writer.writeheader()
            writer.writerows(records)
        print(f"CSV scaling/latency table saved to: {args.csv}")

    sys.exit(0 if (failed == 0 and errors == 0) else 1)


if __name__ == "__main__":
    main()
