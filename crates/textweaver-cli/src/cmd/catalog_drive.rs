//! What `tw catalog` and `tw position` share: the app run without a
//! window or a voice, the questions it asks answered only by the flags
//! the reader gave, and the password asked once.
//!
//! The command line keeps no rule of its own. Every request is the app's
//! own (`textweaver_app::catalog_cli`): its saved servers, consents,
//! gates, downloads and position sync. Where the app would ask "y or n",
//! [`Driver::settle`] answers yes only when the flag for exactly that
//! question was given. Otherwise it answers nothing at all, not even no:
//! the run stops there ([`App::cli_halt`]), every request under way is
//! stopped, no prompt is answered and no password is sent, and the
//! command fails with the question and the flag that answers it.

use std::io::{BufRead, IsTerminal as _, Write as _};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Result;
use textweaver_app::a11y::{Announcer, Priority};
use textweaver_app::catalog_cli::CliQuestion;
use textweaver_app::catalog_http::Secret;
use textweaver_app::{App, Command, Confirm, Effect, PromptPurpose};

use crate::cmd::Plain;

/// How long the servers may go without any progress (an answer, a
/// download's bytes): then the run stops in words.
const STEP_LIMIT: Duration = Duration::from_secs(180);

/// How long a stopped download is given to end, so its partial file goes.
const ENDING_LIMIT: Duration = Duration::from_secs(10);

/// The yes the reader gave on the command line for a catalog address,
/// one flag a question.
#[derive(clap::Args, Debug, Clone, Default)]
pub struct Consents {
    /// Yes to signing in to, or sending a key to, the catalog address over
    /// plain http, with no encryption. Recorded for that address.
    #[arg(long)]
    pub allow_plain_http: bool,
    /// Yes to "Is this server on your own network?" for the catalog
    /// address. Recorded for that address.
    #[arg(long)]
    pub home_network: bool,
    /// Yes to following a link of this catalog into your own network, for
    /// this run only.
    #[arg(long)]
    pub allow_home_link: bool,
    /// Yes to following a plain http link from an https catalog, for this
    /// run only.
    #[arg(long)]
    pub allow_plain_link: bool,
}

/// The yes the reader gave for a server's sync address, asked about
/// apart from its catalog address.
#[derive(clap::Args, Debug, Clone, Default)]
pub struct SyncConsents {
    /// Yes to sending the sync key over plain http, with no encryption,
    /// to the sync address. Recorded for that address.
    #[arg(long)]
    pub allow_plain_http_sync: bool,
    /// Yes to "Is this server on your own network?" for the sync address.
    /// Recorded for that address.
    #[arg(long)]
    pub home_network_sync: bool,
}

/// Every flag that can answer a question, gathered.
#[derive(Debug, Clone)]
pub(crate) struct Answers {
    /// The catalog address's questions.
    pub consents: Consents,
    /// The sync address's questions.
    pub sync: SyncConsents,
    /// The flags that answer the sync address's questions: `tw catalog`
    /// names them apart; `tw position`, where sync is the only address,
    /// uses the plain names.
    pub sync_flags: (&'static str, &'static str),
    /// `--same-sign-in` (tw catalog add).
    pub same_sign_in: bool,
    /// `--check-new` (tw catalog add).
    pub check_new: bool,
    /// `--allow-large` (tw catalog get and new).
    pub large: bool,
    /// `--save-unreadable` (tw catalog get and new).
    pub unreadable: bool,
    /// `--yes` (tw catalog forget).
    pub forget: bool,
}

impl Default for Answers {
    fn default() -> Self {
        Self {
            consents: Consents::default(),
            sync: SyncConsents::default(),
            sync_flags: ("--allow-plain-http-sync", "--home-network-sync"),
            same_sign_in: false,
            check_new: false,
            large: false,
            unreadable: false,
            forget: false,
        }
    }
}

