//! Downloading books from a catalog, in the terminal reader and the app
//! alike (beta 7, Part E of the catalogs spec, D6's download actions and
//! Part F's refusals, with R5 and R10).
//!
//! - **Where (E1, R10):** each server's own folder (`catalogs.folder`, a
//!   subfolder per server id, or the server's own folder). On the first
//!   download that folder is added to the library folders, with one line
//!   saying so; when the downloads folder changed, the old one stays in
//!   the library and that is said too.
//! - **Which format (E2):** "Download and read" takes the first format of
//!   the reader's `catalogs.formats` that the entry offers, and names it
//!   when there was a choice. A format textweaver cannot read is saved
//!   only after "Save the MOBI file anyway? y or n". A protected, borrowed
//!   or sold book, and a comic by pages, are never downloaded, and the
//!   reason is said.
//! - **The name (E3, R5)** is textweaver's own ([`name`]), never the
//!   server's; a clash is numbered, never written over. The same entry
//!   from the same server again: "Already downloaded: Moby-Dick. Opening
//!   it."
//! - **Safety (E4, R5)** is in [`fetch`]: a partial file in the server
//!   folder's own `.textweaver` folder, the file's leading bytes checked
//!   against the format offered ([`sniff`]), refused in words on a
//!   mismatch, moved into place only when whole, its resolved folder
//!   checked. A resume uses only the validator the server gave.
//! - **The queue (E6):** one download at a time per server, through the
//!   server's one gate, and at most two at a time in all. "Downloads"
//!   lists them, each row led by its state in words; Enter starts, tries
//!   again or reads; Delete removes a row that is not running; Escape on a
//!   running row asks before stopping it. Progress is said at each tenth,
//!   at the Progress importance. Waiting downloads are saved in the state
//!   folder and offered again at the next start, never started by
//!   themselves; closing textweaver with one running asks first.
//! - **The record (E5, R10)** beside the books ([`record`]): where each
//!   book came from and its own sync choice, by file name. Browsing's rows
//!   read it ([`App::catalog_download_local`]).
//!
//! Everything a request needs comes from the saved servers
//! (crate::catalog_servers) at the moment it starts: the client from
//! [`App::catalog_client`], checked against the server's epoch, the
//! address built with [`crate::catalog_browse::address_of`]. A download
//! chosen under one epoch is never started under another; a changed
//! server drops its waiting downloads. The questions (an unencrypted
//! link, a private address, a password) are asked for each server, and a
//! yes holds for that server only. Nothing shows, logs or stores an
//! address: only the stored form of a link, and a host name.

mod fetch;
mod name;
mod record;
mod sniff;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use textweaver_catalog::{Entry, Format, Link, Local, Rel, SecretLink, clean_text, isolate};
use textweaver_keymap::ActionId;
use textweaver_lexicon::args;

use crate::app::{App, ListKind};
use crate::catalog_http::{Cancel, Client, Failure, Reason, Request, Resume};
use crate::catalog_servers::{Answer, ConfigProblem, Endpoint};
use crate::command::{Command, Confirm, Effect};
use crate::list_model::ListKey;

pub(crate) use record::{Book, OWN_DIR};

use fetch::Event;
use record::Known;

/// The most downloads running at once, in all servers (E6).
const MOST_AT_ONCE: usize = 2;

/// A download this large asks first (E4's 500 MB question).
const LARGE_BYTES: u64 = 500 * 1024 * 1024;

/// The waiting downloads' file, in the state folder.
const QUEUE_FILE: &str = "catalog-downloads.json";

/// The most rows the Downloads list keeps; the oldest finished go first.
const MOST_ROWS: usize = 200;

/// The longest title kept for a row.
const TITLE_MAX: usize = 120;

/// The folder partial downloads are kept in, in [`OWN_DIR`].
const PARTIAL_DIR: &str = "partial";

/// The commands this module runs.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const COMMANDS: &[ActionId] = &[ActionId::CatalogDownloads];

/// The handler of `action`, when it is one of [`COMMANDS`].
pub(crate) fn handler(action: ActionId) -> Option<crate::menu::Handler> {
    match action {
        ActionId::CatalogDownloads => Some(App::catalog_downloads_command),
        _ => None,
    }
}

/// A download as it is saved between runs: no address, only the link's
/// stored form.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    server: String,
    server_name: String,
    entry: String,
    title: String,
    authors: Vec<String>,
    updated: Option<String>,
    link: String,
    media: String,
    length: Option<u64>,
    sample: bool,
    later: bool,
    /// What the server's address and user were when it was chosen: a
    /// hash, never the address.
    mark: String,
    /// The validator the server gave for the bytes kept.
    validator: Option<String>,
}

/// The waiting downloads' file.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct QueueFile {
    version: u32,
    waiting: Vec<Saved>,
    /// The last downloads folder added to the library.
    library_folder: Option<PathBuf>,
}

/// A download under way.
struct Run {
    rx: Receiver<Event>,
    cancel: Cancel,
    client: Arc<Client>,
    kept: u64,
    total: Option<u64>,
    /// Tenths already said.
    said: u64,
}

/// What a download needs before it can go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    Nothing,
    /// The reader's password for its server.
    Password,
    /// The reader's answer for its server's changed address.
    Address,
    /// Nothing helps: the server changed since the book was chosen.
    Stale,
}

/// Where a download is.
enum State {
    Waiting,
    /// A question about it is open or waiting to be asked.
    Asking,
    /// Saved from last time, started only on Enter.
    Held,
    Running(Run),
    Done(PathBuf),
    /// A file textweaver cannot open, saved on the reader's yes.
    Saved(PathBuf),
    Failed(String, Need),
    Stopped,
}

impl State {
    fn finished(&self) -> bool {
        matches!(
            self,
            State::Done(_) | State::Saved(_) | State::Failed(..) | State::Stopped
        )
    }

    /// Saved for the next start.
    fn kept(&self) -> bool {
        matches!(
            self,
            State::Waiting | State::Asking | State::Held | State::Running(_)
        )
    }
}

/// One download.
struct Item {
    id: u64,
    book: Saved,
    format: Format,
    read: bool,
    /// The server's epoch when it was chosen; `None` until it is started
    /// again after a restart.
    epoch: Option<u64>,
    state: State,
    /// The document open when it was chosen.
    opened_then: Option<PathBuf>,
}

/// A yes-or-no question of this module.
enum Ask {
    /// A large file, before it is queued.
    Large(Box<Item>),
    /// A format textweaver cannot open, before it is queued.
    SaveOnly(Box<Item>),
    /// An `http` link from an `https` catalog.
    PlainLink(u64),
    /// A link into the reader's own network.
    PrivateLink(u64, String),
    /// The server's own address is private.
    Home(u64, String),
    /// Signing in without encryption.
    PlainHttp(u64),
    /// Stop a running download.
    Cancel(u64),
    /// Stop the running downloads and close.
    Quit,
}

impl Ask {
    fn item(&self) -> Option<u64> {
        match self {
            Ask::PlainLink(i)
            | Ask::PrivateLink(i, _)
            | Ask::Home(i, _)
            | Ask::PlainHttp(i)
            | Ask::Cancel(i) => Some(*i),
            Ask::Large(_) | Ask::SaveOnly(_) | Ask::Quit => None,
        }
    }
}

/// What the reader was looking at when a question came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Back {
    Nothing,
    Catalog,
    Downloads,
}

/// A row of the Downloads list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Item(u64),
    ClearFinished,
}

