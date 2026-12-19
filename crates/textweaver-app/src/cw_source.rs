//! The sources of Morse keying: keyboard keys, mouse buttons and MIDI
//! inputs, each a source of key contacts, and the types a frontend uses
//! to hand its events to keying.
//!
//! **One way in.** A contact reaches the keying thread only through a
//! `ContactSource`: it updates the shared merge
//! ([`textweaver_cw::ContactMerge`]) and sends the change the keyer must
//! see, both under one lock, so the order in the channel is the order in
//! the merge. The keyer sees a contact closed while any source holds it.
//! Dropping a source opens what it holds.
//!
//! **What a frontend reports** ([`CwFrontend`]): whether its key releases
//! are real, whether a Control key pressed alone arrives, whether it hands
//! on mouse buttons. Until a frontend says so, nothing is assumed: keys
//! and mouse buttons do not key.
//!
//! **Limits.** A key or mouse button holds a contact at most
//! [`HELD_LIMIT_MS`]; a MIDI input at most [`DEVICE_HELD_LIMIT_MS`]. The
//! keying thread opens a hold that passes its limit, and the app says so.
//!
//! The frontends reach the pure key types through this module, so no
//! frontend needs the CW crate as a dependency of its own.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use textweaver_cw::{ContactMerge, KeyAdapter, KeyMap, MouseAdapter, SourceId};
pub use textweaver_cw::{
    Held, Input, KeyMods, KeyName, KeyNameError, KeyPhase, KeyVerdict, MouseButton, PAIR_MS,
    PAIRS_TO_REFUSE, QUIET_MS, ReleaseJudge, Releases, SourceKind,
};
use textweaver_store::{CwKeys, Settings};

use crate::app::App;
use crate::command::Effect;
use crate::cw_keying::ToKeyer;

/// The longest keys or mouse buttons may hold a contact, in milliseconds.
pub const HELD_LIMIT_MS: f64 = 10_000.0;
/// The longest a device (MIDI, controller, serial) may hold one.
pub const DEVICE_HELD_LIMIT_MS: f64 = 60_000.0;

/// The limit for a kind of source: one of the two above.
pub(crate) fn held_limit_ms(kind: SourceKind) -> f64 {
    match kind {
        SourceKind::Keys | SourceKind::Mouse => HELD_LIMIT_MS,
        SourceKind::Midi | SourceKind::Controller | SourceKind::Serial => DEVICE_HELD_LIMIT_MS,
    }
}

/// The message that names a kind of source, as `cw-source-held` says it.
pub(crate) fn kind_message(kind: SourceKind) -> &'static str {
    match kind {
        SourceKind::Keys => "cw-source-kind-keys",
        SourceKind::Mouse => "cw-source-kind-mouse",
        SourceKind::Midi => "cw-source-kind-midi",
        SourceKind::Controller => "cw-source-kind-controller",
        SourceKind::Serial => "cw-source-kind-serial",
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What a frontend can report to keying. The default is nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CwFrontend {
    /// Whether key releases are real. Keys key while this is `Real` or
    /// `Unproven`.
    pub key_releases: Releases,
    /// A Control key pressed alone is known to arrive.
    pub control_keys: bool,
    /// Mouse buttons are handed to keying.
    pub mouse: bool,
    /// The terminal reader: the keying-on message says the terminal's
    /// keyboard line.
    pub terminal: bool,
}

impl CwFrontend {
    /// What the textweaver app reports: real key releases, Control keys
    /// and mouse buttons (the sources spec's R57).
    pub fn app() -> Self {
        CwFrontend {
            key_releases: Releases::Real,
            control_keys: true,
            mouse: true,
            terminal: false,
        }
    }
}

/// How a quiet start ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuietStart {
    /// Keying was off and is now on.
    Started,
    /// Keying was already on; nothing changed.
    AlreadyOn,
    /// Keying could not start; the reason was said.
    Failed,
}

/// The key's state on the keying thread's clock, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CwKeyState {
    /// The keyer's tone is on now.
    pub tone_on: bool,
    /// When the last tone ended; `None` before the first has ended.
    pub last_tone_end_ms: Option<f64>,
    /// The same clock's reading now.
    pub now_ms: f64,
}

