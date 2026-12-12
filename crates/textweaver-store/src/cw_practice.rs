//! CW practice progress: the Koch lesson reached, the latest scores and
//! the record of misses, in `cw-practice.json` in the data folder, so each
//! person's data folder (their profile on the computer) keeps its own.
//!
//! Like `stats.json`, it is this computer's: sync carries per-document
//! data, and this file belongs to no document. A later version may sync
//! it.
//!
//! - **The record of misses** (`characters`): for each character, the last
//!   [`CHAR_HISTORY`] outcomes for copying and for sending, oldest first,
//!   `1` right and `0` missed. Nothing ages by the calendar.
//! - **Format 2** ([`CW_PRACTICE_FORMAT`]) adds `characters`, and the two
//!   fields `mode` and `words` of a round, each left out at its default, so
//!   the last release, which keeps unknown keys and ignores unknown
//!   fields, still reads the file. A file without `characters` loads as it
//!   is; its presence decides, never the version number.
//! - **A damaged file** is set aside, never written over
//!   ([`CwPractice::load_checked`]).
//!
//! The format is a proposal for the owner's review; it is not frozen.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::settings::CwPracticeMode;
use crate::{Paths, StoreError, atomic_write};

/// The format of `cw-practice.json` this version writes.
pub const CW_PRACTICE_FORMAT: u32 = 2;

/// The scores kept; older ones are dropped.
pub const RECENT_MAX: usize = 20;

/// The outcomes kept for one character in one mode; older ones are dropped.
pub const CHAR_HISTORY: usize = 20;

/// What a round practiced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Drill {
    /// A Koch lesson's characters.
    Koch,
    /// Random characters from the whole Koch course.
    Characters,
    /// Random words: from the built-in list, made-up call signs, or the
    /// open document ([`WordSource`]).
    Words,
}

/// Where a word round's words came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WordSource {
    /// The built-in list. The default; not written.
    #[default]
    List,
    /// Made-up call signs.
    Callsigns,
    /// The open document.
    Document,
}

/// For `skip_serializing_if`: copying is the default and is not written.
fn is_copy(mode: &CwPracticeMode) -> bool {
    *mode == CwPracticeMode::Copy
}

/// For `skip_serializing_if`: the built-in list is the default and is not
/// written.
fn is_list(words: &WordSource) -> bool {
    *words == WordSource::List
}

/// One finished round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PracticeScore {
    /// When it finished (Unix seconds, UTC).
    pub at: i64,
    /// What it practiced.
    pub drill: Drill,
    /// The Koch lesson practiced, for a Koch round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lesson: Option<u8>,
    /// Characters copied right.
    pub correct: u32,
    /// Characters sent.
    pub total: u32,
    /// Copied or sent. Copy is the default and is not written.
    #[serde(default, skip_serializing_if = "is_copy")]
    pub mode: CwPracticeMode,
    /// For a word round, where the words came from.
    #[serde(default, skip_serializing_if = "is_list")]
    pub words: WordSource,
}

/// How one character has gone lately: outcomes oldest first, `1` right and
/// `0` missed, at most [`CHAR_HISTORY`] each.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CharRecord {
    /// When copying.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub copy: String,
    /// When sending.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub send: String,
}

impl CharRecord {
    fn of(&self, mode: CwPracticeMode) -> &String {
        match mode {
            CwPracticeMode::Copy => &self.copy,
            CwPracticeMode::Send => &self.send,
        }
    }

    fn of_mut(&mut self, mode: CwPracticeMode) -> &mut String {
        match mode {
            CwPracticeMode::Copy => &mut self.copy,
            CwPracticeMode::Send => &mut self.send,
        }
    }
}

