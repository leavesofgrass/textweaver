### CW (Morse code): the speech engine, practice, and keying.

## Beta 4: CW (Morse code) as a speech engine.
cw-sending = CW: { $text }
cw-speed = Velocidade dos caracteres { $wpm }, efetiva { $effective } palavras por minuto.
cw-skipped =
    { $count ->
        [one] 1 caractere não enviado em código Morse.
       *[other] { $count } caracteres não enviados em código Morse.
    }

## Beta 4: CW practice (Koch method, random drills, copy checking).
cw-practice-koch-start = Lição Koch { $lesson } de { $total }, { $count } caracteres, o novo: { $new }.
cw-practice-characters-start = Caracteres aleatórios, { $groups } grupos.
cw-practice-words-start = Palavras aleatórias, { $groups } grupos.
cw-practice-group = Grupo { $n } de { $groups }.
cw-practice-again = De novo, grupo { $n } de { $groups }.
cw-practice-perfect = { $correct } de { $total }, tudo certo.
cw-practice-score = { $correct } de { $total }. Erros: { $missed }. Enviado: { $sent }.
cw-practice-wrong = { $sent } como { $typed }
cw-practice-missing = { $sent } não copiado
cw-practice-extra = { $typed } a mais
cw-practice-round = Rodada: { $correct } de { $total }, { $percent } por cento.
cw-practice-added = Lição { $lesson }: { $new } acrescentado.
cw-practice-not-yet = Com { $threshold } por cento entra o próximo caractere.
cw-practice-all-learned = Todos os caracteres aprendidos.
cw-practice-stopped = Prática interrompida.
cw-practice-unavailable = O motor CW não iniciou, então a prática não pode enviar.
cw-char-period = ponto
cw-char-comma = vírgula
cw-char-equals = igual
cw-char-slash = barra
cw-char-question = ponto de interrogação

## Beta 4: CW keying, Morse code typed with a key or paddle. $key is a
## key name, $name a MIDI input's name.
cw-keying-on = Manipulação CW ligada. Manipule Morse para escrever.
cw-keying-off = Manipulação CW desligada.
cw-keying-listening = Manipulação CW: a ouvir { $name }.
cw-keying-midi-failed = Não foi possível abrir { $name }: { $error }. Parou após { $seconds } segundos. Desligue e ligue a manipulação para tentar de novo.
cw-keying-no-midi = Nenhuma entrada MIDI. A manipulação escutará quando uma for conectada.
cw-keying-midi-not-in-build = O MIDI não está nesta versão de { -brand }.
cw-keying-no-sidetone = Sem tom local: { $error } A manipulação continua sem ele; use o tom local do adaptador ou do rádio.
cw-keying-unknown = Não é um caractere Morse.
cw-keying-erased = Sinal de erro: { $text } apagado.
cw-keying-nothing-erased = Sinal de erro: nada manipulado para apagar.
cw-keying-nothing-to-backspace = Backspace: nada manipulado para apagar.
cw-keying-rsvp-on = O RSVP mostra as palavras que manipula.

## Beta 7: the MIDI input keying listens to, chosen in Settings or found
## by itself. $name is an input's name (or the name saved for it), $seconds
## the limit in seconds, $error the system's words, $count a number of
## inputs.
cw-midi-waiting = Não conectado: { $name }. A manipulação o usará quando for conectado.
cw-midi-left = Desconectado: { $name }. A manipulação o usará de novo quando ele voltar.
cw-midi-slow = Ainda sem resposta de { $name }. Esperando até { $seconds } segundos.
cw-midi-retrying = Ainda não abre: { $name }. Tentando por até { $seconds } segundos no total.
cw-midi-no-answer = Espera encerrada por { $name }: sem resposta em { $seconds } segundos. Verifique se está ligado e ao alcance. A manipulação escutará se ele responder.
cw-midi-will-not-open = Não é possível abrir { $name }. Ele está na lista, mas o sistema não o abre. Parou após { $seconds } segundos. Verifique se está ligado e ao alcance, ou desconecte-o e conecte-o de novo. Depois desligue e ligue a manipulação.
cw-midi-skipped = Não aberto: { $name }, após { $seconds } segundos. Se é o seu adaptador de chave, escolha-o nas Configurações, em Código Morse.
cw-midi-ambiguous = { $count } entradas MIDI correspondem a { $name }. Escolha uma nas Configurações, em Código Morse.
cw-midi-narrowed = Adaptador de chave conectado. Outras entradas MIDI fechadas: { $count }.
cw-midi-list-failed = Não foi possível listar as entradas MIDI: { $error }. Tentando de novo por { $seconds } segundos.
cw-midi-list-no-answer = Sem resposta ao listar as entradas MIDI. Tentando de novo por { $seconds } segundos.
cw-midi-list-gave-up = Não é possível listar as entradas MIDI: { $error }. Parou após { $seconds } segundos. Desligue e ligue a manipulação para tentar de novo.
cw-midi-list-gave-up-no-answer = Não é possível listar as entradas MIDI: sem resposta em { $seconds } segundos. Desligue e ligue a manipulação para tentar de novo.
cw-midi-no-thread = A manipulação MIDI não pôde começar: { $error }. Desligue e ligue a manipulação para tentar de novo.
# A label in the settings list: an input saved but not connected now.
cw-midi-choice-not-connected = não conectada, { $name }
# A label in the settings list: one of several inputs that share a name.
cw-midi-choice-numbered = { $name }, { $n } de { $count }

