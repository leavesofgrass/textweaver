//! One position sync request, on a thread of its own: the book's
//! fingerprint (H3), then the fetch or the send (H4, H5). Opening and
//! reading never wait for it; its answer comes on a channel the tick
//! reads.
//!
//! The answer is read only by textweaver_catalog's readers
//! ([`kosync::read_fetch`], [`kosync::read_send`]); nothing the server
//! sent reaches a message or a log.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, channel};

use textweaver_catalog::fingerprint::{self, Fingerprint};
use textweaver_catalog::kosync::{self, Fetched, PlaceSent, Route, Sent, UserKey};
use textweaver_catalog::position::Fraction;

use crate::catalog_http::{Address, Cancel, Client, Failure, Kind, Reason, Request, Secret};

/// How the book is named to the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Naming {
    /// The partial fingerprint of the file.
    Content,
    /// The MD5 of the file's name.
    FileName,
}

/// A place to send, made on the main thread from the place here.
#[derive(Clone, Debug)]
pub(crate) struct NewPlace {
    pub progress: String,
    pub fraction: Fraction,
    pub device: String,
    pub device_id: String,
    pub metadata: Option<kosync::Metadata>,
}

/// What to ask.
#[derive(Clone, Debug)]
pub(crate) enum Op {
    /// The other devices' place.
    Fetch,
    /// This place, named on the thread.
    Send(NewPlace),
    /// A place kept earlier, sent again: rebuilt from its fields, named
    /// on the thread from the open book's file, and sent only when that
    /// name is still the document it was kept for (lower-case hex).
    Resend(NewPlace, String),
}

/// Everything a request needs.
pub(crate) struct Work {
    pub client: Arc<Client>,
    pub user: String,
    pub key: UserKey,
    pub path: PathBuf,
    pub naming: Naming,
    pub op: Op,
}

/// What a request came to.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// The book could not be read for its fingerprint: nothing was sent.
    NoFingerprint,
    /// A kept place's book is no longer the file it was kept for: nothing
    /// was sent.
    OtherFile,
    /// A fetch's answer.
    Fetched(Fetched),
    /// A send's answer, with the body sent.
    Sent(Box<PlaceSent>, Sent),
    /// The client's failure before any answer; the body when it was a
    /// send, so it can be kept.
    Failed(Option<Box<PlaceSent>>, Failure),
}

/// Starts `work` on its own thread; its outcome comes once.
pub(crate) fn start(work: Work) -> (Receiver<Outcome>, Cancel) {
    let cancel: Cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let outcome = run(&work, &flag);
        // Nobody to tell when the app has gone.
        let _ = tx.send(outcome);
    });
    (rx, cancel)
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn name(path: &std::path::Path, naming: Naming) -> Option<Fingerprint> {
    match naming {
        Naming::Content => fingerprint::partial_md5_of_file(path).ok(),
        Naming::FileName => fingerprint::file_name_md5(path),
    }
}

/// The request itself.
pub(crate) fn run(work: &Work, cancel: &Cancel) -> Outcome {
    let Some(doc) = name(&work.path, work.naming) else {
        return Outcome::NoFingerprint;
    };
    let place = match &work.op {
        Op::Fetch => None,
        Op::Send(p) => Some(p),
        Op::Resend(p, kept_for) => {
            if !kept_for.eq_ignore_ascii_case(&doc.to_hex()) {
                return Outcome::OtherFile;
            }
            Some(p)
        }
    };
    let (route, body) = match place {
        Some(p) => (
            Route::Send,
            Some(PlaceSent::new(
                doc,
                p.progress.clone(),
                p.fraction,
                &p.device,
                &p.device_id,
                p.metadata.clone(),
            )),
        ),
        None => (Route::Fetch(doc), None),
    };
    let server = work.client.server();
    let whole = route.address(&server.expose());
    let address = if server.is_secret() {
        Address::parse_secret(&Secret::new(whole))
    } else {
        Address::parse(&whole)
    };
    let Ok(address) = address else {
        return Outcome::Failed(body.map(Box::new), Failure::AddressRefused);
    };
    let request = Request::sync(address, Kind::SyncPlace)
        .secret_header(kosync::HEADER_USER, Secret::new(work.user.clone()))
        .secret_header(kosync::HEADER_KEY, Secret::new(work.key.expose()))
        .cancel(Arc::clone(cancel));
    match body {
        Some(body) => {
            let request = request.header("Content-Type", kosync::CONTENT_TYPE);
            match work.client.put(&request, &body.to_json()) {
                Ok(reply) => {
                    let sent = kosync::read_send(reply.status, &reply.body, now());
                    Outcome::Sent(Box::new(body), sent)
                }
                Err(Failure::SignInRefused | Failure::SignInNeeded(_)) => {
                    Outcome::Sent(Box::new(body), Sent::SignInRefused)
                }
                Err(f) => Outcome::Failed(Some(Box::new(body)), f),
            }
        }
        None => {
            let Route::Fetch(doc) = route else {
                return Outcome::Failed(None, Failure::AddressRefused);
            };
            match work.client.get(&request) {
                Ok(reply) => {
                    if reply.status == 200 && names_another_book(&reply.body, &doc) {
                        // Another book's record, or another account's:
                        // never taken as this book's place.
                        return Outcome::Fetched(Fetched::Away(kosync::Reason::Unreadable));
                    }
                    Outcome::Fetched(kosync::read_fetch(reply.status, &reply.body, now()))
                }
                Err(Failure::SignInRefused | Failure::SignInNeeded(_)) => {
                    Outcome::Fetched(Fetched::SignInRefused)
                }
                Err(f) => Outcome::Failed(None, f),
            }
        }
    }
}

/// True when the answer names a document, and not the one asked for.
fn names_another_book(body: &[u8], asked: &Fingerprint) -> bool {
    let Ok(serde_json::Value::Object(o)) = serde_json::from_slice::<serde_json::Value>(body) else {
        return false;
    };
    match o.get("document") {
        Some(serde_json::Value::String(d)) => !d.eq_ignore_ascii_case(&asked.to_hex()),
        Some(serde_json::Value::Null) | None => false,
        Some(_) => true,
    }
}

/// True for a failure that a later try can get past: the place is kept.
pub(crate) fn passing(f: &Failure) -> bool {
    matches!(f, Failure::Failed(_))
}

/// The client's reason for a failure, for words.
pub(crate) fn reason(f: &Failure) -> Option<Reason> {
    match f {
        Failure::Failed(r) => Some(*r),
        _ => None,
    }
}
