//! Downloads against a stand-in catalog in this process, on the loopback
//! address, on a port the system picks. Nothing here reaches any network
//! or the system's password store: secrets go to the in-memory credential
//! store, and every file is made in a temporary folder of the test's own
//! (under the build's own temporary folder), never in a real library.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use textweaver_keymap::ActionId;
use textweaver_store::{CatalogServer, Paths};

use super::{Pending, State, record};
use crate::app::{App, AppConfig, ListKind};
use crate::command::{Command, Confirm};
use crate::list_model::ListKey;

/// A request as the stand-in saw it.
#[derive(Clone, Debug, Default)]
struct Req {
    path: String,
    auth: Option<String>,
    range: Option<String>,
    if_range: Option<String>,
}

/// What the stand-in answers.
#[derive(Clone)]
struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    /// Only this many bytes of the body are sent, then the connection
    /// closes (a broken download).
    cut: Option<usize>,
    /// A wait after each 16 KiB sent.
    pace: Duration,
}

impl Reply {
    fn ok(content_type: &str, body: Vec<u8>) -> Reply {
        Reply {
            status: 200,
            headers: vec![("Content-Type".into(), content_type.into())],
            body,
            cut: None,
            pace: Duration::ZERO,
        }
    }

    fn header(mut self, name: &str, value: &str) -> Reply {
        self.headers.push((name.into(), value.into()));
        self
    }
}

type Routes = Arc<dyn Fn(&Req) -> Option<Reply> + Send + Sync>;

/// A stand-in catalog and book server: one connection per request.
struct StandIn {
    port: u16,
    seen: Arc<Mutex<Vec<Req>>>,
}

impl StandIn {
    fn start(routes: impl Fn(&Req) -> Option<Reply> + Send + Sync + 'static) -> StandIn {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let routes: Routes = Arc::new(routes);
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let routes = Arc::clone(&routes);
                let log = Arc::clone(&log);
                std::thread::spawn(move || serve(stream, &routes, &log));
            }
        });
        StandIn { port, seen }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{}", self.port, path)
    }

    fn requests(&self) -> Vec<Req> {
        self.seen.lock().unwrap().clone()
    }

    /// The requests for books (paths under /get).
    fn gets(&self) -> Vec<Req> {
        self.requests()
            .into_iter()
            .filter(|r| r.path.starts_with("/get"))
            .collect()
    }
}

fn serve(mut stream: std::net::TcpStream, routes: &Routes, log: &Arc<Mutex<Vec<Req>>>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    let end = loop {
        if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => data.extend_from_slice(&buf[..n]),
        }
    };
    let head = String::from_utf8_lossy(&data[..end]).to_string();
    let mut lines = head.split("\r\n");
    let path = lines
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .unwrap_or("")
        .to_owned();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_owned()))
        .collect();
    let get = |name: &str| {
        headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
    };
    let req = Req {
        path,
        auth: get("authorization"),
        range: get("range"),
        if_range: get("if-range"),
    };
    log.lock().unwrap().push(req.clone());
    let reply = routes(&req).unwrap_or(Reply {
        status: 404,
        headers: Vec::new(),
        body: Vec::new(),
        cut: None,
        pace: Duration::ZERO,
    });
    let mut out = format!(
        "HTTP/1.1 {} Answer\r\nConnection: close\r\nContent-Length: {}\r\n",
        reply.status,
        reply.body.len()
    );
    for (n, v) in &reply.headers {
        out.push_str(&format!("{n}: {v}\r\n"));
    }
    out.push_str("\r\n");
    if stream.write_all(out.as_bytes()).is_err() {
        return;
    }
    let body = &reply.body[..reply.cut.unwrap_or(reply.body.len()).min(reply.body.len())];
    for chunk in body.chunks(16 * 1024) {
        if stream.write_all(chunk).is_err() {
            return;
        }
        let _ = stream.flush();
        std::thread::sleep(reply.pace);
    }
}

/// A book's file, answering a range asked for with `validator`.
fn file(req: &Req, content_type: &str, body: &[u8], validator: Option<&str>) -> Reply {
    let from = req
        .range
        .as_deref()
        .and_then(|r| r.strip_prefix("bytes="))
        .and_then(|r| r.strip_suffix('-'))
        .and_then(|n| n.parse::<usize>().ok());
    let same = validator.is_some() && req.if_range.as_deref() == validator;
    let mut reply = match from {
        Some(from) if same && from < body.len() => {
            let mut r = Reply::ok(content_type, body[from..].to_vec());
            r.status = 206;
            r.header(
                "Content-Range",
                &format!("bytes {from}-{}/{}", body.len() - 1, body.len()),
            )
        }
        _ => Reply::ok(content_type, body.to_vec()),
    };
    if let Some(v) = validator {
        reply = reply.header("ETag", v);
    }
    reply
}

const FEED_HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<id>urn:example:feed</id><updated>2026-12-01T00:00:00Z</updated><title>Example Library</title>"#;

/// A book entry: its title (XML text), author, link, type and length.
fn entry(n: usize, title: &str, author: &str, href: &str, ty: &str, length: Option<u64>) -> String {
    let length = length
        .map(|l| format!(r#" length="{l}""#))
        .unwrap_or_default();
    format!(
        r#"<entry><title>{title}</title><id>urn:example:book{n}</id><updated>2026-12-01T00:00:00Z</updated>
<author><name>{author}</name></author>
<link rel="http://opds-spec.org/acquisition" href="{href}" type="{ty}"{length}/></entry>"#
    )
}

fn feed(entries: &str) -> Reply {
    Reply::ok(
        "application/atom+xml;profile=opds-catalog",
        format!("{FEED_HEAD}{entries}</feed>").into_bytes(),
    )
}

/// Plain text that sniffs as text.
fn text_body(size: usize) -> Vec<u8> {
    let line = b"Call me Ishmael. Some years ago, never mind how long.\n";
    line.iter().copied().cycle().take(size).collect()
}

fn server(name: &str, catalog: &str) -> CatalogServer {
    CatalogServer {
        name: name.into(),
        catalog: catalog.into(),
        ..CatalogServer::default()
    }
}

/// A test app with `servers`, its data in a temporary folder of its own.
fn app_with(servers: &[(&str, CatalogServer)]) -> (App, tempfile::TempDir) {
    textweaver_components::fake::memory_credentials();
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(AppConfig::for_tests());
    app.paths = Some(Paths::under(dir.path()));
    for (id, s) in servers {
        app.settings
            .catalogs
            .servers
            .insert((*id).to_owned(), s.clone());
        app.catalog_bind_addresses(id);
    }
    (app, dir)
}

fn key(app: &mut App, k: ListKey) {
    app.dispatch(Command::ListKey(k));
}

fn items(app: &App) -> Vec<String> {
    app.list_model()
        .map(|l| l.items.clone())
        .unwrap_or_default()
}

/// Runs the tick until no catalog request and no download is under way.
fn settle(app: &mut App) {
    let start = Instant::now();
    loop {
        app.tick(Instant::now());
        let busy = app.catalog_job_running()
            || app
                .catalog_downloads
                .items
                .iter()
                .any(|i| matches!(i.state, State::Running(_) | State::Waiting));
        if !busy {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "never ended: {}",
            app.status_text()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Runs the tick until `done` holds.
fn until(app: &mut App, done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while !done(app) {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "never came: {}",
            app.status_text()
        );
        std::thread::sleep(Duration::from_millis(5));
        app.tick(Instant::now());
    }
}

fn enter_on(app: &mut App, text: &str) {
    let i = items(app)
        .iter()
        .position(|t| t.starts_with(text))
        .unwrap_or_else(|| panic!("no row {text}: {:?}", items(app)));
    if let Some(l) = app.list_model.as_mut() {
        l.selected = i;
    }
    key(app, ListKey::Enter);
    let start = Instant::now();
    while app.catalog_job_running() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
        app.tick(Instant::now());
    }
}

/// Opens server `name` from Catalogs, then the book `book`.
fn open_book(app: &mut App, name: &str, book: &str) {
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(app, name);
    enter_on(app, book);
}

/// The files a folder holds, by name, its own `.textweaver` left out.
fn books_in(folder: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(folder)
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n != record::OWN_DIR)
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// Every file under `dir`, at any depth.
fn every_file(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p);
            }
        }
    }
    out
}

