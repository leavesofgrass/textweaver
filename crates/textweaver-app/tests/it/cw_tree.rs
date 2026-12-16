//! The Morse code tree (beta 7, plan task 3.6): a list of six rows that
//! walks the code table by keyboard, by Morse key and by clicking. Keying
//! runs stepped, with no thread: each contact is given with its time and
//! each tick runs a pass at its time. The speech doubles have no audio
//! device, so no sidetone starts and nothing is played; the CW engine for
//! sound is a recording double.

use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use textweaver_app::a11y::{LogAnnouncer, Priority, Shared};
use textweaver_app::cw_source::{CwFrontend, KeyMods, KeyName, KeyPhase, KeyVerdict};
use textweaver_app::engines::cw::SidetoneStatus;
use textweaver_app::formats::{LoadOptions, Registry, Source};
use textweaver_app::keymap::ActionId;
use textweaver_app::speech::Caps;
use textweaver_app::store::{CwKeyer, DocKey, Settings};
use textweaver_app::testing::{learning_tools_on, recording_service, recording_service_with};
use textweaver_app::{
    App, AppConfig, Code, Command, CwTreeFit, CwTreeMove, CwTreeSize, Effect, ListKey, SizeSaid,
    tree_size,
};

type Said = Shared<LogAnnouncer>;

const TITLE: &str = "Morse code tree";

/// What the first opening of a run adds: what the tree is for (B7).
const MAP: &str = "A map to explore. Learn by sound with the drills.";

/// One unit at 20 words per minute, in milliseconds.
const U: u64 = 60;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The settings of every test: a straight key, and no sound unless a test
/// asks for it.
fn quiet() -> Settings {
    let mut s = Settings::default();
    s.speech.cw.keyer = CwKeyer::Straight;
    s.speech.cw.tree_sound = false;
    // The rig keys at 20 words per minute ([`U`]); the keying speed's
    // default is 12 since beta 7.
    s.speech.cw.keying_wpm = textweaver_app::store::CwOrSame::Own(20);
    s
}

/// An app over a short document, in edit mode when `edit`, keying stepped
/// (and off), with a frontend that shows the app core's lists, and the
/// Morse learning tools on.
fn rig_with(mut settings: Settings, edit: bool) -> (App, Said) {
    learning_tools_on(&mut settings);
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
    app.cw_keying_stepped();
    app.set_cw_frontend(CwFrontend::app());
    app.set_cw_frontend_shows_text(true);
    if edit {
        act(&mut app, ActionId::ToggleEditMode);
        assert!(app.is_editing());
    }
    (app, said)
}

fn rig() -> (App, Said) {
    rig_with(quiet(), false)
}

fn act(app: &mut App, a: ActionId) -> Vec<Effect> {
    app.dispatch(Command::Action(a))
}

fn open(app: &mut App) -> Vec<Effect> {
    act(app, ActionId::CwTree)
}

fn key(app: &mut App, k: ListKey) -> Vec<Effect> {
    app.dispatch(Command::ListKey(k))
}

fn rows(app: &App) -> Vec<String> {
    app.list_model()
        .map(|m| m.items.clone())
        .unwrap_or_default()
}

fn row1(app: &App) -> String {
    rows(app).first().cloned().unwrap_or_default()
}

