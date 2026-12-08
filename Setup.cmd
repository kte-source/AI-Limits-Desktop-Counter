@echo off
rem AI Limits Desktop Counter - first setup. Double-click to run.
rem Installs what is missing (Node.js, Rust, C++ build tools), downloads the
rem dependencies and builds the app. Afterwards start it with Start.cmd.
rem Everything shown here is also written to setup.log next to this file.
chcp 65001 >nul
setlocal
title AI Limits Desktop Counter - setup
cd /d "%~dp0"
set "LOG=%~dp0setup.log"
set "BUILD_LOG=%~dp0build.log"

echo AI Limits Desktop Counter - setup
echo Folder: %CD%
echo Log: %LOG%
echo.
echo Setup started %DATE% %TIME%> "%LOG%"

rem Rust installed in an earlier run may not be on PATH of this window yet.
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

where winget >nul 2>nul
set "HAVE_WINGET=%errorlevel%"
if "%HAVE_WINGET%"=="0" (echo [ok] winget) else (echo [--] winget not found, missing tools must be installed by hand)

where node >nul 2>nul
if errorlevel 1 goto :need_node
echo [ok] Node.js
goto :check_rust
:need_node
echo [missing] Node.js is required to build the widget.
call :offer OpenJS.NodeJS.LTS "Node.js LTS"
exit /b 1

:check_rust
where cargo >nul 2>nul
if errorlevel 1 goto :need_rust
echo [ok] Rust
goto :check_msvc
:need_rust
echo [missing] Rust is required to build the widget.
call :offer Rustlang.Rustup "Rust (rustup)"
exit /b 1

:check_msvc
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "HAVE_MSVC="
if not exist "%VSWHERE%" goto :msvc_checked
for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "HAVE_MSVC=%%i"
:msvc_checked
if defined HAVE_MSVC goto :msvc_ok
echo [missing] The Microsoft C++ build tools are required to build the widget.
if not "%HAVE_WINGET%"=="0" goto :msvc_manual
choice /c YN /m "Install the C++ build tools with winget - a few GB, takes a while"
if errorlevel 2 exit /b 1
winget install -e --id Microsoft.VisualStudio.2022.BuildTools --accept-source-agreements --accept-package-agreements --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
echo.
echo Done. Close this window and run this file again.
pause
exit /b 0
:msvc_manual
echo Install "Build Tools for Visual Studio" with the "Desktop development with C++"
echo workload, then run this file again.
pause
exit /b 1
:msvc_ok
echo [ok] C++ build tools

echo.
echo Step 1/2: downloading dependencies. This takes a minute or two.
call npm ci --no-fund --no-audit >> "%LOG%" 2>&1
if errorlevel 1 goto :failed
echo Done.

echo.
echo Step 2/2: building the widget. The first build takes 5-15 minutes, later ones
echo about a minute. Progress is shown below and written to build.log.
echo Build output: %BUILD_LOG%>> "%LOG%"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& { npm.cmd run tauri -- build --no-bundle 2>&1 | ForEach-Object { \"$_\" } | Tee-Object -FilePath $env:BUILD_LOG; exit $LASTEXITCODE }"
if errorlevel 1 goto :build_failed

echo.
echo Setup finished. Start the widget with Start.cmd.
pause
exit /b 0

:build_failed
set "LOG=%BUILD_LOG%"
:failed
echo.
echo Setup failed. The last lines of the log:
echo ------------------------------------------------------------
powershell -NoProfile -Command "Get-Content -Tail 25 -LiteralPath '%LOG%'"
echo ------------------------------------------------------------
echo Full log: %LOG%
pause
exit /b 1

:offer
rem %1 = winget id, %2 = display name. Installs, then asks to run this file again.
if not "%HAVE_WINGET%"=="0" goto :offer_manual
choice /c YN /m "Install %~2 with winget"
if errorlevel 2 goto :offer_end
winget install -e --id %1 --accept-source-agreements --accept-package-agreements
echo.
echo Done. Close this window and run this file again.
goto :offer_end
:offer_manual
echo winget was not found. Install %~2 manually, then run this file again.
:offer_end
pause
exit /b 1
