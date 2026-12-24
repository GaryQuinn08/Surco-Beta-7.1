# Surco Beta 7.1 · Instalaciones

| Modo | Qué instala y comparte |
| --- | --- |
| 1. Solo servidor | Consola sin reproductor de escritorio. Comparte una carpeta de música local con invitaciones. No necesita vincular Spotify ni Google. |
| 2. Mixto | Reproductor nativo de Linux, varias bibliotecas remotas, Spotify Premium y YouTube Music. Ofrece únicamente la carpeta elegida. Cerrar el reproductor deja el servidor activo. |
| 3. Solo receptor | Reproductor de Linux con servidores, streaming y descargas permitidas. El servidor de la Beta queda apagado y sin inicio automático. Los archivos locales siguen disponibles de forma privada. |

Spotify y YouTube se reproducen con la cuenta de quien escucha. Las suscripciones, las sesiones y las bibliotecas remotas no se retransmiten a invitados. No elijas como carpeta compartida una ubicación con descargas privadas. Surco estable tiene su propio servidor, que sigue funcionando de manera independiente. Si quieres que el equipo entero deje de servir, revisa también los otros servicios instalados.

## Crea tu acceso personal

1. La primera vez que actives Solo servidor o Mixto, elige un usuario de 1 a 32 caracteres y una contraseña única de 12 a 128 caracteres. Escríbela dos veces. En la consola la contraseña se oculta al escribirla.
2. **Guarda bien tu usuario y tu contraseña en un gestor de contraseñas.** Surco no permite consultar después la contraseña original. No la pongas en comandos, capturas ni mensajes.
3. En el equipo servidor abre Modo de esta PC → Copiar dirección. En consola usa `surco-beta-servidor address` (en Linux puedes usar `~/.local/bin/surco-beta-servidor address`) o `.\servidor.cmd address` en Windows. Mantén privada esta dirección. No contiene la contraseña.
4. En otro equipo con la Beta de Linux actualizada abre Servidores → Conectar servidor → Pegar dirección. Escribe tus credenciales y pulsa Conectar. El equipo recuerda una clave de acceso equivalente, sin guardar tu contraseña original.
5. Si olvidas los datos, en la máquina servidor elige Cambiar usuario y contraseña de acceso y vuelve a activar el modo. En consola usa `surco-beta-servidor acceso` o `.\servidor.cmd acceso`. Copia la nueva dirección y vuelve a conectar los equipos personales. Las invitaciones independientes y los códigos generales anteriores conservan su acceso. Usa invitaciones individuales para amigos. Nunca compartas tu código general ni el QR de propietario.

Si actualizas una instalación anterior, activa de nuevo el modo para crear tus credenciales. No se modifica el servidor estable.

## Linux con escritorio

En la carpeta de descargas de esta edición, deja juntos el selector, el archivo de servidor Linux y el DEB. Ejecuta `sh instalar.sh` como usuario normal y elige 1, 2 o 3. Las opciones 2 y 3 instalan el mismo paquete para Linux x86-64 con apt y glibc 2.39 o posterior, como Ubuntu 24.04 y Mint 22. También puedes abrir directamente el DEB. En el primer inicio elige Solo servidor, Mixto o Solo receptor. Para Solo servidor selecciona la carpeta con Examinar y pulsa Activar solo servidor y cerrar. Vuelve a abrir la Beta para cambiar de modo o consultar el estado. Si ya usabas la Beta entra en Servidores → Modo de esta PC. Para compartir sin instalar el reproductor usa el paquete de consola. Si usas las fuentes, ejecuta `sh linux/instalar.sh` con las dependencias del manual.

En **Servidores → Modo de esta PC** puedes cambiar de opción sin reinstalar ni perder invitaciones. Detener pausa el servidor. Solo receptor desactiva también su arranque. En Mixto, comprueba Estado y luego entra en **Usuarios y permisos** para crear invitaciones. Para escuchar abre **Servidores → Conectar servidor → Pegar dirección** y escribe usuario y contraseña. En **Plataformas** configura tus servicios. Spotify requiere Premium y Soloist para audio y un Client ID para la biblioteca. Google puede limitar cuentas nuevas durante la verificación. Pulsa F1 para consultar el manual.

## Solo servidor en Linux sin escritorio

El paquete estático x86-64 funciona sin entorno gráfico ni systemd. Usa Python 3.9 o posterior con SSL, OpenSSL con soporte de -addext, certificados raíz y tar. Mutagen valida los aportes y qrencode permite mostrar un QR en la consola. En Debian y Ubuntu usa `sudo apt install python3 openssl ca-certificates python3-mutagen qrencode`. En Arch usa `sudo pacman -S --needed python openssl ca-certificates python-mutagen qrencode`. En Fedora usa `sudo dnf install python3 openssl ca-certificates python3-mutagen qrencode`. En Alpine usa `doas apk add python3 openssl ca-certificates py3-mutagen libqrencode-tools`.

