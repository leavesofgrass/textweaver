//! Position sync at the shared level both apps use, against a stand-in
//! KOSync server in this process on 127.0.0.1. Nothing reaches a network
//! or the system's password store: every secret goes to the in-memory
//! store (shared by the tests of this process, so each test has a server
//! id of its own), and every file lives in a temporary folder.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use textweaver_a11y::{LogAnnouncer, Shared};
use textweaver_components::credentials;
use textweaver_core::CharPos;
use textweaver_keymap::ActionId;
use textweaver_store::catalog_settings::{
    SyncAhead, SyncBehind, SyncDirection, SyncMatch, credential_accounts,
};
use textweaver_store::{CatalogServer, DocKey, Paths};
use textweaver_text::{Document, DocumentMeta};

use super::{Choice, Pick};
use crate::AppConfig;
use crate::app::{App, ListKind};
use crate::catalog_servers::Endpoint;
use crate::command::{Command, Confirm};
use crate::playback::Playback;

const PASSWORD: &str = "correct horse";

/// One request the stand-in saw.
#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    head: String,
    body: String,
}

impl Seen {
    fn header(&self, name: &str) -> Option<String> {
        self.head.lines().find_map(|l| {
            let (n, v) = l.split_once(':')?;
            n.trim()
                .eq_ignore_ascii_case(name)
                .then(|| v.trim().to_owned())
        })
    }
}

type Answer = Arc<dyn Fn(&Seen) -> (u16, String) + Send + Sync>;

/// A stand-in KOSync server: answers each request with `answer`.
struct StandIn {
    port: u16,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl StandIn {
    fn start(answer: impl Fn(&Seen) -> (u16, String) + Send + Sync + 'static) -> StandIn {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let answer: Answer = Arc::new(answer);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let log = Arc::clone(&log);
                let answer = Arc::clone(&answer);
                std::thread::spawn(move || serve(stream, &answer, &log));
            }
        });
        StandIn { port, seen }
    }

    fn url(&self) -> String {
        format!("http://127.0.0.1:{}/sync", self.port)
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    fn puts(&self) -> Vec<Seen> {
        self.seen()
            .into_iter()
            .filter(|s| s.method == "PUT")
            .collect()
    }

    fn gets(&self) -> Vec<Seen> {
        self.seen()
            .into_iter()
            .filter(|s| s.method == "GET")
            .collect()
    }
}

