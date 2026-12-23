@echo off
setlocal DisableDelayedExpansion
set "HANDY_DISABLE_UPDATER=1"
set "APP=%~dp0Handy_Source"
if not exist "%APP%\handy.exe" goto incomplete
if not exist "%APP%\portable" goto incomplete
if not exist "%APP%\Data\models\cohere-transcribe-2.0-nano-Q8_0.gguf" goto incomplete
start "" /D "%APP%" "%APP%\handy.exe"
if not errorlevel 1 exit /b 0
echo Handy could not start. Check for a Windows error message.
pause
exit /b 1

:incomplete
echo Extract the entire ZIP and keep Handy_Source beside START-HANDY.cmd.
pause
exit /b 1
