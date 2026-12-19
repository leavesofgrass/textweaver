//! Lists of devices for the settings rows that choose one: the MIDI
//! inputs keying listens to (`[speech.cw] midi_input`) and the sound
//! devices speech plays on (`[speech] output_device`).
//!
//! A list is read on a helper thread, one reading at a time, and never on
//! the thread that draws the app, since listing devices can block. The
//! settings rows read the last good copy ([`DeviceList::items`]). A
//! reading is asked for when the settings screen opens and after the row
//! is changed; until a frontend calls [`App::use_system_devices`], no list
//! is ever read, so tests never list this computer's devices.
//!
//! A reading that fails keeps the last good list, and one still under way
//! after [`DEVICE_LIST_LIMIT`] is said once, so no wait is silent.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use textweaver_lexicon::args;

use crate::app::App;
use crate::command::Effect;
use crate::cw_midi::{MidiInputs, MidiPort};
use textweaver_engines::OutputDevice;

/// How long a reading may be under way before it is said to give no
/// answer.
pub const DEVICE_LIST_LIMIT: Duration = Duration::from_secs(10);

/// The settings whose choices come from a device list: a frontend that
/// keeps a copy of the schema takes these rows again when a list changes
/// ([`App::device_lists_generation`]).
pub const DEVICE_ROWS: [&str; 2] = [MIDI_ROW, OUTPUT_ROW];

/// The row that chooses keying's MIDI input.
const MIDI_ROW: &str = "speech.cw.midi_input";

/// The row that chooses the sound device.
const OUTPUT_ROW: &str = "speech.output_device";

/// Where a list's reading stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListRead {
    /// Never asked for, or never to be read.
    NotAsked,
    /// The first reading is under way.
    Reading,
    /// The last reading gave a list.
    Read,
    /// The last reading failed, with the system's words.
    Failed(String),
    /// A reading has been under way for [`DEVICE_LIST_LIMIT`].
    NoAnswer,
}

type Reader<T> = Arc<dyn Fn() -> Result<Vec<T>, String> + Send + Sync>;

/// A list of devices read off the app's thread, and its last reading.
pub struct DeviceList<T> {
    shared: Arc<Mutex<State<T>>>,
    read: Option<Reader<T>>,
}

struct State<T> {
    items: Vec<T>,
    /// A reading is under way.
    reading: bool,
    /// When `state` first saw the reading under way.
    seen_reading_at: Option<Instant>,
    /// A reading ever gave a list.
    read_once: bool,
    /// The last reading's failure, when it failed.
    failed: Option<String>,
    /// A reading changed the list since `take_changed` last looked.
    changed: bool,
}

impl<T> Default for State<T> {
    fn default() -> Self {
        State {
            items: Vec::new(),
            reading: false,
            seen_reading_at: None,
            read_once: false,
            failed: None,
            changed: false,
        }
    }
}

impl<T> std::fmt::Debug for DeviceList<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceList")
            .field("read", &self.read.is_some())
            .finish_non_exhaustive()
    }
}

