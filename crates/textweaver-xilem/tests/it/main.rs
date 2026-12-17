//! The integration tests of `textweaver-xilem`, as one test program.
//!
//! Each module was a file of its own in `tests/`. Every test program
//! links the crate and its dependencies again, so they are kept as
//! one (W7t). Add a new integration test as a module in this folder,
//! never as a new file directly in `tests/`.

mod announcements;
mod catalog_app;
mod code_tree;
mod colors_dialog;
mod cw_sources;
mod cw_typing;
mod dialogs;
mod document_view;
mod edit_mode;
mod frame_theme;
mod highlight_paint;
mod live_app;
mod live_document;
mod mouse_select;
mod preview;
mod settings_dialog;
mod sidebar;
mod tree_snapshots;
mod voice_manager;
mod window_tree;
