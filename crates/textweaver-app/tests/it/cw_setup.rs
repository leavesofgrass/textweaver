//! "Set up a Morse key" and "Choose a Morse key input" (beta 7, task 2.4).
//!
//! MIDI inputs are a stand-in run by hand, with the app's copy of their
//! list set to the same ports, so no device of this machine is listed or
//! opened. Keying runs stepped, and the speech double plays nothing.
//! Every test ends by checking the real MIDI system was never reached.

use std::sync::Arc;
use std::time::{Duration, Instant};

use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::cw_midi::{
    FailureKind, MidiInputs, MidiPort, OpenFailure, StandIn, system_reached,
};
use textweaver_app::cw_source::{
    CwFrontend, KeyMods, KeyName, KeyPhase, KeyVerdict, MouseButton, Releases,
};
use textweaver_app::formats::{LoadOptions, Registry, Source};
use textweaver_app::keymap::ActionId;
use textweaver_app::lexicon::i18n::{Arg, Catalog};
use textweaver_app::store::{CwKeys, DocKey, Settings};
use textweaver_app::testing::{morse_features_on, recording_service};
use textweaver_app::{App, AppConfig, Command, ListKey};

type Said = Shared<LogAnnouncer>;

const CTR2: &str = "usb-ctr2";
const VOLT: &str = "usb-volt";
const SEA: &str = "bt-sea";
const ODD: &str = "usb-odd";
const SEA_NAME: &str = "Seaboard Block M MCQ8 Pro (Bluetooth MIDI IN)";

const DIT: [u8; 3] = [0x90, 20, 100];

fn port(id: &str, name: &str) -> MidiPort {
    MidiPort {
        id: id.into(),
        name: name.into(),
    }
}

fn ctr2() -> MidiPort {
    port(CTR2, "CTR2-MIDI")
}

fn volt() -> MidiPort {
    port(VOLT, "Volt 4")
}

fn sea() -> MidiPort {
    port(SEA, SEA_NAME)
}

fn odd() -> MidiPort {
    port(ODD, "Odd Synth")
}

struct Rig {
    app: App,
    said: Said,
    stand_in: StandIn,
    inputs: Arc<MidiInputs>,
}

/// An app over a one-line document, with Morse code features on.
fn app_with(mut settings: Settings) -> (App, Said) {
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
    (app, said)
}

/// An app with stepped keying, `frontend` declared if any, and the MIDI
/// stand-in and the copy both listing `ports`.
fn rig_with(settings: Settings, ports: Vec<MidiPort>, frontend: Option<CwFrontend>) -> Rig {
    let (mut app, said) = app_with(settings);
    app.cw_keying_stepped();
    if let Some(f) = frontend {
        app.set_cw_frontend(f);
    }
    let stand_in = StandIn::new();
    stand_in.set_ports(ports.clone());
    let inputs = MidiInputs::by_hand(stand_in.clone());
    app.set_midi_inputs(Some(Arc::clone(&inputs)));
    app.set_device_lists(ports);
    Rig {
        app,
        said,
        stand_in,
        inputs,
    }
}

fn rig(ports: Vec<MidiPort>) -> Rig {
    rig_with(Settings::default(), ports, Some(CwFrontend::app()))
}

impl Rig {
    fn act(&mut self, a: ActionId) {
        self.app.dispatch(Command::Action(a));
    }
    fn enter(&mut self, row: usize) {
        self.app.dispatch(Command::Choose(row));
    }
    fn key(&mut self, k: ListKey) {
        self.app.dispatch(Command::ListKey(k));
    }
    fn escape(&mut self) {
        self.key(ListKey::Escape);
    }
    /// The stand-in's work done, then a tick.
    fn settle(&mut self) {
        self.inputs.settle();
        self.app.tick(Instant::now());
        self.inputs.settle();
        self.app.tick(Instant::now());
    }
    fn tick_at(&mut self, at: Instant) {
        self.inputs.settle();
        self.app.tick(at);
    }
    fn set_ports(&mut self, ports: Vec<MidiPort>) {
        self.stand_in.set_ports(ports.clone());
        self.app.set_device_lists(ports);
    }
    fn send(&mut self, id: &str, bytes: &[u8]) -> bool {
        let sent = self.stand_in.send(id, 0, bytes);
        self.settle();
        sent
    }
    fn rows(&self) -> Vec<String> {
        self.app
            .list_model()
            .map(|l| l.items.clone())
            .unwrap_or_default()
    }
    fn title(&self) -> String {
        self.app
            .list_model()
            .map(|l| l.title.clone())
            .unwrap_or_default()
    }
    fn focus(&self) -> usize {
        self.app.list_model().map_or(usize::MAX, |l| l.selected)
    }
    fn row(&self, n: usize) -> String {
        self.rows().get(n).cloned().unwrap_or_default()
    }
    fn row_starting(&self, start: &str) -> usize {
        self.rows()
            .iter()
            .position(|r| r.starts_with(start))
            .unwrap_or_else(|| panic!("no row starts {start:?}: {:?}", self.rows()))
    }
    fn mark(&self) -> usize {
        self.said.lock().log.len()
    }
    fn said_since(&self, mark: usize) -> Vec<String> {
        self.said.lock().log[mark..]
            .iter()
            .map(|(t, _)| t.clone())
            .collect()
    }
    fn all_said(&self) -> String {
        self.said_since(0).join(" | ")
    }
    fn opens(&self) -> Vec<String> {
        self.stand_in
            .log()
            .into_iter()
            .filter(|l| l.starts_with("open "))
            .collect()
    }
    fn press_key(&mut self, name: &str, at: Instant) -> KeyVerdict {
        let k = KeyName::parse(name).unwrap();
        let v = self
            .app
            .cw_key(Some(k), KeyPhase::Press, KeyMods::default(), at);
        let _ = self
            .app
            .cw_key(Some(k), KeyPhase::Release, KeyMods::default(), at);
        v
    }
    fn done(&self) {
        assert!(self.app.prompt_model().is_none(), "a prompt opened");
        assert!(!system_reached(), "the real MIDI system was reached");
    }
}

fn keying_on(settings: Settings) -> Settings {
    settings
}

fn swapped() -> Settings {
    let mut s = Settings::default();
    s.speech.cw.swap_paddles = true;
    s
}

fn no_thread(_: Box<dyn FnOnce() + Send>) -> std::io::Result<std::thread::JoinHandle<()>> {
    Err(std::io::Error::other("no threads here."))
}

// ----- The four first rulings ------------------------------------------

/// Ruling (a): nothing is saved until the user says to save; leaving at
/// any step leaves every setting as it was.
#[test]
fn leaving_at_any_step_saves_nothing() {
    let mut r = rig(vec![ctr2(), volt()]);
    let before = r.app.settings().clone();
    // The find list: presses heard, then Escape.
    r.act(ActionId::CwSetupKey);
    r.settle();
    assert!(r.send(CTR2, &DIT));
    r.press_key("KeyQ", Instant::now());
    r.app
        .cw_mouse(Some(MouseButton::Left), true, Instant::now());
    r.app
        .cw_mouse(Some(MouseButton::Left), false, Instant::now());
    r.escape();
    assert_eq!(*r.app.settings(), before);
    // The learn step: a note heard, the dit and dah, then Escape.
    r.act(ActionId::CwSetupKey);
    r.settle();
    assert!(r.send(CTR2, &[0x90, 60, 100]));
    let row = r.row_starting("Enter learns note 60");
    r.enter(row);
    assert_eq!(r.title(), "Dit and dah");
    assert!(r.send(CTR2, &[0x90, 62, 100]));
    r.escape();
    assert_eq!(*r.app.settings(), before);
    // The learn step for keys, left by its close row.
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.press_key("KeyQ", Instant::now());
    let row = r.row_starting("Enter learns keys");
    r.enter(row);
    r.press_key("KeyW", Instant::now());
    let close = r.row_starting("Enter: close this list");
    r.enter(close);
    assert_eq!(*r.app.settings(), before);
    // The chooser, opened and left.
    r.act(ActionId::CwChooseInput);
    r.escape();
    // The list taken away from outside.
    r.act(ActionId::AddBookmark);
    r.act(ActionId::CwSetupKey);
    r.act(ActionId::ListBookmarks);
    assert_ne!(r.title(), "Set up a Morse key");
    r.app.tick(Instant::now());
    assert_eq!(*r.app.settings(), before);
    assert!(!r.all_said().contains("Saved:"), "{}", r.all_said());
    r.done();
}

/// Ruling (b): keying is put back as it was on save, on cancel and on an
/// error path.
#[test]
fn keying_is_put_back_on_every_way_out() {
    // Escape from each list.
    for open in [ActionId::CwSetupKey, ActionId::CwChooseInput] {
        let mut r = rig(vec![ctr2()]);
        r.act(ActionId::CwKeying);
        assert!(r.app.cw_keying_active());
        r.act(open);
        assert!(!r.app.cw_keying_active());
        r.escape();
        assert!(r.app.cw_keying_active(), "{open:?}");
        r.act(ActionId::CwKeying);
        r.done();
    }
    // A save from the find list.
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwKeying);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let row = r.row_starting("Enter uses: CTR2-MIDI");
    r.enter(row);
    assert!(r.all_said().contains("Saved: Morse key input CTR2-MIDI."));
    assert!(r.app.cw_keying_active());
    r.act(ActionId::CwKeying);
    // A save from the learn step.
    r.act(ActionId::CwKeying);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.send(CTR2, &[0x90, 60, 100]);
    r.enter(r.row_starting("Chosen. Enter learns"));
    r.send(CTR2, &[0x90, 62, 100]);
    r.enter(r.row_starting("Enter: save dit, dah and input"));
    assert!(r.app.cw_keying_active());
    r.act(ActionId::CwKeying);
    // The list taken away from outside.
    r.act(ActionId::CwKeying);
    r.act(ActionId::AddBookmark);
    r.act(ActionId::CwSetupKey);
    r.act(ActionId::ListBookmarks);
    assert_ne!(r.title(), "Set up a Morse key");
    r.app.tick(Instant::now());
    assert!(r.app.cw_keying_active());
    r.act(ActionId::CwKeying);
    // Keying off before stays off after a save.
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.enter(r.row_starting("Enter: automatic MIDI input"));
    assert!(!r.app.cw_keying_active());
    r.done();
}

