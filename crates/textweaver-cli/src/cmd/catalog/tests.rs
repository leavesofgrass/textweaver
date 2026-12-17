//! `tw catalog` and `tw position`, run in this process against stand-in
//! servers on 127.0.0.1, with every file under a folder in the build's
//! target folder and the credential store kept in memory: no network, no
//! real store, and no `tw` program run as a child. Each test names its
//! servers apart, since the memory store is shared by the process.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use clap::Parser as _;

use super::{CatalogCommand, execute_with};
use crate::cmd::position::{self, PositionCommand};

/// One request the stand-in saw: its method, path, and whether it
/// carried each kind of sign-in.
#[derive(Clone, Debug)]
struct Seen {
    method: String,
    path: String,
    basic: bool,
    key: bool,
}

type Log = Arc<Mutex<Vec<Seen>>>;

const FEED_HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
<id>urn:example:feed</id><updated>2026-12-01T00:00:00Z</updated><title>Example Library</title>"#;

fn book(n: usize, title: &str, href: &str) -> String {
    format!(
        r#"<entry><title>{title}</title><id>urn:example:book{n}</id><updated>2026-12-01T00:00:00Z</updated>
<author><name>Ada Example</name></author>
<link rel="http://opds-spec.org/acquisition" href="{href}" type="application/epub+zip"/></entry>"#
    )
}

fn level(title: &str, href: &str) -> String {
    format!(
        r#"<entry><title>{title}</title><id>urn:example:{title}</id><updated>2026-12-01T00:00:00Z</updated>
<link rel="subsection" href="{href}" type="application/atom+xml;profile=opds-catalog;kind=acquisition"/></entry>"#
    )
}

/// Another device's place, nine tenths into the book, stored just now.
fn further_place() -> Vec<u8> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!(
        r#"{{"percentage":0.9,"progress":"tw:0.9000","device":"Reader","device_id":"other-device-1","timestamp":{now}}}"#
    )
    .into_bytes()
}

/// The stand-in's answer to `method path`. `/locked/` asks for a sign-in
/// first; under `/far/`, the sync server holds another device's place
/// further on. Under `/md/`, the catalog holds one Markdown book, a book
/// textweaver opens, dated later once `newer` is set.
fn answer(method: &str, path: &str, basic: bool, newer: bool) -> (u16, &'static str, Vec<u8>) {
    if let Some(rest) = path.strip_prefix("/locked") {
        if !basic {
            return (401, "text/plain", b"sign in".to_vec());
        }
        return answer(method, rest, basic, newer);
    }
    if let Some(rest) = path.strip_prefix("/md") {
        let updated = if newer {
            "2020-02-01T00:00:00Z"
        } else {
            "2020-01-01T00:00:00Z"
        };
        return match (method, rest) {
            ("GET", "/opds") => (
                200,
                "application/atom+xml;profile=opds-catalog",
                format!(
                    r#"{FEED_HEAD}<entry><title>Notes</title><id>urn:example:notes</id><updated>{updated}</updated>
<author><name>Ada Example</name></author>
<link rel="http://opds-spec.org/acquisition" href="/md/books/notes.md" type="text/markdown"/></entry></feed>"#
                )
                .into_bytes(),
            ),
            ("GET", "/books/notes.md") => (
                200,
                "text/markdown",
                b"# Notes\n\nCall me Ishmael. Some years ago.\n".to_vec(),
            ),
            _ => answer(method, rest, basic, newer),
        };
    }
    if let Some(rest) = path.strip_prefix("/far") {
        if method == "GET" && rest.starts_with("/kosync/syncs/progress/") {
            return (200, "application/json", further_place());
        }
        return answer(method, rest, basic, newer);
    }
    // Under `/lost/`, the place held does not land in any book here.
    if let Some(rest) = path.strip_prefix("/lost") {
        if method == "GET" && rest.starts_with("/kosync/syncs/progress/") {
            let body = br#"{"percentage":"half","progress":"x","device":"Reader","device_id":"other-device-2","timestamp":1765000000}"#;
            return (200, "application/json", body.to_vec());
        }
        return answer(method, rest, basic, newer);
    }
    // Under `/broken/`, the fetch of a place fails.
    if let Some(rest) = path.strip_prefix("/broken") {
        if method == "GET" && rest.starts_with("/kosync/syncs/progress/") {
            return (500, "text/plain", b"down".to_vec());
        }
        return answer(method, rest, basic, newer);
    }
    let feed = |entries: String| {
        (
            200,
            "application/atom+xml;profile=opds-catalog",
            format!("{FEED_HEAD}{entries}</feed>").into_bytes(),
        )
    };
    match (method, path) {
        ("GET", "/opds") => feed(format!(
            "{}{}",
            level("Newest", "/opds/new"),
            book(1, "Moby-Dick", "/books/moby.epub")
        )),
        ("GET", "/opds/new") => feed(book(2, "Walden", "/books/walden.epub")),
        ("GET", p) if p.starts_with("/books/") => {
            let mut body = b"PK\x03\x04mimetypeapplication/epub+zip".to_vec();
            body.resize(2048, b'.');
            (200, "application/epub+zip", body)
        }
        ("GET", "/kosync/users/auth") => {
            (200, "application/json", br#"{"authorized":"OK"}"#.to_vec())
        }
        ("GET", p) if p.starts_with("/kosync/syncs/progress/") => {
            (200, "application/json", b"{}".to_vec())
        }
        ("PUT", "/kosync/syncs/progress") => (
            200,
            "application/json",
            br#"{"document":"x","timestamp":1765000000}"#.to_vec(),
        ),
        _ => (404, "text/plain", b"not here".to_vec()),
    }
}

fn serve_one(stream: TcpStream, log: &Log, newer: &AtomicBool) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() {
        return;
    }
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let path = parts.next().unwrap_or_default().to_owned();
    let (mut basic, mut key, mut length) = (false, false, 0usize);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("authorization:") {
            basic = true;
        }
        if lower.starts_with("x-auth-key:") {
            key = true;
        }
        if let Some(v) = lower.strip_prefix("content-length:") {
            length = v.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    let _ = reader.read_exact(&mut body);
    log.lock().unwrap().push(Seen {
        method: method.clone(),
        path: path.clone(),
        basic,
        key,
    });
    let (status, ty, body) = answer(&method, &path, basic, newer.load(Ordering::SeqCst));
    let mut stream = stream;
    let ask = if status == 401 {
        "WWW-Authenticate: Basic realm=\"Example\"\r\n"
    } else {
        ""
    };
    let head = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: {ty}\r\n{ask}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body);
}

