//! CW keying: Morse code from keyboard keys, mouse buttons and MIDI
//! inputs, typed at the cursor. Every test runs keying stepped, with no
//! thread: each contact is given with its time and each tick runs a pass
//! at its time, so the keyer and the decoder see exact timing and no test
//! waits on real time. The speech double has no audio device, so no
//! sidetone is started: nothing is played. MIDI inputs are a stand-in, run
//! by hand: no device of this machine is listed or opened.

use std::sync::Arc;
use std::time::{Duration, Instant};

use textweaver_app::a11y::{LogAnnouncer, Priority, Shared};
use textweaver_app::cw_midi::{MidiChoice, MidiInputs, MidiPort, StandIn};
use textweaver_app::cw_source::{
    CwFrontend, Input, KeyMods, KeyName, KeyPhase, KeyVerdict, MouseButton, QuietStart, Releases,
};
use textweaver_app::formats::{LoadOptions, Registry, Source};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{CwKeyer, CwKeys, CwOrSame, DocKey, Settings};
use textweaver_app::testing::{morse_features_on, recording_service};
use textweaver_app::{App, AppConfig, Command};

/// Everything the app said, through its announcer.
type Said = Shared<LogAnnouncer>;

/// An app over a one-line document, saying everything to `said`; in edit
/// mode when `edit`, with Morse code features on. Keying is not stepped:
/// tests of the thread's start.
fn plain(mut settings: Settings, edit: bool) -> (App, Said) {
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
    // A frontend that shows the app core's text, as the terminal does.
    app.set_cw_frontend_shows_text(true);
    if edit {
        app.dispatch(Command::Action(ActionId::ToggleEditMode));
        assert!(app.is_editing());
    }
    (app, said)
}

/// [`plain`] with keying stepped and `frontend` said, if any.
fn rig(settings: Settings, edit: bool, frontend: Option<CwFrontend>) -> (App, Said) {
    let (mut app, said) = plain(settings, edit);
    app.cw_keying_stepped();
    if let Some(f) = frontend {
        app.set_cw_frontend(f);
    }
    (app, said)
}

/// An app in edit mode, stepped, with the textweaver app's frontend.
fn editing(settings: Settings) -> App {
    rig(settings, true, Some(CwFrontend::app())).0
}

fn act(app: &mut App, a: ActionId) {
    app.dispatch(Command::Action(a));
}

fn text(app: &App) -> String {
    app.edit_session()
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

/// True when something said holds `part`.
fn said_any(s: &Said, part: &str) -> bool {
    texts(s).iter().any(|t| t.contains(part))
}

/// A terminal that has not yet shown whether its key releases are real.
fn terminal() -> CwFrontend {
    CwFrontend {
        key_releases: Releases::Unproven,
        control_keys: false,
        mouse: true,
        terminal: true,
    }
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// One unit at 20 words per minute, in milliseconds.
const U: u64 = 60;

/// Lets the decoder end the last character and word: a pass three
/// seconds after `at`.
fn decode_after(app: &mut App, at: Instant) {
    app.tick(at + ms(3000));
}

fn key(app: &mut App, key: KeyName, phase: KeyPhase, at: Instant) -> KeyVerdict {
    app.cw_key(Some(key), phase, KeyMods::default(), at)
}

/// Keys `code` (dots and dashes) by hand on `k` from `at`, with exact
/// spacing; returns the end of the last element.
fn hand_key(app: &mut App, k: KeyName, code: &str, mut at: Instant) -> Instant {
    for (i, e) in code.chars().enumerate() {
        if i > 0 {
            at += ms(U);
        }
        assert_eq!(key(app, k, KeyPhase::Press, at), KeyVerdict::Taken);
        at += ms(if e == '-' { 3 * U } else { U });
        assert_eq!(key(app, k, KeyPhase::Release, at), KeyVerdict::Taken);
    }
    at
}

fn straight() -> Settings {
    let mut s = at_20();
    s.speech.cw.keyer = CwKeyer::Straight;
    s
}

/// The default settings keying at 20 words per minute, the rig's speed
/// ([`U`]); the keying speed's default is 12 since beta 7.
fn at_20() -> Settings {
    let mut s = Settings::default();
    s.speech.cw.keying_wpm = CwOrSame::Own(20);
    s
}

fn with_mouse(mut s: Settings) -> Settings {
    s.speech.cw.mouse_keying = true;
    s
}

fn closed(app: &App) -> Vec<Input> {
    [Input::Dit, Input::Dah, Input::Straight]
        .into_iter()
        .filter(|i| app.cw_contact_closed(*i))
        .collect()
}

/// What keying itself said, in order: every line that starts with "CW
/// keying".
fn keying_said(s: &Said) -> Vec<String> {
    texts(s)
        .into_iter()
        .filter(|t| t.starts_with("CW keying"))
        .collect()
}

/// Keying said only that it turned on, and then off when `off`: never that
/// it needs edit mode first, nor that leaving edit mode turned it off.
/// Any such line starts with "CW keying" too, so it would be counted here.
fn keying_said_only_on_off(s: &Said, off: bool) {
    let said = keying_said(s);
    let want = if off { 2 } else { 1 };
    assert_eq!(said.len(), want, "keying said: {said:?}");
    assert!(said[0].starts_with("CW keying on."), "{said:?}");
    if off {
        assert_eq!(said[1], "CW keying off.", "{said:?}");
    }
}

fn no_thread(_: Box<dyn FnOnce() + Send>) -> std::io::Result<std::thread::JoinHandle<()>> {
    Err(std::io::Error::other("no threads here."))
}

#[test]
fn keying_is_a_toggle_and_needs_no_edit_mode() {
    let (mut app, said) = rig(Settings::default(), true, Some(CwFrontend::app()));
    act(&mut app, ActionId::ToggleEditMode);
    assert!(!app.is_editing());
    // Not keying: the adapter keys are ordinary keys.
    let at = Instant::now();
    assert_eq!(
        key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, at),
        KeyVerdict::Pass
    );
    assert_eq!(
        key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Release, at),
        KeyVerdict::Pass
    );
    act(&mut app, ActionId::CwKeying);
    assert!(app.cw_keying_active());
    assert!(
        app.status_text().starts_with("CW keying on."),
        "{}",
        app.status_text()
    );
    act(&mut app, ActionId::CwKeying);
    assert!(!app.cw_keying_active());
    assert_eq!(app.status_text(), "CW keying off.");
    keying_said_only_on_off(&said, true);
}

#[test]
fn keying_turns_on_outside_edit_mode_and_stays_on() {
    let (mut app, said) = rig(Settings::default(), false, Some(CwFrontend::app()));
    act(&mut app, ActionId::CwKeying);
    assert!(app.cw_keying_active());
    act(&mut app, ActionId::ToggleEditMode);
    assert!(app.is_editing());
    act(&mut app, ActionId::ToggleEditMode);
    assert!(!app.is_editing());
    app.tick(Instant::now());
    assert!(app.cw_keying_active(), "leaving edit mode keeps keying on");
    keying_said_only_on_off(&said, false);
}

#[test]
fn a_straight_key_types_words_with_spaces() {
    let mut app = editing(straight());
    act(&mut app, ActionId::CwKeying);
    let start = Instant::now();
    // C, Q, a word gap, then D, E.
    let mut at = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.-.", start);
    at = hand_key(&mut app, KeyName::CONTROL_LEFT, "--.-", at + ms(3 * U));
    at = hand_key(&mut app, KeyName::BRACKET_RIGHT, "-..", at + ms(7 * U));
    let end = hand_key(&mut app, KeyName::BRACKET_RIGHT, ".", at + ms(3 * U));
    decode_after(&mut app, end);
    assert_eq!(text(&app), "cq de Log:\n");
    // The status line carries what was keyed, for the Braille display.
    assert_eq!(app.status_text(), "CW: cq de ");
    // RSVP, refused in edit mode otherwise, shows the word keyed.
    assert!(app.rsvp().is_none());
    act(&mut app, ActionId::RsvpToggle);
    let word = app
        .rsvp()
        .and_then(|r| r.frame())
        .map(|f| f.text.to_owned());
    assert_eq!(word.as_deref(), Some("de"));
    assert_eq!(app.status_text(), "RSVP shows the words you key.");
    act(&mut app, ActionId::RsvpToggle);
    assert!(app.rsvp().is_none());
}

