### Book catalogs (OPDS) and reading position sync (KOSync), beta 7.

## The settings section, and the Tools submenu.
section-catalogs = Kataloge

menu-catalogs = Kataloge

## Until each command is built, and in a version without catalogs.
catalogs-not-ready = Buchkataloge sind noch nicht gebaut; sie kommen in einer späteren Version.

position-sync-not-ready = Positionssync ist noch nicht gebaut; er kommt in einer späteren Version.

catalogs-not-in-build = Buchkataloge fehlen in dieser Version. Nehmen Sie ein Release-Paket.

position-sync-not-in-build = Positionssync fehlt in dieser Version. Nehmen Sie ein Release-Paket.

## Why a request failed: the fixed sentences $reason is chosen from.
catalog-reason-no-network = Keine Netzwerkverbindung.

catalog-reason-timeout = Keine Antwort rechtzeitig.

catalog-reason-name-not-found = Sein Hostname wurde nicht gefunden.

catalog-reason-refused = Die Verbindung wurde abgelehnt.

catalog-reason-closed = Die Verbindung wurde zu früh beendet.

catalog-reason-server-fault = Der Server meldete einen eigenen Fehler.

catalog-reason-not-there = Die Seite ist nicht da.

catalog-reason-redirects = Zu oft weitergeleitet.

catalog-reason-unreadable = Seine Antwort war nicht lesbar.

catalog-reason-too-large = Seine Antwort überschritt die Größengrenze.

catalog-reason-stalled = Die Übertragung hing fest.

catalog-reason-not-saved = Die Datei konnte auf diesem Computer nicht gespeichert werden.

catalog-reason-certificate-expired = Das Zertifikat ist abgelaufen.

catalog-reason-certificate-unknown = Das Zertifikat stammt von einem unbekannten Aussteller.

catalog-reason-certificate-host = Das Zertifikat nennt einen anderen Host.

catalog-reason-other = Die Anfrage schlug aus anderem Grund fehl.

## The servers list: empty, it says what it is and what to do next, in
## two lines.
catalog-no-server = Kein Server gespeichert. Fügen Sie einen unter Extras, Kataloge hinzu.

catalog-servers-empty-hint = Fügen Sie hier einen Server oder bekannten Katalog hinzu.

catalog-signed-in = Angemeldet als { $user }.

catalog-server-unknown = Kein gespeicherter Server namens { $server }. Prüfen Sie die Liste unter Extras, Kataloge.

catalog-switched = Zu { $server } gewechselt.

## The server form, its file, and forgetting.
catalog-saved = { $server } gespeichert.

catalog-save-untested = { $server } ohne funktionierenden Test speichern? y oder n

catalog-test-passed = { $server } antwortet: { $title }.

catalog-name-taken = { $server } ist schon gespeichert. Wählen Sie einen anderen Namen.

catalog-address-bad = Keine Webadresse. Geben Sie eine ein, die mit https beginnt.

catalog-address-missing = Keine Adresse eingegeben. Geben Sie eine Katalogadresse, eine Sync-Adresse oder beide ein.

catalog-secret-address-kept = Adresse geheim gehalten, für { $server }. Sie liegt im Anmeldeinformationsspeicher.

catalog-keep-password-ask = Das gespeicherte Passwort behalten? y oder n. Die Katalogadresse von { $server } liegt jetzt bei { $host }; Nein vergisst das Passwort.

position-sync-keep-password-ask = Das gespeicherte Passwort für den Sync nutzen? y oder n. Die Sync-Adresse von { $server } liegt jetzt bei { $host }; Nein vergisst das gespeicherte Sync-Passwort.

position-sync-keep-catalog-ask = Das gespeicherte Passwort für den Sync nutzen? y oder n. Die Sync-Adresse von { $server } liegt jetzt bei { $host }; Ja sendet dorthin einen aus dem Katalogpasswort gebildeten Schlüssel.

position-sync-keep-moved-catalog-ask = Das gespeicherte Passwort für den Sync nutzen? y oder n. Die Sync-Adresse von { $server } ist nach { $host } umgezogen; Ja sendet dorthin einen aus dem Katalogpasswort gebildeten Schlüssel. Nein hält es zurück und löscht nichts.

