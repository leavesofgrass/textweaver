### CW (Morse code): the speech engine, practice, and keying.

## Beta 4: CW (Morse code) as a speech engine.
cw-sending = CW: { $text }
cw-speed = Zeichentempo { $wpm }, effektiv { $effective } Wörter pro Minute.
cw-skipped =
    { $count ->
        [one] 1 Zeichen nicht als Morsecode gesendet.
       *[other] { $count } Zeichen nicht als Morsecode gesendet.
    }

## Beta 4: CW practice (Koch method, random drills, copy checking).
cw-practice-koch-start = Koch-Lektion { $lesson } von { $total }, { $count } Zeichen, neu: { $new }.
cw-practice-characters-start = Zufallszeichen, { $groups } Gruppen.
cw-practice-words-start = Zufallswörter, { $groups } Gruppen.
cw-practice-group = Gruppe { $n } von { $groups }.
cw-practice-again = Noch einmal, Gruppe { $n } von { $groups }.
cw-practice-perfect = { $correct } von { $total }, alles richtig.
cw-practice-score = { $correct } von { $total }. Fehler: { $missed }. Gesendet: { $sent }.
cw-practice-wrong = { $sent } als { $typed }
cw-practice-missing = { $sent } nicht mitgeschrieben
cw-practice-extra = { $typed } zu viel
cw-practice-round = Runde: { $correct } von { $total }, { $percent } Prozent.
cw-practice-added = Lektion { $lesson }: { $new } hinzugefügt.
cw-practice-not-yet = Ab { $threshold } Prozent kommt das nächste Zeichen hinzu.
cw-practice-all-learned = Alle Zeichen gelernt.
cw-practice-stopped = Übung beendet.
cw-practice-unavailable = Die CW-Ausgabe ist nicht gestartet, daher kann die Übung nicht senden.
cw-char-period = Punkt
cw-char-comma = Komma
cw-char-equals = Gleichheitszeichen
cw-char-slash = Schrägstrich
cw-char-question = Fragezeichen

## Beta 4: CW keying, Morse code typed with a key or paddle. $key is a
## key name, $name a MIDI input's name.
cw-keying-on = CW-Morsegeben ein. Morsecode geben, um zu schreiben.
cw-keying-off = CW-Morsegeben aus.
cw-keying-listening = CW-Morsegeben: hört auf { $name }.
cw-keying-midi-failed = Kann { $name } nicht öffnen: { $error }. Nach { $seconds } Sekunden beendet. Morsegeben aus- und wieder einschalten, um es erneut zu versuchen.
cw-keying-no-midi = Keine MIDI-Eingänge. Das Morsegeben hört zu, sobald einer angeschlossen ist.
cw-keying-midi-not-in-build = MIDI ist in dieser Version von { -brand } nicht enthalten.
cw-keying-no-sidetone = Kein Mithörton: { $error } Das Morsegeben geht ohne ihn weiter; nutzen Sie den Mithörton des Adapters oder Funkgeräts.
cw-keying-unknown = Kein Morsezeichen.
cw-keying-erased = Irrungszeichen: { $text } gelöscht.
cw-keying-nothing-erased = Irrungszeichen: nichts Gegebenes zu löschen.
cw-keying-nothing-to-backspace = Rücktaste: nichts Gegebenes zu löschen.
cw-keying-rsvp-on = RSVP zeigt die gegebenen Wörter.

## Beta 7: the MIDI input keying listens to, chosen in Settings or found
## by itself. $name is an input's name (or the name saved for it), $seconds
## the limit in seconds, $error the system's words, $count a number of
## inputs.
cw-midi-waiting = Nicht verbunden: { $name }. Das Morsegeben nutzt ihn, sobald er verbunden ist.
cw-midi-left = Getrennt: { $name }. Das Morsegeben nutzt ihn wieder, sobald er zurück ist.
cw-midi-slow = Noch keine Antwort von { $name }. Es wird bis zu { $seconds } Sekunden gewartet.
cw-midi-retrying = Noch nicht zu öffnen: { $name }. Es wird insgesamt bis zu { $seconds } Sekunden versucht.
cw-midi-no-answer = Warten auf { $name } beendet: keine Antwort in { $seconds } Sekunden. Prüfen Sie, ob das Gerät eingeschaltet und in Reichweite ist. Das Morsegeben hört zu, falls es antwortet.
cw-midi-will-not-open = Kann { $name } nicht öffnen. Das Gerät ist aufgelistet, doch das System öffnet es nicht. Nach { $seconds } Sekunden beendet. Prüfen Sie, ob es eingeschaltet und in Reichweite ist, oder stecken Sie es ab und wieder an. Dann Morsegeben aus- und wieder einschalten.
cw-midi-skipped = Nicht geöffnet: { $name }, nach { $seconds } Sekunden. Ist es Ihr Tastenadapter, wählen Sie ihn in den Einstellungen unter Morsecode.
cw-midi-ambiguous = { $count } MIDI-Eingänge passen zu { $name }. Wählen Sie einen in den Einstellungen unter Morsecode.
cw-midi-narrowed = Tastenadapter verbunden. Andere MIDI-Eingänge geschlossen: { $count }.
cw-midi-list-failed = Kann die MIDI-Eingänge nicht auflisten: { $error }. Neuer Versuch, { $seconds } Sekunden lang.
cw-midi-list-no-answer = Keine Antwort beim Auflisten der MIDI-Eingänge. Neuer Versuch, { $seconds } Sekunden lang.
cw-midi-list-gave-up = Die MIDI-Eingänge lassen sich nicht auflisten: { $error }. Nach { $seconds } Sekunden beendet. Morsegeben aus- und wieder einschalten, um es erneut zu versuchen.
cw-midi-list-gave-up-no-answer = Die MIDI-Eingänge lassen sich nicht auflisten: keine Antwort in { $seconds } Sekunden. Morsegeben aus- und wieder einschalten, um es erneut zu versuchen.
cw-midi-no-thread = MIDI-Morsegeben konnte nicht starten: { $error }. Morsegeben aus- und wieder einschalten, um es erneut zu versuchen.
# A label in the settings list: an input saved but not connected now.
cw-midi-choice-not-connected = nicht verbunden, { $name }
# A label in the settings list: one of several inputs that share a name.
cw-midi-choice-numbered = { $name }, { $n } von { $count }

