//! The quiet check for new books (beta 7, Part G of the catalogs spec,
//! with R11): the one place textweaver contacts a catalog without a press
//! of the reader's, and only where the reader said yes to it.
//!
//! - **When:** once, two minutes after textweaver starts, and not again
//!   for a server within `catalogs.check_hours` (nor within the hours the
//!   reader agreed to, when the setting is lowered later) of the last
//!   request that left for it, answered or not. Never while a document is
//!   read aloud: the round waits, and so does what it would say.
//! - **What:** one request a server, through browsing's own request
//!   ([`crate::catalog_browse`]), the server's gate and its saved settings:
//!   the catalog's "newest" level when its first page named one on the
//!   catalog's own address at the last check, else its first page. No
//!   books, no covers, no further levels.
//! - **Gates, read again at the moment of each request**
//!   ([`App::catalog_check_gate`]): the server's switch on, with the
//!   reader's yes given in this app's form for this address
//!   ([`App::catalog_check_consented`]; a settings file cannot give it);
//!   the system's password store open to textweaver when the request needs
//!   it, so no dialog of the system's can open unasked; not a catalog that
//!   asks for use by people only; the address matching its fingerprint; a
//!   remembered password only, read from the store then; plain HTTP only
//!   after its warning was answered yes; not stopped by a refused
//!   password; not checked within the hours. A request waiting for its
//!   turn is stopped when any of them no longer holds, or the server's
//!   settings change.
//! - **"New"** is an entry id not seen at the last check, kept as a hash
//!   in the state folder ([`record`]); a first check only takes note, and
//!   says so. On a first page of shelves, a shelf whose own date changed
//!   is reported.
//! - **Said:** nothing when nothing is new; the news, Routine; "cannot be
//!   reached" at most once a day; a refused password once, which stops the
//!   checks until the reader signs in by hand. No network: nothing, and
//!   the next start tries again.
//!
//! "Check for new books now" does the same for every saved catalog, at
//! the reader's press, quiet check on or off, and says what it found,
//! server by server, then how many were checked and how many skipped and
//! why. It never asks for a password.

mod cli;
mod record;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use textweaver_catalog::{Context, Entry, EntryKind, Page, Rel, SecretLink, SecretPrefix};
use textweaver_keymap::ActionId;
use textweaver_lexicon::args;

use crate::app::App;
use crate::catalog_browse::{Fetched, Target, Want, start_fetch};
use crate::catalog_http::{Address, Cancel, Client, Credentials, Failure, Reason};
use crate::catalog_servers::{ConfigProblem, Endpoint, human_use_only};
use crate::command::Effect;

/// How long after the start the check runs.
const AFTER_START: Duration = Duration::from_secs(120);

/// "Cannot be reached" is said at most once in this many seconds.
const DAY_SECONDS: u64 = 24 * 60 * 60;

/// The most new books kept in memory for one server's "New since my last
/// visit".
const MAX_FOUND: usize = textweaver_catalog::MAX_ROWS;

/// The handler of `action`, when it is the check's.
pub(crate) fn handler(action: ActionId) -> Option<crate::menu::Handler> {
    match action {
        ActionId::CatalogCheckNew => Some(App::catalog_check_now_command),
        _ => None,
    }
}

/// Why a server is not checked now; nothing was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Skip {
    /// No such server, or no catalog address.
    NoCatalog,
    /// Its quiet check is off.
    Off,
    /// The catalog asks for use by people only (R11).
    HumanUseOnly,
    /// The address no longer matches the one its consents and password
    /// were given for.
    AddressChanged,
    /// Checked within `catalogs.check_hours`.
    NotDue,
    /// A refused password stopped the checks until the reader signs in by
    /// hand.
    Stopped,
    /// It signs in, and asks for the password each time: never prompted
    /// for by a check.
    AskEachTime,
    /// It signs in, and no remembered password can be used: none saved,
    /// held back, signed out, not answered by the store, or, with no press
    /// where the store may show a dialog, none read at a press of the
    /// reader's in this session.
    NeedsPassword,
    /// Plain HTTP with something to protect, and its warning not answered
    /// yes.
    PlainHttp,
    /// No state folder to keep what it saw in.
    NoState,
}

impl Skip {
    /// The reason in the summary of "Check for new books now", as the
    /// message `catalog-check-now-skipped` selects it.
    fn reason(self) -> &'static str {
        match self {
            Skip::AskEachTime => "each-time",
            Skip::NeedsPassword => "password",
            Skip::HumanUseOnly => "people",
            Skip::AddressChanged => "address",
            Skip::Stopped => "stopped",
            Skip::PlainHttp => "plain",
            _ => "other",
        }
    }
}

