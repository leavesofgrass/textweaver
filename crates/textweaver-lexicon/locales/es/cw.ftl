### CW (Morse code): the speech engine, practice, and keying.

## Beta 4: CW (Morse code) as a speech engine.
cw-sending = CW: { $text }
cw-speed = Velocidad de caracteres { $wpm }, efectiva { $effective } palabras por minuto.
cw-skipped =
    { $count ->
        [one] 1 carácter no enviado en código Morse.
       *[other] { $count } caracteres no enviados en código Morse.
    }

## Beta 4: CW practice (Koch method, random drills, copy checking).
cw-practice-koch-start = Lección Koch { $lesson } de { $total }, { $count } caracteres, el nuevo: { $new }.
cw-practice-characters-start = Caracteres al azar, { $groups } grupos.
cw-practice-words-start = Palabras al azar, { $groups } grupos.
cw-practice-group = Grupo { $n } de { $groups }.
cw-practice-again = Otra vez, grupo { $n } de { $groups }.
cw-practice-perfect = { $correct } de { $total }, todo correcto.
cw-practice-score = { $correct } de { $total }. Fallos: { $missed }. Enviado: { $sent }.
cw-practice-wrong = { $sent } como { $typed }
cw-practice-missing = { $sent } sin copiar
cw-practice-extra = { $typed } de más
cw-practice-round = Ronda: { $correct } de { $total }, { $percent } por ciento.
cw-practice-added = Lección { $lesson }: se añade { $new }.
cw-practice-not-yet = Con { $threshold } por ciento se añade el siguiente carácter.
cw-practice-all-learned = Todos los caracteres aprendidos.
cw-practice-stopped = Práctica detenida.
cw-practice-unavailable = El motor CW no se inició, así que la práctica no puede enviar.
cw-char-period = punto
cw-char-comma = coma
cw-char-equals = igual
cw-char-slash = barra
cw-char-question = signo de interrogación

## Beta 4: CW keying, Morse code typed with a key or paddle. $key is a
## key name, $name a MIDI input's name.
cw-keying-on = Manipulación CW activada. Manipule Morse para escribir.
cw-keying-off = Manipulación CW desactivada.
cw-keying-listening = Manipulación CW: escuchando { $name }.
cw-keying-midi-failed = No se puede abrir { $name }: { $error }. Detenido tras { $seconds } segundos. Desactive y active la manipulación para reintentar.
cw-keying-no-midi = No hay entradas MIDI. La manipulación escuchará cuando se conecte una.
cw-keying-midi-not-in-build = MIDI no está en esta versión de { -brand }.
cw-keying-no-sidetone = Sin tono local: { $error } La manipulación sigue sin él; use el tono local del adaptador o de la radio.
cw-keying-unknown = No es un carácter Morse.
cw-keying-erased = Señal de error: { $text } borrado.
cw-keying-nothing-erased = Señal de error: nada manipulado que borrar.
cw-keying-nothing-to-backspace = Retroceso: nada manipulado que borrar.
cw-keying-rsvp-on = RSVP muestra las palabras que manipula.

## Beta 7: the MIDI input keying listens to, chosen in Settings or found
## by itself. $name is an input's name (or the name saved for it), $seconds
## the limit in seconds, $error the system's words, $count a number of
## inputs.
cw-midi-waiting = No conectado: { $name }. La manipulación lo usará cuando se conecte.
cw-midi-left = Desconectado: { $name }. La manipulación lo usará de nuevo cuando vuelva.
cw-midi-slow = Aún sin respuesta de { $name }. Esperando hasta { $seconds } segundos.
cw-midi-retrying = Aún no se abre: { $name }. Se intentará hasta { $seconds } segundos en total.
cw-midi-no-answer = Se dejó de esperar a { $name }: sin respuesta en { $seconds } segundos. Compruebe que está encendido y al alcance. La manipulación escuchará si responde.
cw-midi-will-not-open = No se puede abrir { $name }. Aparece en la lista, pero el sistema no lo abre. Detenido tras { $seconds } segundos. Compruebe que está encendido y al alcance, o desenchúfelo y vuélvalo a enchufar. Luego desactive y active la manipulación.
cw-midi-skipped = No se abrió: { $name }, tras { $seconds } segundos. Si es su adaptador de llave, elíjalo en Configuración, en Código Morse.
cw-midi-ambiguous = { $count } entradas MIDI coinciden con { $name }. Elija una en Configuración, en Código Morse.
cw-midi-narrowed = Adaptador de llave conectado. Otras entradas MIDI cerradas: { $count }.
cw-midi-list-failed = No se pueden listar las entradas MIDI: { $error }. Se reintentará durante { $seconds } segundos.
cw-midi-list-no-answer = Sin respuesta al listar las entradas MIDI. Se reintentará durante { $seconds } segundos.
cw-midi-list-gave-up = No se pueden listar las entradas MIDI: { $error }. Detenido tras { $seconds } segundos. Desactive y active la manipulación para reintentar.
cw-midi-list-gave-up-no-answer = No se pueden listar las entradas MIDI: sin respuesta en { $seconds } segundos. Desactive y active la manipulación para reintentar.
cw-midi-no-thread = La manipulación MIDI no pudo iniciarse: { $error }. Desactive y active la manipulación para reintentar.
# A label in the settings list: an input saved but not connected now.
cw-midi-choice-not-connected = no conectado, { $name }
# A label in the settings list: one of several inputs that share a name.
cw-midi-choice-numbered = { $name }, { $n } de { $count }

