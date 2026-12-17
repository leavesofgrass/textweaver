### Book catalogs, beta 7: browsing a catalog, its books and their details.

## The words of a book's row that are not the catalog's (R8).
name-catalog-row-protected = Geschützt

name-catalog-row-borrow = Ausleihen

name-catalog-row-buy = Kaufen

name-catalog-row-subscribe = Abonnieren

name-catalog-row-sample = Leseprobe

name-catalog-row-downloaded = Geladen

name-catalog-row-newer = Neuere Kopie

name-catalog-row-and-others = und andere

name-catalog-row-untitled = Ohne Titel

name-catalog-row-count =
    { $count ->
        [one] 1 Eintrag
       *[other] { $count } Einträge
    }

## The rows of a level and of the servers list besides the books.
name-catalog-more = Mehr, Seite { $page }

name-catalog-sort-filter = Sortieren und filtern

name-catalog-facet = { $group }: { $facet }

name-catalog-facet-chosen = { $group }: { $facet }, gewählt

name-catalog-sync-only = Nur Positionssync

name-catalog-search-all-row = { $server }: { $row }

name-catalog-skipped-row = { $server } übersprungen: { $reason }

name-catalog-stopped-row = { $server } gestoppt: nicht gefragt.

name-catalog-search-all-title = Alle Kataloge durchsuchen nach { $words }

name-catalog-sort-filter-title = Sortieren und filtern, { $title }

## A book's actions.
name-catalog-download-read = Laden und lesen

name-catalog-download-later = Für später laden

name-catalog-other-formats = Andere Formate

name-catalog-details = Einzelheiten

name-catalog-web-page = Webseite öffnen

name-catalog-download-sample = Leseprobe laden

name-catalog-download-newer = Neuere Kopie laden

name-catalog-format = { $format }

name-catalog-format-size = { $format }, { $size } Megabyte

name-catalog-formats-title = Andere Formate, { $title }

name-catalog-details-title = Einzelheiten, { $title }

## A book's details, one fact a row, in the spec's order (D7, D8).
name-catalog-fact-title = Titel: { $title }

name-catalog-fact-author = Autor: { $author }

name-catalog-fact-series = Reihe: { $series }

name-catalog-fact-series-number = Reihe: { $series }, Nummer { $number }

name-catalog-fact-formats = Formate: { $formats }

name-catalog-fact-formats-none = Formate: keine aufgeführt

name-catalog-fact-language = Sprache: { $language }

name-catalog-fact-language-none = Sprache: nicht angegeben

name-catalog-fact-publisher = Verlag: { $publisher }

name-catalog-fact-published = Erschienen: { $date }

name-catalog-fact-price = Preis: { $value } { $currency }

name-catalog-fact-protection = Schutz: { $kind }

name-catalog-protection-none = Nicht angegeben.

name-catalog-protection-lcp = Readium LCP

name-catalog-protection-adobe = Adobe

name-catalog-protection-other = eine Art, die textweaver nicht öffnen kann

name-catalog-fact-accessibility = Barrierefreiheit, laut Angabe des Verlags: { $facts }

name-catalog-accessibility-none = Barrierefreiheit: Keine Angaben vorhanden.

name-catalog-fact-a11y-summary = Zusammenfassung der Barrierefreiheit: { $summary }

name-catalog-fact-conformance = Konformität: { $list }

name-catalog-fact-certified = Zertifiziert von { $name }

name-catalog-fact-summary = Zusammenfassung: { $summary }

name-catalog-fact-subjects = Themen: { $subjects }

name-catalog-fact-catalog = Katalog: { $server }, { $host }

## The publisher's accessibility statements, worded as the W3C display
## guide words them; each pair says yes, then no.
name-catalog-a11y-appearance = Text und Layout lassen sich ändern

name-catalog-a11y-appearance-no = Text und Layout lassen sich nicht ändern

name-catalog-a11y-read-aloud = lässt sich vorlesen oder in Braille lesen

name-catalog-a11y-read-aloud-no = nicht vollständig vorles- oder in Braille lesbar

name-catalog-a11y-audio = hat vorab aufgenommenes Audio

name-catalog-a11y-audio-no = kein vorab aufgenommenes Audio

name-catalog-a11y-standards = erfüllt Barrierefreiheitsstandards

name-catalog-a11y-standards-no = erhebt keinen Anspruch auf Barrierefreiheitsstandards

name-catalog-a11y-toc = hat ein Inhaltsverzeichnis

