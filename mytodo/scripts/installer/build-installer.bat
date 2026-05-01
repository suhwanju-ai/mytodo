@echo off
setlocal enabledelayedexpansion
title MyTodo - Windows Installer
color 0A

echo.
echo  ==========================================
echo   MyTodo Windows Installer (.msi)
echo  ==========================================
echo.

cd /d "%~dp0\..\.."

REM ---- [1/4] Prerequisites ----
echo [1/4] Checking prerequisites...
where rustc >nul 2>&1
if errorlevel 1 goto :no_rust
echo   [OK] Rust toolchain

REM cargo-wix : Rust subcommand. Auto-install if missing (no admin needed).
where cargo-wix >nul 2>&1
if errorlevel 1 (
    echo   cargo-wix not found - installing via 'cargo install cargo-wix --locked'...
    cargo install cargo-wix --locked
    if errorlevel 1 goto :wix_install_failed
)
echo   [OK] cargo-wix

REM WiX Toolset v3.x : system package (candle.exe / light.exe). admin install required.
where candle >nul 2>&1
if errorlevel 1 (
    REM Check default install location too in case PATH is stale.
    if exist "C:\Program Files (x86)\WiX Toolset v3.14\bin\candle.exe" (
        set "PATH=C:\Program Files (x86)\WiX Toolset v3.14\bin;!PATH!"
        echo   [OK] WiX Toolset v3.14 found at default location
    ) else (
        goto :no_wix_toolset
    )
) else (
    echo   [OK] WiX Toolset
)

REM ---- [2/4] Release build ----
echo.
echo [2/4] cargo build --release (LTO + strip)...
cargo build --release
if errorlevel 1 goto :build_failed

REM ---- [2.5] Pre-check binary size ----
for %%I in ("target\release\mytodo.exe") do set "EXE_SIZE=%%~zI"
if %EXE_SIZE% GTR 26214400 echo   [WARN] .exe exceeds 25 MiB budget; installer will be larger.

REM ---- [3/4] cargo wix ----
echo.
echo [3/4] cargo wix (MSI packaging, ko-kr culture for Korean strings)...
cargo wix --no-build --nocapture --culture ko-kr
if errorlevel 1 goto :wix_failed

REM ---- [4/4] Result ----
echo.
echo [4/4] Artifact
set "MSI="
for %%I in ("target\wix\*.msi") do (
    set "MSI=%%~fI"
    set "MSI_SIZE=%%~zI"
)
if not defined MSI goto :no_msi

set /a MSI_MB10=!MSI_SIZE! / 104857
set /a MSI_MB=!MSI_MB10! / 10
set /a MSI_DEC=!MSI_MB10! %% 10
echo   [OK] MSI: !MSI!
echo   Size: !MSI_MB!.!MSI_DEC! MB (!MSI_SIZE! bytes)

if !MSI_SIZE! GTR 31457280 goto :over_budget
echo   [OK] Installer size budget OK.
goto :eof

:over_budget
echo   [WARN] Installer exceeds 30 MiB budget per PRD section 4.
goto :eof

:no_rust
echo   [FAIL] Rust not found. Install from https://rustup.rs
exit /b 1

:wix_install_failed
echo   [FAIL] cargo install cargo-wix failed.
echo          Try manually: cargo install cargo-wix --locked
exit /b 1

:no_wix_toolset
echo.
echo   [FAIL] WiX Toolset v3.x not found (need candle.exe + light.exe).
echo.
echo   Install option 1 (winget, recommended):
echo     1. Open an Administrator PowerShell or cmd.
echo     2. winget install --id WiXToolset.WiXToolset --accept-package-agreements --accept-source-agreements
echo        (also installs .NET Framework 3.5 if missing)
echo.
echo   Install option 2 (manual):
echo     Download wix314.exe from https://github.com/wixtoolset/wix3/releases
echo     and run the installer (admin required).
echo.
echo   After install, open a NEW terminal (PATH refresh) and re-run this script.
exit /b 1

:build_failed
echo   [FAIL] release build failed.
exit /b 1

:wix_failed
echo   [FAIL] MSI packaging failed. Check wix\main.wxs and metadata GUIDs.
exit /b 1

:no_msi
echo   [FAIL] MSI artifact not found in target\wix\
exit /b 1
