//! The keyer: key contacts in, tone on and off out.
//!
//! A paddle has two contacts, dit and dah. A contact the keyer times
//! sends its element again and again while it is held; each element is
//! followed by one element space of silence, so the elements of a
//! character keep their spacing whatever the hand does. Spacing between
//! characters and words is the operator's. A contact the keyer does not
//! time keys the tone by hand: the tone follows it.
//!
//! Six types ([`KeyerMode`]):
//!
//! - **Iambic A**: both contacts timed; a squeeze sends dits and dahs in
//!   turn, starting with the contact closed first, and stops with the
//!   element sounding when the squeeze is let go.
//! - **Iambic B**: as A, and one opposite element follows an element
//!   during which both contacts were closed (squeeze, let go during the
//!   dah of A: di-dah-dit, an R in B, an A in A).
//! - **Ultimatic**: both timed; of two contacts held, the one pressed last
//!   repeats.
//! - **Single lever**: both timed; the contact closed first owns the lever
//!   and the other is ignored until it is let go.
//! - **Bug**: the dit contact is timed; the dah contact keys the tone by
//!   hand.
//! - **Straight**: nothing timed; any contact keys the tone.
//!
//! The [`Input::Straight`] contact keys by hand in every type.
//!
//! **Dot and dash memory** ([`KeyerOptions::dit_memory`],
//! [`KeyerOptions::dah_memory`]): a timed contact pressed while an
//! element sounds, in the silence after it, or in the silence after a
//! hand-keyed tone, is remembered and its element sent later, in the
//! order pressed, even if it was let go before then. Each contact has its
//! own switch; a contact still held is seen with its memory off. A bug
//! times only its dit contact, so only dit memory acts on a bug.
//!
//! **Weighting** ([`KeyerOptions::weight`]): the share of a dit and the
//! silence after it that is tone, in percent. 50 is standard. The speed
//! does not change, and the decoder is given unweighted times
//! ([`ToneEdge::decode_ms`]).
//!
//! **Dah length** ([`KeyerOptions::dah_units`]): how long a timed dah
//! sounds, in units, 2.5 to 4.0; 3 is standard. The silence after it
//! stays one unit, and weighting still adds on top. The decoder is given
//! every timed dah as three units, as it is given unweighted times, so
//! what is decoded does not change. A dah keyed by hand is as long as the
//! hand makes it.
//!
//! **Repeat pause** ([`KeyerOptions::repeat_pause_ms`]): an extra wait,
//! once per hold, before a held paddle sends its element a second time
//! in a row, so a new operator has time to let go after one element. The
//! keyer is then *pausing*. Letting go of that contact ends the pause and
//! sends nothing; pressing the other paddle ends it and starts that
//! element at once; the pause running out with the contact still held
//! sends the repeat, and the run goes on at the normal pace. A hold ends
//! when both paddles are up. It applies in the iambic types, ultimatic
//! and single lever; never to the other element of a squeeze, to an
//! element remembered from a tap, or on a bug or a straight key. The
//! sidetone follows real time, so the pause is heard as a longer silence.
//!
//! **Taps** ([`Keyer::tap`]): for a key that sends its press and release
//! together, such as a Bluetooth page turner, where only the order of the
//! presses is known. Each tap adds one element, a dit or a dah, to a
//! queue, and the keyer sends the queue in the order tapped at its speed,
//! each element followed by one element space, with the dah length and the
//! weighting of the options. A tap never passes through the contacts: the
//! keyer type, the dot and dash memories and the repeat pause do not act
//! on it, and it is timed in every type, a straight key's included. At
//! most [`MAX_TAPS`] tapped elements are waiting or sounding at once (the
//! HH prosign, eight dits, fits exactly); a tap beyond that is dropped,
//! never sent late, and counted ([`Keyer::taps_dropped`],
//! [`Keyer::take_taps_dropped`]). [`Keyer::flush_taps`] empties the queue
//! and cuts a tapped element that is sounding; [`Keyer::reset`] does too,
//! and so does [`Keyer::set_options`] when the options change.
//!
//! **Taps and held contacts in one keyer** (one key may tap while another
//! holds): a tap waits behind the element or the hand-keyed tone under
//! way, whatever made it. At each decision point the queue is served
//! first, one element at a time, in order; held contacts and the memories
//! are served only when the queue is empty, by the rules of the type, as
//! if the tapped elements had been keyed on them. A tap that arrives while
//! the keyer is idle, or pausing before a repeat, starts at once and ends
//! the pause, as pressing the other paddle does.
//!
//! **Decoder time** ([`Keyer::decoder_clock_ms`]): the time a decoder is
//! given is the caller's time less what the keyer added that a decoder
//! must not hear: every repeat pause so far, and each timed dah's length
//! past three units (or plus what it falls short), for every edge and for
//! the decoder's clock, hand-keyed edges included. It stands still during
//! a pause, so a pause never ends a letter, and it never goes back. With
//! the defaults it is the caller's time.
//!
//! Time is a virtual clock in milliseconds, given with every call, so the
//! keyer is tested without waiting and driven by a real clock in the app:
//! [`Keyer::next_deadline`] says when it next needs [`Keyer::advance`].
//! The keyer keeps the latest time it was given; a time earlier than that,
//! or not a number, is taken as that time. A contact is never dropped for
//! its time, and no edge goes back. Options are checked when they are
//! given ([`KeyerOptions::checked`]), so no value can hang the keyer, and
//! one call starts at most [`MAX_CATCH_UP`] elements.

use std::collections::VecDeque;

/// The fastest keying speed, in words per minute: a unit of 20 ms, the
/// shortest the decoder believes.
pub const MAX_KEYING_WPM: u16 = 60;

/// The most elements one call may start before the keyer lets go.
pub const MAX_CATCH_UP: usize = 256;

/// The unit a unit that cannot be run on becomes, in milliseconds.
const FALLBACK_UNIT_MS: f64 = 60.0;

/// The shortest unit the keyer runs on, in milliseconds (60 words per
/// minute).
const MIN_UNIT_MS: f64 = 20.0;

/// The longest unit the keyer runs on, in milliseconds (5 words per
/// minute).
const MAX_UNIT_MS: f64 = 240.0;

/// The lightest and heaviest weighting, in percent.
const WEIGHT_RANGE: (u8, u8) = (25, 75);

/// The shortest and longest timed dah, in units.
pub const DAH_UNITS_RANGE: (f64, f64) = (2.5, 4.0);

/// A standard dah, in units: the dah length by default, and what a
/// decoder is given for every timed dah.
pub const STANDARD_DAH_UNITS: f64 = 3.0;

/// The longest repeat pause, in milliseconds.
pub const MAX_REPEAT_PAUSE_MS: f64 = 300.0;

/// The most tapped elements waiting or sounding at once
/// ([`Keyer::tap`]): enough for the HH prosign, eight dits.
pub const MAX_TAPS: usize = 8;

/// A contact of a key or paddle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Input {
    /// The dit contact (the left paddle, unless swapped).
    Dit,
    /// The dah contact.
    Dah,
    /// A straight key: the tone follows it.
    Straight,
}

impl Input {
    fn index(self) -> usize {
        match self {
            Input::Dit => 0,
            Input::Dah => 1,
            Input::Straight => 2,
        }
    }
}

/// An element the keyer sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Element {
    /// One unit of tone.
    Dit,
    /// Three units of tone to a decoder; a timed dah sounds
    /// [`KeyerOptions::dah_units`] units (2.5 to 4).
    Dah,
}

impl Element {
    fn other(self) -> Element {
        match self {
            Element::Dit => Element::Dah,
            Element::Dah => Element::Dit,
        }
    }

    fn index(self) -> usize {
        match self {
            Element::Dit => 0,
            Element::Dah => 1,
        }
    }

    /// The element's tone, in units, unweighted, with a standard dah:
    /// what a decoder is given.
    fn units(self) -> f64 {
        match self {
            Element::Dit => 1.0,
            Element::Dah => 3.0,
        }
    }

    fn of(input: Input) -> Option<Element> {
        match input {
            Input::Dit => Some(Element::Dit),
            Input::Dah => Some(Element::Dah),
            Input::Straight => None,
        }
    }
}

/// How the contacts become elements (see the module docs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeyerMode {
    /// Iambic mode A.
    IambicA,
    /// Iambic mode B (the default).
    #[default]
    IambicB,
    /// No keyer: every contact keys the tone directly.
    Straight,
    /// The contact pressed last is sent.
    Ultimatic,
    /// The contact closed first is sent; the other waits.
    SingleLever,
    /// Timed dits; the dah contact keys the tone by hand.
    Bug,
}

impl KeyerMode {
    /// True when this type times the contact's elements; false when the
    /// contact keys the tone by hand.
    fn times(self, input: Input) -> bool {
        match input {
            Input::Straight => false,
            Input::Dit => self != KeyerMode::Straight,
            Input::Dah => !matches!(self, KeyerMode::Straight | KeyerMode::Bug),
        }
    }
}

/// The keyer's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyerOptions {
    /// The type.
    pub mode: KeyerMode,
    /// One unit (a dit, and the silence after each element, at a weight
    /// of 50), in milliseconds: `1200 / wpm`.
    pub unit_ms: f64,
    /// Dit memory: a dit tapped while a dah sounds, or in a silence, is
    /// remembered. On by default.
    pub dit_memory: bool,
    /// Dah memory: a dah tapped while a dit sounds, or in a silence, is
    /// remembered. On by default. A bug's dahs are keyed by hand, so it
    /// does nothing on a bug.
    pub dah_memory: bool,
    /// Weighting, in percent: the share of a dit and its silence that
    /// is tone. 50 is standard. 25 to 75.
    pub weight: u8,
    /// How long a timed dah sounds, in units: 2.5 to 4.0, 3 (standard)
    /// by default. A dah keyed by hand, a bug's or a straight key's, is
    /// as long as the hand makes it.
    pub dah_units: f64,
    /// The repeat pause, in milliseconds: 0 (the default, standard
    /// keying) to 300 (see the module docs).
    pub repeat_pause_ms: f64,
}

impl Default for KeyerOptions {
    fn default() -> Self {
        KeyerOptions {
            mode: KeyerMode::IambicB,
            unit_ms: 1200.0 / f64::from(crate::timing::DEFAULT_CHAR_WPM),
            dit_memory: true,
            dah_memory: true,
            weight: 50,
            dah_units: STANDARD_DAH_UNITS,
            repeat_pause_ms: 0.0,
        }
    }
}

impl KeyerOptions {
    /// Options for `wpm` words per minute (kept within
    /// [`crate::MIN_WPM`] to [`MAX_KEYING_WPM`]), with both memories on
    /// and the other fields at their defaults.
    pub fn at_wpm(mode: KeyerMode, wpm: u16) -> Self {
        let wpm = wpm.clamp(crate::MIN_WPM, MAX_KEYING_WPM);
        KeyerOptions {
            mode,
            unit_ms: 1200.0 / f64::from(wpm),
            ..KeyerOptions::default()
        }
    }

    /// True when the memory of `e`'s contact is on.
    fn remembers(&self, e: Element) -> bool {
        match e {
            Element::Dit => self.dit_memory,
            Element::Dah => self.dah_memory,
        }
    }

