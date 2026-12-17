//! The catalog server form in the terminal reader (beta 7, Wave 4): the
//! keys a reader presses reach the app's form. Each field is the prompt
//! line, its label first and its value after it, inside one 40-cell
//! Braille line; Tab and Shift+Tab move and keep what was typed; Up and
//! Down change a switch in place; the password is stars on the line and
//! never said; Escape cancels.
//!
//! Nothing reaches a network: the test never saves, so no server is
//! contacted, and no password store is touched.

#![cfg(feature = "catalogs")]

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{AccessMode as ModeSetting, Settings};
use textweaver_app::testing::recording_service;
use textweaver_app::theme::ColorSupport;
use textweaver_app::{App, AppConfig, Command};
use textweaver_tui::Tui;
use textweaver_tui::ui::{BRAILLE_CELLS, braille_cells};

const WIDTH: u16 = 80;
const HEIGHT: u16 = 24;

struct Harness {
    tui: Tui,
    term: Terminal<TestBackend>,
}

fn launch() -> Harness {
    let mut settings = Settings::default();
    settings.accessibility.mode = ModeSetting::ScreenReader;
    let (speech, _log) = recording_service().unwrap();
    let app = App::new(AppConfig {
        settings,
        speech,
        self_voicing: true,
        backend_name: "test-recording".into(),
        ..AppConfig::for_tests()
    });
    let mut h = Harness {
        tui: Tui::with_color_support(app, ColorSupport::NoColor),
        term: Terminal::new(TestBackend::new(WIDTH, HEIGHT)).unwrap(),
    };
    h.draw();
    h
}

impl Harness {
    fn draw(&mut self) {
        let tui = &mut self.tui;
        self.term.draw(|f| tui.draw(f)).unwrap();
    }

    fn press(&mut self, code: KeyCode, mods: KeyModifiers) {
        self.tui.handle_key(KeyEvent::new(code, mods));
        self.draw();
    }

    fn key(&mut self, code: KeyCode) {
        self.press(code, KeyModifiers::NONE);
    }

    fn typed(&mut self, s: &str) {
        for c in s.chars() {
            self.key(KeyCode::Char(c));
        }
    }

    /// The prompt line, at the bottom.
    fn prompt_line(&self) -> String {
        let buf = self.term.backend().buffer();
        (0..WIDTH)
            .map(|x| buf[(x, HEIGHT - 1)].symbol())
            .collect::<String>()
            .trim_end()
            .to_owned()
    }

    fn field_text(&self) -> String {
        self.tui
            .app()
            .prompt_model()
            .expect("the form is open")
            .text()
    }

    /// Asserts the prompt line starts with `label` and shows `value`, all
    /// within one Braille line.
    fn shows(&self, label: &str, value: &str) {
        let line = self.prompt_line();
        assert!(
            line.starts_with(label),
            "{line:?} does not start with {label:?}"
        );
        assert!(line.contains(value), "{value:?} is not in {line:?}");
        let upto = &line[..line.find(value).unwrap_or(0) + value.len()];
        assert!(
            braille_cells(upto) <= BRAILLE_CELLS,
            "{upto:?} is wider than one Braille line"
        );
    }
}

#[test]
fn the_server_form_is_the_prompt_line_and_its_keys_move_and_change_fields() {
    let mut h = launch();
    h.tui.dispatch(Command::Action(ActionId::CatalogAdd));
    h.draw();
    h.shows("Name, 1 of 9", "");
    h.typed("Home shelf");
    h.shows("Name, 1 of 9", "Home shelf");
    h.key(KeyCode::Tab);
    h.shows("Catalog address, 2 of 9", "");
    h.typed("books.example/opds");
    h.key(KeyCode::Tab);
    h.shows("User name, 3 of 9", "");
    h.typed("ada");
    h.key(KeyCode::Tab);
    h.shows("Password, 4 of 9", "");
    h.typed("pw-line");
    h.shows("Password, 4 of 9", "*******");
    assert!(!h.prompt_line().contains("pw-line"), "{}", h.prompt_line());
    assert!(!h.tui.app().status_text().contains("pw-line"));
    h.key(KeyCode::Tab);
    h.shows("Remember the password", "on");
    h.key(KeyCode::Down);
    h.shows("Remember the password", "off");
    h.key(KeyCode::Tab);
    h.shows("Check quietly for new books", "off");
    // Shift+Tab goes back, and the values stay.
    h.press(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(h.field_text(), "off");
    h.press(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(h.field_text(), "pw-line");
    h.shows("Password, 4 of 9", "*******");
    h.press(KeyCode::BackTab, KeyModifiers::SHIFT);
    h.press(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert_eq!(h.field_text(), "books.example/opds");
    // Every field and the advanced part fit one Braille line.
    for _ in 0..7 {
        h.key(KeyCode::Tab);
    }
    h.shows("More settings", "off");
    h.key(KeyCode::Up);
    h.shows("More settings", "on");
    for _ in 0..12 {
        h.key(KeyCode::Tab);
        let line = h.prompt_line();
        let label_end = line.find(", ").unwrap_or(line.len());
        assert!(
            braille_cells(&line[..label_end]) <= BRAILLE_CELLS,
            "{line:?}"
        );
    }
    h.key(KeyCode::Esc);
    assert!(h.tui.app().prompt_model().is_none());
    assert!(h.tui.app().settings().catalogs.servers.is_empty());
    assert!(
        h.tui
            .app()
            .status_text()
            .contains("Canceled. No server was saved."),
        "{}",
        h.tui.app().status_text()
    );
}

#[test]
fn a_wrong_field_opens_the_form_again_on_it() {
    let mut h = launch();
    h.tui.dispatch(Command::Action(ActionId::CatalogAdd));
    h.draw();
    h.key(KeyCode::Tab);
    h.typed("https://https://a.org");
    h.key(KeyCode::Enter);
    h.shows("Name, 1 of 9", "");
    h.typed("Shelf");
    h.key(KeyCode::Enter);
    // The label leads the line; the long address typed follows it.
    h.shows("Catalog address, 2 of 9", "");
    assert_eq!(h.field_text(), "https://https://a.org");
    let status = h.tui.app().status_text();
    assert!(status.contains("Two schemes in the address"), "{status}");
    assert!(h.tui.app().settings().catalogs.servers.is_empty());
}
