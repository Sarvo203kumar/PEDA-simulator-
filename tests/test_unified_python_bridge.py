"""
Cross-Domain Python SDK Integration Tests for `photon_eda` (Gap 6 + Gap 7).
Validates the unified Python -> C-ABI Rust bridge across:
1. Project manifest validation (`photon_eda.toml`)
2. Electro-Photonic Bridge (HDL 4-state DAC registers -> MZI transmission + X propagation)
3. Closed-Loop Differentiable VJP Optimization -> HDL Verification -> PDK DRC
"""

import math
import os
import sys

import pytest

# Ensure `python/` is importable regardless of cwd
REPO_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
PYTHON_DIR = os.path.join(REPO_ROOT, "python")
if PYTHON_DIR not in sys.path:
    sys.path.insert(0, PYTHON_DIR)

import photon_eda  # noqa: E402


def test_validate_example_manifest():
    manifest = os.path.join(
        REPO_ROOT, "examples", "photonic_qpu_with_cmos_driver", "photon_eda.toml"
    )
    assert photon_eda.validate_manifest(manifest) is True
    assert photon_eda.validate_manifest("nonexistent_manifest.toml") is False


def test_python_electro_photonic_bridge_and_x_propagation():
    bridge = photon_eda.ElectroPhotonicBridge(wavelength_m=1.55e-6)

    # 0 -> cross state
    res0 = bridge.eval_dac_registers(dac0_aval=0, dac0_bval=0)
    assert not res0.is_unknown_x
    assert res0.bar_transmission < 1e-6
    assert math.isclose(res0.cross_transmission, 1.0, abs_tol=1e-6)

    # 16-bit DAC code for pi phase shift: V = sqrt(0.02 * 100) = sqrt(2) -> 1.4142V -> code ~18536
    code_pi = int(round((math.sqrt(2.0) / 5.0) * 65535))
    res_pi = bridge.eval_dac_registers(dac0_aval=code_pi, dac0_bval=0)
    assert not res_pi.is_unknown_x
    assert math.isclose(res_pi.phase0_rad, math.pi, abs_tol=1e-3)
    assert math.isclose(res_pi.bar_transmission, 1.0, abs_tol=1e-4)
    assert res_pi.detector0_click_prob > 0.90

    # X-state propagation (bval != 0)
    res_x = bridge.eval_dac_registers(dac0_aval=0xFFFF, dac0_bval=0xFFFF)
    assert res_x.is_unknown_x is True
    assert math.isnan(res_x.voltage0_v)
    assert math.isnan(res_x.phase0_rad)


def test_python_closed_loop_vjp_optimize():
    res = photon_eda.run_closed_loop_optimize(target_bar_transmission=1.0, wavelength_m=1.55e-6)
    assert res.passed is True
    assert res.drc_clean is True
    assert res.verified_hdl_bar_transmission > 0.999
    assert res.dac_code0 > 0


def test_python_phase2_multimode_qpu_closed_loop():
    res = photon_eda.run_multimode_closed_loop(
        preset="qft4",
        coupler_kappa_error=0.03,
        thermal_crosstalk_coeff=0.05,
    )
    assert res.passed is True
    assert res.drc_clean is True
    assert res.uncalibrated_fidelity < 0.999
    assert res.verified_hdl_fidelity >= 0.999
    assert res.num_heaters == 16
    assert res.sva_passed > 0
    assert res.settling_cycles >= 1


def test_python_package_discovery_and_pennylane_bridge():
    import numpy as np

    src_dir = os.path.join(REPO_ROOT, "src")
    if src_dir not in sys.path:
        sys.path.insert(0, src_dir)

    import diff_photonic
    import diff_photonic_eda

    assert hasattr(diff_photonic, "native_version")
    assert hasattr(diff_photonic_eda, "__file__")
    assert hasattr(photon_eda, "decompose_optical_unitary_to_mzi")

    if photon_eda.is_pennylane_rust_dll_available():
        hadamard_2 = np.array([[1.0, 1.0], [1.0, -1.0]], dtype=np.complex128) / math.sqrt(2.0)
        cells = photon_eda.decompose_optical_unitary_to_mzi(hadamard_2)
        assert len(cells) >= 1
        assert "theta_rad" in cells[0]
        assert "v_theta_volts" in cells[0]

    if not photon_eda.is_pennylane_available():
        with pytest.raises(ImportError):
            photon_eda.get_pennylane_device(wires=2)


