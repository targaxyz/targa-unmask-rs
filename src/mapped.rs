//! The steps of `unmask` once more, remembering where each character came from.
//!
//! `steps.rs` is the fast path behind `unmask` with the original options. This
//! module walks the same steps over cells (a character, the bytes of the
//! original it stands for, and what was done to it), which is what
//! `unmask_mapped` and `findings` need. It also holds the wider rules behind
//! the newer options. With the original options both paths give the same
//! text; the tests and the fuzz target compare them.

use unicode_normalization::char::{
    canonical_combining_class, compose, decompose_canonical, decompose_compatible,
};
use unicode_normalization::UnicodeNormalization;

use crate::chars::{
    is_alnum, is_alpha, is_decimal, is_enclosing, is_ignorable, is_mark,
    is_nonspacing_or_enclosing, is_space, latin_letter, script, script_of,
};
use crate::steps::{
    enclosed, fold_word, is_leet_symbol, is_leet_token_char, is_regional, is_separator,
    leet_letter, legitimate_joiner, spaced_run, unleet, BRAILLE_BLANK, REGIONAL, ZWJ, ZWNJ,
};
use crate::tables::{SCRIPT_COMMON, SCRIPT_LATIN, SCRIPT_UNKNOWN};
use crate::Options;

// --- what was done to a character ---------------------------------------------

/// Fullwidth form.
pub(crate) const WIDE: u16 = 1;
/// Mathematical, superscript or other letter-like form.
pub(crate) const FONT: u16 = 1 << 1;
/// Circled, squared, parenthesized, regional-indicator or emoji letter.
pub(crate) const ENCLOSED: u16 = 1 << 2;
/// Latin small capital.
pub(crate) const SMALL_CAP: u16 = 1 << 3;
/// Phonetic or other Latin-script letter that passes for a plain one.
pub(crate) const ODD_LATIN: u16 = 1 << 4;
/// Carried a strike-through or other overlay mark.
pub(crate) const OVERLAY: u16 = 1 << 5;
/// Carried a stack of three or more marks.
pub(crate) const STACK: u16 = 1 << 6;
/// One letter of a word that was spelled out letter by letter.
pub(crate) const SPACED: u16 = 1 << 7;
/// Folded from another alphabet into the word's main one.
pub(crate) const MIXED: u16 = 1 << 8;
/// A digit or symbol read as a letter.
pub(crate) const LEET: u16 = 1 << 9;
/// ... in a word with three or more such places that still reads like a word.
pub(crate) const LEET_STRONG: u16 = 1 << 10;
/// Decoded from an invisible tag character.
pub(crate) const TAG: u16 = 1 << 11;
/// Was an upper-case letter.
pub(crate) const UPPER: u16 = 1 << 12;

/// Every flag that reports a styled letter.
pub(crate) const STYLED: u16 = WIDE | FONT | ENCLOSED | SMALL_CAP | ODD_LATIN | OVERLAY | STACK;
/// Every flag that reports a trick inside a word.
pub(crate) const TRICKS: u16 = STYLED | SPACED | MIXED | LEET;

/// One character of the text being unmasked.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cell {
    pub(crate) c: char,
    /// The bytes of the original text it stands for: `start..end`.
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) flags: u16,
}

impl Cell {
    fn with(self, c: char) -> Self {
        Cell { c, ..self }
    }

    fn flagged(self, flags: u16) -> Self {
        Cell {
            flags: self.flags | flags,
            ..self
        }
    }

    /// A character that was added before this one: it stands for no bytes.
    fn before(self) -> Self {
        Cell {
            end: self.start,
            ..self
        }
    }

    /// A character that was added after this one.
    fn after(self) -> Self {
        Cell {
            start: self.end,
            ..self
        }
    }

    /// Take over the bytes and the flags of `other`: the two became one.
    fn absorb(&mut self, other: &Cell) {
        self.cover(other);
        self.flags |= other.flags;
    }

    /// Take over the bytes of `other`, which was dropped.
    fn cover(&mut self, other: &Cell) {
        self.start = self.start.min(other.start);
        self.end = self.end.max(other.end);
    }
}

/// An invisible character that was taken out and is not ordinary writing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Removed {
    /// Its first byte in the original text.
    pub(crate) at: usize,
    pub(crate) c: char,
}

/// The unmasked text as cells, and the invisible characters taken out of it.
pub(crate) struct Trace {
    pub(crate) cells: Vec<Cell>,
    /// In the order of the original text.
    pub(crate) removed: Vec<Removed>,
}

fn chars_of(cells: &[Cell]) -> Vec<char> {
    cells.iter().map(|cell| cell.c).collect()
}

// --- step 1: invisible characters -------------------------------------------

/// Tag characters: invisible copies of ASCII (U+E0020 to U+E007E) and the
/// cancel tag (U+E007F) that ends an emoji tag sequence.
pub(crate) fn is_tag(c: char) -> bool {
    ('\u{E0020}'..='\u{E007F}').contains(&c)
}

