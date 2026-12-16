### Book catalogs (OPDS) and reading position sync (KOSync), beta 7.
###
### First wordings: each lane refines the words of its own part, and keeps
### the ids. $server is a saved server's name; $title a book's or a
### catalog level's title; $user a sign-in name; $host a host name;
### $file and $folder paths; $format a format's name; $kind what came
### instead of a book; $size a size in megabytes; $seconds a wait; $words
### what was searched for; $chapter a chapter's name or number; $device
### another device's name; $count and $percent numbers.
###
### $reason is always one of the catalog-reason-* sentences below,
### textweaver's own fixed words chosen from what went wrong. It is never
### the HTTP library's or the system's text, and never holds an address,
### since an address can hold a key. No message repeats a typed address.

## The settings section, and the Tools submenu.
section-catalogs = Catalogs
menu-catalogs = Catalogs

## Until each command is built, and in a version without catalogs.
catalogs-not-ready = Book catalogs are not built yet; they come in a later version.
position-sync-not-ready = Position sync is not built yet; it comes in a later version.
catalogs-not-in-build = Book catalogs are not in this version. Use a release package.
position-sync-not-in-build = Position sync is not in this version. Use a release package.

## Why a request failed: the fixed sentences $reason is chosen from.
catalog-reason-no-network = No network connection.
catalog-reason-timeout = No answer in time.
catalog-reason-name-not-found = Its host name was not found.
catalog-reason-refused = The connection was refused.
catalog-reason-closed = The connection closed early.
catalog-reason-server-fault = The server reported a fault of its own.
catalog-reason-not-there = The page is not there.
catalog-reason-redirects = Redirected too many times.
catalog-reason-unreadable = Its answer could not be read.
catalog-reason-too-large = Its answer was over the size limit.
catalog-reason-stalled = The transfer stalled.
catalog-reason-not-saved = The file could not be saved on this computer.
catalog-reason-certificate-expired = The certificate has expired.
catalog-reason-certificate-unknown = The certificate is from an unknown issuer.
catalog-reason-certificate-host = The certificate names another host.
catalog-reason-other = The request failed for another reason.

## The servers list: empty, it says what it is and what to do next, in
## two lines.
catalog-no-server = No server is saved. Add one in Tools, Catalogs.
catalog-servers-empty-hint = Add a server or a known catalog here.
catalog-signed-in = Signed in as { $user }.
catalog-server-unknown = No saved server named { $server }. Check the list in Tools, Catalogs.
catalog-switched = Switched to { $server }.

## The server form, its file, and forgetting.
catalog-saved = Saved { $server }.
catalog-save-untested = Save { $server } without a working test? y or n
catalog-test-passed = { $server } answers: { $title }.
catalog-name-taken = { $server } is already saved. Choose another name.
catalog-address-bad = Not a web address. Type one that begins with https.
catalog-address-missing = No address typed. Type a catalog address, a sync address, or both.
catalog-secret-address-kept = Address kept secret, for { $server }. It is in the credential store.
catalog-keep-password-ask = Keep the password for the new address? y or n. No forgets the saved one.
catalog-plain-http-ask = Sign in without encryption? y or n. The password crosses the network as plain text.
position-sync-plain-http-ask = Sign in to sync without encryption? y or n. The key sent can reveal the password.
catalog-private-link-ask = Follow a link into your own network? y or n. { $host } is a private address.
catalog-forget-ask = Forget { $server }? y or n. Its books stay where they are.
catalog-forgotten = Forgot { $server }. Its books stay in { $folder }.
catalog-password-forgotten = Forgot the saved password for { $server }.
catalog-password-not-saved = No password saved for { $server }.
catalog-signed-out = Signed out of { $server }.
prompt-catalog-password = Password for { $server }, Enter cancels
prompt-catalog-sync-password = Sync password, { $server }, Enter cancels
catalog-password-empty = No password typed, so none is sent. If the server wants one, any word may do.
catalog-password-no-store = No credential store here: the password for { $server } is kept only until textweaver closes.
catalog-exported = Server file saved: { $file }. It holds { $server } without its password.
catalog-imported = Added { $server } from the file. Type its password to sign in.
catalog-import-bad = Not a server file: { $file }. Choose a file made with Save a server as a file.

## Connecting.
catalog-loading = Loading { $server }.
catalog-offline = No network. Nothing was fetched.
catalog-stopped = Stopped.
catalog-sign-in-refused = Sign-in refused by { $server }. Check the user name and password with Edit a server.
catalog-unreachable = No answer from { $server }: { $reason } Check the address, or try again later.
catalog-not-a-catalog = Not a catalog: { $server } sent a web page. Check the address with Edit a server.
catalog-not-a-catalog-other = Not a catalog or a web page: { $server } sent { $kind }. Check the address with Edit a server.
catalog-certificate-bad = Certificate of { $server } not trusted: { $reason } Set its certificate file with Edit a server.
catalog-wait-asked = Asked to wait by { $server }. Trying again in { $seconds } seconds.
catalog-redirect-refused = Redirect refused: { $server } led to an unencrypted address. Check the address with Edit a server.
catalog-library-sign-in = Library sign-in not supported yet: { $server } uses one textweaver does not have. Use its own web page or app.
catalog-digest-unsupported = Sign-in form not supported: { $server } asks for a kind of Digest textweaver does not have. Check the server's sign-in settings.
catalog-other-host-sign-in = Book on another server: it asks for its own sign-in. Use Open the web page to get it there.

