//! Browsing's doors for the command line (crate::catalog_cli).

use super::*;
use crate::catalog_cli::{CliAction, CliQuestion, CliRow};

impl App {
    /// The open question of browsing, by kind.
    pub(crate) fn catalog_browse_cli_question(&self) -> Option<CliQuestion> {
        self.catalog_browse.question.as_ref().map(|q| match q {
            Question::Home(..) => CliQuestion::Home { sync: false },
            Question::PrivateLink(..) => CliQuestion::PrivateLink,
            Question::PlainHttp(..) => CliQuestion::PlainHttp { sync: false },
            Question::PlainLink(..) => CliQuestion::PlainLink,
        })
    }

    /// A refused question: dropped unanswered, the request under way
    /// stopped, and Search all's servers not yet asked never asked.
    pub(crate) fn catalog_browse_cli_halt(&mut self) {
        self.catalog_browse.question = None;
        if let Some(job) = self.catalog_browse.job.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
        if let Some(s) = self.catalog_browse.search_all.as_mut() {
            s.queue.clear();
        }
    }

    /// Opens server `id` as Enter on its row does, at its first page:
    /// a place saved by the reader is neither restored nor written over.
    pub(crate) fn catalog_browse_cli_open(&mut self, id: &str) -> Vec<Effect> {
        if self.catalog_address_accepted(id) && self.catalog_server_open(id).is_ok() {
            let s = self.catalog_browse.servers.get_mut(id).expect("opened");
            s.can_save = false;
            if s.levels.is_empty() {
                s.levels.push(Level::unloaded(s.root.clone()));
            }
        }
        self.catalog_open_server(id, false)
    }

    /// The rows shown now, by kind.
    pub(crate) fn catalog_browse_cli_rows(&self) -> Vec<CliRow> {
        let level = self.catalog_browse.level();
        self.catalog_browse
            .rows
            .iter()
            .map(|r| match r {
                Row::Server(_) => CliRow::Server,
                Row::AddServer => CliRow::AddServer,
                Row::AddKnown => CliRow::AddKnown,
                Row::SearchAll => CliRow::SearchAll,
                Row::Search => CliRow::Search,
                Row::SortFilter => CliRow::SortFilter,
                Row::Entry(i) => match level.and_then(|l| l.entries.get(*i)).map(Entry::kind) {
                    Some(EntryKind::Book) => CliRow::Book,
                    _ => CliRow::Level,
                },
                Row::More => CliRow::More,
                Row::Action(a) => CliRow::Action(match a {
                    BookAction::DownloadRead => CliAction::DownloadRead,
                    BookAction::DownloadLater => CliAction::DownloadLater,
                    BookAction::OtherFormats => CliAction::OtherFormats,
                    BookAction::Details => CliAction::Details,
                    BookAction::WebPage => CliAction::WebPage,
                    BookAction::DownloadSample => CliAction::DownloadSample,
                    BookAction::DownloadNewer => CliAction::DownloadNewer,
                }),
                Row::Format(_) => CliRow::Format,
                Row::Fact => CliRow::Fact,
                Row::Facet(..) => CliRow::Facet,
                Row::Found(_) => CliRow::Found,
                Row::Skipped => CliRow::Skipped,
                Row::NewSince => CliRow::NewSince,
            })
            .collect()
    }

    /// The book whose actions are shown, with its server's id.
    pub(crate) fn catalog_browse_cli_chosen(&self) -> Option<(String, Entry)> {
        if !matches!(
            self.catalog_browse.view,
            View::Actions | View::Formats | View::Details
        ) {
            return None;
        }
        self.catalog_browse
            .chosen
            .as_ref()
            .map(|c| (c.server.clone(), (*c.entry).clone()))
    }
}