catalog-keep-moved-ask = Das gespeicherte Passwort behalten? y oder n. Die Katalogadresse von { $server } ist nach { $host } umgezogen; Nein hält das Passwort zurück und löscht nichts.

position-sync-keep-moved-ask = Das gespeicherte Passwort für den Sync nutzen? y oder n. Die Sync-Adresse von { $server } ist nach { $host } umgezogen; Nein hält es zurück und löscht nichts.

catalog-keep-held = Zurückgehalten: nichts geht an { $host } für { $server }. Bearbeiten Sie den Server oder vergessen Sie sein gespeichertes Passwort, um weiterzumachen.

position-sync-own-password = Der Sync fragt nach einem eigenen Passwort: das des Katalogs bleibt beim Katalog von { $server }.

position-sync-same-login-ask = Das Katalogpasswort auch an den Sync senden? y oder n. Der Positionssync bei { $host } erhält einen daraus gebildeten Schlüssel.

catalog-secret-unreadable = Nicht gespeichert: die gehaltene Adresse von { $server } ließ sich nicht aus dem Anmeldeinformationsspeicher lesen. Entsperren Sie ihn oder geben Sie die Adresse neu ein.

catalog-store-unanswered = Gestoppt: der Anmeldeinformationsspeicher antwortete nicht für { $server }. Nichts wurde gesendet; entsperren Sie ihn und versuchen Sie es erneut.

position-sync-refused-catalog-kept = Der Sync lehnte das Passwort ab: { $server }. Der Katalog nahm es an und behält es. Der Sync fragt jetzt nach einem eigenen.

catalog-saved-without-password = { $server } ohne Passwort gespeichert: der Server lehnte es ab.

catalog-plain-http-ask = Ohne Verschlüsselung anmelden? y oder n. Das Passwort für { $server } geht als Klartext durchs Netz.

catalog-plain-http-key-ask = Den Schlüssel ohne Verschlüsselung senden? y oder n. Der Schlüssel in der Adresse von { $server } geht als Klartext durchs Netz.

position-sync-plain-http-ask = Ohne Verschlüsselung beim Sync anmelden? y oder n. Der gesendete Schlüssel kann das Passwort verraten.

catalog-private-link-ask = Einem Link ins eigene Netzwerk folgen? y oder n. { $host } ist eine private Adresse.

catalog-forget-ask = { $server } vergessen? y oder n. Seine Bücher bleiben, wo sie sind.

catalog-forgotten = { $server } vergessen. Seine Bücher bleiben in { $folder }.

catalog-password-forgotten = Das gespeicherte Passwort für { $server } vergessen.

catalog-password-not-saved = Kein Passwort für { $server } gespeichert.

catalog-signed-out = Von { $server } abgemeldet.

catalog-signed-out-saved-unused = Von { $server } abgemeldet. Sein gespeichertes Passwort wird nicht mehr genutzt, bis textweaver schließt oder Sie es neu eingeben.

catalog-password-not-removed = Nicht entfernt: der Anmeldeinformationsspeicher behielt ein Passwort von { $server }. Entsperren Sie den Speicher und nehmen Sie dann Gespeichertes Passwort vergessen.

catalog-forgotten-secret-kept = Nicht alles entfernt: der Anmeldeinformationsspeicher behielt ein Geheimnis von { $server }. Entfernen Sie es mit der Anmeldeinformationsverwaltung des Systems.

catalog-add-not-cleared = Nicht hinzugefügt: ein altes Geheimnis unter dem Namen { $server } ließ sich nicht entfernen. Entsperren Sie den Anmeldeinformationsspeicher und speichern Sie erneut.

catalog-secret-session-only = Nur bis zum Schließen von textweaver gehalten: der Anmeldeinformationsspeicher lehnte ein Geheimnis von { $server } ab. Bearbeiten Sie den Server und speichern Sie erneut, um es zu behalten.

prompt-catalog-password = Passwort für { $server }, Eingabetaste bricht ab

