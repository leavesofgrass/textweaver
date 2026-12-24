# Documentation coverage

This page lists each feature, the user guide that covers it, and whether the guide passes. It was written in a documentation sweep on Sunday, October 4, 2026, extended on Saturday, October 10, 2026, again for beta 4 on Friday, October 23, 2026, for beta 5 on Thursday, October 29, 2026, for wave 1 of beta 6 on Thursday, November 12, 2026, for wave 2 and wave 3 on Friday, November 13, 2026, and for the release the same day, when every guide was read line by line against the code, from the changelog, the keymap, the settings reference, `tw --help`, and the window's dialogs, and again for beta 7 on Sunday, December 6, 2026 and Thursday, December 17, 2026. "Pass" means the guide explains the feature and matches the code. "Pass, after fix" means the sweep added or corrected the text. "Fix" means a gap is still open.

The generated pages (`keyboard.md` and `settings-reference.md`) list every key and setting, so this page tracks the guides that explain them.

## Reading and speech

- Written pauses, `markup_pauses`: speech.md. Pass.
- Reading passes, Shift+F: reading.md. Pass.
- Document overview: reading.md. Pass.
- Where am I, with time left: reading.md. Pass, after fix.
- Pictures with no description: reading.md. Pass.
- Print page numbers: reading.md. Pass.
- Quick navigation keys, NVDA and JAWS style: reading.md and keyboard.md. Pass.
- Speech Cursor: reading.md and gui.md. Pass.
- Summaries: reading.md. Pass.
- Reading statistics, including clearing them in the reader: reading.md. Pass.
- Speech engines and voices: speech.md, eloquence.md, dectalk.md. Pass.
- Accessibility modes and quiet screen: screen-readers.md. Pass.

## Reading aids, notes, and math

- RSVP, bionic reading, ruler, spacing, fonts, syllables, difficult words: reading-aids.md. Pass.
- Bookmarks, notes, highlights, study sheet: notes.md. Pass.
- Math: math.md. Pass.
- Themes, Lamplight, contrast in words: themes.md. Pass.

## Writing

- Edit mode, templates, listen rendered, recovery copies: editing.md. Pass.
- Citations and the reference library: citations.md. Pass.
- Dictation and captions from dictation: dictation.md. Pass.

## Export and conversion

- Audio formats, Ogg Vorbis, M4B: audio-export.md. Pass.
- Read-along page: audio-export.md. Pass.
- Karaoke video: audio-export.md. Pass.
- Captions, karaoke tags, chapters: audio-export.md. Pass.
- Converting, HTML theme question, batch, watching a folder: converting.md. Pass.
- Preview in a browser and live preview: editing.md and converting.md. Pass.

## Library, sync, and settings

- Library folders, Add a folder, Continue reading, document details: library.md. Pass.
- Sync: sync.md. Pass.
- Obsidian vault: vault.md. Pass.
- Settings, profiles, export, import, reset: settings.md. Pass.
- Optional components: components.md. Pass.
- Importing from star: library.md. Pass.

## The app

- Layout, narrow layout, Header and Toolbar: gui.md. Pass.
- Reading settings dialog: gui.md. Pass.
- Colors dialog and high contrast: gui.md. Pass.
- First run and Ask again: gui.md. Pass.
- Size and place kept, text scale, caret blink, the integrated graphics adapter, log, save after failure: gui.md. Pass, after fix.
- Graphics choice (`--graphics`): gui.md and troubleshooting.md. Pass.
- Announcement levels: gui.md and screen-readers.md. Pass.

## The command line

- Rules for every command: command-line.md. Pass.
- Each `tw` command (open, text, info, search, speak, voices, backends, eloquence, convert, export-audio, library, vault, dictate, marks, lint, migrate-star, cite, settings, define, stats, summarize, sync, serve, ocr, components, changes, notes links, study, update): the guide named for it, and command-line.md. Pass.
- JSON-RPC, including `open`, `outline`, `notes`, `highlights`, and `info`: json-rpc.md. Pass.

## Framing

