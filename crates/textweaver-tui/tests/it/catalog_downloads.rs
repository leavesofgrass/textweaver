//! Catalog downloads in the terminal reader (beta 7, Wave 4): a download
//! that comes to need the reader (a link into the reader's own network, a
//! password) never takes the keyboard. Whatever the reader is doing when
//! it comes (editing, reading, in the settings, answering another
//! question), no question and no password prompt opens: the keys typed
//! next go where they were going, and a typed line never reaches a
//! server. Enter on the download's row in Downloads asks.
//!
//! Nothing reaches a network and no password store is touched: the
//! download is put in its waiting state by the app's test support.

#![cfg(feature = "catalogs")]

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{CatalogServer, DocKey};
use textweaver_app::testing::{
    catalog_download_finished, catalog_download_needs_answer, catalog_downloads_waiting,
};
use textweaver_app::text::Document;
use textweaver_app::theme::ColorSupport;
use textweaver_app::{App, AppConfig, Command};
use textweaver_tui::Tui;

#[derive(Clone, Copy, Debug)]
enum Doing {
    Editing,
    Reading,
    Settings,
    AnotherQuestion,
}

fn key(tui: &mut Tui, code: KeyCode) {
    tui.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn typed(tui: &mut Tui, s: &str) {
    for c in s.chars() {
        key(tui, KeyCode::Char(c));
    }
}

fn tui() -> Tui {
    tui_in(None)
}

/// The reader, with its data folder under `home` when given.
fn tui_in(home: Option<&std::path::Path>) -> Tui {
    let mut app = App::new(AppConfig {
        paths: home.map(textweaver_app::store::Paths::under),
        ..AppConfig::for_tests()
    });
    let _ = app.update_settings(|s| {
        s.catalogs.servers.insert(
            "lib".into(),
            CatalogServer {
                name: "Example Library".into(),
                catalog: "https://books.example.org/opds".into(),
                username: "ada".into(),
                ..CatalogServer::default()
            },
        );
    });
    app.open_document(
        Document::from_plain_text("A note being written.\n"),
        DocKey::untitled(1),
        "Note".into(),
    );
    Tui::with_color_support(app, ColorSupport::NoColor)
}

#[test]
fn a_download_that_needs_the_reader_never_takes_the_keyboard() {
    for password in [false, true] {
        for doing in [
            Doing::Editing,
            Doing::Reading,
            Doing::Settings,
            Doing::AnotherQuestion,
        ] {
            let mut t = tui();
            match doing {
                Doing::Editing => {
                    let _ = t
                        .app_mut()
                        .dispatch(Command::Action(ActionId::ToggleEditMode));
                    assert!(t.app().is_editing());
                }
                Doing::Reading => {
                    let _ = t
                        .app_mut()
                        .dispatch(Command::Action(ActionId::ReadFromCursor));
                }
                Doing::Settings => {
                    t.handle_key(KeyEvent::new(KeyCode::F(10), KeyModifiers::SHIFT));
                    assert_eq!(t.list().expect("settings").title, "Settings");
                }
                Doing::AnotherQuestion => {
                    let _ = t.app_mut().dispatch(Command::Action(ActionId::Quit));
                    assert!(t.app().confirmation_pending());
                }
            }
            // The download's answer arrives in the background.
            catalog_download_needs_answer(t.app_mut(), "lib", "Emma", password);
            t.tick();
            if !matches!(doing, Doing::AnotherQuestion) {
                assert!(
                    !t.app().confirmation_pending(),
                    "{doing:?}: a question opened"
                );
            }
            assert!(
                t.app().prompt_model().is_none(),
                "{doing:?}: a prompt opened"
            );
            // The reader goes on typing: a y, then a line and Enter.
            typed(&mut t, "y");
            typed(&mut t, "secret-typed");
            key(&mut t, KeyCode::Enter);
            t.tick();
            assert_eq!(
                catalog_downloads_waiting(t.app()),
                1,
                "{doing:?}: a typed key answered the download"
            );
            if matches!(doing, Doing::Editing) {
                assert!(t.app().is_editing());
            }
            if matches!(doing, Doing::Settings) {
                // The keys went to the settings' filter, where they were
                // going.
                let title = &t.list().expect("settings").title;
                assert!(title.ends_with("ysecret-typed"), "{title}");
            }
            // Enter on its row in Downloads asks, and only then.
            key(&mut t, KeyCode::Esc);
            if t.app().confirmation_pending() {
                let _ = t
                    .app_mut()
                    .dispatch(Command::Confirm(textweaver_app::Confirm::No));
            }
            if t.app().is_editing() {
                let _ = t
                    .app_mut()
                    .dispatch(Command::Action(ActionId::ToggleEditMode));
            }
            let _ = t
                .app_mut()
                .dispatch(Command::Action(ActionId::CatalogDownloads));
            let rows = t.list().expect("Downloads").items.clone();
            let n = rows
                .iter()
                .position(|r| r.starts_with("Waiting for your"))
                .unwrap_or_else(|| panic!("{doing:?}: {rows:?}"));
            for _ in 0..n {
                key(&mut t, KeyCode::Down);
            }
            key(&mut t, KeyCode::Enter);
            if password {
                assert!(t.app().prompt_model().is_some(), "{doing:?}");
            } else {
                assert!(t.app().confirmation_pending(), "{doing:?}");
                assert!(
                    t.app()
                        .status_text()
                        .starts_with("Link into your own network: Emma? y or n"),
                    "{}",
                    t.app().status_text()
                );
            }
        }
    }
}

/// A finished "Download and read" never opens the book over what the
/// reader is doing: editing, reading aloud, the settings. Its row says
/// "Ready" and one line says so; Enter on the row opens it.
#[test]
fn a_finished_download_never_opens_over_the_reader() {
    for doing in [Doing::Editing, Doing::Reading, Doing::Settings] {
        let dir = tempfile::tempdir().unwrap();
        let mut t = tui_in(Some(dir.path()));
        // The book in the server's own downloads folder (the default).
        let folder = textweaver_app::store::Paths::under(dir.path())
            .data_dir
            .join("catalog-books")
            .join("lib");
        std::fs::create_dir_all(&folder).unwrap();
        let book = folder.join("austen-emma.txt");
        std::fs::write(&book, "Emma Woodhouse, handsome, clever, and rich.\n").unwrap();
        // A book anywhere else is refused by the helper: nothing happens.
        let stray = dir.path().join("austen-emma.txt");
        std::fs::write(&stray, "Emma.\n").unwrap();
        assert!(catalog_download_finished(t.app_mut(), "lib", "Emma", stray).is_empty());
        assert!(
            !dir.path().join(".textweaver").exists(),
            "no record written outside the downloads folder"
        );
        match doing {
            Doing::Editing => {
                let _ = t
                    .app_mut()
                    .dispatch(Command::Action(ActionId::ToggleEditMode));
            }
            Doing::Reading => {
                let _ = t
                    .app_mut()
                    .dispatch(Command::Action(ActionId::ReadFromCursor));
            }
            _ => {
                t.handle_key(KeyEvent::new(KeyCode::F(10), KeyModifiers::SHIFT));
            }
        }
        let effects = catalog_download_finished(t.app_mut(), "lib", "Emma", book.clone());
        t.tick();
        assert!(effects.is_empty(), "{doing:?}: the book opened");
        assert!(
            t.app().status_text().starts_with("Ready. Enter to read."),
            "{doing:?}: {}",
            t.app().status_text()
        );
        match doing {
            Doing::Editing => assert!(t.app().is_editing()),
            Doing::Settings => {
                assert_eq!(t.list().expect("settings").title, "Settings")
            }
            _ => {}
        }
        // Enter on its row in Downloads opens it.
        key(&mut t, KeyCode::Esc);
        if t.app().is_editing() {
            let _ = t
                .app_mut()
                .dispatch(Command::Action(ActionId::ToggleEditMode));
        }
        let _ = t
            .app_mut()
            .dispatch(Command::Action(ActionId::CatalogDownloads));
        let rows = t.list().expect("Downloads").items.clone();
        assert!(
            rows.iter().any(|r| r == "Ready. Enter to read. Emma."),
            "{doing:?}: {rows:?}"
        );
    }
}
