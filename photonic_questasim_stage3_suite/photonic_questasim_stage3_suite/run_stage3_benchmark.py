#!/usr/bin/env python3
"""
Photonics QuestaSim — Stage 3 Production & Tier-2 EDA Benchmark Runner.

Evaluates your local photonic engine (`LocalPhotonicSimulator` / `diff_photonic_native.dll`)
across 100 Stage 3 tests spanning 5 Tier-2 production pillars (2,689 total circuit invocations):
  1. tier2_scaling        : 19–21 qubits, 96–256 CVG modes, 10–12 photon permanents, c=64–96 / 2m c=12 Fock
  2. batch_throughput     : 50–200x burst sweeps, sustained circuits/sec, FFI overhead & zero state leakage
  3. noise_and_mixed      : Stinespring Kraus T1/T2/Depolarizing, thermal bath, cascaded loss, partial distinguishability
  4. variational_training : 12–24 param gradient vectors & closed-loop 8–10 step VQE/MZI/CVG/Fock optimization
  5. finite_shots         : 20k–100k shot Pearson chi-square goodness-of-fit, TVD & 1/sqrt(N) homodyne convergence

Usage:
  python run_stage3_benchmark.py --backend local --adapter-path ../simulator_adapter.py --compare-speedup --report stage3_local_report.json --csv stage3_metrics.csv
  python run_stage3_benchmark.py --backend numpy_ref
"""

import argparse
import csv
import importlib.util
import json
import os
import sys
import time
import numpy as np


def compute_grade(passed, total, max_err):
    if total == 0:
        return "NO-RUN"
    rate = passed / total
    if rate == 1.0 and max_err < 1e-4:
        return "QUESTASIM-PRO (Tier-2 Production Verified)"
    if rate >= 0.95:
        return "PRODUCTION-CANDIDATE (Minor Corner Tuning Needed)"
    if rate >= 0.80:
        return "BETA-ENGINE (Needs Scaling/Noise Fixes)"
    return "ALPHA-PROTOTYPE (Core Fixes Required)"


