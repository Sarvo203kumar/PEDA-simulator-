@echo off
cd /d "%~dp0"
title Photon-EDA 3D Unified Workbench
echo ====================================================================
echo   Photon-EDA 3D Unified Workbench (HDL + Photonic + Quantum + 2D/3D CAD)
echo ====================================================================

if exist "%~dp0target\release\photon_eda_3d.exe" (
    start "" "%~dp0target\release\photon_eda_3d.exe" "%~dp0examples\photonic_qpu_with_cmos_driver\photon_eda.toml" %*
) else (
    start "" "%~dp0target\debug\photon_eda_3d.exe" "%~dp0examples\photonic_qpu_with_cmos_driver\photon_eda.toml" %*
)
exit
