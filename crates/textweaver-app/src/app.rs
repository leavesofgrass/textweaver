use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use textweaver_a11y::{
    AccessMode, Announcer, Channel, Importance, LogAnnouncer, Priority, StatusLineAnnouncer,
    Verbosity,
};
use textweaver_core::{CharPos, CharRange};
use textweaver_editor::autosave::RecoverySnapshot;
use textweaver_formats::{LoadError, Registry, Source};
use textweaver_keymap::{ActionId, Frontend, Keymap, Layer, Platform};
use textweaver_lexicon::args;
use textweaver_speech::{SayMode, SpeechService};
use textweaver_store::{
    Bookmark, DocKey, DocState, Note, Paths, Settings, SettingsStore, StateStore, StoreError,
};
use textweaver_text::{Document, History, SearchQuery};

use crate::command::{Command, Effect, NoteCommand, PromptPurpose};
use crate::edit::{AfterLeave, EditState, SaveThen};
use crate::notes::UserHighlight;
use crate::playback::{Playback, ReadKind, SpeechTrack};
use crate::text_util;
use crate::view::Viewport;

/// The shortest time between two settings saves from commands (W9a-d):
/// a change sooner than this after the last save waits for a later tick.
pub(crate) const SETTINGS_SAVE_INTERVAL: Duration = Duration::from_secs(1);

/// Interaction mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Reading; single keys navigate.
    #[default]
    Browse,
    /// Speech Cursor: line-by-line reading.
    SpeechCursor,
    /// Editing text (wave 2).
    Edit,
    /// Typing a search.
    Find,
    /// Typing a command name.
    Command,
    /// Typing a go-to target.
    GoTo,
    /// Typing a path to open.
    Open,
    /// Answering any other prompt (save as, table size, note text, ...).
    Prompt,
}

impl Mode {
    /// The keymap layer for this mode.
    pub fn layer(self) -> Layer {
        match self {
            Mode::Browse => Layer::Browse,
            Mode::SpeechCursor => Layer::SpeechCursor,
            Mode::Edit => Layer::Edit,
            Mode::Find | Mode::Command | Mode::GoTo | Mode::Open | Mode::Prompt => Layer::Global,
        }
    }

    /// True while a prompt owns the keyboard.
    pub fn is_prompt(self) -> bool {
        matches!(
            self,
            Mode::Find | Mode::Command | Mode::GoTo | Mode::Open | Mode::Prompt
        )
    }

    /// A short spoken and displayed name.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Browse => "Browse",
            Mode::SpeechCursor => "Speech Cursor",
            Mode::Edit => "Edit",
            Mode::Find => "Find",
            Mode::Command => "Command",
            Mode::GoTo => "Go to",
            Mode::Open => "Open",
            Mode::Prompt => "Prompt",
        }
    }

    pub(crate) fn for_prompt(p: PromptPurpose) -> Mode {
        match p {
            PromptPurpose::Find => Mode::Find,
            PromptPurpose::GoTo => Mode::GoTo,
            PromptPurpose::Open => Mode::Open,
            PromptPurpose::CommandPalette => Mode::Command,
            _ => Mode::Prompt,
        }
    }
}

/// The last search and its matches.
///
/// A search counts every match but keeps at most 10,000 of them, those
/// around the cursor; stepping past the ones kept searches again (Phase 2:
/// a common word in a 10 MB file no longer costs tens of megabytes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindState {
    /// The query as run.
    pub query: SearchQuery,
    /// The matches kept, in document order: match number
    /// [`first_index`](Self::first_index) and the ones after it.
    pub hits: Vec<CharRange>,
    /// Index into [`hits`](Self::hits) of the match the cursor is on.
    pub current: Option<usize>,
    /// How many matches the document has in all.
    pub total: usize,
    /// The number (from 0) of `hits[0]` among all matches.
    pub first_index: usize,
}

/// One open document and the reader's place in it.
#[derive(Debug)]
pub struct Session {
    /// The document.
    pub doc: Document,
    /// Its persistence key.
    pub key: DocKey,
    /// The cursor (reading position).
    pub cursor: CharPos,
    /// The selection, if any.
    pub selection: Option<CharRange>,
    /// Navigation history.
    pub history: History,
    /// Range currently highlighted as spoken.
    pub spoken: Option<CharRange>,
    /// The sentence containing the spoken range, for sentence highlighting.
    pub spoken_sentence: Option<CharRange>,
    /// Bookmarks, sorted by position.
    pub bookmarks: Vec<Bookmark>,
    /// The last search.
    pub find: Option<FindState>,
    /// The Speech Cursor line (0-based) while in Speech Cursor mode.
    pub speech_cursor_line: Option<usize>,
    /// Where the selection started (its fixed end).
    pub selection_anchor: Option<CharPos>,
    /// Sticky column for line moves.
    pub goal_column: Option<usize>,
    /// Title used in announcements and the title line.
    pub title: String,
    /// State loaded at open, kept so unknown keys survive the next save.
    pub saved: DocState,
    /// Notes, sorted by position.
    pub notes: Vec<Note>,
    /// User highlights, sorted by position.
    pub highlights: Vec<UserHighlight>,
    /// The open file's modification time and size when it was opened or
    /// last saved (`None` for documents not read from a file).
    pub disk: Option<crate::disk::FileStamp>,
    /// The document text's stamp, saved with its positions so a change
    /// made outside textweaver is noticed on the next open.
    pub(crate) text_stamp: Option<textweaver_store::TextStamp>,
    /// Changes accepted or rejected and comments changed while reviewing
    /// (crate::changes), for writing back to the file.
    pub(crate) review: crate::changes::Review,
    /// The text's revision: a number, unique in this process, that changes
    /// whenever [`doc`](Self::doc)'s text is replaced or edited (typing, a
    /// [`Command::ReplaceRange`], entering or leaving edit mode). Markers
    /// parsed again while editing keep the revision: the text is the same.
    /// A frontend that keeps a copy of the text, such as a GUI's
    /// [`DocWindow`](crate::DocWindow), reloads it when this changes.
    pub revision: u64,
    /// Set when the document is a live document, fed by a live source
    /// (crate::live): its text changes from outside edit mode, and its
    /// reading position is never saved.
    pub live: Option<crate::live::LiveTag>,
}

/// A fresh text revision (see [`Session::revision`]).
pub(crate) fn next_revision() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Session {
    /// A session at the start of `doc`.
    pub fn new(doc: Document, key: DocKey, title: impl Into<String>, history_size: usize) -> Self {
        Session {
            revision: next_revision(),
            doc,
            key,
            cursor: CharPos::ZERO,
            selection: None,
            history: History::with_capacity(history_size),
            spoken: None,
            spoken_sentence: None,
            bookmarks: Vec::new(),
            find: None,
            speech_cursor_line: None,
            selection_anchor: None,
            goal_column: None,
            title: title.into(),
            saved: DocState::default(),
            notes: Vec::new(),
            highlights: Vec::new(),
            disk: None,
            text_stamp: None,
            review: crate::changes::Review::default(),
            live: None,
        }
    }

    /// Percentage of the cursor through the document.
    pub fn percent(&self) -> u8 {
        text_util::percent(&self.doc, self.cursor)
    }

    /// The 0-based line of the cursor.
    pub fn line(&self) -> usize {
        text_util::line_of(&self.doc, self.cursor)
    }
}

/// Construction parameters.
pub struct AppConfig {
    /// Settings.
    pub settings: Settings,
    /// Key bindings.
    pub keymap: Keymap,
    /// The speech service.
    pub speech: SpeechService,
    /// Where to persist state; `None` keeps everything in memory (tests).
    pub paths: Option<Paths>,
    /// How announcements are delivered, in addition to the status line the
    /// app always keeps ([`App::status`]).
    pub announcer: Box<dyn Announcer>,
    /// Speak announcements through the speech service (self-voicing).
    pub self_voicing: bool,
    /// Name of the speech backend, for the title line.
    pub backend_name: String,
}

impl AppConfig {
    /// Defaults with silent speech, no persistence, and a logging announcer:
    /// the configuration tests start from.
    pub fn for_tests() -> Self {
        AppConfig {
            settings: Settings::default(),
            keymap: Keymap::defaults(Platform::current(), Frontend::Terminal),
            speech: SpeechService::null(),
            paths: None,
            announcer: Box::new(LogAnnouncer::default()),
            self_voicing: false,
            backend_name: "null".into(),
        }
    }
}

/// Application failures surfaced to the user.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// The document could not be loaded.
    #[error(transparent)]
    Load(#[from] LoadError),
    /// State could not be saved.
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// What the last `ShowList` effect listed, so `Command::Choose` can act.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ListKind {
    Bookmarks,
    Actions(Vec<ActionId>),
    Info,
    Notes,
    /// The highlights, all of them or those of one palette name.
    Highlights(Option<String>),
    /// The palette's names, to highlight with, change a highlight to, or
    /// collect (crate::notes::NamePick).
    HighlightNames(crate::notes::NamePick),
    SaveChoice(AfterLeave),
    Recovery,
    /// The library: the documents, the filter, and those shown
    /// (crate::library).
    Library(crate::library::LibraryList),
    /// The voice manager; its rows are in `App::voices`
    /// (`crate::voice_manager`).
    Voices,
    /// An outline, citation picker, spelling, replace, or template list
    /// (Agent P2b's `lists` module).
    Authoring(crate::authoring_state::AuthoringList),
    /// Define word, settings profiles, or reading statistics (Agent W3e's
    /// `study` module).
    Study(crate::study::StudyList),
    /// The settings screen (crate::settings_schema).
    Settings,
    /// The summary's sentences, by range (crate::summary).
    Summary(Vec<CharRange>),
    /// The interface languages, by tag (crate::language).
    Languages(Vec<String>),
    /// The command palette's matches as a list (Ctrl+L; crate::help).
    Palette(Vec<ActionId>),
    /// The menus, shown as a list (crate::menu).
    Menu,
    /// The file browser; its rows are in `App::browse` (crate::browse).
    Browse,
    /// A list of "Set up a Morse key" (crate::cw_setup).
    CwSetup(crate::cw_setup::SetupList),
    /// A batch conversion list: the formats, where the files go, or the
    /// failures.
    #[cfg_attr(not(feature = "publish"), allow(dead_code))]
    Batch(crate::batch::BatchList),
    /// An audio export list: the formats, or where the file goes.
    #[cfg_attr(not(feature = "audio-export"), allow(dead_code))]
    Audio(crate::audio_export::AudioList),
    /// A list only a frontend knows (the window's fonts; crate::frontend_list).
    Frontend,
    /// The Morse code tree's six rows (crate::cw_tree).
    CwTree,
    /// The Morse key comfort check: its steps, then its findings
    /// (crate::cw_comfort).
    CwComfort,
    /// Set up sync's groups, other computers' places, or replaced notes
    /// (crate::sync).
    Sync(crate::sync::SyncList),
    /// "Continue reading": the documents, by row (crate::library, S6).
    Continue(Vec<std::path::PathBuf>),
    /// The reading queue, by row (crate::queue).
    Queue(Vec<textweaver_store::QueueEntry>),
    /// The review list, by row (crate::queue).
    Review(Vec<std::path::PathBuf>),
    /// Manage optional components, one component's actions, or the
    /// first-run list (crate::components).
    Components(crate::components::ComponentsList),
    /// "Theme for the HTML page?": what it is for, and the theme names in
    /// the order shown (crate::publish).
    #[cfg_attr(not(feature = "publish"), allow(dead_code))]
    HtmlTheme(crate::authoring_state::ThemeFor, Vec<String>),
    /// The tracked changes and comments, by row (crate::changes).
    Changes(Vec<crate::changes::Row>),
    /// A note's links, what links to it, or a step of adding one
    /// (crate::relations, B1-g1).
    Relations(crate::relations::RelationsList),
    /// Prompts with hidden answers: the self-test (crate::reveal).
    Reveal(crate::reveal::RevealList),
    /// The formats the knowledge graph can be exported in, in the order of
    /// `GraphFormat::ALL` (crate::relations, B1-g2).
    GraphFormats,
    /// The study cards, by id (crate::cards).
    Cards(Vec<String>),
    /// F1's help: typing in it starts Search help (crate::help_docs).
    Help,
    /// Search help's topics, by row (crate::help_docs).
    HelpSearch(Vec<crate::help_docs::HelpTopic>),
    /// Customize buttons: the bars' buttons, one button's moves, or the
    /// commands to add (crate::buttons, B1-cb).
    Buttons(crate::buttons::ButtonsList),
    /// A note's properties, the notes that link to it, its unresolved
    /// links, or tags and the notes carrying one (crate::vault).
    Vault(crate::vault::VaultList),
    /// Edit mode's Obsidian aids: notes and their headings to link to,
    /// or callout types (crate::obsidian_edit).
    EditAid(crate::obsidian_edit::EditAidList),
    /// Live sources: open one, forget a password, or a step of setting one
    /// up (crate::live::wire).
    Live(crate::live::LiveList),
    /// A book catalog: the saved servers, a catalog's level, a book's
    /// actions, formats or details; its rows are in `App::catalog_browse`
    /// (crate::catalog_browse).
    #[cfg_attr(not(feature = "catalogs"), allow(dead_code))]
    Catalog,
    /// Saved catalog servers: one to act on, or the starter list
    /// (crate::catalog_servers).
    #[cfg(feature = "catalogs")]
    CatalogServers(crate::catalog_servers::ServerList),
    /// Position sync for this book: its servers, none, or as other books
    /// (crate::position_sync).
    #[cfg(feature = "catalogs")]
    PositionSync(Vec<crate::position_sync::Pick>),
    /// Book downloads, each led by its state (crate::catalog_download).
    #[cfg(feature = "catalogs")]
    CatalogDownloads,
}

