//! The download record beside the books (E5, R10): one small file in each
//! server's folder, `.textweaver/catalog-record.json`, keyed by the book's
//! file name. It says where each book came from and holds the book's own
//! position sync choice, so both outlive the bookshelf's limit of 500
//! entries. It has a name of its own and shares no file of the library.
//!
//! It holds no address with a secret part: a book's link is kept in its
//! stored form ([`textweaver_catalog::SecretLink::stored`]), which never
//! holds a key. A record read back is checked as if it came from a
//! server: a key that is not a plain file name, a link that does not
//! pass, or a file over [`MAX_BYTES`] is left out, never trusted.
//!
//! The form, version 1:
//!
//! ```json
//! {
//!   "version": 1,
//!   "books": {
//!     "melville-moby-dick.epub": {
//!       "server": "home-shelf",
//!       "server_name": "Home shelf",
//!       "entry": "urn:example:moby",
//!       "link": "https://example.org/get/1.epub",
//!       "updated": "2026-12-01T00:00:00Z",
//!       "format": "application/epub+zip",
//!       "size": 1258291,
//!       "title": "Moby-Dick",
//!       "sync": ""
//!     }
//!   }
//! }
//! ```
//!
//! `sync` is the book's own position sync choice: empty for none (the
//! server it came from, as position sync decides), `off`, or another
//! saved server's id. Forgetting a server removes its id from every
//! book's choice; the books and the record stay, and the record keeps the
//! server's name ("From Home shelf").

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use textweaver_catalog::{SecretLink, clean_text, date_seconds};

use super::name::is_plain;

/// The folder in each server's folder for textweaver's own files: the
/// record, and the partial downloads. The library never lists a name
/// that starts with a dot.
pub(crate) const OWN_DIR: &str = ".textweaver";

/// The record's file name, in [`OWN_DIR`].
pub(crate) const RECORD_FILE: &str = "catalog-record.json";

/// The largest record read.
pub(crate) const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The record's version.
const VERSION: u32 = 1;

/// The longest text kept in one of its fields.
const FIELD_MAX: usize = 1024;

/// One downloaded book: where it came from, and its own sync choice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Book {
    /// The saved server's id.
    pub(crate) server: String,
    /// The server's name when the book came, kept after it is forgotten.
    pub(crate) server_name: String,
    /// The catalog entry's id.
    pub(crate) entry: String,
    /// The book's link in its stored form, never with a key.
    pub(crate) link: String,
    /// The entry's updated date, as the catalog gave it.
    pub(crate) updated: Option<String>,
    /// The media type offered.
    pub(crate) format: String,
    /// The file's size in bytes.
    pub(crate) size: u64,
    /// The book's title.
    pub(crate) title: String,
    /// The book's own position sync choice: empty, `off`, or a server id.
    pub(crate) sync: String,
}

/// A server folder's record.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Record {
    version: u32,
    /// The books, by file name.
    pub(crate) books: BTreeMap<String, Book>,
}

/// The record file of a server's folder.
pub(crate) fn file_in(folder: &Path) -> PathBuf {
    folder.join(OWN_DIR).join(RECORD_FILE)
}

/// Text from the record cleaned as text from a server is.
fn clean(text: &str) -> String {
    clean_text(text, FIELD_MAX)
}

impl Book {
    /// The book with every field checked; `None` when its link does not
    /// pass as a stored link.
    fn checked(mut self) -> Option<Book> {
        SecretLink::from_stored(&self.link)?;
        self.server = clean(&self.server);
        self.server_name = clean(&self.server_name);
        self.entry = clean(&self.entry);
        self.updated = self.updated.map(|u| clean(&u));
        self.format = clean(&self.format);
        self.title = clean(&self.title);
        self.sync = clean(&self.sync);
        Some(self)
    }
}

/// Reads the record of `folder`; an empty one when there is none, or it
/// cannot be read. Entries that do not pass are left out.
pub(crate) fn load(folder: &Path) -> Record {
    let file = file_in(folder);
    let fits = std::fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES);
    if !fits {
        return Record::default();
    }
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Record::default();
    };
    let Ok(read) = serde_json::from_str::<Record>(&text) else {
        log::warn!("catalog record: not readable, left as it is");
        return Record::default();
    };
    let books = read
        .books
        .into_iter()
        .filter(|(name, _)| is_plain(name))
        .filter_map(|(name, b)| Some((name, b.checked()?)))
        .collect();
    Record {
        version: VERSION,
        books,
    }
}

