@echo off
chcp 65001 >nul
title Batriq - check and build
cd /d "%~dp0"
set PYTHONUTF8=1
python scripts\finish.py %*
echo.
echo ==== Done. The result is in result.txt ====
pause
