### Book catalogs (OPDS) and reading position sync (KOSync), beta 7.

## The settings section, and the Tools submenu.
section-catalogs = Catalogues

menu-catalogs = Catalogues

## Until each command is built, and in a version without catalogs.
catalogs-not-ready = Les catalogues de livres ne sont pas encore faits ; ils arriveront dans une version ultérieure.

position-sync-not-ready = La synchro de position n’est pas encore faite ; elle arrivera dans une version ultérieure.

catalogs-not-in-build = Les catalogues de livres ne sont pas dans cette version. Utilisez un paquet de version publiée.

position-sync-not-in-build = La synchro de position n’est pas dans cette version. Utilisez un paquet de version publiée.

## Why a request failed: the fixed sentences $reason is chosen from.
catalog-reason-no-network = Pas de connexion réseau.

catalog-reason-timeout = Pas de réponse à temps.

catalog-reason-name-not-found = Le nom de son hôte est introuvable.

catalog-reason-refused = La connexion a été refusée.

catalog-reason-closed = La connexion s’est fermée trop tôt.

catalog-reason-server-fault = Le serveur a signalé une panne de son côté.

catalog-reason-not-there = La page n’existe pas.

catalog-reason-redirects = Trop de redirections.

catalog-reason-unreadable = Sa réponse n’a pas pu être lue.

catalog-reason-too-large = Sa réponse dépassait la limite de taille.

catalog-reason-stalled = Le transfert s’est bloqué.

catalog-reason-not-saved = Le fichier n’a pas pu être enregistré sur cet ordinateur.

catalog-reason-certificate-expired = Le certificat a expiré.

catalog-reason-certificate-unknown = Le certificat vient d’un émetteur inconnu.

catalog-reason-certificate-host = Le certificat nomme un autre hôte.

catalog-reason-other = La requête a échoué pour une autre raison.

## The servers list: empty, it says what it is and what to do next, in
## two lines.
catalog-no-server = Aucun serveur enregistré. Ajoutez-en un dans Outils, Catalogues.

catalog-servers-empty-hint = Ajoutez ici un serveur ou un catalogue connu.

catalog-signed-in = Connecté en tant que { $user }.

catalog-server-unknown = Aucun serveur enregistré nommé { $server }. Vérifiez la liste dans Outils, Catalogues.

catalog-switched = Passé à { $server }.

## The server form, its file, and forgetting.
catalog-saved = { $server } enregistré.

catalog-save-untested = Enregistrer { $server } sans test réussi ? y ou n

catalog-test-passed = { $server } répond : { $title }.

catalog-name-taken = { $server } est déjà enregistré. Choisissez un autre nom.

catalog-address-bad = Ce n’est pas une adresse web. Tapez-en une qui commence par https.

catalog-address-missing = Aucune adresse tapée. Tapez une adresse de catalogue, une adresse de synchro, ou les deux.

catalog-secret-address-kept = Adresse gardée secrète, pour { $server }. Elle est dans le gestionnaire d’identifiants.

catalog-keep-password-ask = Garder le mot de passe enregistré ? y ou n. L’adresse du catalogue de { $server } est maintenant chez { $host } ; Non oublie le mot de passe.

position-sync-keep-password-ask = Utiliser le mot de passe enregistré pour la synchro ? y ou n. L’adresse de synchro de { $server } est maintenant chez { $host } ; Non oublie le mot de passe enregistré de la synchro.

position-sync-keep-catalog-ask = Utiliser le mot de passe enregistré pour la synchro ? y ou n. L’adresse de synchro de { $server } est maintenant chez { $host } ; Oui lui envoie une clé faite à partir du mot de passe du catalogue.

position-sync-keep-moved-catalog-ask = Utiliser le mot de passe enregistré pour la synchro ? y ou n. L’adresse de synchro de { $server } a déménagé chez { $host } ; Oui lui envoie une clé faite à partir du mot de passe du catalogue. Non le retient et ne supprime rien.

catalog-keep-moved-ask = Garder le mot de passe enregistré ? y ou n. L’adresse du catalogue de { $server } a déménagé chez { $host } ; Non retient le mot de passe et ne supprime rien.

position-sync-keep-moved-ask = Utiliser le mot de passe enregistré pour la synchro ? y ou n. L’adresse de synchro de { $server } a déménagé chez { $host } ; Non le retient et ne supprime rien.

