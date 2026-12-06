# CW: reading in Morse code

textweaver can read a document in Morse code instead of speech. CW (continuous wave, the radio amateur's name for Morse code sent as a tone) is a speech engine like Eloquence or eSpeak NG: choose it, press Play, and the document is sent as a tone, character by character. The highlight and RSVP follow each word as it is sent, the rate keys change the speed, and audio export writes the Morse code to a file. This guide describes how CW reads, its settings, how it shows the characters on the status line for a Braille display, how to key Morse code into a document with a key or paddle, and the `tw cw monitor` command for recording what a Morse key adapter sends.

## Choose CW

CW is the engine `cw`. Choose it in Settings, under Voice and speech (Speech engine: CW (Morse code)), or in `settings.toml`:

```toml
[speech]
backend = "cw"
```

From the command line, `tw speak --backend cw "CQ CQ"` sends a phrase, and `tw export-audio --backend cw FILE --out FILE.wav` writes a document as Morse code.

CW is used only when you choose it. If another engine fails, textweaver falls back to the next engine that can speak, as it always does, but never to CW: a document is never sent in Morse code unless you asked for it. With CW chosen, everything textweaver says aloud is sent in Morse code, its own messages included. Self-voicing readers who want messages in speech can use a screen reader for them (see [Who speaks](speech.md#who-speaks-the-accessibility-mode)).

## What is sent

The text is sent exactly as written. The speech normalizer is skipped: "10" is sent as the figures 1 and 0, "Dr." as D, R and a full stop, and no punctuation is spelled out in words. Letters of either case, the figures, and the punctuation of the International Morse code (Recommendation ITU-R M.1677-1) are sent: `. , : ? ' - / ( ) " = + @`, the multiplication sign as X, and the accented letters ä, ö, ü, ñ, ç, å, à, è and é. Five signs in wide use that the recommendation does not define are sent too: `! & ; _ $`.

A character Morse code does not have, such as `#`, `*`, or a letter with an accent that is not in that list, is skipped. The word around it is still sent, and when the reading ends the status line says how many characters were skipped ("3 characters not sent in Morse code.").

### Prosigns and document structure

With the setting CW prosigns on (the default), the document's structure is sent as prosigns, the procedure signals sent as one character without the usual gap between their letters:

- **BT** (`-...-`) after each heading and each paragraph, so a heading has BT before it (the break after the paragraph above) and after it.
- **AR** (`.-.-.`, end of message) when the reading reaches the end of the document.

Structure is never spelled out in words: "heading level 2" is not sent. A prosign written in the text between angle brackets is sent as a prosign: `<AR>`, `<AS>`, `<BK>`, `<BT>`, `<CT>`, `<HH>`, `<KA>`, `<KN>`, `<SK>`, `<SN>`, `<SOS>`, in either case. With CW prosigns off, no structure is sent and angle brackets are skipped like any character Morse code does not have.

## Speed and timing

Speeds are in words per minute on the PARIS standard: a dit is one unit and a dah three, with one unit between the elements of a character, three between characters, and seven between words. At 20 words per minute a unit lasts 60 milliseconds.

Two speeds are set, each from 5 to 50 words per minute:

- **Character speed** (default 20): how fast each character is sent.
- **Effective speed** (default 10): the overall speed. When it is below the character speed, the characters keep their speed and only the gaps between characters and words are stretched, so the text goes at the effective speed. This is Farnsworth spacing, computed with the ARRL's formula. It lets a learner hear each character at full speed, as it will sound on the air, with time to recognize it. At or above the character speed, the spacing is standard.

While CW is the engine, the rate keys (+ and - while reading, as for speech) change the character speed by one word per minute, and the effective speed with it in proportion: at 20 and 10, one step up gives 21 and 11. The reading goes on from the last word at the new speed. "Character speed 21, effective 11 words per minute." is said (in Morse code, since CW is speaking). Repeat sentence slower does not slow CW down.

While CW is the engine, the rate on the title line (the status bar's lower right in the textweaver app, the title line in the terminal reader) shows the CW speeds instead of the speech rate: "CW 20 wpm, effective 10", or "CW 20 wpm" when the effective speed is at or above the character speed, so the spacing is standard. It follows the rate keys and the settings at once. Say Status says it in words: "CW at 20 words per minute, effective 10". On a 40-cell Braille display the character speed comes first, so it stays on the first line of the display when the effective speed does not fit.

## The tone

The tone is a sine wave, 600 Hz by default (CW tone, 200 to 1500 Hz). CW tone is the pitch of sent Morse code: reading, audio export, and practice. The sidetone heard while keying has a pitch of its own (see [the sidetone](#following-along-the-status-line-rsvp-and-the-sidetone)). Each element rises and falls over 5 milliseconds on a raised-cosine curve, so it starts and stops without a click. The pitch keys move the tone by semitones from the CW tone, and the volume keys change its loudness as they change speech. The CW tone level (default 50 percent) sets how loud the tone is before the speech volume; a lower level is easier on the ears over a long session.

## Following along: highlight, RSVP, and the status line

The highlight follows the word being sent. Its timing is not estimated: textweaver computes where each word starts in the audio it plays, so the highlight moves when the word's first element sounds, and it stops when the audio pauses. RSVP (Alt+Shift+R) shows the word being sent. Dots and dashes are never shown.

For a reader who follows on a Braille display, the status line shows the characters as they are sent, newest last, after "CW:", in at most 40 cells: "CW: CQ CQ DE". A screen reader shows the status line on the Braille display, so each character appears as it starts to sound. textweaver itself announces nothing extra for them; the line is shown, not said. In the terminal reader, a screen reader that speaks changes on the screen may also speak the line as it changes; if it does, and you want the characters on the Braille display only, check your screen reader's settings for reading screen changes. To keep the status line for messages, turn off CW characters on the status line.

## The settings

```toml
[speech.cw]
wpm = 20
effective_wpm = 10
tone_hz = 600
volume = 50
prosigns = true
status_line = true
practice_threshold = 90
practice_group = 5
practice_groups = 10
practice_delay_ms = 1000
```

- `wpm`: the character speed, 5 to 50 words per minute.
- `effective_wpm`: the effective (Farnsworth) speed, 5 to 50; at or above `wpm`, standard spacing.
- `tone_hz`: the pitch of sent Morse code, 200 to 1500 hertz.
- `volume`: the tone level, 0 to 100 percent of full scale, before the speech volume.
- `prosigns`: send structure as prosigns (BT, AR) and read prosigns written as `<BT>`.
- `status_line`: show the characters being sent on the status line.
- `practice_threshold`, `practice_group`, `practice_groups`, `practice_delay_ms`: Morse code practice (see [Practice and training](#practice-and-training)).

A change applies from the next sentence; while CW is reading, the reading goes on from the last word with the new value. These settings sync between computers, except the ones that describe this computer's own keys and adapter: the key preset and keys, mouse keying, the MIDI input, notes and channel, and the low-delay sidetone (see [Settings for keying](#settings-for-keying)).

In Settings, while CW is the speech engine, the speeds, the tone, and its level are at the top of Voice and speech, with the prosigns and the status line, and Voice and speech lists no voice, rate, or pitch. With any other engine they are in Morse code, with the keying settings in Morse code: keys and Morse code: typing; the practice settings are in Morse practice. Typing a word such as `wpm` or `sidetone` in the search finds a setting from anywhere. See [Settings](settings.md#morse-code).

## Key Morse code into a document

With a key or paddle, Morse code you key is typed where the keyboard would type: in the document in edit mode, in prompts, in the find and replace fields, in the command palette, and in list filters. textweaver does the keying itself. The adapter, key or mouse button only reports when each contact closes and opens; textweaver times the dits and dahs, decodes the characters, and plays a sidetone while the key is down. Keying works the same whichever speech engine is chosen.

Keying is a mode that you turn on and off, so ordinary typing is never taken for Morse code by surprise. It needs no edit mode, and it stays on until you turn it off.

### Set up a Morse key

The guided command **Set up a Morse key** finds your key by listening to it, then saves what it heard when you say so. Use it the first time, and whenever you change keys. It is in the Tools menu and in the command palette (F2), and it has no shortcut key. Its companion, **Choose a Morse key input**, is next to it and picks a MIDI input from a list without listening (see the end of this section).

1. Open the command palette with F2, type "Set up a Morse key", and press Enter. Or open the Tools menu and choose it. textweaver says, for example, "Set up a Morse key. Press it now: a MIDI key, a keyboard key, a mouse button. Each press is named with its row. Enter acts on the row in focus. Escape leaves." The ways it names are the ways this program can hear. For a way it cannot, the intro says so, for example "Keyboard keys: not available here." If keying was on, setup pauses it and says "CW keying is paused while setup is open."
2. A list opens. Every row begins with what Enter does on it, and a device's name comes last, so a 40-cell Braille line shows the action first. The first row is "Press your Morse key now". Below it are one row for each connected MIDI input, a row for keyboard keys, a row for the mouse buttons, "Enter: automatic MIDI input", "Enter: choose from a list instead", and "Enter: close this list". The arrow keys move through the rows.
3. Press your key. Setup names the press with its row, and focus moves to that row. A MIDI key says, for example, "Heard dit, row 2 of 6: NAME." followed by "Enter uses it.", or "Heard note 60, row 2 of 6: NAME." followed by "Enter learns it.", when the note is not one keying uses now. A keyboard key says "Heard key KeyZ, row 3 of 6." A mouse button says "Heard left mouse button, row 4 of 6."
4. Press Enter on the row in focus.
   - A MIDI key that sent one of the notes keying listens for saves that input as the one keying listens to: "Saved: Morse key input NAME."
   - A MIDI key that sent another note, and a keyboard key that is not a Morse key yet, open a second list, "Dit and dah". Press the dit side of the key, then the dah side, and press Enter on the save row. With one side only, Enter saves it as a straight key. For a MIDI key the save row says what it saves, for example "Enter: save dit, dah and input: NAME", and it saves the notes and the input together: "Saved: dit note 60, dah 61, input NAME." For keyboard keys it saves the keys: "Saved: keys. Dit KeyZ, dah KeyX." A keyboard key that is already a Morse key says "Already a Morse key", and Enter says that nothing needs changing.
   - The mouse row saves mouse keying on: "Saved: mouse keying on. Left button dit, right dah, middle straight."
   - "Enter: automatic MIDI input" saves automatic, so a known key adapter is used when it is connected.
5. Press Escape to leave. textweaver says "Setup closed.", then what was saved, or "Nothing changed.", then where keying is: "CW keying is on again." if it was on, or "CW keying is off." with the key that turns it on.

Nothing is saved until you press Enter on a row that saves, and Escape saves nothing. If a save fails part way, every setting setup touched is put back, and textweaver says "Nothing was saved. Settings are as before." Keying returns to how it was when setup opened.

Setup does not open every input blindly. When a known key adapter is connected, it listens to the known adapters only. It does not open an input whose name says Bluetooth, or one that gave no answer earlier, until you press Enter on that input's row: "Enter tries: NAME." It then waits up to 20 seconds. Two inputs with the same name are never tried one at a time: "Two inputs share this name. Not opened: NAME." If nothing is heard for 60 seconds, listening stops: "Nothing heard in 60 seconds. Listening stopped. Enter listens again."

**Choose a Morse key input** opens a list that listens to nothing. Its rows are "Enter: find my key by pressing it" (which goes to the setup above), automatic, no MIDI input, each connected input ("Enter chooses: NAME"), a row for the keyboard keys, and a row for the mouse buttons. The row of the saved choice reads "Chosen: NAME", or "Chosen, not connected: NAME" when that input is not connected now. Each Enter saves that one choice at once and says it, and the list stays open until you press Escape ("Input list closed."). On the keyboard row, Enter steps through Control keys and bracket keys, Control keys, bracket keys, and no keyboard keys; keys of your own, set in Settings, are kept and are replaced by the first choice. On the mouse row, Enter turns mouse keying on or off.

### Turn keying on and off

Press **Alt+Shift+F11** (Option+Shift+F11 on a Mac). The command, CW keying, is also in the Edit menu and the command palette. textweaver stops speaking and says "CW keying on. Key Morse code to type." It adds the keyer ("Keyer: iambic B, 20 words per minute."), says when mouse keying is on, and names each MIDI input as it starts listening ("CW keying: listening to NAME."). When nothing takes keyed text where you are, for example in reading mode, it adds "Nothing here takes keyed text. Turn on edit mode with Ctrl+E. Or open the command palette with F2." Press the key again to say "CW keying off."

Keying stays on when you leave edit mode. It ends only when you turn it off, or while "Set up a Morse key" is open. Turning it off never types what was still being keyed: those characters are spoken instead (see [Where keyed text goes](#where-keyed-text-goes)).

### The ways to key

Keying has three kinds of source: a MIDI adapter, keyboard keys, and mouse buttons. Each is a source of the same three contacts, dit, dah and straight key, and the keyer sees a contact as closed while any source holds it. You may use more than one at once. Swap CW paddles swaps dit and dah for every source, and never moves the straight key.

#### A MIDI adapter

The setting **CW MIDI input** says which MIDI input keying listens to. Choose it in Settings, under Morse code: keys, or with Choose a Morse key input.

- **Automatic** (the default) listens to a known key adapter when one is connected: an input whose name starts with CTR2, TinyMIDI, Vail or HaliKey, or has the words Tiny and MIDI in turn. With none connected, it listens to every MIDI input. When a known adapter then arrives, textweaver closes the others and says "Key adapter connected. Other MIDI inputs closed: 2."
- **An input you choose** is the only one opened. textweaver finds it by its identity from the system first and by its name second. If it finds it under a new identity or name, it saves the new pair without saying so.
- **Off** listens to no MIDI input, and says nothing about one that is missing. Only keyboard keys and the mouse key then.

A MIDI contact closes on a note on and opens on a note off, or a note on with velocity 0. The notes and the channel are settings, with the defaults of the TinyMIDI and the CTR2 MIDI (see [Settings for keying](#settings-for-keying)).

When an input goes away or comes back, keying follows by itself. textweaver lists the inputs again every two seconds. An input that is unplugged is closed: "Disconnected: NAME. Keying will use it again when it comes back." When it is plugged in again, textweaver opens it and says "CW keying: listening to NAME." A chosen input that is not connected when keying starts is said, "Not connected: NAME. Keying will use it when it is connected.", and keying listens for it. With no inputs at all: "No MIDI inputs. Keying will listen when one is connected."

Some inputs open slowly, a Bluetooth adapter that is switched off most of all. If an input has not answered after 4 seconds, textweaver says "No answer yet from NAME. Waiting up to 60 seconds." The wait never holds up the app, and your other keys go on working. If it still has not answered after 60 seconds: "Stopped waiting for NAME: no answer in 60 seconds. Check that it is switched on and in range. Keying will listen if it answers." An input that the system lists but will not open, which the system calls an invalid port, says "Cannot open NAME. It is listed, but the system will not open it." followed by what to try.

Two inputs can have the same name. When the system gives them no identity of their own, textweaver knows each by its name and place in the list, and shows them as "NAME, 1 of 2" and "NAME, 2 of 2". Choosing one of them chooses both: they are opened together, never one alone. If the name you saved now fits several inputs that textweaver cannot tell apart, it says "2 MIDI inputs match NAME. Choose one in Settings, under Morse code." and opens none of them.

#### Keyboard keys

The setting **Keyboard keys for Morse keying** says which keys act as a Morse key while keying is on. The choices are:

- **Control keys and bracket keys** (the default): Left Control is dit and Right Control is dah, and the left bracket is dit and the right bracket is dah.
- **Control keys**, **Bracket keys**, or **No keyboard keys**.
- **The keys chosen below**: Own dit key, Own dah key and Own straight key. Each is one physical key, by its standard name, such as KeyZ, Space, Comma or ControlLeft. The name follows the key's place on a United States keyboard, whatever layout is in use. A single switch that sends Space or Enter can be a straight key this way.

These keys cannot be chosen: Escape, Shift, Alt, the system key, the menu key, Insert, Caps Lock, Num Lock, Scroll Lock, and every number pad key. A name that is wrong is said when keying turns on: "Morse key not known: NAME. Use a name such as KeyZ or Space.", "Morse key refused: NAME. That key is needed for something else.", or "Morse key chosen twice: NAME. It keys the first of dit, dah, straight."

While keying is on, a chosen key keys and does nothing else: it types nothing and starts no shortcut. With the default choice, that includes the bracket keys, so use the Morse code for a bracket or turn keying off to type one. Keys are named by their place on the keyboard, not by what they type. A key held for more than 10 seconds is let go, and textweaver says "Keyboard key stopped: held 10 seconds."

Control held together with another key is a command, not a keyed element. A chosen key pressed with Alt or the system key, or with a Control key that is not itself held as a paddle, is the shortcut, as it is with keying off. In the graphical app a Control key held as a paddle is still Control, so pressing S while it is down saves the document. On Windows, AltGr, which the system sends as Left Control and then Right Alt, never keys.

A screen reader stops speaking each time a Control key is pressed, and textweaver cannot prevent that. To hear speech while you key, choose the bracket keys or keys of your own.

#### Mouse buttons

The setting **Mouse buttons as a Morse key**, which the command **CW mouse keying** (Edit menu and command palette) turns on and off, makes the mouse a key while keying is on: the left button is dit, the right button is dah and the middle button is a straight key. Swap CW paddles swaps left and right. Turning it on while keying is on says "Mouse keying on. Left button dit, right dah, middle straight key." Turning it off says "Mouse keying off. The mouse works as usual." With keying off, the command says "Mouse keying is set. It starts with CW keying."

In the graphical app, every press of these three buttons anywhere in its window keys and does nothing else: the caret does not move and no menu opens. Other buttons, the wheel, pointer movement, touch and pen go on working. Turn mouse keying off from the keyboard with the command, which works with a dialog open. In the terminal reader, textweaver takes the mouse only while both keying and mouse keying are on. It says "Clicks and the wheel go to keying now. A screen reader's clicks key too, and the wheel does not scroll." The terminal's own selection with the mouse is off meanwhile. If the terminal refuses, textweaver says "Mouse keying fails in this terminal" and why. A button held for more than 10 seconds is let go, with "Mouse key stopped: held 10 seconds."

#### What each program can use

- **The graphical app** uses all three: MIDI inputs, keyboard keys (its key releases are real, and Control keys arrive) and mouse buttons.
- **The terminal reader** uses MIDI inputs and mouse buttons. It uses keyboard keys only where the terminal reports key releases, and it never takes the terminal's word for that: it finds out from the events. The Windows console reports them, and so do terminals with the kitty keyboard protocol (kitty, foot, WezTerm and Alacritty). Keying says what it knows: "Terminal keys not proven yet. Press a Morse key to try them." until a real release arrives, then "Keyboard keys can key in this terminal." If key presses and releases arrive together three times with no real release among them, it concludes the terminal sends none and says "Keys cannot key here: this terminal sends no real key releases. Use mouse buttons or a MIDI key." A terminal that does not report key releases cannot key from the keyboard at all. `tw cw monitor --no-midi` shows what yours reports.
- **A Control key pressed alone gives the terminal reader no event** in the terminals tried, so the Control keys are not Morse keys there until one arrives. If Control keys are the only ones chosen, keying says "Control keys cannot key in a terminal. Choose the bracket keys in Settings." Use the bracket keys, or keys of your own, in a terminal.

### The keyer and your speed

A paddle has two contacts, dit and dah. textweaver's keyer turns them into elements at the keying speed, with one unit of silence after each element. **CW keyer** chooses how, from six types:

- **Iambic B** (the default): squeezing both paddles sends dits and dahs in turn, starting with the paddle closed first. If both paddles were closed during an element, one more opposite element follows it when you let go: squeeze for A and let go during the dah, and you key di-dah-dit, an R.
- **Iambic A**: the same, but releasing the squeeze ends with the element sounding: the same squeeze keys A.
- **Ultimatic**: of two paddles held, the one pressed last repeats.
- **Single lever**: the paddle closed first owns the lever, and the other is ignored until it is let go.
- **Bug**: the dit paddle is timed and repeats, as on a bug's vibrating arm, and the dah paddle keys the tone by hand, as long as you hold it.
- **Straight key**: no keyer. Either contact keys the tone directly, for a straight key or a bug plugged into a paddle adapter.

A straight key on its own MIDI note, the CTR2 MIDI's extended paddle mode, a keyboard key you chose as a straight key, and the middle mouse button always key by hand, whatever the keyer. When keying turns on, textweaver says the keyer and the speed: "Keyer: iambic B, 20 words per minute."

The options of the keyer, all settings:

- **CW keying follows character speed** (on by default) runs the keyer at the character speed. Off, it runs at **CW keying speed** (5 to 60 words per minute, 20 by default), so you can key at one speed and listen to documents at another.
- **CW dot and dash memory** (on by default): a paddle tapped while an element sounds, or in the silence after it, is sent next even if you have let it go. Off, only a paddle still held when the element ends is sent. Iambic B's extra element does not depend on it.
- **CW keyer weighting** (25 to 75 percent, 50 by default) is how much of a dit and the silence after it is tone. Higher makes every dit and dah longer and every silence shorter by the same time; lower does the reverse. The speed does not change, and what you key is decoded the same.

The decoder adapts to your speed. It starts from the keying speed, then learns the length of your dits and dahs from the last two dozen elements you keyed, so a straight key decodes at your own speed and rhythm. It is tested from 5 to 30 words per minute with every element and gap off by up to a fifth. A character ends after a silence of about two units. If you change speed a great deal, the first character at the new speed may be decoded wrong; the next ones follow. Its options:

- **CW automatic spaces** (on by default): a space is typed after a silence as long as the word gap. Off, a pause never types a space; key the Space code or press the space bar.
- **CW keying word gap** (4 to 20 units, 5 by default) is how long that silence is, counted in units of the speed the decoder has learned. Raise it if spaces appear where you did not mean them.

When automatic spaces are off, keying says so as it starts: "Automatic spaces are off."

### What is typed

- **Letters, figures, and punctuation** of the Morse code are typed as you key them, letters in lower case. Morse code has no case; see the code Shift below.
- **Accented letters** are typed in lower case: é, ä, ö, ü, ñ, ç, à and è.
- **A space** is typed when the silence after a character is as long as the word gap, about five units. You press nothing between words; you pause. No space follows a space, and none starts a line.
- **Prosigns** that have no character of their own are typed in angle brackets: AR as `<AR>`, AS as `<AS>`, CT as `<CT>`, SK as `<SK>`, SN as `<SN>`, BK as `<BK>`, and SOS as `<SOS>`. This is the form CW reads back as the prosign.
- **BT** starts a new paragraph in the document.
- **HH**, the error sign (eight dits or more), erases the word you were keying; between words, it erases the word before and its space. Only text that keying typed, and only while it is still just before the cursor, is erased. "Error sign: tm erased." is said.
- **A code Morse code does not have** types nothing, and "Not a Morse character." is said.

#### Codes that two characters share

Some codes are shared, and keying reads each one a single way:

- AR (dit dah dit dah dit) is also the plus sign. Keyed, it is the prosign `<AR>` in the document and the plus sign in a one-line place such as a prompt.
- AS (dit dah dit dit dit) is also the ampersand. Keyed, it is `<AS>` in the document and the ampersand in a one-line place.
- BT (dah dit dit dit dah) is also the equals sign. Keyed, it is a new paragraph in the document and the equals sign in a one-line place.
- CT (dah dit dah dit dah) is also KA, its other name. Keyed, it is always `<CT>`.
- KN (dah dit dah dah dit) is also the left parenthesis. Keyed, it is always the left parenthesis. The right parenthesis is dah dit dah dah dit dah.
- The letters a-grave and a-ring share dit dah dah dit dah. Keyed, it is always a-grave; a-ring is sent, and never typed.

The Shift code turns the first three the other way, as described under the codes for editing: Shift and then AR types the plus sign in the document and `<AR>` in a prompt, and likewise for AS and BT. The plus sign, the ampersand and the equals sign can also be typed from the keyboard. Reading is the other way: CW sends the plus sign and `<AR>` with the same code.

### Where keyed text goes

Each keyed character goes to the place that takes text now, found in this order: a yes-or-no question, a list, a prompt, the document in edit mode, or nothing.

**Every keyed character either lands as text or is spoken. None is dropped in silence.** What does not land is said as the word keyed, then "not typed": "cq not typed." It is said at the end of the word, when 28 characters wait, after two seconds, when the place changes, and when keying turns off.

- **The document in edit mode**: the text goes in at the cursor. The Enter code starts a new line. The Escape code does what Stop does, which is to stop reading, or to finish editing when nothing is being read. The palette code opens the command palette.
- **A prompt**, such as Save as, Open file, or the command palette, which is itself a prompt: the text goes in at the caret. The Enter code acts as Enter and the Escape code as Escape. The palette code does nothing: "Close this first, then open the palette."
- **Find and replace**: both fields take keyed text. The Enter code acts as Enter in "Find what". It is refused in "Replace with".
- **A list that filters as you type**, and the file browser: the keyed text goes into the filter. The Enter and Escape codes act as those keys. In the file browser the Backspace code erases nothing, since that list keeps its filter to itself.
- **Any other list**: a keyed letter never chooses, jumps or marks. It is spoken, with "Nothing here takes keyed text." the first time in that list. The Enter and Escape codes act as those keys.
- **A yes-or-no question**: see the safety rules below.
- **A secret field**: it takes nothing from the key. See the safety rules below.
- **Reading mode, or no place at all**: nothing takes the text. A keyed letter is never a quick key. textweaver says "Nothing here takes keyed text. Turn on edit mode with Ctrl+E. Or open the command palette with F2." once, then speaks what you keyed as "NAME not typed." The Escape code stops reading, and the palette code opens the command palette.
- **Elsewhere in the graphical app**: when a dialog is open and no text field has the focus, only a question or a list of the app's own takes keyed text. Anything else says that nothing takes it.

**Where CW keying types** limits this. Everywhere, the default, is as above. The document only types keyed text in the document in edit mode, and in a practice answer. Anywhere else, keyed text is spoken, and textweaver says "Keying types in the document only. The setting is Where CW keying types."

Keyed text is never typed after keying ends. When you turn keying off, what was decoded and not yet typed, the character under way included, is spoken.

### The codes for editing

Six codes of textweaver's own let you edit with the key alone. They are not Morse characters; each is chosen so that no character or prosign is one element away from it. Each can be changed or turned off, and all six are turned off at once by the switch **CW codes for editing**. With it off they are not Morse characters, and keying says "Not a Morse character."

- **Shift**: dit dah dah dah dit (`.---.`). The next letter is a capital. The next figure or sign types its pair, as set in CW Shift figures and CW Shift signs. By default, 3 types the number sign (#), 5 the percent sign (%), 6 the caret (^), 7 the ampersand (&) and 8 the asterisk (\*). The comma types the less-than sign, the period the greater-than sign, the slash the backslash, the apostrophe the grave accent, the left and right parentheses the left and right square brackets, the hyphen the tilde, and the exclamation mark the vertical bar. Shift before AR, AS or BT types the other reading of the shared code. Shift again cancels it. While Shift waits, a word gap types no space. A character with no pair says "No Shift sign for" and the character.
- **Backspace**: dah dit dit dah dah (`-..--`). Erases the last keyed character, and says nothing.
- **Enter**: dit dah dah dit dit dah (`.--..-`). Acts as the Enter key where it is allowed.
- **Space**: dah dah dit dit dah (`--..-`). Types a space.
- **Escape**: dah dah dit dah dit dit (`--.-..`). Acts as the Escape key.
- **Command palette**: dah dit dit dah dah dah (`-..---`). Opens the command palette. It is the Backspace code with one more dah, so a dah too many after Backspace opens the palette, and the palette code with its last dah lost erases a character.

The codes are settings, CW Shift code, CW Backspace code, CW Enter code, CW Space code, CW Escape code and CW palette code, in Settings under Morse code: typing. Write a code as dit and dah, or as dots and dashes. An empty code turns that one off. A code that is already a Morse character, or the error sign, is kept in the settings and not used: "Backspace code not used: it is a Morse character." Two codes alike use the first: "Escape code not used: Enter has the same code." A pair of Shift signs is the character keyed, then the sign typed, with a space between pairs; a bad pair says "Shift pair" and the pair "not used". These problems are said when keying turns on and when you change the setting.

### The safety rules

- **No keyed character answers yes.** When a question waits, a keyed Y says "Yes needs the keyboard here. Key N for no." and the question is said again. The Enter code only says it again. A keyed N or A, and the Escape code, answer no. The palette code says "Close this first, then open the palette."
- **The Enter code is refused in three places**, where an answer replaces many things or sends something out: "Replace with" in find and replace, the live source form ("Live source"), and the live check-in form ("Check-in"). It says "Enter needs the keyboard here." Press Enter on the keyboard there.
- **A secret field takes nothing from the key**: the prompts for a GitHub token and a live source's password. Not a character, not a code, not even Shift. textweaver says only "Keyed text not taken: secret field. Type it on the keyboard." at the end of the word, and never says or shows what was keyed.
- **Erasing removes only keyed text.** The Backspace code and the error sign remove the run of characters keyed into this place that still sits, unbroken, just before the caret. Any command from the keyboard, any change of the text or the caret, or another place ends the run. Text you typed on the keyboard, pasted, completed, or that was already there is never removed. When nothing keyed can be erased, textweaver says "Backspace: nothing keyed to erase." or "Error sign: nothing keyed to erase."
- **A practice answer takes text only.** In the "Type what you heard" prompt every code types its text, the Enter, Escape and palette codes do nothing, and BT types the equals sign: "Enter and Escape codes are off here. Rest the key, or press Enter."

### Following along: the status line, RSVP, and the sidetone

The status line shows what you key, newest last, after "CW:", in at most 40 cells: "CW: cq de". A screen reader shows the status line on a Braille display, so each character appears as it is decoded. It is shown and not spoken, since the sidetone is what you hear. In edit mode while keying, Alt+Shift+R (RSVP) shows the word being keyed, large, one word at a time; press it again to close it. Outside keying, RSVP is not offered in edit mode.

The sidetone is a tone at **CW sidetone pitch** (`sidetone_hz`, 600 Hz by default, 200 to 1500 Hz) and the CW tone level, with the same soft edges as reading in Morse code, heard while the key is down. Its pitch is apart from CW tone, so you can key at one pitch and hear documents sent at another; both are 600 Hz until you change one. Turn it off with **CW sidetone** (`[speech.cw] sidetone = false`). A new pitch or level is heard at once, even with the key down, and without a click; turning the sidetone on or off applies the next time keying turns on.

It plays through the **Output device**, the sound device speech plays on, and it follows that device. It plays only with a speech engine that plays its own audio (Eloquence, eSpeak NG, SAPI and OneCore voices, DECtalk, Piper, Omnivox, or CW). There is none with the silent engine or when a screen reader speaks for textweaver; use your adapter's or your radio's own sidetone then. When the sound device changes, is unplugged, or is chosen again, textweaver opens the sidetone on the new one. It says "Sidetone restarted: device changed." once the sidetone sounds again, and does not repeat it within 10 seconds. If the device is not ready after 2 seconds, textweaver says "Sidetone silent: sound device not ready. Keying still types. Trying for 30 seconds." and tries every 2 seconds. When it sounds again: "Sidetone back." After 30 seconds without a device it says "Sidetone off: sound device not ready in 30 seconds. Keying still types. Turn keying off and on to try again." Keying goes on, typing as before, through all of this.

**CW sidetone low delay** (on by default) asks the sound device for a smaller buffer, so the tone follows the key sooner. If the device runs dry, textweaver opens it again once with a larger buffer. Turn the setting off if the sidetone crackles; it applies the next time keying turns on. It stays on this computer, since it belongs to its sound device.

### Adapters

textweaver uses the documented messages of each adapter. `tw cw monitor` (below) shows what yours sends, and the note numbers are settings.

#### N6ARA TinyMIDI

The TinyMIDI is a Bluetooth LE device; its USB-C port is for power only. A switch on it chooses its mode. After switching modes, remove it from the computer's Bluetooth devices and pair it again, since the computer remembers the mode it saw first. The red light blinks twice at power-on in keyboard mode, and not at all in MIDI mode.

- **MIDI mode** (switch to the right): pair it with the computer, then run "Set up a Morse key" and press the key. Dit is note 20 and dah note 21, the defaults. It works in the terminal reader and the graphical app. On Windows, textweaver reads MIDI through the Windows Runtime MIDI interface, which lists Bluetooth LE MIDI devices; `tw cw ports` should list it. Because its name says Tiny and MIDI, automatic finds it as a known adapter. Its touch paddle reaches 30 words per minute, and its maker recommends iambic A above 20 (iambic B may cause errors there).
- **Keyboard mode** (switch to the left): pair it as a Bluetooth keyboard. It types `[` for dit and `]` for dah, the bracket keys, which are in the default choice. The graphical app takes those keys for keying while keying is on. The terminal reader can key from them only where the terminal reports key releases.

#### CTR2 MIDI

Use the CTR2 MIDI in MIDI mode, connected by a USB-C data cable (a charge-only cable does not work). Its maker says Bluetooth MIDI is not supported on Windows, and Bluetooth can add up to 15 milliseconds, enough to upset iambic timing. It always uses MIDI channel 1.

- Turn its own keyer off, so it sends the paddle contacts as they are and textweaver does the keying.
- In **normal paddle mode** (green light off), the left paddle (tip) is note 20 and the right (ring) note 21, the defaults. In **extended paddle mode** (green light on; a long press of the knob in its Home knob mode), the jack is a straight key on note 30, the default straight key note, and PTT on 31, which keying ignores.
- Leave **Extended BTN** (option F in its terminal menu) off. With it on, the paddles move to notes 96 and 97 (98 and 99 in extended paddle mode), and some buttons send 20 and 21: if you use it, set CW dit MIDI note and CW dah MIDI note to 96 and 97, and the straight key note to 98. Or use "Set up a Morse key" and press each paddle: it learns the notes.
- Optionally set **CW MIDI channel** to 1, so nothing on another channel is taken for a paddle.

#### VBand and Vail keyboard adapters

These adapters are keyboards: dit is Left Control and dah Right Control, which are in the default choice of keyboard keys. In the graphical app, a Control key held as a paddle still works as Control for other keys. In the terminal reader the Control keys do not key, since a terminal does not report Control pressed and released on its own; choose the bracket keys or keys of your own there, or use the adapter's MIDI mode. The Vail adapter's own MIDI mode uses notes 0, 1, and 2 (straight key, dit, dah): set the three notes to match if you use it.

### Settings for keying

Settings are in Settings, under Morse code, Morse code: keys, and Morse code: typing. A row there, "Keying now", shows what keys at this moment in words: off, no key, the keyboard keys, the mouse, and the MIDI inputs listening. It is shown and never set.

The keyer and the decoder, which sync between computers:

- **CW keyer** (`keyer`): iambic B (the default), iambic A, ultimatic, single lever, bug, or straight key.
- **CW keying follows character speed** (`keying_follows`), on; **CW keying speed** (`keying_wpm`), 5 to 60, 20.
- **CW dot and dash memory** (`keyer_memory`), on; **CW keyer weighting** (`keyer_weight`), 25 to 75 percent, 50.
- **CW automatic spaces** (`auto_space`), on; **CW keying word gap** (`word_gap`), 4 to 20 units, 5.
- **Swap CW paddles** (`swap_paddles`), off.
- **CW sidetone** (`sidetone`), on; **CW sidetone pitch** (`sidetone_hz`): 200 to 1500 hertz, 600 by default; typed in hertz, or moved 10 hertz at a time.

Which keys and inputs, which stay on this computer:

- **CW MIDI input** (`midi_input`): automatic (the default), off, or an input. `midi_input_name` keeps the chosen input's name, to find it again when its identity changes.
- **CW dit MIDI note** (`dit_note`, 20), **CW dah MIDI note** (`dah_note`, 21), and **CW straight key MIDI note** (`straight_note`, 30), each 0 to 127.
- **CW MIDI channel** (`midi_channel`): 0 for any channel (the default), or 1 to 16.
- **Keyboard keys for Morse keying** (`keys_preset`): control_and_brackets (the default), control, brackets, custom or off. **Own dit key** (`keys_dit`), **Own dah key** (`keys_dah`) and **Own straight key** (`keys_straight`) apply with custom.
- **Mouse buttons as a Morse key** (`mouse_keying`), off.
- **CW sidetone low delay** (`sidetone_low_delay`), on.

Where keyed text goes and the codes, which sync between computers: **Where CW keying types** (`typing_in`: everywhere, the default, or document), **CW codes for editing** (`extended_codes`, on), the six codes (`code_shift`, `code_backspace`, `code_enter`, `code_space`, `code_escape`, `code_palette`), and **CW Shift figures** and **CW Shift signs** (`code_shift_figures`, `code_shift_signs`).

A new speed, keyer, note, channel, swap, key choice, mouse choice, MIDI input, sidetone pitch or code applies at once while keying. Turning the sidetone on or off, and its low delay, apply the next time keying turns on. See [Settings](settings.md#morse-code).

## Practice and training

textweaver teaches Morse code by ear. It sends a group of characters, you type what you heard, and it tells you in words how you did. Nothing is shown before you answer: there are no dots and dashes on screen, and neither the status line nor RSVP shows a practice group while it is sent.

The commands are in the **Morse code practice** submenu of the **Tools** menu, and in the command palette (F2):

- **Koch practice** (`cw_practice_koch`): groups of the characters of your Koch lesson.
- **Random character practice** (`cw_practice_characters`): groups drawn evenly from every character the Koch course teaches.
- **Random word practice** (`cw_practice_words`): common English words and the abbreviations of a contact (CQ, DE, RST, 73, QTH and others), at least as many letters a group as the group size.
- **Practice progress** (`cw_practice_progress`): says your Koch lesson, its newest character, and your latest three rounds: "Koch lesson 3 of 40, newest R. Latest rounds: 92, 84, 78 percent."

### A round

A round is ten groups of five characters by default. Each group opens a prompt, "Group 1 of 10", and the group is sent. Type what you heard and press Enter. Case and spacing do not matter, and you may type while the group is still being sent, as you would copy on the air.

textweaver then says the score, count first, and the next group's number: "5 of 5, all correct. Group 2 of 10." When something was missed, it says what, and then what was sent: "4 of 5. Missed: K as R. Sent: K M R K M." A miss is a character copied as another ("K as R"), one not copied ("M not copied"), or one typed that was not sent ("E extra"). Your answer is lined up with the group by the fewest changes, so one missed character does not count every later one wrong. Punctuation is named in words: "period", "comma", "equals" (the BT sign), "slash", and "question mark".

- **Enter with nothing typed** sends the group again: "Again, group 2 of 10."
- **Escape** stops the round: "Practice stopped." An unfinished round is not kept.

After the last group, textweaver says the round's score: "Round: 46 of 50, 92 percent."

### The Koch method

The Koch method sends characters at full character speed from the start, so you learn each one by its sound rather than by counting dots and dashes, and adds one character at a time. Lesson 1 is K and M. When a Koch round scores 90 percent or better, the next character is added and said: "Lesson 2: added U." Below that, textweaver says what is needed: "90 percent adds the next character." Lesson 40 has all 41 characters, and a round passed there says "Every character learned."

The order is the one Learn CW Online (LCWO) teaches, taken from its source code:

K M U R E S N A P T L W I . J Z = F O Y , V G 5 / Q 9 2 H 3 8 B ? 4 7 C 1 D 6 0 X

The newest character of a lesson comes up about one time in three, so it is heard often while it is new.

Practice uses the CW settings. The usual Koch setup is the default: characters at 20 words per minute, with Farnsworth spacing for an effective 10. As you improve, raise the effective speed toward the character speed.

### Practice settings

- **CW practice pass mark** (`practice_threshold`, default 90, 50 to 100 percent): the round score that adds the next Koch character.
- **CW practice group size** (`practice_group`, default 5, 2 to 10 characters).
- **CW practice round length** (`practice_groups`, default 10, 1 to 50 groups).
- **CW practice start delay** (`practice_delay_ms`, default 1000, 0 to 5000 milliseconds): the quiet before each group, described below.

### Which engine sends the groups

With CW as your speech engine and textweaver speaking its own messages, everything is in Morse code: the prompt's message is sent, and the group follows it. With a screen reader speaking the messages, the group waits for the message as described next.

With another engine, which is the usual way to practice, textweaver's messages are spoken and the groups go to a CW engine started for practice alone. So that speech and Morse code do not overlap, each group waits for the message before it to be spoken, at your speech rate, and then for the start delay. With a screen reader speaking instead, the wait follows textweaver's speech rate setting, not the screen reader's; if a group starts before your screen reader finishes, raise the start delay.

### Progress

Your Koch lesson and your latest 20 rounds are kept in `cw-practice.json` in textweaver's data folder, so each person on a computer has their own. Practice progress is not synced between computers; the practice settings are, like the other CW settings.

## Record what a key adapter sends: tw cw monitor

`tw cw monitor` prints what a Morse key adapter sends, in words, with the time each message or key arrived, until you press Escape. It only prints: nothing is keyed, sent, or played. Use it to check what an adapter sends before keying with it, or to find the note numbers of an adapter whose notes differ from the defaults.

```text
tw cw monitor
```

Each line puts the meaning first, for a 40-cell Braille display:

```text
Note 20 on (dit in the usual mapping), channel 1, velocity 127, at 2.315 seconds, from TinyMIDI
Note 20 off (dit in the usual mapping), channel 1, velocity 0, at 2.377 seconds, from TinyMIDI
Key [ (character 005B) down, at 4.102 seconds
Key [ (character 005B) up, at 4.160 seconds
```

`tw cw ports` lists the MIDI inputs, each with its identity, and says which of them keying listens to. It only lists: nothing is opened. Its one option, `--home DIR`, reads the settings from that folder, as the environment variable TEXTWEAVER_HOME does.

The monitor stops on Escape or Control+C. Its options:

- `--port TEXT`: listen only to the MIDI input with this identity, as `tw cw ports` prints it, or else to the inputs whose name contains the text in any case, such as `--port tinymidi`.
- `--no-keys`: MIDI only. `--no-midi`: keys only.
- `--seconds N`: stop after N seconds instead of waiting for Escape.
- `--stamps`: add each MIDI message's driver stamp, and how far it moved the message's time back from its arrival.
- `--home DIR`: read the settings from that folder, to mark the input your settings choose.

When it listens to keys, the monitor says at the start, on a line that begins "Keys:", whether this terminal reports key releases.

Notes 20 and 21 are named "dit" and "dah in the usual mapping", the TinyMIDI's and CTR2 MIDI's; 30 and 31 the CTR2's straight key and PTT in its extended mode; 0, 1, and 2 the Vail adapter's straight key, dit, and dah. Controllers (such as the CTR2's knobs, controllers 100 to 107) are printed with their number and value.

### N6ARA TinyMIDI

The TinyMIDI is a Bluetooth LE device (its USB-C port is for power only). A switch chooses its mode.

- **MIDI mode** (dit note 20, dah note 21): pair the TinyMIDI with the computer, then run `tw cw ports` to check that it is listed, and `tw cw monitor --port tinymidi`. On Windows, textweaver reads MIDI through the Windows Runtime MIDI interface, the one that lists Bluetooth LE MIDI devices. After switching modes, remove the device from the computer's Bluetooth list and pair it again, since the computer remembers the mode it saw first.
- **Keyboard mode** (dit `[`, dah `]`): pair it as a keyboard, run `tw cw monitor --no-midi`, and key. The Windows console reports presses and releases; on Linux and macOS, only terminals with the kitty keyboard protocol (kitty, foot, WezTerm, Alacritty) report releases, and the monitor says at the start which kind it has.

### CTR2 MIDI

The CTR2 MIDI connects by USB (a USB-C data cable) in MIDI mode; its maker says Bluetooth MIDI is not supported on Windows. It always uses MIDI channel 1: the left paddle (tip) is note 20 and the right (ring) note 21, or in extended paddle mode 30 (straight key) and 31 (PTT). With Extended BTN mode on, the paddles move to notes 96 and 97 (or 98 and 99 in extended mode). Its buttons send a note when released, and its knobs controllers 100 to 107. Turn its keyer off so it sends the paddle contacts as they are; textweaver does the keying. Connect it, then run `tw cw monitor --port ctr2`.

### Keyboard adapters

The VBand and Vail adapters are keyboards: dit is Left Control and dah Right Control. A terminal reports Control pressed on its own only in some cases (the Windows console, and terminals with the kitty keyboard protocol); `tw cw monitor --no-midi` shows what yours reports. Where it reports no releases, key from MIDI, or from the graphical app.

## See also

- [Speech engines and voices](speech.md)
- [Reading aids: RSVP](reading-aids.md)
- [Settings](settings.md)
- [The command line](command-line.md)
