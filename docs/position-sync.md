# Position sync

This guide covers keeping your place in a book between devices, through a server that speaks the KOSync protocol, the one KOReader uses. It is a different thing from [syncing between computers](sync.md), which moves your notes, settings and places through a folder you choose. Position sync talks to a server over the network, and only about the place in a book.

A server is added in the same form as a book catalog; see [Book catalogs](catalogs.md#saved-servers). One server may carry a catalog, a position sync address, or both. Position sync is off until you give a server a sync address.

## What is sent

When textweaver sends your place, the server receives:

- your user name and a key made from your password;
- a fingerprint that names the book (below);
- the place;
- the device name (**Position sync device name**, `catalogs.device_name`, "textweaver" by default, never the computer's own name) and a random device identity that stays on this computer;
- the book's file name, title and authors, where textweaver knows them, only when **Send book titles to sync** is on. It is off by default.

The key is the lowercase hexadecimal MD5 of the password, sent with the user name in two headers. The key is the credential itself, and on a plain HTTP address anyone on the network can read it, so textweaver asks first: "Sign in to sync without encryption? y or n. The key sent can reveal the password." A password you typed is never sent as it is; the key stands in for it. A wrong password is said once and is not used again until you type it again or restart textweaver. With **Sync uses the same sign-in**, the key is made from the catalog's password. If the catalog address moved while it was shared, sync keeps its own sign-in, under the catalog's user name.

## How a book is recognized

Only the very same file matches between devices. **Match books for sync by** chooses how:

- **Content** (the default): a fingerprint of the file, the partial MD5 that KOReader uses, taken from up to twelve samples of 1,024 bytes at fixed places in the file.
- **File name**: the MD5 of the file name, for a server whose other clients match that way.

A copy of a book converted to another format, or edited, is a different book.

## What a place is

- In an EPUB, the place is a chapter, sent as `/body/DocFragment[N]/body`, where N counts every item of the book's reading order from 1, covers and navigation pages included.
- In a PDF, it is a page number.
- In other documents, it is a fraction of the way through, written like `tw:0.4231`, cut to four decimal places.

A place from another device takes you to the start of the chapter it names. textweaver moves to an exact place only when the place was written in textweaver's own form. It never moves to another chapter on a fraction alone, and a fraction above 1 is ignored. When the place cannot be found in this book, textweaver says "Place from DEVICE not found here. Stayed where you were."

textweaver's counting of chapters has not been confirmed against a real KOReader device. Until you have tested it with yours, expect that a place from KOReader may land on a neighboring chapter of the same book.

## When it happens

Sync is quiet and never makes you wait.

- **Opening a book** fetches the place in the background.
- **Closing a book**, or pausing or stopping reading aloud, sends your place.
- **While reading aloud**, the place is sent on a timer, **Minutes between place sends** (`catalogs.sync_minutes`, 5 by default, 1 to 60).
- Two automatic requests are never made within 25 seconds of each other.
- **Sync my place now** (Tools, Catalogs, and the command palette) follows the direction of the book's server. With **Both ways** it fetches, then sends. With **Receive only** it fetches only, and says "Sending is off for SERVER: it only receives." With **Send only** it sends only.

A send that fails is kept, one for each book, up to 200 books and 28 days, and is sent again when you next open that book. A place kept for a book you do not reopen within 28 days is dropped unsent. A kept place goes only to the same address and the same user name it was meant for.

## When another device is further on

A place from another device is offered when it is further on than yours (**When another device is further on**, `catalogs.sync_ahead`: ask, the default, always go there, or never go there). When asked, the question waits for a pause in reading aloud, and reads "Go to chapter N, as on DEVICE? y or n". For a PDF it reads "Go to page N, as on DEVICE? y or n", and for any other document "Go to N percent, as on DEVICE? y or n". The question for a place behind yours reads "Back to chapter N from DEVICE? y or n", with "page N" or "N percent" in the same way. An offer that waits more than ten minutes is dropped with "Place from DEVICE was offered. Sync my place now shows it."

- A place that is behind yours stays silent. **When another device is behind** (`catalogs.sync_behind`) can be set to ask.
- Your own device's place is not news and is never offered.
- No, and Escape, mean "not this place": textweaver says "Kept this place." and sends nothing then. Your place goes to the server at the next close, pause or timer, and replaces the other device's place there.
- Yes moves you through the jump history, so you can go back to where you were.

The last device to send wins: the server keeps one place for each book and each account.

## The direction, for each server

**Sync direction** in More settings is one of:

- **Both ways** (the default).
- **Receive only**: places are fetched and never sent. This is the one to try first.
- **Send only**: places are sent and never move you.

## Which books sync

A book downloaded from a catalog syncs with its own server by default. The choice is kept in the download record beside the books. "No sync for this book" holds across restarts and carries to a newer copy of the book.

A book whose record is no longer trusted, because its server was forgotten or the server's downloads folder was changed, or whose record cannot be read, does not sync at all until you choose again by hand.

**Position sync for this book** (Tools, Catalogs, and the command palette) is offered for every book except a sample. What it lists depends on whether the book has a trusted download record. For a book that came from a catalog and whose record is trusted, it lists the servers that have a sync address, then "No sync for this book" and "As other books". For any other book, it lists only "No sync for this book" and "As other books". When no saved server has a sync address, it says "No server is saved. Add one in Tools, Catalogs." A sample never syncs: "No sync for a sample. Download the whole book to sync it."

A book that did not come from a catalog can be kept out of sync, by itself, and that choice stays on this computer. The server such books use is **Position sync for other books** (`catalogs.sync_other_books`), none by default.

## Settings

The settings are in [Settings](settings.md#catalogs): the direction, the match, the titles switch, the sync password as Basic sign-in, the minutes, and the two questions about places further on and behind. The direction and the others are read when a request is made. A settings import or a hand edit may leave a queued request with the old values; the next request reads them again. A record edited on disk is read again when the book is reopened, a setting changes, or a choice is set.

## What is not there

- Making an account on a sync server. Make it on the server.
- The extras of the owner's own sync server.

## From the command line

`tw position status`, `pull` and `push` do from a script what Sync my place now does for one book, with the same server, direction and answers. They fetch and send nothing by themselves when a book is opened. `push` fetches first, and stops before it goes over another device's place further on unless you say so. The commands, their flags and their exit statuses are in [The command line](command-line.md#catalogs-and-position-sync).

## If something goes wrong

- **A place does not move you.** Check the direction, the match setting, and whether the book is the same file on both devices.
- **A place lands in the wrong chapter.** See the note on counting above.
- **Sync asks for a password you gave.** The wrong password was said once; type it again.
- **Nothing happens for a book.** It may be a sample, a book with no trusted record, or one set to "No sync for this book".

## See also

- [Book catalogs](catalogs.md)
- [Syncing between computers](sync.md)
- [Privacy](privacy.md#catalogs-and-position-sync)
- [ADR-0050](adr/0050-book-catalogs-and-position-sync.md): the design, a draft for the owner's review.
- [Documentation index](README.md)
