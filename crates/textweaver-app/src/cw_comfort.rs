//! The Morse key comfort check (beta 7, the tree and keying spec's D11,
//! as K7 rules it): a command of its own, "Morse key comfort check", that
//! asks for ten dits and then ten dahs (a straight key: ten short and ten
//! long presses), measures the hand, and offers settings that fit it.
//!
//! - **Keying on.** It runs with keying on and the keyer as set; keying is
//!   turned on for it when it was off, and put back as it was on every way
//!   out. Nothing keyed while it measures reaches the document or acts as
//!   a command ([`App::cw_before_router`] drops it).
//! - **Raw times.** The contact changes are recorded before the contact
//!   filter, at the place the filter sits (K4, K7), with the start of each
//!   tone the keyer sends, and only while the check measures. Nothing is
//!   kept afterwards but the findings.
//! - **A list both frontends show.** While it measures, the list says the
//!   step, the presses so far, a row to move on and a row to leave. The
//!   count is said at five presses only (a Control key press can cut
//!   speech short, so nothing depends on hearing it); ten presses and a
//!   pause move on by themselves.
//! - **Findings that stay.** At the end the list holds what was measured,
//!   in words with units, then each suggestion as a row that says its
//!   value and the value now; Enter on a row sets it, through the
//!   settings, so with settings per key on it goes to the key in use.
//!   "Apply all" says what it will change. Nothing changes until a row is
//!   chosen. Too few presses, or presses too uneven to read, give a plain
//!   answer and no suggestion. Escape always leaves.
//!
//! The measuring is pure functions over lists of times ([`presses`],
//! [`read_step`], [`measure`], [`findings`], [`offers`]), tested here; the
//! list's words and rows are tested in `tests/it/cw_comfort.rs`.

use std::time::Instant;

use serde_json::Value;
use textweaver_cw::Input;
use textweaver_lexicon::args;
use textweaver_store::{
    CW_CONTACT_FILTER_MS, CW_DAH_RANGE, CW_MAX_KEYING_WPM, CW_MIN_WPM, CW_REPEAT_PAUSE_MS, CwKeyer,
};

use crate::app::{App, ListKind};
use crate::command::Effect;
use crate::cw_keying::ToKeyer;
use crate::cw_source::{QuietStart, lock};

/// An opening and closing again within this time is a bounce of one
/// press, not two presses (D11).
pub(crate) const BOUNCE_MS: f64 = 30.0;
/// The presses each step asks for.
pub(crate) const STEP_PRESSES: usize = 10;
/// Fewer complete presses in a step than this: not enough to measure.
pub(crate) const MIN_PRESSES: usize = 5;
/// Hand-keyed presses whose middle half spreads wider than this share of
/// the typical press are too uneven to read.
pub(crate) const UNEVEN: f64 = 0.6;
/// Keyer-made presses have a readable center when at least half of them
/// lie within this ratio of the shortest among them; the rest may be the
/// overlong presses the check looks for.
pub(crate) const CENTER_RATIO: f64 = 1.6;
/// A typical press shorter than this, in milliseconds, is a key that sends
/// press and release together (many page turners do).
pub(crate) const INSTANT_MS: f64 = 5.0;
/// This many presses or more that sent two elements are worth a cure.
pub(crate) const OVERRUN_OFFER: usize = 2;
/// How long the contact stays open after the tenth press before the check
/// moves on, at the least, in milliseconds (three units when longer).
const SETTLE_MS: f64 = 400.0;
/// The count said aloud, once a step.
const SAID_AT: usize = 5;

/// One contact change as it came, before the filter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RawContact {
    pub(crate) input: Input,
    pub(crate) down: bool,
    pub(crate) at_ms: f64,
}

/// What the check records while it measures (K7), on the keying clock.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RawRecord {
    /// Every contact change, before the contact filter.
    pub(crate) contacts: Vec<RawContact>,
    /// When each tone the keyer sent began.
    pub(crate) tone_starts: Vec<f64>,
}

impl RawRecord {
    /// A contact change, as a source gave it.
    pub(crate) fn contact(&mut self, input: Input, down: bool, at_ms: f64) {
        self.contacts.push(RawContact { input, down, at_ms });
    }
}

/// The kind of key the keyer setting makes, for the check's words and
/// sums.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyKind {
    /// Iambic, Ultimatic or single lever: both sides repeat.
    Paddles,
    /// A bug: the dit side repeats, the dah side is keyed by hand.
    Bug,
    /// A straight key: every element by hand.
    Straight,
}

impl KeyKind {
    pub(crate) fn of(keyer: CwKeyer) -> Self {
        match keyer {
            CwKeyer::Straight => KeyKind::Straight,
            CwKeyer::Bug => KeyKind::Bug,
            CwKeyer::IambicB | CwKeyer::IambicA | CwKeyer::Ultimatic | CwKeyer::SingleLever => {
                KeyKind::Paddles
            }
        }
    }
}

/// The check's two steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Dits, or short presses.
    First,
    /// Dahs, or long presses.
    Second,
}

/// The contacts a step counts: the dit side, then the dah side; with a
/// straight key, any contact.
pub(crate) fn counted(kind: KeyKind, step: Step, input: Input) -> bool {
    match (kind, step) {
        (KeyKind::Straight, _) => true,
        (_, Step::First) => input == Input::Dit,
        (_, Step::Second) => input == Input::Dah,
    }
}

/// One press: when the contact closed, when it opened for good (`None`
/// while held), and the longest bounce seen in it, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Press {
    pub(crate) start: f64,
    pub(crate) end: Option<f64>,
    pub(crate) bounce: f64,
}

impl Press {
    /// How long it was held, once it ended.
    pub(crate) fn held(&self) -> Option<f64> {
        self.end.map(|e| e - self.start)
    }
}

/// The presses in `contacts` that `wanted` counts, from `from_ms` up to
/// `to_ms`. A contact that opens and closes again within [`BOUNCE_MS`] is
/// one press that bounced; the bounce is the time from the first change
/// of the chatter to its last.
pub(crate) fn presses(
    contacts: &[RawContact],
    wanted: impl Fn(Input) -> bool,
    from_ms: f64,
    to_ms: f64,
) -> Vec<Press> {
    let mut out: Vec<Press> = Vec::new();
    let mut closed = false;
    let mut last_down = f64::NEG_INFINITY;
    let mut last_up = f64::NEG_INFINITY;
    // Where the chatter under way began.
    let mut chain: Option<f64> = None;
    for c in contacts
        .iter()
        .filter(|c| wanted(c.input) && c.at_ms >= from_ms && c.at_ms < to_ms)
    {
        let t = c.at_ms;
        if c.down {
            if closed {
                continue;
            }
            closed = true;
            let reclosed = out.last().is_some_and(|p| p.end.is_some()) && t - last_up <= BOUNCE_MS;
            if reclosed {
                // A short closing before the opening belongs to the chatter.
                let start = chain.unwrap_or(if last_up - last_down <= BOUNCE_MS {
                    last_down
                } else {
                    last_up
                });
                if let Some(p) = out.last_mut() {
                    p.end = None;
                    p.bounce = p.bounce.max(t - start);
                }
                chain = Some(start);
            } else {
                out.push(Press {
                    start: t,
                    end: None,
                    bounce: 0.0,
                });
                chain = None;
            }
            last_down = t;
        } else {
            if !closed {
                continue;
            }
            closed = false;
            if t - last_down > BOUNCE_MS {
                chain = None;
            }
            if let Some(p) = out.last_mut() {
                p.end = Some(t);
                if let Some(s) = chain {
                    p.bounce = p.bounce.max(t - s);
                }
            }
            last_up = t;
        }
    }
    out
}

/// How many tones began in each press: from its start to the next
/// press's start (the keyer may finish an element after the release).
pub(crate) fn elements(presses: &[Press], tone_starts: &[f64]) -> Vec<usize> {
    presses
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let until = presses.get(i + 1).map_or(f64::INFINITY, |n| n.start);
            tone_starts
                .iter()
                .filter(|&&t| t >= p.start && t < until)
                .count()
        })
        .collect()
}

