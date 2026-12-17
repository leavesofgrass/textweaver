### Book catalogs (OPDS) and reading position sync (KOSync), beta 7.

## The settings section, and the Tools submenu.
section-catalogs = Catálogos

menu-catalogs = Catálogos

## Until each command is built, and in a version without catalogs.
catalogs-not-ready = Los catálogos de libros aún no están hechos; llegarán en una versión posterior.

position-sync-not-ready = La sincronización de posición aún no está hecha; llegará en una versión posterior.

catalogs-not-in-build = Los catálogos de libros no están en esta versión. Use un paquete de versión publicada.

position-sync-not-in-build = La sincronización de posición no está en esta versión. Use un paquete de versión publicada.

## Why a request failed: the fixed sentences $reason is chosen from.
catalog-reason-no-network = Sin conexión de red.

catalog-reason-timeout = No hubo respuesta a tiempo.

catalog-reason-name-not-found = No se encontró el nombre de su host.

catalog-reason-refused = Se rechazó la conexión.

catalog-reason-closed = La conexión se cerró antes de tiempo.

catalog-reason-server-fault = El servidor informó de un fallo propio.

catalog-reason-not-there = La página no existe.

catalog-reason-redirects = Demasiadas redirecciones.

catalog-reason-unreadable = No se pudo leer su respuesta.

catalog-reason-too-large = Su respuesta superó el límite de tamaño.

catalog-reason-stalled = La transferencia se detuvo.

catalog-reason-not-saved = No se pudo guardar el archivo en este equipo.

catalog-reason-certificate-expired = El certificado ha caducado.

catalog-reason-certificate-unknown = El certificado es de un emisor desconocido.

catalog-reason-certificate-host = El certificado nombra a otro host.

catalog-reason-other = La solicitud falló por otro motivo.

## The servers list: empty, it says what it is and what to do next, in
## two lines.
catalog-no-server = No hay ningún servidor guardado. Añada uno en Herramientas, Catálogos.

catalog-servers-empty-hint = Añada aquí un servidor o un catálogo conocido.

catalog-signed-in = Sesión iniciada como { $user }.

catalog-server-unknown = No hay ningún servidor guardado llamado { $server }. Revise la lista en Herramientas, Catálogos.

catalog-switched = Cambiado a { $server }.

## The server form, its file, and forgetting.
catalog-saved = { $server } guardado.

catalog-save-untested = ¿Guardar { $server } sin una prueba que funcione? y o n

catalog-test-passed = { $server } responde: { $title }.

catalog-name-taken = { $server } ya está guardado. Elija otro nombre.

catalog-address-bad = No es una dirección web. Escriba una que empiece por https.

catalog-address-missing = No se escribió ninguna dirección. Escriba una dirección de catálogo, una de sincronización, o ambas.

catalog-secret-address-kept = Dirección guardada en secreto, para { $server }. Está en el almacén de credenciales.

catalog-keep-password-ask = ¿Conservar la contraseña guardada? y o n. La dirección del catálogo de { $server } está ahora en { $host }; No olvida la contraseña.

position-sync-keep-password-ask = ¿Usar la contraseña guardada para la sincronización? y o n. La dirección de sincronización de { $server } está ahora en { $host }; No olvida la contraseña guardada de la sincronización.

position-sync-keep-catalog-ask = ¿Usar la contraseña guardada para la sincronización? y o n. La dirección de sincronización de { $server } está ahora en { $host }; Sí le envía una clave hecha con la contraseña del catálogo.

position-sync-keep-moved-catalog-ask = ¿Usar la contraseña guardada para la sincronización? y o n. La dirección de sincronización de { $server } se movió a { $host }; Sí le envía una clave hecha con la contraseña del catálogo. No la retiene y no borra nada.

catalog-keep-moved-ask = ¿Conservar la contraseña guardada? y o n. La dirección del catálogo de { $server } se movió a { $host }; No retiene la contraseña y no borra nada.

position-sync-keep-moved-ask = ¿Usar la contraseña guardada para la sincronización? y o n. La dirección de sincronización de { $server } se movió a { $host }; No la retiene y no borra nada.

