### Book catalogs, beta 7: browsing a catalog, its books and their details.

## The words of a book's row that are not the catalog's (R8).
name-catalog-row-protected = Protegido

name-catalog-row-borrow = Préstamo

name-catalog-row-buy = Comprar

name-catalog-row-subscribe = Suscribirse

name-catalog-row-sample = Muestra

name-catalog-row-downloaded = Descargado

name-catalog-row-newer = Copia más reciente

name-catalog-row-and-others = y otros

name-catalog-row-untitled = Sin título

name-catalog-row-count =
    { $count ->
        [one] 1 entrada
       *[other] { $count } entradas
    }

## The rows of a level and of the servers list besides the books.
name-catalog-more = Más, página { $page }

name-catalog-sort-filter = Ordenar y filtrar

name-catalog-facet = { $group }: { $facet }

name-catalog-facet-chosen = { $group }: { $facet }, elegido

name-catalog-sync-only = Solo sincronización de posición

name-catalog-search-all-row = { $server }: { $row }

name-catalog-skipped-row = { $server } omitido: { $reason }

name-catalog-stopped-row = { $server } detenido: no se preguntó.

name-catalog-search-all-title = Buscar en todos los catálogos { $words }

name-catalog-sort-filter-title = Ordenar y filtrar, { $title }

## A book's actions.
name-catalog-download-read = Descargar y leer

name-catalog-download-later = Descargar para después

name-catalog-other-formats = Otros formatos

name-catalog-details = Detalles

name-catalog-web-page = Abrir la página web

name-catalog-download-sample = Descargar la muestra

name-catalog-download-newer = Descargar la copia más reciente

name-catalog-format = { $format }

name-catalog-format-size = { $format }, { $size } megabytes

name-catalog-formats-title = Otros formatos, { $title }

name-catalog-details-title = Detalles, { $title }

## A book's details, one fact a row, in the spec's order (D7, D8).
name-catalog-fact-title = Título: { $title }

name-catalog-fact-author = Autor: { $author }

name-catalog-fact-series = Serie: { $series }

name-catalog-fact-series-number = Serie: { $series }, número { $number }

name-catalog-fact-formats = Formatos: { $formats }

name-catalog-fact-formats-none = Formatos: ninguno indicado

name-catalog-fact-language = Idioma: { $language }

name-catalog-fact-language-none = Idioma: no indicado

name-catalog-fact-publisher = Editorial: { $publisher }

name-catalog-fact-published = Publicado: { $date }

name-catalog-fact-price = Precio: { $value } { $currency }

name-catalog-fact-protection = Protección: { $kind }

name-catalog-protection-none = Ninguna indicada.

name-catalog-protection-lcp = Readium LCP

name-catalog-protection-adobe = Adobe

name-catalog-protection-other = un tipo que textweaver no puede abrir

name-catalog-fact-accessibility = Accesibilidad, según indica la editorial: { $facts }

name-catalog-accessibility-none = Accesibilidad: no hay información disponible.

name-catalog-fact-a11y-summary = Resumen de accesibilidad: { $summary }

name-catalog-fact-conformance = Conformidad: { $list }

name-catalog-fact-certified = Certificado por { $name }

name-catalog-fact-summary = Resumen: { $summary }

name-catalog-fact-subjects = Materias: { $subjects }

name-catalog-fact-catalog = Catálogo: { $server }, { $host }

## The publisher's accessibility statements, worded as the W3C display
## guide words them; each pair says yes, then no.
name-catalog-a11y-appearance = el texto y la maquetación se pueden cambiar

name-catalog-a11y-appearance-no = el texto y la maquetación no se pueden cambiar

name-catalog-a11y-read-aloud = se puede leer en voz alta o en Braille

name-catalog-a11y-read-aloud-no = no se puede leer del todo en voz alta ni en Braille

name-catalog-a11y-audio = tiene audio grabado

name-catalog-a11y-audio-no = sin audio grabado

name-catalog-a11y-standards = cumple estándares de accesibilidad

name-catalog-a11y-standards-no = no declara cumplir estándares de accesibilidad

