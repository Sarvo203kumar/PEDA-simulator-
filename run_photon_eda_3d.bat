@echo off
cd /d "%~dp0"
title Photon-EDA 3D Unified Workbench
echo ====================================================================
echo   Starting Photon-EDA 3D (Bevy PBR + UltraSim + Photonic + PDK)
echo ====================================================================

if exist "%~dp0target\release\photon_eda_3d.exe" (
    echo Launching Release build: target\release\photon_eda_3d.exe
    start "" "%~dp0target\release\photon_eda_3d.exe" %*
) else (
    echo Launching Debug build: target\debug\photon_eda_3d.exe
    start "" "%~dp0target\debug\photon_eda_3d.exe" %*
)
exit
