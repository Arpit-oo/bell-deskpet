@echo off
rem Start Bell: hotspot on, close any old (possibly frozen) Bell, launch the app.
title Bell
set "ROOT=%~dp0"
set "EXE=%ROOT%companion\target\release\bell.exe"

if not exist "%EXE%" (
  echo bell.exe not built yet. Run: cd companion ^&^& cargo build --release
  pause
  exit /b 1
)

echo Turning on the hotspot...
powershell -NoProfile -ExecutionPolicy Bypass -File "%ROOT%tools\hotspot.ps1"

echo Closing any old Bell...
taskkill /F /IM bell.exe >nul 2>&1

echo Starting Bell...
start "" /D "%ROOT%companion" "%EXE%" %*
timeout /t 2 /nobreak >nul
