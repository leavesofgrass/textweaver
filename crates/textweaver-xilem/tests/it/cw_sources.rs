//! Morse keying from the window's keys, mouse buttons and focus changes
//! (`textweaver_xilem::cw_input`). Each test sends events the way the
//! window does: first to `cw_input`, then to the widgets only when keying
//! did not take them. Keying runs stepped, with no thread; the speech is
//! silent, the sidetone is off and MIDI is off, so nothing is played and
//! no device of this machine is listed or opened.

use std::cell::Cell;
use std::rc::Rc;
use std::str::FromStr;
use std::time::{Duration, Instant};

use masonry::core::keyboard::{Code, Key, KeyState, KeyboardEvent, Modifiers, NamedKey};
use masonry::core::pointer::PointerButtons;
use masonry::core::{
    ErasedAction, PointerButton, PointerButtonEvent, PointerEvent, PointerInfo, PointerScrollEvent,
    PointerState, PointerType, PointerUpdate, ScrollDelta, TextEvent, WidgetId,
};
use masonry::dpi::PhysicalPosition;
use masonry::kurbo::Point;
use masonry_testing::{PRIMARY_MOUSE, TestHarness, TestHarnessParams};
use textweaver_app::a11y::LogAnnouncer;
use textweaver_app::cw_source::{Input, KeyName};
use textweaver_app::keymap::{ActionId, Platform};
use textweaver_app::store::{CwKeys, Settings};
use textweaver_app::{App, Command};
use textweaver_xilem::cw_input::{self, CwInput, Raw};
use textweaver_xilem::document::DocAction;
use textweaver_xilem::gui::{self, DOC, PLAY};
use textweaver_xilem::keys;
use textweaver_xilem::setup::{self, Options};
use textweaver_xilem::theme::{self, Palette};
use textweaver_xilem::widgets::{KeyAction, Pressed, Root};

const NOTES: &str = "# Notes\n\nFirst line of Ada Example's notes.\n";

/// An app over a note, keying stepped, with no sidetone and no MIDI, and
/// the window's declaration made. `change` sets the Morse settings.
fn app_with(home: &std::path::Path, change: impl FnOnce(&mut Settings)) -> App {
    let opts = Options {
        no_speech: true,
        home: Some(home.to_path_buf()),
        ..Options::default()
    };
    let (mut app, _) = setup::build_app(&opts, Box::new(LogAnnouncer::default()));
    let file = home.join("notes.md");
    std::fs::write(&file, NOTES).expect("write the notes");
    app.open(&file).expect("the notes open");
    let _ = app.update_settings(|s| {
        textweaver_app::testing::morse_features_on(s);
        s.speech.cw.sidetone = false;
        s.speech.cw.midi_input = "off".into();
        change(s);
    });
    app.cw_keying_stepped();
    cw_input::declare(&mut app);
    app
}

fn app(home: &std::path::Path) -> App {
    app_with(home, |_| {})
}

/// The window, kept in step with `app`.
fn window(app: &App) -> TestHarness<Root> {
    let p = Palette::galaxy();
    let tree = gui::build_tree(
        &p,
        Default::default(),
        Some(app),
        Rc::new(Cell::new(0)),
        Default::default(),
    );
    let mut params = TestHarnessParams::default();
    params.window_size = (1100, 780).into();
    let mut h = TestHarness::create_with(theme::default_properties(&p), tree.root, params);
    gui::refresh_for_tests(app, &mut h);
    let _ = h.redraw();
    h
}

fn keying_on(app: &mut App) {
    let _ = app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(app.cw_keying_active(), "keying is on");
}

fn kev(code: Code, key: Key, down: bool, modifiers: Modifiers) -> KeyboardEvent {
    KeyboardEvent {
        state: if down { KeyState::Down } else { KeyState::Up },
        key,
        code,
        modifiers,
        ..Default::default()
    }
}

fn bracket(left: bool, down: bool) -> KeyboardEvent {
    let (code, c) = if left {
        (Code::BracketLeft, "[")
    } else {
        (Code::BracketRight, "]")
    };
    kev(code, Key::Character(c.into()), down, Modifiers::empty())
}

/// One key event, as the window sends it; returns what keying said.
fn send_key(
    cw: &mut CwInput,
    app: &mut App,
    h: &mut TestHarness<Root>,
    mut ev: KeyboardEvent,
) -> Raw {
    send_key_at(cw, app, h, &mut ev, Instant::now())
}

