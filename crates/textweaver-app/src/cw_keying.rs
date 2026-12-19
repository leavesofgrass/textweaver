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
    Code, Decoded, DecoderOptions, Element, Input, KeyerMode, KeyerOptions, KeyingCore, MidiMap,
    Patience,
};
use textweaver_engines::cw::{Sidetone, SidetoneStatus};
use textweaver_keymap::ActionId;
use textweaver_lexicon::args;
use textweaver_speech::Caps;
use textweaver_store::{CwKeyer, CwKeys, CwOrSame, CwPatience, Settings};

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

/// The stepped keying clock's start: [`STEPPED_BACK`] (`back`) before
/// `now`, or, when the clock has not run that long, the earliest time it
/// can give, to the microsecond. On Windows and macOS the clock counts from
/// the computer's start, so on one started minutes ago (a fresh CI runner)
/// an hour back does not exist; starting at `now` instead put a test's
/// earlier times before the start, where they all read 0 ms and no tone
/// was keyed. No `Instant` a test made can be earlier than this start.
fn stepped_origin(now: Instant, back: Duration) -> Instant {
    if let Some(origin) = now.checked_sub(back) {
        return origin;
    }
    // The longest step back that exists, found by halving.
    let (mut fits, mut too_far) = (Duration::ZERO, back);
    while too_far - fits > Duration::from_micros(1) {
        let mid = fits + (too_far - fits) / 2;
        if now.checked_sub(mid).is_some() {
            fits = mid;
        } else {
            too_far = mid;
        }
    }
    now.checked_sub(fits).unwrap_or(now)
}

/// To the keying thread.
pub(crate) enum ToKeyer {
    /// A contact closed (true) or opened, at a time. Sent only by a
    /// source (crate::cw_source).
    Contact(Input, bool, Instant),
    /// New options (the settings changed).
    Options(KeyerOptions, DecoderOptions),
    /// The sidetone's new pitch in hertz, level in percent and edge in
    /// milliseconds, the edge already the one in effect for the speed.
    Tone(u16, u8, f64),
    /// Send the path of the character under way, or stop sending it (the
    /// code tree, crate::cw_tree).
    Paths(bool),
    /// The paddles' speed follows the straight key (D10), or stops
    /// following it.
    FromHand(bool),
    /// The reader chose the keying speed (a command, a settings row, a
    /// script, settings per key), with its number: a speed taken from the
    /// hand before it is forgotten, and the hand must key afresh to move
    /// the speed again (D10).
    ReaderSpeed(u64),
    /// The contact filter's and the sidetone edge's settings in
    /// milliseconds, before the half-a-dit cap: the loop caps them again
    /// whenever it takes a speed from the hand (D2, D7, K4).
    Limits(f64, f64),
    /// One tap of a key that taps, at a time (crate::cw_tap): never
    /// through the contact filter or the merge.
    Tap(Element, Instant),
    /// The tap queue empties at a time (crate::cw_tap).
    Flush(Instant),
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
    /// The paddles' speed taken from the straight key (D10), in words per
    /// minute; `true` the first time a paddle is used after the change,
    /// when it is said; and the number of the reader's last speed choice
    /// it was taken after ([`ToKeyer::ReaderSpeed`]), so a speed taken
    /// before that choice is dropped.
    HandSpeed(u16, bool, u64),
    /// Taps dropped on a full queue since the last pass that dropped any.
    TapsDropped(u64),
}

/// The paddles' speed taken from the straight key (D10): its rules.
#[derive(Debug, Default)]
struct FromHand {
    on: bool,
    /// The speed taken last, and when.
    taken: Option<(u16, f64)>,
    /// A speed taken and not yet said; said at the next paddle press.
    unsaid: Option<u16>,
    /// The straight key's tones counted when the reader last chose the
    /// speed: a new speed is taken only from tones keyed after it.
    since_tones: u64,
    /// The number of the reader's last speed choice.
    reader: u64,
}

/// Straight-key tones heard before a speed is taken from them.
const FROM_HAND_TONES: u64 = 8;
/// The least change of speed taken, in words per minute.
const FROM_HAND_STEP: u16 = 2;
/// The least time between two speeds taken, in milliseconds.
const FROM_HAND_EVERY_MS: f64 = 5000.0;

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
    /// The decoder's options as last given, to keep with a speed taken
    /// from the hand.
    decoder_options: DecoderOptions,
    from_hand: FromHand,
    /// The contact filter's and sidetone edge's settings, uncapped
    /// ([`ToKeyer::Limits`]); `None` until given.
    limits: Option<(f64, f64)>,
}

/// What one pass gives back.
pub(crate) struct Pass {
    pub(crate) out: Vec<FromKeyer>,
    pub(crate) next_deadline_ms: Option<f64>,
    pub(crate) stop: bool,
}

impl KeyingLoop {
    fn new(
        core: KeyingCore,
        decoder_options: DecoderOptions,
        shared: Arc<Shared>,
        sidetone: Option<Sidetone>,
    ) -> Self {
        KeyingLoop {
            core,
            shared,
            sidetone,
            last: 0.0,
            paths: false,
            sent_path: None,
            decoder_options,
            from_hand: FromHand::default(),
            limits: None,
        }
    }

