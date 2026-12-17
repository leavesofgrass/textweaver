//! Position sync's doors for the command line (crate::catalog_cli):
//! `tw position status`, `pull` and `push`, on the open book, through the
//! same connection, gates and decisions as "Sync my place now".
//!
//! - **status** fetches the other devices' place and says where it is:
//!   nothing moves and nothing is sent.
//! - **pull** fetches it and goes there when the decision is to ask or to
//!   go (the command is the reader's yes); a place here that is newer
//!   stays. Nothing is sent, and no kept place is sent again.
//! - **push** sends the place here, as a manual send does; nothing is
//!   fetched.
//!
//! A server that only sends refuses status and pull; one that only
//! receives refuses push, each said in words.

use super::*;
use crate::catalog_cli::{CliQuestion, PositionFacts, PositionOp};

impl App {
    /// Position sync's open question, by kind.
    pub(crate) fn position_sync_cli_question(&self) -> CliQuestion {
        match &self.position_sync.question {
            Some(Question::Offer(_)) => CliQuestion::GoToPlace,
            Some(Question::Home { .. }) => CliQuestion::Home,
            Some(Question::PlainHttp { .. }) => CliQuestion::PlainHttp,
            None => CliQuestion::Other,
        }
    }

    /// True while a request of position sync is under way.
    pub(crate) fn position_sync_cli_busy(&self) -> bool {
        !self.position_sync.jobs.is_empty()
    }

    /// The open book's server, direction and places kept to send, read
    /// without a request.
    pub(crate) fn position_sync_cli_facts(&mut self) -> PositionFacts {
        let mut facts = PositionFacts {
            server: None,
            off: false,
            direction: "",
            waiting: 0,
        };
        let Some((book, _)) = self.ps_book() else {
            return facts;
        };
        facts.waiting = self
            .ps_kept()
            .unsent
            .iter()
            .filter(|u| u.book == book)
            .count();
        match self.ps_target(&book) {
            Target::Server(id) => {
                facts.server = Some(self.catalog_server_name(&id));
                facts.direction = match self.ps_direction(&id) {
                    Some(Direction::Both) => "both",
                    Some(Direction::ReceiveOnly) => "receive-only",
                    Some(Direction::SendOnly) => "send-only",
                    _ => "",
                };
            }
            Target::Off => facts.off = true,
            Target::None => {}
        }
        facts
    }

    /// Runs `op` for the open book.
    pub(crate) fn position_sync_cli(&mut self, op: PositionOp) -> Vec<Effect> {
        self.position_sync.cli = Some(op);
        let Some((book, path)) = self.ps_book() else {
            let m = self.msg("common-no-document");
            self.tell(&m);
            return vec![Effect::Redraw];
        };
        let id = match self.ps_target(&book) {
            Target::Server(id) => id,
            Target::Off => {
                let m = self.msg("position-sync-off");
                self.tell(&m);
                return vec![Effect::Redraw];
            }
            Target::None => {
                let m = self.msg("position-sync-no-server");
                self.tell(&m);
                return vec![Effect::Redraw];
            }
        };
        if op == PositionOp::Push {
            return self.ps_send_here(&id, &book, true);
        }
        let conn = match self.ps_connect(&id, true) {
            Ok(c) => c,
            Err(e) => return e,
        };
        if !conn.direction.receives() {
            let name = self.catalog_server_name(&id);
            let m = self.msg_args("position-sync-send-only", &args!["server" => name]);
            self.tell(&m);
            return vec![Effect::Redraw];
        }
        self.ps_spawn(&id, &book, path, conn, Op::Fetch, true, true);
        vec![Effect::Redraw]
    }

    /// Another device's place came, to go to or ask about: pull goes
    /// there; status says where it is.
    pub(super) fn position_sync_cli_offer(&mut self, o: &Offer) -> Vec<Effect> {
        if self.position_sync.cli == Some(PositionOp::Pull) {
            return self.ps_go(o);
        }
        let server = self.catalog_server_name(&o.server);
        let device = self.ps_device_said(&o.device);
        let m = match &o.label {
            Label::Chapter(n) => self.msg_args(
                "position-sync-status-chapter",
                &args!["server" => server, "chapter" => *n, "device" => device],
            ),
            Label::Page(page) => self.msg_args(
                "position-sync-status-page",
                &args!["server" => server, "page" => page.as_str(), "device" => device],
            ),
            Label::Percent(p) => self.msg_args(
                "position-sync-status-percent",
                &args!["server" => server, "percent" => *p, "device" => device],
            ),
        };
        self.tell(&m);
        vec![Effect::Redraw]
    }

    /// Nothing moves for the command line: the place here is the same, or
    /// newer, or came from this computer. Nothing is sent.
    pub(super) fn position_sync_cli_stay(&mut self, job: &Job) -> Vec<Effect> {
        let name = self.catalog_server_name(&job.server);
        let m = self.msg_args("position-sync-stays", &args!["server" => name]);
        self.tell(&m);
        vec![Effect::Redraw]
    }
}
