# Known limits

textweaver is in beta. This page states what it does not do yet, or does not do well, so that you can decide what to rely on. Read it before you use textweaver for something important. Where a limit has a workaround or a planned fix, the next step is given with it.

## What has been tested, and what has not

- **Windows with a screen reader** is the combination that has been tested by ear: NVDA and JAWS, and a 40-cell Braille display. Two listening sessions went through the graphical version.
- **macOS and Linux** packages are built and checked automatically on every release. VoiceOver and Orca have had some basic testing, but not every release is tested with them by ear. More extensive testing is planned.
- **Other Braille displays and cell widths** have not been tried.
- **Settings marked "not yet verified"** in [the screen reader guide](screen-readers.md) have not been tried with a screen reader.

See [the accessibility statement](accessibility.md) for the full record.

## The program

- **Not code-signed.** Windows warns the first time you start it. On a Mac you remove the quarantine flag once. See [Installing textweaver](install.md).
- **No native Windows ARM64 package is planned.** On a Windows computer with an ARM processor, use the x86-64 package: Windows runs it under emulation.
- **Updates are your choice.** textweaver checks for a new release only if you say yes, at most once a day, and never downloads without asking. You can also update with `tw update`, the scripts, or a new download ([Updates](updates.md)). Packages are not code-signed or notarized, so each is checked against the release checksums instead.
- **On Windows, use `tw` in a terminal, not `textweaver.exe --tw`.** `textweaver.exe` is a windowed program, so a terminal does not wait for it: `textweaver.exe --tw` runs the terminal reader in that terminal, but the prompt returns at once and competes with it for the keyboard. `tw.exe` starts it and waits, as a terminal expects ([The command line](command-line.md#one-program)).
- **No guided first-run tour.** The [quick start](quickstart.md) is a document you open and read.
- **Some translations are not reviewed.** The interface has six languages. Native speakers have checked English, and Spanish as it stood in beta 5. German, French, Portuguese, and Arabic have not been checked yet. The 140 messages that are new or reworded in beta 6 (mostly the reasons a live source is down and why a join link does not read, then an EPUB's accessibility information, the caption transcript's minute headings, and the names of spelling marks) were translated into all five languages in one pass before the release, and no native speaker has checked them in any of the five, Spanish included. The messages that are new or reworded in beta 7, more than 1,100 of them (Morse code keying, setup, practice and the code tree, book catalogs and position sync, and the output device list, among others), were translated the same way and are unchecked in the same way. Two help topic names inside one message, "Troubleshooting" and "No speech at all", stay in English, because the guides are in English. Feedback on any translation is welcome: use Help, Report a problem, or the [issue tracker](https://github.com/leavesofgrass/textweaver/issues).
- **Settings, keys, and file formats may still change** between releases. Read the [changelog](https://github.com/leavesofgrass/textweaver/blob/main/CHANGELOG.md) before you update.

## The graphical version

These limits apply to the textweaver app (`textweaver`). The terminal reader does not have them, unless stated.

- **The mouse wheel stops near the cursor in a very long document.** It scrolls within the text the app holds around the cursor, about 120,000 characters; `j` and Shift+J scroll on to the document's ends ([Scrolling and line numbers](gui.md#scrolling-and-line-numbers)).
- **Highlight names do not reach NVDA or JAWS in the app.** The app draws each highlight name in its own color and shape and gives its accessibility tree the name in words on the text it covers, but the Windows adapter has no way to pass that note to UI Automation, which has no text attribute for a free-text note on a range of text. NVDA and JAWS on Windows therefore say nothing about a highlight's name while you read. The highlights list says each highlight's name.
- **Spelling and grammar marks in the app have not been heard by ear.** In edit mode they reach UI Automation as spelling and grammar errors, which NVDA reports with its Document Formatting setting for spelling errors on. This was checked by computer only. Whether JAWS announces them is not confirmed, and a run's description ("Misspelled", "Writing suggestion") does not reach either screen reader on Windows. Use Alt+M and Ctrl+F8 to move between marks ([Spelling marks and text direction in the app](screen-readers.md#spelling-marks-and-text-direction-in-the-app)).

## Braille

- **The Braille view is for looking, not for a Braille display.** It draws braille dots on the screen in the textweaver app, for learning and teaching, and sends nothing to a display or to a screen reader. In the terminal reader it shows Unicode braille in self-voicing mode only.
- **Contracted braille needs liblouis.** Without it, the Braille view and BRF files from the reader show uncontracted braille and say so ([The Braille view](reading-aids.md#the-braille-view)).
- **The print line under contracted braille is approximate when liblouis's library cannot be loaded.** The print line is exact when textweaver finds liblouis's library beside the `lou_translate` program. Without it, the program alone does not say which print each cell came from, so textweaver pairs them word by word, and a contraction that takes shape only at the end of a word is shown over the whole word.

## Live documents

- **A live source only receives.** It subscribes and never publishes, so a live document cannot change what the broker holds, and a message cannot delete an entry; the sender publishes the whole log again without it ([Running the broker for a live log](live-broker.md#example-messages)). Sending is separate: `tw publish`, or Publish a check-in and Publish this document live in the app.
- **textweaver's own broker is small on purpose.** `tw broker` speaks MQTT 3.1.1 only (QoS 2 is passed on at QoS 1), keeps retained messages in memory only, so they are gone after a restart, sends no last will messages, and has no WebSocket listener or bridge. A reader that falls 1,024 messages behind is disconnected. Accounts are read when the broker starts, so a change needs a restart ([textweaver's own broker](live-broker.md#textweavers-own-broker)).
- **The broker inside the app has no account editor.** Start your broker reads `broker.toml` as `tw broker` does; accounts are added and removed with `tw broker account`, and read when the broker starts. With a join code, the session has a key of its own, so readers who pinned the broker's usual key cannot connect until the join code is turned off.
- **A shared document is one document per source.** A source showing a shared document leaves out log entries that arrive on it, and says so once. A document is shared again only when it is saved in edit mode; sharing follows one document at a time, and the broker inside the app keeps retained messages in memory, so a restarted broker has no revision until the next save.
- **MQTT 3.1.1 only.** A broker that accepts only MQTT 5 is refused in words. Mosquitto and most brokers also speak 3.1.1. The connection is plain TCP, with or without TLS; WebSockets and client certificates are not supported.
- **"System" TLS means the bundled authorities,** Mozilla's list that textweaver carries, not your operating system's certificate store. A broker with a certificate from a company or school authority needs `tls = "ca_file"` with that authority's file. Certificate checking cannot be turned off.
- **One live source is open at a time,** and a log always opens as a list; switch to the table with `Alt+Shift+F12`.
- **Sources are written by hand for anything beyond the basics.** The live source form holds the name, host, encryption, port, topic, user name, and view. Field mapping (labels, units, decimals, value words, order, and which changes are announced), `id_field`, and `stale_after_seconds` are edited in `settings.toml` or come in a live source file, apart from the per-field show and speak choices, which have commands. Editing a source in the form keeps them.
- **In the textweaver app, the live source form's field count can lag** when a choice adds or removes the CA file field: the label read with the field ("Encryption, 3 of 7") keeps the old count until you move to another field. What is said when the choice changes is current.
- **A log holds 20,000 entries** and the values view 2,000 fields; more are left out, and textweaver says so. Messages over 256 KiB, and binary messages, are left out.
- **Not yet checked by ear.** Live announcements on a Braille display, and NVDA's and JAWS's message times with a live log, have been tested by computer but not on a Mantis Q40 at a real net ([Using textweaver with a screen reader](screen-readers.md)).
- **There is no webcam scanning for join QR codes.** Scan the code with a phone, or save a photo of it and use Join from a QR image.
- **Wrong join codes can turn a session's code off.** After 200 wrong join codes in one broker session, the join code stops working for everyone, so someone guessing can end a session's joining early; accounts keep working. Start the broker again for a new code.
- **On Windows and macOS, a plain listener on a 100.64 address always warns.** The broker counts a 100.64.0.0/10 address as Tailscale only when it finds a Tailscale network interface, and it can look only on Linux so far. Use TLS, which needs no such check.
- **On Windows, the broker's key and accounts take the data folder's permissions.** `broker-key.pem` and `broker.toml` are written owner-only on Linux and macOS. On Windows they inherit the folder's access list, which under your profile is yours alone; a data folder moved with `TEXTWEAVER_HOME` to a shared drive may let other accounts on the computer read them.
- **A join code lasts one broker session.** The session's key is held in memory, so the code stops working when the broker stops, and a new run makes a new code. A QR code, like the code, lets anyone who sees it join until then.
- **Join from a QR image refuses large pictures.** An image of more than 40 million pixels (width times height) is not read, in a file or on the clipboard; you are told to crop it to the code. A clipboard image with a side over 16,384 pixels is refused too.
- **A terminal can still keep a copied join code.** Copy the join code marks the text private for the system clipboard, but a terminal that receives copied text through its own escape sequence (OSC 52, usual over SSH) decides for itself what to keep, and textweaver cannot mark it.
- **Some live errors still mix languages.** Why a connection failed, and why a join link does not read, are in the message catalog, but the system's own words inside them (a network or file error) stay in English, as everywhere in textweaver. Why the credential store failed is still in English inside a translated message.
- **A quiet topic and a forbidden topic look the same** to textweaver, since Mosquitto accepts a subscription its access list denies. After `quiet_hint_seconds` it says so once, in words.

## Obsidian notes and vaults

- **Obsidian Bases are not supported, and plugins are not run.** A Bases file is not opened as a database, and a plugin's query block is read as the text it is. Dataview `key::` fields are read by the `tw vault` commands (import and `properties`), not by the reader.
- **A vault is the nearest folder holding `.obsidian`.** A note in no vault resolves links only in its own folder and below, and a link never leaves its vault ([Obsidian vaults](vault.md#read-vault-notes-in-textweaver)).
- **The vault index is bounded:** at most 20,000 notes, 4 MB a note, and 256 MB in all. A canvas is read up to 5,000 cards and 20,000 connections.

## Reading and speech

- **Cloud voices, Coqui, Festival, and Qt Speech** are not offered.
- **Eloquence and DECtalk** need your own licensed copy. textweaver does not include them.
- **DAISY audio timing in MP3 books is untested on real books.** The playback of a talking book's recorded narration is tested with built files and with WAV clips. How accurately the highlight follows the clips in a real DAISY book whose audio is MP3 has not been checked. If the highlight drifts, set **Book audio** to **speech only** ([Talking books](reading.md#talking-books-the-recorded-narration)) and report the book's source and format.
- **The browser preview leaves out raw HTML by default, and a preview that follows your saves blocks remote images.** Scripts and unsafe HTML in a document are left out unless its folder is in Trusted preview folders, and a page served for following loads images only from your computer ([Preview in the browser](editing.md#preview-in-the-browser)). A document that relies on a script, or on an image from the web, previews without it. Export to HTML is unchanged.
- **With a Piper voice, the rate reached falls short of the rate asked for from about 300 words a minute up.** Measured with one voice (en_US-joe-medium) on one passage of 118 words, reading speed taken as written words over audio length (pauses included): asking for 300 words a minute gave 234, 400 gave 282, 500 gave 309, and 600 gave 342. textweaver still reports the rate you asked for. Other voices were not measured, and nothing below 300 was.
- **Source code** opens as plain text. It is not read as a structured document.
- **CW sends messages in Morse code too.** With CW as the engine, textweaver's own messages are sent in Morse code; use a screen reader for messages in speech. Repeat sentence slower does not slow CW down ([CW](cw.md)).

## Morse code keying

- **Some codes are shared by two characters.** Where the text goes decides which one is typed: BT is a paragraph in the document and `=` in a one-line place, AR is `<AR>` in the document and `+` in a one-line place, AS is `<AS>` in the document and `&` in a one-line place, and Shift reverses this. CT and KA are always `<CT>`, KN is always `(`. The letters a-grave and a-ring share one code, which is always typed as a-grave ([Codes that two characters share](cw.md#codes-that-two-characters-share)).
- **The palette code is the Backspace code with one more dah.** A dah too many after the Backspace code opens the command palette instead of erasing a character ([The codes for editing](cw.md#the-codes-for-editing)).
- **A terminal that sends no key releases cannot key from keys.** The terminal reader judges this from the events it receives: when key presses and releases arrive together three times with no real release among them, it concludes the terminal sends none, and says so. Mouse buttons and MIDI still key. The Windows console and terminals with the kitty keyboard protocol report releases.
- **A Control key alone gives a terminal no event.** The Control keys as paddles (the VBand and Vail adapters) work in the terminal reader only where the terminal reports Control pressed and released on its own. The graphical app reports them.
- **Two MIDI inputs with the same name are opened together or not at all.** When the system gives them no identity of their own, textweaver cannot tell them apart. If the saved name fits several such inputs it opens none and says so.
- **Beta 6 replaces a keyer type it does not know with iambic B.** A keyer type that a newer version of textweaver wrote, and that reaches beta 6 through sync, is read by beta 6 as iambic B.
- **Beta 6 practices only by copying.** Beta 6 has no practice mode setting. A practice mode of listening or echo that reaches beta 6 through sync does nothing there: every round on beta 6 is copied.
- **Beta 6 makes a practice group of 1 into 2.** Beta 6 corrects a group size of 1, reaching it through sync, to 2. If beta 6 then saves its settings, the 2 can sync back, and the newer version practices in groups of 2 until the size is set to 1 again.
- **Beta 6 uses only Learn CW Online's character order.** Beta 6 has no choice of order. CW Academy's order or your own, reaching beta 6 through sync, does nothing there: its Koch rounds use Learn CW Online's order and that order's lesson.
- **The sidetone needs a speech engine that plays its own audio.** There is none with the silent engine or when a screen reader speaks for textweaver.
- **The adapters were tested from their manuals, not with the hardware** ([Adapters](cw.md#adapters)).
- **Tap keying is not iambic.** A key set to tap sends one dit or one dah for each press, from a queue of at most eight; a press beyond that is dropped and said. Holding both keys does nothing more, and the dit and dah memory and the repeat pause do not apply. In testing with one Bluetooth page turner, tap keying worked but was slow to respond.
- **Keyboard keys felt less responsive than MIDI in testing.** The delay of a keyboard adapter or a page turner has not been measured. textweaver times a keyboard key when its window receives it. Use a MIDI mode where there is one; see [The ways to key](cw.md#the-ways-to-key).

## Book catalogs and position sync

- **The chapter numbering of position sync has not been checked against a real KOReader device.** textweaver sends an EPUB place as `/body/DocFragment[N]/body`, with N counted from 1 over every item of the book's reading order, covers and navigation pages included. A place from KOReader may land on a neighboring chapter until this is tested with one. See [Position sync](position-sync.md#what-a-place-is).
- **A place from another device picks a chapter, not a spot in it.** Only a place written by textweaver itself moves to an exact place.
- **Only the very same file matches between devices.** A converted or edited copy is another book.
- **The key sent to a sync server is the credential.** On plain HTTP it can be read on the network, so textweaver asks before it is sent.
- **A failed send is kept for 28 days, and sent again only for the book that is open.** A place kept for a book you do not reopen within 28 days is dropped unsent.
- **No account is made on a sync server from textweaver.** Make the account on the server.
- **Protected, borrowed and bought titles are never downloaded.** Their rows say so, and the web page opens in your browser.
- **What only a listening and Braille test settles is not claimed.** How well NVDA, JAWS and a Braille display read the catalog list, the form and the questions has not been tested by ear.

## Morse code practice and the code tree

- **Listening and echo practice need a speaking voice.** While CW is the speech engine they are refused, with "Listening needs a speaking voice. CW is the speech engine." or "Echo practice needs a speaking voice. CW is the speech engine." Copying and sending work with CW as the engine ([Troubleshooting](troubleshooting.md#listening-or-echo-practice-does-not-start)).
- **An order of your own can judge only four prosigns.** AR, AS, BT and KN may be written in angle brackets, and each counts as the character that shares its code. Any other prosign, SK and BK among them, is left out and named, since a practice answer folds every other prosign to one stand-in and cannot tell them apart. CW Academy's shipped order leaves the prosigns out for the same reason ([An order of your own](cw.md#an-order-of-your-own)).
- **The listening answer is cut to 40 characters on the status line.** A long answer is cut at a character boundary and ends "and more" there; textweaver's own speech says it whole. A terminal screen reader that reads the status line hears the cut line ([A listening round](cw.md#a-listening-round)).
- **Word-gap timing for practice is not built.** Stretching only the gaps between words, for practice, needs a timing that can differ for one utterance. It is on the [roadmap](roadmap.md).
- **Morse code features are off for a new user.** Nothing about Morse code is shown until Morse code features is turned on in Settings, under Voice and speech. textweaver turns it on once for a reader whose settings already show Morse code use.
- **The learning tools are off for a new user, and for a user who only opened the tree.** A practice record turns them on; the tree leaves no record. Turn them on with Tools, Morse code, Morse learning tools ([Turn the learning tools on](cw.md#turn-the-learning-tools-on)).
- **Turning keying on during a copying round ends the round.** The command that turns keying on leaves the practice prompt, and practice then says "Practice stopped: its prompt closed." Turn keying on first, then start the round. A sending round turns keying on by itself ([Practice and keying](cw.md#practice-and-keying)).
- **In the code tree's rows, a single click only focuses a row, and a double click acts like Enter.** In the drawing in the graphical app, a single click on a place, or a screen reader's Click on its item, moves the place ([Walk by clicking](cw.md#walk-by-clicking)).
- **In a graphical app window about 480 pixels tall, the drawing shows only the current place.** Its parent, its children and the lines between them are off the drawing. The six rows and the items a screen reader reads do not depend on what is drawn, so nothing is lost to the keyboard or a screen reader.
- **On Windows, the code tree's items report a position but not a set size.** The drawing sets the size of each set on each item, and the Windows adapter reads the size from the container, so a screen reader may say a position without "of 2". This comes from reading the adapter, not from a trial with a screen reader.
- **The tree's levels and set sizes have not been checked on Linux.** The levels are counted from zero in the accessibility tree, and the Windows adapter adds one; how the Linux adapter reports them has not been looked at.
- **Three places say "from empty" without saying which empty place.** The description of the error sign's place (eight dits), of the empty place of eight elements that leads to SOS, and of the place for SOS says "Dit branch from empty.", because the code of the parent does not fit 40 cells. The item's own name carries its whole code, so nothing is lost.
- **Keyed steps past 32 elements cannot be shown.** A code holds 32 elements. Elements keyed after the 32nd change nothing in the tree and are not said.
- **What only a listening test settles is not claimed.** How the tones sound, whether NVDA and JAWS read each changed row once and in time with the keys, and how the sending pause feels on a real key have been tried only in tests with stand-ins, not by ear.

## Documents

- **Translating a document** is not offered.
- **RAR archives** do not open. ZIP, TAR, and 7z do. Extract a RAR archive first; the message says so.
- **Caption files** (SRT and WebVTT) are read for their words: positions, colors, and WebVTT regions are left out, the time is said only by the heading every five minutes, and Advanced SubStation Alpha (`.ass`) files, which textweaver writes, are not read.
- **An EPUB's accessibility information** is what its publisher claims. textweaver says it but does not check it against the book.
- **Scanned pages** are read by OCR, and OCR makes mistakes. Check anything important against the original.
- **Very large images are not read by OCR.** An image with a side over 20,000 pixels, or more than 150 million pixels in all, is refused before it is decoded, from the size its header declares. Scale it down or split it first.

## Output

- **A cover image for audiobooks** is not added.
- **AAC audio** is not written. Ogg Vorbis, Opus, MP3, FLAC, WAV, and M4B are.

## Study tools

- **Study cards are scheduled with SM-2 only.** Cards are made from notes, highlights, and headings, studied, graded in words, and brought back when due ([Study with cards](notes.md#study-with-cards)). A card counts as due by the clock, from half a day before its interval ends, not by the calendar day in your time zone. FSRS scheduling is dropped on purpose.
- **Anki packages carry text and grades only.** Importing an `.apkg` skips cloze notes and leaves out pictures and sound, and textweaver works out each card's schedule again from its grades, so intervals can differ from Anki's ([Take cards to Anki and back](notes.md#take-cards-to-anki-and-back)). Fill-in-the-blank cards go to Anki as Basic cards, not as Anki clozes.
- **AnkiConnect sync is dropped on purpose.** It needs Anki running with an add-on and a local network port; cards go to Anki and back as `.apkg` files instead.
- **Knowledge graphs from notes are not drawn.** Links between notes are lists instead: each note's links, "What links here", and `tw notes links` ([notes guide](notes.md#links-between-notes)). The graph exports to files that other tools draw, with a Markdown list as their text equivalent ([Export the knowledge graph](notes.md#export-the-knowledge-graph)).

## Documentation

- **If a guide contradicts what the program does, the program is right.** Please report the page, with Help, Report a problem.

## What this page does not promise

textweaver does not claim to improve reading speed, comprehension, or comfort for any condition. The reading aids are options to try. Keep the ones that help you.

## See also

- [Roadmap](roadmap.md)
- [star features not yet planned](star-gaps.md)
- [Troubleshooting](troubleshooting.md)
