# Guía de Surco Beta para Linux

## Inicio
### ¿Dónde está tu música?
Puedes empezar con tus archivos o con una búsqueda en YouTube Music. No necesitas abrir una cuenta de Surco ni configurar Spotify para usar estas opciones.
1. **En esta PC** Elige tu carpeta de música. Surco lee los archivos donde ya están, así evitas guardar dos copias.
2. **En un servidor** Conecta una biblioteca de confianza con una invitación. Puedes escuchar por Internet o guardar pistas permitidas en esta PC.
3. **En Spotify** La reproducción y la biblioteca tienen permisos distintos. Elige solo las funciones que necesites.
4. **En YouTube Music** Busca canciones o pega una playlist pública. Escucha en segundo plano con el ecualizador de Surco.
> Surco Beta 7.1 · © 2026 edgar lopez · Licencia MIT. Puedes saltar la guía. Para volver, pulsa F1 o elige Guía de uso en la barra lateral. Busca un tema o recorre los pasos a tu ritmo.

## Música local
Puedes elegir cualquier carpeta que tu usuario tenga permiso de leer, incluidos discos externos y unidades de red montadas. En una biblioteca vacía pulsa **Elegir carpeta de música**; después puedes cambiarla desde **Cambiar carpeta → Examinar** o pegar la ruta completa. Se aceptan nombres con espacios y acentos. Si falla la lectura, la ventana conserva la ruta y muestra el error para corregirlo. Elegir una carpeta para escuchar no configura por sí solo el servidor ni la comparte con invitados.

### Escucha tu primera canción
Una carpeta le indica a Surco dónde buscar. Puedes escuchar sin Internet y tus archivos permanecen en su ubicación original.
1. **Elige una carpeta** Pulsa Carpeta local, abajo a la izquierda. Usa Examinar o escribe la ruta. Selecciona la carpeta que contiene la música y pulsa Abrir carpeta.
2. **Espera a que termine la lectura** En Biblioteca elige Esta PC. Escribe parte del título, artista o álbum para filtrar. Elige una canción para reproducirla.
3. **Explora las portadas** Álbumes y Artistas agrupan pistas por los datos guardados en los archivos. Una pista sin etiquetas o portada puede aparecer con información incompleta.
4. **Cambia la carpeta cuando quieras** Pulsa su nombre abajo a la izquierda. Si desconectas un disco externo, vuelve a conectarlo antes de abrir su carpeta.
> ¿La biblioteca está vacía? Borra el filtro de búsqueda, comprueba que la ruta tenga música y que tu usuario de Linux pueda leerla. Vuelve a abrir la carpeta para actualizarla.

## Reproductor y cola
### Decide qué se escucha después
La cola es el orden temporal de reproducción. Una favorita es una canción que quieres encontrar de nuevo. Marcarla no descarga su audio.
1. **Reproduce y pausa** Usa la barra inferior. La barra espaciadora alterna la reproducción cuando no estás escribiendo. Arrastra el progreso para moverte por una pista que lo permita.
2. **Guarda favoritas** Pulsa el corazón junto a una pista y vuelve a encontrarla en Favoritas. Es una selección de Surco independiente de Me gusta en Spotify.
3. **Prepara la cola** Pulsa + en una pista para añadirla sin interrumpir la actual. En Cola puedes seleccionar una pista o quitar una pendiente con el aspa.
4. **Cambia el orden** Activa las flechas cruzadas para escuchar en orden aleatorio o la repetición para volver a escuchar. Usa el altavoz para ajustar o silenciar el volumen.
> Al abrir Spotify, la barra inferior pasa a controlar Soloist. Para volver a la música local, cierra Spotify dentro de Surco y reproduce una pista de tu biblioteca.

