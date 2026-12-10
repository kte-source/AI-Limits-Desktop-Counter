@echo off
rem AI Limits Desktop Counter - updates this folder to the newest main build (stable). Double-click to run.
rem Fetches main from GitHub and downloads its released Windows build into bin\ (no build
rem tools), then restarts the widget if it was running. Without Node.js or git it only
rem downloads the release.
rem Your changes to tracked files are kept with git stash. Log: update.log, build output: build.log.
chcp 65001 >nul
setlocal
title AI Limits Desktop Counter - update
cd /d "%~dp0"
rem Rust installed by Setup.cmd may not be on PATH of this window yet.
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where node >nul 2>nul || goto :release_only
where git >nul 2>nul || goto :release_only
rem Keep the next line on one line with its exit: the update may rewrite this file while it runs.
node "%~dp0scripts\update.mjs" main & exit /b
:release_only
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\get-release.ps1" & pause & exit /b
