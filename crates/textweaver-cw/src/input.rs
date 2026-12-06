//! Key sources: MIDI messages, keyboard keys and mouse buttons as key
//! contacts, and the merge that lets several sources hold one contact.
//!
//! **MIDI adapters** send a note on when a contact closes and a note off
//! (or a note on with velocity 0) when it opens. The notes are settings;
//! the defaults are the ones the owner's adapters document:
//!
//! - the N6ARA TinyMIDI in MIDI mode: dit note 20, dah note 21;
//! - the CTR2 MIDI in normal paddle mode: tip (dit) 20, ring (dah) 21,
//!   always on channel 1; in extended paddle mode, 30 is a straight key
//!   (and 31 PTT, which keying ignores). With its Extended BTN option on,
//!   the paddles move to 96 and 97 (98 and 99 extended), so the notes
//!   must be changed to match.
//!
//! **Keyboard keys** are chosen by where they are, by their W3C UI Events
//! `code` name ([`KeyName`]): the VBand and Vail adapters press Left
//! Control for dit and Right Control for dah; the TinyMIDI in keyboard
//! mode types `[` for dit and `]` for dah. [`KeyMap`] says which keys
//! close which contact and [`KeyAdapter`] turns key events into contacts.
//!
//! **Mouse buttons** ([`MouseAdapter`]): left is the dit, right the dah,
//! middle a straight key.
//!
//! **The merge** ([`ContactMerge`]): the keyer sees a contact closed while
//! any source holds it, as with keys wired side by side.
//!
//! **The judge** ([`ReleaseJudge`]): in a terminal, whether key releases
//! are real is found out from the events, never taken from the system.
//!
//! Swapping the paddles (for a left-handed operator) swaps dit and dah
//! from every source; it never moves a straight key.
//!
//! Pure: no clock, no threads; times are milliseconds as the keyer
//! counts them.

use std::collections::BTreeMap;

use crate::keyer::Input;

/// The MIDI notes and channel keying listens to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiMap {
    /// The dit contact's note.
    pub dit: u8,
    /// The dah contact's note.
    pub dah: u8,
    /// A straight key's note.
    pub straight: u8,
    /// The channel, 1 to 16, or 0 for any.
    pub channel: u8,
    /// Dit and dah swapped.
    pub swap: bool,
}

/// The default dit note (TinyMIDI and CTR2 MIDI).
pub const DEFAULT_DIT_NOTE: u8 = 20;
/// The default dah note.
pub const DEFAULT_DAH_NOTE: u8 = 21;
/// The default straight key note (CTR2 MIDI extended paddle mode).
pub const DEFAULT_STRAIGHT_NOTE: u8 = 30;

impl Default for MidiMap {
    fn default() -> Self {
        MidiMap {
            dit: DEFAULT_DIT_NOTE,
            dah: DEFAULT_DAH_NOTE,
            straight: DEFAULT_STRAIGHT_NOTE,
            channel: 0,
            swap: false,
        }
    }
}

/// The swapped contact, when `swap`.
fn swapped(input: Input, swap: bool) -> Input {
    match (input, swap) {
        (Input::Dit, true) => Input::Dah,
        (Input::Dah, true) => Input::Dit,
        (other, _) => other,
    }
}

/// A contact's place in a set of three.
fn slot(input: Input) -> usize {
    match input {
        Input::Dit => 0,
        Input::Dah => 1,
        Input::Straight => 2,
    }
}

/// The three contacts, in the order of [`slot`].
const CONTACTS: [Input; 3] = [Input::Dit, Input::Dah, Input::Straight];

impl MidiMap {
    /// The contact a MIDI message closes (true) or opens, if it is one of
    /// the notes on the channel; anything else is `None`.
    pub fn contact(&self, bytes: &[u8]) -> Option<(Input, bool)> {
        let (&status, rest) = bytes.split_first()?;
        let (&note, rest) = rest.split_first()?;
        let velocity = rest.first().copied().unwrap_or(0);
        let channel = (status & 0x0F) + 1;
        if self.channel != 0 && channel != self.channel {
            return None;
        }
        let down = match status & 0xF0 {
            0x90 => velocity > 0,
            0x80 => false,
            _ => return None,
        };
        let input = if note == self.dit {
            Input::Dit
        } else if note == self.dah {
            Input::Dah
        } else if note == self.straight {
            Input::Straight
        } else {
            return None;
        };
        Some((swapped(input, self.swap), down))
    }
}