impl Answers {
    /// Yes, or a refusal naming the flag that would answer yes; `None`
    /// when no flag can: the question is answered in the app.
    fn answer(&self, q: CliQuestion) -> Answer {
        let c = &self.consents;
        let s = &self.sync;
        let given = |on: bool, flag: &'static str| {
            if on {
                Answer::Yes
            } else {
                Answer::Refuse(Some(flag))
            }
        };
        match q {
            CliQuestion::PlainHttp { sync: false } => {
                given(c.allow_plain_http, "--allow-plain-http")
            }
            CliQuestion::PlainHttp { sync: true } => {
                given(s.allow_plain_http_sync, self.sync_flags.0)
            }
            CliQuestion::Home { sync: false } => given(c.home_network, "--home-network"),
            CliQuestion::Home { sync: true } => given(s.home_network_sync, self.sync_flags.1),
            CliQuestion::PrivateLink => given(c.allow_home_link, "--allow-home-link"),
            CliQuestion::PlainLink => given(c.allow_plain_link, "--allow-plain-link"),
            CliQuestion::SameSignIn => given(self.same_sign_in, "--same-sign-in"),
            CliQuestion::CheckNew => given(self.check_new, "--check-new"),
            CliQuestion::Large => given(self.large, "--allow-large"),
            CliQuestion::UnreadableFormat => given(self.unreadable, "--save-unreadable"),
            CliQuestion::Forget => given(self.forget, "--yes"),
            // A saved password sent to a moved address is a yes given in
            // the app, where the new host is read out.
            CliQuestion::KeepPassword
            | CliQuestion::TryHttp
            | CliQuestion::SaveUntested
            | CliQuestion::GoToPlace
            | CliQuestion::Other => Answer::Refuse(None),
        }
    }
}

enum Answer {
    Yes,
    Refuse(Option<&'static str>),
}

/// The announcements, kept in order for the command's output.
#[derive(Clone, Default)]
struct Said(Arc<Mutex<Vec<(String, Priority)>>>);

impl Announcer for Said {
    fn announce(&mut self, text: &str, priority: Priority) {
        if let Ok(mut said) = self.0.lock() {
            said.push((text.to_owned(), priority));
        }
    }
}

/// Where the password comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PasswordFrom {
    /// `--password-stdin`: one line of standard input, read before any
    /// request; never read again.
    Stdin,
    /// Asked on the terminal without echo, when the server asks.
    Terminal,
}

/// The app, driven.
pub(crate) struct Driver {
    pub app: App,
    said: Said,
    pub answers: Answers,
    /// Where the password comes from.
    password_from: PasswordFrom,
    /// The password, once read: used for one prompt only.
    password: Option<Secret>,
    /// How many times the server asked for a password in this run.
    password_asks: u8,
    /// What a search prompt is answered with.
    pub search_words: Option<String>,
    /// The list shown last: its title and rows.
    pub list: Option<(String, Vec<String>)>,
    /// Why the run stopped: a question refused, or a prompt the command
    /// line cannot answer. From then on nothing is answered or sent.
    halted: Option<String>,
    /// Errors said, in order.
    pub errors: Vec<String>,
    /// Where the `--…-stdin` values are read from: standard input, unless
    /// a test gives its own lines.
    input: Option<Box<dyn BufRead>>,
    /// How many lines of it were read.
    lines_read: usize,
    /// For the tests: what a password prompt is answered with.
    #[cfg(test)]
    pub test_password: Option<String>,
}

impl Driver {
    /// Builds the app with the settings under `home` (or the usual place),
    /// silent, with nothing automatic: no quiet check, no automatic
    /// position sync.
    pub(crate) fn new(home: Option<PathBuf>, answers: Answers, from: PasswordFrom) -> Self {
        let opts = textweaver_tui::Options {
            no_speech: true,
            mode: Some(textweaver_tui::AccessMode::SelfVoicing),
            backend: Some("null".into()),
            home,
            theme: None,
            log: None,
        };
        let said = Said::default();
        let (mut app, _) = textweaver_tui::build_app_with(&opts, Box::new(said.clone()));
        app.cli_headless();
        Self {
            app,
            said,
            answers,
            password_from: from,
            password: None,
            password_asks: 0,
            search_words: None,
            list: None,
            halted: None,
            errors: Vec::new(),
            input: None,
            lines_read: 0,
            #[cfg(test)]
            test_password: None,
        }
    }

    /// For the tests: the lines the `--…-stdin` values are read from.
    #[cfg(test)]
    pub(crate) fn set_input(&mut self, lines: &str) {
        self.input = Some(Box::new(std::io::Cursor::new(lines.as_bytes().to_vec())));
    }

