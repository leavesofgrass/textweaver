//! The catalog model both readers fill (the spec's Part C, with R1, R2,
//! R5, R7 and R8).
//!
//! A [`Page`] is one answer of a catalog: its title, its own links (start,
//! up, next, search, sorting), its facets and its entries. An [`Entry`] is
//! either a level to enter or a book, decided by its links alone: an entry
//! with at least one book link is a book, any other is a level (C3).
//!
//! Every address in the model is a [`SecretLink`]: resolved against the
//! page it came from, `http` or `https` only (R1), and, for a server whose
//! address holds a key, kept as the part after that secret prefix (R2), so
//! nothing stored or shown from the model can hold the key.
//!
//! Every string a server supplies goes through one cleaner,
//! [`clean_text`]: control and invisible characters out, white space made
//! single spaces, and a length cap (R7). Rows wrap a title in another
//! writing direction in an isolate ([`isolate`]), so the punctuation around
//! it keeps its order on a Braille display.

use std::fmt;

use url::Url;

use crate::search::SearchTarget;

/// The most bytes of one catalog page read (the spec's B1): 8 MiB. A
/// longer answer is refused before any parsing.
pub const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;

/// The most rows one page gives (R5): 5,000. Rows past it are dropped and
/// [`Page::truncated`] is set.
pub const MAX_ROWS: usize = 5_000;

/// The deepest nesting read, of XML elements or of JSON arrays and
/// objects. A catalog needs a dozen; a deeper page is refused, so the
/// parsers never recurse without bound.
pub const MAX_DEPTH: usize = 64;

/// The most characters of a title, name or other short string kept from a
/// server. The whole title is in Details; a row shows [`ROW_TITLE_MAX`].
pub const TEXT_MAX: usize = 1_024;

/// The most characters of a summary kept (R7): 4,000.
pub const SUMMARY_MAX: usize = 4_000;

/// The most characters of a title shown in a row (R7): 120.
pub const ROW_TITLE_MAX: usize = 120;

/// The most characters of one author's name shown in a row.
pub const ROW_NAME_MAX: usize = 60;

/// The most bytes of one address, before and after resolving. A longer
/// link is dropped.
pub const ADDRESS_MAX: usize = 8_192;

/// The most links kept for one entry.
pub const MAX_ENTRY_LINKS: usize = 64;

/// The most links kept for the page itself (facets not counted).
pub const MAX_PAGE_LINKS: usize = 256;

/// The most authors, contributors or subjects kept for one entry.
pub const MAX_NAMES: usize = 32;

/// The most facets kept for one page, over all groups.
pub const MAX_FACETS: usize = 500;

/// The most levels of nested indirect acquisition read (OPDS 1's
/// `opds:indirectAcquisition`, OPDS 2's `indirectAcquisition`).
pub const MAX_INDIRECT: usize = 4;

/// The most characters of a date kept, in the loose forms servers send.
pub const DATE_MAX: usize = 64;

/// Why a page could not be read. Each is textweaver's own fixed sentence;
/// none holds anything the server sent, so an error can be shown or
/// logged as it is. The app maps them to the catalog messages:
/// [`CatalogError::TooLarge`] to `catalog-reason-too-large`, a web page to
/// `catalog-not-a-catalog`, another kind to `catalog-not-a-catalog-other`,
/// the rest to `catalog-reason-unreadable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CatalogError {
    /// The answer is longer than [`MAX_PAGE_BYTES`], or has more parts
    /// than the XML reader allows.
    #[error("the answer is over the size limit of a catalog page")]
    TooLarge,
    /// The answer is not a catalog; what it is instead.
    #[error("the answer is not a catalog")]
    NotACatalog(NotCatalog),
    /// The XML declares a document type. A catalog never needs one, and
    /// refusing it closes entity attacks without relying on the parser.
    #[error("the catalog declares a document type, which textweaver refuses")]
    DocumentType,
    /// Elements, arrays or objects nest deeper than [`MAX_DEPTH`].
    #[error("the catalog nests deeper than textweaver reads")]
    TooDeep,
    /// The answer is broken XML or JSON, or not UTF-8 text.
    #[error("the catalog could not be read")]
    Unreadable,
    /// The page's own address is not an `http` or `https` address.
    #[error("the page's address is not a web address")]
    BadAddress,
}

/// What came instead of a catalog, decided from the content (C2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotCatalog {
    /// Nothing, or only white space.
    Empty,
    /// A web page: "This address is a web page, not a catalog."
    WebPage,
    /// An OPDS authentication document: the library sign-in textweaver
    /// does not have yet (B2). The app says `catalog-library-sign-in`.
    LibrarySignIn,
    /// XML that is neither an Atom feed nor an entry.
    OtherXml,
    /// JSON that is not an OPDS 2 feed or publication.
    OtherJson,
    /// A PDF file.
    Pdf,
    /// A ZIP archive, such as a book itself.
    Archive,
    /// Anything else.
    Other,
}

/// Which kind of catalog a page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CatalogKind {
    /// OPDS 1, Atom XML.
    Xml,
    /// OPDS 2, JSON.
    Json,
}

/// Decides the kind of an answer from its first bytes after white space,
/// never from its header (C2): `<` is XML, `{` is JSON. A web page is told
/// apart from XML here, by an HTML document type or an `html` element
/// first.
pub fn sniff(bytes: &[u8]) -> Result<CatalogKind, CatalogError> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let rest = &bytes[start..];
    let not = |k| Err(CatalogError::NotACatalog(k));
    match rest.first() {
        None => not(NotCatalog::Empty),
        Some(b'<') => {
            if looks_like_html(rest) {
                not(NotCatalog::WebPage)
            } else {
                Ok(CatalogKind::Xml)
            }
        }
        Some(b'{') => Ok(CatalogKind::Json),
        Some(b'[') => not(NotCatalog::OtherJson),
        Some(_) if rest.starts_with(b"%PDF") => not(NotCatalog::Pdf),
        Some(_) if rest.starts_with(b"PK\x03\x04") => not(NotCatalog::Archive),
        Some(_) => not(NotCatalog::Other),
    }
}

/// Whether markup starting with `<` is a web page: after any XML
/// declaration, comments and processing instructions, the first thing is
/// an HTML document type or an `html` (or `head`, `body`) element.
fn looks_like_html(text: &[u8]) -> bool {
    let mut rest = text;
    loop {
        let start = rest
            .iter()
            .position(|b| !b.is_ascii_whitespace())
            .unwrap_or(rest.len());
        rest = &rest[start..];
        let skip_to = |rest: &[u8], end: &[u8]| -> Option<usize> {
            rest.windows(end.len())
                .position(|w| w == end)
                .map(|p| p + end.len())
        };
        if rest.starts_with(b"<?") {
            match skip_to(rest, b"?>") {
                Some(n) => rest = &rest[n..],
                None => return false,
            }
        } else if rest.starts_with(b"<!--") {
            match skip_to(rest, b"-->") {
                Some(n) => rest = &rest[n..],
                None => return false,
            }
        } else {
            break;
        }
    }
    let head: Vec<u8> = rest.iter().take(16).map(u8::to_ascii_lowercase).collect();
    let starts = |p: &[u8]| {
        head.starts_with(p)
            && head
                .get(p.len())
                .is_none_or(|c| c.is_ascii_whitespace() || *c == b'>' || *c == b'/')
    };
    starts(b"<!doctype html") || starts(b"<html") || starts(b"<head") || starts(b"<body")
}

/// Reads one catalog page of either kind into the model. `media_type` is
/// the answer's header, used only to tell a publication from a feed when
/// the content leaves it open (C2). The kind comes from the content.
pub fn parse_page(
    bytes: &[u8],
    context: &Context<'_>,
    media_type: Option<&str>,
) -> Result<Page, CatalogError> {
    if bytes.len() > MAX_PAGE_BYTES {
        return Err(CatalogError::TooLarge);
    }
    match sniff(bytes)? {
        CatalogKind::Xml => crate::opds1::parse(bytes, context),
        CatalogKind::Json => crate::opds2::parse(bytes, context, media_type),
    }
}

// ---------------------------------------------------------------------------
// Addresses: the secret prefix and the stored link.
// ---------------------------------------------------------------------------

/// The secret prefix of a server whose address holds a key (R2): the
/// catalog address up to and including the key, such as Kavita's
/// `https://books.example/api/opds/KEY`. It is held in memory only, never
/// printed: `Debug` says "hidden".
#[derive(Clone, PartialEq, Eq)]
pub struct SecretPrefix {
    /// The address, as the URL library writes it, with no trailing slash,
    /// query or fragment.
    prefix: String,
    /// The last segment of its path: the key itself.
    key: String,
}

