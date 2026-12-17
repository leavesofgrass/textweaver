# ADR-0050: Book catalogs and position sync

- Status: proposed. **A draft for the owner's review. It binds nothing until the owner accepts it.**
- Date: 2026-12-17 (Thursday, December 17, 2026)
- Builds on: [ADR-0043](0043-menus-and-the-palette-from-one-model.md) (menus, the palette, and announcement levels), [ADR-0049](0049-sync-beyond-the-place.md) (sync through a folder, which this feature does not replace), and [ADR-0030](0030-interface-translations.md) (messages in six languages)

## Context

A reader who wants a book should be able to find it, download it and read it without leaving textweaver, and should find their place again on another device. Until now textweaver opened only files and web pages by address. Two kinds of server already exist for this: catalogs, which list books (OPDS 1 as XML, OPDS 2 as JSON), and position sync servers, which keep one place for each book and account (the KOSync protocol that KOReader uses).

Both reach the network, and both involve secrets: a password, a key, and sometimes an address that is itself a key. textweaver has promised that it sends nothing unless asked ([Privacy](../privacy.md)). The design had to keep that promise, and to be usable by ear and on a 40-cell Braille line.

## Decision

### Saved servers, one form

A server is saved under an internal name of 1 to 40 lowercase letters, digits and hyphens. One server may carry a catalog address, a sync address, or both. The settings hold the servers and never a secret. Servers are made and changed in one form, not by hand, and move between computers through a server file or a settings export that never carries a password, a key, an answer or the device identity.

### Secrets

Passwords, keys and secret addresses go only to the system's credential store, or are asked each time. They never reach the settings, an export, a server file, the log, a message, the clipboard or a saved place. Forgetting a server removes everything saved for it and keeps its books.

### Consent for each address

Plain HTTP, and a server on a private address, are each asked about once for each address, for the catalog and for sync separately, and the answer is saved with the address it was given for. A link into the reader's own network is asked about when it is met. An export, an import or a server file never carries the answers. A settings file copied by hand does, so a copied file can carry them; the yes to the quiet check is kept in the state folder and must match the switch and the catalog address, so a settings file copied alone cannot grant it; a settings file and a state folder copied together can (an open question for the owner).

### Nothing by itself, except one quiet check

Nothing is contacted until the reader opens a server or asks for a download. The one exception is the check for new books, off for each server until the reader turns it on, one request at most once in the hours of a setting (24 unless the reader changes it, from 1 to 168), only with a password that is already available, never while reading aloud. Two starter servers meant for people, not scripts, are never checked quietly.

### Downloads

Books are saved in a folder for each server, under names textweaver makes, never over an existing file. A record beside the books says where each came from and the reader's choice of sync. Protected, borrowed and bought titles are never downloaded. The format of a file is checked against its content, and archives have limits on size and entries.

### Position sync

The place is sent as the KOSync protocol defines it, with a key made from the password, which is the credential and so is asked about on plain HTTP. A place from another device picks the chapter, and an exact place only when textweaver wrote it. The reader chooses the direction for each server. Only the very same file matches between devices.

### Commands, all in the palette

Every command is in Tools, Catalogs and the command palette, with no shortcut key, so no key is taken from reading.

## Consequences

- A reader can use a home server with no encryption, but only after being told, and the answer stays with that address.
- The chapter numbering of a place has not been checked against a real KOReader device. Until it is, a place from KOReader may land on a neighboring chapter. The owner's test is the gate.
- The tests of this feature reach no outside network (they use stand-in servers on this computer) and no real credential store.
- The command line follows the same rules, through the same code as the app. A question is answered yes only by a flag made for that question and that address, and otherwise the command stops and sends nothing. A password is never an argument. An address that holds a key is given on standard input. The commands are described in [The command line](../command-line.md#catalogs-and-position-sync).
- If the owner rejects the quiet check, it can be removed without changing the rest: it is one switch for each server.

## Fallbacks

- If KOSync's chapter numbering proves wrong, send the fraction only, and say so in [Known limits](../known-limits.md).
- If a credential store is not available, passwords are asked each time.

## See also

- [Book catalogs](../catalogs.md)
- [Position sync](../position-sync.md)
- [Privacy](../privacy.md#catalogs-and-position-sync)
