@echo off
setlocal EnableExtensions EnableDelayedExpansion
title Pocket-iOS for GTA VI - Launcher

set "ROOT=%~dp0"
if "%ROOT:~-1%"=="\" set "ROOT=%ROOT:~0,-1%"
set "CFG=%ROOT%\pocket-ios.config.ini"

:: Load saved user paths if present
if exist "%CFG%" (
  for /f "usebackq tokens=1,* delims==" %%A in ("%CFG%") do (
    if /i "%%A"=="GAME_DIR" set "GAME_DIR=%%B"
    if /i "%%A"=="LARP_DIR" set "LARP_DIR=%%B"
    if /i "%%A"=="VPHONE_APP" set "VPHONE_APP=%%B"
    if /i "%%A"=="VPHONE_VM" set "VPHONE_VM=%%B"
  )
)

:: Handle drag-and-drop onto Play-Pocket-iOS.bat!
set "DID_DROP=0"
:parse_args
if "%~1"=="" goto :args_done
set "ARG=%~1"
set "EXT=%~x1"
if /i "%EXT%"==".ipa" (
  echo [Pocket-iOS] Detected dropped IPA: "%~nx1"
  call "%ROOT%\Install-IPA.bat" "%~1"
  set "DID_DROP=1"
  shift
  goto :parse_args
)
if exist "%ARG%\game_scarlett_master.exe" (
  set "GAME_DIR=%ARG%"
  echo [Pocket-iOS] Saved GTA VI folder: "!GAME_DIR!"
  set "DID_DROP=1"
) else if /i "%~nx1"=="game_scarlett_master.exe" (
  set "GAME_DIR=%~dp1"
  if "!GAME_DIR:~-1!"=="\" set "GAME_DIR=!GAME_DIR:~0,-1!"
  echo [Pocket-iOS] Saved GTA VI folder: "!GAME_DIR!"
  set "DID_DROP=1"
) else if exist "%ARG%\Disk.img" (
  set "VPHONE_VM=%ARG%"
  echo [Pocket-iOS] Saved iOS 27 VM folder: "!VPHONE_VM!"
  set "DID_DROP=1"
) else if exist "%ARG%\vphone.ps1" (
  set "VPHONE_APP=%ARG%"
  echo [Pocket-iOS] Saved vphone runtime folder: "!VPHONE_APP!"
  set "DID_DROP=1"
) else if exist "%ARG%\larp.exe" (
  set "LARP_DIR=%ARG%"
  echo [Pocket-iOS] Saved Pocket-iOS Larp bin folder: "!LARP_DIR!"
  set "DID_DROP=1"
) else if exist "%ARG%\bin\larp.exe" (
  set "LARP_DIR=%ARG%\bin"
  echo [Pocket-iOS] Saved Pocket-iOS Larp bin folder: "!LARP_DIR!"
  set "DID_DROP=1"
)
shift
goto :parse_args
:args_done

:: Auto-detect local folders if not yet configured
if not defined LARP_DIR (
  if exist "%ROOT%\bin\larp.exe" set "LARP_DIR=%ROOT%\bin"
  if exist "%ROOT%\..\larp-phone-arcade\bin\larp.exe" set "LARP_DIR=%ROOT%\..\larp-phone-arcade\bin"
)
if not defined VPHONE_APP (
  if exist "%ROOT%\vphone-runtime\app\vphone.ps1" set "VPHONE_APP=%ROOT%\vphone-runtime\app"
  if exist "%ROOT%\..\vphone-runtime\app\vphone.ps1" set "VPHONE_APP=%ROOT%\..\vphone-runtime\app"
)
if not defined VPHONE_VM (
  if exist "%ROOT%\vphone-ios27\Disk.img" set "VPHONE_VM=%ROOT%\vphone-ios27"
  if exist "%ROOT%\..\vphone-ios27\Disk.img" set "VPHONE_VM=%ROOT%\..\vphone-ios27"
)

:: Interactive first-time setup if any required folder is still missing
if not defined GAME_DIR (
  echo.
  echo Drag your GTA VI folder ^(containing game_scarlett_master.exe^) here and press Enter:
  set /p "GAME_DIR=> "
  set "GAME_DIR=!GAME_DIR:"=!"
)
if not defined VPHONE_APP (
  echo.
  echo Drag your vphone-windows "app" folder ^(containing vphone.ps1^) here and press Enter:
  set /p "VPHONE_APP=> "
  set "VPHONE_APP=!VPHONE_APP:"=!"
)
if not defined VPHONE_VM (
  echo.
  echo Drag your virtual iOS 27 VM folder ^(containing Disk.img^) here and press Enter:
  set /p "VPHONE_VM=> "
  set "VPHONE_VM=!VPHONE_VM:"=!"
)
if not defined LARP_DIR (
  echo.
  echo Drag your Pocket-iOS Larp "bin" folder ^(containing larp.exe^) here and press Enter:
  set /p "LARP_DIR=> "
  set "LARP_DIR=!LARP_DIR:"=!"
)

