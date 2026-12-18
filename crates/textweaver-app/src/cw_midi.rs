//! MIDI inputs for Morse keying: the key adapters that send MIDI (the
//! N6ARA TinyMIDI, the CTR2 MIDI), shared by keying in the reader
//! (crate::cw_keying), the settings row that chooses one
//! (crate::device_lists), and `tw cw ports` and `tw cw monitor`.
//!
//! **What is listened to.** The owner may choose one input in Settings
//! (`[speech.cw] midi_input`, its identity, and `midi_input_name`, its
//! name). A chosen input is found by its identity first and its name
//! second ([`resolve`]); only it is opened. With nothing chosen, keying
//! listens to the known key adapters ([`is_known_adapter`]) and opens no
//! other input; with none present, to every input.
//!
//! **How.** An input is always opened by its identity, never by its place
//! in a list, on a thread of its own, since an open can block for minutes
//! (a paired Bluetooth device that is switched off). While a listener
//! lives, the inputs are listed again every two seconds on a helper
//! thread; an input that arrives is opened, one that leaves is closed and
//! said. Every open has 60 seconds, and the end of the limit is said. The
//! decisions are made by [`Watch`], which has no thread, clock or device;
//! [`MidiInputs`] carries them out and keeps one thread at most for each
//! input. Nothing here waits on the caller's thread, so turning keying
//! off never holds up the app. A new listener opens no input while one
//! an ended listener let go is still closing (a new choice, keying off
//! and on again): its opens wait, on its own threads, until those closes
//! are done, or for [`CLOSE_WAIT`] at most and then go ahead at the next
//! tick.
//!
//! **Time.** The driver's stamp sets a contact's time ([`StampClock`]),
//! never later than its arrival, never more than 15 milliseconds before
//! it, and never before the contact before it.
//!
//! **The system.** Through midir (the `cw-midi` feature, on in releases):
//! on Windows through its WinRT backend, the only Windows MIDI interface
//! that lists Bluetooth LE MIDI devices such as the TinyMIDI; ALSA on
//! Linux; CoreMIDI on macOS. [`StandIn`] replaces the system and the clock
//! in tests, so nothing here is tested with a device or real time.
//!
//! An identity may hold a device's serial number. It stays on this
//! computer: it is saved in the settings, written to the log, and printed
//! by `tw cw ports` and `tw cw monitor`.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use textweaver_lexicon::i18n::Arg;

/// How often the inputs are listed while a listener lives.
pub const WATCH_EVERY: Duration = Duration::from_secs(2);
/// An open with no answer by now is said to be slow, once.
pub const OPEN_SLOW: Duration = Duration::from_secs(4);
/// How long an input, or the list, is tried before keying gives up.
pub const OPEN_LIMIT: Duration = Duration::from_secs(60);
/// How long a new listener's open waits for the inputs an ended listener
/// let go to finish closing (or an abandoned open to return). Past it, the
/// open goes ahead at the next tick (every [`WATCH_EVERY`]), with the old
/// close still under way, and the log says so.
pub const CLOSE_WAIT: Duration = Duration::from_secs(1);
/// The most a driver's stamp may move a contact back from its arrival.
pub const MAX_BACKDATE: Duration = Duration::from_millis(15);

/// True when this build reads MIDI (the `cw-midi` feature).
pub const AVAILABLE: bool = cfg!(feature = "cw-midi");

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// One MIDI input as the system lists it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MidiPort {
    /// The system's own identity for it, or a made one (`name:NAME`, when
    /// the system gives none that can be used). Never empty.
    pub id: String,
    /// Its name as the system shows it.
    pub name: String,
}

/// The identity as it is saved and compared: `name#K:NAME` becomes
/// `name:NAME`; any other identity is unchanged.
pub fn saved_id(id: &str) -> Cow<'_, str> {
    if let Some(rest) = id.strip_prefix("name#")
        && let Some((k, name)) = rest.split_once(':')
        && !k.is_empty()
        && k.bytes().all(|b| b.is_ascii_digit())
    {
        return Cow::Owned(format!("name:{name}"));
    }
    Cow::Borrowed(id)
}

/// True for an identity textweaver made from a name. (Used by the real
/// system, built with `cw-midi`, and by the tests.)
#[cfg_attr(not(any(feature = "cw-midi", test)), allow(dead_code))]
fn is_made_id(id: &str) -> bool {
    id.starts_with("name:") || id.starts_with("name#")
}

/// The inputs as listed, `(identity, name)` in the system's order, with
/// an identity made for each one whose own is empty or shared: `name:NAME`,
/// or `name#K:NAME` when several such inputs share a name. The order is
/// kept.
#[cfg_attr(not(any(feature = "cw-midi", test)), allow(dead_code))]
fn assign_ids(raw: Vec<(String, String)>) -> Vec<MidiPort> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (id, _) in &raw {
        *seen.entry(id.trim().to_owned()).or_default() += 1;
    }
    let unusable = |id: &str| id.trim().is_empty() || seen.get(id.trim()).copied() > Some(1);
    let mut per_name: HashMap<&str, usize> = HashMap::new();
    for (id, name) in &raw {
        if unusable(id) {
            *per_name.entry(name.as_str()).or_default() += 1;
        }
    }
    let mut counted: HashMap<&str, usize> = HashMap::new();
    let mut out = Vec::with_capacity(raw.len());
    for (id, name) in &raw {
        let id = if unusable(id) {
            let k = counted.entry(name.as_str()).or_default();
            *k += 1;
            if per_name.get(name.as_str()).copied().unwrap_or(0) > 1 {
                format!("name#{k}:{name}")
            } else {
                format!("name:{name}")
            }
        } else {
            id.clone()
        };
        out.push(MidiPort {
            id,
            name: name.clone(),
        });
    }
    if out.iter().any(|p| is_made_id(&p.id)) {
        log::info!("MIDI: an input has no identity from the system; it is known by its name");
    }
    out
}

/// What a listener listens to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MidiChoice {
    /// Nothing chosen: the known key adapters when one is present,
    /// otherwise every input.
    Automatic,
    /// The chosen input: its saved identity and name.
    Chosen {
        /// The saved identity (or text typed for it).
        id: String,
        /// The saved name; empty when none was saved.
        name: String,
    },
    /// Every input (`tw cw monitor`).
    Every,
    /// The input with this identity, else the inputs whose name contains
    /// this text (`tw cw monitor --port`).
    Matching(String),
    /// Exactly these inputs, by full identity (or a saved one naming a
    /// single input), and no other. Inputs of one name with no identity of
    /// their own are opened only when every one of them is named. Setup's.
    Only(Vec<String>),
}

/// Why an input is listened to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiRole {
    /// The chosen input, found by its identity.
    Chosen,
    /// The chosen input, found by its name.
    ChosenByName,
    /// Automatic: a known key adapter.
    Known,
    /// Automatic with no known adapter; every input of the monitor.
    Any,
}

impl MidiRole {
    /// True for an input someone wants in particular: the chosen one or
    /// a known adapter. What is said about it is fuller.
    fn wanted(self) -> bool {
        !matches!(self, MidiRole::Any)
    }
}

/// What a list of inputs means for a choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// The inputs to listen to, each with why.
    pub open: Vec<(MidiPort, MidiRole)>,
    /// What stands in the way, if anything.
    pub note: Option<Unresolved>,
}

/// What stands in the way of a choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unresolved {
    /// The chosen input is not in the list.
    NotConnected,
    /// This many inputs fit, and nothing tells them apart.
    Ambiguous(usize),
    /// The list is empty, or nothing in it fits.
    NoInputs,
}

/// True when `midi_input` is "off" ([`textweaver_store::CW_MIDI_OFF`]),
/// in any letter case, spaces around it ignored: no MIDI input at all.
fn is_off(midi_input: &str) -> bool {
    textweaver_store::CwSettings::is_midi_off(midi_input)
}

