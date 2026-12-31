@echo off
rem AI Limits Desktop Counter - first setup. Double-click to run.
rem On main (or a folder unpacked from a ZIP of main) it downloads the released Windows
rem build from GitHub into bin\: no build tools needed. On any other branch (dev, a task
rem branch) it installs what is missing (Node.js, Rust, C++ build tools) and builds the app
rem from source; "Setup.cmd build" does that on main too. Afterwards start it with Start.cmd.
rem "Setup.cmd tools" only checks and offers to install the build tools.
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

rem Which way: download the release (main) or build from source (any other branch).
set "MODE=release"
set "BRANCH="
if /i "%~1"=="tools" goto :mode_tools
if /i "%~1"=="build" goto :mode_source
if not exist "%~dp0.git" goto :mode_known
where git >nul 2>nul
if errorlevel 1 goto :mode_known
for /f "delims=" %%b in ('git branch --show-current 2^>nul') do set "BRANCH=%%b"
if not defined BRANCH goto :mode_known
if /i "%BRANCH%"=="main" goto :mode_known
:mode_source
set "MODE=source"
goto :mode_known
:mode_tools
set "MODE=tools"
:mode_known
echo Mode: %MODE% %BRANCH%>> "%LOG%"
if "%MODE%"=="release" goto :release
if "%MODE%"=="tools" echo Checking the tools needed to build a branch on this PC.
if "%MODE%"=="source" echo This folder runs the branch %BRANCH%: the widget is built from source.
echo.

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
if errorlevel 2 goto :declined
winget install -e --id Microsoft.VisualStudio.2022.BuildTools --accept-source-agreements --accept-package-agreements --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
echo.
echo Done. Close this window and run this file (or the update) again.
pause
exit /b 0
:declined
echo Nothing installed. For the released build, run Update-Stable.cmd.
pause
exit /b 1
:msvc_manual
echo Install "Build Tools for Visual Studio" with the "Desktop development with C++"
echo workload, then run this file again.
pause
exit /b 1
:msvc_ok
echo [ok] C++ build tools
if not "%MODE%"=="tools" goto :install
echo.
echo All build tools are installed. You can test dev and task branches now.
pause
exit /b 0
:install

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

rem Start.cmd and the in-app Update button use bin\; a release marker there would be stale.
if not exist "%~dp0bin" mkdir "%~dp0bin"
copy /y "%~dp0target\release\ai-limits-desktop-counter.exe" "%~dp0bin\ai-limits-desktop-counter.exe" >nul
if errorlevel 1 goto :copy_failed
if exist "%~dp0bin\release.txt" del "%~dp0bin\release.txt"
rem The update menu reads built.txt to say which build is installed.
if exist "%~dp0bin\built.txt" del "%~dp0bin\built.txt"
set "BRANCH="
set "COMMIT="
if not exist "%~dp0.git" goto :built_known
for /f "delims=" %%b in ('git branch --show-current 2^>nul') do set "BRANCH=%%b"
for /f "delims=" %%c in ('git rev-parse HEAD 2^>nul') do set "COMMIT=%%c"
if defined BRANCH if defined COMMIT >"%~dp0bin\built.txt" echo %BRANCH% %COMMIT%
:built_known

echo.
echo Setup finished. Start the widget with Start.cmd.
pause
exit /b 0

:copy_failed
echo [!] The build was NOT installed: it could not be copied to bin\, so the old widget
echo is still there. Close the widget and run this file again.
pause
exit /b 1

:release
echo This folder runs the released build (main): downloading it from GitHub.
echo No Node.js, Rust or C++ build tools are needed. To build from source instead,
echo run "Setup.cmd build" from a command prompt.
echo.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\get-release.ps1"
if errorlevel 1 goto :release_failed
echo.
echo Setup finished. Start the widget with Start.cmd.
pause
exit /b 0

:release_failed
echo.
echo Setup failed. Details: %~dp0update.log
pause
exit /b 1

:build_failed
set "LOG=%BUILD_LOG%"
:failed
echo.
if exist "%~dp0bin\ai-limits-desktop-counter.exe" echo The new version was NOT installed: bin\ still holds the old widget.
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
echo Done. Close this window and run this file (or the update) again.
goto :offer_end
:offer_manual
echo winget was not found. Install %~2 manually, then run this file again.
:offer_end
pause
exit /b 1
