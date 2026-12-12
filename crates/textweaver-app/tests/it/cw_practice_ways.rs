//! Morse code practice, beta 7 learning spec Part B: listening and echo,
//! group size 1, the character orders, choosing the Koch lesson, the
//! session reminder, progress as a list with confusions and today's time,
//! and the three new prompt purposes over JSON-RPC. Recording doubles
//! stand in for the engines, and a stand-in for the key; nothing is
//! played.

use std::time::{Duration, Instant};

use serde_json::json;
use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::cw_source::{CwFrontend, CwKeyState, QuietStart};
use textweaver_app::keymap::ActionId;
use textweaver_app::rpc::{self, Server};
use textweaver_app::speech::Caps;
use textweaver_app::store::cw_practice::CwPractice;
use textweaver_app::store::{
    CwPracticeMode, CwPracticeModeChoice, CwPracticeOrder, Paths, Settings,
};
use textweaver_app::testing::{
    SpeechLog, learning_tools_on, recording_service, recording_service_with,
};
use textweaver_app::{App, AppConfig, Command, Mode, PracticeKeying, PromptKey, PromptPurpose};

type Said = Shared<LogAnnouncer>;

/// Two groups of five a round, the tools on, in `mode`.
fn settings(mode: CwPracticeModeChoice) -> Settings {
    let mut s = Settings::default();
    learning_tools_on(&mut s);
    s.speech.cw.practice_groups = 2;
    s.speech.cw.practice_group = 5;
    s.speech.cw.practice_mode = mode;
    s
}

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

fn count_said(said: &Said, part: &str) -> usize {
    said_texts(said).iter().filter(|t| t.contains(part)).count()
}

/// An app whose reading engine is CW, data under `paths`.
fn cw_app(s: Settings, paths: Option<Paths>) -> (App, SpeechLog, Said) {
    let (speech, log) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    let said = Shared::new(LogAnnouncer::default());
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "CW (Morse code)".into(),
        announcer: Box::new(said.clone()),
        settings: s,
        paths,
        ..AppConfig::for_tests()
    });
    app.seed_cw_practice(11);
    (app, log, said)
}

/// An app on a speaking engine, with practice's own CW engine (its log
/// returned) and the key's stand-in at rest.
fn voice_app(s: Settings, paths: Option<Paths>) -> (App, SpeechLog, SpeechLog, Said) {
    let (speech, main) = recording_service().unwrap();
    let said = Shared::new(LogAnnouncer::default());
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "test-recording".into(),
        announcer: Box::new(said.clone()),
        settings: s,
        paths,
        ..AppConfig::for_tests()
    });
    app.cw_keying_stepped();
    app.set_cw_frontend(CwFrontend::app());
    app.seed_cw_practice(11);
    let (cw, sent) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    app.set_cw_practice_speech(cw);
    app.set_cw_practice_keying(Some(PracticeKeying {
        start: QuietStart::Started,
        state: Some(rest(0.0)),
        stops: 0,
    }));
    (app, main, sent, said)
}

fn rest(now: f64) -> CwKeyState {
    CwKeyState {
        tone_on: false,
        last_tone_end_ms: None,
        now_ms: now,
    }
}

/// Waits for `log` to hold `n` utterances; the last of them.
fn nth(log: &SpeechLog, n: usize) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    while log.texts().len() < n && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    let texts = log.texts();
    assert!(texts.len() >= n, "{texts:?}");
    texts[n - 1].clone()
}

/// A tick `secs` seconds from now.
fn tick_in(app: &mut App, secs: u64) {
    app.tick(Instant::now() + Duration::from_secs(secs));
}

fn koch(app: &mut App) {
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
}

fn rows(app: &App) -> Vec<String> {
    app.list_model().expect("a list").items.clone()
}

fn purpose(app: &App) -> Option<PromptPurpose> {
    app.prompt_model().map(|p| p.purpose)
}

// ---- Listening ----

#[test]
fn listening_is_refused_while_cw_is_the_speech_engine() {
    let (mut app, _log, _said) = cw_app(settings(CwPracticeModeChoice::Listen), None);
    koch(&mut app);
    assert_eq!(
        app.status_text(),
        "Error: Listening practice needs a speaking voice. CW is the speech engine."
    );
    assert!(app.prompt_model().is_none());
    assert_ne!(app.mode(), Mode::Prompt);
}

