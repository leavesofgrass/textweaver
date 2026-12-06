//! The extended codes: Morse codes of textweaver's own for editing.
//!
//! Six codes that the Morse table does not have act as keys or change
//! what is typed: Shift, Backspace, Enter, Space, Escape and the command
//! palette. The three that act as keys (Enter, Escape, the palette) are
//! six elements long, so none sits one element away from any Morse
//! character or prosign; the three that only change text are five.
//!
//! Shift then a letter types its capital; Shift then a character with a
//! pair types the pair's sign (`3` types `#`, `(` types `[`).
//!
//! A code or pair in the settings that cannot be used is kept in the
//! settings and not used; [`ExtendedCodes::new`] says which and why.

use crate::decode::{Code, Keyed, decode};
use crate::table::code;

/// What an extended code does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Editing {
    /// The next character is a capital, or its pair's sign.
    Shift,
    /// Removes the last keyed character.
    Backspace,
    /// As the Enter key.
    Enter,
    /// Types a space.
    Space,
    /// As the Escape key.
    Escape,
    /// Opens the command palette.
    Palette,
}

impl Editing {
    /// In the order they are listed and checked.
    pub const ALL: [Editing; 6] = [
        Editing::Shift,
        Editing::Backspace,
        Editing::Enter,
        Editing::Space,
        Editing::Escape,
        Editing::Palette,
    ];

    /// The default code, in dots and dashes.
    pub const fn default_code(self) -> &'static str {
        match self {
            Editing::Shift => ".---.",
            Editing::Backspace => "-..--",
            Editing::Enter => ".--..-",
            Editing::Space => "--..-",
            Editing::Escape => "--.-..",
            // The Backspace code and one more dah: the only six-element
            // code with no Morse character, prosign or other key code one
            // element changed away.
            Editing::Palette => "-..---",
        }
    }

    /// "shift", "backspace", "enter", "space", "escape", "palette": the
    /// end of the setting's key (`code_shift`) and of the name's message
    /// id (`cw-code-name-shift`).
    pub const fn id(self) -> &'static str {
        match self {
            Editing::Shift => "shift",
            Editing::Backspace => "backspace",
            Editing::Enter => "enter",
            Editing::Space => "space",
            Editing::Escape => "escape",
            Editing::Palette => "palette",
        }
    }
}

/// The default Shift pairs for figures.
pub const DEFAULT_SHIFT_FIGURES: &str = "3# 5% 6^ 7& 8*";

/// The default Shift pairs for signs.
pub const DEFAULT_SHIFT_SIGNS: &str = r",< .> /\ '` ([ )] -~ !|";

/// A code or pair in the settings that is not used, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeProblem {
    /// The Morse table has this code, or it is the error sign.
    Taken(Editing),
    /// Two codes are alike; `kept` is used.
    Twice {
        /// The code not used.
        unused: Editing,
        /// The code used, first in [`Editing::ALL`].
        kept: Editing,
    },
    /// A pair whose first character is a letter, has no Morse code or
    /// decodes as a prosign; whose second is a space or a control
    /// character; or whose first character another pair already has.
    BadPair(String),
}

/// The extended codes in use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtendedCodes {
    codes: Vec<(Editing, Code)>,
    pairs: Vec<(char, char)>,
}

impl ExtendedCodes {
    /// The table from the settings' texts, in the order of
    /// [`Editing::ALL`], and what could not be used. A code may be words
    /// ("dit dah") or dots and dashes; an empty one is off. `pairs` are
    /// the texts of the pair settings, figures first: pairs of two
    /// characters with spaces between.
    pub fn new(codes: [&str; 6], pairs: &[&str]) -> (ExtendedCodes, Vec<CodeProblem>) {
        let mut table = ExtendedCodes::default();
        let mut problems = Vec::new();
        for (editing, text) in Editing::ALL.into_iter().zip(codes) {
            // Empty turns the code off; a shape the store would refuse is
            // off as well, since the store puts it back before it is read.
            let Some(c) = parse_code(text) else {
                continue;
            };
            if !matches!(decode(&c.to_string()), Keyed::Unknown(_)) {
                problems.push(CodeProblem::Taken(editing));
                continue;
            }
            if let Some(&(kept, _)) = table.codes.iter().find(|(_, k)| *k == c) {
                problems.push(CodeProblem::Twice {
                    unused: editing,
                    kept,
                });
                continue;
            }
            table.codes.push((editing, c));
        }
        for text in pairs {
            for item in text.split_whitespace() {
                match pair_of(item) {
                    Some((from, to)) if !table.pairs.iter().any(|(f, _)| *f == from) => {
                        table.pairs.push((from, to));
                    }
                    _ => problems.push(CodeProblem::BadPair(item.to_owned())),
                }
            }
        }
        (table, problems)
    }