/// The application: the only owner of mutable state.
pub struct App {
    pub(crate) session: Option<Session>,
    pub(crate) speech: SpeechService,
    pub(crate) announcer: Box<dyn Announcer>,
    pub(crate) status: StatusLineAnnouncer,
    /// The status line's sequence number when an error was last shown on
    /// it, so frontends can mark the line as an error while it stays.
    pub(crate) error_seq: Option<u64>,
    pub(crate) keymap: Keymap,
    pub(crate) settings: Settings,
    pub(crate) settings_dirty: bool,
    /// When a settings save was last queued: changes from commands are
    /// saved at most once per [`SETTINGS_SAVE_INTERVAL`], the rest on a
    /// later tick or on the way out.
    pub(crate) settings_saved_at: Option<Instant>,
    /// The settings as loaded, imported, or last saved: a save writes only
    /// the settings that differ from these, keeping changes other programs
    /// made to the file.
    pub(crate) settings_loaded: Settings,
    /// The Morse learning tools are on only by the record rule
    /// (crate::cw_learning): that "on" is never saved or synced.
    pub(crate) learning_from_record: bool,
    /// What turning Morse code features off did to the speech engine, said
    /// with the change (crate::cw_features).
    pub(crate) features_note: Option<String>,
    /// "Settings changed outside textweaver were kept." was said this
    /// session.
    pub(crate) settings_outside_said: bool,
    /// What an interface language change did to the voice, said with the
    /// change (crate::language).
    pub(crate) language_note: Option<String>,
    pub(crate) paths: Option<Paths>,
    pub(crate) registry: Registry,
    pub(crate) mode: Mode,
    pub(crate) return_mode: Mode,
    pub(crate) list: Option<ListKind>,
    pub(crate) playback: Playback,
    /// Something was read aloud since the app started (the title line says
    /// "Ready" until then, "Stopped" after).
    pub(crate) has_read: bool,
    /// The last message, as the status line shows it, with keys in both
    /// forms (crate::status: Repeat Message and Say Status).
    pub(crate) last_message: Option<String>,
    /// How many messages have been said (to tell a list's introduction,
    /// said as the list was shown, from an older message).
    pub(crate) messages_said: u64,
    /// The introduction of the list shown ("Notes, 12 notes. Enter goes
    /// to a note..."), repeated on request (crate::status).
    pub(crate) list_intro: Option<String>,
    /// The keyboard shortcuts list's filter (crate::command_list).
    pub(crate) keys_filter: String,
    /// Search help's filter (crate::help_docs).
    pub(crate) help_filter: String,
    /// The guides split into sections for Search help, built on first use
    /// (crate::help_docs).
    pub(crate) help_index: Option<crate::help_docs::HelpIndex>,
    /// A docs folder used instead of the packaged one (tests).
    pub(crate) docs_override: Option<std::path::PathBuf>,
    pub(crate) pause_origin: Option<CharPos>,
    pub(crate) reading: ReadKind,
    /// Which sentences continuous reading says (crate::overview); for
    /// the session only.
    pub(crate) reading_pass: textweaver_text::ReadingPass,
    /// Set as continuous reading starts: its first window names a skim.
    pub(crate) pass_lead_pending: bool,
    pub(crate) track: SpeechTrack,
    /// Where continuous reading goes on when the planned window finishes.
    pub(crate) continue_from: Option<CharPos>,
    /// Where the text handed to the speech service ends.
    pub(crate) planned_end: Option<CharPos>,
    /// `[reading] stop_at`: where the current continuous reading stops
    /// (the next heading or chapter), set as it starts.
    pub(crate) section_end: Option<CharPos>,
    /// The reading queue's offer and the document it opens to read
    /// (crate::queue, `[reading] after_end`).
    pub(crate) queue: crate::queue::QueueState,
    /// Set while a sentence is repeated slower; the usual rate comes back
    /// when that reading ends.
    pub(crate) slow_repeat: bool,
    /// `[reading] stop_after_minutes`: the reading timer.
    pub(crate) reading_timer: crate::playback::ReadingTimer,
    /// The open DAISY book's recording, once looked for (crate::book_audio).
    pub(crate) book_audio: Option<crate::book_audio::Found>,
    /// The speech service holds phrases that play a recording.
    pub(crate) recorded_set: bool,
    /// The current reading plays a book's recording.
    pub(crate) recorded_reading: bool,
    /// "Rate changes do not apply to recorded audio" was said.
    pub(crate) book_rate_said: bool,
    /// Plays books' recordings; the output device unless set.
    pub(crate) clip_player: Option<textweaver_speech::PlayerFactory>,
    /// The backend's capabilities as last reported.
    pub(crate) speech_caps: textweaver_speech::Caps,
    pub(crate) view: Viewport,
    pub(crate) self_voicing: bool,
    /// The window's two modes (W9b-f): Some in the GUI, holding
    /// --self-voicing (speak messages for this run).
    pub(crate) window_modes: Option<bool>,
    pub(crate) backend_name: String,
    pub(crate) spoken_log: Vec<CharRange>,
    pub(crate) edit: Option<EditState>,
    pub(crate) save_then: Option<SaveThen>,
    pub(crate) suggested_path: Option<PathBuf>,
    /// The next Save As answer came from a system save dialog that already
    /// asked before replacing a file, so the app does not ask again.
    pub(crate) save_as_replace_confirmed: bool,
    pub(crate) replace_query: Option<String>,
    /// How Find and Replace match, for the session.
    pub(crate) search: crate::SearchOptions,
    pub(crate) pending_item: Option<usize>,
    /// An action waiting for a yes or no ([`ActionId::needs_confirmation`]).
    pub(crate) pending_confirm: Option<ActionId>,
    /// A checked settings import and its file name, waiting for a yes or no.
    pub(crate) pending_import: Option<(textweaver_store::ImportPlan, String)>,
    /// The item chosen in a frontend's list (crate::frontend_list).
    pub(crate) frontend_choice: Option<usize>,
    pub(crate) recovery: Vec<(PathBuf, RecoverySnapshot)>,
    pub(crate) untitled: u32,
    pub(crate) last_position_save: Option<(Instant, CharPos)>,
    pub(crate) prompt_purpose: PromptPurpose,
    /// Reading positions synced through the library folders' sidecars.
    pub(crate) library_sync: textweaver_store::LibrarySync,
    /// Built-in and user themes (ADR-0020).
    pub(crate) themes: textweaver_theme::Registry,
    /// RSVP while it is showing.
    pub(crate) rsvp: Option<crate::reading_aids::RsvpState>,
    /// A question about the open file changing on disk, waiting for y or n.
    pub(crate) pending_disk: Option<crate::disk::DiskQuestion>,
    /// The user said yes to saving over a file changed on disk.
    pub(crate) overwrite_confirmed: bool,
    /// When the open file was last checked for changes on disk.
    pub(crate) last_disk_check: Option<Instant>,
    /// Writing the recovery snapshot failed and has not worked since.
    pub(crate) snapshot_trouble: bool,
    /// A note or highlight chosen for deletion in its list, waiting for y
    /// or n (deleting one at the cursor asks too).
    pub(crate) pending_list_delete: Option<(ListKind, usize)>,
    /// The window's Reset all colors, waiting for y or n.
    pub(crate) pending_colors_reset: bool,
    /// Delete on "CW settings saved per key", waiting for y or n (D9).
    pub(crate) pending_cw_profiles_reset: bool,
    /// The page and text colors a frontend draws with when they are not
    /// the theme's ([`App::set_drawn_colors`]).
    pub(crate) drawn_colors: Option<(textweaver_theme::Rgb, textweaver_theme::Rgb)>,
    /// True while the system's high contrast colors are drawn instead of
    /// the color settings ([`App::set_system_colors_win`]).
    pub(crate) system_colors_win: bool,
    /// The voice manager: its list, question, and download (crate::voice).
    pub(crate) voices: crate::voice::VoicesState,
    /// Text copied or cut, waiting for the frontend
    /// ([`App::take_clipboard`]).
    pub(crate) clipboard: Option<String>,
    /// The secret last put in [`clipboard`](Self::clipboard), so the
    /// frontend keeps it out of clipboard history (security QW4).
    pub(crate) clipboard_secret: Option<String>,
    /// The system clipboard Paste reads ([`App::set_clipboard`]).
    pub(crate) system_clipboard: Option<Box<dyn crate::clipboard::Clipboard>>,
    /// Where images are read from when the system clipboard is not
    /// ([`App::set_image_clipboard`]): the terminal reader's, which pastes
    /// text through the terminal.
    pub(crate) image_clipboard: Option<Box<dyn crate::clipboard::Clipboard>>,
    /// A formatted paste being converted on a worker thread.
    pub(crate) paste_job: Option<crate::clipboard::PasteJob>,
    /// The background writer: saves, snapshots, positions, and the disk
    /// check (crate::writer).
    pub(crate) writer: crate::writer::Writer,
    /// Saves on the writer, by id, with what follows each.
    pub(crate) pending_saves: Vec<(u64, SaveThen)>,
    /// A change-on-disk check is on the writer.
    pub(crate) disk_check_pending: bool,
    /// Choose Voice was asked for while the voices were loading.
    pub(crate) voices_pending: bool,
    /// Restarting speech in place (crate::restart).
    pub(crate) restart: crate::restart::Restart,
    /// A library scan on a background thread (crate::library).
    pub(crate) library_scan: Option<crate::library::LibraryScan>,
    /// The edit details form, while it is open (crate::details_form).
    pub(crate) details_form: Option<crate::details_form::DetailsForm>,
    /// The open document's details, being read for the form.
    pub(crate) details_load: Option<crate::details_form::DetailsLoad>,
    /// The accessibility mode in effect (`[accessibility] mode`, or
    /// `--mode` for this run).
    pub(crate) access_mode: AccessMode,
    /// Continuous reading on the status line (screen-reader mode).
    pub(crate) screen_say_all: Option<crate::access::ScreenSayAll>,
    /// Authoring and navigation state (structure while editing, outline,
    /// citations, export, spelling, links; Agent P2b).
    pub(crate) authoring: crate::authoring_state::Authoring,
    /// Math exploration, while it is on.
    pub(crate) math_explore: Option<crate::math_explore::MathExplore>,
    /// The browser preview's reload server, while one runs.
    pub(crate) preview_server: Option<crate::preview_server::PreviewServer>,
    /// Define word, profiles, statistics, and the message catalog.
    pub(crate) study: crate::study::Study,
    /// The frontend's waker, rung from other threads (crate::wake).
    pub(crate) wake: crate::wake::WakeSlot,
    /// The open live document's source, entries and log file
    /// (crate::live).
    pub(crate) live_hub: Option<crate::live::LiveHub>,
    /// How deep in public entry points the app is (`App::entry`).
    pub(crate) depth: u32,
    /// Files this large open in the background (crate::opening).
    pub(crate) background_open_bytes: u64,
    /// The misspelling count after a save, on a helper thread.
    pub(crate) spell_count: Option<std::sync::mpsc::Receiver<usize>>,
    /// The list shown, with its focus and filter (crate::list_model).
    pub(crate) list_model: Option<crate::list_model::ListModel>,
    /// The prompt open, with its text and caret (crate::list_model).
    pub(crate) prompt_model: Option<crate::list_model::PromptModel>,
    /// Earlier answers to each kind of prompt, oldest first.
    pub(crate) answers: std::collections::HashMap<PromptPurpose, Vec<String>>,
    /// A document opening in the background (crate::opening).
    pub(crate) opening: Option<crate::opening::Opening>,
    /// The settings screen's state, while it is open (crate::settings_schema).
    pub(crate) settings_screen: Option<crate::settings_schema::SettingsScreen>,
    /// Text the next prompt starts with (a setting's current value).
    pub(crate) pending_prompt_text: Option<String>,
    /// The next prompt is a secret field (the live source form's join
    /// code), masked like a secret prompt.
    pub(crate) pending_prompt_secret: bool,
    /// The next prompt, a secret field, opens shown as typed (Show the
    /// join code chosen from the field's context menu).
    pub(crate) pending_prompt_shown: bool,
    /// The key a frontend sends [`PromptKey::ToggleShown`](crate::PromptKey::ToggleShown)
    /// for, named when a secret field opens; none names nothing.
    pub(crate) prompt_show_key: Option<textweaver_keymap::KeyChord>,
    /// The item the next list shown is focused on (the setting a value
    /// prompt was for).
    pub(crate) pending_list_focus: Option<usize>,
    /// Say a list's focused item when the list is shown (crate::list_model).
    pub(crate) announce_list_focus: bool,
    /// The next list shown is the same list again after a change that was
    /// just said (an answer revealed): its focused item is not said again
    /// and its introduction is kept (crate::reveal).
    pub(crate) list_reshow_quiet: bool,
    /// Study cards and the study session (crate::cards).
    pub(crate) cards: crate::cards::CardsState,
    /// Menu handlers, recent commands, and the menu list (crate::menu).
    pub(crate) menu: crate::menu::MenuState,
    /// Dictation in edit mode (crate::dictation).
    pub(crate) dictation: crate::dictation::DictationSlot,
    /// CW on the status line (crate::cw).
    pub(crate) cw: crate::cw::CwState,
    /// CW keying while it is on (crate::cw_keying).
    pub(crate) cw_keying: Option<crate::cw_keying::Keying>,
    /// Where keyed text lands, and the extended codes (crate::cw_typing).
    pub(crate) cw_typing: crate::cw_typing::CwTyping,
    /// The keys and the mouse as frontends hand them to keying, kept
    /// while keying is off (crate::cw_source).
    pub(crate) cw_input: crate::cw_source::CwInput,
    /// "Set up a Morse key" while it is open (crate::cw_setup).
    pub(crate) cw_setup: crate::cw_setup::SetupSlot,
    /// The MIDI inputs keying uses, when a test gave them
    /// (crate::cw_midi); `None` follows the session's rule.
    pub(crate) midi_inputs: Option<std::sync::Arc<crate::cw_midi::MidiInputs>>,
    /// The device lists the settings rows show, read off this thread
    /// (crate::device_lists).
    pub(crate) device_lists: crate::device_lists::DeviceLists,
    /// CW practice (crate::cw_practice).
    pub(crate) cw_practice: crate::cw_practice::CwPracticeState,
    /// The Morse code tree, while it is open (crate::cw_tree).
    pub(crate) cw_tree: Option<crate::cw_tree::CwTreeState>,
    /// The frontend's list rows are read by a screen reader by itself
    /// (crate::cw_tree).
    pub(crate) cw_tree_rows_read: bool,
    /// The frontend draws the tree and sizes it by keys (crate::cw_tree).
    pub(crate) cw_tree_sizes: bool,
    /// The tree closed while practice's engine was starting: it is let go
    /// when it arrives (crate::cw_tree).
    pub(crate) cw_tree_engine_owed: bool,
    /// The Morse key comfort check, while it is open (crate::cw_comfort).
    pub(crate) cw_comfort: Option<crate::cw_comfort::ComfortCheck>,
    /// The file browser's place, rows, and preview (crate::browse).
    pub(crate) browse: crate::browse::BrowseState,
    /// Batch conversion: its questions and the run (File, Batch convert).
    #[cfg_attr(not(feature = "publish"), allow(dead_code))]
    pub(crate) batch: crate::batch::BatchState,
    /// Audio export: its questions and the run (File, Export audio).
    #[cfg_attr(not(feature = "audio-export"), allow(dead_code))]
    pub(crate) audio: crate::audio_export::AudioState,
    /// Moves on when a list, prompt, or menu closes (crate::announce).
    pub(crate) dialog_generation: u64,
    /// What frontends ask for every frame, kept per revision
    /// (crate::frame_cache).
    pub(crate) frame_cache: crate::frame_cache::FrameCaches,
    /// Sync with other computers (crate::sync, ADR-0049).
    pub(crate) sync: crate::sync::SyncState,
    /// Downloading a reading font on first choice (crate::font_download).
    pub(crate) fonts: crate::font_download::FontDownloads,
    /// Optional components: the registry, questions, and downloads
    /// (crate::components).
    pub(crate) components: crate::components::ComponentsState,
    /// Live sources' passwords: the one asked for, and those known this
    /// session (crate::source_passwords).
    pub(crate) live_passwords: crate::source_passwords::LivePasswords,
    /// Live sources' commands and the new-entry throttle (crate::live).
    pub(crate) live_wire: crate::live::LiveWire,
    /// Saved catalog servers: the form, its test, the questions, and the
    /// passwords held this session (crate::catalog_servers).
    #[cfg(feature = "catalogs")]
    pub(crate) catalog_servers: crate::catalog_servers::ServersState,
    /// Updates: the check, the question, and the download
    /// (crate::updates, B1-u1).
    pub(crate) updates: crate::updates::UpdatesState,
    /// Browsing book catalogs: the servers open, their pages, the
    /// request under way (crate::catalog_browse).
    #[cfg(feature = "catalogs")]
    pub(crate) catalog_browse: crate::catalog_browse::Browser,
    /// Reading position sync: requests, the question, places waiting
    /// (crate::position_sync).
    #[cfg(feature = "catalogs")]
    pub(crate) position_sync: crate::position_sync::PositionSync,
    /// The quiet check for new books (crate::catalog_check).
    #[cfg(feature = "catalogs")]
    pub(crate) catalog_check: crate::catalog_check::Checker,
    /// Book downloads: the queue, the questions, the records read
    /// (crate::catalog_download).
    #[cfg(feature = "catalogs")]
    pub(crate) catalog_downloads: crate::catalog_download::Downloads,
    /// Relations between notes: the filter and the library's notes
    /// (crate::relations, B1-g1).
    pub(crate) relations: crate::relations::RelationsState,
    /// The Obsidian vault index and what was said about it (crate::vault).
    pub(crate) vault: crate::vault::VaultState,
}

