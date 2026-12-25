# Cambios de Surco Beta 7.1

## Revisión 2026-12-25 (código fuente)

- Selección de carpetas locales con recuperación de la ruta ante errores y acceso desde la biblioteca vacía.
- Guías web y selector Linux alineados con los nombres de los instaladores de la release 7.1.
- Pruebas de regresión de rutas con espacios y acentos y enlaces del sitio.
- Identificación de la revisión local 2026-12-25 en la ventana y mediante `--version`.

## Cambios publicados

- Nueva adaptación Windows x64 con instalador y perfil separados de Surco estable.
- Android Beta independiente para música local, servidores y descargas; acceso con usuario y contraseña, QR compatible y guía inicial. Sin Spotify ni YouTube Music.
- Tres modos de uso y configuración de acceso a servidores.
- Listas continuas y búsqueda por título o artista en playlists y Me gusta.
- Corazón en la barra de reproducción y permisos explícitos para favoritos de Google.
- Ecualizador de Spotify mediante PipeWire en Linux.
- Correcciones de apertura del navegador y tipografía internacional.
- Conservación del contexto de playlists y copia privada opcional de Me gusta.
- Confirmación del estado de aleatorio y repetición, y conservación de comandos al iniciar Soloist.

La edición compilada de Linux usa la revisión de paquete `0.10.0~beta7.1+modos7`. El número `0.9.0` de Cargo sigue siendo la versión interna del núcleo compartido; no identifica por sí solo las funciones de cada instalador.
