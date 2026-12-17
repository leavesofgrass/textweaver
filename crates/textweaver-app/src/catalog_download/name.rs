//! A downloaded book's file name (E3, R5), made by textweaver alone: the
//! first author's last name, then the title, lowercase, with ASCII letters,
//! digits and hyphens only, cut to 80 characters, then the extension of
//! the format offered: `melville-moby-dick.epub`.
//!
//! Nothing the server says about a file name is ever used: not its link's
//! last part, not a header. When the rule leaves nothing (a title in
//! Chinese, Arabic or Hebrew), the name is `book-` and eight characters of
//! a hash of the entry's id. A Windows device name gets `-book` after it.
//! The whole path is kept under 240 characters by shortening the name; a
//! name that would be shorter than [`SHORTEST`] there is refused. A clash
//! takes `-2`, `-3`, and so on; the caller never writes over a file.

use std::path::{Path, PathBuf};

use sha1::{Digest, Sha1};
use textweaver_catalog::Format;

/// The longest name before its extension (E3).
pub(crate) const LONGEST: usize = 80;

/// The longest whole path, in characters (R5).
pub(crate) const PATH_LIMIT: usize = 240;

/// The shortest name kept when the path is long.
pub(crate) const SHORTEST: usize = 8;

/// The most numbered names tried for one book.
pub(crate) const MOST_TRIES: usize = 999;

/// Windows device names, which no file may take, with any extension.
const DEVICES: &[&str] = &[
    "con", "prn", "aux", "nul", "com0", "com1", "com2", "com3", "com4", "com5", "com6", "com7",
    "com8", "com9", "lpt0", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// A letter with an accent or a ligature, as plain letters; `None` for any
/// other character.
fn plain_letters(c: char) -> Option<&'static str> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'č' | 'ĉ' | 'ċ' => "c",
        'ď' | 'đ' | 'ð' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
        'þ' => "th",
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

/// `text` in lowercase ASCII letters and digits, every other run of
/// characters one hyphen, with no hyphen at either end.
pub(crate) fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in text.chars().flat_map(char::to_lowercase) {
        let piece: Option<String> = if c.is_ascii_lowercase() || c.is_ascii_digit() {
            Some(c.to_string())
        } else {
            plain_letters(c).map(str::to_owned)
        };
        match piece {
            Some(p) => {
                if gap && !out.is_empty() {
                    out.push('-');
                }
                gap = false;
                out.push_str(&p);
            }
            None => gap = true,
        }
    }
    out
}

/// The last name of an author as a catalog gives it: the part before a
/// comma ("Melville, Herman"), else the last word ("Herman Melville").
fn last_name(author: &str) -> String {
    let author = author.trim();
    let part = match author.split_once(',') {
        Some((before, _)) if !before.trim().is_empty() => before,
        _ => author.split_whitespace().last().unwrap_or(""),
    };
    slug(part)
}

/// `name` cut to at most `max` characters, at a hyphen when one is near
/// the end, with no hyphen left at the end.
fn cut(name: &str, max: usize) -> String {
    if name.chars().count() <= max {
        return name.to_owned();
    }
    // Plain ASCII: a byte is a character.
    let mut out = name[..max].to_owned();
    if let Some(i) = out.rfind('-')
        && i >= max.saturating_sub(16)
        && i > 0
    {
        out.truncate(i);
    }
    out.trim_end_matches('-').to_owned()
}

/// Eight characters of a hash of an entry's id.
pub(crate) fn short_hash(text: &str) -> String {
    let digest = Sha1::digest(text.as_bytes());
    digest.iter().take(4).map(|b| format!("{b:02x}")).collect()
}

