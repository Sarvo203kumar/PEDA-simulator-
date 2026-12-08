@echo off
cd /d "%~dp0"
title Photon-EDA 3D Unified Workbench
echo ====================================================================
echo   Unified Desktop Workbench routed to Photon-EDA 3D (HDL + CAD + QPU)
echo ====================================================================

if exist "%~dp0target\release\photon_eda_3d.exe" (
    start "" "%~dp0target\release\photon_eda_3d.exe" "%~dp0examples\photonic_qpu_with_cmos_driver\photon_eda.toml" %*
) else (
    start "" "%~dp0target\debug\photon_eda_3d.exe" "%~dp0examples\photonic_qpu_with_cmos_driver\photon_eda.toml" %*
)
exit
