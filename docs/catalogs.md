# Book catalogs

This guide covers finding and downloading books from catalogs: Project Gutenberg, Standard Ebooks, a Calibre, Calibre-Web, Kavita or Komga server, or any server that publishes its books as a catalog. A catalog is a list of books on a server that a program can read. textweaver understands the two catalog formats in use, OPDS 1 (an XML format) and OPDS 2 (a JSON format), and reads whichever the server sends.

Everything here is the reader's choice. Nothing is contacted until you add a server and open it, and a book is saved only when you ask for it. A server may carry a catalog, a [position sync](position-sync.md) address, or both. Position sync, which keeps your place in a book between devices, has its own guide.

## What is where

All the commands are in the Tools menu, under Catalogs, and in the command palette (F2). None has a shortcut key.

- **Catalogs** opens the list of your saved servers.
- **Switch catalog** goes to another saved server's catalog.
- **Search this catalog** and **Search all catalogs** ask for words to search for.
- **Reload** reads the level you are on again.
- **Downloads** opens the list of downloads: running, waiting, finished and failed.
- **Check for new books now** looks for new books in every saved catalog.
- **Sync my place now** and **Position sync for this book** belong to [position sync](position-sync.md).
- **Add a server**, **Add a known catalog**, **Edit a server**, **Add a server from a file**, **Save a server as a file**, **Sign out**, **Forget a saved password** and **Forget a server** manage the saved servers.

## Saved servers

A saved server is a name, an address, and the choices that go with it. Add one with **Add a server**, or pick from the starter list with **Add a known catalog**. The list of servers makes no request to any server.

### The form

**Add a server** and **Edit a server** open a form. The fields come in this order:

- **Name**: what you call the server, up to 120 characters. Servers are told apart by an internal name of 1 to 40 lowercase letters, digits and hyphens that textweaver makes for you.
- **Catalog address**: the address of the catalog. Leave it empty for a server that only does position sync.
- **User name** and **Password**: the sign-in, when the server asks for one. The password is masked and is never read back. When you edit a server, leaving the password empty keeps the saved one.
- **Remember the password**: whether the password is kept between runs (see [Passwords](#passwords)).
- **Check quietly for new books**: see [The quiet check](#the-quiet-check).
- **Position sync address**, **Sync uses the same sign-in**, and, when that is off, **Sync user name** and **Sync password**: see [position sync](position-sync.md).
- **More settings**: a second list with the rarer choices (below).

Tab and Shift+Tab move between fields; Up and Down change a choice. Enter tests the server and saves it. If the test fails, textweaver asks "Save NAME without a working test? y or n". Escape cancels, and nothing is saved.

**More settings** holds: a certificate file for a server that uses a certificate of its own, the downloads folder for this server, the wait between requests (0 to 60000 milliseconds, 250 by default), whether to prefer the newer catalog format, whether the server is included in Search all catalogs, how books are matched for sync, the sync direction, whether book titles are sent to sync, and whether the sync password is sent as Basic sign-in. It also lists, for a server where you once gave one of these answers, a switch to take the answer back: sign in without encryption, on your own network, and remembered Digest sign-in, each for the catalog and for sync.

### The starter list

**Add a known catalog** offers these, and fills in the form for you. Nothing is contacted or saved until you save the form.

- **Project Gutenberg**: the public-domain library.
- **Standard Ebooks**: carefully produced public-domain editions. Its catalog asks for an e-mail address as the user name and any word as the password.
- **Calibre**, **Calibre-Web**, **Kavita**, **Komga**: servers you run yourself. The address has a placeholder, HOST (and KEY for Kavita), which you must replace; a form with a placeholder still in it is refused.
- **Book files**: a folder of plain files on a web server, with no catalog at all (see [A home server of plain files](#a-home-server-of-plain-files)).

Project Gutenberg and Standard Ebooks are for people, not for programs that fetch in bulk. textweaver treats them as such: it never checks them quietly, and it does not fetch from them by script.

### Passwords

A password is kept in the system's own credential store (the Windows Credential Manager, the macOS Keychain, or the Secret Service on Linux), or not kept at all, when you turn off **Remember the password**: then textweaver asks each time. A password is never written to the settings file, to an exported settings file, to a server file, to a log, to a message, to the status line, to the clipboard, or into a saved place.

- **Sign out** drops the password held for this session and keeps the saved one.
- **Forget a saved password** removes the saved password. For a server such as Kavita, whose address holds a secret key, the key is the sign-in, so this removes the key as well.
- **Forget a server** removes the server and everything saved for it. Books already downloaded stay where they are. If the credential store cannot be unlocked, textweaver says that it kept a password, and tells you to unlock the store and use Forget a saved password.
- If the server's address changes, textweaver asks whether to keep the saved password: "Keep the saved password? y or n." On that question, No forgets the password, and so does Escape. A second form of the question, asked when a saved address moved to a new host, says that No holds the password back and deletes nothing: until you edit the server or forget the password, nothing is sent to the new host.

### Plain HTTP, and your own network

A password sent over an address that begins with http, not https, crosses the network as plain text. textweaver asks once for each address: "Sign in without encryption? y or n." Your answer is saved for that address, for the catalog and for sync separately, and you can take it back in More settings.

A server on a private address (your own home network) is asked about once as well: "Is this server on your own network? y or n." A catalog may link to other addresses, and a link into your own network is asked about when it is met: "Follow a link into your own network? y or n." The rule is stricter for a home catalog: a link from one home address to another address, to another port, or to another scheme is asked about. If a home server is saved by name and its download links name its numeric address, textweaver asks once for each session. A public server whose address leads you into your home network is refused unless you say yes, and a yes lasts until textweaver closes.

Move saved servers to another computer only with [export and import](#exporting-and-importing-servers). A settings file copied by hand carries the saved answers along with the addresses they were given for; the answers are never carried by an export, an import or a server file.

## Browsing

Open **Catalogs**, choose a server, and press Enter. The catalog opens as a list, one level at a time, in the same list that the library and the other lists use.

- **Enter** goes into a level, or opens the actions of a book. **Right** does the same.
- **Backspace** or **Left** goes up one level.
- **Typing** filters the rows already loaded; Backspace removes a character of the filter first.
- **Say Status** reads the details of a book row.
- **Escape** while a level is loading stops it and says "Stopped."; a second Escape leaves the catalog.
- **Delete** does nothing in the catalog list.

Each row begins with its state, then the title and author, so a 40-cell Braille line shows the meaning first: "Borrow. Moby-Dick, Herman Melville." A level that can be searched has **Search this catalog** as its first row. A level with facets has a **Sort and filter** row, and a long level ends with a row "More, page N". textweaver reads at most 200 pages and 5,000 rows of one level, keeps pages for ten minutes (64 MiB in all), and remembers your place in each server. There are no covers, and nothing is read ahead. Only http and https links are followed.

### Search

**Search this catalog** asks for words and shows the results as a level. **Search all catalogs** asks the saved servers that have it turned on (the switch is in More settings) and shows the results under each server's name.

### The actions of a book

Enter on a book opens its actions, in this order:

- **Download the newer copy**, first, when a newer copy is in the catalog.
- **Download and read**: download the book in your preferred format and open it.
- **Download for later**: download it and do not open it.
- **Other formats**, when the book comes in more than one.
- **Download the sample**, when the book has a sample.
- **Details**.
- **Open the web page**, which asks "Open the web page on HOST? y or n" and opens your browser.

### Protected, borrowed and bought books

A title that needs a loan, a purchase, a subscription or digital rights protection is never downloaded. Its row says so first, with the words Borrow, Buy or Subscribe, and its actions offer the web page and the details. A sample of such a title may be downloaded. Books that are comics made of page images are refused. textweaver does not remove protection from any book; see [Reading](reading.md).

## Downloads

**Download and read** and **Download for later** put the book in your downloads folder. By default it is `catalog-books` in textweaver's data folder, with a subfolder for each server; a server may have a folder of its own in More settings, and **Catalog downloads folder** (`catalogs.folder`) moves the whole of it. The first download adds the folder to the library, so the books are found there. Changing the folder leaves the old one in the library and says so.

The downloads folder should not be a folder that is shared or synced with other people: textweaver writes a record there (below) that it trusts.

### Names

textweaver makes the file name itself: the author's last name and the title, in lowercase letters, digits and hyphens, cut at 80 characters, with the extension of the format. A title with no Latin letters becomes `book-` and eight characters of a hash; Windows device names get `-book`; a name that clashes gets `-2`, `-3`, and so on; a sample's name begins with `sample-`. Nothing is ever written over an existing file.

### What textweaver keeps beside the books

A folder named `.textweaver` in each server's folder holds the download record, `catalog-record.json`, and the partly downloaded files. The record says, for each book, where it came from, its title, its format and size, and its choice for position sync. A record that cannot be read is set aside under a new name and a new record is started.

A download that stopped can be resumed, but only when the server gave a validator (a strong tag or a modification time) that still matches.

### The formats

**Catalog formats** (`catalogs.formats`) lists the formats Download and read takes, first one first: EPUB, DAISY, PDF, HTML, plain text, DOCX, ODT, RTF and Markdown. The file's content is checked against the format the server claimed. A format textweaver cannot read is saved only after you answer "Save the FORMAT file anyway? y or n". **Largest catalog download** (`catalogs.largest_download`) is 1024 megabytes by default, from 1 to 8192; a download over 500 megabytes asks first. An archive is refused when a member is over 256 MiB, the whole over 1 GiB, there are over 50,000 entries, or its compression ratio is over 1,000.

### The downloads list

**Downloads** lists every download. One runs at a time for each server, and two at a time in all; the rest wait. Waiting downloads are saved when textweaver closes and offered at the next start; they never start by themselves. Closing textweaver while one runs asks first.

- **Enter** starts a waiting download, answers a question it is waiting on, retries a failed one, or opens a finished one.
- **Delete** removes a row that is not running.
- **Escape** or **Delete** on a running row asks whether to cancel it.
- **Clear finished downloads** is the last row.

A download that needs a question (a link into your own network, for example) waits in the list, and the question opens only when you press Enter on its row, never in the middle of what you are doing.

### A newer copy

When the catalog has a newer copy of a book you downloaded, textweaver says so once, and the row leads with the words "Newer copy." The old file is kept. The new one is saved beside it, with the next free number in its name. Nothing is written over. A choice you made about [position sync](position-sync.md) for the old copy carries over to the new one.

## The quiet check

Each server has the switch **Check quietly for new books**, off until you turn it on, and turning it on asks a question. With it on, textweaver looks for new books about two minutes after it starts, and not again within **Hours between new book checks** (`catalogs.check_hours`, 24 by default, from 1 to 168). It never checks while it is reading aloud.

- A check makes one request: the catalog's own list of new books when the first page names one, and the first page otherwise. It sends only a password that is already remembered, and skips a server whose password is asked each time, held back, signed out, or whose plain HTTP question has not been answered.
- A refused password stops the checks for that server until you sign in by hand. With no network, the check is skipped.
- The first check only records what is there. New books are said from the second check on, and for a list of new books from the third.
- What textweaver remembers is a set of hashes, with no titles, user names, passwords or keys.
- **Check for new books now** reads every saved catalog, including those with the quiet check off, ignores the hours, and never asks for a password.

## A home server of plain files

For a folder of books on a home server with a sign-in over plain HTTP (an address such as http://192.0.2.10/books/, with Ada Example as the user):

1. Choose **Add a known catalog**, then **Book files**, or **Add a server**.
2. Enter a name, the address, and the user name. Type the password.
3. Answer the questions: the server is on your own network (yes), and the sign-in is without encryption (yes, if you accept that on your own network).
4. Enter tests and saves. Open it from **Catalogs**.

## Exporting and importing servers

**Save a server as a file** writes a file ending in `.twcatalog` that holds the server's name, address and settings. **Add a server from a file** reads one (up to 64 KiB) and adds the server as a new one. These files and a settings export carry user names and server names, never passwords, keys, saved answers or the device identity. A server added from a file always gets a new internal name and starts with every answer off, so each question is asked again. Importing settings can replace the saved servers; passwords of servers it drops remain in the credential store until you use Forget a saved password or the system's credential manager.

## Settings

The catalog settings are in [Settings](settings.md#catalogs) and in the [settings reference](settings-reference.md#catalogs). The servers, the downloads folder, the device name and identity and the server for other books stay on this computer; the formats, the largest download and the check hours sync between computers.

## If something goes wrong

- **A server does not open.** Say Status or the message on the status line names the reason. Check the address, and whether a plain HTTP or own-network question was answered No.
- **Nothing is sent to a server, and textweaver says it is held back.** Its address moved. Edit the server, or use Forget a saved password.
- **A password is asked again each time.** Remember the password is off, or the saved password was forgotten.
- **A book is not offered for download.** It needs a loan, a purchase or a subscription, or is protected.
- **The download stops.** The server may not allow resuming. Retry it from the Downloads list.
- **A book was not found as a newer copy.** The check compares what the catalog names; a changed title is a new book.

## See also

- [Position sync](position-sync.md): your place in a book, between devices.
- [The library](library.md): the books you downloaded appear there.
- [Privacy](privacy.md#catalogs-and-position-sync): what leaves your computer.
- [Command line](command-line.md): `tw` commands.
- [Settings](settings.md): every setting.
- [Documentation index](README.md)
