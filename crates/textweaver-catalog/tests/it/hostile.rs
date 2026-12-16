//! Broken and hostile pages (Part M, R1, R7): a document type with
//! entities, links of other schemes, control and invisible characters, a
//! next link to the page itself, pages over the limits, and things that
//! are not catalogs.

use textweaver_catalog::{
    CatalogError, EntryKind, MAX_DEPTH, MAX_PAGE_BYTES, MAX_ROWS, NotCatalog, RowWords,
    SearchTarget, sniff,
};

use crate::read;

#[test]
fn entity_expansion_is_refused_by_the_document_type() {
    let bytes = include_bytes!("../data/hostile-entities.xml");
    assert_eq!(
        read(bytes, "https://books.example/x"),
        Err(CatalogError::DocumentType)
    );
}

#[test]
fn external_entities_are_refused_by_the_document_type() {
    let bytes = include_bytes!("../data/hostile-external.xml");
    assert_eq!(
        read(bytes, "https://books.example/x"),
        Err(CatalogError::DocumentType)
    );
}

#[test]
fn an_undeclared_entity_is_unreadable_not_expanded() {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>&secret;</title></feed>"#;
    assert_eq!(
        read(xml, "https://books.example/x"),
        Err(CatalogError::Unreadable)
    );
}

#[test]
fn only_web_links_pass() {
    let page = read(
        include_bytes!("../data/hostile-links.xml"),
        "https://books.example/opds/hostile.xml",
    )
    .unwrap();
    // The next link to the page itself is dropped; the bad page links too.
    assert!(page.next().is_none());
    assert!(page.up().is_none());
    assert!(page.start().is_none());
    assert!(page.web_page().is_none());
    let every = &page.entries[0];
    let kept: Vec<String> = every.links.iter().map(|l| l.href.stored()).collect();
    assert_eq!(kept, ["https://books.example/good.epub"]);
    // An entry whose only book link was refused has nothing to offer; it
    // is a level that leads nowhere, never a link to the disk.
    let only_bad = &page.entries[1];
    assert!(only_bad.links.is_empty());
    assert_eq!(only_bad.kind(), EntryKind::Level);
    assert!(only_bad.level_link().is_none());
}

#[test]
fn every_stored_link_is_a_web_address() {
    for (bytes, address) in [
        (
            &include_bytes!("../data/hostile-links.xml")[..],
            "https://books.example/opds/hostile.xml",
        ),
        (
            &include_bytes!("../data/hostile-text.json")[..],
            "https://books.example/hostile.json",
        ),
        (
            &include_bytes!("../data/calibre-books.xml")[..],
            "https://calibre.example/opds/x",
        ),
        (
            &include_bytes!("../data/gutenberg-root.xml")[..],
            "https://library.example/ebooks.opds/",
        ),
    ] {
        let page = read(bytes, address).unwrap();
        let links = page
            .links
            .iter()
            .chain(page.entries.iter().flat_map(|e| &e.links));
        for l in links {
            let s = l.href.stored();
            assert!(s.starts_with("https://") || s.starts_with("http://"), "{s}");
            assert!(!s.chars().any(|c| c.is_control() || c == '\\'), "{s:?}");
        }
    }
}

#[test]
fn text_is_cleaned_of_controls_and_invisible_characters() {
    let page = read(
        include_bytes!("../data/hostile-text.xml"),
        "https://books.example/hostile.xml",
    )
    .unwrap();
    assert_eq!(page.title, "Hidden txt.exe marks");
    let first = &page.entries[0];
    assert_eq!(first.title, "Tab and line break and tags and joiners");
    assert_eq!(first.authors, ["Ada Example"]);
    assert_eq!(first.summary.as_deref(), Some("Safe & sound."));

    let page = read(
        include_bytes!("../data/hostile-text.json"),
        "https://books.example/hostile.json",
    )
    .unwrap();
    assert_eq!(page.title, "Controls in JSON [2J");
    assert!(page.next().is_none(), "a next link to the page itself");
    assert!(page.search.is_none(), "a javascript search template");
    let book = &page.entries[0];
    assert_eq!(book.title, "Bell and escape [31m red and softhyphen");
    assert_eq!(book.authors, ["Ada Example", "Bea Exemple"]);
    assert_eq!(book.summary.as_deref(), Some("Fine & dandy."));
    assert_eq!(book.links.len(), 1);
    // A publication that is not an object is skipped; one with broken
    // parts is kept with nothing in them.
    assert_eq!(page.entries.len(), 2);
    assert_eq!(page.entries[1].title, "");
}

