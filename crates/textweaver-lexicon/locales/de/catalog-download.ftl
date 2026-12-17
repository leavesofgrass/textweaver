### Book catalogs, beta 7: downloads, the Downloads list, and the record beside the books.

## The Downloads list: each row leads with its state in words.
name-catalog-download-row-waiting = Wartet. { $title }.

name-catalog-download-row-asking = Wartet auf Ihre Antwort. { $title }. Die Eingabetaste antwortet.

name-catalog-download-row-password = Wartet auf Ihr Passwort. { $title }. Die Eingabetaste gibt es ein.

name-catalog-download-row-stale = Server geändert. { $title }. Die Eingabetaste versucht es erneut.

name-catalog-download-row-stale-final = Server geändert. { $title }. Wählen Sie es in seinem Katalog erneut.

name-catalog-download-row-held = Nicht gestartet. { $title }. Die Eingabetaste startet es.

name-catalog-download-row-starting = Startet. { $title }.

name-catalog-download-row-percent = { $percent } Prozent. { $title }.

name-catalog-download-row-size = Bisher { $size } Megabyte. { $title }.

name-catalog-download-row-done = Fertig. { $title }. Die Eingabetaste liest es.

name-catalog-download-row-ready = Bereit. Eingabetaste zum Lesen. { $title }.

name-catalog-download-row-choose-again = Neu wählen. { $title }. Sein Link bleibt zwischen den Läufen nicht erhalten.

name-catalog-download-row-saved = Gespeichert. { $title }. textweaver kann es nicht öffnen.

name-catalog-download-row-failed = Fehlgeschlagen. { $title }. { $reason } Die Eingabetaste versucht es erneut.

name-catalog-download-row-stopped = Gestoppt. { $title }. Die Eingabetaste versucht es erneut.

name-catalog-download-clear = Fertige Downloads entfernen

## A sample's title, in rows and lines: never the book itself.
name-catalog-download-sample-title = Leseprobe: { $title }

## What came in place of a book.
name-catalog-kind-web-page = eine Webseite

name-catalog-kind-picture = ein Bild

name-catalog-kind-text = einfacher Text

## Downloading.
catalog-download-started-format = { $title } wird als { $format } geladen.

catalog-download-ready = Bereit. Eingabetaste zum Lesen. { $title }, in Downloads.

catalog-download-later-done = { $title } geladen. Es steht in der Leseschlange.

catalog-download-exists-later = Schon geladen: { $title }. Lesen Sie es aus der Bibliothek.

catalog-download-already-queued = Schon in Downloads: { $title }.

catalog-download-stale = Server geändert: { $server }. Wählen Sie das Buch in seinem Katalog erneut.

catalog-downloads-dropped = Downloads verworfen: { $server } hat sich geändert. Wählen Sie die Bücher in seinem Katalog erneut.

catalog-download-no-folder = Nicht gespeichert: kein Datenordner für Bücher hier. Starten Sie textweaver normal, um zu laden.

catalog-download-none = Keine Datei zum Laden: { $title }. Nutzen Sie Webseite öffnen.

catalog-download-password-needed = Passwort nötig: { $server } verlangt eines, um { $title } zu laden. Öffnen Sie Downloads und drücken Sie die Eingabetaste darauf.

catalog-download-waiting-answer = Wartet auf Ihre Antwort: { $title }. Öffnen Sie Downloads und drücken Sie die Eingabetaste darauf.

catalog-download-private-link-ask = Link ins eigene Netzwerk: { $title }? y oder n. { $host } ist eine private Adresse.

catalog-download-link-not-kept = Wählen Sie { $title } in seinem Katalog erneut: sein ganzer Link bleibt zwischen den Läufen nicht erhalten.

catalog-record-set-aside = Download-Eintrag nicht lesbar: { $server }. Als { $name } aufbewahrt; ein neuer wird begonnen.

catalog-downloads-set-aside = Gespeicherte Download-Liste nicht lesbar. Als { $name } aufbewahrt; eine neue wird begonnen.

catalog-downloads-choose-again =
    { $count ->
        [one] 1 Download neu zu wählen. Sein Link blieb zwischen den Läufen nicht erhalten.
       *[other] { $count } Downloads neu zu wählen. Ihre Links blieben zwischen den Läufen nicht erhalten.
    }

catalog-downloads-cleared =
    { $count ->
        [one] 1 fertigen Download entfernt.
       *[other] { $count } fertige Downloads entfernt.
    }

catalog-downloads-nothing-to-clear = Nichts Fertiges zu entfernen.

catalog-download-removed = Aus Downloads entfernt: { $title }. Eine schon gespeicherte Datei bleibt.

catalog-download-still-running = { $title } wird noch geladen.

catalog-folder-not-full-path = Nicht geändert: der Download-Ordner muss ein vollständiger Pfad ab einem Laufwerk oder einer Freigabe sein, oder leer.

catalog-folder-root = Nicht geändert: wählen Sie einen Ordner innerhalb des Laufwerks oder der Freigabe, nicht das Laufwerk selbst.

catalog-folder-bad-name = Nicht geändert: der Download-Ordner hat einen Namen oder ein Zeichen, das Windows nicht behalten kann, oder ist zu lang.

catalog-download-folder-moved = Downloads gehen jetzt nach { $folder }; der alte Ordner bleibt in der Bibliothek.
