//! The JSON kind of catalog, OPDS 2, read into the same model (the spec's
//! C4, with R1, R2 and R7).
//!
//! The same limits as the XML kind hold, plus a nesting limit checked by
//! one scan before serde_json sees the text. A feed's navigation gives
//! levels, its publications books, and its groups levels (a group with
//! its own `self` link is one level; a group without one gives its items
//! directly). A publication's `accessibility` statements are read when
//! present (D8).

use serde_json::{Map, Value};

use crate::model::{
    Accessibility, CatalogError, CatalogKind, Context, DATE_MAX, Entry, Facet, FacetGroup, Link,
    MAX_DEPTH, MAX_ENTRY_LINKS, MAX_FACETS, MAX_INDIRECT, MAX_NAMES, MAX_PAGE_BYTES,
    MAX_PAGE_LINKS, MAX_ROWS, Markup, MediaType, NotCatalog, Page, Paging, Price, Rel, SUMMARY_MAX,
    Series, TEXT_MAX,
};
use crate::search::{SearchTarget, SearchTemplate, TemplateStyle};

/// Reads one page of the JSON kind. `media_type`, the answer's header,
/// tells a publication from a feed when the content leaves it open (C2).
pub fn parse(
    bytes: &[u8],
    context: &Context<'_>,
    media_type: Option<&str>,
) -> Result<Page, CatalogError> {
    if bytes.len() > MAX_PAGE_BYTES {
        return Err(CatalogError::TooLarge);
    }
    let text = crate::opds1::checked_text(bytes)?;
    depth_ok(text)?;
    let value: Value = serde_json::from_str(text).map_err(|_| CatalogError::Unreadable)?;
    let Value::Object(root) = value else {
        return Err(CatalogError::NotACatalog(NotCatalog::OtherJson));
    };
    if root.contains_key("authentication") && !root.contains_key("metadata") {
        return Err(CatalogError::NotACatalog(NotCatalog::LibrarySignIn));
    }
    let collections = ["navigation", "publications", "groups"]
        .iter()
        .any(|k| root.contains_key(*k));
    let said_publication = media_type
        .and_then(MediaType::parse)
        .is_some_and(|m| m.essence == "application/opds-publication+json");
    let mut page = Page::blank(CatalogKind::Json);
    if said_publication || (!collections && looks_like_publication(&root, context)) {
        let entry = read_publication(&root, context, 0);
        page.title = entry.title.clone();
        page.id = Some(entry.id.clone());
        page.updated = entry.updated.clone();
        page.entries.push(entry);
        page.single = true;
        return Ok(context.finish(page));
    }
    if !collections {
        return Err(CatalogError::NotACatalog(NotCatalog::OtherJson));
    }
    read_feed(&root, context, &mut page);
    Ok(context.finish(page))
}

