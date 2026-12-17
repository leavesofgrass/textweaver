//! Saved catalog servers, at the shared level both apps use: the form,
//! the test on save, the questions, the secrets, the file and forgetting.
//! Every server is a stand-in on 127.0.0.1 in this process, and every
//! secret goes to the in-memory credential store; nothing reaches the
//! network or the system's store.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use textweaver_a11y::{LogAnnouncer, Shared};
use textweaver_components::credentials;
use textweaver_keymap::ActionId;
use textweaver_store::catalog_settings::credential_accounts;
use textweaver_store::{CatalogServer, Paths};

use super::Endpoint;
use crate::AppConfig;
use crate::app::App;
use crate::command::{Command, Confirm, PromptPurpose};
use crate::list_model::PromptKey;

const FEED: &str = "<?xml version=\"1.0\"?><feed xmlns=\"http://www.w3.org/2005/Atom\"><id>urn:x</id><title>Example Shelf</title><updated>2026-01-01T00:00:00Z</updated></feed>";

/// A stand-in server on 127.0.0.1: answers each request with `answer`,
/// given the request's head, and records every head.
struct StandIn {
    port: u16,
    heads: Arc<Mutex<Vec<String>>>,
}

impl StandIn {
    fn start(answer: fn(&str) -> String) -> StandIn {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let heads = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&heads);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    match stream.read(&mut byte) {
                        Ok(1) => head.push(byte[0]),
                        _ => break,
                    }
                }
                let head = String::from_utf8_lossy(&head).into_owned();
                let reply = answer(&head);
                seen.lock().unwrap().push(head);
                let _ = stream.write_all(reply.as_bytes());
            }
        });
        StandIn { port, heads }
    }

    fn address(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    fn heads(&self) -> Vec<String> {
        self.heads.lock().unwrap().clone()
    }
}

fn reply(status: &str, extra: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/atom+xml;profile=opds-catalog\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
        body.len()
    )
}

/// A catalog with no sign-in.
fn open_catalog(_: &str) -> String {
    reply("200 OK", "", FEED)
}

/// A catalog behind Basic sign-in, and a position sync server.
fn signed_catalog(head: &str) -> String {
    let lower = head.to_ascii_lowercase();
    if lower.starts_with("get /sync/users/auth") {
        return if lower.contains("x-auth-user: ada") && lower.contains("x-auth-key: ") {
            reply("200 OK", "", "{\"authorized\":\"OK\"}")
        } else {
            reply("401 Unauthorized", "", "{}")
        };
    }
    if lower.contains("authorization: basic") {
        reply("200 OK", "", FEED)
    } else {
        reply(
            "401 Unauthorized",
            "WWW-Authenticate: Basic realm=\"books\"\r\n",
            "",
        )
    }
}