prompt-catalog-sync-password = Sync-Passwort, { $server }, Eingabetaste bricht ab

catalog-password-empty = Kein Passwort eingegeben, daher wird keines gesendet. Wenn der Server eines will, genügt vielleicht ein beliebiges Wort.

catalog-password-no-store = Kein Anmeldeinformationsspeicher hier: das Passwort für { $server } wird nur bis zum Schließen von textweaver gehalten.

catalog-exported = Serverdatei gespeichert: { $file }. Sie enthält { $server } ohne sein Passwort.

catalog-exported-without-key = Adresse aus der Datei weggelassen: sie enthält einen Schlüssel. Geben Sie sie nach dem Hinzufügen der Datei neu ein.

catalog-imported = { $server } aus der Datei hinzugefügt. Geben Sie sein Passwort zum Anmelden ein.

catalog-import-bad = Keine Serverdatei: { $file }. Wählen Sie eine mit Server als Datei speichern erstellte Datei.

catalog-import-secret-refused = Weggelassen, da eine Datei nie Geheimnisse enthält: { $keys }.

catalog-import-left-out = Aus der Datei weggelassen: { $keys }.

catalog-export-failed = Serverdatei nicht gespeichert. Prüfen Sie den Ordner und versuchen Sie es erneut.

catalog-not-signed-in = Nicht bei { $server } angemeldet: für diese Sitzung wird kein Passwort gehalten.

catalog-server-row = { $server }, { $host }

prompt-catalog-server = Katalogserver

prompt-catalog-password-any = Katalogserver-Passwort, Eingabetaste bricht ab

prompt-save-catalog-server-file = Server als Datei speichern unter

prompt-open-catalog-server-file = Hinzuzufügende Katalogserver-Datei

chooser-catalog-server-files = Katalogserver-Dateien

## Choosing a saved server for a command.
catalog-pick-edit = Welchen Server bearbeiten?

catalog-pick-forget = Welchen Server vergessen?

catalog-pick-export = Welchen Server als Datei speichern?

catalog-pick-forget-password = Das Passwort welches Servers vergessen?

catalog-pick-sign-out = Von welchem Server abmelden?

## The starter list: known catalogs. Each help row says what to type;
## nothing is saved or contacted until its form is saved.
catalog-known-title = Bekannte Kataloge

catalog-known-gutenberg = Project Gutenberg: freie Klassiker, kein Konto. Sein älterer XML-Katalog endet 2027.

catalog-known-standard-ebooks = Standard Ebooks: freie Klassiker. Förderer melden sich mit ihrer E-Mail-Adresse und einem beliebigen Wort als Passwort an.

catalog-known-calibre = Calibre-Inhaltsserver: Host eingeben; Port 8080, Pfad /opds.

catalog-known-calibre-web = Calibre-Web: Host eingeben; Port 8083, Pfad /opds.

catalog-known-kavita = Kavita: Host und Ihren OPDS-Schlüssel aus seinen Benutzereinstellungen eingeben.

catalog-known-komga = Komga: Host eingeben; Port 25600, Pfad /opds/v1.2/catalog.

catalog-known-files = Buchdateien auf einem Webserver: seine Adresse eingeben.

catalog-known-fill = Setzen Sie den Host an die Stelle von HOST. Er steht in der Katalogadresse.

## The server form: its introduction, fields and choices. Each field is
## said as its label, then its value.
catalog-form-intro-new = Server hinzufügen. Tab wechselt zwischen Feldern, die Eingabetaste testet und speichert, Escape bricht ab.

catalog-form-intro-known = { $server } hinzufügen. Tab wechselt zwischen Feldern, die Eingabetaste testet und speichert, Escape bricht ab.

catalog-form-intro-file = Server aus { $file }. Prüfen Sie ihn; die Eingabetaste testet und speichert, Escape bricht ab.

catalog-form-intro-edit = { $server } bearbeiten. Tab wechselt zwischen Feldern, die Eingabetaste testet und speichert, Escape bricht ab.

catalog-form-cancelled = Abgebrochen. Kein Server wurde gespeichert.

