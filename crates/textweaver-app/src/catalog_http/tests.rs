//! The client against stand-in servers in this process, on the loopback
//! address, on ports the system picks. Nothing here reaches any network:
//! every host name a test uses is mapped to a stand-in before any lookup
//! (`Hooks`), and `.example` names are never looked up.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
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
                std::thread::spawn(move || serve(stream, &handler, &log));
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

fn serve(mut stream: TcpStream, handler: &Handler, log: &Arc<Mutex<Vec<Seen>>>) {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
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
    .with_hooks(vec![("other.example".into(), other.addr)], &[], None);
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
            Failure::PrivateAddress { host: host.into() },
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
fn a_home_server_may_lead_to_other_home_addresses() {
    let second = StandIn::start(|_, _| ok("second"));
    let url = second.url("/b");
    let first = StandIn::start(move |_, _| reply(302, &[("Location", &url)], b""));
    let c = client_of(&first, "/opds");
    assert_eq!(c.get(&page(&c, "/opds")).unwrap().body, b"second");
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
    let c = client_of(&sync, "").with_hooks(vec![("other.example".into(), other.addr)], &[], None);
    let check = |key: &str| {
        Request::sync(
            Address::parse(&sync.url("/users/auth")).unwrap(),
            Kind::SyncCheck,
        )
        .header("x-auth-user", "ada")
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
    // The key never follows a redirect to another host.
    let away = Request::sync(Address::parse(&sync.url("/away")).unwrap(), Kind::SyncPlace)
        .secret_header("x-auth-key", Secret::new("0123abcd"));
    assert_eq!(c.get(&away).unwrap().status, 200);
    assert!(other.seen()[0].header("x-auth-key").is_none());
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
    assert_eq!(parse_content_range("bytes 5-9/10"), Some((5, Some(10))));
    assert_eq!(parse_content_range("bytes 0-0/*"), Some((0, None)));
    assert_eq!(parse_content_range("items 1-2/3"), None);
    assert_eq!(parse_content_range("bytes x-9/10"), None);
}

#[test]
fn a_download_can_move_to_another_thread() {
    fn is_send<T: Send>() {}
    is_send::<Download>();
    is_send::<Client>();
    fn is_sync<T: Sync>() {}
    is_sync::<Client>();
}
