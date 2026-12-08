"""
Unified Python wrappers for the Rust Electro-Photonic Bridge, Closed-Loop VJP Optimizer,
and Project Manifest Validator exposed by `diff_photonic_native`.
"""

import ctypes
from dataclasses import dataclass
from diff_photonic.native import _LIB


_LIB.photon_eda_bridge_eval_dac_to_photonic.argtypes = [
    ctypes.c_uint64,
    ctypes.c_uint64,
    ctypes.c_uint64,
    ctypes.c_uint64,
    ctypes.c_double,
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_int32),
]
_LIB.photon_eda_bridge_eval_dac_to_photonic.restype = ctypes.c_int32

_LIB.photon_eda_closed_loop_optimize.argtypes = [
    ctypes.c_double,
    ctypes.c_double,
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_uint16),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_int32),
]
_LIB.photon_eda_closed_loop_optimize.restype = ctypes.c_int32

_LIB.photon_eda_validate_manifest.argtypes = [ctypes.c_char_p]
_LIB.photon_eda_validate_manifest.restype = ctypes.c_int32

_LIB.photon_eda_closed_loop_qpu_verify.argtypes = [
    ctypes.c_int32,
    ctypes.c_double,
    ctypes.c_double,
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_size_t),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_uint32),
    ctypes.POINTER(ctypes.c_uint64),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_int32),
]
_LIB.photon_eda_closed_loop_qpu_verify.restype = ctypes.c_int32

_LIB.photon_eda_closed_loop_qpu_multiphysics.argtypes = [
    ctypes.c_char_p,
    ctypes.c_double,
    ctypes.c_double,
    ctypes.POINTER(ctypes.c_size_t),
    ctypes.POINTER(ctypes.c_size_t),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_int32),
]
_LIB.photon_eda_closed_loop_qpu_multiphysics.restype = ctypes.c_int32

_LIB.photon_eda_run_rtl_trace_csv.argtypes = [
    ctypes.c_char_p,
    ctypes.c_size_t,
    ctypes.c_char_p,
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_size_t),
]
_LIB.photon_eda_run_rtl_trace_csv.restype = ctypes.c_int32

_LIB.photon_eda_run_full_signoff.argtypes = [
    ctypes.c_int32,
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_int32),
]
_LIB.photon_eda_run_full_signoff.restype = ctypes.c_int32

_LIB.photon_eda_run_research_suite.argtypes = [
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_int32),
]
_LIB.photon_eda_run_research_suite.restype = ctypes.c_int32

_LIB.photon_eda_mzi_vjp_step.argtypes = [
    ctypes.c_double,
    ctypes.c_double,
    ctypes.c_double,
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
]
_LIB.photon_eda_mzi_vjp_step.restype = ctypes.c_int32

_LIB.photon_eda_run_research_v2.argtypes = [
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_size_t),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_int32),
]
_LIB.photon_eda_run_research_v2.restype = ctypes.c_int32

_LIB.photon_eda_mzi_dual_vjp_step.argtypes = [
    ctypes.c_double,
    ctypes.c_double,
    ctypes.c_double,
    ctypes.c_double,
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
]
_LIB.photon_eda_mzi_dual_vjp_step.restype = ctypes.c_int32

_LIB.photon_eda_verify_ffi_dpi.argtypes = [
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_int32),
    ctypes.POINTER(ctypes.c_int32),
]
_LIB.photon_eda_verify_ffi_dpi.restype = ctypes.c_int32

_LIB.photon_eda_run_ultra_benchmark.argtypes = [
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_int32),
]
_LIB.photon_eda_run_ultra_benchmark.restype = ctypes.c_int32


@dataclass
class BridgeEvalResult:
    voltage0_v: float
    phase0_rad: float
    bar_transmission: float
    cross_transmission: float
    detector0_click_prob: float
    is_unknown_x: bool


@dataclass
class ClosedLoopResult:
    initial_bar_transmission: float
    verified_hdl_bar_transmission: float
    dac_code0: int
    drc_clean: bool
    passed: bool


