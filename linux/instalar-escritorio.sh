#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
bin="$HOME/.local/bin"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
app=com.surco.Beta
case "$HOME" in *'"'*|*'%'*|*'\'*|*'$'*|*'`'*) echo 'Usa el paquete DEB para esta ruta de usuario.' >&2; exit 1;; esac
[ "$(id -u)" -ne 0 ] || { echo 'Ejecuta este instalador sin sudo.' >&2; exit 1; }
mkdir -p "$bin"
if [ -x "$here/surco-beta" ]; then
    exe="$here/surco-beta"
else
    cd "$here/.."
    CARGO_PROFILE_RELEASE_LTO=false cargo build --release --locked --features desktop --bin surco-beta --bin surco --bin surco-enlace
    exe=target/release/surco-beta
    server="$HOME/.local/lib/surco-beta/server"
    install -d -m700 "$server"
    for f in target/release/surco target/release/surco-enlace android/pc/surco-telefono dedicated/surco-servidor dedicated/modes.py dedicated/accounts.py dedicated/surco_import.py dedicated/surco_catalog.py dedicated/surco_users.py; do
        install -m700 "$f" "$server/$(basename "$f").new"
        mv -f "$server/$(basename "$f").new" "$server/$(basename "$f")"
    done
    ln -sf "$server/surco-servidor" "$bin/surco-beta-servidor"
    python3 -m pip install --no-compile --upgrade --no-deps --only-binary=:all: --require-hashes --target "$HOME/.local/lib/surco-beta/yt6" -r "$here/youtube-requirements.txt"
fi
install -d "$bin" "$data/applications" "$data/icons/hicolor/scalable/apps"
tmp=$(mktemp "$bin/.surco-beta-XXXXXXXX")
trap 'rm -f "$tmp"' EXIT
install -m755 "$exe" "$tmp"
mv -f "$tmp" "$bin/surco-beta"
install -m644 "$here/$app.svg" "$data/icons/hicolor/scalable/apps/$app.svg"
while IFS= read -r line; do
    case "$line" in
        Exec=*) printf 'Exec="%s/surco-beta"\n' "$bin" ;;
        *) printf '%s\n' "$line" ;;
    esac
done <"$here/$app.desktop" >"$data/applications/$app.desktop"
if command -v update-desktop-database >/dev/null; then update-desktop-database "$data/applications" >/dev/null 2>&1 || true; fi
echo 'Instalado Surco Beta en el menú de aplicaciones.'
