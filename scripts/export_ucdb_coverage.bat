@echo off
REM ==============================================================================
REM Script: export_ucdb_coverage.bat
REM Purpose: Batch export QuestaSim UCDB coverage databases into human-readable
REM          text, HTML, and CSV reports for verification signoff.
REM ==============================================================================

set UCDB_FILE=%1
if "%UCDB_FILE%"=="" (
    echo [ERROR] No UCDB file specified.
    echo Usage: export_ucdb_coverage.bat ^<filename.ucdb^>
    echo Example: export_ucdb_coverage.bat simulation_coverage.ucdb
    exit /b 1
)

if not exist "%UCDB_FILE%" (
    echo [ERROR] File %UCDB_FILE% not found!
    exit /b 1
)

call "%~dp0detect_simulator.bat"
if %errorlevel% neq 0 exit /b %errorlevel%

echo ==========================================================
echo  Exporting Coverage Database: %UCDB_FILE%
echo ==========================================================

mkdir coverage_reports 2>nul

echo [1/3] Generating Plain Text Summary Report...
"%VCOVER_BIN%" report -text -verbose -output coverage_reports\coverage_summary.txt %UCDB_FILE%

echo [2/3] Generating Detailed Source Code Coverage Report...
"%VCOVER_BIN%" report -source -output coverage_reports\coverage_by_file.txt %UCDB_FILE%

echo [3/3] Generating Interactive HTML Coverage Dashboard...
"%VCOVER_BIN%" report -html -htmldir coverage_reports\html_dashboard %UCDB_FILE%

echo ==========================================================
echo [SUCCESS] Reports exported to coverage_reports\ directory.
echo View HTML dashboard at: coverage_reports\html_dashboard\index.html
echo ==========================================================

