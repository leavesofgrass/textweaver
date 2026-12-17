### Book catalogs (OPDS) and reading position sync (KOSync), beta 7.

## The settings section, and the Tools submenu.
section-catalogs = Catálogos

menu-catalogs = Catálogos

## Until each command is built, and in a version without catalogs.
catalogs-not-ready = Os catálogos de livros ainda não estão prontos; virão numa versão posterior.

position-sync-not-ready = A sincronização de posição ainda não está pronta; virá numa versão posterior.

catalogs-not-in-build = Os catálogos de livros não estão nesta versão. Use um pacote de versão publicada.

position-sync-not-in-build = A sincronização de posição não está nesta versão. Use um pacote de versão publicada.

## Why a request failed: the fixed sentences $reason is chosen from.
catalog-reason-no-network = Sem conexão de rede.

catalog-reason-timeout = Sem resposta a tempo.

catalog-reason-name-not-found = O nome do seu host não foi encontrado.

catalog-reason-refused = A conexão foi recusada.

catalog-reason-closed = A conexão fechou cedo demais.

catalog-reason-server-fault = O servidor informou uma falha própria.

catalog-reason-not-there = A página não existe.

catalog-reason-redirects = Redirecionamentos demais.

catalog-reason-unreadable = Não foi possível ler a sua resposta.

catalog-reason-too-large = A sua resposta passou do limite de tamanho.

catalog-reason-stalled = A transferência travou.

catalog-reason-not-saved = Não foi possível salvar o arquivo neste computador.

catalog-reason-certificate-expired = O certificado expirou.

catalog-reason-certificate-unknown = O certificado é de um emissor desconhecido.

catalog-reason-certificate-host = O certificado nomeia outro host.

catalog-reason-other = A solicitação falhou por outro motivo.

## The servers list: empty, it says what it is and what to do next, in
## two lines.
catalog-no-server = Nenhum servidor salvo. Adicione um em Ferramentas, Catálogos.

catalog-servers-empty-hint = Adicione aqui um servidor ou um catálogo conhecido.

catalog-signed-in = Login feito como { $user }.

catalog-server-unknown = Nenhum servidor salvo chamado { $server }. Confira a lista em Ferramentas, Catálogos.

catalog-switched = Mudou para { $server }.

## The server form, its file, and forgetting.
catalog-saved = { $server } salvo.

catalog-save-untested = Salvar { $server } sem um teste que funcione? y ou n

catalog-test-passed = { $server } responde: { $title }.

catalog-name-taken = { $server } já está salvo. Escolha outro nome.

catalog-address-bad = Não é um endereço web. Digite um que comece com https.

catalog-address-missing = Nenhum endereço digitado. Digite um endereço de catálogo, um de sincronização, ou ambos.

catalog-secret-address-kept = Endereço mantido em segredo, para { $server }. Está no armazenamento de credenciais.

catalog-keep-password-ask = Manter a senha salva? y ou n. O endereço do catálogo de { $server } agora está em { $host }; Não esquece a senha.

position-sync-keep-password-ask = Usar a senha salva para a sincronização? y ou n. O endereço de sincronização de { $server } agora está em { $host }; Não esquece a senha salva da sincronização.

position-sync-keep-catalog-ask = Usar a senha salva para a sincronização? y ou n. O endereço de sincronização de { $server } agora está em { $host }; Sim envia a ele uma chave feita com a senha do catálogo.

position-sync-keep-moved-catalog-ask = Usar a senha salva para a sincronização? y ou n. O endereço de sincronização de { $server } mudou para { $host }; Sim envia a ele uma chave feita com a senha do catálogo. Não a retém e não apaga nada.

catalog-keep-moved-ask = Manter a senha salva? y ou n. O endereço do catálogo de { $server } mudou para { $host }; Não retém a senha e não apaga nada.

position-sync-keep-moved-ask = Usar a senha salva para a sincronização? y ou n. O endereço de sincronização de { $server } mudou para { $host }; Não a retém e não apaga nada.

