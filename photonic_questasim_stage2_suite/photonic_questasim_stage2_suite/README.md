# Photonics QuestaSim — Stage 2 Advanced Verification & Benchmark Suite (120 Tests)

Stage 1 proved your engine gets basic forward-pass circuits right (520/520). **Stage 2** stress-tests your local photonic simulator (`diff_photonic_native.dll` via your Stage 1 `simulator_adapter.py`) to **QuestaSim-grade EDA verification standards**: physical conservation assertions (Photonic SVA), analytic differentiability & Hessians, high-scale latency/memory scaling, Silicon Photonics hardware impairments, and extreme numerical corners.

## Five Verification Pillars (120 Standalone `.py` Tests)

| Pillar Directory | Files | What It Stress-Tests |
| :--- | :---: | :--- |
| `01_physics_invariants_sva/` | **25** | Photonic SVA assertions: Heisenberg minimum-uncertainty saturation ($\sqrt{\Delta X^2 \Delta P^2} = 1$), 4–16 mode symplectic purity = 1, Fock norm & passive photon conservation, exhaustive LOQC Fock-sector $\sum P = 1$, Tichy/Sylvester Fourier zero-suppression laws, CHSH Bell Tsirelson bound $S = 2\sqrt{2}$, qubit probability sum-to-1 & gate involutions |
| `02_differentiability_and_gradients/` | **25** | Analytic parameter-shift vs central finite-difference convergence across CV Gaussian (Displacement, Squeezing, Rotation, BS, TMS), CV Fock non-Gaussian (Kerr, CubicPhase, CrossKerr), DV LOQC MZI/Clements phase gradients, and Qubit 1st-order gradients + 2nd-order diagonal Hessian curvature |
| `03_scaling_and_performance/` | **30** | EDA performance & memory ceilings: **6–18 qubits** ($2^{18}$ amplitudes), **8–64 CV Gaussian modes** (deep Clements meshes), **6–12 mode / 4–9 photon Boson Sampling permanents**, and **CV Fock up to cutoff=48 (1-mode) & cutoff=10 (2-mode)** |
| `04_photonic_hardware_and_noise/` | **20** | Silicon Photonics impairments: 0.5–10 dB waveguide insertion loss (vacuum-ancilla squeezing & Fock survival), MZI directional-coupler splitting errors ($\pm 1\text{--}8\%$), thermal heater drift & 20% crosstalk on 4-mode Clements meshes, HOM visibility degradation, and Ralph CNOT arm phase mismatch |
| `05_numerical_corners_and_stress/` | **20** | Numerical stability extremes: high squeezing $r=2.0\text{--}4.0$ (variance span $e^{\pm 8}$), 80–120 gate round-trip drift ($U^\dagger U = I$), $10^{-7}$ rad tiny angles, $10000\pi$ phase wrapping, 4–6 photon bunching factorials, and CVG $\leftrightarrow$ Fock cross-engine parity |

---

## Quick Start (Zero Changes Needed to Your Stage 1 Adapter)

Stage 2 reuses the exact 4 methods you already implemented in `LocalPhotonicSimulator` inside your Stage 1 `simulator_adapter.py`.

```bash
unzip photonic_questasim_stage2_suite.zip
cd photonic_questasim_stage2_suite

# 1. Run all 120 Stage 2 tests against your local DLL simulator and export report + CSV
python run_stage2_benchmark.py \
    --backend local \
    --adapter-path /path/to/your/simulator_adapter.py \
    --report stage2_local_report.json \
    --csv stage2_scaling_metrics.csv

# 2. Measure exact native DLL speedup (x) vs NumPy reference on the Scaling pillar
python run_stage2_benchmark.py \
    --backend local \
    --adapter-path /path/to/your/simulator_adapter.py \
    --pillar scaling \
    --compare-speedup \
    --report stage2_speedup_report.json

# 3. Run via pytest
pytest --backend=local --adapter-path=/path/to/your/simulator_adapter.py -q
```

Upload `stage2_local_report.json` (or `stage2_speedup_report.json`) back to analyze your scaling curves, speedup factors, and any numerical corner issues.
