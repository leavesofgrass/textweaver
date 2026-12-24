# Troubleshooting

This guide addresses cases in which textweaver does not behave as expected: no speech, the wrong voice, a highlight out of step, a file that will not open, and other common problems. It also describes the log file, the diagnostic tools, and how to report a bug. It is meant for anyone using textweaver and for anyone helping them.

Each problem is a heading that names the symptom, followed by the steps to try, in order.

## Tools for finding out what is wrong

### The log file

The terminal reader and the textweaver app write warnings and errors to a log file, `textweaver.log`, in the state folder. The state folder is `state` inside the data folder; the [library guide](library.md) gives its location on each system. With `TEXTWEAVER_HOME` or `--home`, it is `data\state` under that folder.

The log is written by the reader (`tw` or `tw FILE`), `tw open`, and `tw serve`. Other `tw` commands print their errors in the terminal instead.

The log is kept small. When it reaches 1 MB it is renamed `textweaver.log.1` and a new log begins; three older logs are retained, with `textweaver.log.1` the newest and `textweaver.log.3` the oldest.

To log more, start the reader with `--log` and a level:

```bash
tw --log debug essay.md
```

The levels, from least to most: `off`, `error`, `warn` (the default), `info`, `debug`, and `trace`. `--log` alone means `debug`. `--log off` writes no log.

The level can also be set with the `TEXTWEAVER_LOG` environment variable; `--log` takes precedence when both are given, and `tw serve` reads only the variable. An unknown level is announced when the reader starts: "Unknown log level", the name, then "Use off, error, warn, info, debug, or trace."

The log records messages about textweaver itself, such as a position that could not be saved or a state file that was set aside. It never contains the text of your documents.

### tw backends and tw voices

To see which speech engines textweaver found, and which one it chooses:

```bash
tw backends
```

To list the voices of the chosen engine:

```bash
tw voices
```

To list the voices of one engine, name it:

```bash
tw voices --backend sapi
```

To hear a test sentence:

```bash
tw speak "Testing one two three."
```

These three commands read your `settings.toml`, as the reader does, and therefore use your engine and voice. To see their behavior with the default settings, point them at an empty folder with `--home`. The [speech guide](speech.md) explains their output.

### The doctor and speech-check scripts

The `scripts` folder has two checking scripts. The [scripts guide](../scripts/README.md) describes every option.

The doctor writes a single plain-text report suitable for a bug report. It covers your system, your terminal, the screen reader if one is running, where textweaver and the app are installed, `tw backends`, the optional components with one line such as "Components: 3 of 12 installed", text recognition, whether the 32-bit engine host and the dictionaries sit beside the programs, and the optional tools. It reads no file contents and lists only the names of `TEXTWEAVER_` variables that are set. On Windows:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\doctor.ps1 -Out doctor.txt
```

On macOS and Linux:

```bash
scripts/doctor.sh --out doctor.txt
```

The speech check reports on speech alone: `tw backends`, the first voices of each engine, `tw eloquence`, and on Linux the state of espeak-ng, Speech Dispatcher, and the sound server. Nothing is spoken unless you add `--speak` (`-Speak` in PowerShell). On Windows:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\speech-check.ps1
```

On macOS and Linux:

```bash
scripts/speech-check.sh
```

## Common problems

### No speech at all

