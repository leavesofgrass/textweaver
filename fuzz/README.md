# Fuzzing textweaver

This folder holds [cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html) targets for the document loaders (caption files and Obsidian canvases among them), the settings and keyboard files, the saved state, the sync folder's records, the engine-host protocol, the MQTT packets and payloads of live sources, join links and their QR codes, the update check's answers, book catalogs and position sync servers' answers, clipboard bitmaps, and the parsers a student's own writing goes through: math, citations, themes, the lexicon, Obsidian vaults, and JSON-RPC requests. It is its own Cargo workspace, so the main build, `cargo test`, and the regular CI jobs never build it; the Nightly workflow does.

Each target feeds random input to one part of textweaver. A loader may refuse the input with an error, but it must never panic, and a document it returns must have every marker inside its text, in order. The checks are in `src/lib.rs`.

## The targets

- `markdown`: the Markdown loader.
- `html`: the HTML loader, with its charset detection.
- `epub`: the EPUB loader. A zip archive is loaded as it is. Anything else becomes the book's one chapter, and, after a NUL byte, its navigation document.
- `docx`: the Word loader. A zip archive is loaded as it is. Anything else becomes `word/document.xml`, and, after a NUL byte, `word/numbering.xml`.
- `pdf`: the PDF loader.
- `pdf_annots`: PDF links, comments, and form fields. A PDF is loaded as it is. Anything else is split at NUL bytes into a page's content stream, its `/Annots` array, the `/AcroForm` and `/Names` dictionaries, and extra objects numbered from 10, in a one-page file with a correct cross-reference table. Every comment must lie inside the text and say something, every link must have a reference, and a page anchor must find its page or nothing.
- `rtf`: the RTF loader, our own iterative parser with its limits on nesting, `\bin`, and `\uc`, loaded with the default options and with tracked changes said in place.
- `odt`: the OpenDocument text loader. A zip archive is loaded as it is. Anything else becomes `content.xml`, and, after a NUL byte, `meta.xml`, in a minimal package, and is also loaded as flat `.fodt` XML. Every comment must lie inside the text.
- `docx_revisions`: Word's comments and tracked changes. A zip archive is loaded as it is. Anything else is split at NUL bytes into `word/document.xml`, `word/comments.xml`, and `word/commentsExtended.xml`. Every comment must lie inside the text, and replies must not loop.
- `daisy`: the DAISY loader. A zip archive is loaded as it is. Anything else becomes a book's DTBook file, and, after a NUL byte, its NCX; the bytes are also loaded as a DTBook file on their own.
- `pptx`: the PowerPoint loader. A zip archive is loaded as it is. Anything else becomes the one slide, and, after a NUL byte, its speaker notes.
- `sheet`: the spreadsheet loader. The first byte picks CSV, TSV, OpenDocument, or Excel; the rest is the file, or the sheet's XML in a minimal package.
- `archive`: the archive loader. The bytes are listed as a zip, tar, tar.gz, and 7z archive in turn.
- `image`: the PNG and JPEG decoders that OCR reads, with their size limits, and the picture loader with OCR off.
- `web`: a web page's response, read as the web loader reads it after fetching. The bytes up to the first NUL are the `Content-Type` value, and the rest is the body. No request is made and nothing is saved.
- `settings`: `settings.toml` read into the settings, written back, and read again, and the same text planned as a settings import (JSON or TOML).
- `keymap`: `keymap.toml`, the keyboard overrides, applied to every platform's and frontend's defaults; each line is also parsed as a key chord, which must print and parse back to itself.
- `state`: a document's saved state (position, history, bookmarks), which must write back and read again, and a folder's sidecar (`.textweaver/progress.json`), merged with itself and with nothing under every policy.
- `frame`: the engine-host frame decoder. The input is read as a stream of frames, as the app reads a host's output, and each frame is decoded as every engine's requests and replies. A message that decodes must encode to one that decodes the same.
- `latex_math`: the LaTeX math parser. Every node and diagnostic lies inside the source, children in order inside their parent; speech at every verbosity keeps a valid offset map; MathML and navigation do not panic. The text is also read as prose with `$...$` math in it, as speech reads a document.
- `asciimath`: the ASCIIMath parser, with the same checks as `latex_math`.
- `bibtex`: the BibTeX and BibLaTeX importer. The references it returns format in APA as entries and citations, and write in every format, without panicking.
- `ris`: the RIS importer, with the same checks as `bibtex`.
- `csl_json`: the CSL-JSON importer, with the same checks; written back as CSL-JSON, the references read again, as many as before.
- `theme`: the theme file reader. A file that reads writes back as TOML that reads again and writes the same text. Resolved, on its own and on a built-in theme, it goes through the contrast check, CSS, and terminal styles without panicking.
- `lexicon`: the lexicon data file reader. Input that starts with the file's magic bytes is a whole file, read as it is and with its checksum made right. Any other input is a list of patches (a four-byte little-endian offset, a length byte, the bytes) to a small valid lexicon the target builds. A damaged file is refused with an error; a file that opens is looked up, completed, and defined.
- `vault_import`: the Obsidian vault importer. The bytes are two notes, split at the first NUL. Each is parsed, and its front matter, written back, reads again the same. The two notes are also written to a folder of their own under the system's temporary folder and read as a vault in both import modes.
- `rpc`: the JSON-RPC server behind `tw serve`. Each line is one message to a server with a small document open in memory, silent speech, and nothing saved. Every reply is a JSON-RPC 2.0 object that encodes and decodes the same, and a request with an id gets exactly one response. Messages naming a method that can open, write, or save a file (`open`, `action`, `answer`, `choose`, `list_key`, `prompt_key`, `set_setting`, `shutdown`, `exit`) are skipped. This target links the app, whose audio output needs the ALSA headers on Linux (`libasound2-dev`), so it builds only with `--features rpc`.
- `latex`: the LaTeX loader, our own tokenizer and two-pass parser with its limits on size, tokens, steps, macro expansions, and nesting. Loaded with the default options, with code skipped and notes inline, and with skipped commands named in place. The input has no folder, so `\input` reads nothing.
- `eml`: email and web archives through mail-parser. The bytes are loaded as an email and as a web archive, with the limits on size, parts, nesting, and body text.
- `json`: JSON, JSON Lines, and Jupyter notebooks, on textweaver's own JSON parser with its limits on size, nesting, and values. The bytes are loaded as each of the three, and a value that parses is also read directly.
- `svg`: SVG drawings and MathML formulas. The bytes are loaded as an `.svg` file, as an `.mml` file (presentation or content MathML), and inside `<svg>` and `<math>` in a web page, where the HTML parser gives the same drawing reader its tree.
- `obsidian`: Obsidian notes through the Markdown loader (callouts, embeds as links, since the input has no folder, tags, highlights, comments, and block ids), and the parts of a note an embed can name. The first line of the input names the part, by heading or by block id; the rest is the note.
- `sync_record`: a computer's record of one document in the sync folder (`docs/<sync-id>.json`, ADR-0049). A damaged or cut-short record is refused with an error. A record that reads writes back and reads again the same, and merging it with itself, with an empty record, or into an empty record, in either order, gives it back unchanged.
- `sync_group`: one of a computer's group files in the sync folder (`settings.json`, `profiles.json`, `keymap.json`, `words.json`, `glossary.json`, `voices.json`, ADR-0049). A damaged or cut-short file is refused with an error. A file that reads writes back and reads again the same; merging it with itself, with an empty record, or into an empty record gives it back unchanged, and its maps and sets merged as two records agree in either order.
- `mqtt`: what an MQTT broker sends to a live source. The bytes are read as a stream of MQTT 3.1.1 packets by the client's own reader, with a small size limit so the path that skips an oversize message runs too, and decoded as a message payload under small caps on JSON depth, fields, and string length, with every string cleaned of control characters, escape sequences, and bidirectional overrides. Nothing may panic. The bytes are also read as a certificate (for its public key) and as a typed join code and pin.
- `twlive`: live source files (`.twlive`), which someone else sends. The bytes are read as one, under its size cap, with unknown keys and any password left out and every string cleaned. Nothing may panic, and a file that reads writes back as a file that reads again the same, with nothing left out.
- `broker`: what a client sends to textweaver's own broker. The bytes are served as one connection, with small caps, a test logger account and a join password, through the login, subscriptions, publishing at each QoS, retained messages, and the size cap. Nothing may panic.
- `qr`: what the join QR reader is given. The bytes are read as a PNG or JPEG file, and straight into the detector as a square of greyscale pixels and as RGBA clipboard pixels; nothing may panic. Short UTF-8 input is also made into a QR code, written as PNG and SVG, and must read back as the same text. The reader catches a panic in the detector and reports an unreadable code, but under the fuzzer a panic still counts as a crash, so the nightly run finds them.
- `kosync_fetch`: a reading position sync server's answer to a fetch of a book's place, with each status a server may send. Nothing may panic; a place that reads is within its limits on length, and its position string is read and landed in a small book.
- `kosync_send`: the same server's answer to a place sent. Nothing may panic, and a server time that is read is after 1970 and at most a day ahead.
- `position`: a position string from another device, read and landed in a book with chapters, a paged book, and a plain text. Nothing may panic, and a landing in a chapter lies inside that chapter.
- `join_link`: join links and join codes as other people send them, pasted or read from a QR code. The text is read as a join link, searched for one inside a message, and read as a pasted join code. Nothing may panic; a link that reads writes back as a link that reads again the same, and a pasted code, grouped, reads again the same.
- `update`: what the update check reads from the network. The bytes are read as GitHub's release list and as a checksum file, searched for each listed file's name. Nothing may panic, and a checksum that is found is 64 hexadecimal digits.
- `dib`: a device-independent bitmap from the Windows clipboard, which any other program may have put there, read for Join from a QR image. Nothing may panic, and a bitmap that reads has four bytes for every pixel, within the size limit, all opaque. This target links the app, like `rpc`, so it builds only with `--features app` (on Linux with the ALSA headers).
- `canvas`: Obsidian canvas files (JSON Canvas 1.0), read as a document by the canvas loader. A canvas may be refused with an error, but nothing may panic, and every marker lies inside the text.
- `captions`: caption files, the same bytes read as SubRip (`.srt`) and as WebVTT (`.vtt`) by the caption loader: cues, voice tags, markup, character references, and the minute headings. Nothing may panic, and every marker lies inside the text.
- `catalog_opds1`: a book catalog page as XML (OPDS 1), and the same bytes as a search description, read with and without a stored secret address. Every link that comes out is a web address or a stored secret link with no control character, every row builds, and, read with the secret, nothing in the page holds the key.
- `catalog_opds2`: a book catalog page as JSON (OPDS 2), read as a feed and as a single publication, with and without a stored secret address. Every link is a web address or a stored secret link, read with the secret nothing holds the key, and a search template fills without panicking.
- `catalog_clean`: the cleaner every string from a catalog server goes through, with the markup reducer, the right-to-left isolation of rows, the date reader, and the reader of stored links. The cleaned text holds no control or invisible character, no more than three stacked combining marks, stays within its limit, and is trimmed.

