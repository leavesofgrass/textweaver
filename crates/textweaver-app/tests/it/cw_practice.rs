//! CW practice: Koch rounds, the score in words, the next character added
//! at the pass mark, progress kept, and groups sent through a CW engine;
//! sending rounds, the record of misses, call sign and document drills,
//! and every wait's end. Recording doubles stand in for the engines, and
//! stepped keying or a stand-in for the key; nothing is played.

use std::sync::Arc;
use std::time::{Duration, Instant};

use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::core::{CharPos, CharRange, Direction};
use textweaver_app::cw_source::{CwFrontend, CwKeyState, QuietStart};
use textweaver_app::keymap::ActionId;
use textweaver_app::speech::Caps;
use textweaver_app::store::cw_practice::{CwPractice, Drill};
use textweaver_app::store::{CwPracticeMode, CwPracticeModeChoice, DocKey, Paths, Settings};
use textweaver_app::testing::{
    SpeechLog, learning_tools_on, recording_service, recording_service_as, recording_service_with,
};
use textweaver_app::text::Document;
use textweaver_app::wake::{BUSY_TICK, IDLE_TICK};
use textweaver_app::{
    App, AppConfig, CaretMove, Command, Confirm, Effect, FieldEdit, Mode, PracticeKeying,
    PromptKey, PromptPurpose, SpeechStarter,
};
use textweaver_cw::training::{self, Rng};
use textweaver_cw::{Code, Decoded, Keyed};

/// Two groups of five a round, with the Morse learning tools on.
fn practice_settings() -> Settings {
    let mut s = Settings::default();
    learning_tools_on(&mut s);
    s.speech.cw.practice_groups = 2;
    s.speech.cw.practice_group = 5;
    s
}

/// An app whose speech engine is CW (the recording double under `cw`).
fn cw_app(paths: Option<Paths>) -> (App, SpeechLog) {
    let (speech, log) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "CW (Morse code)".into(),
        settings: practice_settings(),
        paths,
        ..AppConfig::for_tests()
    });
    app.seed_cw_practice(11);
    (app, log)
}

/// Waits until `log` has `n` utterances; returns their texts.
fn texts_after(log: &SpeechLog, n: usize) -> Vec<String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    while log.texts().len() < n && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    let texts = log.texts();
    assert!(texts.len() >= n, "{texts:?}");
    texts
}

/// The group just sent: the last utterance, once there are `n`.
fn group(log: &SpeechLog, n: usize) -> String {
    texts_after(log, n)[n - 1].clone()
}

/// `g` with its first character copied wrong.
fn one_wrong(g: &str) -> (char, char, String) {
    let first = g.chars().next().unwrap();
    let typed = if first == 'K' { 'R' } else { 'K' };
    (first, typed, format!("{typed}{}", &g[1..]))
}

#[test]
fn a_perfect_koch_round_adds_the_next_character_and_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, log) = cw_app(Some(Paths::under(dir.path())));
    assert_eq!(app.cw_koch_lesson(), 1);
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    assert_eq!(app.mode(), Mode::Prompt);
    assert_eq!(
        app.status_text(),
        "Koch lesson 1 of 40, 2 characters, newest M. Group 1 of 2."
    );
    // The message, then the group queued after it on the CW engine.
    let first = group(&log, 2);
    assert_eq!(first.chars().count(), 5);
    assert!(first.chars().all(|c| c == 'K' || c == 'M'), "{first}");
    // Nothing shows the group before the answer.
    assert!(!app.status_text().contains(&first));

    app.dispatch(Command::Answer(first.to_lowercase()));
    assert_eq!(app.status_text(), "5 of 5, all correct. Group 2 of 2.");
    let second = group(&log, 4);
    app.dispatch(Command::Answer(second));
    assert_eq!(
        app.status_text(),
        "5 of 5, all correct. Round: 10 of 10, 100 percent. Lesson 2: added U."
    );
    assert_ne!(app.mode(), Mode::Prompt);
    assert_eq!(app.cw_koch_lesson(), 2);

    app.wait_for_writes();
    let kept = CwPractice::load(&Paths::under(dir.path())).unwrap();
    assert_eq!(kept.koch_lesson, 2);
    assert_eq!(kept.recent.len(), 1);
    let s = &kept.recent[0];
    assert_eq!(
        (s.drill, s.lesson, s.correct, s.total),
        (Drill::Koch, Some(1), 10, 10)
    );
}

#[test]
fn a_miss_is_said_in_words_and_below_the_mark_no_character_is_added() {
    let (mut app, log) = cw_app(None);
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    let first = group(&log, 2);
    let (sent, typed, answer) = one_wrong(&first);
    app.dispatch(Command::Answer(answer));
    let spaced: Vec<String> = first.chars().map(String::from).collect();
    assert_eq!(
        app.status_text(),
        format!(
            "4 of 5. Missed: {sent} as {typed}. Sent: {}. Group 2 of 2.",
            spaced.join(" ")
        )
    );
    let second = group(&log, 4);
    // One character not copied at all.
    app.dispatch(Command::Answer(second[1..].to_owned()));
    let status = app.status_text();
    assert!(
        status.starts_with(&format!("4 of 5. Missed: {} not copied.", &second[..1])),
        "{status}"
    );
    assert!(
        status.ends_with("Round: 8 of 10, 80 percent. 90 percent adds the next character."),
        "{status}"
    );
    assert_eq!(app.cw_koch_lesson(), 1);
}

#[test]
fn an_empty_answer_sends_the_group_again_and_escape_stops() {
    let (mut app, log) = cw_app(None);
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    let first = group(&log, 2);
    app.dispatch(Command::Answer(String::new()));
    assert_eq!(app.status_text(), "Again, group 1 of 2.");
    assert_eq!(group(&log, 4), first);
    assert_eq!(app.mode(), Mode::Prompt);
    app.dispatch(Command::Cancel);
    assert_eq!(app.status_text(), "Practice stopped.");
    assert_ne!(app.mode(), Mode::Prompt);
}

#[test]
fn with_another_engine_the_group_goes_to_practices_own_cw_engine_later() {
    let (speech, main) = recording_service_as("test-recording").unwrap();
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        settings: practice_settings(),
        ..AppConfig::for_tests()
    });
    app.seed_cw_practice(5);
    let (cw, sent) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    app.set_cw_practice_speech(cw);
    app.dispatch(Command::Action(ActionId::CwPracticeCharacters));
    assert_eq!(
        app.status_text(),
        "Random characters, 2 groups. Group 1 of 2."
    );
    // Not before the message has had time to be said.
    app.tick(Instant::now());
    let said = texts_after(&main, 1);
    assert_eq!(said, ["Random characters, 2 groups. Group 1 of 2."]);
    assert!(sent.texts().is_empty(), "{:?}", sent.texts());
    app.tick(Instant::now() + Duration::from_secs(60));
    let g = group(&sent, 1);
    assert_eq!(g.chars().count(), 5);
    // Never on the reader's engine.
    assert!(!main.texts().contains(&g));
    app.dispatch(Command::Answer(g));
    assert_eq!(app.status_text(), "5 of 5, all correct. Group 2 of 2.");
}

#[test]
fn without_a_cw_engine_practice_says_so() {
    let (speech, _main) = recording_service_as("test-recording").unwrap();
    let mut app = App::new(AppConfig {
        speech,
        settings: practice_settings(),
        ..AppConfig::for_tests()
    });
    app.dispatch(Command::Action(ActionId::CwPracticeWords));
    assert_eq!(
        app.status_text(),
        "Error: The CW engine did not start, so practice cannot send."
    );
    assert_ne!(app.mode(), Mode::Prompt);
}

// The assumptions of the practice spec's section 15 that were read and
// not run, each run here before the code that rests on it.

/// Everything the app said, through its announcer.
type Said = Shared<LogAnnouncer>;

