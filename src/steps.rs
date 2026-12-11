//! The steps of `unmask`, in order. Each one is a single pass over the text.

use unicode_normalization::UnicodeNormalization;

use crate::chars::{
    is_alnum, is_alpha, is_decimal, is_emoji, is_enclosing, is_ignorable, is_joiner_script,
    is_letter_like, is_mark, is_nonspacing_or_enclosing, is_space, latin_letter, letter_in_script,
    lookalike_index, script, script_of,
};
use crate::tables::{LOOKALIKE, SCRIPT_COMMON, SCRIPT_LATIN, SCRIPT_UNKNOWN};
use crate::Trick;

/// The tricks found so far, as a small bit set.
#[derive(Clone, Copy, Default)]
pub(crate) struct Found(u8);

impl Found {
    fn add(&mut self, trick: Trick) {
        self.0 |= 1 << trick as u8;
    }

    pub(crate) fn has(self, trick: Trick) -> bool {
        self.0 & (1 << trick as u8) != 0
    }
}

// --- step 1: invisible characters -------------------------------------------

pub(crate) const ZWNJ: char = '\u{200C}';
pub(crate) const ZWJ: char = '\u{200D}';
/// Renders as blank space without being whitespace.
pub(crate) const BRAILLE_BLANK: char = '\u{2800}';

/// A ZWNJ/ZWJ that ordinary writing or an emoji sequence puts there. `prev` is
/// the character before it, skipping combining marks and ignorables.
pub(crate) fn legitimate_joiner(joiner: char, prev: Option<char>, next: Option<char>) -> bool {
    let Some(prev) = prev else {
        return false;
    };
    if joiner == ZWJ && is_emoji(prev) && next.is_some_and(is_emoji) {
        return true;
    }
    if is_joiner_script(script(prev)) {
        return !next.is_some_and(|n| is_alpha(n) && !is_joiner_script(script(n)));
    }
    false
}

fn strip_invisible(text: &str) -> (Vec<char>, bool) {
    let mut out = Vec::with_capacity(text.len());
    let mut tricked = false;
    let mut base = None; // last character that is neither a mark nor ignorable
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == BRAILLE_BLANK {
            out.push(' ');
            base = Some(c);
        } else if is_ignorable(c) {
            if (c == ZWNJ || c == ZWJ) && legitimate_joiner(c, base, chars.peek().copied()) {
                continue;
            }
            // Variation selectors only pick an emoji or text form.
            let selector =
                ('\u{FE00}'..='\u{FE0F}').contains(&c) || ('\u{E0100}'..='\u{E01EF}').contains(&c);
            if !selector {
                tricked = true;
            }
        } else {
            out.push(c);
            if !is_mark(c) {
                base = Some(c);
            }
        }
    }
    (out, tricked)
}

// --- step 2: styled letters ---------------------------------------------------

/// Enclosed letters that NFKC leaves alone or turns into "(a)".
const ENCLOSED: [(u32, u32, u8); 4] = [
    (0x249C, 0x24B5, b'a'),   // parenthesized small a-z: NFKC gives "(a)"
    (0x1F110, 0x1F129, b'A'), // parenthesized capital A-Z
    (0x1F150, 0x1F169, b'A'), // negative circled A-Z
    (0x1F170, 0x1F189, b'A'), // negative squared A-Z
];
/// Regional indicator symbols A-Z, used for flags.
pub(crate) const REGIONAL: (u32, u32) = (0x1F1E6, 0x1F1FF);

pub(crate) fn enclosed(c: char) -> Option<char> {
    let cp = c as u32;
    ENCLOSED
        .iter()
        .find(|&&(lo, hi, _)| (lo..=hi).contains(&cp))
        .map(|&(lo, _, first)| char::from(first + (cp - lo) as u8))
}

pub(crate) fn is_regional(c: char) -> bool {
    (REGIONAL.0..=REGIONAL.1).contains(&(c as u32))
}

/// Fullwidth, mathematical, circled, squared and other styled letters -> plain.
fn plain_letters(text: &[char]) -> (String, bool) {
    let mut tricked = false;
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let c = text[i];
        i += 1;
        if c.is_ascii() {
            out.push(c);
            continue;
        }
        if is_regional(c) {
            // Three or more in a row spell a word; one or two are a flag.
            let start = i - 1;
            while i < text.len() && is_regional(text[i]) {
                i += 1;
            }
            let run = &text[start..i];
            if run.len() >= 3 {
                tricked = true;
                out.extend(
                    run.iter()
                        .map(|&r| char::from(b'A' + (r as u32 - REGIONAL.0) as u8)),
                );
            } else {
                out.extend(run);
            }
            continue;
        }
        if let Some(plain) = enclosed(c) {
            tricked = true;
            out.push(plain);
            continue;
        }
        // Spanish and Portuguese ordinals (1ª, 2º) are not styled letters.
        if c == 'ª' || c == 'º' {
            out.push(c);
            continue;
        }
        let before = out.len();
        out.extend(core::iter::once(c).nfkc());
        let mut plain = out[before..].chars();
        if let (Some(p), None) = (plain.next(), plain.next()) {
            if p != c && (p.is_ascii_alphabetic() || (p.is_ascii_digit() && is_decimal(c))) {
                tricked = true;
            }
        }
    }
    (out.nfkc().collect(), tricked)
}

