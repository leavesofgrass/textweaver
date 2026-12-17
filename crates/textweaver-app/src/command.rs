use std::path::PathBuf;

use textweaver_core::{CharPos, CharRange, Direction, Unit};
use textweaver_keymap::ActionId;
use textweaver_text::GoTo;

/// Input to the application, from any frontend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// A bound action (from the keymap or the command palette).
    Action(ActionId),
    /// A command chosen from a menu or the command palette: runs as
    /// [`Command::Action`] does, and becomes the most recent command.
    RunCommand(ActionId),
    /// Open a document.
    Open(PathBuf),
    /// Text typed in edit mode (wave 2). Prompts send their whole answer
    /// with [`Command::Answer`] instead.
    Insert(String),
    /// Run a search with this pattern (from the find prompt, or a find
    /// panel's Find next after its text changed), with the search options
    /// ([`App::search_options`](crate::App::search_options)).
    Find(String),
    /// Jump to a target (from the go-to prompt).
    GoTo(GoTo),
    /// Set the selection (mouse, shift-arrows in the frontend).
    Select(CharRange),
    /// Move the cursor quietly (a GUI caret click): no history entry, no
    /// announcement, no reading; while paused, reading resumes from there.
    /// See [`App::set_cursor`](crate::App::set_cursor).
    SetCursor(CharPos),
    /// Grow or shrink the selection by one unit from its moving end
    /// (Shift+arrows). Only `Grapheme`, `Word`, and `Line` are meaningful.
    ExtendSelection(Unit, Direction),
    /// The answer to the open prompt, interpreted according to its
    /// [`PromptPurpose`]: a search pattern, a go-to target, a path, or a
    /// command name.
    Answer(String),
    /// The user chose item `n` (0-based) of the list shown by the last
    /// [`Effect::ShowList`].
    Choose(usize),
    /// The path picked in the system's folder chooser a GUI showed for
    /// [`App::folder_choice`](crate::App::folder_choice), or `None` when
    /// it was closed: the command waiting gets it, as from the file
    /// browser (W8a-f).
    PathChosen(Option<std::path::PathBuf>),
    /// The filter typed into a list that filters as you type (the outline,
    /// the citation picker; see [`App::list_filter`]): the whole filter
    /// text so far. The app shows the matching items again.
    ///
    /// [`App::list_filter`]: crate::App::list_filter
    FilterList(String),
    /// The viewport changed size, in columns and rows of document text.
    Resize {
        /// Columns.
        width: u16,
        /// Rows.
        height: u16,
    },
    /// Cancel the current prompt, list, or mode.
    Cancel,
    /// Edit mode: delete the selection or the character before the caret
    /// (Backspace).
    DeleteBack,
    /// Edit mode: delete the selection or the character after the caret
    /// (Delete).
    DeleteForward,
    /// Edit mode: move the caret, extending the selection when `extend` is
    /// set (Shift). The new character, word, or line is echoed.
    MoveCaret {
        /// How far.
        by: CaretMove,
        /// Which way.
        direction: Direction,
        /// Extend the selection instead of collapsing it.
        extend: bool,
    },
    /// Notes, highlights, and bookmark management (until the keymap has
    /// actions for them; see [`NoteCommand`]).
    Notes(NoteCommand),
    /// The answer to a pending confirmation ([`App::pending_confirmation`]):
    /// the frontend sends it for `y` ([`Confirm::Yes`]), for `n`, `a`, or
    /// Escape ([`Confirm::No`]), and for any other key ([`Confirm::Repeat`]).
    ///
    /// [`App::pending_confirmation`]: crate::App::pending_confirmation
    Confirm(Confirm),
    /// Delete item `n` (0-based) of the list shown by the last
    /// [`Effect::ShowList`] (bookmarks, notes, highlights). Other lists
    /// ignore it and say so.
    DeleteItem(usize),
    /// Rename or edit item `n` of the shown list: opens a prompt for the new
    /// bookmark name or note text.
    RenameItem(usize),
    /// Mark or unmark item `n` of the shown list (Space): in the voice
    /// list, a favourite voice. Other lists ignore it and say so.
    MarkItem(usize),
    /// Periodic housekeeping from the frontend's event loop: autosave
    /// snapshots while editing and periodic position saves. The same as
    /// [`App::tick`](crate::App::tick) with the current time.
    Tick,
    /// A move in math exploration, sent while
    /// [`App::math_exploring`](crate::App::math_exploring) is true.
    MathStep(crate::math_explore::MathMove),
    /// A key pressed in the list shown ([`App::list_model`]): moves the
    /// focus and says "item, k of n", filters, jumps by first letter,
    /// chooses, closes, or acts on the item. See [`ListKey`].
    ///
    /// [`App::list_model`]: crate::App::list_model
    /// [`ListKey`]: crate::ListKey
    ListKey(crate::list_model::ListKey),
    /// The list's focus moved to item `n` in a GUI list that announces its
    /// own focus: recorded quietly.
    ListFocus(usize),
    /// A control of the voice manager shown beside its list (the GUI's
    /// Language, Engine, Preview, and Fetch buttons). Ignored unless the
    /// voice list is open.
    VoiceControl(crate::voice_manager::VoiceControl),
    /// A key pressed in the open prompt ([`App::prompt_model`]): edits its
    /// text (echoed), recalls earlier answers, completes, answers, or
    /// cancels. See [`PromptKey`].
    ///
    /// [`App::prompt_model`]: crate::App::prompt_model
    /// [`PromptKey`]: crate::PromptKey
    PromptKey(crate::list_model::PromptKey),
    /// Edit mode: replace the chars of `range` with `text`, as a native
    /// text control reports an edit (typing, a paste, a deletion, a
    /// correction from a spell checker or dictation). `range` is in the
    /// text being edited (the source); an empty `range` inserts, an empty
    /// `text` deletes. One typed character at the caret joins the typing
    /// undo step, as a key press would; anything else is one undo step.
    /// Nothing is echoed or spoken: the control and the screen reader
    /// already did. The caret goes to the end of the new text.
    ReplaceRange {
        /// The chars replaced.
        range: CharRange,
        /// Their replacement.
        text: String,
    },
    /// Change one setting by its path in `settings.toml` (`speech.rate`,
    /// `display.theme`), checked against the [settings
    /// schema](crate::settings_schema): from a GUI settings dialog or
    /// JSON-RPC. Announced as "Rate, 200 words per minute." and saved.
    SetSetting {
        /// The setting's path.
        path: String,
        /// Its new value (`null` resets it to the default).
        value: serde_json::Value,
    },
    /// Set the search options of Find and Replace (a find panel's check
    /// boxes). Nothing is said: the check box says its own state. A
    /// replace loop in progress counts its matches again and asks about
    /// the match at the caret.
    SetSearchOptions(crate::SearchOptions),
    /// Edit mode: start replacing `find` with `with`, one match at a time
    /// from the caret, as Alt+F's two prompts do (a find panel's Replace).
    /// An invalid pattern is said in words and nothing starts. Both texts
    /// join the prompts' history.
    StartReplace {
        /// The text or regular expression to find.
        find: String,
        /// What each match becomes (`$1`, `${name}` and `$$` with a
        /// regular expression).
        with: String,
    },
    /// A step of the replace loop in progress (a find panel's Replace,
    /// Skip and Replace all buttons); nothing without one.
    ReplaceStep(crate::ReplaceStep),
}

