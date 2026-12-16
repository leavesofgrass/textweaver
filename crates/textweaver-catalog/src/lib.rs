//! Book catalogs (OPDS) and reading position sync (KOSync) for textweaver,
//! with no network code (beta 7).
//!
//! Every function here takes bytes or values and returns values, so each
//! part is tested and fuzzed without a server. Fetching is the app's and
//! `textweaver-components`' work; this crate never opens a connection,
//! and `cargo xtask deps --check` keeps every network crate out of it.
//!
//! The guides call the standards by their plain names: a "catalog" is an
//! OPDS feed, and "position sync" is KOReader's KOSync protocol.

/// The catalog model both readers fill: a page with its title, links,
/// facets and entries; an entry as a level to enter or a book with its
/// formats, protection and accessibility statements.
pub mod model;

/// The XML kind of catalog (OPDS 1, Atom): read into [`model`], with a
/// DOCTYPE refused, the byte and depth limits applied first, and relative
/// links resolved against the address the page came from.
pub mod opds1;

/// The JSON kind of catalog (OPDS 2): read into the same [`model`], with
/// the same limits and a nesting limit.
pub mod opds2;

/// Search: an OpenSearch description's template, or OPDS 2's templated
/// link, filled with the reader's words, percent-encoded.
pub mod search;

pub use model::{
    Accessibility, AccessibilityFacts, Acquisition, BookState, CatalogError, CatalogKind, Context,
    Entry, EntryKind, Facet, FacetGroup, Format, Link, Local, MARKUP_INPUT_MAX, MAX_DEPTH,
    MAX_PAGE_BYTES, MAX_ROWS, MAX_STACKED_MARKS, MIN_KEY_CHARS, MediaType, NotCatalog, Page,
    Paging, Price, Protection, ROW_TITLE_MAX, Rel, RowWords, SUMMARY_MAX, SecretLink, SecretPrefix,
    Series, TEXT_MAX, clean_text, date_seconds, is_invisible, isolate, parse_page, sniff,
    strip_markup,
};
pub use search::{FillError, SearchTarget, SearchTemplate, TemplateStyle, parse_description};

/// KOSync's wire forms: the sign-in headers and key, the place sent and
/// the place received, read within the limits a hostile server is held to.
pub mod kosync;

/// The document fingerprint position sync names a book by: KOReader's
/// partial MD5 over up to twelve samples, or the MD5 of the file's name.
pub mod fingerprint;

/// The position rules: the chapter form sent, and how a place received is
/// placed in a book, never moving to another chapter on a percentage.
pub mod position;
