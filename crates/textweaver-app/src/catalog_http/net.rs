//! The one file of the catalog client that touches the HTTP library
//! (ureq, through `textweaver-components`), set up for catalogs in its
//! own way (R4), never with the defaults the rest of textweaver uses:
//!
//! - no proxy, whatever the environment says;
//! - no redirect followed by the library: the client follows them;
//! - every status is an answer, so a 401 and its challenge can be read;
//! - no compression asked for (the library's gzip is not built in), so
//!   the byte limit is on the bytes as they are;
//! - every address a host name resolves to is checked against the
//!   private ranges before a socket opens ([`CheckedResolver`]);
//! - an idle timer of textweaver's own ([`IdleConnector`]), since the
//!   library's body timeout is a total;
//! - a server's certificate file as the only roots for its own origin;
//! - nothing pooled between requests.
//!
//! The library's own words never leave this file: every error becomes a
//! [`Reason`].

use std::io::{self, Read};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use textweaver_components::ureq;
use ureq::Agent;
use ureq::config::Config;
use ureq::tls::{Certificate, PemItem, RootCerts, TlsConfig};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::time::Duration as WireDuration;
use ureq::unversioned::transport::{
    Buffers, ConnectionDetails, Connector, DefaultConnector, NextTimeout, Transport,
};

pub(super) use ureq::http::Uri;

use super::address::{Address, is_private_host, is_private_ip};
use super::failure::Reason;

/// The largest certificate file read.
const MAX_CA_FILE: u64 = 1024 * 1024;

/// A server's own root certificates, from its certificate file.
#[derive(Clone)]
pub(super) struct Roots(Arc<Vec<Certificate<'static>>>);

impl std::fmt::Debug for Roots {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Roots({} certificates)", self.0.len())
    }
}

/// Reads a certificate file: PEM (one or more certificates) or one DER
/// certificate. A file that cannot be read or holds none is a
/// certificate that cannot be trusted.
pub(super) fn load_roots(path: &Path) -> Result<Roots, Reason> {
    let file = std::fs::File::open(path).map_err(|_| Reason::CertificateUnknown)?;
    let mut bytes = Vec::new();
    file.take(MAX_CA_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Reason::CertificateUnknown)?;
    if bytes.len() as u64 > MAX_CA_FILE {
        return Err(Reason::CertificateUnknown);
    }
    let mut certs = Vec::new();
    if bytes.windows(10).any(|w| w == b"-----BEGIN") {
        for item in ureq::tls::parse_pem(&bytes) {
            if let Ok(PemItem::Certificate(c)) = item {
                certs.push(c.to_owned());
            }
        }
    } else if !bytes.is_empty() {
        certs.push(Certificate::from_der(&bytes).to_owned());
    }
    if certs.is_empty() {
        return Err(Reason::CertificateUnknown);
    }
    Ok(Roots(Arc::new(certs)))
}

/// Test-only ways to reach a stand-in server: a host name mapped to a
/// loopback address, and host names treated as on the public internet.
/// Empty outside tests.
#[derive(Clone, Debug, Default)]
pub(super) struct Hooks {
    #[cfg(test)]
    pub hosts: Vec<(String, SocketAddr)>,
    #[cfg(test)]
    pub public: Vec<String>,
    /// A shorter idle time, so a test of a stall takes a moment.
    #[cfg(test)]
    pub idle: Option<Duration>,
}

impl Hooks {
    /// The idle time to use.
    pub fn idle(&self, normal: Duration) -> Duration {
        #[cfg(test)]
        {
            if let Some(i) = self.idle {
                return i;
            }
        }
        normal
    }

    fn lookup(&self, _host: &str) -> Option<SocketAddr> {
        #[cfg(test)]
        {
            if let Some((_, a)) = self.hosts.iter().find(|(h, _)| h == _host) {
                return Some(*a);
            }
        }
        None
    }

    fn is_public(&self, _host: &str) -> bool {
        #[cfg(test)]
        {
            if self.public.iter().any(|h| h == _host) {
                return true;
            }
        }
        false
    }
}

/// The methods the client sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Method {
    Get,
    Put,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Put => "PUT",
        }
    }
}