/// What `said` holds, with the isolation marks of values taken out.
fn said_texts(s: &Said) -> Vec<String> {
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

/// An app on the recording double (not CW), saying everything to
/// `said`, with keying stepped (no thread, no device, no sound) and the
/// textweaver app's frontend said. Nothing says yet how keyed text is
/// shown: each test says it.
fn keyed_app(mut settings: Settings) -> (App, Said) {
    learning_tools_on(&mut settings);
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
    app.cw_keying_stepped();
    app.set_cw_frontend(CwFrontend::app());
    app.seed_cw_practice(11);
    (app, said)
}

fn no_thread(_: Box<dyn FnOnce() + Send>) -> std::io::Result<std::thread::JoinHandle<()>> {
    panic!("stepped keying asked for a thread")
}

#[test]
fn assumed_16_a_stepped_quiet_start_starts_no_thread_and_says_nothing() {
    let (mut app, said) = keyed_app(practice_settings());
    assert_eq!(
        app.cw_keying_start_quiet_with(no_thread),
        QuietStart::Started
    );
    assert!(app.cw_keying_active());
    assert!(said_texts(&said).is_empty(), "{:?}", said_texts(&said));
    let key = app.cw_key_state().unwrap();
    assert!(!key.tone_on);
    assert_eq!(key.last_tone_end_ms, None);
    // The real entry point, as practice calls it.
    assert_eq!(app.cw_keying_start_quiet(), QuietStart::AlreadyOn);
    app.cw_keying_stop_quiet();
    assert!(!app.cw_keying_active());
    assert!(app.cw_key_state().is_none());
    assert!(said_texts(&said).is_empty(), "{:?}", said_texts(&said));
}

/// The practice spec's Assumed 17, as found: the keying command runs over
/// a practice prompt, but like every command (`run_action`) it leaves the
/// prompt's mode; the prompt's model, with what was typed, stays. So a
/// sending round sees keying off first (R13, which reads the model) and
/// the prompt gone second (R50); a copy round sees the prompt gone.
#[test]
fn assumed_17_the_keying_command_runs_over_a_practice_prompt() {
    let (mut app, said) = keyed_app(practice_settings());
    app.set_cw_frontend_shows_text(true);
    app.cw_open_prompt(PromptPurpose::CwCopy);
    assert_eq!(app.mode(), Mode::Prompt, "after opening");
    app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(app.cw_keying_active());
    assert_ne!(app.mode(), Mode::Prompt, "a command leaves the prompt");
    assert_eq!(
        app.prompt_model().map(|p| p.purpose),
        Some(PromptPurpose::CwCopy)
    );
    app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(!app.cw_keying_active());
    assert_eq!(said_texts(&said).last().unwrap(), "CW keying off.");
    assert_eq!(
        app.prompt_model().map(|p| p.purpose),
        Some(PromptPurpose::CwCopy)
    );
}

#[test]
fn assumed_14_a_list_over_a_practice_prompt_takes_its_model_for_good() {
    let (mut app, _said) = keyed_app(practice_settings());
    app.cw_open_prompt(PromptPurpose::CwCopy);
    assert!(app.prompt_model().is_some());
    app.dispatch(Command::Action(ActionId::Settings));
    assert!(app.list_model().is_some());
    assert!(app.prompt_model().is_none());
    // Closing the list does not bring the practice prompt back.
    app.dispatch(Command::Cancel);
    assert!(app.prompt_model().is_none());
}

#[test]
fn assumed_5_the_prompt_model_holds_what_a_field_typed() {
    let (mut app, _said) = keyed_app(practice_settings());
    app.set_cw_frontend_fields(true);
    app.cw_open_prompt(PromptPurpose::CwCopy);
    app.dispatch(Command::Action(ActionId::CwKeying));
    app.cw_feed(&[Decoded::Char(Keyed::Text("k"))]);
    // It waits for the field, not in the model.
    assert_eq!(app.prompt_model().unwrap().text(), "");
    let typed = app.take_cw_typed();
    assert_eq!(typed.len(), 1);
    let FieldEdit::Replace { text, caret } = app.cw_type_into_field(&typed[0], "", 0..0, false)
    else {
        panic!("not typed");
    };
    assert_eq!((text.as_str(), caret), ("k", 1));
    app.cw_prompt_text_keyed(&text);
    assert_eq!(app.prompt_model().unwrap().text(), "k");
}

/// The rows of the list shown.
fn list_rows(app: &App) -> Vec<String> {
    app.list_model().expect("a list").items.clone()
}

/// Progress is a list, one fact a row (B6, R32): with no record one row;
/// after a round, the lesson, the mode and the latest scores, newest
/// last, and today's time.
#[test]
fn progress_names_the_lesson_and_the_latest_rounds() {
    let (mut app, log) = cw_app(None);
    app.set_cw_practice_date(Some("2026-12-11"));
    app.dispatch(Command::Action(ActionId::CwPracticeProgress));
    assert_eq!(
        app.list_model().map(|l| l.title.clone()).as_deref(),
        Some("Practice progress")
    );
    assert_eq!(list_rows(&app), ["No practice yet. Try Koch practice."]);
    app.dispatch(Command::Cancel);
    assert!(app.list_model().is_none(), "Escape closes it");
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    // The group follows the round's opening on the engine.
    let deadline = Instant::now() + Duration::from_secs(10);
    let n = loop {
        let texts = log.texts();
        if let Some(i) = texts
            .iter()
            .position(|t| t.starts_with("Koch lesson 1 of 40"))
        {
            break i + 2;
        }
        assert!(Instant::now() < deadline, "{texts:?}");
        std::thread::sleep(Duration::from_millis(2));
    };
    let first = group(&log, n);
    app.dispatch(Command::Answer(first));
    let second = group(&log, n + 2);
    app.advance_cw_practice_clock(Duration::from_secs(90));
    app.dispatch(Command::Answer(second));
    app.dispatch(Command::Action(ActionId::CwPracticeProgress));
    assert_eq!(
        list_rows(&app),
        [
            "Lesson: 2 of 40.",
            "Newest: U.",
            "Mode: copying.",
            "Copying: 100 percent.",
            "Today: 2 minutes.",
        ]
    );
    assert_eq!(app.list_model().unwrap().selected, 0, "row 1 first");
}

// Sending practice, the record of misses, the new drills and the waits
// that end (the practice spec's section 10). Stand-in tests set the key's
// state with `set_cw_practice_keying` and the answer with
// `PromptKey::SetText`; real-router tests feed keyed values through
// stepped keying and say how keyed text is shown.

/// Two groups of five a round, sent.
fn send_settings() -> Settings {
    let mut s = practice_settings();
    s.speech.cw.practice_mode = CwPracticeModeChoice::Send;
    s
}

/// The key's state on its clock.
fn key(tone_on: bool, last_end: Option<f64>, now: f64) -> CwKeyState {
    CwKeyState {
        tone_on,
        last_tone_end_ms: last_end,
        now_ms: now,
    }
}

/// `keyed_app` with the data folder under `paths`.
fn keyed_app_at(mut settings: Settings, paths: Option<Paths>) -> (App, Said) {
    learning_tools_on(&mut settings);
    let (speech, _log) = recording_service().unwrap();
    let said = Shared::new(LogAnnouncer::default());
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "test-recording".into(),
        announcer: Box::new(said.clone()),
        settings,
        paths,
        ..AppConfig::for_tests()
    });
    app.cw_keying_stepped();
    app.set_cw_frontend(CwFrontend::app());
    app.seed_cw_practice(11);
    (app, said)
}

/// A sending app whose keying is the stand-in, answering `start`, with
/// the key at rest at time 0 and no tone yet.
fn send_rig_at(start: QuietStart, paths: Option<Paths>) -> (App, Said) {
    let (mut app, said) = keyed_app_at(send_settings(), paths);
    app.set_cw_practice_keying(Some(PracticeKeying {
        start,
        state: Some(key(false, None, 0.0)),
        stops: 0,
    }));
    (app, said)
}

fn send_rig(start: QuietStart) -> (App, Said) {
    send_rig_at(start, None)
}

/// Sets the stand-in's key state, keeping its count of stops.
fn set_key(app: &mut App, state: Option<CwKeyState>) {
    let mut k = app.cw_practice_keying().expect("the stand-in");
    k.state = state;
    app.set_cw_practice_keying(Some(k));
}

/// A tick with the key at rest since `last_end`, its clock at `now`.
fn tick_at(app: &mut App, last_end: Option<f64>, now: f64) {
    set_key(app, Some(key(false, last_end, now)));
    app.tick(Instant::now());
}