/// Starts a stand-in; its base address and the requests it saw.
fn stand_in() -> (String, Log) {
    let (base, log, _) = stand_in_dated();
    (base, log)
}

/// [`stand_in`], with the switch that dates its Markdown book later.
fn stand_in_dated() -> (String, Log, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let log: Log = Arc::default();
    let newer = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&log);
    let dated = Arc::clone(&newer);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            serve_one(stream, &seen, &dated);
        }
    });
    (base, log, newer)
}

fn seen(log: &Log) -> Vec<Seen> {
    log.lock().unwrap().clone()
}

#[derive(clap::Parser)]
struct CatalogCli {
    #[command(subcommand)]
    command: CatalogCommand,
}

#[derive(clap::Parser)]
struct PositionCli {
    #[command(subcommand)]
    command: PositionCommand,
}

/// `tw catalog ARGS --home HOME`, the password given as a terminal would.
fn catalog(home: &Path, args: &[&str]) -> anyhow::Result<super::Output> {
    let mut argv = vec!["tw-catalog".to_owned()];
    argv.extend(args.iter().map(|s| (*s).to_owned()));
    argv.extend(["--home".to_owned(), home.display().to_string()]);
    let cli = CatalogCli::try_parse_from(argv).unwrap();
    execute_with(cli.command, |d| {
        d.test_password = Some("correct horse".into())
    })
}

/// `tw catalog ARGS --home HOME`, with `input` as standard input.
fn catalog_in(home: &Path, args: &[&str], input: &str) -> anyhow::Result<super::Output> {
    let mut argv = vec!["tw-catalog".to_owned()];
    argv.extend(args.iter().map(|s| (*s).to_owned()));
    argv.extend(["--home".to_owned(), home.display().to_string()]);
    let cli = CatalogCli::try_parse_from(argv).unwrap();
    execute_with(cli.command, |d| d.set_input(input))
}

fn lines(out: &super::Output) -> String {
    out.lines.join("\n")
}

fn error_line(err: &anyhow::Error) -> String {
    crate::cmd::one_line(err)
}

/// A folder for one test's settings, state and books, in the build's
/// target folder, never the system's temporary folder; the credential
/// store in memory.
fn home() -> tempfile::TempDir {
    textweaver_components::fake::memory_credentials();
    let exe = std::env::current_exe().unwrap();
    let root: PathBuf = exe.parent().map(|p| p.join("catalog-cli-tests")).unwrap();
    std::fs::create_dir_all(&root).unwrap();
    tempfile::tempdir_in(root).unwrap()
}

/// A small book to sync, in `home`.
fn a_book(home: &Path) -> String {
    let book = home.join("book.md");
    std::fs::write(&book, "# A book\n\nCall me Ishmael. Some years ago.\n").unwrap();
    book.display().to_string()
}

