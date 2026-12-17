//! What browsing takes from the saved servers (crate::catalog_servers),
//! which are the one source of truth for them: a server's address (a
//! secret one from the credential store, with where its key sits), its
//! password, the reader's answers, Digest learned, and the epoch that
//! changes whenever any of them does.
//!
//! Browsing keeps no copy of a secret beyond the request it builds: a
//! client is built from [`App::catalog_server_config`] and shares the
//! server's one gate ([`App::catalog_gate`]). An open server is checked
//! against what the saved servers answer now before every request; when
//! anything differs from what it was opened with, its client, its pages
//! and its sign-in are dropped and it is opened again.
//!
//! Back the other way, browsing tells the saved servers only what the
//! reader or the server said: a yes to the home network or plain HTTP
//! question ([`App::catalog_save_answer`]), what a client learned after
//! each page ([`App::catalog_learned`]: Digest, and a sign-in that worked,
//! which is also when a typed password is remembered), and a password the
//! server refused ([`App::catalog_password_refused`]). The password itself
//! is asked for by the saved servers ([`App::catalog_ask_password`]).

use crate::app::App;
use crate::catalog_http::ServerConfig;
use crate::catalog_servers::Endpoint;
use textweaver_store::CatalogServer;

use super::{Opened, place};

impl Opened {
    /// What a server is opened with: its entry's parts and the client's
    /// settings the saved servers give for it now, at their `epoch`.
    pub(super) fn of(entry: &CatalogServer, config: &ServerConfig, epoch: u64) -> Opened {
        let address = &config.address;
        // A secret address is marked by its origin only, never its key.
        let where_ = if address.is_secret() {
            let scheme = if address.is_https() { "https" } else { "http" };
            format!("{scheme}://{}:{}", address.host(), address.port())
        } else {
            entry.catalog.trim().to_owned()
        };
        Opened {
            catalog: entry.catalog.clone(),
            secret: entry.address_is_secret,
            user: entry.username.clone(),
            ca_file: entry.ca_file.clone(),
            gap_ms: entry.gap_ms,
            mark: place::mark(&where_, &entry.username),
            home: config.home,
            plain_http: config.plain_http_allowed,
            digest: config.digest_used,
            has_password: config.credentials.is_some(),
            epoch,
        }
    }
}

impl App {
    /// What server `id` would be opened with now. `None` when it cannot
    /// be: no such server, no usable address, or an address that no
    /// longer matches the one its answers were given for.
    pub(super) fn catalog_opened_now(&self, id: &str) -> Option<Opened> {
        let entry = self.catalog_server(id)?;
        let config = self.catalog_server_config(id, Endpoint::Catalog).ok()?;
        Some(Opened::of(entry, &config, self.catalog_server_epoch(id)))
    }

    /// True when server `id`'s catalog address is the one its answers and
    /// its password were given for; otherwise the reader is asked first
    /// ([`App::catalog_accept_address`]), and nothing is sent until then.
    pub(super) fn catalog_address_accepted(&self, id: &str) -> bool {
        self.catalog_origin_ok(id, Endpoint::Catalog)
    }
}