fn send_key_at(
    cw: &mut CwInput,
    app: &mut App,
    h: &mut TestHarness<Root>,
    ev: &mut KeyboardEvent,
    at: Instant,
) -> Raw {
    let raw = cw.key(app, Platform::current(), ev, at);
    match raw {
        Raw::Pass => {
            h.process_text_event(TextEvent::Keyboard(ev.clone()));
        }
        Raw::Command(a) => {
            let _ = app.dispatch(Command::Action(a));
        }
        Raw::Taken => {}
    }
    raw
}

/// One pointer event, as the window sends it.
fn send_pointer(
    cw: &mut CwInput,
    app: &mut App,
    h: &mut TestHarness<Root>,
    ev: PointerEvent,
    at: Instant,
) -> Raw {
    let raw = cw.pointer(app, &ev, at);
    if raw == Raw::Pass {
        h.process_pointer_event(ev);
    }
    raw
}

/// The centre of the widget `id`, in window pixels.
fn centre(h: &TestHarness<Root>, id: WidgetId) -> Point {
    let w = h.get_widget_with_id(id);
    w.ctx().window_transform() * w.ctx().border_box().center()
}

fn buttons(down: &[PointerButton]) -> PointerButtons {
    let mut b = PointerButtons::default();
    for d in down {
        b.insert(*d);
    }
    b
}

fn state_at(at: Point, down: &[PointerButton]) -> PointerState {
    PointerState {
        position: PhysicalPosition::new(at.x, at.y),
        count: 1,
        buttons: buttons(down),
        ..PointerState::default()
    }
}

/// A button event; `held` are the buttons down after it.
fn button(
    pointer: PointerInfo,
    b: PointerButton,
    down: bool,
    at: Point,
    held: &[PointerButton],
) -> PointerEvent {
    let e = PointerButtonEvent {
        pointer,
        button: Some(b),
        state: state_at(at, held),
    };
    if down {
        PointerEvent::Down(e)
    } else {
        PointerEvent::Up(e)
    }
}

fn mouse(b: PointerButton, down: bool, at: Point, held: &[PointerButton]) -> PointerEvent {
    button(PRIMARY_MOUSE, b, down, at, held)
}

fn actions(h: &mut TestHarness<Root>) -> Vec<ErasedAction> {
    let mut all = Vec::new();
    while let Some((a, _)) = h.pop_action_erased() {
        all.push(a);
    }
    all
}

fn has_key_action(all: &[ErasedAction]) -> bool {
    all.iter().any(|a| a.downcast_ref::<KeyAction>().is_some())
}

fn has_pressed(all: &[ErasedAction]) -> bool {
    all.iter().any(|a| a.downcast_ref::<Pressed>().is_some())
}

/// The text of the widget `id`'s node.
fn value(h: &TestHarness<Root>, id: WidgetId) -> String {
    h.access_node(id)
        .and_then(|n| n.value())
        .unwrap_or_default()
}

/// A prompt, open, with the focus in its field; returns the field.
fn open_prompt(app: &App, h: &mut TestHarness<Root>) -> WidgetId {
    let p = Palette::galaxy();
    let c = app.catalog();
    let (modal, field) = gui::prompt_dialog(
        &p,
        &c,
        "Go to line",
        "A line number, or a percentage such as 50%.",
        "",
        false,
        false,
    );
    let mut back = None;
    gui::open_dialog_in(h, modal, field, &mut back);
    let _ = h.redraw();
    assert_eq!(
        h.focused_widget_id(),
        Some(field),
        "the prompt has the focus"
    );
    field
}

#[test]
fn a_chosen_key_keys_with_the_focus_in_a_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut cw = CwInput::new();
    let mut h = window(&app);
    let field = open_prompt(&app, &mut h);
    keying_on(&mut app);
    assert_eq!(
        send_key(&mut cw, &mut app, &mut h, bracket(true, true)),
        Raw::Taken
    );
    assert!(app.cw_contact_closed(Input::Dit), "the dit closes");
    assert_eq!(
        send_key(&mut cw, &mut app, &mut h, bracket(true, false)),
        Raw::Taken
    );
    assert!(!app.cw_contact_closed(Input::Dit), "the dit opens");
    let _ = h.redraw();
    assert_eq!(value(&h, field), "", "no bracket in the prompt's field");
    // A key that is not chosen types in the field as always.
    let a = kev(
        Code::KeyA,
        Key::Character("a".into()),
        true,
        Modifiers::empty(),
    );
    assert_eq!(send_key(&mut cw, &mut app, &mut h, a), Raw::Pass);
    let _ = h.redraw();
    assert_eq!(value(&h, field), "a");
}