/// A key a keyboard adapter presses. Kept until the app's old key path
/// goes (the sources spec's R58); new code uses [`KeyName`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AdapterKey {
    /// Left Control (VBand and Vail adapters: dit).
    LeftControl,
    /// Right Control (dah).
    RightControl,
    /// The `[` key (TinyMIDI keyboard mode: dit).
    LeftBracket,
    /// The `]` key (dah).
    RightBracket,
}

impl AdapterKey {
    /// The contact the key is, with the paddles swapped when `swap`.
    pub fn contact(self, swap: bool) -> Input {
        let input = match self {
            AdapterKey::LeftControl | AdapterKey::LeftBracket => Input::Dit,
            AdapterKey::RightControl | AdapterKey::RightBracket => Input::Dah,
        };
        swapped(input, swap)
    }

    /// The same key by its name.
    pub fn name(self) -> KeyName {
        match self {
            AdapterKey::LeftControl => KeyName::CONTROL_LEFT,
            AdapterKey::RightControl => KeyName::CONTROL_RIGHT,
            AdapterKey::LeftBracket => KeyName::BRACKET_LEFT,
            AdapterKey::RightBracket => KeyName::BRACKET_RIGHT,
        }
    }
}

// The merge.

/// The kinds of key source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceKind {
    /// A MIDI input.
    Midi,
    /// Keyboard keys.
    Keys,
    /// Mouse buttons.
    Mouse,
    /// Controller buttons (reserved).
    Controller,
    /// Serial lines (reserved).
    Serial,
}

/// One source in a [`ContactMerge`]. An id is never used twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SourceId(u32);

/// A hold that was opened because it passed the limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expired {
    /// The kind of source that held it.
    pub kind: SourceKind,
    /// The contact.
    pub input: Input,
    /// True when no other source holds the contact, so the keyer must
    /// see it open.
    pub edge: bool,
}

/// One source's holds.
#[derive(Debug)]
struct Holds {
    kind: SourceKind,
    /// For each contact, when its hold began, while it is held.
    since: [Option<f64>; 3],
}

/// Which source holds which contact, and since when. The keyer sees a
/// contact closed while any source holds it.
#[derive(Debug, Default)]
pub struct ContactMerge {
    sources: BTreeMap<SourceId, Holds>,
    next: u32,
    /// The latest time seen; a time that is not a number counts as it.
    latest: f64,
}

impl ContactMerge {
    /// `at_ms`, or the latest time seen when it is not a finite number.
    fn time(&mut self, at_ms: f64) -> f64 {
        if at_ms.is_finite() {
            self.latest = self.latest.max(at_ms);
            at_ms
        } else {
            self.latest
        }
    }

    /// A merge with no sources.
    pub fn new() -> Self {
        Self::default()
    }

    /// A new source, holding nothing.
    pub fn add(&mut self, kind: SourceKind) -> SourceId {
        let id = SourceId(self.next);
        self.next = self.next.wrapping_add(1);
        self.sources.insert(
            id,
            Holds {
                kind,
                since: [None; 3],
            },
        );
        id
    }

    /// Releases what the source holds and forgets the source. The
    /// contacts the keyer must see open.
    pub fn remove(&mut self, id: SourceId) -> Vec<Input> {
        let opened = self.release_all(id);
        self.sources.remove(&id);
        opened
    }

    /// A source closed (`down`) or opened a contact at `at_ms`. `Some(down)`
    /// when the keyer must see the change. A down for a contact the source
    /// already holds only restarts that hold's clock; an up for one it
    /// does not hold changes nothing.
    pub fn set(&mut self, id: SourceId, input: Input, down: bool, at_ms: f64) -> Option<bool> {
        let s = slot(input);
        let held = self.sources.get(&id)?.since[s].is_some();
        let at_ms = self.time(at_ms);
        if down {
            let was_closed = self.closed(input);
            self.sources.get_mut(&id)?.since[s] = Some(at_ms);
            (!held && !was_closed).then_some(true)
        } else {
            if !held {
                return None;
            }
            self.sources.get_mut(&id)?.since[s] = None;
            (!self.closed(input)).then_some(false)
        }
    }

