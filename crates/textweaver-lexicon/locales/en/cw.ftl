### CW (Morse code): the speech engine, practice, and keying.

## Beta 4: CW (Morse code) as a speech engine.
cw-sending = CW: { $text }
cw-speed = Character speed { $wpm }, effective { $effective } words per minute.
cw-skipped =
    { $count ->
        [one] 1 character not sent in Morse code.
       *[other] { $count } characters not sent in Morse code.
    }

## Beta 4: CW practice (Koch method, random drills, copy checking).
cw-practice-koch-start = Koch lesson { $lesson } of { $total }, { $count } characters, newest { $new }.
cw-practice-characters-start = Random characters, { $groups } groups.
cw-practice-words-start = Random words, { $groups } groups.
cw-practice-group = Group { $n } of { $groups }.
cw-practice-again = Again, group { $n } of { $groups }.
cw-practice-perfect = { $correct } of { $total }, all correct.
cw-practice-score = { $correct } of { $total }. Missed: { $missed }. Sent: { $sent }.
cw-practice-wrong = { $sent } as { $typed }
cw-practice-missing = { $sent } not copied
cw-practice-extra = { $typed } extra
cw-practice-round = Round: { $correct } of { $total }, { $percent } percent.
cw-practice-added = Lesson { $lesson }: added { $new }.
cw-practice-not-yet = { $threshold } percent adds the next character.
cw-practice-all-learned = Every character learned.
cw-practice-stopped = Practice stopped.
cw-practice-unavailable = The CW engine did not start, so practice cannot send.
cw-char-period = period
cw-char-comma = comma
cw-char-equals = equals
cw-char-slash = slash
cw-char-question = question mark

## Beta 4: CW keying, Morse code typed with a key or paddle. $key is a
## key name, $name a MIDI input's name.
cw-keying-on = CW keying on. Key Morse code to type.
cw-keying-off = CW keying off.
cw-keying-listening = CW keying: listening to { $name }.
cw-keying-midi-failed = Cannot open { $name }: { $error }. Stopped after { $seconds } seconds. Turn keying off and on to try again.
cw-keying-no-midi = No MIDI inputs. Keying will listen when one is connected.
cw-keying-midi-not-in-build = MIDI is not in this version of { -brand }.
cw-keying-no-sidetone = No sidetone: { $error } Keying goes on without it; use your adapter's or radio's sidetone.
cw-keying-unknown = Not a Morse character.
cw-keying-erased = Error sign: { $text } erased.
cw-keying-nothing-erased = Error sign: nothing keyed to erase.
cw-keying-nothing-to-backspace = Backspace: nothing keyed to erase.
cw-keying-rsvp-on = RSVP shows the words you key.

## Beta 7: the MIDI input keying listens to, chosen in Settings or found
## by itself. $name is an input's name (or the name saved for it), $seconds
## the limit in seconds, $error the system's words, $count a number of
## inputs.
cw-midi-waiting = Not connected: { $name }. Keying will use it when it is connected.
cw-midi-left = Disconnected: { $name }. Keying will use it again when it comes back.
cw-midi-slow = No answer yet from { $name }. Waiting up to { $seconds } seconds.
cw-midi-retrying = Will not open yet: { $name }. Trying for up to { $seconds } seconds in all.
cw-midi-no-answer = Stopped waiting for { $name }: no answer in { $seconds } seconds. Check that it is switched on and in range. Keying will listen if it answers.
cw-midi-will-not-open = Cannot open { $name }. It is listed, but the system will not open it. Stopped after { $seconds } seconds. Check that it is switched on and in range, or unplug it and plug it in again. Then turn keying off and on.
cw-midi-skipped = Not opened: { $name }, after { $seconds } seconds. If it is your key adapter, choose it in Settings, under Morse code.
cw-midi-ambiguous = { $count } MIDI inputs match { $name }. Choose one in Settings, under Morse code.
cw-midi-narrowed = Key adapter connected. Other MIDI inputs closed: { $count }.
cw-midi-list-failed = Cannot list MIDI inputs: { $error }. Trying again for { $seconds } seconds.
cw-midi-list-no-answer = No answer when listing MIDI inputs. Trying again for { $seconds } seconds.
cw-midi-list-gave-up = MIDI inputs cannot be listed: { $error }. Stopped after { $seconds } seconds. Turn keying off and on to try again.
cw-midi-list-gave-up-no-answer = MIDI inputs cannot be listed: no answer in { $seconds } seconds. Turn keying off and on to try again.
cw-midi-no-thread = MIDI keying could not start: { $error }. Turn keying off and on to try again.
# A label in the settings list: an input saved but not connected now.
cw-midi-choice-not-connected = not connected, { $name }
# A label in the settings list: one of several inputs that share a name.
cw-midi-choice-numbered = { $name }, { $n } of { $count }

