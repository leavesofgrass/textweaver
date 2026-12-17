//! Browsing against a stand-in catalog in this process, on the loopback
//! address, on a port the system picks. Nothing here reaches any network
//! or the system's password store: the servers live in the settings of a
//! test app, and the passwords in [`SessionServers`].

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use textweaver_keymap::ActionId;
use textweaver_store::{CatalogServer, Paths};

use super::servers::{SavedServers, TestServers};
use crate::app::{App, AppConfig, ListKind};
use crate::command::{Command, Confirm, PromptPurpose};
use crate::list_model::ListKey;

/// What the stand-in answers for one path: status, headers, body, and a
/// wait before answering.
#[derive(Clone)]
struct Page {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
    wait: Duration,
}

fn atom(body: &str) -> Page {
    Page {
        status: 200,
        headers: vec![(
            "Content-Type".into(),
            "application/atom+xml;profile=opds-catalog".into(),
        )],
        body: body.into(),
        wait: Duration::ZERO,
    }
}

type Routes = Arc<dyn Fn(&str, Option<&str>) -> Option<Page> + Send + Sync>;

/// The requests seen: each one's path and sign-in header.
type Seen = Arc<Mutex<Vec<(String, Option<String>)>>>;

/// A stand-in OPDS server: one connection per request.
struct StandIn {
    port: u16,
    seen: Seen,
}

impl StandIn {
    fn start(
        routes: impl Fn(&str, Option<&str>) -> Option<Page> + Send + Sync + 'static,
    ) -> StandIn {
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

    /// The paths asked for, in order.
    fn paths(&self) -> Vec<String> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .map(|(p, _)| p.clone())
            .collect()
    }

    /// The sign-in header of each request, in order.
    fn sign_ins(&self) -> Vec<Option<String>> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .map(|(_, a)| a.clone())
            .collect()
    }
}

fn serve(mut stream: std::net::TcpStream, routes: &Routes, log: &Seen) {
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
    let auth = lines
        .filter_map(|l| l.split_once(':'))
        .find(|(n, _)| n.trim().eq_ignore_ascii_case("authorization"))
        .map(|(_, v)| v.trim().to_owned());
    log.lock().unwrap().push((path.clone(), auth.clone()));
    let page = routes(&path, auth.as_deref()).unwrap_or(Page {
        status: 404,
        headers: Vec::new(),
        body: String::new(),
        wait: Duration::ZERO,
    });
    std::thread::sleep(page.wait);
    let mut out = format!(
        "HTTP/1.1 {} Answer\r\nConnection: close\r\nContent-Length: {}\r\n",
        page.status,
        page.body.len()
    );
    for (n, v) in &page.headers {
        out.push_str(&format!("{n}: {v}\r\n"));
    }
    out.push_str("\r\n");
    let _ = stream.write_all(out.as_bytes());
    let _ = stream.write_all(page.body.as_bytes());
}

const FEED_HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom" xmlns:dcterms="http://purl.org/dc/terms/">
<id>urn:example:feed</id><updated>2026-12-01T00:00:00Z</updated>"#;

/// A feed titled `title` with `links` and `entries`.
fn feed(title: &str, links: &str, entries: &str) -> String {
    format!("{FEED_HEAD}<title>{title}</title>{links}{entries}</feed>")
}

fn level_entry(title: &str, href: &str) -> String {
    format!(
        r#"<entry><title>{title}</title><id>urn:example:{href}</id><updated>2026-12-01T00:00:00Z</updated>
<link rel="subsection" href="{href}" type="application/atom+xml;profile=opds-catalog;kind=acquisition"/></entry>"#
    )
}

fn book_entry(title: &str, author: &str, n: usize) -> String {
    format!(
        r#"<entry><title>{title}</title><id>urn:example:book{n}</id><updated>2026-12-01T00:00:00Z</updated>
<author><name>{author}</name></author>
<link rel="http://opds-spec.org/acquisition" href="/get/{n}.epub" type="application/epub+zip" length="1258291"/>
<link rel="http://opds-spec.org/acquisition" href="/get/{n}.txt" type="text/plain"/></entry>"#
    )
}