/// One request on the wire, after the client has decided everything.
pub(super) struct Wire<'a> {
    pub method: Method,
    pub address: &'a Address,
    /// Header names and values. Values may hold a secret; they are
    /// never logged.
    pub headers: Vec<(&'static str, String)>,
    pub body: Option<&'a [u8]>,
    pub connect: Duration,
    /// The whole request, body included; `None` for a book, which has
    /// only the idle timer.
    pub total: Option<Duration>,
    pub idle: Duration,
    /// The server's own roots, only for its own origin.
    pub roots: Option<Roots>,
    pub private_allowed: bool,
    pub hooks: &'a Hooks,
}

/// What came back: the status, the headers the client reads, and the
/// body as a reader.
pub(super) struct WireReply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: WireBody,
    /// The addresses the host resolved to included a private one.
    pub saw_private: bool,
}

impl WireReply {
    /// Every value of a header, by lower-case name.
    pub fn all(&self, name: &str) -> impl Iterator<Item = &str> {
        self.headers
            .iter()
            .filter(move |(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The first value of a header, by lower-case name.
    pub fn first(&self, name: &str) -> Option<&str> {
        self.all(name).next()
    }
}

/// How sending ended without a reply.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum WireError {
    /// The host is on a private network and that was not allowed.
    Private(String),
    Failed(Reason),
}

/// The headers worth keeping from a reply; others are dropped.
const KEPT_HEADERS: &[&str] = &[
    "www-authenticate",
    "location",
    "content-type",
    "content-length",
    "content-encoding",
    "content-range",
    "etag",
    "last-modified",
    "retry-after",
];

/// Sends one request.
pub(super) fn send(wire: Wire<'_>) -> Result<WireReply, WireError> {
    let refused = Arc::new(Mutex::new(None));
    let saw_private = Arc::new(AtomicBool::new(false));
    let fired = Arc::new(AtomicBool::new(false));
    let resolver = CheckedResolver {
        allow_private: wire.private_allowed,
        refused: Arc::clone(&refused),
        saw_private: Arc::clone(&saw_private),
        hooks: wire.hooks.clone(),
    };
    let connector = DefaultConnector::new().chain(IdleConnector {
        idle: wire.idle,
        fired: Arc::clone(&fired),
    });
    let mut tls = TlsConfig::builder();
    if let Some(roots) = &wire.roots {
        tls = tls.root_certs(RootCerts::Specific(Arc::clone(&roots.0)));
    }
    let config: Config = Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .https_only(false)
        // Neutral on purpose: no user, machine or account names ever go
        // out with a request (the owner's rule).
        .user_agent(textweaver_components::USER_AGENT)
        .accept_encoding("identity")
        .timeout_resolve(Some(wire.connect))
        .timeout_connect(Some(wire.connect))
        .timeout_global(wire.total)
        .max_idle_connections(0)
        .max_idle_connections_per_host(0)
        .tls_config(tls.build())
        .build();
    let agent = Agent::with_parts(config, connector, resolver);
    let uri = wire.address.uri().clone();
    let result = match wire.method {
        Method::Get => {
            let mut req = agent.get(uri);
            for (name, value) in &wire.headers {
                req = req.header(*name, value.as_str());
            }
            req.call()
        }
        Method::Put => {
            let mut req = agent.put(uri);
            for (name, value) in &wire.headers {
                req = req.header(*name, value.as_str());
            }
            req.send(wire.body.unwrap_or_default())
        }
    };
    let response = match result {
        Ok(r) => r,
        Err(e) => {
            if let Some(host) = refused.lock().ok().and_then(|mut g| g.take()) {
                return Err(WireError::Private(host));
            }
            return Err(WireError::Failed(reason_of(
                &e,
                fired.load(Ordering::SeqCst),
            )));
        }
    };
    let status = response.status().as_u16();
    let mut headers = Vec::new();
    for (name, value) in response.headers() {
        let name = name.as_str().to_ascii_lowercase();
        if KEPT_HEADERS.contains(&name.as_str())
            && let Ok(v) = value.to_str()
        {
            headers.push((name, v.to_string()));
        }
    }
    Ok(WireReply {
        status,
        headers,
        body: WireBody {
            reader: Box::new(response.into_body().into_reader()),
            fired,
        },
        saw_private: saw_private.load(Ordering::SeqCst),
    })
}

/// A reply's body: its bytes as they come, and whether the idle timer
/// stopped it.
pub(super) struct WireBody {
    reader: Box<dyn Read + Send + 'static>,
    fired: Arc<AtomicBool>,
}

impl WireBody {
    /// Reads some bytes; an error is a fixed reason.
    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize, Reason> {
        loop {
            match self.reader.read(buf) {
                Ok(n) => return Ok(n),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(reason_of_io(&e, self.fired.load(Ordering::SeqCst))),
            }
        }
    }
}

/// The fixed reason for a library error.
fn reason_of(e: &ureq::Error, idle_fired: bool) -> Reason {
    match e {
        ureq::Error::Timeout(_) => {
            if idle_fired {
                Reason::Stalled
            } else {
                Reason::Timeout
            }
        }
        ureq::Error::HostNotFound => Reason::NameNotFound,
        ureq::Error::Io(io) => reason_of_io_kind(io.kind()),
        ureq::Error::ConnectionFailed => Reason::Refused,
        ureq::Error::BodyExceedsLimit(_) | ureq::Error::LargeResponseHeader(_, _) => {
            Reason::TooLarge
        }
        ureq::Error::Protocol(_) | ureq::Error::Http(_) | ureq::Error::BodyStalled => {
            Reason::Unreadable
        }
        ureq::Error::Rustls(tls) => certificate_reason(&format!("{tls:?}")),
        _ => Reason::Other,
    }
}

/// The fixed reason for an error while reading a body: the library's
/// error inside it when there is one.
fn reason_of_io(e: &io::Error, idle_fired: bool) -> Reason {
    if let Some(inner) = e.get_ref().and_then(|x| x.downcast_ref::<ureq::Error>()) {
        return reason_of(inner, idle_fired);
    }
    if idle_fired && e.kind() == io::ErrorKind::TimedOut {
        return Reason::Stalled;
    }
    reason_of_io_kind(e.kind())
}

fn reason_of_io_kind(kind: io::ErrorKind) -> Reason {
    use io::ErrorKind as K;
    match kind {
        K::ConnectionRefused => Reason::Refused,
        K::ConnectionReset
        | K::ConnectionAborted
        | K::BrokenPipe
        | K::UnexpectedEof
        | K::NotConnected => Reason::Closed,
        K::TimedOut | K::WouldBlock => Reason::Timeout,
        K::NetworkUnreachable | K::NetworkDown | K::HostUnreachable | K::AddrNotAvailable => {
            Reason::NoNetwork
        }
        _ => Reason::Other,
    }
}

/// Reads a certificate failure from the TLS library's error, by the
/// names of its kinds (its own words are never shown).
fn certificate_reason(debug: &str) -> Reason {
    if !debug.starts_with("InvalidCertificate") {
        return Reason::Other;
    }
    if debug.contains("Expired") {
        Reason::CertificateExpired
    } else if debug.contains("NotValidForName") {
        Reason::CertificateHost
    } else {
        Reason::CertificateUnknown
    }
}

/// Resolves with the library's own resolver, then refuses a private
/// address unless it is allowed, before any socket opens. Every address
/// the library connects to comes from here.
#[derive(Debug)]
struct CheckedResolver {
    allow_private: bool,
    refused: Arc<Mutex<Option<String>>>,
    saw_private: Arc<AtomicBool>,
    hooks: Hooks,
}

impl Resolver for CheckedResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let host = uri
            .host()
            .unwrap_or("")
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_ascii_lowercase();
        let addrs = match self.hooks.lookup(&host) {
            Some(a) => {
                let mut v = self.empty();
                v.push(a);
                v
            }
            None => DefaultResolver::default().resolve(uri, config, timeout)?,
        };
        let private = if self.hooks.is_public(&host) {
            false
        } else {
            is_private_host(&host) || addrs.iter().any(|a| is_private_ip(a.ip()))
        };
        if private {
            self.saw_private.store(true, Ordering::SeqCst);
            if !self.allow_private {
                if let Ok(mut g) = self.refused.lock() {
                    *g = Some(host);
                }
                return Err(ureq::Error::HostNotFound);
            }
        }
        Ok(addrs)
    }
}