## Beta 7: the keying sidetone follows the sound device. $seconds is how
## long it tries to open the device again, in all.
cw-sidetone-restarted = Mithörton neu gestartet: Gerät gewechselt.
cw-sidetone-silent = Mithörton stumm: Audiogerät nicht bereit. Das Morsegeben schreibt weiter. Es wird { $seconds } Sekunden lang versucht.
cw-sidetone-back = Mithörton wieder da.
cw-sidetone-gave-up = Mithörton aus: Audiogerät nach { $seconds } Sekunden nicht bereit. Das Morsegeben schreibt weiter. Morsegeben aus- und wieder einschalten, um es erneut zu versuchen.

## Beta 7: what keys Morse code (keyboard keys, mouse buttons, MIDI).
## $error is the system's words, $seconds a time limit, $name a key name
## such as KeyZ, $source one of the cw-source-kind-* words.
cw-source-keying-failed = CW-Morsegeben kann nicht starten: { $error } Morsegeben aus- und wieder einschalten, um es erneut zu versuchen.
cw-source-held = { $source } gestoppt: { $seconds } Sekunden gehalten.
cw-source-kind-keys = Tastaturtaste
cw-source-kind-mouse = Maustaste
cw-source-kind-midi = MIDI-Taste
cw-source-kind-controller = Controller-Taste
cw-source-kind-serial = Serielle Taste
cw-keys-unknown = Morsetaste unbekannt: { $name }. Verwenden Sie einen Namen wie KeyZ oder Space.
cw-keys-refused = Morsetaste abgelehnt: { $name }. Diese Taste wird für etwas anderes gebraucht.
cw-keys-shared = Morsetaste doppelt gewählt: { $name }. Sie gibt das erste von Punkt, Strich, Handtaste.
cw-keys-terminal-unproven = Terminaltasten noch nicht geprüft. Eine Morsetaste drücken, um sie zu prüfen.
cw-keys-terminal-all = Tastaturtasten können in diesem Terminal Morsecode geben.
cw-keys-terminal-none = Tasten können hier nicht geben: Dieses Terminal meldet kein Loslassen von Tasten. Nutzen Sie Maustasten oder eine MIDI-Taste.
cw-keys-terminal-control = Strg-Tasten können in einem Terminal nicht geben. Wählen Sie in den Einstellungen die Klammertasten.
# The words of the settings row "Keying now", joined by a comma and a space.
cw-source-now-off = aus
cw-source-now-none = keine Taste
cw-keys-now-control-brackets = Strg, Klammern
cw-keys-now-control = Strg
cw-keys-now-brackets = Klammern
cw-keys-now-custom = eigene Tasten
# $keys is one of the cw-keys-now-* words.
cw-keys-now-unproven = { $keys } nicht geprüft
cw-mouse-now = Maus
# Mouse keying is set, but this app does not yet hand mouse buttons to keying.
cw-mouse-now-not-routed = Maus kann hier noch nicht geben
cw-mouse-not-routed = Die Maus kann in dieser App noch nicht geben. Geben Sie mit der Tastatur oder einer MIDI-Taste.
cw-mouse-on = Maus-Morsegeben ein. Linke Taste Punkt, rechte Strich, mittlere Handtaste.
cw-mouse-on-swapped = Maus-Morsegeben ein. Rechte Taste Punkt, linke Strich, mittlere Handtaste.
cw-mouse-set = Maus-Morsegeben ist eingestellt. Es startet mit dem CW-Morsegeben.
cw-mouse-off = Maus-Morsegeben aus. Die Maus funktioniert wie gewohnt.
# Said in the terminal reader each time it captures the mouse for keying.
cw-mouse-terminal-captured = Klicks und das Mausrad gehen jetzt ans Morsegeben. Auch Klicks eines Screenreaders geben, und das Mausrad scrollt nicht.
cw-mouse-terminal-failed = Maus-Morsegeben scheitert in diesem Terminal: { $error } Geben Sie mit einer MIDI-Taste oder den Klammertasten.

## Beta 7: the keyer, said when keying turns on. $keyer is a keyer's name,
## as the settings list shows it.
cw-keyer-status = Keyer: { $keyer }, { $wpm } Wörter pro Minute.
cw-keyer-status-straight = Keyer: Handtaste.
cw-decoder-spaces-off = Automatische Leerzeichen sind aus.

## Beta 7, wave 4: the commands CW keying slower and faster. $wpm is the
## keying speed in words per minute.
cw-keying-speed = Gebetempo { $wpm }.

cw-keying-speed-slowest = Gebetempo { $wpm }, das langsamste.

cw-keying-speed-fastest = Gebetempo { $wpm }, das schnellste.

# Said at the first paddle press after the speed moved to the straight key's.
cw-keying-speed-from-hand = Gebetempo { $wpm }, von Ihrer Hand.

## Said after a keying setting changes. $units is a number of dits.
cw-keying-same-from-hand = Die Handtaste legt dann das Paddle-Tempo fest.

cw-word-gap-in-effect = Wortabstand wirksam: { $units }.

# A value cut to half a dit at the keying speed.
cw-in-effect-ms = Wirksam: { $ms } Millisekunden.

# Asked before Delete clears the settings saved for each key.
cw-profiles-forget-question = Die je Taste gespeicherten Einstellungen vergessen? y oder n