#[test]
fn the_iambic_keyer_in_mode_b_adds_the_squeezed_element() {
    let mut app = editing(at_20());
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    // Squeeze, dit first; both released during the dah (units 2 to 5):
    // di-dah-dit, an R, in mode B.
    key(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Press, t0);
    key(
        &mut app,
        KeyName::CONTROL_RIGHT,
        KeyPhase::Press,
        t0 + ms(10),
    );
    // A repeat of a held key is ignored.
    key(
        &mut app,
        KeyName::CONTROL_RIGHT,
        KeyPhase::Repeat,
        t0 + ms(20),
    );
    key(
        &mut app,
        KeyName::CONTROL_LEFT,
        KeyPhase::Release,
        t0 + ms(3 * U),
    );
    key(
        &mut app,
        KeyName::CONTROL_RIGHT,
        KeyPhase::Release,
        t0 + ms(3 * U),
    );
    decode_after(&mut app, t0 + ms(3 * U));
    assert!(text(&app).starts_with("r "), "{:?}", text(&app));
}

#[test]
fn paddles_swap_and_prosigns_have_their_text_forms() {
    let mut s = Settings::default();
    s.speech.cw.keyer = CwKeyer::IambicA;
    s.speech.cw.swap_paddles = true;
    let mut app = editing(s);
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    // Swapped: `]` is dit. A tap gives one element: E.
    key(&mut app, KeyName::BRACKET_RIGHT, KeyPhase::Press, t0);
    key(
        &mut app,
        KeyName::BRACKET_RIGHT,
        KeyPhase::Release,
        t0 + ms(U / 2),
    );
    decode_after(&mut app, t0 + ms(U / 2));
    assert!(text(&app).starts_with("e "), "{:?}", text(&app));
    act(&mut app, ActionId::CwKeying);
    // AR in straight keying: typed as <AR>.
    let mut app = editing(straight());
    act(&mut app, ActionId::CwKeying);
    let end = hand_key(&mut app, KeyName::CONTROL_LEFT, ".-.-.", Instant::now());
    decode_after(&mut app, end);
    assert!(text(&app).starts_with("<AR> "), "{:?}", text(&app));
}

#[test]
fn the_error_sign_erases_the_word_keyed() {
    let mut app = editing(straight());
    act(&mut app, ActionId::CwKeying);
    let mut at = hand_key(&mut app, KeyName::CONTROL_LEFT, "-", Instant::now());
    at = hand_key(&mut app, KeyName::CONTROL_LEFT, "--", at + ms(3 * U));
    at = hand_key(&mut app, KeyName::CONTROL_LEFT, "....", at + ms(7 * U));
    decode_after(&mut app, at);
    assert!(text(&app).starts_with("tm h"), "{:?}", text(&app));
    let end = hand_key(&mut app, KeyName::CONTROL_LEFT, "........", at + ms(4000));
    decode_after(&mut app, end);
    assert_eq!(text(&app), "tm Log:\n");
    assert!(
        app.status_text().starts_with("CW: tm"),
        "{}",
        app.status_text()
    );
}

/// Keying turned off in the middle of a character: the character under
/// way is decoded and spoken, never dropped and never typed late.
#[test]
fn keying_off_speaks_the_character_under_way() {
    let (mut app, said) = rig(straight(), true, Some(CwFrontend::app()));
    act(&mut app, ActionId::CwKeying);
    let end = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.-.", Instant::now());
    // No pass after it ends the letter: C is still under way.
    app.tick(end + ms(U / 2));
    act(&mut app, ActionId::CwKeying);
    assert!(!app.cw_keying_active());
    assert_eq!(text(&app), "Log:\n", "nothing typed after keying ends");
    let plain: Vec<String> = texts(&said)
        .into_iter()
        .map(|t| t.replace(['\u{2068}', '\u{2069}'], ""))
        .collect();
    assert!(plain.iter().any(|t| t == "c not typed."), "{plain:?}");
}

/// The sidetone's pitch is its own setting, beside the sidetone switch,
/// and a change while keying is taken at once: keying goes on.
#[test]
fn the_sidetone_pitch_changes_while_keying() {
    let mut app = editing(straight());
    let schema = app.settings_schema();
    let paths: Vec<&str> = schema.settings.iter().map(|s| s.path.as_str()).collect();
    let at = paths
        .iter()
        .position(|p| *p == "speech.cw.sidetone")
        .unwrap();
    assert_eq!(paths[at + 1], "speech.cw.sidetone_hz");
    let hz = schema.get("speech.cw.sidetone_hz").unwrap();
    assert_eq!(hz.describe(&serde_json::json!(600)), "600 hertz");
    assert!(hz.parse("150").is_err(), "below the CW tone's range");
    act(&mut app, ActionId::CwKeying);
    assert!(app.cw_keying_active());
    app.set_setting("speech.cw.sidetone_hz", serde_json::json!(800))
        .unwrap();
    assert_eq!(app.settings().speech.cw.sidetone_hz, 800);
    assert_eq!(
        app.settings().speech.cw.tone_hz,
        600,
        "sending keeps its tone"
    );
    assert!(app.cw_keying_active());
    let end = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.-", Instant::now());
    decode_after(&mut app, end);
    assert!(text(&app).starts_with('k'), "{:?}", text(&app));
}

#[test]
fn a_source_is_the_only_way_in() {
    let (mut app, stand_in, inputs) = with_inputs(
        with_mouse(Settings::default()),
        vec![port("usb-1", "CTR2-MIDI")],
    );
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    let t0 = Instant::now();
    // The keys, the mouse and a MIDI input all hold the dit.
    key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, t0);
    assert!(app.cw_mouse(Some(MouseButton::Left), true, t0 + ms(5)));
    assert!(stand_in.send("usb-1", 0, &NOTE_ON_DIT));
    settle(&mut app, &inputs);
    assert_eq!(closed(&app), [Input::Dit]);
    // Each lets go in turn; the dit opens only when the last does.
    key(
        &mut app,
        KeyName::BRACKET_LEFT,
        KeyPhase::Release,
        t0 + ms(10),
    );
    assert_eq!(closed(&app), [Input::Dit]);
    assert!(app.cw_mouse(Some(MouseButton::Left), false, t0 + ms(15)));
    assert_eq!(closed(&app), [Input::Dit]);
    assert!(stand_in.send("usb-1", 1000, &NOTE_OFF_DIT));
    settle(&mut app, &inputs);
    assert!(closed(&app).is_empty());
    // The dah through a key and the straight key through the mouse.
    key(
        &mut app,
        KeyName::BRACKET_RIGHT,
        KeyPhase::Press,
        t0 + ms(20),
    );
    assert!(app.cw_mouse(Some(MouseButton::Middle), true, t0 + ms(25)));
    assert_eq!(closed(&app), [Input::Dah, Input::Straight]);
}

/// The plan's stuck-key defect: focus goes elsewhere while a key and a
/// mouse button are down, and neither release ever arrives.
#[test]
fn focus_loss_opens_keys_and_mouse() {
    let mut app = editing(with_mouse(Settings::default()));
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, t0);
    assert!(app.cw_mouse(Some(MouseButton::Right), true, t0 + ms(5)));
    assert_eq!(closed(&app), [Input::Dit, Input::Dah]);
    app.cw_focus_lost(t0 + ms(10));
    assert!(closed(&app).is_empty());
    // Back in focus, the keys key again.
    key(
        &mut app,
        KeyName::BRACKET_LEFT,
        KeyPhase::Press,
        t0 + ms(20),
    );
    assert_eq!(closed(&app), [Input::Dit]);
}

#[test]
fn keying_off_leaves_nothing_closed_and_on_starts_open() {
    let mut app = editing(Settings::default());
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, t0);
    assert_eq!(closed(&app), [Input::Dit]);
    act(&mut app, ActionId::CwKeying);
    assert!(!app.cw_keying_active());
    assert!(closed(&app).is_empty());
    act(&mut app, ActionId::CwKeying);
    assert!(
        closed(&app).is_empty(),
        "keying starts with every contact open"
    );
    // The key held all along keys nothing until it is pressed again.
    let t1 = Instant::now();
    assert_eq!(
        key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Repeat, t1),
        KeyVerdict::Taken
    );
    assert!(closed(&app).is_empty());
    assert_eq!(
        key(
            &mut app,
            KeyName::BRACKET_LEFT,
            KeyPhase::Release,
            t1 + ms(5)
        ),
        KeyVerdict::Taken
    );
    key(
        &mut app,
        KeyName::BRACKET_LEFT,
        KeyPhase::Press,
        t1 + ms(10),
    );
    assert_eq!(closed(&app), [Input::Dit]);
}

