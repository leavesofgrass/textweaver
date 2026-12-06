//! Keyed Morse text in the window (`textweaver_xilem::cw_typing`): each
//! test keys with made mouse events at made times through `cw_input`, as
//! the window does, lets the app's tick end the letters on a made clock,
//! then takes the app's queue and hands each thing on with
//! `cw_typing::route`, as the window's tick does, against the real dialogs
//! in the test harness. A command `route` gives is sent the way the
//! window's handler sends it. Keying runs stepped, with no thread; the
//! speech is silent, the sidetone and MIDI are off, so nothing is played
//! and no device is listed or opened.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use masonry::core::keyboard::{Key, KeyState, KeyboardEvent};
use masonry::core::{
    NewWidget, PointerButton, PointerButtonEvent, PointerEvent, PointerState, TextEvent, Widget,
    WidgetId,
};
use masonry::dpi::PhysicalPosition;
use masonry_testing::{PRIMARY_MOUSE, TestHarness, TestHarnessParams};
use textweaver_app::a11y::{LogAnnouncer, Shared};
use textweaver_app::keymap::ActionId;
use textweaver_app::store::CwKeyer;
use textweaver_app::{App, Command, Confirm, CwTarget, PromptPurpose};
use textweaver_xilem::cw_input::{self, CwInput, Raw};
use textweaver_xilem::cw_typing::{self, Open, Step};
use textweaver_xilem::find_panel::{self, FindTexts};
use textweaver_xilem::gui;
use textweaver_xilem::setup::{self, Options};
use textweaver_xilem::theme::{self, Palette};
use textweaver_xilem::widgets::Root;

type Said = Shared<LogAnnouncer>;

const NOTES: &str = "# Notes\n\nFirst line.\n";

/// One unit at 20 words per minute, in milliseconds.
const U: u64 = 60;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The app, the window, keying's view of the input, what was said, and
/// the keying clock.
struct Rig {
    app: App,
    h: TestHarness<Root>,
    cw: CwInput,
    said: Said,
    at: Instant,
    _home: tempfile::TempDir,
}

/// An app over a note, a straight key on the middle mouse button, keying
/// stepped and on, the window's two declarations made; `edit` for edit
/// mode.
fn rig(edit: bool) -> Rig {
    let home = tempfile::tempdir().unwrap();
    let opts = Options {
        no_speech: true,
        home: Some(home.path().to_path_buf()),
        ..Options::default()
    };
    let said = Shared::new(LogAnnouncer::default());
    let (mut app, _) = setup::build_app(&opts, Box::new(said.clone()));
    let file = home.path().join("notes.md");
    std::fs::write(&file, NOTES).unwrap();
    app.open(&file).unwrap();
    let _ = app.update_settings(|s| {
        s.speech.cw.sidetone = false;
        s.speech.cw.midi_input = "off".into();
        s.speech.cw.keyer = CwKeyer::Straight;
        s.speech.cw.mouse_keying = true;
    });
    app.cw_keying_stepped();
    cw_input::declare(&mut app);
    cw_typing::declare(&mut app);
    if edit {
        let _ = app.dispatch(Command::Action(ActionId::ToggleEditMode));
        assert!(app.is_editing());
    }
    let _ = app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(app.cw_keying_active(), "keying is on");
    let p = Palette::galaxy();
    let tree = gui::build_tree(
        &p,
        Default::default(),
        Some(&app),
        Rc::new(Cell::new(0)),
        Default::default(),
    );
    let mut params = TestHarnessParams::default();
    params.window_size = (1100, 780).into();
    let mut h = TestHarness::create_with(theme::default_properties(&p), tree.root, params);
    gui::refresh_for_tests(&app, &mut h);
    let _ = h.redraw();
    Rig {
        app,
        h,
        cw: CwInput::new(),
        said,
        at: Instant::now(),
        _home: home,
    }
}

fn middle(down: bool) -> PointerEvent {
    let mut state = PointerState {
        position: PhysicalPosition::new(40.0, 40.0),
        count: 1,
        ..PointerState::default()
    };
    if down {
        state.buttons.insert(PointerButton::Auxiliary);
    }
    let e = PointerButtonEvent {
        pointer: PRIMARY_MOUSE,
        button: Some(PointerButton::Auxiliary),
        state,
    };
    if down {
        PointerEvent::Down(e)
    } else {
        PointerEvent::Up(e)
    }
}