fn folder_of(dir: &tempfile::TempDir, id: &str) -> PathBuf {
    dir.path().join("data").join("catalog-books").join(id)
}

fn states(app: &App) -> Vec<String> {
    app.catalog_downloads
        .items
        .iter()
        .map(|i| match &i.state {
            State::Waiting => "waiting".to_owned(),
            State::Asking(p) => format!("asking: {p:?}"),
            State::Held => "held".to_owned(),
            State::Running(_) => "running".to_owned(),
            State::Done(_) => "done".to_owned(),
            State::Saved(_) => "saved".to_owned(),
            State::Failed(m) => format!("failed: {m}"),
            State::Stale => "stale".to_owned(),
            State::Stopped => "stopped".to_owned(),
        })
        .collect()
}

/// A one-book catalog: `ty` offered at /get/1, `reply` for the book.
fn one_book(
    title: &str,
    ty: &'static str,
    length: Option<u64>,
    reply: impl Fn(&Req) -> Reply + Send + Sync + 'static,
) -> StandIn {
    let entries = entry(1, title, "Herman Melville", "/get/1", ty, length);
    StandIn::start(move |req| match req.path.as_str() {
        "/opds" => Some(feed(&entries)),
        "/get/1" => Some(reply(req)),
        _ => None,
    })
}