catalog-keep-held = Retenido: no se envía nada a { $host } para { $server }. Edite el servidor, u olvide su contraseña guardada, para continuar.

position-sync-own-password = La sincronización pide su propia contraseña: la del catálogo se queda con el catálogo de { $server }.

position-sync-same-login-ask = ¿Enviar también la contraseña del catálogo a la sincronización? y o n. La sincronización de posición en { $host } recibe una clave hecha con ella.

catalog-secret-unreadable = No guardado: no se pudo leer del almacén de credenciales la dirección guardada de { $server }. Desbloquéelo, o escriba la dirección de nuevo.

catalog-store-unanswered = Detenido: el almacén de credenciales no respondió para { $server }. No se envió nada; desbloquéelo e inténtelo de nuevo.

position-sync-refused-catalog-kept = La sincronización rechazó la contraseña: { $server }. El catálogo la aceptó y la conserva. La sincronización pide ahora la suya.

catalog-saved-without-password = { $server } guardado sin su contraseña: el servidor la rechazó.

catalog-plain-http-ask = ¿Iniciar sesión sin cifrado? y o n. La contraseña de { $server } cruza la red como texto sin cifrar.

catalog-plain-http-key-ask = ¿Enviar la clave sin cifrado? y o n. La clave en la dirección de { $server } cruza la red como texto sin cifrar.

position-sync-plain-http-ask = ¿Iniciar sesión en la sincronización sin cifrado? y o n. La clave enviada puede revelar la contraseña.

catalog-private-link-ask = ¿Seguir un enlace hacia su propia red? y o n. { $host } es una dirección privada.

catalog-forget-ask = ¿Olvidar { $server }? y o n. Sus libros se quedan donde están.

catalog-forgotten = { $server } olvidado. Sus libros se quedan en { $folder }.

catalog-password-forgotten = Contraseña guardada de { $server } olvidada.

catalog-password-not-saved = No hay contraseña guardada para { $server }.

catalog-signed-out = Sesión cerrada en { $server }.

catalog-signed-out-saved-unused = Sesión cerrada en { $server }. Su contraseña guardada no se usa de nuevo hasta que textweaver se cierre o la escriba otra vez.

catalog-password-not-removed = No eliminada: el almacén de credenciales conservó una contraseña de { $server }. Desbloquee el almacén y use Olvidar una contraseña guardada.

catalog-forgotten-secret-kept = No se eliminó todo: el almacén de credenciales conservó un secreto de { $server }. Quítelo con el administrador de credenciales del sistema.

catalog-add-not-cleared = No añadido: no se pudo quitar un secreto antiguo con el nombre { $server }. Desbloquee el almacén de credenciales y guarde de nuevo.

catalog-secret-session-only = Guardado solo hasta que textweaver se cierre: el almacén de credenciales rechazó un secreto de { $server }. Edite el servidor y guarde de nuevo para conservarlo.

prompt-catalog-password = Contraseña de { $server }, Intro cancela

prompt-catalog-sync-password = Contraseña de sincronización, { $server }, Intro cancela

catalog-password-empty = No se escribió contraseña, así que no se envía ninguna. Si el servidor quiere una, puede servir cualquier palabra.

catalog-password-no-store = No hay almacén de credenciales aquí: la contraseña de { $server } se guarda solo hasta que textweaver se cierre.

catalog-exported = Archivo de servidor guardado: { $file }. Contiene { $server } sin su contraseña.

catalog-exported-without-key = Dirección omitida del archivo: contiene una clave. Escríbala de nuevo tras añadir el archivo.

catalog-imported = { $server } añadido desde el archivo. Escriba su contraseña para iniciar sesión.

catalog-import-bad = No es un archivo de servidor: { $file }. Elija un archivo hecho con Guardar un servidor como archivo.

catalog-import-secret-refused = Omitido, pues un archivo nunca contiene secretos: { $keys }.

catalog-import-left-out = Omitido del archivo: { $keys }.

catalog-export-failed = Archivo de servidor no guardado. Revise la carpeta e inténtelo de nuevo.

catalog-not-signed-in = Sin sesión en { $server }: no se mantiene contraseña para esta sesión.

