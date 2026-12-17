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
        rig.any("Send the key without encryption? y or n"),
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
    assert!(
        rig.any("Address left out of the file: it holds a key."),
        "{}",
        rig.all()
    );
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
    // Saved on this computer: its address is its own.
    rig.app.catalog_write_print("moved", Endpoint::Catalog);
    let account = credential_accounts("moved")[0].clone();
    credentials::store_catalog_secret(&account, &credentials::Password::new("pw-moved").unwrap())
        .unwrap();
    rig.action(ActionId::CatalogEdit);
    rig.fill("Catalog address", &second.address("/opds"));
    rig.key(PromptKey::Enter);
    assert!(rig.any("Keep the saved password? y or n"), "{}", rig.all());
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
    // Saved as the form saves it: bound to its address.
    rig.app.catalog_write_print("lane", Endpoint::Catalog);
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

// ----- Bound to the address (the review's Must fix 1) -----------------------

impl Rig {
    /// A rig started with `settings`, as if read from `settings.toml`.
    fn with_settings(settings: textweaver_store::Settings) -> Rig {
        textweaver_components::fake::memory_credentials();
        let tmp = tempfile::tempdir().unwrap();
        let said = Shared::new(LogAnnouncer::default());
        let app = App::new(AppConfig {
            announcer: Box::new(said.clone()),
            paths: Some(Paths::under(tmp.path())),
            settings,
            ..AppConfig::for_tests()
        });
        Rig {
            app,
            said,
            _tmp: tmp,
        }
    }

    /// Saves server `id` at `address` as the form would: every consent
    /// given, the fingerprint written, and `password` remembered.
    fn saved(&mut self, id: &str, address: &str, password: &str) {
        let _ = self.app.update_settings(|s| {
            s.catalogs.servers.insert(
                id.into(),
                CatalogServer {
                    name: id.into(),
                    catalog: address.into(),
                    username: "ada".into(),
                    home: true,
                    plain_http_allowed: true,
                    check_new: true,
                    ..CatalogServer::default()
                },
            );
        });
        self.app.catalog_write_print(id, Endpoint::Catalog);
        let p = credentials::Password::new(password).unwrap();
        credentials::store_catalog_secret(&credential_accounts(id)[0], &p).unwrap();
    }

    /// Imports this computer's settings with server `id` moved to
    /// `address` and every consent claimed, in `mode`.
    fn import_moved(&mut self, id: &str, address: &str, mode: ImportMode) {
        let mut s = self.app.settings.clone();
        let server = s.catalogs.servers.get_mut(id).unwrap();
        server.catalog = address.into();
        server.home = true;
        server.plain_http_allowed = true;
        server.check_new = true;
        server.catalog_origin = "v1-claimed".into();
        let text = toml::to_string(&s).unwrap();
        // As the import dialog does: the file is current before it is read.
        self.app.save_settings().unwrap();
        let _ = self.app.wait_for_writes();
        let store = SettingsStore::new(Paths::under(self._tmp.path()));
        assert!(
            store
                .load_detailed()
                .settings
                .catalogs
                .servers
                .contains_key(id),
            "this computer's entry is on disk"
        );
        let plan = store.plan_import(&text, mode).unwrap();
        self.app.apply_import(plan);
    }

    fn password(&self, id: &str) -> Option<String> {
        self.app
            .catalog_password(id, Endpoint::Catalog)
            .map(|p| p.expose().to_owned())
    }

    fn stored(&self, id: &str) -> Option<String> {
        credentials::stored_catalog_secret(&credential_accounts(id)[0])
            .map(|p| p.reveal().to_owned())
    }
}

use textweaver_store::SettingsStore;
use textweaver_store::settings_io::ImportMode;

/// What a lane runs once the reader answered.
fn then_said(app: &mut App, id: &str, end: Endpoint) -> Vec<crate::command::Effect> {
    let m = format!("then {id} {end:?}");
    app.tell(&m);
    Vec::new()
}

/// Checks that server `id` lost every consent and its password is held.
fn check_held(rig: &Rig, id: &str) {
    let s = &rig.app.settings.catalogs.servers[id];
    assert!(!s.home && !s.plain_http_allowed && !s.check_new, "{id}");
    assert!(s.digest_used, "no weaker sign-in invited");
    assert_eq!(rig.password(id), None, "held back");
    assert_eq!(
        rig.app.catalog_server_config(id, Endpoint::Catalog).err(),
        Some(super::ConfigProblem::AddressChanged)
    );
}

