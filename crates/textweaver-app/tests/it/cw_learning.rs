//! The switch for the Morse code learning tools (beta 7, the learning
//! spec's Part A): hidden tools are in no menu, list or palette; run any
//! other way they say the tools are off; the record rule; turning the
//! tools off mid-round; the settings section that follows the switch.
//! Recording doubles stand in for the engines; nothing is played.

use std::time::{Duration, Instant};

use serde_json::json;
use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::keymap::ActionId;
use textweaver_app::menu::{LEARNING, MenuId, MenuItemKind};
use textweaver_app::rpc::{self, Server};
use textweaver_app::speech::Caps;
use textweaver_app::store::cw_practice::CwPractice;
use textweaver_app::store::{Paths, Settings, SettingsStore};
use textweaver_app::testing::{
    learning_tools_on, morse_features_on, recording_service, recording_service_with,
};
use textweaver_app::{App, AppConfig, Command, Effect, ListKey, Mode, PromptPurpose};

/// What a hidden learning tool says.
const OFF: &str = "Morse learning tools are off. Turn them on in Tools, Morse code.";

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

/// An app with Morse code features on and the learning tools off, as a
/// new install that turned the features on has it.
fn off_app() -> (App, Said) {
    let mut s = Settings::default();
    morse_features_on(&mut s);
    app_at(s, None)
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

/// The rows of the list shown.
fn rows(app: &App) -> Vec<String> {
    app.list_model().expect("a list is shown").items.clone()
}

/// Chooses the row of the list shown that starts with `start`.
fn choose_row(app: &mut App, start: &str) {
    let items = rows(app);
    let n = items
        .iter()
        .position(|x| x.starts_with(start))
        .unwrap_or_else(|| panic!("no row {start}: {items:?}"));
    app.dispatch(Command::Choose(n));
}

/// The Morse code menu's rows, opened from F10 as the terminal shows it.
fn morse_menu_rows(app: &mut App) -> Vec<String> {
    app.dispatch(Command::Action(ActionId::Menu));
    choose_row(app, "Tools");
    choose_row(app, "Morse code");
    let items = rows(app);
    app.dispatch(Command::ListKey(ListKey::Escape));
    items
}

/// Tools off: no learning tool is in the F10 list, the command palette's
/// candidates (typed or recent), or the menu model a window builds its
/// native menus from; the switch is, not checked.
#[test]
fn hidden_tools_are_in_no_menu_list_or_palette() {
    let (mut app, _said) = off_app();
    let morse = morse_menu_rows(&mut app);
    assert!(
        morse.iter().any(|x| x.starts_with("Set up a Morse key")),
        "{morse:?}"
    );
    assert!(
        morse
            .iter()
            .any(|x| x.starts_with("Morse learning tools, not checked")),
        "{morse:?}"
    );
    for name in ["Koch practice", "Practice mode", "Morse code tree"] {
        assert!(!morse.iter().any(|x| x.starts_with(name)), "{morse:?}");
    }
    app.remember_command(ActionId::CwTree);
    for query in ["", "practice", "koch", "tree", "morse"] {
        let offered: Vec<ActionId> = app
            .palette_candidates(query)
            .into_iter()
            .map(|(a, _)| a)
            .collect();
        for a in LEARNING {
            assert!(!offered.contains(a), "{a:?} offered for {query:?}");
        }
        // A search for a hidden tool finds the switch, first where the
        // tool would have been the best match.
        if ["practice", "koch"].contains(&query) {
            assert_eq!(offered.first(), Some(&ActionId::CwLearning), "{query}");
        }
        if query == "tree" {
            assert!(offered.contains(&ActionId::CwLearning), "{offered:?}");
        }
    }
    let model: Vec<ActionId> = MenuId::ALL
        .iter()
        .flat_map(|&m| app.menu_view(m).items)
        .filter_map(|i| match i.kind {
            MenuItemKind::Action(a) => Some(a),
            _ => None,
        })
        .collect();
    for a in LEARNING {
        assert!(!model.contains(a), "{a:?} in the menu model");
    }
    assert!(model.contains(&ActionId::CwLearning));
    assert!(model.contains(&ActionId::CwSetupKey));
}

/// The same with the tools on: every learning tool, the Koch lesson
/// included (B3), is in the menu and the palette, and the switch says
/// checked.
#[test]
fn shown_tools_are_in_the_menu_and_the_palette() {
    let mut s = Settings::default();
    learning_tools_on(&mut s);
    let (mut app, _said) = app_at(s, None);
    let morse = morse_menu_rows(&mut app);
    assert!(
        morse
            .iter()
            .any(|x| x.starts_with("Morse learning tools, checked")),
        "{morse:?}"
    );
    for name in [
        "Koch practice",
        "Practice mode",
        "Choose the Koch lesson",
        "Practice progress",
        "Morse code tree",
    ] {
        assert!(morse.iter().any(|x| x.starts_with(name)), "{morse:?}");
    }
    let offered: Vec<ActionId> = app
        .palette_candidates("")
        .into_iter()
        .map(|(a, _)| a)
        .collect();
    for a in LEARNING {
        assert!(offered.contains(a), "{a:?}");
    }
}

/// A hidden tool run by a key, a recent row, JSON-RPC or an exact id in
/// the palette does not run: it says the tools are off.
#[test]
fn a_hidden_tool_run_any_way_says_the_tools_are_off() {
    let (mut app, said) = off_app();
    // By a key the user bound: the key dispatches the command.
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    assert_eq!(app.status_text(), OFF);
    assert_ne!(app.mode(), Mode::Prompt);
    assert!(app.prompt_model().is_none(), "no round");
    // By a recent row.
    app.dispatch(Command::RunCommand(ActionId::CwTree));
    assert_eq!(app.status_text(), OFF);
    assert!(app.list_model().is_none(), "the tree did not open");
    // By the palette, with the command's exact id.
    app.dispatch(Command::Action(ActionId::CommandPalette));
    app.dispatch(Command::Answer("cw_practice_progress".into()));
    assert_eq!(app.status_text(), OFF);
    assert_eq!(said_texts(&said).last().map(String::as_str), Some(OFF));
    // By JSON-RPC.
    let (speech, _log) = recording_service().unwrap();
    let (announcer, queue) = rpc::announcer();
    let mut settings = Settings::default();
    morse_features_on(&mut settings);
    let app = App::new(AppConfig {
        speech,
        announcer,
        backend_name: "test-recording".into(),
        settings,
        ..AppConfig::for_tests()
    });
    let mut server = Server::new(app, queue);
    let msg = json!({"jsonrpc": "2.0", "id": 1, "method": "action",
        "params": {"id": "cw_practice_mode"}});
    let out = server.handle(&msg.to_string());
    let response = out
        .iter()
        .find(|m| m.get("id") == Some(&json!(1)))
        .expect("a response");
    assert_eq!(response["result"]["status"], OFF, "{response}");
}

/// Words typed in the palette skip what is hidden: "koch" and Enter with
/// the tools off reaches their switch, which turns them on.
#[test]
fn koch_typed_in_the_palette_reaches_the_switch() {
    let (mut app, _said) = off_app();
    app.dispatch(Command::Action(ActionId::CommandPalette));
    app.dispatch(Command::Answer("koch".into()));
    assert_eq!(
        app.status_text(),
        "Morse learning tools on. They are in Tools, Morse code."
    );
    assert!(app.settings().speech.cw.learning);
    // With the tools on, the same words run Koch practice's own match.
    let offered = app.palette_candidates("koch");
    assert_eq!(offered[0].0, ActionId::CwPracticeKoch, "{offered:?}");
}

/// The check comes before an open prompt is left: a hidden tool over a
/// prompt leaves the prompt open.
#[test]
fn a_hidden_tool_over_a_prompt_leaves_the_prompt_open() {
    let (mut app, _said) = off_app();
    app.dispatch(Command::Action(ActionId::CommandPalette));
    assert_eq!(app.mode(), Mode::Command);
    assert!(app.prompt_model().is_some());
    app.dispatch(Command::Action(ActionId::CwTree));
    assert_eq!(app.status_text(), OFF);
    assert_eq!(app.mode(), Mode::Command);
    assert!(app.prompt_model().is_some());
}

/// Describing a hidden tool (Shift+F1, then its key) says it is off.
#[test]
fn describing_a_hidden_tool_says_it_is_off() {
    let (mut app, _said) = off_app();
    app.dispatch(Command::Action(ActionId::WhatDoesThisKeyDo));
    app.dispatch(Command::Action(ActionId::CwTree));
    let said = app.status_text();
    assert!(
        said.starts_with("Morse code tree: ")
            && said.ends_with(" Off: Morse learning tools are off."),
        "{said}"
    );
    assert!(app.list_model().is_none(), "described, not run");
}

/// The switch command says the new state, meaning first, and marks the
/// setting as the user's.
#[test]
fn the_switch_says_its_state_and_marks_it_set() {
    let (mut app, _said) = off_app();
    assert!(!app.settings().speech.cw.learning_explicit);
    app.dispatch(Command::Action(ActionId::CwLearning));
    assert_eq!(
        app.status_text(),
        "Morse learning tools on. They are in Tools, Morse code."
    );
    assert!(app.settings().speech.cw.learning);
    assert!(app.settings().speech.cw.learning_explicit);
    app.dispatch(Command::Action(ActionId::CwLearning));
    assert_eq!(app.status_text(), "Morse learning tools off.");
    assert!(!app.settings().speech.cw.learning);
    assert!(app.settings().speech.cw.learning_explicit);
}

/// The Koch lesson is available with the tools on: it asks for the lesson
/// of the order in use, with the current lesson as the starting text, on
/// a prompt of its own purpose (beta 7 learning spec, B3).
#[test]
fn the_koch_lesson_is_available_and_asks_for_a_lesson() {
    let mut s = Settings::default();
    learning_tools_on(&mut s);
    let (mut app, _said) = app_at(s, None);
    assert!(app.is_available(ActionId::CwPracticeLesson));
    let effects = app.dispatch(Command::Action(ActionId::CwPracticeLesson));
    assert!(
        effects.iter().any(|e| matches!(
            e,
            Effect::Prompt { label, purpose: PromptPurpose::CwLesson } if label == "Koch lesson, 1 to 40:"
        )),
        "{effects:?}"
    );
    assert_eq!(app.status_text(), "Koch lesson, 1 to 40:");
    assert_eq!(app.prompt_model().unwrap().text(), "1");
    // Off, it is refused as every learning tool is.
    let (mut app, _said) = off_app();
    app.dispatch(Command::Action(ActionId::CwPracticeLesson));
    assert!(app.prompt_model().is_none());
    assert_eq!(
        app.status_text(),
        "Morse learning tools are off. Turn them on in Tools, Morse code."
    );
}

/// Turning the tools off closes the progress list, as it closes the tree.
#[test]
fn turning_the_tools_off_closes_the_progress_list() {
    let mut s = Settings::default();
    learning_tools_on(&mut s);
    let (mut app, _said) = app_at(s, None);
    app.dispatch(Command::Action(ActionId::CwPracticeProgress));
    assert_eq!(
        app.list_model().map(|l| l.title.clone()).as_deref(),
        Some("Practice progress")
    );
    app.dispatch(Command::Action(ActionId::CwLearning));
    assert!(!app.settings().speech.cw.learning);
    assert!(app.list_model().is_none(), "the progress list is closed");
}

/// Saves the settings and waits for the writer.
fn save(app: &mut App) {
    app.save_settings().unwrap();
    app.wait_for_writes();
}

/// Settings as a start of the program reads them from `paths`.
fn load(paths: &Paths) -> Settings {
    SettingsStore::new(paths.clone()).load().0
}

/// The record rule: a practice record and no mark of the user's means
/// on, written at the next save; with no record, off.
#[test]
fn a_practice_record_turns_the_tools_on_until_the_user_sets_them() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let (app, _said) = app_at(load(&paths), Some(paths.clone()));
    assert!(!app.settings().speech.cw.learning, "no record: off");
    drop(app);

    CwPractice {
        koch_lesson: 3,
        ..CwPractice::default()
    }
    .save(&paths)
    .unwrap();
    let (mut app, _said) = app_at(load(&paths), Some(paths.clone()));
    assert!(app.settings().speech.cw.learning, "a record: on");
    assert!(!app.settings().speech.cw.learning_explicit);
    assert!(app.is_available(ActionId::CwPracticeKoch));
    // A save while the rule's "on" is in effect writes neither the value
    // nor the marker: only the user's own change goes to the file.
    app.dispatch(Command::Action(ActionId::ToggleLineNumbers));
    save(&mut app);
    let file = std::fs::read_to_string(paths.settings_file()).unwrap();
    assert!(
        file.contains("line_numbers"),
        "the other change is saved: {file}"
    );
    assert!(!file.contains("learning"), "{file}");
    drop(app);
    // Decided again at the next start, from the record.
    let reloaded = load(&paths);
    assert!(!reloaded.speech.cw.learning);
    assert!(!reloaded.speech.cw.learning_explicit);
    let (app, _said) = app_at(reloaded, Some(paths.clone()));
    assert!(
        app.settings().speech.cw.learning,
        "on again from the record"
    );
    drop(app);

    // A record that cannot be read counts as a record, and is left where
    // it is.
    let dir2 = tempfile::tempdir().unwrap();
    let paths2 = Paths::under(dir2.path());
    CwPractice::default().save(&paths2).unwrap();
    std::fs::write(paths2.cw_practice_file(), "{ \"koch_lesson\": 9, ").unwrap();
    let (app, _said) = app_at(load(&paths2), Some(paths2.clone()));
    assert!(app.settings().speech.cw.learning);
    assert!(paths2.cw_practice_file().exists(), "nothing set aside");
}