#[test]
fn a_chosen_key_reaches_no_widget_and_no_keymap() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut cw = CwInput::new();
    let mut h = window(&app);
    let play = h.get_widget(PLAY).id();
    h.focus_on(Some(play));
    keying_on(&mut app);
    let _ = actions(&mut h);
    assert_eq!(
        send_key(&mut cw, &mut app, &mut h, bracket(false, true)),
        Raw::Taken
    );
    assert!(app.cw_contact_closed(Input::Dah));
    // A repeat is taken too, and keys nothing more.
    let mut repeat = bracket(false, true);
    repeat.repeat = true;
    assert_eq!(send_key(&mut cw, &mut app, &mut h, repeat), Raw::Taken);
    assert_eq!(
        send_key(&mut cw, &mut app, &mut h, bracket(false, false)),
        Raw::Taken
    );
    assert!(!app.cw_contact_closed(Input::Dah));
    assert!(
        actions(&mut h).is_empty(),
        "no widget and no keymap heard it"
    );
    // A key that is not chosen reaches the keymap.
    let f5 = kev(Code::F5, Key::Named(NamedKey::F5), true, Modifiers::empty());
    assert_eq!(send_key(&mut cw, &mut app, &mut h, f5), Raw::Pass);
    assert!(has_key_action(&actions(&mut h)), "F5 reaches the keymap");
}

#[test]
fn the_keying_chord_is_never_a_contact_and_works_in_a_dialog() {
    let dir = tempfile::tempdir().unwrap();
    let platform = Platform::current();
    // The keying command's chord, as the keymap binds it here.
    let probe = app(dir.path());
    let chord = probe
        .keymap()
        .chords_for(ActionId::CwKeying)
        .into_iter()
        .next()
        .expect("the keying command has a key");
    drop(probe);
    let mut chord_ev = keys::press(&chord, platform);
    // The chord's own key is the dit, so the chord's key is a chosen key.
    let Key::Named(named) = &chord_ev.key else {
        panic!("the keying chord's key is named: {chord_ev:?}");
    };
    let name = named.to_string();
    chord_ev.code = Code::from_str(&name).expect("a code name");
    let mut app = app_with(dir.path(), |s| {
        s.speech.cw.keys_preset = CwKeys::Custom;
        s.speech.cw.keys_dit = name.clone();
    });
    let mut cw = CwInput::new();
    let mut h = window(&app);
    let _ = open_prompt(&app, &mut h);
    keying_on(&mut app);
    let plain = |down| {
        kev(
            chord_ev.code,
            chord_ev.key.clone(),
            down,
            Modifiers::empty(),
        )
    };
    // The key alone keys.
    assert_eq!(send_key(&mut cw, &mut app, &mut h, plain(true)), Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dit));
    assert_eq!(
        send_key(&mut cw, &mut app, &mut h, plain(false)),
        Raw::Taken
    );
    // The keying command's chord runs the command, from inside a dialog,
    // and closes no contact.
    let mut ev = chord_ev.clone();
    let raw = cw.key(&mut app, platform, &mut ev, Instant::now());
    assert_eq!(raw, Raw::Command(ActionId::CwKeying));
    assert!(
        !app.cw_contact_closed(Input::Dit),
        "the chord is no contact"
    );
    let _ = app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(!app.cw_keying_active(), "the chord turned keying off");
}

/// Left Control's own press or release, as the platform reports it: a
/// paddle or a key adapter's contact, not a command's chord. Its press
/// carries Control.
fn left_control(down: bool) -> KeyboardEvent {
    let m = if down {
        Modifiers::CONTROL
    } else {
        Modifiers::empty()
    };
    kev(Code::ControlLeft, Key::Named(NamedKey::Control), down, m)
}

/// Left Control goes down as the dit and keys. On Windows the press
/// waits for AltGr's Right Alt; the window gives it after the wait.
fn paddle_down(cw: &mut CwInput, app: &mut App, h: &mut TestHarness<Root>) {
    assert_eq!(send_key(cw, app, h, left_control(true)), Raw::Taken);
    cw.give_held(app);
    assert!(app.cw_contact_closed(Input::Dit), "the paddle keys");
}

