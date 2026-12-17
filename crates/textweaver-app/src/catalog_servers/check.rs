//! Saving the server form (A2, B3, B4, R9): the server is tested before
//! it is saved, on a thread of its own, with what the form holds and
//! nothing saved yet. The catalog's first page is fetched and read; for
//! position sync, its sign-in check (`users/auth`) is asked with the
//! user name and key. A question the test meets is asked once and its
//! answer kept with the server:
//!
//! - signing in without encryption (catalog or sync, B3);
//! - "Is this server on your own network?" (B4), a yes that is never the
//!   yes to links into the home network;
//! - no answer over `https` to an address typed with no scheme: try
//!   `http`?
//!
//! A test that fails says why in words, and asks "Save NAME without a
//! working test? y or n": No opens the form again where it went wrong.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use textweaver_catalog::kosync::{self, Checked, Route, UserKey};
use textweaver_catalog::{CatalogError, Context, NotCatalog, SecretPrefix, parse_page};
use textweaver_components::credentials;
use textweaver_lexicon::args;
use textweaver_store::catalog_settings::credential_accounts;

use super::form::{Draft, Origin, ServerForm};
use super::typed::{self, Typed, key_at};
use super::{Endpoint, Question};
use crate::app::App;
use crate::catalog_http::{
    Cancel, Client, Credentials, Failure, Gate, Kind, Reason, Request, Secret, ServerConfig,
};
use crate::command::{Confirm, Effect};

/// The longest title of a test's page said, in characters.
const TITLE_SAID_MAX: usize = 80;

/// What the server form's save is waiting on.
pub(crate) struct Saving {
    id: String,
    form: ServerForm,
    draft: Draft,
    /// The test's answer, from its thread.
    rx: Receiver<Outcome>,
    /// Escape stops the test.
    cancel: Cancel,
}

impl std::fmt::Debug for Saving {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Saving(hidden)")
    }
}

impl Saving {
    /// The id the save is for.
    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    /// Stops the test; its answer is never read.
    pub(crate) fn stop(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

impl SaveQuestion {
    /// The id the save is for.
    pub(crate) fn id(&self) -> &str {
        &self.id
    }
}

/// A question asked while saving the form; the save waits for it.
pub(crate) struct SaveQuestion {
    kind: SaveAsk,
    id: String,
    form: ServerForm,
    draft: Draft,
}

impl std::fmt::Debug for SaveQuestion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SaveQuestion").field(&self.kind).finish()
    }
}

/// Which question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SaveAsk {
    /// This address's origin changed and no new password was typed for
    /// it: keep the saved one?
    KeepPassword(Endpoint),
    /// "Same sign-in" on for a sync address on another host: send the
    /// catalog password there too?
    SameLogin,
    /// Sign in to this address without encryption?
    PlainHttp(Endpoint),
    /// Is this server on your own network?
    Home(Endpoint),
    /// No answer over https to an address typed with no scheme: try
    /// http?
    TryHttp(Endpoint),
    /// Save without a working test? No opens the form again there.
    Untested(Endpoint),
    /// The quiet check turned on: may textweaver contact the server by
    /// itself (Part G)?
    CheckNew,
}

impl SaveQuestion {
    /// Which question, for the command line (crate::catalog_cli).
    pub(crate) fn cli_question(&self) -> crate::catalog_cli::CliQuestion {
        use crate::catalog_cli::CliQuestion as Q;
        match self.kind {
            SaveAsk::KeepPassword(_) => Q::KeepPassword,
            SaveAsk::SameLogin => Q::SameSignIn,
            SaveAsk::PlainHttp(end) => Q::PlainHttp {
                sync: end == Endpoint::Sync,
            },
            SaveAsk::Home(end) => Q::Home {
                sync: end == Endpoint::Sync,
            },
            SaveAsk::TryHttp(_) => Q::TryHttp,
            SaveAsk::Untested(_) => Q::SaveUntested,
            SaveAsk::CheckNew => Q::CheckNew,
        }
    }
}

/// What an address the form moved needs before the save goes on.
enum KeepNeed {
    /// Nothing: not moved, already answered, or a password typed for it.
    No,
    /// A password is held for it: "Keep the saved password?".
    Ask,
    /// None could be read for this account: made sure there is none.
    Unseen(String),
}

/// How a test ended.
enum Outcome {
    /// Every address answered as it should.
    Passed {
        title: String,
        catalog_signed_in: bool,
        sync_signed_in: bool,
        digest: bool,
        sync_digest: bool,
    },
    /// An address did not.
    Failed(Endpoint, Problem),
}

/// Why a test failed.
enum Problem {
    Client(Failure),
    NotCatalog(CatalogError),
    /// Position sync refused its sign-in; `true` when the catalog had just
    /// accepted the same password ("same sign-in").
    SyncRefused(bool),
    Sync(kosync::Reason),
}

/// What the test thread needs for one address.
struct Probe {
    config: ServerConfig,
    prefer_json: bool,
    /// Position sync's user name and key, for its sign-in check.
    sync_sign_in: Option<(String, UserKey)>,
}

