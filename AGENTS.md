# Antigravity Native Reverse Engineering & REA Integration

This workspace is configured with **REA (Reverse Engineer Anything)** and **Ghidra** as Antigravity's native, first-class reverse engineering and binary analysis engine.

---

## 1. Core Operating Principles

- **Autonomous Tool Routing**: Whenever an investigation involves a compiled executable (PE, ELF, Mach-O), firmware image, Android package (APK), archive (ZIP, ASAR, MSIX, PyInstaller), or WebAssembly module, route directly to REA MCP tools (`open_binary`, `binary_session`, `analyze_javascript_application`, `inspect_artifact`, etc.).
- **Evidence Provenance & Rigor**:
  - Distinguish strictly between **Observations** (direct disassembly, byte values, headers), **Derivations** (call graphs, type signatures), **Inferences** (algorithmic intent, suspected origins), and **Unknowns**.
  - Always maintain structured evidence ledgers for reconstructive audits.
- **Engine Coordination**:
  - Leverage **Ghidra** (`C:\Tools\ghidra`) through REA's headless bridge for deep native decompilation and control-flow recovery.
  - Use REA's internal static AST and module-graph engines for zero-dependency JavaScript/ASAR/Electron analysis.
- **Read-Only Non-Destructive Analysis**: Binary targets, session caches, and debug attachments are read-only. Never modify binary targets unless explicitly directed to create a patch or hook.

---

## 2. Workspace Domain Workflows

### Pre-Silicon, Simulation & Hardware Firmware
- Bridge hardware verification data (waveforms, netlists, QuestaSim/Verilator traces) with software runtime binaries executing on target microarchitectures.
- Analyze bootloader ROMs, firmware payloads, and hardware register maps alongside RTL/Cocotb testbenches.

### Binary Triage & Decompilation
- **Initial Triage**: Call `open_binary` -> `binary_overview` -> `inspect_binary_layout` -> `inspect_native_exports`/`imports`.
- **Targeted Functions**: Locate key procedures with `search_procedures` / `list_names`, then analyze assembly via `procedure_assembly` or high-level pseudo-code via `procedure_pseudo_code`.
- **Cross-References**: Trace data and control flow with `xrefs` and `build_call_path`.

### Package & Electron Bundles
- Analyze unpackaged or ASAR archives using `analyze_javascript_application` with bounded scopes to trace security-sensitive endpoints, IPC handlers, and proprietary modules.
