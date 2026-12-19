//! The textweaver application core, independent of any UI.
//!
//! [`App`] is the only owner of mutable state. Frontends translate input into
//! [`Command`]s, call [`App::dispatch`], and act on the returned [`Effect`]s
//! (redraw, quit, prompt, list). Speech status is pulled with
//! [`App::poll_speech`] from the frontend's event loop. Everything here is
//! testable without a terminal.
//!
//! What the app does, briefly:
//!
//! - **Reading**: continuous from the cursor, or one unit in place
//!   (character, word, sentence, line, selection); pause resumes from the
//!   last confirmed word (or wherever the cursor moved meanwhile); replay
//!   always reads.
//! - **Navigation**: sentence (with star's "more than three words in" rule
//!   for previous), paragraph, heading (read and move-only variants), table,
//!   list, list item, link, chapter (section breaks, else level-1 headings;
//!   "more than five words in" for previous), caret by word, line, and page,
//!   document start and end, go-to.
//! - **History**: one rule, documented on the `nav` module: every jump of a
//!   sentence or larger, structural jump, find, go-to, and bookmark jump
//!   records its departure point once.
//! - **Speech Cursor**: line mode that reads one line per move, "blank" for
//!   empty lines, clamps without wrapping, and reads on with Enter.
//! - **Find**, **bookmarks**, **selection**, **rate / pitch / volume /
//!   speed presets**, **themes**, **keyboard help** and **command palette**
//!   generated from the keymap.
//! - **Persistence**: the reading position, history, and bookmarks are saved
//!   on quit and on switching documents, and restored on open (first word at
//!   or after the saved position, when `auto_resume` is on). Settings are
//!   saved as soon as they change (see below).
//! - **Announcements**: every state change goes to the status line
//!   ([`App::status`], which doubles as the TUI's `StatusLineAnnouncer`) and
//!   the configured announcer, filtered by verbosity; with self-voicing they
//!   are also spoken, but never over document reading unless they are
//!   errors. While reading, navigation feedback goes to the status line
//!   only: the reading itself is what the user hears.
//!
//! # Verbosity
//!
//! | Level | What is announced |
//! |---|---|
//! | Low | Errors; boundaries ("No next heading.", "End of document."); the content reached by a navigation (a preview of the sentence, the heading text); explicit requests (position, rate, pitch, volume, theme, bookmarks, find results, prompts) |
//! | Normal | Low, plus structure labels in navigation ("Heading level 2: ..."), state changes ("Paused.", "Stopped.", "Canceled.", "Speech Cursor off."), and search clearing |
//! | High | Normal, plus line and percentage in every navigation message, the document title and mode in "where am I", scrolling, and "Done reading." |
//!
//! # Deliberate differences from star
//!
//! - One history rule for every frontend (star's TUI and GUI recorded
//!   different events, and the TUI recorded bookmark and chapter jumps
//!   twice); the live position is remembered on the first Back so Forward
//!   returns to it.
//! - Paragraph and heading navigation start from the reading position, not
//!   the top of the viewport; next paragraph at the end says so instead of
//!   clamping silently.
//! - Bookmarks go to the first word at or after their position (star's GUI
//!   rule, not the TUI's closest word); bookmark and find navigation wrap
//!   and announce it.
//! - Caret moves by word and line stop reading and speak the new word or
//!   line (star kept reading and paused caret-following for three seconds).
//! - Resume re-reads from the last confirmed word on every backend.
//! - Speech Cursor lines are canonical-text lines (ADR-0002), not wrapped
//!   display lines.
//! - Chapters are section breaks, else level-1 headings (star's chapter
//!   indices were always 0).
//! - `highlight.lead_words` shifts only the drawn highlight, counted so
//!   star's default of 1 is the word being heard ([`App::highlight_lead`]);
//!   the TUI now honors it too (star's TUI ignored it).
//! - The position is also saved every 30 seconds while it moves
//!   ([`App::tick`]), and settings are saved as soon as they change.
//!
//! # Editing, notes, and JSON-RPC (wave 2)
//!
//! - **Edit mode** (Ctrl+E) edits the source text with typing echo,
//!   Markdown formatting, undo and redo, Save, Save As, New, star's
//!   Save / Discard / Cancel decisions, autosave snapshots, and recovery at
//!   startup ([`App::offer_recovery`]); see the `edit` module notes for how
//!   positions move between the source and the canonical text.
//! - **Notes and highlights** ([`NoteCommand`], [`Note`],
//!   [`UserHighlight`]): add, list, jump, edit, delete, all announced; with
//!   bookmark rename and delete from the bookmark list.
//! - **[`rpc`]**: JSON-RPC 2.0 over any reader and writer, which
//!   `tw serve --stdio` runs (ADR-0015). Actions that ask first (quit,
//!   delete note) take `confirm`.
//!
//! # Wave 2 wiring (Agent D3)
//!
//! - **Speech status** is matched by the `ReadingGeneration` each `read`
//!   returns; anything from another reading is dropped. Capability changes
//!   (a voice without word events, pitch, or volume) are announced.
//! - **Notes and highlights** are the store's typed `DocState::notes` and
//!   `DocState::highlights`, moved across edits by `DocState::shift`.
//! - **Library** (`open_library`): folder documents and recent files;
//!   opening records the bookshelf, and positions sync through library
//!   folders' sidecars under `[sync] position_policy`.
//! - **Settings** reach the engines and the speech service
//!   ([`speech_registry_for`], [`service_config`]); `[keyboard]
//!   character_keys` is applied at startup and toggled with F9.
//!
//! # Screen readers (Agent P2c)
//!
//! `[accessibility] mode` (self-voicing, screen-reader, hybrid; cycled with
//! Alt+Shift+A) decides whether each message, echo, caret move, and piece
//! of read text is spoken, shown on the status line, or both, so a screen
//! reader that reads the status line does not repeat textweaver's voice.
//! See the `access` module and `docs/screen-readers.md`.
//!
//! # Authoring and navigation (Agent P2b)
//!
//! - **Structure while editing** (`structure`): the Markdown source is
//!   parsed with pulldown-cmark's source offsets, so markers sit on the
//!   text being written and are parsed again when typing pauses; the same
//!   markers carry positions between the source and the canonical text.
//!   [`App::wait_for_structure`] waits for a background parse.
//! - **Lists** (`lists`): the outline (Alt+O) and the citation picker
//!   filter as you type ([`Command::FilterList`], [`App::list_filter`]);
//!   spelling, find-and-replace, and template lists.
//! - **Citations** (`citations`), **export and preview** (`publish`;
//!   both need the `publish` cargo feature, on by default; without it the
//!   commands say they are not in this build),
//!   **spelling** (`spell`), **tables** (`tables`), **links and
//!   footnotes** (`links`), **find and replace one at a time**
//!   (`replace`), **templates** (`templates`, [`local_date`]).
//! - Exports and reference lookups run on other threads and finish in
//!   [`App::tick`]; [`App::wait_for_background`] waits for them in tests.
//!   Files and addresses open through [`App::set_launcher`] (the system's
//!   default program otherwise, only in a session that keeps files).
//!
//! # The app core for the GUI (Wave 3, Agent W3a; ADR-0024)
//!
//! - **[`window`]**: [`DocWindow`], about [`WINDOW_UNITS`] UTF-16 units of
//!   text around the focus, paragraph-aligned, which slides while reading
//!   and recentres on jumps, with control offsets in [`Units`];
//!   [`Session::revision`] says when the text changed.
//! - **[`list_model`]**: the list shown ([`App::list_model`]) and the prompt
//!   open ([`App::prompt_model`]), driven by [`Command::ListKey`],
//!   [`Command::ListFocus`], and [`Command::PromptKey`], for every frontend.
//! - **[`wake`]**: [`App::set_waker`], rung by the speech thread, the writer,
//!   and background jobs; [`App::tick_interval`].
//! - **[`Command::ReplaceRange`]**: edits made in a native text control.
//! - **[`settings_schema`]**: [`SettingsSchema`] from the store's own keys,
//!   [`App::set_setting`], and the settings screen (the Settings action).
//! - **Off the input thread**: [`opening`] (large files open in the
//!   background), settings saves on the writer, the misspelling count after
//!   a save, and [`App::start_speech_in_background`].
//!
//! Owner: Agent D.

