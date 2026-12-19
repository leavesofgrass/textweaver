//! Tap keying in the apps (beta 8; the page turner keying spec, parts A,
//! C, E and F, with its rulings R3 to R7).
//!
//! Some keys send press and release together, whatever the hand does:
//! many Bluetooth page turners do. Such a key cannot be held, so keying it
//! as a contact sends nothing useful. Tap keying sends one element for
//! each press instead.
//!
//! - **Per key** (R5): `[speech.cw] keys_dit_action` and `keys_dah_action`
//!   say what a press of the dit key and of the dah key does, `hold` (as
//!   always, the default) or `tap`. They belong to the named key, not to
//!   the keyboard's profile, so a held pair of keys and a tapped pair may
//!   be set side by side on one computer. A straight key never taps.
//! - **The path** (R3): a press of a key that taps sends the keyer a tap
//!   (`ToKeyer::Tap`) and never goes through the contact path, the contact
//!   filter or the merge, so a second tap inside the filter's time is
//!   kept and no ten-second hold limit acts on it. Its release and its
//!   repeats send nothing. A second press of the same key is a new tap,
//!   whether or not a release came between (a terminal may report none).
//! - **The queue** lives in the keyer (at most eight elements). It is
//!   emptied (`ToKeyer::Flush`) when the window or terminal loses focus,
//!   when the keys that tap or the tap letter pause change, and when
//!   keying stops; the keyer empties it itself on a change of its options.
//!   Presses dropped on a full queue are said on the status line at most
//!   once every five seconds.
//! - **The decoder** is given the tap letter pause while any key taps
//!   (`cw_keying::decoder_options`).
//! - **The terminal reader** (R4): keys that tap key there with or without
//!   key releases, on a path that does not go through the release judge.
//! - **The comfort check** (R7) records tapped presses as it records held
//!   ones. A key that taps but is seen held longer than
//!   [`HOLD_HINT_MS`] on [`HOLD_HINT_PRESSES`] presses in a row is
//!   suggested hold keying once in a session; nothing changes by itself.

use std::time::{Duration, Instant};

use serde_json::Value;
use textweaver_cw::{Element, KeyMap};
use textweaver_lexicon::args;
use textweaver_store::{CwKeyAction, CwKeys, Settings};

use crate::app::App;
use crate::cw_keying::ToKeyer;
use crate::cw_source::{
    Input, KeyMods, KeyName, KeyNameError, KeyPhase, KeyVerdict, Releases, lock,
};

/// A tapped key held at least this long, in milliseconds, counts toward
/// the hint that hold keying may suit it (C3).
pub const HOLD_HINT_MS: u128 = 150;
/// So many such presses in a row give the hint.
pub const HOLD_HINT_PRESSES: u8 = 3;
/// Dropped presses are said at most once in this time (E3).
pub const DROPPED_EVERY: Duration = Duration::from_secs(5);

/// What the app keeps for tap keying, for the life of the app.
#[derive(Debug, Default)]
pub(crate) struct TapState {
    /// Keys that tap whose press was taken and whose release has not come,
    /// with when each was pressed.
    down: Vec<(KeyName, Instant)>,
    /// Presses in a row held at least [`HOLD_HINT_MS`].
    long_holds: u8,
    /// The hint of C3 was given in this session.
    hold_said: bool,
    /// Presses dropped and not yet said.
    dropped: u64,
    /// When dropped presses were last said.
    dropped_said: Option<Instant>,
    /// The keys that tap and the tap letter pause as keying last followed
    /// them; `None` while keying is off.
    followed: Option<(Vec<KeyName>, u16)>,
}

/// True when `settings` make some keyboard key tap: a key is chosen and
/// the dit key's or the dah key's action is tap.
pub fn any_key_taps(settings: &Settings) -> bool {
    let cw = &settings.speech.cw;
    cw.keys_preset != CwKeys::Off
        && (cw.keys_dit_action == CwKeyAction::Tap || cw.keys_dah_action == CwKeyAction::Tap)
}

/// The keys of `map` that tap under `settings`: the dit side's keys when
/// the dit key taps, the dah side's when the dah key taps (named before
/// the paddles are swapped), never a straight key.
pub fn tap_keys(settings: &Settings, map: &KeyMap) -> Vec<KeyName> {
    let cw = &settings.speech.cw;
    let mut out = Vec::new();
    if cw.keys_dit_action == CwKeyAction::Tap {
        out.extend(map.dit.iter().copied());
    }
    if cw.keys_dah_action == CwKeyAction::Tap {
        out.extend(map.dah.iter().copied());
    }
    out.retain(|k| !map.straight.contains(k));
    out.dedup();
    out
}

