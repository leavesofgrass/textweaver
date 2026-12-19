//! "Set up a Morse key" and "Choose a Morse key input" (beta 7, plan task
//! 2.4; `beta7-spec-setup.md`).
//!
//! Both commands show a plain list of the app's own. The find list names
//! every press with its row; Enter acts on the row in focus and no other,
//! and every row that acts leads with what Enter does. The learn step
//! ("Dit and dah") learns the two sides of a key that is not mapped yet.
//! The chooser opens nothing and sets one thing at a time.
//!
//! While any of the three lists is open CW keying is off, and every way
//! out goes through [`App::cw_setup_end`], which puts keying back as it
//! was. Nothing is saved until Enter on a row that saves, and every save
//! is a call of `set_setting`. MIDI inputs come from the app's copy of the
//! list (crate::device_lists), read off this thread; setup's own listener
//! opens exactly the inputs it names (`MidiChoice::Only`), never an input
//! whose name says Bluetooth or that gave no answer, unless the user
//! presses Enter on its row.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use serde_json::Value;
use textweaver_cw::{Input, MidiMap};
use textweaver_keymap::ActionId;
use textweaver_lexicon::args;
use textweaver_store::{CW_MIDI_OFF, CwKeys, CwSettings};

use crate::app::{App, ListKind};
use crate::command::Effect;
use crate::cw_midi::{
    FailureKind, MidiChoice, MidiInputs, MidiListener, MidiPort, MidiStatus, WATCH_EVERY,
    is_known_adapter, saved_id,
};
use crate::cw_source::{
    KeyMods, KeyName, KeyPhase, KeyVerdict, MouseButton, QuietStart, Releases, Spawn, key_map,
};
use crate::device_lists::ListRead;
use crate::list_model::ListKey;

mod any_key;
mod tap_question;

/// The first listing of the MIDI inputs.
pub const LISTING_LIMIT: Duration = Duration::from_secs(10);
/// An input opened because the user pressed Enter on its row.
pub const TRY_LIMIT: Duration = Duration::from_secs(20);
/// Listening with nothing heard and no list key.
pub const LISTEN_LIMIT: Duration = Duration::from_secs(60);
/// The same contact from the same source is answered once in this time.
pub const REPEAT_QUIET: Duration = Duration::from_millis(150);

/// Which setup list is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetupList {
    Find,
    Learn,
    Choose,
}

/// What `App` keeps for setup: the open run, and the memory of R15.
#[derive(Debug, Default)]
pub(crate) struct SetupSlot {
    pub(crate) run: Option<Setup>,
    /// Saved identities of inputs that gave no answer in this run.
    pub(crate) no_answer: Vec<String>,
    /// Tests: how the keying thread is started on the restore.
    pub(crate) spawn: Option<Spawn>,
    /// Tests: a setting path whose save fails, and whether putting the
    /// earlier settings back fails too.
    pub(crate) fail_at: Option<(String, bool)>,
}

/// One source of a press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    /// A MIDI input, by identity, with the channel (1 to 16) and note.
    Midi {
        id: String,
        channel: u8,
        note: u8,
    },
    Key(KeyName),
    Mouse(MouseButton),
}

/// The state of one MIDI input's row (R10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowState {
    Listening,
    Opening,
    NotOpened,
    NoAnswer,
    WillNotOpen,
}

/// A row by its meaning, so the focus follows it when rows come and go.
#[derive(Clone, Debug, PartialEq, Eq)]
enum RowKey {
    Listen,
    /// A MIDI input of the find list, by its full identity.
    Midi(String),
    /// The saved choice, not connected.
    Absent,
    /// A row that stands for the MIDI inputs: reading, none, failed.
    MidiNote,
    Keys,
    Mouse,
    Automatic,
    List,
    Close,
    LearnDit,
    LearnDah,
    LearnSave,
    LearnAgain,
    LearnBack,
    Find,
    Off,
    /// A MIDI input of the chooser, by its full identity.
    Input(String),
    /// The keying speed, after a key was saved (beta 7, wave 4, B2): Left
    /// and Right change it.
    Speed,
    /// "Press any key" (beta 7, Part E): hears the next key of any kind.
    AnyKey,
    /// The tap question and its answers (beta 8, cw_setup::tap_question).
    TapAsk,
    TapCheck,
    TapYes,
    TapNo,
}

/// A note heard from a MIDI input: the channel, the note, and the contact
/// keying would close with it, if any (R22).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MidiHeard {
    pub(crate) channel: u8,
    pub(crate) note: u8,
    pub(crate) contact: Option<Input>,
}

/// What the learn step got for one side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Got {
    Note { channel: u8, note: u8 },
    Key(KeyName),
}

/// The one source the learn step listens to.
#[derive(Clone, Debug, PartialEq, Eq)]
enum LearnFrom {
    Midi { id: String, name: String },
    Keys,
}

#[derive(Debug)]
struct Learn {
    from: LearnFrom,
    dit: Option<Got>,
    dah: Option<Got>,
    /// "Check it for me" listening (beta 8).
    check: Option<tap_question::Checking>,
}

/// An input opened because the user pressed Enter on its row (R18).
#[derive(Debug)]
struct Try {
    id: String,
    started: Option<Instant>,
    slow_said: bool,
}

/// What the listener sends, tagged with its number (R21).
#[derive(Debug)]
enum News {
    Note {
        tag: u64,
        id: String,
        bytes: Vec<u8>,
        at: Instant,
    },
    Status {
        tag: u64,
        status: MidiStatus,
    },
}

/// One visit. `was_on` is set once, in `new`, and never again (R6).
pub(crate) struct Setup {
    was_on: bool,
    list: SetupList,
    /// The rows as last shown, by meaning.
    shown_keys: Vec<RowKey>,
    /// The focus setup last gave the list; another focus is the user's.
    shown_selected: usize,
    /// A row to focus at the next showing.
    focus_to: Option<RowKey>,
    /// The rows changed since they were last shown.
    dirty: bool,
    listener: Option<MidiListener>,
    inputs: Option<Arc<MidiInputs>>,
    tag: u64,
    news_tx: Sender<News>,
    news_rx: Receiver<News>,
    /// Full identities the listener opens now.
    open_set: Vec<String>,
    /// Full identities that said they listen.
    listening_ids: HashSet<String>,
    /// Full identities the user asked for, which answered.
    asked: HashSet<String>,
    /// Full identities the system refused, with its words.
    refused: HashMap<String, String>,
    /// Full identities the listener said left, until the copy agrees.
    left: HashSet<String>,
    /// The copy as last compared (R19).
    known: Option<Vec<MidiPort>>,
    trying: Option<Try>,
    /// The listener could not start, with the error (R21).
    listen_failed: Option<String>,
    /// The find list and the learn step listen (false after R29's 60
    /// seconds).
    listening: bool,
    opened_at: Option<Instant>,
    quiet_since: Option<Instant>,
    last_refresh: Option<Instant>,
    listing_told: bool,
    copy_failed_told: bool,
    ready_said: bool,
    /// The last answer, for REPEAT_QUIET.
    last_answer: Option<(Heard, Instant)>,
    first_heard: bool,
    user_moved: bool,
    heard_midi: HashMap<String, MidiHeard>,
    heard_key: Option<KeyName>,
    learn: Option<Learn>,
    learn_moved: bool,
    taken_keys: Vec<KeyName>,
    taken_buttons: Vec<MouseButton>,
    /// Lines saved in this visit (R7).
    saved: Vec<String>,
    saved_any: bool,
    /// "Press any key" (beta 7, Part E).
    any_key: any_key::AnyKey,
}

impl std::fmt::Debug for Setup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Setup")
            .field("was_on", &self.was_on)
            .field("list", &self.list)
            .finish_non_exhaustive()
    }
}

impl Setup {
    fn new(was_on: bool, list: SetupList, inputs: Option<Arc<MidiInputs>>) -> Self {
        let (news_tx, news_rx) = channel();
        Setup {
            was_on,
            list,
            shown_keys: Vec::new(),
            shown_selected: 0,
            focus_to: None,
            dirty: false,
            listener: None,
            inputs,
            tag: 0,
            news_tx,
            news_rx,
            open_set: Vec::new(),
            listening_ids: HashSet::new(),
            asked: HashSet::new(),
            refused: HashMap::new(),
            left: HashSet::new(),
            known: None,
            trying: None,
            listen_failed: None,
            listening: true,
            opened_at: None,
            quiet_since: None,
            last_refresh: None,
            listing_told: false,
            copy_failed_told: false,
            ready_said: false,
            last_answer: None,
            first_heard: false,
            user_moved: false,
            heard_midi: HashMap::new(),
            heard_key: None,
            learn: None,
            learn_moved: false,
            taken_keys: Vec::new(),
            taken_buttons: Vec::new(),
            saved: Vec::new(),
            saved_any: false,
            any_key: any_key::AnyKey::default(),
        }
    }
}

/// How a visit ended, for the closing words (R7).
struct Ended {
    was_on: bool,
    restart: Option<QuietStart>,
    saved: Vec<String>,
    saved_any: bool,
}

/// How the user left.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leave {
    /// Escape, Backspace or a close row, from this list.
    Closed(SetupList),
    /// The list was taken away from outside (R37).
    Outside,
}

/// True when `name` is suspect by name alone (R14).
pub(crate) fn suspect_name(name: &str) -> bool {
    name.to_lowercase().contains("bluetooth")
}

/// True for the keys of R24.
pub(crate) fn hearable(key: KeyName) -> bool {
    let s = key.as_str();
    (s.len() == 4 && s.starts_with("Key"))
        || (s.len() == 6 && s.starts_with("Digit"))
        || matches!(
            s,
            "Backquote"
                | "Minus"
                | "Equal"
                | "BracketLeft"
                | "BracketRight"
                | "Backslash"
                | "Semicolon"
                | "Quote"
                | "Comma"
                | "Period"
                | "Slash"
                | "Space"
        )
}

/// A MIDI message as setup hears it (R22): only a note on with velocity
/// above 0, named with the contact `map` gives it.
pub(crate) fn hear_midi(bytes: &[u8], map: &MidiMap) -> Option<MidiHeard> {
    let (&status, rest) = bytes.split_first()?;
    let (&note, rest) = rest.split_first()?;
    let velocity = rest.first().copied().unwrap_or(0);
    if status & 0xF0 != 0x90 || velocity == 0 {
        return None;
    }
    let contact = map.contact(bytes).map(|(input, _)| input);
    Some(MidiHeard {
        channel: (status & 0x0F) + 1,
        note,
        contact,
    })
}

/// The message id that names a contact.
fn contact_word(input: Input) -> &'static str {
    match input {
        Input::Dit => "cw-setup-what-dit",
        Input::Dah => "cw-setup-what-dah",
        Input::Straight => "cw-setup-what-straight",
    }
}

/// The message id that names a mouse button.
fn button_word(b: MouseButton) -> &'static str {
    match b {
        MouseButton::Left => "cw-setup-button-left",
        MouseButton::Right => "cw-setup-button-right",
        MouseButton::Middle => "cw-setup-button-middle",
    }
}

/// The words for a keys preset, as the settings row says them.
fn keys_word(keys: CwKeys) -> &'static str {
    match keys {
        CwKeys::ControlAndBrackets => "cw-keys-now-control-brackets",
        CwKeys::Control => "cw-keys-now-control",
        CwKeys::Brackets => "cw-keys-now-brackets",
        CwKeys::Custom => "cw-keys-now-custom",
        CwKeys::Off => "cw-source-now-off",
    }
}

/// The saved text of a keys preset.
fn keys_value(keys: CwKeys) -> &'static str {
    match keys {
        CwKeys::ControlAndBrackets => "control_and_brackets",
        CwKeys::Control => "control",
        CwKeys::Brackets => "brackets",
        CwKeys::Off => "off",
        CwKeys::Custom => "custom",
    }
}

/// The preset after `keys` (R47).
fn next_keys(keys: CwKeys) -> CwKeys {
    match keys {
        CwKeys::ControlAndBrackets => CwKeys::Control,
        CwKeys::Control => CwKeys::Brackets,
        CwKeys::Brackets => CwKeys::Off,
        CwKeys::Off | CwKeys::Custom => CwKeys::ControlAndBrackets,
    }
}

/// The MIDI notes and channel keying uses now.
fn midi_map(cw: &CwSettings) -> MidiMap {
    MidiMap {
        dit: cw.dit_note,
        dah: cw.dah_note,
        straight: cw.straight_note,
        channel: cw.midi_channel,
        swap: cw.swap_paddles,
    }
}

/// The saved MIDI choice, when an input is chosen.
fn chosen_id(cw: &CwSettings) -> Option<String> {
    let id = cw.midi_input.trim();
    (!id.is_empty() && !CwSettings::is_midi_off(id)).then(|| id.to_owned())
}

/// An input's name as it may be shown and said: each control character
/// (a line break, a tab) becomes a space, so a row stays one line on a
/// terminal or a Braille display; an empty name shows the identity.
fn shown_name(port: &MidiPort) -> String {
    let name: String = port
        .name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let name = name.trim();
    if name.is_empty() {
        port.id.chars().filter(|c| !c.is_control()).collect()
    } else {
        name.to_owned()
    }
}

