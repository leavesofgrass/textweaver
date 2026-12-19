//! Tap keying (beta 8, the page turner keying spec's parts A, C, E and F,
//! with R3 to R7 and R17): keys that send press and release together key
//! one element for each press, never through the contact path.
//!
//! Keying runs stepped, with no thread: each key event is given with its
//! time and each tick runs a pass at its time. The speech double has no
//! audio device, so no sidetone is started: nothing is played.

use std::time::{Duration, Instant};

use serde_json::json;
use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::cw_source::{
    CwFrontend, Input, KeyMods, KeyName, KeyPhase, KeyVerdict, Releases,
};
use textweaver_app::formats::{LoadOptions, Registry, Source};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{CwKeyAction, CwKeys, CwOrSame, DocKey, Settings};
use textweaver_app::testing::{morse_features_on, recording_service};
use textweaver_app::{App, AppConfig, Command};

type Said = Shared<LogAnnouncer>;

/// One unit at 20 words per minute, in milliseconds.
const U: u64 = 60;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The brackets as the keys, at 20 words per minute, the dit key and the
/// dah key acting as given.
fn tapping(dit: CwKeyAction, dah: CwKeyAction) -> Settings {
    let mut s = Settings::default();
    s.speech.cw.keying_wpm = CwOrSame::Own(20);
    s.speech.cw.keys_preset = CwKeys::Brackets;
    s.speech.cw.keys_dit_action = dit;
    s.speech.cw.keys_dah_action = dah;
    s
}

fn both_tap() -> Settings {
    tapping(CwKeyAction::Tap, CwKeyAction::Tap)
}

/// An app in edit mode over a one-line document, keying stepped, with
/// `frontend`, Morse code features on.
fn rig_with(mut settings: Settings, frontend: CwFrontend) -> (App, Said) {
    morse_features_on(&mut settings);
    let doc = Registry::with_builtins()
        .load(
            &Source::Bytes {
                data: b"Log:\n".to_vec(),
                hint: "md".into(),
            },
            &LoadOptions::default(),
        )
        .unwrap();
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
    app.open_document(doc, DocKey::untitled(1), "T".into());
    app.set_cw_frontend_shows_text(true);
    app.dispatch(Command::Action(ActionId::ToggleEditMode));
    app.cw_keying_stepped();
    app.set_cw_frontend(frontend);
    (app, said)
}

fn rig(settings: Settings) -> (App, Said) {
    rig_with(settings, CwFrontend::app())
}

/// A terminal whose key releases are known not to come.
fn no_releases() -> CwFrontend {
    CwFrontend {
        key_releases: Releases::NotReal,
        control_keys: false,
        mouse: false,
        terminal: true,
    }
}

fn keying_on(app: &mut App) {
    app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(app.cw_keying_active());
}

fn key(app: &mut App, k: KeyName, phase: KeyPhase, at: Instant) -> KeyVerdict {
    app.cw_key(Some(k), phase, KeyMods::default(), at)
}

/// A press and its release together, as a page turner sends them.
fn tap(app: &mut App, k: KeyName, at: Instant) -> KeyVerdict {
    let v = key(app, k, KeyPhase::Press, at);
    assert_eq!(key(app, k, KeyPhase::Release, at), v);
    v
}

/// Taps `code` (dots and dashes) on the brackets from `at`, `gap`
/// milliseconds apart; returns the time of the last tap.
fn tap_code(app: &mut App, code: &str, mut at: Instant, gap: u64) -> Instant {
    for (i, e) in code.chars().enumerate() {
        if i > 0 {
            at += ms(gap);
        }
        let k = if e == '-' {
            KeyName::BRACKET_RIGHT
        } else {
            KeyName::BRACKET_LEFT
        };
        assert_eq!(tap(app, k, at), KeyVerdict::Taken, "tap {i} of {code}");
    }
    at
}

/// Passes every 10 milliseconds from `from` for `for_ms`, so the keyer
/// sends what was tapped, then one late pass that ends the word.
fn run(app: &mut App, from: Instant, for_ms: u64) {
    let mut t = 0;
    while t <= for_ms {
        app.tick(from + ms(t));
        t += 10;
    }
    app.tick(from + ms(for_ms + 4000));
}