## Ecualizador
### Ajusta el sonido a tus audífonos
El ecualizador cambia el volumen de distintas frecuencias durante la reproducción. Tus archivos originales se conservan.
1. **Empieza con un perfil** Con música local, YouTube Music o Spotify, pulsa el icono de controles deslizantes de la barra inferior. Activa el ecualizador y prueba Plano, Graves o Voces.
2. **Ajusta poco a poco** Las bandas de la izquierda controlan graves, las centrales afectan voces y las de la derecha ajustan agudos. Personal conserva tus ajustes manuales.
3. **Evita la distorsión** Si subes varias bandas y escuchas saturación, reduce la preamplificación. Compara activando y desactivando el ecualizador al mismo volumen.
4. **Vuelve al sonido original** Pulsa Restablecer para volver a Plano. Puedes elegir Personal para recuperar tu último ajuste manual.
> En Linux, Spotify usa una salida propia de PipeWire mientras Soloist está activo. Si no está disponible, Spotify usa la salida directa y el ecualizador muestra un aviso. Baja la preamplificación si aumentas varias bandas.

## Servidores
### Escucha música de otra computadora
Un servidor guarda la música y la envía cuando la pides. En Servidores → Modo de esta PC, elige Solo receptor para mantener tus archivos privados o Mixto para compartir una carpeta. Pulsa Activar modo mixto y abre Usuarios y permisos para invitar a otra persona. Elige Solo servidor, selecciona una carpeta y pulsa Activar solo servidor y cerrar para compartir sin mantener el reproductor abierto. Vuelve a abrir Surco Beta para cambiar de modo. En equipos sin escritorio instala el paquete de consola.
1. **Identifica el servidor** En el equipo que comparte abre Servidores → Modo de esta PC → Copiar dirección de Internet o Activar y copiar HTTPS local. HTTPS local sirve en la misma red de confianza. En consola usa surco-beta-servidor address o surco-beta-servidor https. En el reproductor ve a Servidores → Conectar servidor → Pegar dirección.
2. **Inicia sesión** Escribe el usuario y la contraseña configurados en el servidor. La dirección solo identifica el equipo. Las invitaciones antiguas por sí solas no permiten añadir un servidor en esta pantalla.
3. **Pulsa Conectar** Revisa Biblioteca → Todo para ver juntas las pistas locales y remotas. Usa Escuchar junto a un servidor para ver solo su música. Añade más con + Otro servidor.
4. **Gestiona las conexiones** Actualizar pide el catálogo de nuevo. Desconectar pausa la conexión. Olvidar elimina el acceso guardado en esta PC y conserva las descargas. Necesitarás la dirección y tus credenciales para volver.
> Para escuchar fuera de casa el servidor debe estar encendido y ser accesible por Internet. Una dirección local de la red doméstica por sí sola no funciona con datos móviles.

## Permisos y acceso
### Por qué algunas acciones no aparecen
Cada servidor decide qué permite tu invitación. Una cuenta de Spotify no concede permisos en Termux ni en otros servidores de Surco.
1. **Escuchar o descargar** El administrador puede permitir escuchar sin guardar copias. Si falta el botón de descarga, revisa tus permisos antes de volver a conectar.
2. **Aportar música** Si tu invitación lo permite, entra en Servidores y busca Aportar música y Jams. Solo comparte archivos que tengas derecho a compartir.
3. **Administrar usuarios** Usuarios y permisos aparece cuando el equipo tiene acceso de propietario compatible. Si solo tienes una invitación, pide los cambios al propietario del servidor.
4. **Recuperar el acceso** Si aparece Acceso retirado, pide una nueva invitación. Si aparece Sin conexión, comprueba primero la red y que el servidor siga encendido.
> Trata la invitación como una contraseña. Evita publicarla en GitHub o chats abiertos. Si se filtra, pide que revoquen ese acceso y generen otro.

## Sin conexión
### Lleva canciones contigo
Escuchar por streaming consume datos y necesita un servidor disponible. Una descarga autorizada ocupa espacio en esta PC y se puede reproducir cuando se pierde la conexión.
1. **Descarga una canción** Busca una pista de un servidor con permiso de descarga. Pulsa la flecha de descarga, confirma si se solicita y espera a que termine.
2. **Guarda varias** En un álbum o una lista, usa Descargar álbum o Descargar lista cuando esté disponible. Surco omite las pistas locales, las ya guardadas y las que no puedes descargar.
3. **Comprueba la copia** Abre Biblioteca → Descargas. Reproduce la versión guardada antes de salir de casa. Una favorita por sí sola no sirve para escuchar sin Internet.
4. **Libera espacio** En una pista disponible sin conexión, pulsa el icono de descarga guardada y confirma Eliminar descarga. El original permanece en el servidor.
> Estas descargas son de tus servidores. El audio de Spotify no se guarda como archivo ni se exporta desde Surco. Si una copia falla, comprueba espacio, conexión y permisos.

