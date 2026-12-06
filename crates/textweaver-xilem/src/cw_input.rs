//! Morse keying from the window's keys, mouse buttons and focus changes.
//!
//! The window hands every key event, pointer event and focus change to
//! these functions before any widget sees it (the vendored Masonry's
//! `AppDriver::on_raw_input`, textweaver change 23). So keying works with
//! the focus anywhere: the document, a prompt, the find box, the palette,
//! a list or any dialog. What keys is the app's to decide
//! ([`App::cw_key`], [`App::cw_mouse`]); this module only names the key or
//! button, its phase and its modifiers, and keeps from the widgets what
//! keying took.
//!
//! - **Keys.** The chosen keys, whatever the preset, by their place on the
//!   keyboard (the W3C `code` name), not by what they type. A press, its
//!   repeats and its release go to keying; a key keying takes types
//!   nothing and reaches no widget and no keymap.
//! - **The way out.** While keying is on, the chord of the keying command
//!   or the mouse keying command runs that command from here, so it works
//!   with a dialog open, and is never a contact.
//! - **Mouse buttons.** While mouse keying is on, a press or release of the
//!   left, right or middle button anywhere in the window is a contact and
//!   does nothing else: the caret does not move and no menu opens. Other
//!   buttons, the wheel, movement, touch and pen pass.
//! - **Lost releases.** A window loses a key's or a button's release when
//!   it is let go over another window. Focus loss opens every key and
//!   mouse contact. And since the window is told of each key's travel
//!   (repeats are marked), a fresh press of a key keying still counts as
//!   held means its release was lost: the release is given first, so the
//!   press keys afresh. A button that comes down while keying counts it as
//!   held is treated the same way.
//!
//! These are free functions over [`App`] so the tests, which have no
//! window, call them the way the window does.

use std::time::Instant;

use masonry::core::keyboard::{Code, KeyState, KeyboardEvent, Modifiers};
use masonry::core::pointer::PointerButtons;
use masonry::core::{PointerButton, PointerEvent, PointerType};
use textweaver_app::App;
use textweaver_app::cw_source::{CwFrontend, KeyMods, KeyName, KeyPhase, KeyVerdict, MouseButton};
use textweaver_app::keymap::{ActionId, Platform};

use crate::keys;

/// What to do with an event before the widgets see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raw {
    /// Hand it on.
    Pass,
    /// Give it to nothing else.
    Taken,
    /// Run this command, and give the event to nothing else.
    Command(ActionId),
}

/// Tells the app what the window routes to keying: every chosen key, a
/// Control key pressed alone among them, with real releases, and the
/// three mouse buttons. The window calls it once, at start.
pub fn declare(app: &mut App) {
    app.set_cw_frontend(CwFrontend::app());
}

/// The Morse key name of the physical key `code`, if it may be one.
pub fn key_name(code: Code) -> Option<KeyName> {
    KeyName::parse(&code.to_string()).ok()
}

/// The modifiers keying reads from `m`.
fn key_mods(m: Modifiers) -> KeyMods {
    KeyMods {
        alt: m.alt(),
        control: m.ctrl(),
        meta: m.meta(),
    }
}

/// The keying command or the mouse keying command, if `event` is its
/// chord (the sources spec's R29).
fn way_out(app: &App, platform: Platform, event: &KeyboardEvent) -> Option<ActionId> {
    if event.state != KeyState::Down || app.describing_next_key() {
        return None;
    }
    let chord = keys::chord(event, platform)?;
    if keys::is_native(&chord, platform) {
        return None;
    }
    let action = app.keymap().lookup(&chord, app.mode().layer())?;
    matches!(action, ActionId::CwKeying | ActionId::CwMouseKeying).then_some(action)
}