/// A record read for browsing's rows, with the time its file changed.
type Cached = (Option<std::time::SystemTime>, Arc<record::Record>);

/// The downloads' state, in [`App`].
#[derive(Default)]
pub(crate) struct Downloads {
    items: Vec<Item>,
    next: u64,
    question: Option<(Ask, String, Back)>,
    asks: VecDeque<Ask>,
    /// Password questions waiting, by server.
    passwords: VecDeque<String>,
    loaded: bool,
    library_folder: Option<PathBuf>,
    rows: Vec<Row>,
    /// Records read for browsing's rows, by folder.
    records: Mutex<HashMap<PathBuf, Cached>>,
    /// Closing was answered: no question again.
    quitting: bool,
    /// A test's full disk.
    #[cfg(test)]
    pub(crate) room: Option<u64>,
}

/// `bytes` in whole megabytes, rounded.
fn megabytes(bytes: u64) -> u64 {
    (bytes + 524_288) / 1_048_576
}

/// The name of a format in the `catalogs.formats` setting.
fn format_key(f: &Format) -> &'static str {
    match f {
        Format::Epub | Format::Kepub => "epub",
        Format::Daisy => "daisy",
        Format::Pdf => "pdf",
        Format::Html => "html",
        Format::Text => "text",
        Format::Markdown => "markdown",
        Format::Docx => "docx",
        Format::Odt => "odt",
        Format::Rtf => "rtf",
        Format::Zip => "zip",
        _ => "",
    }
}

/// The index in [`Entry::downloads`] "Download and read" takes: the first
/// of `prefs` offered, else the first textweaver reads, else the first.
fn best(entry: &Entry, prefs: &[String]) -> Option<usize> {
    let downloads = entry.downloads();
    let readable = |l: &&Link| l.format().is_some_and(|f| f.readable());
    for p in prefs {
        let p = p.trim().to_lowercase();
        if let Some(i) = downloads
            .iter()
            .position(|l| readable(l) && l.format().is_some_and(|f| format_key(&f) == p))
        {
            return Some(i);
        }
    }
    downloads
        .iter()
        .position(readable)
        .or((!downloads.is_empty()).then_some(0))
}

/// After the reader typed a password the saved servers asked for: the
/// server's downloads that waited on it go on.
fn after_password(app: &mut App, id: &str, _: Endpoint) -> Vec<Effect> {
    app.catalog_downloads_retry_server(id, Need::Password)
}

/// After the reader answered for a changed address.
fn after_address(app: &mut App, id: &str, _: Endpoint) -> Vec<Effect> {
    app.catalog_downloads_retry_server(id, Need::Address)
}

impl App {
    // ---- What other modules call ----

    /// What this computer knows of a book's row (R8), from the record
    /// beside the books: browsing's `catalog_local`.
    pub(crate) fn catalog_download_local(&self, server: &str, entry: &Entry) -> Local {
        let Some(folder) = self.catalog_download_folder(server) else {
            return Local::None;
        };
        let record = self.catalog_download_record(&folder);
        match record.known(&folder, server, &entry.id, entry.updated.as_deref()) {
            Known::No => Local::None,
            Known::Here => Local::Downloaded,
            Known::Older => Local::NewerCopy,
        }
    }

    /// The record of the book at `path`, if textweaver downloaded it: for
    /// position sync (lane 5), which server it came from and its own sync
    /// choice.
    #[allow(dead_code)]
    pub(crate) fn catalog_book_record(&self, path: &Path) -> Option<Book> {
        let folder = path.parent()?;
        let name = path.file_name()?.to_str()?;
        record::load(folder).books.get(name).cloned()
    }

