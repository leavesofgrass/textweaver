### CW (Morse code): the speech engine, practice, and keying.

## Beta 4: CW (Morse code) as a speech engine.
cw-sending = CW : { $text }
cw-speed = Vitesse des caractères { $wpm }, effective { $effective } mots par minute.
cw-skipped =
    { $count ->
        [one] 1 caractère non envoyé en morse.
       *[other] { $count } caractères non envoyés en morse.
    }

## Beta 4: CW practice (Koch method, random drills, copy checking).
cw-practice-koch-start = Leçon Koch { $lesson } sur { $total }, { $count } caractères, nouveau : { $new }.
cw-practice-characters-start = Caractères au hasard, { $groups } groupes.
cw-practice-words-start = Mots au hasard, { $groups } groupes.
cw-practice-group = Groupe { $n } sur { $groups }.
cw-practice-again = Encore, groupe { $n } sur { $groups }.
cw-practice-perfect = { $correct } sur { $total }, tout juste.
cw-practice-score = { $correct } sur { $total }. Erreurs : { $missed }. Envoyé : { $sent }.
cw-practice-wrong = { $sent } pris pour { $typed }
cw-practice-missing = { $sent } non copié
cw-practice-extra = { $typed } en trop
cw-practice-round = Série : { $correct } sur { $total }, { $percent } pour cent.
cw-practice-added = Leçon { $lesson } : { $new } ajouté.
cw-practice-not-yet = { $threshold } pour cent ajoute le caractère suivant.
cw-practice-all-learned = Tous les caractères sont appris.
cw-practice-stopped = Entraînement arrêté.
cw-practice-unavailable = Le moteur CW n’a pas démarré, l’entraînement ne peut donc pas envoyer.
cw-char-period = point
cw-char-comma = virgule
cw-char-equals = égal
cw-char-slash = barre oblique
cw-char-question = point d’interrogation

## Beta 4: CW keying, Morse code typed with a key or paddle. $key is a
## key name, $name a MIDI input's name.
cw-keying-on = Manipulation CW activée. Manipulez du morse pour l'écrire au curseur.
cw-keying-off = Manipulation CW désactivée.
cw-keying-listening = Manipulation CW : écoute de { $name }.
cw-keying-midi-failed = Impossible d’ouvrir { $name } : { $error }. Arrêt après { $seconds } secondes. Désactivez puis réactivez la manipulation pour réessayer.
cw-keying-no-midi = Aucune entrée MIDI. La manipulation écoutera dès qu’une sera connectée.
cw-keying-midi-not-in-build = Le MIDI n'est pas dans cette version de { -brand }.
cw-keying-no-sidetone =Pas de tonalité locale : { $error } La manipulation continue sans elle ; utilisez la tonalité locale de l'adaptateur ou de la radio.
cw-keying-unknown = Pas un caractère morse.
cw-keying-erased = Signal d'erreur : { $text } effacé.
cw-keying-nothing-erased = Signal d'erreur : rien de manipulé à effacer.
cw-keying-nothing-to-backspace = Retour arrière : rien de manipulé à effacer.
cw-keying-rsvp-on = Le RSVP montre les mots que vous manipulez.

## Beta 7: the MIDI input keying listens to, chosen in Settings or found
## by itself. $name is an input's name (or the name saved for it), $seconds
## the limit in seconds, $error the system's words, $count a number of
## inputs.
cw-midi-waiting = Non connecté : { $name }. La manipulation l’utilisera dès sa connexion.
cw-midi-left = Déconnecté : { $name }. La manipulation le réutilisera à son retour.
cw-midi-slow = Pas encore de réponse de { $name }. Attente de { $seconds } secondes au plus.
cw-midi-retrying = Ouverture impossible pour l’instant : { $name }. Nouvelles tentatives pendant { $seconds } secondes au plus.
cw-midi-no-answer = Attente de { $name } abandonnée : pas de réponse en { $seconds } secondes. Vérifiez qu’il est allumé et à portée. La manipulation l’écoutera s’il répond.
cw-midi-will-not-open = Impossible d’ouvrir { $name }. Il est listé, mais le système ne l’ouvre pas. Arrêt après { $seconds } secondes. Vérifiez qu’il est allumé et à portée, ou débranchez-le puis rebranchez-le. Désactivez ensuite puis réactivez la manipulation.
cw-midi-skipped = Non ouvert : { $name }, après { $seconds } secondes. Si c’est votre adaptateur de clé, choisissez-le dans les paramètres, sous Code Morse.
cw-midi-ambiguous = { $count } entrées MIDI correspondent à { $name }. Choisissez-en une dans les paramètres, sous Code Morse.
cw-midi-narrowed = Adaptateur de clé connecté. Autres entrées MIDI fermées : { $count }.
cw-midi-list-failed = Impossible de lister les entrées MIDI : { $error }. Nouvelle tentative pendant { $seconds } secondes.
cw-midi-list-no-answer = Pas de réponse à la liste des entrées MIDI. Nouvelle tentative pendant { $seconds } secondes.
cw-midi-list-gave-up = Les entrées MIDI ne peuvent pas être listées : { $error }. Arrêt après { $seconds } secondes. Désactivez puis réactivez la manipulation pour réessayer.
cw-midi-list-gave-up-no-answer = Les entrées MIDI ne peuvent pas être listées : pas de réponse en { $seconds } secondes. Désactivez puis réactivez la manipulation pour réessayer.
cw-midi-no-thread = La manipulation MIDI n’a pas pu démarrer : { $error }. Désactivez puis réactivez la manipulation pour réessayer.
# A label in the settings list: an input saved but not connected now.
cw-midi-choice-not-connected = non connecté, { $name }
# A label in the settings list: one of several inputs that share a name.
cw-midi-choice-numbered = { $name }, { $n } sur { $count }