1. Look at the title line, whose last part names the speech engine. If it says `silent`, textweaver was started with `--no-speech`, or no engine could start.
2. Read the status line when textweaver starts. "Speech engine X is not available; using Y." means the engine you asked for was not found. "Speaking with Y: X could not start." means an engine was found but failed and textweaver moved to the next one; the log gives the reason. textweaver is silent only when every engine on the computer has failed, and it then says which ones.
3. Run `tw backends`, which lists the engines that can run on your system; an engine marked "Not installed" was not found, and if only `null` is available, textweaver found no engine. On Windows, check that `textweaver-host-x86.exe` is next to the programs (see [A voice or engine is missing](#a-voice-or-engine-is-missing)). On Linux, install espeak-ng or Speech Dispatcher, or use the install script, which does.
4. Check the volume: press **F7** a few times, and "Full volume." confirms it is at the maximum. Check the system volume as well.
5. Run `tw speak "Hello"`. If that speaks but the reader does not, check `[speech] backend` in `settings.toml`, or start with `--backend` and an engine id.
6. Start with `--log debug`, try again, and read `textweaver.log`.

### The app does not open, or it is blank

1. Start it from a terminal, so that any error appears there, and write a log: `textweaver --log-file gui.log`. Started from a shortcut or File Explorer, a startup error is shown in a message box instead.
2. Try another graphics interface for one run: `textweaver --graphics vulkan`. The alternatives are `dx12` (Windows), `metal` (macOS), and `gl`. To keep the one that works, set Graphics in Settings, Toolbars and panels, or `graphics = "vulkan"` under `[gui]` in `settings.toml`.
3. Attach `gui.log` to a bug report; see [Report a bug](#report-a-bug).

### Your screen reader does not read the app's messages

1. Open Settings (Ctrl+,), choose the section Accessibility and announcements, and change Announcements. The choices are a live region (the default) and UI Automation notifications (Windows only), and the change applies from the next start. To try the other for a single run, start with `--announce uia` or `--announce live`.
2. Check the accessibility mode, which **Alt+Shift+A** changes. In screen reader mode textweaver itself is silent and your screen reader reads its messages.
3. NVDA announces a button's shortcut key only when its setting for reporting object shortcut keys (Object Presentation) is on.

### The file chooser does not open

On Linux, the app's Open dialog requires the XDG desktop portal. When the dialog cannot open, textweaver says so and shows a one-line prompt for the path instead. **Ctrl+Shift+G** opens the same prompt at any time, and Tab completes the path.

### textweaver and your screen reader talk at once

By default textweaver speaks for itself. When a screen reader is also running, choose which of them speaks:

1. Press **Alt+Shift+A** to cycle the accessibility mode through self-voicing, hybrid, and screen reader. In the textweaver app it switches between "textweaver reads aloud" and "my screen reader reads". The new mode is announced and saved.
2. In **hybrid** mode your screen reader handles messages, typing echo, and cursor moves, while textweaver reads documents aloud. **Screen reader** mode silences textweaver entirely.
3. To try a mode for one run, start with `--mode hybrid` or `--mode screen-reader`; `--no-speech` is equivalent to screen reader mode.

On its first run with a screen reader, textweaver starts in hybrid mode and says so once; it does not ask. [Using textweaver with a screen reader](screen-readers.md) explains the modes and the screen reader settings that help.

### The wrong voice speaks

1. Press **Alt+V** in the terminal reader, or **Ctrl+Alt+V** in the app (**Cmd+Option+V** on macOS), and choose the voice. The voice in use is marked "current", and your choice is saved.
2. Check `[speech] voice` in `settings.toml`. A voice name that matches nothing leaves the engine's default voice in use.
3. When no voice is chosen, `[speech] prefer_voice` (default `"eloquence"`) selects a voice whose name contains that text. Set it to part of the name you want, or to `""`.
4. Check the engine, since your voice may belong to another one (for example, `tw voices --backend sapi`), and set `[speech] backend` to that engine.

### The highlight runs ahead of or behind the voice

1. Check which engine you use. With Eloquence and DECtalk the highlight is exact; with SAPI, eSpeak NG inside textweaver, and avspeech it follows the reported word times plus a delay for the sound card.
2. For those engines, adjust the delay in `settings.toml`: raise it if the highlight is early and lower it if the highlight is late. The default is 120 milliseconds:

   ```toml
   [speech]
   latency_offset_ms = 180
   ```

3. If textweaver said "Word highlight estimated: this voice reports no words.", the highlight is an estimate based on the rate. Adjust it with `[highlight] speed`, from 0.5 (slower) to 1.5 (faster).
4. `[highlight] lead_words` shifts the drawn highlight by whole words. The default, 1, is the word you hear.

The [speech guide](speech.md) explains how each engine is highlighted.

### Eloquence is not found

1. Run `tw eloquence`, which lists every Eloquence it found, the one it uses, and what to do if there is none.
2. textweaver does not include Eloquence. The [Eloquence guide](eloquence.md) explains how to obtain a licensed copy for Windows, macOS, and Linux.
3. textweaver uses Code Factory's Eloquence for Windows only after you declare that you own it: set `TEXTWEAVER_ECI_CODE_FACTORY` to 1, or `[speech.eci] code_factory = true`.
4. If your Eloquence is installed in an unusual location, name its library with `TEXTWEAVER_ECI_LIBRARY`, or `[speech.eci] library`.
5. Eloquence runs in an engine host: a copy of `textweaver` started in its hidden `--engine-host` mode for a 64-bit library, and `textweaver-host-x86.exe` for a 32-bit one. The 32-bit host must be in the same folder as `textweaver` and `tw`.

### A voice or engine is missing

Eloquence, SAPI voices, DECtalk, and (on Windows) eSpeak NG run in separate processes called engine hosts. A 64-bit engine runs in a copy of `textweaver` started in its hidden `--engine-host` mode; a 32-bit engine runs in the single 32-bit host, `textweaver-host-x86.exe`.

1. Check that `textweaver-host-x86.exe` and the `ibmtts-dictionaries` folder are in the same folder as `textweaver.exe` and `tw.exe`. If you copied only the programs somewhere else, copy those too. The doctor script checks this.
2. A 32-bit SAPI voice (such as older VW or eSpeak SAPI voices) requires `textweaver-host-x86.exe`; without it, 32-bit voices are not listed.
3. If a program other than textweaver's own should run the hosts (an older separate host, for example), name it with `TEXTWEAVER_SAPI_HOST`, `TEXTWEAVER_SAPI_HOST_X86`, `TEXTWEAVER_ECI_HOST`, or `TEXTWEAVER_DECTALK_HOST`. The [speech guide](speech.md) lists them.
4. OneCore voices (Microsoft Mark, David, Zira) are listed only when `[speech.sapi] onecore` is `true`, the default.

### Windows says "Windows protected your PC", or macOS will not open the program

The programs are not code-signed.

- **Windows SmartScreen** may warn the first time you run a downloaded program. Choose "More info", then "Run anyway". A program started from a terminal usually shows no warning.
- **macOS Gatekeeper** blocks the first run of a download that Apple has not notarized. Remove the quarantine flag once, in the extracted folder:

  ```bash
  xattr -dr com.apple.quarantine .
  ```

The [install guide](install.md) has the details.

### An antivirus program flags textweaver

Some antivirus programs flag a textweaver program, such as `tw.exe` or `textweaver-host-x86.exe`, with a heuristic detection: a name that starts with `Gen:Heur`, `Heur`, or `HEUR`, or says "suspicious" or "generic". A heuristic detection means only that the program looks unusual to the scanner, not that it matched known malware. Small unsigned programs that start other copies of themselves and communicate with them over pipes, as textweaver's engine hosts do, are a common cause. Since 0.1.0-beta.3 the package ships fewer such programs: the separate host for each engine is gone, and the one host left is the 32-bit host. <!-- history -->

1. Confirm that your copy is genuine by comparing the package's checksum with `SHA256SUMS.txt` from the release page (see [Checking a download](install.md#checking-a-download)). If they match, the files are those the release published.
2. Report the false positive to your antivirus vendor. Most vendors provide a web form for this (search the vendor's site for "false positive" or "submit a sample"). Give the file name, the detection name, the textweaver version, and the place you downloaded it.
3. Until the detection is cleared, ask whoever administers the computer to allow the textweaver folder in the antivirus program; on a work computer that is your IT department. Do not turn the antivirus off.

If the flagged file is `textweaver-host-x86.exe`, textweaver still works without it, except for 32-bit engines and voices. If it is `textweaver.exe`, textweaver does not start at all, and `tw.exe` cannot start it; the engines that run in a host stop too, because the host is a copy of that file. If it is `tw.exe`, only the terminal reader and the commands are blocked; the app still starts.

### On macOS, tw speak with avspeech says nothing

The `avspeech` engine depends on the program's main thread to keep feeding it work. The terminal reader does this, so reading with `avspeech` works there; `tw speak` does not, so with `--backend avspeech` it waits and then reports an error beginning "AVSpeechSynthesizer produced no audio".

- For `tw speak`, use `--backend nsspeech`.
- Or write the speech to a file with `--out`.

This conclusion comes from reading the code; it has not yet been tested on a real Mac.

### A key does nothing

1. Your terminal may not send that key. Terminals cannot send `Ctrl+H`, `Ctrl+I`, `Ctrl+M`, `Ctrl+J`, `Ctrl+Shift` with a letter, or `Ctrl` with digits and most punctuation, and some terminal programs reserve **F10**, **F11**, **Shift+Up**, and **Shift+Down** for themselves. The "Terminal notes" in the [keyboard reference](keyboard.md) list them.
2. Use the command's other key, if it has one. Chapters, for example, also move with **Alt+PageDown** and **Alt+PageUp**.
3. Run the command from the command palette: press **F2** and type its name.
4. Single-key shortcuts may be off. Press **F9**; you hear "Single-key shortcuts on."
5. Your screen reader may take the key first. See [Using textweaver with a screen reader](screen-readers.md).
6. Assign the command a key your terminal can send, in `keymap.toml`; textweaver warns about keys a terminal cannot send.

### The colors are hard to read

1. Press **F5** to switch to the next color theme; the title line and status line change immediately.
2. Pick a theme for one run with `--theme`, for example `--theme high-contrast`. `tw --help` lists the themes.
3. Turn color off by setting the `NO_COLOR` environment variable to `1`. textweaver still marks the highlight, the selection, and the cursor with bold, underline, or reverse video, never with color alone.
4. If colors look wrong, your terminal may be reporting its color support incorrectly. Set `TEXTWEAVER_COLOR` to `truecolor`, `256`, `16`, or `none`; it takes precedence over `NO_COLOR`.

The [themes guide](themes.md) explains themes and how to make your own.

### A PDF reads in the wrong order, or says it has no text

1. A scanned PDF is an image of its pages, and textweaver recovers the text by optical character recognition (OCR). If the document reads as a single sentence beginning "This PDF has no text layer", no recognition engine could run, and the sentence gives the reason. Run `tw ocr status` to see which engines are ready, and `tw ocr download` to fetch the English models (it asks first); other languages need Tesseract. See [Scanned pages](converting.md#scanned-pages-ocr).
2. textweaver reconstructs each page's reading order: columns from left to right, each column from top to bottom, omitting running heads and page numbers. Unusual layouts can defeat this, such as three-column magazines, tables without aligned columns, or lists whose bullets are pictures. Tagged PDFs, such as those saved from Word with accessibility tags, read most reliably.
3. To look at the text textweaver got, print it:

   ```bash
   tw text paper.pdf
   ```

4. A password-protected PDF is refused; remove the password in a PDF program first.

### "is not a text file"

textweaver refuses a file that is not text, such as a program, an audio file, or an old Word `.doc`, and the message says what the file appears to be. RTF, OpenDocument text, LaTeX, email, and saved web pages open directly, and PNG and JPEG pictures are read by recognizing their text.

1. Check that you opened the file you meant.
2. For an old Word `.doc`, Excel `.xls`, or PowerPoint `.ppt` file, you hear "old Office format; save it as .docx, then open that." Open it in Word or LibreOffice, save it in a newer format such as `.docx`, and open that.
3. For a RAR archive, you hear "it is a RAR archive, which does not open". Extract it first, or repack it as ZIP or 7z, which open directly.
4. For a Textile, DocBook, or similar file, convert it to Markdown with Pandoc and open the result. LaTeX, Org, and reStructuredText open directly.

   ```bash
   tw convert report.textile --to md
   ```

The [converting guide](converting.md) explains `tw convert`.

### "Could not open" a document that has the right file name ending

A file can carry the right extension (`.odt`, `.rtf`, `.tex`, `.eml`, or `.mhtml`) and still be unreadable, for example a `.eml` that is really an export log, or a `.tex` file saved with the wrong encoding. textweaver names the kind of file it expected and says that the file may be damaged, plainly and without an operating system error code:

- "Could not open notes.odt: it is not a readable OpenDocument text file; it may be damaged."
- "Could not open report.tex: it is not a readable LaTeX file; it may be damaged."
- "Could not open message.eml: it is not a readable email message; it may be damaged."
- "Could not open page.mhtml: it is not a readable web archive; it may be damaged."

1. Open the file in the program that made it (Word, your mail program, your browser's "Save page as") and save it again.
2. For LaTeX, check that the file is plain text saved as UTF-8, not a binary format such as a compiled `.pdf` renamed to `.tex`.
3. If the file opens correctly elsewhere, the file itself is sound and the case is worth reporting; see [Report a bug](#report-a-bug).

### Bookmarks and notes for one document are gone, and there is a .bak file

When a document's state file cannot be read, for example after a sync conflict or a hand edit, textweaver does not overwrite it. It renames `<key>.json` to `<key>.corrupt-<time>.bak` in the state folder, where the time is in seconds since 1970, and the document starts with no saved place or marks. The event is recorded in the log but not announced.

1. Look in the state folder for the `.corrupt-` file. The log names it.
2. The file is JSON; open it in a text editor. Often a single missing comma or bracket is the cause.
3. Close textweaver, repair the file, and rename it back to `<key>.json`: the same name, with `.corrupt-`, the time, and `.bak` replaced by `.json`. If textweaver has already written a new `<key>.json` for that document, move that one away first.

A corrupt `settings.toml` is handled the same way: textweaver uses the default settings and says so: "Settings file was unreadable and has been reset to defaults", the reason, and where the backup was saved (`settings.toml.corrupt-<date>-<time>.bak`). One invalid value affects only that value; textweaver says "Some settings were invalid and use their defaults:" and names each one.

### Your place moved after the file changed elsewhere

When a document changes in another program (Obsidian, `git pull`, another editor), textweaver finds your place, bookmarks, notes, and highlights again from the text they were on, and says once what moved: "The file changed;" then what was moved to match, and what could not be found.

1. A mark that could not be found is flagged as not found and placed at the same proportional position in the document; its passage was rewritten or deleted.
2. Check the mark's list (**Shift+M** for bookmarks, **Shift+A** for notes) and move or delete it.

[Bookmarks, notes, and highlights](notes.md#when-the-file-changes-in-another-program) explains how marks are found again.

### Quitting says "Still saving"

Saving, positions, and notes are written in the background. If the disk is slow, a network drive for example, quitting waits up to ten seconds for the writing to finish and says "Still saving. Please wait." Let it finish; your work is being written.

### Sync folder missing

The status line says "Sync: folder missing, saving here", and Sync status (Shift+F5) reports the same: the sync folder chosen in Set up sync is not present. This is often expected, for example when a USB stick is unplugged or you are away from the network that hosts the folder.

1. Nothing is lost. Your places, notes, highlights, and bookmarks are saved on this computer as usual.
2. Plug the stick back in, or reconnect. textweaver rediscovers the folder by itself and sends what changed, with no restart needed. Tools, Sync, Sync now sends everything at once.
3. If the folder was moved or renamed, choose it again with Tools, Sync, Set up sync, or set `[sync] folder` in `settings.toml`.
4. If the folder is there but the status stays the same, check that the drive letter or mount point is the same as when you set sync up.

### Sync: newer format, read only

The status line says "Sync: newer format, read only": a newer textweaver on another computer wrote the sync folder in a format that this version does not know. This computer still reads what it can and writes nothing to the folder, so it cannot damage what the newer version wrote. Your changes here are saved on this computer but not sent.

1. Update textweaver on this computer to the version your other computers use. Sync then resumes by itself and sends what you did here.
2. Until then, "Continue reading", library search, and the statistics still use what this computer can read from the folder.
3. The same message appears when the folder's `textweaver-sync/format.json` is damaged. If every computer runs the same version, inspect that file: it should hold only the format number, such as `{"format": 1}`. Do not delete the folder, because the other computers' data is in it.

A single damaged file is a different case: the status says "Sync: 1 damaged file skipped", usually because a sync service had not finished copying the file. It is retried at the next change. See [Syncing between computers](sync.md#problems).

### Importing settings fails

`tw settings import` checks everything before it writes anything. If anything is wrong, nothing changes.

1. Try a dry run first. It shows each change, or each problem:

   ```bash
   tw settings import my-settings.json --dry-run
   ```

2. Each problem names its place in the file, such as `settings.speech.rate: 5000 is outside 50 to 900 words per minute`. Fix those values and try again.
3. "This is a star settings file" means the file is star's `settings.json`. Use `tw migrate-star` instead; see the [library guide](library.md).
4. A file from a newer textweaver is refused: "This file was exported by a newer textweaver". Update textweaver, or export again with fewer settings (`--changed-only`).
5. "Your current settings file ... cannot be read" means your own `settings.toml` is damaged. Fix or move it away, then import.
6. Close the reader before importing from the command line. Otherwise it may save its own settings over the imported ones.

The [settings guide](settings.md) explains import and export.

### An update does not install

1. "Update refused: checksum does not match. Nothing changed." means the download was damaged or altered in transit, and nothing was installed. Check for updates again to download it afresh.
2. "Not updated: this copy is not from a release package." means this copy was built from source or installed by a system package manager; update it the way you installed it.
3. On Windows an update installs when textweaver closes. If nothing seems to happen, close every textweaver window and wait a moment. Neither `tw update` nor the app touches your settings and notes.
4. If textweaver cannot reach GitHub, the daily check says nothing and tries again the next day. Help, Check for updates gives the reason, and `tw update --check` in a terminal gives the same answer in words.

[Updates](updates.md) explains each step.

### A component will not download

1. Run `tw components list` to see what is installed and what each component is for.
2. A download that stops resumes from where it stopped the next time. "Not installed: a file did not match" means the file was damaged or is not the pinned one; fetch it again, or check your own components source.
3. Behind a firewall, or offline, install the component from a zip file or a folder instead (`tw components install ID PATH`), or set a mirror. [Optional components](components.md) has the steps.
4. Where a helper program has no build for your computer (liblouis on Linux and macOS, ffmpeg on macOS), the message names the command that installs it from your system's packages.

### Speech Dispatcher does not work in a container or over SSH

The `speechd` engine communicates with the Speech Dispatcher server through a socket.

1. textweaver looks for the socket in the places Speech Dispatcher's own programs do: `SPEECHD_ADDRESS` if set, else in `XDG_RUNTIME_DIR`, else, where there is none (a container, or a session without a login manager), in `~/.cache/speech-dispatcher/`.
2. If nothing answers, textweaver starts the server itself and tries for five seconds. Check that `speech-dispatcher` is installed and that `spd-say hello` works in the same shell.
3. A container has no sound device of its own. Route its sound to the host, as the [Docker guide](dev/docker.md) describes, or test speech without a device: `TEXTWEAVER_ESPEAK_OUTPUT=virtual` makes eSpeak NG keep real timing without playing anything.
4. Run `scripts/speech-check.sh`. On Linux it reports on Speech Dispatcher, the sound server, and the session.

### Speech stops in the middle, or you hear "Speech restarted"

textweaver restarts an engine that crashes, or that plays nothing for 12 seconds, and reads on from the last word, announcing "Speech restarted:", the reason, and "Reading on from the last word." If the failure recurs at once, reading stops with a message ending "Check the audio device".

1. Check that the sound device is connected and not in use by another program.
2. Read the log for the reason.
3. Try another engine with `--backend` to determine whether the engine or the device is at fault.
4. If you chose a device in Settings, under Voice and speech, Output device, the list shows it as "not connected" when it is not; speech then plays on the default. `tw backends --devices` says the same in its last line.

### Speech plays on the wrong device

Speech plays on the system's default sound device. When a headset or other device disappears, textweaver moves speech to the current default immediately. To keep speech on one device, choose it from the Output device list in Settings, under Voice and speech; `tw backends --devices` lists the same devices with their ids. The [speech guide](speech.md#choose-the-sound-device) has the steps. eSpeak NG, Speech Dispatcher, and the Apple voices always play on the default; choose the device in the system's own sound settings for them.

If you hear "Speech stopped working", textweaver restarts speech once on its own. If it fails again, press **Shift+F8** (Restart speech), or restart textweaver.

### Morse code keying or practice does not work

If no Morse code menu, command or setting is shown at all, turn on Morse code features, in Settings under Voice and speech. It is off for a new reader. A Morse command run while it is off says "Morse code features are off. Turn on Morse code features in Settings, Voice and speech." See [Turn Morse code features on](cw.md#turn-morse-code-features-on).

1. Run `tw cw ports`: it lists the MIDI inputs textweaver can see. If your adapter is missing, pair or connect it first. A Bluetooth LE adapter such as the TinyMIDI needs to be paired again after you change its mode.
2. Run `tw cw monitor` and key. It prints what the adapter sends, in words, so you can compare the note numbers with the CW dit, dah, and straight key MIDI note settings. See [Record what a key adapter sends](cw.md#record-what-a-key-adapter-sends-tw-cw-monitor).
3. Turn keying on with Alt+Shift+F11 (Option+Shift+F11 on a Mac). Keying needs no edit mode, and it stays on until you turn it off. The command "Set up a Morse key" in Tools, Morse code, and in the command palette walks you through choosing an input and learning the dit and the dah.
4. If you hear no sidetone, the speech engine is one that plays no audio of its own, or a screen reader is speaking for textweaver. Use your adapter's own sidetone then, or turn off CW sidetone. See also "No sidetone after the sound device changes", below.

### A page turner does not key

1. If the page turner changes the volume, it is in its volume key mode, and the system keeps those keys. Switch it to its arrow key or page key mode; how depends on the device.
2. Run Set up a Morse key and press a button. When it asks about tap keying, choose "Check it for me". A device that sends press and release together needs tap keying ([Tap keying](cw.md#tap-keying-keys-that-send-press-and-release-together)).
3. If letters break apart or run together, change CW tap letter pause in Settings, under Morse code: tap keying.
4. Tap keying is not iambic, and in testing one page turner was slow to respond. A MIDI adapter is the most responsive way to key.

### The Morse key adapter is not found

1. Run `tw cw ports`. If the adapter is not in the list, connect or pair it first; the system lists only what is connected. In Set up a Morse key, a saved input that is not connected says "Not connected. Connect it and it is listed here:" and its name, and it is found again when it is connected.
2. A Bluetooth LE adapter needs to be paired again after you change its mode, since the computer remembers the mode it saw first.
3. With the setting CW MIDI input on automatic, textweaver listens to a known adapter if one is connected, and otherwise to every input. Choose the input by name in Settings, under Morse code: keys, to make it listen to that one.

### Keying says "invalid port" or "Will not open"

The system lists the input but refuses to open it. textweaver tries for up to 60 seconds, then says "Cannot open" and the name, and that it is listed but the system will not open it. In Set up a Morse key the row says "Will not open" and the message says to unplug it and plug it in again.

1. Check that the adapter is switched on and in range.
2. Unplug it and plug it in again, or switch it off and on.
3. Turn keying off and on with Alt+Shift+F11.
4. Close any other program that may be using the input.

### The wrong MIDI input is listening

1. Run `tw cw ports`: it lists every input and says which of them keying listens to.
2. With CW MIDI input on automatic and several inputs connected, textweaver listens to all of them until a known adapter connects, and then closes the others ("Key adapter connected. Other MIDI inputs closed:" and a count). Choose the input you want in Settings, under Morse code: keys, or in Set up a Morse key.
3. If two inputs share one name and the system gives them no identity, they are opened together or not at all; textweaver cannot choose one of them. If it says "2 MIDI inputs match NAME. Choose one in Settings, under Morse code." it has opened none of them. See [Known limits](known-limits.md#morse-code-keying).

### A Bluetooth MIDI input is slow to answer

A Bluetooth adapter can take many seconds to answer when it opens. After 4 seconds textweaver says "No answer yet from" and the name, and that it is waiting up to 60 seconds. Check that the adapter is switched on and in range, and wait. If it does not answer, textweaver says it stopped waiting, and starts listening if the adapter answers later. In Set up a Morse key, a Bluetooth input is not tried until you press Enter on its row, and that try waits up to 20 seconds.

### No sidetone after the sound device changes

textweaver plays the sidetone on the Output device, the one speech plays on, and opens it again on the new device when the device changes or is unplugged. It says "Sidetone restarted: device changed." once it sounds again. If the device is not ready after 2 seconds it says "Sidetone silent: sound device not ready." and tries for 30 seconds. After that, it says "Sidetone off: sound device not ready in 30 seconds." Keying still types.

1. Check that the sound device is connected.
2. Turn keying off and on with Alt+Shift+F11, which tries again.
3. If the sidetone crackles or is late, turn off CW sidetone low delay in Settings, under Morse code, and turn keying off and on.
4. The sidetone plays only with a speech engine that plays its own audio. See [the sidetone](cw.md#following-along-the-status-line-rsvp-and-the-sidetone).

### Keying feels late with a keyboard adapter

A keyboard adapter, such as a VBand or a Bluetooth page turner that acts as a keyboard, sends its presses through the system's keyboard handling, and textweaver times each one when its window receives it. In testing, a MIDI key was more responsive. How much delay a keyboard adapter adds has not been measured.

1. If the adapter has a MIDI mode, switch it, pair it again, and run Set up a Morse key.
2. Run Morse key comfort check, in Tools, Morse code. It says what your key does and offers settings that fit; see [Check how the key fits your hand](cw.md#check-how-the-key-fits-your-hand).
3. Lower the keying speed with CW keying slower, and try a repeat pause or a longer dah; see [Making keying comfortable](cw.md#making-keying-comfortable).

### The keys do nothing in a terminal

The terminal reader judges whether your terminal reports key releases. A Morse key needs each release. The Windows console and terminals with the kitty keyboard protocol report them. If yours does not, textweaver says "Keys cannot key here: this terminal sends no real key releases. Use mouse buttons or a MIDI key."

1. Run `tw cw monitor --no-midi` and key. Its line beginning "Keys:" says whether the terminal reports releases.
2. A Control key alone gives no event in most terminals. Choose the bracket keys, or keys of your own, in Set up a Morse key.
3. Use a MIDI adapter, mouse buttons, or the graphical app, which always reports releases.

### Keyed text is spoken and not typed

When no place takes what you key, textweaver says it as the word keyed and "not typed", such as "cq not typed.", instead of dropping it.

1. In the document, turn on edit mode with Ctrl+E. In reading mode nothing takes keyed text.
2. If Where CW keying types is set to document, keyed text goes nowhere else; set it to everywhere.
3. A yes answer is never keyed: at a yes or no question key N for no, and press Y on the keyboard.
4. In Replace with, Live source and Check-in, the Enter code is refused with "Enter needs the keyboard here." Press Enter on the keyboard.
5. A practice answer ("Type what you heard", "Key what is shown" or "Key what you heard") takes text only: the Enter, Escape and palette codes do nothing there, and textweaver says "Enter and Escape codes are off here. Rest the key, or press Enter."

### The Morse practice commands are missing

The practice drills, Practice mode, Choose the Koch lesson, Practice progress and Morse code tree are not in Tools, Morse code, or in the command palette. They are hidden because the switch for the Morse code learning tools is off. It is off for a new user, and it is also off for someone who used only the Morse code tree before the switch existed, since the tree leaves no practice record that would turn it on.

1. Open Tools, then Morse code, and choose Morse learning tools. It says "Morse learning tools on. They are in Tools, Morse code." The menu then lists the drills and the other tools. The menu item says "not checked" while the tools are off.
2. Or press F2 and type the name of a hidden tool, such as "Koch", "practice" or "tree". While the tools are off the palette offers the switch, Morse learning tools, in its place, and Enter turns the tools on.
3. Or open Settings, go to Morse code: learning, and turn on its first row, Morse learning tools.
4. A key you bound to a hidden command says "Morse learning tools are off. Turn them on in Tools, Morse code." and does nothing else. Turn the tools on and the key works.
5. Set up a Morse key, Choose a Morse key input, CW keying and CW mouse keying never depend on the switch. If one of those is missing, the cause is something else; see the entries above.

See [Turn the learning tools on](cw.md#turn-the-learning-tools-on).

### Listening or echo practice does not start

Listening and echo practice need a speaking voice: the answer in listening, and the score in echo, are spoken. While CW is the speech engine textweaver refuses, and no round starts. It says "Listening needs a speaking voice. CW is the speech engine." or "Echo practice needs a speaking voice. CW is the speech engine."

1. Choose a speaking engine in Settings, under Voice and speech, then start the drill again.
2. Copying and sending practice work with CW as the speech engine. Sending and echo practice also need keying; see [Practice and keying](cw.md#practice-and-keying).

### Practice stops with "its prompt closed"

textweaver says "Practice stopped: its prompt closed." when the prompt of a practice round is no longer the one in front of you. The round ends at once, and keying that practice turned on is turned off again.

1. Something took the place of the prompt: another prompt, the command palette, or a list. Start the round again, and leave the prompt alone until the round ends. Escape stops a round on purpose and says "Practice stopped."
2. The command that turns keying on (Alt+Shift+F11) leaves the practice prompt during a copying round. Turn keying on before you start a copying round. A sending or echo round turns keying on for itself.
3. Your progress up to that point is kept, as far as the groups you had answered: the record of how each character went is saved, and the round's score and your Koch lesson are not. See [Progress](cw.md#progress).

Two other lines end a sending round: "Practice stopped: CW keying went off." when keying turned off during the round, and "Practice stopped: nothing keyed for 5 minutes." when the key was left alone.

### No tone for the tree

The Morse code tree says "No tone for the tree. Words only." when it has no CW engine to sound the codes with, or when the engine did not start within 5 seconds. The tree still works, in words. It says this once each time it opens.

1. Check that CW sound is on: Sound the code in the code tree, in Settings under Morse code: learning, is on by default. With it off the tree says nothing about tones.
2. The tones need a sound device that textweaver can open. Check the Output device in Voice and speech, as for [No sidetone after the sound device changes](#no-sidetone-after-the-sound-device-changes).
3. Close the tree and open it again. Each opening tries to start the CW engine that practice uses, when CW is not already your speech engine.
4. If your sound device is slow to open, wait a few seconds after opening before moving. A move made while the engine is still starting is said and not sounded.
5. Moves made with the Morse key are never sounded by the tree, since your own sidetone sounds them.

### The Braille view is empty or uncontracted

The Braille view is in the textweaver app, and in the terminal reader only in self-voicing mode; with a screen reader running in the terminal there is no row, by design. Contracted braille needs liblouis; without it the view shows uncontracted braille, and its caption says so. See [The Braille view](reading-aids.md#the-braille-view).

### The browser preview leaves something out

When you preview a document in your browser, textweaver leaves out its scripts and unsafe HTML, and says once for that document: "Raw HTML left out of the preview. Trusted folders are in Settings." This is on purpose: a script in a document someone else wrote could otherwise read the files beside it from the page served by your computer. Ordinary HTML such as `<b>` and `<details>` stays. For your own documents, add the folder to Trusted preview folders in Settings (`trusted_folders` in `[preview]`); folders inside it are trusted too. In a preview that follows your saves, a remote image does not load either, by design. Exports and `tw convert` are not affected. See [Privacy](privacy.md#the-browser-preview).

### A link to a file on another computer asks first

Following a link to a network share, such as `\\server\share\notes.md` or a `file://server/` address, asks "Open a file on another computer? y or n." and tells you your sign-in may be sent. On Windows even checking that the file exists sends the computer your sign-in, so textweaver asks before it looks. Answer **y** only for a computer you trust; anything else leaves the link alone. Opening such a path with the system's default program is refused with "Not opened: the file is on another computer."

### Your screen reader does not announce spelling errors in the app

The app marks misspelled words and Markdown lint problems in edit mode only, a moment after you stop typing, and only in documents up to a million characters.

1. In NVDA, open its Document Formatting settings (**NVDA+Control+D**) and turn on the check box for spelling errors. Names differ between versions. NVDA then reports a spelling error, or a grammar error for a lint problem, as you move over the word. This has not yet been checked by ear.
2. In JAWS, whether the app's spelling errors are announced is not confirmed. Search its Settings Center for "spelling".
3. Whatever the screen reader, **Alt+M** and **Alt+Shift+M** move to the next and previous misspelled word and say it, and **Ctrl+F8** and **Ctrl+Shift+F8** do the same for lint problems. A screen reader's own "next spelling error" command does not work in the app. See [Spelling marks and text direction in the app](screen-readers.md#spelling-marks-and-text-direction-in-the-app).

### A caption file reads as plain text

A SubRip (`.srt`) or WebVTT (`.vtt`) file that has no caption times, no line holding `-->`, opens as plain text, and the document warns "This file has no caption times, so it is read as plain text." Check that the file is a caption file and not, for example, a transcript saved with the wrong extension. Advanced SubStation Alpha (`.ass`) files are not read as captions. See [Captions as transcripts](reading.md#captions-as-transcripts).

### A live source or the broker does not work

Live documents have their own messages, and each one says what to do. [Connection messages](live-documents.md#connection-messages) lists them. The common cases:

1. **"Not authorized".** The user name or password is wrong. Run Forget live source password in Tools, Live documents, open the source, and type the password again.
2. **"Unreachable".** Check the host and the port, that the broker runs, and that Tailscale or your network is up. The reader keeps trying.
3. **A TLS failure.** A private certificate needs the encryption CA file, or Pinned key with the broker's pin. A join code needs the whole 16 characters; a character that cannot be in a code is named with its group.
4. **"Broker not started".** Start your broker (or `tw broker`) says why. "The port is in use by another program" means another broker or a second textweaver has the port: stop it, or set `live.broker.port`. With no accounts and no join code, nobody could sign in; add an account with `tw broker account add`, or turn the join code on.
5. **Readers cannot reach the broker.** By default it listens on this computer only. Set `live.broker.listen` (or `tw broker --listen`) to the Tailscale or network address, and allow textweaver when the firewall asks. On Windows, canceling that question blocks the program on every network without saying so; change the rule in Windows Defender Firewall.
6. **Readers who pinned the broker's key cannot connect.** A join code gives the session a key of its own. Turn `live.broker.join_code` off, or give those readers the new code.
7. **Join from a QR image finds nothing.** The clipboard must hold the image itself, not a file name; otherwise choose the image file. A blurred or partly hidden code is said in words; try a sharper or larger image. Over SSH the terminal reader reads the clipboard of the computer it runs on, so choose a file. An image of more than 40 million pixels, or a file over 64 MiB, is refused: "the image is too large to read a QR code from", or "The image file is too large." Crop the picture to the code, or save a smaller photo, and try again. A very large image can take a moment: textweaver says "Reading the QR image." once and stays usable.
8. **"Join code off: too many wrong codes."** After 200 wrong join codes in one broker session, the code turns off for everyone, so a guesser cannot go on; accounts still work. Start the broker again, which makes a new code, and give the new code to your readers. If the code reached anyone it should not have, start again with a fresh one as well.
9. **"Locked out: ADDRESS for 5 minutes, after too many failed logins."** Five wrong logins from one address (an IPv6 /64) within a minute lock that address out for five minutes. Wait, then sign in with the right password. If a reader on a shared network is locked out by someone else's guesses, the lockout ends by itself. One address may also hold only 8 connections still logging in and 16 logged in, and the broker refuses the rest in words.
10. **Nothing seems to arrive.** A quiet topic and a topic the account may not read look the same to a reader. After `quiet_hint_seconds` textweaver says so once; check the topic and the account's access.

## Book catalogs and position sync

These are in words in [If something goes wrong in Book catalogs](catalogs.md#if-something-goes-wrong) and [in Position sync](position-sync.md#if-something-goes-wrong).

## Report a bug

A good report allows someone else to reproduce the problem. Include:

1. What you did, what you expected, and what happened instead. Quote what textweaver said, from the status line.
2. textweaver's version. In the app or the terminal reader, choose About from the command palette (in the app, also from the Help menu): it says the version. From a command line:

   ```bash
   tw --version
   ```

3. The doctor report: run the doctor script with `--out doctor.txt` (or `-Out doctor.txt` in PowerShell), as shown above, and attach the file.
4. The log: start the reader with `--log debug`, reproduce the problem, quit, and attach `textweaver.log` from the state folder (`tw settings path` names it). For the app, start it with `--log-file gui.log` and attach that file.
5. If a document triggers the problem and you may share it, attach the document or a small excerpt that shows the problem.

Report bugs at the project's issue tracker: [github.com/leavesofgrass/textweaver/issues](https://github.com/leavesofgrass/textweaver/issues).

## See also

- [Using textweaver with a screen reader](screen-readers.md): keys, double speech, and terminals.
- [Speech engines and voices](speech.md): engines, voices, and every speech setting.
- [Installing textweaver](install.md): packages, SmartScreen, and Gatekeeper.
- [Updates](updates.md) and [Optional components](components.md): when an update or a download fails.
- [Keyboard reference](keyboard.md): every key, and the terminal notes.
- [CW: reading in Morse code](cw.md): keying, adapters, and practice.
- [Scripts](../scripts/README.md): the doctor, the speech check, and the install scripts.
- [Documentation index](README.md)
