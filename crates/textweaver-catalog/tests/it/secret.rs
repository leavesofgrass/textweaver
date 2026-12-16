//! A server whose address holds a key (R2): every stored link is the part
//! after the secret prefix, nothing in the model holds the key, and the
//! prefix comes back only when a request is made.

use textweaver_catalog::{
    Context, EntryKind, Format, Page, SearchTarget, SecretLink, SecretPrefix,
};

use crate::read_secret;

const KEY: &str = "b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001";
const PREFIX: &str = "http://shelf.example:5000/api/opds/b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001";

fn kavita() -> (Page, SecretPrefix) {
    let secret = SecretPrefix::new(PREFIX).unwrap();
    let page = read_secret(
        include_bytes!("../data/kavita.xml"),
        &format!("{PREFIX}/libraries/2"),
        &secret,
    )
    .unwrap();
    (page, secret)
}

#[test]
fn every_link_under_the_prefix_is_stored_without_it() {
    let (page, secret) = kavita();
    let next = page.next().unwrap();
    assert!(next.is_under_secret());
    assert_eq!(next.stored(), "secret:/libraries/2?pageNumber=2");
    assert_eq!(page.start().unwrap().stored(), "secret:");
    assert_eq!(
        next.address(Some(&secret)).as_deref(),
        Some(format!("{PREFIX}/libraries/2?pageNumber=2").as_str())
    );
    // Without the prefix, a stored link gives no address at all.
    assert_eq!(next.address(None), None);
    match &page.search {
        Some(SearchTarget::Description(l)) => assert_eq!(l.stored(), "secret:/search"),
        other => panic!("{other:?}"),
    }
    let series = &page.entries[0];
    assert_eq!(series.kind(), EntryKind::Level);
    assert_eq!(
        series.level_link().unwrap().href.stored(),
        "secret:/series/3"
    );
}

#[test]
fn nothing_in_the_model_holds_the_key() {
    let (page, _) = kavita();
    let all = format!("{page:?}");
    assert!(!all.contains(KEY), "the key in the model: {all}");
    for entry in &page.entries {
        assert!(!entry.id.contains(KEY), "{}", entry.id);
        for link in &entry.links {
            assert!(!link.href.stored().contains(KEY));
        }
    }
    // An id that was an address with the key is scrubbed, still unique.
    assert_eq!(
        page.entries[1].id,
        "http://shelf.example:5000/api/opds/~/chapter/9"
    );
    assert!(!page.id.as_deref().unwrap_or("").contains(KEY));
}

#[test]
fn a_link_holding_the_key_elsewhere_is_dropped() {
    let (page, _) = kavita();
    let volume = &page.entries[1];
    // The web page on another host carried the key in its query: dropped.
    assert!(volume.web_page().is_none());
    assert_eq!(volume.kind(), EntryKind::Book);
    assert_eq!(volume.formats(), [Format::Comic, Format::ComicPages]);
    let download = volume.downloads();
    assert_eq!(download.len(), 1);
    assert_eq!(
        download[0].href.stored(),
        "secret:/series/3/volume/4/chapter/9/download/vol1.cbz"
    );
    assert_eq!(download[0].length, Some(52_428_800));
}

#[test]
fn a_stored_link_reads_back_only_when_it_passes_again() {
    let (page, secret) = kavita();
    let next = page.next().unwrap();
    let again = SecretLink::from_stored(&next.stored()).unwrap();
    assert_eq!(&again, next);
    assert_eq!(again.address(Some(&secret)), next.address(Some(&secret)));
    for bad in [
        "secret:..",
        "secret:x/y",
        "secret:/a\u{7}",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "https://user:pw@books.example/",
        "https://books.example/a\\b",
    ] {
        assert_eq!(SecretLink::from_stored(bad), None, "{bad}");
    }
    let plain = SecretLink::from_stored("https://books.example/a").unwrap();
    assert_eq!(plain.host().as_deref(), Some("books.example"));
    assert_eq!(plain.is_https(), Some(true));
}