/// The choice `[speech.cw]` makes: `midi_input` and `midi_input_name`,
/// each trimmed. An empty `midi_input` is `Automatic`. "Off" is never an
/// input's identity or name: it is `Automatic` here, for the listings
/// that have no choice for none; keying uses [`keying_choice`].
pub fn choice_from(cw: &textweaver_store::CwSettings) -> MidiChoice {
    let id = cw.midi_input.trim();
    if id.is_empty() || is_off(id) {
        MidiChoice::Automatic
    } else {
        MidiChoice::Chosen {
            id: id.to_owned(),
            name: cw.midi_input_name.trim().to_owned(),
        }
    }
}

/// What keying listens to: `None` for "off", in any letter case (no
/// listener, nothing said about a missing input), else [`choice_from`].
pub fn keying_choice(cw: &textweaver_store::CwSettings) -> Option<MidiChoice> {
    (!is_off(&cw.midi_input)).then(|| choice_from(cw))
}

/// True for a known key adapter's name: a run of letters and digits that
/// starts with `ctr2`, `tinymidi`, `vail` or `halikey`, or the runs `tiny`
/// and `midi` one after the other, in any case.
pub fn is_known_adapter(name: &str) -> bool {
    let runs: Vec<String> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|r| !r.is_empty())
        .map(str::to_lowercase)
        .collect();
    runs.iter().any(|r| {
        ["ctr2", "tinymidi", "vail", "halikey"]
            .iter()
            .any(|k| r.starts_with(k))
    }) || runs.windows(2).any(|w| w[0] == "tiny" && w[1] == "midi")
}

/// A name as compared: trimmed, in lower case.
pub fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The inputs whose name contains `text`, in any case.
fn named_like<'a>(ports: &'a [MidiPort], text: &str) -> Vec<&'a MidiPort> {
    let text = text.trim().to_lowercase();
    ports
        .iter()
        .filter(|p| p.name.to_lowercase().contains(&text))
        .collect()
}

/// How many inputs of `found` tell themselves apart: inputs with a made
/// identity of one name count once.
fn distinct(found: &[&MidiPort]) -> usize {
    found
        .iter()
        .map(|p| saved_id(&p.id).into_owned())
        .collect::<HashSet<_>>()
        .len()
}

/// What `choice` listens to among `ports`. `known_seen`: a known adapter
/// was seen earlier by this listener, so automatic stays with known
/// adapters.
pub fn resolve(choice: &MidiChoice, ports: &[MidiPort], known_seen: bool) -> Resolved {
    let with = |found: Vec<&MidiPort>, role: MidiRole| Resolved {
        open: found.into_iter().map(|p| (p.clone(), role)).collect(),
        note: None,
    };
    let none = |note: Unresolved| Resolved {
        open: Vec::new(),
        note: Some(note),
    };
    match choice {
        MidiChoice::Automatic => {
            let known: Vec<&MidiPort> =
                ports.iter().filter(|p| is_known_adapter(&p.name)).collect();
            if !known.is_empty() {
                with(known, MidiRole::Known)
            } else if known_seen || ports.is_empty() {
                none(Unresolved::NoInputs)
            } else {
                with(ports.iter().collect(), MidiRole::Any)
            }
        }
        MidiChoice::Every if ports.is_empty() => none(Unresolved::NoInputs),
        MidiChoice::Every => with(ports.iter().collect(), MidiRole::Any),
        MidiChoice::Matching(text) => {
            let by_id: Vec<&MidiPort> = ports
                .iter()
                .filter(|p| p.id == *text || saved_id(&p.id) == text.as_str())
                .collect();
            let found = if by_id.is_empty() {
                named_like(ports, text)
            } else {
                by_id
            };
            if found.is_empty() {
                none(Unresolved::NoInputs)
            } else {
                with(found, MidiRole::Any)
            }
        }
        MidiChoice::Only(ids) => {
            // Each named input by its full identity first. A name given
            // in the saved form matches only when exactly one input has it.
            let mut found: Vec<&MidiPort> = Vec::new();
            for i in ids {
                let exact: Vec<&MidiPort> = ports.iter().filter(|p| p.id == *i).collect();
                let by_saved: Vec<&MidiPort> = ports
                    .iter()
                    .filter(|p| saved_id(&p.id) == i.as_str())
                    .collect();
                let hit = if !exact.is_empty() {
                    exact
                } else if by_saved.len() == 1 {
                    by_saved
                } else {
                    Vec::new()
                };
                for p in hit {
                    if !found.iter().any(|f| f.id == p.id) {
                        found.push(p);
                    }
                }
            }
            // Inputs of one name with no identity of their own are told
            // apart only by their place in a listing, which another
            // listing may not keep. One is opened only with all its twins
            // named, never because a twin was.
            let all_twins_named = |p: &MidiPort| {
                !p.id.starts_with("name#")
                    || ports
                        .iter()
                        .filter(|q| saved_id(&q.id) == saved_id(&p.id))
                        .all(|q| ids.contains(&q.id))
            };
            found.retain(|p| all_twins_named(p));
            if found.is_empty() {
                none(Unresolved::NoInputs)
            } else {
                with(found, MidiRole::Any)
            }
        }
        MidiChoice::Chosen { id, name } => {
            let by_id: Vec<&MidiPort> = ports.iter().filter(|p| saved_id(&p.id) == *id).collect();
            if !by_id.is_empty() {
                return with(by_id, MidiRole::Chosen);
            }
            let by_name: Vec<&MidiPort> = if name.is_empty() {
                named_like(ports, id)
            } else {
                let key = name_key(name);
                ports.iter().filter(|p| name_key(&p.name) == key).collect()
            };
            match distinct(&by_name) {
                0 => none(Unresolved::NotConnected),
                1 => with(by_name, MidiRole::ChosenByName),
                n => none(Unresolved::Ambiguous(n)),
            }
        }
    }
}

/// Why an open did not give a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenFailure {
    /// What kind of failure.
    pub kind: FailureKind,
    /// The system's own words, for the log and the monitor.
    pub text: String,
}

/// What kind of failure an open met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    /// No answer by the limit: the open is still under way.
    NoAnswer,
    /// Listed, but the system will not open it (midir's "invalid port").
    WillNotOpen,
    /// It left the list before it could be opened.
    Gone,
    /// Anything else.
    Other,
}

/// Why a listing gave no list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListFailure {
    /// No answer by the next tick: the listing is still under way.
    NoAnswer,
    /// The system's own words.
    Error(String),
}

/// What happened to the inputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MidiStatus {
    /// The input is open and listened to.
    Listening {
        /// The input.
        port: MidiPort,
        /// Why it is listened to.
        role: MidiRole,
    },
    /// No answer yet from the input's open, after 4 seconds.
    Slow {
        /// The input.
        port: MidiPort,
        /// Why it is wanted.
        role: MidiRole,
    },
    /// The input's first open failed; it is tried again.
    Retrying {
        /// The input.
        port: MidiPort,
        /// Why it is wanted.
        role: MidiRole,
        /// What the system said.
        why: OpenFailure,
    },
    /// The input did not open in 60 seconds.
    GaveUp {
        /// The input.
        port: MidiPort,
        /// Why it was wanted.
        role: MidiRole,
        /// Why it did not open.
        why: OpenFailure,
    },
    /// An input that was listened to left the list.
    Left {
        /// The input.
        port: MidiPort,
        /// Why it was listened to.
        role: MidiRole,
    },
    /// The chosen input is not listed.
    Waiting {
        /// Its saved name, or the saved text.
        name: String,
    },
    /// Several inputs fit the choice, and nothing tells them apart.
    Ambiguous {
        /// The saved name, or the saved text.
        name: String,
        /// How many fit.
        count: usize,
    },
    /// No input is listed, or none fits.
    NoInputs,
    /// A known adapter arrived and the other inputs were closed.
    Narrowed {
        /// How many inputs that were listening were closed.
        closed: usize,
    },
    /// A listing gave no list; it is tried again.
    ListFailed(ListFailure),
    /// Listings gave no list for 60 seconds; listing stopped.
    ListGaveUp(ListFailure),
}