/// The stand-in's catalog: a first page with a level, a book and a
/// search; the level of two pages; a slow level; search results.
fn library() -> StandIn {
    StandIn::start(|path, _| {
        let page = match path {
            "/opds" => feed(
                "Example Library",
                r#"<link rel="search" type="application/atom+xml" href="/search?q={searchTerms}"/>"#,
                &format!(
                    "{}{}{}",
                    level_entry("Classics", "/classics"),
                    level_entry("Slow shelf", "/slow"),
                    book_entry("Moby-Dick", "Herman Melville", 1)
                ),
            ),
            "/classics" => feed(
                "Classics",
                r#"<link rel="next" href="/classics2"/>"#,
                &format!(
                    "{}{}",
                    book_entry("Emma", "Jane Austen", 2),
                    book_entry("Persuasion", "Jane Austen", 3)
                ),
            ),
            // The next link repeats the first page: the level ends.
            "/classics2" => feed(
                "Classics",
                r#"<link rel="next" href="/classics"/>"#,
                &book_entry("Middlemarch", "George Eliot", 4),
            ),
            "/slow" => {
                let mut p = atom(&feed(
                    "Slow shelf",
                    "",
                    &book_entry("Late", "Ada Example", 5),
                ));
                p.wait = Duration::from_secs(3);
                return Some(p);
            }
            p if p.starts_with("/search?q=") => {
                feed("Search results", "", &book_entry("Emma", "Jane Austen", 2))
            }
            _ => return None,
        };
        Some(atom(&page))
    })
}

fn server(name: &str, catalog: &str) -> CatalogServer {
    CatalogServer {
        name: name.into(),
        catalog: catalog.into(),
        search_all: true,
        ..CatalogServer::default()
    }
}

fn app_with(servers: &[(&str, CatalogServer)]) -> App {
    let mut app = App::new(AppConfig::for_tests());
    for (id, s) in servers {
        app.settings
            .catalogs
            .servers
            .insert((*id).to_owned(), s.clone());
    }
    app
}

fn key(app: &mut App, k: ListKey) {
    app.dispatch(Command::ListKey(k));
}

/// Runs the tick until no request is under way.
fn settle(app: &mut App) {
    let start = Instant::now();
    while app.catalog_browse.job.is_some() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the request never ended"
        );
        std::thread::sleep(Duration::from_millis(10));
        app.tick(Instant::now());
    }
}

fn items(app: &App) -> Vec<String> {
    app.list_model()
        .map(|l| l.items.clone())
        .unwrap_or_default()
}

fn title(app: &App) -> String {
    app.list_model()
        .map(|l| l.title.clone())
        .unwrap_or_default()
}

fn focus_on(app: &mut App, text: &str) {
    let i = items(app)
        .iter()
        .position(|t| t.starts_with(text))
        .unwrap_or_else(|| panic!("no row {text}: {:?}", items(app)));
    if let Some(l) = app.list_model.as_mut() {
        l.selected = i;
    }
}

fn enter_on(app: &mut App, text: &str) {
    focus_on(app, text);
    key(app, ListKey::Enter);
    settle(app);
}

fn open_catalog(app: &mut App) {
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(app, "Example Library");
}

#[test]
fn the_servers_list_asks_nothing_of_any_server() {
    let s = library();
    let mut app = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    app.dispatch(Command::Action(ActionId::Catalogs));
    assert_eq!(app.list, Some(ListKind::Catalog));
    assert_eq!(title(&app), "Catalogs");
    assert_eq!(
        items(&app),
        [
            "Example Library.",
            "Add a server",
            "Add a known catalog",
            "Search all catalogs"
        ]
    );
    std::thread::sleep(Duration::from_millis(100));
    assert!(s.paths().is_empty(), "{:?}", s.paths());
}

#[test]
fn with_no_server_the_list_says_how_to_add_one() {
    let mut app = app_with(&[]);
    app.dispatch(Command::Action(ActionId::Catalogs));
    assert_eq!(
        items(&app),
        ["Add a server", "Add a known catalog", "Search all catalogs"]
    );
    let none = app.msg("catalog-no-server");
    assert!(app.status_text().contains(&none), "{}", app.status_text());
}

#[test]
fn a_server_with_sync_only_says_so() {
    let mut only_sync = server("Reading sync", "");
    only_sync.sync = "https://sync.example.org".into();
    let mut app = app_with(&[("sync", only_sync)]);
    app.dispatch(Command::Action(ActionId::Catalogs));
    assert_eq!(items(&app)[0], "Reading sync. Position sync only.");
}

#[test]
fn levels_go_in_and_up_and_land_on_the_row_left() {
    let s = library();
    let mut app = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_catalog(&mut app);
    assert_eq!(title(&app), "Example Library");
    assert_eq!(
        items(&app),
        [
            "Search this catalog",
            "Classics",
            "Slow shelf",
            "Moby-Dick, Herman Melville. EPUB, Text."
        ]
    );
    let said = app.status_text().to_owned();
    assert!(said.contains("Example Library"), "{said}");
    enter_on(&mut app, "Classics");
    assert_eq!(title(&app), "Classics");
    // Searched where the level above searches (R8).
    assert_eq!(
        items(&app),
        [
            "Search this catalog",
            "Emma, Jane Austen. EPUB, Text.",
            "Persuasion, Jane Austen. EPUB, Text.",
            "More, page 2"
        ]
    );
    key(&mut app, ListKey::Backspace);
    settle(&mut app);
    assert_eq!(title(&app), "Example Library");
    let at = app.list_model().unwrap().selected;
    assert_eq!(items(&app)[at], "Classics");
}