/// `tw position ARGS --home HOME`, with the book's sync server set to the
/// saved server `server`; standard input holds the password, read only
/// with `--password-stdin`, before any request.
fn position_cmd(home: &Path, server: &str, args: &[&str]) -> anyhow::Result<super::Output> {
    let mut argv = vec!["tw-position".to_owned()];
    argv.extend(args.iter().map(|s| (*s).to_owned()));
    argv.extend(["--home".to_owned(), home.display().to_string()]);
    let cli = PositionCli::try_parse_from(argv).unwrap();
    position::execute(cli.command, |d| {
        d.set_input("correct horse\n");
        if let Some(id) = d.app.cli_find_server(server) {
            d.app
                .update_settings(|s| s.catalogs.sync_other_books = id)
                .unwrap();
        }
    })
}

/// Saves a sync server named `name` at `sync`, with a user name.
fn add_sync(home: &Path, name: &str, sync: &str) {
    catalog(
        home,
        &[
            "add",
            name,
            "--sync",
            sync,
            "--user",
            "reader",
            "--allow-plain-http-sync",
            "--home-network-sync",
        ],
    )
    .unwrap();
}

#[test]
fn the_credential_store_is_memory_only_in_tests() {
    assert!(!textweaver_components::credentials::system_store_in_build());
}

#[test]
fn a_question_with_no_flag_is_refused_with_its_flag() {
    let (base, log) = stand_in();
    let home = home();
    let address = format!("{base}/locked/opds");
    let add = |flags: &[&str]| {
        let mut argv = vec!["add", "Plain", address.as_str(), "--user", "reader"];
        argv.extend_from_slice(flags);
        catalog(home.path(), &argv)
    };
    // A server that asks for a sign-in over plain http: refused, with the
    // flag that answers; another flag does not answer it.
    for flags in [&[][..], &["--home-network", "--allow-plain-http-sync"][..]] {
        let err = add(flags).unwrap_err();
        let line = error_line(&err);
        assert!(line.contains("Add --allow-plain-http "), "{line}");
    }
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).contains("No saved servers"), "{}", lines(&out));
    // The password never went out unanswered.
    assert!(seen(&log).iter().all(|s| !s.basic), "{:?}", seen(&log));
    add(&["--allow-plain-http"]).unwrap();
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).starts_with("Plain"), "{}", lines(&out));
    assert!(
        lines(&out).contains("Set to remember the password."),
        "{}",
        lines(&out)
    );
    assert!(seen(&log).iter().any(|s| s.basic));
    // The yes is recorded for this server: browsing asks no more.
    let out = catalog(home.path(), &["browse", "Plain"]).unwrap();
    assert!(lines(&out).contains("Moby-Dick"), "{}", lines(&out));
}

#[test]
fn the_catalog_flag_leaves_the_sync_question_refused() {
    let (base, log) = stand_in();
    let home = home();
    let address = format!("{base}/locked/opds");
    let sync = format!("{base}/kosync");
    let add = |flags: &[&str]| {
        let mut argv = vec![
            "add",
            "Both",
            address.as_str(),
            "--sync",
            sync.as_str(),
            "--user",
            "reader",
            "--allow-plain-http",
        ];
        argv.extend_from_slice(flags);
        catalog(home.path(), &argv)
    };
    let err = add(&[]).unwrap_err();
    let line = error_line(&err);
    assert!(line.contains("Add --allow-plain-http-sync"), "{line}");
    // Nothing saved, and no key went to the sync address.
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).contains("No saved servers"), "{}", lines(&out));
    assert!(seen(&log).iter().all(|s| !s.key), "{:?}", seen(&log));
    add(&["--allow-plain-http-sync"]).unwrap();
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).starts_with("Both"), "{}", lines(&out));
}

#[test]
fn a_refused_same_sign_in_sends_nothing_to_the_sync_host() {
    let (catalog_base, _catalog_log) = stand_in();
    let (sync_base, sync_log) = stand_in();
    let home = home();
    let address = format!("{catalog_base}/opds");
    let sync = format!("{sync_base}/kosync");
    let err = catalog(
        home.path(),
        &[
            "add",
            "Apart",
            &address,
            "--sync",
            &sync,
            "--user",
            "reader",
            "--allow-plain-http",
            "--allow-plain-http-sync",
        ],
    )
    .unwrap_err();
    let line = error_line(&err);
    assert!(
        line.contains("Send the catalog password to sync too?"),
        "{line}"
    );
    assert!(line.contains("Add --same-sign-in"), "{line}");
    assert!(seen(&sync_log).is_empty(), "{:?}", seen(&sync_log));
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).contains("No saved servers"), "{}", lines(&out));
}

