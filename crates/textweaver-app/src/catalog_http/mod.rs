//! The HTTP client for book catalogs and position sync (beta 7, Part B
//! of the catalogs spec, with R1, R2 and R4).
//!
//! One [`Client`] per saved server address (its catalog, or its position
//! sync). It fetches only what it is asked for, one address at a time:
//! there is no way to hand it a list of links, so it can never run ahead
//! of the reader (B6). The only repeats within one call are following a
//! redirect, answering one challenge, and one retry on a stale Digest
//! nonce.
//!
//! - **Addresses:** only `http` and `https` ([`Address`]), read and joined
//!   by the `url` crate as the catalog crate reads them; a user name or
//!   password inside an address is refused, and so is a backslash.
//! - **Redirects** are followed by the client, not the library: at most
//!   five, never from `https` to `http`. On a hop to another origin only
//!   `Accept`, `Range` and `If-Range` go with it: no sign-in, no secret
//!   header, nothing else; once a chain has left the server's origin, a
//!   hop back to it does not regain them. A PUT (a place sent) follows a
//!   307 or 308 only within the server's own origin, and is never turned
//!   into a GET.
//! - **The home network (B4, R4)** is decided for each request, by the
//!   host it goes to and the addresses that host resolves to, before any
//!   socket opens. A request may reach a private address with no
//!   question only when the saved server is a home server
//!   ([`ServerConfig::home`]: its address as written is a home address or
//!   `localhost`, or the reader said yes for it) and the request goes to
//!   its own origin (scheme, host and port) without having left it. Any
//!   other request that reaches a private network, by its host or by
//!   what the host resolves to, is [`Failure::PrivateAddress`], which
//!   says whether it was the server's own request. The server's own
//!   (not a home server) waits for "Is this server on your own
//!   network?" ([`Client::allow_home_server`]); any other (another port,
//!   a link or redirect from a public catalog, or from a home catalog to
//!   another home address) waits for "Follow a link into your own
//!   network?" ([`Client::allow_private_links`]). The two answers are
//!   separate: neither covers the other's requests. Nothing is learned
//!   from a lookup, and an answer that changes between two requests is
//!   checked again each time.
//! - **Sign-in** (B2, R4): nothing is sent until the server asks (or,
//!   for the position sync server's `sync_basic`, when the entry says
//!   so), and only to the server's own origin. Over HTTPS Basic is
//!   preferred, over plain HTTP Digest; any password over plain HTTP
//!   needs the reader's yes first ([`Failure::PlainHttpNotAllowed`]). A
//!   server that used Digest over plain HTTP and now asks for Basic is
//!   [`Failure::WeakerSignIn`]. A 401 after the password was sent is
//!   [`Failure::SignInRefused`] and stops: no retry loop.
//! - **Keys** (R2): a key in the server's address, or a secret header
//!   such as position sync's, goes over plain HTTP only after the
//!   reader's yes (B3), whatever the request's origin; a secret header
//!   goes only to the server's own origin, and an address that holds the
//!   key goes only to the server's own host and port (or the same host
//!   on the other scheme's own port): anything else is
//!   [`Failure::KeyElsewhere`], and nothing is sent. The key is the part
//!   the app marks ([`ServerConfig::key`]); unmarked, every path segment
//!   and query value of 8 characters or more in a secret address counts.
//! - **Limits:** 8 MiB for a page, 64 KiB for a sync answer, the size the
//!   caller gives for a book; 15 seconds to connect and 30 for a page;
//!   2 and 5, or 5 and 10, for position sync; for a book an idle timer
//!   of 120 seconds and at least 16 KiB in each 120 seconds, with no
//!   total limit, and 30 seconds for any answer's head; at most one
//!   request at a time to one server and at least its `gap_ms` between
//!   two ([`Gate`]). The cancel flag is looked at at least once a second
//!   during every wait for input, the TLS handshake's included. Three
//!   waits are not cut short by it: the name lookup and the TCP connect
//!   (each at most the connect time, 15 seconds for a page or a book),
//!   and a write that cannot go out (at most the idle time); the
//!   requests' writes are small, so this last is rare.
//! - **Secrets** ([`Secret`], [`Credentials`]) live in memory for the
//!   call, have no readable debug form, and are never put into an error
//!   or a log line; no debug form shows a user name or a header value.
//!   The client logs a server id and a status, never an address. Every
//!   failure is one of textweaver's own fixed reasons ([`Reason`]), never
//!   the library's words.
//! - **A certificate file** (B5) is trusted for its own server only, and
//!   for that server the public authorities are no longer trusted; the
//!   host name is still checked. Other hosts keep the bundled roots.
//!
//! The User-Agent is the project's one neutral constant,
//! [`textweaver_components::USER_AGENT`]: nothing about the reader or
//! the computer.

