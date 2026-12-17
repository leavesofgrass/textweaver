//! The quiet check against a stand-in catalog in this process, on the
//! loopback address, on a port the system picks. Nothing here reaches any
//! network or the system's password store: every secret goes to the
//! in-memory credential store, shared by the tests of this process, so
//! each test that keeps a password uses a server id of its own. The two
//! minutes and the hours come through the test's own clock; no test waits
//! for them.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use textweaver_a11y::{LogAnnouncer, Shared};
use textweaver_components::credentials;
use textweaver_keymap::ActionId;
use textweaver_store::catalog_settings::credential_accounts;
use textweaver_store::{CatalogServer, Paths};

use super::{Checker, Skip, record};
use crate::app::{App, AppConfig};
use crate::catalog_servers::Endpoint;
use crate::command::{Command, Confirm};
use crate::list_model::PromptKey;
use crate::playback::Playback;

/// A day after the first check, in seconds.
const NEXT_DAY: u64 = 25 * 60 * 60;

/// The test clock's first day, in seconds since 1970.
const DAY_ONE: u64 = 1_800_000_000;

/// The Basic sign-in of "ada" with "example-pass".
const GOOD: &str = "Basic YWRhOmV4YW1wbGUtcGFzcw==";

/// Keeps `secret` for `account` in the memory store, switched to first,
/// so a test run alone never writes to the system's store.
fn keep_secret(account: &str, secret: &credentials::Password) -> Result<(), String> {
    textweaver_components::fake::memory_credentials();
    credentials::store_catalog_secret(account, secret)
}

/// Removes `account` from the memory store, switched to first.
fn forget_secret(account: &str) -> Result<bool, String> {
    textweaver_components::fake::memory_credentials();
    credentials::forget_catalog_secret(account)
}

/// What the stand-in serves now: the books on each page and the shelves'
/// dates; the tests change it between checks.
#[derive(Clone, Default)]
struct Shelf {
    /// Book numbers on the first page.
    books: Vec<usize>,
    /// Book numbers on the "newest" level; with any, the first page names
    /// it.
    newest: Vec<usize>,
    /// Shelves on the first page, each with its date.
    shelves: Vec<(&'static str, &'static str)>,
    /// Only this sign-in is let in; with `None`, anyone.
    members: bool,
    /// Answer every request with a server fault.
    broken: bool,
    /// Where the first page is; `None`: `/opds`.
    first_at: Option<String>,
    /// Where the first page says the "newest" level is (a path here, or a
    /// whole address elsewhere); `None`: `/new`.
    newest_at: Option<String>,
}

/// The requests seen: each one's path and sign-in header.
type Seen = Arc<Mutex<Vec<(String, Option<String>)>>>;

struct StandIn {
    port: u16,
    seen: Seen,
    shelf: Arc<Mutex<Shelf>>,
}

impl StandIn {
    fn start(shelf: Shelf) -> StandIn {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen: Seen = Arc::new(Mutex::new(Vec::new()));
        let shelf = Arc::new(Mutex::new(shelf));
        let (log, now) = (Arc::clone(&seen), Arc::clone(&shelf));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let shelf = now.lock().unwrap().clone();
                serve(stream, &shelf, &log);
            }
        });
        StandIn { port, seen, shelf }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{}", self.port, path)
    }

    fn paths(&self) -> Vec<String> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .map(|(p, _)| p.clone())
            .collect()
    }

    fn sign_ins(&self) -> Vec<Option<String>> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .map(|(_, a)| a.clone())
            .collect()
    }

    fn set(&self, f: impl FnOnce(&mut Shelf)) {
        f(&mut self.shelf.lock().unwrap());
    }
}

const FEED_HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<id>urn:example:feed</id><updated>2026-12-01T00:00:00Z</updated>"#;

fn feed(title: &str, links: &str, entries: &str) -> String {
    format!("{FEED_HEAD}<title>{title}</title>{links}{entries}</feed>")
}

fn book_entry(n: usize) -> String {
    format!(
        r#"<entry><title>Book {n}</title><id>urn:example:book{n}</id><updated>2026-12-01T00:00:00Z</updated>
<link rel="http://opds-spec.org/acquisition" href="/get/{n}.epub" type="application/epub+zip"/></entry>"#
    )
}

fn shelf_entry(name: &str, date: &str) -> String {
    format!(
        r#"<entry><title>{name}</title><id>urn:example:shelf-{name}</id><updated>{date}</updated>
<link rel="subsection" href="/shelf-{name}" type="application/atom+xml;profile=opds-catalog;kind=acquisition"/></entry>"#
    )
}

fn page_for(path: &str, shelf: &Shelf) -> Option<String> {
    let books = |list: &[usize]| list.iter().map(|n| book_entry(*n)).collect::<String>();
    let first_at = shelf.first_at.as_deref().unwrap_or("/opds");
    let newest_at = shelf.newest_at.as_deref().unwrap_or("/new");
    let newest_path = if newest_at.starts_with('/') {
        newest_at
    } else {
        "/new"
    };
    match path {
        p if p == first_at => {
            let links = if shelf.newest.is_empty() {
                String::new()
            } else {
                format!(
                    r#"<link rel="http://opds-spec.org/sort/new" href="{newest_at}" type="application/atom+xml;profile=opds-catalog;kind=acquisition"/>"#
                )
            };
            let shelves: String = shelf
                .shelves
                .iter()
                .map(|(n, d)| shelf_entry(n, d))
                .collect();
            Some(feed(
                "Home shelf",
                &links,
                &format!("{shelves}{}", books(&shelf.books)),
            ))
        }
        p if p == newest_path && !shelf.newest.is_empty() => {
            Some(feed("Newest", "", &books(&shelf.newest)))
        }
        _ => None,
    }
}