mod about;
mod access;
mod actions;
pub mod align;
pub mod anki;
mod announce;
mod app;
mod audio_export;
mod authoring;
mod authoring_state;
mod batch;
mod book_audio;
mod braille_file;
pub mod braille_view;
pub mod browse;
pub mod buttons;
mod cards;
#[cfg(feature = "catalogs")]
mod catalog_browse;
#[cfg(feature = "catalogs")]
mod catalog_check;
#[cfg(feature = "catalogs")]
pub mod catalog_cli;
#[cfg(feature = "catalogs")]
mod catalog_download;
#[cfg(feature = "catalogs")]
pub mod catalog_http;
#[cfg(feature = "catalogs")]
mod catalog_servers;
mod catalogs;
pub mod changes;
// In-reader export, preview, and citations: the full modules with the
// `publish` feature, stand-ins that say "not in this build" without it.
#[cfg(feature = "publish")]
mod citations;
#[cfg(not(feature = "publish"))]
#[path = "lean/citations.rs"]
mod citations;
pub mod clipboard;
pub mod clipboard_image;
mod colors;
mod command;
mod command_list;
pub mod components;
mod cw;
mod cw_comfort;
pub mod cw_features;
mod cw_keying;
mod cw_learning;
pub mod cw_midi;
mod cw_practice;
mod cw_setup;
pub mod cw_source;
pub mod cw_tap;
mod cw_tree;
mod cw_tree_model;
mod cw_typing;
mod details_form;
pub mod device_lists;
mod dictation;
pub mod disk;
mod edit;
mod export;
mod extra;
mod find_scan;
pub mod first_run;
mod font_download;
mod frame_cache;
mod frontend_list;
mod goto;
#[cfg(feature = "grammar")]
mod grammar;
mod help;
mod help_docs;
mod language;
mod library;
mod links;
#[cfg(feature = "lint")]
pub mod lint;
pub mod list_model;
mod lists;
pub mod live;
pub mod logfile;
mod marks;
mod math_display;
mod math_explore;
mod mdline;
pub mod menu;
mod nav;
mod notes;
mod obsidian_edit;
pub mod opener;
pub mod opening;
mod overview;
mod pages;
pub mod palette;
pub mod panels;
pub mod path_complete;
pub mod path_prompt;
mod playback;
#[cfg(feature = "catalogs")]
mod position_sync;
#[cfg(feature = "publish")]
pub mod preview_server;
#[cfg(not(feature = "publish"))]
#[path = "lean/preview_server.rs"]
mod preview_server;
#[cfg(feature = "publish")]
mod publish;
#[cfg(not(feature = "publish"))]
#[path = "lean/publish.rs"]
mod publish;
mod queue;
mod reading_aids;
mod reading_form;
mod relations;
mod relocate;
mod replace;
mod restart;
mod reveal;
pub mod rpc;
mod search_options;
pub mod settings_io;
pub mod settings_schema;
pub mod settings_sections;
mod source_passwords;
mod speech_cursor;
pub mod speech_start;
mod spell;
mod status;
mod structure;
mod study;
mod summary;
mod sync;
pub mod sync_engine;
pub mod sync_groups;
pub mod sync_pending;
pub mod synced_library;
mod tables;
mod tasks;
mod templates;
pub mod testing;
pub mod text_util;
mod themes;
pub mod updates;
mod vault;
mod view;
mod voice;
pub mod voice_manager;
pub mod wake;
pub mod window;
mod words;
mod writer;
mod writes;

