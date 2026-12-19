//! "Press any key" in the key setup (beta 7, the tree and keying spec's
//! Part E): a row in the find list and the learn step that, after Enter,
//! hears the next key of any kind, names what the device really sent in
//! words ("Left Control", "Volume up", "F13"), and offers to use it.
//!
//! - **Every key is heard.** The frontends give each key event's code name
//!   to [`App::cw_setup_capture`] before anything else, so keys keying
//!   never hears (F13, a volume key, Print Screen) are named too.
//! - **Warnings.** A key that also does something else (a volume key
//!   changes the volume, a media key controls playback, Control silences
//!   a screen reader) is said with that warning and can still be chosen.
//!   The arrows and the page keys move in the reader itself; while
//!   keying is on they key instead, and their warning says what is given
//!   up and names the keying command's keys as the way out (beta 8, the
//!   page turner keying spec's R1).
//!   A key the system or the screen reader keeps for itself (R19's list:
//!   Shift, Alt, the Windows key, the lock keys, the number pad) is named
//!   and said not to be choosable.
//! - **No trap.** Escape always stops listening and is never chosen; Enter
//!   and Tab are chosen only when pressed a second time; the release and
//!   repeats of a key heard are taken too, so nothing half-pressed reaches
//!   the list. Leaving the list stops listening.
//! - **What cannot be named.** A key a frontend does not report (a media
//!   key the window library drops; in a terminal, any key but the
//!   character keys without the kitty protocol) never arrives, so the row
//!   keeps listening until Escape. A code the app does not know is said
//!   as having no name here.

use std::time::Instant;

use textweaver_lexicon::args;

use super::{Got, LearnFrom, RowKey, SetupList};
use crate::app::App;
use crate::command::Effect;
use crate::cw_source::{KeyName, KeyPhase};

/// The row's state, per visit.
#[derive(Debug, Default)]
pub(super) struct AnyKey {
    /// Listening for the next key.
    armed: bool,
    /// Enter or Tab heard once, waiting for the same again.
    confirm: Option<Confirm>,
    /// The key heard and offered on the row.
    offered: Option<KeyName>,
    /// Keys taken whose repeats and release are taken too, by code.
    held: Vec<String>,
}

/// What a key would do besides keying, if anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Also {
    Nothing,
    Volume,
    Media,
    PrintScreen,
    Control,
    /// Enter or Tab: they move and choose in lists.
    Lists,
    /// An arrow key: it moves in lists and text (beta 8).
    Arrows,
    /// Page Up or Page Down: they page, and zoom the code tree (beta 8).
    Pages,
}

/// The code names that also do something else, by kind.
pub(crate) fn also(code: &str) -> Also {
    match code {
        "AudioVolumeUp" | "AudioVolumeDown" | "AudioVolumeMute" => Also::Volume,
        "MediaPlayPause" | "MediaTrackNext" | "MediaTrackPrevious" | "MediaStop" => Also::Media,
        "PrintScreen" => Also::PrintScreen,
        "ControlLeft" | "ControlRight" => Also::Control,
        "Enter" | "Tab" => Also::Lists,
        "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" => Also::Arrows,
        "PageUp" | "PageDown" => Also::Pages,
        _ => Also::Nothing,
    }
}

/// The warning's message id for a key that also does something else, if
/// any.
fn warning_id(code: &str) -> Option<&'static str> {
    match also(code) {
        Also::Volume => Some("cw-setup-any-warn-volume"),
        Also::Media => Some("cw-setup-any-warn-media"),
        Also::PrintScreen => Some("cw-setup-any-warn-print-screen"),
        Also::Control => Some("cw-setup-any-warn-control"),
        Also::Arrows => Some("cw-setup-any-warn-arrows"),
        Also::Pages => Some("cw-setup-any-warn-pages"),
        Also::Nothing | Also::Lists => None,
    }
}

/// A second press of Enter or Tab counts only after a release of the
/// first was seen or, where a frontend reports no release (a terminal
/// without the kitty protocol, where holding a key repeats it as
/// presses), after this long with no press of it, in milliseconds.
const CONFIRM_PAUSE_MS: u128 = 600;

/// Enter or Tab heard once, waiting for a second press.
#[derive(Debug)]
struct Confirm {
    code: String,
    /// Its release was seen.
    released: bool,
    /// Its last press, repeats included.
    at: Instant,
}