## Beta 7: the keying sidetone follows the sound device. $seconds is how
## long it tries to open the device again, in all.
cw-sidetone-restarted = Tonalité locale relancée : le périphérique a changé.
cw-sidetone-silent = Tonalité locale muette : périphérique audio pas prêt. La manipulation écrit toujours. Nouvelles tentatives pendant { $seconds } secondes.
cw-sidetone-back = Tonalité locale rétablie.
cw-sidetone-gave-up = Tonalité locale coupée : périphérique audio pas prêt en { $seconds } secondes. La manipulation écrit toujours. Désactivez puis réactivez la manipulation pour réessayer.

## Beta 7: what keys Morse code (keyboard keys, mouse buttons, MIDI).
## $error is the system's words, $seconds a time limit, $name a key name
## such as KeyZ, $source one of the cw-source-kind-* words.
cw-source-keying-failed = La manipulation CW ne peut pas démarrer : { $error } Désactivez puis réactivez la manipulation pour réessayer.
cw-source-held = { $source } : arrêt après { $seconds } secondes de maintien.
cw-source-kind-keys = Touche du clavier
cw-source-kind-mouse = Bouton de souris
cw-source-kind-midi = Clé MIDI
cw-source-kind-controller = Touche de manette
cw-source-kind-serial = Clé série
cw-keys-unknown = Touche Morse inconnue : { $name }. Utilisez un nom comme KeyZ ou Space.
cw-keys-refused = Touche Morse refusée : { $name }. Cette touche sert à autre chose.
cw-keys-shared = Touche Morse choisie deux fois : { $name }. Elle manipule la première de point, trait, pioche.
cw-keys-terminal-unproven = Touches du terminal pas encore éprouvées. Appuyez sur une touche Morse pour les essayer.
cw-keys-terminal-all = Les touches du clavier peuvent manipuler dans ce terminal.
cw-keys-terminal-none = Les touches ne peuvent pas manipuler ici : ce terminal n’envoie aucun vrai relâchement de touche. Utilisez les boutons de la souris ou une clé MIDI.
cw-keys-terminal-control = Les touches Contrôle ne peuvent pas manipuler dans un terminal. Choisissez les touches crochet dans les paramètres.
# The words of the settings row "Keying now", joined by a comma and a space.
cw-source-now-off = désactivée
cw-source-now-none = aucune clé
cw-keys-now-control-brackets = Contrôle, crochets
cw-keys-now-control = Contrôle
cw-keys-now-brackets = crochets
cw-keys-now-custom = touches personnelles
# $keys is one of the cw-keys-now-* words.
cw-keys-now-unproven = { $keys } : touches non éprouvées
cw-mouse-now = souris
# Mouse keying is set, but this app does not yet hand mouse buttons to keying.
cw-mouse-now-not-routed = la souris ne peut pas encore manipuler ici
cw-mouse-not-routed = La souris ne peut pas encore manipuler dans cette application. Manipulez avec le clavier ou une clé MIDI.
cw-mouse-on = Manipulation à la souris activée. Bouton gauche : point, droit : trait, central : pioche.
cw-mouse-on-swapped = Manipulation à la souris activée. Bouton droit : point, gauche : trait, central : pioche.
cw-mouse-set = La manipulation à la souris est réglée. Elle démarre avec la manipulation CW.
cw-mouse-off = Manipulation à la souris désactivée. La souris fonctionne comme d’habitude.
# Said in the terminal reader each time it captures the mouse for keying.
cw-mouse-terminal-captured = Les clics et la molette vont à la manipulation. Les clics d’un lecteur d’écran manipulent aussi, et la molette ne fait plus défiler.
cw-mouse-terminal-failed = La manipulation à la souris échoue dans ce terminal : { $error } Manipulez avec une clé MIDI ou les touches crochet.

## Beta 7: the keyer, said when keying turns on. $keyer is a keyer's name,
## as the settings list shows it.
cw-keyer-status = Manipulateur : { $keyer }, { $wpm } mots par minute.
cw-keyer-status-straight = Manipulateur : pioche.
cw-decoder-spaces-off = Les espaces automatiques sont désactivés.

## Beta 7, wave 4: the commands CW keying slower and faster. $wpm is the
## keying speed in words per minute.
cw-keying-speed = Vitesse de manipulation { $wpm }.

cw-keying-speed-slowest = Vitesse de manipulation { $wpm }, la plus lente.

cw-keying-speed-fastest = Vitesse de manipulation { $wpm }, la plus rapide.

# Said at the first paddle press after the speed moved to the straight key's.
cw-keying-speed-from-hand = Vitesse de manipulation { $wpm }, celle de votre main.

## Said after a keying setting changes. $units is a number of dits.
cw-keying-same-from-hand = La pioche règle alors la vitesse des palettes.

cw-word-gap-in-effect = Espace entre mots en vigueur : { $units }.

# A value cut to half a dit at the keying speed.
cw-in-effect-ms = En vigueur : { $ms } millisecondes.

# Asked before Delete clears the settings saved for each key.
cw-profiles-forget-question = Oublier les réglages enregistrés par clé ? y ou n

