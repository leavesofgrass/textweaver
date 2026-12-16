//! Search (the spec's C5): a catalog's search template filled with the
//! reader's words.
//!
//! The XML kind names an OpenSearch description ([`SearchTarget::Description`]),
//! fetched once per session per server and read with
//! [`parse_description`], or gives a template directly. The JSON kind
//! gives an RFC 6570 template with a `query` variable. Either way the
//! reader's words are percent-encoded, every byte but letters, digits and
//! `-._~`, so nothing they type can change the address around them.
//!
//! A template keeps its server's secret prefix rule (R2): a template under
//! the prefix stays in the stored form, and so does the filled link.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::model::{CatalogError, Context, MediaType, NotCatalog, SecretLink, clean_text};

/// The most bytes of an OpenSearch description read: 256 KiB. A real one
/// is a few hundred bytes.
pub const MAX_DESCRIPTION_BYTES: usize = 256 * 1024;

/// The most characters of the reader's words sent.
pub const MAX_WORDS: usize = 500;

/// Every byte but the unreserved characters of RFC 3986 is encoded.
const WORDS: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// Where a catalog's search is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchTarget {
    /// An OpenSearch description to fetch, then read with
    /// [`parse_description`] (the XML kind).
    Description(SecretLink),
    /// A template to fill straight away.
    Template(SearchTemplate),
}

/// Why [`SearchTemplate::fill`] gave no address, so the app can say which.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillError {
    /// Nothing is left of the words once cleaned: "Type some words".
    NoWords,
    /// The filled address is longer than a link may be: "Those words are
    /// too long".
    TooLong,
    /// The filled address does not pass the checks every link must.
    Refused,
}

/// Which template language a template is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateStyle {
    /// OpenSearch 1.1: `{searchTerms}`, `{startPage?}`.
    OpenSearch,
    /// RFC 6570, as OPDS 2 uses it: `search{?query}`.
    Uri,
}

/// A search template, checked like every link (R1) and kept in the stored
/// form of R2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchTemplate {
    link: SecretLink,
    style: TemplateStyle,
    index_offset: u64,
    page_offset: u64,
}

impl SearchTemplate {
    /// A template from a checked template link, `None` when it has no
    /// place for the reader's words.
    pub(crate) fn new(link: SecretLink, style: TemplateStyle) -> Option<Self> {
        let words_var = match style {
            TemplateStyle::OpenSearch => variables(link.text())
                .iter()
                .any(|(name, _)| local(name) == "searchTerms"),
            TemplateStyle::Uri => variables(link.text())
                .iter()
                .any(|(body, _)| uri_names(body).1.contains(&"query")),
        };
        words_var.then_some(Self {
            link,
            style,
            index_offset: 1,
            page_offset: 1,
        })
    }

    /// The template language.
    pub fn style(&self) -> TemplateStyle {
        self.style
    }

    /// Whether the template is under its server's secret prefix.
    pub fn is_under_secret(&self) -> bool {
        self.link.is_under_secret()
    }

    /// The template's text, for the last check of a page (R2).
    pub(crate) fn link_text(&self) -> &str {
        self.link.text()
    }

    /// The first page of results for `words`: the template filled, the
    /// words cleaned, cut to [`MAX_WORDS`] characters and percent-encoded.
    /// Words that are only `.` or `..` count as no words, so they are never
    /// read as a step up the path. Other OpenSearch terms get
    /// their defaults (`startPage` and `startIndex` the description's
    /// offsets, `language` `*`, the encodings `UTF-8`) or are left empty;
    /// other RFC 6570 variables are left out.
    pub fn fill(&self, words: &str) -> Result<SecretLink, FillError> {
        let words = clean_text(words, MAX_WORDS);
        if words.is_empty() {
            return Err(FillError::NoWords);
        }
        // In a path, `.` and `..` are steps of the path even when encoded
        // (the URL standard reads `%2E` as a dot there), so they are no
        // words to search for.
        if words == "." || words == ".." {
            return Err(FillError::NoWords);
        }
        let encoded = utf8_percent_encode(&words, WORDS).to_string();
        let text = self.link.text();
        let mut out = String::with_capacity(text.len() + encoded.len());
        let mut rest = text;
        for (var, _) in variables(text) {
            let at = rest.find(&var).ok_or(FillError::Refused)?;
            out.push_str(&rest[..at]);
            rest = &rest[at + var.len()..];
            let body = &var[1..var.len() - 1];
            out.push_str(&match self.style {
                TemplateStyle::OpenSearch => self.open_search_value(body, &encoded),
                TemplateStyle::Uri => uri_value(body, &encoded),
            });
        }
        out.push_str(rest);
        if out.len() > crate::model::ADDRESS_MAX {
            return Err(FillError::TooLong);
        }
        SecretLink::from_parts(self.link.is_under_secret(), out).ok_or(FillError::Refused)
    }