fn text(app: &App) -> String {
    app.edit_session()
        .unwrap()
        .editor()
        .unwrap()
        .text()
        .to_string()
}

fn said_lines(s: &Said) -> Vec<String> {
    s.lock()
        .log
        .iter()
        .map(|(t, _)| {
            t.chars()
                .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
                .collect()
        })
        .collect()
}

/// After a flush in the first of five tapped dits: the first is cut where
/// it was (heard as one dit or as nothing), and no later dit sounds.
fn at_most_one_dit(t: &str) {
    let rest = t.strip_prefix('e').unwrap_or(t);
    assert!(rest.starts_with("Log:"), "{t:?}");
}

#[test]
fn quick_taps_key_one_element_each_in_order() {
    let (mut app, _said) = rig(both_tap());
    keying_on(&mut app);
    let t0 = Instant::now();
    // C, sent far faster than a hand on a paddle: the queue sends it in
    // order at the keying speed.
    tap_code(&mut app, "-.-.", t0, 15);
    run(&mut app, t0, 1500);
    assert!(text(&app).starts_with('c'), "{:?}", text(&app));
    // Nothing tapped holds a contact.
    for i in [Input::Dit, Input::Dah] {
        assert!(!app.cw_contact_closed(i));
    }
}

/// R17: a second tap inside the contact filter's time is kept.
#[test]
fn the_filter_does_not_swallow_a_second_tap() {
    let mut s = both_tap();
    s.speech.cw.contact_filter_ms = 25;
    let (mut app, _said) = rig(s);
    keying_on(&mut app);
    let t0 = Instant::now();
    tap_code(&mut app, "..", t0, 5);
    run(&mut app, t0, 1000);
    assert!(text(&app).starts_with('i'), "{:?}", text(&app));
}

/// R5, R17: the dit key taps while the dah key holds, side by side.
#[test]
fn a_tap_key_and_a_hold_key_together() {
    let (mut app, _said) = rig(tapping(CwKeyAction::Tap, CwKeyAction::Hold));
    keying_on(&mut app);
    assert!(app.cw_key_taps(KeyName::BRACKET_LEFT));
    assert!(!app.cw_key_taps(KeyName::BRACKET_RIGHT));
    let t0 = Instant::now();
    // A: a tapped dit, then a dah held for one dah.
    assert_eq!(tap(&mut app, KeyName::BRACKET_LEFT, t0), KeyVerdict::Taken);
    app.tick(t0 + ms(2 * U));
    let held = t0 + ms(2 * U + 5);
    assert_eq!(
        key(&mut app, KeyName::BRACKET_RIGHT, KeyPhase::Press, held),
        KeyVerdict::Taken
    );
    assert!(app.cw_contact_closed(Input::Dah));
    app.tick(held + ms(2 * U));
    assert_eq!(
        key(
            &mut app,
            KeyName::BRACKET_RIGHT,
            KeyPhase::Release,
            held + ms(3 * U)
        ),
        KeyVerdict::Taken
    );
    run(&mut app, held + ms(3 * U), 1000);
    assert!(text(&app).starts_with('a'), "{:?}", text(&app));
}

/// R4, R17: in a terminal with no key releases at all, tapping keys key
/// from presses alone; held keys do not key there.
#[test]
fn the_terminal_path_with_no_releases() {
    let (mut app, said) = rig_with(tapping(CwKeyAction::Tap, CwKeyAction::Hold), no_releases());
    keying_on(&mut app);
    assert!(
        said_lines(&said)
            .iter()
            .any(|t| t.contains("Only tap keys key here")),
        "{:?}",
        said_lines(&said)
    );
    let t0 = Instant::now();
    for i in 0..3 {
        assert_eq!(
            key(
                &mut app,
                KeyName::BRACKET_LEFT,
                KeyPhase::Press,
                t0 + ms(20 * i)
            ),
            KeyVerdict::Taken
        );
    }
    // The held dah key is not a Morse key here.
    assert_eq!(
        key(
            &mut app,
            KeyName::BRACKET_RIGHT,
            KeyPhase::Press,
            t0 + ms(70)
        ),
        KeyVerdict::Pass
    );
    run(&mut app, t0, 1000);
    assert!(text(&app).starts_with('s'), "{:?}", text(&app));
}