/// The limit in whole seconds, as messages say it.
fn limit_seconds() -> Arg {
    Arg::Num(OPEN_LIMIT.as_secs() as i64)
}

/// An error text without its last full stop, for a message that ends the
/// sentence itself.
fn error_text(text: &str) -> Arg {
    let t = text.trim();
    Arg::Str(t.strip_suffix('.').unwrap_or(t).to_owned())
}

impl MidiStatus {
    /// The message that says it, or `None` when it goes to the log only.
    pub fn message_id(&self) -> Option<&'static str> {
        Some(match self {
            MidiStatus::Listening { .. } => "cw-keying-listening",
            MidiStatus::Slow { role, .. } if role.wanted() => "cw-midi-slow",
            MidiStatus::Retrying { role, .. } if role.wanted() => "cw-midi-retrying",
            MidiStatus::Slow { .. } | MidiStatus::Retrying { .. } => return None,
            MidiStatus::GaveUp { role, why, .. } => {
                if !role.wanted() {
                    "cw-midi-skipped"
                } else {
                    match why.kind {
                        FailureKind::NoAnswer => "cw-midi-no-answer",
                        FailureKind::WillNotOpen => "cw-midi-will-not-open",
                        FailureKind::Gone | FailureKind::Other => "cw-keying-midi-failed",
                    }
                }
            }
            MidiStatus::Left { .. } => "cw-midi-left",
            MidiStatus::Waiting { .. } => "cw-midi-waiting",
            MidiStatus::Ambiguous { .. } => "cw-midi-ambiguous",
            MidiStatus::NoInputs => "cw-keying-no-midi",
            MidiStatus::Narrowed { .. } => "cw-midi-narrowed",
            MidiStatus::ListFailed(ListFailure::Error(_)) => "cw-midi-list-failed",
            MidiStatus::ListFailed(ListFailure::NoAnswer) => "cw-midi-list-no-answer",
            MidiStatus::ListGaveUp(ListFailure::Error(_)) => "cw-midi-list-gave-up",
            MidiStatus::ListGaveUp(ListFailure::NoAnswer) => "cw-midi-list-gave-up-no-answer",
        })
    }

    /// True when it is said as a warning.
    pub fn is_warning(&self) -> bool {
        match self {
            MidiStatus::GaveUp { role, .. } => role.wanted(),
            MidiStatus::Ambiguous { .. }
            | MidiStatus::ListFailed(_)
            | MidiStatus::ListGaveUp(_) => true,
            _ => false,
        }
    }

    /// The values its message takes, by name. Ready for `Catalog::fmt`
    /// and the app's `msg_args`.
    pub fn message_args(&self) -> Vec<(&'static str, Arg)> {
        let name = |p: &MidiPort| ("name", Arg::Str(p.name.clone()));
        match self {
            MidiStatus::Listening { port, .. } | MidiStatus::Left { port, .. } => {
                vec![name(port)]
            }
            MidiStatus::Slow { port, .. } | MidiStatus::Retrying { port, .. } => {
                vec![name(port), ("seconds", limit_seconds())]
            }
            MidiStatus::GaveUp { port, role, why } => {
                let failed =
                    role.wanted() && matches!(why.kind, FailureKind::Gone | FailureKind::Other);
                let mut a = vec![name(port)];
                if failed {
                    a.push(("error", error_text(&why.text)));
                }
                a.push(("seconds", limit_seconds()));
                a
            }
            MidiStatus::Waiting { name } => vec![("name", Arg::Str(name.clone()))],
            MidiStatus::Ambiguous { name, count } => vec![
                ("count", Arg::Num(*count as i64)),
                ("name", Arg::Str(name.clone())),
            ],
            MidiStatus::NoInputs => Vec::new(),
            MidiStatus::Narrowed { closed } => vec![("count", Arg::Num(*closed as i64))],
            MidiStatus::ListFailed(ListFailure::Error(e))
            | MidiStatus::ListGaveUp(ListFailure::Error(e)) => {
                vec![("error", error_text(e)), ("seconds", limit_seconds())]
            }
            MidiStatus::ListFailed(ListFailure::NoAnswer)
            | MidiStatus::ListGaveUp(ListFailure::NoAnswer) => {
                vec![("seconds", limit_seconds())]
            }
        }
    }
}

/// One message from an input.
#[derive(Debug)]
pub struct MidiEvent<'a> {
    /// The input it came from.
    pub port: &'a MidiPort,
    /// The contact's time: the driver's stamp, bounded ([`StampClock`]).
    pub at: Instant,
    /// When it arrived.
    pub arrived: Instant,
    /// The driver's stamp, in microseconds on its own clock.
    pub stamp_us: u64,
    /// The message's bytes.
    pub bytes: &'a [u8],
}

/// Turns one connection's stamps into times: never later than a
/// message's arrival, never more than [`MAX_BACKDATE`] before it, never
/// before the time given to the message before it.
#[derive(Debug, Default)]
pub struct StampClock {
    /// A stamp and the time it was given.
    anchor: Option<(u64, Instant)>,
    /// The last time given.
    last: Option<Instant>,
}

impl StampClock {
    /// The time of a message with stamp `stamp_us` that arrived at
    /// `arrived`.
    pub fn at(&mut self, stamp_us: u64, arrived: Instant) -> Instant {
        let from_stamp = self.anchor.and_then(|(s0, t0)| {
            let since = stamp_us.checked_sub(s0)?;
            let t = t0.checked_add(Duration::from_micros(since))?;
            (t <= arrived && arrived.saturating_duration_since(t) <= MAX_BACKDATE).then_some(t)
        });
        let t = match from_stamp {
            Some(t) => t,
            None => {
                self.anchor = Some((stamp_us, arrived));
                arrived
            }
        };
        let t = self.last.map_or(t, |l| t.max(l));
        self.last = Some(t);
        t
    }
}

/// Set the first time this program lists or opens the system's MIDI
/// inputs.
static SYSTEM_REACHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// True when this program has listed or opened the system's MIDI inputs.
/// Tests check it stays false: no test may reach this computer's devices.
pub fn system_reached() -> bool {
    SYSTEM_REACHED.load(Ordering::SeqCst)
}

/// What an open input calls with each message: the driver's stamp in
/// microseconds, and the bytes.
pub type MessageHandler = Box<dyn FnMut(u64, &[u8]) + Send>;

/// The system's MIDI inputs, or a stand-in. Both parts may block for
/// minutes. Neither is ever called on the app's thread.
pub trait MidiSystem: Send + Sync + 'static {
    /// The inputs present now. The order means nothing.
    fn ports(&self) -> Result<Vec<MidiPort>, String>;
    /// Opens the input with this identity, found at this moment by
    /// identity. `on_message` gets the driver's stamp in microseconds
    /// and the bytes.
    fn open(
        &self,
        id: &str,
        on_message: MessageHandler,
    ) -> Result<Box<dyn MidiConnection>, OpenFailure>;
}

/// An open input. It stays on the thread that opened it.
pub trait MidiConnection {
    /// Closes the input and removes its handler. May block.
    fn close(self: Box<Self>);
}

/// midir. Only with the `cw-midi` feature.
#[cfg(feature = "cw-midi")]
#[derive(Debug)]
pub struct SystemMidi;

#[cfg(feature = "cw-midi")]
impl SystemMidi {
    /// The inputs `input` lists, with their identities, in its order.
    fn listed(input: &midir::MidiInput) -> (Vec<midir::MidiInputPort>, Vec<MidiPort>) {
        let ports = input.ports();
        let raw = ports
            .iter()
            .map(|p| {
                let name = input.port_name(p).unwrap_or_else(|_| "unnamed".into());
                (p.id(), name)
            })
            .collect();
        (ports, assign_ids(raw))
    }
}

#[cfg(feature = "cw-midi")]
struct SystemConnection(midir::MidiInputConnection<()>);

