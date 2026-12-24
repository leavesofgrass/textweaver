# CW: reading in Morse code

textweaver can read a document in Morse code instead of speech. CW (continuous wave, the radio amateur's name for Morse code sent as a tone) is a speech engine like Eloquence or eSpeak NG: choose it, press Play, and the document is sent as a tone, character by character. The highlight and RSVP follow each word as it is sent, the rate keys change the speed, and audio export writes the Morse code to a file. This guide describes how CW reads, its settings, how it shows the characters on the status line for a Braille display, how to key Morse code into a document with a key or paddle, how to learn Morse code with textweaver's learning tools (practice by copying, sending, listening and echo, and the Morse code tree for finding each code), and the `tw cw monitor` command for recording what a Morse key adapter sends.

## Turn Morse code features on

Everything in this guide is behind one checkbox, **Morse code features**, in Settings, under Voice and speech (`speech.cw.features`). It is off for a new reader, because most readers never use Morse code. A search of the settings for "Morse" finds it.

While it is off, neither app shows anything about Morse code: no Morse code menu or command, in the menus, the command palette, the keyboard help or Help's search; no CW among the speech engines; no Morse code settings; and no link to this guide in Help. Keying cannot start, so no keyboard key, mouse button or MIDI input is taken, and the list of MIDI inputs is never read. A Morse command run some other way, such as a key you bound yourself, says "Morse code features are off. Turn on Morse code features in Settings, Voice and speech." and does nothing else. The `tw cw` commands run either way.

If your settings already show Morse code use when you update, textweaver turns the checkbox on once and says so: "Morse code features on. Your settings show Morse code use. Turn them off in Settings, Voice and speech." Morse code use means CW as the speech engine, any Morse setting changed from its default, a practice record, or the learning tools turned on. After that the choice is yours, and it is never changed again.

Turning the checkbox off while Morse code is in use stops keying, closes the key setup, the comfort check, a practice round, the code tree and the practice progress, and moves speech from CW to the default engine, saying so. Nothing in your settings is erased: turn it on again and everything is as it was. The learning tools keep their own switch as a second level (see [Turn the learning tools on](#turn-the-learning-tools-on)).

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
learning = false
practice_threshold = 90
practice_group = 5
practice_groups = 10
practice_delay_ms = 1000
practice_mode = "copy"
practice_weighting = true
practice_send_pause_ms = 3000
practice_listen_pause_ms = 1300
practice_order = "lcwo"
practice_order_custom = ""
practice_session_minutes = 15
tree_sound = true
tree_lesson_only = false
```

- `wpm`: the character speed, 5 to 50 words per minute.
- `effective_wpm`: the effective (Farnsworth) speed, 5 to 50; at or above `wpm`, standard spacing.
- `tone_hz`: the pitch of sent Morse code, 200 to 1500 hertz.
- `volume`: the tone level, 0 to 100 percent of full scale, before the speech volume.
- `prosigns`: send structure as prosigns (BT, AR) and read prosigns written as `<BT>`.
- `status_line`: show the characters being sent on the status line.
- `learning`: the switch for the Morse code learning tools, off for a new user (see [Turn the learning tools on](#turn-the-learning-tools-on)).
- `practice_threshold`, `practice_group`, `practice_groups`, `practice_delay_ms`, `practice_mode`, `practice_weighting`, `practice_send_pause_ms`, `practice_listen_pause_ms`, `practice_order`, `practice_order_custom`, `practice_session_minutes`: Morse code practice (see [Practice settings](#practice-settings)).
- `tree_sound`, `tree_lesson_only`, `tree_view`, `tree_zoom`, `tree_direction`: the Morse code tree (see [The Morse code tree](#the-morse-code-tree)). The listing above shows only some of the settings; the keying settings are under [Settings for keying](#settings-for-keying).

A change applies from the next sentence; while CW is reading, the reading goes on from the last word with the new value. These settings sync between computers, except the ones that describe this computer's own keys and adapter: the key preset and keys, mouse keying, the MIDI input, notes and channel, the contact filter, the settings saved for each key, and the low-delay sidetone (see [Settings for keying](#settings-for-keying)).

In Settings, while CW is the speech engine, the speeds, the tone, and its level are at the top of Voice and speech, with the prosigns and the status line, and Voice and speech lists no voice, rate, or pitch. With any other engine they are in Morse code, with the keying settings in Morse code: keys and Morse code: typing; the learning settings are in Morse code: learning. Typing a word such as `wpm` or `sidetone` in the search finds a setting from anywhere. See [Settings](settings.md#morse-code).

## Key Morse code into a document

With a key or paddle, Morse code you key is typed where the keyboard would type: in the document in edit mode, in prompts, in the find and replace fields, in the command palette, and in list filters. textweaver does the keying itself. The adapter, key or mouse button only reports when each contact closes and opens; textweaver times the dits and dahs, decodes the characters, and plays a sidetone while the key is down. Keying works the same whichever speech engine is chosen.

Keying is a mode that you turn on and off, so ordinary typing is never taken for Morse code by surprise. It needs no edit mode, and it stays on until you turn it off.

### Set up a Morse key

The guided command **Set up a Morse key** finds your key by listening to it, then saves what it heard when you say so. Use it the first time, and whenever you change keys. It is in Tools, Morse code, and in the command palette (F2), and it has no shortcut key. It never depends on the switch for the learning tools. Its companion, **Choose a Morse key input**, is next to it and picks a MIDI input from a list without listening (see the end of this section).

1. Open the command palette with F2, type "Set up a Morse key", and press Enter. Or open the Tools menu, then Morse code, and choose it. textweaver says, for example, "Set up a Morse key. Press it now: a MIDI key, a keyboard key, a mouse button. Each press is named with its row. Enter acts on the row in focus. Escape leaves." The ways it names are the ways this program can hear. For a way it cannot, the intro says so, for example "Keyboard keys: not available here." If keying was on, setup pauses it and says "CW keying is paused while setup is open."
2. A list opens. Every row begins with what Enter does on it, and a device's name comes last, so a 40-cell Braille line shows the action first. The first row is "Press your Morse key now". Below it are one row for each connected MIDI input, a row for keyboard keys, "Enter: press any key for the dit", a row for the mouse buttons, "Enter: automatic MIDI input", "Enter: choose from a list instead", and "Enter: close this list". The arrow keys move through the rows.
3. Press your key. Setup names the press with its row, and focus moves to that row. A MIDI key says, for example, "Heard dit, row 2 of 6: NAME." followed by "Enter uses it.", or "Heard note 60, row 2 of 6: NAME." followed by "Enter learns it.", when the note is not one keying uses now. A keyboard key is named in words: "Heard key Z, row 3 of 6." A mouse button says "Heard left mouse button, row 4 of 6."
4. Press Enter on the row in focus.
   - A MIDI key that sent one of the notes keying listens for saves that input as the one keying listens to: "Saved: Morse key input NAME."
   - A MIDI key that sent another note, and a keyboard key that is not a Morse key yet, open a second list, "Dit and dah". Press the dit side of the key, then the dah side, and press Enter on the save row. With one side only, Enter saves it as a straight key. For a MIDI key the save row says what it saves, for example "Enter: save dit, dah and input: NAME", and it saves the notes and the input together: "Saved: dit note 60, dah 61, input NAME." For keyboard keys it saves the keys: "Saved: keys. Dit Z, dah X." A keyboard key that is already a Morse key says "Already a Morse key", and Enter says that nothing needs changing.
   - The mouse row saves mouse keying on: "Saved: mouse keying on. Left button dit, right dah, middle straight."
   - "Enter: automatic MIDI input" saves automatic, so a known key adapter is used when it is connected.
5. Press Escape to leave. textweaver says "Setup closed.", then what was saved, or "Nothing changed.", then where keying is: "CW keying is on again." if it was on, or "CW keying is off." with the key that turns it on. After a save it adds "Next, try Morse key comfort check." (see [Check how the key fits your hand](#check-how-the-key-fits-your-hand)).

**Press any key.** The rows "Enter: press any key for the dit" in the first list and "Enter: press any key for the dah" in "Dit and dah" hear a key that the plain listening does not, such as a function key, a volume key or Left Control. Press Enter on the row ("Press the key for the dit. Escape stops."), then press the key. textweaver names what the keyboard or device really sent, in words: "Heard F13. Enter uses it." The row then reads "Enter uses F13 as the dit", and Enter on it uses the key, as a heard key does. From then on the key is named in words, in the list and in what is saved.

- A key that also does something else is named with a warning, and you can still choose it: "Heard Volume up. It also changes the volume. Enter uses it." The warning stays on the row, after the key, in case speech was cut: "Enter uses Volume up as the dit. It also changes the volume." Media keys, Print Screen and the Control keys (which stop a screen reader speaking) are warned of the same way.
- Enter and Tab, which lists use, must be pressed a second time to be chosen: "Heard Tab, which lists use too. Press it again to use it, or press another key." The second press counts only after the key was let go; in a terminal that reports no releases, only after a pause of about half a second, so holding Enter never chooses it.
- A key the system or a screen reader keeps for itself (Shift, Alt, the Windows or Command key, Insert, the lock keys, the number pad) is named and refused: "Left Shift cannot be a Morse key. Press another, or Escape." A key with no name here says so.
- Escape always stops listening and is never chosen: "Stopped listening. No key chosen." Leaving the list stops listening too.
- What can be named depends on what reaches textweaver. The graphical app names any key the system passes to its window; a key the system keeps (often the volume and media keys) never arrives, and the row keeps listening until Escape. The terminal reader names the character keys, Space, Enter, Tab, Escape, Backspace, the arrows, Home, End, Page Up, Page Down, Insert, Delete and the function keys; Control, the media keys, Print Screen and Pause arrive only in a terminal that reports keys in full (the kitty keyboard protocol). A MIDI key is named by its note number, as above.

### Check how the key fits your hand

The command **Morse key comfort check**, in Tools, Morse code and the command palette (no shortcut key), measures how you key and suggests settings that fit. It turns keying on for itself if it was off, and puts it back as it was when it ends; what you key while it measures is never typed and never acts as a command. When no Morse key can key here (no MIDI input, no keyboard keys, no mouse keying), it does not open and says "No Morse key is set up. Use Set up a Morse key first." If keying cannot start, it says "Keying did not start. No comfort check." If keying is turned off while it measures, it says "Keying turned off. Comfort check closed." When CW is the speech engine, its messages, the count included, are sounded in Morse too, beside what you key.

1. It asks for ten dits, then ten dahs: "Comfort check. Send one dit, ten times. Pause between. Escape leaves, nothing changed." With a straight key it asks for ten short presses, then ten long ones. The list shows the step, "Presses so far", a row to move on now, and "Enter: leave, nothing changed". The count is said once, at five presses; nothing depends on hearing it. After ten presses and a short pause, the check moves on by itself.
2. The findings stay in the list, each row meaning first: the typical and shortest press in milliseconds ("Dits: 80 milliseconds typical. Shortest 62."), whether each press sent one element ("Dits: one element for each press. Good." or "Dits: 4 of 10 presses sent 2 or more."), the contact bounce seen ("Bounce: up to 8 milliseconds." or "Bounce: none seen."; a contact that closes again within 30 milliseconds counts as bounce), and for a straight key the dit length and its speed ("Dit length: 100 milliseconds. About 12 words per minute.") and the dah as a multiple of the dit. A key that sends press and release together, as many page turners do, says "Dits: instant. The key sends press and release together." and "Works as paddles, not as a straight key."
3. Then each suggestion as a row with the value now, for example "Keying at 18 words per minute. Now 20. Enter sets it." Where two presses or more sent extra elements, it suggests a slower keying speed and, as other cures, a repeat pause or a longer dah, each sized so a press held as long as those were sends one element; presses of the right length beside them do not hide them; where the contact bounced, a contact filter; for a straight key, the speed you keyed. Enter sets that one setting and says it, and the row then reads "Set: keying speed 18 words per minute." "Apply all" names what it sets before you press Enter: one cure for the extra elements (the speed, else the repeat pause, else the dah length, since they cure the same thing), and the contact filter. A suggestion appears only when it differs from what is set now. The list opens with "Results ready. 2 suggestions." or "Results ready. No change suggested." Nothing changes until you press Enter on a suggestion, and with settings per key on, the change is kept for the key in use.
4. Fewer than five presses in a step give, for example, "Dits: not enough to measure.", and presses with no common length at all give "Dits: too uneven to read."; neither gives a suggestion, and bounce is counted only from a step that could be read. Escape leaves at any moment. "Comfort check left. Nothing changed." while it measures; afterward "Comfort check closed.", with "Nothing changed." when nothing was set.

Nothing is saved until you press Enter on a row that saves, and Escape saves nothing. If a save fails part way, every setting setup touched is put back, and textweaver says "Nothing was saved. Settings are as before." Keying returns to how it was when setup opened.

Setup does not open every input blindly. When a known key adapter is connected, it listens to the known adapters only. It does not open an input whose name says Bluetooth, or one that gave no answer earlier, until you press Enter on that input's row: "Enter tries: NAME." It then waits up to 20 seconds. Two inputs with the same name are never tried one at a time: "Two inputs share this name. Not opened: NAME." If nothing is heard for 60 seconds, listening stops: "Nothing heard in 60 seconds. Listening stopped. Enter listens again."

**Choose a Morse key input** opens a list that listens to nothing. Its rows are "Enter: find my key by pressing it" (which goes to the setup above), automatic, no MIDI input, each connected input ("Enter chooses: NAME"), a row for the keyboard keys, and a row for the mouse buttons. The row of the saved choice reads "Chosen: NAME", or "Chosen, not connected: NAME" when that input is not connected now. Each Enter saves that one choice at once and says it, and the list stays open until you press Escape ("Input list closed."). On the keyboard row, Enter steps through Control keys and bracket keys, Control keys, bracket keys, and no keyboard keys; keys of your own, set in Settings, are kept and are replaced by the first choice. On the mouse row, Enter turns mouse keying on or off.

### Turn keying on and off

Press **Alt+Shift+F11** (Option+Shift+F11 on a Mac). The command, CW keying, is also in the Edit menu and the command palette. textweaver stops speaking and says "CW keying on. Key Morse code to type." It adds the keyer ("Keyer: iambic B, 12 words per minute."), says when mouse keying is on, and names each MIDI input as it starts listening ("CW keying: listening to NAME."). When nothing takes keyed text where you are, for example in reading mode, it adds "Nothing here takes keyed text. Turn on edit mode with Ctrl+E. Or open the command palette with F2." Press the key again to say "CW keying off."

With CW as the speech engine, every message textweaver says is sounded as Morse code over your own sidetone, and it can mix with what you key. Choose another engine for keying if that gets in the way.

Keying stays on when you leave edit mode. It ends only when you turn it off, or while "Set up a Morse key" is open. Turning it off never types what was still being keyed: those characters are spoken instead (see [Where keyed text goes](#where-keyed-text-goes)).

### The ways to key

Keying has three kinds of source: a MIDI adapter, keyboard keys, and mouse buttons. Each is a source of the same three contacts, dit, dah and straight key, and the keyer sees a contact as closed while any source holds it. You may use more than one at once. Swap CW paddles swaps dit and dah for every source, and never moves the straight key.

**MIDI is the most responsive way to key.** In testing, a MIDI adapter felt more responsive than an adapter that acts as a keyboard, such as a VBand adapter, the Control keys, or a Bluetooth page turner. A MIDI note arrives from the adapter on a thread of its own. A keyboard key arrives through the system's keyboard handling, and textweaver times it when its window receives the event, not when the key went down. How much delay that adds, with or without a screen reader, has not been measured. If your key has a MIDI mode, use it. If it does not, the comfort check below measures what your key does, and the settings under [Making keying comfortable](#making-keying-comfortable) can make up for much of it.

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

#### Tap keying: keys that send press and release together

Many Bluetooth page turners, and some other small keyboards, send a key's press and its release at the same instant, however long the button is held. Such a key cannot be held like a paddle. Tap keying is for these: each press of the dit key sends one dit, and each press of the dah key sends one dah.

Two settings turn it on, one for each key, in Settings, under Morse code: tap keying: **Dit key action** and **Dah key action** (`keys_dit_action` and `keys_dah_action`), each hold (the default) or tap. They apply to the keyboard's dit and dah keys, whichever keys those are. A straight key cannot tap, and is refused with the reason: "Refused: a straight key cannot tap."

How taps are sent:

- Taps are sent in the order pressed, at the keying speed, with your dah length and weighting. Up to eight wait in a queue. A tap beyond that is dropped and counted, never sent late: "Tap queue full. 1 press dropped."
- Taps are not iambic. Holding both buttons sends nothing more, the dit and dah memory does not apply, and neither does the repeat pause.
- A letter ends after a silence, **CW tap letter pause** (`tap_letter_pause_ms`), 150 to 1500 milliseconds, 400 by default, because taps cannot be timed like a hand on a paddle. A word gap is longer by the same time. Raise the pause if letters break apart; lower it if they run together.
- A tap key keys in any terminal, since it needs no key release (see [What each program can use](#what-each-program-can-use)).

The key setup asks about it. After **Set up a Morse key** hears a keyboard key, it asks "Tap keying. Does this key send press and release together, as many page turners do?" with three rows: "Check it for me", "Yes, use tap keying" and "No". "Check it for me" asks for five presses, one at a time, and answers "Instant. Tap keying is turned on." or "Key reports holds. Hold keying kept." A page turner's keys are often arrow keys or page keys, and the setup says what choosing them costs: "It no longer moves while keying is on. Lists and text stay put." or "It no longer pages while keying is on."

The comfort check offers it too. When it finds a key that sends press and release together, it adds the row "Turn on tap keying for this key"; "Apply all" never sets it. In the other direction, a tap key seen held longer than 150 milliseconds three presses in a row brings, once in a session, "Hold keying may suit this key." on the status line. Nothing changes by itself.

A page turner often starts in a mode that sends the volume keys, which the system keeps for itself. Switch it to its arrow key or page key mode first; how to do that depends on the device.

**What to expect.** In testing with one Bluetooth page turner, tap keying worked, but it was slow to respond and could not key iambically. Tap keying makes such a device usable as a key; it does not make it a good one. A MIDI adapter remains the most responsive way to key.

#### Mouse buttons

The setting **Mouse buttons as a Morse key**, which the command **CW mouse keying** (Edit menu and command palette) turns on and off, makes the mouse a key while keying is on: the left button is dit, the right button is dah and the middle button is a straight key. Swap CW paddles swaps left and right. Turning it on while keying is on says "Mouse keying on. Left button dit, right dah, middle straight key." Turning it off says "Mouse keying off. The mouse works as usual." With keying off, the command says "Mouse keying is set. It starts with CW keying."

In the graphical app, every press of these three buttons anywhere in its window keys and does nothing else: the caret does not move and no menu opens. Other buttons, the wheel, pointer movement, touch and pen go on working. Turn mouse keying off from the keyboard with the command, which works with a dialog open. In the terminal reader, textweaver takes the mouse only while both keying and mouse keying are on. It says "Clicks and the wheel go to keying now. A screen reader's clicks key too, and the wheel does not scroll." The terminal's own selection with the mouse is off meanwhile. If the terminal refuses, textweaver says "Mouse keying fails in this terminal" and why. A button held for more than 10 seconds is let go, with "Mouse key stopped: held 10 seconds."

#### What each program can use

- **The graphical app** uses all three: MIDI inputs, keyboard keys (its key releases are real, and Control keys arrive) and mouse buttons.
- **The terminal reader** uses MIDI inputs and mouse buttons. It uses keyboard keys only where the terminal reports key releases, and it never takes the terminal's word for that: it finds out from the events. The Windows console reports them, and so do terminals with the kitty keyboard protocol (kitty, foot, WezTerm and Alacritty). Keying says what it knows: "Terminal keys not proven yet. Press a Morse key to try them." until a real release arrives, then "Keyboard keys can key in this terminal." If key presses and releases arrive together three times with no real release among them, it concludes the terminal sends none and says "Keys cannot key here: this terminal sends no real key releases. Use mouse buttons or a MIDI key." A terminal that does not report key releases cannot key from held keys at all. A key set to tap needs no release, so it keys in any terminal; keying then says "Only tap keys key here: this terminal sends no key releases. Use mouse buttons or a MIDI key for the others." `tw cw monitor --no-midi` shows what yours reports, and its first lines say what a press of the dit key and the dah key does in your settings.
- **A Control key pressed alone gives the terminal reader no event** in the terminals tried, so the Control keys are not Morse keys there until one arrives. If Control keys are the only ones chosen, keying says "Control keys cannot key in a terminal. Choose the bracket keys in Settings." Use the bracket keys, or keys of your own, in a terminal.

### The keyer and your speed

A paddle has two contacts, dit and dah. textweaver's keyer turns them into elements at the keying speed, with one unit of silence after each element. **CW keyer** chooses how, from six types:

- **Iambic B** (the default): squeezing both paddles sends dits and dahs in turn, starting with the paddle closed first. If both paddles were closed during an element, one more opposite element follows it when you let go: squeeze for A and let go during the dah, and you key di-dah-dit, an R.
- **Iambic A**: the same, but releasing the squeeze ends with the element sounding: the same squeeze keys A.
- **Ultimatic**: of two paddles held, the one pressed last repeats.
- **Single lever**: the paddle closed first owns the lever, and the other is ignored until it is let go.
- **Bug**: the dit paddle is timed and repeats, as on a bug's vibrating arm, and the dah paddle keys the tone by hand, as long as you hold it.
- **Straight key**: no keyer. Either contact keys the tone directly, for a straight key or a bug plugged into a paddle adapter.

A straight key on its own MIDI note, the CTR2 MIDI's extended paddle mode, a keyboard key you chose as a straight key, and the middle mouse button always key by hand, whatever the keyer. When keying turns on, textweaver says the keyer and the speed: "Keyer: iambic B, 12 words per minute."

The options of the keyer, all settings:

- **CW keying speed** (5 to 60 words per minute) is the speed of the keyer. A new user keys at 12 words per minute, apart from the character speed, so you can key at one speed and listen to documents at another. Its first step, "same as character speed", keys at the speed you listen at. The commands **CW keying slower** and **CW keying faster**, in Tools, Morse code and the command palette (no shortcut keys), change it by one word per minute and say it: "Keying speed 13." At the ends they say "Keying speed 5, the slowest." and "Keying speed 60, the fastest."
- **CW dit and dah memory** (`both` by default): a paddle tapped while an element sounds, or in the silence after it, is sent next even if you have let it go. The choices are both paddles, the dit only, the dah only, or off. With it off, only a paddle still held when the element ends is sent. A bug uses the dit memory only. Iambic B's extra element does not depend on it.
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
- **A practice answer takes text only.** In the "Type what you heard", "Key what is shown" and "Key what you heard" prompts every code types its text, the Enter, Escape and palette codes do nothing, and BT types the equals sign: "Enter and Escape codes are off here. Rest the key, or press Enter."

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

### Making keying comfortable

Start with the [comfort check](#check-how-the-key-fits-your-hand), which measures your hand and offers settings that fit. These are the settings it can change, and you can set any of them yourself. All are in Settings, under Morse code: keys, and all apply at once while keying.

- **CW keying speed**: a new user keys at 12 words per minute. Change it in Settings, or with the commands CW keying slower and CW keying faster, one word per minute at a time. A slower speed gives the hand more time to let go.
- **CW keying dah length**: how long a dah is, in dits, from 2.5 to 4; 3 is standard. A longer dah is easier to tell from a dit at low speed. It acts in the iambic, ultimatic and single lever keyers, not on a bug's dahs or a straight key.
- **CW keying repeat pause**: an extra wait, 0 to 300 milliseconds, before a held paddle repeats, once for each hold. It gives time to let go after one dit or dah. The pause is heard, inside letters too, and the decoder does not count it. Letting go during the pause sends nothing, and pressing the other paddle ends it at once. It never applies to the other element of a squeeze, to an element remembered from a tap, or on a bug or a straight key. It is a learning aid, not standard keying. 0 is standard keying.
- **CW dit and dah memory**: which paddle, tapped during the other's sound, is remembered and sent next: both, dit only, dah only, or neither.
- **CW keying contact filter**: ignores a contact's chatter for 0 to 30 milliseconds after it changes. For keys and switches that send stray dits. It adds no delay to a press, and in effect is never more than half a dit at the keying speed.
- **CW keying letter gap** and **CW keying decoder patience**: how long a silence ends a letter (1.5 to 6 units, 2 by default, the value the decoder always used), and whether the decoder is loose (forgives uneven dits and dahs), steady (follows a change of speed sooner) or normal, which is the decoder as it was. The word gap is kept at least one unit above the letter gap. When that lifts it above the word gap you set, the row says "Word gap in effect: 6."
- **CW sidetone level** and **CW sidetone edge**: the sidetone's own loudness, apart from the tone of Morse being read (its first step, "same as CW tone level", keeps them together), and how softly each tone rises and falls (2 to 15 milliseconds). The edge in effect is never more than half a dit at the keying speed; when it is cut, the row says "In effect: 10 milliseconds." A change is heard at the next tone.
- **CW paddle speed follows my straight key**: for a station with a straight key and a paddle. After 8 of the straight key's tones, with no paddle down and no element sounding, the paddles' speed moves to the speed measured from your hand, when it differs by 2 words per minute or more, at most once in 5 seconds. The speed is said at the next paddle press ("Keying speed 14, from your hand."). It is saved as the keying speed when keying turns off, but only when the keying speed is a number of its own; with "same as character speed", the hand starts from the character speed again each time. A speed you choose yourself wins at once.
- **CW settings remembered per key**: each Morse key (a MIDI adapter, the keyboard keys, or the mouse) keeps its own keyer settings, which come back when you change to it. They are the keyer, keying speed, paddle swap, memories, weighting, dah length, contact filter and repeat pause. Delete on CW settings saved per key asks "Forget the settings saved per key? y or n" first.

#### If the keyer runs away from you

A keyer that sends extra dits or dahs after you have let go is usually keyed too fast, with a paddle that was held a moment too long. Lower the keying speed first. Then try a repeat pause, which waits before a held paddle repeats, or a longer dah. Iambic A sends no extra element when a squeeze is let go, so it is calmer to learn on than iambic B, and turning the dit and dah memory off sends only a paddle still held. If a key sends stray dits as it closes, use the contact filter. If it sends press and release together, as many page turners do, it works as paddles and not as a straight key. A keyboard adapter felt less responsive than a MIDI one in testing; if your adapter has a MIDI mode, use it.

### Settings for keying

Settings are in Settings, under Morse code, Morse code: keys, Morse code: tap keying, and Morse code: typing. They are shown while Morse code features are on. A row there, "Keying now", shows what keys at this moment in words: off, no key, the keyboard keys, the mouse, and the MIDI inputs listening. It is shown and never set.

The keyer and the decoder, which sync between computers:

- **CW keyer** (`keyer`): iambic B (the default), iambic A, ultimatic, single lever, bug, or straight key.
- **CW keying speed** (`keying_wpm`), 5 to 60, 12 by default, or `same` for the character speed.
- **CW dit and dah memory** (`keyer_memory`): both (the default), dit, dah or off; **CW keyer weighting** (`keyer_weight`), 25 to 75 percent, 50.
- **CW keying dah length** (`keyer_dah`), 2.5 to 4 dits, 3; **CW keying repeat pause** (`repeat_pause_ms`), 0 to 300 milliseconds, 0; **CW keying contact filter** (`contact_filter_ms`), 0 to 30 milliseconds, 0, which stays on this computer.
- **CW keying letter gap** (`letter_gap`), 1.5 to 6 units, 2; **CW keying decoder patience** (`decoder_patience`): normal, steady or loose.
- **CW sidetone level** (`sidetone_level`), 0 to 100 percent, or `same` as CW tone level (the default); **CW sidetone edge** (`sidetone_edge_ms`), 2 to 15 milliseconds, 5.
- **CW paddle speed follows my straight key** (`keying_speed_from_hand`), off; **CW settings remembered per key** (`profile_per_input`), off, which stays on this computer.
- **CW automatic spaces** (`auto_space`), on; **CW keying word gap** (`word_gap`), 4 to 20 units, 5.
- **Swap CW paddles** (`swap_paddles`), off.
- **CW sidetone** (`sidetone`), on; **CW sidetone pitch** (`sidetone_hz`): 200 to 1500 hertz, 600 by default; typed in hertz, or moved 10 hertz at a time.

Which keys and inputs, which stay on this computer:

- **CW MIDI input** (`midi_input`): automatic (the default), off, or an input. `midi_input_name` keeps the chosen input's name, to find it again when its identity changes.
- **CW dit MIDI note** (`dit_note`, 20), **CW dah MIDI note** (`dah_note`, 21), and **CW straight key MIDI note** (`straight_note`, 30), each 0 to 127.
- **CW MIDI channel** (`midi_channel`): 0 for any channel (the default), or 1 to 16.
- **Keyboard keys for Morse keying** (`keys_preset`): control_and_brackets (the default), control, brackets, custom or off. **Own dit key** (`keys_dit`), **Own dah key** (`keys_dah`) and **Own straight key** (`keys_straight`) apply with custom.
- **Dit key action** (`keys_dit_action`) and **Dah key action** (`keys_dah_action`): hold (the default) or tap; **CW tap letter pause** (`tap_letter_pause_ms`), 150 to 1500 milliseconds, 400. See [Tap keying](#tap-keying-keys-that-send-press-and-release-together).
- **Mouse buttons as a Morse key** (`mouse_keying`), off.
- **CW sidetone low delay** (`sidetone_low_delay`), on.

Where keyed text goes and the codes, which sync between computers: **Where CW keying types** (`typing_in`: everywhere, the default, or document), **CW codes for editing** (`extended_codes`, on), the six codes (`code_shift`, `code_backspace`, `code_enter`, `code_space`, `code_escape`, `code_palette`), and **CW Shift figures** and **CW Shift signs** (`code_shift_figures`, `code_shift_signs`).

A new speed, keyer, note, channel, swap, key choice, mouse choice, MIDI input, sidetone pitch or code applies at once while keying. Turning the sidetone on or off, and its low delay, apply the next time keying turns on. See [Settings](settings.md#morse-code).

## Learning Morse code

textweaver can teach Morse code as well as read it. The teaching tools are a set of practice drills, a way to choose your place in the Koch course, a list that shows how you are doing, and the Morse code tree. They are kept apart from reading: a reader who never learns Morse code never sees them. This part says how to turn them on, what teachers and learners generally agree on and what they dispute, and then describes each tool.

### Turn the learning tools on

One switch, **Morse learning tools**, turns the whole set on or off. It is off for a new user, because most readers of textweaver never learn Morse code. Someone who has practiced before keeps the tools: while you have never set the switch yourself, a practice record with progress in it, or one that cannot be read, turns the tools on each time textweaver starts.

There are three ways to turn the tools on, and the same three turn them off:

- **The menu.** Open Tools, then Morse code, and choose Morse learning tools. The menu item says whether it is checked or not checked.
- **The command palette.** Press F2 and type "Morse learning tools". While the tools are off, searching the palette for the name of any hidden tool, such as "Koch", "practice" or "tree", offers the switch in its place, and Enter on that row turns the tools on. The switch has no shortcut key.
- **The setting.** In Settings, under Morse code: learning, the first row is Morse learning tools. In `settings.toml` it is `learning` in `[speech.cw]`.

Turning the tools on says "Morse learning tools on. They are in Tools, Morse code." Turning them off says "Morse learning tools off."

What the switch does:

- **While it is on,** Tools, Morse code lists, after Set up a Morse key, Choose a Morse key input, Morse key comfort check, CW keying slower, CW keying faster and the switch itself, the five drills, Practice mode, Choose the Koch lesson, Practice progress and Morse code tree. The same commands are in the command palette, and the settings section Morse code: learning shows all its rows.
- **While it is off,** the drills, Practice mode, Choose the Koch lesson, Practice progress and Morse code tree are in no menu and no palette list, and the settings section Morse code: learning shows only the switch. Tools, Morse code then holds six items: Set up a Morse key, Choose a Morse key input, Morse key comfort check, CW keying slower, CW keying faster, and the switch, which is not checked. A search of all settings still finds a hidden row and says "Applies when learning tools are on."
- **A hidden tool is refused, never silent.** A shortcut key you bound to one, a recent command, JSON-RPC, or the command's exact id typed in the palette says "Morse learning tools are off. Turn them on in Tools, Morse code." and does nothing else. F1 on a hidden command adds "Off: Morse learning tools are off." The keyboard shortcuts list still shows every command, as a reference.
- **Turning the tools off** while a practice round runs, the progress list is open, or the Morse code tree is open stops the round or closes the list or the tree, as Escape would. This holds however the switch changed: by the command, the settings screen, JSON-RPC, a settings import, or sync.

What the switch does not touch:

- **Reading in Morse code,** the CW speech engine and its settings, audio export, and `tw cw monitor` and `tw cw ports`.
- **Keying.** CW keying and CW mouse keying stay in the Edit menu, and Set up a Morse key, Choose a Morse key input and Morse key comfort check are always in Tools, Morse code.
- **The keying settings,** in Morse code, Morse code: keys and Morse code: typing.

Only your own choice is saved and synced. The switch and a marker that says you set it yourself sync between computers. The practice record does not, and an "on" that comes only from the record is decided again at each start and is never written to the settings file or sent to another computer. A user who only ever opened the Morse code tree has no practice record, so after an upgrade the tree is hidden for them until they turn the tools on.

### How Morse code is learned

The practice tools follow what teachers of Morse code do. Teachers agree on some points and differ on others, and the evidence is of different kinds. textweaver's guide states each point with its standing, so that common practice is not mistaken for proof. The standings are these: an agreement among teaching groups; one group's practice; or disputed. No point below rests on a controlled study of learners, and none of the numbers is a rule.

- **Learn by sound, not by chart.** Agreement among teaching groups. Ludwig Koch, a psychologist whose 1936 report is the origin of the method, held, as later summaries of it report, that the code is learned as a sound shape, and the groups that teach today, among them CW Academy and the Long Island CW Club, teach it as a new language heard, not as dots and dashes counted. Counting elements, memory charts and word mnemonics all need a second mental step, which does not keep up at real speeds. That is the common view and the reason for the practice drills; no controlled study compares the methods. textweaver's tree is a map for orientation, not a way to learn (see [The tree is a map](#the-tree-is-a-map)).
- **Characters fast, gaps wide.** Agreement among teaching groups. Each character is sent at a fast speed, about 20 words per minute or more, and the gaps between characters and words are stretched to reach a slower overall speed. This is the Farnsworth spacing described under [Speed and timing](#speed-and-timing). It keeps each character sounding as it will on the air, so there is no time to count its elements. Koch's own best starting speed is reported as about 12 words per minute, above a plateau that learners and teachers report near 10; no controlled study of the plateau was found. Stretching only the gaps between words is a different choice, which one practice site describes for later learning; textweaver does not offer it for practice yet (see [The roadmap](roadmap.md)).
- **One character at a time.** Agreement among teaching groups, on the principle: begin with two characters at full speed and add one at a time. The order of the characters is not agreed. Learn CW Online, the G4FON trainer, CW Academy and the Long Island CW Club each use their own, so textweaver lets you choose (see [The character orders](#the-character-orders)). Claims such as "a class reached 12 words per minute in 14 hours" are repeated everywhere and rest on a hand-picked class, so they are anecdote and not a promise.
- **Short sessions.** Agreement among teaching groups. CW Academy asks for blocks of about 15 minutes, and Koch's own lessons were about half an hour, spaced apart, with diminishing returns by 45 minutes. textweaver's reminder is set to 15 minutes by default (see [The session reminder](#the-session-reminder)). Studies of spaced practice in Morse code exist, and summaries of them disagree about the size of the effect.
- **The 90 percent mark.** One group's practice, widely copied, and not proof. Learn CW Online and the ARRL's description of the Koch method add the next character at about 90 percent. The figure was not found in Koch's own report as far as it could be read. Other groups use other marks: CW Academy raises its practice speed at about 75 percent, and one adaptive trainer adds a character when four of the last five attempts on each character were right. textweaver's pass mark defaults to 90 and is a setting from 50 to 100 percent.
- **When to start sending.** Disputed. CW Academy has students send from the first session, with a paddle and a keyer. Other guides say to start only once the characters sound right. textweaver offers sending, and echo, whenever you choose them, and does not say which is right.
- **Hearing the answer after a pause.** One group's practice, in several tools: a character is sounded, there is a pause, and the answer is spoken. It fits practice with the eyes closed or the hands away from the keyboard, and it is the model for listening practice. Echo, where the program sounds a word and you key it back, is one device's practice, the Morserino-32's.

### Practice and training

Practice has four modes. In copying practice textweaver sends a group of characters, you type or key what you heard, and it tells you in words how you did. In sending practice it shows a group, you key it on your Morse key, and it tells you in words how you did. In listening practice it sends a group, waits, and says the answer; you type nothing and nothing is scored. In echo practice it sends a group without showing it, and you key it back. Copying, sending and echo are rounds of groups, scored the same way. All four modes can be played with any of five drills. The Koch method and the drills decide which characters a group holds; the mode decides which way you answer.

In copying practice nothing is shown before you answer: there are no dots and dashes on screen, and neither the status line nor RSVP shows a practice group while it is sent. In sending practice the group is shown, as characters in words, and nothing is sent in Morse code. In listening and echo practice the group is sent and never shown; in listening it is said after the pause, and in echo it is never said.

The commands are in Tools, Morse code, and in the command palette (F2), once the learning tools are on. Their names are as the menu shows them:

- **Koch practice** (`cw_practice_koch`): groups of the characters of your Koch lesson.
- **Random character practice** (`cw_practice_characters`): groups drawn from every character of the character order in use.
- **Random word practice** (`cw_practice_words`): common English words and the abbreviations of a contact, such as CQ, DE, RST, 73 and QTH.
- **Call sign practice** (`cw_practice_callsigns`): one call sign to a group.
- **Practice from this document** (`cw_practice_document`): the words of your own text, from the selection or the whole open document.
- **Practice mode** (`cw_practice_mode`): steps through copy, send, listen and echo, in that order and back to copy, and says the one now chosen: "Practice by copying: type what you hear.", "Practice by sending: key what is shown.", "Practice by listening: hear it, then hear the answer." or "Practice by echo: hear it, then key it back." It takes effect from the next round; a round keeps the mode it began in. The mode is the setting CW practice mode, so it is kept.
- **Choose the Koch lesson** (`cw_practice_lesson`): sets the lesson for the order in use; see [Choose the Koch lesson](#choose-the-koch-lesson).
- **Practice progress** (`cw_practice_progress`): a list of facts about how you are doing, one to a row; see [Progress](#progress).
- **Morse code tree** (`cw_tree`): opens the code tree. It is last in the menu, under a separator of its own, and has its own section, [The Morse code tree](#the-morse-code-tree).

Starting a drill while a round is under way ends that round without a word and begins the new one.

### A copying round

A round is ten groups of five characters by default. Each group opens a prompt, "Type what you heard", labeled "Group 1 of 10.", and the group is sent. Type what you heard and press Enter. Case and spacing do not matter, and you may type while the group is still being sent, as you would copy on the air. If keying is on, you may key your answer instead; see [Practice and keying](#practice-and-keying).

textweaver then says the score, count first, and the next group's number: "5 of 5, all correct. Group 2 of 10." When something was missed, it says what, and then what was sent: "4 of 5. Missed: K as R. Sent: K M R K M." A miss is a character copied as another ("K as R"), one not copied ("M not copied"), or one typed that was not sent ("E extra"). See [How a group is scored](#how-a-group-is-scored).

- **Enter with nothing typed** sends the group again: "Again, group 2 of 10."
- **Escape** stops the round: "Practice stopped."

After the last group, textweaver says the round's score: "Round: 46 of 50, 92 percent." In a Koch round it adds what the score did to your lesson, as [The Koch method](#the-koch-method) says.

### A sending round

Step to sending with Practice mode, or set CW practice mode to sending in Settings, then start any drill. The same five drills work. A sending round begins with a line such as "Sending. CW keying on for this round. Koch lesson 1 of 40, 2 characters, newest M. Send: K M K K M. Group 1 of 10." The first sending round of a session also says how you key, the keyer and its speed, before the group.

- **The group is shown, not sent.** The prompt is "Key what is shown", and its label is the group, one character at a time and in words where a mark has a name: "Send: K M R K M. Group 1 of 10." A call sign is shown the same way, character by character. Words are shown as words, in capitals.
- **Key the group on your Morse key.** What you key is typed into the answer as it is decoded, the same way as in any prompt, and the prompt takes keyed text only: every code types its own text, and the codes for editing, Enter, Escape and the command palette, do nothing there. If you key one, textweaver says "Enter and Escape codes are off here. Rest the key, or press Enter." BT types the equals sign.
- **The answer ends when the key rests.** Once something is keyed and the key has been quiet for the sending pause, the answer is judged. The sending pause is the setting CW practice sending pause: 3 seconds by default, from 1 to 10. It counts from the last tone, and also from the last change to the answer, and the answer is not judged while keyed text still waits to be typed. An answer never ends on a keyed Enter. Pressing Enter on the keyboard ends it at once, and Escape on the keyboard stops the round. While a yes-or-no question is open over the prompt, the turn waits and the rest is not counted.
- **Enter with nothing keyed** says the group again: "Again. Send: K M R K M. Group 1 of 10."
- **A silent key is told once.** With nothing keyed for 30 seconds, textweaver says "Nothing keyed yet. Key the group, or press Escape to stop." After 5 minutes of nothing keyed or changed it ends the round: "Practice stopped: nothing keyed for 5 minutes."
- **If keying goes off during the round,** for example with its own key, what was keyed so far is judged, then the round stops, and textweaver says last: "Practice stopped: CW keying went off."
- **Nothing keyed is dropped.** What reached the answer is judged. What could not reach it is spoken as the word keyed and "not typed", as everywhere else in keying; see [Where keyed text goes](#where-keyed-text-goes).

After each answer textweaver says the score as in copying, with one difference in the words. A character keyed as another is "K keyed as R", one you did not key is "M not keyed", and what you keyed is read back as "You keyed", where copying reads back what was sent: "4 of 5. Missed: K keyed as R. You keyed: R M R K M." A perfect group says "5 of 5, all correct." and goes on to "Send: ... Group 2 of 10." After the last group comes "Round: 46 of 50, 92 percent."

### A listening round

Step to listening with Practice mode, or set CW practice mode to listening, then start any drill. Listening is for practice with your hands away from the keyboard. You type nothing, nothing is scored, and the record of what you miss and your Koch lesson never change. It needs a speaking voice: with CW as the speech engine, listening is refused with "Listening needs a speaking voice. CW is the speech engine." and no round starts.

What you hear, in order:

1. **The start:** "Listening. Each group, a pause, then the answer." Then, for the Koch and random character drills, a sentence naming the order when it is not Learn CW Online's, and the round's opening, such as "Koch lesson 1 of 40, 2 characters, newest M."
2. **The group number:** "Group 1 of 10."
3. **The group,** sent in Morse code.
4. **A pause,** which starts when the group has finished sounding. It is the setting CW practice listening pause, from 200 to 5000 milliseconds, 1300 by default.
5. **The answer,** spoken by character names with a space between: "Answer: K M R U." Words are spoken as words. A call sign is spoken character by character.
6. **The next group,** which opens with its number at once, after the answer. After the last answer the round says "Listening round done: 10 groups."

The keys:

- **Enter or Space** sounds the group again and starts the pause again: "Again. Listening, group 1 of 10."
- **Escape** stops the round: "Practice stopped."
- **Any other key,** or text pasted, types nothing and says "Listening. Enter repeats. Escape stops."
- **Keyed with a Morse key,** the Enter code sounds the group again, as Enter does, and the Escape code stops the round. A keyed letter types nothing and is said as not typed, for example "R not typed." A keyed Space does not sound the group again. The prompt takes no text, keyed or typed.

The status line shows the answer only when it is spoken, never before. A terminal screen reader that reads the status line for you should know that the line holds 40 characters: a long answer is cut at a character boundary on the status line and ends with "and more", while textweaver's own speech, and the announcements a screen reader receives from textweaver, say the answer whole. If you follow the answer on a Braille display from the status line, a group of many characters or a long word may be cut there; the spoken answer is not.

### An echo round

Step to echo with Practice mode, or set CW practice mode to echo, then start any drill. In echo practice the program sends a group, never shows it and never says it, and you key it back on your Morse key. It is judged as sending is, and kept in the record as sending. It never moves your Koch lesson, as sending never does. It needs a speaking voice for its score: with CW as the speech engine, echo is refused with "Echo practice needs a speaking voice. CW is the speech engine." and no round starts.

What you hear, in order:

1. **The start:** "Echo practice: CW keying on for this round." When keying was already on, "Echo practice." The first echo or sending round of a session then says how you key, the keyer and its speed. Then comes the same order sentence and opening as other rounds.
2. **The prompt:** "Key what you heard. Group 1 of 10." The label never holds the group.
3. **The group,** sent in Morse code. Keying is taken only once the group has finished sounding; anything keyed while it sounds is ignored.
4. **Your answer,** keyed. As in sending, it is judged when the key has rested for the sending pause (CW practice sending pause, 3 seconds by default), or at once when you press Enter on the keyboard. Escape on the keyboard stops the round.
5. **The score,** as sending says it: "4 of 5. Missed: K keyed as R. You keyed: R M R K M." Then the next group's prompt, and after the last "Round: 46 of 50, 92 percent."

The keys:

- **Enter with nothing keyed,** on the keyboard, sounds the group again in Morse code, and never speaks its characters: "Again. Key it. Group 1 of 10."
- **Escape** stops the round: "Practice stopped."
- **A silent key** is told once after 30 seconds, "Nothing keyed yet. Key the group, or press Escape to stop.", and after 5 minutes of nothing the round ends, as in sending. If keying goes off during the round, what was keyed is judged and the round stops.

The round turns keying on for itself and gives it back when it ends, as a sending round does; see [Practice and keying](#practice-and-keying). Its codes for editing do nothing in the answer, as in sending.

### How a group is scored

The score is the count of characters right, then what was missed, in words. Your answer is lined up with the group by the fewest changes, so one missed character does not count every later one wrong. Each character the group holds that you did not match is a miss, and a character in your answer that the group does not hold is an extra. Every miss and every extra takes one point off the group's count, and the count never goes below zero. Case and spacing are not scored.

- **A character copied or keyed as another:** "K as R" when copying, "K keyed as R" when sending.
- **A character left out:** "M not copied" or "M not keyed".
- **A character that was not in the group:** "E extra", in both. An extra costs a point.
- **Names in words.** Punctuation is named in words: "period", "comma", "equals" (the BT sign), "slash" and "question mark", and likewise colon, apostrophe, hyphen, open bracket, close bracket, quote, plus, "at sign", ampersand, "exclamation mark", semicolon, underscore and "dollar sign".
- **Shared codes are never marked wrong.** A prosign keyed in an answer counts as the sign that shares its code: AR as the plus sign, AS as the ampersand, BT as the equals sign, and KN as the left parenthesis. Keying BT when the group holds the equals sign is right. Any other prosign, such as SK or SOS, counts as one extra character, said as "prosign extra". For the shared codes themselves, see [Codes that two characters share](#codes-that-two-characters-share).
- **Sending and echo never change your Koch lesson.** A well-keyed character is not shown to be known by ear, so only a copying round can add a character. Listening is not scored at all.

### The drills

Each drill is a way to fill a group. They work in all four modes.

- **Koch practice** draws from the characters of your Koch lesson; see [The Koch method](#the-koch-method).
- **Random character practice** draws from every character of the character order in use. With Learn CW Online's order, the default, that is every character the Koch course teaches: the letters, the figures, and the period, comma, equals sign, slash and question mark, 41 in all.
- **Random word practice** draws words from a built-in list of common English words and the abbreviations of a contact, until the group holds at least as many letters as the group size.
- **Call sign practice** makes up one call sign for each group: a national prefix, one figure, then one, two or three letters. The prefixes are those of countries, never a list of people. A made-up call sign may match one that someone holds; nothing is looked up. The group size setting does not apply: a call sign is the group.
- **Document practice** draws words from your own text, from the selection when something is selected and from the whole open document otherwise. In edit mode it reads the text as it stands, unsaved changes included. A word counts when it is 2 to 12 characters of plain letters A to Z and figures; "don't", "well-known", "café" and web addresses are left out whole, and punctuation at the ends of a word is dropped. Each word counts once, in the order met, and up to 20,000 words are kept. At least 10 are needed. The round says what it practices: "Document words, 10 groups." or "Selected words, 10 groups." With no document open it says "No document is open. Open one, then start this practice again." With too few words it says "Too few words to practice: 4, and 10 are needed. Only words of plain letters and figures count." and nothing starts.

Koch and random character groups favor the characters you missed lately, as the next paragraph says. The word, call sign and document drills draw evenly.

**Group size.** The group size is from 1 to 10 characters, 5 by default. A group of 1 drills single characters one at a time, which is how instant character recognition is practiced: Koch and random character groups draw one character, and word groups draw one word. Call sign groups are unchanged, since a call sign is the group. The favoring of misses is unchanged at a size of 1.

CW practice favors misses (on by default) makes a character you missed lately come up more often, up to four times as often as one you never miss. Copying and sending are counted apart (echo counts as sending), so a character you copy well but key badly comes up more in sending and echo rounds. A character with fewer than five outcomes on record is weighed as if it had five, so one miss the first time you meet a character does not weigh like a habit. With the setting off, or with nothing missed on record, groups are drawn evenly.

### The Koch method

The Koch method sends characters at full character speed from the start, so you learn each one by its sound rather than by counting dots and dashes, and adds one character at a time. Lesson 1 is the first two characters of the order in use: K and M in the default order. When a Koch copying round scores at the pass mark, 90 percent by default, or better, the next character is added and said: "Lesson 2: added U." Below that, textweaver says what is needed: "90 percent adds the next character." The last lesson holds every character of the order, and a round passed there says "Every character learned." Only copying rounds move the lesson by themselves; [Choose the Koch lesson](#choose-the-koch-lesson) moves it by hand.

The newest character of a lesson comes up about one time in three, so it is heard often while it is new.

Practice uses the CW settings. The usual Koch setup is the default: characters at 20 words per minute, with Farnsworth spacing for an effective 10. As you improve, raise the effective speed toward the character speed.

### The character orders

Teaching groups agree that characters are added one at a time, and disagree on the order. textweaver gives three, and the setting **CW practice character order** chooses one:

- **Learn CW Online** (`lcwo`, the default): the order that site teaches, taken from its source code. Lesson 1 is K and M, and lesson 40, the last, holds all 41 characters:

  K M U R E S N A P T L W I . J Z = F O Y , V G 5 / Q 9 2 H 3 8 B ? 4 7 C 1 D 6 0 X

- **CW Academy** (`cwa`): the order of CW Academy's beginner course, as shipped with textweaver. It has 40 characters, the letters, figures and four signs, so 39 lessons, and lesson 1 is A and E:

  A E N T S I O 1 4 D H L R 2 5 C U M W 3 6 ? F Y , G P Q 7 9 / B V J K 0 8 X Z .

  CW Academy's own curriculum teaches the prosigns AR, BT, BK and SK among these characters. This shipped order leaves the prosigns out. To practice them, write an order of your own and put them in; see below.

- **Your own** (`custom`): the characters you write in the setting **CW practice own order**.

Every part of practice follows the order in use: the Koch drill, the random character drill, the favoring of misses, the newest character of a lesson, and the tree's lesson view. The record of misses is kept by character, not by order. The Koch lesson is kept for each order: moving to another order and back finds your place where you left it. When a Koch or random character round starts with an order other than Learn CW Online's, it says which: "Order: CW Academy." or "Order: your own." Practice progress says the same on a row of its own.

#### An order of your own

Write the characters in the order you want to learn them, in the setting CW practice own order (Settings, Morse code: learning), and set the character order to your own. For example, `KMRSUAPT` begins with K and M.

- **Lower case** is read as upper case. White space is skipped and separates nothing.
- **Any character that Morse code has** is accepted: letters, figures, the punctuation of the code, and the accented letters.
- **Four prosigns** may be written in angle brackets, in either case: `<AR>`, `<AS>`, `<BT>` and `<KN>`. Each counts as the one character that shares its code, as a keyed answer is read: AR is the plus sign, AS the ampersand, BT the equals sign and KN the left parenthesis. So `<BT>` and `=` are the same entry.
- **Anything else is left out and said when a round starts.** A repeat, or a character Morse code does not have, is counted: "Own order: 2 characters left out." Any other prosign, such as `<SK>` or `<BK>`, is named instead: "Own order: <SK> left out. It cannot be judged yet." With several: "Own order: <SK>, <BK> left out. They cannot be judged yet." They cannot be judged because a practice answer folds every other prosign to one stand-in, so an answer cannot tell them apart. SK, BK and the others are on the [roadmap](roadmap.md).
- **Fewer than two usable characters,** an empty order included, falls back to Learn CW Online's order and says so: "Own order too short. Learn CW Online's order is used."
- **Changing the order** keeps your lesson number, capped to the new length. The next Koch round says the lesson and its newest character, as every round does.

### Choose the Koch lesson

The command **Choose the Koch lesson** (`cw_practice_lesson`, in Tools, Morse code, and in the command palette) sets the lesson of the order in use by number, for a learner who knows the first characters already or wants to go back. It opens a prompt, "Koch lesson, 1 to 40:", where 40 is the last lesson of the order in use (39 for CW Academy's), with the current lesson as the starting text. Type a number and press Enter. textweaver sets it and says, for example, "Koch lesson 11 of 40: 12 characters, newest W." Escape changes nothing. A number outside the range says "Not a lesson: type a number from 1 to 40." and asks again. During a round the command says "Stop practice first, with Escape." The automatic step at the pass mark stays; this is the manual way beside it.

### The session reminder

The setting **CW practice session reminder** (`practice_session_minutes`) is a number of minutes from 0 to 60, in steps of 5, 15 by default. 0 turns the reminder off.

textweaver adds up the time of practice rounds while the program runs. A round counts when it judged or answered at least one group, in any mode, whether it finished or was stopped; a round cut off by quitting the program adds nothing. When the sum reaches the setting, textweaver says once, after the score of the group just judged, or in listening after its answer is spoken, "15 minutes of practice. A good place to stop." and starts counting again. It never stops a round, and it is never said in the middle of a group.

### Practice and keying

Sending and echo practice need keying, and take care of it for you.

- **A sending or echo round turns keying on** when it is off, and says "CW keying on for this round." (an echo round says "Echo practice: CW keying on for this round."). It then says how you key, the first time in a session, so you know which keys and which speed to use.
- **When the round ends, keying goes back** to how it was: if practice turned it on, practice turns it off and says "CW keying off." as the last thing. Keying that was already on stays on. A sending round started over another sending round keeps the keying the first one turned on.
- **If keying will not turn on,** no round starts: "Could not start sending practice: CW keying did not turn on. Start again when the key is ready." Fix the key with [Set up a Morse key](#set-up-a-morse-key), then start again.
- **A copying round does not need keying.** You may type your answer, or key it if keying is already on. Turn keying on before you start a copying round. The command that turns keying on leaves the practice prompt, and practice then ends the round: "Practice stopped: its prompt closed."
- **Anything that takes the prompt ends the round the same way:** another prompt, the command palette, or a list shown over it. Practice says "Practice stopped: its prompt closed." and gives back keying it turned on.

The setting Where CW keying types does not stop practice answers: with it set to the document, keyed text still types in a practice answer.

### Practice settings

All of these are in Settings, under Morse code: learning, and apply while the learning tools are on.

- **CW practice mode** (`practice_mode`, copying by default; sending, listening or echo): which way a new round is answered. The Practice mode command steps through them.
- **CW practice pass mark** (`practice_threshold`, default 90, 50 to 100 percent): the round score that adds the next Koch character.
- **CW practice group size** (`practice_group`, default 5, 1 to 10 characters).
- **CW practice round length** (`practice_groups`, default 10, 1 to 50 groups).
- **CW practice start delay** (`practice_delay_ms`, default 1000, 0 to 5000 milliseconds): the quiet before each group that is sounded, in copying, listening and echo, described below. Sending groups are not sent, so it does not apply.
- **CW practice favors misses** (`practice_weighting`, on by default): characters you missed lately come up more often in Koch and random character groups.
- **CW practice sending pause** (`practice_send_pause_ms`, default 3000, 1000 to 10000 milliseconds): how long the key must be quiet before a sent or echoed group is judged. Enter on the keyboard judges it at once.
- **CW practice listening pause** (`practice_listen_pause_ms`, default 1300, 200 to 5000 milliseconds, in steps of 100): in listening practice, the pause between a group sounded and its spoken answer.
- **CW practice character order** (`practice_order`, Learn CW Online by default; CW Academy or your own) and **CW practice own order** (`practice_order_custom`, empty by default): see [The character orders](#the-character-orders).
- **CW practice session reminder** (`practice_session_minutes`, default 15, 0 to 60 minutes in steps of 5, 0 off): see [The session reminder](#the-session-reminder).

The settings of the code tree are in the same section of Settings, and are described under [The Morse code tree](#the-morse-code-tree).

### Which engine sends the groups

This section is about copying, listening and echo rounds; a sending round sends nothing. Listening and echo need a speaking voice and are refused while CW is the speech engine, so the rest of this section, about CW as the speech engine, is about copying. With CW as your speech engine and textweaver speaking its own messages, everything is in Morse code: the prompt's message is sent, and the group follows it. With a screen reader speaking the messages, the group waits for the message as described next.

With another engine, which is the usual way to practice, textweaver's messages are spoken and the groups go to a CW engine started for practice alone. So that speech and Morse code do not overlap, each group waits for the message before it to be spoken, at your speech rate, and then for the start delay. With a screen reader speaking instead, the wait follows textweaver's speech rate setting, not the screen reader's; if a group starts before your screen reader finishes, raise the start delay.

### Progress

The command **Practice progress** opens a list, not one long sentence. Each row is one fact and begins with the word that says what it is, so you can arrow through the rows by ear, and each fits one line of a 40-cell Braille display. The list opens with row 1 spoken, and Escape closes it. Rows with nothing to say are left out. In order:

1. **Lesson:** "Lesson: 11 of 40." The lesson of the order in use, and the number of lessons in it.
2. **Newest:** "Newest: W." The character the lesson added, named in words where a mark has a name, such as "question mark".
3. **Order:** "Order: CW Academy." or "Order: your own." Left out for Learn CW Online's order.
4. **Mode:** "Mode: copying.", "Mode: sending.", "Mode: listening." or "Mode: echo."
5. **Copying:** "Copying: 92, 88, 94 percent." The latest three copying rounds, newest last.
6. **Sending:** "Sending: 80, 85 percent." The latest three sending rounds, newest last. Echo rounds are counted here, since echo is kept as sending.
7. **Missed copying:** "Missed copying: R, K, U." Up to three characters, the ones you miss most when copying.
8. **Missed sending:** "Missed sending: K, P." The same for sending and echo.
9. **Confused:** "Confused: K as R, 4 times, copying." A character sent and the one you answered for it, most frequent pair first, one pair to a row, up to three rows for copying and up to three for sending. A row that would pass 40 characters drops its count, and then, if still too long, names the characters as they are written.
10. **Today:** "Today: 25 minutes." The time spent in practice rounds since midnight, by the computer's local date, rounded up to whole minutes. Rounds count as they do for [the session reminder](#the-session-reminder), including listening.

With no record at all, the list has one row: "No practice yet. Try Koch practice." A notice about a damaged or unreadable file, described below, is row 1.

Confusions are counted from a judged group only when your answer has the group's length and exactly one character in it is wrong: K sent and R answered counts, and a swap such as M K for K M counts nothing, nor does a character left out or added. The latest 200 pairs are kept for copying and the latest 200 for sending.

Nothing in the list scolds. There are no streaks, no days missed and no single verdict. Learners' own accounts name plateaus of weeks and forgetting a character within seconds as what discourages them. The list is meant to show what you have done and what to look at, not to grade a day.

Four things are kept in `cw-practice.json` in textweaver's data folder, so each person on a computer has their own: your Koch lesson for each order, your latest 20 finished rounds with their scores, how long each took and the local date it ended, and a record of how each character went, which is what the misses weighting and the progress list read. The record holds, for each character, the last 20 outcomes, right or missed, for copying and for sending apart. It also holds the confusion pairs, and the time practiced on each of the latest 31 local dates. Nothing in it ages by the calendar. Practice progress is not synced between computers; the practice settings and the switch for the learning tools are, like the other CW settings.

When it is saved:

- **When a round finishes,** its score, any new Koch lesson and the record are saved together.
- **When a round ends early,** the record of every group already judged is saved, but the round's score is not kept and the Koch lesson does not move. This holds for Escape, for a round ended by its prompt closing, by keying going off, by 5 minutes of silence, and by an engine that did not start.
- **When you quit during a round,** the record of the groups already judged is saved the same way, and nothing is said. A group not yet answered is not counted.
- **A save is made in the background.** If it fails, textweaver says once in the session: "Could not save practice progress: the reason. Finish another round to try again." The next finished round tries again.

If the file is damaged, textweaver sets it aside, starts progress again and says so: "Practice progress was damaged. It starts again, and the old file is kept as NAME." If the file exists and cannot be read at all, it says "Could not read practice progress: the reason. This session's practice is not saved." and writes nothing for the rest of the session, so a file that might be repaired is not written over.

## The Morse code tree

The Morse code tree is the code table laid out as a tree to walk, for finding where each code is. It is one of the learning tools, and it is hidden while they are off (see [Turn the learning tools on](#turn-the-learning-tools-on)). It starts at the empty code. From any place, one dit leads to one code and one dah to another, each a code with one more element. Walk it by keyboard, by Morse key, or by clicking, and textweaver says each place in words and, if you like, sounds its code.

The tree holds every code of the table: 68 codes on 78 places below the start, nine elements deep at most. Ten of the places hold no character or prosign themselves; they are in the tree because a longer code lies beyond them, and they are read as "empty". A code that two characters or prosigns share is one place that names them all, joined with "or": "plus or AR", "ampersand or AS", "equals or BT", "open bracket or KN", "CT or KA" and "À or Å". See [Codes that two characters share](#codes-that-two-characters-share).

### The tree is a map

The tree is a map of how the codes relate, to explore by key and hear. It is not a way to learn Morse code. Teachers warn against charts, and against counting dits and dahs, because they need a second mental step that does not keep up at real speed; no teaching group was found that uses a tree to teach, and the warning here is an inference from the charts they do warn against. Learn the codes by sound, with the drills in [Learning Morse code](#learning-morse-code). Use the tree to look at the structure of the code, to find a character's place, or to hear one code at a time. This is why it is last in Tools, Morse code, under a separator of its own.

### Open the tree

Open the **Morse code tree** command (`cw_tree`) from Tools, Morse code, or from the command palette (F2), with the learning tools on. It has no shortcut key. textweaver says "Morse code tree, 68 codes. Bracket keys: dit and dah. Left: back. Home: start. Any character: find it." and the tree opens at the start. The first time the tree opens in a run of the program, the opening ends with one more sentence: "A map to explore. Learn by sound with the drills." It is not repeated in that run, and Help in the tree does not say it.

- **It does not open over a practice round.** textweaver says "Stop practice first, with Escape."
- **If keying was on, what was waiting to be typed is said first,** then the tree opens. Keying stays on, and in the tree everything keyed moves the tree and nothing is typed.
- **Escape closes it.** The place is forgotten; the tree opens at the start next time.

### The six rows

The tree is a list of six rows, the same in the terminal app and in the graphical app. The focus starts on row 1. Each row begins with the word that says what it is, so a 40-cell Braille line shows the meaning first.

1. **The place.** At the start: "Start. No code yet.", or "Start. Last keyed: K." once you have keyed a character. At a code: its name, then its code in words: "K. dah dit dah." At a shared code: "plus or AR. dit dah dit dah dit." At an empty place: "Empty. dah dah dah dah." While you key a path that is no code: "Not a code. dit dit dah dit dah." and, past seven elements, "Not a code. 12 elements."
2. **Dit.** The place a dit leads to: "Dit: C", or "Dit: no branch".
3. **Dah.** The place a dah leads to: "Dah: Y", or "Dah: no branch".
4. **Back.** The place one element shorter: "Back: N", "Back: the start", or "Back: none, this is the start".
5. **Show.** Which codes the tree holds: "Show: all 68 codes", or "Show: lesson 3, 4 characters". Enter switches between the two; see [The lesson view](#the-lesson-view).
6. **Keying.** Whether keying is on: "Keying: on" or "Keying: off". Enter turns it on or off, as the keying command does, and says what that command says.

Up and Down move among the rows. Every change of place shows the six rows again with the focus on row 1, and is said once: by textweaver, or, in the graphical app when a screen reader reads the rows, by the screen reader reading row 1 as it changes. A place with no child says "No dit from here." or "No dah from here." and stays; back at the start says "Already at the start."

### Walk by keyboard

- **The left bracket key (`[`)** goes to the dit side, and **the right bracket key (`]`)** to the dah side.
- **Left or Backspace** goes back one element.
- **Home** goes to the start, and says "1 of 6, Start. No code yet."
- **Space** says the place again, and so does Enter on row 1. Neither changes anything.
- **Any other character** finds its place: type K and the tree goes to K. A character with no Morse code says "No Morse code for #." Capital and small letters are the same, and a curly quotation mark and a dash find the plain apostrophe and hyphen.
- **Enter on a row** does what the row says: rows 2 to 4 move, row 5 switches the view, row 6 turns keying on or off.
- **Escape** closes the tree.

When keying is on and the keyboard keys for Morse keying include the bracket keys, which is the default, the bracket keys are paddles and key a path rather than walk the tree. Turn keying off on row 6 to walk with them.

### Walk by Morse key

With keying on, the tree takes everything you key, before anything else can: nothing keyed is typed and nothing keyed acts as a command, and the codes for editing do nothing here. Key a dit to go the dit way and a dah to go the dah way, as in the table.

- **While you key,** the place follows the path element by element, and row 1 shows it. With no sidetone, textweaver says each step as "dit" or "dah".
- **At the end of a character,** when the key rests, textweaver says where you came out, the name and the code: "K. dah dit dah." The tree then goes back to the start, and row 1 reads "Start. Last keyed: K." so you can key the next one. A word gap does nothing.
- **Past the tree's depth,** the tree has nowhere further to go. Eight dits or more are shown at the error sign, HH. Every step you key is still said, up to the 32 elements a code can hold; elements after the 32nd change nothing and are not said.
- **At a code that is no code,** row 1 shows the path in words ("Not a code. dit dit dah dit dah.") and, at the rest, textweaver says it.
- **One of the codes for editing** keyed here, such as the Shift code, is read as that code and not used: "Shift code not used here." Last keyed names it.
- **If keying goes off while a character is under way,** textweaver says that character, then "CW keying off." If you close the tree in the middle of a character, that character is said once and goes nowhere: it is never typed.

### Walk by clicking

In the graphical app the tree is a dialog that fills the window, with the six rows, a line saying what the drawing shows ("Dotted line: dit. Solid line: dah."), the drawing, then the buttons Zoom in, Zoom out, the view button, and Close. In a window at least 900 pixels wide (at the standard text size) the rows and that line sit in a column beside the drawing; in a narrower one they sit above it. The focus order is the same in both. The terminal app shows the rows only.

- **In the rows,** a single click puts the focus on a row, and a double click acts like Enter.
- **In the drawing,** a single click on a place moves the tree there. Running left to right, the drawing shows the start at the left and each place one column to the right of its parent, a dit child above a dah child. Running top down, it shows the start at the top and each place one level below its parent, a dit child to the left of a dah child (see [The drawing's size and view](#the-drawings-size-and-view)). Dit lines are dotted and thin, dah lines solid and half again as wide, both in the text color: no meaning is carried by a color. A place with a character draws it in a circle, an empty place is a small circle, and the start is a square. The current place is filled solid, with one ring around it; the place last keyed has two rings. The mouse wheel scrolls the drawing up and down, and with Shift, across.
- **Keys in the drawing** are Up or the left bracket for dit, Down or the right bracket for dah, Left or Backspace for back, Home for the start, Enter or Space to say the place, any other character to find it, and Escape to close.

The rows do everything the drawing does, so the drawing is for sighted use and for pointing; you need neither the drawing nor the mouse.

### The drawing's size and view

The drawing has two views, set by **Code tree view** (`tree_view`):

- **The whole tree** (the default) makes the circles as large as they can be with every place in view. When even the smallest size, 24 pixels at the standard text size, does not fit, the drawing stays at that size and scrolls with the place, and textweaver says "Whole tree, smallest size. It scrolls." It says so when the tree opens that way and again each time a resize makes it so, once each time.
- **Follow my place** draws at **Code tree zoom** (`tree_zoom`), 75 to 300 percent in steps of 25, and scrolls to keep the place and the levels after it in view.

In the graphical app these keys size the drawing from anywhere in the dialog: the rows, the drawing and the buttons.

- **Page Up and Page Down** zoom in and out by one step. From the whole tree, the first step starts at the size nearest the one in view and switches to following your place: "Follow my place. Zoom 125 percent." At a limit the limit is said, as in "Zoom 300 percent, the largest." or, leaving the whole tree, "Follow my place. 300 percent, largest."
- **End** switches between the whole tree and following your place, keeping the zoom.
- **The app's text size keys** do the same as Page Up and Page Down, and the reset key shows the whole tree. They size the text again once the tree is closed.
- **Control with the mouse wheel** zooms the drawing.

So in the graphical app's rows, Page Up, Page Down and End size the drawing and no longer move among the rows; the terminal app keeps them as list keys. Every change is said and saved in the settings. While keying with Control keys as your paddles, use Page Up and Page Down to zoom, since a Control key keys an element first; the tree's opening says so.

**Code tree direction** (`tree_direction`) sets which way the drawing runs: **left to right**, with the start at the left; **top down**, with the start at the top, dit to the left and dah to the right, as printed charts draw it; or **automatic** (the default), the way that gives the larger circles in the room the drawing has. The keys and what a screen reader hears are the same either way.

### What a screen reader hears in the graphical app

The drawing is a tree named "Morse code tree, drawing". Each place in it is a tree item:

- **Its name** is the line of the place, as row 1 says it: "K. dah dit dah."
- **Its description** says how you reach it: "Dit branch from N.", or "Dah branch from N."
- **Its level** is its depth: the number of elements in its code. The graphical app gives the start level 0 and the Windows adapter adds one, so on Windows a screen reader reports the start as level 1 and a code of three elements as level 4.
- **Its state** is expanded when the place has a child. Nothing in the tree collapses.
- **Its position** is its place among the children of its parent.
- **The current place** is the selected item. A screen reader's Click on an item moves the tree there, as a click does, and its Focus does too, except on the place already current, which moves nothing.

Nothing in the tree is told by position, shape, color or a symbol alone: every place has its name in words.

### Tones

With **Sound the code in the code tree** (`tree_sound`, on by default), a move made by a key, a click or a typed character sounds the code of the new place in Morse code, after textweaver has said the place. A shared code sounds once, as its first name; an empty place sounds nothing and stops the tone before it. Moves you make with the Morse key are not sounded again, since your sidetone already sounded them.

The tones need a CW engine. With CW as your speech engine, it sends them. With another engine, the tree starts the same CW engine practice uses and waits up to 5 seconds for it. When there is none, or it does not start, textweaver says "No tone for the tree. Words only." once and goes on in words. The tree's sound follows the CW settings: character speed, tone and level. See [Speed and timing](#speed-and-timing) and [The tone](#the-tone).

### The lesson view

With **Code tree shows the lesson only** (`tree_lesson_only`, off by default), or when you press Enter on row 5, the tree walks and draws only the characters of your Koch lesson in the character order in use, and the places on the way to them. Opening says "Morse code tree, lesson 3: 4 shown."; switching says "Lesson 3 of 40: 4 characters shown." or "All 68 codes shown." and goes to the start. Switching on row 5 sets the setting.

In the lesson view a place that lies on the way to a lesson character, but holds a character that is not in the lesson, says "Not in this lesson." with its code, and a character typed to find that is not in the lesson says "X is not in this lesson." What you key is always taken from the whole tree, so a character outside the lesson is still reached and said.

### The extended codes and shared codes in the tree

The six codes of textweaver's own for editing are not Morse characters. While CW codes for editing is on, one of them keyed in the tree is read as that code and not as a place: "Shift code not used here." The codes that two characters share are one place each, named with all of their meanings. Reading the tree this way, a code tells you what it can mean; where keyed text goes decides which of them it types, as [Codes that two characters share](#codes-that-two-characters-share) says.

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
- [Known limits](known-limits.md#morse-code-keying)
- [Troubleshooting](troubleshooting.md#morse-code-keying-or-practice-does-not-work)
