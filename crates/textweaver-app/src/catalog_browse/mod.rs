//! Browsing a book catalog, in the terminal reader and the app alike
//! (beta 7, Part D of the catalogs spec, with Part F's rows and R7, R8,
//! R12): the saved servers, then each catalog's levels as a list with
//! levels, on the app's one list model ([`ListKind::Catalog`]).
//!
//! - **The servers list** ("Catalogs") makes no request. A row leads with
//!   the server's name; "Signed in as" only after a sign-in succeeded in
//!   this session (R9); a server with position sync only says so.
//! - **A level**: Enter goes in, Backspace or Left goes up and lands on
//!   the row it left; the list's title is where you are; entering says
//!   "Classics, 105 entries." once. A book's row leads with its state
//!   ("Borrow. Moby-Dick, Herman Melville."), its words from the message
//!   catalog ([`RowWords`]).
//! - **Nothing is fetched the reader did not choose:** one page at a time,
//!   a "More, page 2" row for the next, no covers, nothing ahead. A level
//!   stops at 200 pages or 5,000 rows, and a next link that repeats a page
//!   already loaded ends it. Typing filters the rows loaded.
//! - **Loading** is said once when it takes more than a moment; Escape
//!   stops it ("Stopped.") and stays in the list; a second Escape leaves.
//! - **Each server keeps its own place and pages** in memory, 64 MiB in
//!   all (the oldest dropped first) and 10 minutes each; nothing is shared
//!   between servers, nor between two sign-ins of one. The place (the
//!   trail of levels, by link in its stored form, never a key) is kept in
//!   the state folder ([`place`]).
//! - **Search** this catalog, or all catalogs one after another, each
//!   with its own wait; a failing server is listed with its reason.
//! - **A book's actions** (D6, Part F), its details in words (D7, D8),
//!   sort and filter (D9).
//! - **Every failure** is one of the fixed reasons, and the list stays
//!   usable. The two private-address questions are separate (B4, R4):
//!   "Is this server on your own network?" for the server's own request,
//!   "Follow a link into your own network?" for a link's; neither answer
//!   covers the other. A sign-in goes only where the client sends it.
//!
//! The saved servers (crate::catalog_servers) are the one source of
//! truth for a server's address, password and answers ([`servers`]): the
//! servers list uses their rows, a password is asked for by them, and
//! they tell browsing when a server is changed or forgotten
//! ([`App::catalog_server_changed`], [`App::catalog_server_forgotten`]).
//! Downloading is lane 4b's: its actions are here and say they are not
//! built yet ([`App::catalog_download`]).

mod cli;
mod details;
mod fetch;
mod place;
mod servers;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use textweaver_catalog::{
    BookState, Context, Entry, EntryKind, FacetGroup, FillError, Local, NotCatalog, Page, RowWords,
    SearchTarget, SecretLink, SecretPrefix,
};
use textweaver_keymap::ActionId;
use textweaver_lexicon::args;

use crate::app::{App, ListKind};
use crate::catalog_http::{Cancel, Client, Credentials, Failure, Reason};
use crate::catalog_servers::{Answer, ConfigProblem, Endpoint};
use crate::command::{Command, Confirm, Effect, PromptPurpose};
use crate::list_model::ListKey;

/// A link's address, joined to its server's so a secret address keeps
/// its mark: for a download (lane 4b).
#[allow(unused_imports)]
pub(crate) use fetch::address_of;
// The quiet check (crate::catalog_check) asks through the same request.
pub(crate) use fetch::{Fetched, Target, Want, start as start_fetch};

/// How long a request runs before "Loading" is said.
const LOADING_AFTER: Duration = Duration::from_millis(500);

/// The pages kept in memory, in all servers.
const CACHE_BYTES: usize = 64 * 1024 * 1024;

/// How long a server's pages are kept once it is left.
const KEEP_FOR: Duration = Duration::from_secs(10 * 60);

/// The most pages one level loads.
const MAX_PAGES: usize = 200;

/// The commands this module runs; the other catalog commands are other
/// lanes'.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const COMMANDS: &[ActionId] = &[
    ActionId::Catalogs,
    ActionId::CatalogSwitch,
    ActionId::CatalogSearch,
    ActionId::CatalogSearchAll,
    ActionId::CatalogReload,
];

/// The handler of `action`, when it is one of [`COMMANDS`].
pub(crate) fn handler(action: ActionId) -> Option<crate::menu::Handler> {
    Some(match action {
        ActionId::Catalogs => App::catalog_servers_command,
        ActionId::CatalogSwitch => App::catalog_switch_command,
        ActionId::CatalogSearch => App::catalog_search_command,
        ActionId::CatalogSearchAll => App::catalog_search_all_command,
        ActionId::CatalogReload => App::catalog_reload_command,
        _ => return None,
    })
}

/// True for a prompt this module opened.
pub(crate) fn is_own_prompt(purpose: PromptPurpose) -> bool {
    matches!(
        purpose,
        PromptPurpose::CatalogSearch
            | PromptPurpose::CatalogSearchAll
            | PromptPurpose::CatalogPassword
    )
}

/// After the reader answered for a changed address: the server opens,
/// or, should the address still not be accepted, the servers list says
/// why.
fn open_after_answer(app: &mut App, id: &str, _: Endpoint) -> Vec<Effect> {
    if !app.catalog_address_accepted(id) {
        let name = app.catalog_server_name(id);
        let m = app.msg_args("catalog-address-changed", &args!["server" => name]);
        app.error(&m);
        return app.catalog_show_servers(false, Some(id));
    }
    app.catalog_open_server(id, false)
}

/// After the reader typed a password the saved servers asked for: the
/// sign-in under way goes on with it.
fn signed_in_after_answer(app: &mut App, id: &str, _: Endpoint) -> Vec<Effect> {
    app.catalog_password_typed(id)
}

/// One saved server, open in this session.
struct Server {
    client: Arc<Client>,
    /// The secret prefix of an address that holds a key; `None` for a
    /// plain address.
    prefix: Option<SecretPrefix>,
    /// The catalog's first page.
    root: SecretLink,
    /// What the server was opened with; a change rebuilds it.
    opened_as: Opened,
    /// The trail may be saved: a plain address, or a secret one whose
    /// key the prefix holds back.
    can_save: bool,
    /// Its levels, the catalog's first page first.
    levels: Vec<Level>,
    used: Instant,
    /// The saved password was tried; the next refusal asks the reader.
    password_tried: bool,
    /// Passwords refused in a row; at three, the reader is not asked
    /// again until they open the server again (B2).
    refusals: u8,
}

/// What a server was opened with: its entry's parts and what the saved
/// servers answered for it. Any change, read again before every request,
/// drops the open server with its client, pages and sign-in.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Opened {
    catalog: String,
    secret: bool,
    user: String,
    ca_file: String,
    gap_ms: u32,
    /// The saved place's mark: the address (its origin, when secret) and
    /// the user name, hashed ([`place::mark`]).
    mark: String,
    home: bool,
    plain_http: bool,
    digest: bool,
    has_password: bool,
    epoch: u64,
}

/// One level of a catalog: its pages loaded so far.
struct Level {
    link: SecretLink,
    title: String,
    entries: Vec<Entry>,
    next: Option<SecretLink>,
    seen: HashSet<SecretLink>,
    pages: usize,
    too_long: bool,
    search: Option<SearchTarget>,
    facets: Vec<FacetGroup>,
    web_page: Option<SecretLink>,
    loaded: bool,
    /// The row focused when the reader went in from here.
    focus: usize,
    bytes: usize,
    /// For search results: the words and where they were searched.
    words: Option<(SearchTarget, String)>,
}

impl Level {
    fn unloaded(link: SecretLink) -> Level {
        Level {
            link,
            title: String::new(),
            entries: Vec::new(),
            next: None,
            seen: HashSet::new(),
            pages: 0,
            too_long: false,
            search: None,
            facets: Vec::new(),
            web_page: None,
            loaded: false,
            focus: 0,
            bytes: 0,
            words: None,
        }
    }

    /// Fills the level with its first page.
    fn fill(&mut self, page: Page) {
        let focus = self.focus;
        let link = self.link.clone();
        let words = self.words.take();
        *self = Level::unloaded(link.clone());
        self.focus = focus;
        self.words = words;
        self.bytes = page.approx_bytes();
        self.title = page.title.clone();
        self.next = page.next().cloned();
        self.web_page = page.web_page().cloned();
        self.search = page.search.clone();
        self.facets = page.facets.clone();
        self.entries = page.entries;
        self.seen.insert(link);
        self.pages = 1;
        self.loaded = true;
        self.check_next();
    }

    /// A next link that repeats a page already loaded ends the level.
    fn check_next(&mut self) {
        if self.next.as_ref().is_some_and(|n| self.seen.contains(n)) {
            self.next = None;
        }
    }

    /// Drops the pages, keeping the link and the focus.
    fn unload(&mut self) {
        let mut empty = Level::unloaded(self.link.clone());
        empty.focus = self.focus;
        empty.words = self.words.take();
        *self = empty;
    }
}

/// What a list row is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Row {
    Server(String),
    AddServer,
    AddKnown,
    SearchAll,
    Search,
    SortFilter,
    Entry(usize),
    More,
    Action(BookAction),
    Format(usize),
    Fact,
    Facet(usize, usize),
    Found(usize),
    Skipped,
    /// "New since my last visit" (crate::catalog_check).
    NewSince,
}

/// A book's actions (D6, Part F).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BookAction {
    DownloadRead,
    DownloadLater,
    OtherFormats,
    Details,
    WebPage,
    DownloadSample,
    /// A downloaded book whose entry is newer (Part F, quick win 8).
    DownloadNewer,
}

/// Which list is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    /// The saved servers; `switch` for Switch catalog.
    Servers { switch: bool },
    /// The current server's deepest level.
    Level,
    /// The chosen book's actions.
    Actions,
    /// The chosen book's formats.
    Formats,
    /// The chosen book's details.
    Details,
    /// The level's sort and filter choices.
    Facets,
    /// Search all catalogs' results.
    SearchAll,
}

/// The book whose actions, formats or details are shown.
struct Chosen {
    server: String,
    entry: Box<Entry>,
    /// Where Backspace goes back to, and its row.
    back: View,
    back_focus: usize,
}

/// Search all catalogs, under way or done.
struct SearchAll {
    words: String,
    queue: VecDeque<String>,
    found: Vec<(String, Entry)>,
    /// Each server's epoch when its results came: a row of a server
    /// changed since (an edit, a consent taken back, Sign out, Forget) is
    /// never fetched.
    epochs: BTreeMap<String, u64>,
    skipped: Vec<String>,
}

/// What a request is for.
#[derive(Clone, Debug)]
enum JobWhat {
    /// A level to go into, below the current one.
    Push,
    /// The current level, asked again (Reload, a sort or filter choice).
    Replace,
    /// The current level's next page.
    More,
    /// The current level, not loaded (a place restored, or pages
    /// dropped); `restoring` falls back up when a saved level is gone.
    Fill { restoring: bool, gone: bool },
    /// Search all: this server's first page, to find its search.
    SearchAllRoot,
    /// Search all: this server's results.
    SearchAllResults,
}

/// A request under way.
struct Job {
    server: String,
    what: JobWhat,
    want: Want,
    rx: Receiver<Fetched>,
    cancel: Cancel,
    started: Instant,
    said: bool,
}

/// A request to send again after the reader's answer.
#[derive(Clone, Debug)]
pub(crate) struct Retry {
    server: String,
    what: JobWhat,
    want: Want,
}

