#!/bin/sh
set -eu
[ "$(id -u)" != 0 ] || { echo "Ejecuta el instalador sin sudo."; exit 1; }
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
mode=${1:-}
if [ -z "$mode" ]; then
    printf '%s\n' 'Surco Beta · Instalación para Linux' '1. Solo servidor (sin interfaz)' '2. Mixto (reproductor y servidor)' '3. Solo receptor (sin compartir)'
    printf 'Elige 1, 2 o 3: '
    read -r mode
fi
case "$mode" in
  1|servidor) mode=servidor;;
  2|mixto) mode=mixto;;
  3|receptor) mode=receptor;;
  *) echo 'Modo desconocido.'; exit 2;;
esac
if [ "$mode" != receptor ]; then
    music=${2:-}
    if [ -z "$music" ]; then printf 'Ruta completa de la carpeta que quieres compartir: '; read -r music; fi
    [ -n "$music" ] && [ -d "$music" ] && [ -r "$music" ] || { echo 'No se puede leer esa carpeta.';exit 2; }
    music=$(CDPATH= cd -- "$music" && pwd -P)
    [ "$music" != / ] && [ "$music" != "$HOME" ] || exit 2
fi
if [ "$mode" = servidor ]; then
    if [ -f "$here/../dedicated/install-headless.sh" ]; then exec sh "$here/../dedicated/install-headless.sh" "$music"; fi
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    tar -xzf "$here/Surco-Beta-Servidor-Linux-x86_64.tar.gz" -C "$tmp"
    sh "$tmp/Linux/instalar-beta.sh" "$music"
    exit
fi
if [ -f "$here/../Cargo.toml" ]; then
    sh "$here/instalar-escritorio.sh"
    ctl="$HOME/.local/lib/surco-beta/server/surco-servidor"
else
    command -v apt >/dev/null || { echo 'El escritorio requiere un sistema compatible con DEB. Puedes compilarlo desde las fuentes.';exit 1; }
    # GitHub normaliza el carácter ~ en los nombres de los archivos publicados.
    deb="$here/surco-beta_0.10.0.beta7.1+modos7_amd64.deb"
    if [ ! -f "$deb" ]; then
        deb="$here/surco-beta_0.10.0~beta7.1+modos7_amd64.deb"
    fi
    [ -f "$deb" ] || { echo 'No se encontró el DEB de Surco Beta 7.1 junto al selector. Descárgalo desde Releases.'; exit 1; }
    sudo apt install "$deb"
    ctl=/usr/lib/surco-beta/server/surco-servidor
fi
python3 -I "$ctl" "$mode" "${music:-}"
echo 'Abre Surco Beta y usa Servidores para gestionar el modo.'
