//! The keyer and the decoder on one virtual clock.
//!
//! [`KeyingCore`] holds every rule of keying time in one place: contacts
//! go to the [`Keyer`], each tone edge it gives goes to the [`Decoder`]
//! with its decoder time ([`ToneEdge::decode_ms`]), and the decoder is
//! run to the same time. It has no clock of its own, no thread and no
//! device, so tests step it with plain numbers, and the app's keying
//! thread hands it one time for each pass.

use crate::decode::{Decoded, Decoder, DecoderOptions};
use crate::keyer::{Element, Input, Keyer, KeyerOptions, ToneEdge, ToneMade};

/// The keyer and the decoder on one virtual clock (see the module docs).
///
/// Beside the decoder, a second one hears only the tones made on a
/// straight key ([`ToneMade::StraightKey`]), so the hand's speed on a
/// straight key can be read apart from a paddle's elements
/// ([`KeyingCore::straight_key`], [`KeyingCore::straight_tones`]). What
/// it decodes is not used; no option of the keyer restarts its learning.
#[derive(Clone, Debug)]
pub struct KeyingCore {
    keyer: Keyer,
    decoder: Decoder,
    /// The decoder that hears only the straight key's tones.
    straight: Decoder,
    /// How many straight key tones it has heard.
    straight_tones: u64,
    /// Edges not yet taken, for the sidetone.
    edges: Vec<ToneEdge>,
    /// Decoded output not yet taken.
    out: Vec<Decoded>,
}

impl KeyingCore {
    /// A core with nothing pressed. The decoder starts from the keyer's
    /// unit; the start unit given in `decoder` is not used.
    pub fn new(keyer: KeyerOptions, decoder: DecoderOptions) -> Self {
        let keyer = Keyer::new(keyer);
        let decoder = Decoder::with_options(DecoderOptions {
            start_unit_ms: keyer.options().unit_ms,
            ..decoder
        });
        KeyingCore {
            keyer,
            straight: decoder.clone(),
            decoder,
            straight_tones: 0,
            edges: Vec::new(),
            out: Vec::new(),
        }
    }

    /// New options for both, as [`KeyingCore::set_options`], except that
    /// a new keying speed does not restart the decoder's learning: for a
    /// speed taken from the decoder's own measure, which must not chase
    /// itself.
    pub fn set_options_keeping_learning(&mut self, keyer: KeyerOptions, decoder: DecoderOptions) {
        self.before_keyer_options(keyer);
        self.keyer.set_options(keyer);
        self.decoder.set_options_keeping_learning(DecoderOptions {
            start_unit_ms: self.keyer.options().unit_ms,
            ..decoder
        });
    }

    /// The decoder that hears only the straight key's tones: its
    /// [`Decoder::unit_ms`], [`Decoder::wpm`] and
    /// [`Decoder::tone_lengths`] are the measure of the hand on a
    /// straight key. Read [`KeyingCore::straight_tones`] first: before any
    /// tone it gives the keyer's speed.
    pub fn straight_key(&self) -> &Decoder {
        &self.straight
    }

    /// How many tones made on a straight key the core has heard.
    pub fn straight_tones(&self) -> u64 {
        self.straight_tones
    }

    /// New options for both. A change of keyer type first resets the core
    /// at the keyer's clock. The decoder starts from the keyer's unit and
    /// learns again only when that unit changes. Any other change of the
    /// keyer's options empties the tap queue first
    /// ([`KeyingCore::flush_taps`]).
    pub fn set_options(&mut self, keyer: KeyerOptions, decoder: DecoderOptions) {
        self.before_keyer_options(keyer);
        self.keyer.set_options(keyer);
        self.decoder.set_options(DecoderOptions {
            start_unit_ms: self.keyer.options().unit_ms,
            ..decoder
        });
    }

