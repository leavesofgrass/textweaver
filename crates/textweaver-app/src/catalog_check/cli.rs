//! The check's doors for the command line (crate::catalog_cli).

use super::*;

impl App {
    /// A run of the command line: the round two minutes after the start
    /// never comes, so nothing is checked that the reader did not ask for.
    pub(crate) fn catalog_check_cli_no_round(&mut self) {
        self.catalog_check.round_queued = true;
    }

    /// A refused question: the check under way stopped, and the servers
    /// still waiting never asked.
    pub(crate) fn catalog_check_cli_halt(&mut self) {
        self.catalog_check.queue.clear();
        if let Some(job) = self.catalog_check.job.take() {
            job.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// True while a check runs or waits for its turn.
    pub(crate) fn catalog_check_cli_busy(&self) -> bool {
        self.catalog_check.job.is_some() || !self.catalog_check.queue.is_empty()
    }

    /// "Check for new books now" for the servers `ids` with a catalog, at
    /// the reader's press, as [`App::catalog_check_now_command`] does for
    /// every one.
    pub(crate) fn catalog_check_cli_start(&mut self, ids: Vec<String>) -> Vec<Effect> {
        let ids: Vec<String> = ids
            .into_iter()
            .filter(|id| self.catalog_server(id).is_some_and(|s| s.has_catalog()))
            .collect();
        if ids.is_empty() {
            let m = self.msg("catalog-no-server");
            self.tell(&m);
            return vec![Effect::Redraw];
        }
        let c = &mut self.catalog_check;
        c.queue.retain(|(id, _)| !ids.contains(id));
        c.queue.extend(ids.iter().map(|id| (id.clone(), true)));
        c.summary = Some(Summary::default());
        let m = self.msg_args("catalog-check-now-started", &args!["count" => ids.len()]);
        self.note(&m);
        self.catalog_check_next();
        vec![Effect::Redraw]
    }
}
