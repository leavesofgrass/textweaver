//! The decoder: tone on and off in time, out as characters and word
//! spaces.
//!
//! Each tone is a dit or a dah by its length; a silence of about two
//! units ends a character, and about five units a word (the midpoints
//! between the one-unit gap inside a character and the three-unit gap
//! between characters, and between three and seven units). Both gaps are
//! options ([`DecoderOptions`]), and word spaces can be turned off.
//!
//! **Tapped keys** ([`DecoderOptions::tap_letter_pause_ms`]): a key that
//! sends press and release together, such as a Bluetooth page turner,
//! arrives in bursts, so at speed the letter gap in units is too tight
//! for it. A tap letter pause in milliseconds, when on and longer than
//! the letter gap, is the silence that ends a character instead, and the
//! word gap in effect grows by the same number of milliseconds
//! ([`Decoder::gaps_in_effect_ms`]).
//!
//! **It adapts to the operator's speed.** A straight key's elements are
//! as long as the hand makes them, so the decoder keeps the lengths of
//! the last [`HISTORY`] tones and splits them where two neighbors, in
//! order of length, differ most (at least by [`SPLIT_RATIO`]): the
//! shorter group are dits, the longer dahs, and the unit is the dits'
//! mean length (or a third of the dahs' when there are no dits). A
//! character's tones are classified when it ends, with what was learned
//! from its own tones included, so the first mixed character at a new
//! speed already decodes. It starts from the speed it is given, so the
//! first characters decode at that speed. An iambic keyer's elements are
//! exact, and decode the same way. **Patience** ([`Patience`]) changes the
//! two numbers: steady learns from fewer tones, to follow a change of
//! speed sooner; loose believes a smaller split, for dits and dahs that
//! wander. Neither changes the gaps.
//!
//! Time is in milliseconds on the caller's clock, as in [`crate::keyer`];
//! [`Decoder::next_deadline`] says when silence next ends a character or
//! a word. A time that is not a number is taken as the latest time given,
//! and an edge is never taken as earlier than the one before it.
//!
//! **What characters become** ([`decode`]): the letters, figures and
//! punctuation of the Morse table; the accented letters, in lower case
//! (the code À and Å share types `à`); prosigns that have no character of
//! their own in angle brackets (`<AR>`, `<AS>`, `<BK>`, `<CT>`, `<SK>`,
//! `<SN>`, `<SOS>`), the form textweaver sends back as the prosign; BT a
//! new paragraph; HH (eight dits or more) the error sign. KN shares its
//! code with the open bracket, and becomes `(`; KA is CT.

use std::collections::VecDeque;
use std::fmt;

use crate::table::{KEYED, code};

/// How many recent tones the speed is learned from, at normal patience.
pub const HISTORY: usize = 24;

/// How much longer the shortest dah must be than the longest dit for a
/// split between them to be believed, at normal patience.
pub const SPLIT_RATIO: f64 = 1.6;

/// How many recent tones the speed is learned from, at steady patience.
pub const STEADY_HISTORY: usize = 8;

/// The split believed at loose patience (see [`SPLIT_RATIO`]).
pub const LOOSE_SPLIT_RATIO: f64 = 1.3;

/// How the decoder follows the hand ([`DecoderOptions::patience`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Patience {
    /// For an even hand that changes speed: the speed is learned from
    /// the last [`STEADY_HISTORY`] tones, so a new speed is followed
    /// sooner.
    Steady,
    /// Today's decoder, to the number: [`HISTORY`] tones and
    /// [`SPLIT_RATIO`].
    #[default]
    Normal,
    /// For a hand whose dits and dahs wander: a smaller split between
    /// them is believed ([`LOOSE_SPLIT_RATIO`]).
    Loose,
}

impl Patience {
    /// How many recent tones the speed is learned from.
    pub fn history(self) -> usize {
        match self {
            Patience::Steady => STEADY_HISTORY,
            Patience::Normal | Patience::Loose => HISTORY,
        }
    }

    /// How much longer the shortest dah must be than the longest dit for
    /// a split between them to be believed.
    pub fn split_ratio(self) -> f64 {
        match self {
            Patience::Steady | Patience::Normal => SPLIT_RATIO,
            Patience::Loose => LOOSE_SPLIT_RATIO,
        }
    }
}

/// The most tones one character holds; later tones of the same
/// character are learned from but not kept.
pub const MAX_PENDING: usize = 64;

/// The shortest unit the decoder believes, in milliseconds (60 words per
/// minute).
const MIN_UNIT_MS: f64 = 20.0;

/// The longest unit the decoder believes, in milliseconds (4 words per
/// minute).
const MAX_UNIT_MS: f64 = 300.0;

/// The most elements a [`Code`] holds.
const CODE_MAX: u8 = 32;

/// A keyed pattern of dits and dahs: what was heard between two character
/// gaps. It holds up to 32 elements; a longer pattern keeps its first 32.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Code {
    elements: u8,
    /// Bit `i` is element `i`: 0 a dit, 1 a dah.
    bits: u32,
}

impl Code {
    /// The code of no elements.
    pub const EMPTY: Code = Code {
        elements: 0,
        bits: 0,
    };

    /// From dots and dashes, such as "..--."; spaces are skipped. `None`
    /// when empty, or when it holds anything else.
    pub fn parse(pattern: &str) -> Option<Code> {
        let mut code = Code::EMPTY;
        for c in pattern.chars() {
            let dah = match c {
                '.' => false,
                '-' => true,
                ' ' => continue,
                _ => return None,
            };
            if let Some(next) = code.with(dah) {
                code = next;
            }
        }
        (code.elements > 0).then_some(code)
    }

    /// How many dits and dahs.
    pub fn elements(self) -> usize {
        usize::from(self.elements)
    }

    /// True when element `i` is a dah.
    pub fn is_dah(self, i: usize) -> bool {
        i < self.elements() && self.bits & (1 << i) != 0
    }

    /// This code with a dit or a dah added; `None` at 32 elements.
    pub fn with(self, dah: bool) -> Option<Code> {
        if self.elements >= CODE_MAX {
            return None;
        }
        Some(Code {
            elements: self.elements + 1,
            bits: self.bits | (u32::from(dah) << self.elements),
        })
    }

    /// This code without its last element; `None` for the empty code.
    pub fn parent(self) -> Option<Code> {
        let elements = self.elements.checked_sub(1)?;
        let mask = if elements == 0 {
            0
        } else {
            u32::MAX >> (32 - u32::from(elements))
        };
        Some(Code {
            elements,
            bits: self.bits & mask,
        })
    }
}

/// Dots and dashes.
impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for i in 0..self.elements() {
            f.write_str(if self.is_dah(i) { "-" } else { "." })?;
        }
        Ok(())
    }
}