fn texts(s: &Said) -> Vec<String> {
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

fn clear(s: &Said) {
    s.lock().log.clear();
}

/// How many `ShowList` effects with the tree's title.
fn shows(effects: &[Effect]) -> usize {
    effects
        .iter()
        .filter(|e| matches!(e, Effect::ShowList { title, .. } if title == TITLE))
        .count()
}

fn code(p: &str) -> Code {
    Code::parse(p).unwrap()
}

fn press(app: &mut App, k: KeyName, phase: KeyPhase, at: Instant) -> KeyVerdict {
    app.cw_key(Some(k), phase, KeyMods::default(), at)
}

/// Keys `pattern` (dots and dashes) on `k` from `at`; ticks a unit after
/// each element so the path reaches the app; returns the end of the last
/// element and every effect the ticks gave.
fn hand_key(app: &mut App, k: KeyName, pattern: &str, mut at: Instant) -> (Instant, Vec<Effect>) {
    let mut effects = Vec::new();
    for (i, e) in pattern.chars().enumerate() {
        if i > 0 {
            at += ms(U);
        }
        assert_eq!(press(app, k, KeyPhase::Press, at), KeyVerdict::Taken);
        at += ms(if e == '-' { 3 * U } else { U });
        assert_eq!(press(app, k, KeyPhase::Release, at), KeyVerdict::Taken);
        effects.extend(app.tick(at + ms(U / 2)));
    }
    (at, effects)
}

/// Lets the decoder end the character: a tick three seconds on.
fn rest(app: &mut App, at: Instant) -> Vec<Effect> {
    app.tick(at + ms(3000))
}

/// Keying on, by the command, before the tree opens.
fn keying_on(app: &mut App) {
    act(app, ActionId::CwKeying);
    assert!(app.cw_keying_active());
}

// ---- Opening, and the six rows ----

#[test]
fn the_tree_opens_at_the_start_with_six_rows() {
    let (mut app, _said) = rig();
    let effects = open(&mut app);
    assert_eq!(shows(&effects), 1);
    let m = app.list_model().expect("the tree is a list");
    assert_eq!(m.title, TITLE);
    assert_eq!(m.selected, 0, "the focus starts on row 1");
    assert_eq!(
        rows(&app),
        [
            "Start. No code yet.",
            "Dit: E",
            "Dah: T",
            "Back: none, this is the start",
            "Show: all 68 codes",
            "Keying: off",
        ]
    );
    let view = app.cw_tree_view().expect("the tree is live");
    assert_eq!(view.at, Code::EMPTY);
    assert_eq!(view.last_keyed, None);
}

#[test]
fn the_opening_is_one_message_with_the_views_count() {
    let (mut app, said) = rig();
    clear(&said);
    open(&mut app);
    let opening = "Morse code tree, 68 codes. Bracket keys: dit and dah. Left: back. \
                   Home: start. Any character: find it.";
    // One message, then the focused row, as every list says it. The first
    // opening of a run ends with what the tree is for (B7).
    let first = format!("{opening} {MAP}");
    assert_eq!(
        texts(&said),
        [first.as_str(), "1 of 6, Start. No code yet."]
    );
    clear(&said);
    // The Help key repeats all of the opening, after a move too, and not
    // the once-a-run sentence.
    key(&mut app, ListKey::Char(']'));
    clear(&said);
    key(&mut app, ListKey::Introduce);
    assert!(
        texts(&said).iter().any(|t| t.contains(opening)),
        "{:?}",
        texts(&said)
    );
    assert!(
        texts(&said).iter().all(|t| !t.contains(MAP)),
        "{:?}",
        texts(&said)
    );
    // The lesson view says the lesson's count.
    let mut s = quiet();
    s.speech.cw.tree_lesson_only = true;
    let (mut app, said) = rig_with(s, false);
    clear(&said);
    open(&mut app);
    assert!(
        texts(&said)[0].starts_with("Morse code tree, lesson 1: 2 shown."),
        "{:?}",
        texts(&said)
    );
    assert_eq!(rows(&app)[4], "Show: lesson 1, 2 characters");
}

/// The tree's honest sentence is said at the first opening of a run only,
/// never by a later opening, and never kept in the opening Help repeats
/// (beta 7 learning spec, B7, finding 21).
#[test]
fn the_map_sentence_is_said_once_a_run_and_never_by_help() {
    let (mut app, said) = rig();
    clear(&said);
    open(&mut app);
    assert!(texts(&said)[0].ends_with(MAP), "{:?}", texts(&said));
    key(&mut app, ListKey::Escape);
    clear(&said);
    open(&mut app);
    assert!(
        texts(&said).iter().all(|t| !t.contains(MAP)),
        "{:?}",
        texts(&said)
    );
    clear(&said);
    key(&mut app, ListKey::Introduce);
    assert!(
        texts(&said).iter().all(|t| !t.contains(MAP)),
        "{:?}",
        texts(&said)
    );
    // A new run says it again.
    let (mut app, said) = rig();
    clear(&said);
    open(&mut app);
    assert_eq!(count_map(&said), 1);
}

fn count_map(said: &Said) -> usize {
    texts(said).iter().filter(|t| t.contains(MAP)).count()
}

#[test]
fn the_action_opens_the_tree_not_the_not_built_line() {
    let (mut app, said) = rig();
    open(&mut app);
    assert!(texts(&said).iter().all(|t| !t.contains("Not built yet")));
    assert!(app.cw_tree_view().is_some());
}

// ---- Walking by keyboard ----

#[test]
fn brackets_walk_and_each_move_says_name_then_code() {
    let (mut app, said) = rig();
    open(&mut app);
    clear(&said);
    key(&mut app, ListKey::Char(']'));
    key(&mut app, ListKey::Char('['));
    key(&mut app, ListKey::Char(']'));
    assert_eq!(texts(&said), ["T. dah.", "N. dah dit.", "K. dah dit dah."]);
    assert_eq!(row1(&app), "K. dah dit dah.");
    assert_eq!(rows(&app)[1], "Dit: C");
    assert_eq!(rows(&app)[2], "Dah: Y");
    assert_eq!(rows(&app)[3], "Back: N");
}

#[test]
fn a_move_with_no_child_says_so_and_stays() {
    let (mut app, said) = rig();
    open(&mut app);
    // Zero: dah dah dah dah dah has no child either way.
    key(&mut app, ListKey::Char('0'));
    clear(&said);
    key(&mut app, ListKey::Char('['));
    key(&mut app, ListKey::Char(']'));
    assert_eq!(texts(&said), ["No dit from here.", "No dah from here."]);
    assert_eq!(app.cw_tree_view().unwrap().at, code("-----"));
    assert_eq!(rows(&app)[1], "Dit: no branch");
}

#[test]
fn back_and_home() {
    let (mut app, said) = rig();
    open(&mut app);
    key(&mut app, ListKey::Char('k'));
    clear(&said);
    key(&mut app, ListKey::Left);
    key(&mut app, ListKey::Backspace);
    key(&mut app, ListKey::Home);
    assert_eq!(
        texts(&said),
        ["N. dah dit.", "T. dah.", "1 of 6, Start. No code yet."]
    );
    clear(&said);
    key(&mut app, ListKey::Left);
    key(&mut app, ListKey::Backspace);
    assert_eq!(
        texts(&said),
        ["Already at the start.", "Already at the start."]
    );
    assert_eq!(app.list_model().map(|m| m.title.as_str()), Some(TITLE));
}

#[test]
fn enter_on_a_row_makes_that_move_and_keeps_the_list() {
    let (mut app, said) = rig();
    open(&mut app);
    clear(&said);
    // Row 3, "Dah: T".
    key(&mut app, ListKey::Down);
    key(&mut app, ListKey::Down);
    clear(&said);
    let effects = key(&mut app, ListKey::Enter);
    assert_eq!(shows(&effects), 1);
    assert_eq!(texts(&said), ["T. dah."]);
    assert_eq!(app.list_model().unwrap().selected, 0, "back to row 1");
    // Row 4, back.
    for _ in 0..3 {
        key(&mut app, ListKey::Down);
    }
    key(&mut app, ListKey::Enter);
    assert_eq!(app.cw_tree_view().unwrap().at, Code::EMPTY);
    // Enter on row 1 says the place again.
    clear(&said);
    key(&mut app, ListKey::Enter);
    assert_eq!(texts(&said), ["Start. No code yet."]);
}

#[test]
fn choose_does_what_enter_does_and_the_list_is_still_open() {
    let (mut app, said) = rig();
    open(&mut app);
    clear(&said);
    app.dispatch(Command::Choose(1));
    assert_eq!(texts(&said), ["E. dit."]);
    assert_eq!(app.list_model().map(|m| m.title.as_str()), Some(TITLE));
    assert_eq!(app.cw_tree_view().unwrap().at, code("."));
}

#[test]
fn space_says_the_place_and_marks_nothing() {
    let (mut app, said) = rig();
    open(&mut app);
    key(&mut app, ListKey::Char('a'));
    key(&mut app, ListKey::Down);
    clear(&said);
    let before = rows(&app);
    key(&mut app, ListKey::Char(' '));
    assert_eq!(texts(&said), ["A. dit dah."]);
    assert_eq!(rows(&app), before);
    assert_eq!(app.cw_tree_view().unwrap().at, code(".-"));
}

#[test]
fn up_and_down_move_among_the_rows() {
    let (mut app, _said) = rig();
    open(&mut app);
    key(&mut app, ListKey::Down);
    key(&mut app, ListKey::Down);
    assert_eq!(app.list_model().unwrap().selected, 2);
    key(&mut app, ListKey::Up);
    assert_eq!(app.list_model().unwrap().selected, 1);
    assert_eq!(app.cw_tree_view().unwrap().at, Code::EMPTY, "no move");
}

#[test]
fn typing_a_character_finds_it() {
    let (mut app, said) = rig();
    open(&mut app);
    clear(&said);
    key(&mut app, ListKey::Char('?'));
    assert_eq!(texts(&said), ["question mark. dit dit dah dah dit dit."]);
    key(&mut app, ListKey::Char('k'));
    assert_eq!(app.cw_tree_view().unwrap().at, code("-.-"));
}

#[test]
fn a_character_with_no_code_says_so() {
    let (mut app, said) = rig();
    open(&mut app);
    key(&mut app, ListKey::Char('k'));
    clear(&said);
    key(&mut app, ListKey::Char('#'));
    assert_eq!(texts(&said), ["No Morse code for #."]);
    assert_eq!(app.cw_tree_view().unwrap().at, code("-.-"));
}

#[test]
fn a_character_outside_the_lesson_is_named_first() {
    let mut s = quiet();
    s.speech.cw.tree_lesson_only = true;
    let (mut app, said) = rig_with(s, false);
    open(&mut app);
    clear(&said);
    key(&mut app, ListKey::Char('q'));
    assert_eq!(texts(&said), ["Q is not in this lesson."]);
    assert_eq!(app.cw_tree_view().unwrap().at, Code::EMPTY);
    // On the way to K, T is not in the lesson.
    key(&mut app, ListKey::Char(']'));
    assert_eq!(row1(&app), "Not in this lesson. dah.");
    assert_eq!(rows(&app)[1], "Dit: not in this lesson");
}

// ---- Lines and names ----

#[test]
fn every_line_fits_40_characters() {
    let (mut app, said) = rig();
    open(&mut app);
    let tree = textweaver_app::CodeTree::new();
    for n in tree.nodes() {
        let line = app.cw_tree_line(n.code);
        assert!(line.chars().count() <= 40, "{line:?}");
        assert!(!line.is_empty());
        let branch = app.cw_tree_branch(n.code);
        assert!(branch.chars().count() <= 40, "{branch:?}");
        // Every row, at every node.
        app.cw_tree_do(CwTreeMove::To(n.code));
        for r in rows(&app) {
            assert!(r.chars().count() <= 40, "{r:?} at {}", n.code);
        }
    }
    // The meaning comes first: a node's line begins with its name or
    // "Empty", then its code in words.
    assert_eq!(
        app.cw_tree_line(code("...---...")),
        "SOS. dit dit dit dah dah dah dit dit dit"
    );
    // Every lesson's tree.
    for lesson in 1..=40u8 {
        let t = textweaver_app::CodeTree::of(textweaver_cw::training::koch_characters(lesson));
        assert!(t.filled() >= 2, "lesson {lesson}");
    }
    let mut s = quiet();
    s.speech.cw.tree_lesson_only = true;
    let (mut lesson_app, lesson_said) = rig_with(s, false);
    open(&mut lesson_app);
    for n in textweaver_app::CodeTree::new().nodes() {
        if let Some(textweaver_app::Symbol::Char(ch)) = n.entries.first() {
            clear(&lesson_said);
            key(&mut lesson_app, ListKey::Char(*ch));
            for t in texts(&lesson_said) {
                assert!(t.chars().count() <= 40, "{t:?}");
            }
        }
    }
    drop(said);
}

#[test]
fn every_mark_has_a_name_in_words() {
    let (mut app, _said) = rig();
    open(&mut app);
    let tree = textweaver_app::CodeTree::new();
    let mut marks = 0;
    for n in tree.nodes() {
        for e in &n.entries {
            let textweaver_app::Symbol::Char(c) = e else {
                continue;
            };
            if c.is_alphanumeric() {
                continue;
            }
            marks += 1;
            let line = app.cw_tree_line(n.code);
            let name = line.split('.').next().unwrap();
            assert!(
                name.chars().next().is_some_and(char::is_alphabetic),
                "{c:?} is named {name:?}"
            );
            assert!(!name.contains(*c), "{c:?} is named by itself: {name:?}");
        }
    }
    assert_eq!(marks, 18);
}

// ---- Every change shows the same list again ----

#[test]
fn every_change_of_place_shows_the_same_list_again() {
    let (mut app, _said) = rig();
    keying_on(&mut app);
    open(&mut app);
    key(&mut app, ListKey::Down);
    let effects = key(&mut app, ListKey::Char(']'));
    assert_eq!(shows(&effects), 1);
    let m = app.list_model().unwrap();
    assert_eq!(m.title, TITLE);
    assert_eq!(m.selected, 0, "the focus is on row 1");
    // From a tick: a keyed path.
    key(&mut app, ListKey::Home);
    let (_, effects) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-", Instant::now());
    assert_eq!(shows(&effects), 1);
    assert_eq!(row1(&app), "T. dah.");
    assert_eq!(app.list_model().unwrap().title, TITLE);
}

#[test]
fn several_keyed_changes_in_one_tick_give_one_list() {
    let (mut app, _said) = rig();
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    let mut at = Instant::now();
    for e in "-.-".chars() {
        press(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Press, at);
        at += ms(if e == '-' { 3 * U } else { U });
        press(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Release, at);
        at += ms(U);
    }
    // Three paths and the character, all in one tick.
    let effects = rest(&mut app, at);
    assert_eq!(shows(&effects), 1);
    assert_eq!(row1(&app), "Start. Last keyed: K.");
}

// ---- One voice ----

#[test]
fn the_app_core_says_a_change_once() {
    let (mut app, said) = rig();
    open(&mut app);
    clear(&said);
    key(&mut app, ListKey::Char(']'));
    let log = said.lock().log.clone();
    assert_eq!(log.len(), 1, "{log:?}");
    assert_eq!(log[0].1, Priority::Assertive);
    assert!(app.list_model().unwrap().change_said);
}

#[test]
fn a_reading_frontend_is_not_spoken_over() {
    let (mut app, said) = rig();
    // As the window sets them: its own list reads the focused row.
    app.set_announce_list_focus(false);
    app.set_cw_tree_rows_read(true);
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    clear(&said);
    key(&mut app, ListKey::Char(']'));
    assert!(texts(&said).is_empty(), "{:?}", texts(&said));
    assert!(!app.list_model().unwrap().change_said);
    key(&mut app, ListKey::Home);
    // A keyed K: row 1 reads each step in turn, and nothing is said.
    let mut seen = Vec::new();
    let mut at = Instant::now();
    for (i, e) in "-.-".chars().enumerate() {
        if i > 0 {
            at += ms(U);
        }
        press(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Press, at);
        at += ms(if e == '-' { 3 * U } else { U });
        press(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Release, at);
        app.tick(at + ms(U / 2));
        seen.push(row1(&app));
    }
    rest(&mut app, at);
    seen.push(row1(&app));
    assert_eq!(
        seen,
        [
            "T. dah.",
            "N. dah dit.",
            "K. dah dit dah.",
            "Start. Last keyed: K."
        ]
    );
    assert!(texts(&said).is_empty(), "{:?}", texts(&said));
    // A move with no branch is still said.
    key(&mut app, ListKey::Char('0'));
    clear(&said);
    key(&mut app, ListKey::Char(']'));
    assert_eq!(texts(&said), ["No dah from here."]);
}

#[test]
fn textweavers_own_voice_is_never_left_silent() {
    let (mut app, said) = rig();
    app.set_cw_tree_rows_read(true);
    app.use_window_modes(true);
    assert!(app.speaks_messages());
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    clear(&said);
    key(&mut app, ListKey::Char(']'));
    assert_eq!(texts(&said), ["T. dah."]);
    key(&mut app, ListKey::Home);
    clear(&said);
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.-", Instant::now());
    rest(&mut app, end);
    assert!(
        texts(&said).iter().any(|t| t == "K. dah dit dah."),
        "{:?}",
        texts(&said)
    );
}

// ---- The Morse key ----

#[test]
fn a_step_with_no_sidetone_says_dit_or_dah() {
    let (mut app, said) = rig();
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    clear(&said);
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.", Instant::now());
    assert_eq!(texts(&said), ["dah", "dit"]);
    rest(&mut app, end);
}

#[test]
fn a_silent_sidetone_makes_the_next_step_say_dit_or_dah() {
    let (mut app, said) = rig();
    keying_on(&mut app);
    open(&mut app);
    app.cw_sidetone_report(SidetoneStatus::Back);
    app.tick(Instant::now());
    clear(&said);
    // A sidetone sounds: the steps are not said.
    let (mut end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-", Instant::now());
    assert!(
        texts(&said).iter().all(|t| t != "dah"),
        "{:?}",
        texts(&said)
    );
    rest(&mut app, end);
    for status in [
        SidetoneStatus::Silent { seconds: 30 },
        SidetoneStatus::GaveUp { seconds: 30 },
    ] {
        app.cw_sidetone_report(status);
        let t0 = end + ms(4_000);
        app.tick(t0);
        clear(&said);
        let (e, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-", t0);
        assert!(
            texts(&said).iter().any(|t| t == "dah"),
            "{:?}",
            texts(&said)
        );
        rest(&mut app, e);
        app.cw_sidetone_report(SidetoneStatus::Restarted);
        let t1 = e + ms(4_000);
        app.tick(t1);
        clear(&said);
        let (e, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-", t1);
        assert!(
            texts(&said).iter().all(|t| t != "dah"),
            "{:?}",
            texts(&said)
        );
        rest(&mut app, e);
        end = e;
    }
    // No hold was cut on the way.
    assert!(
        texts(&said).iter().all(|t| !t.contains("stopped: held")),
        "{:?}",
        texts(&said)
    );
}

#[test]
fn the_tree_follows_the_path() {
    let (mut app, _said) = rig();
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    let mut at = Instant::now();
    let mut rows_seen = Vec::new();
    for (i, e) in "-.-".chars().enumerate() {
        if i > 0 {
            at += ms(U);
        }
        press(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Press, at);
        at += ms(if e == '-' { 3 * U } else { U });
        press(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Release, at);
        let effects = app.tick(at + ms(U / 2));
        assert_eq!(shows(&effects), 1, "element {i}");
        rows_seen.push((app.cw_tree_view().unwrap().at.to_string(), row1(&app)));
    }
    assert_eq!(
        rows_seen,
        [
            ("-".to_owned(), "T. dah.".to_owned()),
            ("-.".to_owned(), "N. dah dit.".to_owned()),
            ("-.-".to_owned(), "K. dah dit dah.".to_owned()),
        ]
    );
    rest(&mut app, at);
}

#[test]
fn a_rest_says_what_was_reached_and_returns_to_the_start() {
    let (mut app, said) = rig();
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.-", Instant::now());
    clear(&said);
    rest(&mut app, end);
    let log = said.lock().log.clone();
    assert!(
        log.iter()
            .any(|(t, p)| t == "K. dah dit dah." && *p == Priority::Assertive),
        "{log:?}"
    );
    assert_eq!(row1(&app), "Start. Last keyed: K.");
    let view = app.cw_tree_view().unwrap();
    assert_eq!(view.at, Code::EMPTY);
    assert_eq!(view.last_keyed, Some(code("-.-")));
}

#[test]
fn nine_dits_are_shown_at_hh() {
    let (mut app, said) = rig();
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, ".........", Instant::now());
    assert_eq!(app.cw_tree_view().unwrap().at, code("........"));
    clear(&said);
    rest(&mut app, end);
    assert!(
        texts(&said)
            .iter()
            .any(|t| t.starts_with("HH. dit dit dit dit dit dit dit dit")),
        "{:?}",
        texts(&said)
    );
}

#[test]
fn each_decoded_value_reaches_its_node() {
    let (mut app, said) = rig();
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    let cases: [(&str, &str, &str); 6] = [
        // A letter.
        (".-", "A. dit dah.", "Start. Last keyed: A."),
        // AR, which plus shares.
        (
            ".-.-.",
            "plus or AR. dit dah dit dah dit.",
            "Start. Last keyed: plus or AR.",
        ),
        // The Enter code: named, not used.
        (
            ".--..-",
            "Enter code not used here.",
            "Start. Last keyed: Enter.",
        ),
        // An empty node.
        (
            "----",
            "Empty. dah dah dah dah.",
            "Start. Last keyed: empty.",
        ),
        // No code, five elements.
        (
            "..--..-",
            "Not a code. dit dit dah dah dit dit dah.",
            "Start. Last keyed: not a code.",
        ),
        // No code, twelve elements.
        (
            "-.-.-.-.-.-.",
            "Not a code. 12 elements.",
            "Start. Last keyed: not a code.",
        ),
    ];
    let mut at = Instant::now();
    for (pattern, said_line, row) in cases {
        let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, pattern, at);
        clear(&said);
        rest(&mut app, end);
        assert!(
            texts(&said).iter().any(|t| t == said_line),
            "{pattern}: {:?}",
            texts(&said)
        );
        assert_eq!(row1(&app), row, "{pattern}");
        at = end + ms(10_000);
        app.tick(at);
    }
    // The extended code marks no node: the last of the cases does not
    // either, and an empty node does.
    assert_eq!(app.cw_tree_view().unwrap().last_keyed, None);
}

#[test]
fn a_path_off_the_tree_is_shown_and_not_spoken() {
    let (mut app, said) = rig();
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    // The first five-element path the tree does not hold.
    let tree = textweaver_app::CodeTree::new();
    let pattern = (0u32..32)
        .map(|n| {
            (0..5)
                .map(|i| if n >> (4 - i) & 1 == 1 { '-' } else { '.' })
                .collect::<String>()
        })
        .find(|p| tree.index(code(p)).is_none())
        .expect("a five-element path off the tree");
    let words: Vec<&str> = pattern
        .chars()
        .map(|c| if c == '-' { "dah" } else { "dit" })
        .collect();
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, &pattern, Instant::now());
    assert_eq!(row1(&app), format!("Not a code. {}.", words.join(" ")));
    assert!(
        texts(&said).iter().all(|t| !t.starts_with("Not a code")),
        "the path is shown, the rest says it"
    );
    rest(&mut app, end);
}

#[test]
fn keyed_things_only_move_the_tree() {
    let (mut app, said) = rig_with(quiet(), true);
    keying_on(&mut app);
    let before = app
        .edit_session()
        .unwrap()
        .editor()
        .unwrap()
        .text()
        .to_string();
    open(&mut app);
    app.tick(Instant::now());
    let mut at = Instant::now();
    // K, the Enter code, the Escape code, the error sign, a word gap.
    for pattern in ["-.-", ".--..-", "--.-..", "........"] {
        let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, pattern, at);
        rest(&mut app, end);
        at = end + ms(10_000);
        app.tick(at);
    }
    let after = app
        .edit_session()
        .unwrap()
        .editor()
        .unwrap()
        .text()
        .to_string();
    assert_eq!(after, before, "nothing typed");
    assert_eq!(app.list_model().map(|m| m.title.as_str()), Some(TITLE));
    assert_eq!(app.list_model().unwrap().selected, 0, "nothing chosen");
    assert!(texts(&said).iter().all(|t| !t.contains("not typed")));
}