/// A yes-or-no question about a request (B3, B4, R4, R12).
#[derive(Clone, Debug)]
pub(crate) enum Question {
    /// "Is this server on your own network?": the server's own request.
    Home(Retry, String),
    /// "Follow a link into your own network?": a link's request.
    PrivateLink(Retry, String),
    /// Signing in over plain HTTP.
    PlainHttp(Retry, String),
    /// An `http` link from an `https` catalog.
    PlainLink(Retry, String),
}

impl Question {
    fn retry(&self) -> &Retry {
        match self {
            Question::Home(r, _)
            | Question::PrivateLink(r, _)
            | Question::PlainHttp(r, _)
            | Question::PlainLink(r, _) => r,
        }
    }

    fn text(&self) -> &str {
        match self {
            Question::Home(_, t)
            | Question::PrivateLink(_, t)
            | Question::PlainHttp(_, t)
            | Question::PlainLink(_, t) => t,
        }
    }
}

/// The browser's state, in [`App`].
pub(crate) struct Browser {
    servers: BTreeMap<String, Server>,
    current: Option<String>,
    view: View,
    rows: Vec<Row>,
    filter: String,
    job: Option<Job>,
    pub(crate) question: Option<Question>,
    password_for: Option<Retry>,
    /// The server whose password the reader typed for the sign-in under
    /// way, not yet accepted by it. The saved servers hold the password
    /// itself, and remember it only once the server accepts it
    /// ([`App::catalog_learned`]); a refusal, a No or Escape drops it
    /// ([`App::catalog_password_refused`]).
    typed: Option<String>,
    chosen: Option<Chosen>,
    search_all: Option<SearchAll>,
    /// A password was just typed: the next page says "Signed in as".
    just_signed_in: bool,
    /// Test host names for every client opened, and those treated as
    /// public (the client's own test seam).
    #[cfg(test)]
    test_hosts: Option<TestHosts>,
}

/// Test host names with their addresses, and the names treated as public.
#[cfg(test)]
type TestHosts = (Vec<(String, std::net::SocketAddr)>, Vec<String>);

impl Default for Browser {
    fn default() -> Browser {
        Browser {
            servers: BTreeMap::new(),
            current: None,
            view: View::Servers { switch: false },
            rows: Vec::new(),
            filter: String::new(),
            job: None,
            question: None,
            password_for: None,
            typed: None,
            chosen: None,
            search_all: None,
            just_signed_in: false,
            #[cfg(test)]
            test_hosts: None,
        }
    }
}

impl Browser {
    fn level(&self) -> Option<&Level> {
        let id = self.current.as_ref()?;
        self.servers.get(id)?.levels.last()
    }

    fn level_mut(&mut self) -> Option<&mut Level> {
        let id = self.current.clone()?;
        self.servers.get_mut(&id)?.levels.last_mut()
    }

    /// The bytes of every page kept.
    fn bytes(&self) -> usize {
        self.servers
            .values()
            .flat_map(|s| s.levels.iter())
            .map(|l| l.bytes)
            .sum()
    }

    /// Keeps the pages within [`CACHE_BYTES`]: the least recently used
    /// other servers' pages go first, then the current one's levels above
    /// the one shown.
    fn trim(&mut self) {
        while self.bytes() > CACHE_BYTES {
            let current = self.current.clone();
            let oldest = self
                .servers
                .iter()
                .filter(|(id, s)| {
                    Some(*id) != current.as_ref() && s.levels.iter().any(|l| l.loaded)
                })
                .min_by_key(|(_, s)| s.used)
                .map(|(id, _)| id.clone());
            if let Some(id) = oldest {
                if let Some(s) = self.servers.get_mut(&id) {
                    s.levels.iter_mut().for_each(Level::unload);
                }
                continue;
            }
            let Some(s) = current.and_then(|id| self.servers.get_mut(&id)) else {
                return;
            };
            let n = s.levels.len();
            let Some(l) = s.levels[..n.saturating_sub(1)]
                .iter_mut()
                .find(|l| l.loaded)
            else {
                return;
            };
            l.unload();
        }
    }

    /// Drops the pages of servers left more than [`KEEP_FOR`] ago.
    fn expire(&mut self, now: Instant) {
        let current = self.current.clone();
        for (id, s) in &mut self.servers {
            if Some(id) != current.as_ref() && now.duration_since(s.used) > KEEP_FOR {
                s.levels.iter_mut().for_each(Level::unload);
            }
        }
    }
}

impl App {
    /// Server `id`'s catalog client and secret prefix, opening it if
    /// needed: for a download (lane 4b) to build a book's address with
    /// [`address_of`]. `Err` is the message saying why not.
    #[allow(dead_code)]
    pub(crate) fn catalog_client(
        &mut self,
        id: &str,
    ) -> Result<(Arc<Client>, Option<SecretPrefix>), String> {
        self.catalog_server_open(id)?;
        let s = &self.catalog_browse.servers[id];
        Ok((Arc::clone(&s.client), s.prefix.clone()))
    }

    /// Whether a book of server `id` is on this computer (R8), from the
    /// download record beside the books (crate::catalog_download).
    pub(crate) fn catalog_local(&self, server: &str, entry: &Entry) -> Local {
        self.catalog_download_local(server, entry)
    }

    /// Whether the catalog list shows book `entry` of server `server` now:
    /// its actions, formats or details (crate::catalog_download).
    pub(crate) fn catalog_showing_book(&self, server: &str, entry: &str) -> bool {
        let b = &self.catalog_browse;
        self.list == Some(ListKind::Catalog)
            && matches!(b.view, View::Actions | View::Formats | View::Details)
            && b.chosen
                .as_ref()
                .is_some_and(|c| c.server == server && c.entry.id == entry)
    }

    /// A book's download, chosen from its actions: `link` is the index
    /// of one of [`Entry::downloads`] (or of [`Entry::samples`] when
    /// `sample`), `None` for the best format; `read` opens it when done
    /// (crate::catalog_download). The list stays unless a question or the
    /// book takes its place.
    pub(crate) fn catalog_download(
        &mut self,
        server: &str,
        entry: &Entry,
        link: Option<usize>,
        sample: bool,
        read: bool,
    ) -> Vec<Effect> {
        match self.catalog_download_chosen(server, entry, link, sample, read) {
            Some(effects) => effects,
            None => self.catalog_reshow_quiet(),
        }
    }

    // ---- Commands ----

    /// Catalogs: the saved servers. No request is made.
    pub(crate) fn catalog_servers_command(&mut self) -> Vec<Effect> {
        self.catalog_show_servers(false, None)
    }

    /// Switch catalog: the saved catalogs, to open one.
    pub(crate) fn catalog_switch_command(&mut self) -> Vec<Effect> {
        self.catalog_show_servers(true, None)
    }

    /// Search this catalog: asks for words, when the level shown offers a
    /// search; with no catalog open, the servers list.
    pub(crate) fn catalog_search_command(&mut self) -> Vec<Effect> {
        let Some(id) = self.catalog_browse.current.clone() else {
            return self.catalog_show_servers(false, None);
        };
        if self.catalog_search_target().is_none() {
            let name = self.catalog_server_name(&id);
            let m = self.msg_args("catalog-search-not-offered", &args!["server" => name]);
            self.tell(&m);
            return self.catalog_reshow_quiet();
        }
        self.prompt(PromptPurpose::CatalogSearch)
    }

    /// Search all catalogs: asks for words.
    pub(crate) fn catalog_search_all_command(&mut self) -> Vec<Effect> {
        if self.catalog_search_all_ids().is_empty() {
            return self.catalog_say_no_server();
        }
        self.prompt(PromptPurpose::CatalogSearchAll)
    }

    /// Reload: the level shown, asked again.
    pub(crate) fn catalog_reload_command(&mut self) -> Vec<Effect> {
        let level = self
            .catalog_browse
            .level()
            .map(|l| (l.link.clone(), l.words.clone()));
        let (Some(id), Some((link, words))) = (self.catalog_browse.current.clone(), level) else {
            let m = self.msg("catalog-no-reload");
            self.tell(&m);
            return vec![Effect::Redraw];
        };
        self.catalog_browse.view = View::Level;
        let want = match words {
            Some((target, words)) => Want::Search(target, words),
            None => Want::Page(link),
        };
        self.catalog_start(&id, JobWhat::Replace, want);
        self.catalog_reshow_quiet()
    }

    // ---- The lists ----

    /// The servers list, or Switch catalog's.
    fn catalog_show_servers(&mut self, switch: bool, focus_on: Option<&str>) -> Vec<Effect> {
        let b = &mut self.catalog_browse;
        b.view = View::Servers { switch };
        b.filter.clear();
        let any = self
            .settings
            .catalogs
            .servers
            .keys()
            .any(|id| !switch || self.catalog_browse.servers.contains_key(id));
        if !any && switch {
            let m = self.msg("catalog-none-open");
            self.tell(&m);
            return vec![Effect::Redraw];
        }
        let rows = self.catalog_rows();
        let focus = focus_on
            .and_then(|id| rows.iter().position(|r| *r == Row::Server(id.to_owned())))
            .unwrap_or(0);
        let intro = (!any).then(|| {
            format!(
                "{}\n{}",
                self.msg("catalog-no-server"),
                self.msg("catalog-servers-empty-hint")
            )
        });
        self.catalog_present(focus, intro.as_deref())
    }

    /// "No server is saved", when there is none to open or search.
    fn catalog_say_no_server(&mut self) -> Vec<Effect> {
        let m = self.msg("catalog-no-server");
        self.tell(&m);
        vec![Effect::Redraw]
    }

    /// The rows of the view shown.
    fn catalog_rows(&self) -> Vec<Row> {
        let b = &self.catalog_browse;
        let mut rows = Vec::new();
        match b.view {
            View::Servers { switch } => {
                // Switch catalog lists the servers open now (D3).
                for id in self.settings.catalogs.servers.keys() {
                    if !switch || b.servers.contains_key(id) {
                        rows.push(Row::Server(id.clone()));
                    }
                }
                if !switch {
                    rows.extend([Row::AddServer, Row::AddKnown, Row::SearchAll]);
                }
            }
            View::Level => {
                let Some(level) = b.level() else {
                    return rows;
                };
                let filter = b.filter.to_lowercase();
                // On a catalog's first page, the books the quiet check
                // found new, first (Part G).
                let first_page = b.current.as_ref().and_then(|id| b.servers.get(id));
                if filter.is_empty()
                    && first_page.is_some_and(|s| s.levels.len() == 1)
                    && b.current
                        .as_ref()
                        .is_some_and(|id| self.catalog_found(id).is_some())
                {
                    rows.push(Row::NewSince);
                }
                if filter.is_empty() {
                    // Every level that can be searched, results included (R8).
                    if self.catalog_search_target().is_some() {
                        rows.push(Row::Search);
                    }
                    if !level.facets.is_empty() {
                        rows.push(Row::SortFilter);
                    }
                }
                let words = self.catalog_row_words();
                let server = b.current.clone().unwrap_or_default();
                for (i, e) in level.entries.iter().enumerate() {
                    if filter.is_empty()
                        || filter_text(&e.row(&words, self.catalog_local(&server, e)))
                            .contains(&filter)
                    {
                        rows.push(Row::Entry(i));
                    }
                }
                // "More" loads the next page; a filter looks only at the
                // rows loaded.
                if filter.is_empty() && level.next.is_some() && !level.too_long {
                    rows.push(Row::More);
                }
            }
            View::Actions => {
                if let Some(c) = &b.chosen {
                    // A newer copy in the catalog: its download comes first.
                    if self.catalog_local(&c.server, &c.entry) == Local::NewerCopy {
                        rows.push(Row::Action(BookAction::DownloadNewer));
                    }
                    rows.extend(book_actions(&c.entry).into_iter().map(Row::Action));
                }
            }
            View::Formats => {
                if let Some(c) = &b.chosen {
                    rows.extend((0..c.entry.downloads().len()).map(Row::Format));
                }
            }
            View::Details => {
                if let Some(c) = &b.chosen {
                    let n = details::facts(self.cat(), &c.entry, "", "").len();
                    rows.extend(std::iter::repeat_n(Row::Fact, n));
                }
            }
            View::Facets => {
                if let Some(level) = b.level() {
                    for (g, group) in level.facets.iter().enumerate() {
                        rows.extend((0..group.facets.len()).map(|f| Row::Facet(g, f)));
                    }
                }
            }
            View::SearchAll => {
                if let Some(s) = &b.search_all {
                    let filter = b.filter.to_lowercase();
                    let words = self.catalog_row_words();
                    for (i, (server, e)) in s.found.iter().enumerate() {
                        if filter.is_empty()
                            || filter_text(&e.row(&words, self.catalog_local(server, e)))
                                .contains(&filter)
                        {
                            rows.push(Row::Found(i));
                        }
                    }
                    if filter.is_empty() {
                        rows.extend(std::iter::repeat_n(Row::Skipped, s.skipped.len()));
                    }
                }
            }
        }
        rows
    }