#[test]
fn a_listening_round_sounds_pauses_answers_and_keeps_no_score() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, main, sent, said) =
        voice_app(settings(CwPracticeModeChoice::Listen), Some(paths.clone()));
    koch(&mut app);
    assert_eq!(
        app.status_text(),
        "Listening. Each group, a pause, then the answer. \
         Koch lesson 1 of 40, 2 characters, newest M. Listening. Group 1 of 2."
    );
    assert_eq!(purpose(&app), Some(PromptPurpose::CwListen));
    tick_in(&mut app, 60);
    let first = nth(&sent, 1);
    // Not shown before its answer, nor said by the voice.
    assert!(!app.status_text().contains("Answer"));
    assert!(main.texts().iter().all(|t| !t.contains(&first)));
    tick_in(&mut app, 600);
    let spaced: Vec<String> = first.chars().map(String::from).collect();
    assert_eq!(
        app.status_text(),
        format!("Answer: {}. Listening. Group 2 of 2.", spaced.join(" "))
    );
    tick_in(&mut app, 1200);
    nth(&sent, 2);
    tick_in(&mut app, 2400);
    let status = app.status_text().to_owned();
    assert!(status.starts_with("Answer: "), "{status}");
    assert!(
        status.ends_with("Listening round done: 2 groups."),
        "{status}"
    );
    assert!(app.prompt_model().is_none());
    assert_eq!(count_said(&said, "percent"), 0, "no score");
    app.wait_for_writes();
    let kept = CwPractice::load(&paths).unwrap();
    assert!(kept.recent.is_empty());
    assert!(kept.characters.is_empty());
    assert_eq!(kept.koch_lesson, 1);
}

#[test]
fn in_listening_any_key_says_how_and_enter_or_space_repeats() {
    let (mut app, _main, sent, _said) = voice_app(settings(CwPracticeModeChoice::Listen), None);
    koch(&mut app);
    tick_in(&mut app, 60);
    let first = nth(&sent, 1);
    app.dispatch(Command::PromptKey(PromptKey::Char('k')));
    assert_eq!(app.status_text(), "Listening. Enter repeats. Escape stops.");
    assert_eq!(app.prompt_model().unwrap().text(), "", "nothing typed");
    app.dispatch(Command::PromptKey(PromptKey::Enter));
    assert_eq!(app.status_text(), "Again. Listening, group 1 of 2.");
    tick_in(&mut app, 120);
    assert_eq!(nth(&sent, 2), first, "the same group again");
    app.dispatch(Command::PromptKey(PromptKey::Char(' ')));
    assert_eq!(app.status_text(), "Again. Listening, group 1 of 2.");
    tick_in(&mut app, 180);
    assert_eq!(nth(&sent, 3), first);
    // Pasted text is not typed either.
    app.dispatch(Command::PromptKey(PromptKey::Paste("e".into())));
    assert_eq!(app.status_text(), "Listening. Enter repeats. Escape stops.");
    assert_eq!(app.prompt_model().unwrap().text(), "");
    app.dispatch(Command::PromptKey(PromptKey::Escape));
    assert_eq!(app.status_text(), "Practice stopped.");
    assert!(app.prompt_model().is_none());
}

#[test]
fn a_long_listening_answer_fits_one_braille_line() {
    let mut s = settings(CwPracticeModeChoice::Listen);
    s.speech.cw.practice_group = 10;
    let (mut app, _main, sent, _said) = voice_app(s, None);
    app.dispatch(Command::Action(ActionId::CwPracticeWords));
    tick_in(&mut app, 60);
    let group = nth(&sent, 1);
    tick_in(&mut app, 600);
    let status = app.status_text().to_owned();
    let answer = status
        .split(" Listening. Group 2 of 2.")
        .next()
        .unwrap()
        .to_owned();
    assert!(answer.chars().count() <= 40, "{answer}");
    let full = format!(
        "Answer: {}.",
        group
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_uppercase()
    );
    if full.chars().count() > 40 {
        assert!(answer.ends_with(" and more."), "{answer}");
        let kept = answer
            .strip_prefix("Answer: ")
            .unwrap()
            .strip_suffix(" and more.")
            .unwrap();
        assert!(full.starts_with(&format!("Answer: {kept} ")), "{kept}");
    } else {
        assert_eq!(answer, full);
    }
}

