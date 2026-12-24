"""Isolated TLS integration tests with the real Surco music server."""

import http.client
import io
import json
import os
import runpy
import secrets
import ssl
import tempfile
import unittest
import wave
from pathlib import Path
from surco_users import Users

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get("SURCO_SERVER_BIN", ROOT / "target/release/surco"))
Host = runpy.run_path(str(ROOT / "android/pc/surco-telefono"))["Host"]


@unittest.skipUnless(BIN.is_file(), "Build the local Rust server first")
class Accounts(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        music = self.base / "music"
        music.mkdir()
        stream = io.BytesIO()
        with wave.open(stream, "wb") as out:
            out.setparams((1, 2, 22050, 0, "NONE", ""))
            out.writeframes(bytes(44100))
        self.audio = stream.getvalue()
        (music / "test.wav").write_bytes(self.audio)
        self.profile = dict(
            directory=str(self.base),
            name="PC",
            password=secrets.token_hex(24),
            folder=str(music),
        )
        self.host = Host(music, BIN.resolve(), "127.0.0.1", profile=self.profile)
        self.addCleanup(self.host.close)
        self.host.start()
        self.ctx = ssl.create_default_context(cafile=str(self.base / "pc.pem"))
        self.owner = (self.base / "import.key").read_text()
        self.auth = self.login(self.profile["password"])
        self.version = 0

    def req(self, path, cookie="", data=None, status=200, raw=None):
        conn = http.client.HTTPSConnection(
            "127.0.0.1", getattr(self,"test_port",self.host.server.server_port), context=self.ctx, timeout=12
        )
        body = json.dumps(data) if data is not None else raw
        headers = {
            "Cookie": cookie,
            "Content-Type": "application/json"
            if raw is None
            else "application/octet-stream",
        }
        conn.request("POST" if body is not None else "GET", path, body, headers)
        r = conn.getresponse()
        b = r.read()
        conn.close()
        self.assertEqual(r.status, status, path)
        if r.status == 204:
            return r.headers["Set-Cookie"].split(";")[0]
        if status != 200:
            return None
        return json.loads(b) if path.startswith("/api/") else b

    def login(self, pw, status=204):
        return self.req("/api/login", data=dict(password=pw), status=status)

    def change(self, op, **kw):
        result = self.req(
            "/api/users",
            self.auth,
            dict(owner=self.owner, op=op, revision=self.version, **kw),
        )
        self.version = result["revision"]
        return result

    def test_account(self):
        import hashlib,subprocess,sys
        import shutil
        for path in ("dedicated/accounts.py","dedicated/surco-servidor","android/pc/surco-telefono"):
            shutil.copy2(ROOT/path,self.base)
        def change():
            subprocess.run([sys.executable,str(self.base/"surco-servidor"),"acceso"],
                           input=json.dumps(["Luna","Prueba123456","Prueba123456"]).encode(),
                           env=dict(os.environ,HOME=str(self.base)),check=True,stdout=subprocess.PIPE)
            raw=(self.base/".config/surco-beta/access.json").read_bytes()
            self.assertNotIn(b"Prueba123456",raw)
            (self.base/"access.json").write_bytes(raw)
            return json.loads(raw)["salt"]
        salt=change()
        def derive(name):
            return hashlib.pbkdf2_hmac("sha256",b"Prueba123456",("surco-access-v1|"+salt+"|"+name).encode(),600000,24).hex()
        self.login(derive("Otra"),401)
        token=derive("Luna")
        cookie=self.login(token)
        self.req("/api/library",cookie)
        self.req("/api/users",cookie,dict(op="list",owner=self.owner),403)
        change()
        self.req("/api/library",cookie,status=401)
        self.login(token,401)
        self.req("/api/library",self.auth)

    def test_https_local(self):
        import hashlib
        from unittest.mock import patch
        key=secrets.token_hex(24)
        (self.base/"access.json").write_text(json.dumps(dict(salt=secrets.token_hex(16),verifier=hashlib.sha256(key.encode()).hexdigest())))
        self.assertIsNone(self.host.lan)
        marker=self.base/"lan.enabled"
        marker.write_text("127.0.0.1")
        self.host.sync_lan()
        self.assertIsNone(self.host.lan)
        with patch.dict(Host.sync_lan.__globals__,private_ip=lambda ip:ip=="127.0.0.1"):
            self.host.sync_lan()
            self.test_port=self.host.lan.server_port
            self.login(self.profile["password"],401)
            self.req("/api/library",self.auth,status=401)
            session=self.login(key)
            self.req("/api/library",session)
            self.req("/api/users",session,dict(op="list"),403)
            marker.unlink()
            self.host.sync_lan()
            self.assertIsNone(self.host.lan)
            self.assertFalse((self.base/"lan.json").exists())

    def test_permissions(self):
        self.req("/api/users", self.auth, dict(op="list"), 403)
        fields = dict(name="Test", download=False, upload=False, jam=False)
        first = self.change("create", **fields)
        uid = first["users"][0]["id"]
        a = self.login(first["password"])
        self.assertNotIn(first["password"], (self.base / "users.json").read_text())
        self.assertNotEqual(a, self.auth)
        self.req("/api/users", a, dict(owner=self.owner, op="list"), 403)
        self.req(
            "/api/users",
            self.auth,
            dict(owner=self.owner, op="revoke", id=uid, revision=0),
            409,
        )
        self.assertTrue(self.change("list")["users"][0]["online"])
        self.assertFalse(self.req("/api/me", a, {})["download"])
        song = self.req("/api/library", a)["songs"][0]["id"]
        self.assertEqual(self.req("/stream/" + song, a), self.audio)
        self.req("/audio/" + song, a, status=403)
        self.req("/api/room", a, {"op": "find"}, 403)
        self.req("/api/upload/wav", a, raw=self.audio, status=403)
        second = self.change(
            "create", name="Otro", download=False, upload=False, jam=True
        )
        b = self.login(second["password"])
        self.change("edit", id=uid, name="Test", download=True, upload=True, jam=True)
        self.assertTrue(self.req("/api/me", a, {})["download"])
        self.assertEqual(self.req("/audio/" + song, a), self.audio)
        self.req("/api/upload/wav", a, raw=bytes(800), status=415)
        self.assertEqual(
            self.req("/api/upload/wav", a, raw=self.audio)["status"], "saved"
        )
        self.assertEqual(
            self.req("/api/upload/wav", a, raw=self.audio)["status"], "exists"
        )
        self.assertEqual(len(self.req("/api/library", b)["songs"]), 2)
        self.req("/api/room", a, dict(op="publish", code="surco1-abc"))
        self.assertEqual(self.req("/api/room", b, dict(op="find"))["name"], "Test")
        self.change("edit", id=uid, **fields)
        self.req("/audio/" + song, a, status=403)
        self.assertFalse(self.req("/api/room", b, dict(op="find")))
        self.host.server.users = Users(
            self.profile, self.host.server.port_rust, self.owner
        )
        self.assertEqual(self.req("/api/me", a, {})["name"], "Test")
        renewed = self.change("renew", id=uid)
        self.req("/api/library", a, status=401)
        self.login(first["password"], 401)
        fresh = self.login(renewed["password"])
        self.change("revoke", id=uid)
        self.req("/api/library", fresh, status=401)
        self.assertTrue(self.req("/api/library", b)["songs"])
        self.assertTrue(self.req("/api/library", self.auth)["songs"])