class ElectroPhotonicBridge:
    """Python interface to the Rust `ElectroPhotonicBridge` co-simulation kernel."""

    def __init__(self, wavelength_m: float = 1.55e-6):
        self.wavelength_m = wavelength_m

    def eval_dac_registers(
        self,
        dac0_aval: int,
        dac0_bval: int = 0,
        dac1_aval: int = 0,
        dac1_bval: int = 0,
    ) -> BridgeEvalResult:
        v0 = ctypes.c_double()
        phi0 = ctypes.c_double()
        t_bar = ctypes.c_double()
        t_cross = ctypes.c_double()
        det0 = ctypes.c_double()
        is_x = ctypes.c_int32()

        rc = _LIB.photon_eda_bridge_eval_dac_to_photonic(
            ctypes.c_uint64(dac0_aval),
            ctypes.c_uint64(dac0_bval),
            ctypes.c_uint64(dac1_aval),
            ctypes.c_uint64(dac1_bval),
            ctypes.c_double(self.wavelength_m),
            ctypes.byref(v0),
            ctypes.byref(phi0),
            ctypes.byref(t_bar),
            ctypes.byref(t_cross),
            ctypes.byref(det0),
            ctypes.byref(is_x),
        )
        if rc != 0:
            raise RuntimeError(f"photon_eda_bridge_eval_dac_to_photonic failed with code {rc}")

        return BridgeEvalResult(
            voltage0_v=v0.value,
            phase0_rad=phi0.value,
            bar_transmission=t_bar.value,
            cross_transmission=t_cross.value,
            detector0_click_prob=det0.value,
            is_unknown_x=bool(is_x.value),
        )


def run_closed_loop_optimize(
    target_bar_transmission: float = 1.0,
    wavelength_m: float = 1.55e-6,
) -> ClosedLoopResult:
    init_bar = ctypes.c_double()
    ver_bar = ctypes.c_double()
    dac0 = ctypes.c_uint16()
    drc_clean = ctypes.c_int32()
    passed = ctypes.c_int32()

    rc = _LIB.photon_eda_closed_loop_optimize(
        ctypes.c_double(target_bar_transmission),
        ctypes.c_double(wavelength_m),
        ctypes.byref(init_bar),
        ctypes.byref(ver_bar),
        ctypes.byref(dac0),
        ctypes.byref(drc_clean),
        ctypes.byref(passed),
    )
    if rc != 0:
        raise RuntimeError(f"photon_eda_closed_loop_optimize failed with code {rc}")

    return ClosedLoopResult(
        initial_bar_transmission=init_bar.value,
        verified_hdl_bar_transmission=ver_bar.value,
        dac_code0=dac0.value,
        drc_clean=bool(drc_clean.value),
        passed=bool(passed.value),
    )


def validate_manifest(path: str) -> bool:
    rc = _LIB.photon_eda_validate_manifest(path.encode("utf-8"))
    return rc == 0


@dataclass
class MultiModeClosedLoopResult:
    uncalibrated_fidelity: float
    verified_hdl_fidelity: float
    num_heaters: int
    total_power_mw: float
    settling_cycles: int
    sva_passed: int
    drc_clean: bool
    passed: bool


def run_multimode_closed_loop(
    preset: str = "qft4",
    coupler_kappa_error: float = 0.03,
    thermal_crosstalk_coeff: float = 0.05,
) -> MultiModeClosedLoopResult:
    preset_map = {
        "qft4": 0,
        "hadamard4": 1,
        "bell_cnot4": 2,
        "qft8": 3,
        "hadamard8": 4,
        "qft16": 5,
    }
    preset_id = preset_map.get(preset.lower(), 0)

    uncal = ctypes.c_double()
    ver_fid = ctypes.c_double()
    n_heat = ctypes.c_size_t()
    pwr = ctypes.c_double()
    settle = ctypes.c_uint32()
    sva_ok = ctypes.c_uint64()
    drc_clean = ctypes.c_int32()
    passed = ctypes.c_int32()

    rc = _LIB.photon_eda_closed_loop_qpu_verify(
        ctypes.c_int32(preset_id),
        ctypes.c_double(coupler_kappa_error),
        ctypes.c_double(thermal_crosstalk_coeff),
        ctypes.byref(uncal),
        ctypes.byref(ver_fid),
        ctypes.byref(n_heat),
        ctypes.byref(pwr),
        ctypes.byref(settle),
        ctypes.byref(sva_ok),
        ctypes.byref(drc_clean),
        ctypes.byref(passed),
    )
    if rc != 0:
        raise RuntimeError(f"photon_eda_closed_loop_qpu_verify failed with code {rc}")

    return MultiModeClosedLoopResult(
        uncalibrated_fidelity=uncal.value,
        verified_hdl_fidelity=ver_fid.value,
        num_heaters=n_heat.value,
        total_power_mw=pwr.value,
        settling_cycles=settle.value,
        sva_passed=sva_ok.value,
        drc_clean=bool(drc_clean.value),
        passed=bool(passed.value),
    )