## Beta 7: the keying sidetone follows the sound device. $seconds is how
## long it tries to open the device again, in all.
cw-sidetone-restarted = Tono local reiniciado: cambió el dispositivo.
cw-sidetone-silent = Tono local en silencio: dispositivo de sonido no listo. La manipulación sigue escribiendo. Se reintentará durante { $seconds } segundos.
cw-sidetone-back = Tono local de vuelta.
cw-sidetone-gave-up = Tono local desactivado: dispositivo de sonido no listo en { $seconds } segundos. La manipulación sigue escribiendo. Desactive y active la manipulación para reintentar.

## Beta 7: what keys Morse code (keyboard keys, mouse buttons, MIDI).
## $error is the system's words, $seconds a time limit, $name a key name
## such as KeyZ, $source one of the cw-source-kind-* words.
cw-source-keying-failed = La manipulación CW no puede iniciarse: { $error } Desactive y active la manipulación para reintentar.
cw-source-held = { $source } se detuvo: { $seconds } segundos sin soltarse.
cw-source-kind-keys = Tecla del teclado
cw-source-kind-mouse = Botón del ratón
cw-source-kind-midi = Llave MIDI
cw-source-kind-controller = Tecla del mando
cw-source-kind-serial = Llave serie
cw-keys-unknown = Tecla Morse desconocida: { $name }. Use un nombre como KeyZ o Space.
cw-keys-refused = Tecla Morse rechazada: { $name }. Esa tecla se necesita para otra cosa.
cw-keys-shared = Tecla Morse elegida dos veces: { $name }. Manipula la primera de punto, raya y vertical.
cw-keys-terminal-unproven = Teclas del terminal sin probar todavía. Pulse una tecla Morse para probarlas.
cw-keys-terminal-all = Las teclas del teclado pueden manipular en este terminal.
cw-keys-terminal-none = Las teclas no pueden manipular aquí: este terminal no envía liberaciones reales de tecla. Use los botones del ratón o una llave MIDI.
cw-keys-terminal-control = Las teclas Control no pueden manipular en un terminal. Elija las teclas de corchete en Configuración.
# The words of the settings row "Keying now", joined by a comma and a space.
cw-source-now-off = desactivada
cw-source-now-none = ninguna llave
cw-keys-now-control-brackets = Control, corchetes
cw-keys-now-control = Control
cw-keys-now-brackets = corchetes
cw-keys-now-custom = teclas propias
# $keys is one of the cw-keys-now-* words.
cw-keys-now-unproven = { $keys } sin probar
cw-mouse-now = ratón
# Mouse keying is set, but this app does not yet hand mouse buttons to keying.
cw-mouse-now-not-routed = el ratón aún no puede manipular aquí
cw-mouse-not-routed = El ratón aún no puede manipular en esta aplicación. Manipule con el teclado o una llave MIDI.
cw-mouse-on = Manipulación con ratón activada. Botón izquierdo punto, derecho raya, central manipulador vertical.
cw-mouse-on-swapped = Manipulación con ratón activada. Botón derecho punto, izquierdo raya, central manipulador vertical.
cw-mouse-set = La manipulación con ratón está configurada. Empieza con la manipulación CW.
cw-mouse-off = Manipulación con ratón desactivada. El ratón funciona como siempre.
# Said in the terminal reader each time it captures the mouse for keying.
cw-mouse-terminal-captured = Los clics y la rueda van ahora a la manipulación. Los clics de un lector de pantalla también manipulan, y la rueda no desplaza.
cw-mouse-terminal-failed = La manipulación con ratón falla en este terminal: { $error } Manipule con una llave MIDI o las teclas de corchete.

## Beta 7: the keyer, said when keying turns on. $keyer is a keyer's name,
## as the settings list shows it.
cw-keyer-status = Manipulador: { $keyer }, { $wpm } palabras por minuto.
cw-keyer-status-straight = Manipulador: vertical.
cw-decoder-spaces-off = Los espacios automáticos están desactivados.

## Beta 7, wave 4: the commands CW keying slower and faster. $wpm is the
## keying speed in words per minute.
cw-keying-speed = Velocidad de manipulación { $wpm }.

cw-keying-speed-slowest = Velocidad de manipulación { $wpm }, la más lenta.

cw-keying-speed-fastest = Velocidad de manipulación { $wpm }, la más rápida.

# Said at the first paddle press after the speed moved to the straight key's.
cw-keying-speed-from-hand = Velocidad de manipulación { $wpm }, la de su mano.

## Said after a keying setting changes. $units is a number of dits.
cw-keying-same-from-hand = El manipulador vertical fija entonces la velocidad de las paletas.

cw-word-gap-in-effect = Espacio entre palabras vigente: { $units }.

# A value cut to half a dit at the keying speed.
cw-in-effect-ms = Vigente: { $ms } milisegundos.

# Asked before Delete clears the settings saved for each key.
cw-profiles-forget-question = ¿Olvidar los ajustes guardados por llave? y o n