/// The keyboard keys that tap under `settings`, in a frontend that
/// reports every key and its release (for `tw cw monitor`).
pub fn tap_key_names(settings: &Settings) -> Vec<KeyName> {
    crate::cw_source::key_map(settings, crate::cw_source::CwFrontend::app())
        .map
        .map(|m| tap_keys(settings, &m))
        .unwrap_or_default()
}

/// Only the keys of `map` that tap: the map in effect where a frontend's
/// key releases are not real (R4).
pub(crate) fn tapping_only(settings: &Settings, map: &KeyMap) -> KeyMap {
    let taps = tap_keys(settings, map);
    KeyMap {
        dit: map
            .dit
            .iter()
            .copied()
            .filter(|k| taps.contains(k))
            .collect(),
        dah: map
            .dah
            .iter()
            .copied()
            .filter(|k| taps.contains(k))
            .collect(),
        straight: Vec::new(),
        swap: map.swap,
    }
}

/// The element a contact taps; none for a straight key.
fn element(input: Input) -> Option<Element> {
    match input {
        Input::Dit => Some(Element::Dit),
        Input::Dah => Some(Element::Dah),
        Input::Straight => None,
    }
}

impl App {
    /// True while `key` is a live Morse key that taps.
    pub fn cw_key_taps(&self, key: KeyName) -> bool {
        self.cw_input
            .keys
            .map()
            .is_some_and(|m| tap_keys(&self.settings, m).contains(&key))
    }

    /// Makes `dit` and `dah`, keyboard keys by their standard code names
    /// ("PageUp", "PageDown"), the Morse dit and dah keys, both tapping:
    /// the keys preset becomes the keys chosen, and a straight key named
    /// as one of them is cleared. For a page turner's setup (the spec's
    /// part H), which keeps its own words. Every value goes through
    /// `set_setting`, so it is saved and keying follows at once. Returns
    /// the settings' lines, or why nothing was set; a failure part way
    /// puts back what was set before it.
    pub fn cw_set_tap_keys(&mut self, dit: &str, dah: &str) -> Result<Vec<String>, String> {
        let parse = |app: &App, name: &str| match KeyName::parse(name.trim()) {
            Ok(k) => Ok(k),
            Err(KeyNameError::Refused) => {
                Err(app.msg_args("cw-keys-refused", &args!["name" => name.trim()]))
            }
            Err(KeyNameError::Unknown) => {
                Err(app.msg_args("cw-keys-unknown", &args!["name" => name.trim()]))
            }
        };
        let d = parse(self, dit)?;
        let a = parse(self, dah)?;
        if d == a {
            return Err(self.msg_args("cw-keys-shared", &args!["name" => d.as_str()]));
        }
        let cw = &self.settings.speech.cw;
        let straight = cw.keys_straight.trim();
        let mut calls: Vec<(&str, Value)> = vec![
            ("speech.cw.keys_dit", Value::from(d.as_str())),
            ("speech.cw.keys_dah", Value::from(a.as_str())),
        ];
        if straight.eq_ignore_ascii_case(d.as_str()) || straight.eq_ignore_ascii_case(a.as_str()) {
            calls.push(("speech.cw.keys_straight", Value::from("")));
        }
        calls.extend([
            ("speech.cw.keys_dit_action", Value::from("tap")),
            ("speech.cw.keys_dah_action", Value::from("tap")),
            ("speech.cw.keys_preset", Value::from("custom")),
        ]);
        let before = self.settings.speech.cw.clone();
        let mut lines = Vec::new();
        for (path, value) in calls {
            match self.set_setting(path, value) {
                Ok(line) => lines.push(line),
                Err(why) => {
                    let back = [
                        (
                            "speech.cw.keys_preset",
                            serde_json::to_value(before.keys_preset),
                        ),
                        (
                            "speech.cw.keys_dit",
                            Ok(Value::from(before.keys_dit.clone())),
                        ),
                        (
                            "speech.cw.keys_dah",
                            Ok(Value::from(before.keys_dah.clone())),
                        ),
                        (
                            "speech.cw.keys_straight",
                            Ok(Value::from(before.keys_straight.clone())),
                        ),
                        (
                            "speech.cw.keys_dit_action",
                            serde_json::to_value(before.keys_dit_action),
                        ),
                        (
                            "speech.cw.keys_dah_action",
                            serde_json::to_value(before.keys_dah_action),
                        ),
                    ];
                    for (p, v) in back {
                        if let Ok(v) = v {
                            let _ = self.set_setting(p, v);
                        }
                    }
                    return Err(why);
                }
            }
        }
        Ok(lines)
    }