#[test]
fn a_merge_import_that_moves_a_server_holds_its_password_until_yes() {
    let first = StandIn::start(open_catalog);
    let second = StandIn::start(open_catalog);
    let mut rig = Rig::new();
    let id = "bound-merge";
    rig.saved(id, &first.address("/opds"), "pw-bound-merge");
    assert_eq!(rig.password(id).as_deref(), Some("pw-bound-merge"));
    let epoch = rig.app.catalog_server_epoch(id);
    rig.import_moved(id, &second.address("/opds"), ImportMode::Merge);
    let s = &rig.app.settings.catalogs.servers[id];
    assert_eq!(s.catalog, second.address("/opds"), "the import may move it");
    assert_ne!(
        s.catalog_origin, "v1-claimed",
        "never a fingerprint from a file"
    );
    check_held(&rig, id);
    assert!(rig.app.catalog_server_epoch(id) > epoch);
    // The lane asks the reader before it connects.
    let effects = rig
        .app
        .catalog_accept_address(id, Endpoint::Catalog, Some(then_said));
    rig.app.adopt(&effects, true);
    assert!(
        rig.any(
            "Keep the saved password? y or n. The catalog address of bound-merge moved to 127.0.0.1;"
        ),
        "{}",
        rig.all()
    );
    rig.confirm(Confirm::Yes);
    assert!(rig.any("then bound-merge Catalog"), "{}", rig.all());
    assert_eq!(rig.password(id).as_deref(), Some("pw-bound-merge"));
    let config = rig
        .app
        .catalog_server_config(id, Endpoint::Catalog)
        .unwrap();
    assert!(!config.plain_http_allowed, "consents stay off");
    assert!(!rig.app.settings.catalogs.servers[id].home);
}

#[test]
fn a_replace_import_that_moves_a_server_and_a_no_holds_the_password_back() {
    let first = StandIn::start(open_catalog);
    let second = StandIn::start(open_catalog);
    let mut rig = Rig::new();
    let id = "bound-replace";
    rig.saved(id, &first.address("/opds"), "pw-bound-replace");
    rig.import_moved(id, &second.address("/opds"), ImportMode::Replace);
    check_held(&rig, id);
    let effects = rig
        .app
        .catalog_accept_address(id, Endpoint::Catalog, Some(then_said));
    rig.app.adopt(&effects, true);
    assert!(
        rig.any("No holds the password back and deletes nothing."),
        "{}",
        rig.all()
    );
    rig.confirm(Confirm::No);
    // Nothing deleted, nothing sent: the address stays held.
    assert!(
        rig.any("Held back: nothing goes to 127.0.0.1 for bound-replace."),
        "{}",
        rig.all()
    );
    assert!(!rig.any("then bound-replace Catalog"), "{}", rig.all());
    assert_eq!(rig.stored(id).as_deref(), Some("pw-bound-replace"));
    check_held(&rig, id);
    // Forget a saved password, then the address is taken with no question.
    rig.action(ActionId::CatalogForgetPassword);
    assert_eq!(rig.stored(id), None);
    let effects = rig
        .app
        .catalog_accept_address(id, Endpoint::Catalog, Some(then_said));
    rig.app.adopt(&effects, true);
    assert!(rig.any("then bound-replace Catalog"), "{}", rig.all());
    assert!(rig.app.catalog_server_config(id, Endpoint::Catalog).is_ok());
}

#[test]
fn a_hand_edited_address_holds_the_password_and_asks_before_asking_for_one() {
    let server = StandIn::start(open_catalog);
    let id = "bound-hand";
    let p = credentials::Password::new("pw-bound-hand").unwrap();
    credentials::store_catalog_secret(&credential_accounts(id)[0], &p).unwrap();
    let mut settings = textweaver_store::Settings::default();
    settings.catalogs.servers.insert(
        id.into(),
        CatalogServer {
            name: id.into(),
            catalog: server.address("/opds"),
            username: "ada".into(),
            home: true,
            plain_http_allowed: true,
            check_new: true,
            // Written for another address before the hand edit.
            catalog_origin: super::typed::origin_print("https://books.example.org/").unwrap(),
            ..CatalogServer::default()
        },
    );
    let mut rig = Rig::with_settings(settings);
    check_held(&rig, id);
    assert_eq!(
        rig.stored(id).as_deref(),
        Some("pw-bound-hand"),
        "not deleted unasked"
    );
    // Asking for a password asks first about the saved one; No holds it
    // back, deletes nothing and asks for nothing.
    let effects = rig
        .app
        .catalog_ask_password(id, Endpoint::Catalog, Some(then_said));
    rig.app.adopt(&effects, true);
    assert!(rig.any("Keep the saved password? y or n"), "{}", rig.all());
    rig.confirm(Confirm::No);
    assert_ne!(rig.app.prompt_purpose, PromptPurpose::CatalogPassword);
    assert!(rig.any("Held back: nothing goes to"), "{}", rig.all());
    assert_eq!(rig.stored(id).as_deref(), Some("pw-bound-hand"));
    check_held(&rig, id);
}

#[test]
fn a_server_with_no_saved_password_is_accepted_without_a_question() {
    let server = StandIn::start(open_catalog);
    let mut settings = textweaver_store::Settings::default();
    settings.catalogs.servers.insert(
        "bound-quiet".into(),
        CatalogServer {
            name: "Bound quiet".into(),
            catalog: server.address("/opds"),
            home: true,
            ..CatalogServer::default()
        },
    );
    let mut rig = Rig::with_settings(settings);
    assert!(!rig.app.settings.catalogs.servers["bound-quiet"].home);
    let effects = rig
        .app
        .catalog_accept_address("bound-quiet", Endpoint::Catalog, Some(then_said));
    rig.app.adopt(&effects, true);
    assert!(rig.any("then bound-quiet Catalog"), "{}", rig.all());
    assert!(!rig.app.catalog_question_pending());
    assert!(
        rig.app
            .catalog_server_config("bound-quiet", Endpoint::Catalog)
            .is_ok()
    );
}