/// Ruling (b), the error path: a restart that fails says so, and
/// "Nothing changed." is not said.
#[test]
fn a_failed_restart_is_said() {
    let (mut app, said) = app_with(Settings::default());
    // Keying with its thread, which plays nothing with the speech double.
    app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(app.cw_keying_active());
    app.cw_setup_restore_with(no_thread);
    app.dispatch(Command::Action(ActionId::CwChooseInput));
    assert!(!app.cw_keying_active());
    let mark = said.lock().log.len();
    app.dispatch(Command::ListKey(ListKey::Escape));
    assert!(!app.cw_keying_active());
    let new: Vec<String> = said.lock().log[mark..]
        .iter()
        .map(|(t, _)| t.clone())
        .collect();
    let all = new.join(" | ");
    assert!(
        all.contains("CW keying was on and could not restart. It is off."),
        "{all}"
    );
    assert!(!all.contains("Nothing changed."), "{all}");
    assert!(!system_reached());
}

/// Ruling (c): nothing lists or opens a device on the thread that draws
/// or reads keys. The copy is read off this thread (crate::device_lists'
/// own test); here, every open and listing of the stand-in runs on
/// another thread, and opening, keys and Enter never wait on a blocked
/// device.
#[test]
fn nothing_lists_or_opens_on_the_apps_thread() {
    let mut r = rig(vec![volt(), odd()]);
    let here = std::thread::current().id();
    // Both inputs block their open: opening the list does not wait.
    r.stand_in.block_open(VOLT);
    r.stand_in.block_open(ODD);
    r.act(ActionId::CwSetupKey);
    r.settle();
    assert_eq!(r.title(), "Set up a Morse key");
    assert!(
        r.rows()
            .iter()
            .any(|x| x.starts_with("Opening, wait: Volt 4")),
        "{:?}",
        r.rows()
    );
    // Keys, arrows and Enter are answered while the opens are blocked.
    r.press_key("KeyQ", Instant::now());
    r.key(ListKey::Down);
    r.enter(r.row_starting("Opening, wait: Volt 4"));
    assert!(
        r.all_said().contains("Still opening: Volt 4."),
        "{}",
        r.all_said()
    );
    // The listing ran on a thread of its own.
    let listing = r.stand_in.last_listing_thread().expect("a listing ran");
    assert_ne!(listing, here);
    // Escape drops the listener while the opens still block.
    r.escape();
    assert!(r.app.list_model().is_none());
    r.stand_in.release_open(VOLT, Ok(()));
    r.stand_in.release_open(ODD, Ok(()));
    r.inputs.settle();
    r.done();
}

/// The line rule of R51, for a text and the names it may hold: the text
/// before the first name, or the first sentence, whichever is shorter,
/// is at most 40 characters and holds a word.
fn meaning_first(text: &str, names: &[&str]) -> Result<(), String> {
    let sentence = match text.find(". ") {
        Some(i) => &text[..=i],
        None => text,
    };
    let before = names
        .iter()
        .filter_map(|n| text.find(n).map(|i| &text[..i]))
        .min_by_key(|t| t.chars().count());
    let head = match before {
        Some(b) if b.chars().count() < sentence.chars().count() => b,
        _ => sentence,
    };
    let n = head.chars().count();
    if n > 40 || !head.chars().any(char::is_alphabetic) {
        return Err(format!("{n} characters before the meaning ends: {text:?}"));
    }
    Ok(())
}

/// Ruling (d), in the catalog: every label and message of setup passes
/// R51's check, counted with its longest values.
#[test]
fn every_label_and_message_passes_the_check() {
    let ftl = include_str!("../../../textweaver-lexicon/locales/en/cw.ftl");
    let cat = Catalog::english();
    let row = "Enter uses, heard straight key: ".to_owned() + SEA_NAME;
    let args: Vec<(&str, Arg)> = vec![
        ("name", Arg::Str(SEA_NAME.into())),
        ("what", Arg::Str("straight key".into())),
        ("key", Arg::Str("BracketRight".into())),
        ("keys", Arg::Str("Control, brackets".into())),
        ("note", Arg::Num(127)),
        ("dit", Arg::Num(127)),
        ("dah", Arg::Num(127)),
        ("row", Arg::Num(10)),
        ("count", Arg::Num(12)),
        ("seconds", Arg::Num(60)),
        ("button", Arg::Str("middle mouse".into())),
        (
            "warning",
            Arg::Str("It also stops a screen reader speaking.".into()),
        ),
        (
            "ways",
            Arg::Str("a MIDI key, a keyboard key, a mouse button".into()),
        ),
    ];
    let mut checked = 0;
    for line in ftl.lines() {
        let Some((id, _)) = line.split_once(" = ") else {
            continue;
        };
        if !id.starts_with("cw-setup-") {
            continue;
        }
        let text = if id == "cw-setup-row-chosen" {
            cat.fmt(id, &[("row", Arg::Str(row.clone()))])
        } else if id == "cw-setup-keying-off" {
            cat.fmt(id, &[("key", Arg::Str("Alt+Shift+F11".into()))])
        } else {
            cat.fmt(id, &args)
        };
        checked += 1;
        // The one named exception (the spec's section 7): one clause whose
        // meaning, "CW keying is paused", is in its first 20 characters.
        if id == "cw-setup-paused" {
            assert!(text.starts_with("CW keying is paused"), "{text}");
            continue;
        }
        if let Err(e) = meaning_first(&text, &[SEA_NAME]) {
            panic!("{id}: {e}");
        }
        // A label (no closing period): all of it before the name.
        if !text.ends_with('.') {
            let head = text.split(SEA_NAME).next().unwrap_or("");
            assert!(head.chars().count() <= 40, "{id}: {text:?}");
        }
    }
    assert!(checked > 100, "{checked}");
}

/// Ruling (d), at run time: every line said and every row shown in a
/// visit through all three lists puts its meaning first.
#[test]
fn every_line_said_or_shown_puts_meaning_first() {
    let mut r = rig(vec![ctr2(), volt(), sea()]);
    r.act(ActionId::CwKeying);
    let mut rows: Vec<String> = Vec::new();
    let keep = |r: &Rig, rows: &mut Vec<String>| rows.extend(r.rows());
    r.act(ActionId::CwSetupKey);
    keep(&r, &mut rows);
    r.settle();
    keep(&r, &mut rows);
    r.send(CTR2, &DIT);
    r.press_key("KeyQ", Instant::now());
    r.app
        .cw_mouse(Some(MouseButton::Middle), true, Instant::now());
    keep(&r, &mut rows);
    r.enter(r.row_starting("Enter tries: Volt 4"));
    r.settle();
    keep(&r, &mut rows);
    r.send(CTR2, &[0x90, 60, 100]);
    r.enter(r.row_starting("Enter learns"));
    keep(&r, &mut rows);
    r.send(CTR2, &[0x90, 62, 100]);
    keep(&r, &mut rows);
    r.enter(r.row_starting("Enter: back to the inputs"));
    r.settle();
    r.enter(r.row_starting("Enter: choose from a list instead"));
    keep(&r, &mut rows);
    r.enter(r.row_starting("Keys:"));
    keep(&r, &mut rows);
    r.escape();
    let names = ["CTR2-MIDI", "Volt 4", SEA_NAME];
    // The chooser says what `set_setting` returned (R45): the settings'
    // own reply, the setting's name, a comma, then its value. Its meaning
    // is the setting's name, checked here.
    let (mut other, _) = app_with(Settings::default());
    let reply = other
        .set_setting("speech.cw.keys_preset", serde_json::json!("control"))
        .unwrap();
    let setting = reply.split(", ").next().unwrap_or("");
    assert!(setting.chars().count() <= 40, "{reply}");
    for row in &rows {
        if let Err(e) = meaning_first(row, &names) {
            panic!("row: {e}");
        }
    }
    for line in r.said_since(0) {
        // A row said as the focused item: checked as a row above.
        if rows.iter().any(|row| line.starts_with(row.as_str())) {
            continue;
        }
        if line.starts_with("CW keying is paused") || line == reply {
            continue;
        }
        if let Err(e) = meaning_first(&line, &names) {
            panic!("said: {e}");
        }
    }
    r.done();
}

// ----- The find list ---------------------------------------------------

#[test]
fn find_list_opens_with_its_rows_and_intro() {
    let mut r = rig(vec![volt(), ctr2()]);
    r.act(ActionId::CwSetupKey);
    assert_eq!(r.title(), "Set up a Morse key");
    assert_eq!(r.focus(), 0);
    r.settle();
    assert_eq!(
        r.rows(),
        vec![
            "Press your Morse key now",
            "Enter uses: CTR2-MIDI",
            "Enter tries: Volt 4",
            "Keys: Control, brackets. Enter explains",
            "Enter: press any key for the dit",
            "Enter uses the mouse buttons",
            "Enter: automatic MIDI input",
            "Enter: choose from a list instead",
            "Enter: close this list",
        ]
    );
    let said = r.all_said();
    assert!(
        said.contains(
            "Set up a Morse key. Press it now: a MIDI key, a keyboard key, a mouse button."
        ),
        "{said}"
    );
    assert!(said.contains("Press your Morse key now, 1 of 9"), "{said}");
    assert!(said.contains("Ready. Press your Morse key now. One input not opened. Enter on its row tries it: Volt 4."), "{said}");
    r.escape();
    r.done();
}

