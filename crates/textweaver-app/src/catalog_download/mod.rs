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
//!   server's; a clash is numbered, never written over. A sample's name
//!   starts with `sample-`. The same entry from the same server again:
//!   "Already downloaded: Moby-Dick. Opening it."
//! - **Safety (E4, R5)** is in [`fetch`]: a partial file in the server
//!   folder's own `.textweaver/partial` folder, named by a hash
//!   ([`partial_name`]), the file's leading bytes checked against the
//!   format offered ([`sniff`]), refused in words on a mismatch, moved into
//!   place only when whole. A resume uses only the validator the server
//!   gave. textweaver removes its own partial files when a download is
//!   done, stopped by the reader, refused, or leaves the list, and at
//!   start removes those the saved queue no longer names; it finds them
//!   only by their own name pattern, in saved servers' folders.
//! - **The queue (E6):** one download at a time per server, through the
//!   server's one gate, and at most two at a time in all, a thread still
//!   ending counted. "Downloads" lists them, each row led by its state in
//!   words; Enter starts, answers, tries again or reads; Delete removes a
//!   row that is not running; Escape on a running row asks before
//!   stopping it. Progress is said at most once in ten seconds, at a new
//!   tenth, never over continuous reading; the row carries the percent.
//!   Waiting downloads are saved in the state folder and offered again at
//!   the next start, never started by themselves; closing textweaver with
//!   one running asks first.
//! - **Never the keyboard (the review's must-fix):** a download that needs
//!   the reader (an unencrypted or private link, a home server, signing in
//!   without encryption, a password) waits in the queue, its row saying
//!   so in words, and one line says it once. The question or the password
//!   prompt opens only when the reader presses Enter on that row, so a key
//!   typed in the editor, while reading, in a dialog or in another list
//!   never answers it.
//! - **The record (E5, R10)** beside the books ([`record`]): where each
//!   book came from and its own sync choice, by file name. Browsing's rows
//!   read it ([`App::catalog_download_local`]).
//!
//! Everything a request needs comes from the saved servers
//! (crate::catalog_servers) at the moment it starts: the client from
//! [`App::catalog_client`], checked against the server's epoch, the
//! address built with [`crate::catalog_browse::address_of`]. A download
//! chosen under one epoch is never started under another by itself: it
//! says "Server changed", and Enter tries it again only while the server's
//! address, key and user are what they were when it was chosen (a full
//! SHA-256 hash, the mark). Nothing shows, logs or stores an address: the
//! queue and the record keep a link's stored form without its query or
//! fragment; the whole link is held in memory only, and a book whose link
//! needed a query is chosen again in its catalog after a restart.

#[cfg(feature = "catalogs")]
mod cli;
mod fetch;
mod name;
mod record;
mod sniff;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use textweaver_catalog::{Entry, Format, Link, Local, Rel, SecretLink, clean_text, isolate};
use textweaver_keymap::ActionId;
use textweaver_lexicon::args;

use crate::app::{App, ListKind};
use crate::catalog_http::{Cancel, Client, Failure, Reason, Request, Resume};
use crate::catalog_servers::{Answer, ConfigProblem, Endpoint};
use crate::command::{Command, Confirm, Effect};
use crate::list_model::ListKey;
use crate::playback::Playback;

pub(crate) use record::{Book, OWN_DIR};

/// What the download record says of one book's file, for position sync
/// ([`App::catalog_book_state`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum BookRecord {
    /// No entry for the file.
    None,
    /// An entry that may be trusted, its sync value checked.
    Trusted(Box<Book>),
    /// An entry no longer trusted: only whether its sync value is `off`,
    /// and whether it is a sample.
    Untrusted { off: bool, sample: bool },
}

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

/// The least time between two progress lines, for all downloads together
/// (the announcement contract: one message in ten seconds at most).
const PROGRESS_GAP: Duration = Duration::from_secs(10);

/// The longest validator kept.
const VALIDATOR_MAX: usize = 256;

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
/// stored form without its query or fragment.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    server: String,
    server_name: String,
    entry: String,
    title: String,
    authors: Vec<String>,
    updated: Option<String>,
    /// The link's stored form, cut at its query and fragment.
    link: String,
    /// A query was cut from the link: it can be fetched only with the
    /// whole link, held in memory, so after a restart the book is chosen
    /// again in its catalog.
    cut: bool,
    media: String,
    length: Option<u64>,
    sample: bool,
    later: bool,
    /// What the server's address, key and user were when it was chosen:
    /// a SHA-256 hash, never the address ([`App::catalog_download_mark`]).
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
    /// Tenths already reached.
    said: u64,
}

/// A download's thread still ending after its row moved on: counted in
/// [`MOST_AT_ONCE`], and its server's next download waits for it.
struct Ending {
    rx: Receiver<Event>,
    server: String,
    folder: Option<PathBuf>,
    partial: String,
    /// Its partial file goes when the thread has ended.
    discard: bool,
}

/// What a download waits for from the reader.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Pending {
    /// An `http` link from an `https` catalog.
    PlainLink,
    /// A link into the reader's own network, at this host.
    PrivateLink(String),
    /// The server's own address is private, at this host.
    Home(String),
    /// Signing in without encryption.
    PlainHttp,
    /// The reader's password for its server.
    Password,
}

/// Where a download is.
enum State {
    Waiting,
    /// Waiting for the reader: asked when the reader presses Enter on it.
    Asking(Pending),
    /// Saved from last time, started only on Enter.
    Held,
    Running(Run),
    Done(PathBuf),
    /// A file textweaver cannot open, saved on the reader's yes.
    Saved(PathBuf),
    Failed(String),
    /// The server changed since it was chosen.
    Stale,
    Stopped,
}

impl State {
    fn finished(&self) -> bool {
        matches!(
            self,
            State::Done(_) | State::Saved(_) | State::Failed(_) | State::Stale | State::Stopped
        )
    }

    /// Saved for the next start.
    fn kept(&self) -> bool {
        matches!(
            self,
            State::Waiting | State::Asking(_) | State::Held | State::Running(_)
        )
    }
}

/// One download.
struct Item {
    id: u64,
    book: Saved,
    /// The whole link, from the entry: held in memory only.
    full: Option<SecretLink>,
    format: Format,
    read: bool,
    /// The server's epoch when it was chosen; `None` until it is started
    /// again after a restart.
    epoch: Option<u64>,
    state: State,
    /// The document open when it was chosen.
    opened_then: Option<PathBuf>,
    /// The server folder its partial file was written in, from the
    /// settings when it started (held in memory, never read from a file):
    /// removed from there, even when the folder changed since.
    partial_at: Option<PathBuf>,
    /// "Download and read" finished while the reader was elsewhere: it
    /// waits for Enter on its row, which says "Ready".
    ready: bool,
}