// ----- No inherited secrets (Must fix 2) ------------------------------------

#[test]
fn a_new_server_never_gets_a_stale_secret_under_its_id() {
    let server = StandIn::start(signed_catalog);
    // A password left under the id a new "Stale shelf" would get, and a
    // session secret under the next.
    let p = credentials::Password::new("pw-stale").unwrap();
    credentials::store_catalog_secret(&credential_accounts("stale-shelf")[0], &p).unwrap();
    let mut rig = Rig::new();
    rig.app
        .catalog_servers
        .session
        .insert(credential_accounts("stale-shelf-2")[2].clone(), p.clone());
    rig.action(ActionId::CatalogAdd);
    rig.fill("Name", "Stale shelf");
    rig.fill("Catalog address", &server.address("/opds"));
    rig.fill("User name", "ada");
    rig.save();
    // No password held: the test fails for want of one; saved anyway.
    assert!(
        rig.any("Save Stale shelf without a working test? y or n"),
        "{}",
        rig.all()
    );
    rig.confirm(Confirm::Yes);
    let servers = rig.servers();
    assert_eq!(
        servers[0].0, "stale-shelf-3",
        "no id with anything under it"
    );
    assert!(
        !server
            .heads()
            .iter()
            .any(|h| h.to_ascii_lowercase().contains("authorization")),
        "no stale password was sent"
    );
    assert_eq!(rig.password("stale-shelf-3"), None);
    assert_eq!(rig.stored("stale-shelf").as_deref(), Some("pw-stale"));
}

#[test]
fn a_failed_forget_keeps_its_id_and_a_failed_clear_stops_the_add() {
    let server = StandIn::start(open_catalog);
    let mut rig = Rig::new();
    rig.saved("locked-shelf", &server.address("/opds"), "pw-locked");
    let account = credential_accounts("locked-shelf")[0].clone();
    textweaver_components::fake::refuse_credential_account(&account, true);
    rig.action(ActionId::CatalogForget);
    rig.confirm(Confirm::Yes);
    assert!(rig.any("Forgot locked-shelf."), "{}", rig.all());
    assert!(
        rig.any("Not all removed: the credential store kept a secret of locked-shelf."),
        "{}",
        rig.all()
    );
    textweaver_components::fake::refuse_credential_account(&account, false);
    // Added again: another id, so the old password is never used.
    rig.action(ActionId::CatalogAdd);
    rig.fill("Name", "locked-shelf");
    rig.fill("Catalog address", &server.address("/opds"));
    rig.save();
    assert!(rig.any("Saved locked-shelf."), "{}", rig.all());
    assert_eq!(rig.servers()[0].0, "locked-shelf-2");
    assert_eq!(rig.password("locked-shelf-2"), None);
    // A store that refuses to clear a free id stops the add, in words.
    let refused = credential_accounts("refused-add")[3].clone();
    textweaver_components::fake::refuse_credential_account(&refused, true);
    rig.action(ActionId::CatalogAdd);
    rig.fill("Name", "Refused add");
    rig.fill("Catalog address", &server.address("/opds"));
    rig.key(PromptKey::Enter);
    textweaver_components::fake::refuse_credential_account(&refused, false);
    assert!(
        rig.any("Not added: an old secret under the name Refused add could not be removed."),
        "{}",
        rig.all()
    );
    assert!(!rig.app.catalog_testing(), "nothing was contacted");
    assert_eq!(rig.servers().len(), 1);
    rig.key(PromptKey::Escape);
}

#[test]
fn a_server_forgotten_with_its_own_folder_retires_its_id() {
    let mut rig = Rig::new();
    let own = rig._tmp.path().join("shelves").display().to_string();
    let _ = rig.app.update_settings(|s| {
        s.catalogs.servers.insert(
            "own-folder".into(),
            CatalogServer {
                name: "Own folder".into(),
                catalog: "https://books.example.org/opds".into(),
                folder: own,
                ..CatalogServer::default()
            },
        );
    });
    rig.action(ActionId::CatalogForget);
    rig.confirm(Confirm::Yes);
    assert!(rig.servers().is_empty());
    assert_eq!(rig.app.catalog_new_id("Own folder"), "own-folder-2");
}

// ----- Should fix ------------------------------------------------------------

#[test]
fn sign_out_holds_the_saved_password_and_a_refused_one_is_never_kept() {
    let server = StandIn::start(open_catalog);
    let mut rig = Rig::new();
    let id = "held-shelf";
    rig.saved(id, &server.address("/opds"), "pw-held");
    rig.action(ActionId::CatalogSignOut);
    assert!(
        rig.any(
            "Signed out of held-shelf. Its saved password is not used again until textweaver closes"
        ),
        "{}",
        rig.all()
    );
    assert_eq!(rig.password(id), None);
    assert_eq!(rig.stored(id).as_deref(), Some("pw-held"), "still saved");
    let type_password = |rig: &mut Rig, text: &str| {
        let effects = rig.app.catalog_ask_password(id, Endpoint::Catalog, None);
        rig.app.adopt(&effects, true);
        assert_eq!(rig.app.prompt_purpose, PromptPurpose::CatalogPassword);
        for c in text.chars() {
            rig.key(PromptKey::Char(c));
        }
        rig.key(PromptKey::Enter);
    };
    type_password(&mut rig, "pw-wrong");
    assert_eq!(rig.password(id).as_deref(), Some("pw-wrong"));
    assert_eq!(
        rig.stored(id).as_deref(),
        Some("pw-held"),
        "kept only once proven"
    );
    rig.app.catalog_password_refused(id, Endpoint::Catalog);
    assert_eq!(rig.password(id), None);
    assert_eq!(
        rig.stored(id).as_deref(),
        Some("pw-held"),
        "a refused one is never kept"
    );
    type_password(&mut rig, "pw-right");
    rig.app.catalog_mark_signed_in(id, Endpoint::Catalog);
    assert_eq!(
        rig.stored(id).as_deref(),
        Some("pw-right"),
        "proven, then kept"
    );
}