catalog-keep-held = Retido: nada vai para { $host } por { $server }. Edite o servidor, ou esqueça a sua senha salva, para continuar.

position-sync-own-password = A sincronização pede a sua própria senha: a do catálogo fica com o catálogo de { $server }.

position-sync-same-login-ask = Enviar a senha do catálogo também à sincronização? y ou n. A sincronização de posição em { $host } recebe uma chave feita com ela.

catalog-secret-unreadable = Não salvo: o endereço mantido de { $server } não pôde ser lido do armazenamento de credenciais. Desbloqueie-o, ou digite o endereço de novo.

catalog-store-unanswered = Parado: o armazenamento de credenciais não respondeu para { $server }. Nada foi enviado; desbloqueie-o e tente de novo.

position-sync-refused-catalog-kept = A sincronização recusou a senha: { $server }. O catálogo a aceitou e a mantém. A sincronização agora pede a sua própria.

catalog-saved-without-password = { $server } salvo sem a sua senha: o servidor a recusou.

catalog-plain-http-ask = Entrar sem criptografia? y ou n. A senha de { $server } atravessa a rede como texto simples.

catalog-plain-http-key-ask = Enviar a chave sem criptografia? y ou n. A chave no endereço de { $server } atravessa a rede como texto simples.

position-sync-plain-http-ask = Entrar na sincronização sem criptografia? y ou n. A chave enviada pode revelar a senha.

catalog-private-link-ask = Seguir um link para a sua própria rede? y ou n. { $host } é um endereço privado.

catalog-forget-ask = Esquecer { $server }? y ou n. Os seus livros ficam onde estão.

catalog-forgotten = { $server } esquecido. Os seus livros ficam em { $folder }.

catalog-password-forgotten = Senha salva de { $server } esquecida.

catalog-password-not-saved = Nenhuma senha salva para { $server }.

catalog-signed-out = Saiu de { $server }.

catalog-signed-out-saved-unused = Saiu de { $server }. A sua senha salva não é usada de novo até o textweaver fechar ou você digitá-la outra vez.

catalog-password-not-removed = Não removida: o armazenamento de credenciais manteve uma senha de { $server }. Desbloqueie o armazenamento e use Esquecer uma senha salva.

catalog-forgotten-secret-kept = Nem tudo foi removido: o armazenamento de credenciais manteve um segredo de { $server }. Remova-o com o gerenciador de credenciais do sistema.

catalog-add-not-cleared = Não adicionado: um segredo antigo com o nome { $server } não pôde ser removido. Desbloqueie o armazenamento de credenciais e salve de novo.

catalog-secret-session-only = Mantido só até o textweaver fechar: o armazenamento de credenciais recusou um segredo de { $server }. Edite o servidor e salve de novo para mantê-lo.

prompt-catalog-password = Senha de { $server }, Enter cancela

prompt-catalog-sync-password = Senha da sincronização, { $server }, Enter cancela

catalog-password-empty = Nenhuma senha digitada, então nenhuma é enviada. Se o servidor quiser uma, qualquer palavra pode servir.

catalog-password-no-store = Sem armazenamento de credenciais aqui: a senha de { $server } é mantida só até o textweaver fechar.

catalog-exported = Arquivo de servidor salvo: { $file }. Contém { $server } sem a sua senha.

catalog-exported-without-key = Endereço deixado fora do arquivo: contém uma chave. Digite-o de novo depois de adicionar o arquivo.

catalog-imported = { $server } adicionado a partir do arquivo. Digite a sua senha para entrar.

catalog-import-bad = Não é um arquivo de servidor: { $file }. Escolha um arquivo feito com Salvar um servidor como arquivo.

catalog-import-secret-refused = Deixado de fora, pois um arquivo nunca guarda segredos: { $keys }.

catalog-import-left-out = Deixado fora do arquivo: { $keys }.

catalog-export-failed = Arquivo de servidor não salvo. Confira a pasta e tente de novo.

catalog-not-signed-in = Sem login em { $server }: nenhuma senha é mantida para esta sessão.

catalog-server-row = { $server }, { $host }