#[test]
fn a_refused_keep_question_answers_nothing_and_sends_no_password() {
    let (base, _log) = stand_in();
    let (moved_base, moved_log) = stand_in();
    let home = home();
    let book = a_book(home.path());
    add_sync(home.path(), "Moved", &format!("{base}/kosync"));
    // The sync address moved by a hand edit: its print stays the old one.
    let mut d = super::Driver::new(
        Some(home.path().to_owned()),
        super::Answers::default(),
        super::PasswordFrom::Terminal,
    );
    let id = d.app.cli_find_server("Moved").unwrap();
    let print_before = d.app.settings().catalogs.servers[&id].sync_origin.clone();
    let moved = format!("{moved_base}/kosync");
    d.app
        .update_settings(|s| {
            if let Some(server) = s.catalogs.servers.get_mut(&id) {
                server.sync = moved.clone();
            }
        })
        .unwrap();
    d.finish();
    drop(d);
    // Pull with the password given before the run: the Keep question is
    // refused, and nothing at all is answered or sent.
    let err = position_cmd(home.path(), "Moved", &["pull", &book, "--password-stdin"]).unwrap_err();
    let line = error_line(&err);
    assert!(line.contains("Use the saved password for sync?"), "{line}");
    assert!(
        line.contains("Answer it in textweaver's catalogs"),
        "{line}"
    );
    assert!(seen(&moved_log).is_empty(), "{:?}", seen(&moved_log));
    let d = super::Driver::new(
        Some(home.path().to_owned()),
        super::Answers::default(),
        super::PasswordFrom::Terminal,
    );
    let server = &d.app.settings().catalogs.servers[&id];
    assert_eq!(server.sync_origin, print_before);
    assert_eq!(server.sync, moved);
}

#[test]
fn an_address_that_holds_a_key_is_never_an_argument() {
    let home = home();
    for args in [
        &["add", "Keyed", "http://127.0.0.1:9/api/opds/abcd1234efgh"][..],
        &[
            "add",
            "Keyed",
            "--sync",
            "http://127.0.0.1:9/kosync?apikey=abcd1234efgh5678",
        ][..],
    ] {
        let err = catalog(home.path(), args).unwrap_err();
        let line = error_line(&err);
        assert!(line.contains("holds a key"), "{line}");
        let flag = if args.contains(&"--sync") {
            "--sync-stdin"
        } else {
            "--address-stdin"
        };
        assert!(line.contains(flag), "{line}");
    }
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).contains("No saved servers"), "{}", lines(&out));
    // The stdin options take the place of the argument, not beside it.
    assert!(
        CatalogCli::try_parse_from(["tw-catalog", "add", "A", "http://x", "--address-stdin"])
            .is_err()
    );
}

#[test]
fn add_list_browse_get_and_forget() {
    let (base, log) = stand_in();
    let home = home();
    let address = format!("{base}/opds");
    catalog(home.path(), &["add", "Shelf", &address, "--home-network"]).unwrap();
    let out = catalog(home.path(), &["list", "--json"]).unwrap();
    let json = out.json.unwrap();
    let servers = json["servers"].as_array().unwrap();
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0]["name"], "Shelf");
    assert_eq!(servers[0]["catalog_host"], "127.0.0.1");
    // No address in any form.
    assert!(!json.to_string().contains("/opds"), "{json}");

    let out = catalog(home.path(), &["browse", "Shelf", "--json"]).unwrap();
    let rows = out.json.unwrap();
    let kinds: Vec<_> = rows["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["kind"].as_str().unwrap().to_owned())
        .collect();
    assert!(kinds.contains(&"level".to_owned()), "{kinds:?}");
    assert!(kinds.contains(&"book".to_owned()), "{kinds:?}");
    let level = kinds.iter().position(|k| k == "level").unwrap() + 1;
    let out = catalog(home.path(), &["browse", "Shelf", &level.to_string()]).unwrap();
    assert!(lines(&out).contains("Walden"), "{}", lines(&out));

    let book = kinds.iter().position(|k| k == "book").unwrap() + 1;
    let out = catalog(home.path(), &["get", "Shelf", &book.to_string()]).unwrap();
    let file = PathBuf::from(out.lines[0].clone());
    let root = textweaver_app::store::library::resolve_path(home.path());
    assert!(file.starts_with(&root), "{}", file.display());
    assert!(!out.lines[0].starts_with(r"\\"), "{}", out.lines[0]);
    assert!(file.is_file());
    let downloads = |log: &Log| {
        seen(log)
            .iter()
            .filter(|s| s.path.starts_with("/books/"))
            .count()
    };
    assert_eq!(downloads(&log), 1);

    // Asked again, the book is already here: no second request.
    let out = catalog(home.path(), &["get", "Shelf", &book.to_string()]).unwrap();
    assert_eq!(PathBuf::from(out.lines[0].clone()), file);
    assert_eq!(downloads(&log), 1);

    // A copy into a folder of the reader's own, never over a file.
    let shelf = home.path().join("shelf");
    std::fs::create_dir(&shelf).unwrap();
    let shelf_arg = shelf.display().to_string();
    let first = catalog(
        home.path(),
        &["get", "Shelf", &book.to_string(), "--to", &shelf_arg],
    )
    .unwrap();
    let second = catalog(
        home.path(),
        &["get", "Shelf", &book.to_string(), "--to", &shelf_arg],
    )
    .unwrap();
    assert_ne!(first.lines[0], second.lines[0]);
    assert_eq!(std::fs::read_dir(&shelf).unwrap().count(), 2);

    // A missing row is refused in words.
    let err = catalog(home.path(), &["browse", "Shelf", "9"]).unwrap_err();
    assert!(error_line(&err).contains("No row 9"));

    let out = catalog(home.path(), &["forget", "Shelf", "--yes"]).unwrap();
    assert!(lines(&out).starts_with("Done: Shelf forgotten."));
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).contains("No saved servers"));
    // No request ever carried a sign-in: none was set.
    assert!(seen(&log).iter().all(|s| !s.basic && !s.key));
}

