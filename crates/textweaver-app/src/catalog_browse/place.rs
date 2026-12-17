//! The place in each catalog, kept across runs (D10): per server, the
//! trail of levels by link in its stored form (a link under a secret
//! prefix keeps only the part after it, so no key is ever written), and
//! the user name it was browsed under. A changed user name drops it.
//!
//! One small file in the state folder, `catalog-places.json`, read and
//! written whole.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use textweaver_catalog::SecretLink;

/// The file's name in the state folder.
const FILE: &str = "catalog-places.json";

/// The most levels kept in one trail.
const MAX_TRAIL: usize = 64;

/// One server's saved place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Place {
    /// The user name the place was found under; empty for none.
    #[serde(default)]
    pub user: String,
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

/// Server `id`'s saved place, when it was saved under `user`.
pub(crate) fn load(state_dir: &Path, id: &str, user: &str) -> Option<Place> {
    read(state_dir)
        .servers
        .remove(id)
        .filter(|p| p.user == user && !p.trail.is_empty())
}

/// Saves server `id`'s place: `trail` under `user`. An empty trail drops
/// it. A failure to write is logged, never shown: the place is a comfort,
/// not the reader's data.
pub(crate) fn save(state_dir: &Path, id: &str, user: &str, trail: &[SecretLink]) {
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
                user: user.to_owned(),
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

/// Drops server `id`'s saved place (its user name changed).
pub(crate) fn forget(state_dir: &Path, id: &str) {
    save(state_dir, id, "", &[]);
}
