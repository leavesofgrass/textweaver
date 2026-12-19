//! Persistence for textweaver.
//!
//! - [`Settings`] in `settings.toml` and keymap overrides in `keymap.toml`,
//!   written only on explicit change, atomically, preserving unknown keys,
//!   storing only non-default values (star rewrote `settings.json` on every
//!   set, wrote every default, and dropped unknown keys).
//! - Per-document [`DocState`] in `state/<doc-key>.json` (position,
//!   history, bookmarks, [`notes`] and highlights), with position saves
//!   coalesced by [`StateStore`] and flushed on demand and on drop. Since
//!   state format 2 ([`STATE_FORMAT`]) bookmarks carry ids, deletions are
//!   recorded, and notes replaced by another computer's edit are kept.
//! - [`Recent`] files and the [`library`]: folders, the bookshelf in
//!   `library.json`, sidecar sync wired to the folders, and search through
//!   [`fulltext::FullTextIndex`].
//! - [`settings_io`]: settings and key overrides exported to and imported
//!   from one JSON (or TOML) document, validated before anything is
//!   written, with backups.
//! - [`profiles`]: named settings profiles in `profiles.toml`, and
//!   [`stats`]: reading statistics in `stats.json` (Agent W3e).
//! - [`migrate`]: importing star's settings, positions, bookmarks, notes,
//!   highlights, recents, library, keybindings, and sidecars.
//! - Folder sidecars (`<folder>/.textweaver/progress.json`) and their merge
//!   rules, ported from `star/sync.py`, in [`sync`].
//! - [`sync_ids`]: `sync-ids.json`, each document's sync id for sync
//!   between computers (ADR-0049), keyed by the local path key.
//! - [`sync_scope`]: every setting marked portable (it syncs) or machine
//!   (it never does), and the portable values taken out of and put into
//!   settings.
//!
//! - [`cards`]: study cards made from notes, highlights, and headings,
//!   with the grades given them, in `cards/<doc-key>.json` (B1-f1).
//! - [`schedule`]: when each card is due, by SM-2 from its grades (B1-f2).
//!
//! - [`reading_aids`]: the saved form of the `[reading_aids]` settings,
//!   which `textweaver-aids` converts into its working types.
//!
//! Timestamps are UTC: Unix seconds in textweaver's own files, RFC 3339
//! strings in the sidecar ([`time`]).
//!
//! This crate depends only on `textweaver-core` among the workspace crates
//! (ADR-0001, checked by `cargo xtask deps --check`): keymap overrides are
//! stored as plain strings and interpreted by `textweaver-keymap`, and the
//! reading-aid settings are plain data that `textweaver-aids` converts.
//!
//! Owner: Agent C.

mod atomic;
pub mod cards;
pub mod catalog_settings;
pub mod cw_practice;
mod doc_state;
pub mod fulltext;
pub mod graph;
pub mod helpers;
pub mod library;
pub mod live_settings;
pub mod live_source_file;
pub mod migrate;
pub mod notes;
mod paths;
pub mod profiles;
pub mod reading_aids;
mod recent;
pub mod schedule;
mod settings;
pub mod settings_io;
pub mod stats;
pub mod sync;
pub mod sync_ids;
pub mod sync_scope;
pub mod time;

