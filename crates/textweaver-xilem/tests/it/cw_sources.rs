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
use textweaver_xilem::cw_input::{self, Raw};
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
fn send_key(app: &mut App, h: &mut TestHarness<Root>, mut ev: KeyboardEvent) -> Raw {
    send_key_at(app, h, &mut ev, Instant::now())
}

fn send_key_at(
    app: &mut App,
    h: &mut TestHarness<Root>,
    ev: &mut KeyboardEvent,
    at: Instant,
) -> Raw {
    let raw = cw_input::key(app, Platform::current(), ev, at);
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
fn send_pointer(app: &mut App, h: &mut TestHarness<Root>, ev: PointerEvent, at: Instant) -> Raw {
    let raw = cw_input::pointer(app, &ev, at);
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
    let mut h = window(&app);
    let field = open_prompt(&app, &mut h);
    keying_on(&mut app);
    assert_eq!(send_key(&mut app, &mut h, bracket(true, true)), Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dit), "the dit closes");
    assert_eq!(send_key(&mut app, &mut h, bracket(true, false)), Raw::Taken);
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
    assert_eq!(send_key(&mut app, &mut h, a), Raw::Pass);
    let _ = h.redraw();
    assert_eq!(value(&h, field), "a");
}

#[test]
fn a_chosen_key_reaches_no_widget_and_no_keymap() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    let mut h = window(&app);
    let play = h.get_widget(PLAY).id();
    h.focus_on(Some(play));
    keying_on(&mut app);
    let _ = actions(&mut h);
    assert_eq!(send_key(&mut app, &mut h, bracket(false, true)), Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dah));
    // A repeat is taken too, and keys nothing more.
    let mut repeat = bracket(false, true);
    repeat.repeat = true;
    assert_eq!(send_key(&mut app, &mut h, repeat), Raw::Taken);
    assert_eq!(
        send_key(&mut app, &mut h, bracket(false, false)),
        Raw::Taken
    );
    assert!(!app.cw_contact_closed(Input::Dah));
    assert!(
        actions(&mut h).is_empty(),
        "no widget and no keymap heard it"
    );
    // A key that is not chosen reaches the keymap.
    let f5 = kev(Code::F5, Key::Named(NamedKey::F5), true, Modifiers::empty());
    assert_eq!(send_key(&mut app, &mut h, f5), Raw::Pass);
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
    assert_eq!(send_key(&mut app, &mut h, plain(true)), Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dit));
    assert_eq!(send_key(&mut app, &mut h, plain(false)), Raw::Taken);
    // The keying command's chord runs the command, from inside a dialog,
    // and closes no contact.
    let mut ev = chord_ev.clone();
    let raw = cw_input::key(&mut app, platform, &mut ev, Instant::now());
    assert_eq!(raw, Raw::Command(ActionId::CwKeying));
    assert!(
        !app.cw_contact_closed(Input::Dit),
        "the chord is no contact"
    );
    let _ = app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(!app.cw_keying_active(), "the chord turned keying off");
}

// A Control paddle that is not a modifier, and AltGr, press Control as
// a paddle or a layout's AltGr, not as a command's chord. The project's
// check that tests ask the keymap for chords scans this folder, so those
// two tests are unit tests in `src/cw_input.rs`.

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
    let mut h0 = window(&app0);
    let play = h0.get_widget(PLAY).id();
    h0.focus_on(Some(play));
    let _ = actions(&mut h0);
    assert_eq!(send_key(&mut app0, &mut h0, space(false)), Raw::Pass);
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
    assert_eq!(send_key(&mut app, &mut h, space(true)), Raw::Taken);
    let _ = app.dispatch(Command::Action(ActionId::CwKeying));
    assert!(!app.cw_keying_active());
    assert!(!app.cw_contact_closed(Input::Dit));
    assert_eq!(send_key(&mut app, &mut h, space(false)), Raw::Taken);
    assert!(!has_pressed(&actions(&mut h)), "Play was not pressed");
}

#[test]
fn window_focus_loss_opens_held_keys() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut h = window(&app);
    keying_on(&mut app);
    let at = centre(&h, h.get_widget(DOC).id());
    let now = Instant::now();
    assert_eq!(send_key(&mut app, &mut h, bracket(false, true)), Raw::Taken);
    let left = PointerButton::Primary;
    let raw = send_pointer(&mut app, &mut h, mouse(left, true, at, &[left]), now);
    assert_eq!(raw, Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dah) && app.cw_contact_closed(Input::Dit));
    cw_input::focus(&mut app, false, now);
    assert!(!app.cw_contact_closed(Input::Dah), "the key's dah opens");
    assert!(!app.cw_contact_closed(Input::Dit), "the button's dit opens");
    // Focus coming back changes nothing.
    cw_input::focus(&mut app, true, now);
    assert!(!app.cw_contact_closed(Input::Dah));
}

#[test]
fn mouse_buttons_key_and_do_not_move_the_caret() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut h = window(&app);
    let play = h.get_widget(PLAY).id();
    let doc = h.get_widget(DOC).id();
    let at = centre(&h, doc);
    let now = Instant::now();
    // Keying off: a click on the document takes the focus there.
    h.focus_on(Some(play));
    let left = PointerButton::Primary;
    assert_eq!(
        send_pointer(&mut app, &mut h, mouse(left, true, at, &[left]), now),
        Raw::Pass
    );
    assert_eq!(
        send_pointer(&mut app, &mut h, mouse(left, false, at, &[]), now),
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
            send_pointer(&mut app, &mut h, mouse(b, true, at, &[b]), now),
            Raw::Taken
        );
        assert!(app.cw_contact_closed(input), "{b:?} closes {input:?}");
        assert_eq!(
            send_pointer(&mut app, &mut h, mouse(b, false, at, &[]), now),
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
    let mut h = window(&app);
    let at = centre(&h, h.get_widget(DOC).id());
    let now = Instant::now();
    let right = PointerButton::Secondary;
    // Keying off: the right button asks for the context menu.
    let _ = actions(&mut h);
    let _ = send_pointer(&mut app, &mut h, mouse(right, true, at, &[right]), now);
    let _ = send_pointer(&mut app, &mut h, mouse(right, false, at, &[]), now);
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
        send_pointer(&mut app, &mut h, mouse(right, true, at, &[right]), now),
        Raw::Taken
    );
    assert_eq!(
        send_pointer(&mut app, &mut h, mouse(right, false, at, &[]), now),
        Raw::Taken
    );
    assert!(!menu(&actions(&mut h)), "no menu while the button keys");
}