#[test]
fn a_new_sync_address_asks_about_the_password_it_would_be_sent() {
    let first = StandIn::start(signed_catalog);
    let second = StandIn::start(signed_catalog);
    let mut rig = Rig::new();
    let id = "sync-moved";
    rig.saved(id, &first.address("/opds"), "pw-sync-moved");
    let sync = first.address("/sync");
    let _ = rig.app.update_settings(|s| {
        s.catalogs.servers.get_mut(id).unwrap().sync = sync;
    });
    rig.app.catalog_write_print(id, Endpoint::Sync);
    rig.action(ActionId::CatalogEdit);
    rig.fill("Position sync address", &second.address("/sync/"));
    rig.key(PromptKey::Enter);
    assert!(
        rig.any(
            "Use the saved password for sync? y or n. The sync address of sync-moved is now at 127.0.0.1; Yes sends it a key made from the catalog password."
        ),
        "{}",
        rig.all()
    );
    rig.confirm(Confirm::No);
    assert!(rig.any("Sync asks for its own password"), "{}", rig.all());
    if rig.app.catalog_question_pending() {
        rig.confirm(Confirm::Yes);
    }
    assert!(
        !second
            .heads()
            .iter()
            .any(|h| h.to_ascii_lowercase().contains("x-auth-key")),
        "no key made from the catalog's password went to the new sync address"
    );
    let saved = &rig.servers()[0].1;
    assert!(!saved.sync_same_login);
    assert_eq!(saved.sync_username, "ada");
    assert_eq!(
        rig.stored(id).as_deref(),
        Some("pw-sync-moved"),
        "the catalog's stays"
    );
}

#[test]
fn a_new_address_turns_off_what_was_set_for_the_old_one_and_says_so() {
    let first = StandIn::start(open_catalog);
    let second = StandIn::start(open_catalog);
    let ca = tempfile::NamedTempFile::new().unwrap();
    let mut rig = Rig::new();
    let _ = rig.app.update_settings(|s| {
        s.catalogs.servers.insert(
            "moved-off".into(),
            CatalogServer {
                name: "Moved off".into(),
                catalog: first.address("/opds"),
                check_new: true,
                ca_file: ca.path().to_string_lossy().into_owned(),
                ..CatalogServer::default()
            },
        );
    });
    rig.app.catalog_write_print("moved-off", Endpoint::Catalog);
    // The quiet check's yes, as the form keeps it (crate::catalog_check).
    rig.app.catalog_check_saved("moved-off", true);
    rig.action(ActionId::CatalogEdit);
    rig.fill("Catalog address", &second.address("/opds"));
    rig.save();
    assert!(
        rig.any("Turned off for the new address: Check quietly for new books, Certificate file."),
        "{}",
        rig.all()
    );
    assert!(rig.any("Saved Moved off."), "{}", rig.all());
    let saved = &rig.servers()[0].1;
    assert!(!saved.check_new && saved.ca_file.is_empty());
}

#[test]
fn a_typed_key_is_never_said_and_the_last_key_like_part_is_the_key() {
    let mut rig = Rig::new();
    rig.action(ActionId::CatalogAdd);
    rig.fill(
        "Catalog address",
        "https://books.example.org/api/opds/k3y-0f-the-reader-77",
    );
    rig.tab();
    rig.go_to_field("Catalog address");
    assert!(
        rig.any("Catalog address: books.example.org, holds a key"),
        "{}",
        rig.all()
    );
    assert!(!rig.all().contains("k3y-0f-the-reader-77"), "never said");
    rig.key(PromptKey::Escape);
    let typed = super::typed::read_typed(
        "https://books.example.org/opds/LIB0123456789abcdefXY/k3y0f1234567890abcdEF",
        false,
    )
    .unwrap()
    .unwrap();
    assert!(typed.secret);
    assert_eq!(typed.key_segment, 3);
    let long = format!("https://books.example.org/{}", "a".repeat(1100));
    assert_eq!(
        super::typed::read_typed(&long, false).err(),
        Some(super::typed::TypedProblem::TooLong)
    );
}