const CANCEL_TAG: char = '\u{E007F}';
const BLACK_FLAG: char = '\u{1F3F4}';

/// The ASCII character a tag character is a copy of.
fn tag_ascii(c: char) -> Option<char> {
    if is_tag(c) && c != CANCEL_TAG {
        char::from_u32(c as u32 - 0xE0000)
    } else {
        None
    }
}

/// The tags of a subdivision flag such as England's: three to six letters or
/// digits after a black flag, then the cancel tag.
fn is_flag_tags(before: Option<char>, run: &[(usize, char)]) -> bool {
    let Some((&(_, last), spec)) = run.split_last() else {
        return false;
    };
    before == Some(BLACK_FLAG)
        && last == CANCEL_TAG
        && (3..=6).contains(&spec.len())
        && spec.iter().all(|&(_, c)| {
            tag_ascii(c).is_some_and(|a| a.is_ascii_lowercase() || a.is_ascii_digit())
        })
}

fn strip_invisible(text: &str, tags: bool) -> (Vec<Cell>, Vec<Removed>) {
    let mut out = Vec::with_capacity(text.len());
    let mut removed = Vec::new();
    let mut base = None; // last character that is neither a mark nor ignorable
    let mut before = None; // the character just before, whatever it is
    let mut run = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let cell = Cell {
            c,
            start: at,
            end: at + c.len_utf8(),
            flags: 0,
        };
        if c == BRAILLE_BLANK {
            out.push(cell.with(' '));
            base = Some(c);
        } else if is_tag(c) {
            run.clear();
            run.push((at, c));
            while let Some(&(next_at, next)) = chars.peek() {
                if !is_tag(next) {
                    break;
                }
                run.push((next_at, next));
                chars.next();
            }
            let last = run.last().map_or(c, |&(_, last)| last);
            if is_flag_tags(before, &run) {
                // Part of the flag: nothing to report.
            } else if tags && run.iter().any(|&(_, c)| tag_ascii(c).is_some()) {
                // The hidden text is a text of its own: keep it apart from
                // the words around it.
                let cell_at = |&(at, c): &(usize, char)| Cell {
                    c,
                    start: at,
                    end: at + c.len_utf8(),
                    flags: 0,
                };
                out.push(cell_at(&run[0]).with(' ').before());
                for tag in &run {
                    if let Some(ascii) = tag_ascii(tag.1) {
                        out.push(cell_at(tag).with(ascii).flagged(TAG));
                    }
                }
                out.push(cell_at(&run[run.len() - 1]).with(' ').after());
                base = Some(' ');
            } else {
                removed.extend(run.iter().map(|&(at, c)| Removed { at, c }));
            }
            before = Some(last);
            continue;
        } else if is_ignorable(c) {
            let legitimate = (c == ZWNJ || c == ZWJ)
                && legitimate_joiner(c, base, chars.peek().map(|&(_, next)| next));
            // Variation selectors only pick an emoji or text form.
            let selector =
                ('\u{FE00}'..='\u{FE0F}').contains(&c) || ('\u{E0100}'..='\u{E01EF}').contains(&c);
            if !legitimate && !selector {
                removed.push(Removed { at, c });
            }
        } else {
            out.push(cell);
            if !is_mark(c) {
                base = Some(c);
            }
        }
        before = Some(c);
    }
    (out, removed)
}

// --- step 2: styled letters ---------------------------------------------------

/// Region codes that have a flag, as one bit per second letter for each
/// first letter: the ISO 3166-1 codes and the few extra ones emoji use.
const FLAGS: [u32; 26] = [
    0x2DF597C, 0x36F7BFB, 0x3F2FDED, 0x2005650, 0x01E00D5, 0x0025700, 0x15FB9FB, 0x01A3400,
    0x00F781C, 0x000D010, 0x342B1D0, 0x13E0507, 0x3FFFCFD, 0x212C975, 0x0001000, 0x14E3CF1,
    0x0000001, 0x0544010, 0x3AE7FDF, 0x26A7EED, 0x3043041, 0x0102155, 0x0040020, 0x0000400,
    0x0080010, 0x0401001,
];

fn regional_index(c: char) -> usize {
    (c as u32).saturating_sub(REGIONAL.0).min(25) as usize
}

/// Whether a run of regional indicators shows as flags only: pairs that are
/// all region codes.
fn shows_as_flags(run: &[Cell]) -> bool {
    run.len() % 2 == 0
        && run
            .chunks(2)
            .all(|pair| FLAGS[regional_index(pair[0].c)] & (1 << regional_index(pair[1].c)) != 0)
}

