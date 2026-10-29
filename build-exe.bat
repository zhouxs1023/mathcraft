@echo off
REM Builds the standalone mathcraft-calc.exe (Maple-style calculator).
REM Usage:  build-exe.bat        ->  dist\mathcraft-calc.exe
REM Requires: https://rustup.rs  (cargo + rustc on PATH)

setlocal
cd /d "%~dp0"

echo [1/3] Building release binary (this takes a few minutes the first time)...
cargo build --release --bin mathcraft-calc
if errorlevel 1 (
    echo.
    echo BUILD FAILED - check that Rust is installed:  rustup --version
    pause
    exit /b 1
)

echo [2/3] Copying to dist\ ...
if not exist "dist" mkdir "dist"
copy /y "target\release\mathcraft-calc.exe" "dist\mathcraft-calc.exe" >nul

echo [3/3] Smoke test...
dist\mathcraft-calc.exe "2+3*4" >nul || (echo Smoke test failed & pause & exit /b 1)

echo.
echo Done.  dist\mathcraft-calc.exe is ready - double-click it or run it from a terminal.
pause