impl SecretPrefix {
    /// The prefix of a secret `address`: an `http` or `https` address
    /// whose path ends in the key. A query and a fragment are dropped, as
    /// is a trailing slash. `None` for an address that is not a web
    /// address or has no path to hold a key.
    pub fn new(address: &str) -> Option<Self> {
        if !address_text_ok(address) {
            return None;
        }
        let mut url = Url::parse(address.trim()).ok()?;
        if !web_scheme(&url) || url.host_str().is_none() {
            return None;
        }
        url.set_query(None);
        url.set_fragment(None);
        let mut prefix = url.as_str().to_owned();
        while prefix.ends_with('/') {
            prefix.pop();
        }
        let key = url
            .path_segments()?
            .rev()
            .find(|s| !s.is_empty())?
            .to_owned();
        Some(Self { prefix, key })
    }

    /// The host name of the address, the only part ever shown (B2).
    pub fn host(&self) -> Option<String> {
        Url::parse(&self.prefix)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
    }

    /// Whether `text` holds the key anywhere.
    fn holds_key(&self, text: &str) -> bool {
        !self.key.is_empty() && text.contains(&self.key)
    }

    /// `text` with every occurrence of the key replaced by `~`, for strings
    /// from a server that is not an address (an entry's id may be an
    /// address holding the key). Keys shorter than six characters are left
    /// alone, so a common word is never cut out of a title.
    fn scrub(&self, text: String) -> String {
        if self.key.chars().count() >= 6 && text.contains(&self.key) {
            text.replace(&self.key, "~")
        } else {
            text
        }
    }
}

impl fmt::Debug for SecretPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretPrefix(hidden)")
    }
}

/// One address from a catalog, in the only form textweaver stores or shows
/// (R2). For a server with a secret address, a link under the secret
/// prefix is kept as the part after it (`/series/3`), and the prefix is
/// put back only at the moment of a request ([`SecretLink::address`]).
/// Any other link is a plain `http` or `https` address.
///
/// A link is always checked (R1): resolved against its page, `http` or
/// `https` only, no control or invisible characters, no backslash, no
/// user name or password in it, and at most [`ADDRESS_MAX`] bytes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SecretLink {
    under_secret: bool,
    text: String,
}

/// The mark that starts the stored form of a link under a secret prefix,
/// in [`SecretLink::stored`].
const STORED_SECRET: &str = "secret:";

impl SecretLink {
    /// The link in its stored form: a plain address, or `secret:` and the
    /// part after the secret prefix. Safe to save in the trail, the
    /// new-book hashes and the download record: it never holds the key.
    pub fn stored(&self) -> String {
        if self.under_secret {
            format!("{STORED_SECRET}{}", self.text)
        } else {
            self.text.clone()
        }
    }

    /// A link read back from [`SecretLink::stored`], checked again as if
    /// it came from a server. `None` when it does not pass.
    pub fn from_stored(stored: &str) -> Option<Self> {
        if let Some(rest) = stored.strip_prefix(STORED_SECRET) {
            secret_rest_ok(rest).then(|| Self {
                under_secret: true,
                text: rest.to_owned(),
            })
        } else {
            plain_link(stored)
        }
    }

    /// Whether the link is under its server's secret prefix.
    pub fn is_under_secret(&self) -> bool {
        self.under_secret
    }

    /// The whole address, for a request only: the secret prefix put back
    /// for a link under it. `None` for a link under a secret prefix when
    /// none is given, or when the joined address does not pass the checks.
    pub fn address(&self, secret: Option<&SecretPrefix>) -> Option<String> {
        if !self.under_secret {
            return Some(self.text.clone());
        }
        let secret = secret?;
        let whole = format!("{}{}", secret.prefix, self.text);
        let url = Url::parse(&whole).ok()?;
        web_scheme(&url).then(|| url.as_str().to_owned())
    }

    /// The host name to show for the link, when it is a plain address. A
    /// link under a secret prefix has its server's host, which the app
    /// knows ([`SecretPrefix::host`]).
    pub fn host(&self) -> Option<String> {
        if self.under_secret {
            return None;
        }
        Url::parse(&self.text)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
    }

    /// The scheme of a plain link, `http` or `https`.
    pub fn is_https(&self) -> Option<bool> {
        if self.under_secret {
            return None;
        }
        Url::parse(&self.text).ok().map(|u| u.scheme() == "https")
    }

    /// A link built by a module of this crate from text already checked.
    pub(crate) fn from_parts(under_secret: bool, text: String) -> Option<Self> {
        if under_secret {
            secret_rest_ok(&text).then_some(Self { under_secret, text })
        } else {
            plain_link(&text)
        }
    }

    /// The text after the secret prefix, or the whole address.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }
}

/// Whether `url` is `http` or `https`.
fn web_scheme(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

/// Whether raw address text from a server may be read at all: not too
/// long, and no control character, invisible character or backslash. The
/// URL library drops tabs and line breaks by itself, so this runs first.
fn address_text_ok(text: &str) -> bool {
    text.len() <= ADDRESS_MAX
        && !text
            .chars()
            .any(|c| c.is_control() || is_invisible(c) || c == '\\')
}

/// A plain, absolute `http` or `https` address with a host, no user name
/// or password, and nothing [`address_text_ok`] refuses.
fn plain_link(text: &str) -> Option<SecretLink> {
    if !address_text_ok(text) {
        return None;
    }
    let url = Url::parse(text).ok()?;
    url_ok(&url).then(|| SecretLink {
        under_secret: false,
        text: url.as_str().to_owned(),
    })
}

/// Whether a parsed address may be kept: `http` or `https`, a host, no
/// user name or password, and not too long.
fn url_ok(url: &Url) -> bool {
    web_scheme(url)
        && url.host_str().is_some_and(|h| !h.is_empty())
        && url.username().is_empty()
        && url.password().is_none()
        && url.as_str().len() <= ADDRESS_MAX
}

/// Whether text after a secret prefix may be kept: empty, or starting with
/// `/`, `?` or `#`, and nothing [`address_text_ok`] refuses.
fn secret_rest_ok(rest: &str) -> bool {
    (rest.is_empty() || rest.starts_with(['/', '?', '#'])) && address_text_ok(rest)
}

// ---------------------------------------------------------------------------
// The reading context.
// ---------------------------------------------------------------------------

/// What a reader needs to know about the page being read: the address it
/// finally came from, which relative links resolve against (C3), and the
/// server's secret prefix, if its address holds a key (R2). It holds the
/// secret, so it has no `Debug` that shows it.
pub struct Context<'a> {
    page: Url,
    secret: Option<&'a SecretPrefix>,
}

impl fmt::Debug for Context<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Context(hidden)")
    }
}

/// The marker standing for a template variable while a template link is
/// resolved; see [`Context::template_link`].
const SLOT: &str = "zqtwslotq";

impl<'a> Context<'a> {
    /// The context of a page fetched from `page_address` (after any
    /// redirects), of a server with the given secret prefix, if any.
    pub fn new(page_address: &str, secret: Option<&'a SecretPrefix>) -> Result<Self, CatalogError> {
        if !address_text_ok(page_address) {
            return Err(CatalogError::BadAddress);
        }
        let page = Url::parse(page_address.trim()).map_err(|_| CatalogError::BadAddress)?;
        if !web_scheme(&page) || page.host_str().is_none() {
            return Err(CatalogError::BadAddress);
        }
        Ok(Self { page, secret })
    }

    /// The page's own address as a stored link.
    pub fn page_link(&self) -> Option<SecretLink> {
        self.stored_form(self.page.clone())
    }

    /// A link from the page, resolved against it and checked (R1, R2).
    /// `None` when it does not pass: another scheme (`file:`, `data:`,
    /// `javascript:`, a drive letter), a control or invisible character, a
    /// backslash (a network share path), a user name or password, too
    /// long, or holding the secret key outside the secret prefix.
    pub fn link(&self, href: &str) -> Option<SecretLink> {
        let href = href.trim_matches(|c: char| c == ' ');
        if href.is_empty() || !address_text_ok(href) {
            return None;
        }
        let url = self.page.join(href).ok()?;
        self.stored_form(url)
    }

    /// A template link (`search?q={searchTerms}`, `search{?query}`),
    /// resolved like [`Context::link`] with its variables kept as written.
    /// The URL library would percent-encode the braces in a path, so each
    /// variable stands in as a marker while the link is resolved.
    pub(crate) fn template_link(&self, href: &str) -> Option<SecretLink> {
        let href = href.trim_matches(|c: char| c == ' ');
        if href.is_empty() || !address_text_ok(href) || href.contains(SLOT) {
            return None;
        }
        let mut vars = Vec::new();
        let mut marked = String::with_capacity(href.len());
        let mut rest = href;
        while let Some(open) = rest.find('{') {
            let close = rest[open..].find('}')? + open;
            let var = &rest[open..=close];
            if var.len() > 128 || var[1..var.len() - 1].contains('{') {
                return None;
            }
            marked.push_str(&rest[..open]);
            marked.push_str(&format!("{SLOT}{}{SLOT}", vars.len()));
            vars.push(var.to_owned());
            rest = &rest[close + 1..];
        }
        if rest.contains('}') {
            return None;
        }
        marked.push_str(rest);
        let url = self.page.join(&marked).ok()?;
        let link = self.stored_form(url)?;
        let mut text = link.text.clone();
        for (i, var) in vars.iter().enumerate() {
            let marker = format!("{SLOT}{i}{SLOT}");
            if text.matches(&marker).count() != 1 {
                return None;
            }
            text = text.replace(&marker, var);
        }
        Some(SecretLink {
            under_secret: link.under_secret,
            text,
        })
    }