## Beta 7: where keyed Morse code is typed, and the codes for editing.
## $key and $palette are key names, $char a character, $name and $other
## cw-code-name-* words, $pair a pair of Shift signs.
cw-typing-nowhere = Rien ici ne reçoit le texte manipulé.
cw-typing-nowhere-hint = Activez le mode édition avec { $key }. Ou ouvrez la palette de commandes avec { $palette }.
cw-typing-secret = Texte manipulé refusé : champ secret. Tapez-le au clavier.
## $text is what was keyed and not typed, said at the end of the word.
cw-typing-not-typed = { $text } non écrit.
cw-typing-code-unused = Code { $name } non utilisé ici.
cw-typing-document-only = La manipulation écrit seulement dans le document. Le paramètre est Où la manipulation CW écrit.
cw-typing-enter-keyboard = Entrée demande le clavier ici.
cw-typing-close-first = Fermez d’abord ceci, puis ouvrez la palette.
cw-typing-yes-keyboard = Oui demande le clavier ici. Manipulez N pour non.
cw-typing-text-only = Les codes Entrée et Échap sont désactivés ici. Laissez la clé au repos, ou appuyez sur Entrée.
# Not said: it ends the keyed line while Shift waits.
cw-code-shift-mark = <shift>
cw-code-no-pair = Aucun signe Maj pour { $char }
cw-code-taken = Code { $name } non utilisé : c’est un caractère Morse.
cw-code-twice = Code { $name } non utilisé : { $other } a le même code.
cw-code-bad-pair = Paire Maj { $pair } non utilisée : une paire est le signe manipulé, puis le signe écrit.
cw-code-name-shift = Maj
cw-code-name-backspace = Retour arrière
cw-code-name-enter = Entrée
cw-code-name-space = Espace
cw-code-name-escape = Échap
cw-code-name-palette = palette de commandes

## Beta 7: practice by sending, call signs, document words, and the record
## of misses. $text is a group, $n and $groups numbers, $sent, $typed and
## $keyed characters, $chars a list of characters, $file a file name.
cw-practice-mode-send = Entraînement à l’envoi : manipulez ce qui est affiché.
cw-practice-mode-copy = Entraînement à la copie : tapez ce que vous entendez.
cw-practice-sending = Envoi.
cw-practice-keying-on = Manipulation CW activée pour cette série.
cw-practice-send = Envoyez : { $text }. Groupe { $n } sur { $groups }.
cw-practice-send-again = Encore. Envoyez : { $text }. Groupe { $n } sur { $groups }.
cw-practice-send-score = { $correct } sur { $total }. Erreurs : { $missed }. Manipulé : { $keyed }.
cw-practice-send-wrong = { $sent } manipulé comme { $typed }
cw-practice-send-missing = { $sent } non manipulé
cw-practice-send-waiting = Rien de manipulé pour l’instant. Manipulez le groupe, ou appuyez sur Échap pour arrêter.
cw-practice-keying-lost = Entraînement arrêté : la manipulation CW s’est désactivée.
cw-practice-no-keying = Impossible de démarrer l’entraînement à l’envoi : la manipulation CW ne s’est pas activée. Recommencez quand la clé est prête.
cw-practice-callsigns-start =
    { $groups ->
        [one] Indicatifs, 1 groupe.
       *[other] Indicatifs, { $groups } groupes.
    }
cw-practice-document-start =
    { $groups ->
        [one] Mots du document, 1 groupe.
       *[other] Mots du document, { $groups } groupes.
    }
cw-practice-selection-start =
    { $groups ->
        [one] Mots sélectionnés, 1 groupe.
       *[other] Mots sélectionnés, { $groups } groupes.
    }
cw-practice-no-document = Aucun document n’est ouvert. Ouvrez-en un, puis relancez cet entraînement.
cw-practice-few-words = Trop peu de mots pour s’entraîner : { $count }, et { $needed } sont nécessaires. Seuls comptent les mots de lettres et de chiffres simples.
cw-practice-set-aside = La progression de l’entraînement était endommagée. Elle repart de zéro, et l’ancien fichier est gardé sous le nom { $file }.
cw-practice-read-failed = Impossible de lire la progression de l’entraînement : { $error } L’entraînement de cette session n’est pas enregistré.
cw-practice-save-failed = Impossible d’enregistrer la progression de l’entraînement : { $error } Terminez une autre série pour réessayer.
cw-practice-prompt-closed = Entraînement arrêté : son invite s’est fermée.
cw-practice-idle = Entraînement arrêté : rien de manipulé depuis { $minutes } minutes.
cw-char-colon = deux-points
cw-char-apostrophe = apostrophe
cw-char-hyphen = trait d’union
cw-char-open-bracket = crochet ouvrant
cw-char-close-bracket = crochet fermant
cw-char-quote = guillemet
cw-char-plus = plus
cw-char-at = arobase
cw-char-exclamation = point d’exclamation
cw-char-ampersand = et commercial
cw-char-semicolon = point-virgule
cw-char-underscore = tiret bas
cw-char-dollar = dollar
cw-char-prosign = signe de procédure

## Beta 7: the Morse code tree. $count and $lesson are numbers, $name a
## character's or place's name, $code a code in words (dah dit dah), $char
## a typed character, $a and $b two names.
cw-tree-title = Arbre du code Morse
cw-tree-open = Arbre du code Morse, { $count } codes.
cw-tree-open-lesson = Arbre du code Morse, leçon { $lesson } : { $count } affichés.
cw-tree-keys-1 = Touches crochet : dit et dah. Gauche : retour.
cw-tree-keys-2 = Début : le départ. Tout caractère : le trouver.

cw-tree-keys-zoom = Page préc., suiv. : zoom. Fin : vue.

cw-tree-keys-paddle = Manipulant : zoom avec Page préc., suiv.

cw-tree-size-whole = Arbre entier à l’écran.

