#!/data/data/com.termux/files/usr/bin/bash
set -eu
cd "$(dirname "$0")"
umask 077
lib="$HOME/.local/lib/surco-beta/server"
for cmd in python openssl qrencode; do
    command -v "$cmd" >/dev/null || { echo "Instala las dependencias con pkg install python openssl-tool libqrencode"; exit 1; }
done
[ "$(uname -m)" = aarch64 ] || { echo 'Necesitas Android ARM64 con Termux de 64 bits.'; exit 1; }
[ -d "${1:-/sdcard/Music}" ] && [ -r "${1:-/sdcard/Music}" ] || { echo 'Revisa el permiso de almacenamiento y la carpeta de música.'; exit 1; }
mkdir -p "$lib" "$HOME/.termux/boot"
if test -f "$HOME/.config/surco-beta/profile.json" && test -x "$lib/surco-servidor"; then "$lib/surco-servidor" stop; fi
for name in surco surco-enlace surco-telefono surco_catalog.py surco_import.py surco_users.py accounts.py modes.py; do install -m 700 "$name" "$lib/$name"; done
if ! PYTHONPATH="$lib/vendor" python -c 'import mutagen' 2>/dev/null; then
    python -m pip install --disable-pip-version-check --no-input --target="$lib/vendor" mutagen==1.47.0 || echo "Se conservarán las etiquetas originales."
fi
sed "1c#!$PREFIX/bin/python" surco-servidor >"$lib/surco-servidor"
chmod 700 "$lib/surco-servidor"
ln -sf "$lib/surco-servidor" "$PREFIX/bin/surco-beta-servidor"
surco-beta-servidor setup "${1:-/sdcard/Music}" Termux
cat >"$HOME/.termux/boot/61-surco-beta" <<'BOOT'
#!/data/data/com.termux/files/usr/bin/bash
export PATH=/data/data/com.termux/files/usr/bin:$PATH
termux-wake-lock
surco-beta-servidor start
BOOT
chmod 700 "$HOME/.termux/boot/61-surco-beta"
bash "$HOME/.termux/boot/61-surco-beta"