impl App {
    /// Most highlight ranges kept by [`App::spoken_log`].
    pub const SPOKEN_LOG_LIMIT: usize = 4096;

    /// Creates the application.
    pub fn new(config: AppConfig) -> Self {
        let mut config = config;
        // The settings as the file has them. A learning tools switch the
        // record rule turns on below is never written: it is decided again
        // at every start (crate::cw_learning).
        let settings_loaded = config.settings.clone();
        // Morse code features, turned on once for a reader whose settings
        // or records show Morse use; that "on" is saved and said
        // (crate::cw_features).
        let features_from_rule =
            crate::cw_features::features_on_load(&mut config.settings, config.paths.as_ref());
        let learning_from_record =
            crate::cw_learning::learning_on_load(&mut config.settings, config.paths.as_ref());
        let speech_caps = config.speech.capabilities();
        let library_sync = Self::make_library_sync(&config.settings);
        let access_mode =
            crate::access::access_mode_from_setting(config.settings.accessibility.mode);
        let mut keymap = config.keymap;
        keymap.set_character_keys(config.settings.keyboard.character_keys);
        let locales = config.paths.as_ref().map(Paths::locales_dir);
        let (study, language_warning) =
            crate::study::Study::new(&config.settings.interface.language, locales.as_deref());
        if let Some(w) = language_warning {
            log::warn!("{w}");
        }
        let wake = crate::wake::WakeSlot::default();
        let mut app = App {
            session: None,
            speech: config.speech,
            announcer: config.announcer,
            status: StatusLineAnnouncer::default(),
            error_seq: None,
            keymap,
            settings_loaded,
            learning_from_record,
            features_note: None,
            settings_outside_said: false,
            settings: config.settings,
            settings_dirty: false,
            settings_saved_at: None,
            language_note: None,
            paths: config.paths,
            registry: Registry::with_builtins(),
            mode: Mode::Browse,
            return_mode: Mode::Browse,
            list: None,
            playback: Playback::Idle,
            has_read: false,
            last_message: None,
            messages_said: 0,
            list_intro: None,
            keys_filter: String::new(),
            help_filter: String::new(),
            help_index: None,
            docs_override: None,
            pause_origin: None,
            reading: ReadKind::Continuous,
            reading_pass: textweaver_text::ReadingPass::Full,
            pass_lead_pending: false,
            track: SpeechTrack::default(),
            continue_from: None,
            planned_end: None,
            section_end: None,
            queue: crate::queue::QueueState::default(),
            slow_repeat: false,
            reading_timer: crate::playback::ReadingTimer::default(),
            book_audio: None,
            recorded_set: false,
            recorded_reading: false,
            book_rate_said: false,
            clip_player: None,
            speech_caps,
            view: Viewport::default(),
            self_voicing: config.self_voicing,
            window_modes: None,
            backend_name: config.backend_name,
            spoken_log: Vec::new(),
            edit: None,
            save_then: None,
            suggested_path: None,
            save_as_replace_confirmed: false,
            replace_query: None,
            search: crate::SearchOptions::default(),
            pending_item: None,
            pending_confirm: None,
            pending_import: None,
            frontend_choice: None,
            recovery: Vec::new(),
            untitled: 0,
            last_position_save: None,
            prompt_purpose: PromptPurpose::Find,
            library_sync,
            themes: textweaver_theme::Registry::builtin(),
            rsvp: None,
            pending_disk: None,
            overwrite_confirmed: false,
            last_disk_check: None,
            snapshot_trouble: false,
            pending_list_delete: None,
            pending_colors_reset: false,
            pending_cw_profiles_reset: false,
            drawn_colors: None,
            system_colors_win: false,
            voices: crate::voice::VoicesState::default(),
            clipboard: None,
            clipboard_secret: None,
            system_clipboard: None,
            image_clipboard: None,
            paste_job: None,
            writer: crate::writer::Writer::spawn(wake.clone()),
            pending_saves: Vec::new(),
            disk_check_pending: false,
            voices_pending: false,
            restart: crate::restart::Restart::default(),
            library_scan: None,
            details_form: None,
            details_load: None,
            access_mode,
            screen_say_all: None,
            authoring: crate::authoring_state::Authoring::default(),
            math_explore: None,
            preview_server: None,
            study,
            wake,
            live_hub: None,
            depth: 0,
            background_open_bytes: crate::opening::BACKGROUND_OPEN_BYTES,
            spell_count: None,
            list_model: None,
            prompt_model: None,
            answers: std::collections::HashMap::new(),
            opening: None,
            settings_screen: None,
            pending_prompt_text: None,
            pending_prompt_secret: false,
            pending_prompt_shown: false,
            prompt_show_key: None,
            pending_list_focus: None,
            announce_list_focus: true,
            list_reshow_quiet: false,
            cards: crate::cards::CardsState::default(),
            menu: crate::menu::MenuState::default(),
            dictation: crate::dictation::DictationSlot::default(),
            cw: crate::cw::CwState::default(),
            cw_keying: None,
            cw_typing: crate::cw_typing::CwTyping::default(),
            cw_input: crate::cw_source::CwInput::default(),
            cw_setup: Default::default(),
            midi_inputs: None,
            device_lists: crate::device_lists::DeviceLists::default(),
            cw_practice: crate::cw_practice::CwPracticeState::default(),
            cw_tree: None,
            cw_tree_rows_read: false,
            cw_tree_sizes: false,
            cw_tree_engine_owed: false,
            cw_comfort: None,
            browse: crate::browse::BrowseState::new(),
            batch: crate::batch::BatchState::default(),
            audio: crate::audio_export::AudioState::default(),
            dialog_generation: 0,
            frame_cache: crate::frame_cache::FrameCaches::default(),
            sync: crate::sync::SyncState::default(),
            fonts: crate::font_download::FontDownloads::default(),
            components: crate::components::ComponentsState::default(),
            live_passwords: crate::source_passwords::LivePasswords::default(),
            live_wire: crate::live::LiveWire::default(),
            #[cfg(feature = "catalogs")]
            catalog_servers: crate::catalog_servers::ServersState::default(),
            updates: crate::updates::UpdatesState::default(),
            #[cfg(feature = "catalogs")]
            catalog_browse: crate::catalog_browse::Browser::default(),
            #[cfg(feature = "catalogs")]
            position_sync: crate::position_sync::PositionSync::default(),
            #[cfg(feature = "catalogs")]
            catalog_check: crate::catalog_check::Checker::default(),
            #[cfg(feature = "catalogs")]
            catalog_downloads: crate::catalog_download::Downloads::default(),
            relations: crate::relations::RelationsState::default(),
            vault: crate::vault::VaultState::default(),
        };
        if app.paths.is_some() {
            // The writers find a downloaded Lexend by name.
            crate::font_download::use_downloaded_fonts(app.paths.as_ref());
        }
        crate::browse::register(&mut app);
        app.apply_voice_settings();
        app.load_themes();
        crate::dictation::register(&mut app);
        crate::batch::register(&mut app);
        crate::audio_export::register(&mut app);
        crate::components::register(&mut app);
        crate::updates::register(&mut app);
        crate::live::wire::register(&mut app);
        crate::cw_learning::register(&mut app);
        crate::catalogs::register(&mut app);
        // A server whose address was changed by hand since it was saved
        // loses the consents given for the old one.
        #[cfg(feature = "catalogs")]
        app.catalog_check_origins();
        if features_from_rule {
            app.settings_dirty = true;
            app.say_features_turned_on();
        }
        app
    }

    /// The open document, if any.
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// The current mode.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The action waiting for a yes or no, if any. While one is pending the
    /// frontend sends every key press as a [`Command::Confirm`].
    pub fn pending_confirmation(&self) -> Option<ActionId> {
        self.pending_confirm
    }

    /// True while a yes-or-no question is open: an action's
    /// ([`pending_confirmation`](Self::pending_confirmation)) or a settings
    /// import's. The frontend then sends every key press as a
    /// [`Command::Confirm`].
    pub fn confirmation_pending(&self) -> bool {
        #[cfg(feature = "catalogs")]
        {
            if self.catalog_browse.question.is_some()
                || self.position_sync.question.is_some()
                || self.catalog_download_question_open()
            {
                return true;
            }
        }
        self.pending_confirm.is_some()
            || self.pending_import.is_some()
            || self.pending_disk.is_some()
            || self.pending_list_delete.is_some()
            || self.pending_colors_reset
            || self.pending_cw_profiles_reset
            || self.authoring.question.is_some()
            || self.study.question.is_some()
            || self.study.stats_question
            || self.voices.question.is_some()
            || self.dictation.question
            || self.batch_question()
            || self.audio_question()
            || self.sync.question.is_some()
            || self.fonts.question.is_some()
            || self.components.question.is_some()
            || self.updates.question.is_some()
            || self.catalog_question_open()
    }

    /// True while a saved catalog server's question is open
    /// (crate::catalog_servers).
    fn catalog_question_open(&self) -> bool {
        #[cfg(feature = "catalogs")]
        {
            self.catalog_question_pending()
        }
        #[cfg(not(feature = "catalogs"))]
        {
            false
        }
    }

    /// What a yes to the open question destroys, if anything: the window
    /// puts this verb on the confirming button and focuses No. Follows the
    /// order in which [`Command::Confirm`] answers the questions, so the
    /// verb is the one for the question a yes would answer.
    pub fn destructive_question(&self) -> Option<crate::command::DestructiveVerb> {
        use crate::command::DestructiveVerb as V;
        use crate::disk::DiskQuestion;
        #[cfg(feature = "catalogs")]
        {
            // A catalog's question destroys nothing, nor does position
            // sync's, nor a download's.
            if self.catalog_browse.question.is_some()
                || self.position_sync.question.is_some()
                || self.catalog_download_question_open()
            {
                return None;
            }
        }
        if let Some(q) = &self.pending_disk {
            return match q {
                DiskQuestion::Overwrite { .. } | DiskQuestion::SaveAsOver { .. } => {
                    Some(V::Replace)
                }
                DiskQuestion::Reload { .. } => None,
            };
        }
        if matches!(
            self.authoring.question,
            Some(crate::authoring_state::Question::ReplaceExport(..))
        ) {
            return Some(V::Replace);
        }
        if self.pending_import.is_some() || self.authoring.question.is_some() {
            return None;
        }
        if self.study.stats_question {
            return Some(V::Remove);
        }
        if self.study.question.is_some() {
            // The other study question: delete a profile.
            return Some(V::Delete);
        }
        if let Some(q) = &self.voices.question {
            return matches!(q, crate::voice::VoiceQuestion::Remove(..)).then_some(V::Remove);
        }
        if self.dictation.question
            || self.batch_question()
            || self.audio_question()
            || self.sync.question.is_some()
            || self.fonts.question.is_some()
            || self.updates.question.is_some()
        {
            return None;
        }
        if let Some(q) = &self.components.question {
            return matches!(q, crate::components::Question::Remove(_)).then_some(V::Remove);
        }
        if self.updates.question.is_some() || self.pending_colors_reset {
            return None;
        }
        if self.pending_cw_profiles_reset {
            return Some(V::Delete);
        }
        #[cfg(feature = "catalogs")]
        if self.catalog_question_pending() {
            return self.catalog_question_forgets().then_some(V::Remove);
        }
        if let Some((kind, _)) = &self.pending_list_delete {
            return Some(match kind {
                ListKind::Highlights(_) | ListKind::Relations(_) | ListKind::Cards(_) => V::Remove,
                _ => V::Delete,
            });
        }
        (self.pending_confirm == Some(ActionId::DeleteNote)).then_some(V::Delete)
    }

    /// The window's close button, Alt+F4, or the system closing the window:
    /// quits as Quit does, without its "Quit textweaver?" question (the
    /// user already chose to close), but unsaved edits still ask Save,
    /// Discard or Cancel first, and Cancel keeps the window open. Returns
    /// [`Effect::Quit`] when the window may close now.
    pub fn close_requested(&mut self) -> Vec<Effect> {
        // A question still open (Quit's own, say) is dropped: closing is
        // the answer.
        self.pending_confirm = None;
        self.dictation_finish_then(Self::quit)
    }

    /// Answers a pending confirmation.
    fn confirm(&mut self, answer: crate::command::Confirm) -> Vec<Effect> {
        use crate::command::Confirm;
        #[cfg(feature = "catalogs")]
        {
            if self.catalog_browse.question.is_some() {
                return self.catalog_confirm(answer);
            }
            if self.position_sync.question.is_some() {
                return self.confirm_position_sync(answer);
            }
            if self.catalog_download_question_open() {
                return self.catalog_download_confirm(answer);
            }
        }
        if self.pending_disk.is_some() {
            return self.confirm_disk(answer);
        }
        if self.pending_import.is_some() {
            return self.confirm_import(answer);
        }
        if self.authoring.question.is_some() {
            return self.confirm_authoring(answer);
        }
        if self.study.question.is_some() || self.study.stats_question {
            return self.confirm_study(answer);
        }
        if self.voices.question.is_some() {
            return self.confirm_voice(answer);
        }
        if self.dictation.question {
            return self.confirm_dictation(answer);
        }
        if self.batch_question() {
            return self.confirm_batch(answer);
        }
        if self.audio_question() {
            return self.confirm_audio(answer);
        }
        if self.sync.question.is_some() {
            return self.confirm_sync(answer);
        }
        if self.fonts.question.is_some() {
            return self.confirm_font(answer);
        }
        if self.components.question.is_some() {
            return self.confirm_component(answer);
        }
        if self.updates.question.is_some() {
            return self.confirm_update(answer);
        }
        #[cfg(feature = "catalogs")]
        if self.catalog_question_pending() {
            return self.confirm_catalog(answer);
        }
        if self.pending_colors_reset {
            return self.confirm_colors_reset(answer);
        }
        if self.pending_cw_profiles_reset {
            return self.confirm_cw_profiles_reset(answer);
        }
        if let Some((kind, n)) = self.pending_list_delete.clone() {
            return match answer {
                Confirm::Yes => {
                    self.pending_list_delete = None;
                    self.list = Some(kind.clone());
                    match kind {
                        ListKind::Highlights(f) => match self.highlight_at_row(f.as_deref(), n) {
                            Some(i) => self.delete_highlight(i, f),
                            None => vec![Effect::Redraw],
                        },
                        ListKind::Changes(rows) => self.delete_comment_row(&rows, n),
                        ListKind::Relations(l) => self.remove_relation(&l, n),
                        ListKind::Cards(ids) => self.delete_card_row(&ids, n),
                        _ => self.delete_note(n),
                    }
                }
                Confirm::No => {
                    self.pending_list_delete = None;
                    let msg = self.msg("common-kept");
                    self.tell(&msg);
                    match kind {
                        ListKind::Highlights(f) => self.list_highlights_named(f),
                        ListKind::Changes(_) => self.list_changes(),
                        ListKind::Relations(l) => self.reshow_relations(&l),
                        ListKind::Cards(_) => self.list_cards(),
                        _ => self.notes_command(NoteCommand::List),
                    }
                }
                Confirm::Repeat => {
                    let question = self.msg(list_delete_question(&kind));
                    self.ask(&question);
                    vec![Effect::Redraw]
                }
            };
        }
        let Some(a) = self.pending_confirm else {
            return vec![Effect::Redraw];
        };
        match answer {
            Confirm::Yes => {
                self.pending_confirm = None;
                self.run_action(a)
            }
            Confirm::No => {
                self.pending_confirm = None;
                let msg = self.msg("common-cancelled");
                self.tell(&msg);
                vec![Effect::Redraw]
            }
            Confirm::Repeat => {
                let question = self
                    .confirmation_question(a)
                    .unwrap_or_else(|| self.msg("common-press-y-or-n"));
                self.ask(&question);
                vec![Effect::Redraw]
            }
        }
    }

