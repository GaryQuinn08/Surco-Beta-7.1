"""One short-lived process per Google action. Only library metadata goes to stdout."""
if "classify" not in globals():
    from music_filter import classify, clean_title
import base64
import hashlib
import hmac
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
import tempfile
import time
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import parse_qs, urlencode, urlsplit
from urllib.request import build_opener, HTTPRedirectHandler, Request
from urllib.error import HTTPError

ROOT = Path(os.getenv("XDG_CONFIG_HOME") or Path.home()/".config")/"surco-beta/google"
SESSION = ROOT/"session.json"
CLIENT = ROOT/"client.json"
SCOPE = "https://www.googleapis.com/auth/youtube.readonly"


RATE_SCOPE = "https://www.googleapis.com/auth/youtube.force-ssl"

class Problem(Exception):
    pass


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def save(path, data):
    ROOT.mkdir(parents=True, exist_ok=True, mode=0o700)
    ROOT.chmod(0o700)
    with tempfile.NamedTemporaryFile(dir=ROOT, mode="w", delete=False) as out:
        json.dump(data, out)
    os.replace(out.name, path)


def request(url, form=None, token=None, *, rate=False):
    req = Request(url, data=urlencode(form).encode() if form else None)
    if rate:
        req.method="POST"
    if token:
        req.add_header("Authorization", "Bearer " + token)
    try:
        with build_opener(NoRedirect).open(req, timeout=18) as response:
            if rate:
                if response.status!=204:
                    raise Problem("YouTube no confirmó el Me gusta.")
                return {}
            return json.load(response)
    except HTTPError as exc:
        body = exc.read(32768)
        if b"quotaExceeded" in body or exc.code == 429:
            raise Problem("Se alcanzó la cuota de YouTube. Intenta más tarde.")
        if b"accessNotConfigured" in body or b"SERVICE_DISABLED" in body:
            raise Problem("Activa YouTube Data API v3 en el proyecto y espera unos minutos.")
        if b"invalid_client" in body:
            raise Problem("Google rechazó el cliente. Selecciona otro JSON de escritorio.")
        if exc.code == 401 or b"invalid_grant" in body:
            raise Problem("La autorización venció. Vuelve a vincular Google en Cuenta.")
        if rate and exc.code == 403:
            raise Problem("YouTube no permitió guardar el Me gusta. Revisa los permisos de Google.")
        if exc.code == 403:
            raise Problem("Google denegó la lectura. Comprueba el canal, el permiso y los usuarios de prueba.")
        raise Problem("Google no pudo abrir la biblioteca. Revisa la cuenta y la disponibilidad de la lista.")


def select_client():
    try:
        command = ([sys.executable,"-I","-X","utf8",str(Path(sys.executable).resolve().parent.parent/"server/win_server.py"),"google"] if os.name=="nt" else
            ["/usr/bin/zenity", "--file-selection", "--title=Surco Beta · Selecciona el JSON de escritorio de Google", "--file-filter=*.json"])
        choice = subprocess.run(command, capture_output=True, text=True, encoding="utf8", timeout=180)
        if choice.returncode:
            raise Problem("Selección cancelada.")
        with open(choice.stdout.rstrip("\r\n")) as f:
            data = json.loads(f.read(65536))["installed"]
        if not re.fullmatch(r"[\w.-]+\.apps\.googleusercontent\.com", data["client_id"]):
            raise ValueError()
        return {k: data[k] for k in ("client_id", "client_secret") if k in data}
    except (ValueError, KeyError, TypeError, OSError):
        raise Problem("Elige el archivo JSON de un cliente OAuth de tipo Aplicación de escritorio.")


def exchange(client, previous=SCOPE, **fields):
    data = request("https://oauth2.googleapis.com/token", {**client, **fields})
    scopes=data.get("scope", previous)
    if SCOPE not in scopes.split():
        raise Problem("Falta el permiso de lectura de YouTube. Vuelve a vincular Google.")
    return dict(access=data["access_token"], refresh=data.get("refresh_token") or fields.get("refresh_token"),
                expires=time.time()+int(data["expires_in"]), client=client, scope=scopes)


