//! The XML kind of catalog, OPDS 1 (Atom), read into the model (the
//! spec's C3, with R1, R2 and R7).
//!
//! Before roxmltree sees a page: the byte limit, UTF-8, and one scan that
//! refuses a document type declaration and nesting deeper than
//! [`MAX_DEPTH`]. roxmltree is then told to refuse a document type too, so
//! no entity is ever defined, let alone expanded.
//!
//! Elements are matched by their local names, so a static feed written
//! without namespaces reads like a server's, and the Dublin Core forms
//! (`dc:title`, `dc:creator`, `dc:language`, `dc:issued`) stand in where
//! the Atom ones are missing. What real servers do is tolerated (C3): no
//! `kind`, wrong media types, levels and books on one page, no next link,
//! no ids, loose dates, an empty author.

use roxmltree::{Document, Node, ParsingOptions};

use crate::model::{
    Accessibility, CatalogError, CatalogKind, Context, DATE_MAX, Entry, Facet, FacetGroup, Link,
    MAX_DEPTH, MAX_ENTRY_LINKS, MAX_FACETS, MAX_INDIRECT, MAX_NAMES, MAX_PAGE_BYTES,
    MAX_PAGE_LINKS, MAX_ROWS, Markup, MediaType, NotCatalog, Page, Paging, Price, Rel, SUMMARY_MAX,
    Series, TEXT_MAX, cap_bytes,
};
use crate::search::{SearchTarget, SearchTemplate, TemplateStyle};

/// The most nodes roxmltree builds for one page. A full page of 5,000
/// entries has a few hundred thousand.
const MAX_NODES: u32 = 500_000;

/// The most attributes, namespace declarations included, on one element.
/// A catalog's elements carry a handful.
pub(crate) const MAX_ELEMENT_ATTRIBUTES: usize = 256;

/// The most attributes in a whole page: about 100 for each of 5,000 rows.
pub(crate) const MAX_PAGE_ATTRIBUTES: usize = 500_000;

/// The most namespace declarations (`xmlns`, `xmlns:x`) on one element.
pub(crate) const MAX_ELEMENT_NAMESPACES: usize = 32;

/// The most namespace declarations in a whole page. Some servers repeat
/// a few on every entry.
pub(crate) const MAX_PAGE_NAMESPACES: usize = 50_000;

/// The Atom namespace.
const ATOM: &str = "http://www.w3.org/2005/Atom";

/// The XHTML namespace: a root in it is a web page.
const XHTML: &str = "http://www.w3.org/1999/xhtml";

/// The Atom threading extension, for `thr:count`.
const THREAD: &str = "http://purl.org/syndication/thread/1.0";

/// The schema.org namespaces an entry's accessibility statements use.
const SCHEMA: [&str; 2] = ["http://schema.org/", "https://schema.org/"];

/// Reads one page of the XML kind. `bytes` should be what
/// [`crate::model::sniff`] called XML; the checks run again here.
pub fn parse(bytes: &[u8], context: &Context<'_>) -> Result<Page, CatalogError> {
    if bytes.len() > MAX_PAGE_BYTES {
        return Err(CatalogError::TooLarge);
    }
    let text = checked_text(bytes)?;
    let doc = parse_xml(text)?;
    let root = doc.root_element();
    let mut page = Page::blank(CatalogKind::Xml);
    match root.tag_name().name() {
        "feed" => read_feed(root, context, &mut page),
        "entry" => {
            let entry = read_entry(root, context, 0);
            page.title = entry.title.clone();
            page.id = Some(entry.id.clone());
            page.updated = entry.updated.clone();
            page.entries.push(entry);
            page.single = true;
        }
        "html" | "head" | "body" => return Err(CatalogError::NotACatalog(NotCatalog::WebPage)),
        _ if root.tag_name().namespace() == Some(XHTML) => {
            return Err(CatalogError::NotACatalog(NotCatalog::WebPage));
        }
        _ => return Err(CatalogError::NotACatalog(NotCatalog::OtherXml)),
    }
    Ok(context.finish(page))
}

/// The page as UTF-8 text, its byte order mark dropped. Catalogs are
/// UTF-8; anything else is unreadable.
pub(crate) fn checked_text(bytes: &[u8]) -> Result<&str, CatalogError> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    std::str::from_utf8(bytes).map_err(|_| CatalogError::Unreadable)
}

