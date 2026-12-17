//! `tw catalog`: book catalogs (OPDS) from the command line, as the app's
//! Catalogs do them (the catalogs spec, Part K).
//!
//! - `tw catalog list` lists the saved servers: name, catalog host, sync
//!   host, as the settings say. Never an address, and the password store
//!   is not read: an address that holds a key shows no host.
//! - `tw catalog add NAME [ADDRESS] [--user NAME] [--sync ADDRESS]` saves
//!   a server through the app's own form, its test first. The password is
//!   asked on the terminal without echo, or read with `--password-stdin`;
//!   an address that holds a key is read with `--address-stdin` or
//!   `--sync-stdin`, never taken as an argument.
//! - `tw catalog forget NAME` forgets a server and all kept for it.
//! - `tw catalog browse NAME [PATH]` lists one level, its rows numbered;
//!   PATH is row numbers from the first page, such as `2/5`.
//! - `tw catalog search NAME WORDS`, or `--all WORDS`, searches.
//! - `tw catalog get NAME PATH [--as FORMAT] [--to FOLDER]` downloads one
//!   book and prints its file.
//! - `tw catalog new [NAME] [--get]` checks for new books now.
//! - `tw catalog check NAME` tests the catalog address, then the sync
//!   sign-in, one line each.
//!
//! Each is a thin caller of the app (`textweaver_app::catalog_cli`): the
//! saved servers' consents, the gate, the downloads' folders and names,
//! and the quiet check's rules are the app's. A question the app would
//! ask is answered yes only by the flag for it, and otherwise the command
//! stops there, answering nothing, and fails with the question and that
//! flag ([`Consents`], [`SyncConsents`]).

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::json;
use textweaver_app::Command;
use textweaver_app::catalog_cli::{
    CliAction, CliDownload, CliNewServer, CliRow, CliStart, CliSyncCheck,
};
use textweaver_app::catalog_http::Secret;
use textweaver_app::keymap::ActionId;

use crate::cmd::catalog_drive::{
    Answers, Consents, Driver, PasswordFrom, SyncConsents, plain_line,
};
use crate::cmd::{NothingFound, Plain, outln};

/// Arguments for `tw catalog`.
#[derive(clap::Args, Debug)]
pub struct Args {
    /// What to do.
    #[command(subcommand)]
    pub command: CatalogCommand,
}

/// Options every `tw catalog` command takes.
#[derive(clap::Args, Debug, Clone, Default)]
pub struct Common {
    /// Print the result as JSON.
    #[arg(long)]
    pub json: bool,
    /// Use the settings and files under this folder instead of the usual
    /// place.
    #[arg(long, value_name = "DIR")]
    pub home: Option<PathBuf>,
}

/// The order of the values on standard input, in `tw catalog add`'s help.
const STDIN_ORDER_HELP: &str = "Standard input, one value a line, only those asked for, in this order:
1. The catalog address, with --address-stdin.
2. The sync address, with --sync-stdin.
3. The password, with --password-stdin.
A missing or empty line, or an address that is not http or https, stops the command before any request.";

/// How the password is given: never as an argument.
#[derive(clap::Args, Debug, Clone, Default)]
pub struct PasswordArg {
    /// Read the password from one line of standard input, for scripts.
    /// Without it, the password is asked on the terminal, not shown. With
    /// other --…-stdin options, standard input holds one value a line, in
    /// this order: the catalog address, the sync address, the password.
    #[arg(long)]
    pub password_stdin: bool,
}

impl PasswordArg {
    /// Where the password comes from.
    pub(crate) fn from(&self) -> PasswordFrom {
        if self.password_stdin {
            PasswordFrom::Stdin
        } else {
            PasswordFrom::Terminal
        }
    }
}

