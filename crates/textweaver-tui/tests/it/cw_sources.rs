//! Morse keying in the terminal reader (the sources spec's Part F): keys
//! where the terminal's key releases are proven real, mouse buttons while
//! mouse keying is on, focus reports, and the terminal put back. Every
//! test scripts its events through `Tui::handle_event_at`, with the times
//! and the "waiting" flag given by hand. Keying runs stepped, with no
//! thread; the speech double has no audio device, so nothing is played.
//! No real terminal is touched: the terminal's steps go to a recorder.

use std::io;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, ModifierKeyCode, MouseButton, MouseEvent,
    MouseEventKind,
};
use textweaver_app::a11y::{LogAnnouncer, Priority, Shared};
use textweaver_app::cw_source::{Input, KeyName, Releases};
use textweaver_app::keymap::ActionId;
use textweaver_app::lexicon::args;
use textweaver_app::lexicon::i18n::Catalog;
use textweaver_app::store::{CwKeys, DocKey, Settings};
use textweaver_app::testing::{morse_features_on, recording_service};
use textweaver_app::text::Document;
use textweaver_app::theme::ColorSupport;
use textweaver_app::{App, AppConfig, Command, Mode};
use textweaver_tui::Tui;
use textweaver_tui::cw_terminal::{
    TermCan, TermState, TermStep, key_name, put_back, sequence, steps,
};

type Said = Shared<LogAnnouncer>;

/// A terminal whose key releases can arrive and are not yet proven (the
/// Windows console, as both terminals tried).
const CONSOLE: TermCan = TermCan {
    release_events: true,
    needs_key_flags: false,
};

/// A terminal with the keyboard protocol: releases only with the flags.
const PROTOCOL: TermCan = TermCan {
    release_events: true,
    needs_key_flags: true,
};

/// A terminal that can send no release events at all.
const NO_RELEASES: TermCan = TermCan {
    release_events: false,
    needs_key_flags: false,
};

/// A reader over a one-line document, keying stepped, told `can`, with
/// Morse code features on.
fn rig(mut settings: Settings, can: TermCan) -> (Tui, Said) {
    morse_features_on(&mut settings);
    let (speech, _log) = recording_service().unwrap();
    let said = Shared::new(LogAnnouncer::default());
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "test-recording".into(),
        announcer: Box::new(said.clone()),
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
    tui.set_term_can(can);
    (tui, said)
}

/// [`rig`] in edit mode with keying on.
fn editing(settings: Settings, can: TermCan) -> (Tui, Said) {
    let (mut tui, said) = rig(settings, can);
    tui.dispatch(Command::Action(ActionId::ToggleEditMode));
    assert_eq!(tui.app().mode(), Mode::Edit);
    keying(&mut tui);
    (tui, said)
}

fn keying(tui: &mut Tui) {
    tui.dispatch(Command::Action(ActionId::CwKeying));
}

fn with_mouse(mut s: Settings) -> Settings {
    s.speech.cw.mouse_keying = true;
    s
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn key(code: KeyCode, kind: KeyEventKind) -> Event {
    Event::Key(KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind))
}

fn down(c: char) -> Event {
    key(KeyCode::Char(c), KeyEventKind::Press)
}

fn up(c: char) -> Event {
    key(KeyCode::Char(c), KeyEventKind::Release)
}

fn mouse(kind: MouseEventKind) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column: 3,
        row: 3,
        modifiers: KeyModifiers::NONE,
    })
}

/// A press that came with its own release, as the terminal panel of the
/// Claude desktop app sent every key (0 ms apart, the release waiting).
fn pair(tui: &mut Tui, c: char, at: Instant) {
    tui.handle_event_at(&down(c), true, at);
    tui.handle_event_at(&up(c), false, at);
}

fn closed(tui: &Tui) -> Vec<Input> {
    [Input::Dit, Input::Dah, Input::Straight]
        .into_iter()
        .filter(|i| tui.app().cw_contact_closed(*i))
        .collect()
}

fn edited_text(tui: &Tui) -> String {
    tui.app()
        .edit_session()
        .unwrap()
        .editor()
        .unwrap()
        .text()
        .to_string()
}

fn log_of(s: &Said) -> Vec<(String, Priority)> {
    s.lock().log.clone()
}

fn texts(s: &Said) -> Vec<String> {
    log_of(s).into_iter().map(|(t, _)| t).collect()
}

fn en(id: &str) -> String {
    Catalog::english().tr(id)
}

/// How many messages said so far hold `id`'s words.
fn count(s: &Said, id: &str) -> usize {
    let words = en(id);
    texts(s).iter().filter(|t| t.contains(&words)).count()
}

/// The steps the reader asked of the terminal.
fn sync(tui: &mut Tui) -> Vec<TermStep> {
    let mut done = Vec::new();
    tui.sync_terminal(&mut |s| {
        done.push(s);
        Ok(())
    });
    done
}

