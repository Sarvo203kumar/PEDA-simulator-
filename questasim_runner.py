#!/usr/bin/env python3
"""Single-file QuestaSim CLI runner: compile, simulate, and dump VCD/UCDB."""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path


def resolve_tool(name: str, questa_bin: Path | None) -> str:
    """Resolve a QuestaSim executable from --questa-bin, QUESTA_HOME, or PATH."""
    candidates: list[Path] = []
    if questa_bin is not None:
        candidates.append(questa_bin / f"{name}.exe")
        candidates.append(questa_bin / name)
    questa_home = os.environ.get("QUESTA_HOME")
    if questa_home:
        home_path = Path(questa_home)
        for sub in ("win64", "bin", ""):
            base = home_path / sub if sub else home_path
            candidates.append(base / f"{name}.exe")
            candidates.append(base / name)

    for candidate in candidates:
        if candidate.is_file():
            return str(candidate)

    found = shutil.which(name)
    if found:
        return found

    raise FileNotFoundError(
        f"Could not find '{name}'. Add QuestaSim win64/bin to PATH, set QUESTA_HOME, or pass --questa-bin."
    )


def run_cmd(cmd: list[str], cwd: Path) -> None:
    """Run a QuestaSim subprocess and raise on non-zero exit."""
    print(f"[CMD] {' '.join(cmd)}")
    result = subprocess.run(cmd, cwd=str(cwd), check=False)
    if result.returncode != 0:
        raise RuntimeError(f"Command failed with exit code {result.returncode}: {cmd[0]}")


def build_do_script(vcd_path: Path | None, ucdb_path: Path | None) -> str:
    """Build a single-line QuestaSim -do command sequence."""
    commands = ["onerror {quit -code 1}"]
    if vcd_path is not None:
        vcd_posix = vcd_path.as_posix()
        commands.append(f"vcd file {vcd_posix}")
        commands.append("vcd add -r /*")
    if ucdb_path is not None:
        commands.append(f"coverage save -onexit {ucdb_path.as_posix()}")
    commands.append("run -all")
    commands.append("quit -f")
    return "; ".join(commands)


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Single-file QuestaSim CLI runner (vlib -> vlog -> vsim -> vcover)."
    )
    parser.add_argument(
        "sources",
        nargs="+",
        help="Verilog/SystemVerilog source files to compile.",
    )
    parser.add_argument(
        "-t",
        "--top",
        required=True,
        help="Top-level testbench module name (e.g. tb_fifo_controller).",
    )
    parser.add_argument(
        "-w",
        "--work-dir",
        default="work",
        help="QuestaSim work library directory (default: work).",
    )
    parser.add_argument(
        "--clean",
        action="store_true",
        help="Remove existing work library before compiling.",
    )
    parser.add_argument(
        "--no-sv",
        action="store_true",
        help="Disable -sv flag when invoking vlog.",
    )
    parser.add_argument(
        "-I",
        "--incdir",
        action="append",
        default=[],
        help="Include directory passed to vlog (+incdir+<dir>).",
    )
    parser.add_argument(
        "-D",
        "--define",
        action="append",
        default=[],
        help="Preprocessor define passed to vlog (+define+<macro>).",
    )
    parser.add_argument(
        "--vcd",
        type=Path,
        default=None,
        help="Output VCD waveform path (enables vcd dump and +acc).",
    )
    parser.add_argument(
        "--ucdb",
        type=Path,
        default=None,
        help="Output UCDB coverage database path (enables +cover=bcefsx and -coverage).",
    )
    parser.add_argument(
        "--cov-report",
        type=Path,
        default=None,
        help="Optional text coverage report path generated via vcover (requires --ucdb).",
    )
    parser.add_argument(
        "--questa-bin",
        type=Path,
        default=None,
        help="Path to QuestaSim bin/win64 directory.",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv if argv is not None else sys.argv[1:])
    cwd = Path.cwd()

    if args.cov_report is not None and args.ucdb is None:
        print("[ERROR] --cov-report requires --ucdb.", file=sys.stderr)
        return 2

    try:
        vlib_bin = resolve_tool("vlib", args.questa_bin)
        vlog_bin = resolve_tool("vlog", args.questa_bin)
        vsim_bin = resolve_tool("vsim", args.questa_bin)
        vcover_bin = resolve_tool("vcover", args.questa_bin) if args.cov_report else None
    except FileNotFoundError as exc:
        print(f"[ERROR] {exc}", file=sys.stderr)
        return 1

    work_path = Path(args.work_dir)
    if args.clean and work_path.exists():
        shutil.rmtree(work_path)

    try:
        if not work_path.exists():
            run_cmd([vlib_bin, str(work_path)], cwd)

        vlog_cmd = [vlog_bin, "-work", str(work_path)]
        if not args.no_sv:
            vlog_cmd.append("-sv")
        if args.ucdb is not None:
            vlog_cmd.append("+cover=bcefsx")
        for inc in args.incdir:
            vlog_cmd.append(f"+incdir+{inc}")
        for macro in args.define:
            vlog_cmd.append(f"+define+{macro}")
        vlog_cmd.extend(args.sources)
        run_cmd(vlog_cmd, cwd)

        vsim_cmd = [vsim_bin, "-c"]
        if args.vcd is not None or args.ucdb is not None:
            vsim_cmd.append("-voptargs=+acc")
        if args.ucdb is not None:
            vsim_cmd.append("-coverage")

        if args.vcd is not None:
            args.vcd.parent.mkdir(parents=True, exist_ok=True)
        if args.ucdb is not None:
            args.ucdb.parent.mkdir(parents=True, exist_ok=True)

        do_script = build_do_script(args.vcd, args.ucdb)
        vsim_cmd.extend(["-lib", work_path.as_posix(), "-do", do_script, args.top])
        run_cmd(vsim_cmd, cwd)

        if args.ucdb is not None and not args.ucdb.is_file():
            raise RuntimeError(f"Expected UCDB file was not created: {args.ucdb}")

        if args.cov_report is not None and args.ucdb is not None and vcover_bin is not None:
            args.cov_report.parent.mkdir(parents=True, exist_ok=True)
            run_cmd(
                [vcover_bin, "report", "-details", "-output", str(args.cov_report), str(args.ucdb)],
                cwd,
            )
    except RuntimeError as exc:
        print(f"[ERROR] {exc}", file=sys.stderr)
        return 1

    print("[OK] QuestaSim run completed.")
    if args.vcd is not None:
        print(f"[OK] VCD written to: {args.vcd}")
    if args.ucdb is not None:
        print(f"[OK] UCDB written to: {args.ucdb}")
    if args.cov_report is not None:
        print(f"[OK] Coverage report written to: {args.cov_report}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