/// `tw catalog` commands.
#[derive(clap::Subcommand, Debug)]
pub enum CatalogCommand {
    /// List the saved servers.
    List {
        /// JSON and the home folder.
        #[command(flatten)]
        common: Common,
    },
    /// Save a server: its addresses tested, then saved.
    #[command(after_help = STDIN_ORDER_HELP)]
    Add {
        /// The server's name.
        name: String,
        /// The catalog's address; none for a sync server with no catalog.
        /// An address that holds a key is refused here: give it with
        /// --address-stdin.
        address: Option<String>,
        /// Read the catalog's address from one line of standard input,
        /// first of the --…-stdin values: for an address that holds a key.
        #[arg(long, conflicts_with = "address")]
        address_stdin: bool,
        /// The user name to sign in with.
        #[arg(long, value_name = "NAME")]
        user: Option<String>,
        /// The position sync address (KOSync). One that holds a key is
        /// refused here: give it with --sync-stdin.
        #[arg(long, value_name = "ADDRESS")]
        sync: Option<String>,
        /// Read the sync address from one line of standard input, after
        /// the catalog address and before the password.
        #[arg(long, conflicts_with = "sync")]
        sync_stdin: bool,
        /// Yes to sending the catalog's password to a sync address on
        /// another host. Recorded for that sync address.
        #[arg(long)]
        same_sign_in: bool,
        /// Turn on the quiet check for new books, and yes to its question:
        /// textweaver may contact this catalog by itself. Recorded for
        /// this server.
        #[arg(long)]
        check_new: bool,
        /// The password's source.
        #[command(flatten)]
        password: PasswordArg,
        /// Answers to the catalog address's questions.
        #[command(flatten)]
        consents: Consents,
        /// Answers to the sync address's questions.
        #[command(flatten)]
        sync_consents: SyncConsents,
        /// JSON and the home folder.
        #[command(flatten)]
        common: Common,
    },
    /// Forget a saved server and everything kept for it.
    Forget {
        /// The server's name.
        name: String,
        /// Forget it without the question.
        #[arg(short, long)]
        yes: bool,
        /// JSON and the home folder.
        #[command(flatten)]
        common: Common,
    },
    /// List one level of a catalog, its rows numbered.
    Browse {
        /// The server's name.
        name: String,
        /// Row numbers from the first page, separated by slashes: 2/5.
        path: Option<String>,
        /// The password's source.
        #[command(flatten)]
        password: PasswordArg,
        /// Answers to the app's questions.
        #[command(flatten)]
        consents: Consents,
        /// JSON and the home folder.
        #[command(flatten)]
        common: Common,
    },
    /// Search one catalog, or every catalog with --all.
    Search {
        /// The server's name, then the words; with --all, the words only.
        #[arg(required = true, num_args = 1..)]
        words: Vec<String>,
        /// Search every saved catalog.
        #[arg(long)]
        all: bool,
        /// The password's source.
        #[command(flatten)]
        password: PasswordArg,
        /// Answers to the app's questions.
        #[command(flatten)]
        consents: Consents,
        /// JSON and the home folder.
        #[command(flatten)]
        common: Common,
    },
    /// Download one book and print its file.
    ///
    /// A book downloaded before is not fetched again. When the catalog
    /// holds a newer copy (its row says "Newer copy."), get downloads it,
    /// as "Download the newer copy" does in the app: the new file is saved
    /// beside the old one, which is kept, never written over, and takes
    /// the old copy's own sync choice.
    Get {
        /// The server's name.
        name: String,
        /// Row numbers from the first page to the book: 2/5/1.
        path: String,
        /// The format to download: epub, pdf, or another the book offers.
        #[arg(long = "as", value_name = "FORMAT")]
        format: Option<String>,
        /// Copy the book into this folder too, under textweaver's own name
        /// for it.
        #[arg(long, value_name = "FOLDER")]
        to: Option<PathBuf>,
        /// Yes to a download over 500 megabytes.
        #[arg(long)]
        allow_large: bool,
        /// Yes to saving a format textweaver cannot open.
        #[arg(long)]
        save_unreadable: bool,
        /// The password's source.
        #[command(flatten)]
        password: PasswordArg,
        /// Answers to the app's questions.
        #[command(flatten)]
        consents: Consents,
        /// JSON and the home folder.
        #[command(flatten)]
        common: Common,
    },
    /// Check for new books now: one server, or every one with a catalog.
    New {
        /// The server's name; with none, every saved catalog.
        name: Option<String>,
        /// Download the new books too.
        #[arg(long)]
        get: bool,
        /// Yes to a download over 500 megabytes.
        #[arg(long)]
        allow_large: bool,
        /// Yes to saving a format textweaver cannot open.
        #[arg(long)]
        save_unreadable: bool,
        /// The password's source.
        #[command(flatten)]
        password: PasswordArg,
        /// Answers to the app's questions.
        #[command(flatten)]
        consents: Consents,
        /// JSON and the home folder.
        #[command(flatten)]
        common: Common,
    },
    /// Test a server: its catalog address, then its sync sign-in.
    Check {
        /// The server's name.
        name: String,
        /// The password's source.
        #[command(flatten)]
        password: PasswordArg,
        /// Answers to the catalog address's questions.
        #[command(flatten)]
        consents: Consents,
        /// Answers to the sync address's questions.
        #[command(flatten)]
        sync_consents: SyncConsents,
        /// JSON and the home folder.
        #[command(flatten)]
        common: Common,
    },
}

