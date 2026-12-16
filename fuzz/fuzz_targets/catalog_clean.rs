//! Fuzz target: the cleaner every string from a catalog server goes
//! through, the markup reducer, the right-to-left isolation of rows, the
//! loose date reader, and the reader of stored links. The cleaned text
//! holds no control or invisible character, no more than three stacked
//! combining marks on one character, never passes its limit, and is
//! trimmed; the reducer never passes its input cap.

#![no_main]

use libfuzzer_sys::fuzz_target;
use textweaver_catalog::{
    MARKUP_INPUT_MAX, MAX_STACKED_MARKS, SecretLink, clean_text, date_seconds, is_invisible,
    isolate, strip_markup,
};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    for max in [0, 1, 40, 1024] {
        let clean = clean_text(text, max);
        assert!(clean.chars().count() <= max);
        assert!(!clean.chars().any(|c| c.is_control() || is_invisible(c)));
        assert_eq!(clean.trim(), clean);
        let mut run = 0;
        for c in clean.chars() {
            if ('\u{300}'..='\u{36f}').contains(&c) {
                run += 1;
                assert!(run <= MAX_STACKED_MARKS);
            } else {
                run = 0;
            }
        }
        let _ = isolate(&clean);
    }
    let reduced = strip_markup(text);
    assert!(reduced.len() <= MARKUP_INPUT_MAX);
    let _ = date_seconds(text);
    if let Some(link) = SecretLink::from_stored(text) {
        assert_eq!(SecretLink::from_stored(&link.stored()), Some(link));
    }
});
