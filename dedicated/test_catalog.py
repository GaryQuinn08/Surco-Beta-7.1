"""Offline regression tests. Run python3 -m unittest discover -s dedicated."""

import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import surco_catalog as catalog


class CatalogTests(unittest.TestCase):
    def test_catalog_hosts(self):
        for url in (
            "file:///tmp/test",
            "https://upload.wikimedia.org.example.org/a",
            "http://archive.org/x",
            "https://archive.org@localhost/x",
            "https://archive.org:8080/x",
        ):
            with self.assertRaises(catalog.Failure):
                catalog.safe(url)
        self.assertEqual(catalog.safe("https://archive.org/x"), "https://archive.org/x")
        with self.assertRaises(catalog.Failure):
            catalog.search({"q": "https://youtube.com/watch?v=123"})

    def test_license_required(self):
        self.assertFalse(catalog.license_name("https://example.com/licenses/by/4.0/"))
        self.assertEqual(
            catalog.license_name("https://creativecommons.org/licenses/by-sa/4.0/"),
            "CC BY-SA 4.0",
        )
        with patch.object(
            catalog,
            "api",
            return_value={
                "headers": {"status": "success"},
                "results": [{"audiodownload_allowed": False}],
            },
        ):
            self.assertEqual(catalog.jamendo("abcd", "test"), [])

    def test_atomic_and_duplicate(self):
        track = dict(
            provider="Wikimedia",
            ref="42",
            title="../../demo",
            artist="artist",
            album="album",
            license="CC0",
            lic_url="",
            ext="wav",
            size=320,
            source="https://commons.wikimedia.org/?curid=42",
            url="https://upload.wikimedia.org/demo.wav",
            cover="",
        )
        with (
            tempfile.TemporaryDirectory() as folder,
            patch.object(catalog, "resolve", return_value=track),
            patch.object(catalog, "fetch") as fetch,
        ):
            req = dict(track, action="save", folder=folder)

            def response(data):
                stream = io.BytesIO(data)
                stream.status = 200
                stream.headers = {"Content-Length": "320"}
                return stream

            self.assertIn("error", catalog.execute(dict(req, license="CC BY 4.0")))
            fetch.assert_not_called()
            fetch.side_effect = [
                response(b"RIFF"),
                response(b"RIFF0000WAVE" + bytes(308)),
            ]
            self.assertIn("error", catalog.execute(req))
            self.assertEqual(list((Path(folder) / "Surco Beta").iterdir()), [])
            self.assertEqual(catalog.execute(req), {"status": "saved"})
            self.assertEqual(catalog.execute(req), {"status": "exists"})
            self.assertEqual(fetch.call_count, 2)
            dest = Path(folder) / "Surco Beta" / catalog.identify(req)
            self.assertEqual(len(list(dest.glob("*.wav"))), 1)
            self.assertEqual(
                json.loads((dest / "origen.json").read_bytes())["license"], "CC0"
            )
