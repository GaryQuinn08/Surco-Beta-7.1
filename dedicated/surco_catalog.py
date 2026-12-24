"""Surco catalog. Both destinations resolve the provider ID and license themselves."""

import concurrent.futures
import hashlib
import html
import json
import os
import re
import shutil
import sys
import tempfile
from pathlib import Path
from urllib import error, parse, request

LIMIT = 256 * 1024 * 1024
UA = "SurcoMusic/0.7 (personal Linux music player; Wikimedia Commons audio)"


class Failure(Exception):
    pass


def clean(v):
    if isinstance(v, list):
        v = ", ".join(str(x) for x in v[:3])
    v = re.sub("<[^>]*>", " ", str(v or ""))
    return " ".join(html.unescape(v).split())[:180]


def safe(url):
    u = parse.urlsplit(url)
    h = u.hostname or ""
    if (
        u.scheme != "https"
        or u.username is not None
        or u.port not in (443, None)
        or not (
            h
            in (
                "commons.wikimedia.org",
                "upload.wikimedia.org",
                "archive.org",
                "api.jamendo.com",
                "api.openverse.org",
            )
            or h.endswith((".archive.org", ".storage.jamendo.com", ".jamendo.com"))
        )
    ):
        raise Failure("La fuente no ofrece un enlace seguro.")
    return url


