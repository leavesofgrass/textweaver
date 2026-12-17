//! The saved servers' doors for the command line (crate::catalog_cli).

use super::form::{Field, Origin};
use super::*;
use crate::catalog_cli::{CliNewServer, CliQuestion};

impl App {
    /// The open question of the saved servers, by kind.
    pub(crate) fn catalog_servers_cli_question(&self) -> Option<CliQuestion> {
        self.catalog_servers.question.as_ref().map(|q| match q {
            Question::Forget(_) => CliQuestion::Forget,
            Question::Keep { .. } => CliQuestion::KeepPassword,
            Question::Save(s) => s.cli_question(),
        })
    }

    /// `tw catalog add`: the form for a new server, filled in, then Enter
    /// in the form: every field checked, the server tested, then saved,
    /// with the form's own questions on the way.
    pub(crate) fn catalog_servers_cli_add(&mut self, f: &CliNewServer<'_>) -> Vec<Effect> {
        let _ = self.catalog_open_form(CatalogServer::default(), Origin::New, None);
        // The switch's word, as the reader would choose it in the form.
        let check_new = f.check_new.then(|| self.msg("catalog-form-on"));
        let Some(form) = self.catalog_servers.form.as_mut() else {
            return vec![Effect::Redraw];
        };
        form.fill(Field::Name, f.name);
        form.fill(Field::Catalog, f.catalog);
        form.fill(Field::User, f.user);
        form.fill(Field::Password, f.password.expose());
        form.fill(Field::Sync, f.sync);
        if let Some(on) = check_new {
            form.fill(Field::CheckNew, &on);
        }
        let text = form.focused_text();
        self.answer_catalog_form(&text)
    }

    /// True when `text`, for the form's catalog field (or its sync field
    /// when `sync`), reads as an http or https address written with its
    /// scheme, by the form's own reader.
    pub(crate) fn catalog_servers_cli_reads(&self, text: &str, sync: bool) -> bool {
        match super::typed::read_typed(text, sync) {
            // Written with its scheme: a word alone is not taken for a
            // host, so a password out of order is never read as one.
            Ok(Some(t)) => !t.guessed_scheme,
            // An address the form refuses for its key: the form says why.
            Err(super::typed::TypedProblem::KeyUnsafe) => true,
            _ => false,
        }
    }

    /// True when `text`, typed into the form's catalog field (or its sync
    /// field when `sync`), holds a secret: a key the form would keep in
    /// the password store, a key it refuses for where it stands, or a
    /// password written into the address.
    pub(crate) fn catalog_servers_cli_holds_key(&self, text: &str, sync: bool) -> bool {
        match super::typed::read_typed(text, sync) {
            Ok(Some(t)) => t.secret || t.password.is_some(),
            Err(super::typed::TypedProblem::KeyUnsafe) => true,
            _ => false,
        }
    }

    /// A refused question: dropped unanswered, the form closed unsaved,
    /// and the form's test stopped.
    pub(crate) fn catalog_servers_cli_halt(&mut self) {
        self.catalog_servers.question = None;
        self.catalog_servers.form = None;
        let _ = self.catalog_stop_test();
        self.catalog_servers.saving = None;
    }

    /// `tw catalog forget`: "Forget this server? y or n", as the app asks.
    pub(crate) fn catalog_servers_cli_forget(&mut self, id: &str) -> Vec<Effect> {
        self.catalog_picked(PickFor::Forget, id)
    }
}
