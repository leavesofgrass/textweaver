//! What a download's first bytes say it is, checked against the format
//! the catalog offered (E4, R5). The server's `Content-Type` is not
//! trusted for this: only the file's own leading bytes. A mismatch is
//! refused in words, and nothing is saved.

use textweaver_catalog::Format;

/// How many leading bytes are looked at.
pub(crate) const HEAD: usize = 4096;

/// What the leading bytes show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seen {
    /// Nothing at all.
    Empty,
    /// A ZIP archive (EPUB, DOCX, ODT, CBZ and others are ZIPs).
    Zip,
    /// A RAR or 7-Zip archive.
    OtherArchive,
    /// A PDF.
    Pdf,
    /// A web page: HTML, or XHTML.
    WebPage,
    /// Other XML (DTBook, FictionBook).
    Xml,
    /// Rich text.
    Rtf,
    /// A picture.
    Picture,
    /// DjVu.
    Djvu,
    /// A MOBI or Kindle book.
    Mobi,
    /// Text: no NUL byte and no markup at the start.
    Text,
    /// Anything else.
    Other,
}

/// The first bytes after a byte order mark and white space.
fn trimmed(head: &[u8]) -> &[u8] {
    let head = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
    let start = head
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(head.len());
    &head[start..]
}

/// True when `needle` is in `hay`, ignoring ASCII case.
fn contains_ci(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

/// What `head`, a file's first bytes, shows.
pub(crate) fn seen(head: &[u8]) -> Seen {
    if head.is_empty() {
        return Seen::Empty;
    }
    let starts = |m: &[u8]| head.starts_with(m);
    if starts(b"PK\x03\x04") || starts(b"PK\x05\x06") {
        return Seen::Zip;
    }
    if starts(b"Rar!\x1A\x07") || starts(b"7z\xBC\xAF\x27\x1C") {
        return Seen::OtherArchive;
    }
    if starts(b"AT&TFORM") {
        return Seen::Djvu;
    }
    if head.len() >= 68 && &head[60..68] == b"BOOKMOBI" {
        return Seen::Mobi;
    }
    if starts(b"\x89PNG")
        || starts(b"\xFF\xD8\xFF")
        || starts(b"GIF8")
        || (starts(b"RIFF") && head.len() >= 12 && &head[8..12] == b"WEBP")
    {
        return Seen::Picture;
    }
    // A PDF may have a few bytes before its mark.
    if contains_ci(&head[..head.len().min(1024)], b"%PDF-") {
        return Seen::Pdf;
    }
    let text = trimmed(head);
    if text.starts_with(b"{\\rtf") {
        return Seen::Rtf;
    }
    if text.starts_with(b"<") {
        let first = &text[..text.len().min(1024)];
        if contains_ci(first, b"<html") || contains_ci(first, b"<!doctype html") {
            return Seen::WebPage;
        }
        return Seen::Xml;
    }
    if head.contains(&0) {
        return Seen::Other;
    }
    let controls = head
        .iter()
        .filter(|&&b| b < 0x20 && !matches!(b, b'\n' | b'\r' | b'\t' | 0x0C))
        .count();
    if controls * 100 > head.len() {
        return Seen::Other;
    }
    Seen::Text
}

/// Whether a file showing `seen` is the `offered` format. A web page is
/// never taken for anything but HTML, and an empty file never for a book.
pub(crate) fn fits(offered: &Format, seen: Seen) -> bool {
    use Seen as S;
    if seen == S::Empty {
        return false;
    }
    match offered {
        Format::Epub | Format::Kepub | Format::Docx | Format::Odt | Format::Zip => seen == S::Zip,
        Format::Daisy | Format::Fb2 => matches!(seen, S::Zip | S::Xml),
        Format::Pdf => seen == S::Pdf,
        Format::Html => matches!(seen, S::WebPage | S::Xml),
        Format::Text | Format::Markdown => seen == S::Text,
        Format::Rtf => seen == S::Rtf,
        Format::Mobi | Format::Azw => seen == S::Mobi,
        Format::Djvu => seen == S::Djvu,
        Format::Comic => matches!(seen, S::Zip | S::OtherArchive),
        Format::ComicPages => false,
        Format::Audio | Format::Other(_) => !matches!(seen, S::WebPage),
    }
}

/// The message id that words what came: "a web page", "an archive".
pub(crate) fn kind_id(seen: Seen) -> &'static str {
    match seen {
        Seen::Empty => "name-catalog-kind-empty",
        Seen::Pdf => "name-catalog-kind-pdf",
        Seen::Zip | Seen::OtherArchive => "name-catalog-kind-archive",
        Seen::WebPage => "name-catalog-kind-web-page",
        Seen::Picture => "name-catalog-kind-picture",
        Seen::Text => "name-catalog-kind-text",
        Seen::Xml => "name-catalog-kind-xml",
        Seen::Rtf | Seen::Djvu | Seen::Mobi | Seen::Other => "name-catalog-kind-other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leading_bytes_name_the_kind() {
        assert_eq!(seen(b""), Seen::Empty);
        assert_eq!(seen(b"PK\x03\x04mimetypeapplication/epub+zip"), Seen::Zip);
        assert_eq!(seen(b"%PDF-1.7\n"), Seen::Pdf);
        assert_eq!(seen(b"\xEF\xBB\xBF  <!DOCTYPE html><html>"), Seen::WebPage);
        assert_eq!(
            seen(b"<?xml version=\"1.0\"?><html xmlns=\"x\">"),
            Seen::WebPage
        );
        assert_eq!(seen(b"<?xml version=\"1.0\"?><dtbook>"), Seen::Xml);
        assert_eq!(seen(b"{\\rtf1\\ansi"), Seen::Rtf);
        assert_eq!(seen(b"\x89PNG\r\n\x1a\n"), Seen::Picture);
        assert_eq!(seen(b"Call me Ishmael.\n"), Seen::Text);
        assert_eq!(seen(b"MZ\x90\x00\x03\x00"), Seen::Other);
        let mut mobi = vec![0u8; 60];
        mobi.extend_from_slice(b"BOOKMOBI");
        assert_eq!(seen(&mobi), Seen::Mobi);
    }

    /// A sign-in page or an error page in place of a book is refused,
    /// whatever the server said its type was.
    #[test]
    fn a_web_page_is_never_a_book() {
        let page = seen(b"<html><body>Sign in</body></html>");
        for f in [
            Format::Epub,
            Format::Pdf,
            Format::Text,
            Format::Markdown,
            Format::Daisy,
            Format::Other("application/x-thing".into()),
            Format::Audio,
        ] {
            assert!(!fits(&f, page), "{f:?}");
        }
        assert!(fits(&Format::Html, page));
    }

    #[test]
    fn each_format_takes_its_own_kind() {
        assert!(fits(&Format::Epub, Seen::Zip));
        assert!(!fits(&Format::Epub, Seen::Pdf));
        assert!(fits(&Format::Pdf, Seen::Pdf));
        assert!(!fits(&Format::Pdf, Seen::Zip));
        assert!(fits(&Format::Text, Seen::Text));
        assert!(!fits(&Format::Text, Seen::Other));
        assert!(!fits(&Format::ComicPages, Seen::Zip));
        assert!(!fits(&Format::Epub, Seen::Empty));
    }
}
