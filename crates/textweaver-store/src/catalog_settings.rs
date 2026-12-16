//! `[catalogs]` and `[catalogs.servers.<id>]`: book catalogs (OPDS) and
//! reading position sync (KOSync), beta 7.
//!
//! A saved server is a book catalog, a position sync server, or both, on
//! one machine ("Home shelf"). It is browsed and synced by the app; this
//! module only keeps what is saved.
//!
//! ```toml
//! [catalogs]
//! formats = ["epub", "pdf"]
//!
//! [catalogs.servers.home-shelf]
//! name = "Home shelf"
//! catalog = "https://books.example/opds"
//! username = "reader"
//! sync = "https://books.example/kosync"
//! ```
//!
//! Never here: a password, a key, or an address marked secret. They are
//! kept in the system credential store, in the service "textweaver", under
//! the accounts `catalog:<id>`, `catalog-address:<id>`, `catalog-sync:<id>`
//! and `catalog-sync-address:<id>` ([`credential_accounts`]). Host names
//! and user names belong to this computer and never sync
//! (`crate::sync_scope`); a server moves to another computer as a file.
//!
//! Values that do not fit their type are dropped at load, one by one, with
//! a warning in words, as the saved live sources' are; values out of range
//! are clamped by `Settings::validate`, which says so.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::Paths;

/// The folder catalog downloads go to by default, in textweaver's data
/// folder; each server has a subfolder named by its id.
pub const CATALOG_BOOKS_DIR: &str = "catalog-books";

/// The formats textweaver reads that a catalog may offer, in the default
/// order "Download and read" prefers them: EPUB, DAISY, PDF, HTML, plain
/// text, then the others.
pub const CATALOG_FORMATS: &[&str] = &[
    "epub", "daisy", "pdf", "html", "text", "docx", "odt", "rtf", "markdown",
];

/// The largest download, in megabytes: 1 to 8192, 1024 (1 GiB) by
/// default, since the EPUB reader refuses more than 1 GiB unpacked.
pub const CATALOG_LARGEST_DOWNLOAD_MB: (u32, u32) = (1, 8192);

/// The largest download by default, in megabytes.
pub const CATALOG_LARGEST_DOWNLOAD_DEFAULT_MB: u32 = 1024;

/// Hours between quiet checks for new books: 1 to 168 (a week).
pub const CATALOG_CHECK_HOURS: (u32, u32) = (1, 168);

/// Minutes between position sends while reading: 1 to 60.
pub const CATALOG_SYNC_MINUTES: (u32, u32) = (1, 60);

/// The longest device name position sync sends, in characters.
pub const CATALOG_DEVICE_NAME_MAX: usize = 40;

/// The device name position sync sends unless the reader sets one: never
/// the computer's or the account's name.
pub const CATALOG_DEFAULT_DEVICE_NAME: &str = "textweaver";

/// Hex digits in the device id position sync sends.
pub const CATALOG_DEVICE_ID_DIGITS: usize = 32;

/// The least wait between two requests to one server by default, in
/// milliseconds.
pub const CATALOG_GAP_MS_DEFAULT: u32 = 250;

/// The longest wait between two requests to one server, in milliseconds.
pub const CATALOG_GAP_MS_MAX: u32 = 60_000;

