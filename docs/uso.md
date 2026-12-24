# Manual de Surco para escritorio

En **Biblioteca**, elige **Todo** para reunir la música local, las descargas y todos los servidores conectados, **Esta PC** para escuchar solo archivos locales o el nombre del servidor para escuchar únicamente su catálogo. La misma selección se aplica a las búsquedas, los álbumes, los artistas y las favoritas. Puedes cambiarla sin interrumpir la canción actual.

En **Servidores** hay dos controles independientes.

- **Mis servidores** muestra el estado, las canciones y los permisos de cada conexión. Usa **+ Otro servidor** para agregar cada invitación con un nombre, por ejemplo Termux o Luna. Las bibliotecas se conectan en paralelo cuando abres Surco. Si una tarda en responder, las demás ya están disponibles. Puedes buscar por nombre del servidor o elegirlo encima de la lista. Con tres o más conexiones usa **Por servidor**.
- **Desconectar** pausa solo esa biblioteca hasta que elijas **Reconectar**. **Olvidar** quita el acceso guardado. Se conservan las descargas. Si recibes otra invitación del mismo servidor, vuelve a agregarla para renovar el acceso. Cada canción conserva los permisos de su origen. Si dos servidores ofrecen el mismo tema, aparecerá una fila por servidor.
- **Compartir desde esta PC** controla el servidor permanente de Linux, si está instalado. **Solo recibir** detiene ese servicio y desactiva el inicio automático. **Recibir y compartir** lo inicia y vuelve a activar el arranque con la PC. El reproductor sigue recibiendo música en ambos modos. Solo se publica la carpeta local seleccionada en **Códigos QR y carpeta**. Para configurar el servicio permanente en otra computadora consulta la [guía de servidores](../dedicated/GUIA.md).

