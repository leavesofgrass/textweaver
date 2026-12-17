//! KOSync's wire forms (the spec's H4 to H7, as R6 amends them), as plain
//! data with no network code.
//!
//! The protocol, as section A of the research report gives it (binding,
//! R6): no path prefix and no version in the address, the sign-in in two
//! headers ([`HEADER_USER`](crate::kosync::HEADER_USER),
//! [`HEADER_KEY`](crate::kosync::HEADER_KEY)) with the protocol's Accept
//! type ([`ACCEPT`](crate::kosync::ACCEPT)), three routes
//! ([`Route`](crate::kosync::Route)), success as 200 only, and
//! 2 and 5 seconds for a place, 5 and 10 for the sign-in check
//! ([`Route::timeouts`](crate::kosync::Route::timeouts)).
//!
//! The client (`textweaver-app`) sends the requests these forms describe
//! and hands back the status and the body;
//! [`read_fetch`](crate::kosync::read_fetch),
//! [`read_send`](crate::kosync::read_send) and
//! [`read_check`](crate::kosync::read_check) turn them into the fixed
//! outcomes R6 lists. Nothing here keeps or shows a server's address, and
//! a [`UserKey`](crate::kosync::UserKey) has no
//! readable debug form.
//!
//! The key is the whole credential: the lowercase hex MD5 of the
//! password, which anyone who reads it can sign in with. It lives only in
//! memory, for the call. Over plain HTTP it can be read on the network,
//! which is why the app asks first.

use std::fmt;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::fingerprint::{Fingerprint, md5_of};
use crate::position::{Fraction, MAX_PROGRESS_BYTES};

/// The protocol's Accept type, sent on every request.
pub const ACCEPT: &str = "application/vnd.koreader.v1+json";

/// The Content-Type of a request with a body.
pub const CONTENT_TYPE: &str = "application/json";

/// The header carrying the user name.
pub const HEADER_USER: &str = "x-auth-user";

/// The header carrying the key.
pub const HEADER_KEY: &str = "x-auth-key";

/// Most bytes of a reply read as JSON. A place is a few hundred bytes;
/// anything larger is not a place.
pub const MAX_REPLY_BYTES: usize = 64 * 1024;

/// Most characters of another device's name, after cleaning (R6).
pub const MAX_DEVICE_CHARS: usize = 40;

/// Most bytes of another device's id; a longer one is taken as none.
pub const MAX_DEVICE_ID_BYTES: usize = 128;

/// Most bytes of a user name.
pub const MAX_USER_BYTES: usize = 256;

/// No two automatic calls to one server within this many seconds (H7).
pub const AUTOMATIC_GAP_SECS: u64 = 25;

/// Most places kept unsent, one per book (H7).
pub const UNSENT_MAX: usize = 200;

/// An unsent place is dropped after this many days (H7).
pub const UNSENT_DAYS: u64 = 28;

/// How long a question about another device's place waits for a pause in
/// reading aloud before it is dropped (R6).
pub const OFFER_WAIT_SECS: u64 = 600;

/// A number above this is a time in milliseconds, not seconds (R6).
const MILLISECONDS_ABOVE: i64 = 100_000_000_000;

/// A server time more than this far ahead of the clock here is no time.
const FUTURE_ALLOWANCE_SECS: i64 = 86_400;

/// The two timeouts of one call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeouts {
    /// Seconds to connect.
    pub connect_secs: u64,
    /// Seconds for the whole call.
    pub total_secs: u64,
}

/// The protocol's routes textweaver uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// `GET /users/auth`: the sign-in check.
    Check,
    /// `GET /syncs/progress/<document>`: fetch a book's place.
    Fetch(Fingerprint),
    /// `PUT /syncs/progress`: send a book's place.
    Send,
}

impl Route {
    /// The HTTP method.
    pub fn method(&self) -> &'static str {
        match self {
            Route::Check | Route::Fetch(_) => "GET",
            Route::Send => "PUT",
        }
    }

    /// The path, relative to the server's sync address, with no leading
    /// slash.
    pub fn path(&self) -> String {
        match self {
            Route::Check => "users/auth".to_owned(),
            Route::Fetch(doc) => format!("syncs/progress/{}", doc.to_hex()),
            Route::Send => "syncs/progress".to_owned(),
        }
    }

    /// The route's address under the server's sync address: the trailing
    /// slashes of `base` dropped, then `/` and the path. Some servers want
    /// no trailing slash, and none needs one. A query or fragment in
    /// `base` stays after the path, where it belongs.
    pub fn address(&self, base: &str) -> String {
        // '?' and '#' are ASCII, so the split is on a char boundary.
        let cut = base.find(['?', '#']).unwrap_or(base.len());
        let (path, tail) = base.split_at(cut);
        format!("{}/{}{tail}", path.trim_end_matches('/'), self.path())
    }

    /// KOReader's timeouts: 2 and 5 seconds for a place, 5 and 10 for the
    /// sign-in check.
    pub fn timeouts(&self) -> Timeouts {
        match self {
            Route::Check => Timeouts {
                connect_secs: 5,
                total_secs: 10,
            },
            Route::Fetch(_) | Route::Send => Timeouts {
                connect_secs: 2,
                total_secs: 5,
            },
        }
    }
}

/// The sync key: the lowercase hex MD5 of the password. It has no
/// readable debug form and no `Display`, so it cannot be formatted into a
/// message, an error or a log line by mistake.
#[derive(Clone, PartialEq, Eq)]
pub struct UserKey(String);

impl UserKey {
    /// The key for a password. `None` for an empty password, which is
    /// never sent (R9).
    pub fn from_password(password: &str) -> Option<UserKey> {
        if password.is_empty() {
            return None;
        }
        Some(UserKey(md5_of(password.as_bytes()).to_hex()))
    }

