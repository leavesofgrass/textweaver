//! The HTTP client for book catalogs and position sync (beta 7, Part B
//! of the catalogs spec, with R1, R2 and R4).
//!
//! One [`Client`] per saved server address (its catalog, or its position
//! sync). It fetches only what it is asked for, one address at a time:
//! there is no way to hand it a list of links, so it can never run ahead
//! of the reader (B6).
//!
//! - **Addresses:** only `http` and `https` ([`Address`]); a user name or
//!   password inside an address is refused. An address may hold a key
//!   (R2): it has no readable debug form, and [`Address::host`] is what
//!   is shown.
//! - **Redirects** are followed by the client, not the library: at most
//!   five, never from `https` to `http`, the sign-in only to the server's
//!   own origin (scheme, host, port), and a redirect or link from a
//!   public catalog into the reader's own network is refused until the
//!   reader says yes ([`Failure::PrivateAddress`]).
//! - **Private addresses** (R4) are checked on the addresses a host name
//!   resolves to, before any socket opens, for the first request and
//!   each redirect. A saved server on a home address is the reader's own
//!   choice and needs no question; so are other home addresses it leads
//!   to.
//! - **Sign-in** (B2, R4): nothing is sent until the server asks (or,
//!   for the position sync server's `sync_basic`, when the entry says
//!   so). Over HTTPS Basic is preferred, over plain HTTP Digest; any
//!   password, key or secret address over plain HTTP needs the reader's
//!   yes first ([`Failure::PlainHttpNotAllowed`]). A 401 after the
//!   password was sent is [`Failure::SignInRefused`] and stops: no retry
//!   loop. A stale Digest nonce is retried once.
//! - **Limits:** 8 MiB for a page, 64 KiB for a sync answer, the size the
//!   caller gives for a book; 15 seconds to connect and 30 for a page;
//!   2 and 5, or 5 and 10, for position sync; an idle timer of 120
//!   seconds for a book, with no total limit; at most one request at a
//!   time to one server and at least its `gap_ms` between two
//!   ([`Gate`]).
//! - **Secrets** ([`Secret`], [`Credentials`]) live in memory for the
//!   call, have no readable debug form, and are never put into an error
//!   or a log line. The client logs a server id and a status, never an
//!   address. Every failure is one of textweaver's own fixed reasons
//!   ([`Reason`]), never the library's words.
//!
//! The User-Agent is the project's one neutral constant,
//! [`textweaver_components::USER_AGENT`]: nothing about the reader or
//! the computer.

mod address;
mod auth;
mod failure;
mod md5;
mod net;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub use address::{Address, AddressError, Origin, is_private_host, is_private_ip};
pub use auth::{Credentials, Secret, SignInKind};
pub use failure::{Failure, Reason};

use auth::{Choice, DigestChallenge};
use net::{Hooks, Method, Roots, Wire, WireBody, WireError, WireReply};

/// The most redirects followed for one request (B2).
pub const MAX_REDIRECTS: usize = 5;

/// The largest catalog page (B1).
pub const PAGE_LIMIT: u64 = 8 * 1024 * 1024;

/// The largest position sync answer.
pub const SYNC_LIMIT: u64 = 64 * 1024;

/// The most of an error page that is read (its words are never shown).
const ERROR_BODY_LIMIT: u64 = 64 * 1024;

/// The `Accept` header of a page request, the XML kind first (R4).
pub const ACCEPT_XML_FIRST: &str = "application/atom+xml;profile=opds-catalog, application/atom+xml;q=0.9, application/opds+json;q=0.8, application/xml;q=0.5, */*;q=0.1";

/// The `Accept` header of a page request for a server set to prefer the
/// JSON kind (R4, `prefer_json`).
pub const ACCEPT_JSON_FIRST: &str = "application/opds+json, application/atom+xml;profile=opds-catalog;q=0.9, application/atom+xml;q=0.8, application/json;q=0.5, */*;q=0.1";

/// The `Accept` header of a position sync request (the protocol's own).
pub const ACCEPT_SYNC: &str = "application/vnd.koreader.v1+json";

