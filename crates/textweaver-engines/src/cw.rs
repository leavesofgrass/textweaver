//! CW (Morse code) as a speech engine.
//!
//! The engine sends the text as a tone in Morse code, character by
//! character, exactly as written (it declares [`Caps::RAW_TEXT`], so the
//! speech service normalizes nothing). `textweaver-cw` schedules and
//! renders each utterance at once, and the shared [`Playback`] client
//! plays it: the word events come from the schedule, so the highlight and
//! RSVP follow the word being sent to the sample, and they stop with the
//! audio when it pauses. Structural pauses are silence in the same feed.
//! Audio export writes the same samples, with the same word times.
//!
//! CW is chosen, never fallen back to: its registry entry is opt-in, so
//! the rule that textweaver always speaks if any engine can never lands
//! on Morse code.
//!
//! The options ([`CwOptions`], from `[speech.cw]`) are shared by the
//! process and read at each utterance, so a new speed or tone applies
//! from the next sentence without restarting speech ([`set_options`]).
//! Pitch keys move the tone by semitones; the volume keys scale it.
//!
//! As each character starts to sound, it is recorded in
//! [`textweaver_cw::sending()`] for the status line.

use std::collections::VecDeque;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use textweaver_core::{Utterance, UtteranceId};
use textweaver_cw::{Options, RenderOptions, Schedule, Timing, schedule, sending, to_samples};
use textweaver_enginehost::audio::{self, DEFAULT_OUTPUT_BUFFER_MS, UNDERRUNS_TO_GROW};
use textweaver_enginehost::{AudioOutput, EndStatus, Playback, Player, wav};
use textweaver_speech::{
    BackendId, BackendInfo, Caps, EventSink, FileSynthesis, RawEvent, SpeechBackend, SpeechError,
    Voice, VoiceParams, WordTiming,
};
use textweaver_store::Settings;

/// The engine's id: `[speech] backend = "cw"`.
pub const BACKEND_ID: BackendId = "cw";

/// The sample rate CW is rendered at.
pub const SAMPLE_RATE: u32 = 22_050;

/// What the engine can do.
pub const CAPS: Caps = Caps::WORD_EVENTS
    .union(Caps::AUDIO_CLOCK)
    .union(Caps::PLAYBACK_EVENTS)
    .union(Caps::PAUSE)
    .union(Caps::PITCH)
    .union(Caps::VOLUME)
    .union(Caps::SYNTH_TO_FILE)
    .union(Caps::SILENCE)
    .union(Caps::RAW_TEXT);

/// How CW sounds, from `[speech.cw]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CwOptions {
    /// Character speed, words per minute.
    pub wpm: u16,
    /// Effective (Farnsworth) speed, words per minute.
    pub effective_wpm: u16,
    /// The tone at the voice's own pitch, in hertz.
    pub tone_hz: u16,
    /// The tone's level, percent of full scale.
    pub volume: u8,
    /// Read prosigns written as `<BT>`.
    pub prosigns: bool,
}

impl Default for CwOptions {
    fn default() -> Self {
        CwOptions::from_settings(&Settings::default())
    }
}

impl CwOptions {
    /// The options `settings` give.
    pub fn from_settings(settings: &Settings) -> Self {
        let cw = &settings.speech.cw;
        CwOptions {
            wpm: cw.wpm,
            effective_wpm: cw.effective_wpm,
            tone_hz: cw.tone_hz,
            volume: cw.volume,
            prosigns: cw.prosigns,
        }
    }

    fn schedule_options(&self) -> Options {
        Options {
            timing: Timing::new(self.wpm, self.effective_wpm),
            prosigns: self.prosigns,
        }
    }
}

static OPTIONS: Mutex<Option<CwOptions>> = Mutex::new(None);

/// Sets the options every CW engine in the process uses from its next
/// utterance on. [`crate::speech_registry_for`] and the app call it when
/// `[speech.cw]` changes.
pub fn set_options(options: CwOptions) {
    *OPTIONS.lock().unwrap_or_else(|e| e.into_inner()) = Some(options);
}

/// The options in effect.
pub fn options() -> CwOptions {
    OPTIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .unwrap_or_default()
}

/// The registry entry: opt-in, always available.
pub fn backend_description() -> BackendInfo {
    BackendInfo {
        id: BACKEND_ID,
        name: "CW (Morse code)",
        priority: -100,
        opt_in: true,
        available: true,
        caps: CAPS,
    }
}

/// One utterance queued or sounding, for the status line.
#[derive(Debug)]
struct Queued {
    id: UtteranceId,
    /// Each character: its first sample, its label, and its word.
    chars: Vec<(u64, String, usize)>,
    /// Each word's byte range and first sample.
    words: Vec<(Range<u32>, u64)>,
    skipped: u32,
    /// The next character not yet recorded as sent.
    next: usize,
    /// The word of the last character recorded.
    last_word: Option<usize>,
    /// The feed position when a word was reached, and that word's sample.
    anchor: Option<(u64, u64)>,
}

/// Forwards events and keeps a copy, so the status line can follow them.
struct Tap<'a> {
    inner: &'a mut dyn EventSink,
    seen: Vec<(UtteranceId, RawEvent)>,
}

impl EventSink for Tap<'_> {
    fn emit(&mut self, id: UtteranceId, event: RawEvent) {
        self.seen.push((id, event.clone()));
        self.inner.emit(id, event);
    }

    fn is_current(&self, id: UtteranceId) -> bool {
        self.inner.is_current(id)
    }
}

/// The CW engine (see the module docs).
pub struct CwBackend {
    playback: Playback<()>,
    params: VoiceParams,
    /// The utterance whose audio is in but not yet ended: its end waits
    /// for a structural pause the service may ask for right after
    /// `speak`.
    open: Option<u64>,
    queued: VecDeque<Queued>,
}

impl std::fmt::Debug for CwBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CwBackend")
            .field("playback", &self.playback)
            .field("queued", &self.queued.len())
            .finish_non_exhaustive()
    }
}

impl CwBackend {
    /// An engine playing to `output` (the silent output in tests).
    pub fn new(output: AudioOutput) -> Self {
        CwBackend {
            playback: Playback::new(BACKEND_ID, output, SAMPLE_RATE),
            params: VoiceParams::default(),
            open: None,
            queued: VecDeque::new(),
        }
    }

    /// `text` scheduled and rendered with the current options and pitch.
    fn render(&self, text: &str) -> (Schedule, Vec<i16>) {
        let o = options();
        let s = schedule(text, &o.schedule_options());
        let semitones = f64::from(self.params.pitch.semitones());
        let render = RenderOptions {
            sample_rate: SAMPLE_RATE,
            hz: f64::from(o.tone_hz) * 2f64.powf(semitones / 12.0),
            level: f64::from(o.volume.min(100)) / 100.0,
            ..RenderOptions::default()
        };
        let pcm = textweaver_cw::render(&s, &render);
        (s, pcm)
    }

    /// Ends the utterance whose audio is all in.
    fn close_open(&mut self) {
        if let Some(token) = self.open.take() {
            self.playback.on_end(token, EndStatus::Done);
        }
    }

    /// Emits what the playback clock reached, and records the characters
    /// that started to sound.
    fn emit(&mut self, sink: &mut dyn EventSink) {
        let mut tap = Tap {
            inner: sink,
            seen: Vec::new(),
        };
        self.playback.emit(&mut tap);
        let consumed = self.playback.feed().consumed();
        for (id, event) in tap.seen {
            match event {
                RawEvent::Word { byte_range, .. } => {
                    if let Some(q) = self.queued.iter_mut().find(|q| q.id == id)
                        && let Some((_, at)) = q.words.iter().find(|(r, _)| *r == byte_range)
                    {
                        q.anchor = Some((consumed, *at));
                    }
                }
                RawEvent::Finished => {
                    if let Some(i) = self.queued.iter().position(|q| q.id == id)
                        && let Some(mut q) = self.queued.remove(i)
                    {
                        record(&mut q, u64::MAX);
                        sending().skipped(q.skipped);
                    }
                    if self.queued.is_empty() {
                        sending().quiet();
                    }
                }
                RawEvent::Cancelled => self.queued.retain(|q| q.id != id),
                _ => {}
            }
        }
        if let Some(q) = self.queued.front_mut()
            && let Some((at, sample)) = q.anchor
        {
            let pos = sample + consumed.saturating_sub(at);
            record(q, pos);
        }
    }
}