cw-tree-size-whole-scrolls = Arbre entier, taille minimale. Défile.

cw-tree-size-follow = Suivre ma position. Zoom { $percent } pour cent.

cw-tree-size-follow-largest = Suivre ma position. { $percent } pour cent, max.

cw-tree-size-follow-smallest = Suivre ma position. { $percent } pour cent, min.

cw-tree-size-zoom = Zoom { $percent } pour cent.

cw-tree-size-largest = Zoom { $percent } pour cent, le maximum.

cw-tree-size-smallest = Zoom { $percent } pour cent, le minimum.

cw-tree-button-zoom-in = Agrandir

cw-tree-button-zoom-out = Réduire

cw-tree-button-whole = Arbre entier

cw-tree-button-follow = Suivre ma position
cw-tree-dit = dit
cw-tree-dah = dah
cw-tree-row-keying-off = Manipulation : désactivée
cw-tree-row-keying-on = Manipulation : activée
cw-tree-find-later = { $name } n’est pas dans cette leçon.
cw-tree-practice-running = Arrêtez d’abord l’entraînement, avec Échap.
cw-tree-name-not-code = pas un code
cw-tree-node = { $name }. { $code }.
cw-tree-empty = Vide. { $code }.
cw-tree-later = Pas dans cette leçon. { $code }.
cw-tree-start = Départ. Pas encore de code.
cw-tree-start-last = Départ. Dernier manipulé : { $name }.
cw-tree-row-dit = Dit : { $name }
cw-tree-row-dah = Dah : { $name }
cw-tree-row-back = Retour : { $name }
cw-tree-row-no-dit = Dit : pas de branche
cw-tree-row-no-dah = Dah : pas de branche
cw-tree-row-no-back = Retour : aucun, c’est le départ
cw-tree-row-all = Afficher : les { $count } codes
cw-tree-row-lesson = Afficher : leçon { $lesson }, { $count } caractères
cw-tree-name-empty = vide
cw-tree-name-start = le départ
cw-tree-name-later = pas dans cette leçon
cw-tree-name-exclamation = exclamation
cw-tree-name-dollar = dollar
cw-tree-or = { $a } ou { $b }
cw-tree-no-dit = Pas de dit d’ici.
cw-tree-no-dah = Pas de dah d’ici.
cw-tree-at-start = Déjà au départ.
cw-tree-no-code = Pas de code Morse pour { $char }.
cw-tree-not-code = Pas un code. { $code }.
cw-tree-not-code-long = Pas un code. { $count } éléments.
cw-tree-all = Les { $count } codes sont affichés.
cw-tree-lesson = Leçon { $lesson } sur { $total } : { $count } caractères affichés.
cw-tree-no-sound = Pas de tonalité pour l’arbre. Des mots seulement.
cw-tree-legend = Ligne pointillée : dit. Ligne pleine : dah.
cw-tree-drawing = Arbre du code Morse, dessin
cw-tree-branch-dit = Branche dit depuis { $name }.
cw-tree-branch-dah = Branche dah depuis { $name }.

## Beta 7: "Set up a Morse key" and "Choose a Morse key input". Each row
## leads with what Enter does, and the device name comes last. $name is a
## MIDI input's name, or "NAME, k of n" for inputs of one name; $what is
## dit, dah, straight key or "note N".
cw-setup-row-press = Appuyez maintenant sur votre clé Morse
cw-setup-row-wait = Patientez : lecture des entrées MIDI
cw-setup-row-again = Entrée : écouter de nouveau
cw-setup-row-uses = Entrée utilise : { $name }
cw-setup-row-uses-heard = Entrée utilise, { $what } entendu : { $name }
cw-setup-row-learns = Entrée apprend { $what } : { $name }
cw-setup-row-opening = Ouverture, patientez : { $name }
cw-setup-row-tries = Entrée essaie : { $name }
cw-setup-row-tries-again = Entrée réessaie : { $name }
cw-setup-row-will-not = Ne s’ouvre pas : { $name }
cw-setup-row-not-connected = Non connecté : { $name }
cw-setup-row-chosen = Choisi. { $row }
cw-setup-row-midi-none = Aucune entrée MIDI n’est connectée
cw-setup-row-midi-unavailable = Entrées MIDI : indisponibles ici
cw-setup-row-midi-failed = Impossible de lister les entrées MIDI
cw-setup-row-keys = Touches : { $keys }. Entrée explique
cw-setup-row-keys-unavailable = Touches du clavier : indisponibles ici
cw-setup-row-keys-learn = Entrée apprend les touches, { $key } entendue
cw-setup-row-keys-already = Déjà une touche Morse : { $key }
cw-setup-row-mouse-use = Entrée utilise les boutons de la souris
cw-setup-row-mouse-on = Les boutons de la souris manipulent déjà
cw-setup-row-mouse-unavailable = Boutons de la souris : indisponibles ici
cw-setup-row-automatic = Entrée : entrée MIDI automatique
cw-setup-row-list = Entrée : choisir plutôt dans une liste
cw-setup-row-close = Entrée : fermer cette liste

# Beta 7, wave 4: shown after a key is saved; Left and Right change it.
cw-setup-row-speed = Vitesse de manipulation : { $wpm } mots par minute

