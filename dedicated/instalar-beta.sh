#!/bin/sh
set -eu
umask 077
[ "$(id -u)" != 0 ] || { echo 'Usa la cuenta del servidor, sin sudo.'; exit 1; }
mode=servidor
case "${1:-}" in --manual) mode=manual; shift;; --mixto) mode=mixto; shift;; esac
[ "$#" = 1 ] && [ -d "$1" ] || { echo 'Uso: sh instalar-beta.sh [--manual|--mixto] CARPETA'; exit 1; }
folder=$(CDPATH= cd -- "$1" && pwd -P)
cd "$(dirname "$0")"
python3 -I -c 'import fcntl,ssl,sys;sys.exit(sys.version_info<(3,9))'
command -v openssl >/dev/null
./surco --version >/dev/null
dir="$HOME/.local/lib/surco-beta/server"
mkdir -p "$dir" "$HOME/.local/bin"
stage=$(mktemp -d "$dir/.install.XXXXXX")
trap 'rm -rf "$stage"' EXIT
for file in surco surco-enlace surco-telefono surco-servidor modes.py accounts.py surco_catalog.py surco_import.py surco_users.py; do
    cp "$file" "$stage/$file"
    chmod 700 "$stage/$file"
done
sed "1c#!$(command -v python3)" surco-servidor >"$stage/surco-servidor"
for f in "$stage"/*; do mv -f "$f" "$dir/"; done
ln -sf "$dir/surco-servidor" "$HOME/.local/bin/surco-beta-servidor"
python3 -I "$dir/surco-servidor" "$mode" "$folder"
if [ "$mode" = servidor ] && command -v loginctl >/dev/null && systemctl --user is-enabled surco-beta-server.service >/dev/null 2>&1; then
    loginctl enable-linger "$(id -un)" 2>/dev/null || echo 'Para arrancar antes de iniciar sesión, habilita linger para tu usuario.'
fi
echo 'Estado: ~/.local/bin/surco-beta-servidor status'