impl CwKeyState {
    /// How long the key has been silent: `None` while a tone is on or
    /// before the first tone has ended.
    pub fn silent_ms(&self) -> Option<f64> {
        if self.tone_on {
            return None;
        }
        self.last_tone_end_ms
            .map(|end| (self.now_ms - end).max(0.0))
    }
}

/// How the keying thread is started; a test passes one that fails.
pub type Spawn = fn(Box<dyn FnOnce() + Send>) -> std::io::Result<std::thread::JoinHandle<()>>;

/// The tone as the keying thread last saw it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ToneState {
    /// The keyer's tone is on.
    pub(crate) on: bool,
    /// When the last tone ended.
    pub(crate) last_end: Option<f64>,
    /// The time of the latest pass.
    pub(crate) pass_ms: f64,
}

/// One contact of one source in the contact filter.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Filtered {
    /// The state last passed on.
    acted: bool,
    /// The state the source gave last.
    real: bool,
    /// The filter time ends; changes before it are held back.
    until_ms: f64,
}

/// The contact filter (beta 7, wave 4, D2 with K4): the first change of a
/// contact passes at once, further changes of that contact are ignored
/// for the filter's time, and when the time ends a state that differs
/// from the one passed on is passed on then. Per source and per contact,
/// before the merge, so one contact's chatter never blocks another. Off
/// (0 ms), every change passes as before and nothing is kept.
#[derive(Debug, Default)]
pub(crate) struct ContactFilter {
    /// The filter time in effect, in milliseconds (already cut to half a
    /// dit at the keying speed).
    ms: f64,
    held: HashMap<(SourceId, Input), Filtered>,
}

impl ContactFilter {
    /// The filter time in effect, in milliseconds.
    #[cfg(test)]
    pub(crate) fn ms(&self) -> f64 {
        self.ms
    }

    /// A new filter time. Set to 0, nothing more is held back.
    pub(crate) fn set_ms(&mut self, ms: f64) {
        self.ms = if ms.is_finite() { ms.max(0.0) } else { 0.0 };
        if self.ms == 0.0 {
            self.held.clear();
        }
    }

    /// A change from a source at `at_ms`: whether it passes now.
    fn admit(&mut self, id: SourceId, input: Input, down: bool, at_ms: f64) -> bool {
        if self.ms <= 0.0 {
            return true;
        }
        let ms = self.ms;
        match self.held.get_mut(&(id, input)) {
            Some(f) if at_ms < f.until_ms => {
                f.real = down;
                false
            }
            Some(f) if f.acted == down => {
                f.real = down;
                false
            }
            Some(f) => {
                *f = Filtered {
                    acted: down,
                    real: down,
                    until_ms: at_ms + ms,
                };
                true
            }
            // Nothing kept: the change passes and starts a filter time
            // (an up passes too, for a hold made before the filter was on).
            None => {
                self.held.insert(
                    (id, input),
                    Filtered {
                        acted: down,
                        real: down,
                        until_ms: at_ms + ms,
                    },
                );
                true
            }
        }
    }

    /// The changes whose filter time has ended by `now_ms` and whose real
    /// state differs from the one passed on, each at the end of its time.
    /// A change passed on this way starts a new filter time.
    pub(crate) fn due(&mut self, now_ms: f64) -> Vec<(SourceId, Input, bool, f64)> {
        let ms = self.ms;
        let mut out = Vec::new();
        self.held.retain(|&(id, input), f| {
            if f.until_ms > now_ms {
                return true;
            }
            if f.real != f.acted {
                out.push((id, input, f.real, f.until_ms));
                f.acted = f.real;
                f.until_ms += ms;
                return true;
            }
            // Settled and up: nothing to keep.
            f.acted
        });
        out.sort_by(|a, b| a.3.total_cmp(&b.3));
        out
    }

    /// When the next filter time ends that would pass a change on.
    pub(crate) fn next_due(&self) -> Option<f64> {
        self.held
            .values()
            .filter(|f| f.real != f.acted)
            .map(|f| f.until_ms)
            .min_by(f64::total_cmp)
    }

    /// Forgets what one source holds: a release that passes straight
    /// through (let go of everything, keying off, focus lost).
    fn clear_source(&mut self, id: SourceId) {
        self.held.retain(|&(source, _), _| source != id);
    }