## Beta 7: where keyed Morse code is typed, and the codes for editing.
## $key and $palette are key names, $char a character, $name and $other
## cw-code-name-* words, $pair a pair of Shift signs.
cw-typing-nowhere = Hier nimmt nichts gegebenen Text an.
cw-typing-nowhere-hint = Schalten Sie den Bearbeitungsmodus mit { $key } ein. Oder öffnen Sie die Befehlspalette mit { $palette }.
cw-typing-secret = Gegebener Text nicht übernommen: geheimes Feld. Tippen Sie es auf der Tastatur.
## $text is what was keyed and not typed, said at the end of the word.
cw-typing-not-typed = { $text } nicht geschrieben.
cw-typing-code-unused = Code für { $name } hier nicht verwendet.
cw-typing-document-only = Das Morsegeben schreibt nur im Dokument. Die Einstellung heißt Wohin das CW-Morsegeben schreibt.
cw-typing-enter-keyboard = Die Eingabetaste braucht hier die Tastatur.
cw-typing-close-first = Schließen Sie dies zuerst, öffnen Sie dann die Palette.
cw-typing-yes-keyboard = Ja braucht hier die Tastatur. Für nein N geben.
cw-typing-text-only = Eingabe- und Escape-Code sind hier aus. Taste ruhen lassen oder die Eingabetaste drücken.
# Not said: it ends the keyed line while Shift waits.
cw-code-shift-mark = <umschalt>
cw-code-no-pair = Kein Umschalt-Zeichen für { $char }
cw-code-taken = Code für { $name } nicht verwendet: Er ist ein Morsezeichen.
cw-code-twice = Code für { $name } nicht verwendet: { $other } hat denselben Code.
cw-code-bad-pair = Umschalt-Paar { $pair } nicht verwendet: Ein Paar ist das gegebene Zeichen, dann das geschriebene.
cw-code-name-shift = Umschalt
cw-code-name-backspace = Rücktaste
cw-code-name-enter = Eingabetaste
cw-code-name-space = Leertaste
cw-code-name-escape = Escape
cw-code-name-palette = Befehlspalette

## Beta 7: practice by sending, call signs, document words, and the record
## of misses. $text is a group, $n and $groups numbers, $sent, $typed and
## $keyed characters, $chars a list of characters, $file a file name.
cw-practice-mode-send = Geben üben: das Gezeigte geben.
cw-practice-mode-copy = Mitschreiben üben: das Gehörte tippen.
cw-practice-sending = Wird gesendet.
cw-practice-keying-on = CW-Morsegeben ist für diese Runde an.
cw-practice-send = Geben: { $text }. Gruppe { $n } von { $groups }.
cw-practice-send-again = Noch einmal. Geben: { $text }. Gruppe { $n } von { $groups }.
cw-practice-send-score = { $correct } von { $total }. Fehler: { $missed }. Gegeben: { $keyed }.
cw-practice-send-wrong = { $sent } gegeben als { $typed }
cw-practice-send-missing = { $sent } nicht gegeben
cw-practice-send-waiting = Noch nichts gegeben. Geben Sie die Gruppe, oder beenden Sie mit Escape.
cw-practice-keying-lost = Übung beendet: CW-Morsegeben ging aus.
cw-practice-no-keying = Geben üben konnte nicht starten: CW-Morsegeben ging nicht an. Starten Sie neu, wenn die Taste bereit ist.
cw-practice-callsigns-start =
    { $groups ->
        [one] Rufzeichen, 1 Gruppe.
       *[other] Rufzeichen, { $groups } Gruppen.
    }
cw-practice-document-start =
    { $groups ->
        [one] Wörter aus dem Dokument, 1 Gruppe.
       *[other] Wörter aus dem Dokument, { $groups } Gruppen.
    }
cw-practice-selection-start =
    { $groups ->
        [one] Ausgewählte Wörter, 1 Gruppe.
       *[other] Ausgewählte Wörter, { $groups } Gruppen.
    }
cw-practice-no-document = Kein Dokument geöffnet. Öffnen Sie eines und starten Sie diese Übung neu.
cw-practice-few-words = Zu wenige Wörter zum Üben: { $count }, nötig sind { $needed }. Nur Wörter aus einfachen Buchstaben und Ziffern zählen.
cw-practice-set-aside = Der Übungsfortschritt war beschädigt. Er beginnt neu, die alte Datei bleibt als { $file } erhalten.
cw-practice-read-failed = Konnte den Übungsfortschritt nicht lesen: { $error } Die Übung dieser Sitzung wird nicht gespeichert.
cw-practice-save-failed = Konnte den Übungsfortschritt nicht speichern: { $error } Beenden Sie eine weitere Runde, um es erneut zu versuchen.
cw-practice-prompt-closed = Übung beendet: Die Eingabe wurde geschlossen.
cw-practice-idle = Übung beendet: { $minutes } Minuten nichts gegeben.
cw-char-colon = Doppelpunkt
cw-char-apostrophe = Apostroph
cw-char-hyphen = Bindestrich
cw-char-open-bracket = Klammer auf
cw-char-close-bracket = Klammer zu
cw-char-quote = Anführungszeichen
cw-char-plus = Plus
cw-char-at = At-Zeichen
cw-char-exclamation = Ausrufezeichen
cw-char-ampersand = Kaufmanns-Und
cw-char-semicolon = Semikolon
cw-char-underscore = Unterstrich
cw-char-dollar = Dollarzeichen
cw-char-prosign = Betriebszeichen

## Beta 7: the Morse code tree. $count and $lesson are numbers, $name a
## character's or place's name, $code a code in words (dah dit dah), $char
## a typed character, $a and $b two names.
cw-tree-title = Morsecode-Baum
cw-tree-open = Morsecode-Baum, { $count } Codes.
cw-tree-open-lesson = Morsecode-Baum, Lektion { $lesson }: { $count } gezeigt.
cw-tree-keys-1 = Klammertasten: dit und dah. Pfeil links: zurück.
cw-tree-keys-2 = Pos1: Start. Jedes Zeichen: finden.

cw-tree-keys-zoom = Bild auf, ab: zoomen. Ende: Ansicht.

cw-tree-keys-paddle = Beim Morsegeben mit Bild auf, ab zoomen.

cw-tree-size-whole = Ganzer Baum in der Ansicht.

cw-tree-size-whole-scrolls = Ganzer Baum, kleinste Größe. Er scrollt.