#[test]
fn a_page_of_another_server_resolves_plainly() {
    let secret = SecretPrefix::new(PREFIX).unwrap();
    let context = Context::new("https://elsewhere.example/feed", Some(&secret)).unwrap();
    let page = textweaver_catalog::parse_page(
        br#"<feed><link rel="next" href="/feed?p=2"/></feed>"#,
        &context,
        None,
    )
    .unwrap();
    let next = page.next().unwrap();
    assert!(!next.is_under_secret());
    assert_eq!(next.stored(), "https://elsewhere.example/feed?p=2");
}

/// A page that tries every way the review found to carry the key past the
/// first checks.
const SNEAKY: &str = r#"<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Shelf of b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001</title>
  <link rel="next" href="/api/opds/b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001/series?apiKey=b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001"/>
  <link rel="up" href="https://other.example/x?k=%62%37c1e0d2-55aa-4c3e-9f00-k3ysecret0001"/>
  <link rel="start" href="https://other.example/x?k=B7C1E0D2-55AA-4C3E-9F00-K3YSECRET0001"/>
  <link rel="b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001" href="/api/opds/b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001/fine"/>
  <link rel="search" type="application/atom+xml" href="/api/opds/b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001/s?q={searchTerms}&amp;k={b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001}"/>
  <link rel="http://opds-spec.org/facet" opds:facetGroup="b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001" xmlns:opds="http://opds-spec.org/2010/catalog" title="All" href="/api/opds/b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001/all"/>
  <entry>
    <id>urn:x:%62%37c1e0d2-55aa-4c3e-9f00-k3ysecret0001</id>
    <title>Book</title>
    <author><name>B7C1E0D2-55AA-4C3E-9F00-K3YSECRET0001</name></author>
    <link rel="http://opds-spec.org/acquisition" type="application/epub+zip;profile=b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001" href="/api/opds/b7c1e0d2-55aa-4c3e-9f00-k3ysecret0001/book.epub"/>
  </entry>
</feed>"#;

#[test]
fn the_key_survives_nowhere() {
    let secret = SecretPrefix::new(PREFIX).unwrap();
    let page = read_secret(SNEAKY.as_bytes(), &format!("{PREFIX}/x"), &secret).unwrap();
    let all = format!("{page:?}");
    assert!(!secret.holds(&all), "the key in the model: {all}");
    // The key after the prefix, encoded, or in capitals: the link is gone.
    assert!(page.next().is_none());
    assert!(page.up().is_none());
    assert!(page.start().is_none());
    // A search whose template holds the key is no search.
    assert!(page.search.is_none());
    // Text and names are scrubbed; the facet survives, its group scrubbed.
    assert_eq!(page.title, "Shelf of ~");
    assert_eq!(page.facets[0].name, "~");
    assert_eq!(page.facets[0].facets[0].href.stored(), "secret:/all");
    let book = &page.entries[0];
    assert_eq!(book.authors, ["~"]);
    assert_eq!(book.id, "~");
    // The book link stays; the key in its type's profile is scrubbed.
    assert_eq!(book.links[0].href.stored(), "secret:/book.epub");
    // The link with the key as its relation stays, the relation scrubbed.
    assert!(page.links.iter().any(|l| l.href.stored() == "secret:/fine"));
}

#[test]
fn a_prefix_needs_a_web_address_with_a_path() {
    assert!(SecretPrefix::new("https://books.example").is_none());
    assert!(SecretPrefix::new("https://books.example/").is_none());
    assert!(SecretPrefix::new("file:///api/opds/key").is_none());
    // Only a key in the path is supported: a query or fragment is refused,
    // never silently dropped, and so is a key too short to be one.
    assert!(SecretPrefix::new("https://books.example/api/opds/key123456/?x=1#y").is_none());
    assert!(SecretPrefix::new("https://books.example/opds?apikey=key123456").is_none());
    assert!(SecretPrefix::new("https://books.example/api/opds/key1").is_none());
    let s = SecretPrefix::new("https://books.example/api/opds/key123456/").unwrap();
    let c = Context::new("https://books.example/api/opds/key123456", Some(&s)).unwrap();
    assert_eq!(
        c.link("/api/opds/key123456/a").unwrap().stored(),
        "secret:/a"
    );
    // A path that only begins like the prefix is not under it.
    assert!(
        c.link("/api/opds/key123456789/a").is_none(),
        "holds the key"
    );
}