    /// Forgets one contact in every source: the held-contact limit.
    pub(crate) fn clear_input(&mut self, input: Input) {
        self.held.retain(|&(_, i), _| i != input);
    }
}

/// What the sources and the keying thread share.
pub(crate) struct Shared {
    /// The contact filter, before the merge. Lock order: the filter,
    /// then the merge.
    pub(crate) filter: Mutex<ContactFilter>,
    pub(crate) merge: Mutex<ContactMerge>,
    pub(crate) to_keyer: Sender<ToKeyer>,
    pub(crate) origin: Instant,
    /// Written by the keying thread at each pass.
    pub(crate) tone: Mutex<ToneState>,
    /// Raw contact times before the filter, and the tones' starts, while
    /// the comfort check runs (crate::cw_comfort, K7); `None` otherwise.
    pub(crate) raw: Mutex<Option<crate::cw_comfort::RawRecord>>,
}

impl Shared {
    pub(crate) fn new(to_keyer: Sender<ToKeyer>, origin: Instant) -> Arc<Self> {
        Arc::new(Shared {
            filter: Mutex::default(),
            merge: Mutex::new(ContactMerge::new()),
            to_keyer,
            origin,
            tone: Mutex::default(),
            raw: Mutex::default(),
        })
    }

    /// `at` in milliseconds on the keying clock.
    pub(crate) fn ms(&self, at: Instant) -> f64 {
        ms_since(self.origin, at)
    }
}

/// Milliseconds from `origin` to `at`; zero for a time before it.
pub(crate) fn ms_since(origin: Instant, at: Instant) -> f64 {
    at.saturating_duration_since(origin).as_secs_f64() * 1000.0
}

/// One source's way in. Not `Clone`. Dropping it opens what it holds and
/// removes it from the merge.
pub(crate) struct ContactSource {
    shared: Arc<Shared>,
    id: SourceId,
}

impl std::fmt::Debug for ContactSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContactSource")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl ContactSource {
    pub(crate) fn new(shared: &Arc<Shared>, kind: SourceKind) -> Self {
        let id = lock(&shared.merge).add(kind);
        ContactSource {
            shared: Arc::clone(shared),
            id,
        }
    }

    /// Updates the merge and, when the keyer must see the change, sends
    /// it, both under the lock.
    pub(crate) fn contact(&self, input: Input, down: bool, at: Instant) {
        let mut filter = lock(&self.shared.filter);
        let at_ms = self.shared.ms(at);
        if let Some(r) = lock(&self.shared.raw).as_mut() {
            r.contact(input, down, at_ms);
        }
        if !filter.admit(self.id, input, down, at_ms) {
            return;
        }
        let mut merge = lock(&self.shared.merge);
        if let Some(edge) = merge.set(self.id, input, down, at_ms) {
            let _ = self.shared.to_keyer.send(ToKeyer::Contact(input, edge, at));
        }
    }

    /// Opens every contact this source holds. Passes straight through
    /// the contact filter and clears it.
    pub(crate) fn release_all(&self, at: Instant) {
        let mut filter = lock(&self.shared.filter);
        filter.clear_source(self.id);
        let mut merge = lock(&self.shared.merge);
        for input in merge.release_all(self.id) {
            let _ = self
                .shared
                .to_keyer
                .send(ToKeyer::Contact(input, false, at));
        }
    }

    /// Opens what it holds at `at` and leaves the merge.
    pub(crate) fn close(self, at: Instant) {
        self.release_all(at);
    }
}

impl Drop for ContactSource {
    fn drop(&mut self) {
        let mut filter = lock(&self.shared.filter);
        filter.clear_source(self.id);
        let mut merge = lock(&self.shared.merge);
        let at = Instant::now();
        for input in merge.remove(self.id) {
            let _ = self
                .shared
                .to_keyer
                .send(ToKeyer::Contact(input, false, at));
        }
    }
}

/// Every MIDI input's source, by the input's identity. Clones share one
/// map. Lock order: this map, then the merge.
#[derive(Clone)]
pub(crate) struct MidiSources {
    shared: Arc<Shared>,
    map: Arc<Mutex<HashMap<String, ContactSource>>>,
}