/// `cw-practice.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CwPractice {
    /// Format version ([`CW_PRACTICE_FORMAT`]).
    pub version: u32,
    /// The Koch lesson reached: 1 is K and M, and each later lesson adds a
    /// character (40 has all 41).
    pub koch_lesson: u8,
    /// The latest rounds, oldest first, at most [`RECENT_MAX`].
    pub recent: Vec<PracticeScore>,
    /// The record of misses, by character (upper case, one character).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub characters: BTreeMap<String, CharRecord>,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Default for CwPractice {
    fn default() -> Self {
        CwPractice {
            version: CW_PRACTICE_FORMAT,
            koch_lesson: 1,
            recent: Vec::new(),
            characters: BTreeMap::new(),
            extra: serde_json::Map::new(),
        }
    }
}

/// How `cw-practice.json` was found.
#[derive(Debug)]
pub enum Loaded {
    /// Read, or absent (a learner at lesson 1).
    Read(CwPractice),
    /// It did not parse and was set aside under this path.
    SetAside(std::path::PathBuf),
    /// It exists and could not be read or set aside: do not write it.
    Unreadable(String),
}

/// The outcome signs of `s`, `0` and `1` only, oldest first.
fn signs(s: &str) -> impl DoubleEndedIterator<Item = char> + '_ {
    s.chars().filter(|c| matches!(c, '0' | '1'))
}

impl CwPractice {
    /// Loads `cw-practice.json`; a missing file is a learner at lesson 1.
    pub fn load(paths: &Paths) -> Result<CwPractice, StoreError> {
        let path = paths.cw_practice_file();
        match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| StoreError::Parse {
                path,
                message: e.to_string(),
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(CwPractice::default()),
            Err(source) => Err(StoreError::Io { path, source }),
        }
    }

    /// True when the learner has practiced before on this computer: the
    /// record holds a Koch lesson above 1 or at least one round, or it
    /// exists and cannot be read or parsed (a record exists all the same).
    /// Reads with [`load`](Self::load), which has no side effects: a
    /// damaged file is not set aside here. The learning tools' switch
    /// (`[speech.cw] learning`) follows this while the user has never set
    /// it.
    pub fn practiced_before(paths: &Paths) -> bool {
        match Self::load(paths) {
            Ok(p) => p.koch_lesson > 1 || !p.recent.is_empty(),
            Err(_) => true,
        }
    }

    /// [`load`](Self::load), with a file that does not parse set aside
    /// first, so the next save cannot write over what it holds. A file
    /// that exists and cannot be read, or could not be set aside, is
    /// [`Loaded::Unreadable`]: the caller must not write it.
    pub fn load_checked(paths: &Paths) -> Loaded {
        let path = paths.cw_practice_file();
        match Self::load(paths) {
            Ok(p) => Loaded::Read(p),
            Err(StoreError::Parse { message, .. }) => {
                match crate::atomic::set_aside(&path, &message) {
                    Some(aside) => Loaded::SetAside(aside),
                    None => Loaded::Unreadable(message),
                }
            }
            Err(e) => Loaded::Unreadable(e.to_string()),
        }
    }

    /// Saves `cw-practice.json` atomically, as format 2, or as the file's
    /// own version when that is later.
    pub fn save(&self, paths: &Paths) -> Result<(), StoreError> {
        let path = paths.cw_practice_file();
        let mut out = self.clone();
        out.version = self.version.max(CW_PRACTICE_FORMAT);
        let text = serde_json::to_string_pretty(&out).map_err(|e| StoreError::Parse {
            path: path.clone(),
            message: e.to_string(),
        })?;
        atomic_write(&path, text.as_bytes())
    }

    /// Adds a finished round, dropping the oldest past [`RECENT_MAX`].
    pub fn record(&mut self, score: PracticeScore) {
        self.recent.push(score);
        let over = self.recent.len().saturating_sub(RECENT_MAX);
        self.recent.drain(..over);
    }

