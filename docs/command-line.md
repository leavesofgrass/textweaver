# The command line

`tw` is textweaver's terminal program. On its own it opens the terminal reader; with a command it does one job without the reader, such as `tw text`, `tw speak`, `tw convert` and `tw cite`. This page is for anyone who uses `tw` in a terminal or a script. It gives the rules every command follows, so that what you learn in one command works in the next. Each command's own options are in its guide and in `tw COMMAND --help`.

## One program

| You type | What happens |
|---|---|
| `tw` | The terminal reader opens with no document. |
| `tw essay.md` | The terminal reader opens `essay.md`. `tw open essay.md`, the older spelling, does the same. |
| `tw convert essay.md --to html` | The command runs without the reader and ends. So do the other commands. |
| `tw --help` | Every command, and the reader's options. |

`tw` and the app are one program, `textweaver`. On its own, or with a document, `textweaver` opens the app: `textweaver essay.md` opens `essay.md` in the app, not in the terminal reader. It runs the terminal program instead in three cases:

| You type | What happens |
|---|---|
| `textweaver --tw essay.md` or `textweaver --cli essay.md` | The same as `tw essay.md`; `--tw` and `--cli` mean the same and come first. |
| `textweaver convert essay.md --to html` | A command given to `textweaver` runs as `tw convert` does, so scripts written for earlier releases keep working. |
| `tw` | The program started under the name `tw` is the terminal program. |

On Linux and macOS `tw` is a link to `textweaver`. On Windows `tw.exe` is a small console program that starts `textweaver.exe --tw` with the same arguments and waits for it, passing on its exit status; `textweaver.exe` itself is a windowed program, which a terminal does not wait for, so use `tw` in terminals there. Releases up to beta 2 had a separate app, `textweaver-gui`, and `textweaver` was a second name for `tw` that opened the terminal reader. <!-- history -->

The reader's options go before the file: `tw --no-speech essay.md`, `tw --mode hybrid`, `tw --theme light essay.md`, `tw --backend espeak`, `tw --home DIR` and `tw --log`. They do not go with a command. A document whose name is also a command's name, such as a file called `convert`, opens with `tw open convert` or `tw ./convert`.

The reader needs a terminal. Started with standard output going to a file or a pipe, `tw` says so in one error line and ends with exit status 1, instead of drawing the reader into the file.

## The rules in one table

| Rule | What it means |
|---|---|
| Inputs | The file, folder or text a command works on comes first, without a flag: `tw text essay.md`. |
| Actions | An action is a word after the command, not an option: `tw library add FOLDER`, `tw stats clear`, `tw dictate list`. |
| Output | `--out PATH` writes to a file or folder; `-o` is its short form. |
| Format | `--to FORMAT` names what is written: `tw convert --to pdf`, `tw text --to markdown`, `tw cite export --to ris`, `tw marks essay.md --to bibtex`. |
| JSON | `--json` prints the facts as JSON on every command that prints facts. JSON keys are English and never translated. |
| Data folder | `--home DIR` uses another data folder for one run, on every command that reads or writes textweaver's files. |
| Language | `--lang` names a language: `tw dictate --lang de`, `tw ocr read scan.png --lang fra`. |
| Questions | A command asks a yes or no question only when it runs in a terminal. `-y` or `--yes` answers yes for you. |
| Exit status | 0 done; 1 failed or nothing found; 2 the command was typed wrong. |
| Errors | One line on standard error: "Error: what failed: why. What to do." |
| Results | Results go to standard output; progress and questions go to standard error. |

## Actions

A command that does more than one thing takes the action as a word after its name, and each action has its own `--help`:

```bash
tw library add Readings
tw library search mitochondria
tw stats clear
tw dictate list --json
tw changes accept draft.docx --out final.md
tw study export --anki cards.apkg
tw library queue add week4.pdf
```