fn serve(mut stream: std::net::TcpStream, shelf: &Shelf, log: &Seen) {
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
    let (status, extra, body) = if shelf.broken {
        (500, String::new(), String::new())
    } else if shelf.members && auth.as_deref() != Some(GOOD) {
        (
            401,
            "WWW-Authenticate: Basic realm=\"members\"\r\n".to_owned(),
            String::new(),
        )
    } else {
        match page_for(&path, shelf) {
            Some(b) => (
                200,
                "Content-Type: application/atom+xml;profile=opds-catalog\r\n".to_owned(),
                b,
            ),
            None => (404, String::new(), String::new()),
        }
    };
    let out = format!(
        "HTTP/1.1 {status} Answer\r\nConnection: close\r\nContent-Length: {}\r\n{extra}\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(out.as_bytes());
}

/// A test app with its own state folder and the test clock.
struct Rig {
    app: App,
    said: Shared<LogAnnouncer>,
    tmp: tempfile::TempDir,
}

impl Rig {
    fn new(servers: &[(&str, CatalogServer)]) -> Rig {
        let tmp = tempfile::tempdir().unwrap();
        let mut rig = Rig::at(tmp);
        for (id, s) in servers {
            rig.app
                .settings
                .catalogs
                .servers
                .insert((*id).to_owned(), s.clone());
            rig.app.catalog_bind_addresses(id);
            // A check on, as the form saves it after the reader's yes.
            rig.app.catalog_check_saved(id, true);
        }
        rig
    }

    /// An app on the state folder of `tmp`: textweaver started again.
    fn at(tmp: tempfile::TempDir) -> Rig {
        textweaver_components::fake::memory_credentials();
        let said = Shared::new(LogAnnouncer::default());
        let mut app = App::new(AppConfig {
            announcer: Box::new(said.clone()),
            paths: Some(Paths::under(tmp.path())),
            ..AppConfig::for_tests()
        });
        app.catalog_check.wall = Some(DAY_ONE);
        // As on Windows, whose store shows no dialog; the tests of a store
        // that may ask set it themselves.
        app.catalog_set_store_may_ask(false);
        Rig { app, said, tmp }
    }

    /// textweaver started again, with the same settings and state folder,
    /// `after` seconds later.
    fn restart(self, after: u64) -> Rig {
        let settings = self.app.settings.clone();
        let wall = self.app.catalog_check.wall.unwrap_or(DAY_ONE) + after;
        drop(self.app);
        let mut rig = Rig::at(self.tmp);
        rig.app.settings = settings;
        rig.app.catalog_check.wall = Some(wall);
        rig
    }

    fn texts(&self) -> Vec<String> {
        self.said
            .lock()
            .texts()
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    fn all(&self) -> String {
        self.texts().join("\n")
    }

    fn any(&self, needle: &str) -> bool {
        self.texts().iter().any(|t| t.contains(needle))
    }

    /// The start's tick, then the tick two minutes on, and every request
    /// answered.
    fn run(&mut self) {
        let t0 = Instant::now();
        self.app.tick(t0);
        self.app.tick(t0 + Duration::from_secs(119));
        self.app.tick(t0 + Duration::from_secs(121));
        self.settle();
    }

    /// Waits for each request's answer on its own channel (no clock), and
    /// goes on to the next server.
    fn settle(&mut self) {
        while let Some(job) = self.app.catalog_check.job.take() {
            let fetched = job
                .rx
                .recv_timeout(Duration::from_secs(20))
                .expect("the request never ended");
            self.app.catalog_check_result(job, fetched);
            self.app.catalog_check_next();
        }
        self.app.tick(Instant::now() + Duration::from_secs(200));
    }

    fn record(&self, id: &str) -> record::Record {
        record::load(&self.state_dir(), id)
    }

    fn state_dir(&self) -> std::path::PathBuf {
        Paths::under(self.tmp.path()).state_dir()
    }

    fn set_server(&mut self, id: &str, f: impl FnOnce(&mut CatalogServer)) {
        let id = id.to_owned();
        let _ = self.app.update_settings(|s| {
            if let Some(server) = s.catalogs.servers.get_mut(&id) {
                f(server);
            }
        });
    }
}

fn checked(name: &str, address: &str) -> CatalogServer {
    CatalogServer {
        name: name.into(),
        catalog: address.into(),
        check_new: true,
        ..CatalogServer::default()
    }
}

fn record_file(dir: &Path, id: &str) -> std::path::PathBuf {
    dir.join(format!("catalog-new-{id}.json"))
}

#[test]
fn the_first_check_only_takes_note_and_a_later_one_says_what_is_new() {
    let s = StandIn::start(Shelf {
        books: vec![1, 2],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("home", checked("Home shelf", &s.url("/opds")))]);
    let t0 = Instant::now();
    rig.app.tick(t0);
    rig.app.tick(t0 + Duration::from_secs(119));
    assert!(s.paths().is_empty(), "not before two minutes");
    rig.app.tick(t0 + Duration::from_secs(121));
    rig.settle();
    assert_eq!(s.paths(), ["/opds"], "one request");
    assert!(
        rig.any("First check of Home shelf done. It only takes note"),
        "{}",
        rig.all()
    );
    assert!(!rig.any("new book in"), "{}", rig.all());
    assert_eq!(rig.record("home").entries.len(), 2);
    // Started again a day later, with a third book.
    s.set(|sh| sh.books = vec![1, 2, 3]);
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert_eq!(s.paths().len(), 2);
    assert!(rig.any("1 new book in Home shelf."), "{}", rig.all());
    let row = rig
        .app
        .catalog_check_row("home", "Home shelf, 127.0.0.1".into());
    assert_eq!(row, "Home shelf, 1 new book, 127.0.0.1");
    let (_, found) = rig.app.catalog_found("home").expect("found");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title, "Book 3");
    assert_eq!(
        rig.app.catalog_new_since_row("home"),
        "New since my last visit, 1 book"
    );
    // Opened: the servers list stops counting; the level stays.
    rig.app.catalog_check_opened("home");
    assert_eq!(
        rig.app.catalog_check_row("home", "Home shelf".into()),
        "Home shelf"
    );
    assert!(rig.app.catalog_found("home").is_some());
    // The server's settings changed (here, a password refused, as after
    // Sign out): what was found under the old ones is not shown.
    rig.app.catalog_password_refused("home", Endpoint::Catalog);
    assert!(rig.app.catalog_found("home").is_none());
    // Nothing new a day later: nothing is said.
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert_eq!(s.paths().len(), 3);
    assert!(!rig.any("Home shelf"), "{}", rig.all());
}

#[test]
fn a_server_is_checked_once_within_its_hours() {
    let s = StandIn::start(Shelf {
        books: vec![1],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("hours", checked("Hours", &s.url("/opds")))]);
    rig.run();
    assert_eq!(s.paths().len(), 1);
    // Started again 23 hours later: not again.
    let mut rig = rig.restart(23 * 60 * 60);
    rig.run();
    assert_eq!(s.paths().len(), 1, "within 24 hours");
    // The setting lowered to 12 after the reader agreed to 24: never more
    // often than agreed.
    let _ = rig.app.update_settings(|st| st.catalogs.check_hours = 12);
    let mut rig = rig.restart(0);
    rig.run();
    assert_eq!(s.paths().len(), 1, "not more often than agreed");
    let mut rig = rig.restart(2 * 60 * 60);
    rig.run();
    assert_eq!(s.paths().len(), 2);
    // Once a start: ticks later in the same run ask for nothing more.
    let _ = rig.app.update_settings(|st| st.catalogs.check_hours = 1);
    rig.app.catalog_check.wall = rig.app.catalog_check.wall.map(|w| w + NEXT_DAY);
    rig.app.tick(Instant::now() + Duration::from_secs(4000));
    rig.settle();
    assert_eq!(s.paths().len(), 2);
}

#[test]
fn the_newest_level_is_read_when_the_catalog_names_one() {
    let s = StandIn::start(Shelf {
        books: vec![1],
        newest: vec![10, 11],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("newest", checked("Newest", &s.url("/opds")))]);
    rig.run();
    assert_eq!(s.paths(), ["/opds"]);
    assert!(!rig.record("newest").newest.is_empty());
    // Next time: only the newest level, one request, taken note of.
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert_eq!(s.paths(), ["/opds", "/new"]);
    assert!(!rig.any("new book in"), "{}", rig.all());
    s.set(|sh| sh.newest = vec![12, 10, 11]);
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert_eq!(s.paths(), ["/opds", "/new", "/new"]);
    assert!(rig.any("1 new book in Newest."), "{}", rig.all());
    // The level gone: the first page again next time.
    s.set(|sh| sh.newest.clear());
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert!(rig.record("newest").newest.is_empty());
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert_eq!(s.paths().last().map(String::as_str), Some("/opds"));
}

#[test]
fn a_shelf_whose_date_changed_is_reported() {
    let s = StandIn::start(Shelf {
        shelves: vec![
            ("fiction", "2026-12-01T00:00:00Z"),
            ("poetry", "2026-12-01T00:00:00Z"),
        ],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("shelves", checked("Shelves", &s.url("/opds")))]);
    rig.run();
    s.set(|sh| {
        sh.shelves = vec![
            ("fiction", "2026-12-03T00:00:00Z"),
            ("poetry", "2026-12-01T00:00:00Z"),
        ];
    });
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert!(rig.any("1 shelf changed in Shelves."), "{}", rig.all());
}

#[test]
fn a_switch_turned_off_sends_nothing() {
    let s = StandIn::start(Shelf::default());
    let mut off = checked("Off", &s.url("/opds"));
    off.check_new = false;
    let mut rig = Rig::new(&[("off", off)]);
    rig.run();
    assert!(s.paths().is_empty());
    assert!(!record_file(&rig.state_dir(), "off").exists());
}

#[test]
fn a_consent_taken_back_after_the_timer_sends_nothing() {
    let a = StandIn::start(Shelf::default());
    let b = StandIn::start(Shelf::default());
    let mut rig = Rig::new(&[
        ("a-first", checked("First", &a.url("/opds"))),
        ("b-second", checked("Second", &b.url("/opds"))),
    ]);
    let t0 = Instant::now();
    rig.app.tick(t0);
    rig.app.tick(t0 + Duration::from_secs(121));
    // The first server's request is under way; the second's switch goes
    // off before its turn.
    assert!(rig.app.catalog_check.job.is_some());
    rig.set_server("b-second", |s| s.check_new = false);
    rig.settle();
    assert_eq!(a.paths().len(), 1);
    assert!(b.paths().is_empty(), "{:?}", b.paths());
}

#[test]
fn an_answer_that_comes_after_the_consent_went_is_dropped() {
    let s = StandIn::start(Shelf {
        books: vec![1],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("late", checked("Late", &s.url("/opds")))]);
    let t0 = Instant::now();
    rig.app.tick(t0);
    rig.app.tick(t0 + Duration::from_secs(121));
    rig.set_server("late", |s| s.check_new = false);
    rig.settle();
    assert!(!rig.any("Late"), "{}", rig.all());
    let rec = rig.record("late");
    assert!(rec.checked == 0 && rec.entries.is_empty(), "nothing kept");
}

#[test]
fn a_moved_address_sends_nothing_and_starts_over() {
    let old = StandIn::start(Shelf {
        books: vec![1],
        ..Shelf::default()
    });
    let new = StandIn::start(Shelf {
        books: vec![1, 2],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("moved", checked("Moved", &old.url("/opds")))]);
    rig.run();
    assert_eq!(old.paths().len(), 1);
    // Moved by a hand edit or an import: not checked, the switch goes off.
    let to = new.url("/opds");
    rig.set_server("moved", |s| s.catalog = to.clone());
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert!(new.paths().is_empty(), "{:?}", new.paths());
    assert_eq!(old.paths().len(), 1);
    assert!(!rig.app.settings.catalogs.servers["moved"].check_new);
    // The reader takes the new address and turns the check on again: it
    // starts over, and only takes note.
    rig.app.catalog_bind_addresses("moved");
    rig.set_server("moved", |s| s.check_new = true);
    // The yes given for the old address does not count for the new one.
    assert!(!rig.app.catalog_check_consented("moved"));
    rig.app.catalog_check_saved("moved", true);
    let mut rig = rig.restart(0);
    rig.run();
    assert_eq!(new.paths().len(), 1);
    assert!(rig.any("First check of Moved done"), "{}", rig.all());
}

#[test]
fn reading_aloud_holds_the_check_and_its_words() {
    let s = StandIn::start(Shelf {
        books: vec![1],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("aloud", checked("Aloud", &s.url("/opds")))]);
    rig.app.playback = Playback::Reading;
    let t0 = Instant::now();
    rig.app.tick(t0);
    rig.app.tick(t0 + Duration::from_secs(300));
    assert!(rig.app.catalog_check.job.is_none());
    assert!(s.paths().is_empty(), "it waits");
    rig.app.playback = Playback::Idle;
    rig.app.tick(t0 + Duration::from_secs(301));
    assert!(
        rig.app.catalog_check.job.is_some(),
        "and goes once reading stops"
    );
    // Its answer comes while reading again: the words wait.
    rig.app.playback = Playback::Reading;
    rig.settle();
    assert!(!rig.any("First check"), "{}", rig.all());
    rig.app.playback = Playback::Idle;
    rig.app.tick(t0 + Duration::from_secs(302));
    assert!(rig.any("First check of Aloud done"), "{}", rig.all());
}

#[test]
fn only_a_remembered_password_is_sent() {
    let s = StandIn::start(Shelf {
        books: vec![1],
        members: true,
        ..Shelf::default()
    });
    let mut entry = checked("Members", &s.url("/opds"));
    entry.username = "ada".into();
    entry.plain_http_allowed = true;
    let id = "check-remembered";
    let p = credentials::Password::new("example-pass").unwrap();
    keep_secret(&credential_accounts(id)[0], &p).unwrap();
    let mut rig = Rig::new(&[(id, entry)]);
    rig.run();
    assert!(
        s.sign_ins().iter().flatten().any(|a| a == GOOD),
        "{:?}",
        s.sign_ins()
    );
    assert!(rig.any("First check of Members done"), "{}", rig.all());
}

#[test]
fn a_password_asked_each_time_is_never_sent() {
    let s = StandIn::start(Shelf {
        members: true,
        ..Shelf::default()
    });
    let mut entry = checked("Each time", &s.url("/opds"));
    entry.username = "ada".into();
    entry.plain_http_allowed = true;
    entry.remember_password = false;
    let id = "check-each-time";
    let _ = forget_secret(&credential_accounts(id)[0]);
    let mut rig = Rig::new(&[(id, entry)]);
    assert_eq!(
        rig.app.catalog_check_gate(id, false).err(),
        Some(Skip::AskEachTime)
    );
    rig.run();
    assert!(s.paths().is_empty(), "{:?}", s.paths());
    assert!(!rig.any("Each time"), "{}", rig.all());
}

#[test]
fn a_held_back_or_signed_out_password_is_never_sent() {
    let s = StandIn::start(Shelf {
        members: true,
        ..Shelf::default()
    });
    let mut entry = checked("Held", &s.url("/opds"));
    entry.username = "ada".into();
    entry.plain_http_allowed = true;
    let id = "check-held";
    let p = credentials::Password::new("example-pass").unwrap();
    keep_secret(&credential_accounts(id)[0], &p).unwrap();
    let mut rig = Rig::new(&[(id, entry)]);
    // Not to be used again in this session, as after Sign out.
    rig.app.catalog_password_refused(id, Endpoint::Catalog);
    rig.run();
    assert!(s.paths().is_empty(), "{:?}", s.paths());
}

#[test]
fn plain_http_with_a_password_waits_for_its_warning() {
    let s = StandIn::start(Shelf {
        members: true,
        ..Shelf::default()
    });
    let mut entry = checked("Plain", &s.url("/opds"));
    entry.username = "ada".into();
    let id = "check-plain";
    let p = credentials::Password::new("example-pass").unwrap();
    keep_secret(&credential_accounts(id)[0], &p).unwrap();
    let mut rig = Rig::new(&[(id, entry)]);
    assert_eq!(
        rig.app.catalog_check_gate(id, false).err(),
        Some(Skip::PlainHttp)
    );
    rig.run();
    assert!(s.paths().is_empty(), "{:?}", s.paths());
}

#[test]
fn a_refused_password_stops_the_checks_until_a_sign_in_by_hand() {
    let s = StandIn::start(Shelf {
        books: vec![1],
        members: true,
        ..Shelf::default()
    });
    let mut entry = checked("Refused", &s.url("/opds"));
    entry.username = "ada".into();
    entry.plain_http_allowed = true;
    let id = "check-refused";
    let wrong = credentials::Password::new("wrong-pass").unwrap();
    keep_secret(&credential_accounts(id)[0], &wrong).unwrap();
    let mut rig = Rig::new(&[(id, entry)]);
    rig.run();
    let tries = s.paths().len();
    assert!(tries >= 1);
    assert!(
        rig.any("Quiet checks stopped for Refused: its password was refused"),
        "{}",
        rig.all()
    );
    assert!(rig.record(id).stopped);
    assert_eq!(
        credentials::stored_catalog_secret(&credential_accounts(id)[0])
            .map(|p| p.reveal().to_owned())
            .as_deref(),
        Some("wrong-pass"),
        "not deleted unasked"
    );
    // Started again the next day: no retry, nothing said again.
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert_eq!(s.paths().len(), tries, "no daily retry");
    assert!(!rig.any("Refused"), "{}", rig.all());
    // The reader signs in by hand with the right password.
    let right = credentials::Password::new("example-pass").unwrap();
    keep_secret(&credential_accounts(id)[0], &right).unwrap();
    rig.app.catalog_mark_signed_in(id, Endpoint::Catalog);
    let mut rig2 = rig;
    rig2.app.catalog_check = Checker {
        wall: rig2.app.catalog_check.wall,
        ..Checker::default()
    };
    rig2.run();
    assert!(s.paths().len() > tries, "checks start again");
    assert!(!rig2.record(id).stopped);
}

#[test]
fn a_catalog_for_people_only_is_never_checked() {
    let mut entry = checked(
        "Project Gutenberg",
        "https://www.gutenberg.org/ebooks.opds/",
    );
    entry.check_new = true;
    let mut rig = Rig::new(&[("gutenberg", entry)]);
    assert_eq!(
        rig.app.catalog_check_gate("gutenberg", false).err(),
        Some(Skip::HumanUseOnly)
    );
    assert_eq!(
        rig.app.catalog_check_gate("gutenberg", true).err(),
        Some(Skip::HumanUseOnly)
    );
    rig.app.dispatch(Command::Action(ActionId::CatalogCheckNew));
    assert!(rig.app.catalog_check.job.is_none());
    assert!(
        rig.any("No quiet check for Project Gutenberg: it asks for use by people only"),
        "{}",
        rig.all()
    );
    let t0 = Instant::now();
    rig.app.tick(t0);
    rig.app.tick(t0 + Duration::from_secs(121));
    assert!(rig.app.catalog_check.job.is_none());
}

#[test]
fn cannot_be_reached_is_said_at_most_once_a_day() {
    let s = StandIn::start(Shelf {
        broken: true,
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("down", checked("Down", &s.url("/opds")))]);
    rig.run();
    assert!(rig.any("Down cannot be reached."), "{}", rig.all());
    // Started again an hour later: a failed request counts toward the
    // hours, so nothing is sent or said.
    let mut rig = rig.restart(60 * 60);
    rig.run();
    assert_eq!(s.paths().len(), 1, "once in the hours");
    assert!(!rig.any("Down"), "{}", rig.all());
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert_eq!(s.paths().len(), 2);
    assert!(rig.any("Down cannot be reached."), "{}", rig.all());
}

#[test]
fn check_now_asks_every_catalog_and_says_a_summary() {
    let a = StandIn::start(Shelf {
        books: vec![1],
        ..Shelf::default()
    });
    let b = StandIn::start(Shelf {
        members: true,
        ..Shelf::default()
    });
    let mut each = checked("Each time", &b.url("/opds"));
    each.username = "ada".into();
    each.remember_password = false;
    each.plain_http_allowed = true;
    let mut quiet_off = checked("Open shelf", &a.url("/opds"));
    quiet_off.check_new = false;
    let _ = forget_secret(&credential_accounts("check-now-each")[0]);
    let mut rig = Rig::new(&[("check-now-each", each), ("check-now-open", quiet_off)]);
    rig.app.dispatch(Command::Action(ActionId::CatalogCheckNew));
    assert!(
        rig.any("Checking 2 catalogs for new books."),
        "{}",
        rig.all()
    );
    rig.settle();
    assert!(
        rig.any("Quiet check skipped for Each time: it asks for the password each time."),
        "{}",
        rig.all()
    );
    assert!(rig.any("First check of Open shelf done"), "{}", rig.all());
    assert!(
        rig.any("1 catalog checked. 1 skipped: asks for the password each time."),
        "{}",
        rig.all()
    );
    assert!(b.paths().is_empty());
    // Again at once: the reader's press is not held to the hours.
    rig.app.dispatch(Command::Action(ActionId::CatalogCheckNew));
    rig.settle();
    assert_eq!(a.paths().len(), 2);
    assert!(rig.any("No new books in Open shelf."), "{}", rig.all());
}

#[test]
fn forgetting_a_server_removes_its_record() {
    let s = StandIn::start(Shelf {
        books: vec![1],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("gone", checked("Gone", &s.url("/opds")))]);
    rig.run();
    let file = record_file(&rig.state_dir(), "gone");
    assert!(file.exists());
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        !text.contains("127.0.0.1") && !text.contains("urn:example"),
        "{text}"
    );
    rig.app.catalog_forget_server_data("gone");
    assert!(!file.exists());
}