/// `[catalogs]`: book catalogs and position sync.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CatalogsSettings {
    /// Where downloaded books go, a subfolder per server. Empty: the
    /// `catalog-books` folder in textweaver's data folder; a relative
    /// folder is inside the data folder ([`CatalogsSettings::folder_in`]).
    pub folder: String,
    /// The formats to download, in order: "Download and read" takes the
    /// first one a book offers ([`CATALOG_FORMATS`] names them).
    pub formats: Vec<String>,
    /// The largest book to download, in megabytes (1024 by default).
    pub largest_download: u32,
    /// The fewest hours between two quiet checks of one server for new
    /// books (24 by default).
    pub check_hours: u32,
    /// The name position sync gives this device ("textweaver" by
    /// default), at most 40 characters.
    pub device_name: String,
    /// This computer's id for position sync: 32 random hex digits, made
    /// once ([`CatalogsSettings::ensure_device_id`]). Kept by textweaver;
    /// never copied by sync or a profile.
    pub device_id: String,
    /// The server books from elsewhere (not downloaded from a catalog)
    /// sync their place with, by id. Empty: none.
    pub sync_other_books: String,
    /// The fewest minutes between two position sends while reading (5 by
    /// default).
    pub sync_minutes: u32,
    /// What happens when another device's place is newer and further on.
    pub sync_ahead: SyncAhead,
    /// What happens when another device's place is newer and behind.
    pub sync_behind: SyncBehind,
    /// The saved servers, by id (`[catalogs.servers.<id>]`). The id is
    /// plain: letters, digits, `-` and `_` ([`catalog_server_id_ok`]).
    pub servers: BTreeMap<String, CatalogServer>,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for CatalogsSettings {
    fn default() -> Self {
        CatalogsSettings {
            folder: String::new(),
            formats: CATALOG_FORMATS.iter().map(|f| (*f).to_owned()).collect(),
            largest_download: CATALOG_LARGEST_DOWNLOAD_DEFAULT_MB,
            check_hours: 24,
            device_name: CATALOG_DEFAULT_DEVICE_NAME.to_owned(),
            device_id: String::new(),
            sync_other_books: String::new(),
            sync_minutes: 5,
            sync_ahead: SyncAhead::default(),
            sync_behind: SyncBehind::default(),
            servers: BTreeMap::new(),
            extra: toml::Table::new(),
        }
    }
}

/// When another device's place is newer and further on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncAhead {
    /// Ask, with the chapter first, at a pause in reading aloud.
    #[default]
    Ask,
    /// Go there, and say so.
    Always,
    /// Stay, and say nothing.
    Never,
}

impl SyncAhead {
    /// Its value in `settings.toml`.
    pub fn as_str(self) -> &'static str {
        match self {
            SyncAhead::Ask => "ask",
            SyncAhead::Always => "always",
            SyncAhead::Never => "never",
        }
    }
}

/// When another device's place is newer and behind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncBehind {
    /// Stay, and say nothing.
    #[default]
    Ignore,
    /// Ask, as for a place further on.
    Ask,
}

impl SyncBehind {
    /// Its value in `settings.toml`.
    pub fn as_str(self) -> &'static str {
        match self {
            SyncBehind::Ignore => "ignore",
            SyncBehind::Ask => "ask",
        }
    }
}

/// How a book is named to a position sync server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncMatch {
    /// KOReader's partial fingerprint of the file's content.
    #[default]
    Content,
    /// The MD5 of the file's name with its extension.
    FileName,
}

impl SyncMatch {
    /// Its value in `settings.toml`.
    pub fn as_str(self) -> &'static str {
        match self {
            SyncMatch::Content => "content",
            SyncMatch::FileName => "file_name",
        }
    }
}

/// Which way places travel between textweaver and a sync server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncDirection {
    /// Send this device's place and take the others'.
    #[default]
    Both,
    /// Take the others' places; send nothing.
    ReceiveOnly,
    /// Send this device's place; take nothing.
    SendOnly,
}

impl SyncDirection {
    /// Its value in `settings.toml`.
    pub fn as_str(self) -> &'static str {
        match self {
            SyncDirection::Both => "both",
            SyncDirection::ReceiveOnly => "receive_only",
            SyncDirection::SendOnly => "send_only",
        }
    }

    /// True when places are sent.
    pub fn sends(self) -> bool {
        self != SyncDirection::ReceiveOnly
    }

    /// True when places are taken.
    pub fn receives(self) -> bool {
        self != SyncDirection::SendOnly
    }
}

