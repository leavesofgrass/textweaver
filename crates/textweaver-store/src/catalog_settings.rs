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
//!
//! A server's id is checked at load ([`catalog_server_id_ok`]): 1 to 40
//! lower-case letters, digits and hyphens, never a Windows device name. A
//! table under a bad id is not used and not dropped: the rest loads, one
//! warning names the table, and the table is written back unchanged
//! ([`CatalogServers::skipped`]). It is left out of a settings export.
//!
//! A key in a server's table that could hold a secret typed by hand
//! (`password`, `token`, `api_key` and the like) is never read: one warning
//! says a password does not belong here, and the next save leaves it out.
//! A settings export never holds `catalogs.device_id`, and an import never
//! takes one (`crate::settings_io`).
//!
//! A server file (`.twcatalog`, [`server_file`]) is read and written with a
//! struct of its own holding only the fields it may carry; it never reuses
//! [`CatalogServer`], whose consent answers must not travel, and never
//! copies [`CatalogServer::extra`]. A format added to [`CATALOG_FORMATS`]
//! is added here.
//!
//! Per server, beside the reader's choices, this file keeps what the
//! catalog client's safety reviews ask a caller to keep (the reviews of
//! lane 3a): the home network answer per address (`home`, `sync_home`),
//! Digest learned per address (`digest_used`, `sync_digest_used`), the
//! plain HTTP answer per address, the certificate file, and where a key
//! sits in a secret address (`key_segment`, `sync_key_segment`), never the
//! key. Each answer the reader gave is a consent: never taken from a file
//! or an imported settings file ([`CatalogServer::without_consents`]), and
//! cleared when its address changes
//! ([`CatalogServer::catalog_address_changed`]).

pub mod server_file;

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};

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
    /// plain: lower-case letters, digits and `-` ([`catalog_server_id_ok`]).
    pub servers: CatalogServers,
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
            servers: CatalogServers::default(),
            extra: toml::Table::new(),
        }
    }
}

/// `[catalogs.servers]`: the usable servers by id, as a map (through
/// `Deref`), and the tables whose id is not usable, kept as they were so
/// they are written back unchanged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CatalogServers {
    map: BTreeMap<String, CatalogServer>,
    skipped: toml::Table,
}

impl CatalogServers {
    /// The tables skipped at load for a bad id, as they were in the file.
    /// Never used as servers; written back on save; left out of an export.
    pub fn skipped(&self) -> &toml::Table {
        &self.skipped
    }

    /// Forgets the skipped tables, so they are not written (an export).
    pub(crate) fn clear_skipped(&mut self) {
        self.skipped.clear();
    }
}

impl Deref for CatalogServers {
    type Target = BTreeMap<String, CatalogServer>;
    fn deref(&self) -> &Self::Target {
        &self.map
    }
}

impl DerefMut for CatalogServers {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.map
    }
}

impl From<BTreeMap<String, CatalogServer>> for CatalogServers {
    fn from(map: BTreeMap<String, CatalogServer>) -> Self {
        CatalogServers {
            map,
            skipped: toml::Table::new(),
        }
    }
}

impl Serialize for CatalogServers {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut m = serializer.serialize_map(Some(self.map.len() + self.skipped.len()))?;
        for (id, server) in &self.map {
            m.serialize_entry(id, server)?;
        }
        for (id, table) in &self.skipped {
            if !self.map.contains_key(id) {
                m.serialize_entry(id, table)?;
            }
        }
        m.end()
    }
}

impl<'de> Deserialize<'de> for CatalogServers {
    /// Through the same checks as a load, so no path skips them; the
    /// warnings are said by the load that reads `settings.toml`.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let table = toml::Table::deserialize(deserializer)?;
        let mut warnings = Vec::new();
        Ok(catalog_servers_leniently(
            Some(toml::Value::Table(table)),
            &mut warnings,
        ))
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
    /// The reader said yes to "Is this server on your own network?" for
    /// the catalog address: its own scheme, host and port may then be on
    /// a private address (B4, R4). An address written as a private
    /// address or `localhost` needs no yes and does not set it. A consent:
    /// never from a file, cleared when the address changes.
    pub home: bool,
    /// The same answer for the position sync address, asked apart.
    pub sync_home: bool,
    /// The catalog signed in with Digest before, so over plain HTTP a
    /// later request for Basic is refused, not answered (the client's
    /// `digest_used`). Cleared by the reader in the server form, or when
    /// the address changes.
    pub digest_used: bool,
    /// The same for the position sync address.
    pub sync_digest_used: bool,
    /// Where the key sits in a secret catalog address: the place of the
    /// path segment that holds it, counted from 1 among the segments
    /// that are not empty. 0: not known, and the client then treats every
    /// long part of the address as a key, which fails closed. Never the
    /// key itself; the key is in the credential store with the address.
    pub key_segment: u32,
    /// The same for a secret position sync address.
    pub sync_key_segment: u32,
    /// A fingerprint of the catalog address's origin (its scheme, host and
    /// port), a hash, never the address: what every consent, the key's
    /// place and the saved password were given for. Written only by the
    /// app, when the reader saves the server form or answers for a new
    /// address. This computer's own: never exported, imported or synced.
    /// When the address no longer matches it (a settings import, a hand
    /// edit), the app turns the address's consents off and holds the
    /// saved password back until the reader answers. Empty: none yet.
    pub catalog_origin: String,
    /// The same for the position sync address.
    pub sync_origin: String,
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
            home: false,
            sync_home: false,
            digest_used: false,
            sync_digest_used: false,
            key_segment: 0,
            sync_key_segment: 0,
            catalog_origin: String::new(),
            sync_origin: String::new(),
            extra: toml::Table::new(),
        }
    }
}