## Explorar
### Encuentra música con descarga autorizada
Explorar consulta fuentes que ofrecen descargas. La licencia de cada grabación determina si también puedes modificarla o compartirla.
1. **Busca una pista** Abre Explorar. Escribe un título o artista, elige una fuente y pulsa Buscar. Si Jamendo pide su propio ID, puedes elegir otra fuente sin configurarlo.
2. **Escucha y comprueba la licencia** Pulsa una pista para escucharla. Abre el nombre de la fuente para consultar el permiso de uso antes de guardarla.
3. **Elige el destino** En Guardar en selecciona Esta PC para guardar en la subcarpeta Surco Beta de tu carpeta musical. Si aparece Termux, puedes enviar la descarga al servidor configurado.
4. **Confirma el resultado** Pulsa Descargar. Si el servidor acepta el trabajo, puede completarlo aunque cierres la beta. Actualiza el servidor al terminar para ver la canción.
> YouTube Music se encuentra en Plataformas y solo permite escuchar. Si no hay resultados descargables, cambia la fuente o prueba otro título.

## YouTube Music
### Escucha desde Surco sin abrir el navegador
Esta integración experimental usa el catálogo público. La música se reproduce por Internet con el motor de audio de Surco. Puedes minimizar la ventana y seguir escuchando.
1. **Busca y escucha** En Plataformas elige YouTube Music. Escribe un título o artista, o pega un enlace público de canción o playlist. Pulsa Buscar y elige una pista. La onda crea una mezcla. Reproducción automática continúa con canciones similares cuando acaba la cola. Desactívala para detenerte al final. Repetir tiene prioridad.
2. **Organiza la reproducción** El corazón de la barra inferior añade la canción a Me gusta de YouTube Music. Autoriza el permiso adicional de Google solo si quieres usarlo y vuelve a pulsar el corazón. El marcador guarda una referencia solo en esta PC. Recientes muestra las últimas 50 pistas. El signo + añade a la cola. La barra inferior controla volumen, pausa, posición y ecualizador.
3. **Inicia sesión con Google** En Cuenta elige Iniciar sesión con Google, selecciona tu canal en el navegador y permite la lectura. Cada usuario emplea su propia sesión. En una compilación sin cliente de distribución, abre Cuenta y privacidad para configurar tu propio cliente de escritorio.
4. **Explora tu música** En Me gusta solo aparecen canciones con datos musicales suficientes. Artistas y Álbumes agrupan esas pistas. En Mis playlists elige una lista para recorrer todas sus canciones sin cambiar de página. También puedes pegar el enlace de una playlist pública. Surco revisa la lista completa y conserva solo la música identificada. En la playlist o en Me gusta escribe parte del título o del artista en el buscador de la lista. Borrar restaura la lista completa. Las listas grandes pueden tardar en abrir. Actualizar vuelve a consultar YouTube.
> El filtro estricto puede ocultar canciones reales. No todas tienen datos de álbum. La sesión se renueva mientras Google lo permita. En pruebas puede vencer a los siete días. Desvincular borra el índice y la sesión de la beta. Los favoritos locales se conservan.

## Idiomas y símbolos de las canciones
Surco Beta para Linux usa las fuentes de tu sistema para mostrar los nombres de canciones, artistas y álbumes. El instalador incluye como dependencias Pango y las fuentes Noto, incluidas las de japonés, chino, coreano y emoji. Si aparece un cuadro en un sistema instalado manualmente, instala la fuente de esa escritura y vuelve a abrir la Beta. La aplicación no envía títulos a un servicio de traducción.