/// The keymap's chord for `action` with Control in it, pressed here, its
/// key's place named; `None` where the platform binds it without Control
/// (macOS).
fn control_chord(app: &App, action: ActionId) -> Option<KeyboardEvent> {
    let platform = Platform::current();
    let mut ev = app
        .keymap()
        .chords_for(action)
        .into_iter()
        .map(|c| keys::press(&c, platform))
        .find(|e| e.modifiers.ctrl())?;
    if let Key::Character(c) = &ev.key {
        ev.code = Code::from_str(&format!("Key{}", c.to_uppercase())).unwrap_or(ev.code);
    }
    Some(ev)
}

/// A chord pressed with a Control paddle down keeps its Control, does
/// what it does with keying off, types nothing and opens the paddle.
fn a_chord_with_a_paddle_runs(action: ActionId) {
    let dir = tempfile::tempdir().unwrap();
    let platform = Platform::current();
    let mut app = app(dir.path());
    let mut cw = CwInput::new();
    let Some(chord) = control_chord(&app, action) else {
        return;
    };
    // The keymap hears it.
    let mut h = window(&app);
    let play = h.get_widget(PLAY).id();
    h.focus_on(Some(play));
    keying_on(&mut app);
    paddle_down(&mut cw, &mut app, &mut h);
    let _ = actions(&mut h);
    assert_eq!(
        send_key(&mut cw, &mut app, &mut h, chord.clone()),
        Raw::Pass
    );
    assert!(
        !app.cw_contact_closed(Input::Dit),
        "the paddle opens at once"
    );
    let heard: Vec<KeyboardEvent> = actions(&mut h)
        .iter()
        .filter_map(|a| a.downcast_ref::<KeyAction>().map(|k| k.0.clone()))
        .collect();
    let k = heard.last().expect("the chord reaches the keymap");
    assert!(k.modifiers.ctrl(), "Control is kept");
    let c = keys::chord(k, platform).expect("a chord");
    let layer = app.mode().layer();
    if action != ActionId::Paste {
        assert_eq!(app.keymap().lookup(&c, layer), Some(action), "{c}");
    }
    // Control's own release is keying's, and nothing stays closed.
    assert_eq!(
        send_key(&mut cw, &mut app, &mut h, left_control(false)),
        Raw::Taken
    );
    assert!(!app.cw_contact_closed(Input::Dit));

    // In the document in edit mode it types no letter, and the edit
    // keymap runs the command.
    let _ = app.dispatch(Command::Action(ActionId::ToggleEditMode));
    assert!(app.is_editing(), "edit mode is on");
    let mut h = window(&app);
    let doc = h.get_widget(DOC).id();
    h.focus_on(Some(doc));
    paddle_down(&mut cw, &mut app, &mut h);
    let _ = actions(&mut h);
    let mut ev = chord.clone();
    let raw = cw.key(&mut app, platform, &mut ev, Instant::now());
    assert_eq!(raw, Raw::Pass);
    assert!(ev.modifiers.ctrl(), "Control is kept");
    assert!(!app.cw_contact_closed(Input::Dit));
    // As the window does: the plain paste chord reads the clipboard,
    // any other key goes to the widgets.
    let paste = matches!(&ev.key, Key::Character(v) if v.eq_ignore_ascii_case("v"))
        && !ev.modifiers.shift()
        && !ev.modifiers.alt();
    if paste {
        h.process_text_event(TextEvent::ClipboardPaste("Ada".into()));
    } else {
        h.process_text_event(TextEvent::Keyboard(ev.clone()));
    }
    let all = actions(&mut h);
    let typed: Vec<String> = all
        .iter()
        .filter_map(|a| match a.downcast_ref::<DocAction>() {
            Some(DocAction::Typed(t)) => Some(t.clone()),
            Some(DocAction::Paste(t)) => Some(format!("paste {t}")),
            _ => None,
        })
        .collect();
    let want: Vec<String> = if paste {
        vec!["paste Ada".into()]
    } else {
        vec![]
    };
    assert_eq!(typed, want, "no letter is typed");
    if !paste {
        let c = keys::chord(&ev, platform).expect("a chord");
        let layer = app.mode().layer();
        assert_eq!(app.keymap().lookup(&c, layer), Some(action), "{c}");
        assert!(has_key_action(&all), "the chord reaches the keymap");
    }
}

#[test]
fn ctrl_s_saves_with_a_control_paddle_down() {
    a_chord_with_a_paddle_runs(ActionId::Save);
}

