//! The command line's way into catalogs and position sync (beta 7, Part K
//! of the catalogs spec): `tw catalog` and `tw position`.
//!
//! The command line runs no rule of its own. It drives the same functions
//! the reader's keys reach, through [`App::dispatch`] and the doors here,
//! so the saved servers' consents and gates, browsing's requests, the
//! downloads' names and folders, the quiet check and position sync's
//! directions all apply as they do in the app. What the app would ask
//! (y or n) stays a question: [`App::cli_question`] names its kind, and
//! the command line answers it only with the flag the reader gave for
//! exactly that question. Else it answers nothing at all: [`App::cli_halt`]
//! drops the question unanswered and stops every request, and the command
//! says why.
//!
//! A run of the command line makes no request the reader did not ask for:
//! [`App::cli_headless`] stops the quiet check's round and position sync's
//! automatic fetch on opening and send on leaving, and
//! [`App::cli_tick`] runs only the catalogs' own ticks.
//!
//! Nothing here holds or returns a password, a key, or an address that
//! can carry one: servers are named by their names and hosts only.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use textweaver_catalog::model::ROW_NAME_MAX;
use textweaver_catalog::{EntryKind, ROW_TITLE_MAX, clean_text, isolate};

use crate::app::App;
use crate::catalog_http::Secret;
use crate::catalog_servers::{Endpoint, human_use_only};
use crate::command::Effect;

/// The kind of a yes-or-no question the app has open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliQuestion {
    /// Sign in, or send a key, without encryption: to the sync address
    /// when `sync`, else to the catalog's.
    PlainHttp {
        /// The question is about the sync address.
        sync: bool,
    },
    /// Is this server on your own network? Of the sync address when
    /// `sync`, else of the catalog's.
    Home {
        /// The question is about the sync address.
        sync: bool,
    },
    /// Follow a link into your own network?
    PrivateLink,
    /// An `http` link from an `https` catalog.
    PlainLink,
    /// Send the catalog password to a sync host on another origin?
    SameSignIn,
    /// Keep the saved password for an address that changed?
    KeepPassword,
    /// No answer over https: try http?
    TryHttp,
    /// Save without a working test?
    SaveUntested,
    /// Check this catalog quietly for new books?
    CheckNew,
    /// Forget this server?
    Forget,
    /// A download over 500 megabytes.
    Large,
    /// A format textweaver cannot open: save it anyway?
    UnreadableFormat,
    /// Go to another device's place?
    GoToPlace,
    /// Any other question.
    Other,
}

/// A book's action row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliAction {
    /// Download and read.
    DownloadRead,
    /// Download for later.
    DownloadLater,
    /// Other formats.
    OtherFormats,
    /// Details.
    Details,
    /// Open the web page.
    WebPage,
    /// Download a sample.
    DownloadSample,
    /// Download the newer copy of a book already here: saved beside the
    /// old file, which stays.
    DownloadNewer,
}

/// What a row of the catalog list is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliRow {
    /// A saved server.
    Server,
    /// Add a server.
    AddServer,
    /// Add a known server.
    AddKnown,
    /// Search all catalogs.
    SearchAll,
    /// Search this catalog.
    Search,
    /// Sort and filter.
    SortFilter,
    /// A level to go into.
    Level,
    /// A book.
    Book,
    /// More rows.
    More,
    /// One of a book's actions.
    Action(CliAction),
    /// One of a book's formats.
    Format,
    /// A fact about a book.
    Fact,
    /// A sort or filter choice.
    Facet,
    /// A book found by Search all.
    Found,
    /// Catalogs Search all skipped.
    Skipped,
    /// The books new since the last check.
    NewSince,
}

