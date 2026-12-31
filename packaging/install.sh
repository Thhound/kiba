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
sed "s|^Exec=.*|Exec=\"$escaped\" %U|" kiba.desktop > "$apps/kiba.desktop"
chmod 644 "$apps/kiba.desktop"
if command -v update-desktop-database >/dev/null; then update-desktop-database "$apps"; fi

# Service activation is opt-in. Never replace another user's service file.
if [ "${1:-}" = --default ]; then
    data=${XDG_DATA_HOME:-$HOME/.local/share}
    services="$data/dbus-1/services"
    service="$services/org.freedesktop.FileManager1.service"
    mkdir -p "$services"
    oldifs=$IFS
    IFS=:
    for root in "$data" ${XDG_DATA_DIRS:-/usr/local/share:/usr/share}; do
        for candidate in "$root"/dbus-1/services/*.service; do
            [ -f "$candidate" ] || continue
            if grep -Eq '^Name[[:space:]]*=[[:space:]]*org\.freedesktop\.FileManager1[[:space:]]*$' "$candidate"; then
                echo "Aviso: serviço FileManager1 concorrente em $candidate. Um processo ativo mantém o nome até sair." >&2
            fi
        done
    done
    IFS=$oldifs
    if [ -e "$service" ] || [ -L "$service" ]; then
        grep -Fxq "Exec=\"$bin/kiba\" --file-manager-daemon" "$service" || { echo "Serviço existente preservado." >&2; exit 1; }
    else
        (set -C; printf '[D-BUS Service]\nName=org.freedesktop.FileManager1\nExec="%s" --file-manager-daemon\n' "$bin/kiba" >"$service")
    fi
    xdg-mime default kiba.desktop inode/directory
fi
