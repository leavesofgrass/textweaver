//! Server files (`.twcatalog`, beta 7, A4 with R3): one saved catalog
//! server, to move to another computer or give to someone, as an FTP
//! client exports a saved site.
//!
//! The file is TOML holding, at its top level, only the keys a server
//! file may carry ([`FILE_KEYS`]):
//!
//! ```toml
//! name = "Home shelf"
//! catalog = "https://books.example/opds"
//! username = "reader"
//! sync = "https://books.example/kosync"
//! search_all = true
//! gap_ms = 250
//! sync_match = "content"
//! ```
//!
//! Never in it: a password or a key, a secret address (a server whose
//! address holds a key is written without that address), a consent (the
//! quiet check, the plain HTTP and home network answers, sending the sync
//! password as Basic, the certificate file, sending titles), what was
//! learned about a server (Digest, where the key sits), or this
//! computer's device id.
//!
//! A file comes from someone else, so it is read as untrusted input
//! ([`read_catalog_server_file`]), as a live source file is: at most
//! [`CATALOG_SERVER_FILE_MAX`] bytes; every string cleaned of control,
//! escape and direction characters and cut to [`CATALOG_SERVER_TEXT_MAX`]
//! characters; a key that could hold a secret refused unread; any other
//! key outside [`FILE_KEYS`] named and left out; a value that does not fit
//! left out in words. What is read switches nothing on: every consent of
//! the server it gives is off.

use serde::{Deserialize, Serialize};

use super::{
    CATALOG_GAP_MS_DEFAULT, CATALOG_GAP_MS_MAX, CatalogServer, SyncMatch, could_hold_secret,
    lenient, shown_id,
};
use crate::live_source_file::clean_live_text;

/// What a server file holds: [`FILE_KEYS`] and nothing else. Its own
/// struct, so a field added to [`CatalogServer`] never travels by
/// accident.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct FileServer {
    name: String,
    catalog: String,
    username: String,
    sync: String,
    sync_username: String,
    search_all: bool,
    gap_ms: u32,
    sync_match: SyncMatch,
}

impl Default for FileServer {
    fn default() -> Self {
        Self {
            name: String::new(),
            catalog: String::new(),
            username: String::new(),
            sync: String::new(),
            sync_username: String::new(),
            search_all: true,
            gap_ms: CATALOG_GAP_MS_DEFAULT,
            sync_match: SyncMatch::Content,
        }
    }
}

/// The extension of a server file, without the dot.
pub const CATALOG_SERVER_FILE_EXTENSION: &str = "twcatalog";

/// The most bytes a server file may hold: 64 KiB.
pub const CATALOG_SERVER_FILE_MAX: usize = 64 * 1024;

/// The most characters any one string in a server file keeps.
pub const CATALOG_SERVER_TEXT_MAX: usize = 1024;

/// The keys a server file may hold (R3), in the order they are written.
pub const FILE_KEYS: &[&str] = &[
    "name",
    "catalog",
    "username",
    "sync",
    "sync_username",
    "search_all",
    "gap_ms",
    "sync_match",
];

/// Something about a server file the reader should hear: what was left
/// out, and why. None holds a value from the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogFileNote {
    /// A key that could hold a password, a key or a token: refused, never
    /// read or kept. Its name only, made safe to show.
    Secret(String),
    /// A key a server file may not carry, left out: a consent, or a key
    /// textweaver does not know. Its name only, made safe to show.
    LeftOut(String),
    /// A value that does not fit its key, left out, in words.
    BadValue(String),
}

/// Why a server file could not be read at all.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum CatalogFileError {
    /// Larger than [`CATALOG_SERVER_FILE_MAX`].
    #[error("the file is {len} bytes; a server file holds at most {max}")]
    TooLarge {
        /// Its size, in bytes.
        len: usize,
        /// The most allowed.
        max: usize,
    },
    /// Not UTF-8 text.
    #[error("the file is not text")]
    NotText,
    /// Not TOML.
    #[error("the file is not a TOML table")]
    NotToml,
    /// Neither a catalog address nor a sync address.
    #[error("the file names no catalog address and no sync address")]
    NoAddress,
}