    /// The contact filter and the sidetone edge, capped at half a dit of
    /// `unit_ms` (D2, D7, K4).
    fn apply_limits(&self, unit_ms: f64) {
        let Some((filter_ms, edge_ms)) = self.limits else {
            return;
        };
        lock(&self.shared.filter).set_ms(filter_ms.min(unit_ms / 2.0));
        if let Some(s) = &self.sidetone {
            s.set_edge(textweaver_cw::Sidetone::edge_in_effect_ms(edge_ms, unit_ms));
        }
    }

    /// D10: the paddles' speed moves to the straight key's, only after
    /// [`FROM_HAND_TONES`] of its tones, with no paddle down and no
    /// element under way, by [`FROM_HAND_STEP`] or more, at most once in
    /// [`FROM_HAND_EVERY_MS`], within 5 to 60, and without restarting the
    /// decoder's learning.
    fn follow_the_hand(&mut self, now: f64, out: &mut Vec<FromKeyer>) {
        let fh = &self.from_hand;
        // Only tones keyed since the reader last chose the speed count.
        if !fh.on || self.core.straight_tones().saturating_sub(fh.since_tones) < FROM_HAND_TONES {
            return;
        }
        if fh
            .taken
            .is_some_and(|(_, at)| now - at < FROM_HAND_EVERY_MS)
        {
            return;
        }
        let keyer = self.core.keyer();
        let busy = keyer.tone() || keyer.next_deadline().is_some() || {
            let merge = lock(&self.shared.merge);
            merge.closed(Input::Dit) || merge.closed(Input::Dah)
        };
        if busy {
            return;
        }
        let measured = self.core.straight_key().wpm();
        if !measured.is_finite() {
            return;
        }
        let (lo, hi) = (
            textweaver_store::CW_MIN_WPM,
            textweaver_store::CW_MAX_KEYING_WPM,
        );
        // Within 5 to 60 after the clamp, so the cast is exact.
        let target = measured.round().clamp(f64::from(lo), f64::from(hi)) as u16;
        let mut options = keyer.options();
        let current = (1200.0 / options.unit_ms).round();
        if (f64::from(target) - current).abs() < f64::from(FROM_HAND_STEP) {
            return;
        }
        options.unit_ms = 1200.0 / f64::from(target);
        self.core
            .set_options_keeping_learning(options, self.decoder_options);
        self.from_hand.taken = Some((target, now));
        self.from_hand.unsaid = Some(target);
        // The filter and the edge keep their caps at the new speed.
        self.apply_limits(options.unit_ms);
        out.push(FromKeyer::HandSpeed(target, false, self.from_hand.reader));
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
                    // A speed taken from the hand is said at the first
                    // paddle press after it (D10).
                    if down
                        && input != Input::Straight
                        && let Some(wpm) = self.from_hand.unsaid.take()
                    {
                        out.push(FromKeyer::HandSpeed(wpm, true, self.from_hand.reader));
                    }
                }
                ToKeyer::Options(k, d) => {
                    self.decoder_options = d;
                    self.core.set_options(k, d);
                }
                ToKeyer::FromHand(on) => {
                    self.from_hand.on = on;
                    if !on {
                        self.from_hand.unsaid = None;
                    }
                }
                ToKeyer::ReaderSpeed(n) => {
                    let fh = &mut self.from_hand;
                    fh.taken = None;
                    fh.unsaid = None;
                    fh.since_tones = self.core.straight_tones();
                    fh.reader = n;
                }
                ToKeyer::Limits(filter_ms, edge_ms) => {
                    self.limits = Some((filter_ms, edge_ms));
                    self.apply_limits(self.core.keyer().options().unit_ms);
                }
                ToKeyer::Tone(hz, volume, edge_ms) => {
                    if let Some(s) = &self.sidetone {
                        s.set_tone(hz, volume);
                        s.set_edge(edge_ms);
                    }
                }
                ToKeyer::Paths(on) => {
                    self.paths = on;
                    self.sent_path = None;
                }
                ToKeyer::Tap(element, at) => {
                    self.last = self.last.max(self.shared.ms(at));
                    // A tap dropped on a full queue is counted by the
                    // keyer and said by the app.
                    let _ = self.core.tap(element, self.last);
                }
                ToKeyer::Flush(at) => {
                    self.last = self.last.max(self.shared.ms(at));
                    self.core.flush_taps(self.last);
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
        // A change the contact filter held back, at the end of its time
        // (D2, K4), in the merge as a source's own change would be.
        {
            let mut filter = lock(&self.shared.filter);
            let due = filter.due(now);
            let mut merge = lock(&self.shared.merge);
            for (id, input, down, at) in due {
                if let Some(edge) = merge.set(id, input, down, at) {
                    self.core.input(input, edge, self.last.max(at));
                }
            }
        }
        // No contact is held without limit.
        let expired = {
            let mut filter = lock(&self.shared.filter);
            let expired = lock(&self.shared.merge).expire(now, held_limit_ms);
            // The limit passes straight through the filter and clears it.
            for e in &expired {
                filter.clear_input(e.input);
            }
            expired
        };
        for e in expired {
            if e.edge {
                self.core.input(e.input, false, now);
            }
            out.push(FromKeyer::Source(SourceStatus::HeldTooLong(e.kind)));
        }
        self.core.advance(now);
        self.follow_the_hand(now, &mut out);
        if stop {
            // Nothing tapped sounds after keying ends (R3); a held
            // element is left as it always was.
            if self.core.keyer().taps_pending() > 0 {
                self.core.flush_taps(now);
            }
            // The character under way is decoded, not forgotten.
            self.core.finish(now);
        }
        let dropped = self.core.take_taps_dropped();
        if dropped > 0 {
            out.push(FromKeyer::TapsDropped(dropped));
        }
        let mut tone = *lock(&self.shared.tone);
        let mut raw = lock(&self.shared.raw);
        for edge in self.core.take_edges() {
            if edge.on
                && let Some(r) = raw.as_mut()
            {
                r.tone_starts.push(edge.at_ms);
            }
            if let Some(s) = &self.sidetone {
                s.set(edge.on);
            }
            if !edge.on {
                tone.last_end = Some(edge.at_ms);
            }
        }
        drop(raw);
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
        let filtered = lock(&self.shared.filter).next_due();
        let next_deadline_ms = [self.core.next_deadline(), expiry, filtered]
            .into_iter()
            .flatten()
            .min_by(f64::total_cmp);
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
    /// The paddles' speed taken from the straight key (D10); saved as the
    /// keying speed when keying turns off.
    hand_wpm: Option<u16>,
    /// How many times the reader chose the keying speed while keying was
    /// on ([`ToKeyer::ReaderSpeed`]).
    reader_speeds: u64,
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
/// two memory switches, the weight, the dah length and the repeat pause.
/// Checked.
pub(crate) fn keyer_options(settings: &Settings) -> KeyerOptions {
    let cw = &settings.speech.cw;
    // The keying speed: `cw.keying_wpm`, or the character speed `cw.wpm`
    // when it is "same" (`CwSettings::keying_speed`, the one place the
    // rule is written).
    let wpm = cw.keying_speed();
    KeyerOptions {
        mode: keyer_mode(cw.keyer),
        unit_ms: 1200.0 / f64::from(wpm),
        dit_memory: cw.keyer_memory.dit(),
        dah_memory: cw.keyer_memory.dah(),
        weight: cw.keyer_weight,
        dah_units: cw.keyer_dah,
        repeat_pause_ms: f64::from(cw.repeat_pause_ms),
    }
    .checked()
}

/// The sidetone's edge in effect, in milliseconds: the setting, never
/// more than half a dit of `unit_ms`, the keying unit in effect (D7).
pub(crate) fn sidetone_edge_ms(settings: &Settings, unit_ms: f64) -> f64 {
    textweaver_cw::Sidetone::edge_in_effect_ms(
        f64::from(settings.speech.cw.sidetone_edge_ms),
        unit_ms,
    )
}

/// The contact filter in effect, in milliseconds: the setting, never more
/// than half a dit of `unit_ms`, the keying unit in effect (D2, K4). 0 is
/// off.
pub(crate) fn contact_filter_ms(settings: &Settings, unit_ms: f64) -> f64 {
    f64::from(settings.speech.cw.contact_filter_ms).min(unit_ms / 2.0)
}

/// The sidetone's pitch, level and edge for the keying thread: the level
/// is the CW volume or the sidetone's own (D8); the edge is capped at
/// half a dit of `unit_ms`.
fn sidetone_tone(settings: &Settings, unit_ms: f64) -> ToKeyer {
    let cw = &settings.speech.cw;
    ToKeyer::Tone(
        cw.sidetone_hz,
        sidetone_level(settings),
        sidetone_edge_ms(settings, unit_ms),
    )
}

/// The contact filter's and sidetone edge's settings, uncapped, for the
/// keying loop ([`ToKeyer::Limits`]).
fn limits(settings: &Settings) -> (f64, f64) {
    let cw = &settings.speech.cw;
    (
        f64::from(cw.contact_filter_ms),
        f64::from(cw.sidetone_edge_ms),
    )
}

/// A MIDI input's saved identity as a plain table key: lower case
/// letters and digits, every other run of characters one hyphen, at most
/// 48 characters.
fn plain_name(id: &str) -> String {
    let mut out = String::new();
    for c in id.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 48 {
            break;
        }
    }
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        "input".into()
    } else {
        out.into()
    }
}