mod address;
mod auth;
mod failure;
mod net;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub use address::{
    Address, AddressError, Origin, home_as_written, is_private_host, is_private_ip, is_unusable_ip,
};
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

/// A book's least rate: at least this many bytes in each window.
const BOOK_LEAST_BYTES: u64 = 16 * 1024;

/// The window of a book's least rate.
const BOOK_RATE_WINDOW: Duration = Duration::from_secs(120);

/// The shortest part of a secret address taken for a possible key when
/// the caller has not marked the key ([`ServerConfig::key`]); when no
/// part is this long, the address's own secret mark is used instead.
const MIN_KEY_CHARS: usize = 8;

/// Header names that carry a sign-in or a user: they go in only with
/// [`Request::secret_header`], never [`Request::header`].
const CREDENTIAL_HEADERS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "cookie",
    "x-auth-user",
    "x-auth-key",
];

/// Header names that may go with a request to another origin.
const OTHER_ORIGIN_HEADERS: &[&str] = &["accept", "range", "if-range"];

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
    /// seconds without progress and at least 16 KiB in each 120 seconds;
    /// no total limit, so a large book is not cut off (R4).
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
#[derive(Clone)]
pub struct Request {
    address: Address,
    kind: Kind,
    headers: Vec<(&'static str, Value)>,
    cancel: Option<Cancel>,
}

impl std::fmt::Debug for Request {
    /// The address's host, the kind and the header names: never a
    /// header's value (a user name, a key).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(n, _)| *n).collect();
        f.debug_struct("Request")
            .field("address", &self.address)
            .field("kind", &self.kind)
            .field("headers", &names)
            .finish()
    }
}