def test_python_phase5_multiphysics_qpu_and_rtl_trace():
    import json

    # 1. Custom 4x4 unitary JSON through full Clements + Thermal + IR + PEX + LVS + DRC pipeline
    custom_u = json.dumps({
        "real": [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        "imag": [[0.0] * 4 for _ in range(4)],
    })
    mp_res = photon_eda.evaluate_multiphysics_qpu(custom_u, coupler_kappa_error=0.02, thermal_crosstalk_coeff=0.04)
    assert mp_res.passed is True
    assert mp_res.num_modes == 4
    assert mp_res.verified_hdl_fidelity >= 0.999
    assert mp_res.worst_corner_fidelity > 0.5
    assert mp_res.peak_temp_c >= 25.0
    assert mp_res.lvs_matched is True
    assert mp_res.drc_clean is True

    # 2. Live elaborated RTL -> ElectroPhotonicBridge CSV trace extraction
    manifest = os.path.join(
        REPO_ROOT, "examples", "photonic_qpu_with_cmos_driver", "photon_eda.toml"
    )
    csv_text = photon_eda.run_rtl_cosim_trace(manifest, cycles=6)
    lines = [ln for ln in csv_text.strip().splitlines() if ln.strip()]
    assert lines[0].startswith("time_ns,bar_transmission,cross_transmission")
    assert len(lines) >= 2


def test_python_phase6_unified_signoff():
    res = photon_eda.run_full_signoff("qft4")
    assert res.overall_passed is True
    assert res.tapeout_approved is True
    assert res.toggle_coverage_pct >= 95.0
    assert res.qec_mwpm_success is True
    assert res.cpo_ucie_tbps > 1.0
    assert res.cpo_dwdm_margin_db > 0.0
    assert res.cpo_locked is True
    assert res.onn_loss_reduced is True


def test_python_phase7_research_and_jax_custom_vjp():
    import jax
    import jax.numpy as jnp

    # 1. Tracks R1-R4 unified research suite
    r = photon_eda.run_research_suite()
    assert r.all_passed is True
    assert r.r1_cryo_ok is True
    assert r.r1_speedup_pct > 25.0
    assert r.r1_eo_bar_transmission > 0.99
    assert r.r2_smt_ok is True
    assert r.r3_ilt_ok is True
    assert r.r3_curvilinear_fidelity >= r.r3_manhattan_fidelity
    assert r.r4_qem_ok is True
    assert r.r4_zne_reduction_factor > 5.0
    assert r.r4_mle_purity > 0.85

    # 2. Track R5: Analytical Rust VJP vs central finite differences & JAX custom_vjp
    p0 = 0.008  # 8 mW on P_pi = 20 mW MZI
    eps = 1e-6
    t_center, grad_vjp = photon_eda.mzi_forward_and_vjp(p0)
    t_plus, _ = photon_eda.mzi_forward_and_vjp(p0 + eps)
    t_minus, _ = photon_eda.mzi_forward_and_vjp(p0 - eps)
    grad_fd = (t_plus - t_minus) / (2.0 * eps)
    assert math.isclose(grad_vjp, grad_fd, rel_tol=1e-4, abs_tol=1e-3)

    jax_mzi_fn = photon_eda.make_jax_mzi_transmission_fn()
    val = float(jax_mzi_fn(jnp.array(p0, dtype=jnp.float64)))
    grad_jax = float(jax.grad(jax_mzi_fn)(jnp.array(p0, dtype=jnp.float64)))
    assert math.isclose(val, t_center, abs_tol=1e-9)
    assert math.isclose(grad_jax, grad_vjp, rel_tol=1e-6, abs_tol=1e-6)


def test_python_phase8_uvm_3dic_and_jax_dual_vjp_opt():
    import jax
    import jax.numpy as jnp

    # 1. Tracks R6 (UVM 1.2) + R7 (3D-IC Microfluidic + Hybrid Bonding + SSTA + 3D NEGF)
    v2 = photon_eda.run_full_research_v2()
    assert v2.all_passed is True
    assert v2.r6_uvm_ok is True
    assert v2.r6_scoreboard_passes >= 6
    assert v2.r7_3dic_ok is True
    assert v2.r7_junction_temp_c < 65.0
    assert v2.r7_ssta_yield_pct > 90.0
    assert v2.r7_negf_ion_ioff > 100.0

    # 2. Dual-heater exact VJP gradient ascent optimizing [p0, p1] via @jax.custom_vjp
    dual_fn = photon_eda.make_jax_mzi_dual_fn()
    params = jnp.array([0.004, 0.001], dtype=jnp.float64)
    init_t = float(dual_fn(params))
    grad_fn = jax.grad(dual_fn)

    # Check exact push-pull antisymmetry dT/dP0 = -dT/dP1 at balanced splitter
    g_init = grad_fn(params)
    assert math.isclose(float(g_init[0]), -float(g_init[1]), rel_tol=1e-4, abs_tol=1e-4)

    lr = 5.0e-5
    for _ in range(35):
        params = jnp.clip(params + lr * grad_fn(params), 0.0, 0.040)
    opt_t = float(dual_fn(params))
    assert opt_t > init_t
    # DirectionalCouplerModel 50/50 splitters carry 0.1 dB loss each (0.2 dB total => peak 10^-0.02 ~= 0.9550)
    assert opt_t > 0.954


def test_python_phase9_ffi_dpi_bridge():
    dpi = photon_eda.verify_ffi_dpi_boundary()
    assert dpi.passed is True
    assert dpi.calibrated_bar_transmission > 0.999
    assert dpi.x_detected is True
    assert dpi.firewall_clean is True


def test_python_phase10_ultra_benchmark():
    ultra = photon_eda.run_ultra_benchmark()
    assert ultra.passed is True
    assert ultra.soa_parallel_and_mops > 10.0
    assert ultra.slotted_wheel_mevents_per_sec > 1.0
    assert ultra.procedural_events_per_sec > 10_000.0
    assert ultra.ucis_line_pct > 50.0