#[test]
fn ctrl_q_quits_with_a_control_paddle_down() {
    a_chord_with_a_paddle_runs(ActionId::Quit);
}

#[test]
fn ctrl_v_pastes_with_a_control_paddle_down() {
    a_chord_with_a_paddle_runs(ActionId::Paste);
}

/// The keying command's chord turns keying off with a Control paddle
/// down, which adds Control to it.
#[test]
fn the_keying_chord_works_with_a_control_paddle_down() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut cw = CwInput::new();
    let mut h = window(&app);
    let _ = open_prompt(&app, &mut h);
    let chord = app
        .keymap()
        .chords_for(ActionId::CwKeying)
        .into_iter()
        .next()
        .expect("the keying command has a key");
    let mut ev = keys::press(&chord, Platform::current());
    ev.modifiers.insert(Modifiers::CONTROL);
    keying_on(&mut app);
    paddle_down(&mut cw, &mut app, &mut h);
    let raw = send_key(&mut cw, &mut app, &mut h, ev);
    assert_eq!(raw, Raw::Command(ActionId::CwKeying));
    assert!(!app.cw_keying_active(), "the chord turned keying off");
    assert!(!app.cw_contact_closed(Input::Dit));
}

/// AltGr arrives on Windows as Left Control, then Right Alt, then the
/// character: no element is keyed, the character keeps its modifiers,
/// and Left Control's release is handed on (R56).
#[test]
fn altgr_types_and_keys_no_element() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut cw = CwInput::new();
    keying_on(&mut app);
    let win = Platform::Windows;
    let t0 = Instant::now();
    let mut ctrl = left_control(true);
    assert_eq!(cw.key(&mut app, win, &mut ctrl, t0), Raw::Taken);
    assert!(cw.holding(), "Left Control waits for Right Alt");
    assert!(!app.cw_contact_closed(Input::Dit), "nothing keys yet");
    let both = Modifiers::CONTROL | Modifiers::ALT;
    let mut alt = kev(Code::AltRight, Key::Named(NamedKey::AltGraph), true, both);
    assert_eq!(cw.key(&mut app, win, &mut alt, t0), Raw::Pass);
    assert!(!cw.holding());
    let mut at_sign = kev(Code::KeyQ, Key::Character("@".into()), true, both);
    assert_eq!(cw.key(&mut app, win, &mut at_sign, t0), Raw::Pass);
    assert_eq!(at_sign.modifiers, both, "AltGr's character keeps both");
    let mut up = left_control(false);
    let t1 = t0 + Duration::from_millis(30);
    assert_eq!(cw.key(&mut app, win, &mut up, t1), Raw::Pass, "handed on");
    // No element was keyed, then or later.
    let _ = app.tick(t1 + Duration::from_millis(500));
    let state = app.cw_key_state().expect("keying is on");
    assert!(!state.tone_on, "no tone");
    assert_eq!(state.last_tone_end_ms, None, "no element was keyed");
    assert!(!app.cw_contact_closed(Input::Dit));

    // The same press with no Right Alt keys a dit when the wait is over.
    let t2 = t1 + Duration::from_secs(1);
    let mut ctrl = left_control(true);
    assert_eq!(cw.key(&mut app, win, &mut ctrl, t2), Raw::Taken);
    cw.give_held(&mut app);
    assert!(app.cw_contact_closed(Input::Dit), "a paddle keys");
    // Right Alt after the wait: Left Control stops keying, and its
    // release is handed on.
    let mut alt = kev(Code::AltRight, Key::Named(NamedKey::AltGraph), true, both);
    assert_eq!(cw.key(&mut app, win, &mut alt, t2), Raw::Pass);
    assert!(!app.cw_contact_closed(Input::Dit));
    let mut up = left_control(false);
    assert_eq!(cw.key(&mut app, win, &mut up, t2), Raw::Pass);
}