/// `[catalogs.servers.<id>]`: one saved server, a catalog, a position
/// sync, or both. Its passwords, keys and secret addresses are in the
/// system credential store, never here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CatalogServer {
    /// What the reader calls it, said first in every message about it.
    /// Empty: the id.
    pub name: String,
    /// The catalog's address. Empty when the server is used for position
    /// sync only, or when the address is secret (it is then in the
    /// credential store, `catalog-address:<id>`).
    pub catalog: String,
    /// The catalog sign-in name. Empty: none.
    pub username: String,
    /// On, the password is kept in the system credential store; off, it is
    /// asked at each connection and held until textweaver closes. On by
    /// default; with no credential store it cannot be on, and says why.
    pub remember_password: bool,
    /// The catalog address holds a key (Kavita's form): the address is in
    /// the credential store, shown as its host name only.
    pub address_is_secret: bool,
    /// The reader said yes to signing in to the catalog over plain HTTP.
    /// Set only by that question; changing the address clears it.
    pub plain_http_allowed: bool,
    /// A certificate authority file for a home server with its own
    /// certificate. Empty: the bundled root certificates.
    pub ca_file: String,
    /// This server's downloads folder. Empty: its subfolder of the
    /// catalogs folder, named by its id.
    pub folder: String,
    /// The least time between two requests to this server, in
    /// milliseconds (250 by default, at most 60000).
    pub gap_ms: u32,
    /// Ask the catalog for its JSON kind (OPDS 2) first. Off by default.
    pub prefer_json: bool,
    /// Check this catalog quietly for new books, at most once in
    /// `[catalogs] check_hours`. Off by default; turned on only after a
    /// question.
    pub check_new: bool,
    /// "Search all catalogs" asks this server too. On by default.
    pub search_all: bool,
    /// The position sync address. Empty: none, or secret (then in the
    /// credential store, `catalog-sync-address:<id>`).
    pub sync: String,
    /// The sync address holds a key (Kavita's form): the address is in the
    /// credential store, shown as its host name only.
    pub sync_address_is_secret: bool,
    /// The reader said yes to signing in to position sync over plain
    /// HTTP, asked apart from the catalog's answer.
    pub sync_plain_http_allowed: bool,
    /// Position sync uses the catalog's user name and password. On by
    /// default; the server form sets it from whether both addresses are on
    /// one host.
    pub sync_same_login: bool,
    /// The sync sign-in name, when it differs from the catalog's.
    pub sync_username: String,
    /// How a book is named to the sync server: `content` or `file_name`.
    pub sync_match: SyncMatch,
    /// Which way places travel: `both`, `receive_only` or `send_only`.
    pub sync_direction: SyncDirection,
    /// Send the book's file name, title and author with its place. Off by
    /// default.
    pub sync_send_titles: bool,
    /// Also send the sync password as an HTTP Basic sign-in, which one
    /// server family needs. Off by default; never sent unless on.
    pub sync_basic: bool,
    /// Unknown keys, preserved.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Default for CatalogServer {
    fn default() -> Self {
        CatalogServer {
            name: String::new(),
            catalog: String::new(),
            username: String::new(),
            remember_password: true,
            address_is_secret: false,
            plain_http_allowed: false,
            ca_file: String::new(),
            folder: String::new(),
            gap_ms: CATALOG_GAP_MS_DEFAULT,
            prefer_json: false,
            check_new: false,
            search_all: true,
            sync: String::new(),
            sync_address_is_secret: false,
            sync_plain_http_allowed: false,
            sync_same_login: true,
            sync_username: String::new(),
            sync_match: SyncMatch::default(),
            sync_direction: SyncDirection::default(),
            sync_send_titles: false,
            sync_basic: false,
            extra: toml::Table::new(),
        }
    }
}

impl CatalogServer {
    /// The name shown and said: `name`, or `id` when it is empty.
    pub fn display_name<'a>(&'a self, id: &'a str) -> &'a str {
        let name = self.name.trim();
        if name.is_empty() { id } else { name }
    }

    /// True when the server has a catalog: an address here, or a secret
    /// one in the credential store.
    pub fn has_catalog(&self) -> bool {
        self.address_is_secret || !self.catalog.trim().is_empty()
    }

    /// True when the server has position sync: an address here, or a
    /// secret one in the credential store.
    pub fn has_sync(&self) -> bool {
        self.sync_address_is_secret || !self.sync.trim().is_empty()
    }

