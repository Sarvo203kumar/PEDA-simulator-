#!/usr/bin/env python3
"""Parallel QuestaSim (vlog/vsim) runner & comparison report against sim_cli.

Probes `vlog` and `vsim` strictly from system `PATH` (never substituting
workspace binaries such as `dist/questasim_win64` or `target/*/vsim.exe`).
When QuestaSim is runnable, executes all `regress-sv.list` tests in parallel
inside isolated temporary work directories and compares per-test verdicts and
outputs against the `sim_cli` report. When QuestaSim is blocked (e.g.,
Windows `[WinError 623] {Illegal System DLL Relocation}`), missing, or
unlicensed, fails fast and emits full PE/OS diagnostics alongside the 501-test
`sim_cli` baseline, the 7 skipped backslash-continued entries, and documented
`ivtest` vs IEEE 1800-2023 divergences.
"""

from __future__ import annotations

import argparse
import concurrent.futures
from collections import Counter
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import platform
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from typing import Any, Dict, List, Optional, Sequence, Tuple

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(REPO_ROOT) not in sys.path:
    sys.path.insert(0, str(REPO_ROOT))

import run_1000_rtl_tests as harness  # noqa: E402


PASS_LINE_RE = re.compile(r"\bPASSED\b|\*-\*\s*All Finished\s*\*-\*")
FAIL_LINE_RE = re.compile(r"\b(?:FAILED|ERROR|FATAL)\b", re.IGNORECASE)
ZERO_ERR_RE = re.compile(r"\b0\s+errors?\b", re.IGNORECASE)
QUESTA_LICENSE_ERR_RE = re.compile(
    r"(?:Unable to checkout a license|FLEXnet|License checkout failed|No such feature exists)",
    re.IGNORECASE,
)
QUESTA_ERR_RE = re.compile(r"^(?:#\s*)?\*\*\s*(?:Error|Fatal)(?:\s*\([^)]*\))?:", re.IGNORECASE)


def read_pe_diagnostics(exe_path: Optional[str]) -> Dict[str, Any]:
    if not exe_path:
        return {"path": None, "exists": False, "error": "Not found on PATH"}
    p = Path(exe_path)
    info: Dict[str, Any] = {
        "path": str(p),
        "exists": p.is_file(),
    }
    if not p.is_file():
        info["error"] = "File does not exist"
        return info
    try:
        data = p.read_bytes()
        info["size_bytes"] = len(data)
        if len(data) < 0x40 or data[:2] != b"MZ":
            info["error"] = "Not a valid MZ executable"
            return info
        e_lfanew = struct.unpack_from("<I", data, 0x3C)[0]
        if e_lfanew + 24 > len(data) or data[e_lfanew : e_lfanew + 4] != b"PE\x00\x00":
            info["error"] = "Invalid PE header signature"
            return info
        coff_off = e_lfanew + 4
        machine, num_sections, time_date_stamp, _, _, opt_size, characteristics = struct.unpack_from(
            "<HHIIIHH", data, coff_off
        )
        opt_off = coff_off + 20
        magic = struct.unpack_from("<H", data, opt_off)[0] if opt_size >= 2 else 0
        if magic == 0x020B and opt_size >= 0x48:
            image_base = struct.unpack_from("<Q", data, opt_off + 24)[0]
            dll_characteristics = struct.unpack_from("<H", data, opt_off + 70)[0]
            pe_kind = "PE32+"
        elif magic == 0x010B and opt_size >= 0x48:
            image_base = struct.unpack_from("<I", data, opt_off + 28)[0]
            dll_characteristics = struct.unpack_from("<H", data, opt_off + 70)[0]
            pe_kind = "PE32"
        else:
            image_base = 0
            dll_characteristics = 0
            pe_kind = f"unknown(0x{magic:04x})"
        aslr = bool(dll_characteristics & 0x0040)
        high_entropy_va = bool(dll_characteristics & 0x0020)
        nx_compat = bool(dll_characteristics & 0x0100)
        info.update(
            {
                "pe_format": pe_kind,
                "machine": f"0x{machine:04x}",
                "magic": f"0x{magic:04x}",
                "num_sections": num_sections,
                "coff_timestamp_utc": datetime.fromtimestamp(time_date_stamp, tz=timezone.utc).isoformat(),
                "characteristics": f"0x{characteristics:04x}",
                "image_base": f"0x{image_base:016x}",
                "dll_characteristics": f"0x{dll_characteristics:04x}",
                "ASLR": aslr,
                "high_entropy_va": high_entropy_va,
                "nx_compat": nx_compat,
            }
        )
    except Exception as exc:  # pragma: no cover - defensive
        info["error"] = str(exc)
    return info


def get_os_info() -> Dict[str, Any]:
    info: Dict[str, Any] = {
        "system": platform.system(),
        "release": platform.release(),
        "version": platform.version(),
        "platform": platform.platform(),
        "machine": platform.machine(),
    }
    if hasattr(sys, "getwindowsversion"):
        wv = sys.getwindowsversion()
        info["windows_version"] = f"{wv.major}.{wv.minor}.{wv.build}"
        info["windows_version_full"] = f"{wv.major}.{wv.minor}.{wv.build}.0"
    return info


