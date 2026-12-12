# Builds the Windows installer (NSIS, per-user):
#   QuickSend.exe + quicksend-shell.exe (Explorer helper) + quicksend_menu.dll (Windows 11 menu)
#   + the signed sparse package that registers that menu.
# Output: target\release\bundle\nsis\QuickSend_<version>_x64-setup.exe
# Native tools write progress to stderr; failures are checked via $LASTEXITCODE.
$ErrorActionPreference = "Continue"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

cargo build --release -p quicksend-shell -p quicksend-menu
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
& "$PSScriptRoot\win11-menu.ps1" build
if ($LASTEXITCODE -ne 0) { throw "package build failed" }

$bin = "desktop\src-tauri\binaries"
$triple = (rustc -vV | Select-String "host:").ToString().Split(" ")[1]
New-Item -ItemType Directory -Force $bin | Out-Null
Copy-Item target\release\quicksend-shell.exe "$bin\quicksend-shell-$triple.exe" -Force
Copy-Item target\release\quicksend_menu.dll $bin -Force
Copy-Item target\win11-menu\QuickSendMenu.msix, target\win11-menu\QuickSendMenu.cer $bin -Force
Copy-Item scripts\win11-menu.ps1 $bin -Force

Push-Location desktop
npm install --no-audit --no-fund
npx tauri build --config src-tauri/tauri.bundle.conf.json
$code = $LASTEXITCODE
Pop-Location
if ($code -ne 0) { throw "tauri build failed" }
Get-ChildItem target\release\bundle\nsis\*.exe | ForEach-Object { Write-Host "Installer: $($_.FullName)" }