fn stops(app: &App) -> u32 {
    app.cw_practice_keying().expect("the stand-in").stops
}

fn type_answer(app: &mut App, text: &str) {
    app.dispatch(Command::PromptKey(PromptKey::SetText(text.to_owned())));
}

fn press_enter(app: &mut App) {
    app.dispatch(Command::PromptKey(PromptKey::Enter));
}

fn koch(app: &mut App) -> Vec<Effect> {
    app.dispatch(Command::Action(ActionId::CwPracticeKoch))
}

/// The group a sending prompt shows, without its spaces ("KMKMK"); Koch
/// lesson 1 has letters only.
fn shown(app: &App) -> String {
    let label = &app.prompt_model().expect("a prompt").label;
    let rest = label.strip_prefix("Send: ").expect(label);
    let end = rest.find(". Group ").expect(label);
    rest[..end].split(' ').collect()
}

/// `g` one character at a time, as a group is written.
fn spaced(g: &str) -> String {
    g.chars().map(String::from).collect::<Vec<_>>().join(" ")
}

fn last(said: &Said) -> String {
    said_texts(said).last().cloned().unwrap_or_default()
}

/// Where in `said` the first line holding `part` is.
fn at(said: &Said, part: &str) -> usize {
    let texts = said_texts(said);
    texts
        .iter()
        .position(|t| t.contains(part))
        .unwrap_or_else(|| panic!("{part:?} not in {texts:?}"))
}

fn count_said(said: &Said, part: &str) -> usize {
    said_texts(said).iter().filter(|t| t.contains(part)).count()
}

const ALNUM: &str = "abcdefghijklmnopqrstuvwxyz0123456789";

/// A letter or figure as the decoder gives it.
fn keyed(c: char) -> Decoded {
    let c = c.to_ascii_lowercase();
    let i = ALNUM.find(c).expect("a letter or figure");
    Decoded::Char(Keyed::Text(&ALNUM[i..=i]))
}

fn code(pattern: &str) -> Decoded {
    Decoded::Char(Keyed::Unknown(Code::parse(pattern).unwrap()))
}

/// Lands what waits in the queue in the prompt, as the app's field does.
fn land(app: &mut App) {
    for t in app.take_cw_typed() {
        let now = app.prompt_model().expect("a prompt").text();
        let n = now.chars().count();
        if let FieldEdit::Replace { text, .. } = app.cw_type_into_field(&t, &now, n..n, false) {
            app.cw_prompt_text_keyed(&text);
        }
    }
}

#[test]
fn a_sending_round_shows_the_group_and_scores_what_was_keyed() {
    let (mut app, said) = send_rig(QuietStart::Started);
    koch(&mut app);
    assert_eq!(app.mode(), Mode::Prompt);
    let g = shown(&app);
    assert_eq!(g.chars().count(), 5);
    assert!(g.chars().all(|c| c == 'K' || c == 'M'), "{g}");
    let label = app.prompt_model().unwrap().label.clone();
    assert_eq!(label, format!("Send: {}. Group 1 of 2.", spaced(&g)));
    let status = app.status_text();
    assert!(
        status.starts_with("Sending. CW keying on for this round. "),
        "{status}"
    );
    assert!(
        status.ends_with(&format!(
            "Koch lesson 1 of 40, 2 characters, newest M. {label}"
        )),
        "{status}"
    );
    // Nothing is sent, so no engine is wanted and none is missed.
    assert_eq!(count_said(&said, "did not start"), 0);
    type_answer(&mut app, &g.to_lowercase());
    press_enter(&mut app);
    let g2 = shown(&app);
    assert_eq!(
        app.status_text(),
        format!("5 of 5, all correct. Send: {}. Group 2 of 2.", spaced(&g2))
    );
    let (sent, typed, answer) = one_wrong(&g2);
    type_answer(&mut app, &answer);
    press_enter(&mut app);
    let texts = said_texts(&said);
    assert_eq!(
        texts[texts.len() - 2],
        format!(
            "4 of 5. Missed: {sent} keyed as {typed}. You keyed: {}. Round: 9 of 10, 90 percent.",
            spaced(&answer)
        )
    );
    assert_eq!(texts.last().unwrap(), "CW keying off.");
    assert_eq!(stops(&app), 1);
    assert_ne!(app.mode(), Mode::Prompt);
}

#[test]
fn the_sending_prompt_has_its_own_purpose_and_words() {
    let (mut app, _said) = send_rig(QuietStart::AlreadyOn);
    let effects = koch(&mut app);
    assert!(
        effects.iter().any(|e| matches!(
            e,
            Effect::Prompt {
                purpose: PromptPurpose::CwSend,
                ..
            }
        )),
        "{effects:?}"
    );
    assert_eq!(app.prompt_model().unwrap().purpose, PromptPurpose::CwSend);
    let name = app.catalog().tr("prompt-cw-send");
    assert_eq!(name, "Key what is shown");
    assert!(!name.contains("heard"));
    assert_eq!(PromptPurpose::CwSend.label(), "Key what is shown");
    let locales = concat!(env!("CARGO_MANIFEST_DIR"), "/../textweaver-lexicon/locales");
    for lang in ["en", "de", "es", "fr", "pt", "ar"] {
        let file = format!("{locales}/{lang}/changes.ftl");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(
            text.lines().any(|l| l.starts_with("prompt-cw-send = ")),
            "{file}"
        );
    }
}

#[test]
fn a_rest_of_the_key_answers_the_practice_prompt() {
    let (mut app, said) = send_rig(QuietStart::AlreadyOn);
    koch(&mut app);
    tick_at(&mut app, None, 0.0);
    let g = shown(&app);
    type_answer(&mut app, &g.to_lowercase());
    // The last tone ended as the answer changed.
    tick_at(&mut app, Some(1000.0), 1000.0);
    tick_at(&mut app, Some(1000.0), 3999.0);
    assert_eq!(count_said(&said, "of 5"), 0, "a millisecond short");
    assert_eq!(app.prompt_model().unwrap().text(), g.to_lowercase());
    tick_at(&mut app, Some(1000.0), 4000.0);
    let g2 = shown(&app);
    assert_eq!(
        last(&said),
        format!("5 of 5, all correct. Send: {}. Group 2 of 2.", spaced(&g2))
    );
    assert_eq!(app.prompt_model().unwrap().text(), "");
    assert_eq!(app.prompt_model().unwrap().purpose, PromptPurpose::CwSend);
}

#[test]
fn the_rest_never_answers_another_prompt() {
    for (action, purpose) in [
        (ActionId::CommandPalette, PromptPurpose::CommandPalette),
        (ActionId::Find, PromptPurpose::Find),
    ] {
        let (mut app, said) = send_rig(QuietStart::AlreadyOn);
        // The find box needs a document.
        app.open_document(
            Document::from_plain_text(WORDS_A),
            DocKey::untitled(1),
            "Test".into(),
        );
        koch(&mut app);
        tick_at(&mut app, None, 0.0);
        app.dispatch(Command::Action(action));
        assert_eq!(app.prompt_model().map(|p| p.purpose), Some(purpose));
        // The palette has a mode of its own; whatever it is, it must hold.
        let mode = app.mode();
        type_answer(&mut app, "quit");
        tick_at(&mut app, Some(1000.0), 1000.0);
        tick_at(&mut app, Some(1000.0), 60_000.0);
        // The other prompt is as it was: open, with its text, and nothing ran.
        assert_eq!(app.mode(), mode);
        assert_eq!(app.prompt_model().map(|p| p.purpose), Some(purpose));
        assert_eq!(app.prompt_model().unwrap().text(), "quit");
        assert_eq!(count_said(&said, "of 5"), 0);
        assert_eq!(count_said(&said, "Practice stopped: its prompt closed."), 1);
        assert_eq!(stops(&app), 0, "keying was the learner's");
        app.tick(Instant::now());
        assert_eq!(count_said(&said, "Practice stopped"), 1, "said once");
    }
}

