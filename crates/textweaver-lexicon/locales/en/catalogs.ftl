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
catalog-keep-password-ask = Keep the saved password? y or n. The catalog address of { $server } is now at { $host }; No forgets the password.
position-sync-keep-password-ask = Use the saved password for sync? y or n. The sync address of { $server } is now at { $host }; No forgets sync's saved password.
position-sync-keep-catalog-ask = Use the saved password for sync? y or n. The sync address of { $server } is now at { $host }; Yes sends it a key made from the catalog password.
position-sync-keep-moved-catalog-ask = Use the saved password for sync? y or n. The sync address of { $server } moved to { $host }; Yes sends it a key made from the catalog password. No holds it back and deletes nothing.
catalog-keep-moved-ask = Keep the saved password? y or n. The catalog address of { $server } moved to { $host }; No holds the password back and deletes nothing.
position-sync-keep-moved-ask = Use the saved password for sync? y or n. The sync address of { $server } moved to { $host }; No holds it back and deletes nothing.
catalog-keep-held = Held back: nothing goes to { $host } for { $server }. Edit the server, or forget its saved password, to go on.
position-sync-own-password = Sync asks for its own password: the catalog's stays with the catalog of { $server }.
position-sync-same-login-ask = Send the catalog password to sync too? y or n. Position sync at { $host } gets a key made from it.
catalog-secret-unreadable = Not saved: the kept address of { $server } could not be read from the credential store. Unlock it, or type the address again.
catalog-store-unanswered = Stopped: the credential store did not answer for { $server }. Nothing was sent; unlock it and try again.
position-sync-refused-catalog-kept = Sync refused the password: { $server }. The catalog accepted it, and keeps it. Sync now asks for its own.
catalog-saved-without-password =Saved { $server } without its password: the server refused it.
catalog-plain-http-ask = Sign in without encryption? y or n. The password for { $server } crosses the network as plain text.
catalog-plain-http-key-ask = Send the key without encryption? y or n. The key in the address of { $server } crosses the network as plain text.
position-sync-plain-http-ask = Sign in to sync without encryption? y or n. The key sent can reveal the password.
catalog-private-link-ask = Follow a link into your own network? y or n. { $host } is a private address.
catalog-forget-ask = Forget { $server }? y or n. Its books stay where they are.
catalog-forgotten = Forgot { $server }. Its books stay in { $folder }.
catalog-password-forgotten = Forgot the saved password for { $server }.
catalog-password-not-saved = No password saved for { $server }.
catalog-signed-out = Signed out of { $server }.
catalog-signed-out-saved-unused = Signed out of { $server }. Its saved password is not used again until textweaver closes or you type it again.
catalog-password-not-removed = Not removed: the credential store kept a password of { $server }. Unlock the store, then use Forget a saved password.
catalog-forgotten-secret-kept = Not all removed: the credential store kept a secret of { $server }. Remove it with the system's credential manager.
catalog-add-not-cleared = Not added: an old secret under the name { $server } could not be removed. Unlock the credential store and save again.
catalog-secret-session-only = Kept only until textweaver closes: the credential store refused a secret of { $server }. Edit the server and save again to keep it.
prompt-catalog-password = Password for { $server }, Enter cancels
prompt-catalog-sync-password = Sync password, { $server }, Enter cancels
catalog-password-empty = No password typed, so none is sent. If the server wants one, any word may do.
catalog-password-no-store = No credential store here: the password for { $server } is kept only until textweaver closes.
catalog-exported = Server file saved: { $file }. It holds { $server } without its password.
catalog-exported-without-key = Address left out of the file: it holds a key. Type it again after adding the file.
catalog-imported = Added { $server } from the file. Type its password to sign in.
catalog-import-bad = Not a server file: { $file }. Choose a file made with Save a server as a file.
catalog-import-secret-refused = Left out, as a file never holds secrets: { $keys }.
catalog-import-left-out = Left out of the file: { $keys }.
catalog-export-failed = Server file not saved. Check the folder and try again.
catalog-not-signed-in = Not signed in to { $server }: no password is held for this session.
catalog-server-row = { $server }, { $host }
prompt-catalog-server = Catalog server
prompt-catalog-password-any = Catalog server password, Enter cancels
prompt-save-catalog-server-file = Save the server as file
prompt-open-catalog-server-file = Catalog server file to add
chooser-catalog-server-files = Catalog server files

## Choosing a saved server for a command.
catalog-pick-edit = Edit which server?
catalog-pick-forget = Forget which server?
catalog-pick-export = Save which server as a file?
catalog-pick-forget-password = Forget the password of which server?
catalog-pick-sign-out = Sign out of which server?

