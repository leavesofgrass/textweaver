//! textweaver's app, the GUI on Masonry, Xilem's widget layer (ADR-0027).
//! Its binary is `textweaver`, the one program the packages ship, which
//! also runs the terminal program ([`dispatch`]).
//!
//! The stack is all Rust: Masonry widgets, Vello rendering, Parley text
//! layout, AccessKit accessibility, and winit windows. The app core
//! (`textweaver-app`) does the work; this crate draws it and exposes it to
//! screen readers.
//!
//! - [`gui`]: the window's widget tree and the driver.
//! - [`document`]: the `DocumentView` widget, with the reading aids it
//!   draws (text spacing, the ruler, bionic reading, difficult words).
//! - [`rsvp`]: the RSVP panel, one word at a time under the document.
//! - [`braille`]: the Braille view, the current line drawn as braille dots
//!   in a bar under RSVP.
//! - [`sidebar`]: the Contents and Notes panels beside the document, and
//!   F6 between the window's regions.
//! - [`preview`]: the preview pane beside the editor in edit mode.
//! - [`widgets`]: the root, panels, buttons, and the live-region announcer.
//! - [`dialog`]: in-window dialogs: prompts and lists.
//! - [`cw_input`]: Morse keying from the window's keys, mouse buttons and
//!   focus; [`cw_typing`]: where keyed text lands in the window.
//! - [`menus`]: the menus, native on Windows and macOS, from the app's model,
//!   and the context menu.
//! - [`clipboard`]: the system clipboard Paste reads (HTML everywhere, RTF
//!   on Windows), so formatted text pastes as Markdown.
//! - [`file_chooser`]: Open with the system's own file chooser.
//! - [`settings_dialog`]: the settings dialog, built from the app's schema.
//! - [`voices`]: the voice manager, every engine's voices.
//! - [`runs`]: the document as AccessKit text runs, with stable ids.
//! - [`window`]: the part of a large document the view holds.
//! - [`caret`]: caret moves that need no layout.
//! - [`keys`]: key events as keymap chords, and each platform's caret keys.
//! - [`parity`]: where each keymap action is handled in the window.
//! - [`theme`]: textweaver's themes on Masonry's widgets.
//! - [`fonts`]: the bundled fonts and the reader's font setting.
//! - [`font_chooser`]: the font chooser's lists, ported from the spike.
//! - [`setup`]: building the app for the GUI.
//! - [`system_colors`]: the system's colors in a high contrast mode.
//! - [`dark_mode`]: the title bar and menus follow the theme.
//! - [`background`]: `--background` windows that never take the
//!   foreground (Windows).
//! - [`console`]: the terminal the program was started from, on Windows.
//! - [`dispatch`]: whether the one program runs the app or the terminal
//!   program (`--tw`, the name `tw`, a `tw` command).
//! - [`graphics`]: which graphics API the window draws with (opt-in).
//! - `screenshot` (feature `screenshot`): the window drawn to a PNG.
//! - `frames` (feature `screenshot`): the frame-time probe,
//!   `--measure-frames`.
//!
//! Owner: Agent W3b.

pub mod background;
pub mod bars;
pub mod blink;
pub mod braille;
pub mod caret;
pub mod clipboard;
pub mod code_tree;
pub mod console;
pub mod cw_input;
pub mod cw_typing;
pub mod dark_mode;
pub mod dialog;
pub mod dispatch;
pub mod document;
pub mod file_chooser;
pub mod find_panel;
pub mod font_chooser;
pub mod fonts;
#[cfg(feature = "screenshot")]
pub mod frames;
pub mod graphics;
pub mod gui;
pub mod icon;
pub mod keys;
pub mod log;
pub mod menus;
pub mod parity;
pub mod placement;
pub mod preview;
pub mod qr_view;
pub mod rsvp;
pub mod runs;
pub mod safety;
#[cfg(feature = "screenshot")]
pub mod screenshot;
pub mod session_end;
pub mod settings_dialog;
pub mod setup;
pub mod sidebar;
pub mod system_colors;
pub mod theme;
pub mod voices;
pub mod widgets;
pub mod window;