#[test]
fn a_round_whose_prompt_is_taken_gives_keying_back() {
    let (mut app, said) = send_rig(QuietStart::Started);
    koch(&mut app);
    app.dispatch(Command::Action(ActionId::CommandPalette));
    app.tick(Instant::now());
    let texts = said_texts(&said);
    assert_eq!(
        texts[texts.len() - 2],
        "Practice stopped: its prompt closed."
    );
    assert_eq!(texts.last().unwrap(), "CW keying off.");
    assert_eq!(stops(&app), 1);
}

#[test]
fn a_list_over_the_practice_prompt_ends_the_round() {
    let (mut app, said) = send_rig(QuietStart::Started);
    koch(&mut app);
    app.dispatch(Command::Action(ActionId::Settings));
    assert!(app.prompt_model().is_none());
    app.tick(Instant::now());
    assert_eq!(count_said(&said, "Practice stopped: its prompt closed."), 1);
    assert_eq!(last(&said), "CW keying off.");
    assert_ne!(app.mode(), Mode::Prompt);
    assert!(app.list_model().is_some(), "the list stays");
    assert_eq!(stops(&app), 1);
    assert_eq!(app.tick_interval(Instant::now()), IDLE_TICK);

    // A copy round, which holds no keying.
    let (mut app, said) = keyed_app(practice_settings());
    let (cw, _sent) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    app.set_cw_practice_speech(cw);
    koch(&mut app);
    assert_eq!(app.mode(), Mode::Prompt);
    app.dispatch(Command::Action(ActionId::Settings));
    app.tick(Instant::now());
    assert_eq!(last(&said), "Practice stopped: its prompt closed.");
    assert_ne!(app.mode(), Mode::Prompt);
    assert!(app.list_model().is_some());
}

#[test]
fn a_question_over_the_practice_prompt_holds_the_turn() {
    let (mut app, said) = send_rig(QuietStart::AlreadyOn);
    koch(&mut app);
    tick_at(&mut app, None, 0.0);
    let g = shown(&app);
    type_answer(&mut app, &g);
    tick_at(&mut app, Some(1000.0), 1000.0);
    app.ask_reset_colors();
    assert!(app.confirmation_pending());
    tick_at(&mut app, Some(1000.0), 100_000.0);
    assert_eq!(count_said(&said, "of 5"), 0, "nothing is ended");
    assert_eq!(count_said(&said, "Nothing keyed yet"), 0);
    assert_eq!(app.mode(), Mode::Prompt);
    app.dispatch(Command::Confirm(Confirm::No));
    assert!(!app.confirmation_pending());
    // One whole pause from the tick the guard came back.
    tick_at(&mut app, Some(1000.0), 100_000.0);
    tick_at(&mut app, Some(1000.0), 102_999.0);
    assert_eq!(count_said(&said, "of 5"), 0);
    tick_at(&mut app, Some(1000.0), 103_000.0);
    assert_eq!(count_said(&said, "5 of 5, all correct."), 1);
}

#[test]
fn a_turn_standing_still_ends_after_five_minutes() {
    let (mut app, said) = send_rig(QuietStart::Started);
    koch(&mut app);
    tick_at(&mut app, None, 0.0);
    app.ask_reset_colors();
    tick_at(&mut app, None, 299_999.0);
    assert_eq!(count_said(&said, "Practice stopped"), 0);
    tick_at(&mut app, None, 300_000.0);
    let texts = said_texts(&said);
    assert_eq!(
        texts[texts.len() - 2],
        "Practice stopped: nothing keyed for 5 minutes."
    );
    assert_eq!(texts.last().unwrap(), "CW keying off.");
    assert_eq!(stops(&app), 1);
}

#[test]
fn a_sending_round_is_pending_from_start_to_end() {
    let (mut app, _said) = send_rig(QuietStart::AlreadyOn);
    assert_eq!(app.tick_interval(Instant::now()), IDLE_TICK);
    koch(&mut app);
    assert_eq!(app.tick_interval(Instant::now()), BUSY_TICK);
    tick_at(&mut app, None, 0.0);
    app.ask_reset_colors();
    tick_at(&mut app, None, 1000.0);
    assert_eq!(app.tick_interval(Instant::now()), BUSY_TICK);
    app.dispatch(Command::Confirm(Confirm::No));
    tick_at(&mut app, None, 2000.0);
    assert_eq!(app.tick_interval(Instant::now()), BUSY_TICK);
    app.dispatch(Command::Cancel);
    assert_eq!(app.tick_interval(Instant::now()), IDLE_TICK);
}

#[test]
fn the_rest_waits_for_a_keyed_thing_in_the_queue() {
    let (mut app, said) = keyed_app(send_settings());
    // The app's way: keyed text waits for the window's own field.
    app.set_cw_frontend_fields(true);
    koch(&mut app);
    assert!(app.cw_keying_active());
    let g: Vec<char> = shown(&app).chars().collect();
    app.cw_feed(&[keyed(g[0])]);
    land(&mut app);
    app.cw_feed(&[keyed(g[1])]);
    // The router stays real; the rest is timed on the stand-in's clock,
    // since stepped keying's clock moves only with real contacts.
    app.set_cw_practice_keying(Some(PracticeKeying {
        start: QuietStart::AlreadyOn,
        state: Some(key(false, Some(1000.0), 1000.0)),
        stops: 0,
    }));
    app.tick(Instant::now());
    tick_at(&mut app, Some(1000.0), 10_000.0);
    assert_eq!(count_said(&said, "of 5"), 0, "a keyed thing waits");
    land(&mut app);
    let both: String = g[..2].iter().collect::<String>().to_lowercase();
    assert_eq!(app.prompt_model().unwrap().text(), both);
    tick_at(&mut app, Some(1000.0), 10_000.0);
    tick_at(&mut app, Some(1000.0), 12_999.0);
    assert_eq!(count_said(&said, "of 5"), 0);
    tick_at(&mut app, Some(1000.0), 13_000.0);
    assert_eq!(count_said(&said, "2 of 5."), 1, "{:?}", said_texts(&said));
}

#[test]
fn enter_with_a_keyed_thing_waiting_says_it_and_does_not_type_it_later() {
    let (mut app, said) = keyed_app(send_settings());
    // The app's way: keyed text waits for the window's own field.
    app.set_cw_frontend_fields(true);
    koch(&mut app);
    let g: Vec<char> = shown(&app).chars().collect();
    app.cw_feed(&[keyed(g[0])]);
    land(&mut app);
    app.cw_feed(&[keyed(g[1])]);
    press_enter(&mut app);
    let not_typed = format!("{} not typed.", g[1].to_ascii_lowercase());
    assert!(at(&said, &not_typed) < at(&said, "1 of 5."));
    assert_eq!(app.prompt_model().unwrap().text(), "");
    assert!(app.take_cw_typed().is_empty());
    // The next keyed character lands in the next group's prompt.
    let g2: Vec<char> = shown(&app).chars().collect();
    app.cw_feed(&[keyed(g2[0])]);
    land(&mut app);
    assert_eq!(
        app.prompt_model().unwrap().text(),
        g2[0].to_ascii_lowercase().to_string()
    );
}

#[test]
fn keyed_codes_never_end_a_sending_turn() {
    let (mut app, said) = keyed_app(send_settings());
    // The terminal reader's way: keyed text is typed into the core's prompt.
    app.set_cw_frontend_shows_text(true);
    koch(&mut app);
    assert!(app.cw_keying_active());
    let g = shown(&app);
    let mut feed: Vec<Decoded> = g.chars().map(keyed).collect();
    feed.push(keyed('e'));
    app.cw_feed(&feed);
    let typed = format!("{}e", g.to_lowercase());
    assert_eq!(app.prompt_model().unwrap().text(), typed);
    // The Enter, Escape and palette codes.
    app.cw_feed(&[code(".--..-"), code("--.-.."), code("-..---")]);
    assert_eq!(app.prompt_model().unwrap().purpose, PromptPurpose::CwSend);
    assert_eq!(app.prompt_model().unwrap().text(), typed);
    assert_eq!(app.mode(), Mode::Prompt);
    assert_eq!(count_said(&said, "of 5"), 0);
    assert_eq!(count_said(&said, "Enter and Escape codes are off here."), 3);
    // The Backspace code erases the wrong letter.
    app.cw_feed(&[code("-..--")]);
    assert_eq!(app.prompt_model().unwrap().text(), g.to_lowercase());
    // The rest, on the stand-in's clock.
    app.set_cw_practice_keying(Some(PracticeKeying {
        start: QuietStart::AlreadyOn,
        state: Some(key(false, Some(1000.0), 1000.0)),
        stops: 0,
    }));
    app.tick(Instant::now());
    tick_at(&mut app, Some(1000.0), 4000.0);
    assert_eq!(count_said(&said, "5 of 5, all correct."), 1);
}

