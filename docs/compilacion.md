# Compilar Surco

Para usar la aplicación directamente descarga un [instalador](https://github.com/GaryQuinn08/Surco/releases). Aquí se explica cómo trabajar desde una copia del repositorio. Los comandos parten de la raíz del proyecto y usan Rust estable reciente, Cargo y los archivos de bloqueo incluidos.

```sh
git clone https://github.com/GaryQuinn08/Surco.git
cd Surco
```

## Dónde está cada componente

| Directorio | Función |
| --- | --- |
| `src/lib.rs` y `src/main.rs` | Lectura de etiquetas, catálogo de audio, portadas y servidor HTTP interno |
| `src/mobile_host.rs` y `src/mobile_link.rs` | Enlace remoto cifrado con iroh |
| `src/desktop/` | Interfaz de Linux y Windows, reproducción, ecualizador, servidores, descargas y Jams |
| `dedicated/` | Servicio persistente, cuentas, importaciones, instaladores y supervisores |
| `android/pc/surco-telefono` | Puente HTTPS compartido y panel opcional para Linux con escritorio |
| `android/core/`, `android/remote/` y `android/src/` | Búsqueda, conexión y reproductor nativo Android |
| `windows/`, `linux/` y `ui/` | Empaquetado de escritorio e interfaz web opcional |

## Servidor sin gráficos

Necesitas un compilador C y Rust. Para ejecutar el servicio instala Python 3.9 o posterior y OpenSSL. Consulta las [dependencias por distribución](servidor-linux.md). Para compilar y registrar el servicio con una sola orden ejecuta `sh dedicated/install-headless.sh "$HOME/Musica"` con una carpeta existente.

Si solo quieres generar los ejecutables, usa estos comandos.

```sh
cargo build --release --locked --features server --bin surco --bin surco-enlace
cargo tree --locked --features server --edges normal
```

La opción `server` no necesita egui ni libmpv. El primer ejecutable sirve el catálogo interno. El segundo transporta las conexiones. Para tener una identidad persistente y usuarios utiliza el controlador `surco-servidor`, instalado junto con sus módulos y los dos ejecutables.

Para crear los ejecutables portátiles en Linux x86-64 con rustup y musl-gcc instala también las herramientas de desarrollo de musl. En Debian y Ubuntu el paquete se llama `musl-tools`.

```sh
rustup target add x86_64-unknown-linux-musl
CC_x86_64_unknown_linux_musl=musl-gcc cargo build --release --locked \
  --target x86_64-unknown-linux-musl --features server --bin surco --bin surco-enlace
```

## Escritorio Linux

En Ubuntu 24.04 o Mint 22 puedes instalar las dependencias de ejecución y compilación así.

```sh
sudo apt install build-essential pkg-config libmpv2 libgl1 libegl1 libxkbcommon0 libwayland-client0 libx11-6 zenity python3 python3-gi gir1.2-gtk-3.0 python3-pil python3-qrcode python3-cryptography python3-mutagen openssl xdg-user-dirs iproute2
cargo build --release --locked --features desktop --bin surco-escritorio
./target/release/surco-escritorio
```

En otras distribuciones instala los equivalentes de libmpv con ABI 2, OpenGL, EGL, XKB y X11 o Wayland. Para agregar la aplicación al menú de tu cuenta ejecuta lo siguiente.

```sh
mkdir -p target/menu
cp target/release/surco-escritorio ui/icon-192.png linux/instalar-escritorio.sh target/menu/
sh target/menu/instalar-escritorio.sh
```

Para compartir desde esa máquina instala también el servicio persistente. El panel de escritorio usa systemd de usuario para iniciar y detener el servicio. En un sistema con otro supervisor contrólalo por terminal.

## Windows x64

La compilación cruzada parte de Linux y necesita rustup, MinGW-w64, NSIS 3 con soporte amd64-unicode, Python 3, pip, curl, 7z, tar, unzip y zstd.

```sh
bash windows/build.sh
```

El instalador se escribe en `target/win-dist/`. El script descarga Python integrado, libmpv y componentes auxiliares, y verifica sus huellas con `windows/sources.sha256` y `windows/requirements-win.txt`. El instalador se genera sin firma.

## Android y Termux

La [guía Android](../android/README.md) detalla las variables del SDK, el NDK, Java y la firma del APK. Para generar tu propio APK necesitas una clave privada propia. Una firma diferente impide actualizar encima del APK publicado. No desinstales una copia que contenga descargas que quieras conservar.

Para el servidor Termux prepara el NDK y el destino Android ARM64. El script genera los dos ejecutables en `android/remote/target/aarch64-linux-android/release/`.

```sh
rustup target add aarch64-linux-android
bash dedicated/build-termux.sh
mkdir -p target/Surco-Termux
cp android/remote/target/aarch64-linux-android/release/surco android/remote/target/aarch64-linux-android/release/surco-enlace target/Surco-Termux/
cp android/pc/surco-telefono dedicated/surco-servidor dedicated/surco_*.py dedicated/install-termux.sh target/Surco-Termux/
tar -czf target/Surco-Termux.tar.gz -C target Surco-Termux
```

## Pruebas

Instala Mutagen y cryptography en Python, además de OpenSSL y libmpv. Usa una carpeta temporal para las pruebas. Los casos que requieren música privada, dispositivos vinculados o una red externa se excluyen de la ejecución normal.

```sh
cargo fmt --all --check
cargo test --locked --features desktop
cargo test --locked --manifest-path android/core/Cargo.toml
cargo build --release --locked --features server --bin surco --bin surco-enlace
export SURCO_SERVER_BIN="$PWD/target/release/surco"
python3 -m unittest discover -s dedicated
python3 -m unittest discover -s android/pc
```

Antes de enviar cambios revisa `git status`. No incluyas credenciales, música, archivos de firma, estados de los servidores ni datos privados de prueba. Los avisos de terceros de cada plataforma se distribuyen en sus paquetes.
