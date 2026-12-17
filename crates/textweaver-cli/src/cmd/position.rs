//! `tw position status|pull|push FILE`: a book's reading position with
//! its sync server (KOSync), as "Sync my place now" does it in the app
//! (the catalogs spec, Part K).
//!
//! - `status` says where the server's place is, then what pull would do:
//!   nothing moves, nothing is sent.
//! - `pull` goes to the server's place, unless the place here is newer,
//!   and saves it as the book's place; nothing is sent.
//! - `push` fetches first, as the apps do, then sends the place here. When
//!   the server holds another device's place further on, it sends nothing
//!   and fails, naming `--over-further`.
//!
//! Sync off for the book, no sync server, or a direction that does not
//! allow the command fails: nothing was done. The book's server,
//! direction, sign-in and every consent are the app's
//! (`textweaver_app::catalog_cli`). Opening the book here makes no
//! request of its own.

use std::path::PathBuf;

use anyhow::Result;
use serde_json::json;
use textweaver_app::catalog_cli::PositionOp;
use textweaver_app::catalog_http::Secret;

use crate::cmd::catalog::{Common, Output, PasswordArg, failed_json};
use crate::cmd::catalog_drive::{Answers, Driver, SyncConsents, read_stdin_line};
use crate::cmd::{Plain, outln};

/// The yes the reader gave for the book's sync address, the only address
/// `tw position` uses.
#[derive(clap::Args, Debug, Clone, Default)]
pub struct PositionConsents {
    /// Yes to sending the sync key over plain http, with no encryption.
    /// Recorded for the sync address.
    #[arg(long)]
    pub allow_plain_http: bool,
    /// Yes to "Is this server on your own network?" for the sync address.
    /// Recorded for that address.
    #[arg(long)]
    pub home_network: bool,
    /// For push: send the place here even over another device's place
    /// further on. This run only.
    #[arg(long)]
    pub over_further: bool,
}

/// Arguments for `tw position`.
#[derive(clap::Args, Debug)]
pub struct Args {
    /// What to do.
    #[command(subcommand)]
    pub command: PositionCommand,
}

/// What every `tw position` command takes.
#[derive(clap::Args, Debug, Clone)]
pub struct Book {
    /// The book.
    pub file: PathBuf,
    /// The password's source.
    #[command(flatten)]
    pub password: PasswordArg,
    /// Answers to the app's questions.
    #[command(flatten)]
    pub consents: PositionConsents,
    /// JSON and the home folder.
    #[command(flatten)]
    pub common: Common,
}

/// `tw position` commands.
#[derive(clap::Subcommand, Debug)]
pub enum PositionCommand {
    /// Say where the sync server's place for the book is.
    Status(Book),
    /// Go to the sync server's place for the book, and keep it.
    Pull(Book),
    /// Send the place here to the book's sync server.
    Push(Book),
}

/// Runs `tw position`.
pub fn run(args: Args) -> Result<()> {
    let json = match &args.command {
        PositionCommand::Status(b) | PositionCommand::Pull(b) | PositionCommand::Push(b) => {
            b.common.json
        }
    };
    let out = execute(args.command, |_| {}).inspect_err(|e| failed_json(json, e))?;
    match &out.json {
        Some(v) => outln!("{}", serde_json::to_string_pretty(v).unwrap_or_default()),
        None => {
            for line in &out.lines {
                outln!("{}", crate::cmd::terminal_safe(line));
            }
        }
    }
    Ok(())
}

/// Runs one command, with `prepare` run on the driver first.
pub(crate) fn execute(
    command: PositionCommand,
    prepare: impl FnOnce(&mut Driver),
) -> Result<Output> {
    let (op, book) = match command {
        PositionCommand::Status(b) => (PositionOp::Status, b),
        PositionCommand::Pull(b) => (PositionOp::Pull, b),
        PositionCommand::Push(b) => (PositionOp::Push, b),
    };
    // Sync is the only address here: its questions take the plain flags.
    let answers = Answers {
        sync: SyncConsents {
            allow_plain_http_sync: book.consents.allow_plain_http,
            home_network_sync: book.consents.home_network,
        },
        sync_flags: ("--allow-plain-http", "--home-network"),
        ..Answers::default()
    };
    let mut d = Driver::new(book.common.home.clone(), answers, book.password.from());
    if book.password.password_stdin {
        d.give_password(Secret::new(read_stdin_line()?));
    }
    prepare(&mut d);
    let r = position(&mut d, op, &book);
    d.finish();
    r
}

fn position(d: &mut Driver, op: PositionOp, book: &Book) -> Result<Output> {
    let effects = d
        .app
        .open(&book.file)
        .map_err(|e| Plain(format!("Could not open {}: {e}", book.file.display())))?;
    d.take(effects)?;
    d.errors.clear();
    d.take_said();
    let facts = d.app.cli_position_facts();
    let effects = d.app.cli_position(op, book.consents.over_further);
    d.take(effects)?;
    d.settle()?;
    if d.app.cli_position_held_further() {
        let why = d.errors.last().cloned().unwrap_or_default();
        return Err(Plain(format!(
            "{} Add --over-further to send the place here anyway.",
            why.trim()
        ))
        .into());
    }
    d.fail_on_error()?;
    if op == PositionOp::Pull {
        d.app
            .save_position()
            .map_err(|e| Plain(format!("The place was not saved: {e}")))?;
    }
    let said = d.take_said();
    let word = match op {
        PositionOp::Status => "status",
        PositionOp::Pull => "pull",
        PositionOp::Push => "push",
    };
    if book.common.json {
        return Ok(Output {
            json: Some(json!({
                "op": word,
                "server": facts.server,
                "off": facts.off,
                "direction": facts.direction,
                "waiting": facts.waiting,
                "said": said,
            })),
            lines: Vec::new(),
        });
    }
    let mut lines = said;
    if op == PositionOp::Status && facts.waiting > 0 {
        lines.push(format!(
            "{} {} to be sent.",
            facts.waiting,
            if facts.waiting == 1 {
                "place waits"
            } else {
                "places wait"
            }
        ));
    }
    Ok(Output { json: None, lines })
}