An action can have actions of its own: `tw library queue` lists the reading queue, and `tw library queue add FILE`, `remove FILE` and `next` change it and read it; `tw library review` prints the review list ([The library](library.md#the-reading-queue)).

`tw library` alone still lists the library, `tw stats` alone still prints the statistics, and `tw changes FILE` alone still lists the changes. The older option spellings still work, and are left out of `--help`: `tw library --add`, `--remove`, `--search` and `--continue`, `tw stats --clear`, `tw dictate --list`, and `tw changes --accept-all` and `--reject-all`.

## Output and format

`--out` writes a file or, for `tw convert`, a folder. `-o` is the short form, and `--output` still works.

```bash
tw speak "Hello" --out hello.wav
tw cite export --to ris -o references.ris
```

`--to` names the format. Older spellings still work, and are left out of `--help`: `--format` (in `tw text` and `tw settings export`), `--export` (in `tw marks`), `--output`, and `--language` (in `tw dictate`). `tw cite format` keeps `--as` for its markup, because it chooses plain text, Markdown or HTML for the same references.

## JSON

Every command that prints facts takes `--json`, either on the command or on the subcommand that prints them: `tw info --json`, `tw text --json` (the same as `--to json`), `tw cite list --json` (and `check`, `styles`, `add`, `import`, `remove`, and `export` with `--out`), `tw settings path --json`, `tw components list --json`, `tw ocr status --json`, `tw broker account list --json`, `tw broker pin --json`, and every action of `tw catalog` and `tw position` ([their keys](#json-for-catalogs-and-positions)). The keys are English in every language.

## tw info

`tw info FILE` prints facts about a document, one to a line, label first: the file, format, title, author and language, then counts of characters, words, sentences, lines and paragraphs, the structure ("Structure: 12 headings, 3 tables"), and the reading time. For an EPUB, the book's own accessibility information follows the title, author and language, the verdict first, as the document overview says it ([An EPUB's accessibility information](reading.md#an-epubs-accessibility-information)):

```text
Title: Cells
Author: Ada Example
Accessibility: screen reader friendly, per the publisher.
Summary: Every picture has a description.
Readable with: text.
Features: table of contents, alternative text.
Hazards: none.
```

An EPUB that gives none prints "No accessibility information given." With `--json`, the `accessibility` key holds the metadata as the book gives it (`summary`, `access_modes`, `sufficient`, `features`, `hazards`, `conformance`, `certifier`), and is `null` for a document that is not an EPUB. `--exact` counts words and sentences with the reader's full segmentation, at any size.

## The data folder

textweaver keeps your settings, places, notes and libraries in its data folders. `tw settings path` names them all, with the log file. `--home DIR` puts all of them under `DIR` for one run; the `TEXTWEAVER_HOME` environment variable does the same for every run. `--home` works on `tw` and `tw open` (the reader), `speak`, `voices`, `backends`, `convert`, `export-audio`, `library`, `vault`, `dictate`, `marks`, `notes`, `migrate-star`, `cite`, `settings`, `define`, `stats`, `study`, `summarize`, `changes`, `sync`, `serve`, `components`, `update` and `broker`, on each action of `catalog` and `position`, and on `tw ocr status` and `tw ocr download`, where the OCR models are kept.

With a command, give `--home` after the command's name, as in `tw components list --home D:/x`, not before it. `tw --home D:/x components list` is refused as a mistake in the command, because the options before a command's name are the reader's, which do not go with a command. Some commands with actions, such as `tw broker`, `tw notes` and `tw study`, take `--home` on each action; put it after the action. For the reader alone, `--home` goes before the file, with the other reader options.

## Questions

A command that removes or downloads something asks first: `tw cite remove`, `tw stats clear`, `tw settings reset`, `tw settings profile delete`, `tw components download` and `remove`, `tw ocr download` and `tw dictate download`. The question goes to standard error and ends with "y or n"; type `y` or `yes`, in any case, and press Enter. Anything else keeps things as they are.

A question needs a terminal. When standard input is a pipe or a file, as in a script, `tw` never waits for an answer: it stops with exit status 1 and says "Add --yes to go ahead without a question." Add `-y` or `--yes` when you mean it.

## Catalogs and position sync

`tw catalog` and `tw position` do from a script what Catalogs and "Sync my place now" do in the app, with the same saved servers, the same answers you gave there, and the same folders for downloads. They make no request you did not ask for: no quiet check runs, and opening a book with `tw position` sends and fetches nothing by itself.

- `tw catalog list` lists the saved servers: each name, with the host of its catalog and of its sync address. An address is never printed, since a secret one holds a key.
- `tw catalog add NAME ADDRESS [--user NAME] [--sync ADDRESS]` saves a server as the app's form does: it tests the address and the sign-in first. Give an empty `ADDRESS` (`""`) for a sync server with no catalog.
- `tw catalog forget NAME` forgets a server and the passwords kept for it. It asks first; `--yes` answers.
- `tw catalog browse NAME [PATH]` lists one level, its rows numbered from 1. `PATH` is row numbers from the first page, separated by slashes: `tw catalog browse Library 2/5` lists what row 5 of row 2 holds. A level opens at its first page, never at the place you left it in the app, and the place you left is kept.
- `tw catalog search NAME WORDS` searches one catalog; `tw catalog search --all WORDS` searches every saved catalog, as Search all does.
- `tw catalog get NAME PATH [--as FORMAT] [--to FOLDER]` downloads the book at `PATH` and prints its file. The book goes where the app's downloads go, under textweaver's own name for it; a book downloaded before is not fetched again. `--as epub` chooses one of the formats the book offers. `--to FOLDER` also copies it into a folder of your own, under the same name, numbered when the name is taken, never over a file.
- `tw catalog new [NAME] [--get]` checks one server, or every saved catalog, for new books now and lists them. `--get` downloads them too, except from a catalog that asks for use by people only, which is refused in words.
- `tw catalog check NAME` tests the address and the sign-in: "Pass" and the first page's title, or the error with exit status 1.
- `tw position status FILE` says where the book's sync server holds its place. Nothing moves and nothing is sent.
- `tw position pull FILE` goes to the server's place, unless the place here is newer, and keeps it as the book's place. Nothing is sent.
- `tw position push FILE` sends the place here to the book's sync server. Nothing is fetched.

The book's sync server is the one the app chose for it: its own choice, the server it was downloaded from, or the server for other books.

### Passwords

A password is never an argument and never read from the environment. When a server asks for one, `tw` asks on the terminal, and what you type is not shown or spoken. In a script, give `--password-stdin` and the password as one line on standard input. With no terminal and no `--password-stdin`, the command stops with exit status 1 and says how to give it. A password is used for that one request; it is kept only as the app keeps it, by the server's own setting.

### The app's questions

Where the app would ask "y or n", `tw` answers yes only with the flag for exactly that question, and otherwise stops with exit status 1, the question, and the flag that answers it. A flag answers that question for that server and address only.

| Flag | Answers yes to | Kept |
|---|---|---|
| `--home-network` | Is this server on your own network? | Recorded for this server's address, as in the app. |
| `--allow-plain-http` | Sign in, or send a key, over plain http with no encryption. | Recorded for this server's address, as in the app. |
| `--same-sign-in` | `tw catalog add`: send the catalog's password to a sync address on another host. | Recorded for this server. |
| `--keep-password` | `tw catalog add`: keep the saved password for an address that changed. | For this save. |
| `--check-new` | `tw catalog add`: check this catalog quietly for new books. Without it, the answer is no. | Recorded for this server. |
| `--allow-home-link` | Follow a link of this catalog into your own network. | This run only. |
| `--allow-plain-link` | Follow a plain http link from an https catalog. | This run only. |
| `--allow-large` | `get` and `new`: a download over 500 megabytes. | This run only. |
| `--save-unreadable` | `get` and `new`: save a format textweaver cannot open. | This run only. |
| `-y`, `--yes` | `tw catalog forget`: forget the server. | Not applicable. |

A question with no flag, such as trying http when https does not answer, or saving a server whose test failed, stops the command; answer it in the app's Catalogs, or correct the address.

### JSON for catalogs and positions

With `--json`, each command prints one object. Its keys are stable and English. No value holds a password, a key, or an address: servers are named by name, id and host.

- `list`: `servers`, each with `id`, `name`, `catalog_host`, `sync_host` (either may be `null`), `signs_in` and `check_new`.
- `browse` and `search`: `server`, `title`, and `rows`, each with `number` (from 1), `kind` and `text`. The kinds are `level`, `book`, `more`, `search`, `sort-filter`, `facet`, `download`, `download-later`, `other-formats`, `details`, `web-page`, `sample`, `format`, `fact`, `skipped`, `new-since`, `server`, `add-server` and `search-all`.
- `get`: `server`, `file` (the download), and `copy` (the copy made with `--to`, or `null`).
- `new`: `books`, each with `server`, `title`, `authors` and `human_use_only`; `files`, the books downloaded with `--get`; `not_downloaded`, a line for each book not downloaded; and `said`, the app's messages.
- `check`: `server`, `ok`, `title` and `rows`, the number of rows on the first page.
- `add` and `forget`: `server` (the id), `name`, `done` (`added` or `forgotten`) and `said`, the app's last message about it.
- `tw position`: `op` (`status`, `pull` or `push`), `server` (its name, or `null`), `off` (sync turned off for this book), `direction` (`both`, `receive-only` or `send-only`), `waiting` (places kept to send later for this book) and `said`, the app's messages, which say what happened.

## Exit status

| Status | Meaning |
|---|---|
| 0 | Done. |
| 1 | Something failed, or nothing was found: `tw search` with no match, `tw define` with no definition, `tw lint` with problems, `tw cite check` with keys missing from the library, `tw convert` with a file that failed, a question with no terminal, and the reader with no terminal. |
| 2 | The command was typed wrong: an unknown option, or a value that is missing or not allowed. The message names it. |

A script can test the status: `tw cite check essay.md || echo "Some keys are missing."`.

## Error lines

An error is one line on standard error, starting with "Error:", then what failed, why, and what to do when there is something to do:

```text
Error: Cannot open notes.md: there is no file named notes.md here. Check the name.
```

## Control characters on a terminal

A document can hold control characters that a terminal acts on instead of showing, such as an escape sequence that sets the window title or writes to the clipboard. When standard output is a terminal, `tw text`, `tw search` and `tw info` leave out every control character except tab and line feed, so the rest of such a sequence prints as ordinary text. Error lines on a terminal follow the same rule, since they may quote a title or a file name. Output that goes to a pipe or a file is written exactly as the document holds it. Setting the environment variable `TEXTWEAVER_ASSUME_TERMINAL=1` makes `tw` treat its output as a terminal, which is how textweaver's own tests check this.

## Reading standard input

`tw speak -` reads the text to speak from standard input, so a pipe can feed it. To hear what is on the clipboard:

- PowerShell: `Get-Clipboard | tw speak -`
- macOS: `pbpaste | tw speak -`
- Linux: `wl-paste | tw speak -`, or `xclip -o -selection clipboard | tw speak -`

## A closed pipe

Results are written so that `tw search essay.md word | head` ends quietly once `head` has its lines.

## See also

- [Quick start](quickstart.md)
- [Settings](settings.md), for `tw settings path` and `--home`
- [Updates](updates.md), for `tw update`; [Notes](notes.md), for `tw notes links`, `tw study due`, and `tw study export` and `tw study import` (Anki packages); [Optional components](components.md), for `tw components`
- [Converting documents](converting.md), [Citations](citations.md) and [Dictation](dictation.md), for those commands' own options
- [CW: reading in Morse code](cw.md#record-what-a-key-adapter-sends-tw-cw-monitor), for `tw cw monitor`, which prints what a Morse key adapter sends, in words, with the time of each message or key (options `--port`, `--no-keys`, `--no-midi`, `--seconds`, `--stamps` and `--home`), and `tw cw ports`, which lists the MIDI inputs, each with its identity, says which of them keying listens to, and opens none (option `--home`)
- [Running the broker for a live log](live-broker.md#textweavers-own-broker), for `tw broker` (and its `account` and `pin` actions) and `tw publish`, which publishes a document live, again on each save, or with `--check-in` one entry (the older names `tw share` and `tw send` still work as hidden aliases); `--qr FILE` on `tw broker --join-code` and `tw publish` saves the join link as a QR code (PNG, or SVG for a name ending in `.svg`), and `tw join-qr IMAGE` prints the join link in a QR code image ("Join link: ..."), or one line saying why there is none, with exit status 1
- [Obsidian vaults](vault.md), for `tw vault` (import, export, and the read-only `backlinks`, `unresolved`, `tags`, and `properties`)
- [Troubleshooting](troubleshooting.md)