cw-setup-speed-how = Gauche et Droite changent la vitesse de manipulation. Fermez, puis manipulez pour l’essayer.
cw-setup-learn-title = Point et trait
cw-setup-learn-dit-wait = Point : appuyez sur ce côté maintenant
cw-setup-learn-dit = Point : { $what }
cw-setup-learn-dah-first = Trait : appuyez d’abord sur le côté point
cw-setup-learn-dah-wait = Trait : appuyez dessus. Pioche : Entrée
cw-setup-learn-dah = Trait : { $what }
cw-setup-learn-save-none = Enregistrer : rien entendu pour l’instant
cw-setup-learn-save-straight = Entrée : enregistrer comme pioche
cw-setup-learn-save-both = Entrée : enregistrer point et trait
# The learn step for a MIDI input: the input is saved too.
cw-setup-learn-save-straight-input = Entrée : enregistrer la pioche et l’entrée : { $name }
cw-setup-learn-save-both-input = Entrée : enregistrer point, trait et entrée : { $name }
cw-setup-learn-again = Entrée : recommencer
cw-setup-learn-back = Entrée : retour aux entrées
cw-setup-choose-find = Entrée : trouver ma clé en appuyant dessus
cw-setup-choose-off = Entrée : aucune entrée MIDI
cw-setup-choose-input = Entrée choisit : { $name }
cw-setup-choose-chosen = Choisi : { $what }
cw-setup-choose-chosen-absent = Choisi, non connecté : { $name }
cw-setup-choose-reading = Lecture des entrées MIDI
cw-setup-choose-late = Entrées MIDI : pas encore de réponse
cw-setup-choose-keys = Touches : { $keys }. Entrée change
cw-setup-choose-mouse-on = Boutons de la souris : activés. Entrée désactive
cw-setup-choose-mouse-off = Boutons de la souris : désactivés. Entrée active
## The chooser's "Chosen:" words for the two rows that name no input.
cw-setup-what-automatic = entrée MIDI automatique
cw-setup-what-off = aucune entrée MIDI
## $ways is the ways offered here, joined with commas.
cw-setup-intro = Configuration d’une clé Morse. Appuyez dessus maintenant : { $ways }. Chaque appui est nommé avec sa ligne. Entrée agit sur la ligne en focus. Échap quitte.
cw-setup-way-midi = une clé MIDI
cw-setup-way-keys = une touche du clavier
cw-setup-way-mouse = un bouton de souris
cw-setup-intro-none = Configuration d’une clé Morse. Aucune clé ne peut être entendue ici. Flèches vers une ligne. Entrée agit dessus. Échap quitte.
cw-setup-paused = La manipulation CW est en pause pendant la configuration.
cw-setup-choose-intro = Choix d’une entrée de clé Morse. Entrée agit sur une ligne. Rien n’est ouvert ici.
cw-setup-learn-intro-midi = Point et trait. Appuyez sur le côté point, puis sur le côté trait. Un seul côté : Entrée. Entrée MIDI : { $name }.
cw-setup-learn-intro-keys = Touches point et trait. Appuyez sur la touche du point, puis sur celle du trait. Une seule touche : Entrée.
cw-setup-how = Appuyez sur votre clé Morse. Les flèches déplacent. Entrée agit sur la ligne en focus. Échap quitte.
cw-setup-learn-how = Appuyez sur le côté point, puis sur le côté trait. Puis Entrée sur la ligne d’enregistrement.
cw-setup-prompt-first = Fermez d’abord l’invite.
cw-setup-closed = Configuration fermée.
cw-setup-choose-closed = Liste des entrées fermée.
cw-setup-nothing-changed = Rien n’a changé.
cw-setup-keying-on-again = La manipulation CW est de nouveau activée.
cw-setup-keying-off = La manipulation CW est désactivée. { $key } l’active.
cw-setup-keying-off-no-key = La manipulation CW est désactivée. La commande Manipulation CW l’active.
cw-setup-keying-lost = La manipulation CW était activée et n’a pas pu redémarrer. Elle est désactivée.
cw-setup-ready = Prêt. Appuyez maintenant sur votre clé Morse.
cw-setup-not-opened-one = Une entrée non ouverte. Entrée sur sa ligne l’essaie : { $name }.
cw-setup-not-opened-many = Pas encore ouvertes : { $count } entrées. Entrée sur une telle ligne l’essaie.
# $count is a number of seconds.
cw-setup-no-list = Pas de liste des entrées MIDI en { $count } secondes. Les autres lignes fonctionnent.
cw-setup-connected = Connecté, ligne { $row } sur { $count } : { $name }.
cw-setup-disconnected = Déconnecté : { $name }.
cw-setup-no-answer = Pas de réponse, pas d’écoute. Entrée sur sa ligne réessaie : { $name }.
cw-setup-trying = Ouverture, { $seconds } secondes au plus : { $name }.
cw-setup-still-opening = Toujours en ouverture : { $name }.
cw-setup-try-listening = À l’écoute. Appuyez sur votre clé : { $name }.
cw-setup-try-no-answer = Pas de réponse en { $seconds } secondes. Est-il allumé ? { $name }.
cw-setup-try-busy = Ouverture d’une autre entrée en cours. Patientez, ou appuyez sur Échap.
cw-setup-will-not-open = Ne s’ouvre pas. Débranchez-le puis rebranchez-le : { $name }.
cw-setup-not-connected = Non connecté. Connectez-le et il sera listé ici : { $name }.
cw-setup-gone = Plus connecté. Rien d’enregistré : { $name }.
cw-setup-silence = Rien entendu en { $seconds } secondes. L’écoute s’est arrêtée. Entrée écoute de nouveau.
cw-setup-listen-failed = L’écoute MIDI a échoué. Les autres lignes fonctionnent.
cw-setup-heard-midi = Entendu { $what }, ligne { $row } sur { $count } : { $name }.
cw-setup-heard-key = Touche { $key } entendue, ligne { $row } sur { $count }.
# $button is left mouse, right mouse or middle mouse.
cw-setup-heard-mouse = Bouton { $button } entendu, ligne { $row } sur { $count }.
cw-setup-button-left = gauche
cw-setup-button-right = droit
cw-setup-button-middle = central
cw-setup-enter-uses = Entrée l’utilise.
cw-setup-enter-learns = Entrée l’apprend.
cw-setup-what-dit = point
cw-setup-what-dah = trait
cw-setup-what-straight = pioche
cw-setup-what-note = note { $note }
cw-setup-keys-cannot = Les touches du clavier ne peuvent pas manipuler ici. Utilisez une autre ligne.
# A letter while setup has stopped listening.
cw-setup-not-listening = Pas d’écoute pour l’instant. Entrée sur la ligne 1 écoute de nouveau.
# Two inputs share a name and textweaver cannot tell them apart.
cw-setup-twins = Deux entrées portent ce nom. Non ouvert : { $name }.
cw-setup-keys-how = Appuyez sur la touche voulue comme clé Morse. Puis Entrée sur cette ligne.
cw-setup-keys-set = Les touches sont réglées : { $keys }. Rien à changer.
cw-setup-mouse-set = Les boutons de la souris manipulent déjà. Rien à changer.
cw-setup-already-chosen = Déjà choisi. Rien à changer.
cw-setup-learn-dit-heard = Point : { $what }. Appuyez maintenant sur le côté trait.
cw-setup-learn-dah-heard = Trait : { $what }. Entrée enregistre les deux.
cw-setup-learn-same = Pareil que le point : { $what }. Appuyez sur l’autre côté.
cw-setup-learn-other-midi = Ignoré : pas de cette entrée.
cw-setup-learn-other-keys = Ignoré : pas une touche du clavier.
cw-setup-custom-kept = Les touches personnelles restent enregistrées.
cw-setup-saved-midi = Enregistré : entrée de clé Morse { $name }.
cw-setup-saved-notes = Enregistré : note du point { $dit }, du trait { $dah }, entrée { $name }.
cw-setup-saved-straight-note = Enregistré : note de la pioche { $note }, entrée { $name }.
cw-setup-saved-keys = Enregistré : touches. Point { $dit }, trait { $dah }.
cw-setup-saved-straight-key = Enregistré : pioche { $key }.
cw-setup-saved-mouse = Enregistré : manipulation à la souris activée. Bouton gauche : point, droit : trait, central : pioche.
cw-setup-saved-mouse-swapped = Enregistré : manipulation à la souris activée. Bouton droit : point, gauche : trait, central : pioche.
cw-setup-saved-automatic = Enregistré : entrée MIDI automatique. Un adaptateur de clé connu est utilisé s’il est connecté.
# Said after a save failed part way, when every setting was put back.
cw-setup-saved-none = Rien n’a été enregistré. Les paramètres sont comme avant.
# Said after a save failed part way, when some could not be put back.
# $settings names each such setting, joined by a comma and a space.
cw-setup-saved-stayed = Tout n’a pas été rétabli. Encore modifiés : { $settings }.

