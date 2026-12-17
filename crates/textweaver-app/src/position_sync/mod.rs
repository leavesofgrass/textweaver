//! Reading position sync in the app (H2 to H8, R6): which server a book
//! syncs with, the place sent and received, when, and the question when
//! another device is somewhere else.
//!
//! Every rule about places lives in textweaver_catalog and is only called
//! here: the forms and the landing ([`place`], over
//! `textweaver_catalog::position::land`, which lands textweaver's own
//! position string exactly and any other device's string at the start of
//! the chapter it names), the direction and the decision between two
//! places (`position::decide`), the reading of every answer
//! (`kosync::read_fetch`, `kosync::read_send`). Every request is built
//! through the saved servers (crate::catalog_servers): the sync address's
//! config and the shared gate at the server's epoch, every time; its
//! consents, password and "same sign-in" only through their functions.
//!
//! Everything that waits is bound to what allowed it, and checked again
//! at the moment it would act:
//!
//! - a request, a send waiting for the gap, and a question carry the
//!   server's epoch; when it moves (Sign out, an edit, a consent taken
//!   back, a refused or new password, Forget) they go, unsent and unasked,
//!   and an answer that comes for an old epoch is thrown away whole;
//! - every send asks, at the moment of sending, which server the book
//!   syncs with now and whether that server's direction sends;
//! - an offer asks, at the moment it would move the reader, whether the
//!   same book is open, still syncs with that server, and the server
//!   still receives.
//!
//! Requests run on threads of their own ([`request`]); opening a book and
//! reading never wait for one. Nothing a server sent, and no address, user
//! name or key, reaches a message or a log: words name a server by its
//! name and a host only. Messages from automatic requests are polite, so
//! they never speak over reading aloud.

mod cli;
mod place;
mod request;
mod store;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use textweaver_catalog::kosync::{
    self, AUTOMATIC_GAP_SECS, Fetched, OFFER_WAIT_SECS, PlaceReceived, PlaceSent, Sent, UserKey,
};
use textweaver_catalog::position::{
    self as pos, Ahead, Behind, Decision, Direction, Fraction, Landing, Rules, Stay, Way,
};
use textweaver_core::CharPos;
use textweaver_lexicon::args;
use textweaver_store::catalog_settings::{SyncAhead, SyncBehind, SyncDirection, SyncMatch};

use crate::app::{App, ListKind};
use crate::catalog_download::BookRecord;
use crate::catalog_http::{Cancel, Client, Failure};
use crate::catalog_servers::{Answer, ConfigProblem, Endpoint};
use crate::command::{Confirm, Effect};
use crate::nav::ReadAfter;
use crate::playback::Playback;

use place::{Label, Shape};
use request::{Naming, NewPlace, Op, Outcome, Work};
pub(crate) use store::Choice;
use store::Own;

/// How long quitting waits for requests under way.
const SHUTDOWN_WAIT: Duration = Duration::from_secs(6);

/// What one request was for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JobKind {
    /// The other devices' place.
    Fetch,
    /// This place.
    Send,
    /// A place kept earlier.
    Resend,
}

/// A request under way.
#[derive(Debug)]
struct Job {
    server: String,
    book: String,
    /// The server's epoch when the request was made.
    epoch: u64,
    mark: String,
    client: Arc<Client>,
    kind: JobKind,
    /// "Sync my place now": every end is said in words.
    manual: bool,
    /// A manual send says "Place sent" (not after a place not found,
    /// which was the answer).
    answer: bool,
    /// The titles switch and the HTTP sign-in it was built with.
    titles: bool,
    basic: bool,
    rx: Receiver<Outcome>,
    cancel: Cancel,
}

/// An automatic send waiting for the 25 seconds since the last.
#[derive(Clone, Debug)]
struct Due {
    server: String,
    epoch: u64,
    path: PathBuf,
    here: place::Here,
    at: Instant,
}

/// Another device's place, offered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    book: String,
    server: String,
    /// The server's epoch when the place came.
    epoch: u64,
    way: Way,
    /// Go without asking (always go, further on).
    go: bool,
    target: CharPos,
    label: Label,
    device: String,
    device_id: String,
    progress: String,
    time: Option<i64>,
    manual: bool,
}

/// A yes-or-no question of position sync.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Question {
    /// Go to another device's place?
    Offer(Box<Offer>),
    /// Is the sync server on your own network?
    Home {
        server: String,
        epoch: u64,
        host: String,
        manual: bool,
    },
    /// Sign in to sync without encryption?
    PlainHttp {
        server: String,
        epoch: u64,
        manual: bool,
    },
}

impl Question {
    fn server(&self) -> &str {
        match self {
            Question::Offer(o) => &o.server,
            Question::Home { server, .. } | Question::PlainHttp { server, .. } => server,
        }
    }

    fn epoch(&self) -> u64 {
        match self {
            Question::Offer(o) => o.epoch,
            Question::Home { epoch, .. } | Question::PlainHttp { epoch, .. } => *epoch,
        }
    }
}

/// A row of "Position sync for this book".
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    /// Sync with this server.
    Server(String),
    /// No sync for this book.
    Off,
    /// As other books: the server it was downloaded from, else the
    /// setting for other books.
    Default,
}

/// Which server a book syncs with now.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Target {
    Server(String),
    /// Turned off for this book.
    Off,
    /// No server.
    None,
}

/// What a request is built with, read at the moment of the request.
struct Conn {
    client: Arc<Client>,
    user: String,
    key: UserKey,
    epoch: u64,
    naming: Naming,
    direction: Direction,
    titles: bool,
    basic: bool,
    mark: String,
}