catalog-keep-held = Retenu : rien n’est envoyé à { $host } pour { $server }. Modifiez le serveur, ou oubliez son mot de passe enregistré, pour continuer.

position-sync-own-password = La synchro demande son propre mot de passe : celui du catalogue reste avec le catalogue de { $server }.

position-sync-same-login-ask = Envoyer aussi le mot de passe du catalogue à la synchro ? y ou n. La synchro de position chez { $host } reçoit une clé faite à partir de lui.

catalog-secret-unreadable = Non enregistré : l’adresse gardée de { $server } n’a pas pu être lue dans le gestionnaire d’identifiants. Déverrouillez-le, ou retapez l’adresse.

catalog-store-unanswered = Arrêté : le gestionnaire d’identifiants n’a pas répondu pour { $server }. Rien n’a été envoyé ; déverrouillez-le et réessayez.

position-sync-refused-catalog-kept = La synchro a refusé le mot de passe : { $server }. Le catalogue l’a accepté et le garde. La synchro demande maintenant le sien.

catalog-saved-without-password = { $server } enregistré sans son mot de passe : le serveur l’a refusé.

catalog-plain-http-ask = Se connecter sans chiffrement ? y ou n. Le mot de passe de { $server } traverse le réseau en clair.

catalog-plain-http-key-ask = Envoyer la clé sans chiffrement ? y ou n. La clé dans l’adresse de { $server } traverse le réseau en clair.

position-sync-plain-http-ask = Se connecter à la synchro sans chiffrement ? y ou n. La clé envoyée peut révéler le mot de passe.

catalog-private-link-ask = Suivre un lien vers votre propre réseau ? y ou n. { $host } est une adresse privée.

catalog-forget-ask = Oublier { $server } ? y ou n. Ses livres restent où ils sont.

catalog-forgotten = { $server } oublié. Ses livres restent dans { $folder }.

catalog-password-forgotten = Mot de passe enregistré de { $server } oublié.

catalog-password-not-saved = Aucun mot de passe enregistré pour { $server }.

catalog-signed-out = Déconnecté de { $server }.

catalog-signed-out-saved-unused = Déconnecté de { $server }. Son mot de passe enregistré ne sert plus jusqu’à la fermeture de textweaver ou jusqu’à ce que vous le retapiez.

catalog-password-not-removed = Non supprimé : le gestionnaire d’identifiants a gardé un mot de passe de { $server }. Déverrouillez-le, puis utilisez Oublier un mot de passe enregistré.

catalog-forgotten-secret-kept = Tout n’est pas supprimé : le gestionnaire d’identifiants a gardé un secret de { $server }. Retirez-le avec le gestionnaire d’identifiants du système.

catalog-add-not-cleared = Non ajouté : un ancien secret sous le nom { $server } n’a pas pu être retiré. Déverrouillez le gestionnaire d’identifiants et enregistrez de nouveau.

catalog-secret-session-only = Gardé seulement jusqu’à la fermeture de textweaver : le gestionnaire d’identifiants a refusé un secret de { $server }. Modifiez le serveur et enregistrez de nouveau pour le garder.

prompt-catalog-password = Mot de passe de { $server }, Entrée annule

prompt-catalog-sync-password = Mot de passe de synchro, { $server }, Entrée annule

catalog-password-empty = Aucun mot de passe tapé, donc aucun n’est envoyé. Si le serveur en veut un, un mot quelconque peut suffire.

catalog-password-no-store = Pas de gestionnaire d’identifiants ici : le mot de passe de { $server } n’est gardé que jusqu’à la fermeture de textweaver.

catalog-exported = Fichier de serveur enregistré : { $file }. Il contient { $server } sans son mot de passe.

catalog-exported-without-key = Adresse omise du fichier : elle contient une clé. Retapez-la après avoir ajouté le fichier.

catalog-imported = { $server } ajouté depuis le fichier. Tapez son mot de passe pour vous connecter.

catalog-import-bad = Ce n’est pas un fichier de serveur : { $file }. Choisissez un fichier fait avec Enregistrer un serveur comme fichier.

catalog-import-secret-refused = Omis, car un fichier ne contient jamais de secrets : { $keys }.

catalog-import-left-out = Omis du fichier : { $keys }.

catalog-export-failed = Fichier de serveur non enregistré. Vérifiez le dossier et réessayez.