#[test]
fn a_swap_while_held_releases() {
    let mut app = editing(Settings::default());
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, t0);
    assert_eq!(closed(&app), [Input::Dit]);
    app.set_setting("speech.cw.swap_paddles", serde_json::json!(true))
        .unwrap();
    assert!(closed(&app).is_empty());
    // Its release changes nothing: it is still taken, and closes nothing.
    assert_eq!(
        key(
            &mut app,
            KeyName::BRACKET_LEFT,
            KeyPhase::Release,
            t0 + ms(10)
        ),
        KeyVerdict::Taken
    );
    assert!(closed(&app).is_empty());
    // Pressed again, the swapped key keys the dah.
    key(
        &mut app,
        KeyName::BRACKET_LEFT,
        KeyPhase::Press,
        t0 + ms(20),
    );
    assert_eq!(closed(&app), [Input::Dah]);
}

#[test]
fn control_keys_are_not_live_in_a_terminal_until_one_arrives() {
    let real = CwFrontend {
        key_releases: Releases::Real,
        ..terminal()
    };
    let (mut app, _said) = rig(Settings::default(), true, Some(real));
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    assert_ne!(
        key(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Press, t0),
        KeyVerdict::Taken
    );
    assert!(closed(&app).is_empty());
    key(
        &mut app,
        KeyName::CONTROL_LEFT,
        KeyPhase::Release,
        t0 + ms(5),
    );
    assert!(!app.cw_key_chosen(KeyName::CONTROL_LEFT));
    // The brackets key all along.
    assert!(app.cw_key_chosen(KeyName::BRACKET_LEFT));
    // A Control key pressed alone arrived: the frontend says so.
    app.set_cw_frontend(CwFrontend {
        control_keys: true,
        ..real
    });
    assert!(app.cw_key_chosen(KeyName::CONTROL_LEFT));
    assert_eq!(
        key(
            &mut app,
            KeyName::CONTROL_LEFT,
            KeyPhase::Press,
            t0 + ms(10)
        ),
        KeyVerdict::Taken
    );
    assert_eq!(closed(&app), [Input::Dit]);
}

#[test]
fn keys_stop_keying_when_the_frontend_says_not_real() {
    let mut app = editing(Settings::default());
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, t0);
    assert_eq!(closed(&app), [Input::Dit]);
    app.set_cw_frontend(CwFrontend {
        key_releases: Releases::NotReal,
        ..CwFrontend::app()
    });
    assert!(closed(&app).is_empty());
    assert!(!app.cw_keys_live());
    assert_eq!(
        key(
            &mut app,
            KeyName::BRACKET_RIGHT,
            KeyPhase::Press,
            t0 + ms(10)
        ),
        KeyVerdict::Pass
    );
    assert!(closed(&app).is_empty());
    // The mouse still keys.
    app.set_setting("speech.cw.mouse_keying", serde_json::json!(true))
        .unwrap();
    assert!(app.cw_mouse(Some(MouseButton::Left), true, t0 + ms(20)));
    assert_eq!(closed(&app), [Input::Dit]);
}

#[test]
fn no_frontend_no_keys_and_no_mouse() {
    let (mut app, _said) = rig(with_mouse(Settings::default()), true, None);
    act(&mut app, ActionId::CwKeying);
    assert!(app.cw_keying_active());
    let t0 = Instant::now();
    assert_eq!(
        key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, t0),
        KeyVerdict::Pass
    );
    assert!(!app.cw_mouse(Some(MouseButton::Left), true, t0 + ms(5)));
    assert!(closed(&app).is_empty());
    assert!(!app.cw_keys_live());
    assert!(!app.cw_mouse_live());
    // Mouse keying is set, and the row says in words that it cannot key.
    assert_eq!(app.cw_keying_now(), "no key, mouse cannot key here yet");
}

/// Keyed letters with nowhere to go are said once a run, never dropped
/// in silence.
#[test]
fn keyed_text_with_nowhere_to_go_is_said_once_a_run() {
    let (mut app, said) = rig(straight(), false, Some(CwFrontend::app()));
    let nowhere = |s: &Said| {
        texts(s)
            .iter()
            // Said with "CW keying on" when keying starts where nothing
            // takes text, or by itself on the first keyed character.
            .filter(|t| t.contains("Nothing here takes keyed text. Turn on edit mode with"))
            .count()
    };
    act(&mut app, ActionId::CwKeying);
    let end = hand_key(&mut app, KeyName::BRACKET_LEFT, ".", Instant::now());
    decode_after(&mut app, end);
    assert_eq!(nowhere(&said), 1, "{:?}", texts(&said));
    let end = hand_key(&mut app, KeyName::BRACKET_LEFT, "-", end + ms(4000));
    decode_after(&mut app, end);
    assert_eq!(nowhere(&said), 1, "once a run: {:?}", texts(&said));
    act(&mut app, ActionId::CwKeying);
    act(&mut app, ActionId::CwKeying);
    let end = hand_key(&mut app, KeyName::BRACKET_LEFT, ".", Instant::now());
    decode_after(&mut app, end);
    assert_eq!(nowhere(&said), 2, "again in a new run: {:?}", texts(&said));
}

#[test]
fn own_keys_key_each_contact() {
    let mut s = Settings::default();
    s.speech.cw.keys_preset = CwKeys::Custom;
    s.speech.cw.keys_dit = "KeyZ".into();
    s.speech.cw.keys_dah = "KeyX".into();
    s.speech.cw.keys_straight = "Space".into();
    let mut app = editing(s);
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    let k = |n| KeyName::parse(n).unwrap();
    assert_eq!(
        key(&mut app, k("KeyX"), KeyPhase::Press, t0),
        KeyVerdict::Taken
    );
    assert_eq!(closed(&app), [Input::Dah]);
    key(&mut app, k("Space"), KeyPhase::Press, t0 + ms(5));
    assert_eq!(closed(&app), [Input::Dah, Input::Straight]);
    key(&mut app, k("KeyZ"), KeyPhase::Press, t0 + ms(10));
    assert_eq!(closed(&app), [Input::Dit, Input::Dah, Input::Straight]);
    // The fixed keys of the default preset no longer key.
    assert_eq!(
        key(
            &mut app,
            KeyName::BRACKET_LEFT,
            KeyPhase::Press,
            t0 + ms(15)
        ),
        KeyVerdict::Pass
    );
    assert_eq!(app.cw_keying_now(), "own keys");
}

#[test]
fn the_mouse_says_when_it_starts_and_stops() {
    let (mut app, said) = rig(Settings::default(), true, Some(CwFrontend::app()));
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    assert!(!app.cw_mouse(Some(MouseButton::Left), true, t0));
    app.set_setting("speech.cw.mouse_keying", serde_json::json!(true))
        .unwrap();
    assert!(app.cw_mouse_live());
    assert!(
        texts(&said)
            .last()
            .unwrap()
            .starts_with("Mouse keying on. Left button dit"),
        "{:?}",
        texts(&said)
    );
    assert!(app.cw_mouse(Some(MouseButton::Left), true, t0 + ms(10)));
    assert_eq!(closed(&app), [Input::Dit]);
    app.set_setting("speech.cw.mouse_keying", serde_json::json!(false))
        .unwrap();
    assert!(!app.cw_mouse_live());
    assert!(closed(&app).is_empty());
    assert_eq!(
        texts(&said).last().map(String::as_str),
        Some("Mouse keying off. The mouse works as usual.")
    );
}