/// A keyboard event: the way out first, then composition, then
/// [`App::cw_key`] with the key's `code` name. Clears the event's Control
/// modifier when keying says so (a Control key held as a paddle is not a
/// modifier inside textweaver).
pub fn key(app: &mut App, platform: Platform, event: &mut KeyboardEvent, at: Instant) -> Raw {
    if app.cw_keying_active()
        && let Some(action) = way_out(app, platform, event)
    {
        return Raw::Command(action);
    }
    // An input method's composition is never keying (R26).
    if event.is_composing {
        return Raw::Pass;
    }
    let name = key_name(event.code);
    let mods = key_mods(event.modifiers);
    let down = event.state == KeyState::Down;
    // AltGr arrives as Left Control and then Right Alt: Left Control is
    // never a dit then (R56). Its contact opens at once, and the
    // character that follows types as always.
    if down && event.code == Code::AltRight && !event.repeat {
        let _ = app.cw_key(
            Some(KeyName::CONTROL_LEFT),
            KeyPhase::Release,
            KeyMods::default(),
            at,
        );
    }
    let phase = if !down {
        KeyPhase::Release
    } else if event.repeat {
        KeyPhase::Repeat
    } else {
        // A fresh press. If keying still counts the key as held, its
        // release went to another window or was never sent: give the
        // release first, so this press keys afresh and nothing stays
        // closed. For a key keying does not hold this changes nothing.
        if name.is_some() {
            let _ = app.cw_key(name, KeyPhase::Release, mods, at);
        }
        KeyPhase::Press
    };
    match app.cw_key(name, phase, mods, at) {
        KeyVerdict::Pass => Raw::Pass,
        KeyVerdict::PassWithoutControl => {
            event.modifiers.remove(Modifiers::CONTROL);
            Raw::Pass
        }
        KeyVerdict::Taken => Raw::Taken,
    }
}

/// A mouse button as keying names it; `None` for any other button.
fn mouse_button(button: Option<PointerButton>) -> Option<MouseButton> {
    match button? {
        PointerButton::Primary => Some(MouseButton::Left),
        PointerButton::Secondary => Some(MouseButton::Right),
        PointerButton::Auxiliary => Some(MouseButton::Middle),
        _ => None,
    }
}

/// The three buttons down in `buttons`: left, right, middle.
fn buttons_down(buttons: PointerButtons) -> [bool; 3] {
    [
        buttons.contains(PointerButton::Primary),
        buttons.contains(PointerButton::Secondary),
        buttons.contains(PointerButton::Auxiliary),
    ]
}

fn slot(b: MouseButton) -> usize {
    match b {
        MouseButton::Left => 0,
        MouseButton::Right => 1,
        MouseButton::Middle => 2,
    }
}

/// A pointer event: a mouse button down or up goes to [`App::cw_mouse`];
/// a move, which carries the buttons now down, goes to
/// [`App::cw_mouse_seen`]. Touch, pen, other buttons, the wheel and
/// movement are never taken.
pub fn pointer(app: &mut App, event: &PointerEvent, at: Instant) -> Raw {
    match event {
        PointerEvent::Down(e) | PointerEvent::Up(e) => {
            if e.pointer.pointer_type != PointerType::Mouse {
                return Raw::Pass;
            }
            let Some(b) = mouse_button(e.button) else {
                return Raw::Pass;
            };
            let down = matches!(event, PointerEvent::Down(_));
            if down {
                // A button keying still counts as held came down again:
                // its release was lost. The buttons as now reported, with
                // this one up, open what it held first.
                let mut now = buttons_down(e.state.buttons);
                now[slot(b)] = false;
                app.cw_mouse_seen(now, at);
            }
            if app.cw_mouse(Some(b), down, at) {
                Raw::Taken
            } else {
                Raw::Pass
            }
        }
        PointerEvent::Move(u) => {
            if u.pointer.pointer_type == PointerType::Mouse {
                // A button let go where the window did not hear it opens
                // its contact here (R35).
                app.cw_mouse_seen(buttons_down(u.current.buttons), at);
            }
            Raw::Pass
        }
        _ => Raw::Pass,
    }
}