/// Not a catalog: a web page.
fn web_page(_: &str) -> String {
    let body = "<html><body>Hi</body></html>";
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

struct Rig {
    app: App,
    said: Shared<LogAnnouncer>,
    _tmp: tempfile::TempDir,
}

impl Rig {
    fn new() -> Rig {
        textweaver_components::fake::memory_credentials();
        let tmp = tempfile::tempdir().unwrap();
        let said = Shared::new(LogAnnouncer::default());
        let app = App::new(AppConfig {
            announcer: Box::new(said.clone()),
            paths: Some(Paths::under(tmp.path())),
            ..AppConfig::for_tests()
        });
        Rig {
            app,
            said,
            _tmp: tmp,
        }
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

    fn action(&mut self, a: ActionId) {
        self.app.dispatch(Command::Action(a));
    }

    fn key(&mut self, k: PromptKey) {
        self.app.dispatch(Command::PromptKey(k));
    }

    /// Replaces the open field's text.
    fn set(&mut self, text: &str) {
        self.key(PromptKey::SetText(text.to_owned()));
    }

    fn tab(&mut self) {
        self.key(PromptKey::Tab);
    }

    /// The open field: its label and its text.
    fn field(&self) -> (String, String) {
        let p = self.app.prompt_model().expect("a prompt is open");
        (p.label.clone(), p.text())
    }

    /// Tabs to the field whose label starts with `label`.
    fn go_to_field(&mut self, label: &str) {
        for _ in 0..40 {
            if self.field().0.starts_with(label) {
                return;
            }
            self.tab();
        }
        panic!("no field {label}");
    }

    fn fill(&mut self, label: &str, text: &str) {
        self.go_to_field(label);
        self.set(text);
    }

    /// Enter in the form, then ticks until the test has answered.
    fn save(&mut self) {
        self.key(PromptKey::Enter);
        self.wait();
    }

    fn wait(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while self.app.catalog_testing() && Instant::now() < deadline {
            self.app.tick(Instant::now());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!self.app.catalog_testing(), "the test never answered");
    }

    fn confirm(&mut self, answer: Confirm) {
        self.app.dispatch(Command::Confirm(answer));
        self.wait();
    }

    fn servers(&self) -> Vec<(String, CatalogServer)> {
        self.app
            .settings
            .catalogs
            .servers
            .iter()
            .map(|(id, s)| (id.clone(), s.clone()))
            .collect()
    }
}

#[test]
fn the_form_has_its_fields_in_order_and_tab_keeps_what_was_typed() {
    let mut rig = Rig::new();
    rig.action(ActionId::CatalogAdd);
    assert!(rig.any("Add a server. Tab moves between fields"));
    let mut labels = Vec::new();
    for _ in 0..10 {
        labels.push(rig.field().0);
        rig.tab();
    }
    let words: Vec<String> = labels
        .iter()
        .map(|l| l.split(',').next().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(
        words,
        [
            "Name",
            "Catalog address",
            "User name",
            "Password",
            "Remember the password",
            "Check quietly for new books",
            "Position sync address",
            "Sync uses the same sign-in",
            "More settings",
            "Name",
        ]
    );
    assert_eq!(labels[0], "Name, 1 of 9");
    assert_eq!(labels[1], "Catalog address, 2 of 9");
    assert!(labels[4].starts_with("Remember the password"), "{labels:?}");
    assert!(labels[8].starts_with("More settings"), "{labels:?}");
    assert_eq!(labels[9], "Name, 1 of 9", "Tab wraps");
    // Same sign-in off: the sync user name and password appear.
    rig.go_to_field("Sync uses the same sign-in");
    rig.key(PromptKey::Down);
    assert_eq!(rig.field().1, "off");
    rig.tab();
    assert_eq!(rig.field().0, "Sync user name, 9 of 11");
    // More settings on: the advanced part.
    rig.go_to_field("More settings");
    rig.key(PromptKey::Up);
    assert_eq!(rig.field().1, "on");
    rig.tab();
    assert!(
        rig.field().0.starts_with("Certificate file"),
        "{:?}",
        rig.field()
    );
    // Typed values stay across Tab.
    rig.fill("Name", "Ada's books");
    rig.tab();
    rig.tab();
    rig.go_to_field("Name");
    assert_eq!(rig.field().1, "Ada's books");
    rig.key(PromptKey::Escape);
    assert!(rig.any("Canceled. No server was saved."));
    assert!(rig.servers().is_empty());
}

#[test]
fn a_password_is_masked_never_said_and_kept_only_in_the_store() {
    let server = StandIn::start(signed_catalog);
    let mut rig = Rig::new();
    rig.action(ActionId::CatalogAdd);
    rig.fill("Name", "Shelf one");
    rig.fill("Catalog address", &server.address("/opds"));
    rig.fill("User name", "ada");
    rig.go_to_field("Password");
    for c in "pw-cat-one".chars() {
        rig.key(PromptKey::Char(c));
    }
    let p = rig.app.prompt_model().unwrap();
    assert!(p.is_masked(), "the password field is masked");
    assert_eq!(p.shown_text(), "**********");
    rig.tab();
    let state = format!("{:?}", rig.app.catalog_servers);
    assert!(!state.contains("pw-cat-one"), "{state}");
    rig.key(PromptKey::BackTab);
    rig.tab();
    rig.go_to_field("Password");
    assert!(rig.any("Password: 10 characters, hidden"), "{}", rig.all());
    rig.save();
    // Plain HTTP: asked once, before any password is sent.
    assert!(
        rig.any("Sign in without encryption? y or n"),
        "{}",
        rig.all()
    );
    assert!(
        !server
            .heads()
            .iter()
            .any(|h| h.to_ascii_lowercase().contains("authorization")),
        "no password before the yes"
    );
    rig.confirm(Confirm::Yes);
    assert!(
        rig.any("Shelf one answers: Example Shelf."),
        "{}",
        rig.all()
    );
    assert!(rig.any("Saved Shelf one."), "{}", rig.all());
    let servers = rig.servers();
    let (id, saved) = &servers[0];
    assert_eq!(id, "shelf-one");
    assert!(
        saved.plain_http_allowed,
        "the answer is kept with the server"
    );
    assert_eq!(saved.username, "ada");
    // The password is in the store under its account, nowhere else.
    let account = &credential_accounts(id)[0];
    assert_eq!(
        credentials::stored_catalog_secret(account).map(|p| p.reveal().to_owned()),
        Some("pw-cat-one".to_owned())
    );
    let settings = toml::to_string(&rig.app.settings).unwrap();
    assert!(!settings.contains("pw-cat-one"));
    assert!(!rig.all().contains("pw-cat-one"), "never said");
    // Signed in, so a row may say so; the client's settings carry it all.
    assert_eq!(
        rig.app.catalog_signed_in_as(id, Endpoint::Catalog),
        Some("ada".to_owned())
    );
    let config = rig
        .app
        .catalog_server_config(id, Endpoint::Catalog)
        .unwrap();
    assert!(config.plain_http_allowed);
    assert!(config.credentials.is_some());
    // Sign out drops only this session's; Forget a saved password the
    // store's.
    rig.action(ActionId::CatalogForgetPassword);
    assert!(rig.any("Forgot the saved password for Shelf one."));
    assert_eq!(credentials::stored_catalog_secret(account), None);
    assert_eq!(rig.app.catalog_signed_in_as(id, Endpoint::Catalog), None);
}

#[test]
fn position_sync_is_tested_with_its_sign_in_check() {
    let server = StandIn::start(signed_catalog);
    let mut rig = Rig::new();
    rig.action(ActionId::CatalogAdd);
    rig.fill("Name", "Sync two");
    rig.fill("User name", "ada");
    rig.fill("Password", "pw-sync-two");
    rig.fill("Position sync address", &server.address("/sync/"));
    rig.save();
    assert!(
        rig.any("Sign in to sync without encryption? y or n"),
        "{}",
        rig.all()
    );
    rig.confirm(Confirm::Yes);
    assert!(rig.any("Signed in to sync on Sync two."), "{}", rig.all());
    let servers = rig.servers();
    let (id, saved) = &servers[0];
    assert_eq!(
        saved.sync,
        server.address("/sync"),
        "trailing slash removed"
    );
    assert!(saved.sync_plain_http_allowed);
    assert!(!saved.plain_http_allowed, "one answer per address");
    assert_eq!(
        rig.app.catalog_signed_in_as(id, Endpoint::Sync),
        Some("ada".to_owned())
    );
    let heads = server.heads();
    let check = heads
        .iter()
        .find(|h| h.contains("/sync/users/auth"))
        .unwrap();
    assert!(
        !check.contains("pw-sync-two"),
        "the key, never the password"
    );
}

#[test]
fn a_failed_test_asks_before_saving_and_no_opens_the_form_again() {
    let server = StandIn::start(web_page);
    let mut rig = Rig::new();
    rig.action(ActionId::CatalogAdd);
    rig.fill("Name", "Page three");
    rig.fill("Catalog address", &server.address("/"));
    rig.save();
    assert!(
        rig.any("Not a catalog: Page three sent a web page."),
        "{}",
        rig.all()
    );
    assert!(rig.any("Save Page three without a working test? y or n"));
    rig.confirm(Confirm::No);
    assert!(rig.servers().is_empty());
    assert!(
        rig.field().0.starts_with("Catalog address"),
        "{:?}",
        rig.field()
    );
    rig.save();
    rig.confirm(Confirm::Yes);
    assert_eq!(rig.servers().len(), 1);
    assert!(rig.any("Saved Page three."));
}

#[test]
fn a_wrong_field_is_said_and_the_form_opens_on_it() {
    let mut rig = Rig::new();
    rig.action(ActionId::CatalogAdd);
    rig.fill("Catalog address", "https://books.example/opds");
    rig.key(PromptKey::Enter);
    assert!(rig.any("Name needed."), "{}", rig.all());
    assert!(rig.field().0.starts_with("Name"));
    rig.set("Four");
    rig.fill("Catalog address", "https://https://books.example");
    rig.key(PromptKey::Enter);
    assert!(rig.any("Two schemes in the address."), "{}", rig.all());
    rig.set("ftp://books.example");
    rig.key(PromptKey::Enter);
    assert!(rig.any("Not a web address."));
    rig.set("");
    rig.key(PromptKey::Enter);
    assert!(rig.any("No address typed."));
    assert!(!rig.app.catalog_testing(), "nothing was contacted");
    assert!(rig.servers().is_empty());
}

#[test]
fn a_secret_address_goes_to_the_store_and_never_into_a_file() {
    let server = StandIn::start(open_catalog);
    let mut rig = Rig::new();
    rig.action(ActionId::CatalogAdd);
    rig.fill("Name", "Kavita five");
    let address = server.address("/api/opds/k3y-0f-the-reader-55");
    rig.fill("Catalog address", &address);
    rig.save();
    // A key over plain HTTP is a sign-in without encryption: asked first.
    assert!(
        rig.any("Sign in without encryption? y or n"),
        "{}",
        rig.all()
    );
    assert!(
        !server.heads().iter().any(|h| h.contains("k3y")),
        "the key was not sent before the yes"
    );
    rig.confirm(Confirm::Yes);
    assert!(rig.any("Saved Kavita five."), "{}", rig.all());
    assert!(
        rig.any("Address kept secret, for Kavita five."),
        "{}",
        rig.all()
    );
    let servers = rig.servers();
    let (id, saved) = &servers[0];
    assert!(saved.address_is_secret);
    assert!(saved.catalog.is_empty());
    assert_eq!(saved.key_segment, 3);
    assert_eq!(
        credentials::stored_catalog_secret(&credential_accounts(id)[1])
            .map(|p| p.reveal().to_owned()),
        Some(address.clone())
    );
    assert!(!rig.all().contains("k3y-0f-the-reader-55"), "never said");
    let config = rig
        .app
        .catalog_server_config(id, Endpoint::Catalog)
        .unwrap();
    assert!(config.address.is_secret());
    assert_eq!(config.key.unwrap().expose(), "k3y-0f-the-reader-55");
    // Edited with the field left empty, the address stays.
    rig.action(ActionId::CatalogEdit);
    rig.go_to_field("Catalog address");
    assert_eq!(rig.field().1, "");
    assert!(rig.any("Catalog address: kept secret"), "{}", rig.all());
    rig.save();
    assert!(rig.servers()[0].1.address_is_secret);
    // Its file holds no secret.
    let file = rig._tmp.path().join("kavita.twcatalog");
    rig.action(ActionId::CatalogExport);
    assert_eq!(rig.app.prompt_purpose, PromptPurpose::SaveCatalogServerFile);
    rig.set(file.to_str().unwrap());
    rig.key(PromptKey::Enter);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("k3y"), "{text}");
    assert!(!text.contains(&server.port.to_string()), "{text}");
}

#[test]
fn a_server_file_adds_a_new_server_with_every_consent_off() {
    let server = StandIn::start(open_catalog);
    let mut rig = Rig::new();
    let _ = rig.app.update_settings(|s| {
        s.catalogs.servers.insert(
            "shelf".into(),
            CatalogServer {
                name: "Shelf".into(),
                catalog: server.address("/opds"),
                ..CatalogServer::default()
            },
        );
    });
    let file = rig._tmp.path().join("shelf.twcatalog");
    let body = format!(
        "name = \"Shelf\"\ncatalog = \"{}\"\nplain_http_allowed = true\nhome = true\npassword = \"nope\"\n",
        server.address("/opds")
    );
    std::fs::write(&file, body).unwrap();
    rig.action(ActionId::CatalogImport);
    rig.set(file.to_str().unwrap());
    rig.key(PromptKey::Enter);
    assert!(
        rig.any("Left out, as a file never holds secrets: password."),
        "{}",
        rig.all()
    );
    // The name is taken: said, and the form stays.
    rig.key(PromptKey::Enter);
    assert!(rig.any("Shelf is already saved."), "{}", rig.all());
    rig.set("Shelf copy");
    rig.save();
    assert!(rig.any("Added Shelf copy from the file."), "{}", rig.all());
    let servers = rig.servers();
    let (id, copy) = servers.iter().find(|(id, _)| id != "shelf").unwrap();
    assert_eq!(id, "shelf-copy");
    assert!(!copy.plain_http_allowed && !copy.home && !copy.check_new);
}

#[test]
fn forgetting_a_server_asks_and_removes_its_secrets_and_its_name() {
    let mut rig = Rig::new();
    let _ = rig.app.update_settings(|s| {
        s.catalogs.servers.insert(
            "gone".into(),
            CatalogServer {
                name: "Gone".into(),
                catalog: "https://books.example/opds".into(),
                ..CatalogServer::default()
            },
        );
        s.catalogs.sync_other_books = "gone".into();
    });
    for account in credential_accounts("gone") {
        let p = credentials::Password::new("secret-of-gone").unwrap();
        credentials::store_catalog_secret(&account, &p).unwrap();
    }
    rig.action(ActionId::CatalogForget);
    assert!(rig.any("Forget Gone? y or n. Its books stay where they are."));
    assert_eq!(
        rig.app.destructive_question(),
        Some(crate::command::DestructiveVerb::Remove)
    );
    rig.confirm(Confirm::Yes);
    assert!(rig.any("Forgot Gone. Its books stay in"), "{}", rig.all());
    assert!(rig.servers().is_empty());
    assert!(rig.app.settings.catalogs.sync_other_books.is_empty());
    for account in credential_accounts("gone") {
        assert_eq!(credentials::stored_catalog_secret(&account), None);
    }
}

#[test]
fn the_starter_list_fills_the_form_and_saves_nothing() {
    let mut rig = Rig::new();
    rig.action(ActionId::CatalogAddKnown);
    let rows = rig.app.list_model().map(|l| l.items.clone()).unwrap();
    assert!(rows[0].starts_with("Project Gutenberg"), "{rows:?}");
    assert!(rows.iter().any(|r| r.starts_with("Kavita")));
    rig.app.dispatch(Command::Choose(0));
    assert!(rig.any("Add Project Gutenberg."), "{}", rig.all());
    rig.go_to_field("Catalog address");
    assert_eq!(rig.field().1, "https://www.gutenberg.org/ebooks.opds/");
    // Asking for use by people only: no quiet check.
    rig.go_to_field("Check quietly");
    rig.key(PromptKey::Up);
    rig.key(PromptKey::Enter);
    assert!(rig.any("Project Gutenberg"), "{}", rig.all());
    assert!(
        rig.field().0.starts_with("Check quietly"),
        "{:?}",
        rig.field()
    );
    rig.key(PromptKey::Escape);
    assert!(rig.servers().is_empty());
    // A help row leaves the host to type.
    rig.action(ActionId::CatalogAddKnown);
    rig.app.dispatch(Command::Choose(4));
    assert!(
        rig.field().0.starts_with("Catalog address"),
        "{:?}",
        rig.field()
    );
    assert!(rig.any("Put the host in place of HOST"));
    rig.key(PromptKey::Enter);
    assert!(rig.any("Host not typed yet."), "{}", rig.all());
}

#[test]
fn an_address_change_asks_about_the_saved_password() {
    let first = StandIn::start(open_catalog);
    let second = StandIn::start(open_catalog);
    let mut rig = Rig::new();
    let _ = rig.app.update_settings(|s| {
        s.catalogs.servers.insert(
            "moved".into(),
            CatalogServer {
                name: "Moved".into(),
                catalog: first.address("/opds"),
                username: "ada".into(),
                plain_http_allowed: true,
                digest_used: true,
                ..CatalogServer::default()
            },
        );
    });
    let account = credential_accounts("moved")[0].clone();
    credentials::store_catalog_secret(&account, &credentials::Password::new("pw-moved").unwrap())
        .unwrap();
    rig.action(ActionId::CatalogEdit);
    rig.fill("Catalog address", &second.address("/opds"));
    rig.key(PromptKey::Enter);
    assert!(
        rig.any("Keep the password for the new address? y or n"),
        "{}",
        rig.all()
    );
    rig.confirm(Confirm::No);
    assert!(rig.any("Saved Moved."), "{}", rig.all());
    assert_eq!(credentials::stored_catalog_secret(&account), None);
    let saved = &rig.servers()[0].1;
    assert!(!saved.plain_http_allowed, "answers go with the old address");
    assert!(!saved.digest_used);
}

/// What the lanes that connect use: the client's settings, the shared
/// gate, answers saved per address, Digest learned, the password asked
/// for, and the epoch that says a client must be built again.
#[test]
fn the_api_for_the_lanes_that_connect() {
    let server = StandIn::start(signed_catalog);
    let mut rig = Rig::new();
    let _ = rig.app.update_settings(|s| {
        s.catalogs.servers.insert(
            "lane".into(),
            CatalogServer {
                name: "Lane".into(),
                catalog: server.address("/opds"),
                username: "ada".into(),
                remember_password: false,
                ..CatalogServer::default()
            },
        );
    });
    assert!(Arc::ptr_eq(
        &rig.app.catalog_gate("lane"),
        &rig.app.catalog_gate("lane")
    ));
    let config = rig
        .app
        .catalog_server_config("lane", Endpoint::Catalog)
        .unwrap();
    assert!(config.credentials.is_none(), "no password held yet");
    assert!(!config.plain_http_allowed);
    assert_eq!(
        rig.app
            .catalog_server_config("none", Endpoint::Catalog)
            .err(),
        Some(super::ConfigProblem::Unknown)
    );
    assert_eq!(
        rig.app.catalog_server_config("lane", Endpoint::Sync).err(),
        Some(super::ConfigProblem::NoAddress)
    );
    let epoch = rig.app.catalog_server_epoch("lane");
    rig.app
        .catalog_save_answer("lane", Endpoint::Catalog, super::Answer::PlainHttp);
    assert!(rig.app.catalog_server_epoch("lane") > epoch);
    assert!(rig.servers()[0].1.plain_http_allowed);
    assert!(!rig.servers()[0].1.home, "never one switch for both");
    rig.app
        .catalog_save_answer("lane", Endpoint::Sync, super::Answer::Home);
    assert!(rig.servers()[0].1.sync_home);
    assert!(!rig.servers()[0].1.home, "each end answers for itself");
    // A password asked for, with "Remember" off, is held for the session.
    fn then(app: &mut App, id: &str, end: Endpoint) -> Vec<crate::command::Effect> {
        let m = format!("then {id} {end:?}");
        app.tell(&m);
        Vec::new()
    }
    // A lane calls it from a command's handler, inside dispatch, which
    // makes the prompt; called directly, the effects are adopted here.
    let effects = rig
        .app
        .catalog_ask_password("lane", Endpoint::Catalog, Some(then));
    rig.app.adopt(&effects, true);
    assert_eq!(rig.app.prompt_purpose, PromptPurpose::CatalogPassword);
    assert!(rig.app.prompt_model().unwrap().is_masked());
    for c in "pw-lane".chars() {
        rig.key(PromptKey::Char(c));
    }
    rig.key(PromptKey::Enter);
    assert!(rig.any("then lane Catalog"), "{}", rig.all());
    assert_eq!(
        rig.app
            .catalog_password("lane", Endpoint::Catalog)
            .map(|p| p.expose().to_owned()),
        Some("pw-lane".to_owned())
    );
    assert_eq!(
        credentials::stored_catalog_secret(&credential_accounts("lane")[0]),
        None,
        "not remembered"
    );
    // A client built from it signs in; what it learned is kept.
    let config = rig
        .app
        .catalog_server_config("lane", Endpoint::Catalog)
        .unwrap();
    let gate = rig.app.catalog_gate("lane");
    let client = crate::catalog_http::Client::with_gate(config, gate).unwrap();
    let address = crate::catalog_http::Address::parse(&server.address("/opds")).unwrap();
    let reply = client
        .get(&crate::catalog_http::Request::page(address, false))
        .unwrap();
    assert_eq!(reply.status, 200);
    rig.app.catalog_learned("lane", Endpoint::Catalog, &client);
    assert_eq!(
        rig.app.catalog_signed_in_as("lane", Endpoint::Catalog),
        Some("ada".to_owned())
    );
    // Sign out drops the session's password.
    rig.action(ActionId::CatalogSignOut);
    assert!(rig.any("Signed out of Lane."), "{}", rig.all());
    assert_eq!(rig.app.catalog_password("lane", Endpoint::Catalog), None);
}

#[test]
fn no_command_says_not_built_and_none_names_an_address() {
    let mut rig = Rig::new();
    for a in [
        ActionId::CatalogEdit,
        ActionId::CatalogForget,
        ActionId::CatalogExport,
        ActionId::CatalogForgetPassword,
        ActionId::CatalogSignOut,
    ] {
        rig.action(a);
        assert!(rig.any("No server is saved."), "{a:?}");
    }
    assert!(!rig.any("not built yet"));
}