## Beta 7: the keying sidetone follows the sound device. $seconds is how
## long it tries to open the device again, in all.
cw-sidetone-restarted = Sidetone restarted: device changed.
cw-sidetone-silent = Sidetone silent: sound device not ready. Keying still types. Trying for { $seconds } seconds.
cw-sidetone-back = Sidetone back.
cw-sidetone-gave-up = Sidetone off: sound device not ready in { $seconds } seconds. Keying still types. Turn keying off and on to try again.

## Beta 7: what keys Morse code (keyboard keys, mouse buttons, MIDI).
## $error is the system's words, $seconds a time limit, $name a key name
## such as KeyZ, $source one of the cw-source-kind-* words.
cw-source-keying-failed = CW keying cannot start: { $error } Turn keying off and on to try again.
cw-source-held = { $source } stopped: held { $seconds } seconds.
cw-source-kind-keys = Keyboard key
cw-source-kind-mouse = Mouse key
cw-source-kind-midi = MIDI key
cw-source-kind-controller = Controller key
cw-source-kind-serial = Serial key
cw-keys-unknown = Morse key not known: { $name }. Use a name such as KeyZ or Space.
cw-keys-refused = Morse key refused: { $name }. That key is needed for something else.
cw-keys-shared = Morse key chosen twice: { $name }. It keys the first of dit, dah, straight.
cw-keys-terminal-unproven = Terminal keys not proven yet. Press a Morse key to try them.
cw-keys-terminal-all = Keyboard keys can key in this terminal.
cw-keys-terminal-none = Keys cannot key here: this terminal sends no real key releases. Use mouse buttons or a MIDI key.
cw-keys-terminal-control = Control keys cannot key in a terminal. Choose the bracket keys in Settings.
# The words of the settings row "Keying now", joined by a comma and a space.
cw-source-now-off = off
cw-source-now-none = no key
cw-keys-now-control-brackets = Control, brackets
cw-keys-now-control = Control
cw-keys-now-brackets = brackets
cw-keys-now-custom = own keys
# $keys is one of the cw-keys-now-* words.
cw-keys-now-unproven = { $keys } not proven
cw-mouse-now = mouse
# Mouse keying is set, but this app does not yet hand mouse buttons to keying.
cw-mouse-now-not-routed = mouse cannot key here yet
cw-mouse-not-routed = Mouse cannot key in this app yet. Key with the keyboard or a MIDI key.
cw-mouse-on = Mouse keying on. Left button dit, right dah, middle straight key.
cw-mouse-on-swapped = Mouse keying on. Right button dit, left dah, middle straight key.
cw-mouse-set = Mouse keying is set. It starts with CW keying.
cw-mouse-off = Mouse keying off. The mouse works as usual.
# Said in the terminal reader each time it captures the mouse for keying.
cw-mouse-terminal-captured = Clicks and the wheel go to keying now. A screen reader's clicks key too, and the wheel does not scroll.
cw-mouse-terminal-failed = Mouse keying fails in this terminal: { $error } Key with a MIDI key or the bracket keys.

## Beta 7: the keyer, said when keying turns on. $keyer is a keyer's name,
## as the settings list shows it.
cw-keyer-status = Keyer: { $keyer }, { $wpm } words per minute.
cw-keyer-status-straight = Keyer: straight key.
cw-decoder-spaces-off = Automatic spaces are off.
## Beta 7, wave 4: the commands CW keying slower and faster. $wpm is the
## keying speed in words per minute.
cw-keying-speed = Keying speed { $wpm }.
cw-keying-speed-slowest = Keying speed { $wpm }, the slowest.
cw-keying-speed-fastest = Keying speed { $wpm }, the fastest.
# Said at the first paddle press after the speed moved to the straight key's.
cw-keying-speed-from-hand = Keying speed { $wpm }, from your hand.
## Said after a keying setting changes. $units is a number of dits.
cw-keying-same-from-hand = Straight key then sets paddle speed.
cw-word-gap-in-effect = Word gap in effect: { $units }.
# A value cut to half a dit at the keying speed.
cw-in-effect-ms = In effect: { $ms } milliseconds.
# Asked before Delete clears the settings saved for each key.
cw-profiles-forget-question = Forget the settings saved per key? y or n