prompt-catalog-server = Servidor de catálogo

prompt-catalog-password-any = Senha do servidor de catálogo, Enter cancela

prompt-save-catalog-server-file = Salvar o servidor como arquivo

prompt-open-catalog-server-file = Arquivo de servidor de catálogo a adicionar

chooser-catalog-server-files = Arquivos de servidor de catálogo

## Choosing a saved server for a command.
catalog-pick-edit = Editar qual servidor?

catalog-pick-forget = Esquecer qual servidor?

catalog-pick-export = Salvar qual servidor como arquivo?

catalog-pick-forget-password = Esquecer a senha de qual servidor?

catalog-pick-sign-out = Sair de qual servidor?

## The starter list: known catalogs. Each help row says what to type;
## nothing is saved or contacted until its form is saved.
catalog-known-title = Catálogos conhecidos

catalog-known-gutenberg = Project Gutenberg: clássicos gratuitos, sem conta. O seu catálogo XML mais antigo termina em 2027.

catalog-known-standard-ebooks = Standard Ebooks: clássicos gratuitos. Os mecenas entram com o seu e-mail e qualquer palavra como senha.

catalog-known-calibre = Servidor de conteúdo do Calibre: digite o seu host; porta 8080, caminho /opds.

catalog-known-calibre-web = Calibre-Web: digite o seu host; porta 8083, caminho /opds.

catalog-known-kavita = Kavita: digite o seu host e a sua chave OPDS, das configurações de usuário dele.

catalog-known-komga = Komga: digite o seu host; porta 25600, caminho /opds/v1.2/catalog.

catalog-known-files = Arquivos de livros num servidor web: digite o seu endereço.

catalog-known-fill = Ponha o host no lugar de HOST. Ele está no endereço do catálogo.

## The server form: its introduction, fields and choices. Each field is
## said as its label, then its value.
catalog-form-intro-new = Adicionar um servidor. Tab passa de um campo a outro, Enter testa e salva, Escape cancela.

catalog-form-intro-known = Adicionar { $server }. Tab passa de um campo a outro, Enter testa e salva, Escape cancela.

catalog-form-intro-file = Servidor de { $file }. Confira-o; Enter testa e salva, Escape cancela.

catalog-form-intro-edit = Editar { $server }. Tab passa de um campo a outro, Enter testa e salva, Escape cancela.

catalog-form-cancelled = Cancelado. Nenhum servidor foi salvo.

catalog-form-cancelled-edit = Cancelado. { $server } não mudou.

catalog-form-name = Nome

catalog-form-catalog = Endereço do catálogo

catalog-form-user = Nome de usuário

catalog-form-password = Senha

catalog-form-remember = Lembrar a senha

catalog-form-check-new = Procurar livros novos em silêncio

catalog-form-sync = Endereço da sincronização de posição

catalog-form-same-login = A sincronização usa o mesmo login

catalog-form-sync-user = Nome de usuário da sincronização

catalog-form-sync-password = Senha da sincronização

catalog-form-more = Mais configurações

catalog-form-ca-file = Arquivo de certificado

catalog-form-folder = Pasta de downloads

catalog-form-gap = Espera entre solicitações, em milissegundos

catalog-form-prefer-json = Preferir o formato de catálogo mais novo

catalog-form-search-all = Incluir em Pesquisar em todos os catálogos

catalog-form-sync-match = Casar os livros para a sincronização por

catalog-form-sync-direction = Direção da sincronização

catalog-form-send-titles = Enviar os títulos dos livros à sincronização

catalog-form-sync-basic = Enviar a senha da sincronização como Basic

catalog-form-plain-http = Entrar sem criptografia, catálogo

catalog-form-sync-plain-http = Entrar sem criptografia, sincronização

catalog-form-home = Na sua própria rede, catálogo

catalog-form-sync-home = Na sua própria rede, sincronização

catalog-form-digest = Login Digest lembrado, catálogo

catalog-form-sync-digest = Login Digest lembrado, sincronização

catalog-form-on = ligado

