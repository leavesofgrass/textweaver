//! The catalog server form in the textweaver app (beta 7, Wave 4): each
//! field is a text field named by its label and place, and each
//! password field is a password field of stars with a Show box, named in
//! words. The form keeps nothing a password was typed into anywhere a
//! screen reader or a Braille display could read it.
//!
//! The app is never launched, nothing is saved and nothing reaches a
//! network: the window's tree is built in Masonry's test harness.

#![cfg(feature = "catalogs")]

use std::cell::Cell;
use std::rc::Rc;

use masonry::accesskit::Role;
use masonry::widgets::TextArea;
use masonry_testing::{TestHarness, TestHarnessParams};
use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::keymap::ActionId;
use textweaver_app::testing::{
    catalog_download_finished, catalog_download_needs_answer, catalog_downloads_waiting,
};
use textweaver_app::{Command, PromptKey};
use textweaver_xilem::gui;
use textweaver_xilem::setup::{self, Options};
use textweaver_xilem::theme::{self, Palette};

#[test]
fn the_server_form_names_each_field_and_masks_the_password() {
    let dir = tempfile::tempdir().unwrap();
    let opts = Options {
        no_speech: true,
        home: Some(dir.path().to_path_buf()),
        ..Options::default()
    };
    let said = Shared::new(LogAnnouncer::default());
    let (mut app, _) = setup::build_app(&opts, Box::new(said.clone()));
    let p = Palette::galaxy();
    let tree = gui::build_tree(
        &p,
        Default::default(),
        Some(&app),
        Rc::new(Cell::new(0)),
        Default::default(),
    );
    let mut params = TestHarnessParams::default();
    params.window_size = (1100, 780).into();
    let mut h = TestHarness::create_with(theme::default_properties(&p), tree.root, params);
    let _ = app.dispatch(Command::Action(ActionId::CatalogAdd));
    let c = app.catalog();
    let mut back = None;
    let mut labels = Vec::new();
    for _ in 0..9 {
        let model = app.prompt_model().expect("a field").clone();
        assert!(model.purpose.is_form());
        if model.label.starts_with("Password") {
            let _ = app.dispatch(Command::PromptKey(PromptKey::SetText(
                "pw-in-window".into(),
            )));
            let model = app.prompt_model().unwrap().clone();
            assert!(model.is_masked());
            let show_name = c.tr(model.show_message_ids().0);
            assert_eq!(show_name, "Show the password");
            let (modal, field) = gui::secret_prompt_dialog(
                &p,
                &c,
                &model.label,
                "",
                &model.shown_text(),
                true,
                &show_name,
            );
            gui::open_dialog_in(&mut h, modal, field, &mut back);
            h.edit_widget(gui::PROMPT_FIELD, |mut f| {
                TextArea::set_password(&mut f, true)
            });
            let _ = h.redraw();
            let node = h.access_node(field).unwrap();
            assert_eq!(node.role(), Role::PasswordInput);
            assert_eq!(node.label().as_deref(), Some("Password, 4 of 9"));
            assert_eq!(node.value().as_deref(), Some("************"));
            let show = h.get_widget(gui::PROMPT_SHOW).id();
            let node = h.access_node(show).unwrap();
            assert_eq!(node.role(), Role::CheckBox);
            assert_eq!(node.label().as_deref(), Some("Show the password"));
        } else {
            let (modal, field) =
                gui::prompt_dialog(&p, &c, &model.label, "", &model.shown_text(), false, true);
            gui::open_dialog_in(&mut h, modal, field, &mut back);
            let _ = h.redraw();
            let node = h.access_node(field).unwrap();
            assert_eq!(node.role(), Role::TextInput, "{}", model.label);
            assert_eq!(node.label().as_deref(), Some(model.label.as_str()));
        }
        labels.push(model.label.clone());
        gui::close_dialog_in(&mut h, &mut back);
        let _ = app.dispatch(Command::PromptKey(PromptKey::Tab));
    }
    assert_eq!(
        labels,
        [
            "Name, 1 of 9",
            "Catalog address, 2 of 9",
            "User name, 3 of 9",
            "Password, 4 of 9",
            "Remember the password, 5 of 9, Up or Down Arrow changes",
            "Check quietly for new books, 6 of 9, Up or Down Arrow changes",
            "Position sync address, 7 of 9",
            "Sync uses the same sign-in, 8 of 9, Up or Down Arrow changes",
            "More settings, 9 of 9, Up or Down Arrow changes",
        ]
    );
    let all: Vec<String> = said.lock().texts().iter().map(|s| s.to_string()).collect();
    assert!(
        !all.iter().any(|t| t.contains("pw-in-window")),
        "the password is never said: {all:?}"
    );
    let _ = app.dispatch(Command::PromptKey(PromptKey::Escape));
    assert!(app.settings().catalogs.servers.is_empty());
}