#[test]
fn without_a_state_folder_nothing_is_sent() {
    let s = StandIn::start(Shelf::default());
    textweaver_components::fake::memory_credentials();
    let mut app = App::new(AppConfig::for_tests());
    app.settings
        .catalogs
        .servers
        .insert("nostate".into(), checked("No state", &s.url("/opds")));
    app.catalog_bind_addresses("nostate");
    assert_eq!(
        app.catalog_check_gate("nostate", true).err(),
        Some(Skip::NoState)
    );
}

#[test]
fn a_newest_level_on_another_address_is_never_kept_or_asked_for() {
    let elsewhere = StandIn::start(Shelf {
        newest: vec![5],
        ..Shelf::default()
    });
    // Another port of the same host is another origin.
    let s = StandIn::start(Shelf {
        books: vec![1],
        newest: vec![5],
        newest_at: Some(elsewhere.url("/new")),
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("other-new", checked("Other", &s.url("/opds")))]);
    rig.run();
    assert!(rig.record("other-new").newest.is_empty());
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert_eq!(s.paths(), ["/opds", "/opds"], "the first page each time");
    assert!(elsewhere.paths().is_empty(), "{:?}", elsewhere.paths());
    // The record file is read as hostile: a link written into it by hand
    // or by another program is not followed, and is dropped.
    let mut rec = rig.record("other-new");
    rec.newest = elsewhere.url("/new");
    record::save(&rig.state_dir(), "other-new", &rec);
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert!(elsewhere.paths().is_empty(), "{:?}", elsewhere.paths());
    assert_eq!(s.paths().len(), 3);
    assert_eq!(s.paths().last().map(String::as_str), Some("/opds"));
    assert!(rig.record("other-new").newest.is_empty());
}