## The starter list: known catalogs. Each help row says what to type;
## nothing is saved or contacted until its form is saved.
catalog-known-title = Known catalogs
catalog-known-gutenberg = Project Gutenberg: free classics, no account. Its older XML catalog ends in 2027.
catalog-known-standard-ebooks = Standard Ebooks: free classics. Patrons sign in with their email and any word as password.
catalog-known-calibre = Calibre content server: type its host; port 8080, path /opds.
catalog-known-calibre-web = Calibre-Web: type its host; port 8083, path /opds.
catalog-known-kavita = Kavita: type its host and your OPDS key, from its user settings.
catalog-known-komga = Komga: type its host; port 25600, path /opds/v1.2/catalog.
catalog-known-files = Book files on a web server: type its address.
catalog-known-fill = Put the host in place of HOST. It is in the catalog address.

## The server form: its introduction, fields and choices. Each field is
## said as its label, then its value.
catalog-form-intro-new = Add a server. Tab moves between fields, Enter tests and saves, Escape cancels.
catalog-form-intro-known = Add { $server }. Tab moves between fields, Enter tests and saves, Escape cancels.
catalog-form-intro-file = Server from { $file }. Check it; Enter tests and saves, Escape cancels.
catalog-form-intro-edit = Edit { $server }. Tab moves between fields, Enter tests and saves, Escape cancels.
catalog-form-cancelled = Canceled. No server was saved.
catalog-form-cancelled-edit = Canceled. { $server } is unchanged.
catalog-form-name = Name
catalog-form-catalog = Catalog address
catalog-form-user = User name
catalog-form-password = Password
catalog-form-remember = Remember the password
catalog-form-check-new = Check quietly for new books
catalog-form-sync = Position sync address
catalog-form-same-login = Sync uses the same sign-in
catalog-form-sync-user = Sync user name
catalog-form-sync-password = Sync password
catalog-form-more = More settings
catalog-form-ca-file = Certificate file
catalog-form-folder = Downloads folder
catalog-form-gap = Wait between requests, in milliseconds
catalog-form-prefer-json = Prefer the newer catalog format
catalog-form-search-all = Include in Search all catalogs
catalog-form-sync-match = Match books for sync by
catalog-form-sync-direction = Sync direction
catalog-form-send-titles = Send book titles to sync
catalog-form-sync-basic = Send the sync password as Basic
catalog-form-plain-http = Sign in without encryption, catalog
catalog-form-sync-plain-http = Sign in without encryption, sync
catalog-form-home = On your own network, catalog
catalog-form-sync-home = On your own network, sync
catalog-form-digest = Digest sign-in remembered, catalog
catalog-form-sync-digest = Digest sign-in remembered, sync
catalog-form-on = on
catalog-form-off = off
catalog-form-match-content = content
catalog-form-match-file-name = file name
catalog-form-direction-both = both ways
catalog-form-direction-receive = receive only
catalog-form-direction-send = send only
catalog-form-password-saved = saved; left empty, it is kept
catalog-form-address-kept = kept secret; left empty, it is kept
catalog-form-name-needed = Name needed. Type a name for the server.
catalog-form-name-long = Name too long. Use at most 120 characters.
catalog-form-address-key = { $host }, holds a key
catalog-form-consents-off = Turned off for the new address: { $what }. Edit the server to turn them on again.
catalog-address-too-long = Address too long. Use at most 1024 characters.
catalog-form-user-bad = User name not usable: it has a control character.
catalog-form-password-bad = Password not usable: at most 1024 characters, and no control characters.
catalog-form-sync-user-bad = Sync user name not usable: no colon and no hidden characters.
catalog-form-ca-file-missing = Certificate file not found. Type the path of a PEM file, or leave it empty.
catalog-form-folder-bad = Downloads folder not usable. Type a full path from a drive or share, or leave it empty.
catalog-form-folder-root = Downloads folder is a whole drive. Type a folder inside it, or leave it empty.
catalog-form-folder-bad-name = Downloads folder name not usable. Windows cannot keep a part of it, or it is too long.
catalog-form-gap-bad = Wait not usable. Type 0 to 60000 milliseconds.
catalog-address-doubled = Two schemes in the address. Type https:// once, then the host.
catalog-address-placeholder = Host not typed yet. Type the server's host in place of HOST, and your key in place of KEY.
catalog-address-key-unsafe = Key not at the end of the address. Use the server's user name and password instead, or an address with the key at its end.

## Testing the server as the form is saved.
catalog-testing = Testing { $server }. Escape stops.
catalog-home-ask = Is this server on your own network? y or n. { $host } is a private address.
catalog-try-http-ask = Try { $host } without encryption? y or n. It gave no encrypted answer.
catalog-test-not-catalog = Not a catalog: { $server } sent something else. Check the address.
catalog-test-password-needed = Password needed by { $server }. Type the user name and password.
catalog-test-weaker-sign-in = Weaker sign-in refused: { $server } used Digest before and now asks for Basic. If the server changed, turn off Digest remembered in More settings.
catalog-test-private-link = Private address refused: { $host } is on your own network.
catalog-test-refused = Test stopped by textweaver: { $server } answered in a way it does not follow. Check the address.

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
catalog-plain-download-ask = Unencrypted link: { $title }? y or n. From { $host }; no sign-in is sent.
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
catalog-check-ask =
    Contact { $server } by itself? y or n. textweaver then looks there for new books with no press, one request at most every { $hours ->
        [one] hour
       *[other] { $hours } hours
    }.