- docs/README.md opening: describes textweaver as its own project with roots in star. Pass, after fix.
- star-gaps.md opening: no longer calls textweaver a port. Pass, after fix.
- docs/site/index.html and docs/site/README.md: Pass, after fix. The start page named two programs and now names three.
- Other guides mention star only for importing and for the history of a feature. Pass.

## Beta 1, audited on Saturday, October 10, 2026

Every guide was read again for beta 1, one by one, against the code and the changelog. The features new since alpha.9:

- One download per system, `tw` as the one terminal program, `textweaver` as its second name: install.md, command-line.md, reading.md, quickstart.md. Pass, after fix.
- Update checks, Help, Check for updates, `tw update`: updates.md, install.md, privacy.md, troubleshooting.md. Pass, after fix.
- Components fetched for you (ffmpeg, liblouis, Pandoc), components from your own source, the token in the credential store: components.md, audio-export.md, reading.md, privacy.md. Pass, after fix.
- The eSpeak NG helper on Windows, speech that never stays silent: speech.md, dev/espeak-helper.md. Pass.
- Carta formats, DAISY 2.02 and recorded narration, braille (BRF) reading, polished HTML: converting.md, reading.md. Pass.
- Tracked changes and write-back, `tw changes`: reading.md, editing.md. Pass.
- Study cards with SM-2, the self-test, recall prompts, `tw study due`: notes.md, reading.md, settings.md. Pass, after fix.
- Links between notes, graph exports, `tw notes links`: notes.md, gui.md. Pass.
- The highlight palette, Alt+1 to Alt+5: notes.md, settings.md, gui.md. Pass, after fix.
- Regular-expression find and replace and its panel: editing.md, gui.md. Pass.
- Markdown paste (Windows app, terminal reader) and the plain-text limit on macOS and Linux: editing.md, known-limits.md. Pass, after fix.
- The context menu, the preview pane, Browser preview follows: gui.md, editing.md, settings.md. Pass, after fix.
- Customizable buttons, offline help, Search help, the menu bar hidden by default on Windows: gui.md, reading.md. Pass.
- The developer profile and `[export] audio_format`, code blocks read by default, Export asks where to save: settings.md, speech.md, audio-export.md. Pass, after fix.
- Version wording (beta), the app named "the app", Windows ARM64 not planned, Anki and the reading queue in beta 3: every guide, known-limits.md, roadmap.md, whats-new.md. Pass, after fix.

## Beta 4, audited on Friday, October 23, 2026

Every guide was read again against the beta 4 entries of the changelog. The features new since beta 3:

- Links to other documents, with Back and Forward; "Paused." at every announcement level: reading.md, gui.md, quickstart.md, keyboard.md, start-students.md. Pass, after fix.
- Scrolling and line numbers in the app: gui.md, reading.md, settings.md. Pass.
- The Braille view and the braille grade setting: reading-aids.md, screen-readers.md, settings.md, converting.md, troubleshooting.md, known-limits.md, site/reading-aids.html. Pass, after fix.
- Obsidian highlights, comments, task statuses, inline footnotes, embeds, and Mermaid diagrams: converting.md, notes.md, settings.md. Pass.
- Obsidian vaults: links and embeds across the vault, block links, properties, backlinks, unresolved links, tags, `tw vault` questions, and converted pages: vault.md, reading.md, command-line.md. Pass, after fix.
- Obsidian canvases: vault.md, converting.md, reading.md. Pass.
- Insert wiki link, toggle and cycle task, insert callout: editing.md, gui.md. Pass.
- CW as a speech engine, its settings, and audio export in Morse code: cw.md, speech.md, audio-export.md, settings.md. Pass, after fix.
- CW keying, key adapters, and `tw cw monitor` and `tw cw ports`: cw.md, editing.md, gui.md, command-line.md, troubleshooting.md. Pass, after fix.
- Morse code practice (Koch lessons and drills), `cw_copy` in JSON-RPC: cw.md, json-rpc.md. Pass.
- Sending practice, the call sign and document drills, the practice mode command (`cw_practice_mode`), the misses weighting, the sending pause, how progress is saved, and `cw_send` in JSON-RPC: cw.md, settings.md, json-rpc.md, keyboard.md, known-limits.md, troubleshooting.md, whats-new.md. Pass.
- The Morse code tree (`cw_tree`), its six rows, its keys, the Morse key walk, the drawing and its accessibility tree, the tones and the lesson view, with `tree_sound` and `tree_lesson_only`: cw.md, settings.md, keyboard.md, known-limits.md, troubleshooting.md, whats-new.md. Pass.
- The `textweaver-cw` crate, the vault resolver and index, canvases in formats, and the tree dump retries: dev/architecture.md, dev/testing.md, site/architecture.html. Pass, after fix.