/// Off set by the user stays off across a save and a restart, record or
/// no record.
#[test]
fn off_set_by_the_user_stays_off_across_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    CwPractice {
        koch_lesson: 5,
        ..CwPractice::default()
    }
    .save(&paths)
    .unwrap();
    let (mut app, _said) = app_at(load(&paths), Some(paths.clone()));
    assert!(app.settings().speech.cw.learning);
    app.dispatch(Command::Action(ActionId::CwLearning));
    assert_eq!(app.status_text(), "Morse learning tools off.");
    save(&mut app);
    drop(app);
    let settings = load(&paths);
    assert!(!settings.speech.cw.learning);
    assert!(settings.speech.cw.learning_explicit);
    let (mut app, _said) = app_at(settings, Some(paths.clone()));
    assert!(!app.settings().speech.cw.learning, "off stays off");
    assert!(!app.is_available(ActionId::CwPracticeKoch));
    // Another save and start keep it off.
    app.dispatch(Command::Action(ActionId::ToggleLineNumbers));
    save(&mut app);
    drop(app);
    let (mut app, _said) = app_at(load(&paths), Some(paths.clone()));
    assert!(!app.settings().speech.cw.learning, "still off");
    // On, set by the user, is saved and comes back.
    app.dispatch(Command::Action(ActionId::CwLearning));
    save(&mut app);
    drop(app);
    let settings = load(&paths);
    assert!(settings.speech.cw.learning && settings.speech.cw.learning_explicit);
}