cw-tree-size-follow = Meiner Stelle folgen. Zoom { $percent } Prozent.

cw-tree-size-follow-largest = Stelle folgen. { $percent } Prozent, größte.

cw-tree-size-follow-smallest = Stelle folgen. { $percent } Prozent, kleinste.

cw-tree-size-zoom = Zoom { $percent } Prozent.

cw-tree-size-largest = Zoom { $percent } Prozent, der größte.

cw-tree-size-smallest = Zoom { $percent } Prozent, der kleinste.

cw-tree-button-zoom-in = Vergrößern

cw-tree-button-zoom-out = Verkleinern

cw-tree-button-whole = Ganzer Baum

cw-tree-button-follow = Meiner Stelle folgen
cw-tree-dit = dit
cw-tree-dah = dah
cw-tree-row-keying-off = Morsegeben: aus
cw-tree-row-keying-on = Morsegeben: ein
cw-tree-find-later = { $name } ist nicht in dieser Lektion.
cw-tree-practice-running = Beenden Sie zuerst die Übung mit Escape.
cw-tree-name-not-code = kein Code
cw-tree-node = { $name }. { $code }.
cw-tree-empty = Leer. { $code }.
cw-tree-later = Nicht in dieser Lektion. { $code }.
cw-tree-start = Start. Noch kein Code.
cw-tree-start-last = Start. Zuletzt gegeben: { $name }.
cw-tree-row-dit = Dit: { $name }
cw-tree-row-dah = Dah: { $name }
cw-tree-row-back = Zurück: { $name }
cw-tree-row-no-dit = Dit: kein Zweig
cw-tree-row-no-dah = Dah: kein Zweig
cw-tree-row-no-back = Zurück: keiner, das ist der Start
cw-tree-row-all = Zeigen: alle { $count } Codes
cw-tree-row-lesson = Zeigen: Lektion { $lesson }, { $count } Zeichen
cw-tree-name-empty = leer
cw-tree-name-start = der Start
cw-tree-name-later = nicht in dieser Lektion
cw-tree-name-exclamation = Ausruf
cw-tree-name-dollar = Dollar
cw-tree-or = { $a } oder { $b }
cw-tree-no-dit = Von hier kein dit.
cw-tree-no-dah = Von hier kein dah.
cw-tree-at-start = Schon am Start.
cw-tree-no-code = Kein Morsecode für { $char }.
cw-tree-not-code = Kein Code. { $code }.
cw-tree-not-code-long = Kein Code. { $count } Elemente.
cw-tree-all = Alle { $count } Codes gezeigt.
cw-tree-lesson = Lektion { $lesson } von { $total }: { $count } Zeichen gezeigt.
cw-tree-no-sound = Kein Ton für den Baum. Nur Wörter.
cw-tree-legend = Gepunktete Linie: dit. Durchgezogene Linie: dah.
cw-tree-drawing = Morsecode-Baum, Zeichnung
cw-tree-branch-dit = Dit-Zweig von { $name }.
cw-tree-branch-dah = Dah-Zweig von { $name }.

## Beta 7: "Set up a Morse key" and "Choose a Morse key input". Each row
## leads with what Enter does, and the device name comes last. $name is a
## MIDI input's name, or "NAME, k of n" for inputs of one name; $what is
## dit, dah, straight key or "note N".
cw-setup-row-press = Morsetaste jetzt drücken
cw-setup-row-wait = Warten: MIDI-Eingänge werden gelesen
cw-setup-row-again = Eingabetaste: erneut zuhören
cw-setup-row-uses = Eingabetaste nutzt: { $name }
cw-setup-row-uses-heard = Eingabetaste nutzt, gehört { $what }: { $name }
cw-setup-row-learns = Eingabetaste lernt { $what }: { $name }
cw-setup-row-opening = Wird geöffnet, warten: { $name }
cw-setup-row-tries = Eingabetaste versucht: { $name }
cw-setup-row-tries-again = Eingabetaste versucht erneut: { $name }
cw-setup-row-will-not = Lässt sich nicht öffnen: { $name }
cw-setup-row-not-connected = Nicht verbunden: { $name }
cw-setup-row-chosen = Gewählt. { $row }
cw-setup-row-midi-none = Keine MIDI-Eingänge verbunden
cw-setup-row-midi-unavailable = MIDI-Eingänge: hier nicht verfügbar
cw-setup-row-midi-failed = MIDI-Eingänge nicht auflistbar
cw-setup-row-keys = Tasten: { $keys }. Eingabetaste erklärt
cw-setup-row-keys-unavailable = Tastaturtasten: hier nicht verfügbar
cw-setup-row-keys-learn = Eingabetaste lernt Tasten, gehört { $key }
cw-setup-row-keys-already = Schon eine Morsetaste: { $key }
cw-setup-row-mouse-use = Eingabetaste nutzt die Maustasten
cw-setup-row-mouse-on = Maustasten geben schon
cw-setup-row-mouse-unavailable = Maustasten: hier nicht verfügbar
cw-setup-row-automatic = Eingabetaste: automatischer MIDI-Eingang
cw-setup-row-list = Eingabetaste: stattdessen aus Liste wählen
cw-setup-row-close = Eingabetaste: diese Liste schließen

# Beta 7, wave 4: shown after a key is saved; Left and Right change it.
cw-setup-row-speed = Gebetempo: { $wpm } Wörter pro Minute