/// What a character decodes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyed {
    /// Text to type: a character, or a prosign in angle brackets.
    Text(&'static str),
    /// BT: a new paragraph.
    Paragraph,
    /// HH, eight dits or more: the error sign.
    Error,
    /// A pattern the Morse table does not have, as it was keyed.
    Unknown(Code),
}

/// The decoder's output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decoded {
    /// A character ended.
    Char(Keyed),
    /// A word ended (once, after its last character).
    WordSpace,
}

/// What the code `pattern` (dots and dashes) is (see the module docs).
pub fn decode(pattern: &str) -> Keyed {
    if pattern.len() >= 8 && pattern.bytes().all(|b| b == b'.') {
        return Keyed::Error;
    }
    match pattern {
        "-...-" => return Keyed::Paragraph,
        ".-.-." => return Keyed::Text("<AR>"),
        ".-..." => return Keyed::Text("<AS>"),
        "-.-.-" => return Keyed::Text("<CT>"),
        "...-.-" => return Keyed::Text("<SK>"),
        "...-." => return Keyed::Text("<SN>"),
        "...---..." => return Keyed::Text("<SOS>"),
        "-...-.-" => return Keyed::Text("<BK>"),
        _ => {}
    }
    for (i, c) in KEYED.char_indices() {
        if code(c) == Some(pattern) {
            return Keyed::Text(&KEYED[i..i + c.len_utf8()]);
        }
    }
    Keyed::Unknown(Code::parse(pattern).unwrap_or(Code::EMPTY))
}

/// The decoder's options. Corrected when given, never refused
/// ([`DecoderOptions::checked`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecoderOptions {
    /// The unit the decoder expects before it has heard any tone, in
    /// milliseconds.
    pub start_unit_ms: f64,
    /// The silence that ends a character, in units.
    pub char_gap_units: f64,
    /// The silence that ends a word, in units.
    pub word_gap_units: f64,
    /// Give a word space when a word ends.
    pub auto_space: bool,
    /// How the decoder follows the hand: normal by default.
    pub patience: Patience,
    /// The tap letter pause, in milliseconds, for keys that send press
    /// and release together ([`crate::keyer::Keyer::tap`]): off (`None`)
    /// by default; [`DEFAULT_TAP_LETTER_PAUSE_MS`] when in use, within
    /// [`TAP_LETTER_PAUSE_RANGE_MS`]. While it is longer than the letter
    /// gap in milliseconds, a character ends only after this much
    /// silence, and the word gap in effect is longer by the same number
    /// of milliseconds, so a tapped letter is never followed at once by a
    /// word space ([`Decoder::gaps_in_effect_ms`]). Off, the decoder is
    /// unchanged.
    pub tap_letter_pause_ms: Option<f64>,
}

/// The tap letter pause when in use and not given, in milliseconds
/// ([`DecoderOptions::tap_letter_pause_ms`]).
pub const DEFAULT_TAP_LETTER_PAUSE_MS: f64 = 400.0;

/// The shortest and longest tap letter pause, in milliseconds
/// ([`DecoderOptions::tap_letter_pause_ms`]).
pub const TAP_LETTER_PAUSE_RANGE_MS: (f64, f64) = (150.0, 1500.0);

impl Default for DecoderOptions {
    fn default() -> Self {
        DecoderOptions {
            start_unit_ms: 60.0,
            char_gap_units: 2.0,
            word_gap_units: 5.0,
            auto_space: true,
            patience: Patience::Normal,
            tap_letter_pause_ms: None,
        }
    }
}

impl DecoderOptions {
    /// These options made safe: a start unit that is not a positive number
    /// becomes 60 ms, any other is kept within 20 to 300 ms; the character
    /// gap within 1.5 to 6 units (2 if not a number); the word gap within 4
    /// to 20 units (5 if not a number), and at least the character gap
    /// plus one; a tap letter pause, when on, within 150 to 1500 ms (400
    /// if not a number).
    #[must_use]
    pub fn checked(self) -> Self {
        let start_unit_ms = if self.start_unit_ms.is_finite() && self.start_unit_ms > 0.0 {
            self.start_unit_ms.clamp(MIN_UNIT_MS, MAX_UNIT_MS)
        } else {
            60.0
        };
        let char_gap_units = if self.char_gap_units.is_finite() {
            self.char_gap_units.clamp(1.5, 6.0)
        } else {
            2.0
        };
        let word_gap_units = if self.word_gap_units.is_finite() {
            self.word_gap_units.clamp(4.0, 20.0)
        } else {
            5.0
        }
        .max(char_gap_units + 1.0);
        let tap_letter_pause_ms = self.tap_letter_pause_ms.map(|ms| {
            if ms.is_finite() {
                ms.clamp(TAP_LETTER_PAUSE_RANGE_MS.0, TAP_LETTER_PAUSE_RANGE_MS.1)
            } else {
                DEFAULT_TAP_LETTER_PAUSE_MS
            }
        });
        DecoderOptions {
            start_unit_ms,
            char_gap_units,
            word_gap_units,
            auto_space: self.auto_space,
            patience: self.patience,
            tap_letter_pause_ms,
        }
    }
}

/// The recent tones a decoder heard, sorted by its learned boundary
/// ([`Decoder::tone_lengths`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneLengths {
    /// How many of the recent tones are dits.
    pub dits: usize,
    /// Their mean length, in milliseconds, if there are any.
    pub dit_ms: Option<f64>,
    /// How many are dahs.
    pub dahs: usize,
    /// Their mean length, in milliseconds, if there are any.
    pub dah_ms: Option<f64>,
}

/// The decoder (see the module docs).
#[derive(Clone, Debug)]
pub struct Decoder {
    /// The options in use, checked.
    options: DecoderOptions,
    /// The latest finite time given, 0 before any.
    latest_ms: f64,
    /// The time of the last edge taken.
    last_edge_ms: Option<f64>,
    /// Recent tone lengths, newest last.
    recent: VecDeque<f64>,
    /// The unit and the dit/dah boundary, learned.
    unit_ms: f64,
    boundary_ms: f64,
    /// The tones of the character under way.
    pending: Vec<f64>,
    /// The tone's start, while it is on.
    on_since: Option<f64>,
    /// The last tone's end.
    off_since: Option<f64>,
    /// A character was given since the last word space.
    in_word: bool,
    out: Vec<Decoded>,
}

impl Decoder {
    /// A decoder expecting `wpm` words per minute at first.
    pub fn new(wpm: u16) -> Self {
        let unit = 1200.0 / f64::from(wpm.clamp(crate::MIN_WPM, crate::MAX_WPM));
        Decoder::with_options(DecoderOptions {
            start_unit_ms: unit,
            ..DecoderOptions::default()
        })
    }

