//! The server form (A2 with R9): one form for adding, editing, a known
//! catalog and a server file, on the shared prompt model as the live
//! source form is, with fields of its own.
//!
//! Each field is a labeled line ("Catalog address, 2 of 11") holding its
//! value; moving to it says the label and the value. Tab and Shift+Tab
//! move between the fields, keeping what was typed; Up and Down change a
//! choice in place; Enter checks every field, tests the server and saves
//! it (crate::catalog_servers::check); Escape cancels and says so. A wrong
//! field is said in words, and the form opens again on it.
//!
//! The fields, in order: name, catalog address, user name, password,
//! remember the password, check quietly for new books, position sync
//! address, sync uses the same sign-in, then the sync user name and sync
//! password when it does not, and "More settings". With More settings on,
//! the advanced part (R9): certificate file, downloads folder, wait between
//! requests, prefer the newer format, include in Search all catalogs, sync
//! match, sync direction, send titles, send the sync password as Basic;
//! and, only for an answer the reader gave before, a switch to take it
//! back: signing in without encryption and being on your own network,
//! each for the catalog and for sync, and Digest remembered.
//!
//! The passwords are secret fields: masked, never echoed, recalled or
//! said, their value said as a count of characters. Left empty when
//! editing, the saved password stays. A secret address (one holding a key)
//! is never put back in its field: the field is empty, said as kept, and
//! left empty it stays as it is.

use std::path::Path;

use textweaver_a11y::Priority;
use textweaver_components::credentials::{self, Password};
use textweaver_lexicon::args;
use textweaver_store::{CatalogServer, SyncDirection, SyncMatch};

use super::typed::{Typed, TypedProblem, read_typed};
use super::{Endpoint, human_use_only};
use crate::app::App;
use crate::command::{Effect, PromptPurpose};

/// The longest server name, in characters: it is said first in every
/// message about the server, and a long one pushes the meaning off a
/// Braille line.
const NAME_MAX_CHARS: usize = 120;

/// One field of the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Name,
    Catalog,
    User,
    Password,
    Remember,
    CheckNew,
    Sync,
    SameLogin,
    SyncUser,
    SyncPassword,
    More,
    CaFile,
    Folder,
    Gap,
    PreferJson,
    SearchAll,
    SyncMatch,
    SyncDirection,
    SendTitles,
    SyncBasic,
    PlainHttp,
    SyncPlainHttp,
    Home,
    SyncHome,
    Digest,
    SyncDigest,
}

impl Field {
    const ALL: [Field; 26] = [
        Field::Name,
        Field::Catalog,
        Field::User,
        Field::Password,
        Field::Remember,
        Field::CheckNew,
        Field::Sync,
        Field::SameLogin,
        Field::SyncUser,
        Field::SyncPassword,
        Field::More,
        Field::CaFile,
        Field::Folder,
        Field::Gap,
        Field::PreferJson,
        Field::SearchAll,
        Field::SyncMatch,
        Field::SyncDirection,
        Field::SendTitles,
        Field::SyncBasic,
        Field::PlainHttp,
        Field::SyncPlainHttp,
        Field::Home,
        Field::SyncHome,
        Field::Digest,
        Field::SyncDigest,
    ];

    fn index(self) -> usize {
        Self::ALL.iter().position(|f| *f == self).unwrap_or(0)
    }