    /// These options with every field made safe to run on: a unit that is
    /// not a positive number becomes 60 ms, any other is kept within 20 to
    /// 240 ms; the weight is kept within 25 to 75; the dah length within
    /// 2.5 to 4.0 units (3 if not a number); the repeat pause within 0 to
    /// 300 ms (0 if not a number).
    #[must_use]
    pub fn checked(self) -> Self {
        let unit_ms = if self.unit_ms.is_finite() && self.unit_ms > 0.0 {
            self.unit_ms.clamp(MIN_UNIT_MS, MAX_UNIT_MS)
        } else {
            FALLBACK_UNIT_MS
        };
        let dah_units = if self.dah_units.is_finite() {
            self.dah_units.clamp(DAH_UNITS_RANGE.0, DAH_UNITS_RANGE.1)
        } else {
            STANDARD_DAH_UNITS
        };
        let repeat_pause_ms = if self.repeat_pause_ms.is_finite() {
            self.repeat_pause_ms.clamp(0.0, MAX_REPEAT_PAUSE_MS)
        } else {
            0.0
        };
        KeyerOptions {
            unit_ms,
            weight: self.weight.clamp(WEIGHT_RANGE.0, WEIGHT_RANGE.1),
            dah_units,
            repeat_pause_ms,
            ..self
        }
    }

    /// True when this type pauses before a held paddle repeats: a pause
    /// is set, in the iambic types, ultimatic or single lever.
    fn pauses(&self) -> bool {
        self.repeat_pause_ms > 0.0
            && matches!(
                self.mode,
                KeyerMode::IambicA
                    | KeyerMode::IambicB
                    | KeyerMode::Ultimatic
                    | KeyerMode::SingleLever
            )
    }

    /// How long `e` sounds, in units, unweighted.
    fn sounded_units(&self, e: Element) -> f64 {
        match e {
            Element::Dit => 1.0,
            Element::Dah => self.dah_units,
        }
    }

    /// How much weighting adds to a tone and takes from its silence, in
    /// milliseconds.
    fn weight_ms(&self) -> f64 {
        self.unit_ms * (f64::from(self.weight) - 50.0) / 50.0
    }
}

/// The tone turned on or off at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneEdge {
    /// When, in milliseconds on the caller's clock: when the tone is
    /// heard to change.
    pub at_ms: f64,
    /// On (true) or off.
    pub on: bool,
    /// The time to give a decoder for this edge, in decoder time (see the
    /// module docs): the unweighted end of a timed element, with a dah of
    /// three units, or the time the caller gave for a hand-keyed one.
    pub decode_ms: f64,
    /// What made the tone this edge belongs to; an off edge says the same
    /// as its on edge.
    pub made: ToneMade,
}

/// What made a tone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToneMade {
    /// The keyer timed it: a paddle's element.
    #[default]
    Keyer,
    /// Keyed by hand on a paddle contact: a bug's dah.
    Paddle,
    /// Keyed by hand on a straight key: the straight contact in any type,
    /// or any contact when the type is straight.
    StraightKey,
}

/// What is in progress: an element (its tone, then its silence), or a
/// bare space (silence only, after a hand-keyed tone).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Progress {
    /// The element, or `None` for a bare space.
    element: Option<Element>,
    /// When the tone ends (heard).
    tone_end: f64,
    /// When the tone ends, for a decoder (unweighted).
    decode_end: f64,
    /// The decision point: when what comes next is chosen.
    decision: f64,
    /// The tone's end was reported.
    ended: bool,
    /// Both timed contacts were down at some time during it (iambic B).
    squeezed: bool,
    /// The press number of the element's contact when it started: the
    /// same number later means the contact stayed down since. 0 for a
    /// tapped element, which no contact made.
    press: u64,
    /// The element came from the tap queue.
    tapped: bool,
}

/// A repeat pause under way (see the module docs): the keyer is pausing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pause {
    /// The element that repeats when the pause runs out.
    element: Element,
    /// When the pause runs out.
    until: f64,
}

/// The keyer (see the module docs).
#[derive(Clone, Debug)]
pub struct Keyer {
    options: KeyerOptions,
    /// Dit, dah and straight contacts down.
    down: [bool; 3],
    /// The press number of the dit and dah contacts' latest press.
    pressed: [u64; 2],
    /// The counter press numbers come from; it only rises.
    presses: u64,
    /// Timed contacts remembered, in the order pressed.
    memory: Vec<Element>,
    /// Single lever: the contact that owns the lever.
    owner: Option<Element>,
    progress: Option<Progress>,
    /// Elements started in the current call.
    started: usize,
    /// The latest time the keyer was given.
    clock: f64,
    /// The tone is on (as reported).
    tone: bool,
    /// What made the tone that is on, or was on last.
    made: ToneMade,
    /// The last edge's times, so none goes back.
    last_at: f64,
    last_decode: f64,
    edges: Vec<ToneEdge>,
    /// Decoder time is the caller's time less this (see the module docs).
    offset: f64,
    /// Decoder time is never below this: the decoder time at which the
    /// latest change of `offset` began.
    hold: f64,
    /// The repeat pause under way, if the keyer is pausing.
    pause: Option<Pause>,
    /// A repeat pause has happened in this hold (until both paddles are
    /// up).
    paused_in_hold: bool,
    /// Tapped elements waiting, in the order tapped (see the module
    /// docs); a tapped element sounding is not in it.
    taps: VecDeque<Element>,
    /// Taps dropped since the count was last taken.
    taps_dropped: u64,
}

impl Keyer {
    /// A keyer with nothing pressed.
    pub fn new(options: KeyerOptions) -> Self {
        Keyer {
            options: options.checked(),
            down: [false; 3],
            pressed: [0; 2],
            presses: 0,
            memory: Vec::with_capacity(2),
            owner: None,
            progress: None,
            started: 0,
            clock: 0.0,
            tone: false,
            made: ToneMade::Keyer,
            last_at: f64::NEG_INFINITY,
            last_decode: f64::NEG_INFINITY,
            edges: Vec::new(),
            offset: 0.0,
            hold: f64::NEG_INFINITY,
            pause: None,
            paused_in_hold: false,
            taps: VecDeque::with_capacity(MAX_TAPS),
            taps_dropped: 0,
        }
    }

    /// The options in use.
    pub fn options(&self) -> KeyerOptions {
        self.options
    }

    /// New options, checked, from the next element on. A change of type
    /// lets go of everything; a memory turned off forgets what it held.
    /// Any other change empties the tap queue and cuts a tapped element
    /// that is sounding ([`Keyer::flush_taps`]), so no tap is sent at a
    /// speed or weight it was not tapped for; the same options given
    /// again change nothing.
    pub fn set_options(&mut self, options: KeyerOptions) {
        let options = options.checked();
        if options.mode != self.options.mode {
            self.reset(self.clock);
        } else if options != self.options {
            self.flush_taps(self.clock);
        }
        self.memory.retain(|e| options.remembers(*e));
        self.options = options;
    }

    /// The latest time the keyer was given.
    pub fn clock_ms(&self) -> f64 {
        self.clock
    }

    /// The decoder time of the clock: the time to run a decoder to (see
    /// the module docs). With the defaults it is [`Keyer::clock_ms`].
    pub fn decoder_clock_ms(&self) -> f64 {
        self.decoder_time(self.clock)
    }

    /// The caller's time at which decoder time reaches `decoder_ms`, as
    /// things stand; the clock if it already has.
    pub fn time_of_decoder_ms(&self, decoder_ms: f64) -> f64 {
        if decoder_ms <= self.decoder_clock_ms() {
            self.clock
        } else {
            decoder_ms + self.offset
        }
    }

    /// The decoder time of the caller's time `at`.
    fn decoder_time(&self, at: f64) -> f64 {
        (at - self.offset).max(self.hold)
    }

    /// Decoder time from `at` on runs `ms` behind the caller's (ahead
    /// when `ms` is below 0).
    fn shift_decoder_time(&mut self, at: f64, ms: f64) {
        if ms != 0.0 {
            self.hold = self.hold.max(self.decoder_time(at));
            self.offset += ms;
        }
    }

    /// Moves the clock to `at_ms` if it is a later time, and gives the
    /// time to act at. A finite time far ahead is kept as the clock, as
    /// the rule requires; times come from a real clock in the app.
    fn time(&mut self, at_ms: f64) -> f64 {
        if at_ms.is_finite() && at_ms > self.clock {
            self.clock = at_ms;
        }
        self.clock
    }

    /// Turns the tone on or off. `made` says what made a tone turned on;
    /// an off edge takes what its on edge said.
    fn set_tone(&mut self, on: bool, at_ms: f64, decode_ms: f64, made: ToneMade) {
        if self.tone == on {
            return;
        }
        self.tone = on;
        if on {
            self.made = made;
        }
        let at_ms = at_ms.max(self.last_at);
        let decode_ms = decode_ms.max(self.last_decode);
        self.last_at = at_ms;
        self.last_decode = decode_ms;
        self.edges.push(ToneEdge {
            at_ms,
            on,
            decode_ms,
            made: self.made,
        });
    }

    /// What keys the hand-keyed tone now: a straight key, or a paddle
    /// contact keyed by hand.
    fn manual_made(&self) -> ToneMade {
        let straight = self.down[Input::Straight.index()]
            || (self.options.mode == KeyerMode::Straight && (self.down[0] || self.down[1]));
        if straight {
            ToneMade::StraightKey
        } else {
            ToneMade::Paddle
        }
    }

    /// True when a timed contact counts as down: down, timed in this type,
    /// and in single lever the owner.
    fn held(&self, e: Element) -> bool {
        let input = match e {
            Element::Dit => Input::Dit,
            Element::Dah => Input::Dah,
        };
        self.down[e.index()]
            && self.options.mode.times(input)
            && (self.options.mode != KeyerMode::SingleLever || self.owner == Some(e))
    }

    /// True when a timed contact is down or remembered.
    fn closed(&self, e: Element) -> bool {
        self.held(e) || self.memory.contains(&e)
    }

    /// True while a contact that keys by hand is down.
    fn manual_down(&self) -> bool {
        [Input::Dit, Input::Dah, Input::Straight]
            .into_iter()
            .any(|i| self.down[i.index()] && !self.options.mode.times(i))
    }

    /// A contact closed (`down`) or opened at `at_ms`.
    pub fn input(&mut self, input: Input, down: bool, at_ms: f64) {
        self.started = 0;
        if !self.run_to(at_ms) {
            return;
        }
        let at = self.clock;
        // The caller's time, for a hand-keyed edge's decoder time.
        let given = if at_ms.is_finite() { at_ms } else { at };
        let was = self.down[input.index()];
        if was == down {
            return;
        }
        self.down[input.index()] = down;
        match Element::of(input).filter(|_| self.options.mode.times(input)) {
            Some(e) if down => self.timed_down(e, at),
            Some(e) => self.timed_up(e, at),
            None => self.manual(at, given),
        }
        if !self.down[0] && !self.down[1] {
            // Both paddles up: the hold is over.
            self.paused_in_hold = false;
        }
    }

    /// Ends the repeat pause under way, if any, at `at`: decoder time
    /// goes on from where it stood.
    fn end_pause(&mut self, at: f64) {
        if let Some(pause) = self.pause.take() {
            self.offset -= (pause.until - at).max(0.0);
        }
    }

    /// True when the keyer pauses before sending `e` after `p`: the same
    /// element again, from a contact held down since that element started
    /// (not let go and pressed again, whatever the memory switches say),
    /// not remembered, and no pause yet in this hold.
    fn pauses_before(&self, p: &Progress, e: Element) -> bool {
        self.options.pauses()
            && !p.tapped
            && !self.paused_in_hold
            && p.element == Some(e)
            && p.press == self.pressed[e.index()]
            && self.held(e)
            && !self.memory.contains(&e)
    }