    /// The header value. Use it only to build the request.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for UserKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("UserKey(hidden)")
    }
}

/// What is wrong with a sync user name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserNameFault {
    /// Nothing typed.
    Empty,
    /// A colon, which the protocol does not allow in a name.
    Colon,
    /// A control or hidden character, which no header may carry.
    Hidden,
    /// Longer than [`MAX_USER_BYTES`].
    TooLong,
}

/// Checks a user name as the protocol allows it: not empty, no colon,
/// nothing hidden. The name is otherwise kept exactly as typed; no server
/// is known to fold case.
pub fn check_user_name(name: &str) -> Result<(), UserNameFault> {
    if name.is_empty() {
        Err(UserNameFault::Empty)
    } else if name.len() > MAX_USER_BYTES {
        Err(UserNameFault::TooLong)
    } else if name.contains(':') {
        Err(UserNameFault::Colon)
    } else if name.chars().any(|c| c.is_control() || is_hidden(c)) {
        Err(UserNameFault::Hidden)
    } else {
        Ok(())
    }
}

/// The sign-in of one server, for one call: the user name and the key.
#[derive(Clone, PartialEq, Eq)]
pub struct SignIn {
    user: String,
    key: UserKey,
}

impl SignIn {
    /// A sign-in, if the name is one the protocol allows.
    pub fn new(user: &str, key: UserKey) -> Result<SignIn, UserNameFault> {
        check_user_name(user)?;
        Ok(SignIn {
            user: user.to_owned(),
            key,
        })
    }

    /// The headers every call carries: Accept, the user name and the key.
    /// A request with a body adds [`CONTENT_TYPE`] itself.
    pub fn headers(&self) -> [(&'static str, &str); 3] {
        [
            ("Accept", ACCEPT),
            (HEADER_USER, &self.user),
            (HEADER_KEY, self.key.expose()),
        ]
    }
}

impl fmt::Debug for SignIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SignIn(hidden)")
    }
}

/// The book's details, sent only with the server's titles switch on. Its
/// debug form names no title or file name, so a stray log line cannot
/// write one.
#[derive(Clone, Default, PartialEq, Eq, Serialize)]
pub struct Metadata {
    /// The file's name with its extension.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    /// The title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The authors, as one string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authors: Option<String>,
}

impl fmt::Debug for Metadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Metadata")
            .field("filename", &self.filename.is_some())
            .field("title", &self.title.is_some())
            .field("authors", &self.authors.is_some())
            .finish()
    }
}

/// The body of `PUT /syncs/progress`. Its debug form names no book, place
/// or device, only what is there.
#[derive(Clone, PartialEq, Serialize)]
pub struct PlaceSent {
    /// The book's fingerprint.
    pub document: String,
    /// The place, in one of the forms of [`crate::position`]; a string
    /// even for a page.
    pub progress: String,
    /// The share of the book before the place, from 0 to 1.
    pub percentage: f64,
    /// This computer's device name, as the reader set it.
    pub device: String,
    /// This computer's device id.
    pub device_id: String,
    /// The book's details, only with the titles switch on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Metadata>,
}

impl fmt::Debug for PlaceSent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaceSent")
            .field("progress_bytes", &self.progress.len())
            .field("percentage", &self.percentage)
            .field("metadata", &self.metadata)
            .finish_non_exhaustive()
    }
}

/// The device name sent when the reader's cleans to nothing.
pub const DEFAULT_DEVICE_NAME: &str = "textweaver";

impl PlaceSent {
    /// The body for a place. `device` is the reader's device name; it is
    /// cleaned again here ([`clean_device_name`]), and [`DEFAULT_DEVICE_NAME`]
    /// is sent when nothing is left. `metadata` is given only when the
    /// server's titles switch is on.
    pub fn new(
        document: Fingerprint,
        progress: String,
        fraction: Fraction,
        device: &str,
        device_id: &str,
        metadata: Option<Metadata>,
    ) -> PlaceSent {
        let mut device = clean_device_name(device);
        if device.is_empty() {
            DEFAULT_DEVICE_NAME.clone_into(&mut device);
        }
        PlaceSent {
            document: document.to_hex(),
            progress,
            percentage: fraction.as_f64(),
            device,
            device_id: device_id.to_owned(),
            metadata,
        }
    }

    /// The body as JSON bytes.
    pub fn to_json(&self) -> Vec<u8> {
        // Strings and a finite number cannot fail to serialize.
        serde_json::to_vec(self).unwrap_or_default()
    }
}

/// Another device's place, read from the server within the limits a
/// hostile server is held to. Its debug form names no text the server
/// sent.
#[derive(Clone, PartialEq)]
pub struct PlaceReceived {
    /// The position string, at most [`MAX_PROGRESS_BYTES`]; read it with
    /// [`crate::position::land`].
    pub progress: String,
    /// The fraction, when it is a real number from 0 to 1.
    pub fraction: Option<Fraction>,
    /// The other device's name, cleaned ([`clean_device_name`]); empty
    /// when it sent none.
    pub device: String,
    /// The other device's id; empty when none or too long.
    pub device_id: String,
    /// The server's time for it, in seconds since 1970 ([`server_time`]).
    pub time: Option<i64>,
}

impl fmt::Debug for PlaceReceived {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaceReceived")
            .field("progress_bytes", &self.progress.len())
            .field("fraction", &self.fraction)
            .field("device_chars", &self.device.chars().count())
            .field("has_device_id", &!self.device_id.is_empty())
            .field("time", &self.time)
            .finish()
    }
}

