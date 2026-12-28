#!/usr/bin/env bash
# Builds the Linux package:
#   target/linux/QuickSend/                      ready to install (install.sh)
#   target/linux/QuickSend-Linux-x86_64.tar.gz   the same, for downloads
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

for tool in cargo npm pkg-config; do
    command -v "$tool" >/dev/null || { echo "Missing: $tool" >&2; exit 1; }
done
pkg-config --exists webkit2gtk-4.1 ||
    { echo "Missing: webkit2gtk-4.1 (Arch: webkit2gtk-4.1, Debian/Ubuntu: libwebkit2gtk-4.1-dev)" >&2; exit 1; }

# Same optimization level as the Windows build, but links several times faster.
export CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16

# node_modules copied from another OS lacks the native Linux packages.
[[ -d desktop/node_modules/@tauri-apps/cli-linux-x64-gnu || -d desktop/node_modules/@tauri-apps/cli-linux-arm64-gnu ]] ||
    (cd desktop && npm ci)
(cd desktop && npx tauri build --no-bundle)
cargo build --release -p quicksend-shell

out=target/linux/QuickSend
icons=desktop/src-tauri/icons
rm -rf "$out"
mkdir -p "$out/icons"
cp target/release/QuickSend target/release/quicksend-shell packaging/linux/install.sh LICENSE "$out/"
cp "$icons/32x32.png" "$out/icons/32.png"
cp "$icons/128x128.png" "$out/icons/128.png"
cp "$icons/128x128@2x.png" "$out/icons/256.png"
cp desktop/app-icon.svg "$out/icons/quicksend.svg"
chmod +x "$out/install.sh"
tar -C target/linux -czf "target/linux/QuickSend-Linux-$(uname -m).tar.gz" QuickSend
echo "Package: target/linux/QuickSend-Linux-$(uname -m).tar.gz"