/// Lower-case, with the Greek final sigma written the same way everywhere.
fn lower(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        // Character by character is the same as lower-casing the whole string
        // once the final sigma, the one context-dependent letter, is folded.
        out.extend(c.to_lowercase().map(|l| if l == 'ς' { 'σ' } else { l }));
    }
    out
}

/// Small capitals and IPA letters that pass for plain Latin ones: "ᴀ", "ɑ".
fn latin_lookalikes(text: &str) -> (String, bool) {
    let mut tricked = false;
    let out = text
        .chars()
        .map(|c| {
            if c as u32 >= 0x250 && script(c) == SCRIPT_LATIN {
                if let Some(plain) = latin_letter(c) {
                    tricked = true;
                    return plain;
                }
            }
            c
        })
        .collect();
    (out, tricked)
}

/// Drop marks on Latin letters ("frée", "z̶a̶l̶g̶o̶"); keep them in other scripts.
///
/// Reports a trick when a letter carries an overlay (strike-through) or a stack
/// of three or more marks, which no ordinary spelling uses. Returns `None` for
/// the text when the caller does not need it.
fn strip_accents(text: &str, want_text: bool) -> (Option<String>, bool) {
    let mut out = String::with_capacity(if want_text { text.len() } else { 0 });
    let mut base = None;
    let mut stack = 0usize;
    let mut tricked = false;
    for c in text.nfd() {
        if is_nonspacing_or_enclosing(c) {
            stack += 1;
            if ('\u{334}'..='\u{338}').contains(&c) || stack >= 3 {
                tricked = true;
            }
            if is_enclosing(c)
                || matches!(
                    script_of(base),
                    SCRIPT_LATIN | SCRIPT_COMMON | SCRIPT_UNKNOWN
                )
            {
                continue;
            }
        } else {
            base = Some(c);
            stack = 0;
        }
        if want_text {
            out.push(c);
        }
    }
    (want_text.then(|| out.nfc().collect()), tricked)
}

// --- step 3: spaced-out letters -----------------------------------------------

pub(crate) fn is_separator(c: char) -> bool {
    matches!(
        c,
        ' ' | '.' | '-' | '_' | '*' | '·' | '•' | '|' | '/' | '\\' | '~' | '+'
    )
}

/// Join letters spelled out with the same separator: "f r e e", "f.r.e.e".
///
/// A run is three or more single characters, each a letter or a number, with
/// the same one to three separator characters between them, and at least two
/// of them letters.
fn join_spaced(text: &[char]) -> (Vec<char>, bool) {
    let mut out = Vec::with_capacity(text.len());
    let mut tricked = false;
    let mut i = 0;
    while i < text.len() {
        let Some((end, step)) = spaced_run(text, i) else {
            out.push(text[i]);
            i += 1;
            continue;
        };
        let letters = || text[i..end].iter().step_by(step);
        if letters().filter(|&&c| is_alpha(c)).count() >= 2 {
            out.extend(letters());
            tricked = true;
        } else {
            out.extend(&text[i..end]);
        }
        i = end;
    }
    (out, tricked)
}

/// The spaced-out run that starts at `i`, if one does: where it ends and the
/// distance from one of its letters to the next.
pub(crate) fn spaced_run(text: &[char], i: usize) -> Option<(usize, usize)> {
    let alnum_at = |k: usize| text.get(k).is_some_and(|&c| is_alnum(c));
    if !alnum_at(i) || (i > 0 && alnum_at(i - 1)) {
        return None;
    }
    // The separator is the whole run of separator characters after the first
    // letter: one to three of them, then a letter.
    let sep_len = text[i + 1..]
        .iter()
        .take(4)
        .take_while(|&&c| is_separator(c))
        .count();
    if !(1..=3).contains(&sep_len) || !alnum_at(i + 1 + sep_len) {
        return None;
    }
    let sep = &text[i + 1..i + 1 + sep_len];
    let step = sep_len + 1;
    let mut end = i + 1 + step; // after the second letter
    let mut repeats = 0usize; // more (separator, letter) pairs after it
    while text[end..].starts_with(sep) && alnum_at(end + sep_len) {
        end += step;
        repeats += 1;
    }
    // The run must end at a word boundary. If it does not, the last letter
    // starts a longer word: give it back.
    if alnum_at(end) {
        repeats = repeats.checked_sub(1)?;
        end -= step;
    }
    (repeats >= 1).then_some((end, step))
}

// --- step 4: mixed alphabets inside one word ----------------------------------