catalog-not-signed-in = Non connecté à { $server } : aucun mot de passe n’est gardé pour cette session.

catalog-server-row = { $server }, { $host }

prompt-catalog-server = Serveur de catalogue

prompt-catalog-password-any = Mot de passe du serveur de catalogue, Entrée annule

prompt-save-catalog-server-file = Enregistrer le serveur comme fichier

prompt-open-catalog-server-file = Fichier de serveur de catalogue à ajouter

chooser-catalog-server-files = Fichiers de serveur de catalogue

## Choosing a saved server for a command.
catalog-pick-edit = Modifier quel serveur ?

catalog-pick-forget = Oublier quel serveur ?

catalog-pick-export = Enregistrer quel serveur comme fichier ?

catalog-pick-forget-password = Oublier le mot de passe de quel serveur ?

catalog-pick-sign-out = Se déconnecter de quel serveur ?

## The starter list: known catalogs. Each help row says what to type;
## nothing is saved or contacted until its form is saved.
catalog-known-title = Catalogues connus

catalog-known-gutenberg = Project Gutenberg : classiques gratuits, sans compte. Son ancien catalogue XML s’arrête en 2027.

catalog-known-standard-ebooks = Standard Ebooks : classiques gratuits. Les mécènes se connectent avec leur adresse électronique et un mot quelconque comme mot de passe.

catalog-known-calibre = Serveur de contenu Calibre : tapez son hôte ; port 8080, chemin /opds.

catalog-known-calibre-web = Calibre-Web : tapez son hôte ; port 8083, chemin /opds.

catalog-known-kavita = Kavita : tapez son hôte et votre clé OPDS, tirée de ses paramètres d’utilisateur.

catalog-known-komga = Komga : tapez son hôte ; port 25600, chemin /opds/v1.2/catalog.

catalog-known-files = Fichiers de livres sur un serveur web : tapez son adresse.

catalog-known-fill = Mettez l’hôte à la place de HOST. Il est dans l’adresse du catalogue.

## The server form: its introduction, fields and choices. Each field is
## said as its label, then its value.
catalog-form-intro-new = Ajouter un serveur. Tab passe d’un champ à l’autre, Entrée teste et enregistre, Échap annule.

catalog-form-intro-known = Ajouter { $server }. Tab passe d’un champ à l’autre, Entrée teste et enregistre, Échap annule.

catalog-form-intro-file = Serveur tiré de { $file }. Vérifiez-le ; Entrée teste et enregistre, Échap annule.

catalog-form-intro-edit = Modifier { $server }. Tab passe d’un champ à l’autre, Entrée teste et enregistre, Échap annule.

catalog-form-cancelled = Annulé. Aucun serveur n’a été enregistré.

catalog-form-cancelled-edit = Annulé. { $server } est inchangé.

catalog-form-name = Nom

catalog-form-catalog = Adresse du catalogue

catalog-form-user = Nom d’utilisateur

catalog-form-password = Mot de passe

catalog-form-remember = Mémoriser le mot de passe

catalog-form-check-new = Chercher discrètement les livres nouveaux

catalog-form-sync = Adresse de synchro de position

catalog-form-same-login = La synchro utilise la même connexion

catalog-form-sync-user = Nom d’utilisateur de la synchro

catalog-form-sync-password = Mot de passe de la synchro

catalog-form-more = Autres paramètres

catalog-form-ca-file = Fichier de certificat

catalog-form-folder = Dossier des téléchargements

catalog-form-gap = Attente entre les requêtes, en millisecondes

catalog-form-prefer-json = Préférer le format de catalogue le plus récent

catalog-form-search-all = Inclure dans Chercher dans tous les catalogues

catalog-form-sync-match = Associer les livres pour la synchro par

catalog-form-sync-direction = Sens de la synchro

catalog-form-send-titles = Envoyer les titres des livres à la synchro

catalog-form-sync-basic = Envoyer le mot de passe de synchro en Basic

catalog-form-plain-http = Connexion sans chiffrement, catalogue

catalog-form-sync-plain-http = Connexion sans chiffrement, synchro

catalog-form-home = Sur votre propre réseau, catalogue

catalog-form-sync-home = Sur votre propre réseau, synchro

catalog-form-digest = Connexion Digest mémorisée, catalogue

catalog-form-sync-digest = Connexion Digest mémorisée, synchro

catalog-form-on = activé

catalog-form-off = désactivé