impl CatalogCommand {
    /// The options every command takes.
    fn common(&self) -> &Common {
        match self {
            CatalogCommand::List { common }
            | CatalogCommand::Add { common, .. }
            | CatalogCommand::Forget { common, .. }
            | CatalogCommand::Browse { common, .. }
            | CatalogCommand::Search { common, .. }
            | CatalogCommand::Get { common, .. }
            | CatalogCommand::New { common, .. }
            | CatalogCommand::Check { common, .. } => common,
        }
    }
}

/// Runs `tw catalog`.
pub fn run(args: Args) -> Result<()> {
    let json = args.command.common().json;
    let out = execute(args.command).inspect_err(|e| failed_json(json, e))?;
    print(&out);
    Ok(())
}

/// With `--json`, a failure is JSON on standard output too, with its
/// plain line still on standard error. A list already printed whole
/// ([`NothingFound`]) is not printed again.
pub(crate) fn failed_json(json: bool, err: &anyhow::Error) {
    if json && err.downcast_ref::<NothingFound>().is_none() {
        let v = json!({ "ok": false, "error": plain_line(err) });
        outln!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
    }
}

/// What a command printed: plain lines, or JSON.
#[derive(Debug, Default)]
pub(crate) struct Output {
    pub json: Option<serde_json::Value>,
    pub lines: Vec<String>,
}

fn print(out: &Output) {
    match &out.json {
        Some(v) => outln!("{}", serde_json::to_string_pretty(v).unwrap_or_default()),
        None => {
            for line in &out.lines {
                outln!("{}", crate::cmd::terminal_safe(line));
            }
        }
    }
}

/// Runs one command; its output, or the error line's cause.
pub(crate) fn execute(command: CatalogCommand) -> Result<Output> {
    execute_with(command, |_| {})
}

