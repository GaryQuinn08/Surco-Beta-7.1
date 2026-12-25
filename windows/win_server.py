"""Per-user Windows controller for the same HTTPS bridge and Rust servers as Linux."""

import ctypes as ct
from ctypes import wintypes as w
from contextlib import contextmanager
import datetime
import ipaddress
import json
import msvcrt
import os
from pathlib import Path
import runpy
import secrets
import subprocess
import sys
import threading
import time
import winreg

HERE = Path(__file__).resolve().parent
APP = HERE.parent
ROOT = Path(os.environ["LOCALAPPDATA"]) / "SurcoBeta" / "servidor"
PROFILE = ROOT / "profile.json"
STATE = ROOT / "state.json"
STOP = ROOT / "stop.request"
RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
START = "SurcoBetaServidor"
PYTHONW = APP / "runtime" / "pythonw.exe"
START_COMMAND = subprocess.list2cmdline(
    [str(PYTHONW), "-I", "-X", "utf8", str(HERE / "win_server.py"), "run"]
)
sys.path.insert(0, str(HERE))


def write(path, data):
    temporary = path.with_suffix("." + secrets.token_hex(8) + ".part")
    try:
        temporary.write_text(json.dumps(data), encoding="utf8")
        temporary.replace(path)
    finally:
        temporary.unlink(missing_ok=True)


def read(path):
    try:
        return json.loads(path.read_text(encoding="utf8"))
    except FileNotFoundError:
        return {}


@contextmanager
def lock(name):
    with (ROOT / name).open("a+b") as fd:
        fd.seek(0)
        try:
            msvcrt.locking(fd.fileno(), msvcrt.LK_NBLCK, 1)
        except OSError:
            yield False
            return
        try:
            yield True
        finally:
            fd.seek(0)
            msvcrt.locking(fd.fileno(), msvcrt.LK_UNLCK, 1)


def running():
    with lock("service.lock") as acquired:
        return not acquired


def startup(value=None):
    with winreg.CreateKeyEx(
        winreg.HKEY_CURRENT_USER, RUN_KEY, 0, winreg.KEY_READ | winreg.KEY_SET_VALUE
    ) as k:
        if value is True:
            winreg.SetValueEx(k, START, 0, winreg.REG_SZ, START_COMMAND)
        if value is False:
            try:
                winreg.DeleteValue(k, START)
            except FileNotFoundError:
                pass
        try:
            return winreg.QueryValueEx(k, START)[0] == START_COMMAND
        except FileNotFoundError:
            return False


def create_certificate():
    from cryptography import x509
    from cryptography.x509.oid import NameOID
    from cryptography.hazmat.primitives.asymmetric import rsa
    from cryptography.hazmat.primitives import hashes, serialization

    key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    name = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "Surco")])
    now = datetime.datetime.now(datetime.timezone.utc)
    cert = (
        x509.CertificateBuilder()
        .subject_name(name)
        .issuer_name(name)
        .public_key(key.public_key())
        .serial_number(x509.random_serial_number())
        .not_valid_before(now - datetime.timedelta(days=1))
        .not_valid_after(now + datetime.timedelta(days=7300))
        .add_extension(
            x509.SubjectAlternativeName(
                [x509.IPAddress(ipaddress.ip_address("127.0.0.1"))]
            ),
            critical=False,
        )
        .sign(key, hashes.SHA256())
    )
    (ROOT / "key.pem").write_bytes(
        key.private_bytes(
            serialization.Encoding.PEM,
            serialization.PrivateFormat.PKCS8,
            serialization.NoEncryption(),
        )
    )
    (ROOT / "pc.pem").write_bytes(cert.public_bytes(serialization.Encoding.PEM))