/// "Check for new books now", while it runs: what was read and skipped.
#[derive(Default)]
struct Summary {
    read: usize,
    /// Servers passed over, by reason ([`Skip::reason`]).
    skipped: BTreeMap<&'static str, usize>,
}

/// What a message is.
enum Said {
    Routine(String),
    Error(String),
}

/// A request under way.
struct Job {
    server: String,
    /// The server's settings' number when it was sent: a change since (an
    /// edit, a consent taken back, Sign out, Forget) drops what comes.
    epoch: u64,
    mark: String,
    link: SecretLink,
    first_page: bool,
    /// At the reader's press ("Check for new books now").
    asked: bool,
    client: Arc<Client>,
    /// The secret prefix of the address it was sent to, if any.
    prefix: Option<SecretPrefix>,
    rx: Receiver<Fetched>,
    cancel: Cancel,
}

/// The books found new on one server in this session.
struct Found {
    link: SecretLink,
    entries: Vec<Entry>,
    /// The server's settings' number when they were found: under another
    /// (an edit, Sign out, a moved address) they are not shown.
    epoch: u64,
}

/// The quiet check's state, in [`App`].
#[derive(Default)]
pub(crate) struct Checker {
    /// The first tick: the start the two minutes count from.
    started: Option<Instant>,
    /// The round after the start was queued.
    round_queued: bool,
    /// Servers to check, each with whether the reader asked.
    queue: VecDeque<(String, bool)>,
    job: Option<Job>,
    /// "Check for new books now": what was read and skipped so far.
    summary: Option<Summary>,
    found: BTreeMap<String, Found>,
    /// What waits for reading aloud to stop.
    held: Vec<Said>,
    /// Tests: the wall clock, in seconds since 1970.
    #[cfg(test)]
    wall: Option<u64>,
    /// Tests: host names mapped to stand-ins, and those treated as public,
    /// for the check's client, as browsing's test hooks. Every other name
    /// but a loopback address is refused before any lookup.
    #[cfg(test)]
    test_hosts: Option<TestHosts>,
}

/// Tests: names mapped to stand-ins, and names treated as public.
#[cfg(test)]
type TestHosts = (Vec<(String, std::net::SocketAddr)>, Vec<String>);

/// The "newest" level a first page names: its own link, else a shelf's.
fn newest_link(page: &Page) -> Option<&SecretLink> {
    page.links
        .iter()
        .find(|l| l.rel == Rel::SortNew)
        .or_else(|| {
            page.entries
                .iter()
                .flat_map(|e| e.links.iter())
                .find(|l| l.rel == Rel::SortNew && l.is_level())
        })
        .map(|l| &l.href)
}

/// Whether `link` is on the catalog's own `address`, so the check may keep
/// it and send its one request there: for a secret address, a link under
/// its secret prefix, and still under its path once resolved, never
/// above the key on the same host (none when the prefix cannot hold the
/// key back, as such a link would hold the key); else a plain link with
/// the same scheme, host and port. A link from a page or from the record
/// file, which is read as hostile, passes this before it is kept or used.
fn on_own_origin(link: &SecretLink, address: &Address, prefix: Option<&SecretPrefix>) -> bool {
    let whole = if address.is_secret() {
        if prefix.is_none() || !link.is_under_secret() {
            return false;
        }
        link.address(prefix)
    } else {
        if link.is_under_secret() {
            return false;
        }
        link.address(None)
    };
    let Some(whole) = whole.and_then(|w| Address::parse(&w).ok()) else {
        return false;
    };
    if whole.origin() != address.origin() {
        return false;
    }
    if address.is_secret() {
        // The prefix is the catalog address itself, up to and including
        // its key: the resolved link starts with it, then ends or goes on
        // with a path, a query or a fragment.
        let base = address.expose();
        let base = base.trim_end_matches('/');
        let text = whole.expose();
        return text
            .strip_prefix(base)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']));
    }
    true
}

impl App {
    /// The wall clock, in seconds since 1970; the tests set it.
    fn catalog_check_wall(&self) -> u64 {
        #[cfg(test)]
        if let Some(w) = self.catalog_check.wall {
            return w;
        }
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }

    /// Says `said` now, or keeps it while a document is read aloud.
    fn catalog_check_say(&mut self, said: Said) {
        self.catalog_check.held.push(said);
        self.catalog_check_flush();
    }

