//! `tw catalog` and `tw position`, run in this process against a stand-in
//! server on 127.0.0.1, with every file under a temporary folder and the
//! credential store kept in memory: no network, no real store.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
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

/// The stand-in's answer to `method path`; `/locked/` asks for a
/// sign-in first.
fn answer(method: &str, path: &str, basic: bool) -> (u16, &'static str, Vec<u8>) {
    if let Some(rest) = path.strip_prefix("/locked") {
        if !basic {
            return (401, "text/plain", b"sign in".to_vec());
        }
        return answer(method, rest, basic);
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

fn serve_one(stream: TcpStream, log: &Log) {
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
    let (status, ty, body) = answer(&method, &path, basic);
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

/// Starts the stand-in; its base address and the requests it saw.
fn stand_in() -> (String, Log) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let log: Log = Arc::default();
    let seen = Arc::clone(&log);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            serve_one(stream, &seen);
        }
    });
    (base, log)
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

fn catalog(home: &Path, args: &[&str]) -> anyhow::Result<super::Output> {
    let mut argv = vec!["tw-catalog".to_owned()];
    argv.extend(args.iter().map(|s| (*s).to_owned()));
    argv.extend(["--home".to_owned(), home.display().to_string()]);
    let cli = CatalogCli::try_parse_from(argv).unwrap();
    execute_with(cli.command, |d| {
        d.test_password = Some("correct horse".into())
    })
}

fn lines(out: &super::Output) -> String {
    out.lines.join("\n")
}

fn home() -> tempfile::TempDir {
    textweaver_components::fake::memory_credentials();
    tempfile::tempdir().unwrap()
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
        let mut argv = vec![
            "tw-catalog",
            "add",
            "Example",
            address.as_str(),
            "--user",
            "reader",
        ];
        argv.extend_from_slice(flags);
        let home_arg = home.path().display().to_string();
        let mut argv: Vec<String> = argv.iter().map(|s| (*s).to_owned()).collect();
        argv.extend(["--home".to_owned(), home_arg]);
        let cli = CatalogCli::try_parse_from(argv).unwrap();
        execute_with(cli.command, |d| {
            d.test_password = Some("correct horse".into())
        })
    };
    // A server that asks for a sign-in over plain http: refused, with the
    // flag that answers; another flag does not answer it.
    for flags in [&[][..], &["--home-network", "--allow-plain-link"][..]] {
        let err = add(flags).unwrap_err();
        let line = crate::cmd::one_line(&err);
        assert!(line.contains("Add --allow-plain-http"), "{line}");
    }
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).contains("No saved servers"), "{}", lines(&out));
    // The password never went out unanswered.
    assert!(
        log.lock().unwrap().iter().all(|s| !s.basic),
        "{:?}",
        log.lock().unwrap()
    );
    add(&["--allow-plain-http"]).unwrap();
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).starts_with("Example"), "{}", lines(&out));
    assert!(log.lock().unwrap().iter().any(|s| s.basic));
    // The yes is recorded for this server: browsing asks no more.
    let out = catalog(home.path(), &["browse", "Example"]).unwrap();
    assert!(lines(&out).contains("Moby-Dick"), "{}", lines(&out));
}

#[test]
fn add_list_browse_get_and_forget() {
    let (base, log) = stand_in();
    let home = home();
    let address = format!("{base}/opds");
    catalog(home.path(), &["add", "Example", &address, "--home-network"]).unwrap();
    let out = catalog(home.path(), &["list", "--json"]).unwrap();
    let json = out.json.unwrap();
    let servers = json["servers"].as_array().unwrap();
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0]["name"], "Example");
    assert_eq!(servers[0]["catalog_host"], "127.0.0.1");
    // No address in any form.
    assert!(!json.to_string().contains("/opds"), "{json}");

    let out = catalog(home.path(), &["browse", "Example", "--json"]).unwrap();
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
    let out = catalog(home.path(), &["browse", "Example", &level.to_string()]).unwrap();
    assert!(lines(&out).contains("Walden"), "{}", lines(&out));

    let book = kinds.iter().position(|k| k == "book").unwrap() + 1;
    let out = catalog(home.path(), &["get", "Example", &book.to_string()]).unwrap();
    let file = std::path::PathBuf::from(out.lines[0].clone());
    let root = textweaver_app::store::library::resolve_path(home.path());
    assert!(file.starts_with(&root), "{}", file.display());
    assert!(!out.lines[0].starts_with(r"\\"), "{}", out.lines[0]);
    assert!(file.is_file());
    let downloads = log
        .lock()
        .unwrap()
        .iter()
        .filter(|s| s.path.starts_with("/books/"))
        .count();
    assert_eq!(downloads, 1);

    // Asked again, the book is already here: no second request.
    let out = catalog(home.path(), &["get", "Example", &book.to_string()]).unwrap();
    assert_eq!(std::path::PathBuf::from(out.lines[0].clone()), file);
    let downloads = log
        .lock()
        .unwrap()
        .iter()
        .filter(|s| s.path.starts_with("/books/"))
        .count();
    assert_eq!(downloads, 1);

    // A copy into a folder of the reader's own, never over a file.
    let shelf = home.path().join("shelf");
    std::fs::create_dir(&shelf).unwrap();
    let shelf_arg = shelf.display().to_string();
    let first = catalog(
        home.path(),
        &["get", "Example", &book.to_string(), "--to", &shelf_arg],
    )
    .unwrap();
    let second = catalog(
        home.path(),
        &["get", "Example", &book.to_string(), "--to", &shelf_arg],
    )
    .unwrap();
    assert_ne!(first.lines[0], second.lines[0]);
    assert_eq!(std::fs::read_dir(&shelf).unwrap().count(), 2);

    // A search row and a missing row are refused in words.
    let err = catalog(home.path(), &["browse", "Example", "9"]).unwrap_err();
    assert!(crate::cmd::one_line(&err).contains("No row 9"));

    let out = catalog(home.path(), &["forget", "Example", "--yes"]).unwrap();
    assert!(lines(&out).starts_with("Done: Example forgotten."));
    let out = catalog(home.path(), &["list"]).unwrap();
    assert!(lines(&out).contains("No saved servers"));
    // No request ever carried a sign-in: none was set.
    assert!(log.lock().unwrap().iter().all(|s| !s.basic && !s.key));
}

