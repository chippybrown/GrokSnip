@echo off
setlocal
rem GrokSnip uninstaller: stops GrokSnip, removes the Startup shortcut and deletes
rem %USERPROFILE%\Documents\GrokSnip. AutoHotkey itself is left installed.
powershell -NoProfile -ExecutionPolicy Bypass -Command "iex ((Get-Content -LiteralPath '%~f0' -Raw) -replace '(?s)^.*?# POWERSHELL BEGIN\r?\n', '')"
echo.
pause
exit /b

# POWERSHELL BEGIN
Get-CimInstance Win32_Process | Where-Object { $_.Name -like 'AutoHotkey*' -and $_.CommandLine -like '*GrokSnip.ahk*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
$lnkPath = Join-Path ([Environment]::GetFolderPath('Startup')) 'GrokSnip.lnk'
if (Test-Path $lnkPath) { Remove-Item $lnkPath -Force; Write-Host 'Removed the Startup shortcut.' }
$dest = Join-Path $env:USERPROFILE 'Documents\GrokSnip'
if (Test-Path $dest) { Remove-Item $dest -Recurse -Force; Write-Host "Removed $dest" }
Write-Host 'GrokSnip has been uninstalled.'