@dataclass
class MultiPhysicsQpuResult:
    num_modes: int
    num_heaters: int
    uncalibrated_fidelity: float
    verified_hdl_fidelity: float
    worst_corner_fidelity: float
    peak_temp_c: float
    max_ir_drop_mv: float
    pex_elmore_ps: float
    lvs_matched: bool
    drc_clean: bool
    passed: bool


def evaluate_multiphysics_qpu(
    preset_or_unitary_json: str = "qft8",
    coupler_kappa_error: float = 0.03,
    thermal_crosstalk_coeff: float = 0.05,
) -> MultiPhysicsQpuResult:
    n_modes = ctypes.c_size_t()
    n_heaters = ctypes.c_size_t()
    uncal = ctypes.c_double()
    ver_fid = ctypes.c_double()
    worst_corner = ctypes.c_double()
    peak_temp = ctypes.c_double()
    ir_drop = ctypes.c_double()
    pex_ps = ctypes.c_double()
    lvs_ok = ctypes.c_int32()
    drc_clean = ctypes.c_int32()
    passed = ctypes.c_int32()

    rc = _LIB.photon_eda_closed_loop_qpu_multiphysics(
        preset_or_unitary_json.encode("utf-8"),
        ctypes.c_double(coupler_kappa_error),
        ctypes.c_double(thermal_crosstalk_coeff),
        ctypes.byref(n_modes),
        ctypes.byref(n_heaters),
        ctypes.byref(uncal),
        ctypes.byref(ver_fid),
        ctypes.byref(worst_corner),
        ctypes.byref(peak_temp),
        ctypes.byref(ir_drop),
        ctypes.byref(pex_ps),
        ctypes.byref(lvs_ok),
        ctypes.byref(drc_clean),
        ctypes.byref(passed),
    )
    if rc != 0:
        raise RuntimeError(f"photon_eda_closed_loop_qpu_multiphysics failed with code {rc}")

    return MultiPhysicsQpuResult(
        num_modes=n_modes.value,
        num_heaters=n_heaters.value,
        uncalibrated_fidelity=uncal.value,
        verified_hdl_fidelity=ver_fid.value,
        worst_corner_fidelity=worst_corner.value,
        peak_temp_c=peak_temp.value,
        max_ir_drop_mv=ir_drop.value,
        pex_elmore_ps=pex_ps.value,
        lvs_matched=bool(lvs_ok.value),
        drc_clean=bool(drc_clean.value),
        passed=bool(passed.value),
    )


def run_rtl_cosim_trace(manifest_path: str, cycles: int = 8) -> str:
    cap = 65536
    buf = ctypes.create_string_buffer(cap)
    written = ctypes.c_size_t()
    rc = _LIB.photon_eda_run_rtl_trace_csv(
        manifest_path.encode("utf-8"),
        ctypes.c_size_t(cycles),
        buf,
        ctypes.c_size_t(cap),
        ctypes.byref(written),
    )
    if rc != 0:
        raise RuntimeError(f"photon_eda_run_rtl_trace_csv failed with code {rc}")
    return buf.value[: written.value].decode("utf-8", errors="replace")


@dataclass
class UnifiedSignoffResult:
    tapeout_approved: bool
    toggle_coverage_pct: float
    qec_mwpm_success: bool
    qec_logical_error_rate: float
    cpo_ucie_tbps: float
    cpo_dwdm_margin_db: float
    cpo_locked: bool
    onn_loss_reduced: bool
    overall_passed: bool


