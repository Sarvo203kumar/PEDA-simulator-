# Photonics QuestaSim — Stage 3 Production & Tier-2 EDA Benchmark Suite (100 Tests / 2,689 Circuit Calls)

Stage 3 pushes your verified local photonic engine (`diff_photonic_native.dll` via your existing `simulator_adapter.py`) to **Tier-2 hardware scale, sustained burst throughput, open-system noise channels, closed-loop variational optimization, and finite-shot chi-square validation**.

## Five Stage 3 Pillars (100 Standalone `.py` Tests)

| Pillar Directory | Files | Total Calls | What It Verifies & Benchmarks |
| :--- | :---: | :---: | :--- |
| `01_tier2_extreme_scaling/` | **20** | 20 | **19–21 qubits** (up to 32 MB statevector), **96–256 CV Gaussian modes** ($512\times 512$ covariance), **10–12 photon Haar Boson Sampling permanents**, **CV Fock up to cutoff 96 (1-mode) & cutoff 12 (2-mode)** |
| `02_batch_throughput_and_ffi/` | **20** | 2,000+ | Sustained `circuits/sec` throughput, per-call FFI overhead (`ms/call`), and zero DLL state-leakage across 50–200 consecutive sweeps per domain |
| `03_mixed_states_and_noise/` | **20** | 40 | Exact Stinespring Kraus channels (Qubit Amplitude Damping $T_1$, Phase Damping $T_2$, Bell Depolarizing), CVG thermal-bath purification & cascaded loss, HOM partial distinguishability ($\mathcal{I} \in [0, 0.85]$), threshold detector efficiency + dark counts, Kerr Fock decoherence |
| `04_variational_training/` | **20** | 460+ | Full **12–24 parameter gradient vectors** ($\|\nabla f\|_2$) across VQE, Clements MZI meshes, CVG QNNs & Fock ansatze, plus **8 closed-loop 8–10 step gradient-descent training loops** |
| `05_finite_shot_and_chisquare/` | **20** | 160+ | **20,000–100,000 shot** Pearson $\chi^2$ goodness-of-fit, Total Variation Distance (TVD), and homodyne $1/\sqrt{N}$ convergence across all 4 domains |

## Quick Start (Zero Changes Needed to Your Adapter)

```bash
unzip photonic_questasim_stage3_suite.zip
cd photonic_questasim_stage3_suite

# Run all 100 Stage 3 tests against your local DLL and compare speedup vs NumPy/SciPy
python run_stage3_benchmark.py \
    --backend local \
    --adapter-path /path/to/your/simulator_adapter.py \
    --compare-speedup \
    --report stage3_local_report.json \
    --csv stage3_metrics.csv
```

Upload `stage3_local_report.json` and `stage3_metrics.csv` after running to analyze your Tier-2 scaling ceilings, sustained throughput (`circuits/sec`), and closed-loop optimization accuracy.