/// A SHA-256 hash of `text`, whole, in lowercase hex (64 characters).
pub(crate) fn long_hash(text: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// True when `stem` is a Windows device name, in any case.
fn is_device(stem: &str) -> bool {
    DEVICES.iter().any(|d| d.eq_ignore_ascii_case(stem))
}

/// The book's name without its extension: `melville-moby-dick`.
pub(crate) fn base_name(title: &str, authors: &[String], entry_id: &str) -> String {
    let title = slug(title);
    let author = authors.first().map(|a| last_name(a)).unwrap_or_default();
    let joined = match (author.is_empty(), title.is_empty()) {
        (false, false) => format!("{author}-{title}"),
        (true, false) => title,
        // An author alone names nothing: the hash names the book.
        _ => String::new(),
    };
    let mut name = cut(&joined, LONGEST);
    if name.is_empty() {
        name = format!("book-{}", short_hash(entry_id));
    }
    if is_device(&name) {
        name.push_str("-book");
    }
    name
}

/// The extension for a format offered, from its media type's essence.
pub(crate) fn extension(format: &Format, essence: &str) -> &'static str {
    match format {
        Format::Epub => "epub",
        Format::Kepub => "kepub.epub",
        Format::Daisy if essence.ends_with("+xml") => "xml",
        Format::Daisy => "zip",
        Format::Pdf => "pdf",
        Format::Html => "html",
        Format::Text => "txt",
        Format::Markdown => "md",
        Format::Docx => "docx",
        Format::Odt => "odt",
        Format::Rtf => "rtf",
        Format::Zip => "zip",
        Format::Mobi => "mobi",
        Format::Azw => "azw3",
        Format::Fb2 if essence.ends_with("+zip") => "fb2.zip",
        Format::Fb2 => "fb2",
        Format::Djvu => "djvu",
        Format::Comic if essence.contains("rar") || essence.ends_with("cbr") => "cbr",
        Format::Comic if essence.ends_with("cb7") => "cb7",
        Format::Comic => "cbz",
        Format::Audio if essence == "audio/mpeg" => "mp3",
        Format::Audio if essence == "audio/mp4" => "m4a",
        Format::Audio => "zip",
        Format::ComicPages | Format::Other(_) => "bin",
    }
}

/// True for a name made only of the plain characters (letters, digits,
/// hyphen, underscore, dot), with no dot at either end, no `..`, and no
/// Windows device name before its first dot (`aux.epub`).
pub(crate) fn is_plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains("..")
        && !is_device(name.split('.').next().unwrap_or(name))
}