    fn label_id(self) -> &'static str {
        match self {
            Field::Name => "catalog-form-name",
            Field::Catalog => "catalog-form-catalog",
            Field::User => "catalog-form-user",
            Field::Password => "catalog-form-password",
            Field::Remember => "catalog-form-remember",
            Field::CheckNew => "catalog-form-check-new",
            Field::Sync => "catalog-form-sync",
            Field::SameLogin => "catalog-form-same-login",
            Field::SyncUser => "catalog-form-sync-user",
            Field::SyncPassword => "catalog-form-sync-password",
            Field::More => "catalog-form-more",
            Field::CaFile => "catalog-form-ca-file",
            Field::Folder => "catalog-form-folder",
            Field::Gap => "catalog-form-gap",
            Field::PreferJson => "catalog-form-prefer-json",
            Field::SearchAll => "catalog-form-search-all",
            Field::SyncMatch => "catalog-form-sync-match",
            Field::SyncDirection => "catalog-form-sync-direction",
            Field::SendTitles => "catalog-form-send-titles",
            Field::SyncBasic => "catalog-form-sync-basic",
            Field::PlainHttp => "catalog-form-plain-http",
            Field::SyncPlainHttp => "catalog-form-sync-plain-http",
            Field::Home => "catalog-form-home",
            Field::SyncHome => "catalog-form-sync-home",
            Field::Digest => "catalog-form-digest",
            Field::SyncDigest => "catalog-form-sync-digest",
        }
    }

    /// The choice's words, by message id, in order; empty for a field
    /// that is typed.
    fn choices(self) -> &'static [&'static str] {
        match self {
            Field::SyncMatch => &["catalog-form-match-content", "catalog-form-match-file-name"],
            Field::SyncDirection => &[
                "catalog-form-direction-both",
                "catalog-form-direction-receive",
                "catalog-form-direction-send",
            ],
            Field::Remember
            | Field::CheckNew
            | Field::SameLogin
            | Field::More
            | Field::PreferJson
            | Field::SearchAll
            | Field::SendTitles
            | Field::SyncBasic
            | Field::PlainHttp
            | Field::SyncPlainHttp
            | Field::Home
            | Field::SyncHome
            | Field::Digest
            | Field::SyncDigest => &["catalog-form-on", "catalog-form-off"],
            _ => &[],
        }
    }

    fn is_choice(self) -> bool {
        !self.choices().is_empty()
    }

    fn is_secret(self) -> bool {
        matches!(self, Field::Password | Field::SyncPassword)
    }

    fn is_advanced(self) -> bool {
        self.index() >= Field::CaFile.index()
    }
}

/// Where the form came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// Add a server.
    New,
    /// A row of the starter list.
    Known,
    /// A server file, by its cleaned name.
    File(String),
    /// Edit the saved server with this id.
    Edit(String),
}

/// The server form's state.
pub(crate) struct ServerForm {
    /// The entry it started from; keys the form does not show are kept.
    pub(crate) base: CatalogServer,
    values: Vec<String>,
    focus: Field,
    pub(crate) origin: Origin,
}

impl std::fmt::Debug for ServerForm {
    /// The focused field only: the values hold passwords and addresses
    /// that may hold a key, and are never printed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerForm")
            .field("focus", &self.focus)
            .finish_non_exhaustive()
    }
}

impl ServerForm {
    fn value(&self, f: Field) -> &str {
        &self.values[f.index()]
    }

    fn set(&mut self, f: Field, text: String) {
        self.values[f.index()] = text;
    }

    /// Clears both password fields when the form is canceled, so no
    /// password lingers in memory longer than needed. A saved form is
    /// dropped whole once its save ends.
    pub(crate) fn clear_secrets(&mut self) {
        self.set(Field::Password, String::new());
        self.set(Field::SyncPassword, String::new());
    }

    /// The field the form opens again on.
    pub(crate) fn focus_on(&mut self, end: Endpoint) {
        self.focus = match end {
            Endpoint::Catalog => Field::Catalog,
            Endpoint::Sync => Field::Sync,
        };
    }

    /// Fills `field` with `text`, as typing it would: for the command
    /// line's `tw catalog add` (crate::catalog_cli).
    pub(crate) fn fill(&mut self, field: Field, text: &str) {
        self.set(field, text.to_owned());
    }

    /// The focused field's text: what Enter in the form submits.
    pub(crate) fn focused_text(&self) -> String {
        self.value(self.focus).to_owned()
    }
}

/// A row of the starter list (A3).
pub(crate) struct Known {
    /// The row's words.
    pub(crate) row_id: &'static str,
    name: &'static str,
    catalog: &'static str,
    gap_ms: u32,
}

/// The starter list, only where the research confirmed the address (A3,
/// R11). The help rows leave the host, and Kavita's key, to type.
pub(crate) const KNOWN: &[Known] = &[
    Known {
        row_id: "catalog-known-gutenberg",
        name: "Project Gutenberg",
        catalog: "https://www.gutenberg.org/ebooks.opds/",
        gap_ms: 2000,
    },
    Known {
        row_id: "catalog-known-standard-ebooks",
        name: "Standard Ebooks",
        catalog: "https://standardebooks.org/feeds/opds",
        gap_ms: 2000,
    },
    Known {
        row_id: "catalog-known-calibre",
        name: "Calibre",
        catalog: "http://HOST:8080/opds",
        gap_ms: 250,
    },
    Known {
        row_id: "catalog-known-calibre-web",
        name: "Calibre-Web",
        catalog: "http://HOST:8083/opds",
        gap_ms: 250,
    },
    Known {
        row_id: "catalog-known-kavita",
        name: "Kavita",
        catalog: "http://HOST:5000/api/opds/KEY",
        gap_ms: 250,
    },
    Known {
        row_id: "catalog-known-komga",
        name: "Komga",
        catalog: "http://HOST:25600/opds/v1.2/catalog",
        gap_ms: 250,
    },
    Known {
        row_id: "catalog-known-files",
        name: "Book files",
        catalog: "https://HOST/",
        gap_ms: 250,
    },
];