catalog-form-cancelled-edit = Abgebrochen. { $server } ist unverändert.

catalog-form-name = Name

catalog-form-catalog = Katalogadresse

catalog-form-user = Benutzername

catalog-form-password = Passwort

catalog-form-remember = Passwort merken

catalog-form-check-new = Still nach neuen Büchern sehen

catalog-form-sync = Adresse des Positionssyncs

catalog-form-same-login = Sync nutzt dieselbe Anmeldung

catalog-form-sync-user = Sync-Benutzername

catalog-form-sync-password = Sync-Passwort

catalog-form-more = Weitere Einstellungen

catalog-form-ca-file = Zertifikatsdatei

catalog-form-folder = Download-Ordner

catalog-form-gap = Wartezeit zwischen Anfragen, in Millisekunden

catalog-form-prefer-json = Das neuere Katalogformat bevorzugen

catalog-form-search-all = In Alle Kataloge durchsuchen einbeziehen

catalog-form-sync-match = Bücher für den Sync zuordnen nach

catalog-form-sync-direction = Sync-Richtung

catalog-form-send-titles = Buchtitel an den Sync senden

catalog-form-sync-basic = Sync-Passwort als Basic senden

catalog-form-plain-http = Ohne Verschlüsselung anmelden, Katalog

catalog-form-sync-plain-http = Ohne Verschlüsselung anmelden, Sync

catalog-form-home = Im eigenen Netzwerk, Katalog

catalog-form-sync-home = Im eigenen Netzwerk, Sync

catalog-form-digest = Digest-Anmeldung gemerkt, Katalog

catalog-form-sync-digest = Digest-Anmeldung gemerkt, Sync

catalog-form-on = an

catalog-form-off = aus

catalog-form-match-content = Inhalt

catalog-form-match-file-name = Dateiname

catalog-form-direction-both = in beide Richtungen

catalog-form-direction-receive = nur empfangen

catalog-form-direction-send = nur senden

catalog-form-password-saved = gespeichert; leer gelassen bleibt es erhalten

catalog-form-address-kept = geheim gehalten; leer gelassen bleibt sie erhalten

catalog-form-name-needed = Name nötig. Geben Sie dem Server einen Namen.

catalog-form-name-long = Name zu lang. Nehmen Sie höchstens 120 Zeichen.

catalog-form-address-key = { $host }, enthält einen Schlüssel

catalog-form-consents-off = Für die neue Adresse ausgeschaltet: { $what }. Bearbeiten Sie den Server, um sie wieder einzuschalten.

catalog-address-too-long = Adresse zu lang. Nehmen Sie höchstens 1024 Zeichen.

catalog-form-user-bad = Benutzername nicht verwendbar: er enthält ein Steuerzeichen.

catalog-form-password-bad = Passwort nicht verwendbar: höchstens 1024 Zeichen und keine Steuerzeichen.

catalog-form-sync-user-bad = Sync-Benutzername nicht verwendbar: kein Doppelpunkt und keine verborgenen Zeichen.

catalog-form-ca-file-missing = Zertifikatsdatei nicht gefunden. Geben Sie den Pfad einer PEM-Datei ein oder lassen Sie das Feld leer.

catalog-form-folder-bad = Download-Ordner nicht verwendbar. Geben Sie einen vollständigen Pfad ab einem Laufwerk oder einer Freigabe ein, oder lassen Sie das Feld leer.

catalog-form-folder-root = Der Download-Ordner ist ein ganzes Laufwerk. Geben Sie einen Ordner darin ein oder lassen Sie das Feld leer.

catalog-form-folder-bad-name = Name des Download-Ordners nicht verwendbar. Windows kann einen Teil davon nicht behalten, oder er ist zu lang.

catalog-form-gap-bad = Wartezeit nicht verwendbar. Geben Sie 0 bis 60000 Millisekunden ein.

catalog-address-doubled = Zwei Schemata in der Adresse. Geben Sie https:// einmal ein, dann den Host.

catalog-address-placeholder = Host noch nicht eingegeben. Geben Sie den Host des Servers an die Stelle von HOST ein und Ihren Schlüssel an die Stelle von KEY.

