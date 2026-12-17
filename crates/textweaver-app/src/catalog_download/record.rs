//! The download record beside the books (E5, R10): one small file in each
//! server's folder, `.textweaver/catalog-record.json`, keyed by the book's
//! file name. It says where each book came from and holds the book's own
//! position sync choice, so both outlive the bookshelf's limit of 500
//! entries. It has a name of its own and shares no file of the library.
//!
//! It holds no address with a secret part: a book's link is kept in its
//! stored form ([`textweaver_catalog::SecretLink::stored`]), which never
//! holds a key, and without its query or fragment ([`bare`]), which may
//! hold a signature or a token. The record never fetches its link again.
//! A record read back is checked as if it came from a server: a key that
//! is not a plain file name, or a link that does not pass, is left out,
//! never trusted.
//!
//! A record that cannot be read (it does not parse, it is over
//! [`MAX_BYTES`], or a later textweaver wrote a newer version) is never
//! written over: before the next write it is moved aside, whole, under a
//! plain dated name in the same folder, and a new one is started
//! ([`update`]). Fields this version does not know are kept.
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
//!       "sample": false,
//!       "sync": ""
//!     }
//!   }
//! }
//! ```
//!
//! `sample` is true for a book's sample, which never stands for the book
//! itself: [`Record::find`] and [`Record::known`] pass it over, and
//! position sync leaves it alone. `sync` is the book's own position sync
//! choice: empty for none (the server it came from, as position sync
//! decides), `off`, or another saved server's id. Forgetting a server
//! removes its id from every book's choice; the books and the record
//! stay, and the record keeps the server's name ("From Home shelf").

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

/// The start of an unreadable record's name when it is moved aside.
const SET_ASIDE: &str = "catalog-record-unreadable-";

/// The largest record read.
pub(crate) const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The record's version.
const VERSION: u32 = 1;

/// The longest text kept in one of its fields.
const FIELD_MAX: usize = 1024;

/// One downloaded book: where it came from, and its own sync choice.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Book {
    /// The saved server's id.
    pub(crate) server: String,
    /// The server's name when the book came, kept after it is forgotten.
    pub(crate) server_name: String,
    /// The catalog entry's id.
    pub(crate) entry: String,
    /// The book's link in its stored form, never with a key, a query or a
    /// fragment.
    pub(crate) link: String,
    /// The entry's updated date, as the catalog gave it.
    pub(crate) updated: Option<String>,
    /// The media type offered.
    pub(crate) format: String,
    /// The file's size in bytes.
    pub(crate) size: u64,
    /// The book's title.
    pub(crate) title: String,
    /// A sample of the book, not the book.
    pub(crate) sample: bool,
    /// The book's own position sync choice: empty, `off`, or a server id.
    pub(crate) sync: String,
    /// Fields a later version wrote, kept as they are.
    #[serde(flatten)]
    pub(crate) other: BTreeMap<String, serde_json::Value>,
}

/// A server folder's record.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Record {
    version: u32,
    /// The books, by file name.
    pub(crate) books: BTreeMap<String, Book>,
    /// Fields a later version wrote, kept as they are.
    #[serde(flatten)]
    other: BTreeMap<String, serde_json::Value>,
}

/// What reading a record found.
pub(crate) enum Loaded {
    /// No record yet.
    None,
    /// The record; `clean` false when a link held more than is kept now
    /// (a query or a fragment from an earlier version), so it is to be
    /// written again.
    Read { record: Record, clean: bool },
    /// A record that cannot be read: never written over.
    Unreadable,
}

/// What [`update`] did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Updated {
    Saved,
    /// Saved, after an unreadable record was moved aside under this name.
    SetAside(String),
}

/// The record file of a server's folder.
pub(crate) fn file_in(folder: &Path) -> PathBuf {
    folder.join(OWN_DIR).join(RECORD_FILE)
}

/// Text from the record cleaned as text from a server is.
fn clean(text: &str) -> String {
    clean_text(text, FIELD_MAX)
}

/// A stored link without its query and fragment, and whether anything
/// was cut. A query may hold a signature or a token; a fragment is never
/// sent.
pub(crate) fn bare(stored: &str) -> (String, bool) {
    match stored.find(['?', '#']) {
        Some(i) => (stored[..i].to_owned(), true),
        None => (stored.to_owned(), false),
    }
}