## Beta 7: where keyed Morse code is typed, and the codes for editing.
## $key and $palette are key names, $char a character, $name and $other
## cw-code-name-* words, $pair a pair of Shift signs.
cw-typing-nowhere = Nothing here takes keyed text.
cw-typing-nowhere-hint = Turn on edit mode with { $key }. Or open the command palette with { $palette }.
cw-typing-secret = Keyed text not taken: secret field. Type it on the keyboard.
## $text is what was keyed and not typed, said at the end of the word.
cw-typing-not-typed = { $text } not typed.
cw-typing-code-unused = { $name } code not used here.
cw-typing-document-only = Keying types in the document only. The setting is Where CW keying types.
cw-typing-enter-keyboard = Enter needs the keyboard here.
cw-typing-close-first = Close this first, then open the palette.
cw-typing-yes-keyboard = Yes needs the keyboard here. Key N for no.
cw-typing-text-only = Enter and Escape codes are off here. Rest the key, or press Enter.
# Not said: it ends the keyed line while Shift waits.
cw-code-shift-mark = <shift>
cw-code-no-pair = No Shift sign for { $char }
cw-code-taken = { $name } code not used: it is a Morse character.
cw-code-twice = { $name } code not used: { $other } has the same code.
cw-code-bad-pair = Shift pair { $pair } not used: a pair is the sign keyed, then the sign typed.
cw-code-name-shift = Shift
cw-code-name-backspace = Backspace
cw-code-name-enter = Enter
cw-code-name-space = Space
cw-code-name-escape = Escape
cw-code-name-palette = Command palette

## Beta 7: practice by sending, call signs, document words, and the record
## of misses. $text is a group, $n and $groups numbers, $sent, $typed and
## $keyed characters, $chars a list of characters, $file a file name.
cw-practice-mode-send = Practice by sending: key what is shown.
cw-practice-mode-copy = Practice by copying: type what you hear.
cw-practice-sending = Sending.
cw-practice-keying-on = CW keying on for this round.
cw-practice-send = Send: { $text }. Group { $n } of { $groups }.
cw-practice-send-again = Again. Send: { $text }. Group { $n } of { $groups }.
cw-practice-send-score = { $correct } of { $total }. Missed: { $missed }. You keyed: { $keyed }.
cw-practice-send-wrong = { $sent } keyed as { $typed }
cw-practice-send-missing = { $sent } not keyed
cw-practice-send-waiting = Nothing keyed yet. Key the group, or press Escape to stop.
cw-practice-keying-lost = Practice stopped: CW keying went off.
cw-practice-no-keying = Could not start sending practice: CW keying did not turn on. Start again when the key is ready.
cw-practice-callsigns-start =
    { $groups ->
        [one] Call signs, 1 group.
       *[other] Call signs, { $groups } groups.
    }
cw-practice-document-start =
    { $groups ->
        [one] Document words, 1 group.
       *[other] Document words, { $groups } groups.
    }
cw-practice-selection-start =
    { $groups ->
        [one] Selected words, 1 group.
       *[other] Selected words, { $groups } groups.
    }
cw-practice-no-document = No document is open. Open one, then start this practice again.
cw-practice-few-words = Too few words to practice: { $count }, and { $needed } are needed. Only words of plain letters and figures count.
cw-practice-set-aside = Practice progress was damaged. It starts again, and the old file is kept as { $file }.
cw-practice-read-failed = Could not read practice progress: { $error } This session's practice is not saved.
cw-practice-save-failed = Could not save practice progress: { $error } Finish another round to try again.
cw-practice-prompt-closed = Practice stopped: its prompt closed.
cw-practice-idle = Practice stopped: nothing keyed for { $minutes } minutes.
cw-char-colon = colon
cw-char-apostrophe = apostrophe
cw-char-hyphen = hyphen
cw-char-open-bracket = open bracket
cw-char-close-bracket = close bracket
cw-char-quote = quote
cw-char-plus = plus
cw-char-at = at sign
cw-char-exclamation = exclamation mark
cw-char-ampersand = ampersand
cw-char-semicolon = semicolon
cw-char-underscore = underscore
cw-char-dollar = dollar sign
cw-char-prosign = prosign