#[test]
fn more_loads_the_next_page_only_when_asked_and_a_repeat_ends_the_level() {
    let s = library();
    let mut app = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_catalog(&mut app);
    enter_on(&mut app, "Classics");
    assert!(!s.paths().contains(&"/classics2".to_owned()));
    enter_on(&mut app, "More, page 2");
    assert_eq!(
        items(&app),
        [
            "Search this catalog",
            "Emma, Jane Austen. EPUB, Text.",
            "Persuasion, Jane Austen. EPUB, Text.",
            "Middlemarch, George Eliot. EPUB, Text."
        ]
    );
    // On the first new row.
    let at = app.list_model().unwrap().selected;
    assert_eq!(items(&app)[at], "Middlemarch, George Eliot. EPUB, Text.");
    // No cover, nothing ahead: only the pages chosen.
    assert_eq!(s.paths(), ["/opds", "/classics", "/classics2"]);
}

#[test]
fn escape_stops_a_load_and_stays_and_a_second_escape_leaves() {
    let s = library();
    let mut app = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_catalog(&mut app);
    focus_on(&mut app, "Slow shelf");
    key(&mut app, ListKey::Enter);
    assert!(app.catalog_browse.job.is_some());
    // Said once after a moment.
    std::thread::sleep(Duration::from_millis(600));
    app.tick(Instant::now());
    assert!(
        app.status_text().contains("Loading"),
        "{}",
        app.status_text()
    );
    key(&mut app, ListKey::Escape);
    assert!(app.catalog_browse.job.is_none());
    assert!(
        app.status_text().contains("Stopped."),
        "{}",
        app.status_text()
    );
    assert_eq!(app.list, Some(ListKind::Catalog));
    assert_eq!(title(&app), "Example Library");
    key(&mut app, ListKey::Escape);
    assert_eq!(app.list, None);
    assert!(app.list_model().is_none());
}

#[test]
fn typing_filters_the_rows_loaded() {
    let s = library();
    let mut app = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_catalog(&mut app);
    enter_on(&mut app, "Classics");
    for c in "pers".chars() {
        key(&mut app, ListKey::Char(c));
    }
    assert_eq!(items(&app), ["Persuasion, Jane Austen. EPUB, Text."]);
    for _ in 0..4 {
        key(&mut app, ListKey::Backspace);
    }
    assert_eq!(items(&app).len(), 4);
    // Across the title and the author.
    for c in "emma, jane".chars() {
        key(&mut app, ListKey::Char(c));
    }
    assert_eq!(items(&app), ["Emma, Jane Austen. EPUB, Text."]);
    assert_eq!(s.paths(), ["/opds", "/classics"]);
}

#[test]
fn a_book_offers_its_actions_formats_and_details() {
    let s = library();
    let mut app = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_catalog(&mut app);
    enter_on(&mut app, "Moby-Dick");
    assert_eq!(title(&app), "Moby-Dick");
    assert_eq!(
        items(&app),
        [
            "Download and read",
            "Download for later",
            "Other formats",
            "Details",
            "Open the web page"
        ]
    );
    enter_on(&mut app, "Other formats");
    assert_eq!(items(&app)[0], "EPUB, 1.2 megabytes");
    key(&mut app, ListKey::Backspace);
    let at = app.list_model().unwrap().selected;
    assert_eq!(items(&app)[at], "Other formats");
    enter_on(&mut app, "Details");
    let facts = items(&app);
    assert_eq!(facts[0], "Title: Moby-Dick");
    assert!(
        facts
            .iter()
            .any(|f| f == "Accessibility: No information is available."),
        "{facts:?}"
    );
    // The host only, never the address.
    assert!(facts.iter().all(|f| !f.contains("/opds")), "{facts:?}");
    key(&mut app, ListKey::Backspace);
    enter_on(&mut app, "Download and read");
    let not_built = app.msg("catalog-download-not-built");
    assert!(app.status_text().contains(&not_built));
    // Nothing was fetched for the book.
    assert_eq!(s.paths(), ["/opds"]);
}

#[test]
fn search_this_catalog_shows_results_as_a_level() {
    let s = library();
    let mut app = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_catalog(&mut app);
    key(&mut app, ListKey::Enter);
    assert_eq!(app.prompt_purpose, PromptPurpose::CatalogSearch);
    app.dispatch(Command::Answer("emma".into()));
    settle(&mut app);
    assert_eq!(
        items(&app),
        ["Search this catalog", "Emma, Jane Austen. EPUB, Text."]
    );
    assert!(
        s.paths().iter().any(|p| p == "/search?q=emma"),
        "{:?}",
        s.paths()
    );
    key(&mut app, ListKey::Backspace);
    settle(&mut app);
    assert_eq!(title(&app), "Example Library");
}

