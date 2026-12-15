@echo off
REM LIBERTY STREET IV - game launcher (Windows)
cd /d "%~dp0"

IF NOT EXIST "web\pkg\liberty_bg.wasm" (
  ECHO web\pkg is missing - running build.sh is required first.
  ECHO Install Rust from https://rustup.rs, then run: bash build.sh web
  pause
  exit /b 1
)

ECHO ==================================================
ECHO   LIBERTY STREET IV - Rust + WebGL2
ECHO   Open: http://localhost:8123/
ECHO   Ctrl+C to stop
ECHO ==================================================
python -m http.server 8123
pause