    /// Says what was kept, once nothing is read aloud. True when anything
    /// was said.
    fn catalog_check_flush(&mut self) -> bool {
        if self.live_reading_now() || self.catalog_check.held.is_empty() {
            return false;
        }
        for said in std::mem::take(&mut self.catalog_check.held) {
            match said {
                Said::Routine(m) => self.note(&m),
                Said::Error(m) => self.error(&m),
            }
        }
        true
    }

    /// "Check for new books now": every saved catalog, one after another.
    pub(crate) fn catalog_check_now_command(&mut self) -> Vec<Effect> {
        let ids: Vec<String> = self
            .settings
            .catalogs
            .servers
            .iter()
            .filter(|(_, s)| s.has_catalog())
            .map(|(id, _)| id.clone())
            .collect();
        if ids.is_empty() {
            let m = self.msg("catalog-no-server");
            self.tell(&m);
            return vec![Effect::Redraw];
        }
        let c = &mut self.catalog_check;
        c.queue.retain(|(id, _)| !ids.contains(id));
        c.queue.extend(ids.iter().map(|id| (id.clone(), true)));
        c.summary = Some(Summary::default());
        let m = self.msg_args("catalog-check-now-started", &args!["count" => ids.len()]);
        self.note(&m);
        self.catalog_check_next();
        vec![Effect::Redraw]
    }

