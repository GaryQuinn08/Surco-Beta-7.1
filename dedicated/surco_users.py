"""Per-server invitations. Only this bridge holds the Rust server session."""

import hashlib
import hmac
import http.client
import json
import os
import re
import secrets
import shutil
import tempfile
import threading
import time
from pathlib import Path
from urllib.parse import unquote

PERMISSIONS = ("download", "upload", "jam")
AUDIO = r"(?:mp3|flac|wav|ogg|opus|m4a)"
UPLOAD = re.compile(r"/api/upload/(" + AUDIO + r")")
MAX_FILE = 256 * 1024 * 1024


def reply(conn, status, payload=None, **headers):
    body = b"" if payload is None else json.dumps(payload).encode()
    conn.send_response(status)
    for name, value in headers.items():
        conn.send_header(name, value)
    conn.send_header("Cache-Control", "no-store")
    conn.send_header("Content-Type", "application/json")
    conn.send_header("Content-Length", str(len(body)))
    conn.end_headers()
    if body:
        conn.wfile.write(body)


def digest(secret):
    return hashlib.sha256(secret.encode()).hexdigest()


class Users:
    def __init__(self, profile, port, owner_key):
        self.port = port
        self.source = profile["name"]
        self.folder = Path(profile["folder"])
        self.path = Path(profile["directory"]) / "users.json"
        self.owner_key = owner_key.encode()
        self.access = self.path.with_name("access.json")
        self.root_cookie = "__Host-surco=" + digest(
            "surco-session-v1\0" + profile["password"]
        )
        self.lock = threading.RLock()
        self.upload_lock = threading.Lock()
        self.seen = {}
        self.room = None
        self.data = (
            json.loads(self.path.read_bytes())
            if self.path.exists()
            else {"revision": 0, "users": {}}
        )
        self.index()

    def index(self):
        self.sessions = {}
        for uid, row in self.data["users"].items():
            cookie = (
                "__Host-surco="
                + hmac.new(
                    self.owner_key, ("guest-v1:" + row["hash"]).encode(), "sha256"
                ).hexdigest()
            )
            self.sessions[cookie] = uid

    def commit(self, users):
        data = {"revision": self.data["revision"] + 1, "users": users}
        tmp = self.path.with_suffix("." + secrets.token_hex(10) + ".tmp")
        try:
            with tmp.open("x") as out:
                os.chmod(tmp, 0o600)
                json.dump(data, out)
                out.flush()
                os.fsync(out.fileno())
            tmp.replace(self.path)
        finally:
            tmp.unlink(missing_ok=True)
        self.data = data
        self.index()

    def list_users(self):
        now = time.monotonic()
        return dict(
            revision=self.data["revision"],
            users=[
                dict(
                    id=i,
                    name=u["name"],
                    online=now - self.seen.get(i, -1000) < 65,
                    **{k: u[k] for k in PERMISSIONS},
                )
                for i, u in self.data["users"].items()
            ],
        )

    def manage(self, data):
        with self.lock:
            op = data.get("op")
            if op == "list":
                return 200, self.list_users()
            if data.get("revision") != self.data["revision"]:
                return 409, {"error": "La lista cambió. Actualízala antes de guardar."}
            users = self.data["users"].copy()
            uid = data.get("id")
            if op == "create":
                if len(users) >= 100:
                    return 400, {"error": "El servidor admite hasta 100 usuarios."}
                uid = secrets.token_hex(12)
            elif not isinstance(uid, str) or uid not in users:
                return 404, {"error": "No se encontró el usuario."}
            if op in ("create", "edit"):
                name = data.get("name")
                if (
                    not isinstance(name, str)
                    or not 1 <= len(name.strip()) <= 32
                    or not name.isprintable()
                    or any(type(data.get(k)) is not bool for k in PERMISSIONS)
                ):
                    return 400, {"error": "Revisa el nombre y los permisos."}
                name = name.strip()
                if any(
                    k != uid and u["name"].casefold() == name.casefold()
                    for k, u in users.items()
                ):
                    return 409, {"error": "Ya existe ese nombre en este servidor."}
                users[uid] = dict(
                    users.get(uid, {}), name=name, **{k: data[k] for k in PERMISSIONS}
                )
            elif op == "revoke":
                del users[uid]
            elif op != "renew":
                return 400, {}
            password = None
            if op in ("renew", "create"):
                password = secrets.token_hex(24)
                users[uid] = dict(users[uid], hash=digest(password))
            self.commit(users)
            if op != "edit":
                self.seen.pop(uid, None)
            if (
                self.room
                and self.room[0] == uid
                and (op != "edit" or not users[uid]["jam"])
            ):
                self.room = None
            result = self.list_users()
            if password:
                result.update(password=password, name=users[uid]["name"])
            return 200, result

    def allowed(self, cookie, permission=None):
        with self.lock:
            uid = self.sessions.get(cookie)
            if not uid:
                return False
            return permission is None or self.data["users"][uid][permission]

    def jam(self, uid, data):
        with self.lock:
            if uid != "owner" and not self.data["users"].get(uid, {}).get("jam"):
                return 403, {}
            if self.room and time.monotonic() > self.room[3]:
                self.room = None
            op = data.get("op")
            if op == "publish":
                code = data.get("code")
                if not isinstance(code, str) or not re.fullmatch(
                    r"surco1-[A-Za-z0-9_-]{1,4096}", code
                ):
                    return 400, {}
                if self.room and self.room[0] != uid:
                    return 409, {
                        "error": "Ya hay una Jam anunciada. Puedes unirte a ella."
                    }
                name = (
                    "Administrador"
                    if uid == "owner"
                    else self.data["users"][uid]["name"]
                )
                self.room = (uid, name, code, time.monotonic() + 180)
                return 200, {"published": True}
            if op == "clear" and self.room and uid in ("owner", self.room[0]):
                self.room = None
            if not self.room:
                return 200, {}
            if self.room[0] == uid:
                return 200, {"mine": True}
            return 200, {"name": self.room[1], "code": self.room[2]}

    def route(self, conn, post, size):
        # Return (upstream path, cookie, body, guest cookie, permission), or reply here.
        path = conn.path
        cookie = conn.headers.get("Cookie", "")
        upload = UPLOAD.fullmatch(path)
        if len(conn.headers.get_all("Cookie", [])) > 1 or conn.headers.get(
            "Transfer-Encoding"
        ):
            return reply(conn, 400)
        if upload:
            if not post or not self.allowed(cookie, "upload"):
                # Finish small in-flight writes so the client can read the 403
                # before TLS closes. Never receive an entire large denied file.
                if post and 0 < size <= 65536:
                    conn.rfile.read(size)
                return reply(conn, 403)
            return self.upload(conn, cookie, size, upload[1])
        raw = conn.rfile.read(size) if post else None
        try:
            data = json.loads(raw) if post else {}
            if not isinstance(data, dict):
                raise ValueError()
        except (ValueError, UnicodeError):
            return reply(conn, 400)
        local_only = getattr(getattr(conn,"server",None),"account_only",False)
        if path == "/api/login":
            pw = data.get("password")
            if not isinstance(pw, str):
                return reply(conn, 400)
            if re.fullmatch("[a-f0-9]{48}", pw):
                hashed = digest(pw)
                if self.access.is_file():
                    verifier = json.loads(self.access.read_bytes())["verifier"]
                    if secrets.compare_digest(hashed, verifier):
                        session = hmac.new(self.owner_key, ("access-v1:"+verifier).encode(), "sha256").hexdigest()
                        return reply(conn, 204, **{"Set-Cookie":"__Host-surco="+session+"; Path=/; Secure; HttpOnly; SameSite=Strict", "X-Surco-Source":self.source})
                if local_only: return reply(conn,401)
                with self.lock:
                    for key, uid in self.sessions.items():
                        if secrets.compare_digest(
                            self.data["users"][uid]["hash"], hashed
                        ):
                            self.seen[uid] = time.monotonic()
                            return reply(
                                conn,
                                204,
                                **{
                                    "Set-Cookie": key
                                    + "; Path=/; Secure; HttpOnly; SameSite=Strict",
                                    "X-Surco-Source": self.source,
                                    "X-Surco-Guest": "1",
                                },
                            )
            if local_only: return reply(conn,401)
            return path, "", raw, None, None
        owner = secrets.compare_digest(cookie.encode(), self.root_cookie.encode())
        admin = (
            owner
            and isinstance(data.get("owner"), str)
            and secrets.compare_digest(data["owner"].encode(), self.owner_key)
        )
        with self.lock:
            uid = self.sessions.get(cookie)
            if uid:
                self.seen[uid] = time.monotonic()
        if path == "/api/users":
            if not admin:
                return reply(conn, 403)
            try:
                return reply(conn, *self.manage(data))
            except OSError:
                return reply(conn, 500, {"error": "No se pudo guardar la lista."})
        if path == "/api/room":
            if not (uid or admin):
                return reply(conn, 403)
            return reply(conn, *self.jam(uid or "owner", data))
        if path == "/api/me":
            with self.lock:
                user = self.data["users"].get(uid)
                if not user:
                    return reply(conn, 403)
                return reply(conn, 200, {k: user[k] for k in ("name", *PERMISSIONS)})
        if owner and not local_only:
            return path, self.root_cookie, raw, None, None
        if self.access.is_file() and (path in ("/api/library","/api/rescan") or path.startswith(("/audio/","/cover/"))):
            verifier = json.loads(self.access.read_bytes())["verifier"]
            session = hmac.new(self.owner_key, ("access-v1:"+verifier).encode(), "sha256").hexdigest()
            if secrets.compare_digest(cookie.encode(), ("__Host-surco="+session).encode()):
                return path, self.root_cookie, raw, None, None
        if local_only or not uid:
            return reply(conn, 401)
        permission = None
        if path.startswith("/audio/"):
            permission = "download"
            if not self.allowed(cookie, permission):
                return reply(conn, 403)
        elif path.startswith("/stream/"):
            path = "/audio/" + path[8:]
        elif path == "/api/rescan":
            path, raw = "/api/library", None
        elif path != "/api/library" and not path.startswith("/cover/"):
            return reply(conn, 403)
        return path, self.root_cookie, raw, cookie, permission

    def upload(self, conn, cookie, size, ext):
        if size < 256 or size > MAX_FILE:
            return reply(conn, 413)
        if not self.upload_lock.acquire(False):
            return reply(conn, 429)
        try:
            from mutagen import File

            dest = self.folder / "Aportes"
            dest.mkdir(exist_ok=True)
            if (
                dest.is_symlink()
                or shutil.disk_usage(dest).free < size + 128 * 1024 * 1024
            ):
                return reply(conn, 507)
            name = unquote(conn.headers.get("X-Surco-Title", ""))
            name = re.sub(r"[^\w .()-]", "_", name)[:60].strip(". ") or "Pista"
            with tempfile.TemporaryDirectory(prefix=".surco-", dir=dest) as tmp:
                path = Path(tmp) / "audio.part"
                remaining = size
                sha = hashlib.sha256()
                with path.open("xb") as out:
                    while remaining:
                        buf = conn.rfile.read(min(65536, remaining))
                        if not buf:
                            return reply(conn, 400)
                        sha.update(buf)
                        out.write(buf)
                        remaining -= len(buf)
                media = File(path)
                allowed = {
                    "MP3": "mp3",
                    "FLAC": "flac",
                    "WAVE": "wav",
                    "MP4": "m4a",
                    "OggVorbis": "ogg",
                    "OggFLAC": "ogg",
                    "OggOpus": "opus",
                }
                kind = allowed.get(type(media).__name__)
                if (
                    not kind
                    or kind != ext
                    and {kind, ext} != {"ogg", "opus"}
                    or not media.info.length > 0
                ):
                    return reply(conn, 415)
                target = dest / sha.hexdigest()
                with self.lock:
                    if not self.allowed(cookie, "upload"):
                        return reply(conn, 403)
                    if target.exists():
                        return reply(conn, 200, {"status": "exists"})
                    path.rename(Path(tmp) / (name + "." + kind))
                    Path(tmp).rename(target)
            c = http.client.HTTPConnection("127.0.0.1", self.port, timeout=45)
            try:
                c.request(
                    "POST",
                    "/api/rescan",
                    "{}",
                    {"Content-Type": "application/json", "Cookie": self.root_cookie},
                )
                response = c.getresponse()
                while response.read(65536):
                    pass
            finally:
                c.close()
            return reply(conn, 200, {"status": "saved"})
        except ImportError:
            return reply(conn, 503)
        except Exception:
            return reply(conn, 422)
        finally:
            self.upload_lock.release()