cw-setup-speed-how = Pfeil links und rechts ändern das Gebetempo. Schließen, dann zum Probieren morsen.
cw-setup-learn-title = Punkt und Strich
cw-setup-learn-dit-wait = Punkt: jetzt diese Seite drücken
cw-setup-learn-dit = Punkt: { $what }
cw-setup-learn-dah-first = Strich: erst die Punktseite drücken
cw-setup-learn-dah-wait = Strich: drücken. Handtaste: Eingabetaste
cw-setup-learn-dah = Strich: { $what }
cw-setup-learn-save-none = Speichern: noch nichts gehört
cw-setup-learn-save-straight = Eingabetaste: als Handtaste speichern
cw-setup-learn-save-both = Eingabetaste: Punkt und Strich speichern
# The learn step for a MIDI input: the input is saved too.
cw-setup-learn-save-straight-input = Eingabetaste speichert Handtaste und Eingang: { $name }
cw-setup-learn-save-both-input = Eingabetaste speichert Punkt, Strich, Eingang: { $name }
cw-setup-learn-again = Eingabetaste: neu beginnen
cw-setup-learn-back = Eingabetaste: zurück zu den Eingängen
cw-setup-choose-find = Eingabetaste: meine Taste durch Drücken finden
cw-setup-choose-off = Eingabetaste: kein MIDI-Eingang
cw-setup-choose-input = Eingabetaste wählt: { $name }
cw-setup-choose-chosen = Gewählt: { $what }
cw-setup-choose-chosen-absent = Gewählt, nicht verbunden: { $name }
cw-setup-choose-reading = MIDI-Eingänge werden gelesen
cw-setup-choose-late = MIDI-Eingänge: noch keine Antwort
cw-setup-choose-keys = Tasten: { $keys }. Eingabetaste ändert
cw-setup-choose-mouse-on = Maustasten: an. Eingabetaste schaltet aus
cw-setup-choose-mouse-off = Maustasten: aus. Eingabetaste schaltet ein
## The chooser's "Chosen:" words for the two rows that name no input.
cw-setup-what-automatic = automatischer MIDI-Eingang
cw-setup-what-off = kein MIDI-Eingang
## $ways is the ways offered here, joined with commas.
cw-setup-intro = Morsetaste einrichten. Drücken Sie sie jetzt: { $ways }. Jeder Druck wird mit seiner Zeile genannt. Die Eingabetaste wirkt auf die fokussierte Zeile. Escape verlässt.
cw-setup-way-midi = eine MIDI-Taste
cw-setup-way-keys = eine Tastaturtaste
cw-setup-way-mouse = eine Maustaste
cw-setup-intro-none = Morsetaste einrichten. Hier ist keine Taste zu hören. Mit den Pfeiltasten zu einer Zeile, die Eingabetaste wirkt auf sie, Escape verlässt.
cw-setup-paused = CW-Morsegeben pausiert, solange die Einrichtung offen ist.
cw-setup-choose-intro = Morsetasten-Eingang wählen. Die Eingabetaste wirkt auf eine Zeile. Hier wird nichts geöffnet.
cw-setup-learn-intro-midi = Punkt und Strich. Drücken Sie die Punktseite, dann die Strichseite. Nur eine Seite: Eingabetaste. Eingang: { $name }.
cw-setup-learn-intro-keys = Punkt- und Strichtasten. Drücken Sie die Punkttaste, dann die Strichtaste. Nur eine Taste: Eingabetaste.
cw-setup-how = Drücken Sie Ihre Morsetaste. Pfeile bewegen. Die Eingabetaste wirkt auf die fokussierte Zeile. Escape verlässt.
cw-setup-learn-how = Drücken Sie die Punktseite, dann die Strichseite. Dann die Eingabetaste auf der Zeile Speichern.
cw-setup-prompt-first = Schließen Sie zuerst die Eingabe.
cw-setup-closed = Einrichtung geschlossen.
cw-setup-choose-closed = Eingabeliste geschlossen.
cw-setup-nothing-changed = Nichts geändert.
cw-setup-keying-on-again = CW-Morsegeben ist wieder an.
cw-setup-keying-off = CW-Morsegeben ist aus. { $key } schaltet es ein.
cw-setup-keying-off-no-key = CW-Morsegeben ist aus. Der Befehl CW-Morsegeben schaltet es ein.
cw-setup-keying-lost = CW-Morsegeben war an und konnte nicht neu starten. Es ist aus.
cw-setup-ready = Bereit. Drücken Sie jetzt Ihre Morsetaste.
cw-setup-not-opened-one = Ein Eingang nicht geöffnet. Die Eingabetaste auf seiner Zeile versucht es: { $name }.
cw-setup-not-opened-many = Noch nicht geöffnet: { $count } Eingänge. Die Eingabetaste auf einer solchen Zeile versucht es.
# $count is a number of seconds.
cw-setup-no-list = Keine Liste der MIDI-Eingänge in { $count } Sekunden. Die anderen Zeilen funktionieren weiter.
cw-setup-connected = Verbunden, Zeile { $row } von { $count }: { $name }.
cw-setup-disconnected = Getrennt: { $name }.
cw-setup-no-answer = Keine Antwort, kein Zuhören. Die Eingabetaste auf seiner Zeile versucht es erneut: { $name }.
cw-setup-trying = Wird geöffnet, bis zu { $seconds } Sekunden: { $name }.
cw-setup-still-opening = Wird noch geöffnet: { $name }.
cw-setup-try-listening = Hört jetzt zu. Drücken Sie Ihre Taste: { $name }.
cw-setup-try-no-answer = Keine Antwort in { $seconds } Sekunden. Ist es eingeschaltet? { $name }.
cw-setup-try-busy = Ein anderer Eingang wird noch geöffnet. Warten Sie, oder drücken Sie Escape.
cw-setup-will-not-open = Lässt sich nicht öffnen. Abziehen und wieder anstecken: { $name }.
cw-setup-not-connected = Nicht verbunden. Schließen Sie es an, dann erscheint es hier: { $name }.
cw-setup-gone = Nicht mehr verbunden. Nichts gespeichert: { $name }.
cw-setup-silence = In { $seconds } Sekunden nichts gehört. Zuhören beendet. Die Eingabetaste hört wieder zu.
cw-setup-listen-failed = MIDI-Zuhören fehlgeschlagen. Die anderen Zeilen funktionieren weiter.
cw-setup-heard-midi = Gehört { $what }, Zeile { $row } von { $count }: { $name }.
cw-setup-heard-key = Gehört Taste { $key }, Zeile { $row } von { $count }.
# $button is left mouse, right mouse or middle mouse.
cw-setup-heard-mouse = Gehört { $button }, Zeile { $row } von { $count }.
cw-setup-button-left = linke Maustaste
cw-setup-button-right = rechte Maustaste
cw-setup-button-middle = mittlere Maustaste
cw-setup-enter-uses = Die Eingabetaste nutzt sie.
cw-setup-enter-learns = Die Eingabetaste lernt sie.
cw-setup-what-dit = Punkt
cw-setup-what-dah = Strich
cw-setup-what-straight = Handtaste
cw-setup-what-note = Note { $note }
cw-setup-keys-cannot = Tastaturtasten können hier nicht geben. Nutzen Sie eine andere Zeile.
# A letter while setup has stopped listening.
cw-setup-not-listening = Hört gerade nicht zu. Die Eingabetaste auf Zeile 1 hört wieder zu.
# Two inputs share a name and textweaver cannot tell them apart.
cw-setup-twins = Zwei Eingänge haben diesen Namen. Nicht geöffnet: { $name }.
cw-setup-keys-how = Drücken Sie die Taste, die Morsetaste werden soll. Dann die Eingabetaste auf dieser Zeile.
cw-setup-keys-set = Tasten sind eingestellt: { $keys }. Nichts zu ändern.
cw-setup-mouse-set = Maustasten geben schon. Nichts zu ändern.
cw-setup-already-chosen = Schon gewählt. Nichts zu ändern.
cw-setup-learn-dit-heard = Punkt: { $what }. Drücken Sie jetzt die Strichseite.
cw-setup-learn-dah-heard = Strich: { $what }. Die Eingabetaste speichert beides.
cw-setup-learn-same = Wie der Punkt: { $what }. Drücken Sie die andere Seite.
cw-setup-learn-other-midi = Ignoriert: nicht von diesem Eingang.
cw-setup-learn-other-keys = Ignoriert: keine Tastaturtaste.
cw-setup-custom-kept = Eigene Tasten bleiben gespeichert.
cw-setup-saved-midi = Gespeichert: Morsetasten-Eingang { $name }.
cw-setup-saved-notes = Gespeichert: Punktnote { $dit }, Strichnote { $dah }, Eingang { $name }.
cw-setup-saved-straight-note = Gespeichert: Handtastennote { $note }, Eingang { $name }.
cw-setup-saved-keys = Gespeichert: Tasten. Punkt { $dit }, Strich { $dah }.
cw-setup-saved-straight-key = Gespeichert: Handtaste { $key }.
cw-setup-saved-mouse = Gespeichert: Maus-Morsegeben an. Linke Taste Punkt, rechte Strich, mittlere Handtaste.
cw-setup-saved-mouse-swapped = Gespeichert: Maus-Morsegeben an. Rechte Taste Punkt, linke Strich, mittlere Handtaste.
cw-setup-saved-automatic = Gespeichert: automatischer MIDI-Eingang. Ein bekannter Tastenadapter wird genutzt, sobald er verbunden ist.
# Said after a save failed part way, when every setting was put back.
cw-setup-saved-none = Nichts gespeichert. Die Einstellungen sind wie zuvor.
# Said after a save failed part way, when some could not be put back.
# $settings names each such setting, joined by a comma and a space.
cw-setup-saved-stayed = Nicht alles zurückgesetzt. Noch geändert: { $settings }.

