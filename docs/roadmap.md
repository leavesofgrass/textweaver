# Roadmap

textweaver aims for terminal-first Markdown reading and authoring, with speech and word highlighting that never stall, drift, or lose your place. It should be fast on large files, work the same on Windows, macOS, and Linux, and offer a graphical version for readers who want one, without giving up any of that.

This page summarizes where the project stands. For the full history of decisions, see the [ADRs](adr/README.md); for what changed release by release, see [CHANGELOG.md](../CHANGELOG.md).

## What works today

- **Reading and speech.** Reading pauses briefly after headings, paragraphs, and list items, and speaks medical and scientific text (identifiers, units, error-prone abbreviations) as a clinician would. The terminal reader and command-line tool (both `tw`, part of the one program, `textweaver`) read large files fast, with word highlighting that follows the audio exactly, never guessing. An all-Rust graphical version (the textweaver app), built on Xilem, runs on Windows, macOS, and Linux, with native menus and a command palette shared with the terminal reader. Speech engines: ETI-Eloquence, Windows SAPI5 voices, Apple's voices, espeak-ng, speech-dispatcher, DECtalk, and Piper neural voices with model-accurate word timing.
- **The interface.** Menus (F10) and a command palette (F2) built from one shared list of commands, in six languages. A file browser walks folders and archives as one list, for opening a document or choosing a folder for another command. Batch conversion runs a whole folder to a chosen format in the background.
- **Formats.** Text, Markdown, HTML, PDF, EPUB, DOCX, RTF, ODT (including tracked changes and comments), LaTeX, DAISY 3 and 2.02, PowerPoint, spreadsheets, archives, email, saved web pages, caption files (SRT and WebVTT), Obsidian notes, JSON, SVG drawings, content MathML, and Jupyter notebooks all open natively. OCR reads scanned PDF pages and images, in process by default, with no network access needed for the base features. PDF comments become notes, and PDF links, filled-in forms, and scanned tables are read.
- **Writing.** Edit mode with structure-aware navigation while typing, spell check, an outline, clipboard support, find and replace, templates, citations (DOI, ISBN, and PubMed ID lookup, CSL formatting, insert-as-you-write), and dictation that types what you say, phrase by phrase, in the reader and the textweaver app's edit mode.
- **Output.** `tw convert` and in-reader export write HTML, EPUB, DOCX, braille (BRF), and tagged PDF, including publishing templates (APA and AMA manuscripts, large print, dyslexia-friendly, high contrast) and audio export with subtitles and chapters. FLAC, WAV, MP3, and Opus audio export need nothing else installed; M4B needs ffmpeg, which textweaver fetches for you when you agree.
- **Math.** LaTeX and ASCIIMath are parsed, spoken, shown as MathML, and available in Nemeth and UEB braille.
- **Reading aids.** RSVP, bionic reading, a reading ruler, text spacing, dyslexia-friendly fonts, difficult-word marking, reading level, and syllable display, all drawn in the terminal reader and the textweaver app.
- **Accessibility.** Three accessibility modes (self-voicing, hybrid, and screen-reader), listened to with NVDA and JAWS and a Braille display on Windows, with automated accessibility checks on Windows and Linux on every release. VoiceOver on macOS and Orca on Linux have had some basic testing, and more extensive testing is planned. See the [accessibility statement](accessibility.md). Six interface languages, including right-to-left layout. Braille output carries typeform and capitals indicators, and tables in three layouts.
- **Study tools.** Offline dictionary lookups, reading statistics, settings profiles, extractive summaries with no downloaded model, notes and highlights with Obsidian vault export and import, and a document's title, author, DOI, and ISBN editable by hand.
- **Book catalogs and position sync.** Saved servers for OPDS catalogs, browsing, search and downloads, a quiet check for new books you turn on, and your place in a book kept through a KOSync server ([Book catalogs](catalogs.md), [Position sync](position-sync.md)).
- **Sync between computers.** Notes, highlights, bookmarks, reading places, the reading queue, statistics, settings, and word lists stay in step through a folder you choose, such as Syncthing or a USB stick, with no account and no server ([Syncing between computers](sync.md)).

