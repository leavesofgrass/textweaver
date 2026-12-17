### Book catalogs, beta 7: downloads, the Downloads list, and the record
### beside the books. $title is a book's title; $server a saved server's
### name; $format a format's name; $folder a folder's name; $reason one
### of the catalog-reason-* sentences; $percent, $count and $size
### numbers, $size in megabytes.

## The Downloads list: each row leads with its state in words.
name-catalog-download-row-waiting = Waiting. { $title }.
name-catalog-download-row-asking = Question open. { $title }.
name-catalog-download-row-held = Not started. { $title }. Enter starts it.
name-catalog-download-row-starting = Starting. { $title }.
name-catalog-download-row-percent = { $percent } percent. { $title }.
name-catalog-download-row-size = { $size } megabytes so far. { $title }.
name-catalog-download-row-done = Done. { $title }. Enter reads it.
name-catalog-download-row-saved = Saved. { $title }. textweaver cannot open it.
name-catalog-download-row-failed = Failed. { $title }. { $reason } Enter tries again.
name-catalog-download-row-stopped = Stopped. { $title }. Enter tries again.
name-catalog-download-clear = Clear finished downloads

## What came in place of a book.
name-catalog-kind-web-page = a web page
name-catalog-kind-picture = a picture
name-catalog-kind-text = plain text

## Downloading.
catalog-download-started-format = Downloading { $title } as { $format }.
catalog-download-ready = { $title } is downloaded. Read it from Downloads.
catalog-download-later-done = Downloaded { $title }. It is in the reading queue.
catalog-download-exists-later = Already downloaded: { $title }. Read it from the library.
catalog-download-already-queued = Already in Downloads: { $title }.
catalog-download-stale = Server changed: { $server }. Choose the book again in its catalog.
catalog-downloads-dropped = Downloads dropped: { $server } changed. Choose the books again in its catalog.
catalog-download-no-folder = Not saved: no data folder for books here. Start textweaver normally to download.
catalog-download-none = No file to download: { $title }. Use Open the web page.
catalog-download-password-needed = Password needed: { $server } asks for one to download { $title }.
catalog-downloads-cleared =
    { $count ->
        [one] Cleared 1 finished download.
       *[other] Cleared { $count } finished downloads.
    }
catalog-downloads-nothing-to-clear = Nothing finished to clear.
catalog-download-removed = Removed from Downloads: { $title }. A file already saved stays.
catalog-download-still-running = Still downloading { $title }.
catalog-download-folder-moved = Downloads now go to { $folder }; the old folder stays in the library.
