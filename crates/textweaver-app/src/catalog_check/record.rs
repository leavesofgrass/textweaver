//! What the quiet check saw of one server, kept across runs in the state
//! folder: one small file per server, `catalog-new-<id>.json`, named from
//! the server's id (plain by the settings' own rule). It holds hashes of
//! entry ids, shelf dates and the link last read; the "newest" level's
//! link in its stored form only (R2: never a key), which the next check
//! asks for; times; and a mark of the address and user name it was taken
//! under, hashed. No user name, no title, and no address but that link.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use textweaver_store::catalog_settings::catalog_server_id_ok;

/// The most entry hashes kept for one server.
const MAX_KEPT: usize = textweaver_catalog::MAX_ROWS;

/// One server's record.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Record {
    /// The mark of the address and user name it was taken under
    /// ([`mark`]); a record under another mark starts over.
    pub mark: String,
    /// When a check last read the server, in seconds since 1970; 0 for
    /// never.
    pub checked: u64,
    /// A hash of the link read last: the catalog's first page or its
    /// "newest" level. The entries below were read there.
    pub link: String,
    /// The "newest" level the first page named, in its stored form; empty
    /// for none. The next check reads it in place of the first page.
    pub newest: String,
    /// Hashes of the entry ids read last ([`key`]).
    pub entries: BTreeSet<String>,
    /// For a first page of shelves: each shelf's id hash, with a hash of
    /// its own date.
    pub shelves: BTreeMap<String, String>,
    /// New books not yet looked at: shown on the servers list until the
    /// reader opens the server.
    pub unseen: u32,
    /// A refused password stopped the checks until the reader signs in by
    /// hand (R11).
    pub stopped: bool,
    /// When "cannot be reached" was last said, in seconds since 1970.
    pub unreachable_said: u64,
}

impl Record {
    /// Keeps what was read at `link`: the entries' and shelves' hashes.
    pub fn take(
        &mut self,
        link: String,
        entries: BTreeSet<String>,
        shelves: BTreeMap<String, String>,
    ) {
        self.link = link;
        self.entries = entries.into_iter().take(MAX_KEPT).collect();
        self.shelves = shelves.into_iter().take(MAX_KEPT).collect();
    }
}

/// A hash, in hex, of `parts` joined by a zero byte: what is kept in place
/// of an entry id, a date, an address or a user name.
pub(crate) fn hash(parts: &[&str]) -> String {
    let mut h = Sha1::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            h.update([0u8]);
        }
        h.update(p.as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The hash kept for an entry: of its id, which the catalog crate fills
/// from the entry's first link when the catalog gives none.
pub(crate) fn key(entry: &textweaver_catalog::Entry) -> String {
    hash(&["entry", &entry.id])
}

/// The mark of a record: a hash of `where_` (the catalog's address, or
/// only its origin for a secret address) and `user`.
pub(crate) fn mark(where_: &str, user: &str) -> String {
    hash(&["mark", where_, user])
}

/// The record's file, or `None` for an id that is not plain.
fn path(state_dir: &Path, id: &str) -> Option<PathBuf> {
    catalog_server_id_ok(id).then(|| state_dir.join(format!("catalog-new-{id}.json")))
}

/// Server `id`'s record; an empty one when there is none or it cannot be
/// read.
pub(crate) fn load(state_dir: &Path, id: &str) -> Record {
    path(state_dir, id)
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Writes server `id`'s record, whole. A failure is logged by its kind,
/// never shown: the next check then starts over, which only records.
pub(crate) fn save(state_dir: &Path, id: &str, record: &Record) {
    let Some(file) = path(state_dir, id) else {
        return;
    };
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(state_dir)?;
        let text = serde_json::to_vec_pretty(record).map_err(std::io::Error::other)?;
        let tmp = state_dir.join(format!("catalog-new-{id}.json.tmp"));
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &file)
    };
    if let Err(e) = write() {
        log::warn!("quiet check record not saved: {}", e.kind());
    }
}

/// Removes server `id`'s record (the server was forgotten, R9).
pub(crate) fn forget(state_dir: &Path, id: &str) {
    let Some(file) = path(state_dir, id) else {
        return;
    };
    match std::fs::remove_file(&file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("quiet check record not removed: {}", e.kind()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_holds_no_address_user_or_id_and_its_name_is_plain() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Record {
            mark: mark("https://books.example.org/opds", "ada"),
            checked: 5,
            ..Record::default()
        };
        r.entries.insert(hash(&["entry", "urn:book:1"]));
        save(dir.path(), "home-shelf", &r);
        let text = std::fs::read_to_string(dir.path().join("catalog-new-home-shelf.json")).unwrap();
        assert!(!text.contains("example") && !text.contains("ada") && !text.contains("urn:"));
        assert_eq!(load(dir.path(), "home-shelf"), r);
        // An id that is not plain names no file.
        save(dir.path(), "../x", &r);
        assert_eq!(load(dir.path(), "../x"), Record::default());
        forget(dir.path(), "home-shelf");
        assert_eq!(load(dir.path(), "home-shelf"), Record::default());
        // Forgetting what is not there is quiet.
        forget(dir.path(), "home-shelf");
    }

    #[test]
    fn marks_tell_addresses_and_users_apart() {
        let a = mark("https://old.example.org/opds", "ada");
        assert_ne!(a, mark("https://new.example.org/opds", "ada"));
        assert_ne!(a, mark("https://old.example.org/opds", "grace"));
        assert_eq!(a, mark("https://old.example.org/opds", "ada"));
    }
}
