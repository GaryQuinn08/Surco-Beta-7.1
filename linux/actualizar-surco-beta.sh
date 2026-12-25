#!/bin/sh
# Actualiza únicamente el ejecutable del reproductor instalado para este usuario.
set -eu
umask 077
if [ "$(id -u)" -eq 0 ]; then
    echo 'Ejecuta esta actualización con tu usuario habitual, sin sudo.' >&2
    exit 1
fi
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd -P)
exe="$here/surco-beta"
bin="$HOME/.local/bin"
target="$bin/surco-beta"
[ -f "$exe" ] && [ ! -L "$exe" ] && [ -x "$exe" ] || { echo 'No se encontró el ejecutable nuevo junto al instalador.' >&2; exit 1; }
(cd "$here" && sha256sum --strict -c SHA256SUMS)
version=$("$exe" --version)
[ "$version" = 'Surco Beta 7.1 · revisión 2026-12-25' ] || { echo 'La revisión del archivo no coincide.' >&2; exit 1; }
[ -d "$bin" ] && [ -f "$target" ] && [ ! -L "$target" ] && [ -x "$target" ] || {
    echo 'No se encontró la instalación local de Surco Beta que se debe actualizar.' >&2
    exit 1
}
if cmp -s "$exe" "$target"; then
    echo "$version ya está instalada."
    exit 0
fi
# La copia de seguridad queda fuera de la configuración del reproductor.
backup=$(mktemp "$bin/surco-beta.anterior.XXXXXXXX")
if ! cp -p -- "$target" "$backup" || ! cmp -s "$target" "$backup"; then
    rm -f -- "$backup"
    echo 'No se pudo verificar la copia de seguridad. No se actualizó Surco.' >&2
    exit 1
fi
new=$(mktemp "$bin/.surco-beta.nuevo.XXXXXXXX")
trap 'rm -f -- "$new"' EXIT HUP INT TERM
install -m755 "$exe" "$new"
cmp -s "$exe" "$new"
# Sustitución atómica. No se modifican cuentas, bibliotecas ni lanzadores.
mv -fT -- "$new" "$target"
printf 'Instalada: %s\nRespaldo: %s\n' "$version" "$backup"
"$target" --version
printf '%s\n' 'Si Surco estaba abierto, ciérralo y vuelve a abrir Surco Beta Usuario Final.'