/// Fold the odd letters of a word that mixes look-alike alphabets into its main one.
pub(crate) fn fold_word(word: &[char], out: &mut Vec<char>) -> bool {
    let mut counts = [0usize; LOOKALIKE.len()];
    let alphabet = |c: char| lookalike_index(script(c)).filter(|_| is_alpha(c));
    for &c in word {
        if let Some(k) = alphabet(c) {
            counts[k] += 1;
        }
    }
    if counts.iter().filter(|&&n| n > 0).count() < 2 {
        out.extend(word);
        return false;
    }
    // The most used alphabet; the earlier one in the list wins a tie.
    let mut target = 0;
    for k in 1..counts.len() {
        if counts[k] > counts[target] {
            target = k;
        }
    }
    let mut changed = false;
    for &c in word {
        let folded = match alphabet(c) {
            Some(k) if k != target => {
                if LOOKALIKE[target] == SCRIPT_LATIN {
                    latin_letter(c)
                } else {
                    letter_in_script(c, LOOKALIKE[target])
                }
            }
            _ => None,
        };
        changed |= folded.is_some_and(|f| f != c);
        out.push(folded.unwrap_or(c));
    }
    changed
}

fn fold_mixed(text: &[char]) -> (Vec<char>, bool) {
    let mut out = Vec::with_capacity(text.len());
    let mut tricked = false;
    let mut i = 0;
    while i < text.len() {
        if !is_alnum(text[i]) {
            out.push(text[i]);
            i += 1;
            continue;
        }
        let start = i;
        while i < text.len() && is_alnum(text[i]) {
            i += 1;
        }
        tricked |= fold_word(&text[start..i], &mut out);
    }
    (out, tricked)
}

// --- step 5: leetspeak ---------------------------------------------------------

pub(crate) fn leet_letter(c: char) -> Option<char> {
    Some(match c {
        '0' => 'o',
        '1' => 'i',
        '3' => 'e',
        '4' => 'a',
        '5' => 's',
        '7' => 't',
        '8' => 'b',
        '9' => 'g',
        '@' => 'a',
        '$' => 's',
        '!' => 'i',
        '|' => 'l',
        '€' => 'e',
        _ => return None,
    })
}

/// Punctuation too, so only read as a letter inside a word.
pub(crate) fn is_leet_symbol(c: char) -> bool {
    matches!(c, '@' | '$' | '!' | '|')
}

pub(crate) fn is_leet_token_char(c: char) -> bool {
    is_alnum(c) || is_leet_symbol(c) || c == '€'
}

/// Read digits and symbols inside words as letters: "fr33" -> "free".
pub(crate) fn unleet(text: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if !is_leet_token_char(text[i]) {
            out.push(text[i]);
            i += 1;
            continue;
        }
        let start = i;
        while i < text.len() && is_leet_token_char(text[i]) {
            i += 1;
        }
        let token = &text[start..i];
        if !token.iter().any(|&c| is_alpha(c)) {
            out.extend(token);
            continue;
        }
        let last = token.len() - 1;
        out.extend(token.iter().enumerate().map(|(k, &c)| {
            if is_leet_symbol(c) && (k == 0 || k == last) {
                c
            } else {
                leet_letter(c).unwrap_or(c)
            }
        }));
    }
    out
}

/// Digits or symbols standing in for letters between two letters: "fr33dom".
pub(crate) fn has_leet_inside(text: &[char]) -> bool {
    let stand_in = |c: char| {
        matches!(
            c,
            '0' | '1' | '3' | '4' | '5' | '7' | '8' | '9' | '@' | '$' | '!' | '|' | '€'
        )
    };
    let mut i = 0;
    while i < text.len() {
        if !is_letter_like(text[i]) {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < text.len() && stand_in(text[j]) {
            j += 1;
        }
        if j > i + 1 && j < text.len() && is_letter_like(text[j]) {
            return true;
        }
        i = j;
    }
    false
}

// --- the pipeline ---------------------------------------------------------------

/// Every step but leetspeak and whitespace; also says which tricks it undid.
pub(crate) fn steps(text: &str, accents: bool, lower_case: bool) -> (Vec<char>, Found) {
    let mut found = Found::default();
    let (visible, tricked) = strip_invisible(text);
    if tricked {
        found.add(Trick::Invisible);
    }
    let (mut text, tricked) = plain_letters(&visible);
    if tricked {
        found.add(Trick::Styled);
    }
    if lower_case {
        text = lower(&text);
    }
    let (mut text, tricked) = latin_lookalikes(&text);
    if tricked {
        found.add(Trick::Styled);
    }
    let (stripped, tricked) = strip_accents(&text, accents);
    if tricked {
        found.add(Trick::Styled);
    }
    if let Some(stripped) = stripped {
        text = stripped;
    }
    let text: Vec<char> = text.chars().collect();
    let (mut text, tricked) = join_spaced(&text);
    if tricked {
        found.add(Trick::Spaced);
    }
    if lower_case {
        let (folded, tricked) = fold_mixed(&text);
        text = folded;
        if tricked {
            found.add(Trick::MixedScript);
        }
    }
    (text, found)
}

/// Runs of whitespace become one space; none at either end.
pub(crate) fn collapse_spaces(text: &[char]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending = false;
    for &c in text {
        if is_space(c) {
            pending = true;
        } else {
            if pending && !out.is_empty() {
                out.push(' ');
            }
            pending = false;
            out.push(c);
        }
    }
    out
}