    /// A key event for a key that taps, before the contact path (R3): the
    /// verdict when the key taps, `None` to go on as before. A press with
    /// no shortcut sends one tap; a repeat or a release sends nothing.
    pub(crate) fn cw_tap_key(
        &mut self,
        key: Option<KeyName>,
        phase: KeyPhase,
        mods: KeyMods,
        at: Instant,
    ) -> Option<KeyVerdict> {
        let k = key?;
        let taps = self.cw_key_taps(k);
        let pressed = self.cw_input.tap.down.iter().position(|d| d.0 == k);
        if !taps && pressed.is_none() {
            return None;
        }
        match phase {
            KeyPhase::Press if taps => {
                // The press before ends first, so this press is a new tap
                // whether or not its release came (R4). A release of a key
                // that is not taken is only taken, and keys nothing.
                let _ = self.cw_input.keys.event(Some(k), KeyPhase::Release, mods);
                if let Some(i) = pressed {
                    self.cw_input.tap.down.remove(i);
                }
                let (verdict, change) = self.cw_input.keys.event(Some(k), KeyPhase::Press, mods);
                if let Some((input, true)) = change {
                    self.cw_input.tap.down.push((k, at));
                    self.cw_tap_send(input, at);
                }
                Some(verdict)
            }
            KeyPhase::Release => {
                let (verdict, _) = self.cw_input.keys.event(Some(k), KeyPhase::Release, mods);
                if let Some(i) = pressed {
                    let (_, since) = self.cw_input.tap.down.remove(i);
                    self.cw_tap_released(k, since, at);
                }
                Some(verdict)
            }
            // A repeat sends nothing (A2); a key that stopped tapping with
            // its press taken keeps its release taken, through the adapter.
            _ => Some(self.cw_input.keys.event(Some(k), phase, mods).0),
        }
    }

    /// One tap of `input` at `at`, to the keyer, and to the comfort
    /// check's record when it measures (R7).
    fn cw_tap_send(&mut self, input: Input, at: Instant) {
        let Some(e) = element(input) else {
            return;
        };
        self.cw_comfort_key_seen(input);
        let no_releases = self.cw_input.frontend().key_releases == Releases::NotReal;
        let Some(k) = self.cw_keying.as_ref() else {
            return;
        };
        let at_ms = k.shared.ms(at);
        if let Some(r) = lock(&k.shared.raw).as_mut() {
            r.contact(input, true, at_ms);
            // No release will come: the press is an instant one.
            if no_releases {
                r.contact(input, false, at_ms);
            }
        }
        let _ = k.shared.to_keyer.send(ToKeyer::Tap(e, at));
    }

    /// The release of a key that tapped, pressed at `since`: to the
    /// comfort check's record, and counted for the hint of C3.
    fn cw_tap_released(&mut self, key: KeyName, since: Instant, at: Instant) {
        if let (Some(input), Some(k)) = (self.cw_input.keys.chosen(key), self.cw_keying.as_ref())
            && let Some(r) = lock(&k.shared.raw).as_mut()
        {
            r.contact(input, false, k.shared.ms(at));
        }
        let held = at.saturating_duration_since(since).as_millis();
        let t = &mut self.cw_input.tap;
        if held < HOLD_HINT_MS {
            t.long_holds = 0;
            return;
        }
        t.long_holds = t.long_holds.saturating_add(1);
        if t.long_holds >= HOLD_HINT_PRESSES && !t.hold_said {
            t.hold_said = true;
            let msg = self.msg("cw-tap-hold-suits");
            self.tell(&msg);
        }
    }

    /// Empties the tap queue at `at`, and forgets the keys that tapped and
    /// were not released.
    /// Hold keying alone sends nothing, so it runs as it always did.
    pub(crate) fn cw_tap_flush(&mut self, at: Instant) {
        self.cw_input.tap.down.clear();
        let tapping = self
            .cw_input
            .tap
            .followed
            .as_ref()
            .is_some_and(|f| !f.0.is_empty());
        if tapping {
            self.cw_tap_flush_now(at);
        }
    }

    /// Sends the keyer the flush.
    fn cw_tap_flush_now(&self, at: Instant) {
        if let Some(k) = self.cw_keying.as_ref() {
            let _ = k.shared.to_keyer.send(ToKeyer::Flush(at));
        }
    }