catalog-form-match-content = contenu

catalog-form-match-file-name = nom de fichier

catalog-form-direction-both = dans les deux sens

catalog-form-direction-receive = réception seulement

catalog-form-direction-send = envoi seulement

catalog-form-password-saved = enregistré ; laissé vide, il est gardé

catalog-form-address-kept = gardée secrète ; laissée vide, elle est gardée

catalog-form-name-needed = Nom requis. Tapez un nom pour le serveur.

catalog-form-name-long = Nom trop long. Utilisez 120 caractères au plus.

catalog-form-address-key = { $host }, contient une clé

catalog-form-consents-off = Désactivé pour la nouvelle adresse : { $what }. Modifiez le serveur pour le réactiver.

catalog-address-too-long = Adresse trop longue. Utilisez 1024 caractères au plus.

catalog-form-user-bad = Nom d’utilisateur inutilisable : il contient un caractère de contrôle.

catalog-form-password-bad = Mot de passe inutilisable : 1024 caractères au plus, et aucun caractère de contrôle.

catalog-form-sync-user-bad = Nom d’utilisateur de synchro inutilisable : pas de deux-points ni de caractères cachés.

catalog-form-ca-file-missing = Fichier de certificat introuvable. Tapez le chemin d’un fichier PEM, ou laissez vide.

catalog-form-folder-bad = Dossier des téléchargements inutilisable. Tapez un chemin complet depuis un lecteur ou un partage, ou laissez vide.

catalog-form-folder-root = Le dossier des téléchargements est un lecteur entier. Tapez un dossier à l’intérieur, ou laissez vide.

catalog-form-folder-bad-name = Nom du dossier des téléchargements inutilisable. Windows ne peut pas en garder une partie, ou il est trop long.

catalog-form-gap-bad = Attente inutilisable. Tapez de 0 à 60000 millisecondes.

catalog-address-doubled = Deux schémas dans l’adresse. Tapez https:// une seule fois, puis l’hôte.

catalog-address-placeholder = Hôte pas encore tapé. Tapez l’hôte du serveur à la place de HOST, et votre clé à la place de KEY.

catalog-address-key-unsafe = Clé pas à la fin de l’adresse. Utilisez plutôt le nom d’utilisateur et le mot de passe du serveur, ou une adresse avec la clé à la fin.

## Testing the server as the form is saved.
catalog-testing = Test de { $server } en cours. Échap arrête.

catalog-home-ask = Ce serveur est-il sur votre propre réseau ? y ou n. { $host } est une adresse privée.

catalog-try-http-ask = Essayer { $host } sans chiffrement ? y ou n. Il n’a donné aucune réponse chiffrée.

catalog-test-not-catalog = Ce n’est pas un catalogue : { $server } a envoyé autre chose. Vérifiez l’adresse.

catalog-test-password-needed = { $server } demande un mot de passe. Tapez le nom d’utilisateur et le mot de passe.

catalog-test-weaker-sign-in = Connexion plus faible refusée : { $server } utilisait Digest avant et demande maintenant Basic. Si le serveur a changé, désactivez Connexion Digest mémorisée dans Autres paramètres.

catalog-test-private-link = Adresse privée refusée : { $host } est sur votre propre réseau.

catalog-test-refused = Test arrêté par textweaver : { $server } a répondu d’une façon qu’il ne suit pas. Vérifiez l’adresse.

## Connecting.
catalog-loading = Chargement de { $server }.

catalog-offline = Pas de réseau. Rien n’a été récupéré.

catalog-stopped = Arrêté.

catalog-sign-in-refused = Connexion refusée par { $server }. Vérifiez le nom d’utilisateur et le mot de passe avec Modifier un serveur.

catalog-unreachable = Pas de réponse de { $server } : { $reason } Vérifiez l’adresse, ou réessayez plus tard.

catalog-not-a-catalog = Ce n’est pas un catalogue : { $server } a envoyé une page web. Vérifiez l’adresse avec Modifier un serveur.

catalog-not-a-catalog-other = Ni catalogue ni page web : { $server } a envoyé { $kind }. Vérifiez l’adresse avec Modifier un serveur.

catalog-certificate-bad = Certificat de { $server } non fiable : { $reason } Indiquez son fichier de certificat avec Modifier un serveur.

catalog-wait-asked = { $server } a demandé d’attendre. Nouvel essai dans { $seconds } secondes.