/// Wraps each connection so no wait for input lasts longer than the
/// idle time.
#[derive(Debug)]
struct IdleConnector {
    idle: Duration,
    fired: Arc<AtomicBool>,
}

impl Connector<Box<dyn Transport>> for IdleConnector {
    type Out = IdleTransport;

    fn connect(
        &self,
        _details: &ConnectionDetails<'_>,
        chained: Option<Box<dyn Transport>>,
    ) -> Result<Option<IdleTransport>, ureq::Error> {
        Ok(chained.map(|inner| IdleTransport {
            inner,
            idle: self.idle,
            fired: Arc::clone(&self.fired),
        }))
    }
}

#[derive(Debug)]
struct IdleTransport {
    inner: Box<dyn Transport>,
    idle: Duration,
    fired: Arc<AtomicBool>,
}

impl IdleTransport {
    /// The wait, capped at the idle time; true when the cap applies.
    fn cap(&self, timeout: NextTimeout) -> (NextTimeout, bool) {
        let idle = WireDuration::Exact(self.idle);
        if timeout.after > idle {
            (
                NextTimeout {
                    after: idle,
                    reason: timeout.reason,
                },
                true,
            )
        } else {
            (timeout, false)
        }
    }
}

impl Transport for IdleTransport {
    fn buffers(&mut self) -> &mut dyn Buffers {
        self.inner.buffers()
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), ureq::Error> {
        let (t, capped) = self.cap(timeout);
        let r = self.inner.transmit_output(amount, t);
        if capped && matches!(r, Err(ureq::Error::Timeout(_))) {
            self.fired.store(true, Ordering::SeqCst);
        }
        r
    }

    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, ureq::Error> {
        let (t, capped) = self.cap(timeout);
        let r = self.inner.await_input(t);
        if capped && matches!(r, Err(ureq::Error::Timeout(_))) {
            self.fired.store(true, Ordering::SeqCst);
        }
        r
    }