## Beta 7: where keyed Morse code is typed, and the codes for editing.
## $key and $palette are key names, $char a character, $name and $other
## cw-code-name-* words, $pair a pair of Shift signs.
cw-typing-nowhere = Aquí nada admite texto manipulado.
cw-typing-nowhere-hint = Active el modo de edición con { $key }. O abra la paleta de comandos con { $palette }.
cw-typing-secret = Texto manipulado no admitido: campo secreto. Escríbalo con el teclado.
## $text is what was keyed and not typed, said at the end of the word.
cw-typing-not-typed = { $text } no escrito.
cw-typing-code-unused = Código de { $name } no usado aquí.
cw-typing-document-only = La manipulación escribe solo en el documento. El ajuste es Dónde escribe la manipulación CW.
cw-typing-enter-keyboard = Aquí Intro necesita el teclado.
cw-typing-close-first = Cierre esto primero y luego abra la paleta.
cw-typing-yes-keyboard = Aquí el sí necesita el teclado. Manipule N para no.
cw-typing-text-only = Aquí los códigos de Intro y Escape están desactivados. Deje en reposo la llave, o pulse Intro.
# Not said: it ends the keyed line while Shift waits.
cw-code-shift-mark = <mayús>
cw-code-no-pair = Sin signo de Mayús para { $char }
cw-code-taken = Código de { $name } no usado: es un carácter Morse.
cw-code-twice = Código de { $name } no usado: { $other } tiene el mismo código.
cw-code-bad-pair = Par de Mayús { $pair } no usado: un par es el signo manipulado y luego el signo escrito.
cw-code-name-shift = Mayús
cw-code-name-backspace = Retroceso
cw-code-name-enter = Intro
cw-code-name-space = Espacio
cw-code-name-escape = Escape
cw-code-name-palette = paleta de comandos

## Beta 7: practice by sending, call signs, document words, and the record
## of misses. $text is a group, $n and $groups numbers, $sent, $typed and
## $keyed characters, $chars a list of characters, $file a file name.
cw-practice-mode-send = Práctica enviando: manipule lo que se muestra.
cw-practice-mode-copy = Práctica copiando: escriba lo que oye.
cw-practice-sending = Enviando.
cw-practice-keying-on = Manipulación CW activada para esta ronda.
cw-practice-send = Enviar: { $text }. Grupo { $n } de { $groups }.
cw-practice-send-again = Otra vez. Enviar: { $text }. Grupo { $n } de { $groups }.
cw-practice-send-score = { $correct } de { $total }. Fallos: { $missed }. Manipulado: { $keyed }.
cw-practice-send-wrong = { $sent } manipulado como { $typed }
cw-practice-send-missing = { $sent } sin manipular
cw-practice-send-waiting = Aún no se manipuló nada. Manipule el grupo, o pulse Escape para parar.
cw-practice-keying-lost = Práctica detenida: la manipulación CW se desactivó.
cw-practice-no-keying = No se pudo iniciar la práctica de envío: la manipulación CW no se activó. Empiece de nuevo cuando la llave esté lista.
cw-practice-callsigns-start =
    { $groups ->
        [one] Indicativos, 1 grupo.
       *[other] Indicativos, { $groups } grupos.
    }
cw-practice-document-start =
    { $groups ->
        [one] Palabras del documento, 1 grupo.
       *[other] Palabras del documento, { $groups } grupos.
    }
cw-practice-selection-start =
    { $groups ->
        [one] Palabras seleccionadas, 1 grupo.
       *[other] Palabras seleccionadas, { $groups } grupos.
    }
cw-practice-no-document = No hay ningún documento abierto. Abra uno y empiece esta práctica de nuevo.
cw-practice-few-words = Pocas palabras para practicar: { $count }, y se necesitan { $needed }. Solo cuentan las palabras de letras y cifras sencillas.
cw-practice-set-aside = El progreso de la práctica estaba dañado. Empieza de nuevo, y el archivo antiguo se guarda como { $file }.
cw-practice-read-failed = No se pudo leer el progreso de la práctica: { $error } La práctica de esta sesión no se guarda.
cw-practice-save-failed = No se pudo guardar el progreso de la práctica: { $error } Termine otra ronda para reintentar.
cw-practice-prompt-closed = Práctica detenida: se cerró su línea de entrada.
cw-practice-idle = Práctica detenida: nada manipulado en { $minutes } minutos.
cw-char-colon = dos puntos
cw-char-apostrophe = apóstrofo
cw-char-hyphen = guion
cw-char-open-bracket = corchete de apertura
cw-char-close-bracket = corchete de cierre
cw-char-quote = comillas
cw-char-plus = más
cw-char-at = arroba
cw-char-exclamation = signo de exclamación
cw-char-ampersand = ampersand
cw-char-semicolon = punto y coma
cw-char-underscore = guion bajo
cw-char-dollar = signo de dólar
cw-char-prosign = prosigno

## Beta 7: the Morse code tree. $count and $lesson are numbers, $name a
## character's or place's name, $code a code in words (dah dit dah), $char
## a typed character, $a and $b two names.
cw-tree-title = Árbol del código Morse
cw-tree-open = Árbol del código Morse, { $count } códigos.
cw-tree-open-lesson = Árbol del código Morse, lección { $lesson }: { $count } mostrados.
cw-tree-keys-1 = Teclas de corchete: punto y raya. Izquierda: atrás.
cw-tree-keys-2 = Inicio: el principio. Cualquier carácter: buscarlo.

cw-tree-keys-zoom = Re Pág, Av Pág: zoom. Fin: otra vista.

cw-tree-keys-paddle = Al manipular, amplíe con Re Pág, Av Pág.

cw-tree-size-whole = Árbol entero a la vista.

cw-tree-size-whole-scrolls = Árbol entero, mínimo. Se desplaza.

cw-tree-size-follow = Seguir mi lugar. Zoom { $percent } por ciento.