#[test]
fn a_release_after_keying_off_presses_no_button() {
    let dir = tempfile::tempdir().unwrap();
    let space = |down| {
        kev(
            Code::Space,
            Key::Character(" ".into()),
            down,
            Modifiers::empty(),
        )
    };
    // First: an orphan Space key-up does press the focused button.
    let mut app0 = app(dir.path());
    let mut cw = CwInput::new();
    let mut h0 = window(&app0);
    let play = h0.get_widget(PLAY).id();
    h0.focus_on(Some(play));
    let _ = actions(&mut h0);
    assert_eq!(
        send_key(&mut cw, &mut app0, &mut h0, space(false)),
        Raw::Pass
    );
    assert!(has_pressed(&actions(&mut h0)), "a key-up presses Play");
    drop(app0);

    // With Space as the dit, taken, then keying off: its release is taken.
    let mut app = app_with(dir.path(), |s| {
        s.speech.cw.keys_preset = CwKeys::Custom;
        s.speech.cw.keys_dit = "Space".into();
    });
    let mut h = window(&app);
    let play = h.get_widget(PLAY).id();
    h.focus_on(Some(play));
    keying_on(&mut app);
    let _ = actions(&mut h);
    assert_eq!(send_key(&mut cw, &mut app, &mut h, space(true)), Raw::Taken);
    let _ = app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(!app.cw_keying_active());
    assert!(!app.cw_contact_closed(Input::Dit));
    assert_eq!(
        send_key(&mut cw, &mut app, &mut h, space(false)),
        Raw::Taken
    );
    assert!(!has_pressed(&actions(&mut h)), "Play was not pressed");
}

#[test]
fn window_focus_loss_opens_held_keys() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut cw = CwInput::new();
    let mut h = window(&app);
    keying_on(&mut app);
    let at = centre(&h, h.get_widget(DOC).id());
    let now = Instant::now();
    assert_eq!(
        send_key(&mut cw, &mut app, &mut h, bracket(false, true)),
        Raw::Taken
    );
    let left = PointerButton::Primary;
    let raw = send_pointer(
        &mut cw,
        &mut app,
        &mut h,
        mouse(left, true, at, &[left]),
        now,
    );
    assert_eq!(raw, Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dah) && app.cw_contact_closed(Input::Dit));
    cw.focus(&mut app, false, now);
    assert!(!app.cw_contact_closed(Input::Dah), "the key's dah opens");
    assert!(!app.cw_contact_closed(Input::Dit), "the button's dit opens");
    // Focus coming back changes nothing.
    cw.focus(&mut app, true, now);
    assert!(!app.cw_contact_closed(Input::Dah));
}

#[test]
fn mouse_buttons_key_and_do_not_move_the_caret() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut cw = CwInput::new();
    let mut h = window(&app);
    let play = h.get_widget(PLAY).id();
    let doc = h.get_widget(DOC).id();
    let at = centre(&h, doc);
    let now = Instant::now();
    // Keying off: a click on the document takes the focus there.
    h.focus_on(Some(play));
    let left = PointerButton::Primary;
    assert_eq!(
        send_pointer(
            &mut cw,
            &mut app,
            &mut h,
            mouse(left, true, at, &[left]),
            now
        ),
        Raw::Pass
    );
    assert_eq!(
        send_pointer(&mut cw, &mut app, &mut h, mouse(left, false, at, &[]), now),
        Raw::Pass
    );
    assert_eq!(
        h.focused_widget_id(),
        Some(doc),
        "a plain click reaches the document"
    );
    let _ = actions(&mut h);

    // Keying on: every button keys and reaches no widget.
    h.focus_on(Some(play));
    keying_on(&mut app);
    for (b, input) in [
        (PointerButton::Primary, Input::Dit),
        (PointerButton::Secondary, Input::Dah),
        (PointerButton::Auxiliary, Input::Straight),
    ] {
        assert_eq!(
            send_pointer(&mut cw, &mut app, &mut h, mouse(b, true, at, &[b]), now),
            Raw::Taken
        );
        assert!(app.cw_contact_closed(input), "{b:?} closes {input:?}");
        assert_eq!(
            send_pointer(&mut cw, &mut app, &mut h, mouse(b, false, at, &[]), now),
            Raw::Taken
        );
        assert!(!app.cw_contact_closed(input), "{b:?} opens {input:?}");
    }
    assert_eq!(
        h.focused_widget_id(),
        Some(play),
        "the caret and focus stay"
    );
    assert!(
        !actions(&mut h).iter().any(|a| matches!(
            a.downcast_ref::<DocAction>(),
            Some(DocAction::CaretMoved { .. })
        )),
        "the caret did not move"
    );
}

