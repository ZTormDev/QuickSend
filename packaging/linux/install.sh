#!/usr/bin/env bash
# Installs QuickSend for the current user (no root). Run it again to update.
#   ./install.sh              install the files next to this script
#   ./install.sh --uninstall  remove QuickSend (keeps the pairing in ~/.local/share/quicksend)
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
lib="$HOME/.local/lib/quicksend"
bin="$HOME/.local/bin/quicksend"
icons="$data/icons/hicolor"
# Must match the window's app id exactly, or Plasma shows it without an icon.
desktop="$data/applications/QuickSend.desktop"

# Running programs (the panel, the dock) only notice new icons when told.
refresh_desktop() {
    command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
    command -v dbus-send >/dev/null &&
        dbus-send --session --type=signal /KIconLoader org.kde.KIconLoader.iconChanged int32:0 2>/dev/null || true
}

if [[ "${1:-}" == "--uninstall" ]]; then
    pkill -x QuickSend || true
    [[ -x "$lib/quicksend-shell" ]] && "$lib/quicksend-shell" --unregister
    rm -f "$lib/QuickSend" "$lib/quicksend-shell" "$bin" "$desktop" \
        "$icons"/{32x32,128x128,256x256}/apps/quicksend.png "$icons/scalable/apps/quicksend.svg" \
        "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/QuickSend.desktop"
    rmdir "$lib" 2>/dev/null || true
    refresh_desktop
    echo "QuickSend uninstalled."
    exit 0
fi

missing="$(ldd "$here/QuickSend" | grep "not found" || true)"
if [[ -n "$missing" ]]; then
    echo "QuickSend cannot run on this system yet:" >&2
    echo "$missing" >&2
    echo "Install WebKitGTK 4.1 (Arch: webkit2gtk-4.1, Debian/Ubuntu: libwebkit2gtk-4.1-0, Fedora: webkit2gtk4.1)." >&2
    exit 1
fi

pkill -x QuickSend || true
install -Dm755 "$here/QuickSend" "$lib/QuickSend"
install -Dm755 "$here/quicksend-shell" "$lib/quicksend-shell"
mkdir -p "$(dirname "$bin")" "$(dirname "$desktop")"
ln -sfn "$lib/QuickSend" "$bin"
for size in 32 128 256; do
    install -Dm644 "$here/icons/$size.png" "$icons/${size}x$size/apps/quicksend.png"
done
install -Dm644 "$here/icons/quicksend.svg" "$icons/scalable/apps/quicksend.svg"
rm -f "$data/applications/quicksend.desktop" # name used by the first versions
cat > "$desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=QuickSend
Comment=Send files between your phone and computer
Comment[es]=Envía archivos entre tu teléfono y tu computador
Exec="$lib/QuickSend"
Icon=quicksend
Categories=Network;FileTransfer;
StartupWMClass=QuickSend
DESKTOP
"$lib/quicksend-shell" --register
refresh_desktop
echo "Installed. Open QuickSend from the app menu."