#[test]
fn the_tree_takes_keyed_things_before_the_frontends_queue() {
    let (mut app, _said) = rig();
    app.set_cw_frontend_fields(true);
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.-", Instant::now());
    rest(&mut app, end);
    assert!(app.take_cw_typed().is_empty());
    assert_eq!(row1(&app), "Start. Last keyed: K.");
}

#[test]
fn keying_off_mid_character_says_the_character_then_returns_to_the_start() {
    for rows_read in [false, true] {
        let (mut app, said) = rig();
        app.set_cw_tree_rows_read(rows_read);
        keying_on(&mut app);
        open(&mut app);
        app.tick(Instant::now());
        // Two tones of K's three, then Enter on row 6.
        let _ = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.", Instant::now());
        key(&mut app, ListKey::End);
        clear(&said);
        key(&mut app, ListKey::Enter);
        assert!(!app.cw_keying_active());
        let t = texts(&said);
        let line = t.iter().position(|x| x == "N. dah dit.");
        let off = t.iter().position(|x| x == "CW keying off.");
        assert!(
            line.is_some() && off.is_some() && line < off,
            "rows read {rows_read}: {t:?}"
        );
        assert!(t.iter().all(|x| !x.contains("not typed")), "{t:?}");
        app.tick(Instant::now() + ms(5000));
        assert_eq!(row1(&app), "Start. Last keyed: N.");
        assert_eq!(rows(&app)[5], "Keying: off");
    }
}