    /// Opens all the source holds. The contacts the keyer must see open.
    pub fn release_all(&mut self, id: SourceId) -> Vec<Input> {
        let Some(h) = self.sources.get_mut(&id) else {
            return Vec::new();
        };
        let mut were = Vec::new();
        for input in CONTACTS {
            if h.since[slot(input)].take().is_some() {
                were.push(input);
            }
        }
        were.into_iter().filter(|i| !self.closed(*i)).collect()
    }

    /// True while any source holds `input`.
    pub fn closed(&self, input: Input) -> bool {
        self.sources
            .values()
            .any(|h| h.since[slot(input)].is_some())
    }

    /// True while the source holds `input`.
    pub fn holds(&self, id: SourceId, input: Input) -> bool {
        self.sources
            .get(&id)
            .is_some_and(|h| h.since[slot(input)].is_some())
    }

    /// When the first hold passes its limit, if anything is held.
    /// `limit_ms` gives the limit for a kind of source.
    pub fn next_expiry(&self, limit_ms: fn(SourceKind) -> f64) -> Option<f64> {
        self.sources
            .values()
            .flat_map(|h| {
                let limit = limit_ms(h.kind);
                h.since.iter().flatten().map(move |t| t + limit)
            })
            .reduce(f64::min)
    }

    /// Opens every hold that began its kind's limit or more before
    /// `now_ms`.
    pub fn expire(&mut self, now_ms: f64, limit_ms: fn(SourceKind) -> f64) -> Vec<Expired> {
        let now_ms = self.time(now_ms);
        let mut cut = Vec::new();
        for h in self.sources.values_mut() {
            let limit = limit_ms(h.kind);
            for input in CONTACTS {
                let s = slot(input);
                if h.since[s].is_some_and(|t| now_ms - t >= limit) {
                    h.since[s] = None;
                    cut.push((h.kind, input));
                }
            }
        }
        cut.into_iter()
            .map(|(kind, input)| Expired {
                kind,
                input,
                edge: !self.closed(input),
            })
            .collect()
    }
}

// Keyboard keys.

/// A physical key that may be a Morse key, by its W3C UI Events `code`
/// name. Only names in the fixed list ([`KeyName::all`]) can be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyName(&'static str);

/// Why a name cannot be a Morse key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyNameError {
    /// A known key that may not be chosen.
    Refused,
    /// Not a key name in the list.
    Unknown,
}

/// Every name that may be chosen (the sources spec's R17).
const NAMES: &[KeyName] = &[
    KeyName("KeyA"),
    KeyName("KeyB"),
    KeyName("KeyC"),
    KeyName("KeyD"),
    KeyName("KeyE"),
    KeyName("KeyF"),
    KeyName("KeyG"),
    KeyName("KeyH"),
    KeyName("KeyI"),
    KeyName("KeyJ"),
    KeyName("KeyK"),
    KeyName("KeyL"),
    KeyName("KeyM"),
    KeyName("KeyN"),
    KeyName("KeyO"),
    KeyName("KeyP"),
    KeyName("KeyQ"),
    KeyName("KeyR"),
    KeyName("KeyS"),
    KeyName("KeyT"),
    KeyName("KeyU"),
    KeyName("KeyV"),
    KeyName("KeyW"),
    KeyName("KeyX"),
    KeyName("KeyY"),
    KeyName("KeyZ"),
    KeyName("Digit0"),
    KeyName("Digit1"),
    KeyName("Digit2"),
    KeyName("Digit3"),
    KeyName("Digit4"),
    KeyName("Digit5"),
    KeyName("Digit6"),
    KeyName("Digit7"),
    KeyName("Digit8"),
    KeyName("Digit9"),
    KeyName("Backquote"),
    KeyName("Minus"),
    KeyName("Equal"),
    KeyName("BracketLeft"),
    KeyName("BracketRight"),
    KeyName("Backslash"),
    KeyName("Semicolon"),
    KeyName("Quote"),
    KeyName("Comma"),
    KeyName("Period"),
    KeyName("Slash"),
    KeyName("Space"),
    KeyName("Enter"),
    KeyName("Tab"),
    KeyName("Backspace"),
    KeyName("Delete"),
    KeyName("ArrowLeft"),
    KeyName("ArrowRight"),
    KeyName("ArrowUp"),
    KeyName("ArrowDown"),
    KeyName("Home"),
    KeyName("End"),
    KeyName("PageUp"),
    KeyName("PageDown"),
    KeyName("F1"),
    KeyName("F2"),
    KeyName("F3"),
    KeyName("F4"),
    KeyName("F5"),
    KeyName("F6"),
    KeyName("F7"),
    KeyName("F8"),
    KeyName("F9"),
    KeyName("F10"),
    KeyName("F11"),
    KeyName("F12"),
    KeyName("F13"),
    KeyName("F14"),
    KeyName("F15"),
    KeyName("F16"),
    KeyName("F17"),
    KeyName("F18"),
    KeyName("F19"),
    KeyName("F20"),
    KeyName("F21"),
    KeyName("F22"),
    KeyName("F23"),
    KeyName("F24"),
    KeyName("ControlLeft"),
    KeyName("ControlRight"),
];