/// The message id that names a key with no letter or digit of its own,
/// for a code name; `None` for letters, digits, function keys, sided
/// keys and the number pad, named from parts, and for unknown codes.
fn named_id(code: &str) -> Option<&'static str> {
    Some(match code {
        "Backquote" => "keyname-grave-accent",
        "Minus" => "keyname-minus",
        "Equal" => "keyname-equals",
        "BracketLeft" => "keyname-left-bracket",
        "BracketRight" => "keyname-right-bracket",
        "Backslash" => "keyname-backslash",
        "Semicolon" => "keyname-semicolon",
        "Quote" => "keyname-apostrophe",
        "Comma" => "keyname-comma",
        "Period" => "keyname-period",
        "Slash" => "keyname-slash",
        "Space" => "keyname-space",
        "Enter" => "keyname-enter",
        "Tab" => "keyname-tab",
        "Backspace" => "keyname-backspace",
        "Delete" => "keyname-delete",
        "Insert" => "keyname-insert",
        "Escape" => "keyname-escape",
        "Home" => "keyname-home",
        "End" => "keyname-end",
        "PageUp" => "keyname-page-up",
        "PageDown" => "keyname-page-down",
        "ArrowUp" => "keyname-up-arrow",
        "ArrowDown" => "keyname-down-arrow",
        "ArrowLeft" => "keyname-left-arrow",
        "ArrowRight" => "keyname-right-arrow",
        "AudioVolumeUp" => "keyname-volume-up",
        "AudioVolumeDown" => "keyname-volume-down",
        "AudioVolumeMute" => "keyname-volume-mute",
        "MediaPlayPause" => "keyname-play-pause",
        "MediaTrackNext" => "keyname-next-track",
        "MediaTrackPrevious" => "keyname-previous-track",
        "MediaStop" => "keyname-media-stop",
        "PrintScreen" => "keyname-print-screen",
        "Pause" => "keyname-pause",
        "CapsLock" => "keyname-caps-lock",
        "NumLock" => "keyname-num-lock",
        "ScrollLock" => "keyname-scroll-lock",
        "ContextMenu" => "keyname-menu",
        _ => return None,
    })
}

impl App {
    /// A key's name in words, from its code name: "A", "7", "F13", "Left
    /// Control", "Volume up", "Keypad 5". `None` when the code is not one
    /// the app knows.
    pub(crate) fn key_words(&self, code: &str) -> Option<String> {
        if let Some(id) = named_id(code) {
            return Some(self.msg(id));
        }
        if let Some(c) = code.strip_prefix("Key")
            && c.len() == 1
            && c.chars().all(|c| c.is_ascii_uppercase())
        {
            return Some(c.to_owned());
        }
        if let Some(d) = code.strip_prefix("Digit")
            && d.len() == 1
            && d.chars().all(|c| c.is_ascii_digit())
        {
            return Some(d.to_owned());
        }
        if let Some(n) = code.strip_prefix('F')
            && n.parse::<u8>().is_ok_and(|n| (1..=24).contains(&n))
        {
            return Some(code.to_owned());
        }
        if let Some(rest) = code.strip_prefix("Numpad")
            && !rest.is_empty()
        {
            let key = self
                .key_words(&format!("Digit{rest}"))
                .or_else(|| self.key_words(rest))
                .unwrap_or_else(|| rest.to_owned());
            return Some(self.msg_args("keyname-keypad", &args!["key" => key]));
        }
        for (side, id) in [("Left", "keyname-left"), ("Right", "keyname-right")] {
            if let Some(base) = code.strip_suffix(side) {
                let key = match base {
                    "Control" => self.msg("keyname-control"),
                    "Shift" => self.msg("keyname-shift"),
                    "Alt" => self.msg("keyname-alt"),
                    "Meta" => self.msg("keyname-windows-or-command"),
                    _ => continue,
                };
                return Some(self.msg_args(id, &args!["key" => key]));
            }
        }
        None
    }

    /// The warning for a key that also does something else, in words: for
    /// the reader's own keys, with the keying command's keys as the way
    /// out.
    pub(crate) fn setup_key_warning(&self, code: &str) -> Option<String> {
        let id = warning_id(code)?;
        Some(match also(code) {
            Also::Arrows | Also::Pages => {
                let key = self.key(textweaver_keymap::ActionId::CwKeying);
                self.msg_args(id, &args!["key" => key])
            }
            _ => self.msg(id),
        })
    }

    /// A key as the reader hears and reads it: in words, its code name
    /// only when it has no words.
    pub(crate) fn key_said(&self, k: KeyName) -> String {
        self.key_words(k.as_str())
            .unwrap_or_else(|| k.as_str().to_owned())
    }

