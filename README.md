# Surco Beta 7.1

Reproductor nativo de música creado por **edgar lopez**, con código Rust y una interfaz propia. Reúne música local, servidores personales e integraciones experimentales con Spotify Premium y YouTube Music.

[Descargas](https://github.com/GaryQuinn08/Surco-Beta-7.1/releases) · [Guía de uso](docs/GUIA.md) · [Configuración de servicios](docs/CONFIGURACION.md) · [Instalación de servidores](dedicated/MODOS.md) · [Sitio del proyecto](https://surco-beta.web.app/)

## Estado de las plataformas

| Plataforma | Estado de esta publicación |
|---|---|
| Linux de escritorio | Beta 7.1 disponible. DEB x86-64 para Ubuntu 24.04, Mint 22 y sistemas compatibles con glibc 2.39 o posterior. |
| Servidor Linux sin interfaz | Instalación de consola; dependencias y arranque según la distribución. |
| Servidor Termux | Android con Termux; paquete ARM64 y arranque opcional con Termux:Boot. |
| Windows Server | Herramientas de servidor dedicadas. |
| Windows de escritorio | Nueva adaptación Beta 7.1 x64. Instalador separado de Surco estable; consulta las limitaciones más abajo. |
| Android | Beta 7.1, Android 8 o posterior, ARM64/ARM32/x86-64. Música local, servidores y descargas. Sin Spotify ni YouTube Music. |

La versión Beta se instala por separado de Surco estable. Cada descarga debe indicar su plataforma y versión; no cambies el nombre de un instalador antiguo para tratarlo como una Beta nueva.

## Funciones

- Biblioteca de archivos locales con portadas, artistas, álbumes y favoritos.
- Varias bibliotecas remotas y descargas sin conexión cuando el servidor lo permite.
- Servidores personales, usuarios, permisos e invitaciones individuales.
- Tres modos: solo servidor, mixto y solo receptor.
- Spotify Premium mediante Soloist, biblioteca, playlists, Me gusta y controles.
- Playlists y Me gusta en listas continuas con búsqueda por canción o artista.
- Copia privada opcional «Surco · Me gusta» para reproducir todos los favoritos con contexto de playlist.
- YouTube Music experimental, biblioteca autorizada con Google y filtro musical.
- Ecualizador, teclas multimedia en Linux y soporte de escrituras internacionales.
- Guía integrada, cachés limitadas y carga de portadas visibles.

Spotify y YouTube dependen de servicios externos. La cuenta, los permisos, los límites de las APIs y la disponibilidad de contenido pueden afectar su funcionamiento. El filtro de música puede omitir canciones o clasificar mal un video. El proyecto es independiente de Spotify y Google.

## Instalar en Linux

1. Descarga el DEB de la sección Releases y el archivo SHA256SUMS.
2. Comprueba la descarga con `sha256sum --ignore-missing -c SHA256SUMS`.
3. Instala con `sudo apt install ./surco-beta_0.10.0.beta7.1+modos7_amd64.deb`.
4. Abre Surco Beta y elige el modo de uso. Con F1 puedes volver al tutorial.
5. Al compartir tu música, crea tu usuario y contraseña y guárdalos en un gestor de contraseñas. Copia la dirección desde el servidor para conectar otros equipos.

Para una máquina sin interfaz, Windows Server o Termux, sigue [los pasos de cada sistema](dedicated/MODOS.md). Las distribuciones Linux pueden requerir paquetes equivalentes o compilar desde fuentes; no se garantiza que un mismo DEB funcione en todas.

## Instalar en Windows

1. Descarga `Surco-Beta-7.1-Windows-x64.exe` y comprueba su SHA-256 con `Get-FileHash` en PowerShell.
2. Ejecuta el instalador con tu cuenta habitual. No necesita permisos de administrador y crea «Surco Beta» separado de Surco estable.
3. Elige receptor, mixto o servidor. Al compartir música, configura tus propias credenciales.
4. Para Spotify sigue la guía integrada; Soloist se descarga de su fuente oficial cuando lo solicitas. El instalador no incluye claves ni sesiones.

El ecualizador de Spotify, las teclas multimedia mediante MPRIS y la representación avanzada de escrituras con Pango son funciones de Linux. En Windows Spotify usa salida directa y las fuentes dependen del sistema. La nueva adaptación se prueba en un entorno aislado con Wine; falta validarla completamente en equipos Windows físicos y con cuentas reales.

## Instalar en Android

1. Descarga `Surco-Beta-7.1-Android.apk` y comprueba su SHA-256.
2. Permite temporalmente a tu navegador o gestor de archivos instalar ese APK. Puedes retirar ese permiso después.
3. Abre «Surco Beta» y lee la guía inicial. Tiene almacenamiento y permisos independientes de Surco estable.
4. Autoriza lectura de audio si quieres usar tus archivos. Para servidores no necesitas ese permiso.
5. Introduce dirección completa, usuario y contraseña, o utiliza una invitación compatible. Las descargas requieren permiso del administrador.

Android se mantiene como un receptor ligero, sin Spotify ni YouTube Music. La revisión Android 7.1.1 añade filtro de carpetas indexadas por MediaStore, aleatorio, consulta de la cola y ecualizador nativo dependiente del dispositivo. Las Jams y la administración de servidores continúan en escritorio. Para convertir un teléfono en servidor, instala Termux y sigue la guía del servidor. [Guía completa de Android](android/README.md).

## Compilar

Usa una versión reciente de Rust compatible con la edición 2024 y Cargo.lock. En Ubuntu 24.04/Mint 22:

```sh
sudo apt install build-essential pkg-config libmpv2 libpangocairo-1.0-0 pipewire-bin libpipewire-0.3-modules fonts-noto-core fonts-noto-cjk fonts-noto-color-emoji python3-pip python3-requests python3-mutagen python3-dbus python3-gi xdg-utils xdg-user-dirs zenity libgl1 libegl1 libxkbcommon0 libx11-6 curl tar ca-certificates
sh linux/instalar-escritorio.sh
```

Para compilar solo el servidor Rust, sin escritorio:

```sh
cargo build --release --locked --features server --bin surco --bin surco-enlace
```

Los servicios persistentes necesitan también los auxiliares e instrucciones de `dedicated/`. Para Windows usa `windows/build.sh` con MinGW-w64 y NSIS. Define `SURCO_YOUTUBE_MODULES` con los módulos Python preparados y, opcionalmente, `SURCO_GOOGLE_DESKTOP_CLIENT` con un cliente público de escritorio. Las dependencias HTTP de Windows se descargan con versiones y hashes fijados. Las fuentes del cliente Android y sus requisitos están en [android/README.md](android/README.md). La integración Beta de escritorio está en `src/desktop/`.

## Cuentas y privacidad

Cada persona configura sus propias cuentas. Spotify requiere Premium, una clave personal de Soloist y un Client ID para la biblioteca. Soloist se obtiene de Spotify; no se distribuye su ejecutable ni ninguna clave personal en este repositorio.

Las ediciones Comunidad de escritorio incluyen configuración de cliente público de Google. Las compilaciones propias pueden necesitar registrar su cliente de escritorio. La autorización de cada usuario se almacena localmente y no se publica. La verificación y los cupos de Google son independientes de publicar el código.

No adjuntes sesiones, claves, códigos de servidor, música ni capturas con datos privados al reportar problemas. No se incluyen cuentas de demostración con acceso a servidores reales.

## Pruebas y limitaciones

La última corrección de Linux pasó 51 pruebas automatizadas y una prueba adicional de comunicación con Spotify simulada, además de revisión visual. La comprobación con cuentas reales requiere autorización del usuario; estas pruebas no garantizan el estado de las APIs externas ni garantizan todas las integraciones en los instaladores de Windows y Android.

```sh
cargo test --locked --features desktop --bin surco-beta
PYTHONPATH=linux python3 -B -m unittest discover -s tests
cargo test --locked --test music_folder
```

## Actualizar las guías web

Con Python y el paquete `markdown` instalado, ejecuta `python3 hosting/sitio.py` desde la raíz del proyecto. El generador actualiza la instalación, la guía y el manual sin sobrescribir la página de inicio. Los instaladores se enlazan a la release de GitHub en lugar de duplicarse en Firebase.

## Colaborar

Puedes abrir un issue, proponer cambios mediante un pull request, hacer un fork o dar una estrella al repositorio. Incluye plataforma, versión y pasos para reproducir el problema, con los datos privados eliminados.

## Licencia

Código propio bajo [MIT](LICENSE), con atribución a **edgar lopez**. Puedes modificarlo y redistribuirlo conservando el aviso de copyright y la licencia. Las dependencias y recursos de terceros mantienen sus propias licencias.
