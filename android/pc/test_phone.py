"""Run with SURCO_SERVER_BIN pointing to a built Surco server. Uses only loopback."""
import base64
import socket
import hashlib
import http.client
import json
import os
from pathlib import Path
import runpy
import sys
import ssl
import tempfile
import unittest
import wave

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "dedicated"))
module = runpy.run_path(str(HERE / "surco-telefono"))
Host = module["Host"]


class PhoneServerTest(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        library = self.library = Path(work.name)
        song = library / "prueba.wav"
        with wave.open(str(song), "wb") as sample:
            sample.setparams((1, 2, 16000, 0, 'NONE', 'not compressed'))
            sample.writeframes(bytes(32000))
        self.audio = song.read_bytes()
        binary = self.binary = Path(os.environ.get("SURCO_SERVER_BIN", HERE / "surco"))
        self.host = Host(library, binary, "127.0.0.1")
        self.addCleanup(self.host.close)
        self.host.start()
        version, _, self.pin, self.secret = self.host.code.split("|")
        self.assertEqual(version, "surco-pc1")

    def request(self, path, *, password=None, **headers):
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        context.check_hostname = False
        context.verify_mode = ssl.CERT_NONE
        conn = http.client.HTTPSConnection(
            "127.0.0.1", self.host.server.server_port, context=context, timeout=5
        )
        try:
            conn.connect()
            cert = conn.sock.getpeercert(binary_form=True)
            self.assertEqual(hashlib.sha256(cert).hexdigest(), self.pin)
            if password is None:
                conn.request("GET", path, headers=headers)
            else:
                headers["Content-Type"] = "application/json"
                conn.request("POST", path, json.dumps({"password": password}), headers)
            response = conn.getresponse()
            return response.status, response.headers, response.read()
        finally:
            conn.close()

    def test_remembered_session_and_rotation(self):
        # Use separate storage to avoid mixing key material with the catalog.
        with tempfile.TemporaryDirectory() as directory:
            profile = dict(directory=directory, folder=str(self.library), name="Termux", password=os.urandom(24).hex())
            def open_host():
                self.host = Host(self.library, self.binary, "127.0.0.1", profile=profile)
                self.host.start()
                return self.host.code.split("|")[-2]

            self.pin = open_host()
            try:
                status, headers, _ = self.request("/api/login", password=profile["password"])
                self.assertEqual(status, 204)
                self.assertEqual(headers["X-Surco-Source"], "Termux")
                cookie = headers["Set-Cookie"].split(";", 1)[0]
            finally:
                self.host.close()
            for rotate in (False, True):
                if rotate:
                    profile["password"] = os.urandom(24).hex()
                pin = open_host()
                try:
                    self.assertEqual(pin, self.pin)
                    status, _, _ = self.request("/api/library", Cookie=cookie)
                    self.assertEqual(status, 401 if rotate else 200)
                finally:
                    self.host.close()

    def test_private_manual_pairing(self):
        from cryptography.hazmat.primitives.ciphers.aead import AESGCM

        pair = module["Pairing"](self.host.code, "127.0.0.1")
        self.addCleanup(pair.close)
        token = pair.text.replace(" ", "").translate(
            str.maketrans(module["ALPHABET"], "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567")
        )
        raw = base64.b32decode(token)
        self.assertEqual(len(token), 24)
        self.assertEqual(raw[-1], hashlib.sha256(raw[:-1]).digest()[0])
        addr = socket.inet_ntoa(raw[:4]), int.from_bytes(raw[4:6], "big")
        with socket.create_connection(addr, timeout=3) as conn:
            conn.sendall(b"Surco-")
            conn.sendall(b"Pair-1")
            header = pair.receive(conn, 30)
            packet = pair.receive(conn, int.from_bytes(header[-2:], "big"))
            self.assertNotIn(self.secret.encode(), packet)
            key = hashlib.pbkdf2_hmac("sha256", raw[:-1].hex().encode(), header[:16], 150000)
            body = AESGCM(key).decrypt(header[16:28], packet, b"Surco-Pair-1")
            self.assertEqual(body[16:].decode(), self.host.code)
            conn.sendall(body[:16])
        self.assertTrue(pair.done.wait(2))
        self.assertTrue(pair.used)

    def test_only_authorized_music_requests(self):
        self.assertEqual(self.request("/api/library")[0], 401)
        self.assertEqual(self.request("/")[0], 404)
        self.assertEqual(self.request("/api/login", password="incorrecta")[0], 401)
        status, headers, _ = self.request("/api/login", password=self.secret)
        self.assertEqual(status, 204)
        cookie = headers["Set-Cookie"].split(";", 1)[0]
        status, _, catalog = self.request("/api/library", Cookie=cookie)
        self.assertEqual(status, 200)
        path = "/audio/" + json.loads(catalog)["songs"][0]["id"]
        self.assertEqual(self.request(path)[0], 401)
        status, headers, part = self.request(path, Cookie=cookie, Range="bytes=90-308")
        self.assertEqual(status, 206)
        self.assertEqual(part, self.audio[90:309])
        self.assertEqual(headers["Content-Range"], f"bytes 90-308/{len(self.audio)}")
        self.assertEqual(self.request(path, Cookie=cookie)[2], self.audio)


if __name__ == "__main__":
    unittest.main()