#[test]
fn press_and_release_key_from_the_prompt_line() {
    let (mut tui, _said) = rig(Settings::default(), CONSOLE);
    keying(&mut tui);
    tui.dispatch(Command::Action(ActionId::Find));
    assert!(tui.minibuffer().is_some());
    let t = Instant::now();
    tui.handle_event_at(&down('['), false, t);
    assert_eq!(closed(&tui), [Input::Dit]);
    tui.handle_event_at(&up('['), false, t + ms(120));
    assert!(closed(&tui).is_empty());
    assert_eq!(tui.minibuffer().map(|m| m.text()).as_deref(), Some(""));
    // A real release: the terminal is proven for the run.
    assert_eq!(tui.key_releases(), Releases::Real);
    // Ordinary keys still type in the prompt.
    tui.handle_event_at(&down('a'), false, t + ms(300));
    assert_eq!(tui.minibuffer().map(|m| m.text()).as_deref(), Some("a"));
}

#[test]
fn the_keying_command_runs_from_the_prompt_line() {
    let (mut tui, _said) = rig(Settings::default(), CONSOLE);
    keying(&mut tui);
    tui.dispatch(Command::Action(ActionId::Find));
    let chord = tui
        .app()
        .keymap()
        .chords_for(ActionId::CwKeying)
        .into_iter()
        .next()
        .unwrap();
    let ev = Event::Key(textweaver_tui::key_event(&chord));
    tui.handle_event_at(&ev, false, Instant::now());
    assert!(!tui.app().cw_keying_active());
}

#[test]
fn without_release_events_a_chosen_key_types_as_always() {
    let (mut tui, said) = editing(Settings::default(), NO_RELEASES);
    assert!(!tui.app().cw_keys_live());
    assert_eq!(count(&said, "cw-keys-terminal-none"), 1);
    let t = Instant::now();
    tui.handle_event_at(&down('['), false, t);
    tui.handle_event_at(&up('['), false, t + ms(100));
    assert!(closed(&tui).is_empty());
    assert!(edited_text(&tui).contains('['), "{:?}", edited_text(&tui));
}

#[test]
fn paired_releases_key_nothing_and_type_nothing() {
    let (mut tui, said) = editing(Settings::default(), CONSOLE);
    let before = edited_text(&tui);
    let t = Instant::now();
    // The events of the Claude desktop app's terminal panel: each press
    // with its release, 0 ms apart.
    tui.handle_event_at(&down('['), true, t);
    assert!(
        closed(&tui).is_empty(),
        "a held-back press keys nothing yet"
    );
    tui.handle_event_at(&up('['), false, t);
    assert!(closed(&tui).is_empty());
    pair(&mut tui, ']', t + ms(200));
    assert!(closed(&tui).is_empty());
    assert_eq!(edited_text(&tui), before, "nothing typed");
    // Two pairs: no verdict yet.
    assert_eq!(tui.key_releases(), Releases::Unproven);
    assert_eq!(count(&said, "cw-keys-terminal-none"), 0);
}

#[test]
fn a_press_followed_by_another_event_keys_at_its_own_time() {
    let (mut tui, _said) = editing(Settings::default(), CONSOLE);
    let t = Instant::now();
    // A press held back while the loop then finds no event: it keys.
    tui.handle_event_at(&down('['), true, t);
    assert!(closed(&tui).is_empty());
    tui.flush_held(t + ms(1));
    assert_eq!(closed(&tui), [Input::Dit]);
    // A press held back, then another key's event: the press was real.
    tui.handle_event_at(&down(']'), true, t + ms(5));
    assert_eq!(closed(&tui), [Input::Dit]);
    tui.handle_event_at(&up('['), false, t + ms(120));
    assert_eq!(closed(&tui), [Input::Dah]);
    // That release was already waiting when the press before it was
    // read: its read time is not when it came, so it proves nothing.
    assert_eq!(tui.key_releases(), Releases::Unproven);
    // The right bracket's release came by itself, 125 ms after its press.
    tui.handle_event_at(&up(']'), false, t + ms(130));
    assert!(closed(&tui).is_empty());
    assert_eq!(tui.key_releases(), Releases::Real);
}

#[test]
fn three_pairs_refuse_keyboard_keying_in_words() {
    let (mut tui, said) = editing(Settings::default(), CONSOLE);
    let t = Instant::now();
    for i in 0..3 {
        pair(&mut tui, '[', t + ms(300 * i));
    }
    assert_eq!(tui.key_releases(), Releases::NotReal);
    assert!(!tui.app().cw_keys_live());
    let none = en("cw-keys-terminal-none");
    let log = log_of(&said);
    let said_none = log.iter().find(|(m, _)| m.contains(&none));
    assert_eq!(
        said_none.map(|(_, p)| *p),
        Some(Priority::Assertive),
        "{log:?}"
    );
    // Meaning first: within 40 characters it says keys cannot key.
    assert!(
        none.chars()
            .take(40)
            .collect::<String>()
            .contains("cannot key")
    );
    assert_eq!(count(&said, "cw-keys-terminal-none"), 1);
    // Keying off and on again: not said a second time in the run.
    keying(&mut tui);
    keying(&mut tui);
    assert!(tui.app().cw_keying_active());
    assert_eq!(count(&said, "cw-keys-terminal-none"), 1);
}