#[test]
fn search_all_lists_each_server_first_and_one_failing_does_not_stop_others() {
    let s = library();
    let gone = TcpListener::bind("127.0.0.1:0").unwrap();
    let gone_url = format!(
        "http://127.0.0.1:{}/opds",
        gone.local_addr().unwrap().port()
    );
    drop(gone);
    let mut app = app_with(&[
        ("a-lib", server("Example Library", &s.url("/opds"))),
        ("b-gone", server("Closed Shop", &gone_url)),
    ]);
    app.dispatch(Command::Action(ActionId::CatalogSearchAll));
    assert_eq!(app.prompt_purpose, PromptPurpose::CatalogSearchAll);
    app.dispatch(Command::Answer("emma".into()));
    settle(&mut app);
    let rows = items(&app);
    assert_eq!(rows[0], "Example Library: Emma, Jane Austen. EPUB, Text.");
    assert!(rows[1].starts_with("Skipped Closed Shop"), "{rows:?}");
}

#[test]
fn the_place_is_remembered_per_server_and_user() {
    let s = library();
    let dir = tempfile::tempdir().unwrap();
    let lib = server("Example Library", &s.url("/opds"));
    {
        let mut app = app_with(&[("lib", lib.clone())]);
        app.paths = Some(Paths::under(dir.path()));
        open_catalog(&mut app);
        enter_on(&mut app, "Classics");
    }
    let saved = std::fs::read_to_string(dir.path().join("state").join("catalog-places.json"))
        .or_else(|_| {
            let paths = Paths::under(dir.path());
            std::fs::read_to_string(paths.state_dir().join("catalog-places.json"))
        })
        .unwrap();
    assert!(saved.contains("classics"), "{saved}");
    let mut app = app_with(&[("lib", lib.clone())]);
    app.paths = Some(Paths::under(dir.path()));
    open_catalog(&mut app);
    assert_eq!(title(&app), "Classics");
    // A user name changed: the place is forgotten.
    let mut other = lib;
    other.username = "reader".into();
    let mut app = app_with(&[("lib", other)]);
    app.paths = Some(Paths::under(dir.path()));
    open_catalog(&mut app);
    assert_eq!(title(&app), "Example Library");
}

#[test]
fn a_sign_in_asks_about_plain_http_then_the_password_and_says_signed_in() {
    let s = StandIn::start(|path, auth| {
        if path != "/opds" {
            return None;
        }
        match auth {
            Some(a) if a.starts_with("Basic ") => Some(atom(&feed("Members", "", ""))),
            _ => Some(Page {
                status: 401,
                headers: vec![("WWW-Authenticate".into(), "Basic realm=\"members\"".into())],
                body: String::new(),
                wait: Duration::ZERO,
            }),
        }
    });
    let mut lib = server("Members Shelf", &s.url("/opds"));
    lib.username = "ada".into();
    let mut app = app_with(&[("m", lib)]);
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Members Shelf");
    assert_eq!(app.prompt_purpose, PromptPurpose::CatalogPassword);
    assert!(PromptPurpose::CatalogPassword.is_secret());
    app.dispatch(Command::Answer("example-pass".into()));
    settle(&mut app);
    // Plain HTTP: asked before the password is sent.
    assert!(app.confirmation_pending());
    assert!(
        app.status_text().contains("y or n"),
        "{}",
        app.status_text()
    );
    assert!(
        s.sign_ins().iter().all(Option::is_none),
        "{:?}",
        s.sign_ins()
    );
    app.dispatch(Command::Confirm(crate::command::Confirm::Yes));
    settle(&mut app);
    assert_eq!(title(&app), "Members");
    assert!(
        app.status_text().contains("Signed in as ada"),
        "{}",
        app.status_text()
    );
    assert!(
        s.sign_ins()
            .iter()
            .flatten()
            .any(|a| a.starts_with("Basic "))
    );
    // The servers list now says so.
    app.dispatch(Command::Action(ActionId::Catalogs));
    assert_eq!(items(&app)[0], "Members Shelf. Signed in as ada.");
    // Nothing secret in any row or message.
    assert!(!app.status_text().contains("example-pass"));
}

#[test]
fn a_failure_says_a_fixed_reason_and_the_list_stays() {
    let s = library();
    let mut app = app_with(&[("lib", server("Example Library", &s.url("/nothing")))]);
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Example Library");
    let said = app.status_text().to_owned();
    assert!(said.contains("Example Library"), "{said}");
    assert!(!said.contains("127.0.0.1"), "{said}");
    assert_eq!(app.list, Some(ListKind::Catalog));
    assert_eq!(title(&app), "Catalogs");
}