#[test]
fn a_keyed_bt_and_ar_are_scored_as_their_signs() {
    // No drill asks for the plus sign (the course has none), so AR is
    // keyed after the group, and must be scored as one extra "plus", not
    // as four extra characters. A seed whose first random group holds the
    // equals sign and otherwise letters and figures; with no miss on
    // record the app draws the same.
    let (seed, g) = (0u64..10_000)
        .map(|s| (s, training::character_group(5, &mut Rng::new(s))))
        .find(|(_, g)| g.contains('=') && g.chars().all(|c| c == '=' || c.is_ascii_alphanumeric()))
        .expect("a seed");
    let (mut app, said) = keyed_app(send_settings());
    // The terminal reader's way: keyed text is typed into the core's prompt.
    app.set_cw_frontend_shows_text(true);
    app.seed_cw_practice(seed);
    app.dispatch(Command::Action(ActionId::CwPracticeCharacters));
    let mut feed: Vec<Decoded> = g
        .chars()
        .map(|c| match c {
            '=' => Decoded::Char(Keyed::Paragraph),
            c => keyed(c),
        })
        .collect();
    feed.push(Decoded::Char(Keyed::Text("<AR>")));
    app.cw_feed(&feed);
    let text = app.prompt_model().unwrap().text();
    assert!(text.contains('=') && text.ends_with('+'), "{text}");
    press_enter(&mut app);
    let line = &said_texts(&said)[at(&said, "Missed: ")];
    // Every sign asked was keyed right; the one miss is the extra plus,
    // which the check counts against the score, as it always has.
    assert!(
        line.starts_with("4 of 5. Missed: plus extra. You keyed: "),
        "{line}"
    );
    assert!(
        line.contains("equals") && !line.contains("not keyed"),
        "{line}"
    );
}

#[test]
fn the_quiet_start_says_the_keys_once_in_a_session() {
    let (mut app, said) = keyed_app(send_settings());
    koch(&mut app);
    let first = app.status_text();
    let head = "Sending. CW keying on for this round. ";
    assert!(first.starts_with(head), "{first}");
    let how = &first[head.len()..first.find("Koch lesson").unwrap()];
    assert!(!how.trim().is_empty(), "{first}");
    app.dispatch(Command::Cancel);
    assert_eq!(last(&said), "CW keying off.");
    assert!(!app.cw_keying_active());
    koch(&mut app);
    let second = app.status_text();
    assert!(
        second.starts_with("Sending. CW keying on for this round. Koch lesson"),
        "{second}"
    );
    app.dispatch(Command::Cancel);
    app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(app.cw_keying_active());
    koch(&mut app);
    let third = app.status_text();
    assert!(third.starts_with("Sending. Koch lesson"), "{third}");
}

#[test]
fn enter_on_nothing_says_the_group_again_when_sending() {
    let (mut app, _said) = send_rig(QuietStart::AlreadyOn);
    koch(&mut app);
    let g = shown(&app);
    press_enter(&mut app);
    assert_eq!(
        app.status_text(),
        format!("Again. Send: {}. Group 1 of 2.", spaced(&g))
    );
    assert_eq!(app.prompt_model().unwrap().purpose, PromptPurpose::CwSend);
    assert_eq!(shown(&app), g);
}

#[test]
fn nothing_keyed_is_said_once_after_thirty_seconds() {
    let (mut app, said) = send_rig(QuietStart::AlreadyOn);
    koch(&mut app);
    tick_at(&mut app, None, 0.0);
    tick_at(&mut app, None, 29_999.0);
    assert_eq!(count_said(&said, "Nothing keyed yet."), 0);
    tick_at(&mut app, None, 30_000.0);
    assert_eq!(
        last(&said),
        "Nothing keyed yet. Key the group, or press Escape to stop."
    );
    tick_at(&mut app, None, 60_000.0);
    assert_eq!(count_said(&said, "Nothing keyed yet."), 1);
    assert_eq!(app.prompt_model().unwrap().purpose, PromptPurpose::CwSend);
}

#[test]
fn a_sending_turn_left_alone_ends_after_five_minutes() {
    let (mut app, said) = send_rig(QuietStart::Started);
    koch(&mut app);
    tick_at(&mut app, None, 0.0);
    // A tone at one minute moves the limit.
    tick_at(&mut app, Some(60_000.0), 60_000.0);
    tick_at(&mut app, Some(60_000.0), 359_999.0);
    assert_eq!(count_said(&said, "Practice stopped"), 0);
    tick_at(&mut app, Some(60_000.0), 360_000.0);
    let texts = said_texts(&said);
    assert_eq!(
        texts[texts.len() - 2],
        "Practice stopped: nothing keyed for 5 minutes."
    );
    assert_eq!(texts.last().unwrap(), "CW keying off.");
    assert_eq!(stops(&app), 1);
    assert_ne!(app.mode(), Mode::Prompt);
    assert!(app.prompt_model().is_none());
}

/// Both groups of a sending round, each answered right with Enter.
fn send_a_perfect_round(app: &mut App) {
    for _ in 0..2 {
        let g = shown(app);
        type_answer(app, &g);
        press_enter(app);
    }
}

#[test]
fn sending_practice_turns_keying_on_and_off_again() {
    let (mut app, said) = send_rig(QuietStart::Started);
    koch(&mut app);
    send_a_perfect_round(&mut app);
    assert_eq!(stops(&app), 1);
    assert_eq!(last(&said), "CW keying off.");
}

#[test]
fn keying_that_was_on_stays_on() {
    let (mut app, said) = send_rig(QuietStart::AlreadyOn);
    koch(&mut app);
    assert!(!app.status_text().contains("CW keying on"));
    send_a_perfect_round(&mut app);
    assert_eq!(stops(&app), 0);
    assert!(last(&said).ends_with("Round: 10 of 10, 100 percent."));
    assert_eq!(count_said(&said, "CW keying off."), 0);
}

#[test]
fn keying_that_fails_to_start_starts_no_round() {
    let (mut app, said) = send_rig(QuietStart::Failed);
    koch(&mut app);
    assert!(
        last(&said).contains(
            "Could not start sending practice: CW keying did not turn on. Start again when the key is ready."
        ),
        "{:?}",
        said_texts(&said)
    );
    assert!(
        app.status_text().starts_with("Error: "),
        "{}",
        app.status_text()
    );
    assert_ne!(app.mode(), Mode::Prompt);
    assert!(app.prompt_model().is_none());
    assert_eq!(app.tick_interval(Instant::now()), IDLE_TICK);
}

#[test]
fn keying_going_off_stops_a_sending_round_and_closes_its_prompt() {
    let (mut app, said) = send_rig(QuietStart::Started);
    koch(&mut app);
    tick_at(&mut app, None, 0.0);
    set_key(&mut app, None);
    app.tick(Instant::now());
    assert_eq!(last(&said), "Practice stopped: CW keying went off.");
    assert_eq!(count_said(&said, "of 5"), 0);
    assert_eq!(stops(&app), 0);
    assert_ne!(app.mode(), Mode::Prompt);
    assert!(app.prompt_model().is_none());
    assert_eq!(app.tick_interval(Instant::now()), IDLE_TICK);
}

#[test]
fn keying_going_off_judges_what_was_keyed_so_far() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, said) = send_rig_at(QuietStart::Started, Some(paths.clone()));
    koch(&mut app);
    tick_at(&mut app, None, 0.0);
    let g = shown(&app);
    type_answer(&mut app, &g[..3]);
    set_key(&mut app, None);
    app.tick(Instant::now());
    let line = last(&said);
    assert!(line.starts_with("3 of 5. Missed: "), "{line}");
    assert!(line.contains("not keyed"), "{line}");
    assert!(
        line.ends_with("Practice stopped: CW keying went off."),
        "{line}"
    );
    assert!(app.prompt_model().is_none(), "no next prompt");
    assert_eq!(stops(&app), 0);
    app.wait_for_writes();
    let kept = CwPractice::load(&paths).unwrap();
    assert!(
        kept.recent.is_empty(),
        "a stopped round's score is not kept"
    );
    let (asked, missed) = ['K', 'M']
        .into_iter()
        .map(|c| kept.character_counts(c, CwPracticeMode::Send))
        .fold((0, 0), |(a, m), (x, y)| (a + x, m + y));
    assert_eq!((asked, missed), (5, 2));
}