/// Emoji that are a word in a square: 🆓 is "FREE".
fn squared_word(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{1F18E}' => "AB",
        '\u{1F191}' => "CL",
        '\u{1F192}' => "COOL",
        '\u{1F193}' => "FREE",
        '\u{1F194}' => "ID",
        '\u{1F195}' => "NEW",
        '\u{1F196}' => "NG",
        '\u{1F197}' => "OK",
        '\u{1F198}' => "SOS",
        '\u{1F199}' => "UP",
        '\u{1F19A}' => "VS",
        _ => return None,
    })
}

/// Digits in a circle that have no plain form in Unicode's own data.
const DINGBAT_DIGITS: [(u32, u32, u32); 6] = [
    (0x24EB, 0x24F4, 11),  // negative circled 11-20
    (0x24F5, 0x24FE, 1),   // double circled 1-10
    (0x2776, 0x277F, 1),   // negative circled 1-10
    (0x2780, 0x2789, 1),   // sans-serif circled 1-10
    (0x278A, 0x2793, 1),   // negative sans-serif circled 1-10
    (0x1F10B, 0x1F10C, 0), // sans-serif circled 0, negative: both zero
];

fn dingbat_number(c: char) -> Option<u32> {
    let cp = c as u32;
    if cp == 0x24FF {
        return Some(0); // negative circled 0
    }
    if cp == 0x1F51F {
        return Some(10); // keycap 10
    }
    DINGBAT_DIGITS
        .iter()
        .find(|&&(lo, hi, _)| (lo..=hi).contains(&cp))
        .map(|&(lo, _, first)| if first == 0 { 0 } else { first + cp - lo })
}

/// Symbols that stand in for a letter in the middle of a word: "s❌x".
fn symbol_letter(c: char) -> Option<char> {
    Some(match c {
        '\u{2B55}' => 'o',                           // heavy large circle
        '\u{274C}' | '\u{2715}' | '\u{2716}' => 'x', // cross marks
        '\u{1F4B2}' => 's',                          // heavy dollar sign
        '©' => 'c',
        '®' => 'r',
        _ => return None,
    })
}

/// Fullwidth, mathematical, circled, squared and other styled letters -> plain.
fn plain_letters(text: &[Cell], emoji_letters: bool) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let cell = text[i];
        let c = cell.c;
        i += 1;
        if c.is_ascii() {
            out.push(cell);
            continue;
        }
        if is_regional(c) {
            let start = i - 1;
            while i < text.len() && is_regional(text[i].c) {
                i += 1;
            }
            let run = &text[start..i];
            let flags = shows_as_flags(run);
            // Without the option: three or more in a row spell a word, one or
            // two are a flag. With it: whatever does not show as flags is
            // letters.
            let spelled = if emoji_letters {
                !flags
            } else {
                run.len() >= 3
            };
            if spelled {
                let mark = if flags { 0 } else { ENCLOSED };
                out.extend(run.iter().map(|r| {
                    r.with(char::from(b'A' + regional_index(r.c) as u8))
                        .flagged(mark)
                }));
            } else {
                out.extend_from_slice(run);
            }
            continue;
        }
        if let Some(plain) = enclosed(c) {
            out.push(cell.with(plain).flagged(ENCLOSED));
            continue;
        }
        if emoji_letters {
            if let Some(word) = squared_word(c) {
                // A word of its own, whatever it is glued to.
                out.push(cell.with(' ').before());
                out.extend(word.chars().map(|l| cell.with(l).flagged(ENCLOSED)));
                out.push(cell.with(' ').after());
                continue;
            }
            if let Some(number) = dingbat_number(c) {
                if number >= 10 {
                    out.push(cell.with(char::from(b'0' + (number / 10) as u8)));
                }
                out.push(cell.with(char::from(b'0' + (number % 10) as u8)));
                continue;
            }
            if let Some(letter) = symbol_letter(c) {
                let letter_at = |k: Option<usize>| {
                    k.and_then(|k| text.get(k))
                        .is_some_and(|near| is_alpha(near.c))
                };
                if letter_at(i.checked_sub(2)) && letter_at(Some(i)) {
                    out.push(cell.with(letter).flagged(ENCLOSED));
                    continue;
                }
            }
        }
        // Spanish and Portuguese ordinals (1ª, 2º) are not styled letters.
        if c == 'ª' || c == 'º' {
            out.push(cell);
            continue;
        }
        let mut plain = core::iter::once(c).nfkc();
        let mut flags = 0;
        if let (Some(p), None) = (plain.next(), plain.next()) {
            if p != c && (p.is_ascii_alphabetic() || (p.is_ascii_digit() && is_decimal(c))) {
                flags = match c as u32 {
                    0xFF00..=0xFFEF => WIDE,
                    0x2460..=0x24FF | 0x1F100..=0x1F1FF => ENCLOSED,
                    _ => FONT,
                };
            }
        }
        out.push(cell.flagged(flags));
    }
    compose_all(decompose(&out, true))
}

// --- normalization that keeps track of positions -------------------------------