/// Why a call did not give what was asked. Each maps to one of the fixed
/// sentences the app says ([`Reason::message_id`]); none carries any text
/// from the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A 5xx: the server reported a fault of its own.
    ServerFault,
    /// A 404 where a place cannot be missing (the sign-in check, a send).
    NotThere,
    /// A 400 or 403: the server will not take this book or this request.
    /// For a book, the app says the book is not on the server by its
    /// content.
    BookRefused,
    /// The body could not be read, or broke a limit on its strings.
    Unreadable,
    /// The body was over [`MAX_REPLY_BYTES`].
    TooLarge,
    /// A 408 or 429: the server wants a later try.
    TryLater,
    /// Any other status.
    Other,
}

impl Reason {
    /// The message id of the fixed sentence for this reason, one of the
    /// `catalog-reason-*` sentences.
    pub fn message_id(self) -> &'static str {
        match self {
            Reason::ServerFault => "catalog-reason-server-fault",
            Reason::NotThere => "catalog-reason-not-there",
            Reason::Unreadable => "catalog-reason-unreadable",
            Reason::TooLarge => "catalog-reason-too-large",
            Reason::TryLater => "catalog-reason-timeout",
            Reason::BookRefused | Reason::Other => "catalog-reason-other",
        }
    }
}

/// What fetching a place gave.
#[derive(Clone, Debug, PartialEq)]
pub enum Fetched {
    /// Another device's place.
    Place(PlaceReceived),
    /// Nothing stored for this book: an empty answer, a 404, or a 502
    /// (R6). Not an error.
    NothingStored,
    /// A 401: the sign-in was refused. Stop, and say it once.
    SignInRefused,
    /// Will not work for this book until something changes (a 400 or
    /// 403, another 4xx, or a place string over its limit).
    Refused(Reason),
    /// The server is away for now (a 5xx other than 502, a 408 or 429, a
    /// status no server should send, or a 200 whose body is not the
    /// protocol's JSON or is too large). A timeout or no route, which the
    /// client sees before any status, is this too.
    Away(Reason),
}

/// What sending a place gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    /// A 200: stored, with the server's time when it gave one.
    Stored {
        /// The server's time, in seconds since 1970.
        time: Option<i64>,
    },
    /// A 401: the sign-in was refused. Stop, say it once, and keep
    /// nothing.
    SignInRefused,
    /// A 400, 403 or 404, or another 4xx: final for this book. Say it
    /// once and keep nothing.
    Final(Reason),
    /// A 5xx, a 408 or 429, or a status no server should send: kept, and
    /// sent on the next occasion. A timeout or no route, which the client
    /// sees before any status, is this too.
    Kept(Reason),
}

/// What the sign-in check gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {
    /// A 200: signed in.
    SignedIn,
    /// A 401: refused.
    Refused,
    /// Anything else, with its reason.
    Failed(Reason),
}

/// Reads the answer to `GET /syncs/progress/<document>`. `now` is the
/// clock here, in seconds since 1970, to judge the server's time.
pub fn read_fetch(status: u16, body: &[u8], now: i64) -> Fetched {
    match status {
        200 => {}
        401 => return Fetched::SignInRefused,
        // One surveyed server answers 404 and another 502 for a book with
        // nothing stored (research, A).
        404 | 502 => return Fetched::NothingStored,
        400 | 403 => return Fetched::Refused(Reason::BookRefused),
        408 | 429 => return Fetched::Away(Reason::TryLater),
        500..=599 => return Fetched::Away(Reason::ServerFault),
        400..=499 => return Fetched::Refused(Reason::Other),
        _ => return Fetched::Away(Reason::Other),
    }
    // An empty answer means nothing stored (H7). A body that is not the
    // protocol's JSON (a captive portal's page, a proxy's error) says
    // nothing about the book: a passing fault, not a refusal.
    if body.iter().all(u8::is_ascii_whitespace) {
        return Fetched::NothingStored;
    }
    let object = match json_object(body) {
        Ok(o) => o,
        Err(reason) => return Fetched::Away(reason),
    };
    // The protocol's sign of nothing stored: no percentage.
    if object.get("percentage").is_none_or(Value::is_null) {
        return Fetched::NothingStored;
    }
    let progress = match object.get("progress") {
        Some(Value::String(s)) if s.len() <= MAX_PROGRESS_BYTES => s.clone(),
        Some(Value::String(_)) => return Fetched::Refused(Reason::Unreadable),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let fraction = object
        .get("percentage")
        .and_then(Value::as_f64)
        .and_then(Fraction::from_f64);
    let device = object
        .get("device")
        .and_then(Value::as_str)
        .map(clean_device_name)
        .unwrap_or_default();
    let device_id = object
        .get("device_id")
        .and_then(Value::as_str)
        .filter(|id| id.len() <= MAX_DEVICE_ID_BYTES && !id.chars().any(char::is_control))
        .unwrap_or_default()
        .to_owned();
    let time = object.get("timestamp").and_then(|t| server_time(t, now));
    Fetched::Place(PlaceReceived {
        progress,
        fraction,
        device,
        device_id,
        time,
    })
}

/// Reads the answer to `PUT /syncs/progress`. Success is 200 only (R6),
/// with the protocol's JSON object or an empty body; a 200 with anything
/// else (a captive portal's page over plain HTTP) is kept, not taken as
/// stored.
pub fn read_send(status: u16, body: &[u8], now: i64) -> Sent {
    match status {
        200 if body.iter().all(u8::is_ascii_whitespace) => Sent::Stored { time: None },
        200 => match json_object(body) {
            Ok(o) => Sent::Stored {
                time: o.get("timestamp").and_then(|t| server_time(t, now)),
            },
            Err(reason) => Sent::Kept(reason),
        },
        401 => Sent::SignInRefused,
        400 | 403 => Sent::Final(Reason::BookRefused),
        404 => Sent::Final(Reason::NotThere),
        408 | 429 => Sent::Kept(Reason::TryLater),
        500..=599 => Sent::Kept(Reason::ServerFault),
        400..=499 => Sent::Final(Reason::Other),
        _ => Sent::Kept(Reason::Other),
    }
}

/// Reads the answer to `GET /users/auth`.
pub fn read_check(status: u16) -> Checked {
    match status {
        200 => Checked::SignedIn,
        401 => Checked::Refused,
        404 => Checked::Failed(Reason::NotThere),
        408 | 429 => Checked::Failed(Reason::TryLater),
        500..=599 => Checked::Failed(Reason::ServerFault),
        _ => Checked::Failed(Reason::Other),
    }
}

/// The body as one JSON object, within [`MAX_REPLY_BYTES`].
fn json_object(body: &[u8]) -> Result<Map<String, Value>, Reason> {
    if body.len() > MAX_REPLY_BYTES {
        return Err(Reason::TooLarge);
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Object(o)) => Ok(o),
        _ => Err(Reason::Unreadable),
    }
}