def run_full_signoff(preset: str = "qft4") -> UnifiedSignoffResult:
    preset_map = {"qft4": 0, "hadamard4": 1, "bell_cnot4": 2, "qft8": 3}
    preset_id = preset_map.get(preset.lower(), 0)

    tapeout = ctypes.c_int32()
    tog = ctypes.c_double()
    mwpm_ok = ctypes.c_int32()
    log_err = ctypes.c_double()
    tbps = ctypes.c_double()
    margin = ctypes.c_double()
    locked = ctypes.c_int32()
    onn_ok = ctypes.c_int32()
    overall = ctypes.c_int32()

    rc = _LIB.photon_eda_run_full_signoff(
        ctypes.c_int32(preset_id),
        ctypes.byref(tapeout),
        ctypes.byref(tog),
        ctypes.byref(mwpm_ok),
        ctypes.byref(log_err),
        ctypes.byref(tbps),
        ctypes.byref(margin),
        ctypes.byref(locked),
        ctypes.byref(onn_ok),
        ctypes.byref(overall),
    )
    if rc != 0:
        raise RuntimeError(f"photon_eda_run_full_signoff failed with code {rc}")

    return UnifiedSignoffResult(
        tapeout_approved=bool(tapeout.value),
        toggle_coverage_pct=tog.value,
        qec_mwpm_success=bool(mwpm_ok.value),
        qec_logical_error_rate=log_err.value,
        cpo_ucie_tbps=tbps.value,
        cpo_dwdm_margin_db=margin.value,
        cpo_locked=bool(locked.value),
        onn_loss_reduced=bool(onn_ok.value),
        overall_passed=bool(overall.value),
    )


@dataclass
class ResearchSuiteResult:
    r1_cryo_ok: bool
    r1_speedup_pct: float
    r1_eo_bar_transmission: float
    r2_smt_ok: bool
    r2_peak_temp_c: float
    r3_ilt_ok: bool
    r3_manhattan_fidelity: float
    r3_curvilinear_fidelity: float
    r4_qem_ok: bool
    r4_zne_reduction_factor: float
    r4_mle_purity: float
    all_passed: bool


def run_research_suite() -> ResearchSuiteResult:
    r1_ok = ctypes.c_int32()
    r1_spd = ctypes.c_double()
    r1_bar = ctypes.c_double()
    r2_ok = ctypes.c_int32()
    r2_temp = ctypes.c_double()
    r3_ok = ctypes.c_int32()
    r3_man = ctypes.c_double()
    r3_ilt = ctypes.c_double()
    r4_ok = ctypes.c_int32()
    r4_zne = ctypes.c_double()
    r4_pur = ctypes.c_double()
    all_ok = ctypes.c_int32()

    rc = _LIB.photon_eda_run_research_suite(
        ctypes.byref(r1_ok),
        ctypes.byref(r1_spd),
        ctypes.byref(r1_bar),
        ctypes.byref(r2_ok),
        ctypes.byref(r2_temp),
        ctypes.byref(r3_ok),
        ctypes.byref(r3_man),
        ctypes.byref(r3_ilt),
        ctypes.byref(r4_ok),
        ctypes.byref(r4_zne),
        ctypes.byref(r4_pur),
        ctypes.byref(all_ok),
    )
    if rc != 0:
        raise RuntimeError(f"photon_eda_run_research_suite failed with code {rc}")

    return ResearchSuiteResult(
        r1_cryo_ok=bool(r1_ok.value),
        r1_speedup_pct=r1_spd.value,
        r1_eo_bar_transmission=r1_bar.value,
        r2_smt_ok=bool(r2_ok.value),
        r2_peak_temp_c=r2_temp.value,
        r3_ilt_ok=bool(r3_ok.value),
        r3_manhattan_fidelity=r3_man.value,
        r3_curvilinear_fidelity=r3_ilt.value,
        r4_qem_ok=bool(r4_ok.value),
        r4_zne_reduction_factor=r4_zne.value,
        r4_mle_purity=r4_pur.value,
        all_passed=bool(all_ok.value),
    )


