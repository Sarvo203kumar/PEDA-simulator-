// =============================================================================
// IEEE 1800-2023 SystemVerilog DPI-C Package for Live Multiphysics Co-Simulation
// Connects commercial Siemens QuestaSim directly to native Rust layout_sim engine
// =============================================================================

package layout_dpi_pkg;

    import "DPI-C" function void layout_dpi_init();
    import "DPI-C" function real layout_dpi_cycle_step(longint unsigned cycle, int unsigned toggle_count);
    import "DPI-C" function real layout_dpi_get_thermal_hotspot();
    import "DPI-C" function void layout_dpi_shutdown();

endpackage : layout_dpi_pkg
