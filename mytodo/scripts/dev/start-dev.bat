@echo off
setlocal enabledelayedexpansion
title MyTodo - Dev Server
color 0A

echo.
echo  MyTodo - Dev Server
echo  ========================================
echo.

cd /d "%~dp0\..\.."

REM ---- [1/3] Environment check ----
echo [1/3] Checking environment...
where cargo >nul 2>&1
if errorlevel 1 goto :no_cargo
for /f "tokens=2" %%v in ('rustc --version') do set "RUSTC_VER=%%v"
echo   [OK] rustc !RUSTC_VER!

REM ---- [2/3] cargo check ----
echo.
echo [2/3] cargo check (fast compile verification)...
cargo check --message-format=short
if errorlevel 1 goto :check_failed

REM ---- [3/3] cargo run ----
echo.
echo [3/3] cargo run (RUST_LOG=mytodo=debug)...
echo   - Stop with Ctrl+C or close the window
echo   - DB path: %APPDATA%\mytodo\MyTodo\data\mytodo.db
echo.

set "RUST_LOG=mytodo=debug"
cargo run
goto :eof

:no_cargo
echo   [FAIL] Rust toolchain not found. Install from https://rustup.rs
exit /b 1

:check_failed
echo   [FAIL] Compile error - see messages above.
exit /b 1