#[cfg(feature = "cw-midi")]
impl MidiConnection for SystemConnection {
    fn close(self: Box<Self>) {
        // Closed, not just dropped: midir's WinRT backend has no Drop, so
        // only close removes the message handler and closes the port.
        let _ = self.0.close();
    }
}

#[cfg(feature = "cw-midi")]
impl MidiSystem for SystemMidi {
    fn ports(&self) -> Result<Vec<MidiPort>, String> {
        SYSTEM_REACHED.store(true, Ordering::SeqCst);
        let input = midir::MidiInput::new("textweaver").map_err(|e| e.to_string())?;
        Ok(Self::listed(&input).1)
    }

    fn open(
        &self,
        id: &str,
        mut on_message: MessageHandler,
    ) -> Result<Box<dyn MidiConnection>, OpenFailure> {
        SYSTEM_REACHED.store(true, Ordering::SeqCst);
        let fail = |kind: FailureKind, text: String| OpenFailure { kind, text };
        let mut input = midir::MidiInput::new("textweaver")
            .map_err(|e| fail(FailureKind::Other, e.to_string()))?;
        input.ignore(midir::Ignore::None);
        let port = if is_made_id(id) {
            let (ports, listed) = Self::listed(&input);
            listed
                .iter()
                .position(|p| p.id == id)
                .and_then(|i| ports.get(i).cloned())
        } else {
            input.find_port_by_id(id)
        };
        let Some(port) = port else {
            return Err(fail(FailureKind::Gone, "it is no longer listed".into()));
        };
        let connection = input
            .connect(
                &port,
                "textweaver-cw",
                move |stamp, bytes, _| on_message(stamp, bytes),
                (),
            )
            .map_err(|e| {
                let kind = match e.kind() {
                    midir::ConnectErrorKind::InvalidPort => FailureKind::WillNotOpen,
                    midir::ConnectErrorKind::Other(_) => FailureKind::Other,
                };
                fail(kind, e.to_string())
            })?;
        Ok(Box::new(SystemConnection(connection)))
    }
}

/// Work under way, counted so that a test can wait until it is done
/// ([`MidiInputs::settle`]) without waiting on time.
#[derive(Debug, Default)]
struct Work {
    count: Mutex<WorkCount>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct WorkCount {
    /// Watch events sent and not yet handled; listings, opens and closes
    /// under way.
    pending: usize,
    /// Of those, the ones a stand-in is blocking.
    blocked: usize,
}

impl Work {
    fn with(&self, f: impl FnOnce(&mut WorkCount)) {
        f(&mut lock(&self.count));
        self.changed.notify_all();
    }
    fn add(&self) {
        self.with(|w| w.pending += 1);
    }
    fn done(&self) {
        self.with(|w| w.pending = w.pending.saturating_sub(1));
    }
    fn block(&self) {
        self.with(|w| w.blocked += 1);
    }
    fn unblock(&self) {
        self.with(|w| w.blocked = w.blocked.saturating_sub(1));
    }
    /// Returns when all work under way is blocked by a stand-in.
    fn settle(&self) {
        let mut w = lock(&self.count);
        while w.pending > w.blocked {
            w = self.changed.wait(w).unwrap_or_else(|e| e.into_inner());
        }
    }
}

type Handler = Arc<Mutex<MessageHandler>>;

/// A system made of a list, and a clock, for tests.
#[derive(Clone)]
pub struct StandIn {
    inner: Arc<StandInInner>,
}

struct StandInInner {
    state: Mutex<StandInState>,
    changed: Condvar,
    work: Arc<Work>,
    origin: Instant,
}

#[derive(Default)]
struct StandInState {
    ports: Vec<MidiPort>,
    fail_open: HashMap<String, (OpenFailure, usize)>,
    /// Opens that block; `Some` once released, with the result.
    blocked_opens: HashMap<String, Option<Result<(), OpenFailure>>>,
    blocked_closes: HashSet<String>,
    fail_listing: Option<(String, usize)>,
    block_listing: bool,
    passed: Duration,
    open: BTreeMap<String, Handler>,
    log: Vec<String>,
    last_listing_thread: Option<std::thread::ThreadId>,
    /// The threads waiting and counted as blocked: a number of each, and
    /// what it waits for.
    waiters: Vec<(u64, String)>,
    next_waiter: u64,
}

impl std::fmt::Debug for StandIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StandIn").finish_non_exhaustive()
    }
}

impl Default for StandIn {
    fn default() -> Self {
        Self::new()
    }
}