    /// Before the keyer is given `keyer`: a change of type resets the
    /// core, and any other change flushes the taps, each at the keyer's
    /// clock, so what is cut reaches the decoder as at a reset.
    fn before_keyer_options(&mut self, keyer: KeyerOptions) {
        let keyer = keyer.checked();
        let now = self.keyer.clock_ms();
        if keyer.mode != self.keyer.options().mode {
            self.reset(now);
        } else if keyer != self.keyer.options() {
            self.flush_taps(now);
        }
    }

    /// The keyer.
    pub fn keyer(&self) -> &Keyer {
        &self.keyer
    }

    /// The decoder.
    pub fn decoder(&self) -> &Decoder {
        &self.decoder
    }

    /// A contact closed (`down`) or opened at `at_ms`.
    pub fn input(&mut self, input: Input, down: bool, at_ms: f64) {
        self.keyer.input(input, down, at_ms);
        self.settle();
    }

    /// One tap at `at_ms`, as [`Keyer::tap`]: true when it was taken,
    /// false when it was dropped and counted.
    pub fn tap(&mut self, element: Element, at_ms: f64) -> bool {
        let taken = self.keyer.tap(element, at_ms);
        self.settle();
        taken
    }

    /// Empties the tap queue at `now_ms`, as [`Keyer::flush_taps`]. A
    /// tapped tone cut short goes to the sidetone, not to the decoder,
    /// and the character under way is then forgotten, as at
    /// [`KeyingCore::reset`]; a flush that cuts nothing leaves the
    /// decoder alone.
    pub fn flush_taps(&mut self, now_ms: f64) {
        self.keyer.advance(now_ms);
        self.settle();
        self.keyer.flush_taps(now_ms);
        let edges = self.keyer.take_edges();
        let cut = edges.iter().any(|e| !e.on);
        self.edges.extend(edges);
        if cut {
            self.out.extend(self.decoder.take());
            self.decoder.clear();
        }
    }

    /// How many taps were dropped since the count was last taken, and
    /// starts the count again from 0 ([`Keyer::take_taps_dropped`]).
    pub fn take_taps_dropped(&mut self) -> u64 {
        self.keyer.take_taps_dropped()
    }

    /// Runs both up to `now_ms`.
    pub fn advance(&mut self, now_ms: f64) {
        self.keyer.advance(now_ms);
        self.settle();
    }

    /// Gives the keyer's new edges to the decoder, then runs the decoder
    /// to the keyer's clock, in decoder time
    /// ([`Keyer::decoder_clock_ms`]).
    fn settle(&mut self) {
        for edge in self.keyer.take_edges() {
            self.decoder.tone(edge.on, edge.decode_ms);
            if edge.made == ToneMade::StraightKey {
                self.straight.tone(edge.on, edge.decode_ms);
                if !edge.on {
                    self.straight_tones = self.straight_tones.saturating_add(1);
                }
            }
            self.edges.push(edge);
        }
        self.decoder.advance(self.keyer.decoder_clock_ms());
        self.out.extend(self.decoder.take());
        // Only its measure is wanted.
        self.straight.take();
    }

