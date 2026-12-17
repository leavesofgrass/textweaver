### Book catalogs, beta 7: downloads, the Downloads list, and the record beside the books.

## The Downloads list: each row leads with its state in words.
name-catalog-download-row-waiting = Esperando. { $title }.

name-catalog-download-row-asking = Esperando a sua resposta. { $title }. Enter responde.

name-catalog-download-row-password = Esperando a sua senha. { $title }. Enter a digita.

name-catalog-download-row-stale = Servidor mudou. { $title }. Enter tenta de novo.

name-catalog-download-row-stale-final = Servidor mudou. { $title }. Escolha-o de novo no seu catálogo.

name-catalog-download-row-held = Não iniciado. { $title }. Enter o inicia.

name-catalog-download-row-starting = Iniciando. { $title }.

name-catalog-download-row-percent = { $percent } por cento. { $title }.

name-catalog-download-row-size = { $size } megabytes até agora. { $title }.

name-catalog-download-row-done = Pronto. { $title }. Enter o lê.

name-catalog-download-row-ready = Pronto. Enter para ler. { $title }.

name-catalog-download-row-choose-again = Escolher de novo. { $title }. O seu link não é mantido entre execuções.

name-catalog-download-row-saved = Salvo. { $title }. O textweaver não consegue abri-lo.

name-catalog-download-row-failed = Falhou. { $title }. { $reason } Enter tenta de novo.

name-catalog-download-row-stopped = Parado. { $title }. Enter tenta de novo.

name-catalog-download-clear = Limpar os downloads concluídos

## A sample's title, in rows and lines: never the book itself.
name-catalog-download-sample-title = Amostra: { $title }

## What came in place of a book.
name-catalog-kind-web-page = uma página web

name-catalog-kind-picture = uma imagem

name-catalog-kind-text = texto simples

## Downloading.
catalog-download-started-format = Baixando { $title } como { $format }.

catalog-download-ready = Pronto. Enter para ler. { $title }, em Downloads.

catalog-download-later-done = { $title } baixado. Está na fila de leitura.

catalog-download-exists-later = Já baixado: { $title }. Leia-o a partir da biblioteca.

catalog-download-already-queued = Já está em Downloads: { $title }.

catalog-download-stale = Servidor mudou: { $server }. Escolha o livro de novo no seu catálogo.

catalog-downloads-dropped = Downloads descartados: { $server } mudou. Escolha os livros de novo no seu catálogo.

catalog-download-no-folder = Não salvo: sem pasta de dados para livros aqui. Inicie o textweaver normalmente para baixar.

catalog-download-none = Nenhum arquivo para baixar: { $title }. Use Abrir a página web.

catalog-download-password-needed = Senha necessária: { $server } pede uma para baixar { $title }. Abra Downloads e pressione Enter nele.

catalog-download-waiting-answer = Esperando a sua resposta: { $title }. Abra Downloads e pressione Enter nele.

catalog-download-private-link-ask = Link para a sua própria rede: { $title }? y ou n. { $host } é um endereço privado.

catalog-download-link-not-kept = Escolha { $title } de novo no seu catálogo: o seu link completo não é mantido entre execuções.

catalog-record-set-aside = Registro de download ilegível: { $server }. Guardado como { $name }; um novo é iniciado.

catalog-downloads-set-aside = Lista de downloads salva ilegível. Guardada como { $name }; uma nova é iniciada.

catalog-downloads-choose-again =
    { $count ->
        [one] 1 download para escolher de novo. O seu link não foi mantido entre execuções.
       *[other] { $count } downloads para escolher de novo. Os seus links não foram mantidos entre execuções.
    }

catalog-downloads-cleared =
    { $count ->
        [one] 1 download concluído limpo.
       *[other] { $count } downloads concluídos limpos.
    }

catalog-downloads-nothing-to-clear = Nada concluído para limpar.

catalog-download-removed = Removido de Downloads: { $title }. Um arquivo já salvo permanece.

catalog-download-still-running = { $title } ainda está sendo baixado.

catalog-folder-not-full-path = Não mudado: a pasta de downloads deve ser um caminho completo a partir de uma unidade ou de um compartilhamento, ou vazia.

catalog-folder-root = Não mudado: escolha uma pasta dentro da unidade ou do compartilhamento, não a própria unidade.

catalog-folder-bad-name = Não mudado: a pasta de downloads tem um nome ou caractere que o Windows não pode manter, ou é longa demais.

catalog-download-folder-moved = Os downloads agora vão para { $folder }; a pasta antiga fica na biblioteca.