    /// The next line of standard input, for `what` ("catalog address",
    /// "password"). A missing or empty line is refused in words naming
    /// `what` and the line, never the line's text.
    fn stdin_value(&mut self, what: &str) -> Result<Secret> {
        self.lines_read += 1;
        let n = self.lines_read;
        let mut line = String::new();
        let read = match self.input.as_mut() {
            Some(input) => input.read_line(&mut line),
            None => std::io::stdin().lock().read_line(&mut line),
        };
        let line = Secret::new(line);
        let bytes = read?;
        let value = line.expose().trim_end_matches(['\r', '\n']);
        if bytes == 0 {
            return Err(Plain(format!(
                "Not done: no {what} on standard input, line {n} is missing. {STDIN_ORDER}"
            ))
            .into());
        }
        if value.trim().is_empty() {
            return Err(Plain(format!(
                "Not done: no {what} on standard input, line {n} was empty. {STDIN_ORDER}"
            ))
            .into());
        }
        Ok(Secret::new(value.to_owned()))
    }

    /// An address from standard input (`--address-stdin`, or
    /// `--sync-stdin` when `sync`): it must read as an http or https
    /// address by the apps' own check, or it is refused without being
    /// shown, since it may be a password given out of order.
    pub(crate) fn stdin_address(&mut self, what: &str, sync: bool) -> Result<Secret> {
        let value = self.stdin_value(what)?;
        if !self.app.cli_address_reads(value.expose(), sync) {
            return Err(Plain(format!(
                "Not done: the {what} on standard input, line {}, is not an http or https address. {STDIN_ORDER}",
                self.lines_read
            ))
            .into());
        }
        Ok(value)
    }

    /// The password from standard input (`--password-stdin`), kept for
    /// the one prompt. A line that reads as an address is refused without
    /// being shown: the lines are likely out of order.
    pub(crate) fn stdin_password(&mut self) -> Result<()> {
        let value = self.stdin_value("password")?;
        if self.app.cli_address_reads(value.expose(), false) {
            return Err(Plain(format!(
                "Not done: the password on standard input, line {}, looks like an address. {STDIN_ORDER}",
                self.lines_read
            ))
            .into());
        }
        self.give_password(value);
        Ok(())
    }

    /// The announcements since the last call, oldest first.
    pub(crate) fn take_said(&mut self) -> Vec<String> {
        self.said
            .0
            .lock()
            .map(|mut s| s.drain(..).map(|(t, _)| t).collect())
            .unwrap_or_default()
    }

    /// How many announcements are waiting: a change is progress.
    fn said_count(&self) -> usize {
        self.said.0.lock().map(|s| s.len()).unwrap_or_default()
    }

    /// The last thing said assertively: a question or an error.
    fn last_assertive(&self) -> Option<String> {
        self.said.0.lock().ok().and_then(|s| {
            s.iter()
                .rev()
                .find(|(_, p)| *p == Priority::Assertive)
                .map(|(t, _)| t.clone())
        })
    }

    /// True once the run has stopped at a question or a prompt.
    pub(crate) fn halted(&self) -> bool {
        self.halted.is_some()
    }

    /// The error that stopped the run.
    fn halted_error(&self) -> Option<anyhow::Error> {
        self.halted.clone().map(|line| Plain(line).into())
    }

