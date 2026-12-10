@echo off
rem AI Limits Desktop Counter - starts the widget. Double-click to run.
rem Runs bin\ai-limits-desktop-counter.exe (downloaded release, or the last build copied
rem there); older folders may only have target\release. Runs Setup.cmd first if neither exists.
chcp 65001 >nul
setlocal
cd /d "%~dp0"

set "EXE=%~dp0bin\ai-limits-desktop-counter.exe"
if exist "%EXE%" goto :run
set "EXE=%~dp0target\release\ai-limits-desktop-counter.exe"
if exist "%EXE%" goto :run
echo The widget is not installed yet. Running setup first.
echo.
call "%~dp0Setup.cmd"
set "EXE=%~dp0bin\ai-limits-desktop-counter.exe"
if not exist "%EXE%" exit /b 1

:run
start "" "%EXE%"