catalog-server-row = { $server }, { $host }

prompt-catalog-server = Servidor de catálogo

prompt-catalog-password-any = Contraseña del servidor de catálogo, Intro cancela

prompt-save-catalog-server-file = Guardar el servidor como archivo

prompt-open-catalog-server-file = Archivo de servidor de catálogo que añadir

chooser-catalog-server-files = Archivos de servidor de catálogo

## Choosing a saved server for a command.
catalog-pick-edit = ¿Editar qué servidor?

catalog-pick-forget = ¿Olvidar qué servidor?

catalog-pick-export = ¿Guardar qué servidor como archivo?

catalog-pick-forget-password = ¿Olvidar la contraseña de qué servidor?

catalog-pick-sign-out = ¿Cerrar sesión en qué servidor?

## The starter list: known catalogs. Each help row says what to type;
## nothing is saved or contacted until its form is saved.
catalog-known-title = Catálogos conocidos

catalog-known-gutenberg = Project Gutenberg: clásicos gratuitos, sin cuenta. Su catálogo XML antiguo termina en 2027.

catalog-known-standard-ebooks = Standard Ebooks: clásicos gratuitos. Los mecenas inician sesión con su correo electrónico y cualquier palabra como contraseña.

catalog-known-calibre = Servidor de contenido de Calibre: escriba su host; puerto 8080, ruta /opds.

catalog-known-calibre-web = Calibre-Web: escriba su host; puerto 8083, ruta /opds.

catalog-known-kavita = Kavita: escriba su host y su clave OPDS, de sus ajustes de usuario.

catalog-known-komga = Komga: escriba su host; puerto 25600, ruta /opds/v1.2/catalog.

catalog-known-files = Archivos de libros en un servidor web: escriba su dirección.

catalog-known-fill = Ponga el host en lugar de HOST. Está en la dirección del catálogo.

## The server form: its introduction, fields and choices. Each field is
## said as its label, then its value.
catalog-form-intro-new = Añadir un servidor. Tab pasa de un campo a otro, Intro prueba y guarda, Escape cancela.

catalog-form-intro-known = Añadir { $server }. Tab pasa de un campo a otro, Intro prueba y guarda, Escape cancela.

catalog-form-intro-file = Servidor de { $file }. Revíselo; Intro prueba y guarda, Escape cancela.

catalog-form-intro-edit = Editar { $server }. Tab pasa de un campo a otro, Intro prueba y guarda, Escape cancela.

catalog-form-cancelled = Cancelado. No se guardó ningún servidor.

catalog-form-cancelled-edit = Cancelado. { $server } no ha cambiado.

catalog-form-name = Nombre

catalog-form-catalog = Dirección del catálogo

catalog-form-user = Nombre de usuario

catalog-form-password = Contraseña

catalog-form-remember = Recordar la contraseña

catalog-form-check-new = Buscar libros nuevos en silencio

catalog-form-sync = Dirección de sincronización de posición

catalog-form-same-login = La sincronización usa el mismo inicio de sesión

catalog-form-sync-user = Nombre de usuario de sincronización

catalog-form-sync-password = Contraseña de sincronización

catalog-form-more = Más ajustes

catalog-form-ca-file = Archivo de certificado

catalog-form-folder = Carpeta de descargas

catalog-form-gap = Espera entre solicitudes, en milisegundos

catalog-form-prefer-json = Preferir el formato de catálogo más nuevo

catalog-form-search-all = Incluir en Buscar en todos los catálogos

catalog-form-sync-match = Emparejar libros para la sincronización por

catalog-form-sync-direction = Dirección de la sincronización

catalog-form-send-titles = Enviar los títulos de los libros a la sincronización

catalog-form-sync-basic = Enviar la contraseña de sincronización como Basic

catalog-form-plain-http = Iniciar sesión sin cifrado, catálogo

catalog-form-sync-plain-http = Iniciar sesión sin cifrado, sincronización

catalog-form-home = En su propia red, catálogo

catalog-form-sync-home = En su propia red, sincronización

catalog-form-digest = Inicio de sesión Digest recordado, catálogo

