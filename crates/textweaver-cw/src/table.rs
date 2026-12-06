//! The International Morse code.
//!
//! Source: Recommendation ITU-R M.1677-1, "International Morse code"
//! (10/2009), Part I: the letters, the accented E, the figures, the
//! punctuation marks and miscellaneous signs, and the signals used in
//! transmission (understood, error, invitation to transmit, wait, end of
//! work, starting signal). The cross sign `.-.-.` is also the
//! recommendation's end-of-message signal, written AR, so AR, the `+`
//! sign and RN are one code. The double hyphen `-...-` is both `=` and the
//! separation signal BT. The codes were checked against the table in the
//! research for this crate (Wikipedia's transcription of M.1677-1); the
//! recommendation itself is a PDF and was not fetched.
//!
//! Beyond the recommendation, in wide use: the accented letters Ä, Ö, Ü,
//! Ñ, Ç, Å, À and È (À and Å share one code), and the prosigns BK, KA
//! (another name of CT) and SOS. Typographic dashes are sent as the
//! hyphen, typographic quotes as the plain ones, and the multiplication
//! sign as X ([`sent_as`]).
//!
//! Written as dots and dashes: `.` is a dit, `-` a dah. They are never
//! shown to the reader (the owner's decision): only the renderer reads
//! them.

/// A sendable symbol: one character, or a prosign sent as one unbroken
/// character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    /// A character as it is sent ([`sent_as`]): uppercase where it has a
    /// case.
    Char(char),
    /// A prosign by its usual name ("BT", "AR").
    Prosign(&'static str),
}

impl Symbol {
    /// The code in dots and dashes.
    pub fn code(self) -> &'static str {
        match self {
            // Every `Char` and `Prosign` is made from a table entry.
            Symbol::Char(c) => code(c).unwrap_or(""),
            Symbol::Prosign(p) => prosign(p).unwrap_or(""),
        }
    }

    /// How the symbol is written for a reader: the character, or the
    /// prosign in angle brackets (`<BT>`), the usual way to write one.
    pub fn label(self) -> String {
        match self {
            Symbol::Char(c) => c.to_string(),
            Symbol::Prosign(p) => format!("<{p}>"),
        }
    }
}

/// The prosigns textweaver sends, by name, with their codes, in
/// alphabetical order. A prosign is written in a text between angle
/// brackets (`<BT>`, `<AR>`) and sent as one character with no gap
/// between its letters.
pub const PROSIGNS: &[(&str, &str)] = &[
    // End of message (the cross sign).
    ("AR", ".-.-."),
    // Wait.
    ("AS", ".-..."),
    // Break.
    ("BK", "-...-.-"),
    // Separation, new paragraph (the double hyphen).
    ("BT", "-...-"),
    // Starting signal.
    ("CT", "-.-.-"),
    // Error: eight dits.
    ("HH", "........"),
    // Starting signal, by its other name: the same code as CT.
    ("KA", "-.-.-"),
    // Invitation for a named station to transmit (the open bracket).
    ("KN", "-.--."),
    // End of work.
    ("SK", "...-.-"),
    // Understood.
    ("SN", "...-."),
    // Distress.
    ("SOS", "...---..."),
];

/// One character for each code that types a character, in lower case, as
/// the decoder types it, searched in this order. The decoder borrows its
/// slices.
///
/// Which of À and Å the shared code types back (the owner's choice) is
/// set in three places: `à` here, `å` in [`SENT_ONLY`], and the test
/// constant `SHARED_LETTER` in `decode.rs`. Swap the two letters and the
/// constant together.
pub(crate) const KEYED: &str = "abcdefghijklmnopqrstuvwxyz0123456789.,:?'-/()\"=+@!&;_$éäöüñçàè";

/// Characters that are sent with a code that types another character:
/// the letter of the À and Å pair that is not keyed.
pub(crate) const SENT_ONLY: &[char] = &['å'];