cw-tree-size-follow-largest = Seguir mi lugar. { $percent } por ciento, mayor.

cw-tree-size-follow-smallest = Seguir mi lugar. { $percent } por ciento, menor.

cw-tree-size-zoom = Zoom { $percent } por ciento.

cw-tree-size-largest = Zoom { $percent } por ciento, el mayor.

cw-tree-size-smallest = Zoom { $percent } por ciento, el menor.

cw-tree-button-zoom-in = Acercar

cw-tree-button-zoom-out = Alejar

cw-tree-button-whole = Árbol entero

cw-tree-button-follow = Seguir mi lugar
cw-tree-dit = punto
cw-tree-dah = raya
cw-tree-row-keying-off = Manipulación: desactivada
cw-tree-row-keying-on = Manipulación: activada
cw-tree-find-later = { $name } no está en esta lección.
cw-tree-practice-running = Detenga primero la práctica, con Escape.
cw-tree-name-not-code = no es un código
cw-tree-node = { $name }. { $code }.
cw-tree-empty = Vacío. { $code }.
cw-tree-later = No está en esta lección. { $code }.
cw-tree-start = Principio. Aún no hay código.
cw-tree-start-last = Principio. Último manipulado: { $name }.
cw-tree-row-dit = Punto: { $name }
cw-tree-row-dah = Raya: { $name }
cw-tree-row-back = Atrás: { $name }
cw-tree-row-no-dit = Punto: sin rama
cw-tree-row-no-dah = Raya: sin rama
cw-tree-row-no-back = Atrás: nada, este es el principio
cw-tree-row-all = Mostrar: los { $count } códigos
cw-tree-row-lesson = Mostrar: lección { $lesson }, { $count } caracteres
cw-tree-name-empty = vacío
cw-tree-name-start = el principio
cw-tree-name-later = no está en esta lección
cw-tree-name-exclamation = exclamación
cw-tree-name-dollar = dólar
cw-tree-or = { $a } o { $b }
cw-tree-no-dit = Desde aquí no hay punto.
cw-tree-no-dah = Desde aquí no hay raya.
cw-tree-at-start = Ya está en el principio.
cw-tree-no-code = No hay código Morse para { $char }.
cw-tree-not-code = No es un código. { $code }.
cw-tree-not-code-long = No es un código. { $count } elementos.
cw-tree-all = Se muestran los { $count } códigos.
cw-tree-lesson = Lección { $lesson } de { $total }: { $count } caracteres mostrados.
cw-tree-no-sound = Sin tono para el árbol. Solo palabras.
cw-tree-legend = Línea de puntos: punto. Línea continua: raya.
cw-tree-drawing = Árbol del código Morse, dibujo
cw-tree-branch-dit = Rama de punto desde { $name }.
cw-tree-branch-dah = Rama de raya desde { $name }.

## Beta 7: "Set up a Morse key" and "Choose a Morse key input". Each row
## leads with what Enter does, and the device name comes last. $name is a
## MIDI input's name, or "NAME, k of n" for inputs of one name; $what is
## dit, dah, straight key or "note N".
cw-setup-row-press = Pulse ahora su llave Morse
cw-setup-row-wait = Espere: leyendo las entradas MIDI
cw-setup-row-again = Intro: escuchar de nuevo
cw-setup-row-uses = Intro usa: { $name }
cw-setup-row-uses-heard = Intro usa, se oyó { $what }: { $name }
cw-setup-row-learns = Intro aprende { $what }: { $name }
cw-setup-row-opening = Abriendo, espere: { $name }
cw-setup-row-tries = Intro prueba: { $name }
cw-setup-row-tries-again = Intro prueba de nuevo: { $name }
cw-setup-row-will-not = No se abre: { $name }
cw-setup-row-not-connected = No conectado: { $name }
cw-setup-row-chosen = Elegido. { $row }
cw-setup-row-midi-none = No hay entradas MIDI conectadas
cw-setup-row-midi-unavailable = Entradas MIDI: no disponibles aquí
cw-setup-row-midi-failed = No se pueden listar las entradas MIDI
cw-setup-row-keys = Teclas: { $keys }. Intro lo explica
cw-setup-row-keys-unavailable = Teclas del teclado: no disponibles aquí
cw-setup-row-keys-learn = Intro aprende las teclas, se oyó { $key }
cw-setup-row-keys-already = Ya es una tecla Morse: { $key }
cw-setup-row-mouse-use = Intro usa los botones del ratón
cw-setup-row-mouse-on = Los botones del ratón ya manipulan
cw-setup-row-mouse-unavailable = Botones del ratón: no disponibles aquí
cw-setup-row-automatic = Intro: entrada MIDI automática
cw-setup-row-list = Intro: elegir de una lista
cw-setup-row-close = Intro: cerrar esta lista

# Beta 7, wave 4: shown after a key is saved; Left and Right change it.
cw-setup-row-speed = Velocidad de manipulación: { $wpm } palabras por minuto

