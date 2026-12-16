//! The client against stand-in servers in this process, on the loopback
//! address, on ports the system picks. Nothing here reaches any network:
//! every host name a test uses is mapped to a stand-in before any lookup
//! (`Hooks`), and in tests a name that is not mapped and not a loopback
//! address is refused without a lookup.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::auth::{self, Challenge};
use super::*;

/// A request as the stand-in saw it.
#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    at: Instant,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// What the stand-in answers.
enum Answer {
    /// Status, headers and body; `Content-Length` is added unless the
    /// headers name one.
    Reply(u16, Vec<(&'static str, String)>, Vec<u8>),
    /// Headers promising `length` bytes, `part` of them, then silence.
    Stall { length: u64, part: Vec<u8> },
    /// Headers promising `length` bytes, then one byte each `every`.
    Drip { length: u64, every: Duration },
    /// These bytes exactly, head and body, then the connection closes.
    Raw(Vec<u8>),
    /// A head sent one byte each `every`, and never finished.
    SlowHead { every: Duration },
}

fn reply(status: u16, headers: &[(&'static str, &str)], body: &[u8]) -> Answer {
    Answer::Reply(
        status,
        headers.iter().map(|(n, v)| (*n, v.to_string())).collect(),
        body.to_vec(),
    )
}

type Handler = Arc<dyn Fn(&Seen, usize) -> Answer + Send + Sync>;

/// A stand-in HTTP/1.1 server: one connection per request.
struct StandIn {
    addr: SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl StandIn {
    /// A server answering with `handler(request, index)`.
    fn start(handler: impl Fn(&Seen, usize) -> Answer + Send + Sync + 'static) -> StandIn {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let handler: Handler = Arc::new(handler);
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let handler = Arc::clone(&handler);
                let log = Arc::clone(&log);
                std::thread::spawn(move || {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    serve(stream, &handler, &log)
                });
            }
        });
        StandIn { addr, seen }
    }

    /// A server speaking TLS with `config`, answering as [`StandIn::start`]
    /// does. A handshake that fails is never seen as a request.
    fn start_tls(
        config: Arc<rustls::ServerConfig>,
        handler: impl Fn(&Seen, usize) -> Answer + Send + Sync + 'static,
    ) -> StandIn {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let handler: Handler = Arc::new(handler);
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let handler = Arc::clone(&handler);
                let log = Arc::clone(&log);
                let config = Arc::clone(&config);
                std::thread::spawn(move || {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let Ok(conn) = rustls::ServerConnection::new(config) else {
                        return;
                    };
                    serve(rustls::StreamOwned::new(conn, stream), &handler, &log)
                });
            }
        });
        StandIn { addr, seen }
    }

    fn port(&self) -> u16 {
        self.addr.port()
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{}", self.port(), path)
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

fn serve(mut stream: impl Read + Write, handler: &Handler, log: &Arc<Mutex<Vec<Seen>>>) {
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => data.extend_from_slice(&buf[..n]),
        }
        if data.len() > 64 * 1024 {
            return;
        }
    };
    let head = String::from_utf8_lossy(&data[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split(' ');
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    let length: usize = headers
        .iter()
        .find(|(n, _)| n == "content-length")
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    let mut body = data[head_end + 4..].to_vec();
    while body.len() < length {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => body.extend_from_slice(&buf[..n]),
        }
    }
    let seen = Seen {
        method,
        path,
        headers,
        body,
        at: Instant::now(),
    };
    let index = {
        let mut g = log.lock().unwrap();
        g.push(seen.clone());
        g.len() - 1
    };
    match handler(&seen, index) {
        Answer::Reply(status, headers, body) => {
            let mut out = format!("HTTP/1.1 {status} Answer\r\nConnection: close\r\n");
            let has_length = headers
                .iter()
                .any(|(n, _)| n.eq_ignore_ascii_case("content-length"));
            for (n, v) in &headers {
                out.push_str(&format!("{n}: {v}\r\n"));
            }
            if !has_length {
                out.push_str(&format!("Content-Length: {}\r\n", body.len()));
            }
            out.push_str("\r\n");
            let _ = stream.write_all(out.as_bytes());
            let _ = stream.write_all(&body);
        }
        Answer::Stall { length, part } => {
            let out =
                format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n");
            let _ = stream.write_all(out.as_bytes());
            let _ = stream.write_all(&part);
            let _ = stream.flush();
            std::thread::sleep(Duration::from_secs(3));
        }
        Answer::Drip { length, every } => {
            let out =
                format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n");
            let _ = stream.write_all(out.as_bytes());
            for _ in 0..length {
                if stream
                    .write_all(b"x")
                    .and_then(|()| stream.flush())
                    .is_err()
                {
                    return;
                }
                std::thread::sleep(every);
            }
        }
        Answer::Raw(bytes) => {
            let _ = stream.write_all(&bytes);
        }
        Answer::SlowHead { every } => {
            for b in b"HTTP/1.1 200 OK\r\nX-Slow: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".iter() {
                if stream
                    .write_all(&[*b])
                    .and_then(|()| stream.flush())
                    .is_err()
                {
                    return;
                }
                std::thread::sleep(every);
            }
        }
    }
    let _ = stream.flush();
}

/// A client of the stand-in's own address, with a short gap.
fn client_of(server: &StandIn, path: &str) -> Client {
    client_with(server, path, |_| {})
}

fn client_with(server: &StandIn, path: &str, set: impl FnOnce(&mut ServerConfig)) -> Client {
    let mut config = ServerConfig::new("home-shelf", Address::parse(&server.url(path)).unwrap());
    config.gap = Duration::from_millis(1);
    set(&mut config);
    Client::new(config).unwrap()
}

fn creds(user: &str, password: &str) -> Option<Credentials> {
    Credentials::new(user, Secret::new(password))
}

fn page(client: &Client, path: &str) -> Request {
    let base = client.server().expose();
    let origin = base.split('/').take(3).collect::<Vec<_>>().join("/");
    Request::page(Address::parse(&format!("{origin}{path}")).unwrap(), false)
}

fn ok(body: &str) -> Answer {
    reply(
        200,
        &[("Content-Type", "application/atom+xml;profile=opds-catalog")],
        body.as_bytes(),
    )
}

#[test]
fn a_page_is_asked_for_plainly_and_nothing_personal_goes_with_it() {
    let s = StandIn::start(|_, _| ok("<feed/>"));
    let c = client_of(&s, "/opds");
    let r = c.get(&page(&c, "/opds")).unwrap();
    assert_eq!(r.status, 200);
    assert_eq!(r.body, b"<feed/>");
    assert!(r.is_success());
    assert!(r.failure().is_none());
    let seen = s.seen();
    assert_eq!(seen.len(), 1);
    let h = &seen[0];
    assert_eq!(h.method, "GET");
    assert_eq!(h.path, "/opds");
    assert_eq!(
        h.header("user-agent"),
        Some(textweaver_components::USER_AGENT)
    );
    assert!(
        h.header("accept")
            .unwrap()
            .starts_with("application/atom+xml")
    );
    assert_eq!(h.header("accept-encoding"), Some("identity"));
    assert!(h.header("authorization").is_none());
    assert!(h.header("cookie").is_none());
    // Exactly these headers: nothing else about the reader or computer.
    let mut names: Vec<&str> = h.headers.iter().map(|(n, _)| n.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["accept", "accept-encoding", "host", "user-agent"]);
}

#[test]
fn the_json_kind_comes_first_when_the_server_prefers_it() {
    let s = StandIn::start(|_, _| ok("{}"));
    let c = client_of(&s, "/");
    let r = Request::page(Address::parse(&s.url("/")).unwrap(), true);
    c.get(&r).unwrap();
    assert!(
        s.seen()[0]
            .header("accept")
            .unwrap()
            .starts_with("application/opds+json")
    );
}

/// A server that wants Basic for `ada` and `right-pw`.
fn basic_server() -> StandIn {
    StandIn::start(|req, _| {
        let want = format!("Basic {}", auth::base64(b"ada:right-pw"));
        if req.header("authorization") == Some(want.as_str()) {
            ok("<feed/>")
        } else {
            reply(
                401,
                &[("WWW-Authenticate", "Basic realm=\"Home shelf\"")],
                b"no",
            )
        }
    })
}

#[test]
fn nothing_is_sent_before_the_server_asks_and_a_password_is_asked_for() {
    let s = basic_server();
    let c = client_of(&s, "/opds");
    assert_eq!(
        c.get(&page(&c, "/opds")).unwrap_err(),
        Failure::SignInNeeded(SignInKind::Basic)
    );
    assert_eq!(s.seen().len(), 1);
    assert!(s.seen()[0].header("authorization").is_none());
}