/// What a request is for, which sets its limits and timers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A catalog page or search: 8 MiB, 15 seconds to connect, 30 in all.
    Page,
    /// A position sync place, fetched or sent: 64 KiB, 2 seconds to
    /// connect, 5 in all (R6).
    SyncPlace,
    /// The position sync sign-in check: 64 KiB, 5 seconds to connect, 10
    /// in all (R6).
    SyncCheck,
    /// A book: at most `limit` bytes, 15 seconds to connect, then 120
    /// seconds without progress; no total limit, so a large book is not
    /// cut off (R4).
    Book {
        /// The most bytes taken.
        limit: u64,
    },
}

impl Kind {
    fn connect(self) -> Duration {
        match self {
            Kind::SyncPlace => Duration::from_secs(2),
            Kind::SyncCheck => Duration::from_secs(5),
            Kind::Page | Kind::Book { .. } => Duration::from_secs(15),
        }
    }

    fn total(self) -> Option<Duration> {
        match self {
            Kind::Page => Some(Duration::from_secs(30)),
            Kind::SyncPlace => Some(Duration::from_secs(5)),
            Kind::SyncCheck => Some(Duration::from_secs(10)),
            Kind::Book { .. } => None,
        }
    }

    fn idle(self) -> Duration {
        match self {
            Kind::Book { .. } => Duration::from_secs(120),
            other => other.total().unwrap_or(Duration::from_secs(30)),
        }
    }

    /// The most bytes of an answer taken.
    pub fn limit(self) -> u64 {
        match self {
            Kind::Page => PAGE_LIMIT,
            Kind::SyncPlace | Kind::SyncCheck => SYNC_LIMIT,
            Kind::Book { limit } => limit,
        }
    }
}

/// A flag that stops a request (Escape). Set it from another thread.
pub type Cancel = Arc<AtomicBool>;

/// One request: an address, what it is for, and any headers.
#[derive(Clone, Debug)]
pub struct Request {
    address: Address,
    kind: Kind,
    headers: Vec<(&'static str, Value)>,
    cancel: Option<Cancel>,
}

/// A header's value, plain or secret.
#[derive(Clone, Debug)]
enum Value {
    Plain(String),
    Secret(Secret),
}

impl Request {
    /// A catalog page, with the `Accept` header of R4.
    pub fn page(address: Address, prefer_json: bool) -> Request {
        let accept = if prefer_json {
            ACCEPT_JSON_FIRST
        } else {
            ACCEPT_XML_FIRST
        };
        Request::new(address, Kind::Page).header("Accept", accept)
    }

    /// A position sync request (a place, or the sign-in check), with the
    /// protocol's `Accept` header. Its user name and key go in with
    /// [`Request::header`] and [`Request::secret_header`].
    pub fn sync(address: Address, kind: Kind) -> Request {
        Request::new(address, kind).header("Accept", ACCEPT_SYNC)
    }

    /// A book of at most `limit` bytes.
    pub fn book(address: Address, limit: u64) -> Request {
        Request::new(address, Kind::Book { limit }).header("Accept", "*/*")
    }

    /// A request with no headers of its own.
    pub fn new(address: Address, kind: Kind) -> Request {
        Request {
            address,
            kind,
            headers: Vec::new(),
            cancel: None,
        }
    }

    /// Adds a header. A value with a line break is dropped.
    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Request {
        let value = value.into();
        if !value.contains(['\r', '\n']) {
            self.headers.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
            self.headers.push((name, Value::Plain(value)));
        }
        self
    }

    /// Adds a header whose value is a secret (position sync's key). It
    /// goes only to the server's own origin, and over plain HTTP only
    /// after the reader's yes.
    pub fn secret_header(mut self, name: &'static str, value: Secret) -> Request {
        if !value.expose().contains(['\r', '\n']) {
            self.headers.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
            self.headers.push((name, Value::Secret(value)));
        }
        self
    }

    /// Lets the request be stopped by the flag.
    pub fn cancel(mut self, flag: Cancel) -> Request {
        self.cancel = Some(flag);
        self
    }

    /// The address asked for.
    pub fn address(&self) -> &Address {
        &self.address
    }