def mzi_forward_and_vjp(
    heater_power_w: float,
    wavelength_m: float = 1.55e-6,
    p_pi_watts: float = 0.020,
) -> tuple[float, float]:
    """Compute exact MZI bar transmission T_bar and analytical VJP dT_bar/dP in Rust."""
    bar_t = ctypes.c_double()
    grad_p = ctypes.c_double()
    rc = _LIB.photon_eda_mzi_vjp_step(
        ctypes.c_double(heater_power_w),
        ctypes.c_double(wavelength_m),
        ctypes.c_double(p_pi_watts),
        ctypes.byref(bar_t),
        ctypes.byref(grad_p),
    )
    if rc != 0:
        raise RuntimeError(f"photon_eda_mzi_vjp_step failed with code {rc}")
    return float(bar_t.value), float(grad_p.value)


def make_jax_mzi_transmission_fn(
    wavelength_m: float = 1.55e-6,
    p_pi_watts: float = 0.020,
):
    """Return a `@jax.custom_vjp` function backed by Rust `CompiledCircuit::backward_vjp`."""
    import jax
    import jax.numpy as jnp
    import numpy as np

    jax.config.update("jax_enable_x64", True)

    def _rust_fwd_cb(p):
        t_val, _ = mzi_forward_and_vjp(float(np.asarray(p).item()), wavelength_m, p_pi_watts)
        return np.asarray(t_val, dtype=np.float64)

    def _rust_grad_cb(p):
        _, g_val = mzi_forward_and_vjp(float(np.asarray(p).item()), wavelength_m, p_pi_watts)
        return np.asarray(g_val, dtype=np.float64)

    @jax.custom_vjp
    def mzi_bar_transmission(power_w):
        return jax.pure_callback(
            _rust_fwd_cb, jax.ShapeDtypeStruct((), jnp.float64), power_w
        )

    def _fwd(power_w):
        out = mzi_bar_transmission(power_w)
        return out, power_w

    def _bwd(res, g):
        power_w = res
        d_dp = jax.pure_callback(
            _rust_grad_cb, jax.ShapeDtypeStruct((), jnp.float64), power_w
        )
        return (g * d_dp,)

    mzi_bar_transmission.defvjp(_fwd, _bwd)
    return mzi_bar_transmission


@dataclass
class ResearchV2Result:
    r6_uvm_ok: bool
    r6_scoreboard_passes: int
    r7_3dic_ok: bool
    r7_junction_temp_c: float
    r7_ssta_yield_pct: float
    r7_negf_ion_ioff: float
    all_passed: bool


def run_full_research_v2() -> ResearchV2Result:
    r6_ok = ctypes.c_int32()
    r6_sb = ctypes.c_size_t()
    r7_ok = ctypes.c_int32()
    r7_tj = ctypes.c_double()
    r7_yield = ctypes.c_double()
    r7_negf = ctypes.c_double()
    all_ok = ctypes.c_int32()

    rc = _LIB.photon_eda_run_research_v2(
        ctypes.byref(r6_ok),
        ctypes.byref(r6_sb),
        ctypes.byref(r7_ok),
        ctypes.byref(r7_tj),
        ctypes.byref(r7_yield),
        ctypes.byref(r7_negf),
        ctypes.byref(all_ok),
    )
    if rc != 0:
        raise RuntimeError(f"photon_eda_run_research_v2 failed with code {rc}")

    return ResearchV2Result(
        r6_uvm_ok=bool(r6_ok.value),
        r6_scoreboard_passes=r6_sb.value,
        r7_3dic_ok=bool(r7_ok.value),
        r7_junction_temp_c=r7_tj.value,
        r7_ssta_yield_pct=r7_yield.value,
        r7_negf_ion_ioff=r7_negf.value,
        all_passed=bool(all_ok.value),
    )


def mzi_dual_forward_and_vjp(
    p0_w: float,
    p1_w: float,
    wavelength_m: float = 1.55e-6,
    p_pi_watts: float = 0.020,
) -> tuple[float, float, float, float]:
    """Return `(bar_t, cross_t, grad_dp0, grad_dp1)` computed in Rust."""
    bar_t = ctypes.c_double()
    cross_t = ctypes.c_double()
    g0 = ctypes.c_double()
    g1 = ctypes.c_double()
    rc = _LIB.photon_eda_mzi_dual_vjp_step(
        ctypes.c_double(p0_w),
        ctypes.c_double(p1_w),
        ctypes.c_double(wavelength_m),
        ctypes.c_double(p_pi_watts),
        ctypes.byref(bar_t),
        ctypes.byref(cross_t),
        ctypes.byref(g0),
        ctypes.byref(g1),
    )
    if rc != 0:
        raise RuntimeError(f"photon_eda_mzi_dual_vjp_step failed with code {rc}")
    return float(bar_t.value), float(cross_t.value), float(g0.value), float(g1.value)


