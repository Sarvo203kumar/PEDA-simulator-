#!/usr/bin/env python3
"""Batch RTL Test Corpus Runner for IEEE 1800-2023 UltraSim (`sim_cli.exe`).

Supports:
  - Large external open-source RTL suites (`steveicarus/ivtest`,
    `verilator/test_regress/t`, `chipsalliance/sv-tests`, `yosys/tests`,
    or arbitrary `.v`/`.sv` trees)
  - Isolated per-test working directories (prevents parallel VCD/file races)
  - Multi-file & `+incdir+` / `-I` / `+define+` metadata parsing (`sv-tests`
    headers, `ivtest` `regress.list` + gold-file diffing, Verilator `t_*.py`)
  - Parallel test execution, timeout enforcement, self-check PASS/FAIL/XFAIL/CRASH
    oracle classification, error-signature clustering, and JSON/MD/CSV reports
  - Optional synthetic offline stress corpus (`--generate-smoke N`)
"""

from __future__ import annotations

import argparse
import concurrent.futures
import csv
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from collections import Counter, defaultdict
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple


IGNORED_DIRS = {
    ".git",
    "target",
    "dist",
    "node_modules",
    "__pycache__",
    ".cargo",
}

ZERO_ERR_RE = re.compile(
    r"\b0+\s+(?:errors?|failures?|mismatches?|failed)\b|\berrors?\s*[:=]\s*0+\b",
    re.IGNORECASE,
)
FAIL_LINE_RE = re.compile(
    r"(?:^\s*(?:ERROR|FATAL|%Error)\b|\b(?:FAIL(?:ED)?|MISMATCH|ASSERTION\s+FAILED)\b|\[\-\])",
    re.IGNORECASE,
)
PASS_LINE_RE = re.compile(
    r"(?:\b(?:PASS(?:ED)?|SUCCESS(?:FULLY)?|ALL\s+TESTS\s+PASSED)\b|\*-\*\s*All Finished\s*\*-\*)",
    re.IGNORECASE,
)
COMPILE_FAIL_RE = re.compile(r"Procedural compilation failed:\s*(.+)", re.IGNORECASE)
CRASH_RE = re.compile(
    r"(?:thread\s+'.*?'\s+panicked\s+at|SIGSEGV|STATUS_ACCESS_VIOLATION|stack overflow)",
    re.IGNORECASE,
)
META_KV_RE = re.compile(r"^\s*(?://|\*+)?\s*:([A-Za-z0-9_]+):\s*(.*)$")

# Common Windows NTSTATUS crash codes (Access Violation, Stack Overflow, Heap Corruption)
WINDOWS_CRASH_CODES = {
    3221225477,  # 0xC0000005 STATUS_ACCESS_VIOLATION
    3221225725,  # 0xC00000FD STATUS_STACK_OVERFLOW
    3221226505,  # 0xC0000409 STATUS_STACK_BUFFER_OVERRUN
    3221225495,  # 0xC0000017 STATUS_NO_MEMORY
    3221226356,  # 0xC0000374 STATUS_HEAP_CORRUPTION
}


# Verified genuine long-runtime ivtest benchmarks whose testbenches exceed the
# default 5,000,000 ps infinite-loop safety cutoff.
IVTEST_LONG_RUNTIME_PS: Dict[str, int] = {
    "ivltests/sbyte_test.v": 20_000_000,
    "ivltests/ubyte_test.v": 20_000_000,
    "ivltests/sshortint_test.v": 20_000_000,
    "ivltests/ushortint_test.v": 20_000_000,
    "ivltests/test_inc_dec.v": 30_000_000,
    "ivltests/sv_timeunit_prec1.v": 200_000_000,
    "ivltests/sv_timeunit_prec2.v": 200_000_000,
    "ivltests/sint_test.v": 500_000_000,
    "ivltests/uint_test.v": 500_000_000,
    "ivltests/test_tliteral.v": 2_000_000_000_000,
}


@dataclass
class TestSpec:
    test_id: str
    entry_file: Path
    source_files: List[Path]
    incdirs: List[Path]
    defines: List[str]
    top_module: Optional[str]
    expect_fail: bool
    compile_only: bool
    require_passed_msg: bool
    suite: str
    tags: List[str]
    gold_file: Optional[Path] = None
    params: List[str] = field(default_factory=list)
    max_time_ps: Optional[int] = None


@dataclass
class TestResult:
    test_id: str
    entry_file: str
    suite: str
    status: str  # PASS | XFAIL | SIM_FAIL | COMPILE_ERR | CRASH | TIMEOUT | XPASS | SKIP
    expect_fail: bool
    exit_code: Optional[int]
    duration_ms: int
    error_signature: str
    output_excerpt: str


