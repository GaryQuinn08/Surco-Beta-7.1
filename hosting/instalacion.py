from pathlib import Path
from html import escape
from urllib.parse import quote

REPO = 'https://github.com/GaryQuinn08/Surco-Beta-7.1'
RELEASE = REPO + '/releases/download/beta-7.1/'
DEB = 'surco-beta_0.10.0.beta7.1+modos7_amd64.deb'
SOURCE = 'Surco-Beta-7.1-fuentes.tar.gz'

def release_url(name):
    return RELEASE + quote(name, safe='')

def generate(p, head, nav, footer):
    systems=[
        ('escritorio','Linux con escritorio','Los tres modos','DEB · x86-64',DEB),
        ('linux','Linux sin escritorio','Solo servidor','TAR.GZ · x86-64','Surco-Beta-Servidor-Linux-x86_64.tar.gz'),
        ('windows','Windows Server','Solo servidor','ZIP · x64','Surco-Beta-Servidor-Windows-x64.zip'),
        ('termux','Android con Termux','Solo servidor','TAR.GZ · ARM64','Surco-Beta-Servidor-Termux-arm64.tar.gz')
    ]
    def link(name,text,kind=""):
        return f'<a class="{kind}" href="{release_url(name)}">{text} ↓</a>'
    def button(name):
        return link(name, 'Descargar', 'btn primary')
    cards=[
        ('Solo servidor','Comparte una carpeta de música con invitados. El equipo funciona sin tener el reproductor abierto.','Ver servidores','#equipos'),
        ('Mixto','Escucha tus archivos, servidores, Spotify y YouTube Music mientras compartes una carpeta desde Linux.','Configurar en Linux','/instalacion.html#mixto'),
        ('Solo receptor','Escucha música y guarda descargas autorizadas. La Beta desactiva el servidor y mantiene tus archivos privados.','Configurar en Linux','/instalacion.html#receptor')]
    modes=''.join(f'<article><small>0{i}</small><h3>{title}</h3><p>{text}</p><a href="{url}">{action} ↗</a></article>' for i,(title,text,action,url) in enumerate(cards,1))
    rows=''
    toc=''
    for key,title,mode,fmt,name in systems:
        toc+=f'<a href="#{key}">{title}</a>'
        rows+=f'<div class="package"><div><h3>{title}</h3><p>{mode} · {fmt}</p></div><a href="/instalacion.html#{key}">Guía paso a paso ↗</a>{button(name)}</div>'
    extras=''.join(link(n,t) for n,t in [('MODOS.md','Guía sin conexión'),(SOURCE,'Código fuente'),('SHA256SUMS','Sumas SHA-256')])
    block=f'''<section id="descargas"><small>01 &nbsp; / &nbsp; INSTALACIÓN</small><h2>Elige cómo usar Surco.</h2><div class="grid choices">{modes}</div>
    <div id="equipos"><h2>Descargas por sistema</h2><p>Surco Beta 7.1 se instala por separado de Surco estable. Para compartir sin instalar el reproductor, elige un paquete de servidor.</p>{rows}</div>
    <div class="extras">{extras}</div>
    <p><a href="/instalacion.html">Guía de instalación por sistema ↗</a> · <a href="/guia.html">Guía del reproductor ↗</a> · <a href="/manual.html">Manual técnico ↗</a></p>
    <details><summary>¿Cómo configuro mi usuario y contraseña?</summary><p>Al activar Solo servidor o Mixto crea tu usuario y confirma tu contraseña. Guárdalos en un gestor de contraseñas. Para entrar en otro equipo usa Copiar dirección y sigue la <a href="/instalacion.html#acceso">guía de acceso personal</a>.</p></details>
    <details><summary>¿No aparece Solo servidor en el reproductor?</summary><p>Instala el DEB de esta página, cierra la ventana anterior y vuelve a abrir Surco Beta. Ve a <b>Servidores → Modo de esta PC → Solo servidor</b>. Pulsa <b>Examinar</b>, elige una carpeta y confirma con <b>Activar solo servidor y cerrar</b>. Si necesitas un equipo sin escritorio, usa el paquete de consola.</p></details>'''
    def code(text):
        return '<pre><code>'+escape(text)+'</code></pre>'
    account="""<aside class="account"><h3>Crea tu acceso personal</h3><p>Al activar <b>Solo servidor</b> o <b>Mixto</b> por primera vez, elige un usuario de 1 a 32 caracteres y confirma una contraseña única de 12 a 128 caracteres. En la consola no verás la contraseña mientras escribes.</p><strong>Guarda bien tu usuario y contraseña en un gestor de contraseñas.</strong> Surco no podrá mostrarte la contraseña original. <a href="#acceso">Cómo entrar desde otra PC o cambiar la contraseña ↓</a></aside>"""
    chapters=[]
    def chapter(i,steps):
        key,title,mode,fmt,name=systems[i]
        chapters.append(f'<section id="{key}"><small>0{i+1} &nbsp; / &nbsp; {fmt}</small><h2>{title}</h2>{button(name)}'+account+steps+'<p><a href="#inicio">↑ Volver a los sistemas</a></p></section>')
    chapter(0,'''<h3>1. Instala o actualiza la Beta</h3><p>Usa Ubuntu 24.04, Mint 22 o un sistema compatible con DEB y glibc 2.39 o posterior. Abre el archivo descargado con el instalador de paquetes y pulsa Instalar. Si ya tenías Surco Beta, cierra y vuelve a abrir el reproductor.</p>
    <h3>2. Elige un modo</h3><p>El selector aparece en el primer inicio. Para cambiar tu elección entra en <b>Servidores → Modo de esta PC</b>.</p>
    <img class="selector" src="/selector.png" alt="Selector de Surco con Solo servidor elegido, carpeta, usuario, contraseña y confirmación" width="494" height="575" loading="lazy"><h4 id="servidor">Solo servidor</h4><p>Selecciona <b>Solo servidor → Examinar</b>. Elige una carpeta de música y pulsa <b>Activar solo servidor y cerrar</b>. Se cierra el reproductor. Abre Surco Beta otra vez para ver Estado, detener el servicio o cambiar de modo. Para crear invitaciones usa la terminal.</p>'''+code('surco-beta-servidor status\nsurco-beta-servidor invite Ana --download')+'''
    <h4 id="mixto">Mixto</h4><p>Selecciona <b>Mixto → Examinar</b>, elige la carpeta y pulsa <b>Activar modo mixto</b>. En Servidores abre Usuarios y permisos, crea una cuenta y comparte su invitación en privado. Cerrar el reproductor mantiene el servidor activo.</p>
    <h4 id="receptor">Solo receptor</h4><p>Elige <b>Solo receptor → Usar como receptor</b>. El servidor de la Beta se detiene y pierde su inicio automático. Se conservan los invitados, las descargas y las conexiones. El servidor de Surco estable es independiente.</p>
    <h3>3. Comprueba la conexión</h3><p>En el equipo que escucha, abre <b>Servidores → Conectar con invitación</b>. Pega el código, conecta y revisa Biblioteca → Todo. Si tu invitación lo permite, descarga una canción y pruébala sin red. En <b>Plataformas</b> puedes vincular Spotify Premium y YouTube Music. Consulta la <a href="/guia.html">guía de uso</a> para configurar las cuentas.</p>
    <details><summary>Instalar desde la terminal</summary><p>Descarga el '''+link(DEB,'DEB')+''' y '''+link('SHA256SUMS','SHA256SUMS')+'''. Abre una terminal en la carpeta de descarga y comprueba el archivo antes de instalarlo:</p>'''+code('sha256sum --ignore-missing -c SHA256SUMS\nsudo apt install ./'+DEB)+'''<p>Abre Surco Beta y elige el modo. Para un servidor sin escritorio sigue el apartado Linux sin escritorio.</p></details>''')
    chapter(1,'''<h3>1. Prepara la cuenta y las dependencias</h3><p>Usa una cuenta normal con acceso a tu carpeta de música. Comprueba con <code>uname -m</code> que el equipo sea x86_64. Necesitas Python 3.9 o posterior con SSL, OpenSSL y certificados raíz. Instala los paquetes de tu distribución.</p>'''+
    ''.join('<details><summary>'+d+'</summary>'+code(cmd)+'</details>' for d,cmd in [
        ('Debian, Ubuntu y Mint','sudo apt update\nsudo apt install python3 openssl ca-certificates python3-mutagen qrencode tar gzip'),
        ('Arch Linux','sudo pacman -S --needed python openssl ca-certificates python-mutagen qrencode tar gzip'),
        ('Fedora','sudo dnf install python3 openssl ca-certificates python3-mutagen qrencode tar gzip'),
        ('Alpine','doas apk add python3 openssl ca-certificates py3-mutagen libqrencode-tools tar gzip')])+'''
    <p>En otras distribuciones instala los paquetes equivalentes. Para otra arquitectura compatible descarga las '''+link(SOURCE,'fuentes')+''' y, con Rust y Cargo instalados, ejecuta <code>sh dedicated/install-headless.sh "/ruta/a/Música"</code> dentro del proyecto extraído.</p>
    <h3>2. Instala sin interfaz</h3><p>En la carpeta de la descarga, reemplaza la ruta del ejemplo por la carpeta real. No uses sudo para el instalador.</p>'''+code('tar -xzf '+systems[1][4]+'\ncd Linux\nsh instalar-beta.sh "/ruta/a/Música"')+'''
    <h3>3. Revisa el arranque</h3><p>Con systemd comprueba <code>systemctl --user status surco-beta-server.service</code>. Para iniciar sin abrir sesión consulta <code>loginctl show-user "$USER" -p Linger</code>. Si indica no, usa <code>sudo loginctl enable-linger "$USER"</code>.</p><p>Sin systemd arranca en segundo plano. Para usar runit u OpenRC, instala con <code>sh instalar-beta.sh --manual "/ruta/a/Música"</code> y adapta los ejemplos de la carpeta init para ejecutar el comando <code>surco-beta-servidor run</code> con tu usuario.</p>
    <h3>4. Crea una invitación</h3><p>Espera a que el estado sea activo. Sustituye Ana por el nombre del invitado y quita --download si solo podrá escuchar.</p>'''+code('~/.local/bin/surco-beta-servidor status\n~/.local/bin/surco-beta-servidor invite Ana --download'))
    chapter(2,'''<p>Paquete de consola para Windows Server x64. Probado con Wine. La tarea de arranque queda pendiente de validación en Windows Server real.</p>
    <h3>1. Extrae el ZIP completo</h3><p>Guarda la carpeta Windows en una ubicación permanente y privada. Abre PowerShell dentro de ella, junto a servidor.cmd. Usa una cuenta que pueda leer la música.</p>
    <h3>2. Elige una carpeta</h3><p>Cambia la ruta de ejemplo por tu carpeta local. Espera hasta que el estado muestre <code>"ready": true</code>.</p>'''+code(r'.\servidor.cmd setup "D:\Musica"'+'\n'+r'.\servidor.cmd status')+'''
    <h3>3. Invita a otra persona</h3>'''+code(r'.\servidor.cmd invite Ana --download'+'\n'+r'.\servidor.cmd users')+r'''
    <h3>4. Configura el arranque</h3><p>Por defecto inicia con tu sesión. Para arrancar antes de iniciar sesión ejecuta <code>.\arranque.ps1</code> en PowerShell elevado con la misma cuenta. Requiere el Programador de tareas y permiso de inicio por lotes. Usa almacenamiento local sin EFS. Para quitar la tarea ejecuta <code>.\arranque.ps1 -Quitar</code>. Para desactivar el servidor usa <code>.\servidor.cmd disable</code> y para reactivarlo <code>.\servidor.cmd enable</code>.</p>''')
    chapter(3,'''<p>Android 8 o posterior con Termux de 64 bits y procesador ARM64. Es un servidor de consola. El instalador se probó en una simulación y queda pendiente la prueba en un teléfono físico.</p>
    <h3>1. Prepara el teléfono</h3><p>Instala Termux y Termux:Boot del mismo proveedor y abre ambas aplicaciones. En Termux comprueba que <code>uname -m</code> muestre <code>aarch64</code>. Guarda la descarga en Descargas.</p>
    <h3>2. Permite leer tus canciones</h3><p>Ejecuta estos comandos y acepta el permiso de almacenamiento de Android.</p>'''+code('pkg install python python-pip openssl-tool libqrencode tar\ntermux-setup-storage')+'''
    <h3>3. Instala el servidor</h3><p>Ajusta la última ruta si guardas tu música en otra carpeta.</p>'''+code('cd "$HOME"\ntar -xzf ~/storage/downloads/'+systems[3][4]+'\ncd Termux\nbash install-termux.sh /sdcard/Music')+'''
    <h3>4. Comprueba el acceso</h3><p>Permite a Termux funcionar en segundo plano. Espera a que el servidor esté activo antes de crear la invitación. Añade <code>--qr</code> para mostrar un QR.</p>'''+code('surco-beta-servidor status\nsurco-beta-servidor invite Ana --download')+'''<p>Termux:Boot inicia el servidor al reiniciar. Si ya tienes un servidor estable puedes usar su invitación sin instalar una segunda copia.</p>''')
    toc += '<a href="#windows-app">Windows con escritorio</a><a href="#android-app">Android reproductor</a>'
    chapters.append('<section id="windows-app"><h2>Windows con escritorio</h2>'
        + button('Surco-Beta-7.1-Windows-x64.exe')
        + '<p>Comprueba el SHA-256 del instalador con PowerShell y el archivo '
        + link('SHA256SUMS','SHA256SUMS') + '.</p>'
        + code('Get-FileHash .\\Surco-Beta-7.1-Windows-x64.exe -Algorithm SHA256')
        + '<ol><li>Ejecuta el instalador con tu cuenta habitual; no necesita permisos de administrador.</li><li>Abre Surco Beta y elige receptor, mixto o solo servidor.</li><li>En Biblioteca elige una carpeta local o conecta un servidor desde Servidores.</li></ol><p>El ecualizador de Spotify mediante PipeWire es exclusivo de Linux. La beta de Windows todavía requiere validación en equipos físicos.</p></section>')
    chapters.append('<section id="android-app"><h2>Android reproductor</h2>'
        + button('Surco-Beta-7.1-Android.apk')
        + '<ol><li>Verifica el SHA-256 con el archivo ' + link('SHA256SUMS','SHA256SUMS')
        + ' antes de instalar.</li><li>Autoriza temporalmente la instalación de APK desde tu navegador o gestor de archivos.</li><li>Abre Surco Beta y concede acceso al audio solo si quieres reproducir archivos locales.</li><li>Para bibliotecas remotas, introduce dirección, usuario y contraseña o una invitación compatible.</li></ol><p>La aplicación Android no incluye Spotify ni YouTube Music. Para compartir música desde el teléfono, sigue el apartado Termux.</p></section>')
    access=r"""<section id="acceso"><small>05 &nbsp; / &nbsp; ACCESO</small><h2>Conecta otro equipo</h2><ol><li>En el equipo que comparte, abre <b>Servidores → Modo de esta PC → Copiar dirección</b>. Si activaste Solo servidor, abre Surco Beta otra vez para ver el panel. En un servidor de consola usa el comando correspondiente.</li></ol><pre><code>Linux      ~/.local/bin/surco-beta-servidor address
Windows    .\servidor.cmd address
Termux     surco-beta-servidor address</code></pre><ol start="2"><li>En la otra PC con Surco Beta 7.1 actualizada, abre <b>Servidores → Conectar con invitación → Código Surco</b>. Pega la dirección completa. Si ya tienes un servidor, usa <b>+ Otro servidor</b>.</li><li>Cuando aparezcan los campos, escribe el usuario y contraseña del servidor y pulsa <b>Conectar</b>. Verás las canciones en Biblioteca → Todo. El dispositivo recuerda una clave de acceso. Usa únicamente equipos de confianza.</li></ol><h3>Si olvidaste la contraseña</h3><p>En el equipo servidor entra en Modo de esta PC, marca <b>Cambiar usuario y contraseña de acceso</b> y vuelve a activar el modo. En consola ejecuta el comando de abajo. Copia la nueva dirección y vuelve a vincular tus equipos.</p><pre><code>Linux      ~/.local/bin/surco-beta-servidor acceso
Windows    .\servidor.cmd acceso
Termux     surco-beta-servidor acceso</code></pre><p>Al actualizar desde una edición anterior vuelve a activar el modo o ejecuta el comando de cambio para crear tus datos. Las invitaciones y códigos generales previos siguen funcionando. Para tus amigos crea invitaciones con permisos individuales. Mantén privados el QR y el código de propietario.</p></section>"""
    (p/'instalacion.html').write_text(head+'Instalación por sistema · Surco Beta 7.1'+nav+'<main class="policy setup" id="inicio"><small>SURCO BETA 7.1</small><h1>Instalación paso a paso</h1><div class="extras">'+toc+'<a href="#acceso">Acceso y contraseña</a></div><p>Solo se comparte la carpeta que elijas. Mantén en privado las invitaciones y evita compartir carpetas con descargas personales. Spotify y YouTube Music se escuchan desde la cuenta de cada persona. El servidor debe estar encendido y conectado para escuchar a distancia.</p>'+''.join(chapters)+access+'<p>Consulta los <a href="'+release_url('MODOS.md')+'">comandos de permisos y revocación</a> o <a href="/#descargas">vuelve a Descargas</a>.</p></main>'+footer)
    return block