// ---- Echo ----

#[test]
fn echo_is_refused_while_cw_is_the_speech_engine() {
    let (mut app, _log, _said) = cw_app(settings(CwPracticeModeChoice::Echo), None);
    koch(&mut app);
    assert_eq!(
        app.status_text(),
        "Error: Echo practice needs a speaking voice. CW is the speech engine."
    );
    assert!(app.prompt_model().is_none());
}

#[test]
fn echo_starts_keying_and_its_label_never_shows_the_group() {
    let (mut app, main, sent, said) = voice_app(settings(CwPracticeModeChoice::Echo), None);
    koch(&mut app);
    assert!(
        app.status_text()
            .starts_with("Echo practice: CW keying on for this round."),
        "{}",
        app.status_text()
    );
    assert!(
        app.status_text()
            .ends_with("Key what you heard. Group 1 of 2.")
    );
    assert_eq!(purpose(&app), Some(PromptPurpose::CwEcho));
    tick_in(&mut app, 60);
    let first = nth(&sent, 1);
    assert_eq!(
        app.prompt_model().unwrap().label,
        "Key what you heard. Group 1 of 2."
    );
    assert!(main.texts().iter().all(|t| !t.contains(&first)));
    assert_eq!(count_said(&said, &first), 0);
}

#[test]
fn echo_enter_on_nothing_sounds_the_group_again_and_never_says_it() {
    let (mut app, main, sent, _said) = voice_app(settings(CwPracticeModeChoice::Echo), None);
    koch(&mut app);
    tick_in(&mut app, 60);
    let first = nth(&sent, 1);
    tick_in(&mut app, 600);
    app.dispatch(Command::PromptKey(PromptKey::Enter));
    assert_eq!(
        app.status_text(),
        "Again. Key what you heard. Group 1 of 2."
    );
    tick_in(&mut app, 1200);
    assert_eq!(nth(&sent, 2), first);
    assert!(main.texts().iter().all(|t| !t.contains(&first)));
}

#[test]
fn echo_ignores_what_is_keyed_while_the_group_sounds() {
    let (mut app, _main, sent, _said) = voice_app(settings(CwPracticeModeChoice::Echo), None);
    koch(&mut app);
    app.dispatch(Command::PromptKey(PromptKey::SetText("km".into())));
    // The group is handed to the engine and still sounds.
    app.tick(Instant::now() + Duration::from_secs(60));
    nth(&sent, 1);
    app.tick(Instant::now() + Duration::from_secs(60));
    assert_eq!(app.prompt_model().unwrap().text(), "", "keyed too early");
    // Enter while it sounds judges nothing: the group is sounded again.
    app.dispatch(Command::PromptKey(PromptKey::SetText("k".into())));
    app.dispatch(Command::PromptKey(PromptKey::Enter));
    assert_eq!(
        app.status_text(),
        "Again. Key what you heard. Group 1 of 2."
    );
}

#[test]
fn echo_is_judged_as_sending_kept_as_sending_and_never_moves_the_lesson() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, _main, sent, said) =
        voice_app(settings(CwPracticeModeChoice::Echo), Some(paths.clone()));
    for n in 1..=2 {
        if n == 1 {
            koch(&mut app);
        }
        tick_in(&mut app, 60 * n as u64);
        let g = nth(&sent, n);
        tick_in(&mut app, 600 * n as u64);
        app.dispatch(Command::PromptKey(PromptKey::SetText(g.to_lowercase())));
        app.dispatch(Command::PromptKey(PromptKey::Enter));
    }
    assert_eq!(
        count_said(&said, "Round: 10 of 10, 100 percent."),
        1,
        "{:?}",
        said_texts(&said)
    );
    assert_eq!(count_said(&said, "added"), 0);
    // Keying it turned on is given back.
    assert_eq!(said_texts(&said).last().unwrap(), "CW keying off.");
    app.wait_for_writes();
    let kept = CwPractice::load(&paths).unwrap();
    assert_eq!(kept.koch_lesson, 1);
    assert_eq!(kept.recent.len(), 1);
    assert_eq!(kept.recent[0].mode, CwPracticeMode::Send);
}

// ---- Group size 1 ----

