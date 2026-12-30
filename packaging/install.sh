#!/bin/sh
set -eu
cd "$(dirname "$0")"
bin="$HOME/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$bin" "$apps"
install -Dm644 kiba.svg "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/kiba.svg"
src=./kiba
if ! test -x "$src"; then src=../target/release/kiba; fi
test -x "$src" || { echo "Execute packaging/build.sh primeiro" >&2; exit 1; }
tmp=$(mktemp "$bin/.kiba.XXXXXX")
trap 'rm -f "$tmp"' EXIT
install -m755 "$src" "$tmp"
mv -f "$tmp" "$bin/kiba"
# Resolve the executable locally even if the launcher lacks ~/.local/bin in PATH.
escaped=$(printf '%s' "$bin/kiba" | sed 's/[%]/%%/g; s/[\&|]/\\&/g')
sed "s|^Exec=.*|Exec=\"$escaped\" %f|" kiba.desktop > "$apps/kiba.desktop"
chmod 644 "$apps/kiba.desktop"
if command -v update-desktop-database >/dev/null; then update-desktop-database "$apps"; fi
