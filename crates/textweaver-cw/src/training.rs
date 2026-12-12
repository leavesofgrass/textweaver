//! CW practice: Koch-method lessons, random drills, and checking what the
//! learner copied.
//!
//! - **The Koch method** starts with two characters sent at full character
//!   speed and adds one when the learner copies 90 percent or better (the
//!   threshold is the caller's; textweaver's setting defaults to 90). The
//!   character order ([`KOCH_ORDER`]) is the one Learn CW Online (LCWO)
//!   teaches, taken from its source code: the `$kochchar` array in
//!   `inc/functions.php` of <https://github.com/dj1yfk/lcwo>, checked on
//!   Friday, October 23, 2026. Lesson 1 is K and M; each later lesson adds
//!   the next character, to lesson 40 with all 41. Other orders work the
//!   same way ([`CWA_ORDER`], [`parse_order`] for a learner's own, and the
//!   `order_*` functions): lesson 1 is an order's first two characters
//!   and its last lesson holds all of it.
//! - **Drills** ([`koch_group`], [`character_group`], [`word_group`]) draw
//!   from a small seeded generator ([`Rng`]), so a drill is the same on
//!   every platform for the same seed, and tests can name it.
//! - **Checking** ([`check`]) aligns what was typed with what was sent by
//!   edit distance, so one missed character does not count every later one
//!   wrong, and lists each miss: a character copied as another, one not
//!   copied, and one typed that was not sent. Case and spacing are not
//!   scored. The same check judges what the learner keyed in sending
//!   practice, once [`keyed_answer`] has folded prosigns to single signs.
//! - **Outcomes** ([`outcomes`]) turn a check into one right or missed
//!   mark for each place of the group sent, never for the character
//!   typed, so the caller can keep a record of misses per character.
//! - **Weighting** ([`koch_group_weighted`], [`character_group_weighted`])
//!   draws a character missed lately more often, by [`miss_weight`], up
//!   to four times as often as one never missed.
//! - **Call signs and words** ([`callsign`], [`practice_words`],
//!   [`word_group_from`]): made-up call signs from a list of prefixes,
//!   which may match an assigned one (nothing is looked up), and words
//!   taken from a document, plain letters and figures only.

/// The Koch-method character order of Learn CW Online (LCWO), from the
/// `$kochchar` array in its `inc/functions.php`
/// (<https://github.com/dj1yfk/lcwo>). `=` is the double dash (BT).
pub const KOCH_ORDER: [char; 41] = [
    'K', 'M', 'U', 'R', 'E', 'S', 'N', 'A', 'P', 'T', 'L', 'W', 'I', '.', 'J', 'Z', '=', 'F', 'O',
    'Y', ',', 'V', 'G', '5', '/', 'Q', '9', '2', 'H', '3', '8', 'B', '?', '4', '7', 'C', '1', 'D',
    '6', '0', 'X',
];

/// The last Koch lesson: every character of [`KOCH_ORDER`].
pub const KOCH_LESSONS: u8 = 40;

/// CW Academy's beginner order: letters, figures and four signs, without
/// prosigns (a learner adds those with an order of their own).
pub const CWA_ORDER: [char; 40] = [
    'A', 'E', 'N', 'T', 'S', 'I', 'O', '1', '4', 'D', 'H', 'L', 'R', '2', '5', 'C', 'U', 'M', 'W',
    '3', '6', '?', 'F', 'Y', ',', 'G', 'P', 'Q', '7', '9', '/', 'B', 'V', 'J', 'K', '0', '8', 'X',
    'Z', '.',
];

/// The lessons of an order of `len` characters: lesson 1 is the first two
/// and each later lesson adds one, so the last holds all of it. At least 1.
pub fn order_lessons(len: usize) -> u8 {
    u8::try_from(len.saturating_sub(1))
        .unwrap_or(u8::MAX)
        .max(1)
}

/// The characters of lesson `lesson` of `order`, the lesson clamped to 1
/// to [`order_lessons`]. An order of fewer than two characters gives what
/// it has.
pub fn order_characters(order: &[char], lesson: u8) -> &[char] {
    let top = order_lessons(order.len());
    let n = usize::from(lesson.clamp(1, top)) + 1;
    &order[..n.min(order.len())]
}

/// The character lesson `lesson` of `order` adds (lesson 1 gives the
/// second); `None` for an empty order.
pub fn order_new_character(order: &[char], lesson: u8) -> Option<char> {
    order_characters(order, lesson).last().copied()
}

/// The characters of Koch lesson `lesson` (1 is K and M; each later lesson
/// adds one), clamped to 1 to [`KOCH_LESSONS`].
pub fn koch_characters(lesson: u8) -> &'static [char] {
    order_characters(&KOCH_ORDER, lesson)
}

/// The character lesson `lesson` adds (K and M together for lesson 1 are
/// given as M, the second).
pub fn koch_new_character(lesson: u8) -> char {
    let chars = koch_characters(lesson);
    chars[chars.len() - 1]
}