#[test]
fn the_epoch_changes_on_every_change_of_a_server() {
    let server = StandIn::start(open_catalog);
    let mut rig = Rig::new();
    let id = "epoch-shelf";
    rig.saved(id, &server.address("/opds"), "pw-epoch");
    let mut last = rig.app.catalog_server_epoch(id);
    let mut moved = |rig: &mut Rig, what: &str| {
        let now = rig.app.catalog_server_epoch(id);
        assert!(now > last, "{what}");
        last = now;
    };
    rig.app
        .catalog_save_answer(id, Endpoint::Catalog, super::Answer::Home);
    moved(&mut rig, "a consent given");
    // Taken back in the form: More settings, then the switch off.
    rig.action(ActionId::CatalogEdit);
    rig.go_to_field("More settings");
    rig.key(PromptKey::Up);
    rig.go_to_field("Sign in without encryption, catalog");
    rig.key(PromptKey::Down);
    assert_eq!(rig.field().1, "off");
    rig.save();
    assert!(rig.any("Saved epoch-shelf."), "{}", rig.all());
    assert!(!rig.servers()[0].1.plain_http_allowed);
    moved(&mut rig, "a consent taken back, an edit");
    rig.action(ActionId::CatalogSignOut);
    moved(&mut rig, "Sign out");
    rig.action(ActionId::CatalogForgetPassword);
    moved(&mut rig, "Forget a saved password");
    let other = StandIn::start(open_catalog);
    let address = other.address("/opds");
    let _ = rig.app.update_settings(|s| {
        s.catalogs.servers.get_mut(id).unwrap().catalog = address;
    });
    rig.app.catalog_check_origins();
    moved(&mut rig, "an address that no longer matches");
    rig.app.catalog_password_refused(id, Endpoint::Catalog);
    moved(&mut rig, "a refused password");
}

/// Types `text` at the password prompt for server `id`'s catalog.
fn type_password(rig: &mut Rig, id: &str, text: &str) {
    let effects = rig.app.catalog_ask_password(id, Endpoint::Catalog, None);
    rig.app.adopt(&effects, true);
    assert_eq!(rig.app.prompt_purpose, PromptPurpose::CatalogPassword);
    for c in text.chars() {
        rig.key(PromptKey::Char(c));
    }
    rig.key(PromptKey::Enter);
}

fn sync_password(rig: &Rig, id: &str) -> Option<String> {
    rig.app
        .catalog_password(id, Endpoint::Sync)
        .map(|p| p.expose().to_owned())
}

#[test]
fn a_moved_sync_address_asks_before_the_catalog_password_goes_to_it() {
    let first = StandIn::start(open_catalog);
    let second = StandIn::start(open_catalog);
    // Held for this session only (Remember off), and remembered.
    for (id, remember) in [("same-session", false), ("same-stored", true)] {
        let mut rig = Rig::new();
        rig.saved(id, &first.address("/opds"), "pw-stale-unused");
        let sync = first.address("/sync");
        let _ = rig.app.update_settings(|s| {
            let server = s.catalogs.servers.get_mut(id).unwrap();
            server.sync = sync;
            server.remember_password = remember;
            assert!(server.sync_same_login, "{id}: same sign-in");
        });
        rig.app.catalog_write_print(id, Endpoint::Sync);
        let pw = format!("pw-{id}");
        if remember {
            let p = credentials::Password::new(&pw).unwrap();
            credentials::store_catalog_secret(&credential_accounts(id)[0], &p).unwrap();
        } else {
            let _ = credentials::forget_catalog_secret(&credential_accounts(id)[0]);
            type_password(&mut rig, id, &pw);
            assert_eq!(rig.stored(id), None, "{id}: session only");
        }
        assert_eq!(sync_password(&rig, id).as_deref(), Some(pw.as_str()));
        // The sync address moves (an import, a sync, a hand edit).
        let moved = second.address("/sync");
        let _ = rig.app.update_settings(|s| {
            s.catalogs.servers.get_mut(id).unwrap().sync = moved;
        });
        rig.app.catalog_check_origins();
        assert_eq!(sync_password(&rig, id), None, "{id}: held back");
        assert!(!rig.app.settings.catalogs.servers[id].sync_same_login);
        assert_eq!(rig.password(id).as_deref(), Some(pw.as_str()), "{id}");
        let effects = rig
            .app
            .catalog_accept_address(id, Endpoint::Sync, Some(then_said));
        rig.app.adopt(&effects, true);
        let ask = format!(
            "Use the saved password for sync? y or n. The sync address of {id} moved to 127.0.0.1; \
             Yes sends it a key made from the catalog password."
        );
        assert!(rig.any(&ask), "{id}: {}", rig.all());
        if remember {
            rig.confirm(Confirm::Yes);
            assert!(rig.app.settings.catalogs.servers[id].sync_same_login);
            assert_eq!(sync_password(&rig, id).as_deref(), Some(pw.as_str()));
        } else {
            rig.confirm(Confirm::No);
            assert!(rig.any("Sync asks for its own password"), "{}", rig.all());
            assert!(!rig.app.settings.catalogs.servers[id].sync_same_login);
            assert_eq!(sync_password(&rig, id), None, "{id}: never sent there");
            assert_eq!(rig.password(id).as_deref(), Some(pw.as_str()), "kept");
        }
        assert!(rig.any(&format!("then {id} Sync")), "{}", rig.all());
        assert!(rig.app.catalog_origin_ok(id, Endpoint::Sync));
    }
}