catalog-address-key-unsafe = Schlüssel nicht am Ende der Adresse. Nehmen Sie stattdessen Benutzername und Passwort des Servers, oder eine Adresse mit dem Schlüssel am Ende.

## Testing the server as the form is saved.
catalog-testing = { $server } wird getestet. Escape stoppt.

catalog-home-ask = Steht dieser Server in Ihrem eigenen Netzwerk? y oder n. { $host } ist eine private Adresse.

catalog-try-http-ask = { $host } ohne Verschlüsselung versuchen? y oder n. Es gab keine verschlüsselte Antwort.

catalog-test-not-catalog = Kein Katalog: { $server } sendete etwas anderes. Prüfen Sie die Adresse.

catalog-test-password-needed = { $server } braucht ein Passwort. Geben Sie Benutzername und Passwort ein.

catalog-test-weaker-sign-in = Schwächere Anmeldung abgelehnt: { $server } nutzte vorher Digest und verlangt jetzt Basic. Wenn sich der Server geändert hat, schalten Sie Digest gemerkt unter Weitere Einstellungen aus.

catalog-test-private-link = Private Adresse abgelehnt: { $host } liegt in Ihrem eigenen Netzwerk.

catalog-test-refused = Test von textweaver gestoppt: { $server } antwortete auf eine Weise, der es nicht folgt. Prüfen Sie die Adresse.

## Connecting.
catalog-loading = { $server } wird geladen.

catalog-offline = Kein Netzwerk. Nichts wurde geholt.

catalog-stopped = Gestoppt.

catalog-sign-in-refused = Anmeldung von { $server } abgelehnt. Prüfen Sie Benutzername und Passwort mit Server bearbeiten.

catalog-unreachable = Keine Antwort von { $server }: { $reason } Prüfen Sie die Adresse oder versuchen Sie es später erneut.

catalog-not-a-catalog = Kein Katalog: { $server } sendete eine Webseite. Prüfen Sie die Adresse mit Server bearbeiten.

catalog-not-a-catalog-other = Kein Katalog und keine Webseite: { $server } sendete { $kind }. Prüfen Sie die Adresse mit Server bearbeiten.

catalog-certificate-bad = Zertifikat von { $server } nicht vertrauenswürdig: { $reason } Legen Sie seine Zertifikatsdatei mit Server bearbeiten fest.

catalog-wait-asked = { $server } bat zu warten. Neuer Versuch in { $seconds } Sekunden.

catalog-redirect-refused = Weiterleitung abgelehnt: { $server } führte zu einer unverschlüsselten Adresse. Prüfen Sie die Adresse mit Server bearbeiten.

catalog-library-sign-in = Bibliotheksanmeldung noch nicht unterstützt: { $server } nutzt eine, die textweaver nicht hat. Nehmen Sie seine eigene Webseite oder App.

catalog-digest-unsupported = Anmeldeform nicht unterstützt: { $server } verlangt eine Digest-Art, die textweaver nicht hat. Prüfen Sie die Anmeldeeinstellungen des Servers.

catalog-other-host-sign-in = Buch auf einem anderen Server: er verlangt eine eigene Anmeldung. Holen Sie es mit Webseite öffnen dorthin.

## Browsing and search.
catalog-level-entered =
    { $title }, { $count ->
        [one] 1 Eintrag
       *[other] { $count } Einträge
    }.

catalog-level-empty = Leer: { $title } listet nichts.

catalog-more-loading = Mehr von { $title } wird geladen.

catalog-search-results =
    { $count ->
        [one] 1 Buch gefunden
       *[other] { $count } Bücher gefunden
    } für { $words }.

catalog-search-none = Keine Bücher für { $words } gefunden. Versuchen Sie weniger Wörter.

catalog-search-all-none = Kein Katalog fand Bücher für { $words }.

catalog-search-not-offered = Keine Suche in { $server }. Stöbern Sie stattdessen in seinen Ebenen.

catalog-search-all-skipped = { $server } übersprungen: { $reason } Die anderen Kataloge sind aufgelistet.