    /// Adds `right` right outcomes, then `missed` missed ones, for `c` in
    /// `mode`, keeping the latest [`CHAR_HISTORY`]. A string that gets an
    /// outcome loses any sign other than `0` and `1`; with nothing to add,
    /// nothing changes.
    pub fn record_character(&mut self, c: char, mode: CwPracticeMode, right: u32, missed: u32) {
        if right == 0 && missed == 0 {
            return;
        }
        let key: String = c.to_uppercase().collect();
        let s = self.characters.entry(key).or_default().of_mut(mode);
        let mut kept: String = signs(s).collect();
        let take = |n: u32| usize::try_from(n).unwrap_or(usize::MAX).min(CHAR_HISTORY);
        kept.extend(std::iter::repeat_n('1', take(right)));
        kept.extend(std::iter::repeat_n('0', take(missed)));
        let over = kept.len().saturating_sub(CHAR_HISTORY);
        *s = kept[over..].to_owned();
    }

    /// How often `c` was asked and missed in `mode`, over the latest
    /// [`CHAR_HISTORY`] outcomes kept. A key that is not one character is
    /// never read.
    pub fn character_counts(&self, c: char, mode: CwPracticeMode) -> (u32, u32) {
        let key: String = c.to_uppercase().collect();
        let Some(r) = self.characters.get(&key) else {
            return (0, 0);
        };
        let (mut asked, mut missed) = (0u32, 0u32);
        for sign in signs(r.of(mode)).rev().take(CHAR_HISTORY) {
            asked += 1;
            missed += u32::from(sign == '0');
        }
        (asked, missed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Paths under `dir`, with the data folder made, for a test that
    /// writes the file itself.
    fn data_paths(dir: &std::path::Path) -> Paths {
        let paths = Paths::under(dir);
        std::fs::create_dir_all(paths.cw_practice_file().parent().unwrap()).unwrap();
        paths
    }

    fn score(at: i64) -> PracticeScore {
        PracticeScore {
            at,
            drill: Drill::Koch,
            lesson: Some(3),
            correct: 46,
            total: 50,
            mode: CwPracticeMode::Copy,
            words: WordSource::List,
        }
    }

    #[test]
    fn progress_round_trips_and_a_missing_file_is_lesson_one() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::under(dir.path());
        assert_eq!(CwPractice::load(&paths).unwrap(), CwPractice::default());
        let mut p = CwPractice {
            koch_lesson: 3,
            ..CwPractice::default()
        };
        p.record(score(10));
        p.extra
            .insert("future".into(), serde_json::Value::Bool(true));
        p.save(&paths).unwrap();
        assert_eq!(CwPractice::load(&paths).unwrap(), p);
        let text = std::fs::read_to_string(paths.cw_practice_file()).unwrap();
        assert!(text.contains("\"koch_lesson\": 3"), "{text}");
        assert!(text.contains("\"drill\": \"koch\""), "{text}");
        // The defaults of the new fields are not written.
        assert!(!text.contains("\"mode\""), "{text}");
        assert!(!text.contains("\"words\""), "{text}");
        assert!(!text.contains("\"characters\""), "{text}");
    }

    #[test]
    fn only_the_latest_scores_are_kept() {
        let mut p = CwPractice::default();
        for at in 0..25 {
            p.record(score(at));
        }
        assert_eq!(p.recent.len(), RECENT_MAX);
        assert_eq!(p.recent[0].at, 5);
        assert_eq!(p.recent[RECENT_MAX - 1].at, 24);
    }

    #[test]
    fn a_file_without_the_record_loads_and_saves_as_format_2() {
        let dir = tempfile::tempdir().unwrap();
        let paths = data_paths(dir.path());
        let old = r#"{"version": 1, "koch_lesson": 4, "recent": []}"#;
        std::fs::write(paths.cw_practice_file(), old).unwrap();
        let Loaded::Read(p) = CwPractice::load_checked(&paths) else {
            panic!("not read");
        };
        assert_eq!((p.version, p.koch_lesson), (1, 4));
        assert!(p.characters.is_empty());
        // Loading does not rewrite it.
        assert_eq!(
            std::fs::read_to_string(paths.cw_practice_file()).unwrap(),
            old
        );
        p.save(&paths).unwrap();
        let text = std::fs::read_to_string(paths.cw_practice_file()).unwrap();
        assert!(text.contains("\"version\": 2"), "{text}");
    }

    #[test]
    fn a_later_version_number_is_not_lowered() {
        let dir = tempfile::tempdir().unwrap();
        let paths = data_paths(dir.path());
        std::fs::write(paths.cw_practice_file(), r#"{"version": 7}"#).unwrap();
        let p = CwPractice::load(&paths).unwrap();
        p.save(&paths).unwrap();
        let text = std::fs::read_to_string(paths.cw_practice_file()).unwrap();
        assert!(text.contains("\"version\": 7"), "{text}");
    }

    #[test]
    fn only_the_latest_twenty_outcomes_are_kept() {
        let mut p = CwPractice::default();
        p.record_character('k', CwPracticeMode::Copy, 0, 5);
        p.record_character('K', CwPracticeMode::Copy, 18, 0);
        // 23 outcomes: the three oldest misses are gone.
        assert_eq!(p.characters["K"].copy, format!("00{}", "1".repeat(18)));
        assert_eq!(p.character_counts('K', CwPracticeMode::Copy), (20, 2));
        // One more right pushes the oldest miss out.
        p.record_character('K', CwPracticeMode::Copy, 1, 0);
        assert_eq!(p.character_counts('K', CwPracticeMode::Copy), (20, 1));
        // A burst longer than the history keeps its latest.
        p.record_character('M', CwPracticeMode::Copy, 30, 30);
        assert_eq!(p.characters["M"].copy, "0".repeat(20));
    }

    #[test]
    fn rights_are_recorded_before_misses_and_modes_stay_apart() {
        let mut p = CwPractice::default();
        p.record_character('R', CwPracticeMode::Send, 2, 1);
        p.record_character('R', CwPracticeMode::Copy, 1, 0);
        assert_eq!(p.characters["R"].send, "110");
        assert_eq!(p.characters["R"].copy, "1");
        assert_eq!(p.character_counts('R', CwPracticeMode::Send), (3, 1));
        assert_eq!(p.character_counts('r', CwPracticeMode::Copy), (1, 0));
        assert_eq!(p.character_counts('X', CwPracticeMode::Copy), (0, 0));
        // Nothing to add changes nothing.
        p.record_character('Q', CwPracticeMode::Send, 0, 0);
        assert!(!p.characters.contains_key("Q"));
    }

    /// The last release's types, kept here as they were (format 1), read a
    /// format 2 file: the record among the unknown keys, the two new
    /// fields of a round ignored.
    #[test]
    fn the_last_release_reads_a_format_2_file() {
        #[derive(Debug, Deserialize, Serialize)]
        #[serde(rename_all = "snake_case")]
        enum OldDrill {
            Koch,
            Characters,
            Words,
        }
        #[derive(Debug, Deserialize, Serialize)]
        struct OldScore {
            at: i64,
            drill: OldDrill,
            #[serde(default)]
            lesson: Option<u8>,
            correct: u32,
            total: u32,
        }
        #[derive(Debug, Deserialize, Serialize)]
        #[serde(default)]
        struct OldPractice {
            version: u32,
            koch_lesson: u8,
            recent: Vec<OldScore>,
            #[serde(flatten)]
            extra: serde_json::Map<String, serde_json::Value>,
        }
        impl Default for OldPractice {
            fn default() -> Self {
                OldPractice {
                    version: 1,
                    koch_lesson: 1,
                    recent: Vec::new(),
                    extra: serde_json::Map::new(),
                }
            }
        }
        let mut p = CwPractice {
            koch_lesson: 3,
            ..CwPractice::default()
        };
        p.record(PracticeScore {
            mode: CwPracticeMode::Send,
            ..score(20)
        });
        p.record(PracticeScore {
            drill: Drill::Words,
            lesson: None,
            words: WordSource::Callsigns,
            ..score(30)
        });
        p.record_character('K', CwPracticeMode::Copy, 3, 1);
        let text = serde_json::to_string_pretty(&p).unwrap();
        assert!(text.contains("\"mode\": \"send\""), "{text}");
        assert!(text.contains("\"words\": \"callsigns\""), "{text}");
        assert!(text.contains("\"drill\": \"words\""), "{text}");
        let old: OldPractice = serde_json::from_str(&text).unwrap();
        assert_eq!(old.koch_lesson, 3);
        assert_eq!(old.recent.len(), 2);
        assert!(old.extra.contains_key("characters"));
        // And the last release writes the record back as it found it.
        let back = serde_json::to_string(&old).unwrap();
        let again: CwPractice = serde_json::from_str(&back).unwrap();
        assert_eq!(again.characters, p.characters);
    }

    #[test]
    fn odd_entries_are_ignored_and_kept() {
        let text = r#"{
            "characters": {
                "KM": { "copy": "0000" },
                "K": { "copy": "1x1y0", "send": "z01" },
                "R": { "copy": "1?1" }
            }
        }"#;
        let mut p: CwPractice = serde_json::from_str(text).unwrap();
        // An odd sign counts for nothing.
        assert_eq!(p.character_counts('K', CwPracticeMode::Copy), (3, 1));
        // A key that is not one character is never read.
        assert_eq!(p.character_counts('M', CwPracticeMode::Copy), (0, 0));
        // A string that gets an outcome loses its odd signs; others stay.
        p.record_character('K', CwPracticeMode::Copy, 1, 0);
        assert_eq!(p.characters["K"].copy, "1101");
        assert_eq!(p.characters["K"].send, "z01");
        assert_eq!(p.characters["R"].copy, "1?1");
        assert_eq!(p.characters["KM"].copy, "0000");
        // Odd signs do not count toward the twenty.
        let mut q: CwPractice = serde_json::from_str(&format!(
            r#"{{"characters":{{"E":{{"copy":"{}"}}}}}}"#,
            "x".repeat(30)
        ))
        .unwrap();
        q.record_character('E', CwPracticeMode::Copy, 20, 0);
        assert_eq!(q.characters["E"].copy, "1".repeat(20));
    }

    #[test]
    fn a_damaged_file_is_set_aside_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let paths = data_paths(dir.path());
        let damaged = "{ \"koch_lesson\": 9, ";
        std::fs::write(paths.cw_practice_file(), damaged).unwrap();
        let Loaded::SetAside(aside) = CwPractice::load_checked(&paths) else {
            panic!("not set aside");
        };
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), damaged);
        assert!(!paths.cw_practice_file().exists());
        // What is saved next lands beside it, not over it.
        CwPractice::default().save(&paths).unwrap();
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), damaged);
        // A missing file is a learner at lesson 1, nothing owed.
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            CwPractice::load_checked(&Paths::under(dir.path())),
            Loaded::Read(p) if p.koch_lesson == 1
        ));
    }

    /// The learning tools' record rule reads the record without side
    /// effects: no file, or lesson 1 with no rounds, is no practice; a
    /// lesson above 1, a round, or a file that does not parse is practice,
    /// and the damaged file stays where it is.
    #[test]
    fn practice_before_is_read_without_side_effects() {
        let dir = tempfile::tempdir().unwrap();
        let paths = data_paths(dir.path());
        assert!(!CwPractice::practiced_before(&paths), "no file");
        CwPractice::default().save(&paths).unwrap();
        assert!(!CwPractice::practiced_before(&paths), "lesson 1, no rounds");
        CwPractice {
            koch_lesson: 2,
            ..CwPractice::default()
        }
        .save(&paths)
        .unwrap();
        assert!(CwPractice::practiced_before(&paths), "lesson 2");
        let mut p = CwPractice::default();
        p.record(score(10));
        p.save(&paths).unwrap();
        assert!(CwPractice::practiced_before(&paths), "one round");
        let damaged = "{ \"koch_lesson\": 9, ";
        std::fs::write(paths.cw_practice_file(), damaged).unwrap();
        assert!(CwPractice::practiced_before(&paths), "a damaged record");
        assert_eq!(
            std::fs::read_to_string(paths.cw_practice_file()).unwrap(),
            damaged,
            "nothing is set aside"
        );
    }
}