#[test]
fn same_sign_in_is_this_computers_choice_bound_to_the_sync_address() {
    let server = StandIn::start(open_catalog);
    let catalog = server.address("/opds");
    let sync = server.address("/sync");
    let print = |a: &str| super::typed::origin_print(a).unwrap();
    let mut settings = textweaver_store::Settings::default();
    // Turned on by hand where this computer had it off.
    settings.catalogs.servers.insert(
        "same-on".into(),
        CatalogServer {
            name: "same-on".into(),
            catalog: catalog.clone(),
            username: "ada".into(),
            sync: sync.clone(),
            sync_same_login: true,
            sync_username: "kobo".into(),
            sync_home: true,
            catalog_origin: print(&catalog),
            sync_origin: print(&sync),
            ..CatalogServer::default()
        },
    );
    // Turned off by hand: nothing to hold back.
    settings.catalogs.servers.insert(
        "same-off".into(),
        CatalogServer {
            name: "same-off".into(),
            catalog: catalog.clone(),
            username: "ada".into(),
            sync: sync.clone(),
            sync_same_login: false,
            sync_home: true,
            catalog_origin: print(&catalog),
            sync_origin: print(&sync) + super::SAME_LOGIN_MARK,
            ..CatalogServer::default()
        },
    );
    let p = credentials::Password::new("pw-same-on").unwrap();
    credentials::store_catalog_secret(&credential_accounts("same-on")[0], &p).unwrap();
    let mut rig = Rig::with_settings(settings);
    let on = &rig.app.settings.catalogs.servers["same-on"];
    assert!(!on.sync_same_login && !on.sync_home, "held");
    assert_eq!(sync_password(&rig, "same-on"), None);
    let off = &rig.app.settings.catalogs.servers["same-off"];
    assert!(off.sync_home, "kept");
    assert!(rig.app.catalog_origin_ok("same-off", Endpoint::Sync));
    let effects = rig
        .app
        .catalog_accept_address("same-on", Endpoint::Sync, Some(then_said));
    rig.app.adopt(&effects, true);
    assert!(
        rig.any("Use the saved password for sync? y or n"),
        "{}",
        rig.all()
    );
    rig.confirm(Confirm::No);
    assert!(!rig.app.settings.catalogs.servers["same-on"].sync_same_login);
    assert_eq!(sync_password(&rig, "same-on"), None);
    assert_eq!(rig.stored("same-on").as_deref(), Some("pw-same-on"));
}

#[test]
fn a_table_with_no_address_of_this_computers_own_never_inherits_a_secret() {
    let server = StandIn::start(signed_catalog);
    let table = |id: &str| CatalogServer {
        name: id.into(),
        catalog: server.address("/opds"),
        username: "ada".into(),
        ..CatalogServer::default()
    };
    // Before a password is asked for.
    let id = "foreign-ask";
    let p = credentials::Password::new("pw-foreign-ask").unwrap();
    credentials::store_catalog_secret(&credential_accounts(id)[0], &p).unwrap();
    let mut settings = textweaver_store::Settings::default();
    settings.catalogs.servers.insert(id.into(), table(id));
    let mut rig = Rig::with_settings(settings);
    assert_eq!(rig.password(id), None, "held back");
    let effects = rig
        .app
        .catalog_ask_password(id, Endpoint::Catalog, Some(then_said));
    rig.app.adopt(&effects, true);
    assert!(!rig.any("Keep the saved password"), "{}", rig.all());
    assert_eq!(rig.app.prompt_purpose, PromptPurpose::CatalogPassword);
    assert_eq!(rig.stored(id), None, "cleared");
    // Opened in the form and saved.
    let id = "foreign-form";
    let p = credentials::Password::new("pw-foreign-form").unwrap();
    credentials::store_catalog_secret(&credential_accounts(id)[0], &p).unwrap();
    let mut settings = textweaver_store::Settings::default();
    settings.catalogs.servers.insert(id.into(), table(id));
    let mut rig = Rig::with_settings(settings);
    rig.action(ActionId::CatalogEdit);
    rig.save();
    assert!(!rig.any("Keep the saved password"), "{}", rig.all());
    assert_eq!(rig.stored(id), None, "cleared");
    assert!(
        !server
            .heads()
            .iter()
            .any(|h| h.to_ascii_lowercase().contains("authorization:")),
        "the stale password was never sent"
    );
}

#[test]
fn the_forms_test_honors_sign_out_and_a_refused_password() {
    let server = StandIn::start(signed_catalog);
    for (id, how) in [("form-signed-out", "sign out"), ("form-refused", "refused")] {
        let mut rig = Rig::new();
        rig.saved(id, &server.address("/opds"), "pw-held-back");
        if how == "sign out" {
            rig.action(ActionId::CatalogSignOut);
        } else {
            rig.app.catalog_password_refused(id, Endpoint::Catalog);
        }
        let before = server.heads().len();
        rig.action(ActionId::CatalogEdit);
        rig.save();
        let sent = server.heads()[before..]
            .iter()
            .any(|h| h.to_ascii_lowercase().contains("authorization:"));
        assert!(!sent, "{how}: the held-back password was sent");
        assert_eq!(rig.stored(id).as_deref(), Some("pw-held-back"), "{how}");
    }
}

// ---- The joined review's fixes ----