impl StandIn {
    /// A stand-in with no inputs, its clock at the moment it is made.
    pub fn new() -> Self {
        StandIn {
            inner: Arc::new(StandInInner {
                state: Mutex::default(),
                changed: Condvar::new(),
                work: Arc::default(),
                origin: Instant::now(),
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, StandInState> {
        lock(&self.inner.state)
    }

    fn changed(&self, f: impl FnOnce(&mut StandInState)) {
        f(&mut self.state());
        self.inner.changed.notify_all();
    }

    /// Waits, counted as blocked work, while `blocked` holds. `key` names
    /// what it waits for ("open ID", "close ID", "listing"): the release
    /// of that key stops counting it as blocked at once, before this
    /// thread runs again, so a `settle` after a release waits for the
    /// work the release lets go.
    fn wait_while<'a>(
        &'a self,
        mut st: MutexGuard<'a, StandInState>,
        key: &str,
        blocked: impl Fn(&StandInState) -> bool,
    ) -> MutexGuard<'a, StandInState> {
        if !blocked(&st) {
            return st;
        }
        st.next_waiter += 1;
        let me = st.next_waiter;
        st.waiters.push((me, key.to_owned()));
        self.inner.work.block();
        loop {
            st = self
                .inner
                .changed
                .wait(st)
                .unwrap_or_else(|e| e.into_inner());
            let counted = st.waiters.iter().any(|w| w.0 == me);
            if !blocked(&st) {
                if counted {
                    st.waiters.retain(|w| w.0 != me);
                    self.inner.work.unblock();
                }
                return st;
            }
            if !counted {
                // Released, then blocked again before this thread ran.
                st.waiters.push((me, key.to_owned()));
                self.inner.work.block();
            }
        }
    }

    /// Stops counting the waiters for `key` as blocked: called with the
    /// change that lets them go.
    fn release(&self, key: &str, f: impl FnOnce(&mut StandInState)) {
        let mut st = self.state();
        f(&mut st);
        let before = st.waiters.len();
        st.waiters.retain(|w| w.1 != key);
        for _ in st.waiters.len()..before {
            self.inner.work.unblock();
        }
        drop(st);
        self.inner.changed.notify_all();
    }

    /// Replaces the list, in the order given.
    pub fn set_ports(&self, ports: Vec<MidiPort>) {
        self.changed(|s| s.ports = ports);
    }

    /// The next `times` opens of `id` fail with `why`.
    pub fn fail_open(&self, id: &str, why: OpenFailure, times: usize) {
        self.changed(|s| {
            s.fail_open.insert(id.to_owned(), (why, times));
        });
    }

    /// Opens of `id` block until `release_open` is called for it.
    pub fn block_open(&self, id: &str) {
        self.changed(|s| {
            s.blocked_opens.insert(id.to_owned(), None);
        });
    }

    /// Lets a blocked open of `id` return, with this result.
    pub fn release_open(&self, id: &str, result: Result<(), OpenFailure>) {
        self.release(&format!("open {id}"), |s| {
            s.blocked_opens.insert(id.to_owned(), Some(result));
        });
    }

    /// Closes of `id` block until `release_close` is called for it.
    pub fn block_close(&self, id: &str) {
        self.changed(|s| {
            s.blocked_closes.insert(id.to_owned());
        });
    }

    /// Lets the closes of `id` return.
    pub fn release_close(&self, id: &str) {
        self.release(&format!("close {id}"), |s| {
            s.blocked_closes.remove(id);
        });
    }

    /// The next `times` listings fail with this text.
    pub fn fail_listing(&self, error: &str, times: usize) {
        self.changed(|s| s.fail_listing = Some((error.to_owned(), times)));
    }

    /// Listings block until `release_listing`.
    pub fn block_listing(&self) {
        self.changed(|s| s.block_listing = true);
    }

    /// Lets the listings return.
    pub fn release_listing(&self) {
        self.release("listing", |s| s.block_listing = false);
    }

    /// Moves the stand-in's clock on. Nothing else moves it.
    pub fn pass(&self, by: Duration) {
        self.changed(|s| s.passed += by);
    }

    /// The stand-in's time: the `Instant` it was made at, plus all that
    /// has passed.
    pub fn now(&self) -> Instant {
        self.inner.origin + self.state().passed
    }

    /// A message from `id`'s driver, arriving at the stand-in's time.
    /// False when `id` is not open.
    pub fn send(&self, id: &str, stamp_us: u64, bytes: &[u8]) -> bool {
        let handler = self.state().open.get(id).cloned();
        match handler {
            Some(h) => {
                (lock(&h))(stamp_us, bytes);
                true
            }
            None => false,
        }
    }

    /// Every open and close so far, in order: "open ID", "close ID".
    pub fn log(&self) -> Vec<String> {
        self.state().log.clone()
    }

    /// The identities open now.
    pub fn open_now(&self) -> Vec<String> {
        self.state().open.keys().cloned().collect()
    }

    /// The thread the last listing ran on.
    pub fn last_listing_thread(&self) -> Option<std::thread::ThreadId> {
        self.state().last_listing_thread
    }
}

struct StandInConnection {
    id: String,
    stand_in: StandIn,
}

impl MidiConnection for StandInConnection {
    fn close(self: Box<Self>) {
        let s = &self.stand_in;
        let mut st = s.state();
        st.log.push(format!("close {}", self.id));
        let id = self.id.clone();
        let key = format!("close {id}");
        let mut st = s.wait_while(st, &key, |st| st.blocked_closes.contains(&id));
        st.open.remove(&self.id);
    }
}

impl MidiSystem for StandIn {
    fn ports(&self) -> Result<Vec<MidiPort>, String> {
        let mut st = self.state();
        st.last_listing_thread = Some(std::thread::current().id());
        let mut st = self.wait_while(st, "listing", |st| st.block_listing);
        if let Some((error, times)) = st.fail_listing.as_mut()
            && *times > 0
        {
            *times -= 1;
            return Err(error.clone());
        }
        Ok(st.ports.clone())
    }

    fn open(
        &self,
        id: &str,
        on_message: MessageHandler,
    ) -> Result<Box<dyn MidiConnection>, OpenFailure> {
        let mut st = self.state();
        st.log.push(format!("open {id}"));
        if st.blocked_opens.contains_key(id) {
            let key = format!("open {id}");
            let mut st2 = self.wait_while(st, &key, |st| {
                matches!(st.blocked_opens.get(id), Some(None))
            });
            let result = st2.blocked_opens.remove(id).flatten().unwrap_or(Ok(()));
            result?;
            st = st2;
        } else if let Some((why, times)) = st.fail_open.get_mut(id)
            && *times > 0
        {
            *times -= 1;
            return Err(why.clone());
        } else if !st.ports.iter().any(|p| p.id == id) {
            return Err(OpenFailure {
                kind: FailureKind::Gone,
                text: "it is no longer listed".into(),
            });
        }
        st.open
            .insert(id.to_owned(), Arc::new(Mutex::new(on_message)));
        Ok(Box::new(StandInConnection {
            id: id.to_owned(),
            stand_in: self.clone(),
        }))
    }
}

/// What a clock reads: the real one, or a stand-in's.
#[derive(Clone)]
enum Clock {
    Real,
    Hand(StandIn),
}

impl Clock {
    fn now(&self) -> Instant {
        match self {
            Clock::Real => Instant::now(),
            Clock::Hand(s) => s.now(),
        }
    }
}

/// The inputs of one system, and the one thread each may have.
pub struct MidiInputs {
    system: Arc<dyn MidiSystem>,
    clock: Clock,
    work: Arc<Work>,
    shared: Mutex<Shared>,
    next_listener: AtomicU64,
}

impl std::fmt::Debug for MidiInputs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MidiInputs").finish_non_exhaustive()
    }
}

#[derive(Default)]
struct Shared {
    /// One entry for each identity that has a thread.
    entries: HashMap<String, Entry>,
    /// The live listener: its number and the way to its watch thread.
    live: Option<(u64, Sender<WatchEvent>)>,
    /// The inputs as last listed, by anyone.
    last_ports: Vec<MidiPort>,
    /// A listing for the watch is under way.
    listing_out: bool,
}

/// One live listener's hold on one input. Private.
struct Sink {
    /// The listener it belongs to.
    listener: u64,
    port: MidiPort,
    /// The listener's message callback.
    on_message: Box<dyn Fn(&MidiEvent<'_>) + Send>,
    /// The way to the listener's watch thread.
    to_watch: Sender<WatchEvent>,
    /// This listener's clock for this input.
    clock: StampClock,
}

/// One input's entry: the one thread that holds it. Private.
struct Entry {
    state: EntryState,
    /// Who hears the input. Empty when no live listener wants it. The
    /// driver's callback holds a clone of this and nothing else.
    sink: Arc<Mutex<Option<Sink>>>,
    /// Tells the thread to close the open input.
    close: Sender<()>,
    /// The listener that last wanted it.
    owner: u64,
    /// When that listener let it go; `None` while it is wanted.
    let_go: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntryState {
    Opening,
    Open,
    Closing,
}

/// What `want` answers.
enum Wanted {
    Started,
    TakenOver,
    NotYet,
    /// Another input an ended listener let go is still closing (or still
    /// opening, unwanted): this open waits for it, up to [`CLOSE_WAIT`].
    AfterOthers,
}

/// What a watch thread is sent.
enum WatchEvent {
    Tick,
    Listed(Result<Vec<MidiPort>, String>),
    Opened(String),
    OpenFailed(String, OpenFailure),
    Freed(String),
    End,
}

impl MidiInputs {
    fn with_clock(system: Arc<dyn MidiSystem>, clock: Clock, work: Arc<Work>) -> Arc<Self> {
        Arc::new(MidiInputs {
            system,
            clock,
            work,
            shared: Mutex::default(),
            next_listener: AtomicU64::new(1),
        })
    }

    /// Over any system: the real clock, and a tick every [`WATCH_EVERY`].
    pub fn new(system: impl MidiSystem) -> Arc<Self> {
        Self::with_clock(Arc::new(system), Clock::Real, Arc::default())
    }

    /// Over a stand-in, which is also the clock: no timer, and no real
    /// time is read (tests).
    pub fn by_hand(stand_in: StandIn) -> Arc<Self> {
        let work = Arc::clone(&stand_in.inner.work);
        Self::with_clock(Arc::new(stand_in.clone()), Clock::Hand(stand_in), work)
    }

    /// The system's, one for the program. `None` without `cw-midi`.
    pub fn system() -> Option<Arc<Self>> {
        static SYSTEM: OnceLock<Option<Arc<MidiInputs>>> = OnceLock::new();
        SYSTEM
            .get_or_init(|| {
                #[cfg(feature = "cw-midi")]
                {
                    Some(MidiInputs::new(SystemMidi))
                }
                #[cfg(not(feature = "cw-midi"))]
                {
                    None
                }
            })
            .clone()
    }

    /// Lists the inputs now. May block: call it on a helper thread only.
    pub fn ports(&self) -> Result<Vec<MidiPort>, String> {
        let listed = self.system.ports();
        if let Ok(p) = &listed {
            lock(&self.shared).last_ports.clone_from(p);
        }
        listed
    }

    /// The inputs as last listed, by anyone. Empty before the first.
    pub fn last_ports(&self) -> Vec<MidiPort> {
        lock(&self.shared).last_ports.clone()
    }