impl CliRow {
    /// The row's kind as a word, for `--json`.
    pub fn word(self) -> &'static str {
        match self {
            CliRow::Server => "server",
            CliRow::AddServer | CliRow::AddKnown => "add-server",
            CliRow::SearchAll => "search-all",
            CliRow::Search => "search",
            CliRow::SortFilter => "sort-filter",
            CliRow::Level => "level",
            CliRow::Book | CliRow::Found => "book",
            CliRow::More => "more",
            CliRow::Action(CliAction::DownloadRead) => "download",
            CliRow::Action(CliAction::DownloadLater) => "download-later",
            CliRow::Action(CliAction::OtherFormats) => "other-formats",
            CliRow::Action(CliAction::Details) => "details",
            CliRow::Action(CliAction::WebPage) => "web-page",
            CliRow::Action(CliAction::DownloadSample) => "sample",
            CliRow::Action(CliAction::DownloadNewer) => "download-newer",
            CliRow::Format => "format",
            CliRow::Fact => "fact",
            CliRow::Facet => "facet",
            CliRow::Skipped => "skipped",
            CliRow::NewSince => "new-since",
        }
    }
}

/// Where a download stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliDownload {
    /// Waiting for its turn, or running.
    Running,
    /// Waiting for the reader's answer to a question.
    Waits,
    /// Waiting for the server's password.
    NeedsPassword,
    /// Whole, in its place.
    Done(PathBuf),
    /// Failed, for this reason in words.
    Failed(String),
    /// The server changed since it was chosen.
    ServerChanged,
    /// Stopped.
    Stopped,
}

/// How a download began.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliStart {
    /// Queued, with this number: follow it with [`App::cli_download`].
    Queued(u64),
    /// A question opened first: once answered, the download, if any, is
    /// the newest ([`App::cli_newest_download`]).
    Asked,
    /// Downloaded before, and still here: this file.
    Here(PathBuf),
}

/// A saved server, as the command line shows it: never an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliServer {
    /// Its id in the settings.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The catalog's host, when it has a catalog address.
    pub catalog_host: Option<String>,
    /// The sync address's host, when it has one.
    pub sync_host: Option<String>,
    /// The catalog address holds a key: kept in the password store, so
    /// its host is not read for a list.
    pub catalog_key: bool,
    /// The sync address holds a key, likewise.
    pub sync_key: bool,
    /// It signs in with a user name.
    pub signs_in: bool,
    /// The settings say to remember its password; else it is asked each
    /// time. Says nothing of whether one is kept.
    pub remembers: bool,
    /// Its quiet check for new books is on.
    pub check_new: bool,
}

/// A book the quiet check found new.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliBook {
    /// The server's id.
    pub server: String,
    /// The server's name.
    pub server_name: String,
    /// The book's title.
    pub title: String,
    /// Its first three authors.
    pub authors: Vec<String>,
    /// The catalog asks for use by people only: never downloaded unasked.
    pub human_use_only: bool,
    /// A book with a link to download, not a level.
    pub is_book: bool,
}

/// What `tw position` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PositionOp {
    /// Says what the book's server holds, moving and sending nothing.
    Status,
    /// Fetches the other devices' place and goes there; sends nothing.
    Pull,
    /// Fetches the other devices' place first, then sends the place here,
    /// unless the server holds a place further on.
    Push,
}

/// The fields of `tw catalog add`.
#[derive(Clone, Copy, Debug)]
pub struct CliNewServer<'a> {
    /// Its name.
    pub name: &'a str,
    /// The catalog address; empty for none.
    pub catalog: &'a str,
    /// The user name; empty for none.
    pub user: &'a str,
    /// The password, used for this save only; empty for none.
    pub password: &'a Secret,
    /// The sync address; empty for none.
    pub sync: &'a str,
    /// Turn the quiet check for new books on.
    pub check_new: bool,
}

/// How `tw catalog check` found a server's sync sign-in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliSyncCheck {
    /// The server took the user name and key.
    SignedIn,
    /// It did not: this reason, in words.
    Failed(String),
}

/// The facts of a book's position sync, read without a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PositionFacts {
    /// The name of the server the book syncs with, if any.
    pub server: Option<String>,
    /// Sync is turned off for this book.
    pub off: bool,
    /// `both`, `receive-only` or `send-only`; empty with no server.
    pub direction: &'static str,
    /// Places kept to send later, for this book.
    pub waiting: usize,
}