def find_repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def find_default_sim_cli(repo_root: Path, prefer_debug: bool = False) -> Path:
    exe = "sim_cli.exe" if os.name == "nt" else "sim_cli"
    rel = repo_root / "target" / "release" / exe
    dbg = repo_root / "target" / "debug" / exe
    if prefer_debug and dbg.is_file():
        return dbg
    if rel.is_file():
        return rel
    if dbg.is_file():
        return dbg
    return rel


def parse_sv_tests_metadata(file_path: Path, text: str) -> Dict[str, str]:
    meta: Dict[str, str] = {}
    lines = text.splitlines()[:120]
    in_header = False
    for raw in lines:
        stripped = raw.strip()
        if stripped.startswith("/*"):
            in_header = True
        m = META_KV_RE.match(raw)
        if m:
            meta[m.group(1).strip().lower()] = m.group(2).strip()
        elif in_header and "*/" in stripped:
            break
    return meta


def parse_inline_flags(text: str, base_dir: Path) -> Tuple[List[Path], List[str]]:
    incdirs: List[Path] = []
    defines: List[str] = []
    for raw in text.splitlines()[:60]:
        s = raw.strip()
        if not (s.startswith("//") or s.startswith("/*") or s.startswith("*")):
            continue
        for tok in s.split():
            if tok.startswith("+incdir+"):
                for d in tok[8:].split("+"):
                    if d:
                        incdirs.append((base_dir / d).resolve())
            elif tok.startswith("-I") and len(tok) > 2:
                incdirs.append((base_dir / tok[2:]).resolve())
            elif tok.startswith("+define+"):
                for df in tok[8:].split("+"):
                    if df:
                        defines.append(df)
            elif tok.startswith("-D") and len(tok) > 2:
                defines.append(tok[2:])
    return incdirs, defines


def parse_verilator_driver(py_path: Path, test_dir: Path) -> Tuple[bool, bool, List[Path], List[str]]:
    """Parse Verilator t_*.py driver.

    Returns: (skip_test, expect_fail, incdirs, defines)
    """
    text = py_path.read_text(encoding="utf-8", errors="ignore")

    # Skip tests that require a C++ harness, SystemC, VPI, or DPI C files
    if re.search(r"\b(?:sc\s*=\s*True|vpi\s*=\s*True|pli\s*=\s*True)\b", text):
        return True, False, [], []
    if re.search(r"\.cpp\b|\.c\b", text) and not re.search(r"binary\s*=\s*True", text):
        return True, False, [], []

    expect_fail = bool(re.search(r"\bfails\s*=\s*True\b", text))
    incdirs: List[Path] = []
    defines: List[str] = []

    for m in re.finditer(r"(?:\+define\+|-D)([A-Za-z_][A-Za-z0-9_=]*)", text):
        defines.append(m.group(1))
    for m in re.finditer(r"(?:\+incdir\+|-I)([^\s\"',\]\)]+)", text):
        cand = (test_dir / m.group(1)).resolve()
        if cand.is_dir():
            incdirs.append(cand)

    return False, expect_fail, incdirs, defines