#[test]
fn a_secret_address_whose_key_cannot_be_held_back_keeps_no_link() {
    // The key is not the address's last part, so no secret prefix can
    // hold it back, and any link the catalog gives holds it.
    let key = "KEYKEYKEY12";
    let s = StandIn::start(Shelf {
        books: vec![1],
        newest: vec![5],
        first_at: Some(format!("/opds/{key}/catalog")),
        newest_at: Some(format!("/opds/{key}/new")),
        ..Shelf::default()
    });
    let id = "check-secret-nokey";
    let address = credentials::Password::new(&s.url(&format!("/opds/{key}/catalog"))).unwrap();
    keep_secret(&credential_accounts(id)[1], &address).unwrap();
    let entry = CatalogServer {
        name: "Secret".into(),
        address_is_secret: true,
        key_segment: 2,
        plain_http_allowed: true,
        check_new: true,
        ..CatalogServer::default()
    };
    let mut rig = Rig::new(&[(id, entry)]);
    rig.run();
    assert_eq!(s.paths().len(), 1, "{}", rig.all());
    let text = std::fs::read_to_string(record_file(&rig.state_dir(), id)).unwrap();
    assert!(!text.contains(key) && !text.contains("127.0.0.1"), "{text}");
    assert!(rig.record(id).newest.is_empty());
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert_eq!(
        s.paths().last().map(String::as_str),
        Some(format!("/opds/{key}/catalog").as_str()),
        "the first page again"
    );
    let text = std::fs::read_to_string(record_file(&rig.state_dir(), id)).unwrap();
    assert!(!text.contains(key), "{text}");
}

