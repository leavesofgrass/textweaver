//! The position rules of position sync (the spec's H5, H6 and H8, as R6
//! amends them).
//!
//! - The place sent: a reflowable book's chapter as
//!   `/body/DocFragment[N]/body`
//!   ([`chapter_progress`](crate::position::chapter_progress)), a paged
//!   book's page counted from 1
//!   ([`page_progress`](crate::position::page_progress)), and for other
//!   documents the fraction alone, written `tw:0.4231`
//!   ([`fraction_progress`](crate::position::fraction_progress)) so it can
//!   never be read as a page. The fraction sent beside it is the share of
//!   the book's text before the place, cut to four decimals
//!   ([`Fraction`](crate::position::Fraction)).
//! - A place received ([`land`](crate::position::land)): the chapter it
//!   names, if this book has
//!   it; inside that chapter the fraction is used only when the string is
//!   exactly the form textweaver writes, and never moves to another
//!   chapter; a page, for a paged book; the fraction alone only when the
//!   book has no chapters to contradict it; otherwise nothing moves.
//! - Two places ([`decide`](crate::position::decide)): further on asks, behind stays silent, this
//!   computer's own place is nothing, and an older place is nothing; the
//!   server's direction setting is applied first.
//!
//! Every function is pure: it takes values and returns a decision, and the
//! app says it and acts on it.

use std::cmp::Ordering;
use std::ops::Range;

/// The prefix of textweaver's fraction-only position, `tw:0.4231`.
pub const FRACTION_PREFIX: &str = "tw:";

/// Most bytes of a position string taken from a server (R6).
pub const MAX_PROGRESS_BYTES: usize = 4_096;

/// Most chapters taken from one book's table: 100,000, far past any real
/// book; entries beyond it are not used.
pub const MAX_CHAPTERS: usize = 100_000;

/// A share of a book, from 0 to 1, kept in ten-thousandths: the protocol's
/// `percentage`, cut (never rounded up) to four decimals as KOReader cuts
/// it, so a place is never reported further on than it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fraction(u16);

impl Fraction {
    /// The whole book, 1.
    pub const WHOLE: Fraction = Fraction(10_000);

    /// The share of `total` that lies before `before`: 0 for an empty
    /// book, 1 at or past the end.
    pub fn from_share(before: usize, total: usize) -> Fraction {
        if total == 0 {
            return Fraction(0);
        }
        let q = (before.min(total) as u128 * 10_000) / total as u128;
        Fraction(q as u16)
    }

    /// A paged book's fraction: the page divided by the pages, as KOReader
    /// sends it. Page 0 or no pages give 0.
    pub fn from_page(page: u32, pages: u32) -> Fraction {
        Fraction::from_share(page as usize, pages as usize)
    }

    /// A fraction a server sent: `None` unless it is a real number from 0
    /// to 1. One above 1 is a fault of the sender and is ignored (H6).
    pub fn from_f64(f: f64) -> Option<Fraction> {
        if !f.is_finite() || !(0.0..=1.0).contains(&f) {
            return None;
        }
        // A small allowance, so 0.4231 (stored as 0.42309999...) stays
        // 4231 and is not cut to 4230.
        let q = (f * 10_000.0 + 1e-6).floor().min(10_000.0);
        Some(Fraction(q as u16))
    }

    /// The fraction as the protocol's number.
    pub fn as_f64(self) -> f64 {
        f64::from(self.0) / 10_000.0
    }

    /// The fraction in ten-thousandths, 0 to 10,000.
    pub fn ten_thousandths(self) -> u16 {
        self.0
    }

    /// Whole percent, cut: 0.4231 is 42.
    pub fn percent(self) -> u8 {
        (self.0 / 100) as u8
    }

    /// The place in a text of `total` characters this fraction points at.
    pub fn place_in(self, total: usize) -> usize {
        ((total as u128 * u128::from(self.0)) / 10_000) as usize
    }
}

/// The chapter number `N` of `/body/DocFragment[N]` for the reading-order
/// entry at `itemref`, counted from 0 among every `itemref` of the book's
/// package file, those textweaver does not read (a cover page, the
/// navigation file) included (R6).
///
/// NOT CONFIRMED against a real KOReader-family device: that `N` counts
/// every itemref, from 1, matched every example the research found, and
/// was not read in KOReader's engine. Before a release, one real position
/// from such a device is compared, for a book with a cover page in its
/// reading order (a step in the owner's test). Every place that turns an
/// itemref into `N`, or `N` into an itemref, goes through this one
/// function, so a correction is made here only.
pub fn doc_fragment_number(itemref: usize) -> Option<u32> {
    u32::try_from(itemref).ok()?.checked_add(1)
}

/// Where one reading-order entry's text begins in the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChapterStart {
    /// Its place among every itemref of the package file, counted from 0.
    pub itemref: usize,
    /// The character where its text begins.
    pub start: usize,
}

/// A reflowable book's chapter table: where each read entry of its
/// reading order begins, how many itemrefs its package file lists, and
/// how long its text is. Built by the app from the EPUB loader's table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chapters {
    starts: Vec<ChapterStart>,
    itemrefs: usize,
    text_len: usize,
}

