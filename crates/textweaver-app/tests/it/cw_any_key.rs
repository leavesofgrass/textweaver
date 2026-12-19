//! "Press any key" in the Morse key setup (beta 7, Part E): the row,
//! listening for any key by its code name, naming it in words with its
//! warning, the second press Enter and Tab need, Escape, and refused and
//! unknown keys. The frontends give code names as the window does; no
//! device is opened and nothing is played.

use std::time::Instant;

use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::cw_source::{CwFrontend, KeyPhase};
use textweaver_app::formats::{LoadOptions, Registry, Source};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{DocKey, Settings};
use textweaver_app::testing::{morse_features_on, recording_service};
use textweaver_app::{App, AppConfig, Command, ListKey};

type Said = Shared<LogAnnouncer>;

struct Rig {
    app: App,
    said: Said,
}

fn rig() -> Rig {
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
    let mut settings = Settings::default();
    morse_features_on(&mut settings);
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "test-recording".into(),
        announcer: Box::new(said.clone()),
        settings,
        ..AppConfig::for_tests()
    });
    app.open_document(doc, DocKey::untitled(1), "T".into());
    app.cw_keying_stepped();
    app.set_cw_frontend(CwFrontend::app());
    let mut r = Rig { app, said };
    r.app.dispatch(Command::Action(ActionId::CwSetupKey));
    r.tick();
    r
}

impl Rig {
    fn tick(&mut self) {
        self.app.tick(Instant::now());
    }
    fn enter(&mut self, row: usize) {
        self.app.dispatch(Command::Choose(row));
        self.tick();
    }
    fn rows(&self) -> Vec<String> {
        self.app
            .list_model()
            .map(|l| l.items.clone())
            .unwrap_or_default()
    }
    fn row_starting(&self, start: &str) -> usize {
        self.rows()
            .iter()
            .position(|r| r.starts_with(start))
            .unwrap_or_else(|| panic!("no row starts {start:?}: {:?}", self.rows()))
    }
    fn said(&self) -> Vec<String> {
        self.said
            .lock()
            .log
            .iter()
            .map(|(t, _)| t.clone())
            .collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    /// A key's press and release, as a frontend gives them; true when
    /// both were taken.
    fn press(&mut self, code: &str) -> bool {
        let at = Instant::now();
        let down = self.app.cw_setup_capture(code, KeyPhase::Press, at);
        let up = self.app.cw_setup_capture(code, KeyPhase::Release, at);
        self.tick();
        down && up
    }
    fn arm(&mut self) {
        let row = self.row_starting("Enter: press any key");
        self.enter(row);
    }
}

#[test]
fn nothing_is_taken_until_the_row_listens() {
    let mut r = rig();
    assert!(
        r.rows()
            .iter()
            .any(|t| t == "Enter: press any key for the dit")
    );
    assert!(!r.press("F13"));
    assert!(!r.press("KeyA"));
    r.arm();
    assert_eq!(r.last(), "Press the key for the dit. Escape stops.");
    assert!(
        r.rows()
            .iter()
            .any(|t| t == "Listening for a key. Escape stops")
    );
}

#[test]
fn a_volume_key_is_named_with_its_warning_and_can_be_chosen() {
    let mut r = rig();
    r.arm();
    assert!(r.press("AudioVolumeUp"));
    assert_eq!(
        r.last(),
        "Heard Volume up. It also changes the volume. Enter uses it."
    );
    let row = r.row_starting("Enter uses Volume up as the dit");
    // The warning stays on the row, in case speech was cut.
    assert_eq!(
        r.rows()[row],
        "Enter uses Volume up as the dit. It also changes the volume."
    );
    // A key pressed now is not heard: one key at a time.
    assert!(!r.press("KeyB"));
    r.enter(row);
    // The learn step opens with it as the dit, and listens for the dah.
    assert!(
        r.rows().iter().any(|t| t == "Dit: Volume up"),
        "{:?}",
        r.rows()
    );
    assert!(
        r.rows()
            .iter()
            .any(|t| t == "Enter: press any key for the dah"),
        "{:?}",
        r.rows()
    );
    r.arm();
    assert_eq!(r.last(), "Press the key for the dah. Escape stops.");
    assert!(r.press("F13"));
    assert_eq!(r.last(), "Heard F13. Enter uses it.");
    let row = r.row_starting("Enter uses F13 as the dah");
    assert_eq!(r.rows()[row], "Enter uses F13 as the dah");
    r.enter(row);
    let save = r.row_starting("Enter: save dit and dah");
    r.enter(save);
    let cw = &r.app.settings().speech.cw;
    assert_eq!(cw.keys_dit, "AudioVolumeUp");
    assert_eq!(cw.keys_dah, "F13");
    assert!(r.app.list_model().is_none());
    assert!(
        r.last().contains("Next, try Morse key comfort check."),
        "{}",
        r.last()
    );
}

#[test]
fn control_is_named_by_its_side_with_its_warning() {
    let mut r = rig();
    r.arm();
    assert!(r.press("ControlRight"));
    assert_eq!(
        r.last(),
        "Heard Right Control. It also stops a screen reader speaking. Enter uses it."
    );
}

#[test]
fn tab_and_enter_need_a_second_press() {
    let mut r = rig();
    r.arm();
    assert!(r.press("Tab"));
    assert_eq!(
        r.last(),
        "Heard Tab, which lists use too. Press it again to use it, or press another key."
    );
    // Another key in between: Tab must be pressed twice again.
    assert!(r.press("Enter"));
    assert!(r.last().starts_with("Heard Enter, which lists use too."));
    assert!(r.press("Tab"));
    assert!(r.last().starts_with("Heard Tab, which lists use too."));
    assert!(r.press("Tab"));
    // Chosen: the learn step has Tab as the dit.
    assert!(r.rows().iter().any(|t| t == "Dit: Tab"), "{:?}", r.rows());
}

#[test]
fn escape_stops_listening_and_is_never_chosen() {
    let mut r = rig();
    r.arm();
    assert!(r.press("Escape"));
    assert_eq!(r.last(), "Stopped listening. No key chosen.");
    assert!(
        r.rows()
            .iter()
            .any(|t| t == "Enter: press any key for the dit")
    );
    // Listening stopped: keys go on as before, Escape included.
    assert!(!r.press("F13"));
    assert!(
        !r.app
            .cw_setup_capture("Escape", KeyPhase::Press, Instant::now())
    );
    r.app.dispatch(Command::ListKey(ListKey::Escape));
    assert!(r.app.list_model().is_none());
}

#[test]
fn refused_and_unknown_keys_are_said_and_listening_goes_on() {
    let mut r = rig();
    r.arm();
    assert!(r.press("ShiftLeft"));
    assert_eq!(
        r.last(),
        "Left Shift cannot be a Morse key. Press another, or Escape."
    );
    assert!(r.press("Numpad5"));
    assert_eq!(
        r.last(),
        "Keypad 5 cannot be a Morse key. Press another, or Escape."
    );
    assert!(r.press("Unidentified"));
    assert_eq!(
        r.last(),
        "No name for that key, so it cannot key. Press another, or Escape."
    );
    assert!(r.press(""));
    assert!(r.press("KeyM"));
    assert_eq!(r.last(), "Heard M. Enter uses it.");
}

#[test]
fn leaving_the_list_stops_listening() {
    let mut r = rig();
    r.arm();
    r.app.dispatch(Command::ListKey(ListKey::Escape));
    r.tick();
    assert!(r.app.list_model().is_none());
    assert!(!r.press("F13"));
}
