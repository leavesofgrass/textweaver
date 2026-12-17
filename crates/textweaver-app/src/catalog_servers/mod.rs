//! Saved catalog servers (beta 7, Part A with B2 to B4, R2, R3 and R9):
//! adding, editing and forgetting them, their passwords and secret
//! addresses, the questions asked once per address, the starter list and
//! the server file.
//!
//! **What is kept where.** A server's entry in `settings.toml`
//! (`[catalogs.servers.<id>]`, Machine scope) holds its name, its
//! addresses unless one is secret, its user names, the reader's switches
//! and what the client learned ([`textweaver_store::CatalogServer`]). Its
//! secrets are only in the system credential store, in the service
//! "textweaver": `catalog:<id>` (the password), `catalog-address:<id>` (a
//! catalog address that holds a key), `catalog-sync:<id>` (a separate sync
//! password) and `catalog-sync-address:<id>` (a sync address that holds a
//! key). With "Remember the password" off, or no credential store, a
//! password is held in memory until textweaver closes, never written. No
//! secret reaches the settings file, a server file, a log line or a
//! message: messages name a server by its name, and an address only by
//! its host.
//!
//! **For the lanes that connect** (browsing, downloads, position sync):
//! [`App::catalog_server_config`] gives the client's
//! [`ServerConfig`](crate::catalog_http::ServerConfig) for a server's
//! catalog or sync address, with everything saved; [`App::catalog_gate`]
//! the one gate both clients of a server share; [`App::catalog_learned`]
//! saves what a client learned (Digest) and notes a sign-in that worked;
//! [`App::catalog_save_answer`] saves the reader's yes to the home network
//! or plain HTTP question; [`App::catalog_ask_password`] asks for a
//! password and keeps it as the reader chose; [`App::catalog_signed_in_as`]
//! is the user name a row may name ("Signed in as reader") only after a
//! sign-in worked in this session; [`App::catalog_server_epoch`] changes
//! whenever a server's settings or secrets do, so a client built before
//! is built again. [`App::catalog_forget_server_data`] is where each lane
//! adds what forgetting a server removes of its own (R9).

mod check;
mod form;
#[cfg(test)]
mod tests;
mod typed;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use textweaver_components::credentials::{self, Password};
use textweaver_lexicon::args;
use textweaver_store::catalog_settings::credential_accounts;
use textweaver_store::catalog_settings::server_file::{
    CATALOG_SERVER_FILE_EXTENSION, CATALOG_SERVER_FILE_MAX, CatalogFileError, CatalogFileNote,
    catalog_server_file_text, read_catalog_server_file,
};
use textweaver_store::{CatalogServer, catalog_server_id_ok};

use crate::app::{App, ListKind};
use crate::catalog_http::{Address, Client, Credentials, Gate, Secret, ServerConfig};
use crate::command::{Confirm, Effect, PromptPurpose};

pub(crate) use form::ServerForm;

/// One of a server's two addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Endpoint {
    /// The catalog (OPDS).
    Catalog,
    /// Position sync (KOSync).
    Sync,
}

impl Endpoint {
    /// The credential store account of this address's password. Sync with
    /// the same sign-in uses the catalog's.
    fn password_account(self, id: &str, server: &CatalogServer) -> String {
        let [catalog, _, sync, _] = credential_accounts(id);
        match self {
            Endpoint::Sync if !server.sync_same_login => sync,
            _ => catalog,
        }
    }

    /// The credential store account of this address when it holds a key.
    fn address_account(self, id: &str) -> String {
        let [_, catalog, _, sync] = credential_accounts(id);
        match self {
            Endpoint::Catalog => catalog,
            Endpoint::Sync => sync,
        }
    }
}

/// Why a server's client cannot be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConfigProblem {
    /// No saved server has this id.
    Unknown,
    /// The server has no address of this kind.
    NoAddress,
    /// Its secret address is not in the credential store (or this
    /// session): edit the server to type it again.
    SecretMissing,
    /// The saved address is not one the client may request.
    AddressBad,
}