#[test]
fn keying_turned_off_by_its_command_says_the_leftover_then_the_score_then_the_closing_line() {
    let (mut app, said) = keyed_app(send_settings());
    // The app's way: keyed text waits for the window's own field.
    app.set_cw_frontend_fields(true);
    koch(&mut app);
    let g: Vec<char> = shown(&app).chars().collect();
    app.cw_feed(&[keyed(g[0])]);
    land(&mut app);
    app.cw_feed(&[keyed(g[1])]);
    app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(!app.cw_keying_active());
    app.tick(Instant::now());
    let not_typed = format!("{} not typed.", g[1].to_ascii_lowercase());
    let off = at(&said, "CW keying off.");
    let score = at(&said, "1 of 5.");
    assert!(at(&said, &not_typed) < off);
    assert!(off < score);
    let texts = said_texts(&said);
    assert_eq!(score, texts.len() - 1);
    assert!(
        texts[score].ends_with("Practice stopped: CW keying went off."),
        "{texts:?}"
    );
}

#[test]
fn a_stopped_sending_turn_is_not_scored() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, said) = send_rig_at(QuietStart::Started, Some(paths.clone()));
    koch(&mut app);
    let g = shown(&app);
    type_answer(&mut app, &g[..2]);
    app.dispatch(Command::Cancel);
    let texts = said_texts(&said);
    assert_eq!(texts[texts.len() - 2], "Practice stopped.");
    assert_eq!(texts.last().unwrap(), "CW keying off.");
    assert_eq!(count_said(&said, "of 5"), 0);
    app.wait_for_writes();
    let kept = CwPractice::load(&paths).unwrap();
    assert!(kept.characters.is_empty(), "{:?}", kept.characters);
}

#[test]
fn a_round_started_over_a_sending_round_carries_or_ends_keying() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, said) = send_rig_at(QuietStart::Started, Some(paths.clone()));
    koch(&mut app);
    let (_, _, answer) = one_wrong(&shown(&app));
    type_answer(&mut app, &answer);
    press_enter(&mut app);
    // Sending over sending: keying is carried, and not said again.
    koch(&mut app);
    assert_eq!(stops(&app), 0);
    assert!(
        app.status_text().starts_with("Sending. Koch lesson"),
        "{}",
        app.status_text()
    );
    assert_eq!(count_said(&said, "CW keying on for this round."), 1);
    app.wait_for_writes();
    let kept = CwPractice::load(&paths).unwrap();
    assert!(
        !kept.characters.is_empty(),
        "the old round's misses are saved"
    );
    assert!(kept.recent.is_empty());
    // Copying over sending: keying goes off before the intro.
    app.update_settings(|s| s.speech.cw.practice_mode = CwPracticeModeChoice::Copy)
        .unwrap();
    let (cw, _sent) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    app.set_cw_practice_speech(cw);
    koch(&mut app);
    assert_eq!(stops(&app), 1);
    assert_eq!(app.prompt_model().unwrap().purpose, PromptPurpose::CwCopy);
    let texts = said_texts(&said);
    let off = texts.iter().rposition(|t| t == "CW keying off.").unwrap();
    let intro = texts
        .iter()
        .rposition(|t| t.starts_with("Koch lesson 1 of 40"))
        .unwrap();
    assert!(off < intro, "{texts:?}");
}

#[test]
fn a_sending_round_never_changes_the_koch_lesson() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, said) = send_rig_at(QuietStart::AlreadyOn, Some(paths.clone()));
    koch(&mut app);
    send_a_perfect_round(&mut app);
    assert!(last(&said).ends_with("Round: 10 of 10, 100 percent."));
    assert_eq!(count_said(&said, "added"), 0);
    assert_eq!(app.cw_koch_lesson(), 1);
    app.wait_for_writes();
    let kept = CwPractice::load(&paths).unwrap();
    assert_eq!(kept.koch_lesson, 1);
    assert_eq!(kept.recent.len(), 1);
    assert_eq!(kept.recent[0].mode, CwPracticeMode::Send);
}

/// The command steps through the four ways in the order copy, send,
/// listen, echo, says each, and marks the setting to be saved (R14).
#[test]
fn the_switch_command_flips_the_mode_and_says_it() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, _log) = cw_app(Some(paths.clone()));
    app.dispatch(Command::Action(ActionId::CwPracticeMode));
    assert_eq!(app.status_text(), "Practice by sending: key what is shown.");
    assert_eq!(
        app.settings().speech.cw.practice_mode,
        CwPracticeModeChoice::Send
    );
    // Marked to be saved.
    app.save_settings().unwrap();
    app.wait_for_writes();
    let file = std::fs::read_to_string(paths.settings_file()).unwrap();
    assert!(file.contains("practice_mode"), "{file}");
    for (said, mode) in [
        (
            "Practice by listening: hear it, then hear the answer.",
            CwPracticeModeChoice::Listen,
        ),
        (
            "Practice by echo: hear it, then key it back.",
            CwPracticeModeChoice::Echo,
        ),
        (
            "Practice by copying: type what you hear.",
            CwPracticeModeChoice::Copy,
        ),
    ] {
        app.dispatch(Command::Action(ActionId::CwPracticeMode));
        assert_eq!(app.status_text(), said);
        assert_eq!(app.settings().speech.cw.practice_mode, mode);
    }
    app.save_settings().unwrap();
    app.wait_for_writes();
    let file = std::fs::read_to_string(paths.settings_file()).unwrap();
    assert!(
        !file.contains("practice_mode = \"echo\""),
        "back to copying: {file}"
    );
}

#[test]
fn a_round_keeps_the_mode_it_started_in() {
    let (mut app, _said) = send_rig(QuietStart::AlreadyOn);
    koch(&mut app);
    app.update_settings(|s| s.speech.cw.practice_mode = CwPracticeModeChoice::Copy)
        .unwrap();
    let g = shown(&app);
    type_answer(&mut app, &g);
    press_enter(&mut app);
    assert_eq!(app.prompt_model().unwrap().purpose, PromptPurpose::CwSend);
    assert!(app.status_text().contains("Group 2 of 2."));
}

#[test]
fn a_copied_prosign_is_folded_in_the_app() {
    // The course has no plus sign to ask for: a typed AR after the group
    // is one extra "plus", and SK one extra "prosign", never four extras.
    let (mut app, log) = cw_app(None);
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    let first = group(&log, 2);
    app.dispatch(Command::Answer(format!("{first}<ar>")));
    let status = app.status_text();
    assert!(
        status.starts_with("4 of 5. Missed: plus extra. Sent: "),
        "{status}"
    );
    let second = group(&log, 4);
    app.dispatch(Command::Answer(format!("{second}<SK>")));
    let status = app.status_text();
    assert!(
        status.starts_with("4 of 5. Missed: prosign extra. Sent: "),
        "{status}"
    );
}

/// The first two groups of a Koch round in `app` (seed 11), the first
/// answered with one character wrong; also what that answer was.
fn two_koch_groups(app: &mut App, log: &SpeechLog) -> (String, String, String) {
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    let first = group(log, 2);
    let (_, _, answer) = one_wrong(&first);
    app.dispatch(Command::Answer(answer.clone()));
    (first, answer, group(log, 4))
}

