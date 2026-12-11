//! Character lookups over the bundled tables.

use crate::tables::{
    BY_PROTO, CATEGORIES, IGNORABLE, JOINER_SCRIPTS, LATIN_LETTER, LOOKALIKE, PROTOS, SCRIPTS,
    SCRIPT_UNKNOWN, SPACES,
};

const LETTER: u8 = 1;
const MN: u8 = 2;
const MC: u8 = 3;
const ME: u8 = 4;
const ND: u8 = 5;
const OTHER_NUMBER: u8 = 6;
const SO: u8 = 7;

fn in_ranges<const N: usize>(table: &[(u32, u32, u8); N], c: char) -> Option<u8> {
    let cp = c as u32;
    let i = table.partition_point(|&(lo, _, _)| lo <= cp);
    let (_, hi, v) = *table.get(i.checked_sub(1)?)?;
    (cp <= hi).then_some(v)
}

fn category(c: char) -> u8 {
    in_ranges(&CATEGORIES, c).unwrap_or(0)
}

/// Script of `c` as an index into the script names of the data file.
pub(crate) fn script(c: char) -> u8 {
    in_ranges(&SCRIPTS, c).unwrap_or(SCRIPT_UNKNOWN)
}

/// Script of an optional base letter; no letter yet is "Unknown".
pub(crate) fn script_of(c: Option<char>) -> u8 {
    c.map_or(SCRIPT_UNKNOWN, script)
}

/// Index of `script` in the look-alike alphabets, if it is one of them.
pub(crate) fn lookalike_index(script: u8) -> Option<usize> {
    LOOKALIKE.iter().position(|&s| s == script)
}

pub(crate) fn is_joiner_script(script: u8) -> bool {
    JOINER_SCRIPTS.binary_search(&script).is_ok()
}

/// Default-ignorable code point: renders as nothing.
pub(crate) fn is_ignorable(c: char) -> bool {
    let cp = c as u32;
    let i = IGNORABLE.partition_point(|&(lo, _)| lo <= cp);
    i > 0 && cp <= IGNORABLE[i - 1].1
}

/// A letter (general category L*): Python's `str.isalpha`.
pub(crate) fn is_alpha(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphabetic();
    }
    category(c) == LETTER
}

/// A letter or a number (L* or N*): Python's `[^\W_]`.
pub(crate) fn is_alnum(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric();
    }
    matches!(category(c), LETTER | ND | OTHER_NUMBER)
}

/// A letter or a number that is not a decimal digit: Python's `[^\W\d_]`.
pub(crate) fn is_letter_like(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphabetic();
    }
    matches!(category(c), LETTER | OTHER_NUMBER)
}

/// A decimal digit (Nd).
pub(crate) fn is_decimal(c: char) -> bool {
    category(c) == ND
}

/// A combining mark (Mn, Mc or Me).
pub(crate) fn is_mark(c: char) -> bool {
    matches!(category(c), MN | MC | ME)
}

/// A nonspacing or enclosing mark (Mn or Me).
pub(crate) fn is_nonspacing_or_enclosing(c: char) -> bool {
    matches!(category(c), MN | ME)
}

/// An enclosing mark (Me).
pub(crate) fn is_enclosing(c: char) -> bool {
    category(c) == ME
}

/// A symbol that can be part of an emoji sequence (So, or a skin tone).
pub(crate) fn is_emoji(c: char) -> bool {
    category(c) == SO || ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)
}

/// Whitespace as Python's `str.isspace` and `\s` see it.
pub(crate) fn is_space(c: char) -> bool {
    SPACES.binary_search(&(c as u32)).is_ok()
}

fn lookup(table: &[(char, char)], c: char) -> Option<char> {
    table
        .binary_search_by_key(&c, |&(src, _)| src)
        .ok()
        .map(|i| table[i].1)
}

/// The plain Latin letter a lower-case look-alike letter reads as.
pub(crate) fn latin_letter(c: char) -> Option<char> {
    lookup(&LATIN_LETTER, c)
}

/// The lower-case letter of `target` that is drawn like `c`.
pub(crate) fn letter_in_script(c: char, target: u8) -> Option<char> {
    let proto = lookup(&PROTOS, c).unwrap_or(c);
    let mut lowered = proto.to_lowercase();
    let proto = match (lowered.next(), lowered.next()) {
        (Some(one), None) => one,
        _ => return None,
    };
    BY_PROTO
        .binary_search_by_key(&(proto, target), |&(p, s, _)| (p, s))
        .ok()
        .map(|i| BY_PROTO[i].2)
}
