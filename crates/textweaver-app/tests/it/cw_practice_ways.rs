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
use textweaver_app::lexicon::args;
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
use textweaver_cw::{Decoded, Keyed};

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

/// One instant, taken once, that every tick of a test is a fixed offset
/// from: no test depends on how fast the machine runs.
struct Clock(Instant);

impl Clock {
    fn new() -> Clock {
        Clock(Instant::now())
    }

    /// A tick `secs` seconds after the clock's instant.
    fn secs(&self, app: &mut App, secs: u64) {
        self.ms(app, secs * 1000);
    }

    /// A tick `ms` milliseconds after the clock's instant.
    fn ms(&self, app: &mut App, ms: u64) {
        self.at(app, Duration::from_millis(ms));
    }

    /// A tick `after` the clock's instant.
    fn at(&self, app: &mut App, after: Duration) {
        app.tick(self.0 + after);
    }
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
        "Error: Listening needs a speaking voice. CW is the speech engine."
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
    let clock = Clock::new();
    koch(&mut app);
    // "Listening." is said once, when the round starts; a group's label
    // is the copy round's.
    assert_eq!(
        app.status_text(),
        "Listening. Each group, a pause, then the answer. \
         Koch lesson 1 of 40, 2 characters, newest M. Group 1 of 2."
    );
    assert_eq!(app.prompt_model().unwrap().label, "Group 1 of 2.");
    assert_eq!(purpose(&app), Some(PromptPurpose::CwListen));
    clock.secs(&mut app, 60);
    let first = nth(&sent, 1);
    // Not shown before its answer, nor said by the voice.
    assert!(!app.status_text().contains("Answer"));
    assert!(main.texts().iter().all(|t| !t.contains(&first)));
    clock.secs(&mut app, 600);
    let spaced: Vec<String> = first.chars().map(String::from).collect();
    assert_eq!(
        app.status_text(),
        format!("Answer: {}. Group 2 of 2.", spaced.join(" "))
    );
    assert_eq!(
        count_said(&said, "Listening."),
        1,
        "{:?}",
        said_texts(&said)
    );
    clock.secs(&mut app, 1200);
    nth(&sent, 2);
    clock.secs(&mut app, 2400);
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
    let clock = Clock::new();
    koch(&mut app);
    clock.secs(&mut app, 60);
    let first = nth(&sent, 1);
    app.dispatch(Command::PromptKey(PromptKey::Char('k')));
    assert_eq!(app.status_text(), "Listening. Enter repeats. Escape stops.");
    assert_eq!(app.prompt_model().unwrap().text(), "", "nothing typed");
    app.dispatch(Command::PromptKey(PromptKey::Enter));
    assert_eq!(app.status_text(), "Again. Listening, group 1 of 2.");
    clock.secs(&mut app, 120);
    assert_eq!(nth(&sent, 2), first, "the same group again");
    app.dispatch(Command::PromptKey(PromptKey::Char(' ')));
    assert_eq!(app.status_text(), "Again. Listening, group 1 of 2.");
    clock.secs(&mut app, 180);
    assert_eq!(nth(&sent, 3), first);
    // Pasted text is not typed either.
    app.dispatch(Command::PromptKey(PromptKey::Paste("e".into())));
    assert_eq!(app.status_text(), "Listening. Enter repeats. Escape stops.");
    assert_eq!(app.prompt_model().unwrap().text(), "");
    app.dispatch(Command::PromptKey(PromptKey::Escape));
    assert_eq!(app.status_text(), "Practice stopped.");
    assert!(app.prompt_model().is_none());
}

