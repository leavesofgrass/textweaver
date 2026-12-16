//! Fuzz target: a position sync server's answer to a fetch of a book's
//! place (`kosync::read_fetch`), with each status worth trying. Nothing
//! may panic; a place read is within its limits, and its position string
//! is then read and landed in a small fixed book.

#![no_main]

use libfuzzer_sys::fuzz_target;
use textweaver_catalog::kosync::{Fetched, MAX_DEVICE_CHARS, read_fetch};
use textweaver_catalog::position::{
    Book, ChapterStart, Chapters, MAX_PROGRESS_BYTES, land, parse_progress,
};

const NOW: i64 = 1_797_000_000;

fuzz_target!(|data: &[u8]| {
    let chapters = Chapters::new(
        vec![
            ChapterStart {
                itemref: 1,
                start: 0,
            },
            ChapterStart {
                itemref: 2,
                start: 300,
            },
        ],
        3,
        1_000,
    );
    for status in [200, 400, 401, 403, 404, 429, 500, 502] {
        if let Fetched::Place(p) = read_fetch(status, data, NOW) {
            assert!(p.progress.len() <= MAX_PROGRESS_BYTES);
            assert!(p.device.chars().count() <= MAX_DEVICE_CHARS);
            let _ = parse_progress(&p.progress);
            let _ = land(&p.progress, p.fraction, Book::Chapters(&chapters));
            let _ = land(&p.progress, p.fraction, Book::Pages { count: 40 });
        }
    }
});
