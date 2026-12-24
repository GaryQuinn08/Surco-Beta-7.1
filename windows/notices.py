from pathlib import Path
import shutil, os, re, json

w = Path(os.environ["W"])
q = Path(os.environ["Q"])
dest = w / "package"
meta = json.load(open(q / "metadata.json"))
selected = {
    (x.split()[0], x.split()[1][1:]) for x in (q / "tree").read_text().splitlines()
}
text = [
    "Surco Beta para Windows x64 · 7.1",
    "Referencias y licencias de los componentes distribuidos",
    "",
    "Motor de audio libmpv, compilación LGPL de zhongfly",
    (w / "mpv.url").read_text(),
    "https://github.com/mpv-player/mpv/tree/9880c3f7a5071cc4a7808b8f24e33cc14c63b93a",
    "https://github.com/zhongfly/mpv-winbuild/actions/runs/49621983586",
    "https://github.com/zhongfly/mpv-winbuild",
    "La biblioteca libmpv-2.dll se distribuye sin cambios y puede sustituirse por otra compatible.",
    "Python 3.13.17 · https://www.python.org/ftp/python/3.13.17/",
    "Las licencias de Python y sus paquetes se incluyen en runtime.",
    "Cargador de Vulkan · https://github.com/KhronosGroup/Vulkan-Loader · licencia en licenses/vulkan-loader.",
    "",
]
for x in (w / "notices").glob("mpv*"):
    shutil.copyfile(x, dest / "licenses" / x.name)
linux = Path("windows/fallback-licenses")
for a in meta["packages"]:
    if not a["source"] or (a["name"], a["version"]) not in selected:
        continue
    root = Path(a["manifest_path"]).parent
    files = [
        f
        for f in root.iterdir()
        if f.is_file()
        and re.match("(?i)(COPYING|LICENSE|LICENCE|UNLICENSE|COPYRIGHT|NOTICE)", f.name)
    ]
    if (linux / root.name).exists():
        files = list((linux / root.name).glob("*"))
    if a["name"] == "clipboard-win":
        files = [w / "notices/BSL.txt"]
    assert files, root.name
    text.append(root.name + " · " + str(a["license"] or a["license_file"]))
    for f in files:
        if f.is_file():
            text.extend([f.name, f.read_text(errors="replace")])
if (linux / "Rust-COPYRIGHT-library.html").exists():
    shutil.copyfile(
        linux / "Rust-COPYRIGHT-library.html",
        dest / "licenses" / "Rust-COPYRIGHT-library.html",
    )
(dest / "TERCEROS.txt").write_text("\n".join(text), encoding="utf-8-sig")
