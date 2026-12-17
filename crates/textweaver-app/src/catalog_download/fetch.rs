//! One download, on a thread of its own (E4, R5): the book's bytes go to
//! a partial file in the server folder's own `.textweaver/partial`, its
//! leading bytes are checked against the format offered, and only a
//! whole file is moved into the server's folder, under the name
//! textweaver made, never over another file.
//!
//! - **Resume** only with the validator the server gave for the bytes
//!   already kept ([`Resume`]); the client asks with `If-Range`, and a
//!   server that answers with the whole file starts it over.
//! - **Limits:** the client's (the largest download, the idle time and
//!   the least rate) and, for the file, its stated size: fewer bytes than
//!   the server said is a broken download, kept for a resume.
//! - **Never opened by the system and never run:** the file is only
//!   written, and later opened by textweaver's own loaders.
//! - **The path** is checked once more just before the move: its folder,
//!   resolved, is the server's folder, resolved, and its name is plain.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use textweaver_catalog::Format;

use crate::catalog_http::{Client, Failure, Reason, Request, Resume};

use super::name;
use super::sniff::{self, Seen};

/// How often progress is sent at most.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);

/// The size of one read.
const CHUNK: usize = 64 * 1024;

/// What a download's thread reports.
#[derive(Debug)]
pub(crate) enum Event {
    /// The server answered: the validator to keep for a resume, and the
    /// whole file's size when it said.
    Opened {
        validator: Option<String>,
        total: Option<u64>,
    },
    /// Bytes of the whole file kept so far.
    Progress(u64),
    /// The whole file, in its place.
    Done { path: PathBuf, size: u64 },
    /// The file was not the format offered; nothing was kept.
    NotABook(Seen),
    /// The request failed.
    Failed(Failure),
    /// The file could not be saved on this computer (a full disk, a
    /// folder that cannot be written).
    NotSaved,
}

/// Why a download stopped short.
enum Fault {
    Net(Failure),
    Disk,
}

impl From<Failure> for Fault {
    fn from(f: Failure) -> Fault {
        Fault::Net(f)
    }
}

/// What one download needs.
pub(crate) struct Job {
    pub(crate) client: Arc<Client>,
    pub(crate) request: Request,
    pub(crate) resume: Option<Resume>,
    /// The partial file, in the server folder's own folder.
    pub(crate) partial: PathBuf,
    /// The server's folder: the book goes here.
    pub(crate) folder: PathBuf,
    /// The name textweaver made, before its extension.
    pub(crate) base: String,
    pub(crate) ext: &'static str,
    pub(crate) offered: Format,
    /// The size the catalog stated, when the server says none.
    pub(crate) stated: Option<u64>,
    /// A test's full disk: no more than this many bytes can be written.
    pub(crate) room: Option<u64>,
    /// Rung when there is news, so the app reads it at once.
    pub(crate) wake: crate::wake::WakeSlot,
}

/// Sends `event` and wakes the app.
fn send(job: &Job, tx: &Sender<Event>, event: Event) {
    let _ = tx.send(event);
    job.wake.wake();
}

/// A failure to save on this computer: only the kind of fault is logged,
/// never a path.
fn not_saved(e: &std::io::Error) -> Fault {
    log::warn!("catalog download: not saved ({:?})", e.kind());
    Fault::Disk
}

/// Runs the download, reporting on `tx` until it ends.
pub(crate) fn run(job: Job, tx: &Sender<Event>) {
    let event = match fetch(&job, tx) {
        Ok(event) => event,
        Err(Fault::Net(f)) => Event::Failed(f),
        Err(Fault::Disk) => Event::NotSaved,
    };
    send(&job, tx, event);
}

/// The partial file opened for writing, made with its folder if needed.
fn open_partial(path: &Path) -> std::io::Result<File> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

/// Up to [`sniff::HEAD`] leading bytes of `file`.
fn leading(file: &mut File) -> std::io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(0))?;
    let mut head = Vec::with_capacity(sniff::HEAD);
    Read::by_ref(file)
        .take(sniff::HEAD as u64)
        .read_to_end(&mut head)?;
    Ok(head)
}