/// The form's fields once checked: the entry to save, and what goes to
/// the credential store.
pub(crate) struct Draft {
    pub(crate) server: CatalogServer,
    /// The catalog address typed, or `None` when none, or a secret one
    /// kept as it was ([`Draft::keep_catalog_secret`]).
    pub(crate) catalog: Option<Typed>,
    pub(crate) sync: Option<Typed>,
    /// Editing a server with a secret address, its field left empty: the
    /// kept address stays.
    pub(crate) keep_catalog_secret: bool,
    pub(crate) keep_sync_secret: bool,
    pub(crate) password: Option<Password>,
    pub(crate) sync_password: Option<Password>,
    /// No to keeping the saved password for a new catalog address.
    pub(crate) forget_password: bool,
    /// No to keeping the saved sync password for a new sync address.
    pub(crate) forget_sync_password: bool,
    /// "Keep the saved password?" answered, for the catalog and sync.
    pub(crate) asked_keep: [bool; 2],
    /// "Send the catalog password to sync too?" answered.
    pub(crate) asked_same_login: bool,
    /// Yes to the quiet check's question in this save
    /// (crate::catalog_check).
    pub(crate) check_yes: bool,
    /// The last test was refused the password, for the catalog and sync:
    /// "Save anyway" then saves the server without it.
    pub(crate) refused: [bool; 2],
    /// What a new address turned off that the reader had set for the old
    /// one, by its field's label, said once before the test.
    pub(crate) turned_off: Vec<String>,
    /// The form came from a server file.
    pub(crate) from_file: bool,
}

impl std::fmt::Debug for Draft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Draft(hidden)")
    }
}

enum Checked {
    Ok(Box<Draft>),
    Bad(Field, String),
}

/// The host of `value` typed in an address field when it holds a key, or
/// when it cannot be read and might: such a value is never said.
fn holds_key(field: Field, value: &str) -> Option<String> {
    let sync = match field {
        Field::Catalog => false,
        Field::Sync => true,
        _ => return None,
    };
    match read_typed(value, sync) {
        Ok(Some(t)) if t.secret => Some(t.host()),
        Ok(_) | Err(TypedProblem::Bad | TypedProblem::Doubled | TypedProblem::Placeholder) => None,
        // Refused for where its key sits, or too long to keep: it may
        // hold one.
        Err(TypedProblem::KeyUnsafe | TypedProblem::TooLong) => Some(
            url::Url::parse(value.trim())
                .ok()
                .and_then(|u| u.host_str().map(str::to_owned))
                .unwrap_or_default(),
        ),
    }
}

/// The word of an on or off switch.
fn on_off(on: bool) -> &'static str {
    if on {
        "catalog-form-on"
    } else {
        "catalog-form-off"
    }
}