impl Book {
    /// The book with every field checked, its link cut to what is kept
    /// ([`bare`]); `None` when its link does not pass as a stored link.
    /// The flag says whether the link was cut.
    fn checked(mut self) -> Option<(Book, bool)> {
        let (link, cut) = bare(&self.link);
        SecretLink::from_stored(&link)?;
        self.link = link;
        self.server = clean(&self.server);
        self.server_name = clean(&self.server_name);
        self.entry = clean(&self.entry);
        self.updated = self.updated.map(|u| clean(&u));
        self.format = clean(&self.format);
        self.title = clean(&self.title);
        self.sync = clean(&self.sync);
        Some((self, cut))
    }
}

/// Reads the record of `folder`, telling no record from one that cannot
/// be read. Entries that do not pass are left out.
pub(crate) fn read(folder: &Path) -> Loaded {
    let file = file_in(folder);
    let Ok(meta) = std::fs::symlink_metadata(&file) else {
        return Loaded::None;
    };
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Loaded::Unreadable;
    }
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Loaded::Unreadable;
    };
    let Ok(read) = serde_json::from_str::<Record>(&text) else {
        return Loaded::Unreadable;
    };
    if read.version > VERSION {
        return Loaded::Unreadable;
    }
    let mut clean = true;
    let mut books = BTreeMap::new();
    for (name, b) in read.books {
        if !is_plain(&name) {
            continue;
        }
        if let Some((b, cut)) = b.checked() {
            clean &= !cut;
            books.insert(name, b);
        }
    }
    Loaded::Read {
        record: Record {
            version: VERSION,
            books,
            other: read.other,
        },
        clean,
    }
}

/// Reads the record of `folder` for reading only: an empty one when there
/// is none or it cannot be read.
pub(crate) fn load(folder: &Path) -> Record {
    match read(folder) {
        Loaded::Read { record, .. } => record,
        Loaded::None | Loaded::Unreadable => Record::default(),
    }
}

/// Writes the record of `folder`, whole, through a temporary file.
fn save(folder: &Path, record: &Record) -> std::io::Result<()> {
    let file = file_in(folder);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut out = record.clone();
    out.version = VERSION;
    let text = serde_json::to_string_pretty(&out).map_err(std::io::Error::other)?;
    textweaver_store::atomic_write(&file, text.as_bytes()).map_err(std::io::Error::other)
}

/// Moves an unreadable record aside under a plain dated name in the same
/// folder, never over another file. The new name.
fn set_aside(folder: &Path) -> std::io::Result<String> {
    let file = file_in(folder);
    let meta = std::fs::symlink_metadata(&file)?;
    if !meta.is_file() {
        // A folder or a link where the record goes: left as it is, and
        // nothing is written.
        return Err(std::io::Error::other("not a file"));
    }
    let stamp = textweaver_store::time::file_stamp(textweaver_store::now_ts());
    let dir = folder.join(OWN_DIR);
    for n in 1..=99u32 {
        let name = if n == 1 {
            format!("{SET_ASIDE}{stamp}.json")
        } else {
            format!("{SET_ASIDE}{stamp}-{n}.json")
        };
        let target = dir.join(&name);
        if std::fs::symlink_metadata(&target).is_ok() {
            continue;
        }
        std::fs::rename(&file, &target)?;
        return Ok(name);
    }
    Err(std::io::Error::other("no free name"))
}

