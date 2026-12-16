//! Pages modeled on each server family the research read (C3, C4, C5).

use textweaver_catalog::{
    Acquisition, CatalogKind, EntryKind, Format, Rel, SearchTarget, TemplateStyle,
    parse_description,
};

use crate::read;

#[test]
fn calibre_root_is_levels_with_an_opensearch_description() {
    let page = read(
        include_bytes!("../data/calibre-root.xml"),
        "https://calibre.example/opds",
    )
    .unwrap();
    assert_eq!(page.kind, CatalogKind::Xml);
    assert_eq!(page.title, "calibre Library");
    assert_eq!(page.entries.len(), 4);
    assert!(page.entries.iter().all(|e| e.kind() == EntryKind::Level));
    let first = &page.entries[0];
    assert_eq!(first.title, "By Newest");
    assert_eq!(
        first.level_link().unwrap().href.stored(),
        "https://calibre.example/opds/navcatalog/4f6e6577657374"
    );
    assert_eq!(
        page.start().unwrap().stored(),
        "https://calibre.example/opds"
    );
    match &page.search {
        Some(SearchTarget::Description(link)) => {
            assert_eq!(link.stored(), "https://calibre.example/opds/search");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn calibre_books_read_xhtml_content_and_skip_pictures() {
    let page = read(
        include_bytes!("../data/calibre-books.xml"),
        "https://calibre.example/opds/navcatalog/4f6e6577657374",
    )
    .unwrap();
    assert_eq!(page.entries.len(), 2);
    let moby = &page.entries[0];
    assert_eq!(moby.kind(), EntryKind::Book);
    assert_eq!(moby.authors, ["Herman Melville"]);
    assert_eq!(moby.language.as_deref(), Some("en"));
    assert_eq!(moby.published.as_deref(), Some("1851-10-18T00:00:00+00:00"));
    let summary = moby.summary.as_deref().unwrap();
    assert!(
        summary.contains("The voyage of the Pequod & its captain."),
        "{summary}"
    );
    assert!(moby.links.iter().all(|l| !l.rel.is_picture()));
    assert_eq!(moby.formats(), [Format::Epub, Format::Mobi]);
    let downloads = moby.downloads();
    assert_eq!(downloads[0].format(), Some(Format::Epub));
    assert_eq!(downloads[0].length, Some(845_221));
    assert_eq!(
        page.next().unwrap().stored(),
        "https://calibre.example/opds/navcatalog/4f6e6577657374?offset=2"
    );
    assert_eq!(page.up().unwrap().stored(), "https://calibre.example/opds");
    // EPUB comes before PDF, though the catalog lists the PDF first.
    let emma = &page.entries[1];
    assert_eq!(emma.formats(), [Format::Epub, Format::Pdf]);
    assert_eq!(emma.downloads()[0].format(), Some(Format::Epub));
}

#[test]
fn calibre_web_has_both_searches_and_tolerates_an_empty_author() {
    let page = read(
        include_bytes!("../data/calibre-web.xml"),
        "https://cw.example/opds/new",
    )
    .unwrap();
    assert_eq!(page.title, "Calibre-Web");
    // The first search link names the description; it is kept.
    assert!(matches!(page.search, Some(SearchTarget::Description(_))));
    let time = &page.entries[0];
    assert_eq!(time.publisher.as_deref(), Some("Example House"));
    assert_eq!(time.subjects, ["Science fiction", "Classics"]);
    assert_eq!(
        time.summary.as_deref(),
        Some("A traveller reaches the year 802,701.")
    );
    assert_eq!(time.formats(), [Format::Epub, Format::Text]);
    let draft = &page.entries[1];
    assert!(draft.authors.is_empty());
    assert_eq!(draft.formats(), [Format::Kepub]);
    assert_eq!(draft.updated.as_deref(), Some("2026-12-08"));
}

#[test]
fn a_search_template_in_a_feed_is_used_directly() {
    let xml = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>t</title>
        <link type="application/atom+xml" rel="search" href="/opds/search/{searchTerms}"/></feed>"#;
    let page = read(xml, "https://cw.example/opds").unwrap();
    let Some(SearchTarget::Template(t)) = &page.search else {
        panic!("{:?}", page.search);
    };
    assert_eq!(t.style(), TemplateStyle::OpenSearch);
    assert_eq!(
        t.fill("time machine").unwrap().stored(),
        "https://cw.example/opds/search/time%20machine"
    );
}

#[test]
fn komga_v1_reads_facets_counts_and_paging() {
    let page = read(
        include_bytes!("../data/komga-v1.xml"),
        "https://komga.example/opds/v1.2/series",
    )
    .unwrap();
    assert_eq!(page.paging.total, Some(120));
    assert_eq!(page.paging.per_page, Some(50));
    assert_eq!(page.facets.len(), 2);
    let library = &page.facets[0];
    assert_eq!(library.name, "Library");
    assert_eq!(library.facets.len(), 2);
    assert!(library.facets[0].active);
    assert_eq!(library.facets[0].count, Some(120));
    assert!(!library.facets[1].active);
    let sort = &page.facets[1];
    assert_eq!(sort.name, "Sort by");
    assert_eq!(sort.facets[1].title, "Newest");
    assert_eq!(
        page.link(&Rel::SortNew).unwrap().stored(),
        "https://komga.example/opds/v1.2/series/latest"
    );
    assert_eq!(page.entries[0].count, Some(12));
    assert_eq!(page.entries[0].kind(), EntryKind::Level);
}

#[test]
fn komga_v2_reads_navigation_groups_and_facets() {
    let page = read(
        include_bytes!("../data/komga-v2.json"),
        "https://komga.example/opds/v2/catalog",
    )
    .unwrap();
    assert_eq!(page.kind, CatalogKind::Json);
    assert_eq!(page.title, "Home");
    assert_eq!(page.paging.total, Some(3));
    let titles: Vec<&str> = page.entries.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Libraries",
            "Collections",
            "Keep reading",
            "Harbor Tales, Issue 1"
        ]
    );
    assert_eq!(page.entries[0].count, Some(2));
    assert_eq!(page.entries[2].kind(), EntryKind::Level);
    assert_eq!(page.entries[2].count, Some(7));
    assert_eq!(
        page.entries[2].level_link().unwrap().href.stored(),
        "https://komga.example/opds/v2/keep-reading"
    );
    let book = &page.entries[3];
    assert_eq!(book.kind(), EntryKind::Book);
    assert_eq!(book.id, "urn:komga:book:0FHNB000001");
    assert_eq!(book.authors, ["Ada Example", "Brook Example"]);
    assert_eq!(book.contributors, ["Cole Example"]);
    let series = book.series.as_ref().unwrap();
    assert_eq!(
        (series.name.as_str(), series.position.as_deref()),
        ("Harbor Tales", Some("1"))
    );
    assert_eq!(book.formats(), [Format::Comic]);
    let sort = &page.facets[0];
    assert_eq!(sort.name, "Sort by");
    assert!(sort.facets[0].active);
    assert!(!sort.facets[1].active);
    assert_eq!(sort.facets[1].count, Some(40));
    let Some(SearchTarget::Template(t)) = &page.search else {
        panic!("{:?}", page.search);
    };
    assert_eq!(t.style(), TemplateStyle::Uri);
    assert_eq!(
        t.fill("harbor").unwrap().stored(),
        "https://komga.example/opds/v2/search?query=harbor"
    );
}

#[test]
fn gutenberg_root_ignores_inline_pictures_and_has_no_next() {
    let page = read(
        include_bytes!("../data/gutenberg-root.xml"),
        "https://library.example/ebooks.opds/",
    )
    .unwrap();
    let titles: Vec<&str> = page.entries.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(titles, ["Popular", "Latest", "Random"]);
    assert!(page.next().is_none());
    assert_eq!(
        page.web_page().unwrap().stored(),
        "https://library.example/ebooks/"
    );
    for entry in &page.entries {
        assert_eq!(entry.kind(), EntryKind::Level);
        assert!(
            entry
                .links
                .iter()
                .all(|l| !l.href.stored().starts_with("data:"))
        );
    }
    assert!(matches!(page.search, Some(SearchTarget::Description(_))));
}

#[test]
fn gutenberg_book_offers_every_format_readable_first() {
    let page = read(
        include_bytes!("../data/gutenberg-books.xml"),
        "https://library.example/ebooks/2701.opds",
    )
    .unwrap();
    let book = &page.entries[0];
    assert_eq!(book.authors, ["Melville, Herman"]);
    assert_eq!(
        book.formats(),
        [Format::Epub, Format::Html, Format::Text, Format::Mobi]
    );
    assert_eq!(book.subjects, ["Whaling -- Fiction", "Sea stories"]);
    assert_eq!(
        book.web_page().unwrap().stored(),
        "https://library.example/ebooks/2701"
    );
    assert!(book.state().is_none());
    assert_eq!(book.downloads().len(), 5);
}

#[test]
fn standard_ebooks_json_reads_accessibility_and_series() {
    let page = read(
        include_bytes!("../data/standard-ebooks.json"),
        "https://ebooks.example/feeds/opds/new-releases",
    )
    .unwrap();
    assert_eq!(page.entries.len(), 2);
    let moby = &page.entries[0];
    assert_eq!(moby.title, "Moby-Dick");
    assert_eq!(moby.publisher.as_deref(), Some("An Example Press"));
    assert_eq!(moby.language.as_deref(), Some("en-US"));
    assert_eq!(
        moby.summary.as_deref(),
        Some("The voyage of the Pequod, told by Ishmael.")
    );
    assert_eq!(moby.subjects, ["Sea stories", "Whaling"]);
    assert_eq!(moby.series.as_ref().unwrap().position.as_deref(), Some("2"));
    assert_eq!(moby.formats(), [Format::Epub, Format::Kepub, Format::Azw]);
    assert!(
        moby.links
            .iter()
            .any(|l| l.acquisition() == Some(Acquisition::OpenAccess))
    );
    let a = &moby.accessibility;
    assert!(a.is_given());
    assert_eq!(a.certified_by.as_deref(), Some("An Example Press"));
    let facts = a.facts();
    assert_eq!(facts.appearance_can_be_changed, Some(true));
    assert_eq!(facts.read_aloud_or_braille, Some(true));
    assert_eq!(facts.meets_standards, Some(true));
    assert_eq!(facts.table_of_contents, Some(true));
    assert_eq!(facts.images_described, Some(true));
    assert_eq!(facts.no_hazards, Some(true));
    assert_eq!(facts.page_navigation, Some(false));
    // Emma states nothing: "No information is available", never hidden.
    let emma = &page.entries[1];
    assert_eq!(emma.authors, ["Jane Austen"]);
    assert!(!emma.accessibility.is_given());
    assert_eq!(emma.accessibility.facts().read_aloud_or_braille, None);
    let Some(SearchTarget::Template(t)) = &page.search else {
        panic!("{:?}", page.search);
    };
    assert_eq!(
        t.fill("sea").unwrap().stored(),
        "https://ebooks.example/feeds/opds/all?query=sea"
    );
    assert_eq!(
        page.web_page().unwrap().stored(),
        "https://ebooks.example/ebooks"
    );
}

#[test]
fn a_store_reads_buy_borrow_protected_subscribe_and_free() {
    let page = read(
        include_bytes!("../data/store.xml"),
        "https://store.example/catalog/new.atom",
    )
    .unwrap();
    use textweaver_catalog::{BookState, Protection};
    let states: Vec<Option<BookState>> = page.entries.iter().map(|e| e.state()).collect();
    let price = |v: &str, c: &str| textweaver_catalog::Price::new(v, c);
    assert_eq!(
        states,
        [
            Some(BookState::Buy(price("4.99", "USD"))),
            Some(BookState::Borrow),
            Some(BookState::Protected(Protection::Lcp)),
            Some(BookState::Subscribe),
            None,
        ]
    );
    assert_eq!(page.entries[0].protection(), Some(Protection::Adobe));
    assert_eq!(page.entries[0].samples().len(), 1);
    assert_eq!(page.entries[0].formats(), [Format::Epub]);
    assert_eq!(page.entries[4].downloads().len(), 1);
    assert!(page.asks_library_sign_in());
}

#[test]
fn a_static_feed_of_plain_files_is_tolerated() {
    let page = read(
        include_bytes!("../data/static-feed.xml"),
        "http://shelf.example/catalog/books/index.xml",
    )
    .unwrap();
    assert_eq!(page.title, "Home shelf");
    assert_eq!(
        page.start().unwrap().stored(),
        "http://shelf.example/catalog/index.xml"
    );
    let e = &page.entries;
    assert_eq!(e.len(), 5);
    assert_eq!(e[0].kind(), EntryKind::Level);
    assert_eq!(
        e[0].level_link().unwrap().href.stored(),
        "http://shelf.example/catalog/books/poetry/index.xml"
    );
    // No ids: the first link stands in.
    assert_eq!(
        e[0].id,
        "http://shelf.example/catalog/books/poetry/index.xml"
    );
    assert_eq!(e[1].kind(), EntryKind::Level);
    // An EPUB under the wrong relation is still a book.
    assert_eq!(e[2].kind(), EntryKind::Book);
    assert_eq!(e[2].authors, ["Walt Whitman"]);
    assert_eq!(e[2].updated.as_deref(), Some("Dec 2026"));
    assert_eq!(e[3].authors, ["Henrik Ibsen"]);
    assert_eq!(e[3].downloads()[0].format(), Some(Format::Pdf));
    assert_eq!(
        e[3].links[0].href.stored(),
        "http://shelf.example/catalog/books/books/a%20dolls%20house.pdf"
    );
    // An entry with no link is a level that leads nowhere.
    assert_eq!(e[4].kind(), EntryKind::Level);
    assert!(e[4].level_link().is_none());
    assert_eq!(e[4].id, "entry-5");
}

#[test]
fn a_single_entry_and_a_single_publication_read_as_one_book() {
    let page = read(
        include_bytes!("../data/entry.xml"),
        "https://books.example/e/1",
    )
    .unwrap();
    assert!(page.single);
    let entry = &page.entries[0];
    assert_eq!(entry.title, "Leaves of Grass");
    assert_eq!(entry.contributors, ["Fay Example"]);
    assert_eq!(entry.published.as_deref(), Some("1855"));
    assert_eq!(entry.publisher.as_deref(), Some("An Example Press"));
    let series = entry.series.as_ref().unwrap();
    assert_eq!(
        (series.name.as_str(), series.position.as_deref()),
        ("Collected Poems", Some("1"))
    );
    let facts = entry.accessibility.facts();
    assert_eq!(facts.read_aloud_or_braille, Some(true));
    assert_eq!(facts.page_navigation, Some(true));
    assert_eq!(facts.no_hazards, Some(true));
    assert_eq!(
        entry.accessibility.summary.as_deref(),
        Some("Fully navigable by headings.")
    );
    assert_eq!(
        entry.web_page().unwrap().stored(),
        "https://books.example/whitman.html"
    );

    let page = read(
        include_bytes!("../data/publication.json"),
        "https://books.example/publications/pp.json",
    )
    .unwrap();
    assert!(page.single);
    assert_eq!(page.entries[0].title, "Pride and Prejudice");
    assert_eq!(page.entries[0].kind(), EntryKind::Book);
}

#[test]
fn the_header_tells_a_publication_from_a_feed_only_when_the_content_leaves_it_open() {
    let context = textweaver_catalog::Context::new("https://books.example/p", None).unwrap();
    // No book link: on content alone this is not a catalog; the header
    // says it is a publication.
    let json = br#"{"metadata":{"title":"Waiting"},"links":[]}"#;
    assert!(textweaver_catalog::parse_page(json, &context, None).is_err());
    let page =
        textweaver_catalog::parse_page(json, &context, Some("application/opds-publication+json"))
            .unwrap();
    assert!(page.single);
    assert_eq!(page.title, "Waiting");
}

#[test]
fn an_opensearch_description_fills_with_its_offsets() {
    let xml = br#"<?xml version="1.0"?>
<OpenSearchDescription xmlns="http://a9.com/-/spec/opensearch/1.1/">
  <Url type="application/atom+xml;profile=opds-catalog" indexOffset="0"
       template="https://calibre.example/opds/search/{searchTerms}?offset={startIndex?}"/>
</OpenSearchDescription>"#;
    let context =
        textweaver_catalog::Context::new("https://calibre.example/opds/search", None).unwrap();
    let t = parse_description(xml, &context).unwrap().unwrap();
    assert_eq!(
        t.fill("Melville").unwrap().stored(),
        "https://calibre.example/opds/search/Melville?offset=0"
    );
}