/// The names to try in `folder`, in order: `base.ext`, then `base-2.ext`,
/// and so on, each shortened so the whole path stays under
/// [`PATH_LIMIT`]. Empty when even the shortest name does not fit.
pub(crate) fn candidates(folder: &Path, base: &str, ext: &str) -> Vec<PathBuf> {
    let folder_len = folder.as_os_str().to_string_lossy().chars().count() + 1;
    let mut out = Vec::new();
    for n in 1..=MOST_TRIES {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!("-{n}")
        };
        let fixed = folder_len + suffix.len() + 1 + ext.len();
        // A numbered name that no longer fits ends the list; the names
        // before it stay.
        let Some(room) = (PATH_LIMIT - 1).checked_sub(fixed) else {
            break;
        };
        let room = room.min(LONGEST);
        if room < SHORTEST && base.len() > room {
            break;
        }
        let mut stem = cut(base, room);
        if stem.is_empty() {
            stem = base[..room.min(base.len())].to_owned();
        }
        // The cut may leave a device name ("aux-tales" to "aux"): checked
        // again on the final stem, which then takes the hash form.
        if is_device(&stem) {
            stem = format!("book-{}", short_hash(base));
            stem.truncate(room.max(SHORTEST));
        }
        let name = format!("{stem}{suffix}.{ext}");
        if is_plain(&name) {
            out.push(folder.join(name));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(authors: &[&str]) -> Vec<String> {
        authors.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn the_spec_example_and_the_comma_form() {
        assert_eq!(
            base_name("Moby-Dick", &names(&["Herman Melville"]), "urn:1"),
            "melville-moby-dick"
        );
        assert_eq!(
            base_name(
                "Moby Dick; or, The Whale",
                &names(&["Melville, Herman"]),
                "x"
            ),
            "melville-moby-dick-or-the-whale"
        );
        assert_eq!(base_name("Emma", &[], "x"), "emma");
    }

    #[test]
    fn accents_become_plain_letters_and_the_rest_a_hyphen() {
        assert_eq!(
            base_name("Les Misérables", &names(&["Victor Hugo"]), "x"),
            "hugo-les-miserables"
        );
        assert_eq!(slug("Straße  Æsop"), "strasse-aesop");
    }

    /// Every character a shell, Windows or a screen reader trips over is
    /// gone, and nothing is left that could leave the folder.
    #[test]
    fn a_hostile_title_leaves_a_plain_name() {
        let hostile = [
            "../../etc/passwd",
            "..\\..\\Windows\\system.ini",
            "C:\\boot.ini",
            "a\u{202e}gpj.exe",
            "$(rm -rf) `x` ; | & > < * ? \" '",
            "\u{0}\u{7}\u{1b}[31m red",
            "   .hidden.  ",
            "con",
            "NUL",
            "lpt1",
            "\u{feff}\u{200b}zero width",
        ];
        for title in hostile {
            let name = base_name(title, &[], "urn:x");
            assert!(is_plain(&name), "{title:?}: {name}");
            assert!(!name.contains('.'), "{title:?}: {name}");
            assert!(!DEVICES.contains(&name.as_str()), "{title:?}: {name}");
            let full = format!("{name}.epub");
            assert!(is_plain(&full), "{full}");
        }
        assert_eq!(base_name("con", &[], "x"), "con-book");
        assert_eq!(base_name("NUL", &[], "x"), "nul-book");
        assert_eq!(base_name("../../etc/passwd", &[], "x"), "etc-passwd");
    }

    #[test]
    fn a_title_with_no_plain_letters_is_named_by_a_hash() {
        let a = base_name("红楼梦", &names(&["曹雪芹"]), "urn:book:1");
        let b = base_name("שלום", &[], "urn:book:2");
        let c = base_name("ألف ليلة وليلة", &[], "urn:book:1");
        assert!(a.starts_with("book-") && a.len() == 13, "{a}");
        assert_ne!(a, b);
        assert_eq!(a, c, "the same entry id, the same name");
        assert!(is_plain(&a));
    }

    #[test]
    fn a_long_title_is_cut_to_eighty_at_a_hyphen() {
        let title = "word ".repeat(60);
        let name = base_name(&title, &names(&["Ada Example"]), "x");
        assert!(name.len() <= LONGEST, "{}", name.len());
        assert!(!name.ends_with('-'));
        assert!(name.starts_with("example-word-word"));
    }

    #[test]
    fn names_number_on_a_clash_and_keep_the_path_short() {
        let folder = Path::new("D:/books/lib");
        let all = candidates(folder, "melville-moby-dick", "epub");
        assert_eq!(all[0], folder.join("melville-moby-dick.epub"));
        assert_eq!(all[1], folder.join("melville-moby-dick-2.epub"));
        assert_eq!(all[2], folder.join("melville-moby-dick-3.epub"));
        let deep = PathBuf::from(format!("D:/{}", "d".repeat(180)));
        let long = candidates(&deep, &"a".repeat(80), "epub");
        for p in &long {
            assert!(p.to_string_lossy().chars().count() < PATH_LIMIT, "{p:?}");
        }
        assert!(!long.is_empty());
        let too_deep = PathBuf::from(format!("D:/{}", "d".repeat(230)));
        assert!(candidates(&too_deep, "melville-moby-dick", "epub").is_empty());
    }

    /// A long folder leaves room for eight characters; the cut at the
    /// hyphen would leave `aux`, a device: the final name is checked.
    #[test]
    fn a_cut_never_leaves_a_device_name() {
        let base = base_name("Aux Tales of Wonder", &[], "x");
        assert_eq!(base, "aux-tales-of-wonder");
        // Room for exactly eight: 239 - 8 - 1 - 4 characters of folder.
        let folder = PathBuf::from(format!("D:/{}", "d".repeat(239 - 8 - 1 - 4 - 1 - 3)));
        let all = candidates(&folder, &base, "epub");
        assert!(!all.is_empty());
        for p in &all {
            let name = p.file_name().unwrap().to_str().unwrap();
            assert!(is_plain(name), "{name}");
            let stem = name.split('.').next().unwrap();
            assert!(!is_device(stem), "{name}");
        }
        for bad in ["aux.epub", "AUX.epub", "con.kepub.epub", "Com1.txt", "nul"] {
            assert!(!is_plain(bad), "{bad}");
        }
        assert!(is_plain("aux-book.epub"));
        assert!(is_plain("auxiliary.epub"));
    }

    #[test]
    fn extensions_follow_the_format_offered() {
        assert_eq!(extension(&Format::Epub, "application/epub+zip"), "epub");
        assert_eq!(extension(&Format::Text, "text/plain"), "txt");
        assert_eq!(
            extension(&Format::Other("application/x-thing".into()), "x"),
            "bin"
        );
        assert_eq!(extension(&Format::Daisy, "application/x-dtbook+xml"), "xml");
    }
}