def start():
    if running():
        return
    STOP.unlink(missing_ok=True)
    STATE.unlink(missing_ok=True)
    proc = subprocess.Popen(
        [str(PYTHONW), "-I", "-X", "utf8", str(HERE / "win_server.py"), "run"],
        cwd=APP,
        creationflags=subprocess.CREATE_NO_WINDOW,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    for i in range(100):
        if running():
            return
        if proc.poll() is not None:
            break
        time.sleep(0.1)
    raise RuntimeError("No se pudo iniciar el servidor.")


def stop():
    if running():
        STOP.touch()
        for i in range(160):
            if not running():
                break
            time.sleep(0.1)
        else:
            raise RuntimeError("El servidor aún se está cerrando.")
    STATE.unlink(missing_ok=True)


def serve():
    with lock("service.lock") as acquired:
        if not acquired:
            return
        STATE.unlink(missing_ok=True)
        STOP.unlink(missing_ok=True)
        bridge = runpy.run_path(str(HERE / "surco-telefono"))
        done = threading.Event()

        def monitor():
            while not done.wait(0.25):
                if STOP.is_file():
                    done.set()

        threading.Thread(target=monitor, daemon=True).start()
        while not done.is_set():
            host = None
            try:
                profile = read(PROFILE)
                if not profile:
                    return
                if not Path(profile["folder"]).is_dir():
                    raise FileNotFoundError()
                if not (ROOT / "pc.pem").exists() and not (ROOT / "key.pem").exists():
                    create_certificate()
                host = bridge["Host"](
                    profile["folder"],
                    APP / "surco.exe",
                    "127.0.0.1",
                    remote=True,
                    profile=dict(profile, directory=str(ROOT)),
                )
                host.start(done)
                if done.is_set():
                    break
                if not profile.get("relay"):
                    profile["relay"] = host.code.split("|")[2]
                    write(PROFILE, profile)
                write(
                    STATE,
                    dict(code=host.code, port=host.server.server_port, pid=os.getpid()),
                )
                (ROOT / "error.txt").unlink(missing_ok=True)
                while not done.wait(1):
                    host.sync_lan()
                    if host.proc.poll() is not None or host.link.poll() is not None:
                        break
            except Exception as error:
                # Never log a private code, an exception message or song metadata.
                import traceback

                frame = traceback.extract_tb(error.__traceback__)[-1]
                (ROOT / "error.txt").write_text(
                    f"{type(error).__name__} {Path(frame.filename).name}:{frame.lineno}"
                )
            finally:
                STATE.unlink(missing_ok=True)
                if host:
                    host.close()
            done.wait(6)


def manage(op):
    if op in ("mixto", "servidor", "receptor", "stop"):
        import contextlib, io
        ROOT.mkdir(parents=True, exist_ok=True)
        with contextlib.redirect_stdout(io.StringIO()):
            manage("disable" if op=="receptor" else "pause" if op=="stop" else "setup")
        if op!="stop":
            (ROOT/"mode").write_text(op,encoding="utf8")
        print("Servidor detenido." if op=="stop" else "Modo configurado. Guarda bien tus credenciales.")
        return
    ROOT.mkdir(parents=True, exist_ok=True)
    from accounts import credentials, address
    if op == "acceso":
        write(ROOT/"access.json", credentials(ROOT, True))
        print("Acceso actualizado. Guarda bien tus credenciales.")
        return
    if op in ("code", "address", "https", "https-off", "users", "invite", "revoke", "renew", "permissions"):
        def ready():
            if not running() or not STATE.is_file():
                raise RuntimeError("El servidor todavía no está disponible.")
            return read(STATE)
        if op in ("https","https-off"):
            from accounts import local_link
            local_link(ROOT,ready,op=="https")
        elif op == "address":
            print(address(ROOT, ready()["code"]))
        elif op == "code":
            print(ready()["code"])
        else:
            from accounts import accounts
            accounts(op, ROOT, ready, lambda code, qr: print(code))
        return
    if op == "boot":
        if startup() and PROFILE.is_file():
            return serve()
        return
    if op == "run":
        return serve()
    with lock("settings.lock") as acquired:
        if not acquired:
            raise RuntimeError("Hay otra operación del servidor en curso.")
        profile = read(PROFILE)
        if op == "setup":
            folder = Path(sys.argv[2]).resolve(strict=True)
            if (
                not folder.is_dir()
                or folder == Path.home()
                or folder.parent == folder
                or folder.is_relative_to(ROOT) or ROOT.is_relative_to(folder)
            ):
                raise RuntimeError(
                    "Selecciona una carpeta de música, no la carpeta de tu cuenta o una unidad completa."
                )
            new = credentials(ROOT)
            stop()
            if new:
                write(ROOT/"access.json", new)
            if not profile:
                profile = dict(
                    name="PC",
                    secret=secrets.token_hex(32),
                    token=secrets.token_hex(24),
                    password=secrets.token_hex(24),
                )
            profile["folder"] = str(folder)
            write(PROFILE, profile)
            startup(True)
            start()
        elif op == "rotate" and profile:
            stop()
            profile.update(
                secret=secrets.token_hex(32),
                token=secrets.token_hex(24),
                password=secrets.token_hex(24),
            )
            profile.pop("relay", None)
            write(PROFILE, profile)
            start()
        elif op == "enable" and profile:
            startup(True)
            start()
        elif op == "disable":
            startup(False)
            stop()
        elif op == "pause":
            stop()
        elif op == "resume":
            if profile and startup():
                start()
        elif op != "status":
            raise RuntimeError("Primero configura la carpeta para compartir.")
        active = running()
        print(
            json.dumps(
                dict(
                    running=active,
                    ready=active and STATE.is_file(),
                    enabled=startup(),
                    folder=profile.get("folder"),
                )
            )
        )


def picker(op, initial=None):
    shell = ct.windll.shell32
    ole = ct.windll.ole32
    ole.CoInitializeEx(None, 2)
    buffer = ct.create_unicode_buffer(32768)
    if op == "music":
        if shell.SHGetFolderPathW(None, 13, None, 0, buffer) == 0:
            print(buffer.value)
    elif op == "folder":

        class Browse(ct.Structure):
            _fields_ = [
                ("owner", w.HWND),
                ("root", ct.c_void_p),
                ("display", w.LPWSTR),
                ("title", w.LPCWSTR),
                ("flags", w.UINT),
                ("callback", ct.c_void_p),
                ("param", w.LPARAM),
                ("image", ct.c_int),
            ]

        browse = Browse()
        browse.title = "Elige una carpeta de música"
        browse.flags = 0x51
        # BFFM_INITIALIZED: restore the previous folder once the native dialog exists.
        callback_type = ct.WINFUNCTYPE(ct.c_int, w.HWND, w.UINT, w.LPARAM, w.LPARAM)
        initial_buffer = ct.create_unicode_buffer(initial) if initial and os.path.isdir(initial) else None
        send_message = ct.windll.user32.SendMessageW
        send_message.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
        send_message.restype = w.LPARAM

        @callback_type
        def on_browse(hwnd, message, _data, _param):
            if message == 1 and initial_buffer is not None:
                send_message(hwnd, 0x467, 1, ct.addressof(initial_buffer)) # BFFM_SETSELECTIONW
            return 0

        browse.callback = ct.cast(on_browse, ct.c_void_p)
        shell.SHBrowseForFolderW.restype = ct.c_void_p
        item = shell.SHBrowseForFolderW(ct.byref(browse))
        if item:
            if shell.SHGetPathFromIDListW(ct.c_void_p(item), buffer):
                print(buffer.value)
            ole.CoTaskMemFree(ct.c_void_p(item))
    else:

        class OpenFile(ct.Structure):
            _fields_ = [
                ("size", w.DWORD),
                ("owner", w.HWND),
                ("instance", w.HINSTANCE),
                ("filter", w.LPCWSTR),
                ("custom", w.LPWSTR),
                ("maxcustom", w.DWORD),
                ("index", w.DWORD),
                ("file", w.LPWSTR),
                ("maxfile", w.DWORD),
                ("filetitle", w.LPWSTR),
                ("maxtitle", w.DWORD),
                ("initial", w.LPCWSTR),
                ("title", w.LPCWSTR),
                ("flags", w.DWORD),
                ("offset", w.WORD),
                ("extension", w.WORD),
                ("defext", w.LPCWSTR),
                ("data", w.LPARAM),
                ("hook", ct.c_void_p),
                ("template", w.LPCWSTR),
                ("reserved", ct.c_void_p),
                ("dwreserved", w.DWORD),
                ("ex", w.DWORD),
            ]

        form = OpenFile()
        form.size = ct.sizeof(form)
        form.filter = "JSON de Google\0*.json\0\0" if op=="google" else "Audio\0*.mp3;*.flac;*.wav;*.m4a;*.ogg;*.opus\0\0"
        form.file = ct.cast(buffer, w.LPWSTR)
        form.maxfile = len(buffer)
        form.title = "Surco Beta · Cliente de Google" if op=="google" else "Elige una canción para aportar"
        form.flags = 0x1808
        if ct.windll.comdlg32.GetOpenFileNameW(ct.byref(form)):
            print(buffer.value)
    ole.CoUninitialize()


if __name__ == "__main__":
    op = sys.argv[1]
    if op in ("file", "folder", "music", "google"):
        picker(op, sys.argv[2] if len(sys.argv) > 2 else None)
    elif op == "open":
        if sys.argv[2].startswith("https://"):
            os.startfile(sys.argv[2])
    else:
        try:
            manage(op)
        except Exception as exc:
            if op != "run":
                print(
                    json.dumps(
                        {
                            "error": str(exc)
                            if isinstance(exc, RuntimeError)
                            else "Revisa la carpeta de música y los permisos de Windows."
                        }
                    )
                )
            sys.exit(1)