    /// A resolved address in its stored form, or `None` when it fails the
    /// checks or holds the key outside the secret prefix.
    fn stored_form(&self, url: Url) -> Option<SecretLink> {
        if !url_ok(&url) {
            return None;
        }
        let whole = url.as_str();
        if let Some(secret) = self.secret {
            if let Some(rest) = whole.strip_prefix(secret.prefix.as_str())
                && secret_rest_ok(rest)
            {
                return Some(SecretLink {
                    under_secret: true,
                    text: rest.to_owned(),
                });
            }
            if secret.holds_key(whole) {
                return None;
            }
        }
        Some(SecretLink {
            under_secret: false,
            text: whole.to_owned(),
        })
    }

    /// A short string from the server, cleaned ([`clean_text`]) to at most
    /// [`TEXT_MAX`] characters, with the secret key scrubbed.
    pub(crate) fn text(&self, s: &str) -> String {
        self.limited(s, TEXT_MAX)
    }

    /// A string cleaned to at most `max` characters, with the key scrubbed.
    pub(crate) fn limited(&self, s: &str, max: usize) -> String {
        let clean = clean_text(s, max);
        match self.secret {
            Some(secret) => secret.scrub(clean),
            None => clean,
        }
    }

    /// A summary: markup reduced to plain text when `markup`, cleaned to at
    /// most [`SUMMARY_MAX`] characters, the key scrubbed.
    pub(crate) fn summary(&self, s: &str, markup: bool) -> String {
        if markup {
            self.limited(&strip_markup(s), SUMMARY_MAX)
        } else {
            self.limited(s, SUMMARY_MAX)
        }
    }

    /// An optional cleaned string, `None` when nothing is left.
    pub(crate) fn opt_text(&self, s: Option<&str>, max: usize) -> Option<String> {
        let t = self.limited(s?, max);
        (!t.is_empty()).then_some(t)
    }
}

// ---------------------------------------------------------------------------
// The cleaner (R7).
// ---------------------------------------------------------------------------

/// Whether `c` is an invisible character a server's text must not carry:
/// direction marks, embeddings, overrides and isolates; zero-width
/// characters and the word joiner; the soft hyphen; the byte order mark;
/// variation selectors; interlinear annotation marks; Hangul fillers;
/// Mongolian variation selectors; and the tag characters. The cleaner
/// removes them, and an address holding one is refused.
pub fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00ad}'
            | '\u{034f}'
            | '\u{061c}'
            | '\u{115f}'
            | '\u{1160}'
            | '\u{17b4}'
            | '\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff9}'..='\u{fffb}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// The one cleaner for every string a server supplies (R7): invisible
/// characters ([`is_invisible`]) removed, control characters and runs of
/// white space made one space, trimmed, and cut to at most `max`
/// characters. Built on the live sources' cleaner (`clean_live_text` in
/// `textweaver-store`) and extended with the soft hyphen, the word joiner,
/// the tag characters and the other invisible characters.
pub fn clean_text(s: &str, max: usize) -> String {
    let mut out = String::with_capacity(s.len().min(max.saturating_mul(4)));
    let mut space = false;
    let mut n = 0usize;
    for c in s.chars() {
        if is_invisible(c) {
            continue;
        }
        if c.is_whitespace() || c.is_control() {
            space = !out.is_empty();
            continue;
        }
        if n >= max {
            break;
        }
        if space {
            if n + 1 >= max {
                break;
            }
            out.push(' ');
            space = false;
            n += 1;
        }
        out.push(c);
        n += 1;
    }
    out
}

/// `s` cut to at most `max` characters at a word boundary where one is
/// near, for a row. Text already cleaned.
pub fn cut(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let head: String = s.chars().take(max).collect();
    match head.rfind(' ') {
        Some(p) if head[..p].chars().count() >= max / 2 => head[..p].trim_end().to_owned(),
        _ => head,
    }
}

/// Whether `c` is a strong right-to-left letter (Hebrew, Arabic, Syriac,
/// Thaana, N'Ko and the other scripts written that way).
fn is_rtl(c: char) -> bool {
    matches!(
        c,
        '\u{0590}'..='\u{08ff}'
            | '\u{fb1d}'..='\u{fdff}'
            | '\u{fe70}'..='\u{fefe}'
            | '\u{10800}'..='\u{10fff}'
            | '\u{1e800}'..='\u{1efff}'
    )
}

/// `s` wrapped in a first-strong isolate when it holds right-to-left
/// letters (R7), so the punctuation of the row around it keeps its order.
/// Text with none comes back as it is, with no invisible marks added.
pub fn isolate(s: &str) -> String {
    if s.chars().any(is_rtl) {
        format!("\u{2068}{s}\u{2069}")
    } else {
        s.to_owned()
    }
}

/// Markup reduced to plain text: tags removed (the content of `script` and
/// `style` with them), block tags and line breaks made spaces, and the
/// common character references decoded. The result still goes through
/// [`clean_text`].
pub fn strip_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if c == '<' {
            if let Some(end) = tag_end(rest) {
                let tag = &rest[1..end];
                let name: String = tag
                    .trim_start_matches('/')
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect::<String>()
                    .to_ascii_lowercase();
                rest = &rest[end + 1..];
                if !tag.starts_with('/') && (name == "script" || name == "style") {
                    let close = format!("</{name}");
                    let lower = rest.to_ascii_lowercase();
                    rest = match lower.find(&close) {
                        Some(p) => match tag_end(&rest[p..]) {
                            Some(e) => &rest[p + e + 1..],
                            None => "",
                        },
                        None => "",
                    };
                } else if BLOCK_TAGS.contains(&name.as_str()) {
                    out.push(' ');
                }
                continue;
            }
        } else if c == '&'
            && let Some((decoded, used)) = char_reference(rest)
        {
            out.push(decoded);
            rest = &rest[used..];
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// Tags that end a line of text when markup is reduced.
const BLOCK_TAGS: [&str; 24] = [
    "p",
    "br",
    "div",
    "li",
    "ul",
    "ol",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "tr",
    "td",
    "th",
    "table",
    "blockquote",
    "dd",
    "dt",
    "dl",
    "hr",
    "section",
    "article",
    "pre",
];

/// The byte index of the `>` closing a tag that starts at `s[0] == '<'`,
/// skipping quoted attribute values. `None` when `<` starts no tag.
fn tag_end(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let next = *b.get(1)?;
    if !(next.is_ascii_alphabetic() || next == b'/' || next == b'!' || next == b'?') {
        return None;
    }
    let mut quote = None;
    for (i, &c) in b.iter().enumerate().skip(1) {
        match (quote, c) {
            (None, b'"' | b'\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, b'>') => return Some(i),
            _ => {}
        }
    }
    None
}

/// A character reference at the start of `s` (`&amp;`, `&#233;`,
/// `&#xE9;`), with the bytes it used. `None` when it is not one.
fn char_reference(s: &str) -> Option<(char, usize)> {
    let end = s.char_indices().take(12).find(|&(_, c)| c == ';')?.0;
    let body = &s[1..end];
    let c = if let Some(num) = body.strip_prefix('#') {
        let n = match num.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => num.parse::<u32>().ok()?,
        };
        char::from_u32(n)?
    } else {
        match body {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            "nbsp" => ' ',
            "ndash" => '\u{2013}',
            "mdash" => '\u{2014}',
            "hellip" => '\u{2026}',
            "lsquo" => '\u{2018}',
            "rsquo" => '\u{2019}',
            "ldquo" => '\u{201c}',
            "rdquo" => '\u{201d}',
            "copy" => '\u{a9}',
            _ => return None,
        }
    };
    Some((c, end + 1))
}

// ---------------------------------------------------------------------------
// Dates.
// ---------------------------------------------------------------------------

/// A date from a catalog in seconds since 1970 in UTC, for comparing two
/// "updated" dates ("a newer copy", Part I). Read loosely, as servers send
/// them (C3): `2026`, `2026-12`, `2026-12-16`, then optionally `T` or a
/// space with `hh:mm`, seconds, a fraction, and `Z` or an offset. `None`
/// for anything else.
pub fn date_seconds(s: &str) -> Option<i64> {
    let s = s.trim();
    let b = s.as_bytes();
    let num = |from: usize, len: usize| -> Option<i64> {
        let part = b.get(from..from + len)?;
        part.iter()
            .all(u8::is_ascii_digit)
            .then(|| std::str::from_utf8(part).ok()?.parse().ok())?
    };
    let year = num(0, 4)?;
    let mut i = 4;
    let (mut month, mut day) = (1, 1);
    if b.get(i) == Some(&b'-') {
        month = num(i + 1, 2)?;
        i += 3;
        if b.get(i) == Some(&b'-') {
            day = num(i + 1, 2)?;
            i += 3;
        }
    }
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (mut hour, mut minute, mut second, mut offset) = (0, 0, 0, 0);
    if matches!(b.get(i), Some(b'T' | b't' | b' ')) && b.len() > i + 1 {
        hour = num(i + 1, 2)?;
        if b.get(i + 3) != Some(&b':') {
            return None;
        }
        minute = num(i + 4, 2)?;
        i += 6;
        if b.get(i) == Some(&b':') {
            second = num(i + 1, 2)?;
            i += 3;
            if b.get(i) == Some(&b'.') {
                i += 1;
                while b.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
            }
        }
        match b.get(i) {
            Some(b'Z' | b'z') => i += 1,
            Some(&sign @ (b'+' | b'-')) => {
                let oh = num(i + 1, 2)?;
                let om = if b.get(i + 3) == Some(&b':') {
                    i += 6;
                    num(i - 2, 2)?
                } else if b.get(i + 3).is_some_and(u8::is_ascii_digit) {
                    i += 5;
                    num(i - 2, 2)?
                } else {
                    i += 3;
                    0
                };
                offset = (oh * 60 + om) * 60 * if sign == b'+' { 1 } else { -1 };
            }
            _ => {}
        }
        if hour > 23 || minute > 59 || second > 60 {
            return None;
        }
    }
    if i < b.len() && !s[i..].trim().is_empty() {
        return None;
    }
    // Days from 1970-01-01 to the date (the civil-from-days algorithm).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second - offset)
}

// ---------------------------------------------------------------------------
// Media types, formats and protection.
// ---------------------------------------------------------------------------

/// A media type from a link, read leniently: its essence in lowercase and
/// the parameters OPDS uses.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MediaType {
    /// `type/subtype`, lowercase.
    pub essence: String,
    /// The `profile` parameter, lowercase, such as `opds-catalog`.
    pub profile: Option<String>,
    /// The `kind` parameter, lowercase: `navigation` or `acquisition`.
    /// Advisory only; never trusted to decide anything.
    pub kind: Option<String>,
    /// Whether the `type` parameter says `entry` (an OPDS 1 entry).
    pub entry: bool,
}