    /// An OpenSearch term's value.
    fn open_search_value(&self, body: &str, encoded: &str) -> String {
        let name = body.trim_end_matches('?');
        match local(name) {
            "searchTerms" => encoded.to_owned(),
            "startIndex" => self.index_offset.to_string(),
            "startPage" => self.page_offset.to_string(),
            "language" => "*".to_owned(),
            "inputEncoding" | "outputEncoding" => "UTF-8".to_owned(),
            _ => String::new(),
        }
    }
}

/// The `{...}` variables of a template, each with its byte offset.
fn variables(text: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(open) = text[from..].find('{').map(|p| p + from) {
        let Some(close) = text[open..].find('}').map(|p| p + open) else {
            break;
        };
        out.push((text[open..=close].to_owned(), open));
        from = close + 1;
    }
    out
}

/// An OpenSearch name without its namespace prefix: `atom:author` is
/// `author`. Variables are written as `{name}` or `{name?}`.
fn local(name: &str) -> &str {
    let name = name.trim_start_matches('{').trim_end_matches('}');
    let name = name.trim_end_matches('?');
    name.rsplit(':').next().unwrap_or(name)
}

/// An RFC 6570 expression's operator and variable names.
fn uri_names(body: &str) -> (Option<char>, Vec<&str>) {
    let body = body.trim_start_matches('{').trim_end_matches('}');
    let (op, names) = match body.chars().next() {
        Some(c @ ('+' | '#' | '.' | '/' | ';' | '?' | '&')) => (Some(c), &body[1..]),
        _ => (None, body),
    };
    let names = names
        .split(',')
        .map(|n| n.trim_end_matches('*').split(':').next().unwrap_or(n))
        .collect();
    (op, names)
}

/// An RFC 6570 expression expanded with `query` as the only defined
/// variable; the others are undefined and left out, as the RFC says.
fn uri_value(body: &str, encoded: &str) -> String {
    let (op, names) = uri_names(body);
    if !names.contains(&"query") {
        return String::new();
    }
    match op {
        None | Some('+') => encoded.to_owned(),
        Some('#') => format!("#{encoded}"),
        Some('.') => format!(".{encoded}"),
        Some('/') => format!("/{encoded}"),
        Some(';') => format!(";query={encoded}"),
        Some('?') => format!("?query={encoded}"),
        Some('&') => format!("&query={encoded}"),
        Some(_) => String::new(),
    }
}