/// [`execute`], with `prepare` run on the driver first (the tests give
/// the password there).
pub(crate) fn execute_with(
    command: CatalogCommand,
    prepare: impl FnOnce(&mut Driver),
) -> Result<Output> {
    use CatalogCommand as C;
    match command {
        C::List { common } => {
            let mut d = Driver::new(
                common.home.clone(),
                Answers::default(),
                PasswordFrom::Terminal,
            );
            prepare(&mut d);
            Ok(list(&d, common.json))
        }
        C::Add {
            name,
            address,
            address_stdin,
            user,
            sync,
            sync_stdin,
            same_sign_in,
            check_new,
            password,
            consents,
            sync_consents,
            common,
        } => {
            let answers = Answers {
                consents,
                sync: sync_consents,
                same_sign_in,
                check_new,
                ..Answers::default()
            };
            let mut d = Driver::new(common.home.clone(), answers, password.from());
            prepare(&mut d);
            // An address that holds a key is a secret: refused as an
            // argument, before standard input is read or any request.
            for (given, sync, flag) in [
                (address.as_deref(), false, "--address-stdin"),
                (sync.as_deref(), true, "--sync-stdin"),
            ] {
                if given.is_some_and(|a| d.app.cli_address_holds_key(a, sync)) {
                    return Err(Plain(format!(
                        "Not saved: this address holds a key or a password. Give it with {flag}."
                    ))
                    .into());
                }
            }
            // Standard input: one value a line, in this order, each
            // checked before any request.
            let address = match address_stdin {
                true => d.stdin_address("catalog address", false)?,
                false => Secret::new(address.unwrap_or_default()),
            };
            let sync = match sync_stdin {
                true => d.stdin_address("sync address", true)?,
                false => Secret::new(sync.unwrap_or_default()),
            };
            if password.password_stdin {
                d.stdin_password()?;
            }
            let r = add(
                &mut d,
                &name,
                &address,
                user.as_deref(),
                &sync,
                check_new,
                &common,
            );
            d.finish();
            r
        }
        C::Forget { name, yes, common } => {
            let answers = Answers {
                forget: yes,
                ..Answers::default()
            };
            let mut d = Driver::new(common.home.clone(), answers, PasswordFrom::Terminal);
            prepare(&mut d);
            let r = forget(&mut d, &name, yes, &common);
            d.finish();
            r
        }
        C::Browse {
            name,
            path,
            password,
            consents,
            common,
        } => {
            let answers = Answers {
                consents,
                ..Answers::default()
            };
            let mut d = driver(&common, answers, &password, prepare)?;
            let r = browse(&mut d, &name, path.as_deref(), &common);
            d.finish();
            r
        }
        C::Search {
            words,
            all,
            password,
            consents,
            common,
        } => {
            let answers = Answers {
                consents,
                ..Answers::default()
            };
            let mut d = driver(&common, answers, &password, prepare)?;
            let r = search(&mut d, &words, all, &common);
            d.finish();
            r
        }
        C::Get {
            name,
            path,
            format,
            to,
            allow_large,
            save_unreadable,
            password,
            consents,
            common,
        } => {
            let answers = Answers {
                consents,
                large: allow_large,
                unreadable: save_unreadable,
                ..Answers::default()
            };
            let mut d = driver(&common, answers, &password, prepare)?;
            let r = get(
                &mut d,
                &name,
                &path,
                format.as_deref(),
                to.as_deref(),
                &common,
            );
            d.finish();
            r
        }
        C::New {
            name,
            get,
            allow_large,
            save_unreadable,
            password,
            consents,
            common,
        } => {
            let answers = Answers {
                consents,
                large: allow_large,
                unreadable: save_unreadable,
                ..Answers::default()
            };
            let mut d = driver(&common, answers, &password, prepare)?;
            let r = new_books(&mut d, name.as_deref(), get, &common);
            d.finish();
            r
        }
        C::Check {
            name,
            password,
            consents,
            sync_consents,
            common,
        } => {
            let answers = Answers {
                consents,
                sync: sync_consents,
                ..Answers::default()
            };
            let mut d = driver(&common, answers, &password, prepare)?;
            let r = check(&mut d, &name, &common);
            d.finish();
            r
        }
    }
}

/// The driver, `prepare` run on it, then the password read when
/// `--password-stdin` was given (standard input is read before any
/// request).
fn driver(
    common: &Common,
    answers: Answers,
    password: &PasswordArg,
    prepare: impl FnOnce(&mut Driver),
) -> Result<Driver> {
    let mut d = Driver::new(common.home.clone(), answers, password.from());
    prepare(&mut d);
    if password.password_stdin {
        d.stdin_password()?;
    }
    Ok(d)
}

/// The id of the server named `name`, or a failure in words.
fn server(d: &Driver, name: &str) -> Result<String> {
    d.app.cli_find_server(name).ok_or_else(|| {
        Plain(format!(
            "No saved server named {name}. tw catalog list shows the saved servers."
        ))
        .into()
    })
}