class Redirect(request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return super().redirect_request(req, fp, code, msg, headers, safe(newurl))


def fetch(url):
    return request.build_opener(Redirect).open(
        request.Request(
            safe(url), headers={"User-Agent": UA, "Accept-Encoding": "identity"}
        ),
        timeout=15,
    )


def api(url, **kw):
    if kw:
        url += "?" + parse.urlencode(kw)
    with fetch(url) as r:
        return json.loads(r.read(8 * 1024 * 1024))


def license_name(url):
    m = re.fullmatch(
        r"https?://creativecommons\.org/(?:licenses/(by(?:-nc)?(?:-sa|-nd)?)/([1-4]\.0)(?:/[^/?#]+)?|publicdomain/(zero|mark)/1\.0|licenses/publicdomain)/?",
        url or "",
        re.IGNORECASE,
    )
    if not m:
        return ""
    if m[1]:
        return "CC " + m[1].upper() + " " + m[2]
    return "CC0" if m[3] == "zero" else "Dominio público"


def entry(
    provider,
    ref,
    title,
    artist,
    album,
    url,
    source,
    license,
    lic_url,
    ext,
    size=0,
    cover="",
    seconds=0,
):
    if (
        not license
        or not title
        or not url
        or ext not in ("mp3", "ogg", "flac", "wav", "opus", "m4a")
    ):
        return
    if size > LIMIT or size < 0:
        return
    return dict(
        provider=provider,
        ref=ref,
        title=clean(title),
        artist=clean(artist) or provider,
        album=clean(album) or provider,
        url=safe(url),
        source=source,
        license=license,
        lic_url=lic_url,
        ext=ext,
        size=size,
        cover=cover,
        seconds=seconds,
    )


def commons(q=None, ref=None):
    args = dict(
        action="query",
        format="json",
        prop="imageinfo",
        iiprop="url|extmetadata|mime|size|mediatype",
    )
    if ref:
        if not re.fullmatch(r"[0-9]{1,12}", ref):
            raise Failure("Referencia incorrecta.")
        args["pageids"] = ref
    else:
        args.update(
            generator="search",
            gsrsearch=q + " filetype:audio",
            gsrnamespace=6,
            gsrlimit=18,
        )
    data = api("https://commons.wikimedia.org/w/api.php", **args)
    if not ref and data.get("error"):
        alt = api(
            "https://api.openverse.org/v1/audio/",
            q=q,
            source="wikimedia_audio",
            page_size=16,
        )
        titles = [
            "File:" + parse.unquote(parse.urlsplit(x["url"]).path.split("/")[-1])
            for x in alt.get("results", [])
            if x.get("source") == "wikimedia_audio"
        ]
        if not titles:
            return []
        data = api(
            "https://commons.wikimedia.org/w/api.php",
            action="query",
            format="json",
            prop="imageinfo",
            iiprop=args["iiprop"],
            titles="|".join(titles),
        )
    if data.get("error"):
        raise Failure("Wikimedia está ocupado. Intenta de nuevo.")
    out = []
    for x in sorted(
        data.get("query", {}).get("pages", {}).values(), key=lambda v: v.get("index", 0)
    ):
        if x.get("ns") != 6 or not x.get("imageinfo"):
            continue
        info = x["imageinfo"][0]
        if info.get("mediatype") not in ("AUDIO", "MULTIMEDIA") or info.get(
            "mime", ""
        ).startswith("video/"):
            continue

        def val(k):
            return clean(info.get("extmetadata", {}).get(k, {}).get("value", ""))

        lic = val("LicenseUrl")
        short = val("LicenseShortName")
        label = license_name(lic) or {
            "Public domain": "Dominio público",
            "CC0": "CC0",
        }.get(short)
        page = str(x["pageid"])
        ext = x["title"].rsplit(".", 1)[-1].lower()
        if ext == "oga":
            ext = "ogg"
        if parse.urlsplit(info["url"]).hostname != "upload.wikimedia.org":
            continue
        item = entry(
            "Wikimedia",
            page,
            val("ObjectName") or x["title"][5:].rsplit(".", 1)[0],
            val("Artist") or val("Credit"),
            "Wikimedia Commons",
            info["url"],
            "https://commons.wikimedia.org/?curid=" + page,
            label,
            lic,
            ext,
            int(info["size"]),
        )
        if item:
            out.append(item)
    return out


def archive_album(ident, requested=None):
    if not re.fullmatch(r"[a-zA-Z0-9_.-]{1,100}", ident) or ident in (".", ".."):
        return []
    d = api("https://archive.org/metadata/" + ident)
    m = d.get("metadata", {})
    if (
        m.get("mediatype") != "audio"
        or m.get("access-restricted-item")
        or m.get("noindex")
        or d.get("is_dark")
    ):
        return []
    lic = m.get("licenseurl", "")
    if not isinstance(lic, str) or not license_name(lic):
        return []
    out = []
    seen = set()
    files = sorted(
        d.get("files", []),
        key=lambda f: not str(f.get("name", "")).lower().endswith(".mp3"),
    )
    for f in files:
        name = f.get("name", "")
        if not name or f.get("private") or len(name) > 420 or ".." in name.split("/"):
            continue
        ext = name.rsplit(".", 1)[-1].lower()
        ref = ident + ":" + hashlib.sha256(name.encode()).hexdigest()
        if requested and requested != ref:
            continue
        title = clean(f.get("title") or name.rsplit(".", 1)[0].replace("_", " "))
        if title in seen:
            continue
        try:
            size = int(f["size"])
            seconds = int(float(f.get("length", 0) or 0))
        except (ValueError, TypeError, KeyError):
            continue
        url = (
            "https://archive.org/download/" + ident + "/" + parse.quote(name, safe="/")
        )
        item = entry(
            "Internet Archive",
            ref,
            title,
            f.get("artist") or m.get("creator"),
            m.get("title"),
            url,
            "https://archive.org/details/" + ident,
            license_name(lic),
            lic,
            ext,
            size,
            seconds=max(0, seconds),
        )
        if item:
            out.append(item)
            seen.add(title)
        if len(out) == 12:
            break
    return out


def archive(q):
    query = (
        "mediatype:audio AND (title:("
        + q
        + ") OR creator:("
        + q
        + ")) AND licenseurl:(*creativecommons.org*) AND format:(VBR OR MP3)"
    )
    d = api(
        "https://archive.org/advancedsearch.php",
        **{
            "q": query,
            "fl[]": "identifier,title,creator,licenseurl",
            "rows": 6,
            "sort[]": "downloads desc",
            "output": "json",
        },
    )
    ids = [
        a["identifier"]
        for a in d["response"]["docs"]
        if license_name(a.get("licenseurl", ""))
    ][:4]

    def get(i):
        try:
            return archive_album(i)
        except Exception:
            return []

    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        albums = list(pool.map(get, ids))
    return [album[i] for i in range(12) for album in albums if len(album) > i][:32]


def jamendo(client, q=None, ref=None):
    if not re.fullmatch("[A-Za-z0-9_-]{4,80}", client):
        raise Failure("Introduce tu identificador de cliente de Jamendo.")
    args = dict(client_id=client, format="json", limit=24, audioformat="mp32")
    if ref:
        if not re.fullmatch("[0-9]{1,16}", ref):
            raise Failure("Referencia incorrecta.")
        args.update(id=ref)
    else:
        args.update(search=q)
    d = api("https://api.jamendo.com/v3.0/tracks/", **args)
    if d.get("headers", {}).get("status") != "success":
        raise Failure("Jamendo no aceptó la consulta. Revisa tu identificador.")
    out = []
    for x in d["results"]:
        if x.get("audiodownload_allowed") is not True or not x.get("audiodownload"):
            continue
        lic = x.get("license_ccurl", "")
        item = entry(
            "Jamendo",
            str(x["id"]),
            x["name"],
            x["artist_name"],
            x["album_name"],
            x["audiodownload"],
            "https://www.jamendo.com/track/" + str(x["id"]),
            license_name(lic),
            lic,
            "mp3",
            cover=x.get("album_image", ""),
            seconds=int(x.get("duration") or 0),
        )
        if item:
            out.append(item)
    return out


def resolve(req):
    provider, ref = req["provider"], req["ref"]
    if provider == "Wikimedia":
        items = commons(ref=ref)
    elif provider == "Internet Archive":
        items = archive_album(ref.partition(":")[0], ref)
    elif provider == "Jamendo":
        items = jamendo(req.get("client", ""), ref=ref)
    else:
        raise Failure("Fuente no admitida.")
    for item in items:
        if item["ref"] == ref:
            return item
    raise Failure("La fuente ya no ofrece esta pista con permiso de descarga.")


def search(req):
    raw = req["q"].strip()
    if raw.startswith(("https://", "http://")):
        u = parse.urlsplit(raw)
        if u.hostname == "archive.org" and u.path.startswith("/details/"):
            return archive_album(u.path.split("/")[2])
        if u.hostname == "commons.wikimedia.org" and "curid" in parse.parse_qs(u.query):
            return commons(ref=parse.parse_qs(u.query)["curid"][0])
        if u.hostname in ("jamendo.com", "www.jamendo.com") and u.path.startswith(
            "/track/"
        ):
            return jamendo(req.get("client", ""), ref=u.path.split("/")[2])
        raise Failure(
            "Usa un enlace de la ficha de Internet Archive, Wikimedia o Jamendo. Para YouTube pulsa YouTube ↗."
        )
    q = " ".join(re.sub(r"[^\w áéíóúüñ-]", " ", req["q"], flags=re.UNICODE).split())[
        :90
    ]
    if len(q) < 2:
        raise Failure("Escribe al menos dos caracteres.")
    p = req.get("provider")
    if p == "Wikimedia":
        return commons(q)
    if p == "Internet Archive":
        return archive(q)
    if p == "Jamendo":
        return jamendo(req.get("client", ""), q)
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        parts = [pool.submit(f, q) for f in (commons, archive)]
        result = []
        errors = 0
        for f in parts:
            try:
                result.append(f.result())
            except Exception:
                errors += 1
        if errors == 2:
            raise Failure("No se pudo consultar el catálogo. Revisa Internet.")
        return [a[i] for i in range(32) for a in result if len(a) > i][:40]


def identify(req):
    return hashlib.sha256((req["provider"] + ":" + req["ref"]).encode()).hexdigest()


def tag(path, x):
    # Preserve original media and embedded covers, filling absent text fields only.
    if "-ND" in x["license"]:
        return
    try:
        import mutagen

        f = mutagen.File(path, easy=True)
        if f is None or x["ext"] == "wav":
            return
        if f.tags is None:
            f.add_tags()
        for field in ("title", "artist", "album"):
            if not f.get(field):
                f[field] = [x[field]]
        f.save()
    except Exception:
        pass


def save(req, folder):
    base = Path(folder).resolve()
    if not base.is_dir() or base in (Path("/"), Path.home()):
        raise Failure("Elige una carpeta de música con permiso de escritura.")
    dest = base / "Surco Beta"
    dest.mkdir(exist_ok=True)
    if dest.is_symlink() or dest.resolve().parent != base:
        raise Failure("Carpeta de destino no válida.")
    target = dest / identify(req)

    def already_saved():
        return (
            target.is_dir()
            and not target.is_symlink()
            and (target / "origen.json").is_file()
            and any(
                p.is_file()
                and not p.is_symlink()
                and p.suffix.lower()
                in (".mp3", ".m4a", ".flac", ".ogg", ".opus", ".wav")
                for p in target.iterdir()
            )
        )

    if already_saved():
        return "exists"
    x = resolve(req)
    if req.get("license") and req["license"] != x["license"]:
        raise Failure("La licencia cambió. Repite la búsqueda.")
    if shutil.disk_usage(dest).free < (x["size"] or 8 * 1024 * 1024) + 5 * 1024 * 1024:
        raise Failure("No hay espacio suficiente.")
    with tempfile.TemporaryDirectory(prefix=".surco-", dir=dest) as temp:
        tmp = Path(temp)
        partial = tmp / "audio.part"
        with fetch(x["url"]) as res, partial.open("xb") as f:
            if res.status != 200:
                raise Failure("La fuente no entregó el archivo completo.")
            n = int(res.headers.get("Content-Length") or 0)
            if n > LIMIT or (n and x["size"] and n != x["size"]):
                raise Failure("El archivo cambió de tamaño. Repite la búsqueda.")
            total = 0
            while block := res.read(128 * 1024):
                total += len(block)
                if total > LIMIT:
                    raise Failure("El archivo supera el límite de 256 MB.")
                f.write(block)
            if total < 256 or (n and n != total) or (x["size"] and total != x["size"]):
                raise Failure("El archivo llegó incompleto.")
            f.flush()
            os.fsync(f.fileno())
        with partial.open("rb") as f:
            h = f.read(48)
        valid = {
            "ogg": h.startswith(b"OggS"),
            "opus": h.startswith(b"OggS"),
            "mp3": h.startswith(b"ID3") or (h[0] == 255 and h[1] & 224 == 224),
            "flac": h.startswith(b"fLaC"),
            "wav": h[:4] == b"RIFF" and h[8:12] == b"WAVE",
            "m4a": h[4:8] == b"ftyp",
        }
        if not valid.get(x["ext"]):
            raise Failure("La fuente no entregó audio válido.")
        title = re.sub(r"[^\w .()-]", "_", x["title"])[:55].strip(". ") or "Pista"
        track = tmp / (title + "." + x["ext"])
        partial.rename(track)
        tag(track, x)
        if x["cover"] and not "-ND" in x["license"]:
            try:
                with fetch(x["cover"]) as res:
                    cover = res.read(4 * 1024 * 1024 + 1)
                if len(cover) <= 4 * 1024 * 1024 and cover.startswith(
                    (b"\xff\xd8\xff", b"\x89PNG")
                ):
                    (tmp / "cover.jpg").write_bytes(cover)
            except Exception:
                pass
        (tmp / "origen.json").write_text(
            json.dumps(
                {
                    k: x[k]
                    for k in (
                        "provider",
                        "ref",
                        "source",
                        "title",
                        "artist",
                        "album",
                        "license",
                        "lic_url",
                    )
                },
                ensure_ascii=False,
                indent=2,
            )
        )
        if target.exists():
            if already_saved():
                return "exists"
            # Restore missing audio without overwriting existing artwork or metadata.
            if (
                target.is_dir()
                and not target.is_symlink()
                and (target / "origen.json").is_file()
            ):
                old = json.loads((target / "origen.json").read_bytes())
                if (
                    old.get("provider") == x["provider"]
                    and old.get("ref") == x["ref"]
                    and old.get("license") == x["license"]
                ):
                    os.link(track, target / track.name)
                    return "saved"
            raise Failure("Ya existe una carpeta con ese identificador.")
        tmp.rename(target)
    return "saved"


def refresh_shared_folder(folder):
    """Notify this user's desktop server only if it already shares this folder."""
    import http.client
    import ssl

    root = Path(os.environ["LOCALAPPDATA"]) / "SurcoBeta" / "servidor" if os.name=="nt" else Path.home() / ".config/surco-beta"
    profile = json.loads((root / "profile.json").read_bytes())
    if (
        profile["name"] != "PC"
        or Path(profile["folder"]).resolve() != Path(folder).resolve()
    ):
        return
    state = json.loads((root / "state.json").read_bytes())
    cookie = (
        "__Host-surco="
        + hashlib.sha256(
            b"surco-session-v1\0" + profile["password"].encode()
        ).hexdigest()
    )
    conn = http.client.HTTPSConnection(
        "127.0.0.1",
        state["port"],
        context=ssl.create_default_context(cafile=str(root / "pc.pem")),
        timeout=8,
    )
    try:
        conn.request(
            "POST",
            "/api/rescan",
            "{}",
            {"Cookie": cookie, "Content-Type": "application/json"},
        )
        response = conn.getresponse()
        while response.read(65536):
            pass
        return response.status
    finally:
        conn.close()


def execute(req):
    try:
        if req["action"] == "search":
            return {"items": search(req)}
        if req["action"] == "save":
            status = save(req, req["folder"])
            if req.get("desktop"):
                try:
                    refresh_shared_folder(req["folder"])
                except Exception:
                    pass  # Offline playback is independent of the Linux service.
            return {"status": status}
        raise Failure("Acción desconocida.")
    except Failure as e:
        return {"error": str(e)}
    except PermissionError:
        return {"error": "No hay permiso para guardar en esa carpeta."}
    except error.HTTPError as e:
        return {"error": f"La fuente no está disponible en este momento ({e.code})."}
    except Exception:
        return {
            "error": "No se pudo completar la operación. Revisa la conexión o el espacio disponible."
        }


if __name__ == "__main__":
    print(json.dumps(execute(json.load(sys.stdin))))