impl App {
    /// A run of the command line: no request the reader did not ask for.
    pub fn cli_headless(&mut self) {
        self.position_sync.quiet = true;
        self.catalog_check_cli_no_round();
    }

    /// The id of the saved server named `name`: its id, or its name in
    /// any case.
    pub fn cli_find_server(&self, name: &str) -> Option<String> {
        let name = name.trim();
        let servers = &self.settings.catalogs.servers;
        if servers.contains_key(name) {
            return Some(name.to_owned());
        }
        servers
            .iter()
            .find(|(id, s)| s.display_name(id).eq_ignore_ascii_case(name))
            .map(|(id, _)| id.clone())
    }

    /// The saved servers, in settings order, as the settings say: the
    /// password store is never read, so an address that holds a key shows
    /// no host.
    pub fn cli_servers(&self) -> Vec<CliServer> {
        // A plain address is parsed from the settings; a secret one would
        // be read from the store, so it is not.
        let host = |id: &str, end: Endpoint, secret: bool| {
            (!secret)
                .then(|| self.catalog_address(id, end).ok().map(|a| a.host()))
                .flatten()
        };
        self.settings
            .catalogs
            .servers
            .iter()
            .map(|(id, s)| CliServer {
                id: id.clone(),
                name: self.catalog_server_name(id),
                catalog_host: s
                    .has_catalog()
                    .then(|| host(id, Endpoint::Catalog, s.address_is_secret))
                    .flatten(),
                sync_host: s
                    .has_sync()
                    .then(|| host(id, Endpoint::Sync, s.sync_address_is_secret))
                    .flatten(),
                catalog_key: s.has_catalog() && s.address_is_secret,
                sync_key: s.has_sync() && s.sync_address_is_secret,
                signs_in: !s.username.trim().is_empty(),
                remembers: s.remember_password,
                check_new: s.check_new,
            })
            .collect()
    }

    /// True when `text`, typed as a catalog address (or a sync address
    /// when `sync`), holds a key or a password, by the same test the
    /// server form uses: such an address is a secret, never a command line
    /// argument.
    pub fn cli_address_holds_key(&self, text: &str, sync: bool) -> bool {
        self.catalog_servers_cli_holds_key(text, sync)
    }

    /// True when `text`, given as a catalog address (or a sync address
    /// when `sync`), reads as an http or https address written with its
    /// scheme, by the server form's own reader. A word alone is not taken
    /// for a host.
    pub fn cli_address_reads(&self, text: &str, sync: bool) -> bool {
        self.catalog_servers_cli_reads(text, sync)
    }

    /// Stops the run at a refused question, answering nothing: every
    /// question and form is dropped unanswered, every request under way is
    /// stopped as the app's Stop does (a download's partial file goes once
    /// its thread ends), and nothing waiting starts. Nothing is recorded
    /// for the question.
    pub fn cli_halt(&mut self) {
        self.position_sync_cli_halt();
        self.catalog_browse_cli_halt();
        self.catalog_servers_cli_halt();
        self.catalog_check_cli_halt();
        self.catalog_download_cli_halt();
    }

    /// True while a download stopped by [`App::cli_halt`] is still ending:
    /// its partial file goes when it has.
    pub fn cli_halting(&self) -> bool {
        self.catalog_download_cli_ending()
    }

    /// A number that grows while the catalogs' requests make progress (a
    /// download's bytes): the command line's time limit counts from its
    /// last change.
    pub fn cli_progress(&self) -> u64 {
        self.catalog_download_cli_progress()
    }