/// A header's value, plain or secret.
#[derive(Clone)]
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
    /// [`Request::secret_header`].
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

    /// Adds a header. A value with a line break is dropped, and so is a
    /// header that carries a sign-in or a user (`Authorization`,
    /// `Cookie`, `x-auth-user`, `x-auth-key`): those go in only with
    /// [`Request::secret_header`].
    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Request {
        let value = value.into();
        let credential = CREDENTIAL_HEADERS
            .iter()
            .any(|c| c.eq_ignore_ascii_case(name));
        if !credential && !value.contains(['\r', '\n']) {
            self.headers.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
            self.headers.push((name, Value::Plain(value)));
        }
        self
    }

    /// Adds a header whose value is a secret or names the reader
    /// (position sync's user name and key). It goes only to the server's
    /// own origin, and over plain HTTP only after the reader's yes.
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

    /// The failure an error while reading means: stopped, if the reader
    /// stopped it.
    fn read_failure(&self, reason: Reason) -> Failure {
        if self.stopped() {
            Failure::Stopped
        } else {
            reason.into()
        }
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

/// A book's least rate: at least [`BOOK_LEAST_BYTES`] in each window, so
/// a server that sends a byte now and then cannot hold the download and
/// the server's turn for ever.
#[derive(Debug)]
struct Rate {
    window: Duration,
    since: Instant,
    bytes: u64,
}

impl Rate {
    fn new(window: Duration) -> Rate {
        Rate {
            window,
            since: Instant::now(),
            bytes: 0,
        }
    }

    /// Counts `n` bytes; false when a whole window passed with too few.
    fn count(&mut self, n: usize) -> bool {
        self.bytes += n as u64;
        if self.since.elapsed() >= self.window {
            if self.bytes < BOOK_LEAST_BYTES {
                return false;
            }
            self.since = Instant::now();
            self.bytes = 0;
        }
        true
    }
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
    rate: Rate,
    request: Request,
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
    /// is [`Reason::TooLarge`], nothing for the idle time or too little
    /// for the least rate is [`Reason::Stalled`], the cancel flag is
    /// [`Failure::Stopped`], within about a second of being set.
    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize, Failure> {
        if self.request.stopped() {
            return Err(Failure::Stopped);
        }
        let n = self
            .body
            .read(buf)
            .map_err(|r| self.request.read_failure(r))?;
        self.read += n as u64;
        if self.read > self.limit {
            return Err(Reason::TooLarge.into());
        }
        if n > 0 && !self.rate.count(n) {
            return Err(Reason::Stalled.into());
        }
        Ok(n)
    }

    /// Bytes read so far in this answer.
    pub fn bytes_read(&self) -> u64 {
        self.read
    }
}

/// One server's turn: at most one request at a time, and at least its
/// gap between two (B1).
///
/// The catalog client and the position sync client of one server share
/// the turn and the gap only when the app builds both with
/// [`Client::with_gate`] and one gate; [`Client::new`] makes a gate of
/// its own.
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
    /// The server is on the home network (B4): true when the address as
    /// the reader wrote it is a private address or `localhost`
    /// ([`home_as_written`], which [`ServerConfig::new`] uses), or after
    /// the reader's yes to the home-network question for this server
    /// ([`Client::allow_home_server`] holds it for a running client).
    /// The app saves it. Only with it set may the server's own origin
    /// (scheme, host and port) be reached on a private address without a
    /// question; another port or another home host still asks. Without
    /// it, any private address is [`Failure::PrivateAddress`], even one
    /// the server's own name resolves to.
    pub home: bool,
    /// The key inside [`ServerConfig::address`], when the app knows
    /// which part of it is the key (a path segment or a query value, as
    /// written). Without it, every path segment and query value of a
    /// secret address 8 characters or longer is treated as a key, so the
    /// key's checks fail closed.
    pub key: Option<Secret>,
    /// The sign-in, when one is held.
    pub credentials: Option<Credentials>,
    /// The reader said yes to signing in over plain HTTP (B3): for the
    /// catalog `plain_http_allowed`, for position sync
    /// `sync_plain_http_allowed`.
    pub plain_http_allowed: bool,
    /// The server signed in with Digest before ([`Client::digest_used`]):
    /// over plain HTTP a later request for Basic is
    /// [`Failure::WeakerSignIn`], not answered. It protects across runs
    /// only once the app saves it in the server's entry and gives it
    /// back here; the app also lets the reader clear it when a server
    /// really changes, or that server stays refused.
    pub digest_used: bool,
    /// Send Basic with the first request, without waiting to be asked:
    /// position sync's `sync_basic`, off by default.
    pub basic_first: bool,
    /// A certificate file whose certificates are the only roots for this
    /// server's own origin (B5, R4). Empty: the bundled roots. The app
    /// sets it only from the reader's own choice, never from a server or
    /// an imported file (R3).
    pub ca_file: Option<PathBuf>,
    /// The least time between two requests (`gap_ms`).
    pub gap: Duration,
}