/// What one step's presses say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Reading {
    /// Fewer than [`MIN_PRESSES`] complete presses (how many there were).
    TooFew(usize),
    /// Too uneven to read.
    Uneven,
    /// Read.
    Read(Measure),
}

/// A step's presses, measured, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Measure {
    pub(crate) shortest: f64,
    /// The typical press: of the readable center, for keyer-made presses.
    pub(crate) typical: f64,
    pub(crate) count: usize,
    /// Presses that sent two elements or more.
    pub(crate) overran: usize,
    /// How long the presses that sent two elements or more were held,
    /// typically.
    pub(crate) overrun_held: Option<f64>,
    /// The key sends press and release together.
    pub(crate) instant: bool,
}

impl Measure {
    /// Enough presses sent two elements to be worth a cure, and how long
    /// they were held.
    fn overrun_to_cure(&self) -> Option<f64> {
        self.overrun_held.filter(|_| self.overran >= OVERRUN_OFFER)
    }
}

/// The value at `q` (0 to 1) of sorted values, by nearest rank.
fn rank(sorted: &[f64], q: f64) -> f64 {
    let n = sorted.len();
    let i = ((q * n as f64).ceil() as usize).clamp(1, n) - 1;
    sorted[i]
}

/// The largest run of sorted values within [`CENTER_RATIO`] of its
/// shortest; the shortest such run when two are as large.
fn center(sorted: &[f64]) -> &[f64] {
    let mut best = &sorted[..0];
    for i in 0..sorted.len() {
        let top = sorted[i] * CENTER_RATIO;
        let j = sorted[i..].iter().take_while(|v| **v <= top).count();
        if j > best.len() {
            best = &sorted[i..i + j];
        }
    }
    best
}

/// One step read from its presses and the elements each sent. Presses
/// keyed by hand (`by_hand`: a straight key, a bug's dah) must be even to
/// be read, since their length is the finding. Presses the keyer turns
/// into elements need only a readable center: overlong presses beside it
/// are what the overrun count reports, never a reason to read nothing.
pub(crate) fn read_step(presses: &[Press], elements: &[usize], by_hand: bool) -> Reading {
    let done: Vec<(f64, usize)> = presses
        .iter()
        .zip(elements.iter().copied().chain(std::iter::repeat(0)))
        .filter_map(|(p, e)| p.held().map(|h| (h, e)))
        .collect();
    if done.len() < MIN_PRESSES {
        return Reading::TooFew(done.len());
    }
    let mut held: Vec<f64> = done.iter().map(|d| d.0).collect();
    held.sort_by(f64::total_cmp);
    let mut over: Vec<f64> = done.iter().filter(|d| d.1 >= 2).map(|d| d.0).collect();
    over.sort_by(f64::total_cmp);
    let mut m = Measure {
        shortest: held[0],
        typical: rank(&held, 0.5),
        count: done.len(),
        overran: over.len(),
        overrun_held: (!over.is_empty()).then(|| rank(&over, 0.5)),
        instant: false,
    };
    if m.typical < INSTANT_MS {
        m.instant = true;
        return Reading::Read(m);
    }
    if by_hand {
        if (rank(&held, 0.75) - rank(&held, 0.25)) / m.typical > UNEVEN {
            return Reading::Uneven;
        }
        return Reading::Read(m);
    }
    let mid = center(&held);
    if mid.len() * 2 < held.len() {
        return Reading::Uneven;
    }
    m.typical = rank(mid, 0.5);
    Reading::Read(m)
}

/// The keyer as it was set when the check measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KeyerNow {
    pub(crate) kind: KeyKind,
    /// The keying speed in effect, in words per minute.
    pub(crate) wpm: u16,
    /// A dah, in dits.
    pub(crate) dah: f64,
    /// The repeat pause, in milliseconds.
    pub(crate) pause_ms: u16,
    /// The contact filter, in milliseconds.
    pub(crate) filter_ms: u8,
}

impl KeyerNow {
    fn unit_ms(&self) -> f64 {
        1200.0 / f64::from(self.wpm.max(1))
    }
    /// The repeat pause, where the keyer uses one.
    fn pause(&self) -> f64 {
        if self.kind == KeyKind::Paddles {
            f64::from(self.pause_ms)
        } else {
            0.0
        }
    }
}

/// Both steps read, and the longest bounce in a step that read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Results {
    pub(crate) steps: [Reading; 2],
    pub(crate) bounce: f64,
    /// A step read, so there is a bounce to tell of.
    pub(crate) pressed: bool,
}

/// The step's presses are keyed by hand: their length is what the keyer
/// sends.
pub(crate) fn by_hand(kind: KeyKind, step: Step) -> bool {
    kind == KeyKind::Straight || (kind == KeyKind::Bug && step == Step::Second)
}

/// Measures a record: step one from `starts[0]` to `starts[1]`, step two
/// from `starts[1]` on. Bounce is taken only from a step that read, so a
/// step with too few presses suggests nothing.
pub(crate) fn measure(record: &RawRecord, kind: KeyKind, starts: [f64; 2]) -> Results {
    let mut bounce: f64 = 0.0;
    let mut pressed = false;
    let mut read = |step: Step, from: f64, to: f64| {
        let p = presses(&record.contacts, |i| counted(kind, step, i), from, to);
        // Only the tones of this step: the last press's run ends with it.
        let tones: Vec<f64> = record
            .tone_starts
            .iter()
            .copied()
            .filter(|t| *t >= from && *t < to)
            .collect();
        let e = elements(&p, &tones);
        let reading = read_step(&p, &e, by_hand(kind, step));
        if matches!(reading, Reading::Read(_)) {
            bounce = p.iter().fold(bounce, |b, p| b.max(p.bounce));
            pressed = true;
        }
        reading
    };
    let first = read(Step::First, starts[0], starts[1]);
    let second = read(Step::Second, starts[1], f64::INFINITY);
    Results {
        steps: [first, second],
        bounce,
        pressed,
    }
}

/// One line of what was measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Finding {
    TooFew(Step),
    Uneven(Step),
    /// The shortest and typical press, in whole milliseconds.
    Times {
        step: Step,
        shortest: u32,
        typical: u32,
    },
    /// One element for each press.
    OneEach(Step),
    /// `n` of `count` presses sent two elements or more.
    Overran {
        step: Step,
        n: usize,
        count: usize,
    },
    /// A hand-keyed dit, and the speed it makes.
    DitLength {
        ms: u32,
        wpm: u16,
    },
    /// A hand-keyed dah, in dits, to one decimal place.
    DahRatio(f64),
    /// The presses were instant: press and release came together.
    Instant(Step),
    /// After instant presses: the key works as paddles, not as a straight
    /// key.
    PaddlesOnly,
    Bounce(u32),
    NoBounce,
}

/// To one decimal place.
fn tenths(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// A speed in words per minute from a dit's length, within the keying
/// speeds.
fn wpm_of(dit_ms: f64) -> u16 {
    let w = (1200.0 / dit_ms).round();
    w.clamp(f64::from(CW_MIN_WPM), f64::from(CW_MAX_KEYING_WPM)) as u16
}

/// What was measured, line by line: each step, then the bounce.
pub(crate) fn findings(r: &Results, k: &KeyerNow) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut instant = false;
    for (i, reading) in r.steps.iter().enumerate() {
        let step = if i == 0 { Step::First } else { Step::Second };
        let m = match reading {
            Reading::TooFew(_) => {
                out.push(Finding::TooFew(step));
                continue;
            }
            Reading::Uneven => {
                out.push(Finding::Uneven(step));
                continue;
            }
            Reading::Read(m) => m,
        };
        let by_hand = by_hand(k.kind, step);
        if m.instant {
            instant = true;
            out.push(Finding::Instant(step));
            if by_hand {
                // A hand-keyed length of nothing: no length to tell of.
                continue;
            }
        } else {
            out.push(Finding::Times {
                step,
                shortest: m.shortest.round() as u32,
                typical: m.typical.round() as u32,
            });
        }
        if !by_hand {
            out.push(if m.overran == 0 {
                Finding::OneEach(step)
            } else {
                Finding::Overran {
                    step,
                    n: m.overran,
                    count: m.count,
                }
            });
        } else if step == Step::First {
            out.push(Finding::DitLength {
                ms: m.typical.round() as u32,
                wpm: wpm_of(m.typical),
            });
        } else {
            let dit = match (k.kind, r.steps[0]) {
                (KeyKind::Straight, Reading::Read(d)) if !d.instant => Some(d.typical),
                (KeyKind::Straight, _) => None,
                _ => Some(k.unit_ms()),
            };
            if let Some(d) = dit.filter(|d| *d > 0.0) {
                out.push(Finding::DahRatio(tenths(m.typical / d)));
            }
        }
    }
    if instant {
        out.push(Finding::PaddlesOnly);
    }
    if r.pressed {
        out.push(if r.bounce > 0.0 {
            Finding::Bounce(r.bounce.ceil() as u32)
        } else {
            Finding::NoBounce
        });
    }
    out
}

