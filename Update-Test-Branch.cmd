@echo off
rem AI Limits Desktop Counter - lists GitHub branches and switches this folder to the one you pick. Double-click to run.
rem Fetches the branch from GitHub, rebuilds the widget and restarts it if it was running.
rem Your changes to tracked files are kept with git stash. Log: update.log, build output: build.log.
chcp 65001 >nul
setlocal
title AI Limits Desktop Counter - update
cd /d "%~dp0"
rem Rust installed by Setup.cmd may not be on PATH of this window yet.
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where node >nul 2>nul || goto :need_node
rem Keep the next line on one line with its exit: the update may rewrite this file while it runs.
node "%~dp0scripts\update.mjs" --choose --setup-offer & (if errorlevel 10 if not errorlevel 11 call "%~dp0Setup.cmd" tools) & exit /b
:need_node
echo This needs Node.js, Rust and the C++ build tools: the widget is built on this PC.
echo For the released build, which needs none of them, run Update-Stable.cmd.
echo.
call "%~dp0Setup.cmd" tools
exit /b 1