/// What follows a password typed at [`App::catalog_ask_password`]: the
/// server's id and address, with the password now held.
pub(crate) type AfterPassword = fn(&mut App, &str, Endpoint) -> Vec<Effect>;

/// A password being asked for.
#[derive(Clone, Debug)]
pub(crate) struct PasswordAsk {
    id: String,
    end: Endpoint,
    then: Option<AfterPassword>,
}

/// What a pick list of servers is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PickFor {
    Edit,
    Forget,
    Export,
    ForgetPassword,
    SignOut,
}

/// A list this module shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ServerList {
    /// Saved servers by id, for one command.
    Pick(PickFor, Vec<String>),
    /// The starter list (A3), in [`form::KNOWN`]'s order.
    Known,
}

/// A yes-or-no question this module asked.
#[derive(Debug)]
pub(crate) enum Question {
    /// Forget the server with this id.
    Forget(String),
    /// A question asked while saving the form (crate::catalog_servers::
    /// check): the save waits for it.
    Save(check::SaveQuestion),
}

/// The state of saved servers in this session.
#[derive(Debug, Default)]
pub(crate) struct ServersState {
    /// The server form, while it is open or its save waits.
    pub(crate) form: Option<ServerForm>,
    /// Passwords and secret addresses held until textweaver closes, by
    /// credential store account: "ask each time", or no store.
    session: BTreeMap<String, Password>,
    /// Who signed in, by server and address, in this session (R9).
    signed_in: BTreeMap<(String, Endpoint), String>,
    /// One gate per server, shared by its two clients.
    gates: BTreeMap<String, Arc<Gate>>,
    /// Changes whenever a server's settings or secrets change.
    epochs: BTreeMap<String, u64>,
    /// The open question.
    pub(crate) question: Option<Question>,
    /// A password prompt's server and what follows it.
    asking: Option<PasswordAsk>,
    /// The server being saved to a file.
    export: Option<String>,
    /// The save running its test (crate::catalog_servers::check).
    pub(crate) saving: Option<check::Saving>,
}

impl App {
    // ----- The saved entries and their secrets ---------------------------

    /// The saved server `id`, if any.
    pub(crate) fn catalog_server(&self, id: &str) -> Option<&CatalogServer> {
        self.settings.catalogs.servers.get(id)
    }

    /// The name of server `id` as said: its name, else its id.
    pub(crate) fn catalog_server_name(&self, id: &str) -> String {
        self.catalog_server(id)
            .map_or_else(|| id.to_owned(), |s| s.display_name(id).to_owned())
    }

    /// The secret kept for `account`: this session's, else the store's.
    fn catalog_secret(&self, account: &str) -> Option<Password> {
        if let Some(p) = self.catalog_servers.session.get(account) {
            return Some(p.clone());
        }
        credentials::stored_catalog_secret(account)
    }

    /// Keeps `secret` for `account`: in the store when `remember` and a
    /// store is there, else for this session. `Ok(true)` when it was kept
    /// in the store, `Ok(false)` for the session only.
    fn catalog_keep_secret(&mut self, account: &str, secret: Password, remember: bool) -> bool {
        if remember && credentials::has_store() {
            match credentials::store_catalog_secret(account, &secret) {
                Ok(()) => {
                    self.catalog_servers.session.remove(account);
                    return true;
                }
                Err(e) => log::warn!("catalog server password not kept: {e}"),
            }
        }
        self.catalog_servers
            .session
            .insert(account.to_owned(), secret);
        false
    }

    /// Removes `account` from the store and this session: true when one
    /// was there.
    fn catalog_drop_secret(&mut self, account: &str) -> bool {
        let session = self.catalog_servers.session.remove(account).is_some();
        let stored = credentials::forget_catalog_secret(account).unwrap_or_else(|e| {
            log::warn!("catalog server password not forgotten: {e}");
            false
        });
        session || stored
    }