#[test]
fn misses_are_kept_by_character_and_weigh_the_next_group() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, log) = cw_app(Some(paths.clone()));
    let (first, answer, second) = two_koch_groups(&mut app, &log);
    // What the app must draw: the same generator, weighted by the record.
    let mut rng = Rng::new(11);
    assert_eq!(training::koch_group(1, 5, &mut rng), first);
    let mut record = CwPractice::default();
    let check = training::check(&first, &answer);
    for (c, stood, missed) in training::outcomes(&first, &check) {
        record.record_character(c, CwPracticeMode::Copy, stood - missed, missed);
    }
    let weight = |c: char| {
        let (asked, missed) = record.character_counts(c, CwPracticeMode::Copy);
        training::miss_weight(asked, missed)
    };
    let mut plain = rng.clone();
    assert_eq!(
        training::koch_group_weighted(1, 5, &weight, &mut rng),
        second
    );
    assert_ne!(
        training::koch_group(1, 5, &mut plain),
        second,
        "the seed must tell the two apart"
    );
    app.dispatch(Command::Answer(second));
    app.wait_for_writes();
    let kept = CwPractice::load(&paths).unwrap();
    let c = first.chars().next().unwrap();
    let (asked, missed) = kept.character_counts(c, CwPracticeMode::Copy);
    assert!(asked > 0 && missed == 1, "{:?}", kept.characters);
    assert_eq!(kept.character_counts(c, CwPracticeMode::Send), (0, 0));
}

#[test]
fn weighting_off_draws_as_before() {
    let (speech, log) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    let mut settings = practice_settings();
    settings.speech.cw.practice_weighting = false;
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "CW (Morse code)".into(),
        settings,
        ..AppConfig::for_tests()
    });
    app.seed_cw_practice(11);
    let (first, _, second) = two_koch_groups(&mut app, &log);
    let mut rng = Rng::new(11);
    assert_eq!(training::koch_group(1, 5, &mut rng), first);
    assert_eq!(training::koch_group(1, 5, &mut rng), second);
}

#[test]
fn a_stopped_round_keeps_its_misses_and_not_its_score() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, log) = cw_app(Some(paths.clone()));
    let (first, _, _) = two_koch_groups(&mut app, &log);
    app.dispatch(Command::Cancel);
    assert_eq!(app.status_text(), "Practice stopped.");
    app.wait_for_writes();
    let kept = CwPractice::load(&paths).unwrap();
    assert!(kept.recent.is_empty());
    let c = first.chars().next().unwrap();
    assert_eq!(kept.character_counts(c, CwPracticeMode::Copy).1, 1);
}

#[test]
fn a_callsign_round_sends_one_call_sign_a_group_spelled() {
    let (mut app, log) = cw_app(None);
    app.dispatch(Command::Action(ActionId::CwPracticeCallsigns));
    assert_eq!(app.status_text(), "Call signs, 2 groups. Group 1 of 2.");
    let first = group(&log, 2);
    // The draws of the ruling, made again here; no call sign is written
    // in this test.
    assert_eq!(first, training::callsign(&mut Rng::new(11)));
    let (_, _, answer) = one_wrong(&first);
    app.dispatch(Command::Answer(answer));
    let status = app.status_text();
    assert!(
        status.contains(&format!("Sent: {}. Group 2 of 2.", spaced(&first))),
        "{status}"
    );
}

const WORDS_A: &str = "alpha bravo charlie delta echo foxtrot golf hotel india juliet.";
const WORDS_B: &str = "kilo lima mike november oscar papa quebec romeo sierra tango.";

/// The capital words of `text`, without its period.
fn caps(text: &str) -> Vec<String> {
    text.trim_end_matches('.')
        .split(' ')
        .map(str::to_uppercase)
        .collect()
}

fn document_app(text: &str) -> (App, SpeechLog) {
    let (mut app, log) = cw_app(None);
    app.open_document(
        Document::from_plain_text(text),
        DocKey::untitled(1),
        "Test".into(),
    );
    (app, log)
}

/// The words of the group sent just after `status` was said, waiting
/// for the speech thread, since the log's count can race it.
fn words_sent(log: &SpeechLog, status: &str) -> Vec<String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let texts = log.texts();
        if let Some(i) = texts.iter().rposition(|t| t == status)
            && let Some(g) = texts.get(i + 1)
        {
            return g.split_whitespace().map(str::to_owned).collect();
        }
        assert!(Instant::now() < deadline, "{texts:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn document_practice_draws_from_the_document_or_the_selection() {
    let text = format!("{WORDS_A} {WORDS_B}");
    // Reading mode, the whole document.
    let (mut app, log) = document_app(&text);
    app.dispatch(Command::Action(ActionId::CwPracticeDocument));
    assert_eq!(app.status_text(), "Document words, 2 groups. Group 1 of 2.");
    let all: Vec<String> = caps(WORDS_A).into_iter().chain(caps(WORDS_B)).collect();
    let sent = words_sent(&log, app.status_text());
    assert!(!sent.is_empty());
    assert!(sent.iter().all(|w| all.contains(w)), "{sent:?}");

    // Reading mode, the selection.
    let (mut app, log) = document_app(&text);
    let from = WORDS_A.chars().count() + 1;
    let to = text.chars().count();
    app.dispatch(Command::Select(CharRange::new(CharPos(from), CharPos(to))));
    app.dispatch(Command::Action(ActionId::CwPracticeDocument));
    assert_eq!(app.status_text(), "Selected words, 2 groups. Group 1 of 2.");
    let b = caps(WORDS_B);
    let sent = words_sent(&log, app.status_text());
    assert!(sent.iter().all(|w| b.contains(w)), "{sent:?}");

    // Edit mode: the editor's unsaved text and its selection.
    let (mut app, log) = document_app(WORDS_A);
    app.dispatch(Command::Action(ActionId::ToggleEditMode));
    assert_eq!(app.mode(), Mode::Edit);
    app.dispatch(Command::MoveCaret {
        by: CaretMove::DocumentEdge,
        direction: Direction::Forward,
        extend: false,
    });
    let added = WORDS_B.trim_end_matches('.');
    app.dispatch(Command::Insert(format!("\n{added}")));
    app.dispatch(Command::MoveCaret {
        by: CaretMove::LineEdge,
        direction: Direction::Backward,
        extend: true,
    });
    app.dispatch(Command::Action(ActionId::CwPracticeDocument));
    let status = app.status_text();
    assert!(status.starts_with("Selected words, 2 groups."), "{status}");
    let sent = words_sent(&log, status);
    assert!(sent.iter().all(|w| b.contains(w)), "{sent:?}");
}

#[test]
fn too_few_words_is_said() {
    let (mut app, _log) = document_app("one two, café three.");
    app.dispatch(Command::Action(ActionId::CwPracticeDocument));
    assert_eq!(
        app.status_text(),
        "Too few words to practice: 3, and 10 are needed. Only words of plain letters and figures count."
    );
    assert_ne!(app.mode(), Mode::Prompt);
}

#[test]
fn no_document_is_said() {
    let (mut app, _log) = cw_app(None);
    app.dispatch(Command::Action(ActionId::CwPracticeDocument));
    assert_eq!(
        app.status_text(),
        "No document is open. Open one, then start this practice again."
    );
    assert_ne!(app.mode(), Mode::Prompt);
}

#[test]
fn progress_names_the_characters_missed_most() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    std::fs::create_dir_all(&paths.data_dir).unwrap();
    let mut p = CwPractice::default();
    p.record_character('K', CwPracticeMode::Copy, 0, 3);
    p.record_character('R', CwPracticeMode::Copy, 1, 1);
    p.record_character('M', CwPracticeMode::Copy, 4, 0);
    p.record_character('R', CwPracticeMode::Send, 0, 1);
    p.save(&paths).unwrap();
    let (mut app, _log) = cw_app(Some(paths));
    app.dispatch(Command::Action(ActionId::CwPracticeProgress));
    assert_eq!(
        list_rows(&app),
        [
            "Lesson: 1 of 40.",
            "Newest: M.",
            "Mode: copying.",
            "Missed copying: K, R.",
            "Missed sending: R.",
        ]
    );
}

/// An app on another engine, starting practice's engine with `starter`.
fn starter_app(starter: SpeechStarter) -> App {
    let (speech, _main) = recording_service_as("test-recording").unwrap();
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        settings: practice_settings(),
        ..AppConfig::for_tests()
    });
    app.set_speech_starter(starter);
    app
}