impl<T: Clone + PartialEq + Send + 'static> DeviceList<T> {
    /// `read` lists the devices. It runs on a helper thread only.
    pub fn new(read: impl Fn() -> Result<Vec<T>, String> + Send + Sync + 'static) -> Self {
        DeviceList {
            shared: Arc::default(),
            read: Some(Arc::new(read)),
        }
    }

    /// A list that is never read.
    pub fn none() -> Self {
        DeviceList {
            shared: Arc::default(),
            read: None,
        }
    }

    /// A list with a fixed reading (tests).
    pub fn fixed(items: Vec<T>) -> Self {
        let list = Self::none();
        {
            let mut st = list.state_lock();
            st.items = items;
            st.read_once = true;
        }
        list
    }

    /// A list being read since `since`, with no list yet, never ending
    /// (tests).
    pub fn reading_since(since: Instant) -> Self {
        let list = Self::none();
        {
            let mut st = list.state_lock();
            st.reading = true;
            st.seen_reading_at = Some(since);
        }
        list
    }

    /// A list whose reading failed with `error`, with no list (tests).
    pub fn failed_with(error: &str) -> Self {
        let list = Self::none();
        list.state_lock().failed = Some(error.to_owned());
        list
    }

    fn state_lock(&self) -> MutexGuard<'_, State<T>> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Asks for a reading, unless one is under way or the list is never
    /// read. `woken` runs on the helper thread when the reading has ended.
    pub fn refresh(&self, woken: impl FnOnce() + Send + 'static) {
        let Some(read) = self.read.clone() else {
            return;
        };
        {
            let mut st = self.state_lock();
            if st.reading {
                return;
            }
            st.reading = true;
            st.seen_reading_at = None;
        }
        let shared = Arc::clone(&self.shared);
        let spawned = std::thread::Builder::new()
            .name("device-list".into())
            .spawn(move || {
                let got = read();
                {
                    let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
                    st.reading = false;
                    st.seen_reading_at = None;
                    match got {
                        Ok(items) => {
                            if !st.read_once || items != st.items {
                                st.changed = true;
                            }
                            st.items = items;
                            st.read_once = true;
                            st.failed = None;
                        }
                        Err(e) => {
                            log::warn!("cannot read a list of devices: {e}");
                            st.failed = Some(e);
                        }
                    }
                }
                woken();
            });
        if let Err(e) = spawned {
            let mut st = self.state_lock();
            st.reading = false;
            st.failed = Some(format!("cannot start a thread: {e}"));
        }
    }

    /// The last good reading. Empty before the first.
    pub fn items(&self) -> Vec<T> {
        self.state_lock().items.clone()
    }

    /// Where the reading stands at `now`. The first call that finds a
    /// reading under way starts its [`DEVICE_LIST_LIMIT`].
    pub fn state(&self, now: Instant) -> ListRead {
        let mut st = self.state_lock();
        if st.reading {
            let since = *st.seen_reading_at.get_or_insert(now);
            if now.saturating_duration_since(since) >= DEVICE_LIST_LIMIT {
                return ListRead::NoAnswer;
            }
            if !st.read_once && st.failed.is_none() {
                return ListRead::Reading;
            }
        }
        match (&st.failed, st.read_once) {
            (Some(e), _) => ListRead::Failed(e.clone()),
            (None, true) => ListRead::Read,
            (None, false) => ListRead::NotAsked,
        }
    }

    /// True when a reading ever gave a list (a fixed list counts).
    pub fn has_list(&self) -> bool {
        self.state_lock().read_once
    }

    /// True once after each reading that changed the list.
    pub fn take_changed(&self) -> bool {
        std::mem::take(&mut self.state_lock().changed)
    }
}

/// The lists the settings rows show.
#[derive(Debug)]
pub(crate) struct DeviceLists {
    /// The MIDI inputs (`[speech.cw] midi_input`).
    pub midi: DeviceList<MidiPort>,
    /// "No answer" was said for the reading under way.
    pub midi_no_answer_told: bool,
    /// The sound devices (`[speech] output_device`).
    pub output: DeviceList<OutputDevice>,
    /// "No answer" was said for the sound devices' reading under way.
    pub output_no_answer_told: bool,
    /// Counts the readings that changed a list, so a frontend that shows
    /// a device row knows when to build it again.
    pub generation: u64,
    /// The lists are the system's ([`App::use_system_devices`]).
    pub system: bool,
}

impl Default for DeviceLists {
    fn default() -> Self {
        DeviceLists {
            midi: DeviceList::none(),
            midi_no_answer_told: false,
            output: DeviceList::none(),
            output_no_answer_told: false,
            generation: 0,
            system: false,
        }
    }
}

impl App {
    /// The device lists come from the system from now on. Called once, by
    /// the terminal reader's and the window's own start (`launch` and the
    /// window's `run`), never by the code tests build the app with, so no
    /// test lists this computer's devices. Nothing is read here: a list is
    /// read when Settings opens and after its row is changed.
    pub fn use_system_devices(&mut self) {
        self.device_lists.midi = match MidiInputs::system() {
            Some(inputs) => DeviceList::new(move || inputs.ports()),
            None => DeviceList::none(),
        };
        self.device_lists.output = DeviceList::new(textweaver_engines::output_devices);
        self.device_lists.system = true;
    }

    /// True once [`use_system_devices`](Self::use_system_devices) was
    /// called: the device rows and keying may reach this computer's MIDI.
    pub fn uses_system_devices(&self) -> bool {
        self.device_lists.system
    }

