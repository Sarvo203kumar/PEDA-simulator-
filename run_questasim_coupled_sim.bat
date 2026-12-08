@echo off
setlocal enabledelayedexpansion

echo ================================================================================
echo  Photon-EDA Unified Coupled Simulation (HDL + Photonic + KLayout Multiphysics)
echo ================================================================================

call "%~dp0scripts\detect_simulator.bat"
if %errorlevel% neq 0 exit /b %errorlevel%

echo [1/4] Compiling SystemVerilog Design (%VLOG_BIN%)...
if not exist "work" (
    "%VLIB_BIN%" work
)

"%VLOG_BIN%" -sv -work work fifo_controller.sv tb_fifo_controller.sv
if %errorlevel% neq 0 (
    echo [ERROR] vlog compilation failed.
    exit /b %errorlevel%
)

echo.
echo [2/4] Simulating Testbench (%VSIM_BIN%)...
"%VSIM_BIN%" -c -do "run -all; quit -f" work.tb_fifo_controller
if %errorlevel% neq 0 (
    echo [ERROR] vsim simulation failed.
    exit /b %errorlevel%
)

echo.
echo [3/4] Running Unified Photon-EDA Co-Simulation & Closed-Loop Verification...
if defined PHOTON_EDA_BIN (
    "%PHOTON_EDA_BIN%" verify examples\photonic_qpu_with_cmos_driver\photon_eda.toml
) else (
    cargo run -p unified_shell --bin photon_eda -- verify examples\photonic_qpu_with_cmos_driver\photon_eda.toml
)
if %errorlevel% neq 0 (
    echo [ERROR] Photon-EDA closed-loop verification failed.
    exit /b %errorlevel%
)

echo.
echo [4/4] Executing Coupled KLayout Multiphysics and Thermal Simulation...
cargo run -p layout_sim --example run_gds_simulation_pipeline

echo.
echo ================================================================================
echo  UNIFIED COUPLED SIMULATION COMPLETED SUCCESSFULLY!
echo ================================================================================