#[test]
fn right_to_left_titles_are_isolated_in_rows_only() {
    let page = read(
        include_bytes!("../data/hostile-text.xml"),
        "https://books.example/hostile.xml",
    )
    .unwrap();
    let hebrew = &page.entries[1];
    assert!(!hebrew.title.contains('\u{2068}'));
    let row = hebrew.row(&RowWords::english(), Default::default());
    assert!(
        row.starts_with("\u{2068}ספר הדקדוק (מהדורה 2)\u{2069}, \u{2068}מחבר לדוגמה\u{2069}."),
        "{row:?}"
    );
}

#[test]
fn long_titles_are_whole_in_the_entry_and_cut_in_the_row() {
    let page = read(
        include_bytes!("../data/hostile-text.xml"),
        "https://books.example/hostile.xml",
    )
    .unwrap();
    let long = &page.entries[2];
    assert!(long.title.chars().count() > 150);
    let row = long.row(&RowWords::english(), Default::default());
    let title_part = row.trim_end_matches(" EPUB.").trim_end_matches('.');
    assert!(title_part.chars().count() <= 120, "{row}");
    assert!(long.title.starts_with(title_part), "cut at a word: {row}");
}

#[test]
fn a_page_over_the_byte_limit_is_refused_before_parsing() {
    let mut big = b"<feed>".to_vec();
    big.resize(MAX_PAGE_BYTES + 1, b' ');
    assert_eq!(
        read(&big, "https://books.example/x"),
        Err(CatalogError::TooLarge)
    );
    let mut big = b"{\"navigation\":[".to_vec();
    big.resize(MAX_PAGE_BYTES + 1, b' ');
    assert_eq!(
        read(&big, "https://books.example/x"),
        Err(CatalogError::TooLarge)
    );
}

#[test]
fn deep_nesting_is_refused_in_both_kinds() {
    let xml = format!("<feed>{}", "<x>".repeat(100_000));
    assert_eq!(
        read(xml.as_bytes(), "https://books.example/x"),
        Err(CatalogError::TooDeep)
    );
    let json = format!("{{\"navigation\":{}", "[".repeat(100_000));
    assert_eq!(
        read(json.as_bytes(), "https://books.example/x"),
        Err(CatalogError::TooDeep)
    );
    let ok = format!(
        "<feed>{}{}</feed>",
        "<x>".repeat(MAX_DEPTH - 1),
        "</x>".repeat(MAX_DEPTH - 1)
    );
    assert!(read(ok.as_bytes(), "https://books.example/x").is_ok());
}

#[test]
fn rows_past_the_limit_are_dropped_and_said() {
    let entry = "<entry><title>t</title></entry>";
    let xml = format!("<feed>{}</feed>", entry.repeat(MAX_ROWS + 3));
    let page = read(xml.as_bytes(), "https://books.example/x").unwrap();
    assert_eq!(page.entries.len(), MAX_ROWS);
    assert!(page.truncated);
    let item = r#"{"title":"t","href":"/a","type":"application/opds+json"}"#;
    let json = format!(
        "{{\"metadata\":{{\"title\":\"x\"}},\"navigation\":[{}]}}",
        vec![item; MAX_ROWS + 3].join(",")
    );
    let page = read(json.as_bytes(), "https://books.example/x").unwrap();
    assert_eq!(page.entries.len(), MAX_ROWS);
    assert!(page.truncated);
    let exact = format!("<feed>{}</feed>", entry.repeat(MAX_ROWS));
    assert!(
        !read(exact.as_bytes(), "https://books.example/x")
            .unwrap()
            .truncated
    );
}