/// Changes the record of `folder` with `change` and writes it. An
/// unreadable record is moved aside first and a new one started; one
/// that cannot be moved is left as it is, and nothing is written.
pub(crate) fn update(folder: &Path, change: impl FnOnce(&mut Record)) -> std::io::Result<Updated> {
    let (mut record, outcome) = match read(folder) {
        Loaded::None => (Record::default(), Updated::Saved),
        Loaded::Read { record, .. } => (record, Updated::Saved),
        Loaded::Unreadable => (Record::default(), Updated::SetAside(set_aside(folder)?)),
    };
    change(&mut record);
    save(folder, &record)?;
    Ok(outcome)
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
    /// The newest book (never a sample) of entry `entry` from server
    /// `server` whose file is still in `folder`, with its file name.
    pub(crate) fn find(&self, folder: &Path, server: &str, entry: &str) -> Option<(&str, &Book)> {
        self.books
            .iter()
            .filter(|(name, b)| {
                !b.sample
                    && b.server == server
                    && b.entry == entry
                    && is_plain(name)
                    && folder.join(name).is_file()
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
        // A date more than a day ahead of this computer's clock is not
        // believed: it never marks a newer copy.
        let limit = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|d| i64::try_from(d.as_secs()).ok())
            .map_or(i64::MAX, |s| s.saturating_add(86_400));
        match (then, now) {
            (Some(t), Some(n)) if n > t && n <= limit => Known::Older,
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
            ..Book::default()
        }
    }

    fn put(folder: &Path, name: &str, b: Book) {
        update(folder, |r| {
            r.books.insert(name.into(), b);
        })
        .unwrap();
    }

    #[test]
    fn a_record_round_trips_and_finds_the_newest_copy_still_there() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "a.epub", book("urn:1", "2026-01-01T00:00:00Z"));
        put(
            dir.path(),
            "a-2.epub",
            book("urn:1", "2026-06-01T00:00:00Z"),
        );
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
        // A date far ahead of the clock is not believed.
        assert_eq!(
            back.known(dir.path(), "lib", "urn:1", Some("2999-01-01T00:00:00Z")),
            Known::Here
        );
        assert_eq!(back.known(dir.path(), "other", "urn:1", None), Known::No);
    }

    /// A sample never stands for the book.
    #[test]
    fn a_sample_is_not_the_book() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = book("urn:1", "2026-01-01T00:00:00Z");
        s.sample = true;
        put(dir.path(), "sample-a.epub", s);
        std::fs::write(dir.path().join("sample-a.epub"), b"x").unwrap();
        let r = load(dir.path());
        assert!(r.books["sample-a.epub"].sample);
        assert_eq!(r.known(dir.path(), "lib", "urn:1", None), Known::No);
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
            "aux.epub":{"server":"lib","entry":"e","link":"https://example.org/x"},
            "ok.epub":{"server":"lib","entry":"e","link":"https://user:pw@example.org/x"},
            "fine.epub":{"server":"lib","entry":"e","link":"https://example.org/x","title":"A\u0007B"}
        }}"#;
        std::fs::write(&file, text).unwrap();
        let r = load(dir.path());
        assert_eq!(r.books.keys().collect::<Vec<_>>(), ["fine.epub"]);
        assert!(!r.books["fine.epub"].title.contains('\u{7}'));
    }

    /// A link's query and fragment are never kept: an old record that has
    /// them is read without them and written again clean; fields a later
    /// version added are kept.
    #[test]
    fn a_query_is_never_kept_and_unknown_fields_are() {
        let dir = tempfile::tempdir().unwrap();
        let file = file_in(dir.path());
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = r#"{"version":1,"shelf":"kept","books":{
            "a.epub":{"server":"lib","entry":"e","link":"https://example.org/x.epub?token=SECRET-1#p","color":"blue"}
        }}"#;
        std::fs::write(&file, text).unwrap();
        let Loaded::Read { record, clean } = read(dir.path()) else {
            panic!("read");
        };
        assert!(!clean);
        assert_eq!(record.books["a.epub"].link, "https://example.org/x.epub");
        update(dir.path(), |_| {}).unwrap();
        let now = std::fs::read_to_string(&file).unwrap();
        assert!(!now.contains("SECRET-1"), "{now}");
        assert!(!now.contains('?') && !now.contains('#'), "{now}");
        assert!(
            now.contains("\"shelf\"") && now.contains("\"color\""),
            "{now}"
        );
        assert!(matches!(read(dir.path()), Loaded::Read { clean: true, .. }));
    }

    /// A record that cannot be read, or that a later version wrote, is
    /// never written over: it is moved aside whole, under a plain dated
    /// name, and a new one is started.
    #[test]
    fn an_unreadable_or_newer_record_is_moved_aside_never_lost() {
        for text in [
            "{\"version\":1,\"books\":{},}",
            "{\"version\":2,\"books\":{\"a.epub\":{\"server\":\"lib\"}}}",
        ] {
            let dir = tempfile::tempdir().unwrap();
            let file = file_in(dir.path());
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text).unwrap();
            assert!(matches!(read(dir.path()), Loaded::Unreadable));
            let done = update(dir.path(), |r| {
                r.books
                    .insert("b.epub".into(), book("urn:2", "2026-01-01T00:00:00Z"));
            })
            .unwrap();
            let Updated::SetAside(name) = done else {
                panic!("not set aside");
            };
            assert!(name.starts_with(SET_ASIDE) && is_plain(&name), "{name}");
            let kept = std::fs::read_to_string(dir.path().join(OWN_DIR).join(&name)).unwrap();
            assert_eq!(kept, text, "moved whole");
            assert_eq!(
                load(dir.path()).books.keys().collect::<Vec<_>>(),
                ["b.epub"]
            );
        }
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
