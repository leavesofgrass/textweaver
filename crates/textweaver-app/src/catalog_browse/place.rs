//! The place in each catalog, kept across runs (D10): per server, the
//! trail of levels by link in its stored form (a link under a secret
//! prefix keeps only the part after it, so no key is ever written), and
//! a mark of where and as whom it was browsed: a hash of the catalog's
//! address (of its origin only, for a secret address) and the user name.
//! A place whose mark differs (the address edited, the id reused for
//! another server, another user name) is never used, so nothing is ever
//! fetched from a host the reader removed.
//!
//! One small file in the state folder, `catalog-places.json`, read and
//! written whole. It holds no address, no user name and no key.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use textweaver_catalog::SecretLink;

/// The file's name in the state folder.
const FILE: &str = "catalog-places.json";

/// The most levels kept in one trail.
const MAX_TRAIL: usize = 64;

/// One server's saved place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Place {
    /// The mark of the address and user name it was found under
    /// ([`mark`]); a place without one is never used.
    #[serde(default)]
    pub mark: String,
    /// The levels below the catalog's first page, outermost first, each a
    /// link's stored form.
    #[serde(default)]
    pub trail: Vec<String>,
}

impl Place {
    /// The trail's links, each checked again as if it came from a server;
    /// the trail stops at the first that does not pass.
    pub fn links(&self) -> Vec<SecretLink> {
        self.trail
            .iter()
            .map_while(|s| SecretLink::from_stored(s))
            .collect()
    }
}

/// The mark of a place: a hash of `where_` (the catalog's address, or
/// only its origin for a secret address) and `user`, so neither is ever
/// written.
pub(crate) fn mark(where_: &str, user: &str) -> String {
    let mut h = Sha1::new();
    h.update(where_.as_bytes());
    h.update([0u8]);
    h.update(user.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Every server's place.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Places {
    #[serde(default)]
    servers: BTreeMap<String, Place>,
}

fn path(state_dir: &Path) -> PathBuf {
    state_dir.join(FILE)
}

fn read(state_dir: &Path) -> Places {
    std::fs::read(path(state_dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Server `id`'s saved place, when it was saved under `mark`.
pub(crate) fn load(state_dir: &Path, id: &str, mark: &str) -> Option<Place> {
    read(state_dir)
        .servers
        .remove(id)
        .filter(|p| !p.mark.is_empty() && p.mark == mark && !p.trail.is_empty())
}

/// Saves server `id`'s place: `trail` under `mark`. An empty trail drops
/// it. A failure to write is logged, never shown: the place is a comfort,
/// not the reader's data.
pub(crate) fn save(state_dir: &Path, id: &str, mark: &str, trail: &[SecretLink]) {
    let mut all = read(state_dir);
    if trail.is_empty() {
        if all.servers.remove(id).is_none() {
            return;
        }
    } else {
        let start = trail.len().saturating_sub(MAX_TRAIL);
        all.servers.insert(
            id.to_owned(),
            Place {
                mark: mark.to_owned(),
                trail: trail[start..].iter().map(SecretLink::stored).collect(),
            },
        );
    }
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(state_dir)?;
        let text = serde_json::to_vec_pretty(&all).map_err(std::io::Error::other)?;
        let tmp = state_dir.join(format!("{FILE}.tmp"));
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path(state_dir))
    };
    if let Err(e) = write() {
        log::warn!("catalog place not saved: {}", e.kind());
    }
}

/// Drops server `id`'s saved place (the server was forgotten, R9).
pub(crate) fn forget(state_dir: &Path, id: &str) {
    save(state_dir, id, "", &[]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_hides_the_address_and_user_and_tells_them_apart() {
        let a = mark("https://old.example/opds", "reader");
        assert_eq!(a.len(), 40);
        assert!(!a.contains("example") && !a.contains("reader"));
        assert_ne!(a, mark("https://new.example/opds", "reader"));
        assert_ne!(a, mark("https://old.example/opds", "other"));
        assert_eq!(a, mark("https://old.example/opds", "reader"));
    }
}