#[test]
fn a_held_key_types_nothing_until_a_quiet_second() {
    let (mut tui, _said) = editing(Settings::default(), CONSOLE);
    let before = edited_text(&tui);
    let mut t = Instant::now();
    for _ in 0..3 {
        pair(&mut tui, '[', t);
        t += ms(30);
    }
    assert_eq!(tui.key_releases(), Releases::NotReal);
    // The key is still held: the keyboard's repeat, a pair every 30 ms.
    for _ in 0..20 {
        pair(&mut tui, '[', t);
        t += ms(30);
    }
    assert_eq!(edited_text(&tui), before, "the repeats typed");
    assert!(closed(&tui).is_empty());
    // Quiet for more than a second: the bracket types as always.
    t += ms(1100);
    pair(&mut tui, '[', t);
    assert_eq!(
        edited_text(&tui).matches('[').count(),
        1,
        "{:?}",
        edited_text(&tui)
    );
}

#[test]
fn real_releases_key_and_prove_the_terminal() {
    let (mut tui, said) = editing(Settings::default(), CONSOLE);
    let before = edited_text(&tui);
    let t = Instant::now();
    // A squeeze of the two bracket keys, as Windows Terminal sent it.
    tui.handle_event_at(&down(']'), false, t);
    tui.handle_event_at(&down('['), false, t + ms(16));
    assert_eq!(closed(&tui), [Input::Dit, Input::Dah]);
    tui.handle_event_at(&up('['), false, t + ms(120));
    assert_eq!(closed(&tui), [Input::Dah]);
    tui.handle_event_at(&up(']'), false, t + ms(180));
    assert!(closed(&tui).is_empty());
    assert_eq!(tui.key_releases(), Releases::Real);
    assert_eq!(edited_text(&tui), before, "nothing typed");
    // Nothing is said at the proof: the tone is the proof.
    assert_eq!(count(&said, "cw-keys-terminal-all"), 0);
    // From now on a press keys at once, whatever waits behind it.
    tui.handle_event_at(&down('['), true, t + ms(400));
    assert_eq!(closed(&tui), [Input::Dit]);
    tui.handle_event_at(&up('['), false, t + ms(401));
    assert!(closed(&tui).is_empty());
    assert_eq!(tui.key_releases(), Releases::Real);
}

#[test]
fn a_terminal_that_claims_releases_is_still_judged() {
    for can in [CONSOLE, PROTOCOL] {
        let (mut tui, said) = editing(Settings::default(), can);
        assert_eq!(tui.key_releases(), Releases::Unproven);
        let t = Instant::now();
        // A release 5 ms after its press, read apart, is still a pair.
        for i in 0..3 {
            let at = t + ms(300 * i);
            tui.handle_event_at(&down('['), false, at);
            tui.handle_event_at(&up('['), false, at + ms(5));
        }
        assert_eq!(tui.key_releases(), Releases::NotReal, "{can:?}");
        assert_eq!(count(&said, "cw-keys-terminal-none"), 1, "{can:?}");
    }
}

#[test]
fn mouse_and_midi_key_on_after_keys_are_refused() {
    let (mut tui, _said) = editing(with_mouse(Settings::default()), CONSOLE);
    let t = Instant::now();
    for i in 0..3 {
        pair(&mut tui, '[', t + ms(300 * i));
    }
    assert_eq!(tui.key_releases(), Releases::NotReal);
    assert!(tui.app().cw_mouse_live());
    tui.handle_event_at(
        &mouse(MouseEventKind::Down(MouseButton::Left)),
        false,
        t + ms(2000),
    );
    assert_eq!(closed(&tui), [Input::Dit]);
    tui.handle_event_at(
        &mouse(MouseEventKind::Up(MouseButton::Left)),
        false,
        t + ms(2100),
    );
    assert!(closed(&tui).is_empty());
    let now = tui.app().cw_keying_now();
    assert_eq!(now, Catalog::english().tr("cw-mouse-now"), "{now:?}");
}

#[test]
fn steps_turn_on_only_what_is_wanted() {
    // Keying off: nothing.
    let (mut tui, _said) = rig(with_mouse(Settings::default()), PROTOCOL);
    assert!(sync(&mut tui).is_empty());
    // Keys and the mouse key: focus reports, mouse capture, key flags.
    keying(&mut tui);
    assert_eq!(
        sync(&mut tui),
        [TermStep::FocusOn, TermStep::MouseOn, TermStep::PushKeyFlags]
    );
    assert!(sync(&mut tui).is_empty(), "each step once");
    // Keying off: each undone.
    keying(&mut tui);
    assert_eq!(
        sync(&mut tui),
        [
            TermStep::PopKeyFlags,
            TermStep::MouseOff,
            TermStep::FocusOff
        ]
    );
    // The console needs no key flags.
    let (mut tui, _said) = rig(Settings::default(), CONSOLE);
    keying(&mut tui);
    assert_eq!(sync(&mut tui), [TermStep::FocusOn]);
    // No release events and no mouse: nothing at all.
    let (mut tui, _said) = rig(Settings::default(), NO_RELEASES);
    keying(&mut tui);
    assert!(sync(&mut tui).is_empty());
    // No keys chosen: no key flags.
    let mut s = with_mouse(Settings::default());
    s.speech.cw.keys_preset = CwKeys::Off;
    let (mut tui, _said) = rig(s, PROTOCOL);
    keying(&mut tui);
    assert_eq!(sync(&mut tui), [TermStep::FocusOn, TermStep::MouseOn]);
}