#[test]
fn the_mouse_command_flips_the_setting() {
    let (mut app, said) = rig(Settings::default(), true, Some(CwFrontend::app()));
    act(&mut app, ActionId::CwMouseKeying);
    assert!(app.settings().speech.cw.mouse_keying);
    assert_eq!(
        texts(&said).last().map(String::as_str),
        Some("Mouse keying is set. It starts with CW keying.")
    );
    act(&mut app, ActionId::CwMouseKeying);
    assert!(!app.settings().speech.cw.mouse_keying);
    assert_eq!(
        texts(&said).last().map(String::as_str),
        Some("Mouse keying off. The mouse works as usual.")
    );
    // While keying, the change itself says it, once.
    act(&mut app, ActionId::CwKeying);
    let before = texts(&said).len();
    act(&mut app, ActionId::CwMouseKeying);
    assert!(app.cw_mouse_live());
    let new = &texts(&said)[before..];
    assert_eq!(new.len(), 1, "{new:?}");
    assert!(new[0].starts_with("Mouse keying on."), "{new:?}");
}

#[test]
fn faulty_keys_are_said_when_keying_turns_on() {
    let mut s = Settings::default();
    s.speech.cw.keys_preset = CwKeys::Custom;
    s.speech.cw.keys_dit = "KeyZ".into();
    s.speech.cw.keys_dah = "Numpad1".into();
    s.speech.cw.keys_straight = "Blorp".into();
    let (mut app, said) = rig(s, true, Some(CwFrontend::app()));
    act(&mut app, ActionId::CwKeying);
    let log = log_of(&said);
    let warned = |start: &str| {
        log.iter()
            .any(|(t, p)| t.starts_with(start) && *p == Priority::Assertive)
    };
    assert!(warned("Morse key refused: Numpad1."), "{log:?}");
    assert!(warned("Morse key not known: Blorp."), "{log:?}");
    // The good key keys.
    key(
        &mut app,
        KeyName::parse("KeyZ").unwrap(),
        KeyPhase::Press,
        Instant::now(),
    );
    assert_eq!(closed(&app), [Input::Dit]);
}

#[test]
fn a_hold_past_the_limit_is_opened_and_said() {
    let (mut app, said) = rig(Settings::default(), true, Some(CwFrontend::app()));
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, t0);
    app.tick(t0 + ms(9_000));
    assert_eq!(closed(&app), [Input::Dit]);
    app.tick(t0 + ms(10_500));
    assert!(closed(&app).is_empty());
    let log = log_of(&said);
    assert!(
        log.iter().any(
            |(t, p)| t == "Keyboard key stopped: held 10 seconds." && *p == Priority::Assertive
        ),
        "{log:?}"
    );
    // The key's release, when it comes, is taken and changes nothing.
    assert_eq!(
        key(
            &mut app,
            KeyName::BRACKET_LEFT,
            KeyPhase::Release,
            t0 + ms(11_000)
        ),
        KeyVerdict::Taken
    );
    assert!(closed(&app).is_empty());
}

#[test]
fn statuses_are_said_in_the_order_they_came() {
    let (mut app, said) = rig(
        with_mouse(Settings::default()),
        true,
        Some(CwFrontend::app()),
    );
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    key(&mut app, KeyName::BRACKET_LEFT, KeyPhase::Press, t0);
    assert!(app.cw_mouse(Some(MouseButton::Right), true, t0 + ms(2_000)));
    app.tick(t0 + ms(20_000));
    let held: Vec<String> = texts(&said)
        .into_iter()
        .filter(|t| t.contains("stopped: held"))
        .collect();
    assert_eq!(
        held,
        [
            "Keyboard key stopped: held 10 seconds.",
            "Mouse key stopped: held 10 seconds."
        ]
    );
}

#[test]
fn a_thread_that_cannot_start_is_said_and_keying_stays_off() {
    let (mut app, said) = plain(Settings::default(), true);
    app.set_cw_frontend(CwFrontend::app());
    app.cw_keying_toggle_with(no_thread);
    assert!(!app.cw_keying_active());
    let log = log_of(&said);
    assert!(
        log.iter().any(
            |(t, p)| t.starts_with("CW keying cannot start: no threads here.")
                && *p == Priority::Assertive
        ),
        "{log:?}"
    );
    assert!(
        !log.iter().any(|(t, _)| t.starts_with("CW keying on.")),
        "{log:?}"
    );
    // Nothing keys.
    assert_eq!(
        key(
            &mut app,
            KeyName::BRACKET_LEFT,
            KeyPhase::Press,
            Instant::now()
        ),
        KeyVerdict::Pass
    );
}

#[test]
fn a_quiet_start_and_a_quiet_stop_say_nothing() {
    let (mut app, said) = rig(Settings::default(), true, Some(CwFrontend::app()));
    let before = texts(&said).len();
    assert_eq!(app.cw_keying_start_quiet(), QuietStart::Started);
    assert!(app.cw_keying_active());
    app.cw_keying_stop_quiet();
    assert!(!app.cw_keying_active());
    let new = &texts(&said)[before..];
    assert!(new.is_empty(), "{new:?}");
}

#[test]
fn a_quiet_start_still_says_a_failure() {
    let (mut app, said) = plain(Settings::default(), true);
    assert_eq!(
        app.cw_keying_start_quiet_with(no_thread),
        QuietStart::Failed
    );
    assert!(!app.cw_keying_active());
    let log = log_of(&said);
    assert!(
        log.iter()
            .any(|(t, p)| t.starts_with("CW keying cannot start") && *p == Priority::Assertive),
        "{log:?}"
    );
}

#[test]
fn a_quiet_start_leaves_a_running_keying_alone() {
    let mut app = editing(Settings::default());
    act(&mut app, ActionId::CwKeying);
    key(
        &mut app,
        KeyName::BRACKET_LEFT,
        KeyPhase::Press,
        Instant::now(),
    );
    assert_eq!(app.cw_keying_start_quiet(), QuietStart::AlreadyOn);
    assert!(app.cw_keying_active());
    assert_eq!(closed(&app), [Input::Dit]);
}

#[test]
fn the_key_state_follows_the_tone() {
    let mut app = editing(straight());
    assert_eq!(app.cw_key_state(), None);
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    app.tick(t0);
    let s = app.cw_key_state().unwrap();
    assert!(!s.tone_on);
    assert_eq!(s.last_tone_end_ms, None);
    assert_eq!(s.silent_ms(), None);
    key(
        &mut app,
        KeyName::BRACKET_LEFT,
        KeyPhase::Press,
        t0 + ms(100),
    );
    let s = app.cw_key_state().unwrap();
    assert!(s.tone_on);
    assert_eq!(s.silent_ms(), None);
    key(
        &mut app,
        KeyName::BRACKET_LEFT,
        KeyPhase::Release,
        t0 + ms(400),
    );
    app.tick(t0 + ms(900));
    let s = app.cw_key_state().unwrap();
    assert!(!s.tone_on);
    let silent = s.silent_ms().unwrap();
    assert!((silent - 500.0).abs() < 1.0, "{silent}");
    app.cw_keying_stop_quiet();
    assert_eq!(app.cw_key_state(), None);
}

#[test]
fn the_keying_on_parts_come_in_order() {
    let stand_in = StandIn::new();
    let inputs = MidiInputs::by_hand(stand_in.clone());
    let (mut app, said) = rig(with_mouse(Settings::default()), true, Some(terminal()));
    app.set_midi_inputs(Some(Arc::clone(&inputs)));
    let before = texts(&said).len();
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    let new: Vec<String> = texts(&said)[before..].to_vec();
    let on = &new[0];
    let at = |part: &str| {
        on.find(part)
            .unwrap_or_else(|| panic!("{part:?} not in {on:?}"))
    };
    assert_eq!(at("CW keying on."), 0);
    assert!(at("CW keying on.") < at("Keyer: "), "{on}");
    assert!(at("Keyer: ") < at("Terminal keys not proven yet."), "{on}");
    assert!(
        at("Terminal keys not proven yet.") < at("Mouse keying on."),
        "{on}"
    );
    // The listener's news is a message of its own, after it.
    assert!(
        new[1..].iter().any(|t| t.starts_with("No MIDI inputs.")),
        "{new:?}"
    );
    assert!(!on.contains("No MIDI inputs."), "{on}");
}