## Spotify · requisitos
### ¿Necesito una clave o dos?
Spotify separa el permiso para reproducir audio del permiso para consultar y editar una cuenta. Los dos trámites se hacen con la misma cuenta Premium en Spotify for Developers.
1. **Solo escuchar** Instala Soloist, genera tu clave personal y vincula la PC con Spotify Connect. Con esto puedes controlar la reproducción y pegar enlaces en Cola. Puedes omitir la aplicación de la biblioteca.
2. **También buscar y editar** Para el catálogo, playlists, Me gusta e historial, registra además una aplicación personal con Web API. Copia su Client ID y autoriza el acceso. Para escuchar también necesitas Soloist.
3. **Distingue los datos** La clave de Soloist es secreta y habilita el reproductor. El Client ID identifica tu aplicación. El Client Secret es otro dato y Surco nunca lo solicita.
4. **Si ya lo configuraste** La beta guarda las sesiones en tu usuario de Linux. Solo tendrás que repetir los pasos que Spotify vuelva a exigir, por ejemplo si revocas el permiso o cambias de equipo.
> No compartas la clave ni utilices la de otra persona. Para archivos locales, servidores o YouTube Music puedes saltar toda la configuración de Spotify.

## Spotify · audio
### Vincula esta PC con Soloist
Soloist es el reproductor oficial que recibe el audio de Spotify en tu PC. Se instala por separado. Spotify exige que cada usuario genere su propia clave con Premium.
1. **Instala el reproductor** En Plataformas → Spotify Premium pulsa Instalar Soloist si aparece. Descarga el programa de Spotify para tu usuario de Linux de 64 bits x86. Si ya está instalado, continúa.
2. **Obtén tu clave** Pulsa Obtener clave. Revisa que estés en developer.spotify.com, entra con tu cuenta Premium y genera una clave de Soloist. Guárdala solo en el campo protegido de Guardar clave en Surco.
3. **Vincula el dispositivo** Con la PC y el teléfono en la misma red de confianza, abre Spotify oficial, reproduce una pista y elige Surco Beta en Dispositivos. Así Spotify asocia tu sesión al reproductor de la PC.
4. **Comprueba el audio** En Surco deben aparecer el título y los controles. Prueba pausar y reanudar. Mientras la sesión siga válida, la PC recibe el audio por Internet y el teléfono no tiene que permanecer encendido.
> Si no aparece Surco Beta, inicia Spotify desde la beta, comprueba la red y evita el aislamiento de dispositivos del Wi-Fi de invitados. Una clave válida no sustituye el primer vínculo.

## Spotify · biblioteca
### Autoriza la búsqueda y las playlists
El registro de Web API identifica a la aplicación que solicita permiso para ver tu cuenta. En esta beta personal necesitas tu propio registro para usar la biblioteca completa.
1. **Abre el panel** En Spotify Premium → Cuenta pulsa Panel de Spotify. Entra con la misma cuenta y usa Create app o abre tu aplicación personal existente. Elige Web API. Un ejemplo de nombre es Surco Beta.
2. **Registra el retorno** Pulsa Copiar dirección en Surco. En Redirect URIs añade exactamente http://127.0.0.1:43827/callback y guarda los cambios. Esta dirección devuelve el resultado del navegador a la beta en tu propia PC.
3. **Pega solo el Client ID** Copia los 32 caracteres del panel y pégalos en el campo Client ID de Cuenta. Pulsa Conectar biblioteca o Volver a autorizar. No uses la clave de Soloist, tu contraseña ni el Client Secret.
4. **Revisa los permisos** Spotify solicita acceso a favoritos, playlists, historial y artistas frecuentes para ofrecer esas funciones. Acepta si estás de acuerdo. Cuando veas Biblioteca conectada, vuelve a Surco y abre Mis playlists.
> Si aparece INVALID_REDIRECT_URI, compara la dirección completa, incluido el puerto y la ruta. Usa el navegador de esta misma PC, cierra solicitudes duplicadas y vuelve a autorizar. Nunca compartas la dirección final del navegador.

## Spotify · controles
### Busca, organiza y reproduce
En **Me gusta** y **Mis playlists** puedes recorrer todas las posiciones desde la barra de desplazamiento. Al saltar lejos, Surco pide a Spotify las canciones de esa zona. Si la conexión se interrumpe, pulsa **Reintentar**. Un tema retirado puede figurar como no disponible.

Si el navegador no se abre al vincular la cuenta, pulsa **Abrir navegador** o **Copiar enlace** y ábrelo en la misma PC. No compartas el enlace de autorización. Para generar una clave de audio, abre **Panel de Soloist**.