#[test]
fn a_secret_address_is_never_shown_nor_opened_as_a_web_page() {
    let s = StandIn::start(|path, _| match path {
        "/opds/example-key-123" => Some(atom(&feed(
            "Private Shelf",
            "",
            &format!(
                "{}{}",
                level_entry("Shelf two", "/opds/example-key-123/two"),
                book_entry("Emma", "Jane Austen", 2)
            ),
        ))),
        "/opds/example-key-123/two" => Some(atom(&feed("Shelf two", "", ""))),
        _ => None,
    });
    let mut entry = server("Private Shelf", "");
    entry.address_is_secret = true;
    entry.plain_http_allowed = true;
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(&[("p", entry)]);
    app.paths = Some(Paths::under(dir.path()));
    let saved = TestServers::default();
    saved
        .state()
        .secret
        .insert("p".into(), s.url("/opds/example-key-123"));
    app.set_saved_servers(Box::new(saved));
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Private Shelf");
    assert_eq!(title(&app), "Private Shelf");
    enter_on(&mut app, "Shelf two");
    // The place file holds no key, no address and no host.
    let places = std::fs::read_to_string(
        Paths::under(dir.path())
            .state_dir()
            .join("catalog-places.json"),
    )
    .unwrap();
    assert!(places.contains("two"), "{places}");
    assert!(
        !places.contains("example-key") && !places.contains("127.0.0.1"),
        "{places}"
    );
    key(&mut app, ListKey::Backspace);
    settle(&mut app);
    enter_on(&mut app, "Emma");
    enter_on(&mut app, "Open the web page");
    // The entry names no page, and the catalog's own address holds a key:
    // nothing is offered (R2).
    assert!(!app.confirmation_pending());
    let none = app.msg("catalog-no-web-page");
    assert!(app.status_text().contains(&none), "{}", app.status_text());
    enter_on(&mut app, "Details");
    assert!(
        items(&app).iter().all(|f| !f.contains("example-key")),
        "{:?}",
        items(&app)
    );
}

#[test]
fn reload_asks_again_and_switch_names_the_catalog() {
    let s = library();
    let mut app = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_catalog(&mut app);
    app.dispatch(Command::Action(ActionId::CatalogReload));
    settle(&mut app);
    assert_eq!(s.paths(), ["/opds", "/opds"]);
    app.dispatch(Command::Action(ActionId::CatalogSwitch));
    assert_eq!(title(&app), "Switch catalog");
    enter_on(&mut app, "Example Library");
    assert!(app.status_text().contains("Example Library"));
    // Kept in memory: no request.
    assert_eq!(s.paths().len(), 2);
}

// ---- A server changed while open, and a password proven first ----

/// The Basic sign-in of "ada" with "example-pass".
const GOOD: &str = "Basic YWRhOmV4YW1wbGUtcGFzcw==";

/// A members-only catalog: a first page and one level, each only for
/// [`GOOD`]; any other sign-in is refused, none is asked for.
fn members() -> StandIn {
    StandIn::start(|path, auth| {
        if path != "/opds" && path != "/shelf" {
            return None;
        }
        let ask = |realm: &str| Page {
            status: 401,
            headers: vec![(
                "WWW-Authenticate".into(),
                format!("Basic realm=\"{realm}\""),
            )],
            body: String::new(),
            wait: Duration::ZERO,
        };
        match auth {
            Some(a) if a == GOOD => Some(atom(&if path == "/opds" {
                feed("Members", "", &level_entry("Shelf", "/shelf"))
            } else {
                feed("Shelf", "", &book_entry("Emma", "Jane Austen", 2))
            })),
            _ => Some(ask("members")),
        }
    })
}

fn member_entry(s: &StandIn, plain_http: bool) -> CatalogServer {
    let mut e = server("Members Shelf", &s.url("/opds"));
    e.username = "ada".into();
    e.plain_http_allowed = plain_http;
    e
}

fn members_app(s: &StandIn, plain_http: bool) -> (App, TestServers) {
    let mut app = app_with(&[("m", member_entry(s, plain_http))]);
    let saved = TestServers::default();
    app.set_saved_servers(Box::new(saved.clone()));
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Members Shelf");
    (app, saved)
}

fn answer(app: &mut App, text: &str) {
    app.dispatch(Command::Answer(text.into()));
    settle(app);
}

fn asks_password(app: &App) -> bool {
    app.mode.is_prompt() && app.prompt_purpose == PromptPurpose::CatalogPassword
}

fn good_sign_ins(s: &StandIn) -> usize {
    s.sign_ins().iter().flatten().filter(|a| *a == GOOD).count()
}

#[test]
fn a_typo_is_never_held_and_the_right_password_is_held_once_accepted() {
    let s = members();
    let (mut app, saved) = members_app(&s, true);
    assert!(asks_password(&app));
    answer(&mut app, "exampel-pass");
    // Refused: asked again, and the typo never reached the saved servers.
    assert!(asks_password(&app), "{}", app.status_text());
    assert!(saved.state().held.is_empty());
    assert_eq!(saved.state().refused, 0);
    // Never "Signed in" before the server accepts.
    assert!(
        !app.status_text().contains("Signed in"),
        "{}",
        app.status_text()
    );
    answer(&mut app, "example-pass");
    assert_eq!(title(&app), "Members");
    assert_eq!(saved.state().held, ["example-pass"]);
    assert!(app.status_text().contains("Signed in as ada"));
}