/// Known keys that may not be chosen (the sources spec's R19): the way
/// out of a prompt, typing's Shift, the system's keys, and the keys
/// screen readers and lock states use. Every number pad key too.
const REFUSED: &[&str] = &[
    "Escape",
    "ShiftLeft",
    "ShiftRight",
    "AltLeft",
    "AltRight",
    "MetaLeft",
    "MetaRight",
    "ContextMenu",
    "Insert",
    "CapsLock",
    "NumLock",
    "ScrollLock",
];

impl KeyName {
    /// Left Control.
    pub const CONTROL_LEFT: KeyName = KeyName("ControlLeft");
    /// Right Control.
    pub const CONTROL_RIGHT: KeyName = KeyName("ControlRight");
    /// The left bracket key.
    pub const BRACKET_LEFT: KeyName = KeyName("BracketLeft");
    /// The right bracket key.
    pub const BRACKET_RIGHT: KeyName = KeyName("BracketRight");

    /// The key named `name`, in any letter case, spaces around it
    /// ignored.
    pub fn parse(name: &str) -> Result<KeyName, KeyNameError> {
        let name = name.trim();
        if let Some(k) = NAMES.iter().find(|k| k.0.eq_ignore_ascii_case(name)) {
            return Ok(*k);
        }
        let numpad = name
            .get(..6)
            .is_some_and(|p| p.eq_ignore_ascii_case("numpad"));
        if numpad || REFUSED.iter().any(|r| r.eq_ignore_ascii_case(name)) {
            Err(KeyNameError::Refused)
        } else {
            Err(KeyNameError::Unknown)
        }
    }

    /// The name, as the W3C list writes it.
    pub fn as_str(self) -> &'static str {
        self.0
    }

    /// True for Left and Right Control.
    pub fn is_control(self) -> bool {
        self == KeyName::CONTROL_LEFT || self == KeyName::CONTROL_RIGHT
    }

    /// Every name that may be chosen (tests, the settings list).
    pub fn all() -> &'static [KeyName] {
        NAMES
    }
}

/// Which keys close which contact. The parallel of [`MidiMap`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyMap {
    /// The keys of the dit contact.
    pub dit: Vec<KeyName>,
    /// The keys of the dah contact.
    pub dah: Vec<KeyName>,
    /// The keys of a straight key.
    pub straight: Vec<KeyName>,
    /// Dit and dah swapped.
    pub swap: bool,
}

impl KeyMap {
    /// Left Control and the left bracket are the dit, Right Control and
    /// the right bracket the dah: the default.
    pub fn control_and_brackets(swap: bool) -> Self {
        KeyMap {
            dit: vec![KeyName::CONTROL_LEFT, KeyName::BRACKET_LEFT],
            dah: vec![KeyName::CONTROL_RIGHT, KeyName::BRACKET_RIGHT],
            straight: Vec::new(),
            swap,
        }
    }