    /// What the request is for.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    fn has_secret_header(&self) -> bool {
        self.headers
            .iter()
            .any(|(_, v)| matches!(v, Value::Secret(_)))
    }

    fn stopped(&self) -> bool {
        self.cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::SeqCst))
    }
}

/// A whole answer: a page or a position sync reply.
#[derive(Clone, Debug)]
pub struct Reply {
    /// The HTTP status.
    pub status: u16,
    /// The `Content-Type`, as the server gave it.
    pub content_type: Option<String>,
    /// The address the answer came from, after any redirects: the base
    /// for the page's own links. It keeps the asked address's secret
    /// mark.
    pub address: Address,
    /// The body, at most the kind's limit (64 KiB for an error page).
    pub body: Vec<u8>,
    /// Seconds the server asked to wait (`Retry-After`, on 429 and 503).
    pub retry_after: Option<u64>,
}

impl Reply {
    /// True for a 2xx status.
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The failure a catalog page's status means, if any: 404 and 410
    /// are "not there", a 5xx is the server's fault, any other status
    /// that is not 2xx is "other". Position sync reads statuses itself
    /// (R6), so it uses [`Reply::status`].
    pub fn failure(&self) -> Option<Failure> {
        match self.status {
            200..=299 => None,
            404 | 410 => Some(Reason::NotThere.into()),
            500..=599 => Some(Reason::ServerFault.into()),
            _ => Some(Reason::Other.into()),
        }
    }
}

/// Where a broken download resumes: the bytes already kept, and the
/// validator the server gave for them (R5). Without a validator a
/// broken download starts over, so none is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resume {
    /// Bytes already kept.
    pub from: u64,
    /// The `ETag` (a strong one) or `Last-Modified` given with them.
    pub validator: String,
}

/// A book being downloaded: read it with [`Download::read`]. It holds
/// the server's turn until it is dropped (one request at a time).
pub struct Download {
    /// The HTTP status: 200 for the whole file, 206 for the rest of it.
    pub status: u16,
    /// The `Content-Type`, as the server gave it.
    pub content_type: Option<String>,
    /// The address it came from, after any redirects.
    pub address: Address,
    /// True when the server sent the rest from [`Resume::from`]; false
    /// means the whole file, from the start.
    pub resumed: bool,
    /// The whole file's size when the server said it.
    pub total: Option<u64>,
    /// The validator to keep for a later resume: a strong `ETag`, else
    /// `Last-Modified`. `None`: a broken download starts over.
    pub validator: Option<String>,
    body: WireBody,
    read: u64,
    limit: u64,
    cancel: Option<Cancel>,
    _turn: Turn,
}

impl std::fmt::Debug for Download {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Download")
            .field("status", &self.status)
            .field("address", &self.address)
            .field("resumed", &self.resumed)
            .field("total", &self.total)
            .field("read", &self.read)
            .finish()
    }
}

impl Download {
    /// Reads some of the book into `buf`; 0 is the end. Over the limit
    /// is [`Reason::TooLarge`], nothing for the idle time is
    /// [`Reason::Stalled`], the cancel flag is [`Failure::Stopped`].
    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize, Failure> {
        if self
            .cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::SeqCst))
        {
            return Err(Failure::Stopped);
        }
        let n = self.body.read(buf)?;
        self.read += n as u64;
        if self.read > self.limit {
            return Err(Reason::TooLarge.into());
        }
        Ok(n)
    }

    /// Bytes read so far in this answer.
    pub fn bytes_read(&self) -> u64 {
        self.read
    }
}

/// One server's turn: at most one request at a time, and at least its
/// gap between two (B1). Share one gate between the catalog and the
/// position sync clients of one server.
#[derive(Debug, Default)]
pub struct Gate {
    state: Mutex<GateState>,
    freed: Condvar,
}

#[derive(Debug, Default)]
struct GateState {
    busy: bool,
    last: Option<Instant>,
}

/// A held turn; dropping it frees the gate and starts the gap.
struct Turn(Arc<Gate>);

impl Drop for Turn {
    fn drop(&mut self) {
        if let Ok(mut s) = self.0.state.lock() {
            s.busy = false;
            s.last = Some(Instant::now());
        }
        self.0.freed.notify_all();
    }
}