    /// A decoder with `options`, checked.
    pub fn with_options(options: DecoderOptions) -> Self {
        let options = options.checked();
        Decoder {
            options,
            latest_ms: 0.0,
            last_edge_ms: None,
            recent: VecDeque::with_capacity(HISTORY),
            unit_ms: options.start_unit_ms,
            boundary_ms: 2.0 * options.start_unit_ms,
            pending: Vec::new(),
            on_since: None,
            off_since: None,
            in_word: false,
            out: Vec::new(),
        }
    }

    /// The options in use.
    pub fn options(&self) -> DecoderOptions {
        self.options
    }

    /// New options, checked. The gaps apply from the next call. A new
    /// start unit forgets the speed learned and starts from it; the
    /// character under way is kept. A change of the word space switch
    /// drops a word space not yet given.
    pub fn set_options(&mut self, options: DecoderOptions) {
        let options = options.checked();
        if options.start_unit_ms != self.options.start_unit_ms {
            self.recent.clear();
            self.unit_ms = options.start_unit_ms;
            self.boundary_ms = 2.0 * options.start_unit_ms;
        }
        if options.auto_space != self.options.auto_space {
            self.in_word = false;
        }
        self.options = options;
    }

    /// New options, checked, as [`Decoder::set_options`], except that a new
    /// start unit does not forget the speed learned: it is kept for a
    /// later [`Decoder::set_options`] to compare with, and the learning
    /// goes on.
    pub fn set_options_keeping_learning(&mut self, options: DecoderOptions) {
        let options = options.checked();
        if options.auto_space != self.options.auto_space {
            self.in_word = false;
        }
        self.options = options;
    }

    /// The recent tones sorted as dits and dahs by the boundary learned,
    /// with their mean lengths: what the decoder measured of the hand.
    pub fn tone_lengths(&self) -> ToneLengths {
        let (mut dits, mut dit_sum, mut dahs, mut dah_sum) = (0, 0.0, 0, 0.0);
        for &len in &self.recent {
            if len < self.boundary_ms {
                dits += 1;
                dit_sum += len;
            } else {
                dahs += 1;
                dah_sum += len;
            }
        }
        ToneLengths {
            dits,
            dit_ms: (dits > 0).then(|| dit_sum / dits as f64),
            dahs,
            dah_ms: (dahs > 0).then(|| dah_sum / dahs as f64),
        }
    }

    /// The unit learned so far, in milliseconds.
    pub fn unit_ms(&self) -> f64 {
        self.unit_ms
    }

    /// The speed learned so far, in words per minute.
    pub fn wpm(&self) -> f64 {
        1200.0 / self.unit_ms
    }

    /// The tone went on or off at `at_ms`.
    pub fn tone(&mut self, on: bool, at_ms: f64) {
        let mut at_ms = if at_ms.is_finite() {
            at_ms
        } else {
            self.latest_ms
        };
        if let Some(last) = self.last_edge_ms {
            at_ms = at_ms.max(last);
        }
        self.latest_ms = self.latest_ms.max(at_ms);
        self.advance(at_ms);
        self.last_edge_ms = Some(at_ms);
        match (on, self.on_since) {
            (true, None) => {
                self.on_since = Some(at_ms);
                self.off_since = None;
            }
            (false, Some(start)) => {
                self.on_since = None;
                self.off_since = Some(at_ms);
                let len = (at_ms - start).max(0.0);
                // Bounded across calls: past the limit a character is
                // already the error sign, and a `Code` keeps 32 elements.
                if self.pending.len() < MAX_PENDING {
                    self.pending.push(len);
                }
                // A patience changed to a shorter history drops the
                // oldest tones here.
                while self.recent.len() >= self.options.patience.history() {
                    self.recent.pop_front();
                }
                self.recent.push_back(len);
                self.learn();
            }
            _ => {}
        }
    }

    /// Learns the boundary and the unit from the recent tones.
    fn learn(&mut self) {
        let mut sorted: Vec<f64> = self.recent.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        let split = sorted
            .windows(2)
            .filter(|w| w[0] > 0.0)
            .map(|w| (w[1] / w[0], w[0], w[1]))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let split_ratio = self.options.patience.split_ratio();
        if let Some((ratio, short, long)) = split
            && ratio >= split_ratio
        {
            self.boundary_ms = (short * long).sqrt();
        }
        let dits: Vec<f64> = sorted
            .iter()
            .copied()
            .filter(|l| *l < self.boundary_ms)
            .collect();
        let unit = if dits.is_empty() {
            let dahs = &sorted;
            dahs.iter().sum::<f64>() / dahs.len().max(1) as f64 / 3.0
        } else {
            dits.iter().sum::<f64>() / dits.len() as f64
        };
        self.unit_ms = unit.clamp(MIN_UNIT_MS, MAX_UNIT_MS);
        // With one kind of tone only, the boundary follows the unit.
        if split.is_none_or(|(r, _, _)| r < split_ratio) {
            self.boundary_ms = 2.0 * self.unit_ms;
        }
    }

    /// Ends characters and words whose silence has lasted long enough by
    /// `now_ms`.
    pub fn advance(&mut self, now_ms: f64) {
        if !now_ms.is_finite() || self.last_edge_ms.is_some_and(|last| now_ms < last) {
            return;
        }
        self.latest_ms = self.latest_ms.max(now_ms);
        let Some(off) = self.off_since else {
            return;
        };
        let silent = now_ms - off;
        let (letter_gap, word_gap) = self.gaps_in_effect_ms();
        if !self.pending.is_empty() && silent >= letter_gap {
            let pattern: String = self
                .pending
                .drain(..)
                .map(|l| if l < self.boundary_ms { '.' } else { '-' })
                .collect();
            self.out.push(Decoded::Char(decode(&pattern)));
            self.in_word = true;
        }
        if self.pending.is_empty() && self.in_word && self.options.auto_space && silent >= word_gap
        {
            self.in_word = false;
            self.out.push(Decoded::WordSpace);
        }
    }

    /// The silences that end a character and a word now, in
    /// milliseconds: the gaps in units at the unit learned, or, while the
    /// tap letter pause ([`DecoderOptions::tap_letter_pause_ms`]) is
    /// longer than the letter gap, that pause and the word gap lengthened
    /// by the same number of milliseconds.
    pub fn gaps_in_effect_ms(&self) -> (f64, f64) {
        let letter = self.options.char_gap_units * self.unit_ms;
        let word = self.options.word_gap_units * self.unit_ms;
        match self.options.tap_letter_pause_ms {
            Some(pause) if pause > letter => (pause, word + (pause - letter)),
            _ => (letter, word),
        }
    }

    /// When silence next ends a character or a word, if it will.
    pub fn next_deadline(&self) -> Option<f64> {
        let off = self.off_since?;
        let (letter_gap, word_gap) = self.gaps_in_effect_ms();
        if !self.pending.is_empty() {
            Some(off + letter_gap)
        } else if self.in_word && self.options.auto_space {
            Some(off + word_gap)
        } else {
            None
        }
    }