    /// Keying follows the keys that tap and the tap letter pause: a change
    /// of either empties the queue. Called where the keys follow the
    /// settings; `live` is false while keying is off.
    pub(crate) fn cw_tap_follow(&mut self, at: Instant, live: bool) {
        if !live {
            self.cw_input.tap.followed = None;
            self.cw_input.tap.down.clear();
            return;
        }
        let taps = self
            .cw_input
            .keys
            .map()
            .map(|m| tap_keys(&self.settings, m))
            .unwrap_or_default();
        let now = (taps, self.settings.speech.cw.tap_letter_pause_ms);
        let before = self.cw_input.tap.followed.replace(now.clone());
        if before.is_some_and(|b| b != now && !(b.0.is_empty() && now.0.is_empty())) {
            self.cw_input.tap.down.clear();
            self.cw_tap_flush_now(at);
        }
    }

    /// The keyer dropped `n` presses on a full queue: counted, and said
    /// when the last saying was long enough ago.
    pub(crate) fn cw_tap_dropped(&mut self, n: u64, now: Instant) {
        self.cw_input.tap.dropped = self.cw_input.tap.dropped.saturating_add(n);
        self.cw_tap_say_dropped(now);
    }

    /// Says the presses dropped and not yet said, at most once in
    /// [`DROPPED_EVERY`] (E3).
    pub(crate) fn cw_tap_say_dropped(&mut self, now: Instant) {
        let t = &self.cw_input.tap;
        if t.dropped == 0
            || t.dropped_said
                .is_some_and(|s| now.saturating_duration_since(s) < DROPPED_EVERY)
        {
            return;
        }
        let count = t.dropped;
        self.cw_input.tap.dropped = 0;
        self.cw_input.tap.dropped_said = Some(now);
        let msg = self.msg_args("cw-tap-dropped", &args!["count" => count]);
        self.tell(&msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(dit: CwKeyAction, dah: CwKeyAction) -> Settings {
        let mut s = Settings::default();
        s.speech.cw.keys_dit_action = dit;
        s.speech.cw.keys_dah_action = dah;
        s
    }

    #[test]
    fn each_named_key_has_its_own_action() {
        let map = KeyMap::control_and_brackets(false);
        let s = settings(CwKeyAction::Hold, CwKeyAction::Hold);
        assert!(tap_keys(&s, &map).is_empty());
        assert!(!any_key_taps(&s));
        let s = settings(CwKeyAction::Tap, CwKeyAction::Hold);
        assert_eq!(
            tap_keys(&s, &map),
            [KeyName::CONTROL_LEFT, KeyName::BRACKET_LEFT]
        );
        assert!(any_key_taps(&s));
        // Swapped paddles: the named dit keys still tap, and send dahs.
        let swapped = KeyMap::control_and_brackets(true);
        assert_eq!(tap_keys(&s, &swapped), tap_keys(&s, &map));
        let only = tapping_only(&s, &map);
        assert!(only.dah.is_empty() && only.straight.is_empty());
        assert_eq!(only.contact(KeyName::BRACKET_LEFT), Some(Input::Dit));
        let mut off = s.clone();
        off.speech.cw.keys_preset = CwKeys::Off;
        assert!(!any_key_taps(&off));
    }

    /// R13: every new status line fits one Braille line of 40 cells, in
    /// every language, with the count at its longest.
    #[test]
    fn status_lines_fit_40_cells_in_six_languages() {
        use textweaver_lexicon::i18n::{Catalog, LANGUAGES};
        let plain = |s: String| -> String {
            s.chars()
                .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
                .collect()
        };
        for lang in LANGUAGES {
            let (cat, warn) = Catalog::for_language(lang.tag, None);
            assert!(warn.is_none(), "{}", lang.tag);
            let mut lines: Vec<String> = [
                "cw-tap-hold-suits",
                "cw-setup-tap-found-instant",
                "cw-setup-tap-found-holds",
                "cw-setup-tap-straight-refused",
            ]
            .iter()
            .map(|id| {
                assert!(cat.has(id), "{}: {id}", lang.tag);
                plain(cat.tr(id))
            })
            .collect();
            for n in [1_u64, 2, 3, 11, 99, 100] {
                lines.push(plain(cat.fmt("cw-tap-dropped", &args!["count" => n])));
            }
            for line in lines {
                assert!(
                    line.chars().count() <= 40,
                    "{}: {line:?} is {} cells",
                    lang.tag,
                    line.chars().count()
                );
            }
        }
    }

    #[test]
    fn a_straight_key_never_taps() {
        let s = settings(CwKeyAction::Tap, CwKeyAction::Tap);
        let map = KeyMap {
            dit: vec![KeyName::BRACKET_LEFT],
            dah: vec![],
            straight: vec![KeyName::BRACKET_LEFT],
            swap: false,
        };
        assert!(tap_keys(&s, &map).is_empty());
        assert!(tapping_only(&s, &map).is_empty());
    }
}