def authorize(client, allow_rating=False):
    state, verifier = secrets.token_urlsafe(32), secrets.token_urlsafe(48)
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).decode().rstrip("=")
    result = []

    class Callback(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            url = urlsplit(self.path)
            args = parse_qs(url.query)
            if (self.headers.get("Host") != host or url.path != "/" or
                    not hmac.compare_digest(args.get("state", [""])[0].encode(), state.encode())):
                self.send_error(400)
                return
            try:
                if "error" in args or "code" not in args:
                    raise Problem("Acceso cancelado o rechazado. Revisa que tu correo sea usuario de prueba.")
                session = exchange(client, code=args["code"][0], code_verifier=verifier,
                                   grant_type="authorization_code", redirect_uri=redirect)
                if allow_rating and RATE_SCOPE not in session["scope"].split():
                    raise Problem("Falta permiso para guardar Me gusta. Se conserva tu conexión anterior.")
                save(SESSION, session)
                save(CLIENT,client)
                result.append(None)
                message = "Google vinculado. Regresa a Surco Beta para consultar tu biblioteca."
            except Exception as e:
                result.append(e)
                message = "No se completó la vinculación. Vuelve a Surco Beta para ver el motivo."
            self.send_response(200)
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.end_headers()
            self.wfile.write(message.encode())

    with HTTPServer(("127.0.0.1", 0), Callback) as server:
        host = "127.0.0.1:%d" % server.server_port
        redirect = "http://" + host + "/"
        url = "https://accounts.google.com/o/oauth2/v2/auth?" + urlencode(dict(
            client_id=client["client_id"], redirect_uri=redirect, response_type="code", scope=(SCOPE+" "+RATE_SCOPE if allow_rating else SCOPE),
            state=state, code_challenge=challenge, code_challenge_method="S256",
            access_type="offline", prompt="select_account consent"))
        if os.name=="nt":
            os.startfile(url)
        else:
            subprocess.Popen(["xdg-open", url], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        server.timeout = 1
        deadline = time.monotonic()+180
        while not result and time.monotonic() < deadline:
            server.handle_request()
        if not result:
            raise Problem("Se terminó el tiempo. Pulsa Vincular Google y completa el acceso en el navegador.")
        if result[0]:
            raise result[0]


CACHE = ROOT/"music-v7.json"
SHARED = (Path(sys.executable).resolve().parent.parent/"google-desktop.json") if os.name=="nt" else Path("/usr/lib/surco-beta/google-desktop.json")


def app_client():
    for path in (CLIENT, SHARED):
        if path.is_file():
            config = json.loads(path.read_text())
            data = config.get("installed", config)
            if re.fullmatch(r"[\w.-]+\.apps\.googleusercontent\.com", data.get("client_id","")):
                return {k:data[k] for k in ("client_id","client_secret") if k in data}
    raise Problem("Esta compilación no tiene un cliente de Google. Consulta la guía de distribución o configura tu cliente de escritorio.")


def library(mode, key, page):
    session = json.loads(SESSION.read_text())
    if session["expires"] < time.time()+60:
        if not session["refresh"]:
            raise Problem("Vuelve a vincular Google para renovar la sesión.")
        session = exchange(session["client"], previous=session.get("scope",SCOPE), grant_type="refresh_token", refresh_token=session["refresh"])
        save(SESSION, session)
    if mode=="like":
        if not re.fullmatch(r"[A-Za-z0-9_-]{11}",key):
            raise Problem("La canción no tiene un identificador válido.")
        if RATE_SCOPE not in session.get("scope","").split():
            return dict(mode="permission")
        request("https://youtube.googleapis.com/youtube/v3/videos/rate?"+urlencode(dict(id=key,rating="like")),
                token=session["access"],rate=True)
        CACHE.unlink(missing_ok=True)
        return dict(mode="liked",key=key)
    def api(endpoint, **params):
        return request("https://www.googleapis.com/youtube/v3/"+endpoint+"?"+urlencode(params),
                       token=session["access"])

    def pages(endpoint, **params):
        cursor = ""
        while True:
            data = api(endpoint, maxResults=50, **params, **({"pageToken":cursor} if cursor else {}))
            yield data.get("items", [])
            cursor = data.get("nextPageToken")
            if not cursor:
                break

    def songs(ids):
        if not ids:
            return []
        data = api("videos", part="snippet,contentDetails", id=",".join(ids))
        found = {v["id"]:row for v in data.get("items",[]) if (row:=classify(v))}
        return [found[i] for i in ids if i in found]

    def playlist(pid):
        for batch in pages("playlistItems", playlistId=pid, part="contentDetails",
                           fields="nextPageToken,items(contentDetails(videoId))"):
            ids = [x["contentDetails"]["videoId"] for x in batch if x.get("contentDetails",{}).get("videoId")]
            rows=songs(ids)
            if rows:
                yield rows

    if mode=="tracks":
        for rows in playlist(key):
            print(json.dumps(dict(batch=rows),ensure_ascii=False),flush=True)
        return dict(mode=mode,key=key)

    def lists():
        from concurrent.futures import ThreadPoolExecutor
        def sample(item):
            try:
                rows = next(playlist(item["id"]), [])
            except Problem as e:
                if "no pudo abrir" in str(e) or "denegó" in str(e):
                    return None
                raise
            if rows:
                return dict(id=item["id"], title=item["snippet"]["title"][:160], image=rows[0]["image"],
                            artist=rows[0]["artist"], music=True)
        output=[]
        with ThreadPoolExecutor(max_workers=3) as workers:
            for batch in pages("playlists", mine="true",part="snippet,contentDetails"):
                candidates=[i for i in batch if i["contentDetails"]["itemCount"] and clean_title(i["snippet"]["title"])]
                output.extend(item for item in workers.map(sample,candidates) if item)
        return output

    marker = hashlib.sha256((session["refresh"] or session["access"]).encode()).hexdigest()
    cache = {}
    if CACHE.exists():
        try:
            stored=json.loads(CACHE.read_text())
            if stored.get("owner")==marker:
                cache={k:v for k,v in stored["data"].items() if time.time()-v[0]<1800}
        except (ValueError, KeyError, TypeError):
            pass
    def cached(name, load):
        if name not in cache:
            cache[name]=[time.time(),load()]
            while len(cache)>10:
                del cache[next(iter(cache))]
            save(CACHE,dict(owner=marker,data=cache))
        return cache[name][1]

    def liked():
        return [song for batch in pages("videos",part="snippet,contentDetails",myRating="like")
                for video in batch if (song:=classify(video))]

    if mode=="lists":
        rows=cached("lists",lists)
    else:
        rows=cached("likes",liked)
        if mode in ("artists","albums","artist","album"):
            groups={}
            for row in rows:
                label=row["artist"] if mode.startswith("artist") else row["album"]
                if not label:
                    continue
                ident=hashlib.sha256((label.casefold()+("\n"+row["artist"].casefold() if mode.startswith("album") else "")).encode()).hexdigest()
                groups.setdefault(ident,[]).append(row)
            if mode in ("artist","album"):
                rows=groups.get(key,[])
            else:
                rows=[dict(id=ident,title=g[0]["artist" if mode=="artists" else "album"],
                           artist=(g[0]["artist"]+" · " if mode=="albums" else "")+str(len(g))+" pistas",
                           image=g[0]["image"],music=True) for ident,g in groups.items()]
                rows.sort(key=lambda x:x["title"].casefold())
    for i in range(0,len(rows),50):
        print(json.dumps(dict(batch=rows[i:i+50]),ensure_ascii=False),flush=True)
    return dict(mode=mode,key=key)


def run(mode, key="", page=""):
    if mode=="like" and not SESSION.exists():
        return dict(mode="permission")
    if mode=="enable-likes":
        authorize(app_client(),allow_rating=True)
        CACHE.unlink(missing_ok=True)
        return dict(mode="enabled")
    if mode=="disconnect":
        SESSION.unlink(missing_ok=True)
        CACHE.unlink(missing_ok=True)
        return dict(mode=mode)
    if mode in ("link","choose"):
        authorize(select_client() if mode=="choose" else app_client())
        CACHE.unlink(missing_ok=True)
        mode="likes"
    if mode=="reload":
        CACHE.unlink(missing_ok=True)
        mode=key or "likes"
        key=page
    return library(mode,key,page)


if __name__ == "__main__":
    try:
        print(json.dumps(run(*sys.argv[1:])))
    except Problem as e:
        print(json.dumps(dict(error=str(e))))
    except OSError:
        print(json.dumps(dict(error="Comprueba Internet, el navegador y los permisos de archivos de Surco Beta.")))
    except Exception:
        print(json.dumps(dict(error="No se pudo leer la respuesta. Vuelve a vincular Google desde Cuenta.")))