    /// What was decoded since the last call, in order.
    pub fn take(&mut self) -> Vec<Decoded> {
        std::mem::take(&mut self.out)
    }

    /// Keying ends: the tones of the character under way are decoded as
    /// one character now, without waiting for its gap (a tone still on
    /// is not counted). Then the decoder is idle, as after
    /// [`Decoder::clear`], keeping what was decoded for [`Decoder::take`].
    pub fn finish(&mut self) {
        if !self.pending.is_empty() {
            let pattern: String = self
                .pending
                .drain(..)
                .map(|l| if l < self.boundary_ms { '.' } else { '-' })
                .collect();
            self.out.push(Decoded::Char(decode(&pattern)));
        }
        self.pending.clear();
        self.on_since = None;
        self.off_since = None;
        self.in_word = false;
    }

    /// The character under way, as it would be sorted now, by the same
    /// rule as [`Decoder::finish`]: the tones heard so far, each a dit or
    /// a dah by the boundary learned so far (a tone still on is not
    /// counted). `None` when no tone of a character has ended. At most the
    /// first 32 elements.
    pub fn pending_code(&self) -> Option<Code> {
        if self.pending.is_empty() {
            return None;
        }
        let mut code = Code::EMPTY;
        for &len in &self.pending {
            match code.with(len >= self.boundary_ms) {
                Some(next) => code = next,
                None => break,
            }
        }
        Some(code)
    }

    /// Forgets the character under way (keying stopped); the speed
    /// learned stays.
    pub fn clear(&mut self) {
        self.pending.clear();
        self.on_since = None;
        self.off_since = None;
        self.in_word = false;
        self.out.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyer::{Input, Keyer, KeyerMode, KeyerOptions};

    #[test]
    fn codes_decode_to_their_text() {
        assert_eq!(decode(".-"), Keyed::Text("a"));
        assert_eq!(decode("--.."), Keyed::Text("z"));
        assert_eq!(decode("-----"), Keyed::Text("0"));
        assert_eq!(decode(".-.-.-"), Keyed::Text("."));
        assert_eq!(decode("..--.."), Keyed::Text("?"));
        assert_eq!(decode("..-.."), Keyed::Text("é"));
        assert_eq!(decode("-.--."), Keyed::Text("("));
        assert_eq!(decode(".-.-."), Keyed::Text("<AR>"));
        assert_eq!(decode("...-.-"), Keyed::Text("<SK>"));
        assert_eq!(decode(".-..."), Keyed::Text("<AS>"));
        assert_eq!(decode("-...-"), Keyed::Paragraph);
        assert_eq!(decode("........"), Keyed::Error);
        assert_eq!(decode("..........."), Keyed::Error);
        assert!(matches!(decode("......"), Keyed::Unknown(_)));
        assert!(matches!(decode("--..-"), Keyed::Unknown(_)));
    }

    /// A tiny random number generator, so jitter is the same every run.
    struct Lcg(u64);

    impl Lcg {
        /// A number in `[-1, 1)`.
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
        }
    }

    /// Keys `text` by hand at `wpm`, every length off by up to `jitter`
    /// (a fraction), and decodes it starting from `start_wpm`.
    fn hand_keyed(text: &str, wpm: f64, jitter: f64, start_wpm: u16, seed: u64) -> String {
        let mut d = Decoder::new(start_wpm);
        key_by_hand(&mut d, text, wpm, (jitter, jitter), &mut Lcg(seed));
        render(&d.take())
    }

    /// Keys `text` by hand at `wpm` into `d`, the tones off by up to
    /// `jitter.0` and the gaps by up to `jitter.1` (fractions), and runs
    /// `d` on until the last word has ended.
    fn key_by_hand(d: &mut Decoder, text: &str, wpm: f64, jitter: (f64, f64), rng: &mut Lcg) {
        let unit = 1200.0 / wpm;
        let mut t = d.latest_ms.max(0.0) + 1000.0;
        let mut len = |units: f64, j: f64| units * unit * (1.0 + j * rng.next());
        for word in text.split(' ') {
            for (ci, c) in word.chars().enumerate() {
                if ci > 0 {
                    t += len(3.0, jitter.1);
                }
                let pattern = code(c).unwrap_or("");
                for (ei, e) in pattern.chars().enumerate() {
                    if ei > 0 {
                        t += len(1.0, jitter.1);
                    }
                    d.tone(true, t);
                    t += len(if e == '-' { 3.0 } else { 1.0 }, jitter.0);
                    d.tone(false, t);
                }
            }
            t += len(7.0, jitter.1);
            d.advance(t);
        }
        d.advance(t + 100.0 * unit);
    }

    /// A decoder at `patience`, expecting `start_wpm` at first.
    fn patient(patience: Patience, start_wpm: f64) -> Decoder {
        Decoder::with_options(DecoderOptions {
            start_unit_ms: 1200.0 / start_wpm,
            patience,
            ..DecoderOptions::default()
        })
    }

    /// The 400 fixed seeds of the loose test, each with its speed (5 to 25
    /// words per minute): how many decode `CQ CQ DE TEST 73` exactly at
    /// `patience`, with tones wandering 35 percent and gaps 20.
    fn loose_hand_right(patience: Patience) -> usize {
        (1..=400u64)
            .filter(|seed| {
                let wpm = 5.0 + (seed % 21) as f64;
                let mut d = patient(patience, 20.0);
                key_by_hand(
                    &mut d,
                    "CQ CQ DE TEST 73",
                    wpm,
                    (0.35, 0.2),
                    &mut Lcg(*seed),
                );
                render(&d.take()) == "cq cq de test 73 "
            })
            .count()
    }

    /// After `PARIS PARIS` at 12 words per minute, `THE QUICK BROWN FOX`
    /// at 20, keyed exactly: how many letters of the second text decode
    /// wrong before the rest all decode right (the letters it takes to
    /// follow the jump).
    fn letters_to_follow_a_jump(patience: Patience) -> usize {
        let mut d = patient(patience, 12.0);
        let mut rng = Lcg(1);
        key_by_hand(&mut d, "PARIS PARIS", 12.0, (0.0, 0.0), &mut rng);
        assert_eq!(render(&d.take()), "paris paris ", "{patience:?}");
        let after = "THE QUICK BROWN FOX";
        key_by_hand(&mut d, after, 20.0, (0.0, 0.0), &mut rng);
        let got: Vec<char> = render(&d.take()).chars().filter(|c| *c != ' ').collect();
        let want: Vec<char> = after.to_lowercase().chars().filter(|c| *c != ' ').collect();
        (0..=want.len())
            .find(|k| got.ends_with(&want[*k..]))
            .unwrap_or(want.len())
    }

