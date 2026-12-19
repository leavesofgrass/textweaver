//! The tap question in the key setup (beta 8, the page turner keying
//! spec's C1, with R6 and R7): once the learn step has heard a keyboard
//! key, it asks "Does this key send press and release together, as many
//! page turners do?", answered by three rows.
//!
//! - **Check it for me** listens for presses of the keys heard and reads
//!   them with the comfort check's own measure (`read_step`, the instant
//!   finding of R7): an instant key saves the keys as tap keys and says
//!   "Instant. Tap keying is turned on."; a key that reports holds says
//!   so and keeps hold keying, with the save row still to choose.
//! - **Yes, use tap keying** saves the dit and dah keys as tap keys.
//! - **No** saves them as held keys, as the save row above does.
//!
//! A straight key (one key heard, no dah) cannot tap: Yes, or a check that
//! finds an instant key, refuses with the reason in words, and nothing is
//! saved (R6). The setup's other rows and their order are unchanged, so
//! Enter on the save row still saves at once.

use std::time::Instant;

use super::{Got, LearnFrom, RowKey, SetupList};
use crate::app::App;
use crate::command::Effect;
use crate::cw_comfort::{MIN_PRESSES, RawRecord, Reading, presses, read_step};
use crate::cw_source::{Input, KeyName, Releases};

/// A check under way: when it began, and the presses heard since.
#[derive(Debug)]
pub(super) struct Checking {
    started: Instant,
    record: RawRecord,
}

/// What a check found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CheckFound {
    /// Not yet enough presses.
    Waiting,
    /// The key sends press and release together.
    Instant,
    /// The key reports how long it is held.
    Holds,
}

/// Reads the presses recorded: instant, holds, or not enough yet. Every
/// press of either learned key counts.
pub(crate) fn read_check(record: &RawRecord) -> CheckFound {
    let p = presses(&record.contacts, |_| true, 0.0, f64::INFINITY);
    match read_step(&p, &[], false) {
        Reading::TooFew(_) => CheckFound::Waiting,
        Reading::Read(m) if m.instant => CheckFound::Instant,
        Reading::Read(_) | Reading::Uneven => CheckFound::Holds,
    }
}

impl App {
    /// The learn step's keys, when it learns keyboard keys and has heard
    /// one: the dit, and the dah if heard.
    fn setup_tap_keys(&self) -> Option<(KeyName, Option<KeyName>)> {
        let s = self.cw_setup.run.as_ref()?;
        if s.list != SetupList::Learn {
            return None;
        }
        let l = s.learn.as_ref()?;
        if l.from != LearnFrom::Keys {
            return None;
        }
        let key = |g: Option<Got>| match g {
            Some(Got::Key(k)) => Some(k),
            _ => None,
        };
        Some((key(l.dit)?, key(l.dah)))
    }

    /// True while "Check it for me" listens.
    pub(super) fn setup_tap_checking(&self) -> bool {
        self.cw_setup
            .run
            .as_ref()
            .and_then(|s| s.learn.as_ref())
            .is_some_and(|l| l.check.is_some())
    }

    /// The question and its three answers, after the save row; none until
    /// a keyboard key is heard.
    pub(super) fn setup_tap_rows(&self) -> Vec<(RowKey, String)> {
        if self.setup_tap_keys().is_none() {
            return Vec::new();
        }
        let check = if self.setup_tap_checking() {
            self.msg("cw-setup-tap-row-checking")
        } else {
            self.msg("cw-setup-tap-row-check")
        };
        vec![
            (RowKey::TapAsk, self.msg("cw-setup-tap-ask")),
            (RowKey::TapCheck, check),
            (RowKey::TapYes, self.msg("cw-setup-tap-row-yes")),
            (RowKey::TapNo, self.msg("cw-setup-tap-row-no")),
        ]
    }