/// Sync never marks the switch, and an "on" from the record rule never
/// travels; an off set on another computer arrives with its marker and
/// puts a round away here.
#[test]
fn sync_carries_the_users_choice_and_puts_a_round_away() {
    let folder = tempfile::tempdir().unwrap();
    // The laptop practiced but never set the switch: on by the record.
    let mut laptop = SyncComputer::new(folder.path(), "laptop", true);
    let mut lab = SyncComputer::new(folder.path(), "lab", false);
    assert!(laptop.app.settings().speech.cw.learning);
    sync_settle(&mut laptop, &mut lab);
    assert!(
        !lab.app.settings().speech.cw.learning,
        "the record's on stayed on the laptop"
    );
    assert!(!lab.app.settings().speech.cw.learning_explicit);

    // The lab's user turns the tools on; it reaches the laptop marked.
    lab.app
        .set_setting("speech.cw.learning", json!(true))
        .unwrap();
    sync_settle(&mut laptop, &mut lab);
    assert!(laptop.app.settings().speech.cw.learning);
    assert!(laptop.app.settings().speech.cw.learning_explicit);

    // A round on the lab; the laptop's user turns the tools off.
    lab.app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    assert!(lab.app.cw_practice_in_round(), "a round runs on the lab");
    laptop
        .app
        .set_setting("speech.cw.learning", json!(false))
        .unwrap();
    laptop.settle();
    lab.settle();
    assert!(!lab.app.settings().speech.cw.learning, "off arrived");
    assert!(
        lab.app.settings().speech.cw.learning_explicit,
        "with the laptop's marker"
    );
    assert!(!lab.app.cw_practice_in_round(), "the round was put away");
    assert!(lab.app.prompt_model().is_none());
}