catalog-form-off = desligado

catalog-form-match-content = conteúdo

catalog-form-match-file-name = nome do arquivo

catalog-form-direction-both = nos dois sentidos

catalog-form-direction-receive = só receber

catalog-form-direction-send = só enviar

catalog-form-password-saved = salva; deixada vazia, é mantida

catalog-form-address-kept = mantido em segredo; deixado vazio, é mantido

catalog-form-name-needed = Nome necessário. Digite um nome para o servidor.

catalog-form-name-long = Nome longo demais. Use no máximo 120 caracteres.

catalog-form-address-key = { $host }, contém uma chave

catalog-form-consents-off = Desligado para o novo endereço: { $what }. Edite o servidor para ligar de novo.

catalog-address-too-long = Endereço longo demais. Use no máximo 1024 caracteres.

catalog-form-user-bad = Nome de usuário inutilizável: tem um caractere de controle.

catalog-form-password-bad = Senha inutilizável: no máximo 1024 caracteres, e sem caracteres de controle.

catalog-form-sync-user-bad = Nome de usuário da sincronização inutilizável: sem dois-pontos e sem caracteres ocultos.

catalog-form-ca-file-missing = Arquivo de certificado não encontrado. Digite o caminho de um arquivo PEM, ou deixe vazio.

catalog-form-folder-bad = Pasta de downloads inutilizável. Digite um caminho completo a partir de uma unidade ou de um compartilhamento, ou deixe vazio.

catalog-form-folder-root = A pasta de downloads é uma unidade inteira. Digite uma pasta dentro dela, ou deixe vazio.

catalog-form-folder-bad-name = Nome da pasta de downloads inutilizável. O Windows não pode manter uma parte dele, ou ele é longo demais.

catalog-form-gap-bad = Espera inutilizável. Digite de 0 a 60000 milissegundos.

catalog-address-doubled = Dois esquemas no endereço. Digite https:// uma vez só, depois o host.

catalog-address-placeholder = Host ainda não digitado. Digite o host do servidor no lugar de HOST, e a sua chave no lugar de KEY.

catalog-address-key-unsafe = Chave fora do fim do endereço. Use em vez disso o nome de usuário e a senha do servidor, ou um endereço com a chave no fim.

## Testing the server as the form is saved.
catalog-testing = Testando { $server }. Escape para.

catalog-home-ask = Este servidor está na sua própria rede? y ou n. { $host } é um endereço privado.

catalog-try-http-ask = Tentar { $host } sem criptografia? y ou n. Ele não deu resposta criptografada.

catalog-test-not-catalog = Não é um catálogo: { $server } enviou outra coisa. Confira o endereço.

catalog-test-password-needed = { $server } precisa de senha. Digite o nome de usuário e a senha.

catalog-test-weaker-sign-in = Login mais fraco recusado: { $server } usava Digest antes e agora pede Basic. Se o servidor mudou, desligue Login Digest lembrado em Mais configurações.

catalog-test-private-link = Endereço privado recusado: { $host } está na sua própria rede.

catalog-test-refused = Teste parado pelo textweaver: { $server } respondeu de um jeito que ele não segue. Confira o endereço.

## Connecting.
catalog-loading = Carregando { $server }.

catalog-offline = Sem rede. Nada foi buscado.

catalog-stopped = Parado.

catalog-sign-in-refused = Login recusado por { $server }. Confira o nome de usuário e a senha com Editar um servidor.

catalog-unreachable = Sem resposta de { $server }: { $reason } Confira o endereço, ou tente mais tarde.

catalog-not-a-catalog = Não é um catálogo: { $server } enviou uma página web. Confira o endereço com Editar um servidor.

catalog-not-a-catalog-other = Nem catálogo nem página web: { $server } enviou { $kind }. Confira o endereço com Editar um servidor.

catalog-certificate-bad = Certificado de { $server } não confiável: { $reason } Defina o seu arquivo de certificado com Editar um servidor.

catalog-wait-asked = { $server } pediu para esperar. Nova tentativa em { $seconds } segundos.

