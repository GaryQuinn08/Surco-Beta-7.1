# Surco Beta 7.1.1 para Android

Consulta la [guía de servidores](../dedicated/GUIA.md) para vincular la PC y Termux, descargar música y configurar el inicio automático.

Esta Beta es un **receptor de música local y servidores**, con descargas sin conexión. No incluye Spotify ni YouTube Music. Para servir música desde un teléfono utiliza Termux; no convierte la app Android en un servidor.

Se instala como `app.surco.beta`, separada de Surco estable (`app.surco.player`). Sus permisos, cuentas y descargas son independientes. El APK se firma con la clave de publicación del proyecto; esa clave nunca se incluye en el repositorio. La guía aparece al iniciar por primera vez y se puede reabrir tocando «Surco Beta».

## Acceso actual con usuario y contraseña

1. Copia del servidor su dirección completa de acceso, sin quitar la parte final. Dentro de casa puede ser una dirección HTTPS con información del certificado; por datos móviles usa la dirección remota que muestra Surco.
2. Abre Servidores → Añadir servidor → Introducir código. El formulario principal solicita dirección, usuario y contraseña.
3. Introduce las credenciales que configuraste en el servidor. Guárdalas en un lugar seguro. La app conserva la sesión privada, no la contraseña escrita.
4. Para invitaciones anteriores selecciona «Invitación o código». También puedes escanear los QR compatibles.
5. El servidor debe estar encendido. No compartas el acceso de administración; entrega invitaciones con los permisos adecuados.

## Todos tus servidores

**Todo** muestra en una lista la música local, los servidores disponibles y las copias sin conexión. Pulsa **+ Añadir servidor** y escanea el QR o pega la invitación. Repite el proceso con cada biblioteca. Toca la línea de servidores conectados y elige uno para cambiar su nombre u olvidarlo. **Servidores** muestra solo la música remota. Puedes buscar por nombre del servidor. Se pueden usar hasta ocho enlaces simultáneos por Internet, además de las conexiones HTTPS directas.

## Invitaciones individuales

En **Servidores** escanea el QR personal de tu administrador o introduce el código completo. El cliente admite invitaciones para escuchar sin descargar. Actualiza la biblioteca para que los botones reflejen los permisos vigentes. Una copia que ya hayas descargado se puede seguir reproduciendo sin conexión. La gestión de usuarios, los aportes y las Jams se hacen desde Linux o Windows.

## Música del teléfono

Instala el APK y abre **Teléfono → Buscar mi música**. Permite que Surco lea el audio. Se muestran las pistas que Android haya registrado como música. Si una pista no aparece, ponla en la carpeta Música del teléfono y pulsa actualizar. Puedes usar **Servidores** sin dar permiso para leer el teléfono.

En **Teléfono → Carpetas** puedes mostrar toda la música indexada por Android o solo una carpeta. El filtro se recuerda y también se aplica a las pistas locales en Todo; no excluye los servidores ni las descargas. Si la carpeta desaparece, vuelve a elegir Toda la música. No escanea rutas fuera de MediaStore.

Toca una canción para reproducirla y después la barra inferior para ver su portada y los controles. Activa aleatorio o repetición desde el reproductor; el ajuste se recuerda. **Cola** muestra las pistas y permite saltar a otra. **Ecualizador** usa el efecto nativo del teléfono y recuerda las bandas y la activación. Funciona con música local, descargas y servidores si el dispositivo permite el efecto; no requiere Spotify ni YouTube Music. El número de bandas depende del dispositivo. El menú de tres puntos incluye las favoritas y la información de la pista. La reproducción continúa en segundo plano. Las portadas se leen de las etiquetas de la canción. Los formatos disponibles dependen del dispositivo.

## Compatibilidad

Surco es una aplicación nativa para Android 8 o posterior. El paquete incluye ARM de 64 y 32 bits y x86 de 64 bits. La búsqueda, la validación del catálogo y el enlace remoto usan Rust. La interfaz, el lector QR y la reproducción usan las funciones de Android.

## Compilación

Usa JDK 21, Android SDK Platform 35, Build Tools 35, NDK r27d, Rust estable con los destinos `aarch64-linux-android`, `armv7-linux-androideabi` y `x86_64-linux-android`, y ZXing Core 3.5.3 de Maven Central. El SHA-256 de `core-3.5.3.jar` es `8d8064c1636fdaef7189dd9055c7d59950a8940a12f2293956446ec3c109fd82`.

Define JAVA_HOME, ANDROID_NDK_HOME, BUILD_TOOLS (directorio), ANDROID_JAR (android.jar), ZXING (archivo jar), SURCO_KEYSTORE (almacén PKCS12 con alias surco) y SURCO_STOREPASS. Los scripts usan Bash y zip. Dentro de android ejecuta

```sh
cargo test --locked --manifest-path core/Cargo.toml
# Pruebas Java sin dispositivo (QueueOrderTest y PairingTest):
javac -d /tmp/surco-tests src/app/surco/player/QueueOrder.java src/app/surco/player/Pairing.java tests/*.java
java -cp /tmp/surco-tests app.surco.player.QueueOrderTest
java -cp /tmp/surco-tests app.surco.player.PairingTest
bash native.sh
bash build.sh
```

El resultado es `build/Surco.apk`. Usa siempre la misma clave privada para publicar actualizaciones. El código fuente no incluye la clave de firma de esta versión. Para compilar las dos piezas de Linux en la raíz del proyecto, ejecuta

```sh
cargo build --release --locked --bin surco
cargo build --release --locked --features desktop --bin surco-enlace
cp target/release/surco target/release/surco-enlace android/pc/surco-telefono dedicated/
bash dedicated/install-linux.sh
```

El programa de Linux requiere Python 3, python3-gi, GTK 3, python3-qrcode, python3-pil, python3-cryptography para el código corto, OpenSSL, iproute2, xdg-user-dirs y Zenity. El instalador conserva el servidor base si ya estaba instalado y sustituye el lanzador y el componente de conexión remota.

Para el servidor Termux ejecuta `bash dedicated/build-termux.sh` desde la raíz del proyecto con el mismo entorno de Rust y NDK. Distribuye los binarios surco y surco-enlace de android/remote/target/aarch64-linux-android/release junto con android/pc/surco-telefono, dedicated/surco-servidor y dedicated/install-termux.sh. El ejecutable independiente usa desenrollado de pila para que las bibliotecas que detectan Android sin máquina virtual puedan continuar en Termux.