impl App {
    /// Opens the form on `server`, from `origin`, said with its
    /// introduction and then `extra` (what a file left out).
    pub(crate) fn catalog_open_form(
        &mut self,
        server: CatalogServer,
        origin: Origin,
        extra: Option<String>,
    ) -> Vec<Effect> {
        let remember = server.remember_password && credentials::has_store();
        let mut values: Vec<String> = vec![String::new(); Field::ALL.len()];
        let word = |app: &App, on: bool| app.msg(on_off(on));
        values[Field::Name.index()] = server.name.clone();
        values[Field::Catalog.index()] = if server.address_is_secret {
            String::new()
        } else {
            server.catalog.clone()
        };
        values[Field::User.index()] = server.username.clone();
        values[Field::Remember.index()] = word(self, remember);
        values[Field::CheckNew.index()] = word(self, server.check_new);
        values[Field::Sync.index()] = if server.sync_address_is_secret {
            String::new()
        } else {
            server.sync.clone()
        };
        values[Field::SameLogin.index()] = word(self, server.sync_same_login);
        values[Field::SyncUser.index()] = server.sync_username.clone();
        values[Field::More.index()] = word(self, false);
        values[Field::CaFile.index()] = server.ca_file.clone();
        values[Field::Folder.index()] = server.folder.clone();
        values[Field::Gap.index()] = server.gap_ms.to_string();
        values[Field::PreferJson.index()] = word(self, server.prefer_json);
        values[Field::SearchAll.index()] = word(self, server.search_all);
        values[Field::SyncMatch.index()] = self.msg(match server.sync_match {
            SyncMatch::Content => "catalog-form-match-content",
            SyncMatch::FileName => "catalog-form-match-file-name",
        });
        values[Field::SyncDirection.index()] = self.msg(match server.sync_direction {
            SyncDirection::Both => "catalog-form-direction-both",
            SyncDirection::ReceiveOnly => "catalog-form-direction-receive",
            SyncDirection::SendOnly => "catalog-form-direction-send",
        });
        values[Field::SendTitles.index()] = word(self, server.sync_send_titles);
        values[Field::SyncBasic.index()] = word(self, server.sync_basic);
        values[Field::PlainHttp.index()] = word(self, server.plain_http_allowed);
        values[Field::SyncPlainHttp.index()] = word(self, server.sync_plain_http_allowed);
        values[Field::Home.index()] = word(self, server.home);
        values[Field::SyncHome.index()] = word(self, server.sync_home);
        values[Field::Digest.index()] = word(self, server.digest_used);
        values[Field::SyncDigest.index()] = word(self, server.sync_digest_used);
        let intro = match &origin {
            Origin::New => self.msg("catalog-form-intro-new"),
            Origin::Known => self.msg_args(
                "catalog-form-intro-known",
                &args!["server" => server.name.as_str()],
            ),
            Origin::File(file) => {
                self.msg_args("catalog-form-intro-file", &args!["file" => file.as_str()])
            }
            Origin::Edit(id) => self.msg_args(
                "catalog-form-intro-edit",
                &args!["server" => server.display_name(id)],
            ),
        };
        let focus = if server.catalog.contains(super::typed::PLACEHOLDER_HOST) {
            Field::Catalog
        } else {
            Field::Name
        };
        self.catalog_servers.form = Some(ServerForm {
            base: server,
            values,
            focus,
            origin,
        });
        self.tell(&intro);
        if let Some(extra) = extra {
            self.tell(&extra);
        }
        self.catalog_form_prompt(false)
    }

    /// A row of the starter list: the form filled in; nothing is saved or
    /// contacted until it is saved.
    pub(crate) fn catalog_open_known(&mut self, known: &Known) -> Vec<Effect> {
        let server = CatalogServer {
            name: known.name.to_owned(),
            catalog: known.catalog.to_owned(),
            gap_ms: known.gap_ms,
            ..CatalogServer::default()
        };
        let effects = self.catalog_open_form(server, Origin::Known, None);
        if known.catalog.contains(super::typed::PLACEHOLDER_HOST) {
            let m = self.msg("catalog-known-fill");
            self.announce_queued(&m, Priority::Polite);
        }
        effects
    }

    /// The fields shown, in order.
    fn catalog_form_fields(&self, form: &ServerForm) -> Vec<Field> {
        let on = |f: Field| self.catalog_form_on(form, f);
        let base = &form.base;
        Field::ALL
            .into_iter()
            .filter(|f| {
                if f.is_advanced() && !on(Field::More) {
                    return false;
                }
                match f {
                    Field::SyncUser | Field::SyncPassword => !on(Field::SameLogin),
                    Field::PlainHttp => base.plain_http_allowed,
                    Field::SyncPlainHttp => base.sync_plain_http_allowed,
                    Field::Home => base.home,
                    Field::SyncHome => base.sync_home,
                    Field::Digest => base.digest_used,
                    Field::SyncDigest => base.sync_digest_used,
                    _ => true,
                }
            })
            .collect()
    }

    /// The choice a choice field's text names: its index among
    /// [`Field::choices`], in any letter case.
    fn catalog_form_choice(&self, field: Field, text: &str) -> Option<usize> {
        let t = text.trim().to_lowercase();
        field
            .choices()
            .iter()
            .position(|id| self.msg(id).to_lowercase() == t)
    }