#[test]
fn three_refusals_stop_asking_until_the_server_is_opened_again() {
    let s = members();
    let (mut app, saved) = members_app(&s, true);
    for _ in 0..3 {
        assert!(asks_password(&app));
        answer(&mut app, "wrong-pass");
    }
    assert!(!asks_password(&app));
    assert_eq!(app.list, Some(ListKind::Catalog));
    assert!(saved.state().held.is_empty());
    // Opened again by the reader: asked again.
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Members Shelf");
    assert!(asks_password(&app));
}

#[test]
fn escape_at_the_password_sends_and_holds_nothing() {
    let s = members();
    let (mut app, saved) = members_app(&s, true);
    assert!(asks_password(&app));
    app.dispatch(Command::Cancel);
    assert!(!asks_password(&app));
    assert_eq!(app.list, Some(ListKind::Catalog));
    assert!(saved.state().held.is_empty());
    assert!(
        s.sign_ins().iter().all(Option::is_none),
        "{:?}",
        s.sign_ins()
    );
}

#[test]
fn no_or_escape_at_the_plain_http_question_drops_the_typed_password() {
    for escape in [false, true] {
        let s = members();
        let (mut app, saved) = members_app(&s, false);
        answer(&mut app, "example-pass");
        assert!(app.confirmation_pending(), "{}", app.status_text());
        if escape {
            app.dispatch(Command::Cancel);
        } else {
            app.dispatch(Command::Confirm(Confirm::No));
        }
        settle(&mut app);
        assert!(!app.confirmation_pending());
        assert!(saved.state().held.is_empty());
        assert!(s.sign_ins().iter().all(Option::is_none));
        // Nothing kept in the client either: the next try asks again.
        app.dispatch(Command::Action(ActionId::Catalogs));
        enter_on(&mut app, "Members Shelf");
        assert!(asks_password(&app), "escape {escape}");
        assert!(s.sign_ins().iter().all(Option::is_none));
    }
}

#[test]
fn a_yes_taken_back_while_open_drops_the_client_and_its_sign_in() {
    let s = members();
    let (mut app, saved) = members_app(&s, false);
    answer(&mut app, "example-pass");
    app.dispatch(Command::Confirm(Confirm::Yes));
    settle(&mut app);
    assert_eq!(title(&app), "Members");
    assert_eq!(saved.state().held, ["example-pass"]);
    let sent = good_sign_ins(&s);
    // The reader takes back plain HTTP in the server's settings; lane
    // 3b's module answers no from now on. No call reaches browsing.
    {
        let mut st = saved.state();
        let entry = member_entry(&s, false);
        let pass = st.session.password("m", &entry);
        st.session.take_back("m");
        // The password stays; only the yes to plain HTTP goes.
        if let Some(p) = pass {
            st.session.hold_password("m", &entry, p);
        }
    }
    enter_on(&mut app, "Shelf");
    // Not one more sign-in sent: plain HTTP is asked about again.
    assert_eq!(good_sign_ins(&s), sent);
    assert!(app.confirmation_pending(), "{}", app.status_text());
}

#[test]
fn sign_out_while_open_sends_no_password_again() {
    let s = members();
    let (mut app, saved) = members_app(&s, true);
    answer(&mut app, "example-pass");
    assert_eq!(title(&app), "Members");
    let sent = good_sign_ins(&s);
    // Sign out in lane 3b's dialog: the password goes, the epoch moves.
    {
        let mut st = saved.state();
        st.session.take_back("m");
        st.epoch += 1;
    }
    enter_on(&mut app, "Shelf");
    assert_eq!(good_sign_ins(&s), sent);
    assert!(asks_password(&app), "{}", app.status_text());
    // The servers list no longer says signed in.
    app.dispatch(Command::Cancel);
    app.dispatch(Command::Action(ActionId::Catalogs));
    assert_eq!(items(&app)[0], "Members Shelf.");
}

#[test]
fn an_address_edited_while_open_never_reaches_the_old_host() {
    let old = library();
    let new = library();
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(&[("lib", server("Example Library", &old.url("/opds")))]);
    app.paths = Some(Paths::under(dir.path()));
    open_catalog(&mut app);
    enter_on(&mut app, "Classics");
    assert_eq!(old.paths(), ["/opds", "/classics"]);
    // The reader edits the address; browsing is not told.
    app.settings
        .catalogs
        .servers
        .get_mut("lib")
        .unwrap()
        .catalog = new.url("/opds");
    enter_on(&mut app, "More, page 2");
    settle(&mut app);
    assert_eq!(old.paths(), ["/opds", "/classics"]);
    assert_eq!(new.paths(), ["/opds"]);
    assert_eq!(title(&app), "Example Library");
    // A later run: the old place is not used at the new address.
    let mut app = app_with(&[("lib", server("Example Library", &new.url("/opds")))]);
    app.paths = Some(Paths::under(dir.path()));
    open_catalog(&mut app);
    assert_eq!(title(&app), "Example Library");
    assert_eq!(old.paths(), ["/opds", "/classics"]);
}