#[test]
fn position_is_said_after_the_item() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let mark = r.mark();
    r.key(ListKey::Down);
    assert_eq!(r.said_since(mark), vec!["Enter uses: CTR2-MIDI, 2 of 8"]);
    r.escape();
    r.done();
}

#[test]
fn command_given_twice_or_over_a_prompt_does_nothing() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.key(ListKey::Down);
    let mark = r.mark();
    r.act(ActionId::CwSetupKey);
    assert_eq!(r.said_since(mark), vec!["Enter uses: CTR2-MIDI, 2 of 8"]);
    assert_eq!(r.focus(), 1);
    r.escape();
    // Over a prompt.
    r.act(ActionId::Find);
    assert!(r.app.prompt_model().is_some());
    let mark = r.mark();
    r.act(ActionId::CwChooseInput);
    assert_eq!(r.said_since(mark), vec!["Close the prompt first."]);
    assert!(r.app.prompt_model().is_some());
    assert!(r.app.list_model().is_none());
}

#[test]
fn opening_pauses_keying() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwKeying);
    let mark = r.mark();
    r.act(ActionId::CwSetupKey);
    assert!(!r.app.cw_keying_active());
    let said = r.said_since(mark).join(" ");
    assert!(
        said.contains("CW keying is paused while setup is open."),
        "{said}"
    );
    // The keying command leaves it paused.
    let mark = r.mark();
    r.act(ActionId::CwKeying);
    assert!(!r.app.cw_keying_active());
    assert_eq!(
        r.said_since(mark),
        vec!["CW keying is paused while setup is open."]
    );
    r.escape();
    assert!(r.app.cw_keying_active());
    r.done();
}

#[test]
fn hand_over_then_escape_restores_keying() {
    // Find to chooser, then Escape.
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwKeying);
    r.act(ActionId::CwSetupKey);
    r.enter(r.row_starting("Enter: choose from a list instead"));
    assert_eq!(r.title(), "Choose a Morse key input");
    r.escape();
    assert!(r.app.cw_keying_active());
    // Chooser to find, then Escape.
    r.act(ActionId::CwChooseInput);
    r.enter(0);
    assert_eq!(r.title(), "Set up a Morse key");
    r.settle();
    r.escape();
    assert!(r.app.cw_keying_active());
    let said = r.all_said();
    assert!(
        said.contains("Setup closed. Nothing changed. CW keying is on again."),
        "{said}"
    );
    r.done();
}

#[test]
fn keying_off_before_stays_off_after() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    let mark = r.mark();
    r.escape();
    assert!(!r.app.cw_keying_active());
    let said = r.said_since(mark).join(" ");
    assert!(
        said.starts_with("Setup closed. Nothing changed. CW keying is off."),
        "{said}"
    );
    assert!(said.contains("turns it on."), "{said}");
    r.done();
}

#[test]
fn nothing_changed_is_said_only_when_true() {
    // A chooser save, then Escape: the saved line again, not "Nothing".
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwChooseInput);
    r.enter(r.row_starting("Enter: no MIDI input"));
    let mark = r.mark();
    r.escape();
    let said = r.said_since(mark).join(" ");
    assert!(said.starts_with("Input list closed."), "{said}");
    assert!(!said.contains("Nothing changed."), "{said}");
    assert_eq!(r.app.settings().speech.cw.midi_input, "off");
    // No save: "Nothing changed."
    r.act(ActionId::CwChooseInput);
    let mark = r.mark();
    r.escape();
    assert!(r.said_since(mark).join(" ").contains("Nothing changed."));
    r.done();
}

#[test]
fn ways_not_declared_are_not_offered() {
    // No frontend declared: MIDI only.
    let mut r = rig_with(Settings::default(), vec![ctr2()], None);
    r.act(ActionId::CwSetupKey);
    let said = r.all_said();
    assert!(said.contains("Press it now: a MIDI key."), "{said}");
    assert!(
        said.contains("Keyboard keys: not available here."),
        "{said}"
    );
    assert!(
        said.contains("Mouse buttons: not available here."),
        "{said}"
    );
    assert!(!said.contains("a keyboard key"), "{said}");
    assert!(
        r.rows()
            .contains(&"Keyboard keys: not available here".to_owned())
    );
    // Keys pass on unheard.
    assert_eq!(r.press_key("KeyQ", Instant::now()), KeyVerdict::Pass);
    assert!(!r.app.cw_mouse_live());
    r.escape();
    // A frontend with no mouse.
    r.app.set_cw_frontend(CwFrontend {
        mouse: false,
        ..CwFrontend::app()
    });
    let mark = r.mark();
    r.act(ActionId::CwSetupKey);
    let said = r.said_since(mark).join(" ");
    assert!(said.contains("a MIDI key, a keyboard key."), "{said}");
    assert!(
        said.contains("Mouse buttons: not available here."),
        "{said}"
    );
    r.escape();
    // A terminal with no real releases: no keys.
    r.app.set_cw_frontend(CwFrontend {
        key_releases: Releases::NotReal,
        control_keys: false,
        mouse: true,
        terminal: true,
    });
    let mark = r.mark();
    r.act(ActionId::CwSetupKey);
    let said = r.said_since(mark).join(" ");
    assert!(said.contains("a MIDI key, a mouse button."), "{said}");
    assert!(
        said.contains("Keyboard keys: not available here."),
        "{said}"
    );
    let mark = r.mark();
    r.key(ListKey::Char('q'));
    assert_eq!(
        r.said_since(mark),
        vec![
            "Keys cannot key here: this terminal sends no real key releases. Use mouse buttons or a MIDI key."
        ]
    );
    r.escape();
    // Nothing at all.
    let (mut app, said) = app_with(Settings::default());
    app.dispatch(Command::Action(ActionId::CwSetupKey));
    let all: Vec<String> = said.lock().log.iter().map(|(t, _)| t.clone()).collect();
    assert!(
        all[1].starts_with("Set up a Morse key. No key can be heard here."),
        "{all:?}"
    );
    assert!(!system_reached());
}

#[test]
fn each_midi_row_says_what_enter_does() {
    let mut r = rig(vec![ctr2(), volt(), sea(), odd()]);
    r.stand_in.fail_open(
        ODD,
        OpenFailure {
            kind: FailureKind::WillNotOpen,
            text: "invalid port".into(),
        },
        9,
    );
    r.act(ActionId::CwSetupKey);
    r.settle();
    let rows = r.rows();
    assert!(
        rows.contains(&"Enter uses: CTR2-MIDI".to_owned()),
        "{rows:?}"
    );
    assert!(rows.contains(&"Enter tries: Volt 4".to_owned()), "{rows:?}");
    assert!(
        rows.contains(&format!("Enter tries: {SEA_NAME}")),
        "{rows:?}"
    );
    // Try the odd input: the system refuses it.
    r.enter(r.row_starting("Enter tries: Odd Synth"));
    r.settle();
    assert!(
        r.rows().contains(&"Will not open: Odd Synth".to_owned()),
        "{:?}",
        r.rows()
    );
    let mark = r.mark();
    r.enter(r.row_starting("Will not open: Odd Synth"));
    let said = r.said_since(mark).join(" ");
    assert!(
        said.starts_with("Will not open. Unplug it and plug it in again: Odd Synth. invalid port."),
        "{said}"
    );
    // A note heard: mapped and unmapped.
    r.send(CTR2, &DIT);
    assert!(
        r.rows()
            .contains(&"Enter uses, heard dit: CTR2-MIDI".to_owned()),
        "{:?}",
        r.rows()
    );
    r.send(CTR2, &[0x90, 60, 100]);
    assert!(
        r.rows()
            .contains(&"Enter learns note 60: CTR2-MIDI".to_owned()),
        "{:?}",
        r.rows()
    );
    r.escape();
    r.done();
}

#[test]
fn chosen_unopened_input_says_enter_tries() {
    let mut s = Settings::default();
    s.speech.cw.midi_input = SEA.into();
    s.speech.cw.midi_input_name = SEA_NAME.into();
    let mut r = rig_with(s, vec![ctr2(), sea()], Some(CwFrontend::app()));
    r.act(ActionId::CwSetupKey);
    r.settle();
    let row = r.row_starting("Chosen. Enter tries:");
    assert_eq!(r.row(row), format!("Chosen. Enter tries: {SEA_NAME}"));
    assert!(!r.opens().iter().any(|o| o.contains(SEA)));
    r.enter(row);
    let said = r.all_said();
    assert!(
        said.contains(&format!("Opening, up to 20 seconds: {SEA_NAME}.")),
        "{said}"
    );
    assert_eq!(r.app.settings().speech.cw.midi_input, SEA);
    r.escape();
    r.done();
}

#[test]
fn absent_chosen_input_is_not_connected() {
    let mut s = Settings::default();
    s.speech.cw.midi_input = "gone-id".into();
    s.speech.cw.midi_input_name = "Gone Key".into();
    let mut r = rig_with(s, vec![ctr2()], Some(CwFrontend::app()));
    r.act(ActionId::CwSetupKey);
    r.settle();
    let row = r.row_starting("Chosen. Not connected: Gone Key");
    let mark = r.mark();
    r.enter(row);
    assert!(
        r.said_since(mark)
            .join(" ")
            .starts_with("Not connected. Connect it and it is listed here: Gone Key.")
    );
    r.escape();
    r.done();
}

