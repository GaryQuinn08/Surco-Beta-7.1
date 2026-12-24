import json, secrets, subprocess, sys
def accounts(action, root, active_state, show_code):
    import argparse, hashlib, http.client, re, shutil, ssl
    parser=argparse.ArgumentParser(prog='surco-servidor '+action)
    if action!='users':
        parser.add_argument('name',metavar='NOMBRE')
    if action in ('invite','permissions'):
        for flag in ('download','upload','jam'):
            parser.add_argument('--'+flag,action='store_true')
    if action in ('invite','renew'):
        parser.add_argument('--qr',action='store_true')
    args=parser.parse_args(sys.argv[2:])
    if getattr(args,'qr',False) and not shutil.which('qrencode'):
        sys.exit('Instala qrencode o quita --qr para recibir el código de texto.')
    data=active_state()
    code=data['code']
    prefix,password=code.rsplit('|',1)
    pin=prefix.rsplit('|',1)[1]
    owner=(root/'import.key').read_text().strip()
    cookie='__Host-surco='+hashlib.sha256(('surco-session-v1\0'+password).encode()).hexdigest()

    def request(payload):
        # The bridge has a private self-signed certificate. Pin it before sending
        # admin credentials, including when a port has been recycled on restart.
        ctx=ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        ctx.check_hostname=False
        ctx.verify_mode=ssl.CERT_NONE
        conn=http.client.HTTPSConnection('127.0.0.1',data['port'],context=ctx,timeout=12)
        try:
            conn.connect()
            actual=hashlib.sha256(conn.sock.getpeercert(binary_form=True)).hexdigest()
            if not secrets.compare_digest(actual,pin):
                sys.exit('Cambió el certificado del servidor. Revisa su configuración.')
            conn.request('POST','/api/users',json.dumps(dict(payload,owner=owner)),
                         {'Cookie':cookie,'Content-Type':'application/json'})
            response=conn.getresponse()
            body=json.loads(response.read(131072) or b'{}')
            if response.status!=200:
                sys.exit(body.get('error','No se pudo administrar esta cuenta.'))
            return body
        finally:
            conn.close()

    result=request(dict(op='list'))
    if action=='users':
        if not result['users']:
            print('Sin invitados.')
        for user in result['users']:
            labels=['escuchar']+[label for key,label in [('download','descargar'),('upload','aportar'),('jam','Jams')] if user[key]]
            print(user['name'],'·',', '.join(labels),'·','en línea' if user['online'] else 'sin conexión')
        return
    name=args.name.strip()
    payload=dict(op={'invite':'create','permissions':'edit'}.get(action,action),revision=result['revision'])
    if action!='invite':
        match=next((u for u in result['users'] if u['name'].casefold()==name.casefold()),None)
        if not match:
            sys.exit('No hay una cuenta con ese nombre.')
        payload.update(id=match['id'])
    if action in ('invite','permissions'):
        payload.update(name=name,download=args.download,upload=args.upload,jam=args.jam)
    result=request(payload)
    if action in ('invite','renew'):
        guest=result.get('password','')
        if not re.fullmatch('[0-9a-f]{48}',guest) or guest==password:
            sys.exit('El servidor no devolvió una invitación válida.')
        show_code(prefix+'|'+guest,args.qr)
    else:
        print('Acceso retirado.' if action=='revoke' else 'Permisos actualizados.')


def credentials(root, replace=False):
    """Return a verifier, never persist a password or the reusable client token."""
    import getpass, hashlib
    tty = sys.stdin.isatty()
    if tty and (root/'access.json').exists() and not replace:
        return None
    if tty:
        print('Guarda bien tu usuario y contraseña en un gestor de contraseñas. No podrás consultar la contraseña después.')
        name = input('Usuario del servidor: ').strip()
        pw = getpass.getpass('Contraseña (12 a 128 caracteres): ')
        repeat = getpass.getpass('Confirma la contraseña: ')
    else:
        raw = sys.stdin.buffer.read(8192)
        if not raw and (root/'access.json').exists() and not replace:
            return None
        try:
            name, pw, repeat = json.loads(raw)
        except (ValueError, TypeError):
            sys.exit('Surco: configura el usuario y la contraseña en una terminal interactiva.')
    if not all(isinstance(v,str) for v in (name,pw,repeat)) or not (1<=len(name.strip())<=32 and name.isprintable()):
        sys.exit('Surco: escribe un usuario de 1 a 32 caracteres.')
    if pw!=repeat or not 12<=len(pw)<=128 or not pw.strip():
        sys.exit('Surco: las contraseñas deben coincidir y tener de 12 a 128 caracteres.')
    salt=secrets.token_hex(16)
    scope=('surco-access-v1|'+salt+'|'+name.strip()).encode()
    token=hashlib.pbkdf2_hmac('sha256',pw.encode(),scope,600000,24).hex()
    return dict(salt=salt, verifier=hashlib.sha256(token.encode()).hexdigest())

def address(root, code):
    file=root/'access.json'
    if not file.is_file():
        sys.exit('Surco: configura tus credenciales con el comando acceso.')
    return code.rsplit('|',1)[0]+'|cuenta-'+json.loads(file.read_bytes())['salt']

def local_link(root, ready, enable):
    import socket, time, ipaddress
    marker=root/'lan.enabled'
    state=root/'lan.json'
    if not enable:
        marker.unlink(missing_ok=True)
        for _ in range(40):
            if not state.exists(): return
            time.sleep(.1)
        sys.exit('Surco: se solicitó desactivar HTTPS. Comprueba el estado del servidor.')
    data=ready()
    salt=address(root,data['code']).rsplit('cuenta-',1)[1]
    pin=data['code'].rsplit('|',2)[1]
    try:
        with socket.socket(socket.AF_INET,socket.SOCK_DGRAM) as sock:
            sock.connect(('192.0.2.1',9))
            ip=sock.getsockname()[0]
        if not any(ipaddress.ip_address(ip) in ipaddress.ip_network(n) for n in ('10.0.0.0/8','172.16.0.0/12','192.168.0.0/16')):
            raise ValueError()
    except (ValueError,OSError):
        sys.exit('Surco: conecta el servidor a una red local privada de confianza.')
    marker.write_text(ip)
    for _ in range(70):
        try:
            info=json.loads(state.read_bytes())
            if info['pid']==data['pid'] and info['ip']==ip:
                print(f"https://{ip}:{info['port']}/#surco={pin}.{salt}")
                return
        except (OSError,ValueError,KeyError): pass
        time.sleep(.1)
    marker.unlink(missing_ok=True)
    sys.exit('Surco: no se pudo activar HTTPS local. Reinicia el servidor actualizado y vuelve a intentarlo.')