    /// The two Control keys only.
    pub fn control(swap: bool) -> Self {
        KeyMap {
            dit: vec![KeyName::CONTROL_LEFT],
            dah: vec![KeyName::CONTROL_RIGHT],
            straight: Vec::new(),
            swap,
        }
    }

    /// The two bracket keys only.
    pub fn brackets(swap: bool) -> Self {
        KeyMap {
            dit: vec![KeyName::BRACKET_LEFT],
            dah: vec![KeyName::BRACKET_RIGHT],
            straight: Vec::new(),
            swap,
        }
    }

    /// The contact `key` closes: the first of dit, dah, straight that
    /// names it, with dit and dah swapped when `swap` is set.
    pub fn contact(&self, key: KeyName) -> Option<Input> {
        let input = if self.dit.contains(&key) {
            Input::Dit
        } else if self.dah.contains(&key) {
            Input::Dah
        } else if self.straight.contains(&key) {
            Input::Straight
        } else {
            return None;
        };
        Some(swapped(input, self.swap))
    }

    /// Keys named for more than one contact, each once.
    pub fn shared(&self) -> Vec<KeyName> {
        let mut out = Vec::new();
        let lists = [&self.dit, &self.dah, &self.straight];
        for (i, list) in lists.iter().enumerate() {
            for k in list.iter() {
                let elsewhere = lists
                    .iter()
                    .enumerate()
                    .any(|(j, l)| j != i && l.contains(k));
                if elsewhere && !out.contains(k) {
                    out.push(*k);
                }
            }
        }
        out
    }

    /// True when some key of the map is a Control key.
    pub fn has_control(&self) -> bool {
        self.keys().any(KeyName::is_control)
    }

    /// True when no key closes any contact.
    pub fn is_empty(&self) -> bool {
        self.keys().next().is_none()
    }

    /// The map without the Control keys.
    #[must_use]
    pub fn without_control(&self) -> Self {
        let keep = |l: &Vec<KeyName>| l.iter().copied().filter(|k| !k.is_control()).collect();
        KeyMap {
            dit: keep(&self.dit),
            dah: keep(&self.dah),
            straight: keep(&self.straight),
            swap: self.swap,
        }
    }

    /// Every key of the map.
    pub fn keys(&self) -> impl Iterator<Item = KeyName> + '_ {
        self.dit
            .iter()
            .chain(&self.dah)
            .chain(&self.straight)
            .copied()
    }
}

/// Where a key event is in the key's travel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPhase {
    /// It went down.
    Press,
    /// The keyboard's repeat while it is held.
    Repeat,
    /// It came up.
    Release,
}

/// The modifiers a key event carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyMods {
    /// Alt.
    pub alt: bool,
    /// Control.
    pub control: bool,
    /// The Windows or Command key.
    pub meta: bool,
}

/// What to do with a key event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyVerdict {
    /// Not a Morse key: hand the event on.
    Pass,
    /// Not a Morse key: hand it on with its Control modifier cleared.
    PassWithoutControl,
    /// A Morse key: give the event to nothing else.
    Taken,
}

/// The keyboard as a Morse key: the sources spec's R21 to R26 and R56.
#[derive(Debug, Default)]
pub struct KeyAdapter {
    /// The live map; `None` when no key is a Morse key.
    map: Option<KeyMap>,
    /// The taken keys, in the order taken, each with the contact it
    /// holds, if any.
    taken: Vec<(KeyName, Option<Input>)>,
    /// The Control keys that are down and were handed on.
    passed_control: Vec<KeyName>,
}

impl KeyAdapter {
    /// An adapter with no key a Morse key.
    pub fn new() -> Self {
        Self::default()
    }

    /// `None`: no key is a Morse key. Taken keys stay taken, so their
    /// releases are still taken, and hold no contact any more.
    pub fn set_map(&mut self, map: Option<KeyMap>) {
        self.map = map.filter(|m| !m.is_empty());
        for t in &mut self.taken {
            t.1 = None;
        }
    }

    /// True while some key is a Morse key.
    pub fn live(&self) -> bool {
        self.map.is_some()
    }

    /// The live map.
    pub fn map(&self) -> Option<&KeyMap> {
        self.map.as_ref()
    }