/// Ticks until the round's prompt has gone, for at most 10 seconds of
/// waiting for the starter's thread. Every tick is at one frozen instant,
/// so practice's own time limit can never be what closes the round: only
/// the engine's answer, or its silence, can.
fn tick_until_closed(app: &mut App) {
    let frozen = Instant::now();
    let deadline = frozen + Duration::from_secs(10);
    while app.mode() == Mode::Prompt && Instant::now() < deadline {
        app.tick(frozen);
        std::thread::yield_now();
    }
}

const UNAVAILABLE: &str = "Error: The CW engine did not start, so practice cannot send.";

#[test]
fn a_practice_engine_that_never_starts_is_given_up_on() {
    // Never answers (until the test ends): given up on at 10 seconds.
    let (hold, wait) = std::sync::mpsc::channel::<()>();
    let wait = std::sync::Mutex::new(wait);
    let mut app = starter_app(Arc::new(move |_| {
        let _ = wait.lock().unwrap().recv();
        let (s, _) = recording_service().unwrap();
        (s, "test-recording".into(), Vec::new())
    }));
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    assert_eq!(app.mode(), Mode::Prompt);
    let t0 = Instant::now();
    app.tick(t0);
    app.tick(t0 + Duration::from_millis(9999));
    assert_eq!(app.mode(), Mode::Prompt);
    app.tick(t0 + Duration::from_secs(10));
    assert_eq!(app.status_text(), UNAVAILABLE);
    assert_ne!(app.mode(), Mode::Prompt);
    assert!(app.prompt_model().is_none());
    drop(hold);

    // Starts something that is not CW.
    let mut app = starter_app(Arc::new(|_| {
        let (s, _) = recording_service().unwrap();
        (s, "test-recording".into(), Vec::new())
    }));
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    tick_until_closed(&mut app);
    assert_eq!(app.status_text(), UNAVAILABLE);
    assert!(app.prompt_model().is_none());

    // The wait ends without a word: the sender is dropped. No thread and
    // no clock: one tick at a fixed instant must close the round.
    let (speech, _main) = recording_service_as("test-recording").unwrap();
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        settings: practice_settings(),
        ..AppConfig::for_tests()
    });
    let (tx, rx) = std::sync::mpsc::channel();
    app.set_cw_practice_starting(rx);
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    assert_eq!(app.mode(), Mode::Prompt);
    let t0 = Instant::now();
    app.tick(t0);
    assert_eq!(
        app.mode(),
        Mode::Prompt,
        "still waiting while the sender lives"
    );
    drop(tx);
    app.tick(t0);
    assert_eq!(app.status_text(), UNAVAILABLE);
    assert!(app.prompt_model().is_none());
}

/// A CW app with its data under `paths`, saying everything to `said`.
fn cw_app_said(paths: Paths) -> (App, SpeechLog, Said) {
    let (speech, log) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    let said = Shared::new(LogAnnouncer::default());
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "CW (Morse code)".into(),
        announcer: Box::new(said.clone()),
        settings: practice_settings(),
        paths: Some(paths),
        ..AppConfig::for_tests()
    });
    app.seed_cw_practice(11);
    (app, log, said)
}

/// A whole Koch round copied right, once `n` things were said before it.
fn copy_a_perfect_round(app: &mut App, log: &SpeechLog) {
    let n = log.texts().len();
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    let first = group(log, n + 2);
    app.dispatch(Command::Answer(first));
    let second = group(log, n + 4);
    app.dispatch(Command::Answer(second));
}

#[test]
fn an_unreadable_file_is_said_once_and_a_failed_save_is_said_once() {
    // A file that does not parse: set aside, and said first by the first
    // practice command, whichever it is; never by the lesson's read.
    for first in [ActionId::CwPracticeProgress, ActionId::CwPracticeKoch] {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path());
        std::fs::create_dir_all(&paths.data_dir).unwrap();
        std::fs::write(paths.cw_practice_file(), "not a practice file").unwrap();
        let (mut app, _log, said) = cw_app_said(paths.clone());
        assert_eq!(app.cw_koch_lesson(), 1);
        assert!(said_texts(&said).is_empty(), "{:?}", said_texts(&said));
        app.dispatch(Command::Action(first));
        const DAMAGED: &str = "Practice progress was damaged. It starts again, and the old file is kept as cw-practice.corrupt-";
        if first == ActionId::CwPracticeProgress {
            // Progress shows it as its first row, so the list opening
            // cannot cut it off (review finding 7).
            let rows = list_rows(&app);
            assert!(rows[0].starts_with(DAMAGED), "{rows:?}");
            assert_eq!(rows[1], "No practice yet. Try Koch practice.");
            assert_eq!(app.list_model().unwrap().selected, 0);
        } else {
            let status = app.status_text();
            assert!(status.starts_with(DAMAGED), "{status}");
        }
        app.dispatch(Command::Cancel);
        app.dispatch(Command::Action(ActionId::CwPracticeProgress));
        // Never again: not said, not a row.
        assert!(
            list_rows(&app).iter().all(|r| !r.contains("was damaged")),
            "{:?}",
            list_rows(&app)
        );
        // Said once: by the round, or as the list's first row.
        assert_eq!(
            count_said(&said, "was damaged"),
            1,
            "{:?}",
            said_texts(&said)
        );
        let kept = std::fs::read_dir(&paths.data_dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".corrupt-"))
            .count();
        assert_eq!(kept, 1, "the damaged file is kept");
    }

    // A file that cannot be read: said, and never written this session.
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    std::fs::create_dir_all(paths.cw_practice_file()).unwrap();
    let (mut app, log, said) = cw_app_said(paths.clone());
    app.dispatch(Command::Action(ActionId::CwPracticeProgress));
    assert!(
        list_rows(&app)[0].starts_with("Could not read practice progress: "),
        "{:?}",
        list_rows(&app)
    );
    app.dispatch(Command::Cancel);
    copy_a_perfect_round(&mut app, &log);
    app.wait_for_writes();
    app.tick(Instant::now());
    assert!(paths.cw_practice_file().is_dir());
    assert_eq!(count_said(&said, "Could not save practice progress"), 0);

    // A save that fails: said once in a session.
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    std::fs::create_dir_all(&paths.data_dir).unwrap();
    let (mut app, log, said) = cw_app_said(paths.clone());
    assert_eq!(app.cw_koch_lesson(), 1);
    // The file's place is taken after it was read.
    std::fs::create_dir_all(paths.cw_practice_file()).unwrap();
    for _ in 0..2 {
        copy_a_perfect_round(&mut app, &log);
        app.wait_for_writes();
        app.tick(Instant::now());
    }
    assert_eq!(count_said(&said, "Could not save practice progress: "), 1);
}

#[test]
fn quitting_during_a_round_keeps_what_its_checked_groups_earned() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, log) = cw_app(Some(paths.clone()));
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    let first = group(&log, 2);
    app.dispatch(Command::Answer(first));
    assert_eq!(app.mode(), Mode::Prompt, "the round is still under way");
    app.shutdown();
    let kept = CwPractice::load(&paths).unwrap();
    assert!(!kept.characters.is_empty(), "{kept:?}");
    let (asked, _) = kept.character_counts('K', CwPracticeMode::Copy);
    let (asked_m, _) = kept.character_counts('M', CwPracticeMode::Copy);
    assert_eq!(asked + asked_m, 5);
    // The round's score is not kept: it did not finish.
    assert!(kept.recent.is_empty());

    // A round with nothing checked writes nothing.
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, _log) = cw_app(Some(paths.clone()));
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    app.shutdown();
    assert!(!paths.cw_practice_file().exists());
}

#[test]
fn a_failed_start_over_a_replaced_round_leaves_no_practice_prompt() {
    // An old sending round over keying the learner turned on; then a
    // copy round that has no CW engine and no way to start one.
    let (mut app, _said) = send_rig_at(QuietStart::AlreadyOn, None);
    koch(&mut app);
    assert_eq!(
        app.prompt_model().map(|p| p.purpose),
        Some(PromptPurpose::CwSend)
    );
    let _ = app.update_settings(|s| s.speech.cw.practice_mode = CwPracticeModeChoice::Copy);
    koch(&mut app);
    assert!(app.prompt_model().is_none(), "no prompt no one shows");
    assert_ne!(app.mode(), Mode::Prompt);
}