impl MidiSources {
    pub(crate) fn new(shared: &Arc<Shared>) -> Self {
        MidiSources {
            shared: Arc::clone(shared),
            map: Arc::default(),
        }
    }

    /// A contact from the input `port_id`. Makes its source at the first
    /// one. Called on the input's driver thread; quick.
    pub(crate) fn contact(&self, port_id: &str, input: Input, down: bool, at: Instant) {
        let mut map = lock(&self.map);
        let source = map
            .entry(port_id.to_owned())
            .or_insert_with(|| ContactSource::new(&self.shared, SourceKind::Midi));
        source.contact(input, down, at);
    }

    /// The input is gone: its source is dropped.
    pub(crate) fn left(&self, port_id: &str, at: Instant) {
        let gone = lock(&self.map).remove(port_id);
        if let Some(s) = gone {
            s.close(at);
        }
    }

    /// Every MIDI source opens what it holds, and stays.
    pub(crate) fn release_all(&self, at: Instant) {
        for s in lock(&self.map).values() {
            s.release_all(at);
        }
    }

    /// Every MIDI source is dropped.
    pub(crate) fn clear(&self, at: Instant) {
        let mut map = lock(&self.map);
        for (_, s) in map.drain() {
            s.close(at);
        }
    }
}

/// A source's news for the app. Crate-private: no frontend sees it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SourceStatus {
    /// A hold passed its kind's limit and was opened.
    HeldTooLong(SourceKind),
}

/// The keys and the mouse as frontends hand them on, kept apart from
/// keying itself: a taken key is remembered after keying turns off, so
/// its release is still taken (the sources spec's R24).
#[derive(Debug, Default)]
pub(crate) struct CwInput {
    pub(crate) keys: KeyAdapter,
    pub(crate) mouse: MouseAdapter,
    /// What the frontend said it can report; `None` until it said.
    pub(crate) frontend: Option<CwFrontend>,
    /// Keying runs with no thread, on the times given (tests).
    pub(crate) stepped: bool,
    /// The terminal's "none" line was said in this run.
    pub(crate) said_none: bool,
    /// The terminal's "all" line was said in this run.
    pub(crate) said_all: bool,
    /// `speech.cw.mouse_keying` as last followed.
    pub(crate) mouse_wanted: bool,
    /// The key in use whose settings are in effect, while settings per
    /// key are on (D9); `None` until it is known.
    pub(crate) profile_key: Option<String>,
    /// Tap keying's state (crate::cw_tap).
    pub(crate) tap: crate::cw_tap::TapState,
}

impl CwInput {
    /// What the frontend can report, or nothing.
    pub(crate) fn frontend(&self) -> CwFrontend {
        self.frontend.unwrap_or_default()
    }
}

/// The keyboard keys `settings` and `frontend` make live.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct KeyChoice {
    /// The live map; `None` when no keyboard key keys.
    pub(crate) map: Option<KeyMap>,
    /// Each faulty key once: its message and the name as given.
    pub(crate) faults: Vec<(&'static str, String)>,
    /// Some keyboard key is chosen, live or not.
    pub(crate) any_chosen: bool,
    /// The only keys chosen were Control keys, and the frontend reports
    /// none (a terminal).
    pub(crate) only_control_dropped: bool,
}