impl MediaType {
    /// Reads `text`, such as `application/atom+xml;profile=opds-catalog`.
    /// `None` when it is not `type/subtype`.
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() > 256 {
            return None;
        }
        let mut parts = text.split(';');
        let essence = parts.next()?.trim().to_ascii_lowercase();
        let (top, sub) = essence.split_once('/')?;
        let token = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "!#$&-^_.+".contains(c))
        };
        if !token(top) || !token(sub) {
            return None;
        }
        let mut media = Self {
            essence,
            profile: None,
            kind: None,
            entry: false,
        };
        for param in parts {
            let Some((k, v)) = param.split_once('=') else {
                continue;
            };
            let v = v.trim().trim_matches('"').to_ascii_lowercase();
            match k.trim().to_ascii_lowercase().as_str() {
                "profile" => media.profile = Some(v),
                "kind" => media.kind = Some(v),
                "type" => media.entry = v == "entry",
                _ => {}
            }
        }
        Some(media)
    }

    /// Whether this names a catalog page, of either kind, including the
    /// loose XML and JSON types real servers send for a feed (C3).
    pub fn is_catalog(&self) -> bool {
        matches!(
            self.essence.as_str(),
            "application/atom+xml"
                | "application/opds+json"
                | "application/opds-publication+json"
                | "application/xml"
                | "text/xml"
                | "application/json"
        )
    }

    /// Whether this names an OpenSearch description.
    pub fn is_search_description(&self) -> bool {
        self.essence == "application/opensearchdescription+xml"
    }

    /// Whether this names an OPDS 2 publication or an OPDS 1 entry.
    pub fn is_publication(&self) -> bool {
        self.essence == "application/opds-publication+json"
            || (self.essence == "application/atom+xml" && self.entry)
    }

    /// The book format this type names, or `None` when it names none
    /// (a catalog, a picture, a web page offered as a link).
    pub fn format(&self) -> Option<Format> {
        Format::from_essence(&self.essence)
    }

    /// The protection this type names, if it is a license or protected
    /// file (Part F).
    pub fn protection(&self) -> Option<Protection> {
        Protection::from_essence(&self.essence)
    }
}

/// A format a book is offered in, from its media type.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Format {
    /// EPUB.
    Epub,
    /// Kobo's EPUB variant.
    Kepub,
    /// A DAISY talking book or DTBook.
    Daisy,
    /// PDF.
    Pdf,
    /// HTML or XHTML.
    Html,
    /// Plain text.
    Text,
    /// Markdown.
    Markdown,
    /// Word (DOCX).
    Docx,
    /// OpenDocument text.
    Odt,
    /// Rich text.
    Rtf,
    /// A ZIP archive.
    Zip,
    /// MOBI.
    Mobi,
    /// Kindle AZW or AZW3.
    Azw,
    /// FictionBook.
    Fb2,
    /// DjVu.
    Djvu,
    /// A comic as an archive of pictures (CBZ, CBR, CB7).
    Comic,
    /// A comic read page by page as pictures (OPDS-PSE).
    ComicPages,
    /// An audiobook.
    Audio,
    /// Any other type: its media type, as given.
    Other(String),
}

impl Format {
    /// The format named by a media type's essence; `None` for a catalog,
    /// a picture or an unknown non-book type.
    pub fn from_essence(essence: &str) -> Option<Self> {
        Some(match essence {
            "application/epub+zip" => Self::Epub,
            "application/kepub+zip" | "application/x-kobo-epub+zip" => Self::Kepub,
            "application/x-dtbook+xml" | "application/daisy+zip" | "application/x-daisy-zip" => {
                Self::Daisy
            }
            "application/pdf" => Self::Pdf,
            "text/html" | "application/xhtml+xml" => Self::Html,
            "text/plain" => Self::Text,
            "text/markdown" | "text/x-markdown" => Self::Markdown,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => Self::Docx,
            "application/vnd.oasis.opendocument.text" => Self::Odt,
            "application/rtf" | "text/rtf" => Self::Rtf,
            "application/zip" | "application/x-zip-compressed" => Self::Zip,
            "application/x-mobipocket-ebook" | "application/x-mobi" => Self::Mobi,
            "application/vnd.amazon.ebook"
            | "application/x-mobi8-ebook"
            | "application/vnd.amazon.mobi8-ebook" => Self::Azw,
            "application/fb2"
            | "application/x-fictionbook+xml"
            | "text/fb2+xml"
            | "application/fb2+zip" => Self::Fb2,
            "image/vnd.djvu" | "image/x-djvu" => Self::Djvu,
            "application/vnd.comicbook+zip"
            | "application/vnd.comicbook-rar"
            | "application/x-cbz"
            | "application/x-cbr"
            | "application/x-cb7" => Self::Comic,
            "application/audiobook+zip"
            | "application/audiobook+json"
            | "application/audiobook+lcp" => Self::Audio,
            e if e.starts_with("audio/") => Self::Audio,
            e if e.starts_with("image/") || e.starts_with("video/") => return None,
            e if MediaType::parse(e)
                .is_some_and(|m| m.is_catalog() || m.is_search_description()) =>
            {
                return None;
            }
            e if Protection::from_essence(e).is_some() => return None,
            e => Self::Other(e.to_owned()),
        })
    }

    /// Whether textweaver reads this format.
    pub fn readable(&self) -> bool {
        matches!(
            self,
            Self::Epub
                | Self::Kepub
                | Self::Daisy
                | Self::Pdf
                | Self::Html
                | Self::Text
                | Self::Markdown
                | Self::Docx
                | Self::Odt
                | Self::Rtf
                | Self::Zip
        )
    }

    /// Whether this is surely a book file, so a link of this type with a
    /// wrong relation still counts as a book link (C3's tolerance). Web
    /// pages, text and archives do not, since servers link them for other
    /// reasons.
    pub fn surely_book(&self) -> bool {
        matches!(
            self,
            Self::Epub
                | Self::Kepub
                | Self::Daisy
                | Self::Pdf
                | Self::Mobi
                | Self::Azw
                | Self::Fb2
                | Self::Djvu
                | Self::Comic
                | Self::Audio
        )
    }