/// The server's time, in seconds since 1970 (R6): whole seconds; a number
/// above 100,000,000,000 is milliseconds; an ISO date and time is
/// accepted. Anything else, zero or less, or more than a day ahead of
/// `now`, is no time, and then textweaver asks rather than guesses.
pub fn server_time(value: &Value, now: i64) -> Option<i64> {
    let seconds = match value {
        Value::Number(n) => {
            let whole = if let Some(i) = n.as_i64() {
                i
            } else {
                let f = n.as_f64()?;
                if !f.is_finite() || f.fract() != 0.0 || f.abs() > 9.0e15 {
                    return None;
                }
                f as i64
            };
            if whole > MILLISECONDS_ABOVE {
                whole / 1_000
            } else {
                whole
            }
        }
        Value::String(s) => iso_seconds(s)?,
        _ => return None,
    };
    (seconds > 0 && seconds <= now.saturating_add(FUTURE_ALLOWANCE_SECS)).then_some(seconds)
}

/// An ISO 8601 date and time, `2026-12-16T10:22:00Z`, with an optional
/// fraction of a second and an offset (`Z`, `+01:00` or `+0100`; none is
/// taken as UTC), or a space for the `T`. Seconds since 1970.
fn iso_seconds(s: &str) -> Option<i64> {
    let b = s.trim().as_bytes();
    if b.len() < 19 || b.len() > 40 {
        return None;
    }
    let num = |from: usize, len: usize| -> Option<i64> {
        let part = b.get(from..from + len)?;
        if !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        std::str::from_utf8(part).ok()?.parse().ok()
    };
    if b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't' | b' ') || b[13] != b':' {
        return None;
    }
    if b[16] != b':' {
        return None;
    }
    let (year, month, day) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    let (hour, minute, second) = (num(11, 2)?, num(14, 2)?, num(17, 2)?);
    if !(1970..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || !(1..=days_in_month(year, month)).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let mut rest = &b[19..];
    if let Some((&b'.', frac)) = rest.split_first() {
        let digits = frac.iter().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 {
            return None;
        }
        rest = &frac[digits..];
    }
    let offset = match rest {
        [] | [b'Z' | b'z'] => 0,
        [sign @ (b'+' | b'-'), tail @ ..] => {
            // Bytes only, matched whole: a character of several bytes is
            // simply not a digit, and nothing is sliced inside it.
            let (h, m) = match *tail {
                [h1, h2, b':', m1, m2] | [h1, h2, m1, m2] => ([h1, h2], [m1, m2]),
                [h1, h2] => ([h1, h2], [b'0', b'0']),
                _ => return None,
            };
            let two = |d: [u8; 2]| -> Option<i64> {
                d.iter()
                    .all(u8::is_ascii_digit)
                    .then(|| i64::from(d[0] - b'0') * 10 + i64::from(d[1] - b'0'))
            };
            let (h, m) = (two(h)?, two(m)?);
            if h > 23 || m > 59 {
                return None;
            }
            let o = h * 3_600 + m * 60;
            if *sign == b'+' { o } else { -o }
        }
        _ => return None,
    };
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second - offset)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

