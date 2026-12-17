//! What position sync keeps between runs: one small file in the state
//! folder, `position-sync.json`, on this computer only (R6: never synced
//! or exported). It holds:
//!
//! - places not yet sent, one per book and server, at most
//!   [`UNSENT_MAX`], each dropped after [`UNSENT_DAYS`];
//! - the last offer the reader declined for each book.
//!
//! Books are named by their library key. No address, user name, key,
//! password, device name or title is written: a waiting place keeps only
//! its document, position string and percentage, and is bound to its
//! server's sync address and user by a mark (a hash, [`mark`]); a place
//! whose mark no longer matches is dropped, never sent to a moved address.
//! When a place is sent again, its body is made anew with this computer's
//! device name and id and the titles switch as they are then.
//!
//! The file is not trusted when read back: over [`MAX_FILE_BYTES`] it is
//! not read, and a place that does not hold a 32-digit document, a
//! position string within the crate's limit and a percentage from 0 to 1
//! is dropped.
//!
//! A book's own sync choice lives in the download record beside the book
//! (R10, crate::catalog_download). Only a book whose record cannot hold
//! it keeps a choice here ([`Kept::own`]): a book with no record keeps
//! "off", and a book whose record is no longer trusted keeps "off" or
//! "as other books". Older files held other choices here; only "off" is
//! read from them.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use textweaver_catalog::kosync::{PlaceSent, UNSENT_DAYS, UNSENT_MAX};
use textweaver_catalog::position::MAX_PROGRESS_BYTES;

/// The file's name in the state folder.
const FILE: &str = "position-sync.json";

/// The largest file read back: far above 200 places and the declined
/// offers of a large library.
pub(crate) const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// A book's own sync choice, made with "Position sync for this book" and
/// kept in the book's download record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// Sync with this server, by id.
    Server(String),
    /// No sync for this book.
    Off,
}

/// The words for [`Own`] in the file.
const OFF: &str = "off";
const AS_OTHER_BOOKS: &str = "as_other_books";

/// A book's own choice kept in this file, for a book whose download
/// record cannot hold it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Own {
    /// No sync for this book.
    Off,
    /// As other books: only for a book whose record is no longer trusted,
    /// which would otherwise sync with no server.
    AsOtherBooks,
}

/// The last offer the reader declined for a book: the same place from the
/// same device is not offered again by itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Declined {
    pub device_id: String,
    pub progress: String,
    pub time: Option<i64>,
}

/// A place not yet sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Unsent {
    /// The book, by its library key.
    pub book: String,
    /// The server, by id.
    pub server: String,
    /// The mark of the sync address and user it was made for ([`mark`]).
    pub mark: String,
    /// When it was kept, in seconds since 1970.
    pub kept: i64,
    /// The document it was named as (32 hex digits).
    pub document: String,
    /// The position string and the percentage.
    pub progress: String,
    pub percentage: f64,
}

impl Unsent {
    /// A place kept from `body`.
    pub fn of(book: &str, server: &str, mark: &str, kept: i64, body: &PlaceSent) -> Unsent {
        Unsent {
            book: book.to_owned(),
            server: server.to_owned(),
            mark: mark.to_owned(),
            kept,
            document: body.document.clone(),
            progress: body.progress.clone(),
            percentage: body.percentage,
        }
    }

    /// True when every field is one a sent place could hold.
    pub fn sound(&self) -> bool {
        self.document.len() == 32
            && self
                .document
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            && !self.progress.is_empty()
            && self.progress.len() <= MAX_PROGRESS_BYTES
            && self.percentage.is_finite()
            && (0.0..=1.0).contains(&self.percentage)
    }
}

/// Everything in the file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Kept {
    /// The own choices of books whose download record cannot hold one,
    /// by library key ([`Kept::own`]). Read as plain values, so a choice
    /// of an older file that is not understood is ignored, never an error.
    #[serde(default)]
    pub choices: BTreeMap<String, serde_json::Value>,
    /// The last offer declined, by library key.
    #[serde(default)]
    pub declined: BTreeMap<String, Declined>,
    /// Places waiting, oldest first.
    #[serde(default)]
    pub unsent: Vec<Unsent>,
}

impl Kept {
    /// Book `book`'s own choice kept here, if it is one understood.
    pub fn own(&self, book: &str) -> Option<Own> {
        match self.choices.get(book)?.as_str()? {
            OFF => Some(Own::Off),
            AS_OTHER_BOOKS => Some(Own::AsOtherBooks),
            _ => None,
        }
    }

    /// Sets book `book`'s own choice kept here; `None` clears it.
    pub fn set_own(&mut self, book: &str, own: Option<Own>) {
        match own {
            Some(Own::Off) => {
                self.choices.insert(book.to_owned(), OFF.into());
            }
            Some(Own::AsOtherBooks) => {
                self.choices.insert(book.to_owned(), AS_OTHER_BOOKS.into());
            }
            None => {
                self.choices.remove(book);
            }
        }
    }

    /// Keeps `place`: it replaces the one waiting for the same book and
    /// server; the oldest go past [`UNSENT_MAX`].
    pub fn keep(&mut self, place: Unsent) {
        self.unsent
            .retain(|u| !(u.book == place.book && u.server == place.server));
        self.unsent.push(place);
        let over = self.unsent.len().saturating_sub(UNSENT_MAX);
        self.unsent.drain(..over);
    }

    /// Drops places older than [`UNSENT_DAYS`] at `now`, and any that is
    /// not sound.
    pub fn drop_old(&mut self, now: i64) {
        let limit = i64::try_from(UNSENT_DAYS * 86_400).unwrap_or(i64::MAX);
        self.unsent
            .retain(|u| u.sound() && now.saturating_sub(u.kept) <= limit);
    }