/// Records `q`'s characters that start at or before sample `pos`.
fn record(q: &mut Queued, pos: u64) {
    while let Some((start, label, word)) = q.chars.get(q.next) {
        if *start > pos {
            break;
        }
        let new_word = q.last_word.is_some_and(|w| w != *word) || q.last_word.is_none();
        sending().sent(label, new_word);
        q.last_word = Some(*word);
        q.next += 1;
    }
}

impl SpeechBackend for CwBackend {
    fn id(&self) -> BackendId {
        BACKEND_ID
    }

    fn capabilities(&self) -> Caps {
        let mut caps = CAPS;
        if self.playback.output() == AudioOutput::Device {
            caps |= Caps::TONES;
        }
        caps
    }

    fn voices(&self) -> Result<Vec<Voice>, SpeechError> {
        Ok(vec![Voice {
            id: "tone".into(),
            name: "Morse tone".into(),
            languages: Vec::new(),
            gender: None,
            tags: vec!["CW".into()],
        }])
    }

    fn set_params(&mut self, params: &VoiceParams) -> Result<(), SpeechError> {
        self.playback.set_gain(params.volume.fraction());
        self.params = params.clone();
        Ok(())
    }

    fn effective_wpm(&self) -> u16 {
        options().effective_wpm
    }

    fn speak(
        &mut self,
        utterance: &Utterance,
        sink: &mut dyn EventSink,
    ) -> Result<(), SpeechError> {
        self.close_open();
        let (s, pcm) = self.render(&utterance.text);
        let token = self.playback.next_token();
        self.playback.enqueue(utterance.id, token, 0, ());
        if let Err(e) = self.playback.ensure_player() {
            self.playback.on_error(token, e.to_string());
            self.playback.on_end(token, EndStatus::Failed);
            self.playback.emit(sink);
            return Ok(());
        }
        let words: Vec<(Range<u32>, u64)> = s
            .words
            .iter()
            .map(|w| (w.byte_range.clone(), to_samples(w.start_ms, SAMPLE_RATE)))
            .collect();
        for (range, at) in &words {
            let range = range.clone();
            self.playback.on_word(token, *at, move |_| Some(range));
        }
        self.playback.on_audio(token, &pcm);
        self.open = Some(token);
        self.queued.push_back(Queued {
            id: utterance.id,
            chars: s
                .chars
                .iter()
                .map(|c| {
                    (
                        to_samples(c.start_ms, SAMPLE_RATE),
                        c.symbol.label(),
                        c.word,
                    )
                })
                .collect(),
            words,
            skipped: s.skipped,
            next: 0,
            last_word: None,
            anchor: None,
        });
        self.emit(sink);
        Ok(())
    }

    fn poll(&mut self, sink: &mut dyn EventSink) {
        self.close_open();
        self.emit(sink);
    }

    fn silence_after(&mut self, id: UtteranceId, ms: u32) {
        self.playback.silence_after(id, ms);
    }

    fn stop(&mut self) {
        self.open = None;
        self.playback.stop();
        self.queued.clear();
        sending().quiet();
    }

    fn pause(&mut self) -> Result<(), SpeechError> {
        self.playback.pause();
        Ok(())
    }

    fn resume(&mut self) -> Result<(), SpeechError> {
        self.playback.resume();
        Ok(())
    }

    fn tone(&mut self, hz: f32, ms: u32) {
        self.playback.tone(hz, ms);
    }

    fn synthesize_to_file(&mut self, text: &str, path: &Path) -> Result<(), SpeechError> {
        let u = Utterance::literal(text, textweaver_core::CharPos(0));
        self.synthesize_utterance(&u, path).map(|_| ())
    }

    fn synthesize_utterance(
        &mut self,
        utterance: &Utterance,
        path: &Path,
    ) -> Result<FileSynthesis, SpeechError> {
        let (s, pcm) = self.render(&utterance.text);
        let pcm = wav::apply_gain(pcm, self.playback.gain());
        wav::write(path, &pcm, SAMPLE_RATE).map_err(|e| SpeechError::Io(e.to_string()))?;
        Ok(FileSynthesis {
            words: s
                .words
                .iter()
                .map(|w| {
                    let sample = to_samples(w.start_ms, SAMPLE_RATE);
                    WordTiming {
                        byte_range: w.byte_range.clone(),
                        audio_ms: u32::try_from(sample * 1000 / u64::from(SAMPLE_RATE))
                            .unwrap_or(u32::MAX),
                    }
                })
                .collect(),
        })
    }
}

/// The buffer the sidetone asks for when low delay is on.
pub const SIDETONE_BUFFER_MS: u32 = 20;
/// How often the watch looks at the output.
pub const WATCH_TICK: Duration = Duration::from_millis(250);
/// No output this long after trouble began: it is said.
pub const GRACE: Duration = Duration::from_secs(2);
/// One open with no answer this long is given up.
pub const OPEN_LIMIT: Duration = Duration::from_secs(10);
/// The least time from the start of one open to the start of the next.
pub const RETRY_EVERY: Duration = Duration::from_secs(2);
/// Tries end this long after trouble began.
pub const RETRY_LIMIT: Duration = Duration::from_secs(30);
/// A second restart inside this time is not said.
pub const RESTARTED_QUIET: Duration = Duration::from_secs(10);

/// [`RETRY_LIMIT`] in whole seconds, as the messages carry it.
const RETRY_SECONDS: u32 = 30;

/// What the sidetone's watch tells the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidetoneStatus {
    /// The output was opened again and is sounding.
    Restarted,
    /// No output; trying for `seconds` in all.
    Silent {
        /// How long the watch tries, in all.
        seconds: u32,
    },
    /// An output is sounding again after `Silent` or `GaveUp`.
    Back,
    /// No output after `seconds`; no more tries.
    GaveUp {
        /// How long the watch tried.
        seconds: u32,
    },
}

impl SidetoneStatus {
    /// The message that says it.
    pub fn message_id(&self) -> &'static str {
        match self {
            SidetoneStatus::Restarted => "cw-sidetone-restarted",
            SidetoneStatus::Silent { .. } => "cw-sidetone-silent",
            SidetoneStatus::Back => "cw-sidetone-back",
            SidetoneStatus::GaveUp { .. } => "cw-sidetone-gave-up",
        }
    }

    /// The seconds the message carries, if it carries any.
    pub fn seconds(&self) -> Option<u32> {
        match self {
            SidetoneStatus::Silent { seconds } | SidetoneStatus::GaveUp { seconds } => {
                Some(*seconds)
            }
            SidetoneStatus::Restarted | SidetoneStatus::Back => None,
        }
    }

    /// True for all but `Back`.
    pub fn is_warning(&self) -> bool {
        !matches!(self, SidetoneStatus::Back)
    }
}

/// The buffer to ask for, in milliseconds. With low delay off, speech's
/// size, always: the sidetone chooses nothing itself. With it on, the
/// sidetone's own small size, or after underruns grew it the larger of
/// the usual size and speech's; 0 (the audio system's own size) stays 0.
fn sidetone_buffer_ms(low_delay: bool, speech_ms: u32, grown: bool) -> u32 {
    if !low_delay || speech_ms == 0 {
        speech_ms
    } else if grown {
        speech_ms.max(DEFAULT_OUTPUT_BUFFER_MS)
    } else {
        SIDETONE_BUFFER_MS
    }
}