/// "Position sync for this book" is a list box with the focus, one row a
/// server, then no sync and the default, each in words.
#[test]
fn position_sync_for_this_book_is_a_list_of_words_with_the_focus() {
    let dir = tempfile::tempdir().unwrap();
    let opts = Options {
        no_speech: true,
        home: Some(dir.path().to_path_buf()),
        ..Options::default()
    };
    let said = Shared::new(LogAnnouncer::default());
    let (mut app, _) = setup::build_app(&opts, Box::new(said.clone()));
    let _ = app.update_settings(|s| {
        s.catalogs.servers.insert(
            "shelf".into(),
            textweaver_app::store::CatalogServer {
                name: "Home shelf".into(),
                // This computer only: nothing in this test reaches a
                // network, even if a request were made.
                sync: "http://127.0.0.1:9/".into(),
                ..Default::default()
            },
        );
    });
    // A book downloaded from the shelf: only such a book keeps a choice
    // of its own, in its download record.
    let folder = app
        .settings()
        .catalogs
        .server_folder_in(app.paths().expect("paths"), "shelf")
        .expect("the shelf's folder");
    std::fs::create_dir_all(folder.join(".textweaver")).unwrap();
    std::fs::write(
        folder.join(".textweaver").join("catalog-record.json"),
        r#"{"version":1,"books":{"notes.txt":{"server":"shelf","entry":"urn:example:notes","link":"https://example.org/get/notes.txt","title":"Notes"}}}"#,
    )
    .unwrap();
    let book = folder.join("notes.txt");
    std::fs::write(&book, "Words to read.").unwrap();
    let _ = app.open(&book).unwrap();
    let p = Palette::galaxy();
    let tree = gui::build_tree(
        &p,
        Default::default(),
        Some(&app),
        Rc::new(Cell::new(0)),
        Default::default(),
    );
    let mut params = TestHarnessParams::default();
    params.window_size = (1100, 780).into();
    let mut h = TestHarness::create_with(theme::default_properties(&p), tree.root, params);
    let _ = app.dispatch(Command::Action(ActionId::PositionSyncBook));
    let list = app.list_model().expect("the list").clone();
    assert_eq!(list.title, "Position sync for this book");
    assert_eq!(
        list.items,
        [
            "Home shelf, 127.0.0.1",
            "No sync for this book",
            "As other books"
        ]
    );
    let c = app.catalog();
    let mut back = None;
    let (modal, focus) = gui::list_dialog(&p, &c, &list.title, list.items.clone(), 0, true);
    gui::open_dialog_in(&mut h, modal, focus, &mut back);
    let _ = h.redraw();
    assert_eq!(h.focused_widget_id(), Some(focus), "the list has the focus");
    let node = h.access_node(focus).unwrap();
    assert_eq!(node.role(), Role::ListBox);
    gui::close_dialog_in(&mut h, &mut back);
}