    /// Enter on one of the tap rows.
    pub(super) fn setup_tap_enter(&mut self, key: RowKey, now: Instant) -> Vec<Effect> {
        let Some((dit, dah)) = self.setup_tap_keys() else {
            return self.setup_stay(now);
        };
        match key {
            RowKey::TapAsk => {
                let msg = self.msg("cw-setup-tap-ask");
                self.setup_say_stay(&msg, now)
            }
            RowKey::TapCheck => {
                if let Some(l) = self.cw_setup.run.as_mut().and_then(|s| s.learn.as_mut()) {
                    l.check = Some(Checking {
                        started: now,
                        record: RawRecord::default(),
                    });
                }
                let msg = self.msg_args(
                    "cw-setup-tap-check-press",
                    &textweaver_lexicon::args!["count" => MIN_PRESSES as i64],
                );
                self.tell(&msg);
                if let Some(s) = self.cw_setup.run.as_mut() {
                    s.focus_to = Some(RowKey::TapCheck);
                }
                self.setup_show(now, true)
            }
            RowKey::TapYes => self.setup_tap_save(dit, dah, true, None, now),
            RowKey::TapNo => self.setup_tap_save(dit, dah, false, None, now),
            _ => self.setup_stay(now),
        }
    }

    /// Saves the keys heard, tapping or held; `said` goes before the
    /// saved line. A straight key cannot tap: refused in words (R6).
    fn setup_tap_save(
        &mut self,
        dit: KeyName,
        dah: Option<KeyName>,
        tap: bool,
        said: Option<String>,
        now: Instant,
    ) -> Vec<Effect> {
        if let Some(l) = self.cw_setup.run.as_mut().and_then(|s| s.learn.as_mut()) {
            l.check = None;
        }
        if tap && dah.is_none() {
            let msg = self.msg("cw-setup-tap-straight-refused");
            return self.setup_say_stay(&msg, now);
        }
        if let Some(said) = said {
            self.tell(&said);
        }
        self.setup_learn_save(
            LearnFrom::Keys,
            Some(Got::Key(dit)),
            dah.map(Got::Key),
            tap,
            now,
        )
    }

    /// A key event of a learned key while "Check it for me" listens: the
    /// press or release recorded, and the answer once there are enough.
    /// True when the check took the event.
    pub(super) fn setup_tap_check_event(&mut self, k: KeyName, down: bool, at: Instant) -> bool {
        let Some((dit, dah)) = self.setup_tap_keys() else {
            return false;
        };
        if k != dit && Some(k) != dah {
            return false;
        }
        let no_releases = self.cw_input.frontend().key_releases == Releases::NotReal;
        let found = {
            let Some(c) = self
                .cw_setup
                .run
                .as_mut()
                .and_then(|s| s.learn.as_mut())
                .and_then(|l| l.check.as_mut())
            else {
                return false;
            };
            let ms = at.saturating_duration_since(c.started).as_secs_f64() * 1000.0;
            c.record.contact(Input::Dit, down, ms);
            // Where no release comes, a press is an instant one.
            if down && no_releases {
                c.record.contact(Input::Dit, false, ms);
            }
            read_check(&c.record)
        };
        match found {
            CheckFound::Waiting => {}
            CheckFound::Instant => {
                let said = self.msg("cw-setup-tap-found-instant");
                let _ = self.setup_tap_save(dit, dah, true, Some(said), at);
            }
            CheckFound::Holds => {
                if let Some(l) = self.cw_setup.run.as_mut().and_then(|s| s.learn.as_mut()) {
                    l.check = None;
                }
                let msg = self.msg("cw-setup-tap-found-holds");
                self.tell(&msg);
                if let Some(s) = self.cw_setup.run.as_mut() {
                    s.focus_to = Some(RowKey::LearnSave);
                }
                self.setup_patch();
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(held: &[f64]) -> RawRecord {
        let mut r = RawRecord::default();
        for (i, h) in held.iter().enumerate() {
            let t = i as f64 * 400.0;
            r.contact(Input::Dit, true, t);
            r.contact(Input::Dit, false, t + h);
        }
        r
    }

    #[test]
    fn the_check_reads_instant_and_held_keys() {
        assert_eq!(read_check(&record(&[0.0; 4])), CheckFound::Waiting);
        assert_eq!(read_check(&record(&[0.0; 5])), CheckFound::Instant);
        assert_eq!(
            read_check(&record(&[1.0, 0.0, 2.0, 0.0, 1.0])),
            CheckFound::Instant
        );
        assert_eq!(
            read_check(&record(&[80.0, 90.0, 85.0, 100.0, 95.0])),
            CheckFound::Holds
        );
    }
}
