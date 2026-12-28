#!/usr/bin/env bash
# Builds the Rust library for Android, regenerates the Kotlin bindings and builds the APK.
#   scripts/build-android.sh [--lib-only]
# Needs JDK 17, the Android SDK (platform 35, build-tools 34, NDK), rustup and cargo-ndk.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export PATH="$PATH:$HOME/.cargo/bin:$HOME/.local/share/cargo-tools/bin"
if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
    ANDROID_NDK_HOME="$(ls -d "$ANDROID_HOME"/ndk/*/ 2>/dev/null | sort -V | tail -1)"
    [[ -n "$ANDROID_NDK_HOME" ]] || { echo "Android NDK not found in $ANDROID_HOME/ndk" >&2; exit 1; }
    export ANDROID_NDK_HOME="${ANDROID_NDK_HOME%/}"
fi
command -v cargo-ndk >/dev/null || { echo "Missing cargo-ndk: cargo install cargo-ndk" >&2; exit 1; }
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android

export CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
# The bindings are read from the library's symbols, so keep them; Gradle strips the APK's copy.
export CARGO_PROFILE_RELEASE_STRIP=debuginfo
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 --platform 29 -o android/app/src/main/jniLibs build -p quicksend-ffi --release
cargo run -q -p quicksend-ffi --bin uniffi-bindgen -- generate \
    --library target/aarch64-linux-android/release/libquicksend_ffi.so \
    --language kotlin --out-dir android/app/src/main/java --no-format
[[ "${1:-}" == "--lib-only" ]] && exit 0

# local.properties (not in git) may point to the SDK of another machine.
if ! grep -qsF "sdk.dir=$ANDROID_HOME" android/local.properties; then
    echo "sdk.dir=$ANDROID_HOME" > android/local.properties
fi
(cd android && sh ./gradlew assembleRelease)
echo "APK: android/app/build/outputs/apk/release/app-release.apk"