impl App {
    /// Saving the checked form. A new server's id is cleared of anything
    /// kept under it first (R3); the save fails in words when it cannot
    /// be. For an edited server, asks first when an address's origin
    /// changed and a password is saved for it; then tests.
    pub(crate) fn catalog_begin_save(&mut self, form: ServerForm, mut draft: Draft) -> Vec<Effect> {
        let id = match &form.origin {
            Origin::Edit(id) => {
                // A table from a file or a hand edit, with an id of its
                // choosing and no address of this computer's own: nothing
                // kept under that id is its (R3).
                let foreign = self
                    .catalog_server(id)
                    .is_some_and(|s| s.catalog_origin.is_empty() && s.sync_origin.is_empty());
                if foreign && self.catalog_clear_id(id).is_err() {
                    let m = self.msg_args(
                        "catalog-add-not-cleared",
                        &args!["server" => draft.server.name.as_str()],
                    );
                    self.error(&m);
                    return self.catalog_form_reopen(form);
                }
                id.clone()
            }
            _ => {
                let id = self.catalog_new_id(&draft.server.name);
                if self.catalog_clear_id(&id).is_err() {
                    let m = self.msg_args(
                        "catalog-add-not-cleared",
                        &args!["server" => draft.server.name.as_str()],
                    );
                    self.error(&m);
                    return self.catalog_form_reopen(form);
                }
                id
            }
        };
        // A kept secret address that cannot be read now (a locked or
        // missing credential store): nothing about it can be checked, so
        // nothing is saved (fail closed).
        for (keep, end) in [
            (draft.keep_catalog_secret, Endpoint::Catalog),
            (draft.keep_sync_secret, Endpoint::Sync),
        ] {
            if keep
                && self
                    .catalog_secret_for_test(&end.address_account(&id))
                    .is_none()
            {
                let m = self.msg_args(
                    "catalog-secret-unreadable",
                    &args!["server" => draft.server.name.as_str()],
                );
                self.error(&m);
                return self.catalog_form_reopen_at(form, end);
            }
        }
        if !draft.turned_off.is_empty() {
            let what = std::mem::take(&mut draft.turned_off).join(", ");
            let m = self.msg_args("catalog-form-consents-off", &args!["what" => what]);
            self.tell(&m);
        }
        self.catalog_ask_keep_or_test(id, form, draft)
    }

    /// Asks "Keep the saved password?" for each address whose origin the
    /// form changed, once each, then tests.
    fn catalog_ask_keep_or_test(
        &mut self,
        id: String,
        form: ServerForm,
        draft: Draft,
    ) -> Vec<Effect> {
        if matches!(form.origin, Origin::Edit(_)) {
            for end in [Endpoint::Catalog, Endpoint::Sync] {
                match self.catalog_keep_needed(&id, &form, &draft, end) {
                    KeepNeed::No => {}
                    KeepNeed::Ask => {
                        let q = self.catalog_keep_ask_text(&id, &draft, end);
                        return self.catalog_save_ask(
                            SaveAsk::KeepPassword(end),
                            id,
                            form,
                            draft,
                            &q,
                        );
                    }
                    KeepNeed::Unseen(account) => {
                        // No password could be read for it: one may still
                        // be kept where the store did not answer. It is
                        // removed before the new address is saved, or the
                        // save stops (fail closed).
                        if self.catalog_drop_secret(&account).is_err() {
                            let m = self.msg_args(
                                "catalog-store-unanswered",
                                &args!["server" => draft.server.name.as_str()],
                            );
                            self.error(&m);
                            return self.catalog_form_reopen_at(form, end);
                        }
                    }
                }
            }
        }
        if self.catalog_same_login_needed(&id, &form, &draft) {
            let q = self.catalog_same_login_ask_text(&id, &draft);
            return self.catalog_save_ask(SaveAsk::SameLogin, id, form, draft, &q);
        }
        // Turning the quiet check on asks once, last: the answer goes
        // straight on to the test (Part G). Only a yes given in this app
        // for this address counts as asked.
        let had_check = matches!(form.origin, Origin::Edit(_))
            && form.base.check_new
            && self.catalog_check_consented(&id);
        if draft.server.check_new && !had_check && !draft.check_yes {
            let q = self.catalog_check_ask_text(&draft);
            return self.catalog_save_ask(SaveAsk::CheckNew, id, form, draft, &q);
        }
        self.catalog_test(id, form, draft)
    }

    /// "Let textweaver contact Home shelf by itself? y or n", with the
    /// hours between checks.
    fn catalog_check_ask_text(&self, draft: &Draft) -> String {
        let name = draft.server.name.as_str();
        let hours = self.settings.catalogs.check_hours.max(1);
        self.msg_args(
            "catalog-check-ask",
            &args!["server" => name, "hours" => hours],
        )
    }

    /// True when "same sign-in" is on for a sync address on another host
    /// than the catalog, and the reader has not said yes to it in this app
    /// for that address: from a file, a new server, or a switch turned on
    /// or an address moved in the form, the catalog password never goes
    /// there unasked.
    fn catalog_same_login_needed(&self, id: &str, form: &ServerForm, draft: &Draft) -> bool {
        // A Yes to "Use the saved password for sync?" answered it already.
        if !draft.server.sync_same_login || draft.asked_same_login || draft.asked_keep[1] {
            return false;
        }
        // With no catalog address, the password typed is sync's own; with
        // no sync address, nothing goes to sync.
        let has_catalog = draft.catalog.is_some() || draft.keep_catalog_secret;
        let has_sync = draft.sync.is_some() || draft.keep_sync_secret;
        if !has_catalog || !has_sync {
            return false;
        }
        // Either address that cannot be read or parsed now: asked (fail
        // closed), never taken as the same host.
        let print = |end| {
            self.catalog_test_address(id, draft, end)
                .and_then(|t| typed::origin_print(&t.address))
        };
        let (Some(sync), Some(catalog)) = (print(Endpoint::Sync), print(Endpoint::Catalog)) else {
            return true;
        };
        if catalog == sync {
            return false;
        }
        // Given before, in this app, for this sync address and this
        // catalog address: the saved prints say so.
        let base = &form.base;
        let given = matches!(form.origin, Origin::Edit(_))
            && base.sync_same_login
            && base.sync_origin.strip_suffix(super::SAME_LOGIN_MARK) == Some(sync.as_str())
            && base.catalog_origin == catalog;
        !given
    }