    fn timed_down(&mut self, e: Element, at: f64) {
        self.presses += 1;
        self.pressed[e.index()] = self.presses;
        if self.options.mode == KeyerMode::SingleLever {
            if self.owner.is_some() {
                // The other contact owns the lever: this press does not
                // count.
                return;
            }
            self.owner = Some(e);
        }
        // Pressing the other paddle ends a pause; the element starts now.
        self.end_pause(at);
        if let Some(p) = self.progress.as_mut() {
            if self.options.remembers(e) && !self.memory.contains(&e) {
                self.memory.push(e);
            }
            if self.options.mode == KeyerMode::IambicB
                && p.element.is_some()
                && self.down[0]
                && self.down[1]
            {
                p.squeezed = true;
            }
            return;
        }
        if !self.manual_down() {
            // Idle. A refusal is not possible here: 256 starts in this
            // call's run need a contact held throughout, so the keyer
            // cannot have gone idle in it.
            let started = self.start(e, at);
            debug_assert!(started, "a start from idle was refused");
        }
    }

    fn timed_up(&mut self, e: Element, at: f64) {
        if self.options.mode == KeyerMode::SingleLever && self.owner == Some(e) {
            let other = e.other();
            self.owner = self.down[other.index()].then_some(other);
        }
        if self.pause.is_some_and(|p| p.element == e) {
            // Let go while pausing: nothing is sent. A contact still held
            // goes on as it would have at the decision point.
            self.end_pause(at);
            let other = e.other();
            if self.held(other) && !self.manual_down() {
                let started = self.start(other, at);
                debug_assert!(started, "a start from a pause was refused");
            }
        }
    }

    fn manual(&mut self, at: f64, given: f64) {
        self.end_pause(at);
        if self.progress.is_some() {
            // Recorded only: a hand-keyed contact waits for the elements.
            return;
        }
        let given = self.decoder_time(given);
        if self.manual_down() {
            let made = self.manual_made();
            self.set_tone(true, at, given, made);
            return;
        }
        self.set_tone(false, at, given, ToneMade::Keyer);
        if self.held(Element::Dit) || self.held(Element::Dah) || !self.taps.is_empty() {
            self.bare_space(at);
        }
    }

    /// A bare space from `at`: one element space of silence, after which
    /// the next element is chosen.
    fn bare_space(&mut self, at: f64) {
        let space = self.options.unit_ms - self.options.weight_ms();
        self.progress = Some(Progress {
            element: None,
            tone_end: at,
            decode_end: self.decoder_time(at),
            decision: at + space,
            ended: true,
            squeezed: false,
            press: 0,
            tapped: false,
        });
    }

    /// Starts `e` at `at`, from a contact, with its times fixed now.
    /// False, having started nothing, when it would pass [`MAX_CATCH_UP`]
    /// in this call.
    fn start(&mut self, e: Element, at: f64) -> bool {
        self.start_element(e, at, false)
    }

    /// Starts `e` at `at`, from a contact or (`tapped`) from the tap
    /// queue. A tapped element leaves the memories alone. False, having
    /// started nothing, when it would pass [`MAX_CATCH_UP`] in this call.
    fn start_element(&mut self, e: Element, at: f64, tapped: bool) -> bool {
        if self.started >= MAX_CATCH_UP {
            return false;
        }
        self.started += 1;
        if !tapped {
            self.memory.retain(|m| *m != e);
        }
        let unit = self.options.unit_ms;
        let d = self.options.weight_ms();
        let sounded = self.options.sounded_units(e);
        let sound_end = at + sounded * unit;
        let decode_start = self.decoder_time(at);
        self.progress = Some(Progress {
            element: Some(e),
            tone_end: sound_end + d,
            decode_end: decode_start + e.units() * unit,
            decision: sound_end + unit,
            ended: false,
            squeezed: !tapped && self.down[0] && self.down[1],
            press: if tapped { 0 } else { self.pressed[e.index()] },
            tapped,
        });
        self.set_tone(true, at, decode_start, ToneMade::Keyer);
        // A dah longer or shorter than three units: the decoder does not
        // hear the difference.
        self.shift_decoder_time(at, (sounded - e.units()) * unit);
        true
    }

    /// What the type picks at a decision point, after `p`.
    fn pick(&self, p: &Progress) -> Option<Element> {
        use Element::{Dah, Dit};
        let first_in_memory = self.memory.first().copied();
        match self.options.mode {
            KeyerMode::Straight => None,
            KeyerMode::Bug => self.closed(Dit).then_some(Dit),
            KeyerMode::SingleLever => first_in_memory.or(self.owner.filter(|o| self.held(*o))),
            KeyerMode::Ultimatic => {
                first_in_memory.or_else(|| match (self.held(Dit), self.held(Dah)) {
                    (true, true) => Some(if self.pressed[1] > self.pressed[0] {
                        Dah
                    } else {
                        Dit
                    }),
                    (true, false) => Some(Dit),
                    (false, true) => Some(Dah),
                    (false, false) => None,
                })
            }
            KeyerMode::IambicA | KeyerMode::IambicB => match p.element {
                Some(last) => {
                    let other = last.other();
                    let squeeze_b = self.options.mode == KeyerMode::IambicB && p.squeezed;
                    if self.closed(other) || squeeze_b {
                        Some(other)
                    } else if self.closed(last) {
                        Some(last)
                    } else {
                        None
                    }
                }
                None => match (self.closed(Dit), self.closed(Dah)) {
                    (true, true) => Some(if self.pressed[1] < self.pressed[0] {
                        Dah
                    } else {
                        Dit
                    }),
                    (true, false) => Some(Dit),
                    (false, true) => Some(Dah),
                    (false, false) => None,
                },
            },
        }
    }

    /// Runs the keyer up to `now_ms`: tones end and the next elements
    /// start at their exact times.
    pub fn advance(&mut self, now_ms: f64) {
        self.started = 0;
        self.run_to(now_ms);
    }

    /// Runs up to `now_ms` (raised to the clock). False when the limit of
    /// one call was reached and the keyer let go.
    fn run_to(&mut self, now_ms: f64) -> bool {
        let now = self.time(now_ms);
        loop {
            if let Some(pause) = self.pause {
                if pause.until > now {
                    return true;
                }
                // The pause ran out with the contact still held (a release
                // would have ended it): the repeat is sent.
                self.pause = None;
                if self.held(pause.element) && !self.start(pause.element, pause.until) {
                    self.reset(now);
                    return false;
                }
                continue;
            }
            let Some(mut p) = self.progress else {
                return true;
            };
            if !p.ended && p.tone_end <= now {
                self.set_tone(false, p.tone_end, p.decode_end, ToneMade::Keyer);
                p.ended = true;
                self.progress = Some(p);
            }
            if p.decision > now {
                return true;
            }
            self.progress = None;
            // The tap queue is served first (see the module docs).
            if let Some(e) = self.taps.pop_front() {
                if !self.start_element(e, p.decision, true) {
                    self.reset(now);
                    return false;
                }
                continue;
            }
            match self.pick(&p) {
                Some(e) if self.pauses_before(&p, e) => {
                    let wait = self.options.repeat_pause_ms;
                    self.pause = Some(Pause {
                        element: e,
                        until: p.decision + wait,
                    });
                    self.paused_in_hold = true;
                    // Decoder time stands still while pausing.
                    self.shift_decoder_time(p.decision, wait);
                }
                Some(e) => {
                    if !self.start(e, p.decision) {
                        self.reset(now);
                        return false;
                    }
                }
                None => {
                    self.memory.clear();
                    if self.manual_down() {
                        let decode = self.decoder_time(p.decision);
                        let made = self.manual_made();
                        self.set_tone(true, p.decision, decode, made);
                    }
                }
            }
        }
    }

    /// When the keyer next changes on its own (a tone ends, a silence
    /// ends at a decision point, or a repeat pause runs out), if it will.
    pub fn next_deadline(&self) -> Option<f64> {
        if let Some(pause) = self.pause {
            return Some(pause.until);
        }
        let p = self.progress?;
        Some(if p.ended { p.decision } else { p.tone_end })
    }

    /// True while the tone is on.
    pub fn tone(&self) -> bool {
        self.tone
    }

    /// The tone's edges since the last call, in time order.
    pub fn take_edges(&mut self) -> Vec<ToneEdge> {
        std::mem::take(&mut self.edges)
    }

    /// Tapped elements waiting or sounding: at most [`MAX_TAPS`].
    pub fn taps_pending(&self) -> usize {
        self.taps.len() + usize::from(self.progress.is_some_and(|p| p.tapped))
    }

    /// One tap at `at_ms` (see the module docs): `element` is sent after
    /// the taps before it, at once when the keyer is idle or pausing. True
    /// when it was taken; false when it was dropped and counted, because
    /// [`MAX_TAPS`] tapped elements are already waiting or sounding (or,
    /// as for a contact, the keyer let go at [`MAX_CATCH_UP`] in this
    /// call). A tap never passes through the contacts, the memories or
    /// the repeat pause.
    pub fn tap(&mut self, element: Element, at_ms: f64) -> bool {
        self.started = 0;
        if !self.run_to(at_ms) || self.taps_pending() >= MAX_TAPS {
            self.taps_dropped = self.taps_dropped.saturating_add(1);
            return false;
        }
        let at = self.clock;
        if self.progress.is_some() || self.manual_down() {
            self.taps.push_back(element);
        } else {
            // Idle or pausing: a tap ends the pause and starts now.
            self.end_pause(at);
            let started = self.start_element(element, at, true);
            debug_assert!(started, "a tap from idle was refused");
        }
        true
    }

    /// Empties the tap queue at `at_ms` and cuts a tapped element that
    /// is sounding: its tone goes off at once and nothing tapped sounds
    /// after. An element from a held contact is left to finish, and a
    /// held contact goes on after one element space. The dropped count
    /// stays.
    pub fn flush_taps(&mut self, at_ms: f64) {
        self.started = 0;
        self.run_to(at_ms);
        let at = self.clock;
        self.taps.clear();
        if !self.progress.is_some_and(|p| p.tapped && !p.ended) {
            return;
        }
        self.progress = None;
        let decode = self.decoder_time(at);
        self.set_tone(false, at, decode, ToneMade::Keyer);
        if self.held(Element::Dit) || self.held(Element::Dah) || self.manual_down() {
            self.bare_space(at);
        }
    }

    /// How many taps were dropped since the count was last taken.
    pub fn taps_dropped(&self) -> u64 {
        self.taps_dropped
    }

    /// How many taps were dropped since the count was last taken, and
    /// starts the count again from 0.
    pub fn take_taps_dropped(&mut self) -> u64 {
        std::mem::take(&mut self.taps_dropped)
    }