fn serve(mut stream: std::net::TcpStream, answer: &Answer, log: &Arc<Mutex<Vec<Seen>>>) {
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
    let head = String::from_utf8_lossy(&data[..end]).into_owned();
    let length: usize = head
        .lines()
        .find_map(|l| {
            let (n, v) = l.split_once(':')?;
            n.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| v.trim().parse().ok())?
        })
        .unwrap_or(0);
    let mut body = data[end + 4..].to_vec();
    while body.len() < length {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => body.extend_from_slice(&buf[..n]),
        }
    }
    let first = head.lines().next().unwrap_or("").to_owned();
    let mut parts = first.split(' ');
    let seen = Seen {
        method: parts.next().unwrap_or("").to_owned(),
        path: parts.next().unwrap_or("").to_owned(),
        head,
        body: String::from_utf8_lossy(&body).into_owned(),
    };
    let (status, text) = answer(&seen);
    log.lock().unwrap().push(seen);
    let out = format!(
        "HTTP/1.1 {status} Answer\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
    let _ = stream.write_all(out.as_bytes());
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

/// A record from another device, for any book asked, stored just now
/// (after this computer last moved).
fn record(progress: &str, pct: f64, device_id: &str) -> String {
    format!(
        r#"{{"progress":"{progress}","percentage":{pct},"device":"Kobo","device_id":"{device_id}","timestamp":{}}}"#,
        stored_at()
    )
}

/// One time for every record in this run, five minutes ahead, so a
/// record read twice is the same record.
fn stored_at() -> i64 {
    static AT: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *AT.get_or_init(|| now() + 300)
}

/// A server that stores every PUT and answers a fetch with `fetch`.
fn server_with(fetch: impl Fn(&Seen) -> (u16, String) + Send + Sync + 'static) -> StandIn {
    StandIn::start(move |s| {
        if s.method == "PUT" {
            (200, format!(r#"{{"timestamp":{}}}"#, now()))
        } else {
            fetch(s)
        }
    })
}

struct Rig {
    app: App,
    said: Shared<LogAnnouncer>,
    tmp: tempfile::TempDir,
}

impl Rig {
    /// An app with one server, `id`, whose sync address is `s`, signed in
    /// as "reader" with a saved password, its plain HTTP answer given,
    /// and "position sync for other books" naming it.
    fn new(id: &str, s: &StandIn, change: impl FnOnce(&mut CatalogServer)) -> Rig {
        textweaver_components::fake::memory_credentials();
        let tmp = tempfile::tempdir().unwrap();
        let said = Shared::new(LogAnnouncer::default());
        let mut app = App::new(AppConfig {
            announcer: Box::new(said.clone()),
            paths: Some(Paths::under(tmp.path())),
            ..AppConfig::for_tests()
        });
        let mut server = CatalogServer {
            name: "Home shelf".into(),
            sync: s.url(),
            sync_username: "reader".into(),
            sync_same_login: false,
            sync_plain_http_allowed: true,
            ..CatalogServer::default()
        };
        change(&mut server);
        let _ = app.update_settings(|st| {
            st.catalogs.servers.insert(id.to_owned(), server);
            st.catalogs.sync_other_books = id.to_owned();
        });
        app.catalog_bind_addresses(id);
        let password = credentials::Password::new(PASSWORD).unwrap();
        credentials::store_catalog_secret(&credential_accounts(id)[2], &password).unwrap();
        Rig { app, said, tmp }
    }

    fn texts(&self) -> Vec<String> {
        self.said
            .lock()
            .texts()
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    fn any(&self, needle: &str) -> bool {
        self.texts().iter().any(|t| t.contains(needle))
    }

    fn count(&self, needle: &str) -> usize {
        self.texts().iter().filter(|t| t.contains(needle)).count()
    }

    /// A text file of 200 characters, opened.
    fn open_text(&mut self) -> PathBuf {
        let path = self.tmp.path().join("notes.txt");
        std::fs::write(&path, "x".repeat(200)).unwrap();
        self.app.open(&path).unwrap();
        path
    }

    /// A book whose package file lists a cover (not read) and two
    /// chapters: chapter 2 is characters 0 to 49, chapter 3 from 50.
    fn open_epub(&mut self) -> PathBuf {
        let path = self.tmp.path().join("book.epub");
        std::fs::write(&path, "an epub file's bytes").unwrap();
        let mut meta = DocumentMeta {
            format: "epub".into(),
            path: Some(path.clone()),
            ..DocumentMeta::default()
        };
        meta.properties.insert(
            textweaver_formats::epub::SPINE_PROPERTY.into(),
            r#"{"itemrefs":3,"chapters":[{"itemref":1,"start":0},{"itemref":2,"start":50}]}"#
                .into(),
        );
        let text = format!("{}\n{}", "a".repeat(49), "b".repeat(50));
        let doc = Document::new(meta, ropey::Rope::from_str(&text), Vec::new());
        self.app
            .open_document(doc, DocKey::for_path(&path), "A Book".into());
        self.app.position_sync_opened();
        path
    }

    fn book(&self) -> String {
        self.app.session.as_ref().unwrap().key.0.clone()
    }

    fn cursor(&self) -> CharPos {
        self.app.session.as_ref().unwrap().cursor
    }

    fn set_cursor(&mut self, at: usize) {
        self.app.session.as_mut().unwrap().cursor = CharPos(at);
    }

    /// Ticks until no request is under way.
    fn settle(&mut self) {
        let start = Instant::now();
        while !self.app.position_sync.jobs.is_empty() {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "a request never ended"
            );
            std::thread::sleep(Duration::from_millis(10));
            self.app.tick(Instant::now());
        }
        self.app.tick(Instant::now());
    }

    fn sync_now(&mut self) {
        self.app
            .dispatch(Command::Action(ActionId::PositionSyncNow));
        self.settle();
    }

    fn answer(&mut self, a: Confirm) {
        self.app.dispatch(Command::Confirm(a));
        self.settle();
    }

    fn unsent(&mut self) -> usize {
        self.app.ps_kept().unsent.len()
    }
}

fn status(r: &Rig) -> String {
    r.app.status_text().to_owned()
}

#[test]
fn a_place_further_on_is_asked_and_moves_through_the_jump_history() {
    let s = server_with(|_| (200, record("tw:0.5000", 0.5, "kobo-1")));
    let mut r = Rig::new("ps-ahead", &s, |_| {});
    r.open_text();
    r.settle();
    assert!(
        status(&r).starts_with("Go to 50 percent, as on Kobo? y or n"),
        "{}",
        status(&r)
    );
    assert!(r.app.confirmation_pending());
    r.answer(Confirm::Yes);
    assert_eq!(r.cursor(), CharPos(100));
    assert!(r.any("At 50 percent, as on Kobo."), "{:?}", r.texts());
    // The old place is one "go back" away.
    assert!(!r.app.session.as_ref().unwrap().history.is_empty());
    // The fetch sent the user name and the key, the MD5 of the password.
    let get = &s.gets()[0];
    assert!(
        get.path.starts_with("/sync/syncs/progress/"),
        "{}",
        get.path
    );
    assert_eq!(get.header("x-auth-user").as_deref(), Some("reader"));
    assert_eq!(get.header("x-auth-key"), Some(md5_hex(PASSWORD)));
    assert!(get.header("authorization").is_none(), "no Basic sign-in");
}

fn md5_hex(s: &str) -> String {
    use md5::{Digest, Md5};
    Md5::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn another_chapter_lands_at_its_start_and_the_cover_is_counted() {
    // The percentage falls in chapter 2: the chapter named wins.
    let s = server_with(|_| (200, record("/body/DocFragment[3]/body", 0.2, "kobo-1")));
    let mut r = Rig::new("ps-chapter", &s, |_| {});
    r.open_epub();
    r.settle();
    assert!(
        status(&r).starts_with("Go to chapter 3, as on Kobo? y or n"),
        "{}",
        status(&r)
    );
    r.answer(Confirm::Yes);
    // The chapter's start, never the fraction's place in another chapter.
    assert_eq!(r.cursor(), CharPos(50));
    assert!(r.any("At chapter 3, as on Kobo."));
    // And the place here, further into chapter 3, is sent naming chapter
    // 3: the cover is chapter 1.
    r.set_cursor(70);
    r.sync_now();
    let put = s.puts().pop().expect("a place sent");
    assert!(
        put.body
            .contains(r#""progress":"/body/DocFragment[3]/body""#),
        "{}",
        put.body
    );
    assert!(
        put.header("content-type")
            .is_some_and(|c| c.contains("json"))
    );
}

#[test]
fn a_place_beyond_the_book_or_malformed_is_not_found_and_nothing_moves() {
    for progress in ["/body/DocFragment[9]/body", "nonsense"] {
        let p = progress.to_owned();
        let s = server_with(move |_| (200, record(&p, 0.95, "kobo-1")));
        let mut r = Rig::new(&format!("ps-nf-{}", progress.len()), &s, |_| {});
        r.open_epub();
        r.set_cursor(10);
        r.settle();
        assert!(
            r.any("Place from Kobo not found here. Stayed where you were."),
            "{progress}: {:?}",
            r.texts()
        );
        assert_eq!(r.cursor(), CharPos(10));
        assert!(!r.app.confirmation_pending());
    }
}

#[test]
fn a_place_earlier_in_this_chapter_is_silent_by_default() {
    // Chapter 3 in KOReader's deeper form: its start, behind the place here.
    let s = server_with(|_| (200, record("/body/DocFragment[3]/body/p[4]", 0.6, "kobo-1")));
    let mut r = Rig::new("ps-behind", &s, |_| {});
    r.open_epub();
    r.set_cursor(80);
    r.sync_now();
    assert_eq!(r.cursor(), CharPos(80));
    assert!(r.any("Place sent to Home shelf."), "{:?}", r.texts());
    // With the setting to ask, it asks.
    let _ = r
        .app
        .update_settings(|s| s.catalogs.sync_behind = SyncBehind::Ask);
    r.sync_now();
    assert!(
        status(&r).starts_with("Back to chapter 3 from Kobo? y or n"),
        "{}",
        status(&r)
    );
}

#[test]
fn a_receive_only_server_gets_no_place_on_any_path() {
    let s = server_with(|_| (404, String::new()));
    let mut r = Rig::new("ps-receive", &s, |c| {
        c.sync_direction = SyncDirection::ReceiveOnly;
    });
    r.open_text();
    r.settle();
    r.set_cursor(120);
    r.sync_now();
    assert!(r.any("Sending is off for Home shelf: it only receives."));
    assert!(r.any("No place on Home shelf for this book yet."));
    // Reading aloud stops: the automatic send.
    r.app.playback = Playback::Reading;
    r.app.tick(Instant::now() + Duration::from_secs(60));
    r.app.playback = Playback::Idle;
    r.app.tick(Instant::now() + Duration::from_secs(120));
    r.settle();
    // Closing the book.
    r.app.shutdown();
    assert!(s.puts().is_empty(), "{:?}", s.puts());
    assert!(!s.gets().is_empty());
}

#[test]
fn a_send_only_server_never_moves_the_reader_and_is_never_asked() {
    let s = server_with(|_| (200, record("tw:0.9000", 0.9, "kobo-1")));
    let mut r = Rig::new("ps-send", &s, |c| {
        c.sync_direction = SyncDirection::SendOnly;
    });
    r.open_text();
    r.settle();
    r.set_cursor(20);
    r.sync_now();
    assert!(s.gets().is_empty(), "{:?}", s.gets());
    assert_eq!(s.puts().len(), 1);
    assert_eq!(r.cursor(), CharPos(20));
    assert!(r.any("Place sent to Home shelf."));
}

#[test]
fn another_books_record_is_never_taken_as_this_ones() {
    let s = server_with(|_| {
        let other = format!(
            r#"{{"document":"{}","progress":"tw:0.9000","percentage":0.9,"device":"Kobo","device_id":"kobo-1","timestamp":{}}}"#,
            "f".repeat(32),
            now() - 10
        );
        (200, other)
    });
    let mut r = Rig::new("ps-other-doc", &s, |_| {});
    r.open_text();
    r.settle();
    assert!(!r.app.confirmation_pending(), "{}", status(&r));
    assert_eq!(r.cursor(), CharPos(0));
}

#[test]
fn a_refused_sign_in_is_said_once_keeps_nothing_and_drops_the_password() {
    let s = StandIn::start(|_| (401, String::new()));
    let mut r = Rig::new("ps-refused", &s, |_| {});
    r.open_text();
    r.settle();
    assert_eq!(r.count("Sync sign-in refused by Home shelf."), 1);
    assert!(
        r.app
            .catalog_password("ps-refused", Endpoint::Sync)
            .is_none()
    );
    // Nothing more goes without a password; nothing is kept.
    r.set_cursor(150);
    r.app.position_sync.last_auto.clear();
    r.app.playback = Playback::Reading;
    r.app.tick(Instant::now());
    r.app.playback = Playback::Idle;
    r.app.tick(Instant::now());
    r.settle();
    assert_eq!(s.seen().len(), 1);
    assert_eq!(r.unsent(), 0);
    assert_eq!(r.count("Sync sign-in refused"), 1);
}

#[test]
fn the_timer_sends_while_reading_and_no_two_automatic_calls_within_25_seconds() {
    let s = server_with(|_| (404, String::new()));
    let mut r = Rig::new("ps-timer", &s, |_| {});
    r.open_text();
    r.settle();
    let t0 = Instant::now();
    r.app.playback = Playback::Reading;
    r.set_cursor(40);
    r.app.tick(t0 + Duration::from_secs(60));
    r.settle_at(t0 + Duration::from_secs(60));
    assert!(s.puts().is_empty(), "not before the minutes pass");
    // Five minutes (the default) after reading began.
    r.app.tick(t0 + Duration::from_secs(60 + 5 * 60 + 1));
    r.settle_at(t0 + Duration::from_secs(60 + 5 * 60 + 1));
    assert_eq!(s.puts().len(), 1);
    // A pause ten seconds later, somewhere else: it waits for the gap.
    r.set_cursor(60);
    r.app.playback = Playback::Paused { resume_at: None };
    r.app.tick(t0 + Duration::from_secs(60 + 5 * 60 + 11));
    r.settle_at(t0 + Duration::from_secs(60 + 5 * 60 + 11));
    assert_eq!(s.puts().len(), 1);
    r.app.tick(t0 + Duration::from_secs(60 + 5 * 60 + 27));
    r.settle_at(t0 + Duration::from_secs(60 + 5 * 60 + 27));
    assert_eq!(s.puts().len(), 2);
    assert!(
        s.puts()[1].body.contains("tw:0.3000"),
        "{}",
        s.puts()[1].body
    );
}

impl Rig {
    fn settle_at(&mut self, at: Instant) {
        let start = Instant::now();
        while !self.app.position_sync.jobs.is_empty() {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "a request never ended"
            );
            std::thread::sleep(Duration::from_millis(10));
            self.app.tick(at);
        }
    }
}

#[test]
fn this_computers_own_place_is_nothing_and_two_devices_ask() {
    let mine = Arc::new(Mutex::new(String::new()));
    let id = Arc::clone(&mine);
    let s = server_with(move |_| {
        let device = id.lock().unwrap().clone();
        (200, record("tw:0.8000", 0.8, &device))
    });
    let mut r = Rig::new("ps-devices", &s, |_| {});
    r.open_text();
    r.settle();
    // Another device: asked.
    assert!(r.app.confirmation_pending());
    r.answer(Confirm::No);
    // Asked for by the reader, a no sends this place.
    r.sync_now();
    assert!(r.app.confirmation_pending());
    r.answer(Confirm::No);
    let own = r.app.settings.catalogs.device_id.clone();
    assert_eq!(own.len(), 32, "made once, on the first send");
    *mine.lock().unwrap() = own;
    r.sync_now();
    assert!(!r.app.confirmation_pending());
    assert!(r.any("Place sent to Home shelf."));
}

#[test]
fn a_declined_offer_is_not_offered_again_by_itself() {
    let s = server_with(|_| (200, record("tw:0.7000", 0.7, "kobo-1")));
    let mut r = Rig::new("ps-declined", &s, |_| {});
    let path = r.open_text();
    r.settle();
    assert!(r.app.confirmation_pending());
    r.answer(Confirm::No);
    assert!(r.any("Kept this place."));
    // Opened again: the same place from the same device is not offered.
    r.app.open(&path).unwrap();
    r.settle();
    assert!(!r.app.confirmation_pending(), "{}", status(&r));
    // Asked for by the reader, it is.
    r.sync_now();
    assert!(r.app.confirmation_pending());
}

#[test]
fn an_offer_waits_for_a_pause_in_reading_aloud_and_drops_after_ten_minutes() {
    let s = server_with(|_| (200, record("tw:0.7000", 0.7, "kobo-1")));
    let mut r = Rig::new("ps-wait", &s, |_| {});
    r.open_text();
    r.app.playback = Playback::Reading;
    let t0 = Instant::now();
    r.settle_at(t0);
    r.app.tick(t0);
    assert!(!r.app.confirmation_pending(), "never during a sentence");
    r.app.tick(t0 + Duration::from_secs(601));
    assert!(r.any("Place from Kobo was offered. Sync my place now shows it."));
    r.app.playback = Playback::Idle;
    r.app.tick(t0 + Duration::from_secs(602));
    assert!(!r.app.confirmation_pending());
}

#[test]
fn a_server_away_keeps_the_place_says_so_once_and_sends_it_later() {
    let up = Arc::new(Mutex::new(false));
    let flag = Arc::clone(&up);
    let s = StandIn::start(move |seen| {
        if !*flag.lock().unwrap() {
            return (503, String::new());
        }
        if seen.method == "PUT" {
            (200, "{}".into())
        } else {
            (404, String::new())
        }
    });
    let mut r = Rig::new("ps-away", &s, |_| {});
    r.open_text();
    r.settle();
    assert_eq!(r.count("Home shelf sync cannot be reached."), 1);
    r.set_cursor(100);
    r.app.position_sync.last_auto.clear();
    r.app.playback = Playback::Reading;
    r.app.tick(Instant::now());
    r.app.playback = Playback::Idle;
    r.app.tick(Instant::now());
    r.settle();
    assert_eq!(r.unsent(), 1, "kept");
    assert_eq!(r.count("cannot be reached"), 1, "said once");
    // Back: the next answer from the server sends what waited.
    *up.lock().unwrap() = true;
    r.sync_now();
    r.settle();
    assert_eq!(r.unsent(), 0);
    assert!(s.puts().iter().any(|p| p.body.contains("tw:0.5000")));
}

#[test]
fn forgetting_the_server_drops_its_places_and_book_choices() {
    let s = StandIn::start(|_| (503, String::new()));
    let mut r = Rig::new("ps-forget", &s, |_| {});
    r.open_text();
    r.settle();
    r.sync_now();
    assert_eq!(r.unsent(), 1);
    let book = r.book();
    r.app
        .position_sync_set_book_choice(&book, Some(Choice::Server("ps-forget".into())));
    r.app.catalog_forget_server_data("ps-forget");
    assert_eq!(r.unsent(), 0);
    assert_eq!(r.app.position_sync_book_choice(&book), None);
}

#[test]
fn a_place_for_a_moved_address_is_never_sent_there() {
    let s = StandIn::start(|_| (503, String::new()));
    let mut r = Rig::new("ps-moved", &s, |_| {});
    r.open_text();
    r.settle();
    r.sync_now();
    assert_eq!(r.unsent(), 1);
    let other = server_with(|_| (404, String::new()));
    let url = other.url();
    let _ = r.app.update_settings(|st| {
        if let Some(c) = st.catalogs.servers.get_mut("ps-moved") {
            c.sync = url;
        }
    });
    // The reader is asked about the new address before anything goes.
    r.sync_now();
    assert!(other.seen().is_empty());
    assert!(r.app.confirmation_pending(), "{}", status(&r));
    r.answer(Confirm::Yes);
    r.settle();
    // The place kept for the old address is gone, never sent.
    assert_eq!(r.unsent(), 0);
    assert!(other.puts().is_empty(), "{:?}", other.puts());
}

#[test]
fn titles_go_only_with_the_switch_and_basic_only_with_its_own() {
    let s = server_with(|_| (404, String::new()));
    let mut r = Rig::new("ps-titles", &s, |_| {});
    r.open_text();
    r.sync_now();
    let put = s.puts().pop().unwrap();
    assert!(!put.body.contains("metadata"), "{}", put.body);
    assert!(put.header("authorization").is_none());
    let _ = r.app.update_settings(|st| {
        if let Some(c) = st.catalogs.servers.get_mut("ps-titles") {
            c.sync_send_titles = true;
            c.sync_basic = true;
        }
    });
    r.set_cursor(30);
    r.sync_now();
    let put = s.puts().pop().unwrap();
    assert!(
        put.body.contains(r#""filename":"notes.txt""#),
        "{}",
        put.body
    );
    assert!(
        put.header("authorization")
            .is_some_and(|a| a.starts_with("Basic ")),
        "{}",
        put.head
    );
}

#[test]
fn matching_by_file_name_names_the_book_by_its_name() {
    let s = server_with(|_| (404, String::new()));
    let mut r = Rig::new("ps-name", &s, |c| c.sync_match = SyncMatch::FileName);
    r.open_text();
    r.settle();
    let get = &s.gets()[0];
    assert!(get.path.ends_with(&md5_hex("notes.txt")), "{}", get.path);
}

#[test]
fn a_book_that_cannot_be_read_sends_nothing_and_says_so_once() {
    let s = server_with(|_| (404, String::new()));
    let mut r = Rig::new("ps-unread", &s, |_| {});
    // A folder: no file to read.
    let meta = DocumentMeta {
        path: Some(r.tmp.path().to_path_buf()),
        ..DocumentMeta::default()
    };
    let doc = Document::new(meta, ropey::Rope::from_str("words here"), Vec::new());
    r.app
        .open_document(doc, DocKey("folder-book".into()), "Folder".into());
    r.app.position_sync_opened();
    r.settle();
    r.app.position_sync_opened();
    r.settle();
    assert_eq!(
        r.count("this book could not be read for its fingerprint"),
        1
    );
    assert!(s.seen().is_empty());
}

#[test]
fn always_go_moves_without_asking_and_never_go_stays() {
    let s = server_with(|_| (200, record("tw:0.6000", 0.6, "kobo-1")));
    let mut r = Rig::new("ps-always", &s, |_| {});
    let _ = r
        .app
        .update_settings(|st| st.catalogs.sync_ahead = SyncAhead::Always);
    r.open_text();
    r.settle();
    assert_eq!(r.cursor(), CharPos(120));
    assert!(r.any("At 60 percent, as on Kobo."));
    let _ = r
        .app
        .update_settings(|st| st.catalogs.sync_ahead = SyncAhead::Never);
    r.set_cursor(0);
    r.sync_now();
    assert_eq!(r.cursor(), CharPos(0));
    assert!(!r.app.confirmation_pending());
}

#[test]
fn without_the_plain_http_answer_it_asks_and_sends_nothing_first() {
    let s = server_with(|_| (404, String::new()));
    let mut r = Rig::new("ps-plain", &s, |c| c.sync_plain_http_allowed = false);
    r.open_text();
    r.settle();
    assert!(s.seen().is_empty(), "no key over plain HTTP without a yes");
    r.sync_now();
    assert!(
        status(&r).starts_with("Sign in to sync without encryption? y or n"),
        "{}",
        status(&r)
    );
    r.answer(Confirm::Yes);
    r.settle();
    assert!(!s.seen().is_empty());
    assert!(r.app.settings.catalogs.servers["ps-plain"].sync_plain_http_allowed);
}

#[test]
fn the_book_list_turns_sync_on_off_or_back_to_the_default() {
    let s = server_with(|_| (404, String::new()));
    let mut r = Rig::new("ps-list", &s, |_| {});
    r.open_text();
    r.settle();
    r.app.dispatch(Command::Action(ActionId::PositionSyncBook));
    let list = r.app.list_model().unwrap().clone();
    assert_eq!(list.title, "Position sync for this book");
    assert_eq!(
        list.items,
        [
            "Home shelf, 127.0.0.1",
            "No sync for this book",
            "As other books"
        ]
    );
    assert!(matches!(r.app.list, Some(ListKind::PositionSync(_))));
    r.app.dispatch(Command::Choose(1));
    assert!(r.any("notes.txt syncs with no server."), "{:?}", r.texts());
    r.app.dispatch(Command::Action(ActionId::PositionSyncNow));
    assert!(status(&r).starts_with("Position sync is off for this book."));
    r.app.dispatch(Command::Action(ActionId::PositionSyncBook));
    r.app.dispatch(Command::Choose(2));
    assert!(r.any("notes.txt syncs with Home shelf."), "{:?}", r.texts());
    let book = r.book();
    assert_eq!(r.app.position_sync_book_choice(&book), None);
    let picks = [Pick::Server("ps-list".into())];
    let _ = r.app.choose_position_sync(&picks, 0);
    assert_eq!(
        r.app.position_sync_book_choice(&book),
        Some(Choice::Server("ps-list".into()))
    );
}

#[test]
fn a_book_from_a_server_syncs_with_it_before_the_setting() {
    let s = server_with(|_| (404, String::new()));
    let other = server_with(|_| (404, String::new()));
    let mut r = Rig::new("ps-origin", &s, |_| {});
    let path = r.tmp.path().join("notes.txt");
    std::fs::write(&path, "x".repeat(200)).unwrap();
    let key = DocKey::for_path(&path).0;
    let _ = r.app.update_settings(|st| {
        st.catalogs.servers.insert(
            "ps-origin-2".into(),
            CatalogServer {
                name: "Second shelf".into(),
                sync: other.url(),
                sync_username: "reader".into(),
                sync_same_login: false,
                sync_plain_http_allowed: true,
                ..CatalogServer::default()
            },
        );
    });
    r.app.catalog_bind_addresses("ps-origin-2");
    let password = credentials::Password::new(PASSWORD).unwrap();
    credentials::store_catalog_secret(&credential_accounts("ps-origin-2")[2], &password).unwrap();
    r.app
        .position_sync
        .origins
        .insert(key, "ps-origin-2".into());
    r.app.open(&path).unwrap();
    r.settle();
    assert!(s.seen().is_empty());
    assert_eq!(other.gets().len(), 1);
}