# Practice by listening and by echo (beta 7).
cw-practice-mode-listen = Hören üben: erst hören, dann die Antwort hören.
cw-practice-mode-echo = Echo üben: hören, dann zurückgeben.
cw-practice-listen-start = Hören. Je Gruppe eine Pause, dann die Antwort.
cw-practice-listen-again = Noch einmal. Hören, Gruppe { $n } von { $groups }.
# $answer is the group, its characters named and spaced.
cw-practice-listen-answer = Antwort: { $answer }.
# A long answer, cut to fit one line.
cw-practice-listen-more = Antwort: { $answer } und mehr.
cw-practice-listen-hint = Hören. Eingabetaste wiederholt. Escape beendet.
cw-practice-listen-done =
    { $groups ->
        [one] Hörrunde beendet: { $groups } Gruppe.
       *[other] Hörrunde beendet: { $groups } Gruppen.
    }
cw-practice-listen-refused = Hören braucht eine sprechende Stimme. CW ist das Sprachmodul.
cw-practice-echo = Echo-Übung.
cw-practice-echo-keying-on = Echo-Übung: CW-Morsegeben ist für diese Runde an.
cw-practice-echo-group = Geben Sie das Gehörte. Gruppe { $n } von { $groups }.
cw-practice-echo-again = Noch einmal geben. Gruppe { $n } von { $groups }.
cw-practice-echo-refused = Echo braucht eine sprechende Stimme. CW ist das Sprachmodul.
# The character order, said when a round starts and as a progress row.
cw-practice-order-cwa = Reihenfolge: CW Academy.
cw-practice-order-custom = Reihenfolge: Ihre eigene.
cw-practice-order-dropped =
    { $count ->
        [one] Eigene Reihenfolge: { $count } Zeichen weggelassen.
       *[other] Eigene Reihenfolge: { $count } Zeichen weggelassen.
    }
cw-practice-order-fallback = Eigene Reihenfolge zu kurz. Die Reihenfolge von Learn CW Online wird verwendet.
# $names: the prosigns left out, as written (<SK>), joined by a comma.
cw-practice-order-prosigns =
    { $count ->
        [one] Eigene Reihenfolge: { $names } weggelassen. Es lässt sich noch nicht bewerten.
       *[other] Eigene Reihenfolge: { $names } weggelassen. Sie lassen sich noch nicht bewerten.
    }
# Choose the Koch lesson.
cw-practice-lesson-ask = Koch-Lektion, 1 bis { $total }:
cw-practice-lesson-set =
    { $count ->
        [one] Koch-Lektion { $lesson } von { $total }: { $count } Zeichen, neu: { $new }.
       *[other] Koch-Lektion { $lesson } von { $total }: { $count } Zeichen, neu: { $new }.
    }