pub use about::{COPYRIGHT, VERSION_TEXT};
pub use access::{
    SENTENCE_GAP, STATUS_TEXT_LIMIT, access_mode_from_setting, access_mode_setting, digit_row,
    keymap_preset, sentence_duration, startup_keymap,
};
pub use app::{App, AppConfig, AppError, FindState, Mode, Session};
#[cfg(feature = "audio-export")]
pub use audio_export::{read_along_labels, video_options, video_options_for};
pub use authoring::osc52;
pub use authoring_state::{ClientFactory, Launcher};
pub use clipboard::{Clipboard, ClipboardContents, FakeClipboard};
pub use clipboard_image::ClipboardImage;
pub use colors::{COLOR_CHOICES, COLOR_SETTINGS, PaletteColorRow, is_color_setting};
pub use command::{
    CaretMove, Command, Confirm, DestructiveVerb, Effect, NoteCommand, PromptPurpose,
};
pub use command_list::CommandRow;
pub use cw_practice::PracticeKeying;
pub use cw_tree::{CwTreeFit, CwTreeMove, CwTreeSize, CwTreeView, SizeSaid, tree_size};
pub use cw_tree_model::{CodeTree, TreeNode};
pub use cw_typing::{CW_QUEUE_LIMIT, CwStep, CwTarget, CwTyped, FieldEdit, SharedCode};
pub use dictation::DictationStatus;
pub use export::{SubtitlePlan, subtitle_plan};
pub use extra::{extra_bindings, extra_chords, extra_command, extra_lookup};
pub use font_download::{InstalledCheck, fonts_folder, use_downloaded_fonts};
pub use goto::parse_go_to;
pub use help::{
    action_help, category_title, chords_text, chords_text_in, help_entries, key_text, named_key,
    named_key_in, palette_matches, palette_matches_in, resolve_command, resolve_command_in,
    short_chords_text, spoken_chord, spoken_key, spoken_text, welcome_text,
    welcome_text_with_menus, written_text,
};
pub use list_model::{ListKey, ListModel, PromptKey, PromptModel};
pub use math_explore::MathMove;
#[cfg(feature = "publish")]
pub use notes::{NotesRecords, export_notes, notes_references};
pub use notes::{UserHighlight, parse_tags};
pub use opener::open_with_system;
pub use opening::{
    open_failure_message, open_failure_message_in, open_failure_reason, open_failure_reason_in,
};
pub use overview::accessibility_lines;
pub use panels::{Panel, PanelEntry, current_entry};
pub use playback::{
    Playback, load_options, narration_policy, plan_with_written_pauses, structural_pauses,
};
#[cfg(feature = "publish")]
pub use publish::page_typography;
pub use reading_aids::{RSVP_STEP, RSVP_WINDOW};
pub use reading_form::{READING_SETTINGS, SpacingPreset, is_reading_setting};
pub use replace::ReplaceStep;
pub use restart::SpeechStarter;
pub use search_options::SearchOptions;
pub use settings_schema::{
    Frontend, Setting, SettingKind, SettingsSchema, TERMINAL_ONLY, WINDOW_ONLY,
};
pub use settings_sections::{Condition, Os, SECTIONS, Section, SettingsContext, applies};
pub use speech_start::start_speech_service;
pub use templates::local_date;
/// The Morse code and its entries, as the code tree's frontends draw them.
pub use textweaver_cw::{Code, Symbol};
pub use textweaver_engines::{
    CODE_FACTORY_LIBRARY, apple_preference, dectalk_config, eci_config, piper_config, sapi_config,
    service_config, speech_registry, speech_registry_for,
};
pub use textweaver_store::Note;
pub use themes::page_theme_css;
pub use view::{Highlight, HighlightKind, Viewport};
pub use wake::{Waker, channel_waker};
pub use window::{DocWindow, Units, WINDOW_UNITS, WindowChange};
pub use words::system_language;

