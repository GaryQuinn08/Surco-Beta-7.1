# Surco Beta para Linux

Aplicación experimental independiente del Surco estable. La beta 7.1 para Linux reúne Spotify Premium, YouTube Music, tus archivos y tus servidores en una aplicación nativa. No necesitas instalar Surco estable antes.

## Guía de uso

Al abrir Surco Beta por primera vez, elige dónde tienes tu música. Puedes omitir el recorrido y volver con **F1** o **Guía de uso** en la barra lateral. El [manual completo](GUIA.md) también funciona sin conexión dentro del programa. Incluye 16 temas con pasos, motivos, comprobaciones y soluciones. Puedes buscar sin acentos, pulsar Intro para abrir la primera coincidencia y usar las flechas izquierda y derecha fuera del campo de búsqueda. Pulsa Esc para salir.

Para los archivos de tu PC, los servidores y YouTube Music puedes omitir Spotify. Si eliges Spotify, la **clave personal de Soloist** y Spotify Connect habilitan el audio. El **Client ID** de una aplicación Web API y la autorización de la cuenta permiten buscar y administrar la biblioteca. Usa la misma cuenta Premium en los dos trámites. Surco nunca necesita tu Client Secret.

Cada persona que instale esta beta por su cuenta debe usar su propia clave. La aplicación personal de Web API tiene un cupo limitado de cuentas autorizadas. Publicar Surco en GitHub no amplía ese cupo. Consulta la [autenticación de Soloist](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication) y los [niveles de acceso de Spotify](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers).

## Instalación

Elige un método. Si ya tienes **Surco Beta** en el menú de aplicaciones puedes abrirla directamente.

- **DEB para Linux x86-64** con glibc 2.39 o posterior (Mint 22, Ubuntu 24.04 y sistemas compatibles). Abre el archivo con el instalador de paquetes o ejecuta `sudo apt install ./surco-beta_0.10.0~beta7.1+modos7_amd64.deb`.
- **Compilar en Linux** con Rust estable y las dependencias de escritorio. En Mint o Ubuntu instala `sudo apt install build-essential pkg-config pipewire-bin libpipewire-0.3-modules libpangocairo-1.0-0 fonts-noto-core fonts-noto-cjk fonts-noto-color-emoji libmpv2 python3-pip python3-requests xdg-utils xdg-user-dirs zenity libgl1 libegl1 libxkbcommon0 libx11-6 python3 python3-mutagen python3-dbus python3-gi curl tar ca-certificates`. Con Rust y Cargo en la ruta, ejecuta `sh linux/instalar-escritorio.sh` como usuario normal. En otras distribuciones instala los paquetes equivalentes.

## Spotify Premium dentro de Surco Beta

Si la cuenta ya está vinculada, abre **Plataformas → Spotify Premium**. La barra inferior controla el audio de Spotify mientras el motor está abierto. Al terminar pulsa **Cerrar Spotify** para liberar memoria sin perder tu sesión. También se cierra al salir de Surco, al comenzar a reproducir otra fuente o después de diez minutos sin reproducción, salvo si hay una sala de dos personas abierta.

### Configuración inicial por equipo