    /// The contact `key` closes now, if it is a live Morse key.
    pub fn chosen(&self, key: KeyName) -> Option<Input> {
        self.map.as_ref()?.contact(key)
    }

    fn taken_index(&self, key: KeyName) -> Option<usize> {
        self.taken.iter().position(|(k, _)| *k == key)
    }

    /// A taken Control key is down.
    fn control_taken(&self) -> bool {
        self.taken.iter().any(|(k, _)| k.is_control())
    }

    /// The change that opens `input` when no taken key still holds it.
    fn open_if_free(&self, input: Option<Input>) -> Option<(Input, bool)> {
        let input = input?;
        let still = self.taken.iter().any(|(_, c)| *c == Some(input));
        (!still).then_some((input, false))
    }

    /// The verdict for an event that is not a Morse key: with its Control
    /// cleared while a taken Control key is down and no other is (R23).
    fn passed(&self, mods: KeyMods) -> KeyVerdict {
        if mods.control && self.control_taken() && self.passed_control.is_empty() {
            KeyVerdict::PassWithoutControl
        } else {
            KeyVerdict::Pass
        }
    }

    /// One key event. `key` is `None` for a key outside the list. The
    /// second value is the contact change for the keys source, if any.
    pub fn event(
        &mut self,
        key: Option<KeyName>,
        phase: KeyPhase,
        mods: KeyMods,
    ) -> (KeyVerdict, Option<(Input, bool)>) {
        let Some(key) = key else {
            return (self.passed(mods), None);
        };
        // A taken key: its repeats, a fresh press while taken, and its
        // release are all taken (R21, R24).
        if let Some(i) = self.taken_index(key) {
            if phase != KeyPhase::Release {
                return (KeyVerdict::Taken, None);
            }
            let (_, held) = self.taken.remove(i);
            return (KeyVerdict::Taken, self.open_if_free(held));
        }
        if phase == KeyPhase::Release {
            if let Some(i) = self.passed_control.iter().position(|k| *k == key) {
                self.passed_control.remove(i);
                return (KeyVerdict::Pass, None);
            }
            // While keying is on, the release of a chosen key is always
            // taken, held or not (R24).
            if self.chosen(key).is_some() {
                return (KeyVerdict::Taken, None);
            }
            return (self.passed(mods), None);
        }
        let Some(input) = self.chosen(key) else {
            if key.is_control() && phase == KeyPhase::Press && !self.passed_control.contains(&key) {
                self.passed_control.push(key);
                return (KeyVerdict::Pass, None);
            }
            return (self.passed(mods), None);
        };
        // A chosen key pressed as part of a shortcut is the shortcut
        // (R22): with Alt, the system key, or a Control key that is not
        // itself a held contact. Shift makes no difference.
        let other_control = self.passed_control.iter().any(|k| *k != key)
            || (mods.control && !key.is_control() && !self.control_taken());
        if mods.alt || mods.meta || other_control {
            if key.is_control() && !self.passed_control.contains(&key) {
                self.passed_control.push(key);
            }
            return (KeyVerdict::Pass, None);
        }
        match phase {
            KeyPhase::Press => {
                self.taken.push((key, Some(input)));
                (KeyVerdict::Taken, Some((input, true)))
            }
            // A repeat of a chosen key not taken (held since before
            // keying turned on, or through a loss of focus): taken, and
            // keys nothing until pressed afresh (R8, R21).
            _ => {
                self.taken.push((key, None));
                (KeyVerdict::Taken, None)
            }
        }
    }

    /// Right Alt went down (R56). When Left Control is a taken key: it
    /// stops being taken, its release is handed on, and the change that
    /// opens its contact is returned.
    pub fn alt_graph(&mut self) -> Option<(Input, bool)> {
        let i = self.taken_index(KeyName::CONTROL_LEFT)?;
        let (_, held) = self.taken.remove(i);
        self.passed_control.push(KeyName::CONTROL_LEFT);
        self.open_if_free(held)
    }

    /// Focus was lost: forget every taken key and every Control key.
    pub fn forget(&mut self) {
        self.taken.clear();
        self.passed_control.clear();
    }
}

// Mouse buttons.

