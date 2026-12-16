//! Fuzz target: a catalog page as XML (OPDS 1), and the same bytes as an
//! OpenSearch description. Read with and without a secret prefix. Every
//! link that comes out must be a web address or a stored secret link with
//! no control character, and every row must build. Read with the secret,
//! nothing in the page may hold the key in any form the model's own test,
//! `SecretPrefix::holds`, finds; read without one, the key is just text.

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
                    check(&link.href.stored(), with_secret);
                }
            }
            for link in &page.links {
                check(&link.href.stored(), with_secret);
            }
            if let Some(secret) = with_secret {
                assert!(!secret.holds(&format!("{page:?}")));
            }
        }
        if let Ok(Some(template)) = parse_description(data, &context) {
            if let Ok(link) = template.fill("moby dick") {
                check(&link.stored(), None);
            }
        }
    }
});

fn check(stored: &str, secret: Option<&SecretPrefix>) {
    assert!(
        stored.starts_with("https://")
            || stored.starts_with("http://")
            || stored.starts_with("secret:")
    );
    assert!(!stored.chars().any(char::is_control));
    if let Some(secret) = secret {
        assert!(!secret.holds(stored));
    }
}
