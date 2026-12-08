import os
import sys
import re
import json
import textwrap

doc_path = r"d:\reverse engineering data\docs\photonic_simulator_architecture.md"
if not os.path.exists(doc_path):
    print("FAIL: File does not exist")
    sys.exit(1)

with open(doc_path, "r", encoding="utf-8") as f:
    text = f.read()
    lines = text.splitlines()

print(f"Total lines: {len(lines)}")
print(f"Total bytes: {len(text.encode('utf-8'))}")

# Check sections 1 to 10
required_sections = [
    "## 1. Executive Overview & System Topology",
    "## 2. Layer A: Device Solvers Specification",
    "## 3. Layer B: Compact Model Library (CML) & S-Parameter Extraction",
    "## 4. Layer C: Differentiable Circuit Simulator Core",
    "## 5. Layer D: Layout and PDK Adapter",
    "## 6. Layer E: Electro-Optic Co-Simulation Hooks",
    "## 7. Layer F: Quantum Photonic Bridge",
    "## 8. Unified Data-Model Specifications & Extensible Plugin API",
    "## 9. Comprehensive Verification & Test Strategy",
    "## 10. Clean-Room Provenance & Compliance Register"
]

all_sections_pass = True
for s in required_sections:
    if s in text:
        print(f"PASS: Found {s}")
    else:
        print(f"FAIL: Missing {s}")
        all_sections_pass = False

# Check benchmarks BM-1 to BM-9
all_bm_pass = True
for i in range(1, 10):
    bm = f"BM-{i}"
    if bm in text:
        print(f"PASS: Found benchmark {bm}")
    else:
        print(f"FAIL: Missing benchmark {bm}")
        all_bm_pass = False

# Check for forbidden placeholders
placeholders = ["TODO", "FIXME", "TBD", "PLACEHOLDER", "DUMMY"]
found_placeholders = []
for p in placeholders:
    matches = re.findall(r"\b" + p + r"\b", text)
    if matches:
        found_placeholders.append((p, len(matches)))

if found_placeholders:
    print(f"WARNING: Found placeholders: {found_placeholders}")
else:
    print("PASS: Zero placeholders found")

# Robust markdown fence extractor
fence_pattern = re.compile(r"^[ \t]*```(\w+)?\s*\n(.*?)\n[ \t]*```[ \t]*$", re.MULTILINE | re.DOTALL)
matches = fence_pattern.findall(text)

json_blocks = [m[1] for m in matches if m[0] == "json"]
python_blocks = [m[1] for m in matches if m[0] == "python"]
verilog_blocks = [m[1] for m in matches if m[0] == "verilog"]
ebnf_blocks = [m[1] for m in matches if m[0] == "ebnf"]

print(f"\nCode blocks found: {len(json_blocks)} JSON, {len(python_blocks)} Python, {len(verilog_blocks)} Verilog, {len(ebnf_blocks)} EBNF")

all_json_pass = True
for idx, jb in enumerate(json_blocks, 1):
    dedented = textwrap.dedent(jb).strip()
    try:
        json.loads(dedented)
        print(f"PASS: JSON block {idx} is valid JSON")
    except Exception as e:
        print(f"FAIL: JSON block {idx} invalid: {e}")
        all_json_pass = False

all_py_pass = True
for idx, pb in enumerate(python_blocks, 1):
    dedented = textwrap.dedent(pb)
    try:
        compile(dedented, f"<block_{idx}>", "exec")
        print(f"PASS: Python block {idx} compiles successfully")
    except Exception as e:
        print(f"FAIL: Python block {idx} compilation error: {e}")
        all_py_pass = False

print(f"PASS: Verilog blocks count = {len(verilog_blocks)}")
print(f"PASS: EBNF blocks count = {len(ebnf_blocks)}")

if all_sections_pass and all_bm_pass and not found_placeholders and all_json_pass and all_py_pass:
    print("\n========================================================")
    print("OVERALL VERIFICATION STATUS: ALL CHECKS PASSED (100%)")
    print("========================================================")
    sys.exit(0)
else:
    print("\nOVERALL VERIFICATION STATUS: SOME CHECKS FAILED")
    sys.exit(1)