#[test]
fn the_keying_now_row_says_what_keys() {
    let (mut app, stand_in, inputs) =
        with_inputs(Settings::default(), vec![port("usb-1", "CTR2-MIDI")]);
    assert_eq!(app.cw_keying_now(), "off");
    act(&mut app, ActionId::CwKeying);
    assert_eq!(app.cw_keying_now(), "Control, brackets");
    settle(&mut app, &inputs);
    assert_eq!(app.cw_keying_now(), "Control, brackets, CTR2-MIDI");
    // The input leaves.
    stand_in.set_ports(Vec::new());
    inputs.tick();
    settle(&mut app, &inputs);
    assert_eq!(app.cw_keying_now(), "Control, brackets");
    // In a terminal: the brackets, not yet proven.
    app.set_cw_frontend(terminal());
    assert_eq!(app.cw_keying_now(), "brackets not proven");
    // Releases not real: no keyboard part.
    app.set_cw_frontend(CwFrontend {
        key_releases: Releases::NotReal,
        ..terminal()
    });
    assert_eq!(app.cw_keying_now(), "no key");
    // With the mouse.
    app.set_setting("speech.cw.mouse_keying", serde_json::json!(true))
        .unwrap();
    assert_eq!(app.cw_keying_now(), "mouse");
    act(&mut app, ActionId::CwKeying);
    assert_eq!(app.cw_keying_now(), "off");
}

// MIDI inputs: each test gives the app a stand-in, run by hand, so no
// device of this machine is listed or opened and no real time is waited.

const NOTE_ON_DIT: [u8; 3] = [0x90, 20, 100];
const NOTE_OFF_DIT: [u8; 3] = [0x80, 20, 0];

fn port(id: &str, name: &str) -> MidiPort {
    MidiPort {
        id: id.into(),
        name: name.into(),
    }
}

/// An app in edit mode over `inputs`, with `ports` listed.
fn with_inputs(settings: Settings, ports: Vec<MidiPort>) -> (App, StandIn, Arc<MidiInputs>) {
    let (app, stand_in, inputs, _said) = with_inputs_said(settings, ports);
    (app, stand_in, inputs)
}

/// [`with_inputs`], with what the app says.
fn with_inputs_said(
    settings: Settings,
    ports: Vec<MidiPort>,
) -> (App, StandIn, Arc<MidiInputs>, Said) {
    let stand_in = StandIn::new();
    stand_in.set_ports(ports);
    let inputs = MidiInputs::by_hand(stand_in.clone());
    let (mut app, said) = rig(settings, true, Some(CwFrontend::app()));
    app.set_midi_inputs(Some(Arc::clone(&inputs)));
    (app, stand_in, inputs, said)
}

/// Lets the stand-in's work finish, then hands its statuses to the app.
fn settle(app: &mut App, inputs: &MidiInputs) {
    inputs.settle();
    app.tick(Instant::now());
}

fn opens(stand_in: &StandIn) -> Vec<String> {
    stand_in
        .log()
        .into_iter()
        .filter(|l| l.starts_with("open ") || l.starts_with("close "))
        .collect()
}

fn chosen(id: &str, name: &str) -> Settings {
    let mut s = Settings::default();
    s.speech.cw.midi_input = id.into();
    s.speech.cw.midi_input_name = name.into();
    s
}

#[test]
fn keying_listens_through_the_inputs_it_was_given() {
    let (mut app, stand_in, inputs) =
        with_inputs(Settings::default(), vec![port("usb-1", "CTR2-MIDI")]);
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    assert_eq!(opens(&stand_in), vec!["open usb-1"]);
    assert_eq!(
        app.status_text(),
        "CW keying: listening to CTR2-MIDI.",
        "{:?}",
        stand_in.log()
    );
}

#[test]
fn keying_without_midi_inputs_starts_no_listener() {
    let mut app = editing(Settings::default());
    act(&mut app, ActionId::CwKeying);
    app.tick(Instant::now());
    assert!(app.cw_keying_active());
    let said = app.status_text();
    assert!(said.starts_with("CW keying on."), "{said}");
    assert!(!said.contains("listening"), "{said}");
    // A build without MIDI says so with "on"; one with it says nothing
    // about MIDI, since no listener was started.
    if cfg!(feature = "cw-midi") {
        assert!(!said.contains("MIDI"), "{said}");
    } else {
        assert!(said.contains("MIDI is not in this version"), "{said}");
    }
}

/// The must fix M1: "off" is no input's name. Keying opens nothing, lists
/// nothing, and says nothing about MIDI, in any letter case, even beside
/// an input whose name holds the word.
#[test]
fn midi_off_opens_nothing_in_any_letter_case() {
    for off in ["off", "OFF", " Off "] {
        let (mut app, stand_in, inputs, said) =
            with_inputs_said(chosen(off, ""), vec![port("usb-7", "Takeoff")]);
        act(&mut app, ActionId::CwKeying);
        settle(&mut app, &inputs);
        assert!(app.cw_keying_active());
        assert!(stand_in.log().is_empty(), "{off:?}: {:?}", stand_in.log());
        for t in texts(&said) {
            for word in [
                "Takeoff",
                "listening",
                "No MIDI inputs",
                "Cannot open",
                "not connected",
            ] {
                assert!(!t.contains(word), "{off:?}: {t:?}");
            }
        }
        assert_eq!(app.cw_keying_now(), "Control, brackets", "{off:?}");
        // Nothing keys from the input, which was never opened.
        assert!(!stand_in.send("usb-7", 0, &NOTE_ON_DIT));
        // The setting is kept as written.
        assert_eq!(app.settings().speech.cw.midi_input, off);
    }
}

#[test]
fn midi_off_is_no_choice_and_the_listings_read_it_as_automatic() {
    for off in ["off", "OFF", "  oFf "] {
        let cw = chosen(off, "Takeoff").speech.cw;
        assert_eq!(textweaver_app::cw_midi::keying_choice(&cw), None, "{off:?}");
        assert_eq!(
            textweaver_app::cw_midi::choice_from(&cw),
            MidiChoice::Automatic,
            "{off:?}"
        );
    }
    // A real name is a choice, for keying and the listings alike.
    let cw = chosen("usb-1", "Takeoff").speech.cw;
    let named = MidiChoice::Chosen {
        id: "usb-1".into(),
        name: "Takeoff".into(),
    };
    assert_eq!(
        textweaver_app::cw_midi::keying_choice(&cw),
        Some(named.clone())
    );
    assert_eq!(textweaver_app::cw_midi::choice_from(&cw), named);
    let cw = Settings::default().speech.cw;
    assert_eq!(
        textweaver_app::cw_midi::keying_choice(&cw),
        Some(MidiChoice::Automatic)
    );
}

#[test]
fn turning_midi_off_while_keying_ends_the_listener() {
    let (mut app, stand_in, inputs) =
        with_inputs(Settings::default(), vec![port("usb-1", "CTR2-MIDI")]);
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    assert!(stand_in.send("usb-1", 0, &NOTE_ON_DIT));
    settle(&mut app, &inputs);
    assert_eq!(closed(&app), [Input::Dit]);
    app.set_setting("speech.cw.midi_input", serde_json::json!("off"))
        .unwrap();
    settle(&mut app, &inputs);
    assert_eq!(opens(&stand_in), vec!["open usb-1", "close usb-1"]);
    assert!(closed(&app).is_empty());
    assert_eq!(app.cw_keying_now(), "Control, brackets");
}

/// A status still queued from a listener that has ended is never acted
/// on: stepping the row to a new input cannot save the old one.
#[test]
fn an_ended_listeners_status_is_dropped() {
    let (mut app, stand_in, inputs) = with_inputs(
        chosen("usb-a", "Input A"),
        vec![port("usb-a", "Input A"), port("usb-b", "Input B")],
    );
    act(&mut app, ActionId::CwKeying);
    // "Listening to Input A" is queued, and not yet taken by the app.
    inputs.settle();
    // Input B is slow to open: only the old listener's status is there.
    stand_in.block_open("usb-b");
    app.set_setting("speech.cw.midi_input", serde_json::json!("usb-b"))
        .unwrap();
    inputs.settle();
    app.tick(Instant::now());
    assert_eq!(app.settings().speech.cw.midi_input, "usb-b");
    assert_ne!(app.status_text(), "CW keying: listening to Input A.");
    stand_in.release_open("usb-b", Ok(()));
    inputs.settle();
    app.tick(Instant::now());
    assert_eq!(app.settings().speech.cw.midi_input, "usb-b");
    assert_eq!(app.settings().speech.cw.midi_input_name, "Input B");
    assert_eq!(app.status_text(), "CW keying: listening to Input B.");
    // Keying listens to B and nothing else.
    assert_eq!(stand_in.open_now(), ["usb-b"]);
}