#[test]
fn steps_undo_exactly_what_is_on() {
    for bits in 0u8..8 {
        let on = TermState {
            key_flags: bits & 1 != 0,
            mouse: bits & 2 != 0,
            focus: bits & 4 != 0,
        };
        let undo = steps(on, TermState::default());
        let mut expect = Vec::new();
        if on.key_flags {
            expect.push(TermStep::PopKeyFlags);
        }
        if on.mouse {
            expect.push(TermStep::MouseOff);
        }
        if on.focus {
            expect.push(TermStep::FocusOff);
        }
        assert_eq!(undo, expect, "{on:?}");
        // The way out and the panic hook undo the same, and only that.
        let mut done = Vec::new();
        let left = put_back(on, &mut |s| {
            done.push(s);
            Ok(())
        });
        assert_eq!(left, TermState::default());
        assert_eq!(done, expect, "{on:?}");
    }
    // A step that turns something off is written as its sequence.
    let mut out = Vec::new();
    textweaver_tui::cw_terminal::apply(&mut out, TermStep::MouseOff).unwrap();
    assert_eq!(out, sequence(TermStep::MouseOff).into_bytes());
}

#[test]
fn the_reader_puts_back_what_it_turned_on_when_keying_ends() {
    // The reader's own record of what is on follows each step, so the
    // way out undoes exactly that.
    let (mut tui, _said) = rig(with_mouse(Settings::default()), PROTOCOL);
    keying(&mut tui);
    sync(&mut tui);
    let on = tui.terminal_state();
    assert_eq!(
        on,
        TermState {
            key_flags: true,
            mouse: true,
            focus: true
        }
    );
    let mut done = Vec::new();
    put_back(on, &mut |s| {
        done.push(s);
        Ok(())
    });
    assert_eq!(
        done,
        [
            TermStep::PopKeyFlags,
            TermStep::MouseOff,
            TermStep::FocusOff
        ]
    );
}

#[test]
fn mouse_capture_follows_both_switches() {
    let (mut tui, said) = rig(with_mouse(Settings::default()), CONSOLE);
    // The switch on, keying off: not captured.
    assert!(!sync(&mut tui).contains(&TermStep::MouseOn));
    keying(&mut tui);
    assert!(sync(&mut tui).contains(&TermStep::MouseOn));
    // The mouse command turns the switch off while keying is on.
    tui.dispatch(Command::Action(ActionId::CwMouseKeying));
    assert!(!tui.app().settings().speech.cw.mouse_keying);
    assert_eq!(sync(&mut tui), [TermStep::MouseOff]);
    assert!(count(&said, "cw-mouse-off") >= 1);
    // On again, then keying off: released.
    tui.dispatch(Command::Action(ActionId::CwMouseKeying));
    assert_eq!(sync(&mut tui), [TermStep::MouseOn]);
    keying(&mut tui);
    let off = sync(&mut tui);
    assert!(off.contains(&TermStep::MouseOff), "{off:?}");
    assert!(tui.terminal_state() == TermState::default());
}

#[test]
fn focus_lost_opens_everything() {
    let (mut tui, _said) = editing(with_mouse(Settings::default()), CONSOLE);
    let t = Instant::now();
    tui.handle_event_at(&down(']'), false, t);
    tui.handle_event_at(
        &mouse(MouseEventKind::Down(MouseButton::Left)),
        false,
        t + ms(10),
    );
    assert_eq!(closed(&tui), [Input::Dit, Input::Dah]);
    tui.handle_event_at(&Event::FocusLost, false, t + ms(50));
    assert!(closed(&tui).is_empty());
    // The release that went to the other window never comes; the next
    // press keys afresh.
    tui.handle_event_at(&down(']'), false, t + ms(2000));
    assert_eq!(closed(&tui), [Input::Dah]);
}

#[test]
fn an_up_for_another_button_opens_all_mouse_contacts() {
    let (mut tui, _said) = editing(with_mouse(Settings::default()), CONSOLE);
    let t = Instant::now();
    tui.handle_event_at(&mouse(MouseEventKind::Down(MouseButton::Left)), false, t);
    tui.handle_event_at(
        &mouse(MouseEventKind::Down(MouseButton::Right)),
        false,
        t + ms(20),
    );
    assert_eq!(closed(&tui), [Input::Dit, Input::Dah]);
    tui.handle_event_at(
        &mouse(MouseEventKind::Up(MouseButton::Middle)),
        false,
        t + ms(90),
    );
    assert!(closed(&tui).is_empty());
    // Movement and the wheel do nothing.
    tui.handle_event_at(&mouse(MouseEventKind::ScrollDown), false, t + ms(100));
    tui.handle_event_at(&mouse(MouseEventKind::Moved), false, t + ms(110));
    assert!(closed(&tui).is_empty());
}

#[test]
fn the_keyboard_line_follows_the_verdict() {
    // No verdict yet: said every time.
    let (mut tui, said) = rig(Settings::default(), CONSOLE);
    keying(&mut tui);
    keying(&mut tui);
    keying(&mut tui);
    assert_eq!(count(&said, "cw-keys-terminal-unproven"), 2);
    // Proven real: said once in a run.
    let t = Instant::now();
    tui.handle_event_at(&down('['), false, t);
    tui.handle_event_at(&up('['), false, t + ms(100));
    assert_eq!(tui.key_releases(), Releases::Real);
    keying(&mut tui);
    keying(&mut tui);
    keying(&mut tui);
    assert_eq!(count(&said, "cw-keys-terminal-all"), 1);
    // No release events: the "none" line.
    let (mut tui, said) = rig(Settings::default(), NO_RELEASES);
    keying(&mut tui);
    assert_eq!(count(&said, "cw-keys-terminal-none"), 1);
    assert_eq!(count(&said, "cw-keys-terminal-unproven"), 0);
}

