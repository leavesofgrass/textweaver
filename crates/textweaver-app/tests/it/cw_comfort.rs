//! The Morse key comfort check (beta 7, D11 as K7 rules it): the list's
//! rows and words, accepting and leaving a suggestion, Escape changing
//! nothing, nothing keyed reaching the document, and settings per key.
//! Keying runs stepped, with no thread, and every press is given with its
//! time; the speech double has no audio device, so nothing is played.

use std::time::{Duration, Instant};

use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::cw_source::{CwFrontend, KeyMods, KeyName, KeyPhase};
use textweaver_app::formats::{LoadOptions, Registry, Source};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{CW_MIDI_OFF, CwKeyer, CwKeys, CwOrSame, DocKey, Settings};
use textweaver_app::testing::{morse_features_on, recording_service};
use textweaver_app::{App, AppConfig, Command, ListKey};

type Said = Shared<LogAnnouncer>;

struct Rig {
    app: App,
    said: Said,
    /// The time of the last tick.
    at: Instant,
}

/// An app in edit mode over a one-line document, keying stepped, with the
/// textweaver app's frontend, with Morse code features on.
fn rig(mut settings: Settings) -> Rig {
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
    assert!(app.is_editing());
    app.cw_keying_stepped();
    app.set_cw_frontend(CwFrontend::app());
    Rig {
        app,
        said,
        at: Instant::now(),
    }
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// At 20 words per minute, a unit is 60 milliseconds.
fn at_20() -> Settings {
    let mut s = Settings::default();
    s.speech.cw.keying_wpm = CwOrSame::Own(20);
    s
}

fn straight() -> Settings {
    let mut s = at_20();
    s.speech.cw.keyer = CwKeyer::Straight;
    s
}

impl Rig {
    fn act(&mut self, a: ActionId) {
        self.app.dispatch(Command::Action(a));
        // The check starts measuring at the real time it opened.
        self.at = self.at.max(Instant::now());
    }
    fn enter(&mut self, row: usize) {
        self.app.dispatch(Command::Choose(row));
    }
    fn escape(&mut self) {
        self.app.dispatch(Command::ListKey(ListKey::Escape));
    }
    /// Ticks every 5 milliseconds for `n` milliseconds.
    fn wait(&mut self, n: u64) {
        for _ in 0..n / 5 {
            self.at += ms(5);
            self.app.tick(self.at);
        }
    }
    fn contact(&mut self, k: KeyName, phase: KeyPhase) {
        let _ = self.app.cw_key(Some(k), phase, KeyMods::default(), self.at);
    }
    /// Holds `k` for `held` milliseconds, then leaves it open for `gap`.
    fn press(&mut self, k: KeyName, held: u64, gap: u64) {
        self.contact(k, KeyPhase::Press);
        self.wait(held);
        self.contact(k, KeyPhase::Release);
        self.wait(gap);
    }
    /// Ten presses of `k`, then a second for the check to move on.
    fn ten(&mut self, k: KeyName, held: u64, gap: u64) {
        for _ in 0..10 {
            self.press(k, held, gap);
        }
        self.wait(1000);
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
    fn said_since(&self, mark: usize) -> Vec<String> {
        self.said()[mark..].to_vec()
    }
    fn text(&self) -> String {
        self.app
            .edit_session()
            .unwrap()
            .editor()
            .unwrap()
            .text()
            .to_string()
    }
}

const DIT: KeyName = KeyName::BRACKET_LEFT;
const DAH: KeyName = KeyName::BRACKET_RIGHT;

/// Every row leads with its meaning inside 40 characters: its first
/// sentence, units and all, fits.
fn meaning_first(rows: &[String]) {
    for r in rows {
        let lead = r.find(". ").map_or(r.as_str(), |i| &r[..=i]);
        assert!(
            lead.chars().count() <= 40,
            "a row's first sentence is past 40 characters: {r:?}"
        );
    }
}

#[test]
fn even_presses_find_one_element_each_and_suggest_nothing() {
    let mut r = rig(at_20());
    r.act(ActionId::CwComfortCheck);
    assert_eq!(r.title(), "Morse key comfort check");
    assert!(r.app.cw_keying_active(), "the check keys with keying on");
    assert_eq!(
        r.rows(),
        [
            "Step 1 of 2: ten dits",
            "Presses so far: 0",
            "Enter: next step now",
            "Enter: leave, nothing changed",
        ]
    );
    assert!(
        r.said().iter().any(|s| s
            == "Comfort check. Send one dit, ten times. Pause between. Escape leaves, nothing changed."),
        "{:?}",
        r.said()
    );
    for _ in 0..3 {
        r.press(DIT, 40, 360);
    }
    assert_eq!(r.rows()[1], "Presses so far: 3");
    r.ten(DIT, 40, 360);
    assert_eq!(r.rows()[0], "Step 2 of 2: ten dahs", "{:?}", r.rows());
    r.ten(DAH, 100, 500);
    let rows = r.rows();
    assert_eq!(
        rows,
        [
            "Dits: 40 milliseconds typical. Shortest 40.",
            "Dits: one element for each press. Good.",
            "Dahs: 100 milliseconds typical. Shortest 100.",
            "Dahs: one element for each press. Good.",
            "Bounce: none seen.",
            "No change suggested.",
            "Enter: close the comfort check",
        ]
    );
    meaning_first(&rows);
    assert!(
        r.said()
            .iter()
            .any(|s| s == "Results ready. No change suggested.")
    );
    // Keying was off before: it is off again, and nothing was typed.
    assert!(!r.app.cw_keying_active());
    assert_eq!(r.text(), "Log:\n");
    let mark = r.said().len();
    r.enter(6);
    assert!(r.app.list_model().is_none());
    assert_eq!(
        r.said_since(mark),
        ["Comfort check closed. Nothing changed."]
    );
}

/// A slow hand on fast paddles: each dit press, held 130 milliseconds,
/// sent two dits at 20 words per minute (the second begins at 120). The
/// check suggests a slower speed and, as the other cure, a repeat pause;
/// one is set by Enter, the rest left, and Apply all says what it sets.
#[test]
fn a_slow_hand_is_offered_a_slower_speed_and_a_repeat_pause() {
    let mut r = rig(at_20());
    r.act(ActionId::CwComfortCheck);
    r.ten(DIT, 130, 500);
    r.ten(DAH, 100, 500);
    let rows = r.rows();
    meaning_first(&rows);
    assert!(
        rows.contains(&"Dits: 10 of 10 presses sent 2 or more.".to_owned()),
        "{rows:?}"
    );
    let speed = r.row_starting("Keying at ");
    let pause = r.row_starting("Repeat pause");
    // 2400 / 130 is 18.5: at 18 a second dit would begin at 133.
    assert_eq!(
        rows[speed],
        "Keying at 18 words per minute. Now 20. Enter sets it."
    );
    assert_eq!(
        rows[pause],
        "Repeat pause to 20 milliseconds. Now 0. Enter sets it."
    );
    let all = r.row_starting("Apply all:");
    assert_eq!(
        rows[all],
        "Apply all: 1 change. Keying speed 18 words per minute. Enter sets it."
    );
    // The focus starts on the first suggestion.
    assert_eq!(r.focus(), speed);
    // Nothing changed yet.
    assert_eq!(r.app.settings().speech.cw.keying_wpm, CwOrSame::Own(20));
    r.enter(pause);
    assert_eq!(r.app.settings().speech.cw.repeat_pause_ms, 20);
    assert_eq!(r.rows()[pause], "Set: repeat pause 20 milliseconds.");
    assert_eq!(r.focus(), pause, "the focus stays on the row");
    assert_eq!(r.app.settings().speech.cw.keying_wpm, CwOrSame::Own(20));
    // Apply all now sets only what is left.
    r.enter(all);
    assert_eq!(r.app.settings().speech.cw.keying_wpm, CwOrSame::Own(18));
    assert_eq!(r.rows()[speed], "Set: keying speed 18 words per minute.");
    assert_eq!(r.rows()[all], "Apply all: nothing left to set");
    let mark = r.said().len();
    r.escape();
    assert!(r.app.list_model().is_none());
    assert_eq!(r.said_since(mark), ["Comfort check closed."]);
    assert_eq!(r.text(), "Log:\n");
}

#[test]
fn escape_while_measuring_changes_nothing() {
    let mut r = rig(at_20());
    let before = r.app.settings().clone();
    r.act(ActionId::CwComfortCheck);
    for _ in 0..6 {
        r.press(DIT, 150, 300);
    }
    let mark = r.said().len();
    r.escape();
    assert!(r.app.list_model().is_none());
    assert_eq!(r.said_since(mark), ["Comfort check left. Nothing changed."]);
    assert!(!r.app.cw_keying_active(), "keying is put back off");
    assert_eq!(r.app.settings(), &before);
    assert_eq!(r.text(), "Log:\n");
    // Keying works as before afterwards.
    r.act(ActionId::CwKeying);
    assert!(r.app.cw_keying_active());
}

#[test]
fn keying_on_before_stays_on_after() {
    let mut r = rig(at_20());
    r.act(ActionId::CwKeying);
    assert!(r.app.cw_keying_active());
    r.act(ActionId::CwComfortCheck);
    r.enter(3);
    assert!(r.app.list_model().is_none());
    assert!(r.app.cw_keying_active());
}

#[test]
fn too_few_presses_give_a_plain_answer_and_no_suggestion() {
    let mut r = rig(at_20());
    r.act(ActionId::CwComfortCheck);
    for _ in 0..3 {
        r.press(DIT, 150, 400);
    }
    r.enter(2);
    assert_eq!(r.rows()[0], "Step 2 of 2: ten dahs");
    assert_eq!(r.rows()[2], "Enter: finish and read the results");
    r.enter(2);
    assert_eq!(
        r.rows(),
        [
            "Dits: not enough to measure.",
            "Dahs: not enough to measure.",
            "No change suggested.",
            "Enter: close the comfort check",
        ]
    );
}

#[test]
fn a_straight_key_gives_its_dit_its_speed_and_its_dah() {
    let mut r = rig(straight());
    r.act(ActionId::CwComfortCheck);
    assert_eq!(r.rows()[0], "Step 1 of 2: ten short presses");
    // Ten short presses, then ten long ones, apart enough to end each
    // character.
    r.ten(DIT, 100, 700);
    assert_eq!(r.rows()[0], "Step 2 of 2: ten long presses");
    r.ten(DIT, 340, 700);
    let rows = r.rows();
    meaning_first(&rows);
    assert!(
        rows.contains(&"Dit length: 100 milliseconds. About 12 words per minute.".to_owned()),
        "{rows:?}"
    );
    assert!(
        rows.contains(&"Dah length: 3.4 times a dit.".to_owned()),
        "{rows:?}"
    );
    let speed = r.row_starting("Keying at ");
    assert_eq!(
        rows[speed],
        "Keying at 12 words per minute. Now 20. Enter sets it."
    );
    r.enter(speed);
    assert_eq!(r.app.settings().speech.cw.keying_wpm, CwOrSame::Own(12));
    assert_eq!(r.text(), "Log:\n", "nothing keyed reaches the document");
}

/// The owner's trouble: most dit presses short, a few held long enough
/// that the keyer sent two. The overrun is told of and cured, never
/// hidden as "too uneven".
#[test]
fn a_few_overlong_presses_are_told_of_and_cured() {
    let mut r = rig(at_20());
    r.act(ActionId::CwComfortCheck);
    for i in 0..10 {
        // Presses 3, 6 and 9 held 250: two dits each at 20.
        let held = if i % 3 == 2 { 250 } else { 40 };
        r.press(DIT, held, 500);
    }
    r.wait(1000);
    r.ten(DAH, 100, 500);
    let rows = r.rows();
    meaning_first(&rows);
    assert!(!rows.iter().any(|x| x.contains("too uneven")), "{rows:?}");
    assert!(
        rows.iter()
            .any(|x| x.starts_with("Dits: 3 of 10 presses sent 2")
                || x.starts_with("Dits: 4 of 10 presses sent 2")),
        "{rows:?}"
    );
    assert!(rows.iter().any(|x| x.starts_with("Keying at ")), "{rows:?}");
    assert!(
        rows.iter().any(|x| x.starts_with("Repeat pause to ")),
        "{rows:?}"
    );
}

/// A key that sends press and release together, as many page turners do.
#[test]
fn a_key_that_sends_press_and_release_together_is_said_so() {
    let mut r = rig(at_20());
    r.act(ActionId::CwComfortCheck);
    r.ten(DIT, 0, 500);
    r.ten(DAH, 0, 500);
    let rows = r.rows();
    meaning_first(&rows);
    assert!(
        rows.contains(&"Dits: instant. The key sends press and release together.".to_owned()),
        "{rows:?}"
    );
    assert!(
        rows.contains(&"Works as paddles, not as a straight key.".to_owned()),
        "{rows:?}"
    );
    assert!(!rows.iter().any(|x| x.contains("too uneven")), "{rows:?}");
}

/// C2, R7: an instant key is offered tap keying, a row for each side;
/// Enter turns it on for that key only, and "Apply all" never does.
#[test]
fn an_instant_key_is_offered_tap_keying() {
    let mut r = rig(at_20());
    r.act(ActionId::CwComfortCheck);
    r.ten(DIT, 0, 500);
    r.ten(DAH, 0, 500);
    let rows = r.rows();
    meaning_first(&rows);
    let dit = r.row_starting("Turn on tap keying for this key. The dit key");
    r.row_starting("Turn on tap keying for this key. The dah key");
    assert!(!rows.iter().any(|x| x.starts_with("Apply all")), "{rows:?}");
    r.enter(dit);
    let cw = &r.app.settings().speech.cw;
    assert_eq!(cw.keys_dit_action, textweaver_app::store::CwKeyAction::Tap);
    assert_eq!(cw.keys_dah_action, textweaver_app::store::CwKeyAction::Hold);
    assert!(
        r.rows()
            .iter()
            .any(|x| x == "Set: tap keying for the dit key."),
        "{:?}",
        r.rows()
    );
}

/// R7: a key that taps already is measured too, and not offered again.
#[test]
fn tapped_presses_are_measured_and_not_offered_again() {
    let mut s = at_20();
    s.speech.cw.keys_preset = CwKeys::Brackets;
    s.speech.cw.keys_dit_action = textweaver_app::store::CwKeyAction::Tap;
    s.speech.cw.keys_dah_action = textweaver_app::store::CwKeyAction::Tap;
    let mut r = rig(s);
    r.act(ActionId::CwComfortCheck);
    r.ten(DIT, 0, 500);
    r.ten(DAH, 0, 500);
    let rows = r.rows();
    assert!(
        rows.contains(&"Dits: instant. The key sends press and release together.".to_owned()),
        "{rows:?}"
    );
    assert!(
        !rows.iter().any(|x| x.starts_with("Turn on tap keying")),
        "{rows:?}"
    );
}

/// With no source that can key, the check says so and does not open.
#[test]
fn no_key_set_up_says_so_and_opens_nothing() {
    let mut s = at_20();
    s.speech.cw.keys_preset = CwKeys::Off;
    s.speech.cw.mouse_keying = false;
    s.speech.cw.midi_input = CW_MIDI_OFF.into();
    let mut r = rig(s);
    let mark = r.said().len();
    r.act(ActionId::CwComfortCheck);
    assert!(r.app.list_model().is_none());
    assert!(!r.app.cw_keying_active());
    assert_eq!(
        r.said_since(mark),
        ["Error: No Morse key is set up. Use Set up a Morse key first."]
    );
}

/// With settings per key on, a value accepted goes to the key in use.
#[test]
fn an_accepted_value_goes_to_the_key_in_use() {
    let mut s = straight();
    s.speech.cw.profile_per_input = true;
    let mut r = rig(s);
    r.act(ActionId::CwComfortCheck);
    r.ten(DIT, 100, 700);
    r.ten(DIT, 340, 700);
    let speed = r.row_starting("Keying at ");
    r.enter(speed);
    let profiles = &r.app.settings().speech.cw.profiles;
    assert_eq!(
        profiles.get("keys").map(|p| p.keying_wpm),
        Some(CwOrSame::Own(12)),
        "{profiles:?}"
    );
}