catalog-redirect-refused = Redirection refusée : { $server } menait à une adresse non chiffrée. Vérifiez l’adresse avec Modifier un serveur.

catalog-library-sign-in = Connexion de bibliothèque pas encore prise en charge : { $server } en utilise une que textweaver n’a pas. Utilisez sa propre page web ou son application.

catalog-digest-unsupported = Forme de connexion non prise en charge : { $server } demande un type de Digest que textweaver n’a pas. Vérifiez les paramètres de connexion du serveur.

catalog-other-host-sign-in = Livre sur un autre serveur : il demande sa propre connexion. Utilisez Ouvrir la page web pour y aller.

## Browsing and search.
catalog-level-entered =
    { $title }, { $count ->
        [one] 1 entrée
       *[other] { $count } entrées
    }.

catalog-level-empty = Vide : { $title } ne liste rien.

catalog-more-loading = Chargement de la suite de { $title }.

catalog-search-results =
    { $count ->
        [one] 1 livre trouvé
       *[other] { $count } livres trouvés
    } pour { $words }.

catalog-search-none = Aucun livre trouvé pour { $words }. Essayez avec moins de mots.

catalog-search-all-none = Aucun catalogue n’a trouvé de livres pour { $words }.

catalog-search-not-offered = Pas de recherche dans { $server }. Parcourez plutôt ses niveaux.

catalog-search-all-skipped = { $server } ignoré : { $reason } Les autres catalogues sont listés.

catalog-no-web-page = Pas de page web pour cette entrée. Son catalogue n’en a pas non plus.

catalog-no-reload = Rien à recharger. Ouvrez d’abord un catalogue.

prompt-catalog-search = Chercher dans { $server }, Entrée annule

prompt-catalog-search-all = Chercher dans tous les catalogues, Entrée annule

## A book's actions: protected, borrowed and sold titles, and formats.
catalog-book-protected = Protégé : { $title } ne peut pas être lu ici. Utilisez Ouvrir la page web pour l’emprunter ou l’acheter.

catalog-book-borrow = Emprunt sur le web seulement : { $title }. Utilisez Ouvrir la page web.

catalog-book-buy = En vente sur le web seulement : { $title }. Utilisez Ouvrir la page web.

catalog-unreadable-format-ask = Enregistrer quand même le fichier { $format } ? y ou n. textweaver ne peut pas l’ouvrir.

catalog-comic-pages = Bande dessinée en pages : textweaver ne les lit pas. Choisissez un autre format, ou utilisez Ouvrir la page web.

## Downloads.
catalog-download-started = Téléchargement de { $title }.

catalog-download-progress = { $percent } pour cent, { $title }.

catalog-download-done = { $title } téléchargé dans { $folder }.

catalog-download-failed = Téléchargement échoué pour { $title } : { $reason } Réessayez depuis Téléchargements.

catalog-download-too-large = Trop gros pour être téléchargé : { $title }. Il pèse { $size } mégaoctets ; augmentez le plus gros téléchargement dans les paramètres des Catalogues.

catalog-download-large-ask = Télécharger { $size } mégaoctets ? y ou n. { $title } dépasse 500 mégaoctets.

catalog-plain-download-ask = Lien non chiffré : { $title } ? y ou n. Depuis { $host } ; aucune connexion n’est envoyée.

catalog-download-not-a-book = Ce n’est pas un livre : { $title } est arrivé comme { $kind }. Rien n’a été enregistré.

catalog-download-mismatch-ask = Garder quand même { $title } ? y ou n. Ce n’est pas le fichier { $format } qu’il prétendait être.

catalog-download-queued = En attente dans Téléchargements : { $title }.

catalog-downloads-empty = Aucun téléchargement pour l’instant. Choisissez un livre, puis Télécharger et lire.

catalog-downloads-waiting =
    { $count ->
        [one] 1 téléchargement attend
       *[other] { $count } téléchargements attendent
    } depuis la dernière fois. Lancez-les dans Téléchargements.

catalog-download-cancel-ask = Annuler le téléchargement de { $title } ? y ou n

catalog-download-running-ask = Arrêter le téléchargement de { $title } et fermer ? y ou n. Les téléchargements en attente sont gardés pour la prochaine fois.

catalog-download-newer = Copie plus récente de { $title } dans { $server }.