#[test]
fn opening_the_tree_says_what_was_waiting() {
    let (mut app, said) = rig_with(quiet(), true);
    keying_on(&mut app);
    // A Shift code keyed in the document, still waiting.
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, ".---.", Instant::now());
    rest(&mut app, end);
    clear(&said);
    open(&mut app);
    let t = texts(&said);
    let shift = t
        .iter()
        .position(|x| x.starts_with("Shift code not used here."));
    let opening = t
        .iter()
        .position(|x| x.starts_with("Morse code tree, 68 codes."));
    assert!(
        shift.is_some() && opening.is_some() && shift < opening,
        "{t:?}"
    );
    assert_eq!(rows(&app).len(), 6);
    assert_eq!(app.cw_tree_view().unwrap().at, Code::EMPTY);
}

#[test]
fn brackets_are_paddles_with_keying_on_and_walk_with_keying_off() {
    let (mut app, _said) = rig();
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    let t0 = Instant::now();
    // The right bracket is a paddle: a path, never a list key.
    assert_eq!(
        press(&mut app, KeyName::BRACKET_RIGHT, KeyPhase::Press, t0),
        KeyVerdict::Taken
    );
    let end = t0 + ms(3 * U);
    press(&mut app, KeyName::BRACKET_RIGHT, KeyPhase::Release, end);
    app.tick(end + ms(U / 2));
    assert!(app.cw_tree_view().unwrap().at.elements() >= 1);
    rest(&mut app, end);
    // Keying off: the bracket key walks, and the place stays there.
    key(&mut app, ListKey::End);
    key(&mut app, ListKey::Enter);
    assert!(!app.cw_keying_active());
    key(&mut app, ListKey::Home);
    key(&mut app, ListKey::Char(']'));
    app.tick(Instant::now() + ms(20_000));
    assert_eq!(app.cw_tree_view().unwrap().at, code("-"));
}