impl Chapters {
    /// The table, made safe to use: only the first [`MAX_CHAPTERS`]
    /// entries are taken; entries past `itemrefs` are dropped, and of a
    /// repeated itemref the first is kept; starts are cut to `text_len`,
    /// and the entries are put in order of their start. In n log n time,
    /// since a book's package file can list any number of entries.
    pub fn new(starts: Vec<ChapterStart>, itemrefs: usize, text_len: usize) -> Chapters {
        // (itemref, place in the input, start): sorting by the first two
        // keeps the first of each repeated itemref in front.
        let mut kept: Vec<(usize, usize, usize)> = starts
            .into_iter()
            .take(MAX_CHAPTERS)
            .enumerate()
            .filter(|(_, s)| s.itemref < itemrefs)
            .map(|(i, s)| (s.itemref, i, s.start.min(text_len)))
            .collect();
        kept.sort_unstable();
        kept.dedup_by_key(|k| k.0);
        let mut kept: Vec<ChapterStart> = kept
            .into_iter()
            .map(|(itemref, _, start)| ChapterStart { itemref, start })
            .collect();
        kept.sort_by_key(|s| (s.start, s.itemref));
        Chapters {
            starts: kept,
            itemrefs,
            text_len,
        }
    }

    /// True when the book has no chapter.
    pub fn is_empty(&self) -> bool {
        self.starts.is_empty()
    }

    /// How many itemrefs the package file lists: the largest `N` there
    /// can be.
    pub fn itemrefs(&self) -> usize {
        self.itemrefs
    }

    /// The text's length, in characters.
    pub fn text_len(&self) -> usize {
        self.text_len
    }

    /// The chapter number `N` the character `place` is in: the last
    /// chapter beginning at or before it, or the first chapter for text
    /// before any.
    pub fn number_at(&self, place: usize) -> Option<u32> {
        let i = self.starts.partition_point(|s| s.start <= place);
        let s = self.starts.get(i.saturating_sub(1))?;
        doc_fragment_number(s.itemref)
    }

    /// The characters of chapter `N`, from its start to the next one's.
    /// `None` when the book has no such chapter.
    pub fn range(&self, number: u32) -> Option<Range<usize>> {
        let i = self
            .starts
            .iter()
            .position(|s| doc_fragment_number(s.itemref) == Some(number))?;
        let end = self
            .starts
            .get(i + 1)
            .map_or(self.text_len, |next| next.start);
        Some(self.starts[i].start..end)
    }
}

/// The place sent for a reflowable book: its chapter.
pub fn chapter_progress(number: u32) -> String {
    format!("/body/DocFragment[{number}]/body")
}

/// The place sent for a paged book: its page, counted from 1.
pub fn page_progress(page: u32) -> String {
    page.to_string()
}

/// The place sent for any other document: the fraction alone, `tw:0.4231`.
/// Other apps will not understand it, and textweaver will.
pub fn fraction_progress(f: Fraction) -> String {
    let q = f.ten_thousandths();
    format!("{FRACTION_PREFIX}{}.{:04}", q / 10_000, q % 10_000)
}

/// What a position string names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// A chapter, `DocFragment[N]`. `exact` when the string is exactly
    /// the form textweaver writes, so its fraction counts the same way.
    Chapter {
        /// `N`, counted from 1.
        number: u32,
        /// The string is exactly [`chapter_progress`]`(number)`.
        exact: bool,
    },
    /// A whole number: a page, for a book that has pages here.
    Page(u32),
    /// textweaver's fraction-only form.
    Fraction(Fraction),
    /// Anything else.
    Unknown,
}

/// Reads a position string: the chapter form in its old, newer (`[1]` on
/// every step) and bare forms, a whole number, or textweaver's own
/// fraction form. Anything longer than [`MAX_PROGRESS_BYTES`] is
/// [`Progress::Unknown`].
pub fn parse_progress(s: &str) -> Progress {
    if s.len() > MAX_PROGRESS_BYTES {
        return Progress::Unknown;
    }
    let t = s.trim();
    if let Some(number) = chapter_number(t) {
        return Progress::Chapter {
            number,
            exact: s == chapter_progress(number),
        };
    }
    if !t.is_empty() && t.len() <= 9 && t.bytes().all(|b| b.is_ascii_digit()) {
        return match t.parse::<u32>() {
            Ok(0) | Err(_) => Progress::Unknown,
            Ok(page) => Progress::Page(page),
        };
    }
    if let Some(rest) = t.strip_prefix(FRACTION_PREFIX)
        && let Some(f) = plain_decimal(rest).and_then(Fraction::from_f64)
    {
        return Progress::Fraction(f);
    }
    Progress::Unknown
}

/// `N` from `/body/DocFragment[N]` and its variants: `/body[1]/...`, a
/// deeper path after it, a `.0` offset after it, or no `/body` step.
fn chapter_number(t: &str) -> Option<u32> {
    let rest = t.strip_prefix('/').unwrap_or(t);
    let rest = match rest.strip_prefix("body") {
        Some(r) => {
            let r = r.strip_prefix("[1]").unwrap_or(r);
            r.strip_prefix('/')?
        }
        None => rest,
    };
    // No index arithmetic on the server's text: split at the bracket.
    let (digits, after) = rest.strip_prefix("DocFragment[")?.split_once(']')?;
    if digits.is_empty() || digits.len() > 9 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !(after.is_empty() || after.starts_with('/') || after.starts_with('.')) {
        return None;
    }
    match digits.parse::<u32>() {
        Ok(0) | Err(_) => None,
        Ok(n) => Some(n),
    }
}