## Browsing and search.
catalog-level-entered =
    { $title }, { $count ->
        [one] 1 entry
       *[other] { $count } entries
    }.
catalog-level-empty = Empty: { $title } lists nothing.
catalog-more-loading = Loading more of { $title }.
catalog-search-results =
    { $count ->
        [one] 1 book found
       *[other] { $count } books found
    } for { $words }.
catalog-search-none = No books found for { $words }. Try fewer words.
catalog-search-all-none = No catalog found books for { $words }.
catalog-search-not-offered = No search in { $server }. Browse its levels instead.
catalog-search-all-skipped = Skipped { $server }: { $reason } The other catalogs are listed.
catalog-no-web-page = No web page for this entry. Its catalog has none either.
catalog-no-reload = Nothing to reload. Open a catalog first.
prompt-catalog-search = Search { $server } for, Enter cancels
prompt-catalog-search-all = Search all catalogs for, Enter cancels

## A book's actions: protected, borrowed and sold titles, and formats.
catalog-book-protected = Protected: { $title } cannot be read here. Use Open the web page to borrow or buy it.
catalog-book-borrow = Borrowed on the web only: { $title }. Use Open the web page.
catalog-book-buy = For sale on the web only: { $title }. Use Open the web page.
catalog-unreadable-format-ask = Save the { $format } file anyway? y or n. textweaver cannot open it.
catalog-comic-pages = Comic by pages: textweaver does not read these. Choose another format, or use Open the web page.

## Downloads.
catalog-download-started = Downloading { $title }.
catalog-download-progress = { $percent } percent, { $title }.
catalog-download-done = Downloaded { $title } to { $folder }.
catalog-download-failed = Download failed for { $title }: { $reason } Try again from Downloads.
catalog-download-too-large = Too large to download: { $title }. It is { $size } megabytes; raise the largest download in the Catalogs settings.
catalog-download-large-ask = Download { $size } megabytes? y or n. { $title } is over 500 megabytes.
catalog-plain-download-ask = Download over an unencrypted link? y or n. No sign-in is sent with it.
catalog-download-not-a-book = Not a book: { $title } came as { $kind }. Nothing was saved.
catalog-download-mismatch-ask = Keep { $title } anyway? y or n. It is not the { $format } file it claimed to be.
catalog-download-queued = Waiting in Downloads: { $title }.
catalog-downloads-empty = No downloads yet. Choose a book, then Download and read.
catalog-downloads-waiting =
    { $count ->
        [one] 1 download waits
       *[other] { $count } downloads wait
    } from last time. Start them in Downloads.
catalog-download-cancel-ask = Cancel the download of { $title }? y or n
catalog-download-running-ask = Stop downloading { $title } and close? y or n. Waiting downloads are kept for next time.
catalog-download-newer = Newer copy of { $title } in { $server }.
catalog-download-exists = Already downloaded: { $title }. Opening it.

## Checking quietly for new books.
catalog-check-ask = Let textweaver check { $server } daily? y or n. One request a day, for new books.
catalog-check-first = First check of { $server } done. It only takes note; later checks report new books.
catalog-new-books =
    { $count ->
        [one] 1 new book
       *[other] { $count } new books
    } in { $server }.
catalog-new-books-none = No new books in { $server }.
catalog-shelves-changed =
    { $count ->
        [one] 1 shelf
       *[other] { $count } shelves
    } changed in { $server }.
catalog-check-needs-password = Quiet check skipped for { $server }: no saved password. Save one with Edit a server.
catalog-check-stopped = Quiet checks stopped for { $server }: its password was refused. Sign in by hand to start them again.
catalog-check-unavailable = No quiet check for { $server }: it asks for use by people only. Browse it with Catalogs instead.

## Position sync.
position-sync-signed-in = Signed in to sync on { $server }.
position-sync-sent = Place sent to { $server }.
position-sync-up-to-date = Place up to date with { $server }.
position-sync-ahead-ask = Go to chapter { $chapter }, as on { $device }? y or n
position-sync-behind-ask = Back to chapter { $chapter } from { $device }? y or n
position-sync-moved = At chapter { $chapter }, as on { $device }.
position-sync-not-found = Place from { $device } not found here. Stayed where you were.
position-sync-offer-dropped = Place from { $device } was offered. Sync my place now shows it.
position-sync-none = No place on { $server } for this book yet.
position-sync-off = Position sync is off for this book. Turn it on with Position sync for this book.
position-sync-no-server = No sync server for this book. Choose one with Position sync for this book.
position-sync-failed = Place not sent to { $server }: { $reason } It is sent again later.
position-sync-unreachable = { $server } sync cannot be reached. Place kept here; it is sent later.
position-sync-refused = Sync sign-in refused by { $server }. Check the sync user name with Edit a server.
position-sync-no-fingerprint = No place sent: this book could not be read for its fingerprint. Try matching by file name in Edit a server.
position-sync-pending =
    { $count ->
        [one] 1 place waits
       *[other] { $count } places wait
    } to be sent.
position-sync-book-set = { $title } syncs with { $server }.
position-sync-book-none = { $title } syncs with no server.
position-sync-not-matched = Book not on { $server } by its content. Try matching by file name in Edit a server.
position-sync-receive-only = Sending is off for { $server }: it only receives.