/// Reads an OpenSearch description fetched from the address `context`
/// names, and gives its template for catalog results: an Atom catalog type
/// first, then an OPDS 2 one, then any other that is not a web page. Its
/// `indexOffset` and `pageOffset` are kept. `Ok(None)` when it offers no
/// usable template, so the app says the catalog has no search.
///
/// The XML rules of the catalog reader hold: the byte limit
/// ([`MAX_DESCRIPTION_BYTES`]), the depth limit, and a document type
/// refused.
pub fn parse_description(
    bytes: &[u8],
    context: &Context<'_>,
) -> Result<Option<SearchTemplate>, CatalogError> {
    if bytes.len() > MAX_DESCRIPTION_BYTES {
        return Err(CatalogError::TooLarge);
    }
    match crate::model::sniff(bytes)? {
        crate::model::CatalogKind::Xml => {}
        crate::model::CatalogKind::Json => {
            return Err(CatalogError::NotACatalog(NotCatalog::OtherJson));
        }
    }
    let text = crate::opds1::checked_text(bytes)?;
    let doc = crate::opds1::parse_xml(text)?;
    let root = doc.root_element();
    if root.tag_name().name() != "OpenSearchDescription" {
        return Err(CatalogError::NotACatalog(NotCatalog::OtherXml));
    }
    let mut best: Option<(u8, SearchTemplate)> = None;
    for url in root
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "Url")
    {
        let Some(template) = url.attribute("template") else {
            continue;
        };
        let rank = match url.attribute("type").and_then(MediaType::parse) {
            Some(m) if m.essence == "application/atom+xml" && m.profile.is_some() => 0,
            Some(m) if m.essence == "application/atom+xml" => 1,
            Some(m) if m.essence == "application/opds+json" => 2,
            Some(m) if m.essence == "text/html" || m.essence == "application/xhtml+xml" => {
                continue;
            }
            Some(m) if m.is_search_description() => continue,
            _ => 3,
        };
        if best.as_ref().is_some_and(|(r, _)| *r <= rank) {
            continue;
        }
        let Some(link) = context.template_link(template) else {
            continue;
        };
        let Some(mut found) = SearchTemplate::new(link, TemplateStyle::OpenSearch) else {
            continue;
        };
        let offset = |name| {
            url.attribute(name)
                .and_then(|v| v.trim().parse::<u64>().ok())
                .filter(|n| *n <= 1_000_000)
        };
        if let Some(n) = offset("indexOffset") {
            found.index_offset = n;
        }
        if let Some(n) = offset("pageOffset") {
            found.page_offset = n;
        }
        best = Some((rank, found));
    }
    Ok(best.map(|(_, t)| t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SecretPrefix;

    fn template(page: &str, href: &str, style: TemplateStyle) -> SearchTemplate {
        let c = Context::new(page, None).unwrap();
        SearchTemplate::new(c.template_link(href).unwrap(), style).unwrap()
    }

    #[test]
    fn open_search_terms_are_filled_and_encoded() {
        let t = template(
            "https://books.example/opds/",
            "search?q={searchTerms}&p={startPage?}&l={language}&x={atom:author?}",
            TemplateStyle::OpenSearch,
        );
        let filled = t.fill("Moby Dick & whales/100%").unwrap();
        assert_eq!(
            filled.stored(),
            "https://books.example/opds/search?q=Moby%20Dick%20%26%20whales%2F100%25&p=1&l=*&x="
        );
    }

    #[test]
    fn a_template_in_the_path_keeps_its_braces_until_filled() {
        let t = template(
            "https://books.example/opds/",
            "/search/{searchTerms}/",
            TemplateStyle::OpenSearch,
        );
        assert_eq!(
            t.fill("été").unwrap().stored(),
            "https://books.example/search/%C3%A9t%C3%A9/"
        );
    }

    #[test]
    fn uri_templates_fill_the_query() {
        let t = template(
            "https://books.example/opds/v2/catalog",
            "search{?query,title,author}",
            TemplateStyle::Uri,
        );
        assert_eq!(
            t.fill("whale").unwrap().stored(),
            "https://books.example/opds/v2/search?query=whale"
        );
        let t = template("https://books.example/", "/s/{query}", TemplateStyle::Uri);
        assert_eq!(
            t.fill("a b").unwrap().stored(),
            "https://books.example/s/a%20b"
        );
        let t = template(
            "https://books.example/",
            "/s?x=1{&query}",
            TemplateStyle::Uri,
        );
        assert_eq!(
            t.fill("a").unwrap().stored(),
            "https://books.example/s?x=1&query=a"
        );
    }

    #[test]
    fn a_template_with_no_place_for_words_is_no_search() {
        let c = Context::new("https://books.example/", None).unwrap();
        let link = c.template_link("search{?title}").unwrap();
        assert!(SearchTemplate::new(link, TemplateStyle::Uri).is_none());
        let link = c.template_link("search?p={startPage}").unwrap();
        assert!(SearchTemplate::new(link, TemplateStyle::OpenSearch).is_none());
    }

    #[test]
    fn empty_words_fill_nothing() {
        let t = template(
            "https://books.example/",
            "s?q={searchTerms}",
            TemplateStyle::OpenSearch,
        );
        assert_eq!(t.fill("  \u{200b}\t"), Err(FillError::NoWords));
    }

    #[test]
    fn dot_words_are_no_words_and_long_ones_are_refused() {
        let t = template(
            "https://books.example/opds/",
            "/search/{searchTerms}/x",
            TemplateStyle::OpenSearch,
        );
        assert_eq!(t.fill(" .. "), Err(FillError::NoWords));
        assert_eq!(t.fill("."), Err(FillError::NoWords));
        assert_eq!(
            t.fill("...").unwrap().stored(),
            "https://books.example/search/.../x"
        );
        assert_eq!(
            t.fill("a.b").unwrap().stored(),
            "https://books.example/search/a.b/x"
        );
        // A long template, and 500 four-byte characters (twelve bytes each
        // once encoded), pass the 8,192 bytes a link may have.
        let long = template(
            "https://books.example/",
            &format!("/{}/{{searchTerms}}", "a".repeat(3000)),
            TemplateStyle::OpenSearch,
        );
        assert!(long.fill(&"\u{e9}".repeat(500)).is_ok());
        assert_eq!(long.fill(&"\u{1f40b}".repeat(500)), Err(FillError::TooLong));
    }

    #[test]
    fn words_cannot_escape_the_template() {
        let t = template(
            "https://books.example/",
            "s?q={searchTerms}",
            TemplateStyle::OpenSearch,
        );
        let filled = t.fill("x#frag?y=1&z\u{0}\\").unwrap().stored();
        assert_eq!(
            filled,
            "https://books.example/s?q=x%23frag%3Fy%3D1%26z%20%5C"
        );
    }

    #[test]
    fn a_template_under_a_secret_prefix_stays_in_the_stored_form() {
        let secret = SecretPrefix::new("https://books.example/api/opds/KEY12345").unwrap();
        let c = Context::new("https://books.example/api/opds/KEY12345", Some(&secret)).unwrap();
        let link = c
            .template_link("/api/opds/KEY12345/search?q={searchTerms}")
            .unwrap();
        let t = SearchTemplate::new(link, TemplateStyle::OpenSearch).unwrap();
        assert!(t.is_under_secret());
        let filled = t.fill("whale").unwrap();
        assert_eq!(filled.stored(), "secret:/search?q=whale");
        assert!(!format!("{t:?}").contains("KEY12345"));
        assert_eq!(
            filled.address(Some(&secret)).as_deref(),
            Some("https://books.example/api/opds/KEY12345/search?q=whale")
        );
    }

    #[test]
    fn a_description_gives_its_catalog_template() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/">
  <ShortName>Books</ShortName>
  <Url type="text/html" template="https://books.example/html?q={searchTerms}"/>
  <Url type="application/atom+xml" template="/opds/plain?q={searchTerms}"/>
  <Url type="application/atom+xml;profile=opds-catalog;kind=acquisition"
       template="/opds/search?q={searchTerms}&amp;page={startPage?}" pageOffset="0"/>
</OpenSearchDescription>"#;
        let c = Context::new("https://books.example/opds/osd.xml", None).unwrap();
        let t = parse_description(xml, &c).unwrap().unwrap();
        assert_eq!(
            t.fill("whale").unwrap().stored(),
            "https://books.example/opds/search?q=whale&page=0"
        );
    }

    #[test]
    fn a_description_with_a_doctype_or_no_template_is_refused() {
        let c = Context::new("https://books.example/osd.xml", None).unwrap();
        let dtd = br#"<!DOCTYPE x [<!ENTITY a "b">]><OpenSearchDescription/>"#;
        assert_eq!(parse_description(dtd, &c), Err(CatalogError::DocumentType));
        let none = br#"<OpenSearchDescription><Url type="text/html" template="/q={searchTerms}"/></OpenSearchDescription>"#;
        assert_eq!(parse_description(none, &c), Ok(None));
        let file = br#"<OpenSearchDescription><Url template="file:///etc/x?q={searchTerms}"/></OpenSearchDescription>"#;
        assert_eq!(parse_description(file, &c), Ok(None));
        assert_eq!(
            parse_description(b"<feed/>", &c),
            Err(CatalogError::NotACatalog(NotCatalog::OtherXml))
        );
    }
}