/// A plain decimal such as `0.4231` or `1`: digits, at most one point,
/// nothing else (no sign, exponent, or words such as `inf`).
fn plain_decimal(s: &str) -> Option<f64> {
    let ok = !s.is_empty()
        && s.len() <= 16
        && s.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && s.bytes().filter(|&b| b == b'.').count() <= 1
        && s.bytes().any(|b| b.is_ascii_digit());
    if ok { s.parse().ok() } else { None }
}

/// The book a place is received into.
#[derive(Clone, Copy, Debug)]
pub enum Book<'a> {
    /// A reflowable book with its chapter table (EPUB).
    Chapters(&'a Chapters),
    /// A paged book (PDF), with its count of pages.
    Pages {
        /// How many pages it has.
        count: u32,
    },
    /// Any other document, with its text's length in characters.
    Text {
        /// The text's length.
        len: usize,
    },
}

/// Where a place received lands in this book (H6, R6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// In chapter `number`, at character `place`: the fraction's place
    /// when the string was textweaver's own and the fraction falls inside
    /// the chapter (`exact`), otherwise the chapter's start.
    Chapter {
        /// The chapter's `N`.
        number: u32,
        /// The character to move to.
        place: usize,
        /// The fraction placed it inside the chapter.
        exact: bool,
    },
    /// On this page of a paged book, counted from 1.
    Page(u32),
    /// At this character of a book with no chapters, by the fraction
    /// alone.
    Place(usize),
    /// Nowhere: nothing moves, and the app says it could not find the
    /// other device's place and stayed.
    NotFound,
}

/// Lands a place received in `book`, in the spec's order:
///
/// 1. A chapter this book has: that chapter. Inside it, the fraction is
///    used only when `progress` is exactly textweaver's form and the
///    fraction falls inside the chapter; otherwise the chapter's start.
///    A fraction never moves to another chapter.
/// 2. A whole number, for a paged book with that page: that page.
/// 3. Anything else, or a chapter or page that does not exist: the
///    fraction alone, only if the book has no chapters to contradict it;
///    otherwise [`Landing::NotFound`].
///
/// `fraction` is the server's `percentage`, already checked
/// ([`Fraction::from_f64`]); textweaver's `tw:` form carries its own.
pub fn land(progress: &str, fraction: Option<Fraction>, book: Book<'_>) -> Landing {
    let mut fraction = fraction;
    match (parse_progress(progress), book) {
        (Progress::Chapter { number, exact }, Book::Chapters(chapters)) => {
            if let Some(range) = chapters.range(number) {
                let inside = fraction
                    .filter(|_| exact)
                    .map(|f| f.place_in(chapters.text_len()))
                    .filter(|p| {
                        range.contains(p) || (*p == range.end && range.end == chapters.text_len())
                    });
                return Landing::Chapter {
                    number,
                    place: inside.unwrap_or(range.start),
                    exact: inside.is_some(),
                };
            }
        }
        (Progress::Page(page), Book::Pages { count }) if page <= count => {
            return Landing::Page(page);
        }
        (Progress::Fraction(f), _) => fraction = Some(f),
        _ => {}
    }
    // Step 4: the fraction alone, only with no chapters to contradict it.
    let Some(f) = fraction else {
        return Landing::NotFound;
    };
    match book {
        Book::Chapters(chapters) if chapters.is_empty() => {
            Landing::Place(f.place_in(chapters.text_len()))
        }
        Book::Chapters(_) => Landing::NotFound,
        Book::Text { len } => Landing::Place(f.place_in(len)),
        Book::Pages { count: 0 } => Landing::NotFound,
        Book::Pages { count } => {
            // The page whose page / pages is nearest the fraction.
            let page = (u64::from(f.ten_thousandths()) * u64::from(count) + 5_000) / 10_000;
            Landing::Page((page as u32).clamp(1, count))
        }
    }
}

/// A place in a book, to compare two: its chapter when it has one, and
/// its fraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// The chapter's `N`, for a reflowable book.
    pub chapter: Option<u32>,
    /// The share of the book before it.
    pub fraction: Fraction,
}

impl Spot {
    /// Orders two places: by chapter first when both have one, then by
    /// fraction (R6).
    pub fn order(&self, other: &Spot) -> Ordering {
        match (self.chapter, other.chapter) {
            (Some(a), Some(b)) if a != b => a.cmp(&b),
            _ => self.fraction.cmp(&other.fraction),
        }
    }
}

