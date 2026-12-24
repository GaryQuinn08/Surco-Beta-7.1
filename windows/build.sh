#!/bin/bash
# Cross-build from Linux with MinGW-w64, NSIS 3, Python/pip, curl, 7z, unzip and zstd.
set -euo pipefail
cd "$(dirname "$0")/.."
export W="$PWD/target/win-dist" Q="$PWD/target/win-dist/notices-cache"
dst="$W/package"
mkdir -p "$dst"/{server,licenses,runtime} "$W"/{notices,wheels} "$Q"
export CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=32 CARGO_PROFILE_RELEASE_LTO=false
triple=x86_64-pc-windows-gnu
rustup target add "$triple"
cargo build --release --locked --target "$triple" --features desktop --bin surco --bin surco-enlace -j 3
(cd windows && x86_64-w64-mingw32-windres -i surco.rc -O coff -o "$W/surco.o")
cargo rustc --locked --release --target "$triple" --features desktop --bin surco-beta -j 3 -- -C link-arg="$W/surco.o"
cargo tree --target "$triple" --locked --features desktop --prefix none --edges normal --no-dedupe >"$Q/tree"
cargo metadata --format-version 1 --features desktop --filter-platform "$triple" --locked >"$Q/metadata.json"
cp target/$triple/release/{surco,surco-beta,surco-enlace}.exe windows/{GUIA.txt,surco.ico} "$dst/"
cp windows/win_server.py android/pc/surco-telefono dedicated/surco_{catalog,users,import}.py dedicated/accounts.py "$dst/server/"
mkdir -p "$dst/scripts"
cp windows/*.ps1 "$dst/scripts/"
# Optional deployment-owned desktop OAuth client; never use a user's session JSON.
if [ -n "${SURCO_GOOGLE_DESKTOP_CLIENT:-}" ]; then cp "$SURCO_GOOGLE_DESKTOP_CLIENT" "$dst/google-desktop.json"; fi
# Pure Python dependencies prepared separately from linux/youtube-requirements.txt.
: "${SURCO_YOUTUBE_MODULES:?Set the directory containing the prepared Python modules}"
cp -a "$SURCO_YOUTUBE_MODULES" "$dst/yt6"
cp windows/sources.sha256 "$W/"
fetch(){ if ! test -f "$2"; then curl --retry 3 -fsSL "$1" -o "$2"; fi; }
fetch "https://www.python.org/ftp/python/3.13.17/python-3.13.17-embed-amd64.zip" "$W/python.zip"
echo 'https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-15-9880c3f7a5/mpv-dev-lgpl-x86_64-20261215-git-9880c3f7a5.7z' >"$W/mpv.url"
fetch "$(cat "$W/mpv.url")" "$W/mpv.7z"
vulkan=mingw-w64-ucrt-x86_64-vulkan-loader-1.4.317-2-any.pkg.tar.zst
fetch "https://repo.msys2.org/mingw/ucrt64/$vulkan" "$W/$vulkan"
(cd "$W" && sha256sum -c sources.sha256 && tar --zstd -xf "$vulkan" && 7z x -y -om3 mpv.7z)
cp "$W/ucrt64/bin/vulkan-1.dll" "$W/m3/libmpv-2.dll" "$dst/"
cp -a "$W/ucrt64/share/licenses/vulkan-loader" "$dst/licenses/"
unzip -oq "$W/python.zip" -d "$dst/runtime"
python3 -m pip download --no-deps --only-binary=:all: --platform win_amd64 --implementation cp --python-version 3.13 --abi cp313 --dest "$W/wheels" --require-hashes -r windows/requirements-win.txt
python3 -m pip download --only-binary=:all: --platform any --implementation py --python-version 3.13 --abi none --dest "$W/wheels" --require-hashes -r windows/requirements-http-win.txt
for wheel in "$W"/wheels/*.whl;do unzip -oq "$wheel" -d "$dst/runtime";done
printf 'python313.zip\r\n.\r\n' >"$dst/runtime/python313._pth"
fetch https://www.boost.org/LICENSE_1_0.txt "$W/notices/BSL.txt"
mpv=https://raw.githubusercontent.com/mpv-player/mpv/9880c3f7a5071cc4a7808b8f24e33cc14c63b93a
fetch "$mpv/Copyright" "$W/notices/mpv-Copyright"
fetch "$mpv/LICENSE.LGPL" "$W/notices/mpv-LGPL"
python3 windows/notices.py
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$dst/licenses/" || true
python3 - <<'PY'
from pathlib import Path
import os
w=Path(os.environ['W'])/'package'
lines=[]
for p in sorted(w.rglob('*'),key=lambda v:len(v.parts),reverse=True):
 if '__pycache__' in p.parts or p.suffix=='.pyc':continue
 name=str(p.relative_to(w)).replace('/','\\').replace('$','$$')
 if p.is_dir():lines.append('RMDir "$INSTDIR\\'+name+'"')
 else:lines.append('Delete "$INSTDIR\\'+name+'"')
(Path(os.environ['Q'])/'cleanup.nsh').write_text('\n'.join(lines)+'\n')
PY
makensis -V2 -DPACKAGE="$dst" -DCLEANUP="$Q/cleanup.nsh" -DOUTPUT="$W/Surco-Beta-7.1-Windows-x64.exe" windows/installer.nsi
