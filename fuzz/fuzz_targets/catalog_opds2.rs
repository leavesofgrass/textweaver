//! Fuzz target: a catalog page as JSON (OPDS 2), read as a feed and as a
//! single publication, with and without a secret prefix. Every link that
//! comes out must be a web address or a stored secret link; read with the
//! secret, nothing in the page may hold the key; and a search template
//! must fill without panicking.

#![no_main]

use libfuzzer_sys::fuzz_target;
use textweaver_catalog::{Context, Local, RowWords, SearchTarget, SecretPrefix, parse_page};

const PREFIX: &str = "https://books.example/api/opds/fuzzkey0002";

fuzz_target!(|data: &[u8]| {
    let secret = SecretPrefix::new(PREFIX).expect("a valid prefix");
    let words = RowWords::english();
    for with_secret in [None, Some(&secret)] {
        let context = Context::new("https://books.example/api/opds/fuzzkey0002/v2", with_secret)
            .expect("a valid page address");
        for media_type in [
            Some("application/opds+json"),
            Some("application/opds-publication+json"),
        ] {
            let Ok(page) = parse_page(data, &context, media_type) else {
                continue;
            };
            for entry in &page.entries {
                let _ = entry.row(&words, Local::Downloaded);
                let _ = entry.accessibility.facts();
                for link in &entry.links {
                    let stored = link.href.stored();
                    assert!(
                        stored.starts_with("https://")
                            || stored.starts_with("http://")
                            || stored.starts_with("secret:")
                    );
                }
            }
            if let Some(SearchTarget::Template(t)) = &page.search {
                let _ = t.fill("moby dick & co/?#");
                let _ = t.fill("..");
            }
            if let Some(secret) = with_secret {
                assert!(!secret.holds(&format!("{page:?}")));
            }
        }
    }
});