## Beta 5, written on Monday, October 26, 2026 and extended for the release on Thursday, October 29, 2026

The release sweep read every guide against the beta 5 entries of the changelog. The features new since beta 4:

- Live documents: the log view, the values view, stale values, the document view, announcements, the JSON log, read only, and the terminal reader's and the app's buttons and status: live-documents.md, gui.md, reading.md, settings.md, accessibility.md, screen-readers.md, privacy.md, known-limits.md, roadmap.md, whats-new.md. Pass.
- Live sources: the connection messages, the one form, Edit, `.twlive` files, passwords, pinned keys and join codes, and the Tools, Live documents menu: live-documents.md, keyboard.md, settings.md, json-rpc.md, troubleshooting.md. Pass.
- The broker's side, with Mosquitto, Tailscale, 44Net, TLS, and example messages: live-broker.md. Pass, with the Tailscale access rule and the broker's behavior after a reboot marked as not yet tested.
- textweaver's own broker (`tw broker`, accounts, the pinned key, join codes, and the broker in the app) and the example in `docs/examples/live/`: live-broker.md, live-documents.md, command-line.md, privacy.md. Pass.
- Publishing (`tw publish`, with `tw share` and `tw send` as hidden aliases; Publish this document live; Publish a check-in) and the live document message format: live-broker.md, live-documents.md, command-line.md. Pass.
- Join links, Copy the join code and link, pasting to fill the form, the masked join code field and Show (`F3`), QR codes (`tw join-qr`, `--qr`, Show the join QR code, Join from a QR image, clipboard images), and the context menus: live-documents.md, live-broker.md, command-line.md, keyboard.md, json-rpc.md, known-limits.md, screen-readers.md. Pass.
- The live keys and settings reference: keyboard.md and settings-reference.md, generated. Pass.
- The crates `textweaver-mqtt`, `textweaver-broker` and `textweaver-qr`, the live document route through the app, the `mqtt` feature, the four fuzz targets (`mqtt`, `twlive`, `broker`, `qr`), and the Docker test with Mosquitto: dev/architecture.md, dev/building.md, dev/testing.md, fuzz/README.md, site/architecture.html, CONTRIBUTING.md. Pass, after fix.

## Beta 6, wave 1, checked on Thursday, November 12, 2026

Each change merged in wave 1 of beta 6, and the guide that should cover it, opened and read against the changelog's Unreleased section and the code. "Not found" means the guide was opened and does not say it; the gap is open.