    /// True when the switch `field` is on.
    fn catalog_form_on(&self, form: &ServerForm, field: Field) -> bool {
        self.catalog_form_choice(field, form.value(field)) == Some(0)
    }

    /// The prompt for the focused field, its label and value said.
    pub(crate) fn catalog_form_prompt(&mut self, interrupt: bool) -> Vec<Effect> {
        let Some(form) = &self.catalog_servers.form else {
            return vec![Effect::Redraw];
        };
        let fields = self.catalog_form_fields(form);
        let field = form.focus;
        let value = form.value(field).to_owned();
        let n = fields.iter().position(|f| *f == field).unwrap_or(0) + 1;
        let total = fields.len();
        let label_text = self.msg(field.label_id());
        let label_id = if field.is_choice() {
            "live-form-choice-label"
        } else {
            "details-prompt-label"
        };
        let label = self.msg_args(
            label_id,
            &args!["label" => label_text.as_str(), "n" => n, "total" => total],
        );
        let secret = field.is_secret();
        let kept_secret_address = match field {
            Field::Catalog => form.base.address_is_secret,
            Field::Sync => form.base.sync_address_is_secret,
            _ => false,
        };
        let shown = if value.trim().is_empty() {
            if secret && matches!(form.origin, Origin::Edit(_)) {
                self.msg("catalog-form-password-saved")
            } else if kept_secret_address {
                self.msg("catalog-form-address-kept")
            } else {
                self.msg("nav-blank")
            }
        } else if secret {
            self.msg_args(
                "prompt-secret-hidden",
                &args!["count" => value.chars().count()],
            )
        } else if let Some(host) = holds_key(field, &value) {
            // A key is never said, shown in a message or kept in the
            // history (R2): the host only.
            self.msg_args("catalog-form-address-key", &args!["host" => host])
        } else {
            value.clone()
        };
        let said_id = if field.is_choice() {
            "live-form-choice-field"
        } else {
            "details-field"
        };
        let mut said = self.msg_args(said_id, &args!["label" => label_text, "value" => shown]);
        if secret {
            said = self.secret_prompt_said(&said);
        }
        if interrupt {
            self.announce(&said, Priority::Assertive);
        } else {
            self.announce_queued(&said, Priority::Polite);
        }
        if !self.mode.is_prompt() {
            self.return_mode = self.mode;
        }
        self.mode = crate::app::Mode::Prompt;
        self.prompt_purpose = PromptPurpose::CatalogServer;
        self.pending_prompt_text = Some(value);
        self.pending_prompt_secret = secret;
        vec![Effect::Prompt {
            label,
            purpose: PromptPurpose::CatalogServer,
        }]
    }

    /// True while a field of the form is the open prompt.
    pub(crate) fn prompt_is_catalog_form(&self) -> bool {
        self.catalog_servers.form.is_some()
            && self.mode.is_prompt()
            && self.prompt_purpose == PromptPurpose::CatalogServer
    }

    /// Tab (`step` 1) or Shift+Tab (`step` -1): keeps the field's text and
    /// moves to the next or previous field shown, wrapping.
    pub(crate) fn catalog_form_move(&mut self, text: String, step: isize) -> Vec<Effect> {
        let Some(mut form) = self.catalog_servers.form.take() else {
            return vec![Effect::Redraw];
        };
        let focus = form.focus;
        form.set(focus, text);
        let fields = self.catalog_form_fields(&form);
        let at = fields.iter().position(|f| *f == focus).unwrap_or(0) as isize;
        form.focus = fields[(at + step).rem_euclid(fields.len() as isize) as usize];
        self.catalog_servers.form = Some(form);
        self.catalog_form_prompt(true)
    }

    /// Up (`step` -1) or Down (`step` 1): on a choice, the previous or next
    /// one, said; `None` on a typed field.
    pub(crate) fn catalog_form_cycle(&mut self, step: isize) -> Option<Vec<Effect>> {
        if !self.prompt_is_catalog_form() {
            return None;
        }
        let mut form = self.catalog_servers.form.take()?;
        let field = form.focus;
        if !field.is_choice() {
            self.catalog_servers.form = Some(form);
            return None;
        }
        let text = self
            .prompt_model
            .as_ref()
            .map_or_else(|| form.value(field).to_owned(), crate::PromptModel::text);
        let n = field.choices().len() as isize;
        let i = self
            .catalog_form_choice(field, &text)
            .map_or(0, |i| (i as isize + step).rem_euclid(n) as usize);
        let word = self.msg(field.choices()[i]);
        form.set(field, word.clone());
        self.catalog_servers.form = Some(form);
        if let Some(model) = self.prompt_model.as_mut() {
            model.set_text(&word);
        }
        let label = self.msg(field.label_id());
        let said = self.msg_args("details-field", &args!["label" => label, "value" => word]);
        self.announce(&said, Priority::Assertive);
        Some(vec![Effect::Redraw])
    }