    /// The format's short name, the same in every language: "EPUB".
    pub fn name(&self) -> &str {
        match self {
            Self::Epub => "EPUB",
            Self::Kepub => "KEPUB",
            Self::Daisy => "DAISY",
            Self::Pdf => "PDF",
            Self::Html => "HTML",
            Self::Text => "Text",
            Self::Markdown => "Markdown",
            Self::Docx => "DOCX",
            Self::Odt => "ODT",
            Self::Rtf => "RTF",
            Self::Zip => "ZIP",
            Self::Mobi => "MOBI",
            Self::Azw => "AZW",
            Self::Fb2 => "FB2",
            Self::Djvu => "DjVu",
            Self::Comic => "CBZ",
            Self::ComicPages => "Comic pages",
            Self::Audio => "Audio",
            Self::Other(e) => e,
        }
    }

    /// The order a row names formats in: the ones textweaver reads first,
    /// in the spec's default order (E2), then the others.
    fn rank(&self) -> u8 {
        match self {
            Self::Epub => 0,
            Self::Kepub => 1,
            Self::Daisy => 2,
            Self::Pdf => 3,
            Self::Html => 4,
            Self::Text => 5,
            Self::Markdown => 6,
            Self::Docx => 7,
            Self::Odt => 8,
            Self::Rtf => 9,
            Self::Zip => 10,
            _ => 20,
        }
    }
}

/// A kind of protection a book's link names (Part F). textweaver opens
/// none of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Protection {
    /// Readium LCP.
    Lcp,
    /// Adobe ADEPT.
    Adobe,
    /// Another license or protected container.
    Other,
}

impl Protection {
    /// The protection a media type's essence names.
    pub fn from_essence(essence: &str) -> Option<Self> {
        match essence {
            "application/vnd.readium.lcp.license.v1.0+json"
            | "application/vnd.readium.lcp.license-1.0+json"
            | "application/pdf+lcp"
            | "application/audiobook+lcp"
            | "application/vnd.readium.lcp+zip" => Some(Self::Lcp),
            "application/vnd.adobe.adept+xml" => Some(Self::Adobe),
            "application/vnd.readium.license.status.v1.0+json"
            | "application/vnd.librarysimplified.bearer-token+json"
            | "application/vnd.librarysimplified.axisnow+json"
            | "application/vnd.librarysimplified.findaway.license+json"
            | "text/x-findaway-license" => Some(Self::Other),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Links.
// ---------------------------------------------------------------------------

/// How a book link offers the book (OPDS's acquisition relations).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Acquisition {
    /// The generic relation: a download, open unless protected.
    Generic,
    /// Open access: free to download.
    OpenAccess,
    /// Borrowed, on the catalog's web page (Part F).
    Borrow,
    /// Sold, on the catalog's web page.
    Buy,
    /// A sample or preview.
    Sample,
    /// A subscription.
    Subscribe,
}

/// A link's relation, both kinds' names mapped to one (OPDS 2's `next`
/// and OPDS 1's long names alike).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Rel {
    /// The catalog's start.
    Start,
    /// The level above.
    Up,
    /// The next page.
    Next,
    /// The previous page (`previous` or `prev`).
    Previous,
    /// The first page.
    First,
    /// The last page.
    Last,
    /// The page itself.
    SelfLink,
    /// Search.
    Search,
    /// A level below (`subsection`, the default for navigation).
    Subsection,
    /// Another form of the same thing; Atom's default relation. With a web
    /// page type, the entry's web page.
    Alternate,
    /// Related things.
    Related,
    /// Sorted by newest (`http://opds-spec.org/sort/new`).
    SortNew,
    /// Sorted by popularity.
    SortPopular,
    /// Featured titles.
    Featured,
    /// Recommended titles.
    Recommended,
    /// The reader's own shelf.
    Shelf,
    /// The reader's subscriptions.
    Subscriptions,
    /// A facet (OPDS 1).
    Facet,
    /// A book link.
    Acquisition(Acquisition),
    /// A cover picture; never fetched (B6).
    Image,
    /// A thumbnail; never fetched (B6).
    Thumbnail,
    /// The authentication document of the library sign-in (B2).
    AuthDocument,
    /// OPDS-PSE: a comic page by page.
    PageStream,
    /// Any other relation, cleaned and cut to 256 characters.
    Other(String),
}

impl Rel {
    /// Reads a relation name of either kind. An empty name is Atom's
    /// default, [`Rel::Alternate`].
    pub fn parse(name: &str) -> Self {
        let name = name.trim();
        const OPDS: &str = "http://opds-spec.org/";
        let short = name.strip_prefix(OPDS).unwrap_or(name);
        match short {
            "" | "alternate" => Self::Alternate,
            "start" => Self::Start,
            "up" => Self::Up,
            "next" => Self::Next,
            "previous" | "prev" => Self::Previous,
            "first" => Self::First,
            "last" => Self::Last,
            "self" => Self::SelfLink,
            "search" => Self::Search,
            "subsection" | "collection" => Self::Subsection,
            "related" => Self::Related,
            "sort/new" => Self::SortNew,
            "sort/popular" => Self::SortPopular,
            "featured" => Self::Featured,
            "recommended" => Self::Recommended,
            "shelf" => Self::Shelf,
            "subscriptions" => Self::Subscriptions,
            "facet" => Self::Facet,
            "acquisition" => Self::Acquisition(Acquisition::Generic),
            "acquisition/open-access" | "open-access" => Self::Acquisition(Acquisition::OpenAccess),
            "acquisition/borrow" | "borrow" => Self::Acquisition(Acquisition::Borrow),
            "acquisition/buy" | "buy" => Self::Acquisition(Acquisition::Buy),
            "acquisition/sample" | "acquisition/preview" | "sample" | "preview" => {
                Self::Acquisition(Acquisition::Sample)
            }
            "acquisition/subscribe" | "subscribe" => Self::Acquisition(Acquisition::Subscribe),
            "image" | "cover" | "x-stanza-cover-image" => Self::Image,
            "image/thumbnail" | "thumbnail" | "x-stanza-cover-image-thumbnail" => Self::Thumbnail,
            "auth/document" => Self::AuthDocument,
            "http://vaemendis.net/opds-pse/stream" => Self::PageStream,
            _ if name.starts_with(OPDS) && short.starts_with("acquisition") => {
                Self::Acquisition(Acquisition::Generic)
            }
            _ => Self::Other(clean_text(name, 256)),
        }
    }

    /// Whether a link of this relation is a picture, never fetched.
    pub fn is_picture(&self) -> bool {
        matches!(self, Self::Image | Self::Thumbnail)
    }
}

/// A price as the catalog gives it (Part F). textweaver never buys.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Price {
    /// The amount, as written, digits and one point at most.
    pub value: String,
    /// The ISO 4217 currency code, three capital letters.
    pub currency: String,
}

impl Price {
    /// A price from a server's text, `None` unless the amount is a plain
    /// number and the currency three letters.
    pub fn new(value: &str, currency: &str) -> Option<Self> {
        let value = value.trim();
        let currency = currency.trim().to_ascii_uppercase();
        let digits = value.chars().filter(char::is_ascii_digit).count();
        let ok_value = (1..=12).contains(&digits)
            && value.chars().all(|c| c.is_ascii_digit() || c == '.')
            && value.matches('.').count() <= 1
            && !value.starts_with('.');
        let ok_currency = currency.len() == 3 && currency.chars().all(|c| c.is_ascii_uppercase());
        (ok_value && ok_currency).then(|| Self {
            value: value.to_owned(),
            currency,
        })
    }
}

/// One link of a page or an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// Where it leads, checked and in its stored form.
    pub href: SecretLink,
    /// Its relation.
    pub rel: Rel,
    /// Its media type, when given and readable.
    pub media_type: Option<MediaType>,
    /// Its title, cleaned.
    pub title: Option<String>,
    /// The size in bytes it states (`length`), when given.
    pub length: Option<u64>,
    /// Its price, for a buy link.
    pub price: Option<Price>,
    /// The nested indirect acquisition types, outermost first.
    pub indirect: Vec<MediaType>,
    /// The number of items it leads to (`thr:count`, `numberOfItems`).
    pub count: Option<u64>,
    /// Whether it is a URI template (OPDS 2's `templated`).
    pub templated: bool,
}

impl Link {
    /// A link with only an address and a relation.
    pub fn new(href: SecretLink, rel: Rel) -> Self {
        Self {
            href,
            rel,
            media_type: None,
            title: None,
            length: None,
            price: None,
            indirect: Vec::new(),
            count: None,
            templated: false,
        }
    }

    /// The protection the link or any type nested in it names.
    pub fn protection(&self) -> Option<Protection> {
        self.media_type
            .iter()
            .chain(&self.indirect)
            .find_map(MediaType::protection)
    }

    /// The book format the link gives in the end: the innermost indirect
    /// type that names a format, else its own type. A comic page stream is
    /// [`Format::ComicPages`]. For a buy, borrow or subscribe link, a web
    /// page type of its own is the shop's page, not a format.
    pub fn format(&self) -> Option<Format> {
        if self.rel == Rel::PageStream {
            return Some(Format::ComicPages);
        }
        let via_web = matches!(
            self.rel,
            Rel::Acquisition(Acquisition::Buy | Acquisition::Borrow | Acquisition::Subscribe)
        );
        let own = self
            .media_type
            .as_ref()
            .filter(|m| !(via_web && m.format() == Some(Format::Html)));
        self.indirect
            .iter()
            .rev()
            .chain(own)
            .find_map(MediaType::format)
    }