/// Decompose every character and put combining marks in canonical order, as
/// the first half of NFC and NFKC does.
fn decompose(text: &[Cell], compatible: bool) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::with_capacity(text.len());
    let mut sorted = 0; // everything before this is in its final order
    for cell in text {
        let mut emit = |c: char| {
            if canonical_combining_class(c) == 0 {
                out[sorted..].sort_by_key(|mark| canonical_combining_class(mark.c));
                out.push(cell.with(c));
                sorted = out.len();
            } else {
                out.push(cell.with(c));
            }
        };
        if cell.c.is_ascii() {
            emit(cell.c);
        } else if compatible {
            decompose_compatible(cell.c, emit);
        } else {
            decompose_canonical(cell.c, emit);
        }
    }
    out[sorted..].sort_by_key(|mark| canonical_combining_class(mark.c));
    out
}

/// Compose decomposed text, as the second half of NFC and NFKC does. A
/// composed character stands for the bytes of all its parts.
fn compose_all(text: Vec<Cell>) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::with_capacity(text.len());
    let mut starter: Option<Cell> = None; // may still take marks
    let mut marks: Vec<Cell> = Vec::new(); // after the starter, not composed
    let mut last_class: Option<u8> = None; // of the last of `marks`
    for cell in text {
        let class = canonical_combining_class(cell.c);
        let Some(head) = starter.as_mut() else {
            if class == 0 {
                starter = Some(cell);
            } else {
                out.push(cell);
            }
            continue;
        };
        // A mark of the same or a higher class in between blocks composition.
        let blocked = last_class.is_some_and(|last| last >= class);
        if !blocked {
            if let Some(composed) = compose(head.c, cell.c) {
                head.c = composed;
                head.absorb(&cell);
                continue;
            }
        }
        if class == 0 {
            out.push(*head);
            out.append(&mut marks);
            starter = Some(cell);
            last_class = None;
        } else {
            marks.push(cell);
            last_class = Some(class);
        }
    }
    out.extend(starter);
    out.append(&mut marks);
    out
}

/// Lower-case, with the Greek final sigma written the same way everywhere.
/// Upper-case letters are marked either way.
fn lower(text: Vec<Cell>, apply: bool) -> Vec<Cell> {
    let mut out = Vec::with_capacity(text.len());
    for cell in text {
        let cell = if cell.c.is_uppercase() {
            cell.flagged(UPPER)
        } else {
            cell
        };
        if apply {
            out.extend(
                cell.c
                    .to_lowercase()
                    .map(|l| cell.with(if l == 'ς' { 'σ' } else { l })),
            );
        } else {
            out.push(cell);
        }
    }
    out
}

/// Latin small capitals: "ᴀ", "ʙ", "ꜰ".
fn is_small_cap(c: char) -> bool {
    matches!(
        c as u32,
        0x1D00
            ..=0x1D2B
                | 0x262
                | 0x26A
                | 0x274
                | 0x280
                | 0x28F
                | 0x299
                | 0x29C
                | 0x29F
                | 0xA730
                | 0xA731
                | 0xA7AF
    )
}

/// Small capitals and IPA letters that pass for plain Latin ones: "ᴀ", "ɑ".
fn latin_lookalikes(text: &mut [Cell]) {
    for cell in text {
        let c = cell.c;
        if c as u32 >= 0x250 && script(c) == SCRIPT_LATIN {
            if let Some(plain) = latin_letter(c) {
                cell.c = plain;
                cell.flags |= if is_small_cap(c) {
                    SMALL_CAP
                } else {
                    ODD_LATIN
                };
            }
        }
    }
}

fn is_overlay(c: char) -> bool {
    ('\u{334}'..='\u{338}').contains(&c)
}

/// Mark the letters that carry an overlay or a stack of three or more marks,
/// without changing the text.
fn mark_stacks(text: &mut [Cell]) {
    let mut base = None;
    let mut stack = 0usize;
    let mut hits = Vec::new();
    for (i, cell) in text.iter().enumerate() {
        decompose_canonical(cell.c, |c| {
            if is_nonspacing_or_enclosing(c) {
                stack += 1;
                if let Some(base) = base {
                    if is_overlay(c) {
                        hits.push((base, OVERLAY));
                    } else if stack >= 3 {
                        hits.push((base, STACK));
                    }
                }
            } else {
                base = Some(i);
                stack = 0;
            }
        });
    }
    for (i, flag) in hits {
        text[i].flags |= flag;
    }
}