catalog-form-sync-digest = Inicio de sesión Digest recordado, sincronización

catalog-form-on = activado

catalog-form-off = desactivado

catalog-form-match-content = contenido

catalog-form-match-file-name = nombre de archivo

catalog-form-direction-both = en ambos sentidos

catalog-form-direction-receive = solo recibir

catalog-form-direction-send = solo enviar

catalog-form-password-saved = guardada; si se deja vacío, se conserva

catalog-form-address-kept = guardada en secreto; si se deja vacío, se conserva

catalog-form-name-needed = Falta el nombre. Escriba un nombre para el servidor.

catalog-form-name-long = Nombre demasiado largo. Use 120 caracteres como máximo.

catalog-form-address-key = { $host }, con clave

catalog-form-consents-off = Desactivado para la nueva dirección: { $what }. Edite el servidor para activarlo de nuevo.

catalog-address-too-long = Dirección demasiado larga. Use 1024 caracteres como máximo.

catalog-form-user-bad = Nombre de usuario no utilizable: tiene un carácter de control.

catalog-form-password-bad = Contraseña no utilizable: 1024 caracteres como máximo y sin caracteres de control.

catalog-form-sync-user-bad = Nombre de usuario de sincronización no utilizable: sin dos puntos y sin caracteres ocultos.

catalog-form-ca-file-missing = Archivo de certificado no encontrado. Escriba la ruta de un archivo PEM, o déjelo vacío.

catalog-form-folder-bad = Carpeta de descargas no utilizable. Escriba una ruta completa desde una unidad o un recurso compartido, o déjela vacía.

catalog-form-folder-root = La carpeta de descargas es una unidad entera. Escriba una carpeta dentro de ella, o déjela vacía.

catalog-form-folder-bad-name = Nombre de la carpeta de descargas no utilizable. Windows no puede conservar una parte de él, o es demasiado largo.

catalog-form-gap-bad = Espera no utilizable. Escriba de 0 a 60000 milisegundos.

catalog-address-doubled = Dos esquemas en la dirección. Escriba https:// una sola vez y luego el host.

catalog-address-placeholder = Aún no se escribió el host. Escriba el host del servidor en lugar de HOST, y su clave en lugar de KEY.

catalog-address-key-unsafe = La clave no está al final de la dirección. Use en su lugar el nombre de usuario y la contraseña del servidor, o una dirección con la clave al final.

## Testing the server as the form is saved.
catalog-testing = Probando { $server }. Escape detiene.

catalog-home-ask = ¿Está este servidor en su propia red? y o n. { $host } es una dirección privada.

catalog-try-http-ask = ¿Probar { $host } sin cifrado? y o n. No dio respuesta cifrada.

catalog-test-not-catalog = No es un catálogo: { $server } envió otra cosa. Revise la dirección.

catalog-test-password-needed = { $server } necesita contraseña. Escriba el nombre de usuario y la contraseña.

catalog-test-weaker-sign-in = Inicio de sesión más débil rechazado: { $server } usaba Digest antes y ahora pide Basic. Si el servidor cambió, desactive Digest recordado en Más ajustes.

catalog-test-private-link = Dirección privada rechazada: { $host } está en su propia red.

catalog-test-refused = Prueba detenida por textweaver: { $server } respondió de un modo que no admite. Revise la dirección.

## Connecting.
catalog-loading = Cargando { $server }.

catalog-offline = Sin red. No se obtuvo nada.

catalog-stopped = Detenido.

catalog-sign-in-refused = Inicio de sesión rechazado por { $server }. Revise el nombre de usuario y la contraseña con Editar un servidor.

catalog-unreachable = Sin respuesta de { $server }: { $reason } Revise la dirección, o inténtelo más tarde.

catalog-not-a-catalog = No es un catálogo: { $server } envió una página web. Revise la dirección con Editar un servidor.

catalog-not-a-catalog-other = No es un catálogo ni una página web: { $server } envió { $kind }. Revise la dirección con Editar un servidor.

catalog-certificate-bad = Certificado de { $server } no fiable: { $reason } Indique su archivo de certificado con Editar un servidor.

catalog-wait-asked = { $server } pidió esperar. Se reintentará en { $seconds } segundos.

