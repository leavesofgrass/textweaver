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
    let book = dir.path().join("notes.txt");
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
