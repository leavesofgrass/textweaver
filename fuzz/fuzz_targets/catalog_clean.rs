//! Fuzz target: the cleaner every string from a catalog server goes
//! through, the right-to-left isolation of rows, the loose date reader, and
//! the reader of stored links. The cleaned text holds no control or
//! invisible character and never passes its limit.

#![no_main]

use libfuzzer_sys::fuzz_target;
use textweaver_catalog::{SecretLink, clean_text, date_seconds, isolate};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    for max in [0, 1, 40, 1024] {
        let clean = clean_text(text, max);
        assert!(clean.chars().count() <= max);
        assert!(!clean.chars().any(char::is_control));
        assert_eq!(clean.trim(), clean);
        let _ = isolate(&clean);
    }
    let _ = date_seconds(text);
    if let Some(link) = SecretLink::from_stored(text) {
        assert_eq!(SecretLink::from_stored(&link.stored()), Some(link));
    }
});