## Beta 7: the keying sidetone follows the sound device. $seconds is how
## long it tries to open the device again, in all.
cw-sidetone-restarted = Tom local reiniciado: o dispositivo mudou.
cw-sidetone-silent = Tom local mudo: dispositivo de som não pronto. A manipulação ainda escreve. Tentando por { $seconds } segundos.
cw-sidetone-back = Tom local de volta.
cw-sidetone-gave-up = Tom local desligado: dispositivo de som não pronto em { $seconds } segundos. A manipulação ainda escreve. Desligue e ligue a manipulação para tentar de novo.

## Beta 7: what keys Morse code (keyboard keys, mouse buttons, MIDI).
## $error is the system's words, $seconds a time limit, $name a key name
## such as KeyZ, $source one of the cw-source-kind-* words.
cw-source-keying-failed = A manipulação CW não pode começar: { $error } Desligue e ligue a manipulação para tentar de novo.
cw-source-held = { $source } parou. Tempo pressionado: { $seconds } segundos.
cw-source-kind-keys = Tecla do teclado
cw-source-kind-mouse = Botão do mouse
cw-source-kind-midi = Chave MIDI
cw-source-kind-controller = Chave do controle
cw-source-kind-serial = Chave serial
cw-keys-unknown = Tecla Morse desconhecida: { $name }. Use um nome como KeyZ ou Space.
cw-keys-refused = Tecla Morse recusada: { $name }. Essa tecla é necessária para outra coisa.
cw-keys-shared = Tecla Morse escolhida duas vezes: { $name }. Ela manipula a primeira entre ponto, traço e manipulador vertical.
cw-keys-terminal-unproven = Teclas do terminal ainda não comprovadas. Pressione uma tecla Morse para testá-las.
cw-keys-terminal-all = As teclas do teclado podem manipular neste terminal.
cw-keys-terminal-none = As teclas não manipulam aqui: este terminal não envia a soltura real das teclas. Use os botões do mouse ou uma chave MIDI.
cw-keys-terminal-control = As teclas Control não manipulam num terminal. Escolha as teclas de colchete nas Configurações.
# The words of the settings row "Keying now", joined by a comma and a space.
cw-source-now-off = desligada
cw-source-now-none = nenhuma chave
cw-keys-now-control-brackets = Control, colchetes
cw-keys-now-control = Control
cw-keys-now-brackets = colchetes
cw-keys-now-custom = teclas próprias
# $keys is one of the cw-keys-now-* words.
cw-keys-now-unproven = { $keys }: não comprovado
cw-mouse-now = mouse
# Mouse keying is set, but this app does not yet hand mouse buttons to keying.
cw-mouse-now-not-routed = o mouse ainda não pode manipular aqui
cw-mouse-not-routed = O mouse ainda não pode manipular neste aplicativo. Manipule com o teclado ou uma chave MIDI.
cw-mouse-on = Manipulação com o mouse ligada. Esquerdo ponto, direito traço, do meio manipulador vertical.
cw-mouse-on-swapped = Manipulação com o mouse ligada. Direito ponto, esquerdo traço, do meio manipulador vertical.
cw-mouse-set = A manipulação com o mouse está definida. Começa com a manipulação CW.
cw-mouse-off = Manipulação com o mouse desligada. O mouse funciona como de costume.
# Said in the terminal reader each time it captures the mouse for keying.
cw-mouse-terminal-captured = Cliques e a roda vão agora para a manipulação. Os cliques de um leitor de tela também manipulam, e a roda não rola.
cw-mouse-terminal-failed = A manipulação com o mouse falha neste terminal: { $error } Manipule com uma chave MIDI ou as teclas de colchete.

## Beta 7: the keyer, said when keying turns on. $keyer is a keyer's name,
## as the settings list shows it.
cw-keyer-status = Manipulador: { $keyer }, { $wpm } palavras por minuto.
cw-keyer-status-straight = Manipulador: vertical.
cw-decoder-spaces-off = Espaços automáticos desligados.

## Beta 7, wave 4: the commands CW keying slower and faster. $wpm is the
## keying speed in words per minute.
cw-keying-speed = Velocidade de manipulação { $wpm }.

cw-keying-speed-slowest = Velocidade de manipulação { $wpm }, a mais lenta.

cw-keying-speed-fastest = Velocidade de manipulação { $wpm }, a mais rápida.

# Said at the first paddle press after the speed moved to the straight key's.
cw-keying-speed-from-hand = Velocidade de manipulação { $wpm }, a da sua mão.

## Said after a keying setting changes. $units is a number of dits.
cw-keying-same-from-hand = O manipulador vertical define então a velocidade das pás.

cw-word-gap-in-effect = Espaço entre palavras em vigor: { $units }.

# A value cut to half a dit at the keying speed.
cw-in-effect-ms = Em vigor: { $ms } milissegundos.

# Asked before Delete clears the settings saved for each key.
cw-profiles-forget-question = Esquecer os ajustes salvos por chave? y ou n