/// A port with the name it is shown by ("NAME, k of n" for inputs of one
/// name).
struct PortRow {
    port: MidiPort,
    shown: String,
}

impl App {
    // ----- Reading the state ---------------------------------------------

    /// Keyboard keys are offered here (R8): the frontend declared them,
    /// with releases that are not known to be fake.
    fn setup_keys_offered(&self) -> bool {
        self.cw_input
            .frontend
            .is_some_and(|f| f.key_releases != Releases::NotReal)
    }

    /// The frontend said its key releases are not real (a terminal).
    fn setup_keys_not_real(&self) -> bool {
        self.cw_input
            .frontend
            .is_some_and(|f| f.key_releases == Releases::NotReal)
    }

    /// Mouse buttons are offered here (R8).
    fn setup_mouse_offered(&self) -> bool {
        self.cw_input.frontend.is_some_and(|f| f.mouse)
    }

    /// MIDI is offered here (R8): there are inputs to open, or a copy of
    /// their list is asked for.
    fn setup_midi_offered(&self) -> bool {
        let inputs = self.cw_setup.run.as_ref().map_or_else(
            || self.keying_midi_inputs().is_some(),
            |s| s.inputs.is_some(),
        );
        inputs || self.device_lists.midi.state(Instant::now()) != ListRead::NotAsked
    }

    /// A setup list is the list shown.
    fn setup_list_open(&self) -> bool {
        matches!(self.list, Some(ListKind::CwSetup(_))) && self.list_model.is_some()
    }

    /// A setup list is shown and has the keys: no prompt (the palette
    /// included) and no other list has replaced it. Setup takes no press
    /// otherwise, from that moment, not from the next tick (R37).
    fn setup_has_keys(&self) -> bool {
        self.setup_list_open() && !self.mode.is_prompt()
    }

    /// The inputs of the copy, less those the listener said left, sorted
    /// by name, each with the name it is shown by.
    fn setup_ports(&self) -> Vec<PortRow> {
        let left = self.cw_setup.run.as_ref().map(|s| &s.left);
        let mut ports: Vec<MidiPort> = self
            .device_lists
            .midi
            .items()
            .into_iter()
            .filter(|p| left.is_none_or(|l| !l.contains(&p.id)))
            .collect();
        ports.sort_by_key(|p| p.name.to_lowercase());
        let mut count: HashMap<String, usize> = HashMap::new();
        for p in &ports {
            *count.entry(p.name.clone()).or_default() += 1;
        }
        let mut seen: HashMap<String, usize> = HashMap::new();
        ports
            .into_iter()
            .map(|port| {
                let n = count.get(&port.name).copied().unwrap_or(1);
                let shown = if n > 1 {
                    let k = seen.entry(port.name.clone()).or_default();
                    *k += 1;
                    self.msg_args(
                        "cw-midi-choice-numbered",
                        &args!["name" => shown_name(&port), "n" => *k as i64, "count" => n as i64],
                    )
                } else {
                    shown_name(&port)
                };
                PortRow { port, shown }
            })
            .collect()
    }

    /// The saved choice's name when it is not in the copy.
    fn setup_absent_name(&self, ports: &[PortRow]) -> Option<String> {
        let cw = &self.settings.speech.cw;
        let id = chosen_id(cw)?;
        if ports.iter().any(|p| saved_id(&p.port.id) == id.as_str()) {
            return None;
        }
        let name = cw.midi_input_name.trim();
        Some(if name.is_empty() { id } else { name.to_owned() })
    }

    /// The state of one input's row (R10).
    fn setup_row_state(&self, id: &str) -> RowState {
        let Some(s) = self.cw_setup.run.as_ref() else {
            return RowState::NotOpened;
        };
        if s.refused.contains_key(id) {
            RowState::WillNotOpen
        } else if s.listening_ids.contains(id) && s.open_set.iter().any(|o| o == id) {
            RowState::Listening
        } else if s.open_set.iter().any(|o| o == id) {
            RowState::Opening
        } else if self
            .cw_setup
            .no_answer
            .iter()
            .any(|n| n == saved_id(id).as_ref())
        {
            RowState::NoAnswer
        } else {
            RowState::NotOpened
        }
    }

    /// The word for what a MIDI press was (R22).
    fn setup_midi_what(&self, h: MidiHeard) -> String {
        match h.contact {
            Some(c) => self.msg(contact_word(c)),
            None => self.msg_args("cw-setup-what-note", &args!["note" => h.note as i64]),
        }
    }

    /// The words for a learned side.
    fn setup_got_what(&self, g: Got) -> String {
        match g {
            Got::Note { note, .. } => {
                self.msg_args("cw-setup-what-note", &args!["note" => note as i64])
            }
            Got::Key(k) => self.key_said(k),
        }
    }

    /// A MIDI input's row in the find list (R10).
    fn setup_midi_label(&self, p: &PortRow) -> String {
        let name = p.shown.clone();
        let base = match self.setup_row_state(&p.port.id) {
            RowState::Listening => {
                let heard = self
                    .cw_setup
                    .run
                    .as_ref()
                    .and_then(|s| s.heard_midi.get(&p.port.id).copied());
                match heard {
                    None => self.msg_args("cw-setup-row-uses", &args!["name" => name]),
                    Some(h) if h.contact.is_some() => self.msg_args(
                        "cw-setup-row-uses-heard",
                        &args!["what" => self.setup_midi_what(h), "name" => name],
                    ),
                    Some(h) => self.msg_args(
                        "cw-setup-row-learns",
                        &args!["what" => self.setup_midi_what(h), "name" => name],
                    ),
                }
            }
            RowState::Opening => self.msg_args("cw-setup-row-opening", &args!["name" => name]),
            RowState::NotOpened => self.msg_args("cw-setup-row-tries", &args!["name" => name]),
            RowState::NoAnswer => self.msg_args("cw-setup-row-tries-again", &args!["name" => name]),
            RowState::WillNotOpen => self.msg_args("cw-setup-row-will-not", &args!["name" => name]),
        };
        let chosen =
            chosen_id(&self.settings.speech.cw).is_some_and(|c| c == saved_id(&p.port.id).as_ref());
        if chosen {
            self.msg_args("cw-setup-row-chosen", &args!["row" => base])
        } else {
            base
        }
    }

    /// The row that stands for the MIDI inputs when there are none to
    /// list: `None` when the inputs are listed.
    fn setup_midi_placeholder(&self, chooser: bool, now: Instant) -> Option<String> {
        if !self.setup_midi_offered() {
            return Some(self.msg("cw-setup-row-midi-unavailable"));
        }
        if !chooser
            && self
                .cw_setup
                .run
                .as_ref()
                .is_some_and(|s| s.listen_failed.is_some())
        {
            return Some(self.msg("cw-setup-row-midi-failed"));
        }
        let copy = &self.device_lists.midi;
        if copy.has_list() {
            return None;
        }
        match copy.state(now) {
            ListRead::Failed(_) => Some(self.msg("cw-setup-row-midi-failed")),
            ListRead::NoAnswer if chooser => Some(self.msg("cw-setup-choose-late")),
            ListRead::Reading | ListRead::NotAsked if chooser => {
                Some(self.msg("cw-setup-choose-reading"))
            }
            _ if chooser => Some(self.msg("cw-setup-choose-late")),
            // In the find list, row 1 says it waits.
            _ => Some(String::new()),
        }
    }

    /// The copy has no list yet and its limit has not passed (R12).
    fn setup_waiting_for_list(&self, now: Instant) -> bool {
        if !self.setup_midi_offered() || self.device_lists.midi.has_list() {
            return false;
        }
        let late = self.cw_setup.run.as_ref().is_some_and(|s| {
            s.listing_told
                || s.opened_at
                    .is_some_and(|t| now.saturating_duration_since(t) >= LISTING_LIMIT)
        });
        !late
            && matches!(
                self.device_lists.midi.state(now),
                ListRead::Reading | ListRead::NotAsked
            )
    }

    /// The rows of the list open, by meaning, with their labels.
    fn setup_rows(&self, now: Instant) -> Vec<(RowKey, String)> {
        let Some(s) = self.cw_setup.run.as_ref() else {
            return Vec::new();
        };
        match s.list {
            SetupList::Find => self.setup_find_rows(now),
            SetupList::Learn => self.setup_learn_rows(),
            SetupList::Choose => self.setup_choose_rows(now),
        }
    }

    fn setup_find_rows(&self, now: Instant) -> Vec<(RowKey, String)> {
        let Some(s) = self.cw_setup.run.as_ref() else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        let first = if !s.listening {
            "cw-setup-row-again"
        } else if self.setup_waiting_for_list(now) {
            "cw-setup-row-wait"
        } else {
            "cw-setup-row-press"
        };
        rows.push((RowKey::Listen, self.msg(first)));
        match self.setup_midi_placeholder(false, now) {
            Some(p) if !p.is_empty() => rows.push((RowKey::MidiNote, p)),
            Some(_) => {}
            None => {
                let ports = self.setup_ports();
                let absent = self.setup_absent_name(&ports);
                let mut midi: Vec<(String, RowKey, String)> = ports
                    .iter()
                    .map(|p| {
                        (
                            p.port.name.to_lowercase(),
                            RowKey::Midi(p.port.id.clone()),
                            self.setup_midi_label(p),
                        )
                    })
                    .collect();
                if let Some(name) = absent {
                    let row =
                        self.msg_args("cw-setup-row-not-connected", &args!["name" => name.clone()]);
                    let row = self.msg_args("cw-setup-row-chosen", &args!["row" => row]);
                    midi.push((name.to_lowercase(), RowKey::Absent, row));
                    midi.sort_by(|a, b| a.0.cmp(&b.0));
                }
                if midi.is_empty() {
                    rows.push((RowKey::MidiNote, self.msg("cw-setup-row-midi-none")));
                }
                rows.extend(midi.into_iter().map(|(_, k, l)| (k, l)));
            }
        }
        let keys = if !self.setup_keys_offered() {
            self.msg("cw-setup-row-keys-unavailable")
        } else {
            match s.heard_key {
                None => self.msg_args(
                    "cw-setup-row-keys",
                    &args!["keys" => self.msg(keys_word(self.settings.speech.cw.keys_preset))],
                ),
                Some(k) if self.setup_key_mapped(k) => self.msg_args(
                    "cw-setup-row-keys-already",
                    &args!["key" => self.key_said(k)],
                ),
                Some(k) => {
                    self.msg_args("cw-setup-row-keys-learn", &args!["key" => self.key_said(k)])
                }
            }
        };
        rows.push((RowKey::Keys, keys));
        if self.setup_keys_offered() {
            rows.push(self.setup_any_key_row(false));
        }
        let mouse = if !self.setup_mouse_offered() {
            "cw-setup-row-mouse-unavailable"
        } else if self.settings.speech.cw.mouse_keying {
            "cw-setup-row-mouse-on"
        } else {
            "cw-setup-row-mouse-use"
        };
        rows.push((RowKey::Mouse, self.msg(mouse)));
        rows.push((RowKey::Automatic, self.msg("cw-setup-row-automatic")));
        rows.push((RowKey::List, self.msg("cw-setup-row-list")));
        if s.saved_any {
            let wpm = self.settings.speech.cw.keying_speed();
            rows.push((
                RowKey::Speed,
                self.msg_args("cw-setup-row-speed", &args!["wpm" => wpm]),
            ));
        }
        rows.push((RowKey::Close, self.msg("cw-setup-row-close")));
        rows
    }

    fn setup_learn_rows(&self) -> Vec<(RowKey, String)> {
        let Some(s) = self.cw_setup.run.as_ref() else {
            return Vec::new();
        };
        let Some(l) = s.learn.as_ref() else {
            return Vec::new();
        };
        let dit = if !s.listening {
            self.msg("cw-setup-row-again")
        } else {
            match l.dit {
                None => self.msg("cw-setup-learn-dit-wait"),
                Some(g) => self.msg_args(
                    "cw-setup-learn-dit",
                    &args!["what" => self.setup_got_what(g)],
                ),
            }
        };
        let dah = match (l.dit, l.dah) {
            (None, _) => self.msg("cw-setup-learn-dah-first"),
            (Some(_), None) => self.msg("cw-setup-learn-dah-wait"),
            (Some(_), Some(g)) => self.msg_args(
                "cw-setup-learn-dah",
                &args!["what" => self.setup_got_what(g)],
            ),
        };
        // Learning from MIDI saves the input too, so the row says so
        // before Enter.
        let save = match (l.dit, l.dah, &l.from) {
            (None, _, _) => self.msg("cw-setup-learn-save-none"),
            (Some(_), None, LearnFrom::Midi { name, .. }) => self.msg_args(
                "cw-setup-learn-save-straight-input",
                &args!["name" => name.clone()],
            ),
            (Some(_), Some(_), LearnFrom::Midi { name, .. }) => self.msg_args(
                "cw-setup-learn-save-both-input",
                &args!["name" => name.clone()],
            ),
            (Some(_), None, LearnFrom::Keys) => self.msg("cw-setup-learn-save-straight"),
            (Some(_), Some(_), LearnFrom::Keys) => self.msg("cw-setup-learn-save-both"),
        };
        let mut rows = vec![(RowKey::LearnDit, dit), (RowKey::LearnDah, dah)];
        // Any key for the side still to choose, when learning keys.
        if l.from == LearnFrom::Keys && l.dah.is_none() && self.setup_keys_offered() {
            rows.push(self.setup_any_key_row(l.dit.is_some()));
        }
        rows.push((RowKey::LearnSave, save));
        // The tap question, after the save row (beta 8).
        rows.extend(self.setup_tap_rows());
        rows.extend([
            (RowKey::LearnAgain, self.msg("cw-setup-learn-again")),
            (RowKey::LearnBack, self.msg("cw-setup-learn-back")),
            (RowKey::Close, self.msg("cw-setup-row-close")),
        ]);
        rows
    }