catalog-redirect-refused = Redirección rechazada: { $server } llevó a una dirección sin cifrar. Revise la dirección con Editar un servidor.

catalog-library-sign-in = Inicio de sesión de biblioteca aún no admitido: { $server } usa uno que textweaver no tiene. Use su propia página web o aplicación.

catalog-digest-unsupported = Forma de inicio de sesión no admitida: { $server } pide un tipo de Digest que textweaver no tiene. Revise los ajustes de inicio de sesión del servidor.

catalog-other-host-sign-in = Libro en otro servidor: pide su propio inicio de sesión. Use Abrir la página web para llegar allí.

## Browsing and search.
catalog-level-entered =
    { $title }, { $count ->
        [one] 1 entrada
       *[other] { $count } entradas
    }.

catalog-level-empty = Vacío: { $title } no lista nada.

catalog-more-loading = Cargando más de { $title }.

catalog-search-results =
    { $count ->
        [one] 1 libro encontrado
       *[other] { $count } libros encontrados
    } para { $words }.

catalog-search-none = No se encontraron libros para { $words }. Pruebe con menos palabras.

catalog-search-all-none = Ningún catálogo encontró libros para { $words }.

catalog-search-not-offered = { $server } no tiene búsqueda. Explore sus niveles en su lugar.

catalog-search-all-skipped = { $server } omitido: { $reason } Se listan los demás catálogos.

catalog-no-web-page = No hay página web para esta entrada. Su catálogo tampoco tiene ninguna.

catalog-no-reload = Nada que recargar. Abra primero un catálogo.

prompt-catalog-search = Buscar en { $server }, Intro cancela

prompt-catalog-search-all = Buscar en todos los catálogos, Intro cancela

## A book's actions: protected, borrowed and sold titles, and formats.
catalog-book-protected = Protegido: { $title } no se puede leer aquí. Use Abrir la página web para pedirlo prestado o comprarlo.

catalog-book-borrow = Préstamo solo en la web: { $title }. Use Abrir la página web.

catalog-book-buy = A la venta solo en la web: { $title }. Use Abrir la página web.

catalog-unreadable-format-ask = ¿Guardar el archivo { $format } de todos modos? y o n. textweaver no puede abrirlo.

catalog-comic-pages = Cómic por páginas: textweaver no los lee. Elija otro formato, o use Abrir la página web.

## Downloads.
catalog-download-started = Descargando { $title }.

catalog-download-progress = { $percent } por ciento, { $title }.

catalog-download-done = { $title } descargado en { $folder }.

catalog-download-failed = Descarga fallida de { $title }: { $reason } Inténtelo de nuevo desde Descargas.

catalog-download-too-large = Demasiado grande para descargar: { $title }. Pesa { $size } megabytes; suba la descarga máxima en los ajustes de Catálogos.

catalog-download-large-ask = ¿Descargar { $size } megabytes? y o n. { $title } pesa más de 500 megabytes.

catalog-plain-download-ask = Enlace sin cifrar: ¿{ $title }? y o n. De { $host }; no se envía ningún inicio de sesión.

catalog-download-not-a-book = No es un libro: { $title } llegó como { $kind }. No se guardó nada.

catalog-download-mismatch-ask = ¿Conservar { $title } de todos modos? y o n. No es el archivo { $format } que decía ser.

catalog-download-queued = En espera en Descargas: { $title }.

catalog-downloads-empty = Aún no hay descargas. Elija un libro y luego Descargar y leer.

catalog-downloads-waiting =
    { $count ->
        [one] 1 descarga espera
       *[other] { $count } descargas esperan
    } desde la última vez. Inícielas en Descargas.

catalog-download-cancel-ask = ¿Cancelar la descarga de { $title }? y o n

catalog-download-running-ask = ¿Detener la descarga de { $title } y cerrar? y o n. Las descargas en espera se guardan para la próxima vez.

catalog-download-newer = Copia más reciente de { $title } en { $server }.

catalog-download-exists = Ya descargado: { $title }. Abriéndolo.