#[test]
fn a_settings_file_cannot_turn_the_check_on() {
    let s = StandIn::start(Shelf {
        books: vec![1],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[]);
    // As a settings file edited by hand, copied or imported would have
    // it: the switch on, the address and its fingerprint right, and no
    // yes of the reader's in this app.
    rig.app
        .settings
        .catalogs
        .servers
        .insert("from-file".into(), checked("From file", &s.url("/opds")));
    rig.app.catalog_bind_addresses("from-file");
    assert!(!rig.app.catalog_check_consented("from-file"));
    assert_eq!(
        rig.app.catalog_check_gate("from-file", false).err(),
        Some(Skip::Off)
    );
    rig.run();
    assert!(s.paths().is_empty(), "{:?}", s.paths());
    assert!(
        !rig.app.settings.catalogs.servers["from-file"].check_new,
        "it reads as off"
    );
    // A yes kept for another server does not count for this one.
    let mut rec = rig.record("from-file");
    rec.consent = record::consent("another", "v1-print");
    record::save(&rig.state_dir(), "from-file", &rec);
    rig.set_server("from-file", |s| s.check_new = true);
    assert!(!rig.app.catalog_check_consented("from-file"));
}

/// A members' catalog with user "ada" and its password in the store under
/// `id`, and an open one; textweaver started again on them with a store
/// that may show a dialog (macOS, a Linux keyring), so nothing was read
/// at a press in this session.
fn members_with_a_store_that_may_ask(id: &str) -> (StandIn, StandIn, Rig) {
    let s = StandIn::start(Shelf {
        books: vec![1],
        members: true,
        ..Shelf::default()
    });
    let open = StandIn::start(Shelf {
        books: vec![1],
        ..Shelf::default()
    });
    let mut entry = checked("Members", &s.url("/opds"));
    entry.username = "ada".into();
    entry.plain_http_allowed = true;
    let p = credentials::Password::new("example-pass").unwrap();
    keep_secret(&credential_accounts(id)[0], &p).unwrap();
    let rig = Rig::new(&[
        (id, entry),
        ("open-shelf", checked("Open", &open.url("/opds"))),
    ]);
    let mut rig = rig.restart(0);
    rig.app.catalog_set_store_may_ask(true);
    (s, open, rig)
}

#[test]
fn with_no_press_a_store_that_may_ask_is_not_read() {
    let id = "check-store-quiet";
    let (s, open, mut rig) = members_with_a_store_that_may_ask(id);
    // The address sweeps at the start, after an import or a sync read the
    // store with no press: they unlock nothing.
    rig.app.catalog_check_origins();
    assert_eq!(
        rig.app.catalog_check_gate(id, false).err(),
        Some(Skip::NeedsPassword)
    );
    rig.run();
    assert!(s.paths().is_empty(), "{:?}", s.paths());
    assert!(!rig.any("Members"), "skipped in silence: {}", rig.all());
    // A catalog that needs nothing from the store is still checked.
    assert_eq!(open.paths().len(), 1);
}

#[test]
fn a_password_read_at_a_press_for_the_same_account_is_used_with_no_press() {
    let id = "check-store-pressed";
    let (s, _open, mut rig) = members_with_a_store_that_may_ask(id);
    // The reader opens the server: browsing reads the password.
    let config = rig
        .app
        .catalog_server_config(id, Endpoint::Catalog)
        .expect("config");
    assert!(config.credentials.is_some());
    rig.run();
    assert!(
        s.sign_ins().iter().flatten().any(|a| a == GOOD),
        "{:?}",
        s.sign_ins()
    );
    assert!(rig.any("First check of Members done"), "{}", rig.all());
}

#[test]
fn a_password_read_for_another_account_unlocks_nothing() {
    let id = "check-store-other";
    let (s, _open, mut rig) = members_with_a_store_that_may_ask(id);
    // Another account was read at a press: another server's password.
    let other = "check-store-other-server";
    let p = credentials::Password::new("other-pass").unwrap();
    keep_secret(&credential_accounts(other)[0], &p).unwrap();
    let mut entry = checked("Other", "https://books.example.org/opds");
    entry.username = "ada".into();
    rig.app
        .settings
        .catalogs
        .servers
        .insert(other.into(), entry);
    rig.app.catalog_bind_addresses(other);
    let config = rig
        .app
        .catalog_server_config(other, Endpoint::Catalog)
        .expect("config");
    assert!(config.credentials.is_some());
    assert_eq!(
        rig.app.catalog_check_gate(id, false).err(),
        Some(Skip::NeedsPassword)
    );
    rig.run();
    assert!(s.paths().is_empty(), "{:?}", s.paths());
    assert!(!rig.any("Members"), "{}", rig.all());
}

#[test]
fn a_password_found_missing_at_a_press_unlocks_nothing_once_saved() {
    let id = "check-store-late";
    let s = StandIn::start(Shelf {
        books: vec![1],
        members: true,
        ..Shelf::default()
    });
    let mut entry = checked("Members", &s.url("/opds"));
    entry.username = "ada".into();
    entry.plain_http_allowed = true;
    let _ = forget_secret(&credential_accounts(id)[0]);
    let rig = Rig::new(&[(id, entry)]);
    let mut rig = rig.restart(0);
    rig.app.catalog_set_store_may_ask(true);
    // The reader opens it: the store has no password for it yet.
    let config = rig
        .app
        .catalog_server_config(id, Endpoint::Catalog)
        .expect("config");
    assert!(config.credentials.is_none());
    // Saved since by another program: not read at a press in this session.
    let p = credentials::Password::new("example-pass").unwrap();
    keep_secret(&credential_accounts(id)[0], &p).unwrap();
    assert_eq!(
        rig.app.catalog_check_gate(id, false).err(),
        Some(Skip::NeedsPassword)
    );
    rig.run();
    assert!(s.paths().is_empty(), "{:?}", s.paths());
}

#[test]
fn a_secret_address_is_used_with_no_press_only_once_read_at_a_press() {
    let key = "KEYKEYKEY1234";
    let s = StandIn::start(Shelf {
        books: vec![1],
        first_at: Some(format!("/opds/{key}")),
        ..Shelf::default()
    });
    let id = "check-secret-pressed";
    let address = credentials::Password::new(&s.url(&format!("/opds/{key}"))).unwrap();
    keep_secret(&credential_accounts(id)[1], &address).unwrap();
    let entry = CatalogServer {
        name: "Secret".into(),
        address_is_secret: true,
        key_segment: 2,
        plain_http_allowed: true,
        check_new: true,
        ..CatalogServer::default()
    };
    let rig = Rig::new(&[(id, entry)]);
    let mut rig = rig.restart(0);
    rig.app.catalog_set_store_may_ask(true);
    rig.app.catalog_check_origins();
    rig.run();
    assert!(s.paths().is_empty(), "{:?}", s.paths());
    assert!(!rig.any("Secret"), "skipped in silence: {}", rig.all());
    // The reader opens it.
    assert!(rig.app.catalog_server_config(id, Endpoint::Catalog).is_ok());
    rig.app.catalog_check = Checker {
        wall: rig.app.catalog_check.wall,
        ..Checker::default()
    };
    rig.run();
    assert_eq!(s.paths().len(), 1, "{}", rig.all());
}

#[test]
fn a_kept_link_never_climbs_above_the_key_of_a_secret_address() {
    let key = "KEYKEYKEY5678";
    let s = StandIn::start(Shelf {
        books: vec![1],
        first_at: Some(format!("/opds/{key}")),
        ..Shelf::default()
    });
    let id = "check-secret-climb";
    let address = credentials::Password::new(&s.url(&format!("/opds/{key}"))).unwrap();
    keep_secret(&credential_accounts(id)[1], &address).unwrap();
    let entry = CatalogServer {
        name: "Secret".into(),
        address_is_secret: true,
        key_segment: 2,
        plain_http_allowed: true,
        check_new: true,
        ..CatalogServer::default()
    };
    let mut rig = Rig::new(&[(id, entry)]);
    let ready = rig.app.catalog_check_gate(id, true).expect("ready");
    let mark = ready.mark.clone();
    // An edited state file: a link under the key's prefix that climbs
    // above it on the same host.
    for stored in ["secret:/../../admin", "secret:/./../other"] {
        let mut rec = rig.record(id);
        rec.restart(mark.clone());
        rec.newest = stored.into();
        record::save(&rig.state_dir(), id, &rec);
        let ready = rig.app.catalog_check_gate(id, true).expect("ready");
        assert!(ready.first_page, "{stored}");
        assert!(rig.record(id).newest.is_empty(), "{stored}");
    }
    // One under the key is kept.
    let mut rec = rig.record(id);
    rec.newest = "secret:/new".into();
    record::save(&rig.state_dir(), id, &rec);
    let ready = rig.app.catalog_check_gate(id, true).expect("ready");
    assert!(!ready.first_page);
}

/// Store reads of every account of server `id` so far.
fn store_reads(id: &str) -> usize {
    credential_accounts(id)
        .iter()
        .map(|a| textweaver_components::fake::credential_reads(a))
        .sum()
}

#[test]
fn a_whole_unattended_check_reads_no_store_that_may_ask() {
    // A password server, once with the right password, once refused.
    for (id, password, refused) in [
        ("check-reads-pass", "example-pass", false),
        ("check-reads-refused", "wrong-pass", true),
    ] {
        let s = StandIn::start(Shelf {
            books: vec![1],
            members: true,
            ..Shelf::default()
        });
        let mut entry = checked("Members", &s.url("/opds"));
        entry.username = "ada".into();
        entry.plain_http_allowed = true;
        let p = credentials::Password::new(password).unwrap();
        keep_secret(&credential_accounts(id)[0], &p).unwrap();
        let rig = Rig::new(&[(id, entry)]);
        let mut rig = rig.restart(0);
        rig.app.catalog_set_store_may_ask(true);
        // The reader opens it once.
        assert!(rig.app.catalog_server_config(id, Endpoint::Catalog).is_ok());
        let before = store_reads(id);
        rig.run();
        assert!(
            s.sign_ins()
                .iter()
                .flatten()
                .any(|a| a.starts_with("Basic ")),
            "{id}: sent with the password read at the press: {:?} {}",
            s.sign_ins(),
            rig.all()
        );
        assert_eq!(rig.record(id).stopped, refused, "{id}: {}", rig.all());
        assert_eq!(store_reads(id), before, "{id}: no store read");
    }
    // A secret address.
    let key = "KEYKEYKEY9012";
    let s = StandIn::start(Shelf {
        books: vec![1],
        first_at: Some(format!("/opds/{key}")),
        ..Shelf::default()
    });
    let id = "check-reads-secret";
    let address = credentials::Password::new(&s.url(&format!("/opds/{key}"))).unwrap();
    keep_secret(&credential_accounts(id)[1], &address).unwrap();
    let entry = CatalogServer {
        name: "Secret".into(),
        address_is_secret: true,
        key_segment: 2,
        plain_http_allowed: true,
        check_new: true,
        ..CatalogServer::default()
    };
    let rig = Rig::new(&[(id, entry)]);
    let mut rig = rig.restart(0);
    rig.app.catalog_set_store_may_ask(true);
    assert!(rig.app.catalog_server_config(id, Endpoint::Catalog).is_ok());
    let before = store_reads(id);
    rig.run();
    assert_eq!(s.paths().len(), 1, "{}", rig.all());
    assert!(rig.any("First check of Secret done"), "{}", rig.all());
    assert_eq!(store_reads(id), before, "no store read");
    // Where the store has no dialog (Windows), it is read directly.
    rig.app.catalog_set_store_may_ask(false);
    rig.app.catalog_check = Checker {
        wall: rig.app.catalog_check.wall.map(|w| w + NEXT_DAY),
        ..Checker::default()
    };
    rig.run();
    assert!(store_reads(id) > before);
}

#[test]
fn on_windows_alone_the_store_is_read_with_no_press() {
    let id = "check-store-windows";
    let (s, _open, mut rig) = members_with_a_store_that_may_ask(id);
    rig.app.catalog_set_store_may_ask(false);
    rig.run();
    assert!(
        s.sign_ins().iter().flatten().any(|a| a == GOOD),
        "{:?}",
        s.sign_ins()
    );
}

#[test]
fn a_state_file_alone_cannot_turn_the_check_on() {
    let s = StandIn::start(Shelf {
        books: vec![1],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("state-only", checked("State only", &s.url("/opds")))]);
    // The reader's yes is in the record; the switch is off in settings.
    assert!(!rig.record("state-only").consent.is_empty());
    rig.app
        .settings
        .catalogs
        .servers
        .get_mut("state-only")
        .unwrap()
        .check_new = false;
    assert!(!rig.app.catalog_check_consented("state-only"));
    assert_eq!(
        rig.app.catalog_check_gate("state-only", false).err(),
        Some(Skip::Off)
    );
    rig.run();
    assert!(s.paths().is_empty(), "{:?}", s.paths());
}

#[test]
fn no_test_request_reaches_a_name_not_mapped_to_a_stand_in() {
    // A starter row whose real name is mapped to a stand-in here: the
    // gate keeps it at home, and the stand-in counts nothing.
    let s = StandIn::start(Shelf {
        books: vec![1],
        ..Shelf::default()
    });
    let addr: std::net::SocketAddr = format!("127.0.0.1:{}", s.port).parse().unwrap();
    let mut rig = Rig::new(&[
        (
            "gutenberg",
            checked(
                "Project Gutenberg",
                "https://www.gutenberg.org/ebooks.opds/",
            ),
        ),
        (
            "elsewhere",
            checked("Elsewhere", "https://books.example.org/opds"),
        ),
    ]);
    rig.app.catalog_check_set_test_hosts(
        vec![("www.gutenberg.org".into(), addr)],
        vec!["www.gutenberg.org".into()],
    );
    rig.app.dispatch(Command::Action(ActionId::CatalogCheckNew));
    // The other row passes every gate and is sent: its name is mapped to
    // nothing, so it is refused before any lookup.
    assert!(rig.app.catalog_check.job.is_some(), "{}", rig.all());
    rig.settle();
    assert!(s.paths().is_empty(), "{:?}", s.paths());
    assert_eq!(rig.record("elsewhere").checked, 0);
    assert!(rig.record("elsewhere").entries.is_empty());
    assert!(rig.any("Elsewhere"), "{}", rig.all());
}

#[test]
fn a_request_waiting_for_its_turn_is_stopped_when_the_server_changes() {
    use crate::catalog_http::{Address, Client, Request, ServerConfig};
    let s = StandIn::start(Shelf {
        books: vec![1],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("waiting", checked("Waiting", &s.url("/opds")))]);
    // Another request of the same server holds its turn: an address that
    // takes the request and answers nothing for a while.
    let slow = TcpListener::bind("127.0.0.1:0").unwrap();
    let slow_port = slow.local_addr().unwrap().port();
    std::thread::spawn(move || {
        if let Ok((stream, _)) = slow.accept() {
            std::thread::sleep(Duration::from_millis(1500));
            drop(stream);
        }
    });
    let at = Address::parse(&format!("http://127.0.0.1:{slow_port}/hold")).unwrap();
    let holder = Client::with_gate(
        ServerConfig::new("waiting", at.clone()),
        rig.app.catalog_gate("waiting"),
    )
    .unwrap();
    let held = std::thread::spawn(move || {
        let _ = holder.get(&Request::page(at, false));
    });
    std::thread::sleep(Duration::from_millis(200));
    let t0 = Instant::now();
    rig.app.tick(t0);
    rig.app.tick(t0 + Duration::from_secs(121));
    assert!(rig.app.catalog_check.job.is_some(), "waiting for its turn");
    // The reader takes the consent back while it waits.
    rig.set_server("waiting", |s| s.check_new = false);
    rig.app.tick(t0 + Duration::from_secs(122));
    assert!(rig.app.catalog_check.job.is_none(), "stopped");
    held.join().unwrap();
    std::thread::sleep(Duration::from_millis(600));
    assert!(s.paths().is_empty(), "{:?}", s.paths());
}

// ----- The question when the switch is turned on ----------------------------

fn field_label(app: &App) -> String {
    app.prompt_model()
        .map(|p| p.label.clone())
        .unwrap_or_default()
}

fn go_to_field(app: &mut App, label: &str) {
    for _ in 0..40 {
        if field_label(app).starts_with(label) {
            return;
        }
        app.dispatch(Command::PromptKey(PromptKey::Tab));
    }
    panic!("no field {label}");
}

fn fill(app: &mut App, label: &str, text: &str) {
    go_to_field(app, label);
    app.dispatch(Command::PromptKey(PromptKey::SetText(text.to_owned())));
}

/// Ticks until the save's test answered.
fn wait_for_test(app: &mut App) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while app.catalog_testing() && Instant::now() < deadline {
        app.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!app.catalog_testing(), "the test never answered");
}