## Beta 7: the Morse code tree. $count and $lesson are numbers, $name a
## character's or place's name, $code a code in words (dah dit dah), $char
## a typed character, $a and $b two names.
cw-tree-title = Morse code tree
cw-tree-open = Morse code tree, { $count } codes.
cw-tree-open-lesson = Morse code tree, lesson { $lesson }: { $count } shown.
cw-tree-keys-1 = Bracket keys: dit and dah. Left: back.
cw-tree-keys-2 = Home: start. Any character: find it.
cw-tree-keys-zoom = Page Up, Down: zoom. End: change view.
cw-tree-keys-paddle = While keying, zoom with Page Up, Down.
cw-tree-size-whole = Whole tree in view.
cw-tree-size-whole-scrolls = Whole tree, smallest size. It scrolls.
cw-tree-size-follow = Follow my place. Zoom { $percent } percent.
cw-tree-size-follow-largest = Follow my place. { $percent } percent, largest.
cw-tree-size-follow-smallest = Follow my place. { $percent } percent, smallest.
cw-tree-size-zoom = Zoom { $percent } percent.
cw-tree-size-largest = Zoom { $percent } percent, the largest.
cw-tree-size-smallest = Zoom { $percent } percent, the smallest.
cw-tree-button-zoom-in = Zoom in
cw-tree-button-zoom-out = Zoom out
cw-tree-button-whole = Whole tree
cw-tree-button-follow = Follow my place
cw-tree-dit = dit
cw-tree-dah = dah
cw-tree-row-keying-off = Keying: off
cw-tree-row-keying-on = Keying: on
cw-tree-find-later = { $name } is not in this lesson.
cw-tree-practice-running = Stop practice first, with Escape.
cw-tree-name-not-code = not a code
cw-tree-node = { $name }. { $code }.
cw-tree-empty = Empty. { $code }.
cw-tree-later = Not in this lesson. { $code }.
cw-tree-start = Start. No code yet.
cw-tree-start-last = Start. Last keyed: { $name }.
cw-tree-row-dit = Dit: { $name }
cw-tree-row-dah = Dah: { $name }
cw-tree-row-back = Back: { $name }
cw-tree-row-no-dit = Dit: no branch
cw-tree-row-no-dah = Dah: no branch
cw-tree-row-no-back = Back: none, this is the start
cw-tree-row-all = Show: all { $count } codes
cw-tree-row-lesson = Show: lesson { $lesson }, { $count } characters
cw-tree-name-empty = empty
cw-tree-name-start = the start
cw-tree-name-later = not in this lesson
cw-tree-name-exclamation = exclamation
cw-tree-name-dollar = dollar
cw-tree-or = { $a } or { $b }
cw-tree-no-dit = No dit from here.
cw-tree-no-dah = No dah from here.
cw-tree-at-start = Already at the start.
cw-tree-no-code = No Morse code for { $char }.
cw-tree-not-code = Not a code. { $code }.
cw-tree-not-code-long = Not a code. { $count } elements.
cw-tree-all = All { $count } codes shown.
cw-tree-lesson = Lesson { $lesson } of { $total }: { $count } characters shown.
cw-tree-no-sound = No tone for the tree. Words only.
cw-tree-legend = Dotted line: dit. Solid line: dah.
cw-tree-drawing = Morse code tree, drawing
cw-tree-branch-dit = Dit branch from { $name }.
cw-tree-branch-dah = Dah branch from { $name }.