#[test]
fn listing_not_read_yet_shows_wait_then_ready() {
    let mut r = rig(vec![]);
    let t0 = Instant::now();
    r.app.set_midi_list_reading(t0);
    r.act(ActionId::CwSetupKey);
    assert_eq!(r.row(0), "Wait: reading the MIDI inputs");
    r.tick_at(t0 + Duration::from_secs(1));
    assert_eq!(r.row(0), "Wait: reading the MIDI inputs");
    assert!(r.opens().is_empty());
    r.set_ports(vec![ctr2()]);
    r.settle();
    assert_eq!(r.row(0), "Press your Morse key now");
    assert!(
        r.all_said().contains("Ready. Press your Morse key now."),
        "{}",
        r.all_said()
    );
    assert!(
        r.rows().contains(&"Enter uses: CTR2-MIDI".to_owned()),
        "{:?}",
        r.rows()
    );
    r.escape();
    r.done();
}

#[test]
fn listing_limit_is_said_at_ten_seconds() {
    let mut r = rig(vec![]);
    let t0 = Instant::now();
    r.app.set_midi_list_reading(t0);
    r.act(ActionId::CwSetupKey);
    r.tick_at(t0 + Duration::from_secs(9));
    assert!(!r.all_said().contains("No list of MIDI inputs"));
    r.tick_at(t0 + Duration::from_secs(10));
    assert!(
        r.all_said()
            .contains("No list of MIDI inputs in 10 seconds. The other rows still work."),
        "{}",
        r.all_said()
    );
    assert_eq!(r.row(0), "Press your Morse key now");
    r.escape();
    r.done();
}

#[test]
fn failed_listing_has_its_row() {
    let mut r = rig(vec![]);
    r.app.set_midi_list_failed("no MIDI service");
    r.act(ActionId::CwSetupKey);
    assert!(
        r.rows()
            .contains(&"MIDI inputs cannot be listed".to_owned()),
        "{:?}",
        r.rows()
    );
    r.settle();
    assert!(
        r.all_said()
            .contains("MIDI inputs cannot be listed. no MIDI service."),
        "{}",
        r.all_said()
    );
    r.escape();
    r.act(ActionId::CwChooseInput);
    assert!(
        r.rows()
            .contains(&"MIDI inputs cannot be listed".to_owned()),
        "{:?}",
        r.rows()
    );
    r.escape();
    r.done();
}