impl ServerConfig {
    /// A server at `address` with no sign-in, the default gap of 250
    /// milliseconds, and the bundled roots; on the home network only when
    /// its address as written says so ([`home_as_written`]).
    pub fn new(id: impl Into<String>, address: Address) -> ServerConfig {
        ServerConfig {
            id: id.into(),
            home: home_as_written(&address),
            key: None,
            address,
            credentials: None,
            plain_http_allowed: false,
            digest_used: false,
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
    /// The server is on the home network ([`ServerConfig::home`], or
    /// [`Client::allow_home_server`]): its own origin only.
    home: bool,
    /// The reader said yes to following links from this catalog into the
    /// home network (B4); held until textweaver closes. Never covers the
    /// server's own requests.
    private_links_allowed: bool,
    /// The reader said yes to an `http` link from this `https` catalog
    /// (R4); held until textweaver closes.
    plain_links_allowed: bool,
    /// The server asked for this sign-in once; from then on it is sent
    /// with the first request (B2).
    asked: Option<SignInKind>,
    /// The last Digest challenge and the nonce count used with it.
    digest: Option<(DigestChallenge, u32)>,
    /// The server signed in with Digest, now or before.
    digest_used: bool,
    /// A sign-in succeeded in this session (R9).
    signed_in: bool,
}

/// The HTTP client of one saved server address.
#[derive(Debug)]
pub struct Client {
    id: String,
    server: Address,
    /// The key or possible keys in the server's address (R2), decoded and
    /// lower-cased; empty when there is none to look for.
    keys: Vec<Secret>,
    basic_first: bool,
    gap: Duration,
    roots: Option<Roots>,
    gate: Arc<Gate>,
    session: Mutex<Session>,
    hooks: Hooks,
}

/// Seconds a `Retry-After` may ask for and still be read.
const MAX_RETRY_AFTER: u64 = 24 * 60 * 60;

/// The authorization sent with one request, and which kind it was.
type SentSignIn = Option<(Secret, SignInKind)>;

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
        let keys: Vec<Secret> = match &config.key {
            // The part the app marked as the key.
            Some(k) if !k.expose().is_empty() => vec![Secret::new(normal_text(k.expose()))],
            // Not known: every long enough part of a secret address.
            _ if config.address.is_secret() => config
                .address
                .key_candidates()
                .iter()
                .map(|p| normal_text(p))
                .filter(|p| p.chars().count() >= MIN_KEY_CHARS)
                .map(Secret::new)
                .collect(),
            _ => Vec::new(),
        };
        Ok(Client {
            id: config.id,
            keys,
            basic_first: config.basic_first,
            gap: config.gap,
            roots,
            gate,
            session: Mutex::new(Session {
                credentials: config.credentials,
                plain_http_allowed: config.plain_http_allowed,
                home: config.home,
                digest_used: config.digest_used,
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

    /// The reader said yes to "Follow a link into your own network?" for
    /// this catalog (B4, R12): the answer to [`Failure::PrivateAddress`]
    /// with `own_server` false. Held until textweaver closes. It never
    /// lets the server's own requests reach a private address, and it is
    /// never the answer when `own_server` is true.
    pub fn allow_private_links(&self) {
        self.session().private_links_allowed = true;
    }

    /// The reader said yes to "Is this server on your own network?": the
    /// answer to [`Failure::PrivateAddress`] with `own_server` true. From
    /// now on the server's own origin may be on a private address; the
    /// app also saves [`ServerConfig::home`]. It never allows links or
    /// redirects anywhere else, and it is never the answer when
    /// `own_server` is false.
    pub fn allow_home_server(&self) {
        self.session().home = true;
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

    /// True once the server has signed in with Digest: the app saves it
    /// in the server's entry and gives it back in
    /// [`ServerConfig::digest_used`].
    pub fn digest_used(&self) -> bool {
        self.session().digest_used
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
    /// read. A status that is not 200 or 206 is a failure, and so is a
    /// 206 whose range is not the rest of the file from where it broke.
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
        let resumed = reply.status == 206 && range.is_some_and(|r| r.start == from);
        if reply.status == 206 {
            // Only the rest of the file, from where it broke, is used.
            let whole_rest = range.is_some_and(|r| {
                r.start == from
                    && r.end >= r.start
                    && r.total.is_none_or(|t| r.end + 1 == t)
                    && length.is_none_or(|l| l == r.end - r.start + 1)
            });
            if !whole_rest {
                return Err(Reason::Unreadable.into());
            }
        }
        let total = if resumed {
            range.and_then(|r| r.total)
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
            rate: Rate::new(self.hooks.rate_window(BOOK_RATE_WINDOW)),
            request,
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
        let mut rate = matches!(request.kind, Kind::Book { .. })
            .then(|| Rate::new(self.hooks.rate_window(BOOK_RATE_WINDOW)));
        let mut body = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            if request.stopped() {
                return Err(Failure::Stopped);
            }
            let n = reply
                .body
                .read(&mut buf)
                .map_err(|r| request.read_failure(r))?;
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
            if rate.as_mut().is_some_and(|r| !r.count(n)) {
                return Err(Reason::Stalled.into());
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

    /// True when `address` holds the server's key: its text, decoded,
    /// in any letter case, holds the key or any possible key; or, when
    /// there is none to look for, the address is marked secret.
    fn carries_key(&self, address: &Address) -> bool {
        if self.keys.is_empty() {
            return address.is_secret();
        }
        let text = normal_text(&address.expose());
        self.keys.iter().any(|k| text.contains(k.expose()))
    }

    /// True when an address that holds the key may be requested at all:
    /// the server's own host, on its own port, or on the other scheme's
    /// own port when the server is on its scheme's own port (the same
    /// server over `http` and `https`).
    fn key_may_go(&self, address: &Address) -> bool {
        let s = &self.server;
        let own_port = |a: &Address| a.port() == if a.is_https() { 443 } else { 80 };
        address.host() == s.host()
            && (address.port() == s.port()
                || (address.is_https() != s.is_https() && own_port(address) && own_port(s)))
    }

    /// Refuses an address that holds the key where it may not go, or
    /// over plain HTTP without the reader's yes (R2, B3).
    fn check_key(&self, address: &Address) -> Result<bool, Failure> {
        if !self.carries_key(address) {
            return Ok(false);
        }
        if !self.key_may_go(address) {
            return Err(Failure::KeyElsewhere);
        }
        if !address.is_https() && !self.session().plain_http_allowed {
            return Err(Failure::PlainHttpNotAllowed);
        }
        Ok(true)
    }

    fn exchange_in_turn(
        &self,
        request: &Request,
        method: Method,
        body: Option<&[u8]>,
    ) -> Result<(Address, WireReply), Failure> {
        let mut address = request.address.clone();
        let server_origin = self.server.origin();
        // Once a chain is anywhere but the server's own origin, the rest
        // of it carries no sign-in, no secret header and no home
        // exemption, even back at that origin.
        let mut left_origin = false;
        // The key's own question first (B3), so a link that holds it is
        // never asked about as a plain download only.
        self.check_key(&address)?;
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
            left_origin |= address.origin() != server_origin;
            let own = !left_origin;
            let carries_key = self.check_key(&address)?;
            let (authorization, sent_header) = self.sign_in_for(request, &address, method, own)?;
            let mut headers: Vec<(&'static str, String)> = Vec::new();
            for (name, value) in &request.headers {
                let passes = own
                    || OTHER_ORIGIN_HEADERS
                        .iter()
                        .any(|h| h.eq_ignore_ascii_case(name));
                match value {
                    Value::Plain(v) if passes => headers.push((name, v.clone())),
                    // A secret header goes only to the server's own
                    // origin.
                    Value::Secret(s) if own => headers.push((name, s.expose().to_string())),
                    _ => {}
                }
            }
            let sent_kind = authorization.as_ref().map(|(_, k)| *k);
            if let Some((a, _)) = &authorization {
                headers.push(("Authorization", a.expose().to_string()));
            }
            let sent_secret = sent_header || carries_key;
            // B4: the home network only for a home server's own origin,
            // reached without leaving it, or after the reader's yes for
            // this catalog's links.
            // The two answers stay apart: the server's yes covers only its
            // own requests, the links' yes only the others.
            let private_allowed = {
                let s = self.session();
                if own { s.home } else { s.private_links_allowed }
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
                cancel: request.cancel.clone(),
                hooks: &self.hooks,
            };
            let reply = match net::send(wire) {
                Ok(r) => r,
                Err(WireError::Private(host)) => {
                    return Err(Failure::PrivateAddress {
                        host,
                        own_server: own,
                    });
                }
                Err(WireError::Failed(r)) => return Err(request.read_failure(r)),
            };
            match reply.status {
                301 | 302 | 303 | 307 | 308 => {
                    let Some(location) = reply.first("location").map(str::to_string) else {
                        return Ok((address, reply));
                    };
                    redirects += 1;
                    if redirects > MAX_REDIRECTS {
                        return Err(Reason::Redirects.into());
                    }
                    let next = redirect_target(&address, &location)?;
                    if method != Method::Get
                        && (!matches!(reply.status, 307 | 308) || next.origin() != server_origin)
                    {
                        // A place sent is never turned into a GET, and
                        // never sent on to another origin.
                        return Err(Reason::Other.into());
                    }
                    address = next;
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
                    if sent_kind.is_some() || sent_secret {
                        // A stale Digest nonce after a Digest answer: the
                        // password was right; tried once more with the
                        // new nonce.
                        if let Choice::Digest(d) = &choice
                            && d.stale
                            && sent_kind == Some(SignInKind::Digest)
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
                    let kind = match &choice {
                        Choice::Basic => SignInKind::Basic,
                        Choice::Digest(_) => SignInKind::Digest,
                        Choice::DigestUnsupported => return Err(Failure::DigestUnsupported),
                        Choice::Nothing => return Err(Failure::SignInUnsupported),
                    };
                    let mut s = self.session();
                    if kind == SignInKind::Basic && !address.is_https() && s.digest_used {
                        return Err(Failure::WeakerSignIn);
                    }
                    if let Choice::Digest(d) = choice {
                        s.digest = Some((d, 0));
                    }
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
                    if own && (sent_kind.is_some() || sent_secret) && reply.status < 400 {
                        let mut s = self.session();
                        s.signed_in = true;
                        if sent_kind == Some(SignInKind::Digest) {
                            s.digest_used = true;
                        }
                    }
                    return Ok((address, reply));
                }
            }
        }
    }

    /// The `Authorization` to send to `address`, if any, with its kind,
    /// and whether a secret header goes with the request. Refuses a
    /// password or secret header over plain HTTP without the reader's
    /// yes.
    fn sign_in_for(
        &self,
        request: &Request,
        address: &Address,
        method: Method,
        own: bool,
    ) -> Result<(SentSignIn, bool), Failure> {
        if !own {
            return Ok((None, false));
        }
        let mut s = self.session();
        let secret = request.has_secret_header();
        let wants = match s.credentials {
            None => None,
            Some(_) if s.asked.is_some() => s.asked,
            Some(_) if self.basic_first => Some(SignInKind::Basic),
            Some(_) => None,
        };
        if (secret || wants.is_some()) && !address.is_https() && !s.plain_http_allowed {
            return Err(Failure::PlainHttpNotAllowed);
        }
        if wants == Some(SignInKind::Basic) && !address.is_https() && s.digest_used {
            return Err(Failure::WeakerSignIn);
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
        Ok((Some((header, kind)), secret))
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

    /// A test client: test host names, hosts treated as public, and a
    /// shorter idle time.
    #[cfg(test)]
    pub(crate) fn with_hooks(
        mut self,
        hosts: Vec<(String, std::net::SocketAddr)>,
        public: &[&str],
        idle: Option<Duration>,
    ) -> Client {
        self.hooks.hosts = hosts;
        self.hooks.public = Arc::new(Mutex::new(public.iter().map(|s| s.to_string()).collect()));
        self.hooks.idle = idle;
        self
    }

    /// The test hosts treated as public, to change between two calls.
    #[cfg(test)]
    fn public_hosts(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.hooks.public)
    }

    /// A shorter window for a book's least rate, in tests.
    #[cfg(test)]
    fn with_rate_window(mut self, window: Duration) -> Client {
        self.hooks.rate_window = Some(window);
        self
    }

    /// A shorter limit for an answer's head, in tests.
    #[cfg(test)]
    fn with_head_limit(mut self, limit: Duration) -> Client {
        self.hooks.head = Some(limit);
        self
    }
}

/// Text as a key is looked for in it: percent escapes decoded up to
/// three times, lower-cased. A key encoded four times, or in base64, is
/// not found; that is accepted, since only the server holds the key, so
/// this guards against a catalog's own mistakes, not an attacker.
fn normal_text(text: &str) -> String {
    let mut out = text.to_owned();
    for _ in 0..3 {
        let decoded = percent_encoding::percent_decode_str(&out)
            .decode_utf8_lossy()
            .into_owned();
        if decoded == out {
            break;
        }
        out = decoded;
    }
    out.to_lowercase()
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
        Failure::KeyElsewhere => "key refused for another address",
        Failure::WeakerSignIn => "basic refused after digest",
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

/// A `Content-Range`: its first and last byte, and the whole size when
/// given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ContentRange {
    start: u64,
    end: u64,
    total: Option<u64>,
}

/// `bytes START-END/TOTAL` (TOTAL may be `*`).
fn parse_content_range(value: &str) -> Option<ContentRange> {
    let rest = value.trim().strip_prefix("bytes")?.trim_start();
    let (range, total) = rest.split_once('/')?;
    let (start, end) = range.split_once('-')?;
    let start = start.trim().parse().ok()?;
    let end = end.trim().parse().ok()?;
    let total = match total.trim() {
        "*" => None,
        t => Some(t.parse().ok()?),
    };
    Some(ContentRange { start, end, total })
}