# Practice by listening and by echo (beta 7).
cw-practice-mode-listen = Entraînement à l’écoute : entendez le groupe, puis la réponse.
cw-practice-mode-echo = Entraînement à l’écho : entendez le groupe, puis manipulez-le en retour.
cw-practice-listen-start = Écoute. Pour chaque groupe, une pause, puis la réponse.
cw-practice-listen-again = Encore. Écoute, groupe { $n } sur { $groups }.
# $answer is the group, its characters named and spaced.
cw-practice-listen-answer = Réponse : { $answer }.
# A long answer, cut to fit one line.
cw-practice-listen-more = Réponse : { $answer } et plus.
cw-practice-listen-hint = Écoute. Entrée répète. Échap arrête.
cw-practice-listen-done =
    { $groups ->
        [one] Série d’écoute terminée : { $groups } groupe.
       *[other] Série d’écoute terminée : { $groups } groupes.
    }
cw-practice-listen-refused = L’écoute exige une voix parlée. CW est le moteur vocal.
cw-practice-echo = Entraînement à l’écho.
cw-practice-echo-keying-on = Entraînement à l’écho : manipulation CW activée pour cette série.
cw-practice-echo-group = Manipulez le groupe. Groupe { $n } sur { $groups }.
cw-practice-echo-again = Encore. Manipulez-le. Groupe { $n } sur { $groups }.
cw-practice-echo-refused = L’écho exige une voix parlée. CW est le moteur vocal.
# The character order, said when a round starts and as a progress row.
cw-practice-order-cwa = Ordre : CW Academy.
cw-practice-order-custom = Ordre : le vôtre.
cw-practice-order-dropped =
    { $count ->
        [one] Ordre personnel : { $count } caractère écarté.
       *[other] Ordre personnel : { $count } caractères écartés.
    }
cw-practice-order-fallback = Ordre personnel trop court. L’ordre de Learn CW Online est utilisé.
# $names: the prosigns left out, as written (<SK>), joined by a comma.
cw-practice-order-prosigns =
    { $count ->
        [one] Ordre personnel : { $names } écarté. Il ne peut pas encore être jugé.
       *[other] Ordre personnel : { $names } écartés. Ils ne peuvent pas encore être jugés.
    }
# Choose the Koch lesson.
cw-practice-lesson-ask = Leçon Koch, de 1 à { $total } :
cw-practice-lesson-set =
    { $count ->
        [one] Leçon Koch { $lesson } sur { $total } : { $count } caractère, nouveau : { $new }.
       *[other] Leçon Koch { $lesson } sur { $total } : { $count } caractères, nouveau : { $new }.
    }