    /// "Send the catalog password to sync too?", naming the sync host
    /// only.
    fn catalog_same_login_ask_text(&self, id: &str, draft: &Draft) -> String {
        let host = self
            .catalog_test_address(id, draft, Endpoint::Sync)
            .map(|t| t.host())
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| draft.server.name.clone());
        self.msg_args("position-sync-same-login-ask", &args!["host" => host])
    }

    /// What `end` needs when its origin changes with this save, no
    /// password was typed for it and the reader has not answered yet: the
    /// question when a saved one would be sent to it, else a check that
    /// none is kept where the store could not answer. The origin it is
    /// compared with is the one the saved password was given for: the
    /// fingerprint, else the address before the edit.
    fn catalog_keep_needed(
        &self,
        id: &str,
        form: &ServerForm,
        draft: &Draft,
        end: Endpoint,
    ) -> KeepNeed {
        let (asked, typed_password) = match end {
            Endpoint::Catalog => (draft.asked_keep[0], draft.password.is_some()),
            Endpoint::Sync if draft.server.sync_same_login => {
                (draft.asked_keep[1], draft.password.is_some())
            }
            Endpoint::Sync => (draft.asked_keep[1], draft.sync_password.is_some()),
        };
        if asked || typed_password {
            return KeepNeed::No;
        }
        let [catalog_account, _, sync_account, _] = credential_accounts(id);
        let account = match end {
            Endpoint::Sync if !draft.server.sync_same_login => sync_account,
            _ => catalog_account,
        };
        let Some(new) = self.catalog_test_address(id, draft, end) else {
            return KeepNeed::No;
        };
        let new = typed::origin_print(&new.address);
        let base = &form.base;
        let (print, secret, text) = match end {
            Endpoint::Catalog => (&base.catalog_origin, base.address_is_secret, &base.catalog),
            Endpoint::Sync => (&base.sync_origin, base.sync_address_is_secret, &base.sync),
        };
        let old = if print.is_empty() {
            if secret {
                self.catalog_secret_for_test(&end.address_account(id))
                    .and_then(|a| typed::origin_print(a.expose()))
            } else {
                typed::origin_print(text.trim())
            }
        } else {
            // The address part: "same sign-in" is the form's own choice.
            Some(
                print
                    .strip_suffix(super::SAME_LOGIN_MARK)
                    .unwrap_or(print)
                    .to_owned(),
            )
        };
        // An address whose origin cannot be read counts as moved.
        if new.is_some() && new == old {
            return KeepNeed::No;
        }
        if self.catalog_secret_held(&account) {
            KeepNeed::Ask
        } else {
            KeepNeed::Unseen(account)
        }
    }

    /// "Keep the saved password for HOST?" for `end`, naming the new
    /// address by its host only, and the server.
    fn catalog_keep_ask_text(&self, id: &str, draft: &Draft, end: Endpoint) -> String {
        let m_id = match end {
            Endpoint::Catalog => "catalog-keep-password-ask",
            // Yes sends the catalog password, as a key.
            Endpoint::Sync if draft.server.sync_same_login => "position-sync-keep-catalog-ask",
            // No forgets sync's own.
            Endpoint::Sync => "position-sync-keep-password-ask",
        };
        let host = self
            .catalog_test_address(id, draft, end)
            .map(|t| t.host())
            .unwrap_or_default();
        self.msg_args(
            m_id,
            &args!["server" => draft.server.name.as_str(), "host" => host],
        )
    }

    /// The plain HTTP question for `end`: of the key, when a key in the
    /// address is what would cross the network, else of the password.
    fn catalog_plain_ask_text(&self, id: &str, draft: &Draft, end: Endpoint) -> String {
        let key_only = self
            .catalog_test_address(id, draft, end)
            .is_some_and(|t| t.secret)
            && self.catalog_test_password(id, draft, end).is_none();
        let m_id = match (end, key_only) {
            (_, true) => "catalog-plain-http-key-ask",
            (Endpoint::Catalog, false) => "catalog-plain-http-ask",
            (Endpoint::Sync, false) => "position-sync-plain-http-ask",
        };
        self.msg_args(m_id, &args!["server" => draft.server.name.as_str()])
    }

    /// True when a secret is held for `account`, here or in the store.
    pub(super) fn catalog_secret_held(&self, account: &str) -> bool {
        self.catalog_servers.session.contains_key(account)
            || credentials::stored_catalog_secret(account).is_some()
    }

    fn catalog_save_ask(
        &mut self,
        kind: SaveAsk,
        id: String,
        form: ServerForm,
        draft: Draft,
        question: &str,
    ) -> Vec<Effect> {
        self.catalog_servers.question = Some(Question::Save(Box::new(SaveQuestion {
            kind,
            id,
            form,
            draft,
        })));
        self.ask(question);
        vec![Effect::Redraw]
    }

    /// The password to test with for `end`: typed in the form, else held.
    fn catalog_test_password(&self, id: &str, draft: &Draft, end: Endpoint) -> Option<Secret> {
        let typed = match end {
            Endpoint::Sync if !draft.server.sync_same_login => draft.sync_password.as_ref(),
            _ => draft.password.as_ref(),
        };
        if let Some(p) = typed {
            return Some(Secret::new(p.reveal()));
        }
        let [catalog, _, sync, _] = credential_accounts(id);
        // No to keeping the password for a new address: none is sent.
        let account = match end {
            Endpoint::Sync if !draft.server.sync_same_login => {
                if draft.forget_sync_password {
                    return None;
                }
                sync
            }
            _ if draft.forget_password => return None,
            _ => catalog,
        };
        self.catalog_secret_for_test(&account)
    }

    /// The secret held for `account`, as everything else takes it: never a
    /// saved one held back after Sign out or a refusal.
    fn catalog_secret_for_test(&self, account: &str) -> Option<Secret> {
        self.catalog_secret(account)
            .map(|p| Secret::new(p.reveal()))
    }

    /// The address to test for `end`: typed, else the kept secret one.
    fn catalog_test_address(&self, id: &str, draft: &Draft, end: Endpoint) -> Option<Typed> {
        let (typed, keep) = match end {
            Endpoint::Catalog => (&draft.catalog, draft.keep_catalog_secret),
            Endpoint::Sync => (&draft.sync, draft.keep_sync_secret),
        };
        if let Some(t) = typed {
            return Some(Typed {
                address: t.address.clone(),
                guessed_scheme: t.guessed_scheme,
                user: None,
                password: None,
                secret: t.secret,
                key_segment: t.key_segment,
            });
        }
        if !keep {
            return None;
        }
        let address = self.catalog_secret_for_test(&end.address_account(id))?;
        let key_segment = match end {
            Endpoint::Catalog => draft.server.key_segment,
            Endpoint::Sync => draft.server.sync_key_segment,
        };
        Some(Typed {
            address: address.expose().to_owned(),
            guessed_scheme: false,
            user: None,
            password: None,
            secret: true,
            key_segment,
        })
    }

    /// The client's settings for testing `end` with the draft.
    fn catalog_probe(&self, id: &str, draft: &Draft, end: Endpoint) -> Option<Probe> {
        let typed = self.catalog_test_address(id, draft, end)?;
        let address = typed.client_address().ok()?;
        let s = &draft.server;
        let mut config = ServerConfig::new(id, address);
        if typed.secret {
            config.key = key_at(&typed.address, typed.key_segment);
        }
        let user = match end {
            Endpoint::Sync if !s.sync_same_login => s.sync_username.clone(),
            _ => s.username.clone(),
        };
        let password = self.catalog_test_password(id, draft, end);
        let mut sync_sign_in = None;
        if let Some(p) = &password
            && !user.is_empty()
        {
            config.credentials = Credentials::new(user.clone(), p.clone());
            if end == Endpoint::Sync {
                sync_sign_in = UserKey::from_password(p.expose()).map(|k| (user.clone(), k));
            }
        }
        match end {
            Endpoint::Catalog => {
                config.home |= s.home;
                config.plain_http_allowed = s.plain_http_allowed;
                config.digest_used = s.digest_used;
            }
            Endpoint::Sync => {
                config.home |= s.sync_home;
                config.plain_http_allowed = s.sync_plain_http_allowed;
                config.digest_used = s.sync_digest_used;
                config.basic_first = s.sync_basic;
            }
        }
        let ca = s.ca_file.trim();
        config.ca_file = (!ca.is_empty()).then(|| std::path::PathBuf::from(ca));
        config.gap = std::time::Duration::from_millis(u64::from(s.gap_ms));
        Some(Probe {
            config,
            prefer_json: s.prefer_json,
            sync_sign_in,
        })
    }

    /// Starts the test on its own thread; the answer comes back through
    /// [`App::catalog_servers_tick`].
    fn catalog_test(&mut self, id: String, form: ServerForm, draft: Draft) -> Vec<Effect> {
        let catalog = self.catalog_probe(&id, &draft, Endpoint::Catalog);
        let sync = self.catalog_probe(&id, &draft, Endpoint::Sync);
        let gate = self.catalog_gate_for_test(&id);
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel();
        let waker = self.waker_slot();
        let flag = Arc::clone(&cancel);
        let started = std::thread::Builder::new()
            .name("catalog-server-test".into())
            .spawn(move || {
                let outcome = run_test(catalog, sync, &gate, &flag);
                let _ = tx.send(outcome);
                waker.wake();
            });
        if started.is_err() {
            log::warn!("catalog server test not started");
            return self.catalog_save_now(id, draft, None);
        }
        let name = draft.server.name.clone();
        let m = self.msg_args("catalog-testing", &args!["server" => name]);
        self.tell(&m);
        self.catalog_servers.saving = Some(Saving {
            id,
            form,
            draft,
            rx,
            cancel,
        });
        vec![Effect::Redraw]
    }

    /// The gate a test shares with the server's clients: its own, for a
    /// server not yet saved.
    fn catalog_gate_for_test(&mut self, id: &str) -> Arc<Gate> {
        if self.settings.catalogs.servers.contains_key(id) {
            self.catalog_gate(id)
        } else {
            Gate::new()
        }
    }

    /// True while the form's save is testing the server.
    pub(crate) fn catalog_testing(&self) -> bool {
        self.catalog_servers.saving.is_some()
    }

    /// Escape while testing: the test stops.
    pub(crate) fn catalog_stop_test(&mut self) -> Vec<Effect> {
        if let Some(s) = &self.catalog_servers.saving {
            s.cancel.store(true, Ordering::SeqCst);
        }
        vec![Effect::Redraw]
    }

    /// Polled on each tick: the test's answer, when it came.
    pub(crate) fn catalog_servers_tick(&mut self) -> Vec<Effect> {
        let Some(saving) = &self.catalog_servers.saving else {
            return Vec::new();
        };
        let outcome = match saving.rx.try_recv() {
            Ok(o) => o,
            Err(TryRecvError::Empty) => return Vec::new(),
            Err(TryRecvError::Disconnected) => Outcome::Failed(
                Endpoint::Catalog,
                Problem::Client(Failure::Failed(Reason::Other)),
            ),
        };
        let Some(Saving {
            id, form, draft, ..
        }) = self.catalog_servers.saving.take()
        else {
            return Vec::new();
        };
        self.catalog_tested(id, form, draft, outcome)
    }

    fn catalog_tested(
        &mut self,
        id: String,
        form: ServerForm,
        mut draft: Draft,
        outcome: Outcome,
    ) -> Vec<Effect> {
        let name = draft.server.name.clone();
        let (end, problem) = match outcome {
            Outcome::Passed {
                title,
                catalog_signed_in,
                sync_signed_in,
                digest,
                sync_digest,
            } => {
                draft.server.digest_used |= digest;
                draft.server.sync_digest_used |= sync_digest;
                if !title.is_empty() {
                    let m = self.msg_args(
                        "catalog-test-passed",
                        &args!["server" => name.as_str(), "title" => title],
                    );
                    self.tell(&m);
                }
                if sync_signed_in {
                    let m = self.msg_args("position-sync-signed-in", &args!["server" => name]);
                    self.tell(&m);
                }
                let signed = [
                    (Endpoint::Catalog, catalog_signed_in),
                    (Endpoint::Sync, sync_signed_in),
                ];
                return self.catalog_save_now(id, draft, Some(signed));
            }
            Outcome::Failed(end, problem) => (end, problem),
        };
        // The catalog's acceptance speaks for the sync password only when
        // it is the same one.
        let problem = match problem {
            Problem::SyncRefused(true) if !draft.server.sync_same_login => {
                Problem::SyncRefused(false)
            }
            p => p,
        };
        // A refused password is never saved, even by "Save anyway".
        draft.refused = [false; 2];
        if matches!(
            problem,
            Problem::Client(Failure::SignInRefused) | Problem::SyncRefused(_)
        ) {
            draft.refused[usize::from(end == Endpoint::Sync)] = true;
        }
        if matches!(problem, Problem::SyncRefused(true)) && draft.server.sync_same_login {
            // The catalog accepted the password and keeps it; only sync's
            // use of it ends: sync gets a sign-in of its own.
            draft.server.sync_same_login = false;
            if draft.server.sync_username.trim().is_empty() {
                draft.server.sync_username = draft.server.username.clone();
            }
        }
        match problem {
            Problem::Client(Failure::PlainHttpNotAllowed) => {
                let q = self.catalog_plain_ask_text(&id, &draft, end);
                self.catalog_save_ask(SaveAsk::PlainHttp(end), id, form, draft, &q)
            }
            Problem::Client(Failure::PrivateAddress {
                own_server: true,
                host,
            }) => {
                let q = self.msg_args("catalog-home-ask", &args!["host" => host]);
                self.catalog_save_ask(SaveAsk::Home(end), id, form, draft, &q)
            }
            Problem::Client(Failure::Failed(
                Reason::Refused | Reason::Timeout | Reason::Closed | Reason::Unreadable,
            )) if self.catalog_guessed(&draft, end) => {
                let host = self.catalog_typed_host(&draft, end);
                let q = self.msg_args("catalog-try-http-ask", &args!["host" => host]);
                self.catalog_save_ask(SaveAsk::TryHttp(end), id, form, draft, &q)
            }
            Problem::Client(Failure::Stopped) => {
                let m = self.msg("catalog-stopped");
                self.tell(&m);
                self.catalog_form_reopen_at(form, end)
            }
            problem => {
                let why = self.catalog_problem_said(&name, &problem);
                self.warn(&why);
                let q = self.msg_args("catalog-save-untested", &args!["server" => name]);
                self.catalog_save_ask(SaveAsk::Untested(end), id, form, draft, &q)
            }
        }
    }

    fn catalog_guessed(&self, draft: &Draft, end: Endpoint) -> bool {
        let typed = match end {
            Endpoint::Catalog => &draft.catalog,
            Endpoint::Sync => &draft.sync,
        };
        typed
            .as_ref()
            .is_some_and(|t| t.guessed_scheme && t.address.starts_with("https://"))
    }

    fn catalog_typed_host(&self, draft: &Draft, end: Endpoint) -> String {
        match end {
            Endpoint::Catalog => draft.catalog.as_ref(),
            Endpoint::Sync => draft.sync.as_ref(),
        }
        .map(Typed::host)
        .unwrap_or_default()
    }

    /// A failed test in words: fixed sentences, the server's name, never
    /// its address or its words.
    fn catalog_problem_said(&self, name: &str, problem: &Problem) -> String {
        let server = || args!["server" => name];
        match problem {
            Problem::NotCatalog(CatalogError::NotACatalog(NotCatalog::WebPage)) => {
                self.msg_args("catalog-not-a-catalog", &server())
            }
            Problem::NotCatalog(CatalogError::NotACatalog(NotCatalog::LibrarySignIn))
            | Problem::Client(Failure::LibrarySignIn) => {
                self.msg_args("catalog-library-sign-in", &server())
            }
            Problem::NotCatalog(_) => self.msg_args("catalog-test-not-catalog", &server()),
            Problem::SyncRefused(true) => {
                self.msg_args("position-sync-refused-catalog-kept", &server())
            }
            Problem::SyncRefused(false) => self.msg_args("position-sync-refused", &server()),
            Problem::Sync(reason) => {
                let reason = self.msg(reason.message_id());
                self.msg_args(
                    "catalog-unreachable",
                    &args!["server" => name, "reason" => reason],
                )
            }
            Problem::Client(f) => match f {
                Failure::Failed(r) if r.is_certificate() => {
                    let reason = self.msg(r.message_id());
                    self.msg_args(
                        "catalog-certificate-bad",
                        &args!["server" => name, "reason" => reason],
                    )
                }
                Failure::Failed(r) => {
                    let reason = self.msg(r.message_id());
                    self.msg_args(
                        "catalog-unreachable",
                        &args!["server" => name, "reason" => reason],
                    )
                }
                Failure::SignInRefused => self.msg_args("catalog-sign-in-refused", &server()),
                Failure::SignInNeeded(_) => {
                    self.msg_args("catalog-test-password-needed", &server())
                }
                Failure::RedirectToPlain => self.msg_args("catalog-redirect-refused", &server()),
                Failure::DigestUnsupported => {
                    self.msg_args("catalog-digest-unsupported", &server())
                }
                Failure::WeakerSignIn => self.msg_args("catalog-test-weaker-sign-in", &server()),
                Failure::PrivateAddress { host, .. } => {
                    self.msg_args("catalog-test-private-link", &args!["host" => host.as_str()])
                }
                Failure::OtherHostSignIn
                | Failure::SignInUnsupported
                | Failure::KeyElsewhere
                | Failure::AddressRefused
                | Failure::PlainLinkNotAllowed
                | Failure::PlainHttpNotAllowed
                | Failure::LibrarySignIn
                | Failure::Stopped => self.msg_args("catalog-test-refused", &server()),
            },
        }
    }

    /// The form again, at the address that went wrong.
    fn catalog_form_reopen_at(&mut self, mut form: ServerForm, end: Endpoint) -> Vec<Effect> {
        form.focus_on(end);
        self.catalog_form_reopen(form)
    }

    /// The answer to a question asked while saving.
    pub(crate) fn confirm_catalog_save(&mut self, q: SaveQuestion, answer: Confirm) -> Vec<Effect> {
        let SaveQuestion {
            kind,
            id,
            form,
            mut draft,
        } = q;
        if answer == Confirm::Repeat {
            let name = draft.server.name.clone();
            let text = match kind {
                SaveAsk::KeepPassword(end) => self.catalog_keep_ask_text(&id, &draft, end),
                SaveAsk::SameLogin => self.catalog_same_login_ask_text(&id, &draft),
                SaveAsk::PlainHttp(end) => self.catalog_plain_ask_text(&id, &draft, end),
                SaveAsk::Home(end) | SaveAsk::TryHttp(end) => {
                    let host = self.catalog_typed_host(&draft, end);
                    let id = if matches!(kind, SaveAsk::Home(_)) {
                        "catalog-home-ask"
                    } else {
                        "catalog-try-http-ask"
                    };
                    self.msg_args(id, &args!["host" => host])
                }
                SaveAsk::Untested(_) => {
                    self.msg_args("catalog-save-untested", &args!["server" => name])
                }
                SaveAsk::CheckNew => self.catalog_check_ask_text(&draft),
            };
            return self.catalog_save_ask(kind, id, form, draft, &text);
        }
        let yes = answer == Confirm::Yes;
        match kind {
            SaveAsk::KeepPassword(end) => {
                match end {
                    Endpoint::Catalog => {
                        draft.asked_keep[0] = true;
                        draft.forget_password = !yes;
                    }
                    Endpoint::Sync => {
                        draft.asked_keep[1] = true;
                        if !yes && draft.server.sync_same_login {
                            // The catalog's password stays the catalog's;
                            // sync gets a sign-in of its own, with no
                            // password until one is typed.
                            draft.server.sync_same_login = false;
                            draft.server.sync_username = draft.server.username.clone();
                            let m = self.msg_args(
                                "position-sync-own-password",
                                &args!["server" => draft.server.name.as_str()],
                            );
                            self.tell(&m);
                        }
                        draft.forget_sync_password = !yes;
                    }
                }
                self.catalog_ask_keep_or_test(id, form, draft)
            }
            SaveAsk::SameLogin => {
                draft.asked_same_login = true;
                if !yes {
                    // Sync gets a sign-in of its own; the catalog password
                    // goes nowhere but the catalog.
                    draft.server.sync_same_login = false;
                    if draft.server.sync_username.trim().is_empty() {
                        draft.server.sync_username = draft.server.username.clone();
                    }
                    let m = self.msg_args(
                        "position-sync-own-password",
                        &args!["server" => draft.server.name.as_str()],
                    );
                    self.tell(&m);
                }
                self.catalog_ask_keep_or_test(id, form, draft)
            }
            SaveAsk::PlainHttp(end) => {
                if !yes {
                    return self.catalog_untested(id, form, draft, end);
                }
                match end {
                    Endpoint::Catalog => draft.server.plain_http_allowed = true,
                    Endpoint::Sync => draft.server.sync_plain_http_allowed = true,
                }
                self.catalog_test(id, form, draft)
            }
            SaveAsk::Home(end) => {
                if !yes {
                    return self.catalog_untested(id, form, draft, end);
                }
                match end {
                    Endpoint::Catalog => draft.server.home = true,
                    Endpoint::Sync => draft.server.sync_home = true,
                }
                self.catalog_test(id, form, draft)
            }
            SaveAsk::TryHttp(end) => {
                if !yes {
                    return self.catalog_untested(id, form, draft, end);
                }
                let typed = match end {
                    Endpoint::Catalog => draft.catalog.as_mut(),
                    Endpoint::Sync => draft.sync.as_mut(),
                };
                if let Some(t) = typed {
                    t.address = format!("http://{}", &t.address["https://".len()..]);
                    t.guessed_scheme = false;
                    match end {
                        Endpoint::Catalog if !t.secret => draft.server.catalog = t.address.clone(),
                        Endpoint::Sync if !t.secret => draft.server.sync = t.address.clone(),
                        _ => {}
                    }
                }
                self.catalog_test(id, form, draft)
            }
            SaveAsk::Untested(end) => {
                if yes {
                    self.catalog_save_now(id, draft, None)
                } else {
                    self.catalog_form_reopen_at(form, end)
                }
            }
            SaveAsk::CheckNew => {
                draft.check_yes = yes;
                if !yes {
                    draft.server.check_new = false;
                    let m = self.msg_args(
                        "catalog-check-declined",
                        &args!["server" => draft.server.name.as_str()],
                    );
                    self.tell(&m);
                }
                self.catalog_test(id, form, draft)
            }
        }
    }

    /// A No to a question met while testing: save without the test?
    fn catalog_untested(
        &mut self,
        id: String,
        form: ServerForm,
        draft: Draft,
        end: Endpoint,
    ) -> Vec<Effect> {
        let name = draft.server.name.clone();
        let q = self.msg_args("catalog-save-untested", &args!["server" => name]);
        self.catalog_save_ask(SaveAsk::Untested(end), id, form, draft, &q)
    }

    /// Saves the draft: the entry in the settings, the secrets in the
    /// credential store (or this session), and what the test learned.
    fn catalog_save_now(
        &mut self,
        id: String,
        mut draft: Draft,
        signed_in: Option<[(Endpoint, bool); 2]>,
    ) -> Vec<Effect> {
        let name = draft.server.name.clone();
        // A password the server refused is not saved: the server is.
        let mut refused_dropped = false;
        if signed_in.is_none() {
            let catalog_refused =
                draft.refused[0] || (draft.refused[1] && draft.server.sync_same_login);
            if catalog_refused && draft.password.take().is_some() {
                refused_dropped = true;
            }
            if draft.refused[1]
                && !draft.server.sync_same_login
                && draft.sync_password.take().is_some()
            {
                refused_dropped = true;
            }
        }
        let remember = draft.server.remember_password && credentials::has_store();
        let [
            password_account,
            address_account,
            sync_account,
            sync_address_account,
        ] = credential_accounts(&id);
        // Secret addresses first: an entry never points at a missing one.
        let mut secret_kept = false;
        let mut session_only = false;
        let mut not_removed = false;
        for (typed, account) in [
            (draft.catalog.as_ref(), &address_account),
            (draft.sync.as_ref(), &sync_address_account),
        ] {
            match typed {
                Some(t) if t.secret => {
                    // The form refuses an address too long to keep.
                    let Some(p) = credentials::Password::new(&t.address) else {
                        let m = self.msg("catalog-address-too-long");
                        self.error(&m);
                        return vec![Effect::Redraw];
                    };
                    // A secret address is always kept in the store when
                    // there is one: it is needed to reach the server.
                    let stored = self.catalog_keep_secret(account, p, credentials::has_store());
                    secret_kept |= stored;
                    session_only |= !stored && credentials::has_store();
                }
                Some(_) => not_removed |= self.catalog_drop_secret(account).is_err(),
                None => {}
            }
        }
        if draft.catalog.is_none() && !draft.keep_catalog_secret {
            not_removed |= self.catalog_drop_secret(&address_account).is_err();
        }
        if draft.sync.is_none() && !draft.keep_sync_secret {
            not_removed |= self.catalog_drop_secret(&sync_address_account).is_err();
        }
        if draft.forget_password {
            not_removed |= self.catalog_drop_secret(&password_account).is_err();
        }
        if draft.forget_sync_password {
            not_removed |= self.catalog_drop_secret(&sync_account).is_err();
        }
        if let Some(p) = draft.password.take() {
            session_only |= !self.catalog_keep_secret(&password_account, p, remember) && remember;
        }
        if draft.server.sync_same_login {
            not_removed |= self.catalog_drop_secret(&sync_account).is_err();
        } else if let Some(p) = draft.sync_password.take() {
            session_only |= !self.catalog_keep_secret(&sync_account, p, remember) && remember;
        }
        if !remember {
            // "Remember the password" off: each saved password moves to
            // this session and leaves the store.
            for account in [&password_account, &sync_account] {
                if let Some(p) = credentials::stored_catalog_secret(account) {
                    not_removed |= self.catalog_drop_secret(account).is_err();
                    self.catalog_servers.session.insert(account.clone(), p);
                }
            }
        }
        let server = draft.server.clone();
        let id_owned = id.clone();
        if let Err(e) = self.update_settings(|s| {
            s.catalogs.servers.insert(id_owned, server);
        }) {
            log::warn!("catalog server not saved: {e}");
            let m = self.msg("catalog-reason-not-saved");
            self.error(&m);
            return vec![Effect::Redraw];
        }
        // The reader saved these addresses: what was given here is bound
        // to them.
        self.catalog_write_print(&id, Endpoint::Catalog);
        self.catalog_write_print(&id, Endpoint::Sync);
        // The quiet check's yes is kept with the address it was given for.
        self.catalog_check_saved(&id, draft.check_yes);
        self.catalog_bump(&id);
        // Browsing drops the server open under what was there before.
        let _ = self.catalog_server_changed(&id);
        self.catalog_servers
            .signed_in
            .retain(|(sid, _), _| *sid != id);
        if signed_in.is_none() {
            // A saved password the server refused is held back, as
            // browsing holds it back.
            let same = draft.server.sync_same_login;
            if draft.refused[0] || (draft.refused[1] && same) {
                self.catalog_password_refused(&id, Endpoint::Catalog);
            }
            if draft.refused[1] && !same {
                self.catalog_password_refused(&id, Endpoint::Sync);
            }
        }
        if let Some(signed) = signed_in {
            for (end, yes) in signed {
                if yes {
                    self.catalog_mark_signed_in(&id, end);
                }
            }
        }
        let saved = if refused_dropped {
            "catalog-saved-without-password"
        } else if draft.from_file && !self.catalog_secret_held(&credential_accounts(&id)[0]) {
            "catalog-imported"
        } else {
            "catalog-saved"
        };
        let m = self.msg_args(saved, &args!["server" => name.as_str()]);
        self.tell(&m);
        if secret_kept {
            let m = self.msg_args(
                "catalog-secret-address-kept",
                &args!["server" => name.as_str()],
            );
            self.tell(&m);
        }
        if (draft.server.remember_password) && !credentials::has_store() {
            let m = self.msg_args(
                "catalog-password-no-store",
                &args!["server" => name.as_str()],
            );
            self.warn(&m);
        }
        if session_only {
            let m = self.msg_args(
                "catalog-secret-session-only",
                &args!["server" => name.as_str()],
            );
            self.warn(&m);
        }
        if not_removed {
            let m = self.msg_args("catalog-password-not-removed", &args!["server" => name]);
            self.error(&m);
        }
        vec![Effect::Redraw]
    }
}