#[test]
fn the_none_line_is_said_once_in_a_run() {
    let (mut tui, said) = rig(Settings::default(), NO_RELEASES);
    for _ in 0..5 {
        keying(&mut tui);
    }
    assert_eq!(count(&said, "cw-keys-terminal-none"), 1);
    // The row "Keying now" goes on saying that no keyboard key keys.
    assert_eq!(tui.app().cw_keying_now(), en("cw-source-now-none"));
}

#[test]
fn control_keys_alone_are_said_and_key_nothing() {
    let mut s = Settings::default();
    s.speech.cw.keys_preset = CwKeys::Control;
    let (mut tui, said) = rig(s, CONSOLE);
    keying(&mut tui);
    keying(&mut tui);
    keying(&mut tui);
    assert_eq!(count(&said, "cw-keys-terminal-control"), 2);
    let control = log_of(&said)
        .into_iter()
        .find(|(m, _)| m.contains(&en("cw-keys-terminal-control")));
    assert_eq!(control.map(|(_, p)| p), Some(Priority::Assertive));
    assert!(!tui.app().cw_keys_live());
    // The default keys: not said, and the brackets key.
    let (mut tui, said) = rig(Settings::default(), CONSOLE);
    keying(&mut tui);
    assert_eq!(count(&said, "cw-keys-terminal-control"), 0);
    let t = Instant::now();
    tui.handle_event_at(&down('['), false, t);
    assert_eq!(closed(&tui), [Input::Dit]);
    // A Control key is not a Morse key here.
    let ctrl = KeyCode::Modifier(ModifierKeyCode::RightControl);
    let (mut tui2, _said) = rig(Settings::default(), CONSOLE);
    keying(&mut tui2);
    assert!(!tui2.app().cw_key_chosen(KeyName::CONTROL_RIGHT));
    tui2.handle_event_at(&key(ctrl, KeyEventKind::Press), false, t);
    assert!(closed(&tui2).is_empty(), "the proof itself keys nothing");
    tui2.handle_event_at(&key(ctrl, KeyEventKind::Release), false, t + ms(80));
    // It arrived: proof from the events. The Control keys key from the
    // next press.
    assert!(tui2.app().cw_key_chosen(KeyName::CONTROL_RIGHT));
    tui2.handle_event_at(&key(ctrl, KeyEventKind::Press), false, t + ms(300));
    assert_eq!(closed(&tui2), [Input::Dah]);
}

#[test]
fn crossterm_keys_have_key_names() {
    let name = |c| key_name(c).map(|k: KeyName| k.as_str());
    assert_eq!(name(KeyCode::Char('[')), Some("BracketLeft"));
    assert_eq!(name(KeyCode::Char(']')), Some("BracketRight"));
    assert_eq!(name(KeyCode::Char('z')), Some("KeyZ"));
    assert_eq!(name(KeyCode::Char('7')), Some("Digit7"));
    assert_eq!(name(KeyCode::Char(' ')), Some("Space"));
    assert_eq!(name(KeyCode::Char(',')), Some("Comma"));
    assert_eq!(name(KeyCode::Char('\\')), Some("Backslash"));
    assert_eq!(name(KeyCode::Enter), Some("Enter"));
    assert_eq!(name(KeyCode::Tab), Some("Tab"));
    assert_eq!(name(KeyCode::Backspace), Some("Backspace"));
    assert_eq!(name(KeyCode::Delete), Some("Delete"));
    assert_eq!(name(KeyCode::Left), Some("ArrowLeft"));
    assert_eq!(name(KeyCode::PageDown), Some("PageDown"));
    assert_eq!(name(KeyCode::F(1)), Some("F1"));
    assert_eq!(name(KeyCode::F(24)), Some("F24"));
    assert_eq!(
        name(KeyCode::Modifier(ModifierKeyCode::LeftControl)),
        Some("ControlLeft")
    );
    // Refused or unknown: not a key name.
    assert_eq!(name(KeyCode::Esc), None);
    assert_eq!(name(KeyCode::Insert), None);
    assert_eq!(name(KeyCode::CapsLock), None);
    assert_eq!(name(KeyCode::Modifier(ModifierKeyCode::LeftShift)), None);
    assert_eq!(name(KeyCode::Char('é')), None);
    // Every name in the list that a terminal can name parses back.
    for k in KeyName::all() {
        assert!(KeyName::parse(k.as_str()).is_ok());
    }
}