#[test]
fn a_password_over_plain_http_waits_for_the_readers_yes() {
    let s = basic_server();
    let c = client_with(&s, "/opds", |cfg| {
        cfg.credentials = creds("ada", "right-pw")
    });
    assert_eq!(
        c.get(&page(&c, "/opds")).unwrap_err(),
        Failure::PlainHttpNotAllowed
    );
    // Only the first, unsigned request went out.
    assert_eq!(s.seen().len(), 1);
    assert!(s.seen().iter().all(|r| r.header("authorization").is_none()));
    assert!(!c.signed_in());
    c.allow_plain_http();
    let r = c.get(&page(&c, "/opds")).unwrap();
    assert_eq!(r.status, 200);
    assert!(c.signed_in());
    // Once asked, Basic goes with the first request.
    let before = s.seen().len();
    c.get(&page(&c, "/opds?page=2")).unwrap();
    assert_eq!(s.seen().len(), before + 1);
    assert!(s.seen().last().unwrap().header("authorization").is_some());
}

#[test]
fn a_refused_password_stops_with_no_retry_loop() {
    let s = basic_server();
    let c = client_with(&s, "/opds", |cfg| {
        cfg.credentials = creds("ada", "wrong-pw");
        cfg.plain_http_allowed = true;
    });
    assert_eq!(
        c.get(&page(&c, "/opds")).unwrap_err(),
        Failure::SignInRefused
    );
    assert_eq!(s.seen().len(), 2);
    assert!(!c.signed_in());
    // A second try sends the password once more, and stops again.
    assert_eq!(
        c.get(&page(&c, "/opds")).unwrap_err(),
        Failure::SignInRefused
    );
    assert_eq!(s.seen().len(), 3);
    // Sign out: nothing is sent, the password is asked for.
    c.sign_out();
    assert_eq!(
        c.get(&page(&c, "/opds")).unwrap_err(),
        Failure::SignInNeeded(SignInKind::Basic)
    );
    assert!(s.seen().last().unwrap().header("authorization").is_none());
}

/// The parameters of a Digest answer, read as a challenge is.
fn digest_params(header: &str) -> Challenge {
    auth::parse_challenges([header]).remove(0)
}

/// A server that offers Basic and Digest, checks a Digest answer the way
/// RFC 7616 says, and says the first nonce is stale when `stale` is on.
fn digest_server(stale: bool) -> StandIn {
    StandIn::start(move |req, _| {
        let challenge = |nonce: &str, stale: bool| {
            reply(
                401,
                &[
                    ("WWW-Authenticate", "Basic realm=\"calibre\""),
                    (
                        "WWW-Authenticate",
                        &format!(
                            "Digest realm=\"calibre\", nonce=\"{nonce}\", qop=\"auth\", algorithm=MD5, opaque=\"op1\"{}",
                            if stale { ", stale=true" } else { "" }
                        ),
                    ),
                ],
                b"",
            )
        };
        let Some(h) = req.header("authorization") else {
            return challenge("nonce-one", false);
        };
        let p = digest_params(h);
        if p.scheme != "digest" {
            return reply(400, &[], b"basic over plain http");
        }
        let nonce = p.param("nonce").unwrap_or("");
        if stale && nonce == "nonce-one" {
            return challenge("nonce-two", true);
        }
        let expected_nonce = if stale { "nonce-two" } else { "nonce-one" };
        let ch = match auth::choose(
            &auth::parse_challenges([format!(
                "Digest realm=\"calibre\", nonce=\"{expected_nonce}\", qop=\"auth\", opaque=\"op1\""
            )
            .as_str()]),
            false,
        ) {
            auth::Choice::Digest(d) => d,
            _ => unreachable!(),
        };
        let nc = u32::from_str_radix(p.param("nc").unwrap_or("0"), 16).unwrap_or(0);
        let expected = auth::digest_header(
            &creds("ada", "right-pw").unwrap(),
            &ch,
            &req.method,
            &req.path,
            nc,
            p.param("cnonce").unwrap_or(""),
        );
        let e = digest_params(expected.expose());
        if p.param("response") == e.param("response")
            && p.param("uri") == Some(req.path.as_str())
            && p.param("opaque") == Some("op1")
        {
            ok("<feed/>")
        } else {
            challenge(expected_nonce, false)
        }
    })
}

#[test]
fn digest_is_answered_over_plain_http_when_both_are_offered() {
    let s = digest_server(false);
    let c = client_with(&s, "/opds", |cfg| {
        cfg.credentials = creds("ada", "right-pw");
        cfg.plain_http_allowed = true;
    });
    let r = c.get(&page(&c, "/opds?q=moby")).unwrap();
    assert_eq!(r.status, 200);
    assert!(c.signed_in());
    let seen = s.seen();
    assert_eq!(seen.len(), 2);
    let h = seen[1].header("authorization").unwrap();
    assert!(h.starts_with("Digest "), "{h}");
    assert!(h.contains("nc=00000001"), "{h}");
    // The next request answers with the same nonce, counted on.
    c.get(&page(&c, "/opds")).unwrap();
    let h = s
        .seen()
        .last()
        .unwrap()
        .header("authorization")
        .unwrap()
        .to_string();
    assert!(h.contains("nc=00000002"), "{h}");
}

#[test]
fn a_stale_nonce_is_tried_once_more_and_a_wrong_password_is_not() {
    let s = digest_server(true);
    let c = client_with(&s, "/opds", |cfg| {
        cfg.credentials = creds("ada", "right-pw");
        cfg.plain_http_allowed = true;
    });
    assert_eq!(c.get(&page(&c, "/opds")).unwrap().status, 200);
    assert_eq!(s.seen().len(), 3);

    let s = digest_server(false);
    let c = client_with(&s, "/opds", |cfg| {
        cfg.credentials = creds("ada", "wrong-pw");
        cfg.plain_http_allowed = true;
    });
    assert_eq!(
        c.get(&page(&c, "/opds")).unwrap_err(),
        Failure::SignInRefused
    );
    assert_eq!(s.seen().len(), 2);
}

#[test]
fn digest_forms_textweaver_lacks_and_library_sign_in_are_named() {
    let s = StandIn::start(|req, _| match req.path.as_str() {
        "/sess" => reply(
            401,
            &[(
                "WWW-Authenticate",
                "Digest realm=\"r\", nonce=\"n\", algorithm=MD5-sess",
            )],
            b"",
        ),
        "/library" => reply(
            401,
            &[("Content-Type", "application/opds-authentication+json")],
            b"{}",
        ),
        "/bearer" => reply(401, &[("WWW-Authenticate", "Bearer realm=\"lib\"")], b""),
        _ => reply(401, &[("WWW-Authenticate", "Negotiate")], b""),
    });
    let c = client_with(&s, "/", |cfg| cfg.credentials = creds("ada", "pw"));
    assert_eq!(
        c.get(&page(&c, "/sess")).unwrap_err(),
        Failure::DigestUnsupported
    );
    assert_eq!(
        c.get(&page(&c, "/library")).unwrap_err(),
        Failure::LibrarySignIn
    );
    assert_eq!(
        c.get(&page(&c, "/bearer")).unwrap_err(),
        Failure::LibrarySignIn
    );
    assert_eq!(
        c.get(&page(&c, "/other")).unwrap_err(),
        Failure::SignInUnsupported
    );
    assert!(s.seen().iter().all(|r| r.header("authorization").is_none()));
}

#[test]
fn redirects_are_followed_by_hand_to_five_and_no_further() {
    let s = StandIn::start(|req, _| {
        let n: usize = req.path.trim_start_matches("/hop").parse().unwrap_or(0);
        if req.path == "/end" {
            ok("<feed/>")
        } else if req.path.starts_with("/loop") {
            reply(302, &[("Location", "/loop")], b"")
        } else if n < 5 {
            reply(301, &[("Location", &format!("hop{}", n + 1))], b"")
        } else {
            reply(307, &[("Location", "/end#fragment")], b"")
        }
    });
    let c = client_of(&s, "/");
    let r = c.get(&page(&c, "/hop1")).unwrap();
    assert_eq!(r.status, 200);
    assert!(r.address.expose().ends_with("/end"), "{:?}", r.address);
    assert_eq!(s.seen().len(), 6);
    assert_eq!(
        c.get(&page(&c, "/loop")).unwrap_err(),
        Failure::Failed(Reason::Redirects)
    );
    assert_eq!(s.seen().len(), 6 + 6);
}