/// The graphical app sends a prompt's whole text, not keys (review
/// finding 1). A listening prompt takes none of it, as the terminal
/// reader's takes no key: the same text is nothing, a space repeats the
/// group at once, anything else gives the hint, and the text stays empty.
/// Enter on the empty field, as the graphical app sends it, repeats.
#[test]
fn in_listening_a_whole_field_of_text_is_taken_as_the_terminal_takes_keys() {
    let (mut app, _main, sent, _said) = voice_app(settings(CwPracticeModeChoice::Listen), None);
    let clock = Clock::new();
    koch(&mut app);
    clock.secs(&mut app, 60);
    let first = nth(&sent, 1);
    let before = app.status_text().to_owned();
    // The field as it is: nothing happens.
    app.dispatch(Command::PromptKey(PromptKey::SetText(String::new())));
    assert_eq!(app.status_text(), before);
    assert_eq!(purpose(&app), Some(PromptPurpose::CwListen));
    // A letter typed: the hint, and nothing is kept.
    app.dispatch(Command::PromptKey(PromptKey::SetText("k".into())));
    assert_eq!(app.status_text(), "Listening. Enter repeats. Escape stops.");
    assert_eq!(app.prompt_model().unwrap().text(), "");
    // A space typed: the group again, at once.
    app.dispatch(Command::PromptKey(PromptKey::SetText(" ".into())));
    assert_eq!(app.status_text(), "Again. Listening, group 1 of 2.");
    assert_eq!(app.prompt_model().unwrap().text(), "");
    clock.secs(&mut app, 120);
    assert_eq!(nth(&sent, 2), first);
    // The graphical app's Enter: the field's text, then Enter.
    app.dispatch(Command::PromptKey(PromptKey::SetText(String::new())));
    app.dispatch(Command::PromptKey(PromptKey::Enter));
    assert_eq!(app.status_text(), "Again. Listening, group 1 of 2.");
    clock.secs(&mut app, 180);
    assert_eq!(nth(&sent, 3), first);
}

/// A long listening answer is said whole, and only the status line shows
/// it cut, at a word or character boundary, ending "and more" (R17,
/// review finding 2). Both the middle group and the last are checked. An
/// own order of two long names makes every group's answer long.
#[test]
fn a_long_listening_answer_is_said_whole_and_shown_on_one_braille_line() {
    let mut s = settings(CwPracticeModeChoice::Listen);
    s.speech.cw.practice_group = 10;
    s.speech.cw.practice_order = CwPracticeOrder::Custom;
    s.speech.cw.practice_order_custom = "?(".into();
    let (mut app, _main, sent, said) = voice_app(s, None);
    let clock = Clock::new();
    koch(&mut app);
    let whole_of = |group: &str| {
        let names: Vec<&str> = group
            .chars()
            .filter(|c| !c.is_whitespace())
            .map(|c| match c {
                '?' => "question mark",
                '(' => "open bracket",
                _ => panic!("not in the order: {c}"),
            })
            .collect();
        format!("Answer: {}.", names.join(" "))
    };
    let check_cut = |answer: &str, whole: &str| {
        assert!(whole.chars().count() > 40, "ten names are long: {whole}");
        assert!(answer.chars().count() <= 40, "{answer}");
        let kept = answer
            .strip_prefix("Answer: ")
            .and_then(|a| a.strip_suffix(" and more."))
            .unwrap_or_else(|| panic!("cut with and more: {answer}"));
        assert!(!kept.is_empty(), "{answer}");
        assert!(whole.starts_with(&format!("Answer: {kept} ")), "{kept}");
    };
    clock.secs(&mut app, 60);
    let group = nth(&sent, 1);
    clock.secs(&mut app, 600);
    let whole = whole_of(&group);
    let status = app.status_text().to_owned();
    let answer = status.strip_suffix(" Group 2 of 2.").expect(&status);
    check_cut(answer, &whole);
    let heard = format!("{whole} Group 2 of 2.");
    assert_eq!(count_said(&said, &heard), 1, "{:?}", said_texts(&said));
    // The last group: said whole with the round's end, shown cut.
    clock.secs(&mut app, 1200);
    let group = nth(&sent, 2);
    clock.secs(&mut app, 2400);
    let whole = whole_of(&group);
    let status = app.status_text().to_owned();
    let answer = status
        .strip_suffix(" Listening round done: 2 groups.")
        .expect(&status);
    check_cut(answer, &whole);
    let heard = format!("{whole} Listening round done: 2 groups.");
    assert_eq!(count_said(&said, &heard), 1, "{:?}", said_texts(&said));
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
    let clock = Clock::new();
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
    clock.secs(&mut app, 60);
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
    let clock = Clock::new();
    koch(&mut app);
    clock.secs(&mut app, 60);
    let first = nth(&sent, 1);
    clock.secs(&mut app, 600);
    app.dispatch(Command::PromptKey(PromptKey::Enter));
    assert_eq!(app.status_text(), "Again. Key it. Group 1 of 2.");
    clock.secs(&mut app, 1200);
    assert_eq!(nth(&sent, 2), first);
    assert!(main.texts().iter().all(|t| !t.contains(&first)));
}