cw-practice-lesson-invalid = Pas une leçon : tapez un nombre de 1 à { $total }.
# The session reminder.
cw-practice-reminder =
    { $minutes ->
        [one] { $minutes } minute d’entraînement. Bon moment pour s’arrêter.
       *[other] { $minutes } minutes d’entraînement. Bon moment pour s’arrêter.
    }
# Practice progress, one row each.
cw-progress-none = Pas encore d’entraînement. Essayez l’entraînement Koch.
cw-progress-lesson = Leçon : { $lesson } sur { $total }.
# The newest character of the lesson, on a row of its own.
cw-progress-newest = Nouveau : { $new }.
cw-progress-mode-copy = Mode : copie.
cw-progress-mode-send = Mode : envoi.
cw-progress-mode-listen = Mode : écoute.
cw-progress-mode-echo = Mode : écho.
# $scores: up to three percentages, newest last, joined by a comma.
cw-progress-copy = Copie : { $scores } pour cent.
cw-progress-send = Envoi : { $scores } pour cent.
cw-progress-missed-copy = Manqués en copie : { $chars }.
cw-progress-missed-send = Manqués en envoi : { $chars }.
cw-progress-confused-copy =
    { $count ->
        [one] Confondu : { $sent } pris pour { $answered }, { $count } fois, copie.
       *[other] Confondu : { $sent } pris pour { $answered }, { $count } fois, copie.
    }
cw-progress-confused-send =
    { $count ->
        [one] Confondu : { $sent } pris pour { $answered }, { $count } fois, envoi.
       *[other] Confondu : { $sent } pris pour { $answered }, { $count } fois, envoi.
    }
# The same, without the count, when the row would pass 40 characters.
cw-progress-confused-copy-short = Confondu : { $sent } pris pour { $answered }, copie.
cw-progress-confused-send-short = Confondu : { $sent } pris pour { $answered }, envoi.
cw-progress-today =
    { $minutes ->
        [one] Aujourd’hui : { $minutes } minute.
       *[other] Aujourd’hui : { $minutes } minutes.
    }
# Said once a run, when the code tree first opens.
cw-tree-map = Une carte à explorer. Apprenez à l’oreille avec les exercices.

## The Morse key comfort check (beta 7). $step is one of the step
## messages below; $what is one of the cw-comfort-what names.
cw-comfort-open = Test de confort. { $step } Échap quitte, rien ne change.

cw-comfort-step-dits = Envoyez un point, dix fois. Faites une pause entre chaque.

cw-comfort-step-dahs = Envoyez un trait, dix fois. Faites une pause entre chaque.

cw-comfort-step-short = Faites dix appuis courts. Faites une pause entre chaque.

cw-comfort-step-long = Faites dix appuis longs, comme des traits. Faites une pause entre chaque.

cw-comfort-row-dits = Étape 1 sur 2 : dix points

cw-comfort-row-dahs = Étape 2 sur 2 : dix traits

cw-comfort-row-short = Étape 1 sur 2 : dix appuis courts

cw-comfort-row-long = Étape 2 sur 2 : dix appuis longs

cw-comfort-row-count = Appuis jusqu’ici : { $count }

cw-comfort-row-next = Entrée : passer tout de suite à l’étape suivante

cw-comfort-row-finish = Entrée : terminer et lire les résultats

cw-comfort-row-leave = Entrée : quitter, rien ne change

# Said once a step, at five presses.
cw-comfort-count =
    { $count ->
        [one] { $count } appui.
       *[other] { $count } appuis.
    }

cw-comfort-keying-failed = La manipulation n’a pas démarré. Pas de test de confort.

cw-comfort-keying-off = Manipulation désactivée. Test de confort fermé.

cw-comfort-left = Test de confort quitté. Rien n’a changé.

cw-comfort-closed = Test de confort fermé.

cw-comfort-closed-nothing = Test de confort fermé. Rien n’a changé.

cw-comfort-done =
    { $count ->
        [0] Résultats prêts. Aucun changement suggéré.
        [one] Résultats prêts. 1 suggestion.
       *[other] Résultats prêts. { $count } suggestions.
    }

cw-comfort-what-dits = Points

cw-comfort-what-dahs = Traits

cw-comfort-what-short = Appuis courts

cw-comfort-what-long = Appuis longs

cw-comfort-too-few = { $what } : pas assez pour mesurer.

cw-comfort-uneven = { $what } : trop irréguliers pour être lus.

cw-comfort-times = { $what } : { $typical } millisecondes en général. Le plus court, { $shortest }.

cw-comfort-instant = { $what } : instantané. La clé envoie l’appui et le relâchement ensemble.

cw-comfort-paddles-only = Fonctionne comme des palettes, pas comme une pioche.

cw-comfort-no-key = Aucune clé Morse n’est configurée. Utilisez d’abord Configurer une clé Morse.

cw-comfort-one-each = { $what } : un élément par appui. Bien.

cw-comfort-overran = { $what } : { $n } appuis sur { $count } ont envoyé 2 éléments ou plus.

cw-comfort-dit-length = Durée du point : { $ms } millisecondes. Environ { $wpm } mots par minute.

cw-comfort-dah-ratio = Durée du trait : { $ratio } fois celle d’un point.

cw-comfort-bounce = Rebond : jusqu’à { $ms } millisecondes.

cw-comfort-no-bounce = Rebond : aucun vu.

cw-comfort-none-suggested = Aucun changement suggéré.

cw-comfort-offer-speed = Manipuler à { $value } mots par minute. Actuellement { $now }. Entrée l’applique.