    /// Fixed device lists (tests).
    pub fn set_device_lists(&mut self, midi: Vec<MidiPort>) {
        self.device_lists.midi = DeviceList::fixed(midi);
        self.device_lists.generation += 1;
    }

    /// Tests: the MIDI copy as being read since `since`, with no list yet.
    /// `state(now)` then gives `Reading`, and `NoAnswer` after the limit.
    pub fn set_midi_list_reading(&mut self, since: Instant) {
        self.device_lists.midi = DeviceList::reading_since(since);
        self.device_lists.generation += 1;
    }

    /// Tests: the MIDI copy as failed, with this error.
    pub fn set_midi_list_failed(&mut self, error: &str) {
        self.device_lists.midi = DeviceList::failed_with(error);
        self.device_lists.generation += 1;
    }

    /// A fixed list of sound devices (tests).
    pub fn set_output_devices(&mut self, devices: Vec<OutputDevice>) {
        self.device_lists.output = DeviceList::fixed(devices);
        self.device_lists.generation += 1;
    }

    /// Goes up each time a reading changed a device list: a frontend that
    /// shows a device row builds it again from
    /// [`settings_schema`](Self::settings_schema) when this has changed.
    pub fn device_lists_generation(&self) -> u64 {
        self.device_lists.generation
    }

    /// Asks for a new reading of the lists. The MIDI list is read only
    /// while Morse code features are on: off, no MIDI is reached (beta 8).
    pub fn refresh_device_lists(&self) {
        if self.morse_features_shown() {
            let wake = self.wake.clone();
            self.device_lists.midi.refresh(move || wake.wake());
        }
        let wake = self.wake.clone();
        self.device_lists.output.refresh(move || wake.wake());
    }

    /// Where the list behind the device row `path` stands at `now`.
    fn device_list_state(&self, path: &str, now: Instant) -> ListRead {
        if path == OUTPUT_ROW {
            self.device_lists.output.state(now)
        } else {
            self.device_lists.midi.state(now)
        }
    }

    /// What a change of the device row `path` adds to what is said, when
    /// its list is not there: still reading, failed, or no answer.
    pub(crate) fn device_list_note(&self, path: &str, now: Instant) -> Option<String> {
        match self.device_list_state(path, now) {
            ListRead::Reading => Some(self.msg("settings-device-list-reading")),
            ListRead::Failed(e) => {
                let e = e.trim().trim_end_matches('.').to_owned();
                Some(self.msg_args("settings-device-list-failed", &args!["error" => e]))
            }
            ListRead::NoAnswer => Some(self.no_answer_message()),
            ListRead::NotAsked | ListRead::Read => None,
        }
    }

    fn no_answer_message(&self) -> String {
        self.msg_args(
            "settings-device-list-no-answer",
            &args!["seconds" => DEVICE_LIST_LIMIT.as_secs() as i64],
        )
    }