catalog-download-exists = Déjà téléchargé : { $title }. Ouverture en cours.

## Checking quietly for new books.
catalog-check-ask =
    Contacter { $server } de lui-même ? y ou n. textweaver y cherchera alors des livres nouveaux sans aucun appui, une requête au plus toutes les { $hours ->
        [one] heure
       *[other] { $hours } heures
    }.

catalog-check-first = Première vérification de { $server } faite. Elle prend seulement note ; les suivantes signalent les livres nouveaux.

catalog-new-books =
    { $count ->
        [one] 1 livre nouveau
       *[other] { $count } livres nouveaux
    } dans { $server }.

catalog-new-books-none = Aucun livre nouveau dans { $server }.

catalog-newer-copies =
    { $count ->
        [one] 1 copie plus récente
       *[other] { $count } copies plus récentes
    } dans { $server }. Téléchargez-les depuis leur ligne.

catalog-shelves-changed =
    { $count ->
        [one] 1 étagère a changé
       *[other] { $count } étagères ont changé
    } dans { $server }.

catalog-check-needs-password = Vérification discrète ignorée pour { $server } : aucun mot de passe enregistré en usage. Connectez-vous à la main, ou enregistrez-en un avec Modifier un serveur.

catalog-check-asks-each-time = Vérification discrète ignorée pour { $server } : il demande le mot de passe à chaque fois.

catalog-check-stopped = Vérifications discrètes arrêtées pour { $server } : son mot de passe a été refusé. Connectez-vous à la main pour les relancer.

catalog-check-unavailable = Pas de vérification discrète pour { $server } : il est réservé à l’usage par des personnes. Parcourez-le plutôt avec Catalogues.

catalog-check-unreachable = { $server } est injoignable. La vérification discrète réessaiera plus tard.

catalog-check-skipped = Vérification discrète ignorée pour { $server }. Ouvrez-le dans Catalogues pour voir pourquoi.

catalog-check-declined = Vérification discrète désactivée pour { $server }.

catalog-check-now-started =
    { $count ->
        [one] Vérification de 1 catalogue pour des livres nouveaux.
       *[other] Vérification de { $count } catalogues pour des livres nouveaux.
    }

catalog-check-now-done =
    { $count ->
        [one] 1 catalogue vérifié.
       *[other] { $count } catalogues vérifiés.
    }

catalog-check-now-none = Aucun catalogue n’a pu être vérifié maintenant.

catalog-check-now-skipped =
    { $count ->
        [one] 1 ignoré
       *[other] { $count } ignorés
    } : { $reason ->
        [each-time] demande le mot de passe à chaque fois
        [password] aucun mot de passe enregistré en usage
        [people] réservé à l’usage par des personnes
        [address] son adresse a changé
        [stopped] son mot de passe a été refusé
        [plain] connexion HTTP non chiffrée non autorisée
       *[other] pas prêt maintenant
    }.

name-catalog-new-since =
    Nouveau depuis ma dernière visite, { $count ->
        [one] 1 livre
       *[other] { $count } livres
    }

name-catalog-new-since-title = Nouveau depuis ma dernière visite

name-catalog-row-new-books =
    { $count ->
        [one] 1 livre nouveau
       *[other] { $count } livres nouveaux
    }

## Position sync.
position-sync-signed-in = Connecté à la synchro de { $server }.

position-sync-sent = Position envoyée à { $server }.

position-sync-up-to-date = Position à jour avec { $server }.

position-sync-ahead-ask = Aller au chapitre { $chapter }, comme sur { $device } ? y ou n

position-sync-behind-ask = Revenir au chapitre { $chapter } de { $device } ? y ou n

position-sync-moved = Au chapitre { $chapter }, comme sur { $device }.

position-sync-not-found = Position de { $device } introuvable ici. Vous êtes resté où vous étiez.

position-sync-offer-dropped = Une position de { $device } a été proposée. Synchroniser ma position maintenant l’affiche.

position-sync-none = Pas encore de position sur { $server } pour ce livre.

position-sync-off = La synchro de position est désactivée pour ce livre. Activez-la avec Synchro de position pour ce livre.

position-sync-no-server = Pas de serveur de synchro pour ce livre. Choisissez-en un avec Synchro de position pour ce livre.

position-sync-record-untrusted = Pas de synchro : la fiche de téléchargement de ce livre n’est pas fiable ou n’est pas lisible. Choisissez Comme les autres livres dans Synchro de position pour ce livre pour le synchroniser.