/// The labels of listening and echo at their longest, group 50 of 50,
/// fit one Braille line in each language (review finding 18).
#[test]
fn the_longest_listening_and_echo_labels_fit_forty_characters() {
    for lang in ["en", "ar", "de", "es", "fr", "pt"] {
        let mut s = settings(CwPracticeModeChoice::Echo);
        s.interface.language = lang.into();
        let (app, _main, _sent, _said) = voice_app(s, None);
        for id in [
            "cw-practice-group",
            "cw-practice-listen-again",
            "cw-practice-echo-group",
            "cw-practice-echo-again",
        ] {
            let label = app
                .catalog()
                .fmt(id, &args!["n" => 50u32, "groups" => 50u32]);
            let shown: String = label
                .chars()
                .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
                .collect();
            assert!(shown.chars().count() <= 40, "{lang} {id}: {shown}");
        }
    }
    let (app, _main, _sent, _said) = voice_app(settings(CwPracticeModeChoice::Echo), None);
    assert_eq!(
        app.catalog().fmt(
            "cw-practice-echo-again",
            &args!["n" => 50u32, "groups" => 50u32]
        ),
        "Again. Key it. Group 50 of 50."
    );
}

/// What was keyed while the group sounded is never the answer: the
/// field is cleared while it sounds, and once it has sounded what waits
/// in the keyed queue is dropped, saying nothing (review findings 8, 9).
/// Every tick is a fixed offset from one instant.
#[test]
fn echo_ignores_what_is_keyed_while_the_group_sounds() {
    let (mut app, _main, sent, _said) = voice_app(settings(CwPracticeModeChoice::Echo), None);
    let clock = Clock::new();
    koch(&mut app);
    app.dispatch(Command::PromptKey(PromptKey::SetText("km".into())));
    // The group is handed to the engine at 60 seconds and still sounds at
    // that same instant.
    clock.secs(&mut app, 60);
    nth(&sent, 1);
    clock.secs(&mut app, 60);
    assert_eq!(app.prompt_model().unwrap().text(), "", "keyed too early");
    // Enter while it sounds judges nothing: the group is sounded again.
    app.dispatch(Command::PromptKey(PromptKey::SetText("k".into())));
    app.dispatch(Command::PromptKey(PromptKey::Enter));
    assert_eq!(app.status_text(), "Again. Key it. Group 1 of 2.");
}

#[test]
fn echo_drops_keyed_text_waiting_from_before_it_takes_keying() {
    let s = settings(CwPracticeModeChoice::Echo);
    let (mut app, _main, sent, said) = voice_app(s.clone(), None);
    // Keying stepped, with no thread, in place of the key's stand-in: the
    // keyed queue is the real one.
    app.set_cw_practice_keying(None);
    app.set_cw_frontend_fields(true);
    let clock = Clock::new();
    koch(&mut app);
    assert!(app.cw_keying_active(), "echo turned keying on");
    // Sent at 60 seconds; keying is taken once it has sounded.
    let sent_at = Duration::from_secs(60);
    clock.at(&mut app, sent_at);
    let group = nth(&sent, 1);
    let ends = sent_at + sound_length(&s, &group);
    // A millisecond before its end, a character is keyed: the graphical
    // app's queue holds it.
    clock.at(&mut app, ends - Duration::from_millis(1));
    app.cw_feed(&[Decoded::Char(Keyed::Text("e"))]);
    let before = said_texts(&said);
    // At its end keying is taken: the queue is empty, and nothing was
    // said about what was dropped.
    clock.at(&mut app, ends);
    assert!(app.take_cw_typed().is_empty(), "dropped");
    assert_eq!(app.prompt_model().unwrap().text(), "");
    assert_eq!(said_texts(&said), before, "dropped quietly");
    // What is keyed from now on waits for the field as before.
    app.cw_feed(&[Decoded::Char(Keyed::Text("k"))]);
    assert_eq!(app.take_cw_typed().len(), 1);
}

/// How long `text` sounds at the speeds of `s`, as practice times it.
fn sound_length(s: &Settings, text: &str) -> Duration {
    let cw = &s.speech.cw;
    let options = textweaver_cw::Options {
        timing: textweaver_cw::Timing::new(cw.wpm, cw.effective_wpm),
        prosigns: cw.prosigns,
    };
    let ms = textweaver_cw::schedule(text, &options).length_ms.max(0.0);
    Duration::from_secs_f64(ms / 1000.0)
}