/// A setting the check suggests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Offer {
    /// A keying speed, in words per minute.
    Speed(u16),
    /// A repeat pause, in milliseconds.
    Pause(u16),
    /// A dah length, in dits.
    Dah(f64),
    /// A contact filter, in milliseconds.
    Filter(u8),
    /// Tap keying for the named dah key (true) or dit key (false), for a
    /// keyboard key found to send press and release together
    /// (crate::cw_tap, R7). Never part of "Apply all".
    Tap(bool),
}

impl Offer {
    /// The setting it sets, and the value.
    pub(crate) fn setting(self) -> (&'static str, Value) {
        match self {
            Offer::Speed(w) => ("speech.cw.keying_wpm", Value::from(w)),
            Offer::Pause(p) => ("speech.cw.repeat_pause_ms", Value::from(p)),
            Offer::Dah(d) => ("speech.cw.keyer_dah", Value::from(d)),
            Offer::Filter(f) => ("speech.cw.contact_filter_ms", Value::from(f)),
            Offer::Tap(false) => ("speech.cw.keys_dit_action", Value::from("tap")),
            Offer::Tap(true) => ("speech.cw.keys_dah_action", Value::from("tap")),
        }
    }
}

/// The largest whole number below `x`.
fn below(x: f64) -> f64 {
    (x - 1e-6).floor()
}

/// What the evidence supports (D11): a slower speed and, as the other
/// cures, a repeat pause or a longer dah where presses overran; a contact
/// filter where the contact bounced; a straight key's own speed. In that
/// order, each only when it differs from the setting in the way it
/// should.
pub(crate) fn offers(r: &Results, k: &KeyerNow) -> Vec<Offer> {
    let mut out = Vec::new();
    let unit = k.unit_ms();
    let pause = k.pause();
    let dah_units = k.dah;
    // The highest speed at which three presses in four would have sent
    // one element; the pause and the dah that would have done the same.
    let mut speed: Option<f64> = None;
    let mut pause_need: Option<f64> = None;
    let mut dah_need: Option<f64> = None;
    let keep = |slot: &mut Option<f64>, v: f64, low: bool| {
        *slot = Some(match *slot {
            Some(s) if low => s.min(v),
            Some(s) => s.max(v),
            None => v,
        });
    };
    // The overlong presses are the ones to cure: the cure is sized so a
    // press held as long as they typically were sends one element.
    if k.kind != KeyKind::Straight {
        if let Reading::Read(m) = r.steps[0]
            && let Some(long) = m.overrun_to_cure()
        {
            // A second dit starts two units (and the pause) after the
            // first began. (Weighting moves where a tone ends, never where
            // the next begins.)
            let room = long - pause;
            if room > 0.0 {
                keep(&mut speed, 2400.0 / room, true);
            }
            if k.kind == KeyKind::Paddles {
                keep(&mut pause_need, long - 2.0 * unit, false);
            }
        }
        if k.kind == KeyKind::Paddles
            && let Reading::Read(m) = r.steps[1]
            && let Some(long) = m.overrun_to_cure()
        {
            let room = long - pause;
            if room > 0.0 {
                keep(&mut speed, 1200.0 * (dah_units + 1.0) / room, true);
            }
            keep(&mut pause_need, long - (dah_units + 1.0) * unit, false);
            keep(&mut dah_need, (long - pause) / unit - 1.0, false);
        }
    } else if let Reading::Read(m) = r.steps[0]
        && !m.instant
    {
        let w = wpm_of(m.typical);
        if w != k.wpm {
            out.push(Offer::Speed(w));
        }
    }
    if let Some(x) = speed {
        let w = below(x).clamp(f64::from(CW_MIN_WPM), f64::from(CW_MAX_KEYING_WPM)) as u16;
        if w < k.wpm {
            out.push(Offer::Speed(w));
        }
    }
    if let Some(need) = pause_need {
        let (most, step) = CW_REPEAT_PAUSE_MS;
        let p = (((need + 1.0) / f64::from(step)).ceil() * f64::from(step)).min(f64::from(most));
        if p > f64::from(k.pause_ms) {
            out.push(Offer::Pause(p as u16));
        }
    }
    if let Some(need) = dah_need {
        let d = tenths(((need + 0.01) * 10.0).ceil() / 10.0);
        if d <= CW_DAH_RANGE.1 && d > k.dah {
            out.push(Offer::Dah(d.max(CW_DAH_RANGE.0)));
        }
    }
    if r.bounce > 0.0 {
        // The keyer never lets a filter take more than half a unit (K4),
        // so a longer one would not be the value in effect.
        let half_unit = (unit / 2.0).floor();
        let f = (r.bounce.ceil() + 5.0)
            .min(f64::from(CW_CONTACT_FILTER_MS))
            .min(half_unit) as u8;
        if f > k.filter_ms {
            out.push(Offer::Filter(f));
        }
    }
    out
}

/// What "Apply all" sets: the speed, else the pause, else the dah (they
/// are cures for the same thing), and the filter.
pub(crate) fn apply_all(offers: &[Offer]) -> Vec<Offer> {
    let pick = |f: fn(&Offer) -> bool| offers.iter().copied().find(f);
    let cure = pick(|o| matches!(o, Offer::Speed(_)))
        .or_else(|| pick(|o| matches!(o, Offer::Pause(_))))
        .or_else(|| pick(|o| matches!(o, Offer::Dah(_))));
    cure.into_iter()
        .chain(pick(|o| matches!(o, Offer::Filter(_))))
        .collect()
}

// ----- The list -----------------------------------------------------------

/// A row of the findings.
#[derive(Clone, Debug, PartialEq)]
enum Row {
    Finding(String),
    /// A suggestion, and whether it was set.
    Offer(Offer, bool),
    All,
    Close,
}

#[derive(Debug)]
enum Phase {
    /// Measuring a step; `starts` on the keying clock, `shown` the count
    /// shown, `said` whether it was said this step.
    Measuring {
        step: Step,
        starts: [f64; 2],
        shown: usize,
        said: bool,
    },
    Results {
        keyer: KeyerNow,
        rows: Vec<Row>,
        any_set: bool,
    },
}

/// The check while it is open.
#[derive(Debug)]
pub(crate) struct ComfortCheck {
    /// Keying was on when it opened.
    was_on: bool,
    kind: KeyKind,
    phase: Phase,
    /// The keying clock at the last tick, in milliseconds.
    last_ms: f64,
    /// The row Enter chose, for the focus when the list shows again.
    chosen: Option<usize>,
    /// A keyboard key keyed the dit contact (0) or the dah contact (1)
    /// while the check measured: only then is tap keying offered.
    keyboard: [bool; 2],
}

/// The measuring list's rows.
const ROW_STEP: usize = 0;
const ROW_COUNT: usize = 1;
const ROW_NEXT: usize = 2;
const ROW_LEAVE: usize = 3;

