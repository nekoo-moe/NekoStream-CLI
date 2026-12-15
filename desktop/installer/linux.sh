#!/bin/sh
# The builder appends the verified Linux tar.gz after the payload marker.
set -eu
umask 077
base="$HOME/.local/share"
dest="$base/nekostream-desktop"
menu="$base/applications/nekostream-desktop.desktop"
case "$HOME" in /*) ;; *) echo "HOME must be absolute" >&2; exit 1;; esac
if [ "$#" -eq 1 ] && [ "$1" = --uninstall ]; then
    [ ! -L "$dest" ] && [ -f "$dest/.installed-by-nekostream" ] || exit 1
    if [ -f "$menu" ] && grep -qx 'X-NekoStream-Desktop=true' "$menu"; then
        rm -- "$menu"
    fi
    # Never recursively remove the install directory. Keep extra user files.
    cd "$dest"
    for file in nekostream-desktop LICENSE.txt Nunito-OFL.txt Phosphor-LICENSE.txt neko.png .desktop-update.lock .installed-by-nekostream; do
        rm -f -- "$file"
    done
    if [ -d player ] && [ ! -L player ]; then
        [ ! -L player/cef ] && [ ! -L player/cef/locales ] && [ ! -L player/locales ] || exit 1
        @PLAYER_FILES@
        rmdir player 2>/dev/null || true
    fi
    cd "$base"
    rmdir "$dest" 2>/dev/null || echo "Kept extra files and backups in $dest"
    exit 0
fi
[ "$#" -eq 0 ] || { echo "Usage: sh $0 [--uninstall]" >&2; exit 1; }
[ "$(uname -m)" = x86_64 ] || exit 1
if [ -e "$dest" ] || [ -L "$dest" ] || [ -e "$menu" ] || [ -L "$menu" ]; then
    echo "Installation already exists. Use Settings to update or run this file with --uninstall." >&2
    exit 1
fi
mkdir -p "$base/applications"
work=$(mktemp -d "$base/.nekostream-setup.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
start=$(awk '/^__NEKO_PAYLOAD__$/ {print NR+1; exit}' "$0")
tail -n "+$start" "$0" > "$work/package.tar.gz"
printf '%s  %s\n' '@DIGEST@' "$work/package.tar.gz" | sha256sum -c -
tar -xzf "$work/package.tar.gz" --no-same-owner -C "$work"
pkg="$work/nekostream-desktop-linux-x64"
"$pkg/nekostream-desktop" --verify-desktop-bundle desktop-v@VERSION@
touch "$pkg/.installed-by-nekostream"
printf '%s' '@ICON@' | base64 -d > "$pkg/neko.png"
escaped=$(printf '%s' "$dest" | sed 's/["$\\]/\\&/g;s/%/%%/g')
cat > "$work/menu" <<EOF
[Desktop Entry]
Type=Application
Name=NekoStream Desktop
Exec="$escaped/nekostream-desktop"
Icon=$dest/neko.png
Terminal=false
Categories=AudioVideo;Video;
X-NekoStream-Desktop=true
EOF
mv -T -- "$pkg" "$dest"
mv -T -- "$work/menu" "$menu" || { mv -T -- "$dest" "$pkg"; exit 1; }
echo "Installed NekoStream Desktop @VERSION@ in $dest"
exit 0
__NEKO_PAYLOAD__