    /// The question open now, by kind.
    pub fn cli_question(&self) -> Option<CliQuestion> {
        if let Some(q) = self.catalog_browse_cli_question() {
            return Some(q);
        }
        if let Some(q) = self.catalog_servers_cli_question() {
            return Some(q);
        }
        if let Some(q) = self.catalog_download_cli_question() {
            return Some(q);
        }
        if self.position_sync.question.is_some() {
            return Some(self.position_sync_cli_question());
        }
        self.confirmation_pending().then_some(CliQuestion::Other)
    }

    /// True while a request of the catalogs is under way: browsing's, the
    /// form's test, the check's, a download's or position sync's.
    pub fn cli_busy(&self) -> bool {
        self.catalog_job_running()
            || self.catalog_testing()
            || self.catalog_check_cli_busy()
            || self.catalog_download_cli_busy()
            || self.position_sync_cli_busy()
    }

    /// The catalogs' own ticks, and the writer's: nothing else of the
    /// app's housekeeping runs, so no other request is made.
    pub fn cli_tick(&mut self) -> Vec<Effect> {
        let now = Instant::now();
        self.entry(|app| {
            let mut effects = app.poll_writes();
            effects.extend(app.catalog_tick(now));
            effects.extend(app.position_sync_tick(now));
            effects.extend(app.position_sync_cli_tick());
            effects.extend(app.catalog_check_tick(now));
            effects.extend(app.catalog_downloads_tick(now));
            effects.extend(app.catalog_servers_tick());
            effects
        })
    }