impl Landing {
    /// The place this landing moves to, to compare with the place here;
    /// `None` for [`Landing::NotFound`]. The fraction is where the reader
    /// would land, not what the server said, so a place at a chapter's
    /// start is compared as that start.
    pub fn spot(&self, book: Book<'_>) -> Option<Spot> {
        let total = match book {
            Book::Chapters(c) => c.text_len(),
            Book::Text { len } => len,
            Book::Pages { .. } => 0,
        };
        match *self {
            Landing::Chapter { number, place, .. } => Some(Spot {
                chapter: Some(number),
                fraction: Fraction::from_share(place, total),
            }),
            Landing::Page(page) => {
                let Book::Pages { count } = book else {
                    return None;
                };
                Some(Spot {
                    chapter: None,
                    fraction: Fraction::from_page(page, count),
                })
            }
            Landing::Place(place) => Some(Spot {
                chapter: None,
                fraction: Fraction::from_share(place, total),
            }),
            Landing::NotFound => None,
        }
    }
}

/// Which way places travel with a server (R6; the server's
/// `sync_direction`). [`decide`] applies it; nothing else here does. The
/// app must not send to a server whose direction does not
/// [`send`](Direction::sends), and must act on a received place only
/// through [`decide`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    /// Send this device's place and take the others'.
    #[default]
    Both,
    /// Take the others' places; send nothing.
    ReceiveOnly,
    /// Send this device's place; take nothing.
    SendOnly,
}

impl Direction {
    /// True when this device's place may be sent.
    pub fn sends(self) -> bool {
        self != Direction::ReceiveOnly
    }

    /// True when another device's place may be taken.
    pub fn receives(self) -> bool {
        self != Direction::SendOnly
    }
}

/// When another device's place is newer and further on
/// (`catalogs.sync_ahead`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ahead {
    /// Ask, with the chapter first.
    #[default]
    Ask,
    /// Go there, and say so.
    Always,
    /// Stay, and say nothing.
    Never,
}

/// When another device's place is newer and behind
/// (`catalogs.sync_behind`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Behind {
    /// Stay, and say nothing.
    #[default]
    Ignore,
    /// Ask, as for a place further on.
    Ask,
}

/// The settings that decide between two places.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    /// The server's direction.
    pub direction: Direction,
    /// When the other place is further on.
    pub ahead: Ahead,
    /// When the other place is behind.
    pub behind: Behind,
}

/// The place here.
#[derive(Clone, Copy, Debug)]
pub struct Here<'a> {
    /// Where the reader is.
    pub spot: Spot,
    /// When the place last moved here, in seconds since 1970: the saved
    /// position's own time.
    pub moved_at: i64,
    /// This computer's device id.
    pub device_id: &'a str,
}

/// Another device's place, from the server.
#[derive(Clone, Copy, Debug)]
pub struct Offer<'a> {
    /// Where it would land here ([`Landing::spot`]).
    pub spot: Spot,
    /// The device id it came with; empty when none.
    pub device_id: &'a str,
    /// The server's time for it, in seconds since 1970; `None` when the
    /// server gave no time textweaver can trust.
    pub time: Option<i64>,
}

/// Which way another place lies from the place here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Further on in the book.
    FurtherOn,
    /// Behind, earlier in the book.
    Behind,
}

/// Why nothing moves and nothing is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stay {
    /// The server is set to send only.
    NotReceiving,
    /// The place is this computer's own (the same device id).
    OwnPlace,
    /// The two places are the same.
    SamePlace,
    /// The other place is not newer than the place here.
    Older,
    /// Newer and behind, and the setting is to stay.
    BehindIgnored,
    /// Newer and further on, and the setting is never to go.
    NeverGo,
}

/// What to do with another device's place (H8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Nothing moves and nothing is said.
    Stay(Stay),
    /// Ask the reader, at a pause in reading aloud, with the chapter
    /// first.
    Ask(Way),
    /// Move there, and say so (always go, further on only).
    Go(Way),
}

