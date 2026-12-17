//! Position sync's doors for the command line (crate::catalog_cli):
//! `tw position status`, `pull` and `push`, on the open book, and the sync
//! sign-in check of `tw catalog check`, through the same connection,
//! gates and decisions as "Sync my place now".
//!
//! - **status** fetches the other devices' place and says where it is,
//!   then what pull would do: nothing moves and nothing is sent.
//! - **pull** fetches it and goes there when the decision is to ask or to
//!   go (the command is the reader's yes); a place here that is newer
//!   stays. Nothing is sent, and no kept place is sent again.
//! - **push** fetches first, as the apps do, then sends the place here,
//!   unless the server holds another device's place further on: then it
//!   sends nothing and says so, and only `over_further` sends it anyway.
//!
//! Sync off, no server, a server that only sends (for status and pull) or
//! only receives (for push) are said as errors: nothing was done.

use std::cmp::Ordering as Order;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, atomic::AtomicBool};

use textweaver_catalog::kosync::{self, Checked, Route};

use super::*;
use crate::catalog_cli::{CliQuestion, CliSyncCheck, PositionFacts, PositionOp};
use crate::catalog_http::{Address, Kind, Request, Secret};

/// The command line's run of position sync.
#[derive(Debug, Default)]
pub(crate) struct CliRun {
    /// Push may go over another device's place further on.
    over_further: bool,
    /// The last push was held back by a place further on.
    held: bool,
    /// The server whose sync sign-in `tw catalog check` checks.
    check_id: Option<String>,
    /// That check's request, under way.
    check: Option<SyncCheck>,
    /// How it ended.
    checked: Option<CliSyncCheck>,
}

/// The sync sign-in check's request.
#[derive(Debug)]
struct SyncCheck {
    server: String,
    epoch: u64,
    client: Arc<Client>,
    rx: Receiver<Result<Checked, Failure>>,
    cancel: Cancel,
}

impl App {
    /// Position sync's open question, by kind.
    pub(crate) fn position_sync_cli_question(&self) -> CliQuestion {
        match &self.position_sync.question {
            Some(Question::Offer(_)) => CliQuestion::GoToPlace,
            Some(Question::Home { .. }) => CliQuestion::Home { sync: true },
            Some(Question::PlainHttp { .. }) => CliQuestion::PlainHttp { sync: true },
            None => CliQuestion::Other,
        }
    }

    /// True while a request of position sync is under way.
    pub(crate) fn position_sync_cli_busy(&self) -> bool {
        !self.position_sync.jobs.is_empty() || self.position_sync.cli_run.check.is_some()
    }