#[test]
fn a_move_without_the_button_opens_the_contact() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut h = window(&app);
    let at = centre(&h, h.get_widget(DOC).id());
    let now = Instant::now();
    keying_on(&mut app);
    let left = PointerButton::Primary;
    let _ = send_pointer(&mut app, &mut h, mouse(left, true, at, &[left]), now);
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
    assert_eq!(send_pointer(&mut app, &mut h, mv(&[left]), now), Raw::Pass);
    assert!(app.cw_contact_closed(Input::Dit));
    // The button came up where the window did not hear it.
    assert_eq!(send_pointer(&mut app, &mut h, mv(&[]), now), Raw::Pass);
    assert!(!app.cw_contact_closed(Input::Dit), "the move opens the dit");
}

#[test]
fn other_buttons_and_the_wheel_pass() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut h = window(&app);
    let at = centre(&h, h.get_widget(DOC).id());
    let now = Instant::now();
    keying_on(&mut app);
    let x1 = PointerButton::X1;
    assert_eq!(
        cw_input::pointer(&mut app, &mouse(x1, true, at, &[x1]), now),
        Raw::Pass
    );
    assert_eq!(
        cw_input::pointer(&mut app, &mouse(x1, false, at, &[]), now),
        Raw::Pass
    );
    let wheel = PointerEvent::Scroll(PointerScrollEvent {
        pointer: PRIMARY_MOUSE,
        delta: ScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -40.0)),
        state: state_at(at, &[]),
    });
    assert_eq!(cw_input::pointer(&mut app, &wheel, now), Raw::Pass);
    // Touch and pen are not Morse keys.
    let left = PointerButton::Primary;
    for kind in [PointerType::Touch, PointerType::Pen] {
        let info = PointerInfo {
            pointer_type: kind,
            ..PRIMARY_MOUSE
        };
        let down = button(info, left, true, at, &[left]);
        assert_eq!(
            cw_input::pointer(&mut app, &down, now),
            Raw::Pass,
            "{kind:?}"
        );
    }
    assert!(!app.cw_contact_closed(Input::Dit));
    assert!(!app.cw_contact_closed(Input::Dah));
    assert!(!app.cw_contact_closed(Input::Straight));
    let _ = send_pointer(&mut app, &mut h, wheel, now);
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
    let mut h = window(&app);
    let field = open_prompt(&app, &mut h);
    keying_on(&mut app);
    let mut ev = bracket(true, true);
    ev.is_composing = true;
    let raw = cw_input::key(&mut app, Platform::current(), &mut ev, Instant::now());
    assert_eq!(raw, Raw::Pass, "a composing key reaches the field");
    assert!(!app.cw_contact_closed(Input::Dit));
    let _ = field;
}

#[test]
fn the_window_declares_what_it_routes() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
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
    assert_eq!(send_key(&mut app, &mut h, z), Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dit));
}

/// A key whose release never arrived (let go over another window, or
/// never sent) keys again on its next press, after the hold was cut.
#[test]
fn a_key_whose_release_was_lost_keys_on_its_next_press() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(dir.path(), |s| s.speech.cw.mouse_keying = true);
    let mut h = window(&app);
    keying_on(&mut app);
    let t0 = Instant::now();
    let mut press = bracket(true, true);
    assert_eq!(send_key_at(&mut app, &mut h, &mut press, t0), Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dit));
    // No release. The hold is cut after 10 seconds.
    let _ = app.tick(t0 + Duration::from_secs(11));
    assert!(!app.cw_contact_closed(Input::Dit), "the hold was cut");
    // The next press keys afresh, and its release opens the dit.
    let mut again = bracket(true, true);
    let t1 = t0 + Duration::from_secs(12);
    assert_eq!(send_key_at(&mut app, &mut h, &mut again, t1), Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dit), "the fresh press keys");
    let mut up = bracket(true, false);
    let t2 = t1 + Duration::from_millis(80);
    assert_eq!(send_key_at(&mut app, &mut h, &mut up, t2), Raw::Taken);
    assert!(!app.cw_contact_closed(Input::Dit));

    // The same for a mouse button whose release was lost.
    let at = centre(&h, h.get_widget(DOC).id());
    let left = PointerButton::Primary;
    let t3 = t2 + Duration::from_secs(1);
    let _ = send_pointer(&mut app, &mut h, mouse(left, true, at, &[left]), t3);
    assert!(app.cw_contact_closed(Input::Dit));
    let _ = app.tick(t3 + Duration::from_secs(11));
    assert!(
        !app.cw_contact_closed(Input::Dit),
        "the button's hold was cut"
    );
    let t4 = t3 + Duration::from_secs(12);
    let raw = send_pointer(&mut app, &mut h, mouse(left, true, at, &[left]), t4);
    assert_eq!(raw, Raw::Taken);
    assert!(app.cw_contact_closed(Input::Dit), "the fresh click keys");
    let _ = send_pointer(&mut app, &mut h, mouse(left, false, at, &[]), t4);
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