/// The sidetone's level in percent: the CW level when it is "same", else
/// its own (D8). Reading in Morse code always uses the CW level.
pub(crate) fn sidetone_level(settings: &Settings) -> u8 {
    settings.speech.cw.sidetone_level()
}

/// The decoder's patience for a setting.
fn patience(p: CwPatience) -> Patience {
    match p {
        CwPatience::Steady => Patience::Steady,
        CwPatience::Normal => Patience::Normal,
        CwPatience::Loose => Patience::Loose,
    }
}

/// The decoder's options from `settings`: the letter gap, the word gap,
/// the automatic space switch and the patience. The core sets the start
/// unit from the keyer's.
pub(crate) fn decoder_options(settings: &Settings) -> DecoderOptions {
    let cw = &settings.speech.cw;
    DecoderOptions {
        char_gap_units: cw.letter_gap,
        word_gap_units: f64::from(cw.word_gap),
        auto_space: cw.auto_space,
        patience: patience(cw.decoder_patience),
        // While a key taps, a letter ends after the tap letter pause
        // (crate::cw_tap).
        tap_letter_pause_ms: crate::cw_tap::any_key_taps(settings)
            .then(|| f64::from(cw.tap_letter_pause_ms)),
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
        let hand_wpm = k.hand_wpm;
        drop(k);
        // The speed taken from the hand is saved as the keying speed now,
        // not at every change (D10). A keying speed of "same as character
        // speed" stays so: the hand starts from the character speed again.
        if let Some(wpm) = hand_wpm
            && self.settings.speech.cw.keying_speed_from_hand
            && matches!(self.settings.speech.cw.keying_wpm, CwOrSame::Own(n) if n != wpm)
        {
            self.settings.speech.cw.keying_wpm = CwOrSame::Own(wpm);
            self.settings_dirty = true;
            self.cw_profile_save("speech.cw.keying_wpm");
        }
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
            let level = sidetone_level(&self.settings);
            Sidetone::start(cw.sidetone_hz, level, cw.sidetone_low_delay, move |s| {
                let _ = status_out.send(FromKeyer::Sidetone(s));
                wake.wake();
            })
            .inspect(|s| s.set_edge(sidetone_edge_ms(&self.settings, options.unit_ms)))
            .map_err(|e| sidetone_failed = Some(e.to_string()))
            .ok()
        } else {
            None
        };
        let stepped = self.cw_input.stepped;
        let origin = if stepped {
            stepped_origin(Instant::now(), STEPPED_BACK)
        } else {
            Instant::now()
        };
        let shared = Shared::new(to_keyer, origin);
        lock(&shared.filter).set_ms(contact_filter_ms(&self.settings, options.unit_ms));
        let sidetone_sounding = sidetone.is_some();
        let mut lp = KeyingLoop::new(
            KeyingCore::new(options, decoder),
            decoder,
            Arc::clone(&shared),
            sidetone,
        );
        lp.from_hand.on = self.settings.speech.cw.keying_speed_from_hand;
        lp.limits = Some(limits(&self.settings));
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
            hand_wpm: None,
            reader_speeds: 0,
        });
        // Settings per key (D9): the key in use is learned, never recalled,
        // the first time it is needed.
        self.cw_profile_learn();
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

    /// The commands "CW keying slower" and "CW keying faster": the keying
    /// speed by one word per minute, within 5 to 60, whether keying is on
    /// or not. From "same as character speed", the first press starts
    /// from the character speed in effect and leaves "same"; the listening
    /// speed is not touched. While a speed taken from the hand is in
    /// effect (D10), the step starts from it, and the result is the
    /// reader's own choice: it is the speed the keyer uses. A running
    /// keyer takes the speed at its next element (crate::settings_schema's
    /// settings_changed sends the options).
    pub(crate) fn cw_keying_speed_step(&mut self, faster: bool) -> Vec<Effect> {
        use textweaver_store::{CW_KEYING_STEP, CW_MAX_KEYING_WPM, CW_MIN_WPM};
        let now = self.cw_keying_speed_in_effect();
        let next = if faster {
            now.saturating_add(CW_KEYING_STEP).min(CW_MAX_KEYING_WPM)
        } else {
            now.saturating_sub(CW_KEYING_STEP).max(CW_MIN_WPM)
        };
        if self.settings.speech.cw.keying_wpm == CwOrSame::Own(next) {
            // The setting holds already; a speed from the hand gives way.
            self.cw_reader_speed();
        } else if let Err(why) =
            self.set_setting("speech.cw.keying_wpm", serde_json::Value::from(next))
        {
            self.error(&why);
            return vec![Effect::Redraw];
        }
        let wpm = self.cw_keying_speed_in_effect();
        let id = if wpm <= CW_MIN_WPM {
            "cw-keying-speed-slowest"
        } else if wpm >= CW_MAX_KEYING_WPM {
            "cw-keying-speed-fastest"
        } else {
            "cw-keying-speed"
        };
        let said = self.msg_args(id, &args!["wpm" => wpm]);
        self.tell(&said);
        vec![Effect::Redraw]
    }

    /// The keying speed the keyer uses, in words per minute: the speed
    /// taken from the hand while it is followed and keying is on (D10),
    /// else the setting's.
    pub(crate) fn cw_keying_speed_in_effect(&self) -> u16 {
        self.cw_hand_speed()
            .unwrap_or_else(|| self.settings.speech.cw.keying_speed())
    }

    /// The speed taken from the hand, while it is followed, keying is on
    /// and the reader has not chosen one since (D10).
    pub(crate) fn cw_hand_speed(&self) -> Option<u16> {
        self.cw_keying
            .as_ref()
            .and_then(|k| k.hand_wpm)
            .filter(|_| self.settings.speech.cw.keying_speed_from_hand)
    }

    /// The reader chose the keying speed (D10): a speed taken from the
    /// hand gives way to it at once, the keyer takes the setting's speed,
    /// and only a speed the hand keys after this is saved when keying
    /// turns off.
    pub(crate) fn cw_reader_speed(&mut self) {
        if let Some(k) = self.cw_keying.as_mut() {
            k.hand_wpm = None;
            k.reader_speeds += 1;
            let _ = k
                .shared
                .to_keyer
                .send(ToKeyer::ReaderSpeed(k.reader_speeds));
        }
        self.cw_keying_settings_changed();
    }

    /// A keying setting set by the reader (a settings screen, a command,
    /// a script): the keying speed is the reader's choice (D10), settings
    /// per key learns its key or recalls on a new choice of keys, and a
    /// profile's setting is saved for the key in use (D9).
    pub(crate) fn cw_keying_setting_set(&mut self, path: &str) {
        match path {
            "speech.cw.keying_wpm" => self.cw_reader_speed(),
            "speech.cw.wpm" if self.settings.speech.cw.keying_wpm == CwOrSame::Same => {
                self.cw_reader_speed();
            }
            "speech.cw.profile_per_input" => self.cw_profile_learn(),
            "speech.cw.keys_preset" if self.cw_keying.is_some() => {
                let _ = self.cw_profile_follow();
            }
            _ => {}
        }
        self.cw_profile_save(path);
    }

    /// The key in use for settings per key (D9, K8), as its table key and
    /// the words that name it: the MIDI input that is open (while keying
    /// is off, the chosen one if it is listed as connected), else the
    /// keyboard keys if any are set, else the mouse.
    pub(crate) fn cw_key_in_use(&self) -> (String, String) {
        let cw = &self.settings.speech.cw;
        let listening = self
            .cw_keying
            .as_ref()
            .and_then(|k| k.midi_listening.first().cloned());
        let chosen = (!cw.midi_off() && !cw.midi_input.trim().is_empty())
            .then(|| cw.midi_input.trim().to_owned());
        let open = match (&chosen, self.cw_keying.is_some()) {
            // While keying is on only the chosen input listens.
            (Some(id), true) => listening.as_ref().map(|_| id.clone()),
            (Some(id), false) => self
                .device_lists
                .midi
                .items()
                .iter()
                .any(|p| crate::cw_midi::saved_id(&p.id) == id.as_str())
                .then(|| id.clone()),
            (None, _) => listening,
        };
        if let Some(id) = open {
            return (
                format!("midi-{}", plain_name(&id)),
                self.msg(kind_message(textweaver_cw::SourceKind::Midi)),
            );
        }
        if cw.keys_preset != CwKeys::Off {
            return (
                "keys".into(),
                self.msg(kind_message(textweaver_cw::SourceKind::Keys)),
            );
        }
        (
            "mouse".into(),
            self.msg(kind_message(textweaver_cw::SourceKind::Mouse)),
        )
    }

    /// Settings per key (D9): the key in use is learned, never recalled,
    /// when none is known yet (the session's first keying, its first
    /// change of a profile's setting, or settings per key just turned on).
    /// A key with no saved settings starts its profile from those in
    /// effect. Off, nothing is known.
    pub(crate) fn cw_profile_learn(&mut self) {
        if !self.settings.speech.cw.profile_per_input {
            self.cw_input.profile_key = None;
            return;
        }
        if self.cw_input.profile_key.is_some() {
            return;
        }
        let key = self.cw_key_in_use().0;
        let cw = &mut self.settings.speech.cw;
        if !cw.profiles.contains_key(&key) {
            let now = cw.key_profile();
            cw.profiles.insert(key.clone(), now);
            self.settings_dirty = true;
        }
        self.cw_input.profile_key = Some(key);
    }

    /// Settings per key (D9): when the input in use changes to another,
    /// known one (a MIDI input arrived or left while keying, or the
    /// keyboard keys were chosen while keying), its saved settings become
    /// the ordinary ones and are said. A change of a profile's own
    /// setting, and keying turning off and on, never recall. Returns
    /// whether settings were recalled (and put into effect here).
    pub(crate) fn cw_profile_follow(&mut self) -> bool {
        if !self.settings.speech.cw.profile_per_input || self.cw_input.profile_key.is_none() {
            self.cw_profile_learn();
            return false;
        }
        let (key, name) = self.cw_key_in_use();
        if self.cw_input.profile_key.as_deref() == Some(key.as_str()) {
            return false;
        }
        self.cw_input.profile_key = Some(key.clone());
        let cw = &mut self.settings.speech.cw;
        let now = cw.key_profile();
        match cw.profiles.get(&key).copied() {
            Some(saved) if saved == now => false,
            Some(saved) => {
                cw.use_profile(saved);
                self.settings.validate();
                self.settings_dirty = true;
                // The recalled speed is the reader's own, saved choice.
                self.cw_reader_speed();
                let mut parts = vec![format!("{name}.")];
                parts.extend(self.keyer_parts().into_iter().take(1));
                self.note(&parts.join(" "));
                true
            }
            None => {
                cw.profiles.insert(key, now);
                self.settings_dirty = true;
                false
            }
        }
    }

    /// Settings per key (D9): a change to one of a profile's settings is
    /// saved to the profile of the key in use, learned first if none is
    /// known.
    pub(crate) fn cw_profile_save(&mut self, path: &str) {
        let cw = &self.settings.speech.cw;
        if !cw.profile_per_input {
            return;
        }
        let Some(field) = path.strip_prefix("speech.cw.") else {
            return;
        };
        let now = cw.key_profile();
        if !now.settings().iter().any(|(k, _)| *k == field) {
            return;
        }
        self.cw_profile_learn();
        let Some(key) = self.cw_input.profile_key.clone() else {
            return;
        };
        self.settings.speech.cw.profiles.insert(key, now);
        self.settings_dirty = true;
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
                // Keys that tap key with no releases (crate::cw_tap).
                if keys.map.is_some() {
                    "cw-tap-terminal-only"
                } else {
                    "cw-keys-terminal-none"
                }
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

    /// "Now" for a change that comes with no time of its own (a setting,
    /// a speed step, the frontend learning more): the real clock, which
    /// the keying thread and the frontends' key events also read. In
    /// stepped mode, where every time comes from the test, the keying
    /// clock's latest time instead, so such a change never moves the
    /// clock past the test's own times (which would skip, unseen, the
    /// tones between them).
    pub(crate) fn cw_keying_clock_now(&self) -> Instant {
        let real = Instant::now();
        let Some(k) = self.cw_keying.as_ref() else {
            return real;
        };
        match k.stepped.as_ref() {
            Some(st) => k.shared.origin + Duration::from_secs_f64(st.lp.last.max(0.0) / 1000.0),
            None => real,
        }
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
        let now = self.cw_keying_clock_now();
        let map = midi_map(&self.settings);
        let mut options = keyer_options(&self.settings);
        let decoder = decoder_options(&self.settings);
        let from_hand = self.settings.speech.cw.keying_speed_from_hand;
        let (filter_set, edge_set) = limits(&self.settings);
        let Some(k) = self.cw_keying.as_ref() else {
            return;
        };
        // A speed taken from the hand stays while it is followed, until the
        // reader chooses one (D10).
        if from_hand && let Some(wpm) = k.hand_wpm {
            options.unit_ms = 1200.0 / f64::from(wpm);
        }
        // The caps follow the unit in effect, the hand's when taken.
        let tone = sidetone_tone(&self.settings, options.unit_ms);
        lock(&k.shared.filter).set_ms(contact_filter_ms(&self.settings, options.unit_ms));
        let _ = k.shared.to_keyer.send(ToKeyer::Options(options, decoder));
        let _ = k.shared.to_keyer.send(ToKeyer::FromHand(from_hand));
        let _ = k.shared.to_keyer.send(tone);
        let _ = k
            .shared
            .to_keyer
            .send(ToKeyer::Limits(filter_set, edge_set));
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
        if let Some(id) = status.message_id() {
            let msg = self.msg_args(id, &status.message_args());
            if status.is_warning() {
                self.warn(&msg);
            } else {
                self.tell(&msg);
            }
        } else {
            log::info!("CW keying: MIDI: {status:?}");
        }
        // A MIDI input that arrived or left may change the key in use.
        let _ = self.cw_profile_follow();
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
        // Presses dropped and not yet said, once their five seconds pass.
        self.cw_tap_say_dropped(now);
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
                FromKeyer::TapsDropped(n) => self.cw_tap_dropped(n, now),
                FromKeyer::HandSpeed(wpm, say, reader) => {
                    // A speed taken before the reader's last choice is late
                    // news: the reader's choice stands.
                    let Some(k) = self.cw_keying.as_mut() else {
                        continue;
                    };
                    if k.reader_speeds != reader {
                        continue;
                    }
                    k.hand_wpm = Some(wpm);
                    if say {
                        let msg = self.msg_args("cw-keying-speed-from-hand", &args!["wpm" => wpm]);
                        self.note(&msg);
                    }
                }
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

    /// A computer started less than the step back ago, as a fresh CI
    /// runner is: asked for a step back longer than the clock has run, the
    /// stepped clock starts at the earliest time the clock can give, so
    /// before a time made two seconds ago (it started at `now`, and the
    /// keying tests failed on a fresh runner, "0").
    #[test]
    fn the_stepped_clock_starts_before_a_young_clock() {
        let now = Instant::now();
        let t0 = now.checked_sub(Duration::from_secs(2)).unwrap();
        // Longer than any clock has run.
        let back = Duration::MAX;
        assert!(now.checked_sub(back).is_none());
        let origin = stepped_origin(now, back);
        assert!(origin <= t0);
        assert!(origin.checked_sub(Duration::from_micros(2)).is_none());
        // A step back that exists is taken as asked.
        let asked = stepped_origin(t0, Duration::from_millis(1));
        assert_eq!(asked, t0.checked_sub(Duration::from_millis(1)).unwrap());
    }

    #[test]
    fn keyer_options_follow_the_settings() {
        let mut s = Settings::default();
        let o = keyer_options(&s);
        assert_eq!(o.mode, KeyerMode::IambicB);
        // Beta 7, wave 4 (B3): a new user keys at 12 words per minute.
        assert!((o.unit_ms - 100.0).abs() < 1e-9);
        assert!(o.dit_memory && o.dah_memory);
        assert_eq!(o.weight, 50);
        s.speech.cw.keyer = CwKeyer::Straight;
        s.speech.cw.keying_wpm = CwOrSame::Same;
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
        s.speech.cw.keying_wpm = CwOrSame::Own(60);
        use textweaver_store::CwMemory;
        s.speech.cw.keyer_memory = CwMemory::Off;
        s.speech.cw.keyer_weight = 60;
        let o = keyer_options(&s);
        assert!((o.unit_ms - 20.0).abs() < 1e-9);
        assert!(!o.dit_memory && !o.dah_memory);
        assert_eq!(o.weight, 60);
        // Each memory alone.
        s.speech.cw.keyer_memory = CwMemory::Dit;
        let o = keyer_options(&s);
        assert!(o.dit_memory && !o.dah_memory);
        s.speech.cw.keyer_memory = CwMemory::Dah;
        let o = keyer_options(&s);
        assert!(!o.dit_memory && o.dah_memory);
        // A speed of 0 cannot reach the keyer as an endless unit.
        s.speech.cw.keying_wpm = CwOrSame::Own(0);
        assert!(keyer_options(&s).unit_ms.is_finite());
    }

    /// The dah length and the repeat pause: today's keyer at their
    /// defaults, the settings' values otherwise.
    #[test]
    fn dah_length_and_repeat_pause_reach_the_keyer() {
        let mut s = Settings::default();
        let o = keyer_options(&s);
        let plain = KeyerOptions::default();
        assert_eq!((o.dah_units, o.repeat_pause_ms), (plain.dah_units, 0.0));
        s.speech.cw.keyer_dah = 3.5;
        s.speech.cw.repeat_pause_ms = 120;
        let o = keyer_options(&s);
        assert!((o.dah_units - 3.5).abs() < 1e-9);
        assert!((o.repeat_pause_ms - 120.0).abs() < 1e-9);
    }

    #[test]
    fn decoder_options_follow_the_settings() {
        let mut s = Settings::default();
        let d = decoder_options(&s);
        assert!((d.word_gap_units - 5.0).abs() < 1e-9);
        assert!(d.auto_space);
        // The letter gap and patience at their defaults are today's.
        let plain = DecoderOptions::default();
        assert!((d.char_gap_units - plain.char_gap_units).abs() < 1e-9);
        assert_eq!(d.patience, Patience::Normal);
        s.speech.cw.word_gap = 9;
        s.speech.cw.auto_space = false;
        s.speech.cw.letter_gap = 4.0;
        s.speech.cw.decoder_patience = CwPatience::Loose;
        let d = decoder_options(&s);
        assert!((d.word_gap_units - 9.0).abs() < 1e-9);
        assert!(!d.auto_space);
        assert!((d.char_gap_units - 4.0).abs() < 1e-9);
        assert_eq!(d.patience, Patience::Loose);
        // The word gap in effect stays one unit above the letter gap.
        s.speech.cw.word_gap = 4;
        s.speech.cw.letter_gap = 6.0;
        assert!((decoder_options(&s).word_gap_units - 7.0).abs() < 1e-9);
        s.speech.cw.decoder_patience = CwPatience::Steady;
        assert_eq!(decoder_options(&s).patience, Patience::Steady);
    }

    /// A keying loop on the stand-in clock, at 12 words per minute, with
    /// paddles in iambic B; no thread, no sound.
    fn loop_at_12() -> (KeyingLoop, Instant) {
        let s = Settings::default();
        let (tx, _rx) = channel();
        let origin = Instant::now();
        let shared = Shared::new(tx, origin);
        let d = decoder_options(&s);
        let lp = KeyingLoop::new(KeyingCore::new(keyer_options(&s), d), d, shared, None);
        (lp, origin)
    }

    /// Keys `n` dits on the straight key at `wpm` from `at_ms`, a pass at
    /// each change; returns the end and what the passes sent.
    fn straight_dits(
        lp: &mut KeyingLoop,
        origin: Instant,
        n: usize,
        wpm: f64,
        mut at_ms: f64,
    ) -> (f64, Vec<FromKeyer>) {
        let unit = 1200.0 / wpm;
        let mut got = Vec::new();
        for _ in 0..n {
            for (down, len) in [(true, unit), (false, unit)] {
                let at = origin + Duration::from_secs_f64(at_ms / 1000.0);
                let p = lp.pass(vec![ToKeyer::Contact(Input::Straight, down, at)], at_ms);
                got.extend(p.out);
                at_ms += len;
            }
        }
        (at_ms, got)
    }

    fn hand_speeds(got: &[FromKeyer]) -> Vec<(u16, bool)> {
        got.iter()
            .filter_map(|f| match f {
                FromKeyer::HandSpeed(w, say, _) => Some((*w, *say)),
                _ => None,
            })
            .collect()
    }

    /// D10: off, the straight key changes nothing; on, the paddles take
    /// the hand's speed after eight tones, once in five seconds, and say
    /// it at the next paddle press only.
    #[test]
    fn the_paddles_take_the_speed_of_the_straight_key() {
        let (mut lp, origin) = loop_at_12();
        let (_, got) = straight_dits(&mut lp, origin, 12, 20.0, 0.0);
        assert!(hand_speeds(&got).is_empty());
        assert!((lp.core.keyer().options().unit_ms - 100.0).abs() < 1e-9);
        let (mut lp, origin) = loop_at_12();
        lp.pass(vec![ToKeyer::FromHand(true)], 0.0);
        // Seven tones: not yet.
        let (end7, got) = straight_dits(&mut lp, origin, 7, 20.0, 0.0);
        assert!(hand_speeds(&got).is_empty());
        let (later, got) = straight_dits(&mut lp, origin, 5, 20.0, end7);
        let taken = hand_speeds(&got);
        assert_eq!(taken.len(), 1, "{taken:?}");
        let (wpm, said) = taken[0];
        assert!(!said);
        assert!((18..=22).contains(&wpm), "{wpm}");
        let unit = lp.core.keyer().options().unit_ms;
        assert!((unit - 1200.0 / f64::from(wpm)).abs() < 1e-9);
        // The straight key's own presses say nothing; the next paddle
        // press says the speed, once.
        let at = origin + Duration::from_secs_f64((later + 2000.0) / 1000.0);
        let p = lp.pass(
            vec![
                ToKeyer::Contact(Input::Dit, true, at),
                ToKeyer::Contact(Input::Dit, false, at),
            ],
            later + 2000.0,
        );
        assert_eq!(hand_speeds(&p.out), [(wpm, true)]);
        let p = lp.pass(vec![ToKeyer::Contact(Input::Dit, true, at)], later + 2000.0);
        assert!(hand_speeds(&p.out).is_empty());
    }

    /// D10: within five seconds of a change, and by less than two words
    /// per minute, the speed stays; turned off, nothing more is taken.
    #[test]
    fn the_speed_from_the_hand_moves_slowly() {
        let (mut lp, origin) = loop_at_12();
        lp.pass(vec![ToKeyer::FromHand(true)], 0.0);
        let (end, got) = straight_dits(&mut lp, origin, 10, 20.0, 0.0);
        assert_eq!(hand_speeds(&got).len(), 1);
        // Faster at once: held back by the five seconds.
        let (_, got) = straight_dits(&mut lp, origin, 4, 30.0, end + 200.0);
        assert!(hand_speeds(&got).is_empty());
        // Off: nothing more is taken, however long the hand keys.
        let (mut lp, origin) = loop_at_12();
        lp.pass(vec![ToKeyer::FromHand(true)], 0.0);
        let (end, _) = straight_dits(&mut lp, origin, 10, 20.0, 0.0);
        lp.pass(vec![ToKeyer::FromHand(false)], end);
        let (_, got) = straight_dits(&mut lp, origin, 30, 30.0, end + 6000.0);
        assert!(hand_speeds(&got).is_empty());
    }

    /// D10 with the review's must-fix 2: the reader's choice of speed wins
    /// over a speed taken before it, and holds until the hand keys afresh;
    /// a speed taken after it carries the choice's number.
    #[test]
    fn the_readers_speed_holds_until_the_hand_keys_again() {
        let (mut lp, origin) = loop_at_12();
        lp.pass(vec![ToKeyer::FromHand(true)], 0.0);
        let (end, got) = straight_dits(&mut lp, origin, 10, 20.0, 0.0);
        assert_eq!(hand_speeds(&got).len(), 1);
        // The reader chooses 15.
        let mut s = Settings::default();
        s.speech.cw.keying_wpm = CwOrSame::Own(15);
        let d = decoder_options(&s);
        lp.pass(
            vec![
                ToKeyer::ReaderSpeed(1),
                ToKeyer::Options(keyer_options(&s), d),
            ],
            end,
        );
        assert!((lp.core.keyer().options().unit_ms - 80.0).abs() < 1e-9);
        // Long after, a few more tones at 20: not enough to move it.
        let (end, got) = straight_dits(&mut lp, origin, 7, 20.0, end + 6000.0);
        assert!(hand_speeds(&got).is_empty(), "{:?}", hand_speeds(&got));
        assert!((lp.core.keyer().options().unit_ms - 80.0).abs() < 1e-9);
        // The hand keys on: its speed is taken, after the choice.
        let (_, got) = straight_dits(&mut lp, origin, 6, 20.0, end);
        let taken: Vec<u64> = got
            .iter()
            .filter_map(|f| match f {
                FromKeyer::HandSpeed(_, _, n) => Some(*n),
                _ => None,
            })
            .collect();
        assert_eq!(taken, [1]);
    }

    /// The review's should-fix 4: the contact filter's cap follows the
    /// speed taken from the hand (D2, K4).
    #[test]
    fn the_filter_cap_follows_the_hands_speed() {
        let (mut lp, origin) = loop_at_12();
        lp.pass(
            vec![ToKeyer::FromHand(true), ToKeyer::Limits(30.0, 5.0)],
            0.0,
        );
        // At 12 words per minute half a dit is 50 ms: 30 stands.
        assert!((lock(&lp.shared.filter).ms() - 30.0).abs() < 1e-9);
        let (_, got) = straight_dits(&mut lp, origin, 10, 45.0, 0.0);
        let taken = hand_speeds(&got);
        assert_eq!(taken.len(), 1, "{taken:?}");
        let half = 600.0 / f64::from(taken[0].0);
        assert!(half < 30.0, "{half}");
        assert!((lock(&lp.shared.filter).ms() - half).abs() < 1e-9);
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
        let mut config = crate::AppConfig::for_tests();
        crate::testing::morse_features_on(&mut config.settings);
        let mut app = App::new(config);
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
