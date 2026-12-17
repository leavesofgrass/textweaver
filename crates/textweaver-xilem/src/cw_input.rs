//! Morse keying from the window's keys, mouse buttons and focus changes.
//!
//! The window hands every key event, pointer event and focus change to
//! [`CwInput`] before any widget sees it (the vendored Masonry's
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
//! - **Chords.** A Control key held as a paddle is still Control: a key
//!   that is not a Morse key, pressed while it is down, is a chord. The
//!   key is handed on with Control, so Ctrl+S saves and Ctrl+V pastes as
//!   with keying off, and the paddle's contact opens at once.
//! - **AltGr.** Windows sends AltGr as Left Control and then Right Alt.
//!   On Windows a press of Left Control, while it is a Morse key, waits
//!   [`ALT_GRAPH_WAIT`] or until the next event before it keys; when
//!   Right Alt comes first, it never keys (the sources spec's R56).
//! - **The way out.** While keying is on, the chord of the keying command
//!   or the mouse keying command runs that command from here, so it works
//!   with a dialog open and with a Control paddle held, and is never a
//!   contact.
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
//! The tests, which have no window, call [`CwInput`] the way the window
//! does.

use std::time::{Duration, Instant};

use masonry::core::keyboard::{Code, KeyState, KeyboardEvent, Modifiers};
use masonry::core::pointer::PointerButtons;
use masonry::core::{PointerButton, PointerEvent, PointerType};
use textweaver_app::App;
use textweaver_app::cw_source::{CwFrontend, KeyMods, KeyName, KeyPhase, KeyVerdict, MouseButton};
use textweaver_app::keymap::{ActionId, Platform};

use crate::keys;

/// How long a press of Left Control, as a Morse key on Windows, waits
/// for the Right Alt of AltGr before it keys. Windows sends the two
/// together, so this is far shorter than any element.
pub const ALT_GRAPH_WAIT: Duration = Duration::from_millis(5);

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

/// What the window keeps between events for keying.
#[derive(Debug, Default)]
pub struct CwInput {
    /// A press of Left Control not yet given to keying, with its time and
    /// modifiers: it may be AltGr's.
    held: Option<(Instant, KeyMods)>,
    /// The Control keys keying took and still counts as down.
    controls: Vec<KeyName>,
}

impl CwInput {
    /// Nothing held.
    pub fn new() -> Self {
        Self::default()
    }

    /// True while a Left Control press waits for AltGr's Right Alt. The
    /// window then calls [`give_held`](Self::give_held) after
    /// [`ALT_GRAPH_WAIT`].
    pub fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// Gives a held Left Control press to keying, at its own time: no
    /// Right Alt came, so it is a paddle.
    pub fn give_held(&mut self, app: &mut App) {
        let Some((at, mods)) = self.held.take() else {
            return;
        };
        let left = KeyName::CONTROL_LEFT;
        if app.cw_key(Some(left), KeyPhase::Press, mods, at) == KeyVerdict::Taken
            && !self.controls.contains(&left)
        {
            self.controls.push(left);
        }
    }

    /// Opens the contacts of the Control keys held as paddles: a chord
    /// was pressed with them.
    fn release_controls(&mut self, app: &mut App, at: Instant) {
        for c in std::mem::take(&mut self.controls) {
            let _ = app.cw_key(Some(c), KeyPhase::Release, KeyMods::default(), at);
        }
    }

    /// The keying command or the mouse keying command, if `event` is its
    /// chord (the sources spec's R29). With a Control paddle down, the
    /// chord is also read without Control, which the paddle adds.
    fn way_out(&self, app: &App, platform: Platform, event: &KeyboardEvent) -> Option<ActionId> {
        if event.state != KeyState::Down || app.describing_next_key() {
            return None;
        }
        let find = |e: &KeyboardEvent| {
            let chord = keys::chord(e, platform)?;
            if keys::is_native(&chord, platform) {
                return None;
            }
            let action = app.keymap().lookup(&chord, app.mode().layer())?;
            matches!(action, ActionId::CwKeying | ActionId::CwMouseKeying).then_some(action)
        };
        find(event).or_else(|| {
            if self.controls.is_empty() || !event.modifiers.ctrl() {
                return None;
            }
            let mut bare = event.clone();
            bare.modifiers.remove(Modifiers::CONTROL);
            find(&bare)
        })
    }