cw-setup-speed-how = Izquierda y Derecha cambian la velocidad de manipulación. Cierre y manipule para probarla.
cw-setup-learn-title = Punto y raya
cw-setup-learn-dit-wait = Punto: pulse ese lado ahora
cw-setup-learn-dit = Punto: { $what }
cw-setup-learn-dah-first = Raya: pulse antes el lado del punto
cw-setup-learn-dah-wait = Raya: púlsela. Manipulador vertical: Intro
cw-setup-learn-dah = Raya: { $what }
cw-setup-learn-save-none = Guardar: aún no se oyó nada
cw-setup-learn-save-straight = Intro: guardar como manipulador vertical
cw-setup-learn-save-both = Intro: guardar punto y raya
# The learn step for a MIDI input: the input is saved too.
cw-setup-learn-save-straight-input = Intro: guardar manipulador vertical y entrada: { $name }
cw-setup-learn-save-both-input = Intro: guardar punto, raya y entrada: { $name }
cw-setup-learn-again = Intro: empezar de nuevo
cw-setup-learn-back = Intro: volver a las entradas
cw-setup-choose-find = Intro: encontrar mi llave al pulsarla
cw-setup-choose-off = Intro: sin entrada MIDI
cw-setup-choose-input = Intro elige: { $name }
cw-setup-choose-chosen = Elegido: { $what }
cw-setup-choose-chosen-absent = Elegido, no conectado: { $name }
cw-setup-choose-reading = Leyendo las entradas MIDI
cw-setup-choose-late = Entradas MIDI: aún sin respuesta
cw-setup-choose-keys = Teclas: { $keys }. Intro cambia
cw-setup-choose-mouse-on = Botones del ratón: activados. Intro desactiva
cw-setup-choose-mouse-off = Botones del ratón: desactivados. Intro activa
## The chooser's "Chosen:" words for the two rows that name no input.
cw-setup-what-automatic = entrada MIDI automática
cw-setup-what-off = sin entrada MIDI
## $ways is the ways offered here, joined with commas.
cw-setup-intro = Configurar una llave Morse. Púlsela ahora: { $ways }. Cada pulsación se nombra con su fila. Intro actúa sobre la fila en foco. Escape sale.
cw-setup-way-midi = una llave MIDI
cw-setup-way-keys = una tecla del teclado
cw-setup-way-mouse = un botón del ratón
cw-setup-intro-none = Configurar una llave Morse. Aquí no se oye ninguna llave. Vaya con las flechas a una fila. Intro actúa sobre ella. Escape sale.
cw-setup-paused = La manipulación CW está en pausa mientras la configuración de la llave está abierta.
cw-setup-choose-intro = Elegir una entrada de llave Morse. Intro actúa sobre una fila. Aquí no se abre nada.
cw-setup-learn-intro-midi = Punto y raya. Pulse el lado del punto y luego el de la raya. Un solo lado: Intro. Entrada: { $name }.
cw-setup-learn-intro-keys = Teclas de punto y raya. Pulse la tecla del punto y luego la de la raya. Una sola tecla: Intro.
cw-setup-how = Pulse su llave Morse. Las flechas mueven. Intro actúa sobre la fila en foco. Escape sale.
cw-setup-learn-how = Pulse el lado del punto y luego el de la raya. Después Intro en la fila de guardar.
cw-setup-prompt-first = Cierre primero la línea de entrada.
cw-setup-closed = Configuración de la llave cerrada.
cw-setup-choose-closed = Lista de entradas cerrada.
cw-setup-nothing-changed = No cambió nada.
cw-setup-keying-on-again = La manipulación CW vuelve a estar activada.
cw-setup-keying-off = La manipulación CW está desactivada. { $key } la activa.
cw-setup-keying-off-no-key = La manipulación CW está desactivada. El comando Manipulación CW la activa.
cw-setup-keying-lost = La manipulación CW estaba activada y no pudo reiniciarse. Está desactivada.
cw-setup-ready = Listo. Pulse ahora su llave Morse.
cw-setup-not-opened-one = Una entrada sin abrir. Intro en su fila la prueba: { $name }.
cw-setup-not-opened-many = Aún sin abrir: { $count } entradas. Intro en una de esas filas la prueba.
# $count is a number of seconds.
cw-setup-no-list = Sin lista de entradas MIDI en { $count } segundos. Las otras filas siguen funcionando.
cw-setup-connected = Conectado, fila { $row } de { $count }: { $name }.
cw-setup-disconnected = Desconectado: { $name }.
cw-setup-no-answer = Sin respuesta, no escucha. Intro en su fila lo intenta de nuevo: { $name }.
cw-setup-trying = Abriendo, hasta { $seconds } segundos: { $name }.
cw-setup-still-opening = Aún abriendo: { $name }.
cw-setup-try-listening = Escuchando ahora. Pulse su llave: { $name }.
cw-setup-try-no-answer = Sin respuesta en { $seconds } segundos. ¿Está encendido? { $name }.
cw-setup-try-busy = Aún se abre otra entrada. Espere, o pulse Escape.
cw-setup-will-not-open = No se abre. Desenchúfelo y vuélvalo a enchufar: { $name }.
cw-setup-not-connected = No conectado. Conéctelo y aparecerá en esta lista: { $name }.
cw-setup-gone = Ya no está conectado. No se guardó nada: { $name }.
cw-setup-silence = No se oyó nada en { $seconds } segundos. Se dejó de escuchar. Intro vuelve a escuchar.
cw-setup-listen-failed = Falló la escucha MIDI. Las otras filas siguen funcionando.
cw-setup-heard-midi = Se oyó { $what }, fila { $row } de { $count }: { $name }.
cw-setup-heard-key = Se oyó la tecla { $key }, fila { $row } de { $count }.
# $button is left mouse, right mouse or middle mouse.
cw-setup-heard-mouse = Se oyó el botón { $button }, fila { $row } de { $count }.
cw-setup-button-left = izquierdo del ratón
cw-setup-button-right = derecho del ratón
cw-setup-button-middle = central del ratón
cw-setup-enter-uses = Intro lo usa.
cw-setup-enter-learns = Intro lo aprende.
cw-setup-what-dit = punto
cw-setup-what-dah = raya
cw-setup-what-straight = manipulador vertical
cw-setup-what-note = nota { $note }
cw-setup-keys-cannot = Aquí las teclas del teclado no pueden manipular. Use otra fila.
# A letter while setup has stopped listening.
cw-setup-not-listening = Ya no escucha. Intro en la fila 1 vuelve a escuchar.
# Two inputs share a name and textweaver cannot tell them apart.
cw-setup-twins = Dos entradas comparten este nombre. Sin abrir: { $name }.
cw-setup-keys-how = Pulse la tecla que quiere como llave Morse. Luego Intro en esta fila.
cw-setup-keys-set = Teclas configuradas: { $keys }. Nada que cambiar.
cw-setup-mouse-set = Los botones del ratón ya manipulan. Nada que cambiar.
cw-setup-already-chosen = Ya está elegido. Nada que cambiar.
cw-setup-learn-dit-heard = Punto: { $what }. Ahora pulse el lado de la raya.
cw-setup-learn-dah-heard = Raya: { $what }. Intro guarda ambos.
cw-setup-learn-same = Igual que el punto: { $what }. Pulse el otro lado.
cw-setup-learn-other-midi = Ignorado: no viene de esta entrada.
cw-setup-learn-other-keys = Ignorado: no es una tecla del teclado.
cw-setup-custom-kept = Las teclas propias siguen guardadas.
cw-setup-saved-midi = Guardado: entrada de llave Morse { $name }.
cw-setup-saved-notes = Guardado: nota del punto { $dit }, de la raya { $dah }, entrada { $name }.
cw-setup-saved-straight-note = Guardado: nota del manipulador vertical { $note }, entrada { $name }.
cw-setup-saved-keys = Guardado: teclas. Punto { $dit }, raya { $dah }.
cw-setup-saved-straight-key = Guardado: manipulador vertical { $key }.
cw-setup-saved-mouse = Guardado: manipulación con ratón activada. Botón izquierdo punto, derecho raya, central vertical.
cw-setup-saved-mouse-swapped = Guardado: manipulación con ratón activada. Botón derecho punto, izquierdo raya, central vertical.
cw-setup-saved-automatic = Guardado: entrada MIDI automática. Se usa un adaptador de llave conocido cuando está conectado.
# Said after a save failed part way, when every setting was put back.
cw-setup-saved-none = No se guardó nada. Los ajustes siguen como antes.
# Said after a save failed part way, when some could not be put back.
# $settings names each such setting, joined by a comma and a space.
cw-setup-saved-stayed = No todo se restauró. Siguen cambiados: { $settings }.

