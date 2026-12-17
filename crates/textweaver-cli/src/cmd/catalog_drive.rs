//! What `tw catalog` and `tw position` share: the app run without a
//! window or a voice, the questions it asks answered only by the flags
//! the reader gave, and the password asked once.
//!
//! The command line keeps no rule of its own. Every request is the app's
//! own (`textweaver_app::catalog_cli`): its saved servers, consents,
//! gates, downloads and position sync. Where the app would ask "y or n",
//! [`Driver::settle`] answers yes only when the flag for exactly that
//! question was given, and otherwise answers no and fails with the
//! question and the flag that answers it.

use std::io::{BufRead as _, IsTerminal as _, Write as _};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Result;
use textweaver_app::a11y::{Announcer, Priority};
use textweaver_app::catalog_cli::CliQuestion;
use textweaver_app::{App, Command, Confirm, Effect, PromptPurpose};

use crate::cmd::Plain;

/// How long one step may wait for the servers: then it stops in words.
const STEP_LIMIT: Duration = Duration::from_secs(180);

/// The yes the reader gave on the command line, one flag a question.
#[derive(clap::Args, Debug, Clone, Default)]
pub struct Consents {
    /// Yes to signing in to, or sending a key to, this server over plain
    /// http, with no encryption. Recorded for this server's address.
    #[arg(long)]
    pub allow_plain_http: bool,
    /// Yes to "Is this server on your own network?" for this server's
    /// address. Recorded for this server's address.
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

/// Every flag that can answer a question, gathered.
#[derive(Debug, Clone, Default)]
pub(crate) struct Answers {
    pub consents: Consents,
    /// `--same-sign-in` (tw catalog add).
    pub same_sign_in: bool,
    /// `--keep-password` (tw catalog add).
    pub keep_password: bool,
    /// `--check-new` (tw catalog add).
    pub check_new: bool,
    /// `--allow-large` (tw catalog get and new).
    pub large: bool,
    /// `--save-unreadable` (tw catalog get and new).
    pub unreadable: bool,
    /// `--yes` (tw catalog forget).
    pub forget: bool,
}

impl Answers {
    /// Yes, no, or a refusal naming the flag that would answer yes.
    fn answer(&self, q: CliQuestion) -> Answer {
        let c = &self.consents;
        let given = |on: bool, flag: &'static str| {
            if on {
                Answer::Yes
            } else {
                Answer::Refuse(Some(flag))
            }
        };
        match q {
            CliQuestion::PlainHttp => given(c.allow_plain_http, "--allow-plain-http"),
            CliQuestion::Home => given(c.home_network, "--home-network"),
            CliQuestion::PrivateLink => given(c.allow_home_link, "--allow-home-link"),
            CliQuestion::PlainLink => given(c.allow_plain_link, "--allow-plain-link"),
            CliQuestion::SameSignIn => given(self.same_sign_in, "--same-sign-in"),
            CliQuestion::KeepPassword => given(self.keep_password, "--keep-password"),
            CliQuestion::Large => given(self.large, "--allow-large"),
            CliQuestion::UnreadableFormat => given(self.unreadable, "--save-unreadable"),
            CliQuestion::Forget => given(self.forget, "--yes"),
            // The quiet check is the reader's own choice: no is an answer.
            CliQuestion::CheckNew if self.check_new => Answer::Yes,
            CliQuestion::CheckNew => Answer::No,
            CliQuestion::TryHttp
            | CliQuestion::SaveUntested
            | CliQuestion::GoToPlace
            | CliQuestion::Other => Answer::Refuse(None),
        }
    }
}