/// An order of the learner's own, as [`parse_order`] reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnOrder {
    /// Each character with a Morse code, upper case, once, in the order
    /// written.
    pub chars: Vec<char>,
    /// How many characters were left out: no code, or a repeat. Prosigns
    /// left out are not counted here.
    pub left_out: usize,
    /// The prosigns left out, as written in upper case (`<SK>`), once
    /// each, in the order written: a practice answer cannot tell them
    /// apart, so they cannot be judged.
    pub prosigns: Vec<String>,
}

/// The letters of a prosign at the start of `after` (the text just after a
/// `<`): two or three ASCII letters, then `>`.
fn prosign_letters(after: &str) -> Option<&str> {
    let close = after.char_indices().take(4).find(|&(_, c)| c == '>')?.0;
    let letters = &after[..close];
    ((2..=3).contains(&letters.len()) && letters.chars().all(|c| c.is_ascii_alphabetic()))
        .then_some(letters)
}

/// An order of the learner's own, read from `text`: each character with a
/// Morse code, upper case, once, in the order written, and what was left
/// out. White space separates nothing and is skipped. `<AR>`, `<AS>`,
/// `<BT>` and `<KN>` (either case) count as the one character that shares
/// their code (`+`, `&`, `=`, `(`), as a keyed answer folds them
/// ([`keyed_answer`]); any other prosign in angle brackets is left out and
/// named, since an answer folds it to the same stand-in as every other
/// and so cannot be judged.
pub fn parse_order(text: &str) -> OwnOrder {
    let mut out = OwnOrder::default();
    let add = |c: Option<char>, out: &mut OwnOrder| match c {
        Some(c) if !out.chars.contains(&c) => out.chars.push(c),
        _ => out.left_out += 1,
    };
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        if c == '<'
            && let Some(letters) = prosign_letters(after)
        {
            rest = &after[letters.len() + 1..];
            match FOLDED.iter().find(|(p, _)| p.eq_ignore_ascii_case(letters)) {
                Some(&(_, sign)) => add(Some(sign), &mut out),
                None => {
                    let name = format!("<{}>", letters.to_ascii_uppercase());
                    if !out.prosigns.contains(&name) {
                        out.prosigns.push(name);
                    }
                }
            }
            continue;
        }
        rest = after;
        if c.is_whitespace() {
            continue;
        }
        let mut upper = c.to_uppercase();
        let one = match (upper.next(), upper.next()) {
            (Some(u), None) => Some(u),
            _ => None,
        };
        add(one.filter(|&u| crate::table::code(u).is_some()), &mut out);
    }
    out
}

/// True when `correct` of `total` reaches `threshold_percent`: the Koch
/// method's signal to add the next character.
pub fn passes(correct: u32, total: u32, threshold_percent: u8) -> bool {
    total > 0 && u64::from(correct) * 100 >= u64::from(total) * u64::from(threshold_percent)
}

/// `correct` of `total` in whole percent, rounded down (so 89.9 is not
/// called 90).
pub fn percent(correct: u32, total: u32) -> u32 {
    if total == 0 {
        return 0;
    }
    let p = u64::from(correct) * 100 / u64::from(total);
    u32::try_from(p).unwrap_or(100)
}

/// A small seeded random generator (SplitMix64): the same numbers for the
/// same seed on every platform. Not for anything secret.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator starting from `seed`.
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 to `n - 1` (0 when `n` is 0).
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        // usize is at most 64 bits; the remainder is below n.
        (self.next_u64() % n as u64) as usize
    }
}

/// Fewer outcomes than this weigh as this many, so one miss on first
/// meeting does not weigh like a habit.
pub const MIN_ASKED: u32 = 5;
/// The weight of a character never missed.
pub const WEIGHT_BASE: u32 = 1000;
/// What a character missed every time adds to it.
pub const WEIGHT_SPAN: u32 = 3000;

/// How heavily a character is drawn:
/// `WEIGHT_BASE + WEIGHT_SPAN * min(missed, asked) / max(asked, MIN_ASKED)`,
/// the product in 64 bits, the division rounding down. Always from
/// [`WEIGHT_BASE`] to `WEIGHT_BASE + WEIGHT_SPAN`, so no character comes up
/// more than four times as often as another by weight.
pub fn miss_weight(asked: u32, missed: u32) -> u32 {
    let missed = u64::from(missed.min(asked));
    let asked = u64::from(asked.max(MIN_ASKED));
    let extra = u64::from(WEIGHT_SPAN) * missed / asked;
    WEIGHT_BASE + u32::try_from(extra).unwrap_or(WEIGHT_SPAN)
}

/// An index drawn by weight. With every weight equal (all zero included)
/// this is `rng.below(weights.len())`, the draw of an even group, so the
/// same seed gives the same groups as before weighting; otherwise one
/// `next_u64`, taken modulo the sum (a `u64`), walked through the weights
/// in order. 0 for an empty slice, with no draw.
pub fn weighted_index(weights: &[u32], rng: &mut Rng) -> usize {
    let Some(&first) = weights.first() else {
        return 0;
    };
    if weights.iter().all(|&w| w == first) {
        return rng.below(weights.len());
    }
    let sum: u64 = weights.iter().map(|&w| u64::from(w)).sum();
    // Not all equal, so at least one weight is above zero.
    let mut r = rng.next_u64() % sum.max(1);
    for (i, &w) in weights.iter().enumerate() {
        let w = u64::from(w);
        if r < w {
            return i;
        }
        r -= w;
    }
    weights.len() - 1
}