impl Gate {
    /// A free gate.
    pub fn new() -> Arc<Gate> {
        Arc::new(Gate::default())
    }

    /// Waits for the turn and the gap, checking the cancel flag.
    fn take(self: &Arc<Gate>, gap: Duration, cancel: Option<&Cancel>) -> Result<Turn, Failure> {
        let stopped = || cancel.is_some_and(|c| c.load(Ordering::SeqCst));
        let step = Duration::from_millis(50);
        let mut state = self
            .state
            .lock()
            .map_err(|_| Failure::from(Reason::Other))?;
        loop {
            if stopped() {
                return Err(Failure::Stopped);
            }
            if state.busy {
                state = self
                    .freed
                    .wait_timeout(state, step)
                    .map_err(|_| Failure::from(Reason::Other))?
                    .0;
                continue;
            }
            let wait = state
                .last
                .map(|t| gap.saturating_sub(t.elapsed()))
                .unwrap_or_default();
            if wait.is_zero() {
                state.busy = true;
                return Ok(Turn(Arc::clone(self)));
            }
            drop(state);
            std::thread::sleep(wait.min(step));
            state = self
                .state
                .lock()
                .map_err(|_| Failure::from(Reason::Other))?;
        }
    }
}

/// One saved server address, as the client needs it.
#[derive(Clone, Debug)]
pub struct ServerConfig {
    /// The server's id: the only thing about it that reaches the log.
    pub id: String,
    /// Its own address (the catalog's, or the position sync's). Sign-in
    /// goes only to this address's origin.
    pub address: Address,
    /// The sign-in, when one is held.
    pub credentials: Option<Credentials>,
    /// The reader said yes to signing in over plain HTTP (B3): for the
    /// catalog `plain_http_allowed`, for position sync
    /// `sync_plain_http_allowed`.
    pub plain_http_allowed: bool,
    /// Send Basic with the first request, without waiting to be asked:
    /// position sync's `sync_basic`, off by default.
    pub basic_first: bool,
    /// A certificate file whose certificates are the only roots for this
    /// server's own origin (B5, R4). Empty: the bundled roots.
    pub ca_file: Option<PathBuf>,
    /// The least time between two requests (`gap_ms`).
    pub gap: Duration,
}

impl ServerConfig {
    /// A server at `address` with no sign-in, the default gap of 250
    /// milliseconds, and the bundled roots.
    pub fn new(id: impl Into<String>, address: Address) -> ServerConfig {
        ServerConfig {
            id: id.into(),
            address,
            credentials: None,
            plain_http_allowed: false,
            basic_first: false,
            ca_file: None,
            gap: Duration::from_millis(250),
        }
    }
}

/// What the client remembers about its server for the session.
#[derive(Debug, Default)]
struct Session {
    credentials: Option<Credentials>,
    plain_http_allowed: bool,
    /// The reader said yes to following links from this catalog into the
    /// home network (B4); held until textweaver closes.
    private_links_allowed: bool,
    /// The reader said yes to an `http` link from this `https` catalog
    /// (R4); held until textweaver closes.
    plain_links_allowed: bool,
    /// The server asked for this sign-in once; from then on it is sent
    /// with the first request (B2).
    asked: Option<SignInKind>,
    /// The last Digest challenge and the nonce count used with it.
    digest: Option<(DigestChallenge, u32)>,
    /// The server's own host resolved to a home address.
    home: bool,
    /// A sign-in succeeded in this session (R9).
    signed_in: bool,
}

/// The HTTP client of one saved server address.
#[derive(Debug)]
pub struct Client {
    id: String,
    server: Address,
    basic_first: bool,
    gap: Duration,
    roots: Option<Roots>,
    gate: Arc<Gate>,
    session: Mutex<Session>,
    hooks: Hooks,
}

/// Seconds a `Retry-After` may ask for and still be read.
const MAX_RETRY_AFTER: u64 = 24 * 60 * 60;

impl Client {
    /// A client with a gate of its own. A certificate file that cannot be
    /// read is a certificate that cannot be trusted.
    pub fn new(config: ServerConfig) -> Result<Client, Failure> {
        Client::with_gate(config, Gate::new())
    }