#[test]
fn the_right_button_opens_no_menu_while_it_keys() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut cw = CwInput::new();
    let mut h = window(&app);
    let at = centre(&h, h.get_widget(DOC).id());
    let now = Instant::now();
    let right = PointerButton::Secondary;
    // Keying off: the right button asks for the context menu.
    let _ = actions(&mut h);
    let _ = send_pointer(
        &mut cw,
        &mut app,
        &mut h,
        mouse(right, true, at, &[right]),
        now,
    );
    let _ = send_pointer(&mut cw, &mut app, &mut h, mouse(right, false, at, &[]), now);
    let menu = |all: &[ErasedAction]| {
        all.iter().any(|a| {
            matches!(
                a.downcast_ref::<DocAction>(),
                Some(DocAction::ContextMenu { .. })
            )
        })
    };
    assert!(menu(&actions(&mut h)), "a plain right-click opens the menu");
    keying_on(&mut app);
    assert_eq!(
        send_pointer(
            &mut cw,
            &mut app,
            &mut h,
            mouse(right, true, at, &[right]),
            now
        ),
        Raw::Taken
    );
    assert_eq!(
        send_pointer(&mut cw, &mut app, &mut h, mouse(right, false, at, &[]), now),
        Raw::Taken
    );
    assert!(!menu(&actions(&mut h)), "no menu while the button keys");
}

#[test]
fn a_move_without_the_button_opens_the_contact() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut cw = CwInput::new();
    let mut h = window(&app);
    let at = centre(&h, h.get_widget(DOC).id());
    let now = Instant::now();
    keying_on(&mut app);
    let left = PointerButton::Primary;
    let _ = send_pointer(
        &mut cw,
        &mut app,
        &mut h,
        mouse(left, true, at, &[left]),
        now,
    );
    assert!(app.cw_contact_closed(Input::Dit));
    // A move with the button still down changes nothing.
    let mv = |held: &[PointerButton]| {
        PointerEvent::Move(PointerUpdate {
            pointer: PRIMARY_MOUSE,
            current: state_at(at, held),
            coalesced: vec![],
            predicted: vec![],
        })
    };
    assert_eq!(
        send_pointer(&mut cw, &mut app, &mut h, mv(&[left]), now),
        Raw::Pass
    );
    assert!(app.cw_contact_closed(Input::Dit));
    // The button came up where the window did not hear it.
    assert_eq!(
        send_pointer(&mut cw, &mut app, &mut h, mv(&[]), now),
        Raw::Pass
    );
    assert!(!app.cw_contact_closed(Input::Dit), "the move opens the dit");
}

#[test]
fn other_buttons_and_the_wheel_pass() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut cw = CwInput::new();
    let mut h = window(&app);
    let at = centre(&h, h.get_widget(DOC).id());
    let now = Instant::now();
    keying_on(&mut app);
    let x1 = PointerButton::X1;
    assert_eq!(
        cw.pointer(&mut app, &mouse(x1, true, at, &[x1]), now),
        Raw::Pass
    );
    assert_eq!(
        cw.pointer(&mut app, &mouse(x1, false, at, &[]), now),
        Raw::Pass
    );
    let wheel = PointerEvent::Scroll(PointerScrollEvent {
        pointer: PRIMARY_MOUSE,
        delta: ScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -40.0)),
        state: state_at(at, &[]),
    });
    assert_eq!(cw.pointer(&mut app, &wheel, now), Raw::Pass);
    // Touch and pen are not Morse keys.
    let left = PointerButton::Primary;
    for kind in [PointerType::Touch, PointerType::Pen] {
        let info = PointerInfo {
            pointer_type: kind,
            ..PRIMARY_MOUSE
        };
        let down = button(info, left, true, at, &[left]);
        assert_eq!(cw.pointer(&mut app, &down, now), Raw::Pass, "{kind:?}");
    }
    assert!(!app.cw_contact_closed(Input::Dit));
    assert!(!app.cw_contact_closed(Input::Dah));
    assert!(!app.cw_contact_closed(Input::Straight));
    let _ = send_pointer(&mut cw, &mut app, &mut h, wheel, now);
}

#[test]
fn every_key_name_is_a_code_name() {
    for name in KeyName::all() {
        let code = Code::from_str(name.as_str())
            .unwrap_or_else(|_| panic!("{} is not a code name", name.as_str()));
        assert_eq!(code.to_string(), name.as_str());
        assert_eq!(cw_input::key_name(code), Some(*name));
    }
}

