"""Owner-only import queue for an already authenticated Surco bridge."""

import hashlib
import http.client
import json
import re
import secrets
import threading
import time
from pathlib import Path

import surco_catalog as catalog


class Imports:
    def __init__(self, profile, port):
        self.folder = profile["folder"]
        self.port = port
        self.cookie = (
            "__Host-surco="
            + hashlib.sha256(
                b"surco-session-v1\0" + profile["password"].encode()
            ).hexdigest()
        )
        key = Path(profile["directory"]) / "import.key"
        if not key.exists():
            key.write_text(secrets.token_hex(32))
        key.chmod(0o600)
        self.owner = key.read_text().strip()
        if not re.fullmatch("[a-f0-9]{64}", self.owner):
            raise ValueError("Clave no válida")
        self.lock = threading.Lock()
        self.jobs = {}
        self.last = 0

    def handle(self, conn, size):
        def reply(code, **msg):
            data = json.dumps(msg).encode()
            conn.send_response(code)
            conn.send_header("Content-Type", "application/json")
            conn.send_header("Cache-Control", "no-store")
            conn.send_header("Content-Length", str(len(data)))
            conn.end_headers()
            conn.wfile.write(data)

        if not secrets.compare_digest(
            conn.headers.get("Cookie", "").encode(), self.cookie.encode()
        ):
            return reply(401)
        try:
            data = json.loads(conn.rfile.read(size))
            if not isinstance(data, dict) or not isinstance(data.get("owner"), str):
                return reply(403)
            if not secrets.compare_digest(data["owner"].encode(), self.owner.encode()):
                return reply(403)
            if conn.path == "/api/import/status":
                with self.lock:
                    status = self.jobs.get(data.get("job"))
                return reply(200, **status) if status else reply(404)
            req = {k: data.get(k, "") for k in ("provider", "ref", "license", "client")}
            if not all(isinstance(v, str) and len(v) <= 256 for v in req.values()):
                return reply(400)
            if (
                req["provider"] not in ("Wikimedia", "Internet Archive", "Jamendo")
                or not req["ref"]
                or not req["license"]
            ):
                return reply(400)
            job = catalog.identify(req)
            with self.lock:
                if self.jobs.get(job, {}).get("status") == "running":
                    return reply(202, job=job)
                if (
                    any(d.get("status") == "running" for d in self.jobs.values())
                    or time.monotonic() - self.last < 1
                ):
                    return reply(429)
                self.last = time.monotonic()
                if len(self.jobs) >= 40:
                    self.jobs.pop(next(iter(self.jobs)))
                self.jobs[job] = {"status": "running"}
            threading.Thread(target=self.work, args=(job, req), daemon=True).start()
            return reply(202, job=job)
        except (ValueError, TypeError):
            return reply(400)

    def work(self, job, req):
        result = catalog.execute(dict(req, action="save", folder=self.folder))
        if result.get("status") in ("saved", "exists"):
            conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=50)
            try:
                conn.request(
                    "POST",
                    "/api/rescan",
                    "{}",
                    {"Content-Type": "application/json", "Cookie": self.cookie},
                )
                resp = conn.getresponse()
                resp.read()
                if resp.status != 200:
                    result["rescan"] = False
            except Exception:
                result["rescan"] = False
            finally:
                conn.close()
        with self.lock:
            self.jobs[job] = result