name-catalog-a11y-toc-no = kein Inhaltsverzeichnis

name-catalog-a11y-pages = hat Seitennavigation

name-catalog-a11y-pages-no = keine Seitennavigation

name-catalog-a11y-index = hat ein Register

name-catalog-a11y-index-no = kein Register

name-catalog-a11y-math = Mathematik ist lesbar

name-catalog-a11y-math-no = Mathematik ist nicht lesbar

name-catalog-a11y-images = Bilder sind beschrieben

name-catalog-a11y-images-no = Bilder sind nicht beschrieben

name-catalog-a11y-no-hazards = keine Gefahren

name-catalog-a11y-hazards = Gefahren: { $list }

name-catalog-hazard-flashing = Blitzen

name-catalog-hazard-motion = Bewegungssimulation

name-catalog-hazard-sound = Ton

name-catalog-hazard-unknown = eine Gefahr, die textweaver nicht kennt

name-catalog-conformance = EPUB Accessibility { $epub }, WCAG { $wcag } Stufe { $level }

name-catalog-conformance-unknown = ein Standard, den textweaver nicht kennt

## Browsing.
catalog-too-long = Zu lang, um ganz gezeigt zu werden: { $title }. Nutzen Sie die Suche.

catalog-place-gone = Gespeicherte Stelle fort: zurück bei { $title }.

catalog-server-changed = { $server } hat sich geändert: neu geöffnet.

catalog-none-open = Kein Katalog geöffnet. Öffnen Sie zuerst einen mit Kataloge.

catalog-level-entered-unit =
    { $title }, { $unit ->
        [books] { $count ->
            [one] 1 Buch
           *[other] { $count } Bücher
        }
        [groups] { $count ->
            [one] 1 Gruppe
           *[other] { $count } Gruppen
        }
       *[entries] { $count ->
            [one] 1 Eintrag
           *[other] { $count } Einträge
        }
    }.

catalog-home-server-ask = Steht { $server } in Ihrem eigenen Netzwerk? y oder n. { $host } ist eine private Adresse.

catalog-plain-link-ask = Einem unverschlüsselten Link folgen? y oder n. Keine Anmeldung wird mitgesendet.

catalog-no-address = Keine Katalogadresse für { $server }. Fügen Sie eine mit Server bearbeiten hinzu.

catalog-user-missing = Kein Benutzername für { $server }: er verlangt eine Anmeldung. Fügen Sie einen mit Server bearbeiten hinzu.

catalog-book-sample = Nur Leseprobe: { $title } ist ein Teil eines Buchs. Laden Sie die Leseprobe oder nutzen Sie Webseite öffnen.

catalog-web-page-ask = Die Webseite auf { $host } öffnen? y oder n

catalog-link-refused = Link abgelehnt: { $server } führte dorthin, wohin sein Schlüssel oder seine Anmeldung nicht darf. Nichts wurde gesendet.

catalog-weaker-sign-in = Anmeldung zurückgehalten: { $server } verlangte das Passwort unverschlüsselt. Nichts wurde gesendet.

catalog-sign-in-unsupported = Anmeldeart nicht unterstützt: { $server } verlangt eine, die textweaver nicht hat. Nehmen Sie seine eigene Webseite oder App.

catalog-searching = { $server } wird durchsucht.

catalog-book-subscribe = Nur für Abonnenten im Web: { $title }. Nutzen Sie Webseite öffnen.

catalog-search-all-asks = { $server } übersprungen: es hat zuerst eine Frage zu beantworten. Öffnen Sie es unter Kataloge.

catalog-search-no-words = Keine Suchwörter. Geben Sie ein oder zwei Wörter ein.

catalog-search-too-long = Zu viele Suchwörter. Geben Sie weniger ein.

prompt-catalog-search-any = Den Katalog durchsuchen nach, Eingabetaste bricht ab

catalog-search-all-stale = { $server } hat sich seit dieser Suche geändert. Durchsuchen Sie alle Kataloge erneut, um seine Bücher zu sehen.

catalog-address-changed = Adresse geändert: { $server }. Öffnen Sie ihn unter Kataloge, um für die neue Adresse zu antworten.

## What came instead of a catalog, for catalog-not-a-catalog-other.
name-catalog-kind-empty = eine leere Antwort

name-catalog-kind-pdf = eine PDF-Datei

name-catalog-kind-archive = ein Archiv

name-catalog-kind-xml = eine andere Art von XML

name-catalog-kind-json = eine andere Art von JSON

name-catalog-kind-other = etwas anderes