```sh
tar -xzf Surco-Beta-Servidor-Linux-x86_64.tar.gz
cd Linux
sh instalar-beta.sh "/ruta/a/Música"
~/.local/bin/surco-beta-servidor status
~/.local/bin/surco-beta-servidor invite Ana --download
```

Con systemd se activa el servicio de usuario surco-beta-server.service. Para arrancar sin abrir sesión comprueba `loginctl show-user "$USER" -p Linger`. Si hace falta, ejecuta `sudo loginctl enable-linger "$USER"`. Sin systemd se inicia en segundo plano. Para OpenRC, runit u otro supervisor instala con `sh instalar-beta.sh --manual "/ruta/a/Música"` y configura el supervisor para ejecutar `/home/surco/.local/bin/surco-beta-servidor run` con el usuario propietario y su HOME. Adapta los ejemplos de init. No uses root. En otras arquitecturas compatibles instala Rust estable, Cargo, herramientas de compilación y ejecuta `sh dedicated/install-headless.sh "/ruta/a/Música"` desde las fuentes. El soporte depende de la arquitectura y las bibliotecas disponibles.

## Windows Server x64

Extrae el ZIP completo en una carpeta permanente privada, por ejemplo C:\SurcoBeta. Desde PowerShell en esa carpeta, usa una cuenta con permisos sobre la música.

```powershell
.\servidor.cmd setup "D:\Musica"
.\servidor.cmd status
.\servidor.cmd invite Ana --download
.\servidor.cmd users
```

Espera a que ready indique true. El inicio predeterminado es al iniciar sesión. Para arrancar antes de iniciar sesión, ejecuta opcionalmente `.\arranque.ps1` en PowerShell elevado con esa misma cuenta. Requiere el Programador de tareas y permiso para iniciar como tarea por lotes. Usa una carpeta local, sin unidades de red ni archivos EFS. El servicio se ejecuta con permisos limitados. Para quitar la tarea usa `.\arranque.ps1 -Quitar`. Usa `.\servidor.cmd disable` para detener y desactivar, y `.\servidor.cmd enable` para reactivar. El comando run permite usar otro supervisor en primer plano.

## Android con Termux

Se necesita Android 8 o posterior, procesador ARM64 y Termux de 64 bits. No es un APK. Instala Termux y Termux:Boot del mismo proveedor, abre ambas apps, concede acceso a música y permite el funcionamiento en segundo plano. Ejecuta en Termux lo siguiente, con el archivo guardado en Descargas.

```sh
pkg install python python-pip openssl-tool libqrencode tar
termux-setup-storage
cd "$HOME"
tar -xzf ~/storage/downloads/Surco-Beta-Servidor-Termux-arm64.tar.gz
cd Termux
bash install-termux.sh /sdcard/Music
surco-beta-servidor status
surco-beta-servidor invite Ana --download
```

Termux:Boot ejecuta ~/.termux/boot/61-surco-beta al reiniciar. Para desactivar ese arranque mueve el archivo fuera de la carpeta boot. La gestión de batería de Android puede suspender el servicio. El equipo servidor debe permanecer encendido y conectado. Para usar tu servidor Termux estable actual, basta con conectar su invitación en la Beta. Instalar otro servidor crea una identidad diferente.

## Invitaciones y privacidad

En Linux y Termux usa surco-beta-servidor y en Windows usa servidor.cmd. Los comandos users, invite, permissions, renew y revoke gestionan cuentas. Una invitación nueva solo permite escuchar por defecto. Añade --download, --upload o --jam según necesites. Al cambiar permisos, incluye todos los que quieras conservar. Para revocar usa `surco-beta-servidor revoke Ana`. En Linux y Termux puedes añadir --qr al crear una invitación. Reserva code para tus propios equipos. No publiques códigos, archivos de configuración ni carpetas de usuario.

El servidor usa conexiones cifradas mediante iroh y puede necesitar un retransmisor de Internet. No abras puertos públicos. Los códigos se conservan al reiniciar mientras mantengas el perfil. Cambiar la carpeta conserva los invitados y les permite acceder a la nueva selección. Para comprobar el instalador, desde la carpeta que contiene las descargas usa `sha256sum -c SHA256SUMS`.

## Entrar desde la red de casa

En el equipo servidor, configura el usuario y la contraseña y guárdalos en un lugar seguro. En una red de confianza elige **Activar y copiar HTTPS local**. En Linux o Termux usa `surco-beta-servidor https` y en Windows usa `servidor.cmd https`. Si acabas de actualizar, reinicia primero el servicio de la Beta.

En la otra PC abre **Servidores → Conectar servidor → Pegar dirección**, pega el enlace completo, incluido el fragmento que verifica el certificado, y escribe el usuario y la contraseña. Si cambia la IP local vuelve a copiar la dirección. Para cerrar el acceso local usa **Desactivar HTTPS local** o el comando `https-off`. Fuera de casa usa **Copiar dirección de Internet** o el comando `address`. No abras puertos en el router.