/// A Koch group: `size` characters of lesson `lesson`. The newest
/// character comes up about one time in three (once there are three or
/// more), as trainers weight it so it is learned; LCWO weights it too, with
/// its own weights. Two characters in a row are allowed, as on the air.
pub fn koch_group(lesson: u8, size: usize, rng: &mut Rng) -> String {
    koch_group_weighted(lesson, size, &|_| WEIGHT_BASE, rng)
}

/// [`koch_group`] with each draw other than the newest's by `weight`
/// ([`miss_weight`]): the newest still comes one time in three by its own
/// draw, and every other draw is by weight among the lesson's characters,
/// the newest included.
pub fn koch_group_weighted(
    lesson: u8,
    size: usize,
    weight: &dyn Fn(char) -> u32,
    rng: &mut Rng,
) -> String {
    order_group_weighted(&KOCH_ORDER, lesson, size, weight, rng)
}

/// [`koch_group_weighted`] over the lessons of any order: the same draws,
/// so the Learn CW Online order gives the same groups for the same seed.
/// An empty order gives an empty group.
pub fn order_group_weighted(
    order: &[char],
    lesson: u8,
    size: usize,
    weight: &dyn Fn(char) -> u32,
    rng: &mut Rng,
) -> String {
    let chars = order_characters(order, lesson);
    let Some(&newest) = chars.last() else {
        return String::new();
    };
    let weights: Vec<u32> = chars.iter().map(|&c| weight(c)).collect();
    (0..size.max(1))
        .map(|_| {
            if chars.len() > 2 && rng.below(3) == 0 {
                newest
            } else {
                chars[weighted_index(&weights, rng)]
            }
        })
        .collect()
}

/// A group of `size` characters drawn evenly from every character the
/// Koch course teaches (the letters, the figures, and `. , = / ?`).
pub fn character_group(size: usize, rng: &mut Rng) -> String {
    character_group_weighted(size, &|_| WEIGHT_BASE, rng)
}

/// [`character_group`] with each draw by `weight` ([`miss_weight`]).
pub fn character_group_weighted(
    size: usize,
    weight: &dyn Fn(char) -> u32,
    rng: &mut Rng,
) -> String {
    character_group_weighted_from(&KOCH_ORDER, size, weight, rng)
}

/// [`character_group_weighted`] drawn from every character of `order`;
/// an empty order gives an empty group.
pub fn character_group_weighted_from(
    order: &[char],
    size: usize,
    weight: &dyn Fn(char) -> u32,
    rng: &mut Rng,
) -> String {
    if order.is_empty() {
        return String::new();
    }
    let weights: Vec<u32> = order.iter().map(|&c| weight(c)).collect();
    (0..size.max(1))
        .map(|_| order[weighted_index(&weights, rng)])
        .collect()
}

/// Common English words and the abbreviations heard in every contact,
/// for word drills.
pub const WORDS: &[&str] = &[
    // Common English words.
    "THE", "OF", "AND", "TO", "IN", "IS", "IT", "YOU", "THAT", "HE", "WAS", "FOR", "ON", "ARE",
    "AS", "WITH", "HIS", "THEY", "AT", "BE", "THIS", "HAVE", "FROM", "OR", "ONE", "HAD", "BY",
    "WORD", "BUT", "NOT", "WHAT", "ALL", "WERE", "WE", "WHEN", "YOUR", "CAN", "SAID", "THERE",
    "USE", "AN", "EACH", "WHICH", "SHE", "DO", "HOW", "THEIR", "IF", "WILL", "UP", "OTHER",
    "ABOUT", "OUT", "MANY", "THEN", "THEM", "THESE", "SO", "SOME", "HER", "WOULD", "MAKE", "LIKE",
    "HIM", "INTO", "TIME", "HAS", "LOOK", "TWO", "MORE", "WRITE", "GO", "SEE", "NUMBER", "NO",
    "WAY", "COULD", "PEOPLE", "MY", "THAN", "FIRST", "WATER", "BEEN", "CALL", "WHO", "NOW", "FIND",
    "LONG", "DOWN", "DAY", "DID", "GET", "COME", "MADE", "MAY", "PART", "OVER", "NEW", "SOUND",
    "TAKE", "ONLY", "LITTLE", "WORK", "KNOW", "PLACE", "YEAR", "LIVE", "BACK", "GIVE", "MOST",
    "VERY", "AFTER", "THING", "JUST", "NAME", "GOOD", "WEATHER", "RADIO",
    // Abbreviations and Q codes of a contact.
    "CQ", "DE", "K", "KN", "R", "RST", "UR", "ES", "HR", "FB", "OM", "TNX", "TU", "73", "QTH",
    "QRZ", "QSL", "QRS", "QRM", "QSB", "WX", "ANT", "RIG", "PWR", "AGN", "PSE", "GM", "GA", "GE",
    "BK", "SK", "HW", "CPY", "NR",
];