    /// Whether this is a book link: an acquisition relation, a comic page
    /// stream, or a type that is surely a book under another relation
    /// (C3's tolerance of wrong relations).
    pub fn is_book(&self) -> bool {
        match &self.rel {
            Rel::Acquisition(_) | Rel::PageStream => true,
            r if r.is_picture() => false,
            Rel::SelfLink | Rel::Search | Rel::AuthDocument | Rel::Facet => false,
            _ => self
                .media_type
                .as_ref()
                .and_then(MediaType::format)
                .is_some_and(|f| f.surely_book()),
        }
    }

    /// How a book link offers its book; [`Acquisition::Generic`] for a
    /// book link of a tolerated relation.
    pub fn acquisition(&self) -> Option<Acquisition> {
        match self.rel {
            Rel::Acquisition(a) => Some(a),
            _ if self.is_book() => Some(Acquisition::Generic),
            _ => None,
        }
    }

    /// Whether this link leads to a catalog level: not a book, picture,
    /// search or the page itself, and of a catalog type or none.
    pub fn is_level(&self) -> bool {
        let rel_ok = matches!(
            self.rel,
            Rel::Subsection
                | Rel::Alternate
                | Rel::Start
                | Rel::Related
                | Rel::SortNew
                | Rel::SortPopular
                | Rel::Featured
                | Rel::Recommended
                | Rel::Shelf
                | Rel::Subscriptions
                | Rel::Other(_)
        );
        rel_ok
            && !self.is_book()
            && self
                .media_type
                .as_ref()
                .is_none_or(|m| m.is_catalog() && !m.is_search_description())
    }

    /// Whether this link is a web page for people (an HTML alternate).
    pub fn is_web_page(&self) -> bool {
        matches!(self.rel, Rel::Alternate | Rel::Related | Rel::Other(_))
            && self
                .media_type
                .as_ref()
                .is_some_and(|m| m.essence == "text/html" || m.essence == "application/xhtml+xml")
    }
}

// ---------------------------------------------------------------------------
// Accessibility (D8).
// ---------------------------------------------------------------------------

/// What a publication's publisher states about its accessibility (D8), as
/// the JSON kind carries it (schema.org's properties in the Readium
/// manifest), and as an Atom entry may in schema.org elements. When
/// nothing is given, [`Accessibility::is_given`] is false and the app says
/// "Accessibility: No information is available."
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accessibility {
    /// The standards it states it conforms to.
    pub conforms_to: Vec<String>,
    /// Who certified it, when stated.
    pub certified_by: Option<String>,
    /// The publisher's own summary, cleaned.
    pub summary: Option<String>,
    /// Ways the content is perceived (`textual`, `visual`, `auditory`).
    pub access_modes: Vec<String>,
    /// Sets of modes that are enough on their own to read it.
    pub access_modes_sufficient: Vec<Vec<String>>,
    /// Features (`tableOfContents`, `alternativeText`, `MathML`).
    pub features: Vec<String>,
    /// Hazards, or `none` and the `no...Hazard` forms.
    pub hazards: Vec<String>,
}

impl Accessibility {
    /// Whether the catalog stated anything at all.
    pub fn is_given(&self) -> bool {
        !(self.conforms_to.is_empty()
            && self.certified_by.is_none()
            && self.summary.is_none()
            && self.access_modes.is_empty()
            && self.access_modes_sufficient.is_empty()
            && self.features.is_empty()
            && self.hazards.is_empty())
    }

    /// The facts the display guide groups its statements by, worked out
    /// from what was stated. `None` in a field means nothing was said
    /// about it.
    pub fn facts(&self) -> AccessibilityFacts {
        let has = |f: &str| self.features.iter().any(|x| x.eq_ignore_ascii_case(f));
        let any = |fs: &[&str]| fs.iter().any(|f| has(f));
        let given = self.is_given();
        let textual_alone = self
            .access_modes_sufficient
            .iter()
            .any(|set| set.len() == 1 && set[0].eq_ignore_ascii_case("textual"));
        let audio_alone = self
            .access_modes_sufficient
            .iter()
            .any(|set| set.len() == 1 && set[0].eq_ignore_ascii_case("auditory"));
        let no_hazards = self.hazards.iter().any(|h| h.eq_ignore_ascii_case("none"))
            || [
                "noFlashingHazard",
                "noMotionSimulationHazard",
                "noSoundHazard",
            ]
            .iter()
            .all(|h| self.hazards.iter().any(|x| x.eq_ignore_ascii_case(h)));
        let known_hazards: Vec<String> = self
            .hazards
            .iter()
            .filter(|h| {
                !h.eq_ignore_ascii_case("none")
                    && !h.eq_ignore_ascii_case("unknown")
                    && !h.to_ascii_lowercase().starts_with("no")
            })
            .cloned()
            .collect();
        AccessibilityFacts {
            appearance_can_be_changed: given.then(|| has("displayTransformability")),
            read_aloud_or_braille: given.then(|| textual_alone || any(&["ttsMarkup", "braille"])),
            prerecorded_audio: given.then(|| audio_alone || has("synchronizedAudioText")),
            meets_standards: given.then_some(!self.conforms_to.is_empty()),
            table_of_contents: given.then(|| has("tableOfContents")),
            page_navigation: given
                .then(|| any(&["pageNavigation", "printPageNumbers", "pageBreakMarkers"])),
            index: given.then(|| has("index")),
            math_readable: given
                .then(|| any(&["MathML", "MathML-chemistry", "latex", "describedMath"])),
            images_described: given
                .then(|| any(&["alternativeText", "longDescription", "describedMath"])),
            no_hazards: given.then_some(no_hazards),
            hazards: known_hazards,
        }
    }
}

/// [`Accessibility`] worked out into the display guide's groups: ways of
/// reading, conformance, navigation, rich content and hazards. The app
/// words each fact, labeled as the publisher's statement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccessibilityFacts {
    /// The appearance can be changed (text size, colors).
    pub appearance_can_be_changed: Option<bool>,
    /// Readable in read aloud or dynamic Braille.
    pub read_aloud_or_braille: Option<bool>,
    /// Prerecorded audio is offered.
    pub prerecorded_audio: Option<bool>,
    /// It states that it meets accepted accessibility standards.
    pub meets_standards: Option<bool>,
    /// It has a table of contents.
    pub table_of_contents: Option<bool>,
    /// It can go to a page of the print edition.
    pub page_navigation: Option<bool>,
    /// It has an index.
    pub index: Option<bool>,
    /// Math is readable (MathML, LaTeX or described).
    pub math_readable: Option<bool>,
    /// Pictures carry descriptions.
    pub images_described: Option<bool>,
    /// It states it has no hazards.
    pub no_hazards: Option<bool>,
    /// The hazards it states, as named (`flashing`, `motionSimulation`).
    pub hazards: Vec<String>,
}

// ---------------------------------------------------------------------------
// Entries and pages.
// ---------------------------------------------------------------------------

/// A series a book belongs to, where a catalog gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Series {
    /// The series' name.
    pub name: String,
    /// The book's place in it, as written ("3", "2.5").
    pub position: Option<String>,
}

/// One entry of a page: a level to enter or a book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The entry's id; when the catalog gives none, its first link's
    /// stored form stands in (C3). Never holds a secret key.
    pub id: String,
    /// Its title, cleaned, at most [`TEXT_MAX`] characters. May be empty.
    pub title: String,
    /// Its authors.
    pub authors: Vec<String>,
    /// Its other contributors (translators, editors, illustrators).
    pub contributors: Vec<String>,
    /// Its language, as given (`en`, `fr-CA`).
    pub language: Option<String>,
    /// Its publisher.
    pub publisher: Option<String>,
    /// When it was published, as given.
    pub published: Option<String>,
    /// When the catalog last changed it, as given; see [`date_seconds`].
    pub updated: Option<String>,
    /// Its summary or content as plain text, at most [`SUMMARY_MAX`].
    pub summary: Option<String>,
    /// Its subjects.
    pub subjects: Vec<String>,
    /// The series it belongs to.
    pub series: Option<Series>,
    /// Its links, checked.
    pub links: Vec<Link>,
    /// What the publisher states about its accessibility.
    pub accessibility: Accessibility,
    /// For a level, how many items it holds, when the catalog says.
    pub count: Option<u64>,
}

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    /// A level to enter: no book link.
    Level,
    /// A book: at least one book link.
    Book,
}

/// The state a book's row leads with (R8), from the catalog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookState {
    /// Protected: textweaver cannot open it.
    Protected(Protection),
    /// Borrowed on the catalog's web page.
    Borrow,
    /// Sold on the catalog's web page, with its price when given.
    Buy(Option<Price>),
    /// Offered by subscription.
    Subscribe,
    /// Only a sample is offered.
    Sample,
}