/// Where one open stands.
#[derive(Clone, Debug, PartialEq, Eq)]
enum OutputState {
    Opening,
    Open,
    Failed(String),
    Lost(String),
}

/// One opened (or opening) output. Dropping it closes it.
trait ToneOutput: Send {
    fn state(&self) -> OutputState;
    fn underruns(&self) -> u32;
}

/// What opens outputs: the sound device, or the tests' stand-in.
trait ToneOutputs: Send {
    /// Starts opening an output that plays the key and tone the two
    /// values carry, with a buffer of `buffer_ms`. Returns at once.
    fn open(
        &mut self,
        buffer_ms: u32,
        key: Arc<AtomicBool>,
        tone: Arc<AtomicU32>,
    ) -> Result<Box<dyn ToneOutput>, String>;
    /// The count of device choices now.
    fn choice(&self) -> u64;
    /// The size speech's outputs ask for now, in milliseconds.
    fn speech_buffer_ms(&self) -> u32;
}

/// The real outputs: the engine host's generator player on the chosen
/// sound device, in shared mode as every output is.
struct DeviceOutputs;

/// A player on the sound device.
struct DeviceOutput(Player);

impl ToneOutput for DeviceOutput {
    fn state(&self) -> OutputState {
        if let Some(why) = self.0.failure() {
            OutputState::Failed(why)
        } else if let Some(why) = self.0.lost() {
            OutputState::Lost(why)
        } else if self.0.is_open() {
            OutputState::Open
        } else {
            OutputState::Opening
        }
    }

    fn underruns(&self) -> u32 {
        self.0.underruns()
    }
}

impl ToneOutputs for DeviceOutputs {
    fn open(
        &mut self,
        buffer_ms: u32,
        key: Arc<AtomicBool>,
        tone: Arc<AtomicU32>,
    ) -> Result<Box<dyn ToneOutput>, String> {
        Player::start_generator_buffered(BACKEND_ID, SAMPLE_RATE, buffer_ms, generator(key, tone))
            .map(|p| Box::new(DeviceOutput(p)) as Box<dyn ToneOutput>)
            .map_err(|e| e.to_string())
    }

    fn choice(&self) -> u64 {
        audio::output_choice_changes()
    }

    fn speech_buffer_ms(&self) -> u32 {
        audio::output_buffer_ms()
    }
}

/// The output the watch holds.
struct Held {
    output: Box<dyn ToneOutput>,
    /// When its open started.
    since: Instant,
    /// The count of device choices read before its open started.
    choice: u64,
}

/// A time with no output held and open.
#[derive(Clone, Copy, Debug)]
struct Trouble {
    /// The step that started it.
    since: Instant,
    /// `Silent` was reported in it.
    silent: bool,
    /// It follows a `GaveUp`, so its end is `Back`.
    gave_up: bool,
    /// The growth of the buffer started it, so its quick end is not said.
    growth: bool,
    /// The output was lost again soon after an open: the time goes on
    /// until an output stays open [`RESTARTED_QUIET`].
    flapping: bool,
    /// `Restarted` was reported in it.
    restarted: bool,
    /// `Back` was reported in it.
    back: bool,
}

impl Trouble {
    /// A trouble time that starts at `since`.
    fn new(since: Instant) -> Self {
        Trouble {
            since,
            silent: false,
            gave_up: false,
            growth: false,
            flapping: false,
            restarted: false,
            back: false,
        }
    }
}

/// The watch's logic. No clock, no thread, no device: [`step`] is given
/// the time, and reaches the device only through [`ToneOutputs`].
///
/// [`step`]: SidetoneWatch::step
struct SidetoneWatch {
    outputs: Box<dyn ToneOutputs>,
    key: Arc<AtomicBool>,
    tone: Arc<AtomicU32>,
    low_delay: bool,
    /// Underruns grew the buffer, for the rest of this keying session.
    grown: bool,
    held: Option<Held>,
    /// When the last open started.
    last_open: Option<Instant>,
    /// The count of device choices kept at the last open.
    last_choice: Option<u64>,
    trouble: Option<Trouble>,
    /// The tries ended; only a new choice of device starts them again.
    given_up: bool,
    /// An output has been open in this sidetone's life.
    ever_open: bool,
    /// When `Restarted` was last reported.
    last_restarted: Option<Instant>,
    /// The trouble time that ended last, and the start of the open whose
    /// output ended it: lost again soon after, that time goes on.
    settled: Option<(Trouble, Instant)>,
}

impl SidetoneWatch {
    fn new(
        outputs: Box<dyn ToneOutputs>,
        key: Arc<AtomicBool>,
        tone: Arc<AtomicU32>,
        low_delay: bool,
    ) -> Self {
        SidetoneWatch {
            outputs,
            key,
            tone,
            low_delay,
            grown: false,
            held: None,
            last_open: None,
            last_choice: None,
            trouble: None,
            given_up: false,
            ever_open: false,
            last_restarted: None,
            settled: None,
        }
    }

    /// One look at `now`. Returns what to tell the app, in order.
    fn step(&mut self, now: Instant) -> Vec<SidetoneStatus> {
        let mut said = Vec::new();
        // (1) Given up: only a new choice of device starts again.
        if self.given_up {
            let choice = self.outputs.choice();
            if self.last_choice == Some(choice) {
                return said;
            }
            self.given_up = false;
            self.trouble = Some(Trouble {
                gave_up: true,
                ..Trouble::new(now)
            });
        }
        // (2) The output held: dropped for any of four reasons, or for
        // the growth of the buffer.
        let mut open_since = None;
        let mut growth = false;
        if let Some(held) = &self.held {
            let state = held.output.state();
            let since = held.since;
            let open_for = now.saturating_duration_since(since);
            let mut dropped = match &state {
                OutputState::Failed(why) => {
                    log::warn!("CW sidetone: the sound device did not open: {why}");
                    true
                }
                OutputState::Lost(why) => {
                    log::warn!("CW sidetone: the sound device was lost: {why}");
                    true
                }
                OutputState::Opening if open_for >= OPEN_LIMIT => {
                    log::warn!("CW sidetone: no answer from the sound device in 10 seconds");
                    true
                }
                OutputState::Opening | OutputState::Open => false,
            };
            // A loss soon after the open that ended a trouble time: that
            // time goes on, with what it has said.
            let resumed = match (&state, self.settled) {
                (OutputState::Lost(_), Some((t, at)))
                    if at == since && open_for < RESTARTED_QUIET =>
                {
                    Some(t)
                }
                _ => None,
            };
            if !dropped && self.outputs.choice() != held.choice {
                log::info!("CW sidetone: the output device was chosen again; opening it again");
                dropped = true;
            }
            if dropped {
                self.held = None;
                if let Some(t) = resumed {
                    log::info!("CW sidetone: lost again soon after it opened");
                    self.settled = None;
                    self.trouble = Some(Trouble {
                        flapping: true,
                        ..t
                    });
                }
            } else if state == OutputState::Open {
                if self.should_grow(held, now) {
                    log::warn!(
                        "CW sidetone: the sound device ran dry; opening it again with a larger buffer"
                    );
                    self.grown = true;
                    self.held = None;
                    growth = true;
                } else {
                    open_since = Some(since);
                }
            }
        }
        // (3) Open: the trouble time ends; after a loss soon after an
        // open, only once the output has stayed open.
        if let Some(since) = open_since {
            if let Some(mut t) = self.trouble {
                if t.flapping && now.saturating_duration_since(since) < RESTARTED_QUIET {
                    return said;
                }
                self.trouble = None;
                if t.silent || t.gave_up {
                    if !t.back {
                        t.back = true;
                        said.push(SidetoneStatus::Back);
                    }
                } else if self.ever_open && !t.growth && !t.restarted {
                    let quiet = self
                        .last_restarted
                        .is_some_and(|at| now.saturating_duration_since(at) < RESTARTED_QUIET);
                    if quiet {
                        log::info!("CW sidetone: restarted again within 10 seconds; not said");
                    } else {
                        t.restarted = true;
                        self.last_restarted = Some(now);
                        said.push(SidetoneStatus::Restarted);
                    }
                }
                self.settled = Some((t, since));
            }
            self.ever_open = true;
            return said;
        }
        let trouble = *self.trouble.get_or_insert(Trouble {
            growth,
            ..Trouble::new(now)
        });
        let age = now.saturating_duration_since(trouble.since);
        // (4) Thirty seconds: the tries end.
        if age >= RETRY_LIMIT {
            log::warn!("CW sidetone: no sound device in 30 seconds; no more tries");
            self.held = None;
            self.trouble = None;
            self.given_up = true;
            said.push(SidetoneStatus::GaveUp {
                seconds: RETRY_SECONDS,
            });
            return said;
        }
        // (5) Two seconds: the silence is said, once.
        if age >= GRACE
            && !trouble.silent
            && let Some(t) = self.trouble.as_mut()
        {
            t.silent = true;
            said.push(SidetoneStatus::Silent {
                seconds: RETRY_SECONDS,
            });
        }
        // (6) No output held: an open, no sooner than two seconds after
        // the start of the one before.
        let due = self
            .last_open
            .is_none_or(|at| now.saturating_duration_since(at) >= RETRY_EVERY);
        if self.held.is_none() && due {
            self.open(now);
        }
        said
    }