/// A yes-or-no question of this module. Every one is opened by the
/// reader's own key: choosing a book, Enter or Escape on a row, closing.
enum Ask {
    /// A large file, before it is queued.
    Large(Box<Item>),
    /// A format textweaver cannot open, before it is queued.
    SaveOnly(Box<Item>),
    /// What download `id` waits for.
    Pending(u64, Pending),
    /// Stop a running download.
    Cancel(u64),
    /// Stop the running downloads and close.
    Quit,
}

impl Ask {
    fn item(&self) -> Option<u64> {
        match self {
            Ask::Pending(i, _) | Ask::Cancel(i) => Some(*i),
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
/// A record read, with its file's modified time and length then.
type Cached = (Option<(std::time::SystemTime, u64)>, Arc<record::Record>);

/// The downloads' state, in [`App`].
#[derive(Default)]
pub(crate) struct Downloads {
    items: Vec<Item>,
    next: u64,
    question: Option<(Ask, String, Back)>,
    loaded: bool,
    library_folder: Option<PathBuf>,
    rows: Vec<Row>,
    /// Threads still ending.
    ending: Vec<Ending>,
    /// When progress was last said.
    said_at: Option<Instant>,
    /// Records read for browsing's rows, by folder.
    records: Mutex<HashMap<PathBuf, Cached>>,
    /// Closing was answered: no question again.
    quitting: bool,
    /// The saved list could not be read nor moved aside: it is not
    /// written over this run.
    queue_kept: bool,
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

/// The partial file's name of a download: its server's id, a hyphen, a
/// hash of its server, entry, link and kind (64 hex characters), and
/// `.part`. One download, one server, one name: the only names textweaver
/// ever removes from a partial folder, and only for that server
/// ([`fetch::is_partial_name`]).
fn partial_name(book: &Saved) -> String {
    let hash = name::long_hash(&format!(
        "textweaver partial 2\n{}\n{}\n{}\n{}",
        book.server, book.entry, book.link, book.sample
    ));
    format!("{}-{hash}.part", book.server)
}

/// Moves an unreadable saved list `file` aside, beside it, under
/// `catalog-downloads-unreadable-<date>-<time>.json` (with `-2` and on
/// when taken); its new name. Only a plain file is moved.
fn set_aside_queue(file: &Path) -> std::io::Result<String> {
    if !std::fs::symlink_metadata(file)?.is_file() {
        return Err(std::io::Error::other("not a file"));
    }
    let dir = file
        .parent()
        .ok_or_else(|| std::io::Error::other("no folder"))?;
    let stamp = textweaver_store::time::file_stamp(textweaver_store::now_ts());
    for n in 1..=99u32 {
        let name = if n == 1 {
            format!("catalog-downloads-unreadable-{stamp}.json")
        } else {
            format!("catalog-downloads-unreadable-{stamp}-{n}.json")
        };
        let target = dir.join(&name);
        if std::fs::symlink_metadata(&target).is_ok() {
            continue;
        }
        std::fs::rename(file, &target)?;
        return Ok(name);
    }
    Err(std::io::Error::other("no free name"))
}

/// A validator as kept: printable ASCII, at most [`VALIDATOR_MAX`].
fn validator_ok(v: &str) -> bool {
    !v.is_empty() && v.len() <= VALIDATOR_MAX && v.bytes().all(|b| (0x20..0x7f).contains(&b))
}

/// After the reader typed a password the saved servers asked for: the
/// server's downloads that waited on it go on.
fn after_password(app: &mut App, id: &str, _: Endpoint) -> Vec<Effect> {
    let epoch = app.catalog_server_epoch(id);
    for item in &mut app.catalog_downloads.items {
        if item.book.server == id && matches!(item.state, State::Asking(Pending::Password)) {
            item.epoch = Some(epoch);
            item.state = State::Waiting;
        }
    }
    app.catalog_downloads_pump();
    // Back to Downloads, where Enter opened the prompt.
    app.list_reshow_quiet = true;
    app.catalog_downloads_show(Some(0))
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

    /// The book at `path`'s folder and file name, and its record, when
    /// the record may be trusted: the book is in the downloads folder of
    /// the saved server its record names, both resolved. A record carried
    /// in from elsewhere (a copied folder, an archive) is not.
    fn catalog_trusted_book(&self, path: &Path) -> Option<(PathBuf, String, Book)> {
        let (folder, file, mut book) = self.catalog_book_entry(path)?;
        if !self.catalog_entry_trusted(path, &folder, &book) {
            return None;
        }
        // A sync choice is only none, `off` or a saved server: anything
        // else (a forgotten server, a hand edit) reads as no choice.
        if !self.catalog_sync_choice_ok(&book.sync) {
            book.sync.clear();
        }
        Some((folder, file, book))
    }

    /// The record's entry for the book at `path`, trusted or not, from the
    /// record read before when it has not changed.
    fn catalog_book_entry(&self, path: &Path) -> Option<(PathBuf, String, Book)> {
        let folder = path.parent()?;
        let file = path.file_name()?.to_str()?;
        if !name::is_plain(file) {
            return None;
        }
        let book = self
            .catalog_download_record(folder)
            .books
            .get(file)
            .cloned()?;
        Some((folder.to_owned(), file.to_owned(), book))
    }

    /// Whether `book`, the entry for `path` in `folder`'s record, may be
    /// trusted: the book is a plain file (not a link), its server is
    /// saved, and `folder` is that server's own downloads folder.
    fn catalog_entry_trusted(&self, path: &Path, folder: &Path, book: &Book) -> bool {
        let plain = std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file());
        if !plain || self.catalog_server(&book.server).is_none() {
            return false;
        }
        let Some(own) = self.catalog_download_folder(&book.server) else {
            return false;
        };
        match (std::fs::canonicalize(folder), std::fs::canonicalize(own)) {
            (Ok(here), Ok(own)) => here == own,
            _ => false,
        }
    }

    /// What the download record says of the book at `path`, for position
    /// sync: no entry, a trusted entry, or an entry no longer trusted (its
    /// server forgotten, its folder no longer the server's own, or the
    /// book not a plain file), which is read for its sync value and
    /// whether it is a sample only. A book with no readable entry in a
    /// folder where one belongs (a saved server's own downloads folder, or
    /// a folder holding a record folder) is not trusted either: its record
    /// may be damaged, too large, newer or set aside, and a choice in it
    /// is never lost that way.
    pub(crate) fn catalog_book_state(&self, path: &Path) -> BookRecord {
        let Some((folder, _, mut book)) = self.catalog_book_entry(path) else {
            return if self.catalog_record_belongs(path) {
                BookRecord::Untrusted {
                    off: false,
                    sample: false,
                }
            } else {
                BookRecord::None
            };
        };
        if !self.catalog_entry_trusted(path, &folder, &book) {
            return BookRecord::Untrusted {
                off: book.sync == "off",
                sample: book.sample,
            };
        }
        if !self.catalog_sync_choice_ok(&book.sync) {
            book.sync.clear();
        }
        BookRecord::Trusted(Box::new(book))
    }

    /// Whether the folder of the book at `path` is one where a download
    /// record belongs: it holds a record folder, or it is a saved server's
    /// own downloads folder.
    fn catalog_record_belongs(&self, path: &Path) -> bool {
        let Some(folder) = path.parent() else {
            return false;
        };
        if std::fs::symlink_metadata(folder.join(OWN_DIR)).is_ok() {
            return true;
        }
        let Ok(here) = std::fs::canonicalize(folder) else {
            return false;
        };
        let ids: Vec<String> = self.settings.catalogs.servers.keys().cloned().collect();
        ids.iter().any(|id| {
            self.catalog_download_folder(id)
                .and_then(|f| std::fs::canonicalize(f).ok())
                .is_some_and(|own| own == here)
        })
    }

    /// Whether `sync` may be a book's own sync choice: empty, `off`, or
    /// the id of a saved server.
    fn catalog_sync_choice_ok(&self, sync: &str) -> bool {
        sync.is_empty() || sync == "off" || self.catalog_server(sync).is_some()
    }

    /// The record of the book at `path`, if textweaver downloaded it into
    /// the folder of the saved server it came from: for position sync
    /// (lane 5), which server it came from and its own sync choice. A
    /// sample says so (`sample`); position sync leaves it alone.
    #[cfg(test)]
    pub(crate) fn catalog_book_record(&self, path: &Path) -> Option<Book> {
        self.catalog_trusted_book(path).map(|(_, _, b)| b)
    }

    /// Sets the book at `path`'s own sync choice in its record: empty,
    /// `off`, or a saved server's id. False when the choice is none of
    /// those, the book has no trusted record ([`Self::catalog_book_record`]),
    /// or it could not be saved.
    pub(crate) fn catalog_set_book_sync(&mut self, path: &Path, sync: &str) -> bool {
        let sync = sync.trim();
        if !self.catalog_sync_choice_ok(sync) {
            return false;
        }
        let Some((folder, file, _)) = self.catalog_trusted_book(path) else {
            return false;
        };
        let mut found = false;
        let done = record::update(&folder, |r| {
            if let Some(b) = r.books.get_mut(&file) {
                b.sync = sync.to_owned();
                found = true;
            }
        });
        self.catalog_download_record_changed(&folder);
        found && done.is_ok()
    }

    /// Server `id` changed (an edit, Sign out, a consent taken back, or
    /// forgetting it): its downloads under way stop, and those waiting are
    /// dropped, since they were chosen under what it was. Their partial
    /// files go.
    pub(crate) fn catalog_downloads_server_changed(&mut self, id: &str) {
        let mut dropped = false;
        let ids: Vec<u64> = self
            .catalog_downloads
            .items
            .iter()
            .filter(|i| i.book.server == id && i.state.kept())
            .map(|i| i.id)
            .collect();
        for n in ids {
            dropped = true;
            self.catalog_download_remove(n);
        }
        let left: Vec<u64> = self.catalog_downloads.items.iter().map(|i| i.id).collect();
        let d = &mut self.catalog_downloads;
        if d.question.as_ref().is_some_and(|(a, _, _)| {
            a.item().is_some_and(|i| !left.contains(&i))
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
    /// the saved queue, with their partial files, and its id leaves every
    /// book's own sync choice. The books and their record stay.
    pub(crate) fn catalog_downloads_forget(&mut self, id: &str) {
        self.catalog_downloads_server_changed(id);
        let ids: Vec<u64> = self
            .catalog_downloads
            .items
            .iter()
            .filter(|i| i.book.server == id)
            .map(|i| i.id)
            .collect();
        for n in ids {
            self.catalog_download_remove(n);
        }
        self.catalog_downloads_save();
        for folder in self.catalog_download_folders() {
            // Only a record that can be read is changed; one that cannot
            // is left as it is.
            let holds = matches!(
                record::read(&folder),
                record::Loaded::Read { ref record, .. } if record.books.values().any(|b| b.sync == id)
            );
            if holds {
                let _ = record::update(&folder, |r| {
                    r.forget_sync(id);
                });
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
        // The same book again (E3); a sample is never the book.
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
        let (bare, cut) = record::bare(&chosen.href.stored());
        let mark = self.catalog_download_mark(server);
        // Chosen again after a broken or stopped run, under the same
        // server: the validator carries over, so the partial file resumes.
        let before = self.catalog_downloads.items.iter().position(|i| {
            i.state.finished()
                && !matches!(i.state, State::Done(_) | State::Saved(_))
                && i.book.server == server
                && i.book.entry == entry.id
                && i.book.link == bare
                && i.book.sample == sample
                && i.book.mark == mark
        });
        let validator = before.and_then(|n| {
            let prev = self.catalog_downloads.items.remove(n);
            // Its partial file was written in a folder no longer the
            // server's: it goes, and the download begins afresh.
            let here = self.catalog_download_folder(server);
            match prev.partial_at {
                Some(at) if Some(&at) != here.as_ref() => {
                    fetch::remove_partial(&at, server, &partial_name(&prev.book));
                    None
                }
                _ => prev.book.validator,
            }
        });
        let item = Item {
            id: 0,
            book: Saved {
                server: server.to_owned(),
                server_name: self.catalog_server_name(server),
                entry: entry.id.clone(),
                title: clean_text(&entry.title, TITLE_MAX),
                authors: entry.authors.iter().take(3).cloned().collect(),
                updated: entry.updated.clone(),
                link: bare,
                cut,
                media: essence,
                length: chosen.length,
                sample,
                later: !read,
                mark,
                validator,
            },
            full: Some(chosen.href.clone()),
            format: format.clone(),
            read,
            epoch: Some(self.catalog_server_epoch(server)),
            state: State::Waiting,
            opened_then,
            partial_at: None,
            ready: false,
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
            &args!["size" => size, "title" => self.catalog_download_title(&item.book)],
        );
        self.catalog_download_present(Ask::Large(Box::new(item)), q)
    }

    /// Puts `item` in the queue and starts what can start.
    fn catalog_download_queue(&mut self, mut item: Item, named: bool) {
        let d = &mut self.catalog_downloads;
        d.next += 1;
        item.id = d.next;
        let title = self.catalog_download_title(&item.book);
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

    /// A book's title as said and shown: a sample says so.
    fn catalog_download_title(&self, book: &Saved) -> String {
        let title = isolate(&book.title);
        if book.sample {
            self.msg_args(
                "name-catalog-download-sample-title",
                &args!["title" => title],
            )
        } else {
            title
        }
    }

    /// True when a download of server `id` may start now: fewer than
    /// [`MOST_AT_ONCE`] threads at work, ending ones counted, and none of
    /// that server's.
    fn catalog_download_can_start(&self, id: &str) -> bool {
        let d = &self.catalog_downloads;
        let running = |i: &&Item| matches!(i.state, State::Running(_));
        d.items.iter().filter(running).count() + d.ending.len() < MOST_AT_ONCE
            && !d.items.iter().filter(running).any(|i| i.book.server == id)
            && !d.ending.iter().any(|e| e.server == id)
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

    /// The record of `folder`, read again only when its file's modified
    /// time or length changed.
    fn catalog_download_record(&self, folder: &Path) -> Arc<record::Record> {
        let file = record::file_in(folder);
        let changed = std::fs::metadata(&file)
            .and_then(|m| Ok((m.modified()?, m.len())))
            .ok();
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

    /// What server `id`'s address, key and user are now: a SHA-256 hash,
    /// whole, of its saved catalog fingerprint, its whole address (the key
    /// in it too) and its user name, never the address itself. A held or
    /// stale download is tried again only under the same. Empty for a
    /// server that is not saved.
    fn catalog_download_mark(&self, id: &str) -> String {
        let Some(s) = self.catalog_server(id) else {
            return String::new();
        };
        let whole = match self.catalog_server_config(id, Endpoint::Catalog) {
            Ok(c) => c.address.expose(),
            Err(_) => s.catalog.trim().to_owned(),
        };
        name::long_hash(&format!(
            "textweaver download mark 1\n{}\n{whole}\n{}",
            s.catalog_origin, s.username
        ))
    }

    /// True when download `item` may be tried again by the reader's Enter:
    /// its server is saved and is what it was when the book was chosen,
    /// and its whole link is at hand.
    fn catalog_download_retryable(&self, item: &Item) -> bool {
        !item.book.mark.is_empty()
            && item.book.mark == self.catalog_download_mark(&item.book.server)
            && (item.full.is_some() || !item.book.cut)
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
        if d.queue_kept {
            return;
        }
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
    /// them, and says how many wait. A link saved whole by an earlier
    /// version is read without its query and fragment, and the file is
    /// written again clean. Then the partial files and records are tidied
    /// ([`Self::catalog_downloads_tidy`]).
    fn catalog_downloads_load(&mut self) {
        self.catalog_downloads.loaded = true;
        let Some(file) = self.catalog_downloads_file() else {
            return;
        };
        // A list that is there but cannot be read (too large, not parsed,
        // a newer version) is never written over: it is kept beside under
        // a plain dated name, a new one is started, and one line says so.
        let there = std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file());
        let fits = std::fs::metadata(&file).is_ok_and(|m| m.len() <= record::MAX_BYTES);
        let read = (there && fits)
            .then(|| {
                std::fs::read_to_string(&file)
                    .ok()
                    .and_then(|t| serde_json::from_str::<QueueFile>(&t).ok())
            })
            .flatten()
            .filter(|q| q.version <= 1);
        if there && read.is_none() {
            log::warn!("catalog downloads: the saved list is not readable");
            match set_aside_queue(&file) {
                Ok(name) => {
                    let m = self.msg_args("catalog-downloads-set-aside", &args!["name" => name]);
                    self.note(&m);
                }
                Err(_) => {
                    // Not moved: nothing is written over it this run.
                    self.catalog_downloads.loaded = true;
                    self.catalog_downloads.queue_kept = true;
                    return;
                }
            }
        }
        let q = read.unwrap_or_default();
        self.catalog_downloads.library_folder = q.library_folder;
        let mut n = 0usize;
        let mut rewrite = false;
        for mut book in q.waiting.into_iter().take(MOST_ROWS) {
            let (bare, cut) = record::bare(&book.link);
            if cut {
                book.link = bare;
                book.cut = true;
                rewrite = true;
            }
            if SecretLink::from_stored(&book.link).is_none()
                || self.catalog_server(&book.server).is_none()
            {
                rewrite = true;
                continue;
            }
            if book.validator.as_deref().is_some_and(|v| !validator_ok(v)) {
                book.validator = None;
                rewrite = true;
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
                full: None,
                format,
                epoch: None,
                state: State::Held,
                opened_then: None,
                partial_at: None,
                ready: false,
            });
            n += 1;
        }
        if rewrite {
            self.catalog_downloads_save();
        }
        self.catalog_downloads_tidy();
        let again = self
            .catalog_downloads
            .items
            .iter()
            .filter(|i| i.book.cut)
            .count();
        if n > again {
            let m = self.msg_args("catalog-downloads-waiting", &args!["count" => n - again]);
            self.note(&m);
        }
        if again > 0 {
            let m = self.msg_args("catalog-downloads-choose-again", &args!["count" => again]);
            self.note(&m);
        }
    }

    /// At start: in each saved server's folder, removes that server's own
    /// partial files ([`fetch::is_partial_name`]) no saved download names,
    /// never another server's; and writes each readable record that still
    /// holds a query again clean.
    fn catalog_downloads_tidy(&mut self) {
        let ids: Vec<String> = self.settings.catalogs.servers.keys().cloned().collect();
        for id in ids {
            let Some(folder) = self.catalog_download_folder(&id) else {
                continue;
            };
            let named: Vec<String> = self
                .catalog_downloads
                .items
                .iter()
                .map(|i| partial_name(&i.book))
                .collect();
            for n in fetch::partial_names(&folder, &id) {
                if !named.contains(&n) {
                    fetch::remove_partial(&folder, &id, &n);
                }
            }
        }
        // Every record that can be read and still holds a link's query is
        // written again without it: in each saved server's folder, each
        // folder of the downloads folder (a forgotten server's), and each
        // folder of the downloads folder used before. An unreadable one is
        // left as it is.
        let mut folders = self.catalog_download_folders();
        if let Some(old) = self.catalog_downloads.library_folder.clone()
            && old
                .to_str()
                .is_some_and(textweaver_store::catalog_settings::catalog_folder_ok)
            && let Ok(dir) = std::fs::read_dir(&old)
        {
            for e in dir.flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    folders.push(e.path());
                }
            }
        }
        folders.sort();
        folders.dedup();
        for folder in folders {
            if matches!(
                record::read(&folder),
                record::Loaded::Read { clean: false, .. }
            ) {
                let _ = record::update(&folder, |_| {});
                self.catalog_download_record_changed(&folder);
            }
        }
    }

    /// Takes download `id` out of the list for good: a running one is
    /// stopped and its thread counted until it ends; its partial file goes.
    fn catalog_download_remove(&mut self, id: u64) {
        let Some(pos) = self.catalog_downloads.items.iter().position(|i| i.id == id) else {
            return;
        };
        let item = self.catalog_downloads.items.remove(pos);
        let at = self.catalog_download_partial_at(&item);
        self.catalog_download_let_go(item.state, &item.book, at, true);
    }

    /// What is left of a download's state when its row moves on: a
    /// running thread is stopped and counted until it ends; the partial
    /// file goes when `discard`, at once or when the thread has ended.
    fn catalog_download_let_go(
        &mut self,
        state: State,
        book: &Saved,
        folder: Option<PathBuf>,
        discard: bool,
    ) {
        let partial = partial_name(book);
        match state {
            State::Running(run) => {
                run.cancel.store(true, Ordering::Relaxed);
                self.catalog_downloads.ending.push(Ending {
                    rx: run.rx,
                    server: book.server.clone(),
                    folder,
                    partial,
                    discard,
                });
            }
            _ if discard => {
                if let Some(folder) = folder {
                    fetch::remove_partial(&folder, &book.server, &partial);
                }
            }
            _ => {}
        }
    }

    /// Where download `item`'s partial file is: the folder it started in,
    /// else its server's folder now.
    fn catalog_download_partial_at(&self, item: &Item) -> Option<PathBuf> {
        item.partial_at
            .clone()
            .or_else(|| self.catalog_download_folder(&item.book.server))
    }

    /// Download `id`'s partial file goes, when no thread of it is at work.
    fn catalog_download_drop_partial(&self, id: u64) {
        let Some(item) = self.item(id) else {
            return;
        };
        if matches!(item.state, State::Running(_)) {
            return;
        }
        if let Some(folder) = self.catalog_download_partial_at(item) {
            fetch::remove_partial(&folder, &item.book.server, &partial_name(&item.book));
        }
    }

    /// Keeps the list within [`MOST_ROWS`]: the oldest finished go.
    fn catalog_downloads_trim(&mut self) {
        while self.catalog_downloads.items.len() > MOST_ROWS {
            let old = self
                .catalog_downloads
                .items
                .iter()
                .find(|i| i.state.finished())
                .map(|i| i.id);
            match old {
                Some(id) => self.catalog_download_remove(id),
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
    fn catalog_download_fail(&mut self, id: u64, message: String) {
        if let Some(item) = self.item_mut(id) {
            item.state = State::Failed(message);
        }
    }

    /// Marks download `id` stale: the server changed since it was chosen.
    fn catalog_download_stale(&mut self, id: u64) {
        if let Some(item) = self.item_mut(id) {
            item.state = State::Stale;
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
        // A changed address is the server changed: links found at the old
        // one are not fetched at the new one.
        let moved = matches!(
            self.catalog_server_config(&server, Endpoint::Catalog),
            Err(ConfigProblem::AddressChanged)
        );
        if stale || moved {
            self.catalog_download_stale(id);
            return;
        }
        let (client, prefix) = match self.catalog_client(&server) {
            Ok(c) => c,
            Err(m) => {
                self.catalog_download_fail(id, m);
                return;
            }
        };
        // Opening it may have opened it afresh: still the same epoch.
        let Some(item) = self.item(id) else {
            return;
        };
        if item.epoch != Some(self.catalog_server_epoch(&server)) {
            self.catalog_download_stale(id);
            return;
        }
        let link = match &item.full {
            Some(full) => Some(full.clone()),
            None if item.book.cut => None,
            None => SecretLink::from_stored(&item.book.link),
        };
        let Some(link) = link else {
            let m = self.msg_args(
                "catalog-download-link-not-kept",
                &args!["title" => self.catalog_download_title(&item.book)],
            );
            self.catalog_download_fail(id, m);
            return;
        };
        let address = crate::catalog_browse::address_of(client.server(), prefix.as_ref(), &link);
        let (Some(address), Some(folder)) = (address, self.catalog_download_folder(&server)) else {
            let m = self.msg_args("catalog-link-refused", &args!["server" => name]);
            self.catalog_download_fail(id, m);
            return;
        };
        let partial_at = folder.clone();
        let partial = folder
            .join(OWN_DIR)
            .join(PARTIAL_DIR)
            .join(partial_name(&item.book));
        let from = std::fs::metadata(&partial).map_or(0, |m| m.len());
        let resume = item
            .book
            .validator
            .clone()
            .filter(|v| validator_ok(v) && from > 0)
            .map(|validator| Resume { from, validator });
        let limit = self.settings.catalogs.largest_download_bytes();
        let cancel = Cancel::default();
        let request = Request::book(address, limit).cancel(Arc::clone(&cancel));
        let mut base = name::base_name(&item.book.title, &item.book.authors, &item.book.entry);
        if item.book.sample {
            base = format!("sample-{base}");
        }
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
            self.catalog_download_fail(id, m);
            return;
        }
        if let Some(item) = self.item_mut(id) {
            item.partial_at = Some(partial_at);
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

    /// Reads the downloads under way and starts those that can start.
    /// Shows the Downloads list again when it is open and anything
    /// changed. It never opens a question or a prompt: a download that
    /// needs the reader waits for Enter on its row.
    pub(crate) fn catalog_downloads_tick(&mut self, _now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        if !self.catalog_downloads.loaded {
            self.catalog_downloads_load();
        }
        let mut changed = self.catalog_downloads_reap();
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
        if changed && self.list == Some(ListKind::CatalogDownloads) && self.list_model.is_some() {
            self.list_reshow_quiet = true;
            effects.extend(self.catalog_downloads_show(None));
        }
        effects
    }

    /// Lets go of the threads that have ended, their partial files removed
    /// when that was asked. True when any ended.
    fn catalog_downloads_reap(&mut self) -> bool {
        let mut ended = false;
        let mut i = 0;
        while i < self.catalog_downloads.ending.len() {
            let gone = loop {
                match self.catalog_downloads.ending[i].rx.try_recv() {
                    Ok(_) => {}
                    Err(TryRecvError::Empty) => break false,
                    Err(TryRecvError::Disconnected) => break true,
                }
            };
            if gone {
                let e = self.catalog_downloads.ending.remove(i);
                if e.discard
                    && let Some(folder) = e.folder
                {
                    fetch::remove_partial(&folder, &e.server, &e.partial);
                }
                ended = true;
            } else {
                i += 1;
            }
        }
        ended
    }

    /// Reads download `id`'s news. True when its state changed.
    fn catalog_download_poll(&mut self, id: u64, effects: &mut Vec<Effect>) -> bool {
        // A server changed since the download started: it stops, its
        // partial file kept for Enter to try again.
        let stale = self.item(id).is_some_and(|i| {
            self.catalog_server(&i.book.server).is_none()
                || i.epoch != Some(self.catalog_server_epoch(&i.book.server))
        });
        if stale {
            if let Some(item) = self.item_mut(id) {
                let state = std::mem::replace(&mut item.state, State::Stale);
                let book = item.book.clone();
                let at = item.partial_at.clone();
                let at = at.or_else(|| self.catalog_download_folder(&book.server));
                self.catalog_download_let_go(state, &book, at, false);
            }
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
            self.catalog_download_fail(id, m);
            changed = true;
        }
        changed
    }

    /// One event of download `id`.
    fn catalog_download_event(&mut self, id: u64, event: Event, effects: &mut Vec<Effect>) -> bool {
        match event {
            Event::Opened { validator, total } => {
                if let Some(item) = self.item_mut(id) {
                    item.book.validator = validator.filter(|v| validator_ok(v));
                    if let State::Running(run) = &mut item.state {
                        run.total = total.or(item.book.length);
                    }
                }
                // The validator is kept for a resume after a restart.
                self.catalog_downloads_save();
                false
            }
            Event::Progress(kept) => {
                let mut tenth_now = None;
                if let Some(item) = self.item_mut(id)
                    && let State::Running(run) = &mut item.state
                {
                    run.kept = kept;
                    if let Some(total) = run.total.filter(|&t| t > 0) {
                        let tenth = (kept.min(total) * 10 / total).min(9);
                        if tenth > run.said {
                            run.said = tenth;
                            tenth_now = Some(tenth * 10);
                        }
                    }
                }
                // At a new tenth, at most once in ten seconds for all
                // downloads, and never over continuous reading.
                let quiet = self
                    .catalog_downloads
                    .said_at
                    .is_some_and(|t| t.elapsed() < PROGRESS_GAP);
                if let Some(percent) = tenth_now
                    && !quiet
                    && self.playback != Playback::Reading
                {
                    let title = self
                        .item(id)
                        .map(|i| self.catalog_download_title(&i.book))
                        .unwrap_or_default();
                    let m = self.msg_args(
                        "catalog-download-progress",
                        &args!["percent" => percent, "title" => title],
                    );
                    self.say_progress(&m);
                    self.catalog_downloads.said_at = Some(Instant::now());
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
                    .map(|i| self.catalog_download_title(&i.book))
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
                self.catalog_download_fail(id, m);
                true
            }
            Event::Failed(f) => {
                self.catalog_download_failed(id, f);
                true
            }
            Event::NotSaved => {
                let title = self
                    .item(id)
                    .map(|i| self.catalog_download_title(&i.book))
                    .unwrap_or_default();
                let reason = self.msg("catalog-reason-not-saved");
                let m = self.msg_args(
                    "catalog-download-failed",
                    &args!["title" => title, "reason" => reason.as_str()],
                );
                self.error(&m);
                self.catalog_download_fail(id, reason);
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
        let mut book = Book {
            server: server.clone(),
            server_name: item.book.server_name.clone(),
            entry: item.book.entry.clone(),
            link: item.book.link.clone(),
            updated: item.book.updated.clone(),
            format: item.book.media.clone(),
            size,
            title: item.book.title.clone(),
            sample: item.book.sample,
            ..Book::default()
        };
        let readable = item.format.readable();
        let (read, later, opened_then) = (item.read, item.book.later, item.opened_then.clone());
        let title = self.catalog_download_title(&item.book);
        let server_name = item.book.server_name.clone();
        // What the server learned (a sign-in that worked, Digest) goes to
        // the saved servers.
        if let Some(client) = client {
            self.catalog_learned(&server, Endpoint::Catalog, &client);
        }
        if let (Some(folder), Some(name)) =
            (path.parent(), path.file_name().and_then(|n| n.to_str()))
        {
            // A newer copy keeps the book's own sync choice: that of the
            // newest earlier copy of the same server and entry, if it is
            // still one a book may have.
            if !book.sample {
                let earlier = self
                    .catalog_download_record(folder)
                    .find(folder, &server, &book.entry)
                    .map(|(_, b)| b.sync.clone())
                    .unwrap_or_default();
                if self.catalog_sync_choice_ok(&earlier) {
                    book.sync = earlier;
                }
            }
            match record::update(folder, |r| {
                r.books.insert(name.to_owned(), book);
            }) {
                Ok(record::Updated::Saved) => {}
                Ok(record::Updated::SetAside(kept)) => {
                    let m = self.msg_args(
                        "catalog-record-set-aside",
                        &args!["server" => server_name, "name" => kept],
                    );
                    self.note(&m);
                }
                Err(e) => log::warn!("catalog record: not saved ({:?})", e.kind()),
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
        // Opened at once only where the reader is waiting for it: in the
        // Downloads list or on the book's own catalog row, with nothing
        // else open, nothing read aloud or dictated, and the same document
        // as when it was chosen. Anywhere else a background event changes
        // no focus: the row says "Ready", one line says so, and it opens
        // on the reader's Enter.
        let same = self.catalog_download_current() == opened_then;
        let entry = self
            .item(id)
            .map(|i| i.book.entry.clone())
            .unwrap_or_default();
        let waiting_here = self.list_model.is_some()
            && (self.list == Some(ListKind::CatalogDownloads)
                || self.catalog_showing_book(&server, &entry));
        let busy = self.confirmation_pending()
            || self.mode.is_prompt()
            || self.edit.is_some()
            || self.settings_screen.is_some()
            || self.playback == Playback::Reading
            || self.dictation_status().is_active();
        if same && waiting_here && !busy {
            effects.extend(self.dispatch_inner(Command::Open(path)));
        } else {
            if let Some(item) = self.item_mut(id) {
                item.ready = true;
            }
            let m = self.msg_args("catalog-download-ready", &args!["title" => title]);
            self.note(&m);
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

    /// Download `id` waits for the reader: its row says so, and one line
    /// says it once. Nothing opens until the reader presses Enter on it.
    fn catalog_download_wait(&mut self, id: u64, pending: Pending) {
        let Some(item) = self.item(id) else {
            return;
        };
        let title = self.catalog_download_title(&item.book);
        let server = self.catalog_server_name(&item.book.server);
        let m = if pending == Pending::Password {
            self.msg_args(
                "catalog-download-password-needed",
                &args!["server" => server, "title" => title],
            )
        } else {
            self.msg_args("catalog-download-waiting-answer", &args!["title" => title])
        };
        if let Some(item) = self.item_mut(id) {
            item.state = State::Asking(pending);
        }
        self.note(&m);
    }

    /// Download `id` failed: it waits for the reader, or says why in
    /// words. A refusal's partial file goes; a broken one stays for a
    /// resume until the row leaves the list.
    fn catalog_download_failed(&mut self, id: u64, failure: Failure) {
        let Some(item) = self.item(id) else {
            return;
        };
        let server = item.book.server.clone();
        let title = self.catalog_download_title(&item.book);
        let name = self.catalog_server_name(&server);
        match failure {
            Failure::Stopped => {
                if let Some(item) = self.item_mut(id) {
                    item.state = State::Stopped;
                }
            }
            Failure::PlainLinkNotAllowed => self.catalog_download_wait(id, Pending::PlainLink),
            Failure::PrivateAddress {
                host,
                own_server: false,
            } => self.catalog_download_wait(id, Pending::PrivateLink(host)),
            Failure::PrivateAddress {
                host,
                own_server: true,
            } => self.catalog_download_wait(id, Pending::Home(host)),
            Failure::PlainHttpNotAllowed => self.catalog_download_wait(id, Pending::PlainHttp),
            Failure::SignInNeeded(_) => self.catalog_download_wait(id, Pending::Password),
            Failure::SignInRefused => {
                // The saved servers drop a password the server refused;
                // none is kept from a download.
                self.catalog_password_refused(&server, Endpoint::Catalog);
                let m = self.msg_args("catalog-sign-in-refused", &args!["server" => name]);
                self.error(&m);
                self.catalog_download_fail(id, m);
                self.catalog_download_drop_partial(id);
            }
            Failure::Failed(Reason::NoNetwork) => {
                let m = self.msg("catalog-offline");
                self.error(&m);
                let reason = self.msg(Reason::NoNetwork.message_id());
                self.catalog_download_fail(id, reason);
            }
            Failure::Failed(r) => {
                let reason = self.msg(r.message_id());
                let m = self.msg_args(
                    "catalog-download-failed",
                    &args!["title" => title, "reason" => reason.as_str()],
                );
                self.error(&m);
                self.catalog_download_fail(id, reason);
                if r == Reason::TooLarge {
                    self.catalog_download_drop_partial(id);
                }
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
                self.catalog_download_fail(id, m);
                self.catalog_download_drop_partial(id);
            }
        }
    }

    // ---- Questions ----

    /// The question download `id` waits for, asked now: only ever from
    /// the reader's Enter on its row in Downloads.
    fn catalog_download_ask_pending(&mut self, id: u64, pending: Pending) -> Vec<Effect> {
        let Some(item) = self.item(id) else {
            return self.catalog_downloads_show(Some(0));
        };
        let server = item.book.server.clone();
        let title = self.catalog_download_title(&item.book);
        let name = self.catalog_server_name(&server);
        let host = item
            .full
            .as_ref()
            .and_then(SecretLink::host)
            .or_else(|| SecretLink::from_stored(&item.book.link).and_then(|l| l.host()))
            .unwrap_or_else(|| name.clone());
        let q = match &pending {
            Pending::Password => {
                self.list = None;
                self.list_model = None;
                return self.catalog_ask_password(&server, Endpoint::Catalog, Some(after_password));
            }
            Pending::PlainLink => self.msg_args(
                "catalog-plain-download-ask",
                &args!["title" => title, "host" => host],
            ),
            Pending::PrivateLink(host) => self.msg_args(
                "catalog-download-private-link-ask",
                &args!["title" => title, "host" => host.as_str()],
            ),
            Pending::Home(host) => self.msg_args(
                "catalog-home-server-ask",
                &args!["server" => name, "host" => host.as_str()],
            ),
            Pending::PlainHttp => self.msg_args("catalog-plain-http-ask", &args!["server" => name]),
        };
        self.catalog_download_present(Ask::Pending(id, pending), q)
    }

    /// Asks `ask` (y or n), the list kept to come back to. Called only on
    /// the reader's own key, over the list it was pressed in.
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
                    .map(|i| self.catalog_download_title(&i.book))
                    .unwrap_or_default();
                if yes {
                    // Stopped by the reader: its partial file goes once
                    // the thread has ended.
                    if let Some(item) = self.item_mut(id)
                        && matches!(item.state, State::Running(_))
                    {
                        let state = std::mem::replace(&mut item.state, State::Stopped);
                        let book = item.book.clone();
                        let at = item.partial_at.clone();
                        let at = at.or_else(|| self.catalog_download_folder(&book.server));
                        self.catalog_download_let_go(state, &book, at, true);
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
                        .map(|i| self.catalog_download_title(&i.book))
                        .unwrap_or_default();
                    let m =
                        self.msg_args("catalog-download-still-running", &args!["title" => title]);
                    self.tell(&m);
                    return self.catalog_download_back(back);
                }
                // Stopped, and kept to be offered again next time, its
                // partial file with it.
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
            Ask::Pending(id, pending) => {
                let Some(server) = self.item(id).map(|i| i.book.server.clone()) else {
                    return self.catalog_download_back(back);
                };
                if !yes {
                    let m = self.msg("catalog-stopped");
                    self.tell(&m);
                    self.catalog_download_fail(id, m);
                    self.catalog_download_drop_partial(id);
                    return self.catalog_download_back(back);
                }
                // The yes goes to this server's client only (B3, B4, R4).
                match self.catalog_client(&server) {
                    Ok((client, _)) => match pending {
                        Pending::PlainLink => client.allow_plain_links(),
                        Pending::PrivateLink(_) => client.allow_private_links(),
                        Pending::Home(_) => {
                            client.allow_home_server();
                            self.catalog_save_answer(&server, Endpoint::Catalog, Answer::Home);
                        }
                        Pending::PlainHttp => {
                            client.allow_plain_http();
                            self.catalog_save_answer(&server, Endpoint::Catalog, Answer::PlainHttp);
                        }
                        Pending::Password => {}
                    },
                    Err(m) => {
                        self.error(&m);
                        self.catalog_download_fail(id, m);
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

    // ---- Test support for the two apps ----
    //
    // Compiled only with `test-support`, which only the two apps'
    // dev-dependencies switch on ([`crate::testing`]): never in a release,
    // the lean build or the `catalogs` feature.

    /// A made-up download of saved server `server`, waiting; its id.
    #[cfg(feature = "test-support")]
    fn catalog_download_test_item(&mut self, server: &str, title: &str) -> u64 {
        let mark = self.catalog_download_mark(server);
        let epoch = self.catalog_server_epoch(server);
        let d = &mut self.catalog_downloads;
        d.loaded = true;
        d.next += 1;
        let id = d.next;
        d.items.push(Item {
            id,
            book: Saved {
                server: server.to_owned(),
                server_name: server.to_owned(),
                entry: format!("urn:example:{id}"),
                title: clean_text(title, TITLE_MAX),
                link: "https://books.example.org/get/1".into(),
                media: "text/plain".into(),
                later: true,
                mark,
                ..Saved::default()
            },
            full: None,
            format: Format::Text,
            read: false,
            epoch: Some(epoch),
            state: State::Waiting,
            opened_then: None,
            partial_at: None,
            ready: false,
        });
        id
    }

    /// A download of saved server `server` comes to need the reader, as a
    /// background download's answer would make it: a link into the
    /// reader's own network, or a password when `password`.
    #[cfg(feature = "test-support")]
    pub(crate) fn catalog_download_test_needs(
        &mut self,
        server: &str,
        title: &str,
        password: bool,
    ) {
        if self.catalog_server(server).is_none() {
            return;
        }
        let id = self.catalog_download_test_item(server, title);
        let pending = if password {
            Pending::Password
        } else {
            Pending::PrivateLink("192.0.2.7".into())
        };
        self.catalog_download_wait(id, pending);
    }

    /// A "Download and read" of saved server `server` finishes in the
    /// background with the book at `path` (already written): what the
    /// tick does when its thread says it is done. Only for a book in the
    /// server's own downloads folder, through the same folder check as
    /// every download; anything else is refused and nothing is written.
    #[cfg(feature = "test-support")]
    pub(crate) fn catalog_download_test_done(
        &mut self,
        server: &str,
        title: &str,
        path: PathBuf,
    ) -> Vec<Effect> {
        let inside = self.catalog_server(server).is_some()
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(name::is_plain)
            && path.is_file()
            && match (path.parent(), self.catalog_download_folder(server)) {
                (Some(here), Some(own)) => {
                    std::fs::canonicalize(here).ok().is_some()
                        && std::fs::canonicalize(here).ok() == std::fs::canonicalize(own).ok()
                }
                _ => false,
            };
        if !inside {
            return Vec::new();
        }
        let id = self.catalog_download_test_item(server, title);
        if let Some(item) = self.item_mut(id) {
            item.read = true;
            item.book.later = false;
        }
        let size = std::fs::metadata(&path).map_or(0, |m| m.len());
        let mut effects = Vec::new();
        self.catalog_download_done(id, path, size, &mut effects);
        effects
    }

    /// How many downloads wait for the reader.
    #[cfg(feature = "test-support")]
    pub(crate) fn catalog_downloads_test_waiting(&self) -> usize {
        self.catalog_downloads
            .items
            .iter()
            .filter(|i| matches!(i.state, State::Asking(_)))
            .count()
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
        let title = self.catalog_download_title(&item.book);
        let c = self.cat();
        match &item.state {
            State::Waiting => c.fmt(
                "name-catalog-download-row-waiting",
                &args!["title" => title],
            ),
            State::Asking(Pending::Password) => c.fmt(
                "name-catalog-download-row-password",
                &args!["title" => title],
            ),
            State::Asking(_) => c.fmt("name-catalog-download-row-asking", &args!["title" => title]),
            State::Held if item.book.cut && item.full.is_none() => c.fmt(
                "name-catalog-download-row-choose-again",
                &args!["title" => title],
            ),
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
            State::Done(_) if item.ready => {
                c.fmt("name-catalog-download-row-ready", &args!["title" => title])
            }
            State::Done(_) => c.fmt("name-catalog-download-row-done", &args!["title" => title]),
            State::Saved(_) => c.fmt("name-catalog-download-row-saved", &args!["title" => title]),
            State::Failed(reason) => c.fmt(
                "name-catalog-download-row-failed",
                &args!["title" => title, "reason" => reason.as_str()],
            ),
            State::Stale if self.catalog_download_retryable(item) => {
                c.fmt("name-catalog-download-row-stale", &args!["title" => title])
            }
            State::Stale => c.fmt(
                "name-catalog-download-row-stale-final",
                &args!["title" => title],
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
                let done: Vec<u64> = self
                    .catalog_downloads
                    .items
                    .iter()
                    .filter(|i| i.state.finished())
                    .map(|i| i.id)
                    .collect();
                let count = done.len();
                for id in done {
                    self.catalog_download_remove(id);
                }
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

    /// Enter on download `id`: answers what it waits for, starts it, tries
    /// it again, or reads it.
    fn catalog_download_enter(&mut self, id: u64, n: usize) -> Vec<Effect> {
        let Some(item) = self.item(id) else {
            return self.catalog_downloads_show(Some(n));
        };
        let server = item.book.server.clone();
        match &item.state {
            State::Done(path) => {
                let path = path.clone();
                if let Some(item) = self.item_mut(id) {
                    item.ready = false;
                }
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
                    &args!["title" => self.catalog_download_title(&item.book), "folder" => folder],
                );
                self.tell(&m);
            }
            State::Asking(pending) => {
                let pending = pending.clone();
                if !self.catalog_download_retryable(item) {
                    return self.catalog_download_not_again(id, n);
                }
                self.pending_list_focus = Some(n);
                return self.catalog_download_ask_pending(id, pending);
            }
            State::Held | State::Failed(_) | State::Stale | State::Stopped => {
                // Started again under what the server is now, only while
                // it is what it was when the book was chosen.
                if !self.catalog_download_retryable(item) {
                    return self.catalog_download_not_again(id, n);
                }
                let epoch = self.catalog_server_epoch(&server);
                if let Some(item) = self.item_mut(id) {
                    item.epoch = Some(epoch);
                    item.state = State::Waiting;
                    item.opened_then = None;
                }
                let title = self
                    .item(id)
                    .map(|i| self.catalog_download_title(&i.book))
                    .unwrap_or_default();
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
            State::Waiting | State::Running(_) => {
                let row = self.catalog_download_row(item);
                self.tell(&row);
            }
        }
        self.list_reshow_quiet = true;
        self.catalog_downloads_show(Some(n))
    }

    /// Enter on a download that cannot be tried again: why, in words. Its
    /// row says so from now on.
    fn catalog_download_not_again(&mut self, id: u64, n: usize) -> Vec<Effect> {
        let Some(item) = self.item(id) else {
            return self.catalog_downloads_show(Some(n));
        };
        let m = if item.book.cut && item.full.is_none() {
            self.msg_args(
                "catalog-download-link-not-kept",
                &args!["title" => self.catalog_download_title(&item.book)],
            )
        } else {
            let name = self.catalog_server_name(&item.book.server);
            self.msg_args("catalog-download-stale", &args!["server" => name])
        };
        self.error(&m);
        if !matches!(self.item(id).map(|i| &i.state), Some(State::Failed(_))) {
            self.catalog_download_stale(id);
        }
        self.catalog_downloads_save();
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
        let title = self
            .item(id)
            .map(|i| self.catalog_download_title(&i.book))
            .unwrap_or_default();
        match key {
            ListKey::Escape | ListKey::Delete if running => {
                let q = self.msg_args("catalog-download-cancel-ask", &args!["title" => title]);
                self.pending_list_focus = Some(n);
                Some(self.catalog_download_present(Ask::Cancel(id), q))
            }
            ListKey::Delete => {
                self.catalog_download_remove(id);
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
