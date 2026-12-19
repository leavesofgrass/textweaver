//! The one switch for every Morse code feature (beta 8, the page turner
//! and keying spec's Part I): off, nothing Morse is offered, no CW engine
//! is listed, no key or MIDI input is taken, and a Morse command run by
//! name says the features are off; the load rule turns them on once for
//! a reader whose settings show Morse use; turned off in use, everything
//! Morse is put away and nothing is erased. Recording doubles stand in
//! for the engines and a stand-in for the MIDI inputs: nothing is played
//! and no device of this machine is opened.

use std::sync::Arc;
use std::time::Instant;

use serde_json::json;
use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::cw_features::MORSE;
use textweaver_app::cw_midi::{MidiInputs, MidiPort, StandIn};
use textweaver_app::cw_source::{CwFrontend, KeyMods, KeyName, KeyPhase, KeyVerdict, MouseButton};
use textweaver_app::keymap::ActionId;
use textweaver_app::rpc::{self, Server};
use textweaver_app::settings_schema::SettingKind;
use textweaver_app::store::cw_practice::CwPractice;
use textweaver_app::store::{CwKeys, Paths, Settings, SettingsStore};
use textweaver_app::testing::{learning_tools_on, morse_features_on, recording_service};
use textweaver_app::{App, AppConfig, Command};

/// What a Morse command says while the features are off.
const OFF: &str = "Morse code features are off.";

/// Everything the app said, through its announcer.
type Said = Shared<LogAnnouncer>;

/// An app with `settings` and its data under `paths`, on the recording
/// double, saying everything to the returned log.
fn app_at(settings: Settings, paths: Option<Paths>) -> (App, Said) {
    let (speech, _log) = recording_service().unwrap();
    let said = Shared::new(LogAnnouncer::default());
    let app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "test-recording".into(),
        announcer: Box::new(said.clone()),
        settings,
        paths,
        ..AppConfig::for_tests()
    });
    (app, said)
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

/// Settings as a start of the program reads them from `paths`.
fn load(paths: &Paths) -> Settings {
    SettingsStore::new(paths.clone()).load().0
}

/// The speech engines the Settings dialog offers.
fn engines(app: &App) -> Vec<String> {
    let schema = app.settings_schema();
    let backend = schema.get("speech.backend").expect("the engine row");
    match &backend.kind {
        SettingKind::Choice { choices, .. } => choices
            .iter()
            .filter_map(|c| c.value.as_str().map(str::to_owned))
            .collect(),
        other => panic!("not a choice: {other:?}"),
    }
}

/// Off, as a new install has it: no CW among the engines, no Morse
/// setting on any screen or in a search, and CW refused as the engine;
/// the switch itself is found by a search for "Morse".
#[test]
fn off_lists_no_cw_engine_and_no_morse_setting() {
    let (mut app, _said) = app_at(Settings::default(), None);
    assert!(!app.morse_features_shown());
    assert!(
        !engines(&app).iter().any(|e| e == "cw"),
        "{:?}",
        engines(&app)
    );
    let schema = app.settings_schema();
    let c = app.catalog();
    let found: Vec<String> = schema
        .settings
        .iter()
        .filter(|s| !s.internal && s.matches(&c, "Morse"))
        .map(|s| s.path.clone())
        .collect();
    assert_eq!(found, vec!["speech.cw.features".to_owned()]);
    let shown: Vec<&str> = schema
        .settings
        .iter()
        .filter(|s| !s.internal && s.path.starts_with("speech.cw."))
        .map(|s| s.path.as_str())
        .collect();
    assert_eq!(shown, vec!["speech.cw.features"]);
    let refused = app.set_setting("speech.backend", json!("cw"));
    let why = refused.expect_err("CW is not offered while off");
    assert!(why.starts_with(OFF), "{why}");
    assert_ne!(app.settings().speech.backend, "cw");

    // On: CW is an engine again, and every Morse setting is back.
    app.set_setting("speech.cw.features", json!(true)).unwrap();
    assert!(engines(&app).iter().any(|e| e == "cw"));
    let schema = app.settings_schema();
    assert!(schema.get("speech.cw.wpm").is_some_and(|s| !s.internal));
}