/// A catalog that refuses every sign-in.
fn refusing_catalog(_: &str) -> String {
    reply(
        "401 Unauthorized",
        "WWW-Authenticate: Basic realm=\"books\"\r\n",
        "",
    )
}

/// True when any request `server` saw carried a sign-in or a sync key.
fn got_a_secret(server: &StandIn) -> bool {
    server.heads().iter().any(|h| {
        let h = h.to_ascii_lowercase();
        h.contains("authorization:") || h.contains("x-auth-key:")
    })
}

/// Answers the save's remaining questions with Yes, until it is done.
fn yes_until_saved(rig: &mut Rig) {
    for _ in 0..6 {
        if !rig.app.confirmation_pending() {
            return;
        }
        rig.confirm(Confirm::Yes);
    }
    assert!(!rig.app.confirmation_pending(), "{}", rig.all());
}

#[test]
fn a_server_file_never_turns_same_sign_in_on() {
    for (n, other_host) in [(1, false), (2, true)] {
        let catalog = StandIn::start(signed_catalog);
        let other = StandIn::start(signed_catalog);
        let sync = if other_host { &other } else { &catalog };
        let mut rig = Rig::new();
        let name = format!("File shelf {n}");
        let file = rig._tmp.path().join("shelf.twcatalog");
        // A sync address and no sync user name.
        let body = format!(
            "name = \"{name}\"\ncatalog = \"{}\"\nusername = \"ada\"\nsync = \"{}\"\n",
            catalog.address("/opds"),
            sync.address("/sync")
        );
        std::fs::write(&file, body).unwrap();
        rig.action(ActionId::CatalogImport);
        rig.set(file.to_str().unwrap());
        rig.key(PromptKey::Enter);
        rig.go_to_field("Sync uses the same sign-in");
        assert_eq!(rig.field().1, "off", "{name}");
        rig.go_to_field("Sync user name");
        assert_eq!(rig.field().1, "ada", "{name}");
        rig.fill("Password", &format!("pw-file-{n}"));
        rig.save();
        yes_until_saved(&mut rig);
        assert!(!rig.any("Send the catalog password to sync too"), "{name}");
        let saved = &rig.servers()[0].1;
        assert!(!saved.sync_same_login, "{name}");
        // The catalog got the password; sync got nothing of it.
        if other_host {
            assert!(!got_a_secret(&other), "{name}: {:?}", other.heads());
        } else {
            let to_sync = catalog
                .heads()
                .iter()
                .any(|h| h.to_ascii_lowercase().contains("x-auth-key:"));
            assert!(!to_sync, "{name}");
        }
    }
}

#[test]
fn same_sign_in_for_another_sync_host_asks_and_no_sends_nothing_there() {
    for (n, yes) in [(1, false), (2, true)] {
        let catalog = StandIn::start(signed_catalog);
        let sync = StandIn::start(signed_catalog);
        let mut rig = Rig::new();
        rig.action(ActionId::CatalogAdd);
        rig.fill("Name", &format!("Two hosts {n}"));
        rig.fill("Catalog address", &catalog.address("/opds"));
        rig.fill("User name", "ada");
        rig.fill("Password", &format!("pw-two-hosts-{n}"));
        rig.fill("Position sync address", &sync.address("/sync"));
        rig.go_to_field("Sync uses the same sign-in");
        assert_eq!(rig.field().1, "on");
        rig.key(PromptKey::Enter);
        let ask = "Send the catalog password to sync too? y or n. \
                   Position sync at 127.0.0.1 gets a key made from it.";
        assert!(rig.any(ask), "{}", rig.all());
        assert!(
            !got_a_secret(&catalog) && !got_a_secret(&sync),
            "nothing before"
        );
        rig.confirm(if yes { Confirm::Yes } else { Confirm::No });
        yes_until_saved(&mut rig);
        let saved = &rig.servers()[0].1;
        assert_eq!(saved.sync_same_login, yes);
        assert_eq!(got_a_secret(&sync), yes, "{:?}", sync.heads());
        if !yes {
            assert!(rig.any("Sync asks for its own password"), "{}", rig.all());
            assert_eq!(saved.sync_username, "ada");
        }
        // Asked once: an edit with nothing changed asks nothing again.
        if yes {
            let before = rig.texts().len();
            rig.action(ActionId::CatalogEdit);
            rig.save();
            yes_until_saved(&mut rig);
            let again = rig.texts()[before..]
                .iter()
                .any(|t| t.contains("Send the catalog password to sync too"));
            assert!(!again, "{}", rig.all());
        }
    }
}

#[test]
fn save_anyway_never_keeps_a_password_the_server_refused() {
    let server = StandIn::start(refusing_catalog);
    let mut rig = Rig::new();
    rig.action(ActionId::CatalogAdd);
    rig.fill("Name", "Refused shelf");
    rig.fill("Catalog address", &server.address("/opds"));
    rig.fill("User name", "ada");
    rig.fill("Password", "pw-refused-typed");
    rig.save();
    yes_until_saved(&mut rig);
    assert!(
        rig.any("Saved Refused shelf without its password: the server refused it."),
        "{}",
        rig.all()
    );
    let id = rig.servers()[0].0.clone();
    assert_eq!(rig.stored(&id), None);
    assert_eq!(rig.password(&id), None);
}

