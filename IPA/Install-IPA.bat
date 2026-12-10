@echo off
setlocal EnableExtensions EnableDelayedExpansion
title Pocket-iOS - Custom IPA Installer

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

if "%~1"=="" (
  echo.
  echo  Opening file picker to select .ipa file^(s^) to install...
  for /f "usebackq delims=" %%F in (`powershell -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = 'Select decrypted .ipa file(s) to install onto Pocket-iOS'; $d.Filter = 'iOS App Packages (*.ipa)|*.ipa'; $d.Multiselect = $true; if ($d.ShowDialog() -eq 'OK') { $d.FileNames | ForEach-Object { Write-Output $_ } }"`) do (
    python "%ROOT%\scripts\install_ipa.py" --vphone-app "!VPHONE_APP!" --vm "!VPHONE_VM!" "%%F"
  )
  echo.
  pause
  exit /b 0
)

python "%ROOT%\scripts\install_ipa.py" --vphone-app "!VPHONE_APP!" --vm "!VPHONE_VM!" %*
echo.
pause