    /// Drops everything kept for server `id`: its places.
    pub fn forget_server(&mut self, id: &str) {
        self.unsent.retain(|u| u.server != id);
    }
}

/// The mark of a sync address and user: a hash of the address's own
/// fingerprint (as saved with the server) and the user name, so neither
/// is written.
pub(crate) fn mark(origin: &str, user: &str) -> String {
    let mut h = Sha1::new();
    h.update(b"position-sync");
    h.update([0u8]);
    h.update(origin.as_bytes());
    h.update([0u8]);
    h.update(user.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn path(state_dir: &Path) -> PathBuf {
    state_dir.join(FILE)
}

/// The file's contents; empty when there is none, it cannot be read, or
/// it is larger than [`MAX_FILE_BYTES`]. Unsound places are dropped.
pub(crate) fn read(state_dir: &Path) -> Kept {
    let Ok(file) = std::fs::File::open(path(state_dir)) else {
        return Kept::default();
    };
    let mut bytes = Vec::new();
    if file
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() as u64 > MAX_FILE_BYTES
    {
        log::warn!("position sync state not read");
        return Kept::default();
    }
    let mut kept: Kept = serde_json::from_slice(&bytes).unwrap_or_default();
    kept.unsent.retain(Unsent::sound);
    kept
}

/// Writes the file whole.
pub(crate) fn write(state_dir: &Path, kept: &Kept) {
    let Ok(text) = serde_json::to_vec_pretty(kept) else {
        return;
    };
    let saved = std::fs::create_dir_all(state_dir).is_ok()
        && textweaver_store::atomic_write(&path(state_dir), &text).is_ok();
    if !saved {
        log::warn!("position sync state not saved");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(book: &str, server: &str, kept: i64) -> Unsent {
        Unsent {
            book: book.into(),
            server: server.into(),
            mark: "m".into(),
            kept,
            document: "0".repeat(32),
            progress: "tw:0.5000".into(),
            percentage: 0.5,
        }
    }

    #[test]
    fn one_place_per_book_and_server_at_most_the_limit() {
        let mut k = Kept::default();
        k.keep(place("a", "s", 1));
        k.keep(place("a", "s", 2));
        k.keep(place("a", "t", 3));
        assert_eq!(k.unsent.len(), 2);
        assert_eq!(k.unsent[0].kept, 2, "the newer place replaced the older");
        for i in 0..(UNSENT_MAX + 5) {
            k.keep(place(&format!("b{i}"), "s", 10));
        }
        assert_eq!(k.unsent.len(), UNSENT_MAX);
        assert_eq!(
            k.unsent.last().unwrap().book,
            format!("b{}", UNSENT_MAX + 4)
        );
    }

    #[test]
    fn old_places_go_after_four_weeks() {
        let mut k = Kept::default();
        let day = 86_400;
        k.keep(place("a", "s", 0));
        k.keep(place("b", "s", 20 * day));
        k.drop_old(29 * day);
        assert_eq!(k.unsent.len(), 1);
        assert_eq!(k.unsent[0].book, "b");
    }

    #[test]
    fn an_older_files_off_choices_are_read_and_the_rest_ignored() {
        let k: Kept = serde_json::from_str(
            r#"{"choices":{"a":{"server":"s"},"b":"off","c":"elsewhere","d":7}}"#,
        )
        .unwrap();
        assert_eq!(k.own("a"), None);
        assert_eq!(k.own("b"), Some(Own::Off));
        assert_eq!(k.own("c"), None);
        assert_eq!(k.own("d"), None);
        let mut k = k;
        k.set_own("a", Some(Own::AsOtherBooks));
        k.set_own("b", None);
        assert_eq!(k.own("a"), Some(Own::AsOtherBooks));
        assert_eq!(k.own("b"), None);
    }

    #[test]
    fn forgetting_a_server_drops_its_places() {
        let mut k = Kept::default();
        k.keep(place("a", "s", 0));
        k.keep(place("a", "t", 0));
        k.forget_server("s");
        assert_eq!(k.unsent.len(), 1);
        assert_eq!(k.unsent[0].server, "t");
    }

    #[test]
    fn the_mark_names_no_address_or_user() {
        let m = mark("print-of-address", "reader");
        assert_eq!(m.len(), 40);
        assert!(!m.contains("reader"));
        assert_ne!(m, mark("print-of-address", "other"));
    }

    #[test]
    fn a_hostile_file_is_not_trusted() {
        let dir = tempfile::tempdir().unwrap();
        let mut k = Kept::default();
        k.unsent.push(place("good", "s", 0));
        let mut wide = place("wide", "s", 0);
        wide.percentage = 7.0;
        k.unsent.push(wide);
        let mut odd = place("odd", "s", 0);
        odd.document = "not a document".into();
        k.unsent.push(odd);
        let mut long = place("long", "s", 0);
        long.progress = "x".repeat(MAX_PROGRESS_BYTES + 1);
        k.unsent.push(long);
        write(dir.path(), &k);
        let back = read(dir.path());
        assert_eq!(back.unsent.len(), 1);
        assert_eq!(back.unsent[0].book, "good");
        // A file over the limit is not read at all.
        let big = vec![b' '; usize::try_from(MAX_FILE_BYTES).unwrap() + 10];
        std::fs::write(path(dir.path()), big).unwrap();
        assert_eq!(read(dir.path()), Kept::default());
    }
}
