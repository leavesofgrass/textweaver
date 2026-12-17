//! The saved servers' doors for the command line (crate::catalog_cli).

use super::form::{Field, Origin};
use super::*;
use crate::catalog_cli::CliQuestion;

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
    pub(crate) fn catalog_servers_cli_add(
        &mut self,
        name: &str,
        catalog: &str,
        user: &str,
        password: &str,
        sync: &str,
    ) -> Vec<Effect> {
        let _ = self.catalog_open_form(CatalogServer::default(), Origin::New, None);
        let Some(form) = self.catalog_servers.form.as_mut() else {
            return vec![Effect::Redraw];
        };
        form.fill(Field::Name, name);
        form.fill(Field::Catalog, catalog);
        form.fill(Field::User, user);
        form.fill(Field::Password, password);
        form.fill(Field::Sync, sync);
        let text = form.focused_text();
        self.answer_catalog_form(&text)
    }

    /// `tw catalog forget`: "Forget this server? y or n", as the app asks.
    pub(crate) fn catalog_servers_cli_forget(&mut self, id: &str) -> Vec<Effect> {
        self.catalog_picked(PickFor::Forget, id)
    }
}