position-sync-failed = Position non envoyée à { $server } : { $reason } Elle sera renvoyée plus tard.

position-sync-unreachable = La synchro de { $server } est injoignable. Position gardée ici ; elle sera envoyée plus tard.

position-sync-refused = Connexion de synchro refusée par { $server }. Vérifiez le nom d’utilisateur de synchro avec Modifier un serveur.

position-sync-no-fingerprint = Aucune position envoyée : ce livre n’a pas pu être lu pour son empreinte. Essayez l’association par nom de fichier dans Modifier un serveur.

position-sync-pending =
    { $count ->
        [one] 1 position attend
       *[other] { $count } positions attendent
    } d’être envoyée.

position-sync-book-set = { $title } se synchronise avec { $server }.

position-sync-book-none = { $title } ne se synchronise avec aucun serveur.

position-sync-book-sample = Pas de synchro pour un extrait. Téléchargez le livre entier pour le synchroniser.

position-sync-book-not-kept = Choix non gardé : la fiche de téléchargement de { $title } n’a pas pu être écrite.

position-sync-not-matched = Livre absent de { $server } selon son contenu. Essayez l’association par nom de fichier dans Modifier un serveur.

position-sync-receive-only = L’envoi est désactivé pour { $server } : il ne fait que recevoir.

position-sync-ahead-page-ask = Aller à la page { $page }, comme sur { $device } ? y ou n

position-sync-behind-page-ask = Revenir à la page { $page } de { $device } ? y ou n

position-sync-moved-page = À la page { $page }, comme sur { $device }.

position-sync-ahead-percent-ask = Aller à { $percent } pour cent, comme sur { $device } ? y ou n

position-sync-behind-percent-ask = Revenir à { $percent } pour cent de { $device } ? y ou n

position-sync-moved-percent = À { $percent } pour cent, comme sur { $device }.

position-sync-rejected = Position refusée par { $server } : { $reason } Vérifiez l’adresse de synchro avec Modifier un serveur.

position-sync-no-address = Pas d’adresse de synchro pour { $server }. Ajoutez-en une avec Modifier un serveur.

position-sync-secret-unreadable = Adresse de synchro de { $server } non lue : le gestionnaire d’identifiants ne l’a pas rendue. Déverrouillez-le, puis réessayez.

position-sync-address-bad = Adresse de synchro de { $server } inutilisable. Corrigez-la avec Modifier un serveur.

position-sync-changed-not-moved = Paramètres de synchro modifiés. Rien n’a bougé.

position-sync-changed-not-saved = Paramètres de synchro modifiés. Rien n’a été enregistré.

position-sync-user-bad = Nom d’utilisateur de synchro non envoyable : { $server }. Retirez tout deux-points ou caractère caché avec Modifier un serveur.

name-position-sync-row-off = Pas de synchro pour ce livre

name-position-sync-row-default = Comme les autres livres

name-position-sync-other-device = un autre appareil

## The command line: tw catalog and tw position.
catalog-download-none-chosen = Aucun livre choisi à télécharger.

catalog-download-no-such-format = Aucun fichier { $format } proposé pour { $title }.

catalog-download-people-only = Non téléchargé : { $server } est réservé à l’usage par des personnes. Choisissez chaque livre vous-même.

catalog-download-copy-failed = Livre non copié là-bas. Le téléchargement reste dans son propre dossier.

position-sync-send-only = La réception est désactivée pour { $server } : il ne fait qu’envoyer.

position-sync-pull-stays = Position d’ici gardée.

position-sync-pull-would-go = La récupération irait là-bas.

position-sync-pull-would-stay = La récupération garderait la position d’ici.

position-sync-push-further = Non envoyé : { $server } a une position plus loin.

position-sync-push-no-fetch = Pas de récupération : la synchro est réglée sur envoi seulement.

position-sync-push-unweighed = Non envoyé : la position sur { $server } venue de { $device } est introuvable dans ce livre.

position-sync-check-failed = Vérification de synchro échouée : { $server } n’a pas répondu comme il le devrait.

position-sync-status-chapter = { $server } a le chapitre { $chapter }. Depuis { $device }.

position-sync-status-page = { $server } a la page { $page }. Depuis { $device }.

position-sync-status-percent = { $server } a { $percent } pour cent. Depuis { $device }.