/// Drop marks on Latin letters ("frée", "z̶a̶l̶g̶o̶"); keep them in other scripts.
/// A dropped mark's bytes go to the character before it.
/// With `overlays`, a strike-through is dropped in every script.
fn strip_accents(text: Vec<Cell>, overlays: bool) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::with_capacity(text.len());
    let mut base: Option<(char, usize)> = None; // the letter and where it is in `out`
    let mut stack = 0usize;
    for cell in decompose(&text, false) {
        let c = cell.c;
        if is_nonspacing_or_enclosing(c) {
            stack += 1;
            if let Some((_, at)) = base {
                if is_overlay(c) {
                    out[at].flags |= OVERLAY;
                } else if stack >= 3 {
                    out[at].flags |= STACK;
                }
            }
            if is_enclosing(c)
                || (overlays && is_overlay(c))
                || matches!(
                    script_of(base.map(|(letter, _)| letter)),
                    SCRIPT_LATIN | SCRIPT_COMMON | SCRIPT_UNKNOWN
                )
            {
                if let Some(last) = out.last_mut() {
                    last.cover(&cell);
                }
                continue;
            }
        } else {
            base = Some((c, out.len()));
            stack = 0;
        }
        out.push(cell);
    }
    compose_all(decompose(&out, false))
}

// --- step 3: spaced-out letters -----------------------------------------------

/// The original rule: the same separator between every two letters.
fn join_same(text: &[Cell]) -> Vec<Cell> {
    let chars = chars_of(text);
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let Some((end, step)) = spaced_run(&chars, i) else {
            out.push(text[i]);
            i += 1;
            continue;
        };
        let letters = || text[i..end].iter().step_by(step);
        if letters().filter(|cell| is_alpha(cell.c)).count() >= 2 {
            out.extend(letters().map(|cell| cell.flagged(SPACED)));
        } else {
            out.extend_from_slice(&text[i..end]);
        }
        i = end;
    }
    out
}

/// What may stand between two letters of a split word.
pub(crate) fn is_split_separator(c: char) -> bool {
    is_separator(c)
        || is_space(c)
        || matches!(
            c,
            '\u{2010}'..='\u{2015}' | '\u{2027}' | '\u{2219}' | '\u{22C5}'
        )
}

pub(crate) fn is_line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{B}' | '\u{C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// What kind of gap separates two letters: whether it has whitespace, whether
/// it has punctuation, and how wide its whitespace is (a line break counts
/// for a hundred spaces).
#[derive(Clone, Copy, PartialEq, Eq)]
struct Gap {
    space: bool,
    punctuation: bool,
    width: usize,
}

fn gap_of(separators: &[char]) -> Gap {
    let mut gap = Gap {
        space: false,
        punctuation: false,
        width: 0,
    };
    for &c in separators {
        if is_space(c) {
            gap.space = true;
            gap.width += if is_line_break(c) { 100 } else { 1 };
        } else {
            gap.punctuation = true;
        }
    }
    gap
}

/// Separators that are also operators: between single letters they are more
/// often arithmetic or a choice ("a*x + b*y", "y/n") than a split word.
fn is_operator(c: char) -> bool {
    matches!(c, '*' | '+' | '/' | '|' | '\\' | '~')
}

fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}' | '\u{2BC}')
}