/// A mouse button that may key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    /// The left button.
    Left,
    /// The right button.
    Right,
    /// The middle button.
    Middle,
}

impl MouseButton {
    fn slot(self) -> usize {
        match self {
            MouseButton::Left => 0,
            MouseButton::Right => 1,
            MouseButton::Middle => 2,
        }
    }
}

/// Left is the dit, right the dah, middle the straight key; `swap`
/// swaps left and right.
pub fn mouse_contact(button: MouseButton, swap: bool) -> Input {
    let input = match button {
        MouseButton::Left => Input::Dit,
        MouseButton::Right => Input::Dah,
        MouseButton::Middle => Input::Straight,
    };
    swapped(input, swap)
}

/// The mouse as a Morse key: the sources spec's R32 to R35 and R43.
#[derive(Debug, Default)]
pub struct MouseAdapter {
    /// `Some(swap)` while buttons key.
    on: Option<bool>,
    /// For each button, left, right, middle: taken, with the contact it
    /// holds, if any.
    taken: [Option<Option<Input>>; 3],
}

impl MouseAdapter {
    /// An adapter whose buttons do not key.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Some(swap)`: buttons key. `None`: they do not. Taken buttons stay
    /// taken and hold no contact any more.
    pub fn set_on(&mut self, on: Option<bool>) {
        self.on = on;
        for t in self.taken.iter_mut().flatten() {
            *t = None;
        }
    }

    /// True while buttons key.
    pub fn live(&self) -> bool {
        self.on.is_some()
    }

    /// `Some(swap)` while buttons key, as last given to
    /// [`set_on`](Self::set_on).
    pub fn on(&self) -> Option<bool> {
        self.on
    }

    /// Every taken button opens what it holds and stays taken.
    fn open_all(&mut self) -> Vec<(Input, bool)> {
        let mut out = Vec::new();
        for t in self.taken.iter_mut().flatten() {
            if let Some(c) = t.take() {
                out.push((c, false));
            }
        }
        out
    }

    /// A button went down or up. `None` with `down` false, or an up for a
    /// button that holds nothing: every mouse contact opens. The first
    /// value is true when the event is taken.
    pub fn button(
        &mut self,
        button: Option<MouseButton>,
        down: bool,
    ) -> (bool, Vec<(Input, bool)>) {
        let Some(b) = button else {
            if down || !self.live() {
                return (false, Vec::new());
            }
            return (true, self.open_all());
        };
        let s = b.slot();
        if down {
            // A button does not repeat: a down for a button that holds its
            // contact is a repeat of nothing and changes nothing; one for a
            // button whose up was missed is a fresh press.
            if matches!(self.taken[s], Some(Some(_))) {
                return (true, Vec::new());
            }
            let Some(swap) = self.on else {
                let taken = self.taken[s].is_some();
                return (taken, Vec::new());
            };
            let c = mouse_contact(b, swap);
            self.taken[s] = Some(Some(c));
            return (true, vec![(c, true)]);
        }
        match self.taken[s].take() {
            Some(Some(c)) => (true, vec![(c, false)]),
            Some(None) if !self.live() => (true, Vec::new()),
            Some(None) => (true, self.open_all()),
            None if self.live() => (true, self.open_all()),
            None => (false, Vec::new()),
        }
    }

    /// The buttons now down, in the order left, right, middle, from an
    /// event that carries them. Opens what is held by a button that is
    /// no longer down.
    pub fn seen(&mut self, down: [bool; 3]) -> Vec<(Input, bool)> {
        let mut out = Vec::new();
        for (s, is_down) in down.iter().enumerate() {
            if !is_down
                && let Some(held) = self.taken[s].take()
                && let Some(c) = held
            {
                out.push((c, false));
            }
        }
        out
    }

    /// Focus was lost: forget every taken button.
    pub fn forget(&mut self) {
        self.taken = [None; 3];
    }
}

// The judge of key releases.

/// Whether a frontend's key releases are real.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Releases {
    /// Not real, or none at all. The default: nothing is assumed.
    #[default]
    NotReal,
    /// No evidence yet either way.
    Unproven,
    /// Real.
    Real,
}