    fn setup_choose_rows(&self, now: Instant) -> Vec<(RowKey, String)> {
        let cw = &self.settings.speech.cw;
        let chosen = chosen_id(cw);
        let automatic = cw.midi_input.trim().is_empty();
        let off = CwSettings::is_midi_off(&cw.midi_input);
        let mut rows = vec![(RowKey::Find, self.msg("cw-setup-choose-find"))];
        let chosen_what =
            |what: String| self.msg_args("cw-setup-choose-chosen", &args!["what" => what]);
        rows.push((
            RowKey::Automatic,
            if automatic {
                chosen_what(self.msg("cw-setup-what-automatic"))
            } else {
                self.msg("cw-setup-row-automatic")
            },
        ));
        rows.push((
            RowKey::Off,
            if off {
                chosen_what(self.msg("cw-setup-what-off"))
            } else {
                self.msg("cw-setup-choose-off")
            },
        ));
        match self.setup_midi_placeholder(true, now) {
            Some(p) => rows.push((RowKey::MidiNote, p)),
            None => {
                let ports = self.setup_ports();
                let absent = self.setup_absent_name(&ports);
                let mut midi: Vec<(String, RowKey, String)> = ports
                    .iter()
                    .map(|p| {
                        let is_chosen = chosen.as_deref() == Some(saved_id(&p.port.id).as_ref());
                        let label = if is_chosen {
                            chosen_what(p.shown.clone())
                        } else {
                            self.msg_args(
                                "cw-setup-choose-input",
                                &args!["name" => p.shown.clone()],
                            )
                        };
                        (
                            p.port.name.to_lowercase(),
                            RowKey::Input(p.port.id.clone()),
                            label,
                        )
                    })
                    .collect();
                if let Some(name) = absent {
                    let label = self.msg_args(
                        "cw-setup-choose-chosen-absent",
                        &args!["name" => name.clone()],
                    );
                    midi.push((name.to_lowercase(), RowKey::Absent, label));
                    midi.sort_by(|a, b| a.0.cmp(&b.0));
                }
                if midi.is_empty() {
                    rows.push((RowKey::MidiNote, self.msg("cw-setup-row-midi-none")));
                }
                rows.extend(midi.into_iter().map(|(_, k, l)| (k, l)));
            }
        }
        let keys = if self.setup_keys_offered() {
            self.msg_args(
                "cw-setup-choose-keys",
                &args!["keys" => self.msg(keys_word(cw.keys_preset))],
            )
        } else {
            self.msg("cw-setup-row-keys-unavailable")
        };
        rows.push((RowKey::Keys, keys));
        let mouse = if !self.setup_mouse_offered() {
            "cw-setup-row-mouse-unavailable"
        } else if cw.mouse_keying {
            "cw-setup-choose-mouse-on"
        } else {
            "cw-setup-choose-mouse-off"
        };
        rows.push((RowKey::Mouse, self.msg(mouse)));
        rows.push((RowKey::Close, self.msg("cw-setup-row-close")));
        rows
    }

    /// The key is a Morse key now, with these settings and this frontend.
    fn setup_key_mapped(&self, k: KeyName) -> bool {
        key_map(&self.settings, self.cw_input.frontend())
            .map
            .is_some_and(|m| m.contact(k).is_some())
    }

    /// The title of a setup list.
    fn setup_title(&self, list: SetupList) -> String {
        self.msg(match list {
            SetupList::Find => "name-cw-setup-key",
            SetupList::Learn => "cw-setup-learn-title",
            SetupList::Choose => "name-cw-choose-input",
        })
    }

    // ----- Showing --------------------------------------------------------

    /// The rows again, with the focus on its row by meaning (R19). True
    /// when the focused row went, so the focus went to row 1.
    fn setup_layout(&mut self, now: Instant) -> (String, Vec<String>, usize, bool) {
        let rows = self.setup_rows(now);
        let selected = self.list_model.as_ref().map_or(0, |l| l.selected);
        let Some(s) = self.cw_setup.run.as_mut() else {
            return (String::new(), Vec::new(), 0, false);
        };
        let list = s.list;
        let keys: Vec<RowKey> = rows.iter().map(|r| r.0.clone()).collect();
        let want = s
            .focus_to
            .take()
            .or_else(|| s.shown_keys.get(selected).cloned());
        let (focus, lost) = match want {
            Some(k) => match keys.iter().position(|r| *r == k) {
                Some(i) => (i, false),
                None => (0, !s.shown_keys.is_empty()),
            },
            None => (0, false),
        };
        s.shown_keys = keys;
        s.shown_selected = focus;
        s.dirty = false;
        let items = rows.into_iter().map(|r| r.1).collect();
        (self.setup_title(list), items, focus, lost)
    }

    /// Shows the list open, the focus on its row by meaning. `quiet`: the
    /// change was said already.
    fn setup_show(&mut self, now: Instant, quiet: bool) -> Vec<Effect> {
        let Some(list) = self.cw_setup.run.as_ref().map(|s| s.list) else {
            return vec![Effect::Redraw];
        };
        let (title, items, focus, lost) = self.setup_layout(now);
        self.list = Some(ListKind::CwSetup(list));
        self.pending_list_focus = Some(focus);
        self.list_reshow_quiet = quiet && !lost;
        vec![Effect::ShowList { title, items }, Effect::Redraw]
    }