    /// A keyboard event: the way out first, then composition, then
    /// [`App::cw_key`] with the key's `code` name. The event's modifiers
    /// are never changed.
    pub fn key(
        &mut self,
        app: &mut App,
        platform: Platform,
        event: &mut KeyboardEvent,
        at: Instant,
    ) -> Raw {
        let down = event.state == KeyState::Down;
        let active = app.cw_keying_active();
        // AltGr: Right Alt right after Left Control (R56).
        if active && down && event.code == Code::AltRight && !event.repeat {
            if let Some((t, mods)) = self.held.take() {
                // The held press never keys: given with Alt, it is part of
                // a shortcut, and its release is handed on.
                let mods = KeyMods { alt: true, ..mods };
                let _ = app.cw_key(Some(KeyName::CONTROL_LEFT), KeyPhase::Press, mods, t);
            } else {
                // Left Control already keyed (the wait ran out): it stops
                // being a contact, and its release is handed on.
                app.cw_alt_graph(at);
                self.controls.retain(|c| *c != KeyName::CONTROL_LEFT);
            }
        } else {
            self.give_held(app);
        }
        if active && let Some(action) = self.way_out(app, platform, event) {
            self.release_controls(app, at);
            return Raw::Command(action);
        }
        // An input method's composition is never keying (R26).
        if event.is_composing {
            return Raw::Pass;
        }
        // The key setup's "press any key" hears every key first, by its
        // code name; what it takes goes no further.
        let heard = if !down {
            KeyPhase::Release
        } else if event.repeat {
            KeyPhase::Repeat
        } else {
            KeyPhase::Press
        };
        if app.cw_setup_capture(&event.code.to_string(), heard, at) {
            return Raw::Taken;
        }
        let name = key_name(event.code);
        let mods = key_mods(event.modifiers);
        let phase = if !down {
            KeyPhase::Release
        } else if event.repeat {
            KeyPhase::Repeat
        } else {
            // A fresh press. If keying still counts the key as held, its
            // release went to another window or was never sent: give the
            // release first, so this press keys afresh and nothing stays
            // closed. For a key keying does not hold this changes nothing.
            if let Some(n) = name {
                let _ = app.cw_key(Some(n), KeyPhase::Release, mods, at);
                self.controls.retain(|c| *c != n);
            }
            KeyPhase::Press
        };
        // On Windows, Left Control as a Morse key waits for AltGr's
        // Right Alt before it keys.
        if active
            && phase == KeyPhase::Press
            && platform == Platform::Windows
            && event.code == Code::ControlLeft
            && app.cw_key_chosen(KeyName::CONTROL_LEFT)
        {
            self.held = Some((at, mods));
            return Raw::Taken;
        }
        let verdict = app.cw_key(name, phase, mods, at);
        if let Some(n) = name.filter(|n| n.is_control()) {
            if phase == KeyPhase::Release {
                self.controls.retain(|c| *c != n);
            } else if verdict == KeyVerdict::Taken && !self.controls.contains(&n) {
                self.controls.push(n);
            }
        }
        match verdict {
            KeyVerdict::Pass => Raw::Pass,
            KeyVerdict::PassWithoutControl => {
                // A chord with a Control paddle down: it keeps its Control
                // and does what it does with keying off; the paddle's
                // contact opens at once, so nothing stays closed.
                if down {
                    self.release_controls(app, at);
                }
                Raw::Pass
            }
            KeyVerdict::Taken => Raw::Taken,
        }
    }

    /// A pointer event: a mouse button down or up goes to
    /// [`App::cw_mouse`]; a move, which carries the buttons now down, goes
    /// to [`App::cw_mouse_seen`]. Touch, pen, other buttons, the wheel and
    /// movement are never taken.
    pub fn pointer(&mut self, app: &mut App, event: &PointerEvent, at: Instant) -> Raw {
        self.give_held(app);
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
                    // A button keying still counts as held came down
                    // again: its release was lost. The buttons as now
                    // reported, with this one up, open what it held first.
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
                    // A button let go where the window did not hear it
                    // opens its contact here (R35).
                    app.cw_mouse_seen(buttons_down(u.current.buttons), at);
                }
                Raw::Pass
            }
            _ => Raw::Pass,
        }
    }

    /// A focus change: when the window loses the focus, every key and
    /// mouse contact opens and every taken key and button is forgotten
    /// (R30). A held Left Control press is dropped unkeyed.
    pub fn focus(&mut self, app: &mut App, focused: bool, at: Instant) {
        if !focused {
            self.lost(app, at);
        }
    }

    /// The window stops hearing keys and buttons while it keeps the
    /// focus: a native menu or a modal loop. The same as losing the
    /// focus.
    pub fn lost(&mut self, app: &mut App, at: Instant) {
        self.held = None;
        self.controls.clear();
        app.cw_focus_lost(at);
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

#[cfg(test)]
mod tests {
    use super::*;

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