#[test]
fn what_is_not_a_catalog_is_named() {
    let not = |k| Err(CatalogError::NotACatalog(k));
    assert_eq!(
        read(
            include_bytes!("../data/web-page.html"),
            "https://books.example/"
        ),
        not(NotCatalog::WebPage)
    );
    assert_eq!(
        read(b"<html><body>hi</body></html>", "https://books.example/"),
        not(NotCatalog::WebPage)
    );
    assert_eq!(
        read(
            b"<?xml version=\"1.0\"?><!-- x --><html xmlns=\"http://www.w3.org/1999/xhtml\"/>",
            "https://books.example/"
        ),
        not(NotCatalog::WebPage)
    );
    assert_eq!(
        read(
            include_bytes!("../data/auth-document.json"),
            "https://books.example/"
        ),
        not(NotCatalog::LibrarySignIn)
    );
    assert_eq!(
        read(b"  \n ", "https://books.example/"),
        not(NotCatalog::Empty)
    );
    assert_eq!(
        read(b"%PDF-1.7", "https://books.example/"),
        not(NotCatalog::Pdf)
    );
    assert_eq!(
        read(b"PK\x03\x04rest", "https://books.example/"),
        not(NotCatalog::Archive)
    );
    assert_eq!(
        read(b"[1,2]", "https://books.example/"),
        not(NotCatalog::OtherJson)
    );
    assert_eq!(
        read(b"{\"a\":1}", "https://books.example/"),
        not(NotCatalog::OtherJson)
    );
    assert_eq!(
        read(b"<rss version=\"2.0\"/>", "https://books.example/"),
        not(NotCatalog::OtherXml)
    );
    assert_eq!(
        read(b"Hello", "https://books.example/"),
        not(NotCatalog::Other)
    );
    assert_eq!(
        read(b"\xff\xfe<\x00f\x00", "https://books.example/"),
        not(NotCatalog::Other)
    );
    assert_eq!(
        read(b"<feed>\xff</feed>", "https://books.example/"),
        Err(CatalogError::Unreadable)
    );
    assert_eq!(
        read(b"{\"navigation\":[", "https://books.example/"),
        Err(CatalogError::Unreadable)
    );
    assert!(sniff(b"\xef\xbb\xbf  <feed/>").is_ok());
}

#[test]
fn a_page_address_must_be_a_web_address() {
    for bad in [
        "file:///etc/x",
        "ftp://books.example/",
        "not an address",
        "https://books.example/\u{7}",
    ] {
        assert_eq!(
            textweaver_catalog::Context::new(bad, None).err(),
            Some(CatalogError::BadAddress),
            "{bad}"
        );
    }
}

#[test]
fn errors_hold_nothing_from_the_server() {
    for e in [
        CatalogError::TooLarge,
        CatalogError::NotACatalog(NotCatalog::WebPage),
        CatalogError::DocumentType,
        CatalogError::TooDeep,
        CatalogError::Unreadable,
        CatalogError::BadAddress,
    ] {
        let text = e.to_string();
        assert!(!text.contains("http"), "{text}");
        assert!(text.len() < 80, "{text}");
    }
}

#[test]
fn a_search_link_that_is_not_a_web_address_is_no_search() {
    let xml = br#"<feed><link rel="search" type="application/opensearchdescription+xml" href="file:///osd.xml"/></feed>"#;
    let page = read(xml, "https://books.example/").unwrap();
    assert!(page.search.is_none());
    let xml = br#"<feed><link rel="search" type="application/opensearchdescription+xml" href="/osd.xml"/></feed>"#;
    let page = read(xml, "https://books.example/").unwrap();
    assert!(matches!(page.search, Some(SearchTarget::Description(_))));
}