#[test]
fn a_book_downloads_under_its_own_name_opens_and_is_recorded() {
    let body = text_body(40_000);
    let served = body.clone();
    let s = one_book("Moby-Dick", "text/plain", None, move |req| {
        file(req, "text/plain", &served, None).header(
            "Content-Disposition",
            "attachment; filename=\"server-name.txt\"",
        )
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_book(&mut app, "Example Library", "Moby-Dick");
    enter_on(&mut app, "Download and read");
    settle(&mut app);
    let folder = folder_of(&dir, "lib");
    assert_eq!(books_in(&folder), ["melville-moby-dick.txt"]);
    let path = folder.join("melville-moby-dick.txt");
    assert_eq!(std::fs::read(&path).unwrap(), body);
    // Its folder joined the library.
    let books = dir.path().join("data").join("catalog-books");
    let resolved = textweaver_store::library::resolve_path(&books);
    assert!(
        app.settings
            .library
            .folders
            .iter()
            .any(|f| textweaver_store::library::resolve_path(f) == resolved),
        "{:?}",
        app.settings.library.folders
    );
    // The record beside the books.
    let r = record::load(&folder);
    let book = &r.books["melville-moby-dick.txt"];
    assert_eq!(book.server, "lib");
    assert_eq!(book.server_name, "Example Library");
    assert_eq!(book.entry, "urn:example:book1");
    assert_eq!(book.link, s.url("/get/1"));
    assert_eq!(book.size, body.len() as u64);
    assert_eq!(app.catalog_book_record(&path).as_ref(), Some(book));
    assert!(app.catalog_set_book_sync(&path, "off"));
    assert_eq!(
        record::load(&folder).books["melville-moby-dick.txt"].sync,
        "off"
    );
    // The book opens.
    until(&mut app, |a| {
        a.session
            .as_ref()
            .and_then(|s| s.doc.meta.path.clone())
            .is_some()
    });
    // Asked again: no request, the copy opens.
    let gets = s.gets().len();
    // The catalog's row now says so (R8).
    open_book(&mut app, "Example Library", "Downloaded. Moby-Dick");
    enter_on(&mut app, "Download and read");
    // Said, then the copy opens (its own line follows).
    let said = app.status_text().to_owned();
    assert!(
        said.contains("Already downloaded: Moby-Dick") || said.contains("melville-moby-dick.txt"),
        "{said}"
    );
    assert_eq!(s.gets().len(), gets);
}

/// A title made to escape the folder, and a server naming the file:
/// neither names anything.
#[test]
fn a_hostile_title_leaves_a_plain_name_inside_the_folder() {
    let s = StandIn::start(|req| match req.path.as_str() {
        "/opds" => Some(feed(&entry(
            1,
            "../../..\\evil&lt;&gt;:&quot;|?* con",
            "",
            "/get/..%2F..%2Fevil.exe",
            "text/plain",
            None,
        ))),
        p if p.starts_with("/get/") => Some(Reply::ok("text/plain", text_body(2000)).header(
            "Content-Disposition",
            "attachment; filename=\"../../evil.exe\"",
        )),
        _ => None,
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_book(&mut app, "Example Library", "../../");
    enter_on(&mut app, "Download for later");
    settle(&mut app);
    let folder = folder_of(&dir, "lib");
    let names = books_in(&folder);
    assert_eq!(names, ["evil-con.txt"], "{}", app.status_text());
    for f in every_file(&folder) {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        assert!(super::name::is_plain(&name), "{f:?}");
        assert!(!name.contains("evil.exe"), "{f:?}");
    }
}

/// A web page where a book was offered is refused, whatever the server
/// called it, and nothing of it is kept.
#[test]
fn a_web_page_in_place_of_a_book_is_refused_and_nothing_is_kept() {
    let s = one_book("Moby-Dick", "application/epub+zip", None, |_| {
        Reply::ok(
            "application/epub+zip",
            b"<!DOCTYPE html><html><body>Sign in to continue</body></html>".to_vec(),
        )
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_book(&mut app, "Example Library", "Moby-Dick");
    enter_on(&mut app, "Download and read");
    settle(&mut app);
    let said = app.status_text().to_owned();
    assert!(
        said.contains("Not a book: Moby-Dick came as a web page"),
        "{said}"
    );
    let folder = folder_of(&dir, "lib");
    assert!(books_in(&folder).is_empty());
    let left: Vec<_> = every_file(dir.path())
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "part"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(record::load(&folder).books.is_empty());
}

#[test]
fn a_book_over_the_limit_is_refused_before_and_during_the_download() {
    // Said by the catalog: refused before any request.
    let s = one_book("Moby-Dick", "text/plain", Some(3 * 1024 * 1024), |req| {
        file(req, "text/plain", &text_body(3 * 1024 * 1024), None)
    });
    let (mut app, _dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    app.settings.catalogs.largest_download = 1;
    open_book(&mut app, "Example Library", "Moby-Dick");
    enter_on(&mut app, "Download and read");
    assert!(
        app.status_text().contains("Too large to download"),
        "{}",
        app.status_text()
    );
    assert!(s.gets().is_empty());
    // Not said: the server's own length stops it.
    let s = one_book("Moby-Dick", "text/plain", None, |req| {
        file(req, "text/plain", &text_body(3 * 1024 * 1024), None)
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    app.settings.catalogs.largest_download = 1;
    open_book(&mut app, "Example Library", "Moby-Dick");
    enter_on(&mut app, "Download and read");
    settle(&mut app);
    let said = app.status_text().to_owned();
    assert!(said.contains("Download failed for Moby-Dick"), "{said}");
    assert!(books_in(&folder_of(&dir, "lib")).is_empty());
}

#[test]
fn a_large_book_asks_first_and_no_sends_nothing() {
    let s = one_book("Moby-Dick", "text/plain", Some(600 * 1024 * 1024), |req| {
        file(req, "text/plain", &text_body(5000), None)
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_book(&mut app, "Example Library", "Moby-Dick");
    enter_on(&mut app, "Download and read");
    assert!(app.confirmation_pending());
    assert!(
        app.status_text()
            .starts_with("Download 600 megabytes? y or n"),
        "{}",
        app.status_text()
    );
    app.dispatch(Command::Confirm(Confirm::No));
    settle(&mut app);
    assert!(s.gets().is_empty());
    assert!(app.catalog_downloads.items.is_empty());
    // Back at the book's actions.
    assert_eq!(app.list, Some(ListKind::Catalog));
    enter_on(&mut app, "Download for later");
    app.dispatch(Command::Confirm(Confirm::Yes));
    settle(&mut app);
    assert_eq!(
        books_in(&folder_of(&dir, "lib")),
        ["melville-moby-dick.txt"]
    );
}

/// A redirect to another server carries no sign-in there.
#[test]
fn a_redirect_to_another_origin_carries_no_sign_in() {
    const GOOD: &str = "Basic YWRhOmV4YW1wbGUtcGFzcw==";
    let other = StandIn::start(|req| {
        req.path
            .starts_with("/get/")
            .then(|| file(req, "text/plain", &text_body(3000), None))
    });
    let elsewhere = other.url("/get/elsewhere");
    let s = StandIn::start(move |req| {
        if req.auth.as_deref() != Some(GOOD) {
            return Some(Reply {
                status: 401,
                headers: vec![("WWW-Authenticate".into(), "Basic realm=\"m\"".into())],
                body: Vec::new(),
                cut: None,
                pace: Duration::ZERO,
            });
        }
        match req.path.as_str() {
            "/opds" => Some(feed(&entry(
                1,
                "Emma",
                "Jane Austen",
                "/get/1",
                "text/plain",
                None,
            ))),
            "/get/1" => Some(Reply {
                status: 302,
                headers: vec![("Location".into(), elsewhere.clone())],
                body: Vec::new(),
                cut: None,
                pace: Duration::ZERO,
            }),
            _ => None,
        }
    });
    let mut lib = server("Members Shelf", &s.url("/opds"));
    lib.username = "ada".into();
    lib.plain_http_allowed = true;
    let (mut app, dir) = app_with(&[("download-redirect", lib)]);
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Members Shelf");
    app.dispatch(Command::Answer("example-pass".into()));
    settle(&mut app);
    enter_on(&mut app, "Emma");
    enter_on(&mut app, "Download for later");
    // The other server is another origin on a private address: it waits
    // for the reader, and is asked on Enter on its row, apart from the
    // server's own.
    until(&mut app, |a| {
        a.catalog_downloads
            .items
            .iter()
            .any(|i| matches!(i.state, State::Asking(Pending::PrivateLink(_))))
    });
    assert!(!app.confirmation_pending());
    app.dispatch(Command::Action(ActionId::CatalogDownloads));
    enter_on(&mut app, "Waiting for your answer. Emma.");
    assert!(app.confirmation_pending());
    assert!(
        app.status_text()
            .starts_with("Link into your own network: Emma? y or n"),
        "{}",
        app.status_text()
    );
    app.dispatch(Command::Confirm(Confirm::Yes));
    settle(&mut app);
    assert!(s.gets().iter().all(|r| r.auth.as_deref() == Some(GOOD)));
    assert!(!other.gets().is_empty(), "{}", app.status_text());
    assert!(
        other.requests().iter().all(|r| r.auth.is_none()),
        "{:?}",
        other.requests()
    );
    assert_eq!(
        books_in(&folder_of(&dir, "download-redirect")),
        ["austen-emma.txt"]
    );
}

/// A broken download, then Enter on its row in Downloads.
fn broken_then_again(
    validator: Option<&'static str>,
) -> (StandIn, Vec<u8>, App, tempfile::TempDir) {
    let body = text_body(200_000);
    let served = body.clone();
    let first = Arc::new(Mutex::new(true));
    let s = one_book("Moby-Dick", "text/plain", None, move |req| {
        let mut reply = file(req, "text/plain", &served, validator);
        let mut first = first.lock().unwrap();
        if *first {
            *first = false;
            reply.cut = Some(70_000);
        }
        reply
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_book(&mut app, "Example Library", "Moby-Dick");
    enter_on(&mut app, "Download for later");
    settle(&mut app);
    assert!(states(&app)[0].starts_with("failed"), "{:?}", states(&app));
    assert!(books_in(&folder_of(&dir, "lib")).is_empty());
    app.dispatch(Command::Action(ActionId::CatalogDownloads));
    assert_eq!(app.list, Some(ListKind::CatalogDownloads));
    assert!(
        items(&app)[0].starts_with("Failed. Moby-Dick."),
        "{:?}",
        items(&app)
    );
    enter_on(&mut app, "Failed.");
    settle(&mut app);
    assert_eq!(states(&app), ["done"]);
    (s, body, app, dir)
}

#[test]
fn a_resume_with_the_servers_validator_asks_for_the_rest() {
    let (s, body, app, dir) = broken_then_again(Some("\"v1\""));
    let gets = s.gets();
    assert_eq!(gets.len(), 2);
    assert_eq!(gets[1].range.as_deref(), Some("bytes=70000-"));
    assert_eq!(gets[1].if_range.as_deref(), Some("\"v1\""));
    let path = folder_of(&dir, "lib").join("melville-moby-dick.txt");
    assert_eq!(std::fs::read(path).unwrap(), body);
    assert!(
        items(&app)[0].starts_with("Done. Moby-Dick."),
        "{:?}",
        items(&app)
    );
}

#[test]
fn a_resume_without_a_validator_starts_over() {
    let (s, body, _app, dir) = broken_then_again(None);
    let gets = s.gets();
    assert_eq!(gets.len(), 2);
    assert!(gets[1].range.is_none());
    let path = folder_of(&dir, "lib").join("melville-moby-dick.txt");
    assert_eq!(std::fs::read(path).unwrap(), body);
}

#[test]
fn a_full_disk_saves_nothing_and_says_so() {
    let s = one_book("Moby-Dick", "text/plain", None, |req| {
        file(req, "text/plain", &text_body(100_000), None)
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    app.catalog_downloads.room = Some(10_000);
    open_book(&mut app, "Example Library", "Moby-Dick");
    enter_on(&mut app, "Download and read");
    settle(&mut app);
    let not_saved = app.msg("catalog-reason-not-saved");
    assert!(
        app.status_text().contains(&not_saved),
        "{}",
        app.status_text()
    );
    assert!(books_in(&folder_of(&dir, "lib")).is_empty());
    assert!(record::load(&folder_of(&dir, "lib")).books.is_empty());
}

/// Three books of one server, the last two slow.
fn shelf() -> StandIn {
    let entries = format!(
        "{}{}{}",
        entry(1, "Emma", "Jane Austen", "/get/1", "text/plain", None),
        entry(2, "Persuasion", "Jane Austen", "/get/2", "text/plain", None),
        entry(
            3,
            "Middlemarch",
            "George Eliot",
            "/get/3",
            "text/plain",
            None
        )
    );
    StandIn::start(move |req| match req.path.as_str() {
        "/opds" => Some(feed(&entries)),
        p if p.starts_with("/get/") => {
            let mut r = file(req, "text/plain", &text_body(160_000), None);
            r.pace = Duration::from_millis(150);
            Some(r)
        }
        _ => None,
    })
}

fn download_later(app: &mut App, name: &str, book: &str) {
    open_book(app, name, book);
    enter_on(app, "Download for later");
}

/// Waiting, Delete takes it out; running, Escape asks, n keeps it, y stops
/// it; closing with one running asks, and y keeps it for next time, never
/// started by itself.
#[test]
fn cancel_at_every_stage() {
    let s = shelf();
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    download_later(&mut app, "Example Library", "Emma");
    download_later(&mut app, "Example Library", "Persuasion");
    download_later(&mut app, "Example Library", "Middlemarch");
    app.tick(Instant::now());
    // One at a time for one server.
    assert_eq!(states(&app), ["running", "waiting", "waiting"]);
    app.dispatch(Command::Action(ActionId::CatalogDownloads));
    let rows = items(&app);
    assert!(rows[1].starts_with("Waiting. Persuasion."), "{rows:?}");
    // Delete on a waiting row removes it.
    if let Some(l) = app.list_model.as_mut() {
        l.selected = 1;
    }
    key(&mut app, ListKey::Delete);
    assert!(
        app.status_text()
            .starts_with("Removed from Downloads: Persuasion"),
        "{}",
        app.status_text()
    );
    assert_eq!(states(&app).len(), 2);
    // Escape on the running row asks; n keeps it.
    if let Some(l) = app.list_model.as_mut() {
        l.selected = 0;
    }
    key(&mut app, ListKey::Escape);
    assert!(app.confirmation_pending());
    assert!(
        app.status_text()
            .starts_with("Cancel the download of Emma? y or n"),
        "{}",
        app.status_text()
    );
    app.dispatch(Command::Confirm(Confirm::No));
    assert_eq!(app.list, Some(ListKind::CatalogDownloads));
    assert_eq!(states(&app)[0], "running");
    // y stops it, and the next one starts.
    key(&mut app, ListKey::Escape);
    app.dispatch(Command::Confirm(Confirm::Yes));
    // The next starts once the stopped one's thread has ended.
    until(&mut app, |a| states(a) == ["stopped", "running"]);
    // Closing with one running asks first; y keeps it for next time.
    let mut effects = app.dispatch(Command::Action(ActionId::Quit));
    if app.status_text().starts_with("Quit textweaver?") {
        effects = app.dispatch(Command::Confirm(Confirm::Yes));
    }
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, crate::command::Effect::Quit)),
        "closed without asking"
    );
    assert!(
        app.status_text()
            .starts_with("Stop downloading Middlemarch and close? y or n"),
        "{}",
        app.status_text()
    );
    let effects = app.dispatch(Command::Confirm(Confirm::Yes));
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, crate::command::Effect::Quit))
    );
    assert!(books_in(&folder_of(&dir, "lib")).is_empty());
    // The next start: offered, not started.
    let gets = s.gets().len();
    let mut again = App::new(AppConfig::for_tests());
    again.paths = Some(Paths::under(dir.path()));
    again.settings.catalogs.servers = app.settings.catalogs.servers.clone();
    again.tick(Instant::now());
    assert!(again.status_text().contains("1"), "{}", again.status_text());
    assert_eq!(states(&again), ["held"]);
    std::thread::sleep(Duration::from_millis(200));
    again.tick(Instant::now());
    assert_eq!(s.gets().len(), gets);
    // Enter starts it, under the server as it is.
    again.dispatch(Command::Action(ActionId::CatalogDownloads));
    assert!(items(&again)[0].starts_with("Not started. Middlemarch."));
    enter_on(&mut again, "Not started.");
    settle(&mut again);
    assert_eq!(states(&again), ["done"]);
    assert_eq!(books_in(&folder_of(&dir, "lib")), ["eliot-middlemarch.txt"]);
}

#[test]
fn two_servers_at_once_and_one_at_a_time_for_each() {
    let a = shelf();
    let b = shelf();
    let (mut app, dir) = app_with(&[
        ("a", server("Example Library", &a.url("/opds"))),
        ("b", server("Second Shelf", &b.url("/opds"))),
    ]);
    download_later(&mut app, "Example Library", "Emma");
    download_later(&mut app, "Example Library", "Persuasion");
    download_later(&mut app, "Second Shelf", "Middlemarch");
    app.tick(Instant::now());
    assert_eq!(states(&app), ["running", "waiting", "running"]);
    settle(&mut app);
    assert_eq!(states(&app), ["done", "done", "done"]);
    assert_eq!(
        books_in(&folder_of(&dir, "a")),
        ["austen-emma.txt", "austen-persuasion.txt"]
    );
    assert_eq!(books_in(&folder_of(&dir, "b")), ["eliot-middlemarch.txt"]);
    // The same name from two servers: each in its own folder.
    // The reading queue holds them; the Downloads list leads with "Done".
    app.dispatch(Command::Action(ActionId::CatalogDownloads));
    let rows = items(&app);
    assert!(
        rows.iter().take(3).all(|r| r.starts_with("Done.")),
        "{rows:?}"
    );
    // Clear finished.
    enter_on(&mut app, "Clear finished downloads");
    assert!(app.catalog_downloads.items.is_empty());
}

#[test]
fn forgetting_a_server_drops_its_downloads_and_keeps_its_books() {
    let s = shelf();
    let (mut app, dir) = app_with(&[
        ("lib", server("Example Library", &s.url("/opds"))),
        ("other", server("Second Shelf", &s.url("/opds"))),
    ]);
    download_later(&mut app, "Example Library", "Emma");
    settle(&mut app);
    let path = folder_of(&dir, "lib").join("austen-emma.txt");
    assert!(app.catalog_set_book_sync(&path, "other"));
    download_later(&mut app, "Example Library", "Persuasion");
    download_later(&mut app, "Example Library", "Middlemarch");
    app.tick(Instant::now());
    assert_eq!(states(&app), ["done", "running", "waiting"]);
    // Forgetting the server named in the book's own sync choice.
    app.catalog_forget_server_data("other");
    assert_eq!(
        record::load(&folder_of(&dir, "lib")).books["austen-emma.txt"].sync,
        ""
    );
    // Forgetting the book's own server: its downloads go, the book and its
    // record stay, with the server's name.
    app.catalog_forget_server_data("lib");
    assert!(app.catalog_downloads.items.is_empty(), "{:?}", states(&app));
    assert!(path.is_file());
    let r = record::load(&folder_of(&dir, "lib"));
    assert_eq!(r.books["austen-emma.txt"].server_name, "Example Library");
    let saved = std::fs::read_to_string(
        app.paths
            .as_ref()
            .unwrap()
            .state_dir()
            .join(super::QUEUE_FILE),
    )
    .unwrap();
    assert!(!saved.contains("urn:example"), "{saved}");
}

#[test]
fn a_changed_server_drops_what_waits_and_stops_what_runs() {
    let s = shelf();
    let (mut app, _dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    download_later(&mut app, "Example Library", "Emma");
    download_later(&mut app, "Example Library", "Persuasion");
    app.tick(Instant::now());
    assert_eq!(states(&app), ["running", "waiting"]);
    let _ = app.catalog_server_changed("lib");
    assert!(app.catalog_downloads.items.is_empty(), "{:?}", states(&app));
    assert!(
        app.status_text()
            .starts_with("Downloads dropped: Example Library"),
        "{}",
        app.status_text()
    );
}

/// A download chosen under one epoch is never started under another.
#[test]
fn a_download_chosen_before_a_change_is_not_started_after_it() {
    let s = shelf();
    let (mut app, _dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    download_later(&mut app, "Example Library", "Emma");
    download_later(&mut app, "Example Library", "Persuasion");
    // The epoch moves without the change being told to downloads: an
    // answer saved elsewhere for the server.
    app.catalog_save_answer(
        "lib",
        crate::catalog_servers::Endpoint::Catalog,
        crate::catalog_servers::Answer::PlainHttp,
    );
    settle(&mut app);
    assert_eq!(states(&app), ["stale", "stale"]);
    assert!(!s.gets().iter().any(|r| r.path == "/get/2"));
    // Its row says so, and Enter tries it again: the server's address,
    // key and user are what they were.
    app.dispatch(Command::Action(ActionId::CatalogDownloads));
    assert!(
        items(&app)[1].starts_with("Server changed. Persuasion. Enter tries again."),
        "{:?}",
        items(&app)
    );
    enter_on(&mut app, "Server changed. Persuasion.");
    settle(&mut app);
    assert_eq!(states(&app), ["stale", "done"]);
}

/// A password typed while browsing moves the epoch: a running download of
/// that server stops with "Server changed", keeps its partial file, and
/// Enter resumes it. A changed address is not tried again.
#[test]
fn a_stopped_download_resumes_and_a_new_address_is_refused() {
    let body = text_body(400_000);
    let served = body.clone();
    let s = one_book("Moby-Dick", "text/plain", None, move |req| {
        let mut r = file(req, "text/plain", &served, Some("\"v9\""));
        r.pace = Duration::from_millis(40);
        r
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_book(&mut app, "Example Library", "Moby-Dick");
    enter_on(&mut app, "Download for later");
    until(&mut app, |a| {
        a.catalog_downloads.items.iter().any(|i| match &i.state {
            State::Running(r) => r.kept > 50_000,
            _ => false,
        })
    });
    app.catalog_save_answer(
        "lib",
        crate::catalog_servers::Endpoint::Catalog,
        crate::catalog_servers::Answer::PlainHttp,
    );
    app.tick(Instant::now());
    assert_eq!(states(&app), ["stale"]);
    until(&mut app, |a| a.catalog_downloads.ending.is_empty());
    app.dispatch(Command::Action(ActionId::CatalogDownloads));
    enter_on(&mut app, "Server changed. Moby-Dick.");
    settle(&mut app);
    assert_eq!(states(&app), ["done"]);
    let gets = s.gets();
    assert!(
        gets.last().unwrap().range.is_some(),
        "resumed from the partial file: {gets:?}"
    );
    let path = folder_of(&dir, "lib").join("melville-moby-dick.txt");
    assert_eq!(std::fs::read(path).unwrap(), body);
    // No partial file is left.
    let left: Vec<_> = every_file(dir.path())
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "part"))
        .collect();
    assert!(left.is_empty(), "{left:?}");

    // A stale row whose server now has another address: Enter refuses.
    let other = one_book("Emma", "text/plain", None, |req| {
        let mut r = file(req, "text/plain", &text_body(400_000), None);
        r.pace = Duration::from_millis(40);
        r
    });
    let (mut app, _dir) = app_with(&[("lib", server("Example Library", &other.url("/opds")))]);
    open_book(&mut app, "Example Library", "Emma");
    enter_on(&mut app, "Download for later");
    until(&mut app, |a| {
        a.catalog_downloads
            .items
            .iter()
            .any(|i| matches!(i.state, State::Running(_)))
    });
    app.catalog_save_answer(
        "lib",
        crate::catalog_servers::Endpoint::Catalog,
        crate::catalog_servers::Answer::PlainHttp,
    );
    app.tick(Instant::now());
    until(&mut app, |a| a.catalog_downloads.ending.is_empty());
    assert_eq!(states(&app), ["stale"]);
    let gets = other.gets().len();
    let moved = server("Example Library", &other.url("/opds2"));
    app.settings.catalogs.servers.insert("lib".into(), moved);
    app.catalog_bind_addresses("lib");
    app.dispatch(Command::Action(ActionId::CatalogDownloads));
    assert!(
        items(&app)[0].starts_with("Server changed. Emma. Choose it again in its catalog."),
        "{:?}",
        items(&app)
    );
    enter_on(&mut app, "Server changed. Emma.");
    settle(&mut app);
    assert_eq!(states(&app), ["stale"]);
    assert_eq!(other.gets().len(), gets);
}

// ----- The fix round: never the keyboard, samples, the record, names ------

/// A catalog of two books: Emma's link answers only after a pause, and
/// asks for a password; Big says it is 600 megabytes.
fn asking_shelf() -> StandIn {
    let entries = format!(
        "{}{}",
        entry(1, "Emma", "Jane Austen", "/get/1", "text/plain", None),
        entry(
            2,
            "Big Book",
            "Ada Example",
            "/get/2",
            "text/plain",
            Some(600 * 1024 * 1024)
        )
    );
    StandIn::start(move |req| match req.path.as_str() {
        "/opds" => Some(feed(&entries)),
        "/get/1" => {
            std::thread::sleep(Duration::from_millis(300));
            Some(Reply {
                status: 401,
                headers: vec![("WWW-Authenticate".into(), "Basic realm=\"m\"".into())],
                body: Vec::new(),
                cut: None,
                pace: Duration::ZERO,
            })
        }
        "/get/2" => Some(file(req, "text/plain", &text_body(5000), None)),
        _ => None,
    })
}

/// What the reader is doing when a download comes to need an answer.
#[derive(Clone, Copy, Debug)]
enum Doing {
    Editing,
    Reading,
    Settings,
    AnotherQuestion,
}

/// The review's must-fix: a download that needs the reader never opens a
/// question or a password prompt by itself. It waits, its row says so in
/// words, one line says it once, and a key typed elsewhere answers
/// nothing of it. Enter on its row in Downloads asks.
#[test]
fn a_download_never_takes_the_keyboard() {
    for doing in [
        Doing::Editing,
        Doing::Reading,
        Doing::Settings,
        Doing::AnotherQuestion,
    ] {
        let s = asking_shelf();
        let mut lib = server("Example Library", &s.url("/opds"));
        lib.username = "ada".into();
        let (mut app, dir) = app_with(&[("lib", lib)]);
        let note = dir.path().join("note.txt");
        std::fs::write(&note, "A note being written.\n").unwrap();
        if matches!(doing, Doing::Editing) {
            app.open(&note).unwrap();
        }
        download_later(&mut app, "Example Library", "Emma");
        match doing {
            Doing::Editing => {
                app.list = None;
                app.list_model = None;
                app.dispatch(Command::Action(ActionId::ToggleEditMode));
                assert!(app.edit.is_some(), "{doing:?}");
            }
            Doing::Reading => {
                app.list = None;
                app.list_model = None;
                app.playback = crate::playback::Playback::Reading;
            }
            Doing::Settings => {
                app.list = None;
                app.list_model = None;
                let _ = app.open_settings_screen();
            }
            Doing::AnotherQuestion => {
                download_later(&mut app, "Example Library", "Big Book");
                assert!(
                    app.status_text().starts_with("Download 600 megabytes?"),
                    "{}",
                    app.status_text()
                );
            }
        }
        until(&mut app, |a| {
            a.catalog_downloads
                .items
                .iter()
                .any(|i| matches!(i.state, State::Asking(_)))
        });
        for _ in 0..5 {
            app.tick(Instant::now());
        }
        assert!(!app.mode.is_prompt(), "{doing:?}: a prompt opened");
        match doing {
            Doing::Editing => assert!(app.edit.is_some(), "{doing:?}"),
            Doing::Reading => assert_eq!(app.playback, crate::playback::Playback::Reading),
            Doing::Settings => assert!(app.settings_screen.is_some(), "{doing:?}"),
            Doing::AnotherQuestion => {
                // The y typed now answers the question that was open, the
                // large book's, and nothing of Emma's.
                assert!(app.catalog_download_question_open());
                app.dispatch(Command::Confirm(Confirm::Yes));
                assert!(!app.mode.is_prompt());
                assert!(!app.catalog_download_question_open());
                settle(&mut app);
            }
        }
        if !matches!(doing, Doing::AnotherQuestion) {
            assert!(!app.catalog_download_question_open(), "{doing:?}");
            assert!(!app.confirmation_pending(), "{doing:?}");
        }
        let emma = app
            .catalog_downloads
            .items
            .iter()
            .find(|i| i.book.title == "Emma")
            .unwrap();
        assert!(matches!(emma.state, State::Asking(_)), "{doing:?}");
        // Said once, in words.
        let said = app.status_text().to_owned();
        assert!(
            said.contains("Open Downloads and press Enter on it")
                || matches!(doing, Doing::AnotherQuestion),
            "{doing:?}: {said}"
        );
        // Enter on its row asks, and only then.
        app.playback = crate::playback::Playback::Idle;
        app.settings_screen = None;
        app.edit = None;
        app.dispatch(Command::Action(ActionId::CatalogDownloads));
        assert!(
            items(&app)
                .iter()
                .any(|r| r.starts_with("Waiting for your")),
            "{:?}",
            items(&app)
        );
        enter_on(&mut app, "Waiting for your");
        assert!(
            app.mode.is_prompt() || app.confirmation_pending(),
            "{doing:?}: {}",
            app.status_text()
        );
    }
}

/// A sample is recorded and named as one, and never stands for the book.
#[test]
fn a_sample_is_named_and_recorded_as_a_sample() {
    let entries = r#"<entry><title>Emma</title><id>urn:example:book1</id><updated>2026-12-01T00:00:00Z</updated>
<author><name>Jane Austen</name></author>
<link rel="http://opds-spec.org/acquisition" href="/get/1" type="text/plain"/>
<link rel="http://opds-spec.org/acquisition/sample" href="/get/s1" type="text/plain"/></entry>"#;
    let s = StandIn::start(move |req| match req.path.as_str() {
        "/opds" => Some(feed(entries)),
        p if p.starts_with("/get/") => Some(file(req, "text/plain", &text_body(3000), None)),
        _ => None,
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    // Browsing offers the sample only when there is no free book; the
    // download side is tried with both, as another lane may offer them.
    let page = s.url("/opds");
    let context = textweaver_catalog::Context::new(&page, None).unwrap();
    let parsed = textweaver_catalog::parse_page(
        format!("{FEED_HEAD}{entries}</feed>").as_bytes(),
        &context,
        None,
    )
    .unwrap();
    let entry = parsed.entries[0].clone();
    assert!(
        app.catalog_download_chosen("lib", &entry, None, true, false)
            .is_none()
    );
    settle(&mut app);
    let folder = folder_of(&dir, "lib");
    assert_eq!(books_in(&folder), ["sample-austen-emma.txt"]);
    let r = record::load(&folder);
    assert!(r.books["sample-austen-emma.txt"].sample);
    // The book itself is still to download: its row does not say
    // "Downloaded", and Download for later fetches the book.
    open_book(&mut app, "Example Library", "Emma");
    enter_on(&mut app, "Download for later");
    settle(&mut app);
    assert_eq!(
        books_in(&folder),
        ["austen-emma.txt", "sample-austen-emma.txt"]
    );
    app.dispatch(Command::Action(ActionId::CatalogDownloads));
    assert!(
        items(&app)[0].starts_with("Done. Sample: Emma."),
        "{:?}",
        items(&app)
    );
}

/// The record answers for a book only in the folder of the saved server
/// it names; a sync choice is only empty, off, or a saved server.
#[test]
fn a_record_is_trusted_only_in_its_servers_own_folder() {
    let s = one_book("Moby-Dick", "text/plain", None, |req| {
        file(req, "text/plain", &text_body(3000), None)
    });
    let (mut app, dir) = app_with(&[
        ("lib", server("Example Library", &s.url("/opds"))),
        ("other", server("Second Shelf", &s.url("/opds"))),
    ]);
    open_book(&mut app, "Example Library", "Moby-Dick");
    enter_on(&mut app, "Download for later");
    settle(&mut app);
    let folder = folder_of(&dir, "lib");
    let path = folder.join("melville-moby-dick.txt");
    assert!(app.catalog_book_record(&path).is_some());
    assert!(!app.catalog_set_book_sync(&path, "nobody-saved"));
    assert!(!app.catalog_set_book_sync(&path, "../x"));
    assert!(app.catalog_set_book_sync(&path, "other"));
    assert!(app.catalog_set_book_sync(&path, "off"));
    // The same book and record copied into another folder: not trusted.
    let copied = dir.path().join("copied");
    std::fs::create_dir_all(copied.join(super::OWN_DIR)).unwrap();
    std::fs::copy(&path, copied.join("melville-moby-dick.txt")).unwrap();
    std::fs::copy(record::file_in(&folder), record::file_in(&copied)).unwrap();
    let elsewhere = copied.join("melville-moby-dick.txt");
    assert!(app.catalog_book_record(&elsewhere).is_none());
    assert!(!app.catalog_set_book_sync(&elsewhere, "off"));
}

/// Neither the record nor the queue keeps a link's query; an old queue
/// file that has one is read without it and written again clean.
#[test]
fn a_links_query_is_kept_in_memory_only() {
    let s = StandIn::start(|req| match req.path.as_str() {
        "/opds" => Some(feed(&entry(
            1,
            "Emma",
            "Jane Austen",
            "/get/1?token=SECRET-TOKEN&amp;x=1",
            "text/plain",
            None,
        ))),
        p if p.starts_with("/get/1") => {
            let mut r = file(req, "text/plain", &text_body(200_000), None);
            r.pace = Duration::from_millis(30);
            Some(r)
        }
        _ => None,
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_book(&mut app, "Example Library", "Emma");
    enter_on(&mut app, "Download for later");
    let queue = app
        .paths
        .as_ref()
        .unwrap()
        .state_dir()
        .join(super::QUEUE_FILE);
    let saved = std::fs::read_to_string(&queue).unwrap();
    assert!(!saved.contains("SECRET-TOKEN"), "{saved}");
    assert!(!saved.contains('?'), "{saved}");
    settle(&mut app);
    // Fetched with its query, from memory.
    assert!(
        s.gets()
            .iter()
            .any(|r| r.path.contains("token=SECRET-TOKEN")),
        "{:?}",
        s.gets()
    );
    let folder = folder_of(&dir, "lib");
    let rec = std::fs::read_to_string(record::file_in(&folder)).unwrap();
    assert!(!rec.contains("SECRET-TOKEN") && !rec.contains('?'), "{rec}");
    // An old queue file with a query: read without it, written clean; the
    // held row cannot be fetched without its whole link, and says so.
    let old = format!(
        r#"{{"version":1,"waiting":[{{"server":"lib","server_name":"Example Library","entry":"urn:example:book1","title":"Emma","link":"{}","media":"text/plain","later":true,"mark":"x"}}]}}"#,
        s.url("/get/1?token=SECRET-OLD")
    );
    std::fs::write(&queue, old).unwrap();
    let mut again = App::new(AppConfig::for_tests());
    again.paths = Some(Paths::under(dir.path()));
    again.settings.catalogs.servers = app.settings.catalogs.servers.clone();
    again.tick(Instant::now());
    let now = std::fs::read_to_string(&queue).unwrap();
    assert!(!now.contains("SECRET-OLD"), "{now}");
    assert_eq!(states(&again), ["held"]);
    assert!(
        again
            .status_text()
            .starts_with("1 download to choose again. Its link was not kept"),
        "{}",
        again.status_text()
    );
    let gets = s.gets().len();
    again.dispatch(Command::Action(ActionId::CatalogDownloads));
    assert_eq!(
        items(&again),
        ["Choose again. Emma. Its link is not kept between runs."]
    );
    enter_on(&mut again, "Choose again. Emma.");
    settle(&mut again);
    assert_eq!(s.gets().len(), gets, "nothing fetched without its query");
}

/// textweaver's own partial files go when a download is stopped by the
/// reader or leaves the list, and at start when the queue names none;
/// anything else in the partial folder stays.
#[test]
fn partial_files_are_removed_by_their_own_pattern_only() {
    let s = shelf();
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    let folder = folder_of(&dir, "lib");
    let partial = folder.join(super::OWN_DIR).join(super::PARTIAL_DIR);
    std::fs::create_dir_all(&partial).unwrap();
    let stray = partial.join(format!("lib-{}.part", "a".repeat(64)));
    let other = partial.join("keep-me.txt");
    // Another server's partial file in the same folder, and the old
    // pattern without a server: never this server's to remove.
    let theirs = partial.join(format!("lib-two-{}.part", "b".repeat(64)));
    let unowned = partial.join(format!("{}.part", "c".repeat(64)));
    for f in [&stray, &other, &theirs, &unowned] {
        std::fs::write(f, b"old").unwrap();
    }
    // At start: the stray partial goes, the others stay.
    app.tick(Instant::now());
    assert!(!stray.exists());
    assert!(other.exists());
    assert!(theirs.exists());
    assert!(unowned.exists());
    // Stopped by the reader: its partial file goes.
    download_later(&mut app, "Example Library", "Emma");
    until(&mut app, |a| {
        a.catalog_downloads.items.iter().any(|i| match &i.state {
            State::Running(r) => r.kept > 0,
            _ => false,
        })
    });
    app.dispatch(Command::Action(ActionId::CatalogDownloads));
    if let Some(l) = app.list_model.as_mut() {
        l.selected = 0;
    }
    key(&mut app, ListKey::Escape);
    app.dispatch(Command::Confirm(Confirm::Yes));
    until(&mut app, |a| a.catalog_downloads.ending.is_empty());
    let parts: Vec<_> = every_file(dir.path())
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "part"))
        .collect();
    assert_eq!(parts.len(), 2, "only the two not ours: {parts:?}");
    assert!(other.exists() && theirs.exists() && unowned.exists());
}

/// Two saved servers sharing one folder: each one's start-up tidy keeps
/// the other's held partial file, so its download resumes.
#[test]
fn two_servers_in_one_folder_keep_each_others_partial_files() {
    let s = shelf();
    let (mut app, dir) = app_with(&[
        ("lib", server("Example Library", &s.url("/opds"))),
        ("two", server("Second Shelf", &s.url("/opds"))),
    ]);
    let shared = dir.path().join("shared");
    for id in ["lib", "two"] {
        app.settings.catalogs.servers.get_mut(id).unwrap().folder =
            shared.to_string_lossy().into_owned();
    }
    let partial = shared.join(super::OWN_DIR).join(super::PARTIAL_DIR);
    std::fs::create_dir_all(&partial).unwrap();
    // A download of "two" held from last time, with its partial file.
    let book = super::Saved {
        server: "two".into(),
        server_name: "Second Shelf".into(),
        entry: "urn:example:book1".into(),
        title: "Emma".into(),
        link: s.url("/get/1"),
        media: "text/plain".into(),
        later: true,
        ..super::Saved::default()
    };
    let held = partial.join(super::partial_name(&book));
    std::fs::write(&held, b"kept").unwrap();
    let queue = app
        .paths
        .as_ref()
        .unwrap()
        .state_dir()
        .join(super::QUEUE_FILE);
    std::fs::create_dir_all(queue.parent().unwrap()).unwrap();
    let file = super::QueueFile {
        version: 1,
        waiting: vec![book],
        library_folder: None,
    };
    std::fs::write(&queue, serde_json::to_string(&file).unwrap()).unwrap();
    app.tick(Instant::now());
    assert_eq!(states(&app), ["held"]);
    assert!(held.exists(), "lib's tidy kept two's held partial file");
}

/// A saved list that cannot be read, or is newer, is kept beside under a
/// dated name and said once; it is never written over.
#[test]
fn an_unreadable_saved_list_is_moved_aside_never_lost() {
    for text in ["not json at all", r#"{"version":9,"waiting":[]}"#] {
        let s = shelf();
        let (mut app, _dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
        let queue = app
            .paths
            .as_ref()
            .unwrap()
            .state_dir()
            .join(super::QUEUE_FILE);
        std::fs::create_dir_all(queue.parent().unwrap()).unwrap();
        std::fs::write(&queue, text).unwrap();
        app.tick(Instant::now());
        assert!(
            app.status_text().starts_with(
                "Saved download list not readable. Kept as catalog-downloads-unreadable-"
            ),
            "{}",
            app.status_text()
        );
        let kept: Vec<_> = std::fs::read_dir(queue.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("catalog-downloads-unreadable-")
            })
            .collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read_to_string(kept[0].path()).unwrap(), text);
    }
}

/// A finished "Download and read" opens the book only where the reader
/// waits for it; anywhere else its row says "Ready" and Enter opens it.
#[test]
fn a_finished_download_never_opens_over_the_reader() {
    for doing in ["settings", "reading", "closed"] {
        let s = one_book("Moby-Dick", "text/plain", None, |req| {
            let mut r = file(req, "text/plain", &text_body(60_000), None);
            r.pace = Duration::from_millis(20);
            r
        });
        let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
        open_book(&mut app, "Example Library", "Moby-Dick");
        enter_on(&mut app, "Download and read");
        match doing {
            "settings" => {
                let _ = app.open_settings_screen();
            }
            "reading" => {
                app.list = None;
                app.list_model = None;
                app.playback = crate::playback::Playback::Reading;
            }
            _ => {
                // The catalog closed: back in the document.
                key(&mut app, ListKey::Escape);
                app.list = None;
                app.list_model = None;
            }
        }
        settle(&mut app);
        assert!(app.session.is_none(), "{doing}: the book opened");
        assert!(
            app.status_text().starts_with("Ready. Enter to read."),
            "{doing}: {}",
            app.status_text()
        );
        app.playback = crate::playback::Playback::Idle;
        app.settings_screen = None;
        app.dispatch(Command::Action(ActionId::CatalogDownloads));
        assert_eq!(
            items(&app)[0],
            "Ready. Enter to read. Moby-Dick.",
            "{doing}"
        );
        enter_on(&mut app, "Ready. Enter to read. Moby-Dick.");
        let path = folder_of(&dir, "lib").join("melville-moby-dick.txt");
        let opened = app.session.as_ref().and_then(|s| s.doc.meta.path.clone());
        assert!(
            opened.is_some_and(|p| std::fs::canonicalize(p).ok() == std::fs::canonicalize(&path).ok()),
            "{doing}"
        );
    }
}

/// A sync choice in a record that names no saved server reads as none.
#[test]
fn a_records_sync_choice_is_checked_when_read() {
    let s = one_book("Moby-Dick", "text/plain", None, |req| {
        file(req, "text/plain", &text_body(3000), None)
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_book(&mut app, "Example Library", "Moby-Dick");
    enter_on(&mut app, "Download for later");
    settle(&mut app);
    let folder = folder_of(&dir, "lib");
    let path = folder.join("melville-moby-dick.txt");
    for (written, read) in [("gone-server", ""), ("off", "off"), ("lib", "lib")] {
        record::update(&folder, |r| {
            r.books.get_mut("melville-moby-dick.txt").unwrap().sync = written.into();
        })
        .unwrap();
        assert_eq!(
            app.catalog_book_record(&path).unwrap().sync,
            read,
            "{written}"
        );
    }
}

/// The newer copy keeps the book's own sync choice: off, or a book pinned
/// to another saved server.
#[test]
fn a_newer_copy_keeps_the_books_own_sync_choice() {
    for choice in ["off", "lib2"] {
        let s = one_book("Moby-Dick", "text/plain", None, |req| {
            file(req, "text/plain", &text_body(3000), None)
        });
        let mut lib = server("Example Library", &s.url("/opds"));
        // A sync address on the same stand-in: nothing may ask it.
        lib.sync = s.url("/sync");
        lib.sync_username = "reader".into();
        lib.sync_plain_http_allowed = true;
        let (mut app, dir) = app_with(&[
            ("lib", lib),
            // On this computer only: nothing here fetches it.
            ("lib2", server("Second shelf", "http://127.0.0.1:9/opds")),
        ]);
        open_book(&mut app, "Example Library", "Moby-Dick");
        enter_on(&mut app, "Download for later");
        settle(&mut app);
        let folder = folder_of(&dir, "lib");
        let old = folder.join("melville-moby-dick.txt");
        assert!(app.catalog_set_book_sync(&old, choice), "{choice}");
        record::update(&folder, |r| {
            r.books.get_mut("melville-moby-dick.txt").unwrap().updated =
                Some("2026-11-01T00:00:00Z".into());
        })
        .unwrap();
        open_book(&mut app, "Example Library", "Newer copy. Moby-Dick");
        enter_on(&mut app, "Download the newer copy");
        settle(&mut app);
        let r = record::load(&folder);
        assert_eq!(r.books.len(), 2, "{choice}");
        assert!(
            r.books.values().all(|b| b.sync == choice),
            "{choice}: {:?}",
            r.books
        );
        // The newer copy opens with the same choice.
        until(&mut app, |a| {
            a.session
                .as_ref()
                .and_then(|s| s.doc.meta.path.clone())
                .is_some_and(|p| p != old)
        });
        let key = app.session.as_ref().unwrap().key.0.clone();
        let want = if choice == "off" {
            crate::position_sync::Choice::Off
        } else {
            crate::position_sync::Choice::Server(choice.into())
        };
        assert_eq!(app.position_sync_book_choice(&key), Some(want));
        app.tick(Instant::now());
        assert!(
            s.requests().iter().all(|q| !q.path.starts_with("/sync")),
            "{choice}: {:?}",
            s.requests()
                .iter()
                .map(|q| q.path.clone())
                .collect::<Vec<_>>()
        );
    }
}

/// The rows of the level open now that begin with `title` or hold it
/// after a state word.
fn rows_for(app: &App, title: &str) -> Vec<String> {
    items(app)
        .into_iter()
        .filter(|t| t.contains(title))
        .collect()
}

/// Sets the date kept for the book `file` in `folder`'s record.
fn record_date(folder: &Path, file: &str, updated: Option<&str>) {
    record::update(folder, |r| {
        r.books.get_mut(file).unwrap().updated = updated.map(str::to_owned);
    })
    .unwrap();
}

#[test]
fn a_newer_copy_is_shown_by_entry_id_and_downloads_beside_the_old() {
    // Two entries with the same title; only the first was downloaded.
    let entries = format!(
        "{}{}",
        entry(
            1,
            "Moby-Dick",
            "Herman Melville",
            "/get/1",
            "text/plain",
            None
        ),
        entry(2, "Moby-Dick", "Ada Example", "/get/2", "text/plain", None)
    );
    let s = StandIn::start(move |req| match req.path.as_str() {
        "/opds" => Some(feed(&entries)),
        "/get/1" | "/get/2" => Some(file(req, "text/plain", &text_body(3000), None)),
        _ => None,
    });
    let (mut app, dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_book(&mut app, "Example Library", "Moby-Dick, Herman");
    enter_on(&mut app, "Download for later");
    settle(&mut app);
    let folder = folder_of(&dir, "lib");
    let old = "melville-moby-dick.txt";
    assert_eq!(books_in(&folder), [old]);
    std::fs::write(folder.join(old), b"the old copy").unwrap();

    // Kept with an older date than the catalog's: the row says so first,
    // and only for the entry with the same id.
    record_date(&folder, old, Some("2026-11-01T00:00:00Z"));
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Example Library");
    let rows = rows_for(&app, "Moby-Dick");
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows[0].starts_with("Newer copy. Moby-Dick"), "{rows:?}");
    assert!(rows[1].starts_with("Moby-Dick"), "{rows:?}");

    // A date that does not parse, or none, is never newer.
    for kept in [Some("not a date"), None] {
        record_date(&folder, old, kept);
        app.dispatch(Command::Action(ActionId::Catalogs));
        enter_on(&mut app, "Example Library");
        let rows = rows_for(&app, "Moby-Dick");
        assert!(
            rows[0].starts_with("Downloaded. Moby-Dick"),
            "{kept:?} {rows:?}"
        );
        enter_on(&mut app, "Downloaded. Moby-Dick");
        assert!(
            !items(&app).iter().any(|t| t == "Download the newer copy"),
            "{:?}",
            items(&app)
        );
    }

    // Older again: its actions offer the newer copy first.
    record_date(&folder, old, Some("2026-11-01T00:00:00Z"));
    open_book(&mut app, "Example Library", "Newer copy. Moby-Dick");
    assert_eq!(items(&app)[0], "Download the newer copy");
    let gets = s.gets().len();
    enter_on(&mut app, "Download the newer copy");
    settle(&mut app);
    assert_eq!(s.gets().len(), gets + 1);
    // The old file is kept as it was; the new one is beside it.
    assert_eq!(std::fs::read(folder.join(old)).unwrap(), b"the old copy");
    let files = books_in(&folder);
    assert_eq!(files.len(), 2, "{files:?}");
    // The newest copy matches the catalog: the row says Downloaded.
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Example Library");
    let rows = rows_for(&app, "Moby-Dick");
    assert!(rows[0].starts_with("Downloaded. Moby-Dick"), "{rows:?}");
}

/// The downloads folder setting refuses a drive or share alone, in words.
#[test]
fn a_whole_drive_is_never_the_downloads_folder() {
    let (mut app, _dir) = app_with(&[]);
    let root = if cfg!(windows) { "D:\\" } else { "/" };
    let e = app
        .set_setting("catalogs.folder", serde_json::json!(root))
        .unwrap_err();
    assert!(
        e.to_string()
            .contains("choose a folder inside the drive or share"),
        "{e}"
    );
    let e = app
        .set_setting("catalogs.folder", serde_json::json!("books"))
        .unwrap_err();
    assert!(e.to_string().contains("must be a full path"), "{e}");
}

/// Progress is said at most once in ten seconds, and never over
/// continuous reading; the row carries the percent.
#[test]
fn progress_is_said_rarely() {
    let s = one_book("Moby-Dick", "text/plain", Some(1_600_000), |req| {
        let mut r = file(req, "text/plain", &text_body(1_600_000), None);
        r.pace = Duration::from_millis(5);
        r
    });
    let (mut app, _dir) = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_book(&mut app, "Example Library", "Moby-Dick");
    enter_on(&mut app, "Download for later");
    let mut said = Vec::new();
    let start = Instant::now();
    loop {
        app.tick(Instant::now());
        let t = app.status_text().to_owned();
        if t.contains("percent") && said.last() != Some(&t) {
            said.push(t);
        }
        let running = app
            .catalog_downloads
            .items
            .iter()
            .any(|i| matches!(i.state, State::Running(_) | State::Waiting));
        if !running {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(said.len() <= 1, "{said:?}");
}