/// An existing toolbar button for a hidden tool, pressed, says the tools
/// are off.
#[test]
fn a_toolbar_button_for_a_hidden_tool_says_the_tools_are_off() {
    let mut s = Settings::default();
    morse_features_on(&mut s);
    s.gui.toolbar_buttons.push("cw_tree".into());
    let (mut app, _said) = app_at(s, None);
    assert!(
        app.bar_buttons(textweaver_app::buttons::Bar::Toolbar)
            .contains(&ActionId::CwTree),
        "the button stays"
    );
    // A button press runs its command.
    app.dispatch(Command::Action(ActionId::CwTree));
    assert_eq!(app.status_text(), OFF);
    assert!(app.list_model().is_none(), "the tree did not open");
}

/// With the tools off, a palette row that stands in for a hidden tool
/// says the switch's state, as its menu item does.
#[test]
fn the_switch_in_the_palette_says_its_state() {
    let (app, _said) = off_app();
    let offered = app.palette_candidates("koch");
    assert_eq!(offered[0].0, ActionId::CwLearning);
    assert!(
        offered[0]
            .1
            .starts_with("Morse learning tools, not checked"),
        "{:?}",
        offered[0]
    );
    let mut s = Settings::default();
    learning_tools_on(&mut s);
    let (on, _said) = app_at(s, None);
    let offered = on.palette_candidates("morse learning");
    assert_eq!(offered[0].0, ActionId::CwLearning);
    assert!(
        offered[0].1.starts_with("Morse learning tools"),
        "{:?}",
        offered[0]
    );
    assert!(!offered[0].1.contains("checked"), "{:?}", offered[0]);
}