#[test]
fn a_changed_or_forgotten_server_is_dropped_and_its_place_removed() {
    let s = library();
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    app.paths = Some(Paths::under(dir.path()));
    open_catalog(&mut app);
    enter_on(&mut app, "Classics");
    let shown = app.catalog_server_changed("lib");
    app.adopt(&shown, false);
    assert!(!app.catalog_browse.servers.contains_key("lib"));
    assert_eq!(title(&app), "Catalogs");
    // The place stays for the same address and user.
    open_catalog(&mut app);
    assert_eq!(title(&app), "Classics");
    app.catalog_server_forgotten("lib");
    let places = Paths::under(dir.path())
        .state_dir()
        .join("catalog-places.json");
    let text = std::fs::read_to_string(places).unwrap_or_default();
    assert!(!text.contains("classics"), "{text}");
}

// ---- The review's missing tests ----

#[test]
fn the_home_question_and_a_links_question_are_apart() {
    use std::sync::atomic::{AtomicU16, Ordering};
    // The stand-in's page names its own port in the link.
    let port = Arc::new(AtomicU16::new(0));
    let in_page = Arc::clone(&port);
    let s = StandIn::start(move |path, _| match path {
        "/opds" => {
            let link = format!(
                "http://shelf.example:{}/shelf",
                in_page.load(Ordering::Relaxed)
            );
            Some(atom(&feed("Home Shelf", "", &level_entry("Shelf", &link))))
        }
        "/shelf" => Some(atom(&feed("Shelf", "", ""))),
        _ => None,
    });
    let at = std::net::SocketAddr::from(([127, 0, 0, 1], s.port));
    port.store(at.port(), Ordering::Relaxed);
    let saved = TestServers::default();
    let entry = server(
        "Home Shelf",
        &format!("http://home.example:{}/opds", at.port()),
    );
    let mut app = app_with(&[("h", entry)]);
    app.set_saved_servers(Box::new(saved.clone()));
    app.catalog_browse.test_hosts = Some((
        vec![("home.example".into(), at), ("shelf.example".into(), at)],
        Vec::new(),
    ));
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Home Shelf");
    // The server's own private address: the home question.
    let home_q = app.status_text().to_owned();
    assert!(app.confirmation_pending(), "{home_q}");
    assert!(home_q.contains("own network"), "{home_q}");
    assert!(s.paths().is_empty());
    app.dispatch(Command::Confirm(Confirm::Yes));
    settle(&mut app);
    assert_eq!(title(&app), "Home Shelf");
    assert!(
        saved
            .state()
            .session
            .home("h", &app.settings.catalogs.servers["h"])
    );
    // A link into the private network: asked apart, the yes above does
    // not answer it.
    enter_on(&mut app, "Shelf");
    let link_q = app.status_text().to_owned();
    assert!(app.confirmation_pending(), "{link_q}");
    assert!(link_q.contains("shelf.example"), "{link_q}");
    assert_ne!(link_q, home_q);
    app.dispatch(Command::Confirm(Confirm::No));
    settle(&mut app);
    assert_eq!(s.paths(), ["/opds"]);
    // A yes to the link follows it, and is not kept as the home answer.
    enter_on(&mut app, "Shelf");
    app.dispatch(Command::Confirm(Confirm::Yes));
    settle(&mut app);
    assert_eq!(title(&app), "Shelf");
    assert_eq!(s.paths(), ["/opds", "/shelf"]);
}

#[test]
fn a_title_is_cleaned_and_cut_in_its_row_and_the_list_title() {
    let long = "Long ".repeat(40);
    let s = StandIn::start(move |path, _| match path {
        "/opds" => Some(atom(&feed(
            "Odd Titles",
            "",
            &format!(
                "{}{}",
                level_entry(&format!("{long}shelf"), "/long"),
                // A C1 control (as a character reference), a direction
                // override and a zero-width space.
                book_entry("Bad&#x9F;\u{202e}\u{200b}Title", "Ada Example", 1)
            ),
        ))),
        "/long" => Some(atom(&feed(&format!("{long}shelf"), "", ""))),
        _ => None,
    });
    let mut app = app_with(&[("o", server("Odd Titles", &s.url("/opds")))]);
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Odd Titles");
    let rows = items(&app);
    let book = rows
        .iter()
        .find(|r| r.contains("Ada Example"))
        .unwrap_or_else(|| panic!("{rows:?}"));
    assert!(
        book.chars()
            .all(|c| !c.is_control() && !matches!(c, '\u{202e}' | '\u{200b}')),
        "{book:?}"
    );
    // The control is a space; the invisible marks are gone.
    assert!(book.starts_with("Bad Title, "), "{book:?}");
    let level = rows.iter().find(|r| r.starts_with("Long")).unwrap();
    assert!(level.chars().count() <= 130, "{}", level.chars().count());
    enter_on(&mut app, "Long");
    assert!(title(&app).chars().count() <= 120, "{}", title(&app));
    assert!(title(&app).starts_with("Long"));
}