    /// Why the server `id` cannot be used, each reason a sentence in
    /// words; empty when it can.
    pub fn problems(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        if !catalog_server_id_ok(id) {
            out.push(format!(
                "The catalog server id \"{id}\" may hold only letters, digits, hyphens and underscores."
            ));
        }
        let name = self.display_name(id);
        if !self.has_catalog() && !self.has_sync() {
            out.push(format!(
                "Catalog server {name} has neither a catalog address nor a sync address."
            ));
        }
        if self.address_is_secret && !self.catalog.trim().is_empty() {
            out.push(format!(
                "Catalog server {name} keeps a secret address in settings.toml; it belongs in the credential store."
            ));
        }
        if self.sync_address_is_secret && !self.sync.trim().is_empty() {
            out.push(format!(
                "Catalog server {name} keeps a secret sync address in settings.toml; it belongs in the credential store."
            ));
        }
        out
    }
}

impl CatalogsSettings {
    /// The folder downloads go to: `folder`, or `catalog-books` in the
    /// data folder when it is empty. A relative `folder` is inside the
    /// data folder, never the working folder.
    pub fn folder_in(&self, paths: &Paths) -> PathBuf {
        in_data_folder(&self.folder, paths)
            .unwrap_or_else(|| paths.data_dir.join(CATALOG_BOOKS_DIR))
    }

    /// The folder the server `id` downloads to: its own folder, else its
    /// subfolder of [`CatalogsSettings::folder_in`], named by its id.
    pub fn server_folder_in(&self, paths: &Paths, id: &str) -> PathBuf {
        self.servers
            .get(id)
            .and_then(|s| in_data_folder(&s.folder, paths))
            .unwrap_or_else(|| self.folder_in(paths).join(id))
    }

    /// The largest download in bytes.
    pub fn largest_download_bytes(&self) -> u64 {
        u64::from(self.largest_download) * 1024 * 1024
    }

    /// Makes this computer's device id when it has none, and says whether
    /// it did, so the caller saves the settings.
    pub fn ensure_device_id(&mut self) -> bool {
        if device_id_ok(&self.device_id) {
            return false;
        }
        self.device_id = new_device_id();
        true
    }

    /// Every server's problems ([`CatalogServer::problems`]), server by
    /// server in id order.
    pub fn problems(&self) -> Vec<String> {
        self.servers
            .iter()
            .flat_map(|(id, s)| s.problems(id))
            .collect()
    }

    /// Clamps values to their ranges, as `(path, problem, using)` for
    /// each change.
    pub(crate) fn fix_ranges(&mut self) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for (key, value, (min, max), unit) in [
            (
                "largest_download",
                &mut self.largest_download,
                CATALOG_LARGEST_DOWNLOAD_MB,
                "megabytes",
            ),
            (
                "check_hours",
                &mut self.check_hours,
                CATALOG_CHECK_HOURS,
                "hours",
            ),
            (
                "sync_minutes",
                &mut self.sync_minutes,
                CATALOG_SYNC_MINUTES,
                "minutes",
            ),
        ] {
            if !(min..=max).contains(value) {
                let fixed = (*value).clamp(min, max);
                out.push((
                    format!("catalogs.{key}"),
                    format!("{value} is outside {min} to {max} {unit}"),
                    fixed.to_string(),
                ));
                *value = fixed;
            }
        }
        let name = clean_device_name(&self.device_name);
        if name != self.device_name {
            out.push((
                "catalogs.device_name".into(),
                format!(
                    "\"{}\" is empty, too long or holds hidden characters",
                    self.device_name
                ),
                format!("\"{name}\""),
            ));
            self.device_name = name;
        }
        if !self.device_id.is_empty() && !device_id_ok(&self.device_id) {
            out.push((
                "catalogs.device_id".into(),
                "is not 32 hex digits".into(),
                "a new one, made when position sync first needs it".into(),
            ));
            self.device_id.clear();
        }
        if !self.sync_other_books.is_empty() && !catalog_server_id_ok(&self.sync_other_books) {
            out.push((
                "catalogs.sync_other_books".into(),
                format!("\"{}\" is not a server id", self.sync_other_books),
                "none".into(),
            ));
            self.sync_other_books.clear();
        }
        let mut formats: Vec<String> = Vec::new();
        for f in &self.formats {
            let f = f.trim().to_ascii_lowercase();
            if CATALOG_FORMATS.contains(&f.as_str()) && !formats.contains(&f) {
                formats.push(f);
            }
        }
        if formats.is_empty() {
            formats = CatalogsSettings::default().formats;
        }
        if formats != self.formats {
            out.push((
                "catalogs.formats".into(),
                format!(
                    "{:?} holds a format textweaver does not read, or one twice",
                    self.formats
                ),
                format!("{formats:?}"),
            ));
            self.formats = formats;
        }
        for (id, server) in &mut self.servers {
            if server.gap_ms > CATALOG_GAP_MS_MAX {
                out.push((
                    format!("catalogs.servers.{id}.gap_ms"),
                    format!(
                        "{} is outside 0 to {CATALOG_GAP_MS_MAX} milliseconds",
                        server.gap_ms
                    ),
                    CATALOG_GAP_MS_MAX.to_string(),
                ));
                server.gap_ms = CATALOG_GAP_MS_MAX;
            }
        }
        out
    }
}