    /// The words of a book's row in the interface's language (R8).
    fn catalog_row_words(&self) -> RowWords {
        let c = self.catalog();
        RowWords {
            protected: c.tr("name-catalog-row-protected"),
            borrow: c.tr("name-catalog-row-borrow"),
            buy: c.tr("name-catalog-row-buy"),
            subscribe: c.tr("name-catalog-row-subscribe"),
            sample: c.tr("name-catalog-row-sample"),
            downloaded: c.tr("name-catalog-row-downloaded"),
            newer_copy: c.tr("name-catalog-row-newer"),
            and_others: c.tr("name-catalog-row-and-others"),
            untitled: c.tr("name-catalog-row-untitled"),
            count: Box::new(move |n| c.fmt("name-catalog-row-count", &args!["count" => n])),
        }
    }

    /// The host name of an open server, to show in place of its address.
    fn catalog_host(&self, id: &str) -> String {
        self.catalog_browse
            .servers
            .get(id)
            .map(|s| s.client.server().host())
            .unwrap_or_default()
    }

    /// The text of `row`.
    fn catalog_row_text(
        &self,
        row: &Row,
        words: &RowWords,
        facts: &mut std::vec::IntoIter<String>,
    ) -> String {
        let b = &self.catalog_browse;
        match row {
            Row::Server(id) => self.catalog_check_row(id, self.catalog_server_row(id)),
            Row::AddServer => self.msg("name-catalog-add"),
            Row::AddKnown => self.msg("name-catalog-add-known"),
            Row::SearchAll => self.msg("name-catalog-search-all"),
            Row::Search => self.msg("name-catalog-search"),
            Row::SortFilter => self.msg("name-catalog-sort-filter"),
            Row::Entry(i) => {
                let server = b.current.clone().unwrap_or_default();
                b.level()
                    .and_then(|l| l.entries.get(*i))
                    .map(|e| e.row(words, self.catalog_local(&server, e)))
                    .unwrap_or_default()
            }
            Row::More => {
                let page = b.level().map_or(2, |l| l.pages + 1);
                self.msg_args("name-catalog-more", &args!["page" => page])
            }
            Row::Action(a) => self.msg(match a {
                BookAction::DownloadRead => "name-catalog-download-read",
                BookAction::DownloadLater => "name-catalog-download-later",
                BookAction::OtherFormats => "name-catalog-other-formats",
                BookAction::Details => "name-catalog-details",
                BookAction::WebPage => "name-catalog-web-page",
                BookAction::DownloadSample => "name-catalog-download-sample",
                BookAction::DownloadNewer => "name-catalog-download-newer",
            }),
            Row::Format(i) => b
                .chosen
                .as_ref()
                .and_then(|c| {
                    c.entry
                        .downloads()
                        .get(*i)
                        .map(|l| details::format_row(self.cat(), l))
                })
                .unwrap_or_default(),
            Row::Fact => facts.next().unwrap_or_default(),
            Row::Facet(g, f) => {
                let Some(group) = b.level().and_then(|l| l.facets.get(*g)) else {
                    return String::new();
                };
                let Some(facet) = group.facets.get(*f) else {
                    return String::new();
                };
                let id = if facet.active {
                    "name-catalog-facet-chosen"
                } else {
                    "name-catalog-facet"
                };
                self.msg_args(
                    id,
                    &args!["group" => group.name.as_str(), "facet" => facet.title.as_str()],
                )
            }
            Row::Found(i) => {
                let Some((server, e)) = b.search_all.as_ref().and_then(|s| s.found.get(*i)) else {
                    return String::new();
                };
                let name = self.catalog_server_name(server);
                let row = e.row(words, self.catalog_local(server, e));
                self.msg_args(
                    "name-catalog-search-all-row",
                    &args!["server" => name, "row" => row],
                )
            }
            Row::Skipped => facts.next().unwrap_or_default(),
            Row::NewSince => self.catalog_new_since_row(b.current.as_deref().unwrap_or_default()),
        }
    }

    /// The list's title: where the reader is.
    fn catalog_title(&self) -> String {
        let b = &self.catalog_browse;
        // A catalog's title, cleaned and cut as in a row (R7).
        let cut = |t: &str| textweaver_catalog::clean_text(t, textweaver_catalog::ROW_TITLE_MAX);
        let chosen_title = || {
            b.chosen
                .as_ref()
                .map(|c| cut(&c.entry.title))
                .unwrap_or_default()
        };
        match b.view {
            View::Servers { switch: false } => self.msg("name-catalogs"),
            View::Servers { switch: true } => self.msg("name-catalog-switch"),
            View::Level => {
                let id = b.current.clone().unwrap_or_default();
                match b.level() {
                    Some(l) if !l.title.is_empty() => cut(&l.title),
                    _ => self.catalog_server_name(&id),
                }
            }
            View::Actions => chosen_title(),
            View::Formats => self.msg_args(
                "name-catalog-formats-title",
                &args!["title" => chosen_title()],
            ),
            View::Details => self.msg_args(
                "name-catalog-details-title",
                &args!["title" => chosen_title()],
            ),
            View::Facets => {
                let title = b.level().map(|l| cut(&l.title)).unwrap_or_default();
                self.msg_args("name-catalog-sort-filter-title", &args!["title" => title])
            }
            View::SearchAll => {
                let words = b
                    .search_all
                    .as_ref()
                    .map(|s| s.words.clone())
                    .unwrap_or_default();
                self.msg_args("name-catalog-search-all-title", &args!["words" => words])
            }
        }
    }