/// The listening pause, pinned (review finding 6): the answer comes at
/// the group's computed end plus the pause, measured from when the group
/// is sent, not a millisecond before; at two speeds, Farnsworth spacing
/// one of them, with a start delay set.
#[test]
fn the_listening_answer_waits_the_sound_and_the_pause_exactly() {
    for (wpm, effective) in [(20, 20), (15, 10)] {
        let mut s = settings(CwPracticeModeChoice::Listen);
        s.speech.cw.wpm = wpm;
        s.speech.cw.effective_wpm = effective;
        s.speech.cw.practice_delay_ms = 1500;
        s.speech.cw.practice_listen_pause_ms = 2000;
        let (mut app, _main, sent, _said) = voice_app(s.clone(), None);
        let clock = Clock::new();
        koch(&mut app);
        let sent_at = Duration::from_secs(3600);
        clock.at(&mut app, sent_at);
        let group = nth(&sent, 1);
        let answer = sent_at + sound_length(&s, &group) + Duration::from_millis(2000);
        clock.at(&mut app, answer - Duration::from_millis(1));
        assert!(
            !app.status_text().starts_with("Answer"),
            "{wpm}/{effective}: too early: {}",
            app.status_text()
        );
        clock.at(&mut app, answer + Duration::from_millis(1));
        assert!(
            app.status_text().starts_with("Answer"),
            "{wpm}/{effective}: {}",
            app.status_text()
        );
    }
}