    /// The open output has had underruns: grow the buffer once, with the
    /// key up and the open two seconds old, and only when the grown size
    /// differs (a size left to the audio system has nothing to grow).
    fn should_grow(&self, held: &Held, now: Instant) -> bool {
        let speech = self.outputs.speech_buffer_ms();
        self.low_delay
            && !self.grown
            && sidetone_buffer_ms(true, speech, true) != sidetone_buffer_ms(true, speech, false)
            && held.output.underruns() >= UNDERRUNS_TO_GROW
            && !self.key.load(Ordering::Relaxed)
            && now.saturating_duration_since(held.since) >= RETRY_EVERY
    }

    /// Starts an open, the count of device choices read first.
    fn open(&mut self, now: Instant) {
        let choice = self.outputs.choice();
        let buffer_ms =
            sidetone_buffer_ms(self.low_delay, self.outputs.speech_buffer_ms(), self.grown);
        self.last_open = Some(now);
        self.last_choice = Some(choice);
        match self
            .outputs
            .open(buffer_ms, Arc::clone(&self.key), Arc::clone(&self.tone))
        {
            Ok(output) => {
                self.held = Some(Held {
                    output,
                    since: now,
                    choice,
                });
            }
            Err(why) => log::warn!("CW sidetone: the sound device did not open: {why}"),
        }
    }
}

/// The samples for one output: a fresh oscillator that reads the two
/// values at each sample, so the key's state and the pitch and level
/// carry over to a new output. A key already down rises over its edge.
fn generator(key: Arc<AtomicBool>, tone: Arc<AtomicU32>) -> impl FnMut() -> f32 + Send + 'static {
    let packed = tone.load(Ordering::Relaxed);
    let (pitch, level) = unpack(packed);
    let mut osc = textweaver_cw::Sidetone::new(SAMPLE_RATE, pitch, level, unpack_edge(packed));
    let mut current = packed;
    move || {
        let now = tone.load(Ordering::Relaxed);
        if now != current {
            if now & TONE_BITS != current & TONE_BITS {
                let (pitch, level) = unpack(now);
                osc.retune(SAMPLE_RATE, pitch, level);
            }
            if now >> EDGE_SHIFT != current >> EDGE_SHIFT {
                // Already the edge in effect for the speed (set by
                // `Sidetone::set_edge`); from the next tone, never inside one.
                osc.set_edge(SAMPLE_RATE, unpack_edge(now), f64::INFINITY);
            }
            current = now;
        }
        osc.next(key.load(Ordering::Relaxed))
    }
}

/// Starts a thread; the tests pass one that fails.
type SpawnWatch = fn(Box<dyn FnOnce() + Send>) -> std::io::Result<JoinHandle<()>>;

/// The watch's own thread.
fn spawn_watch(body: Box<dyn FnOnce() + Send>) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("cw-sidetone-watch".into())
        .spawn(body)
}

/// The watch thread's loop: a look at once, then one each tick, until
/// `stopped` closes (the sidetone was dropped). The output closes here,
/// on this thread. If a look panics, the tone has ended: that is told as
/// `GaveUp`, so keying says the sidetone is off and how to try again,
/// and the loop ends.
fn run_watch(
    mut watch: SidetoneWatch,
    stopped: &Receiver<()>,
    now: impl Fn() -> Instant,
    on_status: &mut dyn FnMut(SidetoneStatus),
) {
    let ran = catch_unwind(AssertUnwindSafe(|| {
        loop {
            for status in watch.step(now()) {
                on_status(status);
            }
            match stopped.recv_timeout(WATCH_TICK) {
                Err(RecvTimeoutError::Timeout) => {}
                Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }));
    drop(watch);
    if ran.is_err() {
        log::error!("CW sidetone: the watch stopped on a fault; the sidetone is off");
        let _ = catch_unwind(AssertUnwindSafe(|| {
            on_status(SidetoneStatus::GaveUp {
                seconds: RETRY_SECONDS,
            });
        }));
    }
}

/// The sidetone heard while keying Morse code: a tone at the
/// `[speech.cw]` sidetone pitch and the CW level, on the sound device
/// chosen as the output, following the key ([`Sidetone::set`]). It plays
/// apart from speech, with the output's small buffer as its only delay.
///
/// A watch thread of its own owns the output: it looks four times a
/// second, opens the output again when it is lost, fails or is chosen
/// again, and reports what happened ([`SidetoneStatus`]). Every wait has
/// a limit. Setting the key and the tone never waits for the device.
/// Tests never open a device: they drive the watch with a stand-in.
pub struct Sidetone {
    key: Arc<AtomicBool>,
    /// The pitch in hertz and the level in percent, packed by [`pack`],
    /// read by the generator at each sample.
    tone: Arc<AtomicU32>,
    /// Dropped with the sidetone: the watch ends and closes its output.
    _stop: Sender<()>,
}

/// `hz` and `volume` in one word, for the generator to read at once. The
/// top byte is the edge ([`Sidetone::set_edge`]); 0 there is the
/// renderer's own edge.
fn pack(hz: u16, volume: u8) -> u32 {
    ((u32::from(hz) << 8) | u32::from(volume.min(100))) & TONE_BITS
}

/// The bits [`pack`] fills; the edge is above them.
const TONE_BITS: u32 = 0x00ff_ffff;
/// Where the edge, in tenths of a millisecond, sits in the packed word.
const EDGE_SHIFT: u32 = 24;

/// The pitch in hertz and the level from 0 to 1 that [`pack`] packed.
fn unpack(tone: u32) -> (f64, f64) {
    (
        f64::from((tone & TONE_BITS) >> 8),
        f64::from(tone & 0xff) / 100.0,
    )
}

/// The edge in milliseconds the packed word holds: the renderer's own
/// when none was set.
fn unpack_edge(tone: u32) -> f64 {
    match tone >> EDGE_SHIFT {
        0 => RenderOptions::default().edge_ms,
        tenths => f64::from(tenths) / 10.0,
    }
}

impl std::fmt::Debug for Sidetone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sidetone").finish_non_exhaustive()
    }
}

impl Sidetone {
    /// Starts the watch for a sidetone of `hz` hertz at `volume` percent
    /// of full scale, asking a small buffer when `low_delay` is on. Opens
    /// nothing itself and returns at once; the watch opens the output.
    /// `on_status` is called on the watch thread. Fails only when the
    /// watch thread cannot be started.
    pub fn start(
        hz: u16,
        volume: u8,
        low_delay: bool,
        on_status: impl FnMut(SidetoneStatus) + Send + 'static,
    ) -> Result<Self, SpeechError> {
        Self::start_with(
            hz,
            volume,
            low_delay,
            Box::new(DeviceOutputs),
            spawn_watch,
            on_status,
        )
    }

