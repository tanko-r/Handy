@echo off
setlocal DisableDelayedExpansion
set "HANDY_MODELS_ONLY=0"
set "HANDY_FROM=%~1"
set "HANDY_PATCH=%~dp0"
set "HANDY_DISABLE_UPDATER=1"
if not exist "%HANDY_PATCH%Update.ps1" goto extract
if not exist "%HANDY_PATCH%Import-Handy.ps1" goto extract
if "%HANDY_MODELS_ONLY%"=="0" if not exist "%HANDY_PATCH%handy.exe" goto extract
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command "$ErrorActionPreference='Stop'; & ([scriptblock]::Create([IO.File]::ReadAllText((Join-Path $env:HANDY_PATCH 'Update.ps1'))))"
if errorlevel 1 pause
exit /b
:extract
echo Extract the entire ZIP into a separate folder, then run START.cmd.
pause
