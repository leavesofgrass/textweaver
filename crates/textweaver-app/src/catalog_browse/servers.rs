//! What browsing needs from the saved servers ([`SavedServers`]): a
//! server's secret parts, its password, and the answers the reader gave
//! for it. Lane 3b's saved-server module implements it over the system
//! credential store; until then, and in tests, [`SessionServers`] holds
//! what it is told in memory, for this session only.
//!
//! Browsing reads every other field from the server's entry in the
//! settings (`[catalogs.servers.<id>]`), and never writes one: an answer
//! that is saved goes through [`SavedServers::answered`].
//!
//! An open server is checked against what this trait answers before
//! every request: when the epoch, an answer, the address or whether a
//! password is held differs from what the server was opened with, its
//! client, its pages and its sign-in are dropped and it is opened again.
//! Lane 3b also calls `App::catalog_server_changed` after every change it
//! makes, and `App::catalog_server_forgotten` when a server is forgotten.

use std::collections::BTreeMap;

use textweaver_store::CatalogServer;

use crate::catalog_http::Secret;

/// An answer the reader gave for one server's catalog address, which the
/// saved servers keep as they see fit. Every answer belongs to the
/// catalog address the entry holds when it is given (`entry.catalog`, or
/// the secret address in the credential store) and is void once that
/// address changes. None of them covers the position sync address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Yes to "Is this server on your own network?": the server's own
    /// requests may reach its private address from now on (the client's
    /// `home`). Never the answer to a link's question.
    Home,
    /// Yes to signing in to the catalog address over plain HTTP
    /// (`plain_http_allowed`); never the sync address's answer.
    PlainHttpCatalog,
    /// The server signed in with Digest (`Client::digest_used`), to be
    /// given back as `ServerConfig::digest_used`.
    DigestUsed,
}

/// What the browser needs from the saved servers.
///
/// Every method takes the server's id and its entry as the settings hold
/// it. None of them may block on the network; each may be asked again at
/// any time (browsing asks before every request) and must answer the
/// same until the reader changes something.
pub trait SavedServers: Send {
    /// The catalog's address: the entry's own when it is plain, the one
    /// in the credential store when `address_is_secret` is on. `None`:
    /// none known (browsing says so, and fetches nothing).
    fn catalog_address(&self, id: &str, entry: &CatalogServer) -> Option<Secret>;

    /// The part of a secret address that is its key, as written, when
    /// known (`ServerConfig::key`). `None`: not known, and the client
    /// then treats every long enough part as a key.
    fn key(&self, id: &str, entry: &CatalogServer) -> Option<Secret>;

    /// The reader said yes to "Is this server on your own network?" for
    /// its catalog address as it is now. Never read from a file a server
    /// or an import gave; false once the address changes.
    fn home(&self, id: &str, entry: &CatalogServer) -> bool;

    /// The server signed in with Digest before, at its catalog address as
    /// it is now (`ServerConfig::digest_used`).
    fn digest_used(&self, id: &str, entry: &CatalogServer) -> bool;

    /// The reader said yes to signing in over plain HTTP to its catalog
    /// address as it is now (saved, or for this session); never the sync
    /// address's answer.
    fn plain_http_allowed(&self, id: &str, entry: &CatalogServer) -> bool;

    /// The password to try, when one is held (saved, or proven earlier in
    /// this session). `None`: ask the reader.
    fn password(&self, id: &str, entry: &CatalogServer) -> Option<Secret>;

    /// The server accepted `password`, which the reader typed: hold it
    /// for the session, and remember it as the entry's
    /// `remember_password` says. Never called for a password the server
    /// has not accepted; a refused one never reaches this trait.
    fn hold_password(&mut self, id: &str, entry: &CatalogServer, password: Secret);

    /// The server refused the password [`password`](Self::password) gave:
    /// drop the one held for the session, so the next try asks the
    /// reader. A saved one stays until the reader forgets it.
    fn refused(&mut self, id: &str, entry: &CatalogServer);

    /// The reader answered, or the client learned, `answer` for the
    /// server's catalog address as it is now.
    fn answered(&mut self, id: &str, entry: &CatalogServer, answer: Answer);

    /// A number that changes whenever something about the server changes
    /// outside browsing: an edit, an answer taken back, Sign out, Forget
    /// a saved password. An open server whose epoch differs is dropped,
    /// with its client, its pages and its sign-in, before its next
    /// request.
    fn epoch(&self, id: &str, entry: &CatalogServer) -> u64;
}

/// The saved servers as browsing sees them before lane 3b's module: the
/// plain address from the settings, no secret address and no key, and
/// passwords and answers held in memory until textweaver closes. Nothing
/// is written anywhere, and the system credential store is never touched.
#[derive(Debug, Default)]
pub struct SessionServers {
    passwords: BTreeMap<String, (String, Secret)>,
    home: BTreeMap<String, String>,
    plain_http: BTreeMap<String, String>,
    digest: BTreeMap<String, String>,
}