    /// Shows the view's list, focused on row `focus`, after saying
    /// `intro` (a routine message, R12).
    fn catalog_present(&mut self, focus: usize, intro: Option<&str>) -> Vec<Effect> {
        let rows = self.catalog_rows();
        let words = self.catalog_row_words();
        // The details' and the skipped servers' texts, in row order.
        let texts: Vec<String> = match self.catalog_browse.view {
            View::Details => self.catalog_facts(),
            View::SearchAll => self
                .catalog_browse
                .search_all
                .as_ref()
                .map(|s| s.skipped.clone())
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let mut texts = texts.into_iter();
        let items: Vec<String> = rows
            .iter()
            .map(|r| self.catalog_row_text(r, &words, &mut texts))
            .collect();
        let title = self.catalog_title();
        self.catalog_browse.rows = rows;
        self.list = Some(ListKind::Catalog);
        self.pending_list_focus = Some(focus.min(items.len().saturating_sub(1)));
        if let Some(intro) = intro {
            self.note(intro);
        }
        vec![Effect::ShowList { title, items }]
    }

    /// The chosen book's details, one fact a row.
    fn catalog_facts(&self) -> Vec<String> {
        let Some(c) = &self.catalog_browse.chosen else {
            return Vec::new();
        };
        let name = self.catalog_server_name(&c.server);
        let host = self.catalog_host(&c.server);
        details::facts(self.cat(), &c.entry, &name, &host)
    }

    /// The view shown again as it was, without a word: after a request
    /// starts, a question, or a message that said what happened.
    pub(crate) fn catalog_reshow_quiet(&mut self) -> Vec<Effect> {
        if self.catalog_browse.view == View::Level
            && !self.catalog_browse.level().is_some_and(|l| l.loaded)
        {
            // Nothing loaded to show: the servers list, on the server.
            let id = self.catalog_browse.current.clone();
            self.catalog_browse.view = View::Servers { switch: false };
            let rows = self.catalog_rows();
            let focus = id
                .and_then(|id| rows.iter().position(|r| *r == Row::Server(id.clone())))
                .unwrap_or(0);
            self.list_reshow_quiet = true;
            return self.catalog_present(focus, None);
        }
        let focus = self
            .list_model
            .as_ref()
            .map(|l| l.selected)
            .or(self.pending_list_focus)
            .unwrap_or(0);
        self.list_reshow_quiet = true;
        self.catalog_present(focus, None)
    }

    /// The list's row `n` was focused when Enter chose it.
    fn catalog_focus(&self) -> usize {
        self.list_model.as_ref().map_or(0, |l| l.selected)
    }

    /// "Classics, 105 entries." or "Empty: Classics lists nothing."
    fn catalog_level_intro(&self) -> String {
        let Some(level) = self.catalog_browse.level() else {
            return String::new();
        };
        let title = self.catalog_title();
        if let Some((_, words)) = &level.words {
            let n = level.entries.len();
            return if n == 0 {
                self.msg_args("catalog-search-none", &args!["words" => words.as_str()])
            } else {
                self.msg_args(
                    "catalog-search-results",
                    &args!["count" => n, "words" => words.as_str()],
                )
            };
        }
        if level.entries.is_empty() {
            return self.msg_args("catalog-level-empty", &args!["title" => title]);
        }
        // Books, groups, or entries for a mix (D2).
        let groups = level
            .entries
            .iter()
            .filter(|e| e.level_link().is_some())
            .count();
        let unit = if groups == 0 {
            "books"
        } else if groups == level.entries.len() {
            "groups"
        } else {
            "entries"
        };
        self.msg_args(
            "catalog-level-entered-unit",
            &args!["title" => title, "count" => level.entries.len(), "unit" => unit],
        )
    }

    /// The current level shown, with its introduction.
    fn catalog_show_level(&mut self, focus: usize, extra: Option<String>) -> Vec<Effect> {
        self.catalog_browse.view = View::Level;
        self.catalog_browse.filter.clear();
        let mut intro = self.catalog_level_intro();
        // Only once the server took the password (R9).
        let signed_in = self
            .catalog_browse
            .current
            .as_ref()
            .and_then(|id| self.catalog_browse.servers.get(id))
            .is_some_and(|s| s.client.signed_in());
        if signed_in && std::mem::take(&mut self.catalog_browse.just_signed_in) {
            let user = self
                .catalog_browse
                .current
                .as_ref()
                .and_then(|id| self.settings.catalogs.servers.get(id))
                .map(|e| e.username.clone())
                .unwrap_or_default();
            let signed = self.msg_args("catalog-signed-in", &args!["user" => user]);
            intro = format!("{signed} {intro}");
        }
        if let Some(extra) = extra {
            intro = format!("{extra} {intro}");
        }
        self.catalog_present(focus, Some(&intro))
    }

    // ---- Keys ----

    /// A key in the catalog list; `None` leaves it to the list's own
    /// handling (moving, letters in lists that do not filter, Escape).
    pub(crate) fn catalog_list_key(&mut self, key: ListKey) -> Option<Vec<Effect>> {
        if self.list != Some(ListKind::Catalog) {
            return None;
        }
        let view = self.catalog_browse.view;
        let filters = matches!(view, View::Level | View::SearchAll);
        let n = self.catalog_focus();
        Some(match key {
            ListKey::Backspace if filters && !self.catalog_browse.filter.is_empty() => {
                self.catalog_browse.filter.pop();
                self.catalog_filtered()
            }
            ListKey::Backspace | ListKey::Left => match view {
                View::Servers { .. } if key == ListKey::Backspace => return None,
                View::Servers { .. } => vec![Effect::Redraw],
                _ => self.catalog_up(),
            },
            ListKey::Right => match self.catalog_browse.rows.get(n) {
                Some(Row::Entry(_) | Row::Server(_) | Row::Found(_)) => {
                    self.list_model = None;
                    self.catalog_choose(n)
                }
                _ => vec![Effect::Redraw],
            },
            ListKey::Char(c) if filters && !c.is_control() => {
                if c == ' ' && self.catalog_browse.filter.is_empty() {
                    return Some(vec![Effect::Redraw]);
                }
                self.catalog_browse.filter.push(c);
                self.catalog_filtered()
            }
            ListKey::Details => self.catalog_say_row(n),
            ListKey::Delete
            | ListKey::Rename
            | ListKey::ChooseHere
            | ListKey::Sort
            | ListKey::ShowAll => vec![Effect::Redraw],
            _ => return None,
        })
    }

    /// The rows again after the filter changed, with how many match.
    fn catalog_filtered(&mut self) -> Vec<Effect> {
        let filter = self.catalog_browse.filter.clone();
        let rows = self.catalog_rows();
        let matched = rows
            .iter()
            .filter(|r| matches!(r, Row::Entry(_) | Row::Found(_)))
            .count();
        if matched == 0 && !filter.is_empty() {
            self.catalog_browse.filter.pop();
            let m = self.msg_args("lists-filter-none-items", &args!["query" => filter]);
            self.tell(&m);
            return vec![Effect::Redraw];
        }
        let m = if filter.is_empty() {
            self.msg_args("lists-filter-cleared-items", &args!["n" => matched])
        } else {
            self.msg_args("lists-filter-matched-items", &args!["n" => matched])
        };
        self.list_reshow_quiet = true;
        self.tell(&m);
        self.catalog_present(0, None)
    }

    /// Say Status on a row: a book's details, read out; another row's
    /// text.
    fn catalog_say_row(&mut self, n: usize) -> Vec<Effect> {
        let entry = match self.catalog_browse.rows.get(n) {
            Some(Row::Entry(i)) => self
                .catalog_browse
                .level()
                .and_then(|l| l.entries.get(*i))
                .cloned()
                .zip(self.catalog_browse.current.clone()),
            Some(Row::Found(i)) => self
                .catalog_browse
                .search_all
                .as_ref()
                .and_then(|s| s.found.get(*i))
                .map(|(id, e)| (e.clone(), id.clone())),
            _ => None,
        };
        let text = match entry {
            Some((e, id)) if e.kind() == EntryKind::Book => {
                let name = self.catalog_server_name(&id);
                let host = self.catalog_host(&id);
                details::facts(self.cat(), &e, &name, &host).join(" ")
            }
            _ => self
                .list_model
                .as_ref()
                .and_then(|l| l.items.get(n).cloned())
                .unwrap_or_default(),
        };
        self.tell(&text);
        vec![Effect::Redraw]
    }

    /// Backspace or Left: up a level, or back from a book's actions.
    fn catalog_up(&mut self) -> Vec<Effect> {
        let b = &mut self.catalog_browse;
        b.filter.clear();
        match b.view {
            View::SearchAll => {
                b.search_all = None;
                self.catalog_show_servers(false, None)
            }
            View::Actions => {
                let Some(c) = b.chosen.take() else {
                    return self.catalog_show_servers(false, None);
                };
                b.view = c.back;
                self.catalog_present(c.back_focus, None)
            }
            View::Formats | View::Details => {
                // Back on the action that opened the list.
                let from = if b.view == View::Formats {
                    BookAction::OtherFormats
                } else {
                    BookAction::Details
                };
                b.view = View::Actions;
                let rows = self.catalog_rows();
                let focus = rows
                    .iter()
                    .position(|r| *r == Row::Action(from))
                    .unwrap_or(0);
                self.catalog_present(focus, None)
            }
            View::Facets => {
                b.view = View::Level;
                let rows = self.catalog_rows();
                let focus = rows.iter().position(|r| *r == Row::SortFilter).unwrap_or(0);
                self.catalog_present(focus, None)
            }
            View::Servers { .. } => vec![Effect::Redraw],
            View::Level => {
                let Some(id) = b.current.clone() else {
                    return self.catalog_show_servers(false, None);
                };
                let Some(s) = b.servers.get_mut(&id) else {
                    return self.catalog_show_servers(false, None);
                };
                if s.levels.len() <= 1 {
                    return self.catalog_show_servers(false, Some(&id));
                }
                s.levels.pop();
                s.used = Instant::now();
                self.catalog_save_place(&id);
                let parent = self.catalog_browse.level().map(|l| (l.loaded, l.focus));
                match parent {
                    Some((true, focus)) => self.catalog_show_level(focus, None),
                    _ => {
                        let link = self.catalog_browse.level().map(|l| l.link.clone());
                        let Some(link) = link else {
                            return self.catalog_show_servers(false, Some(&id));
                        };
                        self.catalog_start(
                            &id,
                            JobWhat::Fill {
                                restoring: false,
                                gone: false,
                            },
                            Want::Page(link),
                        );
                        self.catalog_reshow_quiet()
                    }
                }
            }
        }
    }

    /// A catalog request is under way.
    pub(crate) fn catalog_job_running(&self) -> bool {
        self.catalog_browse.job.is_some()
    }

    /// Escape, or the list's Cancel: stops a request and stays; else
    /// back from a book's lists; else leaves.
    pub(crate) fn catalog_cancelled(&mut self) -> Vec<Effect> {
        if let Some(job) = self.catalog_browse.job.take() {
            job.cancel.store(true, Ordering::Relaxed);
            self.catalog_drop_typed(&job.server);
            if matches!(job.what, JobWhat::SearchAllRoot | JobWhat::SearchAllResults)
                && self.catalog_browse.search_all.is_some()
            {
                // Escape stops and stays (R8): the results so far, and
                // every server not answered listed as stopped.
                let mut not_asked = vec![job.server];
                if let Some(s) = self.catalog_browse.search_all.as_mut() {
                    not_asked.extend(s.queue.drain(..));
                }
                for id in not_asked {
                    let name = self.catalog_server_name(&id);
                    let m = self.msg_args("name-catalog-stopped-row", &args!["server" => name]);
                    if let Some(s) = self.catalog_browse.search_all.as_mut() {
                        s.skipped.push(m);
                    }
                }
                let m = self.msg("catalog-stopped");
                self.tell(&m);
                self.list = Some(ListKind::Catalog);
                return self.catalog_search_all_done();
            }
            let m = self.msg("catalog-stopped");
            self.tell(&m);
            self.list = Some(ListKind::Catalog);
            return self.catalog_reshow_quiet();
        }
        if matches!(
            self.catalog_browse.view,
            View::Actions | View::Formats | View::Details | View::Facets
        ) {
            self.list = Some(ListKind::Catalog);
            return self.catalog_up();
        }
        self.catalog_browse.filter.clear();
        self.list = None;
        let msg = self.msg("common-cancelled");
        self.say_closed(
            &msg,
            textweaver_a11y::Verbosity::Normal,
            textweaver_a11y::Importance::Routine,
        );
        vec![Effect::Redraw]
    }

    // ---- Choosing ----

    /// Enter on row `n`.
    pub(crate) fn catalog_choose(&mut self, n: usize) -> Vec<Effect> {
        self.list = Some(ListKind::Catalog);
        let Some(row) = self.catalog_browse.rows.get(n).cloned() else {
            return self.catalog_reshow_quiet();
        };
        self.pending_list_focus = Some(n);
        match row {
            Row::Server(id) => {
                let switch = matches!(self.catalog_browse.view, View::Servers { switch: true });
                self.catalog_open_server(&id, switch)
            }
            Row::AddServer => self.dispatch_inner(Command::Action(ActionId::CatalogAdd)),
            Row::AddKnown => self.dispatch_inner(Command::Action(ActionId::CatalogAddKnown)),
            Row::SearchAll => self.catalog_search_all_command(),
            Row::Search => self.prompt(PromptPurpose::CatalogSearch),
            Row::SortFilter => {
                self.catalog_browse.view = View::Facets;
                let active = self
                    .catalog_browse
                    .level()
                    .map(|l| {
                        l.facets
                            .iter()
                            .flat_map(|g| g.facets.iter())
                            .position(|f| f.active)
                            .unwrap_or(0)
                    })
                    .unwrap_or(0);
                self.catalog_present(active, None)
            }
            Row::Entry(i) => {
                let Some(id) = self.catalog_browse.current.clone() else {
                    return self.catalog_reshow_quiet();
                };
                let Some(entry) = self
                    .catalog_browse
                    .level()
                    .and_then(|l| l.entries.get(i))
                    .cloned()
                else {
                    return self.catalog_reshow_quiet();
                };
                if let Some(l) = self.catalog_browse.level_mut() {
                    l.focus = n;
                }
                self.catalog_entry_chosen(&id, entry, View::Level, n)
            }
            Row::Found(i) => {
                let Some((id, entry)) = self
                    .catalog_browse
                    .search_all
                    .as_ref()
                    .and_then(|s| s.found.get(i))
                    .cloned()
                else {
                    return self.catalog_reshow_quiet();
                };
                let found_at = self
                    .catalog_browse
                    .search_all
                    .as_ref()
                    .and_then(|s| s.epochs.get(&id).copied());
                if self.catalog_server(&id).is_none()
                    || found_at != Some(self.catalog_server_epoch(&id))
                {
                    // Found under what the server was then: its links are
                    // never fetched under what it is now.
                    let name = self.catalog_server_name(&id);
                    let m = self.msg_args("catalog-search-all-stale", &args!["server" => name]);
                    self.error(&m);
                    return self.catalog_reshow_quiet();
                }
                self.catalog_entry_chosen(&id, entry, View::SearchAll, n)
            }
            Row::More => {
                let Some(id) = self.catalog_browse.current.clone() else {
                    return self.catalog_reshow_quiet();
                };
                let Some(next) = self.catalog_browse.level().and_then(|l| l.next.clone()) else {
                    return self.catalog_reshow_quiet();
                };
                self.catalog_start(&id, JobWhat::More, Want::Page(next));
                self.catalog_reshow_quiet()
            }
            Row::Action(a) => self.catalog_action(a),
            Row::Format(i) => {
                let Some(c) = self.catalog_browse.chosen.as_ref() else {
                    return self.catalog_reshow_quiet();
                };
                let (server, entry) = (c.server.clone(), c.entry.clone());
                self.catalog_download(&server, &entry, Some(i), false, true)
            }
            Row::Facet(g, f) => {
                let Some(id) = self.catalog_browse.current.clone() else {
                    return self.catalog_reshow_quiet();
                };
                let href = self
                    .catalog_browse
                    .level()
                    .and_then(|l| l.facets.get(g))
                    .and_then(|grp| grp.facets.get(f))
                    .map(|facet| facet.href.clone());
                let Some(href) = href else {
                    return self.catalog_reshow_quiet();
                };
                self.catalog_browse.view = View::Level;
                self.catalog_start(&id, JobWhat::Replace, Want::Page(href));
                self.catalog_reshow_quiet()
            }
            Row::Fact | Row::Skipped => self.catalog_reshow_quiet(),
            Row::NewSince => self.catalog_new_since_level(n),
        }
    }

    /// "New since my last visit": the books the quiet check found new on
    /// this server, as a level of their own, from memory; nothing is asked
    /// for. Reload asks for the level they were found in, whole.
    fn catalog_new_since_level(&mut self, n: usize) -> Vec<Effect> {
        let Some(id) = self.catalog_browse.current.clone() else {
            return self.catalog_reshow_quiet();
        };
        let Some((link, entries)) = self.catalog_found(&id) else {
            return self.catalog_reshow_quiet();
        };
        let title = self.msg("name-catalog-new-since-title");
        let Some(s) = self.catalog_browse.servers.get_mut(&id) else {
            return self.catalog_reshow_quiet();
        };
        if let Some(top) = s.levels.last_mut() {
            top.focus = n;
        }
        let mut level = Level::unloaded(link.clone());
        level.title = title;
        level.entries = entries;
        level.seen.insert(link);
        level.pages = 1;
        level.loaded = true;
        s.levels.push(level);
        self.catalog_show_level(0, None)
    }

    /// An entry chosen: a level is gone into; a book shows its actions,
    /// after one sentence when it cannot simply be downloaded (Part F).
    fn catalog_entry_chosen(
        &mut self,
        id: &str,
        entry: Entry,
        back: View,
        back_focus: usize,
    ) -> Vec<Effect> {
        if entry.kind() == EntryKind::Level {
            let Some(link) = entry.level_link().map(|l| l.href.clone()) else {
                return self.catalog_reshow_quiet();
            };
            if self.catalog_browse.current.as_deref() != Some(id) {
                if let Err(m) = self.catalog_server_open(id) {
                    self.error(&m);
                    return self.catalog_reshow_quiet();
                }
                self.catalog_browse.current = Some(id.to_owned());
            }
            self.catalog_start(id, JobWhat::Push, Want::Page(link));
            return self.catalog_reshow_quiet();
        }
        let sentence = details::state_sentence(self.cat(), &entry);
        self.catalog_browse.chosen = Some(Chosen {
            server: id.to_owned(),
            entry: Box::new(entry),
            back,
            back_focus,
        });
        self.catalog_browse.view = View::Actions;
        self.catalog_present(0, sentence.as_deref())
    }

    /// One of a book's actions.
    fn catalog_action(&mut self, action: BookAction) -> Vec<Effect> {
        let Some(c) = self.catalog_browse.chosen.as_ref() else {
            return self.catalog_reshow_quiet();
        };
        let (server, entry) = (c.server.clone(), c.entry.clone());
        match action {
            BookAction::DownloadRead => self.catalog_download(&server, &entry, None, false, true),
            BookAction::DownloadLater => self.catalog_download(&server, &entry, None, false, false),
            BookAction::DownloadSample => self.catalog_download(&server, &entry, None, true, true),
            // The downloads lane keeps the old file and saves the new one
            // beside it; it opens when whole, as "Download and read" does.
            BookAction::DownloadNewer => self.catalog_download(&server, &entry, None, false, true),
            BookAction::OtherFormats => {
                self.catalog_browse.view = View::Formats;
                self.catalog_present(0, None)
            }
            BookAction::Details => {
                self.catalog_browse.view = View::Details;
                self.catalog_present(0, None)
            }
            BookAction::WebPage => self.catalog_web_page(&server, &entry),
        }
    }

    /// Open the web page: the entry's own page; else the catalog's site,
    /// by its host name, when its address holds no key (R2); else none.
    /// Asked first, naming the host.
    fn catalog_web_page(&mut self, server: &str, entry: &Entry) -> Vec<Effect> {
        let own = entry
            .web_page()
            .filter(|l| !l.is_under_secret())
            .and_then(|l| Some((l.address(None)?, l.host()?)));
        let site = || {
            let s = self.catalog_browse.servers.get(server)?;
            let address = s.client.server();
            if address.is_secret() {
                return None;
            }
            let scheme = if address.is_https() { "https" } else { "http" };
            let host = address.host();
            let shown = if host.contains(':') {
                format!("[{host}]")
            } else {
                host.clone()
            };
            Some((format!("{scheme}://{shown}/"), host))
        };
        match own.or_else(site) {
            Some((target, host)) => {
                let q = self.msg_args("catalog-web-page-ask", &args!["host" => host]);
                self.offer_open(target, &q);
                vec![Effect::Redraw]
            }
            None => {
                let m = self.msg("catalog-no-web-page");
                self.tell(&m);
                self.catalog_reshow_quiet()
            }
        }
    }

    // ---- Servers ----

    /// Server `id` is open and still matches its entry and what the saved
    /// servers answer.
    fn catalog_fresh(&self, id: &str) -> bool {
        self.catalog_browse
            .servers
            .get(id)
            .is_some_and(|s| Some(&s.opened_as) == self.catalog_opened_now(id).as_ref())
    }

    /// After browsing itself told the saved servers something (an answer,
    /// a proven password, a refusal): the open server is opened with what
    /// they answer now, and its client already holds it.
    fn catalog_refresh_opened(&mut self, id: &str) {
        if let Some(now) = self.catalog_opened_now(id)
            && let Some(s) = self.catalog_browse.servers.get_mut(id)
        {
            s.opened_as = now;
        }
    }

    /// Drops open server `id`: its request under way, its client with any
    /// sign-in and the reader's yes held in it, its pages, and a password
    /// typed and not yet proven.
    fn catalog_drop_server(&mut self, id: &str) {
        if self
            .catalog_browse
            .job
            .as_ref()
            .is_some_and(|j| j.server == id)
            && let Some(job) = self.catalog_browse.job.take()
        {
            job.cancel.store(true, Ordering::Relaxed);
        }
        if let Some(s) = self.catalog_browse.servers.remove(id) {
            s.client.sign_out();
        }
        let b = &mut self.catalog_browse;
        if b.typed.as_deref() == Some(id) {
            b.typed = None;
        }
        if b.password_for.as_ref().is_some_and(|r| r.server == id) {
            b.password_for = None;
        }
        if b.question.as_ref().is_some_and(|q| q.retry().server == id) {
            b.question = None;
        }
        if b.chosen.as_ref().is_some_and(|c| c.server == id) {
            b.chosen = None;
        }
    }

    /// Server `id` changed outside browsing (the saved servers call this
    /// after a save of its form, Sign out or Forget a saved password):
    /// the open server is dropped with its client, pages and sign-in, and
    /// opened afresh at its next use. The saved place stays, and is used
    /// again only if the address and user name are the same.
    ///
    /// When the server's levels were on screen, the servers list is shown
    /// in their place.
    pub(crate) fn catalog_server_changed(&mut self, id: &str) -> Vec<Effect> {
        self.catalog_drop_server(id);
        self.catalog_downloads_server_changed(id);
        let shown = self.catalog_browse.current.as_deref() == Some(id)
            && !matches!(self.catalog_browse.view, View::Servers { .. });
        if self.catalog_browse.current.as_deref() == Some(id) {
            self.catalog_browse.current = None;
        }
        if shown && self.list == Some(ListKind::Catalog) {
            return self.catalog_show_servers(false, Some(id));
        }
        vec![Effect::Redraw]
    }

    /// Server `id` was forgotten (R9): as [`catalog_server_changed`], and
    /// its saved place is removed.
    ///
    /// [`catalog_server_changed`]: Self::catalog_server_changed
    pub(crate) fn catalog_server_forgotten(&mut self, id: &str) -> Vec<Effect> {
        if let Some(paths) = &self.paths {
            place::forget(&paths.state_dir(), id);
        }
        self.catalog_server_changed(id)
    }

    /// Opens server `id` for requests, or checks the one open still
    /// matches its entry and the saved servers' answers; one that does
    /// not is dropped and opened afresh. `Err` is the message saying why
    /// it cannot be.
    fn catalog_server_open(&mut self, id: &str) -> Result<(), String> {
        let Some(entry) = self.catalog_server(id).cloned() else {
            return Err(self.msg_args("catalog-no-address", &args!["server" => id]));
        };
        if self.catalog_browse.servers.contains_key(id) {
            if self.catalog_fresh(id) {
                return Ok(());
            }
            // Another address, another sign-in, an answer taken back:
            // nothing kept is shown or sent under it.
            self.catalog_drop_server(id);
        }
        let name = entry.display_name(id).to_owned();
        let no_address = || self.msg_args("catalog-no-address", &args!["server" => name.as_str()]);
        // Everything the client is built with comes from the saved
        // servers: the address (a secret one from the credential store),
        // its key's place, the answers, Digest, the password held.
        let config = match self.catalog_server_config(id, Endpoint::Catalog) {
            Ok(c) => c,
            Err(ConfigProblem::AddressChanged) => {
                return Err(
                    self.msg_args("catalog-address-changed", &args!["server" => name.as_str()])
                );
            }
            Err(_) => return Err(no_address()),
        };
        let text = config.address.expose();
        let prefix = if config.address.is_secret() {
            SecretPrefix::new(&text)
        } else {
            None
        };
        let can_save = !config.address.is_secret() || prefix.is_some();
        let root = Context::new(&text, prefix.as_ref())
            .ok()
            .and_then(|c| c.page_link());
        let Some(root) = root else {
            return Err(no_address());
        };
        let opened_as = Opened::of(&entry, &config, self.catalog_server_epoch(id));
        let gate = self.catalog_gate(id);
        let client = match Client::with_gate(config, gate) {
            Ok(c) => c,
            Err(f) => return Err(self.catalog_failure_text(id, &f)),
        };
        #[cfg(test)]
        let client = match &self.catalog_browse.test_hosts {
            Some((hosts, public)) => {
                let public: Vec<&str> = public.iter().map(String::as_str).collect();
                client.with_hooks(hosts.clone(), &public, None)
            }
            None => client,
        };
        let client = Arc::new(client);
        self.catalog_browse.servers.insert(
            id.to_owned(),
            Server {
                client,
                prefix,
                root,
                opened_as,
                can_save,
                levels: Vec::new(),
                used: Instant::now(),
                // The saved password is in the client already.
                password_tried: false,
                refusals: 0,
            },
        );
        Ok(())
    }

    /// Opens server `id` and its place: kept in memory, else saved (when
    /// its mark matches), else its first page; a level not loaded is
    /// asked for. True when its top level is loaded already.
    fn catalog_begin(&mut self, id: &str) -> Result<bool, String> {
        self.catalog_server_open(id)?;
        let state_dir = self.paths.as_ref().map(|p| p.state_dir());
        let s = self.catalog_browse.servers.get_mut(id).expect("opened");
        s.used = Instant::now();
        if s.levels.is_empty() {
            s.levels.push(Level::unloaded(s.root.clone()));
            let saved = state_dir
                .filter(|_| s.can_save)
                .and_then(|dir| place::load(&dir, id, &s.opened_as.mark));
            if let Some(place) = saved {
                for link in place.links() {
                    s.levels.push(Level::unloaded(link));
                }
            }
        }
        let top = s.levels.last().map(|l| (l.loaded, l.link.clone()));
        match top {
            Some((false, link)) => {
                self.catalog_start(
                    id,
                    JobWhat::Fill {
                        restoring: true,
                        gone: false,
                    },
                    Want::Page(link),
                );
                Ok(false)
            }
            Some((true, _)) => Ok(true),
            None => Ok(false),
        }
    }

    /// Enter on a server: its place kept in memory, else its saved place,
    /// else its first page.
    fn catalog_open_server(&mut self, id: &str, switch: bool) -> Vec<Effect> {
        let entry = self.catalog_server(id).cloned();
        if entry.as_ref().is_some_and(|e| !e.has_catalog()) {
            let name = self.catalog_server_name(id);
            let m = self.msg_args("catalog-no-address", &args!["server" => name]);
            self.tell(&m);
            return self.catalog_reshow_quiet();
        }
        // An address that is no longer the one its answers and password
        // were given for: the saved servers ask the reader first, and the
        // server opens only after the answer.
        if entry.is_some() && !self.catalog_address_accepted(id) {
            self.catalog_drop_server(id);
            self.list = None;
            self.list_model = None;
            return self.catalog_accept_address(id, Endpoint::Catalog, Some(open_after_answer));
        }
        // Opened again by the reader: a sign-in stopped after three
        // refusals may be tried again.
        if let Some(s) = self.catalog_browse.servers.get_mut(id) {
            s.refusals = 0;
            s.password_tried = false;
        }
        self.catalog_browse.current = Some(id.to_owned());
        self.catalog_browse.chosen = None;
        // Opened: the servers list no longer counts its new books.
        self.catalog_check_opened(id);
        let loaded = match self.catalog_begin(id) {
            Ok(loaded) => loaded,
            Err(m) => {
                self.error(&m);
                return self.catalog_reshow_quiet();
            }
        };
        let switched = switch.then(|| {
            let name = self.catalog_server_name(id);
            self.msg_args("catalog-switched", &args!["server" => name])
        });
        if loaded {
            let focus = self.catalog_browse.level().map_or(0, |l| l.focus);
            return self.catalog_show_level(focus, switched);
        }
        if let Some(m) = switched {
            self.note(&m);
        }
        self.catalog_reshow_quiet()
    }

    /// Saves server `id`'s trail of levels (D10): the levels below its
    /// first page, up to the first search, in their stored form.
    fn catalog_save_place(&mut self, id: &str) {
        let Some(paths) = self.paths.clone() else {
            return;
        };
        let Some(s) = self.catalog_browse.servers.get(id) else {
            return;
        };
        if !s.can_save {
            return;
        }
        let trail: Vec<SecretLink> = s
            .levels
            .iter()
            .skip(1)
            .take_while(|l| l.words.is_none())
            .map(|l| l.link.clone())
            .collect();
        place::save(&paths.state_dir(), id, &s.opened_as.mark, &trail);
    }

    // ---- Requests ----

    /// Starts a request for server `id`, stopping any other. Before it,
    /// the server is checked against its entry and the saved servers'
    /// answers: a server that changed is dropped and opened afresh, and
    /// `want`, found under the old one, is not asked for. Browsing opens
    /// it again from its place; Search all asks its first page again.
    fn catalog_start(&mut self, id: &str, what: JobWhat, want: Want) {
        if let Some(old) = self.catalog_browse.job.take() {
            old.cancel.store(true, Ordering::Relaxed);
        }
        if !self.catalog_fresh(id) {
            self.catalog_drop_server(id);
            if matches!(what, JobWhat::SearchAllRoot | JobWhat::SearchAllResults) {
                match self.catalog_server_open(id) {
                    Ok(()) => {
                        let root = self.catalog_browse.servers[id].root.clone();
                        self.catalog_send(id, JobWhat::SearchAllRoot, Want::Page(root));
                    }
                    Err(e) => self.catalog_not_sent(id, what, want, e),
                }
                return;
            }
            // A changed address waits for the reader's answer, asked when
            // the server is opened from Catalogs (catalog_open_server).
            if self.catalog_address_accepted(id) {
                let name = self.catalog_server_name(id);
                let m = self.msg_args("catalog-server-changed", &args!["server" => name]);
                self.note(&m);
            }
            if self.catalog_browse.current.as_deref() == Some(id) {
                self.catalog_browse.view = View::Level;
            }
            if let Err(e) = self.catalog_begin(id) {
                self.catalog_not_sent(id, what, want, e);
            }
            return;
        }
        self.catalog_send(id, what, want);
    }

    /// A request that was never sent, with its reason in words, handed
    /// to the next tick as if it had failed, so Search all goes on to the
    /// next server and browsing says why.
    fn catalog_not_sent(&mut self, id: &str, what: JobWhat, want: Want, message: String) {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Fetched::NotSent(message));
        self.catalog_browse.job = Some(Job {
            server: id.to_owned(),
            what,
            want,
            rx,
            cancel: Cancel::default(),
            started: Instant::now(),
            said: true,
        });
    }