    /// The tick: the round two minutes after the start, a finished
    /// request's result, and the next server.
    pub(crate) fn catalog_check_tick(&mut self, now: Instant) -> Vec<Effect> {
        let started = *self.catalog_check.started.get_or_insert(now);
        let mut said = self.catalog_check_flush();
        // A request still waiting for its turn (behind a page or a book of
        // the same server) is stopped once its server changed: Sign out,
        // an edit, a consent taken back, a moved address.
        if self
            .catalog_check
            .job
            .as_ref()
            .is_some_and(|job| !self.catalog_check_still(job))
            && let Some(job) = self.catalog_check.job.take()
        {
            job.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        if let Some(job) = self.catalog_check.job.as_ref() {
            let fetched = match job.rx.try_recv() {
                Ok(f) => Some(f),
                Err(TryRecvError::Disconnected) => Some(Fetched::Failed(Reason::Other.into())),
                Err(TryRecvError::Empty) => None,
            };
            let Some(fetched) = fetched else {
                return Self::redraw_if(said);
            };
            let job = self.catalog_check.job.take().expect("a job");
            self.catalog_check_result(job, fetched);
            said = true;
        }
        if !self.catalog_check.round_queued
            && now.duration_since(started) >= AFTER_START
            && !self.live_reading_now()
        {
            self.catalog_check.round_queued = true;
            let ids: Vec<String> = self
                .settings
                .catalogs
                .servers
                .iter()
                .filter(|(_, s)| s.check_new)
                .map(|(id, _)| id.clone())
                .collect();
            let c = &mut self.catalog_check;
            for id in ids {
                if !c.queue.iter().any(|(q, _)| *q == id) {
                    c.queue.push_back((id, false));
                }
            }
        }
        said |= self.catalog_check_next();
        Self::redraw_if(said)
    }

    fn redraw_if(said: bool) -> Vec<Effect> {
        if said {
            vec![Effect::Redraw]
        } else {
            Vec::new()
        }
    }

    /// Starts the next server's request, when none is under way: a server
    /// that may not be checked now is passed over (said only when the
    /// reader asked). A server the reader did not ask for waits while a
    /// document is read aloud. True when anything was said.
    fn catalog_check_next(&mut self) -> bool {
        let mut said = false;
        while self.catalog_check.job.is_none() {
            let Some((_, asked)) = self.catalog_check.queue.front().cloned() else {
                break;
            };
            if !asked && self.live_reading_now() {
                break;
            }
            let Some((id, asked)) = self.catalog_check.queue.pop_front() else {
                break;
            };
            if let Err(skip) = self.catalog_check_start(&id, asked)
                && asked
            {
                self.catalog_check_say_skip(&id, skip);
                said = true;
            }
        }
        if self.catalog_check.job.is_none()
            && self.catalog_check.queue.is_empty()
            && let Some(summary) = self.catalog_check.summary.take()
        {
            let mut m = if summary.read == 0 {
                self.msg("catalog-check-now-none")
            } else {
                self.msg_args("catalog-check-now-done", &args!["count" => summary.read])
            };
            for (reason, count) in summary.skipped {
                m.push(' ');
                m.push_str(&self.msg_args(
                    "catalog-check-now-skipped",
                    &args!["count" => count, "reason" => reason],
                ));
            }
            self.catalog_check_say(Said::Routine(m));
            said = true;
        }
        said
    }

    /// True while `job` may still be sent and its answer kept: its server
    /// is there with the same settings' number, and, unless the reader
    /// asked, its quiet check is still on.
    fn catalog_check_still(&self, job: &Job) -> bool {
        self.catalog_server(&job.server)
            .is_some_and(|s| job.asked || s.check_new)
            && self.catalog_server_epoch(&job.server) == job.epoch
    }

    /// Why server `id` was not checked, in words, at the reader's press.
    fn catalog_check_say_skip(&mut self, id: &str, skip: Skip) {
        let name = self.catalog_server_name(id);
        if !matches!(skip, Skip::NoCatalog | Skip::Off | Skip::NotDue)
            && let Some(summary) = self.catalog_check.summary.as_mut()
        {
            *summary.skipped.entry(skip.reason()).or_insert(0) += 1;
        }
        let said = match skip {
            Skip::NoCatalog | Skip::Off | Skip::NotDue => return,
            Skip::AskEachTime => Said::Routine(
                self.msg_args("catalog-check-asks-each-time", &args!["server" => name]),
            ),
            Skip::HumanUseOnly => {
                Said::Routine(self.msg_args("catalog-check-unavailable", &args!["server" => name]))
            }
            Skip::AddressChanged => {
                Said::Error(self.msg_args("catalog-address-changed", &args!["server" => name]))
            }
            Skip::Stopped => {
                Said::Error(self.msg_args("catalog-check-stopped", &args!["server" => name]))
            }
            Skip::NeedsPassword => Said::Routine(
                self.msg_args("catalog-check-needs-password", &args!["server" => name]),
            ),
            Skip::PlainHttp | Skip::NoState => {
                Said::Routine(self.msg_args("catalog-check-skipped", &args!["server" => name]))
            }
        };
        self.catalog_check_say(said);
    }

    /// Sends server `id`'s request, when every gate passes.
    /// A job the reader did not ask for starts inside the no-press guard
    /// ([`App::catalog_without_press`]); its request reads nothing more,
    /// and its result is handled in the same guard
    /// ([`App::catalog_check_result`]).
    fn catalog_check_start(&mut self, id: &str, asked: bool) -> Result<(), Skip> {
        if asked {
            self.catalog_check_start_now(id, true)
        } else {
            self.catalog_without_press(|app| app.catalog_check_start_now(id, false))
        }
    }

    fn catalog_check_start_now(&mut self, id: &str, asked: bool) -> Result<(), Skip> {
        let ready = self.catalog_check_gate(id, asked)?;
        let client = Arc::clone(&ready.target.client);
        let prefix = ready.target.prefix.clone();
        let (rx, cancel) = start_fetch(ready.target, Want::Page(ready.link.clone()));
        self.catalog_check.job = Some(Job {
            server: id.to_owned(),
            epoch: ready.epoch,
            mark: ready.mark,
            link: ready.link,
            first_page: ready.first_page,
            asked,
            client,
            prefix,
            rx,
            cancel,
        });
        Ok(())
    }

    /// Every gate a request of the check passes, read now, and what it
    /// is sent with: the server's own client settings from the saved
    /// servers, with no password but a remembered one. `asked` is the
    /// reader's press: the switch and the hours are not needed then, and
    /// the password store may be read; every other gate is, and no
    /// password is ever asked for.
    ///
    /// With no press, the password store is not read where it may show a
    /// dialog of its own: only a password or secret address read for the
    /// same account at a press of the reader's earlier in this session is
    /// used ([`App::catalog_without_press`]); with none, the server is
    /// skipped in silence until the reader has opened it.
    pub(crate) fn catalog_check_gate(&mut self, id: &str, asked: bool) -> Result<Ready, Skip> {
        if asked {
            self.catalog_check_gate_now(id, true)
        } else {
            self.catalog_without_press(|app| app.catalog_check_gate_now(id, false))
        }
    }

    fn catalog_check_gate_now(&mut self, id: &str, asked: bool) -> Result<Ready, Skip> {
        let server = self.catalog_server(id).cloned().ok_or(Skip::NoCatalog)?;
        if !server.has_catalog() {
            return Err(Skip::NoCatalog);
        }
        if !asked && !server.check_new {
            return Err(Skip::Off);
        }
        let user = self.catalog_user(id, Endpoint::Catalog);
        if !user.is_empty() && !server.remember_password {
            return Err(Skip::AskEachTime);
        }
        // An address moved by an import or a hand edit turns its consents
        // off here, before they are read; so does a switch with no yes.
        self.catalog_check_origins();
        if !asked && !self.catalog_check_consented(id) {
            return Err(Skip::Off);
        }
        let mut config = match self.catalog_server_config(id, Endpoint::Catalog) {
            Ok(c) => c,
            Err(ConfigProblem::AddressChanged) => return Err(Skip::AddressChanged),
            Err(_) => return Err(Skip::NoCatalog),
        };
        let address = config.address.clone();
        if human_use_only(&address.host()) {
            return Err(Skip::HumanUseOnly);
        }
        let state_dir = self
            .paths
            .as_ref()
            .map(|p| p.state_dir())
            .ok_or(Skip::NoState)?;
        // A secret address is marked by its origin only, never its key.
        let where_ = if address.is_secret() {
            let scheme = if address.is_https() { "https" } else { "http" };
            format!("{scheme}://{}:{}", address.host(), address.port())
        } else {
            server.catalog.trim().to_owned()
        };
        let mark = record::mark(&where_, &user);
        let mut rec = record::load(&state_dir, id);
        if rec.mark != mark {
            rec.restart(mark.clone());
        }
        if rec.stopped {
            // Signed in by hand since: the checks start again.
            if self.catalog_signed_in_as(id, Endpoint::Catalog).is_none() {
                return Err(Skip::Stopped);
            }
            rec.stopped = false;
            record::save(&state_dir, id, &rec);
        }
        if !asked {
            let now = self.catalog_check_wall();
            // Never more often than the reader agreed to, nor than the
            // setting says now; counted from the last request that left,
            // answered or not.
            let hours = self
                .settings
                .catalogs
                .check_hours
                .max(rec.agreed_hours)
                .max(1);
            let last = rec.checked.max(rec.tried);
            if last != 0 && now >= last && now - last < u64::from(hours) * 3600 {
                return Err(Skip::NotDue);
            }
        }
        // Only a remembered password, read now; never one held for this
        // session.
        config.credentials = None;
        if !user.is_empty() {
            let password = self
                .catalog_remembered_password(id)
                .ok_or(Skip::NeedsPassword)?;
            config.credentials = Some(Credentials::new(user, password).ok_or(Skip::NeedsPassword)?);
        }
        let protects = config.credentials.is_some() || address.is_secret();
        if !address.is_https() && protects && !config.plain_http_allowed {
            return Err(Skip::PlainHttp);
        }
        let text = address.expose();
        let prefix = if address.is_secret() {
            SecretPrefix::new(&text)
        } else {
            None
        };
        let root = Context::new(&text, prefix.as_ref())
            .ok()
            .and_then(|c| c.page_link())
            .ok_or(Skip::NoCatalog)?;
        // The record is read as hostile: a "newest" link that is not on
        // this address now (edited, or kept for an address since moved)
        // is dropped, and the first page is read.
        let newest = (!rec.newest.is_empty())
            .then(|| SecretLink::from_stored(&rec.newest))
            .flatten()
            .filter(|l| on_own_origin(l, &address, prefix.as_ref()));
        if newest.is_none() && !rec.newest.is_empty() {
            rec.newest.clear();
            record::save(&state_dir, id, &rec);
        }
        let (link, first_page) = match newest {
            Some(l) => (l, false),
            None => (root, true),
        };
        let epoch = self.catalog_server_epoch(id);
        let gate = self.catalog_gate(id);
        let client = Client::with_gate(config, gate).map_err(|_| Skip::NoCatalog)?;
        // Tests: browsing's own test hooks, so no name but a stand-in's is
        // ever looked up, whatever else fails.
        #[cfg(test)]
        let client = {
            let (hosts, public) = self.catalog_check.test_hosts.clone().unwrap_or_default();
            let public: Vec<&str> = public.iter().map(String::as_str).collect();
            client.with_hooks(hosts, &public, None)
        };
        Ok(Ready {
            target: Target {
                client: Arc::new(client),
                prefix,
                prefer_json: server.prefer_json,
            },
            link,
            first_page,
            mark,
            epoch,
        })
    }

    /// A request ended: what it read is compared with the last check and
    /// kept, and the news said.
    ///
    /// A job the reader did not ask for is handled whole inside the
    /// no-press guard ([`App::catalog_without_press`]), as its gate was:
    /// learning, a refusal, a failure and what is written back read the
    /// password store only as that guard allows.
    fn catalog_check_result(&mut self, job: Job, fetched: Fetched) {
        if job.asked {
            self.catalog_check_result_now(job, fetched);
        } else {
            self.catalog_without_press(|app| app.catalog_check_result_now(job, fetched));
        }
    }

    fn catalog_check_result_now(&mut self, job: Job, fetched: Fetched) {
        let id = job.server.clone();
        // The server changed while the request ran (an edit, a consent
        // taken back, Sign out, Forget): nothing it brought is kept or
        // said, and nothing is learned from it.
        let still = self.catalog_check_still(&job);
        let Some(state_dir) = self.paths.as_ref().map(|p| p.state_dir()) else {
            return;
        };
        if !still {
            return;
        }
        let mut rec = record::load(&state_dir, &id);
        if rec.mark != job.mark {
            rec.restart(job.mark.clone());
        }
        let name = self.catalog_server_name(&id);
        let now = self.catalog_check_wall();
        // Every request that left counts toward the hours, so a server
        // that fails is tried once in them, not at every start; with no
        // network nothing left.
        let left = !matches!(
            fetched,
            Fetched::Failed(Failure::Stopped | Failure::Failed(Reason::NoNetwork))
        );
        if left {
            rec.tried = now;
        }
        match fetched {
            Fetched::Page(page) => {
                self.catalog_learned(&id, Endpoint::Catalog, &job.client);
                if let Some(summary) = self.catalog_check.summary.as_mut().filter(|_| job.asked) {
                    summary.read += 1;
                }
                self.catalog_check_read(&id, &job, *page, &mut rec, now);
            }
            Fetched::Failed(Failure::SignInRefused) => {
                // Stopped until the reader signs in by hand, said once: no
                // daily retry, so no account is locked by textweaver.
                self.catalog_password_refused(&id, Endpoint::Catalog);
                rec.stopped = true;
                let m = self.msg_args("catalog-check-stopped", &args!["server" => name]);
                self.catalog_check_say(Said::Error(m));
            }
            Fetched::Failed(Failure::Failed(reason)) => {
                let newest_gone = reason == Reason::NotThere && !job.first_page;
                if newest_gone {
                    // The "newest" level is gone: the next check reads the
                    // first page again. The server answered: nothing to
                    // say unless asked.
                    rec.newest.clear();
                }
                if job.asked {
                    let why = self.msg(reason.message_id());
                    let m = self.msg_args(
                        "catalog-unreachable",
                        &args!["server" => name, "reason" => why],
                    );
                    self.catalog_check_say(Said::Routine(m));
                } else if reason != Reason::NoNetwork
                    && !newest_gone
                    && now.saturating_sub(rec.unreachable_said) >= DAY_SECONDS
                {
                    rec.unreachable_said = now;
                    let m = self.msg_args("catalog-check-unreachable", &args!["server" => name]);
                    self.catalog_check_say(Said::Routine(m));
                }
            }
            Fetched::Failed(Failure::SignInNeeded(_)) => {
                if job.asked {
                    let m = self.msg_args("catalog-check-needs-password", &args!["server" => name]);
                    self.catalog_check_say(Said::Routine(m));
                }
            }
            _ => {
                // Anything that needs the reader (a question, another
                // sign-in, not a catalog): silent, unless asked.
                if job.asked {
                    let m = self.msg_args("catalog-check-skipped", &args!["server" => name]);
                    self.catalog_check_say(Said::Routine(m));
                }
            }
        }
        record::save(&state_dir, &id, &rec);
    }

    /// A page read: new books, and on a first page shelves whose date
    /// changed, against the last check of the same link.
    fn catalog_check_read(
        &mut self,
        id: &str,
        job: &Job,
        page: Page,
        rec: &mut record::Record,
        now: u64,
    ) {
        let link = record::hash(&["link", &job.link.stored()]);
        let first = rec.checked == 0;
        let same_place = rec.link == link;
        let keys: BTreeSet<String> = page.entries.iter().map(record::key).collect();
        let mut shelves = BTreeMap::new();
        if job.first_page {
            for e in page.entries.iter().filter(|e| e.kind() == EntryKind::Level) {
                let date = e.updated.as_deref().unwrap_or_default();
                shelves.insert(record::key(e), record::hash(&["date", date]));
            }
        }
        let mut new_books = Vec::new();
        let mut changed = 0;
        if !first && same_place {
            new_books = page
                .entries
                .iter()
                .filter(|e| e.kind() == EntryKind::Book && !rec.entries.contains(&record::key(e)))
                .cloned()
                .collect();
            changed = shelves
                .iter()
                .filter(|(k, v)| rec.shelves.get(*k).is_some_and(|old| old != *v))
                .count();
        }
        if job.first_page {
            // Kept only on the catalog's own address, and never for a
            // secret address whose key cannot be held back: then the first
            // page is read each time.
            rec.newest = newest_link(&page)
                .filter(|l| on_own_origin(l, job.client.server(), job.prefix.as_ref()))
                .map(SecretLink::stored)
                .unwrap_or_default();
        }
        rec.take(link, keys, shelves);
        rec.checked = now;
        // Books downloaded before whose entry on this page is newer
        // (Part F, quick win 8): by server and entry id, from the download
        // record; nothing more is fetched or downloaded. Each newer copy
        // (entry id and date) is said once, keyed as new books are; the
        // first check only takes note.
        let now_newer: BTreeSet<String> = page
            .entries
            .iter()
            .filter(|e| {
                e.kind() == EntryKind::Book
                    && self.catalog_download_local(id, e) == textweaver_catalog::Local::NewerCopy
            })
            .map(record::newer_key)
            .take(textweaver_catalog::MAX_ROWS)
            .collect();
        let newer = now_newer.difference(&rec.newer).count();
        rec.newer = now_newer;
        let name = self.catalog_server_name(id);
        if first {
            let m = self.msg_args("catalog-check-first", &args!["server" => name]);
            self.catalog_check_say(Said::Routine(m));
            return;
        }
        let n = new_books.len();
        if n > 0 {
            rec.unseen = rec
                .unseen
                .saturating_add(u32::try_from(n).unwrap_or(u32::MAX));
            let m = self.msg_args(
                "catalog-new-books",
                &args!["count" => n, "server" => name.as_str()],
            );
            self.catalog_check_say(Said::Routine(m));
            let found = self
                .catalog_check
                .found
                .entry(id.to_owned())
                .or_insert_with(|| Found {
                    link: job.link.clone(),
                    entries: Vec::new(),
                    epoch: job.epoch,
                });
            if found.link != job.link || found.epoch != job.epoch {
                found.link = job.link.clone();
                found.epoch = job.epoch;
                found.entries.clear();
            }
            let had: BTreeSet<String> = found.entries.iter().map(record::key).collect();
            found.entries.extend(
                new_books
                    .into_iter()
                    .filter(|e| !had.contains(&record::key(e))),
            );
            found.entries.truncate(MAX_FOUND);
        }
        if changed > 0 {
            let m = self.msg_args(
                "catalog-shelves-changed",
                &args!["count" => changed, "server" => name.as_str()],
            );
            self.catalog_check_say(Said::Routine(m));
        }
        if newer > 0 {
            let m = self.msg_args(
                "catalog-newer-copies",
                &args!["count" => newer, "server" => name.as_str()],
            );
            self.catalog_check_say(Said::Routine(m));
        }
        if n == 0 && changed == 0 && newer == 0 && job.asked {
            let m = self.msg_args("catalog-new-books-none", &args!["server" => name]);
            self.catalog_check_say(Said::Routine(m));
        }
    }

    /// Server `id`'s row on the servers list, with its new books not yet
    /// looked at.
    pub(crate) fn catalog_check_row(&self, id: &str, row: String) -> String {
        let Some(state_dir) = self.paths.as_ref().map(|p| p.state_dir()) else {
            return row;
        };
        let unseen = record::load(&state_dir, id).unseen;
        if unseen == 0 {
            return row;
        }
        // The count right after the name, so it stays on a short line:
        // "Home shelf, 1 new book, books.example".
        let count = self.msg_args("name-catalog-row-new-books", &args!["count" => unseen]);
        let name = self.catalog_server_name(id);
        match row.strip_prefix(name.as_str()) {
            Some(rest) => format!("{name}, {count}{rest}"),
            None => format!("{count}, {row}"),
        }
    }

    /// The reader opened server `id`: the servers list stops counting its
    /// new books. "New since my last visit" stays for this session.
    pub(crate) fn catalog_check_opened(&mut self, id: &str) {
        let Some(state_dir) = self.paths.as_ref().map(|p| p.state_dir()) else {
            return;
        };
        let mut rec = record::load(&state_dir, id);
        if rec.unseen != 0 {
            rec.unseen = 0;
            record::save(&state_dir, id, &rec);
        }
    }

    /// The books the check found new on server `id` in this session, and
    /// the level they were found in; none once the server's settings
    /// changed (an edit, Sign out, a moved address).
    pub(crate) fn catalog_found(&self, id: &str) -> Option<(SecretLink, Vec<Entry>)> {
        self.catalog_found_now(id)
            .map(|f| (f.link.clone(), f.entries.clone()))
    }

    fn catalog_found_now(&self, id: &str) -> Option<&Found> {
        let epoch = self.catalog_server_epoch(id);
        self.catalog_check
            .found
            .get(id)
            .filter(|f| !f.entries.is_empty() && f.epoch == epoch)
    }

    /// "New since my last visit, 3 books".
    pub(crate) fn catalog_new_since_row(&self, id: &str) -> String {
        let n = self.catalog_found_now(id).map_or(0, |f| f.entries.len());
        self.msg_args("name-catalog-new-since", &args!["count" => n])
    }

    /// Tests: the check's client maps these names to stand-ins and treats
    /// `public` as public; every other name is refused before a lookup.
    #[cfg(test)]
    pub(crate) fn catalog_check_set_test_hosts(
        &mut self,
        hosts: Vec<(String, std::net::SocketAddr)>,
        public: Vec<String>,
    ) {
        self.catalog_check.test_hosts = Some((hosts, public));
    }

    /// True when server `id`'s quiet check is on with the reader's yes,
    /// given in this app's form for the catalog address it has now (its
    /// fingerprint). A switch set any other way (a settings file edited
    /// by hand, copied, imported or synced) has no yes in this computer's
    /// state folder, and counts as off.
    pub(crate) fn catalog_check_consented(&self, id: &str) -> bool {
        let Some(server) = self.catalog_server(id) else {
            return false;
        };
        let Some(state_dir) = self.paths.as_ref().map(|p| p.state_dir()) else {
            return false;
        };
        if !server.check_new || server.catalog_origin.is_empty() {
            return false;
        }
        let rec = record::load(&state_dir, id);
        !rec.consent.is_empty() && rec.consent == record::consent(id, &server.catalog_origin)
    }

    /// Turns off every quiet check that has no yes of the reader's
    /// ([`App::catalog_check_consented`]), so it reads as off, in the form
    /// too, until the reader turns it on and answers. Run with the address
    /// checks (at start, after an import, before a request); reads no
    /// password store.
    pub(crate) fn catalog_check_consents(&mut self) {
        if self.paths.is_none() {
            return;
        }
        let off: Vec<String> = self
            .settings
            .catalogs
            .servers
            .iter()
            .filter(|(id, s)| s.check_new && !self.catalog_check_consented(id))
            .map(|(id, _)| id.clone())
            .collect();
        if off.is_empty() {
            return;
        }
        let _ = self.update_settings(|s| {
            for id in &off {
                if let Some(server) = s.catalogs.servers.get_mut(id) {
                    server.check_new = false;
                }
            }
        });
    }

    /// Server `id` was saved from its form. `yes`: the reader answered yes
    /// to the quiet check's question in this save, which is kept with the
    /// address's fingerprint and the hours agreed. A check left on with no
    /// valid yes is turned off; a check turned off drops the yes.
    pub(crate) fn catalog_check_saved(&mut self, id: &str, yes: bool) {
        let Some(state_dir) = self.paths.as_ref().map(|p| p.state_dir()) else {
            return;
        };
        let Some(server) = self.catalog_server(id).cloned() else {
            return;
        };
        let mut rec = record::load(&state_dir, id);
        if server.check_new && yes && !server.catalog_origin.is_empty() {
            rec.consent = record::consent(id, &server.catalog_origin);
            rec.agreed_hours = self.settings.catalogs.check_hours;
            record::save(&state_dir, id, &rec);
        } else if server.check_new {
            self.catalog_check_consents();
        } else if !rec.consent.is_empty() {
            rec.consent.clear();
            rec.agreed_hours = 0;
            record::save(&state_dir, id, &rec);
        }
    }

    /// Server `id` was forgotten (R9): its record goes, with what was
    /// found, and a request under way for it is stopped.
    pub(crate) fn catalog_check_forget(&mut self, id: &str) {
        let c = &mut self.catalog_check;
        c.found.remove(id);
        c.queue.retain(|(q, _)| q != id);
        if c.job.as_ref().is_some_and(|j| j.server == id)
            && let Some(job) = c.job.take()
        {
            job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if let Some(state_dir) = self.paths.as_ref().map(|p| p.state_dir()) {
            record::forget(&state_dir, id);
        }
    }
}

/// What a request of the check is sent with, every gate passed.
pub(crate) struct Ready {
    target: Target,
    link: SecretLink,
    first_page: bool,
    mark: String,
    epoch: u64,
}