fn list(d: &Driver, json: bool) -> Output {
    let servers = d.app.cli_servers();
    if json {
        let rows: Vec<_> = servers
            .iter()
            .map(|s| {
                json!({
                    "id": s.id,
                    "name": s.name,
                    "catalog_host": s.catalog_host,
                    "catalog_key": s.catalog_key,
                    "sync_host": s.sync_host,
                    "sync_key": s.sync_key,
                    "signs_in": s.signs_in,
                    "remembers_password": s.remembers,
                    "check_new": s.check_new,
                })
            })
            .collect();
        return Output {
            json: Some(json!({ "servers": rows })),
            lines: Vec::new(),
        };
    }
    let mut lines = Vec::new();
    if servers.is_empty() {
        lines.push("No saved servers. Add one with tw catalog add.".into());
    }
    for s in &servers {
        // The name first; a secret address's host is not read.
        let address = |host: &Option<String>, key: bool, what: &str| match host {
            Some(h) => Some(format!("{what} {h}")),
            None if key => Some(format!("{what} address with a key")),
            None => None,
        };
        let parts: Vec<String> = [
            address(&s.catalog_host, s.catalog_key, "catalog"),
            address(&s.sync_host, s.sync_key, "sync"),
        ]
        .into_iter()
        .flatten()
        .collect();
        let mut line = s.name.clone();
        if !parts.is_empty() {
            line.push_str(&format!(": {}", parts.join(", ")));
        }
        line.push('.');
        if s.signs_in {
            // What the settings say, never whether a password is kept.
            line.push_str(if s.remembers {
                " Set to remember the password."
            } else {
                " Set to ask for the password each time."
            });
        }
        lines.push(line);
    }
    Output { json: None, lines }
}

fn add(
    d: &mut Driver,
    name: &str,
    address: &Secret,
    user: Option<&str>,
    sync: &Secret,
    check_new: bool,
    common: &Common,
) -> Result<Output> {
    let name = name.trim();
    if d.app.cli_find_server(name).is_some() {
        return Err(Plain(format!(
            "A server named {name} is saved already. Choose another name, or forget it first."
        ))
        .into());
    }
    // The password goes into the form only when a user name signs in.
    let password = if user.is_some_and(|u| !u.trim().is_empty()) {
        d.password_for_form()?
    } else {
        Secret::default()
    };
    let effects = d.app.cli_add_server(CliNewServer {
        name,
        catalog: address.expose(),
        user: user.unwrap_or_default(),
        password: &password,
        sync: sync.expose(),
        check_new,
    });
    drop(password);
    d.take(effects)?;
    d.settle()?;
    let Some(id) = d.app.cli_find_server(name) else {
        let why = d
            .errors
            .last()
            .cloned()
            .unwrap_or_else(|| format!("Server {name} not saved."));
        return Err(Plain(why).into());
    };
    let said = d.take_said();
    Ok(done(common, &id, name, "added", said))
}

fn forget(d: &mut Driver, name: &str, yes: bool, common: &Common) -> Result<Output> {
    let id = server(d, name)?;
    let shown = d.app.cli_servers().into_iter().find(|s| s.id == id);
    let shown = shown.map_or_else(|| name.to_owned(), |s| s.name);
    if !yes {
        let terminal = crate::cmd::stdin_is_terminal();
        if terminal {
            for line in forget_lines(&shown) {
                eprintln!("{line}");
            }
        }
        let mut input = std::io::stdin().lock();
        let ok = crate::cmd::confirm(
            &format!("Forget {shown}? y or n"),
            &mut input,
            terminal,
            "--yes",
        )?;
        if !ok {
            return Err(Plain(format!("Not forgotten: {shown} is kept.")).into());
        }
        d.answers.forget = true;
    }
    let effects = d.app.cli_forget_server(&id);
    d.take(effects)?;
    d.settle()?;
    if d.app.cli_find_server(&id).is_some() {
        return Err(Plain(format!("Not forgotten: {shown} is kept.")).into());
    }
    let said = d.take_said();
    Ok(done(common, &id, &shown, "forgotten", said))
}

/// What forgetting server `name` removes from this computer, meaning
/// first, one short line each (R9).
fn forget_lines(name: &str) -> Vec<String> {
    vec![
        format!("Forgetting {name} removes:"),
        "Its passwords and keys.".into(),
        "Its saved place in its catalog.".into(),
        "The books it found new.".into(),
        "Places waiting to be sent to it.".into(),
        "Downloads waiting from it.".into(),
        "Books' choice to sync with it.".into(),
    ]
}

/// A file's path as the reader knows it: without the `\\?\` that
/// Windows puts before a resolved drive path.
fn shown_path(path: PathBuf) -> PathBuf {
    textweaver_app::store::library::resolve_path(&path)
}