    /// Sends the request, on the open server's client.
    fn catalog_send(&mut self, id: &str, what: JobWhat, want: Want) {
        let Some(s) = self.catalog_browse.servers.get_mut(id) else {
            return;
        };
        s.used = Instant::now();
        let prefer_json = self
            .settings
            .catalogs
            .servers
            .get(id)
            .is_some_and(|e| e.prefer_json);
        let target = Target {
            client: Arc::clone(&s.client),
            prefix: s.prefix.clone(),
            prefer_json,
        };
        let (rx, cancel) = fetch::start(target, want.clone());
        self.catalog_browse.job = Some(Job {
            server: id.to_owned(),
            what,
            want,
            rx,
            cancel,
            started: Instant::now(),
            said: false,
        });
    }

    /// The tick: "Loading" once a request takes more than a moment, and
    /// a finished request's result.
    pub(crate) fn catalog_tick(&mut self, now: Instant) -> Vec<Effect> {
        self.catalog_browse.expire(now);
        let Some(job) = self.catalog_browse.job.as_mut() else {
            return Vec::new();
        };
        let result = match job.rx.try_recv() {
            Ok(f) => Some(f),
            Err(TryRecvError::Disconnected) => Some(Fetched::Failed(Reason::Other.into())),
            Err(TryRecvError::Empty) => None,
        };
        let Some(fetched) = result else {
            if !job.said && now.duration_since(job.started) >= LOADING_AFTER {
                job.said = true;
                let (id, what) = (job.server.clone(), job.what.clone());
                let name = self.catalog_server_name(&id);
                let m = match what {
                    JobWhat::More => {
                        let title = self.catalog_title();
                        self.msg_args("catalog-more-loading", &args!["title" => title])
                    }
                    JobWhat::SearchAllRoot | JobWhat::SearchAllResults => {
                        self.msg_args("catalog-searching", &args!["server" => name])
                    }
                    _ => self.msg_args("catalog-loading", &args!["server" => name]),
                };
                self.note(&m);
            }
            return Vec::new();
        };
        let job = self.catalog_browse.job.take().expect("a job");
        let retry = Retry {
            server: job.server,
            what: job.what,
            want: job.want,
        };
        self.catalog_fetched(retry, fetched)
    }