## Beta 7: where keyed Morse code is typed, and the codes for editing.
## $key and $palette are key names, $char a character, $name and $other
## cw-code-name-* words, $pair a pair of Shift signs.
cw-typing-nowhere = Nada aqui recebe texto manipulado.
cw-typing-nowhere-hint = Ligue o modo de edição com { $key }. Ou abra a paleta de comandos com { $palette }.
cw-typing-secret = Texto manipulado não aceito: campo secreto. Digite-o no teclado.
## $text is what was keyed and not typed, said at the end of the word.
cw-typing-not-typed = { $text } não escrito.
cw-typing-code-unused = Código de { $name } não usado aqui.
cw-typing-document-only = A manipulação só escreve no documento. A configuração é Onde a manipulação CW escreve.
cw-typing-enter-keyboard = Aqui o Enter exige o teclado.
cw-typing-close-first = Feche isto primeiro, depois abra a paleta.
cw-typing-yes-keyboard = Aqui o sim exige o teclado. Manipule N para não.
cw-typing-text-only = Os códigos de Enter e Escape estão desligados aqui. Solte a chave, ou pressione Enter.
# Not said: it ends the keyed line while Shift waits.
cw-code-shift-mark = <shift>
cw-code-no-pair = Sem sinal de Shift para { $char }
cw-code-taken = Código de { $name } não usado: é um caractere Morse.
cw-code-twice = Código de { $name } não usado: o de { $other } é igual.
cw-code-bad-pair = Par de Shift { $pair } não usado: um par é o sinal manipulado, depois o sinal escrito.
cw-code-name-shift = Shift
cw-code-name-backspace = Backspace
cw-code-name-enter = Enter
cw-code-name-space = Espaço
cw-code-name-escape = Escape
cw-code-name-palette = paleta de comandos

## Beta 7: practice by sending, call signs, document words, and the record
## of misses. $text is a group, $n and $groups numbers, $sent, $typed and
## $keyed characters, $chars a list of characters, $file a file name.
cw-practice-mode-send = Prática de envio: manipule o que é mostrado.
cw-practice-mode-copy = Prática de cópia: digite o que ouve.
cw-practice-sending = Enviando.
cw-practice-keying-on = Manipulação CW ligada nesta rodada.
cw-practice-send = Manipule: { $text }. Grupo { $n } de { $groups }.
cw-practice-send-again = De novo. Manipule: { $text }. Grupo { $n } de { $groups }.
cw-practice-send-score = { $correct } de { $total }. Erros: { $missed }. Você manipulou: { $keyed }.
cw-practice-send-wrong = { $sent } manipulado como { $typed }
cw-practice-send-missing = { $sent } não manipulado
cw-practice-send-waiting = Nada manipulado ainda. Manipule o grupo, ou pressione Escape para parar.
cw-practice-keying-lost = Prática interrompida: a manipulação CW desligou.
cw-practice-no-keying = Não foi possível começar a prática de envio: a manipulação CW não ligou. Comece de novo quando a chave estiver pronta.
cw-practice-callsigns-start =
    { $groups ->
        [one] Indicativos, 1 grupo.
       *[other] Indicativos, { $groups } grupos.
    }
cw-practice-document-start =
    { $groups ->
        [one] Palavras do documento, 1 grupo.
       *[other] Palavras do documento, { $groups } grupos.
    }
cw-practice-selection-start =
    { $groups ->
        [one] Palavras selecionadas, 1 grupo.
       *[other] Palavras selecionadas, { $groups } grupos.
    }
cw-practice-no-document = Nenhum documento aberto. Abra um e comece esta prática de novo.
cw-practice-few-words = Poucas palavras para praticar: { $count }, e são necessárias { $needed }. Só contam palavras de letras e algarismos simples.
cw-practice-set-aside = O progresso da prática estava danificado. Ele recomeça, e o arquivo antigo foi guardado como { $file }.
cw-practice-read-failed = Não foi possível ler o progresso da prática: { $error } A prática desta sessão não é salva.
cw-practice-save-failed = Não foi possível salvar o progresso da prática: { $error } Termine outra rodada para tentar de novo.
cw-practice-prompt-closed = Prática interrompida: o prompt fechou.
cw-practice-idle = Prática interrompida: nada manipulado por { $minutes } minutos.
cw-char-colon = dois-pontos
cw-char-apostrophe = apóstrofo
cw-char-hyphen = hífen
cw-char-open-bracket = abre colchete
cw-char-close-bracket = fecha colchete
cw-char-quote = aspas
cw-char-plus = mais
cw-char-at = arroba
cw-char-exclamation = ponto de exclamação
cw-char-ampersand = e comercial
cw-char-semicolon = ponto e vírgula
cw-char-underscore = sublinhado
cw-char-dollar = cifrão
cw-char-prosign = pró-sinal

## Beta 7: the Morse code tree. $count and $lesson are numbers, $name a
## character's or place's name, $code a code in words (dah dit dah), $char
## a typed character, $a and $b two names.
cw-tree-title = Árvore de código Morse
cw-tree-open = Árvore de código Morse, { $count } códigos.
cw-tree-open-lesson = Árvore de código Morse, lição { $lesson }: { $count } mostrados.
cw-tree-keys-1 = Colchetes: dit e dah. Esquerda: voltar.
cw-tree-keys-2 = Home: início. Um caractere: achá-lo.

cw-tree-keys-zoom = Page Up, Down: zoom. End: mudar a vista.

cw-tree-keys-paddle = Ao manipular: zoom com Page Up, Down.

cw-tree-size-whole = Árvore inteira à vista.

cw-tree-size-whole-scrolls = Árvore inteira, tamanho mínimo. Rola.