    /// Starts the watch: the inputs are listed at once, and again every
    /// [`WATCH_EVERY`]. `on_message` runs on an input's driver thread and
    /// must be quick. `Err` when the watch thread cannot start, or when a
    /// listener of this `MidiInputs` is live.
    pub fn listen(
        self: &Arc<Self>,
        choice: MidiChoice,
        on_message: impl Fn(&MidiEvent<'_>) + Send + Clone + 'static,
        on_status: impl Fn(MidiStatus) + Send + Clone + 'static,
    ) -> Result<MidiListener, String> {
        let me = self.next_listener.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = channel();
        {
            let mut sh = lock(&self.shared);
            if sh.live.is_some() {
                return Err("another MIDI listener is still on".into());
            }
            sh.live = Some((me, tx.clone()));
        }
        let inputs = Arc::clone(self);
        let origin = self.clock.now();
        let to_self = tx.clone();
        let spawned = std::thread::Builder::new()
            .name("cw-midi-watch".into())
            .spawn(move || {
                let work = Arc::clone(&inputs.work);
                watch_thread(
                    &inputs, me, choice, origin, &rx, &to_self, on_message, on_status,
                );
                // Everything the watch held (the callbacks) is let go
                // before the end is counted.
                drop(inputs);
                work.done();
            });
        if let Err(e) = spawned {
            lock(&self.shared).live = None;
            return Err(format!("cannot start the MIDI watch: {e}"));
        }
        self.send_watch(&tx, WatchEvent::Tick);
        Ok(MidiListener {
            inner: Some(ListenerInner {
                inputs: Arc::clone(self),
                id: me,
                to_watch: tx,
            }),
        })
    }

    /// By hand only: the live listener's watch takes a tick at the
    /// stand-in's time. Returns when settled.
    pub fn tick(&self) {
        let live = lock(&self.shared).live.as_ref().map(|(_, tx)| tx.clone());
        if let Some(tx) = live {
            self.send_watch(&tx, WatchEvent::Tick);
        }
        self.settle();
    }

    /// By hand only: returns when the watch has handled all it was sent,
    /// every status is handed on, a watch told to end has ended, and no
    /// listing, open or close is under way but those the stand-in is
    /// blocking. It waits on work, never on time.
    pub fn settle(&self) {
        self.work.settle();
    }

    fn send_watch(&self, tx: &Sender<WatchEvent>, event: WatchEvent) {
        self.work.add();
        if tx.send(event).is_err() {
            self.work.done();
        }
    }

    fn is_live(&self, me: u64) -> bool {
        lock(&self.shared).live.as_ref().is_some_and(|l| l.0 == me)
    }

    /// Starts a listing for the watch, unless one is under way (false).
    fn start_listing(self: &Arc<Self>) -> bool {
        let mut sh = lock(&self.shared);
        if sh.listing_out {
            return false;
        }
        sh.listing_out = true;
        self.work.add();
        let inputs = Arc::clone(self);
        let spawned = std::thread::Builder::new()
            .name("cw-midi-list".into())
            .spawn(move || {
                let listed = inputs.system.ports();
                let mut sh = lock(&inputs.shared);
                sh.listing_out = false;
                if let Ok(p) = &listed {
                    sh.last_ports.clone_from(p);
                }
                if let Some((_, tx)) = &sh.live {
                    inputs.send_watch(tx, WatchEvent::Listed(listed));
                }
                drop(sh);
                inputs.work.done();
            });
        if let Err(e) = spawned {
            sh.listing_out = false;
            if let Some((_, tx)) = &sh.live {
                let failed = Err(format!("cannot start a MIDI thread: {e}"));
                self.send_watch(tx, WatchEvent::Listed(failed));
            }
            self.work.done();
        }
        true
    }

    /// `Step::Open`: start the input's thread, or take over the open
    /// under way.
    fn want(self: &Arc<Self>, sink: Sink) -> Wanted {
        let now = self.clock.now();
        let mut sh = lock(&self.shared);
        if sh.live.as_ref().map(|l| l.0) != Some(sink.listener) {
            // A listener that has ended wants nothing.
            return Wanted::NotYet;
        }
        let id = sink.port.id.clone();
        let me = sink.listener;
        if let Some(e) = sh.entries.get_mut(&id) {
            let mut slot = lock(&e.sink);
            return match e.state {
                EntryState::Opening if slot.is_none() => {
                    *slot = Some(sink);
                    drop(slot);
                    e.owner = me;
                    e.let_go = None;
                    Wanted::TakenOver
                }
                _ => Wanted::NotYet,
            };
        }
        // An ended listener's inputs are closed before a new one opens
        // another, so a new choice never has two inputs open at once;
        // past CLOSE_WAIT, the open goes ahead.
        let mut overdue = Vec::new();
        for (other, e) in &sh.entries {
            if e.owner == me || lock(&e.sink).is_some() {
                continue;
            }
            match e.let_go {
                Some(t) if now.saturating_duration_since(t) >= CLOSE_WAIT => {
                    overdue.push(other.clone());
                }
                _ => return Wanted::AfterOthers,
            }
        }
        for other in overdue {
            log::info!(
                "MIDI: {other} is still closing after {} ms; {id} is opened anyway",
                CLOSE_WAIT.as_millis()
            );
        }
        let (close, closed) = channel();
        let slot = Arc::new(Mutex::new(Some(sink)));
        sh.entries.insert(
            id.clone(),
            Entry {
                state: EntryState::Opening,
                sink: Arc::clone(&slot),
                close,
                owner: me,
                let_go: None,
            },
        );
        self.work.add();
        let inputs = Arc::clone(self);
        let (thread_id, thread_slot) = (id.clone(), Arc::clone(&slot));
        let spawned = std::thread::Builder::new()
            .name("cw-midi-input".into())
            .spawn(move || inputs.run_input(&thread_id, &thread_slot, &closed));
        if let Err(e) = spawned {
            sh.entries.remove(&id);
            let sink = lock(&slot).take();
            if let Some(s) = &sink {
                let why = OpenFailure {
                    kind: FailureKind::Other,
                    text: format!("cannot start a MIDI thread: {e}"),
                };
                self.send_watch(&s.to_watch, WatchEvent::OpenFailed(id, why));
            }
            drop(sh);
            drop(sink);
            self.work.done();
        }
        Wanted::Started
    }

    /// `Step::Close`, `Step::Abandon`, and a listener's drop: the input
    /// no longer reaches `listener`, and an open input closes.
    fn unwant(&self, id: &str, listener: u64) {
        let mut sh = lock(&self.shared);
        let Some(e) = sh.entries.get_mut(id) else {
            return;
        };
        let gone = self.unwant_entry(e, listener);
        drop(sh);
        drop(gone);
    }

    fn unwant_entry(&self, e: &mut Entry, listener: u64) -> Option<Sink> {
        let mut slot = lock(&e.sink);
        if slot.as_ref().is_none_or(|s| s.listener != listener) {
            return None;
        }
        let gone = slot.take();
        drop(slot);
        e.let_go = Some(self.clock.now());
        if e.state == EntryState::Open {
            e.state = EntryState::Closing;
            self.work.add();
            if e.close.send(()).is_err() {
                self.work.done();
            }
        }
        gone
    }

    /// A listener's drop: no longer live, its inputs let go, its watch
    /// told to end. Waits for nothing.
    fn end_listener(&self, me: u64, to_watch: &Sender<WatchEvent>) {
        let mut gone = Vec::new();
        {
            let mut sh = lock(&self.shared);
            if sh.live.as_ref().is_some_and(|l| l.0 == me) {
                sh.live = None;
            }
            for e in sh.entries.values_mut() {
                gone.extend(self.unwant_entry(e, me));
            }
        }
        drop(gone);
        self.send_watch(to_watch, WatchEvent::End);
    }

    /// The input's thread: opens it, hands its messages to whoever the
    /// slot holds, and closes it when told, or at once when no one wants
    /// it any more.
    fn run_input(&self, id: &str, slot: &Arc<Mutex<Option<Sink>>>, closed: &Receiver<()>) {
        let handler = {
            let slot = Arc::clone(slot);
            let clock = self.clock.clone();
            Box::new(move |stamp: u64, bytes: &[u8]| {
                let arrived = clock.now();
                let mut held = lock(&slot);
                if let Some(sink) = held.as_mut() {
                    let at = sink.clock.at(stamp, arrived);
                    (sink.on_message)(&MidiEvent {
                        port: &sink.port,
                        at,
                        arrived,
                        stamp_us: stamp,
                        bytes,
                    });
                }
            })
        };
        let opened = self.system.open(id, handler);
        let mut sh = lock(&self.shared);
        let mut held = lock(slot);
        match opened {
            Ok(connection) => {
                let wanted = held.is_some();
                if let Some(e) = sh.entries.get_mut(id) {
                    e.state = if wanted {
                        EntryState::Open
                    } else {
                        EntryState::Closing
                    };
                }
                if let Some(s) = held.as_ref() {
                    self.send_watch(&s.to_watch, WatchEvent::Opened(id.to_owned()));
                }
                drop(held);
                drop(sh);
                if wanted {
                    // The open is done; the close to come is counted by
                    // whoever asks for it.
                    self.work.done();
                    let _ = closed.recv();
                    connection.close();
                    self.finish_close(id);
                    self.work.done();
                } else {
                    log::info!("MIDI: {id} opened after it was no longer wanted; closed");
                    connection.close();
                    self.finish_close(id);
                    self.work.done();
                }
            }
            Err(why) => {
                let sink = held.take();
                drop(held);
                sh.entries.remove(id);
                match &sink {
                    Some(s) => {
                        self.send_watch(&s.to_watch, WatchEvent::OpenFailed(id.to_owned(), why));
                    }
                    None => {
                        log::info!("MIDI: {id} failed to open, no longer wanted: {}", why.text);
                        // A live listener may be waiting for it to end.
                        if let Some((_, tx)) = &sh.live {
                            self.send_watch(tx, WatchEvent::Freed(id.to_owned()));
                        }
                    }
                }
                drop(sh);
                drop(sink);
                self.work.done();
            }
        }
    }

    /// After a close: the entry goes, and the live watch is told the input
    /// is free.
    fn finish_close(&self, id: &str) {
        let mut sh = lock(&self.shared);
        sh.entries.remove(id);
        if let Some((_, tx)) = &sh.live {
            self.send_watch(tx, WatchEvent::Freed(id.to_owned()));
        }
    }
}

/// The watch thread: carries out the [`Watch`]'s steps for one listener
/// until it is told to end.
#[allow(clippy::too_many_arguments)]
fn watch_thread<M, S>(
    inputs: &Arc<MidiInputs>,
    me: u64,
    choice: MidiChoice,
    origin: Instant,
    rx: &Receiver<WatchEvent>,
    to_self: &Sender<WatchEvent>,
    on_message: M,
    on_status: S,
) where
    M: Fn(&MidiEvent<'_>) + Send + Clone + 'static,
    S: Fn(MidiStatus) + Send + Clone + 'static,
{
    let mut watch = Watch::new(choice);
    let by_hand = matches!(inputs.clock, Clock::Hand(_));
    let mut next_tick = origin + WATCH_EVERY;
    let mut listing_stopped = false;
    loop {
        let event = if by_hand {
            match rx.recv() {
                Ok(e) => e,
                Err(_) => return,
            }
        } else {
            match rx.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
                Ok(e) => e,
                Err(RecvTimeoutError::Timeout) => {
                    next_tick = Instant::now() + WATCH_EVERY;
                    inputs.work.add();
                    WatchEvent::Tick
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        };
        if matches!(event, WatchEvent::End) {
            // Counted done by the caller, after the callbacks are let go.
            return;
        }
        if !inputs.is_live(me) {
            inputs.work.done();
            continue;
        }
        let now = inputs.clock.now().saturating_duration_since(origin);
        let steps = match event {
            WatchEvent::Tick if listing_stopped => Vec::new(),
            WatchEvent::Tick => {
                if inputs.start_listing() {
                    Vec::new()
                } else {
                    watch.listed(now, Err(ListFailure::NoAnswer))
                }
            }
            WatchEvent::Listed(listed) => watch.listed(now, listed.map_err(ListFailure::Error)),
            WatchEvent::Opened(id) => watch.opened(&id),
            WatchEvent::OpenFailed(id, why) => watch.open_failed(&id, why),
            WatchEvent::Freed(id) => watch.freed(&id),
            WatchEvent::End => Vec::new(),
        };
        let mut queue: VecDeque<Step> = steps.into();
        while let Some(step) = queue.pop_front() {
            match step {
                // The role stays with the watch, which says it.
                Step::Open(port, _) => {
                    let id = port.id.clone();
                    let sink = Sink {
                        listener: me,
                        port,
                        on_message: Box::new(on_message.clone()),
                        to_watch: to_self.clone(),
                        clock: StampClock::default(),
                    };
                    match inputs.want(sink) {
                        Wanted::NotYet => queue.extend(watch.not_yet(&id)),
                        Wanted::AfterOthers => queue.extend(watch.after_others(&id)),
                        Wanted::Started | Wanted::TakenOver => {}
                    }
                }
                Step::Close(id) | Step::Abandon(id) => inputs.unwant(&id, me),
                Step::Say(status) => {
                    log::info!("MIDI: {status:?}");
                    on_status(status);
                }
                Step::StopListing => listing_stopped = true,
            }
        }
        inputs.work.done();
    }
}

/// Keeps the inputs open. Dropping it ends it at once and waits for
/// nothing.
#[derive(Default)]
pub struct MidiListener {
    inner: Option<ListenerInner>,
}

struct ListenerInner {
    inputs: Arc<MidiInputs>,
    id: u64,
    to_watch: Sender<WatchEvent>,
}

impl std::fmt::Debug for MidiListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MidiListener")
            .field("live", &self.inner.is_some())
            .finish()
    }
}

impl MidiListener {
    /// A listener with no inputs.
    pub fn none() -> Self {
        MidiListener { inner: None }
    }
}

impl Drop for MidiListener {
    fn drop(&mut self) {
        if let Some(l) = self.inner.take() {
            l.inputs.end_listener(l.id, &l.to_watch);
        }
    }
}

/// One step the watch asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Open this input, or take over the open under way.
    Open(MidiPort, MidiRole),
    /// Close this open input.
    Close(String),
    /// The open under way for this identity is no longer wanted.
    Abandon(String),
    /// Say this.
    Say(MidiStatus),
    /// Stop listing.
    StopListing,
}

/// What the watch knows of one input it wants or listens to.
#[derive(Clone, Debug)]
struct Tracked {
    port: MidiPort,
    role: MidiRole,
    /// Listening.
    open: bool,
    /// When the listener first asked for it.
    since: Duration,
    /// A try is under way.
    trying: bool,
    /// Its old thread is still closing; it is opened when freed.
    closing: bool,
    /// Another input an ended listener let go is still closing; it is
    /// opened when any input is freed, or tried again at the next tick.
    waiting: bool,
    slow_said: bool,
    retry_said: bool,
    gave_up: bool,
    /// The last failure of a try.
    failure: Option<OpenFailure>,
}

/// The watch's decisions, with no thread, clock or device. The watch
/// thread only carries out its steps.
#[derive(Debug)]
pub struct Watch {
    choice: MidiChoice,
    known_seen: bool,
    inputs: BTreeMap<String, Tracked>,
    /// The standing state said last (or counted as said).
    standing: Option<MidiStatus>,
    /// Since when listings have failed, in a row.
    list_failing_since: Option<Duration>,
    stopped: bool,
}

impl Watch {
    /// A watch for `choice`, with nothing seen yet.
    pub fn new(choice: MidiChoice) -> Self {
        Watch {
            choice,
            known_seen: false,
            inputs: BTreeMap::new(),
            standing: None,
            list_failing_since: None,
            stopped: false,
        }
    }

