@echo off
REM ==============================================================================
REM Script: detect_simulator.bat
REM Purpose: Auto-detects the Native Pure Rust EDA Toolchain (target\release or
REM          target\debug) first, falling back to Siemens QuestaSim if present.
REM Sets:    SIM_BIN, VLIB_BIN, VLOG_BIN, VCOM_BIN, VOPT_BIN, VSIM_BIN, VCOVER_BIN
REM ==============================================================================

set "REPO_ROOT=%~dp0.."
if exist "%REPO_ROOT%\target\release\vsim.exe" (
    set "SIM_BIN=%REPO_ROOT%\target\release"
    set "SIM_FLAVOR=RUST_RELEASE"
) else if exist "%REPO_ROOT%\target\debug\vsim.exe" (
    set "SIM_BIN=%REPO_ROOT%\target\debug"
    set "SIM_FLAVOR=RUST_DEBUG"
) else if exist "C:\questasim64_10.4e\win64\vsim.exe" (
    set "SIM_BIN=C:\questasim64_10.4e\win64"
    set "SIM_FLAVOR=QUESTASIM_10_4E"
) else (
    echo [ERROR] Neither Rust simulator binaries nor QuestaSim found.
    echo         Run 'cargo build --release -p sim_cli -p unified_shell' first.
    exit /b 1
)

set "VLIB_BIN=%SIM_BIN%\vlib.exe"
set "VLOG_BIN=%SIM_BIN%\vlog.exe"
set "VCOM_BIN=%SIM_BIN%\vcom.exe"
set "VOPT_BIN=%SIM_BIN%\vopt.exe"
set "VSIM_BIN=%SIM_BIN%\vsim.exe"
set "VCOVER_BIN=%SIM_BIN%\vcover.exe"

if exist "%REPO_ROOT%\target\release\photon_eda.exe" (
    set "PHOTON_EDA_BIN=%REPO_ROOT%\target\release\photon_eda.exe"
) else if exist "%REPO_ROOT%\target\debug\photon_eda.exe" (
    set "PHOTON_EDA_BIN=%REPO_ROOT%\target\debug\photon_eda.exe"
) else (
    set "PHOTON_EDA_BIN="
)

echo [detect_simulator] Using %SIM_FLAVOR% at %SIM_BIN%
exit /b 0
