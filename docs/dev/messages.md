# Writing messages

How to write the words textweaver says and shows: status messages, questions, errors, labels, setting helps, and button descriptions. The rules come from the messages that already work best, read aloud and on a 40-cell Braille display.

Every message lives in the message catalog, `crates/textweaver-lexicon/locales/`: one folder per language (`en`, `ar`, `de`, `es`, `fr`, `pt`), each holding the same files, one per area of the interface (`live.ftl`, `reading.ftl`, `settings.ftl`, and so on). A message has the same id, in the same area file, in every language. English is the source; [Translations](#translations) says how the other languages follow it. A setting's label and help also live in `INFO` in `crates/textweaver-app/src/settings_schema.rs`, and a command's help in `crates/textweaver-keymap/src/action.rs`; tests keep each pair equal, so change both, then run `cargo xtask regen` for the generated references.

The style tests are in `crates/textweaver-lexicon/src/i18n/style_tests.rs`. A new message that breaks a rule the tests check fails the test, which names the rule's number below. Where messages still break a rule, the file lists their ids, and each list may only shrink: when you fix a message, take its id off the list, and the test fails if you forget. The lists are the setting helps whose first sentence is longer than fifteen words (`LONG_FIRST_SENTENCE`), the questions asked after other text (`QUESTION_LATE`), the status messages whose first clause runs past 40 characters (`LONG_FIRST_CLAUSE`) or that start with a lead-in (`LEAD_IN`), and the translations that still hold a symbol (`KNOWN_SYMBOLS`). The three "Could not open" messages whose reason is the next step are exempt from rule 2. The list of messages allowed to repeat a sentence is empty.

To take an id off a shrink-only list, fix the message so it passes the rule, then delete its id from the list's array in `style_tests.rs` and lower the array's length in its declaration (`[&str; 202]` becomes `[&str; 201]`). The test fails in both directions: a message that breaks the rule and is not listed, and a listed id that now passes ("these now pass, or are gone: take them off LONG_FIRST_CLAUSE"). Never add an id to a list for a new message; write the message so it passes. The lead rules (rules 1 and 11) leave out the reason fragments a live source gives (`live-why-`, `live-link-bad-` and `live-topic-problem-`) and the fixed reasons a catalog request failed (`catalog-reason-`), because they are said after another message's lead ("Not a join link: ...", "No answer from Home shelf: ...") and are never heard first. A catalog message never carries the HTTP library's or the system's words: its `{ $reason }` is always one of the `catalog-reason-` sentences, which end with their own period.

## The rules

### 1. Meaning first

The first words say what happened or what this is. A fact that must survive a Braille line sits in cells 1 to 40.

- Good: "Opened essay.md.", "Bookmark 2 set at 40 percent.", "3 of 12".
- Not: a category or a count before the result ("Reading: Play or pause ..."), or a full path before the reason.
- Grammar comes with it: no verb stacked on another ("Table row added removed."). Tested: `english_catalog_has_no_stacked_verbs`.

### 2. Errors: what failed, why, what to do

The shape is "Could not VERB OBJECT: CAUSE NEXT STEP." The cause is often the system's words, `{ $error }`, which stay English in every language. Put no period right after `{ $error }`, and end with a sentence that says what to do or what still works.

- Good: "Could not save: { $error } Still editing. Try Save as."
- Good: "Could not scan the library: { $error } Check the library folders in Settings."
- Not: "Could not save the profiles: { $error }" (nothing to do next).
- Tested: `errors_get_a_next_step`, in all six languages. Every error gives a next step; only the three "Could not open" messages, whose reason is the step, are exempt.

### 3. Questions: the question first, naming what yes does, then "y or n"

- Good: "Quit textweaver? y or n", "Download the Lexend font, 206 KB, SIL Open Font License? y or n".
- Lower case "y or n", never "Y or N". No period after it, unless more text follows ("Use the notes from laptop here? y or n. This may be Cells, with 4 notes.").
- Name the object: "Use the notes from Ada's laptop? y or n", not "Use them?". When a stray key asks again, ask the whole question again.
- A question that changes or removes something asks before it acts (Reset all colors asks first).
- In the app, the dialog's name is the question without "y or n", because its Yes and No buttons show the keys. The status line and the terminal keep "y or n".
- Tested: `questions_end_with_y_or_n`, and `questions_come_first`, which fails when the first sentence of a message holding "? y or n" is not the question (`QUESTION_LATE` lists the older ones, such as "Exported essay.html. Open it? y or n.").

### 4. Casing

Sentences start with a capital. Labels, names, and choices are in sentence case ("Reading ruler"), and a choice after a label stays lower case ("Rate: automatic"). Proper names keep their case: Speech Cursor, Piper, Eloquence. A piece written to follow a lead-in may start lower case ("Could not open x: it is not a readable file").

### 5. Punctuation

A sentence ends with a period. Labels, prompts, names, choices, and list items do not. In a status-like message, prefer two short sentences to one joined with a semicolon. No em dashes, quotation marks inside messages, arrows, or symbols a speech engine skips or spells out. Tested in all six languages by `no_symbols_in_any_language`: arrows, check marks, box drawing, bullets, shapes, dingbats, and emoji fail; the ellipsis on a chooser's name ("Open…") is allowed.

### 6. Numbers and units

Digits for numbers. Text that is spoken spells its units: "3 percent", "265 words per minute", "contrast 6.1 to 1". Short forms ("%", "wpm", "KB") belong only on a title line or status bar that saves cells, and their spoken twin uses words.

- Units agree with the number: "1 word", "2 words". A setting's unit is a plural select on `$n` (`settings-unit-*`).
- Colors: say "Choose a name, or type a hex code"; a screen reader reads "#rrggbb" as "number sign r r g g b b". Only the two messages that teach the typed form show it. Tested: `hex_color_codes_appear_only_where_typing_is_taught`.

### 7. One word for each thing

- **document**: what you read. **file**: what is on disk.
- **cursor**, never "caret", in messages and in the guides. "Caret" stays only as the name of the ^ character.
- **speech engine**, never "backend". **voice**: one named voice.
- **the app** or **the graphical version**, never "GUI" and never "the window" for the program; "window" only for an actual window, such as one that opens. **terminal reader**: the other program. **Windows** only for the operating system.
- **version**, never "build" ("Citations are not in this version of textweaver.").
- **theme**: the whole look. **colors**: single parts.
- **note**, **highlight**, **bookmark**: three things.
- A command is named by its name in the menus and the palette: "The Voices command lists them."
- US spelling: color, center, license, favorite. `cargo xtask docs --check` checks the English catalog.
- One sentence, one id: never put the same sentence under two ids; reuse the id that has it.
- Tested: `english_catalog_uses_one_word_for_each_thing`, which fails on "backend", "caret" (except the key's own name), "GUI", "this build", "Choose Voice", "words a minute", the British spelling of center, and "e-mail" in a message, and `no_new_duplicate_sentences`, which fails when two ids say the same sentence (menu, setting, choice and other label ids may share their text). The rest of this rule, such as "the window" for the program, is for the reviewer.

### 8. Keys come from the keymap

Name a key with `{ $key }`, filled from the keymap, so a user's own keys and the classic preset are named right: the status line shows "Ctrl+S" and textweaver's voice says "Control S". Hard-code only keys a list or dialog owns: Enter, Escape, Delete, Up, and Down. Letters are lower case: "y or n". The keymap test catches hard-coded modifier chords; bare keys such as F2 are not caught yet, so check them by hand.

### 9. Positions

"k of n" first for an item ("3 of 12, Chapter 2"); "line 12 of 400, 3 percent" for text; "Page 12 of 30".

### 10. Counts and empties

Use real plural selects ("1 note", "2 notes"), never "(s)". Zero says "No notes." or "Nothing to read after the cursor."

### 11. The 40-cell rule

The key fact is in cells 1 to 40. A prompt label plus eight typed letters fits. A menu name fits. A question comes before what it is about. A status-like result fits whole, or its first 40 cells already carry the outcome. The owner reads computer Braille, one cell per character, so the catalog's test counts characters. The terminal reader's tests count cells with `textweaver_tui::ui::braille_cells`, which adds a cell for each capital and number sign as uncontracted braille does, and so is stricter.

- A status or announcement message's first clause (up to the first period, colon, semicolon, question mark, or exclamation mark, or the first line break), with sample values (eight letters for text, four digits for a number), fits in 40 characters. Names, labels, setting helps, choices, command descriptions, key names, button hints, and the reason fragments named above are left out. Tested: `status_messages_lead_within_forty_characters`, whose list `LONG_FIRST_CLAUSE` may only shrink.
- Such a message starts with the fact, not with a lead-in: "The", "This", "Your", "A message on", or the brand. Tested: `status_messages_start_with_the_fact`, whose list `LEAD_IN` may only shrink.

- The app's button descriptions (`gui-hint-*`) fit 40 cells and say what the name does not; Stop, Slower, Faster, and the sentence buttons have none, since their names say it. The full help stays in F1, Shift+F1, and the palette. Tested: `button_hints_are_short_in_every_language`, and in cells by `window_button_hints_fit_a_braille_line` in the terminal's tests.
- A setting's help starts with one sentence of at most fifteen words. The app shows that sentence under the form and gives it as the row's description; F1 says the whole help, and the settings reference prints it. Tested: `setting_helps_start_with_a_short_sentence`, whose list `LONG_FIRST_SENTENCE` may only shrink.
- A button's accessible name is its label without the key in parentheses; the key is its keyboard shortcut. A lone punctuation key is never shown as the key: Commands shows "(F2)", not "(:)".

### 12. What the tests check, and what they do not

Checked:

- Every id the code uses is in `locales/en`, every id there is used, no id is defined in two files of one language, and every translation has only English's ids (all of them, apart from the untranslated list), only English's variables, and plural keys its language uses (`crates/textweaver-lexicon/src/i18n/tests.rs`).
- The pseudo-locale run fails on any English left outside the catalog (`crates/textweaver-app/tests/it/pseudo_locale.rs`).
- Settings labels and helps equal `INFO`; command helps equal the keymap's.
- Of the style rules above, on the English catalog (`style_tests.rs`): stacked verbs (rule 1), the next step of an error (rule 2, in all six languages), the end of a question and the question first (rule 3), no symbols (rule 5, in all six languages), hex color codes (rule 6), the one-word list and duplicate sentences (rule 7), and the short first sentence of a setting help, the short button hints (in all six languages), and a status message's first clause within 40 characters with no lead-in (rule 11 and rule 1).
- 40 cells: about thirty terminal lines, every prompt and menu name in six languages, some sync and font messages, and the app's button descriptions.

Not checked yet, so a reviewer reads for them: meaning first beyond the lead-in words, casing, punctuation (a period, no em dash), units in spoken text, positions, and counts.

## Translations

English comes first, and translation is a pass of its own before each release.

- **Where a new message goes.** Add it to the area file that fits in `locales/en/`, beside the messages it belongs with. A feature with many messages of its own may start a new area file: create it in all six folders under the same name, since a test requires every language to have English's file names. Until it is translated, a language's copy may hold only its header comment. No id may be defined in two files of one language; a test names both files.
- **Translating now or later.** If you can translate, add the message to the same file in the five other folders. If not, add its id to `locales/untranslated.txt` (one id per line, in sorted order) and leave the other languages alone: until the pass, they say the message in English. Do not copy the English into the other languages, since a copy counts as translated and drops off the list.
- **The translation pass.** Before each release, the messages on the list are translated into all five languages, and their ids come off the list. `cargo xtask release` stops while the list holds any id and says how many; a dry run lists it as a problem. Translations go through a native-speaker review before a release.
- **What the tests check.** `built_in_translations_are_complete` fails when a language lacks a message that is not on the list, when the list names a message that is translated everywhere or that English does not have, and when the list is out of order. The pseudo-locale tests (`en-XA` and `ar-XB`) are built from English, so they still cover every message, translated or not.

The commands of `tw` that print for a person on a terminal, such as `tw broker`, `tw publish`, `tw join-qr` and `tw cw`, print English only and are not in the catalog. `tw catalog` and `tw position` are the other way: they run the app's own code silently, with the interface language from the settings, and print what the app says, so their words are in all six catalogs. What the app and the terminal reader say about live documents, the broker, publishing and joining is in all six catalogs. When a message needs a secret (a password, a join code, a join link), write the message so it names the secret and never holds it: "Join link copied." and "Join code: 16 characters, hidden.".

## See also

- [CONTRIBUTING.md](../../CONTRIBUTING.md): the accessibility expectations every change meets.
- [Using textweaver with a screen reader](../screen-readers.md): how messages reach the screen reader and the Braille display.
- [ADR-0025: Lexicon and message catalog](../adr/0025-lexicon-and-message-catalog.md) and [ADR-0030: Interface translations](../adr/0030-interface-translations.md): how the catalog works and what stays English.
- [Testing](testing.md).
- [Documentation index](../README.md).