#[test]
fn bluetooth_named_input_is_never_opened_unasked() {
    let mut r = rig(vec![sea(), volt()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.settle();
    let opens = r.opens();
    assert!(!opens.iter().any(|o| o.contains(SEA)), "{opens:?}");
    assert!(opens.iter().any(|o| o.contains(VOLT)), "{opens:?}");
    r.escape();
    r.done();
}

#[test]
fn with_a_known_adapter_only_adapters_are_opened() {
    let mut r = rig(vec![ctr2(), odd(), volt()]);
    r.stand_in.block_open(ODD);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let opens = r.opens();
    assert_eq!(opens, vec![format!("open {CTR2}")]);
    r.escape();
    r.stand_in.release_open(ODD, Ok(()));
    r.done();
}

#[test]
fn without_an_adapter_other_inputs_are_opened() {
    let mut r = rig(vec![odd(), volt()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let mut opens = r.opens();
    opens.sort();
    assert_eq!(opens, vec![format!("open {ODD}"), format!("open {VOLT}")]);
    r.escape();
    r.done();
}

#[test]
fn slow_input_is_dropped_and_remembered() {
    let mut r = rig(vec![odd(), volt()]);
    r.stand_in.block_open(ODD);
    r.act(ActionId::CwSetupKey);
    r.settle();
    assert!(
        r.rows().contains(&"Opening, wait: Odd Synth".to_owned()),
        "{:?}",
        r.rows()
    );
    r.stand_in.pass(Duration::from_secs(4));
    r.inputs.tick();
    r.settle();
    let said = r.all_said();
    assert!(
        said.contains("No answer, not listening. Enter on its row tries again: Odd Synth."),
        "{said}"
    );
    assert!(
        r.rows()
            .contains(&"Enter tries again: Odd Synth".to_owned()),
        "{:?}",
        r.rows()
    );
    r.escape();
    r.stand_in.release_open(ODD, Ok(()));
    r.inputs.settle();
    // Remembered for the run: the next visit does not open it.
    let before = r.opens().len();
    r.act(ActionId::CwSetupKey);
    r.settle();
    let opens = r.opens()[before..].to_vec();
    assert!(!opens.iter().any(|o| o.contains(ODD)), "{opens:?}");
    assert!(
        r.rows()
            .contains(&"Enter tries again: Odd Synth".to_owned()),
        "{:?}",
        r.rows()
    );
    r.escape();
    r.done();
}

#[test]
fn keyings_no_answer_is_remembered_by_setup() {
    let mut r = rig(vec![odd()]);
    r.stand_in.block_open(ODD);
    r.act(ActionId::CwKeying);
    r.settle();
    r.stand_in.pass(Duration::from_secs(4));
    r.inputs.tick();
    r.settle();
    r.act(ActionId::CwSetupKey);
    r.settle();
    assert!(
        r.rows()
            .contains(&"Enter tries again: Odd Synth".to_owned()),
        "{:?}",
        r.rows()
    );
    r.escape();
    r.act(ActionId::CwKeying);
    r.stand_in.release_open(ODD, Ok(()));
    r.inputs.settle();
    r.done();
}

#[test]
fn enter_tries_a_suspect_input_with_a_limit() {
    let mut r = rig(vec![ctr2(), sea()]);
    r.stand_in.block_open(SEA);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let t0 = Instant::now();
    r.enter(r.row_starting("Enter tries:"));
    r.tick_at(t0);
    assert!(r.opens().iter().any(|o| o.contains(SEA)));
    r.tick_at(t0 + Duration::from_secs(19));
    assert!(!r.all_said().contains("No answer in 20 seconds"));
    r.tick_at(t0 + Duration::from_secs(20));
    let said = r.all_said();
    assert!(
        said.contains(&format!(
            "No answer in 20 seconds. Is it switched on? {SEA_NAME}."
        )),
        "{said}"
    );
    assert!(
        r.rows().contains(&format!("Enter tries again: {SEA_NAME}")),
        "{:?}",
        r.rows()
    );
    // The listener was dropped while the stand-in still blocks: Escape
    // returns at once.
    r.escape();
    r.stand_in.release_open(SEA, Ok(()));
    r.inputs.settle();
    r.done();
}

#[test]
fn tried_inputs_slow_is_said_once_and_drops_nothing() {
    let mut r = rig(vec![ctr2(), sea()]);
    r.stand_in.block_open(SEA);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.enter(r.row_starting("Enter tries:"));
    r.settle();
    r.stand_in.pass(Duration::from_secs(4));
    r.inputs.tick();
    r.settle();
    r.stand_in.pass(Duration::from_secs(4));
    r.inputs.tick();
    r.settle();
    let n = r
        .said_since(0)
        .iter()
        .filter(|l| l.starts_with("Still opening:"))
        .count();
    assert_eq!(n, 1, "{}", r.all_said());
    assert!(
        r.rows().contains(&format!("Opening, wait: {SEA_NAME}")),
        "{:?}",
        r.rows()
    );
    r.escape();
    r.stand_in.release_open(SEA, Ok(()));
    r.inputs.settle();
    r.done();
}

#[test]
fn tried_input_answers_and_is_heard() {
    let mut r = rig(vec![ctr2(), volt()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.enter(r.row_starting("Enter tries: Volt 4"));
    r.settle();
    let said = r.all_said();
    assert!(
        said.contains("Listening now. Press your key: Volt 4."),
        "{said}"
    );
    let row = r.row_starting("Enter uses: Volt 4");
    r.send(VOLT, &DIT);
    let said = r.all_said();
    assert!(
        said.contains(&format!("Heard dit, row {} of 9: Volt 4.", row + 1)),
        "{said}"
    );
    r.escape();
    r.done();
}

#[test]
fn a_second_try_waits_for_the_first() {
    let mut r = rig(vec![ctr2(), volt(), sea()]);
    r.stand_in.block_open(SEA);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.enter(r.row_starting("Enter tries: Seaboard"));
    let mark = r.mark();
    r.enter(r.row_starting("Enter tries: Volt 4"));
    assert!(
        r.said_since(mark)
            .join(" ")
            .starts_with("Still opening another input. Wait, or press Escape.")
    );
    r.escape();
    r.stand_in.release_open(SEA, Ok(()));
    r.inputs.settle();
    r.done();
}

#[test]
fn input_arrives_and_leaves_while_the_find_list_is_open() {
    let mut r = rig(vec![volt()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.set_ports(vec![volt(), ctr2()]);
    r.settle();
    let said = r.all_said();
    assert!(said.contains("Connected, row 2 of 9: CTR2-MIDI."), "{said}");
    r.set_ports(vec![ctr2()]);
    r.settle();
    assert!(
        r.all_said().contains("Disconnected: Volt 4."),
        "{}",
        r.all_said()
    );
    assert!(
        !r.rows().iter().any(|x| x.contains("Volt 4")),
        "{:?}",
        r.rows()
    );
    r.escape();
    r.done();
}

#[test]
fn enter_on_a_departed_input_saves_nothing() {
    let mut r = rig(vec![ctr2(), volt()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let row = r.row_starting("Enter uses: CTR2-MIDI");
    r.set_ports(vec![volt()]);
    // Enter before any tick.
    let mark = r.mark();
    r.enter(row);
    let said = r.said_since(mark).join(" ");
    assert!(
        said.starts_with("Not connected any more. Nothing saved: CTR2-MIDI."),
        "{said}"
    );
    assert_eq!(r.app.settings().speech.cw.midi_input, "");
    assert_eq!(r.title(), "Set up a Morse key");
    r.escape();
    r.done();
}

#[test]
fn old_listeners_news_is_dropped() {
    let mut r = rig(vec![ctr2(), volt()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    // A note from the first listener, waiting, then the listener changes.
    r.stand_in.send(CTR2, 0, &DIT);
    r.enter(r.row_starting("Enter tries: Volt 4"));
    r.settle();
    // The note was taken in at Enter, before the change: one answer.
    let n = r
        .said_since(0)
        .iter()
        .filter(|l| l.starts_with("Heard dit"))
        .count();
    assert!(n <= 1, "{}", r.all_said());
    // After the change, only the live listener's news counts: a status
    // of the ended one never makes a row listen.
    assert!(
        r.rows().contains(&"Enter uses: Volt 4".to_owned()),
        "{:?}",
        r.rows()
    );
    r.escape();
    r.done();
}

#[test]
fn mapped_note_names_the_contact_as_keying_will() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.send(CTR2, &DIT);
    assert!(
        r.all_said().contains("Heard dit, row 2 of 8: CTR2-MIDI."),
        "{}",
        r.all_said()
    );
    r.escape();
    let mut r = rig_with(swapped(), vec![ctr2()], Some(CwFrontend::app()));
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.send(CTR2, &DIT);
    assert!(
        r.all_said().contains("Heard dah, row 2 of 8: CTR2-MIDI."),
        "{}",
        r.all_said()
    );
    r.escape();
    r.done();
}

#[test]
fn controller_and_note_off_say_nothing() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let mark = r.mark();
    r.send(CTR2, &[0x80, 20, 0]);
    r.send(CTR2, &[0x90, 20, 0]);
    r.send(CTR2, &[0xB0, 7, 64]);
    assert!(r.said_since(mark).is_empty(), "{:?}", r.said_since(mark));
    assert!(r.rows().contains(&"Enter uses: CTR2-MIDI".to_owned()));
    r.escape();
    r.done();
}

// ----- Keys and the mouse ----------------------------------------------

#[test]
fn hearable_key_is_taken_and_arrows_pass() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    let at = Instant::now();
    let q = KeyName::parse("KeyQ").unwrap();
    let mods = KeyMods::default();
    assert_eq!(
        r.app.cw_key(Some(q), KeyPhase::Press, mods, at),
        KeyVerdict::Taken
    );
    assert_eq!(
        r.app.cw_key(Some(q), KeyPhase::Repeat, mods, at),
        KeyVerdict::Taken
    );
    assert_eq!(
        r.app.cw_key(Some(q), KeyPhase::Release, mods, at),
        KeyVerdict::Taken
    );
    let down = KeyName::parse("ArrowDown").unwrap();
    assert_eq!(
        r.app.cw_key(Some(down), KeyPhase::Press, mods, at),
        KeyVerdict::Pass
    );
    assert!(
        r.all_said().contains("Heard key Q, row 3 of 8."),
        "{}",
        r.all_said()
    );
    r.escape();
    r.done();
}

#[test]
fn control_and_enter_are_not_heard() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    let at = Instant::now();
    let mark = r.mark();
    for name in ["ControlLeft", "Enter", "Tab", "F5"] {
        assert_eq!(r.press_key(name, at), KeyVerdict::Pass, "{name}");
    }
    let ctrl_q = KeyMods {
        control: true,
        ..KeyMods::default()
    };
    let q = KeyName::parse("KeyQ").unwrap();
    assert_eq!(
        r.app.cw_key(Some(q), KeyPhase::Press, ctrl_q, at),
        KeyVerdict::Pass
    );
    assert!(r.said_since(mark).is_empty(), "{:?}", r.said_since(mark));
    r.escape();
    r.done();
}

#[test]
fn a_letter_never_works_a_setup_list() {
    let mut r = rig(vec![ctr2()]);
    // The find list.
    r.act(ActionId::CwSetupKey);
    let mark = r.mark();
    r.key(ListKey::Char('e'));
    assert_eq!(r.focus(), 0);
    // Keys are offered and setup listens: a letter that reached the list
    // was not a press setup hears (AltGr, a held key's repeat), so the
    // words "cannot key here" would not be true. Nothing is said.
    assert!(r.said_since(mark).is_empty(), "{:?}", r.said_since(mark));
    r.key(ListKey::Char(' '));
    assert_eq!(r.title(), "Set up a Morse key");
    // The chooser: nothing said, nothing chosen.
    r.enter(r.row_starting("Enter: choose from a list instead"));
    let focus = r.focus();
    let mark = r.mark();
    r.key(ListKey::Char('e'));
    assert!(r.said_since(mark).is_empty());
    assert_eq!(r.focus(), focus);
    r.escape();
    // The learn step for MIDI: nothing said.
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.send(CTR2, &[0x90, 60, 100]);
    r.enter(r.row_starting("Enter learns"));
    let mark = r.mark();
    r.key(ListKey::Char('e'));
    assert!(r.said_since(mark).is_empty());
    assert_eq!(r.title(), "Dit and dah");
    r.escape();
    r.done();
}

#[test]
fn mouse_button_is_taken_and_heard() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    let at = Instant::now();
    assert!(r.app.cw_mouse(Some(MouseButton::Middle), true, at));
    assert!(r.app.cw_mouse(Some(MouseButton::Middle), false, at));
    let said = r.all_said();
    assert!(
        said.contains("Heard middle mouse button, row 5 of 8. Enter uses it."),
        "{said}"
    );
    assert_eq!(r.focus(), 4);
    r.escape();
    // With setup closed and keying off, buttons pass.
    assert!(!r.app.cw_mouse(Some(MouseButton::Left), true, at));
    r.done();
}

#[test]
fn mouse_is_wanted_only_while_the_find_list_listens() {
    let mut r = rig(vec![]);
    assert!(!r.app.cw_mouse_live());
    r.act(ActionId::CwSetupKey);
    assert!(r.app.cw_mouse_live());
    let t0 = Instant::now();
    r.tick_at(t0);
    r.tick_at(t0 + Duration::from_secs(60));
    assert!(!r.app.cw_mouse_live());
    r.enter(0);
    assert!(r.app.cw_mouse_live());
    r.enter(r.row_starting("Enter: choose from a list instead"));
    assert!(!r.app.cw_mouse_live());
    r.escape();
    assert!(!r.app.cw_mouse_live());
    r.done();
}

#[test]
fn every_press_is_said_with_its_row() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.send(CTR2, &DIT);
    r.press_key("BracketRight", Instant::now());
    r.app
        .cw_mouse(Some(MouseButton::Left), true, Instant::now());
    let said = r.all_said();
    assert!(
        said.contains("Heard dit, row 2 of 8: CTR2-MIDI. Enter uses it."),
        "{said}"
    );
    assert!(
        said.contains("Heard key right bracket, row 3 of 8."),
        "{said}"
    );
    assert!(
        said.contains("Heard left mouse button, row 5 of 8."),
        "{said}"
    );
    r.escape();
    r.done();
}

#[test]
fn repeat_within_the_quiet_time_is_said_once() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.send(CTR2, &DIT);
    r.send(CTR2, &DIT);
    let count = |r: &Rig| {
        r.said_since(0)
            .iter()
            .filter(|l| l.starts_with("Heard dit"))
            .count()
    };
    assert_eq!(count(&r), 1);
    r.stand_in.pass(Duration::from_millis(200));
    r.send(CTR2, &DIT);
    assert_eq!(count(&r), 2);
    r.escape();
    r.done();
}

#[test]
fn first_source_takes_the_focus_when_the_user_has_not_moved() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.send(CTR2, &DIT);
    assert_eq!(r.focus(), 1);
    r.escape();
    r.done();
}

#[test]
fn a_press_after_an_arrow_does_not_move_the_focus() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.key(ListKey::End);
    let focus = r.focus();
    r.send(CTR2, &DIT);
    assert_eq!(r.focus(), focus);
    let said = r.all_said();
    assert!(said.contains("Heard dit, row 2 of 8: CTR2-MIDI."), "{said}");
    assert!(!said.contains("Enter uses it."), "{said}");
    r.escape();
    r.done();
}

#[test]
fn a_second_source_never_moves_the_focus() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.send(CTR2, &DIT);
    assert_eq!(r.focus(), 1);
    r.app
        .cw_mouse(Some(MouseButton::Left), true, Instant::now());
    assert_eq!(r.focus(), 1);
    r.escape();
    r.done();
}

#[test]
fn enter_acts_only_on_the_row_in_focus() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.key(ListKey::End);
    r.send(CTR2, &DIT);
    let close = r.focus();
    assert_eq!(r.row(close), "Enter: close this list");
    r.key(ListKey::Enter);
    assert_eq!(r.app.settings().speech.cw.midi_input, "");
    assert!(r.app.list_model().is_none());
    r.done();
}

#[test]
fn silence_stops_listening_at_sixty_seconds() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let t0 = Instant::now();
    r.tick_at(t0);
    r.tick_at(t0 + Duration::from_secs(59));
    assert!(!r.all_said().contains("Nothing heard"));
    r.tick_at(t0 + Duration::from_secs(60));
    assert!(
        r.all_said()
            .contains("Nothing heard in 60 seconds. Listening stopped. Enter listens again."),
        "{}",
        r.all_said()
    );
    assert_eq!(r.row(0), "Enter: listen again");
    assert_eq!(r.focus(), 0);
    assert!(
        r.stand_in.open_now().is_empty() || !r.rows().iter().any(|x| x.starts_with("Enter uses:"))
    );
    r.enter(0);
    r.settle();
    assert_eq!(r.row(0), "Press your Morse key now");
    assert!(
        r.rows().contains(&"Enter uses: CTR2-MIDI".to_owned()),
        "{:?}",
        r.rows()
    );
    r.escape();
    r.done();
}