    /// A client sharing `gate` with the other client of the same server.
    pub fn with_gate(config: ServerConfig, gate: Arc<Gate>) -> Result<Client, Failure> {
        let roots = match &config.ca_file {
            Some(path) if !path.as_os_str().is_empty() => Some(net::load_roots(path)?),
            _ => None,
        };
        let home = is_private_host(&config.address.host());
        Ok(Client {
            id: config.id,
            basic_first: config.basic_first,
            gap: config.gap,
            roots,
            gate,
            session: Mutex::new(Session {
                credentials: config.credentials,
                plain_http_allowed: config.plain_http_allowed,
                home,
                ..Session::default()
            }),
            server: config.address,
            hooks: Hooks::default(),
        })
    }

    /// The server's own address.
    pub fn server(&self) -> &Address {
        &self.server
    }

    fn session(&self) -> std::sync::MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Holds a sign-in for the session (a password just typed), or drops
    /// it. Dropping it also forgets that a sign-in succeeded.
    pub fn set_credentials(&self, credentials: Option<Credentials>) {
        let mut s = self.session();
        if credentials.is_none() {
            s.signed_in = false;
            s.digest = None;
        }
        s.credentials = credentials;
    }

    /// "Sign out" (R9): drops the sign-in held for the session.
    pub fn sign_out(&self) {
        let mut s = self.session();
        s.credentials = None;
        s.signed_in = false;
        s.digest = None;
        s.asked = None;
    }

    /// The reader said yes to signing in over plain HTTP (B3). The app
    /// saves the answer; this holds it for the client.
    pub fn allow_plain_http(&self) {
        self.session().plain_http_allowed = true;
    }

    /// The reader said yes to following links from this catalog into the
    /// home network (B4). Held until textweaver closes.
    pub fn allow_private_links(&self) {
        self.session().private_links_allowed = true;
    }

    /// The reader said yes to an `http` link from this `https` catalog
    /// (R4). Held until textweaver closes; no sign-in goes with it.
    pub fn allow_plain_links(&self) {
        self.session().plain_links_allowed = true;
    }

    /// True only after a sign-in succeeded in this session (R9).
    pub fn signed_in(&self) -> bool {
        self.session().signed_in
    }

    /// Fetches a page or a position sync answer, whole, within its kind's
    /// limit.
    pub fn get(&self, request: &Request) -> Result<Reply, Failure> {
        let (turn, address, reply) = self.exchange(request, Method::Get, None)?;
        self.whole(request, turn, address, reply)
    }

    /// Sends `body` with PUT (position sync's place) and reads the answer
    /// within its kind's limit.
    pub fn put(&self, request: &Request, body: &[u8]) -> Result<Reply, Failure> {
        let (turn, address, reply) = self.exchange(request, Method::Put, Some(body))?;
        self.whole(request, turn, address, reply)
    }

    /// Opens a book for download, from `resume` when given (R5). A size
    /// the server states over the limit is refused before any byte is
    /// read. A status that is not 200 or 206 is a failure.
    pub fn open(&self, request: &Request, resume: Option<&Resume>) -> Result<Download, Failure> {
        let mut request = request.clone();
        if let Some(r) = resume
            && r.from > 0
            && !r.validator.is_empty()
        {
            request = request
                .header("Range", format!("bytes={}-", r.from))
                .header("If-Range", r.validator.clone());
        }
        let (turn, address, reply) = self.exchange(&request, Method::Get, None)?;
        let fail = match reply.status {
            200 | 206 => None,
            404 | 410 => Some(Reason::NotThere),
            416 => Some(Reason::Other),
            500..=599 => Some(Reason::ServerFault),
            _ => Some(Reason::Other),
        };
        if let Some(reason) = fail {
            log::debug!("catalog {}: status {}", self.id, reply.status);
            return Err(reason.into());
        }
        let limit = request.kind.limit();
        let length = reply
            .first("content-length")
            .and_then(|v| v.trim().parse::<u64>().ok());
        let range = reply.first("content-range").and_then(parse_content_range);
        let from = resume.map_or(0, |r| r.from);
        let resumed = reply.status == 206 && range.is_some_and(|(start, _)| start == from);
        if reply.status == 206 && !resumed {
            // A range other than the one asked for: not used.
            return Err(Reason::Unreadable.into());
        }
        let total = if resumed {
            range.and_then(|(_, total)| total)
        } else {
            length
        };
        if total.is_some_and(|t| t > limit) || length.is_some_and(|l| l > limit) {
            return Err(Reason::TooLarge.into());
        }
        let validator = reply
            .first("etag")
            .filter(|e| !e.starts_with("W/") && e.len() <= 256)
            .or_else(|| reply.first("last-modified").filter(|v| v.len() <= 64))
            .map(str::to_string);
        Ok(Download {
            status: reply.status,
            content_type: reply.first("content-type").map(str::to_string),
            address,
            resumed,
            total,
            validator,
            limit: if resumed {
                limit.saturating_sub(from)
            } else {
                limit
            },
            body: reply.body,
            read: 0,
            cancel: request.cancel.clone(),
            _turn: turn,
        })
    }