See the [features page](site/features.html) for the full, current list with each item's status, and [star features not yet planned](star-gaps.md) for a detailed comparison with textweaver's predecessor.

## What beta 1 adds

Beta 1 follows the last alpha with the features below. Each is described in its own guide.

- **Study.** Study cards made from notes, highlights, and headings, graded in words and scheduled with SM-2, synced with your notes, with `tw study due`; a self-test from the study sheet that can be answered aloud; recall prompts at the end of a section ([Study with textweaver](notes.md#study-with-textweaver)).
- **Marks.** Named highlights (Alt+1 to Alt+5), each with its own color and shape in the terminal reader and its own typeform in braille files; links between notes, `tw notes links`, and an export of the knowledge graph to JSON, DOT, GraphML, Mermaid, PlantUML, CSV, or a Markdown list ([Bookmarks, notes, and highlights](notes.md)).
- **Review and editing.** Tracked changes and comments in a list, accepted or rejected one at a time or all at once, `tw changes`, and your own edits saved to a Word file as tracked changes; find and replace with regular expressions and a panel in the graphical version; paste as Markdown or as plain text, and a context menu; a preview of the reading view in the terminal reader ([Reading](reading.md#tracked-changes-and-comments-ctrlshiftj-or-alta), [Writing and editing](editing.md)).
- **Formats.** Org, reStructuredText, MediaWiki, DokuWiki, and Jira markup read and written through carta; braille files (BRF) that open as books; DAISY 2.02 books opened from their folder, with the narrator's recording played where the book has one; polished HTML pages that take their typography from your reading settings ([Converting documents](converting.md)).
- **Speech.** eSpeak NG runs in its own process on Windows, and a layer plays recorded audio in place of speech ([Speech engines and voices](speech.md)).
- **The graphical version.** Customizable header and toolbar buttons, offline guides under Help with one search over commands, keys, settings and guides, and a keyboard list and command palette with a filter, groups, and short rows ([The textweaver app](gui.md)).
- **Updates and packages.** One download per system holding the app and `tw`; an update check that asks first, `tw update`, and Help, Check for updates ([Updates](updates.md), [Installing textweaver](install.md)).
- **Components.** ffmpeg, liblouis, and Pandoc fetched for you; a components folder searched first for helper programs, your own components source (including a private GitHub repository), and an unpack action for archives ([Optional components](components.md)).

## What beta 3 adds

These were planned for earlier betas and arrive in beta 3:

- One program: `textweaver` opens the textweaver app, `tw` runs the terminal reader and the commands, and `textweaver-gui` is gone ([Installing textweaver](install.md)).
- F11 is full screen in the app, and the rate keys are + and - while reading, as in the terminal reader.
- A Start dictation button in the app's edit mode; Escape leaves edit mode; the Edit button on the toolbar becomes Done editing while you edit, and leaving edit mode keeps the cursor's place ([Writing and editing](editing.md)).
- Anki import and export: study cards travel as `.apkg` packages ([Take cards to Anki and back](notes.md#take-cards-to-anki-and-back)).
- The reading queue, which syncs between computers, and the review list ([The library](library.md#the-reading-queue)).
- Pause and resume for dictation, with dictation buttons in the textweaver app.
- A color and a shape for each highlight name in the textweaver app, and Markdown paste on macOS and Linux.
- One engine host built into `tw` and the app, in place of separate helper programs for each engine.
- Ctrl+Shift+V pastes as plain text in the app, and Choose a voice moves to Ctrl+Alt+V.
- The shortcut name "textweaver app".
- The full rewrite of the guides. Beta 1 and beta 2 correct wording and keep every guide current; beta 3 rewrites them for a university-level reader throughout.

## What beta 4 adds

- **Following links** to other documents, with Back and Forward across them ([Follow a link or a footnote](reading.md#follow-a-link-or-a-footnote-enter-or-altshiftf)).
- **Every command in the app.** Scrolling by line and line numbers, once the terminal reader's alone, work in the textweaver app ([Scrolling and line numbers](gui.md#scrolling-and-line-numbers)).
- **Obsidian notes read as Obsidian writes them.** Highlights, comments, task statuses, inline footnotes, embeds, and Mermaid diagrams; links and embeds resolved across the whole vault, block links, properties, backlinks, unresolved links, tags, and canvases; and in edit mode, insert wiki link, toggle task, cycle task status, and insert callout ([Obsidian vaults](vault.md), [Writing and editing](editing.md#obsidian-notes-wiki-links-tasks-and-callouts)).
- **The Braille view,** braille dots drawn in the app for learning and teaching, with the braille grade setting that also decides contracted braille in BRF files ([The Braille view](reading-aids.md#the-braille-view)).
- **CW (Morse code).** A speech engine, keying Morse code from a key or paddle into a document, Koch-method practice, and `tw cw monitor` and `tw cw ports` ([CW](cw.md)).
- **Selecting with the mouse** in the textweaver app, in reading and edit mode ([Selecting with the mouse](gui.md#selecting-with-the-mouse)).
- **Settings organized by task.** Short sections that follow the speech engine, with All settings and a search, the same in the terminal reader and the app ([The settings screen](settings.md#the-settings-screen)).

## What beta 5 adds

- **Live documents.** Any MQTT broker and topic opens as a document that grows while you read it: a log with one entry per message, as a list or a table, or the current values of a sensor, one line per field. New entries reach a screen reader and a Braille display without moving your place, and textweaver saves the log as JSON. A live source only receives ([Live documents](live-documents.md)).
- **Publishing, and textweaver's own broker.** `tw publish` publishes a Markdown or text file as a live document, again on each save, or with `--check-in` one entry. `tw broker` is a small MQTT broker with accounts for readers and loggers, TLS with a pinned key, and a join code for a quick session. The textweaver app runs the same broker (Tools, Live documents, Your broker) and publishes into it, or through a live source, with Publish this document live and Publish a check-in ([Running the broker for a live log](live-broker.md)).
- **Joining by link or QR code.** A join link, `twjoin://HOST:PORT/CODE?topic=TOPIC`, carries the broker's address, the join code and a shared document's topic. It can be copied and pasted into the live source form, saved or shown as a QR code (`--qr` on `tw broker` and `tw publish`, Show the join QR code in the app), and read back from an image on the clipboard or in a PNG or JPEG file (Join from a QR image, `tw join-qr`). The join code field is masked, with a Show choice on `F3`. Scanning with a webcam is not built ([Known limits](known-limits.md#live-documents)).

## Shelved

One piece of planned beta 4 work is set aside for later. It has no date. The research and a spike are kept for when the work is taken up again. (Live data from MQTT and a built-in broker were shelved too, and are in beta 5.)

- **Live captions (CART):** receiving and sending streamed captions for deafblind readers, with discovery and pairing of devices. The broker it would use is in beta 5.

## Beta 6

Beta 6 was about trust and about the reading core. It repaired three security problems found in beta 5 (the broker's login limits and the join code's guessing budget, a browser preview that leaves out scripts by default, a question before a link to another computer, and private clipboard text for join codes), made the development loop cheaper and its checks match the ones CI runs, and cleared up wording and documentation that disagreed with the program. It also worked on the reading core: faster large documents and live logs, scrolling to the ends of a very long document, an EPUB's accessibility information in the overview and `tw info`, caption files as transcripts, PubMed IDs in references, math in Portuguese, and spelling and grammar marks that reach NVDA through UI Automation (not yet checked by ear, and not confirmed for JAWS). Piper speech at high rates has been measured, and it falls short of the rate asked for from about 300 words a minute up ([Known limits](known-limits.md#reading-and-speech)); whether to change it waits for a listening test.

## Beta 7

Beta 7 is about Morse code. It adds keying from a MIDI input, from keyboard keys and from the mouse buttons, with a guided command to find your key by pressing it, and one to choose it from a list; six keyer types, weighting, a keying speed of its own, and decoder options; accented letters and more prosigns; keyed text that lands in the document, in prompts, in find and replace, in the command palette and in list filters, with what lands nowhere spoken, and with no edit mode needed to turn keying on; six codes for editing (Shift, Backspace, Enter, Space, Escape and the command palette), so the key alone can edit; a sidetone that follows the sound output device, which is now chosen from a list in Settings; learning tools in one menu, Tools, Morse code, behind a switch that is off until you turn it on; practice by copying, sending, listening and echo, with call sign and document drills, a choice of character orders, choosing the Koch lesson, a session reminder, a record of the characters you miss and confuse, and a progress list that names them; the Morse code tree, the code table to walk by keyboard, Morse key or mouse, with a whole view and a follow view and a size you can change; eleven keying comfort settings and a comfort check that says what your key does and offers settings that fit; and Morse settings in five sections of the settings screen ([CW](cw.md)).

Beta 7 also adds two ways to keep reading across sources and devices. Tools, Catalogs lists your saved OPDS book catalogs, such as Project Gutenberg or a Calibre-Web server: you browse and search them, download a book into your library, and let textweaver check quietly for new books; `tw catalog` does the same from a terminal ([Book catalogs](catalogs.md)). Position sync keeps your place in a book between devices through a KOSync server, from Tools, Catalogs and from `tw position` ([Position sync](position-sync.md)). Four dependency versions that had been withdrawn from the crate registry were replaced as well.

## Beta 8

Beta 8 is a small release. It puts every Morse code feature behind one checkbox, Morse code features, off for a new reader, so that readers who never use Morse code never meet it ([Turn Morse code features on](cw.md#turn-morse-code-features-on)). It adds tap keying, for keys that send press and release together, as many Bluetooth page turners do ([Tap keying](cw.md#tap-keying-keys-that-send-press-and-release-together)). It uses less memory, and it brings the dependencies up to date, among them a file watcher fix for Windows and a security fix in the HTML sanitizer.

## Morse learning, not yet built

Beta 7 puts the learning tools in one menu behind a switch, and adds listening and echo practice, a choice of character orders, choosing the Koch lesson, a session reminder and a progress list ([Learning Morse code](cw.md#learning-morse-code)). These ideas came out of the same research and are not built. None is promised.

- **Word-gap timing for practice.** Stretching only the gaps between words, instead of every gap. It needs a timing that can differ for one utterance, since the CW timing is one setting for the whole program and practice must never change reading.
- **Response time as a second weighting.** Characters you are slow to answer come up more often, beside the characters you miss. It needs a timing of each single answer.
- **Timing feedback on sending.** Words on how even your dits, dahs and gaps were: weight, ratio and the length of the gaps.
- **A call sign speed ladder.** Call sign practice that speeds up after each right answer and slows after a miss.
- **Contact scripts.** Practice that follows the lines of a typical contact, and a pile-up drill.
- **SK and the other prosigns in an order of your own.** Only AR, AS, BT and KN can be judged today, because a practice answer folds the others to one stand-in.
- **A Morse category of its own in the keyboard reference.** The Morse commands are listed with others by what they do, and could be listed together.

## Being built next

- **Stabilization:** fixes from hands-on test sessions, a long soak test, a clean run of the nightly workflow, and native-speaker review of the German, French, Portuguese, and Arabic translations (English and Spanish are checked).

## Not in the 0.1 series

The 0.1 series ends with a feature-complete final alpha or beta. None of these is in it, and none is promised for later. The [known limits](known-limits.md) page lists what does not work yet.

- Document translation.
- Obsidian Bases.
- Quick-open for feeds, Wikipedia, and PubMed.
- More speech engines (Coqui, Festival, Qt Speech).
- Full SSML. Pauses after headings, paragraphs, and list items, and the break tag, already work.
- AAC audio export, and a cover image for audiobooks.
- A plugin system.
- A guided first-run tour. Help, Quick start opens the quick start.
- Source code read as a structured document, rather than plain text.
- Concept extraction from notes. The knowledge graph itself exports already ([Export the knowledge graph](notes.md#export-the-knowledge-graph)).

Dropped on purpose: AnkiConnect sync, FSRS scheduling, and cloud speech engines. [star features not yet planned](star-gaps.md) marks each dropped item.

## See also

- [Known limits](known-limits.md)
- [star features not yet planned](star-gaps.md)
- [Releasing](dev/releasing.md)
- [Architecture](dev/architecture.md)
- [Documentation index](README.md)
