# textweaver documentation

<img src="assets/textweaver-logo.svg" alt="textweaver logo: the letters t and w woven on a loom" width="128" height="128">

textweaver is a document reader and writer that speaks. It reads aloud with a highlight that follows the spoken word, is fully operable from the keyboard in both a terminal and a graphical app, and converts, exports, and edits documents. It is an independent project descended from star, the Python reader that preceded it.

This is the index of every textweaver document, grouped by audience:

- [People who use textweaver](#for-users): reading, writing, speech, and the tools.
- [People who work on textweaver](#for-contributors): how it is built, tested, and released.
- [The design decisions](#decisions): the architecture decision records (ADRs).

If you are new, begin with the [quick start](quickstart.md).

There are also [interactive pages](#interactive-pages) that explain textweaver with diagrams operable from the keyboard. They work offline in any browser.

## Start here

- [For students](start-students.md): from download to hearing a document.
- [For accommodation staff](start-staff.md): converting course material, preparing computers, and working without internet.
- [What is new](whats-new.md): a summary of each release.
- [Known limits](known-limits.md): what does not work yet, and what has not been tested.
- [Privacy](privacy.md): what stays on your computer, and when textweaver uses the network.
- [Accessibility statement](accessibility.md): what has been tested, how, and what has not.

## For users

### Getting started

- [Quick start](quickstart.md): installation, a first reading, and navigation on Windows, macOS, and Linux.
- [Installing textweaver](install.md): the packages, the install scripts, and checking a download.
- [Using textweaver with a screen reader](screen-readers.md): the three accessibility modes (self-voicing, hybrid, and screen reader), settings for NVDA and JAWS, terminal keys that clash, and braille displays, including the Braille view and CW on the status line.
- [Troubleshooting](troubleshooting.md): the log file, diagnosing speech, and common problems, including Morse code adapters and the Braille view.

### Reading

- [Reading and moving around](reading.md): opening files, reading aloud, moving by unit, following links to other documents, Speech Cursor, find, go to, and history.
- [Keyboard reference](keyboard.md): every key in the terminal reader and the app, generated from the keymap.
- [The textweaver app (graphical version)](gui.md): starting it, what is on screen, the menus, buttons and panels, its keys, scrolling and line numbers, announcements, and the reading aids it draws.
- [The app in pictures](window-in-pictures.md): eight pictures of the graphical version, each with a text description of what it shows.
- [Bookmarks, notes, and highlights](notes.md): marking your place and your thoughts; the named highlight palette; links between notes and graph exports; and study cards, the self-test, and recall prompts.
- [Reading aids](reading-aids.md): RSVP, bionic reading, the reading ruler, text spacing, fonts, reading level, and the Braille view.
- [Themes](themes.md): the 24 built-in color themes, following your system, and writing your own.
- [Math](math.md): hearing math read aloud, and writing it in Markdown.
- [Live documents](live-documents.md): an advanced feature under Tools, Live documents. Reading an MQTT broker's messages as a document that grows, as a log or as current values, or as a shared document replaced in place, with new entries on a Braille display; setting up a source, joining by a join code or link, publishing from textweaver, the JSON log, privacy, and connection messages.
- [Running the broker for a live log](live-broker.md): for the person who runs the broker: textweaver's own broker (`tw broker`, accounts, the certificate pin, join codes, `tw publish`), and Mosquitto on Debian 13, accounts and read-only access, Tailscale, 44Net, TLS with a private certificate authority, testing, and example messages.

### Writing

- [Writing and editing](editing.md): edit mode, typing echo, Markdown commands, Obsidian wiki links, tasks, and callouts, Morse code keying, undo, saving, the outline, spell check, clipboard and Markdown paste, templates, find and replace with regular expressions, the preview pane, and tracked changes in Word files.
- [Citations](citations.md): inserting citations while writing, `tw cite`, the reference library, DOI, ISBN, and PubMed ID lookup, and citation styles.
- [Dictation](dictation.md): voice typing in edit mode, and `tw dictate`, turning speech in an audio file into text.

### Speech

- [Speech engines and voices](speech.md): the engines, choosing a voice, rate, pitch, and volume.
- [CW: reading in Morse code](cw.md): Morse code as a speech engine, Farnsworth speeds, prosigns, the characters on a Braille display, setting up a Morse key and keying Morse code into a document from a MIDI input, keyboard keys or the mouse, the sidetone, learning Morse code (the switch for the learning tools, how Morse code is learned, practice by copying, sending, listening and echo, the character orders, the Koch lesson, practice progress), the Morse code tree, and `tw cw monitor` and `tw cw ports` for key adapters.
- [Getting ETI-Eloquence](eloquence.md): Eloquence on macOS, Linux, and Windows.
- [Using DECtalk](dectalk.md): a DECtalk you have installed and licensed.
- [Audio export](audio-export.md): `tw export-audio`, audiobooks with chapters, and subtitles.

### Files, the library, and settings

- [Converting documents](converting.md): `tw convert` to HTML, EPUB, Word, braille, PDF, and more, including DAISY, BRF, and caption file reading and the formats carta handles; exporting and previewing from inside the reader.
- [The library](library.md): library folders, recent files, sync between computers, and importing from star.
- [Optional components](components.md): the models, fonts, and voices textweaver downloads only when you agree; Manage optional components, the first-run list, `tw components`, installing from a file, and a mirror.
- [Updates](updates.md): the daily check and Help, Check for updates; the question before downloading; how a download is checked and installed; and `tw update`.
- [Book catalogs](catalogs.md): saved servers, the starter list, passwords, browsing and searching a catalog, downloads and the Downloads list, the quiet check for new books, and exporting a server.
- [Position sync](position-sync.md): your place in a book kept through a KOSync server, between devices: what is sent, the direction for each server, the questions it asks, and its limits.
- [Syncing between computers](sync.md): notes, highlights, bookmarks, places, statistics, and settings through a folder you choose; what never syncs, setting it up, what you hear, and privacy.
- [Obsidian vaults](vault.md): exporting notes and highlights to a vault and importing them back; reading vault notes with links, properties, backlinks, tags, and canvases; and `tw vault` questions.
- [Settings](settings.md): where settings live, every setting, and export, import, and reset.
- [Settings reference](settings-reference.md): every setting with its default, label, help, and values, generated from the settings schema.
- [The command line](command-line.md): the rules every `tw` command follows: `--out`, `--to`, `--json`, `--home`, questions and `--yes`, exit codes, and error lines.
- [Scripts](../scripts/README.md): install, update, speech check, doctor, and folder conversion.

## For contributors

The developer documents are in [dev/](dev/), and the decision records in [adr/](adr/README.md).

### Building and working on textweaver

- [CONTRIBUTING.md](../CONTRIBUTING.md): what textweaver is for, setting up, the checks, accessibility expectations, commit style, and how to propose a change.
- [Good first issues](dev/good-first-issues.md): small, well-scoped tasks for a first contribution, each with where to look and how to check it.
- [Writing messages](dev/messages.md): the style guide for everything textweaver says and shows, and the tests that keep it.
- [Building](dev/building.md): Rust, Python, what each system needs, Docker, the app, the lean reader, the helper scripts, and the repository layout.
- [Testing](dev/testing.md): the checks every change must pass, the tests, and the [benchmarks](dev/testing.md#benchmarks).
- [The polish checklist and its tests](dev/checklist-tests.md): each row of the consistency, accessibility, visual, and documentation checklist, with the test that holds it or the owner's session that covers it.
- [Architecture](dev/architecture.md): the crates, the dependency rules, the threads, and the path from a file to a highlighted word.
- [The eSpeak NG helper](dev/espeak-helper.md): how eSpeak NG runs in its own helper program, how textweaver chooses between it and the in-process backend, and the measurement behind the choice.
- [The crates](dev/architecture.md#the-crates): what each of the 44 crates does, with its ADRs.
- [CI](../CONTRIBUTING.md#ci): the workflows and what they check.
- [Docker development container](dev/docker.md): building and testing Linux features on any machine, and Voxin.
- [Fuzzing](../fuzz/README.md): the 50 cargo-fuzz targets, run by the nightly workflow when started by hand: the document loaders (RTF, ODT, Word revisions, LaTeX, Obsidian, JSON, SVG, email, and caption files among them), PDF annotations, the math and citation parsers, themes, the lexicon, vault import, JSON-RPC, the settings and state files, the sync folder's records and group files, the engine-host protocol, the update check's answers, clipboard bitmaps, Obsidian canvases, the live document pieces (MQTT packets, the broker's packets, live source files, join links, and the join QR code reader), and book catalogs (OPDS 1 and OPDS 2 pages and their text cleaner) with position sync servers' answers and position strings.
- [Releasing](dev/releasing.md): making a release, the Linux AppImage, and what the packages hold.
- [Third-party data](dev/third-party-data.md): the bundled pronunciation dictionaries, fonts, and word lists, and their licenses.
- [JSON-RPC](json-rpc.md): driving textweaver from an editor or another program with `tw serve --stdio`.
- [Roadmap](roadmap.md): what works today, what is being built next, and what is planned.
- [Research for the next waves](dev/research/README.md): the research reports and the wave plans for alpha.8 through beta 1 and later: performance, speech engines, use cases, design, and law and standards.
- [star features not yet planned](star-gaps.md): star features with their status in textweaver.
- [Documentation coverage](dev/docs-coverage.md): each feature, the guide that covers it, and whether the guide passes.
- [CHANGELOG.md](../CHANGELOG.md): what changed in each release.

## Decisions

Each ADR records one decision: the context, the choice, and its consequences. A dated status update under the date says what changed later. [The ADR index](adr/README.md) lists them with their statuses.

- [ADR-0001: Workspace layout and dependency policy](adr/0001-workspace-and-dependencies.md): one crate per job, one table of approved dependencies, and no async runtime in speech.
- [ADR-0002: Text model](adr/0002-text-model.md): canonical text in a rope plus markers, and character positions.
- [ADR-0003: Speech threading and event timing](adr/0003-speech-threading-and-event-timing.md): the speech thread, generations, word timing, and pause.
- [ADR-0004: Rate, pitch, and volume](adr/0004-rate-pitch-volume.md): engine-independent voice settings.
- [ADR-0005: Narration and the OffsetMap](adr/0005-narration-and-offset-map.md): spoken text built together with its map back to the document.
- [ADR-0006: Keymap, actions, and announcements](adr/0006-keymap-and-actions.md): actions, layers, overrides, and announcing every change.
- [ADR-0007: ETI-Eloquence through an ECI host process](adr/0007-eloquence-via-eci-host.md): Eloquence with exact word timing, and its licensing.
- [ADR-0008: Apple speech on macOS](adr/0008-apple-speech.md): the `nsspeech` and `avspeech` backends.
- [ADR-0009: SAPI5 voices on Windows](adr/0009-sapi5-voices.md): 64-bit and 32-bit voices in host processes.
- [ADR-0010: PDF loader](adr/0010-pdf-loader.md): a pure Rust PDF reader with column-aware reading order.
- [ADR-0011: Audio export](adr/0011-audio-export.md): sentence-by-sentence synthesis, exact subtitles, and chapters.
- [ADR-0012: One engine-host protocol and playback client](adr/0012-engine-host.md): the shared protocol for Eloquence, SAPI5, and DECtalk.
- [ADR-0013: Dictation through a Whisper program](adr/0013-dictation.md): voice typing with a Whisper subprocess.
- [ADR-0014: GUI toolkit (wxDragon)](adr/0014-gui-toolkit.md): the GUI spike's findings. The GUI moved to Xilem; the wxDragon spike was removed once the Xilem GUI passed its second screen-reader session.
- [ADR-0015: JSON-RPC server](adr/0015-json-rpc.md): `tw serve --stdio`, its methods, and notifications.
- [ADR-0016: Rendering and bulk conversion](adr/0016-rendering-and-conversion.md): Markdown to accessible HTML, and fast, incremental conversion.
- [ADR-0017: Native writers](adr/0017-writers.md): EPUB 3, DOCX, BRF braille, and tagged PDF, and their accessibility checks.
- [ADR-0018: Math](adr/0018-math.md): LaTeX and ASCIIMath parsing, MathML, and spoken math.
- [ADR-0019: Citations](adr/0019-citations.md): the reference library, lookup, and CSL formatting.
- [ADR-0020: Themes](adr/0020-themes.md): star's palettes, contrast rules, and output for every frontend.
- [ADR-0021: DECtalk through a host process](adr/0021-dectalk.md): DECtalk with word timing, and its licensing.
- [ADR-0022: Reading aids](adr/0022-reading-aids.md): RSVP, bionic reading, spacing, fonts, the ruler, and more, as pure data.
- [ADR-0023: Piper voices and Whisper dictation in-process on RTen](adr/0023-in-process-neural-speech.md): neural voices with word timing from the model, and in-process dictation, on a pure-Rust ONNX runtime.
- [ADR-0024: App core for the GUI](adr/0024-app-core-for-the-gui.md): the document window, shared list and prompt state, the waker, the replace-range edit, the settings schema, and work moved off the input thread.
- [ADR-0025: Define word offline, and the message catalog](adr/0025-lexicon-and-message-catalog.md): Open English WordNet and CMUdict in an fst and zstd file, and a Fluent-subset catalog with pseudo-locales.
- [ADR-0026: OCR, and formats for students](adr/0026-ocr-and-student-formats.md): OCR of scanned pages (ocrs in process, Tesseract as the fallback), DAISY, PowerPoint, spreadsheets, archives, and web pages.
- [ADR-0027: Xilem GUI](adr/0027-xilem-gui.md): the all-Rust GUI on Masonry, Vello, Parley, AccessKit, and winit; our own document widget, the pinned versions, and the accessibility checks.
- [ADR-0028: The Xilem GUI after the first listening session](adr/0028-xilem-gui-after-the-session.md): two ways to announce, every list option in the tree, and where the GUI's memory goes.
- [ADR-0029: MathCAT speech](adr/0029-mathcat-speech.md): MathCAT as a second math speech engine, EPUB 3 MathML read as math, and what waits for math braille.
- [ADR-0030: Interface translations](adr/0030-interface-translations.md): every message from the catalog, the built-in languages, right-to-left display, and a voice per language.
- [ADR-0031: Native RTF, ODT, and Word revisions](adr/0031-native-rtf-odt-and-word-revisions.md): RTF and OpenDocument without Pandoc, comments as notes, tracked changes, and limits for zip packages.
- [ADR-0032: Grammar, lint, highlighting, and clipboard crates](adr/0032-grammar-lint-highlighting-clipboard.md): the authoring extras' crates, and two held for later review.
- [ADR-0033: The GUI after further accessibility testing, and edit mode](adr/0033-gui-session-2-and-edit-mode.md): the file chooser, text size and font keys, a key on every button, and edit mode in the graphical version.
- [ADR-0034: The rope after measurement](adr/0034-rope-after-measurement.md): stay on ropey 1.6; ropey 2 and crop measured, and when to look again.
- [ADR-0035: Native LaTeX subset, and email and web archives](adr/0035-latex-email-and-web-archives.md): LaTeX, email, and web archives read natively, and MathML in web pages.
- [ADR-0036: Math braille and navigation on MathCAT](adr/0036-math-braille-and-navigation.md): Nemeth and UEB math in braille files, and exploring a formula with MathCAT and its braille.
- [ADR-0037: Extractive summaries without a model](adr/0037-extractive-summaries.md): LexRank in-house, `tw summarize` and Summarize, difficult-word definitions, and the RSVP flash check.
- [ADR-0039: Automated screen-reader checks beside the listening sessions](adr/0039-automated-screen-reader-checks.md): the accessibility tree on three systems, and NVDA, Orca, and VoiceOver sessions on CI runners.
- [ADR-0041: Publishing templates, real Word footnotes, and PDF page labels](adr/0041-publishing-templates.md): APA, AMA, and reading templates for EPUB, Word, and PDF, Word footnotes, the EPUB cover, and print page labels.
- [ADR-0042: Streaming dictation and dictation in the reader](adr/0042-streaming-dictation.md): words shown while you talk, each phrase typed at its pause, a gate so dictation is never slower, and the Dictate command in edit mode.
- [ADR-0043: Menus and the palette from one model](adr/0043-menus-and-the-palette-from-one-model.md): menus from one model, the palette's names and ranking, interface announcements, macOS keys, and colors.
- [ADR-0044: Obsidian, JSON, SVG and content MathML in the reader](adr/0044-obsidian-json-svg-and-content-mathml.md): Obsidian notes, JSON and notebooks, SVG drawings, content MathML, and more LaTeX, read natively.
- [ADR-0045: A file browser on the list model](adr/0045-a-file-browser-on-the-list-model.md): folders and archives browsed as one list, a preview, and choosing folders for other commands; it never changes a file.
- [ADR-0046: Native menus in the GUI](adr/0046-native-menus-in-the-gui.md): the graphical version's menus from the app's one model, native on Windows and macOS, a list on Linux, with the keys shown and handled by the keymap alone.
- [ADR-0048: PDF annotations, links and forms](adr/0048-pdf-annotations-links-and-forms.md): PDF comments as notes, links, filled-in forms, captions, and sideways and tabular scans.
- [ADR-0049: Sync beyond the place](adr/0049-sync-beyond-the-place.md): notes, highlights, bookmarks, places, and portable settings synced through a folder you choose, each computer writing only its own files, with no account or server.
- [ADR-0050: Book catalogs and position sync](adr/0050-book-catalogs-and-position-sync.md): a draft for the owner's review, not yet accepted: saved servers, secrets only in the credential store, consent for each address, one quiet check, and a place sent as KOSync defines it.

## Interactive pages

The pages in `docs/site/` explain textweaver with diagrams and demonstrations. Each diagram has a full text version next to it, every control works from the keyboard, and changes are announced to screen readers. Open `docs/site/index.html` in any browser; nothing is downloaded.

- [Overview](site/index.html): what textweaver is, and a map of the other pages.
- [Architecture](site/architecture.html): choose a crate to hear its job, its ADRs, and what it depends on.
- [Speech pipeline](site/speech-pipeline.html): step from a key press to a highlighted word, with a worked offset map.
- [Keyboard](site/keyboard.html): search and filter every key by category, layer, frontend, and platform.
- [Features](site/features.html): everything textweaver does, with its status.
- [Reading aids](site/reading-aids.html): try RSVP, bionic reading, and the reading ruler, and read about the Braille view.
- [About the pages](site/README.md): how they are made and regenerated.

## See also

- [README](../README.md): what textweaver is, and how to build it.
- [Quick start](quickstart.md): the shortest route to a first reading.
