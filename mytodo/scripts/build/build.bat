@echo off
setlocal enabledelayedexpansion
title MyTodo - Release Build
color 0A

echo.
echo  MyTodo - Release Build
echo  ========================================
echo.

cd /d "%~dp0\..\.."

REM ---- [1/4] Environment check ----
echo [1/4] Checking environment...
where cargo >nul 2>&1
if errorlevel 1 goto :no_cargo
for /f "tokens=2" %%v in ('rustc --version') do set "RUSTC_VER=%%v"
echo   [OK] rustc !RUSTC_VER!

REM ---- [2/4] Pre-flight (clippy + test) ----
echo.
echo [2/4] Pre-flight checks (clippy + test)...
cargo clippy --all-targets -- -D warnings >nul 2>&1
if errorlevel 1 goto :clippy_failed
echo   [OK] clippy passed

cargo test --all-targets --quiet >nul 2>&1
if errorlevel 1 goto :tests_failed
echo   [OK] tests passed

REM ---- [3/4] Release build ----
echo.
echo [3/4] cargo build --release (LTO + strip, ~1-2 min)...
cargo build --release
if errorlevel 1 goto :build_failed

REM ---- [4/4] Result report ----
echo.
echo [4/4] Result
set "BIN=target\release\mytodo.exe"
if not exist "%BIN%" goto :no_artifact

for %%I in ("%BIN%") do set "SIZE_BYTES=%%~zI"
set /a SIZE_MB10=%SIZE_BYTES% / 104857
set /a SIZE_MB=%SIZE_MB10% / 10
set /a SIZE_DEC=%SIZE_MB10% %% 10
echo   [OK] Build success
echo   File:  %BIN%
echo   Size:  %SIZE_MB%.%SIZE_DEC% MB (%SIZE_BYTES% bytes)

REM PRD section 4 size budget: 25 MiB = 26214400 bytes
if %SIZE_BYTES% GTR 26214400 goto :over_budget
set /a BUDGET_PCT=%SIZE_BYTES% * 100 / 26214400
echo   [OK] Size budget: !BUDGET_PCT!%% / 25 MiB
goto :eof

:no_cargo
echo   [FAIL] Rust toolchain not found. Install from https://rustup.rs
exit /b 1

:clippy_failed
echo   [FAIL] clippy warnings present. Run 'cargo clippy --all-targets' for details.
exit /b 1

:tests_failed
echo   [FAIL] tests failed. Run 'cargo test' for details.
exit /b 1

:build_failed
echo   [FAIL] release build failed.
exit /b 1

:no_artifact
echo   [FAIL] artifact missing: %BIN%
exit /b 1

:over_budget
echo   [WARN] Size exceeds 25 MiB budget (PRD section 4).
exit /b 0