#[test]
fn check_tests_the_catalog_then_the_sync_sign_in() {
    let (base, log) = stand_in();
    let home = home();
    let address = format!("{base}/opds");
    catalog(home.path(), &["add", "Checked", &address, "--home-network"]).unwrap();
    let out = catalog(home.path(), &["check", "Checked"]).unwrap();
    assert_eq!(lines(&out), "Pass: catalog answers.");

    // A sync-only server: its sign-in check, with the key.
    add_sync(home.path(), "CheckSync", &format!("{base}/kosync"));
    log.lock().unwrap().clear();
    let out = catalog(
        home.path(),
        &["check", "CheckSync", "--allow-plain-http-sync"],
    )
    .unwrap();
    assert_eq!(lines(&out), "Pass: sync signed in.");
    assert!(
        seen(&log)
            .iter()
            .any(|s| s.path == "/kosync/users/auth" && s.key),
        "{:?}",
        seen(&log)
    );

    let err = catalog(home.path(), &["check", "Nowhere"]).unwrap_err();
    assert!(error_line(&err).contains("No saved server named Nowhere"));
}

#[test]
fn check_new_turns_the_quiet_check_on_with_its_answer() {
    let (base, _log) = stand_in();
    let home = home();
    let address = format!("{base}/opds");
    // Without the flag, the switch stays off and nothing is asked.
    catalog(home.path(), &["add", "Quiet", &address]).unwrap();
    let out = catalog(home.path(), &["list", "--json"]).unwrap();
    assert_eq!(out.json.unwrap()["servers"][0]["check_new"], false);
    catalog(home.path(), &["add", "Checking", &address, "--check-new"]).unwrap();
    let out = catalog(home.path(), &["list", "--json"]).unwrap();
    let json = out.json.unwrap();
    let row = json["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "Checking")
        .cloned()
        .unwrap();
    assert_eq!(row["check_new"], true, "{json}");
}

#[test]
fn a_password_is_never_an_argument() {
    assert!(
        CatalogCli::try_parse_from(["tw-catalog", "add", "A", "http://x", "--password", "p"])
            .is_err()
    );
    assert!(
        CatalogCli::try_parse_from(["tw-catalog", "add", "A", "http://x", "--keep-password"])
            .is_err()
    );
    // Forget with no terminal and no --yes stops before asking.
    let home = home();
    let mut d = super::Driver::new(
        Some(home.path().to_owned()),
        super::Answers::default(),
        super::PasswordFrom::Terminal,
    );
    let err = super::forget(&mut d, "Nowhere", false, &super::Common::default()).unwrap_err();
    assert!(error_line(&err).contains("No saved server"));
}

#[test]
fn forget_names_everything_it_removes() {
    let said = super::forget_lines("Shelf").join("\n");
    for part in [
        "Forgetting Shelf removes:",
        "passwords and keys",
        "saved place",
        "found new",
        "Places waiting",
        "Downloads waiting",
        "choice to sync",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[test]
fn position_status_and_push_go_to_the_books_sync_server() {
    let (base, log) = stand_in();
    let home = home();
    let book = a_book(home.path());

    // With no sync server: a failure in words; no request.
    let err = position_cmd(home.path(), "PosSync", &["status", &book]).unwrap_err();
    assert!(error_line(&err).contains("No sync server"), "{err}");
    assert!(seen(&log).is_empty());

    add_sync(home.path(), "PosSync", &format!("{base}/kosync"));
    log.lock().unwrap().clear();

    // Status fetches and sends nothing.
    let out = position_cmd(
        home.path(),
        "PosSync",
        &["status", &book, "--allow-plain-http"],
    )
    .unwrap();
    assert!(
        lines(&out).contains("No place on PosSync"),
        "{}",
        lines(&out)
    );
    assert!(seen(&log).iter().all(|s| s.method == "GET"));

    // Push fetches first, then sends the place, with the key and never
    // the password.
    log.lock().unwrap().clear();
    let out = position_cmd(
        home.path(),
        "PosSync",
        &["push", &book, "--allow-plain-http"],
    )
    .unwrap();
    assert!(
        lines(&out).contains("Place sent to PosSync"),
        "{}",
        lines(&out)
    );
    let log_now = seen(&log);
    let first = log_now.first().expect("a request");
    assert_eq!(first.method, "GET", "{log_now:?}");
    let put = log_now.iter().find(|s| s.method == "PUT").expect("a PUT");
    assert!(put.key && !put.basic, "{log_now:?}");
}

#[test]
fn push_never_goes_over_a_place_further_on_unasked() {
    let (base, log) = stand_in();
    let home = home();
    let book = a_book(home.path());
    add_sync(home.path(), "Far", &format!("{base}/far/kosync"));

    // Status says where the server's place is, and what pull would do.
    let out = position_cmd(home.path(), "Far", &["status", &book, "--allow-plain-http"]).unwrap();
    let said = lines(&out);
    assert!(said.contains("Far has 90 percent. From Reader."), "{said}");
    assert!(said.contains("Pull would go there."), "{said}");

    log.lock().unwrap().clear();
    let err = position_cmd(home.path(), "Far", &["push", &book, "--allow-plain-http"]).unwrap_err();
    let line = error_line(&err);
    assert!(line.contains("place further on"), "{line}");
    assert!(line.contains("--over-further"), "{line}");
    assert!(
        seen(&log).iter().all(|s| s.method == "GET"),
        "{:?}",
        seen(&log)
    );

    let out = position_cmd(
        home.path(),
        "Far",
        &["push", &book, "--allow-plain-http", "--over-further"],
    )
    .unwrap();
    assert!(lines(&out).contains("Place sent to Far"), "{}", lines(&out));
    assert!(seen(&log).iter().any(|s| s.method == "PUT"));
}

#[test]
fn push_never_goes_over_a_place_it_cannot_weigh() {
    let (base, log) = stand_in();
    let home = home();
    let book = a_book(home.path());
    add_sync(home.path(), "Lost", &format!("{base}/lost/kosync"));
    log.lock().unwrap().clear();
    let err =
        position_cmd(home.path(), "Lost", &["push", &book, "--allow-plain-http"]).unwrap_err();
    let line = error_line(&err);
    assert!(line.contains("Not sent: the place on Lost"), "{line}");
    assert!(line.contains("not found in this book"), "{line}");
    assert!(line.contains("--over-further"), "{line}");
    assert!(
        seen(&log).iter().all(|s| s.method == "GET"),
        "{:?}",
        seen(&log)
    );
    let out = position_cmd(
        home.path(),
        "Lost",
        &["push", &book, "--allow-plain-http", "--over-further"],
    )
    .unwrap();
    assert!(
        lines(&out).contains("Place sent to Lost"),
        "{}",
        lines(&out)
    );
    assert!(seen(&log).iter().any(|s| s.method == "PUT"));
}

#[test]
fn push_sends_nothing_when_the_fetch_fails() {
    let (base, log) = stand_in();
    let home = home();
    let book = a_book(home.path());
    add_sync(home.path(), "Broken", &format!("{base}/broken/kosync"));
    log.lock().unwrap().clear();
    for flags in [&[][..], &["--over-further"][..]] {
        let mut args = vec!["push", book.as_str(), "--allow-plain-http"];
        args.extend_from_slice(flags);
        assert!(position_cmd(home.path(), "Broken", &args).is_err());
    }
    assert!(!seen(&log).is_empty());
    assert!(
        seen(&log).iter().all(|s| s.method == "GET"),
        "{:?}",
        seen(&log)
    );
}

#[test]
fn position_fails_when_the_direction_does_not_allow_it() {
    let (base, log) = stand_in();
    let home = home();
    let book = a_book(home.path());
    add_sync(home.path(), "OnlySends", &format!("{base}/kosync"));
    let mut d = super::Driver::new(
        Some(home.path().to_owned()),
        super::Answers::default(),
        super::PasswordFrom::Terminal,
    );
    let id = d.app.cli_find_server("OnlySends").unwrap();
    d.app
        .update_settings(|s| {
            if let Some(server) = s.catalogs.servers.get_mut(&id) {
                server.sync_direction =
                    textweaver_app::store::catalog_settings::SyncDirection::SendOnly;
            }
        })
        .unwrap();
    d.finish();
    drop(d);
    log.lock().unwrap().clear();
    for op in ["status", "pull"] {
        let err =
            position_cmd(home.path(), "OnlySends", &[op, &book, "--allow-plain-http"]).unwrap_err();
        assert!(error_line(&err).contains("only sends"), "{op}: {err}");
    }
    assert!(seen(&log).is_empty(), "{:?}", seen(&log));
    // Push to a server set to send only: sent with no fetch, and said so
    // first, within 40 characters.
    let out = position_cmd(
        home.path(),
        "OnlySends",
        &["push", &book, "--allow-plain-http"],
    )
    .unwrap();
    let said = lines(&out);
    let first = out.lines.first().cloned().unwrap_or_default();
    assert_eq!(first, "No fetch: sync is set to send only.", "{said}");
    assert!(first.chars().count() <= 40);
    assert!(said.contains("Place sent to OnlySends"), "{said}");
    let log_now = seen(&log);
    assert!(log_now.iter().all(|s| s.method == "PUT"), "{log_now:?}");
    assert!(!log_now.is_empty());
}

#[test]
fn check_asks_the_sync_address_its_own_questions() {
    let (base, log) = stand_in();
    let home = home();
    add_sync(home.path(), "AskSync", &format!("{base}/kosync"));
    // The plain http yes forgotten: the check must ask it again.
    let mut d = super::Driver::new(
        Some(home.path().to_owned()),
        super::Answers::default(),
        super::PasswordFrom::Terminal,
    );
    let id = d.app.cli_find_server("AskSync").unwrap();
    d.app
        .update_settings(|s| {
            if let Some(server) = s.catalogs.servers.get_mut(&id) {
                server.sync_plain_http_allowed = false;
            }
        })
        .unwrap();
    d.finish();
    drop(d);
    log.lock().unwrap().clear();
    // The catalog's flag does not answer the sync address's question.
    let err = catalog(home.path(), &["check", "AskSync", "--allow-plain-http"]).unwrap_err();
    let line = error_line(&err);
    assert!(line.contains("Add --allow-plain-http-sync"), "{line}");
    assert!(seen(&log).iter().all(|s| !s.key), "{:?}", seen(&log));
    let out = catalog(
        home.path(),
        &["check", "AskSync", "--allow-plain-http-sync"],
    )
    .unwrap();
    assert_eq!(lines(&out), "Pass: sync signed in.");
    assert!(seen(&log).iter().any(|s| s.key));
}

#[test]
fn standard_input_values_are_checked_before_any_request() {
    let (base, log) = stand_in();
    let home = home();
    let address = format!("{base}/opds");
    let sync = format!("{base}/kosync");
    let password = "correct horse";
    let cases: [(&[&str], String, &str); 5] = [
        // Out of order: the password where the address belongs.
        (
            &["--address-stdin", "--password-stdin"],
            format!("{password}\n{address}\n"),
            "line 1, is not an http or https address",
        ),
        // Out of order: an address where the password belongs.
        (
            &["--sync-stdin", "--password-stdin"],
            format!("{sync}\n{address}\n"),
            "line 2, looks like an address",
        ),
        // A line missing.
        (
            &["--address-stdin", "--password-stdin"],
            format!("{address}\n"),
            "no password on standard input, line 2 is missing",
        ),
        // An empty line.
        (
            &["--address-stdin", "--sync-stdin"],
            format!("\n{sync}\n"),
            "no catalog address on standard input, line 1 was empty",
        ),
        // Nothing at all.
        (
            &["--sync-stdin"],
            String::new(),
            "no sync address on standard input, line 1 is missing",
        ),
    ];
    for (flags, input, said) in cases {
        let mut args = vec![
            "add",
            "FromStdin",
            "--user",
            "reader",
            "--allow-plain-http",
            "--home-network",
            "--allow-plain-http-sync",
            "--home-network-sync",
        ];
        args.extend_from_slice(flags);
        let err = catalog_in(home.path(), &args, &input).unwrap_err();
        let line = error_line(&err);
        assert!(line.contains(said), "{flags:?}: {line}");
        assert!(
            line.contains("catalog address, sync address, password"),
            "{line}"
        );
        for value in [password, address.as_str(), sync.as_str(), "127.0.0.1"] {
            assert!(!line.contains(value), "{flags:?}: {line}");
        }
    }
    assert!(seen(&log).is_empty(), "{:?}", seen(&log));
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).contains("No saved servers"), "{}", lines(&out));
    // In order, the same values save the server.
    catalog_in(
        home.path(),
        &[
            "add",
            "FromStdin",
            "--address-stdin",
            "--allow-plain-http",
            "--home-network",
        ],
        &format!("{address}\n"),
    )
    .unwrap();
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).starts_with("FromStdin"), "{}", lines(&out));
}