impl Rig {
    /// Keys `codes` (dots and dashes, one character each) as one word on
    /// the middle button, and lets the app's tick end it on the keying
    /// clock: the letters and the word gap then wait in the app's queue.
    fn key(&mut self, codes: &[&str]) {
        let mut at = self.at;
        for (n, code) in codes.iter().enumerate() {
            if n > 0 {
                at += ms(3 * U);
            }
            for (i, e) in code.chars().enumerate() {
                if i > 0 {
                    at += ms(U);
                }
                let raw = self.cw.pointer(&mut self.app, &middle(true), at);
                assert_eq!(raw, Raw::Taken, "the button keys");
                at += ms(if e == '-' { 3 * U } else { U });
                let raw = self.cw.pointer(&mut self.app, &middle(false), at);
                assert_eq!(raw, Raw::Taken);
            }
        }
        at += ms(3000);
        let _ = self.app.tick(at);
        self.at = at + ms(100);
    }

    /// What the window's tick does with the app's queue: each keyed thing
    /// handed on, in order, with `open` open. Returns each step.
    fn route(&mut self, open: Open) -> Vec<Step> {
        let typed = self.app.take_cw_typed();
        typed
            .iter()
            .map(|t| cw_typing::route(&mut self.app, &mut self.h, open, t))
            .collect()
    }

    /// Keys `codes`, then hands the queue on with `open` open.
    fn key_into(&mut self, codes: &[&str], open: Open) -> Vec<Step> {
        self.key(codes);
        self.route(open)
    }

    /// The field `id`'s text and caret (a byte offset).
    fn field(&mut self, id: WidgetId) -> (String, usize) {
        let (text, sel) = cw_typing::field_state(&mut self.h, id).expect("a text field");
        assert!(sel.is_empty(), "no selection in the field");
        (text, sel.start)
    }

    fn said(&self) -> Vec<String> {
        self.said
            .lock()
            .log
            .iter()
            .map(|(t, _)| {
                t.chars()
                    .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
                    .collect()
            })
            .collect()
    }

    fn doc_text(&self) -> String {
        self.app
            .edit_session()
            .unwrap()
            .editor()
            .unwrap()
            .text()
            .to_string()
    }

    /// A dialog opened as the window opens one: focus on `focus`.
    fn open(&mut self, modal: NewWidget<dyn Widget>, focus: WidgetId) {
        let mut back = None;
        gui::open_dialog_in(&mut self.h, modal, focus, &mut back);
        let _ = self.h.redraw();
        assert_eq!(self.h.focused_widget_id(), Some(focus));
    }

    /// The app's prompt for `purpose`, and its dialog with the focus in
    /// its field, as the window shows it; returns the field.
    fn prompt(&mut self, purpose: PromptPurpose) -> WidgetId {
        let _ = self.app.cw_open_prompt(purpose);
        assert_eq!(self.app.prompt_model().map(|p| p.purpose), Some(purpose));
        let c = self.app.catalog();
        let (modal, field) = if purpose == PromptPurpose::CommandPalette {
            gui::palette_dialog(&Palette::galaxy(), &c, "Commands", vec!["Open".into()])
        } else {
            gui::prompt_dialog(&Palette::galaxy(), &c, "Find", "", "", false, false)
        };
        self.open(modal, field);
        field
    }
}

/// C, Q.
const CQ: [&str; 2] = ["-.-.", "--.-"];
/// D, E.
const DE: [&str; 2] = ["-..", "."];
/// The extended codes, as the settings give them by default.
const BACKSPACE: &str = "-..--";
const ENTER: &str = ".--..-";
const ESCAPE: &str = "--.-..";
const SHIFT: &str = ".---.";
/// Y, N.
const Y: &str = "-.--";
const N: &str = "-.";

/// The steps that do something: the word's automatic space after an
/// Enter or Escape code is `Done`.
fn acts(steps: Vec<Step>) -> Vec<Step> {
    steps
        .into_iter()
        .filter(|s| !matches!(s, Step::Done))
        .collect()
}

fn changed(steps: &[Step]) -> usize {
    steps
        .iter()
        .filter(|s| matches!(s, Step::Changed { .. }))
        .count()
}

/// Nothing keyed was said as not typed.
fn none_spoken(r: &Rig) {
    let said = r.said();
    assert!(
        !said.iter().any(|t| t.contains("not typed")),
        "keyed text was spoken: {said:?}"
    );
}