/// Every entry of the table: each character [`code`] knows, in the form
/// it is sent, then each prosign, with its code in dots and dashes.
pub fn entries() -> impl Iterator<Item = (Symbol, &'static str)> {
    KEYED
        .chars()
        .chain(SENT_ONLY.iter().copied())
        .filter_map(|c| {
            let sent = sent_as(c)?;
            Some((Symbol::Char(sent), sent_code(sent)?))
        })
        .chain(
            PROSIGNS
                .iter()
                .map(|(name, code)| (Symbol::Prosign(name), *code)),
        )
}

/// The code of prosign `name` (letters in either case, no brackets).
pub fn prosign(name: &str) -> Option<&'static str> {
    PROSIGNS
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, c)| *c)
}

/// The name as stored in [`PROSIGNS`], for a name in any case.
pub(crate) fn prosign_name(name: &str) -> Option<&'static str> {
    PROSIGNS
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(n, _)| *n)
}

/// `c` as it is sent: the uppercase letter, the plain form of a
/// typographic quote or dash, X for the multiplication sign. `None` for a
/// character Morse code does not have (it is skipped and counted).
pub fn sent_as(c: char) -> Option<char> {
    let sent = match c {
        'a'..='z' => c.to_ascii_uppercase(),
        'é' => 'É',
        'ä' => 'Ä',
        'ö' => 'Ö',
        'ü' => 'Ü',
        'ñ' => 'Ñ',
        'ç' => 'Ç',
        'å' => 'Å',
        'à' => 'À',
        'è' => 'È',
        // The multiplication sign is sent as the letter X (M.1677-1).
        '×' => 'X',
        // Typographic quotes and apostrophes as their plain forms.
        '\u{2018}' | '\u{2019}' => '\'',
        '\u{201C}' | '\u{201D}' => '"',
        // Hyphens, dashes, the horizontal bar and the minus sign as the
        // hyphen.
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        _ => c,
    };
    sent_code(sent).map(|_| sent)
}

/// The code of `c`, in either case: the code of [`sent_as`]`(c)`. `None`
/// for a character Morse code does not have (it is skipped and counted).
pub fn code(c: char) -> Option<&'static str> {
    sent_as(c).and_then(sent_code)
}