/// The output of a command that changed a server: the app's last word on
/// it, without the form's own chatter.
fn done(common: &Common, id: &str, name: &str, what: &str, said: Vec<String>) -> Output {
    let said: Vec<String> = said.into_iter().last().into_iter().collect();
    if common.json {
        return Output {
            json: Some(json!({ "server": id, "name": name, "done": what, "said": said })),
            lines: Vec::new(),
        };
    }
    let mut lines = vec![format!("Done: {name} {what}.")];
    lines.extend(said);
    Output { json: None, lines }
}

/// Opens server `id` at its first page.
fn open(d: &mut Driver, id: &str) -> Result<()> {
    let effects = d.app.cli_open_server(id);
    d.take(effects)?;
    d.settle()?;
    d.fail_on_error()
}

/// The row numbers of PATH, from 1.
fn parse_path(path: &str) -> Result<Vec<usize>> {
    path.split('/')
        .filter(|p| !p.trim().is_empty())
        .map(|p| match p.trim().parse::<usize>() {
            Ok(n) if n >= 1 => Ok(n),
            _ => Err(Plain(format!(
                "Path {path} is not row numbers: give numbers from 1, separated by slashes, such as 2/5."
            ))
            .into()),
        })
        .collect()
}

/// Goes down `path` from the first page, one row at a time.
fn walk(d: &mut Driver, path: &[usize]) -> Result<()> {
    for &n in path {
        let rows = d.app.cli_rows();
        let Some(&kind) = rows.get(n - 1) else {
            return Err(Plain(format!(
                "No row {n} here: this list has {} rows.",
                rows.len()
            ))
            .into());
        };
        match kind {
            CliRow::Level
            | CliRow::Book
            | CliRow::Found
            | CliRow::More
            | CliRow::Facet
            | CliRow::Action(CliAction::OtherFormats | CliAction::Details) => {}
            CliRow::Search | CliRow::SearchAll => {
                return Err(Plain(format!("Row {n} is a search: use tw catalog search.")).into());
            }
            CliRow::Action(_) | CliRow::Format => {
                return Err(
                    Plain(format!("Row {n} downloads or opens: use tw catalog get.")).into(),
                );
            }
            other => {
                return Err(
                    Plain(format!("Row {n} ({}) cannot be chosen here.", other.word())).into(),
                );
            }
        }
        d.dispatch(Command::Choose(n - 1))?;
        d.settle()?;
        d.fail_on_error()?;
    }
    Ok(())
}

/// The list shown now, numbered, as lines or JSON.
fn shown(d: &Driver, server: &str, common: &Common) -> Output {
    let (title, items) = d.list.clone().unwrap_or_default();
    let kinds = d.app.cli_rows();
    if common.json {
        let rows: Vec<_> = items
            .iter()
            .enumerate()
            .map(|(i, text)| {
                json!({
                    "number": i + 1,
                    "kind": kinds.get(i).map_or("other", |k| k.word()),
                    "text": text,
                })
            })
            .collect();
        return Output {
            json: Some(json!({ "server": server, "title": title, "rows": rows })),
            lines: Vec::new(),
        };
    }
    let mut lines = vec![format!("{title}, {} rows.", items.len())];
    lines.extend(
        items
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{}. {t}", i + 1)),
    );
    Output { json: None, lines }
}

fn browse(d: &mut Driver, name: &str, path: Option<&str>, common: &Common) -> Result<Output> {
    let id = server(d, name)?;
    let path = parse_path(path.unwrap_or_default())?;
    open(d, &id)?;
    walk(d, &path)?;
    Ok(shown(d, &id, common))
}

fn search(d: &mut Driver, words: &[String], all: bool, common: &Common) -> Result<Output> {
    let (id, words) = if all {
        (None, words.join(" "))
    } else {
        let [name, rest @ ..] = words else {
            return Err(Plain("Name a server, then the words to search for.".into()).into());
        };
        if rest.is_empty() {
            return Err(Plain("No words to search for.".into()).into());
        }
        (Some(server(d, name)?), rest.join(" "))
    };
    d.search_words = Some(words);
    match &id {
        Some(id) => {
            open(d, id)?;
            d.dispatch(Command::RunCommand(ActionId::CatalogSearch))?;
        }
        None => d.dispatch(Command::RunCommand(ActionId::CatalogSearchAll))?,
    }
    d.settle()?;
    d.fail_on_error()?;
    Ok(shown(d, id.as_deref().unwrap_or("all"), common))
}