## Beta 7: "Set up a Morse key" and "Choose a Morse key input". Each row
## leads with what Enter does, and the device name comes last. $name is a
## MIDI input's name, or "NAME, k of n" for inputs of one name; $what is
## dit, dah, straight key or "note N".
cw-setup-row-press = Press your Morse key now
cw-setup-row-wait = Wait: reading the MIDI inputs
cw-setup-row-again = Enter: listen again
cw-setup-row-uses = Enter uses: { $name }
cw-setup-row-uses-heard = Enter uses, heard { $what }: { $name }
cw-setup-row-learns = Enter learns { $what }: { $name }
cw-setup-row-opening = Opening, wait: { $name }
cw-setup-row-tries = Enter tries: { $name }
cw-setup-row-tries-again = Enter tries again: { $name }
cw-setup-row-will-not = Will not open: { $name }
cw-setup-row-not-connected = Not connected: { $name }
cw-setup-row-chosen = Chosen. { $row }
cw-setup-row-midi-none = No MIDI inputs are connected
cw-setup-row-midi-unavailable = MIDI inputs: not available here
cw-setup-row-midi-failed = MIDI inputs cannot be listed
cw-setup-row-keys = Keys: { $keys }. Enter explains
cw-setup-row-keys-unavailable = Keyboard keys: not available here
cw-setup-row-keys-learn = Enter learns keys, heard { $key }
cw-setup-row-keys-already = Already a Morse key: { $key }
cw-setup-row-mouse-use = Enter uses the mouse buttons
cw-setup-row-mouse-on = Mouse buttons key already
cw-setup-row-mouse-unavailable = Mouse buttons: not available here
cw-setup-row-automatic = Enter: automatic MIDI input
cw-setup-row-list = Enter: choose from a list instead
cw-setup-row-close = Enter: close this list
# Beta 7, wave 4: shown after a key is saved; Left and Right change it.
cw-setup-row-speed = Keying speed: { $wpm } words per minute
cw-setup-speed-how = Left and Right change the keying speed. Close, then key to try it.
cw-setup-learn-title = Dit and dah
cw-setup-learn-dit-wait = Dit: press that side now
cw-setup-learn-dit = Dit: { $what }
cw-setup-learn-dah-first = Dah: press the dit side first
cw-setup-learn-dah-wait = Dah: press it. Straight key: Enter
cw-setup-learn-dah = Dah: { $what }
cw-setup-learn-save-none = Save: nothing heard yet
cw-setup-learn-save-straight = Enter: save as a straight key
cw-setup-learn-save-both = Enter: save dit and dah
# The learn step for a MIDI input: the input is saved too.
cw-setup-learn-save-straight-input = Enter: save straight key and input: { $name }
cw-setup-learn-save-both-input = Enter: save dit, dah and input: { $name }
cw-setup-learn-again = Enter: start again
cw-setup-learn-back = Enter: back to the inputs
cw-setup-choose-find = Enter: find my key by pressing it
cw-setup-choose-off = Enter: no MIDI input
cw-setup-choose-input = Enter chooses: { $name }
cw-setup-choose-chosen = Chosen: { $what }
cw-setup-choose-chosen-absent = Chosen, not connected: { $name }
cw-setup-choose-reading = Reading the MIDI inputs
cw-setup-choose-late = MIDI inputs: no answer yet
cw-setup-choose-keys = Keys: { $keys }. Enter changes
cw-setup-choose-mouse-on = Mouse buttons: on. Enter turns off
cw-setup-choose-mouse-off = Mouse buttons: off. Enter turns on
## The chooser's "Chosen:" words for the two rows that name no input.
cw-setup-what-automatic = automatic MIDI input
cw-setup-what-off = no MIDI input
## $ways is the ways offered here, joined with commas.
cw-setup-intro = Set up a Morse key. Press it now: { $ways }. Each press is named with its row. Enter acts on the row in focus. Escape leaves.
cw-setup-way-midi = a MIDI key
cw-setup-way-keys = a keyboard key
cw-setup-way-mouse = a mouse button
cw-setup-intro-none = Set up a Morse key. No key can be heard here. Arrow to a row. Enter acts on it. Escape leaves.
cw-setup-paused = CW keying is paused while setup is open.
cw-setup-choose-intro = Choose a Morse key input. Enter acts on a row. Nothing is opened here.
cw-setup-learn-intro-midi = Dit and dah. Press the dit side, then the dah side. One side only: Enter. Input: { $name }.
cw-setup-learn-intro-keys = Dit and dah keys. Press the key for dit, then the key for dah. One key only: Enter.
cw-setup-how = Press your Morse key. Arrows move. Enter acts on the row in focus. Escape leaves.
cw-setup-learn-how = Press the dit side, then the dah side. Then Enter on the save row.
cw-setup-prompt-first = Close the prompt first.
cw-setup-closed = Setup closed.
cw-setup-choose-closed = Input list closed.
cw-setup-nothing-changed = Nothing changed.
cw-setup-keying-on-again = CW keying is on again.
cw-setup-keying-off = CW keying is off. { $key } turns it on.
cw-setup-keying-off-no-key = CW keying is off. The command CW keying turns it on.
cw-setup-keying-lost = CW keying was on and could not restart. It is off.
cw-setup-ready = Ready. Press your Morse key now.
cw-setup-not-opened-one = One input not opened. Enter on its row tries it: { $name }.
cw-setup-not-opened-many = Not opened yet: { $count } inputs. Enter on such a row tries it.
# $count is a number of seconds.
cw-setup-no-list = No list of MIDI inputs in { $count } seconds. The other rows still work.
cw-setup-connected = Connected, row { $row } of { $count }: { $name }.
cw-setup-disconnected = Disconnected: { $name }.
cw-setup-no-answer = No answer, not listening. Enter on its row tries again: { $name }.
cw-setup-trying = Opening, up to { $seconds } seconds: { $name }.
cw-setup-still-opening = Still opening: { $name }.
cw-setup-try-listening = Listening now. Press your key: { $name }.
cw-setup-try-no-answer = No answer in { $seconds } seconds. Is it switched on? { $name }.
cw-setup-try-busy = Still opening another input. Wait, or press Escape.
cw-setup-will-not-open = Will not open. Unplug it and plug it in again: { $name }.
cw-setup-not-connected = Not connected. Connect it and it is listed here: { $name }.
cw-setup-gone = Not connected any more. Nothing saved: { $name }.
cw-setup-silence = Nothing heard in { $seconds } seconds. Listening stopped. Enter listens again.
cw-setup-listen-failed = MIDI listening failed. The other rows still work.
cw-setup-heard-midi = Heard { $what }, row { $row } of { $count }: { $name }.
cw-setup-heard-key = Heard key { $key }, row { $row } of { $count }.
# $button is left mouse, right mouse or middle mouse.
cw-setup-heard-mouse = Heard { $button } button, row { $row } of { $count }.
cw-setup-button-left = left mouse
cw-setup-button-right = right mouse
cw-setup-button-middle = middle mouse
cw-setup-enter-uses = Enter uses it.
cw-setup-enter-learns = Enter learns it.
cw-setup-what-dit = dit
cw-setup-what-dah = dah
cw-setup-what-straight = straight key
cw-setup-what-note = note { $note }
cw-setup-keys-cannot = Keyboard keys cannot key here. Use another row.
# A letter while setup has stopped listening.
cw-setup-not-listening = Not listening now. Enter on row 1 listens again.
# Two inputs share a name and textweaver cannot tell them apart.
cw-setup-twins = Two inputs share this name. Not opened: { $name }.
cw-setup-keys-how = Press the key you want as a Morse key. Then Enter on this row.
cw-setup-keys-set = Keys are set: { $keys }. Nothing to change.
cw-setup-mouse-set = Mouse buttons key already. Nothing to change.
cw-setup-already-chosen = Already chosen. Nothing to change.
cw-setup-learn-dit-heard = Dit: { $what }. Now press the dah side.
cw-setup-learn-dah-heard = Dah: { $what }. Enter saves both.
cw-setup-learn-same = Same as the dit: { $what }. Press the other side.
cw-setup-learn-other-midi = Ignored: not from this input.
cw-setup-learn-other-keys = Ignored: not a keyboard key.
cw-setup-custom-kept = Own keys stay saved.
cw-setup-saved-midi = Saved: Morse key input { $name }.
cw-setup-saved-notes = Saved: dit note { $dit }, dah { $dah }, input { $name }.
cw-setup-saved-straight-note = Saved: straight key note { $note }, input { $name }.
cw-setup-saved-keys = Saved: keys. Dit { $dit }, dah { $dah }.
cw-setup-saved-straight-key = Saved: straight key { $key }.
cw-setup-saved-mouse = Saved: mouse keying on. Left button dit, right dah, middle straight.
cw-setup-saved-mouse-swapped = Saved: mouse keying on. Right button dit, left dah, middle straight.
cw-setup-saved-automatic = Saved: automatic MIDI input. A known key adapter is used when connected.
# Said after a save failed part way, when every setting was put back.
cw-setup-saved-none = Nothing was saved. Settings are as before.
# Said after a save failed part way, when some could not be put back.
# $settings names each such setting, joined by a comma and a space.
cw-setup-saved-stayed = Not all was put back. Still changed: { $settings }.