    /// Reads a whole answer within its limit, and keeps the turn until it
    /// is read.
    fn whole(
        &self,
        request: &Request,
        turn: Turn,
        address: Address,
        mut reply: WireReply,
    ) -> Result<Reply, Failure> {
        let success = (200..300).contains(&reply.status);
        let limit = if success {
            request.kind.limit()
        } else {
            request.kind.limit().min(ERROR_BODY_LIMIT)
        };
        let length = reply
            .first("content-length")
            .and_then(|v| v.trim().parse::<u64>().ok());
        if success && length.is_some_and(|l| l > limit) {
            return Err(Reason::TooLarge.into());
        }
        let mut body = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            if request.stopped() {
                return Err(Failure::Stopped);
            }
            let n = reply.body.read(&mut buf)?;
            if n == 0 {
                break;
            }
            body.extend_from_slice(&buf[..n]);
            if body.len() as u64 > limit {
                if success {
                    return Err(Reason::TooLarge.into());
                }
                body.truncate(limit as usize);
                break;
            }
        }
        drop(turn);
        log::debug!("catalog {}: status {}", self.id, reply.status);
        let retry_after = if matches!(reply.status, 429 | 503) {
            reply
                .first("retry-after")
                .and_then(|v| v.trim().parse::<u64>().ok())
                .filter(|&s| s <= MAX_RETRY_AFTER)
        } else {
            None
        };
        Ok(Reply {
            status: reply.status,
            content_type: reply.first("content-type").map(str::to_string),
            address,
            body,
            retry_after,
        })
    }

    /// Sends the request, follows redirects, answers sign-in challenges,
    /// and returns the final answer with the turn still held.
    fn exchange(
        &self,
        request: &Request,
        method: Method,
        body: Option<&[u8]>,
    ) -> Result<(Turn, Address, WireReply), Failure> {
        let turn = self.gate.take(self.gap, request.cancel.as_ref())?;
        let result = self.exchange_in_turn(request, method, body);
        match result {
            Ok((address, reply)) => Ok((turn, address, reply)),
            Err(f) => {
                log::debug!("catalog {}: {}", self.id, failure_word(&f));
                Err(f)
            }
        }
    }

    fn exchange_in_turn(
        &self,
        request: &Request,
        method: Method,
        body: Option<&[u8]>,
    ) -> Result<(Address, WireReply), Failure> {
        let mut address = request.address.clone();
        let server_origin = self.server.origin();
        // An https catalog that leads to an http link (R4).
        if self.server.is_https() && !address.is_https() && !self.session().plain_links_allowed {
            return Err(Failure::PlainLinkNotAllowed);
        }
        let mut redirects = 0;
        let mut stale_retried = false;
        let mut challenges_answered = 0;
        let mut first = true;
        loop {
            if request.stopped() {
                return Err(Failure::Stopped);
            }
            if !first {
                self.pause(request)?;
            }
            first = false;
            let own = address.origin() == server_origin;
            let (authorization, sent_secret) = self.sign_in_for(request, &address, method, own)?;
            let mut headers: Vec<(&'static str, String)> = Vec::new();
            for (name, value) in &request.headers {
                match value {
                    Value::Plain(v) => headers.push((name, v.clone())),
                    // A secret header goes only to the server's own
                    // origin.
                    Value::Secret(s) if own => headers.push((name, s.expose().to_string())),
                    Value::Secret(_) => {}
                }
            }
            let sent_password = authorization.is_some();
            if let Some(a) = &authorization {
                headers.push(("Authorization", a.expose().to_string()));
            }
            let private_allowed = {
                let s = self.session();
                own || s.home || s.private_links_allowed
            };
            let wire = Wire {
                method,
                address: &address,
                headers,
                body,
                connect: request.kind.connect(),
                total: request.kind.total(),
                idle: self.hooks.idle(request.kind.idle()),
                roots: if own { self.roots.clone() } else { None },
                private_allowed,
                hooks: &self.hooks,
            };
            let reply = match net::send(wire) {
                Ok(r) => r,
                Err(WireError::Private(host)) => return Err(Failure::PrivateAddress { host }),
                Err(WireError::Failed(r)) => return Err(r.into()),
            };
            if own && reply.saw_private {
                self.session().home = true;
            }
            match reply.status {
                301 | 302 | 303 | 307 | 308 => {
                    let Some(location) = reply.first("location").map(str::to_string) else {
                        return Ok((address, reply));
                    };
                    redirects += 1;
                    if redirects > MAX_REDIRECTS {
                        return Err(Reason::Redirects.into());
                    }
                    if method != Method::Get && !matches!(reply.status, 307 | 308) {
                        // A place sent is never turned into a GET.
                        return Err(Reason::Other.into());
                    }
                    address = redirect_target(&address, &location)?;
                }
                401 => {
                    let challenges =
                        auth::parse_challenges(reply.all("www-authenticate").collect::<Vec<_>>());
                    let content_type = reply
                        .first("content-type")
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if content_type.contains("opds-authentication")
                        || content_type.contains("vnd.opds.authentication")
                        || auth::is_library_sign_in(&challenges)
                    {
                        return Err(Failure::LibrarySignIn);
                    }
                    if !own {
                        return Err(Failure::OtherHostSignIn);
                    }
                    let choice = auth::choose(&challenges, address.is_https());
                    if sent_password || sent_secret {
                        // A stale Digest nonce: the password was right;
                        // tried once more with the new nonce.
                        if let Choice::Digest(d) = &choice
                            && d.stale
                            && sent_password
                            && !stale_retried
                        {
                            stale_retried = true;
                            self.session().digest = Some((d.clone(), 0));
                            continue;
                        }
                        let mut s = self.session();
                        s.signed_in = false;
                        s.digest = None;
                        return Err(Failure::SignInRefused);
                    }
                    challenges_answered += 1;
                    if challenges_answered > 1 {
                        return Err(Failure::SignInRefused);
                    }
                    let kind = match choice {
                        Choice::Basic => SignInKind::Basic,
                        Choice::Digest(d) => {
                            self.session().digest = Some((d, 0));
                            SignInKind::Digest
                        }
                        Choice::DigestUnsupported => return Err(Failure::DigestUnsupported),
                        Choice::Nothing => return Err(Failure::SignInUnsupported),
                    };
                    let mut s = self.session();
                    s.asked = Some(kind);
                    if s.credentials.is_none() {
                        return Err(Failure::SignInNeeded(kind));
                    }
                    if !address.is_https() && !s.plain_http_allowed {
                        return Err(Failure::PlainHttpNotAllowed);
                    }
                }
                _ => {
                    let encoding = reply
                        .first("content-encoding")
                        .map(|e| e.trim().to_ascii_lowercase());
                    if encoding.is_some_and(|e| !e.is_empty() && e != "identity") {
                        // Asked for none; a compressed answer cannot be
                        // read within the byte limit.
                        return Err(Reason::Unreadable.into());
                    }
                    if own && (sent_password || sent_secret) && reply.status < 400 {
                        self.session().signed_in = true;
                    }
                    return Ok((address, reply));
                }
            }
        }
    }

    /// The `Authorization` to send to `address`, if any, and whether a
    /// secret (a secret header, a secret address) goes with the request.
    /// Refuses a password, key or secret address over plain HTTP without
    /// the reader's yes.
    fn sign_in_for(
        &self,
        request: &Request,
        address: &Address,
        method: Method,
        own: bool,
    ) -> Result<(Option<Secret>, bool), Failure> {
        if !own {
            return Ok((None, false));
        }
        let mut s = self.session();
        let secret = request.has_secret_header() || address.is_secret();
        let wants = match s.credentials {
            None => None,
            Some(_) if s.asked.is_some() => s.asked,
            Some(_) if self.basic_first => Some(SignInKind::Basic),
            Some(_) => None,
        };
        if (secret || wants.is_some()) && !address.is_https() && !s.plain_http_allowed {
            return Err(Failure::PlainHttpNotAllowed);
        }
        let Some(kind) = wants else {
            return Ok((None, secret));
        };
        let Some(credentials) = s.credentials.clone() else {
            return Ok((None, secret));
        };
        let header = match kind {
            SignInKind::Basic => auth::basic_header(&credentials),
            SignInKind::Digest => {
                let Some((challenge, nc)) = s.digest.as_mut() else {
                    return Ok((None, secret));
                };
                *nc += 1;
                let cnonce = auth::client_nonce().ok_or(Failure::from(Reason::Other))?;
                auth::digest_header(
                    &credentials,
                    challenge,
                    method.as_str(),
                    address.path_and_query(),
                    *nc,
                    &cnonce,
                )
            }
        };
        Ok((Some(header), secret))
    }

    /// The gap between two requests within one call (a redirect, an
    /// answered challenge), checking the cancel flag.
    fn pause(&self, request: &Request) -> Result<(), Failure> {
        let end = Instant::now() + self.gap;
        while Instant::now() < end {
            if request.stopped() {
                return Err(Failure::Stopped);
            }
            std::thread::sleep(
                end.saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(50)),
            );
        }
        Ok(())
    }

    /// A test client: test host names, and hosts treated as public.
    #[cfg(test)]
    fn with_hooks(
        mut self,
        hosts: Vec<(String, std::net::SocketAddr)>,
        public: &[&str],
        idle: Option<Duration>,
    ) -> Client {
        self.hooks.hosts = hosts;
        self.hooks.public = public.iter().map(|s| s.to_string()).collect();
        self.hooks.idle = idle;
        self
    }
}

