# Builds the Rust receiver for Android (arm64, armv7, x86_64), copies the .so files into
# android/app/src/main/jniLibs and regenerates the Kotlin bindings. Then builds the APK.
# Requires the Android NDK (Android Studio > SDK Manager > SDK Tools > NDK).
param([switch]$SkipApk)
# Native tools write progress to stderr; failures are checked via $LASTEXITCODE.
$ErrorActionPreference = "Continue"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

if (-not $env:ANDROID_NDK_HOME) {
    $sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { "$env:LOCALAPPDATA\Android\Sdk" }
    $ndk = Get-ChildItem "$sdk\ndk" -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1
    if (-not $ndk) { throw "Android NDK not found. Install it from Android Studio's SDK Manager (SDK Tools > NDK)." }
    $env:ANDROID_NDK_HOME = $ndk.FullName
}
Write-Host "NDK: $env:ANDROID_NDK_HOME"

rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
if ($LASTEXITCODE -ne 0) { throw "rustup failed" }
if (-not (Get-Command cargo-ndk -ErrorAction SilentlyContinue)) { cargo install cargo-ndk; if ($LASTEXITCODE -ne 0) { throw "cargo install cargo-ndk failed" } }

cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 --platform 29 -o android/app/src/main/jniLibs build -p quicksend-ffi --release
if ($LASTEXITCODE -ne 0) { throw "cargo ndk failed" }

cargo run -q -p quicksend-ffi --bin uniffi-bindgen -- generate `
    --library target/aarch64-linux-android/release/libquicksend_ffi.so `
    --language kotlin --out-dir android/app/src/main/java --no-format
if ($LASTEXITCODE -ne 0) { throw "binding generation failed" }

if (-not $SkipApk) {
    Push-Location android
    .\gradlew.bat assembleRelease
    Pop-Location
    Write-Host "APK: android\app\build\outputs\apk\release\app-release.apk"
}