cw-tree-size-follow = Seguir posição. Zoom { $percent } por cento.

cw-tree-size-follow-largest = Seguir posição. { $percent } por cento, o maior.

cw-tree-size-follow-smallest = Seguir posição. { $percent } por cento, o menor.

cw-tree-size-zoom = Zoom { $percent } por cento.

cw-tree-size-largest = Zoom { $percent } por cento, o maior.

cw-tree-size-smallest = Zoom { $percent } por cento, o menor.

cw-tree-button-zoom-in = Aproximar

cw-tree-button-zoom-out = Afastar

cw-tree-button-whole = Árvore inteira

cw-tree-button-follow = Seguir a minha posição
cw-tree-dit = dit
cw-tree-dah = dah
cw-tree-row-keying-off = Manipulação: desligada
cw-tree-row-keying-on = Manipulação: ligada
cw-tree-find-later = { $name } não está nesta lição.
cw-tree-practice-running = Pare a prática primeiro, com Escape.
cw-tree-name-not-code = não é um código
cw-tree-node = { $name }. { $code }.
cw-tree-empty = Vazio. { $code }.
cw-tree-later = Fora desta lição. { $code }.
cw-tree-start = Início. Sem código ainda.
cw-tree-start-last = Início. Último manipulado: { $name }.
cw-tree-row-dit = Dit: { $name }
cw-tree-row-dah = Dah: { $name }
cw-tree-row-back = Voltar: { $name }
cw-tree-row-no-dit = Dit: sem ramo
cw-tree-row-no-dah = Dah: sem ramo
cw-tree-row-no-back = Voltar: nada, este é o início
cw-tree-row-all = Mostrar: todos os { $count } códigos
cw-tree-row-lesson = Mostrar: lição { $lesson }, { $count } caracteres
cw-tree-name-empty = vazio
cw-tree-name-start = o início
cw-tree-name-later = fora desta lição
cw-tree-name-exclamation = exclamação
cw-tree-name-dollar = cifrão
cw-tree-or = { $a } ou { $b }
cw-tree-no-dit = Sem dit a partir daqui.
cw-tree-no-dah = Sem dah a partir daqui.
cw-tree-at-start = Já no início.
cw-tree-no-code = Sem código Morse para { $char }.
cw-tree-not-code = Não é um código. { $code }.
cw-tree-not-code-long = Não é um código. { $count } elementos.
cw-tree-all = Todos os { $count } códigos mostrados.
cw-tree-lesson = Lição { $lesson } de { $total }: { $count } caracteres mostrados.
cw-tree-no-sound = Sem tom para a árvore. Só palavras.
cw-tree-legend = Linha pontilhada: dit. Linha contínua: dah.
cw-tree-drawing = Árvore de código Morse, desenho
cw-tree-branch-dit = Ramo dit a partir de { $name }.
cw-tree-branch-dah = Ramo dah a partir de { $name }.

## Beta 7: "Set up a Morse key" and "Choose a Morse key input". Each row
## leads with what Enter does, and the device name comes last. $name is a
## MIDI input's name, or "NAME, k of n" for inputs of one name; $what is
## dit, dah, straight key or "note N".
cw-setup-row-press = Pressione a sua chave Morse agora
cw-setup-row-wait = Aguarde: lendo as entradas MIDI
cw-setup-row-again = Enter: escutar de novo
cw-setup-row-uses = Enter usa: { $name }
cw-setup-row-uses-heard = Enter usa, ouvido { $what }: { $name }
cw-setup-row-learns = Enter aprende { $what }: { $name }
cw-setup-row-opening = Abrindo, aguarde: { $name }
cw-setup-row-tries = Enter tenta: { $name }
cw-setup-row-tries-again = Enter tenta de novo: { $name }
cw-setup-row-will-not = Não abre: { $name }
cw-setup-row-not-connected = Não conectado: { $name }
cw-setup-row-chosen = Escolhido. { $row }
cw-setup-row-midi-none = Nenhuma entrada MIDI conectada
cw-setup-row-midi-unavailable = Entradas MIDI: indisponíveis aqui
cw-setup-row-midi-failed = Não é possível listar as entradas MIDI
cw-setup-row-keys = Teclas: { $keys }. Enter explica
cw-setup-row-keys-unavailable = Teclas do teclado: indisponíveis aqui
cw-setup-row-keys-learn = Enter aprende as teclas, ouvido { $key }
cw-setup-row-keys-already = Já é uma tecla Morse: { $key }
cw-setup-row-mouse-use = Enter usa os botões do mouse
cw-setup-row-mouse-on = Os botões do mouse já manipulam
cw-setup-row-mouse-unavailable = Botões do mouse: indisponíveis aqui
cw-setup-row-automatic = Enter: entrada MIDI automática
cw-setup-row-list = Enter: escolher numa lista
cw-setup-row-close = Enter: fechar esta lista

# Beta 7, wave 4: shown after a key is saved; Left and Right change it.
cw-setup-row-speed = Velocidade de manipulação: { $wpm } palavras por minuto