def is_workspace_tool(path_str: Optional[str]) -> bool:
    if not path_str:
        return False
    try:
        resolved = Path(path_str).resolve()
        return resolved.is_relative_to(REPO_ROOT.resolve())
    except Exception:
        return False


def probe_questasim_on_path() -> Dict[str, Any]:
    vlog_path = shutil.which("vlog")
    vsim_path = shutil.which("vsim")
    vlib_path = shutil.which("vlib")
    vdir_path = shutil.which("vdir")

    # Never substitute workspace fake/stub QuestaSim binaries (e.g. dist/questasim_win64 or target/*/vsim.exe).
    if any(is_workspace_tool(p) for p in (vlog_path, vsim_path, vlib_path)):
        return {
            "status": "MISSING",
            "vlog_path": vlog_path,
            "vsim_path": vsim_path,
            "vlib_path": vlib_path,
            "vdir_path": vdir_path,
            "modelsim_ini": None,
            "lm_license_file": os.environ.get("LM_LICENSE_FILE"),
            "license_summary": "Only workspace binary found; refusing to substitute repo dist/target binaries.",
            "os_info": get_os_info(),
            "commands_probed": [],
            "error_type": "WorkspaceBinaryRejected",
            "winerror": None,
            "error_message": "Refused workspace dist/target binary; genuine QuestaSim not on PATH.",
            "pe_diagnostics": [],
        }

    modelsim_ini: Optional[str] = None
    for candidate_exe in (vlog_path, vsim_path, vlib_path):
        if candidate_exe:
            cand = Path(candidate_exe).resolve().parent.parent / "modelsim.ini"
            if cand.is_file():
                modelsim_ini = str(cand)
                break

    lm_lic = os.environ.get("LM_LICENSE_FILE") or os.environ.get("MGLS_LICENSE_FILE")
    lic_summary = "unset"
    if lm_lic:
        lic_p = Path(lm_lic)
        if lic_p.is_file():
            lic_summary = f"file exists ({lic_p.stat().st_size} bytes)"
        else:
            lic_summary = f"configured path/server ({lm_lic})"

    pe_diagnostics = [
        read_pe_diagnostics(vlog_path),
        read_pe_diagnostics(vsim_path),
        read_pe_diagnostics(vlib_path),
    ]

    if not vlog_path or not vsim_path:
        return {
            "status": "MISSING",
            "vlog_path": vlog_path,
            "vsim_path": vsim_path,
            "vlib_path": vlib_path,
            "vdir_path": vdir_path,
            "modelsim_ini": modelsim_ini,
            "lm_license_file": lm_lic,
            "license_summary": lic_summary,
            "os_info": get_os_info(),
            "commands_probed": [],
            "error_type": "FileNotFoundError",
            "winerror": None,
            "error_message": "Missing vlog or vsim on system PATH.",
            "pe_diagnostics": pe_diagnostics,
        }

    commands_probed: List[Dict[str, Any]] = []
    status = "OK"
    error_type: Optional[str] = None
    winerror: Optional[int] = None
    error_message: Optional[str] = None

    for tool_name, exe in (("vlog", vlog_path), ("vsim", vsim_path)):
        cmd = [exe, "-version"]
        entry: Dict[str, Any] = {"tool": tool_name, "cmd": cmd}
        try:
            proc = subprocess.run(cmd, capture_output=True, text=True, timeout=10)
            entry["returncode"] = proc.returncode
            entry["stdout"] = (proc.stdout or "").strip()
            entry["stderr"] = (proc.stderr or "").strip()
            combined = f"{proc.stdout or ''}\n{proc.stderr or ''}".strip()
            if QUESTA_LICENSE_ERR_RE.search(combined):
                status = "UNLICENSED"
                error_type = "LicenseCheckoutError"
                error_message = combined[:500]
            elif proc.returncode != 0:
                status = "UNRUNNABLE_ENV_ERROR"
                error_type = f"ExitCode_{proc.returncode}"
                error_message = combined[:500] or f"{tool_name} -version exited with {proc.returncode}"
        except OSError as exc:
            entry["exception"] = type(exc).__name__
            entry["winerror"] = getattr(exc, "winerror", None)
            entry["strerror"] = str(exc)
            status = "UNRUNNABLE_ENV_ERROR"
            error_type = type(exc).__name__
            winerror = getattr(exc, "winerror", None)
            error_message = str(exc)
        except subprocess.TimeoutExpired as exc:
            entry["exception"] = "TimeoutExpired"
            status = "UNRUNNABLE_ENV_ERROR"
            error_type = "TimeoutExpired"
            error_message = f"{tool_name} -version timed out after {exc.timeout}s"
        commands_probed.append(entry)
        if status != "OK":
            break

    return {
        "status": status,
        "vlog_path": vlog_path,
        "vsim_path": vsim_path,
        "vlib_path": vlib_path,
        "vdir_path": vdir_path,
        "modelsim_ini": modelsim_ini,
        "lm_license_file": lm_lic,
        "license_summary": lic_summary,
        "os_info": get_os_info(),
        "commands_probed": commands_probed,
        "error_type": error_type,
        "winerror": winerror,
        "error_message": error_message,
        "pe_diagnostics": pe_diagnostics,
    }