impl SavedServers for SessionServers {
    fn catalog_address(&self, _id: &str, entry: &CatalogServer) -> Option<Secret> {
        let text = entry.catalog.trim();
        (!entry.address_is_secret && !text.is_empty()).then(|| Secret::new(text))
    }

    fn key(&self, _id: &str, _entry: &CatalogServer) -> Option<Secret> {
        None
    }

    fn home(&self, id: &str, entry: &CatalogServer) -> bool {
        // A yes holds only for the address it was given for.
        self.home.get(id).is_some_and(|a| *a == entry.catalog)
    }

    fn digest_used(&self, id: &str, entry: &CatalogServer) -> bool {
        self.digest.get(id).is_some_and(|a| *a == entry.catalog)
    }

    fn plain_http_allowed(&self, id: &str, entry: &CatalogServer) -> bool {
        entry.plain_http_allowed || self.plain_http.get(id).is_some_and(|a| *a == entry.catalog)
    }

    fn password(&self, id: &str, entry: &CatalogServer) -> Option<Secret> {
        // Held for the address and user name it was proven with.
        let key = format!("{}\n{}", entry.catalog, entry.username);
        self.passwords
            .get(id)
            .filter(|(k, _)| *k == key)
            .map(|(_, p)| p.clone())
    }

    fn hold_password(&mut self, id: &str, entry: &CatalogServer, password: Secret) {
        let key = format!("{}\n{}", entry.catalog, entry.username);
        self.passwords.insert(id.to_owned(), (key, password));
    }

    fn refused(&mut self, id: &str, _entry: &CatalogServer) {
        self.passwords.remove(id);
    }

    fn answered(&mut self, id: &str, entry: &CatalogServer, answer: Answer) {
        let map = match answer {
            Answer::Home => &mut self.home,
            Answer::PlainHttpCatalog => &mut self.plain_http,
            Answer::DigestUsed => &mut self.digest,
        };
        map.insert(id.to_owned(), entry.catalog.clone());
    }

    fn epoch(&self, _id: &str, _entry: &CatalogServer) -> u64 {
        // Nothing outside browsing changes a session-only server.
        0
    }
}

/// What [`TestServers`] holds, which a test reads and changes while the
/// app owns the servers: as lane 3b's module would, from its dialogs.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct TestState {
    /// The answers and passwords, as [`SessionServers`] keeps them.
    pub session: SessionServers,
    /// Secret addresses by server id.
    pub secret: BTreeMap<String, String>,
    /// The epoch, the same for every server.
    pub epoch: u64,
    /// Every password given to `hold_password`, as typed.
    pub held: Vec<String>,
    /// How many times `refused` was called.
    pub refused: usize,
}

/// Saved servers whose state a test shares ([`TestState`]).
#[cfg(test)]
#[derive(Clone, Debug, Default)]
pub struct TestServers(pub std::sync::Arc<std::sync::Mutex<TestState>>);

#[cfg(test)]
impl TestServers {
    pub fn state(&self) -> std::sync::MutexGuard<'_, TestState> {
        self.0.lock().unwrap()
    }
}

#[cfg(test)]
impl SavedServers for TestServers {
    fn catalog_address(&self, id: &str, entry: &CatalogServer) -> Option<Secret> {
        let s = self.state();
        match s.secret.get(id) {
            Some(a) if entry.address_is_secret => Some(Secret::new(a.as_str())),
            _ => s.session.catalog_address(id, entry),
        }
    }
    fn key(&self, id: &str, entry: &CatalogServer) -> Option<Secret> {
        self.state().session.key(id, entry)
    }
    fn home(&self, id: &str, entry: &CatalogServer) -> bool {
        self.state().session.home(id, entry)
    }
    fn digest_used(&self, id: &str, entry: &CatalogServer) -> bool {
        self.state().session.digest_used(id, entry)
    }
    fn plain_http_allowed(&self, id: &str, entry: &CatalogServer) -> bool {
        self.state().session.plain_http_allowed(id, entry)
    }
    fn password(&self, id: &str, entry: &CatalogServer) -> Option<Secret> {
        self.state().session.password(id, entry)
    }
    fn hold_password(&mut self, id: &str, entry: &CatalogServer, password: Secret) {
        let mut s = self.state();
        s.held.push(password.expose().to_owned());
        s.session.hold_password(id, entry, password);
    }
    fn refused(&mut self, id: &str, entry: &CatalogServer) {
        let mut s = self.state();
        s.refused += 1;
        s.session.refused(id, entry);
    }
    fn answered(&mut self, id: &str, entry: &CatalogServer, answer: Answer) {
        self.state().session.answered(id, entry, answer);
    }
    fn epoch(&self, _id: &str, _entry: &CatalogServer) -> u64 {
        self.state().epoch
    }
}

#[cfg(test)]
impl SessionServers {
    /// Takes back every answer and password for `id`, as Sign out and an
    /// answer taken back in lane 3b's dialogs would.
    pub fn take_back(&mut self, id: &str) {
        self.passwords.remove(id);
        self.home.remove(id);
        self.plain_http.remove(id);
        self.digest.remove(id);
    }
}
