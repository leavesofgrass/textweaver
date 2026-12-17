### Book catalogs, beta 7: downloads, the Downloads list, and the record beside the books.

## The Downloads list: each row leads with its state in words.
name-catalog-download-row-waiting = En attente. { $title }.

name-catalog-download-row-asking = En attente de votre réponse. { $title }. Entrée répond.

name-catalog-download-row-password = En attente de votre mot de passe. { $title }. Entrée le saisit.

name-catalog-download-row-stale = Serveur changé. { $title }. Entrée réessaie.

name-catalog-download-row-stale-final = Serveur changé. { $title }. Choisissez-le de nouveau dans son catalogue.

name-catalog-download-row-held = Pas commencé. { $title }. Entrée le lance.

name-catalog-download-row-starting = Démarrage. { $title }.

name-catalog-download-row-percent = { $percent } pour cent. { $title }.

name-catalog-download-row-size = { $size } mégaoctets jusqu’ici. { $title }.

name-catalog-download-row-done = Terminé. { $title }. Entrée le lit.

name-catalog-download-row-ready = Prêt. Entrée pour lire. { $title }.

name-catalog-download-row-choose-again = À rechoisir. { $title }. Son lien n’est pas gardé d’une session à l’autre.

name-catalog-download-row-saved = Enregistré. { $title }. textweaver ne peut pas l’ouvrir.

name-catalog-download-row-failed = Échoué. { $title }. { $reason } Entrée réessaie.

name-catalog-download-row-stopped = Arrêté. { $title }. Entrée réessaie.

name-catalog-download-clear = Effacer les téléchargements terminés

## A sample's title, in rows and lines: never the book itself.
name-catalog-download-sample-title = Extrait : { $title }

## What came in place of a book.
name-catalog-kind-web-page = une page web

name-catalog-kind-picture = une image

name-catalog-kind-text = du texte brut

## Downloading.
catalog-download-started-format = Téléchargement de { $title } en { $format }.

catalog-download-ready = Prêt. Entrée pour lire. { $title }, dans Téléchargements.

catalog-download-later-done = { $title } téléchargé. Il est dans la file de lecture.

catalog-download-exists-later = Déjà téléchargé : { $title }. Lisez-le depuis la bibliothèque.

catalog-download-already-queued = Déjà dans Téléchargements : { $title }.

catalog-download-stale = Serveur changé : { $server }. Choisissez de nouveau le livre dans son catalogue.

catalog-downloads-dropped = Téléchargements abandonnés : { $server } a changé. Choisissez de nouveau les livres dans son catalogue.

catalog-download-no-folder = Non enregistré : pas de dossier de données pour les livres ici. Démarrez textweaver normalement pour télécharger.

catalog-download-none = Aucun fichier à télécharger : { $title }. Utilisez Ouvrir la page web.

catalog-download-password-needed = Mot de passe requis : { $server } en demande un pour télécharger { $title }. Ouvrez Téléchargements et appuyez sur Entrée dessus.

catalog-download-waiting-answer = En attente de votre réponse : { $title }. Ouvrez Téléchargements et appuyez sur Entrée dessus.

catalog-download-private-link-ask = Lien vers votre propre réseau : { $title } ? y ou n. { $host } est une adresse privée.

catalog-download-link-not-kept = Choisissez { $title } de nouveau dans son catalogue : son lien complet n’est pas gardé d’une session à l’autre.

catalog-record-set-aside = Fiche de téléchargement illisible : { $server }. Gardée sous le nom { $name } ; une nouvelle est commencée.

catalog-downloads-set-aside = Liste de téléchargements enregistrée illisible. Gardée sous le nom { $name } ; une nouvelle est commencée.

catalog-downloads-choose-again =
    { $count ->
        [one] 1 téléchargement à rechoisir. Son lien n’a pas été gardé d’une session à l’autre.
       *[other] { $count } téléchargements à rechoisir. Leurs liens n’ont pas été gardés d’une session à l’autre.
    }

catalog-downloads-cleared =
    { $count ->
        [one] 1 téléchargement terminé effacé.
       *[other] { $count } téléchargements terminés effacés.
    }

catalog-downloads-nothing-to-clear = Rien de terminé à effacer.

catalog-download-removed = Retiré de Téléchargements : { $title }. Un fichier déjà enregistré reste.

catalog-download-still-running = { $title } est encore en cours de téléchargement.

catalog-folder-not-full-path = Non modifié : le dossier des téléchargements doit être un chemin complet depuis un lecteur ou un partage, ou vide.

catalog-folder-root = Non modifié : choisissez un dossier à l’intérieur du lecteur ou du partage, pas le lecteur lui-même.

catalog-folder-bad-name = Non modifié : le dossier des téléchargements a un nom ou un caractère que Windows ne peut pas garder, ou il est trop long.

catalog-download-folder-moved = Les téléchargements vont maintenant dans { $folder } ; l’ancien dossier reste dans la bibliothèque.