#[test]
fn pages_are_dropped_oldest_server_first_and_ten_minutes_after_leaving() {
    let a = library();
    let b = library();
    let mut app = app_with(&[
        ("a", server("Library A", &a.url("/opds"))),
        ("b", server("Library B", &b.url("/opds"))),
    ]);
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Library A");
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Library B");
    let loaded = |app: &App, id: &str| app.catalog_browse.servers[id].levels[0].loaded;
    assert!(loaded(&app, "a") && loaded(&app, "b"));
    // Over the limit: the server not shown goes first.
    app.catalog_browse.servers.get_mut("a").unwrap().levels[0].bytes = super::CACHE_BYTES;
    app.catalog_browse.trim();
    assert!(!loaded(&app, "a"));
    assert!(loaded(&app, "b"));
    // Left more than ten minutes ago: dropped; the one shown stays.
    enter_on(&mut app, "Classics");
    app.dispatch(Command::Action(ActionId::Catalogs));
    enter_on(&mut app, "Library A");
    let later = Instant::now() + super::KEEP_FOR + Duration::from_secs(1);
    app.catalog_browse.expire(later);
    assert!(!loaded(&app, "b"));
    assert!(loaded(&app, "a"));
}

#[test]
fn search_all_skips_a_server_that_needs_a_password_and_never_asks() {
    let lib = library();
    let m = members();
    let mut app = app_with(&[
        ("a-lib", server("Example Library", &lib.url("/opds"))),
        ("m", member_entry(&m, true)),
    ]);
    app.dispatch(Command::Action(ActionId::CatalogSearchAll));
    app.dispatch(Command::Answer("emma".into()));
    settle(&mut app);
    assert!(!asks_password(&app));
    let rows = items(&app);
    assert_eq!(rows[0], "Example Library: Emma, Jane Austen. EPUB, Text.");
    assert!(
        rows.iter().any(|r| r.starts_with("Skipped Members Shelf")),
        "{rows:?}"
    );
    assert!(m.sign_ins().iter().all(Option::is_none));
}

#[test]
fn escape_during_search_all_shows_what_was_found_and_who_was_not_asked() {
    let lib = library();
    let slow = StandIn::start(|_, _| {
        let mut p = atom(&feed("Slow", "", ""));
        p.wait = Duration::from_secs(3);
        Some(p)
    });
    let mut app = app_with(&[
        ("a-lib", server("Example Library", &lib.url("/opds"))),
        ("b-slow", server("Slow Shop", &slow.url("/opds"))),
        ("c-last", server("Last Shop", &lib.url("/opds"))),
    ]);
    app.dispatch(Command::Action(ActionId::CatalogSearchAll));
    app.dispatch(Command::Answer("emma".into()));
    let start = Instant::now();
    while app
        .catalog_browse
        .job
        .as_ref()
        .is_none_or(|j| j.server != "b-slow")
    {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(10));
        app.tick(Instant::now());
    }
    app.dispatch(Command::Cancel);
    assert!(app.catalog_browse.job.is_none());
    let rows = items(&app);
    assert_eq!(rows[0], "Example Library: Emma, Jane Austen. EPUB, Text.");
    assert!(
        rows.iter().any(|r| r.starts_with("Stopped Slow Shop")),
        "{rows:?}"
    );
    assert!(
        rows.iter().any(|r| r.starts_with("Stopped Last Shop")),
        "{rows:?}"
    );
}

#[test]
fn a_search_results_level_offers_search_this_catalog() {
    let s = library();
    let mut app = app_with(&[("lib", server("Example Library", &s.url("/opds")))]);
    open_catalog(&mut app);
    enter_on(&mut app, "Search this catalog");
    app.dispatch(Command::Answer("emma".into()));
    settle(&mut app);
    assert_eq!(
        items(&app),
        ["Search this catalog", "Emma, Jane Austen. EPUB, Text."]
    );
    // A level whose page has no search of its own can be searched too.
    key(&mut app, ListKey::Backspace);
    settle(&mut app);
    enter_on(&mut app, "Classics");
    assert_eq!(items(&app)[0], "Search this catalog");
    assert!(
        app.status_text().contains("Classics, 2 books."),
        "{}",
        app.status_text()
    );
}