The loaders are built with the formats crate's `images` feature instead of `ocr`: the picture and scanned-page loaders are fuzzed with OCR off, so the in-process OCR engine, which took 45 minutes to compile under the sanitizer, is left out. The `rpc` target links the app, which still brings it.

The Nightly workflow (`.github/workflows/nightly.yml`), run by hand, runs every target for 10 minutes and keeps any crash as an artifact named `fuzz-crash-TARGET`. Download it from the run's page and replay it as below.

## Run a target

cargo-fuzz needs a nightly Rust toolchain. Install both once (the version is the one `tools.toml` pins; `cargo xtask tools --check` compares it):

```bash
rustup toolchain install nightly
cargo install --locked cargo-fuzz@0.13.2
```

Then, from the repository root:

```bash
cargo +nightly fuzz run markdown
```

It runs until it finds a crash or you press Control C. To run for a set time, for example five minutes:

```bash
cargo +nightly fuzz run docx -- -max_total_time=300
```

The `rpc` target needs its feature, and on Linux the ALSA headers:

```bash
cargo +nightly fuzz run rpc --features rpc
```

The `dib` target needs the `app` feature the same way: `cargo +nightly fuzz run dib --features app`.

## Type-check without fuzzing

Fuzzing needs nightly, but the targets compile on the stable toolchain. To check that they still build after changing a crate they use, without running them:

```bash
cargo check --manifest-path fuzz/Cargo.toml --bins --features rpc
```

`--features rpc` includes the targets that link the app (`rpc` and `dib`). The fuzz folder is its own workspace with its own `Cargo.lock`, which is not committed, so the first check resolves its dependencies.

To list the targets:

```bash
cargo +nightly fuzz list
```

Linux and macOS work best. On Windows, cargo-fuzz works with the MSVC toolchain, but the simplest way is the development container:

```bash
docker compose -p textweaver run --rm dev bash -c "rustup toolchain install nightly && cargo install --locked cargo-fuzz@0.13.2 && cargo +nightly fuzz run markdown -- -max_total_time=300"
```

On Windows, give the fuzzer a corpus folder inside the container, such as a copy of `fuzz/corpus/markdown` in `/tmp`, as the first argument after the target. libFuzzer reads and writes its corpus folder all the time, and through the shared Windows folder the `latex` and `eml` targets managed 2 to 4 runs a second instead of 35 to 83 (Monday, September 28, 2026). Copy new finds back only if you want to keep them.

## Seed the corpus

The fuzzer finds its way faster when it starts from real files. Copy the fixtures that suit each target into its corpus folder before the first run:

```bash
cargo xtask fuzz-seed
```

Or for one target:

```bash
cargo xtask fuzz-seed --target bibtex
```

It only creates folders and copies files into `fuzz/corpus/`. Which fixtures go to which target is listed in `xtask/src/fuzz_seed.rs`; the small seeds for the math and JSON-RPC targets are in `fixtures/cloud/`. The nightly workflow seeds every target this way.

The `corpus`, `artifacts`, and `target` folders are not committed.

## When it finds a crash

cargo-fuzz saves the input under `fuzz/artifacts/TARGET/` and prints the command that runs it again, such as:

```bash
cargo +nightly fuzz run markdown fuzz/artifacts/markdown/crash-1234abcd
```

Fix the bug, then add the input as a regular test in the crate it came from, so it stays fixed. The loaders' property tests (`crates/textweaver-formats/tests/it/positions.rs`) and hostile-input tests (`crates/textweaver-formats/tests/it/hostile.rs`, and `hostile_w3d.rs` for DAISY, PowerPoint, spreadsheets, archives, and pictures) are the place for loader cases.