    /// Sets the book at `path`'s own sync choice (empty, `off`, or a
    /// server id) in its record. False when it has no record, or it could
    /// not be saved.
    #[allow(dead_code)]
    pub(crate) fn catalog_set_book_sync(&mut self, path: &Path, sync: &str) -> bool {
        let (Some(folder), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str()))
        else {
            return false;
        };
        let mut r = record::load(folder);
        let Some(book) = r.books.get_mut(name) else {
            return false;
        };
        book.sync = clean_text(sync, 128);
        let saved = record::save(folder, &r).is_ok();
        self.catalog_download_record_changed(folder);
        saved
    }

    /// Server `id` changed (an edit, Sign out, a consent taken back, or
    /// forgetting it): its downloads under way stop, and those waiting are
    /// dropped, since they were chosen under what it was.
    pub(crate) fn catalog_downloads_server_changed(&mut self, id: &str) {
        let mut dropped = false;
        let d = &mut self.catalog_downloads;
        for item in d.items.iter_mut().filter(|i| i.book.server == id) {
            if let State::Running(run) = &item.state {
                run.cancel.store(true, Ordering::Relaxed);
                dropped = true;
            }
            if item.state.kept() {
                dropped = true;
            }
        }
        d.items.retain(|i| {
            i.book.server != id
                || !(i.state.kept()
                    || matches!(i.state, State::Failed(_, Need::Password | Need::Address)))
        });
        d.asks.retain(|a| match a {
            Ask::Large(i) | Ask::SaveOnly(i) => i.book.server != id,
            _ => true,
        });
        d.passwords.retain(|s| s != id);
        let ids: Vec<u64> = d.items.iter().map(|i| i.id).collect();
        d.asks.retain(|a| a.item().is_none_or(|i| ids.contains(&i)));
        if d.question.as_ref().is_some_and(|(a, _, _)| {
            a.item().is_some_and(|i| !ids.contains(&i))
                || matches!(a, Ask::Large(i) | Ask::SaveOnly(i) if i.book.server == id)
        }) {
            d.question = None;
        }
        if dropped {
            self.catalog_downloads_save();
            let name = self.catalog_server_name(id);
            let m = self.msg_args("catalog-downloads-dropped", &args!["server" => name]);
            self.note(&m);
        }
    }

    /// Server `id` is forgotten (R9): its downloads go, from the list and
    /// the saved queue, and its id leaves every book's own sync choice.
    /// The books and their record stay.
    pub(crate) fn catalog_downloads_forget(&mut self, id: &str) {
        self.catalog_downloads_server_changed(id);
        self.catalog_downloads.items.retain(|i| i.book.server != id);
        self.catalog_downloads_save();
        for folder in self.catalog_download_folders() {
            let mut r = record::load(&folder);
            if r.forget_sync(id) {
                let _ = record::save(&folder, &r);
                self.catalog_download_record_changed(&folder);
            }
        }
    }

    /// Closing textweaver: with a download running, asks first (R5).
    /// `None` when nothing runs, or the reader already answered.
    pub(crate) fn catalog_downloads_quit_ask(&mut self) -> Option<Vec<Effect>> {
        if self.catalog_downloads.quitting {
            return None;
        }
        let title = self
            .catalog_downloads
            .items
            .iter()
            .find(|i| matches!(i.state, State::Running(_)))
            .map(|i| i.book.title.clone())?;
        let q = self.msg_args("catalog-download-running-ask", &args!["title" => title]);
        Some(self.catalog_download_present(Ask::Quit, q))
    }

    /// True while a question of this module is open.
    pub(crate) fn catalog_download_question_open(&self) -> bool {
        self.catalog_downloads.question.is_some()
    }

    // ---- Choosing a download ----

    /// A book's download chosen in a catalog (D6): `link` indexes
    /// [`Entry::downloads`] (or [`Entry::samples`] when `sample`), `None`
    /// for the best format; `read` opens it when whole, else it joins the
    /// reading queue. `None` when the catalog's list is to be shown again;
    /// else the effects of a question, or of the book opening.
    pub(crate) fn catalog_download_chosen(
        &mut self,
        server: &str,
        entry: &Entry,
        link: Option<usize>,
        sample: bool,
        read: bool,
    ) -> Option<Vec<Effect>> {
        let title = isolate(&clean_text(&entry.title, TITLE_MAX));
        let Some(folder) = self.catalog_download_folder(server) else {
            let m = self.msg("catalog-download-no-folder");
            self.error(&m);
            return None;
        };
        let chosen: Option<Link> = if sample {
            entry.samples().get(link.unwrap_or(0)).map(|l| (*l).clone())
        } else {
            let downloads = entry.downloads();
            let i = link.or_else(|| best(entry, &self.settings.catalogs.formats));
            i.and_then(|i| downloads.get(i)).map(|l| (*l).clone())
        };
        let Some(chosen) = chosen else {
            let comic = entry.links.iter().any(|l| l.rel == Rel::PageStream);
            let id = match entry.state() {
                Some(textweaver_catalog::BookState::Protected(_)) => "catalog-book-protected",
                Some(textweaver_catalog::BookState::Borrow) => "catalog-book-borrow",
                Some(textweaver_catalog::BookState::Buy(_)) => "catalog-book-buy",
                Some(textweaver_catalog::BookState::Subscribe) => "catalog-book-subscribe",
                _ if comic => "catalog-comic-pages",
                _ => "catalog-download-none",
            };
            let m = self.msg_args(id, &args!["title" => title.as_str()]);
            self.error(&m);
            return None;
        };
        // Never a protected file, and never a comic by pages (Part F).
        if chosen.protection().is_some() {
            let m = self.msg_args("catalog-book-protected", &args!["title" => title.as_str()]);
            self.error(&m);
            return None;
        }
        let essence = chosen
            .media_type
            .as_ref()
            .map(|m| m.essence.clone())
            .unwrap_or_default();
        let format = chosen
            .format()
            .unwrap_or_else(|| Format::Other(essence.clone()));
        if format == Format::ComicPages || chosen.rel == Rel::PageStream {
            let m = self.msg("catalog-comic-pages");
            self.error(&m);
            return None;
        }
        // The same book again (E3).
        if !sample {
            let r = self.catalog_download_record(&folder);
            match r.known(&folder, server, &entry.id, entry.updated.as_deref()) {
                Known::Here => {
                    let path = r
                        .find(&folder, server, &entry.id)
                        .map(|(n, _)| folder.join(n));
                    if read && let Some(path) = path {
                        let m = self
                            .msg_args("catalog-download-exists", &args!["title" => title.as_str()]);
                        self.tell(&m);
                        return Some(self.dispatch_inner(Command::Open(path)));
                    }
                    let m = self.msg_args(
                        "catalog-download-exists-later",
                        &args!["title" => title.as_str()],
                    );
                    self.tell(&m);
                    return None;
                }
                Known::Older => {
                    let name = self.catalog_server_name(server);
                    let m = self.msg_args(
                        "catalog-download-newer",
                        &args!["title" => title.as_str(), "server" => name],
                    );
                    self.note(&m);
                }
                Known::No => {}
            }
        }
        let busy = self.catalog_downloads.items.iter().any(|i| {
            i.book.server == server
                && i.book.entry == entry.id
                && i.book.sample == sample
                && i.state.kept()
        });
        if busy {
            let m = self.msg_args(
                "catalog-download-already-queued",
                &args!["title" => title.as_str()],
            );
            self.tell(&m);
            return None;
        }
        let limit = self.settings.catalogs.largest_download_bytes();
        if let Some(len) = chosen.length.filter(|&l| l > limit) {
            let m = self.msg_args(
                "catalog-download-too-large",
                &args!["title" => title.as_str(), "size" => megabytes(len)],
            );
            self.error(&m);
            return None;
        }
        let opened_then = self.catalog_download_current();
        let item = Item {
            id: 0,
            book: Saved {
                server: server.to_owned(),
                server_name: self.catalog_server_name(server),
                entry: entry.id.clone(),
                title: clean_text(&entry.title, TITLE_MAX),
                authors: entry.authors.iter().take(3).cloned().collect(),
                updated: entry.updated.clone(),
                link: chosen.href.stored(),
                media: essence,
                length: chosen.length,
                sample,
                later: !read,
                mark: self.catalog_download_mark(server),
                validator: None,
            },
            format: format.clone(),
            read,
            epoch: Some(self.catalog_server_epoch(server)),
            state: State::Waiting,
            opened_then,
        };
        // A choice of formats is named (E2).
        let named = link.is_none() && !sample && entry.downloads().len() > 1;
        if !format.readable() {
            let q = self.msg_args(
                "catalog-unreadable-format-ask",
                &args!["format" => format.name()],
            );
            return Some(self.catalog_download_present(Ask::SaveOnly(Box::new(item)), q));
        }
        if item.book.length.is_some_and(|l| l > LARGE_BYTES) {
            return Some(self.catalog_download_ask_large(item));
        }
        self.catalog_download_queue(item, named);
        None
    }

    /// Asks before a download over 500 megabytes.
    fn catalog_download_ask_large(&mut self, item: Item) -> Vec<Effect> {
        let size = megabytes(item.book.length.unwrap_or(0));
        let q = self.msg_args(
            "catalog-download-large-ask",
            &args!["size" => size, "title" => item.book.title.as_str()],
        );
        self.catalog_download_present(Ask::Large(Box::new(item)), q)
    }

    /// Puts `item` in the queue and starts what can start.
    fn catalog_download_queue(&mut self, mut item: Item, named: bool) {
        let d = &mut self.catalog_downloads;
        d.next += 1;
        item.id = d.next;
        let title = isolate(&item.book.title);
        let waits = !self.catalog_download_can_start(&item.book.server);
        let m = if waits {
            self.msg_args("catalog-download-queued", &args!["title" => title])
        } else if named {
            self.msg_args(
                "catalog-download-started-format",
                &args!["title" => title, "format" => item.format.name()],
            )
        } else {
            self.msg_args("catalog-download-started", &args!["title" => title])
        };
        self.catalog_downloads.items.push(item);
        self.catalog_downloads_trim();
        self.note(&m);
        self.catalog_downloads_save();
        self.catalog_downloads_pump();
    }

    /// True when a download of server `id` may start now.
    fn catalog_download_can_start(&self, id: &str) -> bool {
        let running = |i: &&Item| matches!(i.state, State::Running(_));
        let items = &self.catalog_downloads.items;
        items.iter().filter(running).count() < MOST_AT_ONCE
            && !items.iter().filter(running).any(|i| i.book.server == id)
    }

    /// The document open now.
    fn catalog_download_current(&self) -> Option<PathBuf> {
        self.session.as_ref().and_then(|s| s.doc.meta.path.clone())
    }

    /// Server `id`'s folder for books, when textweaver has a data folder.
    fn catalog_download_folder(&self, id: &str) -> Option<PathBuf> {
        let paths = self.paths.as_ref()?;
        self.settings.catalogs.server_folder_in(paths, id)
    }

    /// Every folder a record may be in: each saved server's, and each
    /// subfolder of the downloads folder.
    fn catalog_download_folders(&self) -> Vec<PathBuf> {
        let Some(paths) = self.paths.as_ref() else {
            return Vec::new();
        };
        let mut out: Vec<PathBuf> = self
            .settings
            .catalogs
            .servers
            .keys()
            .filter_map(|id| self.settings.catalogs.server_folder_in(paths, id))
            .collect();
        if let Ok(dir) = std::fs::read_dir(self.settings.catalogs.folder_in(paths)) {
            for e in dir.flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    out.push(e.path());
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// The record of `folder`, read again only when its file changed.
    fn catalog_download_record(&self, folder: &Path) -> Arc<record::Record> {
        let file = record::file_in(folder);
        let changed = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        let mut cache = self
            .catalog_downloads
            .records
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if let Some((when, r)) = cache.get(folder)
            && *when == changed
            && changed.is_some()
        {
            return Arc::clone(r);
        }
        let r = Arc::new(record::load(folder));
        if cache.len() > 64 {
            cache.clear();
        }
        cache.insert(folder.to_owned(), (changed, Arc::clone(&r)));
        r
    }

    /// Forgets the record of `folder` read before, after a write.
    fn catalog_download_record_changed(&self, folder: &Path) {
        self.catalog_downloads
            .records
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(folder);
    }

    /// What server `id`'s address and user are now, as a hash: a saved
    /// download is started again only under the same.
    fn catalog_download_mark(&self, id: &str) -> String {
        let Some(entry) = self.catalog_server(id) else {
            return String::new();
        };
        let where_ = match self.catalog_server_config(id, Endpoint::Catalog) {
            Ok(c) if c.address.is_secret() => {
                let scheme = if c.address.is_https() {
                    "https"
                } else {
                    "http"
                };
                format!("{scheme}://{}:{}", c.address.host(), c.address.port())
            }
            _ => entry.catalog.trim().to_owned(),
        };
        name::short_hash(&format!("{where_}\n{}", entry.username))
    }

    // ---- The queue ----

    /// The waiting downloads' file.
    fn catalog_downloads_file(&self) -> Option<PathBuf> {
        Some(self.paths.as_ref()?.state_dir().join(QUEUE_FILE))
    }

    /// Saves the downloads to start again next time.
    fn catalog_downloads_save(&mut self) {
        let Some(file) = self.catalog_downloads_file() else {
            return;
        };
        let d = &self.catalog_downloads;
        let q = QueueFile {
            version: 1,
            waiting: d
                .items
                .iter()
                .filter(|i| i.state.kept())
                .map(|i| i.book.clone())
                .collect(),
            library_folder: d.library_folder.clone(),
        };
        let Ok(text) = serde_json::to_string_pretty(&q) else {
            return;
        };
        if let Some(dir) = file.parent()
            && let Err(e) = std::fs::create_dir_all(dir)
        {
            log::warn!("catalog downloads: not saved ({:?})", e.kind());
            return;
        }
        if textweaver_store::atomic_write(&file, text.as_bytes()).is_err() {
            log::warn!("catalog downloads: not saved");
        }
    }

    /// Reads the downloads saved last time, held until the reader starts
    /// them, and says how many wait.
    fn catalog_downloads_load(&mut self) {
        self.catalog_downloads.loaded = true;
        let Some(file) = self.catalog_downloads_file() else {
            return;
        };
        let fits =
            std::fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= record::MAX_BYTES);
        if !fits {
            return;
        }
        let Ok(q) = std::fs::read_to_string(&file)
            .map_err(|_| ())
            .and_then(|t| serde_json::from_str::<QueueFile>(&t).map_err(|_| ()))
        else {
            log::warn!("catalog downloads: the saved list is not readable");
            return;
        };
        self.catalog_downloads.library_folder = q.library_folder;
        let mut n = 0usize;
        for mut book in q.waiting.into_iter().take(MOST_ROWS) {
            if SecretLink::from_stored(&book.link).is_none()
                || self.catalog_server(&book.server).is_none()
            {
                continue;
            }
            book.title = clean_text(&book.title, TITLE_MAX);
            book.server_name = clean_text(&book.server_name, TITLE_MAX);
            let format = Format::from_essence(&book.media)
                .unwrap_or_else(|| Format::Other(book.media.clone()));
            let d = &mut self.catalog_downloads;
            d.next += 1;
            d.items.push(Item {
                id: d.next,
                read: !book.later,
                book,
                format,
                epoch: None,
                state: State::Held,
                opened_then: None,
            });
            n += 1;
        }
        if n > 0 {
            let m = self.msg_args("catalog-downloads-waiting", &args!["count" => n]);
            self.note(&m);
        }
    }

    /// Keeps the list within [`MOST_ROWS`]: the oldest finished go.
    fn catalog_downloads_trim(&mut self) {
        let items = &mut self.catalog_downloads.items;
        while items.len() > MOST_ROWS {
            match items.iter().position(|i| i.state.finished()) {
                Some(i) => {
                    items.remove(i);
                }
                None => break,
            }
        }
    }

    /// Starts each waiting download whose server is free, within
    /// [`MOST_AT_ONCE`].
    fn catalog_downloads_pump(&mut self) {
        loop {
            let next = self
                .catalog_downloads
                .items
                .iter()
                .find(|i| {
                    matches!(i.state, State::Waiting)
                        && self.catalog_download_can_start(&i.book.server)
                })
                .map(|i| i.id);
            let Some(id) = next else {
                return;
            };
            self.catalog_download_start(id);
        }
    }

    fn item_mut(&mut self, id: u64) -> Option<&mut Item> {
        self.catalog_downloads.items.iter_mut().find(|i| i.id == id)
    }

    fn item(&self, id: u64) -> Option<&Item> {
        self.catalog_downloads.items.iter().find(|i| i.id == id)
    }

    /// Marks download `id` failed with `message`.
    fn catalog_download_fail(&mut self, id: u64, message: String, need: Need) {
        if let Some(item) = self.item_mut(id) {
            item.state = State::Failed(message, need);
        }
    }

    /// Starts download `id`: everything from the saved servers now, under
    /// the epoch it was chosen in.
    fn catalog_download_start(&mut self, id: u64) {
        let Some(item) = self.item(id) else {
            return;
        };
        let server = item.book.server.clone();
        let name = self.catalog_server_name(&server);
        let stale = self.catalog_server(&server).is_none()
            || item.epoch != Some(self.catalog_server_epoch(&server));
        if stale {
            let m = self.msg_args("catalog-download-stale", &args!["server" => name]);
            self.catalog_download_fail(id, m, Need::Stale);
            return;
        }
        // A changed address waits for the reader's answer: nothing is sent.
        if matches!(
            self.catalog_server_config(&server, Endpoint::Catalog),
            Err(ConfigProblem::AddressChanged)
        ) {
            let m = self.msg_args("catalog-address-changed", &args!["server" => name]);
            self.catalog_download_fail(id, m, Need::Address);
            return;
        }
        let (client, prefix) = match self.catalog_client(&server) {
            Ok(c) => c,
            Err(m) => {
                self.catalog_download_fail(id, m, Need::Nothing);
                return;
            }
        };
        // Opening it may have opened it afresh: still the same epoch.
        let Some(item) = self.item(id) else {
            return;
        };
        if item.epoch != Some(self.catalog_server_epoch(&server)) {
            let m = self.msg_args("catalog-download-stale", &args!["server" => name]);
            self.catalog_download_fail(id, m, Need::Stale);
            return;
        }
        let address = SecretLink::from_stored(&item.book.link)
            .and_then(|l| crate::catalog_browse::address_of(client.server(), prefix.as_ref(), &l));
        let (Some(address), Some(folder)) = (address, self.catalog_download_folder(&server)) else {
            let m = self.msg_args("catalog-link-refused", &args!["server" => name]);
            self.catalog_download_fail(id, m, Need::Nothing);
            return;
        };
        let key = name::short_hash(&format!(
            "{}\n{}\n{}\n{}",
            item.book.server, item.book.entry, item.book.link, item.book.sample
        ));
        let partial = folder
            .join(OWN_DIR)
            .join(PARTIAL_DIR)
            .join(format!("{key}.part"));
        let from = std::fs::metadata(&partial).map_or(0, |m| m.len());
        let resume = item
            .book
            .validator
            .clone()
            .filter(|v| !v.is_empty() && from > 0)
            .map(|validator| Resume { from, validator });
        let limit = self.settings.catalogs.largest_download_bytes();
        let cancel = Cancel::default();
        let request = Request::book(address, limit).cancel(Arc::clone(&cancel));
        let base = name::base_name(&item.book.title, &item.book.authors, &item.book.entry);
        let job = fetch::Job {
            client: Arc::clone(&client),
            request,
            resume,
            partial,
            folder,
            base,
            ext: name::extension(&item.format, &item.book.media),
            offered: item.format.clone(),
            stated: item.book.length,
            #[cfg(test)]
            room: self.catalog_downloads.room,
            #[cfg(not(test))]
            room: None,
            wake: self.waker_slot(),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("textweaver-catalog-download".into())
            .spawn(move || fetch::run(job, &tx));
        if spawned.is_err() {
            let m = self.msg("catalog-reason-not-saved");
            self.catalog_download_fail(id, m, Need::Nothing);
            return;
        }
        if let Some(item) = self.item_mut(id) {
            item.state = State::Running(Run {
                rx,
                cancel,
                client,
                kept: 0,
                total: None,
                said: 0,
            });
        }
    }

    // ---- The tick ----

    /// Reads the downloads under way, starts those that can start, and
    /// asks a question that waited. Shows the Downloads list again when it
    /// is open and anything changed.
    pub(crate) fn catalog_downloads_tick(&mut self, _now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        if !self.catalog_downloads.loaded {
            self.catalog_downloads_load();
        }
        let mut changed = false;
        let running: Vec<u64> = self
            .catalog_downloads
            .items
            .iter()
            .filter(|i| matches!(i.state, State::Running(_)))
            .map(|i| i.id)
            .collect();
        for id in running {
            changed |= self.catalog_download_poll(id, &mut effects);
        }
        if changed {
            self.catalog_downloads_save();
            self.catalog_downloads_pump();
        }
        effects.extend(self.catalog_downloads_next_question());
        if changed && self.list == Some(ListKind::CatalogDownloads) && self.list_model.is_some() {
            self.list_reshow_quiet = true;
            effects.extend(self.catalog_downloads_show(None));
        }
        effects
    }

    /// Reads download `id`'s news. True when its state changed.
    fn catalog_download_poll(&mut self, id: u64, effects: &mut Vec<Effect>) -> bool {
        // A server changed since the download started: it stops.
        let stale = self.item(id).is_some_and(|i| {
            self.catalog_server(&i.book.server).is_none()
                || i.epoch != Some(self.catalog_server_epoch(&i.book.server))
        });
        if stale && let Some(State::Running(run)) = self.item(id).map(|i| &i.state) {
            run.cancel.store(true, Ordering::Relaxed);
            let server = self
                .item(id)
                .map(|i| i.book.server.clone())
                .unwrap_or_default();
            let name = self.catalog_server_name(&server);
            let m = self.msg_args("catalog-download-stale", &args!["server" => name]);
            self.catalog_download_fail(id, m, Need::Stale);
            return true;
        }
        let mut events = Vec::new();
        let mut ended = false;
        if let Some(State::Running(run)) = self.item(id).map(|i| &i.state) {
            loop {
                match run.rx.try_recv() {
                    Ok(e) => events.push(e),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        ended = true;
                        break;
                    }
                }
            }
        }
        let mut changed = false;
        for e in events {
            changed |= self.catalog_download_event(id, e, effects);
        }
        if ended
            && self
                .item(id)
                .is_some_and(|i| matches!(i.state, State::Running(_)))
        {
            let m = self.msg("catalog-reason-other");
            self.catalog_download_fail(id, m, Need::Nothing);
            changed = true;
        }
        changed
    }

    /// One event of download `id`.
    fn catalog_download_event(&mut self, id: u64, event: Event, effects: &mut Vec<Effect>) -> bool {
        match event {
            Event::Opened { validator, total } => {
                if let Some(item) = self.item_mut(id) {
                    item.book.validator = validator;
                    if let State::Running(run) = &mut item.state {
                        run.total = total.or(item.book.length);
                    }
                }
                // The validator is kept for a resume after a restart.
                self.catalog_downloads_save();
                false
            }
            Event::Progress(kept) => {
                let mut say = None;
                if let Some(item) = self.item_mut(id)
                    && let State::Running(run) = &mut item.state
                {
                    run.kept = kept;
                    if let Some(total) = run.total.filter(|&t| t > 0) {
                        let tenth = (kept.min(total) * 10 / total).min(9);
                        if tenth > run.said {
                            run.said = tenth;
                            say = Some((tenth * 10, item.book.title.clone()));
                        }
                    }
                }
                if let Some((percent, title)) = say {
                    let m = self.msg_args(
                        "catalog-download-progress",
                        &args!["percent" => percent, "title" => isolate(&title)],
                    );
                    self.say_progress(&m);
                }
                self.list == Some(ListKind::CatalogDownloads)
            }
            Event::Done { path, size } => {
                self.catalog_download_done(id, path, size, effects);
                true
            }
            Event::NotABook(seen) => {
                let title = self
                    .item(id)
                    .map(|i| isolate(&i.book.title))
                    .unwrap_or_default();
                let kind = self.msg(sniff::kind_id(seen));
                let m = self.msg_args(
                    "catalog-download-not-a-book",
                    &args!["title" => title, "kind" => kind],
                );
                self.error(&m);
                if let Some(item) = self.item_mut(id) {
                    item.book.validator = None;
                }
                self.catalog_download_fail(id, m, Need::Nothing);
                true
            }
            Event::Failed(f) => {
                self.catalog_download_failed(id, f);
                true
            }
            Event::NotSaved => {
                let title = self
                    .item(id)
                    .map(|i| isolate(&i.book.title))
                    .unwrap_or_default();
                let reason = self.msg("catalog-reason-not-saved");
                let m = self.msg_args(
                    "catalog-download-failed",
                    &args!["title" => title, "reason" => reason.as_str()],
                );
                self.error(&m);
                self.catalog_download_fail(id, reason, Need::Nothing);
                true
            }
        }
    }

    /// Download `id` is whole and in its place.
    fn catalog_download_done(
        &mut self,
        id: u64,
        path: PathBuf,
        size: u64,
        effects: &mut Vec<Effect>,
    ) {
        let Some(item) = self.item(id) else {
            return;
        };
        let server = item.book.server.clone();
        let client = match &item.state {
            State::Running(run) => Some(Arc::clone(&run.client)),
            _ => None,
        };
        let book = Book {
            server: server.clone(),
            server_name: item.book.server_name.clone(),
            entry: item.book.entry.clone(),
            link: item.book.link.clone(),
            updated: item.book.updated.clone(),
            format: item.book.media.clone(),
            size,
            title: item.book.title.clone(),
            sync: String::new(),
        };
        let readable = item.format.readable();
        let (read, later, opened_then) = (item.read, item.book.later, item.opened_then.clone());
        let title = isolate(&item.book.title);
        // What the server learned (a sign-in that worked, Digest) goes to
        // the saved servers.
        if let Some(client) = client {
            self.catalog_learned(&server, Endpoint::Catalog, &client);
        }
        if let (Some(folder), Some(name)) =
            (path.parent(), path.file_name().and_then(|n| n.to_str()))
        {
            let mut r = record::load(folder);
            r.books.insert(name.to_owned(), book);
            if let Err(e) = record::save(folder, &r) {
                log::warn!("catalog record: not saved ({:?})", e.kind());
            }
            self.catalog_download_record_changed(folder);
        }
        if let Some(item) = self.item_mut(id) {
            item.state = if readable {
                State::Done(path.clone())
            } else {
                State::Saved(path.clone())
            };
        }
        self.catalog_download_in_library(&server);
        if !readable {
            let folder = path
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let m = self.msg_args(
                "catalog-download-done",
                &args!["title" => title, "folder" => folder],
            );
            self.tell(&m);
            return;
        }
        if later || !read {
            if let Some(paths) = &self.paths {
                self.writer.send(crate::writer::Job::Queue {
                    library_file: paths.library_file(),
                    path: path.clone(),
                    add: true,
                });
            }
            let m = self.msg_args("catalog-download-later-done", &args!["title" => title]);
            self.tell(&m);
            return;
        }
        // Opened at once, unless the reader opened something else, or is
        // answering or typing something.
        let same = self.catalog_download_current() == opened_then;
        let busy = self.confirmation_pending() || self.mode.is_prompt() || self.edit.is_some();
        if same && !busy {
            effects.extend(self.dispatch_inner(Command::Open(path)));
        } else {
            let m = self.msg_args("catalog-download-ready", &args!["title" => title]);
            self.tell(&m);
        }
    }

    /// The server's folder is in the library: added with one line on the
    /// first download, and when the downloads folder moved, the old one
    /// stays and that is said (R10).
    fn catalog_download_in_library(&mut self, server: &str) {
        let Some(paths) = self.paths.clone() else {
            return;
        };
        let catalog = self.settings.catalogs.folder_in(&paths);
        let own = self.catalog_download_folder(server);
        let folder = match own {
            Some(f) if !f.starts_with(&catalog) => f,
            _ => catalog,
        };
        let resolved = textweaver_store::library::resolve_path(&folder);
        let there = self
            .settings
            .library
            .folders
            .iter()
            .any(|f| textweaver_store::library::resolve_path(f) == resolved);
        if there {
            return;
        }
        let before = self.catalog_downloads.library_folder.clone();
        let _ = self.library_folder_chosen(&folder);
        if let Some(old) = before.filter(|o| *o != resolved)
            && self
                .settings
                .library
                .folders
                .iter()
                .any(|f| textweaver_store::library::resolve_path(f) == old)
        {
            let name = folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let m = self.msg_args("catalog-download-folder-moved", &args!["folder" => name]);
            self.note(&m);
        }
        self.catalog_downloads.library_folder = Some(resolved);
        self.catalog_downloads_save();
    }

    /// Download `id` failed: a question, a password, or a reason in words.
    fn catalog_download_failed(&mut self, id: u64, failure: Failure) {
        let Some(item) = self.item(id) else {
            return;
        };
        let server = item.book.server.clone();
        let title = isolate(&item.book.title);
        let name = self.catalog_server_name(&server);
        let asking = |app: &mut App| {
            if let Some(item) = app.item_mut(id) {
                item.state = State::Asking;
            }
        };
        match failure {
            Failure::Stopped => {
                if let Some(item) = self.item_mut(id) {
                    item.state = State::Stopped;
                }
            }
            Failure::PlainLinkNotAllowed => {
                asking(self);
                self.catalog_downloads.asks.push_back(Ask::PlainLink(id));
            }
            Failure::PrivateAddress {
                host,
                own_server: false,
            } => {
                asking(self);
                self.catalog_downloads
                    .asks
                    .push_back(Ask::PrivateLink(id, host));
            }
            Failure::PrivateAddress {
                host,
                own_server: true,
            } => {
                asking(self);
                self.catalog_downloads.asks.push_back(Ask::Home(id, host));
            }
            Failure::PlainHttpNotAllowed => {
                asking(self);
                self.catalog_downloads.asks.push_back(Ask::PlainHttp(id));
            }
            Failure::SignInNeeded(_) => {
                let m = self.msg_args(
                    "catalog-download-password-needed",
                    &args!["server" => name, "title" => title],
                );
                self.catalog_download_fail(id, m, Need::Password);
                if !self.catalog_downloads.passwords.contains(&server) {
                    self.catalog_downloads.passwords.push_back(server);
                }
            }
            Failure::SignInRefused => {
                // The saved servers drop a password the server refused;
                // none is kept from a download.
                self.catalog_password_refused(&server, Endpoint::Catalog);
                let m = self.msg_args("catalog-sign-in-refused", &args!["server" => name]);
                self.error(&m);
                self.catalog_download_fail(id, m, Need::Nothing);
            }
            Failure::Failed(Reason::NoNetwork) => {
                let m = self.msg("catalog-offline");
                self.error(&m);
                let reason = self.msg(Reason::NoNetwork.message_id());
                self.catalog_download_fail(id, reason, Need::Nothing);
            }
            Failure::Failed(r) => {
                let reason = self.msg(r.message_id());
                let m = self.msg_args(
                    "catalog-download-failed",
                    &args!["title" => title, "reason" => reason.as_str()],
                );
                self.error(&m);
                self.catalog_download_fail(id, reason, Need::Nothing);
            }
            other => {
                let id_text = match other {
                    Failure::RedirectToPlain => "catalog-redirect-refused",
                    Failure::OtherHostSignIn => "catalog-other-host-sign-in",
                    Failure::LibrarySignIn => "catalog-library-sign-in",
                    Failure::DigestUnsupported => "catalog-digest-unsupported",
                    Failure::SignInUnsupported => "catalog-sign-in-unsupported",
                    Failure::WeakerSignIn => "catalog-weaker-sign-in",
                    _ => "catalog-link-refused",
                };
                let m = self.msg_args(id_text, &args!["server" => name]);
                self.error(&m);
                self.catalog_download_fail(id, m, Need::Nothing);
            }
        }
    }

    // ---- Questions ----

    /// Asks the next waiting question when nothing else is open.
    fn catalog_downloads_next_question(&mut self) -> Vec<Effect> {
        if self.confirmation_pending() || self.mode.is_prompt() {
            return Vec::new();
        }
        if let Some(server) = self.catalog_downloads.passwords.pop_front() {
            if self.catalog_server(&server).is_none() {
                return Vec::new();
            }
            self.list = None;
            self.list_model = None;
            return self.catalog_ask_password(&server, Endpoint::Catalog, Some(after_password));
        }
        let Some(ask) = self.catalog_downloads.asks.pop_front() else {
            return Vec::new();
        };
        let Some(item) = ask.item().and_then(|i| self.item(i)) else {
            return Vec::new();
        };
        let name = self.catalog_server_name(&item.book.server);
        let q = match &ask {
            Ask::PlainLink(_) => self.msg("catalog-plain-download-ask"),
            Ask::PrivateLink(_, host) => {
                self.msg_args("catalog-private-link-ask", &args!["host" => host.as_str()])
            }
            Ask::Home(_, host) => self.msg_args(
                "catalog-home-server-ask",
                &args!["server" => name, "host" => host.as_str()],
            ),
            Ask::PlainHttp(_) => self.msg_args("catalog-plain-http-ask", &args!["server" => name]),
            _ => return Vec::new(),
        };
        self.catalog_download_present(ask, q)
    }

    /// Asks `ask` (y or n), the list kept to come back to.
    fn catalog_download_present(&mut self, ask: Ask, text: String) -> Vec<Effect> {
        let back = match self.list {
            Some(ListKind::Catalog) => Back::Catalog,
            Some(ListKind::CatalogDownloads) => Back::Downloads,
            _ => Back::Nothing,
        };
        self.catalog_downloads.question = Some((ask, text.clone(), back));
        self.list = None;
        self.list_model = None;
        self.ask(&text);
        vec![Effect::Redraw]
    }

    /// Back to the list the question came over.
    fn catalog_download_back(&mut self, back: Back) -> Vec<Effect> {
        match back {
            Back::Catalog => self.catalog_reshow_quiet(),
            Back::Downloads => self.catalog_downloads_show(None),
            Back::Nothing => vec![Effect::Redraw],
        }
    }

    /// The answer to a question of this module.
    pub(crate) fn catalog_download_confirm(&mut self, answer: Confirm) -> Vec<Effect> {
        let Some((ask, text, back)) = self.catalog_downloads.question.take() else {
            return vec![Effect::Redraw];
        };
        if answer == Confirm::Repeat {
            self.catalog_downloads.question = Some((ask, text.clone(), back));
            self.ask(&text);
            return vec![Effect::Redraw];
        }
        let yes = answer == Confirm::Yes;
        match ask {
            Ask::SaveOnly(item) => {
                if !yes {
                    return self.catalog_download_stopped(back);
                }
                if item.book.length.is_some_and(|l| l > LARGE_BYTES) {
                    let effects = self.catalog_download_ask_large(*item);
                    if let Some(q) = self.catalog_downloads.question.as_mut() {
                        q.2 = back;
                    }
                    return effects;
                }
                self.catalog_download_queue(*item, false);
            }
            Ask::Large(item) => {
                if !yes {
                    return self.catalog_download_stopped(back);
                }
                self.catalog_download_queue(*item, false);
            }
            Ask::Cancel(id) => {
                let title = self
                    .item(id)
                    .map(|i| isolate(&i.book.title))
                    .unwrap_or_default();
                if yes {
                    if let Some(item) = self.item_mut(id)
                        && let State::Running(run) = &item.state
                    {
                        run.cancel.store(true, Ordering::Relaxed);
                        item.state = State::Stopped;
                    }
                    self.catalog_downloads_save();
                    self.catalog_downloads_pump();
                    let m = self.msg("catalog-stopped");
                    self.tell(&m);
                } else {
                    let m =
                        self.msg_args("catalog-download-still-running", &args!["title" => title]);
                    self.tell(&m);
                }
            }
            Ask::Quit => {
                if !yes {
                    let title = self
                        .catalog_downloads
                        .items
                        .iter()
                        .find(|i| matches!(i.state, State::Running(_)))
                        .map(|i| isolate(&i.book.title))
                        .unwrap_or_default();
                    let m =
                        self.msg_args("catalog-download-still-running", &args!["title" => title]);
                    self.tell(&m);
                    return self.catalog_download_back(back);
                }
                // Stopped, and kept to be offered again next time.
                for item in &mut self.catalog_downloads.items {
                    if let State::Running(run) = &item.state {
                        run.cancel.store(true, Ordering::Relaxed);
                        item.state = State::Held;
                    }
                }
                self.catalog_downloads_save();
                self.catalog_downloads.quitting = true;
                return self.quit();
            }
            Ask::PlainLink(id)
            | Ask::PrivateLink(id, _)
            | Ask::Home(id, _)
            | Ask::PlainHttp(id) => {
                let Some(server) = self.item(id).map(|i| i.book.server.clone()) else {
                    return self.catalog_download_back(back);
                };
                if !yes {
                    let m = self.msg("catalog-stopped");
                    self.tell(&m);
                    self.catalog_download_fail(id, m, Need::Nothing);
                    return self.catalog_download_back(back);
                }
                // The yes goes to this server's client only (B3, B4, R4).
                match self.catalog_client(&server) {
                    Ok((client, _)) => match ask {
                        Ask::PlainLink(_) => client.allow_plain_links(),
                        Ask::PrivateLink(..) => client.allow_private_links(),
                        Ask::Home(..) => {
                            client.allow_home_server();
                            self.catalog_save_answer(&server, Endpoint::Catalog, Answer::Home);
                        }
                        _ => {
                            client.allow_plain_http();
                            self.catalog_save_answer(&server, Endpoint::Catalog, Answer::PlainHttp);
                        }
                    },
                    Err(m) => {
                        self.error(&m);
                        self.catalog_download_fail(id, m, Need::Nothing);
                        return self.catalog_download_back(back);
                    }
                }
                // Asked again on the reader's answer: under what the
                // server is now, with that answer.
                let epoch = self.catalog_server_epoch(&server);
                if let Some(item) = self.item_mut(id) {
                    item.epoch = Some(epoch);
                    item.state = State::Waiting;
                }
                self.catalog_downloads_pump();
            }
        }
        self.catalog_download_back(back)
    }

    /// No to a question before a download: nothing is queued.
    fn catalog_download_stopped(&mut self, back: Back) -> Vec<Effect> {
        let m = self.msg("catalog-stopped");
        self.tell(&m);
        self.catalog_download_back(back)
    }

    /// After the reader's password or answer for server `id`: its
    /// downloads that waited on `need` go on, under what it is now.
    fn catalog_downloads_retry_server(&mut self, id: &str, need: Need) -> Vec<Effect> {
        let epoch = self.catalog_server_epoch(id);
        for item in &mut self.catalog_downloads.items {
            if item.book.server == id && matches!(item.state, State::Failed(_, n) if n == need) {
                item.epoch = Some(epoch);
                item.state = State::Waiting;
            }
        }
        self.catalog_downloads_pump();
        // Back to Downloads, where the row now says it is under way.
        self.list_reshow_quiet = true;
        self.catalog_downloads_show(Some(0))
    }

    // ---- The Downloads list ----

    /// "Downloads": the list, or a line saying there are none.
    pub(crate) fn catalog_downloads_command(&mut self) -> Vec<Effect> {
        if !self.catalog_downloads.loaded {
            self.catalog_downloads_load();
        }
        if self.catalog_downloads.items.is_empty() {
            let m = self.msg("catalog-downloads-empty");
            self.tell(&m);
            return vec![Effect::Redraw];
        }
        self.catalog_downloads_show(Some(0))
    }

    /// A row's words, its state first.
    fn catalog_download_row(&self, item: &Item) -> String {
        let title = isolate(&item.book.title);
        let c = self.cat();
        match &item.state {
            State::Waiting => c.fmt(
                "name-catalog-download-row-waiting",
                &args!["title" => title],
            ),
            State::Asking => c.fmt("name-catalog-download-row-asking", &args!["title" => title]),
            State::Held => c.fmt("name-catalog-download-row-held", &args!["title" => title]),
            State::Running(run) => match run.total.filter(|&t| t > 0) {
                Some(total) => c.fmt(
                    "name-catalog-download-row-percent",
                    &args!["percent" => run.kept.min(total) * 100 / total, "title" => title],
                ),
                None if run.kept > 0 => c.fmt(
                    "name-catalog-download-row-size",
                    &args!["size" => megabytes(run.kept), "title" => title],
                ),
                None => c.fmt(
                    "name-catalog-download-row-starting",
                    &args!["title" => title],
                ),
            },
            State::Done(_) => c.fmt("name-catalog-download-row-done", &args!["title" => title]),
            State::Saved(_) => c.fmt("name-catalog-download-row-saved", &args!["title" => title]),
            State::Failed(reason, _) => c.fmt(
                "name-catalog-download-row-failed",
                &args!["title" => title, "reason" => reason.as_str()],
            ),
            State::Stopped => c.fmt(
                "name-catalog-download-row-stopped",
                &args!["title" => title],
            ),
        }
    }

    /// Shows the Downloads list, focused on row `focus` (else as it was).
    fn catalog_downloads_show(&mut self, focus: Option<usize>) -> Vec<Effect> {
        let mut rows: Vec<Row> = self
            .catalog_downloads
            .items
            .iter()
            .map(|i| Row::Item(i.id))
            .collect();
        if self
            .catalog_downloads
            .items
            .iter()
            .any(|i| i.state.finished())
        {
            rows.push(Row::ClearFinished);
        }
        let texts: Vec<String> = rows
            .iter()
            .map(|r| match r {
                Row::Item(id) => self
                    .item(*id)
                    .map(|i| self.catalog_download_row(i))
                    .unwrap_or_default(),
                Row::ClearFinished => self.msg("name-catalog-download-clear"),
            })
            .collect();
        if rows.is_empty() {
            self.list = None;
            let m = self.msg("catalog-downloads-empty");
            self.tell(&m);
            return vec![Effect::Redraw];
        }
        self.catalog_downloads.rows = rows;
        self.list = Some(ListKind::CatalogDownloads);
        if let Some(f) = focus {
            self.pending_list_focus = Some(f.min(texts.len() - 1));
        }
        let title = self.msg("name-catalog-downloads");
        vec![Effect::ShowList {
            title,
            items: texts,
        }]
    }

    /// Enter on row `n` of the Downloads list.
    pub(crate) fn catalog_downloads_choose(&mut self, n: usize) -> Vec<Effect> {
        self.list = Some(ListKind::CatalogDownloads);
        self.pending_list_focus = Some(n);
        match self.catalog_downloads.rows.get(n).copied() {
            Some(Row::ClearFinished) => {
                let before = self.catalog_downloads.items.len();
                self.catalog_downloads.items.retain(|i| !i.state.finished());
                let count = before - self.catalog_downloads.items.len();
                let m = if count == 0 {
                    self.msg("catalog-downloads-nothing-to-clear")
                } else {
                    self.msg_args("catalog-downloads-cleared", &args!["count" => count])
                };
                self.tell(&m);
                self.catalog_downloads_show(Some(0))
            }
            Some(Row::Item(id)) => self.catalog_download_enter(id, n),
            None => self.catalog_downloads_show(Some(0)),
        }
    }

    /// Enter on download `id`: starts it, tries it again, or reads it.
    fn catalog_download_enter(&mut self, id: u64, n: usize) -> Vec<Effect> {
        let Some(item) = self.item(id) else {
            return self.catalog_downloads_show(Some(n));
        };
        let server = item.book.server.clone();
        match &item.state {
            State::Done(path) => {
                let path = path.clone();
                if path.is_file() {
                    return self.dispatch_inner(Command::Open(path));
                }
                let m = self.msg("catalog-reason-not-saved");
                self.error(&m);
            }
            State::Saved(path) => {
                let folder = path
                    .parent()
                    .and_then(|p| p.file_name())
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let m = self.msg_args(
                    "catalog-download-done",
                    &args!["title" => isolate(&item.book.title), "folder" => folder],
                );
                self.tell(&m);
            }
            State::Failed(m, Need::Stale) => {
                let m = m.clone();
                self.error(&m);
            }
            State::Failed(_, Need::Address) => {
                self.list = None;
                self.list_model = None;
                return self.catalog_accept_address(
                    &server,
                    Endpoint::Catalog,
                    Some(after_address),
                );
            }
            State::Failed(_, Need::Password) => {
                self.list = None;
                self.list_model = None;
                return self.catalog_ask_password(&server, Endpoint::Catalog, Some(after_password));
            }
            State::Held | State::Failed(..) | State::Stopped => {
                // Started again under what the server is now, if it is
                // still what it was when the book was chosen.
                let same = item.book.mark == self.catalog_download_mark(&server);
                let from_before = item.epoch.is_none();
                if from_before && !same {
                    let name = self.catalog_server_name(&server);
                    let m = self.msg_args("catalog-download-stale", &args!["server" => name]);
                    self.error(&m);
                    self.catalog_download_fail(id, m, Need::Stale);
                    return self.catalog_downloads_show(Some(n));
                }
                if !from_before && item.epoch != Some(self.catalog_server_epoch(&server)) {
                    let name = self.catalog_server_name(&server);
                    let m = self.msg_args("catalog-download-stale", &args!["server" => name]);
                    self.error(&m);
                    self.catalog_download_fail(id, m, Need::Stale);
                    return self.catalog_downloads_show(Some(n));
                }
                let epoch = self.catalog_server_epoch(&server);
                if let Some(item) = self.item_mut(id) {
                    item.epoch = Some(epoch);
                    item.state = State::Waiting;
                    item.opened_then = None;
                }
                let title = isolate(
                    &self
                        .item(id)
                        .map(|i| i.book.title.clone())
                        .unwrap_or_default(),
                );
                let waits = !self.catalog_download_can_start(&server);
                let m = if waits {
                    self.msg_args("catalog-download-queued", &args!["title" => title])
                } else {
                    self.msg_args("catalog-download-started", &args!["title" => title])
                };
                self.note(&m);
                self.catalog_downloads_save();
                self.catalog_downloads_pump();
            }
            State::Waiting | State::Asking | State::Running(_) => {
                let row = self.catalog_download_row(item);
                self.tell(&row);
            }
        }
        self.list_reshow_quiet = true;
        self.catalog_downloads_show(Some(n))
    }

    /// The Downloads list's own keys: Escape on a running row asks before
    /// stopping it; Delete removes a row that is not running (and asks for
    /// one that is).
    pub(crate) fn catalog_downloads_list_key(&mut self, key: ListKey) -> Option<Vec<Effect>> {
        if self.list != Some(ListKind::CatalogDownloads) {
            return None;
        }
        let n = self.list_model.as_ref().map_or(0, |l| l.selected);
        let Some(Row::Item(id)) = self.catalog_downloads.rows.get(n).copied() else {
            return None;
        };
        let running = self
            .item(id)
            .is_some_and(|i| matches!(i.state, State::Running(_)));
        match key {
            ListKey::Escape | ListKey::Delete if running => {
                let title = self
                    .item(id)
                    .map(|i| isolate(&i.book.title))
                    .unwrap_or_default();
                let q = self.msg_args("catalog-download-cancel-ask", &args!["title" => title]);
                self.pending_list_focus = Some(n);
                Some(self.catalog_download_present(Ask::Cancel(id), q))
            }
            ListKey::Delete => {
                let title = self
                    .item(id)
                    .map(|i| isolate(&i.book.title))
                    .unwrap_or_default();
                self.catalog_downloads.items.retain(|i| i.id != id);
                self.catalog_downloads.asks.retain(|a| a.item() != Some(id));
                self.catalog_downloads_save();
                let m = self.msg_args("catalog-download-removed", &args!["title" => title]);
                self.tell(&m);
                self.list_reshow_quiet = true;
                Some(self.catalog_downloads_show(Some(n.saturating_sub(1))))
            }
            _ => None,
        }
    }
}
