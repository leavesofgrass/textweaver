//! A book's details, one fact a row, in the spec's order (D7), with the
//! publisher's accessibility statements worded as the W3C display guide
//! words them (D8). Format, protection, language and accessibility are
//! always shown; a fact the catalog leaves out is otherwise left out.

use textweaver_catalog::{AccessibilityFacts, BookState, Entry, Link, NotCatalog, Protection};
use textweaver_lexicon::args;
use textweaver_lexicon::i18n::Catalog;

/// The sentence said before a book's actions when it cannot simply be
/// downloaded (Part F): protected, borrowed, sold, by subscription, or a
/// sample. `None` for a book that can.
pub(crate) fn state_sentence(c: &Catalog, entry: &Entry) -> Option<String> {
    let title = entry.title.as_str();
    let id = match entry.state()? {
        BookState::Protected(_) => "catalog-book-protected",
        BookState::Borrow => "catalog-book-borrow",
        BookState::Buy(_) => "catalog-book-buy",
        BookState::Subscribe => "catalog-book-subscribe",
        BookState::Sample => "catalog-book-sample",
    };
    Some(c.fmt(id, &args!["title" => title]))
}

/// A download link's row: its format's name, and its size when the
/// catalog gives one ("EPUB, 1.2 megabytes").
pub(crate) fn format_row(c: &Catalog, link: &Link) -> String {
    let name = link
        .format()
        .map(|f| f.name().to_owned())
        .or_else(|| link.media_type.as_ref().map(|m| m.essence.clone()))
        .unwrap_or_default();
    match link.length {
        Some(bytes) if bytes > 0 => c.fmt(
            "name-catalog-format-size",
            &args!["format" => name, "size" => megabytes(bytes)],
        ),
        _ => c.fmt("name-catalog-format", &args!["format" => name]),
    }
}