    /// The table of the defaults.
    pub fn defaults() -> ExtendedCodes {
        let codes = Editing::ALL.map(Editing::default_code);
        ExtendedCodes::new(codes, &[DEFAULT_SHIFT_FIGURES, DEFAULT_SHIFT_SIGNS]).0
    }

    /// What `code` does, if it is one of the six.
    pub fn editing(&self, code: Code) -> Option<Editing> {
        self.codes.iter().find(|(_, c)| *c == code).map(|(e, _)| *e)
    }

    /// What Shift then `c` types: a letter's capital, or a pair's sign.
    pub fn shifted(&self, c: char) -> Option<char> {
        if c.is_alphabetic() {
            let mut upper = c.to_uppercase();
            return match (upper.next(), upper.next()) {
                (Some(u), None) if u != c => Some(u),
                _ => None,
            };
        }
        self.pairs.iter().find(|(f, _)| *f == c).map(|(_, t)| *t)
    }
}

/// A usable pair from two characters: the first keyable, not a letter
/// and not one of the signs whose code is a prosign's (`+`, `&`, `=`);
/// the second printable.
fn pair_of(item: &str) -> Option<(char, char)> {
    let mut chars = item.chars();
    let (from, to) = (chars.next()?, chars.next()?);
    if chars.next().is_some() {
        return None;
    }
    let keyable = !from.is_alphabetic() && code(from).is_some() && !matches!(from, '+' | '&' | '=');
    let typable = !to.is_whitespace() && !to.is_control();
    (keyable && typable).then_some((from, to))
}

/// A code from words ("dit dah", in any letter case) or from dots and
/// dashes. `None` when empty or anything else.
pub fn parse_code(text: &str) -> Option<Code> {
    let text = text.trim();
    if !text.chars().any(char::is_alphabetic) {
        return Code::parse(text);
    }
    let mut c = Code::EMPTY;
    for word in text.split_whitespace() {
        let dah = if word.eq_ignore_ascii_case("dit") {
            false
        } else if word.eq_ignore_ascii_case("dah") {
            true
        } else {
            return None;
        };
        c = c.with(dah)?;
    }
    (c.elements() > 0).then_some(c)
}

