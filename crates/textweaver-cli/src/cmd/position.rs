//! `tw position status|pull|push FILE`: a book's reading position with
//! its sync server (KOSync), as "Sync my place now" does it in the app
//! (the catalogs spec, Part K).
//!
//! - `status` says where the server's place is: nothing moves, nothing is
//!   sent.
//! - `pull` goes to the server's place, unless the place here is newer,
//!   and saves it as the book's place; nothing is sent.
//! - `push` sends the place here; nothing is fetched.
//!
//! The book's server, direction, sign-in and every consent are the app's
//! (`textweaver_app::catalog_cli`). Opening the book here makes no
//! request of its own.

use std::path::PathBuf;

use anyhow::Result;
use serde_json::json;
use textweaver_app::catalog_cli::PositionOp;

use crate::cmd::catalog::{Common, Output, PasswordArg};
use crate::cmd::catalog_drive::{Answers, Consents, Driver, PasswordFrom};
use crate::cmd::{Plain, outln};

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
    pub consents: Consents,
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
    let out = execute(args.command, |_| {})?;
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
    let answers = Answers {
        consents: book.consents.clone(),
        ..Answers::default()
    };
    let from = if book.password.password_stdin {
        PasswordFrom::Stdin
    } else {
        PasswordFrom::Terminal
    };
    let mut d = Driver::new(book.common.home.clone(), answers, from);
    if book.password.password_stdin {
        let p = crate::cmd::catalog_drive::read_password(PasswordFrom::Stdin)?;
        d.give_password(p);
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
    let effects = d.app.cli_position(op);
    d.take(effects)?;
    d.settle()?;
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
