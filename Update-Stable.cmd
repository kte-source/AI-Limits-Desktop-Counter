@echo off
rem AI Limits Desktop Counter - updates this folder to the newest main build (stable). Double-click to run.
rem Fetches the branch from GitHub, rebuilds the widget and restarts it if it was running.
rem Your changes to tracked files are kept with git stash. Log: update.log, build output: build.log.
chcp 65001 >nul
setlocal
title AI Limits Desktop Counter - update
cd /d "%~dp0"
rem Rust installed by Setup.cmd may not be on PATH of this window yet.
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where node >nul 2>nul || (echo Node.js was not found. Run Setup.cmd first. & pause & exit /b 1)
rem Keep the next line last and on one line: the update may rewrite this file while it runs.
node "%~dp0scripts\update.mjs" main & exit /b