/// A release read sooner than this after its press came with it.
pub const PAIR_MS: f64 = 15.0;
/// Pairs, with no real release among them, that settle "not real".
pub const PAIRS_TO_REFUSE: u8 = 3;
/// After "not real", chosen keys stay taken until quiet this long.
pub const QUIET_MS: f64 = 1000.0;

/// What to do with a press that was held back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// It came with its own release: drop both.
    Pair,
    /// It is a real press: handle it, then the event read after it.
    Press,
}

/// Finds out from the events whether key releases are real (the sources
/// spec's R40). Pure: the caller gives the times and says what was
/// waiting.
#[derive(Debug)]
pub struct ReleaseJudge {
    verdict: Releases,
    pairs: u8,
    /// The press time of each chosen key held now.
    presses: Vec<(KeyName, f64)>,
    /// The press held back, waiting for the event behind it.
    held_back: Option<KeyName>,
    /// The latest time given.
    last_ms: f64,
    /// Since when the chosen keys have been quiet, after "not real";
    /// `None` once they were quiet long enough.
    quiet_from: Option<f64>,
}

impl ReleaseJudge {
    /// `start` is `Unproven` where release events can arrive, and
    /// `NotReal` where they cannot.
    pub fn new(start: Releases) -> Self {
        ReleaseJudge {
            verdict: start,
            pairs: 0,
            presses: Vec::new(),
            held_back: None,
            last_ms: 0.0,
            quiet_from: None,
        }
    }

    /// The verdict so far.
    pub fn verdict(&self) -> Releases {
        self.verdict
    }

    /// `at_ms`, or the latest time given when it is not a finite number.
    fn see(&mut self, at_ms: f64) -> f64 {
        if at_ms.is_finite() {
            self.last_ms = self.last_ms.max(at_ms);
            at_ms
        } else {
            self.last_ms
        }
    }

    /// One more pair: three with no proof settle "not real".
    fn pair(&mut self) {
        self.pairs = self.pairs.saturating_add(1);
        if self.verdict == Releases::Unproven && self.pairs >= PAIRS_TO_REFUSE {
            self.verdict = Releases::NotReal;
            self.quiet_from = Some(self.last_ms);
        }
    }

    /// A chosen key's press was read at `at_ms`. `followed`: another
    /// event was already waiting behind it. True: hold the press back
    /// until that event is read. Always false once the verdict is in.
    pub fn press(&mut self, key: KeyName, at_ms: f64, followed: bool) -> bool {
        let at_ms = self.see(at_ms);
        self.presses.retain(|(k, _)| *k != key);
        self.presses.push((key, at_ms));
        if self.verdict != Releases::Unproven || !followed {
            return false;
        }
        self.held_back = Some(key);
        true
    }

    /// The event read after a held-back press. `its_release`: it is the
    /// held key's own release.
    pub fn after_held(&mut self, its_release: bool) -> Held {
        let key = self.held_back.take();
        if its_release {
            if let Some(k) = key {
                self.presses.retain(|(p, _)| *p != k);
            }
            self.pair();
            Held::Pair
        } else {
            Held::Press
        }
    }

    /// A chosen key's release opened a held contact at `at_ms`.
    pub fn release(&mut self, key: KeyName, at_ms: f64) {
        let at_ms = self.see(at_ms);
        let Some(i) = self.presses.iter().position(|(k, _)| *k == key) else {
            return;
        };
        let (_, pressed) = self.presses.remove(i);
        if self.verdict != Releases::Unproven {
            return;
        }
        if at_ms - pressed < PAIR_MS {
            self.pair();
        } else {
            self.verdict = Releases::Real;
        }
    }

    /// An event from a chosen key was read at `at_ms` after the verdict
    /// "not real". True: swallow it; the quiet time starts again. False
    /// once the chosen keys have been quiet long enough.
    pub fn swallow(&mut self, at_ms: f64) -> bool {
        let at_ms = self.see(at_ms);
        if self.verdict != Releases::NotReal {
            return false;
        }
        let Some(from) = self.quiet_from else {
            return false;
        };
        if at_ms - from < QUIET_MS {
            self.quiet_from = Some(at_ms);
            true
        } else {
            self.quiet_from = None;
            false
        }
    }
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