/// Reads a server file's bytes: the server it gives, every consent off,
/// and what was left out. Never panics, whatever the bytes.
pub fn read_catalog_server_file(
    bytes: &[u8],
) -> Result<(CatalogServer, Vec<CatalogFileNote>), CatalogFileError> {
    if bytes.len() > CATALOG_SERVER_FILE_MAX {
        return Err(CatalogFileError::TooLarge {
            len: bytes.len(),
            max: CATALOG_SERVER_FILE_MAX,
        });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| CatalogFileError::NotText)?;
    let table: toml::Table = text.parse().map_err(|_| CatalogFileError::NotToml)?;
    let mut notes = Vec::new();
    let mut kept = toml::Table::new();
    for (key, value) in table {
        let shown = shown_id(&key).trim_matches('"').to_owned();
        if !FILE_KEYS.contains(&key.as_str()) {
            if could_hold_secret(&key) {
                notes.push(CatalogFileNote::Secret(shown));
            } else {
                notes.push(CatalogFileNote::LeftOut(shown));
            }
            continue;
        }
        let value = match value {
            toml::Value::String(s) => toml::Value::String(clean_text(&s)),
            other => other,
        };
        kept.insert(key, value);
    }
    let mut warnings = Vec::new();
    let file: FileServer = lenient("server", kept, &mut warnings);
    notes.extend(warnings.into_iter().map(|w| {
        CatalogFileNote::BadValue(w.strip_prefix("server.").map(str::to_owned).unwrap_or(w))
    }));
    if file.catalog.trim().is_empty() && file.sync.trim().is_empty() {
        return Err(CatalogFileError::NoAddress);
    }
    let mut server = CatalogServer {
        name: file.name,
        catalog: file.catalog,
        username: file.username,
        sync: file.sync,
        sync_username: file.sync_username,
        search_all: file.search_all,
        gap_ms: file.gap_ms.min(CATALOG_GAP_MS_MAX),
        sync_match: file.sync_match,
        ..CatalogServer::default()
    };
    server.clear_consents();
    // "Same sign-in" is a consent, so a file never switches it on: the
    // sync login starts as its own, under the catalog's user name when the
    // file names none. The reader may switch it on in the form, and a save
    // asks before the catalog password goes to another host.
    server.sync_same_login = false;
    if server.sync_username.trim().is_empty() && !server.sync.trim().is_empty() {
        server.sync_username = server.username.clone();
    }
    Ok((server, notes))
}

/// A string from a file, cleaned and cut ([`clean_live_text`] keeps
/// [`CATALOG_SERVER_TEXT_MAX`] characters).
fn clean_text(s: &str) -> String {
    clean_live_text(s)
        .chars()
        .take(CATALOG_SERVER_TEXT_MAX)
        .collect()
}

