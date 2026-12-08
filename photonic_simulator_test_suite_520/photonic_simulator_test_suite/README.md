# Photonic & Quantum Simulator Validation Suite (520 Test Files)

A comprehensive, self-contained **520-file differential verification suite** covering all four major photonic and quantum simulation paradigms:

| Folder | Domain | Files | Reference Equivalence |
| :--- | :--- | :---: | :--- |
| `tests/01_cv_gaussian/` | Continuous-Variable Gaussian (CVG) | 130 | PennyLane `default.gaussian` / Strawberry Fields Gaussian |
| `tests/02_cv_fock/` | Continuous-Variable Fock Space | 120 | Strawberry Fields Fock (Kerr, Cross-Kerr, CubicPhase, Loss, PNR) |
| `tests/03_dv_linear_optics_perceval/` | Discrete-Variable Linear Optics | 130 | Quandela Perceval (MZI, Dual-Rail, HOM, Boson Sampling Permanents, Ralph CNOT/CZ) |
| `tests/04_qubit_pennylane_dropin/` | Qubit-Level Drop-In | 140 | PennyLane `default.qubit` (Non-Commutativity, Bell/GHZ, QAOA/VQE, Parameter-Shift Gradients) |

Every single one of the **520 `.py` test files** contains:
- Exact circuit/interferometer specifications (`OPS_A`, `OPS_B`, `COMPONENTS`, `MEASUREMENT`)
- Pre-verified golden reference expected values (`EXPECTED`) computed analytically via exact symplectic evolution, truncated Fock matrix exponentials, Ryser's matrix permanent, and exact statevector simulation
- Standalone execution (`python tests/.../test_xxx.py [backend]`) AND `pytest` compatibility

---

## Quick Start

### 1. Verify the Suite Out-of-the-Box (Built-in Exact NumPy/SciPy Reference)
```bash
python run_suite.py --backend numpy_ref
```

### 2. Connect Your Local Photonic Simulator
Open `simulator_adapter.py` and implement the 4 methods inside `LocalPhotonicSimulator`:
1. `run_cv_gaussian(n_modes, ops, measurement, hbar=2.0)`
2. `run_cv_fock(n_modes, cutoff, init_fock, ops, measurement, hbar=2.0)`
3. `run_dv_loqc(n_modes, components, input_state, output_state)`
4. `run_qubit(n_wires, ops, measurement)`

Then run all 520 tests (or any specific domain) against your simulator:
```bash
# Run all 520 tests against your local simulator and export a JSON report
python run_suite.py --backend local --report local_sim_report.json

# Test one physics domain at a time
python run_suite.py --backend local --domain cv_gaussian
python run_suite.py --backend local --domain cv_fock
python run_suite.py --backend local --domain dv_loqc
python run_suite.py --backend local --domain qubit

# Or run via pytest
pytest --backend=local -q
```

### 3. Live Cross-Check Against Installed Third-Party Simulators
If you have `pennylane`, `perceval-quandela`, or `strawberryfields` installed in your Python environment:
```bash
python run_suite.py --backend pennylane --domain qubit
python run_suite.py --backend pennylane --domain cv_gaussian
python run_suite.py --backend perceval --domain dv_loqc
python run_suite.py --backend sf --domain cv_fock
```

### 4. Run Any Single File Standalone
```bash
python tests/04_qubit_pennylane_dropin/01_single_qubit_non_commutativity/test_qubit_001.py numpy_ref
python tests/03_dv_linear_optics_perceval/04_loqc_gates_and_heralding/test_loqc_101.py local
```

---

## Conventions Reference
- **CV $\hbar$ convention:** $\hbar = 2.0$ (matches PennyLane `default.gaussian` & Strawberry Fields default).
- **CV Beamsplitter:** $B(\theta, \phi) = \exp(\theta(e^{i\phi} \hat{a}_0^\dagger \hat{a}_1 - e^{-i\phi} \hat{a}_0 \hat{a}_1^\dagger))$.
- **CV Two-Mode Squeezing:** $S_2(r, \phi) = \exp(r(e^{i\phi} \hat{a}_0^\dagger \hat{a}_1^\dagger - e^{-i\phi} \hat{a}_0 \hat{a}_1))$.
- **DV Linear Optics Beamsplitter:** `BS(theta)` uses Perceval `BS.Rx(theta)` ($\begin{pmatrix}\cos(\theta/2) & i\sin(\theta/2)\\ i\sin(\theta/2) & \cos(\theta/2)\end{pmatrix}$); `BS_H(theta)` uses Hadamard convention ($\begin{pmatrix}\cos(\theta/2) & \sin(\theta/2)\\ \sin(\theta/2) & -\cos(\theta/2)\end{pmatrix}$).
- **Qubit Wires:** Big-endian wire ordering (`wire 0` is MSB), matching PennyLane `default.qubit`.
