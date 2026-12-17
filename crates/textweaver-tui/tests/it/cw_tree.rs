//! The Morse code tree in the terminal reader (beta 7, plan task 3.6): it
//! is the app core's list of six rows, drawn as every list is, and a path
//! keyed on the Morse key changes its first row on the screen. Keying runs
//! stepped, with no thread; the speech double has no audio device and the
//! sidetone is off, so nothing is played. The screen is ratatui's
//! `TestBackend`, never a real terminal.

use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{Event, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{CwKeyer, DocKey, Settings};
use textweaver_app::testing::{learning_tools_on, recording_service};
use textweaver_app::text::Document;
use textweaver_app::theme::ColorSupport;
use textweaver_app::{App, AppConfig, Command};
use textweaver_tui::Tui;
use textweaver_tui::cw_terminal::TermCan;

/// One unit at 20 words per minute, in milliseconds.
const U: u64 = 60;

const TITLE: &str = "Morse code tree";

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A straight key on the middle mouse button, the sidetone and the tree's
/// sound off, and the Morse learning tools on.
fn settings() -> Settings {
    let mut s = Settings::default();
    learning_tools_on(&mut s);
    s.speech.cw.keyer = CwKeyer::Straight;
    s.speech.cw.mouse_keying = true;
    // The keying speed's default is 12 since beta 7; this keys at 20.
    s.speech.cw.keying_wpm = textweaver_app::store::CwOrSame::Own(20);
    s.speech.cw.sidetone = false;
    s.speech.cw.tree_sound = false;
    s.speech.cw.midi_input = "off".into();
    s
}

/// A reader over a short log, keying stepped, told it runs in the
/// Windows console.
fn reader() -> Tui {
    let (speech, _log) = recording_service().unwrap();
    let said = Shared::new(LogAnnouncer::default());
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "test-recording".into(),
        announcer: Box::new(said),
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
    tui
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

/// What the reader draws, row by row.
fn screen(tui: &mut Tui) -> Vec<String> {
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
        .collect()
}

/// The tree open, as the reader opens it.
/// The action has no key of its own; it is run as the command palette
/// runs it.
fn opened(tui: &mut Tui) {
    tui.dispatch(Command::Action(ActionId::CwTree));
    let m = tui.app().list_model().expect("the tree is a list");
    assert_eq!(m.title, TITLE);
}

fn first_row(tui: &Tui) -> String {
    tui.app()
        .list_model()
        .and_then(|m| m.items.first().cloned())
        .unwrap_or_default()
}

/// A character used for drawing lines: the box-drawing block.
fn line_char(c: char) -> bool {
    ('\u{2500}'..='\u{257F}').contains(&c)
}

#[test]
fn a_keyed_path_reaches_the_screen() {
    let mut tui = reader();
    let t = Instant::now();
    press(&mut tui, ActionId::CwKeying, t);
    assert!(tui.app().cw_keying_active(), "keying is on");
    opened(&mut tui);
    let before = screen(&mut tui).join("\n");
    assert!(before.contains("Start. No code yet."), "{before}");
    // One dah on the middle button; a tick half a unit later hands the
    // path to the app, before the character ends.
    let mut at = t + ms(100);
    tui.handle_event_at(&mouse(MouseEventKind::Down(MouseButton::Middle)), false, at);
    at += ms(3 * U);
    tui.handle_event_at(&mouse(MouseEventKind::Up(MouseButton::Middle)), false, at);
    tui.tick_at(at + ms(U / 2));
    assert_eq!(first_row(&tui), "T. dah.");
    let after = screen(&mut tui).join("\n");
    assert!(after.contains("T. dah."), "{after}");
    // The rest ends the character, and the start is drawn again.
    at += ms(3000);
    for _ in 0..4 {
        tui.tick_at(at);
        at += ms(20);
    }
    assert_eq!(first_row(&tui), "Start. Last keyed: T.");
    let rested = screen(&mut tui).join("\n");
    assert!(rested.contains("Start. Last keyed: T."), "{rested}");
    press(&mut tui, ActionId::CwKeying, at);
}

#[test]
fn the_tree_is_a_list_of_six_lines() {
    let mut tui = reader();
    opened(&mut tui);
    let rows = tui.app().list_model().unwrap().items.clone();
    assert_eq!(rows.len(), 6);
    let lines = screen(&mut tui);
    let all = lines.join("\n");
    assert!(all.contains(TITLE), "the title is drawn:\n{all}");
    for row in &rows {
        let line = lines
            .iter()
            .find(|l| l.contains(row.as_str()))
            .unwrap_or_else(|| panic!("{row:?} is drawn:\n{all}"));
        // Only the border every list has: at most its two sides.
        let rest = line.replacen(row.as_str(), "", 1);
        let drawn = rest.chars().filter(|c| line_char(*c)).count();
        assert!(drawn <= 2, "{row:?} has lines drawn beside it: {line:?}");
        assert!(
            !row.chars().any(line_char),
            "{row:?} holds a character for drawing lines"
        );
    }
    // No line of the screen draws more than the border's two sides, apart
    // from the list's own top and bottom border: no tree drawn in lines.
    let rules = lines
        .iter()
        .filter(|l| l.chars().filter(|c| line_char(*c)).count() > 2)
        .count();
    assert!(rules <= 2, "{rules} ruled lines:\n{all}");
}