# Practice by listening and by echo (beta 7).
cw-practice-mode-listen = Practice by listening: hear it, then hear the answer.
cw-practice-mode-echo = Practice by echo: hear it, then key it back.
cw-practice-listen-start = Listening. Each group, a pause, then the answer.
cw-practice-listen-again = Again. Listening, group { $n } of { $groups }.
# $answer is the group, its characters named and spaced.
cw-practice-listen-answer = Answer: { $answer }.
# A long answer, cut to fit one line.
cw-practice-listen-more = Answer: { $answer } and more.
cw-practice-listen-hint = Listening. Enter repeats. Escape stops.
cw-practice-listen-done =
    { $groups ->
        [one] Listening round done: { $groups } group.
       *[other] Listening round done: { $groups } groups.
    }
cw-practice-listen-refused = Listening needs a speaking voice. CW is the speech engine.
cw-practice-echo = Echo practice.
cw-practice-echo-keying-on = Echo practice: CW keying on for this round.
cw-practice-echo-group = Key what you heard. Group { $n } of { $groups }.
cw-practice-echo-again = Again. Key it. Group { $n } of { $groups }.
cw-practice-echo-refused = Echo practice needs a speaking voice. CW is the speech engine.
# The character order, said when a round starts and as a progress row.
cw-practice-order-cwa = Order: CW Academy.
cw-practice-order-custom = Order: your own.
cw-practice-order-dropped =
    { $count ->
        [one] Own order: { $count } character left out.
       *[other] Own order: { $count } characters left out.
    }
cw-practice-order-fallback = Own order too short. Learn CW Online's order is used.
# $names: the prosigns left out, as written (<SK>), joined by a comma.
cw-practice-order-prosigns =
    { $count ->
        [one] Own order: { $names } left out. It cannot be judged yet.
       *[other] Own order: { $names } left out. They cannot be judged yet.
    }
# Choose the Koch lesson.
cw-practice-lesson-ask = Koch lesson, 1 to { $total }:
cw-practice-lesson-set =
    { $count ->
        [one] Koch lesson { $lesson } of { $total }: { $count } character, newest { $new }.
       *[other] Koch lesson { $lesson } of { $total }: { $count } characters, newest { $new }.
    }