    fn is_open(&mut self) -> bool {
        self.inner.is_open()
    }

    fn is_tls(&self) -> bool {
        self.inner.is_tls()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn certificate_failures_take_their_fixed_reason() {
        assert_eq!(
            certificate_reason("InvalidCertificate(Expired)"),
            Reason::CertificateExpired
        );
        assert_eq!(
            certificate_reason("InvalidCertificate(ExpiredContext { time: 1 })"),
            Reason::CertificateExpired
        );
        assert_eq!(
            certificate_reason("InvalidCertificate(NotValidForNameContext { })"),
            Reason::CertificateHost
        );
        assert_eq!(
            certificate_reason("InvalidCertificate(UnknownIssuer)"),
            Reason::CertificateUnknown
        );
        assert_eq!(certificate_reason("HandshakeNotComplete"), Reason::Other);
    }

    #[test]
    fn io_errors_take_their_fixed_reason() {
        use io::ErrorKind as K;
        assert_eq!(reason_of_io_kind(K::ConnectionRefused), Reason::Refused);
        assert_eq!(reason_of_io_kind(K::ConnectionReset), Reason::Closed);
        assert_eq!(reason_of_io_kind(K::UnexpectedEof), Reason::Closed);
        assert_eq!(reason_of_io_kind(K::TimedOut), Reason::Timeout);
        assert_eq!(reason_of_io_kind(K::NetworkUnreachable), Reason::NoNetwork);
        assert_eq!(reason_of_io_kind(K::PermissionDenied), Reason::Other);
        let wrapped = io::Error::other(ureq::Error::Timeout(ureq::Timeout::RecvBody));
        assert_eq!(reason_of_io(&wrapped, true), Reason::Stalled);
        assert_eq!(reason_of_io(&wrapped, false), Reason::Timeout);
        assert_eq!(
            reason_of(&ureq::Error::HostNotFound, false),
            Reason::NameNotFound
        );
        assert_eq!(
            reason_of(&ureq::Error::BodyExceedsLimit(9), false),
            Reason::TooLarge
        );
    }

    #[test]
    fn a_certificate_file_that_is_missing_or_empty_is_not_trusted() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_roots(&dir.path().join("none.pem")).is_err());
        let empty = dir.path().join("empty.pem");
        std::fs::write(&empty, b"").unwrap();
        assert!(load_roots(&empty).is_err());
        let junk = dir.path().join("junk.pem");
        std::fs::write(
            &junk,
            b"-----BEGIN NOTHING-----\nAAAA\n-----END NOTHING-----\n",
        )
        .unwrap();
        assert!(load_roots(&junk).is_err());
        let big = dir.path().join("big.der");
        std::fs::write(&big, vec![0u8; (MAX_CA_FILE + 2) as usize]).unwrap();
        assert!(load_roots(&big).is_err());
    }
}