/// `folder` as a path: absolute as it is, relative inside the data folder;
/// `None` when it is empty.
fn in_data_folder(folder: &str, paths: &Paths) -> Option<PathBuf> {
    let folder = folder.trim();
    if folder.is_empty() {
        return None;
    }
    let folder = PathBuf::from(folder);
    Some(if folder.is_absolute() {
        folder
    } else {
        paths.data_dir.join(folder)
    })
}

/// A device name as sent: control and other hidden characters removed,
/// trimmed, cut to [`CATALOG_DEVICE_NAME_MAX`] characters; the default
/// when nothing is left.
pub fn clean_device_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| !c.is_control() && !is_hidden(*c))
        .collect();
    let cut: String = kept.trim().chars().take(CATALOG_DEVICE_NAME_MAX).collect();
    let cut = cut.trim_end();
    if cut.is_empty() {
        CATALOG_DEFAULT_DEVICE_NAME.to_owned()
    } else {
        cut.to_owned()
    }
}

/// Characters that change how text around them reads without showing:
/// direction marks and overrides, the soft hyphen, zero-width characters,
/// the word joiner, the byte order mark, and tag characters.
fn is_hidden(c: char) -> bool {
    matches!(c as u32,
        0x00AD | 0x061C | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E
        | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF | 0xE0000..=0xE007F)
}