cw-comfort-offer-pause = Pause de répétition à { $value } millisecondes. Actuellement { $now }. Entrée l’applique.

cw-comfort-offer-dah = Durée du trait à { $value } points. Actuellement { $now }. Entrée l’applique.

cw-comfort-offer-filter = Filtre de contact à { $value } millisecondes. Actuellement { $now }. Entrée l’applique.

# A change in words, inside the rows below.
cw-comfort-change-speed = vitesse de manipulation { $value } mots par minute

cw-comfort-change-pause = pause de répétition { $value } millisecondes

cw-comfort-change-dah = durée du trait { $value } points

cw-comfort-change-filter = filtre de contact { $value } millisecondes

cw-comfort-row-set = Appliqué : { $change }.

cw-comfort-already-set = Déjà appliqué : { $change }.

cw-comfort-row-all =
    { $count ->
        [one] Tout appliquer : 1 changement. { $changes }. Entrée l’applique.
       *[other] Tout appliquer : { $count } changements. { $changes }. Entrée les applique.
    }

cw-comfort-row-all-done = Tout appliquer : rien à appliquer

cw-comfort-row-close = Entrée : fermer le test de confort

## "Press any key" in the key setup (beta 7). $key is a key's name in
## words: "Left Control", "Volume up", "F13".
cw-setup-any-row-dit = Entrée : appuyer sur une touche pour le point

cw-setup-any-row-dah = Entrée : appuyer sur une touche pour le trait

cw-setup-any-row-listening = Écoute d’une touche. Échap arrête

cw-setup-any-row-uses-dit = Entrée utilise { $key } comme point

cw-setup-any-row-uses-dah = Entrée utilise { $key } comme trait

# $warning is one of the cw-setup-any-warn messages, kept on the row.
cw-setup-any-row-uses-dit-warn = Entrée utilise { $key } comme point. { $warning }

cw-setup-any-row-uses-dah-warn = Entrée utilise { $key } comme trait. { $warning }

cw-setup-any-press-dit = Appuyez sur la touche pour le point. Échap arrête.

cw-setup-any-press-dah = Appuyez sur la touche pour le trait. Échap arrête.

cw-setup-any-heard = { $key } entendue. Entrée l’utilise.

# $warning is one of the cw-setup-any-warn messages.
cw-setup-any-heard-warn = { $key } entendue. { $warning } Entrée l’utilise.

cw-setup-any-warn-volume = Elle change aussi le volume.

cw-setup-any-warn-media = Elle commande aussi ce qui est en cours de lecture.

cw-setup-any-warn-print-screen = Elle peut aussi capturer l’écran.

cw-setup-any-warn-control = Elle fait aussi taire un lecteur d’écran.

cw-setup-any-confirm = { $key } entendue, que les listes utilisent aussi. Appuyez de nouveau pour l’utiliser, ou sur une autre touche.

cw-setup-any-refused = { $key } ne peut pas être une clé Morse. Appuyez sur une autre, ou sur Échap.

cw-setup-any-unknown = Cette touche n’a pas de nom, elle ne peut donc pas manipuler. Appuyez sur une autre, ou sur Échap.

cw-setup-any-stopped = Écoute arrêtée. Aucune touche choisie.

# After a Morse key is saved in the setup.
cw-setup-comfort-hint = Essayez ensuite le test de confort de la clé Morse. Il ajuste la manipulation à votre main, dans Outils, Code Morse.

# Tap keying (beta 8): keys that send press and release together.
cw-tap-dropped =
    { $count ->
        [one] File d’appuis pleine. 1 perdu.
       *[other] File d’appuis pleine. { $count } perdus.
    }
cw-tap-hold-suits = Cette touche irait mieux maintenue.
cw-tap-terminal-only = Ici seules les touches à appuis brefs manipulent : ce terminal n’envoie aucun relâchement de touche. Utilisez les boutons de la souris ou une clé MIDI pour les autres.
cw-setup-any-warn-arrows = En manipulation, elle ne déplace plus. Listes et texte restent en place. { $key } arrête la manipulation.
cw-setup-any-warn-pages = En manipulation, elle ne pagine plus. Les boutons de zoom de l’arbre zooment toujours. { $key } arrête la manipulation.
cw-setup-tap-ask = Manipulation par appuis brefs. Cette touche envoie-t-elle l’appui et le relâchement ensemble, comme beaucoup de tourne-pages ? Les lignes suivantes répondent.
cw-setup-tap-row-check = Vérifiez pour moi
cw-setup-tap-row-checking = Vérification : un appui à la fois
cw-setup-tap-row-yes = Oui, manipulation par appuis brefs : Entrée enregistre
cw-setup-tap-row-no = Non : Entrée enregistre en touches maintenues
cw-setup-tap-check-press = Appuyez { $count } fois sur la touche. Un appui à la fois.
cw-setup-tap-found-instant = Instantané. Appuis brefs activés.
cw-setup-tap-found-holds = Durée mesurée. Maintien conservé.
cw-setup-tap-straight-refused = Refusé : pas d’appuis brefs en pioche.
cw-setup-saved-tap-keys = Enregistré : touches à appuis brefs. Point { $dit }, trait { $dah }.
cw-comfort-offer-tap-dit = Appuis brefs pour cette touche. Celle du point ; Entrée l’applique.
cw-comfort-offer-tap-dah = Appuis brefs pour cette touche. Celle du trait ; Entrée l’applique.
cw-comfort-change-tap-dit = manipulation par appuis brefs pour la touche du point
cw-comfort-change-tap-dah = manipulation par appuis brefs pour la touche du trait