#[test]
fn the_window_takes_the_queue_and_the_document_is_typed() {
    let mut r = rig(true);
    let before = r.doc_text();
    r.key(&CQ);
    // Declared: the tick types nothing by itself; the things wait.
    assert_eq!(r.doc_text(), before, "the tick typed nothing");
    let steps = r.route(Open::Nothing);
    assert_eq!(steps.len(), 3, "c, q and the word gap: {steps:?}");
    assert!(steps.iter().all(|s| matches!(s, Step::Done)), "{steps:?}");
    assert!(r.doc_text().contains("cq "), "{:?}", r.doc_text());
    assert!(r.app.take_cw_typed().is_empty());
    none_spoken(&r);
}

#[test]
fn a_prompts_field_follows_the_keyed_run_space_backspace_and_shift() {
    let mut r = rig(false);
    let field = r.prompt(PromptPurpose::Find);
    let steps = r.key_into(&CQ, Open::Field);
    assert_eq!(changed(&steps), 3, "{steps:?}");
    // The keyed run and the automatic space, the caret after them.
    assert_eq!(r.field(field), ("cq ".to_owned(), 3));
    // The Backspace code erases the keyed space, then the q.
    r.key_into(&[BACKSPACE], Open::Field);
    assert_eq!(r.field(field), ("cq".to_owned(), 2));
    r.key_into(&[BACKSPACE], Open::Field);
    assert_eq!(r.field(field), ("c".to_owned(), 1));
    // Shift, then a: a capital, at the caret.
    r.key_into(&[SHIFT, ".-"], Open::Field);
    assert_eq!(r.field(field), ("cA ".to_owned(), 3));
    // The document behind the prompt was not touched.
    assert!(!r.app.is_editing());
    none_spoken(&r);
    // Typed on the keyboard: the keyed run ends, and Backspace erases
    // nothing typed.
    r.h.process_text_event(TextEvent::Keyboard(KeyboardEvent {
        state: KeyState::Down,
        key: Key::Character("x".into()),
        ..Default::default()
    }));
    let _ = r.h.redraw();
    let (typed, _) = r.field(field);
    assert_eq!(typed, "cA x");
    let steps = r.key_into(&[BACKSPACE], Open::Field);
    assert!(steps.iter().all(|s| matches!(s, Step::Done)), "{steps:?}");
    assert_eq!(r.field(field).0, "cA x", "typed text stays");
    assert!(
        r.said()
            .iter()
            .any(|t| t == "Backspace: nothing keyed to erase."),
        "{:?}",
        r.said()
    );
}

#[test]
fn enter_and_escape_codes_act_as_the_fields_keys() {
    let mut r = rig(false);
    let field = r.prompt(PromptPurpose::Find);
    r.key_into(&DE, Open::Field);
    let steps = acts(r.key_into(&[ENTER], Open::Field));
    match steps.as_slice() {
        [Step::Entered { field: f, text }] => {
            assert_eq!(*f, field);
            assert_eq!(text, "de ");
        }
        other => panic!("{other:?}"),
    }
    let steps = acts(r.key_into(&[ESCAPE], Open::Field));
    assert!(
        matches!(steps.as_slice(), [Step::Cancelled { field: f }] if *f == field),
        "{steps:?}"
    );
}