def load_ivtest_regress_list(
    list_paths: Sequence[Path],
    limit: int,
    pattern: Optional[str] = None,
) -> List[TestSpec]:
    specs: List[TestSpec] = []
    seen_ids = set()
    regex = re.compile(pattern, re.IGNORECASE) if pattern else None

    for list_path in list_paths:
        base_dir = list_path.parent
        gold_root = base_dir / "gold"

        for raw in list_path.read_text(encoding="utf-8", errors="ignore").splitlines():
            line = raw.split("#", 1)[0].strip()
            if not line:
                continue
            parts = line.split()
            if len(parts) < 3:
                continue

            name, mode_field, rel_dir = parts[0], parts[1], parts[2]
            mode_tokens = [m.strip() for m in mode_field.split(",") if m.strip()]
            mode_kind = mode_tokens[0] if mode_tokens else "normal"
            if mode_kind in ("NI", "skip") or "NI" in mode_tokens:
                continue

            test_dir = base_dir / rel_dir
            cand_v = test_dir / f"{name}.v"
            cand_sv = test_dir / f"{name}.sv"
            entry = cand_v if cand_v.is_file() else cand_sv
            if not entry.is_file():
                continue

            tid = f"{rel_dir}/{entry.name}"
            if tid in seen_ids:
                continue
            if regex and not regex.search(tid):
                continue
            seen_ids.add(tid)

            expect_fail = mode_kind in ("CE", "RE", "EF", "TE")
            compile_only = mode_kind in ("CO", "CN")
            txt = entry.read_text(encoding="utf-8", errors="ignore")
            incdirs, defines = parse_inline_flags(txt, test_dir)
            base_res = base_dir.resolve()
            test_res = test_dir.resolve()
            if base_res not in incdirs:
                incdirs.append(base_res)
            if test_res not in incdirs:
                incdirs.append(test_res)

            params: List[str] = []
            for mtok in mode_tokens[1:]:
                if mtok.startswith("-D") and len(mtok) > 2:
                    defines.append(mtok[2:])
                elif mtok.startswith("-I") and len(mtok) > 2:
                    incdirs.append((base_dir / mtok[2:]).resolve())
                elif mtok.startswith("-P") and len(mtok) > 2:
                    params.append(mtok[2:])

            top_module: Optional[str] = None
            gold_file: Optional[Path] = None
            for extra in parts[3:]:
                if extra.startswith("gold="):
                    gname = extra.split("=", 1)[1].strip()
                    cand_g = gold_root / gname
                    if cand_g.is_file():
                        gold_file = cand_g
                elif extra.startswith("unordered=") or extra.startswith("diff="):
                    pass
                elif extra.startswith("-D") and len(extra) > 2:
                    defines.append(extra[2:])
                elif extra.startswith("-I") and len(extra) > 2:
                    incdirs.append((base_dir / extra[2:]).resolve())
                elif extra.startswith("-P") and len(extra) > 2:
                    params.append(extra[2:])
                elif not extra.startswith("-"):
                    top_module = extra

            specs.append(
                TestSpec(
                    test_id=tid,
                    entry_file=entry,
                    source_files=[entry],
                    incdirs=incdirs,
                    defines=defines,
                    top_module=top_module,
                    expect_fail=expect_fail,
                    compile_only=compile_only,
                    require_passed_msg=(not expect_fail and not compile_only and gold_file is None),
                    gold_file=gold_file,
                    params=params,
                    max_time_ps=IVTEST_LONG_RUNTIME_PS.get(tid),
                    suite="ivtest",
                    tags=[],
                )
            )
            if limit > 0 and len(specs) >= limit:
                return specs
    return specs


def infer_sv_tests_root(path: Path) -> Path:
    for parent in [path.parent, *path.parents]:
        if parent.name == "tests" and (parent.parent / "generators").exists():
            return parent
        if (parent / "tests").is_dir() and (parent / "conf").is_dir():
            return parent / "tests"
    return path.parent


def build_test_spec(file_path: Path, suite_mode: str, root_hint: Path) -> Optional[TestSpec]:
    text = file_path.read_text(encoding="utf-8", errors="ignore")
    meta = parse_sv_tests_metadata(file_path, text)
    inline_inc, inline_def = parse_inline_flags(text, file_path.parent)

    py_driver = file_path.with_suffix(".py")
    cpp_harness = file_path.with_suffix(".cpp")
    is_verilator = suite_mode == "verilator" or (
        suite_mode == "auto" and file_path.name.startswith("t_") and py_driver.is_file()
    )
    is_sv_tests = (not is_verilator) and (
        suite_mode == "sv-tests"
        or (suite_mode == "auto" and ("name" in meta and ("tags" in meta or "type" in meta)))
    )

    source_files: List[Path] = []
    incdirs: List[Path] = [file_path.parent] + inline_inc
    defines: List[str] = list(inline_def)
    top_module: Optional[str] = None
    expect_fail = False
    tags: List[str] = []

    if is_verilator:
        suite = "verilator"
        # Skip if a matching C++ harness exists alongside the .v/.sv file
        if cpp_harness.is_file():
            return None
        if py_driver.is_file():
            skip, v_fail, v_inc, v_def = parse_verilator_driver(py_driver, file_path.parent)
            if skip:
                return None
            expect_fail = v_fail
            incdirs.extend(v_inc)
            defines.extend(v_def)
        source_files = [file_path]
    elif is_sv_tests:
        suite = "sv-tests"
        sv_root = infer_sv_tests_root(file_path)
        tags = [t.strip() for t in meta.get("tags", "").split() if t.strip()]
        top_module = meta.get("top_module") or None
        expect_fail = bool(meta.get("should_fail_because")) or meta.get("should_fail", "") == "1"
        if meta.get("defines"):
            defines.extend([d.strip() for d in meta["defines"].split() if d.strip()])
        if meta.get("incdirs"):
            for inc in meta["incdirs"].split():
                p = Path(inc)
                cand = p if p.is_absolute() else (sv_root / inc)
                if cand.is_dir():
                    incdirs.append(cand)
                elif (file_path.parent / inc).is_dir():
                    incdirs.append(file_path.parent / inc)
        if meta.get("files"):
            for ftok in meta["files"].split():
                fp = Path(ftok)
                resolved = fp if fp.is_absolute() else (sv_root / fp)
                if resolved.is_file():
                    source_files.append(resolved)
                elif (file_path.parent / ftok).is_file():
                    source_files.append(file_path.parent / ftok)
        if not source_files:
            source_files = [file_path]
    else:
        suite = suite_mode if suite_mode != "auto" else "rtl"
        source_files = [file_path]
        if ":should_fail" in text[:400].lower():
            expect_fail = True

    # Deduplicate incdirs while preserving order
    dedup_inc: List[Path] = []
    seen_inc = set()
    for p in incdirs:
        rp = str(p.resolve())
        if rp not in seen_inc:
            seen_inc.add(rp)
            dedup_inc.append(p)

    try:
        rel_id = str(file_path.resolve().relative_to(root_hint.resolve())).replace("\\", "/")
    except ValueError:
        rel_id = file_path.name

    return TestSpec(
        test_id=rel_id,
        entry_file=file_path,
        source_files=source_files,
        incdirs=dedup_inc,
        defines=defines,
        top_module=top_module,
        expect_fail=expect_fail,
        compile_only=False,
        require_passed_msg=False,
        gold_file=None,
        suite=suite,
        tags=tags,
    )