    /// Escape in the form: nothing is saved, and the reader hears so.
    pub(crate) fn cancel_catalog_form(&mut self) -> Vec<Effect> {
        let Some(mut form) = self.catalog_servers.form.take() else {
            return vec![Effect::Redraw];
        };
        form.clear_secrets();
        let m = match &form.origin {
            Origin::Edit(id) => {
                let name = self.catalog_server_name(id);
                self.msg_args("catalog-form-cancelled-edit", &args!["server" => name])
            }
            _ => self.msg("catalog-form-cancelled"),
        };
        self.leave_prompt();
        self.tell(&m);
        vec![Effect::Redraw]
    }

    /// Enter in the form: checks every field, then tests and saves
    /// (crate::catalog_servers::check). A wrong field opens again.
    pub(crate) fn answer_catalog_form(&mut self, text: &str) -> Vec<Effect> {
        let Some(mut form) = self.catalog_servers.form.take() else {
            return vec![Effect::Redraw];
        };
        let focus = form.focus;
        form.set(focus, text.to_owned());
        match self.catalog_form_check(&form) {
            Checked::Bad(field, why) => {
                self.error(&why);
                form.focus = field;
                self.catalog_servers.form = Some(form);
                self.catalog_form_prompt(false)
            }
            Checked::Ok(draft) => {
                self.leave_prompt();
                self.catalog_begin_save(form, *draft)
            }
        }
    }

    /// The form again, as it was, said without interrupting.
    pub(crate) fn catalog_form_reopen(&mut self, form: ServerForm) -> Vec<Effect> {
        self.catalog_servers.form = Some(form);
        self.catalog_form_prompt(false)
    }