1. Se necesita Linux con PipeWire o PulseAudio. El motor oficial se instala por separado. En **Plataformas → Spotify Premium** pulsa **Instalar Soloist** si aparece y espera a que finalice. Para instalarlo manualmente, ejecuta `sh instalar-soloist.sh` en la carpeta de descargas o `sh linux/instalar-soloist.sh` desde las fuentes. El DEB también incluye este script en `/usr/share/doc/surco-beta/instalar-soloist.sh`. Se descarga directamente desde Spotify para tu usuario. Utiliza el mismo script cuando Spotify exija una actualización.
2. En **Plataformas → Spotify Premium**, pulsa **Obtener clave** y, con tu cuenta Premium, genera una [clave personal de Spotify Soloist](https://developer.spotify.com/dashboard/soloist). Usa el navegador para esta configuración inicial. Pulsa **Guardar clave** y pégala en el campo protegido de tu PC. Nunca la envíes por chat.
3. Pon tu teléfono y la PC en la misma red de confianza. En la aplicación de Spotify del teléfono elige **Dispositivos → Surco Beta** y reproduce una canción. Si tienes otra salida seleccionada, usa **Escuchar aquí**. Soloist conserva la sesión si Spotify no la revoca.
4. Mira el título, artista, portada, progreso y las siguientes canciones. Usa la barra inferior para pausar, reanudar, adelantar, retroceder, ajustar el volumen o buscar un instante de la pista. Si cambias de sección, pulsa la portada inferior para volver.
5. En **Cola** pega un enlace de Spotify o un URI de canción, álbum, playlist o episodio para escucharlo. Guarda accesos con tus propios nombres o guarda lo que suena. **Buscar guardados** filtra tus accesos de esta beta. El audio de Spotify no se descarga como archivo, no se retransmite a los servidores y no pasa por las Jams de archivos locales. En Linux con PipeWire dispone de un ecualizador dedicado en la barra inferior.
6. **Cuenta → Desvincular el audio de Soloist** elimina la sesión, la clave local y la caché de Soloist de esta beta, tras confirmar. Para revocar la clave en Spotify, utiliza el panel en que la generaste. Mantén privados los datos de `~/.local/share/com.surco.beta/soloist` y `~/.cache/surco-beta/soloist`. Los controles se conectan al reproductor en la dirección local de la PC. Spotify Connect utiliza tu red local.

[Instrucciones oficiales de Spotify](https://developer.spotify.com/documentation/soloist/tutorials/getting-started) · [Controles de reproducción](https://developer.spotify.com/documentation/soloist/reference/websocket-api)

### Buscar y acceder a tu biblioteca de Spotify

La autorización para usar la biblioteca se hace por separado del audio. Si ya vinculaste Soloist, conserva esa sesión. Solo hace falta el navegador de la PC para autorizar la biblioteca. Usa siempre la misma cuenta.

1. En el [panel para desarrolladores de Spotify](https://developer.spotify.com/dashboard), crea una aplicación personal con **Create app**, por ejemplo «Surco Beta», o abre una app personal que ya tengas. Elige **Web API**. En **Redirect URIs** agrega exactamente `http://127.0.0.1:43827/callback`. Guarda los cambios.
2. Copia el **Client ID** de esa app. En **Plataformas → Spotify Premium → Cuenta**, pégalo y pulsa **Conectar biblioteca**. No uses el Client Secret ni la clave de Soloist aquí.
3. Revisa la autorización en el navegador y acepta si estás de acuerdo. La beta solicita leer y editar favoritos y playlists, consultar listas colaborativas y ver el historial y los artistas y canciones más escuchados. Si vienes de la beta 3, pulsa **Cuenta → Volver a autorizar** para habilitar los permisos nuevos. Cuando veas «Biblioteca conectada», cierra la pestaña. No compartas la URL de retorno.
4. En **Buscar**, escribe el título o artista, pulsa Intro y elige una canción para escucharla. En **Mis playlists** pulsa el nombre para ver las canciones o el botón de reproducción para escuchar la lista completa. En **Me gusta** verás tus canciones guardadas en Spotify. El signo **+** añade una pista a la cola. En las canciones pulsa **•••** para ver más opciones, incluido el enlace externo a Spotify.
5. Recorre playlists y Me gusta en una lista continua. Busca dentro de ellas por canción o artista. Solo se dibujan las filas visibles y se mantienen pocas portadas en memoria. Al reproducir Me gusta, Surco propone una copia privada administrada para conservar la cola completa. Consulta los detalles de permisos y reproducción en el manual. Spotify determina qué canciones y playlists están disponibles para la cuenta. El reproductor y el catálogo requieren conexión. Las ediciones que hagas se guardan en tu cuenta de Spotify.
6. Para borrar el acceso local a la biblioteca, pulsa **Cuenta → Cerrar sesión de la biblioteca en esta PC**. Para quitar también el audio usa **Desvincular el audio de Soloist**. Puedes revocar el acceso de la aplicación desde [tu cuenta de Spotify](https://www.spotify.com/account/apps/). Se conserva el Client ID público para volver a conectar.

La sesión de la biblioteca se renueva automáticamente mientras Spotify lo permita. Se guarda en un archivo privado de tu usuario en `~/.config/surco-beta/spotify-web/`. No lo compartas ni lo incluyas en copias públicas. Si Spotify revoca el acceso, pulsa **Volver a autorizar**. Si falla el retorno, comprueba que la dirección registrada coincida exactamente y que el puerto local 43827 esté libre. Surco solo escucha en la propia PC durante la autorización.

[Registro de aplicaciones](https://developer.spotify.com/personal/documentation/web-api/concepts/apps) · [Autorización con PKCE](https://developer.spotify.com/personal/documentation/web-api/concepts/authorization-code-pkce-flow) · [Acceso a playlists](https://developer.spotify.com/personal/documentation/web-api/reference/get-playlists-items)

### Escuchar con alguien que usa Spotify oficial

1. En **Plataformas → Spotify Premium → Jam**, usa la tarjeta **Jam de Spotify**. Para participar a distancia, ambos necesitan Premium. Tu amigo puede quedarse en Spotify oficial.
2. La Jam se inicia o acepta en el cliente oficial de Spotify. Si tu amigo la inicia, pega el enlace de invitación de Spotify y pulsa **Abrir invitación**. El sistema abrirá Spotify o el navegador. Si tú eres anfitrión, crea la Jam y comparte la invitación desde Spotify oficial.
3. En Spotify elige **Surco Beta** en Dispositivos si aparece disponible para esa sesión. Confirma en Spotify que la Jam sigue abierta. El indicador de dispositivo activo de Soloist solo confirma la salida de audio de la PC.
4. Marca la opción de **añadir a la cola sin cambiar de dispositivo**. En esa modalidad los clics en canciones y **+** envían la pista a la cola de Soloist. Comprueba con tu amigo si aparece en la Jam oficial. Desmarca la opción al terminar.
5. Si Spotify impide la transferencia o desconecta la Jam, continúa en el cliente oficial. La interfaz pública de Soloist permite reproducir y añadir a la cola, pero no ofrece funciones para crear, aceptar, verificar ni administrar la Jam oficial directamente desde Surco. No se garantiza que se mantenga al cambiar de dispositivo o apagar el teléfono del anfitrión.

[Jam de Spotify](https://support.spotify.com/mx/article/jam/) · [Controles de Soloist](https://developer.spotify.com/personal/documentation/soloist/reference/websocket-api)

### Compartir una playlist con alguien que usa Spotify oficial

En **Mis playlists → Nueva playlist** activa **Colaborativa**, elige un nombre y guarda. En la lista pulsa **Abrir en Spotify** y usa **Invitar a colaboradores** en el cliente oficial. El enlace normal de la playlist no da acceso de edición. Una vez aceptada la invitación, tu amigo puede añadir música desde Spotify y tú desde Surco con **••• → Añadir a playlist**. Actualiza la lista con la flecha circular. Esta opción comparte canciones, sin sincronizar la reproducción.

### Sala de Surco con dos cuentas de Spotify

Ambas personas necesitan Surco Beta 4 o posterior para Linux y su propia sesión Premium activa en Soloist. Se pueden conectar dentro de la red local o por Internet.

1. En **Spotify Premium → Jam** desmarca el modo de cola de la Jam oficial. Escribe un nombre de hasta 24 caracteres y pulsa **Crear por Internet** o **En red local**. Copia la invitación privada y pásala a una sola persona de confianza.
2. La otra persona escribe su nombre, pega la invitación que empieza por `duo1-` y pulsa **Unirme y escuchar**. Solo funciona mientras el anfitrión mantenga abierta la sala. Estos códigos son exclusivos de Surco.
3. Los dos pueden aportar canciones con **+** desde el catálogo. El anfitrión reproduce una canción o selecciona una pista de la cola compartida para empezar. Puede mover, quitar y saltar pistas, pausar o adelantar. Cada uno controla su volumen.
4. Para finalizar pulsa **Terminar sala** o **Salir**. La cola editable personal vuelve a estar disponible. Al cambiar a la música local se cierra Soloist y la sala.

La sala comparte nombres, identificadores y títulos de las pistas elegidas, estado y posición a través de una conexión cifrada. Por Internet puede usar un retransmisor de iroh. Cada PC recibe el audio directamente de Spotify. Las claves, la biblioteca completa y los archivos de audio permanecen fuera de la conexión entre participantes. La sincronización es aproximada y depende de la red y de que la canción esté disponible para ambas cuentas.

### Biblioteca y controles

- En **Buscar**, elige canciones, artistas o álbumes. Pulsa el artista para ver su discografía y un álbum para abrir sus pistas. El menú **•••** también permite explorar el artista principal o el álbum de una canción.
- El corazón guarda una pista en **Me gusta** o permite quitarla con confirmación. **Mis playlists** permite crear y renombrar listas. En una pista usa **•••** para añadirla, moverla o eliminar sus apariciones de una lista que puedas editar.
- **Historial** consulta hasta 50 reproducciones recientes de Spotify. **Para ti** muestra los lanzamientos de tres de tus artistas frecuentes y tus temas más escuchados de las últimas cuatro semanas. Estas sugerencias se basan en los datos que proporciona la cuenta personal. No hay un motor de análisis funcionando en segundo plano.
- Usa los controles de la barra inferior para activar el orden aleatorio o alternar entre repetir la lista, repetir canción y desactivar la repetición. La disponibilidad depende de Spotify y el contexto que se reproduce.
- **Cola** muestra los próximos temas de Spotify y una cola editable de Surco. Fuera de una sala, **+** envía una canción directamente a Spotify. Desde **•••** puedes colocar canciones al principio o al final de la cola editable, reordenarlas o quitarlas antes de reproducirlas. La cola editable está en memoria. Soloist no permite reorganizar ni retirar las canciones ya entregadas a la cola oficial.

## Google en la edición Comunidad

En **Plataformas → YouTube Music → Cuenta** pulsa **Iniciar sesión con Google** y revisa el canal y el permiso de lectura. El instalador Comunidad ya está configurado. La verificación de la aplicación sigue pendiente. Google puede mostrar una advertencia o limitar el acceso a cuentas nuevas. Si el acceso está bloqueado puedes continuar con archivos locales y búsqueda pública. No envíes códigos, contraseñas ni archivos de autorización a soporte. Para recibir ayuda escribe a surco-beta-asistencia@googlegroups.com.

## Controles multimedia en Linux

La Beta 7.1 registra Surco en MPRIS durante la reproducción. Usa las teclas multimedia del escritorio para pausar, continuar o cambiar de pista sin enfocar la ventana. Los controles del escritorio también admiten volumen y posición. Si hay otros reproductores activos, selecciona Surco Beta en el panel de sonido. Las teclas de volumen general siguen ajustando el volumen de Linux.

## YouTube Music

Con **Reproducción automática** activada, al final de la cola de YouTube Music se proponen hasta cinco canciones relacionadas con la última pista. Surco elige entre los primeros resultados musicales, evita repetir lo que ya está en la cola o en recientes y da prioridad a Repetir y a las pistas añadidas manualmente. La función se puede desactivar y no se usa en Jams ni con archivos locales. Si no hay recomendaciones disponibles, la reproducción termina. Durante una sesión de radio larga se conservan hasta 200 entradas en la cola.

[Sitio de Surco Beta](https://surco-beta.web.app/) · [Privacidad](https://surco-beta.web.app/privacidad)


1. En **Plataformas → YouTube Music** busca por canción o artista, o pega el enlace de una pista o playlist pública. La búsqueda devuelve hasta 50 canciones por consulta. Selecciona una para reproducir desde esa posición. La barra inferior permite pausar, cambiar de pista, desplazarte y ecualizar. Puedes minimizar la ventana.
2. La onda junto al título genera una mezcla. El marcador guarda una referencia en **Guardadas** de esta PC. El corazón de la barra inferior guarda la canción en Me gusta de tu cuenta tras revisar el permiso adicional de Google y **+** añade una pista a la cola. Las últimas 50 pistas aparecen en **Recientes**. Para borrar ese historial entra en **Cuenta**. No se descargan archivos de audio ni se retransmiten en las Jams.
3. En **Cuenta → Iniciar sesión con Google**, elige tu canal y concede permiso de lectura. Si la distribución carece de cliente de Google, puedes escuchar el catálogo público sin cuenta. Para conectar tu biblioteca usa **Cuenta y privacidad → Configurar cliente propio de escritorio** y selecciona un archivo de Google Cloud.
4. **Me gusta** incluye pistas de la categoría Música con señales adicionales de publicación musical. Se omiten videos ambiguos, emisiones en directo y pistas menores de 45 segundos o mayores de 20 minutos. El filtro puede omitir canciones y equivocarse si un video está mal etiquetado. **Artistas** y **Álbumes** agrupan coincidencias de Me gusta. Solo se muestran álbumes identificados. **Mis playlists** revisa las listas propias y muestra la portada de la primera pista aceptada. Las listas guardadas de otros canales pueden faltar. Las entradas locales anteriores sin clasificación quedan ocultas.
5. La primera consulta puede tardar mientras se filtran las páginas. La vista carga hasta 50 filas por página. El índice local se reutiliza durante 30 minutos y se puede regenerar con **Actualizar**. Se procesan hasta 1 000 Me gusta por el límite de Google y se conservan hasta 1 000 coincidencias por lista. Al desvincular se borran la sesión y el índice. Los favoritos y recientes de esta PC se gestionan por separado. Para retirar el permiso usa [Google](https://myaccount.google.com/connections).
6. **Para quienes distribuyen una versión propia**. Las fuentes no incluyen credenciales. El instalador Comunidad de Linux incluye un cliente OAuth de escritorio exclusivo de la distribución. No contiene sesiones de usuarios. El cliente se considera público y sus parámetros pueden extraerse. Cada distribución independiente debe usar un cliente propio. Habilita YouTube Data API v3, configura Google Auth Platform y crea un cliente para aplicaciones de escritorio. Para pruebas añade los correos autorizados. Una instalación administrada puede colocar el JSON de escritorio en `/usr/lib/surco-beta/google-desktop.json` fuera de las fuentes, sin datos de la cuenta ni tokens. Todo archivo distribuido con una aplicación de escritorio se puede leer. Nunca uses credenciales de servidor ni subas claves al repositorio. Una configuración personal tiene prioridad. El cliente usa PKCE, retorno local y el permiso youtube.readonly. En modo de pruebas Google puede requerir una nueva autorización cada siete días. El acceso general requiere completar la configuración pública y la revisión aplicable de Google.
7. **Antes de distribuir** revisa las [políticas de YouTube](https://developers.google.com/youtube/terms/developer-policies), en particular las restricciones sobre audio separado y reproducción en segundo plano. Esta integración experimental no tiene aprobación pública de Google. Los borradores de sitio y privacidad se incluyen en las fuentes para revisar antes de publicar.

La aplicación usa Rust y libmpv. Los auxiliares temporales de Python usan [ytmusicapi](https://github.com/sigma67/ytmusicapi) y [yt-dlp](https://github.com/yt-dlp/yt-dlp) para el catálogo y la resolución de audio. No requieren una clave de Google Cloud. El DEB incluye las bibliotecas. Al instalar desde fuentes se comprueban las versiones y huellas de los paquetes antes de colocarlos en `~/.local/lib/surco-beta/yt6`. Se requiere Python 3.10 o posterior. Para elegir el JSON se usa Zenity. Surco Beta es un proyecto independiente sin afiliación con Google o YouTube.

## Archivos y servidores

Consulta [los tres modos de instalación](dedicated/MODOS.md). En Linux usa Servidores → Modo de esta PC para elegir Solo servidor, Mixto o Solo receptor. Al compartir por primera vez crea un usuario y contraseña. Guárdalos en un gestor de contraseñas. Con Copiar dirección puedes conectar otro equipo usando tus credenciales. Para tus amigos crea invitaciones individuales.

Para escuchar archivos elige **Carpeta local**. Para tus servidores usa **Servidores → Conectar servidor → Pegar dirección** y escribe usuario y contraseña. **Explorar** permite buscar en catálogos con descargas autorizadas.

## Uso de memoria y datos

La beta limita la caché de portadas y usa un único motor de audio a la vez. Puede preparar el enlace siguiente durante los últimos 14 segundos de una pista. El auxiliar se cierra tras la consulta. Cierra la ventana de cuenta cuando ya no la necesites para liberar su memoria. Spotify Soloist utiliza un proceso propio y un máximo configurado de 100 MB de caché en disco. El catálogo de Spotify conserva como máximo 32 miniaturas de 80 píxeles y las libera al cerrar el motor. La portada principal conserva su resolución de 192 píxeles.

La beta mantiene las conexiones en `~/.config/surco-beta`, las preferencias y descargas en `${XDG_DATA_HOME:-$HOME/.local/share}/com.surco.beta`. Los archivos guardados desde Explorar van a la subcarpeta **Surco Beta** de la carpeta elegida. El navegador conserva sus propias sesiones y su historial. No compartas tus archivos privados de configuración.

## Desinstalación

Antes de desinstalar elige Solo receptor para detener el servidor de la Beta y desactivar el inicio automático. Cierra Surco Beta. Si instalaste el DEB usa `sudo apt remove surco-beta`. Para la instalación por usuario elimina únicamente `~/.local/bin/surco-beta`, `~/.local/share/applications/com.surco.Beta.desktop` y `~/.local/share/icons/hicolor/scalable/apps/com.surco.Beta.svg` (ajusta la ruta si personalizaste XDG_DATA_HOME). Si instalaste Soloist con este script, sus archivos se encuentran en `~/.local/lib/surco-beta`. Ambos métodos conservan las preferencias y las descargas.


## Desarrollo de la Beta 7

Desde la carpeta de las fuentes ejecuta `cargo build --locked --release --features desktop --bin surco-beta`. Para probar los filtros usa `python3 -B tests/test_music_filter.py`. Para probar la aplicación ejecuta `cargo test --locked --features desktop --bin surco-beta`. La prueba opcional `google_library_live` requiere una cuenta vinculada y se omite por defecto. No incluyas capturas, configuraciones ni datos de cuentas reales al compartir cambios.

## Autoría y licencia

Creador de Surco Beta 7 · edgar lopez · © 2026.

El código propio de esta beta se distribuye bajo la licencia MIT. Puedes estudiarlo, modificarlo y redistribuirlo. Conserva el aviso de autoría y el texto de LICENSE en las copias o partes sustanciales. Las dependencias, marcas y servicios externos conservan sus condiciones respectivas. No se conceden derechos sobre grabaciones ni sobre contenido ajeno.