#[test]
fn group_size_one_draws_one_character_or_one_word() {
    let mut s = settings(CwPracticeModeChoice::Copy);
    s.speech.cw.practice_group = 1;
    let (mut app, log, _said) = cw_app(s.clone(), None);
    koch(&mut app);
    let g = nth(&log, 2);
    assert_eq!(g.chars().count(), 1, "{g}");
    assert!(g == "K" || g == "M", "{g}");
    let (mut app, log, _said) = cw_app(s, None);
    app.dispatch(Command::Action(ActionId::CwPracticeWords));
    let g = nth(&log, 2);
    assert!(!g.trim().is_empty());
    assert_eq!(g.split_whitespace().count(), 1, "{g}");
}

// ---- Orders ----

fn with_order(order: CwPracticeOrder, custom: &str) -> Settings {
    let mut s = settings(CwPracticeModeChoice::Copy);
    s.speech.cw.practice_order = order;
    s.speech.cw.practice_order_custom = custom.into();
    s
}

#[test]
fn cw_academys_order_is_said_and_drawn_from() {
    let (mut app, log, _said) = cw_app(with_order(CwPracticeOrder::Cwa, ""), None);
    koch(&mut app);
    assert_eq!(
        app.status_text(),
        "Order: CW Academy. Koch lesson 1 of 39, 2 characters, newest E. Group 1 of 2."
    );
    let g = nth(&log, 2);
    assert!(g.chars().all(|c| c == 'A' || c == 'E'), "{g}");
    assert_eq!(app.cw_koch_lesson(), 1);
}

#[test]
fn an_own_order_folds_case_counts_prosigns_and_says_what_was_left_out() {
    // k and m, AR as its sign, a repeat and a character with no code.
    let (mut app, log, _said) = cw_app(
        with_order(CwPracticeOrder::Custom, "k m <AR> k \u{a7}"),
        None,
    );
    koch(&mut app);
    assert_eq!(
        app.status_text(),
        "Own order: 2 characters left out. Order: your own. \
         Koch lesson 1 of 2, 2 characters, newest M. Group 1 of 2."
    );
    let g = nth(&log, 2);
    assert!(g.chars().all(|c| c == 'K' || c == 'M'), "{g}");
    // A character outside the default set but with a code is kept.
    let (mut app, _log, _said) = cw_app(with_order(CwPracticeOrder::Custom, "e!"), None);
    koch(&mut app);
    assert!(
        app.status_text()
            .starts_with("Order: your own. Koch lesson 1 of 1, 2 characters, newest "),
        "{}",
        app.status_text()
    );
}

#[test]
fn an_own_order_too_short_falls_back_to_learn_cw_onlines() {
    for custom in ["", "k", "kkk"] {
        let (mut app, _log, _said) = cw_app(with_order(CwPracticeOrder::Custom, custom), None);
        koch(&mut app);
        let status = app.status_text().to_owned();
        assert!(
            status.starts_with(
                "Own order too short. Learn CW Online's order is used. Koch lesson 1 of 40,"
            ),
            "{custom:?}: {status}"
        );
        assert!(!status.contains("Order: your own"), "{status}");
    }
}

#[test]
fn each_order_keeps_its_lesson_and_a_shorter_own_order_caps_it() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, _log, _said) = cw_app(
        with_order(CwPracticeOrder::Lcwo, "abcdef"),
        Some(paths.clone()),
    );
    let set = |app: &mut App, lesson: &str| {
        app.dispatch(Command::Action(ActionId::CwPracticeLesson));
        app.dispatch(Command::Answer(lesson.into()));
    };
    set(&mut app, "3");
    app.update_settings(|s| s.speech.cw.practice_order = CwPracticeOrder::Cwa)
        .unwrap();
    assert_eq!(app.cw_koch_lesson(), 1, "CW Academy's own lesson");
    app.update_settings(|s| s.speech.cw.practice_order = CwPracticeOrder::Custom)
        .unwrap();
    set(&mut app, "5");
    assert_eq!(app.cw_koch_lesson(), 5);
    app.update_settings(|s| s.speech.cw.practice_order_custom = "abc".into())
        .unwrap();
    assert_eq!(app.cw_koch_lesson(), 2, "capped to the new length");
    app.update_settings(|s| s.speech.cw.practice_order = CwPracticeOrder::Lcwo)
        .unwrap();
    assert_eq!(app.cw_koch_lesson(), 3);
    app.wait_for_writes();
    let kept = CwPractice::load(&paths).unwrap();
    assert_eq!(
        kept.koch_lesson, 3,
        "Learn CW Online's stays where beta 6 reads it"
    );
    assert_eq!(kept.lesson(CwPracticeOrder::Custom), 5);
}