catalog-no-web-page = Keine Webseite für diesen Eintrag. Sein Katalog hat auch keine.

catalog-no-reload = Nichts neu zu laden. Öffnen Sie zuerst einen Katalog.

prompt-catalog-search = { $server } durchsuchen nach, Eingabetaste bricht ab

prompt-catalog-search-all = Alle Kataloge durchsuchen nach, Eingabetaste bricht ab

## A book's actions: protected, borrowed and sold titles, and formats.
catalog-book-protected = Geschützt: { $title } ist hier nicht lesbar. Leihen oder kaufen Sie es mit Webseite öffnen.

catalog-book-borrow = Nur im Web ausleihbar: { $title }. Nutzen Sie Webseite öffnen.

catalog-book-buy = Nur im Web zu kaufen: { $title }. Nutzen Sie Webseite öffnen.

catalog-unreadable-format-ask = Die { $format }-Datei trotzdem speichern? y oder n. textweaver kann sie nicht öffnen.

catalog-comic-pages = Comic in Seiten: textweaver liest sie nicht. Wählen Sie ein anderes Format oder nutzen Sie Webseite öffnen.

## Downloads.
catalog-download-started = { $title } wird geladen.

catalog-download-progress = { $percent } Prozent, { $title }.

catalog-download-done = { $title } nach { $folder } geladen.

catalog-download-failed = Download fehlgeschlagen für { $title }: { $reason } Versuchen Sie es erneut unter Downloads.

catalog-download-too-large = Zu groß zum Laden: { $title }. Es hat { $size } Megabyte; erhöhen Sie den größten Download in den Katalogeinstellungen.

catalog-download-large-ask = { $size } Megabyte laden? y oder n. { $title } hat über 500 Megabyte.

catalog-plain-download-ask = Unverschlüsselter Link: { $title }? y oder n. Von { $host }; keine Anmeldung wird gesendet.

catalog-download-not-a-book = Kein Buch: { $title } kam als { $kind }. Nichts wurde gespeichert.

catalog-download-mismatch-ask = { $title } trotzdem behalten? y oder n. Es ist nicht die { $format }-Datei, die es zu sein vorgab.

catalog-download-queued = Wartet in Downloads: { $title }.

catalog-downloads-empty = Noch keine Downloads. Wählen Sie ein Buch, dann Laden und lesen.

catalog-downloads-waiting =
    { $count ->
        [one] 1 Download wartet
       *[other] { $count } Downloads warten
    } seit dem letzten Mal. Starten Sie sie unter Downloads.

catalog-download-cancel-ask = Den Download von { $title } abbrechen? y oder n

catalog-download-running-ask = Das Laden von { $title } stoppen und schließen? y oder n. Wartende Downloads bleiben für das nächste Mal.

catalog-download-newer = Neuere Kopie von { $title } in { $server }.

catalog-download-exists = Schon geladen: { $title }. Wird geöffnet.

## Checking quietly for new books.
catalog-check-ask =
    { $server } von selbst kontaktieren? y oder n. textweaver sieht dann ohne Tastendruck dort nach neuen Büchern, höchstens eine Anfrage alle { $hours ->
        [one] Stunde
       *[other] { $hours } Stunden
    }.

catalog-check-first = Erste Prüfung von { $server } fertig. Sie merkt sich nur; spätere Prüfungen melden neue Bücher.

catalog-new-books =
    { $count ->
        [one] 1 neues Buch
       *[other] { $count } neue Bücher
    } in { $server }.

catalog-new-books-none = Keine neuen Bücher in { $server }.

catalog-newer-copies =
    { $count ->
        [one] 1 neuere Kopie
       *[other] { $count } neuere Kopien
    } in { $server }. Laden Sie sie aus ihrer Zeile.

catalog-shelves-changed =
    { $count ->
        [one] 1 Regal
       *[other] { $count } Regale
    } in { $server } geändert.

catalog-check-needs-password = Stille Prüfung für { $server } übersprungen: kein gespeichertes Passwort in Gebrauch. Melden Sie sich von Hand an oder speichern Sie eines mit Server bearbeiten.