pub(crate) fn lower_one(c: char) -> char {
    let mut lowered = c.to_lowercase();
    match (lowered.next(), lowered.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

/// A vowel, or a digit that leetspeak reads as one.
fn is_vowel_like(c: char) -> bool {
    matches!(
        lower_one(c),
        'a' | 'e'
            | 'i'
            | 'o'
            | 'u'
            | 'y'
            | '0'
            | '1'
            | '3'
            | '4'
            | 'а'
            | 'е'
            | 'ё'
            | 'и'
            | 'о'
            | 'у'
            | 'ы'
            | 'э'
            | 'ю'
            | 'я'
            | 'і'
            | 'ї'
            | 'є'
            | 'ў'
            | 'α'
            | 'ε'
            | 'η'
            | 'ι'
            | 'ο'
            | 'υ'
            | 'ω'
            | 'ά'
            | 'έ'
            | 'ή'
            | 'ί'
            | 'ό'
            | 'ύ'
            | 'ώ'
    )
}

/// The scripts whose words must have a vowel: Latin, Greek, Cyrillic.
fn has_vowels(script: u8) -> bool {
    matches!(script, 1..=3)
}

/// What the wider rule knows about a run of single letters, for the decision
/// to join them and for the confidence of the finding.
pub(crate) struct SplitWord {
    /// How many single characters.
    pub(crate) len: usize,
    pub(crate) letters: usize,
    /// "a b c d", "x y z": consecutive letters of the alphabet.
    pub(crate) alphabet: bool,
    /// The same character every time: a stutter, "x x x x".
    pub(crate) repeated: bool,
    /// Latin, Greek or Cyrillic letters with no vowel among them: initials.
    pub(crate) no_vowel: bool,
    /// Every letter was upper-case.
    pub(crate) upper: bool,
}

impl SplitWord {
    pub(crate) fn of(singles: impl Iterator<Item = Cell> + Clone) -> Self {
        let len = singles.clone().count();
        let letters = singles.clone().filter(|s| is_alpha(s.c)).count();
        let pairs = || singles.clone().zip(singles.clone().skip(1));
        let alphabet =
            len >= 2 && pairs().all(|(a, b)| is_alpha(a.c) && b.c as u32 == a.c as u32 + 1);
        let repeated = len >= 2 && pairs().all(|(a, b)| a.c == b.c);
        let first_script = singles
            .clone()
            .find(|s| is_alpha(s.c))
            .map_or(SCRIPT_UNKNOWN, |s| script(s.c));
        let no_vowel = has_vowels(first_script) && !singles.clone().any(|s| is_vowel_like(s.c));
        let upper = letters > 0
            && singles
                .clone()
                .filter(|s| is_alpha(s.c))
                .all(|s| s.flags & UPPER != 0);
        SplitWord {
            len,
            letters,
            alphabet,
            repeated,
            no_vowel,
            upper,
        }
    }

    /// Whether the letters are a word spelled out rather than a list, a
    /// stutter or initials. Abbreviations with dots are judged apart.
    pub(crate) fn is_word(&self) -> bool {
        self.len >= 4
            && self.letters >= 2
            && self.letters * 2 >= self.len
            && !self.alphabet
            && !self.repeated
            && !self.no_vowel
    }
}

/// "U.S.A.", "a.s.a.p.", "J. R. R. Tolkien": letters with a dot after each.
/// Up to four letters, in capitals or with a dot after the last one too.
/// `dotted` says of each gap between two letters whether it is "." or ". ".
pub(crate) fn is_abbreviation(
    word: &SplitWord,
    mut dotted: impl Iterator<Item = bool>,
    dot_after: bool,
) -> bool {
    word.len <= 4 && (dot_after || word.upper) && dotted.all(|dotted| dotted)
}

/// The wider rule: any mix of separators, but not lists, initials or
/// abbreviations. See `Options::split_letters`.
fn join_split(text: &[Cell]) -> Vec<Cell> {
    let chars = chars_of(text);
    let alnum_at = |k: usize| chars.get(k).is_some_and(|&c| is_alnum(c));
    // A single: a letter or number with no other one, and no apostrophe, on
    // either side.
    let single_at = |k: usize| {
        let free = |near: Option<&char>| !near.is_some_and(|&c| is_alnum(c) || is_apostrophe(c));
        alnum_at(k) && free(k.checked_sub(1).and_then(|p| chars.get(p))) && free(chars.get(k + 1))
    };
    let mut out = Vec::with_capacity(text.len());
    let mut singles: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if !single_at(i) {
            out.push(text[i]);
            i += 1;
            continue;
        }
        // Follow the chain of singles for as long as the gaps are of one kind.
        singles.clear();
        singles.push(i);
        let mut kind: Option<Gap> = None;
        let mut end = i + 1; // after the last single
        let mut changed_kind = false;
        let mut first_gap = 0..0;
        let mut expression = false;
        loop {
            let gap_len = chars[end..]
                .iter()
                .take(4)
                .take_while(|&&c| is_split_separator(c))
                .count();
            let next = end + gap_len;
            if !(1..=3).contains(&gap_len) || !single_at(next) {
                break;
            }
            let gap = gap_of(&chars[end..next]);
            match kind {
                None => {
                    kind = Some(gap);
                    first_gap = end..next;
                }
                Some(first) => {
                    // Operators that change from gap to gap are arithmetic.
                    expression |= chars[end..next] != chars[first_gap.clone()]
                        && chars[end..next]
                            .iter()
                            .chain(&chars[first_gap.clone()])
                            .any(|&c| is_operator(c));
                    // A wider stretch of whitespace is the gap between two
                    // words, and so is whitespace among dots or dashes.
                    if (gap.space, gap.punctuation) != (first.space, first.punctuation)
                        || gap.width > first.width
                    {
                        changed_kind = true;
                        break;
                    }
                }
            }
            singles.push(next);
            end = next + 1;
        }
        let word = SplitWord::of(singles.iter().map(|&k| text[k]));
        let gaps = singles.windows(2).map(|pair| {
            let gap = &chars[pair[0] + 1..pair[1]];
            gap[0] == '.' && gap[1..].iter().all(|&c| c == ' ') && gap.len() <= 2
        });
        let dot_after = chars.get(end) == Some(&'.');
        if word.is_word() && !expression && !is_abbreviation(&word, gaps, dot_after) {
            out.extend(singles.iter().map(|&k| text[k].flagged(SPACED)));
            i = end;
        } else if changed_kind && singles.len() <= 3 {
            // Too short, and the next gap is of another kind: the last single
            // may start a word of its own.
            let last = singles[singles.len() - 1];
            out.extend_from_slice(&text[i..last]);
            i = last;
        } else {
            out.extend_from_slice(&text[i..end]);
            i = end;
        }
    }
    out
}

// --- step 4: mixed alphabets inside one word ----------------------------------

fn fold_mixed(text: &mut [Cell]) {
    let chars = chars_of(text);
    let mut folded = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if !is_alnum(chars[i]) {
            folded.push(chars[i]);
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && is_alnum(chars[i]) {
            i += 1;
        }
        fold_word(&chars[start..i], &mut folded);
    }
    for (cell, c) in text.iter_mut().zip(folded) {
        if cell.c != c {
            cell.c = c;
            cell.flags |= MIXED;
        }
    }
}

// --- step 5: leetspeak ---------------------------------------------------------

/// Everyday names that have a digit between letters and are not leetspeak.
const NOT_LEET: [&str; 28] = [
    "a11y",
    "a1c",
    "c3po",
    "d3js",
    "g11n",
    "h1b",
    "h1n1",
    "h1z1",
    "hba1c",
    "i18n",
    "k3s",
    "l10n",
    "log4j",
    "m1a1",
    "m4a",
    "m4v",
    "mp3s",
    "mp4s",
    "s3cmd",
    "s3fs",
    "sha1sum",
    "slf4j",
    "t1d",
    "v1alpha1",
    "v1beta1",
    "w3c",
    "w3schools",
    "x11vnc",
];

fn is_stand_in(c: char) -> bool {
    leet_letter(c).is_some()
}

/// Stand-ins for vowels, and the dollar sign: what leetspeak is made of.
/// "5", "7", "8" and "9" between letters are more often a real number.
fn is_telling_stand_in(c: char) -> bool {
    matches!(c, '0' | '1' | '3' | '4' | '@' | '!' | '€' | '$')
}

/// A link, an address or a path: its words are not read as leetspeak.
fn is_link_like(chunk: &[char]) -> bool {
    let has = |needle: &[char]| chunk.windows(needle.len()).any(|w| w == needle);
    let at = chunk.iter().position(|&c| c == '@');
    has(&[':', '/', '/'])
        || chunk.starts_with(&['w', 'w', 'w', '.'])
        || (chunk.contains(&'/') && chunk.contains(&'.'))
        || at.is_some_and(|at| chunk[at..].contains(&'.'))
}

/// Code, a file name, a handle: leetspeak in it is not counted as strong.
fn is_code_like(chunk: &[char]) -> bool {
    chunk.iter().enumerate().any(|(k, &c)| {
        matches!(
            c,
            '/' | '\\' | '=' | '_' | '#' | '<' | '>' | '{' | '}' | '[' | ']' | '`'
        ) || (c == '.' && chunk.get(k + 1).is_some_and(|&next| is_alnum(next)))
    })
}

/// How a token of letters, digits and symbols reads.
#[derive(Clone, Copy, Default)]
struct Reading {
    /// It is leetspeak: read its digits and symbols as letters.
    leet: bool,
    /// It has three or more stand-ins between letters and still reads like a word.
    strong: bool,
}

/// Read one token in context. `token` holds the characters and `cells` the
/// same stretch with its flags.
fn read_token(token: &[char], cells: &[Cell], link_like: bool, code_like: bool) -> Reading {
    let none = Reading::default();
    let letters = token.iter().filter(|&&c| is_alpha(c)).count();
    if link_like || letters < 2 || !token.iter().any(|&c| is_stand_in(c)) {
        return none;
    }
    // The stand-ins are for Latin letters: "午後3時" is three o'clock.
    if token.iter().any(|&c| is_alpha(c) && !c.is_ascii()) {
        return none;
    }
    // A number that is not all stand-ins, or a long one, is a number.
    let mut digits = 0usize;
    for &c in token {
        if c.is_ascii_digit() {
            digits += 1;
            if digits >= 3 || !is_stand_in(c) {
                return none;
            }
        } else {
            if is_alnum(c) && !is_alpha(c) {
                return none; // a digit of another script, a fraction
            }
            digits = 0;
        }
    }
    // Hexadecimal: a colour, a hash.
    if (token.len() >= 6 && token.iter().all(char::is_ascii_hexdigit))
        || token.starts_with(&['0', 'x'])
    {
        return none;
    }
    // Lower-case, upper-case or capitalized; mixed case is a name or an id.
    let upper = |cell: &Cell| cell.flags & UPPER != 0;
    let letter_cells = || cells.iter().filter(|cell| is_alpha(cell.c));
    let uppers = letter_cells().filter(|cell| upper(cell)).count();
    let capitalized = uppers == 1 && cells.first().is_some_and(upper);
    if uppers != 0 && uppers != letters && !capitalized {
        return none;
    }
    let lowered: String = token.iter().map(|&c| lower_one(c)).collect();
    let name = lowered.trim_matches(is_leet_symbol);
    if NOT_LEET.contains(&name) || is_episode(name) {
        return none;
    }
    // Stand-ins between two letters, and a doubled "3", "0" or "€" at the
    // end ("fr33"), are what tells leetspeak from "mp3" and "covid19".
    let mut inside = 0usize;
    let mut telling = false;
    let mut k = 0;
    while k < token.len() {
        if !is_stand_in(token[k]) {
            k += 1;
            continue;
        }
        let start = k;
        while k < token.len() && is_stand_in(token[k]) {
            k += 1;
        }
        let run = &token[start..k];
        let after_letter = start > 0 && is_alpha(token[start - 1]);
        if after_letter && k < token.len() && is_alpha(token[k]) {
            inside += 1;
            telling |= run.iter().any(|&c| is_telling_stand_in(c));
        } else if after_letter
            && k == token.len()
            && start >= 2
            && run.len() >= 2
            && matches!(run[0], '3' | '0' | '€')
            && run.iter().all(|&c| c == run[0])
            && token[..start].iter().all(|&c| is_alpha(c))
        {
            telling = true;
        }
    }
    if !telling {
        return none;
    }
    // Two stand-ins are what a user name has ("p4tr1ck"); three are a habit.
    let strong = inside >= 3 && token[0] != '@' && !code_like && reads_like_a_word(token);
    Reading { leet: true, strong }
}

/// "s01e05": a season and an episode.
fn is_episode(lowered: &str) -> bool {
    let Some(rest) = lowered.strip_prefix('s') else {
        return false;
    };
    let Some((season, episode)) = rest.split_once('e') else {
        return false;
    };
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    number(season) && number(episode)
}

/// Once its stand-ins are read as letters: it has a vowel and no five
/// consonants in a row.
fn reads_like_a_word(token: &[char]) -> bool {
    let mut vowel = false;
    let mut consonants = 0usize;
    for &c in token {
        let letter = lower_one(leet_letter(c).unwrap_or(c));
        if matches!(letter, 'a' | 'e' | 'i' | 'o' | 'u' | 'y') {
            vowel = true;
            consonants = 0;
        } else if letter.is_ascii_lowercase() {
            consonants += 1;
            if consonants >= 5 {
                return false;
            }
        } else {
            consonants = 0;
        }
    }
    vowel
}

/// Read digits and symbols as letters. `everywhere` is the original rule
/// (`Options::leet`): in every token that has a letter. Otherwise only where
/// the context shows leetspeak (`Options::leet_in_context`).
fn unleet_cells(text: &mut [Cell], everywhere: bool) {
    let chars = chars_of(text);
    let read_everywhere = if everywhere {
        unleet(&chars)
    } else {
        Vec::new()
    };
    let mut chunk_start = 0;
    while chunk_start < chars.len() {
        // A chunk: up to the next whitespace.
        let chunk_end = chars[chunk_start..]
            .iter()
            .position(|&c| is_space(c))
            .map_or(chars.len(), |p| chunk_start + p);
        let chunk = &chars[chunk_start..chunk_end];
        let link_like = is_link_like(chunk);
        let code_like = is_code_like(chunk);
        let mut i = chunk_start;
        while i < chunk_end {
            if !is_leet_token_char(chars[i]) {
                i += 1;
                continue;
            }
            let start = i;
            while i < chunk_end && is_leet_token_char(chars[i]) {
                i += 1;
            }
            let reading = read_token(&chars[start..i], &text[start..i], link_like, code_like);
            let strong = if reading.strong { LEET_STRONG } else { 0 };
            let last = i - 1;
            for k in start..=last {
                let c = chars[k];
                let read = if everywhere {
                    read_everywhere[k]
                } else if !reading.leet || (is_leet_symbol(c) && (k == start || k == last)) {
                    c
                } else {
                    leet_letter(c).unwrap_or(c)
                };
                if read != c {
                    text[k].c = read;
                    text[k].flags |= LEET | strong;
                }
            }
        }
        chunk_start = chunk_end + 1;
    }
}

// --- the pipeline ---------------------------------------------------------------

/// Runs of whitespace become one space; none at either end.
fn collapse_spaces(text: Vec<Cell>) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::with_capacity(text.len());
    let mut pending: Option<Cell> = None;
    for cell in text {
        if is_space(cell.c) {
            match pending.as_mut() {
                Some(space) => space.absorb(&cell),
                None => pending = Some(cell.with(' ')),
            }
        } else {
            if let Some(space) = pending.take() {
                if !out.is_empty() {
                    out.push(space);
                }
            }
            out.push(cell);
        }
    }
    out
}

/// Unmask `text`, keeping track of where every character came from.
pub(crate) fn trace(text: &str, options: &Options) -> Trace {
    let (visible, removed) = strip_invisible(text, options.tags);
    let plain = plain_letters(&visible, options.emoji_letters);
    let mut cells = lower(plain, options.lower);
    latin_lookalikes(&mut cells);
    let cells = if options.accents {
        strip_accents(cells, options.strike_through)
    } else {
        mark_stacks(&mut cells);
        cells
    };
    let mut cells = if options.split_letters {
        join_split(&cells)
    } else {
        join_same(&cells)
    };
    if options.lower {
        fold_mixed(&mut cells);
    }
    if options.leet || options.leet_in_context {
        unleet_cells(&mut cells, options.leet);
    }
    Trace {
        cells: collapse_spaces(cells),
        removed,
    }
}