/// R3, R17: focus lost empties a full queue; nothing tapped sounds after,
/// and the presses dropped are said once, in a line of at most 40 cells.
#[test]
fn focus_lost_with_a_full_queue() {
    let (mut app, said) = rig(both_tap());
    keying_on(&mut app);
    let t0 = Instant::now();
    // Twelve dits at once: eight are taken, four are dropped.
    for _ in 0..12 {
        key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, t0);
        key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Release, t0);
    }
    app.tick(t0 + ms(10));
    // The first drop is said at once; the rest wait five seconds.
    let first = "Tap queue full. 1 press dropped.";
    let n = said_lines(&said).iter().filter(|t| *t == first).count();
    assert_eq!(n, 1, "{:?}", said_lines(&said));
    // Focus lost in the first dit: nothing after it is heard.
    app.cw_focus_lost(t0 + ms(30));
    run(&mut app, t0 + ms(30), 1500);
    at_most_one_dit(&text(&app));
    app.tick(t0 + ms(6000));
    let rest = "Tap queue full. 3 presses dropped.";
    let n = said_lines(&said).iter().filter(|t| *t == rest).count();
    assert_eq!(n, 1, "{:?}", said_lines(&said));
    for line in [first, rest] {
        assert!(line.chars().count() <= 40);
    }
}

/// R3, R17: keying turned off while tapped elements sound ends them; on
/// again, a tap starts at once, with nothing left over.
#[test]
fn keying_off_while_elements_sound() {
    let (mut app, _said) = rig(both_tap());
    keying_on(&mut app);
    let t0 = Instant::now();
    tap_code(&mut app, ".....", t0, 5);
    app.tick(t0 + ms(30));
    app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(!app.cw_keying_active());
    let first = text(&app);
    assert!(
        !first.starts_with("5") && !first.starts_with('h') && !first.starts_with('s'),
        "{first:?}"
    );
    keying_on(&mut app);
    let t1 = t0 + ms(2000);
    tap_code(&mut app, "-", t1, 0);
    run(&mut app, t1, 1500);
    let t = text(&app);
    assert!(t.contains('t'), "{t:?}");
    assert!(!t.contains('5'), "{t:?}");
}

/// A change of the keys that tap empties the queue: nothing tapped
/// before sounds after.
#[test]
fn a_change_of_key_type_empties_the_queue() {
    let (mut app, _said) = rig(both_tap());
    keying_on(&mut app);
    let t0 = Instant::now();
    tap_code(&mut app, ".....", t0, 5);
    app.tick(t0 + ms(30));
    app.set_setting("speech.cw.keys_dit_action", json!("hold"))
        .unwrap();
    assert!(!app.cw_key_taps(KeyName::BRACKET_LEFT));
    run(&mut app, t0 + ms(30), 1500);
    at_most_one_dit(&text(&app));
}

/// Releases and repeats of a tapping key send nothing; a second press of
/// the same key, with no release between, is a new tap.
#[test]
fn releases_and_repeats_send_nothing_and_a_second_press_taps() {
    let (mut app, _said) = rig(both_tap());
    keying_on(&mut app);
    let t0 = Instant::now();
    assert_eq!(
        key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, t0),
        KeyVerdict::Taken
    );
    for i in 1..20 {
        assert_eq!(
            key(
                &mut app,
                KeyName::BRACKET_LEFT,
                KeyPhase::Repeat,
                t0 + ms(i)
            ),
            KeyVerdict::Taken
        );
    }
    assert_eq!(
        key(
            &mut app,
            KeyName::BRACKET_LEFT,
            KeyPhase::Press,
            t0 + ms(25)
        ),
        KeyVerdict::Taken
    );
    assert_eq!(
        key(
            &mut app,
            KeyName::BRACKET_LEFT,
            KeyPhase::Release,
            t0 + ms(400)
        ),
        KeyVerdict::Taken
    );
    run(&mut app, t0, 1500);
    assert!(text(&app).starts_with('i'), "{:?}", text(&app));
}

