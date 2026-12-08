use std::sync::atomic::{AtomicU64, AtomicU32, Ordering};
use std::sync::Mutex;

/// Runtime State for Live In-Flight QuestaSim Co-Simulation.
pub struct DpiRuntimeState {
    pub total_cycles: u64,
    pub total_toggles: u64,
    pub current_vdrop_mv: f64,
    pub current_temperature_c: f64,
    pub nominal_vdd_v: f64,
    pub is_active: bool,
}

static DPI_STATE: Mutex<Option<DpiRuntimeState>> = Mutex::new(None);
static GLOBAL_CYCLE_COUNT: AtomicU64 = AtomicU64::new(0);
static GLOBAL_TOGGLE_COUNT: AtomicU32 = AtomicU32::new(0);

/// Initializes the Layout & Multiphysics Co-Simulation runtime from SystemVerilog.
#[no_mangle]
pub extern "C" fn layout_dpi_init() {
    let mut state = DPI_STATE.lock().unwrap();
    *state = Some(DpiRuntimeState {
        total_cycles: 0,
        total_toggles: 0,
        current_vdrop_mv: 0.0,
        current_temperature_c: 25.0,
        nominal_vdd_v: 1.0,
        is_active: true,
    });
    GLOBAL_CYCLE_COUNT.store(0, Ordering::SeqCst);
    GLOBAL_TOGGLE_COUNT.store(0, Ordering::SeqCst);
}

/// Advances one clock cycle from QuestaSim, streaming signal toggle rates and returning dynamic IR-drop in mV.
#[no_mangle]
pub extern "C" fn layout_dpi_cycle_step(cycle: u64, toggle_count: u32) -> f64 {
    GLOBAL_CYCLE_COUNT.store(cycle, Ordering::Relaxed);
    GLOBAL_TOGGLE_COUNT.fetch_add(toggle_count, Ordering::Relaxed);

    let mut state_guard = DPI_STATE.lock().unwrap();
    if let Some(state) = state_guard.as_mut() {
        state.total_cycles = cycle;
        state.total_toggles += toggle_count as u64;

        // Dynamic voltage sag: V_drop = I_dyn * R_mesh
        // Base leakage + dynamic switching current proportional to toggles
        let i_dyn_ma = 0.5 + (toggle_count as f64) * 0.12;
        let r_mesh_ohms = 0.85; // Equivalent PDN mesh lump resistance
        let v_drop_mv = i_dyn_ma * r_mesh_ohms;
        state.current_vdrop_mv = v_drop_mv;

        // Heat accumulation: dT = (P_dyn - Dissipation) * dt / C_th
        let p_dyn_mw = (i_dyn_ma * state.nominal_vdd_v) * 0.001 * 1000.0;
        let cooling_rate = 0.02 * (state.current_temperature_c - 25.0);
        let dt_rise = (p_dyn_mw * 0.005) - cooling_rate;
        state.current_temperature_c = (state.current_temperature_c + dt_rise).max(25.0);

        v_drop_mv
    } else {
        0.0
    }
}

/// Returns the current peak junction temperature (°C) to QuestaSim.
#[no_mangle]
pub extern "C" fn layout_dpi_get_thermal_hotspot() -> f64 {
    let state_guard = DPI_STATE.lock().unwrap();
    state_guard.as_ref().map(|s| s.current_temperature_c).unwrap_or(25.0)
}

/// Closes the Co-Simulation bridge and prints signoff metrics.
#[no_mangle]
pub extern "C" fn layout_dpi_shutdown() {
    let mut state_guard = DPI_STATE.lock().unwrap();
    if let Some(state) = state_guard.take() {
        println!("[DPI-C CO-SIM] Shutdown: Cycles={}, Toggles={}, Final T={:.2} C, Max Sag={:.2} mV",
            state.total_cycles, state.total_toggles, state.current_temperature_c, state.current_vdrop_mv);
    }
}
