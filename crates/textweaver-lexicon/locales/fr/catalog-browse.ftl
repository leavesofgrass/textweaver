### Book catalogs, beta 7: browsing a catalog, its books and their details.

## The words of a book's row that are not the catalog's (R8).
name-catalog-row-protected = Protégé

name-catalog-row-borrow = Emprunt

name-catalog-row-buy = Achat

name-catalog-row-subscribe = Abonnement

name-catalog-row-sample = Extrait

name-catalog-row-downloaded = Téléchargé

name-catalog-row-newer = Copie plus récente

name-catalog-row-and-others = et d’autres

name-catalog-row-untitled = Sans titre

name-catalog-row-count =
    { $count ->
        [one] 1 entrée
       *[other] { $count } entrées
    }

## The rows of a level and of the servers list besides the books.
name-catalog-more = Plus, page { $page }

name-catalog-sort-filter = Trier et filtrer

name-catalog-facet = { $group } : { $facet }

name-catalog-facet-chosen = { $group } : { $facet }, choisi

name-catalog-sync-only = Synchro de position seulement

name-catalog-search-all-row = { $server } : { $row }

name-catalog-skipped-row = { $server } ignoré : { $reason }

name-catalog-stopped-row = { $server } arrêté : non interrogé.

name-catalog-search-all-title = Chercher dans tous les catalogues { $words }

name-catalog-sort-filter-title = Trier et filtrer, { $title }

## A book's actions.
name-catalog-download-read = Télécharger et lire

name-catalog-download-later = Télécharger pour plus tard

name-catalog-other-formats = Autres formats

name-catalog-details = Détails

name-catalog-web-page = Ouvrir la page web

name-catalog-download-sample = Télécharger l’extrait

name-catalog-download-newer = Télécharger la copie plus récente

name-catalog-format = { $format }

name-catalog-format-size = { $format }, { $size } mégaoctets

name-catalog-formats-title = Autres formats, { $title }

name-catalog-details-title = Détails, { $title }

## A book's details, one fact a row, in the spec's order (D7, D8).
name-catalog-fact-title = Titre : { $title }

name-catalog-fact-author = Auteur : { $author }

name-catalog-fact-series = Série : { $series }

name-catalog-fact-series-number = Série : { $series }, numéro { $number }

name-catalog-fact-formats = Formats : { $formats }

name-catalog-fact-formats-none = Formats : aucun indiqué

name-catalog-fact-language = Langue : { $language }

name-catalog-fact-language-none = Langue : non indiquée

name-catalog-fact-publisher = Éditeur : { $publisher }

name-catalog-fact-published = Publié : { $date }

name-catalog-fact-price = Prix : { $value } { $currency }

name-catalog-fact-protection = Protection : { $kind }

name-catalog-protection-none = Aucune indiquée.

name-catalog-protection-lcp = Readium LCP

name-catalog-protection-adobe = Adobe

name-catalog-protection-other = un type que textweaver ne peut pas ouvrir

name-catalog-fact-accessibility = Accessibilité, selon l’éditeur : { $facts }

name-catalog-accessibility-none = Accessibilité : aucune information disponible.

name-catalog-fact-a11y-summary = Résumé de l’accessibilité : { $summary }

name-catalog-fact-conformance = Conformité : { $list }

name-catalog-fact-certified = Certifié par { $name }

name-catalog-fact-summary = Résumé : { $summary }

name-catalog-fact-subjects = Sujets : { $subjects }

name-catalog-fact-catalog = Catalogue : { $server }, { $host }

## The publisher's accessibility statements, worded as the W3C display
## guide words them; each pair says yes, then no.
name-catalog-a11y-appearance = le texte et la mise en page peuvent être modifiés

name-catalog-a11y-appearance-no = le texte et la mise en page ne peuvent pas être modifiés

name-catalog-a11y-read-aloud = peut être lu à voix haute ou en braille

name-catalog-a11y-read-aloud-no = pas entièrement lisible à voix haute ou en braille

name-catalog-a11y-audio = contient de l’audio préenregistré

name-catalog-a11y-audio-no = pas d’audio préenregistré

name-catalog-a11y-standards = respecte des normes d’accessibilité