/// C3: a tapping key held long three presses in a row suggests hold
/// keying once in a session; nothing changes by itself.
#[test]
fn long_holds_on_a_tap_key_suggest_hold_keying_once() {
    let (mut app, said) = rig(both_tap());
    keying_on(&mut app);
    let line = "Hold keying may suit this key.";
    let mut at = Instant::now();
    for _ in 0..6 {
        key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, at);
        key(
            &mut app,
            KeyName::BRACKET_LEFT,
            KeyPhase::Release,
            at + ms(200),
        );
        at += ms(1000);
        app.tick(at);
    }
    let n = said_lines(&said).iter().filter(|t| *t == line).count();
    assert_eq!(n, 1, "{:?}", said_lines(&said));
    assert!(line.chars().count() <= 40);
    assert_eq!(app.settings().speech.cw.keys_dit_action, CwKeyAction::Tap);
}

/// R5, R14: the settings, with their words, and the function a page
/// turner's setup calls.
#[test]
fn tap_keys_are_set_for_a_page_turner() {
    let (mut app, _said) = rig(Settings::default());
    let lines = app.cw_set_tap_keys("PageUp", "PageDown").unwrap();
    assert!(!lines.is_empty());
    let cw = &app.settings().speech.cw;
    assert_eq!(cw.keys_preset, CwKeys::Custom);
    assert_eq!(
        (cw.keys_dit.as_str(), cw.keys_dah.as_str()),
        ("PageUp", "PageDown")
    );
    assert_eq!(
        (cw.keys_dit_action, cw.keys_dah_action),
        (CwKeyAction::Tap, CwKeyAction::Tap)
    );
    keying_on(&mut app);
    let page_down = KeyName::parse("PageDown").unwrap();
    assert!(app.cw_key_taps(page_down));
    // One key for both is refused, and nothing changes.
    let before = app.settings().clone();
    assert!(app.cw_set_tap_keys("KeyA", "KeyA").is_err());
    assert_eq!(*app.settings(), before);
    // A key keying cannot use is refused in words.
    let why = app.cw_set_tap_keys("ShiftLeft", "KeyB").unwrap_err();
    assert!(!why.is_empty());
    assert_eq!(*app.settings(), before);
}

/// The defaults keep hold keying: no key taps.
#[test]
fn the_defaults_hold() {
    let s = Settings::default();
    assert_eq!(s.speech.cw.keys_dit_action, CwKeyAction::Hold);
    assert_eq!(s.speech.cw.keys_dah_action, CwKeyAction::Hold);
    assert_eq!(s.speech.cw.tap_letter_pause_ms, 400);
    let (mut app, _said) = rig(Settings::default());
    keying_on(&mut app);
    for k in [KeyName::BRACKET_LEFT, KeyName::CONTROL_LEFT] {
        assert!(!app.cw_key_taps(k));
    }
}

/// Part I: every tap keying setting is hidden while Morse code features
/// are off, and shown when on.
#[test]
fn hidden_while_morse_features_are_off() {
    let (speech, _log) = recording_service().unwrap();
    let mut app = App::new(AppConfig {
        speech,
        backend_name: "test-recording".into(),
        ..AppConfig::for_tests()
    });
    assert!(!app.morse_features_shown());
    let paths = [
        "speech.cw.keys_dit_action",
        "speech.cw.keys_dah_action",
        "speech.cw.tap_letter_pause_ms",
    ];
    let schema = app.settings_schema();
    for p in paths {
        assert!(
            !schema.settings.iter().any(|s| s.path == p && !s.internal),
            "{p} shown while off"
        );
    }
    app.set_setting("speech.cw.features", json!(true)).unwrap();
    let schema = app.settings_schema();
    for p in paths {
        assert!(
            schema.get(p).is_some_and(|s| !s.internal),
            "{p} hidden while on"
        );
    }
}