- The broker counts a login before checking it, caps connections per address and join readers, keys IPv6 by the /64 prefix, and stops a join reader taking another's client id: live-broker.md. Pass.
- The join code turns off after 200 wrong codes, with its message: live-broker.md, known-limits.md. Pass.
- What the join code resists (about a million secret values, limited by the lockout, the caps and the session budget): live-broker.md. Pass.
- A plain listener on a Tailscale-range address is called Tailscale only when a Tailscale interface is found, otherwise the broker warns: live-broker.md. Pass.
- The broker's key and accounts file narrowed to the owner on Linux and macOS, and not on Windows: live-broker.md, known-limits.md. Pass.
- The connected message for a Tailscale-range address ("If this is Tailscale, the link is encrypted"): live-documents.md, live-broker.md. Pass.
- Copy the join code and link marked as private clipboard text: privacy.md. Pass.
- Join from a QR image read on a helper thread, "Reading the QR image." after a second, cancelled by another dialog: live-documents.md. Pass.
- A QR image over 40 million pixels refused: known-limits.md. Pass.
- OCR and QR images checked against their size limits from the header before decoding: known-limits.md. Pass.
- `tw text`, `tw search` and `tw info` leave out control characters on a terminal: command-line.md. Pass.
- One neutral User-Agent for web pages and reference lookups: components.md, updates.md, privacy.md. Pass.
- The hot folder's plain names and its refusal to follow links: converting.md. Pass.
- The browser preview without raw HTML or scripts, the one-time message, Trusted preview folders, the served page's content security policy and its file rules: editing.md, privacy.md, settings.md, settings-reference.md. Pass.
- A link to a file on another computer asks first: reading.md, privacy.md. Pass.
- F3 is Find next in both frontends and shows or hides a secret field: keyboard.md, gui.md, reading.md, editing.md. Pass.
- Dependency security updates (pulldown-cmark 0.13.6, calamine 0.38, rusqlite 0.41.1, async-executor 1.14.1, the AccessKit patch releases): THIRD-PARTY-NOTICES.md lists the new versions. No guide needs to say more. Pass.
- Contributor tooling (the fast check, affected crates, tool pins, changelog fragments, four new fuzz targets, CI on `ci/` branches, the narrower release workflow, pinned actions, macOS 15 runners, the Arch full upgrade, the "Not yet released" docs check, `ring` in the app): dev/testing.md, dev/releasing.md, dev/architecture.md, dev/docker.md, dev/building.md, CONTRIBUTING.md, scripts/README.md, fuzz/README.md, changelog.d/README.md. Pass, after fix.

## Beta 6, wave 2, checked on Friday, November 13, 2026

Each change merged in wave 2 of beta 6, and the guide that should cover it, opened and read against the changelog's Unreleased section and the code. The marks below were checked again after the user guides' sweep, which ran at the same time, was merged.