catalog-redirect-refused = Redirecionamento recusado: { $server } levou a um endereço sem criptografia. Confira o endereço com Editar um servidor.

catalog-library-sign-in = Login de biblioteca ainda não suportado: { $server } usa um que o textweaver não tem. Use a sua própria página web ou aplicativo.

catalog-digest-unsupported = Forma de login não suportada: { $server } pede um tipo de Digest que o textweaver não tem. Confira as configurações de login do servidor.

catalog-other-host-sign-in = Livro em outro servidor: ele pede o seu próprio login. Use Abrir a página web para chegar lá.

## Browsing and search.
catalog-level-entered =
    { $title }, { $count ->
        [one] 1 entrada
       *[other] { $count } entradas
    }.

catalog-level-empty = Vazio: { $title } não lista nada.

catalog-more-loading = Carregando mais de { $title }.

catalog-search-results =
    { $count ->
        [one] 1 livro encontrado
       *[other] { $count } livros encontrados
    } para { $words }.

catalog-search-none = Nenhum livro encontrado para { $words }. Tente menos palavras.

catalog-search-all-none = Nenhum catálogo encontrou livros para { $words }.

catalog-search-not-offered = Sem pesquisa em { $server }. Navegue pelos seus níveis.

catalog-search-all-skipped = { $server } ignorado: { $reason } Os outros catálogos estão listados.

catalog-no-web-page = Sem página web para esta entrada. O seu catálogo também não tem nenhuma.

catalog-no-reload = Nada a recarregar. Abra antes um catálogo.

prompt-catalog-search = Pesquisar em { $server }, Enter cancela

prompt-catalog-search-all = Pesquisar em todos os catálogos, Enter cancela

## A book's actions: protected, borrowed and sold titles, and formats.
catalog-book-protected = Protegido: { $title } não pode ser lido aqui. Use Abrir a página web para pegá-lo emprestado ou comprá-lo.

catalog-book-borrow = Empréstimo só na web: { $title }. Use Abrir a página web.

catalog-book-buy = À venda só na web: { $title }. Use Abrir a página web.

catalog-unreadable-format-ask = Salvar o arquivo { $format } mesmo assim? y ou n. O textweaver não consegue abri-lo.

catalog-comic-pages = Quadrinhos por páginas: o textweaver não os lê. Escolha outro formato, ou use Abrir a página web.

## Downloads.
catalog-download-started = Baixando { $title }.

catalog-download-progress = { $percent } por cento, { $title }.

catalog-download-done = { $title } baixado para { $folder }.

catalog-download-failed = Download falhou para { $title }: { $reason } Tente de novo em Downloads.

catalog-download-too-large = Grande demais para baixar: { $title }. Tem { $size } megabytes; aumente o maior download nas configurações de Catálogos.

catalog-download-large-ask = Baixar { $size } megabytes? y ou n. { $title } tem mais de 500 megabytes.

catalog-plain-download-ask = Link sem criptografia: { $title }? y ou n. De { $host }; nenhum login é enviado.

catalog-download-not-a-book = Não é um livro: { $title } veio como { $kind }. Nada foi salvo.

catalog-download-mismatch-ask = Manter { $title } mesmo assim? y ou n. Não é o arquivo { $format } que dizia ser.

catalog-download-queued = Esperando em Downloads: { $title }.

catalog-downloads-empty = Nenhum download ainda. Escolha um livro, depois Baixar e ler.

catalog-downloads-waiting =
    { $count ->
        [one] 1 download espera
       *[other] { $count } downloads esperam
    } desde a última vez. Inicie-os em Downloads.

catalog-download-cancel-ask = Cancelar o download de { $title }? y ou n

catalog-download-running-ask = Parar de baixar { $title } e fechar? y ou n. Os downloads em espera ficam para a próxima vez.

catalog-download-newer = Cópia mais nova de { $title } em { $server }.

catalog-download-exists = Já baixado: { $title }. Abrindo.

