"""Regression checks for the checked-in Firebase public site (no network)."""
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit
import unittest

ROOT = Path(__file__).resolve().parents[1] / 'hosting' / 'public'
RELEASE_PATH = '/GaryQuinn08/Surco-Beta-7.1/releases/download/beta-7.1/'
RELEASE_ASSETS = {
    'MODOS.md', 'SHA256SUMS', 'Surco-Beta-7.1-Android.apk',
    'Surco-Beta-7.1-fuentes.tar.gz', 'Surco-Beta-7.1-Windows-x64.exe',
    'Surco-Beta-Servidor-Linux-x86_64.tar.gz',
    'Surco-Beta-Servidor-Termux-arm64.tar.gz',
    'Surco-Beta-Servidor-Windows-x64.zip',
    'surco-beta_0.10.0.beta7.1+modos7_amd64.deb',
}

class Page(HTMLParser):
    def __init__(self, file):
        super().__init__()
        self.links = []
        self.ids = set()
        self.feed(file.read_text(encoding='utf-8'))

    def handle_starttag(self, tag, attrs):
        for key, value in attrs:
            if key in ('href', 'src') and value:
                self.links.append(value)
            if key == 'id':
                self.ids.add(value)

class WebsiteTests(unittest.TestCase):
    def test_local_resources_and_anchors(self):
        pages = {path: Page(path) for path in ROOT.glob('*.html')}
        for path, page in pages.items():
            for link in page.links:
                url = urlsplit(link)
                if url.scheme or url.netloc:
                    continue
                with self.subTest(file=path.name, link=link):
                    if not url.path:
                        target = path
                    elif url.path == '/privacidad':
                        target = ROOT / 'privacidad.html'
                    elif url.path.startswith('/'):
                        target = ROOT / unquote(url.path).lstrip('/')
                    else:
                        target = path.parent / unquote(url.path)
                    if target.is_dir():
                        target /= 'index.html'
                    self.assertTrue(target.is_file(), str(target))
                    if url.fragment and target in pages:
                        self.assertIn(unquote(url.fragment), pages[target].ids)

    def test_release_downloads_are_consistent(self):
        for name in ('index.html', 'instalacion.html'):
            assets = set()
            for link in Page(ROOT / name).links:
                url = urlsplit(link)
                if url.netloc == 'github.com' and RELEASE_PATH in url.path:
                    assets.add(unquote(url.path.split(RELEASE_PATH, 1)[1]))
            with self.subTest(page=name):
                self.assertTrue(assets <= RELEASE_ASSETS, assets - RELEASE_ASSETS)
                self.assertTrue({'SHA256SUMS', 'Surco-Beta-7.1-Android.apk',
                                 'Surco-Beta-7.1-Windows-x64.exe',
                                 'surco-beta_0.10.0.beta7.1+modos7_amd64.deb'} <= assets)

if __name__ == '__main__':
    unittest.main()
