//! A book's shape for position sync, and the place in it (H5, H6): a
//! reflowable book by its chapters (the EPUB loader's table), a PDF by
//! its pages, anything else by the fraction alone. The forms and the
//! landing are textweaver_catalog's own ([`position`]); this only reads
//! the document. In a reflowable book, `land` uses the percentage only
//! when the position string is exactly textweaver's own form for a
//! chapter and the place falls inside that chapter; any other device's
//! string for a chapter lands at that chapter's start.

use textweaver_catalog::position::{
    self, Book, ChapterStart, Chapters, Fraction, Landing, Spot, chapter_progress,
    fraction_progress, page_progress,
};
use textweaver_core::CharPos;
use textweaver_text::Document;

/// How a book counts its places.
#[derive(Clone, Debug)]
pub(crate) enum Shape {
    /// A reflowable book with its chapter table.
    Chapters(Chapters),
    /// A PDF with page markers: where each page starts, and its label.
    Pages(Vec<(CharPos, String)>),
    /// Anything else, with its text's length.
    Text(usize),
}

/// The place here, as it is sent.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Here {
    /// The position string.
    pub progress: String,
    /// The share of the book before it.
    pub fraction: Fraction,
    /// The place to compare with another device's.
    pub spot: Spot,
}

/// Where a received place lands, in words for a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Label {
    /// Chapter `N`, as the position counts it.
    Chapter(u32),
    /// A page, by its printed label.
    Page(String),
    /// A share of the book, in percent.
    Percent(u8),
}

impl Shape {
    /// The shape of `doc`.
    pub fn of(doc: &Document) -> Shape {
        let len = doc.len_chars();
        if let Some(table) = textweaver_formats::epub::spine_table(&doc.meta) {
            let starts = table
                .chapters
                .iter()
                .map(|c| ChapterStart {
                    itemref: c.itemref,
                    start: c.start,
                })
                .collect();
            return Shape::Chapters(Chapters::new(starts, table.itemrefs, len));
        }
        if doc.meta.format == "pdf" {
            let pages: Vec<(CharPos, String)> = crate::pages::pages(doc)
                .into_iter()
                .map(|p| (p.start, p.label))
                .collect();
            if !pages.is_empty() {
                return Shape::Pages(pages);
            }
        }
        Shape::Text(len)
    }

    /// The book as the landing rules see it.
    pub fn book(&self) -> Book<'_> {
        match self {
            Shape::Chapters(c) => Book::Chapters(c),
            Shape::Pages(p) => Book::Pages {
                count: u32::try_from(p.len()).unwrap_or(u32::MAX),
            },
            Shape::Text(len) => Book::Text { len: *len },
        }
    }

    /// The place at character `pos`.
    pub fn here(&self, pos: CharPos) -> Here {
        match self {
            Shape::Chapters(c) => {
                let fraction = Fraction::from_share(pos.0, c.text_len());
                match c.number_at(pos.0) {
                    Some(n) => Here {
                        progress: chapter_progress(n),
                        fraction,
                        spot: Spot {
                            chapter: Some(n),
                            fraction,
                        },
                    },
                    None => fraction_here(fraction),
                }
            }
            Shape::Pages(pages) => {
                let i = pages.iter().rposition(|(s, _)| *s <= pos).unwrap_or(0);
                let page = u32::try_from(i + 1).unwrap_or(u32::MAX);
                let count = u32::try_from(pages.len()).unwrap_or(u32::MAX);
                let fraction = Fraction::from_page(page, count);
                Here {
                    progress: page_progress(page),
                    fraction,
                    spot: Spot {
                        chapter: None,
                        fraction,
                    },
                }
            }
            Shape::Text(len) => fraction_here(Fraction::from_share(pos.0, *len)),
        }
    }

    /// Lands a received place: [`position::land`], nothing else.
    pub fn land(&self, progress: &str, fraction: Option<Fraction>) -> Landing {
        position::land(progress, fraction, self.book())
    }

    /// The character a landing moves to, and its words; `None` for
    /// nowhere.
    pub fn target(&self, landing: Landing) -> Option<(CharPos, Label)> {
        match (landing, self) {
            (Landing::Chapter { number, place, .. }, _) => {
                Some((CharPos(place), Label::Chapter(number)))
            }
            (Landing::Page(page), Shape::Pages(pages)) => {
                let (start, label) = pages.get(usize::try_from(page).ok()?.checked_sub(1)?)?;
                Some((*start, Label::Page(label.clone())))
            }
            (Landing::Place(place), _) => {
                let total = match self {
                    Shape::Chapters(c) => c.text_len(),
                    Shape::Text(len) => *len,
                    Shape::Pages(_) => return None,
                };
                Some((
                    CharPos(place),
                    Label::Percent(Fraction::from_share(place, total).percent()),
                ))
            }
            _ => None,
        }
    }
}

fn fraction_here(fraction: Fraction) -> Here {
    Here {
        progress: fraction_progress(fraction),
        fraction,
        spot: Spot {
            chapter: None,
            fraction,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use textweaver_text::DocumentMeta;

    /// A book whose package file lists a cover (itemref 0, not read),
    /// then two chapters.
    pub(crate) fn epub_with_cover() -> Document {
        let mut meta = DocumentMeta {
            format: "epub".into(),
            ..DocumentMeta::default()
        };
        meta.properties.insert(
            textweaver_formats::epub::SPINE_PROPERTY.into(),
            r#"{"itemrefs":3,"chapters":[{"itemref":1,"start":0},{"itemref":2,"start":50}]}"#
                .into(),
        );
        let text = format!("{}{}", "a".repeat(50), "b".repeat(50));
        Document::new(meta, ropey::Rope::from_str(&text), Vec::new())
    }

    #[test]
    fn a_book_with_a_cover_counts_the_cover() {
        let shape = Shape::of(&epub_with_cover());
        let here = shape.here(CharPos(0));
        assert_eq!(here.progress, "/body/DocFragment[2]/body");
        assert_eq!(
            shape.here(CharPos(60)).progress,
            "/body/DocFragment[3]/body"
        );
        let (at, label) = shape
            .target(shape.land("/body/DocFragment[3]/body", None))
            .unwrap();
        assert_eq!(at, CharPos(50));
        assert_eq!(label, Label::Chapter(3));
        // The cover has no text here: nothing found.
        assert_eq!(
            shape.land("/body/DocFragment[1]/body", None),
            Landing::NotFound
        );
    }

    #[test]
    fn other_documents_send_the_fraction_alone() {
        let doc = Document::from_plain_text(&"x".repeat(200));
        let shape = Shape::of(&doc);
        let here = shape.here(CharPos(50));
        assert_eq!(here.progress, "tw:0.2500");
        let (at, label) = shape.target(shape.land("tw:0.5000", None)).unwrap();
        assert_eq!(at, CharPos(100));
        assert_eq!(label, Label::Percent(50));
    }
}