/// One scan of the text: arrays and objects nested deeper than
/// [`MAX_DEPTH`] are refused before serde_json recurses into them.
pub(crate) fn depth_ok(text: &str) -> Result<(), CatalogError> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for &b in text.as_bytes() {
        if in_string {
            match (escaped, b) {
                (true, _) => escaped = false,
                (false, b'\\') => escaped = true,
                (false, b'"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(CatalogError::TooDeep);
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

/// Whether an object with no collections is a publication: it has
/// metadata and at least one book link.
fn looks_like_publication(root: &Map<String, Value>, context: &Context<'_>) -> bool {
    root.get("metadata").is_some_and(Value::is_object)
        && links(root.get("links"), context).iter().any(Link::is_book)
}

/// A string, or the best value of a language map (`en`, then `und`, then
/// the first).
fn string_or_map(value: Option<&Value>) -> Option<&str> {
    match value? {
        Value::String(s) => Some(s),
        Value::Object(map) => ["en", "und"]
            .iter()
            .find_map(|k| map.get(*k).and_then(Value::as_str))
            .or_else(|| map.values().find_map(Value::as_str)),
        _ => None,
    }
}

/// A whole number, written as a number or a string, at most 2^50.
fn number(value: Option<&Value>) -> Option<u64> {
    let n = match value? {
        Value::Number(n) => n.as_u64()?,
        Value::String(s) => s.trim().parse().ok()?,
        _ => return None,
    };
    (n < 1 << 50).then_some(n)
}

/// Names: a string, an object with a `name`, or an array of either.
fn names(value: Option<&Value>, context: &Context<'_>, out: &mut Vec<String>) {
    let Some(value) = value else {
        return;
    };
    let one = |v: &Value| match v {
        Value::Object(o) => string_or_map(o.get("name")).map(str::to_owned),
        v => string_or_map(Some(v)).map(str::to_owned),
    };
    let items: Vec<&Value> = match value {
        Value::Array(a) => a.iter().take(MAX_NAMES * 2).collect(),
        v => vec![v],
    };
    for v in items {
        if let Some(name) = one(v) {
            let name = context.text(&name);
            if !name.is_empty() && !out.contains(&name) && out.len() < MAX_NAMES {
                out.push(name);
            }
        }
    }
}

/// Plain strings: a string, or an array of strings.
fn strings(value: Option<&Value>, max_chars: usize, context: &Context<'_>) -> Vec<String> {
    let items: Vec<&Value> = match value {
        Some(Value::Array(a)) => a.iter().take(MAX_NAMES).collect(),
        Some(v) => vec![v],
        None => Vec::new(),
    };
    items
        .into_iter()
        .filter_map(Value::as_str)
        .map(|s| context.limited(s, max_chars))
        .filter(|s| !s.is_empty())
        .collect()
}

/// The relation names of a link object: a string or an array.
fn rel_names(object: &Map<String, Value>) -> Vec<&str> {
    match object.get("rel") {
        Some(Value::String(s)) => vec![s.as_str()],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).take(16).collect(),
        _ => Vec::new(),
    }
}

/// One link object, checked. `None` when its address does not pass.
fn link(value: &Value, context: &Context<'_>) -> Option<Link> {
    let object = value.as_object()?;
    let names = rel_names(object);
    let rels: Vec<Rel> = names.iter().map(|n| Rel::parse(n)).collect();
    let rel = rels
        .iter()
        .find(|r| !matches!(r, Rel::Other(_) | Rel::SelfLink))
        .or_else(|| rels.first())
        .cloned()
        .unwrap_or(Rel::Alternate);
    let raw = object.get("href")?.as_str()?;
    let templated = object.get("templated").and_then(Value::as_bool) == Some(true);
    let href = if templated {
        context.template_link(raw)?
    } else {
        context.link(raw)?
    };
    let mut link = Link::new(href, rel);
    link.templated = templated;
    link.media_type = object
        .get("type")
        .and_then(Value::as_str)
        .and_then(MediaType::parse);
    link.title = context.opt_text(object.get("title").and_then(Value::as_str), TEXT_MAX);
    link.length = number(object.get("length"));
    if let Some(Value::Object(props)) = object.get("properties") {
        link.count = number(props.get("numberOfItems"));
        if let Some(Value::Object(price)) = props.get("price") {
            let value = match price.get("value") {
                Some(Value::Number(n)) => Some(n.to_string()),
                Some(Value::String(s)) => Some(s.clone()),
                _ => None,
            };
            let currency = price.get("currency").and_then(Value::as_str);
            link.price = value.zip(currency).and_then(|(v, c)| Price::new(&v, c));
        }
        let mut level = props.get("indirectAcquisition").and_then(first_object);
        while let Some(o) = level {
            if link.indirect.len() >= MAX_INDIRECT {
                break;
            }
            if let Some(m) = o
                .get("type")
                .and_then(Value::as_str)
                .and_then(MediaType::parse)
            {
                link.indirect.push(m);
            }
            level = o.get("child").and_then(first_object);
        }
    }
    Some(link)
}

/// The first object of an array, or the object itself.
fn first_object(value: &Value) -> Option<&Map<String, Value>> {
    match value {
        Value::Array(a) => a.first()?.as_object(),
        Value::Object(o) => Some(o),
        _ => None,
    }
}

/// The link objects of an array, checked, pictures left out, at most
/// [`MAX_ENTRY_LINKS`].
fn links(value: Option<&Value>, context: &Context<'_>) -> Vec<Link> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .take(MAX_ENTRY_LINKS * 4)
        .filter_map(|v| link(v, context))
        .filter(|l| !l.rel.is_picture())
        .take(MAX_ENTRY_LINKS)
        .collect()
}

/// The feed's metadata, links, facets and collections.
fn read_feed(root: &Map<String, Value>, context: &Context<'_>, page: &mut Page) {
    if let Some(Value::Object(meta)) = root.get("metadata") {
        page.title = context.text(string_or_map(meta.get("title")).unwrap_or(""));
        page.id = context.opt_text(meta.get("identifier").and_then(Value::as_str), TEXT_MAX);
        page.updated = context.opt_text(meta.get("modified").and_then(Value::as_str), DATE_MAX);
        page.paging = Paging {
            total: number(meta.get("numberOfItems")),
            per_page: number(meta.get("itemsPerPage")),
            start_index: None,
            current_page: number(meta.get("currentPage")),
        };
    }
    let own = context.page_link();
    if let Some(Value::Array(items)) = root.get("links") {
        for value in items.iter().take(MAX_PAGE_LINKS * 4) {
            let Some(l) = link(value, context) else {
                continue;
            };
            match &l.rel {
                Rel::Search => {
                    if page.search.is_none() {
                        page.search = search_target(l);
                    }
                }
                Rel::Next if Some(&l.href) == own.as_ref() => {}
                r if r.is_picture() => {}
                _ => {
                    if page.links.len() < MAX_PAGE_LINKS {
                        page.links.push(l);
                    }
                }
            }
        }
    }
    read_facets(root.get("facets"), context, page);
    let mut rows = Rows::default();
    collect(root, context, page, &mut rows);
    if let Some(Value::Array(groups)) = root.get("groups") {
        for group in groups.iter().filter_map(Value::as_object) {
            if rows.full(page) {
                break;
            }
            let own_link = links(group.get("links"), context)
                .into_iter()
                .find(|l| l.rel == Rel::SelfLink);
            match own_link {
                Some(mut l) => {
                    let meta = group.get("metadata").and_then(Value::as_object);
                    let title = meta
                        .and_then(|m| string_or_map(m.get("title")))
                        .unwrap_or("");
                    let mut entry = Entry::blank(l.href.stored());
                    entry.title = context.text(title);
                    entry.count = meta.and_then(|m| number(m.get("numberOfItems")));
                    l.rel = Rel::Subsection;
                    entry.links.push(l);
                    rows.push(page, entry);
                }
                None => collect(group, context, page, &mut rows),
            }
        }
    }
}

/// Counts rows across a feed's collections, so [`MAX_ROWS`] holds for
/// them together.
#[derive(Default)]
struct Rows {
    index: usize,
}

impl Rows {
    /// Whether the page is full; marks it truncated.
    fn full(&self, page: &mut Page) -> bool {
        if page.entries.len() >= MAX_ROWS {
            page.truncated = true;
            true
        } else {
            false
        }
    }

    /// Adds a row unless the page is full.
    fn push(&mut self, page: &mut Page, entry: Entry) {
        if !self.full(page) {
            page.entries.push(entry);
        }
        self.index += 1;
    }
}

/// A collection's navigation (levels) and publications (books).
fn collect(
    collection: &Map<String, Value>,
    context: &Context<'_>,
    page: &mut Page,
    rows: &mut Rows,
) {
    if let Some(Value::Array(items)) = collection.get("navigation") {
        for item in items {
            if rows.full(page) {
                return;
            }
            let Some(mut l) = link(item, context) else {
                continue;
            };
            let mut entry = Entry::blank(l.href.stored());
            entry.title = l.title.clone().unwrap_or_default();
            entry.count = l.count;
            if !matches!(l.rel, Rel::Subsection | Rel::Alternate | Rel::Start) && !l.is_level() {
                l.rel = Rel::Subsection;
            }
            entry.links.push(l);
            rows.push(page, entry);
        }
    }
    if let Some(Value::Array(items)) = collection.get("publications") {
        for item in items {
            if rows.full(page) {
                return;
            }
            if let Some(object) = item.as_object() {
                let entry = read_publication(object, context, rows.index);
                rows.push(page, entry);
            }
        }
    }
}

/// A feed's search link as a search target: an OpenSearch description, or
/// a template with `query`.
fn search_target(link: Link) -> Option<SearchTarget> {
    if link
        .media_type
        .as_ref()
        .is_some_and(MediaType::is_search_description)
    {
        return Some(SearchTarget::Description(link.href));
    }
    if !link.templated {
        return None;
    }
    SearchTemplate::new(link.href, TemplateStyle::Uri).map(SearchTarget::Template)
}

/// The facets: each with a title and links; a link marked `self` is the
/// choice in effect.
fn read_facets(value: Option<&Value>, context: &Context<'_>, page: &mut Page) {
    let Some(Value::Array(groups)) = value else {
        return;
    };
    let mut count = 0usize;
    for group in groups.iter().filter_map(Value::as_object) {
        let name = group
            .get("metadata")
            .and_then(Value::as_object)
            .and_then(|m| string_or_map(m.get("title")))
            .map(|t| context.text(t))
            .unwrap_or_default();
        let mut facets = Vec::new();
        if let Some(Value::Array(items)) = group.get("links") {
            for item in items {
                if count >= MAX_FACETS {
                    break;
                }
                let Some(l) = link(item, context) else {
                    continue;
                };
                let active = item
                    .as_object()
                    .is_some_and(|o| rel_names(o).contains(&"self"));
                count += 1;
                facets.push(Facet {
                    title: l.title.clone().unwrap_or_default(),
                    href: l.href,
                    active,
                    count: l.count,
                });
            }
        }
        if !facets.is_empty() {
            page.facets.push(FacetGroup { name, facets });
        }
    }
}

/// One publication, the `index`th of its page.
fn read_publication(object: &Map<String, Value>, context: &Context<'_>, index: usize) -> Entry {
    let empty = Map::new();
    let meta = object
        .get("metadata")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let entry_links = links(object.get("links"), context);
    let id = meta
        .get("identifier")
        .or_else(|| meta.get("@id"))
        .and_then(Value::as_str)
        .map(|s| context.text(s))
        .filter(|s| !s.is_empty())
        .or_else(|| entry_links.first().map(|l| l.href.stored()))
        .unwrap_or_else(|| format!("entry-{}", index + 1));
    let mut entry = Entry::blank(id);
    entry.links = entry_links;
    entry.title = context.text(string_or_map(meta.get("title")).unwrap_or(""));
    names(meta.get("author"), context, &mut entry.authors);
    for role in [
        "contributor",
        "translator",
        "editor",
        "artist",
        "illustrator",
        "narrator",
        "colorist",
        "penciler",
        "inker",
        "letterer",
    ] {
        names(meta.get(role), context, &mut entry.contributors);
    }
    entry.contributors.retain(|c| !entry.authors.contains(c));
    entry.language = strings(meta.get("language"), 64, context)
        .into_iter()
        .next();
    let mut publishers = Vec::new();
    names(meta.get("publisher"), context, &mut publishers);
    entry.publisher = publishers.into_iter().next();
    entry.published = context.opt_text(meta.get("published").and_then(Value::as_str), DATE_MAX);
    entry.updated = context.opt_text(meta.get("modified").and_then(Value::as_str), DATE_MAX);
    entry.summary = meta
        .get("description")
        .and_then(Value::as_str)
        .map(|s| context.markup(s, Markup::Text, SUMMARY_MAX))
        .filter(|s| !s.is_empty());
    names(meta.get("subject"), context, &mut entry.subjects);
    entry.series = meta
        .get("belongsTo")
        .and_then(Value::as_object)
        .and_then(|b| b.get("series"))
        .and_then(first_object)
        .and_then(|s| {
            let name = context.text(string_or_map(s.get("name"))?);
            let position = match s.get("position") {
                Some(Value::Number(n)) => Some(n.to_string()),
                Some(Value::String(p)) => Some(p.clone()),
                _ => None,
            }
            .map(|p| context.limited(&p, 16))
            .filter(|p| !p.is_empty());
            (!name.is_empty()).then_some(Series { name, position })
        });
    if let Some(Value::Object(a)) = meta.get("accessibility") {
        entry.accessibility = read_accessibility(a, context);
    }
    entry
}

/// A publication's accessibility statements (Readium's form of
/// schema.org's properties).
fn read_accessibility(a: &Map<String, Value>, context: &Context<'_>) -> Accessibility {
    let mut out = Accessibility {
        conforms_to: strings(a.get("conformsTo"), 256, context),
        summary: context.opt_text(a.get("summary").and_then(Value::as_str), SUMMARY_MAX),
        access_modes: strings(a.get("accessMode"), 64, context),
        features: strings(a.get("feature"), 64, context),
        hazards: strings(a.get("hazard"), 64, context),
        ..Accessibility::default()
    };
    out.certified_by = a
        .get("certification")
        .and_then(Value::as_object)
        .and_then(|c| c.get("certifiedBy"))
        .and_then(Value::as_str)
        .and_then(|s| context.opt_text(Some(s), TEXT_MAX));
    if let Some(Value::Array(sets)) = a.get("accessModeSufficient") {
        for set in sets.iter().take(MAX_NAMES) {
            let modes = match set {
                Value::String(s) => s
                    .split(',')
                    .map(|m| context.limited(m, 64))
                    .filter(|m| !m.is_empty())
                    .collect(),
                v => strings(Some(v), 64, context),
            };
            if !modes.is_empty() {
                out.access_modes_sufficient.push(modes);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_nesting_is_refused_before_parsing() {
        let deep = "[".repeat(MAX_DEPTH + 1);
        assert_eq!(depth_ok(&deep), Err(CatalogError::TooDeep));
        let ok = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
        assert_eq!(depth_ok(&ok), Ok(()));
        let strings = format!("[\"{}\\\"\"]", "[".repeat(500));
        assert_eq!(depth_ok(&strings), Ok(()));
    }
}