def make_jax_mzi_dual_fn(
    wavelength_m: float = 1.55e-6,
    p_pi_watts: float = 0.020,
):
    """Return a 2-parameter `@jax.custom_vjp` function accepting shape `(2,)` `[p0, p1]`."""
    import jax
    import jax.numpy as jnp
    import numpy as np

    jax.config.update("jax_enable_x64", True)

    def _fwd_cb(params):
        arr = np.asarray(params, dtype=np.float64)
        bar_t, _, _, _ = mzi_dual_forward_and_vjp(
            float(arr[0]), float(arr[1]), wavelength_m, p_pi_watts
        )
        return np.asarray(bar_t, dtype=np.float64)

    def _bwd_cb(params):
        arr = np.asarray(params, dtype=np.float64)
        _, _, g0, g1 = mzi_dual_forward_and_vjp(
            float(arr[0]), float(arr[1]), wavelength_m, p_pi_watts
        )
        return np.asarray([g0, g1], dtype=np.float64)

    @jax.custom_vjp
    def mzi_dual_bar(params):
        return jax.pure_callback(
            _fwd_cb, jax.ShapeDtypeStruct((), jnp.float64), params
        )

    def _fwd(params):
        return mzi_dual_bar(params), params

    def _bwd(res, g):
        grad_vec = jax.pure_callback(
            _bwd_cb, jax.ShapeDtypeStruct((2,), jnp.float64), res
        )
        return (g * grad_vec,)

    mzi_dual_bar.defvjp(_fwd, _bwd)
    return mzi_dual_bar


@dataclass
class FfiDpiResult:
    calibrated_bar_transmission: float
    x_detected: bool
    firewall_clean: bool
    passed: bool


def verify_ffi_dpi_boundary() -> FfiDpiResult:
    cal_bar = ctypes.c_double()
    x_det = ctypes.c_int32()
    fw_ok = ctypes.c_int32()
    passed = ctypes.c_int32()
    rc = _LIB.photon_eda_verify_ffi_dpi(
        ctypes.byref(cal_bar),
        ctypes.byref(x_det),
        ctypes.byref(fw_ok),
        ctypes.byref(passed),
    )
    if rc != 0:
        raise RuntimeError(f"photon_eda_verify_ffi_dpi failed with code {rc}")
    return FfiDpiResult(
        calibrated_bar_transmission=cal_bar.value,
        x_detected=bool(x_det.value),
        firewall_clean=bool(fw_ok.value),
        passed=bool(passed.value),
    )


@dataclass
class UltraBenchmarkResult:
    soa_parallel_and_mops: float
    soa_speedup_x: float
    pdes_speedup_x: float
    slotted_wheel_mevents_per_sec: float
    procedural_events_per_sec: float
    ucis_line_pct: float
    passed: bool


def run_ultra_benchmark() -> UltraBenchmarkResult:
    soa_mops = ctypes.c_double()
    soa_speed = ctypes.c_double()
    pdes_speed = ctypes.c_double()
    wheel_rate = ctypes.c_double()
    proc_rate = ctypes.c_double()
    line_pct = ctypes.c_double()
    passed = ctypes.c_int32()
    rc = _LIB.photon_eda_run_ultra_benchmark(
        ctypes.byref(soa_mops),
        ctypes.byref(soa_speed),
        ctypes.byref(pdes_speed),
        ctypes.byref(wheel_rate),
        ctypes.byref(proc_rate),
        ctypes.byref(line_pct),
        ctypes.byref(passed),
    )
    if rc != 0:
        raise RuntimeError(f"photon_eda_run_ultra_benchmark failed with code {rc}")
    return UltraBenchmarkResult(
        soa_parallel_and_mops=soa_mops.value,
        soa_speedup_x=soa_speed.value,
        pdes_speedup_x=pdes_speed.value,
        slotted_wheel_mevents_per_sec=wheel_rate.value,
        procedural_events_per_sec=proc_rate.value,
        ucis_line_pct=line_pct.value,
        passed=bool(passed.value),
    )
