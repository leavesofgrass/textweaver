//! Fuzz target: a catalog page as XML (OPDS 1), and the same bytes as an
//! OpenSearch description. Read with and without a secret prefix; every
//! link that comes out must be a web address that holds no key, and every
//! row must build.

#![no_main]

use libfuzzer_sys::fuzz_target;
use textweaver_catalog::{Context, Local, RowWords, SecretPrefix, parse_description, parse_page};

const PREFIX: &str = "https://books.example/api/opds/fuzzkey0001";

fuzz_target!(|data: &[u8]| {
    let secret = SecretPrefix::new(PREFIX).expect("a valid prefix");
    let words = RowWords::english();
    for with_secret in [None, Some(&secret)] {
        let context =
            Context::new("https://books.example/api/opds/fuzzkey0001/feed", with_secret)
                .expect("a valid page address");
        if let Ok(page) = parse_page(data, &context, Some("application/atom+xml")) {
            for entry in &page.entries {
                let _ = entry.row(&words, Local::None);
                for link in &entry.links {
                    check(&link.href.stored());
                }
            }
            for link in &page.links {
                check(&link.href.stored());
            }
            assert!(!format!("{page:?}").contains("fuzzkey0001"));
        }
        let _ = parse_description(data, &context);
    }
});

fn check(stored: &str) {
    assert!(
        stored.starts_with("https://") || stored.starts_with("http://") || stored.starts_with("secret:")
    );
    assert!(!stored.contains("fuzzkey0001"));
    assert!(!stored.chars().any(char::is_control));
}