fn fetch(job: &Job, tx: &Sender<Event>) -> Result<Event, Fault> {
    let mut file = open_partial(&job.partial).map_err(|e| not_saved(&e))?;
    let mut download = job.client.open(&job.request, job.resume.as_ref())?;
    send(
        job,
        tx,
        Event::Opened {
            validator: download.validator.clone(),
            total: download.total,
        },
    );
    let mut kept: u64 = 0;
    let mut head = Vec::new();
    if download.resumed {
        kept = job.resume.as_ref().map_or(0, |r| r.from);
        head = leading(&mut file).map_err(|e| not_saved(&e))?;
        file.set_len(kept).map_err(|e| not_saved(&e))?;
        file.seek(SeekFrom::Start(kept))
            .map_err(|e| not_saved(&e))?;
    } else {
        // The whole file, from the start: what was kept goes.
        file.set_len(0).map_err(|e| not_saved(&e))?;
        file.seek(SeekFrom::Start(0)).map_err(|e| not_saved(&e))?;
    }
    let total = download.total.or(job.stated.filter(|_| !download.resumed));
    let mut checked = false;
    if head.len() >= sniff::HEAD {
        // The bytes kept from before are checked again, whatever happened
        // to the run that wrote them.
        checked = true;
        let seen = sniff::seen(&head);
        if !sniff::fits(&job.offered, seen) {
            drop(download);
            return Ok(refuse(file, &job.partial, seen));
        }
    }
    let mut buf = vec![0u8; CHUNK];
    let mut last = Instant::now();
    loop {
        let n = download.read(&mut buf)?;
        if n == 0 {
            break;
        }
        if job.room.is_some_and(|room| kept + n as u64 > room) {
            return Err(not_saved(&std::io::Error::from(
                std::io::ErrorKind::StorageFull,
            )));
        }
        file.write_all(&buf[..n]).map_err(|e| not_saved(&e))?;
        kept += n as u64;
        if head.len() < sniff::HEAD {
            let take = (sniff::HEAD - head.len()).min(n);
            head.extend_from_slice(&buf[..take]);
        }
        if !checked && head.len() >= sniff::HEAD {
            checked = true;
            let seen = sniff::seen(&head);
            if !sniff::fits(&job.offered, seen) {
                drop(download);
                return Ok(refuse(file, &job.partial, seen));
            }
        }
        if last.elapsed() >= PROGRESS_EVERY {
            last = Instant::now();
            send(job, tx, Event::Progress(kept));
        }
    }
    drop(download);
    if !checked {
        let seen = sniff::seen(&head);
        if !sniff::fits(&job.offered, seen) {
            return Ok(refuse(file, &job.partial, seen));
        }
    }
    if total.is_some_and(|t| t != kept) {
        // Broken off: kept for a resume when the server gave a validator.
        return Err(Fault::Net(Reason::Closed.into()));
    }
    file.flush().map_err(|e| not_saved(&e))?;
    file.sync_all().map_err(|e| not_saved(&e))?;
    drop(file);
    let path = place(job)?;
    Ok(Event::Done { path, size: kept })
}

/// A file that is not the format offered: its partial file goes, so
/// nothing of it is kept.
fn refuse(file: File, partial: &Path, seen: Seen) -> Event {
    drop(file);
    remove_own(partial);
    Event::NotABook(seen)
}

/// Removes a file this module made itself (a partial download, or the
/// empty file that held a name), checking it is in a `.textweaver`
/// folder or is empty. Anything else is left.
pub(crate) fn remove_own(path: &Path) {
    let own = path
        .ancestors()
        .any(|a| a.file_name().is_some_and(|n| n == super::record::OWN_DIR));
    let empty = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == 0);
    if (own || empty) && path.is_file() {
        let _ = std::fs::remove_file(path);
    }
}

/// True for a partial file's own name of saved server `server`: the
/// server's id, a hyphen, 64 lowercase hex characters and `.part`, as
/// [`super::partial_name`] makes it. Nothing else in a partial folder is
/// ever removed, and a file is removed only for its own server: two
/// servers sharing a folder never remove each other's.
pub(crate) fn is_partial_name(server: &str, name: &str) -> bool {
    textweaver_store::catalog_settings::catalog_server_id_ok(server)
        && name
            .strip_prefix(server)
            .and_then(|r| r.strip_prefix('-'))
            .and_then(|r| r.strip_suffix(".part"))
            .is_some_and(|stem| {
                stem.len() == 64
                    && stem
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
}

/// True when `path` is a real folder, not a link to one.
fn real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// Removes partial file `name` from `folder`'s `.textweaver/partial`
/// (`folder` is a server's own folder): only a name of textweaver's own
/// pattern for server `server` ([`is_partial_name`]), only a plain file,
/// and only when neither `.textweaver` nor `partial` is a link.
pub(crate) fn remove_partial(folder: &Path, server: &str, name: &str) {
    if !is_partial_name(server, name) {
        return;
    }
    let own = folder.join(super::record::OWN_DIR);
    let dir = own.join(super::PARTIAL_DIR);
    if !real_dir(&own) || !real_dir(&dir) {
        return;
    }
    let path = dir.join(name);
    if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file()) {
        let _ = std::fs::remove_file(&path);
    }
}

/// The names of server `server`'s partial files in `folder`, by
/// textweaver's own pattern only; none when the partial folder is a link
/// or is not there.
pub(crate) fn partial_names(folder: &Path, server: &str) -> Vec<String> {
    let own = folder.join(super::record::OWN_DIR);
    let dir = own.join(super::PARTIAL_DIR);
    if !real_dir(&own) || !real_dir(&dir) {
        return Vec::new();
    }
    let Ok(read) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    read.flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .filter(|n| is_partial_name(server, n))
        .collect()
}

/// Moves the partial file into the server's folder under a free name:
/// the name is taken first with a new empty file (which fails if the name
/// is already used), then the whole file is moved over that empty file.
fn place(job: &Job) -> Result<PathBuf, Fault> {
    let folder = std::fs::canonicalize(&job.folder).map_err(|e| not_saved(&e))?;
    for candidate in name::candidates(&job.folder, &job.base, job.ext) {
        let Some(file_name) = candidate.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name::is_plain(file_name) {
            continue;
        }
        let parent = candidate
            .parent()
            .and_then(|p| std::fs::canonicalize(p).ok());
        if parent.as_deref() != Some(folder.as_path()) {
            // Never outside the server's folder.
            return Err(Fault::Disk);
        }
        let target = folder.join(file_name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
        {
            Ok(held) => {
                drop(held);
                return match std::fs::rename(&job.partial, &target) {
                    Ok(()) => Ok(target),
                    Err(e) => {
                        remove_own(&target);
                        Err(not_saved(&e))
                    }
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(not_saved(&e)),
        }
    }
    Err(Fault::Disk)
}