    /// The name the standing states use: the saved name, or the saved
    /// text.
    fn choice_name(&self) -> String {
        match &self.choice {
            MidiChoice::Chosen { id, name } if name.is_empty() => id.clone(),
            MidiChoice::Chosen { name, .. } => name.clone(),
            MidiChoice::Matching(text) => text.clone(),
            _ => String::new(),
        }
    }

    /// A tick at `now` since the start: the listing's answer, or why
    /// there is none. `NoAnswer` when the last listing is still out.
    pub fn listed(
        &mut self,
        now: Duration,
        ports: Result<Vec<MidiPort>, ListFailure>,
    ) -> Vec<Step> {
        if self.stopped {
            return Vec::new();
        }
        let mut steps = Vec::new();
        let ports = match ports {
            Ok(p) => p,
            Err(f) => {
                match self.list_failing_since {
                    None => {
                        self.list_failing_since = Some(now);
                        steps.push(Step::Say(MidiStatus::ListFailed(f)));
                    }
                    Some(t) if now.saturating_sub(t) >= OPEN_LIMIT => {
                        self.stopped = true;
                        steps.push(Step::Say(MidiStatus::ListGaveUp(f)));
                        steps.push(Step::StopListing);
                        return steps;
                    }
                    Some(_) => {}
                }
                self.limits(now, &mut steps);
                return steps;
            }
        };
        self.list_failing_since = None;
        let resolved = resolve(&self.choice, &ports, self.known_seen);
        let any_known = resolved.open.iter().any(|(_, r)| *r == MidiRole::Known);
        let narrowing = any_known && !self.known_seen;
        self.known_seen |= any_known;
        let wanted: BTreeMap<String, (MidiPort, MidiRole)> = resolved
            .open
            .into_iter()
            .map(|(p, r)| (p.id.clone(), (p, r)))
            .collect();
        let listed: HashSet<&str> = ports.iter().map(|p| p.id.as_str()).collect();
        let (mut left, mut closed) = (false, 0);
        let unwanted: Vec<String> = self
            .inputs
            .keys()
            .filter(|id| !wanted.contains_key(*id))
            .cloned()
            .collect();
        for id in unwanted {
            let Some(t) = self.inputs.remove(&id) else {
                continue;
            };
            if t.open {
                let still_listed = listed.contains(id.as_str());
                steps.push(Step::Close(id));
                if still_listed {
                    closed += 1;
                } else {
                    left = true;
                    steps.push(Step::Say(MidiStatus::Left {
                        port: t.port,
                        role: t.role,
                    }));
                }
            } else if t.trying {
                steps.push(Step::Abandon(id));
            }
        }
        if narrowing && closed > 0 {
            steps.push(Step::Say(MidiStatus::Narrowed { closed }));
        }
        let mut new = Vec::new();
        for (id, (port, role)) in wanted {
            match self.inputs.get_mut(&id) {
                Some(t) => {
                    t.port = port;
                    t.role = role;
                }
                None => {
                    new.push(id.clone());
                    steps.push(Step::Open(port.clone(), role));
                    self.inputs.insert(
                        id,
                        Tracked {
                            port,
                            role,
                            open: false,
                            since: now,
                            trying: true,
                            closing: false,
                            waiting: false,
                            slow_said: false,
                            retry_said: false,
                            gave_up: false,
                            failure: None,
                        },
                    );
                }
            }
        }
        self.limits(now, &mut steps);
        for (id, t) in &mut self.inputs {
            let idle = !t.open && !t.trying && !t.closing && !t.gave_up;
            if idle && !new.contains(id) {
                t.trying = true;
                t.waiting = false;
                steps.push(Step::Open(t.port.clone(), t.role));
            }
        }
        let standing = match resolved.note {
            Some(Unresolved::NotConnected) => Some(MidiStatus::Waiting {
                name: self.choice_name(),
            }),
            Some(Unresolved::Ambiguous(count)) => Some(MidiStatus::Ambiguous {
                name: self.choice_name(),
                count,
            }),
            Some(Unresolved::NoInputs) => Some(MidiStatus::NoInputs),
            None => None,
        };
        if standing != self.standing {
            if let Some(s) = &standing
                && !left
            {
                steps.push(Step::Say(s.clone()));
            }
            self.standing = standing;
        }
        steps
    }