#[test]
fn a_redirect_never_goes_from_https_to_http_or_to_another_scheme() {
    let secure = Address::parse("https://books.example/opds").unwrap();
    assert_eq!(
        redirect_target(&secure, "http://books.example/opds").unwrap_err(),
        Failure::RedirectToPlain
    );
    assert_eq!(
        redirect_target(&secure, "file:///C:/Windows").unwrap_err(),
        Failure::AddressRefused
    );
    assert_eq!(
        redirect_target(&secure, "//other.example/a")
            .unwrap()
            .origin()
            .host,
        "other.example"
    );
    let plain = Address::parse("http://books.example/opds").unwrap();
    assert!(redirect_target(&plain, "https://books.example/opds").is_ok());
}

#[test]
fn the_sign_in_goes_only_to_the_servers_own_origin() {
    let other = StandIn::start(|req, _| {
        if req.header("authorization").is_some() {
            reply(400, &[], b"a password reached another host")
        } else {
            reply(
                401,
                &[("WWW-Authenticate", "Basic realm=\"elsewhere\"")],
                b"",
            )
        }
    });
    let other_url = format!("http://other.example:{}/book.epub", other.port());
    let home = StandIn::start(move |req, _| {
        let want = format!("Basic {}", auth::base64(b"ada:right-pw"));
        if req.header("authorization") != Some(want.as_str()) {
            return reply(401, &[("WWW-Authenticate", "Basic realm=\"home\"")], b"");
        }
        if req.path == "/same" {
            reply(302, &[("Location", "/opds")], b"")
        } else if req.path == "/away" {
            reply(302, &[("Location", &other_url)], b"")
        } else {
            ok("<feed/>")
        }
    });
    let c = client_with(&home, "/opds", |cfg| {
        cfg.credentials = creds("ada", "right-pw");
        cfg.plain_http_allowed = true;
    })
    .with_hooks(
        vec![("other.example".into(), other.addr)],
        &["other.example"],
        None,
    );
    // The same origin keeps the sign-in through a redirect.
    assert_eq!(c.get(&page(&c, "/same")).unwrap().status, 200);
    // Another host gets none, and its own request for one is named.
    assert_eq!(
        c.get(&page(&c, "/away")).unwrap_err(),
        Failure::OtherHostSignIn
    );
    assert_eq!(other.seen().len(), 1);
    assert!(other.seen()[0].header("authorization").is_none());
}

#[test]
fn a_public_catalog_never_leads_into_the_home_network_unasked() {
    let home = StandIn::start(|_, _| ok("home secret"));
    let home_port = home.port();
    let public = StandIn::start(move |req, _| match req.path.as_str() {
        "/literal" => reply(
            302,
            &[("Location", &format!("http://127.0.0.1:{home_port}/x"))],
            b"",
        ),
        "/named" => reply(
            302,
            &[("Location", &format!("http://home.example:{home_port}/x"))],
            b"",
        ),
        "/localhost" => reply(
            302,
            &[("Location", &format!("http://localhost:{home_port}/x"))],
            b"",
        ),
        _ => ok("<feed/>"),
    });
    let server = Address::parse(&format!("http://books.example:{}/opds", public.port())).unwrap();
    let mut cfg = ServerConfig::new("books", server);
    cfg.gap = Duration::from_millis(1);
    let c = Client::new(cfg).unwrap().with_hooks(
        vec![
            ("books.example".into(), public.addr),
            ("home.example".into(), home.addr),
            ("localhost".into(), home.addr),
        ],
        &["books.example"],
        None,
    );
    let at = |p: &str| {
        Request::page(
            Address::parse(&format!("http://books.example:{}{p}", public.port())).unwrap(),
            false,
        )
    };
    assert_eq!(c.get(&at("/opds")).unwrap().status, 200);
    for (path, host) in [
        ("/literal", "127.0.0.1"),
        ("/named", "home.example"),
        ("/localhost", "localhost"),
    ] {
        assert_eq!(
            c.get(&at(path)).unwrap_err(),
            private(host, false),
            "{path}"
        );
    }
    // A link straight to a home address, not only a redirect.
    let link = Request::book(
        Address::parse(&format!("http://home.example:{home_port}/b.epub")).unwrap(),
        1000,
    );
    assert!(matches!(
        c.open(&link, None).unwrap_err(),
        Failure::PrivateAddress { .. }
    ));
    assert!(home.seen().is_empty(), "the home server was reached");
    // After the reader's yes, it is followed.
    c.allow_private_links();
    assert_eq!(c.get(&at("/named")).unwrap().body, b"home secret");
    assert_eq!(home.seen().len(), 1);
}

#[test]
fn a_home_server_asks_before_another_port_of_its_own_address() {
    let second = StandIn::start(|_, _| ok("second"));
    let url = second.url("/b");
    let first = StandIn::start(move |_, _| reply(302, &[("Location", &url)], b""));
    let c = client_of(&first, "/opds");
    assert_eq!(
        c.get(&page(&c, "/opds")).unwrap_err(),
        private("127.0.0.1", false)
    );
    assert!(second.seen().is_empty());
    c.allow_private_links();
    assert_eq!(c.get(&page(&c, "/opds")).unwrap().body, b"second");
}

#[test]
fn a_chain_that_leaves_the_origin_does_not_regain_sign_in_or_home() {
    // Home server, then a public host, then back to the home server.
    let home = StandIn::start(|req, _| {
        if req.path == "/start" {
            reply(302, &[("Location", "http://cdn.example/hop")], b"")
        } else {
            ok("back")
        }
    });
    let back = home.url("/back");
    let cdn = StandIn::start(move |_, _| reply(302, &[("Location", &back)], b""));
    let c = client_with(&home, "/opds", |cfg| {
        cfg.credentials = creds("ada", "right-pw");
        cfg.plain_http_allowed = true;
        cfg.basic_first = true;
    })
    .with_hooks(
        vec![("cdn.example".into(), cdn.addr)],
        &["cdn.example"],
        None,
    );
    let r = page(&c, "/start").secret_header("x-auth-key", Secret::new("made-up-sync-key"));
    // The hop back is not the home server's own request any more.
    assert_eq!(c.get(&r).unwrap_err(), private("127.0.0.1", false));
    assert_eq!(home.seen().len(), 1);
    // After the reader's yes it is followed, with no sign-in and no
    // secret header.
    c.allow_private_links();
    assert_eq!(c.get(&r).unwrap().body, b"back");
    let seen = home.seen();
    assert_eq!(seen.len(), 3);
    assert!(seen[1].header("authorization").is_some());
    assert!(seen[1].header("x-auth-key").is_some());
    assert_eq!(seen[2].path, "/back");
    assert!(seen[2].header("authorization").is_none());
    assert!(seen[2].header("x-auth-key").is_none());
    for s in cdn.seen() {
        assert!(s.header("authorization").is_none() && s.header("x-auth-key").is_none());
    }
}

#[test]
fn an_https_catalog_asks_before_an_http_link_and_sends_no_sign_in_with_it() {
    let s = StandIn::start(|_, _| ok("book"));
    let mut cfg = ServerConfig::new(
        "secure",
        Address::parse("https://books.example/opds").unwrap(),
    );
    cfg.credentials = creds("ada", "pw");
    cfg.gap = Duration::from_millis(1);
    let c = Client::new(cfg).unwrap().with_hooks(
        vec![("cdn.example".into(), s.addr)],
        &["cdn.example"],
        None,
    );
    let link = Request::book(
        Address::parse(&format!("http://cdn.example:{}/b.epub", s.port())).unwrap(),
        100,
    );
    assert_eq!(
        c.open(&link, None).unwrap_err(),
        Failure::PlainLinkNotAllowed
    );
    assert!(s.seen().is_empty());
    c.allow_plain_links();
    let mut d = c.open(&link, None).unwrap();
    let mut buf = [0u8; 16];
    let n = d.read(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"book");
    assert!(s.seen()[0].header("authorization").is_none());
}

#[test]
fn a_page_over_its_limit_is_refused() {
    let s = StandIn::start(|req, _| match req.path.as_str() {
        "/said" => reply(200, &[("Content-Length", "9437184")], b""),
        _ => ok(&"x".repeat(2000)),
    });
    let c = client_of(&s, "/");
    assert_eq!(
        c.get(&page(&c, "/said")).unwrap_err(),
        Failure::Failed(Reason::TooLarge)
    );
    let book = Request::book(Address::parse(&s.url("/long")).unwrap(), 1000);
    assert_eq!(
        c.open(&book, None).unwrap_err(),
        Failure::Failed(Reason::TooLarge)
    );
    let sync = Request::new(
        Address::parse(&s.url("/long")).unwrap(),
        Kind::Book { limit: 1500 },
    );
    assert_eq!(c.get(&sync).unwrap_err(), Failure::Failed(Reason::TooLarge));
}