/// Random words from [`WORDS`], separated by spaces, until they hold at
/// least `letters` characters (always at least one word).
pub fn word_group(letters: usize, rng: &mut Rng) -> String {
    word_group_from(WORDS, letters, rng)
}

/// [`word_group`] over any list of words: words drawn evenly until the
/// group holds at least `letters` characters. An empty list gives an
/// empty group; it never loops.
pub fn word_group_from<S: AsRef<str>>(words: &[S], letters: usize, rng: &mut Rng) -> String {
    let mut out = String::new();
    // A list of empty words could never fill a group.
    if words.iter().all(|w| w.as_ref().is_empty()) {
        return out;
    }
    let mut count = 0;
    loop {
        let w = words[rng.below(words.len())].as_ref();
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
        count += w.chars().count();
        if count >= letters.max(1) {
            return out;
        }
    }
}

/// National prefixes for made-up call signs: prefixes, never call signs.
/// A made-up call sign may match one assigned to someone; nothing is
/// looked up either way.
pub const CALL_PREFIXES: &[&str] = &[
    "K", "W", "N", "AA", "AB", "KA", "KB", "WA", "WB", "VE", "VA", "G", "M", "DL", "DK", "F", "I",
    "EA", "PA", "ON", "OZ", "SM", "LA", "OH", "SP", "OK", "JA", "JH", "VK", "ZL", "PY", "LU", "ZS",
    "XE",
];

/// A made-up call sign of valid form: a prefix from [`CALL_PREFIXES`],
/// one figure, then one, two or three letters. The generator is called in
/// this order and no other: the prefix's index, the figure, the length
/// (0 gives one letter, 1 to 4 two, 5 to 9 three), then each letter.
pub fn callsign(rng: &mut Rng) -> String {
    let mut out = String::from(CALL_PREFIXES[rng.below(CALL_PREFIXES.len())]);
    let figure = rng.below(10);
    out.push(char::from(b'0' + u8::try_from(figure).unwrap_or(0)));
    let letters = match rng.below(10) {
        0 => 1,
        1..=4 => 2,
        _ => 3,
    };
    for _ in 0..letters {
        let n = u8::try_from(rng.below(26)).unwrap_or(0);
        out.push(char::from(b'A' + n));
    }
    out
}

/// The words of a text that practice can use, at most `max`: the text
/// split at white space; from each piece, what is not a letter or digit of
/// any script is taken off both ends; what is left is a word when it has 2
/// to 12 characters, each a letter A to Z (either case) or a digit 0 to 9.
/// So "(water)!" gives WATER, and "don't", "well-known", "café" and a web
/// address are left out whole. Put in capitals; each word once, in the
/// order met.
pub fn practice_words(text: impl Iterator<Item = char>, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut piece = String::new();
    let mut take = |piece: &mut String, out: &mut Vec<String>| {
        let trimmed = piece.trim_matches(|c: char| !c.is_alphanumeric());
        let n = trimmed.chars().count();
        if (2..=12).contains(&n) && trimmed.chars().all(|c| c.is_ascii_alphanumeric()) {
            let word = trimmed.to_ascii_uppercase();
            if seen.insert(word.clone()) {
                out.push(word);
            }
        }
        piece.clear();
    };
    for c in text {
        if out.len() >= max {
            break;
        }
        if c.is_whitespace() {
            take(&mut piece, &mut out);
        } else {
            piece.push(c);
        }
    }
    if out.len() < max {
        take(&mut piece, &mut out);
    }
    out.truncate(max);
    out
}

/// One difference between what was sent and what was typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    /// `sent` was copied as `typed`.
    Wrong {
        /// The character sent.
        sent: char,
        /// The character typed for it.
        typed: char,
    },
    /// `0` was sent and not copied.
    Missing(char),
    /// `0` was typed and not sent.
    Extra(char),
}

/// How a copy went: [`check`]'s answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// The characters sent (spaces not counted).
    pub total: u32,
    /// The characters copied right: `total` less every miss, extras
    /// included, and never below 0.
    pub correct: u32,
    /// The misses, in the order sent.
    pub misses: Vec<Miss>,
}

impl Check {
    /// True when everything was copied, with nothing extra.
    pub fn perfect(&self) -> bool {
        self.misses.is_empty()
    }
}

/// The characters of `s` that are scored: no white space, upper case.
fn scored(s: &str) -> Vec<char> {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_uppercase)
        .collect()
}

