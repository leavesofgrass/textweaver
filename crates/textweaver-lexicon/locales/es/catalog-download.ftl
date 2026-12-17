### Book catalogs, beta 7: downloads, the Downloads list, and the record beside the books.

## The Downloads list: each row leads with its state in words.
name-catalog-download-row-waiting = En espera. { $title }.

name-catalog-download-row-asking = Esperando su respuesta. { $title }. Intro responde.

name-catalog-download-row-password = Esperando su contraseña. { $title }. Intro la escribe.

name-catalog-download-row-stale = Servidor cambiado. { $title }. Intro lo intenta de nuevo.

name-catalog-download-row-stale-final = Servidor cambiado. { $title }. Elíjalo de nuevo en su catálogo.

name-catalog-download-row-held = No iniciado. { $title }. Intro lo inicia.

name-catalog-download-row-starting = Iniciando. { $title }.

name-catalog-download-row-percent = { $percent } por ciento. { $title }.

name-catalog-download-row-size = { $size } megabytes hasta ahora. { $title }.

name-catalog-download-row-done = Hecho. { $title }. Intro lo lee.

name-catalog-download-row-ready = Listo. Intro para leer. { $title }.

name-catalog-download-row-choose-again = Elegir de nuevo. { $title }. Su enlace no se conserva entre sesiones.

name-catalog-download-row-saved = Guardado. { $title }. textweaver no puede abrirlo.

name-catalog-download-row-failed = Fallido. { $title }. { $reason } Intro lo intenta de nuevo.

name-catalog-download-row-stopped = Detenido. { $title }. Intro lo intenta de nuevo.

name-catalog-download-clear = Quitar las descargas terminadas

## A sample's title, in rows and lines: never the book itself.
name-catalog-download-sample-title = Muestra: { $title }

## What came in place of a book.
name-catalog-kind-web-page = una página web

name-catalog-kind-picture = una imagen

name-catalog-kind-text = texto sin formato

## Downloading.
catalog-download-started-format = Descargando { $title } como { $format }.

catalog-download-ready = Listo. Intro para leer. { $title }, en Descargas.

catalog-download-later-done = { $title } descargado. Está en la cola de lectura.

catalog-download-exists-later = Ya descargado: { $title }. Léalo desde la biblioteca.

catalog-download-already-queued = Ya está en Descargas: { $title }.

catalog-download-stale = Servidor cambiado: { $server }. Elija el libro de nuevo en su catálogo.

catalog-downloads-dropped = Descargas descartadas: { $server } cambió. Elija los libros de nuevo en su catálogo.

catalog-download-no-folder = No guardado: no hay carpeta de datos para libros aquí. Inicie textweaver con normalidad para descargar.

catalog-download-none = No hay archivo que descargar: { $title }. Use Abrir la página web.

catalog-download-password-needed = Falta la contraseña: { $server } pide una para descargar { $title }. Abra Descargas y pulse Intro sobre él.

catalog-download-waiting-answer = Esperando su respuesta: { $title }. Abra Descargas y pulse Intro sobre él.

catalog-download-private-link-ask = Enlace hacia su propia red: ¿{ $title }? y o n. { $host } es una dirección privada.

catalog-download-link-not-kept = Elija { $title } de nuevo en su catálogo: su enlace completo no se conserva entre sesiones.

catalog-record-set-aside = Registro de descarga no legible: { $server }. Guardado como { $name }; se empieza uno nuevo.

catalog-downloads-set-aside = Lista de descargas guardada no legible. Guardada como { $name }; se empieza una nueva.

catalog-downloads-choose-again =
    { $count ->
        [one] 1 descarga que elegir de nuevo. Su enlace no se conservó entre sesiones.
       *[other] { $count } descargas que elegir de nuevo. Sus enlaces no se conservaron entre sesiones.
    }

catalog-downloads-cleared =
    { $count ->
        [one] 1 descarga terminada quitada.
       *[other] { $count } descargas terminadas quitadas.
    }

catalog-downloads-nothing-to-clear = No hay nada terminado que quitar.

catalog-download-removed = Quitado de Descargas: { $title }. Un archivo ya guardado se queda.

catalog-download-still-running = Aún se está descargando { $title }.

catalog-folder-not-full-path = Sin cambios: la carpeta de descargas debe ser una ruta completa desde una unidad o un recurso compartido, o estar vacía.

catalog-folder-root = Sin cambios: elija una carpeta dentro de la unidad o del recurso compartido, no la unidad misma.

catalog-folder-bad-name = Sin cambios: la carpeta de descargas tiene un nombre o un carácter que Windows no puede conservar, o es demasiado larga.

catalog-download-folder-moved = Las descargas van ahora a { $folder }; la carpeta anterior se queda en la biblioteca.