## Checking quietly for new books.
catalog-check-ask =
    Contatar { $server } por conta própria? y ou n. O textweaver então procura lá livros novos sem nenhum toque, no máximo uma solicitação a cada { $hours ->
        [one] hora
       *[other] { $hours } horas
    }.

catalog-check-first = Primeira verificação de { $server } feita. Ela só toma nota; as próximas avisam dos livros novos.

catalog-new-books =
    { $count ->
        [one] 1 livro novo
       *[other] { $count } livros novos
    } em { $server }.

catalog-new-books-none = Nenhum livro novo em { $server }.

catalog-newer-copies =
    { $count ->
        [one] 1 cópia mais nova
       *[other] { $count } cópias mais novas
    } em { $server }. Baixe-as a partir da sua linha.

catalog-shelves-changed =
    { $count ->
        [one] 1 estante mudou
       *[other] { $count } estantes mudaram
    } em { $server }.

catalog-check-needs-password = Verificação silenciosa ignorada para { $server }: nenhuma senha salva em uso. Entre à mão, ou salve uma com Editar um servidor.

catalog-check-asks-each-time = Verificação silenciosa ignorada para { $server }: ele pede a senha a cada vez.

catalog-check-stopped = Verificações silenciosas paradas para { $server }: a sua senha foi recusada. Entre à mão para retomá-las.

catalog-check-unavailable = Sem verificação silenciosa para { $server }: ele é só para uso de pessoas. Navegue por ele com Catálogos.

catalog-check-unreachable = { $server } não pode ser alcançado. A verificação silenciosa tenta de novo mais tarde.

catalog-check-skipped = Verificação silenciosa ignorada para { $server }. Abra-o em Catálogos para ver por quê.

catalog-check-declined = Verificação silenciosa desligada para { $server }.

catalog-check-now-started =
    { $count ->
        [one] Verificando 1 catálogo em busca de livros novos.
       *[other] Verificando { $count } catálogos em busca de livros novos.
    }

catalog-check-now-done =
    { $count ->
        [one] 1 catálogo verificado.
       *[other] { $count } catálogos verificados.
    }

catalog-check-now-none = Nenhum catálogo pôde ser verificado agora.

catalog-check-now-skipped =
    { $count ->
        [one] 1 ignorado
       *[other] { $count } ignorados
    }: { $reason ->
        [each-time] pede a senha a cada vez
        [password] nenhuma senha salva em uso
        [people] só para uso de pessoas
        [address] o seu endereço mudou
        [stopped] a sua senha foi recusada
        [plain] login HTTP sem criptografia não permitido
       *[other] não está pronto agora
    }.

name-catalog-new-since =
    Novo desde a minha última visita, { $count ->
        [one] 1 livro
       *[other] { $count } livros
    }

name-catalog-new-since-title = Novo desde a minha última visita

name-catalog-row-new-books =
    { $count ->
        [one] 1 livro novo
       *[other] { $count } livros novos
    }

## Position sync.
position-sync-signed-in = Login feito na sincronização de { $server }.

position-sync-sent = Posição enviada a { $server }.

position-sync-up-to-date = Posição em dia com { $server }.

position-sync-ahead-ask = Ir ao capítulo { $chapter }, como em { $device }? y ou n

position-sync-behind-ask = Voltar ao capítulo { $chapter } de { $device }? y ou n

position-sync-moved = No capítulo { $chapter }, como em { $device }.

position-sync-not-found = Posição de { $device } não encontrada aqui. Você ficou onde estava.

position-sync-offer-dropped = Uma posição de { $device } foi oferecida. Sincronizar a minha posição agora a mostra.

position-sync-none = Ainda não há posição em { $server } para este livro.

position-sync-off = A sincronização de posição está desligada para este livro. Ligue-a com Sincronização de posição deste livro.

position-sync-no-server = Sem servidor de sincronização para este livro. Escolha um com Sincronização de posição deste livro.

position-sync-record-untrusted = Sem sincronização: o registro de download deste livro não é confiável ou não pode ser lido. Escolha Como os outros livros em Sincronização de posição deste livro para sincronizá-lo.