## Checking quietly for new books.
catalog-check-ask =
    ¿Contactar con { $server } por sí solo? y o n. textweaver buscará entonces allí libros nuevos sin que pulse nada, con una solicitud como máximo cada { $hours ->
        [one] hora
       *[other] { $hours } horas
    }.

catalog-check-first = Primera comprobación de { $server } hecha. Solo toma nota; las siguientes comprobaciones avisan de libros nuevos.

catalog-new-books =
    { $count ->
        [one] 1 libro nuevo
       *[other] { $count } libros nuevos
    } en { $server }.

catalog-new-books-none = No hay libros nuevos en { $server }.

catalog-newer-copies =
    { $count ->
        [one] 1 copia más reciente
       *[other] { $count } copias más recientes
    } en { $server }. Descárguelas desde su fila.

catalog-shelves-changed =
    { $count ->
        [one] 1 estante cambió
       *[other] { $count } estantes cambiaron
    } en { $server }.

catalog-check-needs-password = Comprobación silenciosa omitida para { $server }: no hay contraseña guardada en uso. Inicie sesión a mano, o guarde una con Editar un servidor.

catalog-check-asks-each-time = Comprobación silenciosa omitida para { $server }: pide la contraseña cada vez.

catalog-check-stopped = Comprobaciones silenciosas detenidas para { $server }: su contraseña fue rechazada. Inicie sesión a mano para reanudarlas.

catalog-check-unavailable = Sin comprobación silenciosa para { $server }: es solo para uso de personas. Explórelo con Catálogos.

catalog-check-unreachable = No se puede contactar con { $server }. La comprobación silenciosa lo intentará más tarde.

catalog-check-skipped = Comprobación silenciosa omitida para { $server }. Ábralo en Catálogos para ver por qué.

catalog-check-declined = Comprobación silenciosa desactivada para { $server }.

catalog-check-now-started =
    { $count ->
        [one] Comprobando 1 catálogo en busca de libros nuevos.
       *[other] Comprobando { $count } catálogos en busca de libros nuevos.
    }

catalog-check-now-done =
    { $count ->
        [one] 1 catálogo comprobado.
       *[other] { $count } catálogos comprobados.
    }

catalog-check-now-none = Ahora no se pudo comprobar ningún catálogo.

catalog-check-now-skipped =
    { $count ->
        [one] 1 omitido
       *[other] { $count } omitidos
    }: { $reason ->
        [each-time] pide la contraseña cada vez
        [password] no hay contraseña guardada en uso
        [people] solo para uso de personas
        [address] su dirección cambió
        [stopped] su contraseña fue rechazada
        [plain] no se permite el inicio de sesión HTTP sin cifrar
       *[other] no está listo ahora
    }.

name-catalog-new-since =
    Nuevo desde mi última visita, { $count ->
        [one] 1 libro
       *[other] { $count } libros
    }

name-catalog-new-since-title = Nuevo desde mi última visita

name-catalog-row-new-books =
    { $count ->
        [one] 1 libro nuevo
       *[other] { $count } libros nuevos
    }

## Position sync.
position-sync-signed-in = Sesión iniciada en la sincronización de { $server }.

position-sync-sent = Lugar enviado a { $server }.

position-sync-up-to-date = Lugar al día con { $server }.

position-sync-ahead-ask = ¿Ir al capítulo { $chapter }, como en { $device }? y o n

position-sync-behind-ask = ¿Volver al capítulo { $chapter } de { $device }? y o n

position-sync-moved = En el capítulo { $chapter }, como en { $device }.

position-sync-not-found = Lugar de { $device } no encontrado aquí. Se quedó donde estaba.

position-sync-offer-dropped = Se ofreció un lugar de { $device }. Sincronizar mi lugar ahora lo muestra.

position-sync-none = Aún no hay lugar en { $server } para este libro.

position-sync-off = La sincronización de posición está desactivada para este libro. Actívela con Sincronización de posición de este libro.

position-sync-no-server = No hay servidor de sincronización para este libro. Elija uno con Sincronización de posición de este libro.

position-sync-record-untrusted = Sin sincronización: el registro de descarga de este libro no es fiable o no se puede leer. Elija Como otros libros en Sincronización de posición de este libro para sincronizarlo.