    /// The address of server `id`'s `end`, as the client takes it.
    pub(crate) fn catalog_address(
        &self,
        id: &str,
        end: Endpoint,
    ) -> Result<Address, ConfigProblem> {
        let server = self.catalog_server(id).ok_or(ConfigProblem::Unknown)?;
        let (secret, text) = match end {
            Endpoint::Catalog => (server.address_is_secret, server.catalog.trim()),
            Endpoint::Sync => (server.sync_address_is_secret, server.sync.trim()),
        };
        if secret {
            let kept = self
                .catalog_secret(&end.address_account(id))
                .ok_or(ConfigProblem::SecretMissing)?;
            Address::parse_secret(&Secret::new(kept.reveal()))
                .map_err(|_| ConfigProblem::AddressBad)
        } else if text.is_empty() {
            Err(ConfigProblem::NoAddress)
        } else {
            Address::parse(text).map_err(|_| ConfigProblem::AddressBad)
        }
    }

    /// The user name server `id` signs in to `end` with; empty for none.
    pub(crate) fn catalog_user(&self, id: &str, end: Endpoint) -> String {
        self.catalog_server(id).map_or_else(String::new, |s| {
            match end {
                Endpoint::Sync if !s.sync_same_login => s.sync_username.trim(),
                _ => s.username.trim(),
            }
            .to_owned()
        })
    }