/// Follows download `id` to its end: its file.
fn follow(d: &mut Driver, id: u64) -> Result<PathBuf> {
    let mut asked = 0;
    loop {
        d.settle()?;
        match d.app.cli_download(id) {
            Some(CliDownload::Done(path)) => return Ok(path),
            Some(CliDownload::Failed(why)) => return Err(Plain(why).into()),
            Some(CliDownload::ServerChanged) => {
                return Err(Plain(
                    "Not downloaded: the server's settings changed. Try again.".into(),
                )
                .into());
            }
            Some(CliDownload::Stopped) | None => {
                return Err(Plain("Download stopped.".into()).into());
            }
            Some(CliDownload::Running | CliDownload::Waits | CliDownload::NeedsPassword) => {
                asked += 1;
                if asked > 3 {
                    return Err(Plain(
                        "Download waits and cannot go on: open Downloads in textweaver.".into(),
                    )
                    .into());
                }
                let effects = d.app.cli_download_ask(id);
                d.take(effects)?;
            }
        }
    }
}

/// Follows a download begun with `start` to its file.
fn finish_get(d: &mut Driver, start: CliStart, before: u64) -> Result<PathBuf> {
    match start {
        CliStart::Here(path) => Ok(path),
        CliStart::Queued(id) => follow(d, id),
        CliStart::Asked => {
            d.settle()?;
            let id = d.app.cli_newest_download();
            if id > before {
                follow(d, id)
            } else {
                d.fail_on_error()?;
                Err(Plain("Not downloaded.".into()).into())
            }
        }
    }
}

fn get(
    d: &mut Driver,
    name: &str,
    path: &str,
    format: Option<&str>,
    to: Option<&Path>,
    common: &Common,
) -> Result<Output> {
    let id = server(d, name)?;
    let path = parse_path(path)?;
    if path.is_empty() {
        return Err(Plain("Give the row numbers down to the book, such as 2/5.".into()).into());
    }
    open(d, &id)?;
    walk(d, &path)?;
    let before = d.app.cli_newest_download();
    let start = d.app.cli_get_shown(format).map_err(Plain)?;
    let file = shown_path(finish_get(d, start, before)?);
    let copied = match to {
        Some(folder) => Some(shown_path(
            d.app.cli_copy_book(&file, folder).map_err(Plain)?,
        )),
        None => None,
    };
    let printed = copied.clone().unwrap_or_else(|| file.clone());
    if common.json {
        return Ok(Output {
            json: Some(json!({
                "server": id,
                "file": file.display().to_string(),
                "copy": copied.map(|c| c.display().to_string()),
            })),
            lines: Vec::new(),
        });
    }
    Ok(Output {
        json: None,
        lines: vec![printed.display().to_string()],
    })
}