/// How far a [`Command::MoveCaret`] moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaretMove {
    /// One character.
    Char,
    /// One word.
    Word,
    /// One line, keeping the column.
    Line,
    /// To the start or end of the line.
    LineEdge,
    /// One screen of lines.
    Page,
    /// To the start or end of the document.
    DocumentEdge,
}

/// Notes, highlights, and bookmark management commands.
///
/// The keymap (Agent C) has no actions for these yet; frontends bind them
/// through [`extra_bindings`](crate::extra_bindings), and the command
/// palette accepts their [`name`](NoteCommand::name)s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoteCommand {
    /// Add a note to the selection, or to the sentence at the cursor
    /// (prompts for the text).
    Add,
    /// List the notes; Enter jumps, Delete deletes, F2 edits.
    List,
    /// Move to the next note.
    Next,
    /// Move to the previous note.
    Previous,
    /// Highlight the selection, or the sentence at the cursor; on an
    /// existing highlight, remove it.
    ToggleHighlight,
    /// List the highlights; Enter jumps, Delete removes.
    ListHighlights,
    /// Rename a bookmark: the bookmark at the cursor, else one chosen from
    /// the list.
    RenameBookmark,
    /// Delete the bookmark at the cursor, else one chosen from the list.
    DeleteBookmark,
    /// List the links of the note at the cursor: its relations to other
    /// notes and what links to it (crate::relations).
    Links,
}

