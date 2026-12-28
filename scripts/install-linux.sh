#!/usr/bin/env bash
# Builds QuickSend and installs it for the current user (no root). Run again to update.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ "${1:-}" == "--uninstall" ]]; then
    exec "$root/packaging/linux/install.sh" --uninstall
fi
"$root/scripts/build-linux.sh"
"$root/target/linux/QuickSend/install.sh"