    /// Lets go of every contact and stops at once: no element is
    /// finished, nothing is remembered, no contact owns the lever, and
    /// the tap queue is empty. The clock, the press count and the count
    /// of dropped taps stay.
    pub fn reset(&mut self, at_ms: f64) {
        let at = self.time(at_ms);
        self.end_pause(at);
        self.paused_in_hold = false;
        self.down = [false; 3];
        self.memory.clear();
        self.taps.clear();
        self.owner = None;
        self.progress = None;
        let decode = self.decoder_time(at);
        self.set_tone(false, at, decode, ToneMade::Keyer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const U: f64 = 60.0;

    fn opts(mode: KeyerMode) -> KeyerOptions {
        KeyerOptions {
            mode,
            unit_ms: U,
            dit_memory: true,
            dah_memory: true,
            weight: 50,
            dah_units: 3.0,
            repeat_pause_ms: 0.0,
        }
    }

    /// `opts(mode)` with a repeat pause of `ms`.
    fn pausing(mode: KeyerMode, ms: f64) -> KeyerOptions {
        KeyerOptions {
            repeat_pause_ms: ms,
            ..opts(mode)
        }
    }

    /// `opts(mode)` with the dit and dah memories as given.
    fn with_memory(mode: KeyerMode, dit_memory: bool, dah_memory: bool) -> KeyerOptions {
        KeyerOptions {
            dit_memory,
            dah_memory,
            ..opts(mode)
        }
    }

    fn keyer(mode: KeyerMode) -> Keyer {
        Keyer::new(opts(mode))
    }

    /// Runs `events` (contact, down, time in units) on `k`, then the keyer
    /// to the end, and gives the tones as (start, end) in units.
    fn tones_of(k: &mut Keyer, events: &[(Input, bool, f64)]) -> Vec<(f64, f64)> {
        for (input, down, at) in events {
            k.input(*input, *down, at * U);
        }
        k.advance(1000.0 * U);
        let edges = k.take_edges();
        edges
            .chunks(2)
            .map(|pair| {
                assert!(pair.len() == 2 && pair[0].on && !pair[1].on, "{edges:?}");
                (pair[0].at_ms / U, pair[1].at_ms / U)
            })
            .collect()
    }

    /// The elements sent as dots and dashes, with each tone's start in
    /// units, for a weight of 50.
    fn run_with(k: &mut Keyer, events: &[(Input, bool, f64)]) -> (String, Vec<f64>) {
        let tones = tones_of(k, events);
        let code = tones
            .iter()
            .map(|(a, b)| if (b - a - 1.0).abs() < 1e-9 { '.' } else { '-' })
            .collect();
        (code, tones.iter().map(|t| t.0).collect())
    }

    fn run(mode: KeyerMode, events: &[(Input, bool, f64)]) -> (String, Vec<f64>) {
        run_with(&mut keyer(mode), events)
    }

    fn close(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    use Input::{Dah, Dit, Straight};
    use KeyerMode::{Bug, IambicA, IambicB, SingleLever, Ultimatic};

    #[test]
    fn one_contact_repeats_its_element_while_held() {
        // Dit held for 5.5 units: dits at 0, 2, 4 (the third started while
        // held), then released.
        let (code, starts) = run(IambicB, &[(Dit, true, 0.0), (Dit, false, 5.5)]);
        assert_eq!(code, "...");
        assert_eq!(starts, [0.0, 2.0, 4.0]);
        let (code, starts) = run(IambicA, &[(Dah, true, 0.0), (Dah, false, 4.5)]);
        assert_eq!(code, "--");
        assert_eq!(starts, [0.0, 4.0]);
    }

    #[test]
    fn a_tap_sends_one_whole_element() {
        let (code, _) = run(IambicB, &[(Dah, true, 0.0), (Dah, false, 0.2)]);
        assert_eq!(code, "-");
    }

    #[test]
    fn squeeze_alternates_from_the_first_contact() {
        // Dit first, squeeze held for 7.5 units: dit 0, dah 2, dit 6.
        let events = [
            (Dit, true, 0.0),
            (Dah, true, 0.1),
            (Dit, false, 7.5),
            (Dah, false, 7.5),
        ];
        let (code, starts) = run(IambicA, &events);
        assert_eq!(code, ".-.");
        assert_eq!(starts, [0.0, 2.0, 6.0]);
    }

    #[test]
    fn squeeze_released_during_the_dah_gives_a_in_mode_a_and_r_in_mode_b() {
        // Squeeze for A, release both during the dah (units 2 to 5).
        let events = [
            (Dit, true, 0.0),
            (Dah, true, 0.2),
            (Dit, false, 3.0),
            (Dah, false, 3.0),
        ];
        assert_eq!(run(IambicA, &events).0, ".-");
        let (code, starts) = run(IambicB, &events);
        assert_eq!(code, ".-.");
        assert_eq!(starts, [0.0, 2.0, 6.0]);
    }

    #[test]
    fn squeeze_released_during_a_dit_in_mode_b_adds_the_dah() {
        // Dah first, then dit; released during the dit (units 4 to 5):
        // mode A gives N, mode B gives K.
        let events = [
            (Dah, true, 0.0),
            (Dit, true, 1.0),
            (Dah, false, 4.5),
            (Dit, false, 4.5),
        ];
        assert_eq!(run(IambicA, &events).0, "-.");
        assert_eq!(run(IambicB, &events).0, "-.-");
    }

    #[test]
    fn dash_memory_sends_a_dah_tapped_during_a_dit() {
        // Dit held for half a unit; dah tapped and released within the
        // dit. Mode A, memory on: the dah follows (A).
        let events = [
            (Dit, true, 0.0),
            (Dah, true, 0.3),
            (Dah, false, 0.5),
            (Dit, false, 0.6),
        ];
        let (code, starts) = run(IambicA, &events);
        assert_eq!(code, ".-");
        assert_eq!(starts, [0.0, 2.0]);
        // Memory off: only the dit. Dah memory alone is what sends the
        // dah; dit memory alone does not.
        for (dit_memory, dah_memory, want) in [
            (false, false, "."),
            (false, true, ".-"),
            (true, false, "."),
            (true, true, ".-"),
        ] {
            let mut k = Keyer::new(with_memory(IambicA, dit_memory, dah_memory));
            assert_eq!(
                run_with(&mut k, &events).0,
                want,
                "dit memory {dit_memory}, dah memory {dah_memory}"
            );
        }
    }

    #[test]
    fn dot_memory_works_in_the_silence_after_a_dah() {
        // Dah tapped; dit tapped in the silence after it (unit 3.5).
        let events = [
            (Dah, true, 0.0),
            (Dah, false, 1.0),
            (Dit, true, 3.5),
            (Dit, false, 3.7),
        ];
        let (code, starts) = run(IambicA, &events);
        assert_eq!(code, "-.");
        assert_eq!(starts, [0.0, 4.0]);
        assert_eq!(run(IambicB, &events).0, "-.");
        // Dit memory is what sends the dit.
        for (dit_memory, dah_memory, want) in
            [(false, false, "-"), (false, true, "-"), (true, false, "-.")]
        {
            let mut k = Keyer::new(with_memory(IambicA, dit_memory, dah_memory));
            assert_eq!(
                run_with(&mut k, &events).0,
                want,
                "dit memory {dit_memory}, dah memory {dah_memory}"
            );
        }
    }

    #[test]
    fn the_slow_memory_test_of_the_keyer_manuals() {
        // Press dah and release it, then press dit before the dah ends and
        // release it too, all within the dah: dah then dit (N), in both
        // modes, because the dit was remembered.
        let events = [
            (Dah, true, 0.0),
            (Dah, false, 0.5),
            (Dit, true, 1.0),
            (Dit, false, 1.5),
        ];
        assert_eq!(run(IambicA, &events).0, "-.");
        assert_eq!(run(IambicB, &events).0, "-.");
        for (dit_memory, dah_memory, want) in
            [(false, false, "-"), (false, true, "-"), (true, false, "-.")]
        {
            let mut k = Keyer::new(with_memory(IambicB, dit_memory, dah_memory));
            assert_eq!(
                run_with(&mut k, &events).0,
                want,
                "dit memory {dit_memory}, dah memory {dah_memory}"
            );
        }
    }

    #[test]
    fn deadlines_follow_the_element_and_its_silence() {
        let mut k = keyer(IambicB);
        assert_eq!(k.next_deadline(), None);
        k.input(Dah, true, 0.0);
        assert!(k.tone());
        assert_eq!(k.next_deadline(), Some(3.0 * U));
        k.input(Dah, false, 1.0 * U);
        k.advance(3.0 * U);
        assert!(!k.tone());
        assert_eq!(k.next_deadline(), Some(4.0 * U));
        k.advance(4.0 * U);
        assert_eq!(k.next_deadline(), None);
    }

    #[test]
    fn straight_mode_follows_the_contact() {
        let mut k = keyer(KeyerMode::Straight);
        k.input(Dit, true, 10.0);
        k.input(Dit, false, 250.0);
        k.input(Dah, true, 400.0);
        k.input(Dah, false, 470.0);
        let edges = k.take_edges();
        let times: Vec<(f64, bool)> = edges.iter().map(|e| (e.at_ms, e.on)).collect();
        assert_eq!(
            times,
            [(10.0, true), (250.0, false), (400.0, true), (470.0, false)]
        );
        assert_eq!(k.next_deadline(), None);
    }

    #[test]
    fn the_straight_contact_is_straight_in_iambic_modes() {
        let mut k = keyer(IambicB);
        k.input(Input::Straight, true, 0.0);
        k.input(Input::Straight, false, 333.0);
        let edges = k.take_edges();
        assert_eq!(edges.len(), 2);
        assert_eq!(edges[1].at_ms, 333.0);
    }

    #[test]
    fn reset_stops_at_once() {
        let mut k = keyer(IambicB);
        k.input(Dit, true, 0.0);
        k.input(Dah, true, 0.0);
        k.reset(10.0);
        k.advance(1000.0);
        let edges = k.take_edges();
        assert_eq!(edges.last().map(|e| (e.at_ms, e.on)), Some((10.0, false)));
        assert!(!k.tone());
    }

    // Options and times.

    #[test]
    fn checked_corrects_every_field() {
        let unit = |u: f64| {
            KeyerOptions {
                unit_ms: u,
                ..KeyerOptions::default()
            }
            .checked()
            .unit_ms
        };
        assert_eq!(unit(0.0), 60.0);
        assert_eq!(unit(-5.0), 60.0);
        assert_eq!(unit(f64::NAN), 60.0);
        assert_eq!(unit(f64::INFINITY), 60.0);
        assert_eq!(unit(f64::NEG_INFINITY), 60.0);
        assert_eq!(unit(1.0), 20.0);
        assert_eq!(unit(1_000_000.0), 240.0);
        assert_eq!(unit(75.0), 75.0);
        let weight = |w: u8| {
            KeyerOptions {
                weight: w,
                ..KeyerOptions::default()
            }
            .checked()
            .weight
        };
        assert_eq!(weight(0), 25);
        assert_eq!(weight(255), 75);
        assert_eq!(weight(60), 60);
        let o = KeyerOptions {
            mode: Bug,
            dit_memory: false,
            dah_memory: true,
            ..KeyerOptions::default()
        }
        .checked();
        assert_eq!((o.mode, o.dit_memory, o.dah_memory), (Bug, false, true));
    }

    #[test]
    fn a_bad_unit_cannot_hang_the_keyer() {
        let mut k = Keyer::new(KeyerOptions {
            unit_ms: 0.0,
            ..opts(IambicB)
        });
        assert_eq!(k.options().unit_ms, 60.0);
        k.input(Dit, true, 0.0);
        k.advance(1.0e12);
        assert!(!k.tone());
        assert_eq!(k.next_deadline(), None);
        k.set_options(KeyerOptions {
            unit_ms: f64::NAN,
            ..opts(IambicB)
        });
        assert_eq!(k.options().unit_ms, 60.0);
    }

    #[test]
    fn one_call_sends_at_most_256_elements_then_lets_go() {
        let mut k = keyer(IambicB);
        k.input(Dit, true, 0.0);
        k.take_edges();
        k.advance(10_000.0 * U);
        let edges = k.take_edges();
        let starts = edges.iter().filter(|e| e.on).count();
        assert!(starts <= MAX_CATCH_UP, "{starts}");
        assert_eq!(starts, MAX_CATCH_UP);
        assert!(!k.tone());
        assert_eq!(k.next_deadline(), None);
        // A new press afterward starts an element.
        k.input(Dit, true, 10_001.0 * U);
        assert!(k.tone());
    }

    #[test]
    fn the_clock_stays_after_a_reset() {
        let mut k = keyer(IambicB);
        k.input(Dit, true, 0.0);
        k.advance(10_000.0 * U);
        let clock = k.clock_ms();
        assert_eq!(clock, 10_000.0 * U);
        k.take_edges();
        // An earlier time is still raised to the clock.
        k.input(Dah, true, 5.0 * U);
        assert_eq!(k.clock_ms(), clock);
        let edges = k.take_edges();
        assert_eq!(edges[0].at_ms, clock);
        // Two presses made afterward, under a hand-keyed tone, are sent
        // in the order given, one bare space after it.
        k.reset(clock);
        k.take_edges();
        k.input(Straight, true, clock);
        k.input(Dah, true, clock + U);
        k.input(Dit, true, clock + U);
        k.input(Straight, false, clock + 2.0 * U);
        k.advance(clock + 3.0 * U);
        let edges = k.take_edges();
        // The hand tone, then the dah one bare space later.
        assert_eq!(edges[2].at_ms, clock + 3.0 * U);
        assert_eq!(k.next_deadline(), Some(clock + 6.0 * U));
    }

    #[test]
    fn at_wpm_gives_the_unit_and_the_defaults() {
        let o = KeyerOptions::at_wpm(IambicA, 20);
        assert_eq!(
            (o.unit_ms, o.weight, o.dit_memory, o.dah_memory),
            (60.0, 50, true, true)
        );
        assert_eq!(KeyerOptions::at_wpm(IambicA, 60).unit_ms, 20.0);
        assert_eq!(KeyerOptions::at_wpm(IambicA, 200).unit_ms, 20.0);
        assert_eq!(KeyerOptions::at_wpm(IambicA, 1).unit_ms, 240.0);
    }

    #[test]
    fn a_contact_reported_twice_changes_nothing() {
        let events = [
            (Dit, true, 0.0),
            (Dah, true, 0.3),
            (Dah, false, 0.5),
            (Dit, false, 0.6),
        ];
        let with_repeats = [
            (Dit, true, 0.0),
            (Dah, true, 0.3),
            (Dah, true, 0.35),
            (Dit, true, 0.4),
            (Dah, false, 0.5),
            (Dah, false, 0.55),
            (Dit, false, 0.6),
            (Dit, false, 0.7),
        ];
        for mode in [IambicA, IambicB, Ultimatic, SingleLever, Bug] {
            let mut a = keyer(mode);
            let mut b = keyer(mode);
            assert_eq!(tones_of(&mut a, &events), tones_of(&mut b, &with_repeats));
        }
        // A repeat does not move a press in the order: dah then dit
        // pressed, dah reported again; with both held, ultimatic still
        // sends dit, the one pressed last.
        let (code, _) = run(
            Ultimatic,
            &[
                (Dah, true, 0.0),
                (Dit, true, 0.5),
                (Dah, true, 0.7),
                (Dah, false, 6.5),
                (Dit, false, 6.5),
            ],
        );
        assert_eq!(code, "-..");
    }

    #[test]
    fn a_time_that_is_not_a_number_is_the_clock() {
        let mut k = keyer(IambicB);
        k.advance(100.0);
        k.input(Dit, true, f64::NAN);
        k.input(Dit, false, f64::INFINITY);
        let edges = k.take_edges();
        assert_eq!(edges[0].at_ms, 100.0);
        assert_eq!(k.clock_ms(), 100.0);
        k.advance(f64::NEG_INFINITY);
        assert_eq!(k.clock_ms(), 100.0);
        assert_eq!(k.next_deadline(), Some(100.0 + U));
    }

    #[test]
    fn an_earlier_time_is_raised_never_dropped() {
        let mut k = keyer(KeyerMode::Straight);
        k.advance(500.0);
        k.input(Dit, true, 400.0);
        k.input(Dit, false, 300.0);
        let edges = k.take_edges();
        assert_eq!(edges.len(), 2);
        assert_eq!((edges[0].at_ms, edges[1].at_ms), (500.0, 500.0));
    }

    #[test]
    fn a_contact_timed_up_to_15_ms_back_is_accepted() {
        let mut k = keyer(IambicB);
        k.advance(100.0);
        k.input(Dit, true, 85.0);
        k.input(Dit, false, 90.0);
        k.advance(300.0);
        let edges = k.take_edges();
        assert_eq!(edges[0].at_ms, 100.0);
        assert!(edges.windows(2).all(|w| w[1].at_ms >= w[0].at_ms));
        // The same after `input` set the largest time.
        k.input(Dah, true, 400.0);
        k.input(Dah, false, 385.0);
        k.input(Dit, true, 386.0);
        k.advance(1000.0);
        let edges = k.take_edges();
        assert_eq!(edges[0].at_ms, 400.0);
        assert!(edges.windows(2).all(|w| w[1].at_ms >= w[0].at_ms));
        assert!(edges.windows(2).all(|w| w[1].decode_ms >= w[0].decode_ms));
    }

    #[test]
    fn a_press_handed_over_after_its_decision_point_counts_after_it() {
        let mut k = keyer(IambicB);
        k.input(Dit, true, 0.0);
        k.input(Dit, false, 70.0);
        k.advance(125.0);
        assert_eq!(k.next_deadline(), None);
        k.input(Dah, true, 115.0);
        k.input(Dah, false, 116.0);
        k.advance(1000.0);
        let edges = k.take_edges();
        assert_eq!(edges.len(), 4);
        assert_eq!(edges[2].at_ms, 125.0);
        assert_eq!(edges[3].at_ms, 125.0 + 3.0 * U);
    }

    #[test]
    fn new_options_wait_for_the_next_element() {
        let mut k = keyer(IambicB);
        k.input(Dit, true, 0.0);
        k.advance(0.25 * U);
        k.set_options(KeyerOptions {
            unit_ms: U / 2.0,
            ..opts(IambicB)
        });
        k.input(Dit, false, 2.1 * U);
        let tones = tones_of(&mut k, &[]);
        assert!(close(&[tones[0].0, tones[0].1], &[0.0, 1.0]), "{tones:?}");
        assert!(close(&[tones[1].0, tones[1].1], &[2.0, 2.5]), "{tones:?}");
    }

    #[test]
    fn a_change_of_type_lets_go() {
        let mut k = keyer(IambicB);
        k.input(Dit, true, 0.0);
        k.input(Dah, true, 0.3 * U);
        k.set_options(opts(Ultimatic));
        assert!(!k.tone());
        assert_eq!(k.next_deadline(), None);
        k.advance(100.0 * U);
        let edges = k.take_edges();
        assert_eq!(edges.len(), 2);
        assert_eq!(edges[1].at_ms, 0.3 * U);
        // The held contact keys again only after it is let go and pressed:
        // its release changes nothing, its next press keys.
        k.input(Dit, false, 102.0 * U);
        assert!(!k.tone());
        k.input(Dit, true, 103.0 * U);
        assert!(k.tone());
        // Memory turned off forgets what it held: both off, or dah memory
        // alone, forgets the dah; dit memory off alone keeps it.
        for (dit_memory, dah_memory, want) in
            [(false, false, 1), (true, false, 1), (false, true, 2)]
        {
            let mut k = keyer(IambicA);
            k.input(Dit, true, 0.0);
            k.input(Dah, true, 0.2 * U);
            k.input(Dah, false, 0.3 * U);
            k.input(Dit, false, 0.4 * U);
            k.set_options(with_memory(IambicA, dit_memory, dah_memory));
            assert_eq!(
                tones_of(&mut k, &[]).len(),
                want,
                "dit memory {dit_memory}, dah memory {dah_memory}"
            );
        }
    }

    #[test]
    fn edges_never_go_back() {
        for mode in [
            IambicA,
            IambicB,
            Ultimatic,
            SingleLever,
            Bug,
            KeyerMode::Straight,
        ] {
            let mut k = keyer(mode);
            let events = [
                (Dit, true, 10.0),
                (Straight, true, 5.0),
                (Dah, true, 70.0),
                (Straight, false, 60.0),
                (Dit, false, 300.0),
                (Dah, true, 200.0),
                (Dah, false, 450.0),
                (Straight, true, 449.0),
                (Straight, false, 700.0),
            ];
            for (i, d, t) in events {
                k.input(i, d, t);
                if let Some(t) = k.next_deadline() {
                    assert!(t.is_finite());
                }
            }
            k.advance(5000.0);
            let edges = k.take_edges();
            assert!(
                edges.windows(2).all(|w| w[1].at_ms >= w[0].at_ms),
                "{mode:?}"
            );
            assert!(
                edges.windows(2).all(|w| w[1].decode_ms >= w[0].decode_ms),
                "{mode:?}"
            );
            assert!(edges.windows(2).all(|w| w[1].on != w[0].on), "{mode:?}");
        }
    }

    #[test]
    fn weighting_moves_the_tone_end_and_keeps_the_speed() {
        let mut k = Keyer::new(KeyerOptions {
            weight: 60,
            ..opts(IambicB)
        });
        k.input(Dit, true, 0.0);
        k.input(Dit, false, 2.5 * U);
        k.advance(100.0 * U);
        let edges = k.take_edges();
        let at: Vec<f64> = edges.iter().map(|e| e.at_ms / U).collect();
        assert!(close(&at, &[0.0, 1.2, 2.0, 3.2]), "{at:?}");
        let off: Vec<f64> = edges
            .iter()
            .filter(|e| !e.on)
            .map(|e| e.decode_ms / U)
            .collect();
        assert!(close(&off, &[1.0, 3.0]), "{off:?}");
        let mut k = Keyer::new(KeyerOptions {
            weight: 25,
            ..opts(IambicB)
        });
        let tones = tones_of(&mut k, &[(Dit, true, 0.0), (Dit, false, 0.2)]);
        assert!(close(&[tones[0].1], &[0.5]), "{tones:?}");
    }

    // Dah length.

    #[test]
    fn a_long_dah_sounds_longer_and_keeps_its_gap() {
        // Dah held for two dahs at 3.5 units: 0 to 3.5, then one unit of
        // silence, then 4.5 to 8.
        let mut k = Keyer::new(KeyerOptions {
            dah_units: 3.5,
            ..opts(IambicB)
        });
        let tones = tones_of(&mut k, &[(Dah, true, 0.0), (Dah, false, 5.0)]);
        assert!(close(&[tones[0].0, tones[0].1], &[0.0, 3.5]), "{tones:?}");
        assert!(close(&[tones[1].0, tones[1].1], &[4.5, 8.0]), "{tones:?}");
        // A dit is still one unit, one unit after a dah.
        let mut k = Keyer::new(KeyerOptions {
            dah_units: 4.0,
            ..opts(IambicA)
        });
        let tones = tones_of(
            &mut k,
            &[
                (Dah, true, 0.0),
                (Dah, false, 1.0),
                (Dit, true, 2.0),
                (Dit, false, 2.5),
            ],
        );
        assert!(close(&[tones[1].0, tones[1].1], &[5.0, 6.0]), "{tones:?}");
    }

    #[test]
    fn a_long_dah_is_three_units_to_a_decoder() {
        for dah_units in [2.5, 3.5, 4.0] {
            let mut k = Keyer::new(KeyerOptions {
                dah_units,
                ..opts(IambicB)
            });
            k.input(Dah, true, 0.0);
            k.input(Dah, false, 1.0 * U);
            k.advance(100.0 * U);
            let edges = k.take_edges();
            let decode: Vec<f64> = edges.iter().map(|e| e.decode_ms / U).collect();
            assert!(close(&decode, &[0.0, 3.0]), "{dah_units}: {decode:?}");
            assert!(close(&[edges[1].at_ms / U], &[dah_units]), "{edges:?}");
            // After it, decoder time is the caller's less the difference.
            let shift = dah_units - 3.0;
            assert!(close(&[k.decoder_clock_ms() / U], &[100.0 - shift]));
            assert!(close(
                &[k.time_of_decoder_ms(200.0 * U) / U],
                &[200.0 + shift]
            ));
        }
    }

    #[test]
    fn weighting_adds_on_top_of_a_long_dah() {
        let mut k = Keyer::new(KeyerOptions {
            dah_units: 3.5,
            weight: 60,
            ..opts(IambicB)
        });
        let tones = tones_of(&mut k, &[(Dah, true, 0.0), (Dah, false, 1.0)]);
        assert!(close(&[tones[0].1], &[3.7]), "{tones:?}");
        assert_eq!(k.next_deadline(), None);
    }

    #[test]
    fn the_dah_length_is_kept_in_range() {
        let dah = |d: f64| {
            KeyerOptions {
                dah_units: d,
                ..KeyerOptions::default()
            }
            .checked()
            .dah_units
        };
        assert_eq!(dah(1.0), 2.5);
        assert_eq!(dah(9.0), 4.0);
        assert_eq!(dah(3.4), 3.4);
        assert_eq!(dah(f64::NAN), 3.0);
        assert_eq!(dah(f64::INFINITY), 3.0);
        assert_eq!(KeyerOptions::default().dah_units, 3.0);
    }

    #[test]
    fn a_bugs_hand_dah_is_its_own_length() {
        let mut k = Keyer::new(KeyerOptions {
            dah_units: 4.0,
            ..opts(Bug)
        });
        let tones = tones_of(&mut k, &[(Dah, true, 0.0), (Dah, false, 2.5)]);
        assert_eq!(tones, [(0.0, 2.5)]);
    }

    // What made a tone.

    #[test]
    fn each_edge_says_what_made_its_tone() {
        let made = |mode: KeyerMode, input: Input| {
            let mut k = keyer(mode);
            k.input(input, true, 0.0);
            k.input(input, false, 2.5 * U);
            k.advance(100.0 * U);
            let edges = k.take_edges();
            assert_eq!(edges.len() % 2, 0, "{mode:?} {input:?}");
            let first = edges[0].made;
            assert!(edges.iter().all(|e| e.made == first), "{mode:?}");
            first
        };
        assert_eq!(made(IambicB, Dit), ToneMade::Keyer);
        assert_eq!(made(Bug, Dit), ToneMade::Keyer);
        assert_eq!(made(Bug, Dah), ToneMade::Paddle);
        assert_eq!(made(IambicB, Straight), ToneMade::StraightKey);
        assert_eq!(made(Bug, Straight), ToneMade::StraightKey);
        assert_eq!(made(KeyerMode::Straight, Dit), ToneMade::StraightKey);
        assert_eq!(made(KeyerMode::Straight, Dah), ToneMade::StraightKey);
        // A hand tone held on after the elements keeps its maker.
        let tones = {
            let mut k = keyer(IambicB);
            k.input(Dit, true, 0.0);
            k.input(Straight, true, 0.5 * U);
            k.input(Dit, false, 0.6 * U);
            k.input(Straight, false, 5.0 * U);
            k.advance(100.0 * U);
            k.take_edges()
        };
        let made: Vec<ToneMade> = tones.iter().map(|e| e.made).collect();
        assert_eq!(
            made,
            [
                ToneMade::Keyer,
                ToneMade::Keyer,
                ToneMade::StraightKey,
                ToneMade::StraightKey
            ]
        );
    }

    // Repeat pause.

    #[test]
    fn a_held_paddle_pauses_once_before_its_second_element() {
        // A pause of two units: dit, one unit, two units of pause, dit,
        // then the normal pace.
        let mut k = Keyer::new(pausing(IambicB, 2.0 * U));
        let (code, starts) = run_with(&mut k, &[(Dit, true, 0.0), (Dit, false, 9.5)]);
        assert_eq!(code, "....");
        assert_eq!(starts, [0.0, 4.0, 6.0, 8.0]);
        // A dah the same: dah, one unit, the pause, dah.
        let mut k = Keyer::new(pausing(IambicA, 2.0 * U));
        let (code, starts) = run_with(&mut k, &[(Dah, true, 0.0), (Dah, false, 7.0)]);
        assert_eq!(code, "--");
        assert_eq!(starts, [0.0, 6.0]);
    }

    #[test]
    fn letting_go_while_pausing_sends_nothing() {
        let mut k = Keyer::new(pausing(IambicB, 2.0 * U));
        let (code, _) = run_with(&mut k, &[(Dit, true, 0.0), (Dit, false, 2.5)]);
        assert_eq!(code, ".");
        // Decoder time stood still from 2 to 2.5, and goes on from there.
        assert!(close(&[k.decoder_clock_ms()], &[1000.0 * U - 0.5 * U]));
    }

    #[test]
    fn the_other_paddle_ends_a_pause_at_once() {
        let mut k = Keyer::new(pausing(IambicA, 2.0 * U));
        let (code, starts) = run_with(
            &mut k,
            &[
                (Dit, true, 0.0),
                (Dah, true, 3.0),
                (Dit, false, 3.2),
                (Dah, false, 3.5),
            ],
        );
        assert_eq!(code, ".-");
        assert_eq!(starts, [0.0, 3.0]);
    }

    #[test]
    fn a_squeeze_alternates_with_no_pause() {
        let events = [
            (Dit, true, 0.0),
            (Dah, true, 0.1),
            (Dit, false, 7.5),
            (Dah, false, 7.5),
        ];
        let mut k = Keyer::new(pausing(IambicA, 3.0 * U));
        let (code, starts) = run_with(&mut k, &events);
        assert_eq!(code, ".-.");
        assert_eq!(starts, [0.0, 2.0, 6.0]);
        // Mode B adds its squeezed element as ever, with no pause.
        let mut k = Keyer::new(pausing(IambicB, 3.0 * U));
        assert_eq!(run_with(&mut k, &events), run(IambicB, &events));
    }

    #[test]
    fn a_remembered_tap_is_sent_with_no_pause() {
        let mut k = Keyer::new(pausing(IambicB, 3.0 * U));
        let (code, starts) = run_with(
            &mut k,
            &[
                (Dit, true, 0.0),
                (Dit, false, 0.2),
                (Dit, true, 0.5),
                (Dit, false, 2.5),
            ],
        );
        assert_eq!(code, "..");
        assert_eq!(starts, [0.0, 2.0]);
    }

    #[test]
    fn a_second_press_is_sent_with_no_pause_whatever_the_memory() {
        // Iambic B, unit 60, pause 120: dit down at 0, up at 30, down at
        // 90, up at 400. The second press is sent at 120, memory or not;
        // only the repeat of that second press, held on, pauses.
        for (dit_memory, dah_memory) in [(false, false), (false, true), (true, false), (true, true)]
        {
            let mut k = Keyer::new(KeyerOptions {
                repeat_pause_ms: 120.0,
                ..with_memory(IambicB, dit_memory, dah_memory)
            });
            let (code, starts) = run_with(
                &mut k,
                &[
                    (Dit, true, 0.0),
                    (Dit, false, 30.0 / U),
                    (Dit, true, 90.0 / U),
                    (Dit, false, 400.0 / U),
                ],
            );
            assert_eq!(code, "...", "{dit_memory} {dah_memory}");
            assert!(
                close(&starts, &[0.0, 2.0, 6.0]),
                "{dit_memory} {dah_memory} {starts:?}"
            );
            // A dah pressed again in its gap the same.
            let mut k = Keyer::new(KeyerOptions {
                repeat_pause_ms: 120.0,
                ..with_memory(IambicB, dit_memory, dah_memory)
            });
            let (code, starts) = run_with(
                &mut k,
                &[
                    (Dah, true, 0.0),
                    (Dah, false, 0.5),
                    (Dah, true, 3.5),
                    (Dah, false, 7.5),
                ],
            );
            assert_eq!(code, "--", "{dit_memory} {dah_memory}");
            assert!(
                close(&starts, &[0.0, 4.0]),
                "{dit_memory} {dah_memory} {starts:?}"
            );
        }
    }

    #[test]
    fn a_reset_or_a_change_of_type_during_a_pause_leaves_no_pause() {
        // Reset during the pause: nothing more is sent, and the next hold
        // pauses again.
        let mut k = Keyer::new(pausing(IambicB, 2.0 * U));
        k.input(Dit, true, 0.0);
        k.advance(3.0 * U);
        assert_eq!(k.next_deadline(), Some(4.0 * U));
        k.reset(3.0 * U);
        assert_eq!(k.next_deadline(), None);
        let decoder_at_reset = k.decoder_clock_ms();
        k.advance(10.0 * U);
        // Decoder time goes on from where it stood, at the caller's pace.
        assert!(close(
            &[k.decoder_clock_ms()],
            &[decoder_at_reset + 7.0 * U]
        ));
        k.take_edges();
        let tones = tones_of(&mut k, &[(Dit, true, 20.0), (Dit, false, 25.5)]);
        let starts: Vec<f64> = tones.iter().map(|t| t.0).collect();
        assert_eq!(starts, [20.0, 24.0]);
        // A change of type during the pause: the same.
        for mode in [IambicA, Ultimatic, SingleLever] {
            let mut k = Keyer::new(pausing(IambicB, 2.0 * U));
            k.input(Dit, true, 0.0);
            k.advance(3.0 * U);
            k.set_options(pausing(mode, 2.0 * U));
            assert_eq!(k.next_deadline(), None, "{mode:?}");
            k.take_edges();
            let tones = tones_of(&mut k, &[(Dit, true, 20.0), (Dit, false, 25.5)]);
            let starts: Vec<f64> = tones.iter().map(|t| t.0).collect();
            assert_eq!(starts, [20.0, 24.0], "{mode:?}");
        }
    }

    #[test]
    fn single_lever_let_go_during_a_pause_sends_the_other_paddle_at_once() {
        // Dit owns the lever and pauses from 2 to 4; dah is pressed at 3
        // (ignored while dit owns the lever), dit let go at 3.5: the dah
        // starts at 3.5. Its repeat at 7.5 has no pause: one pause in a
        // hold, and the dit paddle's pause began this one.
        let mut k = Keyer::new(pausing(SingleLever, 2.0 * U));
        let (code, starts) = run_with(
            &mut k,
            &[
                (Dit, true, 0.0),
                (Dah, true, 3.0),
                (Dit, false, 3.5),
                (Dah, false, 11.0),
            ],
        );
        assert_eq!(code, ".--");
        assert!(close(&starts, &[0.0, 3.5, 7.5]), "{starts:?}");
        // With the other paddle up, letting go sends nothing.
        let mut k = Keyer::new(pausing(SingleLever, 2.0 * U));
        let (code, _) = run_with(&mut k, &[(Dit, true, 0.0), (Dit, false, 3.5)]);
        assert_eq!(code, ".");
    }

    #[test]
    fn a_straight_keys_decoder_times_after_a_pause_leave_the_pause_out() {
        // Dit held from 0, pausing from 2 to 4 (decoder time stands at 2).
        // The straight key goes down at 3, which ends the pause; its edges
        // keep the caller's spacing, less the one unit spent pausing.
        let mut k = Keyer::new(pausing(IambicB, 2.0 * U));
        k.input(Dit, true, 0.0);
        k.input(Straight, true, 3.0 * U);
        k.input(Dit, false, 5.0 * U);
        k.input(Straight, false, 6.0 * U);
        k.advance(10.0 * U);
        let edges = k.take_edges();
        let tones: Vec<_> = edges
            .iter()
            .map(|e| (e.on, e.at_ms / U, e.decode_ms / U, e.made))
            .collect();
        assert_eq!(
            tones,
            [
                (true, 0.0, 0.0, ToneMade::Keyer),
                (false, 1.0, 1.0, ToneMade::Keyer),
                (true, 3.0, 2.0, ToneMade::StraightKey),
                (false, 6.0, 5.0, ToneMade::StraightKey),
            ]
        );
        assert!(close(&[k.decoder_clock_ms()], &[9.0 * U]));
    }

    #[test]
    fn a_bugs_dits_are_even_with_a_pause_set() {
        let mut k = Keyer::new(pausing(Bug, 3.0 * U));
        let (_, starts) = run_with(&mut k, &[(Dit, true, 0.0), (Dit, false, 5.5)]);
        assert_eq!(starts, [0.0, 2.0, 4.0]);
        // A straight key the same as ever.
        let mut k = Keyer::new(pausing(KeyerMode::Straight, 3.0 * U));
        let tones = tones_of(&mut k, &[(Dit, true, 0.0), (Dit, false, 5.5)]);
        assert_eq!(tones, [(0.0, 5.5)]);
    }

    #[test]
    fn ultimatic_and_single_lever_pause_too() {
        for mode in [Ultimatic, SingleLever] {
            let mut k = Keyer::new(pausing(mode, 2.0 * U));
            let (_, starts) = run_with(&mut k, &[(Dit, true, 0.0), (Dit, false, 7.5)]);
            assert_eq!(starts, [0.0, 4.0, 6.0], "{mode:?}");
        }
    }

    #[test]
    fn each_new_hold_pauses_once() {
        let mut k = Keyer::new(pausing(IambicB, 2.0 * U));
        let (_, starts) = run_with(
            &mut k,
            &[
                (Dit, true, 0.0),
                (Dit, false, 4.5),
                (Dit, true, 10.0),
                (Dit, false, 15.5),
            ],
        );
        assert_eq!(starts, [0.0, 4.0, 10.0, 14.0]);
    }

    #[test]
    fn the_wake_up_time_includes_the_pause() {
        let mut k = Keyer::new(pausing(IambicB, 2.0 * U));
        k.input(Dit, true, 0.0);
        assert_eq!(k.next_deadline(), Some(U));
        k.advance(U);
        assert_eq!(k.next_deadline(), Some(2.0 * U));
        k.advance(2.0 * U);
        assert_eq!(k.next_deadline(), Some(4.0 * U));
        assert!(!k.tone());
        k.advance(4.0 * U);
        assert!(k.tone());
        assert_eq!(k.next_deadline(), Some(5.0 * U));
    }

    #[test]
    fn edges_and_decoder_time_never_go_back_with_a_pause_and_a_long_dah() {
        for mode in [IambicA, IambicB, Ultimatic, SingleLever, Bug] {
            for dah_units in [2.5, 4.0] {
                let mut k = Keyer::new(KeyerOptions {
                    dah_units,
                    ..pausing(mode, 150.0)
                });
                let mut clock = f64::NEG_INFINITY;
                let events = [
                    (Dit, true, 10.0),
                    (Dah, true, 300.0),
                    (Straight, true, 320.0),
                    (Dit, false, 500.0),
                    (Straight, false, 560.0),
                    (Dah, false, 900.0),
                    (Dah, true, 1000.0),
                    (Dah, false, 1500.0),
                    (Dit, true, 1510.0),
                    (Dit, false, 1700.0),
                ];
                for (i, d, t) in events {
                    k.input(i, d, t);
                    assert!(k.decoder_clock_ms() >= clock, "{mode:?}");
                    clock = k.decoder_clock_ms();
                    if let Some(t) = k.next_deadline() {
                        assert!(t.is_finite());
                    }
                }
                k.advance(5000.0);
                let edges = k.take_edges();
                assert!(
                    edges.windows(2).all(|w| w[1].at_ms >= w[0].at_ms),
                    "{mode:?}"
                );
                assert!(
                    edges.windows(2).all(|w| w[1].decode_ms >= w[0].decode_ms),
                    "{mode:?}"
                );
                assert!(edges.windows(2).all(|w| w[1].on != w[0].on), "{mode:?}");
                assert!(k.decoder_clock_ms() >= clock, "{mode:?}");
            }
        }
    }

    #[test]
    fn the_repeat_pause_is_kept_in_range() {
        let pause = |ms: f64| {
            KeyerOptions {
                repeat_pause_ms: ms,
                ..KeyerOptions::default()
            }
            .checked()
            .repeat_pause_ms
        };
        assert_eq!(pause(-5.0), 0.0);
        assert_eq!(pause(1000.0), 300.0);
        assert_eq!(pause(150.0), 150.0);
        assert_eq!(pause(f64::NAN), 0.0);
        assert_eq!(KeyerOptions::default().repeat_pause_ms, 0.0);
    }

    // The types.

    #[test]
    fn ultimatic_sends_the_contact_pressed_last() {
        let (code, starts) = run(
            Ultimatic,
            &[
                (Dit, true, 0.0),
                (Dah, true, 0.5),
                (Dit, false, 9.5),
                (Dah, false, 9.5),
            ],
        );
        assert_eq!(code, ".--");
        assert_eq!(starts, [0.0, 2.0, 6.0]);
    }

    #[test]
    fn ultimatic_goes_back_to_the_first_contact() {
        let (code, starts) = run(
            Ultimatic,
            &[
                (Dit, true, 0.0),
                (Dah, true, 0.5),
                (Dah, false, 6.5),
                (Dit, false, 10.5),
            ],
        );
        assert_eq!(code, ".--.");
        assert_eq!(starts, [0.0, 2.0, 6.0, 10.0]);
    }

    #[test]
    fn ultimatic_memory_keeps_taps_in_order() {
        let events = [
            (Dit, true, 0.0),
            (Dit, false, 0.2),
            (Dit, true, 0.4),
            (Dit, false, 0.5),
            (Dah, true, 0.6),
            (Dah, false, 0.7),
        ];
        let (code, starts) = run(Ultimatic, &events);
        assert_eq!(code, "..-");
        assert_eq!(starts, [0.0, 2.0, 4.0]);
        assert_eq!(run(IambicA, &events).0, ".-.");
    }

    #[test]
    fn single_lever_heeds_the_contact_closed_first() {
        let (code, starts) = run(
            SingleLever,
            &[
                (Dit, true, 0.0),
                (Dah, true, 0.5),
                (Dit, false, 5.5),
                (Dah, false, 5.5),
            ],
        );
        assert_eq!(code, "...");
        assert_eq!(starts, [0.0, 2.0, 4.0]);
    }

    #[test]
    fn single_lever_passes_to_the_other_contact() {
        let (code, starts) = run(
            SingleLever,
            &[
                (Dit, true, 0.0),
                (Dah, true, 0.5),
                (Dit, false, 2.5),
                (Dah, false, 6.5),
            ],
        );
        assert_eq!(code, "..-");
        assert_eq!(starts, [0.0, 2.0, 4.0]);
    }

    #[test]
    fn single_lever_remembers_a_tap_made_after_the_lever_is_let_go() {
        let events = [
            (Dit, true, 0.0),
            (Dit, false, 0.3),
            (Dah, true, 0.5),
            (Dah, false, 0.6),
        ];
        assert_eq!(run(SingleLever, &events).0, ".-");
        for (dit_memory, dah_memory, want) in
            [(false, false, "."), (true, false, "."), (false, true, ".-")]
        {
            let mut k = Keyer::new(with_memory(SingleLever, dit_memory, dah_memory));
            assert_eq!(
                run_with(&mut k, &events).0,
                want,
                "dit memory {dit_memory}, dah memory {dah_memory}"
            );
        }
    }

    #[test]
    fn bug_times_dits_and_keys_dahs_by_hand() {
        let tones = tones_of(
            &mut keyer(Bug),
            &[
                (Dit, true, 0.0),
                (Dit, false, 4.5),
                (Dah, true, 10.0),
                (Dah, false, 12.5),
            ],
        );
        assert_eq!(tones, [(0.0, 1.0), (2.0, 3.0), (4.0, 5.0), (10.0, 12.5)]);
    }

    #[test]
    fn bug_dits_go_on_while_the_dit_contact_is_closed() {
        let tones = tones_of(
            &mut keyer(Bug),
            &[
                (Dit, true, 0.0),
                (Dah, true, 2.5),
                (Dit, false, 5.5),
                (Dah, false, 7.0),
            ],
        );
        assert_eq!(tones, [(0.0, 1.0), (2.0, 3.0), (4.0, 5.0), (6.0, 7.0)]);
    }

    #[test]
    fn a_manual_tap_during_an_element_sends_nothing() {
        let tones = tones_of(
            &mut keyer(Bug),
            &[
                (Dit, true, 0.0),
                (Dah, true, 0.2),
                (Dah, false, 0.6),
                (Dit, false, 0.8),
            ],
        );
        assert_eq!(tones, [(0.0, 1.0)]);
    }

    #[test]
    fn bug_dits_resume_one_space_after_the_dah() {
        let tones = tones_of(
            &mut keyer(Bug),
            &[
                (Dah, true, 0.0),
                (Dit, true, 2.0),
                (Dah, false, 3.0),
                (Dit, false, 4.5),
            ],
        );
        assert_eq!(tones, [(0.0, 3.0), (4.0, 5.0)]);
    }

    #[test]
    fn bug_memory_is_the_dit_contact_only() {
        let tones = tones_of(
            &mut keyer(Bug),
            &[
                (Dit, true, 0.0),
                (Dit, false, 0.2),
                (Dit, true, 0.5),
                (Dit, false, 0.7),
                (Dah, true, 0.8),
                (Dah, false, 0.9),
            ],
        );
        assert_eq!(tones, [(0.0, 1.0), (2.0, 3.0)]);
    }

    #[test]
    fn a_bug_uses_dit_memory_only() {
        let events = [
            (Dit, true, 0.0),
            (Dit, false, 0.2),
            (Dit, true, 0.5),
            (Dit, false, 0.7),
            (Dah, true, 0.8),
            (Dah, false, 0.9),
        ];
        // Dah memory does nothing on a bug: the dah tap is lost either
        // way, and the remembered dit comes from dit memory alone.
        for (dit_memory, dah_memory, want) in [
            (true, true, vec![(0.0, 1.0), (2.0, 3.0)]),
            (true, false, vec![(0.0, 1.0), (2.0, 3.0)]),
            (false, true, vec![(0.0, 1.0)]),
            (false, false, vec![(0.0, 1.0)]),
        ] {
            let mut k = Keyer::new(with_memory(Bug, dit_memory, dah_memory));
            assert_eq!(
                tones_of(&mut k, &events),
                want,
                "dit memory {dit_memory}, dah memory {dah_memory}"
            );
        }
    }

    #[test]
    fn a_paddle_wins_over_a_straight_contact_at_a_decision() {
        let tones = tones_of(
            &mut keyer(IambicB),
            &[
                (Dit, true, 0.0),
                (Straight, true, 0.5),
                (Dit, false, 3.0),
                (Straight, false, 6.0),
            ],
        );
        assert_eq!(tones, [(0.0, 1.0), (2.0, 3.0), (4.0, 6.0)]);
    }

    #[test]
    fn a_paddle_held_under_a_straight_tone_is_sent_after_it() {
        let tones = tones_of(
            &mut keyer(IambicB),
            &[
                (Straight, true, 0.0),
                (Dit, true, 1.0),
                (Straight, false, 3.0),
                (Dit, false, 4.5),
            ],
        );
        assert_eq!(tones, [(0.0, 3.0), (4.0, 5.0)]);
    }

    #[test]
    fn iambic_after_a_bare_space_starts_with_the_contact_pressed_first() {
        let tones = tones_of(
            &mut keyer(IambicA),
            &[
                (Straight, true, 0.0),
                (Dah, true, 1.0),
                (Dit, true, 2.0),
                (Straight, false, 3.0),
                (Dah, false, 5.0),
                (Dit, false, 5.0),
            ],
        );
        assert_eq!(tones, [(0.0, 3.0), (4.0, 7.0)]);
    }

    #[test]
    fn memory_off_still_sees_a_held_contact() {
        for mode in [IambicA, IambicB, Ultimatic, SingleLever, Bug] {
            for (dit_memory, dah_memory) in [(false, false), (false, true), (true, false)] {
                let mut k = Keyer::new(with_memory(mode, dit_memory, dah_memory));
                let tones = tones_of(&mut k, &[(Dit, true, 0.0), (Dit, false, 2.5)]);
                assert_eq!(tones, [(0.0, 1.0), (2.0, 3.0)], "{mode:?}");
                let mut k = Keyer::new(with_memory(mode, dit_memory, dah_memory));
                let tones = tones_of(&mut k, &[(Dah, true, 0.0), (Dah, false, 4.5)]);
                let want = if mode == Bug {
                    vec![(0.0, 4.5)]
                } else {
                    vec![(0.0, 3.0), (4.0, 7.0)]
                };
                assert_eq!(tones, want, "{mode:?}");
            }
        }
    }

    // Contact times.

    #[test]
    fn a_hand_keyed_tone_is_measured_from_the_times_given() {
        let mut k = keyer(KeyerMode::Straight);
        k.advance(100.0);
        k.input(Dit, true, 90.0);
        k.advance(290.0);
        k.input(Dit, false, 270.0);
        let edges = k.take_edges();
        let got: Vec<(f64, f64)> = edges.iter().map(|e| (e.at_ms, e.decode_ms)).collect();
        assert_eq!(got, [(100.0, 90.0), (290.0, 270.0)]);
    }

    #[test]
    fn hand_keyed_decoder_times_never_go_backward() {
        let mut k = keyer(KeyerMode::Straight);
        k.advance(100.0);
        k.input(Straight, true, 95.0);
        k.input(Straight, false, 80.0);
        let edges = k.take_edges();
        assert_eq!(edges[1].decode_ms, edges[0].decode_ms);
        assert_eq!(edges[0].decode_ms, 95.0);
    }

    #[test]
    fn an_early_time_does_not_move_a_timed_element() {
        let mut k = keyer(IambicB);
        k.advance(100.0);
        k.input(Dah, true, 90.0);
        k.input(Dah, false, 95.0);
        k.advance(1000.0);
        let edges = k.take_edges();
        assert_eq!((edges[0].at_ms, edges[0].decode_ms), (100.0, 100.0));
        assert_eq!(
            (edges[1].at_ms, edges[1].decode_ms),
            (100.0 + 3.0 * U, 100.0 + 3.0 * U)
        );
    }

    // Taps.

    /// Taps `elements` (dots and dashes) on `k`, the first at `at` units
    /// and each next one millisecond later; gives what each tap returned.
    fn tap_all(k: &mut Keyer, elements: &str, at: f64) -> Vec<bool> {
        elements
            .chars()
            .enumerate()
            .map(|(i, c)| {
                let e = if c == '-' { Element::Dah } else { Element::Dit };
                k.tap(e, at * U + i as f64)
            })
            .collect()
    }

    #[test]
    fn ten_taps_inside_one_dit_send_eight_and_count_two_dropped() {
        let mut k = keyer(IambicB);
        let taken = tap_all(&mut k, "..........", 0.0);
        assert_eq!(
            taken,
            [true, true, true, true, true, true, true, true, false, false]
        );
        assert_eq!(k.taps_pending(), MAX_TAPS);
        assert_eq!(k.taps_dropped(), 2);
        let (code, starts) = run_with(&mut k, &[]);
        assert_eq!(code, "........");
        assert_eq!(starts, [0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0]);
        // Nothing sounds after the queue is empty.
        assert!(!k.tone());
        assert_eq!(k.taps_pending(), 0);
        assert_eq!(k.next_deadline(), None);
        k.advance(5000.0 * U);
        assert!(k.take_edges().is_empty());
        // The count is read, then taken and cleared.
        assert_eq!(k.take_taps_dropped(), 2);
        assert_eq!(k.taps_dropped(), 0);
    }

    #[test]
    fn the_hh_prosign_fits_the_tap_queue() {
        let mut k = keyer(IambicB);
        assert!(tap_all(&mut k, "........", 0.0).iter().all(|t| *t));
        assert_eq!(k.taps_dropped(), 0);
        assert_eq!(run_with(&mut k, &[]).0, "........");
        // The queue frees as elements end: a ninth tap after the first
        // dit's space is taken.
        let mut k = keyer(IambicB);
        tap_all(&mut k, "........", 0.0);
        assert!(k.tap(Element::Dah, 2.0 * U));
        assert_eq!(run_with(&mut k, &[]).0, "........-");
    }

    #[test]
    fn taps_are_sent_in_the_order_tapped() {
        let (code, starts) = run_with(&mut keyer(IambicB), &[]);
        assert!(code.is_empty() && starts.is_empty());
        let mut k = keyer(IambicB);
        tap_all(&mut k, "-.-.", 0.0);
        let (code, starts) = run_with(&mut k, &[]);
        assert_eq!(code, "-.-.");
        assert_eq!(starts, [0.0, 4.0, 6.0, 10.0]);
        // Two dits then a dah, where iambic memory would alternate.
        let mut k = keyer(IambicB);
        tap_all(&mut k, "..-", 0.0);
        assert_eq!(run_with(&mut k, &[]).0, "..-");
    }

    #[test]
    fn taps_keep_the_dah_length_and_the_weighting() {
        let mut k = Keyer::new(KeyerOptions {
            dah_units: 4.0,
            weight: 60,
            ..opts(IambicB)
        });
        tap_all(&mut k, "-.", 0.0);
        let tones = tones_of(&mut k, &[]);
        // Weighting adds 0.2 units to each tone; the dah sounds 4 units;
        // each element is followed by one unit less the weighting.
        let want = [(0.0, 4.2), (5.0, 6.2)];
        assert_eq!(tones.len(), want.len());
        for (got, want) in tones.iter().zip(want) {
            assert!(
                (got.0 - want.0).abs() < 1e-9 && (got.1 - want.1).abs() < 1e-9,
                "{tones:?}"
            );
        }
    }

    #[test]
    fn taps_pass_by_the_type_the_memories_and_the_repeat_pause() {
        for mode in [
            IambicA,
            IambicB,
            Ultimatic,
            SingleLever,
            Bug,
            KeyerMode::Straight,
        ] {
            let mut k = Keyer::new(KeyerOptions {
                dit_memory: false,
                dah_memory: false,
                ..pausing(mode, 300.0)
            });
            tap_all(&mut k, "...-", 0.0);
            let (code, starts) = run_with(&mut k, &[]);
            assert_eq!(code, "...-", "{mode:?}");
            assert_eq!(starts, [0.0, 2.0, 4.0, 6.0], "{mode:?}");
        }
    }

    #[test]
    fn a_tap_waits_behind_a_held_element_and_comes_before_the_hold_goes_on() {
        // The dah contact held from 0 to 9 units, two dits tapped during
        // the first dah: the dah, the two tapped dits, then the held dah.
        let mut k = keyer(IambicB);
        k.input(Dah, true, 0.0);
        tap_all(&mut k, "..", 0.1);
        k.input(Dah, false, 9.0 * U);
        let (code, starts) = run_with(&mut k, &[]);
        assert_eq!(code, "-..-");
        assert_eq!(starts, [0.0, 4.0, 6.0, 8.0]);
    }

    #[test]
    fn a_tap_does_not_touch_a_remembered_element() {
        // A dit tapped and a dit contact tapped during a dah: the tapped
        // dit is sent, and the dit memory still sends its own.
        let mut k = keyer(IambicB);
        k.input(Dah, true, 0.0);
        k.input(Dah, false, 0.1 * U);
        k.input(Dit, true, 0.5 * U);
        k.input(Dit, false, 0.6 * U);
        tap_all(&mut k, ".", 0.7);
        let (code, starts) = run_with(&mut k, &[]);
        assert_eq!(code, "-..");
        assert_eq!(starts, [0.0, 4.0, 6.0]);
    }

    #[test]
    fn a_tap_waits_behind_a_hand_keyed_tone() {
        let mut k = keyer(IambicB);
        k.input(Straight, true, 0.0);
        tap_all(&mut k, ".", 0.5);
        k.input(Straight, false, 3.0 * U);
        assert_eq!(tones_of(&mut k, &[]), [(0.0, 3.0), (4.0, 5.0)]);
    }

    #[test]
    fn a_tap_ends_a_repeat_pause_and_starts_at_once() {
        // A held dit pauses 5 units after its first dit; a dah tapped
        // in the pause starts then, and the held dit follows it.
        let mut k = Keyer::new(pausing(IambicB, 300.0));
        k.input(Dit, true, 0.0);
        k.advance(3.0 * U);
        assert!(k.tap(Element::Dah, 3.0 * U));
        k.input(Dit, false, 7.5 * U);
        let (code, starts) = run_with(&mut k, &[]);
        assert_eq!(code, ".-.");
        assert_eq!(starts, [0.0, 3.0, 7.0]);
    }

    #[test]
    fn a_flush_or_a_reset_mid_element_leaves_no_tone_on() {
        for reset in [false, true] {
            let mut k = keyer(IambicB);
            tap_all(&mut k, "-..", 0.0);
            k.advance(1.5 * U);
            assert!(k.tone());
            if reset {
                k.reset(1.5 * U);
            } else {
                k.flush_taps(1.5 * U);
            }
            assert!(!k.tone(), "reset {reset}");
            assert_eq!(k.taps_pending(), 0, "reset {reset}");
            let edges = k.take_edges();
            assert_eq!(edges.len(), 2, "reset {reset}");
            assert!(!edges[1].on && edges[1].at_ms == 1.5 * U, "reset {reset}");
            k.advance(1000.0 * U);
            assert!(k.take_edges().is_empty(), "reset {reset}");
            assert_eq!(k.next_deadline(), None, "reset {reset}");
        }
    }

    #[test]
    fn a_flush_leaves_a_held_contact_alone() {
        // The dit contact held, a dah tapped and flushed before it was
        // sent: the held dits go on as if nothing was tapped.
        let mut k = keyer(IambicB);
        k.input(Dit, true, 0.0);
        tap_all(&mut k, "-", 0.5);
        k.flush_taps(0.7 * U);
        k.input(Dit, false, 2.5 * U);
        let (code, starts) = run_with(&mut k, &[]);
        assert_eq!(code, "..");
        assert_eq!(starts, [0.0, 2.0]);
        // A tapped element cut while the dit is held: one element space,
        // then the held dits.
        let mut k = keyer(IambicB);
        tap_all(&mut k, "-", 0.0);
        k.input(Dit, true, 1.0 * U);
        k.flush_taps(2.0 * U);
        k.input(Dit, false, 3.5 * U);
        assert_eq!(tones_of(&mut k, &[]), [(0.0, 2.0), (3.0, 4.0)]);
    }

    #[test]
    fn a_change_of_options_or_type_empties_the_tap_queue() {
        let changes = [
            KeyerOptions {
                weight: 60,
                ..opts(IambicB)
            },
            KeyerOptions {
                unit_ms: 2.0 * U,
                ..opts(IambicB)
            },
            opts(IambicA),
        ];
        for change in changes {
            let mut k = keyer(IambicB);
            tap_all(&mut k, "---", 0.0);
            k.advance(1.0 * U);
            k.set_options(change);
            assert!(!k.tone(), "{change:?}");
            assert_eq!(k.taps_pending(), 0, "{change:?}");
            assert_eq!(tones_of(&mut k, &[]), [(0.0, 1.0)], "{change:?}");
        }
        // The same options again change nothing.
        let mut k = keyer(IambicB);
        tap_all(&mut k, "---", 0.0);
        k.advance(1.0 * U);
        k.set_options(opts(IambicB));
        assert_eq!(k.taps_pending(), 3);
        assert_eq!(run_with(&mut k, &[]).0, "---");
    }

    #[test]
    fn hold_keying_with_no_taps_counts_nothing() {
        let mut k = keyer(IambicB);
        let (code, _) = run_with(&mut k, &[(Dit, true, 0.0), (Dit, false, 5.5)]);
        assert_eq!(code, "...");
        assert_eq!(k.taps_pending(), 0);
        assert_eq!(k.taps_dropped(), 0);
    }
}