- Twenty often-heard messages put the key fact first (the hybrid mode sentence, "Speaking with Y: X could not start.", "Recover unsaved edits to ...", "Left out, too large: ...", "Word highlight estimated: this voice reports no words."): screen-readers.md, troubleshooting.md, editing.md, live-documents.md, speech.md. Pass.
- Closing a list replaces the status line with "Canceled." or "Settings closed.": reading.md, screen-readers.md. Pass.
- Settings that wait for a restart say "Used from the next start." and say so in their help: settings.md, and settings-reference.md (generated). Pass.
- Graphics is a setting (Toolbars and panels, kept on this computer): settings.md, gui.md. Pass.
- Live documents commands "Open a live source", "Close the live source" and "Save the live log now": live-documents.md, keyboard.md (generated). Pass.
- The status bar says "Connected, Tailscale range": gui.md. Pass.
- Why a live source is down is said in the reader's language, with the system's own words in English: known-limits.md (what is and is not translated). Pass. The "Connection messages" section of live-documents.md quotes the English messages and does not say they follow the language, which is enough, since the catalog does the translating.
- Join link errors are said in the reader's language: known-limits.md (what is and is not translated), live-documents.md. Pass. The two small wording changes ("1 character", no "Join code error:" lead-in) are in the changelog only, which is enough.
- Find and replace keeps its matches while it steps: whats-new.md ("Faster in large documents"). Pass. editing.md describes the steps, which are unchanged.
- A live log stays quick as it grows: whats-new.md. Pass.
- The recovery snapshot is streamed: whats-new.md (less memory for a large document's recovery copy). Pass. Nothing a reader does changes.
- The Windows color-scheme probe asks both questions at once: the changelog only. No guide needs it: nothing a reader does or hears changes.
- The first-run hybrid mode question is gone: screen-readers.md, quickstart.md. Pass (both say the mode is started and said once).
- What is new records wave 2's visible changes: whats-new.md. Pass.
- Contributor changes (catalogs by area, English first and the untranslated list, the release gate, four message checks, the command registry, the every-action and settings range tests, the status transcript and dialog tree snapshots, typed live errors, the streamed snapshot, new bench keys, link checks of fragments): dev/messages.md, dev/architecture.md, dev/testing.md, dev/checklist-tests.md, dev/releasing.md, dev/good-first-issues.md, CONTRIBUTING.md, changelog.d/README.md, site/architecture.html. Pass, after fix.

## Beta 6, wave 3, checked on Friday, November 13, 2026

Each change merged in wave 3 of beta 6, and the guide that should cover it, opened and read against the changelog's Unreleased section and the code. The marks below were checked again after the user guides' sweep, which ran at the same time, was merged.

- SubRip and WebVTT caption files open as transcripts (paragraphs by speaker and pause, voice names, a heading every five minutes, no cue numbers or times, roll-up captions read once, a damaged cue still read): reading.md ("Captions as transcripts"), known-limits.md. Pass.
- The caption minute headings are said in the interface language ("Minute 5" in the reader's language): reading.md. Pass.
- An EPUB's accessibility information in the document overview, `tw info` and `tw info --json`: reading.md ("An EPUB's accessibility information"), command-line.md. Pass.
- `tw cite add PMID 12345678`, `--pmid`, the Alt+B lookup, and the refusal of a bare short number: citations.md ("Add an article by PubMed ID"). Pass.
- MathCAT 0.7.7 (new and revised language rules, Portuguese math speech): math.md names the version and Portuguese. Pass.
- UEB math in contracted (grade 2) braille marks grade 1 with symbol and word indicators, so a formula no longer starts with the passage indicator: math.md. Pass.
- Spelling and lint marks reach UI Automation as spelling and grammar error annotations, which NVDA reports with its Document Formatting setting on: screen-readers.md ("Spelling marks and text direction in the app"), editing.md. Pass.
- Spelling and lint marks and right-to-left runs in the app's accessibility tree: screen-readers.md, editing.md. Pass.
- Scroll Down and Scroll Up reach the ends of a very long document, keeping the text around the cursor: gui.md ("Scrolling and line numbers"), known-limits.md (the mouse wheel stays within the held text). Pass.
- ammonia 4.1.9 (RUSTSEC-2026-0533): `THIRD-PARTY-NOTICES.md` lists the version. No guide needs to say more. Pass.
- The conversion matrix has a fixture for every built-in loader, and the caption loader's: nothing a reader does. dev/testing.md, dev/architecture.md. Pass.
- The `captions` fuzz target, the caption loader and how a format registers, the vendored MathCAT 0.7.7 and its trimmed patch, the Xilem patches' status lines, the vendored Windows adapter's annotation answer and its tests, the app's document view gap, and the frames probe's `--frames-marks`: dev/architecture.md, dev/third-party-data.md, dev/testing.md, fuzz/README.md. Pass.
- What is new: whats-new.md has entries for wave 3 (captions, EPUB accessibility information, PubMed IDs, spelling errors for NVDA, scrolling to the end of a long document). Pass.

## Beta 6, the rest of the Unreleased section, checked on Friday, November 13, 2026

The changelog's Unreleased section was read again line by line after the three waves, for entries that had no line above.

- Next heading, next list and next table, and the item counts said with them, find their marker directly: whats-new.md ("Faster in large documents"). Pass.
- Typing in a very long line costs the same as in a short one: the changelog only. No guide needs it: nothing a reader does or hears changes.
- A Piper voice falls short of the rate asked for from about 300 words a minute up: known-limits.md. Pass.
- A MIDI input is closed when CW keying stops, and the app's tests no longer open the computer's MIDI inputs: the changelog only. cw.md describes keying and nothing a reader does changes.
- The task status "Canceled." and the help of Cycle task status spell the word the US way: editing.md. Pass.
- `cargo xtask release` runs every step of a full `scripts/dev-check` in a target folder of its own: dev/releasing.md. Pass.
- The message count in English only (140, the length of `locales/untranslated.txt`): known-limits.md. Pass. README.md and the accessibility statement name no number.
- Typed live errors (`DisconnectReason` and `JoinLinkError` in `textweaver-mqtt`): dev/architecture.md, dev/testing.md. Pass.
- The dev-check script's steps, its fast mode, `cargo xtask tools --check`, the workflows' triggers, and the `docs --check` rules (US English, no internal waves in the user guides, the "Not yet released" check): CONTRIBUTING.md, dev/testing.md, dev/releasing.md, dev/docker.md, dev/building.md. Pass, after fix.

## Beta 7, the release sweep, checked on Sunday, December 6, 2026

The sweep listed every Markdown file, searched them all for the Morse code, MIDI, keyer, sidetone, output device and settings-section statements that beta 7 changed, and read in full the guides that carry them (cw.md, whats-new.md, the Morse parts of settings.md, troubleshooting.md, known-limits.md, editing.md, gui.md, accessibility.md, screen-readers.md, quickstart.md, roadmap.md and the README), against the code and the English message catalog. Quoted messages were matched to the catalog.

- Setting up a key (`cw_setup_key`, `cw_choose_input`), the three sources of keying, the chosen MIDI input and its "off" choice, and keying with no edit mode: cw.md, editing.md, gui.md, quickstart.md, settings.md, troubleshooting.md, known-limits.md, whats-new.md. Pass.
- Six keyer types, weighting, a keying speed of its own, dot and dash memory, and the decoder options: cw.md, settings.md, whats-new.md. Pass.
- Where keyed text goes, the six codes for editing, the safety rules, accented letters and prosigns: cw.md, editing.md, settings.md, troubleshooting.md, known-limits.md. Pass.
- The sidetone that follows the sound output device, and the output device as a list: cw.md, speech.md, settings.md, troubleshooting.md. Pass, after fix: troubleshooting.md still told the reader to copy a device's id from `tw backends --devices`.
- Sending practice, the call sign and document drills, the record of misses, and the Morse code tree: cw.md, settings.md, keyboard.md, known-limits.md, troubleshooting.md, accessibility.md, gui.md. Pass, after fix: the accessibility statement and the app guide did not mention the tree.
- The four Morse sections of the settings screens (27 sections in all) and the "Keying now" row: settings.md, cw.md. Pass.
- `tw cw ports` and `tw cw monitor`, with `--home` and `--stamps`: cw.md, command-line.md. Pass.
- The README, the index of the guides, the roadmap and the quick start named only keying from a key or paddle and practice by copying. Pass, after fix.
- The `textweaver-cw` crate's keyer types, sources and codes, the app's `cw_source`, `cw_typing`, `cw_setup`, `cw_tree` and `device_lists` modules, and the device-free tests of keying: dev/architecture.md, dev/testing.md. Pass, after fix.
- The English messages new or reworded in beta 7 (more than 1,100; first counted as 427, before catalogs and position sync), all translated: known-limits.md, accessibility.md, whats-new.md. Pass, after fix.
- The changelog had no beta 7 entry under Unreleased; it has one now. The RSVP rate fragment in `changelog.d` is folded in by `cargo xtask changelog`.

## Beta 7, the Morse learning tools, checked on Saturday, December 12, 2026

The guides were brought up to date with the learning tools' new arrangement: one Morse code menu in Tools, a switch that hides the learning tools, four practice modes, a choice of character orders, choosing the Koch lesson, a session reminder, practice progress as a list and the code tree as a map. The statements were read against the code and the English message catalog, and every menu place, command name, setting label and spoken line in them was matched to the catalog. The older Beta 4 and Beta 7 entries above stay as they were written; they say which guides covered practice and the tree then, and the entries below say which cover them now.

- The Morse code menu and the switch for the learning tools (`cw_learning`, `speech.cw.learning`): what it hides, how to turn it on by menu, palette and setting, what it does not touch, and what syncs: cw.md, settings.md, quickstart.md, gui.md, troubleshooting.md, known-limits.md, sync.md, accessibility.md, speech.md, whats-new.md. Pass.
- Four practice modes, with listening and echo and their prompts (`cw_listen`, `cw_echo`), the listening pause, and group size 1: cw.md, settings.md, json-rpc.md, known-limits.md, troubleshooting.md, screen-readers.md, accessibility.md, whats-new.md. Pass.
- The character orders, an order of your own with its four prosigns, `cw_practice_lesson`, and the session reminder: cw.md, settings.md, json-rpc.md, known-limits.md, whats-new.md. Pass.
- Practice progress as a list, with confusions and today's time, and the record format: cw.md, whats-new.md. Pass.
- The code tree as a map, its sentence once a run, and its lesson view following the order in use: cw.md, whats-new.md. Pass.
- How Morse code is learned, with each point's standing: cw.md. Pass.
- Not built, and on the roadmap: word-gap timing for practice, response time as a second weighting, timing feedback on sending, a call sign speed ladder, contact scripts, SK and the other prosigns in an order of your own, and a Morse category of its own in the keyboard reference: roadmap.md, known-limits.md. Pass.

## The catalog and keying guides, checked on Thursday, December 17, 2026

The new guides for book catalogs and position sync were written from the program's message files and code, and the Morse guides were brought current with the keying comfort settings, the keying speed commands and the code tree's size and view. A fact check found wrong and missing statements, and the guides were corrected against the code. The command line part for catalogs and position sync was written from the commands' code and the safety reads, and checked against the code.

- Saved servers, the form, the starter list, passwords, plain HTTP and own-network questions, browsing, search, downloads, the Downloads list, a newer copy, the quiet check, and export and import of servers: catalogs.md, privacy.md, settings.md, library.md, gui.md, quickstart.md, whats-new.md, roadmap.md, known-limits.md, reading.md, troubleshooting.md. Corrected after the check.
- Position sync, its direction, the match, the questions it asks and its limits: position-sync.md, sync.md, privacy.md, settings.md, known-limits.md. Corrected after the check, with one statement not checked against a device: the chapter numbering of an EPUB place.
- The keying speed commands, the 12 words per minute default, the comfort settings, the comfort check's messages, MIDI as the most responsive way to key, and the code tree's view, zoom and direction: cw.md, settings.md, troubleshooting.md, known-limits.md, whats-new.md. Corrected after a second reading against the code. How much delay a keyboard adapter adds has not been measured, and the guides say so.
- The `tw catalog` and `tw position` commands, their flags, standard input, passwords, the questions and the JSON keys: command-line.md, catalogs.md, position-sync.md, privacy.md. Checked against the code.

## Beta 7, the guides new since beta 6, listed on Thursday, December 17, 2026

Every document is audited for staleness before the beta 7 tag, in four parts, each reader reading its files whole against the code. The lines below name the guides that beta 7 added and what each covers. None carries a mark yet: a mark of Pass is added here only after the audit's reports are merged and the guide has been read for the release.

- Morse code, the keyer, key setup, the sidetone, practice and the code tree, with its size and view: cw.md. Not yet marked.
- Book catalogs: saved servers, passwords, browsing, search, downloads, the Downloads list, a newer copy, the quiet check and exporting servers: catalogs.md. Not yet marked.
- Position sync through a KOSync server: position-sync.md. Not yet marked.
- `tw catalog` and `tw position`: command-line.md, catalogs.md, position-sync.md. Not yet marked.
- The `textweaver-catalog` crate, the app's `catalogs` feature, the catalog fuzz targets, the catalog tests and the KOSync test values: dev/architecture.md, dev/building.md, dev/testing.md, dev/third-party-data.md, fuzz/README.md, SECURITY.md, README.md. Not yet marked.

## Beta 8, checked on Thursday, December 24, 2026

The guides that name Morse code were read against the code and the messages for the two features beta 8 adds, and for the dependency updates.

- Morse code features, the one checkbox: cw.md (Turn Morse code features on), settings.md, speech.md, editing.md, quickstart.md, troubleshooting.md, known-limits.md, whats-new.md, roadmap.md. Checked against `cw_features.rs` and the messages. Pass.
- Tap keying, its three settings, the key setup's question, the comfort check's offer and the terminal: cw.md (Tap keying), settings.md, troubleshooting.md, known-limits.md, whats-new.md. Checked against the messages and the settings reference. Pass.
- The accessibility statement names release 0.1.0-beta.8: accessibility.md. Pass.
- Not checked by a screen reader or on a Braille display in this sweep.

## Still open

- The 293 keyboard actions were checked key by key against the guides by the owner, Sunday, October 4, 2026. The generated keyboard page is the key list. Pass.
- German, French, Portuguese, and Arabic translations are not yet checked by native speakers: see known-limits.md. Fix.
