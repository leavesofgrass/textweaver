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
cw-practice-koch-start = Koch lesson { $lesson } of 40, { $count } characters, newest { $new }.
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
cw-practice-progress = Koch lesson { $lesson } of 40, newest { $new }. { $recent }
cw-practice-recent = Latest rounds: { $scores } percent.
cw-practice-no-rounds = No rounds yet.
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
cw-keying-ended = CW keying off, because edit mode ended.
cw-keying-needs-edit = CW keying types in edit mode. Turn on edit mode first, with { $key }.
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
cw-practice-weak-copy = Missed most when copying: { $chars }.
cw-practice-weak-send = Missed most when sending: { $chars }.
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
cw-tree-editing = { $name } code. { $count } elements.
cw-tree-all = All { $count } codes shown.
cw-tree-lesson = Lesson { $lesson } of 40: { $count } characters shown.
cw-tree-no-sound = No tone for the tree. Words only.
cw-tree-legend = Dotted line: dit. Solid line: dah.
cw-tree-drawing = Morse code tree, drawing
cw-tree-branch-dit = Dit branch from { $name }.
cw-tree-branch-dah = Dah branch from { $name }.

## Beta 7: a command whose feature is not built yet. $name is the
## command's name.
cw-not-built-yet = Not built yet: { $name }. It comes in a later step of this version.
