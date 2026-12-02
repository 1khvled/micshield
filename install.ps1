# Mic Shield installer
# Usage: irm https://raw.githubusercontent.com/1khvled/micshield/master/install.ps1 | iex
$ErrorActionPreference = 'Stop'

$repo = '1khvled/micshield'
$dest = Join-Path $env:LOCALAPPDATA 'Programs\MicShield'
$exe  = Join-Path $dest 'MicShield.exe'

Write-Host ''
Write-Host '  Mic Shield' -ForegroundColor Cyan
Write-Host '  macOS-style mic cleanup for Windows' -ForegroundColor DarkGray
Write-Host ''

Write-Host '  Finding latest release...' -ForegroundColor DarkGray
$rel = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers @{ 'User-Agent' = 'micshield-install' }
$asset = $rel.assets | Where-Object { $_.name -eq 'MicShield.exe' } | Select-Object -First 1
if (-not $asset) { throw 'No MicShield.exe asset in the latest release.' }

New-Item -ItemType Directory -Force -Path $dest | Out-Null
Write-Host "  Downloading $($asset.name) ($([math]::Round($asset.size/1MB,1)) MB)..." -ForegroundColor DarkGray
Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $exe -UseBasicParsing

$ws = New-Object -ComObject WScript.Shell
foreach ($dir in @([Environment]::GetFolderPath('Desktop'), (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'))) {
    $lnk = Join-Path $dir 'Mic Shield.lnk'
    $sc = $ws.CreateShortcut($lnk)
    $sc.TargetPath = $exe
    $sc.WorkingDirectory = $dest
    $sc.IconLocation = "$exe,0"
    $sc.Description = 'Mic Shield - Equalizer APO control'
    $sc.Save()
}

Write-Host ''
Write-Host '  Installed to ' -NoNewline -ForegroundColor Green
Write-Host $dest
Write-Host '  Launching...' -ForegroundColor DarkGray
Start-Process $exe