/// The live key map and the faults of the choice (the sources spec's R15,
/// R18 to R20 and R57).
pub(crate) fn key_map(settings: &Settings, frontend: CwFrontend) -> KeyChoice {
    let cw = &settings.speech.cw;
    let swap = cw.swap_paddles;
    let mut faults = Vec::new();
    let chosen = match cw.keys_preset {
        CwKeys::ControlAndBrackets => KeyMap::control_and_brackets(swap),
        CwKeys::Control => KeyMap::control(swap),
        CwKeys::Brackets => KeyMap::brackets(swap),
        CwKeys::Off => KeyMap::default(),
        CwKeys::Custom => {
            let mut map = KeyMap {
                swap,
                ..KeyMap::default()
            };
            let own = [
                (&cw.keys_dit, Input::Dit),
                (&cw.keys_dah, Input::Dah),
                (&cw.keys_straight, Input::Straight),
            ];
            for (name, input) in own {
                let name = name.trim();
                if name.is_empty() || name.eq_ignore_ascii_case("none") {
                    continue;
                }
                match KeyName::parse(name) {
                    Ok(k) => match input {
                        Input::Dit => map.dit.push(k),
                        Input::Dah => map.dah.push(k),
                        Input::Straight => map.straight.push(k),
                    },
                    Err(KeyNameError::Refused) => faults.push(("cw-keys-refused", name.to_owned())),
                    Err(KeyNameError::Unknown) => faults.push(("cw-keys-unknown", name.to_owned())),
                }
            }
            for k in map.shared() {
                faults.push(("cw-keys-shared", k.as_str().to_owned()));
            }
            map
        }
    };
    let any_chosen = !chosen.is_empty();
    let (live, only_control_dropped) = if frontend.control_keys {
        (chosen, false)
    } else {
        let without = chosen.without_control();
        let dropped = chosen.has_control() && without.is_empty();
        (without, dropped)
    };
    // Where key releases are not real, only keys that tap key: a press
    // alone is all they need (crate::cw_tap, R4).
    let live = if frontend.key_releases == Releases::NotReal {
        crate::cw_tap::tapping_only(settings, &live)
    } else {
        live
    };
    let map = (!live.is_empty()).then_some(live);
    KeyChoice {
        map,
        faults,
        any_chosen,
        only_control_dropped,
    }
}

/// Whether mouse buttons key, and with which swap.
pub(crate) fn mouse_choice(settings: &Settings, frontend: CwFrontend) -> Option<bool> {
    let cw = &settings.speech.cw;
    (cw.mouse_keying && frontend.mouse).then_some(cw.swap_paddles)
}

impl App {
    /// What the frontend can report. Called at start, and again when the
    /// frontend learns more. While keying is on, the keys and the mouse
    /// follow at once.
    pub fn set_cw_frontend(&mut self, can: CwFrontend) {
        self.cw_input.frontend = Some(can);
        let now = self.cw_keying_clock_now();
        let _ = self.cw_sources_follow(now);
    }

    /// The terminal's "keys cannot key here", for a frontend that found
    /// it out after keying turned on: `None` when it was said already in
    /// this run, here or in the keying-on message, so it is said once.
    pub fn cw_keys_refused_line(&mut self) -> Option<String> {
        if std::mem::replace(&mut self.cw_input.said_none, true) {
            return None;
        }
        // Keys that tap still key there (crate::cw_tap).
        if self.cw_key_choice().map.is_some() {
            return Some(self.msg("cw-tap-terminal-only"));
        }
        Some(self.msg("cw-keys-terminal-none"))
    }

    /// True while `key` is a live Morse key.
    pub fn cw_key_chosen(&self, key: KeyName) -> bool {
        self.cw_input.keys.chosen(key).is_some()
    }

    /// True while keyboard keys key.
    pub fn cw_keys_live(&self) -> bool {
        self.cw_keying.is_some() && self.cw_input.keys.live()
    }

    /// True while mouse buttons key.
    pub fn cw_mouse_live(&self) -> bool {
        (self.cw_keying.is_some() && self.cw_input.mouse.live()) || self.cw_setup_wants_mouse()
    }

    /// One key event from a frontend: hand it on, hand it on changed, or
    /// give it to nothing else, as the verdict says. `key` is `None` for
    /// a key outside the list of Morse key names.
    pub fn cw_key(
        &mut self,
        key: Option<KeyName>,
        phase: KeyPhase,
        mods: KeyMods,
        at: Instant,
    ) -> KeyVerdict {
        if let Some(v) = self.cw_setup_key(key, phase, mods, at) {
            return v;
        }
        // A key that taps never reaches the contact path (crate::cw_tap).
        if let Some(v) = self.cw_tap_key(key, phase, mods, at) {
            self.cw_keying_step(at);
            return v;
        }
        let (verdict, change) = self.cw_input.keys.event(key, phase, mods);
        if let Some((input, true)) = change {
            self.cw_comfort_key_seen(input);
        }
        if let (Some((input, down)), Some(k)) = (change, self.cw_keying.as_ref()) {
            k.keys.contact(input, down, at);
        }
        self.cw_keying_step(at);
        verdict
    }