/// Parses XML after [`guard`], with a document type refused and the node
/// limit set.
pub(crate) fn parse_xml(text: &str) -> Result<Document<'_>, CatalogError> {
    guard(text)?;
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_NODES,
        ..ParsingOptions::default()
    };
    Document::parse_with_options(text, options).map_err(|e| match e {
        roxmltree::Error::DtdDetected => CatalogError::DocumentType,
        roxmltree::Error::NodesLimitReached => CatalogError::TooLarge,
        _ => CatalogError::Unreadable,
    })
}

/// One scan of the markup before parsing: a document type (or any other
/// `<!` declaration outside comments and CDATA) is refused, and so is
/// nesting deeper than [`MAX_DEPTH`]. roxmltree recurses once per nested
/// element, so this keeps its stack bounded. Attributes and namespace
/// declarations are counted, per element and in the page, and refused as
/// too large past [`MAX_ELEMENT_ATTRIBUTES`], [`MAX_PAGE_ATTRIBUTES`],
/// [`MAX_ELEMENT_NAMESPACES`] and [`MAX_PAGE_NAMESPACES`]. Unterminated
/// markup ends the scan; the parser then refuses it.
pub(crate) fn guard(text: &str) -> Result<(), CatalogError> {
    let mut page_attributes = 0usize;
    let mut page_namespaces = 0usize;
    let b = text.as_bytes();
    let find = |from: usize, pat: &[u8]| -> Option<usize> {
        b.get(from..)?
            .windows(pat.len())
            .position(|w| w == pat)
            .map(|p| from + p + pat.len())
    };
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < b.len() {
        let Some(p) = b[i..].iter().position(|&c| c == b'<') else {
            break;
        };
        i += p;
        let rest = &b[i..];
        let end = if rest.starts_with(b"<!--") {
            find(i + 4, b"-->")
        } else if rest.starts_with(b"<![CDATA[") {
            find(i + 9, b"]]>")
        } else if rest.starts_with(b"<?") {
            find(i + 2, b"?>")
        } else if rest.starts_with(b"<!") {
            return Err(CatalogError::DocumentType);
        } else if rest.starts_with(b"</") {
            depth = depth.saturating_sub(1);
            find(i + 2, b">")
        } else {
            let mut quote = None;
            let mut close = None;
            let mut attributes = 0usize;
            let mut namespaces = 0usize;
            for (k, &c) in rest.iter().enumerate().skip(1) {
                match (quote, c) {
                    (None, b'"' | b'\'') => quote = Some(c),
                    (Some(q), c) if c == q => quote = None,
                    (None, b'>') => {
                        close = Some(k);
                        break;
                    }
                    (None, b'=') => {
                        attributes += 1;
                        page_attributes += 1;
                        if is_namespace_declaration(&rest[..k]) {
                            namespaces += 1;
                            page_namespaces += 1;
                        }
                        if attributes > MAX_ELEMENT_ATTRIBUTES
                            || page_attributes > MAX_PAGE_ATTRIBUTES
                            || namespaces > MAX_ELEMENT_NAMESPACES
                            || page_namespaces > MAX_PAGE_NAMESPACES
                        {
                            return Err(CatalogError::TooLarge);
                        }
                    }
                    _ => {}
                }
            }
            close.map(|k| {
                if rest[k - 1] != b'/' {
                    depth += 1;
                }
                i + k + 1
            })
        };
        if depth > MAX_DEPTH {
            return Err(CatalogError::TooDeep);
        }
        match end {
            Some(e) => i = e,
            None => break,
        }
    }
    Ok(())
}

/// Whether the attribute whose name ends just before an `=` at the end
/// of `before` declares a namespace (`xmlns` or `xmlns:x`). It looks back
/// only over that one name, so the guard stays one pass.
fn is_namespace_declaration(before: &[u8]) -> bool {
    let trimmed = before.trim_ascii_end();
    let start = trimmed
        .iter()
        .rposition(|c| c.is_ascii_whitespace() || matches!(c, b'"' | b'\'' | b'<' | b'='))
        .map_or(0, |p| p + 1);
    let name = &trimmed[start..];
    name == b"xmlns" || name.starts_with(b"xmlns:")
}

/// The most bytes of a node's text read ([`all_text`]): the input budget
/// of the longest field, a summary. Each field is then cut to its own
/// budget before it is reduced or cleaned.
const NODE_TEXT_MAX: usize = SUMMARY_MAX * 8 + 64;

