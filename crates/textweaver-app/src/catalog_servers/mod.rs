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
//! **Bound to the address.** Each entry also holds a fingerprint of each
//! address's origin (`catalog_origin`, `sync_origin`: a hash of the
//! scheme, host and port, never the address), written only here, when the
//! reader saves the form or answers for a new address, and never exported,
//! imported or synced. Every consent, the key's place and the saved
//! password were given for that origin. When an address no longer matches
//! its fingerprint (a settings import, a hand edit), its consents are
//! turned off and its saved password is held back until the reader
//! answers "Keep the saved password?" ([`App::catalog_accept_address`]).
//! A new server never inherits a secret: its id is never one under which
//! anything remains, and everything under it is cleared before its test.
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
//! [`App::catalog_password_refused`] drops a password the server refused;
//! [`ConfigProblem::AddressChanged`] sends a lane to
//! [`App::catalog_accept_address`] before it connects.

mod check;
mod cli;
mod form;
#[cfg(test)]
mod tests;
mod typed;

use std::collections::{BTreeMap, BTreeSet};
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

/// In the data folder: the ids of forgotten servers whose books stayed in
/// a folder of the reader's choosing, one a line. Such an id is not used
/// again (R3).
const CATALOG_RETIRED_IDS_FILE: &str = "catalog-retired-ids.txt";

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
    /// The address no longer matches the one the reader saved (a settings
    /// import, a hand edit): its consents are off and its saved password
    /// is held back. [`App::catalog_accept_address`] asks the reader.
    AddressChanged,
}

/// What a server's address is now, for its fingerprint.
enum Current {
    /// No address of this kind, or a secret one not in the store: nothing
    /// can be sent anywhere.
    Nothing,
    /// The fingerprint of the address in use.
    Print(String),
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
    /// Keep the saved password for an address that no longer matches the
    /// one it was saved for? Then `then`; on No, with `prompt_on_no`, the
    /// password is asked for first.
    Keep {
        id: String,
        end: Endpoint,
        then: Option<AfterPassword>,
        prompt_on_no: bool,
    },
    /// A question asked while saving the form (crate::catalog_servers::
    /// check): the save waits for it.
    Save(Box<check::SaveQuestion>),
}

/// The state of saved servers in this session.
#[derive(Debug, Default)]
pub(crate) struct ServersState {
    /// The server form, while it is open or its save waits.
    pub(crate) form: Option<ServerForm>,
    /// Passwords and secret addresses held until textweaver closes, by
    /// credential store account: "ask each time", or no store.
    session: BTreeMap<String, Password>,
    /// Secrets the credential store gave at a press of the reader's in
    /// this session (browsing, signing in, the form's test), by account:
    /// the only ones the quiet check may use with no press where the store
    /// may show a dialog of its own (crate::catalog_check). A lookup that
    /// found nothing is not kept.
    pressed: std::sync::Mutex<BTreeMap<String, Password>>,
    /// Set while the quiet check runs with no press: where the store may
    /// show a dialog, it is not read at all, only `pressed`; elsewhere it
    /// is read, and what it gives is not kept as pressed.
    no_press: std::sync::atomic::AtomicBool,
    /// Set while every address is checked against its fingerprint (at
    /// the start, after an import or a sync): what the store gives then is
    /// not kept as read at a press.
    sweeping: std::sync::atomic::AtomicBool,
    /// Tests: whether the store may show a dialog (`None`: by system).
    #[cfg(test)]
    store_may_ask: Option<bool>,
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
    /// Addresses found not to match their fingerprint in this session;
    /// their consents were turned off then.
    held: BTreeSet<(String, Endpoint)>,
    /// Accounts whose saved password is not used again in this session:
    /// after Sign out, or after the server refused it. Typing one lifts
    /// it.
    stored_unused: BTreeSet<String>,
    /// Accounts whose password was typed with "Remember" on: held for
    /// this session until a sign-in with it works, and only then kept in
    /// the store. A refused one is never kept.
    unproven: BTreeSet<String>,
    /// Servers whose "same sign-in" was turned off in this session when
    /// their sync address stopped matching: the next use asks whether the
    /// catalog's password may go to it.
    same_login_lost: BTreeSet<String>,
}