    /// The limits of the opens not yet listening: "slow" at 4 seconds,
    /// "gave up" at 60.
    fn limits(&mut self, now: Duration, steps: &mut Vec<Step>) {
        for t in self.inputs.values_mut().filter(|t| !t.open && !t.gave_up) {
            let waited = now.saturating_sub(t.since);
            if waited >= OPEN_LIMIT {
                t.gave_up = true;
                let why = match &t.failure {
                    Some(f) if !t.trying && !t.closing => f.clone(),
                    _ => OpenFailure {
                        kind: FailureKind::NoAnswer,
                        text: String::new(),
                    },
                };
                steps.push(Step::Say(MidiStatus::GaveUp {
                    port: t.port.clone(),
                    role: t.role,
                    why,
                }));
            } else if waited >= OPEN_SLOW && !t.slow_said && t.failure.is_none() {
                t.slow_said = true;
                steps.push(Step::Say(MidiStatus::Slow {
                    port: t.port.clone(),
                    role: t.role,
                }));
            }
        }
    }

    /// The input opened. The found pair is adopted.
    pub fn opened(&mut self, id: &str) -> Vec<Step> {
        let Some(t) = self.inputs.get_mut(id) else {
            return Vec::new();
        };
        t.open = true;
        t.trying = false;
        t.closing = false;
        let chosen = matches!(t.role, MidiRole::Chosen | MidiRole::ChosenByName);
        if chosen && matches!(self.choice, MidiChoice::Chosen { .. }) {
            self.choice = MidiChoice::Chosen {
                id: saved_id(&t.port.id).into_owned(),
                name: t.port.name.clone(),
            };
        }
        vec![Step::Say(MidiStatus::Listening {
            port: t.port.clone(),
            role: t.role,
        })]
    }

    /// An open failed.
    pub fn open_failed(&mut self, id: &str, why: OpenFailure) -> Vec<Step> {
        let Some(t) = self.inputs.get_mut(id) else {
            return Vec::new();
        };
        t.trying = false;
        if why.kind == FailureKind::Gone {
            return Vec::new();
        }
        t.failure = Some(why.clone());
        if t.retry_said || t.gave_up {
            return Vec::new();
        }
        t.retry_said = true;
        vec![Step::Say(MidiStatus::Retrying {
            port: t.port.clone(),
            role: t.role,
            why,
        })]
    }

    /// The input's old thread is still closing.
    pub fn not_yet(&mut self, id: &str) -> Vec<Step> {
        if let Some(t) = self.inputs.get_mut(id) {
            t.trying = false;
            t.closing = true;
        }
        Vec::new()
    }

    /// The input waits for another input an ended listener let go.
    pub fn after_others(&mut self, id: &str) -> Vec<Step> {
        if let Some(t) = self.inputs.get_mut(id) {
            t.trying = false;
            t.waiting = true;
        }
        Vec::new()
    }

    /// An input's old thread has ended: open it now if it was waiting for
    /// that, and try again every input waiting for others.
    pub fn freed(&mut self, id: &str) -> Vec<Step> {
        let mut steps = Vec::new();
        for (key, t) in &mut self.inputs {
            if t.open {
                continue;
            }
            let was_closing = key == id && t.closing;
            if !was_closing && !t.waiting {
                continue;
            }
            t.closing = false;
            t.waiting = false;
            if t.gave_up {
                continue;
            }
            t.trying = true;
            steps.push(Step::Open(t.port.clone(), t.role));
        }
        steps
    }
}

#[cfg(test)]
#[path = "cw_midi_tests.rs"]
mod tests;
