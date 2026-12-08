@echo off
setlocal enabledelayedexpansion
REM ==============================================================================
REM Script: run_gate_level_sim.bat
REM Purpose: Automated Gate-Level Simulation (GLS) with SDF timing back-annotation
REM          using native Rust HDL tools / QuestaSim, or Icarus Verilog fallback.
REM ==============================================================================

set "PDK_MODEL=%~1"
set "GATE_NETLIST=%~2"
set "SDF_FILE=%~3"

if "%SDF_FILE%"=="" (
    echo [ERROR] Missing arguments.
    echo Usage: run_gate_level_sim.bat ^<pdk_cell_models.v^> ^<gate_netlist.v^> ^<layout.sdf^>
    echo Example: run_gate_level_sim.bat sky130_fd_sc_hd.v chip_top_pnr.v chip_layout.sdf
    exit /b 1
)

echo ==========================================================
echo  Pre-Silicon Gate-Level Simulation (GLS)
echo  PDK Cells:     %PDK_MODEL%
echo  Gate Netlist:  %GATE_NETLIST%
echo  SDF Timing:    %SDF_FILE%
echo ==========================================================

mkdir gls_results 2>nul

call "%~dp0detect_simulator.bat" >nul 2>&1
if %ERRORLEVEL% equ 0 (
    echo [1/2] Compiling Netlist, Models, and Testbench with %SIM_FLAVOR% ^(%VLOG_BIN%^)...
    if not exist "work" (
        "%VLIB_BIN%" work
    )
    "%VLOG_BIN%" -sv -work work +define+USE_SDF "%PDK_MODEL%" "%GATE_NETLIST%" templates\testbench_vector_dumper.sv
    if %ERRORLEVEL% neq 0 (
        echo [ERROR] Compilation failed. Check syntax and cell library models.
        exit /b 1
    )

    echo [2/2] Executing Timing-Annotated Simulation ^(%VSIM_BIN%^)...
    "%VSIM_BIN%" -c -sdftyp top="%SDF_FILE%" -do "run -all; quit -f" work.testbench_vector_dumper
    if %ERRORLEVEL% neq 0 (
        echo [ERROR] Gate-Level Simulation failed.
        exit /b 1
    )
) else (
    where iverilog >nul 2>&1
    if %ERRORLEVEL% neq 0 (
        echo [ERROR] Neither Rust/QuestaSim nor Icarus Verilog ^(iverilog^) found in PATH.
        exit /b 1
    )
    echo [1/2] Compiling Netlist, Models, and Testbench with Icarus Verilog...
    iverilog -g2012 -Ttyp -o gls_results\gls_sim.vvp ^
        -D USE_SDF ^
        "%PDK_MODEL%" ^
        "%GATE_NETLIST%" ^
        templates\testbench_vector_dumper.sv

    if %ERRORLEVEL% neq 0 (
        echo [ERROR] Compilation failed. Check syntax and cell library models.
        exit /b 1
    )

    echo [2/2] Executing Timing-Annotated Simulation...
    vvp gls_results\gls_sim.vvp
    if %ERRORLEVEL% neq 0 (
        echo [ERROR] Gate-Level Simulation failed.
        exit /b 1
    )
)

echo ==========================================================
echo [SUCCESS] Gate-Level Simulation completed.
echo Check logs and VCD traces for any $setuphold timing violations.
echo ==========================================================