def parse_regress_extras(list_path: Path) -> Tuple[Dict[str, Dict[str, Any]], List[Dict[str, Any]]]:
    """Extract extra per-test Questa flags (`-u`, `-pfileline=1`, `unordered=`) and
    backslash-continued multi-line entries skipped by `load_ivtest_regress_list`.
    """
    base_dir = list_path.parent
    gold_root = base_dir / "gold"
    raw_lines = list_path.read_text(encoding="utf-8", errors="ignore").splitlines()
    per_test_meta: Dict[str, Dict[str, Any]] = {}
    skipped_multiline: List[Dict[str, Any]] = []

    i = 0
    while i < len(raw_lines):
        raw = raw_lines[i]
        stripped = raw.split("#", 1)[0].strip()
        if not stripped:
            i += 1
            continue
        if stripped.endswith("\\"):
            joined_parts = [stripped[:-1].strip()]
            j = i + 1
            while j < len(raw_lines):
                nxt = raw_lines[j].split("#", 1)[0].strip()
                if nxt.endswith("\\"):
                    joined_parts.append(nxt[:-1].strip())
                    j += 1
                else:
                    if nxt:
                        joined_parts.append(nxt)
                    break
            joined = " ".join(joined_parts)
            parts = joined.split()
            if len(parts) >= 3:
                name, mode_field, rel_dir = parts[0], parts[1], parts[2]
                entry_v = base_dir / rel_dir / f"{name}.v"
                entry_sv = base_dir / rel_dir / f"{name}.sv"
                entry = entry_v if entry_v.is_file() else entry_sv
                tid = f"{rel_dir}/{entry.name}" if entry.is_file() else f"{rel_dir}/{name}"
                skipped_multiline.append(
                    {
                        "test_id": tid,
                        "line_number": i + 1,
                        "mode_field": mode_field,
                        "rel_dir": rel_dir,
                        "extra_tokens": parts[3:],
                        "regress_line": joined,
                        "reason": (
                            "Skipped by run_1000_rtl_tests.py:load_ivtest_regress_list because "
                            "splitlines() does not join trailing backslash line continuations"
                        ),
                    }
                )
            i = j + 1
            continue

        parts = stripped.split()
        if len(parts) >= 3:
            name, mode_field, rel_dir = parts[0], parts[1], parts[2]
            mode_tokens = [m.strip() for m in mode_field.split(",") if m.strip()]
            entry_v = base_dir / rel_dir / f"{name}.v"
            entry_sv = base_dir / rel_dir / f"{name}.sv"
            entry = entry_v if entry_v.is_file() else entry_sv
            if entry.is_file():
                tid = f"{rel_dir}/{entry.name}"
                unordered_gold: Optional[Path] = None
                for extra in parts[3:]:
                    if extra.startswith("unordered="):
                        cand = gold_root / extra.split("=", 1)[1].strip()
                        if cand.is_file():
                            unordered_gold = cand
                per_test_meta[tid] = {
                    "mode_field": mode_field,
                    "mode_kind": mode_tokens[0] if mode_tokens else "normal",
                    "separate_cu": "-u" in mode_tokens,
                    "fileline_macro": "-pfileline=1" in mode_tokens,
                    "unordered_gold": str(unordered_gold) if unordered_gold else None,
                }
        i += 1

    return per_test_meta, skipped_multiline


def discover_questa_tops(vdir_exe: Optional[str], work_dir: Path, source_files: Sequence[Path], env: Dict[str, str]) -> List[str]:
    if vdir_exe:
        try:
            proc = subprocess.run(
                [vdir_exe, "-lib", "work"],
                cwd=work_dir,
                env=env,
                capture_output=True,
                text=True,
                timeout=10,
            )
            if proc.returncode == 0:
                tops: List[str] = []
                for ln in (proc.stdout or "").splitlines():
                    m = re.match(r"^\s*(?:MODULE|PROGRAM)\s+([A-Za-z_][A-Za-z0-9_$]*)", ln, re.IGNORECASE)
                    if m:
                        tops.append(m.group(1))
                if tops:
                    return tops
        except Exception:
            pass
    tops = []
    for src in source_files:
        txt = src.read_text(encoding="utf-8", errors="ignore")
        for m in re.finditer(r"^\s*(?:module|program|macromodule)\s+([A-Za-z_][A-Za-z0-9_$]*)", txt, re.MULTILINE):
            if m.group(1) not in tops:
                tops.append(m.group(1))
    return tops