impl NoteCommand {
    /// Every command, in help order.
    pub const ALL: [NoteCommand; 9] = [
        NoteCommand::Add,
        NoteCommand::List,
        NoteCommand::Next,
        NoteCommand::Previous,
        NoteCommand::ToggleHighlight,
        NoteCommand::ListHighlights,
        NoteCommand::RenameBookmark,
        NoteCommand::DeleteBookmark,
        NoteCommand::Links,
    ];

    /// The command palette name (snake_case, like action ids).
    pub fn name(self) -> &'static str {
        match self {
            NoteCommand::Add => "add_note",
            NoteCommand::List => "list_notes",
            NoteCommand::Next => "next_note",
            NoteCommand::Previous => "previous_note",
            NoteCommand::ToggleHighlight => "toggle_highlight",
            NoteCommand::ListHighlights => "list_highlights",
            NoteCommand::RenameBookmark => "rename_bookmark",
            NoteCommand::DeleteBookmark => "delete_bookmark",
            NoteCommand::Links => "note_links",
        }
    }

    /// One-line help.
    pub fn help(self) -> &'static str {
        match self {
            NoteCommand::Add => "Add a note to the selection or the current sentence",
            NoteCommand::List => "List notes",
            NoteCommand::Next => "Move to the next note",
            NoteCommand::Previous => "Move to the previous note",
            NoteCommand::ToggleHighlight => {
                "Highlight the selection or the current sentence, or remove a highlight"
            }
            NoteCommand::ListHighlights => "List highlights",
            NoteCommand::RenameBookmark => "Rename a bookmark",
            NoteCommand::DeleteBookmark => "Delete a bookmark",
            NoteCommand::Links => "List the links of the note at the cursor",
        }
    }

    /// The command for a palette name (`add_note` or `add note`).
    pub fn from_name(name: &str) -> Option<Self> {
        let n = name.trim().to_lowercase().replace([' ', '-'], "_");
        NoteCommand::ALL.into_iter().find(|c| c.name() == n)
    }
}

/// What the frontend must do after a dispatch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// State changed; redraw.
    Redraw,
    /// Ask the user for text (find, go to, open); the answer comes back as a
    /// `Command`.
    Prompt {
        /// Prompt label, also spoken.
        label: String,
        /// What the answer is for.
        purpose: PromptPurpose,
    },
    /// Show a list (bookmarks, help); the frontend renders it accessibly.
    ShowList {
        /// List title.
        title: String,
        /// Items.
        items: Vec<String>,
    },
    /// Exit the application.
    Quit,
}

