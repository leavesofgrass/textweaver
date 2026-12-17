### Book catalogs, beta 7: browsing a catalog, its books and their details.

## The words of a book's row that are not the catalog's (R8).
name-catalog-row-protected = Protegido

name-catalog-row-borrow = Empréstimo

name-catalog-row-buy = Compra

name-catalog-row-subscribe = Assinatura

name-catalog-row-sample = Amostra

name-catalog-row-downloaded = Baixado

name-catalog-row-newer = Cópia mais nova

name-catalog-row-and-others = e outros

name-catalog-row-untitled = Sem título

name-catalog-row-count =
    { $count ->
        [one] 1 entrada
       *[other] { $count } entradas
    }

## The rows of a level and of the servers list besides the books.
name-catalog-more = Mais, página { $page }

name-catalog-sort-filter = Ordenar e filtrar

name-catalog-facet = { $group }: { $facet }

name-catalog-facet-chosen = { $group }: { $facet }, escolhido

name-catalog-sync-only = Só sincronização de posição

name-catalog-search-all-row = { $server }: { $row }

name-catalog-skipped-row = { $server } ignorado: { $reason }

name-catalog-stopped-row = { $server } parado: não consultado.

name-catalog-search-all-title = Pesquisar em todos os catálogos { $words }

name-catalog-sort-filter-title = Ordenar e filtrar, { $title }

## A book's actions.
name-catalog-download-read = Baixar e ler

name-catalog-download-later = Baixar para depois

name-catalog-other-formats = Outros formatos

name-catalog-details = Detalhes

name-catalog-web-page = Abrir a página web

name-catalog-download-sample = Baixar a amostra

name-catalog-download-newer = Baixar a cópia mais nova

name-catalog-format = { $format }

name-catalog-format-size = { $format }, { $size } megabytes

name-catalog-formats-title = Outros formatos, { $title }

name-catalog-details-title = Detalhes, { $title }

## A book's details, one fact a row, in the spec's order (D7, D8).
name-catalog-fact-title = Título: { $title }

name-catalog-fact-author = Autor: { $author }

name-catalog-fact-series = Série: { $series }

name-catalog-fact-series-number = Série: { $series }, número { $number }

name-catalog-fact-formats = Formatos: { $formats }

name-catalog-fact-formats-none = Formatos: nenhum listado

name-catalog-fact-language = Idioma: { $language }

name-catalog-fact-language-none = Idioma: não informado

name-catalog-fact-publisher = Editora: { $publisher }

name-catalog-fact-published = Publicado: { $date }

name-catalog-fact-price = Preço: { $value } { $currency }

name-catalog-fact-protection = Proteção: { $kind }

name-catalog-protection-none = Nenhuma informada.

name-catalog-protection-lcp = Readium LCP

name-catalog-protection-adobe = Adobe

name-catalog-protection-other = um tipo que o textweaver não consegue abrir

name-catalog-fact-accessibility = Acessibilidade, segundo a editora: { $facts }

name-catalog-accessibility-none = Acessibilidade: nenhuma informação disponível.

name-catalog-fact-a11y-summary = Resumo de acessibilidade: { $summary }

name-catalog-fact-conformance = Conformidade: { $list }

name-catalog-fact-certified = Certificado por { $name }

name-catalog-fact-summary = Resumo: { $summary }

name-catalog-fact-subjects = Assuntos: { $subjects }

name-catalog-fact-catalog = Catálogo: { $server }, { $host }

## The publisher's accessibility statements, worded as the W3C display
## guide words them; each pair says yes, then no.
name-catalog-a11y-appearance = o texto e o layout podem ser mudados

name-catalog-a11y-appearance-no = o texto e o layout não podem ser mudados

name-catalog-a11y-read-aloud = pode ser lido em voz alta ou em Braille

name-catalog-a11y-read-aloud-no = não totalmente legível em voz alta ou em Braille

name-catalog-a11y-audio = tem áudio pré-gravado