    #[test]
    fn loose_patience_decodes_a_wandering_hand() {
        // Tones wandering 35 percent, gaps 20, 5 to 25 words per minute,
        // 400 fixed seeds: loose decodes 352 exactly, normal 223.
        let normal = loose_hand_right(Patience::Normal);
        let loose = loose_hand_right(Patience::Loose);
        assert!(loose >= 320, "loose {loose} of 400");
        assert!(loose >= normal + 80, "loose {loose}, normal {normal}");
    }

    #[test]
    fn steady_patience_follows_a_change_of_speed_sooner() {
        // From 12 to 20 words per minute: steady 2 letters, normal 3.
        let steady = letters_to_follow_a_jump(Patience::Steady);
        let normal = letters_to_follow_a_jump(Patience::Normal);
        assert!(steady < normal, "steady {steady}, normal {normal}");
        // And it passes the 20 percent test of the normal decoder.
        for (wpm, seed) in [
            (5.0, 2),
            (10.0, 3),
            (15.0, 4),
            (20.0, 5),
            (25.0, 6),
            (30.0, 7),
        ] {
            let mut d = patient(Patience::Steady, 20.0);
            key_by_hand(&mut d, "CQ CQ DE TEST 73", wpm, (0.2, 0.2), &mut Lcg(seed));
            assert_eq!(render(&d.take()), "cq cq de test 73 ", "{wpm}");
        }
    }

    #[test]
    fn normal_patience_is_todays_decoder() {
        assert_eq!(Patience::default(), Patience::Normal);
        assert_eq!(DecoderOptions::default().patience, Patience::Normal);
        assert_eq!(Patience::Normal.history(), HISTORY);
        assert_eq!(Patience::Normal.split_ratio(), SPLIT_RATIO);
        // The same keying, through the default decoder and one set to
        // normal by hand, gives the same out and the same speed.
        let mut a = Decoder::new(20);
        let mut b = patient(Patience::Normal, 20.0);
        key_by_hand(&mut a, "PARIS 73", 18.0, (0.3, 0.2), &mut Lcg(11));
        key_by_hand(&mut b, "PARIS 73", 18.0, (0.3, 0.2), &mut Lcg(11));
        assert_eq!(a.take(), b.take());
        assert_eq!(a.unit_ms(), b.unit_ms());
    }

    #[test]
    fn a_shorter_history_drops_the_oldest_tones() {
        let mut d = Decoder::new(20);
        key_by_hand(&mut d, "PARIS PARIS", 20.0, (0.0, 0.0), &mut Lcg(1));
        let heard = d.tone_lengths();
        assert_eq!(heard.dits + heard.dahs, HISTORY);
        d.set_options(DecoderOptions {
            patience: Patience::Steady,
            ..d.options()
        });
        key_by_hand(&mut d, "E", 20.0, (0.0, 0.0), &mut Lcg(1));
        let heard = d.tone_lengths();
        assert_eq!(heard.dits + heard.dahs, STEADY_HISTORY);
    }

    fn render(out: &[Decoded]) -> String {
        out.iter()
            .map(|o| match o {
                Decoded::Char(Keyed::Text(s)) => (*s).to_owned(),
                Decoded::Char(Keyed::Paragraph) => "\n".to_owned(),
                Decoded::Char(Keyed::Error) => "#".to_owned(),
                Decoded::Char(Keyed::Unknown(_)) => "*".to_owned(),
                Decoded::WordSpace => " ".to_owned(),
            })
            .collect()
    }

    #[test]
    fn exact_keying_decodes_at_the_expected_speed() {
        assert_eq!(hand_keyed("PARIS PARIS", 20.0, 0.0, 20, 1), "paris paris ");
    }

    #[test]
    fn straight_key_decodes_at_several_speeds_with_jitter() {
        let text = "CQ CQ DE TEST 73";
        let want = "cq cq de test 73 ";
        for (wpm, seed) in [
            (5.0, 2),
            (10.0, 3),
            (15.0, 4),
            (20.0, 5),
            (25.0, 6),
            (30.0, 7),
        ] {
            assert_eq!(
                hand_keyed(text, wpm, 0.2, 20, seed),
                want,
                "{wpm} words per minute"
            );
        }
    }

    #[test]
    fn the_decoder_adapts_from_a_wrong_starting_speed() {
        // Starting at 20, the operator keys at 35 and at 8. The first
        // character may decode wrong; from there on it follows.
        let fast = hand_keyed("PARIS PARIS QRL", 35.0, 0.15, 20, 8);
        assert!(fast.ends_with("paris qrl "), "{fast}");
        let slow = hand_keyed("PARIS PARIS QRL", 8.0, 0.15, 20, 9);
        assert!(slow.ends_with("paris qrl "), "{slow}");
    }

    #[test]
    fn the_speed_is_learned() {
        let mut d = Decoder::new(20);
        let unit = 1200.0 / 30.0;
        let mut t = 0.0;
        for e in [1.0, 3.0, 1.0, 3.0] {
            d.tone(true, t);
            t += e * unit;
            d.tone(false, t);
            t += unit;
        }
        assert!((d.wpm() - 30.0).abs() < 0.01, "{}", d.wpm());
    }

    #[test]
    fn prosigns_and_the_error_sign_come_through() {
        assert_eq!(hand_keyed("= +", 20.0, 0.1, 20, 10), "\n <AR> ");
        let mut d = Decoder::new(20);
        let mut t = 0.0;
        for _ in 0..8 {
            d.tone(true, t);
            t += 60.0;
            d.tone(false, t);
            t += 60.0;
        }
        d.advance(t + 1000.0);
        assert_eq!(d.take(), [Decoded::Char(Keyed::Error), Decoded::WordSpace]);
    }

    #[test]
    fn deadlines_say_when_silence_ends_a_character_and_a_word() {
        let mut d = Decoder::new(20);
        assert_eq!(d.next_deadline(), None);
        d.tone(true, 0.0);
        assert_eq!(d.next_deadline(), None);
        d.tone(false, 60.0);
        assert_eq!(d.next_deadline(), Some(180.0));
        d.advance(180.0);
        assert_eq!(d.take(), [Decoded::Char(Keyed::Text("e"))]);
        assert_eq!(d.next_deadline(), Some(360.0));
        d.advance(360.0);
        assert_eq!(d.take(), [Decoded::WordSpace]);
        assert_eq!(d.next_deadline(), None);
    }

    #[test]
    fn finish_decodes_the_character_under_way() {
        let mut d = Decoder::new(20);
        d.tone(true, 0.0);
        d.tone(false, 60.0);
        d.tone(true, 120.0);
        d.tone(false, 300.0);
        // Its gap has not ended, and a third tone is still on.
        d.tone(true, 360.0);
        d.finish();
        assert_eq!(d.take(), [Decoded::Char(Keyed::Text("a"))]);
        assert_eq!(d.next_deadline(), None);
        // Nothing under way: nothing given.
        d.finish();
        assert!(d.take().is_empty());
    }