catalog-check-asks-each-time = Stille Prüfung für { $server } übersprungen: er fragt jedes Mal nach dem Passwort.

catalog-check-stopped = Stille Prüfungen für { $server } gestoppt: sein Passwort wurde abgelehnt. Melden Sie sich von Hand an, um sie neu zu starten.

catalog-check-unavailable = Keine stille Prüfung für { $server }: er ist nur für Menschen gedacht. Stöbern Sie stattdessen in Kataloge.

catalog-check-unreachable = { $server } ist nicht erreichbar. Die stille Prüfung versucht es später erneut.

catalog-check-skipped = Stille Prüfung für { $server } übersprungen. Öffnen Sie ihn in Kataloge, um den Grund zu sehen.

catalog-check-declined = Stille Prüfung für { $server } aus.

catalog-check-now-started =
    { $count ->
        [one] 1 Katalog wird auf neue Bücher geprüft.
       *[other] { $count } Kataloge werden auf neue Bücher geprüft.
    }

catalog-check-now-done =
    { $count ->
        [one] 1 Katalog geprüft.
       *[other] { $count } Kataloge geprüft.
    }

catalog-check-now-none = Jetzt konnte kein Katalog geprüft werden.

catalog-check-now-skipped =
    { $count ->
        [one] 1 übersprungen
       *[other] { $count } übersprungen
    }: { $reason ->
        [each-time] fragt jedes Mal nach dem Passwort
        [password] kein gespeichertes Passwort in Gebrauch
        [people] nur für Menschen gedacht
        [address] seine Adresse hat sich geändert
        [stopped] sein Passwort wurde abgelehnt
        [plain] Anmeldung über unverschlüsseltes HTTP nicht erlaubt
       *[other] jetzt nicht bereit
    }.

name-catalog-new-since =
    Neu seit meinem letzten Besuch, { $count ->
        [one] 1 Buch
       *[other] { $count } Bücher
    }

name-catalog-new-since-title = Neu seit meinem letzten Besuch

name-catalog-row-new-books =
    { $count ->
        [one] 1 neues Buch
       *[other] { $count } neue Bücher
    }

## Position sync.
position-sync-signed-in = Beim Sync auf { $server } angemeldet.

position-sync-sent = Stelle an { $server } gesendet.

position-sync-up-to-date = Stelle auf dem Stand von { $server }.

position-sync-ahead-ask = Zu Kapitel { $chapter } gehen, wie auf { $device }? y oder n

position-sync-behind-ask = Zurück zu Kapitel { $chapter } von { $device }? y oder n

position-sync-moved = Bei Kapitel { $chapter }, wie auf { $device }.

position-sync-not-found = Stelle von { $device } hier nicht gefunden. Sie blieben, wo Sie waren.

position-sync-offer-dropped = Stelle von { $device } wurde angeboten. Meine Stelle jetzt synchronisieren zeigt sie.

position-sync-none = Noch keine Stelle auf { $server } für dieses Buch.

position-sync-off = Positionssync ist für dieses Buch aus. Schalten Sie ihn mit Positionssync für dieses Buch ein.

position-sync-no-server = Kein Sync-Server für dieses Buch. Wählen Sie einen mit Positionssync für dieses Buch.

position-sync-record-untrusted = Kein Sync: der Download-Eintrag dieses Buchs ist nicht vertrauenswürdig oder nicht lesbar. Wählen Sie Wie andere Bücher unter Positionssync für dieses Buch, um es zu synchronisieren.

position-sync-failed = Stelle nicht an { $server } gesendet: { $reason } Sie wird später erneut gesendet.

position-sync-unreachable = Sync von { $server } nicht erreichbar. Stelle hier behalten; sie wird später gesendet.

position-sync-refused = Sync-Anmeldung von { $server } abgelehnt. Prüfen Sie den Sync-Benutzernamen mit Server bearbeiten.

position-sync-no-fingerprint = Keine Stelle gesendet: dieses Buch ließ sich nicht für seinen Fingerabdruck lesen. Versuchen Sie in Server bearbeiten die Zuordnung nach Dateiname.

