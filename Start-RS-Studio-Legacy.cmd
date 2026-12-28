@echo off
setlocal
cd /d "%~dp0"
if not exist "%~dp0rinphetamin-launcher.exe" (
    echo [R&S Studio Legacy] Missing rinphetamin-launcher.exe in "%~dp0".
    echo Please extract the full ZIP archive into a normal folder before running.
    pause
    exit /b 1
)
start "" "%~dp0rinphetamin-launcher.exe"
exit /b 0