/// Writes the record of `folder`, whole, through a temporary file.
pub(crate) fn save(folder: &Path, record: &Record) -> std::io::Result<()> {
    let file = file_in(folder);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut out = record.clone();
    out.version = VERSION;
    let text = serde_json::to_string_pretty(&out).map_err(std::io::Error::other)?;
    textweaver_store::atomic_write(&file, text.as_bytes()).map_err(std::io::Error::other)
}

/// What the record knows of an entry of a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Known {
    /// Not downloaded.
    No,
    /// Downloaded, and still there.
    Here,
    /// Downloaded, and the catalog's entry is newer.
    Older,
}

impl Record {
    /// The newest book of entry `entry` from server `server` whose file is
    /// still in `folder`, with its file name.
    pub(crate) fn find(&self, folder: &Path, server: &str, entry: &str) -> Option<(&str, &Book)> {
        self.books
            .iter()
            .filter(|(name, b)| {
                b.server == server && b.entry == entry && folder.join(name).is_file()
            })
            .max_by_key(|(_, b)| {
                b.updated
                    .as_deref()
                    .and_then(date_seconds)
                    .unwrap_or(i64::MIN)
            })
            .map(|(name, b)| (name.as_str(), b))
    }

    /// What is known of entry `entry` updated at `updated`.
    pub(crate) fn known(
        &self,
        folder: &Path,
        server: &str,
        entry: &str,
        updated: Option<&str>,
    ) -> Known {
        let Some((_, book)) = self.find(folder, server, entry) else {
            return Known::No;
        };
        let then = book.updated.as_deref().and_then(date_seconds);
        let now = updated.and_then(date_seconds);
        match (then, now) {
            (Some(t), Some(n)) if n > t => Known::Older,
            _ => Known::Here,
        }
    }

    /// Takes server `id` out of every book's own sync choice. True when
    /// any book changed.
    pub(crate) fn forget_sync(&mut self, id: &str) -> bool {
        let mut changed = false;
        for b in self.books.values_mut() {
            if b.sync == id {
                b.sync.clear();
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(entry: &str, updated: &str) -> Book {
        Book {
            server: "lib".into(),
            server_name: "Example Library".into(),
            entry: entry.into(),
            link: "https://example.org/get/1.epub".into(),
            updated: Some(updated.into()),
            format: "application/epub+zip".into(),
            size: 10,
            title: "Moby-Dick".into(),
            sync: String::new(),
        }
    }

    #[test]
    fn a_record_round_trips_and_finds_the_newest_copy_still_there() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Record::default();
        r.books
            .insert("a.epub".into(), book("urn:1", "2026-01-01T00:00:00Z"));
        r.books
            .insert("a-2.epub".into(), book("urn:1", "2026-06-01T00:00:00Z"));
        save(dir.path(), &r).unwrap();
        std::fs::write(dir.path().join("a.epub"), b"x").unwrap();
        let back = load(dir.path());
        assert_eq!(back.books.len(), 2);
        // a-2.epub is newer but gone: a.epub is the copy found.
        assert_eq!(
            back.find(dir.path(), "lib", "urn:1").map(|(n, _)| n),
            Some("a.epub")
        );
        assert_eq!(
            back.known(dir.path(), "lib", "urn:1", Some("2026-12-01T00:00:00Z")),
            Known::Older
        );
        assert_eq!(
            back.known(dir.path(), "lib", "urn:1", Some("2025-12-01T00:00:00Z")),
            Known::Here
        );
        assert_eq!(back.known(dir.path(), "other", "urn:1", None), Known::No);
    }

    /// A record changed by hand or by another program is read as if it
    /// came from a server: an odd file name or a link with a user name in
    /// it is left out.
    #[test]
    fn a_hostile_record_is_not_trusted() {
        let dir = tempfile::tempdir().unwrap();
        let file = file_in(dir.path());
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = r#"{"version":1,"books":{
            "../../escape.epub":{"server":"lib","entry":"e","link":"https://example.org/x"},
            "ok.epub":{"server":"lib","entry":"e","link":"https://user:pw@example.org/x"},
            "fine.epub":{"server":"lib","entry":"e","link":"https://example.org/x","title":"A\u0007B"}
        }}"#;
        std::fs::write(&file, text).unwrap();
        let r = load(dir.path());
        assert_eq!(r.books.keys().collect::<Vec<_>>(), ["fine.epub"]);
        assert!(!r.books["fine.epub"].title.contains('\u{7}'));
    }

    #[test]
    fn forgetting_a_server_clears_each_books_choice_of_it() {
        let mut r = Record::default();
        let mut b = book("urn:1", "2026-01-01T00:00:00Z");
        b.sync = "other".into();
        r.books.insert("a.epub".into(), b);
        assert!(r.forget_sync("other"));
        assert!(r.books["a.epub"].sync.is_empty());
        assert!(!r.forget_sync("other"));
    }
}