#[test]
fn the_tree_lesson_view_follows_the_order_in_use() {
    let mut s = with_order(CwPracticeOrder::Cwa, "");
    s.speech.cw.tree_sound = false;
    s.speech.cw.tree_lesson_only = true;
    let (mut app, _log, said) = cw_app(s, None);
    app.dispatch(Command::Action(ActionId::CwTree));
    assert!(
        said_texts(&said)[0].starts_with("Morse code tree, lesson 1: 2 shown."),
        "{:?}",
        said_texts(&said)
    );
    assert_eq!(rows(&app)[4], "Show: lesson 1, 2 characters");
}

// ---- Choose the Koch lesson ----

#[test]
fn choosing_the_lesson_sets_it_says_it_and_escape_changes_nothing() {
    let (mut app, _log, _said) = cw_app(settings(CwPracticeModeChoice::Copy), None);
    app.dispatch(Command::Action(ActionId::CwPracticeLesson));
    assert_eq!(purpose(&app), Some(PromptPurpose::CwLesson));
    app.dispatch(Command::Answer("11".into()));
    assert_eq!(
        app.status_text(),
        "Koch lesson 11 of 40: 12 characters, newest W."
    );
    assert_eq!(app.cw_koch_lesson(), 11);
    // Not a lesson: said, and asked again with the text kept.
    app.dispatch(Command::Action(ActionId::CwPracticeLesson));
    assert_eq!(app.prompt_model().unwrap().text(), "11");
    for wrong in ["41", "0", "ten"] {
        app.dispatch(Command::Answer(wrong.into()));
        assert_eq!(
            app.status_text(),
            "Not a lesson: type a number from 1 to 40."
        );
        assert_eq!(purpose(&app), Some(PromptPurpose::CwLesson));
    }
    app.dispatch(Command::Cancel);
    assert!(app.prompt_model().is_none());
    assert_eq!(app.cw_koch_lesson(), 11);
    // During a round it is refused.
    koch(&mut app);
    app.dispatch(Command::Action(ActionId::CwPracticeLesson));
    assert_eq!(app.status_text(), "Stop practice first, with Escape.");
}

// ---- The session reminder ----

fn reminder_settings(mode: CwPracticeModeChoice) -> Settings {
    let mut s = settings(mode);
    s.speech.cw.practice_session_minutes = 15;
    s
}

const REMINDER: &str = "15 minutes of practice. A good place to stop.";

#[test]
fn the_reminder_comes_after_a_copied_group_once_its_time_is_reached() {
    let (mut app, log, said) = cw_app(reminder_settings(CwPracticeModeChoice::Copy), None);
    koch(&mut app);
    let first = nth(&log, 2);
    app.advance_cw_practice_clock(Duration::from_secs(16 * 60));
    app.dispatch(Command::Answer(first));
    assert_eq!(
        app.status_text(),
        format!("5 of 5, all correct. {REMINDER} Group 2 of 2.")
    );
    let second = nth(&log, 4);
    app.dispatch(Command::Answer(second));
    assert_eq!(
        count_said(&said, REMINDER),
        1,
        "said once, then counted again"
    );
    // Off at 0.
    let mut s = reminder_settings(CwPracticeModeChoice::Copy);
    s.speech.cw.practice_session_minutes = 0;
    let (mut app, log, said) = cw_app(s, None);
    koch(&mut app);
    let first = nth(&log, 2);
    app.advance_cw_practice_clock(Duration::from_secs(61 * 60));
    app.dispatch(Command::Answer(first));
    assert_eq!(count_said(&said, "of practice"), 0);
}

#[test]
fn the_reminder_comes_after_a_sent_group() {
    let (mut app, _main, _sent, _said) =
        voice_app(reminder_settings(CwPracticeModeChoice::Send), None);
    koch(&mut app);
    let label = app.prompt_model().unwrap().label.clone();
    let shown: String = label
        .strip_prefix("Send: ")
        .unwrap()
        .split(". Group ")
        .next()
        .unwrap()
        .split(' ')
        .collect();
    app.advance_cw_practice_clock(Duration::from_secs(16 * 60));
    app.dispatch(Command::PromptKey(PromptKey::SetText(shown)));
    app.dispatch(Command::PromptKey(PromptKey::Enter));
    assert!(
        app.status_text()
            .starts_with(&format!("5 of 5, all correct. {REMINDER} ")),
        "{}",
        app.status_text()
    );
}

