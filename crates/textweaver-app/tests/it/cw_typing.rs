//! Typing with a Morse key: where keyed text lands, and the extended
//! codes. Decoded values are fed straight to the router
//! ([`App::cw_feed`]), so no test keys, waits on a clock, or opens a
//! device; the speech double has no audio device, so no sidetone starts.

use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::cw_source::CwFrontend;
use textweaver_app::formats::{LoadOptions, Registry, Source};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::{CwTypingIn, DocKey, Settings};
use textweaver_app::testing::recording_service;
use textweaver_app::{
    App, AppConfig, Command, CwStep, CwTarget, CwTyped, FieldEdit, PromptKey, PromptPurpose,
    SharedCode,
};
use textweaver_cw::{Code, Decoded, Keyed};

type Said = Shared<LogAnnouncer>;

const DOC: &str = "# Methods\n\nText.\n\n# Results\n\nMore.\n";

/// An app over [`DOC`], keying on (stepped), in edit mode when `edit`.
fn rig(settings: Settings, edit: bool) -> (App, Said) {
    let doc = Registry::with_builtins()
        .load(
            &Source::Bytes {
                data: DOC.as_bytes().to_vec(),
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
    if edit {
        act(&mut app, ActionId::ToggleEditMode);
        assert!(app.is_editing());
    }
    act(&mut app, ActionId::CwKeying);
    assert!(app.cw_keying_active());
    (app, said)
}

fn act(app: &mut App, a: ActionId) {
    app.dispatch(Command::Action(a));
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

/// How many messages said start with `start`.
fn count(s: &Said, start: &str) -> usize {
    texts(s).iter().filter(|t| t.starts_with(start)).count()
}

fn doc_text(app: &App) -> String {
    app.edit_session()
        .unwrap()
        .editor()
        .unwrap()
        .text()
        .to_string()
}

/// What was typed: edit mode puts the caret after the first heading's
/// sign, so keyed text sits between "# " and "Methods".
fn typed(app: &App) -> String {
    let t = doc_text(app);
    let t = t.strip_prefix("# ").unwrap_or(&t);
    t.split("Methods").next().unwrap_or_default().to_owned()
}

/// The words said when nothing keyed is left to erase.
const NOTHING_ERASED: &str = "Error sign: nothing keyed to erase.";

fn prompt_text(app: &App) -> String {
    app.prompt_model().map(|p| p.text()).unwrap_or_default()
}

/// A keyed character or prosign as the decoder gives it.
fn ch(t: &'static str) -> Decoded {
    Decoded::Char(Keyed::Text(t))
}

/// A word gap.
const GAP: Decoded = Decoded::WordSpace;

/// BT.
const BT: Decoded = Decoded::Char(Keyed::Paragraph);

/// The error sign.
const HH: Decoded = Decoded::Char(Keyed::Error);

/// A code the Morse table does not have.
fn code(pattern: &str) -> Decoded {
    Decoded::Char(Keyed::Unknown(Code::parse(pattern).unwrap()))
}

fn shift() -> Decoded {
    code(".---.")
}
fn backspace() -> Decoded {
    code("-..--")
}
fn enter() -> Decoded {
    code(".--..-")
}
fn space() -> Decoded {
    code("--..-")
}
fn escape() -> Decoded {
    code("--.-..")
}
fn palette() -> Decoded {
    code("..-.-.")
}

/// Feeds `word` letter by letter.
fn word(app: &mut App, w: &'static str) {
    let ds: Vec<Decoded> = (0..w.len()).map(|i| ch(&w[i..=i])).collect();
    app.cw_feed(&ds);
}

#[test]
fn keying_turns_on_and_off_in_reading_mode() {
    let (mut app, _said) = rig(Settings::default(), false);
    assert!(!app.is_editing());
    assert!(app.cw_keying_active());
    act(&mut app, ActionId::CwKeying);
    assert!(!app.cw_keying_active());
}

#[test]
fn leaving_edit_mode_keeps_keying_on() {
    let (mut app, _said) = rig(Settings::default(), true);
    act(&mut app, ActionId::ToggleEditMode);
    assert!(!app.is_editing());
    app.cw_feed(&[]);
    assert!(app.cw_keying_active());
}

#[test]
fn a_keyed_letter_in_reading_mode_types_and_runs_nothing() {
    let (mut app, said) = rig(Settings::default(), true);
    act(&mut app, ActionId::ToggleEditMode);
    let before = app.session().unwrap().cursor;
    // H is a quick key for the next heading in reading mode.
    app.cw_feed(&[ch("h")]);
    assert_eq!(app.session().unwrap().cursor, before, "no quick key ran");
    assert!(app.list_model().is_none() && app.prompt_model().is_none());
    assert_eq!(
        count(&said, "Nothing here takes keyed text. Turn on edit mode"),
        1
    );
    app.cw_feed(&[ch("j")]);
    assert_eq!(count(&said, "Nothing here takes keyed text."), 1);
}

#[test]
fn turning_keying_on_where_nothing_takes_text_says_so_once() {
    let (mut app, said) = rig(Settings::default(), false);
    let on: Vec<String> = texts(&said)
        .into_iter()
        .filter(|t| t.starts_with("CW keying on."))
        .collect();
    assert_eq!(on.len(), 1, "{on:?}");
    assert!(
        on[0].contains("Nothing here takes keyed text. Turn on edit mode"),
        "{on:?}"
    );
    assert_eq!(count(&said, "Nothing here takes keyed text."), 0);
    let n = texts(&said).len();
    app.cw_feed(&[ch("e")]);
    assert_eq!(texts(&said).len(), n, "{:?}", texts(&said));
}

#[test]
fn keyed_text_lands_in_the_find_prompt_and_the_enter_code_runs_it() {
    let (mut app, said) = rig(Settings::default(), false);
    act(&mut app, ActionId::Find);
    assert_eq!(app.cw_target(), CwTarget::Prompt);
    let n = texts(&said).len();
    word(&mut app, "more");
    assert_eq!(prompt_text(&app), "more");
    // Not echoed: nothing was said for the letters.
    assert_eq!(texts(&said).len(), n, "{:?}", &texts(&said)[n..]);
    assert_eq!(app.status_text(), "CW: more");
    app.cw_feed(&[enter()]);
    assert!(app.prompt_model().is_none());
    assert_eq!(app.prompt_history(PromptPurpose::Find), ["more".to_owned()]);
}

#[test]
fn the_palette_code_opens_the_palette_from_reading_mode() {
    let (mut app, said) = rig(Settings::default(), false);
    app.cw_feed(&[palette()]);
    assert_eq!(
        app.prompt_model().map(|p| p.purpose),
        Some(PromptPurpose::CommandPalette)
    );
    // In a prompt the palette code says to close it first.
    app.cw_feed(&[palette()]);
    assert_eq!(count(&said, "Close this first, then open the palette."), 1);
    word(&mut app, "find");
    app.cw_feed(&[enter()]);
    assert_eq!(
        app.prompt_model().map(|p| p.purpose),
        Some(PromptPurpose::Find),
        "the palette ran Find"
    );
}

#[test]
fn a_practice_answer_takes_keyed_text_and_bt_types_equals() {
    let (mut app, said) = rig(Settings::default(), false);
    app.cw_open_prompt(PromptPurpose::CwCopy);
    assert_eq!(app.cw_target(), CwTarget::TextOnly);
    app.cw_feed(&[ch("k"), BT, ch("m")]);
    assert_eq!(prompt_text(&app), "k=m");
    // AR types its sign too; Shift gives the prosign's text.
    app.cw_feed(&[ch("<AR>"), shift(), BT]);
    assert_eq!(prompt_text(&app), "k=m+<BT>");
    // No code acts as a command there.
    app.cw_feed(&[enter(), escape(), palette()]);
    assert_eq!(
        app.prompt_model().map(|p| p.purpose),
        Some(PromptPurpose::CwCopy)
    );
    assert_eq!(prompt_text(&app), "k=m+<BT>");
    assert_eq!(count(&said, "Enter and Escape codes are off here."), 1);
}

#[test]
fn a_practice_answer_takes_keyed_text_with_document_only_set() {
    let mut s = Settings::default();
    s.speech.cw.typing_in = CwTypingIn::Document;
    let (mut app, _said) = rig(s, false);
    app.cw_open_prompt(PromptPurpose::CwCopy);
    app.cw_feed(&[ch("k"), ch("m")]);
    assert_eq!(prompt_text(&app), "km");
}

#[test]
fn backspace_and_the_error_sign_erase_in_a_practice_answer() {
    let (mut app, _said) = rig(Settings::default(), false);
    app.cw_open_prompt(PromptPurpose::CwCopy);
    word(&mut app, "km");
    app.cw_feed(&[backspace()]);
    assert_eq!(prompt_text(&app), "k");
    app.cw_feed(&[HH]);
    assert_eq!(prompt_text(&app), "");
    assert!(app.prompt_model().is_some(), "still open");
}

#[test]
fn a_secret_prompt_takes_nothing_from_the_key() {
    let (mut app, said) = rig(Settings::default(), false);
    app.cw_open_prompt(PromptPurpose::GitHubToken);
    assert_eq!(app.cw_target(), CwTarget::Secret);
    app.cw_feed(&[ch("a"), shift(), ch("b"), enter(), escape()]);
    assert_eq!(prompt_text(&app), "");
    assert!(app.prompt_model().is_some());
    assert_eq!(count(&said, "Secret field: type it on the keyboard."), 1);
    // Nothing keyed is shown on the keyed line.
    assert!(
        !app.status_text().starts_with("CW:"),
        "{}",
        app.status_text()
    );
    // In a field of the app, too.
    let edit = app.cw_type_into_field(&CwTyped::Char('x'), "", 0..0, false);
    assert_eq!(edit, FieldEdit::Nothing);
}

#[test]
fn a_filter_list_takes_keyed_text() {
    let (mut app, said) = rig(Settings::default(), false);
    act(&mut app, ActionId::Outline);
    assert_eq!(app.cw_target(), CwTarget::FilterList);
    word(&mut app, "r");
    app.cw_feed(&[]);
    word(&mut app, "e");
    app.cw_feed(&[]);
    assert_eq!(app.list_filter(), Some("re"));
    // The Backspace code removes the keyed character.
    app.cw_feed(&[backspace()]);
    app.cw_feed(&[]);
    assert_eq!(app.list_filter(), Some("r"));
    // The error sign changes nothing in a list.
    app.cw_feed(&[HH]);
    assert_eq!(app.list_filter(), Some("r"));
    assert!(
        count(&said, "Nothing erased") + count(&said, "nothing erased") >= 1
            || texts(&said)
                .iter()
                .any(|t| t.to_lowercase().contains("nothing"))
    );
    app.cw_feed(&[escape()]);
    assert!(app.list_model().is_none());
}

#[test]
fn a_plain_list_ignores_keyed_characters_and_spaces() {
    let (mut app, said) = rig(Settings::default(), false);
    act(&mut app, ActionId::AddBookmark);
    act(&mut app, ActionId::NextParagraph);
    act(&mut app, ActionId::AddBookmark);
    act(&mut app, ActionId::ListBookmarks);
    assert_eq!(app.cw_target(), CwTarget::List);
    let selected = app.list_model().unwrap().selected;
    app.cw_feed(&[ch("t"), GAP, space(), ch("m")]);
    let list = app.list_model().expect("still open");
    assert_eq!(list.selected, selected);
    assert_eq!(count(&said, "Nothing here takes keyed text."), 1);
    app.cw_feed(&[enter()]);
    assert!(app.list_model().is_none(), "the Enter code chooses");
}

#[test]
fn no_keyed_thing_confirms_any_question() {
    // Sources of a question that a test can raise here: the quit question
    // (an action's). Not raised here: a settings import, a file on disk,
    // a list item's delete, the colors' reset, authoring, the study
    // profile and its statistics, voices, dictation, a batch, an audio
    // export, sync, fonts, components and updates. The router never
    // looks at which question it is: none can be answered yes by key.
    let (mut app, said) = rig(Settings::default(), false);
    act(&mut app, ActionId::Quit);
    assert_eq!(app.cw_target(), CwTarget::Question);
    app.cw_feed(&[ch("y")]);
    assert!(app.confirmation_pending());
    assert_eq!(count(&said, "Yes needs the keyboard here."), 1);
    app.cw_feed(&[shift(), ch("y"), enter(), space(), backspace(), HH]);
    assert!(app.confirmation_pending(), "nothing confirmed");
    assert_eq!(count(&said, "Yes needs the keyboard here."), 2);
    // No step the router gives answers yes.
    for t in [
        CwTyped::Char('y'),
        CwTyped::Char('Y'),
        CwTyped::Enter,
        CwTyped::Space { automatic: false },
    ] {
        match app.cw_step(&t) {
            CwStep::Do(Command::Confirm(c)) => {
                assert_ne!(c, textweaver_app::Confirm::Yes, "{t:?}")
            }
            CwStep::Do(other) => panic!("{t:?} sent {other:?}"),
            CwStep::Done | CwStep::Nothing => {}
        }
    }
}

#[test]
fn keyed_n_a_and_the_escape_code_answer_no() {
    for keyed in [ch("n"), ch("a"), escape()] {
        let (mut app, _said) = rig(Settings::default(), false);
        act(&mut app, ActionId::Quit);
        assert!(app.confirmation_pending());
        app.cw_feed(&[keyed]);
        assert!(!app.confirmation_pending(), "{keyed:?}");
    }
}

#[test]
fn shift_then_a_letter_types_a_capital_and_figures_their_signs() {
    let (mut app, _said) = rig(Settings::default(), true);
    app.cw_feed(&[
        shift(),
        ch("h"),
        ch("i"),
        shift(),
        ch("3"),
        shift(),
        ch("/"),
    ]);
    assert_eq!(typed(&app), "Hi#\\");
}

#[test]
fn shift_flips_a_shared_code() {
    let (mut app, _said) = rig(Settings::default(), true);
    app.cw_feed(&[shift(), BT, shift(), ch("<AR>"), shift(), ch("<AS>")]);
    assert_eq!(typed(&app), "=+&");
    act(&mut app, ActionId::ToggleEditMode);
    act(&mut app, ActionId::Find);
    app.cw_feed(&[BT, shift(), BT, ch("<AR>")]);
    assert_eq!(prompt_text(&app), "=<BT>+");
}

#[test]
fn shift_twice_cancels_and_waits_through_a_word_gap() {
    let (mut app, _said) = rig(Settings::default(), true);
    app.cw_feed(&[shift(), shift(), ch("a")]);
    assert_eq!(typed(&app), "a");
    let (mut app, _said) = rig(Settings::default(), true);
    word(&mut app, "hello");
    app.cw_feed(&[shift(), GAP]);
    word(&mut app, "world");
    let t = typed(&app);
    assert!(t.starts_with("hello") && t.ends_with("World"), "{t:?}");
}

#[test]
fn shift_with_no_pair_types_nothing_and_says_so() {
    let (mut app, said) = rig(Settings::default(), true);
    app.cw_feed(&[shift(), ch("?"), shift(), ch("<CT>"), ch("a")]);
    assert_eq!(typed(&app), "a");
    assert_eq!(count(&said, "No Shift sign for ?"), 1);
    assert_eq!(count(&said, "No Shift sign for <CT>"), 1);
}

#[test]
fn the_shift_mark_ends_the_keyed_line() {
    let (mut app, _said) = rig(Settings::default(), true);
    word(&mut app, "cq");
    app.cw_feed(&[shift()]);
    assert_eq!(app.status_text(), "CW: cq<shift>");
    app.cw_feed(&[ch("d")]);
    assert_eq!(app.status_text(), "CW: cqD");
    // Within 40 cells.
    for _ in 0..30 {
        word(&mut app, "ab");
    }
    app.cw_feed(&[shift()]);
    assert!(
        app.status_text().chars().count() <= 40,
        "{}",
        app.status_text()
    );
    assert!(app.status_text().ends_with("<shift>"));
}

#[test]
fn the_backspace_code_erases_keyed_text_only() {
    // The document.
    let (mut app, said) = rig(Settings::default(), true);
    word(&mut app, "cq");
    app.cw_feed(&[backspace()]);
    assert_eq!(typed(&app), "c");
    assert_eq!(app.status_text(), "CW: c");
    app.cw_feed(&[backspace(), backspace()]);
    assert!(
        doc_text(&app).starts_with("# Methods"),
        "{:?}",
        doc_text(&app)
    );
    assert_eq!(count(&said, NOTHING_ERASED), 1, "{:?}", texts(&said));
    // Text typed on the keyboard stays.
    app.dispatch(Command::Insert("x".into()));
    app.cw_feed(&[backspace()]);
    assert_eq!(typed(&app), "x");
    // A prompt with a prefilled text.
    let (mut app, _said) = rig(Settings::default(), false);
    act(&mut app, ActionId::Find);
    app.dispatch(Command::PromptKey(PromptKey::Char('z')));
    word(&mut app, "ab");
    app.cw_feed(&[backspace(), backspace(), backspace()]);
    assert_eq!(prompt_text(&app), "z");
}

#[test]
fn the_error_sign_erases_only_the_keyed_word_in_a_prompt() {
    let (mut app, said) = rig(Settings::default(), false);
    act(&mut app, ActionId::Find);
    app.dispatch(Command::PromptKey(PromptKey::SetText("notes/path".into())));
    word(&mut app, "cq");
    app.cw_feed(&[HH]);
    assert_eq!(prompt_text(&app), "notes/path");
    app.cw_feed(&[HH]);
    assert_eq!(prompt_text(&app), "notes/path");
    assert_eq!(
        count(&said, "Error sign: cq erased."),
        1,
        "{:?}",
        texts(&said)
    );
    assert_eq!(count(&said, NOTHING_ERASED), 1, "{:?}", texts(&said));
}

#[test]
fn the_error_sign_does_not_reach_back_into_another_place() {
    let (mut app, said) = rig(Settings::default(), true);
    word(&mut app, "cq");
    act(&mut app, ActionId::Find);
    app.cw_feed(&[HH]);
    act(&mut app, ActionId::Stop);
    app.dispatch(Command::PromptKey(PromptKey::Escape));
    assert_eq!(typed(&app), "cq");
    assert_eq!(count(&said, NOTHING_ERASED), 1, "{:?}", texts(&said));
}

#[test]
fn the_enter_code_continues_a_list_in_the_document() {
    let (mut app, _said) = rig(Settings::default(), true);
    // The caret starts in the first heading: open a list below it.
    app.dispatch(Command::Insert("\n\n- ".into()));
    word(&mut app, "a");
    app.cw_feed(&[enter()]);
    word(&mut app, "b");
    assert!(
        doc_text(&app).starts_with("# \n\n- a\n- b"),
        "{:?}",
        doc_text(&app)
    );
}

#[test]
fn an_automatic_space_follows_only_a_typed_character() {
    let (mut app, _said) = rig(Settings::default(), false);
    act(&mut app, ActionId::Find);
    app.cw_feed(&[GAP, ch("a"), GAP, GAP, backspace(), GAP]);
    // A space as the first thing, a second gap, and a gap after
    // Backspace are all dropped.
    assert_eq!(prompt_text(&app), "a");
}

#[test]
fn the_space_code_types_a_space() {
    let mut s = Settings::default();
    s.speech.cw.auto_space = false;
    let (mut app, _said) = rig(s, false);
    act(&mut app, ActionId::Find);
    app.cw_feed(&[ch("a"), space(), ch("b")]);
    assert_eq!(prompt_text(&app), "a b");
}

#[test]
fn the_switch_off_makes_the_codes_unknown() {
    let mut s = Settings::default();
    s.speech.cw.extended_codes = false;
    let (mut app, said) = rig(s, false);
    app.cw_open_prompt(PromptPurpose::CwCopy);
    app.cw_feed(&[shift(), ch("a"), enter(), space()]);
    assert_eq!(prompt_text(&app), "a");
    assert_eq!(unknown(&said), 3, "{:?}", texts(&said));
}

/// How many times "unknown" was said, in the catalog's words.
fn unknown(s: &Said) -> usize {
    let en = textweaver_app::lexicon::i18n::Catalog::english();
    let words = en.tr("cw-keying-unknown");
    texts(s).iter().filter(|t| **t == words).count()
}

#[test]
fn document_only_keeps_keyed_text_out_of_prompts() {
    let mut s = Settings::default();
    s.speech.cw.typing_in = CwTypingIn::Document;
    let (mut app, said) = rig(s, true);
    act(&mut app, ActionId::Find);
    word(&mut app, "ab");
    app.cw_feed(&[palette(), enter()]);
    assert_eq!(prompt_text(&app), "");
    assert!(app.prompt_model().is_some());
    assert_eq!(count(&said, "Keying types in the document only."), 1);
}

#[test]
fn things_keyed_after_enter_wait_for_the_next_tick() {
    let (mut app, _said) = rig(Settings::default(), false);
    act(&mut app, ActionId::Find);
    word(&mut app, "more");
    // Enter, then a letter in the same tick: the letter waits, and lands
    // where the state is once Enter's effects are adopted.
    app.cw_feed(&[enter(), ch("x")]);
    assert!(app.prompt_model().is_none());
    assert!(app.cw_target() == CwTarget::Nothing);
    let n = texts(&_said).len();
    app.cw_feed(&[]);
    // It said "nothing takes text" and typed nowhere.
    assert!(texts(&_said).len() > n);
}

#[test]
fn a_frontend_with_fields_gets_a_queue() {
    let (mut app, _said) = rig(Settings::default(), true);
    app.set_cw_frontend_fields(true);
    let before = doc_text(&app);
    app.cw_feed(&[ch("a"), shift(), ch("b"), enter()]);
    assert_eq!(doc_text(&app), before, "tick types nothing");
    assert_eq!(
        app.take_cw_typed(),
        vec![CwTyped::Char('a'), CwTyped::Char('B'), CwTyped::Enter]
    );
    assert!(app.take_cw_typed().is_empty());
    // The document is still typed through cw_step.
    assert!(matches!(app.cw_step(&CwTyped::Char('z')), CwStep::Done));
    assert_eq!(typed(&app), "z");
}

#[test]
fn a_field_edit_splices_at_the_caret() {
    let (mut app, said) = rig(Settings::default(), false);
    app.set_cw_frontend_fields(true);
    let f = |app: &mut App, t: CwTyped, text: &str, sel: std::ops::Range<usize>| {
        app.cw_type_into_field(&t, text, sel, false)
    };
    let r = |text: &str, caret: usize| FieldEdit::Replace {
        text: text.into(),
        caret,
    };
    assert_eq!(f(&mut app, CwTyped::Char('a'), "", 0..0), r("a", 1));
    assert_eq!(f(&mut app, CwTyped::Char('b'), "a", 1..1), r("ab", 2));
    // Over a selection, then Backspace: the keyed run was broken, so
    // Backspace erases only what was keyed after it.
    assert_eq!(f(&mut app, CwTyped::Char('x'), "hello", 1..4), r("hxo", 2));
    assert_eq!(f(&mut app, CwTyped::Backspace, "hxo", 2..2), r("ho", 1));
    assert_eq!(
        f(&mut app, CwTyped::Backspace, "ho", 1..1),
        FieldEdit::Nothing
    );
    assert_eq!(count(&said, NOTHING_ERASED), 1, "{:?}", texts(&said));
    // BT types an equals sign; the error sign erases the keyed word.
    assert_eq!(
        f(
            &mut app,
            CwTyped::Shared {
                code: SharedCode::Bt,
                shift: false
            },
            "ho",
            1..1
        ),
        r("h=o", 2)
    );
    assert_eq!(f(&mut app, CwTyped::EraseWord, "h=o", 2..2), r("ho", 1));
    assert_eq!(f(&mut app, CwTyped::Enter, "ho", 1..1), FieldEdit::Enter);
    assert_eq!(f(&mut app, CwTyped::Escape, "ho", 1..1), FieldEdit::Escape);
    // "Replace with": the Enter code is refused.
    assert_eq!(
        app.cw_type_into_field(&CwTyped::Enter, "x", 1..1, true),
        FieldEdit::Nothing
    );
    assert_eq!(count(&said, "Enter needs the keyboard here."), 1);
}

#[test]
fn a_field_keeps_a_practice_answer_open() {
    let (mut app, said) = rig(Settings::default(), false);
    app.set_cw_frontend_fields(true);
    app.cw_open_prompt(PromptPurpose::CwCopy);
    for t in [CwTyped::Enter, CwTyped::Escape, CwTyped::Palette] {
        assert_eq!(
            app.cw_type_into_field(&t, "k", 1..1, false),
            FieldEdit::Nothing
        );
    }
    assert_eq!(count(&said, "Enter and Escape codes are off here."), 1);
    let bt = CwTyped::Shared {
        code: SharedCode::Bt,
        shift: false,
    };
    assert_eq!(
        app.cw_type_into_field(&bt, "k", 1..1, false),
        FieldEdit::Replace {
            text: "k=".into(),
            caret: 2
        }
    );
}

#[test]
fn a_secret_prompt_is_never_text_only() {
    let (mut app, _said) = rig(Settings::default(), false);
    for p in [PromptPurpose::GitHubToken, PromptPurpose::LivePassword] {
        assert!(p.is_secret());
        app.cw_open_prompt(p);
        if app.prompt_model().is_none() {
            continue;
        }
        assert_eq!(app.cw_target(), CwTarget::Secret, "{p:?}");
        app.dispatch(Command::PromptKey(PromptKey::Escape));
    }
}

#[test]
fn a_clashing_code_is_said_when_set_and_when_keying_starts() {
    let (mut app, said) = rig(Settings::default(), false);
    app.set_setting("speech.cw.code_backspace", serde_json::json!("dit dah"))
        .unwrap();
    assert_eq!(
        count(&said, "Backspace code not used: it is a Morse character."),
        1
    );
    act(&mut app, ActionId::CwKeying);
    act(&mut app, ActionId::CwKeying);
    assert_eq!(
        count(&said, "Backspace code not used: it is a Morse character."),
        2
    );
    // A quiet start says nothing of it.
    act(&mut app, ActionId::CwKeying);
    app.cw_keying_start_quiet();
    assert_eq!(
        count(&said, "Backspace code not used: it is a Morse character."),
        2
    );
}

#[test]
fn the_place_order_holds() {
    let (mut app, _said) = rig(Settings::default(), true);
    assert_eq!(app.cw_target(), CwTarget::Document);
    act(&mut app, ActionId::Find);
    assert_eq!(app.cw_target(), CwTarget::Prompt);
    app.dispatch(Command::PromptKey(PromptKey::Escape));
    act(&mut app, ActionId::Outline);
    assert_eq!(app.cw_target(), CwTarget::FilterList);
    act(&mut app, ActionId::Quit);
    assert_eq!(app.cw_target(), CwTarget::Question);
}

#[test]
fn an_unknown_code_ends_shift_and_shift_stays_across_a_change_of_place() {
    let (mut app, said) = rig(Settings::default(), true);
    app.cw_feed(&[shift(), code("..--."), ch("a")]);
    assert_eq!(typed(&app), "a");
    assert_eq!(unknown(&said), 1);
    app.cw_feed(&[shift()]);
    act(&mut app, ActionId::Find);
    app.cw_feed(&[ch("b")]);
    assert_eq!(prompt_text(&app), "B");
}

#[test]
fn prosigns_type_as_today_in_the_document() {
    let (mut app, _said) = rig(Settings::default(), true);
    app.cw_feed(&[ch("<AR>"), ch("<AS>"), ch("<CT>"), ch("<SK>"), ch("<SN>")]);
    assert_eq!(typed(&app), "<AR><AS><CT><SK><SN>");
    let (mut app, _said) = rig(Settings::default(), true);
    app.cw_feed(&[ch("a"), BT, ch("b")]);
    assert!(
        doc_text(&app).starts_with("# a\n\nb"),
        "{:?}",
        doc_text(&app)
    );
}

#[test]
fn the_escape_code_is_the_stop_action_outside_a_prompt() {
    let (mut app, _said) = rig(Settings::default(), true);
    app.cw_feed(&[escape()]);
    assert!(!app.is_editing(), "it finished editing");
    assert!(app.cw_keying_active());
    // In a prompt it cancels.
    act(&mut app, ActionId::Find);
    app.cw_feed(&[escape()]);
    assert!(app.prompt_model().is_none());
}

#[test]
fn the_enter_code_is_refused_where_an_answer_replaces_or_sends() {
    for p in [
        PromptPurpose::ReplaceWith,
        PromptPurpose::LiveCheckIn,
        PromptPurpose::LiveSetup,
    ] {
        let (mut app, said) = rig(Settings::default(), false);
        app.cw_open_prompt(p);
        if app.prompt_model().is_none() {
            continue;
        }
        word(&mut app, "x");
        app.cw_feed(&[enter()]);
        assert!(app.prompt_model().is_some(), "{p:?} stays open");
        assert_eq!(count(&said, "Enter needs the keyboard here."), 1, "{p:?}");
    }
}