pub use textweaver_a11y as a11y;
pub use textweaver_aids as aids;
#[cfg(feature = "publish")]
pub use textweaver_cite as cite;
pub use textweaver_core as core;
#[cfg(feature = "dictation")]
pub use textweaver_dictation as voice_typing;
pub use textweaver_editor as editor;
pub use textweaver_engines as engines;
pub use textweaver_engines::apple;
pub use textweaver_engines::eci;
pub use textweaver_engines::piper;
pub use textweaver_fonts as fonts;
pub use textweaver_formats as formats;
pub use textweaver_keymap as keymap;
pub use textweaver_lexicon as lexicon;
pub use textweaver_speech as speech;
pub use textweaver_store as store;
pub use textweaver_summary as summaries;
pub use textweaver_sync as sync_folder;
pub use textweaver_text as text;
pub use textweaver_theme as theme;

#[cfg(test)]
mod tests {
    /// The name each top-level `mod` or `pub use` line of this file starts
    /// with, in groups split by blank lines: `mod` lines when `uses` is
    /// false, `pub use` lines when it is true.
    fn names(uses: bool) -> Vec<Vec<String>> {
        let mut groups = vec![Vec::new()];
        for line in include_str!("lib.rs").lines() {
            if line.is_empty() {
                groups.push(Vec::new());
                continue;
            }
            let rest = if uses {
                line.strip_prefix("pub use ")
            } else if line.ends_with(';') {
                ["mod ", "pub mod ", "pub(crate) mod "]
                    .iter()
                    .find_map(|p| line.strip_prefix(p))
            } else {
                None
            };
            if let Some(rest) = rest {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if let Some(group) = groups.last_mut() {
                    group.push(name);
                }
            }
        }
        groups.retain(|g| !g.is_empty());
        groups
    }

    /// The `mod` lines and the `pub use` block stay sorted by name (a
    /// `#[cfg]` or `#[path]` stays on the line above its item), so a new
    /// module goes in its place instead of at the end, where every change
    /// would collide.
    #[test]
    fn mod_and_pub_use_lines_stay_sorted() {
        for uses in [false, true] {
            let groups = names(uses);
            assert!(!groups.is_empty());
            for group in groups {
                let mut sorted = group.clone();
                sorted.sort();
                assert_eq!(group, sorted, "keep these lines of lib.rs sorted");
            }
        }
    }
}