def discover_tests(
    roots: Sequence[Path],
    suite_mode: str,
    ivtest_lists: Sequence[Path],
    pattern: Optional[str],
    required_tag: Optional[str],
    limit: int,
) -> List[TestSpec]:
    if ivtest_lists:
        return load_ivtest_regress_list(ivtest_lists, limit, pattern=pattern)

    regex = re.compile(pattern, re.IGNORECASE) if pattern else None
    specs: List[TestSpec] = []
    seen_files = set()

    for root in roots:
        if not root.exists():
            print(f"[!] Warning: target path does not exist: {root}", file=sys.stderr)
            continue
        if root.is_file():
            candidates = [root]
            hint = root.parent
        else:
            hint = root
            candidates = []
            for dirpath, dirnames, filenames in os.walk(root):
                dirnames[:] = sorted(d for d in dirnames if d not in IGNORED_DIRS)
                for fn in sorted(filenames):
                    low = fn.lower()
                    if low.endswith(".v") or low.endswith(".sv"):
                        candidates.append(Path(dirpath) / fn)

        for cand in candidates:
            rp = str(cand.resolve())
            if rp in seen_files:
                continue
            seen_files.add(rp)
            if regex and not regex.search(rp):
                continue
            spec = build_test_spec(cand, suite_mode, hint)
            if spec is None:
                continue
            if required_tag and required_tag not in spec.tags:
                continue
            specs.append(spec)
            if limit > 0 and len(specs) >= limit:
                return specs
    return specs


def normalize_error_signature(raw_msg: str) -> str:
    msg = raw_msg.strip()
    msg = re.sub(r"line \d+", "line N", msg)
    msg = re.sub(r"'[^']*'", "'<ID>'", msg)
    msg = re.sub(r"\"[^\"]*\"", "\"<STR>\"", msg)
    msg = re.sub(r"\b\d+\b", "N", msg)
    return msg[:140]


def extract_dut_output(stdout_text: str) -> str:
    """Extract DUT/TB printed lines for gold-file comparison."""
    dut_lines: List[str] = []
    for raw in stdout_text.splitlines():
        if "[DUT/TB]" in raw:
            dut_lines.append(raw.split("[DUT/TB]", 1)[1].lstrip())
    if dut_lines:
        return "\n".join(ln.rstrip() for ln in dut_lines).strip()
    return "\n".join(ln.rstrip() for ln in stdout_text.splitlines()).strip()


def is_simulator_crash(returncode: int, combined_output: str) -> bool:
    if returncode < 0 or returncode in WINDOWS_CRASH_CODES:
        return True
    return bool(CRASH_RE.search(combined_output))