name-catalog-a11y-standards-no = ne se réclame d’aucune norme d’accessibilité

name-catalog-a11y-toc = a une table des matières

name-catalog-a11y-toc-no = pas de table des matières

name-catalog-a11y-pages = a une navigation par pages

name-catalog-a11y-pages-no = pas de navigation par pages

name-catalog-a11y-index = a un index

name-catalog-a11y-index-no = pas d’index

name-catalog-a11y-math = les mathématiques sont lisibles

name-catalog-a11y-math-no = les mathématiques ne sont pas lisibles

name-catalog-a11y-images = les images sont décrites

name-catalog-a11y-images-no = les images ne sont pas décrites

name-catalog-a11y-no-hazards = aucun risque

name-catalog-a11y-hazards = risques : { $list }

name-catalog-hazard-flashing = clignotements

name-catalog-hazard-motion = simulation de mouvement

name-catalog-hazard-sound = son

name-catalog-hazard-unknown = un risque que textweaver ne connaît pas

name-catalog-conformance = EPUB Accessibility { $epub }, WCAG { $wcag } niveau { $level }

name-catalog-conformance-unknown = une norme que textweaver ne connaît pas

## Browsing.
catalog-too-long = Trop long pour être montré en entier : { $title }. Utilisez la recherche.

catalog-place-gone = Position enregistrée disparue : retour à { $title }.

catalog-server-changed = { $server } a changé : rouvert à neuf.

catalog-none-open = Aucun catalogue ouvert. Ouvrez-en un d’abord avec Catalogues.

catalog-level-entered-unit =
    { $title }, { $unit ->
        [books] { $count ->
            [one] 1 livre
           *[other] { $count } livres
        }
        [groups] { $count ->
            [one] 1 groupe
           *[other] { $count } groupes
        }
       *[entries] { $count ->
            [one] 1 entrée
           *[other] { $count } entrées
        }
    }.

catalog-home-server-ask = { $server } est-il sur votre propre réseau ? y ou n. { $host } est une adresse privée.

catalog-plain-link-ask = Suivre un lien non chiffré ? y ou n. Aucune connexion n’est envoyée avec lui.

catalog-no-address = Pas d’adresse de catalogue pour { $server }. Ajoutez-en une avec Modifier un serveur.

catalog-user-missing = Pas de nom d’utilisateur pour { $server } : il demande une connexion. Ajoutez-en un avec Modifier un serveur.

catalog-book-sample = Extrait seulement : { $title } fait partie d’un livre. Téléchargez l’extrait, ou utilisez Ouvrir la page web.

catalog-web-page-ask = Ouvrir la page web sur { $host } ? y ou n

catalog-link-refused = Lien refusé : { $server } menait là où sa clé ou sa connexion ne doit pas aller. Rien n’a été envoyé.

catalog-weaker-sign-in = Connexion retenue : { $server } a demandé le mot de passe sans chiffrement. Rien n’a été envoyé.

catalog-sign-in-unsupported = Type de connexion non pris en charge : { $server } en demande un que textweaver n’a pas. Utilisez sa propre page web ou son application.

catalog-searching = Recherche dans { $server }.

catalog-book-subscribe = Pour les abonnés, sur le web seulement : { $title }. Utilisez Ouvrir la page web.

catalog-search-all-asks = { $server } ignoré : il a d’abord une question à poser. Ouvrez-le depuis Catalogues.

catalog-search-no-words = Aucun mot à chercher. Tapez un mot ou deux.

catalog-search-too-long = Trop de mots à chercher. Tapez-en moins.

prompt-catalog-search-any = Chercher dans le catalogue, Entrée annule

catalog-search-all-stale = { $server } a changé depuis cette recherche. Cherchez de nouveau dans tous les catalogues pour voir ses livres.

catalog-address-changed = Adresse modifiée : { $server }. Ouvrez-le depuis Catalogues pour répondre pour la nouvelle adresse.

## What came instead of a catalog, for catalog-not-a-catalog-other.
name-catalog-kind-empty = une réponse vide

name-catalog-kind-pdf = un fichier PDF

name-catalog-kind-archive = une archive

name-catalog-kind-xml = un autre type de XML

name-catalog-kind-json = un autre type de JSON

name-catalog-kind-other = autre chose