    /// Stops the run with `why`: nothing answered, every request stopped,
    /// a stopped download given a moment to end so its partial file goes.
    fn halt(&mut self, why: String) -> anyhow::Error {
        if self.halted.is_none() {
            self.halted = Some(why);
            self.app.cli_halt();
            let end = Instant::now() + ENDING_LIMIT;
            while self.app.cli_halting() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(15));
                let effects = self.app.cli_tick();
                // Taken in only for its errors: a prompt is answered by
                // nothing now.
                let _ = self.take(effects);
            }
        }
        self.halted_error()
            .unwrap_or_else(|| Plain("Stopped.".into()).into())
    }

    /// Takes in the effects of one step.
    pub(crate) fn take(&mut self, effects: Vec<Effect>) -> Result<()> {
        for effect in effects {
            match effect {
                Effect::ShowList { title, items } => self.list = Some((title, items)),
                Effect::Prompt { label, purpose } => {
                    let effects = self.prompt(&label, purpose)?;
                    self.take(effects)?;
                }
                _ => {}
            }
        }
        if self.app.status_is_error() {
            // The command line says "Error:" itself.
            let text = self.app.status_text();
            let text = text.strip_prefix("Error: ").unwrap_or(text).to_owned();
            if self.errors.last() != Some(&text) {
                self.errors.push(text);
            }
        }
        Ok(())
    }

    /// Dispatches `cmd` and takes in what it did; nothing once the run
    /// has stopped.
    pub(crate) fn dispatch(&mut self, cmd: Command) -> Result<()> {
        if let Some(e) = self.halted_error() {
            return Err(e);
        }
        let effects = self.app.dispatch(cmd);
        self.take(effects)
    }

    /// Answers a prompt the app opened: the password, or the search's
    /// words. Any other prompt, a second password prompt, or any prompt
    /// after the run stopped, is answered by nothing: the run stops.
    fn prompt(&mut self, label: &str, purpose: PromptPurpose) -> Result<Vec<Effect>> {
        if let Some(e) = self.halted_error() {
            return Err(e);
        }
        match purpose {
            PromptPurpose::CatalogPassword => {
                self.password_asks += 1;
                if self.password_asks > 1 {
                    return Err(self.halt(
                        "Not done: the server asked for the password again. It was refused, and nothing more was sent."
                            .into(),
                    ));
                }
                let password = match self.password(label) {
                    Ok(p) => p,
                    Err(e) => return Err(self.halt(plain_line(&e))),
                };
                Ok(self
                    .app
                    .dispatch(Command::Answer(password.expose().to_owned())))
            }
            PromptPurpose::CatalogSearch | PromptPurpose::CatalogSearchAll => {
                match self.search_words.take() {
                    Some(words) => Ok(self.app.dispatch(Command::Answer(words))),
                    None => Err(self.halt("No words to search for.".into())),
                }
            }
            _ => {
                // The form opened again on a field to correct: what was
                // said says why.
                let why = self
                    .last_assertive()
                    .or_else(|| self.errors.last().cloned())
                    .unwrap_or_else(|| "The server's details were not accepted.".into());
                Err(self.halt(why))
            }
        }
    }

    /// The password: the one given before the run, else asked on the
    /// terminal with the app's own words for it (`label`).
    fn password(&mut self, label: &str) -> Result<Secret> {
        #[cfg(test)]
        if let Some(p) = self.test_password.clone() {
            return Ok(Secret::new(p));
        }
        if let Some(p) = self.password.take() {
            return Ok(p);
        }
        if self.password_from == PasswordFrom::Stdin {
            return Err(Plain(
                "No password left: the one from standard input was used already.".into(),
            )
            .into());
        }
        read_password(label)
    }

    /// The password for the server form (`tw catalog add`), read now: the
    /// form takes it with the user name.
    pub(crate) fn password_for_form(&mut self) -> Result<Secret> {
        self.password("")
    }

    /// Sets the password given before the run (`--password-stdin`).
    pub(crate) fn give_password(&mut self, password: Secret) {
        self.password = Some(password);
    }

    /// Runs the app until nothing is under way and no question is open:
    /// each question answered yes by its flag, or the run stopped there,
    /// unanswered; each prompt answered by what was given.
    pub(crate) fn settle(&mut self) -> Result<()> {
        let mut last_progress = Instant::now();
        let mut mark = (self.app.cli_progress(), self.said_count());
        loop {
            if let Some(e) = self.halted_error() {
                return Err(e);
            }
            if let Some(q) = self.app.cli_question() {
                match self.answers.answer(q) {
                    Answer::Yes => {
                        self.dispatch(Command::Confirm(Confirm::Yes))?;
                        if self.app.cli_question() == Some(q) {
                            // Still open: the app did not take the yes.
                            let text = self.last_assertive().unwrap_or_default();
                            return Err(self.halt(format!(
                                "Not done: the app did not take the yes to \"{}\".",
                                question_text(&text)
                            )));
                        }
                    }
                    Answer::Refuse(flag) => {
                        let text = self.last_assertive().unwrap_or_default();
                        return Err(self.halt(refusal(&text, flag)));
                    }
                }
                last_progress = Instant::now();
                continue;
            }
            if !self.app.cli_busy() {
                break;
            }
            let now_mark = (self.app.cli_progress(), self.said_count());
            if now_mark != mark {
                mark = now_mark;
                last_progress = Instant::now();
            }
            if last_progress.elapsed() > STEP_LIMIT {
                return Err(self.halt(
                    "Stopped: the server sent nothing for three minutes. Try again later.".into(),
                ));
            }
            std::thread::sleep(Duration::from_millis(15));
            let effects = self.app.cli_tick();
            self.take(effects)?;
        }
        Ok(())
    }

    /// Fails with the last error said, if any.
    pub(crate) fn fail_on_error(&self) -> Result<()> {
        if let Some(e) = self.halted_error() {
            return Err(e);
        }
        match self.errors.last() {
            Some(e) => Err(Plain(e.clone()).into()),
            None => Ok(()),
        }
    }

    /// The end of the run: settings and records saved.
    pub(crate) fn finish(&mut self) {
        self.app.cli_finish();
    }
}

