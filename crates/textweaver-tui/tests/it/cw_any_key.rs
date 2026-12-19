//! "Press any key" in the Morse key setup, through the terminal's own key
//! path: a terminal without the kitty protocol reports a held key's
//! repeats as presses and never its release, so holding Enter must not
//! choose Enter. A second press counts only after a pause.

use std::time::{Duration, Instant};

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{DocKey, Settings};
use textweaver_app::testing::{morse_features_on, recording_service};
use textweaver_app::text::Document;
use textweaver_app::theme::ColorSupport;
use textweaver_app::{App, AppConfig, Command};
use textweaver_tui::Tui;
use textweaver_tui::cw_terminal::TermCan;

/// A reader with Morse code features on, keying stepped.
fn reader() -> Tui {
    let (speech, _log) = recording_service().unwrap();
    let mut settings = Settings::default();
    morse_features_on(&mut settings);
    let mut app = App::new(AppConfig {
        speech,
        backend_name: "test-recording".into(),
        settings,
        ..AppConfig::for_tests()
    });
    app.open_document(
        Document::from_plain_text("Log:\n"),
        DocKey::untitled(1),
        "T".into(),
    );
    app.cw_keying_stepped();
    let mut tui = Tui::with_color_support(app, ColorSupport::TrueColor);
    tui.set_term_can(TermCan::CONSOLE);
    tui
}

fn rows(tui: &Tui) -> Vec<String> {
    tui.app()
        .list_model()
        .map(|l| l.items.clone())
        .unwrap_or_default()
}

fn enter_press() -> Event {
    Event::Key(KeyEvent::new_with_kind(
        KeyCode::Enter,
        KeyModifiers::NONE,
        KeyEventKind::Press,
    ))
}

#[test]
fn holding_enter_in_a_terminal_never_chooses_it() {
    let mut tui = reader();
    tui.dispatch(Command::Action(ActionId::CwSetupKey));
    let _ = tui.tick();
    let row = rows(&tui)
        .iter()
        .position(|r| r == "Enter: press any key for the dit")
        .unwrap_or_else(|| panic!("{:?}", rows(&tui)));
    tui.dispatch(Command::Choose(row));
    let _ = tui.tick();
    assert!(
        rows(&tui)
            .iter()
            .any(|r| r == "Listening for a key. Escape stops"),
        "{:?}",
        rows(&tui)
    );
    // Enter held for a second: a press, then repeats every 30 ms, each a
    // press, with no release between.
    let mut at = Instant::now();
    for _ in 0..34 {
        tui.handle_event_at(&enter_press(), false, at);
        at += Duration::from_millis(30);
    }
    let _ = tui.tick_at(at);
    assert!(
        !rows(&tui).iter().any(|r| r == "Dit: Enter"),
        "a held Enter was chosen: {:?}",
        rows(&tui)
    );
    assert!(
        rows(&tui)
            .iter()
            .any(|r| r == "Listening for a key. Escape stops"),
        "{:?}",
        rows(&tui)
    );
    // Let go, a pause, and a second press: now it is chosen.
    at += Duration::from_millis(700);
    tui.handle_event_at(&enter_press(), false, at);
    let _ = tui.tick_at(at);
    assert!(
        rows(&tui).iter().any(|r| r == "Dit: Enter"),
        "{:?}",
        rows(&tui)
    );
}