#[test]
fn no_path_is_sent_while_the_tree_is_closed_and_keying_turned_on_from_the_row_sends_paths() {
    let (mut app, _said) = rig_with(quiet(), true);
    keying_on(&mut app);
    // No tree: a keyed K types; the tree knows nothing.
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.-", Instant::now());
    rest(&mut app, end);
    assert!(app.cw_tree_view().is_none());
    act(&mut app, ActionId::CwKeying);
    assert!(!app.cw_keying_active());
    // The tree opened with keying off; row 6 turns it on.
    open(&mut app);
    key(&mut app, ListKey::End);
    key(&mut app, ListKey::Enter);
    assert!(app.cw_keying_active());
    let m = app.list_model().unwrap();
    assert_eq!(m.title, TITLE);
    assert_eq!(m.selected, 5, "the focus stays on row 6");
    assert_eq!(rows(&app)[5], "Keying: on");
    let t0 = end + ms(20_000);
    app.tick(t0);
    let _ = hand_key(&mut app, KeyName::CONTROL_LEFT, "-", t0);
    assert_eq!(row1(&app), "T. dah.");
}

// ---- The lesson view ----

#[test]
fn the_lesson_view_shows_the_lesson_and_says_how_many() {
    let (mut app, said) = rig();
    open(&mut app);
    key(&mut app, ListKey::Char('k'));
    for _ in 0..4 {
        key(&mut app, ListKey::Down);
    }
    clear(&said);
    key(&mut app, ListKey::Enter);
    assert_eq!(texts(&said), ["Lesson 1 of 40: 2 characters shown."]);
    assert_eq!(
        app.list_model().unwrap().selected,
        4,
        "the view row keeps the focus"
    );
    assert_eq!(rows(&app)[4], "Show: lesson 1, 2 characters");
    assert_eq!(app.cw_tree_view().unwrap().at, Code::EMPTY);
    assert_eq!(app.cw_tree_view().unwrap().lesson, Some(1));
    assert_eq!(app.cw_tree_view().unwrap().tree.filled(), 2);
    assert!(app.settings().speech.cw.tree_lesson_only);
    clear(&said);
    key(&mut app, ListKey::Enter);
    assert_eq!(texts(&said), ["All 68 codes shown."]);
}

#[test]
fn the_view_never_hides_what_was_keyed() {
    let mut s = quiet();
    s.speech.cw.tree_lesson_only = true;
    let (mut app, said) = rig_with(s, false);
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    // Q is not in lesson 1, and is said all the same.
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "--.-", Instant::now());
    clear(&said);
    rest(&mut app, end);
    assert!(
        texts(&said).iter().any(|t| t == "Q. dah dah dit dah."),
        "{:?}",
        texts(&said)
    );
    assert_eq!(row1(&app), "Start. Last keyed: Q.");
}

// ---- Closing, practice, sound ----

#[test]
fn closing_forgets_the_place() {
    let (mut app, _said) = rig();
    open(&mut app);
    key(&mut app, ListKey::Char('k'));
    key(&mut app, ListKey::Escape);
    app.tick(Instant::now());
    assert!(app.cw_tree_view().is_none());
    open(&mut app);
    assert_eq!(app.cw_tree_view().unwrap().at, Code::EMPTY);
    assert_eq!(row1(&app), "Start. No code yet.");
}

#[test]
fn a_replaced_list_drops_the_state_and_lets_the_engine_go() {
    let mut s = quiet();
    s.speech.cw.tree_sound = true;
    let (mut app, said) = rig_with(s, false);
    let (cw, _sent) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    app.set_cw_practice_speech(cw);
    open(&mut app);
    assert!(texts(&said).iter().all(|t| !t.starts_with("No tone")));
    // Another list over the tree.
    act(&mut app, ActionId::About);
    app.tick(Instant::now());
    assert!(app.cw_tree_view().is_none());
    // Practice's engine is gone: opening again finds none, and says so at
    // the end of its one opening message.
    clear(&said);
    act(&mut app, ActionId::CwTree);
    let opened = texts(&said);
    assert!(
        opened[0].starts_with("Morse code tree, 68 codes.")
            && opened[0].ends_with("No tone for the tree. Words only."),
        "{opened:?}"
    );
    assert_eq!(opened.len(), 2, "the opening, then row 1: {opened:?}");
}