/// Changes the saved server named `name` in the settings under `home`.
fn change_server(
    home: &Path,
    name: &str,
    change: impl FnOnce(&mut textweaver_app::store::catalog_settings::CatalogServer),
) {
    let mut d = super::Driver::new(
        Some(home.to_owned()),
        super::Answers::default(),
        super::PasswordFrom::Terminal,
    );
    let id = d.app.cli_find_server(name).unwrap();
    d.app
        .update_settings(|s| {
            if let Some(server) = s.catalogs.servers.get_mut(&id) {
                change(server);
            }
        })
        .unwrap();
    d.finish();
}

#[test]
fn a_downloaded_book_follows_its_own_record() {
    let (base, log, newer) = stand_in_dated();
    let home = home();
    catalog(
        home.path(),
        &[
            "add",
            "Own",
            &format!("{base}/md/opds"),
            "--sync",
            &format!("{base}/md/kosync"),
            "--user",
            "reader",
            "--same-sign-in",
            "--allow-plain-http",
            "--home-network",
            "--allow-plain-http-sync",
            "--home-network-sync",
        ],
    )
    .unwrap();
    let out = catalog(home.path(), &["get", "Own", "1"]).unwrap();
    let first = PathBuf::from(out.lines[0].clone());
    let first_text = std::fs::read(&first).unwrap();
    let book = first.display().to_string();

    // With nothing chosen and no server for other books, the book syncs
    // with the server it came from.
    log.lock().unwrap().clear();
    let out = position_cmd(home.path(), "-", &["status", &book, "--allow-plain-http"]).unwrap();
    assert!(lines(&out).contains("No place on Own"), "{}", lines(&out));
    assert!(
        seen(&log)
            .iter()
            .any(|s| s.path.starts_with("/md/kosync/syncs/progress/")),
        "{:?}",
        seen(&log)
    );

    // A newer copy in the catalog: said on the book's row, and get saves
    // it beside the old file, which stays as it was.
    newer.store(true, Ordering::SeqCst);
    let out = catalog(home.path(), &["browse", "Own"]).unwrap();
    assert!(lines(&out).contains("Newer copy"), "{}", lines(&out));
    let out = catalog(home.path(), &["browse", "Own", "1"]).unwrap();
    assert!(
        lines(&out).contains("Download the newer copy"),
        "{}",
        lines(&out)
    );
    let out = catalog(home.path(), &["get", "Own", "1"]).unwrap();
    let second = PathBuf::from(out.lines[0].clone());
    assert_ne!(second, first);
    assert_eq!(second.parent(), first.parent());
    assert_eq!(std::fs::read(&first).unwrap(), first_text);
    assert!(second.is_file());

    // "off" in the book's own record is honored: nothing is fetched.
    let record = first
        .parent()
        .unwrap()
        .join(".textweaver")
        .join("catalog-record.json");
    let mut v: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
    let name = first.file_name().unwrap().to_str().unwrap().to_owned();
    v["books"][&name]["sync"] = serde_json::Value::from("off");
    std::fs::write(&record, serde_json::to_vec_pretty(&v).unwrap()).unwrap();
    log.lock().unwrap().clear();
    let err =
        position_cmd(home.path(), "Own", &["status", &book, "--allow-plain-http"]).unwrap_err();
    assert!(error_line(&err).contains("Position sync is off"), "{err}");
    assert!(seen(&log).is_empty(), "{:?}", seen(&log));

    // The server's downloads folder moved: the record is no longer
    // trusted, and the book syncs with nothing, not with the server for
    // other books, said in words.
    let elsewhere = home.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    let folder = elsewhere.display().to_string();
    change_server(home.path(), "Own", |s| s.folder = folder);
    let second_book = second.display().to_string();
    let err = position_cmd(
        home.path(),
        "Own",
        &["status", &second_book, "--allow-plain-http"],
    )
    .unwrap_err();
    assert!(error_line(&err).contains("not trusted"), "{err}");
    assert!(seen(&log).is_empty(), "{:?}", seen(&log));
}

#[test]
fn the_help_gives_the_order_of_standard_input() {
    use clap::CommandFactory as _;
    let mut cmd = CatalogCli::command();
    let help = cmd
        .find_subcommand_mut("add")
        .unwrap()
        .render_long_help()
        .to_string();
    for line in [
        "1. The catalog address, with --address-stdin.",
        "2. The sync address, with --sync-stdin.",
        "3. The password, with --password-stdin.",
    ] {
        assert!(help.contains(line), "{help}");
    }
}