cw-setup-speed-how = Esquerda e Direita mudam a velocidade de manipulação. Feche e manipule para experimentar.
cw-setup-learn-title = Ponto e traço
cw-setup-learn-dit-wait = Ponto: pressione esse lado agora
cw-setup-learn-dit = Ponto: { $what }
cw-setup-learn-dah-first = Traço: pressione antes o lado do ponto
cw-setup-learn-dah-wait = Traço: pressione-o. Vertical: Enter
cw-setup-learn-dah = Traço: { $what }
cw-setup-learn-save-none = Salvar: nada ouvido ainda
cw-setup-learn-save-straight = Enter: salvar como vertical
cw-setup-learn-save-both = Enter: salvar ponto e traço
# The learn step for a MIDI input: the input is saved too.
cw-setup-learn-save-straight-input = Enter: salvar vertical e entrada: { $name }
cw-setup-learn-save-both-input = Enter: salvar ponto, traço e entrada: { $name }
cw-setup-learn-again = Enter: recomeçar
cw-setup-learn-back = Enter: voltar às entradas
cw-setup-choose-find = Enter: achar a chave pressionando-a
cw-setup-choose-off = Enter: nenhuma entrada MIDI
cw-setup-choose-input = Enter escolhe: { $name }
cw-setup-choose-chosen = Escolhido: { $what }
cw-setup-choose-chosen-absent = Escolhido, não conectado: { $name }
cw-setup-choose-reading = Lendo as entradas MIDI
cw-setup-choose-late = Entradas MIDI: ainda sem resposta
cw-setup-choose-keys = Teclas: { $keys }. Enter muda
cw-setup-choose-mouse-on = Botões do mouse: ligados. Enter desliga
cw-setup-choose-mouse-off = Botões do mouse: desligados. Enter liga
## The chooser's "Chosen:" words for the two rows that name no input.
cw-setup-what-automatic = entrada MIDI automática
cw-setup-what-off = nenhuma entrada MIDI
## $ways is the ways offered here, joined with commas.
cw-setup-intro = Configurar uma chave Morse. Pressione-a agora: { $ways }. Cada pressão é nomeada com a sua linha. Enter age na linha em foco. Escape sai.
cw-setup-way-midi = uma chave MIDI
cw-setup-way-keys = uma tecla do teclado
cw-setup-way-mouse = um botão do mouse
cw-setup-intro-none = Configurar uma chave Morse. Nenhuma chave pode ser ouvida aqui. Use as setas até uma linha. Enter age nela. Escape sai.
cw-setup-paused = Manipulação CW em pausa. A configuração está aberta.
cw-setup-choose-intro = Escolher a entrada da chave Morse. Enter age numa linha. Nada é aberto aqui.
cw-setup-learn-intro-midi = Ponto e traço. Pressione o lado do ponto, depois o lado do traço. Só um lado: Enter. Entrada: { $name }.
cw-setup-learn-intro-keys = Teclas de ponto e traço. Pressione a tecla do ponto, depois a tecla do traço. Só uma tecla: Enter.
cw-setup-how = Pressione a sua chave Morse. As setas movem. Enter age na linha em foco. Escape sai.
cw-setup-learn-how = Pressione o ponto, depois o traço. Depois Enter na linha de salvar.
cw-setup-prompt-first = Feche o prompt primeiro.
cw-setup-closed = Configuração fechada.
cw-setup-choose-closed = Lista de entradas fechada.
cw-setup-nothing-changed = Nada mudou.
cw-setup-keying-on-again = A manipulação CW está ligada de novo.
cw-setup-keying-off = A manipulação CW está desligada. { $key } a liga.
cw-setup-keying-off-no-key = A manipulação CW está desligada. O comando Manipulação CW a liga.
cw-setup-keying-lost = A manipulação CW não pôde reiniciar. Está desligada.
cw-setup-ready = Pronto. Pressione a sua chave Morse agora.
cw-setup-not-opened-one = Uma entrada não aberta. Enter na sua linha a tenta: { $name }.
cw-setup-not-opened-many = Ainda não abertas: { $count } entradas. Enter numa dessas linhas a tenta.
# $count is a number of seconds.
cw-setup-no-list = Sem lista de entradas MIDI em { $count } segundos. As outras linhas ainda funcionam.
cw-setup-connected = Conectado, linha { $row } de { $count }: { $name }.
cw-setup-disconnected = Desconectado: { $name }.
cw-setup-no-answer = Sem resposta, não escutando. Enter na sua linha tenta de novo: { $name }.
cw-setup-trying = Abrindo, até { $seconds } segundos: { $name }.
cw-setup-still-opening = Ainda abrindo: { $name }.
cw-setup-try-listening = Escutando agora. Pressione a sua chave: { $name }.
cw-setup-try-no-answer = Sem resposta em { $seconds } segundos. Está ligado? { $name }.
cw-setup-try-busy = Ainda abrindo outra entrada. Aguarde, ou pressione Escape.
cw-setup-will-not-open = Não abre. Desconecte e conecte de novo: { $name }.
cw-setup-not-connected = Não conectado. Conecte-o e ele aparece aqui: { $name }.
cw-setup-gone = Não mais conectado. Nada salvo: { $name }.
cw-setup-silence = Nada ouvido em { $seconds } segundos. A escuta parou. Enter escuta de novo.
cw-setup-listen-failed = A escuta MIDI falhou. As outras linhas ainda funcionam.
cw-setup-heard-midi = Ouvido { $what }, linha { $row } de { $count }: { $name }.
cw-setup-heard-key = Ouvida a tecla { $key }, linha { $row } de { $count }.
# $button is left mouse, right mouse or middle mouse.
cw-setup-heard-mouse = Ouvido o botão { $button }, linha { $row } de { $count }.
cw-setup-button-left = esquerdo do mouse
cw-setup-button-right = direito do mouse
cw-setup-button-middle = do meio do mouse
cw-setup-enter-uses = Enter a usa.
cw-setup-enter-learns = Enter a aprende.
cw-setup-what-dit = ponto
cw-setup-what-dah = traço
cw-setup-what-straight = manipulador vertical
cw-setup-what-note = nota { $note }
cw-setup-keys-cannot = Teclas do teclado não manipulam aqui. Use outra linha.
# A letter while setup has stopped listening.
cw-setup-not-listening = Não escutando agora. Enter na linha 1 escuta de novo.
# Two inputs share a name and textweaver cannot tell them apart.
cw-setup-twins = Duas entradas têm este nome. Não aberta: { $name }.
cw-setup-keys-how = Pressione a tecla Morse que quer. Depois Enter nesta linha.
cw-setup-keys-set = Teclas definidas: { $keys }. Nada a mudar.
cw-setup-mouse-set = Os botões do mouse já manipulam. Nada a mudar.
cw-setup-already-chosen = Já escolhido. Nada a mudar.
cw-setup-learn-dit-heard = Ponto: { $what }. Agora pressione o lado do traço.
cw-setup-learn-dah-heard = Traço: { $what }. Enter salva os dois.
cw-setup-learn-same = Igual ao ponto: { $what }. Pressione o outro lado.
cw-setup-learn-other-midi = Ignorado: não é desta entrada.
cw-setup-learn-other-keys = Ignorado: não é uma tecla do teclado.
cw-setup-custom-kept = As teclas próprias continuam salvas.
cw-setup-saved-midi = Salvo: entrada da chave Morse { $name }.
cw-setup-saved-notes = Salvo: nota do ponto { $dit }, do traço { $dah }, entrada { $name }.
cw-setup-saved-straight-note = Salvo: nota do manipulador vertical { $note }, entrada { $name }.
cw-setup-saved-keys = Salvo: teclas. Ponto { $dit }, traço { $dah }.
cw-setup-saved-straight-key = Salvo: manipulador vertical { $key }.
cw-setup-saved-mouse = Salvo: manipulação com o mouse ligada. Esquerdo ponto, direito traço, do meio vertical.
cw-setup-saved-mouse-swapped = Salvo: manipulação com o mouse ligada. Direito ponto, esquerdo traço, do meio vertical.
cw-setup-saved-automatic = Salvo: entrada MIDI automática. Um adaptador de chave conhecido é usado quando conectado.
# Said after a save failed part way, when every setting was put back.
cw-setup-saved-none = Nada foi salvo. As configurações estão como antes.
# Said after a save failed part way, when some could not be put back.
# $settings names each such setting, joined by a comma and a space.
cw-setup-saved-stayed = Nem tudo foi restaurado. Ainda mudadas: { $settings }.