#[test]
fn shifted_characters_are_the_same_key() {
    let same = [
        ('{', '['),
        ('}', ']'),
        ('A', 'a'),
        ('Z', 'z'),
        (':', ';'),
        ('!', '1'),
        (')', '0'),
        ('"', '\''),
        ('<', ','),
        ('>', '.'),
        ('?', '/'),
        ('~', '`'),
        ('_', '-'),
        ('+', '='),
        ('|', '\\'),
    ];
    for (shifted, plain) in same {
        assert_eq!(
            key_name(KeyCode::Char(shifted)),
            key_name(KeyCode::Char(plain)),
            "{shifted}"
        );
        assert!(key_name(KeyCode::Char(plain)).is_some(), "{plain}");
    }
    // And a brace keys as the bracket, Shift held.
    let (mut tui, _said) = editing(Settings::default(), CONSOLE);
    let t = Instant::now();
    let brace = Event::Key(KeyEvent::new_with_kind(
        KeyCode::Char('{'),
        KeyModifiers::SHIFT,
        KeyEventKind::Press,
    ));
    tui.handle_event_at(&brace, false, t);
    assert_eq!(closed(&tui), [Input::Dit]);
}

#[test]
fn a_failed_mouse_capture_is_said_and_the_setting_stays() {
    let (mut tui, said) = rig(with_mouse(Settings::default()), CONSOLE);
    keying(&mut tui);
    let mut tried = Vec::new();
    tui.sync_terminal(&mut |s| {
        tried.push(s);
        if s == TermStep::MouseOn {
            Err(io::Error::other("The handle is invalid."))
        } else {
            Ok(())
        }
    });
    assert!(tried.contains(&TermStep::MouseOn));
    let failed = Catalog::english().fmt(
        "cw-mouse-terminal-failed",
        &args!["error" => "The handle is invalid."],
    );
    let log = log_of(&said);
    assert!(
        log.iter()
            .any(|(m, p)| m.contains(&failed) && *p == Priority::Assertive),
        "{log:?}"
    );
    assert!(
        tui.app().settings().speech.cw.mouse_keying,
        "the setting stays"
    );
    assert!(!tui.app().cw_mouse_live(), "the mouse does not key");
    assert!(!tui.terminal_state().mouse);
    // Not tried again in a loop.
    assert!(!sync(&mut tui).contains(&TermStep::MouseOn));
    // The keys go on keying.
    assert!(tui.app().cw_keys_live());
}

#[test]
fn a_failed_focus_request_is_not_said_and_keying_goes_on() {
    let (mut tui, said) = rig(Settings::default(), CONSOLE);
    keying(&mut tui);
    let before = texts(&said).len();
    tui.sync_terminal(&mut |s| {
        if s == TermStep::FocusOn {
            Err(io::Error::other("no focus reports"))
        } else {
            Ok(())
        }
    });
    assert_eq!(texts(&said).len(), before, "nothing said");
    assert!(tui.app().cw_keys_live());
    assert!(!tui.terminal_state().focus);
    assert!(sync(&mut tui).is_empty(), "not tried again");
    let t = Instant::now();
    tui.handle_event_at(&down('['), false, t);
    assert_eq!(closed(&tui), [Input::Dit]);
}

#[test]
fn failed_key_flags_say_keys_cannot_key() {
    let (mut tui, said) = rig(Settings::default(), PROTOCOL);
    keying(&mut tui);
    tui.sync_terminal(&mut |s| {
        if s == TermStep::PushKeyFlags {
            Err(io::Error::other("unsupported"))
        } else {
            Ok(())
        }
    });
    assert_eq!(tui.key_releases(), Releases::NotReal);
    assert!(!tui.app().cw_keys_live());
    assert!(
        log_of(&said)
            .iter()
            .any(|(m, p)| m.contains(&en("cw-keys-terminal-none")) && *p == Priority::Assertive)
    );
    // Focus reports were asked only for the keys, and go with them.
    assert_eq!(sync(&mut tui), [TermStep::FocusOff]);
    // Keying off and on again: not said a second time in the run.
    keying(&mut tui);
    keying(&mut tui);
    sync(&mut tui);
    assert_eq!(count(&said, "cw-keys-terminal-none"), 1);
}

/// A Control key pressed and let go: proof that Control key events
/// arrive, so the Control keys key from the next press.
fn prove_control(tui: &mut Tui, t: Instant) {
    let ctrl = KeyCode::Modifier(ModifierKeyCode::LeftControl);
    tui.handle_event_at(&key(ctrl, KeyEventKind::Press), false, t);
    tui.handle_event_at(&key(ctrl, KeyEventKind::Release), false, t + ms(80));
    assert!(tui.app().cw_key_chosen(KeyName::CONTROL_LEFT));
}

/// Left Control down as a contact.
fn control_keys(tui: &mut Tui, t: Instant) {
    let ctrl = KeyCode::Modifier(ModifierKeyCode::LeftControl);
    tui.handle_event_at(&key(ctrl, KeyEventKind::Press), false, t);
    assert!(!closed(tui).is_empty(), "Left Control keys");
}

/// What `action`'s chord does: what it made the reader say, the text,
/// whether the reader quits or asks to; with `keyed`, keying on, the
/// Control keys proven, and Left Control down as a contact when the
/// chord comes.
fn chord_outcome(action: ActionId, edit: bool, keyed: bool) -> (Vec<String>, String, bool, bool) {
    let (mut tui, said) = rig(Settings::default(), PROTOCOL);
    if edit {
        tui.dispatch(Command::Action(ActionId::ToggleEditMode));
    }
    let t = Instant::now();
    if keyed {
        keying(&mut tui);
        prove_control(&mut tui, t);
        control_keys(&mut tui, t + ms(300));
    }
    let chord = Event::Key(tui.key_for(action));
    let before = texts(&said).len();
    tui.handle_event_at(&chord, false, t + ms(400));
    if keyed {
        // The chord opened the contact at once.
        assert!(closed(&tui).is_empty(), "{action:?}");
    }
    let text = if edit {
        edited_text(&tui)
    } else {
        String::new()
    };
    let new = texts(&said)[before..].to_vec();
    (
        new,
        text,
        tui.should_quit(),
        tui.app().confirmation_pending(),
    )
}