def run_single_test(
    spec: TestSpec,
    sim_cli: Path,
    timeout_sec: float,
    max_time_ps: int,
    max_active: int,
    max_delta: int,
    require_pass_marker: bool = False,
) -> TestResult:
    effective_max_time_ps = spec.max_time_ps if spec.max_time_ps is not None else max_time_ps
    cmd: List[str] = [
        str(sim_cli),
        "--max-time-ps",
        str(effective_max_time_ps),
        "--maxactive",
        str(max_active),
        "--maxdelta",
        str(max_delta),
    ]
    if spec.top_module:
        cmd.extend(["--top", spec.top_module])
    for p in spec.params:
        cmd.extend(["-P", p])
    for d in spec.defines:
        cmd.extend(["-D", d])
    for inc in spec.incdirs:
        cmd.extend(["-I", str(inc.resolve())])
    cmd.extend(str(f.resolve()) for f in spec.source_files)

    t0 = time.perf_counter()
    try:
        with tempfile.TemporaryDirectory(prefix="sim_run_") as tmp_dir:
            proc = subprocess.run(
                cmd,
                cwd=tmp_dir,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=timeout_sec,
            )
    except subprocess.TimeoutExpired:
        dur = int((time.perf_counter() - t0) * 1000)
        return TestResult(
            test_id=spec.test_id,
            entry_file=str(spec.entry_file),
            suite=spec.suite,
            status="TIMEOUT",
            expect_fail=spec.expect_fail,
            exit_code=None,
            duration_ms=dur,
            error_signature=f"Timeout after {timeout_sec:.1f}s",
            output_excerpt="",
        )

    dur = int((time.perf_counter() - t0) * 1000)
    combined = (proc.stdout or "") + "\n" + (proc.stderr or "")
    lines = [ln.strip() for ln in combined.splitlines() if ln.strip()]

    # 1. Check for simulator crash / Rust panic first
    if is_simulator_crash(proc.returncode, combined):
        crash_line = next((ln for ln in lines if CRASH_RE.search(ln)), f"Crash exit code {proc.returncode}")
        return TestResult(
            test_id=spec.test_id,
            entry_file=str(spec.entry_file),
            suite=spec.suite,
            status="CRASH",
            expect_fail=spec.expect_fail,
            exit_code=proc.returncode,
            duration_ms=dur,
            error_signature=normalize_error_signature(crash_line),
            output_excerpt="\n".join(lines[-8:])[:600],
        )

    compile_err_sig = ""
    has_fail_msg = False
    has_pass_msg = False
    fail_msg_sig = ""

    for ln in lines:
        cm = COMPILE_FAIL_RE.search(ln)
        if cm:
            compile_err_sig = normalize_error_signature(cm.group(1))
            break
        if ln.startswith("[-] Oscillation guard"):
            has_fail_msg = True
            fail_msg_sig = normalize_error_signature(ln)
        elif ln.startswith("[-] Simulation testbench failed"):
            has_fail_msg = True
            if not fail_msg_sig:
                fail_msg_sig = "Simulation $error/$fatal triggered"
        elif "[DUT/TB]" in ln:
            payload = ln.split("[DUT/TB]", 1)[1].strip()
            if PASS_LINE_RE.search(payload):
                has_pass_msg = True
            if FAIL_LINE_RE.search(payload) and not ZERO_ERR_RE.search(payload):
                has_fail_msg = True
                if not fail_msg_sig:
                    fail_msg_sig = normalize_error_signature(payload)
        else:
            if PASS_LINE_RE.search(ln):
                has_pass_msg = True

    is_compile_err = bool(compile_err_sig) or any(
        "Failed to read" in ln or "No SystemVerilog modules found" in ln for ln in lines
    )

    # 2. Gold-file comparison for ivtest (when applicable)
    gold_mismatch = False
    if not is_compile_err and proc.returncode == 0 and not has_fail_msg and spec.gold_file and spec.gold_file.is_file():
        expected_lines = [
            ln.rstrip()
            for ln in spec.gold_file.read_text(encoding="utf-8", errors="ignore").splitlines()
            if ln.strip() and ": warning:" not in ln and ": sorry:" not in ln
        ]
        expected = "\n".join(expected_lines).strip()
        actual = extract_dut_output(proc.stdout or "")
        if expected and actual != expected:
            gold_mismatch = True
            fail_msg_sig = f"Gold mismatch vs {spec.gold_file.name}"

    if is_compile_err:
        sig = compile_err_sig or "Compile failure"
        status = "XFAIL" if spec.expect_fail else "COMPILE_ERR"
    elif proc.returncode != 0 or has_fail_msg or gold_mismatch:
        sig = fail_msg_sig or f"Non-zero exit code {proc.returncode}"
        status = "XFAIL" if spec.expect_fail else "SIM_FAIL"
    elif (require_pass_marker or spec.require_passed_msg) and not spec.gold_file and not has_pass_msg:
        sig = "Missing PASS/All Finished marker"
        status = "XFAIL" if spec.expect_fail else "SIM_FAIL"
    else:
        sig = ""
        status = "XPASS" if spec.expect_fail else "PASS"

    excerpt = "\n".join(lines[-8:])[:600]
    return TestResult(
        test_id=spec.test_id,
        entry_file=str(spec.entry_file),
        suite=spec.suite,
        status=status,
        expect_fail=spec.expect_fail,
        exit_code=proc.returncode,
        duration_ms=dur,
        error_signature=sig,
        output_excerpt=excerpt,
    )


