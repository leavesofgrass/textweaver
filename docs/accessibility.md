# Accessibility statement

textweaver is built first for people who use a screen reader or a Braille display, and for students with print disabilities. This page says what has been tested, how, and what has not.

textweaver is in beta. This statement describes release 0.1.0-beta.8, the newest release, and notes where a feature is newer than the last tested release.

## What textweaver aims for

- Every function is operable from the keyboard.
- Every control exposes a name and role to assistive technology.
- Changes are announced, with the meaning first.
- Color never carries meaning alone. Status is written in words, and marks differ in shape as well as color.
- Lines are short and plainly worded, so that a 40-cell Braille display can show each one without panning.
- Text size, fonts, spacing, and themes are user-configurable, including a high contrast theme.

## Newer features and how they treat assistive technology

- **The Braille view** (beta 4, the textweaver app) is for sighted learners, teachers, and transcribers. It is one image named "Braille view" with a description saying it is visual only. Its braille is never in the accessibility tree and is never announced, because a screen reader already sends braille to the display. Its dots differ by shape (a disc or a ring), never by color alone. See [The Braille view](reading-aids.md#the-braille-view).
- **CW** (beta 4) sends text as Morse code. A Braille display user reads the characters sent, or keyed, on the status line, which holds 40 cells with the newest character last; nothing extra is announced. With CW as the engine, textweaver's own messages are also sent in Morse code, so a screen reader is the way to hear them as speech. Keying with a Morse key needs no edit mode; every keyed character either lands as text or is spoken, never dropped in silence. The sidetone plays only with a speech engine that plays its own audio, so with a screen reader speaking for textweaver there is none, and your adapter's own is the one to use; a screen reader also stops speaking each time a Control key is pressed, so the bracket keys or keys of your own are the better keyboard keys. See [CW](cw.md).
- **Setting up a Morse key** (beta 7) is a list, not a drawing. Each row begins with what Enter does and puts a device's name last, so a 40-cell Braille line shows the action first, and every press it hears is named in words with its row. See [Set up a Morse key](cw.md#set-up-a-morse-key).
- **The Morse code learning tools** (beta 7) are in one menu, Tools, Morse code, behind one switch that is off for a new user, so a reader who never learns Morse code meets none of them. Practice progress is a list with one fact on each row, each row beginning with the word that says what it is and fitting 40 cells, with no streaks and no single verdict. Listening practice speaks its answer whole and shows it on the status line cut to 40 characters, ending "and more" when it is cut. Every practice message is in words; nothing depends on color. See [Learning Morse code](cw.md#learning-morse-code).
- **The Morse code tree** (beta 7) is a list of six rows, the same in the terminal reader and the app, each row beginning with the word that says what it is. In the app a drawing of the tree is also a real tree to a screen reader, with each place named in words; nothing in it depends on color, shape or position alone. The levels and set sizes were read from the Windows adapter's code and have not been tried with NVDA or JAWS. See [The Morse code tree](cw.md#the-morse-code-tree) and [Known limits](known-limits.md#morse-code-practice-and-the-code-tree).
- **Book catalogs and position sync** (beta 7) use the same lists as the library. Each row of a catalog begins with its state, then the title and author, so a 40-cell Braille line shows the meaning first ("Borrow. Moby-Dick, Herman Melville."). The server form is made of named fields, and every question is a "y or n" in words, never a color. The `tw catalog` and `tw position` commands do the same from a terminal, with one line to a fact. How NVDA, JAWS and a Braille display read the catalog list, the form and the questions has not been tested by ear. See [Book catalogs](catalogs.md), [Position sync](position-sync.md) and [Known limits](known-limits.md#book-catalogs-and-position-sync).
- **Links between documents** (beta 4) say where you arrived and how to go back, in words, in both forms.
- **Live documents** (beta 5) bring an MQTT broker's messages into a document that grows while you read it. Each new entry goes to the screen reader as one polite message with the meaning first, so it reaches a Braille display, and textweaver's own voice is off by default, so a reader can turn the screen reader's speech off and read by Braille alone. A new entry never moves the cursor, the Braille position, or the spoken range. Connection states are written in words, never by color. In the app, the live buttons name their state ("Show changes: on"). The terminal reader's status line carries the newest entry in 40 cells. Tests cover the app's accessibility tree, in which a new entry adds a node and leaves the others alone, and 40-cell lines. They have not yet been tried at a real net with NVDA, JAWS, and a Mantis Q40. See [Live documents](live-documents.md).
- **Joining a broker** (beta 5) is accessible without sight. The join code field is a password field to a screen reader, masked with one star per character, and says how many characters it holds rather than the code; `F3`, or the Show check box in the app, shows it as typed so that speech or a Braille display can check it. A join link can be pasted into any field, so a code never has to be read character by character. The join QR code is for a camera, so its dialog puts the words first: the warning comes first in words ("Anyone who sees this code can join."), the image is named "QR code for joining HOST" and never holds the link in its name, and the link is in a field to read and copy, with Copy the join link focused first. The terminal reader draws the code in block characters only when chosen, after a warning that a screen reader reads them as noise. Join from a QR image reads a photo or screenshot, so a blind user can join from a code someone sends. A large image is read on a helper thread, so the interface stays usable, and "Reading the QR image." is said once after a second.
- **Spelling marks and text direction** (beta 6, the textweaver app). In edit mode a misspelled word or a Markdown lint problem is its own text run, marked invalid for spelling or grammar, and on Windows it reaches UI Automation as a spelling or grammar error annotation, which NVDA reports with its Document Formatting setting for spelling errors on. This was checked through UI Automation by computer and has not yet been heard with NVDA; whether JAWS announces it is not confirmed. A paragraph in a right-to-left script is marked right to left, which Windows does not report. See [Spelling marks and text direction in the app](screen-readers.md#spelling-marks-and-text-direction-in-the-app).
- **An EPUB's accessibility information** (beta 6) is said in the document overview and printed by `tw info`, one fact to a line with the verdict first. It is what the publisher claims; textweaver does not check it. See [An EPUB's accessibility information](reading.md#an-epubs-accessibility-information).
- The keying adapters were checked from their manuals and not yet with the hardware; see [Known limits](known-limits.md).

## Translations

Messages new in beta 6 and beta 7 were written in English first and translated into the five other interface languages in one pass before each release. No native speaker has checked those translations yet; Known limits says which areas they cover.

## What has been tested

- **Windows, by listening.** A person who is blind has used the app and the terminal reader with NVDA and JAWS, and with a 40-cell Braille display. The app had two such sessions. The terminal reader's newest Braille layout is waiting for the checklist in [the screen reader guide](screen-readers.md).
- **By computer, on every release.** The app's accessibility tree is checked on Windows and Linux. On macOS a smoke run reads a document. These checks verify what is exposed to assistive technology, not what the assistive technology then says.
- **Contrast.** Every built-in theme is checked for contrast, and the spoken-word highlight is checked against the page.
- **Output files.** HTML, EPUB, Word, and PDF output are checked for structure and alternative text. See [Converting documents](converting.md).

## What has not been tested

- macOS with VoiceOver, and Linux with Orca, beyond basic functionality. Some basic testing has been done with both, but not every release gets a listening test with them, and the packages are otherwise built and checked by computer. More extensive testing with both is planned. NVDA and JAWS on Windows are tested by hand by the owner every day.
- Braille displays other than the one named above, and other cell widths.
- The settings marked "not yet verified" in [the screen reader guide](screen-readers.md).
- Other screen readers, such as Narrator.

## Known problems

See [Known limits](known-limits.md).

## Standards

This page makes no claim of conformance to WCAG or any other standard. No outside audit has been done, and no conformance report has been written.

## Tell us

If you encounter a barrier, report it on the project's [issue tracker](https://github.com/leavesofgrass/textweaver/issues). Say your system, your screen reader and its version, and what you heard or read on your display. A report from a combination listed under "not been tested" is especially welcome.

## See also

- [Using textweaver with a screen reader](screen-readers.md)
- [Known limits](known-limits.md)
- [Themes](themes.md)