/// A catalog download that comes to need the reader (a link into the
/// reader's own network, or a password) never opens a question or a
/// password dialog in the window by itself, whatever the reader is doing:
/// editing, reading, in the settings or answering another question. The
/// keys typed next go where they were going; Enter on the download's row
/// in Downloads asks. Nothing reaches a network.
#[test]
fn a_download_that_needs_the_reader_never_takes_the_keyboard() {
    for password in [false, true] {
        for doing in ["editing", "reading", "settings", "question"] {
            let dir = tempfile::tempdir().unwrap();
            let opts = Options {
                no_speech: true,
                home: Some(dir.path().to_path_buf()),
                ..Options::default()
            };
            let said = Shared::new(LogAnnouncer::default());
            let (mut app, _) = setup::build_app(&opts, Box::new(said.clone()));
            app.update_settings(|s| {
                s.catalogs.servers.insert(
                    "lib".into(),
                    textweaver_app::store::CatalogServer {
                        name: "Example Library".into(),
                        catalog: "https://books.example.org/opds".into(),
                        username: "ada".into(),
                        ..Default::default()
                    },
                );
            })
            .unwrap();
            let _ = app.open_document(
                textweaver_app::text::Document::from_plain_text("A note being written.\n"),
                textweaver_app::store::DocKey::untitled(1),
                "Note".into(),
            );
            let action = match doing {
                "editing" => ActionId::ToggleEditMode,
                "reading" => ActionId::ReadFromCursor,
                "settings" => ActionId::Settings,
                _ => ActionId::Quit,
            };
            let _ = app.dispatch(Command::Action(action));
            let asked_before = app.confirmation_pending();
            catalog_download_needs_answer(&mut app, "lib", "Emma", password);
            let _ = app.tick(std::time::Instant::now());
            assert_eq!(app.confirmation_pending(), asked_before, "{doing}");
            assert!(app.prompt_model().is_none(), "{doing}: a dialog opened");
            // A y typed now answers only what was open before.
            let _ = app.dispatch(Command::Confirm(textweaver_app::Confirm::No));
            assert_eq!(catalog_downloads_waiting(&app), 1, "{doing}");
            if doing == "editing" {
                assert!(app.is_editing());
                let _ = app.dispatch(Command::Action(ActionId::ToggleEditMode));
            }
            let _ = app.dispatch(Command::Action(ActionId::CatalogDownloads));
            let rows = app.list_model().expect("Downloads").items.clone();
            let n = rows
                .iter()
                .position(|r| r.starts_with("Waiting for your"))
                .unwrap_or_else(|| panic!("{doing}: {rows:?}"));
            let _ = app.dispatch(Command::ListFocus(n));
            let _ = app.dispatch(Command::ListKey(textweaver_app::ListKey::Enter));
            if password {
                assert!(app.prompt_model().is_some(), "{doing}");
            } else {
                assert!(app.confirmation_pending(), "{doing}");
            }
        }
    }
}

/// A finished "Download and read" never opens the book in the window over
/// what the reader is doing (editing, reading aloud, the settings): its
/// row says "Ready", and Enter on it opens it.
#[test]
fn a_finished_download_never_opens_over_the_reader() {
    for action in [
        ActionId::ToggleEditMode,
        ActionId::ReadFromCursor,
        ActionId::Settings,
    ] {
        let dir = tempfile::tempdir().unwrap();
        // The server's own downloads folder, a full path, and the book in it.
        let folder = dir.path().join("books");
        std::fs::create_dir_all(&folder).unwrap();
        let book = folder.join("austen-emma.txt");
        std::fs::write(&book, "Emma Woodhouse, handsome, clever, and rich.\n").unwrap();
        let opts = Options {
            no_speech: true,
            home: Some(dir.path().to_path_buf()),
            ..Options::default()
        };
        let said = Shared::new(LogAnnouncer::default());
        let (mut app, _) = setup::build_app(&opts, Box::new(said.clone()));
        app.update_settings(|s| {
            s.catalogs.servers.insert(
                "lib".into(),
                textweaver_app::store::CatalogServer {
                    name: "Example Library".into(),
                    catalog: "https://books.example.org/opds".into(),
                    folder: folder.to_string_lossy().into_owned(),
                    ..Default::default()
                },
            );
        })
        .unwrap();
        let _ = app.open_document(
            textweaver_app::text::Document::from_plain_text("A note being written."),
            textweaver_app::store::DocKey::untitled(1),
            "Note".into(),
        );
        let _ = app.dispatch(Command::Action(action));
        let effects = catalog_download_finished(&mut app, "lib", "Emma", book.clone());
        assert!(effects.is_empty(), "{action:?}: the book opened");
        assert!(
            app.status_text().starts_with("Ready. Enter to read."),
            "{action:?}: {}",
            app.status_text()
        );
        if action == ActionId::ToggleEditMode {
            assert!(app.is_editing());
            let _ = app.dispatch(Command::Action(ActionId::ToggleEditMode));
        }
        let _ = app.dispatch(Command::Action(ActionId::CatalogDownloads));
        let rows = app.list_model().expect("Downloads").items.clone();
        assert!(
            rows.iter().any(|r| r == "Ready. Enter to read. Emma."),
            "{action:?}: {rows:?}"
        );
    }
}
