@echo off
setlocal
rem GrokSnip installer: installs AutoHotkey v2 if missing, copies the script to
rem %USERPROFILE%\Documents\GrokSnip, adds a Startup shortcut and starts GrokSnip.
powershell -NoProfile -ExecutionPolicy Bypass -Command "$src = '%~dp0'; iex ((Get-Content -LiteralPath '%~f0' -Raw) -replace '(?s)^.*?# POWERSHELL BEGIN\r?\n', '')"
echo.
pause
exit /b

# POWERSHELL BEGIN
$ErrorActionPreference = 'Stop'
function Find-AutoHotkey {
    $dirs = @("$env:ProgramFiles\AutoHotkey", "$env:LOCALAPPDATA\Programs\AutoHotkey")
    foreach ($d in $dirs) {
        foreach ($n in 'v2\AutoHotkey64.exe', 'v2\AutoHotkey.exe', 'AutoHotkey64.exe', 'AutoHotkey.exe') {
            $p = Join-Path $d $n
            if ((Test-Path $p) -and ((Get-Item $p).VersionInfo.ProductVersion -like '2.*')) { return $p }
        }
    }
    $lnk = Join-Path ([Environment]::GetFolderPath('Startup')) 'GrokSnip.lnk'
    if (Test-Path $lnk) {
        $t = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath
        if ($t -and (Test-Path $t)) { return $t }   # keep an existing install's AutoHotkey (e.g. portable)
    }
    $c = Get-Command AutoHotkey.exe -ErrorAction SilentlyContinue
    if ($c -and ((Get-Item $c.Source).VersionInfo.ProductVersion -like '2.*')) { return $c.Source }
    return $null
}

$ahk = Find-AutoHotkey
if (-not $ahk) {
    Write-Host 'AutoHotkey v2 not found. Installing it with winget...'
    winget install --id AutoHotkey.AutoHotkey --exact --scope user --silent --accept-package-agreements --accept-source-agreements
    $ahk = Find-AutoHotkey
    if (-not $ahk) { Write-Host 'Could not install AutoHotkey v2. Install it from https://www.autohotkey.com and run this again.'; exit 1 }
}
Write-Host "Using AutoHotkey: $ahk"

$dest = Join-Path $env:USERPROFILE 'Documents\GrokSnip'
New-Item -ItemType Directory -Path $dest -Force | Out-Null
$script = Join-Path $dest 'GrokSnip.ahk'
Copy-Item (Join-Path $src 'GrokSnip.ahk') $script -Force
Write-Host "Copied GrokSnip to $script"
foreach ($ico in 'groksnip-on.ico', 'groksnip-paused.ico') {
    $icoSrc = Join-Path $src $ico
    if (Test-Path $icoSrc) { Copy-Item $icoSrc (Join-Path $dest $ico) -Force; Write-Host "Copied $ico" }
}

$lnkPath = Join-Path ([Environment]::GetFolderPath('Startup')) 'GrokSnip.lnk'
$lnk = (New-Object -ComObject WScript.Shell).CreateShortcut($lnkPath)
$lnk.TargetPath = $ahk
$lnk.Arguments = '"' + $script + '"'
$lnk.WorkingDirectory = $dest
$lnk.Save()
Write-Host "Startup shortcut: $lnkPath"

Get-CimInstance Win32_Process | Where-Object { $_.Name -like 'AutoHotkey*' -and $_.CommandLine -like '*GrokSnip.ahk*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Start-Sleep -Milliseconds 500
Start-Process -FilePath $lnkPath
Write-Host 'GrokSnip is installed and running. The first time, a setup window lets you pick your mouse button and keyboard shortcut.'