name-catalog-a11y-audio-no = sem áudio pré-gravado

name-catalog-a11y-standards = atende a padrões de acessibilidade

name-catalog-a11y-standards-no = não declara atender a padrões de acessibilidade

name-catalog-a11y-toc = tem sumário

name-catalog-a11y-toc-no = sem sumário

name-catalog-a11y-pages = tem navegação por páginas

name-catalog-a11y-pages-no = sem navegação por páginas

name-catalog-a11y-index = tem índice

name-catalog-a11y-index-no = sem índice

name-catalog-a11y-math = a matemática é legível

name-catalog-a11y-math-no = a matemática não é legível

name-catalog-a11y-images = as imagens são descritas

name-catalog-a11y-images-no = as imagens não são descritas

name-catalog-a11y-no-hazards = sem riscos

name-catalog-a11y-hazards = riscos: { $list }

name-catalog-hazard-flashing = luzes piscantes

name-catalog-hazard-motion = simulação de movimento

name-catalog-hazard-sound = som

name-catalog-hazard-unknown = um risco que o textweaver não conhece

name-catalog-conformance = EPUB Accessibility { $epub }, WCAG { $wcag } nível { $level }

name-catalog-conformance-unknown = um padrão que o textweaver não conhece

## Browsing.
catalog-too-long = Longo demais para mostrar inteiro: { $title }. Use a pesquisa.

catalog-place-gone = Posição salva desaparecida: de volta em { $title }.

catalog-server-changed = { $server } mudou: aberto de novo do início.

catalog-none-open = Nenhum catálogo aberto. Abra um antes com Catálogos.

catalog-level-entered-unit =
    { $title }, { $unit ->
        [books] { $count ->
            [one] 1 livro
           *[other] { $count } livros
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

catalog-home-server-ask = { $server } está na sua própria rede? y ou n. { $host } é um endereço privado.

catalog-plain-link-ask = Seguir um link sem criptografia? y ou n. Nenhum login é enviado com ele.

catalog-no-address = Sem endereço de catálogo para { $server }. Adicione um com Editar um servidor.

catalog-user-missing = Sem nome de usuário para { $server }: ele pede um login. Adicione um com Editar um servidor.

catalog-book-sample = Só amostra: { $title } é parte de um livro. Baixe a amostra, ou use Abrir a página web.

catalog-web-page-ask = Abrir a página web em { $host }? y ou n

catalog-link-refused = Link recusado: { $server } levou aonde a sua chave ou o seu login não devem ir. Nada foi enviado.

catalog-weaker-sign-in = Login retido: { $server } pediu a senha sem criptografia. Nada foi enviado.

catalog-sign-in-unsupported = Tipo de login não suportado: { $server } pede um que o textweaver não tem. Use a sua própria página web ou aplicativo.

catalog-searching = Pesquisando em { $server }.

catalog-book-subscribe = Para assinantes, só na web: { $title }. Use Abrir a página web.

catalog-search-all-asks = { $server } ignorado: ele tem uma pergunta a responder antes. Abra-o em Catálogos.

catalog-search-no-words = Nenhuma palavra para pesquisar. Digite uma palavra ou duas.

catalog-search-too-long = Palavras demais para pesquisar. Digite menos.

prompt-catalog-search-any = Pesquisar no catálogo, Enter cancela

catalog-search-all-stale = { $server } mudou desde esta pesquisa. Pesquise de novo em todos os catálogos para ver os seus livros.

catalog-address-changed = Endereço mudou: { $server }. Abra-o em Catálogos para responder pelo novo endereço.

## What came instead of a catalog, for catalog-not-a-catalog-other.
name-catalog-kind-empty = uma resposta vazia

name-catalog-kind-pdf = um arquivo PDF

name-catalog-kind-archive = um arquivo compactado

name-catalog-kind-xml = outro tipo de XML

name-catalog-kind-json = outro tipo de JSON

name-catalog-kind-other = outra coisa