impl App {
    /// True while the check measures: it takes every keyed value.
    pub(crate) fn cw_comfort_measuring(&self) -> bool {
        self.cw_comfort
            .as_ref()
            .is_some_and(|c| matches!(c.phase, Phase::Measuring { .. }))
    }

    /// The command: keying on if it was off, the recording begun, and the
    /// first step shown.
    pub(crate) fn cw_comfort_open(&mut self) -> Vec<Effect> {
        if self.cw_comfort.is_some() {
            self.cw_comfort_end();
        }
        if !self.comfort_can_key() {
            let msg = self.msg("cw-comfort-no-key");
            self.error(&msg);
            return vec![Effect::Redraw];
        }
        let was_on = self.cw_keying_active();
        if !was_on && self.cw_keying_start_quiet() == QuietStart::Failed {
            let msg = self.msg("cw-comfort-keying-failed");
            self.error(&msg);
            return vec![Effect::Redraw];
        }
        let now = self.cw_keying_clock_now();
        let Some(k) = self.cw_keying.as_ref() else {
            return vec![Effect::Redraw];
        };
        *lock(&k.shared.raw) = Some(RawRecord::default());
        // A speed taken from the hand would change the keyer mid-step.
        let _ = k.shared.to_keyer.send(ToKeyer::FromHand(false));
        let start = k.shared.ms(now);
        let kind = KeyKind::of(self.settings.speech.cw.keyer);
        self.cw_comfort = Some(ComfortCheck {
            was_on,
            kind,
            last_ms: start,
            chosen: None,
            keyboard: [false; 2],
            phase: Phase::Measuring {
                step: Step::First,
                starts: [start, f64::INFINITY],
                shown: 0,
                said: false,
            },
        });
        let step = self.msg(self.comfort_step_id(Step::First));
        let intro = self.msg_args("cw-comfort-open", &args!["step" => step]);
        self.tell(&intro);
        self.cw_comfort_show(ROW_STEP)
    }

    /// Some source can key here: a MIDI input is wanted and this build
    /// can listen for one, keyboard keys key in this frontend, or mouse
    /// keying is on and the frontend routes the mouse. With none, the
    /// check would wait in silence, so it does not open.
    fn comfort_can_key(&self) -> bool {
        let midi = crate::cw_midi::AVAILABLE
            && crate::cw_midi::keying_choice(&self.settings.speech.cw).is_some()
            && self.keying_midi_inputs().is_some();
        midi || self.cw_key_choice().map.is_some()
            || crate::cw_source::mouse_choice(&self.settings, self.cw_input.frontend()).is_some()
    }

    /// A keyboard key pressed `input` while the check measures.
    pub(crate) fn cw_comfort_key_seen(&mut self, input: Input) {
        if let Some(c) = self.cw_comfort.as_mut()
            && matches!(c.phase, Phase::Measuring { .. })
        {
            match input {
                Input::Dit => c.keyboard[0] = true,
                Input::Dah => c.keyboard[1] = true,
                Input::Straight => {}
            }
        }
    }

    /// Tap keying offered for each step a keyboard key keyed instantly
    /// (R7): the named key's side, unless it taps already. Never for a
    /// straight key, which cannot tap.
    fn comfort_tap_offers(
        &self,
        found: &[Finding],
        kind: KeyKind,
        keyboard: [bool; 2],
    ) -> Vec<Offer> {
        if kind == KeyKind::Straight {
            return Vec::new();
        }
        let cw = &self.settings.speech.cw;
        let mut out = Vec::new();
        for f in found {
            let Finding::Instant(step) = f else {
                continue;
            };
            let contact = usize::from(*step == Step::Second);
            if !keyboard[contact] {
                continue;
            }
            // The dah contact comes from the named dit keys when swapped.
            let dah_named = (contact == 1) != cw.swap_paddles;
            let action = if dah_named {
                cw.keys_dah_action
            } else {
                cw.keys_dit_action
            };
            let offer = Offer::Tap(dah_named);
            if action == textweaver_store::CwKeyAction::Hold && !out.contains(&offer) {
                out.push(offer);
            }
        }
        out
    }

