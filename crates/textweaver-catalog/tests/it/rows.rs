//! The row text of a list (R8): the state first, the meaning within 40
//! characters, counts with their unit.

use textweaver_catalog::{Local, RowWords};

use crate::read;

fn rows(bytes: &[u8], address: &str, local: Local) -> Vec<String> {
    let words = RowWords::english();
    read(bytes, address)
        .unwrap()
        .entries
        .iter()
        .map(|e| e.row(&words, local))
        .collect()
}

#[test]
fn a_store_leads_with_the_state() {
    let rows = rows(
        include_bytes!("../data/store.xml"),
        "https://store.example/catalog/new.atom",
        Local::None,
    );
    assert_eq!(
        rows,
        [
            "Buy, 4.99 USD. Sold Book, Ada Example. EPUB.",
            "Borrow. Library Book, Brook Example. EPUB.",
            "Protected. Protected Book, Cole Example, Dee Example and others. EPUB.",
            "Subscribe. Sample Only. EPUB.",
            "Free Book. EPUB.",
        ]
    );
}

#[test]
fn a_sample_alone_says_so() {
    let xml = br#"<feed><entry><title>Taste</title>
      <link rel="http://opds-spec.org/acquisition/sample" type="application/epub+zip" href="/s.epub"/></entry></feed>"#;
    let rows = rows(xml, "https://store.example/", Local::None);
    assert_eq!(rows, ["Sample. Taste. EPUB."]);
}

#[test]
fn what_this_computer_knows_leads_the_row() {
    let page = read(
        include_bytes!("../data/calibre-books.xml"),
        "https://calibre.example/opds/x",
    )
    .unwrap();
    let words = RowWords::english();
    let moby = &page.entries[0];
    assert_eq!(
        moby.row(&words, Local::None),
        "Moby-Dick, Herman Melville. EPUB, MOBI."
    );
    assert_eq!(
        moby.row(&words, Local::Downloaded),
        "Downloaded. Moby-Dick, Herman Melville. EPUB, MOBI."
    );
    assert_eq!(
        moby.row(&words, Local::NewerCopy),
        "Newer copy. Moby-Dick, Herman Melville. EPUB, MOBI."
    );
}

#[test]
fn levels_give_their_count_with_its_unit() {
    let rows = rows(
        include_bytes!("../data/komga-v1.xml"),
        "https://komga.example/opds/v1.2/series",
        Local::None,
    );
    assert_eq!(
        rows,
        [
            "Northern Lights Anthology, 12 entries",
            "Harbor Tales, 1 entry"
        ]
    );
    let rows = rows_of_calibre_root();
    assert_eq!(rows[0], "By Newest");
}

fn rows_of_calibre_root() -> Vec<String> {
    rows(
        include_bytes!("../data/calibre-root.xml"),
        "https://calibre.example/opds",
        Local::None,
    )
}

#[test]
fn the_meaning_comes_within_forty_characters() {
    let page = read(
        include_bytes!("../data/store.xml"),
        "https://store.example/catalog/new.atom",
    )
    .unwrap();
    let words = RowWords::english();
    for entry in &page.entries {
        let row = entry.row(&words, Local::None);
        let head: String = row.chars().take(40).collect();
        // The state, when there is one, and the start of the title are
        // both inside the first 40 characters.
        let title_start: String = entry.title.chars().take(8).collect();
        assert!(head.contains(&title_start), "{row}");
    }
}

#[test]
fn an_untitled_entry_and_unknown_formats_read_plainly() {
    let xml = br#"<feed><entry>
      <link rel="http://opds-spec.org/acquisition" type="application/x-strange" href="/a.bin"/></entry></feed>"#;
    let rows = rows(xml, "https://books.example/", Local::None);
    assert_eq!(rows, ["Untitled."]);
}

#[test]
fn row_words_can_be_translated() {
    let page = read(
        include_bytes!("../data/komga-v1.xml"),
        "https://komga.example/opds/v1.2/series",
    )
    .unwrap();
    let mut words = RowWords::english();
    words.count = Box::new(|n| format!("{n} titres"));
    assert_eq!(
        page.entries[0].row(&words, Local::None),
        "Northern Lights Anthology, 12 titres"
    );
}
