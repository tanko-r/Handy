@echo off
setlocal DisableDelayedExpansion
set "HANDY_DISABLE_UPDATER=1"
set "APP=%~dp0Handy_Source"
set "HANDY_FROM=%~1"
if not exist "%APP%\handy.exe" goto incomplete
if not exist "%APP%\portable" goto incomplete
if defined HANDY_FROM goto models
if not exist "%APP%\Data\.ready" goto setup
if exist "%APP%\Data\models\cohere-transcribe-2.0-nano-Q8_0.gguf" goto launch

:setup
echo Quit any previous copy of Handy before upgrading.
echo [U] Upgrade from an old folder - settings, history, recordings and models
echo [M] Copy models only
echo [S] Start with the files already here
echo [Q] Quit
choice /C UMSQ /N /M "Choose U, M, S or Q: "
if errorlevel 4 exit /b 0
if errorlevel 3 goto ready
if errorlevel 2 goto models
set "HANDY_MODE=Upgrade"
goto import

:models
set "HANDY_MODE=Models"

:import
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command "$ErrorActionPreference='Stop'; & ([scriptblock]::Create([IO.File]::ReadAllText((Join-Path $env:APP 'Import-Handy.ps1')))) -Destination (Join-Path $env:APP 'Data') -Source $env:HANDY_FROM -Mode $env:HANDY_MODE"
if errorlevel 1 goto failed

:ready
if not exist "%APP%\Data\models\cohere-transcribe-2.0-nano-Q8_0.gguf" (
    echo The Cohere speech model is missing. See README.txt for model setup.
    goto failed
)
if not exist "%APP%\Data\text-models\*.gguf" echo No cleanup model found. Use Ctrl+Space for speech only.
echo ready>"%APP%\Data\.ready"
:launch
start "" /D "%APP%" "%APP%\handy.exe"
if not errorlevel 1 exit /b 0
echo Handy could not start. Check for a Windows error message.
goto failed

:incomplete
echo Extract the entire ZIP and keep Handy_Source beside START-HANDY.cmd.
:failed
pause
exit /b 1