/// Checks `typed` against `sent`: the alignment with the fewest edits
/// (Levenshtein), preferring a character copied as another over one
/// missed and one extra, and every miss in order.
pub fn check(sent: &str, typed: &str) -> Check {
    let a = scored(sent);
    let b = scored(typed);
    let (n, m) = (a.len(), b.len());
    // d[i][j]: edits to turn a[..i] into b[..j].
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let sub = d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = sub.min(d[i - 1][j] + 1).min(d[i][j - 1] + 1);
        }
    }
    let mut misses = Vec::new();
    let (mut i, mut j) = (n, m);
    while i > 0 || j > 0 {
        if i > 0 && j > 0 && d[i][j] == d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]) {
            if a[i - 1] != b[j - 1] {
                misses.push(Miss::Wrong {
                    sent: a[i - 1],
                    typed: b[j - 1],
                });
            }
            i -= 1;
            j -= 1;
        } else if i > 0 && d[i][j] == d[i - 1][j] + 1 {
            misses.push(Miss::Missing(a[i - 1]));
            i -= 1;
        } else {
            misses.push(Miss::Extra(b[j - 1]));
            j -= 1;
        }
    }
    misses.reverse();
    let total = u32::try_from(n).unwrap_or(u32::MAX);
    let errors = u32::try_from(d[n][m]).unwrap_or(u32::MAX);
    Check {
        total,
        correct: total.saturating_sub(errors),
        misses,
    }
}

/// What became of each character of `sent`, as [`check`] scored it: the
/// character (as `check` writes it), how often it stood in the group, and
/// how often it was missed, in the order first met. A character is missed
/// when it is the `sent` of a [`Miss::Wrong`] or a [`Miss::Missing`]; an
/// extra, and the character typed in a `Wrong`, count for nothing.
pub fn outcomes(sent: &str, check: &Check) -> Vec<(char, u32, u32)> {
    let mut out: Vec<(char, u32, u32)> = Vec::new();
    for c in scored(sent) {
        match out.iter_mut().find(|(x, _, _)| *x == c) {
            Some(entry) => entry.1 += 1,
            None => out.push((c, 1, 0)),
        }
    }
    for m in &check.misses {
        let sent = match *m {
            Miss::Wrong { sent, .. } | Miss::Missing(sent) => sent,
            Miss::Extra(_) => continue,
        };
        if let Some(entry) = out.iter_mut().find(|(x, _, _)| *x == sent) {
            entry.2 = (entry.2 + 1).min(entry.1);
        }
    }
    out
}

/// The prosigns a practice answer folds to the sign that shares their
/// code.
const FOLDED: [(&str, char); 4] = [("AR", '+'), ("AS", '&'), ("BT", '='), ("KN", '(')];