/// The text of a node: every text below it, joined, stopping at
/// [`NODE_TEXT_MAX`] bytes (the last text cut on a character boundary).
fn all_text(node: Node<'_, '_>) -> String {
    let mut out = String::new();
    for t in node.descendants().filter(|n| n.is_text()) {
        if !out.is_empty() {
            out.push(' ');
        }
        let room = NODE_TEXT_MAX.saturating_sub(out.len());
        let piece = t.text().unwrap_or("");
        out.push_str(cap_bytes(piece, room));
        if out.len() >= NODE_TEXT_MAX || piece.len() > room {
            break;
        }
    }
    out
}

/// The child elements of `node` with a local name.
fn children<'a, 'i>(node: Node<'a, 'i>, name: &'a str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children()
        .filter(move |n| n.is_element() && n.tag_name().name() == name)
}

/// The first child element with a local name, an Atom (or no-namespace)
/// one before one of another namespace.
fn child<'a, 'i>(node: Node<'a, 'i>, name: &'a str) -> Option<Node<'a, 'i>> {
    let atom = |n: &Node<'_, '_>| matches!(n.tag_name().namespace(), None | Some(ATOM));
    children(node, name)
        .find(atom)
        .or_else(|| children(node, name).next())
}

/// An attribute by its local name, in any namespace.
fn attr<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|a| a.name() == name)
        .map(|a| a.value())
}

/// A whole number from a server, at most 2^50.
fn number(text: &str) -> Option<u64> {
    text.trim().parse::<u64>().ok().filter(|n| *n < 1 << 50)
}

/// An Atom text construct as plain text, by its `type`. `xhtml` content is
/// already its text nodes; `html` has every tag removed. A construct
/// marked `text`, or not marked, has only the tags of known HTML elements
/// removed, since servers send markup there too; other text between `<`
/// and `>` (`x<y and y>z`, `C++ <templates>`) keeps its words.
fn text_construct(node: Node<'_, '_>, context: &Context<'_>, max: usize) -> String {
    let kind = match attr(node, "type").map(|t| t.trim().to_ascii_lowercase()) {
        Some(t) if t == "xhtml" => Markup::None,
        Some(t) if t == "html" || t == "text/html" => Markup::Html,
        _ => Markup::Text,
    };
    context.markup(&all_text(node), kind, max)
}

/// The feed's own parts and its entries.
fn read_feed(feed: Node<'_, '_>, context: &Context<'_>, page: &mut Page) {
    if let Some(t) = child(feed, "title") {
        page.title = text_construct(t, context, TEXT_MAX);
    }
    page.id = child(feed, "id")
        .map(|n| context.text(&all_text(n)))
        .filter(|s| !s.is_empty());
    page.updated =
        child(feed, "updated").and_then(|n| context.opt_text(Some(&all_text(n)), DATE_MAX));
    page.paging = Paging {
        total: child(feed, "totalResults").and_then(|n| number(&all_text(n))),
        per_page: child(feed, "itemsPerPage").and_then(|n| number(&all_text(n))),
        start_index: child(feed, "startIndex").and_then(|n| number(&all_text(n))),
        current_page: None,
    };
    let own = context.page_link();
    let mut facet_count = 0usize;
    for node in children(feed, "link") {
        let Some(link) = read_link(node, context) else {
            continue;
        };
        match &link.rel {
            Rel::Search => {
                if page.search.is_none() {
                    page.search = search_target(node, link, context);
                }
            }
            Rel::Facet => {
                if facet_count >= MAX_FACETS {
                    continue;
                }
                facet_count += 1;
                let group = attr(node, "facetGroup")
                    .map(|g| context.text(g))
                    .unwrap_or_default();
                let facet = Facet {
                    title: link.title.clone().unwrap_or_default(),
                    href: link.href.clone(),
                    active: attr(node, "activeFacet").is_some_and(|v| v.trim() == "true"),
                    count: link.count,
                };
                match page.facets.iter_mut().find(|g| g.name == group) {
                    Some(g) => g.facets.push(facet),
                    None => page.facets.push(FacetGroup {
                        name: group,
                        facets: vec![facet],
                    }),
                }
            }
            Rel::Next if Some(&link.href) == own.as_ref() => {}
            r if r.is_picture() => {}
            _ => {
                if page.links.len() < MAX_PAGE_LINKS {
                    page.links.push(link);
                }
            }
        }
    }
    for (i, node) in children(feed, "entry").enumerate() {
        if i >= MAX_ROWS {
            page.truncated = true;
            break;
        }
        page.entries.push(read_entry(node, context, i));
    }
}