/// Off: every Morse command, run by a key, the palette or a JSON-RPC call
/// by name, says the features are off and names the setting, and does
/// nothing.
#[test]
fn a_hidden_command_run_by_name_says_the_features_are_off() {
    let (mut app, _said) = app_at(Settings::default(), None);
    for &a in MORSE {
        assert!(!app.is_available(a), "{a:?}");
        app.dispatch(Command::Action(a));
        let status = app.status_text().to_owned();
        assert!(status.starts_with(OFF), "{a:?}: {status}");
        assert!(status.contains("Morse code features"), "{status}");
        assert!(status.contains("Voice and speech"), "{status}");
        assert!(!app.cw_keying_active(), "{a:?}");
        assert!(app.cw_tree_view().is_none(), "{a:?}");
    }
    // By the palette, with the command's exact id.
    app.dispatch(Command::Action(ActionId::CommandPalette));
    app.dispatch(Command::Answer("cw_keying".into()));
    assert!(app.status_text().starts_with(OFF), "{}", app.status_text());
    assert!(!app.cw_keying_active());
    // By JSON-RPC.
    let (speech, _log) = recording_service().unwrap();
    let (announcer, queue) = rpc::announcer();
    let app = App::new(AppConfig {
        speech,
        announcer,
        backend_name: "test-recording".into(),
        ..AppConfig::for_tests()
    });
    let mut server = Server::new(app, queue);
    let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "action",
        "params": {"id": "cw_tree"}});
    let out = server.handle(&msg.to_string());
    let response = out
        .iter()
        .find(|m| m.get("id") == Some(&json!(1)))
        .expect("a response");
    let status = response["result"]["status"].as_str().unwrap_or_default();
    assert!(status.starts_with(OFF), "{response}");
}

/// Off: no MIDI input is listed or opened, keying never starts, and no
/// keyboard key or mouse button is taken, even with keys chosen for
/// keying in the settings file.
#[test]
fn off_opens_no_midi_input_and_takes_no_key() {
    let mut settings = Settings::default();
    settings.speech.cw.keys_preset = CwKeys::Brackets;
    settings.speech.cw.mouse_keying = true;
    // A choice that is only the keys: not a sign of Morse use by itself
    // is beside the point here; the switch is set off by the user.
    settings.speech.cw.features_explicit = true;
    let (mut app, _said) = app_at(settings, None);
    assert!(!app.morse_features_shown());
    let stand_in = StandIn::new();
    stand_in.set_ports(vec![MidiPort {
        id: "usb-1".into(),
        name: "CTR2-MIDI".into(),
    }]);
    let inputs = MidiInputs::by_hand(stand_in.clone());
    app.set_midi_inputs(Some(Arc::clone(&inputs)));
    app.set_cw_frontend(CwFrontend::app());
    app.refresh_device_lists();
    app.dispatch(Command::Action(ActionId::CwKeying));
    app.dispatch(Command::Action(ActionId::CwSetupKey));
    app.dispatch(Command::Action(ActionId::CwChooseInput));
    inputs.settle();
    let now = Instant::now();
    app.tick(now);
    assert!(!app.cw_keying_active());
    assert!(
        !stand_in.log().iter().any(|l| l.starts_with("open ")),
        "{:?}",
        stand_in.log()
    );
    for k in [KeyName::BRACKET_LEFT, KeyName::BRACKET_RIGHT] {
        for phase in [KeyPhase::Press, KeyPhase::Release] {
            assert_eq!(
                app.cw_key(Some(k), phase, KeyMods::default(), now),
                KeyVerdict::Pass
            );
        }
    }
    assert!(!app.cw_mouse_live());
    assert!(!app.cw_mouse(Some(MouseButton::Left), true, now));
    assert!(!app.cw_mouse(Some(MouseButton::Left), false, now));
}

