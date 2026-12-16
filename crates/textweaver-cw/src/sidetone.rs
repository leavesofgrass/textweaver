//! The sidetone: the tone heard while keying, following the key.
//!
//! The same tone as the CW engine's, a sine shaped by the same
//! raised-cosine rise and fall ([`mod@crate::render`]), but made one sample
//! at a time as the key goes down and up, since a key's timing is not
//! known in advance. The edge always runs its whole length, so even a
//! very short contact does not click.
//!
//! **The edge** is the sidetone's own value, apart from the renderer's
//! (reading in Morse code keeps its own). A new edge
//! ([`Sidetone::set_edge`]) applies from the next tone that starts in
//! silence, never inside a tone or its fall, so a change cannot click.
//! It is kept within 2 to 15 milliseconds and never more than half a dit
//! at the keying speed given ([`Sidetone::edge_in_effect_ms`]).

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::render::sine;

/// The shortest and longest sidetone edge, in milliseconds.
pub const EDGE_RANGE_MS: (f64, f64) = (2.0, 15.0);

/// The sidetone edge by default, in milliseconds: the renderer's.
pub const DEFAULT_EDGE_MS: f64 = 5.0;

/// A keyed oscillator (see the module docs).
#[derive(Clone, Debug)]
pub struct Sidetone {
    /// Cycles per sample.
    step: f64,
    /// The phase, in cycles (0 to 1).
    phase: f64,
    /// The peak level, 0 to 1.
    level: f64,
    /// The edge, in samples.
    edge: u32,
    /// How far into the edge the envelope is: 0 silent, `edge` full.
    at: u32,
    /// A new edge, in samples, for the next tone that starts in silence.
    next_edge: Option<u32>,
}

/// An edge of `edge_ms` at `sample_rate`, in samples: at least one, so an
/// edge of 0 still sounds.
fn edge_samples(sample_rate: u32, edge_ms: f64) -> u32 {
    let rate = f64::from(sample_rate.max(1));
    let ms = if edge_ms.is_finite() { edge_ms } else { 0.0 };
    // Far inside u32 for any edge a person would set; the cast saturates
    // for one that is not.
    ((ms.max(0.0) * rate / 1000.0).round() as u32).max(1)
}

impl Sidetone {
    /// A tone of `hz` at `level` (0 to 1), with edges of `edge_ms` as
    /// given, at `sample_rate`. The keying setting's edge is applied with
    /// [`Sidetone::set_edge`], which keeps it in range for the speed.
    pub fn new(sample_rate: u32, hz: f64, level: f64, edge_ms: f64) -> Self {
        let rate = f64::from(sample_rate.max(1));
        Sidetone {
            step: hz / rate,
            phase: 0.0,
            level: level.clamp(0.0, 1.0),
            edge: edge_samples(sample_rate, edge_ms),
            at: 0,
            next_edge: None,
        }
    }

    /// The edge to use, in milliseconds, for `edge_ms` at a keying unit
    /// (a dit) of `unit_ms`: within 2 to 15 (5 if not a number), and never
    /// more than half the dit. At 60 words per minute, a unit of 20 ms,
    /// that is 10.
    pub fn edge_in_effect_ms(edge_ms: f64, unit_ms: f64) -> f64 {
        let edge = if edge_ms.is_finite() {
            edge_ms.clamp(EDGE_RANGE_MS.0, EDGE_RANGE_MS.1)
        } else {
            DEFAULT_EDGE_MS
        };
        if unit_ms.is_finite() && unit_ms > 0.0 {
            edge.min(unit_ms / 2.0)
        } else {
            edge
        }
    }

    /// A new edge for the setting `edge_ms` at a keying unit (a dit) of
    /// `unit_ms`, at `sample_rate`: the edge in effect
    /// ([`Sidetone::edge_in_effect_ms`]: within 2 to 15, never more than
    /// half the dit), from the next tone that starts in silence. The tone
    /// sounding now, and its fall, keep the edge they began with. Call it
    /// again when the keying speed changes.
    pub fn set_edge(&mut self, sample_rate: u32, edge_ms: f64, unit_ms: f64) {
        let edge = Self::edge_in_effect_ms(edge_ms, unit_ms);
        self.next_edge = Some(edge_samples(sample_rate, edge));
    }

    /// The edge in use, in samples.
    pub fn edge_samples(&self) -> u32 {
        self.edge
    }