/// One computer of the sync test: its own home and app on the CW double,
/// sharing the sync folder; with a practice record when `practiced`.
struct SyncComputer {
    app: App,
    _home: tempfile::TempDir,
    clock: Instant,
}

impl SyncComputer {
    fn new(folder: &std::path::Path, name: &str, practiced: bool) -> Self {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::under(home.path());
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        std::fs::create_dir_all(&paths.data_dir).unwrap();
        if practiced {
            CwPractice {
                koch_lesson: 3,
                ..CwPractice::default()
            }
            .save(&paths)
            .unwrap();
        }
        let mut settings = Settings::default();
        settings.sync.enabled = true;
        settings.sync.folder = Some(folder.to_owned());
        settings.sync.device_name = name.to_owned();
        settings.speech.cw.practice_groups = 2;
        settings.speech.cw.practice_group = 5;
        let (speech, _log) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
        let mut app = App::new(AppConfig {
            speech,
            self_voicing: true,
            backend_name: "CW (Morse code)".into(),
            settings,
            paths: Some(paths),
            ..AppConfig::for_tests()
        });
        app.seed_cw_practice(11);
        SyncComputer {
            app,
            _home: home,
            clock: Instant::now(),
        }
    }

    /// Ticks and waits for the writer until sync has nothing left to do.
    fn settle(&mut self) {
        for _ in 0..6 {
            self.clock += Duration::from_secs(5);
            self.app.tick(self.clock);
            self.app.wait_for_writes();
        }
    }
}

fn sync_settle(a: &mut SyncComputer, b: &mut SyncComputer) {
    for _ in 0..2 {
        a.settle();
        b.settle();
    }
}

/// An app on CW (the recording double under `cw`), the tools on, with
/// short rounds.
fn practice_app() -> App {
    let (speech, _log) = recording_service_with("cw", Caps::RAW_TEXT).unwrap();
    let mut s = Settings::default();
    learning_tools_on(&mut s);
    s.speech.cw.practice_groups = 2;
    s.speech.cw.practice_group = 5;
    let mut app = App::new(AppConfig {
        speech,
        self_voicing: true,
        backend_name: "CW (Morse code)".into(),
        settings: s,
        ..AppConfig::for_tests()
    });
    app.seed_cw_practice(11);
    app
}

/// A practice round is waiting for an answer.
fn in_round(app: &App) -> bool {
    app.prompt_model()
        .is_some_and(|p| matches!(p.purpose, PromptPurpose::CwCopy | PromptPurpose::CwSend))
}

/// Turning the tools off with their command mid-round stops the round,
/// as Escape would, then says the tools are off.
#[test]
fn turning_off_by_the_command_stops_a_round() {
    let mut app = practice_app();
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    assert!(in_round(&app), "a round runs");
    assert_eq!(app.mode(), Mode::Prompt);
    assert_eq!(
        app.prompt_model().map(|p| p.purpose),
        Some(PromptPurpose::CwCopy)
    );
    app.dispatch(Command::Action(ActionId::CwLearning));
    assert!(app.prompt_model().is_none(), "no round");
    assert_ne!(app.mode(), Mode::Prompt);
    assert!(app.prompt_model().is_none());
    assert_eq!(app.status_text(), "Morse learning tools off.");
    app.tick(Instant::now() + Duration::from_secs(60));
    assert!(app.prompt_model().is_none(), "no round");
}