    #[test]
    fn an_iambic_keyer_decodes_exactly() {
        // CQ on a paddle in mode B at 25 words per minute.
        let opts = KeyerOptions::at_wpm(KeyerMode::IambicB, 25);
        let u = opts.unit_ms;
        let mut k = Keyer::new(opts);
        let mut d = Decoder::new(25);
        let feed = |k: &mut Keyer, d: &mut Decoder, to: f64| {
            k.advance(to);
            for e in k.take_edges() {
                d.tone(e.on, e.at_ms);
            }
            d.advance(to);
        };
        // C: squeeze, dah first. Dah 0 to 3, dit 4 to 5; dah released at
        // 5.5, but the dit was squeezed, so mode B adds the dah (6 to 9);
        // dit still held, so a dit (10 to 11), released during it.
        k.input(Input::Dah, true, 0.0);
        k.input(Input::Dit, true, 0.5 * u);
        feed(&mut k, &mut d, 5.5 * u);
        k.input(Input::Dah, false, 5.5 * u);
        feed(&mut k, &mut d, 10.5 * u);
        k.input(Input::Dit, false, 10.5 * u);
        feed(&mut k, &mut d, 14.0 * u);
        // Q, from 14: dah held through two dahs; dit tapped during the
        // second, sent from memory; dah still held, so a dah; released
        // during it.
        let t0 = 14.0 * u;
        k.input(Input::Dah, true, t0);
        feed(&mut k, &mut d, t0 + 4.5 * u);
        k.input(Input::Dit, true, t0 + 4.5 * u);
        k.input(Input::Dit, false, t0 + 4.8 * u);
        feed(&mut k, &mut d, t0 + 8.5 * u);
        k.input(Input::Dah, false, t0 + 10.5 * u);
        feed(&mut k, &mut d, t0 + 40.0 * u);
        assert_eq!(render(&d.take()), "cq ");
    }

    /// Feeds tones of `lens` units (a unit of 60 ms), one unit apart,
    /// from `t`, and gives the time after the last.
    fn key(d: &mut Decoder, mut t: f64, lens: &[f64]) -> f64 {
        for (i, l) in lens.iter().enumerate() {
            if i > 0 {
                t += 60.0;
            }
            d.tone(true, t);
            t += l * 60.0;
            d.tone(false, t);
        }
        t
    }

    #[test]
    fn decoder_options_are_corrected() {
        let o = DecoderOptions {
            start_unit_ms: 0.0,
            char_gap_units: f64::NAN,
            word_gap_units: f64::INFINITY,
            auto_space: false,
            patience: Patience::Loose,
            tap_letter_pause_ms: None,
        }
        .checked();
        assert_eq!(o.patience, Patience::Loose);
        assert_eq!(
            (
                o.start_unit_ms,
                o.char_gap_units,
                o.word_gap_units,
                o.auto_space
            ),
            (60.0, 2.0, 5.0, false)
        );
        let o = DecoderOptions {
            start_unit_ms: 1000.0,
            char_gap_units: 5.5,
            word_gap_units: 4.0,
            auto_space: true,
            patience: Patience::Normal,
            tap_letter_pause_ms: None,
        }
        .checked();
        assert_eq!(o.start_unit_ms, 300.0);
        assert_eq!(o.word_gap_units, 6.5);
        let o = DecoderOptions {
            start_unit_ms: 1.0,
            char_gap_units: 0.0,
            word_gap_units: 100.0,
            auto_space: true,
            patience: Patience::Steady,
            tap_letter_pause_ms: None,
        }
        .checked();
        assert_eq!(
            (o.start_unit_ms, o.char_gap_units, o.word_gap_units),
            (20.0, 1.5, 20.0)
        );
        assert_eq!(
            DecoderOptions::default().checked(),
            DecoderOptions::default()
        );
    }

    #[test]
    fn the_character_gap_is_an_option() {
        let mut d = Decoder::with_options(DecoderOptions {
            char_gap_units: 4.0,
            ..DecoderOptions::default()
        });
        let t = key(&mut d, 0.0, &[1.0]);
        d.advance(t + 3.0 * 60.0);
        assert!(d.take().is_empty());
        assert_eq!(d.next_deadline(), Some(t + 4.0 * 60.0));
        d.advance(t + 4.0 * 60.0);
        assert_eq!(d.take(), [Decoded::Char(Keyed::Text("e"))]);
    }

    /// The letter gap: the same keying is two letters at today's 2.0 and
    /// one at 4.0, and the word gap in effect stays at least one unit
    /// above it.
    #[test]
    fn the_letter_gap_joins_or_splits_letters() {
        let keyed = |char_gap_units: f64| {
            let mut d = Decoder::with_options(DecoderOptions {
                char_gap_units,
                ..DecoderOptions::default()
            });
            // Two dits three units apart.
            let t = key(&mut d, 0.0, &[1.0]);
            let t = key(&mut d, t + 2.0 * 60.0, &[1.0]);
            d.advance(t + 1000.0 * 60.0);
            render(&d.take())
        };
        assert_eq!(keyed(2.0), "ee ");
        assert_eq!(keyed(4.0), "i ");
        let in_effect = |char_gap_units: f64, word_gap_units: f64| {
            DecoderOptions {
                char_gap_units,
                word_gap_units,
                ..DecoderOptions::default()
            }
            .checked()
            .word_gap_units
        };
        assert_eq!(in_effect(2.0, 5.0), 5.0);
        assert_eq!(in_effect(4.5, 5.0), 5.5);
        assert_eq!(in_effect(6.0, 4.0), 7.0);
        assert_eq!(DecoderOptions::default().char_gap_units, 2.0);
    }

    #[test]
    fn the_word_gap_is_an_option() {
        let mut d = Decoder::with_options(DecoderOptions {
            word_gap_units: 8.0,
            ..DecoderOptions::default()
        });
        let t = key(&mut d, 0.0, &[1.0]);
        d.advance(t + 7.0 * 60.0);
        assert_eq!(d.take(), [Decoded::Char(Keyed::Text("e"))]);
        d.advance(t + 8.0 * 60.0);
        assert_eq!(d.take(), [Decoded::WordSpace]);
    }

    #[test]
    fn no_word_space_with_automatic_spaces_off() {
        let mut d = Decoder::with_options(DecoderOptions {
            auto_space: false,
            ..DecoderOptions::default()
        });
        let t = key(&mut d, 0.0, &[1.0]);
        d.advance(t + 2.0 * 60.0);
        assert_eq!(d.next_deadline(), None);
        d.advance(t + 1000.0 * 60.0);
        assert_eq!(d.take(), [Decoded::Char(Keyed::Text("e"))]);
        assert_eq!(d.next_deadline(), None);
    }