#[test]
fn a_keyboard_move_asks_for_its_code_and_a_keyed_one_does_not() {
    let mut s = quiet();
    s.speech.cw.tree_sound = true;
    let (mut app, _said) = rig_with(s, false);
    let (cw, sent) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    app.set_cw_practice_speech(cw);
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    key(&mut app, ListKey::Char('k'));
    assert_eq!(app.cw_tree_sounded(), ["K"]);
    // A new move stops the one before; the last is what is sent.
    key(&mut app, ListKey::Char(']'));
    assert_eq!(app.cw_tree_sounded(), ["K", "Y"]);
    let t0 = Instant::now();
    app.tick(t0 + ms(10_000));
    // A keyed character is not sounded again.
    key(&mut app, ListKey::Home);
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.-", t0 + ms(20_000));
    rest(&mut app, end);
    assert_eq!(app.cw_tree_sounded(), ["K", "Y"]);
    // The engine's double records on its own thread. Dropping the app
    // shuts the engine down and joins that thread after everything sent
    // before, so the record is complete with no clock and no wait.
    drop(app);
    assert_eq!(sent.texts(), ["Y"]);
}

#[test]
fn no_engine_is_said_once_after_five_seconds() {
    let mut s = quiet();
    s.speech.cw.tree_sound = true;
    let (mut app, said) = rig_with(s, false);
    // A starter that never answers: the engine is "starting".
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let rx = std::sync::Mutex::new(rx);
    app.set_speech_starter(std::sync::Arc::new(move |_s| {
        let _ = rx.lock().map(|r| r.recv());
        let (speech, _) = recording_service().unwrap();
        (speech, "test-recording".into(), Vec::new())
    }));
    open(&mut app);
    let no_tone = |s: &Said| {
        texts(s)
            .iter()
            .filter(|t| t.starts_with("No tone for the tree."))
            .count()
    };
    let t0 = Instant::now();
    app.tick(t0);
    app.tick(t0 + ms(4900));
    assert_eq!(no_tone(&said), 0, "not before five seconds");
    // A move before the engine is said and not sounded.
    key(&mut app, ListKey::Char('k'));
    assert!(app.cw_tree_sounded().is_empty());
    app.tick(t0 + ms(5000));
    assert_eq!(no_tone(&said), 1);
    app.tick(t0 + ms(9000));
    assert_eq!(no_tone(&said), 1, "once");
    drop(tx);
}

/// A starter for practice's engine that answers only when told, with a
/// waker that tells the test when practice's starting thread has sent the
/// answer: the edge cases below need no clock.
struct HeldStarter {
    go: mpsc::Sender<()>,
    sent: mpsc::Receiver<()>,
}

impl HeldStarter {
    fn new(app: &mut App) -> Self {
        let (go, wait) = mpsc::channel::<()>();
        let wait = Mutex::new(wait);
        app.set_speech_starter(Arc::new(move |_s| {
            let _ = wait.lock().map(|w| w.recv());
            let id = textweaver_app::engines::cw::BACKEND_ID;
            let (speech, _) = recording_service_with(id, Caps::RAW_TEXT).unwrap();
            (speech, id.into(), Vec::new())
        }));
        let (tell, sent) = mpsc::channel();
        app.set_waker(Some(Arc::new(move || {
            // Only the wake from practice's starting thread, which comes
            // after its answer is sent.
            if std::thread::current().name() == Some("textweaver-cw-practice") {
                let _ = tell.send(());
            }
        })));
        Self { go, sent }
    }

    /// Lets the starter answer, and returns once the answer is sent.
    fn answer(&self) {
        self.go.send(()).unwrap();
        self.sent.recv().unwrap();
    }
}

#[test]
fn an_engine_arriving_at_the_five_second_edge_is_not_called_missing() {
    let mut s = quiet();
    s.speech.cw.tree_sound = true;
    let (mut app, said) = rig_with(s, false);
    let starter = HeldStarter::new(&mut app);
    open(&mut app);
    let t0 = Instant::now();
    app.tick(t0);
    app.tick(t0 + ms(4900));
    // The engine answers between the last tick and the one at five
    // seconds: that tick picks it up, and the tree must not say it is
    // missing first.
    starter.answer();
    app.tick(t0 + ms(5000));
    assert!(
        texts(&said).iter().all(|t| !t.starts_with("No tone")),
        "{:?}",
        texts(&said)
    );
    key(&mut app, ListKey::Char('k'));
    assert_eq!(app.cw_tree_sounded(), ["K"], "the tree sounds");
}

#[test]
fn an_engine_still_starting_at_close_is_let_go_when_it_comes() {
    let mut s = quiet();
    s.speech.cw.tree_sound = true;
    let (mut app, _said) = rig_with(s, false);
    let starter = HeldStarter::new(&mut app);
    open(&mut app);
    let t0 = Instant::now();
    app.tick(t0);
    key(&mut app, ListKey::Escape);
    app.tick(t0 + ms(100));
    assert!(app.cw_tree_view().is_none(), "closed");
    // The engine comes after the close.
    starter.answer();
    app.tick(t0 + ms(200));
    // Opening again finds no engine ready, so a move is said and not
    // sounded: the one that came was let go, not kept.
    open(&mut app);
    key(&mut app, ListKey::Char('k'));
    assert!(
        app.cw_tree_sounded().is_empty(),
        "the late engine was kept: {:?}",
        app.cw_tree_sounded()
    );
    drop(starter);
}

#[test]
fn every_keyed_step_past_the_trees_depth_is_said() {
    let (mut app, said) = rig();
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    clear(&said);
    // Ten dits: the tree is eight deep, and the ninth and tenth steps
    // have no node of their own.
    let (end, _) = hand_key(
        &mut app,
        KeyName::CONTROL_LEFT,
        "..........",
        Instant::now(),
    );
    let dits = texts(&said).iter().filter(|t| *t == "dit").count();
    assert_eq!(dits, 10, "{:?}", texts(&said));
    rest(&mut app, end);
}

#[test]
fn a_character_keyed_across_the_close_is_said_once_and_goes_nowhere() {
    let (mut app, said) = rig_with(quiet(), true);
    keying_on(&mut app);
    let text = |app: &App| {
        app.edit_session()
            .unwrap()
            .editor()
            .unwrap()
            .text()
            .to_string()
    };
    let before = text(&app);
    open(&mut app);
    app.tick(Instant::now());
    // Two tones of K's three, the tree closed, then the third tone.
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-.", Instant::now());
    key(&mut app, ListKey::Escape);
    clear(&said);
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-", end + ms(U));
    assert!(app.cw_tree_view().is_none(), "closed");
    rest(&mut app, end);
    let k = texts(&said)
        .iter()
        .filter(|t| t.starts_with("K. dah dit dah"))
        .count();
    assert_eq!(k, 1, "said once: {:?}", texts(&said));
    assert_eq!(text(&app), before, "nothing typed");
    assert!(texts(&said).iter().all(|t| !t.contains("not typed")));
    // The next character is the document's again.
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, ".", end + ms(10_000));
    rest(&mut app, end);
    assert_ne!(text(&app), before, "keying types again after the tree");
}