/// A feed's search link as a search target: an OpenSearch description to
/// fetch, or a template to fill.
fn search_target(node: Node<'_, '_>, link: Link, context: &Context<'_>) -> Option<SearchTarget> {
    if link
        .media_type
        .as_ref()
        .is_some_and(MediaType::is_search_description)
    {
        return Some(SearchTarget::Description(link.href));
    }
    let href = attr(node, "href")?;
    if !href.contains('{') {
        return None;
    }
    let template = context.template_link(href)?;
    SearchTemplate::new(template, TemplateStyle::OpenSearch).map(SearchTarget::Template)
}

/// One `link` element, checked. `None` when its address does not pass.
fn read_link(node: Node<'_, '_>, context: &Context<'_>) -> Option<Link> {
    let rel = Rel::parse(attr(node, "rel").unwrap_or(""));
    let raw = attr(node, "href")?;
    let href = if rel == Rel::Search && raw.contains('{') {
        // A template; the search reader keeps its braces. The link itself
        // stands with its variables encoded, never fetched as it is.
        context.template_link(raw)?
    } else {
        context.link(raw)?
    };
    let mut link = Link::new(href, rel);
    link.media_type = attr(node, "type").and_then(MediaType::parse);
    link.title = context.opt_text(attr(node, "title"), TEXT_MAX);
    link.length = attr(node, "length").and_then(number);
    link.count = node
        .attributes()
        .find(|a| a.name() == "count" && a.namespace() == Some(THREAD))
        .and_then(|a| number(a.value()));
    link.price = children(node, "price").find_map(|p| {
        let currency = attr(p, "currencycode").or_else(|| attr(p, "currencyCode"))?;
        Price::new(&all_text(p), currency)
    });
    let mut level = children(node, "indirectAcquisition").next();
    while let Some(n) = level {
        if link.indirect.len() >= MAX_INDIRECT {
            break;
        }
        if let Some(m) = attr(n, "type").and_then(MediaType::parse) {
            link.indirect.push(m);
        }
        level = children(n, "indirectAcquisition").next();
    }
    Some(link)
}

/// Names from `author` or `contributor` elements (their `name`, or their
/// text), then from a Dublin Core element.
fn names(node: Node<'_, '_>, atom: &str, dc: &str, context: &Context<'_>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let atom_names = children(node, atom).map(|a| match child(a, "name") {
        Some(n) => all_text(n),
        None => all_text(a),
    });
    let dc_names = children(node, dc).map(all_text);
    for name in atom_names.chain(dc_names) {
        let name = context.text(&name);
        if !name.is_empty() && !out.contains(&name) && out.len() < MAX_NAMES {
            out.push(name);
        }
    }
    out
}

/// One entry, the `index`th of its page.
fn read_entry(node: Node<'_, '_>, context: &Context<'_>, index: usize) -> Entry {
    let mut links = Vec::new();
    for l in children(node, "link") {
        if links.len() >= MAX_ENTRY_LINKS {
            break;
        }
        if let Some(link) = read_link(l, context)
            && !link.rel.is_picture()
        {
            links.push(link);
        }
    }
    let id = child(node, "id")
        .map(|n| context.text(&all_text(n)))
        .filter(|s| !s.is_empty())
        .or_else(|| links.first().map(|l| l.href.stored()))
        .unwrap_or_else(|| format!("entry-{}", index + 1));
    let mut entry = Entry::blank(id);
    entry.links = links;
    if let Some(t) = child(node, "title") {
        entry.title = text_construct(t, context, TEXT_MAX);
    }
    entry.authors = names(node, "author", "creator", context);
    entry.contributors = names(node, "contributor", "contributor", context)
        .into_iter()
        .filter(|c| !entry.authors.contains(c))
        .collect();
    entry.language = child(node, "language").and_then(|n| context.opt_text(Some(&all_text(n)), 64));
    entry.publisher =
        child(node, "publisher").and_then(|n| context.opt_text(Some(&all_text(n)), TEXT_MAX));
    entry.published = ["issued", "published", "date"]
        .iter()
        .find_map(|name| child(node, name))
        .and_then(|n| context.opt_text(Some(&all_text(n)), DATE_MAX));
    entry.updated =
        child(node, "updated").and_then(|n| context.opt_text(Some(&all_text(n)), DATE_MAX));
    entry.summary = ["summary", "content", "description"]
        .iter()
        .find_map(|name| child(node, name))
        .map(|n| text_construct(n, context, SUMMARY_MAX))
        .filter(|s| !s.is_empty());
    let mut subjects: Vec<String> = Vec::new();
    let labels = children(node, "category").filter_map(|c| {
        attr(c, "label")
            .or_else(|| attr(c, "term"))
            .map(str::to_owned)
    });
    let dc_subjects = children(node, "subject").map(all_text);
    for s in labels.chain(dc_subjects) {
        let s = context.text(&s);
        if !s.is_empty() && !subjects.contains(&s) && subjects.len() < MAX_NAMES {
            subjects.push(s);
        }
    }
    entry.subjects = subjects;
    entry.series = read_series(node, context);
    entry.accessibility = read_accessibility(node, context);
    entry.count = entry
        .links
        .iter()
        .filter(|l| l.is_level())
        .find_map(|l| l.count);
    entry
}

