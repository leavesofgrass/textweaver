//! Reading position sync in the app (H2 to H8, R6): which server a book
//! syncs with, the place sent and received, when, and the question when
//! another device is somewhere else.
//!
//! Every rule about places lives in textweaver_catalog and is only called
//! here: the forms and the landing ([`place`], over
//! `textweaver_catalog::position::land`), the direction and the decision
//! between two places (`position::decide`), the reading of every answer
//! (`kosync::read_fetch`, `kosync::read_send`). Every request is built
//! through the saved servers (crate::catalog_servers): the sync address's
//! config and the shared gate at the server's epoch, every time; its
//! consents, password and "same sign-in" only through their functions.
//!
//! Requests run on threads of their own ([`request`]); opening a book and
//! reading never wait for one. Nothing a server sent, and no address, user
//! name or key, reaches a message or a log: words name a server by its
//! name and a host only.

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
    self as pos, Ahead, Behind, Decision, Direction, Landing, Rules, Stay, Way,
};
use textweaver_core::CharPos;
use textweaver_lexicon::args;
use textweaver_store::catalog_settings::{SyncAhead, SyncBehind, SyncDirection, SyncMatch};

use crate::app::{App, ListKind};
use crate::catalog_http::{Cancel, Client, Failure};
use crate::catalog_servers::{Answer, ConfigProblem, Endpoint};
use crate::command::{Confirm, Effect};
use crate::nav::ReadAfter;
use crate::playback::Playback;

use place::{Label, Shape};
use request::{Naming, NewPlace, Op, Outcome, Work};
pub(crate) use store::Choice;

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
    epoch: u64,
    mark: String,
    client: Arc<Client>,
    kind: JobKind,
    /// "Sync my place now": every end is said in words.
    manual: bool,
    /// A manual send says "Place sent" (not after a place not found,
    /// which was the answer).
    answer: bool,
    rx: Receiver<Outcome>,
    cancel: Cancel,
}

/// An automatic send waiting for the 25 seconds since the last.
#[derive(Clone, Debug)]
struct Due {
    server: String,
    path: PathBuf,
    here: place::Here,
    at: Instant,
}