name-catalog-a11y-toc = tiene tabla de contenidos

name-catalog-a11y-toc-no = sin tabla de contenidos

name-catalog-a11y-pages = tiene navegación por páginas

name-catalog-a11y-pages-no = sin navegación por páginas

name-catalog-a11y-index = tiene índice

name-catalog-a11y-index-no = sin índice

name-catalog-a11y-math = las matemáticas se pueden leer

name-catalog-a11y-math-no = las matemáticas no se pueden leer

name-catalog-a11y-images = las imágenes están descritas

name-catalog-a11y-images-no = las imágenes no están descritas

name-catalog-a11y-no-hazards = sin riesgos

name-catalog-a11y-hazards = riesgos: { $list }

name-catalog-hazard-flashing = destellos

name-catalog-hazard-motion = simulación de movimiento

name-catalog-hazard-sound = sonido

name-catalog-hazard-unknown = un riesgo que textweaver no conoce

name-catalog-conformance = EPUB Accessibility { $epub }, WCAG { $wcag } nivel { $level }

name-catalog-conformance-unknown = un estándar que textweaver no conoce

## Browsing.
catalog-too-long = Demasiado largo para mostrarlo entero: { $title }. Use la búsqueda.

catalog-place-gone = Lugar guardado desaparecido: de vuelta en { $title }.

catalog-server-changed = { $server } cambió: abierto de nuevo.

catalog-none-open = No hay ningún catálogo abierto. Abra uno antes con Catálogos.

catalog-level-entered-unit =
    { $title }, { $unit ->
        [books] { $count ->
            [one] 1 libro
           *[other] { $count } libros
        }
        [groups] { $count ->
            [one] 1 grupo
           *[other] { $count } grupos
        }
       *[entries] { $count ->
            [one] 1 entrada
           *[other] { $count } entradas
        }
    }.

catalog-home-server-ask = ¿Está { $server } en su propia red? y o n. { $host } es una dirección privada.

catalog-plain-link-ask = ¿Seguir un enlace sin cifrar? y o n. No se envía con él ningún inicio de sesión.

catalog-no-address = No hay dirección de catálogo para { $server }. Añada una con Editar un servidor.

catalog-user-missing = No hay nombre de usuario para { $server }: pide un inicio de sesión. Añada uno con Editar un servidor.

catalog-book-sample = Solo muestra: { $title } es parte de un libro. Descargue la muestra, o use Abrir la página web.

catalog-web-page-ask = ¿Abrir la página web de { $host }? y o n

catalog-link-refused = Enlace rechazado: { $server } llevó adonde su clave o inicio de sesión no deben ir. No se envió nada.

catalog-weaker-sign-in = Inicio de sesión retenido: { $server } pidió la contraseña sin cifrar. No se envió nada.

catalog-sign-in-unsupported = Tipo de inicio de sesión no admitido: { $server } pide uno que textweaver no tiene. Use su propia página web o aplicación.

catalog-searching = Buscando en { $server }.

catalog-book-subscribe = Solo para suscriptores en la web: { $title }. Use Abrir la página web.

catalog-search-all-asks = { $server } omitido: tiene una pregunta que responder antes. Ábralo desde Catálogos.

catalog-search-no-words = No hay palabras que buscar. Escriba una o dos palabras.

catalog-search-too-long = Demasiadas palabras que buscar. Escriba menos.

prompt-catalog-search-any = Buscar en el catálogo, Intro cancela

catalog-search-all-stale = { $server } cambió desde esta búsqueda. Busque de nuevo en todos los catálogos para ver sus libros.

catalog-address-changed = Dirección cambiada: { $server }. Ábralo desde Catálogos para responder por la nueva dirección.

## What came instead of a catalog, for catalog-not-a-catalog-other.
name-catalog-kind-empty = una respuesta vacía

name-catalog-kind-pdf = un archivo PDF

name-catalog-kind-archive = un archivo comprimido

name-catalog-kind-xml = otro tipo de XML

name-catalog-kind-json = otro tipo de JSON

name-catalog-kind-other = otra cosa
