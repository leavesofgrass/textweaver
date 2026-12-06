//! The MIDI input row of the settings: its list, its prompt, what a change
//! saves, and when the list is read. Every list here is fixed or a reading
//! the test holds, so no device of this computer is ever listed.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::app::{App, AppConfig};
use crate::cw_midi::MidiPort;
use crate::device_lists::{DEVICE_LIST_LIMIT, DeviceList};
use crate::settings_schema::{Choice, SettingKind};

fn port(id: &str, name: &str) -> MidiPort {
    MidiPort {
        id: id.into(),
        name: name.into(),
    }
}

fn app_with(ports: Vec<MidiPort>) -> App {
    let mut app = App::new(AppConfig::for_tests());
    app.set_device_lists(ports);
    app
}

/// The row's choices: value and label.
fn rows(app: &App) -> Vec<(String, String)> {
    let schema = app.settings_schema();
    let s = schema.get("speech.cw.midi_input").unwrap();
    let SettingKind::Choice { choices, open } = &s.kind else {
        panic!("not a choice: {:?}", s.kind);
    };
    assert!(*open, "an open choice: a name may be typed");
    choices
        .iter()
        .map(|c: &Choice| (c.value.as_str().unwrap_or("").to_owned(), c.label.clone()))
        .collect()
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_owned(), b.to_owned())
}

type Reading = Result<Vec<MidiPort>, String>;
type Counted = (DeviceList<MidiPort>, Sender<Reading>, Arc<AtomicUsize>);

/// A reading that waits for the test and counts its calls.
fn counted() -> Counted {
    let (tx, rx) = channel::<Reading>();
    let rx = Arc::new(Mutex::new(rx));
    let calls = Arc::new(AtomicUsize::new(0));
    let c = Arc::clone(&calls);
    let list = DeviceList::new(move || {
        c.fetch_add(1, Ordering::SeqCst);
        let rx: &Mutex<Receiver<_>> = &rx;
        rx.lock()
            .unwrap()
            .recv()
            .unwrap_or_else(|_| Err("closed".into()))
    });
    (list, tx, calls)
}

#[test]
fn the_midi_input_row_lists_the_inputs() {
    let app = app_with(vec![port("usb-2", "Volt 4"), port("usb-1", "CTR2-MIDI")]);
    assert_eq!(
        rows(&app),
        vec![
            pair("", "automatic"),
            pair("usb-1", "CTR2-MIDI"),
            pair("usb-2", "Volt 4"),
        ]
    );
    // Two inputs with one name are numbered.
    let app = app_with(vec![port("b", "CTR2-MIDI"), port("a", "CTR2-MIDI")]);
    let r = rows(&app);
    assert_eq!(r.len(), 3, "{r:?}");
    assert_eq!(r[1].0, "a");
    assert_eq!(r[2].0, "b");
    assert!(r[1].1.starts_with("CTR2-MIDI"), "{r:?}");
    assert_ne!(r[1].1, r[2].1, "told apart: {r:?}");
}

#[test]
fn a_saved_input_that_is_not_listed_reads_not_connected_first() {
    let mut app = app_with(vec![port("usb-2", "Volt 4")]);
    app.settings.speech.cw.midi_input = "usb-1".into();
    app.settings.speech.cw.midi_input_name = "CTR2-MIDI".into();
    let r = rows(&app);
    let saved = r.iter().find(|(v, _)| v == "usb-1").expect("listed");
    assert!(
        saved.1.starts_with("not connected"),
        "the meaning first: {saved:?}"
    );
    assert!(saved.1.contains("CTR2-MIDI"), "{saved:?}");
}

#[test]
fn inputs_with_no_identity_are_one_row() {
    let app = app_with(vec![
        port("name#1:Tiny MIDI", "Tiny MIDI"),
        port("name#2:Tiny MIDI", "Tiny MIDI"),
    ]);
    assert_eq!(
        rows(&app),
        vec![pair("", "automatic"), pair("name:Tiny MIDI", "Tiny MIDI")]
    );
}

#[test]
fn choosing_an_input_saves_its_name() {
    let mut app = app_with(vec![port("usb-1", "CTR2-MIDI")]);
    app.set_setting("speech.cw.midi_input", Value::from("usb-1"))
        .unwrap();
    assert_eq!(app.settings.speech.cw.midi_input, "usb-1");
    assert_eq!(app.settings.speech.cw.midi_input_name, "CTR2-MIDI");
    // Automatic forgets the name.
    app.set_setting("speech.cw.midi_input", Value::from(""))
        .unwrap();
    assert_eq!(app.settings.speech.cw.midi_input, "");
    assert_eq!(app.settings.speech.cw.midi_input_name, "");
}

#[test]
fn typing_a_name_saves_the_identity() {
    let mut app = app_with(vec![port("usb-1", "CTR2-MIDI"), port("usb-2", "Volt 4")]);
    app.set_setting("speech.cw.midi_input", Value::from("ctr2"))
        .unwrap();
    assert_eq!(app.settings.speech.cw.midi_input, "usb-1");
    assert_eq!(app.settings.speech.cw.midi_input_name, "CTR2-MIDI");
}

