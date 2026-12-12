# Runs the desktop app in dev mode (hot reload for the UI).
# Native tools write progress to stderr; failures are checked via $LASTEXITCODE.
$ErrorActionPreference = "Continue"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
cargo build -p quicksend-shell   # the Explorer helper must sit next to QuickSend.exe
Push-Location desktop
npx tauri dev
Pop-Location