    /// A refused question: dropped unanswered, every request stopped, and
    /// nothing run again after an answer.
    pub(crate) fn position_sync_cli_halt(&mut self) {
        let ps = &mut self.position_sync;
        for job in ps.jobs.drain(..) {
            job.cancel.store(true, Ordering::SeqCst);
        }
        if let Some(check) = ps.cli_run.check.take() {
            check.cancel.store(true, Ordering::SeqCst);
        }
        ps.due.clear();
        ps.waiting = None;
        ps.question = None;
        ps.cli = None;
        ps.cli_run.check_id = None;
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

    /// `tw position`: runs `op` for the open book, from the start.
    pub(crate) fn position_sync_cli_start(
        &mut self,
        op: PositionOp,
        over_further: bool,
    ) -> Vec<Effect> {
        self.position_sync.cli_run = CliRun {
            over_further,
            ..CliRun::default()
        };
        self.position_sync_cli(op)
    }

    /// The command line's request again, after a password typed or a
    /// consent given.
    pub(super) fn position_sync_cli_again(&mut self) -> Vec<Effect> {
        if let Some(id) = self.position_sync.cli_run.check_id.clone() {
            return self.position_sync_cli_check(&id);
        }
        match self.position_sync.cli {
            Some(op) => self.position_sync_cli(op),
            None => vec![Effect::Redraw],
        }
    }

    /// Runs `op` for the open book.
    fn position_sync_cli(&mut self, op: PositionOp) -> Vec<Effect> {
        self.position_sync.cli = Some(op);
        let Some((book, path)) = self.ps_book() else {
            let m = self.msg("common-no-document");
            self.error(&m);
            return vec![Effect::Redraw];
        };
        let id = match self.ps_target(&book) {
            Target::Server(id) => id,
            Target::Off => {
                let m = self.msg("position-sync-off");
                self.error(&m);
                return vec![Effect::Redraw];
            }
            Target::None => {
                // Why, as the book's download record says: a sample is
                // never synced, and a record not trusted or not readable
                // syncs with nothing until the reader chooses by hand.
                let m = match self.ps_record(&book) {
                    BookRecord::Trusted(b) if b.sample => self.msg("position-sync-book-sample"),
                    BookRecord::Untrusted { sample: true, .. } => {
                        self.msg("position-sync-book-sample")
                    }
                    BookRecord::Untrusted { .. } => self.msg("position-sync-record-untrusted"),
                    _ => self.msg("position-sync-no-server"),
                };
                self.error(&m);
                return vec![Effect::Redraw];
            }
        };
        let name = self.catalog_server_name(&id);
        let refused = match op {
            PositionOp::Push if !self.ps_may_send(&book, &id) => Some("position-sync-receive-only"),
            PositionOp::Status | PositionOp::Pull if !self.ps_may_receive(&book, &id) => {
                Some("position-sync-send-only")
            }
            _ => None,
        };
        if let Some(m_id) = refused {
            let m = self.msg_args(m_id, &args!["server" => name]);
            self.error(&m);
            return vec![Effect::Redraw];
        }
        let conn = match self.ps_connect(&id, true) {
            Ok(c) => c,
            Err(e) => return e,
        };
        if op == PositionOp::Push && !conn.direction.receives() {
            // Set to send only: nothing is fetched from it, as in the
            // apps, and the command says so.
            let m = self.msg("position-sync-push-no-fetch");
            self.tell(&m);
            return self.ps_send_here(&id, &book, true);
        }
        self.ps_spawn(&id, &book, path, conn, Op::Fetch, true, true);
        vec![Effect::Redraw]
    }

    /// Another device's place came for the command line: status says
    /// where it is and what pull would do; pull goes there when the
    /// decision is to ask or to go; push sends the place here unless the
    /// server's place is another device's, further on.
    pub(super) fn position_sync_cli_place(&mut self, job: &Job, p: &PlaceReceived) -> Vec<Effect> {
        let op = self.position_sync.cli.unwrap_or(PositionOp::Status);
        let Some(server) = self.catalog_server(&job.server).cloned() else {
            return vec![Effect::Redraw];
        };
        let Some(s) = self.session.as_ref() else {
            return vec![Effect::Redraw];
        };
        let shape = Shape::of(&s.doc);
        let moved_at = s.saved.ts;
        let at = self.reading_position().unwrap_or(s.cursor);
        let here = shape.here(at);
        let landing = shape.land(&p.progress, p.fraction);
        let (Some(spot), Some((target, label))) =
            (landing.spot(shape.book()), shape.target(landing))
        else {
            let device = self.ps_device_said(&p.device);
            // No place in this book: it cannot be weighed, so push holds
            // back as for a place further on, unless told to go over it.
            if op == PositionOp::Push {
                if self.position_sync.cli_run.over_further {
                    return self.ps_send_here(&job.server, &job.book, true);
                }
                self.position_sync.cli_run.held = true;
                let name = self.catalog_server_name(&job.server);
                let m = self.msg_args(
                    "position-sync-push-unweighed",
                    &args!["server" => name, "device" => device],
                );
                self.error(&m);
                return vec![Effect::Redraw];
            }
            let m = self.msg_args("position-sync-not-found", &args!["device" => device]);
            self.tell(&m);
            return vec![Effect::Redraw];
        };
        let own = self.settings.catalogs.device_id.clone();
        let theirs = !p.device_id.is_empty() && p.device_id != own;
        let name = self.catalog_server_name(&job.server);
        let line = self.position_sync_cli_place_line(&name, &p.device, &label);
        if op == PositionOp::Push {
            let further = theirs && spot.order(&here.spot) == Order::Greater;
            if further && !self.position_sync.cli_run.over_further {
                self.position_sync.cli_run.held = true;
                self.tell(&line);
                let m = self.msg_args("position-sync-push-further", &args!["server" => name]);
                self.error(&m);
                return vec![Effect::Redraw];
            }
            return self.ps_send_here(&job.server, &job.book, true);
        }
        let rules = Rules {
            direction: direction(server.sync_direction),
            ahead: ahead(self.settings.catalogs.sync_ahead),
            behind: behind(self.settings.catalogs.sync_behind),
        };
        let decision = pos::decide(
            &pos::Here {
                spot: here.spot,
                moved_at,
                device_id: &own,
            },
            &pos::Offer {
                spot,
                device_id: &p.device_id,
                time: p.time,
            },
            rules,
        );
        let way = match decision {
            Decision::Ask(way) | Decision::Go(way) => Some(way),
            Decision::Stay(_) => None,
        };
        match (op, way) {
            (PositionOp::Pull, Some(way)) => {
                let offer = Offer {
                    book: job.book.clone(),
                    server: job.server.clone(),
                    epoch: job.epoch,
                    way,
                    go: true,
                    target,
                    label,
                    device: p.device.clone(),
                    device_id: p.device_id.clone(),
                    progress: p.progress.clone(),
                    time: p.time,
                    manual: true,
                };
                self.ps_go(&offer)
            }
            (PositionOp::Pull, None) => {
                self.tell(&line);
                let m = self.msg("position-sync-pull-stays");
                self.tell(&m);
                vec![Effect::Redraw]
            }
            _ => {
                self.tell(&line);
                let m_id = if way.is_some() {
                    "position-sync-pull-would-go"
                } else {
                    "position-sync-pull-would-stay"
                };
                let m = self.msg(m_id);
                self.tell(&m);
                vec![Effect::Redraw]
            }
        }
    }

    /// "Sync has chapter 4. From Kobo.", by the place's kind.
    fn position_sync_cli_place_line(&self, server: &str, device: &str, label: &Label) -> String {
        let device = self.ps_device_said(device);
        match label {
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
        }
    }

    /// True when the last push was held back by a place further on.
    pub(crate) fn position_sync_cli_held(&self) -> bool {
        self.position_sync.cli_run.held
    }

    /// `tw catalog check`: the sync sign-in check (`users/auth`) for
    /// server `id`, with the user name and key a sync sends, through
    /// [`App::ps_connect`]: the same consents, password and gate.
    pub(crate) fn position_sync_cli_check(&mut self, id: &str) -> Vec<Effect> {
        // Status sends nothing: the hooks that run a request again after
        // an answer come back here.
        self.position_sync.cli = Some(PositionOp::Status);
        self.position_sync.cli_run.check_id = Some(id.to_owned());
        self.position_sync.cli_run.checked = None;
        let conn = match self.ps_connect(id, true) {
            Ok(c) => c,
            Err(e) => return e,
        };
        let base = conn.client.server();
        let whole = Route::Check.address(&base.expose());
        let address = if base.is_secret() {
            Address::parse_secret(&Secret::new(whole))
        } else {
            Address::parse(&whole)
        };
        let Ok(address) = address else {
            let name = self.catalog_server_name(id);
            let m = self.msg_args("position-sync-address-bad", &args!["server" => name]);
            self.position_sync.cli_run.checked = Some(CliSyncCheck::Failed(m));
            return vec![Effect::Redraw];
        };
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        let request = Request::sync(address, Kind::SyncCheck)
            .secret_header(kosync::HEADER_USER, Secret::new(conn.user.clone()))
            .secret_header(kosync::HEADER_KEY, Secret::new(conn.key.expose()))
            .cancel(Arc::clone(&cancel));
        let client = Arc::clone(&conn.client);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let answer = client
                .get(&request)
                .map(|reply| kosync::read_check(reply.status));
            // Nobody to tell when the command has ended.
            let _ = tx.send(answer);
        });
        self.position_sync.cli_run.check = Some(SyncCheck {
            server: id.to_owned(),
            epoch: conn.epoch,
            client: conn.client,
            rx,
            cancel,
        });
        vec![Effect::Redraw]
    }

    /// Polled on each of the command line's ticks: the sign-in check's
    /// answer, when it came.
    pub(crate) fn position_sync_cli_tick(&mut self) -> Vec<Effect> {
        let Some(check) = &self.position_sync.cli_run.check else {
            return Vec::new();
        };
        let answer = match check.rx.try_recv() {
            Ok(a) => a,
            Err(TryRecvError::Empty) => return Vec::new(),
            Err(TryRecvError::Disconnected) => Err(Failure::Stopped),
        };
        let Some(check) = self.position_sync.cli_run.check.take() else {
            return Vec::new();
        };
        let name = self.catalog_server_name(&check.server);
        // The sync address's own questions, as a sync asks them: the
        // command line answers each with its flag, and the check runs
        // again after a yes.
        let question = match &answer {
            Err(Failure::PlainHttpNotAllowed) => Some(Question::PlainHttp {
                server: check.server.clone(),
                epoch: check.epoch,
                manual: true,
            }),
            Err(Failure::PrivateAddress {
                host,
                own_server: true,
            }) => Some(Question::Home {
                server: check.server.clone(),
                epoch: check.epoch,
                host: host.clone(),
                manual: true,
            }),
            _ => None,
        };
        if let Some(q) = question {
            return self.ps_question(q, true);
        }
        // The check is over: nothing runs again after an answer.
        self.position_sync.cli_run.check_id = None;
        self.position_sync.cli = None;
        // An answer to a request made before the server changed is thrown
        // away whole, as a sync's is.
        if !self.ps_epoch_ok(&check.server, check.epoch) {
            let m = self.msg("position-sync-changed-not-saved");
            self.position_sync.cli_run.checked = Some(CliSyncCheck::Failed(m));
            return vec![Effect::Redraw];
        }
        if !matches!(answer, Err(Failure::Stopped)) {
            self.catalog_learned(&check.server, Endpoint::Sync, &check.client);
        }
        let checked = match answer {
            Ok(Checked::SignedIn) => CliSyncCheck::SignedIn,
            Ok(Checked::Refused) | Err(Failure::SignInRefused | Failure::SignInNeeded(_)) => {
                // Moves the epoch: the password is not used again.
                self.catalog_password_refused(&check.server, Endpoint::Sync);
                let m = self.msg_args("position-sync-refused", &args!["server" => name]);
                CliSyncCheck::Failed(m)
            }
            Ok(Checked::Failed(_)) | Err(_) => {
                let m = self.msg_args("position-sync-check-failed", &args!["server" => name]);
                CliSyncCheck::Failed(m)
            }
        };
        self.position_sync.cli_run.checked = Some(checked);
        vec![Effect::Redraw]
    }

    /// How the sync sign-in check ended.
    pub(crate) fn position_sync_cli_checked(&self) -> Option<CliSyncCheck> {
        self.position_sync.cli_run.checked.clone()
    }
}