fn new_books(d: &mut Driver, name: Option<&str>, get: bool, common: &Common) -> Result<Output> {
    let ids = match name {
        Some(n) => vec![server(d, n)?],
        None => d.app.cli_servers().into_iter().map(|s| s.id).collect(),
    };
    let effects = d.app.cli_check_new(ids.clone());
    d.take(effects)?;
    d.settle()?;
    let mut books = Vec::new();
    let mut files = Vec::new();
    let mut refused = Vec::new();
    for id in &ids {
        for (n, book) in d.app.cli_found(id).into_iter().enumerate() {
            if get && book.is_book {
                if book.human_use_only {
                    refused.push(format!("{}: {}", book.title, book.server_name));
                } else {
                    let before = d.app.cli_newest_download();
                    let file = d
                        .app
                        .cli_get_found(id, n)
                        .map_err(|e| anyhow::Error::new(Plain(e)))
                        .and_then(|start| finish_get(d, start, before));
                    match file {
                        Ok(f) => files.push(shown_path(f).display().to_string()),
                        // A refused question stops the whole run.
                        Err(e) if d.halted() => return Err(e),
                        Err(e) => refused.push(format!("{}: {}", book.title, e)),
                    }
                }
            }
            books.push(book);
        }
    }
    let said = d.take_said();
    let out = if common.json {
        let rows: Vec<_> = books
            .iter()
            .map(|b| {
                json!({
                    "server": b.server,
                    "title": b.title,
                    "authors": b.authors,
                    "human_use_only": b.human_use_only,
                })
            })
            .collect();
        Output {
            json: Some(json!({
                "books": rows,
                "files": files,
                "not_downloaded": refused,
                "said": said,
            })),
            lines: Vec::new(),
        }
    } else {
        let mut lines = vec![match books.len() {
            0 => "No new books.".to_owned(),
            1 => "1 new book.".to_owned(),
            n => format!("{n} new books."),
        }];
        for b in &books {
            let by = if b.authors.is_empty() {
                String::new()
            } else {
                format!(", by {}", b.authors.join(", "))
            };
            lines.push(format!("{}{by}. On {}.", b.title, b.server_name));
        }
        lines.extend(files.iter().cloned());
        lines.extend(refused.iter().map(|r| format!("Not downloaded: {r}")));
        lines.extend(said);
        Output { json: None, lines }
    };
    if !refused.is_empty() {
        print(&out);
        return Err(crate::cmd::NothingFound.into());
    }
    d.fail_on_error()?;
    Ok(out)
}

/// One address's result in `tw catalog check`.
struct Checked {
    ok: bool,
    line: String,
}

impl Checked {
    fn json(&self) -> serde_json::Value {
        json!({ "ok": self.ok, "said": self.line })
    }
}

/// `tw catalog check`: the catalog address answers (its first page, with
/// its sign-in when it asks), then the sync address signs in (the app's
/// own sign-in check), one line each. A server with only one address is
/// checked on that one.
fn check(d: &mut Driver, name: &str, common: &Common) -> Result<Output> {
    let id = server(d, name)?;
    let saved = d.app.cli_servers().into_iter().find(|s| s.id == id);
    let has_catalog = saved
        .as_ref()
        .is_some_and(|s| s.catalog_host.is_some() || s.catalog_key);
    let has_sync = saved
        .as_ref()
        .is_some_and(|s| s.sync_host.is_some() || s.sync_key);
    let mut catalog = None;
    if has_catalog {
        catalog = Some(match open(d, &id) {
            Ok(()) => Checked {
                ok: true,
                line: "Pass: catalog answers.".into(),
            },
            // A refused question stops the whole run.
            Err(e) if d.halted() => return Err(e),
            Err(e) => Checked {
                ok: false,
                line: format!("Fail: catalog: {}", plain_line(&e)),
            },
        });
    }
    let mut sync = None;
    if has_sync {
        d.errors.clear();
        let effects = d.app.cli_check_sync(&id);
        d.take(effects)?;
        d.settle()?;
        sync = Some(match d.app.cli_sync_checked() {
            Some(CliSyncCheck::SignedIn) => Checked {
                ok: true,
                line: "Pass: sync signed in.".into(),
            },
            Some(CliSyncCheck::Failed(why)) => Checked {
                ok: false,
                line: format!("Fail: sync: {why}"),
            },
            None => Checked {
                ok: false,
                line: format!(
                    "Fail: sync: {}",
                    d.errors
                        .last()
                        .cloned()
                        .unwrap_or_else(|| "not checked.".into())
                ),
            },
        });
    }
    let passed = [&catalog, &sync].into_iter().flatten().all(|c| c.ok);
    let out = if common.json {
        Output {
            json: Some(json!({
                "server": id,
                "ok": passed,
                "catalog": catalog.as_ref().map(Checked::json),
                "sync": sync.as_ref().map(Checked::json),
            })),
            lines: Vec::new(),
        }
    } else {
        Output {
            json: None,
            lines: [catalog, sync]
                .into_iter()
                .flatten()
                .map(|c| c.line)
                .collect(),
        }
    };
    if !passed {
        print(&out);
        return Err(NothingFound.into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