/// Ends the sync fingerprint while "same sign-in" is on, so the choice is
/// bound to this computer like the address: a settings file, a sync or a
/// hand edit that turns it on no longer matches.
pub(super) const SAME_LOGIN_MARK: &str = "-same";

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

    /// The secret kept for `account`: this session's, else the store's,
    /// unless the store's is not to be used again in this session.
    fn catalog_secret(&self, account: &str) -> Option<Password> {
        if let Some(p) = self.catalog_servers.session.get(account) {
            return Some(p.clone());
        }
        if self.catalog_servers.stored_unused.contains(account) {
            return None;
        }
        self.catalog_store_secret(account)
    }

    /// The credential store's secret for `account`. At a press of the
    /// reader's it is read now and kept for this session as read at a
    /// press. With no press (the quiet check), where the store may show a
    /// dialog of its own (macOS asks per item, a Linux keyring may be
    /// locked again), it is not read: only a value read for this same
    /// account at a press earlier in this session is given. On Windows the
    /// store has no dialog, and is read.
    fn catalog_store_secret(&self, account: &str) -> Option<Password> {
        use std::sync::atomic::Ordering;
        let s = &self.catalog_servers;
        let no_press = s.no_press.load(Ordering::SeqCst);
        if no_press && self.catalog_store_may_ask() {
            return s.pressed.lock().ok()?.get(account).cloned();
        }
        let found = credentials::stored_catalog_secret(account);
        if let Some(p) = &found
            && !no_press
            && !s.sweeping.load(Ordering::SeqCst)
            && let Ok(mut pressed) = s.pressed.lock()
        {
            pressed.insert(account.to_owned(), p.clone());
        }
        found
    }

    /// True where reading the credential store may show a dialog of the
    /// system's: everywhere but Windows, whose store has no dialog.
    fn catalog_store_may_ask(&self) -> bool {
        #[cfg(test)]
        if let Some(ask) = self.catalog_servers.store_may_ask {
            return ask;
        }
        !cfg!(windows)
    }

    /// Tests: whether the store may show a dialog.
    #[cfg(test)]
    pub(crate) fn catalog_set_store_may_ask(&mut self, ask: bool) {
        self.catalog_servers.store_may_ask = Some(ask);
    }

    /// Runs `f` as the quiet check with no press of the reader's: no store
    /// read that could show a dialog ([`App::catalog_store_secret`]).
    pub(crate) fn catalog_without_press<T>(&mut self, f: impl FnOnce(&mut App) -> T) -> T {
        use std::sync::atomic::Ordering;
        let was = self.catalog_servers.no_press.swap(true, Ordering::SeqCst);
        let out = f(self);
        self.catalog_servers.no_press.store(was, Ordering::SeqCst);
        out
    }

    /// Drops what was read at a press for `account`: its secret changed.
    fn catalog_unpress(&self, account: &str) {
        if let Ok(mut pressed) = self.catalog_servers.pressed.lock() {
            pressed.remove(account);
        }
    }

    /// Keeps `secret` for `account`: in the store when `remember` and a
    /// store is there, else for this session. True when it was kept in
    /// the store; false for the session only, which is also where it goes
    /// when the store refuses it.
    fn catalog_keep_secret(&mut self, account: &str, secret: Password, remember: bool) -> bool {
        self.catalog_unpress(account);
        self.catalog_servers.stored_unused.remove(account);
        self.catalog_servers.unproven.remove(account);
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

    /// Removes `account` from this session and the store: `Ok(true)` when
    /// one was there, `Err(())` when the store refused (logged by its
    /// reason, never the secret).
    fn catalog_drop_secret(&mut self, account: &str) -> Result<bool, ()> {
        self.catalog_unpress(account);
        let session = self.catalog_servers.session.remove(account).is_some();
        self.catalog_servers.stored_unused.remove(account);
        self.catalog_servers.unproven.remove(account);
        match credentials::forget_catalog_secret(account) {
            Ok(stored) => Ok(session || stored),
            Err(e) => {
                log::warn!("catalog server password not forgotten: {e}");
                Err(())
            }
        }
    }

    /// Clears everything kept under id `id`, for a new server (R3): its
    /// four credential store accounts, this session's secrets, who signed
    /// in, its gate and its held addresses. `Err(())` when the store
    /// refused to remove one.
    fn catalog_clear_id(&mut self, id: &str) -> Result<(), ()> {
        let mut result = Ok(());
        for account in credential_accounts(id) {
            if self.catalog_drop_secret(&account).is_err() {
                result = Err(());
            }
        }
        let s = &mut self.catalog_servers;
        s.signed_in.retain(|(sid, _), _| sid != id);
        s.held.retain(|(sid, _)| sid != id);
        s.same_login_lost.remove(id);
        s.gates.remove(id);
        self.catalog_bump(id);
        result
    }

    /// True when anything is still kept under id `id`: a secret in the
    /// store or this session.
    fn catalog_id_has_secrets(&self, id: &str) -> bool {
        credential_accounts(id).iter().any(|a| {
            self.catalog_servers.session.contains_key(a)
                || credentials::stored_catalog_secret(a).is_some()
        })
    }

    // ----- Addresses and their fingerprints ---------------------------------

    /// What server `id`'s `end` address is now, for its fingerprint.
    fn catalog_current(&self, id: &str, end: Endpoint) -> Current {
        let Some(server) = self.catalog_server(id) else {
            return Current::Nothing;
        };
        let (secret, text) = match end {
            Endpoint::Catalog => (server.address_is_secret, server.catalog.trim()),
            Endpoint::Sync => (server.sync_address_is_secret, server.sync.trim()),
        };
        let address = if secret {
            match self.catalog_secret(&end.address_account(id)) {
                Some(p) => p.reveal().to_owned(),
                None => return Current::Nothing,
            }
        } else {
            text.to_owned()
        };
        match typed::origin_print(&address) {
            Some(p) if !address.is_empty() => {
                if end == Endpoint::Sync && server.sync_same_login {
                    Current::Print(p + SAME_LOGIN_MARK)
                } else {
                    Current::Print(p)
                }
            }
            _ => Current::Nothing,
        }
    }

    /// True when server `id`'s `end` address is the one its consents, its
    /// key's place and its saved password were given for (its
    /// fingerprint), or when it has none that could be used.
    /// Held in this session until the reader answers, even when the
    /// address matches again (as when only "same sign-in" was turned on).
    pub(crate) fn catalog_origin_ok(&self, id: &str, end: Endpoint) -> bool {
        self.catalog_print_matches(id, end)
            && !self.catalog_servers.held.contains(&(id.to_owned(), end))
    }

    /// True when server `id`'s `end` fingerprint matches its address now,
    /// or it has none that could be used.
    fn catalog_print_matches(&self, id: &str, end: Endpoint) -> bool {
        let Some(server) = self.catalog_server(id) else {
            return true;
        };
        let print = match end {
            Endpoint::Catalog => &server.catalog_origin,
            Endpoint::Sync => &server.sync_origin,
        };
        match self.catalog_current(id, end) {
            Current::Print(p) => *print == p,
            Current::Nothing => true,
        }
    }

    /// Checks every server's two addresses against their fingerprints
    /// (at start, after a settings import or reset, after sync, and before
    /// a server is used): an address that no longer matches has every
    /// consent given for it turned off, is no longer secret, and this
    /// session's secrets for it are dropped; its saved password is held
    /// back until the reader answers ([`App::catalog_accept_address`]).
    pub(crate) fn catalog_check_origins(&mut self) {
        use std::sync::atomic::Ordering;
        let was = self.catalog_servers.sweeping.swap(true, Ordering::SeqCst);
        self.catalog_check_origins_now();
        self.catalog_servers.sweeping.store(was, Ordering::SeqCst);
    }

    fn catalog_check_origins_now(&mut self) {
        let ids: Vec<String> = self.settings.catalogs.servers.keys().cloned().collect();
        for id in ids {
            for end in [Endpoint::Catalog, Endpoint::Sync] {
                if self.catalog_print_matches(&id, end) {
                    continue;
                }
                let Some(before) = self.catalog_server(&id).cloned() else {
                    continue;
                };
                if end == Endpoint::Sync
                    && !before.sync_same_login
                    && self.catalog_only_same_login_went(&id, &before)
                {
                    // Same address, "same sign-in" turned off: nothing to
                    // hold back.
                    self.catalog_write_print(&id, end);
                    continue;
                }
                let mut after = before.clone();
                match end {
                    Endpoint::Catalog => after.catalog_origin_lost(),
                    Endpoint::Sync => after.sync_origin_lost(),
                }
                let changed = after != before;
                if changed {
                    let id_owned = id.clone();
                    let _ = self.update_settings(|s| {
                        s.catalogs.servers.insert(id_owned, after);
                    });
                }
                if end == Endpoint::Sync && before.sync_same_login {
                    self.catalog_servers.same_login_lost.insert(id.clone());
                }
                let first = self.catalog_servers.held.insert((id.clone(), end));
                if first || changed {
                    let s = &mut self.catalog_servers;
                    s.session.remove(&end.address_account(&id));
                    if !(end == Endpoint::Sync && before.sync_same_login) {
                        s.session.remove(&end.password_account(&id, &before));
                    }
                    s.signed_in.remove(&(id.clone(), end));
                    // A password prompt open for it would keep what is
                    // typed for the old address.
                    if s.asking
                        .as_ref()
                        .is_some_and(|a| a.id == id && a.end == end)
                    {
                        s.asking = None;
                    }
                    self.catalog_bump(&id);
                }
            }
        }
        // A quiet check with no yes given in this app reads as off
        // (crate::catalog_check).
        self.catalog_check_consents();
    }

    /// True when server `id`'s sync fingerprint differs from the one its
    /// sync address has now only by "same sign-in".
    fn catalog_only_same_login_went(&self, id: &str, server: &CatalogServer) -> bool {
        let Current::Print(now) = self.catalog_current(id, Endpoint::Sync) else {
            return false;
        };
        server.sync_origin.strip_suffix(SAME_LOGIN_MARK) == Some(now.as_str())
    }

    /// Writes the fingerprint of server `id`'s `end` address as it is now:
    /// the reader accepted it.
    fn catalog_write_print(&mut self, id: &str, end: Endpoint) {
        let print = match self.catalog_current(id, end) {
            Current::Print(p) => p,
            Current::Nothing => String::new(),
        };
        let id_owned = id.to_owned();
        let _ = self.update_settings(|s| {
            if let Some(server) = s.catalogs.servers.get_mut(&id_owned) {
                match end {
                    Endpoint::Catalog => server.catalog_origin = print,
                    Endpoint::Sync => server.sync_origin = print,
                }
            }
        });
        self.catalog_servers.held.remove(&(id.to_owned(), end));
        if end == Endpoint::Sync {
            // The sync address is accepted as it is now, "same sign-in"
            // with it: an earlier loss of it no longer speaks for the
            // reader.
            self.catalog_servers.same_login_lost.remove(id);
        }
        self.catalog_bump(id);
    }

    /// Tests only: binds server `id`'s two addresses as they are now, as
    /// a save of its form does, so what its entry holds was given for
    /// them.
    #[cfg(test)]
    pub(crate) fn catalog_bind_addresses(&mut self, id: &str) {
        self.catalog_write_print(id, Endpoint::Catalog);
        self.catalog_write_print(id, Endpoint::Sync);
    }

    /// For an address that no longer matches the one saved
    /// ([`ConfigProblem::AddressChanged`]): asks "Keep the saved password
    /// for the new address? y or n" when a password is saved for it, then
    /// runs `then`. With none saved, the address is accepted at once (its
    /// consents stay off until asked again).
    // Called by the lanes that connect (browsing, downloads, sync).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn catalog_accept_address(
        &mut self,
        id: &str,
        end: Endpoint,
        then: Option<AfterPassword>,
    ) -> Vec<Effect> {
        self.catalog_keep_or_accept(id, end, then, false)
    }

    fn catalog_keep_or_accept(
        &mut self,
        id: &str,
        end: Endpoint,
        then: Option<AfterPassword>,
        prompt_on_no: bool,
    ) -> Vec<Effect> {
        if self.catalog_server(id).is_none() {
            return self.catalog_unknown(id);
        }
        self.catalog_check_origins();
        if !self.catalog_origin_ok(id, end) {
            let Some(server) = self.catalog_server(id).cloned() else {
                return self.catalog_unknown(id);
            };
            if server.catalog_origin.is_empty() && server.sync_origin.is_empty() {
                // No address of this computer's own: the table came from a
                // file or a hand edit with an id of its choosing, and
                // nothing kept under that id is its (R3). Never offered.
                if self.catalog_clear_id(id).is_err() {
                    for account in credential_accounts(id) {
                        self.catalog_servers.stored_unused.insert(account);
                    }
                    let name = server.display_name(id).to_owned();
                    let m = self.msg_args("catalog-password-not-removed", &args!["server" => name]);
                    self.error(&m);
                    return vec![Effect::Redraw];
                }
                self.catalog_servers.same_login_lost.remove(id);
                self.catalog_write_print(id, end);
            } else if self.catalog_secret_held(&self.catalog_keep_account(id, end, &server)) {
                self.catalog_servers.question = Some(Question::Keep {
                    id: id.to_owned(),
                    end,
                    then,
                    prompt_on_no,
                });
                let q = self.catalog_keep_question(id, end);
                self.ask(&q);
                return vec![Effect::Redraw];
            } else {
                // No password could be read for it: make sure none is kept
                // where the store did not answer, before the new address is
                // taken; else it stays held (fail closed).
                let account = self.catalog_keep_account(id, end, &server);
                if self.catalog_drop_secret(&account).is_err() {
                    let name = server.display_name(id).to_owned();
                    let m = self.msg_args("catalog-store-unanswered", &args!["server" => name]);
                    self.error(&m);
                    return vec![Effect::Redraw];
                }
                self.catalog_servers.same_login_lost.remove(id);
                self.catalog_write_print(id, end);
            }
        }
        if prompt_on_no && self.catalog_password(id, end).is_none() {
            return self.catalog_prompt_password(id, end, then);
        }
        match then {
            Some(then) => then(self, id, end),
            None => vec![Effect::Redraw],
        }
    }

    /// The account whose password would go to server `id`'s moved `end`
    /// address: the catalog's when sync used the same sign-in until the
    /// sync address moved.
    fn catalog_keep_account(&self, id: &str, end: Endpoint, server: &CatalogServer) -> String {
        if end == Endpoint::Sync && self.catalog_servers.same_login_lost.contains(id) {
            Endpoint::Catalog.password_account(id, server)
        } else {
            end.password_account(id, server)
        }
    }

    /// "Keep the saved password for HOST? y or n", for `end`'s moved
    /// address: its host only, and what No does.
    fn catalog_keep_question(&self, id: &str, end: Endpoint) -> String {
        let m_id = match end {
            Endpoint::Catalog => "catalog-keep-moved-ask",
            // The account asked about is the catalog's: Yes sends it.
            Endpoint::Sync if self.catalog_servers.same_login_lost.contains(id) => {
                "position-sync-keep-moved-catalog-ask"
            }
            Endpoint::Sync => "position-sync-keep-moved-ask",
        };
        let name = self.catalog_server_name(id);
        let host = self.catalog_host_said(id, end);
        self.msg_args(m_id, &args!["server" => name, "host" => host])
    }

    /// The host of server `id`'s `end` address, for a question: never its
    /// path, its key or a user name; the server's name when it has none.
    fn catalog_host_said(&self, id: &str, end: Endpoint) -> String {
        match self.catalog_address(id, end) {
            Ok(a) if !a.host().is_empty() => a.host(),
            _ => self.catalog_server_name(id),
        }
    }

    /// The answer to "Keep the saved password for the new address?".
    fn confirm_catalog_keep(
        &mut self,
        id: String,
        end: Endpoint,
        then: Option<AfterPassword>,
        prompt_on_no: bool,
        answer: Confirm,
    ) -> Vec<Effect> {
        let Some(server) = self.catalog_server(&id).cloned() else {
            return self.catalog_unknown(&id);
        };
        match answer {
            Confirm::Repeat => {
                let name_id = id.clone();
                self.catalog_servers.question = Some(Question::Keep {
                    id,
                    end,
                    then,
                    prompt_on_no,
                });
                let q = self.catalog_keep_question(&name_id, end);
                self.ask(&q);
                return vec![Effect::Redraw];
            }
            Confirm::Yes => {
                if end == Endpoint::Sync && self.catalog_servers.same_login_lost.remove(&id) {
                    // The reader's own answer, here: sync signs in with
                    // the catalog's password again.
                    let id_owned = id.clone();
                    let _ = self.update_settings(|s| {
                        if let Some(server) = s.catalogs.servers.get_mut(&id_owned) {
                            server.sync_same_login = true;
                        }
                    });
                }
            }
            Confirm::No => {
                let name = server.display_name(&id).to_owned();
                if end == Endpoint::Sync && self.catalog_servers.same_login_lost.remove(&id) {
                    // The catalog's password stays the catalog's; "same
                    // sign-in" stays off and sync asks for its own.
                    let m = self.msg_args("position-sync-own-password", &args!["server" => name]);
                    self.tell(&m);
                } else {
                    // Nothing the reader did not ask to lose: the saved
                    // password stays saved, the address stays held, and
                    // nothing is sent to it until the reader edits the
                    // server or forgets the password.
                    let host = self.catalog_host_said(&id, end);
                    let m = self.msg_args(
                        "catalog-keep-held",
                        &args!["server" => name, "host" => host],
                    );
                    self.tell(&m);
                    return vec![Effect::Redraw];
                }
            }
        }
        self.catalog_write_print(&id, end);
        if prompt_on_no && self.catalog_password(&id, end).is_none() {
            return self.catalog_prompt_password(&id, end, then);
        }
        match then {
            Some(then) => then(self, &id, end),
            None => vec![Effect::Redraw],
        }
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

    /// The password held for server `id`'s `end`, if any: this session's,
    /// else the remembered one. None while the address no longer matches
    /// the one the password was saved for, after Sign out, and after the
    /// server refused it.
    // Called by the lanes that connect (browsing, downloads, sync).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn catalog_password(&self, id: &str, end: Endpoint) -> Option<Secret> {
        let server = self.catalog_server(id)?;
        if !self.catalog_origin_ok(id, end) {
            return None;
        }
        self.catalog_secret(&end.password_account(id, server))
            .map(|p| Secret::new(p.reveal()))
    }

    /// The password the quiet check may send for server `id`'s catalog
    /// (Part G): only a remembered one, read from the store now. None
    /// when "Remember the password" is off, when this session holds one
    /// for it (asked each time, or typed and not yet proven), after Sign
    /// out or a refusal, while the address no longer matches its
    /// fingerprint, and when the store does not answer (fail closed).
    pub(crate) fn catalog_remembered_password(&self, id: &str) -> Option<Secret> {
        let server = self.catalog_server(id)?;
        if !server.remember_password || !self.catalog_origin_ok(id, Endpoint::Catalog) {
            return None;
        }
        let account = Endpoint::Catalog.password_account(id, server);
        let s = &self.catalog_servers;
        if s.session.contains_key(&account)
            || s.stored_unused.contains(&account)
            || s.unproven.contains(&account)
        {
            return None;
        }
        self.catalog_store_secret(&account)
            .map(|p| Secret::new(p.reveal()))
    }

    /// The server refused the password for server `id`'s `end`: one held
    /// for this session is dropped and never remembered; a remembered one
    /// is not used again in this session (it is not deleted without
    /// asking, B2: Forget a saved password does that). "Signed in as" goes.
    // Called by the lanes that connect (browsing, downloads, sync).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn catalog_password_refused(&mut self, id: &str, end: Endpoint) {
        let Some(server) = self.catalog_server(id) else {
            return;
        };
        let account = end.password_account(id, server);
        let s = &mut self.catalog_servers;
        s.session.remove(&account);
        s.unproven.remove(&account);
        if self.catalog_store_secret(&account).is_some() {
            self.catalog_servers.stored_unused.insert(account);
        }
        self.catalog_servers.signed_in.remove(&(id.to_owned(), end));
        self.catalog_bump(id);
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
        let server = self.catalog_server(id).ok_or(ConfigProblem::Unknown)?;
        if !self.catalog_origin_ok(id, end) {
            return Err(ConfigProblem::AddressChanged);
        }
        let address = self.catalog_address(id, end)?;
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
        Arc::clone(self.catalog_servers.gates.entry(id.to_owned()).or_default())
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
        // Position sync's requests, waiting sends and questions made at
        // the old number go, unsent and unasked.
        self.position_sync_epoch_moved(id);
    }

    /// Saves what `client`, of server `id`'s `end`, learned: Digest used
    /// (kept across runs, so a weaker sign-in is refused later), and a
    /// sign-in that worked, so a row may say "Signed in as" (R9).
    // Called by the lanes that connect (browsing, downloads, sync).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn catalog_learned(&mut self, id: &str, end: Endpoint, client: &Client) {
        // An answer from an address the server no longer has (a request
        // under way while an import moved it): nothing learned there
        // speaks for the new one.
        if !self.catalog_origin_ok(id, end) {
            return;
        }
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

    /// Notes that a sign-in to server `id`'s `end` worked in this session;
    /// a password typed with "Remember" on is kept in the store now that
    /// it is proven.
    pub(crate) fn catalog_mark_signed_in(&mut self, id: &str, end: Endpoint) {
        let user = self.catalog_user(id, end);
        if user.is_empty() {
            return;
        }
        self.catalog_servers
            .signed_in
            .insert((id.to_owned(), end), user);
        let Some(server) = self.catalog_server(id) else {
            return;
        };
        let account = end.password_account(id, server);
        if self.catalog_servers.unproven.remove(&account)
            && let Some(p) = self.catalog_servers.session.get(&account).cloned()
            && !self.catalog_keep_secret(&account, p, true)
        {
            let name = self.catalog_server_name(id);
            let m = self.msg_args("catalog-secret-session-only", &args!["server" => name]);
            self.warn(&m);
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
        // Downloads: its queue goes, its books and their record stay.
        self.catalog_downloads_forget(id);
        // Browsing: the open server with its pages and sign-in, and its
        // saved place. A question or prompt has the screen: no list to
        // show again.
        let _ = self.catalog_server_forgotten(id);
        // Position sync: its places waiting and the books' choices of it.
        self.position_sync_forget_server(id);
        // The quiet check's record of what it saw (crate::catalog_check).
        self.catalog_check_forget(id);
    }

    // ----- Asking for a password -------------------------------------------

    /// Asks for server `id`'s password for `end`, masked; `then` runs once
    /// it is held. With "Remember" on it is held for this session until a
    /// sign-in with it works ([`App::catalog_mark_signed_in`]), and kept
    /// in the store then; else for this session only. For an address that
    /// no longer matches the one saved, asks first whether to keep the
    /// saved password ([`App::catalog_accept_address`]).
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
        self.catalog_check_origins();
        if !self.catalog_origin_ok(id, end) {
            return self.catalog_keep_or_accept(id, end, then, true);
        }
        self.catalog_prompt_password(id, end, then)
    }

    /// The masked prompt for server `id`'s `end` password.
    fn catalog_prompt_password(
        &mut self,
        id: &str,
        end: Endpoint,
        then: Option<AfterPassword>,
    ) -> Vec<Effect> {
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

    /// Escape at the password prompt: nothing was typed, and what waited
    /// on it does not run.
    pub(crate) fn catalog_password_cancelled(&mut self) {
        self.catalog_servers.asking = None;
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
        if server.remember_password && credentials::has_store() {
            // Kept in the store only once a sign-in with it works: a
            // password the server refuses is never remembered.
            let s = &mut self.catalog_servers;
            s.stored_unused.remove(&account);
            s.session.insert(account.clone(), password);
            s.unproven.insert(account);
        } else {
            self.catalog_keep_secret(&account, password, false);
            if server.remember_password {
                let name = server.display_name(&ask.id).to_owned();
                let m = self.msg_args("catalog-password-no-store", &args!["server" => name]);
                self.warn(&m);
            }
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

    /// A server's row, in this module's lists and browsing's servers list
    /// alike: its name, and its catalog's host when it has one; then
    /// "Signed in as reader" only after a sign-in worked in this session
    /// (R9), or "Position sync only" for a server with no catalog. Never
    /// an address: a secret one holds a key.
    pub(crate) fn catalog_server_row(&self, id: &str) -> String {
        let name = self.catalog_server_name(id);
        let mut row = match self.catalog_address(id, Endpoint::Catalog) {
            Ok(a) => self.msg_args(
                "catalog-server-row",
                &args!["server" => name, "host" => a.host()],
            ),
            Err(_) => name,
        };
        let Some(server) = self.catalog_server(id) else {
            return row;
        };
        let sync_only = !server.has_catalog() && server.has_sync();
        let end = if sync_only {
            Endpoint::Sync
        } else {
            Endpoint::Catalog
        };
        if let Some(user) = self.catalog_signed_in_as(id, end) {
            row.push_str(". ");
            row.push_str(&self.msg_args("catalog-signed-in", &args!["user" => user]));
        }
        if sync_only {
            row.push_str(". ");
            row.push_str(&self.msg("name-catalog-sync-only"));
            row.push('.');
        }
        row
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
        // The form opens on what stands for the address as it is now.
        self.catalog_check_origins();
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
                // Browsing drops the open server and its sign-in.
                let _ = self.catalog_server_changed(id);
                if a.is_err() || b.is_err() {
                    let m = self.msg_args("catalog-password-not-removed", &args!["server" => name]);
                    self.error(&m);
                    return vec![Effect::Redraw];
                }
                let m_id = if a == Ok(true) || b == Ok(true) {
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
                let mut had_session = false;
                let mut held_back = false;
                for account in [catalog, sync] {
                    let s = &mut self.catalog_servers;
                    had_session |= s.session.remove(&account).is_some();
                    s.unproven.remove(&account);
                    // The remembered password is not used again in this
                    // session; it stays in the store.
                    if credentials::stored_catalog_secret(&account).is_some() {
                        held_back |= s.stored_unused.insert(account);
                    }
                }
                let was_in = self.catalog_servers.signed_in.keys().any(|(s, _)| s == id);
                self.catalog_servers
                    .signed_in
                    .retain(|(sid, _), _| sid != id);
                self.catalog_bump(id);
                // Browsing drops the open server and its sign-in.
                let _ = self.catalog_server_changed(id);
                let m_id = if held_back {
                    "catalog-signed-out-saved-unused"
                } else if had_session || was_in {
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
        let own_folder = self
            .catalog_server(id)
            .is_some_and(|s| !s.folder.trim().is_empty());
        // Nothing waiting on it may bring it back (a save's test, a
        // question, a password prompt, a file to write).
        let s = &mut self.catalog_servers;
        if s.saving.as_ref().is_some_and(|w| w.id() == id)
            && let Some(w) = s.saving.take()
        {
            w.stop();
        }
        let waits_on_it = match &s.question {
            Some(Question::Save(q)) => q.id() == id,
            Some(Question::Keep { id: qid, .. }) => qid == id,
            _ => false,
        };
        if waits_on_it {
            s.question = None;
        }
        if s.asking.as_ref().is_some_and(|a| a.id == id) {
            s.asking = None;
        }
        if s.export.as_deref() == Some(id) {
            s.export = None;
        }
        let id_owned = id.to_owned();
        if let Err(e) = self.update_settings(|s| {
            s.catalogs.servers.remove(&id_owned);
        }) {
            log::warn!("catalog server not forgotten: {e}");
            let m = self.msg("catalog-reason-not-saved");
            self.error(&m);
            return;
        }
        // Its books stay in a folder of the reader's choosing: the id is
        // not used again (R3).
        if own_folder {
            self.catalog_retire(id);
        }
        let cleared = self.catalog_clear_id(id);
        self.catalog_forget_server_data(id);
        let m = self.msg_args(
            "catalog-forgotten",
            &args!["server" => name.as_str(), "folder" => folder],
        );
        self.tell(&m);
        if cleared.is_err() {
            let m = self.msg_args("catalog-forgotten-secret-kept", &args!["server" => name]);
            self.error(&m);
        }
    }

    /// The file listing the ids of forgotten servers whose books stayed
    /// in a folder of the reader's choosing.
    fn catalog_retired_file(&self) -> Option<PathBuf> {
        self.paths
            .as_ref()
            .map(|p| p.data_dir.join(CATALOG_RETIRED_IDS_FILE))
    }

    /// The retired ids ([`App::catalog_retired_file`]).
    fn catalog_retired(&self) -> BTreeSet<String> {
        self.catalog_retired_file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .map(|text| {
                text.lines()
                    .map(str::trim)
                    .filter(|l| catalog_server_id_ok(l))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Adds `id` to the retired ids.
    fn catalog_retire(&mut self, id: &str) {
        let Some(file) = self.catalog_retired_file() else {
            return;
        };
        let mut ids = self.catalog_retired();
        if !ids.insert(id.to_owned()) {
            return;
        }
        let mut text = String::new();
        for id in &ids {
            text.push_str(id);
            text.push('\n');
        }
        if let Err(e) = textweaver_store::atomic_write(&file, text.as_bytes()) {
            log::warn!("retired catalog server ids not saved: {e}");
        }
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
            Question::Save(q) => self.confirm_catalog_save(*q, answer),
            Question::Keep {
                id,
                end,
                then,
                prompt_on_no,
            } => self.confirm_catalog_keep(id, end, then, prompt_on_no, answer),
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
        let key_left_out = server.address_is_secret || server.sync_address_is_secret;
        let body = catalog_server_file_text(server);
        match textweaver_store::atomic_write(&path, body.as_bytes()) {
            Ok(()) => {
                let m = self.msg_args(
                    "catalog-exported",
                    &args!["server" => name, "file" => path.display().to_string()],
                );
                self.tell(&m);
                if key_left_out {
                    let m = self.msg("catalog-exported-without-key");
                    self.tell(&m);
                }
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
    /// and hyphens, unique. Never one under which anything remains (R3): a
    /// saved server, a folder of downloads, a forgotten server's folder of
    /// the reader's choosing, or a secret in the credential store or this
    /// session.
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
        let retired = self.catalog_retired();
        let taken = |id: &str| {
            self.settings.catalogs.servers.contains_key(id)
                || retired.contains(id)
                || self.catalog_id_has_secrets(id)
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