cw-practice-lesson-invalid = Not a lesson: type a number from 1 to { $total }.
# The session reminder.
cw-practice-reminder =
    { $minutes ->
        [one] { $minutes } minute of practice. A good place to stop.
       *[other] { $minutes } minutes of practice. A good place to stop.
    }
# Practice progress, one row each.
cw-progress-none = No practice yet. Try Koch practice.
cw-progress-lesson = Lesson: { $lesson } of { $total }.
# The newest character of the lesson, on a row of its own.
cw-progress-newest = Newest: { $new }.
cw-progress-mode-copy = Mode: copying.
cw-progress-mode-send = Mode: sending.
cw-progress-mode-listen = Mode: listening.
cw-progress-mode-echo = Mode: echo.
# $scores: up to three percentages, newest last, joined by a comma.
cw-progress-copy = Copying: { $scores } percent.
cw-progress-send = Sending: { $scores } percent.
cw-progress-missed-copy = Missed copying: { $chars }.
cw-progress-missed-send = Missed sending: { $chars }.
cw-progress-confused-copy =
    { $count ->
        [one] Confused: { $sent } as { $answered }, { $count } time, copying.
       *[other] Confused: { $sent } as { $answered }, { $count } times, copying.
    }
cw-progress-confused-send =
    { $count ->
        [one] Confused: { $sent } as { $answered }, { $count } time, sending.
       *[other] Confused: { $sent } as { $answered }, { $count } times, sending.
    }
# The same, without the count, when the row would pass 40 characters.
cw-progress-confused-copy-short = Confused: { $sent } as { $answered }, copying.
cw-progress-confused-send-short = Confused: { $sent } as { $answered }, sending.
cw-progress-today =
    { $minutes ->
        [one] Today: { $minutes } minute.
       *[other] Today: { $minutes } minutes.
    }
# Said once a run, when the code tree first opens.
cw-tree-map = A map to explore. Learn by sound with the drills.

## The Morse key comfort check (beta 7). $step is one of the step
## messages below; $what is one of the cw-comfort-what names.
cw-comfort-open = Comfort check. { $step } Escape leaves, nothing changed.
cw-comfort-step-dits = Send one dit, ten times. Pause between.
cw-comfort-step-dahs = Send one dah, ten times. Pause between.
cw-comfort-step-short = Send ten short presses. Pause between.
cw-comfort-step-long = Send ten long presses, as dahs. Pause between.
cw-comfort-row-dits = Step 1 of 2: ten dits
cw-comfort-row-dahs = Step 2 of 2: ten dahs
cw-comfort-row-short = Step 1 of 2: ten short presses
cw-comfort-row-long = Step 2 of 2: ten long presses
cw-comfort-row-count = Presses so far: { $count }
cw-comfort-row-next = Enter: next step now
cw-comfort-row-finish = Enter: finish and read the results
cw-comfort-row-leave = Enter: leave, nothing changed
# Said once a step, at five presses.
cw-comfort-count =
    { $count ->
        [one] { $count } press.
       *[other] { $count } presses.
    }
cw-comfort-keying-failed = Keying did not start. No comfort check.
cw-comfort-keying-off = Keying turned off. Comfort check closed.
cw-comfort-left = Comfort check left. Nothing changed.
cw-comfort-closed = Comfort check closed.
cw-comfort-closed-nothing = Comfort check closed. Nothing changed.
cw-comfort-done =
    { $count ->
        [0] Results ready. No change suggested.
        [one] Results ready. 1 suggestion.
       *[other] Results ready. { $count } suggestions.
    }
cw-comfort-what-dits = Dits
cw-comfort-what-dahs = Dahs
cw-comfort-what-short = Short presses
cw-comfort-what-long = Long presses
cw-comfort-too-few = { $what }: not enough to measure.
cw-comfort-uneven = { $what }: too uneven to read.
cw-comfort-times = { $what }: { $typical } milliseconds typical. Shortest { $shortest }.
cw-comfort-instant = { $what }: instant. The key sends press and release together.
cw-comfort-paddles-only = Works as paddles, not as a straight key.
cw-comfort-no-key = No Morse key is set up. Use Set up a Morse key first.
cw-comfort-one-each = { $what }: one element for each press. Good.
cw-comfort-overran = { $what }: { $n } of { $count } presses sent 2 or more.
cw-comfort-dit-length = Dit length: { $ms } milliseconds. About { $wpm } words per minute.
cw-comfort-dah-ratio = Dah length: { $ratio } times a dit.
cw-comfort-bounce = Bounce: up to { $ms } milliseconds.
cw-comfort-no-bounce = Bounce: none seen.
cw-comfort-none-suggested = No change suggested.
cw-comfort-offer-speed = Keying at { $value } words per minute. Now { $now }. Enter sets it.
cw-comfort-offer-pause = Repeat pause to { $value } milliseconds. Now { $now }. Enter sets it.
cw-comfort-offer-dah = Dah length to { $value } dits. Now { $now }. Enter sets it.
cw-comfort-offer-filter = Contact filter to { $value } milliseconds. Now { $now }. Enter sets it.
# A change in words, inside the rows below.
cw-comfort-change-speed = keying speed { $value } words per minute
cw-comfort-change-pause = repeat pause { $value } milliseconds
cw-comfort-change-dah = dah length { $value } dits
cw-comfort-change-filter = contact filter { $value } milliseconds
cw-comfort-row-set = Set: { $change }.
cw-comfort-already-set = Already set: { $change }.
cw-comfort-row-all =
    { $count ->
        [one] Apply all: 1 change. { $changes }. Enter sets it.
       *[other] Apply all: { $count } changes. { $changes }. Enter sets them.
    }