def load_module(fpath, mod_name):
    spec = importlib.util.spec_from_file_location(mod_name, fpath)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def main():
    parser = argparse.ArgumentParser(description="Photonics QuestaSim Stage 3 Production Benchmark Runner")
    parser.add_argument("--backend", default="numpy_ref", choices=["local", "numpy_ref"],
                        help="Simulator backend to evaluate (default: numpy_ref)")
    parser.add_argument("--adapter-path", default=None,
                        help="Explicit path to your simulator_adapter.py (for --backend local)")
    parser.add_argument("--pillar", default="all",
                        choices=["all", "tier2_scaling", "batch_throughput", "noise_and_mixed", "variational_training", "finite_shots"],
                        help="Filter by Stage 3 verification pillar")
    parser.add_argument("--domain", default="all",
                        choices=["all", "cv_gaussian", "cv_fock", "dv_loqc", "qubit"],
                        help="Filter by physics domain")
    parser.add_argument("--compare-speedup", action="store_true",
                        help="Also time numpy_ref on every test to compute native DLL speedup (x)")
    parser.add_argument("--report", default=None, help="Export rich JSON report path")
    parser.add_argument("--csv", default=None, help="Export per-test CSV metrics path")
    parser.add_argument("--stop-on-fail", action="store_true", help="Stop on first failure/error")
    args = parser.parse_args()

    root = os.path.dirname(os.path.abspath(__file__))
    if root not in sys.path:
        sys.path.insert(0, root)

    from stage3_adapter_loader import get_backend, detect_optional_capabilities

    with open(os.path.join(root, "manifest_stage3.json"), "r") as f:
        manifest = json.load(f)

    entries = [
        e for e in manifest
        if (args.pillar == "all" or e["pillar"] == args.pillar)
        and (args.domain == "all" or e["domain"] == args.domain)
    ]

    be_probe = get_backend(args.backend, args.adapter_path)
    opt_caps = detect_optional_capabilities(be_probe)

    print("=" * 82)
    print(f"PHOTONICS QUESTASIM — STAGE 3 PRODUCTION BENCHMARK | backend={args.backend} | tests={len(entries)}")
    print("=" * 82)

    t_suite_0 = time.perf_counter()
    passed, failed, errors = 0, 0, 0
    pillar_stats = {}
    domain_stats = {}
    latencies_ms = []
    max_abs_err = 0.0
    total_sim_calls = 0
    records = []

    for idx, entry in enumerate(entries, 1):
        pil = entry["pillar"]
        dom = entry["domain"]
        sim_calls = int(entry.get("sim_calls", 1))
        pillar_stats.setdefault(pil, {"pass": 0, "fail": 0, "error": 0, "ms": [], "calls": 0})
        domain_stats.setdefault(dom, {"pass": 0, "fail": 0, "error": 0, "ms": [], "calls": 0})
        fpath = os.path.join(root, entry["file"])

        rec = {
            "id": entry["id"],
            "pillar": pil,
            "domain": dom,
            "scale_tag": entry["scale_tag"],
            "sim_calls": sim_calls,
            "file": entry["file"],
        }

        try:
            mod = load_module(fpath, f"s3_tc_{idx}")
            t0 = time.perf_counter()
            actual = float(mod.evaluate(backend=args.backend, adapter_path=args.adapter_path))
            elapsed_ms = (time.perf_counter() - t0) * 1000.0
            expected = float(mod.EXPECTED)
            abs_err = abs(actual - expected)
            ok = bool(np.isfinite(actual) and np.isclose(actual, expected, rtol=mod.RTOL, atol=mod.ATOL))

            ms_per_call = elapsed_ms / max(sim_calls, 1)
            calls_per_sec = (sim_calls / (elapsed_ms / 1000.0)) if elapsed_ms > 0 else 0.0

            latencies_ms.append(elapsed_ms)
            pillar_stats[pil]["ms"].append(elapsed_ms)
            pillar_stats[pil]["calls"] += sim_calls
            domain_stats[dom]["ms"].append(elapsed_ms)
            domain_stats[dom]["calls"] += sim_calls
            total_sim_calls += sim_calls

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
                    f"  [FAIL] {entry['id']:14s} ({entry['scale_tag']:28s}) | "
                    f"actual={actual:.8f} expected={expected:.8f} err={abs_err:.2e} ({elapsed_ms:.1f} ms)"
                )

            rec.update({
                "status": status,
                "actual": actual,
                "expected": expected,
                "abs_err": abs_err,
                "elapsed_ms": round(elapsed_ms, 3),
                "ms_per_call": round(ms_per_call, 4),
                "calls_per_sec": round(calls_per_sec, 1),
                "ref_ms": round(ref_ms, 3) if ref_ms is not None else None,
                "speedup_x": round(speedup, 2) if speedup is not None else None,
            })

            if pil in ("tier2_scaling", "batch_throughput") and ok:
                sp_txt = f" | speedup={speedup:.2f}x (ref {ref_ms:.1f} ms)" if speedup is not None else ""
                print(
                    f"  [PERF] {entry['id']:14s} ({entry['scale_tag']:26s}) | "
                    f"{elapsed_ms:7.2f} ms ({calls_per_sec:7.1f} ckt/s){sp_txt}"
                )

            records.append(rec)
            if not ok and args.stop_on_fail:
                break

        except Exception as exc:
            errors += 1
            pillar_stats[pil]["error"] += 1
            domain_stats[dom]["error"] += 1
            print(f"  [ERROR] {entry['id']:14s} ({entry['scale_tag']}): {type(exc).__name__}: {exc}")
            rec.update({"status": "ERROR", "error": f"{type(exc).__name__}: {exc}"})
            records.append(rec)
            if args.stop_on_fail:
                break

    total_sec = time.perf_counter() - t_suite_0
    p50 = float(np.percentile(latencies_ms, 50)) if latencies_ms else 0.0
    p95 = float(np.percentile(latencies_ms, 95)) if latencies_ms else 0.0
    pmax = float(np.max(latencies_ms)) if latencies_ms else 0.0
    overall_ckt_sec = total_sim_calls / max(total_sec, 1e-6)
    grade = compute_grade(passed, len(records), max_abs_err)

    # Estimate sustained per-call FFI overhead from batch_throughput pillar
    batch_recs = [r for r in records if r.get("pillar") == "batch_throughput" and r.get("status") == "PASS"]
    median_ms_per_call = float(np.median([r["ms_per_call"] for r in batch_recs])) if batch_recs else None

    print("\n" + "=" * 82)
    print(f"QUESTASIM STAGE 3 SCORECARD | Backend: {args.backend} | Total Time: {total_sec:.2f}s")
    print(f"OVERALL   : {passed}/{len(records)} PASS | FAIL: {failed} | ERROR: {errors} | MAX ERR: {max_abs_err:.3e}")
    print(f"THROUGHPUT: {total_sim_calls} circuit calls ({overall_ckt_sec:.1f} ckt/s) | Batch median={median_ms_per_call:.3f} ms/call" if median_ms_per_call is not None else f"THROUGHPUT: {total_sim_calls} circuit calls ({overall_ckt_sec:.1f} ckt/s)")
    print(f"LATENCY   : P50={p50:.2f} ms | P95={p95:.2f} ms | MAX={pmax:.2f} ms")
    print(f"GRADE     : {grade}")
    print("-" * 82)
    print("PILLAR BREAKDOWN:")
    for pil, st in pillar_stats.items():
        avg_ms = float(np.mean(st["ms"])) if st["ms"] else 0.0
        print(f"  - {pil:20s}: PASS={st['pass']:3d} | FAIL={st['fail']:3d} | ERR={st['error']:3d} | calls={st['calls']:4d} | avg={avg_ms:7.2f} ms")
    print("DOMAIN BREAKDOWN:")
    for dom, st in domain_stats.items():
        avg_ms = float(np.mean(st["ms"])) if st["ms"] else 0.0
        print(f"  - {dom:20s}: PASS={st['pass']:3d} | FAIL={st['fail']:3d} | ERR={st['error']:3d} | calls={st['calls']:4d} | avg={avg_ms:7.2f} ms")
    print("OPTIONAL NATIVE STAGE 3 APIS:", opt_caps)
    print("=" * 82)

    if args.report:
        summary_out = {
            "backend": args.backend,
            "elapsed_sec": round(total_sec, 4),
            "grade": grade,
            "totals": {"total": len(records), "pass": passed, "fail": failed, "error": errors, "total_sim_calls": total_sim_calls},
            "throughput": {"overall_circuits_per_sec": round(overall_ckt_sec, 2), "batch_median_ms_per_call": round(median_ms_per_call, 4) if median_ms_per_call is not None else None},
            "accuracy": {"max_abs_err_passing": max_abs_err},
            "latency_ms": {"p50": round(p50, 3), "p95": round(p95, 3), "max": round(pmax, 3)},
            "optional_native_capabilities": opt_caps,
            "pillars": {k: {"pass": v["pass"], "fail": v["fail"], "error": v["error"], "calls": v["calls"],
                            "avg_ms": round(float(np.mean(v["ms"])), 3) if v["ms"] else 0.0}
                        for k, v in pillar_stats.items()},
            "domains": {k: {"pass": v["pass"], "fail": v["fail"], "error": v["error"], "calls": v["calls"],
                            "avg_ms": round(float(np.mean(v["ms"])), 3) if v["ms"] else 0.0}
                        for k, v in domain_stats.items()},
            "results": records,
        }
        with open(args.report, "w") as rf:
            json.dump(summary_out, rf, indent=2)
        print(f"JSON benchmark report saved to: {args.report}")

    if args.csv:
        fieldnames = ["id", "pillar", "domain", "scale_tag", "sim_calls", "status", "actual", "expected", "abs_err", "elapsed_ms", "ms_per_call", "calls_per_sec", "ref_ms", "speedup_x"]
        with open(args.csv, "w", newline="") as cf:
            writer = csv.DictWriter(cf, fieldnames=fieldnames, extrasaction="ignore")
            writer.writeheader()
            writer.writerows(records)
        print(f"CSV benchmark table saved to: {args.csv}")

    sys.exit(0 if (failed == 0 and errors == 0) else 1)


if __name__ == "__main__":
    main()