    /// What a finished request does.
    fn catalog_fetched(&mut self, retry: Retry, fetched: Fetched) -> Vec<Effect> {
        let id = retry.server.clone();
        let page = match fetched {
            Fetched::Page(p) => p,
            other => return self.catalog_request_failed(retry, other),
        };
        self.catalog_proven(&id);
        match retry.what {
            JobWhat::SearchAllRoot => return self.catalog_search_all_root(&id, *page),
            JobWhat::SearchAllResults => {
                let epoch = self.catalog_server_epoch(&id);
                if let Some(s) = self.catalog_browse.search_all.as_mut() {
                    s.found
                        .extend(page.entries.into_iter().map(|e| (id.clone(), e)));
                    s.epochs.insert(id.clone(), epoch);
                }
                return self.catalog_search_all_next();
            }
            _ => {}
        }
        if self.catalog_browse.current.as_deref() != Some(id.as_str()) {
            self.catalog_browse.current = Some(id.clone());
        }
        let Some(s) = self.catalog_browse.servers.get_mut(&id) else {
            return vec![Effect::Redraw];
        };
        s.used = Instant::now();
        let mut extra = None;
        let mut focus = 0;
        match retry.what {
            JobWhat::Push => {
                let (link, words) = match &retry.want {
                    Want::Page(l) => (l.clone(), None),
                    Want::Search(t, w) => (
                        s.levels
                            .last()
                            .map(|l| l.link.clone())
                            .unwrap_or_else(|| s.root.clone()),
                        Some((t.clone(), w.clone())),
                    ),
                };
                let mut level = Level::unloaded(link);
                level.words = words;
                level.fill(*page);
                s.levels.push(level);
            }
            JobWhat::Replace => {
                if let Some(top) = s.levels.last_mut() {
                    if let Want::Page(l) = &retry.want {
                        top.link = l.clone();
                    }
                    top.focus = 0;
                    top.fill(*page);
                }
            }
            JobWhat::Fill { gone, .. } => {
                if let Some(top) = s.levels.last_mut() {
                    focus = top.focus;
                    top.fill(*page);
                }
                if gone {
                    let title = s.levels.last().map(|l| l.title.clone()).unwrap_or_default();
                    extra = Some(self.msg_args("catalog-place-gone", &args!["title" => title]));
                }
            }
            JobWhat::More => {
                let Some(top) = s.levels.last_mut() else {
                    return vec![Effect::Redraw];
                };
                if let Want::Page(l) = &retry.want {
                    top.seen.insert(l.clone());
                }
                let first_new = top.entries.len();
                top.pages += 1;
                top.bytes += page.approx_bytes();
                top.next = page.next().cloned();
                top.entries.extend(page.entries);
                top.check_next();
                let too_long =
                    top.pages >= MAX_PAGES || top.entries.len() >= textweaver_catalog::MAX_ROWS;
                if too_long && top.next.is_some() {
                    top.entries.truncate(textweaver_catalog::MAX_ROWS);
                    top.too_long = true;
                    top.next = None;
                    let title = top.title.clone();
                    extra = Some(self.msg_args("catalog-too-long", &args!["title" => title]));
                }
                // On the first new row: the fixed rows above the books
                // stay where they were.
                let fixed = usize::from(self.catalog_search_target().is_some())
                    + usize::from(
                        self.catalog_browse
                            .level()
                            .is_some_and(|l| !l.facets.is_empty()),
                    );
                focus = first_new + fixed;
            }
            JobWhat::SearchAllRoot | JobWhat::SearchAllResults => {}
        }
        self.catalog_browse.trim();
        self.catalog_save_place(&id);
        self.catalog_show_level(focus, extra)
    }

    /// A page came: what the client learned goes to the saved servers
    /// ([`App::catalog_learned`]): Digest used, kept so a later request
    /// for Basic over plain HTTP is refused (B3), and a sign-in that
    /// worked, which a row may now name, and only now is a password the
    /// reader typed remembered, when the server's settings say to. The
    /// refusals count again from none.
    fn catalog_proven(&mut self, id: &str) {
        let Some(client) = self
            .catalog_browse
            .servers
            .get(id)
            .map(|s| Arc::clone(&s.client))
        else {
            return;
        };
        self.catalog_learned(id, Endpoint::Catalog, &client);
        if client.signed_in() {
            if let Some(s) = self.catalog_browse.servers.get_mut(id) {
                s.refusals = 0;
            }
            if self.catalog_browse.typed.as_deref() == Some(id) {
                self.catalog_browse.typed = None;
            }
        }
        // The client holds what was learned already.
        self.catalog_refresh_opened(id);
    }

