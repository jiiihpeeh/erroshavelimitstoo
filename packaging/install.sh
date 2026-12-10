#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
prefix=${1:-"$HOME/.local"}

install -Dm755 "$here/erroshavelimitstoo" "$prefix/bin/erroshavelimitstoo"
icon="$prefix/share/icons/hicolor/512x512/apps/erroshavelimitstoo.png"
desktop="$prefix/share/applications/erroshavelimitstoo.desktop"
install -Dm644 "$here/erroshavelimitstoo.png" "$icon"
install -Dm644 "$here/erroshavelimitstoo.desktop" "$desktop"

# KDE Wayland resolves taskbar/titlebar icons from the desktop entry.  Use an
# absolute icon path because a freshly installed user-level hicolor icon is not
# always present in the desktop's icon-theme cache.
sed -i "s|^Icon=.*|Icon=$icon|" "$desktop"

# Refresh caches when the tools are available; not all desktops need this.
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$prefix/share/applications" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$prefix/share/icons/hicolor" >/dev/null 2>&1 || true
fi
if command -v kbuildsycoca6 >/dev/null 2>&1; then
  kbuildsycoca6 >/dev/null 2>&1 || true
fi

echo "Installed to $prefix"