cw-practice-lesson-invalid = Keine Lektion: Tippen Sie eine Zahl von 1 bis { $total }.
# The session reminder.
cw-practice-reminder =
    { $minutes ->
        [one] { $minutes } Minute Übung. Ein guter Moment zum Aufhören.
       *[other] { $minutes } Minuten Übung. Ein guter Moment zum Aufhören.
    }
# Practice progress, one row each.
cw-progress-none = Noch keine Übung. Probieren Sie die Koch-Übung.
cw-progress-lesson = Lektion: { $lesson } von { $total }.
# The newest character of the lesson, on a row of its own.
cw-progress-newest = Neu: { $new }.
cw-progress-mode-copy = Übungsart: Mitschreiben.
cw-progress-mode-send = Übungsart: Geben.
cw-progress-mode-listen = Übungsart: Hören.
cw-progress-mode-echo = Übungsart: Echo.
# $scores: up to three percentages, newest last, joined by a comma.
cw-progress-copy = Mitschreiben: { $scores } Prozent.
cw-progress-send = Geben: { $scores } Prozent.
cw-progress-missed-copy = Mitschreiben verfehlt: { $chars }.
cw-progress-missed-send = Geben verfehlt: { $chars }.
cw-progress-confused-copy =
    { $count ->
        [one] Verwechselt: { $sent } als { $answered }, { $count } Mal, Mitschreiben.
       *[other] Verwechselt: { $sent } als { $answered }, { $count } Mal, Mitschreiben.
    }
cw-progress-confused-send =
    { $count ->
        [one] Verwechselt: { $sent } als { $answered }, { $count } Mal, Geben.
       *[other] Verwechselt: { $sent } als { $answered }, { $count } Mal, Geben.
    }
# The same, without the count, when the row would pass 40 characters.
cw-progress-confused-copy-short = Verwechselt: { $sent } als { $answered }, Mitschreiben.
cw-progress-confused-send-short = Verwechselt: { $sent } als { $answered }, Geben.
cw-progress-today =
    { $minutes ->
        [one] Heute: { $minutes } Minute.
       *[other] Heute: { $minutes } Minuten.
    }
# Said once a run, when the code tree first opens.
cw-tree-map = Eine Karte zum Erkunden. Lernen Sie nach Gehör mit den Übungen.

## The Morse key comfort check (beta 7). $step is one of the step
## messages below; $what is one of the cw-comfort-what names.
cw-comfort-open = Komfortprüfung. { $step } Escape verlässt sie, nichts ändert sich.

cw-comfort-step-dits = Geben Sie zehnmal einen Punkt. Pause dazwischen.

cw-comfort-step-dahs = Geben Sie zehnmal einen Strich. Pause dazwischen.

cw-comfort-step-short = Drücken Sie zehnmal kurz. Pause dazwischen.

cw-comfort-step-long = Drücken Sie zehnmal lang, als Striche. Pause dazwischen.

cw-comfort-row-dits = Schritt 1 von 2: zehn Punkte

cw-comfort-row-dahs = Schritt 2 von 2: zehn Striche

cw-comfort-row-short = Schritt 1 von 2: zehn kurze Drücke

cw-comfort-row-long = Schritt 2 von 2: zehn lange Drücke

cw-comfort-row-count = Bisherige Drücke: { $count }

cw-comfort-row-next = Eingabetaste: jetzt zum nächsten Schritt

cw-comfort-row-finish = Eingabetaste: beenden und Ergebnisse lesen

cw-comfort-row-leave = Eingabetaste: verlassen, nichts ändert sich

# Said once a step, at five presses.
cw-comfort-count =
    { $count ->
        [one] { $count } Druck.
       *[other] { $count } Drücke.
    }

cw-comfort-keying-failed = Das Morsegeben startete nicht. Keine Komfortprüfung.

cw-comfort-keying-off = Morsegeben ausgeschaltet. Komfortprüfung geschlossen.

cw-comfort-left = Komfortprüfung verlassen. Nichts geändert.

cw-comfort-closed = Komfortprüfung geschlossen.

cw-comfort-closed-nothing = Komfortprüfung geschlossen. Nichts geändert.

cw-comfort-done =
    { $count ->
        [0] Ergebnisse bereit. Keine Änderung vorgeschlagen.
        [one] Ergebnisse bereit. 1 Vorschlag.
       *[other] Ergebnisse bereit. { $count } Vorschläge.
    }

cw-comfort-what-dits = Punkte

cw-comfort-what-dahs = Striche

cw-comfort-what-short = Kurze Drücke

cw-comfort-what-long = Lange Drücke

cw-comfort-too-few = { $what }: zu wenig zum Messen.

cw-comfort-uneven = { $what }: zu ungleichmäßig zum Auswerten.

cw-comfort-times = { $what }: typisch { $typical } Millisekunden. Kürzester { $shortest }.

cw-comfort-instant = { $what }: sofort. Die Taste sendet Drücken und Loslassen zugleich.

cw-comfort-paddles-only = Funktioniert als Paddle, nicht als Handtaste.

cw-comfort-no-key = Keine Morsetaste eingerichtet. Richten Sie zuerst eine Morsetaste ein.

cw-comfort-one-each = { $what }: ein Element je Druck. Gut.

cw-comfort-overran = { $what }: { $n } von { $count } Drücken sendeten 2 oder mehr.

cw-comfort-dit-length = Punktlänge: { $ms } Millisekunden. Etwa { $wpm } Wörter pro Minute.

cw-comfort-dah-ratio = Strichlänge: { $ratio } mal ein Punkt.

cw-comfort-bounce = Prellen: bis zu { $ms } Millisekunden.

cw-comfort-no-bounce = Prellen: keines gesehen.

cw-comfort-none-suggested = Keine Änderung vorgeschlagen.

cw-comfort-offer-speed = Gebetempo { $value } Wörter pro Minute. Jetzt { $now }. Eingabetaste setzt es.