    /// Checks every field shown; the first wrong one, in order, with what
    /// is wrong in words.
    fn catalog_form_check(&self, form: &ServerForm) -> Checked {
        let text = |f: Field| form.value(f).trim().to_owned();
        let on = |f: Field| self.catalog_form_on(form, f);
        let fields = self.catalog_form_fields(form);
        for f in &fields {
            if f.is_choice() && self.catalog_form_choice(*f, form.value(*f)).is_none() {
                let choices: Vec<String> = f.choices().iter().map(|id| self.msg(id)).collect();
                let label = self.msg(f.label_id());
                let m = self.msg_args(
                    "live-form-not-a-choice",
                    &args!["label" => label, "choices" => choices.join(", ")],
                );
                return Checked::Bad(*f, m);
            }
        }
        let mut s = form.base.clone();
        let name = text(Field::Name);
        if name.is_empty() {
            return Checked::Bad(Field::Name, self.msg("catalog-form-name-needed"));
        }
        // Said first in every message about the server: kept short.
        if name.chars().count() > NAME_MAX_CHARS {
            return Checked::Bad(Field::Name, self.msg("catalog-form-name-long"));
        }
        let editing = match &form.origin {
            Origin::Edit(id) => Some(id.clone()),
            _ => None,
        };
        let taken = self.settings.catalogs.servers.iter().any(|(id, other)| {
            Some(id) != editing.as_ref() && other.display_name(id).eq_ignore_ascii_case(&name)
        });
        if taken {
            let m = self.msg_args("catalog-name-taken", &args!["server" => name.as_str()]);
            return Checked::Bad(Field::Name, m);
        }
        s.name = name.clone();
        let read = |f: Field, sync: bool| -> Result<Option<Typed>, Checked> {
            read_typed(form.value(f), sync).map_err(|p| {
                let id = match p {
                    TypedProblem::Bad => "catalog-address-bad",
                    TypedProblem::Doubled => "catalog-address-doubled",
                    TypedProblem::Placeholder => "catalog-address-placeholder",
                    TypedProblem::KeyUnsafe => "catalog-address-key-unsafe",
                    TypedProblem::TooLong => "catalog-address-too-long",
                };
                Checked::Bad(f, self.msg(id))
            })
        };
        let catalog = match read(Field::Catalog, false) {
            Ok(t) => t,
            Err(bad) => return bad,
        };
        let sync = match read(Field::Sync, true) {
            Ok(t) => t,
            Err(bad) => return bad,
        };
        let keep_catalog_secret =
            catalog.is_none() && editing.is_some() && form.base.address_is_secret;
        let keep_sync_secret =
            sync.is_none() && editing.is_some() && form.base.sync_address_is_secret;
        if catalog.is_none() && sync.is_none() && !keep_catalog_secret && !keep_sync_secret {
            return Checked::Bad(Field::Catalog, self.msg("catalog-address-missing"));
        }
        // The catalog address, and what changing it forgets.
        let old_catalog = (!form.base.address_is_secret).then(|| form.base.catalog.trim());
        let mut catalog_moved = false;
        let mut sync_moved = false;
        match &catalog {
            Some(t) => {
                if old_catalog != Some(t.address.as_str()) || form.base.address_is_secret {
                    s.catalog_address_changed();
                    catalog_moved = true;
                }
                s.address_is_secret = t.secret;
                s.catalog = if t.secret {
                    String::new()
                } else {
                    t.address.clone()
                };
                s.key_segment = t.key_segment;
            }
            None if keep_catalog_secret => {}
            None => {
                if form.base.has_catalog() {
                    s.catalog_address_changed();
                }
                s.catalog.clear();
                s.address_is_secret = false;
            }
        }
        let old_sync = (!form.base.sync_address_is_secret).then(|| form.base.sync.trim());
        match &sync {
            Some(t) => {
                if old_sync != Some(t.address.as_str()) || form.base.sync_address_is_secret {
                    s.sync_address_changed();
                    sync_moved = true;
                }
                s.sync_address_is_secret = t.secret;
                s.sync = if t.secret {
                    String::new()
                } else {
                    t.address.clone()
                };
                s.sync_key_segment = t.key_segment;
            }
            None if keep_sync_secret => {}
            None => {
                if form.base.has_sync() {
                    s.sync_address_changed();
                }
                s.sync.clear();
                s.sync_address_is_secret = false;
            }
        }
        // User names: typed, else taken out of the address.
        let mut user = text(Field::User);
        if user.is_empty()
            && let Some(u) = catalog.as_ref().and_then(|t| t.user.clone())
        {
            user = u;
        }
        if user.chars().any(char::is_control) {
            return Checked::Bad(Field::User, self.msg("catalog-form-user-bad"));
        }
        s.username = user;
        let typed_password = form.value(Field::Password);
        let password = if typed_password.is_empty() {
            catalog
                .as_ref()
                .and_then(|t| t.password.as_deref())
                .and_then(Password::new)
        } else {
            match Password::new(typed_password) {
                Some(p) => Some(p),
                None => {
                    return Checked::Bad(Field::Password, self.msg("catalog-form-password-bad"));
                }
            }
        };
        s.remember_password = on(Field::Remember);
        s.check_new = on(Field::CheckNew);
        if s.check_new {
            let host = catalog.as_ref().map(Typed::host).unwrap_or_default();
            if human_use_only(&host) {
                let m = self.msg_args("catalog-check-unavailable", &args!["server" => name]);
                return Checked::Bad(Field::CheckNew, m);
            }
        }
        s.sync_same_login = on(Field::SameLogin);
        let mut sync_password = None;
        let has_sync = sync.is_some() || keep_sync_secret;
        if s.sync_same_login {
            s.sync_username.clear();
            // Position sync sends the catalog's user name in a header.
            if has_sync
                && !s.username.is_empty()
                && textweaver_catalog::kosync::check_user_name(&s.username).is_err()
            {
                return Checked::Bad(Field::User, self.msg("catalog-form-sync-user-bad"));
            }
        } else {
            let mut sync_user = text(Field::SyncUser);
            if sync_user.is_empty()
                && let Some(u) = sync.as_ref().and_then(|t| t.user.clone())
            {
                sync_user = u;
            }
            if !sync_user.is_empty()
                && textweaver_catalog::kosync::check_user_name(&sync_user).is_err()
            {
                return Checked::Bad(Field::SyncUser, self.msg("catalog-form-sync-user-bad"));
            }
            s.sync_username = sync_user;
            let typed = form.value(Field::SyncPassword);
            sync_password = if typed.is_empty() {
                sync.as_ref()
                    .and_then(|t| t.password.as_deref())
                    .and_then(Password::new)
            } else {
                match Password::new(typed) {
                    Some(p) => Some(p),
                    None => {
                        return Checked::Bad(
                            Field::SyncPassword,
                            self.msg("catalog-form-password-bad"),
                        );
                    }
                }
            };
        }
        // The advanced part, whether shown or not: its values are kept.
        let ca = text(Field::CaFile);
        if !ca.is_empty() && !Path::new(&ca).is_file() {
            return Checked::Bad(Field::CaFile, self.msg("catalog-form-ca-file-missing"));
        }
        s.ca_file = ca;
        let folder = text(Field::Folder);
        if !folder.trim().is_empty()
            && let Some(problem) =
                textweaver_store::catalog_settings::catalog_folder_problem(&folder)
        {
            use textweaver_store::catalog_settings::FolderProblem;
            let id = match problem {
                FolderProblem::NotFull => "catalog-form-folder-bad",
                FolderProblem::Root => "catalog-form-folder-root",
                FolderProblem::Name => "catalog-form-folder-bad-name",
            };
            return Checked::Bad(Field::Folder, self.msg(id));
        }
        s.folder = folder;
        match text(Field::Gap).parse::<u32>() {
            Ok(ms) if ms <= textweaver_store::catalog_settings::CATALOG_GAP_MS_MAX => {
                s.gap_ms = ms;
            }
            _ => return Checked::Bad(Field::Gap, self.msg("catalog-form-gap-bad")),
        }
        let choice = |f: Field| self.catalog_form_choice(f, form.value(f)).unwrap_or(0);
        s.prefer_json = choice(Field::PreferJson) == 0;
        s.search_all = choice(Field::SearchAll) == 0;
        s.sync_match = if choice(Field::SyncMatch) == 1 {
            SyncMatch::FileName
        } else {
            SyncMatch::Content
        };
        s.sync_direction = match choice(Field::SyncDirection) {
            1 => SyncDirection::ReceiveOnly,
            2 => SyncDirection::SendOnly,
            _ => SyncDirection::Both,
        };
        s.sync_send_titles = choice(Field::SendTitles) == 0;
        s.sync_basic = choice(Field::SyncBasic) == 0;
        // An answer given before can only be taken back here, never given.
        s.plain_http_allowed &= choice(Field::PlainHttp) == 0;
        s.sync_plain_http_allowed &= choice(Field::SyncPlainHttp) == 0;
        s.home &= choice(Field::Home) == 0;
        s.sync_home &= choice(Field::SyncHome) == 0;
        s.digest_used &= choice(Field::Digest) == 0;
        s.sync_digest_used &= choice(Field::SyncDigest) == 0;
        // A new address does not carry what the reader set for the old one
        // (R3): left as it was in the form, it is turned off and said.
        let mut turned_off = Vec::new();
        if editing.is_some() {
            let b = &form.base;
            let mut off = |on: &mut bool, was: bool, field: Field| {
                if *on && was {
                    *on = false;
                    turned_off.push(self.msg(field.label_id()));
                }
            };
            if catalog_moved {
                off(&mut s.check_new, b.check_new, Field::CheckNew);
            }
            if sync_moved {
                off(
                    &mut s.sync_send_titles,
                    b.sync_send_titles,
                    Field::SendTitles,
                );
                off(&mut s.sync_basic, b.sync_basic, Field::SyncBasic);
            }
            if (catalog_moved || sync_moved) && !s.ca_file.is_empty() && s.ca_file == b.ca_file {
                s.ca_file.clear();
                turned_off.push(self.msg(Field::CaFile.label_id()));
            }
        }
        // A file or another computer never switches a consent on (R3):
        // only what the reader set in this form stands.
        if matches!(form.origin, Origin::File(_)) {
            s.plain_http_allowed = false;
            s.sync_plain_http_allowed = false;
            s.home = false;
            s.sync_home = false;
        }
        Checked::Ok(Box::new(Draft {
            server: s,
            catalog,
            sync,
            keep_catalog_secret,
            keep_sync_secret,
            password,
            sync_password,
            forget_password: false,
            forget_sync_password: false,
            asked_keep: [false; 2],
            asked_same_login: false,
            check_yes: false,
            refused: [false; 2],
            turned_off,
            from_file: matches!(form.origin, Origin::File(_)),
        }))
    }
}