#[test]
fn ready_is_said_when_every_input_is_suspect() {
    let mut r = rig(vec![sea()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let said = r.all_said();
    assert!(
        said.contains(&format!("Ready. Press your Morse key now. One input not opened. Enter on its row tries it: {SEA_NAME}.")),
        "{said}"
    );
    r.escape();
    r.done();
}

#[test]
fn enter_on_the_listening_row_says_how() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    let mark = r.mark();
    r.enter(0);
    assert!(r.said_since(mark)[0].starts_with("Press your Morse key. Arrows move."));
    let mark = r.mark();
    r.key(ListKey::Details);
    assert!(r.said_since(mark)[0].starts_with("Press your Morse key. Arrows move."));
    assert_eq!(r.title(), "Set up a Morse key");
    r.escape();
    r.done();
}

// ----- Saving ----------------------------------------------------------

#[test]
fn saved_input_shows_in_the_settings_row_at_once() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.send(CTR2, &DIT);
    r.enter(r.row_starting("Enter uses, heard dit: CTR2-MIDI"));
    assert_eq!(r.app.settings().speech.cw.midi_input, CTR2);
    assert_eq!(r.app.settings().speech.cw.midi_input_name, "CTR2-MIDI");
    let said = r.all_said();
    assert!(
        said.contains("Saved: Morse key input CTR2-MIDI. CW keying is off."),
        "{said}"
    );
    // The keying row says the input when keying is on.
    r.act(ActionId::CwKeying);
    r.settle();
    assert!(
        r.app.cw_keying_now().contains("CTR2-MIDI"),
        "{}",
        r.app.cw_keying_now()
    );
    r.act(ActionId::CwKeying);
    r.done();
}

#[test]
fn mouse_row_saves_mouse_keying() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    r.enter(r.row_starting("Enter uses the mouse buttons"));
    assert!(r.app.settings().speech.cw.mouse_keying);
    assert!(
        r.all_said()
            .contains("Saved: mouse keying on. Left button dit"),
        "{}",
        r.all_said()
    );
    r.done();
}

#[test]
fn automatic_row_clears_the_input() {
    let mut s = Settings::default();
    s.speech.cw.midi_input = CTR2.into();
    let mut r = rig_with(s, vec![ctr2()], Some(CwFrontend::app()));
    r.act(ActionId::CwSetupKey);
    r.enter(r.row_starting("Enter: automatic MIDI input"));
    assert_eq!(r.app.settings().speech.cw.midi_input, "");
    assert!(
        r.all_said().contains("Saved: automatic MIDI input."),
        "{}",
        r.all_said()
    );
    r.done();
}

// ----- The learn step --------------------------------------------------

fn learning(settings: Settings) -> Rig {
    let mut r = rig_with(settings, vec![ctr2()], Some(CwFrontend::app()));
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.send(CTR2, &[0x92, 60, 100]);
    r.enter(r.row_starting("Enter learns note 60: CTR2-MIDI"));
    r
}

#[test]
fn unmapped_note_opens_the_learn_step() {
    let r = learning(Settings::default());
    assert_eq!(r.title(), "Dit and dah");
    assert_eq!(
        r.rows(),
        vec![
            "Dit: note 60",
            "Dah: press it. Straight key: Enter",
            "Enter: save straight key and input: CTR2-MIDI",
            "Enter: start again",
            "Enter: back to the inputs",
            "Enter: close this list",
        ]
    );
    assert_eq!(r.focus(), 1);
    assert!(
        r.all_said()
            .contains("Dit and dah. Press the dit side, then the dah side.")
    );
    r.done();
}

#[test]
fn learn_walks_dit_then_dah_then_saves() {
    let mut r = learning(Settings::default());
    r.send(CTR2, &[0x92, 62, 100]);
    assert!(r.all_said().contains("Dah: note 62. Enter saves both."));
    assert_eq!(r.focus(), 2);
    assert_eq!(r.row(2), "Enter: save dit, dah and input: CTR2-MIDI");
    r.key(ListKey::Enter);
    let cw = &r.app.settings().speech.cw;
    assert_eq!((cw.dit_note, cw.dah_note), (60, 62));
    assert_eq!(cw.midi_input, CTR2);
    assert!(
        r.all_said()
            .contains("Saved: dit note 60, dah 62, input CTR2-MIDI."),
        "{}",
        r.all_said()
    );
    assert!(r.app.list_model().is_none());
    r.done();
}

#[test]
fn learn_focus_stays_once_the_user_moved() {
    let mut r = learning(Settings::default());
    r.key(ListKey::End);
    let focus = r.focus();
    r.send(CTR2, &[0x92, 62, 100]);
    assert_eq!(r.focus(), focus);
    assert!(r.all_said().contains("Dah: note 62. Enter saves both."));
    r.escape();
    r.done();
}

#[test]
fn learn_saves_a_straight_key() {
    let mut r = learning(Settings::default());
    r.key(ListKey::Enter);
    assert_eq!(r.app.settings().speech.cw.straight_note, 60);
    assert!(
        r.all_said()
            .contains("Saved: straight key note 60, input CTR2-MIDI.")
    );
    r.done();
}

#[test]
fn learn_refuses_the_same_note_and_other_sources() {
    let mut r = learning(Settings::default());
    r.stand_in.pass(Duration::from_millis(200));
    r.send(CTR2, &[0x92, 60, 100]);
    assert!(
        r.all_said()
            .contains("Same as the dit: note 60. Press the other side."),
        "{}",
        r.all_said()
    );
    assert_eq!(r.row(1), "Dah: press it. Straight key: Enter");
    assert_eq!(r.press_key("KeyQ", Instant::now()), KeyVerdict::Taken);
    assert!(r.all_said().contains("Ignored: not from this input."));
    r.escape();
    r.done();
}

#[test]
fn learn_sets_the_channel_only_when_it_must() {
    let mut r = learning(Settings::default());
    r.key(ListKey::Enter);
    assert_eq!(r.app.settings().speech.cw.midi_channel, 0);
    let mut s = Settings::default();
    s.speech.cw.midi_channel = 1;
    let mut r = learning(s);
    r.key(ListKey::Enter);
    assert_eq!(r.app.settings().speech.cw.midi_channel, 3);
    r.done();
}

#[test]
fn learn_with_swap_on_writes_the_notes_the_other_way() {
    let mut r = learning(swapped());
    r.send(CTR2, &[0x92, 62, 100]);
    r.key(ListKey::Enter);
    let cw = &r.app.settings().speech.cw;
    assert_eq!((cw.dit_note, cw.dah_note), (62, 60));
    r.done();
}

#[test]
fn learned_bracket_pair_saves_the_brackets_preset() {
    let mut s = Settings::default();
    s.speech.cw.keys_preset = CwKeys::Off;
    let mut r = rig_with(s, vec![], Some(CwFrontend::app()));
    r.act(ActionId::CwSetupKey);
    r.press_key("BracketLeft", Instant::now());
    r.enter(r.row_starting("Enter learns keys, heard left bracket"));
    r.press_key("BracketRight", Instant::now());
    r.key(ListKey::Enter);
    assert_eq!(r.app.settings().speech.cw.keys_preset, CwKeys::Brackets);
    assert!(
        r.all_said()
            .contains("Saved: keys. Dit left bracket, dah right bracket.")
    );
    r.done();
}

#[test]
fn learned_other_keys_save_as_custom() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    r.press_key("KeyZ", Instant::now());
    r.enter(r.row_starting("Enter learns keys, heard Z"));
    r.press_key("KeyX", Instant::now());
    r.key(ListKey::Enter);
    let cw = &r.app.settings().speech.cw;
    assert_eq!(cw.keys_preset, CwKeys::Custom);
    assert_eq!(
        (cw.keys_dit.as_str(), cw.keys_dah.as_str()),
        ("KeyZ", "KeyX")
    );
    assert_eq!(cw.keys_straight, "");
    r.done();
}

#[test]
fn mapped_key_says_it_is_already_a_morse_key() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    r.press_key("BracketLeft", Instant::now());
    let row = r.row_starting("Already a Morse key: left bracket");
    let mark = r.mark();
    r.enter(row);
    assert!(
        r.said_since(mark)[0].starts_with("Keys are set: Control, brackets. Nothing to change.")
    );
    r.escape();
    r.done();
}

#[test]
fn learn_goes_back_when_its_input_leaves() {
    let mut r = learning(Settings::default());
    r.set_ports(vec![]);
    r.settle();
    assert!(
        r.all_said().contains("Disconnected: CTR2-MIDI."),
        "{}",
        r.all_said()
    );
    assert_eq!(r.title(), "Set up a Morse key");
    r.escape();
    r.done();
}

// ----- The chooser -----------------------------------------------------

#[test]
fn chooser_opens_nothing() {
    let mut r = rig(vec![ctr2(), volt()]);
    r.act(ActionId::CwChooseInput);
    r.settle();
    assert!(r.opens().is_empty(), "{:?}", r.opens());
    assert!(
        r.all_said()
            .contains("Choose a Morse key input. Enter acts on a row.")
    );
    r.escape();
    r.done();
}

#[test]
fn chooser_marks_and_focuses_the_chosen_row() {
    let mut r = rig(vec![ctr2(), volt()]);
    r.act(ActionId::CwChooseInput);
    assert_eq!(r.row(1), "Chosen: automatic MIDI input");
    assert_eq!(r.focus(), 1);
    r.escape();
    r.app
        .set_setting("speech.cw.midi_input", serde_json::json!("off"))
        .unwrap();
    r.act(ActionId::CwChooseInput);
    assert_eq!(r.row(2), "Chosen: no MIDI input");
    assert_eq!(r.focus(), 2);
    r.escape();
    r.app
        .set_setting("speech.cw.midi_input", serde_json::json!(VOLT))
        .unwrap();
    r.act(ActionId::CwChooseInput);
    let row = r.row_starting("Chosen: Volt 4");
    assert_eq!(r.focus(), row);
    let mark = r.mark();
    r.enter(row);
    assert_eq!(r.said_since(mark)[0], "Already chosen. Nothing to change.");
    r.escape();
    r.done();
}