def strip_questa_transcript(stdout_text: str) -> str:
    kept: List[str] = []
    for raw in stdout_text.splitlines():
        s = raw.rstrip()
        if not s:
            continue
        if (
            s.startswith("//  Questa Sim")
            or s.startswith("//  Version ")
            or s.startswith("# vsim ")
            or s.startswith("# Start time:")
            or s.startswith("# End time:")
            or s.startswith("# Loading ")
            or s.startswith("# ** Note: $finish")
            or s.startswith("#    Time: ")
            or s.startswith("# Errors: ")
        ):
            continue
        if s.startswith("# "):
            s = s[2:]
        kept.append(s)
    return "\n".join(kept).strip()


def run_single_questa_test(
    spec: harness.TestSpec,
    extra_meta: Dict[str, Any],
    probe: Dict[str, Any],
    timeout_sec: float,
) -> Dict[str, Any]:
    vlog_exe = probe["vlog_path"]
    vsim_exe = probe["vsim_path"]
    vlib_exe = probe["vlib_path"] or str(Path(vlog_exe).with_name("vlib.EXE" if os.name == "nt" else "vlib"))
    vdir_exe = probe.get("vdir_path")

    env = os.environ.copy()
    if probe.get("modelsim_ini"):
        env["MODELSIM"] = probe["modelsim_ini"]

    with tempfile.TemporaryDirectory(prefix="questa_run_") as tmp:
        tmp_path = Path(tmp)
        try:
            subprocess.run([vlib_exe, "work"], cwd=tmp_path, env=env, capture_output=True, text=True, timeout=timeout_sec)

            vlog_cmd: List[str] = [vlog_exe, "-sv", "-work", "work", "-nologo"]
            if not extra_meta.get("separate_cu"):
                vlog_cmd.append("-mfcu")
            for inc in spec.incdirs:
                vlog_cmd.append(f"+incdir+{inc.resolve()}")
            for df in spec.defines:
                vlog_cmd.append(f"+define+{df}")
            vlog_cmd.extend(str(f.resolve()) for f in spec.source_files)

            cproc = subprocess.run(
                vlog_cmd,
                cwd=tmp_path,
                env=env,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=timeout_sec,
            )
            c_out = ((cproc.stdout or "") + "\n" + (cproc.stderr or "")).strip()
            if cproc.returncode != 0 or any(QUESTA_ERR_RE.match(l.strip()) for l in c_out.splitlines()):
                sig = next((l.strip() for l in c_out.splitlines() if QUESTA_ERR_RE.match(l.strip())), f"vlog exit {cproc.returncode}")
                status = "XFAIL" if spec.expect_fail else "COMPILE_ERR"
                return {
                    "questa_status": status,
                    "questa_error_signature": sig[:200],
                    "questa_excerpt": "\n".join(c_out.splitlines()[-8:])[:600],
                }

            if spec.compile_only:
                return {
                    "questa_status": "XPASS" if spec.expect_fail else "PASS",
                    "questa_error_signature": "",
                    "questa_excerpt": "\n".join(c_out.splitlines()[-4:])[:600],
                }

            tops = [spec.top_module] if spec.top_module else discover_questa_tops(vdir_exe, tmp_path, spec.source_files, env)
            vsim_cmd: List[str] = [vsim_exe, "-c", "-work", "work", "-nologo"]
            for p in spec.params:
                if "=" in p:
                    lhs, rhs = p.split("=", 1)
                    vsim_cmd.append(f"-g/{lhs.replace('.', '/')}={rhs}")
            vsim_cmd.extend(["-do", "onerror {quit -code 1}; onbreak {resume}; run -all; quit -f"])
            vsim_cmd.extend(tops)

            sproc = subprocess.run(
                vsim_cmd,
                cwd=tmp_path,
                env=env,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=timeout_sec,
            )
            s_raw = (sproc.stdout or "") + "\n" + (sproc.stderr or "")
            cleaned = strip_questa_transcript(s_raw)
            has_err = sproc.returncode != 0 or any(QUESTA_ERR_RE.match(l.strip()) for l in s_raw.splitlines())

            gold_mismatch = False
            fail_sig = ""
            if not has_err and spec.gold_file and spec.gold_file.is_file():
                exp_lines = [
                    ln.rstrip()
                    for ln in spec.gold_file.read_text(encoding="utf-8", errors="ignore").splitlines()
                    if ln.strip() and ": warning:" not in ln and ": sorry:" not in ln
                ]
                if exp_lines and cleaned != "\n".join(exp_lines).strip():
                    gold_mismatch = True
                    fail_sig = f"Gold mismatch vs {spec.gold_file.name}"
            elif not has_err and extra_meta.get("unordered_gold"):
                ug = Path(extra_meta["unordered_gold"])
                exp_sorted = sorted(ln.rstrip() for ln in ug.read_text(encoding="utf-8", errors="ignore").splitlines() if ln.strip())
                act_sorted = sorted(ln.rstrip() for ln in cleaned.splitlines() if ln.strip())
                if exp_sorted and act_sorted != exp_sorted:
                    gold_mismatch = True
                    fail_sig = f"Unordered mismatch vs {ug.name}"

            has_pass_msg = bool(PASS_LINE_RE.search(cleaned))
            has_fail_msg = any(FAIL_LINE_RE.search(l) and not ZERO_ERR_RE.search(l) for l in cleaned.splitlines())

            if has_err or has_fail_msg or gold_mismatch:
                status = "XFAIL" if spec.expect_fail else "SIM_FAIL"
                sig = fail_sig or next((l.strip() for l in s_raw.splitlines() if QUESTA_ERR_RE.match(l.strip())), "QuestaSim failure")
            elif spec.require_passed_msg and not extra_meta.get("unordered_gold") and not has_pass_msg:
                status = "XFAIL" if spec.expect_fail else "SIM_FAIL"
                sig = "Missing PASS/All Finished marker"
            else:
                status = "XPASS" if spec.expect_fail else "PASS"
                sig = ""

            return {
                "questa_status": status,
                "questa_error_signature": sig[:200],
                "questa_excerpt": "\n".join(cleaned.splitlines()[-8:])[:600],
            }
        except subprocess.TimeoutExpired:
            return {
                "questa_status": "TIMEOUT",
                "questa_error_signature": f"Timeout after {timeout_sec:.1f}s",
                "questa_excerpt": "",
            }
        except OSError as exc:
            return {
                "questa_status": "UNRUNNABLE_ENV_ERROR",
                "questa_error_signature": f"{type(exc).__name__}: {exc}"[:200],
                "questa_excerpt": "",
            }