def generate_smoke_corpus(out_dir: Path, count: int) -> Path:
    """Create N deterministic pure-electronics RTL verification files covering all constructs."""
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    inc_dir = out_dir / "include"
    inc_dir.mkdir(exist_ok=True)
    (inc_dir / "smoke_defs.svh").write_text(
        "`define SMOKE_MAGIC(a, b) ((a) + (b))\n`define HAS_SMOKE_HDR 1\n",
        encoding="utf-8",
    )

    templates = [
        # 0: Parameterized non-ANSI adder + concat + replication
        """// +incdir+include
`include "smoke_defs.svh"
module adder_cell_{idx} #(parameter W = {w}) (a, b, cin, sum, cout);
    input [W-1:0] a, b;
    input cin;
    output reg [W-1:0] sum;
    output reg cout;
    always @(a or b or cin) begin
        {{cout, sum}} = a + b + cin;
    end
endmodule

module tb_smoke_{idx};
    localparam WIDTH = {w};
    logic [WIDTH-1:0] a, b, sum;
    logic cout;
    adder_cell_{idx} #({w}) dut (a, b, 1'b1, sum, cout);
    initial begin
        a = {v1};
        b = {v2};
        #2;
        if ({{cout, sum}} !== (`SMOKE_MAGIC({v1}, {v2}) + 1)) $fatal(1, "adder mismatch %d", sum);
        $display("PASSED smoke_{idx}");
        $finish;
    end
endmodule
""",
        # 1: Generate-for bit-reverser + indexed part-select + reduction ops
        """module tb_smoke_{idx};
    localparam N = 8;
    logic [N-1:0] src, rev;
    logic [15:0] packed_bus;
    logic all1, nand1, xnor1;
    genvar g;
    generate
        for (g = 0; g < N; g = g + 1) begin : g_bit
            assign rev[g] = src[N - 1 - g];
        end
    endgenerate
    initial begin
        src = 8'b1011_0001;
        packed_bus = 16'h0;
        packed_bus[4 +: 8] = {v1} & 8'hFF;
        #1;
        all1 = &rev;
        nand1 = ~&4'hF;
        xnor1 = ~^4'b1100;
        if (rev !== 8'b1000_1101 || all1 !== 1'b0 || nand1 !== 1'b0 || xnor1 !== 1'b1)
            $fatal(1, "gen/reduction mismatch");
        if (packed_bus[11 -: 8] !== ({v1} & 8'hFF))
            $fatal(1, "part-select mismatch");
        $display("PASSED smoke_{idx}");
        $finish;
    end
endmodule
""",
        # 2: Function + Task + For-loop memory + casez decoder
        """module tb_smoke_{idx};
    logic [7:0] mem [0:3];
    integer i, sum;
    logic [7:0] fn_res, task_res;
    logic [2:0] dec;

    function automatic [7:0] mix8(input [7:0] x);
        begin
            return (x ^ 8'h3C) + 8'd{v_small};
        end
    endfunction

    task automatic accum_step(input [7:0] x, output [7:0] y);
        begin
            y = x + 8'd7;
        end
    endtask

    initial begin
        for (i = 0; i < 4; i = i + 1) mem[i] = i + {v_small};
        sum = 0;
        for (i = 3; i >= 0; i = i - 1) sum = sum + mem[i];
        fn_res = mix8(8'hA5);
        accum_step(fn_res, task_res);
        casez (4'b1010)
            4'b0???: dec = 3'd1;
            4'b1?1?: dec = 3'd6;
            default: dec = 3'd0;
        endcase
        if (sum !== (6 + 4 * {v_small}) || task_res !== ((8'hA5 ^ 8'h3C) + {v_small} + 7) || dec !== 3'd6)
            $fatal(1, "func/task/casez mismatch");
        $display("PASSED smoke_{idx}");
        $finish;
    end
endmodule
""",
        # 3: Sync FSM + Package enum + $clog2 + signed/unsigned compare
        """package fsm_pkg_{idx};
    localparam int DEPTH = 16;
    typedef enum logic [1:0] {{ ST_IDLE = 2'd0, ST_RUN = 2'd1, ST_DONE = 2'd2 }} st_e;
endpackage

module tb_smoke_{idx};
    import fsm_pkg_{idx}::*;
    logic clk, rst_n;
    logic [$clog2(DEPTH)-1:0] ptr;
    st_e state;
    logic signed [7:0] s_val;
    logic [63:0] u_big;

    always #5 clk = ~clk;

    always_ff @(posedge clk or negedge rst_n) begin
        if (!rst_n) begin
            state <= ST_IDLE;
            ptr <= 4'd0;
        end else begin
            case (state)
                ST_IDLE: state <= ST_RUN;
                ST_RUN: begin
                    ptr <= ptr + 4'd1;
                    if (ptr == 4'd2) state <= ST_DONE;
                end
                default: state <= ST_DONE;
            endcase
        end
    end

    initial begin
        clk = 0; rst_n = 0; s_val = -8'sd5; u_big = 64'h8000_0000_0000_0005;
        #12 rst_n = 1;
        repeat (5) @(posedge clk);
        #1;
        if (state !== ST_DONE || !(s_val < 0) || !(u_big > 64'd1))
            $fatal(1, "fsm/signed mismatch state=%d", state);
        $display("PASSED smoke_{idx}");
        $finish;
    end
endmodule
""",
    ]

    for idx in range(count):
        tpl = templates[idx % len(templates)]
        w = 8 + (idx % 4) * 4
        v1 = (idx * 17 + 5) % 120
        v2 = (idx * 31 + 3) % 120
        v_small = (idx % 13) + 1
        src = tpl.format(idx=idx, w=w, v1=v1, v2=v2, v_small=v_small)
        (out_dir / f"rtl_smoke_{idx:04d}.sv").write_text(src, encoding="utf-8")
    return out_dir