#[test]
fn the_palettes_filter_takes_keyed_text() {
    let mut r = rig(false);
    let field = r.prompt(PromptPurpose::CommandPalette);
    let steps = r.key_into(&CQ, Open::Field);
    assert_eq!(changed(&steps), 3, "{steps:?}");
    match steps.last() {
        Some(Step::Changed { field: f, text }) => {
            assert_eq!(*f, field);
            assert_eq!(text, "cq ", "what the filter's handler is given");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(r.field(field), ("cq ".to_owned(), 3));
    none_spoken(&r);
}

#[test]
fn the_find_panel_takes_keyed_text_never_the_document_behind_it() {
    let mut r = rig(true);
    let before = r.doc_text();
    assert_eq!(r.app.cw_target(), CwTarget::Document);
    let d = find_panel::find_dialog(&Palette::galaxy(), &r.app, &FindTexts::default(), false);
    let (find, with) = (d.find, d.with);
    let button = d.buttons[0].0;
    r.open(d.modal, find);
    let open = Open::Find { find, with };
    r.key_into(&CQ, open);
    assert_eq!(r.field(find), ("cq ".to_owned(), 3));
    // "Replace with" is a place of its own.
    r.h.focus_on(Some(with));
    r.key_into(&DE, open);
    assert_eq!(r.field(with), ("de ".to_owned(), 3));
    assert_eq!(r.field(find).0, "cq ");
    // The Enter code is refused in "Replace with", and said.
    let steps = r.key_into(&[ENTER], open);
    assert!(steps.iter().all(|s| matches!(s, Step::Done)), "{steps:?}");
    assert!(
        r.said()
            .iter()
            .any(|t| t == "Enter needs the keyboard here."),
        "{:?}",
        r.said()
    );
    // In "Find what" it is Enter.
    r.h.focus_on(Some(find));
    let steps = acts(r.key_into(&[ENTER], open));
    assert!(
        matches!(steps.as_slice(), [Step::Entered { field: f, .. }] if *f == find),
        "{steps:?}"
    );
    // With the focus on a button, nothing takes it: it is said, and the
    // document behind the panel is untouched.
    r.h.focus_on(Some(button));
    let steps = r.key_into(&["-..-"], open);
    assert!(steps.iter().all(|s| matches!(s, Step::Done)), "{steps:?}");
    assert_eq!(r.doc_text(), before, "nothing in the document");
    assert!(
        r.said().iter().any(|t| t == "x not typed."),
        "{:?}",
        r.said()
    );
}

#[test]
fn a_keyed_y_never_answers_a_question() {
    let mut r = rig(false);
    let _ = r.app.dispatch(Command::Action(ActionId::Quit));
    assert!(r.app.confirmation_pending(), "Quit asks");
    let q = gui::question_dialog(
        &Palette::galaxy(),
        &r.app.catalog(),
        "Quit textweaver?",
        None,
    );
    r.open(q.modal, q.focus);
    // The window's handler for a question's answer sends it as a command;
    // the test sends each the same way.
    let answer = |r: &mut Rig, codes: &[&str]| -> Vec<Confirm> {
        let steps = r.key_into(codes, Open::Other);
        let mut answers = Vec::new();
        for s in steps {
            match s {
                Step::Command(Command::Confirm(a)) => {
                    answers.push(a);
                    let _ = r.app.dispatch(Command::Confirm(a));
                }
                Step::Done => {}
                other => panic!("{other:?}"),
            }
        }
        answers
    };
    let yes_said = |r: &Rig| {
        r.said()
            .iter()
            .filter(|t| t.starts_with("Yes needs the keyboard here."))
            .count()
    };
    // y, and Shift then y: never yes; each says yes needs the keyboard.
    let a = answer(&mut r, &[Y]);
    assert_eq!(a, [Confirm::Repeat]);
    assert!(r.app.confirmation_pending(), "still asked");
    assert_eq!(yes_said(&r), 1, "{:?}", r.said());
    let a = answer(&mut r, &[SHIFT, Y]);
    assert!(
        !a.is_empty() && a.iter().all(|c| *c == Confirm::Repeat),
        "{a:?}"
    );
    assert!(r.app.confirmation_pending(), "still asked");
    assert_eq!(yes_said(&r), 2, "{:?}", r.said());
    // The Enter code asks again; n answers no.
    let a = answer(&mut r, &[ENTER]);
    assert!(a.iter().all(|c| *c == Confirm::Repeat), "{a:?}");
    assert!(r.app.confirmation_pending());
    let a = answer(&mut r, &[N]);
    assert_eq!(a, [Confirm::No]);
    assert!(!r.app.confirmation_pending(), "no closes the question");
}

#[test]
fn a_keyed_y_never_answers_a_question_from_a_field() {
    let mut r = rig(false);
    let _ = r.app.dispatch(Command::Action(ActionId::Quit));
    assert!(r.app.confirmation_pending(), "Quit asks");
    // A field of the window's has the focus: the question still comes
    // first, and the field is not typed into.
    let c = r.app.catalog();
    let (modal, field) = gui::prompt_dialog(&Palette::galaxy(), &c, "Find", "", "", false, false);
    r.open(modal, field);
    let steps = r.key_into(&[Y], Open::Field);
    assert!(steps.iter().all(|s| matches!(s, Step::Done)), "{steps:?}");
    assert!(r.app.confirmation_pending(), "still asked");
    assert_eq!(r.field(field), (String::new(), 0), "the field is untouched");
    let steps = r.key_into(&[N], Open::Field);
    assert!(steps.iter().all(|s| matches!(s, Step::Done)), "{steps:?}");
    assert!(!r.app.confirmation_pending(), "n answered no");
}