#[test]
fn the_saved_input_follows_a_changed_identity() {
    let (mut app, _stand_in, inputs) = with_inputs(
        chosen("usb-1", "CTR2-MIDI"),
        vec![port("usb-9", "CTR2-MIDI")],
    );
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    assert_eq!(app.status_text(), "CW keying: listening to CTR2-MIDI.");
    assert_eq!(app.settings().speech.cw.midi_input, "usb-9");
    assert_eq!(app.settings().speech.cw.midi_input_name, "CTR2-MIDI");
}

#[test]
fn the_saved_input_follows_a_renamed_port() {
    let (mut app, _stand_in, inputs) = with_inputs(
        chosen("usb-1", "CTR2-MIDI"),
        vec![port("usb-1", "CTR2-MIDI Port 1")],
    );
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    assert_eq!(
        app.status_text(),
        "CW keying: listening to CTR2-MIDI Port 1."
    );
    assert_eq!(app.settings().speech.cw.midi_input, "usb-1");
    assert_eq!(app.settings().speech.cw.midi_input_name, "CTR2-MIDI Port 1");
}

#[test]
fn saving_the_found_input_does_not_restart_the_listener() {
    let (mut app, stand_in, inputs) = with_inputs(
        chosen("usb-1", "CTR2-MIDI"),
        vec![port("usb-9", "CTR2-MIDI")],
    );
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    assert_eq!(app.settings().speech.cw.midi_input, "usb-9");
    settle(&mut app, &inputs);
    let wpm = app.settings().speech.cw.wpm;
    app.set_setting("speech.cw.wpm", serde_json::json!(wpm + 5))
        .unwrap();
    settle(&mut app, &inputs);
    assert_eq!(opens(&stand_in), vec!["open usb-9"]);
    assert!(app.cw_keying_active());
}

#[test]
fn a_new_choice_ends_the_old_listener_first() {
    let (mut app, stand_in, inputs) = with_inputs(
        chosen("usb-a", "Input A"),
        vec![port("usb-a", "Input A"), port("usb-b", "Input B")],
    );
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    assert_eq!(app.status_text(), "CW keying: listening to Input A.");
    app.set_setting("speech.cw.midi_input", serde_json::json!("usb-b"))
        .unwrap();
    settle(&mut app, &inputs);
    assert_eq!(
        opens(&stand_in),
        vec!["open usb-a", "close usb-a", "open usb-b"]
    );
    assert_eq!(app.settings().speech.cw.midi_input_name, "Input B");
    assert_eq!(
        app.status_text(),
        "CW keying: listening to Input B.",
        "no warning was said"
    );
}

#[test]
fn each_midi_input_is_its_own_source_and_goes_with_left() {
    let (mut app, stand_in, inputs) = with_inputs(
        Settings::default(),
        vec![port("usb-1", "CTR2-MIDI"), port("usb-2", "Vail adapter")],
    );
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    // Both are open, in either order.
    let mut opened = opens(&stand_in);
    opened.sort();
    assert_eq!(opened, ["open usb-1", "open usb-2"]);
    assert!(stand_in.send("usb-1", 0, &NOTE_ON_DIT));
    assert!(stand_in.send("usb-2", 0, &NOTE_ON_DIT));
    settle(&mut app, &inputs);
    assert_eq!(closed(&app), [Input::Dit]);
    // One lets go: the other still holds the dit.
    assert!(stand_in.send("usb-1", 1000, &NOTE_OFF_DIT));
    settle(&mut app, &inputs);
    assert_eq!(closed(&app), [Input::Dit]);
    // The other leaves the list, its note-off never sent: the dit opens.
    stand_in.set_ports(vec![port("usb-1", "CTR2-MIDI")]);
    inputs.tick();
    settle(&mut app, &inputs);
    assert!(closed(&app).is_empty());
}

#[test]
fn a_midi_note_change_while_held_releases() {
    let (mut app, stand_in, inputs) =
        with_inputs(Settings::default(), vec![port("usb-1", "CTR2-MIDI")]);
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    assert!(stand_in.send("usb-1", 0, &NOTE_ON_DIT));
    settle(&mut app, &inputs);
    assert_eq!(closed(&app), [Input::Dit]);
    app.set_setting("speech.cw.dit_note", serde_json::json!(25))
        .unwrap();
    assert!(closed(&app).is_empty());
    // The old note's off changes nothing; the new note keys.
    assert!(stand_in.send("usb-1", 1000, &NOTE_OFF_DIT));
    settle(&mut app, &inputs);
    assert!(closed(&app).is_empty());
    assert!(stand_in.send("usb-1", 2000, &[0x90, 25, 100]));
    settle(&mut app, &inputs);
    assert_eq!(closed(&app), [Input::Dit]);
}

#[test]
fn a_new_midi_choice_drops_the_old_sources() {
    let (mut app, stand_in, inputs) = with_inputs(
        chosen("usb-a", "Input A"),
        vec![port("usb-a", "Input A"), port("usb-b", "Input B")],
    );
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    assert!(stand_in.send("usb-a", 0, &NOTE_ON_DIT));
    settle(&mut app, &inputs);
    assert_eq!(closed(&app), [Input::Dit]);
    app.set_setting("speech.cw.midi_input", serde_json::json!("usb-b"))
        .unwrap();
    settle(&mut app, &inputs);
    assert!(closed(&app).is_empty());
}

#[test]
fn a_midi_hold_outlasts_the_key_limit() {
    let (mut app, stand_in, inputs, said) =
        with_inputs_said(Settings::default(), vec![port("usb-1", "CTR2-MIDI")]);
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    assert!(stand_in.send("usb-1", 0, &NOTE_ON_DIT));
    inputs.settle();
    let t0 = stand_in.now();
    app.tick(t0);
    assert_eq!(closed(&app), [Input::Dit]);
    app.tick(t0 + ms(11_000));
    assert_eq!(closed(&app), [Input::Dit], "a MIDI key may hold 60 seconds");
    assert!(
        !texts(&said).iter().any(|t| t.contains("stopped: held")),
        "{:?}",
        texts(&said)
    );
    app.tick(t0 + ms(61_000));
    assert!(closed(&app).is_empty());
    let log = log_of(&said);
    assert!(
        log.iter()
            .any(|(t, p)| t == "MIDI key stopped: held 60 seconds." && *p == Priority::Assertive),
        "{log:?}"
    );
}

/// Each of the sidetone's statuses is said with its message, a warning
/// for all but "back", and keying goes on: a letter keyed after them is
/// typed.
#[test]
fn a_sidetone_status_is_said_and_keying_goes_on() {
    use textweaver_app::engines::cw::SidetoneStatus;
    let (mut app, said) = rig(straight(), true, Some(CwFrontend::app()));
    act(&mut app, ActionId::CwKeying);
    assert!(app.cw_keying_active());
    let cases = [
        (
            SidetoneStatus::Restarted,
            "Sidetone restarted: device changed.",
            true,
        ),
        (
            SidetoneStatus::Silent { seconds: 30 },
            "Sidetone silent: sound device not ready. Keying still types. Trying for 30 seconds.",
            true,
        ),
        (SidetoneStatus::Back, "Sidetone back.", false),
        (
            SidetoneStatus::GaveUp { seconds: 30 },
            "Sidetone off: sound device not ready in 30 seconds. Keying still types. Turn keying off and on to try again.",
            true,
        ),
    ];
    let mut now = Instant::now();
    for (status, words, warning) in cases {
        app.cw_sidetone_report(status);
        now += ms(100);
        app.tick(now);
        let log = log_of(&said);
        let last = log.last().cloned();
        let (text, priority) = last.unwrap_or_default();
        // Fluent marks each value with isolation marks; compare without.
        let text: String = text
            .chars()
            .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
            .collect();
        assert_eq!(text, words);
        assert_eq!(priority == Priority::Assertive, warning, "{status:?}");
        assert!(app.cw_keying_active(), "keying goes on after {status:?}");
    }
    let end = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.-", now + ms(1000));
    decode_after(&mut app, end);
    assert!(text(&app).starts_with('k'), "{:?}", text(&app));
    assert!(app.cw_keying_active());
}