    /// The row "press any key" in the find list or the learn step, for the
    /// side it would choose.
    pub(super) fn setup_any_key_row(&self, dah: bool) -> (RowKey, String) {
        let any = self.cw_setup.run.as_ref().map(|s| &s.any_key);
        let label = match any {
            Some(a) if a.armed => self.msg("cw-setup-any-row-listening"),
            Some(AnyKey {
                offered: Some(k), ..
            }) => {
                let key = self.key_said(*k);
                // The warning stays on the row, since speech can be cut.
                match self.setup_key_warning(k.as_str()) {
                    Some(w) => self.msg_args(
                        if dah {
                            "cw-setup-any-row-uses-dah-warn"
                        } else {
                            "cw-setup-any-row-uses-dit-warn"
                        },
                        &args!["key" => key, "warning" => w],
                    ),
                    None => self.msg_args(
                        if dah {
                            "cw-setup-any-row-uses-dah"
                        } else {
                            "cw-setup-any-row-uses-dit"
                        },
                        &args!["key" => key],
                    ),
                }
            }
            _ => self.msg(if dah {
                "cw-setup-any-row-dah"
            } else {
                "cw-setup-any-row-dit"
            }),
        };
        (RowKey::AnyKey, label)
    }

    /// The side the row would choose: the dah once the learn step has a
    /// dit.
    fn setup_any_side_dah(&self) -> bool {
        self.cw_setup.run.as_ref().is_some_and(|s| {
            s.list == SetupList::Learn && s.learn.as_ref().is_some_and(|l| l.dit.is_some())
        })
    }