cw-comfort-offer-pause = Wiederholpause auf { $value } Millisekunden. Jetzt { $now }. Eingabetaste setzt sie.

cw-comfort-offer-dah = Strichlänge auf { $value } Punkte. Jetzt { $now }. Eingabetaste setzt sie.

cw-comfort-offer-filter = Kontaktfilter auf { $value } Millisekunden. Jetzt { $now }. Eingabetaste setzt ihn.

# A change in words, inside the rows below.
cw-comfort-change-speed = Gebetempo { $value } Wörter pro Minute

cw-comfort-change-pause = Wiederholpause { $value } Millisekunden

cw-comfort-change-dah = Strichlänge { $value } Punkte

cw-comfort-change-filter = Kontaktfilter { $value } Millisekunden

cw-comfort-row-set = Gesetzt: { $change }.

cw-comfort-already-set = Schon gesetzt: { $change }.

cw-comfort-row-all =
    { $count ->
        [one] Alle anwenden: 1 Änderung. { $changes }. Eingabetaste setzt sie.
       *[other] Alle anwenden: { $count } Änderungen. { $changes }. Eingabetaste setzt sie.
    }

cw-comfort-row-all-done = Alle anwenden: nichts mehr zu setzen

cw-comfort-row-close = Eingabetaste: Komfortprüfung schließen

## "Press any key" in the key setup (beta 7). $key is a key's name in
## words: "Left Control", "Volume up", "F13".
cw-setup-any-row-dit = Eingabetaste: beliebige Taste für den Punkt drücken

cw-setup-any-row-dah = Eingabetaste: beliebige Taste für den Strich drücken

cw-setup-any-row-listening = Warte auf eine Taste. Escape stoppt

cw-setup-any-row-uses-dit = Eingabetaste nutzt { $key } als Punkt

cw-setup-any-row-uses-dah = Eingabetaste nutzt { $key } als Strich

# $warning is one of the cw-setup-any-warn messages, kept on the row.
cw-setup-any-row-uses-dit-warn = Eingabetaste nutzt { $key } als Punkt. { $warning }

cw-setup-any-row-uses-dah-warn = Eingabetaste nutzt { $key } als Strich. { $warning }

cw-setup-any-press-dit = Drücken Sie die Taste für den Punkt. Escape stoppt.

cw-setup-any-press-dah = Drücken Sie die Taste für den Strich. Escape stoppt.

cw-setup-any-heard = { $key } gehört. Eingabetaste nutzt sie.

# $warning is one of the cw-setup-any-warn messages.
cw-setup-any-heard-warn = { $key } gehört. { $warning } Eingabetaste nutzt sie.

cw-setup-any-warn-volume = Sie ändert auch die Lautstärke.

cw-setup-any-warn-media = Sie steuert auch, was gerade spielt.

cw-setup-any-warn-print-screen = Sie kann auch den Bildschirm aufnehmen.

cw-setup-any-warn-control = Sie hält auch einen Screenreader vom Sprechen ab.

cw-setup-any-confirm = { $key } gehört, die auch Listen nutzen. Drücken Sie sie noch einmal, um sie zu nutzen, oder eine andere Taste.

cw-setup-any-refused = { $key } kann keine Morsetaste sein. Drücken Sie eine andere oder Escape.

cw-setup-any-unknown = Diese Taste hat keinen Namen, daher kann sie nicht morsen. Drücken Sie eine andere oder Escape.

cw-setup-any-stopped = Zuhören beendet. Keine Taste gewählt.

# After a Morse key is saved in the setup.
cw-setup-comfort-hint = Probieren Sie als Nächstes die Komfortprüfung der Morsetaste. Sie passt das Morsegeben an Ihre Hand an, unter Extras, Morsecode.

# Tap keying (beta 8): keys that send press and release together.
cw-tap-dropped =
    { $count ->
        [one] Tipp-Warteschlange voll. 1 verloren.
       *[other] Tipp-Warteschlange voll. { $count } verloren.
    }
cw-tap-hold-suits = Halten passt wohl besser zur Taste.
cw-tap-terminal-only = Hier geben nur Tipptasten: Dieses Terminal meldet kein Loslassen von Tasten. Nutzen Sie für die anderen Maustasten oder eine MIDI-Taste.
cw-setup-any-warn-arrows = Beim Morsegeben bewegt sie nicht mehr. Listen und Text bleiben stehen. { $key } schaltet das Morsegeben aus.
cw-setup-any-warn-pages = Beim Morsegeben blättert sie nicht mehr. Die Zoom-Schaltflächen des Codebaums zoomen weiter. { $key } schaltet das Morsegeben aus.
cw-setup-tap-ask = Tippgeben. Sendet diese Taste Drücken und Loslassen zugleich, wie viele Seitenwender? Die nächsten Zeilen antworten.
cw-setup-tap-row-check = Für mich prüfen
cw-setup-tap-row-checking = Prüfung: einmal nach dem anderen
cw-setup-tap-row-yes = Ja, Tippgeben nutzen: Eingabetaste speichert
cw-setup-tap-row-no = Nein: Eingabetaste speichert als gehaltene Tasten
cw-setup-tap-check-press = Drücken Sie die Taste { $count } Mal. Einmal nach dem anderen.
cw-setup-tap-found-instant = Sofort. Tippgeben ist eingeschaltet.
cw-setup-tap-found-holds = Taste meldet Halten. Halten bleibt.
cw-setup-tap-straight-refused = Abgelehnt: Handtaste kann nicht tippen.
cw-setup-saved-tap-keys = Gespeichert: Tipptasten. Punkt { $dit }, Strich { $dah }.
cw-comfort-offer-tap-dit = Tippgeben für diese Taste einschalten. Punkttaste; Eingabetaste setzt es.
cw-comfort-offer-tap-dah = Tippgeben für diese Taste einschalten. Strichtaste; Eingabetaste setzt es.
cw-comfort-change-tap-dit = Tippgeben für die Punkttaste
cw-comfort-change-tap-dah = Tippgeben für die Strichtaste