    /// The rows changed where no effect can be returned: the list model
    /// follows at once, and the next tick shows the list again quietly.
    fn setup_patch(&mut self) {
        let now = Instant::now();
        let open = self.setup_list_open();
        let (title, items, focus, lost) = self.setup_layout(now);
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.dirty = true;
        }
        if open
            && let Some(l) = self.list_model.as_mut()
            && l.title == title
        {
            l.items = items;
            l.selected = focus;
        }
        if lost {
            self.setup_say_focused();
        }
    }

    /// Says the focused row again.
    fn setup_say_focused(&mut self) {
        let text = self
            .list_model
            .as_ref()
            .and_then(|l| l.spoken_item_text(self.cat()));
        if let Some(t) = text {
            self.tell(&t);
        }
    }

    /// The user moved the focus since setup last set it (R28).
    fn setup_note_user_focus(&mut self) {
        let selected = self.list_model.as_ref().map(|l| l.selected);
        if let Some(s) = self.cw_setup.run.as_mut()
            && let Some(sel) = selected
            && sel != s.shown_selected
        {
            match s.list {
                SetupList::Learn => s.learn_moved = true,
                _ => s.user_moved = true,
            }
            s.shown_selected = sel;
        }
    }

    // ----- The commands ---------------------------------------------------

    /// The command "Set up a Morse key".
    pub(crate) fn cw_setup_key_command(&mut self) -> Vec<Effect> {
        self.setup_open(SetupList::Find)
    }

    /// The command "Choose a Morse key input".
    pub(crate) fn cw_choose_input_command(&mut self) -> Vec<Effect> {
        self.setup_open(SetupList::Choose)
    }

    /// The keying command while setup is open: keying stays paused.
    pub(crate) fn cw_setup_keying_paused(&mut self) -> Vec<Effect> {
        let msg = self.msg("cw-setup-paused");
        self.tell(&msg);
        vec![Effect::Redraw]
    }

    fn setup_open(&mut self, list: SetupList) -> Vec<Effect> {
        if self.cw_setup.run.is_some() {
            if self.setup_list_open() {
                // R4: not twice.
                self.setup_say_focused();
                return vec![Effect::Redraw];
            }
            self.setup_leave(Leave::Outside);
        }
        let was_on = self.cw_keying_active();
        if was_on {
            self.cw_keying_stop_quiet();
        }
        let inputs = self.keying_midi_inputs();
        let mut s = Setup::new(was_on, list, inputs);
        if list == SetupList::Choose {
            s.listening = false;
        }
        self.cw_setup.run = Some(s);
        self.refresh_device_lists();
        let now = Instant::now();
        self.setup_follow_copy(now, false);
        self.setup_restart_if_needed();
        if list == SetupList::Choose {
            self.setup_focus_chosen(now);
        }
        let intro = self.setup_intro(list);
        self.tell(&intro);
        self.setup_show(now, false)
    }

    /// The chooser's focus starts on the saved choice (R44).
    fn setup_focus_chosen(&mut self, now: Instant) {
        let cw = &self.settings.speech.cw;
        let want = if cw.midi_input.trim().is_empty() {
            RowKey::Automatic
        } else if CwSettings::is_midi_off(&cw.midi_input) {
            RowKey::Off
        } else {
            let id = chosen_id(cw).unwrap_or_default();
            let rows = self.setup_choose_rows(now);
            rows.iter()
                .find_map(|(k, _)| match k {
                    RowKey::Input(p) if saved_id(p) == id.as_str() => Some(k.clone()),
                    RowKey::Absent => Some(k.clone()),
                    _ => None,
                })
                .unwrap_or(RowKey::Find)
        };
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.focus_to = Some(want);
        }
    }

    /// The opening words of a list (R11, R44, R38).
    fn setup_intro(&self, list: SetupList) -> String {
        let was_on = self.cw_setup.run.as_ref().is_some_and(|s| s.was_on);
        let mut parts = Vec::new();
        match list {
            SetupList::Find => {
                let offered = [
                    (
                        self.setup_midi_offered(),
                        "cw-setup-way-midi",
                        "cw-setup-row-midi-unavailable",
                    ),
                    (
                        self.setup_keys_offered(),
                        "cw-setup-way-keys",
                        "cw-setup-row-keys-unavailable",
                    ),
                    (
                        self.setup_mouse_offered(),
                        "cw-setup-way-mouse",
                        "cw-setup-row-mouse-unavailable",
                    ),
                ];
                let ways: Vec<String> = offered
                    .iter()
                    .filter(|w| w.0)
                    .map(|w| self.msg(w.1))
                    .collect();
                if ways.is_empty() {
                    parts.push(self.msg("cw-setup-intro-none"));
                } else {
                    parts.push(self.msg_args("cw-setup-intro", &args!["ways" => ways.join(", ")]));
                }
                for w in offered.iter().filter(|w| !w.0) {
                    parts.push(format!("{}.", self.msg(w.2)));
                }
            }
            SetupList::Choose => parts.push(self.msg("cw-setup-choose-intro")),
            SetupList::Learn => {
                let from = self
                    .cw_setup
                    .run
                    .as_ref()
                    .and_then(|s| s.learn.as_ref().map(|l| l.from.clone()));
                parts.push(match from {
                    Some(LearnFrom::Midi { name, .. }) => {
                        self.msg_args("cw-setup-learn-intro-midi", &args!["name" => name])
                    }
                    _ => self.msg("cw-setup-learn-intro-keys"),
                });
            }
        }
        if was_on && list != SetupList::Learn {
            parts.push(self.msg("cw-setup-paused"));
        }
        parts.join(" ")
    }

    // ----- Leaving --------------------------------------------------------

    /// Tests: the spawn used when setup restores keying.
    #[doc(hidden)]
    pub fn cw_setup_restore_with(&mut self, spawn: Spawn) {
        self.cw_setup.spawn = Some(spawn);
    }

    /// Tests: setup's save of the setting at `path` fails; when
    /// `undo_fails`, putting the earlier settings back fails too.
    #[doc(hidden)]
    pub fn cw_setup_fail_setting(&mut self, path: &str, undo_fails: bool) {
        self.cw_setup.fail_at = Some((path.to_owned(), undo_fails));
    }

    /// Ends setup with nothing said, for Morse code features turned off
    /// (crate::cw_features); keying is turned on again if it was on, and
    /// the caller stops it.
    pub(crate) fn cw_setup_drop(&mut self) {
        let _ = self.cw_setup_end();
    }

    /// The one way out (R6): drops the listener, releases the mouse, drops
    /// the state, and turns keying on again if and only if it was on.
    fn cw_setup_end(&mut self) -> Option<Ended> {
        let mut s = self.cw_setup.run.take()?;
        s.listener = None;
        if matches!(self.list, Some(ListKind::CwSetup(_))) {
            self.list = None;
            self.list_model = None;
        }
        let restart = if s.was_on {
            Some(match self.cw_setup.spawn {
                Some(spawn) => self.cw_keying_start_quiet_with(spawn),
                None => self.cw_keying_start_quiet(),
            })
        } else {
            None
        };
        Some(Ended {
            was_on: s.was_on,
            restart,
            saved: s.saved,
            saved_any: s.saved_any,
        })
    }

    /// Ends setup and says the closing words (R7), as one message.
    fn setup_leave(&mut self, how: Leave) {
        let Some(e) = self.cw_setup_end() else {
            return;
        };
        let restored = !matches!(e.restart, Some(QuietStart::Failed));
        let mut parts = Vec::new();
        if let Leave::Closed(list) = how {
            parts.push(self.msg(if list == SetupList::Choose {
                "cw-setup-choose-closed"
            } else {
                "cw-setup-closed"
            }));
            if e.saved_any {
                parts.extend(e.saved.iter().cloned());
                // The speed the key will key at (B2).
                let wpm = self.settings.speech.cw.keying_speed();
                parts.push(self.msg_args("cw-keying-speed", &args!["wpm" => wpm]));
            } else if restored {
                parts.push(self.msg("cw-setup-nothing-changed"));
            }
        }
        parts.push(self.setup_keying_line(&e));
        if e.saved_any && matches!(how, Leave::Closed(_)) {
            // The comfort check is the next step, named, not a row (D11).
            parts.push(self.msg("cw-setup-comfort-hint"));
        }
        let msg = parts.join(" ");
        self.tell(&msg);
    }

    /// Where keying is now (R7, item 3).
    fn setup_keying_line(&self, e: &Ended) -> String {
        match (e.was_on, e.restart) {
            (true, Some(QuietStart::Failed)) => self.msg("cw-setup-keying-lost"),
            (true, _) => self.msg("cw-setup-keying-on-again"),
            (false, _) => {
                if crate::help::main_chord(&self.keymap, ActionId::CwKeying).is_some() {
                    let key = self.key(ActionId::CwKeying);
                    self.msg_args("cw-setup-keying-off", &args!["key" => key])
                } else {
                    self.msg("cw-setup-keying-off-no-key")
                }
            }
        }
    }

    /// Escape in a setup list, after the app took the list away (R36).
    pub(crate) fn cw_setup_cancelled(&mut self, list: SetupList) {
        self.setup_leave(Leave::Closed(list));
    }

    // ----- Listening to MIDI ----------------------------------------------

    /// The full identities the listener should open now (R14, R16, R18).
    fn setup_wanted(&self) -> Vec<String> {
        let Some(s) = self.cw_setup.run.as_ref() else {
            return Vec::new();
        };
        if !s.listening || s.inputs.is_none() || s.listen_failed.is_some() {
            return Vec::new();
        }
        let ports = self.setup_ports();
        let mut want: Vec<String> = match s.list {
            SetupList::Choose => return Vec::new(),
            SetupList::Learn => match s.learn.as_ref().map(|l| &l.from) {
                // An input with twins is listened to with them, as in the
                // find list; notes from a twin are not learned.
                Some(LearnFrom::Midi { id, .. }) => {
                    let mut w = vec![id.clone()];
                    if id.starts_with("name#") {
                        w.extend(
                            ports
                                .iter()
                                .filter(|p| saved_id(&p.port.id) == saved_id(id))
                                .map(|p| p.port.id.clone()),
                        );
                    }
                    w
                }
                _ => return Vec::new(),
            },
            SetupList::Find => {
                if !self.device_lists.midi.has_list() {
                    return Vec::new();
                }
                let suspect = |p: &MidiPort| {
                    suspect_name(&p.name)
                        || self
                            .cw_setup
                            .no_answer
                            .iter()
                            .any(|n| n == saved_id(&p.id).as_ref())
                };
                let fine: Vec<&MidiPort> = ports
                    .iter()
                    .map(|p| &p.port)
                    .filter(|p| !suspect(p) && !s.refused.contains_key(&p.id))
                    .collect();
                let adapters: Vec<&MidiPort> = fine
                    .iter()
                    .copied()
                    .filter(|p| is_known_adapter(&p.name))
                    .collect();
                let base = if adapters.is_empty() { fine } else { adapters };
                let mut w: Vec<String> = base.into_iter().map(|p| p.id.clone()).collect();
                for p in &ports {
                    if s.asked.contains(&p.port.id) && !s.refused.contains_key(&p.port.id) {
                        w.push(p.port.id.clone());
                    }
                }
                if let Some(t) = &s.trying
                    && ports.iter().any(|p| p.port.id == t.id)
                {
                    w.push(t.id.clone());
                }
                // Twins (one name, no identity of their own) only all
                // together: the listener opens no twin alone.
                let twins_all_in = |id: &String| {
                    !id.starts_with("name#")
                        || ports
                            .iter()
                            .filter(|p| saved_id(&p.port.id) == saved_id(id))
                            .all(|p| w.contains(&p.port.id))
                };
                let keep: Vec<String> = w.iter().filter(|id| twins_all_in(id)).cloned().collect();
                keep
            }
        };
        want.sort();
        want.dedup();
        want
    }

    /// Starts the listener again when the inputs it should open changed
    /// (R21): the old one is dropped first, and its news is dropped by
    /// number.
    fn setup_restart_if_needed(&mut self) {
        let want = self.setup_wanted();
        let wake = self.wake.clone();
        let Some(s) = self.cw_setup.run.as_mut() else {
            return;
        };
        if want == s.open_set && (s.listener.is_some() != want.is_empty()) {
            return;
        }
        s.listener = None;
        s.tag += 1;
        s.listening_ids.retain(|id| want.contains(id));
        s.open_set.clone_from(&want);
        if want.is_empty() {
            return;
        }
        let Some(inputs) = s.inputs.clone() else {
            return;
        };
        // Full identities: `Only` opens exactly these and no twin of theirs.
        let ids: Vec<String> = want.clone();
        let tag = s.tag;
        let (to_notes, to_status) = (s.news_tx.clone(), s.news_tx.clone());
        let wake_status = wake.clone();
        let listened = inputs.listen(
            MidiChoice::Only(ids),
            move |e: &crate::cw_midi::MidiEvent<'_>| {
                let _ = to_notes.send(News::Note {
                    tag,
                    id: e.port.id.clone(),
                    bytes: e.bytes.to_vec(),
                    at: e.at,
                });
                wake.wake();
            },
            move |status| {
                let _ = to_status.send(News::Status { tag, status });
                wake_status.wake();
            },
        );
        match listened {
            Ok(l) => s.listener = Some(l),
            Err(e) => {
                log::warn!("CW setup: MIDI listening failed: {e}");
                s.listen_failed = Some(e.clone());
                s.open_set.clear();
                s.listening_ids.clear();
                let msg = format!(
                    "{} {}.",
                    self.msg("cw-setup-listen-failed"),
                    e.trim_end_matches('.')
                );
                self.warn(&msg);
                self.setup_patch();
            }
        }
    }

    /// Takes in the listener's waiting news (R20, R21).
    fn setup_news(&mut self) {
        let got: Vec<News> = self
            .cw_setup
            .run
            .as_ref()
            .map(|s| s.news_rx.try_iter().collect())
            .unwrap_or_default();
        for n in got {
            let live = self.cw_setup.run.as_ref().map(|s| s.tag);
            match n {
                News::Note { tag, id, bytes, at } if Some(tag) == live => {
                    let map = midi_map(&self.settings.speech.cw);
                    if let Some(h) = hear_midi(&bytes, &map) {
                        self.setup_heard_midi(&id, h, at);
                    }
                }
                News::Status { tag, status } if Some(tag) == live => self.setup_status(status),
                News::Note { .. } | News::Status { .. } => {
                    log::info!("CW setup: an ended listener's news, dropped");
                }
            }
        }
    }

    /// The name an input is shown by.
    fn setup_port_name(&self, id: &str) -> String {
        self.setup_ports()
            .into_iter()
            .find(|p| p.port.id == id)
            .map(|p| p.shown)
            .or_else(|| {
                self.device_lists
                    .midi
                    .items()
                    .into_iter()
                    .find(|p| p.id == id)
                    .map(|p| shown_name(&p))
            })
            .or_else(|| {
                // Gone from the copy: the name it had when last compared.
                let s = self.cw_setup.run.as_ref()?;
                let known = s.known.as_ref()?;
                known.iter().find(|p| p.id == id).map(shown_name)
            })
            .unwrap_or_else(|| id.to_owned())
    }

    /// One status of setup's own listener (R15, R17, R18, R19).
    fn setup_status(&mut self, status: MidiStatus) {
        let trying = self
            .cw_setup
            .run
            .as_ref()
            .and_then(|s| s.trying.as_ref().map(|t| t.id.clone()));
        match status {
            MidiStatus::Listening { port, .. } => {
                let saved = saved_id(&port.id).into_owned();
                self.cw_setup.no_answer.retain(|n| *n != saved);
                let name = self.setup_port_name(&port.id);
                if let Some(s) = self.cw_setup.run.as_mut() {
                    s.listening_ids.insert(port.id.clone());
                    s.ready_said = s.ready_said && trying.as_deref() != Some(&port.id);
                }
                if trying.as_deref() == Some(port.id.as_str()) {
                    if let Some(s) = self.cw_setup.run.as_mut() {
                        s.trying = None;
                        s.asked.insert(port.id.clone());
                    }
                    let msg = self.msg_args("cw-setup-try-listening", &args!["name" => name]);
                    self.tell(&msg);
                }
                self.setup_patch();
            }
            MidiStatus::Slow { port, .. } | MidiStatus::GaveUp { port, .. }
                if trying.as_deref() == Some(port.id.as_str()) =>
            {
                let first = self
                    .cw_setup
                    .run
                    .as_mut()
                    .and_then(|s| s.trying.as_mut())
                    .is_some_and(|t| !std::mem::replace(&mut t.slow_said, true));
                if first {
                    let name = self.setup_port_name(&port.id);
                    let msg = self.msg_args("cw-setup-still-opening", &args!["name" => name]);
                    self.tell(&msg);
                }
            }
            MidiStatus::Slow { port, .. }
            | MidiStatus::GaveUp {
                port,
                why:
                    crate::cw_midi::OpenFailure {
                        kind: FailureKind::NoAnswer,
                        ..
                    },
                ..
            } => {
                let open = self.cw_setup.run.as_ref().is_some_and(|s| {
                    s.open_set.contains(&port.id) && !s.listening_ids.contains(&port.id)
                });
                if !open {
                    return;
                }
                let saved = saved_id(&port.id).into_owned();
                if !self.cw_setup.no_answer.contains(&saved) {
                    self.cw_setup.no_answer.push(saved);
                }
                if let Some(s) = self.cw_setup.run.as_mut() {
                    s.asked.remove(&port.id);
                }
                let name = self.setup_port_name(&port.id);
                let msg = self.msg_args("cw-setup-no-answer", &args!["name" => name]);
                self.tell(&msg);
                self.setup_restart_if_needed();
                self.setup_patch();
            }
            MidiStatus::Retrying { port, why, .. } | MidiStatus::GaveUp { port, why, .. }
                if why.kind != FailureKind::Gone =>
            {
                self.setup_refused(&port.id, &why.text);
            }
            MidiStatus::Left { port, .. } => self.setup_departed(&port.id, true),
            _ => {}
        }
    }

    /// The system refused to open an input (R10, R18).
    fn setup_refused(&mut self, id: &str, why: &str) {
        let name = self.setup_port_name(id);
        if let Some(s) = self.cw_setup.run.as_mut() {
            if s.refused.contains_key(id) {
                return;
            }
            s.refused
                .insert(id.to_owned(), why.trim().trim_end_matches('.').to_owned());
            if s.trying.as_ref().is_some_and(|t| t.id == id) {
                s.trying = None;
            }
        }
        let msg = format!(
            "{} {}.",
            self.msg_args("cw-setup-will-not-open", &args!["name" => name]),
            why.trim().trim_end_matches('.')
        );
        self.tell(&msg);
        self.setup_restart_if_needed();
        self.setup_patch();
    }

    /// An input left (R19, R42). `by_listener`: its own `Left` status.
    fn setup_departed(&mut self, id: &str, by_listener: bool) {
        let name = self.setup_port_name(id);
        let learning_it = self.cw_setup.run.as_ref().is_some_and(|s| {
            s.list == SetupList::Learn
                && matches!(s.learn.as_ref().map(|l| &l.from), Some(LearnFrom::Midi { id: i, .. }) if i == id)
        });
        let Some(s) = self.cw_setup.run.as_mut() else {
            return;
        };
        if by_listener && !s.left.insert(id.to_owned()) {
            return;
        }
        s.listening_ids.remove(id);
        s.heard_midi.remove(id);
        s.asked.remove(id);
        if s.trying.as_ref().is_some_and(|t| t.id == id) {
            s.trying = None;
        }
        if let Some(k) = s.known.as_mut() {
            k.retain(|p| p.id != id);
        }
        let msg = self.msg_args("cw-setup-disconnected", &args!["name" => name]);
        self.tell(&msg);
        if learning_it {
            self.setup_back_to_find();
            return;
        }
        self.setup_restart_if_needed();
        self.setup_patch();
    }

    /// Compares the copy with the rows (R19, R46). `speak`: say what came
    /// and went.
    fn setup_follow_copy(&mut self, now: Instant, speak: bool) {
        if !self.device_lists.midi.has_list() {
            return;
        }
        let items = self.device_lists.midi.items();
        let Some(s) = self.cw_setup.run.as_mut() else {
            return;
        };
        s.left.retain(|id| items.iter().any(|p| p.id == *id));
        let Some(before) = s.known.replace(items.clone()) else {
            return;
        };
        let gone: Vec<MidiPort> = before
            .iter()
            .filter(|p| !items.iter().any(|q| q.id == p.id))
            .cloned()
            .collect();
        let came: Vec<MidiPort> = items
            .iter()
            .filter(|p| !before.iter().any(|q| q.id == p.id))
            .cloned()
            .collect();
        if gone.is_empty() && came.is_empty() {
            return;
        }
        for p in &gone {
            if let Some(s) = self.cw_setup.run.as_mut() {
                s.listening_ids.remove(&p.id);
                s.heard_midi.remove(&p.id);
                s.asked.remove(&p.id);
                if s.trying.as_ref().is_some_and(|t| t.id == p.id) {
                    s.trying = None;
                }
            }
            if speak {
                let msg = self.msg_args("cw-setup-disconnected", &args!["name" => p.name.clone()]);
                self.tell(&msg);
            }
        }
        let learning_gone = self.cw_setup.run.as_ref().is_some_and(|s| {
            s.list == SetupList::Learn
                && matches!(s.learn.as_ref().map(|l| &l.from),
                    Some(LearnFrom::Midi { id, .. }) if gone.iter().any(|p| p.id == *id))
        });
        if learning_gone {
            self.setup_back_to_find();
            return;
        }
        self.setup_restart_if_needed();
        self.setup_patch();
        if speak {
            let rows = self.setup_rows(now);
            for p in &came {
                let row = rows.iter().position(
                    |(k, _)| matches!(k, RowKey::Midi(i) | RowKey::Input(i) if *i == p.id),
                );
                if let Some(r) = row {
                    let name = self.setup_port_name(&p.id);
                    let msg = self.msg_args(
                        "cw-setup-connected",
                        &args!["row" => (r + 1) as i64, "count" => rows.len() as i64, "name" => name],
                    );
                    self.tell(&msg);
                }
            }
        }
    }

    /// Keying's listener reports a status: R15 reads it.
    pub(crate) fn cw_setup_note_status(&mut self, status: &MidiStatus) {
        match status {
            MidiStatus::Slow { port, .. }
            | MidiStatus::GaveUp {
                port,
                why:
                    crate::cw_midi::OpenFailure {
                        kind: FailureKind::NoAnswer,
                        ..
                    },
                ..
            } => {
                let saved = saved_id(&port.id).into_owned();
                if !self.cw_setup.no_answer.contains(&saved) {
                    self.cw_setup.no_answer.push(saved);
                }
            }
            MidiStatus::Listening { port, .. } => {
                let saved = saved_id(&port.id);
                self.cw_setup
                    .no_answer
                    .retain(|n| n.as_str() != saved.as_ref());
            }
            _ => {}
        }
    }

    // ----- The tick -------------------------------------------------------

    /// The waits, the copy and the listener's news (R12 to R21, R29, R37).
    pub(crate) fn cw_setup_tick(&mut self, now: Instant) -> Vec<Effect> {
        if self.cw_setup.run.is_none() {
            return Vec::new();
        }
        // R37: no trap.
        if !self.setup_list_open() {
            self.setup_leave(Leave::Outside);
            return vec![Effect::Redraw];
        }
        let refresh = self.cw_setup.run.as_mut().is_some_and(|s| {
            let due = s
                .last_refresh
                .is_none_or(|t| now.saturating_duration_since(t) >= WATCH_EVERY);
            if due {
                s.last_refresh = Some(now);
            }
            s.opened_at.get_or_insert(now);
            s.quiet_since.get_or_insert(now);
            if let Some(t) = s.trying.as_mut() {
                t.started.get_or_insert(now);
            }
            due
        });
        if refresh {
            self.refresh_device_lists();
        }
        self.setup_news();
        if self.cw_setup.run.is_none() {
            return vec![Effect::Redraw];
        }
        self.setup_follow_copy(now, true);
        self.setup_listing_waits(now);
        self.setup_restart_if_needed();
        self.setup_try_limit(now);
        self.setup_listen_limit(now);
        self.setup_ready(now);
        if self.cw_setup.run.as_ref().is_some_and(|s| s.dirty) {
            return self.setup_show(now, true);
        }
        Vec::new()
    }

    /// The first listing's limit, and a failed listing (R12, R29).
    fn setup_listing_waits(&mut self, now: Instant) {
        if !self.setup_midi_offered() || self.device_lists.midi.has_list() {
            return;
        }
        let state = self.device_lists.midi.state(now);
        let Some(s) = self.cw_setup.run.as_mut() else {
            return;
        };
        if let ListRead::Failed(e) = state {
            if !std::mem::replace(&mut s.copy_failed_told, true) {
                let msg = format!(
                    "{}. {}.",
                    self.msg("cw-setup-row-midi-failed"),
                    e.trim().trim_end_matches('.')
                );
                self.tell(&msg);
                self.setup_patch();
            }
            return;
        }
        let late = state == ListRead::NoAnswer
            || s.opened_at
                .is_some_and(|t| now.saturating_duration_since(t) >= LISTING_LIMIT);
        if late && !s.listing_told {
            s.listing_told = true;
            let msg = self.msg_args(
                "cw-setup-no-list",
                &args!["count" => LISTING_LIMIT.as_secs() as i64],
            );
            self.tell(&msg);
            self.setup_patch();
        }
    }

    /// A tried input that did not answer in 20 seconds (R18, R29).
    fn setup_try_limit(&mut self, now: Instant) {
        let over = self.cw_setup.run.as_ref().and_then(|s| {
            let t = s.trying.as_ref()?;
            let started = t.started?;
            (now.saturating_duration_since(started) >= TRY_LIMIT).then(|| t.id.clone())
        });
        let Some(id) = over else {
            return;
        };
        let name = self.setup_port_name(&id);
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.trying = None;
        }
        let saved = saved_id(&id).into_owned();
        if !self.cw_setup.no_answer.contains(&saved) {
            self.cw_setup.no_answer.push(saved);
        }
        let msg = self.msg_args(
            "cw-setup-try-no-answer",
            &args!["seconds" => TRY_LIMIT.as_secs() as i64, "name" => name],
        );
        self.tell(&msg);
        self.setup_restart_if_needed();
        self.setup_patch();
    }

    /// Nothing heard and no list key for 60 seconds (R29, R42).
    fn setup_listen_limit(&mut self, now: Instant) {
        let over = self.cw_setup.run.as_ref().is_some_and(|s| {
            s.listening
                && s.list != SetupList::Choose
                && s.quiet_since
                    .is_some_and(|t| now.saturating_duration_since(t) >= LISTEN_LIMIT)
        });
        if !over {
            return;
        }
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.listening = false;
            s.trying = None;
            s.taken_buttons.clear();
            s.focus_to = Some(match s.list {
                SetupList::Learn => RowKey::LearnDit,
                _ => RowKey::Listen,
            });
        }
        self.setup_restart_if_needed();
        let msg = self.msg_args(
            "cw-setup-silence",
            &args!["seconds" => LISTEN_LIMIT.as_secs() as i64],
        );
        self.tell(&msg);
        self.setup_patch();
    }

    /// "Ready", once, when the list is there and no open is under way (R30).
    fn setup_ready(&mut self, now: Instant) {
        let ready = self.cw_setup.run.as_ref().is_some_and(|s| {
            s.list == SetupList::Find
                && s.listening
                && !s.ready_said
                && s.trying.is_none()
                && s.open_set.iter().all(|id| s.listening_ids.contains(id))
        });
        if !ready || !self.setup_midi_offered() || self.setup_waiting_for_list(now) {
            return;
        }
        if self
            .cw_setup
            .run
            .as_ref()
            .is_some_and(|s| s.listen_failed.is_some())
        {
            return;
        }
        let ports = if self.device_lists.midi.has_list() {
            self.setup_ports()
        } else {
            Vec::new()
        };
        let unopened: Vec<String> = ports
            .iter()
            .filter(|p| {
                matches!(
                    self.setup_row_state(&p.port.id),
                    RowState::NotOpened | RowState::NoAnswer
                )
            })
            .map(|p| p.shown.clone())
            .collect();
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.ready_said = true;
        }
        let mut msg = self.msg("cw-setup-ready");
        match unopened.as_slice() {
            [] => {}
            [one] => {
                msg.push(' ');
                msg.push_str(
                    &self.msg_args("cw-setup-not-opened-one", &args!["name" => one.clone()]),
                );
            }
            many => {
                msg.push(' ');
                msg.push_str(&self.msg_args(
                    "cw-setup-not-opened-many",
                    &args!["count" => many.len() as i64],
                ));
            }
        }
        self.tell(&msg);
    }

    // ----- Presses --------------------------------------------------------

    /// The row of a source in the find list, and the row count.
    fn setup_row_of(&self, key: &RowKey) -> Option<(usize, usize)> {
        let s = self.cw_setup.run.as_ref()?;
        let i = s.shown_keys.iter().position(|k| k == key)?;
        Some((i, s.shown_keys.len()))
    }

    /// Takes the focus to `key` when the first source is heard and the
    /// user has not moved (R28). True when the focus is on it after.
    fn setup_first_focus(&mut self, key: &RowKey) -> bool {
        self.setup_note_user_focus();
        let selected = self.list_model.as_ref().map_or(0, |l| l.selected);
        let Some(s) = self.cw_setup.run.as_mut() else {
            return false;
        };
        let first = !std::mem::replace(&mut s.first_heard, true);
        if first && !s.user_moved {
            s.focus_to = Some(key.clone());
            return true;
        }
        s.shown_keys.get(selected) == Some(key)
    }

    /// The same contact from the same source within REPEAT_QUIET (R27).
    fn setup_repeat(&mut self, heard: &Heard, at: Instant) -> bool {
        let Some(s) = self.cw_setup.run.as_mut() else {
            return false;
        };
        s.quiet_since = None;
        let repeat = s
            .last_answer
            .as_ref()
            .is_some_and(|(h, t)| h == heard && at.saturating_duration_since(*t) < REPEAT_QUIET);
        s.last_answer = Some((heard.clone(), at));
        repeat
    }

    /// A note from a MIDI input (R22, R27, R38).
    fn setup_heard_midi(&mut self, id: &str, h: MidiHeard, at: Instant) {
        let list = self.cw_setup.run.as_ref().map(|s| s.list);
        let heard = Heard::Midi {
            id: id.to_owned(),
            channel: h.channel,
            note: h.note,
        };
        let repeat = self.setup_repeat(&heard, at);
        match list {
            Some(SetupList::Find) => {
                if let Some(s) = self.cw_setup.run.as_mut() {
                    s.heard_midi.insert(id.to_owned(), h);
                }
                let key = RowKey::Midi(id.to_owned());
                let on_row = self.setup_first_focus(&key);
                self.setup_patch();
                if repeat {
                    return;
                }
                let Some((row, count)) = self.setup_row_of(&key) else {
                    return;
                };
                let name = self.setup_port_name(id);
                let mut msg = self.msg_args(
                    "cw-setup-heard-midi",
                    &args![
                        "what" => self.setup_midi_what(h),
                        "row" => (row + 1) as i64,
                        "count" => count as i64,
                        "name" => name
                    ],
                );
                if on_row {
                    msg.push(' ');
                    msg.push_str(&self.msg(if h.contact.is_some() {
                        "cw-setup-enter-uses"
                    } else {
                        "cw-setup-enter-learns"
                    }));
                }
                self.tell(&msg);
            }
            Some(SetupList::Learn) => {
                let from_keys = self
                    .cw_setup
                    .run
                    .as_ref()
                    .and_then(|s| s.learn.as_ref())
                    .is_some_and(|l| l.from == LearnFrom::Keys);
                if from_keys {
                    // Learning keys: a note is not a keyboard key.
                    if !repeat {
                        let msg = self.msg("cw-setup-learn-other-keys");
                        self.tell(&msg);
                    }
                } else if !repeat {
                    let from_this = self
                        .cw_setup
                        .run
                        .as_ref()
                        .and_then(|s| s.learn.as_ref())
                        .is_some_and(
                            |l| matches!(&l.from, LearnFrom::Midi { id: l_id, .. } if l_id == id),
                        );
                    if from_this {
                        self.setup_learn_got(Got::Note {
                            channel: h.channel,
                            note: h.note,
                        });
                    } else {
                        let msg = self.msg("cw-setup-learn-other-midi");
                        self.tell(&msg);
                    }
                }
            }
            _ => {}
        }
    }

    /// A raw key event while setup listens. `Some(verdict)` when setup
    /// decides; `None` to go on as before (R23).
    pub(crate) fn cw_setup_key(
        &mut self,
        key: Option<KeyName>,
        phase: KeyPhase,
        mods: KeyMods,
        at: Instant,
    ) -> Option<KeyVerdict> {
        let s = self.cw_setup.run.as_ref()?;
        let k = key?;
        if phase != KeyPhase::Press {
            if !s.taken_keys.contains(&k) {
                return None;
            }
            if phase == KeyPhase::Release && self.setup_tap_checking() {
                let _ = self.setup_tap_check_event(k, false, at);
            }
            if phase == KeyPhase::Release
                && let Some(s) = self.cw_setup.run.as_mut()
            {
                s.taken_keys.retain(|t| *t != k);
            }
            return Some(KeyVerdict::Taken);
        }
        if !self.setup_has_keys() {
            return None;
        }
        let listens = s.listening
            && match s.list {
                SetupList::Find => true,
                SetupList::Learn => true,
                SetupList::Choose => false,
            };
        if !listens
            || !self.setup_keys_offered()
            || !hearable(k)
            || mods.alt
            || mods.control
            || mods.meta
        {
            return None;
        }
        if let Some(s) = self.cw_setup.run.as_mut()
            && !s.taken_keys.contains(&k)
        {
            s.taken_keys.push(k);
        }
        let list = self.cw_setup.run.as_ref().map(|s| s.list);
        let repeat = self.setup_repeat(&Heard::Key(k), at);
        match list {
            Some(SetupList::Find) => {
                if let Some(s) = self.cw_setup.run.as_mut() {
                    s.heard_key = Some(k);
                }
                let on_row = self.setup_first_focus(&RowKey::Keys);
                self.setup_patch();
                if !repeat && let Some((row, count)) = self.setup_row_of(&RowKey::Keys) {
                    let mut msg = self.msg_args(
                        "cw-setup-heard-key",
                        &args!["key" => self.key_said(k), "row" => (row + 1) as i64, "count" => count as i64],
                    );
                    if on_row && !self.setup_key_mapped(k) {
                        msg.push(' ');
                        msg.push_str(&self.msg("cw-setup-enter-learns"));
                    }
                    self.tell(&msg);
                }
            }
            Some(SetupList::Learn) => {
                let keys = self
                    .cw_setup
                    .run
                    .as_ref()
                    .and_then(|s| s.learn.as_ref())
                    .is_some_and(|l| l.from == LearnFrom::Keys);
                if !keys {
                    let msg = self.msg("cw-setup-learn-other-midi");
                    self.tell(&msg);
                } else if self.setup_tap_checking() {
                    // "Check it for me" hears the learned keys (beta 8).
                    let _ = self.setup_tap_check_event(k, true, at);
                } else if !repeat {
                    self.setup_learn_got(Got::Key(k));
                }
            }
            _ => {}
        }
        Some(KeyVerdict::Taken)
    }

    /// True while the find list wants the mouse (R26).
    pub(crate) fn cw_setup_wants_mouse(&self) -> bool {
        self.cw_setup
            .run
            .as_ref()
            .is_some_and(|s| s.list == SetupList::Find && s.listening)
            && self.setup_mouse_offered()
            && self.setup_has_keys()
    }

    /// A raw mouse button while the find list listens. `Some(taken)`.
    pub(crate) fn cw_setup_mouse(
        &mut self,
        button: Option<MouseButton>,
        down: bool,
        at: Instant,
    ) -> Option<bool> {
        let s = self.cw_setup.run.as_ref()?;
        if !down {
            let taken = button.is_some_and(|b| s.taken_buttons.contains(&b));
            if taken && let Some(s) = self.cw_setup.run.as_mut() {
                s.taken_buttons.retain(|t| Some(*t) != button);
                return Some(true);
            }
            return self.cw_setup_wants_mouse().then_some(true);
        }
        if !self.cw_setup_wants_mouse() {
            return None;
        }
        let Some(b) = button else {
            return Some(true);
        };
        if let Some(s) = self.cw_setup.run.as_mut()
            && !s.taken_buttons.contains(&b)
        {
            s.taken_buttons.push(b);
        }
        let repeat = self.setup_repeat(&Heard::Mouse(b), at);
        let on_row = self.setup_first_focus(&RowKey::Mouse);
        self.setup_patch();
        if !repeat && let Some((row, count)) = self.setup_row_of(&RowKey::Mouse) {
            let mut msg = self.msg_args(
                "cw-setup-heard-mouse",
                &args![
                    "button" => self.msg(button_word(b)),
                    "row" => (row + 1) as i64,
                    "count" => count as i64
                ],
            );
            if on_row && !self.settings.speech.cw.mouse_keying {
                msg.push(' ');
                msg.push_str(&self.msg("cw-setup-enter-uses"));
            }
            self.tell(&msg);
        }
        Some(true)
    }

    /// A key of a setup list, before the plain list sees it. `Some` when
    /// setup handled it (R25, R32); notes a moving key for R28 and R39.
    pub(crate) fn cw_setup_list_key(&mut self, key: ListKey) -> Option<Vec<Effect>> {
        let list = match self.list {
            Some(ListKind::CwSetup(l)) => l,
            _ => return None,
        };
        self.cw_setup.run.as_ref()?;
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.quiet_since = None;
        }
        match key {
            ListKey::Up
            | ListKey::Down
            | ListKey::Home
            | ListKey::End
            | ListKey::PageUp
            | ListKey::PageDown => {
                if let Some(s) = self.cw_setup.run.as_mut() {
                    match list {
                        SetupList::Learn => s.learn_moved = true,
                        _ => s.user_moved = true,
                    }
                }
                let effects = self.setup_plain_move(key);
                let selected = self.list_model.as_ref().map_or(0, |l| l.selected);
                if let Some(s) = self.cw_setup.run.as_mut() {
                    s.shown_selected = selected;
                }
                Some(effects)
            }
            ListKey::Char(_) => {
                let learn_midi = self
                    .cw_setup
                    .run
                    .as_ref()
                    .and_then(|s| s.learn.as_ref())
                    .is_some_and(|l| l.from != LearnFrom::Keys);
                let silent = list == SetupList::Choose || (list == SetupList::Learn && learn_midi);
                let listening = self.cw_setup.run.as_ref().is_some_and(|s| s.listening);
                // Said only where it is true (R25): where keys cannot key.
                // Where they can, a letter reached the list because setup
                // was not listening (say how to listen again), or because
                // it was not a press setup hears (AltGr, a repeat of a key
                // held before the list opened): nothing to say.
                let msg = if silent {
                    None
                } else if self.setup_keys_not_real() {
                    Some(self.msg("cw-keys-terminal-none"))
                } else if !self.setup_keys_offered() {
                    Some(self.msg("cw-setup-keys-cannot"))
                } else if !listening {
                    Some(self.msg("cw-setup-not-listening"))
                } else {
                    None
                };
                if let Some(msg) = msg {
                    self.tell(&msg);
                }
                Some(vec![Effect::Redraw])
            }
            ListKey::Left | ListKey::Right if self.setup_on_speed_row() => {
                // The row says its new value; the list stays where it is.
                let _ = self.cw_keying_speed_step(key == ListKey::Right);
                Some(self.setup_stay(Instant::now()))
            }
            ListKey::Delete | ListKey::Rename | ListKey::Left | ListKey::Right => {
                Some(vec![Effect::Redraw])
            }
            ListKey::Details => {
                let msg = self.msg(if list == SetupList::Learn {
                    "cw-setup-learn-how"
                } else {
                    "cw-setup-how"
                });
                self.tell(&msg);
                Some(vec![Effect::Redraw])
            }
            _ => None,
        }
    }

    /// The focus is on the keying speed's row.
    fn setup_on_speed_row(&self) -> bool {
        let selected = self.list_model.as_ref().map_or(0, |l| l.selected);
        self.cw_setup
            .run
            .as_ref()
            .and_then(|s| s.shown_keys.get(selected))
            == Some(&RowKey::Speed)
    }

    /// A moving key, as the plain list moves.
    fn setup_plain_move(&mut self, key: ListKey) -> Vec<Effect> {
        let delta: isize = match key {
            ListKey::Up => -1,
            ListKey::Down => 1,
            ListKey::PageUp => -(crate::list_model::LIST_PAGE as isize),
            ListKey::PageDown => crate::list_model::LIST_PAGE as isize,
            ListKey::Home => isize::MIN / 2,
            _ => isize::MAX / 2,
        };
        let moved = self.list_model.as_mut().is_some_and(|l| l.step(delta));
        let text = self
            .list_model
            .as_ref()
            .and_then(|l| l.spoken_item_text(self.cat()))
            .unwrap_or_default();
        if moved {
            self.announce(&text, textweaver_a11y::Priority::Assertive);
        } else {
            let edge = self.msg(if delta < 0 {
                "listmodel-top-of-list"
            } else {
                "listmodel-end-of-list"
            });
            self.announce(&edge, textweaver_a11y::Priority::Polite);
        }
        vec![Effect::Redraw]
    }

    // ----- Enter ----------------------------------------------------------

    /// Enter on row `n` of a setup list.
    pub(crate) fn cw_setup_choose(&mut self, list: SetupList, n: usize) -> Vec<Effect> {
        let now = Instant::now();
        if self.cw_setup.run.is_none() {
            return vec![Effect::Redraw];
        }
        // R28: the row the user chose, by its meaning, read before the
        // news can change the rows.
        let key = self
            .cw_setup
            .run
            .as_ref()
            .and_then(|s| s.shown_keys.get(n).cloned());
        // R20: then the listener's waiting news, so an input that left is
        // known. The news may rebuild the rows; Enter still acts on `key`,
        // and an input's row checks by identity that it is still here.
        self.setup_news();
        let same_list = self.cw_setup.run.as_ref().is_some_and(|s| s.list == list);
        if !same_list {
            // The news took this list away (its input left the learn
            // step): Enter acts on nothing.
            return if self.cw_setup.run.is_some() {
                self.setup_show(now, true)
            } else {
                vec![Effect::Redraw]
            };
        }
        let Some(key) = key else {
            return self.setup_show(now, true);
        };
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.quiet_since = None;
            // The focus stays on the chosen row where it moved to.
            s.shown_selected = s
                .shown_keys
                .iter()
                .position(|k| *k == key)
                .unwrap_or(n.min(s.shown_keys.len().saturating_sub(1)));
        }
        match list {
            SetupList::Find => self.setup_enter_find(key, now),
            SetupList::Learn => self.setup_enter_learn(key, now),
            SetupList::Choose => self.setup_enter_choose(key, now),
        }
    }

    /// Says `msg` and shows the list again, the focus kept.
    fn setup_say_stay(&mut self, msg: &str, now: Instant) -> Vec<Effect> {
        self.tell(msg);
        self.setup_stay(now)
    }

    /// Shows the list again, the focus kept on the row Enter was on.
    fn setup_stay(&mut self, now: Instant) -> Vec<Effect> {
        if let Some(s) = self.cw_setup.run.as_mut() {
            let sel = s.shown_selected;
            s.focus_to = s.shown_keys.get(sel).cloned();
        }
        self.setup_show(now, true)
    }

    /// R20: the input is in the copy at this press and did not leave.
    /// Says so and saves nothing when it is not.
    ///
    /// The copy is read once, and the port found in that one reading is
    /// what the save uses: the device-list thread may refresh the copy at
    /// any moment, so a second reading could lack it.
    fn setup_port_here(&mut self, id: &str) -> Option<MidiPort> {
        let left = self
            .cw_setup
            .run
            .as_ref()
            .is_some_and(|s| s.left.contains(id));
        let port = if left {
            None
        } else {
            self.device_lists
                .midi
                .items()
                .into_iter()
                .find(|p| p.id == id)
        };
        if port.is_none() {
            let name = self.setup_port_name(id);
            let msg = self.msg_args("cw-setup-gone", &args!["name" => name]);
            self.tell(&msg);
            if let Some(s) = self.cw_setup.run.as_mut() {
                s.left.insert(id.to_owned());
                s.listening_ids.remove(id);
                s.heard_midi.remove(id);
                if let Some(k) = s.known.as_mut() {
                    k.retain(|p| p.id != id);
                }
            }
            self.setup_restart_if_needed();
        }
        port
    }

    fn setup_enter_find(&mut self, key: RowKey, now: Instant) -> Vec<Effect> {
        match key {
            RowKey::Listen => {
                let listening = self.cw_setup.run.as_ref().is_some_and(|s| s.listening);
                if listening {
                    let msg = self.msg("cw-setup-how");
                    return self.setup_say_stay(&msg, now);
                }
                self.setup_listen_again();
                let msg = self.msg("cw-setup-row-press");
                self.setup_say_stay(&format!("{msg}."), now)
            }
            RowKey::Midi(id) => self.setup_enter_midi(&id, now),
            RowKey::AnyKey => self.setup_any_key_enter(now),
            RowKey::Absent => {
                let name = self
                    .setup_absent_name(&self.setup_ports())
                    .unwrap_or_default();
                let msg = self.msg_args("cw-setup-not-connected", &args!["name" => name]);
                self.setup_say_stay(&msg, now)
            }
            RowKey::MidiNote => {
                let label = self
                    .list_model
                    .as_ref()
                    .and_then(|l| l.current().map(str::to_owned))
                    .unwrap_or_default();
                self.setup_say_stay(&format!("{label}."), now)
            }
            RowKey::Keys => {
                if !self.setup_keys_offered() {
                    let msg = format!("{}.", self.msg("cw-setup-row-keys-unavailable"));
                    return self.setup_say_stay(&msg, now);
                }
                let heard = self.cw_setup.run.as_ref().and_then(|s| s.heard_key);
                match heard {
                    None => {
                        let msg = self.msg("cw-setup-keys-how");
                        self.setup_say_stay(&msg, now)
                    }
                    Some(k) if self.setup_key_mapped(k) => {
                        let words = self.msg(keys_word(self.settings.speech.cw.keys_preset));
                        let msg = self.msg_args("cw-setup-keys-set", &args!["keys" => words]);
                        self.setup_say_stay(&msg, now)
                    }
                    Some(k) => self.setup_start_learn(LearnFrom::Keys, Got::Key(k), now),
                }
            }
            RowKey::Mouse => {
                if !self.setup_mouse_offered() {
                    let msg = format!("{}.", self.msg("cw-setup-row-mouse-unavailable"));
                    return self.setup_say_stay(&msg, now);
                }
                if self.settings.speech.cw.mouse_keying {
                    let msg = self.msg("cw-setup-mouse-set");
                    return self.setup_say_stay(&msg, now);
                }
                let line = self.msg(if self.settings.speech.cw.swap_paddles {
                    "cw-setup-saved-mouse-swapped"
                } else {
                    "cw-setup-saved-mouse"
                });
                self.setup_save(
                    vec![("speech.cw.mouse_keying", Value::Bool(true))],
                    &line,
                    now,
                )
            }
            RowKey::Automatic => {
                let line = self.msg("cw-setup-saved-automatic");
                self.setup_save(vec![("speech.cw.midi_input", Value::from(""))], &line, now)
            }
            RowKey::List => self.setup_hand_over(SetupList::Choose, now),
            RowKey::Close => {
                self.setup_leave(Leave::Closed(SetupList::Find));
                vec![Effect::Redraw]
            }
            RowKey::Speed => {
                let msg = self.msg("cw-setup-speed-how");
                self.setup_say_stay(&msg, now)
            }
            _ => self.setup_stay(now),
        }
    }

    /// Enter on a MIDI input's row in the find list (R10, R18, R20).
    fn setup_enter_midi(&mut self, id: &str, now: Instant) -> Vec<Effect> {
        let Some(port) = self.setup_port_here(id) else {
            self.setup_patch();
            return self.setup_show(now, true);
        };
        let name = self.setup_port_name(id);
        match self.setup_row_state(id) {
            RowState::Listening => {
                let heard = self
                    .cw_setup
                    .run
                    .as_ref()
                    .and_then(|s| s.heard_midi.get(id).copied());
                match heard {
                    Some(h) if h.contact.is_none() => {
                        let port_name = self.setup_port_name(id);
                        self.setup_start_learn(
                            LearnFrom::Midi {
                                id: id.to_owned(),
                                name: port_name,
                            },
                            Got::Note {
                                channel: h.channel,
                                note: h.note,
                            },
                            now,
                        )
                    }
                    _ => {
                        let line = self.msg_args("cw-setup-saved-midi", &args!["name" => name]);
                        let calls = self.setup_input_calls(&port);
                        self.setup_save(calls, &line, now)
                    }
                }
            }
            RowState::Opening => {
                let msg = self.msg_args("cw-setup-still-opening", &args!["name" => name]);
                self.setup_say_stay(&msg, now)
            }
            RowState::NotOpened | RowState::NoAnswer if port.id.starts_with("name#") => {
                // A twin cannot be told from the other: neither is tried.
                let msg = self.msg_args("cw-setup-twins", &args!["name" => name]);
                self.setup_say_stay(&msg, now)
            }
            RowState::NotOpened | RowState::NoAnswer => {
                let busy = self
                    .cw_setup
                    .run
                    .as_ref()
                    .is_some_and(|s| s.trying.is_some());
                if busy {
                    let msg = self.msg("cw-setup-try-busy");
                    return self.setup_say_stay(&msg, now);
                }
                if let Some(s) = self.cw_setup.run.as_mut() {
                    s.trying = Some(Try {
                        id: id.to_owned(),
                        started: None,
                        slow_said: false,
                    });
                    s.ready_said = true;
                    s.listening = true;
                }
                let msg = self.msg_args(
                    "cw-setup-trying",
                    &args!["seconds" => TRY_LIMIT.as_secs() as i64, "name" => name],
                );
                self.tell(&msg);
                self.setup_restart_if_needed();
                self.setup_stay(now)
            }
            RowState::WillNotOpen => {
                let why = self
                    .cw_setup
                    .run
                    .as_ref()
                    .and_then(|s| s.refused.get(id).cloned())
                    .unwrap_or_default();
                let msg = format!(
                    "{} {why}.",
                    self.msg_args("cw-setup-will-not-open", &args!["name" => name])
                );
                self.setup_say_stay(&msg, now)
            }
        }
    }

    /// The calls that save an input as keying's (R33).
    fn setup_input_calls(&self, port: &MidiPort) -> Vec<(&'static str, Value)> {
        let mut calls = vec![(
            "speech.cw.midi_input",
            Value::from(saved_id(&port.id).into_owned()),
        )];
        // `set_setting` fills the name from the copy; it is set again only
        // when that did not give the input's name.
        calls.push(("speech.cw.midi_input_name", Value::from(port.name.clone())));
        calls
    }

    /// Runs a save's calls through `set_setting`, in order. On success
    /// returns what each call said. On a failure the error is said, every
    /// setting the calls touched is put back to what it was, and what
    /// happened is said: "Nothing was saved.", or each setting that could
    /// not be put back, by name. Then `None`, and the list stays.
    fn setup_apply(&mut self, calls: Vec<(&'static str, Value)>) -> Option<Vec<String>> {
        let calls: Vec<(&'static str, Value)> = calls
            .into_iter()
            .filter(|(path, value)| {
                // The name is set only when the input's save did not
                // already give it.
                *path != "speech.cw.midi_input_name"
                    || value.as_str() != Some(self.settings.speech.cw.midi_input_name.as_str())
            })
            .collect();
        // Every setting the calls may change, in the order to put back:
        // saving the input also fills its name.
        let mut paths: Vec<&'static str> = Vec::new();
        for (p, _) in &calls {
            if !paths.contains(p) {
                paths.push(p);
            }
            if *p == "speech.cw.midi_input" && !paths.contains(&"speech.cw.midi_input_name") {
                paths.push("speech.cw.midi_input_name");
            }
        }
        let before = self.setting_values(&paths);
        let fail_at = self.cw_setup.fail_at.clone();
        let mut said = Vec::new();
        let mut error = None;
        for (path, value) in calls {
            let r = match &fail_at {
                Some((p, _)) if p == path => Err(format!("Cannot save {path} (a test).")),
                _ => self.set_setting(path, value),
            };
            match r {
                Ok(s) => said.push(s),
                Err(e) => {
                    error = Some(e);
                    break;
                }
            }
        }
        let Some(error) = error else {
            return Some(said);
        };
        self.warn(&error);
        let undo_fails = fail_at.is_some_and(|(_, u)| u);
        let mut stayed = Vec::new();
        for (path, old) in paths.iter().zip(before) {
            if self.setting_value(path) == old {
                continue;
            }
            let put_back = if undo_fails {
                Err(String::new())
            } else {
                self.set_setting(path, old.clone().unwrap_or(Value::Null))
            };
            if put_back.is_err() || self.setting_value(path) != old {
                let label = self
                    .settings_schema()
                    .get(path)
                    .map_or_else(|| (*path).to_owned(), |s| s.label_in(self.cat()));
                stayed.push(label);
            }
        }
        if stayed.is_empty() {
            let msg = self.msg("cw-setup-saved-none");
            self.tell(&msg);
        } else {
            let msg = self.msg_args(
                "cw-setup-saved-stayed",
                &args!["settings" => stayed.join(", ")],
            );
            self.tell(&msg);
            if let Some(s) = self.cw_setup.run.as_mut() {
                s.saved.push(msg);
                s.saved_any = true;
            }
        }
        None
    }

    /// Runs a save's calls, says one saved line, and closes (R33, R34).
    /// On a failure the list stays and nothing stays changed that could
    /// be put back.
    fn setup_save(
        &mut self,
        calls: Vec<(&'static str, Value)>,
        saved_line: &str,
        now: Instant,
    ) -> Vec<Effect> {
        if self.setup_apply(calls).is_none() {
            self.setup_say_focused();
            return self.setup_stay(now);
        }
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.saved.push(saved_line.to_owned());
            s.saved_any = true;
        }
        let Some(e) = self.cw_setup_end() else {
            return vec![Effect::Redraw];
        };
        let msg = format!(
            "{} {} {}",
            saved_line,
            self.setup_keying_line(&e),
            self.msg("cw-setup-comfort-hint")
        );
        self.tell(&msg);
        vec![Effect::Redraw]
    }

    /// Enter: listen again (R31).
    fn setup_listen_again(&mut self) {
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.listening = true;
            s.quiet_since = None;
            s.ready_said = false;
            s.listen_failed = None;
        }
        self.setup_restart_if_needed();
    }

    /// Row 6 of the find list, row 1 of the chooser, and the learn step's
    /// way back (R49).
    fn setup_hand_over(&mut self, to: SetupList, now: Instant) -> Vec<Effect> {
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.list = to;
            s.learn = None;
            s.any_key = any_key::AnyKey::default();
            s.shown_keys.clear();
            s.focus_to = None;
            s.listening = to != SetupList::Choose;
            s.quiet_since = None;
            s.listen_failed = None;
            s.ready_said = false;
            s.first_heard = false;
            s.user_moved = false;
            s.heard_key = None;
            s.taken_buttons.clear();
        }
        self.setup_restart_if_needed();
        if to == SetupList::Choose {
            self.setup_focus_chosen(now);
        }
        let intro = self.setup_intro(to);
        self.tell(&intro);
        self.setup_show(now, false)
    }

    /// Back to the find list from the learn step.
    fn setup_back_to_find(&mut self) {
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.list = SetupList::Find;
            s.learn = None;
            s.shown_keys.clear();
            s.listening = true;
            s.quiet_since = None;
            s.ready_said = false;
        }
        self.setup_restart_if_needed();
        self.setup_patch();
    }

    // ----- The learn step -------------------------------------------------

    /// Opens the learn step with the press that opened it as the dit (R38).
    fn setup_start_learn(&mut self, from: LearnFrom, dit: Got, now: Instant) -> Vec<Effect> {
        if let Some(s) = self.cw_setup.run.as_mut() {
            s.list = SetupList::Learn;
            s.learn = Some(Learn {
                from,
                dit: Some(dit),
                dah: None,
                check: None,
            });
            s.learn_moved = false;
            s.listening = true;
            s.quiet_since = None;
            s.shown_keys.clear();
            s.focus_to = Some(RowKey::LearnDah);
        }
        self.setup_restart_if_needed();
        let intro = self.setup_intro(SetupList::Learn);
        self.tell(&intro);
        self.setup_show(now, false)
    }

    /// One side heard in the learn step (R39, R41).
    fn setup_learn_got(&mut self, got: Got) {
        let Some(s) = self.cw_setup.run.as_mut() else {
            return;
        };
        let moved = s.learn_moved;
        // A key offered on "press any key" was for the side now heard.
        s.any_key = any_key::AnyKey::default();
        let Some(l) = s.learn.as_mut() else {
            return;
        };
        let same = |a: Got, b: Got| match (a, b) {
            (Got::Note { note: x, .. }, Got::Note { note: y, .. }) => x == y,
            (a, b) => a == b,
        };
        let (msg_id, what, focus) = match (l.dit, l.dah) {
            (None, _) => {
                l.dit = Some(got);
                ("cw-setup-learn-dit-heard", got, RowKey::LearnDah)
            }
            (Some(d), None) if same(d, got) => ("cw-setup-learn-same", got, RowKey::LearnDah),
            (Some(_), None) => {
                l.dah = Some(got);
                ("cw-setup-learn-dah-heard", got, RowKey::LearnSave)
            }
            (Some(_), Some(d)) => ("cw-setup-learn-dah-heard", d, RowKey::LearnSave),
        };
        if !moved {
            s.focus_to = Some(focus);
        }
        let msg = self.msg_args(msg_id, &args!["what" => self.setup_got_what(what)]);
        self.tell(&msg);
        self.setup_note_user_focus();
        self.setup_patch();
    }

    fn setup_enter_learn(&mut self, key: RowKey, now: Instant) -> Vec<Effect> {
        let (dit, dah, from, listening) = match self.cw_setup.run.as_ref() {
            Some(s) => match s.learn.as_ref() {
                Some(l) => (l.dit, l.dah, l.from.clone(), s.listening),
                None => return self.setup_stay(now),
            },
            None => return vec![Effect::Redraw],
        };
        let how = |app: &mut App| {
            let msg = app.msg("cw-setup-learn-how");
            app.setup_say_stay(&msg, now)
        };
        match key {
            RowKey::LearnDit if !listening => {
                self.setup_listen_again();
                if let Some(s) = self.cw_setup.run.as_mut() {
                    s.focus_to = Some(RowKey::LearnDit);
                }
                let msg = self.msg("cw-setup-learn-how");
                self.tell(&msg);
                self.setup_show(now, true)
            }
            RowKey::LearnDah if dit.is_some() && dah.is_none() => {
                self.setup_learn_save(from, dit, None, false, now)
            }
            RowKey::LearnSave if dit.is_some() => self.setup_learn_save(from, dit, dah, false, now),
            RowKey::TapAsk | RowKey::TapCheck | RowKey::TapYes | RowKey::TapNo => {
                self.setup_tap_enter(key, now)
            }
            RowKey::LearnAgain => {
                if let Some(s) = self.cw_setup.run.as_mut() {
                    if let Some(l) = s.learn.as_mut() {
                        l.dit = None;
                        l.dah = None;
                        l.check = None;
                    }
                    s.any_key = any_key::AnyKey::default();
                    s.focus_to = Some(RowKey::LearnDit);
                    s.listening = true;
                    s.learn_moved = false;
                }
                self.setup_restart_if_needed();
                let msg = self.msg("cw-setup-learn-how");
                self.tell(&msg);
                self.setup_show(now, true)
            }
            RowKey::LearnBack => self.setup_hand_over(SetupList::Find, now),
            RowKey::AnyKey => self.setup_any_key_enter(now),
            RowKey::Close => {
                self.setup_leave(Leave::Closed(SetupList::Learn));
                vec![Effect::Redraw]
            }
            _ => how(self),
        }
    }

    /// Saves what the learn step heard (R33, R40, R43); keyboard keys as
    /// tap keys when `tap` (beta 8). A key that tapped before and is saved
    /// as held is set back to hold.
    fn setup_learn_save(
        &mut self,
        from: LearnFrom,
        dit: Option<Got>,
        dah: Option<Got>,
        tap: bool,
        now: Instant,
    ) -> Vec<Effect> {
        let swap = self.settings.speech.cw.swap_paddles;
        match from {
            LearnFrom::Midi { id, name } => {
                let Some(port) = self.setup_port_here(&id) else {
                    // R42: the input left; back to the inputs.
                    self.setup_back_to_find();
                    return self.setup_show(now, true);
                };
                // The input first: if a later call fails, keying is left
                // with the new input and its old notes, never the new
                // notes on the old input (and all is put back anyway).
                let mut calls = self.setup_input_calls(&port);
                let channel;
                let line = match (dit, dah) {
                    (
                        Some(Got::Note {
                            channel: c,
                            note: d,
                        }),
                        Some(Got::Note { note: a, .. }),
                    ) => {
                        channel = Some(c);
                        let (to_dit, to_dah) = if swap { (a, d) } else { (d, a) };
                        calls.push(("speech.cw.dit_note", Value::from(to_dit)));
                        calls.push(("speech.cw.dah_note", Value::from(to_dah)));
                        self.msg_args(
                            "cw-setup-saved-notes",
                            &args!["dit" => d as i64, "dah" => a as i64, "name" => name],
                        )
                    }
                    (Some(Got::Note { channel: c, note }), _) => {
                        channel = Some(c);
                        calls.push(("speech.cw.straight_note", Value::from(note)));
                        self.msg_args(
                            "cw-setup-saved-straight-note",
                            &args!["note" => note as i64, "name" => name],
                        )
                    }
                    _ => return self.setup_stay(now),
                };
                let saved_channel = self.settings.speech.cw.midi_channel;
                if let Some(c) = channel
                    && saved_channel != 0
                    && saved_channel != c
                {
                    calls.push(("speech.cw.midi_channel", Value::from(c)));
                }
                self.setup_save(calls, &line, now)
            }
            LearnFrom::Keys => {
                let key = |g: Option<Got>| match g {
                    Some(Got::Key(k)) => Some(k),
                    _ => None,
                };
                let (Some(d), a) = (key(dit), key(dah)) else {
                    return self.setup_stay(now);
                };
                let mut calls = Vec::new();
                let line = match a {
                    Some(a) => {
                        if d == KeyName::BRACKET_LEFT && a == KeyName::BRACKET_RIGHT && !swap {
                            calls.push(("speech.cw.keys_preset", Value::from("brackets")));
                        } else {
                            let (to_dit, to_dah) = if swap { (a, d) } else { (d, a) };
                            calls.push(("speech.cw.keys_dit", Value::from(to_dit.as_str())));
                            calls.push(("speech.cw.keys_dah", Value::from(to_dah.as_str())));
                            calls.push(("speech.cw.keys_straight", Value::from("")));
                            calls.push(("speech.cw.keys_preset", Value::from("custom")));
                        }
                        let cw = &self.settings.speech.cw;
                        let tapped = cw.keys_dit_action == textweaver_store::CwKeyAction::Tap
                            || cw.keys_dah_action == textweaver_store::CwKeyAction::Tap;
                        if tap || tapped {
                            let action = if tap { "tap" } else { "hold" };
                            calls.push(("speech.cw.keys_dit_action", Value::from(action)));
                            calls.push(("speech.cw.keys_dah_action", Value::from(action)));
                        }
                        self.msg_args(
                            if tap {
                                "cw-setup-saved-tap-keys"
                            } else {
                                "cw-setup-saved-keys"
                            },
                            &args!["dit" => self.key_said(d), "dah" => self.key_said(a)],
                        )
                    }
                    None => {
                        calls.push(("speech.cw.keys_dit", Value::from("")));
                        calls.push(("speech.cw.keys_dah", Value::from("")));
                        calls.push(("speech.cw.keys_straight", Value::from(d.as_str())));
                        calls.push(("speech.cw.keys_preset", Value::from("custom")));
                        self.msg_args(
                            "cw-setup-saved-straight-key",
                            &args!["key" => self.key_said(d)],
                        )
                    }
                };
                self.setup_save(calls, &line, now)
            }
        }
    }

    // ----- The chooser ----------------------------------------------------

    fn setup_enter_choose(&mut self, key: RowKey, now: Instant) -> Vec<Effect> {
        let cw = &self.settings.speech.cw;
        let already = || "cw-setup-already-chosen";
        match key {
            RowKey::Find => self.setup_hand_over(SetupList::Find, now),
            RowKey::Automatic if cw.midi_input.trim().is_empty() => {
                let msg = self.msg(already());
                self.setup_say_stay(&msg, now)
            }
            RowKey::Automatic => {
                self.setup_choose_set(vec![("speech.cw.midi_input", Value::from(""))], now)
            }
            RowKey::Off if CwSettings::is_midi_off(&cw.midi_input) => {
                let msg = self.msg(already());
                self.setup_say_stay(&msg, now)
            }
            RowKey::Off => self.setup_choose_set(
                vec![("speech.cw.midi_input", Value::from(CW_MIDI_OFF))],
                now,
            ),
            RowKey::Input(id) => {
                let chosen = chosen_id(cw).is_some_and(|c| c == saved_id(&id).as_ref());
                let Some(port) = self.setup_port_here(&id) else {
                    self.setup_patch();
                    return self.setup_show(now, true);
                };
                if chosen {
                    let msg = self.msg(already());
                    return self.setup_say_stay(&msg, now);
                }
                let calls = self.setup_input_calls(&port);
                self.setup_choose_set(calls, now)
            }
            RowKey::Absent => {
                let name = self
                    .setup_absent_name(&self.setup_ports())
                    .unwrap_or_default();
                let msg = self.msg_args("cw-setup-not-connected", &args!["name" => name]);
                self.setup_say_stay(&msg, now)
            }
            RowKey::MidiNote => {
                let label = self
                    .list_model
                    .as_ref()
                    .and_then(|l| l.current().map(str::to_owned))
                    .unwrap_or_default();
                self.setup_say_stay(&format!("{label}."), now)
            }
            RowKey::Keys => {
                if !self.setup_keys_offered() {
                    let msg = format!("{}.", self.msg("cw-setup-row-keys-unavailable"));
                    return self.setup_say_stay(&msg, now);
                }
                let from = cw.keys_preset;
                if from == CwKeys::Custom {
                    let msg = self.msg("cw-setup-custom-kept");
                    self.tell(&msg);
                }
                let to = keys_value(next_keys(from));
                self.setup_choose_set(vec![("speech.cw.keys_preset", Value::from(to))], now)
            }
            RowKey::Mouse => {
                if !self.setup_mouse_offered() {
                    let msg = format!("{}.", self.msg("cw-setup-row-mouse-unavailable"));
                    return self.setup_say_stay(&msg, now);
                }
                let on = !cw.mouse_keying;
                self.setup_choose_set(vec![("speech.cw.mouse_keying", Value::Bool(on))], now)
            }
            RowKey::Close => {
                self.setup_leave(Leave::Closed(SetupList::Choose));
                vec![Effect::Redraw]
            }
            _ => self.setup_stay(now),
        }
    }

    /// Enter in the chooser: one choice through `set_setting`, what it
    /// returned is said, and the list stays (R45).
    fn setup_choose_set(&mut self, calls: Vec<(&'static str, Value)>, now: Instant) -> Vec<Effect> {
        if let Some(replies) = self.setup_apply(calls) {
            let said: Vec<String> = replies
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .collect();
            if let Some(s) = self.cw_setup.run.as_mut() {
                s.saved.extend(said.iter().cloned());
                s.saved_any = true;
            }
            if !said.is_empty() {
                let msg = said.join(" ");
                self.tell(&msg);
            }
        }
        self.setup_stay(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bluetooth_in_any_case_is_suspect() {
        assert!(suspect_name(
            "Seaboard Block M MCQ8 Pro (Bluetooth MIDI IN)"
        ));
        assert!(suspect_name("my BLUETOOTH key"));
        assert!(!suspect_name("CTR2-MIDI"));
        assert!(!suspect_name("Volt 4"));
    }

    #[test]
    fn hearable_keys_are_the_printing_keys_and_space() {
        for name in [
            "KeyA",
            "KeyZ",
            "Digit0",
            "Digit9",
            "Backquote",
            "Minus",
            "Equal",
            "BracketLeft",
            "BracketRight",
            "Backslash",
            "Semicolon",
            "Quote",
            "Comma",
            "Period",
            "Slash",
            "Space",
        ] {
            let k = KeyName::parse(name).expect(name);
            assert!(hearable(k), "{name}");
        }
        for k in KeyName::all() {
            let s = k.as_str();
            let printing = s.starts_with("Key")
                || s.starts_with("Digit")
                || [
                    "Backquote",
                    "Minus",
                    "Equal",
                    "BracketLeft",
                    "BracketRight",
                    "Backslash",
                    "Semicolon",
                    "Quote",
                    "Comma",
                    "Period",
                    "Slash",
                    "Space",
                ]
                .contains(&s);
            assert_eq!(hearable(*k), printing, "{s}");
        }
        assert!(!hearable(KeyName::CONTROL_LEFT));
    }

    #[test]
    fn only_a_note_on_is_heard_and_named_as_keying_would() {
        let map = MidiMap::default();
        let dit = hear_midi(&[0x90, 20, 100], &map).unwrap();
        assert_eq!(
            (dit.channel, dit.note, dit.contact),
            (1, 20, Some(Input::Dit))
        );
        let other = hear_midi(&[0x93, 60, 1], &map).unwrap();
        assert_eq!((other.channel, other.note, other.contact), (4, 60, None));
        // Note off, a note on with velocity 0, a controller: nothing.
        assert_eq!(hear_midi(&[0x80, 20, 0], &map), None);
        assert_eq!(hear_midi(&[0x90, 20, 0], &map), None);
        assert_eq!(hear_midi(&[0xB0, 7, 64], &map), None);
        assert_eq!(hear_midi(&[0x90], &map), None);
        // With the paddles swapped, the dit note keys a dah.
        let swapped = MidiMap {
            swap: true,
            ..MidiMap::default()
        };
        assert_eq!(
            hear_midi(&[0x90, 20, 100], &swapped).unwrap().contact,
            Some(Input::Dah)
        );
    }

    #[test]
    fn the_keys_row_steps_through_the_presets() {
        assert_eq!(next_keys(CwKeys::ControlAndBrackets), CwKeys::Control);
        assert_eq!(next_keys(CwKeys::Control), CwKeys::Brackets);
        assert_eq!(next_keys(CwKeys::Brackets), CwKeys::Off);
        assert_eq!(next_keys(CwKeys::Off), CwKeys::ControlAndBrackets);
        assert_eq!(next_keys(CwKeys::Custom), CwKeys::ControlAndBrackets);
        assert_eq!(
            keys_value(CwKeys::ControlAndBrackets),
            "control_and_brackets"
        );
    }
}