    /// Enter on the row: use the key offered, or listen for one.
    pub(super) fn setup_any_key_enter(&mut self, now: Instant) -> Vec<Effect> {
        let offered = self.cw_setup.run.as_ref().and_then(|s| s.any_key.offered);
        if let Some(k) = offered {
            return self.setup_any_use(k, now);
        }
        let dah = self.setup_any_side_dah();
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.any_key = AnyKey {
                armed: true,
                ..AnyKey::default()
            };
            s.focus_to = Some(RowKey::AnyKey);
        }
        let msg = self.msg(if dah {
            "cw-setup-any-press-dah"
        } else {
            "cw-setup-any-press-dit"
        });
        self.tell(&msg);
        self.setup_show(now, true)
    }

    /// Uses `k` for the side the row chooses: from the find list it opens
    /// the learn step with `k` as the dit, as a heard key does.
    fn setup_any_use(&mut self, k: KeyName, now: Instant) -> Vec<Effect> {
        let list = self.cw_setup.run.as_ref().map(|s| s.list);
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.any_key = AnyKey::default();
        }
        match list {
            Some(SetupList::Find) => self.setup_start_learn(LearnFrom::Keys, Got::Key(k), now),
            Some(SetupList::Learn) => {
                self.setup_learn_got(Got::Key(k));
                self.setup_show(now, true)
            }
            _ => vec![Effect::Redraw],
        }
    }

    /// A raw key event, by its code name (as the window names keys: "KeyA",
    /// "ControlLeft", "AudioVolumeUp"; empty when the frontend cannot name
    /// it), given before anything else sees the key. True when the key
    /// setup's "press any key" took it: the frontend then does nothing
    /// more with it.
    pub fn cw_setup_capture(&mut self, code: &str, phase: KeyPhase, at: Instant) -> bool {
        let Some(s) = self.cw_setup.run.as_mut() else {
            return false;
        };
        if phase != KeyPhase::Press {
            let held = s.any_key.held.iter().position(|h| h == code);
            if let Some(i) = held
                && phase == KeyPhase::Release
            {
                s.any_key.held.remove(i);
                if let Some(c) = s.any_key.confirm.as_mut()
                    && c.code == code
                {
                    c.released = true;
                }
            }
            return held.is_some();
        }
        if !s.any_key.armed {
            return false;
        }
        if !self.setup_has_keys() {
            // The list went: listening stops with it (no trap).
            if let Some(s) = self.cw_setup.run.as_mut() {
                s.any_key = AnyKey::default();
            }
            return false;
        }
        if let Some(s) = self.cw_setup.run.as_mut()
            && !s.any_key.held.iter().any(|h| h == code)
        {
            s.any_key.held.push(code.to_owned());
        }
        let words = self.key_words(code);
        if code == "Escape" {
            if let Some(s) = self.cw_setup.run.as_mut() {
                s.any_key.armed = false;
                s.any_key.confirm = None;
            }
            let msg = self.msg("cw-setup-any-stopped");
            self.tell(&msg);
            self.setup_patch();
            return true;
        }
        let Some(words) = words else {
            if let Some(s) = self.cw_setup.run.as_mut() {
                s.any_key.confirm = None;
            }
            let msg = self.msg("cw-setup-any-unknown");
            self.tell(&msg);
            return true;
        };
        let Ok(k) = KeyName::parse(code) else {
            if let Some(s) = self.cw_setup.run.as_mut() {
                s.any_key.confirm = None;
            }
            let msg = self.msg_args("cw-setup-any-refused", &args!["key" => words]);
            self.tell(&msg);
            return true;
        };
        if also(code) == Also::Lists {
            // Heard before: a second press only after a release, or a
            // pause where no release comes; else a held key's repeat.
            let before = self.cw_setup.run.as_ref().and_then(|s| {
                s.any_key
                    .confirm
                    .as_ref()
                    .filter(|c| c.code == code)
                    .map(|c| {
                        c.released
                            || at.saturating_duration_since(c.at).as_millis() >= CONFIRM_PAUSE_MS
                    })
            });
            if before == Some(false) {
                if let Some(c) = self
                    .cw_setup
                    .run
                    .as_mut()
                    .and_then(|s| s.any_key.confirm.as_mut())
                {
                    c.at = at;
                }
                return true;
            }
            if before.is_none() {
                if let Some(s) = self.cw_setup.run.as_mut() {
                    s.any_key.confirm = Some(Confirm {
                        code: code.to_owned(),
                        released: false,
                        at,
                    });
                }
                let msg = self.msg_args("cw-setup-any-confirm", &args!["key" => words]);
                self.tell(&msg);
                return true;
            }
            // Chosen by its second press: no Enter on the row is needed
            // (an Enter would choose the row, not be heard).
            // At the press's own time, as every key event is.
            let _ = self.setup_any_use(k, at);
            if let Some(s) = self.cw_setup.run.as_mut() {
                s.dirty = true;
                s.any_key.held.push(code.to_owned());
            }
            return true;
        }
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.any_key.armed = false;
            s.any_key.confirm = None;
            s.any_key.offered = Some(k);
            s.focus_to = Some(RowKey::AnyKey);
        }
        let msg = match self.setup_key_warning(code) {
            Some(w) => self.msg_args(
                "cw-setup-any-heard-warn",
                &args!["key" => words, "warning" => w],
            ),
            None => self.msg_args("cw-setup-any-heard", &args!["key" => words]),
        };
        self.tell(&msg);
        self.setup_patch();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_for_tests() -> App {
        App::new(crate::AppConfig::for_tests())
    }

    #[test]
    fn keys_are_named_in_words() {
        let app = app_for_tests();
        let name = |c: &str| app.key_words(c);
        assert_eq!(name("KeyA").as_deref(), Some("A"));
        assert_eq!(name("Digit7").as_deref(), Some("7"));
        assert_eq!(name("F13").as_deref(), Some("F13"));
        assert_eq!(name("ControlLeft").as_deref(), Some("Left Control"));
        assert_eq!(name("ShiftRight").as_deref(), Some("Right Shift"));
        assert_eq!(name("MetaLeft").as_deref(), Some("Left Windows or Command"));
        assert_eq!(name("AudioVolumeUp").as_deref(), Some("Volume up"));
        assert_eq!(name("MediaPlayPause").as_deref(), Some("Play or pause"));
        assert_eq!(name("BracketLeft").as_deref(), Some("left bracket"));
        assert_eq!(name("Numpad5").as_deref(), Some("Keypad 5"));
        assert_eq!(name("NumpadEnter").as_deref(), Some("Keypad Enter"));
        assert_eq!(name("Escape").as_deref(), Some("Escape"));
        assert_eq!(name("F25"), None);
        assert_eq!(name("Unidentified"), None);
        assert_eq!(name(""), None);
    }

    #[test]
    fn every_key_that_can_key_has_a_name() {
        let app = app_for_tests();
        for k in KeyName::all() {
            assert!(app.key_words(k.as_str()).is_some(), "{}", k.as_str());
        }
    }

    #[test]
    fn keys_that_do_something_else_are_known() {
        assert_eq!(also("AudioVolumeDown"), Also::Volume);
        assert_eq!(also("MediaStop"), Also::Media);
        assert_eq!(also("PrintScreen"), Also::PrintScreen);
        assert_eq!(also("ControlRight"), Also::Control);
        assert_eq!(also("Tab"), Also::Lists);
        assert_eq!(also("KeyA"), Also::Nothing);
        assert_eq!(also("ArrowLeft"), Also::Arrows);
        assert_eq!(also("PageDown"), Also::Pages);
    }

    #[test]
    fn the_readers_own_keys_warn_with_the_way_out() {
        let app = app_for_tests();
        let arrows = app.setup_key_warning("ArrowUp").unwrap_or_default();
        let pages = app.setup_key_warning("PageUp").unwrap_or_default();
        assert!(arrows.starts_with("It no longer moves"), "{arrows}");
        assert!(pages.starts_with("It no longer pages"), "{pages}");
        assert!(arrows.contains("turns keying off"), "{arrows}");
        assert!(pages.contains("zoom"), "{pages}");
        assert!(pages.contains("turns keying off"), "{pages}");
        assert!(app.setup_key_warning("KeyA").is_none());
    }
}