    /// The last message said, for a refusal said in words.
    pub(crate) fn cli_last_said(&self) -> String {
        self.last_message
            .clone()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| self.msg("catalog-download-none-chosen"))
    }

    /// The end of a run: the settings and the writer's work saved.
    pub fn cli_finish(&mut self) {
        if self.settings_dirty
            && let Err(e) = self.save_settings()
        {
            log::warn!("cannot save settings: {e}");
        }
        self.flush_writes(Duration::from_secs(10));
    }

    // ---- Saved servers ----

    /// `tw catalog add`: the server form for a new server, filled in with
    /// these fields and saved as Enter in the form saves it, its test
    /// first. `password` is used only for this save. `check_new` turns the
    /// quiet check on, and the form asks about it as it does in the app.
    pub fn cli_add_server(&mut self, fields: CliNewServer<'_>) -> Vec<Effect> {
        self.entry(|app| app.catalog_servers_cli_add(&fields))
    }

    /// `tw catalog forget`: asks to forget server `id`, as the app does.
    pub fn cli_forget_server(&mut self, id: &str) -> Vec<Effect> {
        self.entry(|app| app.catalog_servers_cli_forget(id))
    }

    // ---- Browsing ----

    /// Opens server `id` at its first page, never at a saved place, and
    /// keeps no place for it.
    pub fn cli_open_server(&mut self, id: &str) -> Vec<Effect> {
        self.entry(|app| app.catalog_browse_cli_open(id))
    }

    /// The rows of the catalog list shown now, in order.
    pub fn cli_rows(&self) -> Vec<CliRow> {
        self.catalog_browse_cli_rows()
    }

    // ---- Downloads ----

    /// Downloads the book shown now (its actions are shown), as "Download
    /// and read" does, without opening it: `format` names one of the
    /// formats the book offers (`epub`, `pdf` and the rest), or none for
    /// the reader's first choice. `Err` is why not, in words.
    pub fn cli_get_shown(&mut self, format: Option<&str>) -> Result<CliStart, String> {
        let Some((server, entry)) = self.catalog_browse_cli_chosen() else {
            return Err(self.msg("catalog-download-none-chosen"));
        };
        self.catalog_download_cli_start(&server, &entry, format)
    }

    /// The number the newest download took in this run; 0 for none.
    pub fn cli_newest_download(&self) -> u64 {
        self.catalog_download_cli_newest()
    }

    /// Where download `id` stands.
    pub fn cli_download(&self, id: u64) -> Option<CliDownload> {
        self.catalog_download_cli_state(id)
    }

    /// Opens the question or the password prompt download `id` waits for,
    /// as Enter on its row in Downloads does.
    pub fn cli_download_ask(&mut self, id: u64) -> Vec<Effect> {
        self.entry(|app| app.catalog_download_cli_ask(id))
    }

    /// Copies the downloaded book at `from` into the reader's own
    /// `folder`, under textweaver's own name for it, numbered when taken,
    /// never over another file. The new file's path.
    pub fn cli_copy_book(&self, from: &Path, folder: &Path) -> Result<PathBuf, String> {
        self.catalog_download_cli_copy(from, folder)
    }

    // ---- The check for new books ----

    /// "Check for new books now", for these servers only.
    pub fn cli_check_new(&mut self, ids: Vec<String>) -> Vec<Effect> {
        self.entry(|app| app.catalog_check_cli_start(ids))
    }

    /// The books found new on server `id` in this run.
    pub fn cli_found(&self, id: &str) -> Vec<CliBook> {
        let Some((_, entries)) = self.catalog_found(id) else {
            return Vec::new();
        };
        let human = self
            .catalog_address(id, Endpoint::Catalog)
            .is_ok_and(|a| human_use_only(&a.host()));
        let server_name = self.catalog_server_name(id);
        // Cleaned, cut and wrapped for their writing direction, as a row
        // of the catalog list is (R7).
        let shown = |t: &str, max: usize| isolate(&clean_text(t, max));
        entries
            .iter()
            .map(|e| CliBook {
                server: id.to_owned(),
                server_name: server_name.clone(),
                title: shown(&e.title, ROW_TITLE_MAX),
                authors: e
                    .authors
                    .iter()
                    .take(3)
                    .map(|a| shown(a, ROW_NAME_MAX))
                    .collect(),
                human_use_only: human,
                is_book: e.kind() == EntryKind::Book,
            })
            .collect()
    }

    /// Downloads the `n`th book found new on server `id`, as
    /// [`App::cli_get_shown`] does; refused for a catalog that asks for
    /// use by people only.
    pub fn cli_get_found(&mut self, id: &str, n: usize) -> Result<CliStart, String> {
        let human = self
            .catalog_address(id, Endpoint::Catalog)
            .is_ok_and(|a| human_use_only(&a.host()));
        if human {
            let name = self.catalog_server_name(id);
            return Err(self.msg_args(
                "catalog-download-people-only",
                &textweaver_lexicon::args!["server" => name],
            ));
        }
        let Some(entry) = self.catalog_found(id).and_then(|(_, e)| e.get(n).cloned()) else {
            return Err(self.msg("catalog-download-none-chosen"));
        };
        self.catalog_download_cli_start(id, &entry, None)
    }

    // ---- Position sync ----

    /// The open book's position sync, read without a request.
    pub fn cli_position_facts(&mut self) -> PositionFacts {
        self.position_sync_cli_facts()
    }

    /// Runs `op` for the open book. What it came to is said in words; a
    /// refusal (sync off, no server, a direction that does not allow it)
    /// is said as an error. `over_further` lets a push go over a place
    /// further on that the server holds, for this run only.
    pub fn cli_position(&mut self, op: PositionOp, over_further: bool) -> Vec<Effect> {
        self.entry(|app| app.position_sync_cli_start(op, over_further))
    }

    /// True when the last push was held back because the server holds a
    /// place further on.
    pub fn cli_position_held_further(&self) -> bool {
        self.position_sync_cli_held()
    }

    /// `tw catalog check`: position sync's sign-in check (`users/auth`)
    /// for server `id`, through the same connection, consents and gate as
    /// a sync. Its answer comes in [`App::cli_sync_checked`].
    pub fn cli_check_sync(&mut self, id: &str) -> Vec<Effect> {
        self.entry(|app| app.position_sync_cli_check(id))
    }

    /// How the sync sign-in check ended; `None` while it runs, or when it
    /// stopped before a request (what was said says why).
    pub fn cli_sync_checked(&self) -> Option<CliSyncCheck> {
        self.position_sync_cli_checked()
    }
}