# Practice by listening and by echo (beta 7).
cw-practice-mode-listen = Práctica escuchando: oiga el grupo y luego la respuesta.
cw-practice-mode-echo = Práctica con eco: oiga el grupo y luego manipúlelo de vuelta.
cw-practice-listen-start = Escuchando. Cada grupo, una pausa y luego la respuesta.
cw-practice-listen-again = Otra vez. Escuchando, grupo { $n } de { $groups }.
# $answer is the group, its characters named and spaced.
cw-practice-listen-answer = Respuesta: { $answer }.
# A long answer, cut to fit one line.
cw-practice-listen-more = Respuesta: { $answer } y más.
cw-practice-listen-hint = Escuchando. Intro repite. Escape detiene.
cw-practice-listen-done =
    { $groups ->
        [one] Ronda de escucha terminada: { $groups } grupo.
       *[other] Ronda de escucha terminada: { $groups } grupos.
    }
cw-practice-listen-refused = Escuchar necesita una voz hablada. CW es el motor de voz.
cw-practice-echo = Práctica con eco.
cw-practice-echo-keying-on = Práctica con eco: manipulación CW activada para esta ronda.
cw-practice-echo-group = Manipule lo que oyó. Grupo { $n } de { $groups }.
cw-practice-echo-again = Otra vez. Manipúlelo. Grupo { $n } de { $groups }.
cw-practice-echo-refused = El eco necesita una voz hablada. CW es el motor de voz.
# The character order, said when a round starts and as a progress row.
cw-practice-order-cwa = Orden: CW Academy.
cw-practice-order-custom = Orden: el suyo.
cw-practice-order-dropped =
    { $count ->
        [one] Orden propio: { $count } carácter omitido.
       *[other] Orden propio: { $count } caracteres omitidos.
    }
cw-practice-order-fallback = Orden propio demasiado corto. Se usa el orden de Learn CW Online.
# $names: the prosigns left out, as written (<SK>), joined by a comma.
cw-practice-order-prosigns =
    { $count ->
        [one] Orden propio: { $names } omitido. Aún no se puede evaluar.
       *[other] Orden propio: { $names } omitidos. Aún no se pueden evaluar.
    }
# Choose the Koch lesson.
cw-practice-lesson-ask = Lección Koch, de 1 a { $total }:
cw-practice-lesson-set =
    { $count ->
        [one] Lección Koch { $lesson } de { $total }: { $count } carácter, el nuevo: { $new }.
       *[other] Lección Koch { $lesson } de { $total }: { $count } caracteres, el nuevo: { $new }.
    }