# Practice by listening and by echo (beta 7).
cw-practice-mode-listen = Prática de escuta: ouça o grupo e depois a resposta.
cw-practice-mode-echo = Prática de eco: ouça o grupo e depois manipule-o de volta.
cw-practice-listen-start = Escutando. Cada grupo, uma pausa e depois a resposta.
cw-practice-listen-again = De novo. Escutando, grupo { $n } de { $groups }.
# $answer is the group, its characters named and spaced.
cw-practice-listen-answer = Resposta: { $answer }.
# A long answer, cut to fit one line.
cw-practice-listen-more = Resposta: { $answer } e mais.
cw-practice-listen-hint = Escutando. Enter repete. Escape para.
cw-practice-listen-done =
    { $groups ->
        [one] Rodada de escuta concluída: { $groups } grupo.
       *[other] Rodada de escuta concluída: { $groups } grupos.
    }
cw-practice-listen-refused = Escutar precisa de uma voz falada. O CW é o motor de fala.
cw-practice-echo = Prática de eco.
cw-practice-echo-keying-on = Prática de eco: manipulação CW ligada nesta rodada.
cw-practice-echo-group = Manipule o que ouviu. Grupo { $n } de { $groups }.
cw-practice-echo-again = De novo. Manipule. Grupo { $n } de { $groups }.
cw-practice-echo-refused = O eco precisa de uma voz falada. O CW é o motor de fala.
# The character order, said when a round starts and as a progress row.
cw-practice-order-cwa = Ordem: CW Academy.
cw-practice-order-custom = Ordem: a sua.
cw-practice-order-dropped =
    { $count ->
        [one] Ordem própria: { $count } caractere deixado de fora.
       *[other] Ordem própria: { $count } caracteres deixados de fora.
    }
cw-practice-order-fallback = Ordem própria curta demais. A ordem do Learn CW Online será usada.
# $names: the prosigns left out, as written (<SK>), joined by a comma.
cw-practice-order-prosigns =
    { $count ->
        [one] Ordem própria: { $names } deixado de fora. Ainda não dá para avaliá-lo.
       *[other] Ordem própria: { $names } deixados de fora. Ainda não dá para avaliá-los.
    }
# Choose the Koch lesson.
cw-practice-lesson-ask = Lição Koch, de 1 a { $total }:
cw-practice-lesson-set =
    { $count ->
        [one] Lição Koch { $lesson } de { $total }: { $count } caractere, o novo: { $new }.
       *[other] Lição Koch { $lesson } de { $total }: { $count } caracteres, o novo: { $new }.
    }