#[test]
fn rows_read_a_change_that_leaves_row_1_the_same_is_said_by_the_app() {
    let (mut app, said) = rig();
    // As the window sets them: its own list reads the focused row.
    app.set_announce_list_focus(false);
    app.set_cw_tree_rows_read(true);
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    // K typed twice: the second leaves row 1 as it was.
    key(&mut app, ListKey::Char('k'));
    clear(&said);
    key(&mut app, ListKey::Char('k'));
    assert_eq!(texts(&said), ["K. dah dit dah."]);
    // A click on the node already the place.
    clear(&said);
    let _ = app.cw_tree_do(CwTreeMove::To(code("-.-")));
    assert_eq!(texts(&said), ["K. dah dit dah."]);
    // Home at the start.
    key(&mut app, ListKey::Home);
    clear(&said);
    key(&mut app, ListKey::Home);
    let t = texts(&said);
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(t[0].starts_with("1 of 6, Start"), "{t:?}");
    assert!(t[0].chars().count() <= 40, "{t:?}");
}

#[test]
fn rows_read_e_keyed_twice_in_one_tick_is_said() {
    let (mut app, said) = rig();
    app.set_announce_list_focus(false);
    app.set_cw_tree_rows_read(true);
    keying_on(&mut app);
    open(&mut app);
    let t0 = Instant::now();
    app.tick(t0);
    clear(&said);
    // E, a character gap, E, and only then a tick: both are decoded in it,
    // and the second leaves row 1 as the first left it.
    let at = t0 + ms(100);
    press(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Press, at);
    press(
        &mut app,
        KeyName::CONTROL_LEFT,
        KeyPhase::Release,
        at + ms(U),
    );
    press(
        &mut app,
        KeyName::CONTROL_LEFT,
        KeyPhase::Press,
        at + ms(4 * U),
    );
    press(
        &mut app,
        KeyName::CONTROL_LEFT,
        KeyPhase::Release,
        at + ms(5 * U),
    );
    rest(&mut app, at + ms(5 * U));
    assert_eq!(row1(&app), "Start. Last keyed: E.");
    let e = texts(&said).iter().filter(|t| *t == "E. dit.").count();
    assert_eq!(e, 1, "{:?}", texts(&said));
    // A third E, after row 1 was shown, its tone and its end in one tick:
    // row 1 never shows "E. dit." and is left as it was.
    clear(&said);
    let at = at + ms(10_000);
    press(&mut app, KeyName::CONTROL_LEFT, KeyPhase::Press, at);
    press(
        &mut app,
        KeyName::CONTROL_LEFT,
        KeyPhase::Release,
        at + ms(U),
    );
    rest(&mut app, at + ms(U));
    assert_eq!(row1(&app), "Start. Last keyed: E.");
    assert_eq!(texts(&said), ["E. dit."]);
}

#[test]
fn home_says_the_place_within_40_characters() {
    let (mut app, said) = rig();
    keying_on(&mut app);
    open(&mut app);
    app.tick(Instant::now());
    // A long last keyed name: the command palette's code.
    let (end, _) = hand_key(&mut app, KeyName::CONTROL_LEFT, "-..---", Instant::now());
    rest(&mut app, end);
    let start = row1(&app);
    assert!(start.chars().count() + "1 of 6, ".len() > 40, "{start:?}");
    key(&mut app, ListKey::Char('k'));
    clear(&said);
    key(&mut app, ListKey::Home);
    let t = texts(&said);
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(t[0].starts_with("1 of 6, Start"), "{t:?}");
    assert!(t[0].chars().count() <= 40, "{t:?}");
}

#[test]
fn a_branch_from_an_empty_node_names_it_by_its_code() {
    let (mut app, _said) = rig();
    open(&mut app);
    // The empty node of seven dits hangs from the empty node of six,
    // named by its code.
    assert_eq!(
        app.cw_tree_branch(code(".......")),
        "Dit branch from dit dit dit dit dit dit."
    );
    assert_eq!(
        app.cw_tree_branch(code("...---.")),
        "Dit branch from dit dit dit dah dah dah."
    );
    // HH's parent, seven dits: its code would not fit 40 cells.
    assert_eq!(
        app.cw_tree_branch(code("........")),
        "Dit branch from empty."
    );
}

#[test]
fn the_tree_does_not_open_over_a_practice_round() {
    let mut s = quiet();
    s.speech.cw.practice_groups = 2;
    s.speech.cw.practice_group = 5;
    let (mut app, said) = rig_with(s, false);
    app.seed_cw_practice(5);
    let (cw, _sent) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    app.set_cw_practice_speech(cw);
    act(&mut app, ActionId::CwPracticeCharacters);
    clear(&said);
    open(&mut app);
    assert_eq!(texts(&said), ["Stop practice first, with Escape."]);
    assert!(app.cw_tree_view().is_none());
    assert!(app.status_text().starts_with("Stop practice first"));
}

// ---- The drawing's size (beta 7, wave 4, lane T) ----

fn fit(percent: u16, fits: bool) -> CwTreeFit {
    CwTreeFit { percent, fits }
}

#[test]
fn the_size_steps_follow_the_rules() {
    use CwTreeSize::{Larger, Smaller, Switch, Whole as Reset};
    use textweaver_app::store::CwTreeViewMode::{Follow, Whole};
    // From the whole tree a step starts at the step nearest the size in
    // view, never below 75, and takes the step from there.
    let f = |p| fit(p, true);
    assert_eq!(
        tree_size(Whole, 100, Larger, f(87)),
        (Follow, 100, SizeSaid::Follow)
    );
    // Leaving the whole tree at a limit says the limit too.
    assert_eq!(
        tree_size(Whole, 100, Smaller, f(87)),
        (Follow, 75, SizeSaid::FollowSmallest)
    );
    assert_eq!(
        tree_size(Whole, 100, Smaller, fit(75, false)),
        (Follow, 75, SizeSaid::FollowSmallest)
    );
    assert_eq!(
        tree_size(Whole, 100, Larger, f(40)),
        (Follow, 100, SizeSaid::Follow)
    );
    assert_eq!(
        tree_size(Whole, 100, Larger, f(300)),
        (Follow, 300, SizeSaid::FollowLargest)
    );
    assert_eq!(
        tree_size(Whole, 100, Larger, f(270)),
        (Follow, 300, SizeSaid::FollowLargest)
    );
    assert_eq!(
        tree_size(Whole, 100, Smaller, f(300)),
        (Follow, 275, SizeSaid::Follow)
    );
    assert_eq!(
        tree_size(Whole, 100, Smaller, f(190)),
        (Follow, 175, SizeSaid::Follow)
    );
    // Following: steps of 25 from 75 to 300, the limits said.
    assert_eq!(
        tree_size(Follow, 100, Larger, f(80)),
        (Follow, 125, SizeSaid::Zoom)
    );
    assert_eq!(
        tree_size(Follow, 275, Larger, f(80)),
        (Follow, 300, SizeSaid::Largest)
    );
    assert_eq!(
        tree_size(Follow, 300, Larger, f(80)),
        (Follow, 300, SizeSaid::Largest)
    );
    assert_eq!(
        tree_size(Follow, 100, Smaller, f(80)),
        (Follow, 75, SizeSaid::Smallest)
    );
    assert_eq!(
        tree_size(Follow, 75, Smaller, f(80)),
        (Follow, 75, SizeSaid::Smallest)
    );
    // A zoom off the steps is taken to the nearest first.
    assert_eq!(
        tree_size(Follow, 140, Larger, f(80)),
        (Follow, 175, SizeSaid::Zoom)
    );
    // The reset key: the whole tree; End switches, keeping the zoom.
    assert_eq!(
        tree_size(Follow, 150, Reset, f(80)),
        (Whole, 150, SizeSaid::Whole)
    );
    assert_eq!(
        tree_size(Whole, 150, Reset, f(80)),
        (Whole, 150, SizeSaid::Whole)
    );
    assert_eq!(
        tree_size(Follow, 150, Switch, f(80)),
        (Whole, 150, SizeSaid::Whole)
    );
    assert_eq!(
        tree_size(Whole, 150, Switch, f(80)),
        (Follow, 150, SizeSaid::Follow)
    );
}