    /// The server refused the password, typed or held: the saved servers
    /// drop it ([`App::catalog_password_refused`]): one held for this
    /// session goes and is never remembered; a remembered one is not used
    /// again in this session. The reader is asked again, up to three
    /// refusals in a row, then the sign-in stops (B2). Search all never
    /// asks: the server is listed as skipped.
    fn catalog_refused(&mut self, retry: Retry) -> Vec<Effect> {
        let id = retry.server.clone();
        let name = self.catalog_server_name(&id);
        if self.catalog_browse.typed.as_deref() == Some(id.as_str()) {
            self.catalog_browse.typed = None;
        }
        self.catalog_password_refused(&id, Endpoint::Catalog);
        let mut refusals = 0;
        if let Some(s) = self.catalog_browse.servers.get_mut(&id) {
            s.client.set_credentials(None);
            s.password_tried = true;
            s.refusals = s.refusals.saturating_add(1);
            refusals = s.refusals;
        }
        self.catalog_refresh_opened(&id);
        self.catalog_browse.just_signed_in = false;
        let m = self.msg_args("catalog-sign-in-refused", &args!["server" => name]);
        if matches!(
            retry.what,
            JobWhat::SearchAllRoot | JobWhat::SearchAllResults
        ) || refusals >= 3
        {
            return self.catalog_failed_with(retry, m);
        }
        self.error(&m);
        self.catalog_ask_for_password(retry)
    }

    /// Asks the reader for server `id`'s password through the saved
    /// servers ([`App::catalog_ask_password`]), which hold it as the
    /// server's "Remember" says; the sign-in goes on once it is typed
    /// ([`App::catalog_password_typed`]).
    fn catalog_ask_for_password(&mut self, retry: Retry) -> Vec<Effect> {
        let id = retry.server.clone();
        self.catalog_browse.password_for = Some(retry);
        self.list = None;
        self.list_model = None;
        self.catalog_ask_password(&id, Endpoint::Catalog, Some(signed_in_after_answer))
    }

    /// The reader typed server `id`'s password, now held by the saved
    /// servers: the sign-in under way goes on with it. It is remembered
    /// only once the server accepts it ([`App::catalog_proven`]).
    fn catalog_password_typed(&mut self, id: &str) -> Vec<Effect> {
        let Some(retry) = self.catalog_browse.password_for.take_if(|r| r.server == id) else {
            return self.catalog_reshow_quiet();
        };
        let user = self.catalog_user(id, Endpoint::Catalog);
        let cred = self
            .catalog_password(id, Endpoint::Catalog)
            .and_then(|p| Credentials::new(user, p));
        if cred.is_none() {
            return self.catalog_reshow_quiet();
        }
        self.catalog_browse.typed = Some(id.to_owned());
        if let Some(s) = self.catalog_browse.servers.get_mut(id) {
            s.password_tried = true;
            s.client.set_credentials(cred);
        }
        // The client holds the password the saved servers hold now.
        self.catalog_refresh_opened(id);
        self.catalog_browse.just_signed_in = true;
        self.catalog_start(id, retry.what, retry.want);
        self.catalog_reshow_quiet()
    }

    /// The answer to the password prompt, which the saved servers keep:
    /// an empty one sends nothing, and the list comes back.
    pub(crate) fn answer_catalog_password_prompt(&mut self, text: &str) -> Vec<Effect> {
        let effects = self.answer_catalog_password(text);
        // The sign-in went on (catalog_password_typed took the retry), or
        // nothing was typed and the list is shown again.
        if self.catalog_browse.password_for.take().is_some() {
            return self.catalog_reshow_quiet();
        }
        effects
    }

    /// A request that did not bring a page: a question, a password, or
    /// a message, and the list stays usable.
    fn catalog_request_failed(&mut self, retry: Retry, fetched: Fetched) -> Vec<Effect> {
        let id = retry.server.clone();
        let name = self.catalog_server_name(&id);
        let in_search_all = matches!(
            retry.what,
            JobWhat::SearchAllRoot | JobWhat::SearchAllResults
        );
        let failure = match fetched {
            Fetched::Page(_) => return vec![Effect::Redraw],
            Fetched::NotSent(m) => return self.catalog_failed_with(retry, m),
            Fetched::Failed(f) => f,
            Fetched::NotCatalog(kind) => {
                let m =
                    match kind {
                        NotCatalog::WebPage => self
                            .msg_args("catalog-not-a-catalog", &args!["server" => name.as_str()]),
                        NotCatalog::LibrarySignIn => self
                            .msg_args("catalog-library-sign-in", &args!["server" => name.as_str()]),
                        other => {
                            let kind = details::kind_words(self.cat(), other);
                            self.msg_args(
                                "catalog-not-a-catalog-other",
                                &args!["server" => name.as_str(), "kind" => kind],
                            )
                        }
                    };
                return self.catalog_failed_with(retry, m);
            }
            Fetched::NoSearch => {
                let m = self.msg_args("catalog-search-not-offered", &args!["server" => name]);
                return self.catalog_failed_with(retry, m);
            }
            Fetched::Words(e) => {
                let m = match e {
                    FillError::NoWords => self.msg("catalog-search-no-words"),
                    FillError::TooLong => self.msg("catalog-search-too-long"),
                    FillError::Refused => {
                        self.msg_args("catalog-link-refused", &args!["server" => name])
                    }
                };
                return self.catalog_failed_with(retry, m);
            }
        };
        // A restored place whose level is gone: the nearest one above.
        if let (
            JobWhat::Fill {
                restoring: true, ..
            },
            Failure::Failed(Reason::NotThere) | Failure::AddressRefused | Failure::KeyElsewhere,
        ) = (&retry.what, &failure)
            && let Some(s) = self.catalog_browse.servers.get_mut(&id)
            && s.levels.len() > 1
        {
            s.levels.pop();
            let link = s.levels.last().map(|l| l.link.clone()).expect("a level");
            self.catalog_start(
                &id,
                JobWhat::Fill {
                    restoring: true,
                    gone: true,
                },
                Want::Page(link),
            );
            return self.catalog_reshow_quiet();
        }
        if in_search_all {
            return self.catalog_search_all_failed(retry, failure);
        }
        match failure {
            Failure::Stopped => {
                self.catalog_drop_typed(&id);
                let m = self.msg("catalog-stopped");
                self.tell(&m);
                self.catalog_reshow_quiet()
            }
            Failure::PrivateAddress {
                host,
                own_server: true,
            } => {
                let q = self.msg_args(
                    "catalog-home-server-ask",
                    &args!["server" => name, "host" => host],
                );
                self.catalog_ask(Question::Home(retry, q))
            }
            Failure::PrivateAddress {
                host,
                own_server: false,
            } => {
                let q = self.msg_args("catalog-private-link-ask", &args!["host" => host]);
                self.catalog_ask(Question::PrivateLink(retry, q))
            }
            Failure::PlainHttpNotAllowed => {
                // The saved servers' words: of the key when a key in the
                // address is all that would cross the network.
                let key_only = self
                    .catalog_address(&id, Endpoint::Catalog)
                    .is_ok_and(|a| a.is_secret())
                    && self
                        .catalog_browse
                        .servers
                        .get(&id)
                        .is_none_or(|s| !s.opened_as.has_password);
                let m_id = if key_only {
                    "catalog-plain-http-key-ask"
                } else {
                    "catalog-plain-http-ask"
                };
                let q = self.msg_args(m_id, &args!["server" => name]);
                self.catalog_ask(Question::PlainHttp(retry, q))
            }
            Failure::PlainLinkNotAllowed => {
                let q = self.msg("catalog-plain-link-ask");
                self.catalog_ask(Question::PlainLink(retry, q))
            }
            Failure::SignInNeeded(_) => self.catalog_sign_in(retry),
            Failure::SignInRefused => self.catalog_refused(retry),
            other => {
                // Any other end of a sign-in drops a password typed for it,
                // unproven.
                self.catalog_drop_typed(&id);
                let m = self.catalog_failure_text(&id, &other);
                self.catalog_failed_with(retry, m)
            }
        }
    }

    /// A failure's message, in words: one of the fixed reasons.
    fn catalog_failure_text(&self, id: &str, failure: &Failure) -> String {
        let name = self.catalog_server_name(id);
        let server = name.as_str();
        match failure {
            Failure::Failed(r) => {
                let reason = self.msg(r.message_id());
                let id = if r.is_certificate() {
                    "catalog-certificate-bad"
                } else {
                    "catalog-unreachable"
                };
                self.msg_args(id, &args!["server" => server, "reason" => reason])
            }
            Failure::SignInRefused => {
                self.msg_args("catalog-sign-in-refused", &args!["server" => server])
            }
            Failure::RedirectToPlain => {
                self.msg_args("catalog-redirect-refused", &args!["server" => server])
            }
            Failure::OtherHostSignIn => self.msg("catalog-other-host-sign-in"),
            Failure::LibrarySignIn => {
                self.msg_args("catalog-library-sign-in", &args!["server" => server])
            }
            Failure::DigestUnsupported => {
                self.msg_args("catalog-digest-unsupported", &args!["server" => server])
            }
            Failure::SignInUnsupported => {
                self.msg_args("catalog-sign-in-unsupported", &args!["server" => server])
            }
            Failure::WeakerSignIn => {
                self.msg_args("catalog-weaker-sign-in", &args!["server" => server])
            }
            Failure::Stopped => self.msg("catalog-stopped"),
            Failure::SignInNeeded(_)
            | Failure::PlainHttpNotAllowed
            | Failure::PlainLinkNotAllowed
            | Failure::PrivateAddress { .. } => {
                self.msg_args("catalog-search-all-asks", &args!["server" => server])
            }
            Failure::AddressRefused | Failure::KeyElsewhere => {
                self.msg_args("catalog-link-refused", &args!["server" => server])
            }
        }
    }

    /// Says `message` as an error, and the list stays as it was.
    fn catalog_failed_with(&mut self, retry: Retry, message: String) -> Vec<Effect> {
        if matches!(
            retry.what,
            JobWhat::SearchAllRoot | JobWhat::SearchAllResults
        ) {
            if let Some(s) = self.catalog_browse.search_all.as_mut() {
                s.skipped.push(message);
            }
            return self.catalog_search_all_next();
        }
        self.error(&message);
        self.catalog_reshow_quiet()
    }

    /// Asks `question` (y or n), the list kept behind it.
    fn catalog_ask(&mut self, question: Question) -> Vec<Effect> {
        let text = question.text().to_owned();
        self.catalog_browse.question = Some(question);
        self.list = None;
        self.list_model = None;
        self.ask(&text);
        vec![Effect::Redraw]
    }

    /// The answer to a question of [`Question`].
    pub(crate) fn catalog_confirm(&mut self, answer: Confirm) -> Vec<Effect> {
        let Some(question) = self.catalog_browse.question.take() else {
            return vec![Effect::Redraw];
        };
        match answer {
            Confirm::Repeat => {
                let text = question.text().to_owned();
                self.catalog_browse.question = Some(question);
                self.ask(&text);
                vec![Effect::Redraw]
            }
            Confirm::No => {
                // A password typed for this sign-in goes with the No.
                self.catalog_drop_typed(&question.retry().server.clone());
                let m = self.msg("catalog-stopped");
                self.tell(&m);
                self.catalog_reshow_quiet()
            }
            Confirm::Yes => {
                let retry = match question {
                    Question::Home(r, _) => {
                        // The server's own requests only (B4, R4).
                        self.catalog_with_client(&r.server, |c| c.allow_home_server());
                        self.catalog_answered(&r.server, Answer::Home);
                        r
                    }
                    Question::PrivateLink(r, _) => {
                        // Links only; never the server's own requests.
                        self.catalog_with_client(&r.server, |c| c.allow_private_links());
                        r
                    }
                    Question::PlainHttp(r, _) => {
                        self.catalog_with_client(&r.server, |c| c.allow_plain_http());
                        self.catalog_answered(&r.server, Answer::PlainHttp);
                        r
                    }
                    Question::PlainLink(r, _) => {
                        self.catalog_with_client(&r.server, |c| c.allow_plain_links());
                        r
                    }
                };
                self.catalog_start(&retry.server, retry.what, retry.want);
                self.catalog_reshow_quiet()
            }
        }
    }

    fn catalog_with_client(&self, id: &str, f: impl FnOnce(&Client)) {
        if let Some(s) = self.catalog_browse.servers.get(id) {
            f(&s.client);
        }
    }

