#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications"
install -m755 surco-enlace "$HOME/.local/bin/surco-enlace"
install -m755 surco-telefono "$HOME/.local/bin/surco-telefono"
if [ -x ./surco ] && [ ! -x "$HOME/.local/bin/surco" ]
then
 install -m755 surco "$HOME/.local/bin/surco"
fi
test -x "$HOME/.local/bin/surco"
cat > "$HOME/.local/share/applications/com.surco.Telefono.desktop" <<EOF
[Desktop Entry]
Name=Surco · Conectar teléfono
Comment=Compartir mi música con Surco para Android
Exec="$HOME/.local/bin/surco-telefono"
Icon=com.surco.Desktop
Type=Application
Terminal=false
Categories=AudioVideo;Audio;Player;
EOF