/// The question's words, without its "y or n", wherever it stands.
fn question_text(question: &str) -> String {
    let words: Vec<&str> = question.split_whitespace().collect();
    let mut kept: Vec<&str> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        let y_or_n = words[i] == "y"
            && words.get(i + 1) == Some(&"or")
            && words
                .get(i + 2)
                .is_some_and(|w| w.trim_end_matches(['.', ',']) == "n");
        if y_or_n {
            i += 3;
            continue;
        }
        kept.push(words[i]);
        i += 1;
    }
    let q = kept.join(" ");
    if q.is_empty() {
        return "The app asked a question?".into();
    }
    if q.ends_with(['?', '.']) {
        q
    } else {
        format!("{q}?")
    }
}

/// The line for a question refused: the question, then how to say yes.
fn refusal(question: &str, flag: Option<&str>) -> String {
    let q = question_text(question);
    match flag {
        Some(flag) => format!("Not done: asked \"{q}\". Add {flag} to answer yes."),
        None => format!("Not done: asked \"{q}\". Answer it in textweaver's catalogs."),
    }
}

/// The order of the `--…-stdin` values, said with every refusal of one.
const STDIN_ORDER: &str =
    "Standard input holds one value a line: catalog address, sync address, password.";

/// Asks for the password on the terminal without echo, with the app's
/// own words for it (`label`, which names the server). With no terminal,
/// fails in words: a password is never waited for unseen.
fn read_password(label: &str) -> Result<Secret> {
    if !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
        return Err(Plain(
            "No password: the server asks for one. Give it with --password-stdin, or run this in a terminal to be asked."
                .into(),
        )
        .into());
    }
    ask_hidden(&password_prompt(label))
}

/// "Password for Home shelf, not shown: ", meaning first.
fn password_prompt(label: &str) -> String {
    let label = label.trim().trim_end_matches(':').trim();
    if label.is_empty() {
        "Password, not shown: ".to_owned()
    } else {
        format!("{label}, not shown: ")
    }
}

/// Asks on the terminal with the keys typed not shown or spoken:
/// Backspace takes one back, Enter ends, Escape or Ctrl+C cancels.
fn ask_hidden(prompt: &str) -> Result<Secret> {
    use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use ratatui::crossterm::terminal;
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();
    terminal::enable_raw_mode()?;
    let mut typed = String::new();
    let canceled = || anyhow::Error::new(Plain("Canceled: nothing was sent.".into()));
    let outcome = loop {
        let ev = match event::read() {
            Ok(ev) => ev,
            Err(e) => break Err(anyhow::Error::new(e)),
        };
        let Event::Key(key) = ev else { continue };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        match key.code {
            KeyCode::Enter => break Ok(()),
            KeyCode::Esc => break Err(canceled()),
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                break Err(canceled());
            }
            KeyCode::Backspace => {
                typed.pop();
            }
            KeyCode::Char(c) => typed.push(c),
            _ => {}
        }
    };
    let _ = terminal::disable_raw_mode();
    eprintln!();
    // The typed text moves into the secret, which clears it when dropped,
    // canceled or not.
    let secret = Secret::new(typed);
    outcome.map(|()| secret)
}