    /// Called from `tick_effects`: redraws after a reading that changed a
    /// list; tells a reading that passed its limit, once, and only while
    /// the settings screen shows the row (otherwise the next change of the
    /// row says it, so it is never said out of context).
    pub(crate) fn device_lists_tick(&mut self, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        // Both lists are always asked: `take_changed` resets each one.
        let midi_changed = self.device_lists.midi.take_changed();
        let output_changed = self.device_lists.output.take_changed();
        if midi_changed || output_changed {
            self.device_lists.generation += 1;
            effects.extend(self.settings_lists_changed());
            effects.push(Effect::Redraw);
        }
        let midi_late = self.device_lists.midi.state(now) == ListRead::NoAnswer;
        let output_late = self.device_lists.output.state(now) == ListRead::NoAnswer;
        let showing = self.settings_screen.is_some();
        let mut tell = false;
        if midi_late {
            if !self.device_lists.midi_no_answer_told && showing {
                self.device_lists.midi_no_answer_told = true;
                tell = true;
            }
        } else {
            self.device_lists.midi_no_answer_told = false;
        }
        if output_late {
            if !self.device_lists.output_no_answer_told && showing {
                self.device_lists.output_no_answer_told = true;
                tell = true;
            }
        } else {
            self.device_lists.output_no_answer_told = false;
        }
        if tell {
            // Said once, even when both lists are late together.
            let msg = self.no_answer_message();
            self.tell(&msg);
            effects.push(Effect::Redraw);
        }
        effects
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::channel;

    use super::*;

    fn port(id: &str) -> MidiPort {
        MidiPort {
            id: id.into(),
            name: id.into(),
        }
    }

    type Reading = Result<Vec<MidiPort>, String>;
    type Gated = (
        DeviceList<MidiPort>,
        std::sync::mpsc::Sender<Reading>,
        Arc<AtomicUsize>,
    );

    /// A reading that waits until the test lets it go, and counts calls.
    struct Gate {
        calls: Arc<AtomicUsize>,
        go: Arc<Mutex<std::sync::mpsc::Receiver<Reading>>>,
    }

    fn gated() -> Gated {
        let (tx, rx) = channel();
        let gate = Gate {
            calls: Arc::default(),
            go: Arc::new(Mutex::new(rx)),
        };
        let calls = Arc::clone(&gate.calls);
        let list = DeviceList::new(move || {
            gate.calls.fetch_add(1, Ordering::SeqCst);
            gate.go
                .lock()
                .unwrap()
                .recv()
                .unwrap_or_else(|_| Err("closed".into()))
        });
        (list, tx, calls)
    }

    fn woken() -> (
        impl FnOnce() + Send + 'static,
        std::sync::mpsc::Receiver<()>,
    ) {
        let (tx, rx) = channel();
        (move || tx.send(()).unwrap(), rx)
    }

    #[test]
    fn a_reading_runs_off_the_callers_thread() {
        let here = std::thread::current().id();
        let seen = Arc::new(Mutex::new(None));
        let s = Arc::clone(&seen);
        let list = DeviceList::new(move || {
            *s.lock().unwrap() = Some(std::thread::current().id());
            Ok(vec![port("a")])
        });
        let (w, done) = woken();
        list.refresh(w);
        done.recv().unwrap();
        assert!(seen.lock().unwrap().is_some_and(|t| t != here));
        assert_eq!(list.items(), vec![port("a")]);
        assert!(list.take_changed());
        assert!(!list.take_changed());
    }

    #[test]
    fn items_do_not_wait_for_a_reading() {
        let (list, go, _) = gated();
        let (w, done) = woken();
        list.refresh(w);
        assert!(list.items().is_empty());
        assert_eq!(list.state(Instant::now()), ListRead::Reading);
        go.send(Ok(vec![port("a")])).unwrap();
        done.recv().unwrap();
        assert_eq!(list.state(Instant::now()), ListRead::Read);
    }

    #[test]
    fn one_reading_at_a_time() {
        let (list, go, calls) = gated();
        let (w, done) = woken();
        list.refresh(w);
        list.refresh(|| {});
        list.refresh(|| {});
        go.send(Ok(vec![])).unwrap();
        done.recv().unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_list_that_is_none_is_never_read() {
        let list: DeviceList<MidiPort> = DeviceList::none();
        list.refresh(|| panic!("never woken"));
        assert_eq!(list.state(Instant::now()), ListRead::NotAsked);
        assert!(list.items().is_empty());
    }

    #[test]
    fn a_failed_reading_keeps_the_last_good_list() {
        let (list, go, _) = gated();
        let (w, done) = woken();
        list.refresh(w);
        go.send(Ok(vec![port("a")])).unwrap();
        done.recv().unwrap();
        let (w, done) = woken();
        list.refresh(w);
        go.send(Err("no MIDI service".into())).unwrap();
        done.recv().unwrap();
        assert_eq!(list.items(), vec![port("a")]);
        assert_eq!(
            list.state(Instant::now()),
            ListRead::Failed("no MIDI service".into())
        );
    }

    #[test]
    fn a_reading_with_no_answer_ends_after_10_seconds() {
        let (list, go, _) = gated();
        let (w, done) = woken();
        list.refresh(w);
        let t0 = Instant::now();
        assert_eq!(list.state(t0), ListRead::Reading);
        assert_eq!(list.state(t0 + Duration::from_secs(9)), ListRead::Reading);
        assert_eq!(list.state(t0 + DEVICE_LIST_LIMIT), ListRead::NoAnswer);
        go.send(Ok(vec![])).unwrap();
        done.recv().unwrap();
    }
}
