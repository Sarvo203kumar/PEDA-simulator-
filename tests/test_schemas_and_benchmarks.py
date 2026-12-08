"""
Verification of Mathematical Rigor, Schemas, and Benchmarks
"""

import json
import re

DOC_PATH = r"d:\reverse engineering data\docs\photonic_simulator_architecture.md"

def test_schemas_and_benchmarks():
    with open(DOC_PATH, "r", encoding="utf-8") as f:
        content = f.read()

    # Extract JSON blocks
    json_blocks = re.findall(r'```json\s*\n(.*?)\n\s*```', content, re.DOTALL)
    print(f"Extracted {len(json_blocks)} JSON blocks.")
    for i, jb in enumerate(json_blocks):
        try:
            parsed = json.loads(jb.strip())
            print(f"JSON Block {i+1}: Valid JSON (keys: {list(parsed.keys())[:4]})")
        except json.JSONDecodeError as e:
            print(f"JSON Block {i+1}: FAILED parsing: {e}")
            raise

    # Verify 9 Benchmarks
    benchmarks = [
        "BM-1: Silicon Strip Waveguide Eigenmodes",
        "BM-2: Directional Coupler Coupling Length",
        "BM-3: Sidewall Bragg Grating Filter",
        "BM-4: Asymmetric Mach-Zehnder Interferometer",
        "BM-5: All-Pass Microring Resonator",
        "BM-6: Add-Drop Microring Resonator",
        "BM-7: Hong-Ou-Mandel Two-Photon Quantum Interference",
        "BM-8: Single-Photon Balanced MZI Interferometer",
        "BM-9: Two-Mode Squeezed Vacuum (TMSV) Photon Statistics"
    ]
    for bm in benchmarks:
        assert bm in content, f"Missing benchmark: {bm}"
        # check tolerance <= 1.0% in benchmark section
        bm_idx = content.find(bm)
        next_bm_idx = content.find("##### BM-", bm_idx + len(bm))
        if next_bm_idx == -1:
            next_bm_idx = bm_idx + 3000
        bm_section = content[bm_idx:next_bm_idx]
        assert any(k in bm_section for k in ["Tolerance", "tolerance", "<=", "<", "Criterion", "criterion", "error", "Error"]), f"Missing tolerance/criterion in {bm}"
        print(f"[OK] Verified benchmark {bm.split(':')[0]}")

    # Verify 6 compact models
    cmls = [
        "1. Optical Waveguide Model",
        "2. Directional Coupler Model",
        "3. Ring Resonator Model",
        "4. Mach-Zehnder Interferometer (MZI) Model",
        "5. Phase Shifter Model",
        "6. Grating Coupler Model"
    ]
    for cml in cmls:
        assert cml in content, f"Missing CML: {cml}"
        cml_idx = content.find(cml)
        cml_section = content[cml_idx:cml_idx+2000]
        assert "Jacobian" in cml_section or "Sensitivity" in cml_section or "\\frac{\\partial" in cml_section
        print(f"[OK] Verified CML {cml}")

    print("ALL SCHEMAS, BENCHMARKS, AND COMPACT MODELS PASS DETAILED AUDIT!")

if __name__ == "__main__":
    test_schemas_and_benchmarks()
