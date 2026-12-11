@echo off
setlocal EnableExtensions EnableDelayedExpansion
title Pocket-iOS - Remove an installed app

:: Parent folder of IPA\ is the Pocket-iOS root
for %%I in ("%~dp0..") do set "ROOT=%%~fI"
set "CFG=%ROOT%\pocket-ios.config.ini"

if exist "%CFG%" (
  for /f "usebackq tokens=1,* delims==" %%A in ("%CFG%") do (
    if /i "%%A"=="VPHONE_APP" set "VPHONE_APP=%%B"
    if /i "%%A"=="VPHONE_VM" set "VPHONE_VM=%%B"
  )
)
if not defined VPHONE_APP (
  if exist "%ROOT%\vphone-runtime\app\vphoned.py" set "VPHONE_APP=%ROOT%\vphone-runtime\app"
  if exist "%ROOT%\..\vphone-runtime\app\vphoned.py" set "VPHONE_APP=%ROOT%\..\vphone-runtime\app"
)
if not defined VPHONE_VM (
  if exist "%ROOT%\vphone-ios27\Disk.img" set "VPHONE_VM=%ROOT%\vphone-ios27"
  if exist "%ROOT%\..\vphone-ios27\Disk.img" set "VPHONE_VM=%ROOT%\..\vphone-ios27"
)

if not defined VPHONE_APP (
  echo ERROR: vphone-runtime not found. Start Pocket-iOS.exe once, then try again.
  pause
  exit /b 1
)

echo ================================================================
echo   Pocket-iOS - remove an installed app
echo ================================================================
echo   This deletes the app and its data (worlds, saves, logins) from
echo   Disk.img. Press Ctrl+C to stop.
echo.

python "%ROOT%\scripts\uninstall_ipa.py" --vphone-app "!VPHONE_APP!" --vm "!VPHONE_VM!" %*
echo.
pause