pub use atomic::atomic_write;
pub use cards::{Card, CardDeck, CardKind, CardSource, CardStore, Grade, Imported, Review};
pub use catalog_settings::{
    CATALOG_BOOKS_DIR, CATALOG_FORMATS, CATALOG_SERVER_ID_MAX, CatalogServer, CatalogServers,
    CatalogsSettings, SyncAhead, SyncBehind, SyncDirection, SyncMatch, catalog_server_id_ok,
};
pub use cw_practice::{CwPractice, PracticeScore};
pub use doc_state::{
    Anchor, Bookmark, ClockStamp, DEFAULT_DEBOUNCE, Deletion, Deletions, DocKey, DocState,
    LEGACY_STATE_FORMAT, MarkKind, MergeReport, NOTE_BACKUPS_MAX, NoteBackup, STATE_FORMAT,
    StateStore, TextStamp, percent,
};
pub use fulltext::{FullTextIndex, SearchHit, SimpleIndex};
pub use graph::{Graph, GraphEdge, GraphFormat, GraphNode};
pub use helpers::{find_helper, find_helper_in, lou_translate};
pub use library::{
    Library, LibraryEntry, LibraryItem, LibrarySync, NotedDoc, QueueEntry, ScannedDoc,
};
pub use live_settings::{
    DEFAULT_CHECKIN_TOPIC, DEFAULT_SHARE_TOPIC, LIVE_DECIMALS_MAX, LIVE_SECONDS_MAX,
    LiveBrokerSettings, LiveField, LiveNotice, LiveSettings, LiveSourceSettings, LiveTls, LiveView,
    MQTT_PORT, MQTT_TLS_PORT, field_path_segments, live_source_id_ok,
};
pub use live_source_file::{
    LIVE_SOURCE_FILE_EXTENSION, LIVE_SOURCE_FILE_MAX, LiveFileError, LiveFileNote, LiveSourceFile,
    live_source_file_text, read_live_source_file,
};
pub use notes::{
    Annotation, Backlink, Backlinks, Highlight, Note, NotesExport, Relation, RelationType,
};
pub use paths::{COMPONENTS_DIR, MEDICAL_OVERLAY_FILE, Paths, components_dir, find_in_components};
pub use profiles::{ProfileError, ProfileImport, Profiles};
pub use recent::{Recent, RecentEntry};
pub use settings::{
    AccessMode, AccessibilitySettings, AfterEnd, AppleBackend, AppleSettings, AudioExportFormat,
    AuthoringSettings, BookAudio, BrailleGrade, BrailleSettings, BrailleTableFormat, BrfCode,
    CW_CODE_BACKSPACE, CW_CODE_ENTER, CW_CODE_ESCAPE, CW_CODE_MAX_ELEMENTS, CW_CODE_PALETTE,
    CW_CODE_SHIFT, CW_CODE_SPACE, CW_MAX_KEYING_WPM, CW_MAX_WPM, CW_MIDI_OFF, CW_MIN_WPM,
    CW_PRACTICE_DELAY_MS, CW_PRACTICE_GROUP, CW_PRACTICE_GROUPS, CW_PRACTICE_LISTEN_PAUSE_MS,
    CW_PRACTICE_SEND_PAUSE_MS, CW_PRACTICE_SESSION_MINUTES, CW_PRACTICE_THRESHOLD,
    CW_SHIFT_FIGURES, CW_SHIFT_PAIRS_MAX, CW_SHIFT_SIGNS, CW_TONE_RANGE_HZ, CW_WEIGHT_RANGE,
    CW_WORD_GAP_RANGE, CitationReading, ColorSettings, CommunityLexiconSettings,
    ComponentsSettings, CursorPlacement, CwKeyer, CwKeys, CwPracticeMode, CwPracticeModeChoice,
    CwPracticeOrder, CwSettings, CwTypingIn, DEFAULT_HEADER_BUTTONS, DEFAULT_TOOLBAR_BUTTONS,
    DISPLAY_CELLS_RANGE, DectalkSettings, DictationSettings, DigitRow, DisplaySettings,
    EciDictionaries, EciSettings, EditingSettings, EspeakHelper, EspeakSettings, ExportSettings,
    FootnoteMode, GuiAnnounce, GuiSettings, GuiSidebar, GuiWindow, HighlightSettings,
    HighlightShape, HintsLine, InterfaceAnnouncements, InterfaceSettings, KeyboardSettings,
    KeymapOverrides, KeymapPreset, LexiconSettings, LibrarySettings, MathBrailleCode, MathDisplay,
    MathEngine, MedicalLexiconSettings, NormalizationSettings, OcrEngine, PALETTE_MAX,
    PREVIEW_DELAY_MS, PREVIEW_DELAY_RANGE_MS, PaletteEntry, PiperPhonemizer, PiperSettings,
    PositionPolicy, PreviewFollow, PreviewSettings, QuietScreen, REMOVED_SETTINGS,
    RESERVED_SETTINGS, ReadingSettings, RememberedVoice, RevisionReading, RtlDisplay, SapiSettings,
    SayAll, Settings, SettingsLoad, SettingsStore, SpeechSettings, StatsSettings, StopAt,
    SubtitleFormat, SubtitleKaraoke, SummarySettings, SyncSettings, TableMode, UpdatesSettings,
    cw_code_in_words, cw_shift_pairs_shaped, default_palette, drop_removed_settings,
    migrate_preview_follow,
};
// The Morse code tree's size (beta 7, wave 4), kept on a line of its own.
pub use settings::{
    CW_TREE_ZOOM, CW_TREE_ZOOM_STEP, CwTreeDirection, CwTreeViewMode, cw_tree_zoom_step,
};
// Keying comfort (beta 7, wave 4), kept on a line of its own.
pub use settings::{
    CW_CONTACT_FILTER_MS, CW_DAH_RANGE, CW_KEYING_START_WPM, CW_KEYING_STEP, CW_LETTER_GAP_RANGE,
    CW_REPEAT_PAUSE_MS, CW_SAME, CW_SIDETONE_EDGE_MS, CwKeyProfile, CwMemory, CwOrSame, CwPatience,
    cw_stepped, migrate_keyer_memory, migrate_keying_follows,
};
// Tap keying (beta 8), kept on a line of its own.
pub use settings::{CW_TAP_LETTER_PAUSE_MS, CwKeyAction};
pub use settings_io::{
    Applied, Change, ChangeArea, ExportFormat, ExportOptions, ImportMode, ImportPlan,
    SettingsIoError,
};
pub use stats::{DocStats, ReadingStats, ReviewItem, StatsDelta};
pub use sync::{ConflictPolicy, SidecarStore};
pub use sync_ids::{SyncIdEntry, SyncIds};
pub use sync_scope::SettingScope;

/// Persistence failures.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// File system error.
    #[error("{path}: {source}")]
    Io {
        /// The file involved.
        path: std::path::PathBuf,
        /// The underlying error.
        #[source]
        source: std::io::Error,
    },
    /// TOML could not be parsed.
    #[error("{path}: {message}")]
    Parse {
        /// The file involved.
        path: std::path::PathBuf,
        /// Parser message.
        message: String,
    },
    /// No platform configuration directory could be determined.
    #[error("no configuration directory available")]
    NoConfigDir,
}

/// Current time as Unix seconds (UTC). star stored zone-less local time
/// strings; textweaver stores UTC seconds and converts on migration.
pub fn now_ts() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}