/// Position sync's state in this session.
#[derive(Debug, Default)]
pub(crate) struct PositionSync {
    jobs: Vec<Job>,
    /// The question open now.
    pub(crate) question: Option<Question>,
    /// A question waiting for a pause in reading aloud, and since when.
    waiting: Option<(Question, Instant)>,
    /// What was said once this session: (server or book, what).
    said: BTreeSet<(String, &'static str)>,
    /// The last automatic call for each book.
    last_auto: BTreeMap<String, Instant>,
    /// The last place sent for each book.
    last_sent: BTreeMap<String, String>,
    /// Automatic sends waiting for the gap, by book.
    due: BTreeMap<String, Due>,
    was_reading: bool,
    /// When this reading aloud began.
    reading_since: Option<Instant>,
    /// The tick's clock, while a tick runs.
    clock: Option<Instant>,
    /// The file's contents, read once.
    kept: Option<store::Kept>,
    /// The file of each book opened this session, by library key: where
    /// its download record is read.
    files: BTreeMap<String, PathBuf>,
    /// What each book's download record says, as read last, with the
    /// settings it was read under ([`App::ps_record`]).
    records: BTreeMap<String, (String, BookRecord)>,
    /// The command line: nothing automatic, on opening, leaving or
    /// quitting (crate::catalog_cli).
    pub(crate) quiet: bool,
    /// The command line's `tw position` under way: what it does instead
    /// of offering, sending or asking again.
    pub(crate) cli: Option<crate::catalog_cli::PositionOp>,
    /// The command line's run: its push flag and its sign-in check.
    cli_run: cli::CliRun,
}

fn direction(d: SyncDirection) -> Direction {
    match d {
        SyncDirection::Both => Direction::Both,
        SyncDirection::ReceiveOnly => Direction::ReceiveOnly,
        SyncDirection::SendOnly => Direction::SendOnly,
    }
}

fn ahead(a: SyncAhead) -> Ahead {
    match a {
        SyncAhead::Ask => Ahead::Ask,
        SyncAhead::Always => Ahead::Always,
        SyncAhead::Never => Ahead::Never,
    }
}

fn behind(b: SyncBehind) -> Behind {
    match b {
        SyncBehind::Ignore => Behind::Ignore,
        SyncBehind::Ask => Behind::Ask,
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// What a place sent is compared by, to send nothing when nothing moved.
fn sent_key(here: &place::Here) -> String {
    format!("{}|{}", here.progress, here.fraction.ten_thousandths())
}

/// After a password typed, or an address accepted, for "Sync my place
/// now": it runs again.
fn now_after_answer(app: &mut App, _id: &str, _end: Endpoint) -> Vec<Effect> {
    if app.position_sync.cli.is_some() {
        return app.position_sync_cli_again();
    }
    app.position_sync_now()
}

impl App {
    // ----- What is kept, and the book's own choice ------------------------

    fn ps_kept(&mut self) -> &mut store::Kept {
        if self.position_sync.kept.is_none() {
            let mut kept = self
                .paths
                .as_ref()
                .map(|p| store::read(&p.state_dir()))
                .unwrap_or_default();
            kept.drop_old(unix_now());
            self.position_sync.kept = Some(kept);
        }
        self.position_sync.kept.get_or_insert_with(Default::default)
    }

    fn ps_save(&mut self) {
        let Some(dir) = self.paths.as_ref().map(|p| p.state_dir()) else {
            return;
        };
        if let Some(kept) = &self.position_sync.kept {
            store::write(&dir, kept);
        }
    }

    /// Drops the kept places that `keep` refuses, and saves when any went.
    fn ps_unkeep_where(&mut self, drop: impl Fn(&store::Unsent) -> bool) {
        let kept = self.ps_kept();
        let before = kept.unsent.len();
        kept.unsent.retain(|u| !drop(u));
        if kept.unsent.len() != before {
            self.ps_save();
        }
    }

    /// The file of book `book` (a library key): the open book's, else one
    /// opened earlier this session.
    fn ps_book_file(&self, book: &str) -> Option<PathBuf> {
        if let Some(s) = self.session.as_ref()
            && s.key.0 == book
        {
            return s.doc.meta.path.clone();
        }
        self.position_sync.files.get(book).cloned()
    }

    /// What book `book`'s download record (R10) says
    /// ([`App::catalog_book_state`]), read once and kept: the tick reads
    /// no disk. Read again when the book is opened, its choice is set, a
    /// server is forgotten or changed, or the saved servers or their
    /// downloads folders differ from when it was read.
    fn ps_record(&mut self, book: &str) -> BookRecord {
        let stamp = self.ps_record_stamp();
        if let Some((s, r)) = self.position_sync.records.get(book)
            && *s == stamp
        {
            return r.clone();
        }
        let r = match self.ps_book_file(book) {
            Some(file) => self.catalog_book_state(&file),
            None => BookRecord::None,
        };
        self.position_sync
            .records
            .insert(book.to_owned(), (stamp, r.clone()));
        r
    }

    /// What a record's trust depends on in the settings: the saved
    /// servers and the downloads folders.
    fn ps_record_stamp(&self) -> String {
        let c = &self.settings.catalogs;
        let mut out = c.folder.clone();
        for (id, s) in c.servers.iter() {
            out.push('\n');
            out.push_str(id);
            out.push('\n');
            out.push_str(&s.folder);
        }
        out
    }

    /// The server book `book` (a library key) was downloaded from, by
    /// id, from its trusted download record. None for a book with no
    /// record, a sample, or a record no longer trusted. For tests:
    /// [`Self::ps_target`] decides from one reading.
    #[cfg(test)]
    pub(crate) fn position_sync_book_origin(&mut self, book: &str) -> Option<String> {
        match self.ps_record(book) {
            BookRecord::Trusted(b) if !b.sample => Some(b.server),
            _ => None,
        }
    }

    /// Book `book`'s own sync choice: from its trusted download record;
    /// for a book with no record or one no longer trusted, "off" kept in
    /// position sync's file. None for a sample or no choice. For tests:
    /// [`Self::ps_target`] decides from one reading.
    #[cfg(test)]
    pub(crate) fn position_sync_book_choice(&mut self, book: &str) -> Option<Choice> {
        match self.ps_record(book) {
            BookRecord::Trusted(b) if !b.sample => match b.sync.as_str() {
                "" => None,
                "off" => Some(Choice::Off),
                id => Some(Choice::Server(id.to_owned())),
            },
            BookRecord::Trusted(_) => None,
            BookRecord::None | BookRecord::Untrusted { .. } => {
                (self.ps_kept().own(book) == Some(Own::Off)).then_some(Choice::Off)
            }
        }
    }

    /// Sets book `book`'s own sync choice; `None` is "as other books".
    /// A book with a trusted record keeps it there. A book with no record
    /// keeps "off" in position sync's file (only "off"); a book whose
    /// record is no longer trusted keeps "off" or "as other books" there.
    /// False, and nothing changed, for a sample, a server chosen for a
    /// book with no trusted record, or a record that could not be written.
    /// What waits for the book and no longer has its server goes: its
    /// send waiting for the gap, its kept places, a send waiting in the
    /// gate, and an offer waiting for a pause.
    pub(crate) fn position_sync_set_book_choice(
        &mut self,
        book: &str,
        choice: Option<Choice>,
    ) -> bool {
        let record = self.ps_record(book);
        let saved = match (&record, &choice) {
            (BookRecord::Trusted(b), _) if !b.sample => {
                let value = match &choice {
                    None => String::new(),
                    Some(Choice::Off) => "off".to_owned(),
                    Some(Choice::Server(id)) => id.clone(),
                };
                let written = self
                    .ps_book_file(book)
                    .is_some_and(|file| self.catalog_set_book_sync(&file, &value));
                if written {
                    // The record holds it now; nothing is kept here.
                    self.ps_kept().set_own(book, None);
                    self.ps_save();
                }
                written
            }
            (BookRecord::Trusted(_), _) | (BookRecord::Untrusted { sample: true, .. }, _) => false,
            (_, Some(Choice::Server(_))) => false,
            (BookRecord::None, c) => {
                let own = c.as_ref().map(|_| Own::Off);
                self.ps_kept().set_own(book, own);
                self.ps_save();
                true
            }
            (BookRecord::Untrusted { .. }, c) => {
                let own = match c {
                    Some(_) => Own::Off,
                    None => Own::AsOtherBooks,
                };
                self.ps_kept().set_own(book, Some(own));
                self.ps_save();
                true
            }
        };
        self.position_sync.records.remove(book);
        if !saved {
            return false;
        }
        let target = self.ps_target(book);
        let keeps = |server: &str| target == Target::Server(server.to_owned());
        if self
            .position_sync
            .due
            .get(book)
            .is_some_and(|d| !keeps(&d.server))
        {
            self.position_sync.due.remove(book);
        }
        if self
            .position_sync
            .waiting
            .as_ref()
            .is_some_and(|(q, _)| matches!(q, Question::Offer(o) if o.book == book))
        {
            self.position_sync.waiting = None;
        }
        self.ps_unkeep_where(|u| u.book == book && !keeps(&u.server));
        // A send of the book already waiting in its server's gate stops.
        self.position_sync_recheck();
        true
    }

    /// Stops every send under way that is no longer allowed as it was
    /// built: the book no longer syncs with that server, its direction no
    /// longer sends, its titles switch or HTTP sign-in changed, or its
    /// sync address is no longer the one saved. Each
    /// request's cancel flag is read in the gate's wait and before the
    /// request leaves, so a send waiting in the gate goes nowhere.
    /// Called when settings change and when a book's choice changes: the
    /// download records are read again. The tick runs [`Self::ps_recheck`]
    /// on what was read.
    pub(crate) fn position_sync_recheck(&mut self) {
        self.position_sync.records.clear();
        self.ps_recheck();
    }

    /// [`Self::position_sync_recheck`] on the records read before.
    fn ps_recheck(&mut self) {
        let jobs = std::mem::take(&mut self.position_sync.jobs);
        let mut kept = Vec::with_capacity(jobs.len());
        for job in jobs {
            let (titles, basic) = self.catalog_server(&job.server).map_or((None, None), |s| {
                (Some(s.sync_send_titles), Some(s.sync_basic))
            });
            let still = basic == Some(job.basic)
                && self.catalog_origin_ok(&job.server, Endpoint::Sync)
                && (job.kind == JobKind::Fetch
                    || (titles == Some(job.titles) && self.ps_may_send(&job.book, &job.server)));
            if still {
                kept.push(job);
            } else {
                job.cancel.store(true, Ordering::SeqCst);
            }
        }
        // Jobs made meanwhile (none: nothing here spawns) are kept too.
        kept.append(&mut self.position_sync.jobs);
        self.position_sync.jobs = kept;
    }

    /// Says that an answer came after a change and did nothing.
    fn ps_changed(&mut self, id: &str) {
        let m = self.msg(id);
        self.say_kind(
            &m,
            textweaver_a11y::Verbosity::Low,
            textweaver_a11y::Priority::Polite,
            textweaver_a11y::Importance::Routine,
        );
    }

    /// What server `id` leaves behind when it is forgotten (R9): its
    /// places waiting, its requests and its questions. The books' choices
    /// naming it leave their download records with the downloads lane's
    /// own forget (`catalog_downloads_forget`).
    pub(crate) fn position_sync_forget_server(&mut self, id: &str) {
        let ps = &mut self.position_sync;
        for job in ps.jobs.iter().filter(|j| j.server == id) {
            job.cancel.store(true, Ordering::SeqCst);
        }
        ps.jobs.retain(|j| j.server != id);
        ps.due.retain(|_, d| d.server != id);
        if ps.waiting.as_ref().is_some_and(|(q, _)| q.server() == id) {
            ps.waiting = None;
        }
        if ps.question.as_ref().is_some_and(|q| q.server() == id) {
            ps.question = None;
        }
        ps.said.retain(|(s, _)| s != id);
        ps.records.clear();
        self.ps_kept().forget_server(id);
        self.ps_save();
    }

    /// Server `id`'s epoch moved (the saved servers call this): every
    /// request, send and question made at an older epoch goes, unsent and
    /// unasked. A question still open from before says so as it goes.
    pub(crate) fn position_sync_epoch_moved(&mut self, id: &str) {
        let now = self.catalog_server_epoch(id);
        let ps = &mut self.position_sync;
        ps.records.clear();
        let stale = |server: &str, epoch: u64| server == id && epoch != now;
        for job in ps.jobs.iter().filter(|j| stale(&j.server, j.epoch)) {
            job.cancel.store(true, Ordering::SeqCst);
        }
        ps.jobs.retain(|j| !stale(&j.server, j.epoch));
        ps.due.retain(|_, d| !stale(&d.server, d.epoch));
        if ps
            .waiting
            .as_ref()
            .is_some_and(|(q, _)| stale(q.server(), q.epoch()))
        {
            ps.waiting = None;
        }
        if let Some(q) = ps.question.take_if(|q| stale(q.server(), q.epoch())) {
            self.ps_changed(match q {
                Question::Offer(_) => "position-sync-changed-not-moved",
                _ => "position-sync-changed-not-saved",
            });
        }
    }

    // ----- Which server, and the request's settings ------------------------

    /// The open book: its library key and file.
    fn ps_book(&self) -> Option<(String, PathBuf)> {
        let s = self.session.as_ref()?;
        Some((s.key.0.clone(), s.doc.meta.path.clone()?))
    }

    fn ps_synced(&self, id: &str) -> bool {
        self.catalog_server(id).is_some_and(|s| s.has_sync())
    }

    fn ps_direction(&self, id: &str) -> Option<Direction> {
        self.catalog_server(id).map(|s| direction(s.sync_direction))
    }

    /// The server book `book` syncs with (H2): its own choice, else the
    /// server it came from, else the setting for other books. A book
    /// pinned to a server that has no sync address now syncs with none.
    /// A book whose record is no longer trusted (its server forgotten, its
    /// folder no longer the server's own) fails closed: it syncs with no
    /// server unless the reader chose "As other books" for it again.
    fn ps_target(&mut self, book: &str) -> Target {
        let own = self.ps_kept().own(book);
        match self.ps_record(book) {
            // A sample is not the book: its place is never synced as the
            // book's.
            BookRecord::Trusted(b) if b.sample => return Target::None,
            BookRecord::Untrusted { sample: true, .. } => return Target::None,
            BookRecord::Trusted(b) => {
                match b.sync.as_str() {
                    "off" => return Target::Off,
                    "" => {}
                    id if self.ps_synced(id) => return Target::Server(id.to_owned()),
                    _ => return Target::None,
                }
                if self.ps_synced(&b.server) {
                    return Target::Server(b.server);
                }
            }
            BookRecord::Untrusted { off, .. } => match own {
                Some(Own::Off) => return Target::Off,
                Some(Own::AsOtherBooks) => {}
                None if off => return Target::Off,
                None => return Target::None,
            },
            BookRecord::None => {
                if own == Some(Own::Off) {
                    return Target::Off;
                }
            }
        }
        let other = self.settings.catalogs.sync_other_books.clone();
        if !other.is_empty() && self.ps_synced(&other) {
            Target::Server(other)
        } else {
            Target::None
        }
    }

    /// True when book `book`'s place may go to server `id` now: the book
    /// syncs with it and its direction sends.
    fn ps_may_send(&mut self, book: &str, id: &str) -> bool {
        self.ps_target(book) == Target::Server(id.to_owned())
            && self.ps_direction(id).is_some_and(|d| d.sends())
    }

    /// True when server `id` may move the reader in book `book` now.
    fn ps_may_receive(&mut self, book: &str, id: &str) -> bool {
        self.ps_target(book) == Target::Server(id.to_owned())
            && self.ps_direction(id).is_some_and(|d| d.receives())
    }

    fn ps_epoch_ok(&self, id: &str, epoch: u64) -> bool {
        self.catalog_server_epoch(id) == epoch
    }

    /// Says `text` as a fault: as an error when the reader asked, politely
    /// otherwise, so it never speaks over reading aloud.
    fn ps_fault(&mut self, manual: bool, text: &str) {
        if manual {
            self.error(text);
        } else {
            self.tell(text);
        }
    }

    /// The client and sign-in for server `id`'s sync address, as the
    /// saved servers give them now. `Err` holds what was said and shown;
    /// an automatic call says nothing and asks nothing.
    fn ps_connect(&mut self, id: &str, manual: bool) -> Result<Conn, Vec<Effect>> {
        self.catalog_check_origins();
        let quiet = || Err(vec![Effect::Redraw]);
        let Some(server) = self.catalog_server(id).cloned() else {
            return quiet();
        };
        let name = self.catalog_server_name(id);
        let mut config = match self.catalog_server_config(id, Endpoint::Sync) {
            Ok(c) => c,
            Err(ConfigProblem::AddressChanged) => {
                // Nothing is sent until the reader accepts the new address.
                if manual {
                    return Err(self.catalog_accept_address(
                        id,
                        Endpoint::Sync,
                        Some(now_after_answer),
                    ));
                }
                return quiet();
            }
            Err(problem) => {
                if manual {
                    let id_msg = match problem {
                        ConfigProblem::SecretMissing => "position-sync-secret-unreadable",
                        ConfigProblem::AddressBad => "position-sync-address-bad",
                        _ => "position-sync-no-address",
                    };
                    let m = self.msg_args(id_msg, &args!["server" => name]);
                    self.error(&m);
                }
                return quiet();
            }
        };
        let user = self.catalog_user(id, Endpoint::Sync);
        if user.is_empty() {
            if manual {
                let m = self.msg_args("catalog-user-missing", &args!["server" => name]);
                self.error(&m);
            }
            return quiet();
        }
        if kosync::check_user_name(&user).is_err() {
            if manual {
                let m = self.msg_args("position-sync-user-bad", &args!["server" => name]);
                self.error(&m);
            }
            return quiet();
        }
        // The password the saved servers put in the config (one read of
        // the credential store a request): the key is made from it.
        let Some(password) = config.credentials.as_ref().map(|c| c.password().clone()) else {
            if manual {
                return Err(self.catalog_ask_password(id, Endpoint::Sync, Some(now_after_answer)));
            }
            return quiet();
        };
        let Some(key) = UserKey::from_password(password.expose()) else {
            return quiet();
        };
        // The password goes as an HTTP sign-in only with the reader's
        // switch on (H4): the protocol's own headers carry the key.
        if !server.sync_basic {
            config.credentials = None;
        }
        // Places kept for another address or user of this server are
        // dropped here, never sent (R9).
        let mark = store::mark(&server.sync_origin, &user);
        let id_owned = id.to_owned();
        self.ps_unkeep_where(|u| u.server == id_owned && u.mark != mark);
        let gate = self.catalog_gate(id);
        let client = match Client::with_gate(config, gate) {
            Ok(c) => Arc::new(c),
            Err(_) => {
                if manual {
                    let m = self.msg_args("position-sync-unreachable", &args!["server" => name]);
                    self.error(&m);
                }
                return quiet();
            }
        };
        Ok(Conn {
            client,
            key,
            epoch: self.catalog_server_epoch(id),
            naming: match server.sync_match {
                SyncMatch::Content => Naming::Content,
                SyncMatch::FileName => Naming::FileName,
            },
            direction: direction(server.sync_direction),
            titles: server.sync_send_titles,
            basic: server.sync_basic,
            mark,
            user,
        })
    }

    /// Starts `op` for book `book` with `conn`.
    #[allow(clippy::too_many_arguments)]
    fn ps_spawn(
        &mut self,
        id: &str,
        book: &str,
        path: PathBuf,
        conn: Conn,
        op: Op,
        manual: bool,
        answer: bool,
    ) {
        let kind = match op {
            Op::Fetch => JobKind::Fetch,
            Op::Send(_) => JobKind::Send,
            Op::Resend(..) => JobKind::Resend,
        };
        let client = Arc::clone(&conn.client);
        let (titles, basic) = (conn.titles, conn.basic);
        let (rx, cancel) = request::start(Work {
            client: conn.client,
            user: conn.user,
            key: conn.key,
            path,
            naming: conn.naming,
            op,
        });
        self.position_sync.jobs.push(Job {
            server: id.to_owned(),
            book: book.to_owned(),
            epoch: conn.epoch,
            mark: conn.mark,
            client,
            kind,
            manual,
            answer,
            titles,
            basic,
            rx,
            cancel,
        });
    }

    /// The place here in the open book.
    fn ps_here(&self) -> Option<place::Here> {
        let s = self.session.as_ref()?;
        let at = self.reading_position().unwrap_or(s.cursor);
        Some(Shape::of(&s.doc).here(at))
    }

    /// A body's fields for `progress` and `fraction`: this computer's
    /// device name and id (the id made once, Machine scope), and the open
    /// book's titles only with the server's switch on now.
    fn ps_new_place(&mut self, progress: String, fraction: Fraction, titles: bool) -> NewPlace {
        let mut catalogs = self.settings.catalogs.clone();
        if catalogs.ensure_device_id() {
            let made = catalogs.device_id.clone();
            let _ = self.update_settings(|s| s.catalogs.device_id = made);
        }
        let metadata =
            titles
                .then_some(self.session.as_ref())
                .flatten()
                .map(|s| kosync::Metadata {
                    filename: s
                        .doc
                        .meta
                        .path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned()),
                    title: s.doc.meta.title.clone(),
                    authors: s.doc.meta.author.clone(),
                });
        NewPlace {
            progress,
            fraction,
            device: self.settings.catalogs.device_name.clone(),
            device_id: self.settings.catalogs.device_id.clone(),
            metadata,
        }
    }

    fn ps_clock(&self) -> Instant {
        self.position_sync.clock.unwrap_or_else(Instant::now)
    }

    // ----- When --------------------------------------------------------------

    /// A book was opened: its place on the server is fetched in the
    /// background (H7). Opening never waits for it. With a server that
    /// only sends, nothing is fetched, and a place kept for the book goes.
    pub(crate) fn position_sync_opened(&mut self) {
        if self.position_sync.quiet {
            return;
        }
        let Some((book, path)) = self.ps_book() else {
            return;
        };
        let now = self.ps_clock();
        self.position_sync.last_auto.insert(book.clone(), now);
        self.position_sync.files.insert(book.clone(), path.clone());
        self.position_sync.records.remove(&book);
        let Target::Server(id) = self.ps_target(&book) else {
            return;
        };
        let Ok(conn) = self.ps_connect(&id, false) else {
            return;
        };
        if !conn.direction.receives() {
            drop(conn);
            self.ps_resend_kept(&id, &book);
            return;
        }
        self.ps_spawn(&id, &book, path, conn, Op::Fetch, false, false);
    }

    /// The open book is being closed: its place is sent, and a fetch for
    /// it still under way is stopped.
    pub(crate) fn position_sync_leave(&mut self) {
        if self.position_sync.quiet {
            return;
        }
        let now = self.ps_clock();
        if let Some((book, _)) = self.ps_book() {
            for job in &self.position_sync.jobs {
                if job.book == book && job.kind == JobKind::Fetch {
                    job.cancel.store(true, Ordering::SeqCst);
                }
            }
            if self
                .position_sync
                .waiting
                .as_ref()
                .is_some_and(|(q, _)| matches!(q, Question::Offer(o) if o.book == book))
            {
                self.position_sync.waiting = None;
            }
        }
        self.ps_auto_send(now);
    }

    /// Quitting: the open book's place is sent, a send still waiting for
    /// the gap is kept for the next run, and requests under way are given
    /// a few seconds to end, so a place that could not go is kept.
    pub(crate) fn position_sync_shutdown(&mut self) {
        if self.position_sync.quiet {
            return;
        }
        self.position_sync_leave();
        let due = std::mem::take(&mut self.position_sync.due);
        for (book, d) in due {
            self.ps_keep_due(&book, d);
        }
        let end = Instant::now() + SHUTDOWN_WAIT;
        let jobs = std::mem::take(&mut self.position_sync.jobs);
        for job in jobs {
            let left = end.saturating_duration_since(Instant::now());
            if let Ok(outcome) = job.rx.recv_timeout(left) {
                let _ = self.ps_outcome(job, outcome);
            } else {
                job.cancel.store(true, Ordering::SeqCst);
            }
        }
    }

    /// A send waiting for the gap, at quitting: kept for the next run,
    /// when the book still syncs with that server, its direction sends,
    /// and the server's epoch has not moved.
    fn ps_keep_due(&mut self, book: &str, d: Due) {
        if !self.ps_epoch_ok(&d.server, d.epoch) || !self.ps_may_send(book, &d.server) {
            return;
        }
        let Ok(conn) = self.ps_connect(&d.server, false) else {
            return;
        };
        if !conn.direction.sends() || conn.epoch != d.epoch {
            return;
        }
        let doc = match conn.naming {
            Naming::Content => textweaver_catalog::fingerprint::partial_md5_of_file(&d.path).ok(),
            Naming::FileName => textweaver_catalog::fingerprint::file_name_md5(&d.path),
        };
        let Some(doc) = doc else {
            return;
        };
        let p = self.ps_new_place(d.here.progress.clone(), d.here.fraction, false);
        let body = PlaceSent::new(doc, p.progress, p.fraction, &p.device, &p.device_id, None);
        let place = store::Unsent::of(book, &d.server, &conn.mark, unix_now(), &body);
        self.ps_kept().keep(place);
        self.ps_save();
    }

    /// An automatic send of the place here (H7): nothing when nothing
    /// moved since the last; within 25 seconds of the last automatic call
    /// for the book it waits for the gap.
    fn ps_auto_send(&mut self, now: Instant) {
        let Some((book, path)) = self.ps_book() else {
            return;
        };
        let Target::Server(id) = self.ps_target(&book) else {
            return;
        };
        let Some(here) = self.ps_here() else {
            return;
        };
        if self.position_sync.last_sent.get(&book) == Some(&sent_key(&here)) {
            self.position_sync.due.remove(&book);
            return;
        }
        let gap = Duration::from_secs(AUTOMATIC_GAP_SECS);
        if let Some(&last) = self.position_sync.last_auto.get(&book)
            && now.saturating_duration_since(last) < gap
        {
            let epoch = self.catalog_server_epoch(&id);
            self.position_sync.due.insert(
                book,
                Due {
                    server: id,
                    epoch,
                    path,
                    here,
                    at: last + gap,
                },
            );
            return;
        }
        self.position_sync.due.remove(&book);
        self.ps_send(&id, &book, path, here, now, false, false);
    }

    /// Sends `here` for book `book` to server `id`, when the book syncs
    /// with that server now and its direction sends. An automatic send
    /// counts toward the gap.
    #[allow(clippy::too_many_arguments)]
    fn ps_send(
        &mut self,
        id: &str,
        book: &str,
        path: PathBuf,
        here: place::Here,
        now: Instant,
        manual: bool,
        answer: bool,
    ) -> Vec<Effect> {
        if self.ps_target(book) != Target::Server(id.to_owned()) {
            return vec![Effect::Redraw];
        }
        let conn = match self.ps_connect(id, manual) {
            Ok(c) => c,
            Err(e) => return e,
        };
        if !conn.direction.sends() {
            if manual {
                let name = self.catalog_server_name(id);
                let m = self.msg_args("position-sync-receive-only", &args!["server" => name]);
                self.tell(&m);
            }
            return vec![Effect::Redraw];
        }
        if !manual {
            self.position_sync.last_auto.insert(book.to_owned(), now);
        }
        self.position_sync
            .last_sent
            .insert(book.to_owned(), sent_key(&here));
        let place = self.ps_new_place(here.progress.clone(), here.fraction, conn.titles);
        self.ps_spawn(id, book, path, conn, Op::Send(place), manual, answer);
        vec![Effect::Redraw]
    }

    /// Sends again the place kept for the open book `book` and server
    /// `id`, when the book still syncs with it and its direction sends.
    /// The body is made anew with this computer's device name and id, and
    /// goes only when the book's file is still the document it was kept
    /// for and the mark is this address's and user's.
    fn ps_resend_kept(&mut self, id: &str, book: &str) {
        if self
            .position_sync
            .jobs
            .iter()
            .any(|j| j.server == id && j.book == book && j.kind != JobKind::Fetch)
        {
            return;
        }
        let Some((open, path)) = self.ps_book() else {
            return;
        };
        if open != book || !self.ps_may_send(book, id) {
            return;
        }
        let next = self
            .ps_kept()
            .unsent
            .iter()
            .find(|u| u.server == id && u.book == book)
            .cloned();
        let Some(next) = next else {
            return;
        };
        let Some(fraction) = Fraction::from_f64(next.percentage) else {
            return;
        };
        let Ok(conn) = self.ps_connect(id, false) else {
            return;
        };
        if !conn.direction.sends() || conn.mark != next.mark {
            return;
        }
        let place = self.ps_new_place(next.progress.clone(), fraction, conn.titles);
        self.ps_spawn(
            id,
            book,
            path,
            conn,
            Op::Resend(place, next.document.clone()),
            false,
            false,
        );
    }

    /// The tick: answers of requests, a pause or stop in reading aloud,
    /// the timer while reading, sends waiting for the gap, and a question
    /// waiting for a pause.
    pub(crate) fn position_sync_tick(&mut self, now: Instant) -> Vec<Effect> {
        self.position_sync.clock = Some(now);
        let effects = self.ps_tick(now);
        self.position_sync.clock = None;
        effects
    }

    fn ps_tick(&mut self, now: Instant) -> Vec<Effect> {
        // Settings changed without update_settings are caught here.
        self.ps_recheck();
        let mut effects = Vec::new();
        let jobs = std::mem::take(&mut self.position_sync.jobs);
        let mut running = Vec::new();
        let mut done = Vec::new();
        for job in jobs {
            if !self.ps_epoch_ok(&job.server, job.epoch) {
                // Made before Sign out, an edit or a consent taken back.
                job.cancel.store(true, Ordering::SeqCst);
                continue;
            }
            match job.rx.try_recv() {
                Ok(outcome) => done.push((job, outcome)),
                Err(TryRecvError::Empty) => running.push(job),
                Err(TryRecvError::Disconnected) => {}
            }
        }
        self.position_sync.jobs = running;
        for (job, outcome) in done {
            effects.extend(self.ps_outcome(job, outcome));
        }
        let reading = matches!(self.playback, Playback::Reading);
        if self.position_sync.was_reading && !reading {
            // Reading aloud stopped or paused: the place is sent.
            self.ps_auto_send(now);
        }
        if reading && !self.position_sync.was_reading {
            self.position_sync.reading_since = Some(now);
        }
        self.position_sync.was_reading = reading;
        if reading && let Some((book, _)) = self.ps_book() {
            let minutes = u64::from(self.settings.catalogs.sync_minutes);
            // Minutes since the later of the last automatic call and
            // the start of this reading.
            let since = self.position_sync.reading_since.unwrap_or(now);
            let last = self
                .position_sync
                .last_auto
                .get(&book)
                .map_or(since, |&l| l.max(since));
            let due = self.position_sync.due.contains_key(&book);
            if minutes > 0
                && !due
                && now.saturating_duration_since(last) >= Duration::from_secs(minutes * 60)
            {
                self.ps_auto_send(now);
            }
        }
        let ready: Vec<String> = self
            .position_sync
            .due
            .iter()
            .filter(|(_, d)| d.at <= now)
            .map(|(b, _)| b.clone())
            .collect();
        for book in ready {
            if let Some(d) = self.position_sync.due.remove(&book)
                && self.ps_epoch_ok(&d.server, d.epoch)
            {
                let _ = self.ps_send(&d.server, &book, d.path, d.here, now, false, false);
            }
        }
        effects.extend(self.ps_ask_waiting(now, reading));
        effects
    }

    /// True when offer `o` may still move the reader: the same book is
    /// open, it still syncs with that server, the server still receives,
    /// and its epoch has not moved.
    fn ps_offer_holds(&mut self, o: &Offer) -> bool {
        self.ps_book().is_some_and(|(b, _)| b == o.book)
            && self.ps_epoch_ok(&o.server, o.epoch)
            && self.ps_may_receive(&o.book, &o.server)
    }

    /// A question waiting is asked at a pause in reading aloud, when no
    /// other question, prompt or list has the screen. An offer waits at
    /// most ten minutes, and is checked again before it acts.
    fn ps_ask_waiting(&mut self, now: Instant, reading: bool) -> Vec<Effect> {
        let Some((q, since)) = self.position_sync.waiting.clone() else {
            return Vec::new();
        };
        if let Question::Offer(o) = &q
            && !self.ps_offer_holds(o)
        {
            self.position_sync.waiting = None;
            return Vec::new();
        }
        if !self.ps_epoch_ok(q.server(), q.epoch()) {
            self.position_sync.waiting = None;
            return Vec::new();
        }
        if let Question::Offer(o) = &q
            && now.saturating_duration_since(since) > Duration::from_secs(OFFER_WAIT_SECS)
        {
            let device = self.ps_device_said(&o.device);
            self.position_sync.waiting = None;
            let m = self.msg_args("position-sync-offer-dropped", &args!["device" => device]);
            self.tell(&m);
            return vec![Effect::Redraw];
        }
        if reading
            || self.position_sync.question.is_some()
            || self.confirmation_pending()
            || self.mode.is_prompt()
            || self.list.is_some()
        {
            return Vec::new();
        }
        self.position_sync.waiting = None;
        if let Question::Offer(o) = &q
            && o.go
        {
            return self.ps_go(o);
        }
        self.ps_ask(q)
    }

    fn ps_ask(&mut self, q: Question) -> Vec<Effect> {
        let text = self.ps_question_text(&q);
        self.position_sync.question = Some(q);
        self.ask(&text);
        vec![Effect::Redraw]
    }

    /// A question asked now when the reader asked for it and nothing is
    /// read aloud; else it waits for a pause.
    fn ps_question(&mut self, q: Question, manual: bool) -> Vec<Effect> {
        let reading = matches!(self.playback, Playback::Reading);
        if manual && !reading && self.position_sync.question.is_none() {
            return self.ps_ask(q);
        }
        let now = self.ps_clock();
        self.position_sync.waiting = Some((q, now));
        vec![Effect::Redraw]
    }

    fn ps_device_said(&self, device: &str) -> String {
        if device.is_empty() {
            self.msg("name-position-sync-other-device")
        } else {
            device.to_owned()
        }
    }

    fn ps_question_text(&self, q: &Question) -> String {
        match q {
            Question::Offer(o) => {
                let device = self.ps_device_said(&o.device);
                let further = o.way == Way::FurtherOn;
                match &o.label {
                    Label::Chapter(n) => self.msg_args(
                        if further {
                            "position-sync-ahead-ask"
                        } else {
                            "position-sync-behind-ask"
                        },
                        &args!["chapter" => *n, "device" => device],
                    ),
                    Label::Page(page) => self.msg_args(
                        if further {
                            "position-sync-ahead-page-ask"
                        } else {
                            "position-sync-behind-page-ask"
                        },
                        &args!["page" => page.as_str(), "device" => device],
                    ),
                    Label::Percent(p) => self.msg_args(
                        if further {
                            "position-sync-ahead-percent-ask"
                        } else {
                            "position-sync-behind-percent-ask"
                        },
                        &args!["percent" => *p, "device" => device],
                    ),
                }
            }
            Question::Home { server, host, .. } => {
                let name = self.catalog_server_name(server);
                self.msg_args(
                    "catalog-home-server-ask",
                    &args!["server" => name, "host" => host.as_str()],
                )
            }
            Question::PlainHttp { .. } => self.msg("position-sync-plain-http-ask"),
        }
    }

    /// Moves to another device's place, through the jump history, so the
    /// old place is one "go back" away (H8), when the offer still holds;
    /// otherwise nothing moves and nothing is said.
    fn ps_go(&mut self, o: &Offer) -> Vec<Effect> {
        if !self.ps_offer_holds(o) {
            // A yes after a change: nothing moves, and it is said.
            self.ps_changed("position-sync-changed-not-moved");
            return vec![Effect::Redraw];
        }
        let device = self.ps_device_said(&o.device);
        let msg = match &o.label {
            Label::Chapter(n) => self.msg_args(
                "position-sync-moved",
                &args!["chapter" => *n, "device" => device],
            ),
            Label::Page(page) => self.msg_args(
                "position-sync-moved-page",
                &args!["page" => page.as_str(), "device" => device],
            ),
            Label::Percent(p) => self.msg_args(
                "position-sync-moved-percent",
                &args!["percent" => *p, "device" => device],
            ),
        };
        self.jump(o.target, true, ReadAfter::Follow, &msg);
        if let Some(here) = self.ps_here() {
            self.position_sync
                .last_sent
                .insert(o.book.clone(), sent_key(&here));
        }
        vec![Effect::Redraw]
    }

    /// The answer to position sync's question.
    pub(crate) fn confirm_position_sync(&mut self, answer: Confirm) -> Vec<Effect> {
        let Some(q) = self.position_sync.question.take() else {
            return vec![Effect::Redraw];
        };
        if answer == Confirm::Repeat {
            return self.ps_ask(q);
        }
        let yes = answer == Confirm::Yes;
        match q {
            Question::Offer(o) => {
                if yes {
                    return self.ps_go(&o);
                }
                // No, or Escape: this place is kept, nothing is sent now,
                // and the same place is not offered again by itself (H8).
                // This place goes at its next ordinary occasion.
                self.ps_kept().declined.insert(
                    o.book.clone(),
                    store::Declined {
                        device_id: o.device_id.clone(),
                        progress: o.progress.clone(),
                        time: o.time,
                    },
                );
                self.ps_save();
                let m = self.msg("sync-kept-place");
                self.tell(&m);
                vec![Effect::Redraw]
            }
            Question::Home {
                server,
                epoch,
                manual,
                ..
            } => self.ps_consent(server, epoch, manual, yes.then_some(Answer::Home)),
            Question::PlainHttp {
                server,
                epoch,
                manual,
            } => self.ps_consent(server, epoch, manual, yes.then_some(Answer::PlainHttp)),
        }
    }

    /// The reader's answer to a question of consent for server `id`'s
    /// sync address: a yes is saved for that address (the saved servers'
    /// own function), then the request is made again; a no sends nothing
    /// more there this session. An answer to a question asked before the
    /// server changed saves nothing.
    fn ps_consent(
        &mut self,
        id: String,
        epoch: u64,
        manual: bool,
        yes: Option<Answer>,
    ) -> Vec<Effect> {
        let Some(answer) = yes else {
            self.position_sync.said.insert((id, "consent"));
            let m = self.msg("catalog-stopped");
            self.tell(&m);
            return vec![Effect::Redraw];
        };
        if !self.ps_epoch_ok(&id, epoch) {
            self.ps_changed("position-sync-changed-not-saved");
            return vec![Effect::Redraw];
        }
        self.catalog_save_answer(&id, Endpoint::Sync, answer);
        if self.position_sync.cli.is_some() {
            return self.position_sync_cli_again();
        }
        if manual {
            return self.position_sync_now();
        }
        if let Some((book, path)) = self.ps_book()
            && self.ps_may_receive(&book, &id)
            && let Ok(conn) = self.ps_connect(&id, false)
        {
            self.ps_spawn(&id, &book, path, conn, Op::Fetch, false, false);
        }
        vec![Effect::Redraw]
    }

    /// Sends the place here for book `book`, when it is still open, as
    /// the reader's own request.
    fn ps_send_here(&mut self, id: &str, book: &str, answer: bool) -> Vec<Effect> {
        let Some((open, path)) = self.ps_book() else {
            return vec![Effect::Redraw];
        };
        if open != book {
            return vec![Effect::Redraw];
        }
        let Some(here) = self.ps_here() else {
            return vec![Effect::Redraw];
        };
        let now = self.ps_clock();
        self.ps_send(id, book, path, here, now, true, answer)
    }

    // ----- Answers -------------------------------------------------------------

    /// Says `id` once per session for `what`; true when said now.
    fn ps_once(&mut self, key: &str, what: &'static str) -> bool {
        self.position_sync.said.insert((key.to_owned(), what))
    }

    fn ps_outcome(&mut self, job: Job, outcome: Outcome) -> Vec<Effect> {
        // An answer to a request made before the server changed is
        // thrown away whole: nothing learned, moved, asked or said.
        if !self.ps_epoch_ok(&job.server, job.epoch) {
            return vec![Effect::Redraw];
        }
        if !matches!(
            outcome,
            Outcome::NoFingerprint | Outcome::OtherFile | Outcome::Failed(_, Failure::Stopped)
        ) {
            self.catalog_learned(&job.server, Endpoint::Sync, &job.client);
        }
        match outcome {
            Outcome::NoFingerprint => {
                if job.manual || self.ps_once(&job.book, "no-fingerprint") {
                    let m = self.msg("position-sync-no-fingerprint");
                    self.tell(&m);
                }
                vec![Effect::Redraw]
            }
            Outcome::OtherFile => {
                // The book's file changed since: its old place is no
                // place in it.
                self.ps_unkeep_job(&job);
                vec![Effect::Redraw]
            }
            Outcome::Fetched(f) => self.ps_fetched(&job, f),
            Outcome::Sent(body, sent) => self.ps_sent(&job, &body, sent),
            Outcome::Failed(body, f) => self.ps_failed(&job, body, f),
        }
    }

    /// "Cannot be reached": said once a session for automatic requests,
    /// every time for the reader's own, in one fixed sentence.
    fn ps_unreachable(&mut self, job: &Job) {
        if job.manual || self.ps_once(&job.server, "unreachable") {
            let name = self.catalog_server_name(&job.server);
            let m = self.msg_args("position-sync-unreachable", &args!["server" => name]);
            self.ps_fault(job.manual, &m);
        }
    }

    fn ps_fetched(&mut self, job: &Job, fetched: Fetched) -> Vec<Effect> {
        let name = self.catalog_server_name(&job.server);
        match fetched {
            Fetched::Place(p) => {
                // The command line's status and pull send nothing.
                if self.position_sync.cli.is_none() {
                    self.ps_weigh_kept(job, &p);
                }
                self.ps_offer(job, &p)
            }
            Fetched::NothingStored => {
                if !job.manual {
                    self.ps_resend_kept(&job.server, &job.book);
                    return vec![Effect::Redraw];
                }
                // The command line's status and pull send nothing; its
                // push sends.
                let sends = self
                    .position_sync
                    .cli
                    .is_none_or(|op| op == crate::catalog_cli::PositionOp::Push);
                if sends && self.ps_may_send(&job.book, &job.server) {
                    return self.ps_send_here(&job.server, &job.book, true);
                }
                let m = self.msg_args("position-sync-none", &args!["server" => name]);
                self.tell(&m);
                vec![Effect::Redraw]
            }
            Fetched::SignInRefused => self.ps_refused(job),
            Fetched::Refused(kosync::Reason::BookRefused) => self.ps_not_matched(job),
            Fetched::Refused(_) | Fetched::Away(_) => {
                // Nothing is sent: the place here goes at its next
                // occasion.
                self.ps_unreachable(job);
                vec![Effect::Redraw]
            }
        }
    }

    /// A place kept for the fetched book is weighed against the place the
    /// server holds now, through the crate's decide: it goes again only
    /// when it is newer; otherwise it is dropped, never sent over a newer
    /// place.
    fn ps_weigh_kept(&mut self, job: &Job, p: &PlaceReceived) {
        let kept = self
            .ps_kept()
            .unsent
            .iter()
            .find(|u| u.server == job.server && u.book == job.book)
            .cloned();
        let Some(kept) = kept else {
            return;
        };
        let newer = self.session.as_ref().is_some_and(|s| {
            if s.key.0 != job.book {
                return false;
            }
            let shape = Shape::of(&s.doc);
            let Some(fraction) = Fraction::from_f64(kept.percentage) else {
                return false;
            };
            let mine = shape
                .land(&kept.progress, Some(fraction))
                .spot(shape.book());
            let theirs = shape.land(&p.progress, p.fraction).spot(shape.book());
            let (Some(mine), Some(theirs)) = (mine, theirs) else {
                return false;
            };
            let own = &self.settings.catalogs.device_id;
            let decision = pos::decide(
                &pos::Here {
                    spot: mine,
                    moved_at: kept.kept,
                    device_id: own,
                },
                &pos::Offer {
                    spot: theirs,
                    device_id: &p.device_id,
                    time: p.time,
                },
                Rules {
                    direction: Direction::Both,
                    ahead: Ahead::Ask,
                    behind: Behind::Ask,
                },
            );
            match decision {
                Decision::Stay(Stay::Older) => true,
                Decision::Stay(Stay::OwnPlace) => p.time.is_some_and(|t| t < kept.kept),
                _ => false,
            }
        });
        if newer {
            self.ps_resend_kept(&job.server, &job.book);
        } else {
            self.ps_unkeep_job(job);
        }
    }

    /// Another device's place: landed, then decided (H6, H8).
    fn ps_offer(&mut self, job: &Job, p: &PlaceReceived) -> Vec<Effect> {
        let name = self.catalog_server_name(&job.server);
        let up_to_date = |app: &mut App| {
            if job.manual {
                let m = app.msg_args(
                    "position-sync-up-to-date",
                    &args!["server" => name.as_str()],
                );
                app.tell(&m);
            }
            vec![Effect::Redraw]
        };
        let Some(server) = self.catalog_server(&job.server).cloned() else {
            return vec![Effect::Redraw];
        };
        if self.ps_book().map(|(b, _)| b) != Some(job.book.clone()) {
            return vec![Effect::Redraw];
        }
        if self.position_sync.cli.is_some() {
            return self.position_sync_cli_place(job, p);
        }
        if !self.ps_may_receive(&job.book, &job.server) {
            return self.ps_after_stay(job);
        }
        let Some(s) = self.session.as_ref() else {
            return vec![Effect::Redraw];
        };
        let rules = Rules {
            direction: direction(server.sync_direction),
            ahead: ahead(self.settings.catalogs.sync_ahead),
            behind: behind(self.settings.catalogs.sync_behind),
        };
        let own = self.settings.catalogs.device_id.clone();
        if !p.device_id.is_empty() && p.device_id == own {
            return self.ps_after_stay(job);
        }
        let shape = Shape::of(&s.doc);
        let moved_at = s.saved.ts;
        let at = self.reading_position().unwrap_or(s.cursor);
        let here = shape.here(at);
        let landing = shape.land(&p.progress, p.fraction);
        let (Some(spot), Some((target, label))) =
            (landing.spot(shape.book()), shape.target(landing))
        else {
            if job.manual || self.ps_once(&job.book, "not-found") {
                let device = self.ps_device_said(&p.device);
                let m = self.msg_args("position-sync-not-found", &args!["device" => device]);
                self.tell(&m);
            }
            if job.manual {
                // The reader asked: this place is sent, quietly.
                return self.ps_send_here(&job.server, &job.book, false);
            }
            return vec![Effect::Redraw];
        };
        debug_assert!(landing != Landing::NotFound);
        let decision = pos::decide(
            &pos::Here {
                spot: here.spot,
                moved_at,
                device_id: &own,
            },
            &pos::Offer {
                spot,
                device_id: &p.device_id,
                time: p.time,
            },
            rules,
        );
        let declined = self.ps_kept().declined.get(&job.book).is_some_and(|d| {
            d.device_id == p.device_id && d.progress == p.progress && d.time == p.time
        });
        let (way, go) = match decision {
            Decision::Stay(Stay::SamePlace) => return up_to_date(self),
            Decision::Stay(_) => return self.ps_after_stay(job),
            Decision::Ask(_) | Decision::Go(_) if declined && !job.manual => {
                return vec![Effect::Redraw];
            }
            Decision::Ask(way) => (way, false),
            Decision::Go(way) => (way, true),
        };
        let offer = Offer {
            book: job.book.clone(),
            server: job.server.clone(),
            epoch: job.epoch,
            way,
            go,
            target,
            label,
            device: p.device.clone(),
            device_id: p.device_id.clone(),
            progress: p.progress.clone(),
            time: p.time,
            manual: job.manual,
        };
        if go {
            if job.manual && !matches!(self.playback, Playback::Reading) {
                return self.ps_go(&offer);
            }
            let now = self.ps_clock();
            self.position_sync.waiting = Some((Question::Offer(Box::new(offer)), now));
            return vec![Effect::Redraw];
        }
        self.ps_question(Question::Offer(Box::new(offer)), job.manual)
    }

    /// Nothing moves: a manual sync sends the place here, when the book's
    /// server takes it.
    fn ps_after_stay(&mut self, job: &Job) -> Vec<Effect> {
        if !job.manual {
            return vec![Effect::Redraw];
        }
        if self.ps_may_send(&job.book, &job.server) {
            return self.ps_send_here(&job.server, &job.book, true);
        }
        let name = self.catalog_server_name(&job.server);
        let m = self.msg_args("position-sync-up-to-date", &args!["server" => name]);
        self.tell(&m);
        vec![Effect::Redraw]
    }

    /// The server refused the sign-in: said once, nothing kept, and the
    /// password is not used again this session.
    fn ps_refused(&mut self, job: &Job) -> Vec<Effect> {
        if job.manual || self.ps_once(&job.server, "refused") {
            let name = self.catalog_server_name(&job.server);
            let m = self.msg_args("position-sync-refused", &args!["server" => name]);
            self.ps_fault(job.manual, &m);
        }
        // Moves the epoch: every other request with that password goes.
        self.catalog_password_refused(&job.server, Endpoint::Sync);
        vec![Effect::Redraw]
    }

    fn ps_not_matched(&mut self, job: &Job) -> Vec<Effect> {
        let key = format!("{}\n{}", job.server, job.book);
        if job.manual || self.ps_once(&key, "not-matched") {
            let name = self.catalog_server_name(&job.server);
            let m = self.msg_args("position-sync-not-matched", &args!["server" => name]);
            self.ps_fault(job.manual, &m);
        }
        vec![Effect::Redraw]
    }

    /// Drops the place waiting for `job`'s book and server.
    fn ps_unkeep_job(&mut self, job: &Job) {
        let (book, server) = (job.book.clone(), job.server.clone());
        self.ps_unkeep_where(|u| u.book == book && u.server == server);
    }

    /// Keeps `body` to send later (H7), for the address and user it was
    /// made for, when the book still syncs with that server and its
    /// direction sends.
    fn ps_keep(&mut self, job: &Job, body: &PlaceSent) {
        if !self.ps_may_send(&job.book, &job.server) {
            return;
        }
        let place = store::Unsent::of(&job.book, &job.server, &job.mark, unix_now(), body);
        if !place.sound() {
            return;
        }
        self.ps_kept().keep(place);
        self.ps_save();
    }

    fn ps_sent(&mut self, job: &Job, body: &PlaceSent, sent: Sent) -> Vec<Effect> {
        let name = self.catalog_server_name(&job.server);
        match sent {
            Sent::Stored { .. } => {
                // The server holds the book's newest place: anything kept
                // for it there is older.
                self.ps_unkeep_job(job);
                if job.manual && job.answer {
                    let m = self.msg_args("position-sync-sent", &args!["server" => name]);
                    self.tell(&m);
                    let id = job.server.clone();
                    let waiting = self
                        .ps_kept()
                        .unsent
                        .iter()
                        .filter(|u| u.server == id)
                        .count();
                    if waiting > 0 {
                        let m = self.msg_args("position-sync-pending", &args!["count" => waiting]);
                        self.note(&m);
                    }
                }
                vec![Effect::Redraw]
            }
            Sent::SignInRefused => {
                self.ps_unkeep_job(job);
                self.ps_refused(job)
            }
            Sent::Final(kosync::Reason::BookRefused) => {
                self.ps_unkeep_job(job);
                self.ps_not_matched(job)
            }
            Sent::Final(r) => {
                self.ps_unkeep_job(job);
                if job.manual || self.ps_once(&job.server, "rejected") {
                    let reason = self.msg(r.message_id());
                    let m = self.msg_args(
                        "position-sync-rejected",
                        &args!["server" => name, "reason" => reason],
                    );
                    self.ps_fault(job.manual, &m);
                }
                vec![Effect::Redraw]
            }
            Sent::Kept(r) => {
                self.ps_keep(job, body);
                if job.manual {
                    let reason = self.msg(r.message_id());
                    let m = self.msg_args(
                        "position-sync-failed",
                        &args!["server" => name, "reason" => reason],
                    );
                    self.error(&m);
                } else {
                    self.ps_unreachable(job);
                }
                vec![Effect::Redraw]
            }
        }
    }

    fn ps_failed(
        &mut self,
        job: &Job,
        body: Option<Box<PlaceSent>>,
        failure: Failure,
    ) -> Vec<Effect> {
        let name = self.catalog_server_name(&job.server);
        let keep = |app: &mut App| {
            if let Some(b) = &body {
                app.ps_keep(job, b);
            }
        };
        match failure {
            Failure::Stopped => vec![Effect::Redraw],
            Failure::PrivateAddress {
                host,
                own_server: true,
            } => {
                keep(self);
                if !job.manual && !self.ps_once(&job.server, "consent") {
                    return vec![Effect::Redraw];
                }
                self.ps_question(
                    Question::Home {
                        server: job.server.clone(),
                        epoch: job.epoch,
                        host,
                        manual: job.manual,
                    },
                    job.manual,
                )
            }
            Failure::PlainHttpNotAllowed => {
                keep(self);
                if !job.manual && !self.ps_once(&job.server, "consent") {
                    return vec![Effect::Redraw];
                }
                self.ps_question(
                    Question::PlainHttp {
                        server: job.server.clone(),
                        epoch: job.epoch,
                        manual: job.manual,
                    },
                    job.manual,
                )
            }
            Failure::SignInRefused | Failure::SignInNeeded(_) => self.ps_refused(job),
            f if request::passing(&f) => {
                keep(self);
                match request::reason(&f) {
                    Some(r) if r.is_certificate() => {
                        if job.manual || self.ps_once(&job.server, "certificate") {
                            let reason = self.msg(r.message_id());
                            let m = self.msg_args(
                                "catalog-certificate-bad",
                                &args!["server" => name, "reason" => reason],
                            );
                            self.ps_fault(job.manual, &m);
                        }
                    }
                    _ => self.ps_unreachable(job),
                }
                vec![Effect::Redraw]
            }
            f => {
                // A failure a later try cannot get past (a redirect to
                // plain HTTP, a sign-in elsewhere): nothing kept.
                if job.manual || self.ps_once(&job.server, "rejected") {
                    let reason = self.msg(request::reason(&f).map_or(
                        "catalog-reason-other",
                        crate::catalog_http::Reason::message_id,
                    ));
                    let m = self.msg_args(
                        "position-sync-rejected",
                        &args!["server" => name, "reason" => reason],
                    );
                    self.ps_fault(job.manual, &m);
                }
                vec![Effect::Redraw]
            }
        }
    }

    // ----- The commands ------------------------------------------------------

    /// "Sync my place now": fetches the other devices' place and sends
    /// this one, and always answers in words (H7). When the fetch cannot
    /// be made, nothing is sent: the place goes at its next occasion.
    pub(crate) fn position_sync_now(&mut self) -> Vec<Effect> {
        let Some((book, path)) = self.ps_book() else {
            let m = self.msg("common-no-document");
            self.tell(&m);
            return vec![Effect::Redraw];
        };
        let id = match self.ps_target(&book) {
            Target::Server(id) => id,
            Target::Off => {
                let m = self.msg("position-sync-off");
                self.tell(&m);
                return vec![Effect::Redraw];
            }
            Target::None => {
                let m = self.msg("position-sync-no-server");
                self.tell(&m);
                return vec![Effect::Redraw];
            }
        };
        let conn = match self.ps_connect(&id, true) {
            Ok(c) => c,
            Err(e) => return e,
        };
        if !conn.direction.receives() {
            let Some(here) = self.ps_here() else {
                return vec![Effect::Redraw];
            };
            drop(conn);
            let now = self.ps_clock();
            return self.ps_send(&id, &book, path, here, now, true, true);
        }
        if !conn.direction.sends() {
            let name = self.catalog_server_name(&id);
            let m = self.msg_args("position-sync-receive-only", &args!["server" => name]);
            self.tell(&m);
        }
        self.ps_spawn(&id, &book, path, conn, Op::Fetch, true, true);
        vec![Effect::Redraw]
    }

    /// "Position sync for this book": the servers with a sync address, no
    /// sync, or as other books.
    pub(crate) fn position_sync_book(&mut self) -> Vec<Effect> {
        let Some((book, _)) = self.ps_book() else {
            let m = self.msg("common-no-document");
            self.tell(&m);
            return vec![Effect::Redraw];
        };
        // A server can be chosen only for a book whose download record can
        // hold it (R10); any other book offers no sync, or as other books.
        // A sample is never synced.
        let from_catalog = match self.ps_record(&book) {
            BookRecord::Trusted(b) if b.sample => None,
            BookRecord::Untrusted { sample: true, .. } => None,
            BookRecord::Trusted(_) => Some(true),
            BookRecord::Untrusted { .. } | BookRecord::None => Some(false),
        };
        let Some(from_catalog) = from_catalog else {
            let m = self.msg("position-sync-book-sample");
            self.tell(&m);
            return vec![Effect::Redraw];
        };
        let ids: Vec<String> = self
            .settings
            .catalogs
            .servers
            .iter()
            .filter(|(_, s)| s.has_sync())
            .map(|(id, _)| id.clone())
            .collect();
        if ids.is_empty() {
            let m = self.msg("catalog-no-server");
            self.tell(&m);
            return vec![Effect::Redraw];
        }
        let ids = if from_catalog { ids } else { Vec::new() };
        let mut items: Vec<String> = ids
            .iter()
            .map(|id| {
                let name = self.catalog_server_name(id);
                match self.catalog_address(id, Endpoint::Sync) {
                    Ok(a) if !a.host().is_empty() => self.msg_args(
                        "catalog-server-row",
                        &args!["server" => name, "host" => a.host()],
                    ),
                    _ => name,
                }
            })
            .collect();
        items.push(self.msg("name-position-sync-row-off"));
        items.push(self.msg("name-position-sync-row-default"));
        let mut picks: Vec<Pick> = ids.into_iter().map(Pick::Server).collect();
        picks.push(Pick::Off);
        picks.push(Pick::Default);
        let title = self.msg("name-position-sync-book");
        self.list = Some(ListKind::PositionSync(picks));
        vec![Effect::ShowList { title, items }]
    }

    /// A row of "Position sync for this book" chosen.
    pub(crate) fn choose_position_sync(&mut self, picks: &[Pick], n: usize) -> Vec<Effect> {
        let Some(pick) = picks.get(n).cloned() else {
            return vec![Effect::Redraw];
        };
        let Some((book, _)) = self.ps_book() else {
            return vec![Effect::Redraw];
        };
        let choice = match pick {
            Pick::Server(id) => Some(Choice::Server(id)),
            Pick::Off => Some(Choice::Off),
            Pick::Default => None,
        };
        let title = self
            .session
            .as_ref()
            .map(|s| s.title.clone())
            .unwrap_or_default();
        if !self.position_sync_set_book_choice(&book, choice) {
            let m = self.msg_args("position-sync-book-not-kept", &args!["title" => title]);
            self.error(&m);
            return vec![Effect::Redraw];
        }
        let m = match self.ps_target(&book) {
            Target::Server(id) => {
                let server = self.catalog_server_name(&id);
                self.msg_args(
                    "position-sync-book-set",
                    &args!["title" => title, "server" => server],
                )
            }
            Target::Off | Target::None => {
                self.msg_args("position-sync-book-none", &args!["title" => title])
            }
        };
        self.tell(&m);
        vec![Effect::Redraw]
    }
}

/// The position sync commands this module handles.
pub(crate) fn handler(action: textweaver_keymap::ActionId) -> Option<crate::menu::Handler> {
    use textweaver_keymap::ActionId;
    Some(match action {
        ActionId::PositionSyncNow => App::position_sync_now,
        ActionId::PositionSyncBook => App::position_sync_book,
        _ => return None,
    })
}
