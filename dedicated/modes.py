"""Control only the Beta host. The player and the stable service have independent lifetimes."""
import os
import shutil
import runpy
import json
import subprocess
import sys
from pathlib import Path

UNIT = 'surco-beta-server.service'

def fail(text):
    sys.exit('Surco: ' + text)

def set_mode(root, mode):
    tmp = root / 'mode.new'
    tmp.write_text(mode + '\n')
    tmp.replace(root / 'mode')

def systemd(*args, required=False):
    if shutil.which('systemctl'):
        r = subprocess.run(['systemctl','--user',*args], stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL,timeout=35)
        if r.returncode == 0:
            return True
    if required:
        fail('No se pudo cambiar el servicio de usuario. Comprueba systemctl --user.')
    return False

def control(op, root, here, setup, start, stop, lock):
    held = lock('mode.lock')
    if not held:
        fail('Hay otro cambio de modo en curso.')
    mode = (root / 'mode').read_text().strip() if (root / 'mode').exists() else ''
    folder = None
    if op in ('mixto','servidor','manual'):
        if len(sys.argv)!=3 or not sys.argv[2].strip():
            fail('Indica una carpeta de música.')
        folder = Path(sys.argv[2]).expanduser().resolve()
        if (not folder.is_dir() or folder in (Path.home().resolve(),Path('/'))
            or not os.access(folder,os.R_OK | os.X_OK)
            or folder==root or folder in root.parents or root in folder.parents):
            fail('Elige una carpeta de música legible, separada de la configuración.')
        if not shutil.which('openssl') or not all(os.access(here/name,os.X_OK) for name in ('surco','surco-enlace')):
            fail('Faltan OpenSSL o los ejecutables de servidor.')
    if folder is not None:
        new=runpy.run_path(str(here/'accounts.py'))['credentials'](root)
    if op in ('resume','pause') and mode not in ('mixto','servidor'):
        fail('Activa primero un modo que comparta música.')
    unit = Path.home()/'.config/systemd/user'/UNIT
    managed = systemd('show-environment')
    if op=='resume':
        if managed and unit.exists():
            systemd('start',UNIT,required=True)
        else:
            start()
        print('Iniciando. Pulsa Estado para comprobar la conexión.')
        return
    if op=='receptor':
        (root/'lan.enabled').unlink(missing_ok=True)
        set_mode(root,'receptor')
    if managed and unit.exists():
        systemd('stop',UNIT,required=True)
    stop()
    if op=='pause':
        print('Servidor detenido hasta el siguiente inicio.')
        return
    if unit.exists():
        if managed:
            systemd('disable',UNIT,required=True)
        (unit.parent/'default.target.wants'/UNIT).unlink(missing_ok=True)
        unit.unlink()
        if managed:
            systemd('daemon-reload',required=True)
    if op=='receptor':
        print('Solo receptor. La Beta ya no comparte música.')
        return
    setup(folder,'PC')
    if new:
        tmp=root/'access.new'
        tmp.write_text(json.dumps(new))
        tmp.replace(root/'access.json')
    set_mode(root,'mixto' if op=='mixto' else 'servidor')
    if op=='manual':
        print('Configurado. Ejecuta surco-beta-servidor run con tu supervisor.')
        return
    if managed:
        unit.parent.mkdir(parents=True,exist_ok=True)
        def quote(path):
            return '"'+str(path).replace('\\','\\\\').replace('"','\\"').replace('%','%%').replace('$','$$')+'"'
        unit.write_text('[Unit]\nDescription=Surco Beta\n[Service]\nExecStart='+
            quote(sys.executable)+' -I '+quote(here/'surco-servidor')+
            ' run\nRestart=on-failure\nRestartSec=8\nUMask=0077\nNoNewPrivileges=true\n[Install]\nWantedBy=default.target\n')
        systemd('daemon-reload',required=True)
        systemd('enable','--now',UNIT,required=True)
        print('Inicio automático de usuario activado. Pulsa Estado para comprobar la conexión.')
    else:
        start()
        print('Sin systemd. Configura el arranque con tu supervisor. Usa Estado para comprobar la conexión.')