#[test]
fn the_reminder_comes_after_a_listening_answer() {
    let (mut app, _main, sent, _said) =
        voice_app(reminder_settings(CwPracticeModeChoice::Listen), None);
    koch(&mut app);
    tick_in(&mut app, 60);
    nth(&sent, 1);
    app.advance_cw_practice_clock(Duration::from_secs(16 * 60));
    tick_in(&mut app, 600);
    let status = app.status_text().to_owned();
    assert!(status.starts_with("Answer: "), "{status}");
    assert!(
        status.ends_with(&format!("{REMINDER} Listening. Group 2 of 2.")),
        "{status}"
    );
}

// ---- Progress: confusions and today ----

#[test]
fn a_single_wrong_character_is_a_confusion_and_a_swap_is_not() {
    let (mut app, log, _said) = cw_app(settings(CwPracticeModeChoice::Copy), None);
    koch(&mut app);
    let first = nth(&log, 2);
    let chars: Vec<char> = first.chars().collect();
    // A swap of two different neighbours: two misses, no pair.
    let i = (0..chars.len() - 1)
        .find(|&i| chars[i] != chars[i + 1])
        .expect("two different neighbours");
    let mut swapped = chars.clone();
    swapped.swap(i, i + 1);
    app.dispatch(Command::Answer(swapped.iter().collect()));
    let second = nth(&log, 4);
    // One character wrong: one pair.
    let sent = second.chars().next().unwrap();
    let typed = if sent == 'K' { 'R' } else { 'K' };
    app.dispatch(Command::Answer(format!("{typed}{}", &second[1..])));
    app.dispatch(Command::Action(ActionId::CwPracticeProgress));
    let confused: Vec<String> = rows(&app)
        .into_iter()
        .filter(|r| r.starts_with("Confused"))
        .collect();
    assert_eq!(
        confused,
        [format!("Confused: {sent} as {typed}, 1 time, copying.")]
    );
}

#[test]
fn today_counts_only_rounds_of_todays_local_date() {
    let (mut app, log, _said) = cw_app(settings(CwPracticeModeChoice::Copy), None);
    app.set_cw_practice_date(Some("2026-12-11"));
    let round = |app: &mut App, n: usize, secs: u64| {
        koch(app);
        let first = nth(&log, n + 2);
        app.dispatch(Command::Answer(first));
        let second = nth(&log, n + 4);
        app.advance_cw_practice_clock(Duration::from_secs(secs));
        app.dispatch(Command::Answer(second));
    };
    round(&mut app, 0, 600);
    // Past midnight: yesterday's time is not today's.
    app.set_cw_practice_date(Some("2026-12-12"));
    app.dispatch(Command::Action(ActionId::CwPracticeProgress));
    assert!(
        rows(&app).iter().all(|r| !r.starts_with("Today")),
        "{:?}",
        rows(&app)
    );
    app.dispatch(Command::Cancel);
    let n = log.texts().len();
    round(&mut app, n, 120);
    app.dispatch(Command::Action(ActionId::CwPracticeProgress));
    assert_eq!(rows(&app).last().unwrap(), "Today: 2 minutes.");
}

#[test]
fn a_stopped_round_counts_its_time_and_quitting_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, log, _said) = cw_app(settings(CwPracticeModeChoice::Copy), Some(paths.clone()));
    app.set_cw_practice_date(Some("2026-12-11"));
    koch(&mut app);
    let first = nth(&log, 2);
    app.dispatch(Command::Answer(first));
    app.advance_cw_practice_clock(Duration::from_secs(300));
    app.dispatch(Command::Cancel);
    app.wait_for_writes();
    let kept = CwPractice::load(&paths).unwrap();
    assert!(kept.time_on("2026-12-11") >= 300);
    let before = kept.time_on("2026-12-11");
    // A round cut off by quitting adds nothing.
    let n = log.texts().len();
    koch(&mut app);
    let g = nth(&log, n + 2);
    app.dispatch(Command::Answer(g));
    app.advance_cw_practice_clock(Duration::from_secs(300));
    app.shutdown();
    let kept = CwPractice::load(&paths).unwrap();
    assert_eq!(kept.time_on("2026-12-11"), before);
}