:: Persist config so future launches are 1-click
(
  echo GAME_DIR=!GAME_DIR!
  echo LARP_DIR=!LARP_DIR!
  echo VPHONE_APP=!VPHONE_APP!
  echo VPHONE_VM=!VPHONE_VM!
) > "%CFG%"

if not exist "!GAME_DIR!\game_scarlett_master.exe" (
  echo ERROR: Could not find game_scarlett_master.exe in "!GAME_DIR!"
  pause
  exit /b 1
)
if not exist "!LARP_DIR!\larp.exe" (
  echo ERROR: Could not find larp.exe in "!LARP_DIR!"
  pause
  exit /b 1
)
if not exist "!VPHONE_APP!\vphone.ps1" (
  echo ERROR: Could not find vphone.ps1 in "!VPHONE_APP!"
  pause
  exit /b 1
)
if not exist "!VPHONE_VM!\Disk.img" (
  echo ERROR: Could not find Disk.img in "!VPHONE_VM!"
  pause
  exit /b 1
)

set "LARP_GAME_DIR=!GAME_DIR!"
set "LARP_SHADER_REPLACE=!LARP_DIR!\shader-replace"
set "LARP_DLSS_PATH=!LARP_DIR!\dlss"
set "LARP_FSR_PATH=!LARP_DIR!\fsr"
if not defined LARP_FRAME_RATE set "LARP_FRAME_RATE=60"
set "LARP_DS_TRIGGERS=1"
set "LARP_PROMPTS=auto"
set "LARP_TRAINER=0"
set "LARP_D3D12_DRED=1"

echo ================================================================
echo   POCKET-iOS FOR GTA VI  ^(Zero-Window Headless iOS 27^)
echo ================================================================
echo   GTA VI  : !GAME_DIR!
echo   Larp    : !LARP_DIR!\larp.exe
echo   vphone  : !VPHONE_APP!
echo   iOS VM  : !VPHONE_VM! ^(persistent Disk.img^)
echo.
echo   Controls in GTA VI:
echo     Up Arrow / B / D-Pad Up     Pull out GTA VI's 3D Phone
echo     Hover Row 4 Col 3 + A/Space Open Pocket-iOS
echo     Mouse Click / Drag          Tap ^& swipe on the 3D iPhone
echo     Keyboard ^(A-Z / 0-9 / etc^)  Type in Safari, Settings, apps
echo     Arrow Keys                  Quick game swipes
echo     Right-Click / Home Key      iOS Home button
echo     Esc / Controller B          Back to GTA VI phone home
echo ================================================================
echo.

:: Pre-boot & auto-unlock headless iOS 27 in parallel while GTA VI loads
tasklist /FI "IMAGENAME eq qemu-system-aarch64.exe" 2>nul | find /I "qemu-system-aarch64.exe" >nul
if errorlevel 1 (
  echo   Pre-booting headless Pocket-iOS in background ^(zero desktop windows^)...
  set "REIMS_VGPU_SHM=1"
  start "" /b powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File "!VPHONE_APP!\vphone.ps1" -VM "!VPHONE_VM!" -NoBar
  start "" /b pythonw "%ROOT%\scripts\prewarm_pocket_ios.py" --vphoned "!VPHONE_APP!\vphoned.py"
)

set "ATTEMPT=1"
:launch_try
"!LARP_DIR!\larp.exe" run "!GAME_DIR!\game_scarlett_master.exe" --console series-x --execute -- -skipToIIS
set "rc=%errorlevel%"
if "%rc%"=="-2147483645" if %ATTEMPT% LSS 3 (
  set /a ATTEMPT+=1
  echo GTA VI hit intermittent startup assertion; retrying ^(%ATTEMPT%/3^)...
  timeout /t 2 /nobreak >nul
  goto :launch_try
)

echo.
echo Saving Pocket-iOS state and shutting down cleanly...
call "!VPHONE_APP!\vphone.cmd" -VM "!VPHONE_VM!" -Stop

if not "%rc%"=="0" (
  echo GTA VI exited with code %rc%.
  pause
)
exit /b %rc%