fn add_with_check(rig: &mut Rig, name: &str, address: &str) {
    rig.app.dispatch(Command::Action(ActionId::CatalogAdd));
    fill(&mut rig.app, "Name", name);
    fill(&mut rig.app, "Catalog address", address);
    go_to_field(&mut rig.app, "Check quietly");
    rig.app.dispatch(Command::PromptKey(PromptKey::Up));
    rig.app.dispatch(Command::PromptKey(PromptKey::Enter));
}

#[test]
fn turning_the_check_on_asks_once_before_anything_is_sent() {
    let s = StandIn::start(Shelf::default());
    let mut rig = Rig::new(&[]);
    add_with_check(&mut rig, "Asked shelf", &s.url("/opds"));
    assert!(
        rig.any(
            "Contact Asked shelf by itself? y or n. textweaver then looks there for new books with no press, one request at most every 24 hours."
        ),
        "{}",
        rig.all()
    );
    assert!(s.paths().is_empty(), "nothing before the answer");
    rig.app.dispatch(Command::Confirm(Confirm::No));
    wait_for_test(&mut rig.app);
    assert!(rig.any("Quiet check off for Asked shelf."), "{}", rig.all());
    let saved = &rig.app.settings.catalogs.servers["asked-shelf"];
    assert!(!saved.check_new);
    // Yes keeps it, and editing the server again does not ask again.
    add_with_check(&mut rig, "Kept shelf", &s.url("/opds"));
    rig.app.dispatch(Command::Confirm(Confirm::Yes));
    wait_for_test(&mut rig.app);
    assert!(rig.app.settings.catalogs.servers["kept-shelf"].check_new);
    assert!(rig.app.catalog_check_consented("kept-shelf"));
}