/// Every progress row at its longest values fits 40 characters in each
/// language (R32).
#[test]
fn progress_rows_fit_forty_characters_in_six_languages() {
    for lang in ["en", "ar", "de", "es", "fr", "pt"] {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path());
        std::fs::create_dir_all(&paths.data_dir).unwrap();
        let mut p = CwPractice::default();
        p.set_lesson(CwPracticeOrder::Cwa, 39);
        // Long names, as many misses as can be shown, long confusions.
        for c in ['?', '(', '\'', ')', '/', '.'] {
            p.record_character(c, CwPracticeMode::Copy, 0, 99);
            p.record_character(c, CwPracticeMode::Send, 0, 99);
        }
        for _ in 0..150 {
            for (a, b) in [('?', '('), ('(', '\''), ('\'', '?')] {
                p.record_confusion(a, b, CwPracticeMode::Copy);
                p.record_confusion(a, b, CwPracticeMode::Send);
            }
        }
        for (mode, pct) in [(CwPracticeMode::Copy, 100), (CwPracticeMode::Send, 100)] {
            for _ in 0..3 {
                p.record(textweaver_app::store::cw_practice::PracticeScore {
                    at: 1,
                    drill: textweaver_app::store::cw_practice::Drill::Koch,
                    lesson: Some(39),
                    correct: pct,
                    total: 100,
                    mode,
                    words: textweaver_app::store::cw_practice::WordSource::List,
                    order: CwPracticeOrder::Lcwo,
                    seconds: 0,
                    date: String::new(),
                });
            }
        }
        p.add_time("2026-12-11", 59 * 60 + 1);
        p.save(&paths).unwrap();
        let mut s = settings(CwPracticeModeChoice::Listen);
        s.interface.language = lang.into();
        s.speech.cw.practice_order = CwPracticeOrder::Cwa;
        let (mut app, _log, _said) = cw_app(s, Some(paths));
        app.set_cw_practice_date(Some("2026-12-11"));
        app.dispatch(Command::Action(ActionId::CwPracticeProgress));
        let rows = rows(&app);
        assert!(rows.len() >= 8, "{lang}: {rows:?}");
        for r in &rows {
            assert!(r.chars().count() <= 40, "{lang}: {r}");
        }
    }
}

// ---- JSON-RPC ----

/// The purpose of the prompt `action` opens, over JSON-RPC, in an app
/// practicing in `mode` with practice's own CW engine and the key's
/// stand-in.
fn rpc_purpose(mode: CwPracticeModeChoice, action: &str) -> serde_json::Value {
    let (speech, _log) = recording_service().unwrap();
    let (announcer, queue) = rpc::announcer();
    let s = settings(mode);
    let mut app = App::new(AppConfig {
        speech,
        announcer,
        backend_name: "test-recording".into(),
        settings: s,
        ..AppConfig::for_tests()
    });
    let (cw, _sent) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    app.set_cw_practice_speech(cw);
    app.set_cw_practice_keying(Some(PracticeKeying {
        start: QuietStart::Started,
        state: Some(rest(0.0)),
        stops: 0,
    }));
    let mut server = Server::new(app, queue);
    let mut id = 0;
    let mut call = |method: &str, params: serde_json::Value| {
        id += 1;
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        server
            .handle(&msg.to_string())
            .into_iter()
            .find(|m| m.get("id") == Some(&json!(id)))
            .expect("a response")
    };
    call("action", json!({"id": action}));
    let r = call("prompt_state", json!({}));
    r["result"]["purpose"].clone()
}

#[test]
fn the_new_purposes_are_named_over_json_rpc() {
    assert_eq!(
        rpc_purpose(CwPracticeModeChoice::Copy, "cw_practice_lesson"),
        "cw_lesson"
    );
    assert_eq!(
        rpc_purpose(CwPracticeModeChoice::Listen, "cw_practice_koch"),
        "cw_listen"
    );
    assert_eq!(
        rpc_purpose(CwPracticeModeChoice::Echo, "cw_practice_koch"),
        "cw_echo"
    );
}