    /// The key bindings.
    pub fn keymap(&self) -> &Keymap {
        &self.keymap
    }

    /// The settings.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Where state is persisted, if anywhere.
    pub fn paths(&self) -> Option<&Paths> {
        self.paths.as_ref()
    }

    /// The status line: the latest announcement. Frontends draw it as their
    /// status line, which terminal screen readers read as it changes.
    pub fn status(&self) -> &StatusLineAnnouncer {
        &self.status
    }

    /// The status line text, or an empty string.
    pub fn status_text(&self) -> &str {
        self.status.current.as_deref().unwrap_or("")
    }

    /// True while the status line shows an error. The text already begins
    /// with the word "Error:"; frontends add the theme's error color and
    /// bold, so color is never the only mark.
    pub fn status_is_error(&self) -> bool {
        self.error_seq == Some(self.status.seq) && !self.status_text().is_empty()
    }

    /// Name of the speech backend in use.
    pub fn backend_name(&self) -> &str {
        &self.backend_name
    }

    /// The viewport: size and first visible line.
    pub fn viewport(&self) -> Viewport {
        self.view
    }

    /// Every range the reading highlight has covered, oldest first (capped at
    /// [`App::SPOKEN_LOG_LIMIT`]; cleared when a document opens). Frontends
    /// and tests use it to check highlighting against what was spoken.
    pub fn spoken_log(&self) -> &[CharRange] {
        &self.spoken_log
    }

    /// Announces `text` on the status line and through the announcer.
    ///
    /// Frontends use this for changes only they know about (a list item
    /// gaining focus, a help screen opening), so every change is announced
    /// the same way.
    pub fn announce(&mut self, text: &str, priority: Priority) {
        self.say_at(text, Verbosity::Low, priority);
    }

    /// Announces `text` after whatever is being announced, without
    /// interrupting it: the first item of a list after the list's
    /// introduction. The status line shows both.
    pub fn announce_queued(&mut self, text: &str, priority: Priority) {
        if text.is_empty() {
            return;
        }
        // Keys named in the message: written for the status line and the
        // screen reader, spoken for textweaver's voice (crate::help).
        self.remember_message(text, true);
        let written = crate::help::written_text(text);
        let route = self.route(Channel::Message);
        if route.status {
            let text = self.screen_text(&written);
            let shown = match self.status.current.as_deref() {
                Some(before) if !before.is_empty() => format!("{before} {text}"),
                _ => text,
            };
            self.status.announce(&shown, priority);
        }
        self.announcer.announce(&written, priority);
        let reading = matches!(self.playback, Playback::Reading);
        if route.speak && (!reading || priority == Priority::Assertive) {
            self.voice_message(crate::help::spoken_text(text).into_owned(), SayMode::Queue);
        }
    }

    /// Announces at a minimum verbosity. Spoken announcements never
    /// interrupt reading unless assertive. The accessibility mode decides
    /// whether a message is spoken, shown on the status line, or both
    /// ([`Channel::Message`]; with a screen reader it is only shown).
    /// As an answer to what the user did ([`Importance::Answer`]), which
    /// the interface announcement level never silences.
    pub(crate) fn say_at(&mut self, text: &str, min: Verbosity, priority: Priority) {
        self.say_kind(text, min, priority, Importance::Answer);
    }

    /// [`say_at`](Self::say_at) for a message of kind `importance`: said
    /// only when `[accessibility] interface_announcements` lets it through
    /// (crate::announce). Every message reaches the user through here,
    /// [`announce_queued`](Self::announce_queued), or [`show`](Self::show).
    pub(crate) fn say_kind(
        &mut self,
        text: &str,
        min: Verbosity,
        priority: Priority,
        importance: Importance,
    ) {
        self.say_kind_voiced(text, min, priority, importance, None);
    }

    /// [`say_kind`](Self::say_kind), choosing textweaver's own voice:
    /// `None` speaks as the accessibility mode routes every message;
    /// `Some(on)` speaks only when `on`, in self-voicing and hybrid modes
    /// (never in screen-reader mode, where textweaver does not speak), as
    /// a live document's new entries are ([`App::say_live_entry`]). The
    /// status line and the announcer get the message either way.
    pub(crate) fn say_kind_voiced(
        &mut self,
        text: &str,
        min: Verbosity,
        priority: Priority,
        importance: Importance,
        voice: Option<bool>,
    ) {
        let current = self.settings.speech.verbosity;
        if current < min || text.is_empty() || !self.interface_allows(importance) {
            return;
        }
        self.remember_message(text, false);
        let written = crate::help::written_text(text);
        let route = self.route(Channel::Message);
        if route.status {
            let shown = self.screen_text(&written);
            let shown = self.after_screen_sentence(shown, priority);
            self.status.announce(&shown, priority);
        }
        self.announcer.announce(&written, priority);
        let reading = matches!(self.playback, Playback::Reading);
        let speak = match voice {
            None => route.speak,
            Some(on) => on && self.access_mode != AccessMode::ScreenReader && self.has_voice(),
        };
        if speak && (!reading || priority == Priority::Assertive) {
            self.voice_message(
                crate::help::spoken_text(text).into_owned(),
                SayMode::Announce,
            );
        }
    }

    /// During a screen say-all, a polite message follows the sentence on
    /// the status line, two blanks apart, so the sentence being read stays
    /// first on the Braille line (as a waiting question already leads).
    /// Assertive messages, and everything outside a screen say-all, show
    /// alone.
    fn after_screen_sentence(&mut self, shown: String, priority: Priority) -> String {
        let Some(sa) = self.screen_say_all else {
            return shown;
        };
        if priority != Priority::Polite {
            return shown;
        }
        let sentence = self.narrated(sa.sentence);
        if sentence.is_empty() || sentence == shown {
            return shown;
        }
        format!("{sentence}  {shown}")
    }

    /// Announces an essential message (errors, "no next heading").
    pub(crate) fn tell(&mut self, text: &str) {
        self.say_at(text, Verbosity::Low, Priority::Polite);
    }

    /// [`tell`](Self::tell) `text`, said whole by the voice and the screen
    /// reader, with the status line showing `shown` in its place: a long
    /// line is heard in full and shown cut to one Braille line. A message
    /// that does not reach the status line leaves it as it was.
    pub(crate) fn tell_shown(&mut self, text: &str, shown: &str) {
        let before = self.status.seq;
        self.tell(text);
        if text == shown || self.status.seq == before {
            return;
        }
        let written = crate::help::written_text(shown);
        let line = self.screen_text(&written);
        let line = self.after_screen_sentence(line, Priority::Polite);
        // The same announcement, shown shorter: the text is replaced, not
        // announced again.
        self.status.current = Some(line);
    }

    /// Announces a structural or state detail (Normal verbosity), a
    /// routine confirmation ([`Importance::Routine`]).
    pub(crate) fn note(&mut self, text: &str) {
        self.say_kind(
            text,
            Verbosity::Normal,
            Priority::Polite,
            Importance::Routine,
        );
    }

    /// Announces an error ([`Importance::Error`], never silenced). The
    /// message begins with the word "Error:" (in the interface language),
    /// so it reads as an error by ear and on a Braille display, and the
    /// status line is marked as an error ([`status_is_error`](Self::status_is_error)).
    pub(crate) fn error(&mut self, text: &str) {
        let marked = self.error_text(text);
        self.say_kind(
            &marked,
            Verbosity::Low,
            Priority::Assertive,
            Importance::Error,
        );
        if self.status_text() == self.screen_text(&crate::help::written_text(&marked)) {
            self.error_seq = Some(self.status.seq);
        }
    }

    /// Announces a warning that is not an error, such as a speech engine
    /// fallback: never silenced and assertive like [`error`](Self::error),
    /// but without the word "Error:", since the work goes on.
    pub(crate) fn warn(&mut self, text: &str) {
        self.say_kind(text, Verbosity::Low, Priority::Assertive, Importance::Error);
    }

    /// `text` with the localized "Error:" in front, unless it is there.
    pub(crate) fn error_text(&self, text: &str) -> String {
        let prefix = self.msg_args("message-error", &args!["message" => ""]);
        let word = prefix.trim();
        if word.is_empty() || text.trim_start().starts_with(word) {
            return text.to_owned();
        }
        self.msg_args("message-error", &args!["message" => text])
    }

    /// Asks a yes-or-no question ("Quit textweaver? y or n"). Assertive, so
    /// it is spoken even while textweaver is reading aloud: the next key
    /// press answers it, so the user must hear it (usability pass,
    /// the terminal usability research). Never silenced.
    pub(crate) fn ask(&mut self, question: &str) {
        self.say_kind(
            question,
            Verbosity::Low,
            Priority::Assertive,
            Importance::Question,
        );
    }

    /// A list, prompt, or dialog closed: its closing message ("Settings
    /// closed.", "Canceled.") is said as `importance` at verbosity `min`.
    /// When the verbosity or the interface announcements keep it quiet, it
    /// still replaces the status line, without speech or the announcer, so
    /// a Braille display never keeps the closed list's last row.
    pub(crate) fn say_closed(&mut self, text: &str, min: Verbosity, importance: Importance) {
        let before = self.status.seq;
        self.say_kind(text, min, Priority::Polite, importance);
        if self.status.seq == before && !text.is_empty() {
            let written = crate::help::written_text(text);
            let shown = self.screen_text(&written);
            self.status.announce(&shown, Priority::Polite);
        }
    }

    /// Shows `text` on the status line only (used while reading, when the
    /// reading itself is the audible feedback).
    pub(crate) fn show(&mut self, text: &str) {
        self.remember_message(text, false);
        let written = crate::help::written_text(text);
        let shown = self.screen_text(&written);
        self.status.announce(&shown, Priority::Polite);
        self.announcer.announce(&written, Priority::Polite);
    }

    /// Opens a document and makes it current. The previous document's
    /// position is saved first.
    pub fn open(&mut self, path: &Path) -> Result<Vec<Effect>, AppError> {
        // A JSON log saved from a live document opens in the log view; a
        // live source file opens the live source form.
        if let Some(effects) = self.open_live_file(path) {
            return Ok(effects);
        }
        // Taken before reading, so a change made while loading is noticed.
        let stamp = crate::disk::FileStamp::of(path);
        let doc = self
            .registry
            .load(&Source::Path(path.to_owned()), &self.load_options())?;
        Ok(self.adopt_loaded(path, doc, stamp, None))
    }

