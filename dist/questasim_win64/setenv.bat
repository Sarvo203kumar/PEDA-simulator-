@echo off
rem ==============================================================================
rem QuestaSim-64 10.4e-rust Environment Configuration Script
rem ==============================================================================

set "QUESTA_HOME=%~dp0"
if "%QUESTA_HOME:~-1%"=="\" set "QUESTA_HOME=%QUESTA_HOME:~0,-1%"

set "MODEL_TECH=%QUESTA_HOME%\bin"
set "PATH=%MODEL_TECH%;%PATH%"
set "MODELSIM=%QUESTA_HOME%\modelsim.ini"

echo ==============================================================================
echo  QuestaSim-64 10.4e-rust Environment Initialized
echo ==============================================================================
echo  QUESTA_HOME : %QUESTA_HOME%
echo  MODEL_TECH  : %MODEL_TECH%
echo  MODELSIM    : %MODELSIM%
echo  Binaries    : vlog, vcom, vopt, vsim, vlib, vmap, vdir, vdel, vcover,
echo                wlf2vcd, vcd2wlf, verror, vish, sim_gui, questasim, xrun, xsim
echo  Headers     : %QUESTA_HOME%\include (svdpi.h, scemi.h, vpi_user.h)
echo  Libraries   : std, ieee, uvm-1.2
echo ==============================================================================