/// `bytes` in megabytes with one decimal ("0.4", "12.0").
fn megabytes(bytes: u64) -> String {
    let tenths = (bytes.saturating_mul(10) + 524_288) / 1_048_576;
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// The word for a protection's kind.
fn protection(c: &Catalog, p: Option<Protection>) -> String {
    c.tr(match p {
        None => "name-catalog-protection-none",
        Some(Protection::Lcp) => "name-catalog-protection-lcp",
        Some(Protection::Adobe) => "name-catalog-protection-adobe",
        Some(Protection::Other) => "name-catalog-protection-other",
    })
}

/// What came instead of a catalog, in words.
pub(crate) fn kind_words(c: &Catalog, kind: NotCatalog) -> String {
    c.tr(match kind {
        NotCatalog::Empty => "name-catalog-kind-empty",
        NotCatalog::Pdf => "name-catalog-kind-pdf",
        NotCatalog::Archive => "name-catalog-kind-archive",
        NotCatalog::OtherXml => "name-catalog-kind-xml",
        NotCatalog::OtherJson => "name-catalog-kind-json",
        NotCatalog::WebPage | NotCatalog::LibrarySignIn | NotCatalog::Other => {
            "name-catalog-kind-other"
        }
    })
}

/// The publisher's accessibility statements, each a phrase.
fn accessibility_phrases(c: &Catalog, f: &AccessibilityFacts) -> Vec<String> {
    let pairs: [(Option<bool>, &str, &str); 10] = [
        (
            f.read_aloud_or_braille,
            "name-catalog-a11y-read-aloud",
            "name-catalog-a11y-read-aloud-no",
        ),
        (
            f.appearance_can_be_changed,
            "name-catalog-a11y-appearance",
            "name-catalog-a11y-appearance-no",
        ),
        (
            f.prerecorded_audio,
            "name-catalog-a11y-audio",
            "name-catalog-a11y-audio-no",
        ),
        (
            f.meets_standards,
            "name-catalog-a11y-standards",
            "name-catalog-a11y-standards-no",
        ),
        (
            f.table_of_contents,
            "name-catalog-a11y-toc",
            "name-catalog-a11y-toc-no",
        ),
        (
            f.page_navigation,
            "name-catalog-a11y-pages",
            "name-catalog-a11y-pages-no",
        ),
        (
            f.index,
            "name-catalog-a11y-index",
            "name-catalog-a11y-index-no",
        ),
        (
            f.math_readable,
            "name-catalog-a11y-math",
            "name-catalog-a11y-math-no",
        ),
        (
            f.images_described,
            "name-catalog-a11y-images",
            "name-catalog-a11y-images-no",
        ),
        (f.no_hazards, "name-catalog-a11y-no-hazards", ""),
    ];
    let mut out: Vec<String> = pairs
        .iter()
        .filter_map(|(v, yes, no)| match v {
            Some(true) => Some(c.tr(yes)),
            Some(false) if !no.is_empty() => Some(c.tr(no)),
            _ => None,
        })
        .collect();
    if !f.hazards.is_empty() {
        out.push(c.fmt(
            "name-catalog-a11y-hazards",
            &args!["list" => f.hazards.join(", ")],
        ));
    }
    out
}

/// Every fact of `entry`, one row each, in D7's order. `server` is the
/// saved server's name and `host` its host name, never its address.
pub(crate) fn facts(c: &Catalog, entry: &Entry, server: &str, host: &str) -> Vec<String> {
    let mut rows = Vec::new();
    if let Some(s) = state_sentence(c, entry) {
        rows.push(s);
    }
    let title = if entry.title.is_empty() {
        c.tr("name-catalog-row-untitled")
    } else {
        entry.title.clone()
    };
    rows.push(c.fmt("name-catalog-fact-title", &args!["title" => title]));
    if !entry.authors.is_empty() {
        rows.push(c.fmt(
            "name-catalog-fact-author",
            &args!["author" => entry.authors.join(", ")],
        ));
    }
    if let Some(series) = &entry.series {
        rows.push(match &series.position {
            Some(n) => c.fmt(
                "name-catalog-fact-series-number",
                &args!["series" => series.name.as_str(), "number" => n.as_str()],
            ),
            None => c.fmt(
                "name-catalog-fact-series",
                &args!["series" => series.name.as_str()],
            ),
        });
    }
    let formats: Vec<String> = entry
        .downloads()
        .into_iter()
        .map(|l| format_row(c, l))
        .filter(|s| !s.is_empty())
        .collect();
    rows.push(if formats.is_empty() {
        c.tr("name-catalog-fact-formats-none")
    } else {
        c.fmt(
            "name-catalog-fact-formats",
            &args!["formats" => formats.join("; ")],
        )
    });
    rows.push(match &entry.language {
        Some(l) if !l.is_empty() => c.fmt("name-catalog-fact-language", &args!["language" => l]),
        _ => c.tr("name-catalog-fact-language-none"),
    });
    if let Some(p) = entry.publisher.as_ref().filter(|p| !p.is_empty()) {
        rows.push(c.fmt("name-catalog-fact-publisher", &args!["publisher" => p]));
    }
    if let Some(d) = entry.published.as_ref().filter(|d| !d.is_empty()) {
        rows.push(c.fmt("name-catalog-fact-published", &args!["date" => d]));
    }
    rows.push(c.fmt(
        "name-catalog-fact-protection",
        &args!["kind" => protection(c, entry.protection())],
    ));
    let a = &entry.accessibility;
    if a.is_given() {
        let phrases = accessibility_phrases(c, &a.facts());
        if !phrases.is_empty() {
            rows.push(c.fmt(
                "name-catalog-fact-accessibility",
                &args!["facts" => phrases.join("; ")],
            ));
        }
        if !a.conforms_to.is_empty() {
            rows.push(c.fmt(
                "name-catalog-fact-conformance",
                &args!["list" => a.conforms_to.join(", ")],
            ));
        }
        if let Some(by) = a.certified_by.as_ref().filter(|b| !b.is_empty()) {
            rows.push(c.fmt("name-catalog-fact-certified", &args!["name" => by]));
        }
        if let Some(s) = a.summary.as_ref().filter(|s| !s.is_empty()) {
            rows.push(c.fmt("name-catalog-fact-a11y-summary", &args!["summary" => s]));
        }
        if phrases.is_empty() && a.conforms_to.is_empty() && a.summary.is_none() {
            rows.push(c.tr("name-catalog-accessibility-none"));
        }
    } else {
        rows.push(c.tr("name-catalog-accessibility-none"));
    }
    if let Some(s) = entry.summary.as_ref().filter(|s| !s.is_empty()) {
        rows.push(c.fmt("name-catalog-fact-summary", &args!["summary" => s]));
    }
    if !entry.subjects.is_empty() {
        rows.push(c.fmt(
            "name-catalog-fact-subjects",
            &args!["subjects" => entry.subjects.join(", ")],
        ));
    }
    rows.push(c.fmt(
        "name-catalog-fact-catalog",
        &args!["server" => server, "host" => host],
    ));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_in_megabytes_with_one_decimal() {
        assert_eq!(megabytes(1_048_576), "1.0");
        assert_eq!(megabytes(1_258_291), "1.2");
        assert_eq!(megabytes(400_000), "0.4");
    }
}
