### Book catalogs, beta 7: browsing a catalog, its books and their
### details, in the terminal reader and the app alike.
###
### $server is a saved server's name; $title a book's or a catalog level's
### title; $host a host name; $group and $facet a sort or filter group and
### its choice; $format a format's name; $size a size in megabytes; $page
### a page number; $count a number; $row a book's row; $words what was
### searched for; $reason one of the catalog-reason-* sentences.

## The words of a book's row that are not the catalog's (R8).
name-catalog-row-protected = Protected
name-catalog-row-borrow = Borrow
name-catalog-row-buy = Buy
name-catalog-row-subscribe = Subscribe
name-catalog-row-sample = Sample
name-catalog-row-downloaded = Downloaded
name-catalog-row-newer = Newer copy
name-catalog-row-and-others = and others
name-catalog-row-untitled = Untitled
name-catalog-row-count =
    { $count ->
        [one] 1 entry
       *[other] { $count } entries
    }

## The rows of a level and of the servers list besides the books.
name-catalog-more = More, page { $page }
name-catalog-sort-filter = Sort and filter
name-catalog-facet = { $group }: { $facet }
name-catalog-facet-chosen = { $group }: { $facet }, chosen
name-catalog-sync-only = Position sync only
name-catalog-search-all-row = { $server }: { $row }
name-catalog-skipped-row = Skipped { $server }: { $reason }
name-catalog-stopped-row = Stopped { $server }: not asked.
name-catalog-search-all-title = Search all catalogs for { $words }
name-catalog-sort-filter-title = Sort and filter, { $title }

## A book's actions.
name-catalog-download-read = Download and read
name-catalog-download-later = Download for later
name-catalog-other-formats = Other formats
name-catalog-details = Details
name-catalog-web-page = Open the web page
name-catalog-download-sample = Download the sample
name-catalog-format = { $format }
name-catalog-format-size = { $format }, { $size } megabytes
name-catalog-formats-title = Other formats, { $title }
name-catalog-details-title = Details, { $title }

## A book's details, one fact a row, in the spec's order (D7, D8).
name-catalog-fact-title = Title: { $title }
name-catalog-fact-author = Author: { $author }
name-catalog-fact-series = Series: { $series }
name-catalog-fact-series-number = Series: { $series }, number { $number }
name-catalog-fact-formats = Formats: { $formats }
name-catalog-fact-formats-none = Formats: none listed
name-catalog-fact-language = Language: { $language }
name-catalog-fact-language-none = Language: not stated
name-catalog-fact-publisher = Publisher: { $publisher }
name-catalog-fact-published = Published: { $date }
name-catalog-fact-price = Price: { $value } { $currency }
name-catalog-fact-protection = Protection: { $kind }
name-catalog-protection-none = None stated.
name-catalog-protection-lcp = Readium LCP
name-catalog-protection-adobe = Adobe
name-catalog-protection-other = a kind textweaver cannot open
name-catalog-fact-accessibility = Accessibility, as the publisher states: { $facts }
name-catalog-accessibility-none = Accessibility: No information is available.
name-catalog-fact-a11y-summary = Accessibility summary: { $summary }
name-catalog-fact-conformance = Conformance: { $list }
name-catalog-fact-certified = Certified by { $name }
name-catalog-fact-summary = Summary: { $summary }
name-catalog-fact-subjects = Subjects: { $subjects }
name-catalog-fact-catalog = Catalog: { $server }, { $host }

## The publisher's accessibility statements, worded as the W3C display
## guide words them; each pair says yes, then no.
name-catalog-a11y-appearance = text and layout can be changed
name-catalog-a11y-appearance-no = text and layout cannot be changed
name-catalog-a11y-read-aloud = can be read aloud or in Braille
name-catalog-a11y-read-aloud-no = not fully readable aloud or in Braille
name-catalog-a11y-audio = has prerecorded audio
name-catalog-a11y-audio-no = no prerecorded audio
name-catalog-a11y-standards = meets accessibility standards
name-catalog-a11y-standards-no = does not claim accessibility standards
name-catalog-a11y-toc = has a table of contents
name-catalog-a11y-toc-no = no table of contents
name-catalog-a11y-pages = has page navigation
name-catalog-a11y-pages-no = no page navigation
name-catalog-a11y-index = has an index
name-catalog-a11y-index-no = no index
name-catalog-a11y-math = math is readable
name-catalog-a11y-math-no = math is not readable
name-catalog-a11y-images = images are described
name-catalog-a11y-images-no = images are not described
name-catalog-a11y-no-hazards = no hazards
name-catalog-a11y-hazards = hazards: { $list }
name-catalog-hazard-flashing = flashing
name-catalog-hazard-motion = motion simulation
name-catalog-hazard-sound = sound
name-catalog-hazard-unknown = a hazard textweaver does not know
name-catalog-conformance = EPUB Accessibility { $epub }, WCAG { $wcag } Level { $level }
name-catalog-conformance-unknown = a standard textweaver does not know

## Browsing.
catalog-download-not-built = Downloading is not built yet; it comes in a later version. Use Open the web page meanwhile.
catalog-too-long = Too long to show whole: { $title }. Use search.
catalog-place-gone = Saved place gone: back at { $title }.
catalog-server-changed = { $server } changed: opened afresh.
catalog-none-open = No catalog open. Open one with Catalogs first.
catalog-level-entered-unit =
    { $title }, { $unit ->
        [books] { $count ->
            [one] 1 book
           *[other] { $count } books
        }
        [groups] { $count ->
            [one] 1 group
           *[other] { $count } groups
        }
       *[entries] { $count ->
            [one] 1 entry
           *[other] { $count } entries
        }
    }.
catalog-home-server-ask = Is { $server } on your own network? y or n. { $host } is a private address.
catalog-plain-link-ask = Follow an unencrypted link? y or n. No sign-in is sent with it.
catalog-no-address = No catalog address for { $server }. Add one with Edit a server.
catalog-user-missing = No user name for { $server }: it asks for a sign-in. Add one with Edit a server.
catalog-book-sample = Sample only: { $title } is part of a book. Download the sample, or use Open the web page.
catalog-web-page-ask = Open the web page on { $host }? y or n
catalog-link-refused = Link refused: { $server } led where its key or sign-in may not go. Nothing was sent.
catalog-weaker-sign-in = Sign-in held back: { $server } asked for the password unencrypted. Nothing was sent.
catalog-sign-in-unsupported = Sign-in kind not supported: { $server } asks for one textweaver does not have. Use its own web page or app.
catalog-searching = Searching { $server }.
catalog-book-subscribe = For subscribers on the web only: { $title }. Use Open the web page.
catalog-search-all-asks = Skipped { $server }: it has a question to answer first. Open it from Catalogs.
catalog-search-no-words = No words to search for. Type a word or two.
catalog-search-too-long = Too many words to search for. Type fewer.
prompt-catalog-search-any = Search the catalog for, Enter cancels
catalog-search-all-stale = { $server } changed since this search. Search all catalogs again to see its books.
catalog-address-changed = Address changed: { $server }. Open it from Catalogs to answer for the new address.

## What came instead of a catalog, for catalog-not-a-catalog-other.
name-catalog-kind-empty = an empty answer
name-catalog-kind-pdf = a PDF file
name-catalog-kind-archive = an archive
name-catalog-kind-xml = another kind of XML
name-catalog-kind-json = another kind of JSON
name-catalog-kind-other = something else