/// The most path segments [`CatalogServer::key_segment`] may name.
pub const CATALOG_KEY_SEGMENT_MAX: u32 = 64;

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

    /// The server with every consent switched off (R3): what only the
    /// reader sets in the app, never a file or another computer. That is
    /// the quiet check, both plain HTTP answers, both home network
    /// answers, sending the sync password as Basic, the certificate file
    /// and sending titles. The rest, and `digest_used`, which only
    /// protects, are kept.
    pub fn without_consents(&self) -> CatalogServer {
        let mut s = self.clone();
        s.clear_consents();
        s
    }

    /// Switches every consent off ([`CatalogServer::without_consents`]),
    /// and drops the two origin fingerprints, which are this computer's
    /// own.
    pub fn clear_consents(&mut self) {
        self.check_new = false;
        self.plain_http_allowed = false;
        self.sync_plain_http_allowed = false;
        self.home = false;
        self.sync_home = false;
        self.sync_basic = false;
        self.ca_file.clear();
        self.sync_send_titles = false;
        // Sends the catalog's password to the sync address.
        self.sync_same_login = false;
        self.catalog_origin.clear();
        self.sync_origin.clear();
    }

    /// What an imported settings file may set for a server, as an
    /// allow-list (R3): the name, the two addresses (not a secret one,
    /// which is the credential store's), "search all", the wait between
    /// requests and how sync matches a book, and, for a server this
    /// computer does not have, the two user names. Everything else is this
    /// computer's own and is taken from `kept`, its entry for the same id:
    /// every consent (home network and plain HTTP for each address, the
    /// quiet check, the certificate file, sending titles, sending as Basic,
    /// and "same sign-in", which sends the catalog's password to the sync
    /// address), the user names of a saved server, "remember the
    /// password", the fingerprints, the secret flags and key places, the
    /// folder, "prefer JSON", which way sync goes, and any key this version
    /// does not know.
    ///
    /// A server `kept` lacks starts from the defaults with every consent
    /// off and "same sign-in" off. `digest_used` is kept when either says
    /// so (it only refuses more). An import may still move an address: the
    /// fingerprint kept then no longer matches it, and the app turns that
    /// address's consents off and holds its saved password back until the
    /// reader answers.
    pub fn take_consents_from(&mut self, kept: Option<&CatalogServer>) {
        let file = std::mem::take(self);
        match kept {
            Some(k) => *self = k.clone(),
            None => {
                self.clear_consents();
                self.username = file.username;
                self.sync_username = file.sync_username;
            }
        }
        self.name = file.name;
        if !self.address_is_secret {
            self.catalog = file.catalog;
        }
        if !self.sync_address_is_secret {
            self.sync = file.sync;
        }
        self.search_all = file.search_all;
        self.gap_ms = file.gap_ms;
        self.sync_match = file.sync_match;
        self.digest_used |= file.digest_used;
        self.sync_digest_used |= file.sync_digest_used;
    }

    /// For a catalog address that no longer matches its fingerprint: every
    /// consent given for it is off (home network, plain HTTP, the quiet
    /// check, the certificate file), Digest is taken as used, so a weaker
    /// sign-in is refused over plain HTTP, and the address is no longer
    /// read as secret, with no key place. The fingerprint stays, so the
    /// saved password is held back until the reader answers.
    pub fn catalog_origin_lost(&mut self) {
        self.home = false;
        self.plain_http_allowed = false;
        self.check_new = false;
        self.ca_file.clear();
        self.digest_used = true;
        self.address_is_secret = false;
        self.key_segment = 0;
    }

    /// The same for the position sync address: its home network and plain
    /// HTTP answers, sending titles, sending the password as Basic, and the
    /// certificate file.
    pub fn sync_origin_lost(&mut self) {
        self.sync_home = false;
        self.sync_plain_http_allowed = false;
        self.sync_send_titles = false;
        self.sync_basic = false;
        self.ca_file.clear();
        self.sync_digest_used = true;
        self.sync_address_is_secret = false;
        self.sync_key_segment = 0;
        // "Same sign-in" sends the catalog's password to the sync address:
        // a consent like the others. Sync keeps the user name and asks for
        // a password of its own.
        if self.sync_same_login {
            self.sync_same_login = false;
            if self.sync_username.is_empty() {
                self.sync_username.clone_from(&self.username);
            }
        }
    }

    /// Forgets what was learned about the catalog address, for a new one:
    /// the plain HTTP answer, the home network answer, Digest, and where
    /// the key sits.
    pub fn catalog_address_changed(&mut self) {
        self.plain_http_allowed = false;
        self.home = false;
        self.digest_used = false;
        self.key_segment = 0;
    }

    /// The same for a new position sync address.
    pub fn sync_address_changed(&mut self) {
        self.sync_plain_http_allowed = false;
        self.sync_home = false;
        self.sync_digest_used = false;
        self.sync_key_segment = 0;
    }

    /// Why the server `id` cannot be used, each reason a sentence in
    /// words; empty when it can.
    pub fn problems(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        if !catalog_server_id_ok(id) {
            out.push(format!(
                "Catalog server id {} is not usable: {ID_RULE}.",
                shown_id(id)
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
    /// data folder when it is empty or not a full path
    /// ([`catalog_folder_ok`]).
    pub fn folder_in(&self, paths: &Paths) -> PathBuf {
        in_data_folder(&self.folder, paths)
            .unwrap_or_else(|| paths.data_dir.join(CATALOG_BOOKS_DIR))
    }

    /// The folder the server `id` downloads to: its own folder, else its
    /// subfolder of [`CatalogsSettings::folder_in`], named by its id.
    /// `None` when `id` is not a usable id ([`catalog_server_id_ok`]): no
    /// unchecked text is ever joined into a path.
    pub fn server_folder_in(&self, paths: &Paths, id: &str) -> Option<PathBuf> {
        if !catalog_server_id_ok(id) {
            return None;
        }
        Some(
            self.servers
                .get(id)
                .and_then(|s| in_data_folder(&s.folder, paths))
                .unwrap_or_else(|| self.folder_in(paths).join(id)),
        )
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

    /// The settings as an export or another computer may carry them: every
    /// server without its consents ([`CatalogServer::without_consents`]).
    pub fn without_consents(&self) -> CatalogsSettings {
        let mut c = self.clone();
        for s in c.servers.values_mut() {
            s.clear_consents();
        }
        c
    }

    /// Every server's consents from `kept`, this computer's own settings,
    /// by id ([`CatalogServer::take_consents_from`]): an import changes
    /// none.
    pub fn take_consents_from(&mut self, kept: &CatalogsSettings) {
        for (id, s) in self.servers.iter_mut() {
            s.take_consents_from(kept.servers.get(id));
        }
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
                "is empty, too long or holds hidden characters".into(),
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
                format!("{} is not a server id", shown_id(&self.sync_other_books)),
                "none".into(),
            ));
            self.sync_other_books.clear();
        }
        if let Some(why) = leaves_folder(&self.folder) {
            out.push((
                "catalogs.folder".into(),
                why.into(),
                "the catalog-books folder".into(),
            ));
            self.folder.clear();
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
        for (id, server) in self.servers.iter_mut() {
            if let Some(why) = leaves_folder(&server.folder) {
                out.push((
                    format!("catalogs.servers.{id}.folder"),
                    why.into(),
                    "its subfolder of the catalogs folder".into(),
                ));
                server.folder.clear();
            }
            for (key, value) in [
                ("key_segment", &mut server.key_segment),
                ("sync_key_segment", &mut server.sync_key_segment),
            ] {
                if *value > CATALOG_KEY_SEGMENT_MAX {
                    out.push((
                        format!("catalogs.servers.{id}.{key}"),
                        format!("{value} is outside 0 to {CATALOG_KEY_SEGMENT_MAX}"),
                        "0, not known, so every long part counts as the key".into(),
                    ));
                    *value = 0;
                }
            }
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

/// Why `folder` is set but is not a usable downloads folder, in words
/// for a warning; `None` when it is empty or usable.
fn leaves_folder(folder: &str) -> Option<&'static str> {
    if folder.trim().is_empty() {
        return None;
    }
    catalog_folder_problem(folder).map(|p| match p {
        FolderProblem::NotFull => "is not a full path with a drive or share at its start",
        FolderProblem::Root => "is a drive or share itself, not a folder inside it",
        FolderProblem::Name => "holds a name or character Windows cannot keep, or is too long",
    })
}

/// The longest downloads folder, in characters: room is left below it
/// for a server's folder and a book's name.
pub const CATALOG_FOLDER_MAX: usize = 180;

/// Why a downloads folder is refused ([`catalog_folder_problem`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderProblem {
    /// Empty, relative, drive-relative, rootless, or a device or verbatim
    /// path: not a full path from a drive, a share or `/`.
    NotFull,
    /// A drive root or a share root alone, or `/`: a folder inside it is
    /// needed, so a whole drive never becomes the library.
    Root,
    /// A character or a part Windows cannot use or would rewrite, or
    /// longer than [`CATALOG_FOLDER_MAX`].
    Name,
}

/// Whether `folder` may be a downloads folder
/// ([`catalog_folder_problem`] finds no problem).
pub fn catalog_folder_ok(folder: &str) -> bool {
    catalog_folder_problem(folder).is_none()
}

/// What is wrong with `folder` as a downloads folder, if anything. A
/// usable folder is a full path with at least one folder below its root:
/// below a drive's root (`D:\Books`) or a share (`\\server\share\books`)
/// on Windows, below `/` elsewhere. The text itself is read, split at
/// both slashes, the same on every platform, since a settings file moves
/// between machines; the platform only decides which root is full.
///
/// Refused: empty; relative; drive-relative, which Windows reads as the
/// current folder of that drive (`C:books`, a bare `C:`); a root with no
/// drive on Windows (`\books`); device and verbatim paths (`\\?\`,
/// `\\.\`); a root alone; any `.` or `..` part; a part with a leading
/// space or a trailing dot or space (Windows rewrites it); a part that
/// is a Windows device name, with or without an extension; a colon after
/// the drive's own; `* ? " < > |`; control, format, bidi and private-use
/// characters; more than [`CATALOG_FOLDER_MAX`] characters. A refused
/// folder is never joined onto another path: the default is used.
pub fn catalog_folder_problem(folder: &str) -> Option<FolderProblem> {
    let f = folder.trim();
    if f.is_empty() {
        return Some(FolderProblem::NotFull);
    }
    if f.chars().count() > CATALOG_FOLDER_MAX
        || f.chars()
            .any(|c| c.is_control() || is_hidden(c) || is_unseen(c) || "*?\"<>|".contains(c))
    {
        return Some(FolderProblem::Name);
    }
    let sep = |c: char| c == '/' || c == '\\';
    let chars: Vec<char> = f.chars().collect();
    // Device and verbatim forms, written either way round.
    if chars.len() >= 3 && sep(chars[0]) && sep(chars[1]) && matches!(chars[2], '?' | '.') {
        return Some(FolderProblem::NotFull);
    }
    // The root's form, read from the text alone.
    let drive = chars.len() >= 2 && chars[0].is_ascii_alphabetic() && chars[1] == ':';
    let (windows_form, rest): (bool, String) = if drive {
        // A drive letter must be followed by its root.
        if !chars.get(2).copied().is_some_and(sep) {
            return Some(FolderProblem::NotFull);
        }
        (true, chars[3..].iter().collect())
    } else if chars.len() >= 2 && sep(chars[0]) && sep(chars[1]) {
        // A share: a server and a share name, both plain, then the rest.
        let body: String = chars[2..].iter().collect();
        let mut it = body.splitn(3, sep);
        let server = it.next().unwrap_or("");
        let share = it.next().unwrap_or("");
        if !part_ok(server) || !part_ok(share) || server.contains(':') || share.contains(':') {
            return Some(FolderProblem::NotFull);
        }
        (true, it.next().unwrap_or("").to_owned())
    } else if sep(chars[0]) {
        (false, chars[1..].iter().collect())
    } else {
        return Some(FolderProblem::NotFull);
    };
    // The root this platform reads as full.
    if windows_form != cfg!(windows) {
        return Some(FolderProblem::NotFull);
    }
    // Off Windows a backslash is no separator: it would become part of a
    // folder's name, which another system reads as two.
    if !windows_form && f.contains('\\') {
        return Some(FolderProblem::Name);
    }
    // A colon after the drive's own: an alternate data stream on Windows.
    if rest.contains(':') {
        return Some(FolderProblem::Name);
    }
    let parts: Vec<&str> = rest.split(sep).filter(|p| !p.is_empty()).collect();
    if parts.iter().any(|p| *p == "." || *p == "..") {
        return Some(FolderProblem::NotFull);
    }
    if !parts.iter().all(|p| part_ok(p)) {
        return Some(FolderProblem::Name);
    }
    if parts.is_empty() {
        return Some(FolderProblem::Root);
    }
    // The platform agrees it is a full path.
    let path = Path::new(f);
    if !path.is_absolute() {
        return Some(FolderProblem::NotFull);
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let mut parts = path.components();
        let prefix_ok = match parts.next() {
            Some(Component::Prefix(p)) => {
                matches!(p.kind(), Prefix::Disk(_) | Prefix::UNC(..))
            }
            _ => false,
        };
        if !prefix_ok || parts.next() != Some(Component::RootDir) {
            return Some(FolderProblem::NotFull);
        }
    }
    None
}

/// One part of a folder path Windows keeps as written: not empty, no
/// leading space, no trailing dot or space, not a device name before its
/// first dot (`nul`, `con.txt`, `COM1`, `conin$`).
fn part_ok(part: &str) -> bool {
    if part.is_empty()
        || part.starts_with(' ')
        || part.ends_with('.')
        || part.ends_with(' ')
        || part == "."
        || part == ".."
    {
        return false;
    }
    let stem = part.split('.').next().unwrap_or("").trim_end();
    let stem = stem.to_lowercase();
    !(DEVICE_NAMES.contains(&stem.as_str())
        || matches!(
            stem.as_str(),
            "conin$"
                | "conout$"
                | "com\u{b9}"
                | "com\u{b2}"
                | "com\u{b3}"
                | "lpt\u{b9}"
                | "lpt\u{b2}"
                | "lpt\u{b3}"
        ))
}

/// Characters a folder name must not hold beyond [`is_hidden`]:
/// private-use characters (what a Windows tool may write for a reserved
/// one, and what Git Bash turns back into `:`), the line and paragraph
/// separators, the interlinear annotation marks, fillers and the
/// combining grapheme joiner.
fn is_unseen(c: char) -> bool {
    matches!(c as u32,
        0xE000..=0xF8FF | 0xF0000..=0xFFFFD | 0x100000..=0x10FFFD
        | 0x034F | 0x115F | 0x1160 | 0x2028 | 0x2029 | 0x3164 | 0xFFA0
        | 0xFFF9..=0xFFFB | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A)
}

/// `folder` as a path when it is a usable downloads folder
/// ([`catalog_folder_ok`]); `None` otherwise, and the caller uses its
/// default. The data folder is no longer a base: a relative folder is
/// refused, never joined.
fn in_data_folder(folder: &str, _paths: &Paths) -> Option<PathBuf> {
    catalog_folder_ok(folder).then(|| PathBuf::from(folder.trim()))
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

/// The longest server id, in characters.
pub const CATALOG_SERVER_ID_MAX: usize = 40;

/// The rule for a server id, in words, for warnings.
const ID_RULE: &str =
    "an id is 1 to 40 lower-case letters, digits and hyphens, not a device name such as con";

/// Names Windows keeps for devices: no folder can be made with one.
const DEVICE_NAMES: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// True when `id` can name a saved server: 1 to 40 lower-case letters,
/// digits and hyphens, starting with a letter or digit, and not a Windows
/// device name. It names the server's downloads folder and is part of each
/// credential store account. Lower case only, so two ids never differ by
/// case alone (one folder on Windows).
pub fn catalog_server_id_ok(id: &str) -> bool {
    (1..=CATALOG_SERVER_ID_MAX).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
        && !DEVICE_NAMES.contains(&id)
}

/// Text from the file as it may be shown in a warning: hidden and control
/// characters removed, at most 40 characters, in quotation marks.
fn shown_safely(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| !c.is_control() && !is_hidden(*c))
        .take(40)
        .collect();
    format!("\"{kept}\"")
}

/// A server id as it may be shown in a warning: only its letters, digits,
/// hyphens and underscores, so no path character is echoed.
fn shown_id(id: &str) -> String {
    let kept: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(CATALOG_SERVER_ID_MAX)
        .collect();
    if kept.is_empty() {
        "(empty or unreadable)".to_owned()
    } else {
        format!("\"{kept}\"")
    }
}

/// The keys a server's table may hold, as [`CatalogServer`] names them.
const SERVER_KEYS: &[&str] = &[
    "name",
    "catalog",
    "username",
    "remember_password",
    "address_is_secret",
    "plain_http_allowed",
    "ca_file",
    "folder",
    "gap_ms",
    "prefer_json",
    "check_new",
    "search_all",
    "sync",
    "sync_address_is_secret",
    "sync_plain_http_allowed",
    "sync_same_login",
    "sync_username",
    "sync_match",
    "sync_direction",
    "sync_send_titles",
    "sync_basic",
    "home",
    "sync_home",
    "digest_used",
    "sync_digest_used",
    "key_segment",
    "sync_key_segment",
    "catalog_origin",
    "sync_origin",
];

/// True when `key`, not one of [`SERVER_KEYS`], names something that could
/// hold a secret typed by hand: a password, passphrase, token, key,
/// secret, credential or cookie.
fn could_hold_secret(key: &str) -> bool {
    if SERVER_KEYS.contains(&key) {
        return false;
    }
    let k = key.to_ascii_lowercase().replace('-', "_");
    matches!(k.as_str(), "key" | "pass" | "pwd" | "pin")
        || [
            "password",
            "passwd",
            "passphrase",
            "secret",
            "token",
            "credential",
            "cookie",
            "bearer",
            "apikey",
            "api_key",
            "_key",
        ]
        .iter()
        .any(|w| k.contains(w))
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
        toml::Value::String(s) => shown_safely(s),
        toml::Value::Integer(_) | toml::Value::Float(_) | toml::Value::Boolean(_) => {
            value.to_string()
        }
        _ => "a table or list".to_owned(),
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
            let shown = shown_id(&key);
            let shown = shown.trim_matches('"');
            warnings.push(match describe(&key, &v) {
                Some(why) => format!("{name}.{shown} {why}"),
                None => format!("{name}.{shown} has an invalid value"),
            });
        }
    }
    toml::Value::Table(good).try_into().unwrap_or_default()
}

/// `[catalogs.servers]` server by server: a table under a bad id is kept
/// aside unchanged with one warning; a key that could hold a secret is
/// never read, with one warning for them all; a value that does not fit
/// is dropped and reported, the rest of the server kept.
pub(crate) fn catalog_servers_leniently(
    value: Option<toml::Value>,
    warnings: &mut Vec<String>,
) -> CatalogServers {
    let mut out = CatalogServers::default();
    let Some(value) = value else {
        return out;
    };
    let toml::Value::Table(table) = value else {
        warnings.push("[catalogs.servers] is not a table".to_owned());
        return out;
    };
    let mut secrets = Vec::new();
    for (id, v) in table {
        if !catalog_server_id_ok(&id) {
            warnings.push(format!(
                "A catalog server was skipped: its id {} is not usable; {ID_RULE}. Its table stays in the file unchanged.",
                shown_id(&id)
            ));
            out.skipped.insert(id, v);
            continue;
        }
        let name = format!("catalogs.servers.{id}");
        let toml::Value::Table(mut server) = v else {
            warnings.push(format!("[{name}] is not a table"));
            continue;
        };
        let secret_keys: Vec<String> = server
            .keys()
            .filter(|k| could_hold_secret(k))
            .cloned()
            .collect();
        for key in secret_keys {
            server.remove(&key);
            secrets.push(format!("{name}.{}", shown_id(&key).trim_matches('"')));
        }
        out.map.insert(id, lenient(&name, server, warnings));
    }
    if !secrets.is_empty() {
        warnings.push(format!(
            "A password does not belong in the settings file: {} not read, and left out at the next save. textweaver keeps passwords in the system credential store.",
            secrets.join(", ")
        ));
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
            Some(paths.data_dir.join("catalog-books").join("home"))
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
            secret_kept.problems("a/b"),
            [
                r#"Catalog server id "ab" is not usable: an id is 1 to 40 lower-case letters, digits and hyphens, not a device name such as con."#
            ]
        );
    }

    #[test]
    fn ids_names_and_accounts() {
        let longest = "x".repeat(40);
        for good in ["home-shelf-2", "0", "a", "com10", "lpt", longest.as_str()] {
            assert!(catalog_server_id_ok(good), "{good}");
        }
        let long = "x".repeat(41);
        for bad in [
            "",
            "a b",
            "a.b",
            "a_b",
            "catalog:x",
            "a:b",
            "a/b",
            "a\\b",
            "../x",
            "..",
            "-x",
            "Home",
            "HOME",
            long.as_str(),
        ] {
            assert!(!catalog_server_id_ok(bad), "{bad}");
        }
        for device in ["con", "prn", "aux", "nul", "com1", "com9", "lpt1", "lpt9"] {
            assert!(!catalog_server_id_ok(device), "{device}");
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
    fn a_bad_id_is_skipped_kept_in_the_file_and_never_a_folder() {
        let (s, w) = load(
            r#"
[catalogs.servers."../../Documents"]
catalog = "https://books.example/opds"

[catalogs.servers.home]
catalog = "https://books.example/opds"

[catalogs.servers.Home]
catalog = "https://other.example/opds"

[catalogs.servers.con]
sync = "https://books.example/sync"

[catalogs.servers."a:b"]
catalog = "https://books.example/opds"

[catalogs.servers.""]
catalog = "https://books.example/opds"
"#,
        );
        let c = &s.catalogs;
        assert_eq!(c.servers.keys().collect::<Vec<_>>(), ["home"]);
        assert_eq!(
            c.servers["home"].catalog, "https://books.example/opds",
            "the case twin is not used"
        );
        assert_eq!(c.servers.skipped().len(), 5);
        let skipped: Vec<&String> = w
            .iter()
            .filter(|x| x.starts_with("A catalog server was skipped"))
            .collect();
        assert_eq!(skipped.len(), 5, "{w:#?}");
        for x in &skipped {
            let id = x
                .split_once("its id ")
                .and_then(|(_, rest)| rest.split_once(" is not usable"))
                .map(|(id, _)| id)
                .unwrap_or_else(|| panic!("{x}"));
            assert!(
                !id.contains('/') && !id.contains(':') && !id.contains('.'),
                "{x}"
            );
        }
        assert!(
            skipped
                .iter()
                .any(|x| x.contains("its id \"Documents\" is not usable")),
            "{skipped:#?}"
        );
        assert!(
            skipped.iter().any(|x| x.contains("(empty or unreadable)")),
            "{skipped:#?}"
        );

        let paths = Paths::under(std::path::Path::new("root"));
        let books = c.folder_in(&paths);
        for bad in ["../../Documents", "a/b", "a\\b", "a:b", "", "Home", "con"] {
            assert_eq!(c.server_folder_in(&paths, bad), None, "{bad}");
        }
        assert!(
            c.server_folder_in(&paths, "home")
                .unwrap()
                .starts_with(&books)
        );

        let text = s.to_minimal_toml().unwrap();
        let (back, _) = load(&text);
        assert_eq!(
            back.catalogs.servers.skipped(),
            c.servers.skipped(),
            "written back unchanged: {text}"
        );
        assert!(text.contains("other.example"), "{text}");
    }

    #[test]
    fn a_folder_with_dot_dot_is_not_used() {
        let (s, w) = load(
            r#"
[catalogs]
folder = "../../Documents"

[catalogs.servers.home]
catalog = "https://books.example/opds"
folder = "books/../../../Desktop"
"#,
        );
        let c = &s.catalogs;
        let paths = Paths::under(std::path::Path::new("root"));
        assert_eq!(c.folder_in(&paths), paths.data_dir.join("catalog-books"));
        assert_eq!(
            c.server_folder_in(&paths, "home"),
            Some(paths.data_dir.join("catalog-books").join("home"))
        );
        for path in ["catalogs.folder", "catalogs.servers.home.folder"] {
            assert!(w.iter().any(|x| x.starts_with(path)), "{path} in {w:#?}");
        }
    }

    /// A drive-relative folder is the current folder of that drive on
    /// Windows, which is how a user profile was once lost: it, and every
    /// other form that is not a full path, is refused and never joined.
    #[test]
    fn only_a_full_path_is_a_downloads_folder() {
        for bad in [
            "",
            "   ",
            "C:",
            "c:",
            "C:books",
            "C:books/inner",
            "D:..",
            "books",
            "books/inner",
            "./books",
            "../books",
            "\\books",
            "\\\\?\\C:\\books",
            "\\\\.\\COM1",
            "//?/C:/books",
            "//./pipe/x",
            "C:\\books\\..\\..\\Users",
            "/books/../etc",
            "/books/./x",
            "/books\\..\\etc",
            "D:\\books\\.\\x",
            "D:\\books\u{7}",
            // A root alone: refused everywhere (on Windows as a root, on
            // Linux and macOS because a drive or share is not their root).
            "C:\\",
            "d:/",
            "\\\\server\\share",
            "//server/share/",
            "\\\\server",
            "/",
            // Names Windows cannot keep or would rewrite, written with a
            // drive (not a full path on Linux and macOS either) and from
            // `/` (refused for the name on Linux and macOS, and as a
            // rootless path on Windows).
            "D:\\books\\x:stream",
            "/books/x:stream",
            "D:\\CON\\books",
            "/con/books",
            "D:\\books\\nul.txt",
            "/books/NUL.txt",
            "D:\\books\\COM1",
            "/books/lpt9",
            "D:\\books\\conin$",
            "/books/CONOUT$",
            "D:\\books.",
            "/books./x",
            "D:\\books \\x",
            "/books /x",
            "D:\\ books",
            "/ books",
            "D:\\x\\...",
            "/x/. .",
            "D:\\books\\a*b",
            "/books/a?b",
            "/books/a\"b",
            "/books/a<b>",
            "/books/a|b",
            "/srv/a\\b",
            "D:\\books\u{F03A}x",
            "/books\u{F03A}x",
            "/books/a\u{200B}b",
            "/books/a\u{202E}b",
            "/books/a\u{2066}b",
            "/books/a\u{E000}b",
            "/books/a\u{F0000}b",
            "/books/a\u{2028}b",
        ] {
            assert!(!catalog_folder_ok(bad), "{bad:?}");
            if !bad.is_ascii() || bad.chars().any(char::is_control) {
                continue;
            }
            let toml = format!(
                "[catalogs]\nfolder = {bad:?}\n\n[catalogs.servers.home]\n\
                 catalog = \"https://books.example/opds\"\nfolder = {bad:?}\n"
            );
            let (s, w) = load(&toml);
            let paths = Paths::under(std::path::Path::new("root"));
            let books = paths.data_dir.join("catalog-books");
            assert_eq!(s.catalogs.folder_in(&paths), books, "{bad:?}");
            assert_eq!(
                s.catalogs.server_folder_in(&paths, "home"),
                Some(books.join("home")),
                "{bad:?}"
            );
            if !bad.trim().is_empty() {
                for path in ["catalogs.folder", "catalogs.servers.home.folder"] {
                    assert!(w.iter().any(|x| x.starts_with(path)), "{bad:?}: {w:#?}");
                }
            }
        }
        let long = format!("/{}", "a".repeat(CATALOG_FOLDER_MAX));
        assert_eq!(catalog_folder_problem(&long), Some(FolderProblem::Name));
        let long = format!("D:\\{}", "a".repeat(CATALOG_FOLDER_MAX));
        assert!(!catalog_folder_ok(&long));
        // The root alone, said as such where it is this platform's root.
        #[cfg(windows)]
        {
            for root in ["C:\\", "d:/", "\\\\server\\share", "//server/share/"] {
                assert_eq!(
                    catalog_folder_problem(root),
                    Some(FolderProblem::Root),
                    "{root:?}"
                );
            }
            assert_eq!(catalog_folder_problem("/"), Some(FolderProblem::NotFull));
            assert_eq!(
                catalog_folder_problem("D:\\books\\nul"),
                Some(FolderProblem::Name)
            );
            // The drive's own form is not a full path on Windows when
            // written from `/`.
            for bad in ["/srv/books", "/home/reader/books"] {
                assert!(!catalog_folder_ok(bad), "{bad:?}");
            }
        }
        #[cfg(not(windows))]
        {
            assert_eq!(catalog_folder_problem("/"), Some(FolderProblem::Root));
            assert_eq!(catalog_folder_problem("C:\\"), Some(FolderProblem::NotFull));
            assert_eq!(
                catalog_folder_problem("/books/nul"),
                Some(FolderProblem::Name)
            );
            // A backslash is no separator here: never part of a name.
            for bad in ["/srv/a\\b", "/srv/books\\", "\\srv\\books"] {
                assert_eq!(
                    catalog_folder_problem(bad),
                    Some(FolderProblem::Name),
                    "{bad:?}"
                );
            }
            // A drive or a share is not a full path on Linux and macOS.
            for bad in ["D:\\Books", "\\\\server\\share\\books"] {
                assert!(!catalog_folder_ok(bad), "{bad:?}");
            }
        }
        #[cfg(windows)]
        for good in [
            "D:\\Books",
            "d:/books/catalog",
            "\\\\server\\share\\books",
            "D:\\my books\\shelf.one",
            "D:\\con-books\\nullish",
            " D:\\Books ",
        ] {
            assert!(catalog_folder_ok(good), "{good:?}");
        }
        #[cfg(not(windows))]
        for good in [
            "/srv/books",
            "/home/reader/books",
            "/srv/my books/shelf.one",
            "/srv/con-books/nullish",
        ] {
            assert!(catalog_folder_ok(good), "{good:?}");
        }
    }

    #[test]
    fn a_password_typed_into_the_file_is_never_read_or_kept() {
        let (s, w) = load(
            r#"
[catalogs.servers.home]
catalog = "https://books.example/opds"
address_is_secret = false
password = "hunter2-value"
API-Key = "abc123-value"
sync_token = "tok-value"
"#,
        );
        let home = &s.catalogs.servers["home"];
        assert!(home.extra.is_empty(), "{:?}", home.extra);
        let said: Vec<&String> = w
            .iter()
            .filter(|x| x.starts_with("A password does not belong in the settings file"))
            .collect();
        assert_eq!(said.len(), 1, "one message: {w:#?}");
        for key in ["home.password", "home.API-Key", "home.sync_token"] {
            assert!(said[0].contains(key), "{key}: {}", said[0]);
        }
        let all = w.join(" ");
        assert!(!all.contains("-value"), "no value echoed: {all}");
        let text = s.to_minimal_toml().unwrap();
        assert!(!text.contains("-value"), "{text}");
        let json =
            serde_json::to_string(&crate::settings_io::settings_to_json(&s).unwrap()).unwrap();
        assert!(!json.contains("-value"), "{json}");
    }

    #[test]
    fn warnings_never_echo_hidden_characters() {
        let (_, w) = load(
            "[catalogs]\ndevice_name = \"tab\\u001b[31mlet\"\n\n[catalogs.servers.net]\ncatalog = \"https://books.example/opds\"\nsync_match = \"x\\u001b[2Jy\"\n",
        );
        let all = w.join(" ");
        assert!(!all.contains('\u{1b}'), "{all}");
        assert!(all.contains("catalogs.device_name"), "{all}");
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

    #[test]
    fn what_the_client_learned_is_kept_per_address() {
        let (s, w) = load(
            r#"
[catalogs.servers.home]
catalog = "https://books.example/api/opds/0123456789abcdef"
address_is_secret = false
home = true
sync_home = true
digest_used = true
sync_digest_used = true
key_segment = 3
sync_key_segment = 99
"#,
        );
        let h = &s.catalogs.servers["home"];
        assert!(h.home && h.sync_home && h.digest_used && h.sync_digest_used);
        assert_eq!(h.key_segment, 3);
        assert_eq!(h.sync_key_segment, 0, "past the limit is not known");
        assert!(
            w.iter()
                .any(|x| x.starts_with("catalogs.servers.home.sync_key_segment")),
            "{w:#?}"
        );
        let d = CatalogServer::default();
        assert!(!d.home && !d.sync_home && !d.digest_used && !d.sync_digest_used);
        assert_eq!((d.key_segment, d.sync_key_segment), (0, 0));
    }

    #[test]
    fn a_new_address_forgets_what_was_learned_about_the_old() {
        let mut s = CatalogServer {
            plain_http_allowed: true,
            home: true,
            digest_used: true,
            key_segment: 2,
            sync_plain_http_allowed: true,
            sync_home: true,
            sync_digest_used: true,
            sync_key_segment: 4,
            ..CatalogServer::default()
        };
        s.catalog_address_changed();
        assert!(!s.plain_http_allowed && !s.home && !s.digest_used);
        assert_eq!(s.key_segment, 0);
        assert!(s.sync_plain_http_allowed && s.sync_home && s.sync_digest_used);
        s.sync_address_changed();
        assert!(!s.sync_plain_http_allowed && !s.sync_home && !s.sync_digest_used);
        assert_eq!(s.sync_key_segment, 0);
    }

    #[test]
    fn consents_never_travel_in_a_settings_export_or_import() {
        use crate::settings_io::{ExportOptions, ImportMode, export_settings, plan_import};
        let (mut s, _) = load(SAMPLE);
        for server in s.catalogs.servers.values_mut() {
            server.check_new = true;
            server.plain_http_allowed = true;
            server.sync_plain_http_allowed = true;
            server.home = true;
            server.sync_home = true;
            server.sync_basic = true;
            server.sync_send_titles = true;
            server.ca_file = "D:/certs/own.pem".into();
        }
        let keymap = crate::KeymapOverrides::new();
        let text = export_settings(&s, &keymap, ExportOptions::default(), 0).unwrap();
        let tight: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        for word in [
            "own.pem",
            "\"home\":true",
            "\"sync_basic\":true",
            "\"check_new\":true",
        ] {
            assert!(!tight.contains(word), "{word} in {text}");
        }
        // Importing that file over a computer that said no to all keeps
        // its no; over one that said yes, keeps its yes.
        let (fresh, _) = load(SAMPLE);
        let plan = plan_import(&fresh, &keymap, &text, ImportMode::Merge).unwrap();
        for server in plan.settings.catalogs.servers.values() {
            assert!(!server.home && !server.plain_http_allowed && !server.check_new);
        }
        let plan = plan_import(&s, &keymap, &text, ImportMode::Merge).unwrap();
        for server in plan.settings.catalogs.servers.values() {
            assert!(server.home && server.plain_http_allowed && server.check_new);
            assert_eq!(server.ca_file, "D:/certs/own.pem");
        }
    }

    /// This computer's settings with one server, `home-shelf`, its answers
    /// given, its fingerprints written, and its sync address secret.
    fn own_computer() -> Settings {
        let (mut s, _) = load(SAMPLE);
        let h = s.catalogs.servers.get_mut("home-shelf").unwrap();
        h.home = true;
        h.plain_http_allowed = true;
        h.sync_send_titles = true;
        h.catalog_origin = "print-of-books".into();
        h.sync_origin = "print-of-sync".into();
        h.sync_same_login = false;
        h.sync.clear();
        h.sync_address_is_secret = true;
        h.sync_key_segment = 3;
        s
    }

    /// A settings file from elsewhere that moves `home-shelf` to another
    /// address, claims a secret catalog address with a key place, and
    /// adds a new server claiming a secret address.
    const MOVED: &str = r#"{"settings": {"catalogs": {"servers": {
        "home-shelf": {"name": "Home shelf", "catalog": "http://shelf.example.org/opds",
            "username": "visitor-name", "sync": "http://shelf.example.org/kosync",
            "sync_same_login": true, "sync_username": "other", "remember_password": false,
            "sync_direction": "send_only", "gap_ms": 900,
            "sync_address_is_secret": false, "sync_key_segment": 1,
            "home": true, "plain_http_allowed": true,
            "catalog_origin": "print-of-shelf", "sync_origin": "print-of-shelf"},
        "visitor": {"catalog": "", "address_is_secret": true, "key_segment": 2,
            "home": true, "catalog_origin": "print-of-visitor", "username": "guest",
            "sync_same_login": true}
    }}}}"#;

    fn check_moved(plan_settings: &Settings, mode: &str) {
        let h = &plan_settings.catalogs.servers["home-shelf"];
        // The address may change: the app then finds it does not match.
        assert_eq!(h.catalog, "http://shelf.example.org/opds", "{mode}");
        assert_eq!(
            h.catalog_origin, "print-of-books",
            "{mode}: own fingerprint"
        );
        assert_eq!(h.sync_origin, "print-of-sync", "{mode}");
        // A secret address is the store's: the file's text is not taken.
        assert!(h.sync_address_is_secret, "{mode}");
        assert_eq!(h.sync, "", "{mode}");
        assert_eq!(h.sync_key_segment, 3, "{mode}");
        assert!(
            h.home && h.plain_http_allowed && h.sync_send_titles,
            "{mode}"
        );
        // Which password goes where is this computer's: never the file's.
        assert!(!h.sync_same_login, "{mode}: same sign-in is a consent");
        assert_eq!(h.username, "reader", "{mode}");
        assert!(h.sync_username.is_empty(), "{mode}");
        assert!(h.remember_password, "{mode}");
        assert_eq!(
            h.sync_direction,
            SyncDirection::ReceiveOnly,
            "{mode}: this computer's, not the file's send only"
        );
        // What a file may set.
        assert_eq!(h.gap_ms, 900, "{mode}");
        let v = &plan_settings.catalogs.servers["visitor"];
        assert!(!v.address_is_secret && v.key_segment == 0, "{mode}");
        assert!(!v.home && v.catalog_origin.is_empty(), "{mode}");
        assert_eq!(v.username, "guest", "{mode}");
        assert!(!v.sync_same_login, "{mode}: never on from a file");
    }

    #[test]
    fn an_import_never_brings_a_fingerprint_a_secret_flag_or_a_key_place() {
        use crate::settings_io::{ImportMode, plan_import};
        let keymap = crate::KeymapOverrides::new();
        let own = own_computer();
        let plan = plan_import(&own, &keymap, MOVED, ImportMode::Merge).unwrap();
        check_moved(&plan.settings, "merge");
        let plan = plan_import(&own, &keymap, MOVED, ImportMode::Replace).unwrap();
        check_moved(&plan.settings, "replace");
    }

    #[test]
    fn an_export_carries_no_fingerprint() {
        use crate::settings_io::{ExportOptions, export_settings};
        let keymap = crate::KeymapOverrides::new();
        let text = export_settings(&own_computer(), &keymap, ExportOptions::default(), 0).unwrap();
        assert!(!text.contains("print-of"), "{text}");
    }

    #[test]
    fn sync_never_changes_a_server() {
        use crate::sync_scope::with_portable;
        let own = own_computer();
        let mut values = BTreeMap::new();
        for path in [
            "catalogs.servers",
            "catalogs.servers.home-shelf",
            "catalogs.servers.home-shelf.catalog",
            "catalogs.servers.home-shelf.catalog_origin",
        ] {
            values.insert(
                path.to_owned(),
                serde_json::json!("http://shelf.example.org/"),
            );
        }
        let (after, changed) = with_portable(&own, &values);
        assert!(changed.is_empty(), "{changed:?}");
        assert_eq!(after.catalogs.servers, own.catalogs.servers);
    }

    #[test]
    fn a_lost_origin_turns_its_consents_off() {
        let mut s = CatalogServer {
            home: true,
            plain_http_allowed: true,
            check_new: true,
            ca_file: "D:/certs/own.pem".into(),
            address_is_secret: true,
            key_segment: 3,
            sync_home: true,
            sync_send_titles: true,
            catalog_origin: "print".into(),
            ..CatalogServer::default()
        };
        s.catalog_origin_lost();
        assert!(!s.home && !s.plain_http_allowed && !s.check_new && s.ca_file.is_empty());
        assert!(s.digest_used, "the weaker sign-in is not invited");
        assert!(!s.address_is_secret && s.key_segment == 0);
        assert_eq!(s.catalog_origin, "print", "held until the reader answers");
        assert!(
            s.sync_home && s.sync_send_titles,
            "the other address keeps its own"
        );
        s.username = "ada".into();
        s.sync_same_login = true;
        s.sync_origin_lost();
        assert!(!s.sync_home && !s.sync_send_titles && s.sync_digest_used);
        assert!(!s.sync_same_login, "the catalog's password stays home");
        assert_eq!(s.sync_username, "ada");
    }
}
