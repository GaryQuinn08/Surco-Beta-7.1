#!/bin/sh
# Download the current x86-64 player directly from Spotify for this user.
set -eu
[ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ] && [ "$(id -u)" != 0 ] || {
    echo 'Usa una cuenta normal en Linux x86-64, sin sudo.' >&2; exit 1;
}
umask 077
dir="$HOME/.local/lib/surco-beta"
mkdir -p "$dir"
tmp=$(mktemp -d "$dir/.soloist-XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --max-time 180 --retry 2 -o "$tmp/release.tar.gz" https://soloist-builds.spotifycdn.com/soloist_release_x86_64.tar.gz
tar -xzf "$tmp/release.tar.gz" -C "$tmp" --no-same-owner soloist THIRD_PARTY_LICENSES.txt
test -f "$tmp/soloist" && test ! -L "$tmp/soloist"
chmod 700 "$tmp/soloist"
"$tmp/soloist" --version
mv "$tmp/THIRD_PARTY_LICENSES.txt" "$dir/SOLOIST-LICENSES.txt"
mv "$tmp/soloist" "$dir/soloist"
echo 'Spotify Soloist está listo. Abre Plataformas → Spotify Premium en Surco Beta.'