def write_reports(
    results: List[TestResult],
    out_dir: Path,
    elapsed_sec: float,
    sim_cli: Path,
) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    counts = Counter(r.status for r in results)
    suite_counts: Dict[str, Counter] = defaultdict(Counter)
    sig_examples: Dict[str, List[str]] = defaultdict(list)
    sig_counts: Counter = Counter()

    for r in results:
        suite_counts[r.suite][r.status] += 1
        if r.error_signature:
            sig_counts[r.error_signature] += 1
            if len(sig_examples[r.error_signature]) < 3:
                sig_examples[r.error_signature].append(r.test_id)

    total = len(results)
    passed_like = counts["PASS"] + counts["XFAIL"]
    pass_rate = (100.0 * passed_like / total) if total else 0.0

    payload = {
        "simulator": str(sim_cli),
        "total": total,
        "elapsed_sec": round(elapsed_sec, 3),
        "pass_rate_pct": round(pass_rate, 2),
        "counts": dict(counts),
        "suite_breakdown": {k: dict(v) for k, v in sorted(suite_counts.items())},
        "top_error_signatures": [
            {"count": c, "signature": s, "examples": sig_examples[s]}
            for s, c in sig_counts.most_common(25)
        ],
        "results": [asdict(r) for r in results],
    }
    (out_dir / "rtl_corpus_report.json").write_text(
        json.dumps(payload, indent=2), encoding="utf-8"
    )

    with (out_dir / "rtl_corpus_failures.csv").open("w", newline="", encoding="utf-8") as cf:
        writer = csv.writer(cf)
        writer.writerow(["test_id", "suite", "status", "exit_code", "duration_ms", "error_signature", "entry_file"])
        for r in results:
            if r.status not in ("PASS", "XFAIL"):
                writer.writerow(
                    [r.test_id, r.suite, r.status, r.exit_code, r.duration_ms, r.error_signature, r.entry_file]
                )

    md_lines = [
        "# RTL Batch Simulation Report",
        "",
        f"- **Simulator**: `{sim_cli}`",
        f"- **Total Tests**: {total}",
        f"- **Elapsed**: {elapsed_sec:.2f}s",
        f"- **Pass + XFail Rate**: {pass_rate:.2f}% ({passed_like}/{total})",
        "",
        "## Status Breakdown",
        "",
        "| Status | Count |",
        "|---|---:|",
    ]
    for st in ["PASS", "XFAIL", "SIM_FAIL", "COMPILE_ERR", "CRASH", "TIMEOUT", "XPASS", "SKIP"]:
        if counts[st] > 0 or st in ("PASS", "SIM_FAIL", "COMPILE_ERR", "CRASH", "TIMEOUT"):
            md_lines.append(f"| {st} | {counts[st]} |")

    if sig_counts:
        md_lines.extend(
            [
                "",
                "## Top Error Signatures",
                "",
                "| Count | Error Signature | Example Tests |",
                "|---:|---|---|",
            ]
        )
        for sig, cnt in sig_counts.most_common(20):
            ex = ", ".join(f"`{x}`" for x in sig_examples[sig])
            md_lines.append(f"| {cnt} | `{sig.replace('|', '/')}` | {ex} |")

    (out_dir / "rtl_corpus_summary.md").write_text("\n".join(md_lines) + "\n", encoding="utf-8")