    /// [`start`](Self::start) with the outputs and the spawn passed in.
    fn start_with(
        hz: u16,
        volume: u8,
        low_delay: bool,
        outputs: Box<dyn ToneOutputs>,
        spawn: SpawnWatch,
        mut on_status: impl FnMut(SidetoneStatus) + Send + 'static,
    ) -> Result<Self, SpeechError> {
        let key = Arc::new(AtomicBool::new(false));
        let tone = Arc::new(AtomicU32::new(pack(hz, volume)));
        let watch = SidetoneWatch::new(outputs, Arc::clone(&key), Arc::clone(&tone), low_delay);
        let (stop, stopped) = channel::<()>();
        let body = Box::new(move || run_watch(watch, &stopped, Instant::now, &mut on_status));
        spawn(body)
            .map_err(|e| SpeechError::Io(format!("cannot start the sidetone watch: {e}")))?;
        Ok(Sidetone {
            key,
            tone,
            _stop: stop,
        })
    }

    /// The key went down (true) or up: the tone rises or falls.
    pub fn set(&self, down: bool) {
        self.key.store(down, Ordering::Relaxed);
    }

    /// The pitch or level changed: heard from the next sample, without a
    /// click, even with the key down.
    pub fn set_tone(&self, hz: u16, volume: u8) {
        let tone = pack(hz, volume);
        let _ = self
            .tone
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |was| {
                Some((was & !TONE_BITS) | tone)
            });
    }

    /// The edge of each tone, in milliseconds, as it is to be heard: the
    /// caller gives the edge in effect for the keying speed
    /// (`textweaver_cw::Sidetone::edge_in_effect_ms`). Heard from the next
    /// tone that starts in silence, so it never clicks. Kept to tenths of
    /// a millisecond, from 0.1 to 25.5.
    pub fn set_edge(&self, edge_ms: f64) {
        let _ = self
            .tone
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |was| {
                Some(with_edge(was, edge_ms))
            });
    }
}