position-sync-failed = Lugar no enviado a { $server }: { $reason } Se enviará de nuevo más tarde.

position-sync-unreachable = No se puede contactar con la sincronización de { $server }. Lugar guardado aquí; se envía más tarde.

position-sync-refused = Inicio de sesión de sincronización rechazado por { $server }. Revise el nombre de usuario de sincronización con Editar un servidor.

position-sync-no-fingerprint = No se envió el lugar: no se pudo leer este libro para su huella. Pruebe a emparejar por nombre de archivo en Editar un servidor.

position-sync-pending =
    { $count ->
        [one] 1 lugar espera
       *[other] { $count } lugares esperan
    } para enviarse.

position-sync-book-set = { $title } se sincroniza con { $server }.

position-sync-book-none = { $title } no se sincroniza con ningún servidor.

position-sync-book-sample = Sin sincronización para una muestra. Descargue el libro entero para sincronizarlo.

position-sync-book-not-kept = Elección no guardada: no se pudo escribir el registro de descarga de { $title }.

position-sync-not-matched = Libro no encontrado en { $server } por su contenido. Pruebe a emparejar por nombre de archivo en Editar un servidor.

position-sync-receive-only = El envío está desactivado para { $server }: solo recibe.

position-sync-ahead-page-ask = ¿Ir a la página { $page }, como en { $device }? y o n

position-sync-behind-page-ask = ¿Volver a la página { $page } de { $device }? y o n

position-sync-moved-page = En la página { $page }, como en { $device }.

position-sync-ahead-percent-ask = ¿Ir al { $percent } por ciento, como en { $device }? y o n

position-sync-behind-percent-ask = ¿Volver al { $percent } por ciento de { $device }? y o n

position-sync-moved-percent = Al { $percent } por ciento, como en { $device }.

position-sync-rejected = Lugar rechazado por { $server }: { $reason } Revise la dirección de sincronización con Editar un servidor.

position-sync-no-address = No hay dirección de sincronización para { $server }. Añada una con Editar un servidor.

position-sync-secret-unreadable = Dirección de sincronización de { $server } no leída: el almacén de credenciales no la devolvió. Desbloquéelo e inténtelo de nuevo.

position-sync-address-bad = Dirección de sincronización de { $server } no utilizable. Corríjala con Editar un servidor.

position-sync-changed-not-moved = Ajustes de sincronización cambiados. Nada se movió.

position-sync-changed-not-saved = Ajustes de sincronización cambiados. Nada se guardó.

position-sync-user-bad = Nombre de usuario de sincronización no enviable: { $server }. Quite cualquier dos puntos o carácter oculto con Editar un servidor.

name-position-sync-row-off = Sin sincronización para este libro

name-position-sync-row-default = Como otros libros

name-position-sync-other-device = otro dispositivo

## The command line: tw catalog and tw position.
catalog-download-none-chosen = No se eligió ningún libro para descargar.

catalog-download-no-such-format = No se ofrece ningún archivo { $format } para { $title }.

catalog-download-people-only = No descargado: { $server } es solo para uso de personas. Elija cada libro usted mismo.

catalog-download-copy-failed = Libro no copiado allí. La descarga se queda en su propia carpeta.

position-sync-send-only = La recepción está desactivada para { $server }: solo envía.

position-sync-pull-stays = Lugar de aquí conservado.

position-sync-pull-would-go = La obtención iría allí.

position-sync-pull-would-stay = La obtención conservaría el lugar de aquí.

position-sync-push-further = No enviado: { $server } tiene un lugar más adelante.

position-sync-push-no-fetch = Sin obtención: la sincronización está en solo enviar.

position-sync-push-unweighed = No enviado: el lugar en { $server } de { $device } no se encuentra en este libro.

position-sync-check-failed = Comprobación de sincronización fallida: { $server } no respondió como debía.

position-sync-status-chapter = { $server } tiene el capítulo { $chapter }. De { $device }.

position-sync-status-page = { $server } tiene la página { $page }. De { $device }.

position-sync-status-percent = { $server } tiene el { $percent } por ciento. De { $device }.