    /// Makes a document loaded from `path` current: the second half of
    /// [`open`](Self::open), shared with opening in the background, which
    /// passes the text's stamp it computed on the loading thread.
    pub(crate) fn adopt_loaded(
        &mut self,
        path: &Path,
        mut doc: Document,
        stamp: Option<crate::disk::FileStamp>,
        text: Option<textweaver_store::TextStamp>,
    ) -> Vec<Effect> {
        if doc.meta.path.is_none() {
            doc.meta.path = Some(path.to_owned());
        }
        let title = doc.meta.title.clone().unwrap_or_else(|| {
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string())
        });
        let key = DocKey::for_path(path);
        // The recent list and the bookshelf, on the writer.
        let details = self.record_library_open_doc(path, &title, &doc);
        let rope = doc.text().clone();
        let braille = crate::braille_file::untranslated_braille(&doc);
        let headings_only = textweaver_formats::warnings(&doc.meta)
            .iter()
            .any(|w| w == textweaver_formats::daisy2::NO_TEXT_WARNING);
        let effects = self.open_document_stamped(doc, key, title, text);
        if braille {
            self.say_braille_untranslated(path);
        }
        if headings_only {
            // A DAISY book with only headings and audio: said in the
            // interface's language, not the loader's English.
            let msg = self.msg("daisy-headings-only");
            self.tell(&msg);
        }
        if let Some(s) = self.session.as_mut() {
            s.disk = stamp;
        }
        // Its sync id, and with sync on, what other computers have of it.
        self.sync_document_opened(path, Some(rope), details);
        // Its place on a position sync server, in the background.
        #[cfg(feature = "catalogs")]
        self.position_sync_opened();
        effects
    }

    /// Makes an already loaded document current (tests, in-memory sources).
    /// Saved state for `key` is restored when persistence is configured.
    ///
    /// Callers resolve unsaved edits first ([`Command::Open`] asks); as a
    /// safety net, edit mode is dropped here without saving, keeping its
    /// recovery snapshot.
    pub fn open_document(&mut self, doc: Document, key: DocKey, title: String) -> Vec<Effect> {
        self.open_document_stamped(doc, key, title, None)
    }

    /// [`open_document`](Self::open_document) with the text's stamp, when
    /// the loading thread computed it (15 to 30 ms on 10 MB, off the input
    /// thread); `None` computes it here.
    pub(crate) fn open_document_stamped(
        &mut self,
        doc: Document,
        key: DocKey,
        title: String,
        text: Option<textweaver_store::TextStamp>,
    ) -> Vec<Effect> {
        // A live document closing stops its source and writes its log.
        self.live_leave();
        self.dictation_finish();
        if self.edit.take().is_some() {
            log::warn!("a document was opened over unsaved edit mode");
        }
        if self.session.is_some() {
            if let Err(e) = self.save_position() {
                log::warn!("cannot save position: {e}");
            }
            self.flush_library_sync();
            self.stats_flush();
            self.sync_leave_document();
            #[cfg(feature = "catalogs")]
            self.position_sync_leave();
        }
        self.stop_speech();
        self.rsvp = None;
        self.mode = Mode::Browse;
        self.return_mode = Mode::Browse;
        self.last_position_save = None;
        self.list = None;
        self.spoken_log.clear();
        let mut s = Session::new(doc, key, title, self.settings.reading.nav_history_size);
        s.text_stamp = Some(text.unwrap_or_else(|| crate::relocate::text_stamp(&s.doc)));
        // A state save still queued (the previous document's, or this
        // one's on a reload) is newer than the file: read it from the
        // writer rather than wait for the disk on the input thread.
        let mut loaded = self.state_store().and_then(|store| {
            self.writer
                .queued_state(&store, &s.key)
                .or_else(|| store.load(&s.key))
        });
        let mut relocated = None;
        if let Some(state) = loaded.as_mut() {
            let mut changed = false;
            // The file changed outside textweaver: find every position,
            // bookmark, note, and highlight again (crate::relocate).
            if let Some(now) = &s.text_stamp
                && crate::relocate::needs_relocation(state, now, &s.doc)
            {
                relocated = crate::relocate::relocate(state, &s.doc).message(self.cat());
                changed = true;
            }
            if changed && let Some(store) = self.state_store() {
                self.writer.send(crate::writer::Job::State {
                    store,
                    key: s.key.clone(),
                    state: Box::new(state.clone()),
                    sync: None,
                    note: crate::writer::StateNote::Quiet,
                });
            }
        }
        let resume = match s.doc.meta.path.clone() {
            Some(path) => self.resume_point(&path, loaded.as_ref()),
            None => loaded
                .as_ref()
                .map(|st| st.position)
                .filter(|p| *p > CharPos::ZERO)
                .map(|pos| crate::library::ResumePoint {
                    pos,
                    synced: false,
                    unresolved: false,
                    other: None,
                }),
        };
        if self.paths.is_some()
            && let Some(state) = loaded
        {
            for &h in &state.history {
                s.history.record(h.clamp_to(s.doc.len_chars()));
            }
            s.bookmarks = state.bookmarks.clone();
            s.bookmarks.sort_by_key(|b| b.pos);
            let len = s.doc.len_chars();
            for b in &mut s.bookmarks {
                b.pos = b.pos.clamp_to(len);
            }
            s.notes = state.notes.clone();
            for n in &mut s.notes {
                n.range = n.range.clamp_to(len);
            }
            s.notes.sort_by_key(|n| (n.range.start, n.range.end));
            s.highlights = state.highlights.clone();
            for h in &mut s.highlights {
                h.range = h.range.clamp_to(len);
            }
            s.highlights.retain(|h| !h.range.is_empty());
            s.highlights.sort_by_key(|h| (h.range.start, h.range.end));
            s.saved = state;
        }
        // Word comments and ODT annotations become notes (W4c2).
        crate::notes::add_document_comments(&mut s.notes, &s.doc);
        let mut resumed = None;
        if let Some(r) =
            resume.filter(|r| self.settings.reading.auto_resume && r.pos > CharPos::ZERO)
        {
            s.cursor = text_util::first_word_at_or_after(&s.doc, r.pos.clamp_to(s.doc.len_chars()));
            resumed = Some((text_util::percent(&s.doc, s.cursor), r));
        }
        let title = s.title.clone();
        // The previous document closes: its preview server and math
        // exploration end.
        self.close_preview();
        self.math_explore = None;
        self.session = Some(s);
        self.follow_document_language();
        self.stats_open();
        self.view.top_line = 0;
        self.scroll_to_cursor();
        // A large Markdown file's source structure, for a quick Ctrl+E.
        self.prefetch_structure();
        // Opened by a link, Back, or Forward: at the heading or the place
        // left, said as such (crate::links).
        let arrived = self.link_arrival();
        let msg = match (arrived, resumed) {
            (Some(said), _) => said,
            (None, Some((p, r))) if r.synced => self.msg_args(
                "open-resumed-synced",
                &args!["title" => title.as_str(), "pct" => p],
            ),
            (None, Some((p, _))) => self.msg_args(
                "open-resumed",
                &args!["title" => title.as_str(), "pct" => p],
            ),
            (None, None) => self.msg_args("open-opened", &args!["title" => title.as_str()]),
        };
        let msg = match relocated {
            Some(moved) => format!("{msg} {moved}"),
            None => msg,
        };
        // An Obsidian note's front matter: "Properties: 3." (the key `f`
        // lists them; crate::vault).
        let msg = match self.properties_count_message() {
            Some(props) => format!("{msg} {props}"),
            None => msg,
        };
        self.tell(&msg);
        // "Ask" asks about the library folder's other place (ADR-0049,
        // problem 1: it used to keep this computer's without asking).
        if let Some((_, r)) = resumed
            && r.unresolved
            && let Some(other) = r.other
        {
            self.sync_ask_sidecar_place(other);
        }
        // The reading queue opened this document to read it (`[reading]
        // after_end`, crate::queue); any other open drops its offer.
        let opened = self.session.as_ref().and_then(|s| s.doc.meta.path.clone());
        let queued = self.queue_opened(opened.as_deref());
        if self.settings.speech.auto_play || queued {
            self.read_from_cursor();
        }
        vec![Effect::Redraw]
    }

    /// The speech pipeline's settings, with the open document's language
    /// for MathCAT's rules (ADR-0029).
    pub(crate) fn speech_normalization(&self) -> textweaver_speech::NormalizeConfig {
        let mut n = textweaver_engines::service_config(&self.settings).normalize;
        n.math_language = self
            .session
            .as_ref()
            .and_then(|s| s.doc.meta.language.clone());
        n
    }

    /// MathCAT reads math in the document's language: a newly opened
    /// document passes its language to the speech pipeline. Nothing
    /// changes with textweaver's own math speech, which is English only.
    fn follow_document_language(&mut self) {
        if self.settings.reading.math_engine != textweaver_store::MathEngine::Builtin {
            self.speech.set_normalization(self.speech_normalization());
        }
    }

    pub(crate) fn state_store(&self) -> Option<StateStore> {
        self.paths.as_ref().map(|p| StateStore::new(p.state_dir()))
    }

    /// The position the reader is on: the spoken word while reading, else
    /// the cursor.
    pub fn reading_position(&self) -> Option<CharPos> {
        let s = self.session.as_ref()?;
        Some(match (&self.playback, s.spoken) {
            (Playback::Reading, Some(r)) => r.start,
            _ => s.cursor,
        })
    }

    /// Saves the reading position, history, bookmarks, notes, and
    /// highlights of the open document (a no-op without persistence, and
    /// while editing, when positions are in the source text; leaving edit
    /// mode saves them).
    ///
    /// The file is written by the background writer: this returns at once,
    /// and a failure is logged when the writer reports it (Phase 2). The
    /// `Result` is kept for callers written before; it is always `Ok`.
    pub fn save_position(&mut self) -> Result<(), AppError> {
        self.save_state(crate::writer::StateNote::Quiet);
        Ok(())
    }

    /// Changes settings from outside the command loop (a frontend's own
    /// dialog, such as the GUI's font chooser) and queues their save at
    /// once, so the app's copy and the file agree and a later save cannot
    /// undo the change. The writer thread writes the file (Wave 3); a
    /// failure is announced on a later tick, so the `Result` is always
    /// `Ok`.
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) -> Result<(), AppError> {
        change(&mut self.settings);
        self.settings_dirty = true;
        // A send waiting in a server's gate stops if sending is no
        // longer allowed as it was built (crate::position_sync).
        #[cfg(feature = "catalogs")]
        self.position_sync_recheck();
        self.save_settings()
    }

    /// Queues a save of the settings if they changed since loading
    /// (explicit changes only). The writer thread writes `settings.toml`
    /// (Wave 3: a key press never waits for it), newer saves queued
    /// together collapse into one, and a failure is announced on a later
    /// [`tick`](Self::tick). Always `Ok`; the `Result` is kept for callers
    /// written before.
    pub fn save_settings(&mut self) -> Result<(), AppError> {
        if !self.settings_dirty {
            return Ok(());
        }
        // What the file gets: an "on" only the record rule gave is left out
        // (crate::cw_learning).
        let saved = self.settings_as_saved(&self.settings);
        // A change undone before it was saved (rate up, then down) leaves
        // nothing to write.
        if saved == self.settings_loaded {
            self.settings_dirty = false;
            return Ok(());
        }
        self.settings_saved_at = Some(Instant::now());
        if let Some(paths) = &self.paths {
            self.writer.send(crate::writer::Job::Settings {
                store: SettingsStore::new(paths.clone()),
                settings: Box::new(saved.clone()),
                base: Box::new(std::mem::replace(&mut self.settings_loaded, saved)),
            });
            // Sync weighs a setting changed here by when it was saved.
            self.sync.settings_saved_ms = textweaver_sync::wall_ms();
        }
        self.settings_dirty = false;
        Ok(())
    }

    /// [`save_settings`](Self::save_settings), at most once per
    /// [`SETTINGS_SAVE_INTERVAL`]: a change made sooner after the last
    /// save stays pending, and [`tick`](Self::tick) or quitting saves it.
    /// Holding a key that changes a setting (the rate) writes the file
    /// about once a second instead of on every repeat.
    pub(crate) fn save_settings_throttled(&mut self, now: Instant) -> Result<(), AppError> {
        let recent = self
            .settings_saved_at
            .is_some_and(|t| now.saturating_duration_since(t) < SETTINGS_SAVE_INTERVAL);
        if recent && self.settings_as_saved(&self.settings) != self.settings_loaded {
            return Ok(());
        }
        self.save_settings()
    }

    /// Saves everything and stops speech: what quitting does. Waits for the
    /// background writer (at most ten seconds, saying so when it takes more
    /// than a moment). Safe to call more than once.
    pub fn shutdown(&mut self) {
        self.live_leave();
        self.live_broker_shutdown();
        self.dictation_shutdown();
        if let Err(e) = self.save_position() {
            log::warn!("cannot save position: {e}");
        }
        if let Err(e) = self.save_settings() {
            log::warn!("cannot save settings: {e}");
        }
        self.stats_flush();
        self.flush_library_sync();
        self.sync_leave_document();
        #[cfg(feature = "catalogs")]
        self.position_sync_shutdown();
        self.stop_speech();
        self.close_preview();
        self.cw_practice_shutdown();
        self.finish_writes();
        self.finish_update_on_close();
    }

    /// Handles one command. Settings changed by it are saved (on the writer
    /// thread). The list and prompt models ([`App::list_model`],
    /// [`App::prompt_model`]) follow the effects returned.
    pub fn dispatch(&mut self, cmd: Command) -> Vec<Effect> {
        // Any command but a tick ends the keyed run (crate::cw_typing).
        self.cw_typing_command(&cmd);
        let edits_text = matches!(
            cmd,
            Command::Insert(_)
                | Command::DeleteBack
                | Command::DeleteForward
                | Command::MoveCaret { .. }
                | Command::ReplaceRange { .. }
                | Command::Tick
                | Command::Resize { .. }
        );
        let item_command = matches!(
            cmd,
            Command::DeleteItem(_) | Command::RenameItem(_) | Command::MarkItem(_)
        );
        self.entry(|app| {
            app.close_models_for(&cmd);
            let effects = app.dispatch_inner(cmd);
            if item_command {
                app.close_list_unless_reshown(&effects);
            }
            if app.edit.is_some() && !edits_text {
                // A navigation or search moved the cursor: the caret follows.
                app.sync_editor_caret();
            }
            if app.settings_dirty
                && let Err(e) = app.save_settings_throttled(Instant::now())
            {
                let msg = app.msg_args("settings-save-failed", &args!["error" => e.to_string()]);
                app.error(&msg);
            }
            app.send_snapshot_ops();
            effects
        })
    }

    /// Runs a public entry point: the list and prompt models adopt the
    /// effects once, at the outermost call (entry points call each other).
    /// Keys named in list items reach the frontend in their written form.
    pub(crate) fn entry(&mut self, f: impl FnOnce(&mut Self) -> Vec<Effect>) -> Vec<Effect> {
        self.depth += 1;
        let said_before = self.messages_said;
        let dialog_before = self.dialog_key();
        let effects = f(self);
        self.depth -= 1;
        if self.depth == 0 {
            self.adopt(&effects, self.messages_said != said_before);
            self.track_dialogs(dialog_before);
            return crate::list_model::without_key_marks(effects);
        }
        effects
    }

    /// Opens `path` (after edit mode was resolved), announcing failures: a
    /// large file in the background (crate::opening).
    pub(crate) fn dispatch_open(&mut self, path: &Path) -> Vec<Effect> {
        self.open_maybe_in_background(path)
    }

    pub(crate) fn dispatch_inner(&mut self, cmd: Command) -> Vec<Effect> {
        match cmd {
            Command::ListKey(key) => match self.open_question_answer(key) {
                Some(answer) => self.confirm(answer),
                None => self.list_key(key),
            },
            Command::ListFocus(n) => self.list_focus(n),
            Command::VoiceControl(c) => self.voice_control(c),
            Command::PromptKey(key) => self.prompt_key(key),
            Command::ReplaceRange { range, text } => self.replace_range(range, &text),
            Command::SetSetting { path, value } => self.set_setting_command(&path, value),
            Command::Open(path) => {
                self.leave_prompt();
                self.dictation_finish();
                self.open_command(path)
            }
            Command::Action(a) if self.describing_next_key() => self.describe_action(a),
            Command::Action(a) => self.action(a),
            Command::RunCommand(a) => self.run_command(a),
            Command::Confirm(answer) => self.confirm(answer),
            Command::Insert(text) => self.insert(&text),
            Command::DeleteBack => self.delete(false),
            Command::DeleteForward => self.delete(true),
            Command::MoveCaret {
                by,
                direction,
                extend,
            } => self.move_caret(by, direction, extend),
            Command::Notes(c) => {
                self.leave_prompt();
                self.notes_command(c)
            }
            Command::DeleteItem(n) => self.delete_item(n),
            Command::MarkItem(n) => self.mark_item(n),
            Command::RenameItem(n) => self.rename_item(n),
            Command::Tick => self.tick_effects(Instant::now()),
            Command::MathStep(mv) => self.math_step(mv),
            Command::Find(pattern) => {
                self.leave_prompt();
                self.remember_answer(PromptPurpose::Find, &pattern);
                self.run_find(&pattern);
                vec![Effect::Redraw]
            }
            Command::SetSearchOptions(opts) => self.set_search_options(opts),
            Command::StartReplace { find, with } => {
                self.leave_prompt();
                self.start_replace_command(find, with)
            }
            Command::ReplaceStep(step) => self.replace_step(step),
            Command::GoTo(target) => {
                self.leave_prompt();
                self.go_to(target);
                vec![Effect::Redraw]
            }
            Command::Select(range) => {
                self.select(range);
                vec![Effect::Redraw]
            }
            Command::SetCursor(pos) => {
                self.set_cursor(pos);
                vec![Effect::Redraw]
            }
            Command::ExtendSelection(unit, dir) => {
                self.extend_selection(unit, dir);
                vec![Effect::Redraw]
            }
            Command::Answer(text) => self.answer(text),
            Command::PathChosen(path) => self.path_chosen(path),
            Command::Choose(n) => self.choose(n),
            Command::FilterList(query) => self.filter_list(query),
            Command::Resize { width, height } => {
                self.view.width = width;
                self.view.height = height;
                self.scroll_to_focus();
                vec![Effect::Redraw]
            }
            Command::Cancel => {
                if self.confirmation_pending() {
                    // Cancelling a question answers no.
                    return self.confirm(crate::command::Confirm::No);
                }
                // The file browser, opened from a prompt for a path with
                // the browse key: back to the prompt (crate::path_prompt).
                if self.list == Some(ListKind::Browse) && self.browse.prompt.is_some() {
                    return self.close_browser(true);
                }
                if self.opening.is_some() && !self.mode.is_prompt() && self.list.is_none() {
                    return self.cancel_opening();
                }
                // Escape while a component downloads, with nothing else
                // open: stops it (the next download goes on from there).
                if self.component_job_running() && !self.mode.is_prompt() && self.list.is_none() {
                    return self.cancel_component_job();
                }
                // Escape while a batch converts, with nothing else open:
                // asks before stopping it.
                if self.batch_running() && !self.mode.is_prompt() && self.list.is_none() {
                    return self.ask_stop_batch();
                }
                // The same for an audio export.
                if self.audio_running() && !self.mode.is_prompt() && self.list.is_none() {
                    return self.ask_stop_audio();
                }
                if self.mode.is_prompt() && self.prompt_purpose == PromptPurpose::SettingValue {
                    self.leave_prompt();
                    return self.cancel_setting_value();
                }
                if self.mode.is_prompt() && self.prompt_purpose == PromptPurpose::DocumentDetails {
                    return self.cancel_details();
                }
                if self.prompt_is_live_form() {
                    return self.cancel_live_form();
                }
                #[cfg(feature = "catalogs")]
                if self.prompt_is_catalog_form() {
                    return self.cancel_catalog_form();
                }
                #[cfg(feature = "catalogs")]
                if self.catalog_testing() && !self.mode.is_prompt() && self.list.is_none() {
                    return self.catalog_stop_test();
                }
                // The join code field's context menu: back to the field.
                if matches!(
                    self.list,
                    Some(ListKind::Live(crate::live::wire::LiveList::FieldMenu(_)))
                ) {
                    self.list = None;
                    return self.live_form_reopen();
                }
                if self.prompt_is_checkin() {
                    return self.cancel_live_checkin();
                }
                if self.mode.is_prompt()
                    && crate::cw_practice::practice_purpose(self.prompt_purpose)
                {
                    self.leave_prompt();
                    return self.cw_practice_stop();
                }
                #[cfg(feature = "catalogs")]
                {
                    // A catalog's prompt: back to its list.
                    if self.mode.is_prompt()
                        && crate::catalog_browse::is_own_prompt(self.prompt_purpose)
                    {
                        self.leave_prompt();
                        return self.catalog_prompt_cancelled();
                    }
                    // A catalog request with no list shown (Search all
                    // catalogs, started from its prompt): stopped.
                    if !self.mode.is_prompt() && self.list.is_none() && self.catalog_job_running() {
                        return self.catalog_cancelled();
                    }
                }
                // Escape in a section of the settings: back to the sections.
                if !self.mode.is_prompt()
                    && let Some(effects) = self.settings_back()
                {
                    return effects;
                }
                if self.mode.is_prompt() || self.list.is_some() {
                    let list = self.list.take();
                    self.leave_prompt();
                    self.save_then = None;
                    self.suggested_path = None;
                    self.replace_query = None;
                    self.pending_item = None;
                    match list {
                        Some(ListKind::Settings) => self.close_settings_screen(),
                        Some(ListKind::Recovery) => self.postpone_recovery(),
                        Some(ListKind::SaveChoice(_)) => {
                            let msg = self.msg("edit-still-editing");
                            self.tell(&msg);
                        }
                        Some(ListKind::Authoring(l)) => self.cancel_authoring_list(l),
                        Some(ListKind::Browse) => self.browse_cancelled(),
                        Some(ListKind::CwSetup(l)) => self.cw_setup_cancelled(l),
                        Some(ListKind::CwComfort) => self.cw_comfort_cancelled(),
                        #[cfg(feature = "catalogs")]
                        Some(ListKind::Catalog) => return self.catalog_cancelled(),
                        _ => {
                            let msg = self.msg("common-cancelled");
                            self.say_closed(&msg, Verbosity::Normal, Importance::Routine);
                        }
                    }
                }
                vec![Effect::Redraw]
            }
        }
    }

    /// How often the reading position is saved while the app runs.
    pub const POSITION_SAVE_INTERVAL: Duration = Duration::from_secs(30);

    /// Periodic housekeeping; call it from the event loop (a few times a
    /// second is plenty). Applies what the background writer finished
    /// ([`poll_writes`](Self::poll_writes)), queues the autosave snapshot
    /// while editing with unsaved changes, and queues the reading position
    /// every [`POSITION_SAVE_INTERVAL`](Self::POSITION_SAVE_INTERVAL) when
    /// it moved, so a crash loses little. Nothing here waits on the disk.
    pub fn tick(&mut self, now: Instant) -> Vec<Effect> {
        self.entry(|app| app.tick_effects(now))
    }

    /// [`tick`](Self::tick)'s work.
    pub(crate) fn tick_effects(&mut self, now: Instant) -> Vec<Effect> {
        self.stats_tick(now);
        if self.settings_dirty
            && let Err(e) = self.save_settings_throttled(now)
        {
            log::warn!("cannot save settings: {e}");
        }
        let mut effects = self.poll_writes();
        effects.extend(self.opening_tick(now));
        effects.extend(self.browse_tick());
        #[cfg(feature = "catalogs")]
        {
            effects.extend(self.catalog_tick(now));
            effects.extend(self.position_sync_tick(now));
            effects.extend(self.catalog_check_tick(now));
            effects.extend(self.catalog_downloads_tick(now));
        }
        effects.extend(self.spell_count_tick());
        effects.extend(self.restart_tick());
        effects.extend(self.library_tick());
        effects.extend(self.details_tick());
        effects.extend(self.paste_tick());
        effects.extend(self.define_tick());
        effects.extend(self.voices_tick());
        effects.extend(self.dictation_tick());
        effects.extend(self.cw_keying_tick(now));
        effects.extend(self.cw_comfort_tick(now));
        effects.extend(self.cw_setup_tick(now));
        effects.extend(self.device_lists_tick(now));
        effects.extend(self.batch_tick(now));
        effects.extend(self.audio_tick(now));
        effects.extend(self.sync_tick(now));
        effects.extend(self.font_download_tick());
        effects.extend(self.components_tick());
        effects.extend(self.updates_tick());
        #[cfg(feature = "catalogs")]
        effects.extend(self.catalog_servers_tick());
        effects.extend(self.cw_practice_tick(now));
        // After practice's tick, which is where its engine arrives: the
        // tree's five-second wait never misses an engine of the same tick.
        effects.extend(self.cw_tree_tick(now));
        effects.extend(self.live_tick(now));
        effects.extend(self.live_broker_tick());
        effects.extend(self.live_announce_tick(now));
        self.reading_timer_tick(now);
        let rsvp_moved = self.rsvp_tick(now) | self.screen_say_all_tick(now) | self.cw_tick();
        effects.extend(self.authoring_tick(now));
        if rsvp_moved && effects.is_empty() {
            effects.push(Effect::Redraw);
        }
        let asked = self.disk_tick(now);
        if !asked.is_empty() {
            effects.extend(asked);
            return effects;
        }
        if self.edit.is_some() {
            self.autosave_tick(now);
            self.send_snapshot_ops();
            return effects;
        }
        let Some(pos) = self.reading_position() else {
            return effects;
        };
        let due = match self.last_position_save {
            None => {
                // Start the clock at the first tick after opening.
                self.last_position_save = Some((now, pos));
                false
            }
            Some((t, at)) => {
                at != pos && now.saturating_duration_since(t) >= Self::POSITION_SAVE_INTERVAL
            }
        };
        if due {
            if let Err(e) = self.save_position() {
                log::warn!("cannot save position: {e}");
            }
            self.last_position_save = Some((now, pos));
        }
        effects
    }

    /// A catalog prompt's label naming its server
    /// (crate::catalog_browse); `None` for any other prompt.
    fn catalog_prompt_label_any(&self, purpose: PromptPurpose) -> Option<String> {
        #[cfg(feature = "catalogs")]
        {
            self.catalog_prompt_label(purpose)
        }
        #[cfg(not(feature = "catalogs"))]
        {
            let _ = purpose;
            None
        }
    }

    /// Opens a prompt: switches mode and returns the effect that shows it.
    pub(crate) fn prompt(&mut self, purpose: PromptPurpose) -> Vec<Effect> {
        if !self.mode.is_prompt() {
            self.return_mode = self.mode;
        }
        self.mode = Mode::for_prompt(purpose);
        self.prompt_purpose = purpose;
        let label = if purpose == PromptPurpose::GoTo && self.has_pages() {
            // A paged document (a PDF) goes to pages too (crate::pages).
            self.msg("prompt-go-to-pages")
        } else if let Some(name) = self.live_password_prompt_name(purpose) {
            // Which live source the password is for (crate::source_passwords).
            self.msg_args("prompt-live-password", &args!["source" => name])
        } else if let Some(label) = self.catalog_prompt_label_any(purpose) {
            // Which catalog the search or the password is for.
            label
        } else {
            crate::study::prompt_label(&self.study.catalog, purpose)
        };
        let mut said = self.path_prompt_said(purpose, &label);
        if purpose.is_secret() {
            said = self.secret_prompt_said(&said);
        }
        if matches!(purpose, PromptPurpose::Find | PromptPurpose::ReplaceFind)
            && let Some(options) = self.search_options_said()
        {
            // "Find. Options on: regular expression."
            said = format!("{said}. {options}");
        }
        if purpose == PromptPurpose::CommandPalette
            && self.settings.speech.verbosity >= Verbosity::Normal
        {
            // The drawn label stays one word; what is said teaches the
            // palette (usability pass, item 4).
            let msg = self.msg_args(
                "prompt-command-palette-intro",
                &args!["label" => label.as_str()],
            );
            self.tell(&msg);
        } else {
            self.tell(&said);
        }
        vec![Effect::Prompt { label, purpose }]
    }

    /// Tells the app the key that shows or hides a secret field's text,
    /// or none: a frontend that sends
    /// [`PromptKey::ToggleShown`](crate::PromptKey::ToggleShown) for it
    /// ([`crate::list_model::show_key`], F3) sets it, and the key is then
    /// named as a secret field opens ("F3 shows it."). Off by default.
    pub fn set_prompt_show_key(&mut self, key: Option<textweaver_keymap::KeyChord>) {
        self.prompt_show_key = key;
    }

    /// What is said as a secret field opens: `said`, then the show key
    /// when the frontend has one.
    pub(crate) fn secret_prompt_said(&self, said: &str) -> String {
        match &self.prompt_show_key {
            Some(key) => self.msg_args(
                "prompt-show-hint",
                &args![
                    "label" => said.trim_end_matches('.'),
                    "key" => crate::help::mark_chord(self.cat(), key)
                ],
            ),
            None => said.to_owned(),
        }
    }

    pub(crate) fn leave_prompt(&mut self) {
        if self.mode.is_prompt() {
            self.mode = self.return_mode;
        }
    }

    fn answer(&mut self, text: String) -> Vec<Effect> {
        let mode = self.mode;
        let purpose = self.prompt_purpose;
        self.leave_prompt();
        if mode == Mode::Prompt {
            return self.answer_prompt(purpose, &text);
        }
        match mode {
            Mode::Find => self.run_find(&text),
            Mode::GoTo if self.page_answer(&text).is_some() => {
                let page = self.page_answer(&text).unwrap_or_default();
                self.go_to_page(&page);
            }
            Mode::GoTo => match crate::goto::parse_go_to_in(self.cat(), &text) {
                Some(t) => self.go_to(t),
                None => {
                    let id = if self.has_pages() {
                        "goto-not-a-target-pages"
                    } else {
                        "goto-not-a-target"
                    };
                    let msg = self.msg_args(id, &args!["text" => text.as_str()]);
                    self.error(&msg);
                }
            },
            Mode::Open => {
                let trimmed = text.trim().trim_matches('"');
                if trimmed.is_empty() {
                    let msg = self.msg("common-cancelled");
                    self.note(&msg);
                } else {
                    return self.dispatch(Command::Open(trimmed.into()));
                }
            }
            Mode::Command => return self.run_named_command(&text),
            _ => {}
        }
        vec![Effect::Redraw]
    }

    /// Answers of the prompts in [`Mode::Prompt`].
    fn answer_prompt(&mut self, purpose: PromptPurpose, text: &str) -> Vec<Effect> {
        match purpose {
            PromptPurpose::SaveAs => return self.answer_save_as(text),
            PromptPurpose::ExportAs => return self.answer_export_as(text),
            PromptPurpose::TableSize => return self.answer_table(text),
            PromptPurpose::ImagePath => return self.answer_image(text),
            PromptPurpose::ExportSettings => return self.answer_export_settings(text),
            PromptPurpose::ImportSettings => return self.answer_import_settings(text),
            PromptPurpose::ReplaceFind => return self.answer_replace(text, false),
            PromptPurpose::ReplaceWith => return self.answer_replace(text, true),
            PromptPurpose::CitationLocator
            | PromptPurpose::ReferenceIdentifier
            | PromptPurpose::ImportReferences
            | PromptPurpose::TemplateTitle => return self.answer_authoring(purpose, text),
            PromptPurpose::DefineWord
            | PromptPurpose::ProfileName
            | PromptPurpose::RenameProfile
            | PromptPurpose::ImportProfiles
            | PromptPurpose::ExportProfiles => return self.answer_study(purpose, text),
            PromptPurpose::SettingValue => return self.answer_setting_value(text),
            PromptPurpose::SyncComputerName => return self.answer_sync_name(text),
            PromptPurpose::DocumentDetails => return self.answer_details(text),
            PromptPurpose::CommentReply => return self.answer_comment_reply(text),
            PromptPurpose::CommentText => return self.answer_new_comment(text),
            PromptPurpose::ImportCards => return self.answer_import_cards(text),
            PromptPurpose::CwCopy => return self.answer_cw_copy(text),
            PromptPurpose::CwSend => return self.answer_cw_send(text),
            PromptPurpose::CwLesson => return self.answer_cw_lesson(text),
            PromptPurpose::CwListen => return self.answer_cw_listen(text),
            PromptPurpose::CwEcho => return self.answer_cw_echo(text),
            PromptPurpose::GitHubToken => return self.answer_github_token(text),
            PromptPurpose::LivePassword => return self.answer_live_password_then_open(text),
            PromptPurpose::LiveSetup => return self.answer_live_form(text),
            PromptPurpose::LiveCheckIn => return self.answer_live_checkin(text),
            PromptPurpose::SaveLiveSourceFile => return self.answer_live_save_file(text),
            PromptPurpose::SaveJoinQr => return self.answer_save_join_qr(text),
            PromptPurpose::JoinQrImage => return self.answer_join_qr_image(text),
            #[cfg(feature = "catalogs")]
            PromptPurpose::CatalogSearch | PromptPurpose::CatalogSearchAll => {
                return self.answer_catalog(purpose, text.to_owned());
            }
            #[cfg(feature = "catalogs")]
            PromptPurpose::CatalogServer => return self.answer_catalog_form(text),
            #[cfg(feature = "catalogs")]
            PromptPurpose::CatalogPassword => return self.answer_catalog_password_prompt(text),
            #[cfg(feature = "catalogs")]
            PromptPurpose::SaveCatalogServerFile => return self.answer_catalog_export(text),
            #[cfg(feature = "catalogs")]
            PromptPurpose::OpenCatalogServerFile => return self.answer_catalog_import(text),
            #[cfg(not(feature = "catalogs"))]
            PromptPurpose::CatalogServer
            | PromptPurpose::CatalogPassword
            | PromptPurpose::CatalogSearch
            | PromptPurpose::CatalogSearchAll
            | PromptPurpose::SaveCatalogServerFile
            | PromptPurpose::OpenCatalogServerFile => {}
            PromptPurpose::NoteText => self.add_note(text),
            PromptPurpose::EditNote => {
                if let Some(i) = self.pending_item.take() {
                    self.edit_note(i, text);
                }
            }
            PromptPurpose::RenameBookmark => {
                if let Some(i) = self.pending_item.take() {
                    self.rename_bookmark(i, text);
                }
            }
            PromptPurpose::Find
            | PromptPurpose::GoTo
            | PromptPurpose::Open
            | PromptPurpose::CommandPalette => {}
        }
        vec![Effect::Redraw]
    }

    fn choose(&mut self, n: usize) -> Vec<Effect> {
        match self.list.take() {
            Some(ListKind::Bookmarks) => self.go_to_bookmark(n),
            Some(ListKind::Actions(actions)) => {
                if let Some(&a) = actions.get(n) {
                    return self.action(a);
                }
            }
            Some(ListKind::Notes) => self.go_to_note(n, false),
            Some(ListKind::Highlights(f)) => {
                if let Some(i) = self.highlight_at_row(f.as_deref(), n) {
                    self.go_to_highlight(i);
                }
            }
            Some(ListKind::HighlightNames(pick)) => return self.choose_highlight_name(pick, n),
            Some(ListKind::SaveChoice(after)) => return self.answer_save_choice(n, after),
            Some(ListKind::Recovery) => return self.answer_recovery(n),
            Some(ListKind::Library(l)) => return self.choose_library(&l, n),
            Some(ListKind::Voices) => return self.choose_voice_row(n),
            Some(ListKind::CwSetup(l)) => return self.cw_setup_choose(l, n),
            Some(ListKind::Authoring(l)) => return self.choose_authoring(l, n),
            Some(ListKind::Study(l)) => return self.choose_study(l, n),
            Some(ListKind::Settings) => return self.choose_setting(n),
            Some(ListKind::Languages(tags)) => return self.choose_language(&tags, n),
            Some(ListKind::Menu) => return self.menu_choose(n, true),
            Some(ListKind::Browse) => return self.browse_choose(n),
            Some(ListKind::Batch(l)) => return self.choose_batch(l, n),
            Some(ListKind::Audio(l)) => return self.choose_audio(l, n),
            Some(ListKind::Frontend) => self.choose_frontend_item(n),
            Some(ListKind::CwTree) => return self.cw_tree_choose(n),
            Some(ListKind::CwComfort) => return self.cw_comfort_choose(n),
            Some(ListKind::Sync(l)) => return self.choose_sync(l, n),
            Some(ListKind::Continue(paths)) => return self.choose_continue(&paths, n),
            Some(ListKind::Queue(entries)) => return self.choose_queue_row(&entries, n),
            Some(ListKind::Review(paths)) => return self.choose_continue(&paths, n),
            Some(ListKind::Components(l)) => return self.choose_component_row(l, n),
            Some(ListKind::HtmlTheme(purpose, names)) => {
                return self.choose_html_theme(purpose, &names, n);
            }
            Some(ListKind::Palette(actions)) => {
                if let Some(&a) = actions.get(n) {
                    return self.run_command(a);
                }
            }
            Some(ListKind::Summary(ranges)) => self.choose_summary_sentence(&ranges, n),
            Some(ListKind::Reveal(l)) => {
                self.cards_row_chosen(&l, n);
                return self.choose_reveal(l, n);
            }
            Some(ListKind::Cards(ids)) => self.choose_card_row(&ids, n),
            Some(ListKind::Changes(rows)) => self.choose_change_row(&rows, n),
            Some(ListKind::Relations(l)) => return self.choose_relation(l, n),
            Some(ListKind::GraphFormats) => return self.choose_graph_format(n),
            Some(ListKind::HelpSearch(topics)) => return self.choose_help_topic(&topics, n),
            Some(ListKind::Buttons(l)) => return self.choose_buttons(l, n),
            Some(ListKind::Vault(l)) => return self.choose_vault(l, n),
            Some(ListKind::EditAid(l)) => return self.choose_edit_aid(l, n),
            Some(ListKind::Live(l)) => return self.choose_live(l, n),
            #[cfg(feature = "catalogs")]
            Some(ListKind::Catalog) => return self.catalog_choose(n),
            // Never shown without the feature.
            #[cfg(not(feature = "catalogs"))]
            Some(ListKind::Catalog) => {}
            #[cfg(feature = "catalogs")]
            Some(ListKind::CatalogServers(l)) => return self.choose_catalog_servers(l, n),
            #[cfg(feature = "catalogs")]
            Some(ListKind::PositionSync(l)) => return self.choose_position_sync(&l, n),
            #[cfg(feature = "catalogs")]
            Some(ListKind::CatalogDownloads) => return self.catalog_downloads_choose(n),
            Some(ListKind::Info) | Some(ListKind::Help) | None => {}
        }
        vec![Effect::Redraw]
    }

    /// Delete on a list item (bookmarks, notes, highlights).
    fn delete_item(&mut self, n: usize) -> Vec<Effect> {
        match self.list.clone() {
            Some(ListKind::Bookmarks) => self.delete_bookmark(n),
            Some(ListKind::Voices) => self.remove_voice_row(n),
            // Deleting a note or highlight asks first, as the delete_note
            // action does: a stray Delete in the list cannot lose one.
            Some(kind @ (ListKind::Notes | ListKind::Highlights(_))) => {
                let question = self.msg(list_delete_question(&kind));
                self.list = None;
                self.pending_list_delete = Some((kind, n));
                self.ask(&question);
                vec![Effect::Redraw]
            }
            Some(ListKind::Study(l)) => self.delete_study_item(l, n),
            Some(ListKind::Components(l)) => self.delete_component_row(l, n),
            Some(ListKind::Changes(rows)) => {
                if !matches!(rows.get(n), Some(crate::changes::Row::Comment(_))) {
                    let msg = self.msg("changes-not-a-comment");
                    self.tell(&msg);
                    return self.list_changes();
                }
                let kind = ListKind::Changes(rows);
                let question = self.msg(list_delete_question(&kind));
                self.list = None;
                self.pending_list_delete = Some((kind, n));
                self.ask(&question);
                vec![Effect::Redraw]
            }
            Some(ListKind::Relations(l)) => self.delete_relation_item(l, n),
            Some(kind @ ListKind::Cards(_)) => {
                let question = self.msg(list_delete_question(&kind));
                self.list = None;
                self.pending_list_delete = Some((kind, n));
                self.ask(&question);
                vec![Effect::Redraw]
            }
            Some(ListKind::Buttons(l)) => self.delete_buttons_item(l, n),
            Some(ListKind::Queue(entries)) => self.unqueue_row(&entries, n),
            _ => {
                let msg = self.msg("study-nothing-to-delete");
                self.tell(&msg);
                vec![Effect::Redraw]
            }
        }
    }

    /// The item a letter chooses at once in the list shown, if the list has
    /// such keys: in the Save, Discard, Cancel list, `s`, `d`, and `c`.
    /// Other letters (and other lists) jump to the next item starting with
    /// the letter instead, which the frontend does.
    pub fn list_accelerator(&self, c: char) -> Option<usize> {
        match (&self.list, c.to_ascii_lowercase()) {
            (Some(ListKind::SaveChoice(_)), 's') => Some(0),
            (Some(ListKind::SaveChoice(_)), 'd') => Some(1),
            (Some(ListKind::SaveChoice(_)), 'c') => Some(2),
            (Some(ListKind::Authoring(l)), c) => crate::lists::accelerator(l, c),
            _ => None,
        }
    }

    /// Space on a list item: in the voice list, adds the voice to the
    /// favourites or removes it.
    fn mark_item(&mut self, n: usize) -> Vec<Effect> {
        match self.list.clone() {
            Some(ListKind::Voices) => self.toggle_favourite_voice(n),
            Some(ListKind::Changes(rows)) => self.toggle_comment_resolved(&rows, n),
            // Space on a note opens its links (crate::relations).
            Some(ListKind::Notes) => self.note_links(n),
            // Space on a highlight shows only its name's, and again all.
            Some(ListKind::Highlights(f)) => self.filter_highlights(f, n),
            Some(ListKind::Components(l)) => {
                self.list = None;
                self.mark_component_row(l, n)
            }
            Some(ListKind::Reveal(l)) => {
                self.list = None;
                self.reveal_answer_aloud(l, n)
            }
            _ => {
                let msg = self.msg("list-nothing-to-mark");
                self.tell(&msg);
                vec![Effect::Redraw]
            }
        }
    }

    /// F2 on a list item: rename a bookmark or edit a note.
    fn rename_item(&mut self, n: usize) -> Vec<Effect> {
        // In the library, F2 edits a document's details (W7m).
        if matches!(self.list, Some(ListKind::Library(_))) {
            let Some(ListKind::Library(list)) = self.list.take() else {
                return vec![Effect::Redraw];
            };
            return self.edit_library_details(list, n);
        }
        // In Open live source, F2 edits the source.
        if matches!(
            self.list,
            Some(ListKind::Live(crate::live::LiveList::Open(_)))
        ) {
            return self.live_edit_row(n);
        }
        match self.list.clone() {
            Some(ListKind::Bookmarks) => self.rename_bookmark_prompt(n),
            Some(ListKind::Notes) => {
                let Some(text) = self
                    .session
                    .as_ref()
                    .and_then(|s| s.notes.get(n))
                    .map(|x| x.note.clone())
                else {
                    return vec![Effect::Redraw];
                };
                self.list = None;
                self.pending_item = Some(n);
                let mut e = self.prompt(PromptPurpose::EditNote);
                let msg = self.msg_args("notes-editing", &args!["text" => text]);
                self.tell(&msg);
                e.push(Effect::Redraw);
                e
            }
            Some(ListKind::Study(l)) => self.rename_study_item(l, n),
            // F2 on a highlight gives it another palette name.
            Some(ListKind::Highlights(f)) => match self.highlight_at_row(f.as_deref(), n) {
                Some(i) => self.show_highlight_names(crate::notes::NamePick::Change(i)),
                None => vec![Effect::Redraw],
            },
            Some(ListKind::Changes(rows)) => self.reply_comment_prompt(&rows, n),
            Some(ListKind::Relations(l)) => self.edit_relation_item(l, n),
            _ => {
                let msg = self.msg("study-nothing-to-rename");
                self.tell(&msg);
                vec![Effect::Redraw]
            }
        }
    }

    pub(crate) fn action(&mut self, a: ActionId) -> Vec<Effect> {
        if let Some(question) = self.confirmation_question(a) {
            if self.mode.is_prompt() {
                self.leave_prompt();
            }
            self.pending_confirm = Some(a);
            self.ask(&question);
            return vec![Effect::Redraw];
        }
        self.run_action(a)
    }

    /// Runs an action (after its confirmation, if it needs one).
    fn run_action(&mut self, a: ActionId) -> Vec<Effect> {
        // A Morse learning tool while the tools are off (a bound key,
        // JSON-RPC, a recent row, an exact id in the palette) says so and
        // does nothing else, before an open prompt is left (beta 7 learning
        // spec, R5). Any Morse command while Morse code features are off
        // does the same, first (beta 8, part I6).
        if self.morse_hidden(a) {
            return self.morse_refused();
        }
        if self.learning_hidden(a) {
            return self.learning_refused();
        }
        if self.session.is_none() && needs_document(a) {
            let open = self.key(ActionId::Open);
            let msg = self.msg_args("app-no-document-open", &args!["key" => open]);
            self.tell(&msg);
            return vec![Effect::Redraw];
        }
        // Setup never opens over a prompt (crate::cw_setup, R4).
        if matches!(a, ActionId::CwSetupKey | ActionId::CwChooseInput) && self.mode.is_prompt() {
            let msg = self.msg("cw-setup-prompt-first");
            self.tell(&msg);
            return vec![Effect::Redraw];
        }
        if self.mode.is_prompt() {
            self.leave_prompt();
        }
        if self.rsvp_action(a, Instant::now()) {
            return vec![Effect::Redraw];
        }
        if a != ActionId::ExploreMath {
            // Any other command leaves math exploration.
            self.math_explore = None;
        }
        if crate::edit::leaves_preview(a) {
            // Editing, files, and bookmarks work on the source.
            self.end_preview(false);
        }
        // A command a module registered runs its handler (crate::menu): the
        // module adds it in its own file, not in this match.
        if let Some(handler) = self.registered_handler(a) {
            return handler(self);
        }
        use ActionId as A;
        match a {
            A::Quit => return self.dictation_finish_then(Self::quit),
            // Reading
            // At the end of a document, the read keys take up the reading
            // queue's offer (crate::queue).
            A::PlayPause | A::ReadFromCursor | A::Activate if self.queue_offer_here() => {
                return self.accept_queue_offer();
            }
            A::PlayPause => self.play_pause(),
            // Escape in edit mode with nothing to stop: leaves edit mode,
            // exactly as Ctrl+E does.
            A::Stop if self.stop_leaves_edit() => {
                return self.dictation_finish_then(Self::toggle_edit);
            }
            A::Stop => self.stop_action(),
            // Enter in reading mode: follows a link or footnote, as in a
            // screen reader's browse mode, and reads anywhere else.
            A::Activate if self.mode == Mode::Browse && self.link_or_footnote_here() => {
                return self.follow_link();
            }
            A::ReadFromCursor | A::Activate => {
                if self.mode == Mode::SpeechCursor {
                    self.speech_cursor_exit_and_read();
                } else {
                    self.read_from_cursor();
                }
            }
            A::ReadCurrentCharacter => self.read_current_character(),
            A::ReadCurrentWord => self.read_current_unit(textweaver_core::Unit::Word),
            A::ReadCurrentSentence => self.read_current_unit(textweaver_core::Unit::Sentence),
            A::ReadCurrentLine => self.read_current_line(),
            A::ReadParagraph => self.read_current_unit(textweaver_core::Unit::Paragraph),
            A::ReadSelection => self.read_selection(),
            A::SayPosition => self.say_position(),
            A::SayStatus => return self.say_status(),
            A::RepeatMessage => return self.repeat_message(),
            A::WordCount => self.word_count(),
            A::LinkAddress => self.link_address(),
            A::ReplaySentence => self.replay_sentence(),
            A::ReplayParagraph => self.replay_paragraph(),
            A::RepeatSentenceSlower => self.repeat_sentence_slower(),
            A::RsvpToggle => self.rsvp_toggle(Instant::now()),
            A::RsvpPlayPause => self.rsvp_play_pause(Instant::now()),
            A::RsvpFaster => self.rsvp_rate(true),
            A::RsvpSlower => self.rsvp_rate(false),
            A::RsvpPositionNext => self.rsvp_position_next(),
            A::ReadingLevel => self.say_reading_level(),
            A::DocumentOverview => self.document_overview(),
            A::ReadingPass => self.cycle_reading_pass(),
            A::DefineWord => return self.define_word(),
            A::Summarize => return self.summarize(),
            A::ShowOriginalBraille => return self.show_original_braille(),
            A::ReadingStatistics => return self.reading_statistics(),
            A::SettingsProfiles => return self.settings_profiles(),
            A::ToggleCitations => self.toggle_citations(),
            A::ToggleBookAudio => self.toggle_book_audio(),
            A::ExploreMath => self.explore_math(),
            // Navigation
            A::NextSentence => self.next_sentence(),
            A::PreviousSentence => self.previous_sentence(),
            A::NextParagraph => self.next_paragraph(),
            A::PreviousParagraph => self.previous_paragraph(),
            A::NextHeading => self.heading(textweaver_core::Direction::Forward, true),
            A::PreviousHeading => self.heading(textweaver_core::Direction::Backward, true),
            A::SkipNextHeading => self.heading(textweaver_core::Direction::Forward, false),
            A::SkipPreviousHeading => self.heading(textweaver_core::Direction::Backward, false),
            A::NextHeadingLevel1
            | A::NextHeadingLevel2
            | A::NextHeadingLevel3
            | A::NextHeadingLevel4
            | A::NextHeadingLevel5
            | A::NextHeadingLevel6
            | A::PreviousHeadingLevel1
            | A::PreviousHeadingLevel2
            | A::PreviousHeadingLevel3
            | A::PreviousHeadingLevel4
            | A::PreviousHeadingLevel5
            | A::PreviousHeadingLevel6 => {
                if let Some((level, next)) = a.heading_level_jump() {
                    let dir = if next {
                        textweaver_core::Direction::Forward
                    } else {
                        textweaver_core::Direction::Backward
                    };
                    self.heading_level_jump(level, dir);
                }
            }
            A::NextTable => self.marker_jump(
                textweaver_core::MarkerKind::Table,
                textweaver_core::Direction::Forward,
            ),
            A::PreviousTable => self.marker_jump(
                textweaver_core::MarkerKind::Table,
                textweaver_core::Direction::Backward,
            ),
            A::NextList => self.marker_jump(
                textweaver_core::MarkerKind::List,
                textweaver_core::Direction::Forward,
            ),
            A::PreviousList => self.marker_jump(
                textweaver_core::MarkerKind::List,
                textweaver_core::Direction::Backward,
            ),
            A::NextListItem => self.marker_jump(
                textweaver_core::MarkerKind::ListItem,
                textweaver_core::Direction::Forward,
            ),
            A::PreviousListItem => self.marker_jump(
                textweaver_core::MarkerKind::ListItem,
                textweaver_core::Direction::Backward,
            ),
            A::NextLink => self.marker_jump(
                textweaver_core::MarkerKind::Link,
                textweaver_core::Direction::Forward,
            ),
            A::PreviousLink => self.marker_jump(
                textweaver_core::MarkerKind::Link,
                textweaver_core::Direction::Backward,
            ),
            A::NextBlockQuote => self.marker_jump(
                textweaver_core::MarkerKind::Quote,
                textweaver_core::Direction::Forward,
            ),
            A::PreviousBlockQuote => self.marker_jump(
                textweaver_core::MarkerKind::Quote,
                textweaver_core::Direction::Backward,
            ),
            A::NextSeparator => self.marker_jump(
                textweaver_core::MarkerKind::Rule,
                textweaver_core::Direction::Forward,
            ),
            A::PreviousSeparator => self.marker_jump(
                textweaver_core::MarkerKind::Rule,
                textweaver_core::Direction::Backward,
            ),
            A::NextGraphic => self.marker_jump(
                textweaver_core::MarkerKind::Image,
                textweaver_core::Direction::Forward,
            ),
            A::PreviousGraphic => self.marker_jump(
                textweaver_core::MarkerKind::Image,
                textweaver_core::Direction::Backward,
            ),
            A::NextChapter => self.chapter(textweaver_core::Direction::Forward),
            A::PreviousChapter => self.chapter(textweaver_core::Direction::Backward),
            A::HistoryBack => return self.history_back(),
            A::HistoryForward => return self.history_forward(),
            A::GoTo => return self.prompt(PromptPurpose::GoTo),
            A::DocumentStart => self.document_edge(textweaver_core::Direction::Backward),
            A::DocumentEnd => self.document_edge(textweaver_core::Direction::Forward),
            A::CaretNextWord => self.caret_word(textweaver_core::Direction::Forward),
            A::CaretPreviousWord => self.caret_word(textweaver_core::Direction::Backward),
            A::CaretNextLine => self.caret_line(textweaver_core::Direction::Forward),
            A::CaretPreviousLine => self.caret_line(textweaver_core::Direction::Backward),
            A::SelectNextWord => self.extend_selection(
                textweaver_core::Unit::Word,
                textweaver_core::Direction::Forward,
            ),
            A::SelectPreviousWord => self.extend_selection(
                textweaver_core::Unit::Word,
                textweaver_core::Direction::Backward,
            ),
            A::SelectNextLine => self.extend_selection(
                textweaver_core::Unit::Line,
                textweaver_core::Direction::Forward,
            ),
            A::SelectPreviousLine => self.extend_selection(
                textweaver_core::Unit::Line,
                textweaver_core::Direction::Backward,
            ),
            A::PageDown => self.page(textweaver_core::Direction::Forward),
            A::PageUp => self.page(textweaver_core::Direction::Backward),
            A::ScrollDown => self.scroll_lines(1),
            A::ScrollUp => self.scroll_lines(-1),
            // Speech Cursor
            A::SpeechCursorToggle => self.speech_cursor_toggle(),
            A::SpeechCursorNextLine => self.speech_cursor_move(1),
            A::SpeechCursorPreviousLine => self.speech_cursor_move(-1),
            A::SpeechCursorRereadLine => self.speech_cursor_reread(),
            A::SpeechCursorExitAndRead => self.speech_cursor_exit_and_read(),
            // Voice
            A::RateUp => self.change_rate(20),
            A::RateDown => self.change_rate(-20),
            A::PitchUp => self.change_pitch(1),
            A::PitchDown => self.change_pitch(-1),
            A::VolumeUp => self.change_volume(10),
            A::VolumeDown => self.change_volume(-10),
            A::CycleSpeedPreset => self.cycle_speed_preset(),
            // Search
            A::Find => return self.prompt(PromptPurpose::Find),
            A::FindNext => return self.find_step(textweaver_core::Direction::Forward),
            A::FindPrevious => return self.find_step(textweaver_core::Direction::Backward),
            A::SearchOptions => return self.search_options_list(),
            // Bookmarks
            A::AddNote => return self.notes_command(NoteCommand::Add),
            A::ListNotes => return self.notes_command(NoteCommand::List),
            A::ListChanges => return self.list_changes(),
            A::MakeCards
            | A::StudyCards
            | A::ListCards
            | A::GradeAgain
            | A::GradeHard
            | A::GradeGood
            | A::GradeEasy
            | A::ExportCardsAnki
            | A::ImportCardsAnki => return self.cards_action(a),
            A::CwPracticeKoch
            | A::CwPracticeCharacters
            | A::CwPracticeWords
            | A::CwPracticeCallsigns
            | A::CwPracticeDocument
            | A::CwPracticeMode
            | A::CwPracticeProgress => return self.cw_practice_action(a),
            A::CwTree => return self.cw_tree_open(),
            A::CwMouseKeying => return self.cw_mouse_keying_toggle(),
            A::CwKeyingSlower => return self.cw_keying_speed_step(false),
            A::CwKeyingFaster => return self.cw_keying_speed_step(true),
            A::CwSetupKey => return self.cw_setup_key_command(),
            A::CwChooseInput => return self.cw_choose_input_command(),
            A::CwComfortCheck => return self.cw_comfort_open(),
            A::AcceptAllChanges => return self.decide_all(true, None),
            A::RejectAllChanges => return self.decide_all(false, None),
            A::AddComment => return self.prompt(PromptPurpose::CommentText),
            A::SaveChangesToWord => return self.save_changes_to_word(),
            A::NextNote => return self.notes_command(NoteCommand::Next),
            A::PreviousNote => return self.notes_command(NoteCommand::Previous),
            A::HighlightSelection => return self.notes_command(NoteCommand::ToggleHighlight),
            A::HighlightAs => return self.show_highlight_names(crate::notes::NamePick::Highlight),
            A::HighlightName1 => self.highlight_with(Some(0)),
            A::HighlightName2 => self.highlight_with(Some(1)),
            A::HighlightName3 => self.highlight_with(Some(2)),
            A::HighlightName4 => self.highlight_with(Some(3)),
            A::HighlightName5 => self.highlight_with(Some(4)),
            A::CollectHighlights => {
                return self.show_highlight_names(crate::notes::NamePick::Collect);
            }
            A::ExportStudySheetByName => return self.export_study_sheet(true),
            A::DeleteNote => return self.delete_note_here(),
            A::AddBookmark => self.add_bookmark(),
            A::ListBookmarks => return self.list_bookmarks(),
            A::NextBookmark => self.bookmark_step(textweaver_core::Direction::Forward),
            A::PreviousBookmark => self.bookmark_step(textweaver_core::Direction::Backward),
            // File
            A::Open | A::OpenPath => return self.prompt(PromptPurpose::Open),
            A::OpenLibrary => return self.open_library(),
            A::ContinueReading => return self.open_continue_reading(),
            A::ReviewList => return self.open_review_list(),
            A::NoteProperties => return self.list_note_properties(),
            A::Backlinks => return self.list_backlinks(),
            A::UnresolvedLinks => return self.list_unresolved_links(),
            A::NoteTags => return self.list_note_tags(),
            A::VaultTags => return self.list_vault_tags(),
            A::ReadingQueue => return self.open_reading_queue(),
            A::QueueDocument => return self.queue_document(),
            A::AddLibraryFolder => return self.add_library_folder(),
            A::EditDocumentDetails => return self.edit_document_details(),
            A::ExportSettings => return self.settings_file_prompt(false),
            A::ImportSettings => return self.settings_file_prompt(true),
            // View and help
            A::NextTheme => self.next_theme(),
            A::ToggleLineNumbers => self.toggle_line_numbers(),
            A::ToggleCharacterKeys => self.toggle_character_keys(),
            A::CycleAccessMode => self.cycle_access_mode(),
            A::BionicToggle => self.bionic_toggle(),
            A::RulerCycle => self.ruler_cycle(),
            A::SyllablesToggle => self.syllables_toggle(),
            A::DifficultWordsToggle => self.difficult_words_toggle(),
            A::BrailleViewToggle => self.braille_view_toggle(),
            A::BrailleGradeToggle => self.braille_grade_toggle(),
            // Keying stays paused while setup is open (crate::cw_setup, R5).
            A::CwKeying if self.cw_setup.run.is_some() => return self.cw_setup_keying_paused(),
            A::CwKeying => return self.cw_keying_toggle(),
            // The window's text size and font (the GUI handles them first).
            A::TextLarger
            | A::TextSmaller
            | A::TextSizeReset
            | A::ChooseFont
            | A::ContentsPanel
            | A::NotesPanel
            | A::ToggleHeader
            | A::ToggleToolbar
            | A::ToggleFocusMode
            | A::FullScreen
            | A::ShowPreview
            | A::NextRegion
            | A::PreviousRegion => {
                let msg = self.msg("app-window-only");
                self.note(&msg);
            }
            A::CommandPalette => return self.prompt(PromptPurpose::CommandPalette),
            A::Settings => return self.open_settings_screen(),
            A::KeyboardHelp => return self.keyboard_help(),
            A::Help => return self.help(),
            A::Menu => return self.open_menu(),
            A::ContextMenu => return self.open_context_menu(),
            A::LiveSwitchView
            | A::LiveJumpNewest
            | A::LiveTogglePause
            | A::LiveToggleSpeak
            | A::LiveToggleFieldShow
            | A::LiveToggleFieldSpeak
            | A::LiveSayUnread
            | A::SaveLiveLog => return self.live_action(a),
            A::ColorSettings => return self.open_color_settings(),
            A::CustomizeButtons => return self.customize_buttons(),
            A::ReadingForm => return self.open_reading_form(),
            A::SyncSetup
            | A::SyncStatus
            | A::SyncNow
            | A::SyncGoToPlace
            | A::SyncReplacedNotes
            | A::SyncStop => return self.sync_action(a),
            A::CycleInterfaceAnnouncements => self.cycle_interface_announcements(),
            A::WhatDoesThisKeyDo => return self.what_does_this_key_do(),
            A::About => return self.about(),
            A::QuickStart => return self.quick_start(),
            A::Documentation => return self.documentation(),
            A::OnlineDocumentation => return self.online_documentation(),
            A::SearchHelp => return self.search_help(),
            A::ReportProblem => return self.report_problem(),
            A::AskFirstRunAgain => self.ask_first_run_again(),
            A::ReadDocument => {
                self.stop_speech();
                self.read_from(CharPos::ZERO);
            }
            // File and editing
            A::NewDocument => return self.dictation_finish_then(Self::new_document),
            A::Save => return self.save(None),
            A::SaveAs => return self.save_as(),
            A::ToggleEditMode => return self.dictation_finish_then(Self::toggle_edit),
            A::TogglePreview => return self.toggle_preview(),
            A::Undo
            | A::Redo
            | A::Bold
            | A::Italic
            | A::Underline
            | A::Strikethrough
            | A::InlineCode
            | A::CodeBlock
            | A::InsertLink
            | A::Heading
            | A::BulletList
            | A::NumberedList
            | A::BlockQuote
            | A::HorizontalRule
            | A::InsertTable
            | A::AddTableRow
            | A::InsertImage
            | A::InsertWikiLink
            | A::ToggleTask
            | A::CycleTaskStatus
            | A::InsertCallout
            | A::Replace => return self.edit_action(a),
            A::ChooseVoice => return self.choose_voice(),
            A::RestartSpeech => return self.restart_speech_command(),
            A::Copy => return self.copy(),
            A::Cut => return self.cut(),
            A::NextTableCell => return self.table_cell(textweaver_core::Direction::Forward),
            A::PreviousTableCell => return self.table_cell(textweaver_core::Direction::Backward),
            A::CycleTypingEcho => self.cycle_typing_echo(),
            A::ListenRendered
            | A::Outline
            | A::FollowLink
            | A::TableNextRow
            | A::TablePreviousRow
            | A::TableNextColumn
            | A::TablePreviousColumn
            | A::CycleVerbosity
            | A::CyclePunctuation
            | A::NextMisspelling
            | A::PreviousMisspelling
            | A::SpellingSuggestions
            | A::NextGrammarProblem
            | A::PreviousGrammarProblem
            | A::NextLintProblem
            | A::PreviousLintProblem
            | A::ExportStudySheet
            | A::SelfTest
            | A::ExportKnowledgeGraph
            | A::NewFromTemplate
            | A::ExportHtml
            | A::ExportPdf
            | A::ExportDocx
            | A::ExportEpub
            | A::ExportBrf
            | A::PreviewInBrowser
            | A::CyclePreviewFollow
            | A::SelectAll
            | A::DeleteWordBefore
            | A::DeleteWordAfter
            | A::Paste
            | A::PastePlainText
            | A::InsertCitation
            | A::AddReference
            | A::InsertBibliography
            | A::CheckCitations
            | A::ImportReferences => return self.authoring_action(a),
            // A command no module registered (a pending one in a build
            // without its module) says it is not available.
            _ => return self.run_registered(a),
        }
        vec![Effect::Redraw]
    }
}