cw-practice-lesson-invalid = No es una lección: escriba un número de 1 a { $total }.
# The session reminder.
cw-practice-reminder =
    { $minutes ->
        [one] { $minutes } minuto de práctica. Buen momento para parar.
       *[other] { $minutes } minutos de práctica. Buen momento para parar.
    }
# Practice progress, one row each.
cw-progress-none = Aún no hay práctica. Pruebe la práctica Koch.
cw-progress-lesson = Lección: { $lesson } de { $total }.
# The newest character of the lesson, on a row of its own.
cw-progress-newest = Nuevo: { $new }.
cw-progress-mode-copy = Modo: copiar.
cw-progress-mode-send = Modo: enviar.
cw-progress-mode-listen = Modo: escuchar.
cw-progress-mode-echo = Modo: eco.
# $scores: up to three percentages, newest last, joined by a comma.
cw-progress-copy = Copia: { $scores } por ciento.
cw-progress-send = Envío: { $scores } por ciento.
cw-progress-missed-copy = Fallos al copiar: { $chars }.
cw-progress-missed-send = Fallos al enviar: { $chars }.
cw-progress-confused-copy =
    { $count ->
        [one] Confundido: { $sent } como { $answered }, { $count } vez, al copiar.
       *[other] Confundido: { $sent } como { $answered }, { $count } veces, al copiar.
    }
cw-progress-confused-send =
    { $count ->
        [one] Confundido: { $sent } como { $answered }, { $count } vez, al enviar.
       *[other] Confundido: { $sent } como { $answered }, { $count } veces, al enviar.
    }
# The same, without the count, when the row would pass 40 characters.
cw-progress-confused-copy-short = Confundido: { $sent } como { $answered }, al copiar.
cw-progress-confused-send-short = Confundido: { $sent } como { $answered }, al enviar.
cw-progress-today =
    { $minutes ->
        [one] Hoy: { $minutes } minuto.
       *[other] Hoy: { $minutes } minutos.
    }
# Said once a run, when the code tree first opens.
cw-tree-map = Un mapa para explorar. Aprenda de oído con la práctica.

## The Morse key comfort check (beta 7). $step is one of the step
## messages below; $what is one of the cw-comfort-what names.
cw-comfort-open = Prueba de comodidad. { $step } Escape sale, sin cambiar nada.

cw-comfort-step-dits = Envíe un punto, diez veces. Haga una pausa entre ellos.

cw-comfort-step-dahs = Envíe una raya, diez veces. Haga una pausa entre ellas.

cw-comfort-step-short = Haga diez pulsaciones cortas. Haga una pausa entre ellas.

cw-comfort-step-long = Haga diez pulsaciones largas, como rayas. Haga una pausa entre ellas.

cw-comfort-row-dits = Paso 1 de 2: diez puntos

cw-comfort-row-dahs = Paso 2 de 2: diez rayas

cw-comfort-row-short = Paso 1 de 2: diez pulsaciones cortas

cw-comfort-row-long = Paso 2 de 2: diez pulsaciones largas

cw-comfort-row-count = Pulsaciones hasta ahora: { $count }

cw-comfort-row-next = Intro: pasar ya al paso siguiente

cw-comfort-row-finish = Intro: terminar y leer los resultados

cw-comfort-row-leave = Intro: salir sin cambiar nada

# Said once a step, at five presses.
cw-comfort-count =
    { $count ->
        [one] { $count } pulsación.
       *[other] { $count } pulsaciones.
    }

cw-comfort-keying-failed = La manipulación no se inició. No hay prueba de comodidad.

cw-comfort-keying-off = Manipulación desactivada. Prueba de comodidad cerrada.

cw-comfort-left = Prueba de comodidad abandonada. Nada ha cambiado.

cw-comfort-closed = Prueba de comodidad cerrada.

cw-comfort-closed-nothing = Prueba de comodidad cerrada. Nada ha cambiado.

cw-comfort-done =
    { $count ->
        [0] Resultados listos. Ningún cambio sugerido.
        [one] Resultados listos. 1 sugerencia.
       *[other] Resultados listos. { $count } sugerencias.
    }

cw-comfort-what-dits = Puntos

cw-comfort-what-dahs = Rayas

cw-comfort-what-short = Pulsaciones cortas

cw-comfort-what-long = Pulsaciones largas

cw-comfort-too-few = { $what }: no hay bastantes para medir.

cw-comfort-uneven = { $what }: demasiado irregulares para leerlos.

cw-comfort-times = { $what }: { $typical } milisegundos típicos. El más corto, { $shortest }.

cw-comfort-instant = { $what }: instantáneo. La llave envía la pulsación y la suelta a la vez.

cw-comfort-paddles-only = Sirve como paletas, no como manipulador vertical.

cw-comfort-no-key = No hay ninguna llave Morse configurada. Use primero Configurar una llave Morse.

cw-comfort-one-each = { $what }: un elemento por pulsación. Bien.

cw-comfort-overran = { $what }: { $n } de { $count } pulsaciones enviaron 2 o más.

cw-comfort-dit-length = Duración del punto: { $ms } milisegundos. Unas { $wpm } palabras por minuto.

cw-comfort-dah-ratio = Duración de la raya: { $ratio } veces la de un punto.

cw-comfort-bounce = Rebote: hasta { $ms } milisegundos.

cw-comfort-no-bounce = Rebote: ninguno visto.

cw-comfort-none-suggested = Ningún cambio sugerido.

