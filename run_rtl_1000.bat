@echo off
cd /d "%~dp0"
python "%~dp0scripts\run_1000_rtl_tests.py" %*
