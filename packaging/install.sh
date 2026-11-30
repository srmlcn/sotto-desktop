#!/bin/sh
# Installs Sotto for the current user: the app goes in ~/.local/bin, and a menu entry
# and icon are added so it shows up in your desktop's app launcher.
# Run it from the extracted folder: ./install.sh   (./install.sh --uninstall to remove)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/256x256/apps"

if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$bin/sotto-desktop" "$apps/sotto.desktop" "$icons/sotto.png"
  echo "Sotto removed."
  exit 0
fi

mkdir -p "$bin" "$apps" "$icons"
install -m 755 "$here/sotto-desktop" "$bin/sotto-desktop"
install -m 644 "$here/sotto.png" "$icons/sotto.png"
# Point the menu entry at the installed binary, so it works even if ~/.local/bin
# isn't on PATH.
sed "s|^Exec=.*|Exec=$bin/sotto-desktop|" "$here/sotto.desktop" > "$apps/sotto.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "${icons%/256x256/apps}" 2>/dev/null || true
echo "Sotto installed. Open it from your app launcher, or run $bin/sotto-desktop"
