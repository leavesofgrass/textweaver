//! An EPUB's chapter table for position sync: where each file of the
//! reading order begins in the text, with its place among every itemref
//! of the package file, the files textweaver does not read included.

use std::io::{Cursor, Write};

use textweaver_formats::epub::{SpineChapter, SpineTable, spine_table};
use textweaver_formats::{LoadOptions, Registry, Source};
use textweaver_text::Document;
use zip::write::SimpleFileOptions;

/// A book with the given manifest items and spine itemrefs, and the given
/// member files (path under `OEBPS/`, body).
fn epub(manifest: &str, spine: &str, files: &[(&str, &str)]) -> Vec<u8> {
    let opf = format!(
        r#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">spine-test</dc:identifier><dc:title>Chapters</dc:title><dc:language>en</dc:language></metadata><manifest>{manifest}</manifest><spine>{spine}</spine></package>"#
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let fixed = [
        ("mimetype".to_owned(), "application/epub+zip".to_owned()),
        (
            "META-INF/container.xml".to_owned(),
            r#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#.to_owned(),
        ),
        ("OEBPS/content.opf".to_owned(), opf),
    ];
    for (name, body) in fixed.into_iter().chain(
        files
            .iter()
            .map(|(n, b)| (format!("OEBPS/{n}"), (*b).to_owned())),
    ) {
        z.start_file(name, SimpleFileOptions::default()).unwrap();
        z.write_all(body.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn chapter(title: &str) -> String {
    format!(
        r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><h1>{title}</h1><p>The text of {title}.</p></body></html>"#
    )
}

fn load(data: Vec<u8>) -> Document {
    Registry::with_builtins()
        .load(
            &Source::Bytes {
                data,
                hint: "epub".into(),
            },
            &LoadOptions::default(),
        )
        .unwrap()
}

/// The text from a chapter's start, as far as its first line goes.
fn first_line_at(doc: &Document, start: usize) -> String {
    let text = doc.text().to_string();
    text.chars()
        .skip(start)
        .take_while(|c| *c != '\n')
        .collect()
}

fn xhtml(id: &str) -> String {
    format!(r#"<item id="{id}" href="{id}.xhtml" media-type="application/xhtml+xml"/>"#)
}

#[test]
fn each_file_of_the_reading_order_has_its_place_and_start() {
    let manifest = [xhtml("one"), xhtml("two"), xhtml("three")].concat();
    let spine = r#"<itemref idref="one"/><itemref idref="two"/><itemref idref="three"/>"#;
    let (one, two, three) = (chapter("One"), chapter("Two"), chapter("Three"));
    let doc = load(epub(
        &manifest,
        spine,
        &[
            ("one.xhtml", &one),
            ("two.xhtml", &two),
            ("three.xhtml", &three),
        ],
    ));
    let table = spine_table(&doc.meta).expect("an EPUB has its table");
    assert_eq!(table.itemrefs, 3);
    let places: Vec<usize> = table.chapters.iter().map(|c| c.itemref).collect();
    assert_eq!(places, [0, 1, 2]);
    assert_eq!(table.chapters[0].start, 0);
    for (c, title) in table.chapters.iter().zip(["One", "Two", "Three"]) {
        assert_eq!(first_line_at(&doc, c.start), title);
    }
    assert!(table.chapters.windows(2).all(|w| w[0].start < w[1].start));
}

#[test]
fn files_that_are_not_read_still_count() {
    // The reading order: a cover image's own item (not text), the cover
    // page, the navigation file (not read), a chapter, an itemref naming
    // no item, the same chapter again, and the last chapter.
    let manifest = [
        r#"<item id="cover-image" href="cover.jpg" media-type="image/jpeg"/>"#.to_owned(),
        xhtml("cover"),
        r#"<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#
            .to_owned(),
        xhtml("first"),
        xhtml("last"),
    ]
    .concat();
    let spine = r#"<itemref idref="cover-image"/><itemref idref="cover" linear="no"/><itemref idref="nav"/><itemref idref="first"/><itemref idref="missing"/><itemref idref="first"/><itemref idref="last"/>"#;
    let nav = r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="first.xhtml">First</a></li><li><a href="last.xhtml">Last</a></li></ol></nav></body></html>"#;
    let (cover, first, last) = (chapter("Cover"), chapter("First"), chapter("Last"));
    let doc = load(epub(
        &manifest,
        spine,
        &[
            ("cover.jpg", "not a picture"),
            ("cover.xhtml", &cover),
            ("nav.xhtml", nav),
            ("first.xhtml", &first),
            ("last.xhtml", &last),
        ],
    ));
    let table = spine_table(&doc.meta).unwrap();
    assert_eq!(table.itemrefs, 7, "every itemref counts");
    let places: Vec<usize> = table.chapters.iter().map(|c| c.itemref).collect();
    // The cover page is 1, the first chapter 3 (its first itemref; the
    // repeat is read once), the last chapter 6.
    assert_eq!(places, [1, 3, 6]);
    let titles: Vec<String> = table
        .chapters
        .iter()
        .map(|c| first_line_at(&doc, c.start))
        .collect();
    assert_eq!(titles, ["Cover", "First", "Last"]);
}

#[test]
fn a_file_missing_from_the_package_has_no_entry() {
    let manifest = [xhtml("one"), xhtml("gone"), xhtml("three")].concat();
    let spine = r#"<itemref idref="one"/><itemref idref="gone"/><itemref idref="three"/>"#;
    let (one, three) = (chapter("One"), chapter("Three"));
    let doc = load(epub(
        &manifest,
        spine,
        &[("one.xhtml", &one), ("three.xhtml", &three)],
    ));
    let table = spine_table(&doc.meta).unwrap();
    assert_eq!(table.itemrefs, 3);
    let places: Vec<usize> = table.chapters.iter().map(|c| c.itemref).collect();
    assert_eq!(places, [0, 2]);
    assert_eq!(first_line_at(&doc, table.chapters[1].start), "Three");
}

#[test]
fn an_empty_last_file_starts_within_the_text() {
    let manifest = [xhtml("one"), xhtml("blank")].concat();
    let spine = r#"<itemref idref="one"/><itemref idref="blank"/>"#;
    let one = chapter("One");
    let blank = r#"<html xmlns="http://www.w3.org/1999/xhtml"><body></body></html>"#;
    let doc = load(epub(
        &manifest,
        spine,
        &[("one.xhtml", &one), ("blank.xhtml", blank)],
    ));
    let table = spine_table(&doc.meta).unwrap();
    assert_eq!(table.chapters.len(), 2);
    assert!(table.chapters[1].start <= doc.len_chars());
}

#[test]
fn the_table_reads_back_and_other_documents_have_none() {
    let table = SpineTable {
        itemrefs: 4,
        chapters: vec![
            SpineChapter {
                itemref: 1,
                start: 0,
            },
            SpineChapter {
                itemref: 3,
                start: 120,
            },
        ],
    };
    let mut meta = textweaver_text::DocumentMeta::default();
    meta.properties.insert(
        textweaver_formats::epub::SPINE_PROPERTY.to_owned(),
        serde_json::to_string(&table).unwrap(),
    );
    assert_eq!(spine_table(&meta), Some(table));
    let md = Registry::with_builtins()
        .load(
            &Source::Bytes {
                data: b"# Notes\n\nPlain text.".to_vec(),
                hint: "md".into(),
            },
            &LoadOptions::default(),
        )
        .unwrap();
    assert_eq!(spine_table(&md.meta), None);
}