    /// A new pitch `hz` (at `sample_rate`) and `level` (0 to 1). The
    /// phase and the envelope go on where they were, so a change while
    /// the tone sounds does not click.
    pub fn retune(&mut self, sample_rate: u32, hz: f64, level: f64) {
        self.step = hz / f64::from(sample_rate.max(1));
        self.level = level.clamp(0.0, 1.0);
    }

    /// The next sample, from -1 to 1, with the key down (`down`) or up.
    pub fn next(&mut self, down: bool) -> f32 {
        if self.at == 0
            && let Some(edge) = self.next_edge.take()
        {
            // Silent: the envelope is 0, so the new edge cannot step.
            self.edge = edge;
        }
        if down {
            self.at = (self.at + 1).min(self.edge);
        } else {
            self.at = self.at.saturating_sub(1);
        }
        let envelope = if self.at == 0 {
            0.0
        } else {
            let t = f64::from(self.at) / f64::from(self.edge);
            0.5 * (1.0 - sine(PI * t + FRAC_PI_2))
        };
        let v = if envelope > 0.0 {
            self.level * envelope * sine(TAU * self.phase)
        } else {
            0.0
        };
        self.phase += self.step;
        self.phase -= self.phase.floor();
        v as f32
    }

    /// True while the tone sounds (the key is down, or the fall has not
    /// ended).
    pub fn sounding(&self) -> bool {
        self.at > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tone_rises_and_falls_without_a_step() {
        let mut s = Sidetone::new(22_050, 600.0, 0.5, 5.0);
        // Up: silence.
        assert!((0..100).all(|_| s.next(false) == 0.0));
        assert!(!s.sounding());
        let mut last = 0.0f32;
        let mut peak = 0.0f32;
        // 20 ms down, then 20 ms up: no jump between samples bigger than a
        // full-level sine's step at 600 Hz.
        let max_step = 0.5 * TAU * 600.0 / 22_050.0 + 0.02;
        for n in 0..882 {
            let v = s.next(n < 441);
            assert!(f64::from((v - last).abs()) <= max_step, "sample {n}");
            peak = peak.max(v.abs());
            last = v;
        }
        assert!(peak > 0.49 && peak <= 0.5, "{peak}");
        assert!(!s.sounding());
    }

    #[test]
    fn a_new_pitch_goes_on_without_a_step() {
        let mut s = Sidetone::new(22_050, 600.0, 0.5, 5.0);
        let mut last = 0.0f32;
        for _ in 0..441 {
            last = s.next(true);
        }
        s.retune(22_050, 1200.0, 0.5);
        // The phase goes on: each sample is at most one step of the new
        // pitch from the one before, never back at zero.
        let max_step = 0.5 * TAU * 1200.0 / 22_050.0 + 0.02;
        let mut crossings = 0;
        for n in 0..2205 {
            let v = s.next(true);
            assert!(f64::from((v - last).abs()) <= max_step, "sample {n}");
            if (v >= 0.0) != (last >= 0.0) {
                crossings += 1;
            }
            last = v;
        }
        // 100 ms at 1200 Hz: 240 zero crossings, give or take one.
        assert!((239..=241).contains(&crossings), "{crossings}");
        assert!(s.sounding());
    }

    /// Keys `s` down for `down` samples and up for `up`, and checks no
    /// sample steps more than a full-level sine's step at `hz` from the
    /// one before, starting from `last`. Gives the samples it took to fall
    /// silent.
    fn no_step_from(
        s: &mut Sidetone,
        hz: f64,
        level: f64,
        down: usize,
        up: usize,
        mut last: f32,
    ) -> usize {
        let max_step = level * TAU * hz / 22_050.0 + 0.02;
        let mut fall = None;
        for n in 0..down + up {
            let v = s.next(n < down);
            assert!(f64::from((v - last).abs()) <= max_step, "sample {n}");
            last = v;
            if n >= down && fall.is_none() && !s.sounding() {
                fall = Some(n + 1 - down);
            }
        }
        fall.unwrap_or(usize::MAX)
    }

    /// [`no_step_from`] starting from silence.
    fn no_step(s: &mut Sidetone, hz: f64, level: f64, down: usize, up: usize) -> usize {
        no_step_from(s, hz, level, down, up, 0.0)
    }

    /// Keys `s` down for `n` samples and gives the last sample.
    fn hold(s: &mut Sidetone, n: usize, down: bool) -> f32 {
        let mut last = 0.0;
        for _ in 0..n {
            last = s.next(down);
        }
        last
    }

    #[test]
    fn every_edge_in_the_range_rises_and_falls_without_a_step() {
        for edge_ms in [2.0, 5.0, 15.0] {
            let mut s = Sidetone::new(22_050, 600.0, 1.0, edge_ms);
            let fall = no_step(&mut s, 600.0, 1.0, 882, 882);
            let samples = (edge_ms * 22.05).round() as usize;
            assert_eq!(fall, samples, "{edge_ms} ms");
            assert!(!s.sounding());
        }
    }

    #[test]
    fn a_new_edge_waits_for_the_next_tone() {
        let mut s = Sidetone::new(22_050, 600.0, 1.0, 5.0);
        let last = hold(&mut s, 441, true);
        // Changed while the tone sounds: this tone falls with 5 ms.
        s.set_edge(22_050, 15.0, 60.0);
        assert_eq!(s.edge_samples(), 110);
        let fall = no_step_from(&mut s, 600.0, 1.0, 100, 882, last);
        assert_eq!(fall, 110);
        // The next tone rises and falls with 15 ms, without a step.
        let fall = no_step(&mut s, 600.0, 1.0, 882, 882);
        assert_eq!(fall, 331);
        assert_eq!(s.edge_samples(), 331);
        // Changed during a fall: still not inside it, nor inside the tone
        // that starts before the fall ends.
        let mut s = Sidetone::new(22_050, 600.0, 1.0, 15.0);
        hold(&mut s, 441, true);
        hold(&mut s, 50, false);
        s.set_edge(22_050, 2.0, 60.0);
        let last = hold(&mut s, 50, true);
        assert_eq!(s.edge_samples(), 331);
        no_step_from(&mut s, 600.0, 1.0, 0, 882, last);
        s.next(true);
        assert_eq!(s.edge_samples(), 44);
    }

    #[test]
    fn the_edge_in_effect_is_at_most_half_a_dit() {
        // 60 words per minute: a unit of 20 ms, so at most 10.
        assert_eq!(Sidetone::edge_in_effect_ms(15.0, 20.0), 10.0);
        assert_eq!(Sidetone::edge_in_effect_ms(5.0, 20.0), 5.0);
        // 20 words per minute: 15 fits in 30.
        assert_eq!(Sidetone::edge_in_effect_ms(15.0, 60.0), 15.0);
        assert_eq!(Sidetone::edge_in_effect_ms(40.0, 60.0), 15.0);
        assert_eq!(Sidetone::edge_in_effect_ms(0.0, 60.0), 2.0);
        assert_eq!(Sidetone::edge_in_effect_ms(f64::NAN, 60.0), 5.0);
        assert_eq!(Sidetone::edge_in_effect_ms(15.0, f64::NAN), 15.0);
        assert_eq!(DEFAULT_EDGE_MS, crate::RenderOptions::default().edge_ms);
    }

    /// The edge `set_edge` gives the next tone, in samples at 22,050 Hz.
    fn edge_set(edge_ms: f64, unit_ms: f64) -> u32 {
        let mut s = Sidetone::new(22_050, 600.0, 1.0, 5.0);
        s.set_edge(22_050, edge_ms, unit_ms);
        s.next(true);
        s.edge_samples()
    }

    #[test]
    fn set_edge_keeps_the_edge_in_range_and_within_half_a_dit() {
        // 60 words per minute, a unit of 20 ms: 40 and 15 become 10 ms.
        assert_eq!(edge_set(40.0, 20.0), 221);
        assert_eq!(edge_set(15.0, 20.0), 221);
        // Below and above the range, and not a number.
        assert_eq!(edge_set(0.0, 60.0), 44);
        assert_eq!(edge_set(-3.0, 60.0), 44);
        assert_eq!(edge_set(40.0, 60.0), 331);
        assert_eq!(edge_set(f64::INFINITY, 60.0), 110);
        assert_eq!(edge_set(f64::NAN, 60.0), 110);
        // In range and within half a dit: as given.
        assert_eq!(edge_set(8.0, 60.0), 176);
        // A 10 ms edge at 60 words per minute still rises and falls
        // without a step, in a 20 ms dit.
        let mut s = Sidetone::new(22_050, 600.0, 1.0, 5.0);
        s.set_edge(22_050, 15.0, 20.0);
        let fall = no_step(&mut s, 600.0, 1.0, 441, 441);
        assert_eq!(fall, 221);
    }

    #[test]
    fn a_short_contact_still_rises_and_falls() {
        let mut s = Sidetone::new(22_050, 600.0, 1.0, 5.0);
        s.next(true);
        assert!(s.sounding());
        for _ in 0..200 {
            s.next(false);
        }
        assert!(!s.sounding());
    }
}
