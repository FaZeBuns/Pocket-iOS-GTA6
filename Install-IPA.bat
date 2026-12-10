@echo off
setlocal EnableExtensions EnableDelayedExpansion
title Pocket-iOS - Drag & Drop IPA Installer

set "ROOT=%~dp0"
if "%ROOT:~-1%"=="\" set "ROOT=%ROOT:~0,-1%"
set "CFG=%ROOT%\pocket-ios.config.ini"

if "%~1"=="" (
  echo.
  echo  Drag one or more decrypted .ipa files onto Install-IPA.bat to install them
  echo  permanently onto your Pocket-iOS virtual iPhone!
  echo.
  pause
  exit /b 0
)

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

python "%ROOT%\scripts\install_ipa.py" --vphone-app "!VPHONE_APP!" --vm "!VPHONE_VM!" %*
echo.
pause
