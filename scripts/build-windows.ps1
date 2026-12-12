# Builds the Windows installer (NSIS): QuickSend.exe + quicksend-shell.exe side by side.
# Native tools write progress to stderr; failures are checked via $LASTEXITCODE.
$ErrorActionPreference = "Continue"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

cargo build --release -p quicksend-shell
if ($LASTEXITCODE -ne 0) { throw "shell build failed" }
$triple = (rustc -vV | Select-String "host:").ToString().Split(" ")[1]
New-Item -ItemType Directory -Force desktop/src-tauri/binaries | Out-Null
Copy-Item target/release/quicksend-shell.exe "desktop/src-tauri/binaries/quicksend-shell-$triple.exe" -Force

Push-Location desktop
npm install
npx tauri build --config '{\"bundle\":{\"externalBin\":[\"binaries/quicksend-shell\"]}}'
Pop-Location
Write-Host "Installer: target\release\bundle\nsis\"
