#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
case "${1:-}" in
    --help|-h) echo 'Uso: sh install-headless.sh [--manual|--auto|--systemd] CARPETA'; exit;;
    --auto) shift;;
    --systemd) systemctl --user show-environment >/dev/null; shift;;
esac
if [ -f "$here/../Cargo.toml" ]; then
    [ "$(id -u)" != 0 ] || { echo 'Instala sin sudo.';exit 1; }
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    (cd "$here/.." && CARGO_PROFILE_RELEASE_LTO=false cargo build --locked --release --features server --bin surco --bin surco-enlace --target-dir target)
    cp "$here/../target/release/surco" "$here/../target/release/surco-enlace" "$here/../android/pc/surco-telefono" "$here/instalar-beta.sh" "$here/surco-servidor" "$here/"*.py "$tmp/"
    sh "$tmp/instalar-beta.sh" "$@"
else
    exec sh "$here/instalar-beta.sh" "$@"
fi