/// The same through `set_setting`, the door of the settings screens and
/// JSON-RPC.
#[test]
fn turning_off_by_set_setting_stops_a_round_and_closes_the_tree() {
    let mut app = practice_app();
    app.dispatch(Command::Action(ActionId::CwPracticeKoch));
    assert!(in_round(&app), "a round runs");
    app.set_setting("speech.cw.learning", json!(false)).unwrap();
    assert!(app.prompt_model().is_none(), "no round");
    assert_ne!(app.mode(), Mode::Prompt);
    assert!(app.settings().speech.cw.learning_explicit);

    app.set_setting("speech.cw.learning", json!(true)).unwrap();
    app.dispatch(Command::Action(ActionId::CwTree));
    assert_eq!(
        app.list_model().map(|m| m.title.as_str()),
        Some("Morse code tree")
    );
    app.set_setting("speech.cw.learning", json!(false)).unwrap();
    assert!(app.list_model().is_none(), "the tree closed");
    app.tick(Instant::now());
    assert!(app.cw_tree_sounded().is_empty());
}

/// The settings section follows the switch: one row while off; a search
/// still finds a hidden row and says why.
#[test]
fn the_learning_section_shows_one_row_while_off() {
    let (mut app, _said) = off_app();
    app.dispatch(Command::Action(ActionId::Settings));
    choose_row(&mut app, "Morse code: learning, 1 setting");
    let items = rows(&app);
    assert_eq!(items.len(), 1, "{items:?}");
    assert!(items[0].starts_with("Morse learning tools: "), "{items:?}");
    for c in "pass mark".chars() {
        app.dispatch(Command::ListKey(ListKey::Char(c)));
    }
    let items = rows(&app);
    let row = items
        .iter()
        .find(|x| x.starts_with("CW practice pass mark: "))
        .expect("found");
    assert!(
        row.ends_with(". Applies when learning tools are on."),
        "{row}"
    );
    app.dispatch(Command::ListKey(ListKey::Escape));
    app.dispatch(Command::ListKey(ListKey::Escape));

    // On, the section lists all of its rows.
    app.set_setting("speech.cw.learning", json!(true)).unwrap();
    let n = app
        .settings_schema()
        .in_section(
            "morse-practice",
            &app.settings_context(),
            textweaver_app::Frontend::Terminal,
        )
        .len();
    assert_eq!(n, 13);
}

/// "Morse code: tree" follows the same switch: while on, the tree's four
/// rows in the app and its one (the sound) in the terminal; while off,
/// none, and the section is not listed in either.
#[test]
fn the_tree_section_follows_the_learning_switch() {
    use textweaver_app::Frontend::{Terminal, Window};
    let (mut app, _said) = off_app();
    let paths = |app: &App, here| -> Vec<String> {
        app.settings_schema()
            .in_section("morse-tree", &app.settings_context(), here)
            .iter()
            .map(|s| s.path.to_string())
            .collect()
    };
    let listed = |app: &App, here| {
        app.settings_schema()
            .sections_now(&app.settings_context(), here)
            .iter()
            .any(|s| s.id == "morse-tree")
    };
    for here in [Terminal, Window] {
        assert!(paths(&app, here).is_empty(), "{here:?} off");
        assert!(!listed(&app, here), "{here:?} off");
    }
    app.set_setting("speech.cw.learning", json!(true)).unwrap();
    assert_eq!(
        paths(&app, Window),
        [
            "speech.cw.tree_sound",
            "speech.cw.tree_view",
            "speech.cw.tree_zoom",
            "speech.cw.tree_direction",
        ]
    );
    assert_eq!(paths(&app, Terminal), ["speech.cw.tree_sound"]);
    for here in [Terminal, Window] {
        assert!(listed(&app, here), "{here:?} on");
    }
}

/// Every new line fits its meaning into 40 cells in all six languages:
/// the first clause of each status line, and the section's title.
#[test]
fn the_new_lines_lead_within_forty_cells() {
    use textweaver_app::lexicon::i18n::{Catalog, LANGUAGES};
    for lang in LANGUAGES {
        let (c, _) = Catalog::for_language(lang.tag, None);
        for id in [
            "cw-learning-on",
            "cw-learning-off",
            "cw-learning-hidden",
            "settings-applies-learning",
            "section-morse-practice",
            "section-morse-tree",
            "menu-morse",
            "name-cw-learning",
            "name-cw-practice-lesson",
            "name-cw-practice-mode",
        ] {
            let text = c.tr(id);
            let first = text
                .split(['.', ':', ';', '?', '!'])
                .next()
                .unwrap_or_default();
            assert!(
                first.chars().count() <= 40,
                "{}: {id} leads with {first:?}",
                lang.tag
            );
        }
    }
}