Tu biblioteca de Spotify se mantiene separada de los archivos locales. Los cambios en playlists y Me gusta se guardan en tu cuenta y pueden aparecer en otros dispositivos.
1. **Descubre música** En Buscar elige Canciones, Artistas o Álbumes y pulsa Intro. Selecciona un artista para recorrer su discografía. Para ti muestra lanzamientos de artistas frecuentes y temas más escuchados. Historial consulta hasta 50 pistas recientes.
2. **Guarda canciones** Usa el corazón para cambiar Me gusta. En Mis playlists, crea una playlist privada o colaborativa. En ••• puedes añadir, mover o quitar pistas si tienes permiso. Lee la confirmación, especialmente si hay duplicados.
3. **Comparte una playlist** Abre la lista colaborativa en Spotify oficial y elige Invitar a colaboradores. Copiar el enlace normal no da permiso de edición. Actualiza la lista para ver cambios de tus amigos.
4. **Elige la cola** Fuera de una sala, + envía una pista a Spotify. En ••• usa Escuchar después o Añadir a la cola editable para poder reordenar y quitar pistas en Surco antes de reproducirlas. En Mis playlists puedes recorrer todas tus listas y sus canciones con la barra de desplazamiento. El corazón junto al título en la barra inferior guarda la canción en Me gusta de Spotify. En cada playlist y en Me gusta escribe parte del título o del artista debajo del encabezado. La primera búsqueda revisa las canciones en segundo plano. Puedes abrir una coincidencia antes de que termine. Borrar recupera la lista completa.
> Guardar enlace crea un acceso en esta beta. No marca Me gusta ni descarga audio. El orden aleatorio y la repetición de la barra inferior dependen de la sesión activa de Spotify.

## Jam · archivos
### Escucha tus archivos con otra persona
En Jam, dos personas con Surco pueden aportar música local. El anfitrión coordina la cola mientras la sala sigue abierta. Usa archivos que puedas compartir.
1. **Crea la sala** Abre Jam, escribe tu nombre y elige Por Internet o En red local. La red local requiere conexión entre ambos equipos. Por Internet se puede usar un intermediario para transportar los datos cifrados.
2. **Invita en privado** Pulsa Copiar invitación y envíala a una persona de confianza. Para entrar, la otra persona escribe su nombre, pega el código en Unirme a una Jam y pulsa Unirme.
3. **Aporten canciones** Usen + en las pistas locales de Biblioteca. El anfitrión decide si ambos pueden controlar la reproducción y la cola. Las canciones de un servidor remoto no se vuelven a compartir en esta sala.
4. **Termina la sesión** Mantengan ambas aplicaciones abiertas. Al salir se recupera la cola personal. Iniciar una Jam de archivos cierra el reproductor de Spotify para evitar que suenen dos fuentes.
> Los códigos de esta sala son distintos de las invitaciones de un servidor, de una Jam oficial de Spotify y de una sala de Surco para Spotify.

## Jam · Spotify
### Elige según la app de tu amigo
La Jam oficial y las salas de Surco usan invitaciones diferentes. Para escuchar Spotify juntos a distancia, cada participante necesita Premium.
1. **Tu amigo usa Spotify oficial** Crea o acepta la Jam en Spotify oficial. En Spotify Premium → Jam puedes abrir un enlace de invitación. Solo Spotify puede generar ese enlace y confirmar quién sigue conectado.
2. **Protege la cola compartida** Si Spotify lo permite, selecciona Surco Beta en Dispositivos y comprueba que la Jam siga abierta. Marca la opción de añadir sin cambiar de dispositivo. Los clics en pistas y + las envían a la cola activa. Desmarca la opción al terminar.
3. **Ambos usan Surco Beta** Cada uno vincula su propia cuenta con Soloist. Desmarca el modo anterior, escribe un nombre y crea una sala por Internet o en red local. Copia el código duo1- para tu invitado. El invitado lo pega y pulsa Unirme y escuchar.
4. **Escuchen juntos** En la sala de Surco, ambos pueden aportar pistas con +. El anfitrión controla la reproducción. Se comparten nombres, títulos, identificadores y posición. Cada PC obtiene el audio de Spotify con su cuenta.
> Si al cambiar la salida se pierde la Jam oficial, continúen en Spotify. Una playlist colaborativa permite aportar canciones en distintas apps, pero no sincroniza el audio.