/// Decides between the place here and another device's place:
///
/// - A server set to send only takes nothing.
/// - This computer's own place (the same device id) is nothing.
/// - The same place is nothing.
/// - Without a server time textweaver asks rather than guesses, except
///   where the answer would be silent either way: a place behind with the
///   setting to stay, or further on with the setting never to go.
/// - Newer means the server's time is later than when the place last
///   moved here; a place not newer is nothing.
/// - Newer and further on: ask (the default), always go, or never go.
/// - Newer and behind: nothing (the default), or ask.
pub fn decide(here: &Here<'_>, offer: &Offer<'_>, rules: Rules) -> Decision {
    if !rules.direction.receives() {
        return Decision::Stay(Stay::NotReceiving);
    }
    if !offer.device_id.is_empty() && offer.device_id == here.device_id {
        return Decision::Stay(Stay::OwnPlace);
    }
    let way = match offer.spot.order(&here.spot) {
        Ordering::Equal => return Decision::Stay(Stay::SamePlace),
        Ordering::Greater => Way::FurtherOn,
        Ordering::Less => Way::Behind,
    };
    let newer = offer.time.map(|t| t > here.moved_at);
    if newer == Some(false) {
        return Decision::Stay(Stay::Older);
    }
    match (way, rules.ahead, rules.behind) {
        (Way::FurtherOn, Ahead::Never, _) => Decision::Stay(Stay::NeverGo),
        (Way::FurtherOn, Ahead::Always, _) if newer == Some(true) => Decision::Go(way),
        (Way::FurtherOn, _, _) => Decision::Ask(way),
        (Way::Behind, _, Behind::Ignore) => Decision::Stay(Stay::BehindIgnored),
        (Way::Behind, _, Behind::Ask) => Decision::Ask(way),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(q: u16) -> Fraction {
        Fraction(q)
    }

    /// A book of 1,000 characters whose package file lists five itemrefs:
    /// 0 is a cover textweaver does not read, 1 starts at 0, 2 at 300,
    /// 3 is the navigation file (not read), 4 at 700.
    fn book() -> Chapters {
        Chapters::new(
            vec![
                ChapterStart {
                    itemref: 1,
                    start: 0,
                },
                ChapterStart {
                    itemref: 2,
                    start: 300,
                },
                ChapterStart {
                    itemref: 4,
                    start: 700,
                },
            ],
            5,
            1_000,
        )
    }

    #[test]
    fn n_counts_every_itemref_from_one() {
        assert_eq!(doc_fragment_number(0), Some(1));
        assert_eq!(doc_fragment_number(4), Some(5));
        let c = book();
        // The first chapter textweaver reads is N = 2: the cover is 1.
        assert_eq!(c.number_at(0), Some(2));
        assert_eq!(c.number_at(299), Some(2));
        assert_eq!(c.number_at(300), Some(3));
        assert_eq!(c.number_at(999), Some(5));
        assert_eq!(c.range(3), Some(300..700));
        assert_eq!(c.range(5), Some(700..1_000));
        assert_eq!(c.range(1), None, "the cover has no text here");
        assert_eq!(c.range(4), None, "nor the navigation file");
        assert_eq!(c.range(6), None);
    }

    #[test]
    fn the_table_is_made_safe() {
        let c = Chapters::new(
            vec![
                ChapterStart {
                    itemref: 2,
                    start: 50,
                },
                ChapterStart {
                    itemref: 0,
                    start: 0,
                },
                ChapterStart {
                    itemref: 0,
                    start: 20,
                },
                ChapterStart {
                    itemref: 9,
                    start: 10,
                },
                ChapterStart {
                    itemref: 1,
                    start: 5_000,
                },
            ],
            3,
            100,
        );
        assert_eq!(c.range(1), Some(0..50));
        assert_eq!(c.range(3), Some(50..100));
        assert_eq!(c.range(2), Some(100..100), "cut to the text's end");
        assert_eq!(c.range(10), None, "past the itemrefs");
        assert!(Chapters::new(Vec::new(), 0, 10).is_empty());
        assert_eq!(Chapters::default().number_at(0), None);
    }

    #[test]
    fn a_huge_table_is_built_quickly_and_capped() {
        // 300,000 entries, every itemref twice, in reverse: quadratic
        // work would take minutes.
        let n = 150_000;
        let starts: Vec<ChapterStart> = (0..n)
            .rev()
            .flat_map(|i| {
                [
                    ChapterStart {
                        itemref: i,
                        start: i * 10,
                    },
                    ChapterStart {
                        itemref: i,
                        start: 5,
                    },
                ]
            })
            .collect();
        let began = std::time::Instant::now();
        let c = Chapters::new(starts, n, n * 10);
        assert!(began.elapsed() < std::time::Duration::from_secs(5));
        // The first MAX_CHAPTERS entries are 50,000 itemrefs, each twice;
        // the first of each pair is kept.
        assert_eq!(c.starts.len(), MAX_CHAPTERS / 2);
        let top = u32::try_from(n).unwrap();
        assert_eq!(c.range(top), Some(1_499_990..1_500_000));
        assert_eq!(c.range(1), None, "past the cap");
    }

    #[test]
    fn fractions_are_cut_to_four_decimals() {
        assert_eq!(Fraction::from_share(4_231, 10_000), f(4_231));
        assert_eq!(Fraction::from_share(1, 3), f(3_333));
        assert_eq!(Fraction::from_share(2, 3), f(6_666), "cut, not rounded");
        assert_eq!(Fraction::from_share(5, 0), f(0));
        assert_eq!(Fraction::from_share(20, 10), Fraction::WHOLE);
        assert_eq!(Fraction::from_page(3, 4), f(7_500));
        assert_eq!(Fraction::from_f64(0.4231), Some(f(4_231)));
        assert_eq!(Fraction::from_f64(0.42319), Some(f(4_231)));
        assert_eq!(Fraction::from_f64(1.0), Some(Fraction::WHOLE));
        assert_eq!(Fraction::from_f64(0.0), Some(f(0)));
        assert_eq!(Fraction::from_f64(1.0001), None, "above 1 is ignored");
        assert_eq!(Fraction::from_f64(24.84), None);
        assert_eq!(Fraction::from_f64(-0.1), None);
        assert_eq!(Fraction::from_f64(f64::NAN), None);
        assert_eq!(Fraction::from_f64(f64::INFINITY), None);
        assert_eq!(f(4_231).as_f64(), 0.4231);
        assert_eq!(f(4_231).percent(), 42);
        assert_eq!(f(5_000).place_in(1_000), 500);
    }

    #[test]
    fn the_places_sent_are_written_in_their_forms() {
        assert_eq!(chapter_progress(9), "/body/DocFragment[9]/body");
        assert_eq!(page_progress(12), "12");
        assert_eq!(fraction_progress(f(4_231)), "tw:0.4231");
        assert_eq!(fraction_progress(f(5)), "tw:0.0005");
        assert_eq!(fraction_progress(Fraction::WHOLE), "tw:1.0000");
        // Each reads back as what it is.
        assert_eq!(
            parse_progress(&chapter_progress(9)),
            Progress::Chapter {
                number: 9,
                exact: true
            }
        );
        assert_eq!(parse_progress("12"), Progress::Page(12));
        assert_eq!(parse_progress("tw:0.4231"), Progress::Fraction(f(4_231)));
    }

    #[test]
    fn every_chapter_form_gives_the_chapter() {
        for (s, n) in [
            ("/body/DocFragment[9]/body/div/h1[1]/text().0", 9),
            ("/body/DocFragment[14]/body/div/h3[17]/text().0", 14),
            (
                "/body[1]/DocFragment[23]/body[1]/div[1]/p[4]/text()[1].0",
                23,
            ),
            ("/body/DocFragment[9]", 9),
            ("/body/DocFragment[9].0", 9),
            ("/body/DocFragment[007]/body", 7),
            ("DocFragment[3]", 3),
            ("  /body/DocFragment[9]/body  ", 9),
        ] {
            assert_eq!(
                parse_progress(s),
                Progress::Chapter {
                    number: n,
                    exact: false
                },
                "{s}"
            );
        }
    }

    #[test]
    fn other_strings_are_not_chapters_or_pages() {
        for s in [
            "",
            "/body/DocFragment[0]/body",
            "/body/DocFragment[]/body",
            "/body/DocFragment[x]/body",
            "/body/DocFragment[9]x",
            "/body/DocFragment[99999999999]/body",
            "/body/DocFragmentation[9]",
            "/head/DocFragment[9]",
            "epubcfi(/6/28!/4/2/410:0)",
            "0",
            "-3",
            "+3",
            "3.5",
            "1234567890",
            "tw:1.5",
            "tw:-0.5",
            "tw:inf",
            "tw:NaN",
            "tw:1e-3",
            "tw:",
            "tw:.",
            "TW:0.5",
            "0.4231",
            // Non-ASCII in every part of the forms.
            "/body/DocFragment[\u{e9}]/body",
            "/body/DocFragment[9\u{e9}]/body",
            "/body/DocFragment[\u{1f600}9]/body",
            "/body/DocFragment[9]\u{20ac}",
            "/b\u{f6}dy/DocFragment[9]",
            "/body/DocFr\u{e4}gment[9]",
            "/body[\u{2160}]/DocFragment[9]",
            "\u{661}\u{662}",
            "1\u{e9}",
            "tw:0.\u{e9}",
            "tw:\u{20ac}",
            "tw\u{ff1a}0.5",
        ] {
            assert_eq!(parse_progress(s), Progress::Unknown, "{s:?}");
        }
        let long = format!("/body/DocFragment[2]/body/{}", "p/".repeat(3_000));
        assert_eq!(parse_progress(&long), Progress::Unknown, "over 4,096 bytes");
    }

    #[test]
    fn a_chapter_lands_in_that_chapter() {
        let c = book();
        let b = Book::Chapters(&c);
        // textweaver's own form: the fraction, inside the chapter, is used.
        assert_eq!(
            land("/body/DocFragment[3]/body", Some(f(4_500)), b),
            Landing::Chapter {
                number: 3,
                place: 450,
                exact: true
            }
        );
        // Another device's string: the chapter's start, whatever the
        // fraction says.
        assert_eq!(
            land(
                "/body/DocFragment[3]/body/p[4]/text().12",
                Some(f(4_500)),
                b
            ),
            Landing::Chapter {
                number: 3,
                place: 300,
                exact: false
            }
        );
        // textweaver's form, but the fraction falls in another chapter:
        // the chapter wins, at its start. A fraction never changes it.
        assert_eq!(
            land("/body/DocFragment[3]/body", Some(f(9_000)), b),
            Landing::Chapter {
                number: 3,
                place: 300,
                exact: false
            }
        );
        // No fraction at all.
        assert_eq!(
            land("/body/DocFragment[5]/body", None, b),
            Landing::Chapter {
                number: 5,
                place: 700,
                exact: false
            }
        );
        // The very end of the last chapter.
        assert_eq!(
            land("/body/DocFragment[5]/body", Some(Fraction::WHOLE), b),
            Landing::Chapter {
                number: 5,
                place: 1_000,
                exact: true
            }
        );
    }

    #[test]
    fn a_missing_chapter_never_falls_back_to_the_fraction() {
        let c = book();
        let b = Book::Chapters(&c);
        for s in [
            "/body/DocFragment[1]/body",
            "/body/DocFragment[4]/body",
            "/body/DocFragment[6]/body",
            "12",
            "tw:0.5000",
            "nonsense",
        ] {
            assert_eq!(land(s, Some(f(5_000)), b), Landing::NotFound, "{s}");
        }
    }

    #[test]
    fn a_page_lands_on_that_page_of_a_paged_book() {
        let b = Book::Pages { count: 40 };
        assert_eq!(land("12", Some(f(3_000)), b), Landing::Page(12));
        assert_eq!(land("40", None, b), Landing::Page(40));
        // Past the last page: the fraction alone, since a PDF has no
        // chapters to contradict it.
        assert_eq!(land("41", Some(f(5_000)), b), Landing::Page(20));
        assert_eq!(land("41", None, b), Landing::NotFound);
        // A chapter form in a paged book: the fraction alone.
        assert_eq!(
            land("/body/DocFragment[2]/body", Some(f(2_500)), b),
            Landing::Page(10)
        );
        assert_eq!(land("x", Some(f(0)), b), Landing::Page(1));
        assert_eq!(
            land("x", Some(f(5_000)), Book::Pages { count: 0 }),
            Landing::NotFound
        );
    }

    #[test]
    fn a_whole_number_is_a_page_only_where_there_are_pages() {
        let b = Book::Text { len: 2_000 };
        assert_eq!(land("12", Some(f(2_500)), b), Landing::Place(500));
        assert_eq!(land("12", None, b), Landing::NotFound);
    }

    #[test]
    fn a_fraction_alone_lands_only_without_chapters() {
        let text = Book::Text { len: 2_000 };
        assert_eq!(land("tw:0.2500", None, text), Landing::Place(500));
        assert_eq!(land("tw:0.2500", Some(f(9_000)), text), Landing::Place(500));
        assert_eq!(land("", Some(f(5_000)), text), Landing::Place(1_000));
        assert_eq!(land("", None, text), Landing::NotFound);
        let none = Chapters::new(Vec::new(), 2, 800);
        assert_eq!(
            land(
                "/body/DocFragment[1]/body",
                Some(f(5_000)),
                Book::Chapters(&none)
            ),
            Landing::Place(400)
        );
    }

    #[test]
    fn a_landing_compares_as_where_it_lands() {
        let c = book();
        let b = Book::Chapters(&c);
        let at_start = land("/body/DocFragment[3]/body/p", Some(f(6_000)), b);
        assert_eq!(
            at_start.spot(b),
            Some(Spot {
                chapter: Some(3),
                fraction: f(3_000)
            })
        );
        assert_eq!(Landing::NotFound.spot(b), None);
        let pages = Book::Pages { count: 4 };
        assert_eq!(
            Landing::Page(3).spot(pages),
            Some(Spot {
                chapter: None,
                fraction: f(7_500)
            })
        );
        assert_eq!(Landing::Page(3).spot(b), None);
        assert_eq!(
            Landing::Place(500).spot(Book::Text { len: 1_000 }),
            Some(Spot {
                chapter: None,
                fraction: f(5_000)
            })
        );
    }

    #[test]
    fn the_chapter_is_compared_before_the_fraction() {
        let a = Spot {
            chapter: Some(4),
            fraction: f(9_000),
        };
        let b = Spot {
            chapter: Some(5),
            fraction: f(1_000),
        };
        assert_eq!(b.order(&a), Ordering::Greater);
        let c = Spot {
            chapter: Some(5),
            fraction: f(2_000),
        };
        assert_eq!(c.order(&b), Ordering::Greater);
        let plain = Spot {
            chapter: None,
            fraction: f(2_000),
        };
        assert_eq!(plain.order(&c), Ordering::Equal);
    }

    const HERE_ID: &str = "0123456789abcdef0123456789abcdef";

    fn here(chapter: u32, q: u16) -> Here<'static> {
        Here {
            spot: Spot {
                chapter: Some(chapter),
                fraction: f(q),
            },
            moved_at: 1_000,
            device_id: HERE_ID,
        }
    }

    fn offer(chapter: u32, q: u16, time: Option<i64>) -> Offer<'static> {
        Offer {
            spot: Spot {
                chapter: Some(chapter),
                fraction: f(q),
            },
            device_id: "kobo-1",
            time,
        }
    }

    #[test]
    fn newer_and_further_on_asks_by_default() {
        let d = decide(
            &here(4, 2_000),
            &offer(9, 4_200, Some(2_000)),
            Rules::default(),
        );
        assert_eq!(d, Decision::Ask(Way::FurtherOn));
    }

    #[test]
    fn newer_and_behind_stays_silent_by_default() {
        let d = decide(
            &here(9, 4_200),
            &offer(4, 2_000, Some(2_000)),
            Rules::default(),
        );
        assert_eq!(d, Decision::Stay(Stay::BehindIgnored));
        let ask = Rules {
            behind: Behind::Ask,
            ..Rules::default()
        };
        let d = decide(&here(9, 4_200), &offer(4, 2_000, Some(2_000)), ask);
        assert_eq!(d, Decision::Ask(Way::Behind));
    }

    #[test]
    fn the_ahead_setting_is_followed() {
        let always = Rules {
            ahead: Ahead::Always,
            ..Rules::default()
        };
        let never = Rules {
            ahead: Ahead::Never,
            ..Rules::default()
        };
        let o = offer(9, 4_200, Some(2_000));
        assert_eq!(
            decide(&here(4, 0), &o, always),
            Decision::Go(Way::FurtherOn)
        );
        assert_eq!(
            decide(&here(4, 0), &o, never),
            Decision::Stay(Stay::NeverGo)
        );
    }

    #[test]
    fn this_computers_own_place_is_nothing() {
        let mut o = offer(9, 4_200, Some(2_000));
        o.device_id = HERE_ID;
        assert_eq!(
            decide(&here(4, 0), &o, Rules::default()),
            Decision::Stay(Stay::OwnPlace)
        );
        // An empty id is never taken as this computer's.
        o.device_id = "";
        let h = Here {
            device_id: "",
            ..here(4, 0)
        };
        assert_eq!(
            decide(&h, &o, Rules::default()),
            Decision::Ask(Way::FurtherOn)
        );
    }

    #[test]
    fn an_older_place_is_nothing() {
        for time in [Some(1_000), Some(999), Some(0)] {
            let d = decide(&here(4, 0), &offer(9, 4_200, time), Rules::default());
            assert_eq!(d, Decision::Stay(Stay::Older), "{time:?}");
        }
    }

    #[test]
    fn the_same_place_is_nothing() {
        let d = decide(
            &here(9, 4_200),
            &offer(9, 4_200, Some(2_000)),
            Rules::default(),
        );
        assert_eq!(d, Decision::Stay(Stay::SamePlace));
    }

    #[test]
    fn without_a_server_time_textweaver_asks_rather_than_guesses() {
        let always = Rules {
            ahead: Ahead::Always,
            ..Rules::default()
        };
        // Further on: asked, even when the setting is to always go.
        for rules in [Rules::default(), always] {
            let d = decide(&here(4, 0), &offer(9, 4_200, None), rules);
            assert_eq!(d, Decision::Ask(Way::FurtherOn));
        }
        // Behind with the setting to stay: silent whether newer or not.
        let d = decide(&here(9, 4_200), &offer(4, 0, None), Rules::default());
        assert_eq!(d, Decision::Stay(Stay::BehindIgnored));
        let ask = Rules {
            behind: Behind::Ask,
            ..Rules::default()
        };
        assert_eq!(
            decide(&here(9, 4_200), &offer(4, 0, None), ask),
            Decision::Ask(Way::Behind)
        );
    }

    /// A small fixed generator (xorshift), so the strings below are the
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

        /// A string of pieces that look like a position, with non-ASCII,
        /// control and hidden characters in any place.
        fn progress(&mut self) -> String {
            const PIECES: &[&str] = &[
                "/body",
                "/body[1]",
                "/DocFragment[",
                "DocFragment[",
                "]",
                "[1]",
                "/",
                ".",
                "0",
                "1",
                "9",
                "42",
                "99999999999",
                "tw:",
                "0.",
                "4231",
                "text()",
                "-",
                "+",
                " ",
                "\u{e9}",
                "\u{20ac}",
                "\u{1f600}",
                "\u{202e}",
                "\u{ad}",
                "\u{0}",
                "\n",
                "]\u{e9}",
                "[\u{e9}",
                "\u{e9}]",
            ];
            let mut s = String::new();
            for _ in 0..self.below(12) {
                s.push_str(PIECES[self.below(PIECES.len())]);
            }
            s
        }
    }

    #[test]
    fn no_position_string_makes_the_rules_panic() {
        let c = book();
        let empty = Chapters::default();
        let books = [
            Book::Chapters(&c),
            Book::Chapters(&empty),
            Book::Pages { count: 40 },
            Book::Pages { count: 0 },
            Book::Text { len: 0 },
            Book::Text { len: 1_000 },
        ];
        for seed in [1_u64, 7, 42, 2_026, 0x9e37_79b9_7f4a_7c15] {
            let mut g = Gen(seed);
            for _ in 0..3_000 {
                let s = g.progress();
                let fraction = Fraction::from_f64(g.below(10_002) as f64 / 10_000.0);
                let _ = parse_progress(&s);
                for book in books {
                    let landing = land(&s, fraction, book);
                    if let Landing::Chapter { number, place, .. } = landing {
                        let Book::Chapters(ch) = book else {
                            panic!("a chapter in a book without chapters");
                        };
                        assert!(ch.range(number).is_some_and(|r| r.start <= place));
                        assert!(place <= ch.text_len());
                    }
                    let _ = landing.spot(book);
                }
            }
        }
    }

    #[test]
    fn the_direction_is_applied_first() {
        let send_only = Rules {
            direction: Direction::SendOnly,
            ..Rules::default()
        };
        let d = decide(&here(4, 0), &offer(9, 4_200, Some(2_000)), send_only);
        assert_eq!(d, Decision::Stay(Stay::NotReceiving));
        let receive_only = Rules {
            direction: Direction::ReceiveOnly,
            ..Rules::default()
        };
        let d = decide(&here(4, 0), &offer(9, 4_200, Some(2_000)), receive_only);
        assert_eq!(d, Decision::Ask(Way::FurtherOn));
        assert!(Direction::Both.sends() && Direction::Both.receives());
        assert!(!Direction::ReceiveOnly.sends() && Direction::ReceiveOnly.receives());
        assert!(Direction::SendOnly.sends() && !Direction::SendOnly.receives());
    }
}
