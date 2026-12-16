//! Fuzz target: a catalog page as JSON (OPDS 2), read as a feed and as a
//! single publication. Every link that comes out must be a web address,
//! and a search template must fill without panicking.

#![no_main]

use libfuzzer_sys::fuzz_target;
use textweaver_catalog::{Context, Local, RowWords, SearchTarget, parse_page};

fuzz_target!(|data: &[u8]| {
    let words = RowWords::english();
    let context = Context::new("https://books.example/opds/v2/catalog", None)
        .expect("a valid page address");
    for media_type in [
        Some("application/opds+json"),
        Some("application/opds-publication+json"),
    ] {
        if let Ok(page) = parse_page(data, &context, media_type) {
            for entry in &page.entries {
                let _ = entry.row(&words, Local::Downloaded);
                let _ = entry.accessibility.facts();
                for link in &entry.links {
                    let stored = link.href.stored();
                    assert!(stored.starts_with("https://") || stored.starts_with("http://"));
                }
            }
            if let Some(SearchTarget::Template(t)) = &page.search {
                let _ = t.fill("moby dick & co/?#");
            }
        }
    }
});