## Privacidad y ayuda
### Mantén el control de tus datos
La beta guarda las preferencias y sesiones bajo tu usuario de Linux. Está separada de Surco estable. Ninguna instalación necesita las claves de quien creó el programa.
1. **Cierra solo lo necesario** Cerrar Spotify detiene Soloist y libera memoria sin borrar el vínculo. Tras diez minutos sin reproducción puede cerrarse solo, salvo si hay una sala de Surco activa. Usa Iniciar Spotify para volver.
2. **Cambia de cuenta** En Spotify Premium → Cuenta cierra la sesión de la biblioteca y desvincula el audio de Soloist. Son permisos independientes. Para revocarlos también en Spotify, revisa las aplicaciones autorizadas y el panel de Soloist.
3. **Si no se escucha** Comprueba que la pista avance, revisa el volumen en la app y la salida de audio de Linux. Con Spotify comprueba que Surco Beta sea el dispositivo activo. Si solo falla un servidor, pulsa Reintentar y revisa sus permisos.
4. **Pide ayuda con seguridad** Indica la versión, tu distribución de Linux, qué intentaste y el error. Oculta claves, invitaciones, códigos QR, enlaces de retorno y datos personales antes de compartir una captura o abrir una incidencia.
> Pulsa F1 para volver a la guía. Busca por tema o por problema. El contenido está incluido en la aplicación y puedes consultarlo sin conexión.

## Entrar desde la red de casa

En el equipo servidor, configura el usuario y la contraseña y guárdalos en un lugar seguro. En una red de confianza elige **Activar y copiar HTTPS local**. En Linux o Termux usa `surco-beta-servidor https` y en Windows usa `servidor.cmd https`. Si acabas de actualizar, reinicia primero el servicio de la Beta.

En la otra PC abre **Servidores → Conectar servidor → Pegar dirección**, pega el enlace completo, incluido el fragmento que verifica el certificado, y escribe el usuario y la contraseña. Si cambia la IP local vuelve a copiar la dirección. Para cerrar el acceso local usa **Desactivar HTTPS local** o el comando `https-off`. Fuera de casa usa **Copiar dirección de Internet** o el comando `address`. No abras puertos en el router.

### Orden de reproducción de Spotify

Al pulsar una canción dentro de Me gusta, una playlist o un álbum, Surco conserva la lista de origen y la posición elegida. Buscar dentro de una lista no cambia ese orden. Siguiente, anterior, aleatorio y los tres estados de repetición (desactivada, lista y canción) se aplican al contexto enviado a Spotify. Una canción abierta desde una búsqueda general sigue siendo una reproducción individual y Spotify puede continuar con recomendaciones. Al terminar una lista, la continuación automática depende de la configuración de Spotify.

Si venías de una Beta anterior, abre Spotify → Cuenta → Volver a autorizar. Revisa los permisos adicionales para consultar y controlar la reproducción, con la misma cuenta Premium que Soloist. Son necesarios porque reproducir una URI individual mediante Soloist no conserva la lista seleccionada. Surco comprueba que su dispositivo esté activo antes de enviar la lista. Si la preparación falla, muestra un aviso y no reemplaza la lista por una canción suelta.

Me gusta se prepara en segundo plano con identificadores de canciones, sin descargar audio ni cargar todas las portadas. Al aceptar «Usar copia privada», Surco crea o actualiza «Surco · Me gusta» en Spotify (hasta 10,000 canciones), en lotes de 100, y solo inicia la reproducción cuando la copia está completa. Así los botones de Spotify actúan sobre todos tus favoritos. Tus Me gusta originales no se modifican. Esta playlist está administrada por Surco; no añadas canciones manualmente porque la próxima sincronización reemplaza su contenido. Si se interrumpe, vuelve a intentarlo: no se reproduce una copia parcial. Cuenta → Desvincular copia de Me gusta olvida la referencia local para preparar otra; no elimina la playlist anterior en Spotify. Una caché breve reutiliza esos identificadores al elegir otra canción y se invalida al actualizar la lista o editar Me gusta. El primer inicio puede tardar más si tienes miles de canciones. Aleatorio y repetición muestran el estado confirmado por Spotify; si no llega confirmación, Surco avisa. Las colas añadidas manualmente y las Jams mantienen sus controles propios.