/// The test itself, off the main thread: the catalog first, then sync.
fn run_test(
    catalog: Option<Probe>,
    sync: Option<Probe>,
    gate: &Arc<Gate>,
    cancel: &Cancel,
) -> Outcome {
    let mut title = String::new();
    let mut catalog_signed_in = false;
    let mut digest = false;
    if let Some(probe) = catalog {
        let prefix = if probe.config.address.is_secret() {
            SecretPrefix::new(&probe.config.address.expose())
        } else {
            None
        };
        let address = probe.config.address.clone();
        let client = match Client::with_gate(probe.config, Arc::clone(gate)) {
            Ok(c) => c,
            Err(f) => return Outcome::Failed(Endpoint::Catalog, Problem::Client(f)),
        };
        let request = Request::page(address, probe.prefer_json).cancel(Arc::clone(cancel));
        let reply = match client.get(&request) {
            Ok(r) => r,
            Err(f) => return Outcome::Failed(Endpoint::Catalog, Problem::Client(f)),
        };
        if let Some(f) = reply.failure() {
            return Outcome::Failed(Endpoint::Catalog, Problem::Client(f));
        }
        let page_address = reply.address.expose();
        let parsed = Context::new(&page_address, prefix.as_ref())
            .and_then(|context| parse_page(&reply.body, &context, reply.content_type.as_deref()));
        match parsed {
            Ok(page) => title = said_title(&page.title),
            Err(e) => return Outcome::Failed(Endpoint::Catalog, Problem::NotCatalog(e)),
        }
        catalog_signed_in = client.signed_in();
        digest = client.digest_used();
    }
    let mut sync_signed_in = false;
    let mut sync_digest = false;
    if let Some(probe) = sync
        && let Some((user, key)) = &probe.sync_sign_in
    {
        let base = probe.config.address.expose();
        let check = Route::Check.address(&base);
        let address = if probe.config.address.is_secret() {
            crate::catalog_http::Address::parse_secret(&Secret::new(check))
        } else {
            crate::catalog_http::Address::parse(&check)
        };
        let Ok(address) = address else {
            return Outcome::Failed(Endpoint::Sync, Problem::Client(Failure::AddressRefused));
        };
        let client = match Client::with_gate(probe.config.clone(), Arc::clone(gate)) {
            Ok(c) => c,
            Err(f) => return Outcome::Failed(Endpoint::Sync, Problem::Client(f)),
        };
        let request = Request::sync(address, Kind::SyncCheck)
            .secret_header(kosync::HEADER_USER, Secret::new(user.clone()))
            .secret_header(kosync::HEADER_KEY, Secret::new(key.expose()))
            .cancel(Arc::clone(cancel));
        match client.get(&request) {
            Ok(reply) => match kosync::read_check(reply.status) {
                Checked::SignedIn => sync_signed_in = true,
                Checked::Refused => {
                    return Outcome::Failed(
                        Endpoint::Sync,
                        Problem::SyncRefused(catalog_signed_in),
                    );
                }
                Checked::Failed(r) => return Outcome::Failed(Endpoint::Sync, Problem::Sync(r)),
            },
            Err(Failure::SignInRefused | Failure::SignInNeeded(_)) => {
                return Outcome::Failed(Endpoint::Sync, Problem::SyncRefused(catalog_signed_in));
            }
            Err(f) => return Outcome::Failed(Endpoint::Sync, Problem::Client(f)),
        }
        sync_digest = client.digest_used();
    }
    Outcome::Passed {
        title,
        catalog_signed_in,
        sync_signed_in,
        digest,
        sync_digest,
    }
}

/// A page's title as said: hidden and control characters out, at most
/// [`TITLE_SAID_MAX`] characters.
fn said_title(title: &str) -> String {
    let clean = textweaver_store::live_source_file::clean_live_text(title);
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    clean.chars().take(TITLE_SAID_MAX).collect()
}