#[test]
fn control_chords_run_their_commands_while_a_control_key_keys() {
    // The quit command: asked or done, exactly as with keying off.
    let off = chord_outcome(ActionId::Quit, false, false);
    let on = chord_outcome(ActionId::Quit, false, true);
    assert!(off.2 || off.3, "{off:?}");
    assert_eq!((on.2, on.3), (off.2, off.3));
    // Copy, in edit mode: the same words as with keying off, and nothing
    // typed.
    let off = chord_outcome(ActionId::Copy, true, false);
    let on = chord_outcome(ActionId::Copy, true, true);
    assert_eq!(on.0, off.0);
    assert_eq!(on.1, off.1, "nothing typed");
}

#[test]
fn the_keying_command_runs_while_a_control_key_keys() {
    let (mut tui, _said) = rig(Settings::default(), PROTOCOL);
    keying(&mut tui);
    let t = Instant::now();
    prove_control(&mut tui, t);
    control_keys(&mut tui, t + ms(300));
    let chord = Event::Key(tui.key_for(ActionId::CwKeying));
    tui.handle_event_at(&chord, false, t + ms(400));
    assert!(!tui.app().cw_keying_active());
    assert!(closed(&tui).is_empty());
}

#[test]
fn after_a_chord_control_still_works_and_its_release_is_quiet() {
    let (mut tui, _said) = rig(Settings::default(), PROTOCOL);
    tui.dispatch(Command::Action(ActionId::ToggleEditMode));
    keying(&mut tui);
    let t = Instant::now();
    prove_control(&mut tui, t);
    control_keys(&mut tui, t + ms(300));
    let before = edited_text(&tui);
    let copy = Event::Key(tui.key_for(ActionId::Copy));
    tui.handle_event_at(&copy, false, t + ms(400));
    // Control still down: a second chord is a chord too.
    tui.handle_event_at(&copy, false, t + ms(500));
    assert!(closed(&tui).is_empty());
    let ctrl = KeyCode::Modifier(ModifierKeyCode::LeftControl);
    tui.handle_event_at(&key(ctrl, KeyEventKind::Release), false, t + ms(600));
    assert!(closed(&tui).is_empty());
    assert_eq!(edited_text(&tui), before, "nothing typed");
    // The next Control press keys again.
    control_keys(&mut tui, t + ms(900));
}

#[test]
fn the_terminal_is_asked_at_launch_only_with_keys_on_and_not_on_windows() {
    let count_asked = std::cell::Cell::new(0);
    let ask = |answer: TermCan| {
        let asked = &count_asked;
        move || {
            asked.set(asked.get() + 1);
            answer
        }
    };
    // Windows: the console, nothing asked, keys on or off.
    for keys_on in [true, false] {
        let mut a = ask(NO_RELEASES);
        assert_eq!(TermCan::at_launch(true, keys_on, &mut a), Some(CONSOLE));
    }
    assert_eq!(count_asked.get(), 0);
    // Elsewhere, keying by keys on in the saved settings: asked once,
    // and its answer kept.
    let mut a = ask(PROTOCOL);
    assert_eq!(TermCan::at_launch(false, true, &mut a), Some(PROTOCOL));
    assert_eq!(count_asked.get(), 1);
    let mut a = ask(NO_RELEASES);
    assert_eq!(TermCan::at_launch(false, true, &mut a), Some(NO_RELEASES));
    assert_eq!(count_asked.get(), 2);
    // Keys off in the saved settings: nothing asked; presumed instead.
    let mut a = ask(PROTOCOL);
    assert_eq!(TermCan::at_launch(false, false, &mut a), None);
    assert_eq!(count_asked.get(), 2);
}

#[test]
fn keys_turned_on_later_are_proved_from_the_events() {
    // Not asked at launch: the protocol is presumed, and a key's release
    // proves it.
    let (mut tui, said) = rig(Settings::default(), CONSOLE);
    tui.presume_term_can();
    tui.dispatch(Command::Action(ActionId::ToggleEditMode));
    keying(&mut tui);
    assert_eq!(count(&said, "cw-keys-terminal-unproven"), 1);
    assert_eq!(sync(&mut tui), [TermStep::FocusOn, TermStep::PushKeyFlags]);
    let t = Instant::now();
    tui.handle_event_at(&down('['), false, t);
    assert_eq!(closed(&tui), [Input::Dit]);
    tui.handle_event_at(&up('['), false, t + ms(100));
    assert_eq!(tui.key_releases(), Releases::Real);
}