#[test]
fn each_size_change_is_said_and_saved() {
    use textweaver_app::store::CwTreeViewMode;
    let (mut app, said) = rig();
    open(&mut app);
    assert_eq!(app.settings().speech.cw.tree_view, CwTreeViewMode::Whole);
    assert_eq!(app.settings().speech.cw.tree_zoom, 100);
    let mut heard = Vec::new();
    let mut step = |app: &mut App, op, f| {
        clear(&said);
        app.cw_tree_size(op, f);
        heard.push(texts(&said).join(" | "));
    };
    step(&mut app, CwTreeSize::Larger, fit(100, true));
    assert_eq!(app.settings().speech.cw.tree_view, CwTreeViewMode::Follow);
    assert_eq!(app.settings().speech.cw.tree_zoom, 125);
    step(&mut app, CwTreeSize::Larger, fit(100, true));
    for _ in 0..8 {
        step(&mut app, CwTreeSize::Larger, fit(100, true));
    }
    step(&mut app, CwTreeSize::Switch, fit(100, true));
    assert_eq!(app.settings().speech.cw.tree_view, CwTreeViewMode::Whole);
    assert_eq!(app.settings().speech.cw.tree_zoom, 300, "the zoom is kept");
    step(&mut app, CwTreeSize::Switch, fit(75, false));
    step(&mut app, CwTreeSize::Whole, fit(75, false));
    assert_eq!(
        heard,
        [
            "Follow my place. Zoom 125 percent.",
            "Zoom 150 percent.",
            "Zoom 175 percent.",
            "Zoom 200 percent.",
            "Zoom 225 percent.",
            "Zoom 250 percent.",
            "Zoom 275 percent.",
            "Zoom 300 percent, the largest.",
            "Zoom 300 percent, the largest.",
            "Zoom 300 percent, the largest.",
            "Whole tree in view.",
            "Follow my place. Zoom 300 percent.",
            "Whole tree, smallest size. It scrolls.",
        ]
    );
    // The smallest, from the whole tree and then by steps.
    clear(&said);
    app.cw_tree_size(CwTreeSize::Smaller, fit(75, false));
    app.cw_tree_size(CwTreeSize::Smaller, fit(75, false));
    assert_eq!(
        texts(&said),
        [
            "Follow my place. 75 percent, smallest.",
            "Zoom 75 percent, the smallest."
        ]
    );
    // The largest, from the whole tree at the largest size in view.
    app.cw_tree_size(CwTreeSize::Whole, fit(300, true));
    clear(&said);
    app.cw_tree_size(CwTreeSize::Larger, fit(300, true));
    assert_eq!(texts(&said), ["Follow my place. 300 percent, largest."]);
    assert_eq!(app.settings().speech.cw.tree_zoom, 300);
    // The rows are unchanged by a size change.
    assert_eq!(rows(&app)[0], "Start. No code yet.");
}

#[test]
fn a_size_change_with_no_tree_does_nothing() {
    let (mut app, said) = rig();
    clear(&said);
    app.cw_tree_size(CwTreeSize::Larger, fit(100, true));
    assert!(texts(&said).is_empty());
    assert_eq!(app.settings().speech.cw.tree_zoom, 100);
}

#[test]
fn the_terminal_opening_names_no_zoom_keys() {
    // The terminal reader draws no tree: its opening is as before.
    let (mut app, said) = rig();
    clear(&said);
    open(&mut app);
    let t = texts(&said).join(" ");
    assert!(!t.contains("Page Up"), "{t:?}");
    assert!(t.contains("Home: start. Any character: find it."), "{t:?}");
}

#[test]
fn the_windows_opening_names_the_zoom_keys() {
    let (mut app, said) = rig();
    app.set_cw_tree_sizes(true);
    clear(&said);
    open(&mut app);
    let t = texts(&said).join(" ");
    assert!(
        t.contains("Any character: find it. Page Up, Down: zoom. End: change view."),
        "{t:?}"
    );
    assert!(!t.contains("While keying"), "{t:?}");
}

#[test]
fn with_control_paddles_keying_the_opening_says_to_use_page_keys() {
    let (mut app, said) = rig();
    app.set_cw_tree_sizes(true);
    keying_on(&mut app);
    clear(&said);
    open(&mut app);
    let t = texts(&said).join(" ");
    assert!(
        t.contains("End: change view. While keying, zoom with Page Up, Down."),
        "{t:?}"
    );
}

/// Every new line of the tree's size leads within 40 cells in all six
/// languages, and the settings' labels and choices with them.
#[test]
fn the_size_lines_lead_within_forty_cells() {
    use textweaver_app::lexicon::args;
    use textweaver_app::lexicon::i18n::{Catalog, LANGUAGES};
    for lang in LANGUAGES {
        let (c, _) = Catalog::for_language(lang.tag, None);
        let mut lines: Vec<String> = [
            "cw-tree-keys-zoom",
            "cw-tree-keys-paddle",
            "cw-tree-size-whole",
            "cw-tree-size-whole-scrolls",
            "cw-tree-button-zoom-in",
            "cw-tree-button-zoom-out",
            "cw-tree-button-whole",
            "cw-tree-button-follow",
            "setting-speech-cw-tree-view",
            "setting-speech-cw-tree-zoom",
            "setting-speech-cw-tree-direction",
            "choice-speech-cw-tree-view-whole",
            "choice-speech-cw-tree-view-follow",
            "choice-speech-cw-tree-direction-auto",
            "choice-speech-cw-tree-direction-across",
            "choice-speech-cw-tree-direction-down",
        ]
        .iter()
        .map(|id| c.tr(id))
        .collect();
        for id in [
            "cw-tree-size-follow",
            "cw-tree-size-follow-largest",
            "cw-tree-size-follow-smallest",
            "cw-tree-size-zoom",
            "cw-tree-size-largest",
            "cw-tree-size-smallest",
        ] {
            lines.push(c.fmt(id, &args!["percent" => 300]));
        }
        for text in lines {
            assert!(
                text.chars().count() <= 40,
                "{}: {text:?} is over 40 cells",
                lang.tag
            );
        }
    }
}