/// `server` as a server file: only [`FILE_KEYS`], in that order, with no
/// secret address (a server whose address holds a key is written without
/// it) and nothing else.
pub fn catalog_server_file_text(server: &CatalogServer) -> String {
    let file = FileServer {
        name: server.name.clone(),
        catalog: if server.address_is_secret {
            String::new()
        } else {
            server.catalog.clone()
        },
        username: server.username.clone(),
        sync: if server.sync_address_is_secret {
            String::new()
        } else {
            server.sync.clone()
        },
        sync_username: if server.sync_same_login {
            String::new()
        } else {
            server.sync_username.clone()
        },
        search_all: server.search_all,
        gap_ms: server.gap_ms,
        sync_match: server.sync_match,
    };
    let mut t = toml::Table::new();
    if let Ok(toml::Value::Table(all)) = toml::Value::try_from(&file) {
        // FILE_KEYS order, without empty strings.
        let mut all = all;
        for key in FILE_KEYS {
            match all.remove(*key) {
                Some(toml::Value::String(s)) if s.trim().is_empty() => {}
                Some(v) => {
                    t.insert((*key).to_owned(), v);
                }
                None => {}
            }
        }
    }
    let body = toml::to_string(&t).unwrap_or_default();
    format!("# A textweaver catalog server. It holds no password and no key.\n{body}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog_settings::SyncMatch;

    fn every_consent_on() -> CatalogServer {
        CatalogServer {
            name: "Home shelf".into(),
            catalog: "https://books.example/opds".into(),
            username: "reader".into(),
            sync: "https://books.example/kosync".into(),
            sync_username: "kobo".into(),
            sync_same_login: false,
            gap_ms: 900,
            search_all: false,
            sync_match: SyncMatch::FileName,
            check_new: true,
            plain_http_allowed: true,
            sync_plain_http_allowed: true,
            home: true,
            sync_home: true,
            sync_basic: true,
            ca_file: "D:/certs/home.pem".into(),
            sync_send_titles: true,
            digest_used: true,
            sync_digest_used: true,
            key_segment: 3,
            sync_key_segment: 2,
            prefer_json: true,
            folder: "D:/books".into(),
            ..CatalogServer::default()
        }
    }

    #[test]
    fn a_file_carries_only_the_allowed_keys() {
        let text = catalog_server_file_text(&every_consent_on());
        let table: toml::Table = text.parse().unwrap();
        let keys: Vec<&str> = table.keys().map(String::as_str).collect();
        for k in &keys {
            assert!(FILE_KEYS.contains(k), "{k} in {text}");
        }
        for word in [
            "home.pem",
            "D:/books",
            "check_new",
            "plain",
            "digest",
            "segment",
        ] {
            assert!(!text.contains(word), "{word} in {text}");
        }
        let (back, notes) = read_catalog_server_file(text.as_bytes()).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(back.name, "Home shelf");
        assert_eq!(back.catalog, "https://books.example/opds");
        assert_eq!(back.sync_username, "kobo");
        assert_eq!(back.gap_ms, 900);
        assert!(!back.search_all);
        assert_eq!(back.sync_match, SyncMatch::FileName);
    }

    #[test]
    fn a_secret_address_is_never_written() {
        let server = CatalogServer {
            name: "Kavita".into(),
            address_is_secret: true,
            sync: "https://books.example/kosync".into(),
            ..CatalogServer::default()
        };
        let text = catalog_server_file_text(&server);
        assert!(!text.contains("catalog ="), "{text}");
        let server = CatalogServer {
            name: "Both".into(),
            catalog: "https://books.example/api/opds/0123456789abcdef".into(),
            address_is_secret: true,
            sync_address_is_secret: true,
            ..CatalogServer::default()
        };
        let text = catalog_server_file_text(&server);
        assert!(!text.contains("0123456789abcdef"), "{text}");
    }

    #[test]
    fn a_file_switches_nothing_on_and_refuses_secrets_unread() {
        let text = r#"
name = "Home  shelf"
catalog = "https://books.example/opds"
password = "hunter2-value"
api_key = "abc-value"
check_new = true
plain_http_allowed = true
home = true
sync_basic = true
ca_file = "C:/evil.pem"
sync_send_titles = true
key_segment = 2
gap_ms = 999999
sync_match = "title"
"#;
        let (s, notes) = read_catalog_server_file(text.as_bytes()).unwrap();
        assert_eq!(s.name, "Home shelf");
        assert!(!s.check_new && !s.plain_http_allowed && !s.home && !s.sync_basic);
        assert!(s.ca_file.is_empty() && !s.sync_send_titles);
        assert_eq!(s.key_segment, 0);
        assert_eq!(s.gap_ms, crate::catalog_settings::CATALOG_GAP_MS_MAX);
        assert_eq!(s.sync_match, SyncMatch::Content);
        assert!(notes.contains(&CatalogFileNote::Secret("password".into())));
        assert!(notes.contains(&CatalogFileNote::Secret("api_key".into())));
        for k in ["check_new", "plain_http_allowed", "home", "ca_file"] {
            assert!(notes.contains(&CatalogFileNote::LeftOut(k.into())), "{k}");
        }
        assert!(
            notes
                .iter()
                .any(|n| matches!(n, CatalogFileNote::BadValue(w) if w.starts_with("sync_match"))),
            "{notes:?}"
        );
        let all = format!("{notes:?}");
        assert!(!all.contains("-value") && !all.contains("evil"), "{all}");
    }

    #[test]
    fn hostile_files_are_refused_or_cut() {
        let big = vec![b'a'; CATALOG_SERVER_FILE_MAX + 1];
        assert!(matches!(
            read_catalog_server_file(&big),
            Err(CatalogFileError::TooLarge { .. })
        ));
        assert_eq!(
            read_catalog_server_file(&[0xff, 0xfe]),
            Err(CatalogFileError::NotText)
        );
        assert_eq!(
            read_catalog_server_file(b"[[[ not toml"),
            Err(CatalogFileError::NotToml)
        );
        assert_eq!(
            read_catalog_server_file(b"name = \"No address\""),
            Err(CatalogFileError::NoAddress)
        );
        let long = format!(
            "name = \"{}\"\ncatalog = \"https://books.example/\u{202e}opds\"\n",
            "n".repeat(5000)
        );
        let (s, _) = read_catalog_server_file(long.as_bytes()).unwrap();
        assert_eq!(s.name.chars().count(), CATALOG_SERVER_TEXT_MAX);
        assert!(!s.catalog.contains('\u{202e}'), "{}", s.catalog);
        let escape = "name = \"a\\u001b[2Jb\"\nsync = \"https://books.example/s\"\n";
        let (s, _) = read_catalog_server_file(escape.as_bytes()).unwrap();
        assert!(!s.name.contains('\u{1b}'), "{:?}", s.name);
    }
}
