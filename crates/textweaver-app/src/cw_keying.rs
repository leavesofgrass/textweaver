//! CW keying: Morse code from a key or paddle, typed at the cursor.
//!
//! **A mode, turned on and off** by the CW keying command (Alt+Shift+F11),
//! so ordinary typing is never taken by surprise. It needs no edit mode
//! and stays on until it is turned off. While it is on:
//!
//! - **Every way of keying is a setting** (crate::cw_source): MIDI key
//!   adapters (the N6ARA TinyMIDI, the CTR2 MIDI) through crate::cw_midi,
//!   with "off" for none; the keyboard keys chosen in `[speech.cw]
//!   keys_preset` (Left and Right Control for the VBand and Vail
//!   adapters, `[` and `]` for the TinyMIDI in keyboard mode, or keys of
//!   the owner's own); and the mouse buttons, when `mouse_keying` is on.
//!   Each is a source of contacts, and the keyer sees a contact closed
//!   while any source holds it.
//! - **textweaver does the keying** on its own thread, on the clock: the
//!   keyer of `[speech.cw] keyer` (iambic B by default, iambic A,
//!   ultimatic, single lever, bug or straight) at the keying speed, and
//!   the decoder, which adapts to the operator's speed, both in
//!   [`KeyingCore`]. Time enters at one place, the pass
//!   ([`KeyingLoop::pass`]), which reads no clock.
//! - **The sidetone**, a tone at `[speech.cw] sidetone_hz` and the CW
//!   level, follows the key when `[speech.cw] sidetone` is on and the speech
//!   engine plays its own audio (it uses the same output; never in
//!   tests).
//! - **Decoded characters are typed** at the cursor, letters in lower
//!   case, with a space when the silence after a character is as long as
//!   the word gap. Prosigns without a character of their own are typed as
//!   `<AR>`, `<AS>`, `<CT>`, `<SK>` and `<SN>`, the form the CW engine
//!   sends back as the prosign; BT starts a new paragraph; HH, the error
//!   sign, erases the word just keyed.
//! - **The status line** carries the characters keyed, newest last, in at
//!   most 40 cells ("CW: cq de"), shown and not said, so a screen reader
//!   puts each one on the Braille display as it is decoded. RSVP
//!   (Alt+Shift+R, which edit mode otherwise refuses) shows the word
//!   being keyed.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use textweaver_a11y::{Announcer, Priority};
use textweaver_aids::{Rsvp, WordTrack};
use textweaver_cw::{
    Code, Decoded, DecoderOptions, Input, KeyerMode, KeyerOptions, KeyingCore, MidiMap,
};
use textweaver_engines::cw::{Sidetone, SidetoneStatus};
use textweaver_keymap::ActionId;
use textweaver_lexicon::args;
use textweaver_speech::Caps;
use textweaver_store::{CwKeyer, CwKeys, Settings};

use crate::app::App;
use crate::command::Effect;
use crate::cw_midi::{
    MidiChoice, MidiInputs, MidiListener, MidiRole, MidiStatus, is_known_adapter, keying_choice,
};
use crate::cw_source::{
    ContactSource, MidiSources, QuietStart, Shared, SourceKind, SourceStatus, Spawn, held_limit_ms,
    kind_message, lock,
};

/// The cells of a Braille display line the status line fits in.
const STATUS_CELLS: usize = 40;

/// Characters of keyed text kept for the status line and RSVP.
const KEPT_CHARS: usize = 200;

/// The longest the keying thread waits before it looks again.
const MAX_WAIT: Duration = Duration::from_secs(1);

/// In stepped mode the keying clock starts this long before keying turns
/// on, so a test's times, made from an `Instant` taken before, are kept.
const STEPPED_BACK: Duration = Duration::from_secs(3600);

/// To the keying thread.
pub(crate) enum ToKeyer {
    /// A contact closed (true) or opened, at a time. Sent only by a
    /// source (crate::cw_source).
    Contact(Input, bool, Instant),
    /// New options (the settings changed).
    Options(KeyerOptions, DecoderOptions),
    /// The sidetone's new pitch in hertz and level in percent.
    Tone(u16, u8),
    /// Send the path of the character under way, or stop sending it (the
    /// code tree, crate::cw_tree).
    Paths(bool),
    /// Keying ends.
    Stop,
}

/// From the MIDI threads and the keying thread.
pub(crate) enum FromKeyer {
    Decoded(Decoded),
    /// A status, with the number of the listener that sent it: only the
    /// live listener's are acted on.
    Midi(u64, MidiStatus),
    /// A source's news.
    Source(SourceStatus),
    /// The sidetone's news.
    Sidetone(SidetoneStatus),
    /// The path of the character under way, when it changed; `None` once
    /// it ended (sent only when asked, for the code tree).
    Path(Option<Code>),
}

/// What the keying thread owns: the core, the sidetone, and the shared
/// merge whose holds it watches.
pub(crate) struct KeyingLoop {
    core: KeyingCore,
    shared: Arc<Shared>,
    sidetone: Option<Sidetone>,
    /// The latest time given, by a contact or a pass.
    last: f64,
    /// Paths are sent ([`ToKeyer::Paths`]).
    paths: bool,
    /// The path last sent.
    sent_path: Option<Code>,
}

/// What one pass gives back.
pub(crate) struct Pass {
    pub(crate) out: Vec<FromKeyer>,
    pub(crate) next_deadline_ms: Option<f64>,
    pub(crate) stop: bool,
}

impl KeyingLoop {
    fn new(core: KeyingCore, shared: Arc<Shared>, sidetone: Option<Sidetone>) -> Self {
        KeyingLoop {
            core,
            shared,
            sidetone,
            last: 0.0,
            paths: false,
            sent_path: None,
        }
    }