cw-comfort-offer-speed = Manipular a { $value } palabras por minuto. Ahora { $now }. Intro lo fija.

cw-comfort-offer-pause = Pausa de repetición a { $value } milisegundos. Ahora { $now }. Intro la fija.

cw-comfort-offer-dah = Duración de la raya a { $value } puntos. Ahora { $now }. Intro la fija.

cw-comfort-offer-filter = Filtro de contacto a { $value } milisegundos. Ahora { $now }. Intro lo fija.

# A change in words, inside the rows below.
cw-comfort-change-speed = velocidad de manipulación { $value } palabras por minuto

cw-comfort-change-pause = pausa de repetición { $value } milisegundos

cw-comfort-change-dah = duración de la raya { $value } puntos

cw-comfort-change-filter = filtro de contacto { $value } milisegundos

cw-comfort-row-set = Fijado: { $change }.

cw-comfort-already-set = Ya fijado: { $change }.

cw-comfort-row-all =
    { $count ->
        [one] Aplicar todo: 1 cambio. { $changes }. Intro lo fija.
       *[other] Aplicar todo: { $count } cambios. { $changes }. Intro los fija.
    }

cw-comfort-row-all-done = Aplicar todo: no queda nada por fijar

cw-comfort-row-close = Intro: cerrar la prueba de comodidad

## "Press any key" in the key setup (beta 7). $key is a key's name in
## words: "Left Control", "Volume up", "F13".
cw-setup-any-row-dit = Intro: pulse cualquier tecla para el punto

cw-setup-any-row-dah = Intro: pulse cualquier tecla para la raya

cw-setup-any-row-listening = Esperando una tecla. Escape detiene

cw-setup-any-row-uses-dit = Intro usa { $key } como punto

cw-setup-any-row-uses-dah = Intro usa { $key } como raya

# $warning is one of the cw-setup-any-warn messages, kept on the row.
cw-setup-any-row-uses-dit-warn = Intro usa { $key } como punto. { $warning }

cw-setup-any-row-uses-dah-warn = Intro usa { $key } como raya. { $warning }

cw-setup-any-press-dit = Pulse la tecla para el punto. Escape detiene.

cw-setup-any-press-dah = Pulse la tecla para la raya. Escape detiene.

cw-setup-any-heard = Se oyó { $key }. Intro la usa.

# $warning is one of the cw-setup-any-warn messages.
cw-setup-any-heard-warn = Se oyó { $key }. { $warning } Intro la usa.

cw-setup-any-warn-volume = También cambia el volumen.

cw-setup-any-warn-media = También controla lo que se está reproduciendo.

cw-setup-any-warn-print-screen = También puede capturar la pantalla.

cw-setup-any-warn-control = También impide que un lector de pantalla hable.

cw-setup-any-confirm = Se oyó { $key }, que las listas también usan. Púlsela otra vez para usarla, o pulse otra tecla.

cw-setup-any-refused = { $key } no puede ser una llave Morse. Pulse otra, o Escape.

cw-setup-any-unknown = Esa tecla no tiene nombre, así que no puede manipular. Pulse otra, o Escape.

cw-setup-any-stopped = Se dejó de escuchar. No se eligió ninguna tecla.

# After a Morse key is saved in the setup.
cw-setup-comfort-hint = Pruebe ahora la prueba de comodidad de la llave Morse. Ajusta la manipulación a su mano, en Herramientas, Código Morse.

# Tap keying (beta 8): keys that send press and release together.
cw-tap-dropped =
    { $count ->
        [one] Cola de toques llena. 1 perdido.
       *[other] Cola de toques llena. { $count } perdidos.
    }
cw-tap-hold-suits = Esta tecla quizá vaya mejor sostenida.
cw-tap-terminal-only = Aquí solo manipulan las teclas de toque: este terminal no envía liberaciones de tecla. Use los botones del ratón o una llave MIDI para las demás.
cw-setup-any-warn-arrows = Al manipular, no se mueve. Listas y texto quedan quietos. { $key } desactiva la manipulación.
cw-setup-any-warn-pages = Al manipular, no pasa página. Los botones de zoom del árbol siguen ampliando. { $key } desactiva la manipulación.
cw-setup-tap-ask = Manipulación por toques. ¿Esta tecla envía la pulsación y la suelta a la vez, como muchos pasapáginas? Las filas siguientes responden.
cw-setup-tap-row-check = Compruébelo por mí
cw-setup-tap-row-checking = Comprobando: una pulsación cada vez
cw-setup-tap-row-yes = Sí, usar manipulación por toques: Intro guarda
cw-setup-tap-row-no = No: Intro guarda como teclas sostenidas
cw-setup-tap-check-press = Pulse la tecla { $count } veces. Una pulsación cada vez.
cw-setup-tap-found-instant = Instantánea. Toques activados.
cw-setup-tap-found-holds = Mide la duración. Se queda sostenida.
cw-setup-tap-straight-refused = Rechazado: el vertical no usa toques.
cw-setup-saved-tap-keys = Guardado: teclas de toque. Punto { $dit }, raya { $dah }.
cw-comfort-offer-tap-dit = Activar toques en esta tecla. La de punto; Intro la fija.
cw-comfort-offer-tap-dah = Activar toques en esta tecla. La de raya; Intro la fija.
cw-comfort-change-tap-dit = manipulación por toques en la tecla de punto
cw-comfort-change-tap-dah = manipulación por toques en la tecla de raya
