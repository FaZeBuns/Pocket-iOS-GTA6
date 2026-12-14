@echo off
rem Double-click this file to check the phone screen.
rem It runs Check-PhoneScreen.ps1 next to it and keeps the window open.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0Check-PhoneScreen.ps1" %*
echo.
pause
