# textweaver quick start

textweaver reads documents aloud and highlights each word as it is spoken. This page covers the first few minutes: starting the program, reading a document, moving through it, and finding help. The full guides are listed at the end.

textweaver is one program with two forms that share the same documents, keys, settings, notes, and voices. The textweaver app is the graphical version, with menus, buttons, and dialogs; `textweaver` starts it. The terminal reader runs inside a terminal; `tw` starts it. Both work with a screen reader.

## Start textweaver

1. Download the package for your system from the [releases page](https://github.com/leavesofgrass/textweaver/releases). [Installing textweaver](install.md) describes every package.
2. Windows, the app: unzip `textweaver-VERSION-windows-x86_64.zip` and run `textweaver.exe`. Because the program is not code-signed, Windows warns on first launch; choose "More info", then "Run anyway".
3. macOS and Linux, the app: unpack the package and open `textweaver.app` on a Mac, or run the AppImage on Linux. See [Installing textweaver](install.md#the-app).
4. The terminal reader is the same program. Open a terminal in the package folder and type `tw QUICKSTART.md` (in PowerShell, `.\tw QUICKSTART.md` until the folder is on your PATH). On Linux, run the AppImage with `--tw` first: `./textweaver-*-linux-x86_64.AppImage --tw QUICKSTART.md`. `textweaver --tw QUICKSTART.md` is equivalent to `tw`; `textweaver QUICKSTART.md` opens the file in the app instead.
5. The first launch has at most three skippable steps, the same in the app and the terminal reader. The interface language is shown as a list only when your system's language is not one of the six built in; otherwise it is put into effect without a question. If a screen reader is running, textweaver does not ask: it starts in hybrid mode and says so once, with the key that changes it. Then a list of optional components appears with nothing chosen, and its last row asks whether textweaver may check for updates once a day. Escape skips a step, and nothing is downloaded without your consent.

## Hear a document

1. Press **Ctrl+O**, choose a file, and press Enter. textweaver announces "Opened" and the document's title.
2. Press **Space** to start reading. Press it again to pause.
3. Press **Escape** to stop.

textweaver records your place in each document and returns to it the next time you open the file.

## Move around

- **Alt+Down** and **Alt+Up**: next and previous sentence.
- **h**: next heading. **1** to **6**: next heading at that level.
- **Plus** and **Minus**: faster and slower speech.
- **Ctrl+F**, then **F3**: search, then move to the next match.
- **k**: next link. **Enter** on a link follows it. A link to another document, such as the ones on this page, opens it in textweaver, and you hear where you arrived. **Alt+Left** or **Backspace** goes back to where you were reading, and **Alt+Right** goes forward again. **Ctrl+Space** always reads from the cursor.

## Help and keys

- **?** lists every key.
- **F1** opens the help. Typing there searches the commands, keys, settings, and guides.
- **F2** opens the command palette, a list of every command. Type part of a name, then press Enter.
- **Shift+F10** in the terminal reader, or **Ctrl+comma** in the textweaver app, opens Settings. (In a prompt with a menu of its own, such as the join code field of a live source, **Shift+F10** opens that menu instead, and in a prompt for a secret **F3** shows or hides the text instead of finding the next match.) Settings are grouped by task into short sections, such as Voice and speech, Pauses and verbosity, and Reading; typing a word searches every setting, and the last item, All settings, lists them all ([Settings](settings.md#the-settings-screen)).
- **Ctrl+Q** quits. Press **y** when asked to confirm.

## More to try

- **Alt+Shift+F2** shows or hides the Braille view in the textweaver app: the line you are reading as braille dots, for learning and teaching braille ([The Braille view](reading-aids.md#the-braille-view)).
- **CW** is a speech engine that reads a document in Morse code, and the Morse code learning tools teach it. Everything about Morse code is hidden until you turn on Morse code features, in Settings under Voice and speech. Then turn them on with Tools, Morse code, Morse learning tools, and they offer practice by copying, sending, listening and echo ([Learning Morse code](cw.md#learning-morse-code)). With a Morse key or paddle, a keyboard key or a mouse button, the command Set up a Morse key, in Tools, Morse code, finds your key by listening to it, and **Alt+Shift+F11** turns keying on, so that what you key is typed where the keyboard would type ([Key Morse code into a document](cw.md#key-morse-code-into-a-document)).
- **Books from catalogs.** Tools, Catalogs lists the servers you saved, such as Project Gutenberg or your own Calibre. Add one, browse or search, and download a book to read it ([Book catalogs](catalogs.md)). A server that keeps your place can carry it between devices ([Position sync](position-sync.md)).
- Obsidian notes, links between notes in a vault, and canvases open as documents ([Obsidian vaults](vault.md)).

## Who speaks

If you use a screen reader, decide whether textweaver or the screen reader reads documents aloud. In the terminal reader, **Alt+Shift+A** cycles through self-voicing (textweaver reads aloud), hybrid (textweaver reads documents and your screen reader speaks messages), and screen reader mode (your screen reader reads). In the textweaver app it switches between two choices, "textweaver reads aloud" and "my screen reader reads". Avoiding duplicate speech is the main reason to choose deliberately; [Using textweaver with a screen reader](screen-readers.md) describes the modes.

## See also

- In both forms, Help, then Quick start, opens this page. Help, then Documentation, opens the full guides that ship with textweaver and works offline. Help, then Online documentation, gives their web address.
- In the package, the guides are in the `docs` folder.
- [Start here, for students](start-students.md)
- [Reading and moving around](reading.md)
- [What is new in this release](whats-new.md)
- [Every key](keyboard.md)
- [Troubleshooting](troubleshooting.md)
- [Documentation index](README.md)