/// Why a prompt was opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PromptPurpose {
    /// Answer becomes `Command::Find`.
    Find,
    /// Answer is parsed into `Command::GoTo`.
    GoTo,
    /// Answer becomes `Command::Open`.
    Open,
    /// Answer runs a command by id.
    CommandPalette,
    /// Answer is the file to save to; empty accepts the suggestion in the
    /// label.
    SaveAs,
    /// Answer is the file to export the document to; empty accepts the
    /// suggestion in the label (the document's name, in its folder).
    ExportAs,
    /// Answer is a table size such as `3 by 2` (columns by rows); empty is
    /// 2 by 2.
    TableSize,
    /// Answer is the path of an image to insert.
    ImagePath,
    /// Answer is the text to find (the replacement is asked next).
    ReplaceFind,
    /// Answer replaces every match.
    ReplaceWith,
    /// Answer is the text of a new note.
    NoteText,
    /// Answer is the new text of a note; empty keeps it.
    EditNote,
    /// Answer is the new name of a bookmark; empty keeps it.
    RenameBookmark,
    /// Answer is the file to export settings to (`.toml` for TOML).
    ExportSettings,
    /// Answer is the settings file to import (JSON or TOML).
    ImportSettings,
    /// Answer is a page or other locator for the citation being inserted;
    /// empty inserts none.
    CitationLocator,
    /// Answer is a DOI or ISBN to look up and add to the library.
    ReferenceIdentifier,
    /// Answer is a BibTeX, RIS, or CSL-JSON file to import.
    ImportReferences,
    /// Answer is the title of a new document from a template.
    TemplateTitle,
    /// Answer is a word to define.
    DefineWord,
    /// Answer is the name of a new settings profile.
    ProfileName,
    /// Answer is the new name of a settings profile; empty keeps it.
    RenameProfile,
    /// Answer is a profile export to import.
    ImportProfiles,
    /// Answer is the file to export the profiles to (`.toml` for TOML).
    ExportProfiles,
    /// Answer is a new value for the setting chosen in the settings list;
    /// empty keeps it.
    SettingValue,
    /// Answer is this computer's name for sync (Set up sync); empty keeps
    /// the one suggested.
    SyncComputerName,
    /// Answer is one field of the edit details form (W7m): title, author,
    /// DOI, or ISBN. Tab and Shift+Tab move between the fields; Enter
    /// saves them all.
    DocumentDetails,
    /// Answer is a reply to the comment chosen in the changes list.
    CommentReply,
    /// Answer is the text of a new comment on the selection or the
    /// sentence at the cursor.
    CommentText,
    /// Answer is a GitHub token for a private components source; empty
    /// skips. It is secret ([`PromptPurpose::is_secret`]).
    GitHubToken,
    /// Answer is the password of a live source, kept in the system
    /// credential store; empty cancels. It is secret
    /// ([`PromptPurpose::is_secret`]).
    LivePassword,
    /// Answer is one field of the live source form (Set up or Edit a
    /// live source, or a `.twlive` file opened): its name, host,
    /// encryption, certificate authority file, port, topic, user name, or
    /// view (crate::live::form). Tab and Shift+Tab move between the
    /// fields, Up and Down change a choice; Enter saves them all.
    LiveSetup,
    /// Answer is the file to save a live source to (`.twlive`), without
    /// its password.
    SaveLiveSourceFile,
    /// Answer is one field of the Publish a check-in form (crate::live::
    /// checkin): the source's mapped fields, or callsign, name and notes.
    /// Tab and Shift+Tab move between the fields; Enter sends the entry.
    LiveCheckIn,
    /// Answer is an Anki package (`.apkg`) whose cards to import into the
    /// open document's cards.
    ImportCards,
    /// Answer is what the learner copied of the CW practice group just
    /// sent; empty sends it again (crate::cw_practice).
    CwCopy,
    /// Answer is what the learner keyed of the CW practice group shown;
    /// empty says the group again (crate::cw_practice).
    CwSend,
    /// Answer is the Koch lesson to set for the character order in use, a
    /// number from 1 to the order's last lesson (crate::cw_practice).
    CwLesson,
    /// A listening round's prompt, which takes no typing: Enter or Space
    /// sounds the group again, any other key says how it works, Escape
    /// stops (crate::cw_practice).
    CwListen,
    /// Answer is what the learner keyed of the CW practice group heard and
    /// not shown; empty sounds the group again (crate::cw_practice).
    CwEcho,
    /// Answer is the file to save the join QR code to: a PNG, or an SVG
    /// when the name ends in `.svg` (crate::live::qr). Empty cancels.
    SaveJoinQr,
    /// Answer is an image file (PNG or JPEG) with a join QR code in it,
    /// read into the live source form (crate::live::qr). Empty cancels.
    JoinQrImage,
    /// Answer is the words to search the catalog shown for; empty cancels
    /// (crate::catalog_browse).
    CatalogSearch,
    /// Answer is the words to search every catalog for, one after another;
    /// empty cancels (crate::catalog_browse).
    CatalogSearchAll,
    /// A field of the catalog server form (crate::catalog_servers): Tab
    /// and Shift+Tab move between fields, Enter tests and saves, Escape
    /// cancels. Its password fields are masked.
    CatalogServer,
    /// Answer is a saved catalog server's password, masked; empty sends
    /// nothing (crate::catalog_servers).
    CatalogPassword,
    /// Answer is the file to save a catalog server to (`.twcatalog`),
    /// without its password or a secret address. Empty cancels.
    SaveCatalogServerFile,
    /// Answer is a catalog server file to add a server from. Empty
    /// cancels.
    OpenCatalogServerFile,
}

