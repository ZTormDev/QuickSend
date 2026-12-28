#!/usr/bin/env bash
# Builds QuickSend and installs it for the current user (no root).
#   scripts/install-linux.sh              build + install (run again to update)
#   scripts/install-linux.sh --uninstall  remove it (keeps the pairing in ~/.local/share/quicksend)
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
lib="$HOME/.local/lib/quicksend"
bin="$HOME/.local/bin/quicksend"
icons="$data/icons/hicolor"
desktop="$data/applications/quicksend.desktop"

if [[ "${1:-}" == "--uninstall" ]]; then
    pkill -x QuickSend || true
    [[ -x "$lib/quicksend-shell" ]] && "$lib/quicksend-shell" --unregister
    rm -f "$lib/QuickSend" "$lib/quicksend-shell" "$bin" "$desktop" \
        "$icons"/{32x32,128x128,256x256}/apps/quicksend.png "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/QuickSend.desktop"
    rmdir "$lib" 2>/dev/null || true
    echo "QuickSend uninstalled."
    exit 0
fi

for tool in cargo npm pkg-config; do
    command -v "$tool" >/dev/null || { echo "Missing: $tool" >&2; exit 1; }
done
pkg-config --exists webkit2gtk-4.1 || { echo "Missing: webkit2gtk-4.1 (Arch: sudo pacman -S webkit2gtk-4.1)" >&2; exit 1; }

# Same optimization level as the Windows build, but links several times faster.
export CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16

cd "$root/desktop"
# node_modules copied from another OS lacks the native Linux packages.
[[ -d node_modules/@tauri-apps/cli-linux-x64-gnu || -d node_modules/@tauri-apps/cli-linux-arm64-gnu ]] || npm ci
npx tauri build --no-bundle
cd "$root"
cargo build --release -p quicksend-shell

pkill -x QuickSend || true
install -Dm755 target/release/QuickSend "$lib/QuickSend"
install -Dm755 target/release/quicksend-shell "$lib/quicksend-shell"
mkdir -p "$(dirname "$bin")"
ln -sfn "$lib/QuickSend" "$bin"
src="desktop/src-tauri/icons"
install -Dm644 "$src/32x32.png" "$icons/32x32/apps/quicksend.png"
install -Dm644 "$src/128x128.png" "$icons/128x128/apps/quicksend.png"
install -Dm644 "$src/128x128@2x.png" "$icons/256x256/apps/quicksend.png"
mkdir -p "$(dirname "$desktop")"
cat > "$desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=QuickSend
Comment=Send files to your phone
Comment[es]=Envía archivos a tu teléfono
Exec="$lib/QuickSend"
Icon=quicksend
Categories=Network;FileTransfer;
StartupWMClass=QuickSend
DESKTOP
"$lib/quicksend-shell" --register
command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
echo "Installed. Open QuickSend from the app menu, or run: quicksend"