/// The question asked before deleting from the notes or highlights list:
/// its message id.
fn list_delete_question(kind: &ListKind) -> &'static str {
    match kind {
        ListKind::Highlights(_) => "notes-remove-highlight-question",
        ListKind::Changes(_) => "changes-delete-comment-question",
        ListKind::Cards(_) => "cards-remove-question",
        ListKind::Relations(_) => "relations-remove-question",
        _ => "notes-delete-note-question",
    }
}

/// Actions that do nothing useful without a document.
fn needs_document(a: ActionId) -> bool {
    use textweaver_keymap::Category as C;
    !matches!(
        a,
        ActionId::Stop
            | ActionId::DefineWord
            | ActionId::SayStatus
            | ActionId::RepeatMessage
            // A setting: it applies to the next live source opened.
            | ActionId::LiveToggleSpeak
    ) && matches!(
        a.category(),
        C::Reading | C::Navigation | C::SpeechCursor | C::Search | C::Bookmarks
    )
}

#[cfg(test)]
mod settings_save_tests {
    use super::*;

    /// Settings changed by commands are saved at most once a second; the
    /// last change waits for a tick (W9a-d), and an undone change writes
    /// nothing.
    #[test]
    fn settings_are_saved_at_most_once_a_second() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(AppConfig {
            paths: Some(Paths::under(dir.path())),
            ..AppConfig::for_tests()
        });
        app.dispatch(Command::Action(ActionId::RateUp));
        assert!(!app.settings_dirty, "the first change is saved at once");
        let first = app.settings_saved_at.unwrap();
        app.dispatch(Command::Action(ActionId::RateUp));
        assert!(app.settings_dirty, "a second change at once waits");
        assert_eq!(app.settings_saved_at, Some(first));
        app.tick(first + Duration::from_millis(500));
        assert!(app.settings_dirty);
        app.tick(first + SETTINGS_SAVE_INTERVAL);
        assert!(!app.settings_dirty, "saved on a tick a second later");
        // Up and down again before a save: nothing to write.
        let saved = app.settings_saved_at;
        app.dispatch(Command::Action(ActionId::RateUp));
        app.dispatch(Command::Action(ActionId::RateDown));
        app.tick(Instant::now() + SETTINGS_SAVE_INTERVAL);
        assert!(!app.settings_dirty);
        assert_eq!(
            app.settings_saved_at, saved,
            "an undone change is not saved"
        );
    }
}