cw-practice-lesson-invalid = Não é uma lição: digite um número de 1 a { $total }.
# The session reminder.
cw-practice-reminder =
    { $minutes ->
        [one] { $minutes } minuto de prática. Bom momento para parar.
       *[other] { $minutes } minutos de prática. Bom momento para parar.
    }
# Practice progress, one row each.
cw-progress-none = Ainda sem prática. Experimente a prática Koch.
cw-progress-lesson = Lição: { $lesson } de { $total }.
# The newest character of the lesson, on a row of its own.
cw-progress-newest = Novo: { $new }.
cw-progress-mode-copy = Modo: cópia.
cw-progress-mode-send = Modo: envio.
cw-progress-mode-listen = Modo: escuta.
cw-progress-mode-echo = Modo: eco.
# $scores: up to three percentages, newest last, joined by a comma.
cw-progress-copy = Cópia: { $scores } por cento.
cw-progress-send = Envio: { $scores } por cento.
cw-progress-missed-copy = Erros na cópia: { $chars }.
cw-progress-missed-send = Erros no envio: { $chars }.
cw-progress-confused-copy =
    { $count ->
        [one] Confundido: { $sent } como { $answered }, { $count } vez, na cópia.
       *[other] Confundido: { $sent } como { $answered }, { $count } vezes, na cópia.
    }
cw-progress-confused-send =
    { $count ->
        [one] Confundido: { $sent } como { $answered }, { $count } vez, no envio.
       *[other] Confundido: { $sent } como { $answered }, { $count } vezes, no envio.
    }
# The same, without the count, when the row would pass 40 characters.
cw-progress-confused-copy-short = Confundido: { $sent } como { $answered }, na cópia.
cw-progress-confused-send-short = Confundido: { $sent } como { $answered }, no envio.
cw-progress-today =
    { $minutes ->
        [one] Hoje: { $minutes } minuto.
       *[other] Hoje: { $minutes } minutos.
    }
# Said once a run, when the code tree first opens.
cw-tree-map = Um mapa para explorar. Aprenda de ouvido com a prática.

## The Morse key comfort check (beta 7). $step is one of the step
## messages below; $what is one of the cw-comfort-what names.
cw-comfort-open = Teste de conforto. { $step } Escape sai, sem mudar nada.

cw-comfort-step-dits = Envie um ponto, dez vezes. Faça uma pausa entre eles.

cw-comfort-step-dahs = Envie um traço, dez vezes. Faça uma pausa entre eles.

cw-comfort-step-short = Faça dez pressões curtas. Faça uma pausa entre elas.

cw-comfort-step-long = Faça dez pressões longas, como traços. Faça uma pausa entre elas.

cw-comfort-row-dits = Passo 1 de 2: dez pontos

cw-comfort-row-dahs = Passo 2 de 2: dez traços

cw-comfort-row-short = Passo 1 de 2: dez pressões curtas

cw-comfort-row-long = Passo 2 de 2: dez pressões longas

cw-comfort-row-count = Pressões até agora: { $count }

cw-comfort-row-next = Enter: passar já ao passo seguinte

cw-comfort-row-finish = Enter: terminar e ler os resultados

cw-comfort-row-leave = Enter: sair, sem mudar nada

# Said once a step, at five presses.
cw-comfort-count =
    { $count ->
        [one] { $count } pressão.
       *[other] { $count } pressões.
    }

cw-comfort-keying-failed = A manipulação não começou. Sem teste de conforto.

cw-comfort-keying-off = Manipulação desligada. Teste de conforto fechado.

cw-comfort-left = Teste de conforto abandonado. Nada mudou.

cw-comfort-closed = Teste de conforto fechado.

cw-comfort-closed-nothing = Teste de conforto fechado. Nada mudou.

cw-comfort-done =
    { $count ->
        [0] Resultados prontos. Nenhuma mudança sugerida.
        [one] Resultados prontos. 1 sugestão.
       *[other] Resultados prontos. { $count } sugestões.
    }

cw-comfort-what-dits = Pontos

cw-comfort-what-dahs = Traços

cw-comfort-what-short = Pressões curtas

cw-comfort-what-long = Pressões longas

cw-comfort-too-few = { $what }: poucos para medir.

cw-comfort-uneven = { $what }: irregulares demais para ler.

cw-comfort-times = { $what }: { $typical } milissegundos típicos. O mais curto, { $shortest }.

cw-comfort-instant = { $what }: instantâneo. A chave envia a pressão e a soltura juntas.

cw-comfort-paddles-only = Funciona como pás, não como manipulador vertical.

cw-comfort-no-key = Nenhuma chave Morse configurada. Use primeiro Configurar uma chave Morse.

cw-comfort-one-each = { $what }: um elemento por pressão. Bom.

cw-comfort-overran = { $what }: { $n } de { $count } pressões enviaram 2 ou mais.

cw-comfort-dit-length = Duração do ponto: { $ms } milissegundos. Cerca de { $wpm } palavras por minuto.

cw-comfort-dah-ratio = Duração do traço: { $ratio } vezes a de um ponto.

cw-comfort-bounce = Repique: até { $ms } milissegundos.

cw-comfort-no-bounce = Repique: nenhum visto.

cw-comfort-none-suggested = Nenhuma mudança sugerida.

