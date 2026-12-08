@echo off
rem AI Limits Desktop Counter - first setup. Double-click to run.
rem Installs what is missing (Node.js, Rust, C++ build tools), downloads the
rem dependencies and builds the app. Afterwards start it with Start.cmd.
chcp 65001 >nul
setlocal
title AI Limits Desktop Counter - setup
cd /d "%~dp0"

rem Rust installed in an earlier run may not be on PATH of this window yet.
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

where winget >nul 2>nul
set "HAVE_WINGET=%errorlevel%"

where node >nul 2>nul
if errorlevel 1 (
  echo Node.js is required to build the widget.
  call :offer OpenJS.NodeJS.LTS "Node.js LTS"
  if errorlevel 1 exit /b 1
)

where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust is required to build the widget.
  call :offer Rustlang.Rustup "Rust (rustup)"
  if errorlevel 1 exit /b 1
)

set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "HAVE_MSVC="
if exist "%VSWHERE%" (
  for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "HAVE_MSVC=%%i"
)
if not defined HAVE_MSVC (
  echo The Microsoft C++ build tools are required to build the widget.
  if not "%HAVE_WINGET%"=="0" (
    echo winget was not found. Install "Build Tools for Visual Studio" with the
    echo "Desktop development with C++" workload, then run this file again.
    pause
    exit /b 1
  )
  choice /c YN /m "Install the C++ build tools with winget (a few GB, takes a while)"
  if errorlevel 2 exit /b 1
  winget install -e --id Microsoft.VisualStudio.2022.BuildTools --accept-source-agreements --accept-package-agreements --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
  echo.
  echo Done. Close this window and run this file again.
  pause
  exit /b 0
)

echo.
echo Step 1/2: downloading dependencies. This takes a minute or two.
call npm ci --no-fund --no-audit
if errorlevel 1 goto :failed

echo.
echo Step 2/2: building the widget. The first build takes several minutes.
call npm run tauri -- build --no-bundle
if errorlevel 1 goto :failed

echo.
echo Setup finished. Start the widget with Start.cmd.
pause
exit /b 0

:failed
echo.
echo Setup failed. The error is shown above.
pause
exit /b 1

:offer
rem %1 = winget id, %2 = display name. Installs, then asks for a restart of this file.
if not "%HAVE_WINGET%"=="0" (
  echo winget was not found. Install %~2 manually, then run this file again.
  pause
  exit /b 1
)
choice /c YN /m "Install %~2 with winget"
if errorlevel 2 exit /b 1
winget install -e --id %1 --accept-source-agreements --accept-package-agreements
echo.
echo Done. Close this window and run this file again.
pause
exit /b 1
