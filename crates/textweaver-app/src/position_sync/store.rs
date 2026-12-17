//! What position sync keeps between runs: one small file in the state
//! folder, `position-sync.json`, on this computer only (R6: never synced
//! or exported). It holds:
//!
//! - each book's own sync choice, until the download record holds it
//!   (R10; see [`Kept::choice`]);
//! - places not yet sent, one per book and server, at most
//!   [`UNSENT_MAX`], each dropped after [`UNSENT_DAYS`];
//! - the last offer the reader declined for each book.
//!
//! Books are named by their library key. No address, user name, key or
//! password is written: a waiting place is bound to its server's sync
//! address and user by a mark (a hash, [`mark`]), and a place whose mark
//! no longer matches is dropped, never sent to a moved address.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use textweaver_catalog::kosync::{Metadata, PlaceSent, UNSENT_DAYS, UNSENT_MAX};

/// The file's name in the state folder.
const FILE: &str = "position-sync.json";

/// A book's own sync choice, made with "Position sync for this book".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Choice {
    /// Sync with this server, by id.
    Server(String),
    /// No sync for this book.
    Off,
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
    /// The body's fields.
    pub document: String,
    pub progress: String,
    pub percentage: f64,
    pub device: String,
    pub device_id: String,
    /// Titles, only when the server's titles switch was on.
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub authors: Option<String>,
}

impl Unsent {
    /// A place kept from `body`.
    pub fn of(book: &str, server: &str, mark: &str, kept: i64, body: &PlaceSent) -> Unsent {
        let m = body.metadata.clone().unwrap_or_default();
        Unsent {
            book: book.to_owned(),
            server: server.to_owned(),
            mark: mark.to_owned(),
            kept,
            document: body.document.clone(),
            progress: body.progress.clone(),
            percentage: body.percentage,
            device: body.device.clone(),
            device_id: body.device_id.clone(),
            title: m.title,
            filename: m.filename,
            authors: m.authors,
        }
    }

    /// The body to send now; titles only with the switch on now as well.
    pub fn body(&self, titles: bool) -> PlaceSent {
        let has = self.title.is_some() || self.filename.is_some() || self.authors.is_some();
        PlaceSent {
            document: self.document.clone(),
            progress: self.progress.clone(),
            percentage: self.percentage,
            device: self.device.clone(),
            device_id: self.device_id.clone(),
            metadata: (titles && has).then(|| Metadata {
                filename: self.filename.clone(),
                title: self.title.clone(),
                authors: self.authors.clone(),
            }),
        }
    }
}

/// Everything in the file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Kept {
    /// Each book's own choice, by library key.
    #[serde(default)]
    pub choices: BTreeMap<String, Choice>,
    /// The last offer declined, by library key.
    #[serde(default)]
    pub declined: BTreeMap<String, Declined>,
    /// Places waiting, oldest first.
    #[serde(default)]
    pub unsent: Vec<Unsent>,
}

impl Kept {
    /// Book `book`'s own choice, if it has one.
    pub fn choice(&self, book: &str) -> Option<&Choice> {
        self.choices.get(book)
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

    /// Drops places older than [`UNSENT_DAYS`] at `now`.
    pub fn drop_old(&mut self, now: i64) {
        let limit = i64::try_from(UNSENT_DAYS * 86_400).unwrap_or(i64::MAX);
        self.unsent.retain(|u| now.saturating_sub(u.kept) <= limit);
    }

    /// Drops everything kept for server `id`: its places, and the books'
    /// choices naming it.
    pub fn forget_server(&mut self, id: &str) {
        self.unsent.retain(|u| u.server != id);
        self.choices
            .retain(|_, c| !matches!(c, Choice::Server(s) if s == id));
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

/// The file's contents; empty when there is none or it cannot be read.
pub(crate) fn read(state_dir: &Path) -> Kept {
    std::fs::read(path(state_dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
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
            progress: "1".into(),
            percentage: 0.5,
            device: "textweaver".into(),
            device_id: "d".into(),
            title: Some("A Book".into()),
            filename: None,
            authors: None,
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
    fn titles_go_only_with_the_switch_on_now() {
        let p = place("a", "s", 0);
        assert!(p.body(false).metadata.is_none());
        assert_eq!(
            p.body(true).metadata.and_then(|m| m.title).as_deref(),
            Some("A Book")
        );
    }

    #[test]
    fn forgetting_a_server_drops_its_places_and_choices() {
        let mut k = Kept::default();
        k.keep(place("a", "s", 0));
        k.keep(place("a", "t", 0));
        k.choices.insert("a".into(), Choice::Server("s".into()));
        k.choices.insert("b".into(), Choice::Off);
        k.forget_server("s");
        assert_eq!(k.unsent.len(), 1);
        assert_eq!(k.choices.len(), 1);
    }

    #[test]
    fn the_mark_names_no_address_or_user() {
        let m = mark("print-of-address", "reader");
        assert_eq!(m.len(), 40);
        assert!(!m.contains("reader"));
        assert_ne!(m, mark("print-of-address", "other"));
    }
}