    /// The reader's yes, saved for the catalog address as it is now
    /// ([`App::catalog_save_answer`]); the client holds it already.
    fn catalog_answered(&mut self, id: &str, answer: Answer) {
        self.catalog_save_answer(id, Endpoint::Catalog, answer);
        self.catalog_refresh_opened(id);
    }

    /// Drops a password typed for server `id` and not yet accepted by
    /// it: the saved servers drop it as they do a refused one, so it is
    /// never remembered, and the client sends it no more.
    fn catalog_drop_typed(&mut self, id: &str) {
        if self.catalog_browse.typed.as_deref() != Some(id) {
            return;
        }
        self.catalog_browse.typed = None;
        self.catalog_password_refused(id, Endpoint::Catalog);
        if let Some(s) = self.catalog_browse.servers.get(id) {
            s.client.set_credentials(None);
        }
        self.catalog_refresh_opened(id);
    }

    /// The server asks for a sign-in: the password held, once; else the
    /// reader is asked for it.
    fn catalog_sign_in(&mut self, retry: Retry) -> Vec<Effect> {
        let id = retry.server.clone();
        let name = self.catalog_server_name(&id);
        if self.catalog_server(&id).is_none() {
            return self.catalog_reshow_quiet();
        }
        let user = self.catalog_user(&id, Endpoint::Catalog);
        if user.is_empty() {
            let m = self.msg_args("catalog-user-missing", &args!["server" => name]);
            self.error(&m);
            return self.catalog_reshow_quiet();
        }
        let held = self.catalog_password(&id, Endpoint::Catalog);
        if let Some(s) = self.catalog_browse.servers.get_mut(&id)
            && !s.password_tried
            && let Some(p) = held
            && let Some(cred) = Credentials::new(user, p)
        {
            s.password_tried = true;
            s.client.set_credentials(Some(cred));
            self.catalog_start(&id, retry.what, retry.want);
            return self.catalog_reshow_quiet();
        }
        self.catalog_ask_for_password(retry)
    }

    // ---- Prompts ----

    /// The label of the search prompt, naming its catalog. The password
    /// prompt is the saved servers' ([`App::catalog_ask_password`]).
    pub(crate) fn catalog_prompt_label(&self, purpose: PromptPurpose) -> Option<String> {
        if purpose != PromptPurpose::CatalogSearch {
            return None;
        }
        let id = self.catalog_browse.current.clone()?;
        let name = self.catalog_server_name(&id);
        Some(self.msg_args("prompt-catalog-search", &args!["server" => name]))
    }

    /// An answer to a search prompt of this module.
    pub(crate) fn answer_catalog(&mut self, purpose: PromptPurpose, text: String) -> Vec<Effect> {
        match purpose {
            PromptPurpose::CatalogSearch => {
                let words = text.trim().to_owned();
                let (Some(id), Some(target)) = (
                    self.catalog_browse.current.clone(),
                    self.catalog_search_target(),
                ) else {
                    return self.catalog_reshow_quiet();
                };
                if words.is_empty() {
                    return self.catalog_reshow_quiet();
                }
                self.catalog_browse.view = View::Level;
                if let Some(l) = self.catalog_browse.level_mut() {
                    l.focus = 0;
                }
                self.catalog_start(&id, JobWhat::Push, Want::Search(target, words));
                self.catalog_reshow_quiet()
            }
            PromptPurpose::CatalogSearchAll => {
                let words = text.trim().to_owned();
                if words.is_empty() {
                    return self.catalog_prompt_cancelled();
                }
                self.catalog_search_all(words)
            }
            _ => vec![Effect::Redraw],
        }
    }

    /// Escape in a prompt of this module: back to the list, if one was
    /// shown.
    pub(crate) fn catalog_prompt_cancelled(&mut self) -> Vec<Effect> {
        // Escape at the password: nothing is kept and the sign-in waiting
        // on it does not go on.
        self.catalog_password_cancelled();
        if let Some(r) = self.catalog_browse.password_for.take() {
            self.catalog_drop_typed(&r.server);
        }
        let shown = self.catalog_browse.current.is_some()
            || matches!(self.catalog_browse.view, View::Servers { .. });
        if shown && !self.catalog_browse.rows.is_empty() {
            return self.catalog_reshow_quiet();
        }
        let m = self.msg("common-cancelled");
        self.tell(&m);
        vec![Effect::Redraw]
    }

    /// Where the level shown searches, if it does.
    fn catalog_search_target(&self) -> Option<SearchTarget> {
        let b = &self.catalog_browse;
        let id = b.current.as_ref()?;
        let s = b.servers.get(id)?;
        // A search level searches where its level did; the first page's
        // search when the level has none of its own.
        s.levels.iter().rev().find_map(|l| {
            l.search
                .clone()
                .or_else(|| l.words.as_ref().map(|(t, _)| t.clone()))
        })
    }

    // ---- Search all ----

    /// The servers Search all catalogs asks, in the list's order.
    fn catalog_search_all_ids(&self) -> Vec<String> {
        self.settings
            .catalogs
            .servers
            .iter()
            .filter(|(_, e)| e.has_catalog() && e.search_all)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Starts Search all catalogs for `words`: each server in turn.
    fn catalog_search_all(&mut self, words: String) -> Vec<Effect> {
        let queue: VecDeque<String> = self.catalog_search_all_ids().into();
        self.catalog_browse.search_all = Some(SearchAll {
            words,
            queue,
            found: Vec::new(),
            epochs: BTreeMap::new(),
            skipped: Vec::new(),
        });
        self.catalog_search_all_next()
    }

    /// The next server of Search all catalogs, or the results.
    fn catalog_search_all_next(&mut self) -> Vec<Effect> {
        loop {
            let Some(s) = self.catalog_browse.search_all.as_mut() else {
                return vec![Effect::Redraw];
            };
            let Some(id) = s.queue.pop_front() else {
                return self.catalog_search_all_done();
            };
            let words = s.words.clone();
            if let Err(m) = self.catalog_server_open(&id) {
                if let Some(s) = self.catalog_browse.search_all.as_mut() {
                    s.skipped.push(m);
                }
                continue;
            }
            let server = &self.catalog_browse.servers[&id];
            let root = server.levels.first().filter(|l| l.loaded);
            match root.map(|l| l.search.clone()) {
                Some(Some(target)) => {
                    self.catalog_start(&id, JobWhat::SearchAllResults, Want::Search(target, words));
                }
                Some(None) => {
                    let name = self.catalog_server_name(&id);
                    let m = self.msg_args("catalog-search-not-offered", &args!["server" => name]);
                    if let Some(s) = self.catalog_browse.search_all.as_mut() {
                        s.skipped.push(m);
                    }
                    continue;
                }
                None => {
                    let root = server.root.clone();
                    self.catalog_start(&id, JobWhat::SearchAllRoot, Want::Page(root));
                }
            }
            return vec![Effect::Redraw];
        }
    }

    /// Search all: a server's first page came, so its search is known.
    fn catalog_search_all_root(&mut self, id: &str, page: Page) -> Vec<Effect> {
        let search = page.search.clone();
        if let Some(s) = self.catalog_browse.servers.get_mut(id) {
            if s.levels.is_empty() {
                s.levels.push(Level::unloaded(s.root.clone()));
            }
            if let Some(root) = s.levels.first_mut()
                && !root.loaded
            {
                root.fill(page);
            }
        }
        let words = self
            .catalog_browse
            .search_all
            .as_ref()
            .map(|s| s.words.clone())
            .unwrap_or_default();
        match search {
            Some(target) => {
                self.catalog_start(id, JobWhat::SearchAllResults, Want::Search(target, words));
                vec![Effect::Redraw]
            }
            None => {
                let name = self.catalog_server_name(id);
                let m = self.msg_args("catalog-search-not-offered", &args!["server" => name]);
                if let Some(s) = self.catalog_browse.search_all.as_mut() {
                    s.skipped.push(m);
                }
                self.catalog_search_all_next()
            }
        }
    }

    /// Search all: a server failed. A password held is tried once;
    /// anything that needs the reader skips the server, which is listed
    /// with its reason.
    fn catalog_search_all_failed(&mut self, retry: Retry, failure: Failure) -> Vec<Effect> {
        let id = retry.server.clone();
        if matches!(failure, Failure::SignInRefused) {
            // Refused once: dropped as browsing drops it, so neither the
            // open server nor this search sends it again.
            if self.catalog_browse.typed.as_deref() == Some(id.as_str()) {
                self.catalog_browse.typed = None;
            }
            self.catalog_password_refused(&id, Endpoint::Catalog);
            if let Some(s) = self.catalog_browse.servers.get_mut(&id) {
                s.client.set_credentials(None);
                s.password_tried = true;
            }
            self.catalog_refresh_opened(&id);
        }
        let user = self.catalog_user(&id, Endpoint::Catalog);
        if matches!(failure, Failure::SignInNeeded(_))
            && !user.is_empty()
            && let Some(p) = self.catalog_password(&id, Endpoint::Catalog)
            && let Some(s) = self.catalog_browse.servers.get_mut(&id)
            && !s.password_tried
            && let Some(cred) = Credentials::new(user, p)
        {
            s.password_tried = true;
            s.client.set_credentials(Some(cred));
            self.catalog_start(&id, retry.what, retry.want);
            return vec![Effect::Redraw];
        }
        let m = match &failure {
            Failure::Failed(r) => {
                let name = self.catalog_server_name(&id);
                let reason = self.msg(r.message_id());
                self.msg_args(
                    "name-catalog-skipped-row",
                    &args!["server" => name, "reason" => reason],
                )
            }
            other => self.catalog_failure_text(&id, other),
        };
        if let Some(s) = self.catalog_browse.search_all.as_mut() {
            s.skipped.push(m);
        }
        self.catalog_search_all_next()
    }

    /// Search all: every server asked; the results, each naming its
    /// server first, then the servers skipped.
    fn catalog_search_all_done(&mut self) -> Vec<Effect> {
        let Some(s) = self.catalog_browse.search_all.as_ref() else {
            return vec![Effect::Redraw];
        };
        let words = s.words.clone();
        let n = s.found.len();
        let intro = if n == 0 {
            self.msg_args("catalog-search-all-none", &args!["words" => words.as_str()])
        } else {
            self.msg_args(
                "catalog-search-results",
                &args!["count" => n, "words" => words.as_str()],
            )
        };
        self.catalog_browse.view = View::SearchAll;
        self.catalog_browse.filter.clear();
        self.catalog_present(0, Some(&intro))
    }
}

/// A row's text as typing filters it: lower case, without the marks that
/// isolate a title or a name (R7), so "emma, jane" finds "Emma, Jane
/// Austen".
fn filter_text(row: &str) -> String {
    row.chars()
        .filter(|c| !matches!(c, '\u{2066}'..='\u{2069}'))
        .collect::<String>()
        .to_lowercase()
}

/// A book's actions, in D6's order; for one that cannot simply be
/// downloaded, Part F's: Details, the web page, and a sample's download.
fn book_actions(entry: &Entry) -> Vec<BookAction> {
    let simple = entry.state().is_none();
    let mut out = Vec::new();
    if simple && !entry.downloads().is_empty() {
        out.push(BookAction::DownloadRead);
        out.push(BookAction::DownloadLater);
        if entry.downloads().len() > 1 {
            out.push(BookAction::OtherFormats);
        }
    }
    if matches!(entry.state(), Some(BookState::Sample)) || (!simple && !entry.samples().is_empty())
    {
        out.push(BookAction::DownloadSample);
    }
    out.push(BookAction::Details);
    out.push(BookAction::WebPage);
    out
}