def build_divergences_catalog() -> List[Dict[str, Any]]:
    return [
        {
            "category": "Icarus Unsupported Feature (`sorry:` in gold)",
            "tests": ["ivltests/br1005.v"],
            "ivtest_expectation": "br1005.gold expects `sorry: SV queues inside classes are not yet supported.`",
            "ieee1800_questa_behavior": "Queues inside classes are valid IEEE 1800-2023 §7.10 / §8 and compile/simulate cleanly in QuestaSim.",
            "notes": "Follow IEEE 1800-2023 / QuestaSim behavior; document Icarus `sorry:` divergence.",
        },
        {
            "category": "Icarus Synthesis Warning Prose & Unfiltered Lowercase `warning:`",
            "tests": [
                "ivltests/always_comb_warn.v",
                "ivltests/always_ff_warn.v",
                "ivltests/always_ff_warn_sens.v",
                "ivltests/always_latch_warn.v",
            ],
            "ivtest_expectation": "Gold files expect Icarus-specific synthesis warning strings (and `always_ff_warn_sens.gold` uses `line warning:` without `: warning:`, bypassing harness filtering).",
            "ieee1800_questa_behavior": "IEEE 1800-2023 §9.2.2 and QuestaSim allow or emit tool-specific diagnostic wording rather than Icarus prose.",
            "notes": "Tool diagnostic wording is implementation-defined; behavioral simulation passes.",
        },
        {
            "category": "Priority / Unique Case Unhandled-Value Warnings",
            "tests": ["ivltests/case_priority.v", "ivltests/case_unique.v"],
            "ivtest_expectation": "Gold files expect Icarus `WARNING: ... value is unhandled` plus `vvp.tgt sorry: Case unique/unique0 qualities are ignored.`",
            "ieee1800_questa_behavior": "IEEE 1800-2023 §12.5.3 requires runtime violation warnings on unmatched/multiple-matched unique/priority cases without `vvp.tgt sorry:`.",
            "notes": "Diagnostic formatting differs from Icarus.",
        },
        {
            "category": "Immediate Assertion Default Message Format",
            "tests": ["ivltests/sv_immediate_assert.v", "ivltests/sv_immediate_assume.v"],
            "ivtest_expectation": "Gold files expect Icarus `ERROR: ./ivltests/...` + `Time: 0  Scope: test` output.",
            "ieee1800_questa_behavior": "IEEE 1800-2023 §16.3 defines immediate assertion failure severity and default reporting without mandating Icarus's exact `ERROR:`/`Scope:` layout.",
            "notes": "QuestaSim emits `# ** Error: Assertion error.` format.",
        },
        {
            "category": "Queue & Assignment Pattern Runtime Warnings",
            "tests": [
                "ivltests/sv_queue_real.v",
                "ivltests/sv_queue_real_bounded.v",
                "ivltests/sv_queue_string.v",
                "ivltests/sv_queue_string_bounded.v",
                "ivltests/sv_queue_vec.v",
                "ivltests/sv_queue_vec_bounded.v",
            ],
            "ivtest_expectation": "Gold files expect Icarus capital-W `Warning:` messages (`skipping delete(0) on empty queue`, `pop_front() on empty queue`, `Array pattern assignment has more elements...`).",
            "ieee1800_questa_behavior": "IEEE 1800-2023 §7.10.2 specifies empty queue pop/delete return defaults and bounded truncation without mandating Icarus warning text.",
            "notes": "Six tests share this gold prose divergence.",
        },
        {
            "category": "System Function Called as Task Warning",
            "tests": ["ivltests/sys_func_as_task.v"],
            "ivtest_expectation": "sys_func_as_task.gold expects `./ivltests/sys_func_as_task.v:7: Warning: Calling system function $sscanf() as a task.`",
            "ieee1800_questa_behavior": "IEEE 1800-2023 §13.4 / §21.3 allows discarding non-void function returns (or emits tool-specific lint); QuestaSim does not emit Icarus's `Warning:` string.",
            "notes": "Harness filters `: warning:` lowercase only, not capital-W `: Warning:`.",
        },
        {
            "category": "Relative `./ivltests/...` Path in `__FILE__` Gold Files",
            "tests": ["ivltests/fileline.v", "ivltests/fileline2.v", "ivltests/line_directive.v"],
            "ivtest_expectation": "Gold files expect `./ivltests/<name>.v` because `vvp_reg.pl` invokes `iverilog` from `ivtest-master/ivtest-master`.",
            "ieee1800_questa_behavior": "IEEE 1800-2023 §22.13 specifies `` `__FILE__ `` expands to the file path passed to the compiler; `run_1000_rtl_tests.py` runs inside a per-test temp `cwd` and passes resolved absolute paths (`D:\\...\\ivltests\\fileline.v`).",
            "notes": "After M1 multi-root elaboration + `` `__FILE__ `` backslash escape fixes, `fileline.v` runs `aaa` and `bbb` and prints `<abs_path>\\nPASSED`, differing only on absolute vs `./ivltests/` prefix.",
        },
        {
            "category": "Default `%d` Fixed-Width Space Padding",
            "tests": [
                "ivltests/final.v",
                "ivltests/br1027d.v",
                "ivltests/function12.v",
                "ivltests/two_state_display.v",
            ],
            "ivtest_expectation": "Gold files expect IEEE-compliant fixed-width space-padded `%d` (e.g., `x =  3, PASSED` for 8-bit `reg [7:0] x = 3`).",
            "ieee1800_questa_behavior": "Matches IEEE 1800-2023 Table 21-2 and QuestaSim (`pad_ints = true` enabled in `sim_cli` in M1).",
            "notes": "Aligns `sim_cli` with QuestaSim / IEEE 1800-2023.",
        },
    ]