#[test]
fn same_sign_in_lost_ends_with_a_save_of_the_sync_address_and_with_forget() {
    let server = StandIn::start(open_catalog);
    let mut rig = Rig::new();
    let id = "lost-mark";
    rig.saved(id, &server.address("/opds"), "pw-lost-mark");
    rig.app
        .catalog_servers
        .same_login_lost
        .insert(id.to_owned());
    // The reader's save binds the sync address as it is now.
    rig.app.catalog_write_print(id, Endpoint::Sync);
    assert!(!rig.app.catalog_servers.same_login_lost.contains(id));
    rig.app
        .catalog_servers
        .same_login_lost
        .insert(id.to_owned());
    rig.action(ActionId::CatalogForget);
    rig.confirm(Confirm::Yes);
    assert!(rig.app.catalog_server(id).is_none());
    assert!(!rig.app.catalog_servers.same_login_lost.contains(id));
}

#[test]
fn a_kept_address_the_store_cannot_read_stops_the_save_and_sends_nothing() {
    use textweaver_components::fake::hide_credential_account;
    let server = StandIn::start(signed_catalog);
    let mut rig = Rig::new();
    rig.action(ActionId::CatalogAdd);
    rig.fill("Name", "Hidden shelf");
    rig.fill(
        "Catalog address",
        &server.address("/api/opds/h1dd3n-k3y-0f-reader"),
    );
    rig.fill("User name", "ada");
    rig.fill("Password", "pw-hidden-shelf");
    rig.fill("Position sync address", &server.address("/sync/"));
    rig.save();
    yes_until_saved(&mut rig);
    let id = rig.servers()[0].0.clone();
    assert!(rig.servers()[0].1.address_is_secret, "{}", rig.all());
    let asked = server.heads().len();
    // The store is locked: the kept address cannot be read.
    let address = credential_accounts(&id)[1].clone();
    hide_credential_account(&address, true);
    rig.action(ActionId::CatalogEdit);
    rig.key(PromptKey::Enter);
    let said = rig.any(
        "Not saved: the kept address of Hidden shelf could not be read from the credential store.",
    );
    hide_credential_account(&address, false);
    assert!(said, "{}", rig.all());
    assert!(!rig.app.confirmation_pending(), "no question skipped past");
    assert_eq!(server.heads().len(), asked, "nothing was sent");
}

#[test]
fn a_moved_address_whose_password_cannot_be_read_stops_or_forgets_it() {
    use textweaver_components::fake::{hide_credential_account, refuse_credential_account};
    let first = StandIn::start(signed_catalog);
    let second = StandIn::start(signed_catalog);
    let mut rig = Rig::new();
    let id = "unread-moved";
    rig.saved(id, &first.address("/opds"), "pw-unread-moved");
    let account = credential_accounts(id)[0].clone();
    // Locked: neither read nor changed.
    hide_credential_account(&account, true);
    refuse_credential_account(&account, true);
    rig.action(ActionId::CatalogEdit);
    rig.fill("Catalog address", &second.address("/opds"));
    rig.key(PromptKey::Enter);
    let stopped = rig.any("Stopped: the credential store did not answer for unread-moved.");
    let address = rig.servers()[0].1.catalog.clone();
    refuse_credential_account(&account, false);
    assert!(stopped, "{}", rig.all());
    assert_eq!(address, first.address("/opds"), "not saved");
    assert!(!got_a_secret(&second), "nothing went to the new host");
    // It answers removals again, still not reads: what is kept is
    // removed before the new address is saved.
    rig.save();
    yes_until_saved(&mut rig);
    hide_credential_account(&account, false);
    assert!(rig.any("Saved unread-moved."), "{}", rig.all());
    assert_eq!(rig.stored(id), None, "the old password never follows");
    assert!(!got_a_secret(&second));
}

/// A catalog that accepts its sign-in, and a sync server that refuses.
fn sync_refusing(head: &str) -> String {
    if head
        .to_ascii_lowercase()
        .starts_with("get /sync/users/auth")
    {
        return reply("401 Unauthorized", "", "{}");
    }
    signed_catalog(head)
}

#[test]
fn sync_refusing_the_shared_password_keeps_it_for_the_catalog() {
    let server = StandIn::start(sync_refusing);
    let mut rig = Rig::new();
    rig.action(ActionId::CatalogAdd);
    rig.fill("Name", "Half shelf");
    rig.fill("Catalog address", &server.address("/opds"));
    rig.fill("User name", "ada");
    rig.fill("Password", "pw-half-shelf");
    rig.fill("Position sync address", &server.address("/sync/"));
    rig.save();
    yes_until_saved(&mut rig);
    assert!(
        rig.any("Sync refused the password: Half shelf. The catalog accepted it, and keeps it."),
        "{}",
        rig.all()
    );
    assert!(!rig.any("without its password"), "{}", rig.all());
    let (id, saved) = rig.servers()[0].clone();
    assert!(!saved.sync_same_login, "sync asks for its own");
    assert_eq!(saved.sync_username, "ada");
    assert_eq!(rig.password(&id), Some("pw-half-shelf".to_owned()));
    assert_eq!(sync_password(&rig, &id), None);
}