    /// One mouse button event (`None`: a button that is not named). True
    /// when it is taken.
    pub fn cw_mouse(&mut self, button: Option<MouseButton>, down: bool, at: Instant) -> bool {
        if let Some(t) = self.cw_setup_mouse(button, down, at) {
            return t;
        }
        let (taken, changes) = self.cw_input.mouse.button(button, down);
        if let Some(k) = self.cw_keying.as_ref() {
            for (input, down) in changes {
                k.mouse.contact(input, down, at);
            }
        }
        self.cw_keying_step(at);
        taken
    }

    /// The mouse buttons now down, left, right, middle, from an event that
    /// carries them: a contact held by a button no longer down opens.
    pub fn cw_mouse_seen(&mut self, down: [bool; 3], at: Instant) {
        let changes = self.cw_input.mouse.seen(down);
        if let Some(k) = self.cw_keying.as_ref() {
            for (input, down) in changes {
                k.mouse.contact(input, down, at);
            }
        }
        self.cw_keying_step(at);
    }

    /// The window or terminal lost focus: the keys and the mouse open
    /// what they hold and forget every taken key and button.
    pub fn cw_focus_lost(&mut self, at: Instant) {
        self.cw_input.keys.forget();
        self.cw_input.mouse.forget();
        if let Some(k) = self.cw_keying.as_ref() {
            k.keys.release_all(at);
            k.mouse.release_all(at);
        }
        // Nothing tapped sounds after the focus went (R3).
        self.cw_tap_flush(at);
        self.cw_keying_step(at);
    }

    /// True while any source holds `input` (tests).
    #[doc(hidden)]
    pub fn cw_contact_closed(&self, input: Input) -> bool {
        self.cw_keying
            .as_ref()
            .is_some_and(|k| lock(&k.shared.merge).closed(input))
    }

    /// The keys and the mouse follow the settings and the frontend. A
    /// source whose mapping changed opens what it holds first. Returns
    /// whether the mouse started (`Some(true)`) or stopped (`Some(false)`)
    /// keying.
    pub(crate) fn cw_sources_follow(&mut self, at: Instant) -> Option<bool> {
        let Some(k) = self.cw_keying.as_ref() else {
            self.cw_input.keys.set_map(None);
            self.cw_input.mouse.set_on(None);
            self.cw_tap_follow(at, false);
            return None;
        };
        let choice = self.cw_key_choice();
        let frontend = self.cw_input.frontend();
        if self.cw_input.keys.map() != choice.map.as_ref() {
            k.keys.release_all(at);
            self.cw_input.keys.set_map(choice.map);
        }
        self.cw_tap_follow(at, true);
        let k = self.cw_keying.as_ref()?;
        let mouse = mouse_choice(&self.settings, frontend);
        let was = self.cw_input.mouse.live();
        if self.cw_input.mouse.on() != mouse {
            k.mouse.release_all(at);
            self.cw_input.mouse.set_on(mouse);
        }
        let now = self.cw_input.mouse.live();
        (was != now).then_some(now)
    }

    /// The keyboard keys that key now: [`key_map`] for the frontend.
    pub(crate) fn cw_key_choice(&self) -> KeyChoice {
        key_map(&self.settings, self.cw_input.frontend())
    }

    /// Mouse keying is set, but the frontend routes no mouse button to
    /// keying, so the mouse cannot key here.
    pub(crate) fn cw_mouse_unrouted(&self) -> bool {
        self.settings.speech.cw.mouse_keying && !self.cw_input.frontend().mouse
    }