    /// One turn of the loop at `now_ms`. Reads no clock.
    pub(crate) fn pass(&mut self, messages: Vec<ToKeyer>, now_ms: f64) -> Pass {
        let mut out = Vec::new();
        let mut stop = false;
        for m in messages {
            match m {
                ToKeyer::Contact(input, down, at) => {
                    // Two sources may arrive a little out of order.
                    self.last = self.last.max(self.shared.ms(at));
                    self.core.input(input, down, self.last);
                }
                ToKeyer::Options(k, d) => self.core.set_options(k, d),
                ToKeyer::Tone(hz, volume) => {
                    if let Some(s) = &self.sidetone {
                        s.set_tone(hz, volume);
                    }
                }
                ToKeyer::Paths(on) => {
                    self.paths = on;
                    self.sent_path = None;
                }
                ToKeyer::Stop => stop = true,
            }
        }
        let now = if now_ms.is_finite() {
            now_ms.max(self.last)
        } else {
            self.last
        };
        self.last = now;
        // No contact is held without limit.
        let expired = lock(&self.shared.merge).expire(now, held_limit_ms);
        for e in expired {
            if e.edge {
                self.core.input(e.input, false, now);
            }
            out.push(FromKeyer::Source(SourceStatus::HeldTooLong(e.kind)));
        }
        self.core.advance(now);
        if stop {
            // The character under way is decoded, not forgotten.
            self.core.finish(now);
        }
        let mut tone = *lock(&self.shared.tone);
        for edge in self.core.take_edges() {
            if let Some(s) = &self.sidetone {
                s.set(edge.on);
            }
            if !edge.on {
                tone.last_end = Some(edge.at_ms);
            }
        }
        tone.on = self.core.keyer().tone();
        tone.pass_ms = now;
        *lock(&self.shared.tone) = tone;
        out.extend(self.core.take().into_iter().map(FromKeyer::Decoded));
        if self.paths {
            let path = self.core.decoder().pending_code();
            if path != self.sent_path {
                self.sent_path = path;
                out.push(FromKeyer::Path(path));
            }
        }
        let expiry = lock(&self.shared.merge).next_expiry(held_limit_ms);
        let next_deadline_ms = match (self.core.next_deadline(), expiry) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        Pass {
            out,
            next_deadline_ms,
            stop,
        }
    }
}

impl Drop for KeyingLoop {
    fn drop(&mut self) {
        if let Some(s) = &self.sidetone {
            s.set(false);
        }
    }
}

/// How long to wait for `deadline_ms` from `now_ms`: never negative,
/// never more than [`MAX_WAIT`], and `MAX_WAIT` for a value that is not
/// finite. Never panics.
fn wait_for(deadline_ms: f64, now_ms: f64) -> Duration {
    let left = deadline_ms - now_ms;
    if !left.is_finite() {
        return MAX_WAIT;
    }
    if left <= 0.0 {
        return Duration::ZERO;
    }
    if left >= MAX_WAIT.as_secs_f64() * 1000.0 {
        return MAX_WAIT;
    }
    Duration::from_secs_f64(left / 1000.0)
}

/// The keying thread: it waits, gathers what is queued, reads the clock
/// once and runs a pass; what the pass gives goes to the app, and the app
/// is woken.
fn run(
    mut lp: KeyingLoop,
    rx: Receiver<ToKeyer>,
    out: Sender<FromKeyer>,
    wake: crate::wake::WakeSlot,
) {
    let origin = lp.shared.origin;
    let mut deadline: Option<f64> = None;
    loop {
        let got = match deadline {
            Some(d) => rx.recv_timeout(wait_for(
                d,
                crate::cw_source::ms_since(origin, Instant::now()),
            )),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let mut messages = match got {
            Ok(m) => vec![m],
            Err(RecvTimeoutError::Timeout) => Vec::new(),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        // Everything already queued is applied before the clock moves on,
        // so no silence is heard between contacts that have arrived.
        messages.extend(rx.try_iter());
        let pass = lp.pass(messages, crate::cw_source::ms_since(origin, Instant::now()));
        if !pass.out.is_empty() {
            for o in pass.out {
                let _ = out.send(o);
            }
            wake.wake();
        }
        if pass.stop {
            break;
        }
        deadline = pass.next_deadline_ms;
    }
}

/// The real spawn: a thread named for keying.
fn spawn_thread(f: Box<dyn FnOnce() + Send>) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("cw-keying".into())
        .spawn(f)
}

/// Keying with no thread (tests): the loop and its queue, run by the app.
struct Stepped {
    lp: KeyingLoop,
    rx: Receiver<ToKeyer>,
}

/// Keying while it is on.
pub(crate) struct Keying {
    pub(crate) shared: Arc<Shared>,
    /// The keyboard keys' source.
    pub(crate) keys: ContactSource,
    /// The mouse buttons' source.
    pub(crate) mouse: ContactSource,
    /// Each MIDI input's source.
    midi_sources: MidiSources,
    /// The names of the MIDI inputs listening now, in the order they
    /// began.
    midi_listening: Vec<String>,
    from_keyer: Receiver<FromKeyer>,
    thread: Option<JoinHandle<()>>,
    stepped: Option<Stepped>,
    /// The notes and channel the MIDI inputs map, shared with them.
    midi_map: Arc<Mutex<MidiMap>>,
    /// The MIDI listener. Replaced when the choice changes.
    midi: MidiListener,
    /// The choice `midi` was given, or the pair saved since; `None` for
    /// "off".
    midi_choice: Option<MidiChoice>,
    /// The number of the live listener: each new one takes the next, and
    /// a status that carries another number is dropped.
    midi_tag: u64,
    /// A sender for statuses, kept to start a listener again.
    out: Sender<FromKeyer>,
    /// The text keyed, for the status line and RSVP (the newest
    /// [`KEPT_CHARS`]).
    shown: String,
    /// The status line was given the newest text.
    shown_dirty: bool,
    /// RSVP shows the words keyed.
    rsvp: Option<Rsvp>,
    /// A sidetone sounds the elements keyed (the code tree says them in
    /// words when none does).
    sidetone_sounding: bool,
    /// The keying thread sends paths ([`ToKeyer::Paths`]).
    paths_asked: bool,
}

impl std::fmt::Debug for Keying {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Keying")
            .field("shown", &self.shown)
            .finish_non_exhaustive()
    }
}