#[test]
fn the_prompt_starts_with_the_name() {
    let mut app = app_with(vec![port("usb-1", "CTR2-MIDI")]);
    app.set_setting("speech.cw.midi_input", Value::from("usb-1"))
        .unwrap();
    let schema = app.settings_schema();
    let s = schema.get("speech.cw.midi_input").unwrap().clone();
    let now = Value::from("usb-1");
    assert_eq!(app.setting_edit_text(&s, &now), "CTR2-MIDI");
    // Not connected: the saved name, still not the identity.
    app.set_device_lists(Vec::new());
    assert_eq!(app.setting_edit_text(&s, &now), "CTR2-MIDI");
}

#[test]
fn opening_the_settings_screen_asks_for_one_reading() {
    let mut app = App::new(AppConfig::for_tests());
    let (waker, woken) = crate::wake::channel_waker();
    app.set_waker(Some(waker));
    let (list, go, calls) = counted();
    app.device_lists.midi = list;
    app.open_settings_screen();
    go.send(Ok(vec![port("usb-1", "CTR2-MIDI")])).unwrap();
    // The reading rings the waker when it has ended: wait on that, not
    // on time.
    woken.recv().unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    // The screen takes the list on the next tick: the input is a row.
    app.tick(Instant::now());
    assert!(
        rows(&app).contains(&pair("usb-1", "CTR2-MIDI")),
        "{:?}",
        rows(&app)
    );
}

#[test]
fn changing_another_setting_asks_for_none() {
    let mut app = App::new(AppConfig::for_tests());
    let (list, _go, _calls) = counted();
    app.device_lists.midi = list;
    app.set_setting("speech.cw.sidetone_hz", Value::from(700))
        .unwrap();
    // A reading asked for is under way at once, on this thread's word: a
    // wrong refresh would show here, whether or not its thread has run.
    assert_eq!(
        app.device_lists.midi.state(Instant::now()),
        crate::device_lists::ListRead::NotAsked
    );
}

/// A saved input reads as its name until a list was read: it may well be
/// connected, and "not connected" would be false.
#[test]
fn a_saved_input_reads_its_name_before_any_list() {
    let mut app = App::new(AppConfig::for_tests());
    app.settings.speech.cw.midi_input = "usb-1".into();
    app.settings.speech.cw.midi_input_name = "CTR2-MIDI".into();
    assert!(
        rows(&app).contains(&pair("usb-1", "CTR2-MIDI")),
        "{:?}",
        rows(&app)
    );
}

/// The app as tests build it never reaches this computer's MIDI: not
/// when the settings screen opens, not when its row changes.
#[test]
fn a_test_app_reaches_no_midi_device() {
    let mut app = App::new(AppConfig::for_tests());
    assert!(!app.uses_system_devices());
    app.open_settings_screen();
    app.set_setting("speech.cw.midi_input", Value::from("ctr2"))
        .unwrap();
    app.tick(Instant::now());
    assert!(!crate::cw_midi::system_reached());
}

#[test]
fn no_devices_are_read_until_a_frontend_asks() {
    let mut app = App::new(AppConfig::for_tests());
    app.open_settings_screen();
    app.set_setting("speech.cw.midi_input", Value::from("usb-1"))
        .unwrap();
    assert!(app.device_lists.midi.items().is_empty());
    assert_eq!(
        app.device_lists.midi.state(Instant::now()),
        crate::device_lists::ListRead::NotAsked
    );
}

#[test]
fn a_row_changed_before_its_list_is_read_says_so() {
    let mut app = App::new(AppConfig::for_tests());
    let (list, go, _calls) = counted();
    app.device_lists.midi = list;
    app.refresh_device_lists();
    let said = app
        .set_setting("speech.cw.midi_input", Value::from("usb-1"))
        .unwrap();
    assert!(
        said.contains(&app.msg("settings-device-list-reading")),
        "{said}"
    );
    go.send(Ok(Vec::new())).unwrap();
}

#[test]
fn a_reading_with_no_answer_is_told_once() {
    let mut app = App::new(AppConfig::for_tests());
    let (list, go, _calls) = counted();
    app.device_lists.midi = list;
    app.open_settings_screen();
    let t0 = Instant::now();
    app.device_lists_tick(t0);
    let no_answer = app.msg_args(
        "settings-device-list-no-answer",
        &textweaver_lexicon::args!["seconds" => DEVICE_LIST_LIMIT.as_secs() as i64],
    );
    assert_ne!(app.status_text(), no_answer);
    app.device_lists_tick(t0 + DEVICE_LIST_LIMIT);
    assert_eq!(app.status_text(), no_answer);
    app.tell("Something else.");
    app.device_lists_tick(t0 + DEVICE_LIST_LIMIT + Duration::from_secs(1));
    assert_eq!(app.status_text(), "Something else.", "told once");
    go.send(Ok(Vec::new())).unwrap();
}

/// A reading with no answer is never told out of context: with the
/// settings screen closed, nothing is said; the next change of the row
/// says it.
#[test]
fn no_answer_is_not_told_away_from_the_row() {
    let mut app = App::new(AppConfig::for_tests());
    let (list, go, _calls) = counted();
    app.device_lists.midi = list;
    app.refresh_device_lists();
    let t0 = Instant::now();
    app.device_lists_tick(t0);
    app.tell("Something else.");
    app.device_lists_tick(t0 + DEVICE_LIST_LIMIT);
    assert_eq!(app.status_text(), "Something else.");
    go.send(Ok(Vec::new())).unwrap();
}