    /// When either next changes on its own, if it will, on the caller's
    /// clock.
    pub fn next_deadline(&self) -> Option<f64> {
        let decoder = self
            .decoder
            .next_deadline()
            .map(|d| self.keyer.time_of_decoder_ms(d));
        match (self.keyer.next_deadline(), decoder) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// The tone's edges since the last call, for the sidetone.
    pub fn take_edges(&mut self) -> Vec<ToneEdge> {
        std::mem::take(&mut self.edges)
    }

    /// What was decoded since the last call, in order.
    pub fn take(&mut self) -> Vec<Decoded> {
        std::mem::take(&mut self.out)
    }

    /// Keying ends at `now_ms`: as [`KeyingCore::reset`], but the tones
    /// of the character under way are decoded as one character now, not
    /// forgotten. A tone still on is cut short and not counted.
    pub fn finish(&mut self, now_ms: f64) {
        self.keyer.advance(now_ms);
        self.settle();
        self.keyer.reset(now_ms);
        self.edges.extend(self.keyer.take_edges());
        self.decoder.finish();
        self.out.extend(self.decoder.take());
        self.straight.clear();
    }

    /// Lets go of everything at `now_ms`. The tone's off edge goes to the
    /// sidetone, not to the decoder: a tone cut short is not something the
    /// operator keyed. The character under way is forgotten; what was
    /// already decoded is kept for [`KeyingCore::take`].
    pub fn reset(&mut self, now_ms: f64) {
        // Both run up to `now_ms` first, so a character whose gap ended by
        // then is decoded, not dropped.
        self.keyer.advance(now_ms);
        self.settle();
        self.keyer.reset(now_ms);
        self.edges.extend(self.keyer.take_edges());
        self.out.extend(self.decoder.take());
        self.decoder.clear();
        self.straight.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::Keyed;
    use crate::keyer::KeyerMode;

    fn text(out: &[Decoded]) -> String {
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

    fn core(mode: KeyerMode, wpm: u16) -> KeyingCore {
        KeyingCore::new(KeyerOptions::at_wpm(mode, wpm), DecoderOptions::default())
    }

    /// Keys `pattern` on a straight key with `unit` ms units, from `t`,
    /// handing each contact `late` ms after its time; gives the end.
    fn straight(k: &mut KeyingCore, pattern: &str, unit: f64, mut t: f64, late: f64) -> f64 {
        for (i, e) in pattern.chars().enumerate() {
            if i > 0 {
                t += unit;
            }
            k.advance(t + late);
            k.input(Input::Straight, true, t);
            t += if e == '-' { 3.0 } else { 1.0 } * unit;
            k.advance(t + late);
            k.input(Input::Straight, false, t);
        }
        t
    }

    #[test]
    fn a_straight_key_types_at_its_own_speed() {
        // The keyer runs at 20; the hand keys at 12 (a unit of 100 ms).
        let mut k = core(KeyerMode::IambicB, 20);
        let mut t = 0.0;
        for c in ["-.-.", "--.-"] {
            t = straight(&mut k, c, 100.0, t, 0.0) + 300.0;
        }
        k.advance(t + 2000.0);
        assert_eq!(text(&k.take()), "cq ");
    }

    #[test]
    fn mode_b_adds_the_squeezed_element() {
        // Squeeze for A, let go during the dah: R in mode B, A in mode A.
        for (mode, want) in [(KeyerMode::IambicB, "r "), (KeyerMode::IambicA, "a ")] {
            let mut k = core(mode, 20);
            k.input(Input::Dit, true, 0.0);
            k.input(Input::Dah, true, 12.0);
            k.input(Input::Dit, false, 180.0);
            k.input(Input::Dah, false, 180.0);
            k.advance(5000.0);
            assert_eq!(text(&k.take()), want, "{mode:?}");
        }
    }

    #[test]
    fn the_decoder_starts_from_the_keyers_unit() {
        let k = KeyingCore::new(
            KeyerOptions::at_wpm(KeyerMode::IambicB, 15),
            DecoderOptions {
                start_unit_ms: 33.0,
                ..DecoderOptions::default()
            },
        );
        assert_eq!(k.decoder().options().start_unit_ms, 80.0);
        assert_eq!(k.decoder().unit_ms(), 80.0);
    }

    #[test]
    fn a_new_keying_speed_restarts_the_decoder() {
        let mut k = core(KeyerMode::Straight, 20);
        // Teach it 12 words per minute by hand.
        let t = straight(&mut k, ".-.-", 100.0, 0.0, 0.0);
        k.advance(t + 1000.0);
        k.take();
        assert!((k.decoder().unit_ms() - 100.0).abs() < 1.0);
        // Other changes keep what was learned.
        k.set_options(
            KeyerOptions {
                weight: 60,
                ..KeyerOptions::at_wpm(KeyerMode::Straight, 20)
            },
            DecoderOptions {
                word_gap_units: 7.0,
                ..DecoderOptions::default()
            },
        );
        assert!((k.decoder().unit_ms() - 100.0).abs() < 1.0);
        // A new keying speed starts it again from the keyer's unit.
        k.set_options(
            KeyerOptions::at_wpm(KeyerMode::Straight, 30),
            DecoderOptions::default(),
        );
        assert_eq!(k.decoder().unit_ms(), 40.0);
    }

    #[test]
    fn weighting_does_not_change_what_is_decoded() {
        let run = |weight: u8| {
            let mut k = KeyingCore::new(
                KeyerOptions {
                    weight,
                    ..KeyerOptions::at_wpm(KeyerMode::IambicB, 20)
                },
                DecoderOptions::default(),
            );
            // Dit held for three dits, a character gap, then a dah tapped.
            k.input(Input::Dit, true, 0.0);
            k.input(Input::Dit, false, 290.0);
            k.input(Input::Dah, true, 500.0);
            k.input(Input::Dah, false, 510.0);
            k.advance(5000.0);
            let decode: Vec<f64> = k.take_edges().iter().map(|e| e.decode_ms).collect();
            (text(&k.take()), decode)
        };
        let standard = run(50);
        assert_eq!(standard.0, "st ");
        assert_eq!(run(25), standard);
        assert_eq!(run(75), standard);
    }

    #[test]
    fn a_changed_dah_length_decodes_at_the_keyers_speed() {
        for dah_units in [2.5, 3.0, 4.0] {
            let keyer = KeyerOptions {
                dah_units,
                ..KeyerOptions::at_wpm(KeyerMode::IambicB, 12)
            };
            let u = keyer.unit_ms;
            let mut k = KeyingCore::new(keyer, DecoderOptions::default());
            // Dahs alone: held through three dahs, an O.
            k.input(Input::Dah, true, 0.0);
            let end = (2.0 * (dah_units + 1.0) + 0.5) * u;
            k.input(Input::Dah, false, end);
            k.advance(end + 2.0 * dah_units * u);
            assert!(
                (k.decoder().unit_ms() - u).abs() < 1e-6,
                "{dah_units}: {}",
                k.decoder().unit_ms()
            );
            // Then a K, dah first, the dit tapped during the dah, the dah
            // held on into the second dah: dah, dit, dah.
            let t = end + 20.0 * u;
            k.input(Input::Dah, true, t);
            k.input(Input::Dit, true, t + 0.5 * u);
            k.input(Input::Dit, false, t + 0.7 * u);
            k.input(Input::Dah, false, t + (dah_units + 3.5) * u);
            k.advance(t + 40.0 * u);
            assert_eq!(text(&k.take()), "o k ", "{dah_units}");
            assert!((k.decoder().unit_ms() - u).abs() < 1e-6, "{dah_units}");
        }
    }

    #[test]
    fn a_repeat_pause_does_not_end_the_letter() {
        // 12 words per minute (a unit of 100 ms) and a pause of 300 ms: a
        // held dit still types S, H and 5, not E and then more.
        let keyer = KeyerOptions {
            repeat_pause_ms: 300.0,
            ..KeyerOptions::at_wpm(KeyerMode::IambicB, 12)
        };
        let u = keyer.unit_ms;
        let mut k = KeyingCore::new(keyer, DecoderOptions::default());
        let mut t = 0.0;
        for dits in [3.0, 4.0, 5.0] {
            // Dits start at 0, then 5 (after the gap and the pause), 7, 9
            // and 11 units; let go in the middle of the last.
            k.input(Input::Dit, true, t);
            k.input(Input::Dit, false, t + (2.0 * dits + 1.5) * u);
            t += 40.0 * u;
            k.advance(t);
        }
        assert_eq!(text(&k.take()), "s h 5 ");
        // The decoder learned the keyer's own speed: the pause is not in
        // what it heard.
        assert!((k.decoder().unit_ms() - u).abs() < 1e-6);
    }

    #[test]
    fn the_core_wakes_for_a_pause_and_for_the_letter_after_it() {
        let keyer = KeyerOptions {
            repeat_pause_ms: 300.0,
            ..KeyerOptions::at_wpm(KeyerMode::IambicB, 12)
        };
        let mut k = KeyingCore::new(keyer, DecoderOptions::default());
        k.input(Input::Dit, true, 0.0);
        k.advance(200.0);
        // Pausing: the keyer wakes at the pause's end.
        assert_eq!(k.next_deadline(), Some(500.0));
        // Let go during the pause: the E ends two units of decoder time
        // after its tone, which is 100 ms of silence before the pause and
        // 100 ms after letting go at 300.
        k.input(Input::Dit, false, 300.0);
        assert_eq!(k.next_deadline(), Some(400.0));
        k.advance(399.0);
        assert!(k.take().is_empty());
        k.advance(400.0);
        assert_eq!(text(&k.take()), "e");
    }

    #[test]
    fn the_straight_key_is_measured_apart_from_the_paddle() {
        // The paddle keys at 20 (a unit of 60 ms); the straight key at 12
        // (100 ms), both on one core.
        let mut k = core(KeyerMode::IambicB, 20);
        assert_eq!(k.straight_tones(), 0);
        // A paddle K: dah held, dit tapped, dah held on.
        k.input(Input::Dah, true, 0.0);
        k.input(Input::Dit, true, 30.0);
        k.input(Input::Dit, false, 40.0);
        k.input(Input::Dah, false, 450.0);
        k.advance(2000.0);
        assert_eq!(k.straight_tones(), 0, "a paddle only: nothing measured");
        // Then CQ on the straight key.
        let mut t = 3000.0;
        for c in ["-.-.", "--.-"] {
            t = straight(&mut k, c, 100.0, t, 0.0) + 300.0;
        }
        k.advance(t + 2000.0);
        assert_eq!(text(&k.take()), "k cq ");
        assert_eq!(k.straight_tones(), 8);
        let hand = k.straight_key();
        assert!((hand.unit_ms() - 100.0).abs() < 1e-6, "{}", hand.unit_ms());
        let lengths = hand.tone_lengths();
        assert_eq!((lengths.dits, lengths.dahs), (3, 5));
        assert_eq!(lengths.dit_ms, Some(100.0));
        assert_eq!(lengths.dah_ms, Some(300.0));
        // The paddle's tones say what made them; so do the hand's.
        k.input(Input::Dit, true, t + 3000.0);
        k.input(Input::Dit, false, t + 3010.0);
        k.input(Input::Straight, true, t + 4000.0);
        k.input(Input::Straight, false, t + 4100.0);
        let made: Vec<ToneMade> = k.take_edges().iter().map(|e| e.made).collect();
        assert_eq!(made.first(), Some(&ToneMade::Keyer));
        assert_eq!(made.last(), Some(&ToneMade::StraightKey));
    }

    #[test]
    fn a_speed_set_keeping_the_learning_keeps_it() {
        let mut k = core(KeyerMode::Straight, 20);
        let t = straight(&mut k, ".-.-", 100.0, 0.0, 0.0);
        k.advance(t + 1000.0);
        assert!((k.decoder().unit_ms() - 100.0).abs() < 1.0);
        // The keying speed moves to 12, taken from the hand: the learned
        // speed stays, and the keyer runs at the new speed.
        k.set_options_keeping_learning(
            KeyerOptions::at_wpm(KeyerMode::Straight, 12),
            DecoderOptions::default(),
        );
        assert!((k.decoder().unit_ms() - 100.0).abs() < 1.0);
        assert_eq!(k.keyer().options().unit_ms, 100.0);
        // Another change at that speed keeps it too.
        k.set_options(
            KeyerOptions::at_wpm(KeyerMode::Straight, 12),
            DecoderOptions::default(),
        );
        assert!((k.decoder().unit_ms() - 100.0).abs() < 1.0);
        // A new speed set the ordinary way starts again, as before.
        k.set_options(
            KeyerOptions::at_wpm(KeyerMode::Straight, 30),
            DecoderOptions::default(),
        );
        assert_eq!(k.decoder().unit_ms(), 40.0);
    }

    #[test]
    fn hand_keyed_lengths_come_from_the_times_given() {
        // Each contact handed over up to 15 ms late, with its true time.
        let mut k = core(KeyerMode::Straight, 20);
        let mut t = 0.0;
        for c in ["-..", "---", "--."] {
            t = straight(&mut k, c, 60.0, t, 15.0) + 180.0;
        }
        k.advance(t + 2000.0);
        assert_eq!(text(&k.take()), "dog ");
    }

    #[test]
    fn a_reset_does_not_reach_the_decoder_as_a_tone() {
        let mut k = core(KeyerMode::Straight, 20);
        k.input(Input::Straight, true, 0.0);
        k.reset(500.0);
        let edges = k.take_edges();
        assert_eq!(edges.len(), 2);
        assert!(!edges[1].on);
        k.advance(10_000.0);
        assert!(k.take().is_empty());
        assert_eq!(k.next_deadline(), None);
    }

    #[test]
    fn what_was_decoded_before_a_reset_is_kept() {
        let mut k = core(KeyerMode::Straight, 20);
        let t = straight(&mut k, ".", 60.0, 0.0, 0.0);
        k.advance(t + 150.0);
        // An E was decoded and not taken; a T is under way.
        k.input(Input::Straight, true, t + 200.0);
        k.input(Input::Straight, false, t + 380.0);
        k.reset(t + 400.0);
        assert_eq!(text(&k.take()), "e");
        k.advance(t + 5000.0);
        assert!(k.take().is_empty());
    }

    #[test]
    fn a_character_that_ended_before_a_reset_is_kept() {
        // An E keyed, nothing called after, then a reset three units on:
        // its gap ended before the reset, so it is decoded, not dropped.
        let mut k = core(KeyerMode::Straight, 20);
        k.input(Input::Straight, true, 0.0);
        k.input(Input::Straight, false, 60.0);
        k.reset(60.0 + 180.0);
        assert_eq!(text(&k.take()), "e");
    }

    #[test]
    fn one_long_step_equals_many_short_ones() {
        let events = [
            (Input::Dah, true, 0.0),
            (Input::Dit, true, 30.0),
            (Input::Dah, false, 330.0),
            (Input::Dit, false, 640.0),
            (Input::Dit, true, 1500.0),
            (Input::Dit, false, 1530.0),
            (Input::Dah, true, 1600.0),
            (Input::Dah, false, 1700.0),
        ];
        let end = 4000.0;
        let mut one = core(KeyerMode::IambicB, 20);
        for (i, d, t) in events {
            one.input(i, d, t);
        }
        one.advance(end);
        let mut many = core(KeyerMode::IambicB, 20);
        let mut next = events.iter().peekable();
        let mut now = 0.0;
        while now <= end {
            while let Some((i, d, t)) = next.next_if(|e| e.2 <= now) {
                many.input(*i, *d, *t);
            }
            many.advance(now);
            now += 1.0;
        }
        assert_eq!(one.take_edges(), many.take_edges());
        let (a, b) = (one.take(), many.take());
        assert_eq!(a, b);
        assert_eq!(text(&a), "c a ");
    }

    // Taps.

    /// A core at `wpm` with the tap letter pause `pause_ms`.
    fn tap_core(wpm: u16, pause_ms: Option<f64>) -> KeyingCore {
        KeyingCore::new(
            KeyerOptions::at_wpm(KeyerMode::IambicB, wpm),
            DecoderOptions {
                tap_letter_pause_ms: pause_ms,
                ..DecoderOptions::default()
            },
        )
    }

    /// Taps `pattern` (dots and dashes) on `k`, spread evenly over
    /// `within` ms from `at`.
    fn tap(k: &mut KeyingCore, pattern: &str, at: f64, within: f64) {
        let step = within / pattern.len().max(1) as f64;
        for (i, c) in pattern.chars().enumerate() {
            let e = if c == '-' { Element::Dah } else { Element::Dit };
            assert!(k.tap(e, at + i as f64 * step), "{pattern} at {i}");
        }
    }

    #[test]
    fn dit_dah_dit_tapped_in_20_ms_is_r_with_no_space_after_it() {
        for wpm in [12, 25, 40] {
            let mut k = tap_core(wpm, Some(400.0));
            let u = k.keyer().options().unit_ms;
            tap(&mut k, ".-.", 0.0, 20.0);
            // The last tone ends at 7 units; the letter 400 ms later.
            let end = 7.0 * u;
            k.advance(end + 399.0);
            assert!(k.take().is_empty(), "{wpm}");
            k.advance(end + 400.0);
            assert_eq!(text(&k.take()), "r", "{wpm}");
            // A second R tapped 450 ms after the first one's last tone,
            // past the letter pause: still the same word, no space.
            tap(&mut k, ".-.", end + 450.0, 20.0);
            k.advance(end + 10_000.0);
            assert_eq!(text(&k.take()), "r ", "{wpm}");
            assert!(!k.keyer().tone(), "{wpm}");
        }
    }

    #[test]
    fn the_tap_letter_pause_joins_or_splits_two_letters() {
        // At 20 words per minute a dit tone ends at 60 ms.
        for (apart, want) in [(300.0, "a "), (500.0, "et ")] {
            let mut k = tap_core(20, Some(400.0));
            tap(&mut k, ".", 0.0, 1.0);
            tap(&mut k, "-", 60.0 + apart, 1.0);
            k.advance(10_000.0);
            assert_eq!(text(&k.take()), want, "{apart} ms apart");
        }
    }

    #[test]
    fn the_hh_prosign_tapped_at_once_is_the_error_sign() {
        let mut k = tap_core(20, Some(400.0));
        tap(&mut k, "........", 0.0, 8.0);
        assert_eq!(k.take_taps_dropped(), 0);
        k.advance(10_000.0);
        assert_eq!(text(&k.take()), "# ");
    }

    #[test]
    fn a_flush_mid_element_leaves_no_tone_and_decodes_nothing() {
        let mut k = tap_core(20, Some(400.0));
        tap(&mut k, "...", 0.0, 3.0);
        // The second dit sounds from 120 to 180 ms.
        k.advance(150.0);
        assert!(k.keyer().tone());
        k.flush_taps(150.0);
        assert!(!k.keyer().tone());
        let edges = k.take_edges();
        assert_eq!(edges.last().map(|e| (e.on, e.at_ms)), Some((false, 150.0)));
        k.advance(10_000.0);
        assert!(k.take_edges().is_empty());
        assert!(k.take().is_empty());
        assert_eq!(k.next_deadline(), None);
    }

    #[test]
    fn a_change_of_options_or_type_empties_the_tap_queue() {
        let decoder = DecoderOptions {
            tap_letter_pause_ms: Some(400.0),
            ..DecoderOptions::default()
        };
        let changes = [
            KeyerOptions {
                weight: 60,
                ..KeyerOptions::at_wpm(KeyerMode::IambicB, 20)
            },
            KeyerOptions::at_wpm(KeyerMode::IambicA, 20),
        ];
        for change in changes {
            for keep_learning in [false, true] {
                let mut k = tap_core(20, Some(400.0));
                tap(&mut k, "---", 0.0, 3.0);
                k.advance(30.0);
                if keep_learning {
                    k.set_options_keeping_learning(change, decoder);
                } else {
                    k.set_options(change, decoder);
                }
                assert!(!k.keyer().tone(), "{change:?}");
                assert_eq!(k.keyer().taps_pending(), 0, "{change:?}");
                k.advance(10_000.0);
                assert!(k.take().is_empty(), "{change:?}");
            }
        }
    }

    #[test]
    fn a_tap_key_and_a_hold_key_together_follow_the_queue_first_rule() {
        // The dah paddle held through two dahs while a page turner taps
        // two dits: dah, dit, dit, dah, one letter (the X has a code of
        // its own: dah dit dit dah).
        let mut k = tap_core(20, Some(400.0));
        k.input(Input::Dah, true, 0.0);
        tap(&mut k, "..", 10.0, 2.0);
        k.input(Input::Dah, false, 9.0 * 60.0);
        k.advance(10_000.0);
        assert_eq!(text(&k.take()), "x ");
    }
}
