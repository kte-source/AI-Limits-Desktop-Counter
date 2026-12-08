@echo off
rem AI Limits Desktop Counter - starts the widget. Double-click to run.
rem If it was not built yet, run Setup.cmd first.
chcp 65001 >nul
setlocal
cd /d "%~dp0"

set "EXE=%~dp0target\release\ai-limits-desktop-counter.exe"
if not exist "%EXE%" (
  echo The widget is not built yet. Running setup first.
  echo.
  call "%~dp0Setup.cmd"
  if not exist "%EXE%" exit /b 1
)

start "" "%EXE%"