/// A word for the log about a failure: its kind, never its details.
fn failure_word(f: &Failure) -> &'static str {
    match f {
        Failure::Failed(r) => r.message_id(),
        Failure::AddressRefused => "address refused",
        Failure::Stopped => "stopped",
        Failure::SignInNeeded(_) => "sign-in needed",
        Failure::SignInRefused => "sign-in refused",
        Failure::PlainHttpNotAllowed => "plain http not allowed",
        Failure::PlainLinkNotAllowed => "plain link not allowed",
        Failure::RedirectToPlain => "redirect to plain http refused",
        Failure::PrivateAddress { .. } => "private address refused",
        Failure::OtherHostSignIn => "another host asks for a sign-in",
        Failure::LibrarySignIn => "library sign-in",
        Failure::DigestUnsupported => "digest form unsupported",
        Failure::SignInUnsupported => "sign-in unsupported",
    }
}

/// Where a redirect leads: its `Location` joined to the address it came
/// from, only `http` or `https`, and never from `https` to `http` (B2).
fn redirect_target(from: &Address, location: &str) -> Result<Address, Failure> {
    let next = from.join(location).map_err(|_| Failure::AddressRefused)?;
    if from.is_https() && !next.is_https() {
        return Err(Failure::RedirectToPlain);
    }
    Ok(next)
}

/// `bytes START-END/TOTAL` (TOTAL may be `*`): the start and the total.
fn parse_content_range(value: &str) -> Option<(u64, Option<u64>)> {
    let rest = value.trim().strip_prefix("bytes")?.trim_start();
    let (range, total) = rest.split_once('/')?;
    let (start, _end) = range.split_once('-')?;
    let start = start.trim().parse().ok()?;
    let total = match total.trim() {
        "*" => None,
        t => Some(t.parse().ok()?),
    };
    Some((start, total))
}