/// A status that arrives after keying turned off is not said; and with
/// no sidetone started (the tests' speech has no audio device), nothing
/// about a sidetone is ever said.
#[test]
fn no_sidetone_status_after_keying_is_off() {
    use textweaver_app::engines::cw::SidetoneStatus;
    let (mut app, said) = rig(straight(), true, Some(CwFrontend::app()));
    act(&mut app, ActionId::CwKeying);
    let end = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.-", Instant::now());
    decode_after(&mut app, end);
    assert!(
        !texts(&said).iter().any(|t| t.starts_with("Sidetone")),
        "{:?}",
        texts(&said)
    );
    app.cw_sidetone_report(SidetoneStatus::Silent { seconds: 30 });
    act(&mut app, ActionId::CwKeying);
    assert!(!app.cw_keying_active());
    app.tick(end + ms(5000));
    app.cw_sidetone_report(SidetoneStatus::Back);
    app.tick(end + ms(6000));
    assert!(
        !texts(&said).iter().any(|t| t.starts_with("Sidetone")),
        "{:?}",
        texts(&said)
    );
}

/// The low delay switch is the row right after the sidetone's pitch, on
/// by default.
#[test]
fn the_low_delay_row_follows_the_sidetone_pitch() {
    let app = editing(Settings::default());
    let schema = app.settings_schema();
    let paths: Vec<&str> = schema.settings.iter().map(|s| s.path.as_str()).collect();
    let at = paths
        .iter()
        .position(|p| *p == "speech.cw.sidetone_hz")
        .unwrap();
    assert_eq!(paths[at + 1], "speech.cw.sidetone_low_delay");
    assert!(app.settings().speech.cw.sidetone_low_delay);
}

/// Beta 7 (B1): "CW keying slower" and "CW keying faster" step the keying
/// speed by one, say it, leave "same as character speed" from the
/// character speed in effect, and stop at the ends with words that say
/// so.
#[test]
fn the_keying_speed_steps_and_says_its_ends() {
    let (mut app, said) = plain(Settings::default(), false);
    assert_eq!(app.settings().speech.cw.keying_speed(), 12);
    act(&mut app, ActionId::CwKeyingFaster);
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(13));
    assert!(said_any(&said, "Keying speed 13."), "{:?}", texts(&said));
    act(&mut app, ActionId::CwKeyingSlower);
    act(&mut app, ActionId::CwKeyingSlower);
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(11));
    // Same as character speed: the step starts from it and leaves
    // "same"; the character speed is not touched.
    let mut s = Settings::default();
    s.speech.cw.keying_wpm = CwOrSame::Same;
    s.speech.cw.wpm = 25;
    let (mut app, said) = plain(s, false);
    act(&mut app, ActionId::CwKeyingSlower);
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(24));
    assert_eq!(app.settings().speech.cw.wpm, 25);
    assert!(said_any(&said, "Keying speed 24."), "{:?}", texts(&said));
    let mut s = Settings::default();
    s.speech.cw.keying_wpm = CwOrSame::Same;
    s.speech.cw.wpm = 25;
    let (mut app, _said) = plain(s, false);
    act(&mut app, ActionId::CwKeyingFaster);
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(26));
    // The ends.
    let mut s = Settings::default();
    s.speech.cw.keying_wpm = CwOrSame::Own(5);
    let (mut app, said) = plain(s, false);
    act(&mut app, ActionId::CwKeyingSlower);
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(5));
    assert!(
        said_any(&said, "Keying speed 5, the slowest."),
        "{:?}",
        texts(&said)
    );
    let mut s = Settings::default();
    s.speech.cw.keying_wpm = CwOrSame::Own(60);
    let (mut app, said) = plain(s, false);
    act(&mut app, ActionId::CwKeyingFaster);
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(60));
    assert!(
        said_any(&said, "Keying speed 60, the fastest."),
        "{:?}",
        texts(&said)
    );
}

/// Tones that start from `from` up to `to`, looked at every 5 ms.
fn tones_started(app: &mut App, from: Instant, to: Instant) -> usize {
    let mut at = from;
    let mut was = app.cw_key_state().unwrap().tone_on;
    let mut started = 0;
    while at < to {
        at += ms(5);
        app.tick(at);
        let on = app.cw_key_state().unwrap().tone_on;
        if on && !was {
            started += 1;
        }
        was = on;
    }
    started
}

/// Beta 7 (B1, B5): a step while keying reaches the keyer at once, and a
/// paddle held across it keeps keying: the held dit paddle sends dits
/// faster after the step than before.
#[test]
fn a_speed_step_reaches_the_running_keyer() {
    let mut app = editing(at_20());
    act(&mut app, ActionId::CwKeying);
    let t0 = Instant::now();
    key(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Press, t0);
    // At 20 words per minute a dit and its space take 120 ms. Each count
    // ends 30 ms into a dit, never on the start of one: a start exactly at
    // a count's end fell on either side by rounding in the clock's sums.
    let before = tones_started(&mut app, t0, t0 + ms(630));
    assert!((4..=6).contains(&before), "{before}");
    for _ in 0..10 {
        act(&mut app, ActionId::CwKeyingFaster);
    }
    assert_eq!(app.settings().speech.cw.keying_speed(), 30);
    assert_eq!(closed(&app), [Input::Dit]);
    // At 30, 80 ms: more dits in the same time, the paddle still held.
    let after = tones_started(&mut app, t0 + ms(630), t0 + ms(1230));
    assert!(after >= 7, "{before} then {after}");
    assert_eq!(closed(&app), [Input::Dit]);
    key(
        &mut app,
        KeyName::CONTROL_LEFT,
        KeyPhase::Release,
        t0 + ms(1230),
    );
    assert!(closed(&app).is_empty());
}

/// The step above, with the test's times behind the real clock, as they
/// are when a loaded machine runs the test slowly: the step comes with no
/// time of its own, and must not move the stepped keying clock past the
/// test's times, or the tones between would be skipped unseen. (It read
/// the real clock, and this failed every time, "5 then 0".) The counts
/// end mid-dit, as above.
#[test]
fn a_speed_step_keeps_the_stepped_clock() {
    let mut app = editing(at_20());
    act(&mut app, ActionId::CwKeying);
    // Two seconds ago: the real clock is far past every time given.
    let t0 = Instant::now()
        .checked_sub(ms(2000))
        .expect("a clock two seconds old");
    key(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Press, t0);
    let before = tones_started(&mut app, t0, t0 + ms(630));
    assert!((4..=6).contains(&before), "{before}");
    for _ in 0..10 {
        act(&mut app, ActionId::CwKeyingFaster);
    }
    assert_eq!(app.settings().speech.cw.keying_speed(), 30);
    let after = tones_started(&mut app, t0 + ms(630), t0 + ms(1230));
    assert!(after >= 7, "{before} then {after}");
    // And back down: slower steps keep the clock too.
    for _ in 0..10 {
        act(&mut app, ActionId::CwKeyingSlower);
    }
    assert_eq!(app.settings().speech.cw.keying_speed(), 20);
    let slow = tones_started(&mut app, t0 + ms(1230), t0 + ms(1830));
    assert!((4..=6).contains(&slow), "{after} then {slow}");
    key(
        &mut app,
        KeyName::CONTROL_LEFT,
        KeyPhase::Release,
        t0 + ms(1830),
    );
    assert!(closed(&app).is_empty());
}

/// Beta 7 (D8): the sidetone level is "same as CW tone level" until a
/// number is set, and says its value in words first; D10: "same as
/// character speed" says the paddle speed then follows the straight key
/// while the speed comes from it.
#[test]
fn setting_notes_say_what_changed_beside() {
    let (mut app, _said) = plain(Settings::default(), false);
    assert_eq!(app.settings().speech.cw.sidetone_level, CwOrSame::Same);
    let note = app
        .set_setting("speech.cw.sidetone_level", serde_json::json!(40))
        .unwrap();
    assert_eq!(app.settings().speech.cw.sidetone_level, CwOrSame::Own(40));
    assert!(note.contains("40 percent"), "{note}");
    let note = app
        .set_setting("speech.cw.sidetone_level", serde_json::json!("same"))
        .unwrap();
    assert!(note.contains("same as CW tone level"), "{note}");
    assert_eq!(app.settings().speech.cw.sidetone_level, CwOrSame::Same);
    app.set_setting("speech.cw.keying_speed_from_hand", serde_json::json!(true))
        .unwrap();
    let note = app
        .set_setting("speech.cw.keying_wpm", serde_json::json!("same"))
        .unwrap();
    assert!(note.contains("same as character speed"), "{note}");
    assert!(
        note.contains("Straight key then sets paddle speed."),
        "{note}"
    );
    // The speed keying starts at is the character speed.
    let cw = &app.settings().speech.cw;
    assert_eq!(cw.keying_speed(), cw.wpm);
}