position-sync-pending =
    { $count ->
        [one] 1 Stelle wartet
       *[other] { $count } Stellen warten
    } auf das Senden.

position-sync-book-set = { $title } synchronisiert mit { $server }.

position-sync-book-none = { $title } synchronisiert mit keinem Server.

position-sync-book-sample = Kein Sync für eine Leseprobe. Laden Sie das ganze Buch, um es zu synchronisieren.

position-sync-book-not-kept = Wahl nicht behalten: der Download-Eintrag von { $title } ließ sich nicht schreiben.

position-sync-not-matched = Buch nicht auf { $server } nach seinem Inhalt. Versuchen Sie in Server bearbeiten die Zuordnung nach Dateiname.

position-sync-receive-only = Senden ist für { $server } aus: er empfängt nur.

position-sync-ahead-page-ask = Zu Seite { $page } gehen, wie auf { $device }? y oder n

position-sync-behind-page-ask = Zurück zu Seite { $page } von { $device }? y oder n

position-sync-moved-page = Bei Seite { $page }, wie auf { $device }.

position-sync-ahead-percent-ask = Zu { $percent } Prozent gehen, wie auf { $device }? y oder n

position-sync-behind-percent-ask = Zurück zu { $percent } Prozent von { $device }? y oder n

position-sync-moved-percent = Bei { $percent } Prozent, wie auf { $device }.

position-sync-rejected = Stelle von { $server } abgelehnt: { $reason } Prüfen Sie die Sync-Adresse mit Server bearbeiten.

position-sync-no-address = Keine Sync-Adresse für { $server }. Fügen Sie eine mit Server bearbeiten hinzu.

position-sync-secret-unreadable = Sync-Adresse von { $server } nicht gelesen: der Anmeldeinformationsspeicher gab sie nicht zurück. Entsperren Sie ihn und versuchen Sie es erneut.

position-sync-address-bad = Sync-Adresse von { $server } nicht verwendbar. Korrigieren Sie sie mit Server bearbeiten.

position-sync-changed-not-moved = Sync-Einstellungen geändert. Nichts bewegt.

position-sync-changed-not-saved = Sync-Einstellungen geändert. Nichts gespeichert.

position-sync-user-bad = Sync-Benutzername nicht sendbar: { $server }. Entfernen Sie Doppelpunkte und verborgene Zeichen mit Server bearbeiten.

name-position-sync-row-off = Kein Sync für dieses Buch

name-position-sync-row-default = Wie andere Bücher

name-position-sync-other-device = ein anderes Gerät

## The command line: tw catalog and tw position.
catalog-download-none-chosen = Kein Buch zum Laden gewählt.

catalog-download-no-such-format = Keine { $format }-Datei für { $title } angeboten.

catalog-download-people-only = Nicht geladen: { $server } ist nur für Menschen gedacht. Wählen Sie jedes Buch selbst.

catalog-download-copy-failed = Buch nicht dorthin kopiert. Der Download bleibt in seinem eigenen Ordner.

position-sync-send-only = Empfangen ist für { $server } aus: er sendet nur.

position-sync-pull-stays = Stelle hier behalten.

position-sync-pull-would-go = Das Holen würde dorthin gehen.

position-sync-pull-would-stay = Das Holen würde die Stelle hier behalten.

position-sync-push-further = Nicht gesendet: { $server } hat eine weiter vorn liegende Stelle.

position-sync-push-no-fetch = Kein Holen: der Sync ist auf nur senden gestellt.

position-sync-push-unweighed = Nicht gesendet: die Stelle auf { $server } von { $device } ist in diesem Buch nicht zu finden.

position-sync-check-failed = Sync-Prüfung fehlgeschlagen: { $server } antwortete nicht, wie es sollte.

position-sync-status-chapter = { $server } hat Kapitel { $chapter }. Von { $device }.

position-sync-status-page = { $server } hat Seite { $page }. Von { $device }.

position-sync-status-percent = { $server } hat { $percent } Prozent. Von { $device }.