/// The packed word `was` with the edge `edge_ms` in its top byte, in
/// tenths of a millisecond (0.1 to 25.5; a value that is not a number is
/// the renderer's own edge).
fn with_edge(was: u32, edge_ms: f64) -> u32 {
    let tenths = if edge_ms.is_finite() {
        // Within 1 to 255 after the clamp, so the cast is exact.
        (edge_ms * 10.0).round().clamp(1.0, 255.0) as u32
    } else {
        0
    };
    (was & TONE_BITS) | (tenths << EDGE_SHIFT)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use textweaver_core::{CharPos, Rate};

    use super::*;

    #[derive(Default)]
    struct Rec(Vec<(UtteranceId, RawEvent)>);

    impl EventSink for Rec {
        fn emit(&mut self, id: UtteranceId, event: RawEvent) {
            self.0.push((id, event));
        }
        fn is_current(&self, _id: UtteranceId) -> bool {
            true
        }
    }

    fn id(chunk: u32) -> UtteranceId {
        UtteranceId {
            generation: 1,
            chunk,
        }
    }

    /// Polls until `id` finishes (the silent output plays fast).
    fn run(b: &mut CwBackend, rec: &mut Rec, last: UtteranceId) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !rec.0.contains(&(last, RawEvent::Finished)) {
            assert!(Instant::now() < deadline, "no Finished: {:?}", rec.0);
            b.poll(rec);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn the_sidetone_pitch_and_level_pack_into_one_word() {
        assert_eq!(unpack(pack(600, 50)), (600.0, 0.5));
        assert_eq!(unpack(pack(1500, 100)), (1500.0, 1.0));
        assert_eq!(unpack(pack(200, 0)), (200.0, 0.0));
        // A level above 100 percent is full scale.
        assert_eq!(unpack(pack(800, 255)), (800.0, 1.0));
    }

    #[test]
    fn the_entry_is_opt_in_and_never_a_fallback() {
        let d = backend_description();
        assert!(d.opt_in);
        assert!(d.caps.contains(Caps::RAW_TEXT | Caps::PLAYBACK_EVENTS));
        let order = textweaver_speech::backends::start_order_from(&[d], None);
        assert!(order.iter().all(|b| b.id != BACKEND_ID), "{order:?}");
    }

    #[test]
    fn words_sound_in_order_with_exact_times_and_the_status_line_follows() {
        let mut b = CwBackend::new(AudioOutput::Null { speed: 50.0 });
        let mut rec = Rec::default();
        b.set_params(&VoiceParams {
            rate: Rate::default(),
            ..VoiceParams::default()
        })
        .unwrap();
        sending().clear();
        let u = Utterance {
            id: id(0),
            ..Utterance::literal("CQ de <BT> #", CharPos(0))
        };
        b.speak(&u, &mut rec).unwrap();
        run(&mut b, &mut rec, id(0));
        let words: Vec<(Range<u32>, Option<u32>)> = rec
            .0
            .iter()
            .filter_map(|(_, e)| match e {
                RawEvent::Word {
                    byte_range,
                    audio_ms,
                } => Some((byte_range.clone(), *audio_ms)),
                _ => None,
            })
            .collect();
        let s = schedule("CQ de <BT> #", &options().schedule_options());
        let want: Vec<(Range<u32>, Option<u32>)> = s
            .words
            .iter()
            .map(|w| {
                let at = to_samples(w.start_ms, SAMPLE_RATE);
                (
                    w.byte_range.clone(),
                    Some(u32::try_from(at * 1000 / u64::from(SAMPLE_RATE)).unwrap()),
                )
            })
            .collect();
        assert_eq!(words, want);
        assert_eq!(rec.0.first(), Some(&(id(0), RawEvent::Started)));
        let snap = sending().snapshot();
        assert_eq!(snap.tail, "CQ DE <BT>");
        assert_eq!(snap.skipped, 1);
        assert!(snap.current.is_none());
    }

    #[test]
    fn export_writes_cw_with_word_times() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cw.wav");
        let mut b = CwBackend::new(AudioOutput::Null { speed: 50.0 });
        let u = Utterance::literal("Hi there", CharPos(0));
        let out = b.synthesize_utterance(&u, &path).unwrap();
        assert_eq!(out.words.len(), 2);
        assert_eq!(out.words[0].byte_range, 0..2);
        assert_eq!(out.words[0].audio_ms, 0);
        assert!(out.words[1].audio_ms > 0);
        let bytes = std::fs::read(&path).unwrap();
        let (rate, pcm) = wav::read_wav(&bytes).unwrap();
        assert_eq!(rate, SAMPLE_RATE);
        assert!(pcm.iter().any(|s| *s != 0));
    }

    #[test]
    fn stop_cancels_and_goes_quiet() {
        let mut b = CwBackend::new(AudioOutput::Null { speed: 0.0 });
        let mut rec = Rec::default();
        b.speak(&Utterance::literal("PARIS", CharPos(0)), &mut rec)
            .unwrap();
        b.stop();
        b.poll(&mut rec);
        assert!(rec.0.iter().any(|(_, e)| *e == RawEvent::Cancelled));
        assert!(b.queued.is_empty());
    }

    // The sidetone's watch, driven with a stand-in for the sound device
    // and a manual clock: no device is opened, no sound is made, no
    // thread is started, and no real time is waited on.

    use std::collections::VecDeque as Queue;

    use textweaver_enginehost::Clock;

    use SidetoneStatus::{Back, GaveUp, Restarted, Silent};

    const SILENT: SidetoneStatus = Silent {
        seconds: RETRY_SECONDS,
    };
    const GAVE_UP: SidetoneStatus = GaveUp {
        seconds: RETRY_SECONDS,
    };

    /// What the stand-in knows; shared between the test and the watch.
    #[derive(Default)]
    struct Fake {
        /// What the next opens return, in turn; then `default`.
        script: Queue<Result<OutputState, String>>,
        default: Option<Result<OutputState, String>>,
        /// The buffer each open asked for.
        asked: Vec<u32>,
        /// Opens and drops in order: "open N", "drop N".
        events: Vec<String>,
        /// Each output's state and underruns, by its number.
        outputs: Vec<(OutputState, u32)>,
        alive: usize,
        most_alive: usize,
        choice: u64,
        speech_ms: u32,
        /// The next open raises the choice count while it opens.
        choose_during_open: bool,
        /// Every open panics, as a fault in the watch would.
        panic_on_open: bool,
    }

    type Shared = Arc<Mutex<Fake>>;

    fn lock(f: &Shared) -> std::sync::MutexGuard<'_, Fake> {
        f.lock().unwrap_or_else(|e| e.into_inner())
    }

    struct FakeOutputs(Shared);

    struct FakeOutput {
        n: usize,
        fake: Shared,
    }

    impl ToneOutput for FakeOutput {
        fn state(&self) -> OutputState {
            lock(&self.fake).outputs[self.n].0.clone()
        }
        fn underruns(&self) -> u32 {
            lock(&self.fake).outputs[self.n].1
        }
    }

    impl Drop for FakeOutput {
        fn drop(&mut self) {
            let mut f = lock(&self.fake);
            f.alive -= 1;
            f.events.push(format!("drop {}", self.n));
        }
    }

    impl ToneOutputs for FakeOutputs {
        fn open(
            &mut self,
            buffer_ms: u32,
            _key: Arc<AtomicBool>,
            _tone: Arc<AtomicU32>,
        ) -> Result<Box<dyn ToneOutput>, String> {
            let mut f = lock(&self.0);
            if f.panic_on_open {
                drop(f);
                panic!("a planted fault in the stand-in");
            }
            f.asked.push(buffer_ms);
            if std::mem::take(&mut f.choose_during_open) {
                f.choice += 1;
            }
            let next = match f.script.pop_front() {
                Some(r) => r,
                None => f.default.clone().unwrap_or(Ok(OutputState::Open)),
            };
            let state = next?;
            let n = f.outputs.len();
            f.outputs.push((state, 0));
            f.events.push(format!("open {n}"));
            f.alive += 1;
            f.most_alive = f.most_alive.max(f.alive);
            Ok(Box::new(FakeOutput {
                n,
                fake: Arc::clone(&self.0),
            }))
        }
        fn choice(&self) -> u64 {
            lock(&self.0).choice
        }
        fn speech_buffer_ms(&self) -> u32 {
            lock(&self.0).speech_ms
        }
    }

    /// A watch on the stand-in, stepped every 250 ms of a manual clock.
    struct Rig {
        clock: Clock,
        start: Instant,
        fake: Shared,
        key: Arc<AtomicBool>,
        watch: SidetoneWatch,
        /// Each status reported, with the time since the start.
        said: Vec<(Duration, SidetoneStatus)>,
    }

    impl Rig {
        fn new(low_delay: bool, default: Result<OutputState, String>) -> Self {
            let fake: Shared = Arc::new(Mutex::new(Fake {
                default: Some(default),
                speech_ms: 30,
                ..Fake::default()
            }));
            let key = Arc::new(AtomicBool::new(false));
            let tone = Arc::new(AtomicU32::new(pack(600, 50)));
            let watch = SidetoneWatch::new(
                Box::new(FakeOutputs(Arc::clone(&fake))),
                Arc::clone(&key),
                tone,
                low_delay,
            );
            let clock = Clock::manual();
            let mut rig = Rig {
                start: clock.now(),
                clock,
                fake,
                key,
                watch,
                said: Vec::new(),
            };
            rig.step();
            rig
        }

        fn now(&self) -> Duration {
            self.clock.since(self.start)
        }

        fn step(&mut self) {
            let at = self.now();
            for s in self.watch.step(self.clock.now()) {
                self.said.push((at, s));
            }
        }

        /// Steps every 250 ms up to and including `ms`.
        fn until(&mut self, ms: u64) {
            while self.now() < Duration::from_millis(ms) {
                self.clock.advance(WATCH_TICK);
                self.step();
            }
        }

        fn fake(&self) -> std::sync::MutexGuard<'_, Fake> {
            lock(&self.fake)
        }

        fn opens(&self) -> usize {
            self.fake().asked.len()
        }

        /// The latest output's state.
        fn set_last(&self, state: OutputState) {
            let mut f = self.fake();
            if let Some(o) = f.outputs.last_mut() {
                o.0 = state;
            }
        }

        fn set_underruns(&self, n: u32) {
            let mut f = self.fake();
            if let Some(o) = f.outputs.last_mut() {
                o.1 = n;
            }
        }

        fn statuses(&self) -> Vec<SidetoneStatus> {
            self.said.iter().map(|(_, s)| *s).collect()
        }

        fn said_at(&self) -> Vec<(u128, SidetoneStatus)> {
            self.said.iter().map(|(t, s)| (t.as_millis(), *s)).collect()
        }
    }

    fn lost() -> OutputState {
        OutputState::Lost("the device went away".into())
    }

    fn fails() -> Result<OutputState, String> {
        Err("no audio output".into())
    }

    #[test]
    fn the_first_open_is_quiet_when_it_succeeds() {
        let mut r = Rig::new(true, Ok(OutputState::Open));
        r.until(60_000);
        assert!(r.said.is_empty(), "{:?}", r.said);
        assert_eq!(r.opens(), 1);
    }

    #[test]
    fn a_lost_output_opens_again_on_the_same_step() {
        let mut r = Rig::new(true, Ok(OutputState::Open));
        r.until(11_750);
        r.set_last(lost());
        r.until(12_000);
        assert_eq!(r.opens(), 2, "opened again on the step that saw the loss");
        assert!(r.said.is_empty());
        r.until(12_250);
        assert_eq!(r.said_at(), [(12_250, Restarted)]);
        r.until(30_000);
        assert_eq!(r.statuses(), [Restarted]);
    }

    #[test]
    fn a_new_choice_opens_again() {
        let mut r = Rig::new(true, Ok(OutputState::Open));
        r.until(3_000);
        r.fake().choice += 1;
        r.until(3_250);
        assert_eq!(r.fake().events, ["open 0", "drop 0", "open 1"]);
        assert_eq!(r.fake().most_alive, 1, "never two outputs at once");
        r.until(3_500);
        assert_eq!(r.said_at(), [(3_500, Restarted)]);
    }

    #[test]
    fn a_choice_made_during_an_open_is_seen() {
        let fake_choice = {
            let mut r = Rig::new(true, Ok(OutputState::Open));
            // The first open is under way; a choice lands while it opens.
            assert_eq!(r.opens(), 1);
            r.fake().choose_during_open = true;
            r.set_last(lost());
            r.until(2_000);
            // That second open is dropped once the choice is seen, and
            // a third is made.
            r.until(10_000);
            let f = r.fake();
            (f.events.clone(), f.choice)
        };
        assert_eq!(fake_choice.1, 1);
        assert_eq!(
            fake_choice.0,
            ["open 0", "drop 0", "open 1", "drop 1", "open 2"]
        );
    }

    #[test]
    fn opens_are_two_seconds_apart() {
        let mut r = Rig::new(true, Ok(OutputState::Open));
        r.until(500);
        r.set_last(lost());
        r.until(1_750);
        assert_eq!(r.opens(), 1, "not again before 2 seconds");
        r.until(2_000);
        assert_eq!(r.opens(), 2);
        // Lost again one step after it opened.
        r.until(2_500);
        r.set_last(lost());
        r.until(3_750);
        assert_eq!(r.opens(), 2);
        r.until(4_000);
        assert_eq!(r.opens(), 3);
    }

    #[test]
    fn silence_is_said_at_two_seconds_and_the_end_at_thirty() {
        let mut r = Rig::new(true, fails());
        r.until(1_750);
        assert!(r.said.is_empty());
        r.until(2_000);
        assert_eq!(r.said_at(), [(2_000, SILENT)]);
        r.until(29_750);
        assert_eq!(r.opens(), 15, "at 0, 2, 4 and so on to 28 seconds");
        r.until(30_000);
        assert_eq!(r.said_at(), [(2_000, SILENT), (30_000, GAVE_UP)]);
        assert_eq!(r.opens(), 15, "no open on the step that gives up");
        r.until(120_000);
        assert_eq!(r.opens(), 15, "none after it");
        assert_eq!(r.statuses(), [SILENT, GAVE_UP]);
        assert!(r.fake().most_alive <= 1);
    }

    #[test]
    fn an_open_with_no_answer_is_dropped_at_ten_seconds() {
        let mut r = Rig::new(true, Ok(OutputState::Opening));
        r.until(9_750);
        assert_eq!(r.opens(), 1);
        r.until(10_000);
        assert_eq!(r.fake().events, ["open 0", "drop 0", "open 1"]);
        r.until(30_000);
        assert_eq!(r.opens(), 3);
        assert_eq!(r.said_at(), [(2_000, SILENT), (30_000, GAVE_UP)]);
        assert_eq!(r.fake().alive, 0);
        assert_eq!(r.fake().most_alive, 1);
    }

    #[test]
    fn back_is_said_after_silence() {
        // The opens at 0 seconds (already made), 2 and 4 fail; 6 opens.
        let mut r = Rig::new(true, fails());
        {
            let mut f = r.fake();
            f.script.push_back(fails());
            f.script.push_back(fails());
            f.default = Some(Ok(OutputState::Open));
        }
        r.until(10_000);
        assert_eq!(r.said_at(), [(2_000, SILENT), (6_250, Back)]);
    }

    #[test]
    fn a_new_choice_after_giving_up_tries_again() {
        let mut r = Rig::new(true, fails());
        r.until(40_000);
        assert_eq!(r.statuses(), [SILENT, GAVE_UP]);
        r.fake().default = Some(Ok(OutputState::Open));
        r.fake().choice += 1;
        r.until(40_500);
        assert_eq!(r.said_at()[2..], [(40_500, Back)]);

        let mut r = Rig::new(true, fails());
        r.until(40_000);
        r.fake().choice += 1;
        r.until(80_000);
        assert_eq!(r.said_at()[2..], [(42_250, SILENT), (70_250, GAVE_UP)]);
    }

    #[test]
    fn restarts_are_said_once_in_ten_seconds() {
        // Choices of device, which do not count as a device that drops.
        let mut r = Rig::new(true, Ok(OutputState::Open));
        for at in [2_000, 5_000, 8_000, 12_000] {
            r.until(at - 250);
            r.fake().choice += 1;
            r.until(at + 1_000);
        }
        assert_eq!(r.said_at(), [(2_250, Restarted), (12_250, Restarted)]);
        assert_eq!(r.opens(), 5);
    }

    /// Steps to `ms`, losing each output `after` milliseconds after its
    /// open, as a device that keeps dropping does.
    fn flap_until(r: &mut Rig, ms: u64, after: u64, opened: &mut Vec<Duration>) {
        while r.now() < Duration::from_millis(ms) {
            r.clock.advance(WATCH_TICK);
            let n = r.fake().outputs.len();
            if let Some(at) = opened.get(n.wrapping_sub(1))
                && r.now() >= *at + Duration::from_millis(after)
                && r.fake().outputs[n - 1].0 == OutputState::Open
            {
                r.set_last(lost());
            }
            r.step();
            while opened.len() < r.fake().outputs.len() {
                opened.push(r.now());
            }
        }
    }

    #[test]
    fn a_device_lost_soon_after_every_open_is_one_trouble_time() {
        let mut r = Rig::new(true, Ok(OutputState::Open));
        let mut opened = vec![Duration::ZERO];
        flap_until(&mut r, 120_000, 1_000, &mut opened);
        // Said once as trouble and once as given up; never "restarted".
        assert_eq!(r.said_at(), [(2_000, SILENT), (30_000, GAVE_UP)]);
        assert!(r.opens() <= 15, "{}", r.opens());
        assert!(r.fake().most_alive <= 1);
    }

    #[test]
    fn a_device_that_drops_then_stays_is_back_once() {
        // Lost 1 second after its opens at 0 and 2 seconds, then stays.
        let mut r = Rig::new(true, Ok(OutputState::Open));
        let mut opened = vec![Duration::ZERO];
        flap_until(&mut r, 3_750, 1_000, &mut opened);
        r.until(60_000);
        // The open at 4 seconds stays: the trouble ends 10 seconds on.
        assert_eq!(r.said_at(), [(2_000, SILENT), (14_000, Back)]);
        assert_eq!(r.opens(), 3);
    }

    #[test]
    fn a_restart_then_drops_is_not_said_again() {
        // Open for 12 seconds, lost: restarted. Then lost 1 second after
        // each open: the same trouble time, never "restarted" again.
        let mut r = Rig::new(true, Ok(OutputState::Open));
        r.until(11_750);
        r.set_last(lost());
        r.until(12_250);
        assert_eq!(r.said_at(), [(12_250, Restarted)]);
        let mut opened = vec![Duration::ZERO, Duration::from_millis(12_000)];
        flap_until(&mut r, 90_000, 1_000, &mut opened);
        let rest: Vec<SidetoneStatus> = r.statuses()[1..].to_vec();
        assert_eq!(rest, [SILENT, GAVE_UP]);
        assert_eq!(r.said.last().map(|(t, _)| t.as_millis()), Some(42_000));
    }

    #[test]
    fn a_fault_in_the_watch_is_said_as_the_sidetone_off() {
        let fake: Shared = Arc::new(Mutex::new(Fake {
            panic_on_open: true,
            ..Fake::default()
        }));
        let watch = SidetoneWatch::new(
            Box::new(FakeOutputs(Arc::clone(&fake))),
            Arc::default(),
            Arc::default(),
            true,
        );
        // The stop channel stays open: only the fault ends the loop.
        let (_stop, stopped) = channel::<()>();
        let clock = Clock::manual();
        let mut said = Vec::new();
        run_watch(watch, &stopped, || clock.now(), &mut |s| said.push(s));
        assert_eq!(said, [GAVE_UP]);
    }

    #[test]
    fn the_growth_needs_something_to_grow() {
        // Speech's size left to the audio system: the size is 0 either
        // way, so underruns drop nothing.
        let mut r = Rig::new(true, Ok(OutputState::Open));
        r.fake().speech_ms = 0;
        r.until(3_000);
        r.set_underruns(5);
        r.until(20_000);
        assert_eq!(r.opens(), 1);
        assert!(r.said.is_empty());
    }

    #[test]
    fn the_first_failure_at_keying_on_is_not_silent() {
        let mut r = Rig::new(true, fails());
        r.until(2_000);
        assert_eq!(r.said_at(), [(2_000, SILENT)]);
    }

    #[test]
    fn the_size_asked_follows_the_switch() {
        for grown in [false, true] {
            for speech in [30, 60, 0] {
                assert_eq!(sidetone_buffer_ms(false, speech, grown), speech);
            }
        }
        assert_eq!(sidetone_buffer_ms(true, 30, false), 20);
        assert_eq!(sidetone_buffer_ms(true, 60, false), 20);
        assert_eq!(sidetone_buffer_ms(true, 0, false), 0);
        assert_eq!(sidetone_buffer_ms(true, 30, true), 30);
        assert_eq!(sidetone_buffer_ms(true, 60, true), 60);
        assert_eq!(sidetone_buffer_ms(true, 0, true), 0);
    }

    #[test]
    fn each_open_asks_the_size_of_the_moment() {
        let mut r = Rig::new(true, Ok(OutputState::Open));
        for at in [3_000, 6_000] {
            r.until(at - 250);
            r.set_last(lost());
        }
        r.until(8_000);
        assert_eq!(r.fake().asked, [20, 20, 20]);

        let mut r = Rig::new(false, Ok(OutputState::Open));
        r.fake().speech_ms = 60;
        r.until(2_750);
        r.set_last(lost());
        r.until(4_000);
        assert_eq!(r.fake().asked, [30, 60]);
    }

    #[test]
    fn underruns_grow_the_buffer_with_the_key_up() {
        let mut r = Rig::new(true, Ok(OutputState::Open));
        r.until(3_000);
        r.key.store(true, Ordering::Relaxed);
        r.set_underruns(2);
        r.until(4_000);
        assert_eq!(r.opens(), 1, "no open with the key down");
        r.key.store(false, Ordering::Relaxed);
        r.until(4_250);
        assert_eq!(r.fake().asked, [20, 30]);
        assert_eq!(r.fake().events, ["open 0", "drop 0", "open 1"]);
        r.until(14_750);
        r.set_last(lost());
        r.until(17_000);
        assert_eq!(r.fake().asked, [20, 30, 30], "later opens ask 30 too");
        // The growth's own restart is not said; the loss after it is.
        assert_eq!(r.statuses(), [Restarted]);
    }

    #[test]
    fn the_growth_never_asks_less_than_speech() {
        let mut r = Rig::new(true, Ok(OutputState::Open));
        r.fake().speech_ms = 60;
        r.until(3_000);
        r.set_underruns(2);
        r.until(3_250);
        assert_eq!(r.fake().asked, [20, 60]);
    }

    #[test]
    fn the_growth_keeps_the_two_second_gap() {
        let mut r = Rig::new(true, Ok(OutputState::Open));
        r.until(500);
        r.set_underruns(2);
        r.until(1_750);
        assert_eq!(r.opens(), 1);
        r.until(2_000);
        assert_eq!(r.opens(), 2);
        assert_eq!(r.fake().asked, [20, 30]);
        assert!(r.said.is_empty());
    }

    #[test]
    fn a_growth_that_fails_is_said() {
        let mut r = Rig::new(true, Ok(OutputState::Open));
        r.until(2_750);
        r.set_underruns(2);
        r.fake().default = Some(fails());
        r.until(3_000);
        assert_eq!(r.fake().asked, [20, 30]);
        r.until(5_000);
        assert_eq!(r.said_at(), [(5_000, SILENT)]);
    }

    #[test]
    fn the_switch_off_never_grows() {
        let mut r = Rig::new(false, Ok(OutputState::Open));
        r.until(1_000);
        r.set_underruns(10);
        r.until(20_000);
        assert_eq!(r.opens(), 1);
        assert_eq!(r.fake().events, ["open 0"]);
    }

    /// The largest sample, by size, of the next `n`.
    fn peak(next: &mut impl FnMut() -> f32, n: usize) -> f32 {
        (0..n).map(|_| next().abs()).fold(0.0, f32::max)
    }

    #[test]
    fn the_generator_follows_the_two_values() {
        let key = Arc::new(AtomicBool::new(false));
        let tone = Arc::new(AtomicU32::new(pack(600, 100)));
        let mut next = generator(Arc::clone(&key), Arc::clone(&tone));
        assert!((0..2_000).all(|_| next() == 0.0), "key up: exact zeros");
        key.store(true, Ordering::Relaxed);
        // Past the rise, a full cycle and more at 600 hertz.
        let _ = peak(&mut next, 1_000);
        let full = peak(&mut next, 1_000);
        assert!(full > 0.9, "{full}");
        tone.store(pack(600, 20), Ordering::Relaxed);
        let quiet = peak(&mut next, 1_000);
        assert!((0.15..0.25).contains(&quiet), "{quiet}");
        key.store(false, Ordering::Relaxed);
        let _ = peak(&mut next, 1_000);
        assert!((0..1_000).all(|_| next() == 0.0), "key up again: zeros");
    }

    /// The keying edge (beta 7, wave 4, D7): packed beside the pitch and
    /// level without changing them, taken from the next tone, and none
    /// set is the renderer's own.
    #[test]
    fn the_generator_takes_the_edge_at_the_next_tone() {
        let plain = pack(600, 100);
        assert_eq!(unpack_edge(plain), RenderOptions::default().edge_ms);
        let edged = with_edge(plain, 15.0);
        assert_eq!(unpack(edged), unpack(plain));
        assert!((unpack_edge(edged) - 15.0).abs() < 1e-9);
        assert!((unpack_edge(with_edge(edged, 2.0)) - 2.0).abs() < 1e-9);
        assert_eq!(with_edge(edged, f64::NAN) >> EDGE_SHIFT, 0);
        // A rise of 15 ms at the generator's rate, counted in samples.
        let rise = |edge: f64| {
            let key = Arc::new(AtomicBool::new(false));
            let tone = Arc::new(AtomicU32::new(plain));
            let mut next = generator(Arc::clone(&key), Arc::clone(&tone));
            let _ = next();
            tone.store(with_edge(plain, edge), Ordering::Relaxed);
            let _ = next();
            key.store(true, Ordering::Relaxed);
            let peak = (0..2_000).map(|_| next().abs()).fold(0.0_f32, f32::max);
            let mut first_full = None;
            key.store(false, Ordering::Relaxed);
            (0..2_000).for_each(|_| {
                let _ = next();
            });
            key.store(true, Ordering::Relaxed);
            for i in 0..4_000 {
                if next().abs() > peak * 0.95 {
                    first_full = Some(i);
                    break;
                }
            }
            first_full.unwrap_or(usize::MAX)
        };
        assert!(rise(2.0) < rise(15.0), "a longer edge rises later");
        // The pitch changes without touching the edge.
        let mut t = with_edge(plain, 8.0);
        t = (t & !TONE_BITS) | pack(700, 50);
        assert!((unpack_edge(t) - 8.0).abs() < 1e-9);
        assert_eq!(unpack(t), (700.0, 0.5));
    }

    #[test]
    fn each_status_has_its_message() {
        assert_eq!(u64::from(RETRY_SECONDS), RETRY_LIMIT.as_secs());
        let all = [Restarted, SILENT, Back, GAVE_UP];
        let ids: Vec<&str> = all.iter().map(SidetoneStatus::message_id).collect();
        assert_eq!(
            ids,
            [
                "cw-sidetone-restarted",
                "cw-sidetone-silent",
                "cw-sidetone-back",
                "cw-sidetone-gave-up"
            ]
        );
        let seconds: Vec<Option<u32>> = all.iter().map(SidetoneStatus::seconds).collect();
        assert_eq!(seconds, [None, Some(30), None, Some(30)]);
        let warnings: Vec<bool> = all.iter().map(SidetoneStatus::is_warning).collect();
        assert_eq!(warnings, [true, true, false, true]);
    }

    fn no_thread(_body: Box<dyn FnOnce() + Send>) -> std::io::Result<JoinHandle<()>> {
        Err(std::io::Error::other("no threads left"))
    }

    #[test]
    fn a_watch_that_cannot_start_is_an_error() {
        let fake: Shared = Arc::new(Mutex::new(Fake::default()));
        let called = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&called);
        let started = Sidetone::start_with(
            600,
            50,
            true,
            Box::new(FakeOutputs(Arc::clone(&fake))),
            no_thread,
            move |_| flag.store(true, Ordering::Relaxed),
        );
        assert!(matches!(started, Err(SpeechError::Io(_))), "{started:?}");
        assert!(lock(&fake).asked.is_empty(), "no open made");
        assert!(!called.load(Ordering::Relaxed), "the callback never called");
    }

    #[test]
    fn the_sidetone_names_no_audio_library() {
        let source = include_str!("cw.rs").to_lowercase();
        for needle in [concat!("ro", "dio"), concat!("cp", "al")] {
            assert!(!source.contains(needle), "cw.rs names {needle}");
        }
    }
}