    /// The message that asks for a step.
    fn comfort_step_id(&self, step: Step) -> &'static str {
        let straight = self.cw_comfort.as_ref().map(|c| c.kind) == Some(KeyKind::Straight);
        match (straight, step) {
            (false, Step::First) => "cw-comfort-step-dits",
            (false, Step::Second) => "cw-comfort-step-dahs",
            (true, Step::First) => "cw-comfort-step-short",
            (true, Step::Second) => "cw-comfort-step-long",
        }
    }

    /// The rows, meaning first.
    fn cw_comfort_rows(&self) -> Vec<String> {
        let Some(c) = self.cw_comfort.as_ref() else {
            return Vec::new();
        };
        match &c.phase {
            Phase::Measuring { step, shown, .. } => {
                let straight = c.kind == KeyKind::Straight;
                let row = match (straight, step) {
                    (false, Step::First) => "cw-comfort-row-dits",
                    (false, Step::Second) => "cw-comfort-row-dahs",
                    (true, Step::First) => "cw-comfort-row-short",
                    (true, Step::Second) => "cw-comfort-row-long",
                };
                vec![
                    self.msg(row),
                    self.msg_args("cw-comfort-row-count", &args!["count" => *shown]),
                    self.msg(if *step == Step::First {
                        "cw-comfort-row-next"
                    } else {
                        "cw-comfort-row-finish"
                    }),
                    self.msg("cw-comfort-row-leave"),
                ]
            }
            Phase::Results { keyer, rows, .. } => {
                let open: Vec<Offer> = rows
                    .iter()
                    .filter_map(|r| match r {
                        Row::Offer(o, false) => Some(*o),
                        _ => None,
                    })
                    .collect();
                rows.iter()
                    .map(|r| match r {
                        Row::Finding(s) => s.clone(),
                        Row::Offer(o, set) => self.comfort_offer_row(*o, *set, keyer),
                        Row::All => {
                            let all = apply_all(&open);
                            if all.is_empty() {
                                self.msg("cw-comfort-row-all-done")
                            } else {
                                let what: Vec<String> =
                                    all.iter().map(|o| self.comfort_change(*o)).collect();
                                let what = what.join(", ");
                                // A sentence of its own: a capital first.
                                let mut chars = what.chars();
                                let what = chars.next().map_or(String::new(), |c| {
                                    c.to_uppercase().chain(chars).collect()
                                });
                                self.msg_args(
                                    "cw-comfort-row-all",
                                    &args!["count" => all.len(), "changes" => what],
                                )
                            }
                        }
                        Row::Close => self.msg("cw-comfort-row-close"),
                    })
                    .collect()
            }
        }
    }

    /// A suggestion's row: the value, the value now, and Enter; or that
    /// it was set.
    fn comfort_offer_row(&self, o: Offer, set: bool, k: &KeyerNow) -> String {
        if set {
            return self.msg_args(
                "cw-comfort-row-set",
                &args!["change" => self.comfort_change(o)],
            );
        }
        let now = match o {
            Offer::Speed(_) => k.wpm.to_string(),
            Offer::Pause(_) => k.pause_ms.to_string(),
            Offer::Dah(_) => format!("{:.1}", k.dah),
            Offer::Filter(_) => k.filter_ms.to_string(),
            Offer::Tap(false) => return self.msg("cw-comfort-offer-tap-dit"),
            Offer::Tap(true) => return self.msg("cw-comfort-offer-tap-dah"),
        };
        let (id, value) = match o {
            Offer::Speed(w) => ("cw-comfort-offer-speed", w.to_string()),
            Offer::Pause(p) => ("cw-comfort-offer-pause", p.to_string()),
            Offer::Dah(d) => ("cw-comfort-offer-dah", format!("{d:.1}")),
            Offer::Filter(f) => ("cw-comfort-offer-filter", f.to_string()),
            Offer::Tap(_) => return self.comfort_change(o),
        };
        self.msg_args(id, &args!["value" => value, "now" => now])
    }

    /// A change in words: "keying speed 10".
    fn comfort_change(&self, o: Offer) -> String {
        let (id, value) = match o {
            Offer::Speed(w) => ("cw-comfort-change-speed", w.to_string()),
            Offer::Pause(p) => ("cw-comfort-change-pause", p.to_string()),
            Offer::Dah(d) => ("cw-comfort-change-dah", format!("{d:.1}")),
            Offer::Filter(f) => ("cw-comfort-change-filter", f.to_string()),
            Offer::Tap(false) => return self.msg("cw-comfort-change-tap-dit"),
            Offer::Tap(true) => return self.msg("cw-comfort-change-tap-dah"),
        };
        self.msg_args(id, &args!["value" => value])
    }

    /// A step's name in the findings: "Dits", "Short presses".
    fn comfort_what(&self, kind: KeyKind, step: Step) -> String {
        self.msg(match (kind == KeyKind::Straight, step) {
            (false, Step::First) => "cw-comfort-what-dits",
            (false, Step::Second) => "cw-comfort-what-dahs",
            (true, Step::First) => "cw-comfort-what-short",
            (true, Step::Second) => "cw-comfort-what-long",
        })
    }

    /// A finding in words.
    fn comfort_finding(&self, f: Finding, kind: KeyKind) -> String {
        let what = |s: Step| self.comfort_what(kind, s);
        match f {
            Finding::TooFew(s) => self.msg_args("cw-comfort-too-few", &args!["what" => what(s)]),
            Finding::Uneven(s) => self.msg_args("cw-comfort-uneven", &args!["what" => what(s)]),
            Finding::Times {
                step,
                shortest,
                typical,
            } => self.msg_args(
                "cw-comfort-times",
                &args!["what" => what(step), "shortest" => shortest, "typical" => typical],
            ),
            Finding::OneEach(s) => self.msg_args("cw-comfort-one-each", &args!["what" => what(s)]),
            Finding::Overran { step, n, count } => self.msg_args(
                "cw-comfort-overran",
                &args!["what" => what(step), "n" => n, "count" => count],
            ),
            Finding::DitLength { ms, wpm } => {
                self.msg_args("cw-comfort-dit-length", &args!["ms" => ms, "wpm" => wpm])
            }
            Finding::DahRatio(r) => {
                self.msg_args("cw-comfort-dah-ratio", &args!["ratio" => format!("{r:.1}")])
            }
            Finding::Instant(s) => self.msg_args("cw-comfort-instant", &args!["what" => what(s)]),
            Finding::PaddlesOnly => self.msg("cw-comfort-paddles-only"),
            Finding::Bounce(ms) => self.msg_args("cw-comfort-bounce", &args!["ms" => ms]),
            Finding::NoBounce => self.msg("cw-comfort-no-bounce"),
        }
    }

    /// Shows the list, the focus on `row`.
    fn cw_comfort_show(&mut self, row: usize) -> Vec<Effect> {
        if let Some(c) = self.cw_comfort.as_mut() {
            c.chosen = None;
        }
        let items = self.cw_comfort_rows();
        self.list = Some(ListKind::CwComfort);
        self.pending_list_focus = Some(row);
        vec![
            Effect::ShowList {
                title: self.msg("name-cw-comfort-check"),
                items,
            },
            Effect::Redraw,
        ]
    }

    /// Shows the list again quietly, the focus where it is: on the row
    /// Enter chose, if any.
    fn cw_comfort_reshow(&mut self) -> Vec<Effect> {
        let chosen = self.cw_comfort.as_mut().and_then(|c| c.chosen.take());
        let row = chosen.unwrap_or_else(|| self.list_model.as_ref().map_or(0, |l| l.selected));
        self.list_reshow_quiet = true;
        self.cw_comfort_show(row)
    }

    /// The recording stopped and taken; the hand's speed followed again.
    fn comfort_take_record(&mut self) -> RawRecord {
        let follow = self.settings.speech.cw.keying_speed_from_hand;
        let Some(k) = self.cw_keying.as_ref() else {
            return RawRecord::default();
        };
        let _ = k.shared.to_keyer.send(ToKeyer::FromHand(follow));
        lock(&k.shared.raw).take().unwrap_or_default()
    }

    /// Keying put back as it was, while the check still measures, so what
    /// was under way is decoded and dropped, never typed: turned off, and
    /// on again if it was on.
    fn comfort_put_keying_back(&mut self, was_on: bool) {
        self.cw_keying_stop_quiet();
        if was_on {
            let _ = self.cw_keying_start_quiet();
        }
    }

    /// Ends the check with nothing said: the recording dropped, keying
    /// put back, the list left as it is.
    pub(crate) fn cw_comfort_end(&mut self) {
        let Some((was_on, measuring)) = self
            .cw_comfort
            .as_ref()
            .map(|c| (c.was_on, matches!(c.phase, Phase::Measuring { .. })))
        else {
            return;
        };
        if measuring {
            let _ = self.comfort_take_record();
            self.comfort_put_keying_back(was_on);
        }
        self.cw_comfort = None;
    }

    /// Escape in the check's list, after the app took the list away.
    pub(crate) fn cw_comfort_cancelled(&mut self) {
        self.cw_comfort_close();
    }

    /// Leaves or closes the check, and says so.
    fn cw_comfort_close(&mut self) {
        let id = match self.cw_comfort.as_ref().map(|c| &c.phase) {
            None => return,
            Some(Phase::Measuring { .. }) => "cw-comfort-left",
            Some(Phase::Results { any_set: true, .. }) => "cw-comfort-closed",
            Some(Phase::Results { .. }) => "cw-comfort-closed-nothing",
        };
        self.cw_comfort_end();
        if self.list == Some(ListKind::CwComfort) {
            self.list = None;
            self.list_model = None;
        }
        let msg = self.msg(id);
        self.tell(&msg);
    }

    /// The tick: drops a check whose list went, counts the presses, says
    /// the count at five, and moves on after ten and a pause.
    pub(crate) fn cw_comfort_tick(&mut self, now: Instant) -> Vec<Effect> {
        let Some(c) = self.cw_comfort.as_ref() else {
            return Vec::new();
        };
        if self.list != Some(ListKind::CwComfort) || self.list_model.is_none() {
            // Taken away from outside: nothing changed, nothing said.
            self.cw_comfort_end();
            return Vec::new();
        }
        let Phase::Measuring {
            step,
            starts,
            shown,
            said,
        } = c.phase
        else {
            return Vec::new();
        };
        let kind = c.kind;
        let Some(k) = self.cw_keying.as_ref() else {
            // Keying turned off by its own key: the check cannot go on.
            self.cw_comfort = None;
            self.list = None;
            self.list_model = None;
            let msg = self.msg("cw-comfort-keying-off");
            self.tell(&msg);
            return vec![Effect::Redraw];
        };
        let now_ms = k.shared.ms(now);
        if let Some(c) = self.cw_comfort.as_mut() {
            c.last_ms = c.last_ms.max(now_ms);
        }
        let Some(k) = self.cw_keying.as_ref() else {
            return Vec::new();
        };
        let from = starts[if step == Step::First { 0 } else { 1 }];
        let (count, settled) = {
            let raw = lock(&k.shared.raw);
            let Some(r) = raw.as_ref() else {
                return Vec::new();
            };
            let p = presses(&r.contacts, |i| counted(kind, step, i), from, f64::INFINITY);
            let done = p.iter().filter(|p| p.end.is_some()).count();
            let unit = 1200.0 / f64::from(self.cw_keying_speed_in_effect().max(1));
            let settle = SETTLE_MS.max(3.0 * unit);
            let settled = p
                .last()
                .and_then(|l| l.end)
                .is_some_and(|e| now_ms - e >= settle);
            (done, settled)
        };
        if count >= STEP_PRESSES && settled {
            return self.cw_comfort_next(now_ms);
        }
        if count == shown {
            return Vec::new();
        }
        let say = !said && count >= SAID_AT;
        if let Some(ComfortCheck {
            phase: Phase::Measuring { shown, said, .. },
            ..
        }) = self.cw_comfort.as_mut()
        {
            *shown = count;
            *said |= say;
        }
        if say {
            let msg = self.msg_args("cw-comfort-count", &args!["count" => count]);
            self.say_progress(&msg);
        }
        self.cw_comfort_reshow()
    }

    /// The next step, or the findings after the second.
    fn cw_comfort_next(&mut self, now_ms: f64) -> Vec<Effect> {
        let Some(c) = self.cw_comfort.as_mut() else {
            return vec![Effect::Redraw];
        };
        let Phase::Measuring { step, starts, .. } = &mut c.phase else {
            return vec![Effect::Redraw];
        };
        if *step == Step::Second {
            return self.cw_comfort_finish();
        }
        *step = Step::Second;
        starts[1] = now_ms;
        let full = self.msg(self.comfort_step_id(Step::Second));
        self.tell(&full);
        if let Some(ComfortCheck {
            phase: Phase::Measuring { shown, said, .. },
            ..
        }) = self.cw_comfort.as_mut()
        {
            *shown = 0;
            *said = false;
        }
        self.list_reshow_quiet = true;
        self.cw_comfort_show(ROW_STEP)
    }

    /// The measuring ends: keying put back, the record measured and let
    /// go, the findings shown.
    fn cw_comfort_finish(&mut self) -> Vec<Effect> {
        let Some((was_on, kind, starts, keyboard)) =
            self.cw_comfort.as_ref().and_then(|c| match c.phase {
                Phase::Measuring { starts, .. } => Some((c.was_on, c.kind, starts, c.keyboard)),
                Phase::Results { .. } => None,
            })
        else {
            return vec![Effect::Redraw];
        };
        let record = self.comfort_take_record();
        let cw = &self.settings.speech.cw;
        let keyer = KeyerNow {
            kind,
            wpm: self.cw_keying_speed_in_effect(),
            dah: cw.keyer_dah,
            pause_ms: cw.repeat_pause_ms,
            filter_ms: cw.contact_filter_ms,
        };
        let results = measure(&record, kind, starts);
        drop(record);
        self.comfort_put_keying_back(was_on);
        let found = findings(&results, &keyer);
        let taps = self.comfort_tap_offers(&found, kind, keyboard);
        let mut rows: Vec<Row> = found
            .into_iter()
            .map(|f| Row::Finding(self.comfort_finding(f, kind)))
            .collect();
        let offered = offers(&results, &keyer);
        if offered.is_empty() && taps.is_empty() {
            rows.push(Row::Finding(self.msg("cw-comfort-none-suggested")));
        }
        rows.extend(taps.iter().map(|o| Row::Offer(*o, false)));
        rows.extend(offered.iter().map(|o| Row::Offer(*o, false)));
        if !offered.is_empty() {
            rows.push(Row::All);
        }
        rows.push(Row::Close);
        let offered: Vec<Offer> = taps.into_iter().chain(offered).collect();
        let first_offer = rows.iter().position(|r| matches!(r, Row::Offer(..)));
        if let Some(c) = self.cw_comfort.as_mut() {
            c.phase = Phase::Results {
                keyer,
                rows,
                any_set: false,
            };
        }
        let msg = self.msg_args("cw-comfort-done", &args!["count" => offered.len()]);
        self.tell(&msg);
        self.cw_comfort_show(first_offer.unwrap_or(0))
    }

    /// Enter on row `n`.
    pub(crate) fn cw_comfort_choose(&mut self, n: usize) -> Vec<Effect> {
        if let Some(c) = self.cw_comfort.as_mut() {
            c.chosen = Some(n);
        }
        let Some(c) = self.cw_comfort.as_ref() else {
            return vec![Effect::Redraw];
        };
        self.list = Some(ListKind::CwComfort);
        match &c.phase {
            Phase::Measuring { step, .. } => {
                let step = *step;
                match n {
                    ROW_STEP => {
                        let msg = self.msg(self.comfort_step_id(step));
                        self.tell(&msg);
                        self.cw_comfort_reshow()
                    }
                    ROW_COUNT => {
                        let row = self.cw_comfort_rows().get(ROW_COUNT).cloned();
                        if let Some(row) = row {
                            self.tell(&format!("{row}."));
                        }
                        self.cw_comfort_reshow()
                    }
                    ROW_NEXT => {
                        // Now on the keying clock, or the last tick when
                        // it is later.
                        let now = self.cw_keying_clock_now();
                        let now = self.cw_keying.as_ref().map_or(0.0, |k| k.shared.ms(now));
                        let last = self.cw_comfort.as_ref().map_or(0.0, |c| c.last_ms);
                        self.cw_comfort_next(now.max(last))
                    }
                    ROW_LEAVE => {
                        self.cw_comfort_close();
                        vec![Effect::Redraw]
                    }
                    _ => self.cw_comfort_reshow(),
                }
            }
            Phase::Results { rows, .. } => match rows.get(n).cloned() {
                Some(Row::Finding(s)) => {
                    self.tell(&s);
                    self.cw_comfort_reshow()
                }
                Some(Row::Offer(o, false)) => {
                    self.cw_comfort_set(&[o]);
                    self.cw_comfort_reshow()
                }
                Some(Row::Offer(o, true)) => {
                    let msg = self.msg_args(
                        "cw-comfort-already-set",
                        &args!["change" => self.comfort_change(o)],
                    );
                    self.tell(&msg);
                    self.cw_comfort_reshow()
                }
                Some(Row::All) => {
                    let open: Vec<Offer> = rows
                        .iter()
                        .filter_map(|r| match r {
                            Row::Offer(o, false) => Some(*o),
                            _ => None,
                        })
                        .collect();
                    let all = apply_all(&open);
                    if all.is_empty() {
                        let msg = self.msg("cw-comfort-row-all-done");
                        self.tell(&format!("{msg}."));
                    } else {
                        self.cw_comfort_set(&all);
                    }
                    self.cw_comfort_reshow()
                }
                Some(Row::Close) | None => {
                    self.cw_comfort_close();
                    vec![Effect::Redraw]
                }
            },
        }
    }

    /// Sets each suggestion through the settings, says what each became,
    /// and marks its row; stops at the first that is refused.
    fn cw_comfort_set(&mut self, chosen: &[Offer]) {
        let mut said = Vec::new();
        for &o in chosen {
            let (path, value) = o.setting();
            match self.set_setting(path, value) {
                Ok(line) => {
                    said.push(line);
                    if let Some(ComfortCheck {
                        phase: Phase::Results { rows, any_set, .. },
                        ..
                    }) = self.cw_comfort.as_mut()
                    {
                        *any_set = true;
                        for r in rows.iter_mut() {
                            if *r == Row::Offer(o, false) {
                                *r = Row::Offer(o, true);
                            }
                        }
                    }
                }
                Err(why) => {
                    self.error(&why);
                    break;
                }
            }
        }
        if !said.is_empty() {
            self.tell(&said.join(" "));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(input: Input, down: bool, at_ms: f64) -> RawContact {
        RawContact { input, down, at_ms }
    }

    /// Ten clean presses of `held` milliseconds on `input`, one every
    /// `every` milliseconds from `from`.
    fn clean(input: Input, held: f64, every: f64, from: f64) -> Vec<RawContact> {
        (0..10)
            .flat_map(|i| {
                let t = from + f64::from(i) * every;
                [c(input, true, t), c(input, false, t + held)]
            })
            .collect()
    }

    fn paddles(wpm: u16) -> KeyerNow {
        KeyerNow {
            kind: KeyKind::Paddles,
            wpm,
            dah: 3.0,
            pause_ms: 0,
            filter_ms: 0,
        }
    }

    /// A record of ten dit presses then ten dah presses, with one tone
    /// per press or two for the presses in `twice`.
    fn record(dit_held: f64, dah_held: f64, twice: &[usize]) -> RawRecord {
        let mut r = RawRecord::default();
        r.contacts.extend(clean(Input::Dit, dit_held, 1000.0, 0.0));
        r.contacts
            .extend(clean(Input::Dah, dah_held, 1000.0, 20_000.0));
        for i in 0..10 {
            let t = f64::from(i as u32) * 1000.0;
            r.tone_starts.push(t);
            if twice.contains(&i) {
                r.tone_starts.push(t + 120.0);
            }
            r.tone_starts.push(20_000.0 + t);
        }
        r
    }

    #[test]
    fn clean_presses_are_counted_with_no_bounce() {
        let p = presses(
            &clean(Input::Dit, 80.0, 500.0, 0.0),
            |_| true,
            0.0,
            f64::INFINITY,
        );
        assert_eq!(p.len(), 10);
        assert!(p.iter().all(|p| p.held() == Some(80.0) && p.bounce == 0.0));
    }

    #[test]
    fn chatter_is_one_press_with_its_bounce() {
        // Closing chatter, then opening chatter.
        let contacts = [
            c(Input::Dit, true, 0.0),
            c(Input::Dit, false, 2.0),
            c(Input::Dit, true, 4.0),
            c(Input::Dit, false, 6.0),
            c(Input::Dit, true, 9.0),
            c(Input::Dit, false, 100.0),
            c(Input::Dit, true, 103.0),
            c(Input::Dit, false, 105.0),
        ];
        let p = presses(&contacts, |_| true, 0.0, f64::INFINITY);
        assert_eq!(p.len(), 1, "{p:?}");
        assert_eq!(p[0].held(), Some(105.0));
        assert!((p[0].bounce - 9.0).abs() < 1e-9, "{p:?}");
    }

    #[test]
    fn presses_more_than_the_bounce_apart_are_two() {
        let contacts = [
            c(Input::Dah, true, 0.0),
            c(Input::Dah, false, 50.0),
            c(Input::Dah, true, 81.0),
            c(Input::Dah, false, 130.0),
        ];
        let p = presses(&contacts, |_| true, 0.0, f64::INFINITY);
        assert_eq!(p.len(), 2);
        assert!(p.iter().all(|p| p.bounce == 0.0));
    }

    #[test]
    fn a_step_counts_only_its_side_and_its_time() {
        let mut contacts = clean(Input::Dit, 60.0, 500.0, 0.0);
        contacts.extend(clean(Input::Dah, 200.0, 500.0, 10_000.0));
        let dits = presses(
            &contacts,
            |i| counted(KeyKind::Paddles, Step::First, i),
            0.0,
            10_000.0,
        );
        let dahs = presses(
            &contacts,
            |i| counted(KeyKind::Paddles, Step::Second, i),
            10_000.0,
            f64::INFINITY,
        );
        assert_eq!((dits.len(), dahs.len()), (10, 10));
        let straight = presses(
            &contacts,
            |i| counted(KeyKind::Straight, Step::First, i),
            0.0,
            f64::INFINITY,
        );
        assert_eq!(straight.len(), 20);
    }

    #[test]
    fn elements_are_counted_up_to_the_next_press() {
        let p = presses(
            &clean(Input::Dit, 80.0, 500.0, 0.0),
            |_| true,
            0.0,
            f64::INFINITY,
        );
        let tones = [0.0, 500.0, 600.0, 1000.0, 1100.0, 1200.0];
        let e = elements(&p, &tones);
        assert_eq!(&e[..3], &[1, 2, 3]);
        assert_eq!(e[3], 0);
    }

    #[test]
    fn too_few_and_uneven_presses_are_not_read() {
        let p = presses(
            &clean(Input::Dit, 80.0, 500.0, 0.0)[..8],
            |_| true,
            0.0,
            f64::INFINITY,
        );
        assert_eq!(read_step(&p, &[1; 4], false), Reading::TooFew(4));
        let mut contacts = Vec::new();
        for (i, held) in RANDOM.into_iter().enumerate() {
            let t = i as f64 * 1000.0;
            contacts.push(c(Input::Dit, true, t));
            contacts.push(c(Input::Dit, false, t + held));
        }
        let p = presses(&contacts, |_| true, 0.0, f64::INFINITY);
        assert_eq!(read_step(&p, &[1; 10], false), Reading::Uneven);
        assert_eq!(read_step(&p, &[1; 10], true), Reading::Uneven);
    }

    /// Presses with no center at all.
    const RANDOM: [f64; 10] = [
        20.0, 300.0, 40.0, 250.0, 60.0, 400.0, 30.0, 200.0, 50.0, 350.0,
    ];

    /// A dit step of presses held as given, one a second, each sending
    /// one tone, or two (the second 120 milliseconds in, two units at 20
    /// words per minute) for the presses in `twice`; no dah step.
    fn dits(held: &[f64], twice: &[usize]) -> Results {
        let mut r = RawRecord::default();
        for (i, h) in held.iter().enumerate() {
            let t = i as f64 * 1000.0;
            r.contacts.push(c(Input::Dit, true, t));
            r.contacts.push(c(Input::Dit, false, t + h));
            r.tone_starts.push(t);
            if twice.contains(&i) {
                r.tone_starts.push(t + 120.0);
            }
        }
        measure(&r, KeyKind::Paddles, [0.0, 15_000.0])
    }

    fn overran(f: &[Finding]) -> Option<(usize, usize)> {
        f.iter().find_map(|x| match x {
            Finding::Overran { n, count, .. } => Some((*n, *count)),
            _ => None,
        })
    }

    #[test]
    fn short_presses_with_a_few_overlong_ones_are_read_and_cured() {
        // Seven presses of 50 send one dit; three held 250 send two.
        let held = [
            50.0, 50.0, 250.0, 50.0, 50.0, 250.0, 50.0, 50.0, 250.0, 50.0,
        ];
        let r = dits(&held, &[2, 5, 8]);
        let k = paddles(20);
        let f = findings(&r, &k);
        assert_eq!(overran(&f), Some((3, 10)), "{f:?}");
        assert!(
            f.contains(&Finding::Times {
                step: Step::First,
                shortest: 50,
                typical: 50
            }),
            "{f:?}"
        );
        // 2400 / 250 is 9.6, so 9; the pause that would catch 250 is 130
        // after two units of 60, so 140.
        assert_eq!(offers(&r, &k), [Offer::Speed(9), Offer::Pause(140)]);
    }

    #[test]
    fn two_clusters_of_presses_are_read_and_cured() {
        let held = [
            50.0, 250.0, 50.0, 250.0, 50.0, 250.0, 50.0, 250.0, 50.0, 250.0,
        ];
        let r = dits(&held, &[1, 3, 5, 7, 9]);
        let k = paddles(20);
        let f = findings(&r, &k);
        assert_eq!(overran(&f), Some((5, 10)), "{f:?}");
        assert!(!f.contains(&Finding::Uneven(Step::First)), "{f:?}");
        assert_eq!(offers(&r, &k), [Offer::Speed(9), Offer::Pause(140)]);
    }

    #[test]
    fn a_slow_drift_is_read_and_its_overlong_presses_cured() {
        let held: Vec<f64> = (0..10).map(|i| 50.0 + 10.0 * f64::from(i)).collect();
        // Held 130 and 140 sent two.
        let r = dits(&held, &[8, 9]);
        let k = paddles(20);
        let f = findings(&r, &k);
        assert_eq!(overran(&f), Some((2, 10)), "{f:?}");
        // The two overlong presses typically held 130: 2400 / 130 is
        // 18.5, so 18; 130 is 10 past two units, so a pause of 20.
        assert_eq!(offers(&r, &k), [Offer::Speed(18), Offer::Pause(20)]);
    }

    #[test]
    fn truly_random_presses_are_too_uneven_and_offer_nothing() {
        let r = dits(&RANDOM, &[1, 3, 5, 7, 9]);
        let k = paddles(20);
        let f = findings(&r, &k);
        assert_eq!(f[0], Finding::Uneven(Step::First), "{f:?}");
        assert_eq!(overran(&f), None, "{f:?}");
        assert!(offers(&r, &k).is_empty());
    }

    #[test]
    fn one_overlong_press_is_told_of_but_not_cured() {
        let mut held = [60.0; 10];
        held[4] = 250.0;
        let r = dits(&held, &[4]);
        let k = paddles(20);
        assert_eq!(overran(&findings(&r, &k)), Some((1, 10)));
        assert!(offers(&r, &k).is_empty());
    }

    #[test]
    fn a_key_that_sends_press_and_release_together_is_said_so() {
        // A page turner: every press 0 milliseconds, one tone each.
        let mut r = RawRecord::default();
        for (side, from) in [(Input::Dit, 0.0), (Input::Dah, 20_000.0)] {
            for i in 0..10 {
                let t = from + f64::from(i) * 1000.0;
                r.contacts.push(c(side, true, t));
                r.contacts.push(c(side, false, t));
                r.tone_starts.push(t);
            }
        }
        let m = measure(&r, KeyKind::Paddles, [0.0, 15_000.0]);
        let k = paddles(20);
        assert_eq!(
            findings(&m, &k),
            [
                Finding::Instant(Step::First),
                Finding::OneEach(Step::First),
                Finding::Instant(Step::Second),
                Finding::OneEach(Step::Second),
                Finding::PaddlesOnly,
                Finding::NoBounce,
            ]
        );
        assert!(offers(&m, &k).is_empty());
        // As a straight key: no length, no speed.
        let m = measure(&r, KeyKind::Straight, [0.0, 15_000.0]);
        let k = KeyerNow {
            kind: KeyKind::Straight,
            ..paddles(20)
        };
        let f = findings(&m, &k);
        assert!(f.contains(&Finding::PaddlesOnly), "{f:?}");
        assert!(
            !f.iter().any(|x| matches!(x, Finding::DitLength { .. })),
            "{f:?}"
        );
        assert!(offers(&m, &k).is_empty());
    }

    #[test]
    fn the_filter_offered_is_never_past_half_a_unit() {
        let mut r = record(80.0, 250.0, &[]);
        r.contacts
            .splice(1..1, [c(Input::Dit, false, 3.0), c(Input::Dit, true, 24.0)]);
        let m = measure(&r, KeyKind::Paddles, [0.0, 15_000.0]);
        // At 40 words per minute a unit is 30: half is 15.
        assert_eq!(offers(&m, &paddles(40)), [Offer::Filter(15)]);
    }

    #[test]
    fn a_fast_hand_on_a_slow_keyer_is_offered_nothing() {
        // At 12 words per minute a unit is 100 milliseconds: presses of 80
        // send one dit each.
        let r = measure(&record(80.0, 250.0, &[]), KeyKind::Paddles, [0.0, 15_000.0]);
        let k = paddles(12);
        assert!(offers(&r, &k).is_empty());
        let f = findings(&r, &k);
        assert_eq!(f[1], Finding::OneEach(Step::First));
        assert_eq!(f[3], Finding::OneEach(Step::Second));
        assert_eq!(f[4], Finding::NoBounce);
    }

    #[test]
    fn a_slow_hand_is_offered_a_slower_speed_and_the_other_cures() {
        // At 20 words per minute a unit is 60 milliseconds; dits held 150
        // send two, in four presses of ten.
        let r = measure(
            &record(150.0, 200.0, &[0, 1, 2, 3]),
            KeyKind::Paddles,
            [0.0, 15_000.0],
        );
        let k = paddles(20);
        let f = findings(&r, &k);
        assert_eq!(
            f[1],
            Finding::Overran {
                step: Step::First,
                n: 4,
                count: 10
            }
        );
        // 2400 / 150 is 16: the highest speed below it is 15. The pause
        // that would have caught 150 is 30 after two units, so 40.
        assert_eq!(offers(&r, &k), [Offer::Speed(15), Offer::Pause(40)]);
        assert_eq!(apply_all(&offers(&r, &k)), [Offer::Speed(15)]);
    }

    #[test]
    fn overrun_dahs_offer_a_longer_dah() {
        let mut r = record(50.0, 300.0, &[]);
        // Two tones after each of the first five dah presses.
        for i in 0..5 {
            r.tone_starts.push(20_000.0 + f64::from(i) * 1000.0 + 250.0);
        }
        let r = measure(&r, KeyKind::Paddles, [0.0, 15_000.0]);
        let k = paddles(20);
        // (3 + 1) units of 60 is 240: a dah held 300 would need a dah of
        // 300 / 60 - 1 = 4.0 dits, and 1200 * 4 / 300 = 16 words per
        // minute, so 15.
        let o = offers(&r, &k);
        assert!(o.contains(&Offer::Speed(15)), "{o:?}");
        assert!(o.contains(&Offer::Pause(70)), "{o:?}");
        assert!(!o.iter().any(|x| matches!(x, Offer::Dah(_))), "{o:?}");
    }

    #[test]
    fn bounce_is_offered_a_contact_filter_up_to_its_limit() {
        let mut r = record(80.0, 250.0, &[]);
        r.contacts
            .splice(1..1, [c(Input::Dit, false, 3.0), c(Input::Dit, true, 8.0)]);
        let m = measure(&r, KeyKind::Paddles, [0.0, 15_000.0]);
        assert!((m.bounce - 8.0).abs() < 1e-9, "{m:?}");
        let k = paddles(12);
        assert_eq!(offers(&m, &k), [Offer::Filter(13)]);
        assert!(findings(&m, &k).contains(&Finding::Bounce(8)));
        // A filter as long already: nothing.
        let k = KeyerNow {
            filter_ms: 13,
            ..paddles(12)
        };
        assert!(offers(&m, &k).is_empty());
        // Never past the longest filter.
        let mut long = Results { bounce: 29.0, ..m };
        long.steps = m.steps;
        assert_eq!(offers(&long, &paddles(12)), [Offer::Filter(30)]);
    }

    #[test]
    fn a_straight_key_gives_its_dit_its_speed_and_its_dah() {
        let mut r = RawRecord::default();
        r.contacts.extend(clean(Input::Straight, 100.0, 600.0, 0.0));
        r.contacts
            .extend(clean(Input::Straight, 340.0, 900.0, 10_000.0));
        let m = measure(&r, KeyKind::Straight, [0.0, 10_000.0]);
        let k = KeyerNow {
            kind: KeyKind::Straight,
            ..paddles(20)
        };
        let f = findings(&m, &k);
        assert!(
            f.contains(&Finding::DitLength { ms: 100, wpm: 12 }),
            "{f:?}"
        );
        assert!(f.contains(&Finding::DahRatio(3.4)), "{f:?}");
        assert_eq!(offers(&m, &k), [Offer::Speed(12)]);
        // Already at that speed: nothing.
        let k = KeyerNow {
            kind: KeyKind::Straight,
            ..paddles(12)
        };
        assert!(offers(&m, &k).is_empty());
    }

    #[test]
    fn too_few_presses_give_no_suggestion() {
        let mut r = RawRecord::default();
        r.contacts
            .extend(clean(Input::Dit, 300.0, 1000.0, 0.0).into_iter().take(6));
        // One of the three chatters: still no filter is offered.
        r.contacts
            .splice(1..1, [c(Input::Dit, false, 3.0), c(Input::Dit, true, 6.0)]);
        r.tone_starts = vec![0.0, 70.0, 140.0, 1000.0, 1070.0, 1140.0, 2000.0, 2070.0];
        let m = measure(&r, KeyKind::Paddles, [0.0, 15_000.0]);
        assert_eq!(m.steps, [Reading::TooFew(3), Reading::TooFew(0)]);
        let k = paddles(20);
        assert!(offers(&m, &k).is_empty());
        let f = findings(&m, &k);
        assert_eq!(
            f,
            [Finding::TooFew(Step::First), Finding::TooFew(Step::Second)]
        );
    }

    #[test]
    fn nothing_pressed_says_nothing_of_bounce() {
        let m = measure(&RawRecord::default(), KeyKind::Paddles, [0.0, 1.0]);
        assert!(!findings(&m, &paddles(20)).contains(&Finding::NoBounce));
    }
}