#[test]
fn chooser_no_midi_input_saves_off() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwChooseInput);
    r.enter(2);
    assert_eq!(r.app.settings().speech.cw.midi_input, "off");
    r.escape();
    r.done();
}

#[test]
fn chooser_stays_open_after_enter() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwChooseInput);
    let row = r.row_starting("Enter chooses: CTR2-MIDI");
    r.enter(row);
    assert_eq!(r.title(), "Choose a Morse key input");
    assert_eq!(r.row(row), "Chosen: CTR2-MIDI");
    assert_eq!(r.focus(), row);
    assert_eq!(r.app.settings().speech.cw.midi_input, CTR2);
    r.escape();
    r.done();
}

#[test]
fn chooser_follows_the_copy() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwChooseInput);
    r.settle();
    r.set_ports(vec![ctr2(), volt()]);
    r.settle();
    assert!(r.all_said().contains("Connected, row"), "{}", r.all_said());
    assert!(
        r.rows().contains(&"Enter chooses: Volt 4".to_owned()),
        "{:?}",
        r.rows()
    );
    r.set_ports(vec![volt()]);
    r.settle();
    assert!(r.all_said().contains("Disconnected: CTR2-MIDI."));
    r.escape();
    r.done();
}

#[test]
fn chooser_enter_on_a_departed_row_saves_nothing() {
    let mut r = rig(vec![ctr2(), volt()]);
    r.act(ActionId::CwChooseInput);
    let row = r.row_starting("Enter chooses: Volt 4");
    r.app.set_device_lists(vec![ctr2()]);
    r.enter(row);
    assert_eq!(r.app.settings().speech.cw.midi_input, "");
    assert!(
        r.all_said()
            .contains("Not connected any more. Nothing saved: Volt 4.")
    );
    r.escape();
    r.done();
}

#[test]
fn chooser_steps_the_keys_and_flips_the_mouse() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwChooseInput);
    let keys = r.row_starting("Keys: Control, brackets. Enter changes");
    r.enter(keys);
    assert_eq!(r.app.settings().speech.cw.keys_preset, CwKeys::Control);
    assert_eq!(r.row(keys), "Keys: Control. Enter changes");
    let mouse = r.row_starting("Mouse buttons: off. Enter turns on");
    r.enter(mouse);
    assert!(r.app.settings().speech.cw.mouse_keying);
    assert_eq!(r.row(mouse), "Mouse buttons: on. Enter turns off");
    r.escape();
    // From custom: own keys stay saved.
    r.app
        .set_setting("speech.cw.keys_preset", serde_json::json!("custom"))
        .unwrap();
    r.act(ActionId::CwChooseInput);
    let mark = r.mark();
    r.enter(r.row_starting("Keys: own keys"));
    assert!(r.said_since(mark)[0].starts_with("Own keys stay saved."));
    assert_eq!(
        r.app.settings().speech.cw.keys_preset,
        CwKeys::ControlAndBrackets
    );
    r.escape();
    r.done();
}

#[test]
fn chooser_rows_not_available_change_nothing() {
    let (mut app, said) = app_with(Settings::default());
    app.dispatch(Command::Action(ActionId::CwChooseInput));
    let rows = app.list_model().unwrap().items.clone();
    let keys = rows
        .iter()
        .position(|r| r == "Keyboard keys: not available here")
        .unwrap();
    let mouse = rows
        .iter()
        .position(|r| r == "Mouse buttons: not available here")
        .unwrap();
    let midi = rows
        .iter()
        .position(|r| r == "MIDI inputs: not available here")
        .unwrap();
    let before = app.settings().clone();
    for row in [keys, mouse, midi] {
        app.dispatch(Command::Choose(row));
    }
    assert_eq!(*app.settings(), before);
    let all: Vec<String> = said.lock().log.iter().map(|(t, _)| t.clone()).collect();
    assert!(
        all.contains(&"Keyboard keys: not available here.".to_owned()),
        "{all:?}"
    );
    app.dispatch(Command::ListKey(ListKey::Escape));
    assert!(!system_reached());
}