impl PromptPurpose {
    /// The prompt label, which is also what is spoken when it opens.
    pub fn label(self) -> &'static str {
        match self {
            PromptPurpose::Find => "Find",
            PromptPurpose::GoTo => "Go to line, percent, start, or end",
            PromptPurpose::Open => "Open file",
            PromptPurpose::CommandPalette => "Command",
            PromptPurpose::SaveAs => "Save as",
            PromptPurpose::ExportAs => "Export as",
            PromptPurpose::TableSize => "Table size, columns by rows, for example 3 by 2",
            PromptPurpose::ImagePath => "Image file",
            PromptPurpose::ReplaceFind => "Replace, find what",
            PromptPurpose::ReplaceWith => "Replace with",
            PromptPurpose::NoteText => "Note",
            PromptPurpose::EditNote => "Edit note, Enter keeps it",
            PromptPurpose::RenameBookmark => "New bookmark name, Enter keeps it",
            PromptPurpose::ExportSettings => {
                "Export settings to file, for example textweaver-settings.json"
            }
            PromptPurpose::ImportSettings => "Import settings from file",
            PromptPurpose::CitationLocator => {
                "Page or other locator, for example 12 or chapter 2; Enter for none"
            }
            PromptPurpose::ReferenceIdentifier => "DOI, ISBN or PMID to add",
            PromptPurpose::ImportReferences => "Import references from file",
            PromptPurpose::TemplateTitle => "Title of the new document",
            // The app takes these from the message catalog.
            PromptPurpose::DefineWord => "Define which word?",
            PromptPurpose::ProfileName => "Name for the new profile",
            PromptPurpose::RenameProfile => "New name for the profile, Enter keeps it",
            PromptPurpose::ImportProfiles => "Import profiles from file",
            PromptPurpose::ExportProfiles => "Export profiles to file",
            PromptPurpose::SettingValue => "New value, Enter keeps it",
            PromptPurpose::SyncComputerName => "Name this computer, Enter keeps it",
            // The app labels each field from the message catalog.
            PromptPurpose::DocumentDetails => "Document details",
            PromptPurpose::CommentReply => "Reply",
            PromptPurpose::CommentText => "Comment",
            PromptPurpose::GitHubToken => "GitHub token for your components source, Enter skips",
            // The app names the source from the message catalog.
            PromptPurpose::LivePassword => "Password for the live source, Enter cancels",
            // The app labels each field from the message catalog.
            PromptPurpose::LiveSetup => "Live source",
            PromptPurpose::SaveLiveSourceFile => "Save live source as file",
            // The app labels each field from the message catalog.
            PromptPurpose::LiveCheckIn => "Check-in",
            PromptPurpose::ImportCards => "Import study cards from Anki package",
            // The app labels each group from the message catalog.
            PromptPurpose::CwCopy => "Type what you heard",
            PromptPurpose::CwSend => "Key what is shown",
            PromptPurpose::CwLesson => "Koch lesson",
            PromptPurpose::CwListen => "Listening practice",
            PromptPurpose::CwEcho => "Key what you heard",
            PromptPurpose::SaveJoinQr => "Save the QR code to file (.png or .svg)",
            PromptPurpose::JoinQrImage => "Image file with the QR code",
            // The app names the catalog from the message catalog.
            PromptPurpose::CatalogSearch => "Search the catalog for, Enter cancels",
            PromptPurpose::CatalogSearchAll => "Search all catalogs for, Enter cancels",
            // The app labels each field from the message catalog.
            PromptPurpose::CatalogServer => "Catalog server",
            // The app names the server from the message catalog.
            PromptPurpose::CatalogPassword => "Catalog server password",
            PromptPurpose::SaveCatalogServerFile => "Save the server as file",
            PromptPurpose::OpenCatalogServerFile => "Catalog server file to add",
        }
    }

    /// True for a prompt whose answer is secret (a token or a password): a frontend
    /// shows [`PromptModel::shown_text`](crate::PromptModel::shown_text),
    /// one star per character until the show key shows it, and never logs
    /// the keys or the answer; the app echoes nothing typed while masked
    /// and keeps no history of it. The live source form's join code field
    /// is secret too ([`PromptModel::is_secret`](crate::PromptModel::is_secret)).
    pub fn is_secret(self) -> bool {
        matches!(
            self,
            PromptPurpose::GitHubToken
                | PromptPurpose::LivePassword
                | PromptPurpose::CatalogPassword
        )
    }

    /// True for a field of a form (the edit details form, the live source
    /// form, the check-in form): Tab and Shift+Tab move between its fields, each a prompt of
    /// its own, instead of completing, and Escape cancels the whole form.
    pub fn is_form(self) -> bool {
        matches!(
            self,
            PromptPurpose::DocumentDetails
                | PromptPurpose::LiveSetup
                | PromptPurpose::LiveCheckIn
                | PromptPurpose::CatalogServer
        )
    }
}

/// An answer to a confirmation question such as "Quit textweaver? y or n".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirm {
    /// Go ahead.
    Yes,
    /// Abort; nothing happens.
    No,
    /// Say the question again (any key other than yes or no).
    Repeat,
}

impl Confirm {
    /// The answer a typed character gives: `y` is yes; `n` and `a` (abort)
    /// are no; anything else repeats the question.
    pub fn from_char(c: char) -> Confirm {
        match c.to_ascii_lowercase() {
            'y' => Confirm::Yes,
            'n' | 'a' => Confirm::No,
            _ => Confirm::Repeat,
        }
    }
}

/// What answering yes to the open question destroys, for a frontend that
/// shows the question as a dialog: the confirming button says this verb
/// instead of "Yes", and the focus starts on No, so Enter is the safe
/// answer (the keys y and n are unchanged). Questions that destroy nothing
/// (open, download, quit, export) have none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DestructiveVerb {
    /// Deletes something kept (a note, a profile).
    Delete,
    /// Removes something kept (a highlight, a voice, a component).
    Remove,
    /// Replaces a file on disk (Save As onto an existing file, or saving
    /// over a file changed since it was opened).
    Replace,
}