/// Beta 7 (D9): with settings per key on, a change is saved for the key
/// in use; off, nothing is saved.
#[test]
fn settings_per_key_save_for_the_key_in_use() {
    let (mut app, _said) = plain(Settings::default(), false);
    app.set_setting("speech.cw.keyer_weight", serde_json::json!(60))
        .unwrap();
    assert!(app.settings().speech.cw.profiles.is_empty());
    app.set_setting("speech.cw.profile_per_input", serde_json::json!(true))
        .unwrap();
    app.set_setting("speech.cw.keyer_weight", serde_json::json!(70))
        .unwrap();
    let profiles = &app.settings().speech.cw.profiles;
    assert_eq!(profiles.len(), 1, "{profiles:?}");
    let (key, saved) = profiles.iter().next().unwrap();
    assert_eq!(key, "keys");
    assert_eq!(saved.keyer_weight, 70);
}

/// Settings per key on, with the keyboard keys' settings saved at
/// `keys_wpm` and, when given, a MIDI adapter's at `midi_wpm`.
fn per_key(keys_wpm: u16, midi_wpm: Option<u16>) -> Settings {
    let mut s = Settings::default();
    s.speech.cw.profile_per_input = true;
    s.speech.cw.keying_wpm = CwOrSame::Own(keys_wpm);
    let keys = s.speech.cw.key_profile();
    s.speech.cw.profiles.insert("keys".into(), keys);
    if let Some(wpm) = midi_wpm {
        let mut m = s.clone();
        m.speech.cw.keying_wpm = CwOrSame::Own(wpm);
        let midi = m.speech.cw.key_profile();
        s.speech.cw.profiles.insert("midi-ctr2-midi".into(), midi);
    }
    s
}

fn saved_wpm(app: &App, key: &str) -> CwOrSame<u16> {
    app.settings().speech.cw.profiles[key].keying_wpm
}

/// The review's must-fix 1: the first change of a session (a fresh app
/// on a saved file) is kept and saved for the key in use, by a settings
/// row and by the command alike.
#[test]
fn settings_per_key_keep_the_first_change_of_a_session() {
    let (mut app, _said) = plain(per_key(12, None), false);
    app.set_setting("speech.cw.keying_wpm", serde_json::json!(15))
        .unwrap();
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(15));
    assert_eq!(saved_wpm(&app, "keys"), CwOrSame::Own(15));
    let (mut app, said) = plain(per_key(12, None), false);
    act(&mut app, ActionId::CwKeyingFaster);
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(13));
    assert_eq!(saved_wpm(&app, "keys"), CwOrSame::Own(13));
    assert!(said_any(&said, "Keying speed 13."), "{:?}", texts(&said));
}

/// The review's must-fix 1: with the MIDI input on automatic, a change
/// made while keying is off is kept for the adapter, and keying on again
/// with the same adapter recalls nothing.
#[test]
fn settings_per_key_keep_a_change_across_keying_off_and_on() {
    let (mut app, _stand_in, inputs) =
        with_inputs(per_key(12, None), vec![port("usb-1", "CTR2-MIDI")]);
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    act(&mut app, ActionId::CwKeying);
    assert!(!app.cw_keying_active());
    app.set_setting("speech.cw.keying_wpm", serde_json::json!(15))
        .unwrap();
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(15));
    assert_eq!(saved_wpm(&app, "midi-ctr2-midi"), CwOrSame::Own(15));
    assert_eq!(saved_wpm(&app, "keys"), CwOrSame::Own(12));
    act(&mut app, ActionId::CwKeying);
    settle(&mut app, &inputs);
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(15));
}

/// The review's must-fix 1: a real change of input recalls that input's
/// settings, said with its name first, and the input leaving brings back
/// the keyboard keys' settings.
#[test]
fn settings_per_key_recall_on_a_real_change_of_input() {
    let (mut app, stand_in, inputs, said) =
        with_inputs_said(per_key(12, Some(25)), vec![port("usb-1", "CTR2-MIDI")]);
    act(&mut app, ActionId::CwKeying);
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(12));
    settle(&mut app, &inputs);
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(25));
    assert!(said_any(&said, "25 words per minute"), "{:?}", texts(&said));
    stand_in.set_ports(Vec::new());
    inputs.tick();
    settle(&mut app, &inputs);
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(12));
}

/// An app keying iambic paddles on Z and X with a straight key on Space,
/// at a keying speed of 12, the paddles' speed following the straight key.
fn from_hand() -> (App, Said) {
    let mut s = Settings::default();
    s.speech.cw.keys_preset = CwKeys::Custom;
    s.speech.cw.keys_dit = "KeyZ".into();
    s.speech.cw.keys_dah = "KeyX".into();
    s.speech.cw.keys_straight = "Space".into();
    s.speech.cw.keying_speed_from_hand = true;
    rig(s, true, Some(CwFrontend::app()))
}

/// Keys `n` dits on Space at `unit` milliseconds from `at`, then a pass
/// a little after; returns the end.
fn hand_dits(app: &mut App, n: usize, unit: u64, mut at: Instant) -> Instant {
    let space = KeyName::parse("Space").unwrap();
    for _ in 0..n {
        key(app, space, KeyPhase::Press, at);
        at += ms(unit);
        key(app, space, KeyPhase::Release, at);
        at += ms(unit);
    }
    app.tick(at + ms(100));
    at + ms(100)
}

/// The keying speed row's value, in words per minute.
fn shown_wpm(app: &App) -> u64 {
    app.setting_value("speech.cw.keying_wpm")
        .and_then(|v| v.as_u64())
        .unwrap()
}

/// The review's must-fix 2: while a speed taken from the hand is in
/// effect, the row says it; the command steps from it, says the speed in
/// effect, and the reader's choice is kept when keying turns off.
#[test]
fn the_readers_command_wins_over_the_hand() {
    let (mut app, said) = from_hand();
    act(&mut app, ActionId::CwKeying);
    let end = hand_dits(&mut app, 10, 60, Instant::now());
    let hand = shown_wpm(&app);
    assert!((18..=22).contains(&hand), "{hand}");
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(12));
    act(&mut app, ActionId::CwKeyingSlower);
    let chosen = u16::try_from(hand - 1).unwrap();
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(chosen));
    assert_eq!(shown_wpm(&app), hand - 1);
    let line = format!("Keying speed {chosen}.");
    assert!(said_any(&said, &line), "{:?}", texts(&said));
    // A few more tones at the hand's old speed do not take it back.
    hand_dits(&mut app, 5, 60, end + ms(6000));
    assert_eq!(shown_wpm(&app), hand - 1);
    act(&mut app, ActionId::CwKeying);
    assert!(!app.cw_keying_active());
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(chosen));
}

/// The review's must-fix 2, the other way: the row's change is the
/// reader's choice too, and a speed the hand keys after it is the one
/// saved when keying turns off.
#[test]
fn the_hand_moving_after_the_readers_choice_is_saved() {
    let (mut app, _said) = from_hand();
    act(&mut app, ActionId::CwKeying);
    let end = hand_dits(&mut app, 10, 60, Instant::now());
    app.set_setting("speech.cw.keying_wpm", serde_json::json!(15))
        .unwrap();
    assert_eq!(shown_wpm(&app), 15);
    // The hand keys on, at 30 words per minute: the straight key's
    // estimate moves toward it, past the reader's 15.
    hand_dits(&mut app, 12, 40, end + ms(6000));
    let hand = shown_wpm(&app);
    assert!((17..=33).contains(&hand), "{hand}");
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(15));
    act(&mut app, ActionId::CwKeying);
    let hand = u16::try_from(hand).unwrap();
    assert_eq!(app.settings().speech.cw.keying_wpm, CwOrSame::Own(hand));
}