    #[test]
    fn a_new_start_unit_restarts_learning() {
        let mut d = Decoder::new(20);
        // Learn 30 words per minute.
        let mut t = 0.0;
        for e in [1.0, 3.0, 1.0, 3.0] {
            d.tone(true, t);
            t += e * 40.0;
            d.tone(false, t);
            t += 40.0;
        }
        assert!((d.wpm() - 30.0).abs() < 0.01);
        d.set_options(DecoderOptions {
            start_unit_ms: 100.0,
            ..DecoderOptions::default()
        });
        assert_eq!(d.unit_ms(), 100.0);
        // The history was emptied: one dit of 90 ms gives a unit of 90,
        // which the old 40 and 120 ms tones would pull elsewhere.
        d.tone(true, t + 1000.0);
        d.tone(false, t + 1090.0);
        assert!((d.unit_ms() - 90.0).abs() < 1e-9, "{}", d.unit_ms());
        // The same start unit again keeps what is learned.
        d.set_options(DecoderOptions {
            start_unit_ms: 100.0,
            ..DecoderOptions::default()
        });
        assert!((d.unit_ms() - 90.0).abs() < 1e-9, "{}", d.unit_ms());
    }

    #[test]
    fn an_unknown_code_carries_its_pattern() {
        assert_eq!(
            decode("--..-"),
            Keyed::Unknown(Code::parse("--..-").unwrap_or(Code::EMPTY))
        );
        // Keyed by tones, the decoder builds the code from them.
        let mut d = Decoder::new(20);
        let t = key(&mut d, 0.0, &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
        d.advance(t + 1000.0);
        let out = d.take();
        let Some(Decoded::Char(Keyed::Unknown(code))) = out.first() else {
            panic!("{out:?}");
        };
        assert_eq!(code.to_string(), "......");
        let t = key(&mut d, t + 2000.0, &[3.0, 1.0, 3.0, 3.0, 1.0, 1.0]);
        d.advance(t + 1000.0);
        let out = d.take();
        let Some(Decoded::Char(Keyed::Unknown(code))) = out.first() else {
            panic!("{out:?}");
        };
        assert_eq!(code.to_string(), "-.--..");
    }

    #[test]
    fn a_character_under_way_is_bounded() {
        // Tones a unit apart, over many calls, never end a character.
        let mut d = Decoder::new(20);
        let mut t = 0.0;
        for _ in 0..10_000 {
            d.tone(true, t);
            d.advance(t + 30.0);
            t += 60.0;
            d.tone(false, t);
            t += 60.0;
        }
        assert!(d.pending.len() <= MAX_PENDING, "{}", d.pending.len());
        d.advance(t + 1000.0);
        assert_eq!(d.take().first(), Some(&Decoded::Char(Keyed::Error)));
    }

    #[test]
    fn other_changes_keep_the_learned_speed() {
        let mut d = Decoder::new(20);
        let mut t = 0.0;
        for e in [1.0, 3.0, 1.0, 3.0] {
            d.tone(true, t);
            t += e * 40.0;
            d.tone(false, t);
            t += 40.0;
        }
        let start = d.options().start_unit_ms;
        d.set_options(DecoderOptions {
            start_unit_ms: start,
            word_gap_units: 9.0,
            auto_space: false,
            ..DecoderOptions::default()
        });
        assert!((d.wpm() - 30.0).abs() < 0.01);
        assert_eq!(d.options().word_gap_units, 9.0);
    }

    /// The code tree follows the hand: the path so far, then none once the
    /// character has ended.
    #[test]
    fn pending_code_is_the_path_so_far() {
        let mut d = Decoder::new(20);
        assert_eq!(d.pending_code(), None);
        let t = key(&mut d, 0.0, &[3.0, 1.0]);
        assert_eq!(d.pending_code(), Code::parse("-."));
        let t = key(&mut d, t + 60.0, &[3.0]);
        assert_eq!(d.pending_code(), Code::parse("-.-"));
        d.advance(t + 3.0 * 60.0);
        assert_eq!(d.take(), [Decoded::Char(Keyed::Text("k"))]);
        assert_eq!(d.pending_code(), None);
    }

    /// The whole path is sorted again as the boundary is learned: a first
    /// tone heard as a dah becomes a dit once a much longer tone follows.
    #[test]
    fn pending_code_follows_a_changed_boundary() {
        let mut d = Decoder::new(20);
        let t = key(&mut d, 0.0, &[130.0 / 60.0]);
        assert_eq!(d.pending_code(), Code::parse("-"), "130 ms is past 120");
        key(&mut d, t + 60.0, &[390.0 / 60.0]);
        assert_eq!(d.pending_code(), Code::parse(".-"), "now a dit, then a dah");
    }

    /// For the same tones, the path and the character `finish` gives agree.
    #[test]
    fn pending_code_sorts_as_finish_does() {
        for lens in [
            &[1.0, 3.0, 1.0, 1.0][..],
            &[3.0, 3.0, 1.0][..],
            &[1.2, 0.8, 3.4, 2.9, 1.1][..],
            &[1.0; 9][..],
        ] {
            let mut d = Decoder::new(20);
            key(&mut d, 0.0, lens);
            let path = d.pending_code().expect("tones were heard");
            d.finish();
            assert_eq!(
                d.take(),
                [Decoded::Char(decode(&path.to_string()))],
                "{lens:?}"
            );
        }
    }

    #[test]
    fn a_changed_space_switch_drops_a_pending_word_space() {
        let mut d = Decoder::new(20);
        let t = key(&mut d, 0.0, &[1.0]);
        d.advance(t + 2.0 * 60.0);
        d.set_options(DecoderOptions {
            start_unit_ms: 60.0,
            auto_space: false,
            ..DecoderOptions::default()
        });
        d.set_options(DecoderOptions {
            start_unit_ms: 60.0,
            ..DecoderOptions::default()
        });
        d.advance(t + 100.0 * 60.0);
        assert_eq!(d.take(), [Decoded::Char(Keyed::Text("e"))]);
    }

    #[test]
    fn times_that_are_not_numbers_do_no_harm() {
        let mut d = Decoder::new(20);
        d.tone(true, f64::NAN);
        d.tone(false, 60.0);
        d.advance(f64::NAN);
        d.advance(f64::INFINITY);
        assert!(d.take().is_empty());
        // An edge earlier than the last is taken at the last.
        d.tone(true, 30.0);
        d.tone(false, f64::NAN);
        // Earlier than the last edge: nothing.
        d.advance(10.0);
        assert!(d.take().is_empty());
        d.advance(1000.0);
        // One character of two tones (the second of no length), then a
        // word space.
        let out = d.take();
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(matches!(out[0], Decoded::Char(Keyed::Text(_))), "{out:?}");
        assert_eq!(out[1], Decoded::WordSpace);
        assert!(d.next_deadline().is_none_or(f64::is_finite));
    }

    #[test]
    fn sos_and_bk_are_keyed() {
        assert_eq!(decode("...---..."), Keyed::Text("<SOS>"));
        assert_eq!(decode("-...-.-"), Keyed::Text("<BK>"));
    }

    #[test]
    fn ka_is_keyed_as_ct() {
        assert_eq!(
            decode(crate::table::prosign("KA").unwrap_or("")),
            Keyed::Text("<CT>")
        );
    }

    #[test]
    fn accented_letters_are_keyed_in_lower_case() {
        for (pattern, want) in [
            (".-.-", "ä"),
            ("---.", "ö"),
            ("..--", "ü"),
            ("--.--", "ñ"),
            ("-.-..", "ç"),
            (".-..-", "è"),
            (".--.-", "à"),
            ("..-..", "é"),
        ] {
            assert_eq!(decode(pattern), Keyed::Text(want), "{pattern}");
        }
    }

    /// The letter the code À and Å share types (the owner's question 6;
    /// the default is à).
    const SHARED_LETTER: &str = "à";

    #[test]
    fn the_shared_code_types_the_one_letter_ruled() {
        assert_eq!(decode(".--.-"), Keyed::Text(SHARED_LETTER));
        assert_eq!(code('å'), code('à'));
    }

    #[test]
    fn every_keyed_code_types_what_was_sent() {
        for c in KEYED.chars().chain(crate::table::SENT_ONLY.iter().copied()) {
            let Some(pattern) = code(c) else {
                panic!("{c} has no code");
            };
            let got = decode(pattern);
            let want = match c {
                '=' => Keyed::Paragraph,
                '+' => Keyed::Text("<AR>"),
                '&' => Keyed::Text("<AS>"),
                'å' => Keyed::Text(SHARED_LETTER),
                _ => {
                    let lower = c.to_lowercase().to_string();
                    assert!(matches!(got, Keyed::Text(s) if s == lower), "{c}: {got:?}");
                    continue;
                }
            };
            assert_eq!(got, want, "{c}");
        }
    }

    #[test]
    fn codes_parse_and_walk() {
        assert_eq!(Code::parse(""), None);
        assert_eq!(Code::parse("  "), None);
        assert_eq!(Code::parse(".x-"), None);
        let Some(c) = Code::parse(". .-") else {
            panic!("no code");
        };
        assert_eq!(c.elements(), 3);
        assert!(!c.is_dah(0) && !c.is_dah(1) && c.is_dah(2) && !c.is_dah(3));
        assert_eq!(c.to_string(), "..-");
        assert_eq!(Code::EMPTY.elements(), 0);
        assert_eq!(Code::EMPTY.to_string(), "");
        assert_eq!(Code::EMPTY.parent(), None);
        assert_eq!(
            Code::EMPTY.with(true).map(|c| c.to_string()).as_deref(),
            Some("-")
        );
        assert_eq!(c.parent().map(|p| p.to_string()).as_deref(), Some(".."));
        assert_eq!(c.parent().and_then(|p| p.with(true)), Some(c));
        // 32 elements at most; a longer pattern keeps its first 32.
        let long = "-".repeat(40);
        let Some(l) = Code::parse(&long) else {
            panic!("no code");
        };
        assert_eq!(l.elements(), 32);
        assert_eq!(l.with(false), None);
        assert_eq!(l.parent().map(Code::elements), Some(31));
        assert!(l.is_dah(31));
        assert_eq!(l.to_string(), "-".repeat(32));
    }

    /// A decoder at the default 60 ms unit with a tap letter pause.
    fn tapped(pause_ms: Option<f64>) -> Decoder {
        Decoder::with_options(DecoderOptions {
            tap_letter_pause_ms: pause_ms,
            ..DecoderOptions::default()
        })
    }

    #[test]
    fn the_tap_letter_pause_is_kept_in_range() {
        let pause = |ms: Option<f64>| {
            DecoderOptions {
                tap_letter_pause_ms: ms,
                ..DecoderOptions::default()
            }
            .checked()
            .tap_letter_pause_ms
        };
        assert_eq!(pause(None), None);
        assert_eq!(pause(Some(10.0)), Some(150.0));
        assert_eq!(pause(Some(5000.0)), Some(1500.0));
        assert_eq!(pause(Some(400.0)), Some(400.0));
        assert_eq!(pause(Some(f64::NAN)), Some(DEFAULT_TAP_LETTER_PAUSE_MS));
        assert_eq!(DecoderOptions::default().tap_letter_pause_ms, None);
    }

    #[test]
    fn the_tap_letter_pause_lengthens_both_gaps_by_the_same_time() {
        // Off: the gaps in units, as before.
        assert_eq!(tapped(None).gaps_in_effect_ms(), (120.0, 300.0));
        // 400 ms over a letter gap of 120: the word gap grows by 280.
        assert_eq!(tapped(Some(400.0)).gaps_in_effect_ms(), (400.0, 580.0));
        // 150 ms: the word gap grows by 30.
        assert_eq!(tapped(Some(150.0)).gaps_in_effect_ms(), (150.0, 330.0));
        // A pause no longer than the letter gap (480 ms at a unit of 240)
        // changes nothing.
        let slow = Decoder::with_options(DecoderOptions {
            start_unit_ms: 240.0,
            tap_letter_pause_ms: Some(400.0),
            ..DecoderOptions::default()
        });
        assert_eq!(slow.gaps_in_effect_ms(), (480.0, 1200.0));
    }

    #[test]
    fn a_letter_ends_after_the_tap_letter_pause_with_no_space_at_once() {
        let mut d = tapped(Some(400.0));
        let t = key(&mut d, 0.0, &[1.0, 3.0, 1.0]);
        assert_eq!(d.next_deadline(), Some(t + 400.0));
        d.advance(t + 399.0);
        assert!(d.take().is_empty());
        d.advance(t + 400.0);
        assert_eq!(d.take(), [Decoded::Char(Keyed::Text("r"))]);
        // The word space comes 580 ms after the tone, not at once.
        assert_eq!(d.next_deadline(), Some(t + 580.0));
        d.advance(t + 579.0);
        assert!(d.take().is_empty());
        d.advance(t + 580.0);
        assert_eq!(d.take(), [Decoded::WordSpace]);
        // Off, the same tones end the letter at two units.
        let mut d = tapped(None);
        let t = key(&mut d, 0.0, &[1.0, 3.0, 1.0]);
        assert_eq!(d.next_deadline(), Some(t + 120.0));
    }
}