/// Another device's place, offered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    book: String,
    server: String,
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
        host: String,
        manual: bool,
    },
    /// Sign in to sync without encryption?
    PlainHttp { server: String, manual: bool },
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
    /// The file's contents, read once.
    kept: Option<store::Kept>,
    /// Tests only: the server each book was downloaded from.
    #[cfg(test)]
    pub(crate) origins: BTreeMap<String, String>,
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

    /// The server book `book` (a library key) was downloaded from, by
    /// id. The download record keeps it (R10, the downloads lane); until
    /// that is joined, none (tests set one).
    pub(crate) fn position_sync_book_origin(&self, book: &str) -> Option<String> {
        #[cfg(test)]
        {
            self.position_sync.origins.get(book).cloned()
        }
        #[cfg(not(test))]
        {
            let _ = book;
            None
        }
    }

    /// Book `book`'s own sync choice, if it has one. Kept in position
    /// sync's state file until the download record holds it (R10).
    pub(crate) fn position_sync_book_choice(&mut self, book: &str) -> Option<Choice> {
        self.ps_kept().choice(book).cloned()
    }

    /// Sets book `book`'s own sync choice; `None` clears it.
    pub(crate) fn position_sync_set_book_choice(&mut self, book: &str, choice: Option<Choice>) {
        let kept = self.ps_kept();
        match choice {
            Some(c) => {
                kept.choices.insert(book.to_owned(), c);
            }
            None => {
                kept.choices.remove(book);
            }
        }
        self.ps_save();
    }

    /// What server `id` leaves behind when it is forgotten (R9): its
    /// places waiting, the books' choices naming it, its requests and its
    /// questions.
    pub(crate) fn position_sync_forget_server(&mut self, id: &str) {
        let ps = &mut self.position_sync;
        for job in ps.jobs.iter().filter(|j| j.server == id) {
            job.cancel.store(true, Ordering::SeqCst);
        }
        ps.jobs.retain(|j| j.server != id);
        ps.due.retain(|_, d| d.server != id);
        let names = |q: &Question| match q {
            Question::Offer(o) => o.server == id,
            Question::Home { server, .. } | Question::PlainHttp { server, .. } => server == id,
        };
        if ps.waiting.as_ref().is_some_and(|(q, _)| names(q)) {
            ps.waiting = None;
        }
        if ps.question.as_ref().is_some_and(names) {
            ps.question = None;
        }
        ps.said.retain(|(s, _)| s != id);
        self.ps_kept().forget_server(id);
        self.ps_save();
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

    /// The server book `book` syncs with (H2): its own choice, else the
    /// server it came from, else the setting for other books.
    fn ps_target(&mut self, book: &str) -> Target {
        match self.position_sync_book_choice(book) {
            Some(Choice::Off) => return Target::Off,
            Some(Choice::Server(id)) if self.ps_synced(&id) => return Target::Server(id),
            _ => {}
        }
        if let Some(id) = self.position_sync_book_origin(book)
            && self.ps_synced(&id)
        {
            return Target::Server(id);
        }
        let other = self.settings.catalogs.sync_other_books.clone();
        if !other.is_empty() && self.ps_synced(&other) {
            Target::Server(other)
        } else {
            Target::None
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
            Err(_) => {
                if manual {
                    let m = self.msg_args("position-sync-no-address", &args!["server" => name]);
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
                let m = self.msg_args("position-sync-refused", &args!["server" => name]);
                self.error(&m);
            }
            return quiet();
        }
        let Some(password) = self.catalog_password(id, Endpoint::Sync) else {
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
        let kept = self.ps_kept();
        let before = kept.unsent.len();
        kept.unsent.retain(|u| u.server != id || u.mark == mark);
        if kept.unsent.len() != before {
            self.ps_save();
        }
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
            Op::Resend(_) => JobKind::Resend,
        };
        let client = Arc::clone(&conn.client);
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

    /// The body's fields for `here`: the device's name and id (made once,
    /// Machine scope), and titles only with the server's switch on.
    fn ps_new_place(&mut self, here: &place::Here, titles: bool) -> NewPlace {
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
            progress: here.progress.clone(),
            fraction: here.fraction,
            device: self.settings.catalogs.device_name.clone(),
            device_id: self.settings.catalogs.device_id.clone(),
            metadata,
        }
    }

    // ----- When --------------------------------------------------------------

    /// A book was opened: its place on the server is fetched in the
    /// background (H7). Opening never waits for it.
    pub(crate) fn position_sync_opened(&mut self) {
        let Some((book, path)) = self.ps_book() else {
            return;
        };
        self.position_sync
            .last_auto
            .insert(book.clone(), Instant::now());
        let Target::Server(id) = self.ps_target(&book) else {
            return;
        };
        let Ok(conn) = self.ps_connect(&id, false) else {
            return;
        };
        // A server set to send only moves no reader: nothing to fetch.
        if !conn.direction.receives() {
            return;
        }
        self.ps_spawn(&id, &book, path, conn, Op::Fetch, false, false);
    }

    /// The open book is being closed: its place is sent, and a fetch for
    /// it still under way is stopped.
    pub(crate) fn position_sync_leave(&mut self) {
        let now = Instant::now();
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

    /// A send waiting for the gap, at quitting: kept for the next run.
    fn ps_keep_due(&mut self, book: &str, d: Due) {
        let Ok(conn) = self.ps_connect(&d.server, false) else {
            return;
        };
        if !conn.direction.sends() {
            return;
        }
        let doc = match conn.naming {
            Naming::Content => textweaver_catalog::fingerprint::partial_md5_of_file(&d.path).ok(),
            Naming::FileName => textweaver_catalog::fingerprint::file_name_md5(&d.path),
        };
        let Some(doc) = doc else {
            return;
        };
        let p = self.ps_new_place(&d.here, conn.titles);
        let body = PlaceSent::new(
            doc,
            p.progress,
            p.fraction,
            &p.device,
            &p.device_id,
            p.metadata,
        );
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
            self.position_sync.due.insert(
                book,
                Due {
                    server: id,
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

    /// Sends `here` for book `book` to server `id`. An automatic send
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
        let place = self.ps_new_place(&here, conn.titles);
        self.ps_spawn(id, book, path, conn, Op::Send(place), manual, answer);
        vec![Effect::Redraw]
    }

    /// The next place waiting for server `id`, after an answer from it.
    /// A place made for another address or user is dropped, never sent.
    fn ps_flush(&mut self, id: &str) {
        if self
            .position_sync
            .jobs
            .iter()
            .any(|j| j.server == id && j.kind != JobKind::Fetch)
        {
            return;
        }
        let Some(server) = self.catalog_server(id).cloned() else {
            return;
        };
        let user = self.catalog_user(id, Endpoint::Sync);
        let mark = store::mark(&server.sync_origin, &user);
        let kept = self.ps_kept();
        let before = kept.unsent.len();
        kept.drop_old(unix_now());
        kept.unsent.retain(|u| u.server != id || u.mark == mark);
        let next = kept.unsent.iter().find(|u| u.server == id).cloned();
        if kept.unsent.len() != before {
            self.ps_save();
        }
        let Some(next) = next else {
            return;
        };
        let Ok(conn) = self.ps_connect(id, false) else {
            return;
        };
        if !conn.direction.sends() || conn.mark != next.mark {
            return;
        }
        let body = next.body(conn.titles);
        self.ps_spawn(
            id,
            &next.book,
            PathBuf::new(),
            conn,
            Op::Resend(Box::new(body)),
            false,
            false,
        );
    }

    /// The tick: answers of requests, a pause or stop in reading aloud,
    /// the timer while reading, sends waiting for the gap, and a question
    /// waiting for a pause.
    pub(crate) fn position_sync_tick(&mut self, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        let jobs = std::mem::take(&mut self.position_sync.jobs);
        let mut running = Vec::new();
        let mut done = Vec::new();
        for job in jobs {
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
            if let Some(d) = self.position_sync.due.remove(&book) {
                let _ = self.ps_send(&d.server, &book, d.path, d.here, now, false, false);
            }
        }
        effects.extend(self.ps_ask_waiting(now, reading));
        effects
    }

    /// A question waiting is asked at a pause in reading aloud, when no
    /// other question, prompt or list has the screen. An offer waits at
    /// most ten minutes.
    fn ps_ask_waiting(&mut self, now: Instant, reading: bool) -> Vec<Effect> {
        let Some((q, since)) = self.position_sync.waiting.as_ref() else {
            return Vec::new();
        };
        if let Question::Offer(o) = q
            && now.saturating_duration_since(*since) > Duration::from_secs(OFFER_WAIT_SECS)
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
        let Some((q, _)) = self.position_sync.waiting.take() else {
            return Vec::new();
        };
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
        self.position_sync.waiting = Some((q, Instant::now()));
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
    /// old place is one "go back" away (H8).
    fn ps_go(&mut self, o: &Offer) -> Vec<Effect> {
        if self.ps_book().map(|(b, _)| b) != Some(o.book.clone()) {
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
                // Not asked again by itself for the same place (H8).
                self.ps_kept().declined.insert(
                    o.book.clone(),
                    store::Declined {
                        device_id: o.device_id.clone(),
                        progress: o.progress.clone(),
                        time: o.time,
                    },
                );
                self.ps_save();
                // The reader keeps this place: it is the one sent.
                if o.manual {
                    return self.ps_send_here(&o.server, &o.book, true);
                }
                let m = self.msg("sync-kept-place");
                self.tell(&m);
                let _ = self.ps_send_here_as(&o.server, &o.book, false, false);
                vec![Effect::Redraw]
            }
            Question::Home { server, manual, .. } => {
                self.ps_consent(server, manual, yes.then_some(Answer::Home))
            }
            Question::PlainHttp { server, manual } => {
                self.ps_consent(server, manual, yes.then_some(Answer::PlainHttp))
            }
        }
    }

    /// The reader's answer to a question of consent for server `id`'s
    /// sync address: a yes is saved for that address (the saved servers'
    /// own function), then the request is made again; a no sends nothing
    /// more there this session.
    fn ps_consent(&mut self, id: String, manual: bool, yes: Option<Answer>) -> Vec<Effect> {
        let Some(answer) = yes else {
            self.position_sync.said.insert((id, "consent"));
            let m = self.msg("catalog-stopped");
            self.tell(&m);
            return vec![Effect::Redraw];
        };
        self.catalog_save_answer(&id, Endpoint::Sync, answer);
        if manual {
            return self.position_sync_now();
        }
        // The place kept goes after the next answer from the server.
        if let Some((book, path)) = self.ps_book()
            && self.ps_target(&book) == Target::Server(id.clone())
            && let Ok(conn) = self.ps_connect(&id, false)
            && conn.direction.receives()
        {
            self.ps_spawn(&id, &book, path, conn, Op::Fetch, false, false);
        } else {
            self.ps_flush(&id);
        }
        vec![Effect::Redraw]
    }

    /// After "Sync my place now" could not fetch: the place here is still
    /// sent, quietly (what failed was said), so it is kept to send later
    /// when the server cannot take it.
    fn ps_send_after_fetch_failed(&mut self, job: &Job) {
        if !job.manual || job.kind != JobKind::Fetch {
            return;
        }
        self.position_sync
            .said
            .insert((job.server.clone(), "unreachable"));
        let _ = self.ps_send_here_as(&job.server, &job.book, false, false);
    }

    /// Sends the place here for book `book`, when it is still open, as
    /// the reader's own request.
    fn ps_send_here(&mut self, id: &str, book: &str, answer: bool) -> Vec<Effect> {
        self.ps_send_here_as(id, book, true, answer)
    }

    fn ps_send_here_as(&mut self, id: &str, book: &str, manual: bool, answer: bool) -> Vec<Effect> {
        let Some((open, path)) = self.ps_book() else {
            return vec![Effect::Redraw];
        };
        if open != book {
            return vec![Effect::Redraw];
        }
        let Some(here) = self.ps_here() else {
            return vec![Effect::Redraw];
        };
        self.ps_send(id, book, path, here, Instant::now(), manual, answer)
    }

    // ----- Answers -------------------------------------------------------------

    /// Says `id` once per session for `what`; true when said now.
    fn ps_once(&mut self, key: &str, what: &'static str) -> bool {
        self.position_sync.said.insert((key.to_owned(), what))
    }

    fn ps_outcome(&mut self, job: Job, outcome: Outcome) -> Vec<Effect> {
        if !matches!(
            outcome,
            Outcome::NoFingerprint | Outcome::Failed(_, Failure::Stopped)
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
            Outcome::Fetched(f) => self.ps_fetched(&job, f),
            Outcome::Sent(body, sent) => self.ps_sent(&job, &body, sent),
            Outcome::Failed(body, f) => self.ps_failed(&job, body, f),
        }
    }

    fn ps_fetched(&mut self, job: &Job, fetched: Fetched) -> Vec<Effect> {
        let name = self.catalog_server_name(&job.server);
        match fetched {
            Fetched::Place(p) => {
                let effects = self.ps_offer(job, &p);
                self.ps_flush(&job.server);
                effects
            }
            Fetched::NothingStored => {
                self.ps_flush(&job.server);
                if !job.manual {
                    return vec![Effect::Redraw];
                }
                if self
                    .catalog_server(&job.server)
                    .is_some_and(|s| direction(s.sync_direction).sends())
                {
                    return self.ps_send_here(&job.server, &job.book, true);
                }
                let m = self.msg_args("position-sync-none", &args!["server" => name]);
                self.tell(&m);
                vec![Effect::Redraw]
            }
            Fetched::SignInRefused => self.ps_refused(job),
            Fetched::Refused(kosync::Reason::BookRefused) => self.ps_not_matched(job),
            Fetched::Refused(r) | Fetched::Away(r) => {
                if job.manual {
                    let reason = self.msg(r.message_id());
                    let m = self.msg_args(
                        "catalog-unreachable",
                        &args!["server" => name, "reason" => reason],
                    );
                    self.error(&m);
                } else if self.ps_once(&job.server, "unreachable") {
                    let m = self.msg_args("position-sync-unreachable", &args!["server" => name]);
                    self.warn(&m);
                }
                self.ps_send_after_fetch_failed(job);
                vec![Effect::Redraw]
            }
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
        let Some(s) = self.session.as_ref() else {
            return vec![Effect::Redraw];
        };
        if s.key.0 != job.book {
            return vec![Effect::Redraw];
        }
        let rules = Rules {
            direction: direction(server.sync_direction),
            ahead: ahead(self.settings.catalogs.sync_ahead),
            behind: behind(self.settings.catalogs.sync_behind),
        };
        let own = self.settings.catalogs.device_id.clone();
        if !rules.direction.receives() || (!p.device_id.is_empty() && p.device_id == own) {
            return self.ps_after_stay(job, Stay::OwnPlace);
        }
        let shape = Shape::of(&s.doc);
        let moved_at = s.saved.ts;
        let at = self.reading_position().unwrap_or(s.cursor);
        let here = shape.here(at);
        let landing = shape.land(&p.progress, p.fraction);
        let (Some(spot), Some((target, label))) =
            (landing.spot(shape.book()), shape.target(landing))
        else {
            let device = self.ps_device_said(&p.device);
            let m = self.msg_args("position-sync-not-found", &args!["device" => device]);
            self.tell(&m);
            if job.manual && rules.direction.sends() {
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
            Decision::Stay(stay) => return self.ps_after_stay(job, stay),
            Decision::Ask(_) | Decision::Go(_) if declined && !job.manual => {
                return vec![Effect::Redraw];
            }
            Decision::Ask(way) => (way, false),
            Decision::Go(way) => (way, true),
        };
        let offer = Offer {
            book: job.book.clone(),
            server: job.server.clone(),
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
            self.position_sync.waiting = Some((Question::Offer(Box::new(offer)), Instant::now()));
            return vec![Effect::Redraw];
        }
        self.ps_question(Question::Offer(Box::new(offer)), job.manual)
    }

    /// Nothing moves: a manual sync sends the place here.
    fn ps_after_stay(&mut self, job: &Job, _stay: Stay) -> Vec<Effect> {
        if !job.manual {
            return vec![Effect::Redraw];
        }
        let sends = self
            .catalog_server(&job.server)
            .is_some_and(|s| direction(s.sync_direction).sends());
        if sends {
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
        // A refusal of a password since replaced says nothing of the new.
        if job.epoch == self.catalog_server_epoch(&job.server) {
            self.catalog_password_refused(&job.server, Endpoint::Sync);
        }
        if job.manual || self.ps_once(&job.server, "refused") {
            let name = self.catalog_server_name(&job.server);
            let m = self.msg_args("position-sync-refused", &args!["server" => name]);
            self.error(&m);
        }
        vec![Effect::Redraw]
    }

    fn ps_not_matched(&mut self, job: &Job) -> Vec<Effect> {
        let key = format!("{}\n{}", job.server, job.book);
        if job.manual || self.ps_once(&key, "not-matched") {
            let name = self.catalog_server_name(&job.server);
            let m = self.msg_args("position-sync-not-matched", &args!["server" => name]);
            self.warn(&m);
        }
        vec![Effect::Redraw]
    }

    /// Drops the place waiting for `job`'s book and server.
    fn ps_unkeep(&mut self, job: &Job) {
        let kept = self.ps_kept();
        let before = kept.unsent.len();
        kept.unsent
            .retain(|u| !(u.book == job.book && u.server == job.server));
        if kept.unsent.len() != before {
            self.ps_save();
        }
    }

    /// Keeps `body` to send later (H7), for the address and user it was
    /// made for.
    fn ps_keep(&mut self, job: &Job, body: &PlaceSent) {
        let place = store::Unsent::of(&job.book, &job.server, &job.mark, unix_now(), body);
        self.ps_kept().keep(place);
        self.ps_save();
    }

    fn ps_sent(&mut self, job: &Job, body: &PlaceSent, sent: Sent) -> Vec<Effect> {
        let name = self.catalog_server_name(&job.server);
        match sent {
            Sent::Stored { .. } => {
                // A newer place for the book may wait since: only the
                // one sent goes.
                let kept = self.ps_kept();
                let before = kept.unsent.len();
                kept.unsent.retain(|u| {
                    !(u.book == job.book
                        && u.server == job.server
                        && u.progress == body.progress
                        && u.percentage.to_bits() == body.percentage.to_bits())
                });
                if kept.unsent.len() != before {
                    self.ps_save();
                }
                if job.manual && job.answer {
                    let m = self.msg_args("position-sync-sent", &args!["server" => name]);
                    self.tell(&m);
                    let waiting = self
                        .ps_kept()
                        .unsent
                        .iter()
                        .filter(|u| u.server == job.server)
                        .count();
                    if waiting > 0 {
                        let m = self.msg_args("position-sync-pending", &args!["count" => waiting]);
                        self.note(&m);
                    }
                }
                self.ps_flush(&job.server);
                vec![Effect::Redraw]
            }
            Sent::SignInRefused => {
                self.ps_unkeep(job);
                self.ps_refused(job)
            }
            Sent::Final(kosync::Reason::BookRefused) => {
                self.ps_unkeep(job);
                self.ps_not_matched(job)
            }
            Sent::Final(r) => {
                self.ps_unkeep(job);
                if job.manual || self.ps_once(&job.server, "rejected") {
                    let reason = self.msg(r.message_id());
                    let m = self.msg_args(
                        "position-sync-rejected",
                        &args!["server" => name, "reason" => reason],
                    );
                    self.error(&m);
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
                } else if self.ps_once(&job.server, "unreachable") {
                    let m = self.msg_args("position-sync-unreachable", &args!["server" => name]);
                    self.warn(&m);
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
                        manual: job.manual,
                    },
                    job.manual,
                )
            }
            Failure::SignInRefused | Failure::SignInNeeded(_) => self.ps_refused(job),
            f if request::passing(&f) => {
                keep(self);
                let certificate = request::reason(&f).is_some_and(|r| r.is_certificate());
                if job.manual || self.ps_once(&job.server, "unreachable") {
                    let m = match request::reason(&f) {
                        Some(r) if certificate => {
                            let reason = self.msg(r.message_id());
                            self.msg_args(
                                "catalog-certificate-bad",
                                &args!["server" => name, "reason" => reason],
                            )
                        }
                        _ => self.msg_args("position-sync-unreachable", &args!["server" => name]),
                    };
                    self.warn(&m);
                }
                self.ps_send_after_fetch_failed(job);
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
                    self.error(&m);
                }
                vec![Effect::Redraw]
            }
        }
    }

    // ----- The commands ------------------------------------------------------

    /// "Sync my place now": fetches the other devices' place and sends
    /// this one, and always answers in words (H7).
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
            return self.ps_send(&id, &book, path, here, Instant::now(), true, true);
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
        if self.ps_book().is_none() {
            let m = self.msg("common-no-document");
            self.tell(&m);
            return vec![Effect::Redraw];
        }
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
        self.position_sync_set_book_choice(&book, choice);
        let title = self
            .session
            .as_ref()
            .map(|s| s.title.clone())
            .unwrap_or_default();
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