/// A series, from the common extensions: an element named `series` (its
/// text or its `name` attribute) with `series_index` or a `position`
/// attribute.
fn read_series(node: Node<'_, '_>, context: &Context<'_>) -> Option<Series> {
    let s = children(node, "series").next()?;
    let name = attr(s, "name")
        .map(str::to_owned)
        .unwrap_or_else(|| all_text(s));
    let name = context.text(&name);
    if name.is_empty() {
        return None;
    }
    let position = attr(s, "position")
        .or_else(|| attr(s, "index"))
        .map(str::to_owned)
        .or_else(|| children(node, "series_index").next().map(all_text))
        .map(|p| context.limited(&p, 16))
        .filter(|p| !p.is_empty());
    Some(Series { name, position })
}

/// schema.org accessibility statements in an entry, when a catalog sends
/// them as elements; most send none (D8).
fn read_accessibility(node: Node<'_, '_>, context: &Context<'_>) -> Accessibility {
    let mut a = Accessibility::default();
    let schema = node.children().filter(|n| {
        n.is_element()
            && n.tag_name()
                .namespace()
                .is_some_and(|ns| SCHEMA.contains(&ns))
    });
    for n in schema {
        let value = context.limited(&all_text(n), SUMMARY_MAX);
        if value.is_empty() {
            continue;
        }
        let list = |v: &mut Vec<String>| {
            for part in value.split(',') {
                let part = part.trim();
                if !part.is_empty() && v.len() < MAX_NAMES {
                    v.push(part.chars().take(64).collect());
                }
            }
        };
        match n.tag_name().name() {
            "accessMode" => list(&mut a.access_modes),
            "accessModeSufficient" => {
                let mut set = Vec::new();
                list(&mut set);
                if !set.is_empty() && a.access_modes_sufficient.len() < MAX_NAMES {
                    a.access_modes_sufficient.push(set);
                }
            }
            "accessibilityFeature" => list(&mut a.features),
            "accessibilityHazard" => list(&mut a.hazards),
            "accessibilitySummary" => a.summary = Some(value),
            "conformsTo" => list(&mut a.conforms_to),
            _ => {}
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guard_refuses_a_doctype_and_deep_nesting() {
        assert_eq!(
            guard("<!DOCTYPE feed><feed/>"),
            Err(CatalogError::DocumentType)
        );
        assert_eq!(
            guard("<feed><!ENTITY x 'y'></feed>"),
            Err(CatalogError::DocumentType)
        );
        assert_eq!(
            guard("<feed><!-- <!DOCTYPE no> --><![CDATA[<!DOCTYPE no>]]></feed>"),
            Ok(())
        );
        let deep = "<a>".repeat(MAX_DEPTH + 1);
        assert_eq!(guard(&deep), Err(CatalogError::TooDeep));
        let ok = format!("{}{}", "<a>".repeat(MAX_DEPTH), "</a>".repeat(MAX_DEPTH));
        assert_eq!(guard(&ok), Ok(()));
        let flat = "<a/>".repeat(10_000);
        assert_eq!(guard(&flat), Ok(()));
        assert_eq!(guard("<a title='>'><b x=\"<\"/></a>"), Ok(()));
    }
}