#[test]
fn echo_is_judged_as_sending_kept_as_sending_and_never_moves_the_lesson() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (mut app, _main, sent, said) =
        voice_app(settings(CwPracticeModeChoice::Echo), Some(paths.clone()));
    let clock = Clock::new();
    for n in 1..=2 {
        if n == 1 {
            koch(&mut app);
        }
        // Sent, then sounded, at times that only go forward.
        clock.secs(&mut app, 1000 * n as u64);
        let g = nth(&sent, n);
        clock.secs(&mut app, 1000 * n as u64 + 500);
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
    // A prosign that cannot be judged is left out and named, once
    // (review finding 5); it is not counted with the other characters.
    let (mut app, _log, _said) = cw_app(
        with_order(CwPracticeOrder::Custom, "k m <sk> <BK> <SK>"),
        None,
    );
    koch(&mut app);
    assert_eq!(
        app.status_text(),
        "Own order: <SK>, <BK> left out. They cannot be judged yet. \
         Order: your own. Koch lesson 1 of 1, 2 characters, newest M. Group 1 of 2."
    );
    let (mut app, _log, _said) = cw_app(with_order(CwPracticeOrder::Custom, "km<SK>!"), None);
    koch(&mut app);
    assert!(
        app.status_text()
            .starts_with("Own order: <SK> left out. It cannot be judged yet. Order: your own."),
        "{}",
        app.status_text()
    );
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
        // Choosing the lesson says so first too (review finding 12).
        app.dispatch(Command::Cancel);
        app.dispatch(Command::Action(ActionId::CwPracticeLesson));
        assert_eq!(purpose(&app), Some(PromptPurpose::CwLesson));
        assert_eq!(
            app.status_text(),
            "Own order too short. Learn CW Online's order is used. Koch lesson, 1 to 40:",
            "{custom:?}"
        );
    }
    // An order in use says nothing more before the lesson prompt.
    let (mut app, _log, _said) = cw_app(with_order(CwPracticeOrder::Custom, "kmr"), None);
    app.dispatch(Command::Action(ActionId::CwPracticeLesson));
    assert_eq!(app.status_text(), "Koch lesson, 1 to 2:");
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
    let clock = Clock::new();
    koch(&mut app);
    clock.secs(&mut app, 60);
    nth(&sent, 1);
    app.advance_cw_practice_clock(Duration::from_secs(16 * 60));
    clock.secs(&mut app, 600);
    let status = app.status_text().to_owned();
    assert!(status.starts_with("Answer: "), "{status}");
    assert!(
        status.ends_with(&format!("{REMINDER} Group 2 of 2.")),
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

/// Every punctuation mark practice names, with its message.
const NAMED: [(char, &str); 18] = [
    ('.', "cw-char-period"),
    (',', "cw-char-comma"),
    ('=', "cw-char-equals"),
    ('/', "cw-char-slash"),
    ('?', "cw-char-question"),
    (':', "cw-char-colon"),
    ('\'', "cw-char-apostrophe"),
    ('-', "cw-char-hyphen"),
    ('(', "cw-char-open-bracket"),
    (')', "cw-char-close-bracket"),
    ('"', "cw-char-quote"),
    ('+', "cw-char-plus"),
    ('@', "cw-char-at"),
    ('!', "cw-char-exclamation"),
    ('&', "cw-char-ampersand"),
    (';', "cw-char-semicolon"),
    ('_', "cw-char-underscore"),
    ('$', "cw-char-dollar"),
];

/// Every progress row at the longest values that can occur fits 40
/// characters in each language (R32, review finding 3): an own order of
/// every character, its longest-named one last, at its top lesson; the
/// two longest names missed and confused, 200 times each; 100 percent
/// three times copying and sending; a whole day of practice. Each row
/// that holds something is there; none is dropped to fit.
#[test]
fn progress_rows_fit_forty_characters_in_six_languages() {
    // The number of rows English shows, for each practice mode in turn.
    let mut english_rows: Vec<usize> = Vec::new();
    for lang in ["en", "ar", "de", "es", "fr", "pt"] {
        let mut s = settings(CwPracticeModeChoice::Listen);
        s.interface.language = lang.into();
        // The names in this language, longest first.
        let (probe, _log, _said) = cw_app(s.clone(), None);
        let mut named: Vec<(char, usize)> = NAMED
            .iter()
            .map(|&(c, id)| (c, probe.catalog().tr(id).chars().count()))
            .collect();
        named.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        let (longest, second) = (named[0].0, named[1].0);
        let mut order: String = ('A'..='Z').chain('0'..='9').collect();
        order.extend(NAMED.iter().map(|&(c, _)| c).filter(|&c| c != longest));
        order.push(longest);
        s.speech.cw.practice_order = CwPracticeOrder::Custom;
        s.speech.cw.practice_order_custom = order;
        let total = probe_lessons(&s);

        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path());
        std::fs::create_dir_all(&paths.data_dir).unwrap();
        let mut p = CwPractice::default();
        p.set_lesson(CwPracticeOrder::Custom, total);
        for mode in [CwPracticeMode::Copy, CwPracticeMode::Send] {
            for c in [longest, second] {
                p.record_character(c, mode, 0, 99);
            }
            for _ in 0..200 {
                p.record_confusion(longest, second, mode);
            }
            for _ in 0..3 {
                p.record(textweaver_app::store::cw_practice::PracticeScore {
                    at: 1,
                    drill: textweaver_app::store::cw_practice::Drill::Koch,
                    lesson: Some(total),
                    correct: 100,
                    total: 100,
                    mode,
                    words: textweaver_app::store::cw_practice::WordSource::List,
                    order: CwPracticeOrder::Custom,
                    seconds: 0,
                    date: String::new(),
                });
            }
        }
        p.add_time("2026-12-11", 24 * 60 * 60);
        p.save(&paths).unwrap();
        for (at, mode) in [
            CwPracticeModeChoice::Copy,
            CwPracticeModeChoice::Send,
            CwPracticeModeChoice::Listen,
            CwPracticeModeChoice::Echo,
        ]
        .into_iter()
        .enumerate()
        {
            let mut s = s.clone();
            s.speech.cw.practice_mode = mode;
            let (mut app, _log, _said) = cw_app(s, Some(paths.clone()));
            app.set_cw_practice_date(Some("2026-12-11"));
            app.dispatch(Command::Action(ActionId::CwPracticeProgress));
            let rows = rows(&app);
            for r in &rows {
                assert!(r.chars().count() <= 40, "{lang}: {r}");
            }
            // No language drops a row to fit: each has as many rows as
            // English, which comes first and whose rows are named below.
            if lang == "en" {
                english_rows.push(rows.len());
            } else {
                assert_eq!(rows.len(), english_rows[at], "{lang}: {rows:?}");
            }
            let has = |start: &str| rows.iter().filter(|r| r.starts_with(start)).count();
            if lang == "en" {
                assert_eq!(rows[0], format!("Lesson: {total} of {total}."), "{lang}");
                assert!(rows[1].starts_with("Newest: "), "{lang}: {rows:?}");
            }
            assert!(
                rows[1].contains(
                    &probe
                        .catalog()
                        .tr(NAMED.iter().find(|n| n.0 == longest).unwrap().1)
                ),
                "{lang}: {rows:?}"
            );
            if lang == "en" {
                for start in [
                    "Order: ",
                    "Mode: ",
                    "Copying: 100, 100, 100 percent.",
                    "Sending: 100, 100, 100 percent.",
                    "Missed copying: ",
                    "Missed sending: ",
                    "Today: 1440 minutes.",
                ] {
                    assert_eq!(has(start), 1, "{lang}: {start}: {rows:?}");
                }
                assert_eq!(has("Confused: "), 2, "{lang}: {rows:?}");
            }
        }
    }
}

/// The lessons of the order `s` sets: its characters less one.
fn probe_lessons(s: &Settings) -> u8 {
    let own = textweaver_cw::training::parse_order(&s.speech.cw.practice_order_custom);
    u8::try_from(own.chars.len() - 1).unwrap()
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