/// Puts book `n`, downloaded from server `id` with the date `updated`
/// (and the title `title`), in its downloads folder and record.
fn downloaded(rig: &Rig, id: &str, n: usize, title: &str, updated: &str) {
    let folder = rig
        .app
        .settings
        .catalogs
        .server_folder_in(&Paths::under(rig.tmp.path()), id)
        .unwrap();
    let own = folder.join(crate::catalog_download::OWN_DIR);
    std::fs::create_dir_all(&own).unwrap();
    let file = format!("book-{n}.epub");
    std::fs::write(folder.join(&file), b"kept").unwrap();
    let path = own.join("catalog-record.json");
    let mut record: serde_json::Value = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_else(|| serde_json::json!({ "version": 1, "books": {} }));
    record["books"][file] = serde_json::json!({
        "server": id,
        "entry": format!("urn:example:book{n}"),
        "link": format!("https://example.org/get/{n}.epub"),
        "title": title,
        "updated": updated,
    });
    std::fs::write(&path, serde_json::to_vec_pretty(&record).unwrap()).unwrap();
}

#[test]
fn a_newer_copy_of_a_downloaded_book_is_said_and_nothing_more_is_fetched() {
    let s = StandIn::start(Shelf {
        books: vec![1, 2, 3, 4],
        ..Shelf::default()
    });
    let mut rig = Rig::new(&[("home", checked("Home shelf", &s.url("/opds")))]);
    // The catalog dates every book 2026-12-01. Book 1 was downloaded at an
    // older date; book 2 at the same date; book 3's date does not parse;
    // book 9, not in the catalog, carries book 4's title.
    downloaded(&rig, "home", 1, "Book 1", "2026-11-01T00:00:00Z");
    downloaded(&rig, "home", 2, "Book 2", "2026-12-01T00:00:00Z");
    downloaded(&rig, "home", 3, "Book 3", "not a date");
    downloaded(&rig, "home", 9, "Book 4", "2026-01-01T00:00:00Z");
    rig.run();
    // The first check only takes note, of book 1's newer copy too.
    assert!(!rig.any("newer cop"), "{}", rig.all());
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert!(!rig.any("newer cop"), "said once only: {}", rig.all());
    // Book 2's kept copy is now older: one newer copy, said once.
    downloaded(&rig, "home", 2, "Book 2", "2026-11-15T00:00:00Z");
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert!(rig.any("1 newer copy in Home shelf."), "{}", rig.all());
    assert!(!rig.any("No new books"), "{}", rig.all());
    let mut rig = rig.restart(NEXT_DAY);
    rig.run();
    assert!(!rig.any("newer cop"), "said once only: {}", rig.all());
    // One request each check, for the first page: no book fetched.
    assert_eq!(s.paths(), ["/opds", "/opds", "/opds", "/opds"]);
    let folder = rig
        .app
        .settings
        .catalogs
        .server_folder_in(&Paths::under(rig.tmp.path()), "home")
        .unwrap();
    let mut files: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(
        files,
        [
            ".textweaver",
            "book-1.epub",
            "book-2.epub",
            "book-3.epub",
            "book-9.epub"
        ]
    );
}