/// A focus change: when the window loses the focus, every key and mouse
/// contact opens and every taken key and button is forgotten (R30).
pub fn focus(app: &mut App, focused: bool, at: Instant) {
    if !focused {
        app.cw_focus_lost(at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use masonry::core::keyboard::{Key, NamedKey};
    use textweaver_app::cw_source::Input;
    use textweaver_app::{AppConfig, Command};

    /// An app with keying on, stepped, with the window's declaration.
    /// The test app's speech has no tones and its MIDI is a stand-in of
    /// none, so nothing is played and no device is opened.
    fn keying() -> App {
        let mut app = App::new(AppConfig::for_tests());
        app.cw_keying_stepped();
        declare(&mut app);
        let _ = app.dispatch(Command::Action(ActionId::CwKeying));
        assert!(app.cw_keying_active());
        app
    }

    fn kev(code: Code, key: Key, m: Modifiers) -> KeyboardEvent {
        KeyboardEvent {
            state: KeyState::Down,
            key,
            code,
            modifiers: m,
            ..Default::default()
        }
    }

    fn left_control() -> KeyboardEvent {
        // The platform reports the Control key's own press with Control.
        kev(
            Code::ControlLeft,
            Key::Named(NamedKey::Control),
            Modifiers::CONTROL,
        )
    }

    /// With Left Control held as the dit, S is handed on without Control:
    /// no shortcut runs (R23). These press Control as a paddle, not as a
    /// command's chord, so they live here rather than in `tests/`.
    #[test]
    fn a_control_paddle_is_not_a_modifier() {
        let mut app = keying();
        let p = Platform::current();
        let at = Instant::now();
        assert_eq!(key(&mut app, p, &mut left_control(), at), Raw::Taken);
        assert!(app.cw_contact_closed(Input::Dit));
        let mut s = kev(Code::KeyS, Key::Character("s".into()), Modifiers::CONTROL);
        assert_eq!(key(&mut app, p, &mut s, at), Raw::Pass);
        assert!(!s.modifiers.ctrl(), "Control is cleared");
    }

    /// AltGr arrives as Left Control, then Right Alt, then the character:
    /// no dit stays closed and the character keeps its modifiers (R56).
    #[test]
    fn altgr_types_and_does_not_key() {
        let mut app = keying();
        let p = Platform::current();
        let at = Instant::now();
        assert_eq!(key(&mut app, p, &mut left_control(), at), Raw::Taken);
        let both = Modifiers::CONTROL | Modifiers::ALT;
        let mut alt = kev(Code::AltRight, Key::Named(NamedKey::AltGraph), both);
        assert_eq!(key(&mut app, p, &mut alt, at), Raw::Pass);
        assert!(!app.cw_contact_closed(Input::Dit), "Left Control is no dit");
        let mut at_sign = kev(Code::KeyQ, Key::Character("@".into()), both);
        assert_eq!(key(&mut app, p, &mut at_sign, at), Raw::Pass);
        assert!(
            at_sign.modifiers.ctrl(),
            "AltGr keeps its Control: it types"
        );
        assert!(!app.cw_contact_closed(Input::Dit));
    }

    #[test]
    fn the_four_keys_of_today_have_names() {
        assert_eq!(key_name(Code::ControlLeft), Some(KeyName::CONTROL_LEFT));
        assert_eq!(key_name(Code::ControlRight), Some(KeyName::CONTROL_RIGHT));
        assert_eq!(key_name(Code::BracketLeft), Some(KeyName::BRACKET_LEFT));
        assert_eq!(key_name(Code::BracketRight), Some(KeyName::BRACKET_RIGHT));
        // Refused or unknown keys are never Morse keys.
        assert_eq!(key_name(Code::Escape), None);
        assert_eq!(key_name(Code::ShiftLeft), None);
        assert_eq!(key_name(Code::AltRight), None);
        assert_eq!(key_name(Code::Unidentified), None);
    }

    #[test]
    fn only_the_three_buttons_are_named() {
        assert_eq!(
            mouse_button(Some(PointerButton::Primary)),
            Some(MouseButton::Left)
        );
        assert_eq!(
            mouse_button(Some(PointerButton::Secondary)),
            Some(MouseButton::Right)
        );
        assert_eq!(
            mouse_button(Some(PointerButton::Auxiliary)),
            Some(MouseButton::Middle)
        );
        assert_eq!(mouse_button(Some(PointerButton::X1)), None);
        assert_eq!(mouse_button(None), None);
    }
}