def main() -> int:
    repo_root = find_repo_root()
    parser = argparse.ArgumentParser(
        description="Run up to 1,000+ Verilog/SystemVerilog RTL tests through sim_cli."
    )
    parser.add_argument(
        "roots",
        nargs="*",
        type=Path,
        help="Directories or .v/.sv files to test (e.g. verilator-master/test_regress/t)",
    )
    parser.add_argument("--sim", type=Path, default=None, help="Path to sim_cli executable")
    parser.add_argument("--debug", action="store_true", help="Prefer target/debug/sim_cli if present")
    parser.add_argument("--limit", type=int, default=1000, help="Max tests to run (0 = all, default: 1000)")
    parser.add_argument("--jobs", "-j", type=int, default=min(16, os.cpu_count() or 4), help="Parallel workers")
    parser.add_argument("--timeout", type=float, default=10.0, help="Per-test timeout seconds")
    parser.add_argument("--max-time-ps", type=int, default=5_000_000, help="Sim limit in ps")
    parser.add_argument("--max-active", type=int, default=100_000, help="Oscillation Tier-1 active limit")
    parser.add_argument("--max-delta", type=int, default=10_000, help="Oscillation Tier-2 delta limit")
    parser.add_argument(
        "--suite",
        choices=["auto", "sv-tests", "ivtest", "verilator", "yosys", "generic"],
        default="auto",
        help="Metadata dialect (default: auto)",
    )
    parser.add_argument(
        "--ivtest-list",
        action="append",
        type=Path,
        default=[],
        help="Optional ivtest regress*.list file (can be passed multiple times)",
    )
    parser.add_argument(
        "--require-pass-marker",
        action="store_true",
        help="Fail tests without a gold file unless stdout contains PASSED or '*-* All Finished *-*'",
    )
    parser.add_argument("--filter", type=str, default=None, help="Regex filter on test file path")
    parser.add_argument("--tag", type=str, default=None, help="Require sv-tests :tags: entry")
    parser.add_argument(
        "--out-dir",
        type=Path,
        default=repo_root / "work" / "rtl_corpus_out",
        help="Report output directory",
    )
    parser.add_argument(
        "--generate-smoke",
        type=int,
        default=0,
        help="Generate N deterministic offline RTL smoke tests into --smoke-dir and run them",
    )
    parser.add_argument(
        "--smoke-dir",
        type=Path,
        default=repo_root / "work" / "rtl_smoke_corpus",
        help="Directory for generated smoke tests",
    )
    args = parser.parse_args()

    sim_cli = args.sim or find_default_sim_cli(repo_root, prefer_debug=args.debug)
    if not sim_cli.is_file():
        print(f"[-] sim_cli binary not found at: {sim_cli}", file=sys.stderr)
        print("    Build it with: cargo build --release --offline -p sim_cli", file=sys.stderr)
        return 2

    roots: List[Path] = list(args.roots)
    if args.generate_smoke > 0:
        smoke_path = generate_smoke_corpus(args.smoke_dir, args.generate_smoke)
        roots.insert(0, smoke_path)
        print(f"[*] Generated {args.generate_smoke} smoke RTL tests in {smoke_path}")

    if not roots and not args.ivtest_list:
        parser.print_help()
        print("\nTip: pass an RTL test directory (or --generate-smoke 1000 to verify offline).", file=sys.stderr)
        return 2

    specs = discover_tests(roots, args.suite, args.ivtest_list, args.filter, args.tag, args.limit)
    if not specs:
        print("[-] No .v/.sv tests discovered.", file=sys.stderr)
        return 1

    print(f"[*] Simulator : {sim_cli}")
    print(f"[*] Discovered: {len(specs)} tests (workers={args.jobs}, timeout={args.timeout}s)")

    results: List[TestResult] = []
    counts: Counter = Counter()
    t_start = time.perf_counter()

    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
        futs = [
            pool.submit(
                run_single_test,
                spec,
                sim_cli,
                args.timeout,
                args.max_time_ps,
                args.max_active,
                args.max_delta,
                args.require_pass_marker,
            )
            for spec in specs
        ]
        done_n = 0
        report_step = max(1, len(specs) // 20)
        for fut in concurrent.futures.as_completed(futs):
            res = fut.result()
            results.append(res)
            counts[res.status] += 1
            done_n += 1
            if done_n % report_step == 0 or done_n == len(specs):
                print(
                    f"  [{done_n:>4}/{len(specs)}] PASS={counts['PASS']} XFAIL={counts['XFAIL']} "
                    f"SIM_FAIL={counts['SIM_FAIL']} COMPILE_ERR={counts['COMPILE_ERR']} "
                    f"CRASH={counts['CRASH']} TIMEOUT={counts['TIMEOUT']}",
                    flush=True,
                )

    results.sort(key=lambda r: r.test_id)
    elapsed = time.perf_counter() - t_start
    write_reports(results, args.out_dir, elapsed, sim_cli)

    passed_like = counts["PASS"] + counts["XFAIL"]
    print(
        f"\n[+] Finished {len(results)} tests in {elapsed:.2f}s | "
        f"Passed={passed_like}/{len(results)} ({100.0 * passed_like / len(results):.2f}%)"
    )
    print(f"[+] JSON report : {args.out_dir / 'rtl_corpus_report.json'}")
    print(f"[+] MD summary  : {args.out_dir / 'rtl_corpus_summary.md'}")
    print(f"[+] Failures CSV: {args.out_dir / 'rtl_corpus_failures.csv'}")
    return 0 if passed_like == len(results) else 1


if __name__ == "__main__":
    sys.exit(main())