/// An error's line as [`crate::cmd::one_line`] makes it, without its
/// leading "Error: ".
pub(crate) fn plain_line(err: &anyhow::Error) -> String {
    let line = crate::cmd::one_line(err);
    match line.strip_prefix("Error: ") {
        Some(rest) => rest.to_owned(),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_the_question_and_its_flag() {
        let line = refusal(
            "Sign in to Example over plain http? y or n",
            Some("--allow-plain-http"),
        );
        assert_eq!(
            line,
            "Not done: asked \"Sign in to Example over plain http?\". Add --allow-plain-http to answer yes."
        );
        // A question that goes on after its "y or n" keeps its words.
        let line = refusal(
            "Use the saved password for sync? y or n. The sync address of Shelf is now at example.org; No forgets it.",
            None,
        );
        assert_eq!(
            line,
            "Not done: asked \"Use the saved password for sync? The sync address of Shelf is now at example.org; No forgets it.\". Answer it in textweaver's catalogs."
        );
    }

    #[test]
    fn the_password_prompt_names_the_server_first() {
        assert_eq!(
            password_prompt("Password for Home shelf:"),
            "Password for Home shelf, not shown: "
        );
        assert_eq!(password_prompt(""), "Password, not shown: ");
    }

    /// Every kind of question the app asks.
    const ALL: [CliQuestion; 16] = [
        CliQuestion::PlainHttp { sync: false },
        CliQuestion::PlainHttp { sync: true },
        CliQuestion::Home { sync: false },
        CliQuestion::Home { sync: true },
        CliQuestion::PrivateLink,
        CliQuestion::PlainLink,
        CliQuestion::SameSignIn,
        CliQuestion::KeepPassword,
        CliQuestion::TryHttp,
        CliQuestion::SaveUntested,
        CliQuestion::CheckNew,
        CliQuestion::Forget,
        CliQuestion::Large,
        CliQuestion::UnreadableFormat,
        CliQuestion::GoToPlace,
        CliQuestion::Other,
    ];

    /// The flag each question is answered yes by, if any.
    fn flag_of(a: &Answers, q: CliQuestion) -> Option<&'static str> {
        match a.answer(q) {
            Answer::Refuse(flag) => flag,
            Answer::Yes => panic!("{q:?} answered with no flag given"),
        }
    }

    #[test]
    fn with_no_flag_every_question_is_refused() {
        let a = Answers::default();
        for q in ALL {
            assert!(matches!(a.answer(q), Answer::Refuse(_)), "{q:?}");
        }
        // The questions no flag answers: said to be answered in the app.
        for q in [
            CliQuestion::KeepPassword,
            CliQuestion::TryHttp,
            CliQuestion::SaveUntested,
            CliQuestion::GoToPlace,
            CliQuestion::Other,
        ] {
            assert_eq!(flag_of(&a, q), None, "{q:?}");
        }
    }

    #[test]
    fn each_flag_answers_only_its_own_question() {
        // Each flag turned on alone answers yes to its one question and
        // to no other.
        type Switch = fn(&mut Answers);
        let switches: Vec<(CliQuestion, Switch)> = vec![
            (CliQuestion::PlainHttp { sync: false }, |a| {
                a.consents.allow_plain_http = true
            }),
            (CliQuestion::PlainHttp { sync: true }, |a| {
                a.sync.allow_plain_http_sync = true
            }),
            (CliQuestion::Home { sync: false }, |a| {
                a.consents.home_network = true
            }),
            (CliQuestion::Home { sync: true }, |a| {
                a.sync.home_network_sync = true
            }),
            (CliQuestion::PrivateLink, |a| {
                a.consents.allow_home_link = true
            }),
            (CliQuestion::PlainLink, |a| {
                a.consents.allow_plain_link = true
            }),
            (CliQuestion::SameSignIn, |a| a.same_sign_in = true),
            (CliQuestion::CheckNew, |a| a.check_new = true),
            (CliQuestion::Forget, |a| a.forget = true),
            (CliQuestion::Large, |a| a.large = true),
            (CliQuestion::UnreadableFormat, |a| a.unreadable = true),
        ];
        for (own, switch) in &switches {
            let mut a = Answers::default();
            switch(&mut a);
            for q in ALL {
                let yes = matches!(a.answer(q), Answer::Yes);
                assert_eq!(yes, q == *own, "{own:?} answering {q:?}");
            }
        }
    }

    #[test]
    fn the_sync_flags_are_named_apart_in_tw_catalog() {
        let a = Answers::default();
        assert_eq!(
            flag_of(&a, CliQuestion::PlainHttp { sync: true }),
            Some("--allow-plain-http-sync")
        );
        assert_eq!(
            flag_of(&a, CliQuestion::Home { sync: true }),
            Some("--home-network-sync")
        );
        assert_eq!(
            flag_of(&a, CliQuestion::PlainHttp { sync: false }),
            Some("--allow-plain-http")
        );
    }
}