/// The load rule, one sign at a time: each turns the features on once,
/// says so on the status line, and is saved with its mark; a new reader
/// stays off, and an off the user set stays off whatever the signs.
#[test]
fn the_load_rule_turns_the_features_on_for_each_sign() {
    type Sign = fn(&mut Settings);
    let signs: [(&str, Sign); 3] = [
        ("CW engine", |s| s.speech.backend = "cw".into()),
        ("a Morse setting", |s| s.speech.cw.wpm = 30),
        ("the learning tools", |s| {
            s.speech.cw.learning = true;
            s.speech.cw.learning_explicit = true;
        }),
    ];
    for (name, sign) in signs {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path());
        let mut settings = Settings::default();
        sign(&mut settings);
        let (mut app, said) = app_at(settings, Some(paths.clone()));
        assert!(app.morse_features_shown(), "{name}");
        let texts = said_texts(&said);
        assert!(
            texts
                .iter()
                .any(|t| t.starts_with("Morse code features on.")),
            "{name}: {texts:?}"
        );
        app.save_settings().unwrap();
        app.wait_for_writes();
        drop(app);
        let reloaded = load(&paths);
        assert!(reloaded.speech.cw.features, "{name}");
        assert!(reloaded.speech.cw.features_explicit, "{name}");
        // Said once: the next start says nothing about it.
        let (app, said) = app_at(reloaded, Some(paths.clone()));
        assert!(app.morse_features_shown(), "{name}");
        assert!(
            !said_texts(&said)
                .iter()
                .any(|t| t.starts_with("Morse code features on.")),
            "{name}"
        );
    }

    // A practice record.
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (app, _said) = app_at(load(&paths), Some(paths.clone()));
    assert!(!app.morse_features_shown(), "a new reader: off");
    drop(app);
    CwPractice {
        koch_lesson: 3,
        ..CwPractice::default()
    }
    .save(&paths)
    .unwrap();
    let (app, said) = app_at(load(&paths), Some(paths.clone()));
    assert!(app.morse_features_shown(), "a practice record: on");
    assert!(
        said_texts(&said)
            .iter()
            .any(|t| t.starts_with("Morse code features on."))
    );
    drop(app);

    // Off set by the user stays off, record or not.
    let mut settings = load(&paths);
    settings.speech.cw.features = false;
    settings.speech.cw.features_explicit = true;
    settings.speech.cw.wpm = 30;
    let (app, said) = app_at(settings, Some(paths.clone()));
    assert!(!app.morse_features_shown(), "off stays off");
    assert!(
        !said_texts(&said)
            .iter()
            .any(|t| t.starts_with("Morse code features on."))
    );
}

/// Turned off in use: keying stops, the tree closes, speech moves from CW
/// to the default engine with a line that says so, and every Morse value
/// stays in the settings file.
#[test]
fn turning_off_in_use_puts_everything_away_and_erases_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let mut settings = Settings::default();
    learning_tools_on(&mut settings);
    settings.speech.cw.wpm = 28;
    let (mut app, _said) = app_at(settings, Some(paths.clone()));
    app.set_setting("speech.backend", json!("cw")).unwrap();
    assert_eq!(app.settings().speech.backend, "cw");
    app.cw_keying_stepped();
    app.set_cw_frontend(CwFrontend::app());
    app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(app.cw_keying_active());
    app.dispatch(Command::Action(ActionId::CwTree));
    assert!(app.cw_tree_view().is_some());

    let said = app.set_setting("speech.cw.features", json!(false)).unwrap();
    assert!(
        said.contains("Speech left CW for the default engine."),
        "{said}"
    );
    assert!(!app.morse_features_shown());
    assert!(!app.cw_keying_active());
    assert!(app.cw_tree_view().is_none());
    assert!(app.list_model().is_none());
    assert_eq!(
        app.settings().speech.backend,
        Settings::default().speech.backend
    );
    // Nothing Morse is erased.
    assert_eq!(app.settings().speech.cw.wpm, 28);
    assert!(app.settings().speech.cw.learning);
    app.save_settings().unwrap();
    app.wait_for_writes();
    drop(app);
    let reloaded = load(&paths);
    assert!(!reloaded.speech.cw.features);
    assert!(reloaded.speech.cw.features_explicit);
    assert_eq!(reloaded.speech.cw.wpm, 28);
    assert!(reloaded.speech.cw.learning);

    // On again: the learning tools come back as they were.
    let (mut app, _said) = app_at(reloaded, Some(paths));
    assert!(!app.is_available(ActionId::CwTree));
    app.set_setting("speech.cw.features", json!(true)).unwrap();
    assert!(app.is_available(ActionId::CwTree));
}

/// The learning tools stay a second level under the switch: off hides
/// them whatever their own switch says; on shows them as their own switch
/// says.
#[test]
fn the_learning_tools_are_a_second_level() {
    let mut settings = Settings::default();
    morse_features_on(&mut settings);
    let (app, _said) = app_at(settings, None);
    assert!(app.is_available(ActionId::CwKeying));
    assert!(app.is_available(ActionId::CwLearning));
    assert!(!app.is_available(ActionId::CwTree), "learning tools off");

    let mut settings = Settings::default();
    learning_tools_on(&mut settings);
    settings.speech.cw.features = false;
    let (app, _said) = app_at(settings, None);
    assert!(!app.is_available(ActionId::CwTree), "features off");
    assert!(!app.is_available(ActionId::CwLearning));
}