/// Days from 1970-01-01 to a date in the proleptic Gregorian calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Another device's name as textweaver says it: control and hidden
/// characters removed (direction marks and overrides, the soft hyphen,
/// zero-width characters, the word joiner, the byte order mark, tag
/// characters), runs of spaces made one, trimmed, and cut to
/// [`MAX_DEVICE_CHARS`] characters. Empty when nothing is left; the app
/// then says "another device".
///
/// The same characters as the settings' cleaner of this computer's own
/// device name (`textweaver-store`), which this crate cannot depend on.
pub fn clean_device_name(name: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in name.chars() {
        if c.is_whitespace() {
            space = !out.is_empty();
            continue;
        }
        if c.is_control() || is_hidden(c) {
            continue;
        }
        if space {
            out.push(' ');
            space = false;
        }
        out.push(c);
    }
    out.chars()
        .take(MAX_DEVICE_CHARS)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// Characters that change how text around them reads without showing.
fn is_hidden(c: char) -> bool {
    matches!(c as u32,
        0x00AD | 0x061C | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E
        | 0x2060..=0x2064 | 0x2066..=0x206F | 0xFEFF | 0xE0000..=0xE007F)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fingerprint::partial_md5;
    use std::io::Cursor;

    const NOW: i64 = 1_797_000_000;

    fn doc() -> Fingerprint {
        partial_md5(&mut Cursor::new(b"a book".to_vec())).unwrap()
    }

    #[test]
    fn the_routes_are_the_protocols() {
        let d = doc();
        assert_eq!(Route::Check.method(), "GET");
        assert_eq!(Route::Fetch(d).method(), "GET");
        assert_eq!(Route::Send.method(), "PUT");
        assert_eq!(
            Route::Check.address("https://books.example/sync/"),
            "https://books.example/sync/users/auth"
        );
        assert_eq!(
            Route::Send.address("https://books.example//"),
            "https://books.example/syncs/progress"
        );
        assert_eq!(
            Route::Fetch(d).address("https://books.example"),
            format!("https://books.example/syncs/progress/{}", d.to_hex())
        );
        // A query or fragment stays after the path.
        assert_eq!(
            Route::Check.address("https://books.example/sync/?shelf=1#top"),
            "https://books.example/sync/users/auth?shelf=1#top"
        );
        assert_eq!(
            Route::Check.address("https://books.example/s\u{e9}/#x?y"),
            "https://books.example/s\u{e9}/users/auth#x?y"
        );
        assert_eq!(
            Route::Fetch(d).timeouts(),
            Timeouts {
                connect_secs: 2,
                total_secs: 5
            }
        );
        assert_eq!(Route::Send.timeouts(), Route::Fetch(d).timeouts());
        assert_eq!(
            Route::Check.timeouts(),
            Timeouts {
                connect_secs: 5,
                total_secs: 10
            }
        );
    }

    #[test]
    fn the_key_is_the_lowercase_md5_and_never_shown() {
        let key = UserKey::from_password("swordfish").unwrap();
        assert_eq!(key.expose(), "15b29ffdce66e10527a65bc6d71ad94d");
        assert_eq!(
            UserKey::from_password(""),
            None,
            "an empty password is never sent"
        );
        assert_eq!(format!("{key:?}"), "UserKey(hidden)");
        let sign_in = SignIn::new("reader", key).unwrap();
        let shown = format!("{sign_in:?}");
        assert!(!shown.contains("15b29ffd") && !shown.contains("reader"));
        assert_eq!(
            sign_in.headers(),
            [
                ("Accept", "application/vnd.koreader.v1+json"),
                ("x-auth-user", "reader"),
                ("x-auth-key", "15b29ffdce66e10527a65bc6d71ad94d"),
            ]
        );
    }

    #[test]
    fn user_names_follow_the_protocol() {
        assert_eq!(check_user_name("Ada.Example@books.example"), Ok(()));
        assert_eq!(check_user_name("Reader"), Ok(()), "case is kept");
        assert_eq!(check_user_name(""), Err(UserNameFault::Empty));
        assert_eq!(check_user_name("a:b"), Err(UserNameFault::Colon));
        assert_eq!(check_user_name("a\nb"), Err(UserNameFault::Hidden));
        assert_eq!(check_user_name("a\u{202E}b"), Err(UserNameFault::Hidden));
        assert_eq!(
            check_user_name(&"a".repeat(MAX_USER_BYTES + 1)),
            Err(UserNameFault::TooLong)
        );
        let key = UserKey::from_password("x").unwrap();
        assert!(SignIn::new("a:b", key).is_err());
    }

    #[test]
    fn a_place_sent_has_the_protocols_fields() {
        let d = doc();
        let body = PlaceSent::new(
            d,
            "/body/DocFragment[9]/body".into(),
            Fraction::from_f64(0.4231).unwrap(),
            "textweaver",
            "0123456789abcdef0123456789abcdef",
            None,
        );
        let v: Value = serde_json::from_slice(&body.to_json()).unwrap();
        assert_eq!(v["document"], d.to_hex());
        assert_eq!(v["progress"], "/body/DocFragment[9]/body");
        assert_eq!(v["percentage"].as_f64(), Some(0.4231));
        assert!(v["percentage"].is_number());
        assert_eq!(v["device"], "textweaver");
        assert_eq!(v["device_id"], "0123456789abcdef0123456789abcdef");
        assert!(v.get("metadata").is_none(), "no titles unless switched on");
        // A page is a string too.
        let page = PlaceSent::new(d, "12".into(), Fraction::default(), "t", "i", None);
        let v: Value = serde_json::from_slice(&page.to_json()).unwrap();
        assert_eq!(v["progress"], "12");
        assert_eq!(v["percentage"].as_f64(), Some(0.0));
        // With the titles switch on.
        let meta = Metadata {
            filename: Some("moby-dick.epub".into()),
            title: Some("Moby-Dick".into()),
            authors: None,
        };
        let with = PlaceSent::new(d, "1".into(), Fraction::default(), "t", "i", Some(meta));
        let v: Value = serde_json::from_slice(&with.to_json()).unwrap();
        assert_eq!(v["metadata"]["title"], "Moby-Dick");
        assert!(v["metadata"].get("authors").is_none());
    }

    #[test]
    fn a_place_is_read_within_its_limits() {
        let body = serde_json::json!({
            "document": "x",
            "percentage": 0.42,
            "progress": "/body/DocFragment[9]/body/p[2]/text().0",
            "device": "  Kobo\u{202E}  Libra\u{7} ",
            "device_id": "kobo-1",
            "timestamp": 1_796_999_000,
        })
        .to_string();
        let Fetched::Place(p) = read_fetch(200, body.as_bytes(), NOW) else {
            panic!("a place");
        };
        assert_eq!(p.progress, "/body/DocFragment[9]/body/p[2]/text().0");
        assert_eq!(p.fraction, Fraction::from_f64(0.42));
        assert_eq!(p.device, "Kobo Libra");
        assert_eq!(p.device_id, "kobo-1");
        assert_eq!(p.time, Some(1_796_999_000));
        // The debug form carries no text from the server.
        let shown = format!("{p:?}");
        assert!(!shown.contains("Kobo") && !shown.contains("DocFragment"));
    }

    #[test]
    fn nothing_stored_is_not_an_error() {
        for (status, body) in [
            (200, &b"{}"[..]),
            (200, br#"{"document":"x"}"#),
            (200, br#"{"percentage":null,"progress":"3"}"#),
            (200, b""),
            (200, b"  \n"),
            (404, b""),
            (404, b"<html>not found</html>"),
            (502, b""),
        ] {
            assert_eq!(
                read_fetch(status, body, NOW),
                Fetched::NothingStored,
                "{status}"
            );
        }
    }

    #[test]
    fn every_fetch_status_has_its_outcome() {
        assert_eq!(read_fetch(401, b"", NOW), Fetched::SignInRefused);
        assert_eq!(
            read_fetch(400, b"", NOW),
            Fetched::Refused(Reason::BookRefused)
        );
        assert_eq!(
            read_fetch(403, b"", NOW),
            Fetched::Refused(Reason::BookRefused)
        );
        assert_eq!(read_fetch(412, b"", NOW), Fetched::Refused(Reason::Other));
        assert_eq!(read_fetch(429, b"", NOW), Fetched::Away(Reason::TryLater));
        assert_eq!(
            read_fetch(500, b"", NOW),
            Fetched::Away(Reason::ServerFault)
        );
        assert_eq!(
            read_fetch(503, b"", NOW),
            Fetched::Away(Reason::ServerFault)
        );
        assert_eq!(read_fetch(302, b"", NOW), Fetched::Away(Reason::Other));
        assert_eq!(read_fetch(202, b"", NOW), Fetched::Away(Reason::Other));
        // A 200 that is not the protocol's JSON says nothing about the
        // book: a passing fault.
        for body in [
            &b"not json"[..],
            b"[1,2]",
            b"<html>Sign in to Wi-Fi</html>",
            b"\"text\"",
        ] {
            assert_eq!(
                read_fetch(200, body, NOW),
                Fetched::Away(Reason::Unreadable)
            );
        }
        let huge = vec![b'x'; MAX_REPLY_BYTES + 1];
        assert_eq!(read_fetch(200, &huge, NOW), Fetched::Away(Reason::TooLarge));
    }

    #[test]
    fn a_hostile_place_is_held_to_the_limits() {
        // A position string over 4,096 bytes is refused whole.
        let long = format!(
            r#"{{"percentage":0.5,"progress":"{}","device":"x"}}"#,
            "a".repeat(MAX_PROGRESS_BYTES + 1)
        );
        assert_eq!(
            read_fetch(200, long.as_bytes(), NOW),
            Fetched::Refused(Reason::Unreadable)
        );
        // A fraction above 1, a long name, a long id, a number for the
        // place, and a time far in the future.
        let body = format!(
            r#"{{"percentage":24.84,"progress":12,"device":"{}","device_id":"{}","timestamp":{}}}"#,
            "d".repeat(100),
            "i".repeat(MAX_DEVICE_ID_BYTES + 1),
            NOW + 2 * 86_400
        );
        let Fetched::Place(p) = read_fetch(200, body.as_bytes(), NOW) else {
            panic!("a place");
        };
        assert_eq!(p.fraction, None);
        assert_eq!(p.progress, "12");
        assert_eq!(p.device.chars().count(), MAX_DEVICE_CHARS);
        assert_eq!(p.device_id, "");
        assert_eq!(p.time, None);
        // Wrong types are taken as missing, not as a fault.
        let odd = br#"{"percentage":"half","progress":["x"],"device":7,"device_id":false,"timestamp":"soon"}"#;
        let Fetched::Place(p) = read_fetch(200, odd, NOW) else {
            panic!("a place");
        };
        assert_eq!(
            (p.fraction, p.progress.as_str(), p.device.as_str(), p.time),
            (None, "", "", None)
        );
    }

    #[test]
    fn every_send_status_has_its_outcome() {
        assert_eq!(
            read_send(200, br#"{"document":"x","timestamp":1796999000}"#, NOW),
            Sent::Stored {
                time: Some(1_796_999_000)
            }
        );
        assert_eq!(read_send(200, b"", NOW), Sent::Stored { time: None });
        assert_eq!(read_send(200, b"{}", NOW), Sent::Stored { time: None });
        // A captive portal's page is not a place stored.
        assert_eq!(
            read_send(200, b"<html>Sign in to Wi-Fi</html>", NOW),
            Sent::Kept(Reason::Unreadable)
        );
        assert_eq!(
            read_send(200, &vec![b'x'; MAX_REPLY_BYTES + 1], NOW),
            Sent::Kept(Reason::TooLarge)
        );
        assert_eq!(read_send(401, b"", NOW), Sent::SignInRefused);
        assert_eq!(read_send(400, b"", NOW), Sent::Final(Reason::BookRefused));
        assert_eq!(read_send(403, b"", NOW), Sent::Final(Reason::BookRefused));
        assert_eq!(read_send(404, b"", NOW), Sent::Final(Reason::NotThere));
        assert_eq!(read_send(412, b"", NOW), Sent::Final(Reason::Other));
        assert_eq!(read_send(500, b"", NOW), Sent::Kept(Reason::ServerFault));
        assert_eq!(read_send(502, b"", NOW), Sent::Kept(Reason::ServerFault));
        assert_eq!(read_send(429, b"", NOW), Sent::Kept(Reason::TryLater));
        assert_eq!(
            read_send(202, b"", NOW),
            Sent::Kept(Reason::Other),
            "200 only"
        );
        assert_eq!(read_send(201, b"", NOW), Sent::Kept(Reason::Other));
    }

    #[test]
    fn every_check_status_has_its_outcome() {
        assert_eq!(read_check(200), Checked::SignedIn);
        assert_eq!(read_check(401), Checked::Refused);
        assert_eq!(read_check(404), Checked::Failed(Reason::NotThere));
        assert_eq!(read_check(503), Checked::Failed(Reason::ServerFault));
        assert_eq!(read_check(412), Checked::Failed(Reason::Other));
    }

    #[test]
    fn every_reason_names_a_fixed_sentence() {
        for r in [
            Reason::ServerFault,
            Reason::NotThere,
            Reason::BookRefused,
            Reason::Unreadable,
            Reason::TooLarge,
            Reason::TryLater,
            Reason::Other,
        ] {
            assert!(r.message_id().starts_with("catalog-reason-"), "{r:?}");
            // The id is defined in the English catalog.
            let defined = CATALOG_FTL.lines().any(|l| {
                l.split_once(" = ")
                    .is_some_and(|(id, _)| id == r.message_id())
            });
            assert!(defined, "{} is not in catalogs.ftl", r.message_id());
        }
    }

    /// The English catalog of these messages, read at build time.
    const CATALOG_FTL: &str = include_str!("../../textweaver-lexicon/locales/en/catalogs.ftl");

    /// A small fixed generator (xorshift), so the inputs below are the
    /// same on every run and need no new dependency.
    struct Gen(u64);

    impl Gen {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }

        fn bytes(&mut self) -> Vec<u8> {
            (0..self.below(200)).map(|_| self.next() as u8).collect()
        }

        fn text(&mut self) -> String {
            const CHARS: &[char] = &[
                'a',
                '0',
                '9',
                ':',
                '-',
                '+',
                'T',
                'Z',
                '.',
                ' ',
                '/',
                '[',
                ']',
                '\u{e9}',
                '\u{20ac}',
                '\u{1f600}',
                '\u{202e}',
                '\u{ad}',
                '\u{0}',
                '\n',
                '"',
                '\\',
            ];
            (0..self.below(40))
                .map(|_| CHARS[self.below(CHARS.len())])
                .collect()
        }

        fn json(&mut self, depth: u32) -> Value {
            match self.below(if depth > 3 { 5 } else { 7 }) {
                0 => Value::Null,
                1 => Value::Bool(self.next().is_multiple_of(2)),
                2 => Value::from(self.next() as i64),
                3 => Value::from(f64::from_bits(self.next())),
                4 => Value::from(self.text()),
                5 => Value::Array((0..self.below(4)).map(|_| self.json(depth + 1)).collect()),
                _ => self.object(depth + 1),
            }
        }

        /// An object with the protocol's keys, and others, holding any
        /// shape.
        fn object(&mut self, depth: u32) -> Value {
            const KEYS: &[&str] = &[
                "percentage",
                "progress",
                "device",
                "device_id",
                "timestamp",
                "document",
                "x",
            ];
            let mut m = Map::new();
            for _ in 0..self.below(8) {
                let key = KEYS[self.below(KEYS.len())].to_owned();
                m.insert(key, self.json(depth));
            }
            Value::Object(m)
        }
    }

    /// Checks one reply through every reader, with every status worth
    /// trying; nothing may panic, and a place is within its limits.
    fn every_reader(body: &[u8]) {
        for status in [200, 201, 400, 401, 403, 404, 429, 500, 502] {
            if let Fetched::Place(p) = read_fetch(status, body, NOW) {
                assert!(p.progress.len() <= MAX_PROGRESS_BYTES);
                assert!(p.device.chars().count() <= MAX_DEVICE_CHARS);
                assert!(p.device_id.len() <= MAX_DEVICE_ID_BYTES);
                assert!(p.time.is_none_or(|t| t > 0 && t <= NOW + 86_400));
                let _ = crate::position::parse_progress(&p.progress);
            }
            let _ = read_send(status, body, NOW);
        }
    }

    #[test]
    fn no_reply_makes_the_readers_panic() {
        let valid = [
            serde_json::json!({
                "document": "x",
                "percentage": 0.42,
                "progress": "/body/DocFragment[9]/body/p[2]/text().0",
                "device": "Kobo",
                "device_id": "kobo-1",
                "timestamp": 1_796_999_000,
            })
            .to_string(),
            r#"{"document":"x","timestamp":"2026-12-11T10:22:00+01:00"}"#.to_owned(),
        ];
        for seed in [1_u64, 7, 42, 2_026, 0x9e37_79b9_7f4a_7c15] {
            let mut g = Gen(seed);
            for _ in 0..1_000 {
                every_reader(&g.bytes());
                every_reader(g.object(0).to_string().as_bytes());
                every_reader(g.json(0).to_string().as_bytes());
                let _ = server_time(&Value::from(g.text()), NOW);
                let _ = clean_device_name(&g.text());
            }
        }
        // Every truncation of a valid reply, and each with a byte changed.
        for reply in &valid {
            let b = reply.as_bytes();
            for cut in 0..=b.len() {
                every_reader(&b[..cut]);
            }
            let mut g = Gen(99);
            for _ in 0..500 {
                let mut changed = b.to_vec();
                let at = g.below(changed.len());
                changed[at] = g.next() as u8;
                every_reader(&changed);
            }
        }
    }

    #[test]
    fn non_ascii_anywhere_in_a_time_is_no_time_and_no_panic() {
        let valid = "2026-12-11T10:22:00.250+01:00";
        assert!(iso_seconds(valid).is_some());
        for extra in ['\u{e9}', '\u{20ac}', '\u{1f600}'] {
            let chars: Vec<char> = valid.chars().collect();
            for at in 0..=chars.len() {
                // Put in, and put in place of, the character at `at`.
                let mut put_in = chars.clone();
                put_in.insert(at, extra);
                let put_in: String = put_in.into_iter().collect();
                assert_eq!(iso_seconds(&put_in), None, "{put_in}");
                if at < chars.len() {
                    let mut replaced = chars.clone();
                    replaced[at] = extra;
                    let replaced: String = replaced.into_iter().collect();
                    assert_eq!(iso_seconds(&replaced), None, "{replaced}");
                }
            }
        }
        // The reviewer's cases, through a whole fetch.
        for stamp in [
            "2026-12-11T10:22:00+1\u{e9}1",
            "2026-12-11T10:22:00+1\u{20ac}",
        ] {
            let body = serde_json::json!({
                "percentage": 0.5,
                "progress": "x",
                "timestamp": stamp,
            })
            .to_string();
            let Fetched::Place(p) = read_fetch(200, body.as_bytes(), NOW) else {
                panic!("a place");
            };
            assert_eq!(p.time, None);
            assert_eq!(
                read_send(200, body.as_bytes(), NOW),
                Sent::Stored { time: None }
            );
        }
    }

    #[test]
    fn a_place_sent_names_nothing_in_its_debug_form() {
        let meta = Metadata {
            filename: Some("moby-dick.epub".into()),
            title: Some("Moby-Dick".into()),
            authors: Some("Herman Melville".into()),
        };
        let sent = PlaceSent::new(
            doc(),
            "/body/DocFragment[9]/body".into(),
            Fraction::default(),
            " \u{202e}Kobo\u{7}  Libra ",
            "kobo-1",
            Some(meta),
        );
        let shown = format!("{sent:?}");
        for secret in ["Moby", "moby", "Melville", "Kobo", "kobo-1", "DocFragment"] {
            assert!(!shown.contains(secret), "{shown}");
        }
        assert_eq!(sent.device, "Kobo Libra", "cleaned again");
        let blank = PlaceSent::new(
            doc(),
            "1".into(),
            Fraction::default(),
            "\u{200b}",
            "i",
            None,
        );
        assert_eq!(blank.device, DEFAULT_DEVICE_NAME);
    }

    #[test]
    fn the_servers_time_is_seconds_milliseconds_or_iso() {
        let t = |v: Value| server_time(&v, NOW);
        assert_eq!(t(Value::from(1_796_999_000_i64)), Some(1_796_999_000));
        assert_eq!(t(Value::from(1_796_999_000_123_i64)), Some(1_796_999_000));
        assert_eq!(t(Value::from(1_796_999_000.0)), Some(1_796_999_000));
        assert_eq!(t(Value::from(1_796_999_000.5)), None, "whole seconds");
        assert_eq!(t(Value::from(0)), None);
        assert_eq!(t(Value::from(-5)), None);
        assert_eq!(t(Value::from(NOW + 86_400)), Some(NOW + 86_400));
        assert_eq!(t(Value::from(NOW + 86_401)), None, "over a day ahead");
        assert_eq!(t(Value::from("2026-12-11T10:22:00Z")), Some(1_796_984_520));
        assert_eq!(t(Value::from("2026-12-16T10:22:00Z")), None, "days ahead");
        assert_eq!(
            t(Value::from("2026-12-11T10:22:00Z")),
            t(Value::from("2026-12-11T11:22:00.250+01:00"))
        );
        assert_eq!(
            t(Value::from("2026-12-11T10:22:00Z")),
            t(Value::from("2026-12-11 05:22:00-0500"))
        );
        assert_eq!(
            t(Value::from("2026-12-11T10:22:00")),
            t(Value::from("2026-12-11T10:22:00Z")),
            "no offset is UTC"
        );
        for bad in [
            "1796999000",
            "2026-13-01T00:00:00Z",
            "2026-02-30T00:00:00Z",
            "2026-12-01T24:00:00Z",
            "2026-12-01T10:22Z",
            "2026-12-01T10:22:00+25:00",
            "2026-12-01T10:22:00.Z",
            "2026-12-01T10:22:00 trailing",
            "2026-12-01X10:22:00Z",
            "2026-12-01T10:22:00+1:00",
            "1969-12-31T23:59:59Z",
            "",
        ] {
            assert_eq!(t(Value::from(bad)), None, "{bad}");
        }
        assert_eq!(t(Value::Null), None);
        assert_eq!(t(Value::Bool(true)), None);
    }

    #[test]
    fn the_calendar_arithmetic_is_right() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(2026, 12, 16), 20_803);
        assert_eq!(iso_seconds("2024-02-29T00:00:00Z"), Some(1_709_164_800));
        assert_eq!(iso_seconds("2023-02-29T00:00:00Z"), None);
    }

    #[test]
    fn device_names_are_cleaned_and_cut() {
        assert_eq!(clean_device_name("Kobo Libra"), "Kobo Libra");
        assert_eq!(
            clean_device_name("  Ko\u{00AD}bo\u{200B}\t\n Libra  "),
            "Kobo Libra"
        );
        assert_eq!(clean_device_name("\u{202E}evil\u{202C}"), "evil");
        assert_eq!(clean_device_name("tag\u{E0041}s"), "tags");
        assert_eq!(clean_device_name("\u{1b}[31m"), "[31m");
        assert_eq!(clean_device_name("   "), "");
        assert_eq!(clean_device_name(""), "");
        let long = clean_device_name(&"word ".repeat(20));
        assert!(long.chars().count() <= MAX_DEVICE_CHARS);
        assert!(!long.ends_with(' '));
        assert_eq!(
            clean_device_name("é".repeat(50).as_str()).chars().count(),
            40
        );
    }
}