#[test]
fn a_compressed_answer_is_refused_as_unreadable() {
    let s = StandIn::start(|_, _| reply(200, &[("Content-Encoding", "gzip")], b"\x1f\x8b"));
    let c = client_of(&s, "/");
    assert_eq!(
        c.get(&page(&c, "/")).unwrap_err(),
        Failure::Failed(Reason::Unreadable)
    );
}

#[test]
fn a_stalled_book_stops_on_the_idle_timer() {
    let s = StandIn::start(|_, _| Answer::Stall {
        length: 100,
        part: b"0123456789".to_vec(),
    });
    let c = client_of(&s, "/").with_hooks(Vec::new(), &[], Some(Duration::from_millis(300)));
    let book = Request::book(Address::parse(&s.url("/b.epub")).unwrap(), 1000);
    let mut d = c.open(&book, None).unwrap();
    let mut buf = [0u8; 64];
    let mut got = 0;
    let started = Instant::now();
    let err = loop {
        match d.read(&mut buf) {
            Ok(0) => panic!("ended without the rest"),
            Ok(n) => got += n,
            Err(e) => break e,
        }
    };
    assert_eq!(got, 10);
    assert_eq!(err, Failure::Failed(Reason::Stalled));
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn one_request_at_a_time_and_the_gap_between_two() {
    let s = StandIn::start(|_, _| ok("<feed/>"));
    let c = Arc::new(client_with(&s, "/", |cfg| {
        cfg.gap = Duration::from_millis(300)
    }));
    let threads: Vec<_> = (0..3)
        .map(|_| {
            let c = Arc::clone(&c);
            std::thread::spawn(move || c.get(&page(&c, "/")).unwrap())
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    let mut at: Vec<Instant> = s.seen().iter().map(|r| r.at).collect();
    at.sort();
    assert_eq!(at.len(), 3);
    for w in at.windows(2) {
        assert!(
            w[1] - w[0] >= Duration::from_millis(250),
            "{:?}",
            w[1] - w[0]
        );
    }
}

#[test]
fn a_stopped_request_sends_nothing() {
    let s = StandIn::start(|_, _| ok("<feed/>"));
    let c = client_of(&s, "/");
    let stop = Arc::new(AtomicBool::new(true));
    assert_eq!(
        c.get(&page(&c, "/").cancel(stop)).unwrap_err(),
        Failure::Stopped
    );
    assert!(s.seen().is_empty());
}

#[test]
fn a_broken_download_resumes_only_with_its_validator() {
    let s = StandIn::start(|req, _| {
        if req.header("range") == Some("bytes=5-") && req.header("if-range") == Some("\"v1\"") {
            reply(
                206,
                &[("Content-Range", "bytes 5-9/10"), ("ETag", "\"v1\"")],
                b"56789",
            )
        } else {
            reply(200, &[("ETag", "\"v2\"")], b"0123456789")
        }
    });
    let c = client_of(&s, "/");
    let book = Request::book(Address::parse(&s.url("/b.epub")).unwrap(), 1000);
    let d = c
        .open(
            &book,
            Some(&Resume {
                from: 5,
                validator: "\"v1\"".into(),
            }),
        )
        .unwrap();
    assert!(d.resumed);
    assert_eq!(d.total, Some(10));
    assert_eq!(d.validator.as_deref(), Some("\"v1\""));
    drop(d);
    let d = c
        .open(
            &book,
            Some(&Resume {
                from: 5,
                validator: "\"old\"".into(),
            }),
        )
        .unwrap();
    assert!(!d.resumed);
    assert_eq!(d.total, Some(10));
    drop(d);
    // No validator: no range is asked for.
    let before = s.seen().len();
    let d = c
        .open(
            &book,
            Some(&Resume {
                from: 5,
                validator: String::new(),
            }),
        )
        .unwrap();
    assert!(!d.resumed);
    assert!(s.seen()[before].header("range").is_none());
}

#[test]
fn a_position_sync_key_needs_the_yes_over_plain_http_and_stays_home() {
    let other = StandIn::start(|_, _| ok("{}"));
    let other_url = format!("http://other.example:{}/x", other.port());
    let sync = StandIn::start(move |req, _| match req.path.as_str() {
        "/users/auth" => {
            if req.header("x-auth-key") == Some("0123abcd") {
                reply(
                    200,
                    &[("Content-Type", "application/json")],
                    b"{\"authorized\":\"OK\"}",
                )
            } else {
                reply(
                    401,
                    &[("Content-Type", "application/json")],
                    b"{\"code\":2001}",
                )
            }
        }
        "/away" => reply(302, &[("Location", &other_url)], b""),
        "/syncs/progress" => {
            if req.method == "PUT" {
                reply(200, &[("Content-Type", "application/json")], &req.body)
            } else {
                reply(405, &[], b"")
            }
        }
        _ => reply(404, &[], b""),
    });
    let c = client_of(&sync, "").with_hooks(
        vec![("other.example".into(), other.addr)],
        &["other.example"],
        None,
    );
    let check = |key: &str| {
        Request::sync(
            Address::parse(&sync.url("/users/auth")).unwrap(),
            Kind::SyncCheck,
        )
        .secret_header("x-auth-user", Secret::new("ada"))
        .secret_header("x-auth-key", Secret::new(key))
    };
    assert_eq!(
        c.get(&check("0123abcd")).unwrap_err(),
        Failure::PlainHttpNotAllowed
    );
    assert!(sync.seen().is_empty());
    c.allow_plain_http();
    let r = c.get(&check("0123abcd")).unwrap();
    assert_eq!(r.status, 200);
    assert!(c.signed_in());
    assert_eq!(
        sync.seen()[0].header("accept"),
        Some("application/vnd.koreader.v1+json")
    );
    assert_eq!(c.get(&check("ffff")).unwrap_err(), Failure::SignInRefused);
    assert!(!c.signed_in());
    // A place sent with PUT.
    let put = Request::sync(
        Address::parse(&sync.url("/syncs/progress")).unwrap(),
        Kind::SyncPlace,
    )
    .secret_header("x-auth-key", Secret::new("0123abcd"));
    let r = c.put(&put, b"{\"progress\":\"tw:0.5\"}").unwrap();
    assert_eq!(r.body, b"{\"progress\":\"tw:0.5\"}");
    // Neither the key nor the user name follows a redirect to another
    // host: only the plain request headers go there.
    let away = Request::sync(Address::parse(&sync.url("/away")).unwrap(), Kind::SyncPlace)
        .secret_header("x-auth-user", Secret::new("ada"))
        .secret_header("x-auth-key", Secret::new("0123abcd"));
    assert_eq!(c.get(&away).unwrap().status, 200);
    let there = &other.seen()[0];
    assert!(there.header("x-auth-key").is_none());
    assert!(there.header("x-auth-user").is_none());
    let mut names: Vec<&str> = there.headers.iter().map(|(n, _)| n.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["accept", "accept-encoding", "host", "user-agent"]);
}

#[test]
fn a_sign_in_header_never_goes_in_as_a_plain_one() {
    let a = Address::parse("https://books.example/").unwrap();
    for name in ["Authorization", "cookie", "X-Auth-User", "x-auth-key"] {
        let r = Request::new(a.clone(), Kind::Page).header(name, "ada");
        let shown = format!("{r:?}");
        assert!(
            !shown
                .to_ascii_lowercase()
                .contains(&name.to_ascii_lowercase()),
            "{shown}"
        );
    }
    // No debug form shows a header's value.
    let r = Request::sync(a, Kind::SyncCheck)
        .header("X-Note", "plain-value")
        .secret_header("x-auth-user", Secret::new("ada-example"));
    let shown = format!("{r:?}");
    assert!(
        !shown.contains("plain-value") && !shown.contains("ada-example"),
        "{shown}"
    );
}

#[test]
fn a_place_sent_follows_a_redirect_only_within_its_own_origin() {
    let other = StandIn::start(|_, _| ok("{}"));
    let other_url = format!("http://other.example:{}/x", other.port());
    let s = StandIn::start(move |req, _| match req.path.as_str() {
        "/away" => reply(307, &[("Location", &other_url)], b""),
        "/moved" => reply(308, &[("Location", "/here")], b""),
        "/here" => reply(200, &[], &req.body),
        _ => reply(404, &[], b""),
    });
    let c = client_of(&s, "/").with_hooks(
        vec![("other.example".into(), other.addr)],
        &["other.example"],
        None,
    );
    let put = |p: &str| Request::sync(Address::parse(&s.url(p)).unwrap(), Kind::SyncPlace);
    assert_eq!(
        c.put(&put("/away"), b"{\"progress\":\"tw:0.5\"}")
            .unwrap_err(),
        Failure::Failed(Reason::Other)
    );
    assert!(other.seen().is_empty(), "a place went to another host");
    let r = c.put(&put("/moved"), b"{\"p\":1}").unwrap();
    assert_eq!(r.body, b"{\"p\":1}");
    assert_eq!(s.seen().last().unwrap().method, "PUT");
}

#[test]
fn a_secret_address_over_plain_http_waits_for_the_yes_and_never_shows() {
    let s = StandIn::start(|_, _| reply(404, &[], b"gone"));
    let key = Secret::new(s.url("/api/opds/0f3c-secret-key-77"));
    let address = Address::parse_secret(&key).unwrap();
    let c = Client::new(ServerConfig::new("kavita", address.clone())).unwrap();
    let request = Request::page(address, false);
    let refused = c.get(&request).unwrap_err();
    assert_eq!(refused, Failure::PlainHttpNotAllowed);
    assert!(s.seen().is_empty());
    c.allow_plain_http();
    let r = c.get(&request).unwrap();
    assert_eq!(r.failure(), Some(Failure::Failed(Reason::NotThere)));
    // No debug form of anything shows the key.
    for text in [
        format!("{refused:?}"),
        format!("{r:?}"),
        format!("{request:?}"),
        format!("{c:?}"),
        format!("{:?}", r.address),
    ] {
        assert!(!text.contains("secret-key"), "{text}");
    }
}

#[test]
fn a_put_is_never_turned_into_a_get_by_a_redirect() {
    let s = StandIn::start(|_, _| reply(303, &[("Location", "/elsewhere")], b""));
    let c = client_of(&s, "/");
    let put = Request::sync(
        Address::parse(&s.url("/syncs/progress")).unwrap(),
        Kind::SyncPlace,
    );
    assert_eq!(
        c.put(&put, b"{}").unwrap_err(),
        Failure::Failed(Reason::Other)
    );
    assert_eq!(s.seen().len(), 1);
}

#[test]
fn a_closed_port_is_refused_in_words() {
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let a = Address::parse(&format!("http://127.0.0.1:{port}/opds")).unwrap();
    let c = Client::new(ServerConfig::new("gone", a.clone())).unwrap();
    let err = c.get(&Request::page(a, false)).unwrap_err();
    assert!(
        matches!(
            err,
            Failure::Failed(Reason::Refused) | Failure::Failed(Reason::Timeout)
        ),
        "{err:?}"
    );
}

#[test]
fn statuses_map_to_fixed_reasons() {
    let s = StandIn::start(|req, _| match req.path.as_str() {
        "/gone" => reply(410, &[], b""),
        "/fault" => reply(500, &[], b"stack trace with secrets"),
        "/busy" => reply(503, &[("Retry-After", "12")], b""),
        _ => reply(403, &[], b""),
    });
    let c = client_of(&s, "/");
    let r = c.get(&page(&c, "/gone")).unwrap();
    assert_eq!(r.failure(), Some(Failure::Failed(Reason::NotThere)));
    let r = c.get(&page(&c, "/fault")).unwrap();
    assert_eq!(r.failure(), Some(Failure::Failed(Reason::ServerFault)));
    let r = c.get(&page(&c, "/busy")).unwrap();
    assert_eq!(r.retry_after, Some(12));
    let r = c.get(&page(&c, "/forbidden")).unwrap();
    assert_eq!(r.failure(), Some(Failure::Failed(Reason::Other)));
}

#[test]
fn a_certificate_file_that_cannot_be_read_stops_the_client() {
    let mut cfg = ServerConfig::new("home", Address::parse("https://books.example/").unwrap());
    cfg.ca_file = Some(std::path::PathBuf::from("no-such-dir/none.pem"));
    assert_eq!(
        Client::new(cfg).unwrap_err(),
        Failure::Failed(Reason::CertificateUnknown)
    );
}

#[test]
fn content_ranges_are_read() {
    assert_eq!(
        parse_content_range("bytes 5-9/10"),
        Some(ContentRange {
            start: 5,
            end: 9,
            total: Some(10)
        })
    );
    assert_eq!(
        parse_content_range("bytes 0-0/*"),
        Some(ContentRange {
            start: 0,
            end: 0,
            total: None
        })
    );
    assert_eq!(parse_content_range("items 1-2/3"), None);
    assert_eq!(parse_content_range("bytes x-9/10"), None);
    assert_eq!(parse_content_range("bytes 5-x/10"), None);
}

#[test]
fn a_resumed_range_that_is_not_the_rest_of_the_file_is_not_used() {
    let s = StandIn::start(|req, _| match req.path.as_str() {
        "/short-end" => reply(206, &[("Content-Range", "bytes 5-8/10")], b"5678"),
        "/wrong-length" => reply(
            206,
            &[("Content-Range", "bytes 5-9/10"), ("Content-Length", "4")],
            b"5678",
        ),
        "/backwards" => reply(206, &[("Content-Range", "bytes 5-2/10")], b""),
        _ => reply(206, &[("Content-Range", "bytes 5-9/10")], b"56789"),
    });
    let c = client_of(&s, "/");
    let resume = Resume {
        from: 5,
        validator: "\"v1\"".into(),
    };
    for path in ["/short-end", "/wrong-length", "/backwards"] {
        let book = Request::book(Address::parse(&s.url(path)).unwrap(), 1000);
        assert_eq!(
            c.open(&book, Some(&resume)).unwrap_err(),
            Failure::Failed(Reason::Unreadable),
            "{path}"
        );
    }
    let book = Request::book(Address::parse(&s.url("/right")).unwrap(), 1000);
    assert!(c.open(&book, Some(&resume)).unwrap().resumed);
}

#[test]
fn a_download_can_move_to_another_thread() {
    fn is_send<T: Send>() {}
    is_send::<Download>();
    is_send::<Client>();
    fn is_sync<T: Sync>() {}
    is_sync::<Client>();
}

/// A client of `server` (a name and the stand-in it maps to) with more
/// names mapped, and the names counted as public.
fn named_client(server: &str, s: &StandIn, more: &[(&str, &StandIn)], public: &[&str]) -> Client {
    named_client_home(server, s, more, public, false)
}

/// As [`named_client`], with the server's home flag set as given.
fn named_client_home(
    server: &str,
    s: &StandIn,
    more: &[(&str, &StandIn)],
    public: &[&str],
    home: bool,
) -> Client {
    let address = Address::parse(&format!("http://{server}:{}/opds", s.port())).unwrap();
    let mut cfg = ServerConfig::new("books", address);
    assert!(!cfg.home, "a name is never home as written");
    cfg.home = home;
    cfg.gap = Duration::from_millis(1);
    let mut hosts = vec![(server.to_string(), s.addr)];
    hosts.extend(more.iter().map(|(n, x)| (n.to_string(), x.addr)));
    Client::new(cfg).unwrap().with_hooks(hosts, public, None)
}

fn page_at(host: &str, s: &StandIn, path: &str) -> Request {
    Request::page(
        Address::parse(&format!("http://{host}:{}{path}", s.port())).unwrap(),
        false,
    )
}

#[test]
fn a_saved_name_that_resolves_home_is_refused_unless_the_server_is_home() {
    // The catalog's own name answers with a home address (as a hostile
    // catalog's DNS can, pointing at the router). Not a home server:
    // even its own pages are the B4 question.
    let shelf = StandIn::start(|_, _| ok("<feed/>"));
    let router = StandIn::start(|_, _| ok("router page"));
    let c = named_client("shelf.example", &shelf, &[("router.example", &router)], &[]);
    for (host, at, own) in [
        ("shelf.example", &shelf, true),
        ("shelf.example", &router, false),
        ("router.example", &router, false),
        ("127.0.0.1", &router, false),
    ] {
        assert_eq!(
            c.get(&page_at(host, at, "/cgi-bin/config")).unwrap_err(),
            private(host, own),
            "{host}"
        );
    }
    // The links' yes never answers the server's own question.
    c.allow_private_links();
    assert_eq!(
        c.get(&page_at("shelf.example", &shelf, "/opds"))
            .unwrap_err(),
        private("shelf.example", true)
    );
    assert!(shelf.seen().is_empty() && router.seen().is_empty());
}

#[test]
fn the_servers_yes_never_allows_links() {
    let shelf = StandIn::start(|_, _| ok("<feed/>"));
    let router = StandIn::start(|_, _| ok("router page"));
    let c = named_client("shelf.example", &shelf, &[("router.example", &router)], &[]);
    let own = page_at("shelf.example", &shelf, "/opds");
    assert_eq!(c.get(&own).unwrap_err(), private("shelf.example", true));
    c.allow_home_server();
    assert_eq!(c.get(&own).unwrap().status, 200);
    for host in ["router.example", "127.0.0.1"] {
        assert_eq!(
            c.get(&page_at(host, &router, "/x")).unwrap_err(),
            private(host, false),
            "{host}"
        );
    }
    assert!(router.seen().is_empty());
    c.allow_private_links();
    assert_eq!(
        c.get(&page_at("router.example", &router, "/x"))
            .unwrap()
            .body,
        b"router page"
    );
}

/// The B4 failure for `host`, the server's own request or not.
fn private(host: &str, own_server: bool) -> Failure {
    Failure::PrivateAddress {
        host: host.into(),
        own_server,
    }
}

#[test]
fn a_home_server_reaches_only_its_own_origin_unasked() {
    // The reader said yes for this server: its own origin loads; another
    // port of the same name, or another home host, still asks.
    let shelf = StandIn::start(|_, _| ok("<feed/>"));
    let router = StandIn::start(|_, _| ok("router page"));
    let c = named_client_home(
        "shelf.example",
        &shelf,
        &[("router.example", &router)],
        &[],
        true,
    );
    assert_eq!(
        c.get(&page_at("shelf.example", &shelf, "/opds"))
            .unwrap()
            .status,
        200
    );
    for host in ["shelf.example", "router.example", "127.0.0.1"] {
        assert_eq!(
            c.get(&page_at(host, &router, "/cgi-bin/config"))
                .unwrap_err(),
            private(host, false),
            "{host}"
        );
    }
    assert!(router.seen().is_empty(), "the router was reached");
}

#[test]
fn the_saved_names_answer_is_checked_again_on_every_call() {
    // Public at first, then the same name answers with a home address.
    let shelf = StandIn::start(|_, _| ok("<feed/>"));
    let c = named_client("shelf.example", &shelf, &[], &["shelf.example"]);
    let own = page_at("shelf.example", &shelf, "/opds");
    assert_eq!(c.get(&own).unwrap().status, 200);
    c.public_hosts().lock().unwrap().clear();
    assert_eq!(c.get(&own).unwrap_err(), private("shelf.example", true));
    assert_eq!(shelf.seen().len(), 1);
}

#[test]
fn a_book_whose_answer_head_never_ends_stops() {
    let s = StandIn::start(|_, _| Answer::SlowHead {
        every: Duration::from_millis(200),
    });
    let c = client_of(&s, "/opds").with_head_limit(Duration::from_secs(1));
    let started = Instant::now();
    let r = Request::book(Address::parse(&s.url("/b.epub")).unwrap(), 1000);
    assert_eq!(
        c.open(&r, None).unwrap_err(),
        Failure::Failed(Reason::Timeout)
    );
    assert!(started.elapsed() < Duration::from_secs(4));
}

#[test]
fn a_home_catalog_asks_before_another_home_address() {
    let home = StandIn::start(|_, _| ok("<feed/>"));
    let nas = StandIn::start(|_, _| ok("nas"));
    let nas_port = nas.port();
    let first = StandIn::start(move |req, _| match req.path.as_str() {
        "/to-nas" => reply(
            302,
            &[("Location", &format!("http://nas.example:{nas_port}/x"))],
            b"",
        ),
        _ => ok("<feed/>"),
    });
    // The saved server is a home address written out.
    let c = client_of(&first, "/opds").with_hooks(
        vec![
            ("nas.example".into(), nas.addr),
            ("localhost".into(), home.addr),
        ],
        &[],
        None,
    );
    assert_eq!(c.get(&page(&c, "/opds")).unwrap().status, 200);
    assert_eq!(
        c.get(&page(&c, "/to-nas")).unwrap_err(),
        private("nas.example", false)
    );
    let link = Request::page(
        Address::parse(&format!("http://localhost:{}/opds", home.port())).unwrap(),
        false,
    );
    assert_eq!(c.get(&link).unwrap_err(), private("localhost", false));
    assert!(nas.seen().is_empty() && home.seen().is_empty());
    c.allow_private_links();
    assert_eq!(c.get(&page(&c, "/to-nas")).unwrap().body, b"nas");
}

#[test]
fn a_public_hop_of_a_redirect_never_leads_home_unasked() {
    // Home catalog, then a public host, then back into the home network.
    let nas = StandIn::start(|_, _| ok("nas"));
    let nas_port = nas.port();
    let cdn = StandIn::start(move |_, _| {
        reply(
            302,
            &[("Location", &format!("http://nas.example:{nas_port}/x"))],
            b"",
        )
    });
    let cdn_port = cdn.port();
    let home = StandIn::start(move |_, _| {
        reply(
            302,
            &[("Location", &format!("http://cdn.example:{cdn_port}/b"))],
            b"",
        )
    });
    let c = client_of(&home, "/opds").with_hooks(
        vec![
            ("cdn.example".into(), cdn.addr),
            ("nas.example".into(), nas.addr),
        ],
        &["cdn.example"],
        None,
    );
    assert_eq!(
        c.get(&page(&c, "/opds")).unwrap_err(),
        private("nas.example", false)
    );
    assert_eq!(cdn.seen().len(), 1);
    assert!(nas.seen().is_empty());
}

#[test]
fn an_answer_that_turns_private_between_two_calls_is_checked_again() {
    let shelf = StandIn::start(|_, _| ok("<feed/>"));
    let cdn = StandIn::start(|_, _| ok("book"));
    let c = named_client(
        "books.example",
        &shelf,
        &[("cdn.example", &cdn)],
        &["books.example", "cdn.example"],
    );
    let link = page_at("cdn.example", &cdn, "/b.epub");
    assert_eq!(c.get(&link).unwrap().body, b"book");
    // The name now answers with a home address.
    c.public_hosts()
        .lock()
        .unwrap()
        .retain(|h| h != "cdn.example");
    assert_eq!(c.get(&link).unwrap_err(), private("cdn.example", false));
    assert_eq!(cdn.seen().len(), 1);
}

#[test]
fn a_name_not_mapped_in_a_test_is_never_looked_up() {
    let a = Address::parse("http://not-mapped.example/opds").unwrap();
    let c = Client::new(ServerConfig::new("nowhere", a.clone())).unwrap();
    let started = Instant::now();
    assert_eq!(
        c.get(&Request::page(a, false)).unwrap_err(),
        Failure::Failed(Reason::NameNotFound)
    );
    assert!(started.elapsed() < Duration::from_secs(2));
}

/// The key of the Kavita-like server in the key tests.
const KEY: &str = "0f3c9a77-made-up-key";

#[test]
fn a_key_in_an_http_link_asks_first_and_never_leaves_its_host_and_port() {
    let s = StandIn::start(|_, _| ok("book"));
    let p = s.port();
    let elsewhere = StandIn::start(|_, _| ok("book"));
    let q = elsewhere.port();
    let server = Secret::new(format!("https://kavita.example:{p}/api/opds/{KEY}/"));
    let mut cfg = ServerConfig::new("kavita", Address::parse_secret(&server).unwrap());
    cfg.gap = Duration::from_millis(1);
    let c = Client::new(cfg).unwrap().with_hooks(
        vec![
            ("kavita.example".into(), s.addr),
            ("cdn.example".into(), elsewhere.addr),
        ],
        &["kavita.example", "cdn.example"],
        None,
    );
    let link = |text: String| Request::book(Address::parse(&text).unwrap(), 1000);
    // The same host and port over http: the key's question (B3) first,
    // then the plain link's (R4).
    let same = link(format!(
        "http://kavita.example:{p}/api/opds/{KEY}/series/3/download"
    ));
    assert_eq!(
        c.open(&same, None).unwrap_err(),
        Failure::PlainHttpNotAllowed
    );
    c.allow_plain_http();
    assert_eq!(
        c.open(&same, None).unwrap_err(),
        Failure::PlainLinkNotAllowed
    );
    c.allow_plain_links();
    assert!(s.seen().is_empty());
    let mut d = c.open(&same, None).unwrap();
    let mut buf = [0u8; 8];
    assert_eq!(d.read(&mut buf).unwrap(), 4);
    drop(d);
    assert_eq!(s.seen().len(), 1);
    // Another port of the host, or another host: never, in any spelling.
    let upper = KEY.to_ascii_uppercase();
    let encoded: String = KEY.bytes().map(|b| format!("%{b:02X}")).collect();
    for text in [
        format!("http://kavita.example:{q}/api/opds/{KEY}/b"),
        format!("https://kavita.example:{q}/api/opds/{KEY}/b"),
        format!("http://cdn.example:{q}/api/opds/{KEY}/b"),
        format!("http://cdn.example:{q}/get?k={upper}"),
        format!("http://cdn.example:{q}/{encoded}"),
    ] {
        assert_eq!(
            c.open(&link(text.clone()), None).unwrap_err(),
            Failure::KeyElsewhere,
            "{text}"
        );
    }
    assert!(elsewhere.seen().is_empty(), "the key left its host");
    // Another host without the key is an ordinary link.
    let plain = link(format!("http://cdn.example:{q}/covers/3.jpg"));
    assert!(c.open(&plain, None).is_ok());
    assert_eq!(elsewhere.seen().len(), 1);
}

#[test]
fn a_redirect_never_carries_the_key_to_another_host() {
    let elsewhere = StandIn::start(|_, _| ok("x"));
    let q = elsewhere.port();
    let s = StandIn::start(move |_, _| {
        reply(
            302,
            &[("Location", &format!("http://cdn.example:{q}/opds/{KEY}/x"))],
            b"",
        )
    });
    let server = Secret::new(s.url(&format!("/opds/{KEY}/")));
    let mut cfg = ServerConfig::new("kavita", Address::parse_secret(&server).unwrap());
    cfg.gap = Duration::from_millis(1);
    cfg.plain_http_allowed = true;
    let c = Client::new(cfg).unwrap().with_hooks(
        vec![("cdn.example".into(), elsewhere.addr)],
        &["cdn.example"],
        None,
    );
    let r = Request::page(c.server().clone(), false);
    assert_eq!(c.get(&r).unwrap_err(), Failure::KeyElsewhere);
    assert!(elsewhere.seen().is_empty());
}

/// A client of a secret server address mapped to `s`, with
/// `cdn.example` mapped to `cdn`; both public.
fn keyed_client(text: String, s: &StandIn, cdn: &StandIn, key: Option<&str>) -> Client {
    let mut cfg = ServerConfig::new("kavita", Address::parse_secret(&Secret::new(text)).unwrap());
    cfg.gap = Duration::from_millis(1);
    cfg.key = key.map(Secret::new);
    Client::new(cfg).unwrap().with_hooks(
        vec![
            ("kavita.example".into(), s.addr),
            ("cdn.example".into(), cdn.addr),
        ],
        &["kavita.example", "cdn.example"],
        None,
    )
}

#[test]
fn a_key_in_the_middle_of_the_path_or_in_a_query_is_found() {
    let s = StandIn::start(|_, _| ok("book"));
    let p = s.port();
    let cdn = StandIn::start(|_, _| ok("cover"));
    let q = cdn.port();
    for server in [
        format!("https://kavita.example:{p}/api/{KEY}/opds"),
        format!("https://kavita.example:{p}/opds?page=1&apiKey={KEY}"),
    ] {
        let c = keyed_client(server.clone(), &s, &cdn, None);
        for text in [
            format!("https://cdn.example:{q}/x/{KEY}/b.epub"),
            format!("https://cdn.example:{q}/b.epub?k={KEY}"),
        ] {
            let link = Request::book(Address::parse(&text).unwrap(), 1000);
            assert_eq!(
                c.open(&link, None).unwrap_err(),
                Failure::KeyElsewhere,
                "{server} {text}"
            );
        }
        // The key over plain http to its own host asks first (B3).
        let plain = Request::book(
            Address::parse(&format!("http://kavita.example:{p}/api/{KEY}/b")).unwrap(),
            1000,
        );
        assert_eq!(
            c.open(&plain, None).unwrap_err(),
            Failure::PlainHttpNotAllowed
        );
    }
    assert!(cdn.seen().is_empty() && s.seen().is_empty());
}

#[test]
fn an_unmarked_query_key_is_found_in_every_form() {
    let s = StandIn::start(|_, _| ok("book"));
    let p = s.port();
    let cdn = StandIn::start(|_, _| ok("cover"));
    let q = cdn.port();
    // A key holding a plus sign.
    let c = keyed_client(
        format!("https://kavita.example:{p}/opds?apikey=Ab+cd9Ef0"),
        &s,
        &cdn,
        None,
    );
    let link = |t: String| Request::book(Address::parse(&t).unwrap(), 1000);
    assert_eq!(
        c.open(
            &link(format!("https://cdn.example:{q}/b.epub?apikey=Ab+cd9Ef0")),
            None
        )
        .unwrap_err(),
        Failure::KeyElsewhere
    );
    // A bare query: its own host over http asks the key's question (B3),
    // not only the plain link's (R4).
    let c = keyed_client(
        format!("https://kavita.example:{p}/catalogue/opds?0f3c9a77abcdef"),
        &s,
        &cdn,
        None,
    );
    assert_eq!(
        c.open(
            &link(format!(
                "http://kavita.example:{p}/catalogue/dl?0f3c9a77abcdef"
            )),
            None
        )
        .unwrap_err(),
        Failure::PlainHttpNotAllowed
    );
    // A key percent-encoded in the saved address, plain in the link.
    let c = keyed_client(
        format!("https://kavita.example:{p}/opds?k=made%2Dup%2Dkey99"),
        &s,
        &cdn,
        None,
    );
    assert_eq!(
        c.open(
            &link(format!("https://cdn.example:{q}/made-up-key99")),
            None
        )
        .unwrap_err(),
        Failure::KeyElsewhere
    );
    assert!(s.seen().is_empty() && cdn.seen().is_empty());
}

#[test]
fn a_marked_key_is_the_only_one_looked_for() {
    let s = StandIn::start(|_, _| ok("book"));
    let p = s.port();
    let cdn = StandIn::start(|_, _| ok("cover"));
    let q = cdn.port();
    let server = format!("https://kavita.example:{p}/api/{KEY}/catalogs");
    // Unmarked, every long part counts, so a link holding "catalogs"
    // to another host is refused too (fail closed).
    let c = keyed_client(server.clone(), &s, &cdn, None);
    let other = Request::book(
        Address::parse(&format!("http://cdn.example:{q}/catalogs/1.jpg")).unwrap(),
        1000,
    );
    assert_eq!(c.open(&other, None).unwrap_err(), Failure::KeyElsewhere);
    // Marked, only the key itself.
    let c = keyed_client(server, &s, &cdn, Some(KEY));
    c.allow_plain_links();
    assert!(c.open(&other, None).is_ok());
    let keyed = Request::book(
        Address::parse(&format!("https://cdn.example:{q}/{KEY}")).unwrap(),
        1000,
    );
    assert_eq!(c.open(&keyed, None).unwrap_err(), Failure::KeyElsewhere);
    assert_eq!(cdn.seen().len(), 1);
}

/// A server over plain HTTP that asks for Basic only.
#[test]
fn basic_after_digest_over_plain_http_is_refused() {
    let s = basic_server();
    let c = client_with(&s, "/opds", |cfg| {
        cfg.credentials = creds("ada", "right-pw");
        cfg.plain_http_allowed = true;
        cfg.digest_used = true;
    });
    assert_eq!(
        c.get(&page(&c, "/opds")).unwrap_err(),
        Failure::WeakerSignIn
    );
    assert!(s.seen().iter().all(|r| r.header("authorization").is_none()));
    // A Digest sign-in is remembered for the app to save.
    let s = digest_server(false);
    let c = client_with(&s, "/opds", |cfg| {
        cfg.credentials = creds("ada", "right-pw");
        cfg.plain_http_allowed = true;
    });
    assert!(!c.digest_used());
    c.get(&page(&c, "/opds")).unwrap();
    assert!(c.digest_used());
}

#[test]
fn a_stale_digest_nonce_after_basic_is_a_refusal_not_a_retry() {
    let s = StandIn::start(|_, _| {
        reply(
            401,
            &[(
                "WWW-Authenticate",
                "Digest realm=\"r\", nonce=\"n2\", qop=\"auth\", stale=true",
            )],
            b"",
        )
    });
    let c = client_with(&s, "/", |cfg| {
        cfg.credentials = creds("ada", "pw");
        cfg.plain_http_allowed = true;
        cfg.basic_first = true;
    });
    assert_eq!(c.get(&page(&c, "/")).unwrap_err(), Failure::SignInRefused);
    assert_eq!(s.seen().len(), 1);
}

/// A head and a body sent with no length: the end is the close.
fn close_delimited(body: &[u8]) -> Answer {
    let mut bytes = b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_vec();
    bytes.extend_from_slice(body);
    Answer::Raw(bytes)
}

/// The same body in chunks of 100 bytes.
fn chunked(body: &[u8]) -> Answer {
    let mut bytes =
        b"HTTP/1.1 200 OK\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
    for part in body.chunks(100) {
        bytes.extend_from_slice(format!("{:x}\r\n", part.len()).as_bytes());
        bytes.extend_from_slice(part);
        bytes.extend_from_slice(b"\r\n");
    }
    bytes.extend_from_slice(b"0\r\n\r\n");
    Answer::Raw(bytes)
}

#[test]
fn a_body_with_no_length_is_counted_as_it_is_read() {
    let big = vec![b'x'; 2000];
    let s = StandIn::start(move |req, _| match req.path.as_str() {
        "/close" => close_delimited(&big),
        "/chunked" => chunked(&big),
        "/small-chunked" => chunked(&big[..500]),
        _ => reply(404, &[], b""),
    });
    let c = client_of(&s, "/");
    for path in ["/close", "/chunked"] {
        let book = Request::book(Address::parse(&s.url(path)).unwrap(), 1000);
        let mut d = c.open(&book, None).unwrap();
        let mut buf = [0u8; 256];
        let err = loop {
            match d.read(&mut buf) {
                Ok(0) => panic!("{path}: read past the limit to the end"),
                Ok(_) => {}
                Err(e) => break e,
            }
        };
        assert_eq!(err, Failure::Failed(Reason::TooLarge), "{path}");
        drop(d);
        let whole = Request::new(
            Address::parse(&s.url(path)).unwrap(),
            Kind::Book { limit: 1500 },
        );
        assert_eq!(
            c.get(&whole).unwrap_err(),
            Failure::Failed(Reason::TooLarge),
            "{path}"
        );
    }
    let small = Request::new(
        Address::parse(&s.url("/small-chunked")).unwrap(),
        Kind::Book { limit: 1500 },
    );
    assert_eq!(c.get(&small).unwrap().body.len(), 500);
}

#[test]
fn a_book_that_drips_too_slowly_stops() {
    let s = StandIn::start(|_, _| Answer::Drip {
        length: 1000,
        every: Duration::from_millis(40),
    });
    let c = client_of(&s, "/").with_rate_window(Duration::from_millis(400));
    let book = Request::book(Address::parse(&s.url("/b.epub")).unwrap(), 10_000);
    let mut d = c.open(&book, None).unwrap();
    let mut buf = [0u8; 64];
    let started = Instant::now();
    let err = loop {
        match d.read(&mut buf) {
            Ok(0) => panic!("ended"),
            Ok(_) => {}
            Err(e) => break e,
        }
    };
    assert_eq!(err, Failure::Failed(Reason::Stalled));
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn escape_stops_a_blocked_read_within_about_a_second() {
    let s = StandIn::start(|_, _| Answer::Stall {
        length: 100,
        part: b"0123456789".to_vec(),
    });
    // The real idle time of a book, 120 seconds: only the flag stops it.
    let c = client_of(&s, "/");
    let stop = Arc::new(AtomicBool::new(false));
    let book =
        Request::book(Address::parse(&s.url("/b.epub")).unwrap(), 1000).cancel(Arc::clone(&stop));
    let mut d = c.open(&book, None).unwrap();
    let mut buf = [0u8; 64];
    assert_eq!(d.read(&mut buf).unwrap(), 10);
    let flag = Arc::clone(&stop);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    let started = Instant::now();
    assert_eq!(d.read(&mut buf).unwrap_err(), Failure::Stopped);
    assert!(
        started.elapsed() < Duration::from_millis(1800),
        "{:?}",
        started.elapsed()
    );
}

/// A certificate authority made for one test, and leaves it signs.
struct TestCa {
    issuer: rcgen::CertifiedIssuer<'static, rcgen::KeyPair>,
}

impl TestCa {
    fn new() -> TestCa {
        let mut params = rcgen::CertificateParams::new(Vec::<String>::new()).unwrap();
        params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        params
            .distinguished_name
            .push(rcgen::DnType::CommonName, "Test shelf authority");
        let issuer =
            rcgen::CertifiedIssuer::self_signed(params, rcgen::KeyPair::generate().unwrap())
                .unwrap();
        TestCa { issuer }
    }

    /// The authority's certificate, as a certificate file.
    fn pem(&self) -> String {
        self.issuer.pem()
    }

    /// A server set up with a leaf for `name`, expired or not.
    fn server(&self, name: &str, expired: bool) -> Arc<rustls::ServerConfig> {
        use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
        let key = rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(vec![name.to_string()]).unwrap();
        if expired {
            params.not_before = rcgen::date_time_ymd(2019, 1, 1);
            params.not_after = rcgen::date_time_ymd(2020, 1, 1);
        }
        let leaf = params.signed_by(&key, &*self.issuer).unwrap();
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![leaf.der().clone()],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
            )
            .unwrap();
        Arc::new(config)
    }
}

/// A client of `https://books.example:PORT/opds` mapped to `s`, with the
/// certificate file given, and `cdn.example` mapped to `cdn`; both names
/// count as public.
fn tls_client(s: &StandIn, ca_file: Option<std::path::PathBuf>, cdn: Option<&StandIn>) -> Client {
    let address = Address::parse(&format!("https://books.example:{}/opds", s.port())).unwrap();
    let mut cfg = ServerConfig::new("tls", address);
    cfg.gap = Duration::from_millis(1);
    cfg.ca_file = ca_file;
    cfg.credentials = creds("ada", "pw");
    cfg.basic_first = true;
    let mut hosts = vec![("books.example".to_string(), s.addr)];
    if let Some(c) = cdn {
        hosts.push(("cdn.example".to_string(), c.addr));
    }
    Client::new(cfg)
        .unwrap()
        .with_hooks(hosts, &["books.example", "cdn.example"], None)
}

#[test]
fn tls_checks_the_certificate_and_a_certificate_file_trusts_its_own_server_only() {
    let ca = TestCa::new();
    let dir = tempfile::tempdir().unwrap();
    let ca_file = dir.path().join("shelf-ca.pem");
    std::fs::write(&ca_file, ca.pem()).unwrap();
    let good = StandIn::start_tls(ca.server("books.example", false), |_, _| ok("<feed/>"));
    let at = |_: &Client, s: &StandIn| {
        Request::page(
            Address::parse(&format!("https://books.example:{}/opds", s.port())).unwrap(),
            false,
        )
    };

    // No certificate file: the bundled roots do not know the authority,
    // and nothing, the sign-in included, reaches the server.
    let c = tls_client(&good, None, None);
    assert_eq!(
        c.get(&at(&c, &good)).unwrap_err(),
        Failure::Failed(Reason::CertificateUnknown)
    );
    assert!(good.seen().is_empty());

    // With it, the page loads over TLS.
    let c = tls_client(&good, Some(ca_file.clone()), None);
    let r = c.get(&at(&c, &good)).unwrap();
    assert_eq!(r.body, b"<feed/>");
    assert_eq!(good.seen().len(), 1);

    // The file's authority still has the host name checked.
    let wrong = StandIn::start_tls(ca.server("other.example", false), |_, _| ok("x"));
    let c = tls_client(&wrong, Some(ca_file.clone()), None);
    assert_eq!(
        c.get(&at(&c, &wrong)).unwrap_err(),
        Failure::Failed(Reason::CertificateHost)
    );
    assert!(wrong.seen().is_empty());

    // An expired certificate.
    let old = StandIn::start_tls(ca.server("books.example", true), |_, _| ok("x"));
    let c = tls_client(&old, Some(ca_file.clone()), None);
    assert_eq!(
        c.get(&at(&c, &old)).unwrap_err(),
        Failure::Failed(Reason::CertificateExpired)
    );
    assert!(old.seen().is_empty());

    // Another origin served by the same authority is not trusted: the
    // file is for its own server only.
    let cdn = StandIn::start_tls(ca.server("cdn.example", false), |_, _| ok("book"));
    let c = tls_client(&good, Some(ca_file), Some(&cdn));
    let link = Request::book(
        Address::parse(&format!("https://cdn.example:{}/b.epub", cdn.port())).unwrap(),
        1000,
    );
    assert_eq!(
        c.open(&link, None).unwrap_err(),
        Failure::Failed(Reason::CertificateUnknown)
    );
    assert!(cdn.seen().is_empty());
}