cw-comfort-row-all-done = Apply all: nothing left to set
cw-comfort-row-close = Enter: close the comfort check
## "Press any key" in the key setup (beta 7). $key is a key's name in
## words: "Left Control", "Volume up", "F13".
cw-setup-any-row-dit = Enter: press any key for the dit
cw-setup-any-row-dah = Enter: press any key for the dah
cw-setup-any-row-listening = Listening for a key. Escape stops
cw-setup-any-row-uses-dit = Enter uses { $key } as the dit
cw-setup-any-row-uses-dah = Enter uses { $key } as the dah
# $warning is one of the cw-setup-any-warn messages, kept on the row.
cw-setup-any-row-uses-dit-warn = Enter uses { $key } as the dit. { $warning }
cw-setup-any-row-uses-dah-warn = Enter uses { $key } as the dah. { $warning }
cw-setup-any-press-dit = Press the key for the dit. Escape stops.
cw-setup-any-press-dah = Press the key for the dah. Escape stops.
cw-setup-any-heard = Heard { $key }. Enter uses it.
# $warning is one of the cw-setup-any-warn messages.
cw-setup-any-heard-warn = Heard { $key }. { $warning } Enter uses it.
cw-setup-any-warn-volume = It also changes the volume.
cw-setup-any-warn-media = It also controls what is playing.
cw-setup-any-warn-print-screen = It may also capture the screen.
cw-setup-any-warn-control = It also stops a screen reader speaking.
cw-setup-any-confirm = Heard { $key }, which lists use too. Press it again to use it, or press another key.
cw-setup-any-refused = { $key } cannot be a Morse key. Press another, or Escape.
cw-setup-any-unknown = No name for that key, so it cannot key. Press another, or Escape.
cw-setup-any-stopped = Stopped listening. No key chosen.
# After a Morse key is saved in the setup.
cw-setup-comfort-hint = Next, try Morse key comfort check. It fits keying to your hand, in Tools, Morse code.

# Tap keying (beta 8): keys that send press and release together.
cw-tap-dropped =
    { $count ->
        [one] Tap queue full. 1 press dropped.
       *[other] Tap queue full. { $count } presses dropped.
    }
cw-tap-hold-suits = Hold keying may suit this key.
cw-tap-terminal-only = Only tap keys key here: this terminal sends no key releases. Use mouse buttons or a MIDI key for the others.
cw-setup-any-warn-arrows = It no longer moves while keying is on. Lists and text stay put. { $key } turns keying off.
cw-setup-any-warn-pages = It no longer pages while keying is on. The code tree's Zoom buttons still zoom. { $key } turns keying off.
cw-setup-tap-ask = Tap keying. Does this key send press and release together, as many page turners do? The next rows answer.
cw-setup-tap-row-check = Check it for me
cw-setup-tap-row-checking = Checking: one press at a time
cw-setup-tap-row-yes = Yes, use tap keying: Enter saves
cw-setup-tap-row-no = No: Enter saves as held keys
cw-setup-tap-check-press = Press the key { $count } times. One press at a time.
cw-setup-tap-found-instant = Instant. Tap keying is turned on.
cw-setup-tap-found-holds = Key reports holds. Hold keying kept.
cw-setup-tap-straight-refused = Refused: a straight key cannot tap.
cw-setup-saved-tap-keys = Saved: tap keys. Dit { $dit }, dah { $dah }.
cw-comfort-offer-tap-dit = Turn on tap keying for this key. The dit key; Enter sets it.
cw-comfort-offer-tap-dah = Turn on tap keying for this key. The dah key; Enter sets it.
cw-comfort-change-tap-dit = tap keying for the dit key
cw-comfort-change-tap-dah = tap keying for the dah key
