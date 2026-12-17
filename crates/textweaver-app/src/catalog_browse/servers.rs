//! What browsing needs from the saved servers ([`SavedServers`]): a
//! server's secret parts, its password, and the answers the reader gave
//! for it. Lane 3b's saved-server module implements it over the system
//! credential store; until then, and in tests, [`SessionServers`] holds
//! what it is told in memory, for this session only.
//!
//! Browsing reads every other field from the server's entry in the
//! settings (`[catalogs.servers.<id>]`), and never writes one: an answer
//! that is saved goes through [`SavedServers::answered`].

use std::collections::BTreeMap;

use textweaver_store::CatalogServer;

use crate::catalog_http::Secret;

/// An answer the reader gave for one server, which the saved servers
/// keep as they see fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Yes to "Is this server on your own network?": the server's own
    /// requests may reach its private address from now on (the client's
    /// `home`). Never the answer to a link's question.
    Home,
    /// Yes to signing in over plain HTTP (`plain_http_allowed`).
    PlainHttp,
    /// The server signed in with Digest (`Client::digest_used`), to be
    /// given back as `ServerConfig::digest_used`.
    DigestUsed,
}

/// What the browser needs from the saved servers.
///
/// Every method takes the server's id and its entry as the settings hold
/// it. None of them may block on the network; each may be asked again at
/// any time and must answer the same until the reader changes something.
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
    /// it before. Never read from a file a server or an import gave;
    /// cleared when the address changes.
    fn home(&self, id: &str, entry: &CatalogServer) -> bool;

    /// The server signed in with Digest before (`ServerConfig::digest_used`).
    fn digest_used(&self, id: &str, entry: &CatalogServer) -> bool;

    /// The reader said yes to signing in over plain HTTP for it
    /// (`plain_http_allowed`, saved or for this session).
    fn plain_http_allowed(&self, id: &str, entry: &CatalogServer) -> bool;

    /// The password to try, when one is held (saved, or typed earlier in
    /// this session). `None`: ask the reader.
    fn password(&self, id: &str, entry: &CatalogServer) -> Option<Secret>;

    /// The reader typed `password` for the server: hold it for the
    /// session, and keep it as the entry's `remember_password` says.
    fn hold_password(&mut self, id: &str, entry: &CatalogServer, password: Secret);

    /// The server refused the password: drop the one held for the
    /// session, so the next try asks the reader. A saved one stays until
    /// the reader forgets it.
    fn refused(&mut self, id: &str, entry: &CatalogServer);

    /// The reader answered, or the client learned, `answer` for the
    /// server.
    fn answered(&mut self, id: &str, entry: &CatalogServer, answer: Answer);
}

/// The saved servers as browsing sees them before lane 3b's module: the
/// plain address from the settings, no secret address and no key, and
/// passwords and answers held in memory until textweaver closes. Nothing
/// is written anywhere, and the system credential store is never touched.
#[derive(Debug, Default)]
pub struct SessionServers {
    passwords: BTreeMap<String, Secret>,
    home: BTreeMap<String, String>,
    plain_http: BTreeMap<String, String>,
    digest: BTreeMap<String, String>,
}

impl SessionServers {
    /// A secret address for `id`, as lane 3b's credential store would
    /// give it: for tests of a secret address.
    #[cfg(test)]
    pub fn with_secret_address(self, id: &str, address: &str) -> SecretAddressServers {
        SecretAddressServers {
            inner: self,
            id: id.to_owned(),
            address: Secret::new(address),
        }
    }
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

    fn password(&self, id: &str, _entry: &CatalogServer) -> Option<Secret> {
        self.passwords.get(id).cloned()
    }

    fn hold_password(&mut self, id: &str, _entry: &CatalogServer, password: Secret) {
        self.passwords.insert(id.to_owned(), password);
    }

    fn refused(&mut self, id: &str, _entry: &CatalogServer) {
        self.passwords.remove(id);
    }

    fn answered(&mut self, id: &str, entry: &CatalogServer, answer: Answer) {
        let map = match answer {
            Answer::Home => &mut self.home,
            Answer::PlainHttp => &mut self.plain_http,
            Answer::DigestUsed => &mut self.digest,
        };
        map.insert(id.to_owned(), entry.catalog.clone());
    }
}

/// [`SessionServers`] with one server's address kept secret, for tests.
#[cfg(test)]
pub struct SecretAddressServers {
    inner: SessionServers,
    id: String,
    address: Secret,
}

#[cfg(test)]
impl SavedServers for SecretAddressServers {
    fn catalog_address(&self, id: &str, entry: &CatalogServer) -> Option<Secret> {
        if id == self.id {
            return Some(self.address.clone());
        }
        self.inner.catalog_address(id, entry)
    }
    fn key(&self, id: &str, entry: &CatalogServer) -> Option<Secret> {
        self.inner.key(id, entry)
    }
    fn home(&self, id: &str, entry: &CatalogServer) -> bool {
        self.inner.home(id, entry)
    }
    fn digest_used(&self, id: &str, entry: &CatalogServer) -> bool {
        self.inner.digest_used(id, entry)
    }
    fn plain_http_allowed(&self, id: &str, entry: &CatalogServer) -> bool {
        self.inner.plain_http_allowed(id, entry)
    }
    fn password(&self, id: &str, entry: &CatalogServer) -> Option<Secret> {
        self.inner.password(id, entry)
    }
    fn hold_password(&mut self, id: &str, entry: &CatalogServer, password: Secret) {
        self.inner.hold_password(id, entry, password);
    }
    fn refused(&mut self, id: &str, entry: &CatalogServer) {
        self.inner.refused(id, entry);
    }
    fn answered(&mut self, id: &str, entry: &CatalogServer, answer: Answer) {
        self.inner.answered(id, entry, answer);
    }
}