catalog-check-first = First check of { $server } done. It only takes note; later checks report new books.
catalog-new-books =
    { $count ->
        [one] 1 new book
       *[other] { $count } new books
    } in { $server }.
catalog-new-books-none = No new books in { $server }.
catalog-newer-copies =
    { $count ->
        [one] 1 newer copy
       *[other] { $count } newer copies
    } in { $server }. Download from its row.
catalog-shelves-changed =
    { $count ->
        [one] 1 shelf
       *[other] { $count } shelves
    } changed in { $server }.
catalog-check-needs-password = Quiet check skipped for { $server }: no saved password in use. Sign in by hand, or save one with Edit a server.
catalog-check-asks-each-time = Quiet check skipped for { $server }: it asks for the password each time.
catalog-check-stopped = Quiet checks stopped for { $server }: its password was refused. Sign in by hand to start them again.
catalog-check-unavailable = No quiet check for { $server }: it asks for use by people only. Browse it with Catalogs instead.
catalog-check-unreachable = { $server } cannot be reached. The quiet check tries again later.
catalog-check-skipped = Quiet check skipped for { $server }. Open it in Catalogs to see why.
catalog-check-declined = Quiet check off for { $server }.
catalog-check-now-started =
    { $count ->
        [one] Checking 1 catalog for new books.
       *[other] Checking { $count } catalogs for new books.
    }
catalog-check-now-done =
    { $count ->
        [one] 1 catalog checked.
       *[other] { $count } catalogs checked.
    }
catalog-check-now-none = No catalog could be checked now.
catalog-check-now-skipped =
    { $count ->
        [one] 1 skipped
       *[other] { $count } skipped
    }: { $reason ->
        [each-time] asks for the password each time
        [password] no saved password in use
        [people] for use by people only
        [address] its address changed
        [stopped] its password was refused
        [plain] plain HTTP sign-in not allowed
       *[other] not ready now
    }.
name-catalog-new-since =
    New since my last visit, { $count ->
        [one] 1 book
       *[other] { $count } books
    }
name-catalog-new-since-title = New since my last visit
name-catalog-row-new-books =
    { $count ->
        [one] 1 new book
       *[other] { $count } new books
    }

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
position-sync-record-untrusted = No sync: this book's download record is not trusted or not readable. Choose As other books with Position sync for this book to sync it.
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
position-sync-book-sample = No sync for a sample. Download the whole book to sync it.
position-sync-book-not-kept = Choice not kept: the download record of { $title } could not be written.
position-sync-not-matched = Book not on { $server } by its content. Try matching by file name in Edit a server.
position-sync-receive-only = Sending is off for { $server }: it only receives.
position-sync-ahead-page-ask = Go to page { $page }, as on { $device }? y or n
position-sync-behind-page-ask = Back to page { $page } from { $device }? y or n
position-sync-moved-page = At page { $page }, as on { $device }.
position-sync-ahead-percent-ask = Go to { $percent } percent, as on { $device }? y or n
position-sync-behind-percent-ask = Back to { $percent } percent from { $device }? y or n
position-sync-moved-percent = At { $percent } percent, as on { $device }.
position-sync-rejected = Place refused by { $server }: { $reason } Check the sync address with Edit a server.
position-sync-no-address = No sync address for { $server }. Add one with Edit a server.
position-sync-secret-unreadable = Sync address of { $server } not read: the credential store did not return it. Unlock it, then try again.
position-sync-address-bad = Sync address of { $server } not usable. Correct it with Edit a server.
position-sync-changed-not-moved = Sync settings changed. Nothing moved.
position-sync-changed-not-saved = Sync settings changed. Nothing saved.
position-sync-user-bad =Sync user name not sendable: { $server }. Remove any colon or hidden character with Edit a server.
name-position-sync-row-off = No sync for this book
name-position-sync-row-default = As other books
name-position-sync-other-device = another device

## The command line: tw catalog and tw position.
catalog-download-none-chosen = No book chosen to download.
catalog-download-no-such-format = No { $format } file offered for { $title }.
catalog-download-people-only = Not downloaded: { $server } asks for use by people only. Choose each book yourself.
catalog-download-copy-failed = Book not copied there. The download is kept in its own folder.
position-sync-send-only = Receiving is off for { $server }: it only sends.
position-sync-pull-stays = Place here kept.
position-sync-pull-would-go = Pull would go there.
position-sync-pull-would-stay = Pull would keep the place here.
position-sync-push-further = Not sent: { $server } has a place further on.
position-sync-push-no-fetch = No fetch: sync is set to send only.
position-sync-push-unweighed = Not sent: the place on { $server } from { $device } is not found in this book.
position-sync-check-failed = Sync check failed: { $server } did not answer as it should.
position-sync-status-chapter = { $server } has chapter { $chapter }. From { $device }.
position-sync-status-page = { $server } has page { $page }. From { $device }.
position-sync-status-percent = { $server } has { $percent } percent. From { $device }.