cw-comfort-offer-speed = Manipular a { $value } palavras por minuto. Agora { $now }. Enter define.

cw-comfort-offer-pause = Pausa de repetição em { $value } milissegundos. Agora { $now }. Enter define.

cw-comfort-offer-dah = Duração do traço em { $value } pontos. Agora { $now }. Enter define.

cw-comfort-offer-filter = Filtro de contato em { $value } milissegundos. Agora { $now }. Enter define.

# A change in words, inside the rows below.
cw-comfort-change-speed = velocidade de manipulação { $value } palavras por minuto

cw-comfort-change-pause = pausa de repetição { $value } milissegundos

cw-comfort-change-dah = duração do traço { $value } pontos

cw-comfort-change-filter = filtro de contato { $value } milissegundos

cw-comfort-row-set = Definido: { $change }.

cw-comfort-already-set = Já definido: { $change }.

cw-comfort-row-all =
    { $count ->
        [one] Aplicar tudo: 1 mudança. { $changes }. Enter define.
       *[other] Aplicar tudo: { $count } mudanças. { $changes }. Enter define.
    }

cw-comfort-row-all-done = Aplicar tudo: nada mais a definir

cw-comfort-row-close = Enter: fechar o teste de conforto

## "Press any key" in the key setup (beta 7). $key is a key's name in
## words: "Left Control", "Volume up", "F13".
cw-setup-any-row-dit = Enter: pressionar uma tecla para o ponto

cw-setup-any-row-dah = Enter: pressionar uma tecla para o traço

cw-setup-any-row-listening = Escutando uma tecla. Escape para

cw-setup-any-row-uses-dit = Enter usa { $key } como ponto

cw-setup-any-row-uses-dah = Enter usa { $key } como traço

# $warning is one of the cw-setup-any-warn messages, kept on the row.
cw-setup-any-row-uses-dit-warn = Enter usa { $key } como ponto. { $warning }

cw-setup-any-row-uses-dah-warn = Enter usa { $key } como traço. { $warning }

cw-setup-any-press-dit = Pressione a tecla para o ponto. Escape para.

cw-setup-any-press-dah = Pressione a tecla para o traço. Escape para.

cw-setup-any-heard = Ouvida { $key }. Enter a usa.

# $warning is one of the cw-setup-any-warn messages.
cw-setup-any-heard-warn = Ouvida { $key }. { $warning } Enter a usa.

cw-setup-any-warn-volume = Ela também muda o volume.

cw-setup-any-warn-media = Ela também controla o que está tocando.

cw-setup-any-warn-print-screen = Ela também pode capturar a tela.

cw-setup-any-warn-control = Ela também faz calar um leitor de tela.

cw-setup-any-confirm = Ouvida { $key }, que as listas também usam. Pressione-a de novo para usá-la, ou outra tecla.

cw-setup-any-refused = { $key } não pode ser uma chave Morse. Pressione outra, ou Escape.

cw-setup-any-unknown = Essa tecla não tem nome, então não pode manipular. Pressione outra, ou Escape.

cw-setup-any-stopped = Escuta encerrada. Nenhuma tecla escolhida.

# After a Morse key is saved in the setup.
cw-setup-comfort-hint = Experimente em seguida o teste de conforto da chave Morse. Ele ajusta a manipulação à sua mão, em Ferramentas, Código Morse.

# Tap keying (beta 8): keys that send press and release together.
cw-tap-dropped =
    { $count ->
        [one] Fila de toques cheia. 1 perdido.
       *[other] Fila de toques cheia. { $count } perdidos.
    }
cw-tap-hold-suits = Manter pode servir melhor a esta tecla.
cw-tap-terminal-only = Aqui só as teclas de toque manipulam: este terminal não envia a soltura das teclas. Use os botões do mouse ou uma chave MIDI para as outras.
cw-setup-any-warn-arrows = Manipulando, ela não move mais. Listas e texto ficam parados. { $key } desliga a manipulação.
cw-setup-any-warn-pages = Manipulando, ela não vira páginas. Os botões de zoom da árvore continuam ampliando. { $key } desliga a manipulação.
cw-setup-tap-ask = Manipulação por toques. Esta tecla envia a pressão e a soltura juntas, como muitos passadores de página? As próximas linhas respondem.
cw-setup-tap-row-check = Verifique para mim
cw-setup-tap-row-checking = Verificando: uma pressão de cada vez
cw-setup-tap-row-yes = Sim, usar manipulação por toques: Enter salva
cw-setup-tap-row-no = Não: Enter salva como teclas mantidas
cw-setup-tap-check-press = Pressione a tecla { $count } vezes. Uma pressão de cada vez.
cw-setup-tap-found-instant = Instantânea. Toques ativados.
cw-setup-tap-found-holds = Mede a duração. Fica mantida.
cw-setup-tap-straight-refused = Recusado: o vertical não usa toques.
cw-setup-saved-tap-keys = Salvo: teclas de toque. Ponto { $dit }, traço { $dah }.
cw-comfort-offer-tap-dit = Ligar toques nesta tecla. A do ponto; Enter define.
cw-comfort-offer-tap-dah = Ligar toques nesta tecla. A do traço; Enter define.
cw-comfort-change-tap-dit = manipulação por toques na tecla do ponto
cw-comfort-change-tap-dah = manipulação por toques na tecla do traço
