### Menus, the command palette, and interface announcements.

## Menus, the command palette, interface announcements, colors, and settings

## Menu titles; the top menus mark their access key with &.

menu-file = &Arquivo
menu-edit = &Editar
menu-view = E&xibir
menu-reading = &Leitura
menu-speech = &Fala
menu-tools = Ferramen&tas
menu-help = Aj&uda
menu-recent = Documentos recentes
menu-export-as = E&xportar como
menu-preview = Visualização
menu-settings = Configurações
menu-find = Localizar
menu-format = Formatar
menu-insert = Inserir
menu-proofing = Revisão
menu-citations = Citações
menu-text-size = Tamanho do texto
menu-reading-aids = Recursos de leitura
menu-rsvp = RSVP
menu-say = Dizer
menu-move-by = Mover por
menu-headings = Títulos
menu-go-to = Ir para
menu-cursor = Cursor e seleção
menu-bookmarks = Marcadores e notas
menu-highlights = Realces
menu-tables = Tabelas
menu-speech-cursor = Cursor de fala

## Menus, the palette, and interface announcements.

menu-bar = Menus
menu-title = Menu { $name }
menu-submenu = { $name }, submenu
menu-checked = { $name }, marcado
menu-not-checked = { $name }, desmarcado
menu-value = { $name }: { $value }
menu-with-keys = { $item }, { $keys }
menu-recent-document = { $name }, { $pct } por cento
menu-recent-none = Nenhum documento recente
menu-not-available = { $name } não está disponível nesta versão.
menu-no-access-key = Nenhum item com a tecla { $letter }.
menu-closed = Menus fechados.
menu-context = Menu de contexto
menu-context-closed = Menu de contexto fechado.
menu-press-a-key = Pressione uma tecla para ouvir o que ela faz.
menu-key-described = { $name }: { $help }. Teclas: { $keys }. Nos menus: { $path }.
menu-key-described-no-menu = { $name }: { $help }. Teclas: { $keys }.
menu-keys = { $item }. Enter ou Direita abre um menu ou executa um comando, uma letra vai ao seu item, Esquerda ou Backspace volta, Esc fecha.

## Beta 7: the switch for the Morse code learning tools, and what a
## learning command says while they are off.

cw-learning-on = Ferramentas Morse ligadas. Estão em Ferramentas, Código Morse.
cw-learning-off = Ferramentas Morse desligadas.
cw-learning-hidden = Ferramentas Morse desligadas. Ligue-as em Ferramentas, Código Morse.
# $described is a menu-key-described or menu-key-described-no-menu sentence.
cw-learning-described = { $described } Desligadas: ferramentas Morse.

## Beta 8: the one switch for every Morse code feature, and what a Morse
## command says while the features are off.

cw-features-hidden = Funções de código Morse desligadas. Ligue Funções de código Morse em Configurações, Voz e fala.
# $described is a menu-key-described or menu-key-described-no-menu sentence.
cw-features-described = { $described } Desligadas: funções de código Morse.
cw-features-turned-on = Funções de código Morse ligadas. As suas configurações mostram uso de código Morse. Desligue-as em Configurações, Voz e fala.
cw-features-engine-moved = A fala passou do CW para o motor padrão.
edit-line-continues = a linha continua
announce-level-changed = Avisos da interface: { $level }.
announce-level-off = desativados
announce-level-minimal = mínimos
announce-level-normal = normais
announce-level-full = completos
palette-item = { $name }, { $keys }
palette-item-no-keys = { $name }
palette-item-recent = { $name }, { $keys }, recente
palette-item-recent-no-keys = { $name }, recente
palette-list-title = Comandos que correspondem a { $query }
palette-list-title-all = Comandos
palette-list-intro =
    { $title }, { $n ->
        [one] 1 comando
       *[other] { $n } comandos
    }. Enter executa um, F1 o explica.
color-name-theme = cor do tema
color-name-blue = azul
color-name-orange = laranja
color-name-navy = azul-escuro
color-name-skyblue = azul-celeste
color-name-teal = azul-petróleo
color-name-gold = dourado
color-name-yellow = amarelo
color-name-green = verde
color-name-cyan = ciano
color-name-purple = roxo
color-name-pink = rosa
color-name-brown = marrom
color-name-gray = cinza
color-name-black = preto
color-name-white = branco
section-colors = Cores
colors-contrast-good = bom
colors-contrast-fair = razoável
colors-contrast-low = baixo
colors-item = { $label }: { $value }, contraste { $ratio } para 1, { $verdict }
colors-contrast = Contraste { $ratio } para 1, { $verdict }.
colors-contrast-warning = Abaixo de 3 para 1 fica difícil de ver; escolha uma cor mais clara ou mais escura.
colors-palette-label = Nome de realce { $name }
colors-palette-value = { $color }, { $shape }, contraste { $text } para 1 com o texto e { $page } para 1 com a página, { $verdict }
colors-palette-system = { $color }, { $shape }; as cores de alto contraste do sistema são desenhadas, e a forma ainda o marca
colors-palette-unknown = { $color }, { $shape }; uma cor que o textweaver não consegue medir
colors-intro = Cores, { $n } configurações. Esquerda e Direita escolhem uma cor com nome, Enter digita um nome ou um valor #rrggbb, Delete volta à cor do tema, F1 diz a ajuda.
settings-item-recent = { $item }, alterado recentemente
settings-reset = { $label } voltou ao padrão, { $value }.
settings-row-help = { $label }: { $value }. Padrão: { $default }. { $help }
number-group-separator = .
number-decimal-separator = ,
settingsio-import-question-names =
    { $n ->
        [one] Importar { $n } configuração alterada de { $name }: { $names }? y ou n
       *[other] Importar { $n } configurações alteradas de { $name }: { $names }? y ou n
    }
settingsio-and-more = { $names } e mais { $n }