position-sync-failed = Posição não enviada a { $server }: { $reason } Ela é enviada de novo mais tarde.

position-sync-unreachable = A sincronização de { $server } não pode ser alcançada. Posição mantida aqui; é enviada mais tarde.

position-sync-refused = Login de sincronização recusado por { $server }. Confira o nome de usuário da sincronização com Editar um servidor.

position-sync-no-fingerprint = Nenhuma posição enviada: este livro não pôde ser lido para a sua impressão digital. Tente casar por nome de arquivo em Editar um servidor.

position-sync-pending =
    { $count ->
        [one] 1 posição espera
       *[other] { $count } posições esperam
    } para ser enviada.

position-sync-book-set = { $title } sincroniza com { $server }.

position-sync-book-none = { $title } não sincroniza com nenhum servidor.

position-sync-book-sample = Sem sincronização para uma amostra. Baixe o livro inteiro para sincronizá-lo.

position-sync-book-not-kept = Escolha não mantida: o registro de download de { $title } não pôde ser gravado.

position-sync-not-matched = Livro não está em { $server } pelo seu conteúdo. Tente casar por nome de arquivo em Editar um servidor.

position-sync-receive-only = O envio está desligado para { $server }: ele só recebe.

position-sync-ahead-page-ask = Ir à página { $page }, como em { $device }? y ou n

position-sync-behind-page-ask = Voltar à página { $page } de { $device }? y ou n

position-sync-moved-page = Na página { $page }, como em { $device }.

position-sync-ahead-percent-ask = Ir a { $percent } por cento, como em { $device }? y ou n

position-sync-behind-percent-ask = Voltar a { $percent } por cento de { $device }? y ou n

position-sync-moved-percent = Em { $percent } por cento, como em { $device }.

position-sync-rejected = Posição recusada por { $server }: { $reason } Confira o endereço de sincronização com Editar um servidor.

position-sync-no-address = Sem endereço de sincronização para { $server }. Adicione um com Editar um servidor.

position-sync-secret-unreadable = Endereço de sincronização de { $server } não lido: o armazenamento de credenciais não o devolveu. Desbloqueie-o e tente de novo.

position-sync-address-bad = Endereço de sincronização de { $server } inutilizável. Corrija-o com Editar um servidor.

position-sync-changed-not-moved = Configurações de sincronização mudadas. Nada se moveu.

position-sync-changed-not-saved = Configurações de sincronização mudadas. Nada foi salvo.

position-sync-user-bad = Nome de usuário da sincronização não enviável: { $server }. Remova qualquer dois-pontos ou caractere oculto com Editar um servidor.

name-position-sync-row-off = Sem sincronização para este livro

name-position-sync-row-default = Como os outros livros

name-position-sync-other-device = outro dispositivo

## The command line: tw catalog and tw position.
catalog-download-none-chosen = Nenhum livro escolhido para baixar.

catalog-download-no-such-format = Nenhum arquivo { $format } oferecido para { $title }.

catalog-download-people-only = Não baixado: { $server } é só para uso de pessoas. Escolha cada livro você mesmo.

catalog-download-copy-failed = Livro não copiado para lá. O download fica na sua própria pasta.

position-sync-send-only = O recebimento está desligado para { $server }: ele só envia.

position-sync-pull-stays = Posição daqui mantida.

position-sync-pull-would-go = A busca iria para lá.

position-sync-pull-would-stay = A busca manteria a posição daqui.

position-sync-push-further = Não enviado: { $server } tem uma posição mais adiante.

position-sync-push-no-fetch = Sem busca: a sincronização está em só enviar.

position-sync-push-unweighed = Não enviado: a posição em { $server } vinda de { $device } não é encontrada neste livro.

position-sync-check-failed = Verificação da sincronização falhou: { $server } não respondeu como devia.

position-sync-status-chapter = { $server } tem o capítulo { $chapter }. De { $device }.

position-sync-status-page = { $server } tem a página { $page }. De { $device }.

position-sync-status-percent = { $server } tem { $percent } por cento. De { $device }.