impl Keying {
    /// Keying ends: every source opens what it holds, the loop runs its
    /// last pass (the character under way is decoded as it stands, not
    /// forgotten), and what was decoded and not yet applied is given back.
    fn finish(&mut self) -> Vec<Decoded> {
        let now = Instant::now();
        self.keys.release_all(now);
        self.mouse.release_all(now);
        self.midi_sources.clear(now);
        let _ = self.shared.to_keyer.send(ToKeyer::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        if let Some(s) = self.stepped.as_mut() {
            let messages: Vec<ToKeyer> = s.rx.try_iter().collect();
            // No clock: the pass runs at the latest time it was given.
            let pass = s.lp.pass(messages, f64::NAN);
            for o in pass.out {
                let _ = self.out.send(o);
            }
        }
        self.from_keyer
            .try_iter()
            .filter_map(|f| match f {
                FromKeyer::Decoded(d) => Some(d),
                _ => None,
            })
            .collect()
    }
}

impl Drop for Keying {
    fn drop(&mut self) {
        // Nothing stays closed: every source opens what it holds, then the
        // thread ends and lets the sidetone go. The MIDI inputs, which
        // hold senders of their own, close after it.
        let now = Instant::now();
        self.keys.release_all(now);
        self.mouse.release_all(now);
        self.midi_sources.clear(now);
        let _ = self.shared.to_keyer.send(ToKeyer::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The keyer's mode for a keyer type.
fn keyer_mode(keyer: CwKeyer) -> KeyerMode {
    match keyer {
        CwKeyer::IambicB => KeyerMode::IambicB,
        CwKeyer::IambicA => KeyerMode::IambicA,
        CwKeyer::Straight => KeyerMode::Straight,
        CwKeyer::Ultimatic => KeyerMode::Ultimatic,
        CwKeyer::SingleLever => KeyerMode::SingleLever,
        CwKeyer::Bug => KeyerMode::Bug,
    }
}

/// The keyer's options from `settings`: the type, the keying speed, the
/// memory switch and the weight. Checked.
fn keyer_options(settings: &Settings) -> KeyerOptions {
    let cw = &settings.speech.cw;
    // The keying speed: with `cw.keying_follows` on, the character speed
    // `cw.wpm`; off, `cw.keying_wpm` (`CwSettings::keying_speed`, the
    // one place the rule is written).
    let wpm = cw.keying_speed();
    KeyerOptions {
        mode: keyer_mode(cw.keyer),
        unit_ms: 1200.0 / f64::from(wpm),
        dit_memory: cw.keyer_memory,
        dah_memory: cw.keyer_memory,
        weight: cw.keyer_weight,
        ..KeyerOptions::default()
    }
    .checked()
}

/// The decoder's options from `settings`: the word gap and the automatic
/// space switch; the rest are the defaults. The core sets the start unit
/// from the keyer's.
fn decoder_options(settings: &Settings) -> DecoderOptions {
    let cw = &settings.speech.cw;
    DecoderOptions {
        word_gap_units: f64::from(cw.word_gap),
        auto_space: cw.auto_space,
        ..DecoderOptions::default()
    }
    .checked()
}

/// The MIDI notes and channel from `settings`.
fn midi_map(settings: &Settings) -> MidiMap {
    let cw = &settings.speech.cw;
    MidiMap {
        dit: cw.dit_note,
        dah: cw.dah_note,
        straight: cw.straight_note,
        channel: cw.midi_channel,
        swap: cw.swap_paddles,
    }
}

/// Starts a MIDI listener for `choice`. Each contact goes to its input's
/// source with the event's bounded time. Each status goes to the app,
/// tagged `tag`, and the app is woken; an input that left drops its
/// source first, and a narrowing opens every MIDI contact.
fn start_midi(
    inputs: &Arc<MidiInputs>,
    choice: MidiChoice,
    tag: u64,
    map: Arc<Mutex<MidiMap>>,
    sources: MidiSources,
    out: Sender<FromKeyer>,
    wake: crate::wake::WakeSlot,
) -> Result<MidiListener, String> {
    let on_status_sources = sources.clone();
    inputs.listen(
        choice,
        move |e: &crate::cw_midi::MidiEvent<'_>| {
            // The map stays locked until the contact is in the merge, so a
            // new map and its release-all never fall between the two.
            let m = lock(&map);
            if let Some((input, down)) = m.contact(e.bytes) {
                sources.contact(&e.port.id, input, down, e.at);
            }
        },
        move |s| {
            match &s {
                MidiStatus::Left { port, .. } => on_status_sources.left(&port.id, Instant::now()),
                MidiStatus::Narrowed { .. } => on_status_sources.release_all(Instant::now()),
                _ => {}
            }
            let _ = out.send(FromKeyer::Midi(tag, s));
            wake.wake();
        },
    )
}

/// The last `cells` characters of `text`.
fn newest(text: &str, cells: usize) -> &str {
    let n = text.chars().count();
    if n <= cells {
        return text;
    }
    let cut = text
        .char_indices()
        .nth(n - cells)
        .map_or(text.len(), |(i, _)| i);
    &text[cut..]
}

impl App {
    /// True while CW keying is on.
    pub fn cw_keying_active(&self) -> bool {
        self.cw_keying.is_some()
    }

    /// Tests: from now on keying runs with no thread, on the times the
    /// test gives. Every entry that takes a contact with a time runs a
    /// pass at that time, and [`App::tick`] runs one at its time.
    #[doc(hidden)]
    pub fn cw_keying_stepped(&mut self) {
        self.cw_input.stepped = true;
    }

    /// The CW keying command: turns keying on or off.
    pub(crate) fn cw_keying_toggle(&mut self) -> Vec<Effect> {
        self.cw_keying_toggle_with(spawn_thread)
    }

    /// The keying command with the thread's spawn passed in (tests).
    #[doc(hidden)]
    pub fn cw_keying_toggle_with(&mut self, spawn: Spawn) -> Vec<Effect> {
        if self.cw_keying_end() {
            let msg = self.msg("cw-keying-off");
            self.tell(&msg);
        } else {
            self.cw_keying_start(spawn, false);
        }
        vec![Effect::Redraw]
    }

    /// Keying on, saying nothing when it works; trouble is still said.
    pub fn cw_keying_start_quiet(&mut self) -> QuietStart {
        self.cw_keying_start(spawn_thread, true)
    }

    /// [`cw_keying_start_quiet`](Self::cw_keying_start_quiet) with the
    /// thread's spawn passed in (tests).
    #[doc(hidden)]
    pub fn cw_keying_start_quiet_with(&mut self, spawn: Spawn) -> QuietStart {
        self.cw_keying_start(spawn, true)
    }

    /// Keying off, saying nothing.
    pub fn cw_keying_stop_quiet(&mut self) {
        self.cw_keying_end();
    }

    /// The key's state on the keying clock; `None` while keying is off.
    pub fn cw_key_state(&self) -> Option<crate::cw_source::CwKeyState> {
        let k = self.cw_keying.as_ref()?;
        let t = *lock(&k.shared.tone);
        let now_ms = if k.stepped.is_some() {
            t.pass_ms
        } else {
            k.shared.ms(Instant::now()).max(t.pass_ms)
        };
        Some(crate::cw_source::CwKeyState {
            tone_on: t.on,
            last_tone_end_ms: t.last_end,
            now_ms,
        })
    }

    /// Keying off: every source opens what it holds and the thread ends.
    /// Taken keys and buttons stay taken, so their releases are taken
    /// too. False when keying was off.
    fn cw_keying_end(&mut self) -> bool {
        let Some(mut k) = self.cw_keying.take() else {
            return false;
        };
        let left = k.finish();
        drop(k);
        // The code tree takes the character under way first, and says it.
        let left: Vec<Decoded> = left
            .into_iter()
            .filter(|d| !self.cw_before_router(d))
            .collect();
        let _ = self.cw_sources_follow(Instant::now());
        // Nothing keyed is lost in silence: what was decoded and not yet
        // typed, the character under way included, is spoken.
        self.cw_typing_end(left);
        true
    }

    /// Turns keying on, with `spawn` for the thread. `quiet`: nothing is
    /// said when it works (no "CW keying on", no keyer, keyboard or mouse
    /// line), and speech is not stopped.
    fn cw_keying_start(&mut self, spawn: Spawn, quiet: bool) -> QuietStart {
        if self.cw_keying.is_some() {
            return QuietStart::AlreadyOn;
        }
        if !quiet {
            self.stop_speech();
        }
        let options = keyer_options(&self.settings);
        let decoder = decoder_options(&self.settings);
        // The sidetone shares the speech engine's output: none when the
        // engine plays no audio of its own (a screen reader's, the silent
        // engine, the tests' recorder).
        let (to_keyer, rx) = channel();
        let (out, from_keyer) = channel();
        let tones = self.speech.capabilities().contains(Caps::TONES);
        let mut sidetone_failed = None;
        let sidetone = if self.settings.speech.cw.sidetone && tones {
            let cw = &self.settings.speech.cw;
            let (status_out, wake) = (out.clone(), self.wake.clone());
            Sidetone::start(cw.sidetone_hz, cw.volume, cw.sidetone_low_delay, move |s| {
                let _ = status_out.send(FromKeyer::Sidetone(s));
                wake.wake();
            })
            .map_err(|e| sidetone_failed = Some(e.to_string()))
            .ok()
        } else {
            None
        };
        let stepped = self.cw_input.stepped;
        let origin = if stepped {
            let now = Instant::now();
            now.checked_sub(STEPPED_BACK).unwrap_or(now)
        } else {
            Instant::now()
        };
        let shared = Shared::new(to_keyer, origin);
        let sidetone_sounding = sidetone.is_some();
        let lp = KeyingLoop::new(
            KeyingCore::new(options, decoder),
            Arc::clone(&shared),
            sidetone,
        );
        let (thread, stepped) = if stepped {
            (None, Some(Stepped { lp, rx }))
        } else {
            let wake = self.wake.clone();
            let thread_out = out.clone();
            match spawn(Box::new(move || run(lp, rx, thread_out, wake))) {
                Ok(t) => (Some(t), None),
                Err(e) => {
                    // Keying stays off; nothing was opened, and the
                    // sidetone made for this start went with the thread's
                    // closure.
                    log::warn!("cannot start CW keying: {e}");
                    let msg =
                        self.msg_args("cw-source-keying-failed", &args!["error" => e.to_string()]);
                    self.warn(&msg);
                    return QuietStart::Failed;
                }
            }
        };
        let midi_sources = MidiSources::new(&shared);
        let midi_map = Arc::new(Mutex::new(midi_map(&self.settings)));
        let midi_choice = keying_choice(&self.settings.speech.cw);
        let mut no_thread = None;
        let midi = match (&midi_choice, self.keying_midi_inputs()) {
            (Some(choice), Some(inputs)) => start_midi(
                &inputs,
                choice.clone(),
                0,
                Arc::clone(&midi_map),
                midi_sources.clone(),
                out.clone(),
                self.wake.clone(),
            )
            .unwrap_or_else(|e| {
                no_thread = Some(e);
                MidiListener::none()
            }),
            _ => MidiListener::none(),
        };
        self.cw_keying = Some(Keying {
            keys: ContactSource::new(&shared, SourceKind::Keys),
            mouse: ContactSource::new(&shared, SourceKind::Mouse),
            shared,
            midi_sources,
            midi_listening: Vec::new(),
            from_keyer,
            thread,
            stepped,
            midi_map,
            midi,
            midi_choice,
            midi_tag: 0,
            out,
            shown: String::new(),
            shown_dirty: false,
            rsvp: None,
            sidetone_sounding,
            paths_asked: false,
        });
        // Every contact starts open: a key already down keys only when
        // pressed again.
        let _ = self.cw_sources_follow(Instant::now());
        let frontend = self.cw_input.frontend();
        let keys = self.cw_key_choice();
        self.cw_input.mouse_wanted = self.settings.speech.cw.mouse_keying;
        let nowhere = self.cw_typing_start(!quiet);
        if !quiet {
            let mut parts = vec![self.cw_keying_on_part()];
            parts.extend(self.keyer_parts());
            if let Some(line) = self.terminal_keys_line(&keys) {
                parts.push(line);
            }
            if self.cw_input.mouse.live() {
                parts.push(self.mouse_on_message());
            } else if self.cw_mouse_unrouted() {
                parts.push(self.msg("cw-mouse-not-routed"));
            }
            parts.extend(nowhere);
            let msg = parts.join(" ");
            self.tell(&msg);
            self.cw_say_code_problems();
        }
        for (id, name) in &keys.faults {
            let msg = self.msg_args(id, &args!["name" => name.as_str()]);
            self.warn(&msg);
        }
        if frontend.terminal && keys.only_control_dropped {
            let msg = self.msg("cw-keys-terminal-control");
            self.warn(&msg);
        }
        if let Some(e) = sidetone_failed {
            let msg = self.msg_args("cw-keying-no-sidetone", &args!["error" => e]);
            self.warn(&msg);
        }
        if let Some(e) = no_thread {
            let msg = self.msg_args("cw-midi-no-thread", &args!["error" => e]);
            self.warn(&msg);
        }
        QuietStart::Started
    }

    /// "CW keying on", with a note when this build has no MIDI.
    fn cw_keying_on_part(&self) -> String {
        let key = self.key(ActionId::CwKeying);
        let mut msg = self.msg_args("cw-keying-on", &args!["key" => key]);
        // Not said when MIDI is off: no MIDI input is wanted.
        if !crate::cw_midi::AVAILABLE && keying_choice(&self.settings.speech.cw).is_some() {
            msg = format!("{msg} {}", self.msg("cw-keying-midi-not-in-build"));
        }
        msg
    }

    /// What "CW keying on" says after its first line: the keyer and speed,
    /// the terminal's keys, the mouse. For a quiet start that must still
    /// tell the learner how to key (the practice spec's R55). Leaves out
    /// where keyed text can go.
    pub(crate) fn cw_keying_how(&mut self) -> String {
        let keys = self.cw_key_choice();
        let mut parts = self.keyer_parts();
        if let Some(line) = self.terminal_keys_line(&keys) {
            parts.push(line);
        }
        if self.cw_input.mouse.live() {
            parts.push(self.mouse_on_message());
        } else if self.cw_mouse_unrouted() {
            parts.push(self.msg("cw-mouse-not-routed"));
        }
        parts.join(" ")
    }

    /// The keyer's lines when keying turns on: its type and the keying
    /// speed, and that automatic spaces are off when they are.
    fn keyer_parts(&self) -> Vec<String> {
        let cw = &self.settings.speech.cw;
        let mut parts = Vec::new();
        if cw.keyer == CwKeyer::Straight {
            parts.push(self.msg("cw-keyer-status-straight"));
        } else {
            let value = serde_json::to_value(cw.keyer).unwrap_or_default();
            let c = self.catalog();
            let keyer = self
                .settings_schema()
                .get("speech.cw.keyer")
                .map(|s| s.describe_in(&c, &value))
                .unwrap_or_default();
            parts.push(self.msg_args(
                "cw-keyer-status",
                &args!["keyer" => keyer, "wpm" => cw.keying_speed()],
            ));
        }
        if !cw.auto_space {
            parts.push(self.msg("cw-decoder-spaces-off"));
        }
        parts
    }

    /// The terminal reader's keyboard line in the keying-on message: what
    /// it knows of this terminal's key releases. None in the app, and
    /// none when no keyboard key is chosen.
    fn terminal_keys_line(&mut self, keys: &crate::cw_source::KeyChoice) -> Option<String> {
        let frontend = self.cw_input.frontend();
        if !frontend.terminal || !keys.any_chosen || keys.only_control_dropped {
            return None;
        }
        let id = match frontend.key_releases {
            textweaver_cw::Releases::NotReal => {
                if std::mem::replace(&mut self.cw_input.said_none, true) {
                    return None;
                }
                "cw-keys-terminal-none"
            }
            textweaver_cw::Releases::Unproven => "cw-keys-terminal-unproven",
            textweaver_cw::Releases::Real => {
                if std::mem::replace(&mut self.cw_input.said_all, true) {
                    return None;
                }
                "cw-keys-terminal-all"
            }
        };
        Some(self.msg(id))
    }

    /// "Mouse keying on", with the buttons as they are now.
    fn mouse_on_message(&self) -> String {
        self.msg(if self.settings.speech.cw.swap_paddles {
            "cw-mouse-on-swapped"
        } else {
            "cw-mouse-on"
        })
    }

    /// What keys right now, in words, for the row "Keying now": "off",
    /// "no key", or the parts that key, joined by a comma and a space.
    pub fn cw_keying_now(&self) -> String {
        let Some(k) = self.cw_keying.as_ref() else {
            return self.msg("cw-source-now-off");
        };
        let mut parts: Vec<String> = Vec::new();
        if let Some(map) = self.cw_input.keys.map() {
            let id = match self.settings.speech.cw.keys_preset {
                CwKeys::ControlAndBrackets if map.has_control() => "cw-keys-now-control-brackets",
                CwKeys::ControlAndBrackets | CwKeys::Brackets => "cw-keys-now-brackets",
                CwKeys::Control => "cw-keys-now-control",
                CwKeys::Custom | CwKeys::Off => "cw-keys-now-custom",
            };
            let words = self.msg(id);
            if self.cw_input.frontend().key_releases == textweaver_cw::Releases::Unproven {
                parts.push(self.msg_args("cw-keys-now-unproven", &args!["keys" => words]));
            } else {
                parts.push(words);
            }
        }
        if self.cw_input.mouse.live() {
            parts.push(self.msg("cw-mouse-now"));
        }
        parts.extend(k.midi_listening.iter().cloned());
        if parts.is_empty() {
            parts.push(self.msg("cw-source-now-none"));
        }
        // A source is named as keying only when a frontend routes it.
        if self.cw_mouse_unrouted() {
            parts.push(self.msg("cw-mouse-now-not-routed"));
        }
        parts.join(", ")
    }

    /// Right Alt went down, as AltGr sends it right after Left Control
    /// (the sources spec's R56). If Left Control is a taken key, it stops
    /// being one: its contact opens and its later release is handed on.
    pub fn cw_alt_graph(&mut self, at: Instant) {
        let change = self.cw_input.keys.alt_graph();
        if let (Some((input, down)), Some(k)) = (change, self.cw_keying.as_ref()) {
            k.keys.contact(input, down, at);
        }
        self.cw_keying_step(at);
    }

    /// In stepped mode, a pass at `at`: what the sources queued is
    /// applied, and what the pass gives waits for the next tick.
    pub(crate) fn cw_keying_step(&mut self, at: Instant) {
        let Some(k) = self.cw_keying.as_mut() else {
            return;
        };
        let Some(st) = k.stepped.as_mut() else {
            return;
        };
        let messages: Vec<ToKeyer> = st.rx.try_iter().collect();
        let pass = st.lp.pass(messages, k.shared.ms(at));
        for o in pass.out {
            let _ = k.out.send(o);
        }
    }

    /// `[speech.cw]` changed: keying follows it at once (the keyer and
    /// decoder options, the notes, channel and paddle swap, the keys, the
    /// mouse, the MIDI input, and the sidetone's pitch and level; the
    /// sidetone switch and its low delay switch the next time keying
    /// turns on).
    pub(crate) fn cw_keying_settings_changed(&mut self) {
        self.cw_codes_changed();
        let now = Instant::now();
        let options = keyer_options(&self.settings);
        let decoder = decoder_options(&self.settings);
        let map = midi_map(&self.settings);
        let cw = &self.settings.speech.cw;
        let tone = ToKeyer::Tone(cw.sidetone_hz, cw.volume);
        let Some(k) = self.cw_keying.as_ref() else {
            return;
        };
        let _ = k.shared.to_keyer.send(ToKeyer::Options(options, decoder));
        let _ = k.shared.to_keyer.send(tone);
        // The map first, then the MIDI sources open what they hold, both
        // under the map's lock (the map, then the merge): no MIDI contact
        // read with the old map lands after the release.
        {
            let mut m = lock(&k.midi_map);
            if *m != map {
                *m = map;
                k.midi_sources.release_all(now);
            }
        }
        let wanted = self.settings.speech.cw.mouse_keying;
        let was_wanted = std::mem::replace(&mut self.cw_input.mouse_wanted, wanted);
        match self.cw_sources_follow(now) {
            Some(true) => {
                let msg = self.mouse_on_message();
                self.tell(&msg);
            }
            Some(false) => {
                let msg = self.msg("cw-mouse-off");
                self.tell(&msg);
            }
            // Set, but no frontend routes the mouse: said in words, never
            // "Mouse keying on".
            None if wanted && !was_wanted && self.cw_mouse_unrouted() => {
                let msg = self.msg("cw-mouse-not-routed");
                self.tell(&msg);
            }
            None if !wanted && was_wanted && !self.cw_input.mouse.live() => {
                let msg = self.msg("cw-mouse-off");
                self.tell(&msg);
            }
            None => {}
        }
        self.cw_midi_choice_changed(now);
        self.cw_keying_step(now);
    }

    /// A new MIDI input chosen while keying is on: the old listener ends
    /// first, its sources are dropped, then the new one starts. "Off"
    /// starts none.
    fn cw_midi_choice_changed(&mut self, now: Instant) {
        let choice = keying_choice(&self.settings.speech.cw);
        let inputs = self.keying_midi_inputs();
        let wake = self.wake.clone();
        let Some(k) = self.cw_keying.as_mut() else {
            return;
        };
        if k.midi_choice == choice {
            return;
        }
        k.midi = MidiListener::none();
        k.midi_sources.clear(now);
        k.midi_listening.clear();
        k.midi_choice = choice.clone();
        // From here on, a status still queued from the old listener is
        // dropped: it must never save its input over the new choice.
        k.midi_tag += 1;
        let (Some(choice), Some(inputs)) = (choice, inputs) else {
            return;
        };
        let started = start_midi(
            &inputs,
            choice,
            k.midi_tag,
            Arc::clone(&k.midi_map),
            k.midi_sources.clone(),
            k.out.clone(),
            wake,
        );
        match started {
            Ok(listener) => k.midi = listener,
            Err(e) => {
                let msg = self.msg_args("cw-midi-no-thread", &args!["error" => e]);
                self.warn(&msg);
            }
        }
    }

    /// The MIDI inputs keying uses: those a test gave
    /// ([`App::set_midi_inputs`]); otherwise the system's, once a
    /// frontend's own start has called [`App::use_system_devices`], so
    /// tests never open this machine's MIDI devices (the WinRT MIDI
    /// library has crashed a test program opening and closing them from
    /// many threads at once); otherwise none.
    pub(crate) fn keying_midi_inputs(&self) -> Option<Arc<MidiInputs>> {
        if let Some(inputs) = &self.midi_inputs {
            return Some(Arc::clone(inputs));
        }
        if self.uses_system_devices() {
            MidiInputs::system()
        } else {
            None
        }
    }

    /// The MIDI inputs this session's keying uses (tests give a stand-in).
    /// `None`: the system's after `use_system_devices`, else none.
    pub fn set_midi_inputs(&mut self, inputs: Option<Arc<MidiInputs>>) {
        self.midi_inputs = inputs;
    }

    /// A MIDI status from keying's listener: said, as a warning when it is
    /// one, or written to the log. When the chosen input is found under a
    /// new identity or name, the pair is saved, silently. The names of
    /// the inputs listening are kept for the row "Keying now".
    fn cw_midi_status(&mut self, status: MidiStatus) {
        self.cw_setup_note_status(&status);
        if let Some(k) = self.cw_keying.as_mut() {
            match &status {
                MidiStatus::Listening { port, .. } => {
                    if !k.midi_listening.contains(&port.name) {
                        k.midi_listening.push(port.name.clone());
                    }
                }
                MidiStatus::Left { port, .. } => {
                    if let Some(i) = k.midi_listening.iter().position(|n| *n == port.name) {
                        k.midi_listening.remove(i);
                    }
                }
                MidiStatus::Narrowed { .. } => k.midi_listening.retain(|n| is_known_adapter(n)),
                _ => {}
            }
        }
        if let MidiStatus::Listening { port, role } = &status
            && matches!(role, MidiRole::Chosen | MidiRole::ChosenByName)
        {
            let id = crate::cw_midi::saved_id(&port.id).into_owned();
            let cw = &self.settings.speech.cw;
            if (id.as_str(), port.name.as_str())
                != (cw.midi_input.as_str(), cw.midi_input_name.as_str())
            {
                let found = MidiChoice::Chosen {
                    id: id.clone(),
                    name: port.name.clone(),
                };
                if let Some(k) = self.cw_keying.as_mut() {
                    k.midi_choice = Some(found);
                }
                let cw = &mut self.settings.speech.cw;
                cw.midi_input = id;
                cw.midi_input_name.clone_from(&port.name);
                self.settings_dirty = true;
                log::info!(
                    "CW keying: the chosen MIDI input is now {}, {}",
                    port.name,
                    port.id
                );
            }
        }
        let Some(id) = status.message_id() else {
            log::info!("CW keying: MIDI: {status:?}");
            return;
        };
        let msg = self.msg_args(id, &status.message_args());
        if status.is_warning() {
            self.warn(&msg);
        } else {
            self.tell(&msg);
        }
    }

    /// A source's status: a hold cut at its limit is said, with `warn`.
    fn cw_source_status(&mut self, status: SourceStatus) {
        match status {
            SourceStatus::HeldTooLong(kind) => {
                let source = self.msg(kind_message(kind));
                let seconds = (held_limit_ms(kind) / 1000.0).round() as u32;
                let msg = self.msg_args(
                    "cw-source-held",
                    &args!["source" => source, "seconds" => seconds],
                );
                self.warn(&msg);
            }
        }
    }

    /// A sidetone status: said, as a warning when it is one. Keying goes
    /// on whatever it says.
    fn cw_sidetone_status(&mut self, status: SidetoneStatus) {
        if let Some(k) = self.cw_keying.as_mut() {
            k.sidetone_sounding =
                matches!(status, SidetoneStatus::Restarted | SidetoneStatus::Back);
        }
        let id = status.message_id();
        let msg = match status.seconds() {
            Some(seconds) => self.msg_args(id, &args!["seconds" => seconds]),
            None => self.msg(id),
        };
        if status.is_warning() {
            self.warn(&msg);
        } else {
            self.tell(&msg);
        }
    }

    /// Tests: hands keying a sidetone status as the watch would. Does
    /// nothing while keying is off.
    #[doc(hidden)]
    pub fn cw_sidetone_report(&mut self, status: SidetoneStatus) {
        if let Some(k) = &self.cw_keying {
            let _ = k.out.send(FromKeyer::Sidetone(status));
        }
    }

    /// RSVP's key in edit mode while keying: RSVP shows the words keyed,
    /// or stops. False when keying is off.
    pub(crate) fn cw_keying_rsvp_toggle(&mut self) -> bool {
        let settings = (&self.settings.reading_aids.rsvp).into();
        let Some(k) = self.cw_keying.as_mut() else {
            return false;
        };
        let on = k.rsvp.is_none();
        k.rsvp = on.then(|| keyed_rsvp(&k.shown, settings));
        let msg = self.msg(if on {
            "cw-keying-rsvp-on"
        } else {
            "aids-rsvp-off"
        });
        self.tell(&msg);
        true
    }

    /// True while keying is on and its sidetone sounds the elements keyed.
    pub(crate) fn cw_keying_has_sidetone(&self) -> bool {
        self.settings.speech.cw.volume > 0
            && self.cw_keying.as_ref().is_some_and(|k| k.sidetone_sounding)
    }

    /// Asks the keying thread to send the path of the character under way
    /// (the code tree), or to stop; sent only when it changes.
    pub(crate) fn cw_keying_paths(&mut self, on: bool) {
        let Some(k) = self.cw_keying.as_mut() else {
            return;
        };
        if k.paths_asked != on {
            k.paths_asked = on;
            let _ = k.shared.to_keyer.send(ToKeyer::Paths(on));
        }
    }

    /// RSVP of the words keyed, while it shows.
    pub(crate) fn cw_keying_rsvp(&self) -> Option<&Rsvp> {
        self.cw_keying.as_ref()?.rsvp.as_ref()
    }

    /// Applies what keying decoded and reported since the last tick
    /// (called from [`App::tick`] with its time; in stepped mode a pass
    /// runs at that time first). Statuses are said in the order they
    /// came; one that arrives after keying turned off is not.
    pub(crate) fn cw_keying_tick(&mut self, now: Instant) -> Vec<Effect> {
        if self.cw_keying.is_none() {
            return Vec::new();
        }
        self.cw_keying_step(now);
        self.cw_typing_clock(now);
        let got: Vec<FromKeyer> = self
            .cw_keying
            .as_ref()
            .map(|k| k.from_keyer.try_iter().collect())
            .unwrap_or_default();
        if got.is_empty() && !self.cw_typing_waits() {
            return Vec::new();
        }
        // What waited for this tick goes first, then each new value, to
        // the router (crate::cw_typing).
        let mut effects = self.cw_typing_resume();
        for g in got {
            match g {
                FromKeyer::Decoded(d) => {
                    if !self.cw_before_router(&d) {
                        effects.extend(self.cw_decoded(d));
                    }
                }
                FromKeyer::Midi(tag, status) => {
                    let live = self.cw_keying.as_ref().is_some_and(|k| k.midi_tag == tag);
                    if live {
                        self.cw_midi_status(status);
                    } else {
                        log::info!("CW keying: MIDI: an ended listener's {status:?}, dropped");
                    }
                }
                FromKeyer::Source(status) => self.cw_source_status(status),
                FromKeyer::Sidetone(status) => self.cw_sidetone_status(status),
                FromKeyer::Path(path) => self.cw_tree_path(path),
            }
        }
        self.cw_typing_after_tick();
        self.show_keyed_line();
        effects.push(Effect::Redraw);
        effects
    }

    /// After keyed text landed in any place (crate::cw_typing): `shown`
    /// joins the keyed line and RSVP. An empty `shown` only asks for the
    /// line again (Shift began or ended).
    pub(crate) fn cw_landed(&mut self, shown: &str) {
        let Some(k) = self.cw_keying.as_mut() else {
            return;
        };
        k.shown.push_str(shown);
        let n = k.shown.chars().count();
        if n > KEPT_CHARS {
            let cut = k.shown.len() - newest(&k.shown, KEPT_CHARS).len();
            k.shown.drain(..cut);
        }
        k.shown_dirty = true;
    }

    /// Keyed text was erased: the keyed line loses `gone` from its end.
    pub(crate) fn cw_unlanded(&mut self, gone: &str) {
        let Some(k) = self.cw_keying.as_mut() else {
            return;
        };
        if let Some(rest) = k.shown.strip_suffix(gone) {
            let keep = rest.len();
            k.shown.truncate(keep);
        } else if let Some(rest) = k.shown.trim_end().strip_suffix(gone.trim()) {
            let keep = rest.len();
            k.shown.truncate(keep);
        }
        k.shown_dirty = true;
    }

    /// The status line while keying: "CW:" and the newest characters
    /// keyed, in at most 40 cells. Shown, not said, for the Braille
    /// display. RSVP follows the word being keyed.
    pub(crate) fn show_keyed_line(&mut self) {
        let settings = (&self.settings.reading_aids.rsvp).into();
        // While Shift waits, the line ends with its mark, the only sign on
        // the Braille display that Shift was taken.
        let mark = if self.cw_shift_waiting() {
            self.msg("cw-code-shift-mark")
        } else {
            String::new()
        };
        let Some(k) = self.cw_keying.as_mut() else {
            return;
        };
        if !std::mem::take(&mut k.shown_dirty) {
            return;
        }
        if k.rsvp.is_some() {
            k.rsvp = Some(keyed_rsvp(&k.shown, settings));
        }
        let shown = k.shown.clone();
        let label = self.msg_args("cw-sending", &args!["text" => ""]);
        let room = STATUS_CELLS
            .saturating_sub(label.trim_end().chars().count() + 1 + mark.chars().count());
        let text = format!("{}{mark}", newest(&shown, room.max(8)));
        let line = self.msg_args("cw-sending", &args!["text" => text]);
        let line = self.screen_text(&line);
        self.status.announce(&line, Priority::Polite);
    }
}

/// RSVP showing the last word of `keyed`.
fn keyed_rsvp(keyed: &str, settings: textweaver_aids::RsvpSettings) -> Rsvp {
    let track = WordTrack::from_text(keyed);
    let last = track.len().saturating_sub(1);
    let mut rsvp = Rsvp::new(track, settings);
    rsvp.seek_word(last, 0);
    rsvp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyer_options_follow_the_settings() {
        let mut s = Settings::default();
        let o = keyer_options(&s);
        assert_eq!(o.mode, KeyerMode::IambicB);
        assert!((o.unit_ms - 60.0).abs() < 1e-9);
        assert!(o.dit_memory && o.dah_memory);
        assert_eq!(o.weight, 50);
        s.speech.cw.keyer = CwKeyer::Straight;
        s.speech.cw.wpm = 30;
        let o = keyer_options(&s);
        assert_eq!(o.mode, KeyerMode::Straight);
        assert!((o.unit_ms - 40.0).abs() < 1e-9);
        let m = midi_map(&s);
        assert_eq!((m.dit, m.dah, m.straight, m.channel), (20, 21, 30, 0));
        // Every type keys as itself.
        for (keyer, mode) in [
            (CwKeyer::IambicA, KeyerMode::IambicA),
            (CwKeyer::IambicB, KeyerMode::IambicB),
            (CwKeyer::Straight, KeyerMode::Straight),
            (CwKeyer::Ultimatic, KeyerMode::Ultimatic),
            (CwKeyer::SingleLever, KeyerMode::SingleLever),
            (CwKeyer::Bug, KeyerMode::Bug),
        ] {
            s.speech.cw.keyer = keyer;
            assert_eq!(keyer_options(&s).mode, mode);
        }
        // The keying speed of its own, the memory and the weight.
        s.speech.cw.keying_follows = false;
        s.speech.cw.keying_wpm = 60;
        s.speech.cw.keyer_memory = false;
        s.speech.cw.keyer_weight = 60;
        let o = keyer_options(&s);
        assert!((o.unit_ms - 20.0).abs() < 1e-9);
        assert!(!o.dit_memory && !o.dah_memory);
        assert_eq!(o.weight, 60);
        // A speed of 0 cannot reach the keyer as an endless unit.
        s.speech.cw.keying_wpm = 0;
        assert!(keyer_options(&s).unit_ms.is_finite());
    }

    #[test]
    fn decoder_options_follow_the_settings() {
        let mut s = Settings::default();
        let d = decoder_options(&s);
        assert!((d.word_gap_units - 5.0).abs() < 1e-9);
        assert!(d.auto_space);
        s.speech.cw.word_gap = 9;
        s.speech.cw.auto_space = false;
        let d = decoder_options(&s);
        assert!((d.word_gap_units - 9.0).abs() < 1e-9);
        assert!(!d.auto_space);
    }

    #[test]
    fn wait_for_never_panics() {
        let ok = |d: Duration| d <= MAX_WAIT;
        assert_eq!(wait_for(0.0, 0.0), Duration::ZERO);
        assert_eq!(wait_for(-5.0, 0.0), Duration::ZERO);
        assert_eq!(wait_for(1e300, 0.0), MAX_WAIT);
        assert_eq!(wait_for(f64::MAX, -f64::MAX), MAX_WAIT);
        assert_eq!(wait_for(f64::INFINITY, 0.0), MAX_WAIT);
        assert_eq!(wait_for(f64::NEG_INFINITY, 0.0), MAX_WAIT);
        assert_eq!(wait_for(f64::NAN, 0.0), MAX_WAIT);
        assert_eq!(wait_for(10.0, f64::NAN), MAX_WAIT);
        assert_eq!(wait_for(250.0, 0.0), Duration::from_millis(250));
        for d in [0.0, -1.0, 999.9, 1000.0, 1e12, f64::NAN, f64::INFINITY] {
            assert!(ok(wait_for(d, 0.0)));
        }
    }

    #[test]
    fn newest_keeps_the_end() {
        assert_eq!(newest("cq de", 30), "cq de");
        assert_eq!(newest("abcdef", 3), "def");
    }

    /// AltGr after a taken Left Control (R56): the dit opens, and Left
    /// Control's later release is handed on.
    #[test]
    fn alt_graph_hands_left_control_back() {
        use crate::cw_source::{
            CwFrontend, Input, KeyMods, KeyName, KeyPhase as Phase, KeyVerdict,
        };
        let mut app = App::new(crate::AppConfig::for_tests());
        app.cw_keying_stepped();
        app.set_cw_frontend(CwFrontend::app());
        let _ = app.dispatch(crate::command::Command::Action(ActionId::CwKeying));
        assert!(app.cw_keying_active());
        let at = Instant::now();
        let left = Some(KeyName::CONTROL_LEFT);
        let control = KeyMods {
            control: true,
            ..KeyMods::default()
        };
        assert_eq!(
            app.cw_key(left, Phase::Press, control, at),
            KeyVerdict::Taken
        );
        assert!(app.cw_contact_closed(Input::Dit));
        app.cw_alt_graph(at);
        assert!(!app.cw_contact_closed(Input::Dit), "the dit opens");
        assert_eq!(
            app.cw_key(left, Phase::Release, KeyMods::default(), at),
            KeyVerdict::Pass,
            "the release is handed on"
        );
        // With nothing taken, AltGr changes nothing.
        app.cw_alt_graph(at);
        assert!(!app.cw_contact_closed(Input::Dit));
    }

    #[test]
    fn the_engines_speed_limit_is_the_stores() {
        assert_eq!(
            textweaver_store::CW_MAX_KEYING_WPM,
            textweaver_cw::MAX_KEYING_WPM
        );
    }
}
