# Servidor de Surco en Linux sin interfaz gráfica

Puedes instalarlo por SSH en un servidor dedicado, una computadora sin pantalla o un NAS con acceso a una terminal Linux. La música se queda en esa máquina. Tus amigos se conectan desde Windows, Linux o Android con una invitación individual. La PC desde donde administras el servidor puede estar apagada.

El servicio utiliza dos programas Rust y un controlador Python. No necesita monitor, tarjeta de sonido, GTK, X11, Wayland, navegador ni reproductor instalado. El paquete de Linux incluye los dos programas para x86-64. En otras arquitecturas usa la [compilación local](#compilar-en-el-equipo). El soporte depende de que Rust, Python y las bibliotecas del proyecto estén disponibles para el equipo.

## 1. Preparar la cuenta y la música

Entra por SSH con una cuenta normal que pueda leer la colección. Usa siempre esa cuenta para instalar, actualizar y administrar el servidor. Para los ejemplos de OpenRC o runit usamos el usuario `surco` con carpeta personal `/home/surco`. Si usas otra cuenta, adapta las rutas de esos ejemplos.

```sh
uname -m
mkdir -p "$HOME/Musica"
ls -ld "$HOME/Musica"
```

Copia música ahí o elige una carpeta existente, por ejemplo `/mnt/discos/Música`. Si está en un disco externo, comprueba que se monte al arrancar. La cuenta necesita poder recorrer los directorios y leer los archivos. Para aceptar aportes también necesita escribir en la biblioteca. No elijas la raíz del sistema ni tu carpeta personal completa.

## 2. Instalar dependencias

Usa solo el bloque de tu distribución. Estos comandos de administración se ejecutan con los privilegios habituales de tu sistema. Los pasos posteriores de Surco se ejecutan sin sudo.

**Debian, Ubuntu, Mint y derivados**

```sh
sudo apt update
sudo apt install python3 openssl ca-certificates curl tar gzip qrencode python3-mutagen
```

**Arch Linux y derivados**

```sh
sudo pacman -Syu --needed python openssl ca-certificates curl tar gzip qrencode python-mutagen
```

**Fedora**

```sh
sudo dnf install python3 openssl ca-certificates curl tar gzip qrencode python3-mutagen
```

**Alpine con el repositorio community habilitado**

```sh
doas apk add python3 openssl ca-certificates curl tar gzip libqrencode-tools py3-mutagen
```

En una instalación mínima sin `sudo` o `doas`, pide al administrador que instale las dependencias. En otras distribuciones busca Python 3.9 o posterior con SSL, OpenSSL con soporte para `req -addext`, certificados raíz y utilidades POSIX. Para descargar el paquete necesitas curl, tar y gzip. El comando `qrencode` es opcional si usas códigos de texto. Mutagen habilita la validación de los aportes.

## 3. Descargar e instalar

Para Linux **x86_64** se publica un paquete con los ejecutables Rust enlazados estáticamente. Si `uname -m` indica otra arquitectura, salta a [Compilar en el equipo](#compilar-en-el-equipo).

```sh
mkdir -p "$HOME/surco-instalacion"
cd "$HOME/surco-instalacion"
base=https://github.com/GaryQuinn08/Surco/releases/download/v0.9.0
archivo=Surco-Servidor-Linux-x86_64-0.9.0.tar.gz
curl -fLO "$base/$archivo"
curl -fLO "$base/Surco-0.9.0.sha256"
grep "  $archivo$" Surco-0.9.0.sha256 | sha256sum -c -
```

Continúa solo si la verificación indica `OK`. Cambia la ruta del último comando si usas otra carpeta.

```sh
tar -xzf "$archivo"
cd Surco-Linux
sh install-headless.sh "$HOME/Musica"
```

El instalador escribe en `~/.local/bin` y guarda la identidad en `~/.config/surco-servidor`. Si encuentra systemd de usuario, instala y activa el servicio. En los demás equipos inicia un proceso en segundo plano para la primera prueba. Para que siempre lo gestione otro supervisor, usa **en lugar del último comando** lo siguiente.

```sh
sh install-headless.sh --manual "$HOME/Musica"
```

Con `--manual` el servidor queda configurado y detenido. Puedes iniciarlo en la terminal con `~/.local/bin/surco-servidor run`. Abre otra sesión SSH para administrarlo. Si cierras el proceso se detiene el servicio. Para mantenerlo encendido, configura el [arranque automático](#arranque-automático).

## Compilar en el equipo

Esta ruta permite compilar para una arquitectura diferente, por ejemplo un servidor ARM64. Requiere Git, Rust estable reciente mediante Cargo, un compilador C y herramientas de compilación. En Debian o Ubuntu instala `build-essential git`. En Arch instala `base-devel git rust`. En Alpine usa `build-base git rust cargo`. Si tu versión de Rust es antigua consulta [rustup](https://rustup.rs/).

```sh
git clone --branch v0.9.0 --depth 1 https://github.com/GaryQuinn08/Surco.git
cd Surco
CARGO_BUILD_JOBS=2 sh dedicated/install-headless.sh "$HOME/Musica"
```

Dentro del repositorio el instalador compila únicamente `surco` y `surco-enlace` con la opción `server`. Si quieres instalar sin iniciar nada agrega `--manual` antes de la carpeta. En equipos con poca memoria usa `CARGO_BUILD_JOBS=1`.

## 4. Comprobar el servicio

```sh
~/.local/bin/surco-servidor status
```

Espera a ver **Surco activo.** El primer escaneo y la conexión pueden tardar. Para usar el acceso remoto se necesita Internet, DNS y una hora del sistema correcta. Surco mantiene el servidor HTTP interno en la dirección local del equipo. El cliente usa HTTPS y verifica la identidad del servidor dentro de un enlace cifrado de iroh, directo o mediante retransmisión. No expongas el puerto interno.

## Invitaciones y permisos

Desde una terminal privada y con la misma cuenta del servicio, elige una de estas opciones. Cada comando de creación utiliza un nombre distinto.

```sh
ctl="$HOME/.local/bin/surco-servidor"
"$ctl" invite "Ana"
"$ctl" invite "Leo" --download
"$ctl" invite "Sol" --download --upload --jam --qr
```

- Ana puede escuchar. Leo también puede descargar. Sol puede descargar, aportar canciones y participar en los anuncios de Jam.
- Sin `--qr` se imprime el código de texto. Con `--qr` se muestra un QR en la terminal. Maximiza la ventana si se corta. No publiques esta salida en registros, capturas ni incidencias.
- Para tus propios dispositivos usa `"$ctl" code` o `"$ctl" qr`. Son accesos generales con descarga. Para amigos utiliza siempre cuentas individuales.

En una PC abre **Servidores → Conectar con invitación** o **+ Otro servidor**, escribe un nombre, pega el código y pulsa **Conectar**. En Android abre **+ Añadir servidor** y escanea el QR o introduce el código. En **Todo** aparecerán las canciones junto a las de los otros servidores.

### Administrar invitados

```sh
ctl="$HOME/.local/bin/surco-servidor"
"$ctl" users
"$ctl" permissions "Ana" --download --jam
"$ctl" renew "Ana"
"$ctl" revoke "Leo"
```

`permissions` sustituye todos los permisos opcionales. Los que omitas quedan desactivados. Sin opciones se conserva únicamente la escucha. `renew` invalida la invitación anterior y genera otra que debes entregar en privado. `revoke` retira el acceso de esa cuenta. Las copias descargadas permanecen en cada dispositivo. El servidor debe estar activo para realizar estos cambios.

## Arranque automático

Elige **un solo** supervisor. Si ya arrancaste en segundo plano sin supervisor, detén ese proceso con `~/.local/bin/surco-servidor stop` antes de activar otro. No mezcles los comandos de control manual con un servicio supervisado.

### systemd de usuario

El instalador automático crea la unidad por ti. Puedes forzar esta modalidad con `sh install-headless.sh --systemd "$HOME/Musica"`. Si hace falta, un administrador puede habilitar el arranque antes del primer inicio de sesión mediante [loginctl enable-linger](https://man.archlinux.org/man/loginctl.1.en).

```sh
sudo loginctl enable-linger "$(id -un)"
loginctl show-user "$(id -un)" -p Linger
systemctl --user is-enabled surco-servidor.service
systemctl --user status surco-servidor.service
journalctl --user -u surco-servidor.service -n 50 --no-pager
```

Espera `Linger=yes` y `enabled`. Para reiniciar usa `systemctl --user restart surco-servidor`. Para detener y desactivar el arranque usa `systemctl --user disable --now surco-servidor`. Si falta el bus de usuario, inicia una sesión SSH directa con esa cuenta o usa el modo manual con un supervisor. El directorio personal debe estar disponible al arrancar.

### OpenRC

Instala con `--manual`. Desde la carpeta del instalador, revisa `init/surco.openrc`, en especial la cuenta y su directorio. Como administrador instala y activa el servicio. En Alpine puedes sustituir sudo por doas.

```sh
sudo install -m 755 init/surco.openrc /etc/init.d/surco
sudo rc-update add surco default
sudo rc-service surco start
sudo rc-service surco status
```

Para detener y desactivar usa `rc-service surco stop` y `rc-update del surco default` como administrador. El ejemplo requiere [supervise-daemon](https://github.com/OpenRC/openrc/blob/master/supervise-daemon-guide.md).

### runit en Void Linux

Instala con `--manual`. Ajusta el usuario y su carpeta en `init/run`. Desde la carpeta del instalador ejecuta lo siguiente como administrador, siguiendo el [manual de servicios de Void](https://docs.voidlinux.org/config/services/index.html).

```sh
sudo mkdir -p /etc/sv/surco
sudo install -m 755 init/run /etc/sv/surco/run
sudo ln -s /etc/sv/surco /var/service/surco
sudo sv status surco
```

Para detener y desactivar usa `sudo sv down surco` y elimina únicamente el enlace de activación con `sudo unlink /var/service/surco`. Si instalaste desde Git, los ejemplos de ambos supervisores se encuentran en `dedicated/init/`.

### Otros sistemas

Configura tu gestor para ejecutar `/home/surco/.local/bin/surco-servidor run` en primer plano con la cuenta correcta y su variable `HOME`. Debe poder leer la música, escribir su configuración y conectarse a Internet. Usa un reinicio con unos segundos de espera ante fallos. Si no tienes supervisor, los comandos `start`, `stop` y `restart` controlan un proceso en segundo plano. Este modo por sí solo no garantiza el arranque al reiniciar ni al cerrar SSH.

## Actualizaciones y solución de problemas

- **Actualizar.** Conserva una copia privada de `~/.config/surco-servidor`. Repite la instalación de la nueva versión en la misma cuenta sin indicar carpeta para mantener la actual. Si usas un supervisor externo, repite `--manual` y reinicia el servicio desde ese supervisor.
- **Cambiar carpeta.** Ejecuta `~/.local/bin/surco-servidor setup "/nueva/ruta" PC` y reinicia con el gestor correspondiente. En esta orden `PC` identifica un servidor Linux, incluso sin escritorio.
- **Se queda en Conectando.** Revisa la ruta, permisos, fecha, DNS y conectividad de salida. En modo manual comprueba el registro en `~/.config/surco-servidor/service.log` si arrancaste con `start`, o la salida de `run`.
- **No aparecen pistas.** Comprueba el montaje y los formatos. Pulsa **Actualizar biblioteca**. Si el propietario agregó archivos directamente al disco, actualiza con el acceso general o reinicia el servicio para volver a escanear.
- **Se filtró una invitación.** Usa `renew` o `revoke` para el usuario afectado. Si fue el código general consulta el procedimiento de rotación en la guía de servidores. No borres la configuración durante una actualización.