enum Answer {
    Yes,
    No,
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
    /// `--password-stdin`: one line of standard input.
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
    password: Option<String>,
    /// How many times the server asked for a password in this run.
    password_asks: u8,
    /// What a search prompt is answered with.
    pub search_words: Option<String>,
    /// The list shown last: its title and rows.
    pub list: Option<(String, Vec<String>)>,
    /// The first question answered no, and the flag that answers yes.
    refused: Option<(String, Option<&'static str>)>,
    /// A prompt the command line cannot answer.
    stuck: Option<String>,
    /// Errors said, in order.
    pub errors: Vec<String>,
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
            refused: None,
            stuck: None,
            errors: Vec::new(),
            #[cfg(test)]
            test_password: None,
        }
    }

    /// The announcements since the last call, oldest first.
    pub(crate) fn take_said(&mut self) -> Vec<String> {
        self.said
            .0
            .lock()
            .map(|mut s| s.drain(..).map(|(t, _)| t).collect())
            .unwrap_or_default()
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

    /// Takes in the effects of one step.
    pub(crate) fn take(&mut self, effects: Vec<Effect>) -> Result<()> {
        for effect in effects {
            match effect {
                Effect::ShowList { title, items } => self.list = Some((title, items)),
                Effect::Prompt { purpose, .. } => {
                    let effects = self.prompt(purpose)?;
                    self.take(effects)?;
                }
                _ => {}
            }
        }
        if self.app.status_is_error() {
            let text = self.app.status_text().to_owned();
            if self.errors.last() != Some(&text) {
                self.errors.push(text);
            }
        }
        Ok(())
    }

    /// Dispatches `cmd` and takes in what it did.
    pub(crate) fn dispatch(&mut self, cmd: Command) -> Result<()> {
        let effects = self.app.dispatch(cmd);
        self.take(effects)
    }

    /// Answers a prompt the app opened: the password, or the search's
    /// words; any other prompt is closed and the run stops in words.
    fn prompt(&mut self, purpose: PromptPurpose) -> Result<Vec<Effect>> {
        match purpose {
            PromptPurpose::CatalogPassword => {
                self.password_asks += 1;
                if self.password_asks > 1 {
                    self.stuck = Some(
                        "The server asked for the password again: it was refused. Nothing more was sent."
                            .into(),
                    );
                    return Ok(self.app.dispatch(Command::Cancel));
                }
                let password = self.password()?;
                Ok(self.app.dispatch(Command::Answer(password)))
            }
            PromptPurpose::CatalogSearch | PromptPurpose::CatalogSearchAll => {
                match self.search_words.take() {
                    Some(words) => Ok(self.app.dispatch(Command::Answer(words))),
                    None => {
                        self.stuck = Some("No words to search for.".into());
                        Ok(self.app.dispatch(Command::Cancel))
                    }
                }
            }
            _ => {
                // The form opened again on a field to correct: what was
                // said says why.
                let why = self
                    .last_assertive()
                    .or_else(|| self.errors.last().cloned())
                    .unwrap_or_else(|| "The server's details were not accepted.".into());
                self.stuck = Some(why);
                Ok(self.app.dispatch(Command::Cancel))
            }
        }
    }

    /// The password: read once, from standard input or the terminal.
    fn password(&mut self) -> Result<String> {
        #[cfg(test)]
        if let Some(p) = self.test_password.clone() {
            return Ok(p);
        }
        if let Some(p) = self.password.take() {
            return Ok(p);
        }
        read_password(self.password_from)
    }

    /// The password for the server form (`tw catalog add`), read now: the
    /// form takes it with the user name.
    pub(crate) fn password_for_form(&mut self) -> Result<String> {
        self.password()
    }

    /// Sets the password given before the run (`--password-stdin`).
    pub(crate) fn give_password(&mut self, password: String) {
        self.password = Some(password);
    }

    /// Runs the app until nothing is under way and no question is open:
    /// each question answered by its flag, each prompt by what was given.
    pub(crate) fn settle(&mut self) -> Result<()> {
        let end = Instant::now() + STEP_LIMIT;
        loop {
            if self.stuck.is_some() {
                break;
            }
            if let Some(q) = self.app.cli_question() {
                let text = self.last_assertive().unwrap_or_default();
                let answer = self.answers.answer(q);
                let confirm = match answer {
                    Answer::Yes => Confirm::Yes,
                    Answer::No | Answer::Refuse(_) => Confirm::No,
                };
                if let Answer::Refuse(flag) = answer
                    && self.refused.is_none()
                {
                    self.refused = Some((text, flag));
                }
                self.dispatch(Command::Confirm(confirm))?;
                if self.app.cli_question() == Some(q) {
                    // Still open: an answer it did not take ends the run.
                    self.dispatch(Command::Cancel)?;
                }
                continue;
            }
            if !self.app.cli_busy() {
                break;
            }
            if Instant::now() > end {
                return Err(Plain(
                    "Stopped: the server did not answer in time. Try again later.".into(),
                )
                .into());
            }
            std::thread::sleep(Duration::from_millis(15));
            let effects = self.app.cli_tick();
            self.take(effects)?;
        }
        // The first question answered no is the cause of what followed:
        // it is said first.
        let stuck = self.stuck.take();
        if let Some((text, flag)) = self.refused.take() {
            return Err(Plain(refusal(&text, flag)).into());
        }
        if let Some(why) = stuck {
            return Err(Plain(why).into());
        }
        Ok(())
    }

    /// Fails with the last error said, if any.
    pub(crate) fn fail_on_error(&self) -> Result<()> {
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

/// The line for a question answered no: the question, then how to say
/// yes.
fn refusal(question: &str, flag: Option<&str>) -> String {
    let q = question
        .trim()
        .trim_end_matches("y or n")
        .trim_end()
        .trim_end_matches('?')
        .trim();
    let q = if q.is_empty() {
        "The app asked a question"
    } else {
        q
    };
    match flag {
        Some(flag) => format!("Not done: asked \"{q}?\". Add {flag} to answer yes."),
        None => format!("Not done: asked \"{q}?\". Answer it in textweaver's catalogs."),
    }
}

/// Reads the password: one line of standard input with
/// `--password-stdin`, else asked on the terminal without echo. With no
/// terminal, fails in words: a password is never waited for unseen.
pub(crate) fn read_password(from: PasswordFrom) -> Result<String> {
    if from == PasswordFrom::Stdin {
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        return Ok(line.trim_end_matches(['\r', '\n']).to_owned());
    }
    if !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
        return Err(Plain(
            "No password: the server asks for one. Give it with --password-stdin, or run this in a terminal to be asked."
                .into(),
        )
        .into());
    }
    ask_hidden("Password, not shown as you type: ")
}

/// Asks on the terminal with the keys typed not shown or spoken:
/// Backspace takes one back, Enter ends, Escape or Ctrl+C cancels.
fn ask_hidden(prompt: &str) -> Result<String> {
    use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use ratatui::crossterm::terminal;
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();
    terminal::enable_raw_mode()?;
    let mut text = String::new();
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
                text.pop();
            }
            KeyCode::Char(c) => text.push(c),
            _ => {}
        }
    };
    let _ = terminal::disable_raw_mode();
    eprintln!();
    outcome.map(|()| text)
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
    }

    #[test]
    fn each_flag_answers_only_its_own_question() {
        let mut a = Answers::default();
        a.consents.allow_plain_http = true;
        assert!(matches!(a.answer(CliQuestion::PlainHttp), Answer::Yes));
        for q in [
            CliQuestion::Home,
            CliQuestion::PrivateLink,
            CliQuestion::PlainLink,
            CliQuestion::SameSignIn,
            CliQuestion::KeepPassword,
            CliQuestion::Large,
            CliQuestion::UnreadableFormat,
            CliQuestion::Forget,
            CliQuestion::TryHttp,
            CliQuestion::SaveUntested,
            CliQuestion::GoToPlace,
            CliQuestion::Other,
        ] {
            assert!(matches!(a.answer(q), Answer::Refuse(_)), "{q:?}");
        }
        assert!(matches!(a.answer(CliQuestion::CheckNew), Answer::No));
    }
}