/// True when `id` can name a saved server: 1 to 64 letters, digits, `-`
/// and `_` (it is also part of each credential store account).
pub fn catalog_server_id_ok(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The credential store accounts of the server `id`, in the service
/// "textweaver": the catalog password, a secret catalog address, a
/// separate sync password, and a secret sync address.
pub fn credential_accounts(id: &str) -> [String; 4] {
    [
        format!("catalog:{id}"),
        format!("catalog-address:{id}"),
        format!("catalog-sync:{id}"),
        format!("catalog-sync-address:{id}"),
    ]
}

/// True when `id` is a device id: exactly 32 lower-case hex digits.
pub fn device_id_ok(id: &str) -> bool {
    id.len() == CATALOG_DEVICE_ID_DIGITS
        && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A new device id: 32 random hex digits. The standard library seeds each
/// thread's randomly keyed hasher from the operating system; two of its
/// outputs over the time, the process id and a counter give an id unique
/// enough to tell devices apart. It is not a secret.
pub fn new_device_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut out = String::with_capacity(CATALOG_DEVICE_ID_DIGITS);
    for half in 0..2u8 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u8(half);
        h.write_u64(n);
        h.write_u128(nanos);
        h.write_u32(std::process::id());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

/// What is wrong with `value` for the key `key` of a saved server, in
/// words, when the key is one with a fixed set or range.
fn describe(key: &str, value: &toml::Value) -> Option<String> {
    let shown = match value {
        toml::Value::String(s) => format!("\"{s}\""),
        other => other.to_string(),
    };
    Some(match key {
        "gap_ms" => format!(
            "{shown} is not a whole number of milliseconds from 0; using {CATALOG_GAP_MS_DEFAULT}"
        ),
        "sync_match" => format!("{shown} is not content or file_name; using content"),
        "sync_direction" => {
            format!("{shown} is not both, receive_only or send_only; using both")
        }
        _ => return None,
    })
}

/// Deserializes `table` as a `T`, key by key when it does not fit whole:
/// a key whose value does not fit is dropped and reported, in words for
/// the keys [`describe`] knows.
fn lenient<T>(name: &str, table: toml::Table, warnings: &mut Vec<String>) -> T
where
    T: serde::de::DeserializeOwned + Default,
{
    if let Ok(v) = toml::Value::Table(table.clone()).try_into::<T>() {
        return v;
    }
    let mut good = toml::Table::new();
    for (key, v) in table {
        let mut candidate = good.clone();
        candidate.insert(key.clone(), v.clone());
        if toml::Value::Table(candidate.clone())
            .try_into::<T>()
            .is_ok()
        {
            good = candidate;
        } else {
            warnings.push(match describe(&key, &v) {
                Some(why) => format!("{name}.{key} {why}"),
                None => format!("{name}.{key} has an invalid value"),
            });
        }
    }
    toml::Value::Table(good).try_into().unwrap_or_default()
}

/// `[catalogs.servers]` server by server: a value that does not fit is
/// dropped and reported, the rest of the server kept.
pub(crate) fn catalog_servers_leniently(
    value: Option<toml::Value>,
    warnings: &mut Vec<String>,
) -> BTreeMap<String, CatalogServer> {
    let mut out = BTreeMap::new();
    let Some(value) = value else {
        return out;
    };
    let toml::Value::Table(table) = value else {
        warnings.push("[catalogs.servers] is not a table".to_owned());
        return out;
    };
    for (id, v) in table {
        let name = format!("catalogs.servers.{id}");
        let toml::Value::Table(server) = v else {
            warnings.push(format!("[{name}] is not a table"));
            continue;
        };
        out.insert(id, lenient(&name, server, warnings));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;
    use crate::sync_scope::{SettingScope, portable_settings, setting_scope};

    const SAMPLE: &str = r#"
[catalogs]
formats = ["pdf", "epub"]
sync_ahead = "always"

[catalogs.servers.home-shelf]
name = "Home shelf"
catalog = "https://books.example/opds"
username = "reader"
sync = "https://books.example/kosync"
sync_direction = "receive_only"
gap_ms = 500

[catalogs.servers.gutenberg]
catalog = "https://catalog.example/ebooks.opds/"
gap_ms = 2000
search_all = false
"#;

    fn load(text: &str) -> (Settings, Vec<String>) {
        Settings::from_table(text.parse::<toml::Table>().unwrap())
    }

    #[test]
    fn defaults_are_the_specs() {
        let c = Settings::default().catalogs;
        assert_eq!(c.folder, "");
        assert_eq!(c.formats, CATALOG_FORMATS);
        assert_eq!(c.formats[..5], ["epub", "daisy", "pdf", "html", "text"]);
        assert_eq!(c.largest_download, 1024, "1 GiB");
        assert_eq!(c.largest_download_bytes(), 1 << 30);
        assert_eq!(c.check_hours, 24);
        assert_eq!(c.device_name, "textweaver");
        assert_eq!(c.device_id, "", "made at first use, not by default");
        assert_eq!(c.sync_other_books, "");
        assert_eq!(c.sync_minutes, 5);
        assert_eq!(
            (c.sync_ahead, c.sync_behind),
            (SyncAhead::Ask, SyncBehind::Ignore)
        );
        assert!(c.servers.is_empty());
        let s = CatalogServer::default();
        assert!(s.remember_password && s.search_all && s.sync_same_login);
        assert!(!s.check_new && !s.prefer_json && !s.sync_send_titles && !s.sync_basic);
        assert!(!s.plain_http_allowed && !s.sync_plain_http_allowed);
        assert!(!s.address_is_secret && !s.sync_address_is_secret);
        assert_eq!(s.gap_ms, 250);
        assert_eq!(
            (s.sync_match, s.sync_direction),
            (SyncMatch::Content, SyncDirection::Both)
        );
        let paths = Paths::under(std::path::Path::new("root"));
        assert_eq!(c.folder_in(&paths), paths.data_dir.join("catalog-books"));
        assert_eq!(
            c.server_folder_in(&paths, "home"),
            paths.data_dir.join("catalog-books").join("home")
        );
    }

    #[test]
    fn servers_load_and_round_trip_through_settings_toml() {
        let (s, w) = load(SAMPLE);
        assert!(w.is_empty(), "{w:?}");
        let c = &s.catalogs;
        assert_eq!(c.formats, ["pdf", "epub"]);
        assert_eq!(c.sync_ahead, SyncAhead::Always);
        let home = &c.servers["home-shelf"];
        assert_eq!(home.display_name("home-shelf"), "Home shelf");
        assert!(home.has_catalog() && home.has_sync());
        assert_eq!(home.sync_direction, SyncDirection::ReceiveOnly);
        assert!(home.sync_direction.receives() && !home.sync_direction.sends());
        assert_eq!(home.gap_ms, 500);
        let pg = &c.servers["gutenberg"];
        assert_eq!(pg.display_name("gutenberg"), "gutenberg");
        assert!(!pg.search_all && !pg.has_sync());
        assert!(c.problems().is_empty(), "{:?}", c.problems());

        let text = s.to_minimal_toml().unwrap();
        assert!(text.contains("[catalogs.servers.home-shelf]"), "{text}");
        assert!(!text.contains("check_hours"), "defaults are left out");
        let (back, w) = load(&text);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(back.catalogs, s.catalogs);
        let json = crate::settings_io::settings_to_json(&s).unwrap();
        let again: Settings = serde_json::from_value(serde_json::Value::Object(json)).unwrap();
        assert_eq!(again.catalogs, s.catalogs);
    }

    #[test]
    fn a_bad_value_is_dropped_in_words_and_the_rest_kept() {
        let (s, w) = load(
            r#"
[catalogs]
check_hours = 9999
sync_minutes = 0
largest_download = 0
formats = ["mobi", "EPUB", "epub"]
device_name = "  "
device_id = "not-an-id"
sync_other_books = "no such server"

[catalogs.servers.net]
catalog = "https://books.example/opds"
sync_match = "title"
sync_direction = "sideways"
gap_ms = -4

[catalogs.servers.slow]
sync = "https://books.example/sync"
gap_ms = 99999
"#,
        );
        let net = &s.catalogs.servers["net"];
        assert_eq!(
            net.catalog, "https://books.example/opds",
            "the rest is kept"
        );
        assert_eq!(
            (net.sync_match, net.sync_direction, net.gap_ms),
            (SyncMatch::Content, SyncDirection::Both, 250)
        );
        let c = &s.catalogs;
        assert_eq!(
            (c.check_hours, c.sync_minutes, c.largest_download),
            (168, 1, 1)
        );
        assert_eq!(c.formats, ["epub"]);
        assert_eq!(c.device_name, "textweaver");
        assert_eq!(c.device_id, "");
        assert_eq!(c.sync_other_books, "");
        assert_eq!(c.servers["slow"].gap_ms, CATALOG_GAP_MS_MAX);
        for expected in [
            r#"catalogs.servers.net.sync_match "title" is not content or file_name; using content"#,
            r#"catalogs.servers.net.sync_direction "sideways" is not both, receive_only or send_only; using both"#,
            "catalogs.servers.net.gap_ms -4 is not a whole number of milliseconds from 0; using 250",
            "catalogs.check_hours 9999 is outside 1 to 168 hours; using 168",
            "catalogs.sync_minutes 0 is outside 1 to 60 minutes; using 1",
            "catalogs.largest_download 0 is outside 1 to 8192 megabytes; using 1",
            "catalogs.servers.slow.gap_ms 99999 is outside 0 to 60000 milliseconds; using 60000",
        ] {
            assert!(w.iter().any(|x| x == expected), "{expected} in {w:#?}");
        }
        for path in [
            "catalogs.formats",
            "catalogs.device_name",
            "catalogs.device_id",
            "catalogs.sync_other_books",
        ] {
            assert!(w.iter().any(|x| x.starts_with(path)), "{path} in {w:#?}");
        }
    }

    #[test]
    fn problems_are_said_in_words() {
        let none = CatalogServer {
            name: "Home shelf".into(),
            ..CatalogServer::default()
        };
        assert_eq!(
            none.problems("home"),
            ["Catalog server Home shelf has neither a catalog address nor a sync address."]
        );
        let secret_in_file = CatalogServer {
            catalog: "https://books.example/api/opds/0123".into(),
            address_is_secret: true,
            ..CatalogServer::default()
        };
        assert_eq!(
            secret_in_file.problems("k"),
            [
                "Catalog server k keeps a secret address in settings.toml; it belongs in the credential store."
            ]
        );
        let secret_kept = CatalogServer {
            address_is_secret: true,
            ..CatalogServer::default()
        };
        assert!(secret_kept.problems("k").is_empty(), "the store holds it");
        assert_eq!(
            secret_kept.problems("a b"),
            [
                r#"The catalog server id "a b" may hold only letters, digits, hyphens and underscores."#
            ]
        );
    }

    #[test]
    fn ids_names_and_accounts() {
        assert!(catalog_server_id_ok("home-shelf_2"));
        let long = "x".repeat(65);
        for bad in ["", "a b", "a.b", "catalog:x", long.as_str()] {
            assert!(!catalog_server_id_ok(bad), "{bad}");
        }
        assert_eq!(
            credential_accounts("home"),
            [
                "catalog:home",
                "catalog-address:home",
                "catalog-sync:home",
                "catalog-sync-address:home"
            ]
        );
        assert_eq!(clean_device_name(" Kitchen tablet "), "Kitchen tablet");
        assert_eq!(clean_device_name("a\u{202E}b\u{0007}c"), "abc");
        assert_eq!(clean_device_name(&"n".repeat(50)).chars().count(), 40);
        assert_eq!(clean_device_name("\u{200B}"), "textweaver");
    }

    #[test]
    fn the_device_id_is_made_once() {
        let mut c = CatalogsSettings::default();
        assert!(c.ensure_device_id());
        assert!(device_id_ok(&c.device_id), "{}", c.device_id);
        let first = c.device_id.clone();
        assert!(!c.ensure_device_id(), "kept once made");
        assert_eq!(c.device_id, first);
        assert_ne!(new_device_id(), new_device_id());
    }

    #[test]
    fn servers_and_this_devices_values_never_sync() {
        for (path, scope) in [
            ("catalogs.servers", SettingScope::Machine),
            ("catalogs.folder", SettingScope::Machine),
            ("catalogs.device_name", SettingScope::Machine),
            ("catalogs.device_id", SettingScope::Machine),
            ("catalogs.sync_other_books", SettingScope::Machine),
            ("catalogs.formats", SettingScope::Portable),
            ("catalogs.largest_download", SettingScope::Portable),
            ("catalogs.check_hours", SettingScope::Portable),
            ("catalogs.sync_minutes", SettingScope::Portable),
            ("catalogs.sync_ahead", SettingScope::Portable),
            ("catalogs.sync_behind", SettingScope::Portable),
        ] {
            assert_eq!(setting_scope(path), Some(scope), "{path}");
        }
        let (mut s, _) = load(SAMPLE);
        s.catalogs.ensure_device_id();
        let portable = portable_settings(&s);
        assert!(portable.contains_key("catalogs.formats"));
        assert!(!portable.contains_key("catalogs.servers"));
        let all = serde_json::to_string(&portable).unwrap();
        assert!(!all.contains("books.example"), "{all}");
        assert!(!all.contains("reader"), "{all}");
        assert!(!all.contains(&s.catalogs.device_id), "{all}");
    }
}