#[test]
fn check_passes_and_an_unknown_server_fails_in_words() {
    let (base, _log) = stand_in();
    let home = home();
    let address = format!("{base}/opds");
    catalog(home.path(), &["add", "Example", &address, "--home-network"]).unwrap();
    let out = catalog(home.path(), &["check", "Example"]).unwrap();
    assert!(
        lines(&out).starts_with("Pass: Example answers."),
        "{}",
        lines(&out)
    );
    let err = catalog(home.path(), &["check", "Nowhere"]).unwrap_err();
    assert!(crate::cmd::one_line(&err).contains("No saved server named Nowhere"));
}

#[test]
fn a_password_is_never_an_argument() {
    assert!(
        CatalogCli::try_parse_from(["tw-catalog", "add", "A", "http://x", "--password", "p"])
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
    assert!(crate::cmd::one_line(&err).contains("No saved server"));
}

fn position_cmd(home: &Path, args: &[&str]) -> anyhow::Result<super::Output> {
    let mut argv = vec!["tw-position".to_owned()];
    argv.extend(args.iter().map(|s| (*s).to_owned()));
    argv.extend(["--home".to_owned(), home.display().to_string()]);
    let cli = PositionCli::try_parse_from(argv).unwrap();
    position::execute(cli.command, |d| {
        d.test_password = Some("correct horse".into());
        if let Some(id) = d.app.cli_find_server("Sync") {
            d.app
                .update_settings(|s| s.catalogs.sync_other_books = id)
                .unwrap();
        }
    })
}

#[test]
fn position_status_and_push_go_to_the_books_sync_server() {
    let (base, log) = stand_in();
    let home = home();
    let book = home.path().join("book.md");
    std::fs::write(&book, "# A book\n\nCall me Ishmael. Some years ago.\n").unwrap();
    let book_arg = book.display().to_string();

    // With no sync server, said in words; no request.
    let out = position_cmd(home.path(), &["status", &book_arg]).unwrap();
    assert!(lines(&out).contains("No sync server"), "{}", lines(&out));
    assert!(log.lock().unwrap().is_empty());

    let sync = format!("{base}/kosync");
    let cli = CatalogCli::try_parse_from([
        "tw-catalog",
        "add",
        "Sync",
        "",
        "--sync",
        &sync,
        "--user",
        "reader",
        "--home-network",
        "--allow-plain-http",
        "--home",
        &home.path().display().to_string(),
    ])
    .unwrap();
    execute_with(cli.command, |d| {
        d.test_password = Some("correct horse".into())
    })
    .unwrap();
    log.lock().unwrap().clear();

    // Status fetches and sends nothing.
    let out = position_cmd(
        home.path(),
        &["status", &book_arg, "--home-network", "--allow-plain-http"],
    )
    .unwrap();
    assert!(lines(&out).contains("No place on Sync"), "{}", lines(&out));
    assert!(log.lock().unwrap().iter().all(|s| s.method == "GET"));

    // Push sends the place, with the key and never the password.
    let out = position_cmd(
        home.path(),
        &["push", &book_arg, "--home-network", "--allow-plain-http"],
    )
    .unwrap();
    assert!(
        lines(&out).contains("Place sent to Sync"),
        "{}",
        lines(&out)
    );
    let seen = log.lock().unwrap().clone();
    let put = seen.iter().find(|s| s.method == "PUT").expect("a PUT");
    assert!(put.key && !put.basic, "{seen:?}");
}