#[test]
fn no_test_reaches_the_system() {
    let mut r = rig(vec![ctr2()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    r.escape();
    r.act(ActionId::CwChooseInput);
    r.escape();
    let _ = keying_on(Settings::default());
    r.done();
}

// ----- The review's fix round ------------------------------------------

/// Must fix 1: Enter acts on the row in focus, even when the listener's
/// waiting news takes away an input above it first.
#[test]
fn enter_acts_on_its_row_when_an_input_above_it_left_first() {
    let mut r = rig(vec![odd(), volt()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let mouse = r.row_starting("Enter uses the mouse buttons");
    // Odd Synth is unplugged; the watch notices and its "Left" waits in
    // setup's channel, not yet taken in by a tick.
    r.set_ports(vec![volt()]);
    r.inputs.tick();
    let mark = r.mark();
    r.enter(mouse);
    let said = r.said_since(mark).join(" | ");
    assert!(said.contains("Disconnected: Odd Synth."), "{said}");
    assert!(r.app.settings().speech.cw.mouse_keying, "{said}");
    assert!(said.contains("Saved: mouse keying on."), "{said}");
    assert!(!said.contains("Saved: automatic MIDI input"), "{said}");
    r.done();
}

/// Must fix 1, the keys row: never the mouse row below it.
#[test]
fn enter_on_the_keys_row_never_saves_the_mouse() {
    let mut r = rig(vec![odd(), volt()]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let keys = r.row_starting("Keys:");
    r.set_ports(vec![volt()]);
    r.inputs.tick();
    r.enter(keys);
    assert!(!r.app.settings().speech.cw.mouse_keying);
    assert_eq!(r.title(), "Set up a Morse key");
    r.escape();
    r.done();
}

/// Should fix 1: a letter typed into the palette opened over setup goes
/// to the palette, at once, not a tick later.
#[test]
fn a_prompt_over_setup_gets_its_keys_at_once() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    r.act(ActionId::CommandPalette);
    assert!(r.app.prompt_model().is_some());
    let mark = r.mark();
    assert_eq!(r.press_key("KeyF", Instant::now()), KeyVerdict::Pass);
    assert!(!r.app.cw_mouse_live());
    let at = Instant::now();
    assert!(!r.app.cw_mouse(Some(MouseButton::Left), true, at));
    let said = r.said_since(mark).join(" | ");
    assert!(!said.contains("Heard"), "{said}");
    assert!(!system_reached());
}

/// Should fix 2: a save that fails part way puts back what it changed,
/// and says "Nothing was saved."
#[test]
fn a_save_that_fails_part_way_puts_everything_back() {
    let mut r = learning(Settings::default());
    // Every Morse setting; the list of recently changed settings is a
    // note of what was touched, not a setting the save changed.
    let before = r.app.settings().speech.cw.clone();
    r.send(CTR2, &[0x92, 62, 100]);
    r.app.cw_setup_fail_setting("speech.cw.dah_note", false);
    let mark = r.mark();
    r.key(ListKey::Enter);
    let said = r.said_since(mark).join(" | ");
    assert!(said.contains("Nothing was saved."), "{said}");
    assert_eq!(r.app.settings().speech.cw, before);
    assert_eq!(r.title(), "Dit and dah");
    let mark = r.mark();
    r.escape();
    assert!(r.said_since(mark).join(" ").contains("Nothing changed."));
    r.done();
}

/// Should fix 2: when a setting cannot be put back, each one still
/// changed is named, and the input was saved before the notes, so keying
/// never has the new notes on the old input.
#[test]
fn a_failed_put_back_names_each_setting_still_changed() {
    let mut r = learning(Settings::default());
    let before = r.app.settings().speech.cw.clone();
    r.send(CTR2, &[0x92, 62, 100]);
    r.app.cw_setup_fail_setting("speech.cw.dit_note", true);
    let mark = r.mark();
    r.key(ListKey::Enter);
    let said = r.said_since(mark).join(" | ");
    assert!(
        said.contains("Not all was put back. Still changed:"),
        "{said}"
    );
    assert!(!said.contains("Nothing was saved."), "{said}");
    let cw = &r.app.settings().speech.cw;
    // The input went first and stayed; the notes were never changed.
    assert_eq!(cw.midi_input, CTR2);
    assert_eq!(
        (cw.dit_note, cw.dah_note),
        (before.dit_note, before.dah_note)
    );
    assert_eq!(r.title(), "Dit and dah");
    let mark = r.mark();
    r.escape();
    let closing = r.said_since(mark).join(" ");
    assert!(!closing.contains("Nothing changed."), "{closing}");
    r.done();
}

fn twin(k: u32, name: &str) -> MidiPort {
    port(&format!("name#{k}:{name}"), name)
}

/// Should fix 3: two suspect inputs of one name with no identity of their
/// own: neither is opened for the other, and Enter on one says so.
#[test]
fn twins_are_never_opened_one_for_the_other() {
    let bt = "Key (Bluetooth MIDI)";
    let mut r = rig(vec![twin(1, bt), twin(2, bt)]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    assert!(r.opens().is_empty(), "{:?}", r.opens());
    let row = r.row_starting("Enter tries:");
    let mark = r.mark();
    r.enter(row);
    r.settle();
    let said = r.said_since(mark).join(" | ");
    assert!(
        said.contains("Two inputs share this name. Not opened:"),
        "{said}"
    );
    assert!(r.opens().is_empty(), "{:?}", r.opens());
    r.escape();
    r.done();
}

/// Should fix 3: twins that are not suspect are opened together.
#[test]
fn twins_that_may_be_opened_are_opened_together() {
    let mut r = rig(vec![twin(1, "Pad"), twin(2, "Pad")]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let mut opens = r.opens();
    opens.sort();
    assert_eq!(opens, vec!["open name#1:Pad", "open name#2:Pad"]);
    r.escape();
    r.done();
}

/// Should fix 5: after the silence, a letter says how to listen again,
/// not that keys cannot key.
#[test]
fn a_letter_after_the_silence_says_how_to_listen_again() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    let t0 = Instant::now();
    r.tick_at(t0);
    r.tick_at(t0 + Duration::from_secs(60));
    let mark = r.mark();
    r.key(ListKey::Char('q'));
    assert_eq!(
        r.said_since(mark),
        vec!["Not listening now. Enter on row 1 listens again."]
    );
    r.escape();
    r.done();
}

/// Should fix 5: a press with AltGr passes setup, and its letter is not
/// answered with "cannot key here".
#[test]
fn an_altgr_letter_is_not_said_to_be_unable_to_key() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    let altgr = KeyMods {
        control: true,
        alt: true,
        ..KeyMods::default()
    };
    let q = KeyName::parse("KeyQ").unwrap();
    let at = Instant::now();
    assert_eq!(
        r.app.cw_key(Some(q), KeyPhase::Press, altgr, at),
        KeyVerdict::Pass
    );
    let mark = r.mark();
    r.key(ListKey::Char('@'));
    assert!(r.said_since(mark).is_empty(), "{:?}", r.said_since(mark));
    r.escape();
    r.done();
}

/// Small: the MIDI learn step's save row says the input is saved too.
#[test]
fn the_learn_save_row_names_the_input() {
    let mut r = learning(Settings::default());
    assert_eq!(r.row(2), "Enter: save straight key and input: CTR2-MIDI");
    r.send(CTR2, &[0x92, 62, 100]);
    assert_eq!(r.row(2), "Enter: save dit, dah and input: CTR2-MIDI");
    r.escape();
    r.done();
}

/// Small: a name with a control character is shown on one line, and an
/// empty name shows the identity.
#[test]
fn odd_device_names_are_shown_plainly() {
    let mut r = rig(vec![
        port("usb-tab", "Tab\tKey\nTwo"),
        port("usb-empty", ""),
    ]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    let rows = r.rows();
    assert!(
        rows.iter().any(|x| x == "Enter uses: Tab Key Two"),
        "{rows:?}"
    );
    assert!(
        rows.iter().any(|x| x == "Enter uses: usb-empty"),
        "{rows:?}"
    );
    assert!(
        rows.iter().all(|x| !x.chars().any(char::is_control)),
        "{rows:?}"
    );
    r.escape();
    r.done();
}

/// Beta 7 (B2): once something is saved, the find list has a row for the
/// keying speed. It names the speed in words; Left and Right step it by
/// one and say it, with the list kept where it is; Enter says how; and
/// the closing line names the speed the key will key at.
#[test]
fn the_speed_row_steps_and_names_the_keying_speed() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    r.settle();
    assert!(
        r.rows().iter().all(|x| !x.starts_with("Keying speed")),
        "no speed row before a save: {:?}",
        r.rows()
    );
    r.escape();
    // A choice saved in the chooser, then back to the find list.
    r.act(ActionId::CwChooseInput);
    r.enter(2);
    assert_eq!(r.app.settings().speech.cw.midi_input, "off");
    let find = r.row_starting("Enter: find my key");
    r.enter(find);
    r.settle();
    let row = r.row_starting("Keying speed:");
    assert_eq!(r.row(row), "Keying speed: 12 words per minute");
    for _ in 0..r.rows().len() {
        if r.focus() == row {
            break;
        }
        r.key(if r.focus() < row {
            ListKey::Down
        } else {
            ListKey::Up
        });
    }
    assert_eq!(r.focus(), row);
    let mark = r.mark();
    r.key(ListKey::Right);
    assert_eq!(
        r.app.settings().speech.cw.keying_wpm,
        textweaver_app::store::CwOrSame::Own(13)
    );
    assert!(
        r.said_since(mark)
            .iter()
            .any(|s| s.contains("Keying speed 13.")),
        "{:?}",
        r.said_since(mark)
    );
    assert_eq!(r.focus(), row);
    assert_eq!(r.row(row), "Keying speed: 13 words per minute");
    r.key(ListKey::Left);
    r.key(ListKey::Left);
    assert_eq!(r.row(row), "Keying speed: 11 words per minute");
    let mark = r.mark();
    r.enter(row);
    assert!(
        r.said_since(mark)
            .iter()
            .any(|s| s.contains("Left and Right change the keying speed.")),
        "{:?}",
        r.said_since(mark)
    );
    let mark = r.mark();
    r.escape();
    let closing = r.said_since(mark).join(" ");
    assert!(closing.contains("Keying speed 11."), "{closing}");
    r.done();
}

// ----- The tap question (beta 8) ----------------------------------------

/// The learn step for keys with Z heard as the dit and X as the dah.
fn learned_z_and_x() -> Rig {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    r.press_key("KeyZ", Instant::now());
    r.enter(r.row_starting("Enter learns keys, heard Z"));
    r.press_key("KeyX", Instant::now());
    r
}

/// C1: once keys are heard, the question and its three answers follow
/// the save row, which still saves at once as held keys.
#[test]
fn the_tap_question_follows_the_save_row() {
    let r = learned_z_and_x();
    let ask = r.row_starting("Tap keying. Does this key send press and release together");
    assert_eq!(r.row(ask + 1), "Check it for me");
    assert!(r.row(ask + 2).starts_with("Yes, use tap keying"));
    assert!(r.row(ask + 3).starts_with("No"));
    assert!(r.row(ask - 1).starts_with("Enter: save dit and dah"));
    r.done();
}

/// C1: "Yes, use tap keying" saves both keys as tap keys.
#[test]
fn yes_saves_tap_keys() {
    let mut r = learned_z_and_x();
    r.enter(r.row_starting("Yes, use tap keying"));
    let cw = &r.app.settings().speech.cw;
    assert_eq!(cw.keys_preset, CwKeys::Custom);
    assert_eq!(
        (cw.keys_dit.as_str(), cw.keys_dah.as_str()),
        ("KeyZ", "KeyX")
    );
    assert_eq!(cw.keys_dit_action, textweaver_app::store::CwKeyAction::Tap);
    assert_eq!(cw.keys_dah_action, textweaver_app::store::CwKeyAction::Tap);
    assert!(
        r.all_said().contains("Saved: tap keys. Dit Z, dah X."),
        "{}",
        r.all_said()
    );
    r.done();
}

/// C1: "No" saves held keys, as the save row does.
#[test]
fn no_saves_held_keys() {
    let mut r = learned_z_and_x();
    r.enter(r.row_starting("No: Enter saves as held keys"));
    let cw = &r.app.settings().speech.cw;
    assert_eq!(
        (cw.keys_dit.as_str(), cw.keys_dah.as_str()),
        ("KeyZ", "KeyX")
    );
    assert_eq!(cw.keys_dit_action, textweaver_app::store::CwKeyAction::Hold);
    r.done();
}

/// C1, R7: "Check it for me" reads five presses that came with their
/// releases: instant, so tap keying is turned on and the keys saved.
#[test]
fn check_it_for_me_finds_an_instant_key() {
    let mut r = learned_z_and_x();
    r.enter(r.row_starting("Check it for me"));
    assert!(
        r.all_said().contains("Press the key 5 times"),
        "{}",
        r.all_said()
    );
    let t0 = Instant::now();
    for i in 0..5 {
        r.press_key("KeyZ", t0 + Duration::from_millis(300 * i));
    }
    assert!(
        r.all_said().contains("Instant. Tap keying is turned on."),
        "{}",
        r.all_said()
    );
    let cw = &r.app.settings().speech.cw;
    assert_eq!(cw.keys_dit_action, textweaver_app::store::CwKeyAction::Tap);
    assert_eq!(cw.keys_dah, "KeyX");
    r.done();
}

/// C1: a key held a while each press keeps hold keying, and nothing is
/// saved until a row is chosen.
#[test]
fn check_it_for_me_keeps_hold_for_a_key_that_holds() {
    let mut r = learned_z_and_x();
    let before = r.app.settings().clone();
    r.enter(r.row_starting("Check it for me"));
    let z = KeyName::parse("KeyZ").unwrap();
    let t0 = Instant::now();
    for i in 0..5 {
        let at = t0 + Duration::from_millis(400 * i);
        r.app
            .cw_key(Some(z), KeyPhase::Press, KeyMods::default(), at);
        r.app.cw_key(
            Some(z),
            KeyPhase::Release,
            KeyMods::default(),
            at + Duration::from_millis(90),
        );
    }
    assert!(
        r.all_said()
            .contains("Key reports holds. Hold keying kept."),
        "{}",
        r.all_said()
    );
    assert_eq!(*r.app.settings(), before);
    r.done();
}

/// R6: a straight key cannot tap; the setup says why and saves nothing.
#[test]
fn a_straight_key_is_refused_tap_keying() {
    let mut r = rig(vec![]);
    r.act(ActionId::CwSetupKey);
    r.press_key("KeyZ", Instant::now());
    r.enter(r.row_starting("Enter learns keys, heard Z"));
    let before = r.app.settings().clone();
    let mark = r.mark();
    r.enter(r.row_starting("Yes, use tap keying"));
    assert!(
        r.said_since(mark)
            .iter()
            .any(|s| s.starts_with("Refused: a straight key cannot tap.")),
        "{:?}",
        r.said_since(mark)
    );
    assert_eq!(*r.app.settings(), before);
    r.escape();
    r.done();
}
