//! Downloads' doors for the command line (crate::catalog_cli).

use std::fs::OpenOptions;

use super::*;
use crate::catalog_cli::{CliDownload, CliQuestion, CliStart};

impl App {
    /// The open question of downloads, by kind.
    pub(crate) fn catalog_download_cli_question(&self) -> Option<CliQuestion> {
        self.catalog_downloads
            .question
            .as_ref()
            .map(|(ask, _, _)| match ask {
                Ask::Large(_) => CliQuestion::Large,
                Ask::SaveOnly(_) => CliQuestion::UnreadableFormat,
                Ask::Pending(_, Pending::PlainLink) => CliQuestion::PlainLink,
                Ask::Pending(_, Pending::PrivateLink(_)) => CliQuestion::PrivateLink,
                Ask::Pending(_, Pending::Home(_)) => CliQuestion::Home { sync: false },
                Ask::Pending(_, Pending::PlainHttp) => CliQuestion::PlainHttp { sync: false },
                Ask::Pending(_, Pending::Password) | Ask::Cancel(_) | Ask::Quit => {
                    CliQuestion::Other
                }
            })
    }

    /// A refused question, or the command line's time limit: the question
    /// dropped unanswered, every download under way stopped as Stop in
    /// Downloads stops it (its partial file goes once its thread ends),
    /// and every one waiting stopped before it starts.
    pub(crate) fn catalog_download_cli_halt(&mut self) {
        self.catalog_downloads.question = None;
        let mut stopping = Vec::new();
        let mut changed = false;
        for item in &mut self.catalog_downloads.items {
            match item.state {
                State::Running(_) => {
                    let state = std::mem::replace(&mut item.state, State::Stopped);
                    stopping.push((state, item.book.clone(), item.partial_at.clone()));
                }
                State::Waiting => item.state = State::Stopped,
                _ => continue,
            }
            changed = true;
        }
        if !changed {
            return;
        }
        for (state, book, at) in stopping {
            let at = at.or_else(|| self.catalog_download_folder(&book.server));
            self.catalog_download_let_go(state, &book, at, true);
        }
        self.catalog_downloads_save();
    }

    /// True while a stopped download's thread is still ending.
    pub(crate) fn catalog_download_cli_ending(&self) -> bool {
        !self.catalog_downloads.ending.is_empty()
    }

    /// The bytes the downloads under way have kept so far.
    pub(crate) fn catalog_download_cli_progress(&self) -> u64 {
        self.catalog_downloads
            .items
            .iter()
            .map(|i| match &i.state {
                State::Running(run) => run.kept,
                _ => 0,
            })
            .sum()
    }

    /// True while a download runs or waits for its turn.
    pub(crate) fn catalog_download_cli_busy(&self) -> bool {
        self.catalog_downloads
            .items
            .iter()
            .any(|i| matches!(i.state, State::Waiting | State::Running(_)))
    }

    /// Downloads `entry` of server `server` as "Download and read" does,
    /// in the format named `format` when given, and leaves it closed: no
    /// list waits for it, so it never opens. `Err` is why not, in words. A
    /// book already downloaded is not fetched again: its file is given.
    pub(crate) fn catalog_download_cli_start(
        &mut self,
        server: &str,
        entry: &Entry,
        format: Option<&str>,
    ) -> Result<CliStart, String> {
        let link = match format {
            None => None,
            Some(f) => {
                let f = f.trim().to_lowercase();
                let found = entry
                    .downloads()
                    .iter()
                    .position(|l| l.format().is_some_and(|x| format_key(&x) == f));
                match found {
                    Some(i) => Some(i),
                    None => {
                        let title = isolate(&clean_text(&entry.title, TITLE_MAX));
                        return Err(self.msg_args(
                            "catalog-download-no-such-format",
                            &args!["title" => title, "format" => f],
                        ));
                    }
                }
            }
        };
        // Already here: its file, not a second copy.
        if let Some(folder) = self.catalog_download_folder(server) {
            let r = self.catalog_download_record(&folder);
            if matches!(
                r.known(&folder, server, &entry.id, entry.updated.as_deref()),
                Known::Here
            ) && let Some((name, _)) = r.find(&folder, server, &entry.id)
            {
                return Ok(CliStart::Here(folder.join(name)));
            }
        }
        let before = self.catalog_downloads.next;
        let effects = self.catalog_download_chosen(server, entry, link, false, true);
        // Nothing waits for it on screen: done, it says "Ready" and stays
        // closed.
        self.list = None;
        self.list_model = None;
        if effects.is_some() && self.catalog_downloads.question.is_some() {
            return Ok(CliStart::Asked);
        }
        if self.catalog_downloads.next > before {
            return Ok(CliStart::Queued(self.catalog_downloads.next));
        }
        Err(self.cli_last_said())
    }

    /// The number the newest download took; 0 for none.
    pub(crate) fn catalog_download_cli_newest(&self) -> u64 {
        self.catalog_downloads.next
    }

    /// Where download `id` stands.
    pub(crate) fn catalog_download_cli_state(&self, id: u64) -> Option<CliDownload> {
        let item = self.item(id)?;
        Some(match &item.state {
            State::Waiting | State::Held | State::Running(_) => CliDownload::Running,
            State::Asking(Pending::Password) => CliDownload::NeedsPassword,
            State::Asking(_) => CliDownload::Waits,
            State::Done(p) | State::Saved(p) => CliDownload::Done(p.clone()),
            State::Failed(m) => CliDownload::Failed(m.clone()),
            State::Stale => CliDownload::ServerChanged,
            State::Stopped => CliDownload::Stopped,
        })
    }

    /// The question or password prompt download `id` waits for, opened as
    /// Enter on its row opens it.
    pub(crate) fn catalog_download_cli_ask(&mut self, id: u64) -> Vec<Effect> {
        let pending = match self.item(id).map(|i| &i.state) {
            Some(State::Asking(p)) => p.clone(),
            _ => return vec![Effect::Redraw],
        };
        self.catalog_download_ask_pending(id, pending)
    }

    /// Copies the downloaded book at `from` into `folder`, under its own
    /// name, numbered when taken (the same names a download takes), never
    /// over a file. Only a book in a saved server's folder is copied.
    pub(crate) fn catalog_download_cli_copy(
        &self,
        from: &Path,
        folder: &Path,
    ) -> Result<PathBuf, String> {
        let refused = || self.msg("catalog-download-copy-failed");
        let file = from
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(refused)?;
        if !name::is_plain(file) || self.catalog_trusted_book(from).is_none() {
            return Err(refused());
        }
        let dir = std::fs::canonicalize(folder).map_err(|_| refused())?;
        if !dir.is_dir() {
            return Err(refused());
        }
        let (stem, ext) = match file.rsplit_once('.') {
            Some((s, e)) => (s, e),
            None => (file, ""),
        };
        for candidate in name::candidates(&dir, stem, ext) {
            let Some(n) = candidate.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !name::is_plain(n) {
                continue;
            }
            let target = dir.join(n);
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
            {
                Ok(held) => {
                    drop(held);
                    return match std::fs::copy(from, &target) {
                        Ok(_) => Ok(target),
                        Err(_) => {
                            fetch::remove_own(&target);
                            Err(refused())
                        }
                    };
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => return Err(refused()),
            }
        }
        Err(refused())
    }
}