/// What this computer knows of a book's row (R8): the app's, from the
/// download record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Local {
    /// Not downloaded.
    #[default]
    None,
    /// Downloaded.
    Downloaded,
    /// Downloaded, and the catalog has a newer copy (Part I).
    NewerCopy,
}

impl Entry {
    /// A blank entry with an id, for the readers to fill.
    pub(crate) fn blank(id: String) -> Self {
        Self {
            id,
            title: String::new(),
            authors: Vec::new(),
            contributors: Vec::new(),
            language: None,
            publisher: None,
            published: None,
            updated: None,
            summary: None,
            subjects: Vec::new(),
            series: None,
            links: Vec::new(),
            accessibility: Accessibility::default(),
            count: None,
        }
    }

    /// A level or a book, from the links alone (C3).
    pub fn kind(&self) -> EntryKind {
        if self.links.iter().any(Link::is_book) {
            EntryKind::Book
        } else {
            EntryKind::Level
        }
    }

    /// The link a level leads to: a level link of a catalog type first,
    /// then one with no type. `None` for a book, or a level the catalog
    /// gave no usable link.
    pub fn level_link(&self) -> Option<&Link> {
        if self.kind() == EntryKind::Book {
            return None;
        }
        let typed = |l: &&Link| l.media_type.is_some();
        self.links
            .iter()
            .filter(|l| l.is_level())
            .find(typed)
            .or_else(|| self.links.iter().find(|l| l.is_level()))
    }

    /// The book links, in the catalog's order.
    pub fn book_links(&self) -> impl Iterator<Item = &Link> {
        self.links.iter().filter(|l| l.is_book())
    }

    /// The links that download the book itself: generic or open access,
    /// not protected, not a comic page stream. Those textweaver reads come
    /// first, in the default order of E2; the app reorders them by the
    /// `catalogs.formats` setting.
    pub fn downloads(&self) -> Vec<&Link> {
        let mut out: Vec<&Link> = self
            .book_links()
            .filter(|l| {
                matches!(
                    l.acquisition(),
                    Some(Acquisition::Generic | Acquisition::OpenAccess)
                ) && l.protection().is_none()
                    && l.rel != Rel::PageStream
            })
            .collect();
        out.sort_by_key(|l| l.format().map_or(30, |f| f.rank()));
        out
    }

    /// The sample links that are not protected.
    pub fn samples(&self) -> Vec<&Link> {
        self.book_links()
            .filter(|l| l.acquisition() == Some(Acquisition::Sample) && l.protection().is_none())
            .collect()
    }

    /// The protection any of the book's links names, for Details (D7):
    /// "None stated." when `None`.
    pub fn protection(&self) -> Option<Protection> {
        self.book_links().find_map(Link::protection)
    }

    /// The state the row leads with, from the catalog: `None` when the
    /// book can be downloaded. Otherwise, in this order: protected (a
    /// download link that is protected), borrowed, sold, by subscription,
    /// a sample only. A borrow or buy link usually leads to a protected
    /// copy; it still reads as "Borrow" or "Buy", the action the reader
    /// takes on the web page, and Details names the protection.
    pub fn state(&self) -> Option<BookState> {
        if self.kind() != EntryKind::Book || !self.downloads().is_empty() {
            return None;
        }
        let links: Vec<&Link> = self.book_links().collect();
        let protected_download = links.iter().find_map(|l| {
            matches!(
                l.acquisition(),
                Some(Acquisition::Generic | Acquisition::OpenAccess)
            )
            .then(|| l.protection())
            .flatten()
        });
        if let Some(p) = protected_download {
            return Some(BookState::Protected(p));
        }
        let has = |a: Acquisition| links.iter().any(|l| l.acquisition() == Some(a));
        if has(Acquisition::Borrow) {
            return Some(BookState::Borrow);
        }
        if has(Acquisition::Buy) {
            let price = links
                .iter()
                .filter(|l| l.acquisition() == Some(Acquisition::Buy))
                .find_map(|l| l.price.clone());
            return Some(BookState::Buy(price));
        }
        if has(Acquisition::Subscribe) {
            return Some(BookState::Subscribe);
        }
        if has(Acquisition::Sample) {
            return Some(BookState::Sample);
        }
        None
    }

    /// The formats the book is offered in, each once: those textweaver
    /// reads first, in E2's default order, then the others.
    pub fn formats(&self) -> Vec<Format> {
        let mut out: Vec<Format> = Vec::new();
        for f in self.book_links().filter_map(Link::format) {
            if !out.contains(&f) {
                out.push(f);
            }
        }
        out.sort_by_key(Format::rank);
        out
    }

    /// The entry's own web page, for "Open the web page" (R12): an HTML
    /// alternate the entry itself names.
    pub fn web_page(&self) -> Option<&SecretLink> {
        self.links.iter().find(|l| l.is_web_page()).map(|l| &l.href)
    }

    /// The row text for a list (R8): the state first, then the title and
    /// authors, then the formats, its meaning within 40 characters. A
    /// level gives its title and its count. `local` is what this computer
    /// knows; it leads when set. `words` holds the words that are not the
    /// catalog's, so the app can pass its translations.
    pub fn row(&self, words: &RowWords, local: Local) -> String {
        let title = if self.title.is_empty() {
            words.untitled.clone()
        } else {
            isolate(&cut(&self.title, ROW_TITLE_MAX))
        };
        if self.kind() == EntryKind::Level {
            return match self.count {
                Some(n) => format!("{title}, {}", (words.count)(n)),
                None => title,
            };
        }
        let mut row = String::new();
        let lead = match local {
            Local::Downloaded => Some(words.downloaded.clone()),
            Local::NewerCopy => Some(words.newer_copy.clone()),
            Local::None => self.state().map(|s| match s {
                BookState::Protected(_) => words.protected.clone(),
                BookState::Borrow => words.borrow.clone(),
                BookState::Buy(Some(p)) => format!("{}, {} {}", words.buy, p.value, p.currency),
                BookState::Buy(None) => words.buy.clone(),
                BookState::Subscribe => words.subscribe.clone(),
                BookState::Sample => words.sample.clone(),
            }),
        };
        if let Some(lead) = lead {
            row.push_str(&lead);
            row.push_str(". ");
        }
        row.push_str(&title);
        let names: Vec<String> = self
            .authors
            .iter()
            .take(2)
            .map(|a| isolate(&cut(a, ROW_NAME_MAX)))
            .collect();
        if !names.is_empty() {
            row.push_str(", ");
            row.push_str(&names.join(", "));
            if self.authors.len() > 2 {
                row.push(' ');
                row.push_str(&words.and_others);
            }
        }
        row.push('.');
        // A type textweaver knows no name for is listed under "Other
        // formats" in the book's actions, not read out in its row.
        let formats: Vec<String> = self
            .formats()
            .iter()
            .filter(|f| !matches!(f, Format::Other(_)))
            .map(|f| f.name().to_owned())
            .collect();
        if !formats.is_empty() {
            row.push(' ');
            row.push_str(&formats.join(", "));
            row.push('.');
        }
        row
    }
}

/// The words of a row that are not the catalog's (R8), so the app can
/// pass its translations. [`RowWords::english`] gives the spec's English.
pub struct RowWords {
    /// "Protected".
    pub protected: String,
    /// "Borrow".
    pub borrow: String,
    /// "Buy"; a price follows after a comma.
    pub buy: String,
    /// "Subscribe".
    pub subscribe: String,
    /// "Sample".
    pub sample: String,
    /// "Downloaded".
    pub downloaded: String,
    /// "Newer copy".
    pub newer_copy: String,
    /// "and others", after the first two authors.
    pub and_others: String,
    /// "Untitled", for an entry with no title.
    pub untitled: String,
    /// A level's count with its unit: "105 entries".
    pub count: Box<dyn Fn(u64) -> String>,
}

impl RowWords {
    /// The spec's English words.
    pub fn english() -> Self {
        Self {
            protected: "Protected".into(),
            borrow: "Borrow".into(),
            buy: "Buy".into(),
            subscribe: "Subscribe".into(),
            sample: "Sample".into(),
            downloaded: "Downloaded".into(),
            newer_copy: "Newer copy".into(),
            and_others: "and others".into(),
            untitled: "Untitled".into(),
            count: Box::new(|n| {
                if n == 1 {
                    "1 entry".to_owned()
                } else {
                    format!("{n} entries")
                }
            }),
        }
    }
}

impl fmt::Debug for RowWords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RowWords")
            .field("protected", &self.protected)
            .field("borrow", &self.borrow)
            .field("buy", &self.buy)
            .finish_non_exhaustive()
    }
}

