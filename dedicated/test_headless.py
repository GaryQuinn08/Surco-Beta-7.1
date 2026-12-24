"""Exercise the installed terminal client without desktop, relay or real configuration."""
import fcntl
import json
import os
from pathlib import Path
import runpy
import secrets
import shutil
import subprocess
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get("SURCO_SERVER_BIN", ROOT / "target/release/surco"))
Host = runpy.run_path(str(ROOT / "android/pc/surco-telefono"))["Host"]


@unittest.skipUnless(BIN.is_file(), "Build Surco first")
class Headless(unittest.TestCase):
    def test_start_during_status_probe(self):
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            state = home / ".config/surco-beta"
            state.mkdir(parents=True)
            # A missing mount keeps the supervisor alive without opening a relay.
            (state / "profile.json").write_text(json.dumps({"folder": str(home / "absent")}))
            (state / "pid").write_text(str(os.getpid()))
            ctl = home / "surco-servidor"
            shutil.copy2(ROOT / "dedicated/surco-servidor", ctl)
            shutil.copy2(ROOT / "dedicated/accounts.py", home)
            shutil.copy2(ROOT / "android/pc/surco-telefono", home)
            env = dict(os.environ, HOME=tmp)
            with (state / "service.lock").open("w") as probe:
                fcntl.flock(probe, fcntl.LOCK_SH)
                status = subprocess.check_output([ctl, "status"], env=env, text=True)
                self.assertIn("Detenido", status)
                proc = subprocess.Popen([ctl, "run"], env=env, stdout=subprocess.DEVNULL)
                try:
                    time.sleep(.35)
                    fcntl.flock(probe, fcntl.LOCK_UN)
                    for _ in range(50):
                        if (state / "pid").read_text() == str(proc.pid): break
                        time.sleep(.05)
                    self.assertEqual((state / "pid").read_text(), str(proc.pid))
                finally:
                    proc.terminate()
                    proc.wait(timeout=5)

    def test_terminal_permissions(self):
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            folder = home / "music"
            folder.mkdir()
            state = home / ".config/surco-beta"
            state.mkdir(parents=True)
            ctl = home / "surco-servidor"
            shutil.copy2(ROOT / "dedicated/surco-servidor", ctl)
            shutil.copy2(ROOT / "dedicated/accounts.py", home)
            shutil.copy2(ROOT / "android/pc/surco-telefono", home)
            profile = dict(directory=str(state), folder=str(folder), name="PC",
                           password=secrets.token_hex(24))
            (state / "profile.json").write_text(json.dumps(profile))
            host = Host(folder, BIN, "127.0.0.1", profile=profile)
            host.start()
            self.addCleanup(host.close)
            pid = os.getpid()
            (state / "pid").write_text(str(pid))
            data = dict(code=host.code, pid=pid, port=host.server.server_port)
            (state / "state.json").write_text(json.dumps(data))

            def invoke(*args, success=True):
                result = subprocess.run([ctl, *args], env=dict(os.environ, HOME=tmp),
                                        capture_output=True, text=True, timeout=15)
                self.assertEqual(result.returncode == 0, success)
                return result.stdout.strip()

            with (state / "service.lock").open("w") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX)
                self.assertIn("activo", invoke("status"))
                guest = invoke("invite", "Luna")
                self.assertTrue(guest.startswith("surco-pc1|"))
                self.assertNotEqual(guest, host.code)
                self.assertNotIn("descargar", invoke("users"))
                invoke("permissions", "Luna", "--download", "--jam")
                self.assertIn("descargar, Jams", invoke("users"))
                invoke("invite", "Luna", success=False)
                self.assertNotEqual(guest, invoke("renew", "Luna"))
                invoke("revoke", "Luna")
                self.assertIn("Sin invitados", invoke("users"))
                parts = host.code.split("|")
                parts[-2] = "0" * 64
                data["code"] = "|".join(parts)
                (state / "state.json").write_text(json.dumps(data))
                invoke("invite", "Rejected", success=False)
                self.assertFalse(host.server.users.list_users()["users"])