    /// The password held for server `id`'s `end`, if any.
    // Called by the lanes that connect (browsing, downloads, sync).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn catalog_password(&self, id: &str, end: Endpoint) -> Option<Secret> {
        let server = self.catalog_server(id)?;
        self.catalog_secret(&end.password_account(id, server))
            .map(|p| Secret::new(p.reveal()))
    }

    /// The client's settings for server `id`'s `end`: the address (a
    /// secret one from the store, with where its key sits), the saved
    /// answers (home network, plain HTTP), Digest learned, the sign-in
    /// when a password is held, the certificate file and the gap.
    // Called by the lanes that connect (browsing, downloads, sync).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn catalog_server_config(
        &self,
        id: &str,
        end: Endpoint,
    ) -> Result<ServerConfig, ConfigProblem> {
        let address = self.catalog_address(id, end)?;
        let server = self.catalog_server(id).ok_or(ConfigProblem::Unknown)?;
        let key = if address.is_secret() {
            let segment = match end {
                Endpoint::Catalog => server.key_segment,
                Endpoint::Sync => server.sync_key_segment,
            };
            typed::key_at(&address.expose(), segment)
        } else {
            None
        };
        let mut config = ServerConfig::new(id, address);
        config.key = key;
        let user = self.catalog_user(id, end);
        if !user.is_empty() {
            config.credentials = self
                .catalog_password(id, end)
                .and_then(|p| Credentials::new(user, p));
        }
        match end {
            Endpoint::Catalog => {
                config.home |= server.home;
                config.plain_http_allowed = server.plain_http_allowed;
                config.digest_used = server.digest_used;
            }
            Endpoint::Sync => {
                config.home |= server.sync_home;
                config.plain_http_allowed = server.sync_plain_http_allowed;
                config.digest_used = server.sync_digest_used;
                config.basic_first = server.sync_basic;
            }
        }
        let ca = server.ca_file.trim();
        config.ca_file = (!ca.is_empty()).then(|| PathBuf::from(ca));
        config.gap = std::time::Duration::from_millis(u64::from(server.gap_ms));
        Ok(config)
    }

    /// The gate server `id`'s two clients share: one request at a time to
    /// the server, and its gap between two.
    pub(crate) fn catalog_gate(&mut self, id: &str) -> Arc<Gate> {
        Arc::clone(
            self.catalog_servers
                .gates
                .entry(id.to_owned())
                .or_insert_with(Gate::new),
        )
    }

    /// A number that changes whenever server `id`'s settings or secrets
    /// change: a client built at another number is built again.
    // Called by the lanes that connect (browsing, downloads, sync).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn catalog_server_epoch(&self, id: &str) -> u64 {
        self.catalog_servers.epochs.get(id).copied().unwrap_or(0)
    }

    fn catalog_bump(&mut self, id: &str) {
        *self
            .catalog_servers
            .epochs
            .entry(id.to_owned())
            .or_insert(0) += 1;
    }

    /// Saves what `client`, of server `id`'s `end`, learned: Digest used
    /// (kept across runs, so a weaker sign-in is refused later), and a
    /// sign-in that worked, so a row may say "Signed in as" (R9).
    // Called by the lanes that connect (browsing, downloads, sync).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn catalog_learned(&mut self, id: &str, end: Endpoint, client: &Client) {
        if client.digest_used() {
            let known = self.catalog_server(id).is_some_and(|s| match end {
                Endpoint::Catalog => s.digest_used,
                Endpoint::Sync => s.sync_digest_used,
            });
            if !known {
                let id_owned = id.to_owned();
                let _ = self.update_settings(|s| {
                    if let Some(server) = s.catalogs.servers.get_mut(&id_owned) {
                        match end {
                            Endpoint::Catalog => server.digest_used = true,
                            Endpoint::Sync => server.sync_digest_used = true,
                        }
                    }
                });
            }
        }
        if client.signed_in() {
            self.catalog_mark_signed_in(id, end);
        }
    }

    /// Notes that a sign-in to server `id`'s `end` worked in this session.
    pub(crate) fn catalog_mark_signed_in(&mut self, id: &str, end: Endpoint) {
        let user = self.catalog_user(id, end);
        if !user.is_empty() {
            self.catalog_servers
                .signed_in
                .insert((id.to_owned(), end), user);
        }
    }

    /// The user name a row may name, "Signed in as reader", only after a
    /// sign-in to server `id`'s `end` worked in this session.
    // Called by the lanes that connect (browsing, downloads, sync).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn catalog_signed_in_as(&self, id: &str, end: Endpoint) -> Option<String> {
        self.catalog_servers
            .signed_in
            .get(&(id.to_owned(), end))
            .cloned()
    }

    /// Saves the reader's yes to a question about server `id`'s `end`:
    /// `Home` ("Is this server on your own network?") or `PlainHttp`
    /// (signing in without encryption). Each is per address; editing the
    /// server takes it back.
    // Called by the lanes that connect (browsing, downloads, sync).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn catalog_save_answer(&mut self, id: &str, end: Endpoint, answer: Answer) {
        let id_owned = id.to_owned();
        let _ = self.update_settings(|s| {
            if let Some(server) = s.catalogs.servers.get_mut(&id_owned) {
                match (answer, end) {
                    (Answer::Home, Endpoint::Catalog) => server.home = true,
                    (Answer::Home, Endpoint::Sync) => server.sync_home = true,
                    (Answer::PlainHttp, Endpoint::Catalog) => server.plain_http_allowed = true,
                    (Answer::PlainHttp, Endpoint::Sync) => server.sync_plain_http_allowed = true,
                }
            }
        });
        self.catalog_bump(id);
    }

    /// What lanes after this one remove when server `id` is forgotten
    /// (R9): its saved place, its new-book hashes, its unsent positions,
    /// its waiting downloads, and its name in each book's own sync
    /// choice. The books and their record file stay. This lane removes
    /// its name from "position sync for other books"; each later lane
    /// adds its own line here.
    pub(crate) fn catalog_forget_server_data(&mut self, id: &str) {
        if self.settings.catalogs.sync_other_books == id {
            let _ = self.update_settings(|s| s.catalogs.sync_other_books.clear());
        }
    }

    // ----- Asking for a password -------------------------------------------

    /// Asks for server `id`'s password for `end`, masked; `then` runs once
    /// it is held. Kept in the store when the server remembers it, else
    /// for this session.
    // Called by the lanes that connect (browsing, downloads, sync).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn catalog_ask_password(
        &mut self,
        id: &str,
        end: Endpoint,
        then: Option<AfterPassword>,
    ) -> Vec<Effect> {
        if self.catalog_server(id).is_none() {
            return self.catalog_unknown(id);
        }
        self.catalog_servers.asking = Some(PasswordAsk {
            id: id.to_owned(),
            end,
            then,
        });
        let name = self.catalog_server_name(id);
        let label_id = match end {
            Endpoint::Catalog => "prompt-catalog-password",
            Endpoint::Sync => "prompt-catalog-sync-password",
        };
        let label = self.msg_args(label_id, &args!["server" => name]);
        let said = self.secret_prompt_said(&label);
        self.tell(&said);
        if !self.mode.is_prompt() {
            self.return_mode = self.mode;
        }
        self.mode = crate::app::Mode::Prompt;
        self.prompt_purpose = PromptPurpose::CatalogPassword;
        vec![Effect::Prompt {
            label,
            purpose: PromptPurpose::CatalogPassword,
        }]
    }

    /// The password typed: kept as the server says, then what was waiting
    /// on it runs. Empty sends nothing (R9).
    pub(crate) fn answer_catalog_password(&mut self, text: &str) -> Vec<Effect> {
        let Some(ask) = self.catalog_servers.asking.take() else {
            return vec![Effect::Redraw];
        };
        let Some(server) = self.catalog_server(&ask.id).cloned() else {
            return self.catalog_unknown(&ask.id);
        };
        let Some(password) = Password::new(text) else {
            let m = self.msg("catalog-password-empty");
            self.tell(&m);
            return vec![Effect::Redraw];
        };
        let account = ask.end.password_account(&ask.id, &server);
        let stored = self.catalog_keep_secret(&account, password, server.remember_password);
        if server.remember_password && !stored {
            let name = server.display_name(&ask.id).to_owned();
            let m = self.msg_args("catalog-password-no-store", &args!["server" => name]);
            self.warn(&m);
        }
        self.catalog_bump(&ask.id);
        match ask.then {
            Some(then) => then(self, &ask.id, ask.end),
            None => vec![Effect::Redraw],
        }
    }

    // ----- The commands ---------------------------------------------------

    /// Add a server: the form, empty.
    pub(crate) fn catalog_add(&mut self) -> Vec<Effect> {
        self.catalog_open_form(CatalogServer::default(), form::Origin::New, None)
    }

    /// Add a known catalog: the starter list. Nothing is saved or
    /// contacted until a row's form is saved.
    pub(crate) fn catalog_add_known(&mut self) -> Vec<Effect> {
        let items = form::KNOWN.iter().map(|k| self.msg(k.row_id)).collect();
        let title = self.msg("catalog-known-title");
        self.list = Some(ListKind::CatalogServers(ServerList::Known));
        vec![Effect::ShowList { title, items }]
    }

    /// Edit a server: its form, after a pick when there are several.
    pub(crate) fn catalog_edit(&mut self) -> Vec<Effect> {
        self.catalog_pick(PickFor::Edit)
    }

    /// Forget a server: asks first.
    pub(crate) fn catalog_forget(&mut self) -> Vec<Effect> {
        self.catalog_pick(PickFor::Forget)
    }

    /// Save a server as a file: asks where.
    pub(crate) fn catalog_export(&mut self) -> Vec<Effect> {
        self.catalog_pick(PickFor::Export)
    }

    /// Add a server from a file: asks which.
    pub(crate) fn catalog_import(&mut self) -> Vec<Effect> {
        self.prompt(PromptPurpose::OpenCatalogServerFile)
    }

    /// Forget a saved password: the servers holding one.
    pub(crate) fn catalog_forget_password(&mut self) -> Vec<Effect> {
        self.catalog_pick(PickFor::ForgetPassword)
    }

    /// Sign out: drops the passwords held for this session.
    pub(crate) fn catalog_sign_out(&mut self) -> Vec<Effect> {
        self.catalog_pick(PickFor::SignOut)
    }

    /// The servers `what` applies to, as a list; one goes straight on;
    /// none says what to do next.
    fn catalog_pick(&mut self, what: PickFor) -> Vec<Effect> {
        let ids: Vec<String> = self.settings.catalogs.servers.keys().cloned().collect();
        if ids.is_empty() {
            let m = self.msg("catalog-no-server");
            self.tell(&m);
            return vec![Effect::Redraw];
        }
        if let [id] = ids.as_slice() {
            return self.catalog_picked(what, &id.clone());
        }
        let items = ids.iter().map(|id| self.catalog_server_row(id)).collect();
        let title = self.msg(match what {
            PickFor::Edit => "catalog-pick-edit",
            PickFor::Forget => "catalog-pick-forget",
            PickFor::Export => "catalog-pick-export",
            PickFor::ForgetPassword => "catalog-pick-forget-password",
            PickFor::SignOut => "catalog-pick-sign-out",
        });
        self.list = Some(ListKind::CatalogServers(ServerList::Pick(what, ids)));
        vec![Effect::ShowList { title, items }]
    }

    /// A server's row: its name, and its catalog's host when it has one.
    /// Never an address: a secret one holds a key.
    fn catalog_server_row(&self, id: &str) -> String {
        let name = self.catalog_server_name(id);
        match self.catalog_address(id, Endpoint::Catalog) {
            Ok(a) => self.msg_args(
                "catalog-server-row",
                &args!["server" => name, "host" => a.host()],
            ),
            Err(_) => name,
        }
    }

    /// A row of one of this module's lists was chosen.
    pub(crate) fn choose_catalog_servers(&mut self, list: ServerList, n: usize) -> Vec<Effect> {
        match list {
            ServerList::Known => match form::KNOWN.get(n) {
                Some(known) => self.catalog_open_known(known),
                None => vec![Effect::Redraw],
            },
            ServerList::Pick(what, ids) => match ids.get(n) {
                Some(id) => self.catalog_picked(what, &id.clone()),
                None => vec![Effect::Redraw],
            },
        }
    }

    fn catalog_picked(&mut self, what: PickFor, id: &str) -> Vec<Effect> {
        let Some(server) = self.catalog_server(id).cloned() else {
            return self.catalog_unknown(id);
        };
        let name = server.display_name(id).to_owned();
        match what {
            PickFor::Edit => {
                self.catalog_open_form(server, form::Origin::Edit(id.to_owned()), None)
            }
            PickFor::Forget => {
                let q = self.msg_args("catalog-forget-ask", &args!["server" => name]);
                self.catalog_servers.question = Some(Question::Forget(id.to_owned()));
                self.ask(&q);
                vec![Effect::Redraw]
            }
            PickFor::Export => {
                self.catalog_servers.export = Some(id.to_owned());
                self.prompt(PromptPurpose::SaveCatalogServerFile)
            }
            PickFor::ForgetPassword => {
                let [catalog, _, sync, _] = credential_accounts(id);
                let a = self.catalog_drop_secret(&catalog);
                let b = self.catalog_drop_secret(&sync);
                self.catalog_servers
                    .signed_in
                    .retain(|(sid, _), _| sid != id);
                self.catalog_bump(id);
                let m_id = if a || b {
                    "catalog-password-forgotten"
                } else {
                    "catalog-password-not-saved"
                };
                let m = self.msg_args(m_id, &args!["server" => name]);
                self.tell(&m);
                vec![Effect::Redraw]
            }
            PickFor::SignOut => {
                let [catalog, _, sync, _] = credential_accounts(id);
                let had_session = [catalog, sync]
                    .iter()
                    .any(|a| self.catalog_servers.session.remove(a).is_some());
                let was_in = self.catalog_servers.signed_in.keys().any(|(s, _)| s == id);
                self.catalog_servers
                    .signed_in
                    .retain(|(sid, _), _| sid != id);
                self.catalog_bump(id);
                let m_id = if had_session || was_in {
                    "catalog-signed-out"
                } else {
                    "catalog-not-signed-in"
                };
                let m = self.msg_args(m_id, &args!["server" => name]);
                self.tell(&m);
                vec![Effect::Redraw]
            }
        }
    }

    fn catalog_unknown(&mut self, id: &str) -> Vec<Effect> {
        let m = self.msg_args("catalog-server-unknown", &args!["server" => id]);
        self.error(&m);
        vec![Effect::Redraw]
    }

    /// Forgets server `id` (R9): its entry, its four credential store
    /// accounts, what this session holds of it, and each lane's data of it
    /// ([`App::catalog_forget_server_data`]). Its books stay.
    fn catalog_forget_now(&mut self, id: &str) {
        let name = self.catalog_server_name(id);
        let folder = self
            .paths
            .as_ref()
            .and_then(|p| self.settings.catalogs.server_folder_in(p, id))
            .map_or_else(|| id.to_owned(), |f| f.display().to_string());
        let id_owned = id.to_owned();
        if let Err(e) = self.update_settings(|s| {
            s.catalogs.servers.remove(&id_owned);
        }) {
            log::warn!("catalog server not forgotten: {e}");
            let m = self.msg("catalog-reason-not-saved");
            self.error(&m);
            return;
        }
        for account in credential_accounts(id) {
            self.catalog_drop_secret(&account);
        }
        self.catalog_servers
            .signed_in
            .retain(|(sid, _), _| sid != id);
        self.catalog_servers.gates.remove(id);
        self.catalog_bump(id);
        self.catalog_forget_server_data(id);
        let m = self.msg_args(
            "catalog-forgotten",
            &args!["server" => name, "folder" => folder],
        );
        self.tell(&m);
    }

    // ----- Questions --------------------------------------------------------

    /// True while one of this module's questions is open.
    pub(crate) fn catalog_question_pending(&self) -> bool {
        self.catalog_servers.question.is_some()
    }

    /// True when a yes to the open question forgets a server.
    pub(crate) fn catalog_question_forgets(&self) -> bool {
        matches!(self.catalog_servers.question, Some(Question::Forget(_)))
    }

    /// The answer to this module's open question.
    pub(crate) fn confirm_catalog(&mut self, answer: Confirm) -> Vec<Effect> {
        let Some(q) = self.catalog_servers.question.take() else {
            return vec![Effect::Redraw];
        };
        match q {
            Question::Forget(id) => match answer {
                Confirm::Yes => {
                    self.catalog_forget_now(&id);
                    vec![Effect::Redraw]
                }
                Confirm::No => {
                    let m = self.msg("common-kept");
                    self.tell(&m);
                    vec![Effect::Redraw]
                }
                Confirm::Repeat => self.catalog_picked(PickFor::Forget, &id),
            },
            Question::Save(q) => self.confirm_catalog_save(q, answer),
        }
    }

    // ----- The server file ----------------------------------------------------

    /// The file name offered for the server being saved to a file.
    pub(crate) fn catalog_server_file_name(&self) -> Option<String> {
        let id = self.catalog_servers.export.as_deref()?;
        Some(format!("{id}.{CATALOG_SERVER_FILE_EXTENSION}"))
    }

    /// The answer to Save a server as a file: written there, `.twcatalog`
    /// added when the name has none, without any secret or consent.
    pub(crate) fn answer_catalog_export(&mut self, text: &str) -> Vec<Effect> {
        let Some(id) = self.catalog_servers.export.take() else {
            return vec![Effect::Redraw];
        };
        let typed = text.trim().trim_matches('"');
        if typed.is_empty() {
            let m = self.msg("common-cancelled");
            self.note(&m);
            return vec![Effect::Redraw];
        }
        let mut path = PathBuf::from(typed);
        if path.extension().is_none() {
            path.set_extension(CATALOG_SERVER_FILE_EXTENSION);
        }
        let Some(server) = self.catalog_server(&id) else {
            return self.catalog_unknown(&id);
        };
        let name = server.display_name(&id).to_owned();
        let body = catalog_server_file_text(server);
        match textweaver_store::atomic_write(&path, body.as_bytes()) {
            Ok(()) => {
                let m = self.msg_args(
                    "catalog-exported",
                    &args!["server" => name, "file" => path.display().to_string()],
                );
                self.tell(&m);
            }
            Err(e) => {
                log::warn!("server file not saved: {e}");
                let m = self.msg("catalog-export-failed");
                self.error(&m);
            }
        }
        vec![Effect::Redraw]
    }

    /// The answer to Add a server from a file: read as untrusted input
    /// (A4, R3), and the form opens filled from it. Saved, it is a new
    /// server with a new id, with every consent off.
    pub(crate) fn answer_catalog_import(&mut self, text: &str) -> Vec<Effect> {
        let typed = text.trim().trim_matches('"');
        if typed.is_empty() {
            let m = self.msg("common-cancelled");
            self.note(&m);
            return vec![Effect::Redraw];
        }
        self.catalog_open_file(Path::new(typed))
    }

    /// Opens `path` as a server file in the form.
    pub(crate) fn catalog_open_file(&mut self, path: &Path) -> Vec<Effect> {
        let file = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let file = textweaver_store::live_source_file::clean_live_text(&file);
        let read = std::fs::metadata(path)
            .ok()
            .filter(|m| m.len() <= CATALOG_SERVER_FILE_MAX as u64)
            .and_then(|_| std::fs::read(path).ok())
            .ok_or(CatalogFileError::NotText)
            .and_then(|bytes| read_catalog_server_file(&bytes));
        let (server, notes) = match read {
            Ok(r) => r,
            Err(e) => {
                log::warn!("server file not read: {e}");
                let m = self.msg_args("catalog-import-bad", &args!["file" => file]);
                self.error(&m);
                return vec![Effect::Redraw];
            }
        };
        let notes = self.catalog_file_notes(&notes);
        self.catalog_open_form(server, form::Origin::File(file), notes)
    }

    /// What a server file left out, as one message, or `None`. Key names
    /// only, never a value.
    fn catalog_file_notes(&self, notes: &[CatalogFileNote]) -> Option<String> {
        let mut secret = Vec::new();
        let mut left = Vec::new();
        for n in notes {
            match n {
                CatalogFileNote::Secret(k) => secret.push(k.clone()),
                CatalogFileNote::LeftOut(k) => left.push(k.clone()),
                CatalogFileNote::BadValue(w) => left.push(w.clone()),
            }
        }
        let mut parts = Vec::new();
        if !secret.is_empty() {
            parts.push(self.msg_args(
                "catalog-import-secret-refused",
                &args!["keys" => secret.join(", ")],
            ));
        }
        if !left.is_empty() {
            parts.push(self.msg_args("catalog-import-left-out", &args!["keys" => left.join(", ")]));
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    /// A new server's id, made from `name`: lower-case letters, digits
    /// and hyphens, unique, and not the id of a folder of downloads still
    /// there (R3).
    pub(crate) fn catalog_new_id(&self, name: &str) -> String {
        let mut base: String = name
            .chars()
            .map(|c| c.to_ascii_lowercase())
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        while base.contains("--") {
            base = base.replace("--", "-");
        }
        let mut base: String = base.trim_matches('-').chars().take(32).collect();
        base = base.trim_end_matches('-').to_owned();
        if base.is_empty() || !catalog_server_id_ok(&base) {
            base = "server".to_owned();
        }
        let taken = |id: &str| {
            self.settings.catalogs.servers.contains_key(id)
                || self
                    .paths
                    .as_ref()
                    .and_then(|p| self.settings.catalogs.server_folder_in(p, id))
                    .is_some_and(|f| f.exists())
        };
        if !taken(&base) {
            return base;
        }
        (2..)
            .map(|n| format!("{base}-{n}"))
            .find(|id| !taken(id))
            .unwrap_or(base)
    }
}

/// An answer a later lane saves with [`App::catalog_save_answer`].
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// Yes to "Is this server on your own network?".
    Home,
    /// Yes to signing in without encryption.
    PlainHttp,
}

/// The handler of a saved-server command, or `None` for a command of
/// another lane (crate::catalogs::register).
pub(crate) fn handler(action: textweaver_keymap::ActionId) -> Option<crate::menu::Handler> {
    use textweaver_keymap::ActionId as A;
    let handler: crate::menu::Handler = match action {
        A::CatalogAdd => App::catalog_add,
        A::CatalogAddKnown => App::catalog_add_known,
        A::CatalogEdit => App::catalog_edit,
        A::CatalogForget => App::catalog_forget,
        A::CatalogExport => App::catalog_export,
        A::CatalogImport => App::catalog_import,
        A::CatalogForgetPassword => App::catalog_forget_password,
        A::CatalogSignOut => App::catalog_sign_out,
        _ => return None,
    };
    Some(handler)
}

/// True for a catalog that asks for use by people only (R11): no quiet
/// check and no scripted fetching for it.
pub(crate) fn human_use_only(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    ["gutenberg.org", "standardebooks.org"]
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}