/// One choice of a facet group (D9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facet {
    /// What the choice is called, cleaned.
    pub title: String,
    /// Where choosing it leads.
    pub href: SecretLink,
    /// Whether it is the choice in effect.
    pub active: bool,
    /// How many items it gives, when the catalog says.
    pub count: Option<u64>,
}

/// A group of facets, such as "Sort by" (D9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FacetGroup {
    /// The group's name, cleaned; empty when the catalog gave none.
    pub name: String,
    /// Its choices.
    pub facets: Vec<Facet>,
}

/// Paging numbers a page states, when it does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Paging {
    /// How many items the whole list holds.
    pub total: Option<u64>,
    /// How many a page holds.
    pub per_page: Option<u64>,
    /// Which page this is, counted from 1, or the first item's index.
    pub current: Option<u64>,
}

/// One page of a catalog, of either kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// Which kind it was read from.
    pub kind: CatalogKind,
    /// Its title, cleaned; may be empty.
    pub title: String,
    /// Its id, when given, scrubbed of any key.
    pub id: Option<String>,
    /// When the catalog last changed it, as given.
    pub updated: Option<String>,
    /// The page's own links: start, up, next, previous, sorting, shelves,
    /// the authentication document. Facets and search are kept apart.
    pub links: Vec<Link>,
    /// Its search, when it offers one (C5).
    pub search: Option<SearchTarget>,
    /// Its facet groups (D9).
    pub facets: Vec<FacetGroup>,
    /// Its entries, at most [`MAX_ROWS`].
    pub entries: Vec<Entry>,
    /// Its paging numbers.
    pub paging: Paging,
    /// Whether rows past [`MAX_ROWS`] were dropped.
    pub truncated: bool,
    /// Whether the page is one entry or publication on its own (an OPDS 1
    /// entry document or an OPDS 2 publication), held in `entries[0]`.
    pub single: bool,
}

impl Page {
    /// An empty page of a kind, for the readers to fill.
    pub(crate) fn blank(kind: CatalogKind) -> Self {
        Self {
            kind,
            title: String::new(),
            id: None,
            updated: None,
            links: Vec::new(),
            search: None,
            facets: Vec::new(),
            entries: Vec::new(),
            paging: Paging::default(),
            truncated: false,
            single: false,
        }
    }

    /// The first of the page's own links with this relation.
    pub fn link(&self, rel: &Rel) -> Option<&SecretLink> {
        self.links.iter().find(|l| &l.rel == rel).map(|l| &l.href)
    }

    /// The next page, for the "More" row (D5). A next link that leads back
    /// to the page itself is dropped when the page is read.
    pub fn next(&self) -> Option<&SecretLink> {
        self.link(&Rel::Next)
    }

    /// The level above.
    pub fn up(&self) -> Option<&SecretLink> {
        self.link(&Rel::Up)
    }

    /// The catalog's start.
    pub fn start(&self) -> Option<&SecretLink> {
        self.link(&Rel::Start)
    }

    /// The page's own web page, for "Open the web page" when an entry
    /// names none (R12).
    pub fn web_page(&self) -> Option<&SecretLink> {
        self.links.iter().find(|l| l.is_web_page()).map(|l| &l.href)
    }

    /// Whether the page names the library sign-in's authentication
    /// document (B2).
    pub fn asks_library_sign_in(&self) -> bool {
        self.links.iter().any(|l| l.rel == Rel::AuthDocument)
    }

    /// About how many bytes the page holds in memory, for the cap on kept
    /// pages (R5: 64 MiB over all servers).
    pub fn approx_bytes(&self) -> usize {
        fn link(l: &Link) -> usize {
            96 + l.href.text.len() + l.title.as_ref().map_or(0, String::len)
        }
        fn strings(v: &[String]) -> usize {
            v.iter().map(|s| 24 + s.len()).sum()
        }
        let entries: usize = self
            .entries
            .iter()
            .map(|e| {
                256 + e.id.len()
                    + e.title.len()
                    + strings(&e.authors)
                    + strings(&e.contributors)
                    + strings(&e.subjects)
                    + e.summary.as_ref().map_or(0, String::len)
                    + e.links.iter().map(link).sum::<usize>()
            })
            .sum();
        let facets: usize = self
            .facets
            .iter()
            .flat_map(|g| &g.facets)
            .map(|f| 64 + f.title.len() + f.href.text.len())
            .sum();
        256 + self.title.len() + self.links.iter().map(link).sum::<usize>() + entries + facets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cleaner_removes_controls_and_invisible_characters() {
        let dirty =
            "Moby-\u{ad}Dick\u{200b}\u{202e}\u{2060} \t\n by\u{e0041}\u{feff} Melville\u{7}";
        assert_eq!(clean_text(dirty, 100), "Moby-Dick by Melville");
        assert_eq!(clean_text("a\u{0}b\u{1b}[31mc", 100), "a b [31mc");
        assert_eq!(clean_text("\u{2066}abc\u{2069}", 100), "abc");
    }

    #[test]
    fn the_cleaner_caps_length_in_characters() {
        let long = "é".repeat(500);
        assert_eq!(clean_text(&long, 120).chars().count(), 120);
        assert_eq!(clean_text("a b c", 3), "a b");
        assert_eq!(clean_text("ab cd", 3), "ab");
    }

    #[test]
    fn isolate_wraps_only_right_to_left_text() {
        assert_eq!(isolate("Moby-Dick"), "Moby-Dick");
        assert_eq!(isolate("שלום"), "\u{2068}שלום\u{2069}");
        assert_eq!(isolate("كتاب"), "\u{2068}كتاب\u{2069}");
    }

    #[test]
    fn markup_is_reduced_to_plain_text() {
        let html =
            "<p>A whale &amp; a <b>man</b>.</p><script>alert(1)</script><p>Two&#233;&#x20AC;</p>";
        assert_eq!(
            clean_text(&strip_markup(html), 100),
            "A whale & a man. Twoé€"
        );
        assert_eq!(strip_markup("1 < 2 & 3 > 2"), "1 < 2 & 3 > 2");
        assert_eq!(strip_markup("<style>p{}</style>ok"), "ok");
        assert_eq!(strip_markup("<SCRIPT>x</SCRIPT>ok"), "ok");
        assert_eq!(strip_markup("<script>never closed"), "");
    }

    #[test]
    fn dates_are_read_loosely() {
        assert_eq!(date_seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(date_seconds("1970-01-02"), Some(86_400));
        assert_eq!(
            date_seconds("2026-12-16T10:00:00+01:00"),
            date_seconds("2026-12-16T09:00:00Z")
        );
        assert_eq!(
            date_seconds("2026-12-16 09:00"),
            date_seconds("2026-12-16T09:00:00Z")
        );
        assert_eq!(
            date_seconds("2026-12-16T09:00:00.123-0130"),
            date_seconds("2026-12-16T10:30:00Z")
        );
        assert!(date_seconds("2026").is_some());
        assert!(date_seconds("2026-12").is_some());
        assert!(date_seconds("2000-03-01").unwrap() > date_seconds("2000-02-29").unwrap());
        for bad in [
            "",
            "yesterday",
            "2026-13-01",
            "2026-12-16T25:00",
            "2026-12-16Tx",
            "12/16/2026",
        ] {
            assert_eq!(date_seconds(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_secret_prefix_never_prints() {
        let s = SecretPrefix::new("https://books.example/api/opds/abc123secret").unwrap();
        assert_eq!(format!("{s:?}"), "SecretPrefix(hidden)");
        assert_eq!(s.host().as_deref(), Some("books.example"));
        let c = Context::new("https://books.example/api/opds/abc123secret/", Some(&s)).unwrap();
        assert_eq!(format!("{c:?}"), "Context(hidden)");
    }

    #[test]
    fn media_types_and_formats() {
        let m = MediaType::parse("application/atom+xml; profile=opds-catalog; kind=navigation")
            .unwrap();
        assert!(m.is_catalog());
        assert_eq!(m.kind.as_deref(), Some("navigation"));
        let e = MediaType::parse("application/atom+xml;type=entry;profile=opds-catalog").unwrap();
        assert!(e.is_publication());
        assert_eq!(
            MediaType::parse("application/epub+zip").unwrap().format(),
            Some(Format::Epub)
        );
        assert_eq!(MediaType::parse("image/png").unwrap().format(), None);
        assert_eq!(MediaType::parse("nonsense"), None);
        assert!(Format::Epub.readable());
        assert!(!Format::Mobi.readable());
        assert_eq!(
            MediaType::parse("application/vnd.readium.lcp.license.v1.0+json")
                .unwrap()
                .protection(),
            Some(Protection::Lcp)
        );
    }

    #[test]
    fn prices_are_plain_numbers_and_codes() {
        assert_eq!(Price::new("4.99", "usd").unwrap().currency, "USD");
        assert!(Price::new("4,99", "USD").is_none());
        assert!(Price::new("", "USD").is_none());
        assert!(Price::new("4.99", "dollars").is_none());
        assert!(Price::new("1.2.3", "EUR").is_none());
    }
}