/// A practice answer made ready for [`check`]: `<AR>` counts as `+`,
/// `<AS>` as `&`, `<BT>` as `=`, `<KN>` as `(`, in either case, and any
/// other two or three letters in angle brackets (`<SK>`, `<SOS>`) as the
/// one character `<`, which practice says as "prosign". Nothing else
/// changes.
pub fn keyed_answer(answer: &str) -> String {
    let mut out = String::with_capacity(answer.len());
    let mut rest = answer;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let name: String = after.chars().take(4).collect();
        let close = name.find('>');
        let letters = close.map(|n| &name[..n]);
        match letters {
            Some(l) if (2..=3).contains(&l.len()) && l.chars().all(|c| c.is_ascii_alphabetic()) => {
                let folded = FOLDED
                    .iter()
                    .find(|(p, _)| p.eq_ignore_ascii_case(l))
                    .map_or('<', |(_, c)| *c);
                out.push(folded);
                rest = &after[l.len() + 1..];
            }
            _ => {
                out.push('<');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code;

    #[test]
    fn the_koch_order_is_lcwos_and_every_character_has_a_code() {
        let s: String = KOCH_ORDER.iter().collect();
        assert_eq!(s, "KMURESNAPTLWI.JZ=FOY,VG5/Q92H38B?47C1D60X");
        for c in KOCH_ORDER {
            assert!(code(c).is_some(), "{c} has no code");
        }
        // Every letter and figure once.
        let mut sorted = KOCH_ORDER.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 41);
    }

    #[test]
    fn the_cw_academy_order_has_forty_characters_each_with_a_code() {
        let s: String = CWA_ORDER.iter().collect();
        assert_eq!(s, "AENTSIO14DHLR25CUMW36?FY,GPQ79/BVJK08XZ.");
        let mut sorted = CWA_ORDER.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 40);
        for c in CWA_ORDER {
            assert!(code(c).is_some(), "{c} has no code");
        }
        assert_eq!(order_lessons(CWA_ORDER.len()), 39);
        assert_eq!(order_characters(&CWA_ORDER, 3), ['A', 'E', 'N', 'T']);
        assert_eq!(order_new_character(&CWA_ORDER, 3), Some('T'));
        assert_eq!(order_characters(&CWA_ORDER, 99).len(), 40);
        assert_eq!(order_new_character(&[], 1), None);
    }

    /// The Learn CW Online order gives the same groups through the general
    /// functions as before them, for the same seed.
    #[test]
    fn the_general_draws_match_the_koch_draws() {
        let w = |_| WEIGHT_BASE;
        for lesson in [1, 5, 40] {
            assert_eq!(
                order_group_weighted(&KOCH_ORDER, lesson, 7, &w, &mut Rng::new(3)),
                koch_group(lesson, 7, &mut Rng::new(3))
            );
        }
        assert_eq!(
            character_group_weighted_from(&KOCH_ORDER, 7, &w, &mut Rng::new(3)),
            character_group(7, &mut Rng::new(3))
        );
        assert_eq!(
            character_group_weighted_from(&[], 3, &w, &mut Rng::new(3)),
            ""
        );
        // A random character group of another order draws from it only.
        let g = character_group_weighted_from(&CWA_ORDER[..3], 20, &w, &mut Rng::new(9));
        assert!(g.chars().all(|c| "AEN".contains(c)), "{g}");
        // Size 1 is one character.
        assert_eq!(koch_group(5, 1, &mut Rng::new(2)).chars().count(), 1);
    }

    /// The learner's own order, a case each (the beta 7 learning spec's
    /// ruling R25).
    #[test]
    fn an_own_order_is_read_case_by_case() {
        let read = |text: &str| {
            let o = parse_order(text);
            (o.chars, o.left_out, o.prosigns)
        };
        let none: Vec<String> = Vec::new();
        // Lower case folds to upper; white space separates nothing.
        assert_eq!(read("k m r"), (vec!['K', 'M', 'R'], 0, none.clone()));
        // A repeat and a character with no code are left out.
        assert_eq!(read("KMk#"), (vec!['K', 'M'], 2, none.clone()));
        // `<AR>` is one character, the one that shares its code; so are
        // `<AS>`, `<BT>` and `<KN>`, in either case.
        assert_eq!(
            read("K<AR>M<bt><as><Kn>"),
            (vec!['K', '+', 'M', '=', '&', '('], 0, none.clone())
        );
        // A prosign with no character of its own is left out and named,
        // once, and not counted with the characters.
        assert_eq!(
            read("KM<SK><bk><sk>#"),
            (
                vec!['K', 'M'],
                1,
                vec!["<SK>".to_owned(), "<BK>".to_owned()]
            )
        );
        // Angle brackets that hold no prosign are characters with no code.
        assert_eq!(read("KM<S>"), (vec!['K', 'M', 'S'], 2, none.clone()));
        // A character with a code outside the default order is accepted.
        assert_eq!(read("@!KM"), (vec!['@', '!', 'K', 'M'], 0, none.clone()));
        // Empty is no characters, so too few.
        assert_eq!(read(""), (vec![], 0, none.clone()));
        assert_eq!(read("  "), (vec![], 0, none));
    }

    #[test]
    fn lessons_start_with_two_characters_and_add_one_each() {
        assert_eq!(koch_characters(1), ['K', 'M']);
        assert_eq!(koch_characters(2), ['K', 'M', 'U']);
        assert_eq!(koch_new_character(2), 'U');
        assert_eq!(koch_characters(40).len(), 41);
        assert_eq!(koch_characters(0), ['K', 'M']);
        assert_eq!(koch_characters(99).len(), 41);
    }

    #[test]
    fn ninety_percent_passes_and_less_does_not() {
        assert!(passes(45, 50, 90));
        assert!(passes(9, 10, 90));
        assert!(!passes(44, 50, 90));
        assert!(!passes(0, 0, 90));
        assert!(passes(50, 50, 100));
        assert_eq!(percent(44, 50), 88);
        assert_eq!(percent(899, 1000), 89);
        assert_eq!(percent(1, 0), 0);
    }

    #[test]
    fn drills_are_the_same_for_the_same_seed() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        assert_eq!(koch_group(5, 5, &mut a), koch_group(5, 5, &mut b));
        assert_eq!(character_group(5, &mut a), character_group(5, &mut b));
        assert_eq!(word_group(5, &mut a), word_group(5, &mut b));
        // Pinned, so a change to the generator is seen.
        let pinned = (
            koch_group(1, 5, &mut Rng::new(1)),
            character_group(5, &mut Rng::new(1)),
            word_group(5, &mut Rng::new(1)),
        );
        assert_eq!(pinned, ("MMKMM".into(), "2I=UC".into(), "HE KNOW".into()));
    }

    #[test]
    fn koch_groups_use_only_the_lessons_characters() {
        let mut r = Rng::new(42);
        for lesson in [1, 2, 10, 40] {
            let chars = koch_characters(lesson);
            for _ in 0..50 {
                let g = koch_group(lesson, 5, &mut r);
                assert_eq!(g.chars().count(), 5);
                assert!(g.chars().all(|c| chars.contains(&c)), "{g} in {lesson}");
            }
        }
        // The newest character comes up often.
        let all: String = (0..200).map(|_| koch_group(10, 5, &mut r)).collect();
        let newest = all.chars().filter(|&c| c == koch_new_character(10)).count();
        assert!(newest > 200, "newest {newest} of 1000");
    }

    #[test]
    fn a_word_group_has_enough_letters() {
        let mut r = Rng::new(3);
        for _ in 0..50 {
            let g = word_group(5, &mut r);
            assert!(g.chars().filter(|c| *c != ' ').count() >= 5, "{g}");
            assert!(g.split(' ').all(|w| WORDS.contains(&w)));
        }
    }

    #[test]
    fn a_copy_is_scored_by_alignment() {
        let c = check("KMRKM", "kmrkm");
        assert_eq!((c.correct, c.total), (5, 5));
        assert!(c.perfect());
        // One wrong: the rest still right.
        let c = check("KMRKMKMRKM", "RMRKMKMRKM");
        assert_eq!((c.correct, c.total), (9, 10));
        assert_eq!(
            c.misses,
            [Miss::Wrong {
                sent: 'K',
                typed: 'R'
            }]
        );
        // One missed: the later ones are not shifted into errors.
        let c = check("KMRKM", "KRKM");
        assert_eq!((c.correct, c.total), (4, 5));
        assert_eq!(c.misses, [Miss::Missing('M')]);
        // One extra.
        let c = check("KMR", "KMER");
        assert_eq!((c.correct, c.total), (2, 3));
        assert_eq!(c.misses, [Miss::Extra('E')]);
        // Spacing is not scored; nothing typed is all missed.
        assert!(check("CQ DE", "CQDE").perfect());
        let c = check("KM", "");
        assert_eq!(c.correct, 0);
        assert_eq!(c.misses, [Miss::Missing('K'), Miss::Missing('M')]);
        // Many extras never go below zero.
        assert_eq!(check("K", "MMMMM").correct, 0);
    }

    /// With every weight equal, the weighted drills are today's draws.
    #[test]
    fn equal_weights_draw_as_before() {
        let even = |_: char| WEIGHT_BASE;
        assert_eq!(koch_group_weighted(1, 5, &even, &mut Rng::new(1)), "MMKMM");
        assert_eq!(
            character_group_weighted(5, &even, &mut Rng::new(1)),
            "2I=UC"
        );
        // Any equal weight, zero included.
        let zero = |_: char| 0;
        assert_eq!(koch_group_weighted(1, 5, &zero, &mut Rng::new(1)), "MMKMM");
        for seed in 0..50 {
            assert_eq!(
                koch_group_weighted(12, 7, &even, &mut Rng::new(seed)),
                koch_group(12, 7, &mut Rng::new(seed))
            );
        }
    }

    #[test]
    fn miss_weight_is_bounded_and_steady() {
        assert_eq!(miss_weight(0, 0), 1000);
        assert_eq!(miss_weight(1, 1), 1600);
        assert_eq!(miss_weight(3, 1), 1600);
        assert_eq!(miss_weight(3, 3), 2800);
        assert_eq!(miss_weight(4, 4), 3400);
        assert_eq!(miss_weight(5, 5), 4000);
        assert_eq!(miss_weight(7, 1), 1428);
        assert_eq!(miss_weight(20, 1), 1150);
        assert_eq!(miss_weight(20, 7), 2050);
        assert_eq!(miss_weight(20, 20), 4000);
        // Nine "missed" of three asked counts as three of three.
        assert_eq!(miss_weight(3, 9), 2800);
        // The largest inputs do not overflow.
        assert_eq!(miss_weight(u32::MAX, u32::MAX), 4000);
        assert_eq!(miss_weight(u32::MAX, 0), 1000);
        assert_eq!(miss_weight(0, u32::MAX), 1000);
    }

    #[test]
    fn a_missed_character_is_drawn_more_often_within_bounds() {
        let mut rng = Rng::new(99);
        let weights = [4000, 1000, 1000, 1000];
        let first = (0..10_000)
            .filter(|_| weighted_index(&weights, &mut rng) == 0)
            .count();
        assert!((5200..=6200).contains(&first), "{first} of 10000");
    }

    #[test]
    fn koch_weighting_keeps_the_newest_one_in_three() {
        let share = |weight: &dyn Fn(char) -> u32, c: char| {
            let mut rng = Rng::new(5);
            let s: String = (0..1800)
                .map(|_| koch_group_weighted(3, 5, weight, &mut rng))
                .collect();
            assert_eq!(s.chars().count(), 9000);
            s.chars().filter(|&x| x == c).count() * 100 / 9000
        };
        // Lesson 3 is K, M, U, R; R is the newest.
        let even = |_: char| WEIGHT_BASE;
        let newest = share(&even, 'R');
        assert!((47..=53).contains(&newest), "newest {newest} percent");
        let heavy_k = |c: char| if c == 'K' { 4000 } else { 1000 };
        let newest = share(&heavy_k, 'R');
        assert!((40..=46).contains(&newest), "newest {newest} percent");
        let k = share(&heavy_k, 'K');
        assert!((35..=41).contains(&k), "K {k} percent");
    }

    #[test]
    fn weighted_index_takes_empty_equal_and_zero_weights() {
        let mut rng = Rng::new(3);
        assert_eq!(weighted_index(&[], &mut rng), 0);
        // No draw was made.
        assert_eq!(rng.next_u64(), Rng::new(3).next_u64());
        for w in [[7, 7, 7], [0, 0, 0]] {
            let (mut a, mut b) = (Rng::new(8), Rng::new(8));
            for _ in 0..20 {
                assert_eq!(weighted_index(&w, &mut a), b.below(3));
            }
        }
        // A zero weight among others is never drawn.
        let mut rng = Rng::new(4);
        for _ in 0..500 {
            assert_ne!(weighted_index(&[1000, 0, 1000], &mut rng), 1);
        }
    }

    #[test]
    fn outcomes_count_each_place_and_never_the_typed_character() {
        // K sent three times, M twice; one K missed, one K copied as R.
        let c = check("KMKMK", "RMKM");
        let o = outcomes("KMKMK", &c);
        assert_eq!(o, [('K', 3, 2), ('M', 2, 0)]);
        // R was only typed: it gets nothing.
        assert!(o.iter().all(|(x, _, _)| *x != 'R'));
        // Extras give nothing; spaces are not characters.
        let c = check("CQ DE", "CQXDE");
        assert_eq!(
            outcomes("CQ DE", &c),
            [('C', 1, 0), ('Q', 1, 0), ('D', 1, 0), ('E', 1, 0)]
        );
        // Lower case is scored as upper case.
        let c = check("km", "");
        assert_eq!(outcomes("km", &c), [('K', 1, 1), ('M', 1, 1)]);
    }

    #[test]
    fn a_keyed_answer_is_folded() {
        assert_eq!(keyed_answer("k<AR>m<as><Bt><kn>"), "k+m&=(");
        assert_eq!(keyed_answer("<SK><sn><SOS><BK><CT>"), "<<<<<");
        // Plain text, and brackets that are not a prosign, are untouched.
        assert_eq!(keyed_answer("KM R="), "KM R=");
        assert_eq!(keyed_answer("a<b"), "a<b");
        assert_eq!(keyed_answer("<ABCD>"), "<ABCD>");
        assert_eq!(keyed_answer("<A>"), "<A>");
        assert_eq!(keyed_answer("<1B>"), "<1B>");
        assert_eq!(keyed_answer("<<SK>"), "<<");
        assert_eq!(keyed_answer("<é>x"), "<é>x");
        // S and K run together, scored against SK: four wrong became one.
        let c = check("SK", &keyed_answer("<SK>"));
        assert_eq!(c.total, 2);
    }

    #[test]
    fn a_callsign_is_a_prefix_a_figure_and_letters() {
        let mut rng = Rng::new(17);
        for _ in 0..1000 {
            let call = callsign(&mut rng);
            let prefix = CALL_PREFIXES
                .iter()
                .filter(|p| call.starts_with(**p))
                .max_by_key(|p| p.len())
                .unwrap_or_else(|| panic!("no prefix in a made-up call sign"));
            let rest: Vec<char> = call[prefix.len()..].chars().collect();
            assert!(rest[0].is_ascii_digit());
            let letters = &rest[1..];
            assert!((1..=3).contains(&letters.len()));
            assert!(letters.iter().all(char::is_ascii_uppercase));
        }
    }

    /// The draws of the ruling, in order, made here on a second generator
    /// from the same seed. The test holds no call sign.
    #[test]
    fn a_callsign_makes_the_draws_of_the_ruling_in_order() {
        for seed in [0, 1, 2, 42, 1234, u64::MAX] {
            let mut r = Rng::new(seed);
            let mut want = String::from(CALL_PREFIXES[r.below(CALL_PREFIXES.len())]);
            want.push_str(&r.below(10).to_string());
            let n = match r.below(10) {
                0 => 1,
                1..=4 => 2,
                _ => 3,
            };
            for _ in 0..n {
                want.push(char::from(b'A' + r.below(26) as u8));
            }
            let mut g = Rng::new(seed);
            assert_eq!(callsign(&mut g), want, "seed {seed}");
            // And it took exactly those draws.
            assert_eq!(g.next_u64(), r.next_u64());
        }
    }

    #[test]
    fn practice_words_are_plain_and_met_once() {
        let text = "Don't well-known (water)! 2024 café über Ångström \
                    https://example.org/x water A";
        assert_eq!(practice_words(text.chars(), 100), ["WATER", "2024"]);
        // Never cut to their plain part.
        let all = practice_words(text.chars(), 100);
        assert!(!all.iter().any(|w| w == "CAF" || w == "BER" || w == "NGSTR"));
        // Lengths 2 to 12 only.
        assert_eq!(
            practice_words("ab abcdefghijkl abcdefghijklm".chars(), 10),
            ["AB", "ABCDEFGHIJKL"]
        );
        // The most kept.
        assert_eq!(
            practice_words("one two three four".chars(), 2),
            ["ONE", "TWO"]
        );
    }

    #[test]
    fn a_word_group_from_an_empty_list_is_empty() {
        let none: [&str; 0] = [];
        assert_eq!(word_group_from(&none, 5, &mut Rng::new(1)), "");
        assert_eq!(word_group_from(&[""], 5, &mut Rng::new(1)), "");
        // Over a list, the same draws as the word drill.
        assert_eq!(
            word_group_from(WORDS, 5, &mut Rng::new(1)),
            word_group(5, &mut Rng::new(1))
        );
    }
}