/// "dit dit dah dah dit".
pub fn code_words(code: Code) -> String {
    (0..code.elements())
        .map(|i| if code.is_dah(i) { "dah" } else { "dit" })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::entries;

    fn defaults_with_problems() -> (ExtendedCodes, Vec<CodeProblem>) {
        ExtendedCodes::new(
            Editing::ALL.map(Editing::default_code),
            &[DEFAULT_SHIFT_FIGURES, DEFAULT_SHIFT_SIGNS],
        )
    }

    fn c(s: &str) -> Code {
        Code::parse(s).unwrap()
    }

    /// The codes one element away: one changed, one added at the end, or
    /// the last removed.
    fn neighbors(code: &str) -> Vec<String> {
        let mut out = Vec::new();
        for i in 0..code.len() {
            let mut b = code.as_bytes().to_vec();
            b[i] = if b[i] == b'.' { b'-' } else { b'.' };
            out.push(String::from_utf8(b).unwrap());
        }
        out.push(format!("{code}."));
        out.push(format!("{code}-"));
        if code.len() > 1 {
            out.push(code[..code.len() - 1].to_owned());
        }
        out
    }

    #[test]
    fn default_codes_are_free_in_the_morse_table() {
        let mut seen = Vec::new();
        for e in Editing::ALL {
            let code = e.default_code();
            assert!(
                matches!(decode(code), Keyed::Unknown(_)),
                "{e:?}: {code} is in the table"
            );
            assert!(!code.bytes().all(|b| b == b'.'), "{e:?} is all dits");
            assert!(!seen.contains(&code), "{e:?} repeats a code");
            seen.push(code);
            // Not in the table under any name, nor a prosign.
            assert!(entries().all(|(_, k)| k != code), "{e:?}");
        }
        let (_, problems) = defaults_with_problems();
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn the_spare_codes_stay_spare() {
        let (t, _) = defaults_with_problems();
        for spare in [
            "..-.-", "..--.", ".-.--", ".--..", "-.---", "--.-.", "---.-", "----",
        ] {
            assert!(
                matches!(decode(spare), Keyed::Unknown(_)),
                "{spare} is in the Morse table"
            );
            assert_eq!(t.editing(c(spare)), None, "{spare} is an editing code");
        }
    }

    #[test]
    fn default_pairs_start_with_a_keyable_sign() {
        let (t, problems) = defaults_with_problems();
        assert!(problems.is_empty(), "{problems:?}");
        for item in DEFAULT_SHIFT_FIGURES
            .split_whitespace()
            .chain(DEFAULT_SHIFT_SIGNS.split_whitespace())
        {
            let mut chars = item.chars();
            let (from, to) = (chars.next().unwrap(), chars.next().unwrap());
            assert!(code(from).is_some(), "{from} has no code");
            assert!(!from.is_alphabetic());
            assert_eq!(t.shifted(from), Some(to));
        }
        assert_eq!(DEFAULT_SHIFT_FIGURES.split_whitespace().count(), 5);
        assert_eq!(DEFAULT_SHIFT_SIGNS.split_whitespace().count(), 8);
        // The figures with codes of their own signs have no pair.
        for f in ['1', '2', '4', '9', '0'] {
            assert_eq!(t.shifted(f), None, "{f}");
        }
    }

    #[test]
    fn a_taken_code_is_reported_and_not_used() {
        let mut codes = Editing::ALL.map(Editing::default_code);
        codes[1] = "dit dah";
        let (t, problems) = ExtendedCodes::new(codes, &[]);
        assert_eq!(problems, vec![CodeProblem::Taken(Editing::Backspace)]);
        assert_eq!(t.editing(c(".-")), None);
        assert_eq!(t.editing(c("-..--")), None);
        // The others keep working.
        assert_eq!(t.editing(c(".--..-")), Some(Editing::Enter));
        // The error sign is taken too.
        codes[1] = "........";
        let (_, problems) = ExtendedCodes::new(codes, &[]);
        assert_eq!(problems, vec![CodeProblem::Taken(Editing::Backspace)]);
    }

    #[test]
    fn two_codes_alike_keep_the_first() {
        let mut codes = Editing::ALL.map(Editing::default_code);
        codes[4] = codes[2];
        let (t, problems) = ExtendedCodes::new(codes, &[]);
        assert_eq!(
            problems,
            vec![CodeProblem::Twice {
                unused: Editing::Escape,
                kept: Editing::Enter
            }]
        );
        assert_eq!(t.editing(c(".--..-")), Some(Editing::Enter));
    }

    #[test]
    fn an_empty_code_is_off_without_a_problem() {
        let mut codes = Editing::ALL.map(Editing::default_code);
        codes[5] = "  ";
        let (t, problems) = ExtendedCodes::new(codes, &[]);
        assert!(problems.is_empty());
        assert_eq!(t.editing(c("-..---")), None);
        assert_eq!(t.editing(c(".---.")), Some(Editing::Shift));
    }

    #[test]
    fn shift_gives_capitals_and_pairs() {
        let t = ExtendedCodes::defaults();
        assert_eq!(t.shifted('a'), Some('A'));
        assert_eq!(t.shifted('é'), Some('É'));
        assert_eq!(t.shifted('3'), Some('#'));
        assert_eq!(t.shifted('/'), Some('\\'));
        assert_eq!(t.shifted('\''), Some('`'));
        assert_eq!(t.shifted('('), Some('['));
        assert_eq!(t.shifted(')'), Some(']'));
        assert_eq!(t.shifted('.'), Some('>'));
        assert_eq!(t.shifted('8'), Some('*'));
        assert_eq!(t.shifted('?'), None);
    }

    #[test]
    fn codes_read_from_words_and_from_dots() {
        let words = parse_code("dit DAH dah Dit").unwrap();
        assert_eq!(words, c(".--."));
        assert_eq!(parse_code(" .--. "), Some(words));
        assert_eq!(code_words(words), "dit dah dah dit");
        assert_eq!(parse_code(""), None);
        assert_eq!(parse_code("dit dot"), None);
        assert_eq!(parse_code(".x-"), None);
        for e in Editing::ALL {
            let k = c(e.default_code());
            assert_eq!(parse_code(&code_words(k)), Some(k));
        }
    }

    /// No Morse character or prosign is one element (changed, added at
    /// the end, or the last removed) from the codes that act as keys, and
    /// no two of them are one element apart (R43). The palette's code,
    /// with its last dah removed, is the Backspace code: allowed, since
    /// Backspace is not a key code.
    #[test]
    fn command_codes_keep_their_distance() {
        let keys = [Editing::Enter, Editing::Escape, Editing::Palette];
        let mut found = Vec::new();
        for e in keys {
            for n in neighbors(e.default_code()) {
                let got = decode(&n);
                found.push(format!("{e:?} {n} {got:?}"));
                match got {
                    Keyed::Unknown(_) => {}
                    other => panic!("{e:?} is one element from {n}, {other:?}"),
                }
                for k in keys {
                    assert_ne!(n, k.default_code(), "{e:?} is one element from {k:?}");
                }
            }
        }
        assert!(!found.is_empty());
    }

    /// The codes one element changed away, same length.
    fn substituted(code: &str) -> Vec<String> {
        (0..code.len())
            .map(|i| {
                let mut b = code.as_bytes().to_vec();
                b[i] = if b[i] == b'.' { b'-' } else { b'.' };
                String::from_utf8(b).unwrap()
            })
            .collect()
    }

    /// The codes that act as keys (Enter, Escape, the palette) have no
    /// entry of the whole table one element changed away: no letter,
    /// figure, sign, accented letter or prosign, and no other extended
    /// code. The five-element codes (Shift, Backspace, Space) only change
    /// text and sit among the figures by design; they are not held to it.
    #[test]
    fn key_codes_have_no_neighbor_one_element_changed() {
        let all: Vec<&str> = entries().map(|(_, k)| k).collect();
        let mut checked = 0;
        for e in [Editing::Enter, Editing::Escape, Editing::Palette] {
            let code = e.default_code();
            for n in substituted(code) {
                checked += 1;
                assert!(
                    !all.contains(&n.as_str()),
                    "{e:?} {code}: {n} is in the table"
                );
                assert!(
                    matches!(decode(&n), Keyed::Unknown(_)),
                    "{e:?} {code}: {n} decodes"
                );
                for other in Editing::ALL {
                    assert_ne!(n, other.default_code(), "{e:?} {code}: {n} is {other:?}");
                }
            }
            // No code of the table starts with it.
            assert!(
                !all.iter()
                    .any(|k| k.len() > code.len() && k.starts_with(code)),
                "{e:?} {code} begins a longer code"
            );
        }
        assert_eq!(checked, 18);
    }

    #[test]
    fn bad_pairs_are_reported() {
        let codes = Editing::ALL.map(Editing::default_code);
        let (t, problems) = ExtendedCodes::new(codes, &["+x &y =z 3x a1 1 5% 5$ ?ab"]);
        assert_eq!(
            problems,
            ["+x", "&y", "=z", "a1", "1", "5$", "?ab"]
                .map(|p| CodeProblem::BadPair(p.to_owned()))
                .to_vec()
        );
        assert_eq!(t.shifted('3'), Some('x'));
        assert_eq!(t.shifted('5'), Some('%'));
        // The figures setting is read before the signs setting.
        let (t, problems) = ExtendedCodes::new(codes, &["3#", "3$ ,<"]);
        assert_eq!(problems, vec![CodeProblem::BadPair("3$".to_owned())]);
        assert_eq!(t.shifted('3'), Some('#'));
        assert_eq!(t.shifted(','), Some('<'));
        // A pair may not type a space or a control character.
        let (_, problems) = ExtendedCodes::new(codes, &["3\u{7}"]);
        assert_eq!(problems.len(), 1);
    }
}