/// The code of a character in the form it is sent.
fn sent_code(c: char) -> Option<&'static str> {
    Some(match c {
        'A' => ".-",
        'B' => "-...",
        'C' => "-.-.",
        'D' => "-..",
        'E' => ".",
        'É' => "..-..",
        'F' => "..-.",
        'G' => "--.",
        'H' => "....",
        'I' => "..",
        'J' => ".---",
        'K' => "-.-",
        'L' => ".-..",
        'M' => "--",
        'N' => "-.",
        'O' => "---",
        'P' => ".--.",
        'Q' => "--.-",
        'R' => ".-.",
        'S' => "...",
        'T' => "-",
        'U' => "..-",
        'V' => "...-",
        'W' => ".--",
        'X' => "-..-",
        'Y' => "-.--",
        'Z' => "--..",
        // Accented letters in wide use, not in M.1677-1. À and Å share a
        // code.
        'Ä' => ".-.-",
        'Ö' => "---.",
        'Ü' => "..--",
        'Ñ' => "--.--",
        'Ç' => "-.-..",
        'Å' | 'À' => ".--.-",
        'È' => ".-..-",
        '1' => ".----",
        '2' => "..---",
        '3' => "...--",
        '4' => "....-",
        '5' => ".....",
        '6' => "-....",
        '7' => "--...",
        '8' => "---..",
        '9' => "----.",
        '0' => "-----",
        // Punctuation marks and miscellaneous signs (M.1677-1).
        '.' => ".-.-.-",
        ',' => "--..--",
        ':' => "---...",
        '?' => "..--..",
        '\'' => ".----.",
        '-' => "-....-",
        '/' => "-..-.",
        '(' => "-.--.",
        ')' => "-.--.-",
        '"' => ".-..-.",
        '=' => "-...-",
        '+' => ".-.-.",
        '@' => ".--.-.",
        // In wide use, not in M.1677-1.
        '!' => "-.-.--",
        '&' => ".-...",
        ';' => "-.-.-.",
        '_' => "..--.-",
        '$' => "...-..-",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn letters_and_figures_follow_the_itu_table() {
        let letters = [
            ".-", "-...", "-.-.", "-..", ".", "..-.", "--.", "....", "..", ".---", "-.-", ".-..",
            "--", "-.", "---", ".--.", "--.-", ".-.", "...", "-", "..-", "...-", ".--", "-..-",
            "-.--", "--..",
        ];
        for (c, want) in ('A'..='Z').zip(letters) {
            assert_eq!(code(c), Some(want), "{c}");
            assert_eq!(code(c.to_ascii_lowercase()), Some(want), "{c}");
        }
        let figures = [
            "-----", ".----", "..---", "...--", "....-", ".....", "-....", "--...", "---..",
            "----.",
        ];
        for (c, want) in ('0'..='9').zip(figures) {
            assert_eq!(code(c), Some(want), "{c}");
        }
        assert_eq!(code('é'), Some("..-.."));
    }

    #[test]
    fn punctuation_follows_the_itu_table() {
        for (c, want) in [
            ('.', ".-.-.-"),
            (',', "--..--"),
            (':', "---..."),
            ('?', "..--.."),
            ('\'', ".----."),
            ('-', "-....-"),
            ('/', "-..-."),
            ('(', "-.--."),
            (')', "-.--.-"),
            ('"', ".-..-."),
            ('=', "-...-"),
            ('+', ".-.-."),
            ('@', ".--.-."),
            ('×', "-..-"),
        ] {
            assert_eq!(code(c), Some(want), "{c}");
        }
        for c in ['#', '*', '<', '\u{263A}', ' ', '\u{2026}', 'ø', 'ß'] {
            assert_eq!(code(c), None, "{c}");
            assert_eq!(sent_as(c), None, "{c}");
        }
    }

    #[test]
    fn prosigns_share_codes_as_the_itu_says() {
        assert_eq!(prosign("AR"), code('+'));
        assert_eq!(prosign("bt"), code('='));
        assert_eq!(prosign("KN"), code('('));
        assert_eq!(prosign("AS"), code('&'));
        assert_eq!(prosign("SK"), Some("...-.-"));
        assert_eq!(prosign("SN"), Some("...-."));
        assert_eq!(prosign("CT"), Some("-.-.-"));
        assert_eq!(prosign("HH"), Some("........"));
        assert_eq!(prosign("XX"), None);
        assert_eq!(Symbol::Prosign("BT").label(), "<BT>");
        assert_eq!(Symbol::Char('A').code(), ".-");
    }

    #[test]
    fn the_new_prosigns_have_their_codes() {
        assert_eq!(prosign("BK"), Some("-...-.-"));
        assert_eq!(prosign("ka"), Some("-.-.-"));
        assert_eq!(prosign("SOS"), Some("...---..."));
        assert_eq!(prosign("sos"), Some("...---..."));
        assert_eq!(prosign("KA"), prosign("CT"));
        let names: Vec<&str> = PROSIGNS.iter().map(|(n, _)| *n).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted);
    }

    #[test]
    fn the_accented_letters_have_their_codes() {
        for (lower, upper, want) in [
            ('ä', 'Ä', ".-.-"),
            ('ö', 'Ö', "---."),
            ('ü', 'Ü', "..--"),
            ('ñ', 'Ñ', "--.--"),
            ('ç', 'Ç', "-.-.."),
            ('å', 'Å', ".--.-"),
            ('à', 'À', ".--.-"),
            ('è', 'È', ".-..-"),
            ('é', 'É', "..-.."),
        ] {
            assert_eq!(code(lower), Some(want), "{lower}");
            assert_eq!(code(upper), Some(want), "{upper}");
            assert_eq!(sent_as(lower), Some(upper), "{lower}");
        }
    }

    #[test]
    fn dashes_are_sent_as_the_hyphen() {
        for c in [
            '\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2014}', '\u{2015}', '\u{2212}',
        ] {
            assert_eq!(sent_as(c), Some('-'), "{}", c as u32);
            assert_eq!(code(c), Some("-....-"), "{}", c as u32);
        }
    }

    #[test]
    fn curly_quotes_are_sent_as_the_plain_ones() {
        for (c, plain) in [
            ('\u{2018}', '\''),
            ('\u{2019}', '\''),
            ('\u{201C}', '"'),
            ('\u{201D}', '"'),
        ] {
            assert_eq!(sent_as(c), Some(plain));
            assert_eq!(code(c), code(plain));
        }
    }

    #[test]
    fn only_the_ruled_codes_are_shared() {
        let mut by_code: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (symbol, code) in entries() {
            by_code.entry(code).or_default().push(symbol.label());
        }
        let mut shared: Vec<Vec<String>> = by_code.into_values().filter(|v| v.len() > 1).collect();
        for v in &mut shared {
            v.sort();
        }
        shared.sort();
        let mut want: Vec<Vec<String>> = [
            ["(", "<KN>"],
            ["+", "<AR>"],
            ["&", "<AS>"],
            ["<CT>", "<KA>"],
            ["=", "<BT>"],
            ["À", "Å"],
        ]
        .iter()
        .map(|p| {
            let mut v: Vec<String> = p.iter().map(|s| (*s).to_owned()).collect();
            v.sort();
            v
        })
        .collect();
        want.sort();
        assert_eq!(shared, want);
    }

    #[test]
    fn the_new_codes_were_not_in_the_table_before() {
        // The codes of the table before beta 7, characters and prosigns.
        let old = [
            ".-", "-...", "-.-.", "-..", ".", "..-..", "..-.", "--.", "....", "..", ".---", "-.-",
            ".-..", "--", "-.", "---", ".--.", "--.-", ".-.", "...", "-", "..-", "...-", ".--",
            "-..-", "-.--", "--..", ".----", "..---", "...--", "....-", ".....", "-....", "--...",
            "---..", "----.", "-----", ".-.-.-", "--..--", "---...", "..--..", ".----.", "-....-",
            "-..-.", "-.--.", "-.--.-", ".-..-.", "-...-", ".-.-.", ".--.-.", "-.-.--", ".-...",
            "-.-.-.", "..--.-", "...-..-", "-.-.-", "........", "...-.-", "...-.",
        ];
        for c in ['ä', 'ö', 'ü', 'ñ', 'ç', 'å', 'à', 'è'] {
            let got = code(c).unwrap_or("");
            assert!(!old.contains(&got), "{c}");
        }
        for p in ["SOS", "BK"] {
            assert!(!old.contains(&prosign(p).unwrap_or("")), "{p}");
        }
    }

    #[test]
    fn entries_list_every_character_and_prosign() {
        let all: Vec<(Symbol, &str)> = entries().collect();
        assert_eq!(
            all.len(),
            KEYED.chars().count() + SENT_ONLY.len() + PROSIGNS.len()
        );
        assert!(all.contains(&(Symbol::Char('A'), ".-")));
        assert!(all.contains(&(Symbol::Char('Å'), ".--.-")));
        assert!(all.contains(&(Symbol::Prosign("SOS"), "...---...")));
        for (symbol, code) in &all {
            assert_eq!(symbol.code(), *code);
            if let Symbol::Char(c) = symbol {
                assert_eq!(sent_as(*c), Some(*c), "{c}");
            }
        }
    }

    #[test]
    fn every_character_with_a_code_is_an_entry() {
        let chars: Vec<Symbol> = entries().map(|(s, _)| s).collect();
        let mut keyed = 0;
        for c in (0..=0xFFFFu32).filter_map(char::from_u32) {
            if let Some(sent) = sent_as(c) {
                keyed += 1;
                assert!(
                    chars.contains(&Symbol::Char(sent)),
                    "{} is sent as {sent} but is not an entry",
                    c as u32
                );
                assert!(
                    KEYED.contains(sent.to_lowercase().next().unwrap_or(sent))
                        || SENT_ONLY.contains(&sent.to_lowercase().next().unwrap_or(sent)),
                    "{sent} is not in KEYED or SENT_ONLY"
                );
            }
        }
        assert!(keyed > 0);
    }

    #[test]
    fn a_symbol_holds_what_is_sent() {
        for (c, label) in [
            ('\u{2014}', "-"),
            ('\u{201C}', "\""),
            ('×', "X"),
            ('ñ', "Ñ"),
        ] {
            let sent = sent_as(c).map(|s| Symbol::Char(s).label());
            assert_eq!(sent.as_deref(), Some(label));
        }
    }
}