#[test]
fn presumed_keys_without_releases_are_refused_once() {
    // A terminal without the protocol sends presses only: the same key
    // pressed again with no release between refuses keys.
    let (mut tui, said) = rig(Settings::default(), CONSOLE);
    tui.presume_term_can();
    tui.dispatch(Command::Action(ActionId::ToggleEditMode));
    keying(&mut tui);
    let before = edited_text(&tui);
    let t = Instant::now();
    tui.handle_event_at(&down('['), false, t);
    assert_eq!(closed(&tui), [Input::Dit]);
    tui.handle_event_at(&down('['), false, t + ms(400));
    assert!(closed(&tui).is_empty(), "the contact opened");
    assert_eq!(tui.key_releases(), Releases::NotReal);
    assert!(!tui.app().cw_keys_live());
    assert_eq!(count(&said, "cw-keys-terminal-none"), 1);
    // The keyboard's repeat goes on: swallowed, nothing typed.
    tui.handle_event_at(&down('['), false, t + ms(430));
    assert_eq!(edited_text(&tui), before);
    // Keying off and on: not said again; the key flags come off.
    keying(&mut tui);
    keying(&mut tui);
    assert_eq!(count(&said, "cw-keys-terminal-none"), 1);
    assert!(!sync(&mut tui).contains(&TermStep::PushKeyFlags));
}

#[test]
fn turning_keying_off_ends_the_swallow_at_once() {
    let (mut tui, _said) = editing(Settings::default(), CONSOLE);
    let t = Instant::now();
    for i in 0..3 {
        pair(&mut tui, '[', t + ms(30 * i));
    }
    assert_eq!(tui.key_releases(), Releases::NotReal);
    keying(&mut tui);
    assert!(!tui.app().cw_keying_active());
    // A bracket typed at once, well inside the quiet second, types.
    pair(&mut tui, '[', t + ms(100));
    assert_eq!(
        edited_text(&tui).matches('[').count(),
        1,
        "{:?}",
        edited_text(&tui)
    );
}

#[test]
fn a_control_press_that_carries_control_still_keys() {
    let (mut tui, _said) = rig(Settings::default(), PROTOCOL);
    keying(&mut tui);
    let t = Instant::now();
    prove_control(&mut tui, t);
    // Some protocol terminals set Control on the Control key's own press.
    let mods = tui.key_for(ActionId::Quit).modifiers;
    let ctrl = KeyCode::Modifier(ModifierKeyCode::LeftControl);
    let press = Event::Key(KeyEvent::new_with_kind(ctrl, mods, KeyEventKind::Press));
    tui.handle_event_at(&press, false, t + ms(300));
    assert!(!closed(&tui).is_empty());
    let release = Event::Key(KeyEvent::new_with_kind(ctrl, mods, KeyEventKind::Release));
    tui.handle_event_at(&release, false, t + ms(400));
    assert!(closed(&tui).is_empty());
}

#[test]
fn a_control_repeat_between_two_chords_keeps_the_second_chord() {
    let off = chord_outcome(ActionId::Copy, true, false);
    let (mut tui, said) = rig(Settings::default(), PROTOCOL);
    tui.dispatch(Command::Action(ActionId::ToggleEditMode));
    keying(&mut tui);
    let t = Instant::now();
    prove_control(&mut tui, t);
    control_keys(&mut tui, t + ms(300));
    let copy = Event::Key(tui.key_for(ActionId::Copy));
    tui.handle_event_at(&copy, false, t + ms(400));
    let ctrl = KeyCode::Modifier(ModifierKeyCode::LeftControl);
    tui.handle_event_at(&key(ctrl, KeyEventKind::Repeat), false, t + ms(450));
    assert!(closed(&tui).is_empty(), "a repeat keys nothing");
    let n = texts(&said).len();
    tui.handle_event_at(&copy, false, t + ms(500));
    assert_eq!(texts(&said)[n..].to_vec(), off.0, "the second chord copies");
    assert_eq!(edited_text(&tui), off.1, "nothing typed");
}

#[test]
fn capturing_the_mouse_says_what_it_changes() {
    let (mut tui, said) = rig(with_mouse(Settings::default()), CONSOLE);
    keying(&mut tui);
    assert!(sync(&mut tui).contains(&TermStep::MouseOn));
    assert_eq!(count(&said, "cw-mouse-terminal-captured"), 1);
    // Meaning first: within 40 characters, clicks and the wheel key.
    let line = en("cw-mouse-terminal-captured");
    let first: String = line.chars().take(40).collect();
    assert!(
        first.contains("Clicks and the wheel go to keying"),
        "{line}"
    );
    assert!(line.contains("screen reader"), "{line}");
    // Not said again while capture stays on.
    sync(&mut tui);
    assert_eq!(count(&said, "cw-mouse-terminal-captured"), 1);
}

#[test]
fn nothing_keys_until_the_terminal_is_told() {
    let (speech, _log) = recording_service().unwrap();
    let mut settings = Settings::default();
    morse_features_on(&mut settings);
    let mut app = App::new(AppConfig {
        speech,
        backend_name: "test-recording".into(),
        settings,
        ..AppConfig::for_tests()
    });
    app.cw_keying_stepped();
    let mut tui = Tui::with_color_support(app, ColorSupport::TrueColor);
    assert_eq!(tui.term_can(), None);
    keying(&mut tui);
    tui.handle_event_at(&down('['), false, Instant::now());
    assert!(closed(&tui).is_empty());
    assert!(sync(&mut tui).is_empty());
}