Puedes pegar el código completo de Surco, introducir la dirección HTTPS y la contraseña de un servidor Surco propio o conectarte a un servidor compatible con [Subsonic](https://opensubsonic.github.io/docs/endpoints/search3/) por HTTPS. Para este último indica la dirección base sin la ruta de la API, el usuario y la contraseña. Si el servidor admite [claves de API](https://opensubsonic.github.io/docs/extensions/apikeyauth/), deja el usuario en blanco e introduce tu clave. El servidor debe permitir la consulta completa con búsqueda vacía, las portadas y la reproducción del archivo original. La aplicación valida los certificados HTTPS. Mantén en privado tus códigos y claves.

Pulsa **Actualizar biblioteca** para buscar cambios. El servidor de esta PC sigue compartiendo exclusivamente su carpeta de música. En una Jam puedes compartir los archivos locales que hayas elegido para tu biblioteca.

## Usuarios y permisos

En **Servidores → Usuarios y permisos** elige **Esta PC** o **Termux**. La PC puede administrar Termux aunque el servidor de música de Linux esté detenido. El servidor que elijas debe estar encendido y vinculado como administrador. Cada uno tiene su propia lista. Para dar acceso a los dos, crea una invitación en cada uno.

1. Pulsa **Crear usuario**, escribe un nombre único y selecciona los permisos. De inicio, esa persona solo podrá ver la biblioteca y escuchar música.
2. Pulsa **Crear invitación**. Copia el código privado en ese momento o muestra el QR. En otra PC se pega en **Servidores → Otro servidor → Código Surco**. En Android 0.9.0 se escanea en **Servidores**. Cada invitación funciona como una contraseña. Cualquiera que tenga una copia podrá usar los permisos de esa persona.
3. Pulsa **Editar** y luego **Guardar cambios** para modificar los permisos sin emitir otra invitación. El servidor comprueba los permisos en cada solicitud. Los controles de Linux se actualizan automáticamente, normalmente en 25 segundos. En Android pulsa **Actualizar**.
4. **Renovar invitación** invalida el código y las sesiones anteriores de esa cuenta. **Revocar** retira su acceso a este servidor. Ambas acciones requieren confirmación. Si perdiste el código, renuévalo. El servidor guarda una huella de la clave, no el código recuperable.

**Descargar** habilita las copias sin conexión en Surco. Desactivarlo no borra archivos guardados ni impide grabar el sonido de una reproducción. **Aportar** permite enviar un archivo de audio desde el escritorio con **Servidores → Aportar música y Jams → Aportar una canción**. La carpeta `Aportes` del servidor recibe una copia de hasta 256 MB por pista. Se admiten MP3, FLAC, WAV, OGG, Opus y M4A compatibles. Se valida el audio y se evita repetir un aporte idéntico. No se concede acceso para borrar canciones ni administrar usuarios.

**Jams** permite publicar y encontrar invitaciones en ese servidor desde Linux. Crea una Jam **Por Internet** y pulsa **Anunciar mi Jam** en el panel del servidor. La otra persona pulsa **Buscar Jam** y **Unirme**. El administrador usa **Usuarios y permisos** y los invitados usan **Aportar música y Jams**. El anuncio dura tres minutos. La sesión entre las dos PC sigue siendo independiente. Retirar el permiso no interrumpe una Jam ya conectada ni las invitaciones compartidas por otros medios.

**En línea** indica actividad de la cuenta durante los últimos 65 segundos. Linux avisa periódicamente mientras está conectado. En Android cuentan las solicitudes al servidor. Varias sesiones con la misma invitación aparecen como una sola persona.

**Importante.** Los QR y códigos generales anteriores siguen funcionando como antes y permiten descargar. No los compartas con invitados. Si alguien ya tiene el código general, primero revoca el acceso general a ese servidor y vuelve a vincular tus dispositivos. Después crea las invitaciones personales. Los cambios de permisos tampoco retiran copias ya descargadas. Mantén en privado el archivo de administración de Termux.

## Explorar y guardar música desde Linux

1. Abre **Explorar** y busca por canción, artista o álbum. **Todos** consulta Wikimedia Commons e Internet Archive. También puedes pegar una ficha de Internet Archive con la ruta `/details/`, un enlace de Wikimedia con `?curid=` o una pista de Jamendo con `/track/`.
2. Pulsa el botón de reproducción para escuchar antes de descargar. La línea de la fuente abre la ficha original. Los catálogos también contienen grabaciones de voz y otros sonidos.
3. En **Guardar en**, elige **Esta PC** o **Termux** y pulsa **Descargar** junto al título. El destino se elige antes de cada descarga y se mantiene mientras la aplicación está abierta.
4. Con **Esta PC** la pista aparece en **Biblioteca → Esta PC** y puedes escucharla sin conexión. El archivo queda en la subcarpeta `Surco` de la carpeta de música seleccionada. Si ya la compartes desde tu PC, también se actualiza ese servidor.
5. Con **Termux** espera el aviso de que puedes cerrar Surco. El teléfono descarga directamente y debe permanecer encendido y conectado a Internet. Busca la pista en **Biblioteca → Termux**. Si cerraste la aplicación, vuelve a abrirla y pulsa **Actualizar biblioteca**. Para conservar una copia en la PC usa la flecha de descarga de esa biblioteca.

Surco admite una descarga de catálogo a la vez por destino, de hasta 256 MB por pista. Verifica de nuevo la fuente y su licencia antes de guardar. Repetir una descarga de la misma pista en el mismo destino evita crear otra copia. Junto al audio se conserva `origen.json` con los créditos y la licencia. Se conservan las portadas integradas y, cuando la fuente proporciona una imagen compatible, se intenta guardar también. Revisa la licencia antes de compartir o modificar cualquier grabación.

**Jamendo** requiere tu propio [identificador de cliente](https://devportal.jamendo.com/). Escríbelo en la pestaña correspondiente durante la sesión. Solo se muestran pistas con permiso de descarga y licencia reconocida. Al elegir Termux, el servidor recibe el identificador para solicitar esa pista. **YouTube ↗** abre la búsqueda o el video en el navegador. Surco no extrae ni descarga su audio.

## Escuchar sin conexión en Linux

1. Abre **Biblioteca** y elige **Termux** o el nombre de tu servidor.
2. Pulsa la flecha hacia abajo junto al corazón de una canción. Para varias pistas, abre un álbum o busca las canciones que te interesan y elige **Descargar álbum** o **Descargar lista**. Revisa la cantidad y el tamaño antes de confirmar. En **Todo**, la lista incluye las pistas de todos los servidores que permitan descargarlas.
3. Deja abierto Surco hasta ver la marca de verificación. La barra superior muestra el progreso. Puedes cancelar una pista o la cola completa sin perder las copias terminadas.
4. En **Biblioteca → Descargas** puedes reproducir la música incluso después de reiniciar la aplicación sin Internet. **Todo** reúne las pistas locales, las remotas y las descargas sin duplicar una pista que ya está guardada. Surco da prioridad a la copia local.
5. Para liberar espacio, pulsa la marca de verificación y confirma **Eliminar de la PC**. La canción original se conserva en el servidor.

Surco guarda los archivos originales en el directorio privado de datos de tu usuario, normalmente `~/.local/share/com.surco.desktop/descargas`. No necesitas cambiar la carpeta compartida ni mantener activo el servidor de esta PC para escuchar descargas. Las descargas del teléfono y las de la computadora son independientes.

## Aplicación de escritorio para Linux

Usa **Cambiar carpeta** para elegir la música local que quieres ver en el reproductor. La carpeta que se comparte con el teléfono se elige por separado.

En **Álbumes** puedes abrir una portada para ver el disco y reproducir sus canciones en orden. La fila **Álbumes destacados** muestra los discos con más pistas en tu biblioteca. El corazón guarda una favorita y el símbolo de suma añade una canción a la cola.

Surco busca primero la portada incrustada en las pistas del disco. También reconoce imágenes JPEG, PNG y WebP en la carpeta del álbum, por ejemplo `cover.jpg`, `folder.png` o `portada.webp`. Si añades una imagen, pulsa **Actualizar biblioteca**. El vinilo morado identifica los álbumes sin una portada disponible.

En Ubuntu, Linux Mint y otras distribuciones compatibles con el paquete `.deb`, ábrelo con el gestor de paquetes o ejecuta `sudo apt install ./surco-escritorio_0.9.0_amd64.deb`. Luego abre **Surco** desde el menú de aplicaciones.

La aplicación usa libmpv 2 y OpenGL. El selector visual de carpetas usa Zenity cuando está disponible. También puedes escribir una ruta directamente en Surco.

Si compilas el programa tú mismo, puedes instalarlo solo para tu usuario. Coloca `surco-escritorio`, `ui/icon-192.png` y `linux/instalar-escritorio.sh` en la misma carpeta y ejecuta `./instalar-escritorio.sh`.

Para incluir el servidor en la instalación local, instala también los componentes de Linux de la [guía para Android](../android/README.md). Para compilar la aplicación de escritorio ejecuta

```sh
cargo build --locked --release --features desktop --bin surco-escritorio
./target/release/surco-escritorio
```

## Ecualizador

Pulsa el icono de tres deslizadores junto a la cola, en la barra de reproducción. Puedes cambiar el sonido mientras escuchas música. En una Jam los cambios solo se oyen en tu equipo.

- Elige **Graves**, **Voces**, **Rock**, **Pop**, **Electrónica** o **Acústica** como punto de partida. **Plano** deja todas las bandas y la preamplificación en cero.
- Arrastra las diez bandas entre −12 y +12 dB. A la izquierda están los graves, en el centro las voces y a la derecha los agudos. Haz doble clic sobre cualquier control de nivel para devolverlo a cero.
- Ajusta la **Preamplificación** si quieres compensar el volumen. Cuando realzas frecuencias, un limitador reduce los picos que podrían distorsionar el sonido.
- **Personal** recupera tu último ajuste manual, aunque después elijas otro perfil. **Restablecer** vuelve a Plano y conserva ese ajuste personal.
- El interruptor te permite comparar con el sonido original sin perder los ajustes. Surco recuerda tu selección cuando vuelves a abrirlo. Pulsa Esc o haz clic fuera para cerrar.

## Jam para dos personas

Ambos necesitan Surco de escritorio en Linux o Windows. Cualquiera puede crear la sesión. Su PC será el servidor de la Jam, llevará la cola y marcará el tiempo de reproducción. No hace falta iniciar el servidor personal.

1. Abre **Jam** y elige tu nombre. Pulsa **Por Internet** para conectar desde redes distintas o **En red local** si ambos están en la misma red.
2. Pulsa **Copiar invitación** y envíala en privado. La otra persona abre **Jam**, escribe su nombre, pega la invitación y pulsa **Unirme**. Solo se admite un invitado por sesión.
3. Ambos pueden pulsar **Añadir música** y después **+** junto a una canción de su propia biblioteca. Para empezar, vuelve a **Jam** y pulsa una pista de la cola o el botón de reproducción.
4. El anfitrión puede reservarse los controles. La otra persona siempre puede aportar canciones, reaccionar y votar para saltar a la siguiente. Con dos votos se cambia de pista. Cada equipo controla su propio volumen.
5. Al salir cualquiera de los dos se cierra la Jam. Cada persona recupera su cola personal detenida. Para volver a conectar hace falta otra invitación.

La cola admite hasta 100 canciones y muestra quién aporta cada una. Si el archivo contiene una portada, Surco también envía una miniatura para la cola compartida. Mantén ambas aplicaciones abiertas. Las pistas se transmiten desde el equipo que las aporta. La otra persona puede recibir el archivo original completo con sus metadatos. Comparte solo música que tengas permiso de compartir. La Jam no publica el resto de tu biblioteca ni guarda las pistas recibidas como descargas.

En modo local Surco usa direcciones de la red privada. En modo Internet usa [iroh](https://docs.rs/iroh/1.7.0/iroh/) para establecer una conexión cifrada que puede ser directa o pasar por un retransmisor. Los participantes pueden conocer la dirección de red del otro. La latencia y la calidad de ambas conexiones influyen en la sincronización. Si no puedes conectarte, comprueba que la sesión siga abierta, que estés usando la invitación completa y que tu red permita la conexión.