def compute_agreement_bucket(sim_status: str, questa_status: str) -> str:
    if questa_status in ("UNRUNNABLE_ENV_ERROR", "MISSING", "UNLICENSED", "SKIPPED_DUE_TO_ENV"):
        return f"QUESTA_UNAVAILABLE ({questa_status})"
    sim_ok = sim_status in ("PASS", "XFAIL")
    q_ok = questa_status in ("PASS", "XFAIL")
    if sim_status == questa_status:
        return "EXACT_MATCH"
    if sim_ok and q_ok:
        return "BOTH_EXPECTATION_OK"
    if q_ok and not sim_ok:
        return "QUESTA_OK_SIM_CLI_FAIL"
    if sim_ok and not q_ok:
        return "SIM_CLI_OK_QUESTA_FAIL"
    return "BOTH_FAIL_DIFFERENT"


def _md_cell(text: Any) -> str:
    s = str("" if text is None else text)
    return (
        s.replace("\x00", "\\0")
        .replace("\r\n", " ")
        .replace("\r", " ")
        .replace("\n", " ")
        .replace("|", "/")
        .strip()
    )


def render_markdown_report(report: Dict[str, Any]) -> str:
    probe = report["questa_probe"]
    base = report["sim_cli_baseline_summary"]
    comp = report["comparison_summary"]
    skipped = report["skipped_multiline_entries"]
    divs = report["ivtest_vs_ieee1800_divergences"]
    results = report["results"]

    lines: List[str] = [
        "# QuestaSim vs `sim_cli` Comparison Report (`ivtest` `regress-sv.list`)",
        "",
        f"- **Generated (UTC)**: `{report['generated_at_utc']}`",
        f"- **Regress List**: `{report['regress_list_path']}`",
        f"- **Baseline `sim_cli` Report**: `{report['baseline_report_path']}`",
        f"- **QuestaSim Probe Status**: `{probe['status']}`",
        "",
        "## 1. QuestaSim Startup Probe & Environment Diagnostics",
        "",
        f"- **vlog on PATH**: `{probe.get('vlog_path')}`",
        f"- **vsim on PATH**: `{probe.get('vsim_path')}`",
        f"- **vlib on PATH**: `{probe.get('vlib_path')}`",
        f"- **modelsim.ini**: `{probe.get('modelsim_ini')}`",
        f"- **LM_LICENSE_FILE**: `{probe.get('lm_license_file')}` ({probe.get('license_summary')})",
        f"- **OS Info**: `{probe['os_info'].get('platform')}` (Windows `{probe['os_info'].get('windows_version_full', probe['os_info'].get('version'))}`)",
    ]
    if probe.get("error_type"):
        lines.extend(
            [
                f"- **Probe Failure**: `{probe.get('error_type')}` (winerror=`{probe.get('winerror')}`): `{_md_cell(probe.get('error_message'))}`",
            ]
        )

    lines.extend(
        [
            "",
            "### PE32+ Header Diagnostics",
            "",
            "| Binary | Exists | Format | Machine | ImageBase | ASLR (`DllCharacteristics & 0x40`) | `DllCharacteristics` |",
            "|---|---:|---|---|---|---|---|",
        ]
    )
    for pe in probe.get("pe_diagnostics", []):
        lines.append(
            f"| `{_md_cell(pe.get('path'))}` | {pe.get('exists')} | {_md_cell(pe.get('pe_format', pe.get('error', 'N/A')))} | "
            f"{_md_cell(pe.get('machine', 'N/A'))} | {_md_cell(pe.get('image_base', 'N/A'))} | {_md_cell(pe.get('ASLR', 'N/A'))} | {_md_cell(pe.get('dll_characteristics', 'N/A'))} |"
        )

    lines.extend(
        [
            "",
            "### Probed Commands",
            "",
            "| Tool | Command | Outcome |",
            "|---|---|---|",
        ]
    )
    for cmd_info in probe.get("commands_probed", []):
        outcome = (
            f"exit={cmd_info['returncode']} ({_md_cell(cmd_info.get('stdout', '')[:80])})"
            if "returncode" in cmd_info
            else f"{cmd_info.get('exception')} (winerror={cmd_info.get('winerror')}): {_md_cell(cmd_info.get('strerror', ''))}"
        )
        lines.append(
            f"| `{_md_cell(cmd_info['tool'])}` | `{_md_cell(' '.join(cmd_info['cmd']))}` | `{_md_cell(outcome)}` |"
        )

    lines.extend(
        [
            "",
            "## 2. `sim_cli` Baseline Summary & Comparison Overview",
            "",
            f"- **Joined Tests**: {comp['total_joined']} (from `load_ivtest_regress_list`)",
            f"- **`sim_cli` Baseline Counts**: `{base['counts']}` (Pass+XFAIL rate: `{base['pass_rate_pct']}%`)",
            f"- **QuestaSim Counts**: `{comp['questa_counts']}`",
            f"- **Agreement Buckets**: `{comp['agreement_buckets']}`",
            "",
            "## 3. Skipped Backslash-Continued Entries in `regress-sv.list` (7 Entries)",
            "",
            "| `test_id` | Line | Mode | Extra Tokens | Reason |",
            "|---|---:|---|---|---|",
        ]
    )
    for sk in skipped:
        lines.append(
            f"| `{sk['test_id']}` | {sk['line_number']} | `{sk['mode_field']}` | "
            f"`{' '.join(sk['extra_tokens'])}` | {sk['reason']} |"
        )

    lines.extend(
        [
            "",
            "## 4. Documented `ivtest` vs IEEE 1800-2023 / QuestaSim Divergences",
            "",
        ]
    )
    for idx, div in enumerate(divs, 1):
        lines.extend(
            [
                f"### 4.{idx} {div['category']}",
                f"- **Tests ({len(div['tests'])})**: {', '.join(f'`{t}`' for t in div['tests'])}",
                f"- **`ivtest` Expectation**: {div['ivtest_expectation']}",
                f"- **IEEE 1800-2023 / QuestaSim**: {div['ieee1800_questa_behavior']}",
                f"- **Notes**: {div['notes']}",
                "",
            ]
        )

    lines.extend(
        [
            "## 5. Per-Test Comparison Table (All 501 Joined Tests)",
            "",
            "| # | `test_id` | Type | `sim_cli` | `sim_cli` Signature | QuestaSim | Agreement |",
            "|---:|---|---|---|---|---|---|",
        ]
    )
    for idx, r in enumerate(results, 1):
        sig = _md_cell(r["sim_cli_error_signature"] or "-")
        lines.append(
            f"| {idx} | `{_md_cell(r['test_id'])}` | `{_md_cell(r['ivtest_type'])}` | `{_md_cell(r['sim_cli_status'])}` | `{sig}` | `{_md_cell(r['questa_status'])}` | `{_md_cell(r['agreement_bucket'])}` |"
        )
    lines.append("")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Run regress-sv.list in parallel on QuestaSim and compare against sim_cli."
    )
    parser.add_argument(
        "--ivtest-list",
        type=Path,
        default=REPO_ROOT / "ivtest-master" / "ivtest-master" / "regress-sv.list",
        help="Path to ivtest regress-sv.list",
    )
    parser.add_argument(
        "--baseline-json",
        type=Path,
        default=None,
        help="Path to sim_cli rtl_corpus_report JSON (defaults to rtl_corpus_baseline_report.json, fallback rtl_corpus_report.json)",
    )
    parser.add_argument(
        "--out-dir",
        type=Path,
        default=REPO_ROOT / "work" / "ivtest_sv_out",
        help="Output directory for questa_vs_sim_cli_report.{md,json}",
    )
    parser.add_argument(
        "--jobs",
        "-j",
        type=int,
        default=min(16, os.cpu_count() or 4),
        help="Parallel QuestaSim workers",
    )
    parser.add_argument(
        "--timeout",
        type=float,
        default=15.0,
        help="Per-test QuestaSim timeout seconds",
    )
    parser.add_argument(
        "--strict",
        action="store_true",
        help="Exit non-zero if QuestaSim cannot be launched",
    )
    args = parser.parse_args()

    out_dir: Path = args.out_dir
    out_dir.mkdir(parents=True, exist_ok=True)

    baseline_path = args.baseline_json
    if baseline_path is None:
        cand_base = out_dir / "rtl_corpus_baseline_report.json"
        cand_cur = out_dir / "rtl_corpus_report.json"
        baseline_path = cand_base if cand_base.is_file() else cand_cur
    if not baseline_path.is_file():
        print(f"[-] Baseline report not found: {baseline_path}", file=sys.stderr)
        return 2

    baseline_data = json.loads(baseline_path.read_text(encoding="utf-8"))
    baseline_by_id: Dict[str, Dict[str, Any]] = {
        r["test_id"]: r for r in baseline_data.get("results", [])
    }

    specs = harness.load_ivtest_regress_list([args.ivtest_list], limit=0)
    extra_meta_map, skipped_multiline = parse_regress_extras(args.ivtest_list)

    probe = probe_questasim_on_path()
    questa_runnable = probe["status"] == "OK"

    questa_results_by_id: Dict[str, Dict[str, Any]] = {}
    if questa_runnable:
        print(f"[*] Running {len(specs)} tests in QuestaSim ({args.jobs} workers)...")
        with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
            fut_map = {
                pool.submit(
                    run_single_questa_test,
                    spec,
                    extra_meta_map.get(spec.test_id, {}),
                    probe,
                    args.timeout,
                ): spec.test_id
                for spec in specs
            }
            for fut in concurrent.futures.as_completed(fut_map):
                tid = fut_map[fut]
                questa_results_by_id[tid] = fut.result()
    else:
        print(
            f"[!] QuestaSim probe blocked ({probe['status']}): {probe.get('error_message')}",
            flush=True,
        )

    joined_results: List[Dict[str, Any]] = []
    agreement_counts: Counter = Counter()
    questa_counts: Counter = Counter()

    for spec in specs:
        sim_row = baseline_by_id.get(spec.test_id, {})
        meta = extra_meta_map.get(spec.test_id, {})
        if questa_runnable:
            q_row = questa_results_by_id[spec.test_id]
        else:
            q_row = {
                "questa_status": probe["status"],
                "questa_error_signature": probe.get("error_message") or probe["status"],
                "questa_excerpt": "",
            }
        sim_status = sim_row.get("status", "MISSING")
        q_status = q_row["questa_status"]
        bucket = compute_agreement_bucket(sim_status, q_status)
        agreement_counts[bucket] += 1
        questa_counts[q_status] += 1
        joined_results.append(
            {
                "test_id": spec.test_id,
                "ivtest_type": meta.get("mode_kind", "normal"),
                "expect_fail": spec.expect_fail,
                "compile_only": spec.compile_only,
                "gold_file": spec.gold_file.name if spec.gold_file else None,
                "sim_cli_status": sim_status,
                "sim_cli_error_signature": sim_row.get("error_signature", ""),
                "sim_cli_excerpt": sim_row.get("output_excerpt", ""),
                "questa_status": q_status,
                "questa_error_signature": q_row.get("questa_error_signature", ""),
                "questa_excerpt": q_row.get("questa_excerpt", ""),
                "agreement_bucket": bucket,
            }
        )

    joined_results.sort(key=lambda r: r["test_id"])

    report = {
        "generated_at_utc": datetime.now(timezone.utc).isoformat(),
        "regress_list_path": str(args.ivtest_list.resolve()),
        "baseline_report_path": str(baseline_path.resolve()),
        "questa_probe": probe,
        "sim_cli_baseline_summary": {
            "total": baseline_data.get("total", len(baseline_by_id)),
            "counts": baseline_data.get("counts", {}),
            "pass_rate_pct": baseline_data.get("pass_rate_pct", 0.0),
        },
        "comparison_summary": {
            "total_joined": len(joined_results),
            "agreement_buckets": dict(agreement_counts),
            "questa_counts": dict(questa_counts),
        },
        "skipped_multiline_entries": skipped_multiline,
        "ivtest_vs_ieee1800_divergences": build_divergences_catalog(),
        "results": joined_results,
    }

    json_path = out_dir / "questa_vs_sim_cli_report.json"
    md_path = out_dir / "questa_vs_sim_cli_report.md"
    json_path.write_text(json.dumps(report, indent=2), encoding="utf-8")
    md_path.write_text(render_markdown_report(report), encoding="utf-8")

    print(f"[+] Wrote JSON comparison report: {json_path}")
    print(f"[+] Wrote MD comparison report  : {md_path}")
    print(
        f"[+] Summary: joined={len(joined_results)}, skipped_multiline={len(skipped_multiline)}, "
        f"questa_status={probe['status']}"
    )

    if args.strict and not questa_runnable:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
