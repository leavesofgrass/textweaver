//! CW keying: Morse code from a key adapter typed at the cursor in edit
//! mode. The keyboard adapters' keys are given with their times, so the
//! keyer and the decoder see exact timing; the test waits only for the
//! keying thread's clock to pass the last silence. The speech double has
//! no audio device, so no sidetone is started: nothing is played.

use std::sync::Arc;
use std::time::{Duration, Instant};

use textweaver_app::cw_midi::{MidiInputs, MidiPort, StandIn};
use textweaver_app::formats::{LoadOptions, Registry, Source};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{CwKeyer, DocKey, Settings};
use textweaver_app::testing::recording_service;
use textweaver_app::{App, AppConfig, Command, CwAdapterKey};

fn editing(settings: Settings) -> App {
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
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "test-recording".into(),
        settings,
        ..AppConfig::for_tests()
    });
    app.open_document(doc, DocKey::untitled(1), "T".into());
    app.dispatch(Command::Action(ActionId::ToggleEditMode));
    assert!(app.is_editing());
    app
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

/// Ticks until the editor's text starts with `want`: keying types at the
/// caret, which edit mode puts at the start (at most ten seconds).
fn wait_for(app: &mut App, want: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !text(app).starts_with(want) {
        assert!(Instant::now() < deadline, "got {:?}", text(app));
        app.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// One unit at 20 words per minute, in milliseconds.
const U: u64 = 60;

/// How far ahead of the clock a test's keying starts, in milliseconds:
/// every contact is queued before the keying thread's clock reaches the
/// first, even on a busy machine.
const LEAD: u64 = 400;

/// Keys `code` (dots and dashes) by hand on `key` from `at`, with exact
/// spacing; returns the end of the last element.
fn hand_key(app: &mut App, key: CwAdapterKey, code: &str, mut at: Instant) -> Instant {
    for (i, e) in code.chars().enumerate() {
        if i > 0 {
            at += Duration::from_millis(U);
        }
        assert!(app.cw_adapter_key_at(key, true, at));
        at += Duration::from_millis(if e == '-' { 3 * U } else { U });
        assert!(app.cw_adapter_key_at(key, false, at));
    }
    at
}

fn straight() -> Settings {
    let mut s = Settings::default();
    s.speech.cw.keyer = CwKeyer::Straight;
    s
}

#[test]
fn keying_needs_edit_mode_and_is_a_toggle() {
    let mut app = editing(Settings::default());
    act(&mut app, ActionId::ToggleEditMode);
    assert!(!app.is_editing());
    act(&mut app, ActionId::CwKeying);
    assert!(!app.cw_keying_active());
    assert!(
        app.status_text()
            .starts_with("CW keying types in edit mode."),
        "{}",
        app.status_text()
    );
    // Not keying: the adapter keys are ordinary keys.
    assert!(!app.cw_adapter_key(CwAdapterKey::LeftBracket, true));
    act(&mut app, ActionId::ToggleEditMode);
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
}

#[test]
fn a_straight_key_types_words_with_spaces() {
    let mut app = editing(straight());
    act(&mut app, ActionId::CwKeying);
    let ms = Duration::from_millis;
    let start = Instant::now() + ms(LEAD);
    // C, Q, a word gap, then D, E.
    let mut at = hand_key(&mut app, CwAdapterKey::LeftControl, "-.-.", start);
    at = hand_key(&mut app, CwAdapterKey::LeftControl, "--.-", at + ms(3 * U));
    at = hand_key(&mut app, CwAdapterKey::RightBracket, "-..", at + ms(7 * U));
    hand_key(&mut app, CwAdapterKey::RightBracket, ".", at + ms(3 * U));
    wait_for(&mut app, "cq de ");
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
    let mut app = editing(Settings::default());
    act(&mut app, ActionId::CwKeying);
    let ms = Duration::from_millis;
    let t0 = Instant::now() + ms(LEAD);
    // Squeeze, dit first; both released during the dah (units 2 to 5):
    // di-dah-dit, an R, in mode B.
    app.cw_adapter_key_at(CwAdapterKey::LeftControl, true, t0);
    app.cw_adapter_key_at(CwAdapterKey::RightControl, true, t0 + ms(10));
    // A repeat of a held key is ignored.
    app.cw_adapter_key_at(CwAdapterKey::RightControl, true, t0 + ms(20));
    app.cw_adapter_key_at(CwAdapterKey::LeftControl, false, t0 + ms(3 * U));
    app.cw_adapter_key_at(CwAdapterKey::RightControl, false, t0 + ms(3 * U));
    wait_for(&mut app, "r ");
}

#[test]
fn paddles_swap_and_prosigns_have_their_text_forms() {
    let mut s = Settings::default();
    s.speech.cw.keyer = CwKeyer::IambicA;
    s.speech.cw.swap_paddles = true;
    let mut app = editing(s);
    act(&mut app, ActionId::CwKeying);
    let ms = Duration::from_millis;
    let t0 = Instant::now() + ms(LEAD);
    // Swapped: `]` is dit. A tap gives one element: E.
    app.cw_adapter_key_at(CwAdapterKey::RightBracket, true, t0);
    app.cw_adapter_key_at(CwAdapterKey::RightBracket, false, t0 + ms(U / 2));
    wait_for(&mut app, "e ");
    act(&mut app, ActionId::CwKeying);
    // AR in straight keying: typed as <AR>.
    let mut app = editing(straight());
    act(&mut app, ActionId::CwKeying);
    hand_key(
        &mut app,
        CwAdapterKey::LeftControl,
        ".-.-.",
        Instant::now() + ms(LEAD),
    );
    wait_for(&mut app, "<AR> ");
}

#[test]
fn the_error_sign_erases_the_word_keyed() {
    let mut app = editing(straight());
    act(&mut app, ActionId::CwKeying);
    let ms = Duration::from_millis;
    let mut at = hand_key(
        &mut app,
        CwAdapterKey::LeftControl,
        "-",
        Instant::now() + ms(LEAD),
    );
    at = hand_key(&mut app, CwAdapterKey::LeftControl, "--", at + ms(3 * U));
    hand_key(&mut app, CwAdapterKey::LeftControl, "....", at + ms(7 * U));
    wait_for(&mut app, "tm h");
    hand_key(
        &mut app,
        CwAdapterKey::LeftControl,
        "........",
        Instant::now() + ms(LEAD),
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    while text(&app) != "tm Log:\n" {
        assert!(Instant::now() < deadline, "got {:?}", text(&app));
        app.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        app.status_text().starts_with("CW: tm"),
        "{}",
        app.status_text()
    );
}

#[test]
fn leaving_edit_mode_ends_keying() {
    let mut app = editing(Settings::default());
    act(&mut app, ActionId::CwKeying);
    assert!(app.cw_keying_active());
    act(&mut app, ActionId::ToggleEditMode);
    if !app.is_editing() {
        app.tick(Instant::now());
        assert!(!app.cw_keying_active());
    }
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
    let ms = Duration::from_millis;
    hand_key(
        &mut app,
        CwAdapterKey::LeftControl,
        "-.-",
        Instant::now() + ms(LEAD),
    );
    wait_for(&mut app, "k");
}

// MIDI inputs: each test gives the app a stand-in, run by hand, so no
// device of this machine is listed or opened and no real time is waited.

fn port(id: &str, name: &str) -> MidiPort {
    MidiPort {
        id: id.into(),
        name: name.into(),
    }
}

/// An app in edit mode over `inputs`, with `ports` listed.
fn with_inputs(settings: Settings, ports: Vec<MidiPort>) -> (App, StandIn, Arc<MidiInputs>) {
    let stand_in = StandIn::new();
    stand_in.set_ports(ports);
    let inputs = MidiInputs::by_hand(stand_in.clone());
    let mut app = editing(settings);
    app.set_midi_inputs(Some(Arc::clone(&inputs)));
    (app, stand_in, inputs)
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
