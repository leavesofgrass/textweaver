//! Fuzz target: a position string from another device
//! (`position::parse_progress`), landed in a book with chapters, a paged
//! book and a plain text. Nothing may panic; a chapter landing is inside
//! that chapter.

#![no_main]

use libfuzzer_sys::fuzz_target;
use textweaver_catalog::position::{
    Book, ChapterStart, Chapters, Fraction, Landing, land, parse_progress,
};

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let chapters = Chapters::new(
        vec![
            ChapterStart {
                itemref: 0,
                start: 0,
            },
            ChapterStart {
                itemref: 2,
                start: 400,
            },
        ],
        4,
        1_000,
    );
    let fraction = data
        .first()
        .and_then(|b| Fraction::from_f64(f64::from(*b) / 255.0));
    let _ = parse_progress(&text);
    for book in [
        Book::Chapters(&chapters),
        Book::Pages { count: 12 },
        Book::Text { len: 500 },
    ] {
        let landing = land(&text, fraction, book);
        if let (Landing::Chapter { number, place, .. }, Book::Chapters(c)) = (landing, book) {
            let range = c.range(number).expect("a chapter that exists");
            assert!(range.start <= place && place <= c.text_len());
        }
        let _ = landing.spot(book);
    }
});
