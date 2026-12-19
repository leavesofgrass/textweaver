//! Keyed Morse text in the terminal reader: the reader says it shows the
//! app core's text (`App::set_cw_frontend_shows_text`), so a keyed word
//! lands where the keyboard would type it, and the screen the reader draws
//! holds it. Every event is made and handed to the reader's own handler
//! (`Tui::handle_event_at`) at a made time; the reader's own tick runs at
//! a made time too. Keying runs stepped, with no thread; the speech double
//! has no audio device and the sidetone is off, so nothing is played. The
//! screen is ratatui's `TestBackend`, never a real terminal.

use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{CwKeyer, DocKey, Settings};
use textweaver_app::testing::{morse_features_on, recording_service};
use textweaver_app::text::Document;
use textweaver_app::theme::ColorSupport;
use textweaver_app::{App, AppConfig, Mode, PromptPurpose};
use textweaver_tui::Tui;
use textweaver_tui::cw_terminal::TermCan;

type Said = Shared<LogAnnouncer>;

/// One unit at 20 words per minute, in milliseconds.
const U: u64 = 60;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A straight key on the middle mouse button, the sidetone off, Morse code
/// features on.
fn settings() -> Settings {
    let mut s = Settings::default();
    morse_features_on(&mut s);
    s.speech.cw.keyer = CwKeyer::Straight;
    s.speech.cw.mouse_keying = true;
    s.speech.cw.sidetone = false;
    s.speech.cw.midi_input = "off".into();
    s
}

/// A reader over a short log, in edit mode, keying on and stepped, told
/// it runs in the Windows console.
fn reader() -> (Tui, Said) {
    let (speech, _log) = recording_service().unwrap();
    let said = Shared::new(LogAnnouncer::default());
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "test-recording".into(),
        announcer: Box::new(said.clone()),
        settings: settings(),
        ..AppConfig::for_tests()
    });
    app.open_document(
        Document::from_plain_text("Log:\n"),
        DocKey::untitled(1),
        "T".into(),
    );
    app.cw_keying_stepped();
    let mut tui = Tui::with_color_support(app, ColorSupport::NoColor);
    tui.set_term_can(TermCan::CONSOLE);
    press(&mut tui, ActionId::ToggleEditMode, Instant::now());
    assert_eq!(tui.app().mode(), Mode::Edit);
    press(&mut tui, ActionId::CwKeying, Instant::now());
    assert!(tui.app().cw_keying_active(), "keying is on");
    assert!(tui.app().cw_mouse_live(), "the mouse keys");
    (tui, said)
}

/// The key of `action`, pressed, as the terminal sends it.
fn press(tui: &mut Tui, action: ActionId, at: Instant) {
    let k = tui.key_for(action);
    tui.handle_event_at(&Event::Key(k), false, at);
}

fn mouse(kind: MouseEventKind) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column: 4,
        row: 4,
        modifiers: KeyModifiers::NONE,
    })
}

/// Keys `codes` (dots and dashes, one letter each) on the middle button
/// from `at`, with exact spacing; then lets the reader's tick end the
/// letter and the word, and routes whatever waits. Returns a time after
/// it all.
fn key_word(tui: &mut Tui, codes: &[&str], mut at: Instant) -> Instant {
    for (n, code) in codes.iter().enumerate() {
        if n > 0 {
            at += ms(3 * U);
        }
        for (i, e) in code.chars().enumerate() {
            if i > 0 {
                at += ms(U);
            }
            let down = mouse(MouseEventKind::Down(MouseButton::Middle));
            tui.handle_event_at(&down, false, at);
            at += ms(if e == '-' { 3 * U } else { U });
            let up = mouse(MouseEventKind::Up(MouseButton::Middle));
            tui.handle_event_at(&up, false, at);
        }
    }
    // The letter and the word end on the keying clock; a place that takes
    // one character a tick (a list's filter) gets the rest on the ticks
    // after.
    at += ms(3000);
    for _ in 0..6 {
        tui.tick_at(at);
        at += ms(20);
    }
    at
}

/// C and Q.
const CQ: [&str; 2] = ["-.-.", "--.-"];

/// What the reader draws, row by row.
fn screen(tui: &mut Tui) -> String {
    let (w, h) = (80, 24);
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    terminal.draw(|f| tui.draw(f)).unwrap();
    let buf = terminal.backend().buffer().clone();
    (0..h)
        .map(|y| {
            (0..w)
                .map(|x| buf[(x, y)].symbol().to_owned())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn doc_text(tui: &Tui) -> String {
    tui.app()
        .edit_session()
        .unwrap()
        .editor()
        .unwrap()
        .text()
        .to_string()
}

fn prompt_text(tui: &Tui) -> String {
    tui.app()
        .prompt_model()
        .map(|p| p.text())
        .unwrap_or_default()
}

/// Nothing keyed was spoken as not typed: it was all sent.
fn none_spoken(said: &Said) {
    let log = said.lock().log.clone();
    assert!(
        !log.iter().any(|(t, _)| t.contains("not typed")),
        "keyed text was spoken, not typed: {log:?}"
    );
}

#[test]
fn a_keyed_word_lands_in_the_document_and_on_the_screen() {
    let (mut tui, said) = reader();
    key_word(&mut tui, &CQ, Instant::now());
    assert_eq!(doc_text(&tui), "cq Log:\n");
    let shown = screen(&mut tui);
    assert!(shown.contains("cq Log:"), "{shown}");
    none_spoken(&said);
}

#[test]
fn a_keyed_word_lands_in_a_prompt_and_on_the_screen() {
    let (mut tui, said) = reader();
    let t = Instant::now();
    press(&mut tui, ActionId::Find, t);
    assert_eq!(
        tui.app().prompt_model().map(|p| p.purpose),
        Some(PromptPurpose::Find)
    );
    key_word(&mut tui, &CQ, t + ms(100));
    assert_eq!(prompt_text(&tui).trim_end(), "cq");
    let line = tui.minibuffer().map(|m| m.text()).unwrap_or_default();
    assert_eq!(line.trim_end(), "cq", "the prompt line the reader draws");
    let shown = screen(&mut tui);
    assert!(shown.contains("cq"), "{shown}");
    // The document behind the prompt is untouched.
    assert_eq!(doc_text(&tui), "Log:\n");
    none_spoken(&said);
}

#[test]
fn a_keyed_word_lands_in_the_palettes_filter_and_on_the_screen() {
    let (mut tui, said) = reader();
    let t = Instant::now();
    press(&mut tui, ActionId::CommandPalette, t);
    let palette = tui.app().prompt_model().map(|p| p.purpose)
        == Some(PromptPurpose::CommandPalette)
        || tui.app().list_model().is_some();
    assert!(palette, "the palette is open");
    key_word(&mut tui, &CQ, t + ms(100));
    let filter = tui
        .app()
        .list_filter()
        .map(str::to_owned)
        .unwrap_or_else(|| prompt_text(&tui));
    assert_eq!(filter.trim_end(), "cq", "the palette's filter");
    let shown = screen(&mut tui);
    assert!(shown.contains("cq"), "{shown}");
    assert_eq!(doc_text(&tui), "Log:\n");
    none_spoken(&said);
    // Escape, from the keyboard, closes it as always.
    let esc = Event::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    tui.handle_event_at(&esc, false, t + ms(10_000));
    assert!(tui.app().prompt_model().is_none());
}