#[test]
fn composition_is_never_taken() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut cw = CwInput::new();
    let mut h = window(&app);
    let composing = || {
        let mut ev = bracket(true, true);
        ev.is_composing = true;
        ev
    };
    // Keying off: what the field makes of a composing key.
    let field = open_prompt(&app, &mut h);
    assert_eq!(send_key(&mut cw, &mut app, &mut h, composing()), Raw::Pass);
    let _ = h.redraw();
    let off = value(&h, field);
    // Keying on: the same, and no contact.
    let mut h = window(&app);
    let field = open_prompt(&app, &mut h);
    keying_on(&mut app);
    let raw = send_key(&mut cw, &mut app, &mut h, composing());
    assert_eq!(raw, Raw::Pass, "a composing key reaches the field");
    assert!(!app.cw_contact_closed(Input::Dit));
    let _ = h.redraw();
    assert_eq!(
        value(&h, field),
        off,
        "the field hears it as with keying off"
    );
}

#[test]
fn the_window_declares_what_it_routes() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut cw = CwInput::new();
    keying_on(&mut app);
    let now = app.cw_keying_now();
    assert!(now.contains("Control, brackets"), "{now:?}");
    assert!(now.contains("mouse"), "{now:?}");
    assert!(app.cw_keys_live() && app.cw_mouse_live());
    // Own keys beyond the four key too: the window routes every key.
    let _ = app.update_settings(|s| {
        s.speech.cw.keys_preset = CwKeys::Custom;
        s.speech.cw.keys_dit = "KeyZ".into();
    });
    let _ = app.set_setting("speech.cw.keys_dah", serde_json::json!("KeyX"));
    assert!(app.cw_key_chosen(KeyName::parse("KeyZ").unwrap()));
    let mut h = window(&app);
    let z = kev(
        Code::KeyZ,
        Key::Character("z".into()),
        true,
        Modifiers::empty(),
    );
    assert_eq!(send_key(&mut cw, &mut app, &mut h, z), Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dit));
}

/// A key whose release never arrived (let go over another window, or
/// never sent) keys again on its next press, after the hold was cut.
#[test]
fn a_key_whose_release_was_lost_keys_on_its_next_press() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut cw = CwInput::new();
    let mut h = window(&app);
    keying_on(&mut app);
    let t0 = Instant::now();
    let mut press = bracket(true, true);
    assert_eq!(
        send_key_at(&mut cw, &mut app, &mut h, &mut press, t0),
        Raw::Taken
    );
    assert!(app.cw_contact_closed(Input::Dit));
    // No release. The hold is cut after 10 seconds.
    let _ = app.tick(t0 + Duration::from_secs(11));
    assert!(!app.cw_contact_closed(Input::Dit), "the hold was cut");
    // The next press keys afresh, and its release opens the dit.
    let mut again = bracket(true, true);
    let t1 = t0 + Duration::from_secs(12);
    assert_eq!(
        send_key_at(&mut cw, &mut app, &mut h, &mut again, t1),
        Raw::Taken
    );
    assert!(app.cw_contact_closed(Input::Dit), "the fresh press keys");
    let mut up = bracket(true, false);
    let t2 = t1 + Duration::from_millis(80);
    assert_eq!(
        send_key_at(&mut cw, &mut app, &mut h, &mut up, t2),
        Raw::Taken
    );
    assert!(!app.cw_contact_closed(Input::Dit));

    // The same for a mouse button whose release was lost.
    let at = centre(&h, h.get_widget(DOC).id());
    let left = PointerButton::Primary;
    let t3 = t2 + Duration::from_secs(1);
    let _ = send_pointer(
        &mut cw,
        &mut app,
        &mut h,
        mouse(left, true, at, &[left]),
        t3,
    );
    assert!(app.cw_contact_closed(Input::Dit));
    let _ = app.tick(t3 + Duration::from_secs(11));
    assert!(
        !app.cw_contact_closed(Input::Dit),
        "the button's hold was cut"
    );
    let t4 = t3 + Duration::from_secs(12);
    let raw = send_pointer(
        &mut cw,
        &mut app,
        &mut h,
        mouse(left, true, at, &[left]),
        t4,
    );
    assert_eq!(raw, Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dit), "the fresh click keys");
    let _ = send_pointer(&mut cw, &mut app, &mut h, mouse(left, false, at, &[]), t4);
    assert!(!app.cw_contact_closed(Input::Dit));
}

/// The tests never reach this machine's MIDI devices.
#[test]
fn no_device_is_listed_or_opened() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    keying_on(&mut app);
    let _ = app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(!textweaver_app::cw_midi::system_reached());
}