    /// The mouse keying command: flips `speech.cw.mouse_keying`, which is
    /// saved and takes effect at once.
    pub(crate) fn cw_mouse_keying_toggle(&mut self) -> Vec<Effect> {
        let on = !self.settings.speech.cw.mouse_keying;
        if let Err(e) = self.set_setting("speech.cw.mouse_keying", serde_json::Value::Bool(on)) {
            self.warn(&e);
            return vec![Effect::Redraw];
        }
        // While keying is on, the change itself says the mouse started or
        // stopped (crate::cw_keying).
        if self.cw_keying.is_none() {
            let id = if !on {
                "cw-mouse-off"
            } else if self.cw_mouse_unrouted() {
                "cw-mouse-not-routed"
            } else {
                "cw-mouse-set"
            };
            let msg = self.msg(id);
            self.tell(&msg);
        }
        vec![Effect::Redraw]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A filter of `ms` and one source in it.
    fn filter(ms: f64) -> (ContactFilter, SourceId, SourceId) {
        let mut merge = ContactMerge::new();
        let (a, b) = (merge.add(SourceKind::Keys), merge.add(SourceKind::Midi));
        let mut f = ContactFilter::default();
        f.set_ms(ms);
        (f, a, b)
    }

    /// D2: chatter within the time is one press; a release hidden in
    /// the time is passed on when it ends.
    #[test]
    fn the_filter_takes_one_press_from_chatter() {
        let (mut f, a, _) = filter(10.0);
        assert!(f.admit(a, Input::Dit, true, 0.0));
        assert!(!f.admit(a, Input::Dit, false, 2.0));
        assert!(!f.admit(a, Input::Dit, true, 3.0));
        assert_eq!(f.next_due(), None, "settled down: nothing to pass");
        assert!(f.due(10.0).is_empty());
        // A later real release passes at once.
        assert!(f.admit(a, Input::Dit, false, 50.0));
        // A touch shorter than the time: one press, and its release at
        // the end of the time.
        assert!(f.admit(a, Input::Dit, true, 100.0));
        assert!(!f.admit(a, Input::Dit, false, 104.0));
        assert_eq!(f.next_due(), Some(110.0));
        assert!(f.due(109.0).is_empty());
        assert_eq!(f.due(110.0), [(a, Input::Dit, false, 110.0)]);
        assert_eq!(f.next_due(), None);
    }

    /// Each source and contact has its own time; 0 passes everything.
    #[test]
    fn the_filter_is_per_source_and_contact_and_off_at_zero() {
        let (mut f, a, b) = filter(10.0);
        assert!(f.admit(a, Input::Dit, true, 0.0));
        assert!(f.admit(a, Input::Dah, true, 1.0), "another contact");
        assert!(f.admit(b, Input::Dit, true, 2.0), "another source");
        // An up with nothing kept passes (a hold from before).
        assert!(f.admit(b, Input::Straight, false, 3.0));
        // Let go of everything clears one source.
        assert!(!f.admit(a, Input::Dit, false, 4.0));
        f.clear_source(a);
        assert!(f.next_due().is_none());
        assert!(f.admit(a, Input::Dit, true, 5.0));
        f.clear_input(Input::Dit);
        assert!(f.admit(b, Input::Dit, false, 6.0));
        let (mut off, a, _) = filter(0.0);
        for (i, down) in [true, false, true, false].into_iter().enumerate() {
            assert!(off.admit(a, Input::Dit, down, i as f64));
        }
        assert!(off.held.is_empty() && off.next_due().is_none());
    }

    fn frontend(releases: Releases, control: bool) -> CwFrontend {
        CwFrontend {
            key_releases: releases,
            control_keys: control,
            mouse: true,
            terminal: !control,
        }
    }

    #[test]
    fn key_map_follows_the_settings_and_the_frontend() {
        let mut s = Settings::default();
        let app = CwFrontend::app();
        // The default: Control and brackets, as today.
        let c = key_map(&s, app);
        assert_eq!(c.map, Some(KeyMap::control_and_brackets(false)));
        assert!(c.faults.is_empty() && c.any_chosen);
        // A terminal: the Control keys are left out.
        let term = frontend(Releases::Unproven, false);
        assert_eq!(key_map(&s, term).map, Some(KeyMap::brackets(false)));
        // No real releases: no keyboard key keys.
        let none = frontend(Releases::NotReal, true);
        assert_eq!(key_map(&s, none).map, None);
        // Nothing said by a frontend: nothing keys.
        assert_eq!(key_map(&s, CwFrontend::default()).map, None);
        // Control alone in a terminal keys nothing and says why.
        s.speech.cw.keys_preset = CwKeys::Control;
        let c = key_map(&s, term);
        assert_eq!(c.map, None);
        assert!(c.only_control_dropped);
        // Off.
        s.speech.cw.keys_preset = CwKeys::Off;
        let c = key_map(&s, app);
        assert_eq!(c.map, None);
        assert!(!c.any_chosen);
        // Own keys, in any case, with each fault named once.
        s.speech.cw.keys_preset = CwKeys::Custom;
        s.speech.cw.keys_dit = " keyz ".into();
        s.speech.cw.keys_dah = "Banana".into();
        s.speech.cw.keys_straight = "CapsLock".into();
        s.speech.cw.swap_paddles = true;
        let c = key_map(&s, app);
        let map = c.map.unwrap();
        assert_eq!(map.dit, [KeyName::parse("KeyZ").unwrap()]);
        assert!(map.swap);
        assert_eq!(
            c.faults,
            [
                ("cw-keys-unknown", "Banana".to_owned()),
                ("cw-keys-refused", "CapsLock".to_owned()),
            ]
        );
        // A key named twice keys the first contact and is said.
        s.speech.cw.keys_dah = "KeyZ".into();
        s.speech.cw.keys_straight = "none".into();
        let c = key_map(&s, app);
        assert_eq!(c.faults, [("cw-keys-shared", "KeyZ".to_owned())]);
        // Three times none: nothing keys, nothing is wrong.
        s.speech.cw.keys_dit = "none".into();
        s.speech.cw.keys_dah = String::new();
        let c = key_map(&s, app);
        assert_eq!(c.map, None);
        assert!(c.faults.is_empty());
    }

    /// The must fix M1 on the settings screen: "off" typed in any letter
    /// case is the off choice, saved as "off", and never matched against
    /// an input's name, even one that holds the word.
    #[test]
    fn off_typed_in_any_case_never_chooses_an_input() {
        use crate::cw_midi::MidiPort;
        let takeoff = MidiPort {
            id: "usb-7".into(),
            name: "Takeoff".into(),
        };
        for typed in ["OFF", "Off", " off "] {
            let mut app = App::new(crate::AppConfig::for_tests());
            app.set_device_lists(vec![takeoff.clone()]);
            app.set_setting("speech.cw.midi_input", serde_json::json!(typed))
                .unwrap();
            let cw = &app.settings.speech.cw;
            assert_eq!(cw.midi_input, "off", "{typed:?}");
            assert_eq!(cw.midi_input_name, "", "{typed:?}");
            // Shown as off: no row reads "not connected".
            let schema = app.settings_schema();
            let s = schema.get("speech.cw.midi_input").unwrap();
            let crate::settings_schema::SettingKind::Choice { choices, .. } = &s.kind else {
                panic!("not a choice");
            };
            assert!(
                !choices.iter().any(|c| c.label.starts_with("not connected")),
                "{typed:?}: {choices:?}"
            );
            assert!(
                choices.iter().filter(|c| c.value == "off").count() == 1,
                "{choices:?}"
            );
        }
        // A real part of the name still chooses the input.
        let mut app = App::new(crate::AppConfig::for_tests());
        app.set_device_lists(vec![takeoff]);
        app.set_setting("speech.cw.midi_input", serde_json::json!("take"))
            .unwrap();
        assert_eq!(app.settings.speech.cw.midi_input, "usb-7");
    }

    #[test]
    fn each_kind_has_its_limit_and_its_name() {
        assert_eq!(held_limit_ms(SourceKind::Keys), HELD_LIMIT_MS);
        assert_eq!(held_limit_ms(SourceKind::Mouse), HELD_LIMIT_MS);
        assert_eq!(held_limit_ms(SourceKind::Midi), DEVICE_HELD_LIMIT_MS);
        assert_eq!(kind_message(SourceKind::Serial), "cw-source-kind-serial");
    }

    #[test]
    fn silence_is_measured_only_after_a_tone() {
        let s = CwKeyState {
            tone_on: false,
            last_tone_end_ms: Some(100.0),
            now_ms: 350.0,
        };
        assert_eq!(s.silent_ms(), Some(250.0));
        let on = CwKeyState { tone_on: true, ..s };
        assert_eq!(on.silent_ms(), None);
        let never = CwKeyState {
            last_tone_end_ms: None,
            ..s
        };
        assert_eq!(never.silent_ms(), None);
    }
}
