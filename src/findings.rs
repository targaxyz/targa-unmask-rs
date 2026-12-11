//! Findings: each disguised word, where it is, how sure we are and why.

use targa_finding::{Confidence, Finding, Kind, Span};

use crate::chars::{is_alnum, is_alpha, is_ignorable, is_mark, is_space, script};
use crate::mapped::{
    is_abbreviation, is_line_break, is_split_separator, is_tag, lower_one, trace, Cell, Removed,
    SplitWord, ENCLOSED, FONT, LEET, LEET_STRONG, MIXED, ODD_LATIN, OVERLAY, SMALL_CAP, SPACED,
    STACK, STYLED, TAG, TRICKS, UPPER, WIDE,
};
use crate::Options;

// Script numbers, as in the script names of data/data.json (checked by a test).
pub(crate) const GREEK: u8 = 2;
pub(crate) const CYRILLIC: u8 = 3;
pub(crate) const ARMENIAN: u8 = 4;
pub(crate) const HEBREW: u8 = 5;
pub(crate) const THAI: u8 = 19;
pub(crate) const LAO: u8 = 20;
pub(crate) const TIBETAN: u8 = 21;
pub(crate) const MYANMAR: u8 = 22;
pub(crate) const GEORGIAN: u8 = 23;
pub(crate) const HANGUL: u8 = 24;
pub(crate) const CHEROKEE: u8 = 26;
pub(crate) const KHMER: u8 = 30;
pub(crate) const HIRAGANA: u8 = 32;
pub(crate) const KATAKANA: u8 = 33;
pub(crate) const BOPOMOFO: u8 = 34;
pub(crate) const HAN: u8 = 35;
pub(crate) const LISU: u8 = 82;
const LATIN: u8 = crate::tables::SCRIPT_LATIN;

/// One reason for a finding, before it is put into words for the caller.
struct Why {
    label: &'static str,
    confidence: Confidence,
    code: &'static str,
    detail: String,
}

/// The order of labels when two reasons are equally sure.
fn rank(label: &str) -> usize {
    [
        "tags",
        "invisible",
        "styled",
        "spaced",
        "mixed_script",
        "leet",
    ]
    .iter()
    .position(|&l| l == label)
    .unwrap_or(usize::MAX)
}

// --- naming characters ----------------------------------------------------------

/// A name for a character that shows as nothing or as blank space.
fn name_of(c: char) -> Option<&'static str> {
    Some(match c as u32 {
        0x20 => "space",
        0x09 => "tab",
        0xA0 => "no-break space",
        0xAD => "soft hyphen",
        0x34F => "combining grapheme joiner",
        0x61C => "Arabic letter mark",
        0x115F | 0x1160 | 0x3164 | 0xFFA0 => "Hangul filler",
        0x180E => "Mongolian vowel separator",
        0x200B => "zero-width space",
        0x200C => "zero-width non-joiner",
        0x200D => "zero-width joiner",
        0x200E => "left-to-right mark",
        0x200F => "right-to-left mark",
        0x202A => "left-to-right embedding",
        0x202B => "right-to-left embedding",
        0x202C => "pop directional formatting",
        0x202D => "left-to-right override",
        0x202E => "right-to-left override",
        0x2060 => "word joiner",
        0x2061..=0x2064 => "invisible operator",
        0x2066 => "left-to-right isolate",
        0x2067 => "right-to-left isolate",
        0x2068 => "first strong isolate",
        0x2069 => "pop directional isolate",
        0xFEFF => "zero-width no-break space",
        0xE0000..=0xE007F => "tag character",
        _ if is_line_break(c) => "line break",
        _ if is_space(c) => "space",
        _ if is_ignorable(c) => "invisible character",
        _ => return None,
    })
}

/// "а (U+0430)", "zero-width space (U+200B)".
fn show(c: char) -> String {
    match name_of(c) {
        Some(name) => format!("{name} (U+{:04X})", c as u32),
        None => format!("{c} (U+{:04X})", c as u32),
    }
}

/// The first three different characters by name, then how many more.
fn show_all(chars: impl Iterator<Item = char>) -> String {
    let mut seen: Vec<char> = Vec::new();
    let mut more = 0usize;
    for c in chars {
        if seen.contains(&c) {
            continue;
        }
        if seen.len() < 3 {
            seen.push(c);
        } else {
            more += 1;
        }
    }
    let mut out = seen.iter().map(|&c| show(c)).collect::<Vec<_>>().join(", ");
    if more > 0 {
        out.push_str(&format!(" and {more} more"));
    }
    out
}

fn script_name(script: u8) -> &'static str {
    match script {
        LATIN => "Latin",
        GREEK => "Greek",
        CYRILLIC => "Cyrillic",
        ARMENIAN => "Armenian",
        CHEROKEE => "Cherokee",
        LISU => "Lisu",
        _ => "another alphabet",
    }
}

/// The character of the original text a cell stands for (the first, when it
/// stands for several).
fn original(text: &str, cell: &Cell) -> char {
    text.get(cell.start..cell.end)
        .and_then(|s| s.chars().next())
        .unwrap_or(cell.c)
}

fn span_of(cells: &[Cell]) -> Span {
    let start = cells.iter().map(|c| c.start).min().unwrap_or(0);
    let end = cells.iter().map(|c| c.end).max().unwrap_or(start);
    Span::new(start, end)
}

// --- invisible characters -------------------------------------------------------

/// How a script writes words, which says what a zero-width character between
/// two of its letters means.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spacing {
    /// Words are set apart by spaces and nothing belongs inside them.
    Words,
    /// No spaces between words: a zero-width space is an ordinary line-break hint.
    Unbroken,
    Other,
}

fn spacing(c: char) -> Spacing {
    if c.is_ascii_alphanumeric() {
        return Spacing::Words;
    }
    match script(c) {
        LATIN | GREEK | CYRILLIC | ARMENIAN | HEBREW | GEORGIAN | CHEROKEE | LISU => Spacing::Words,
        THAI | LAO | TIBETAN | MYANMAR | KHMER | HIRAGANA | KATAKANA | BOPOMOFO | HAN => {
            Spacing::Unbroken
        }
        _ => Spacing::Other,
    }
}

const SOFT_HYPHEN: char = '\u{AD}';

fn is_override(c: char) -> bool {
    matches!(c, '\u{202D}' | '\u{202E}')
}

/// Bidi marks, embeddings and isolates: ordinary around names, numbers and
/// quotes in right-to-left text, and what chat apps put around mentions.
fn is_bidi_formatting(c: char) -> bool {
    matches!(
        c,
        '\u{61C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202C}' | '\u{2066}'..='\u{2069}'
    )
}

/// Invisible characters between the letters of one word.
fn invisible_inside(word: &[Cell], inside: &[Removed], out: &mut Vec<Why>) {
    let letters = word.iter().filter(|cell| is_alpha(cell.c)).count();
    let hyphens = inside.iter().filter(|r| r.c == SOFT_HYPHEN).count();
    if hyphens > 0 {
        // A soft hyphen marks where a long word may break. One every few
        // letters is typesetting; one after nearly every letter is not.
        let confidence = if hyphens * 3 >= letters {
            Confidence::High
        } else {
            Confidence::Low
        };
        out.push(Why {
            label: "invisible",
            confidence,
            code: "soft_hyphen",
            detail: format!("{hyphens} soft hyphen (U+00AD) inside a word of {letters} letters"),
        });
    }
    let mut confidence = None;
    let mut named: Vec<char> = Vec::new();
    for removed in inside.iter().filter(|r| r.c != SOFT_HYPHEN) {
        // The letters on either side of it, past any marks.
        let after = word.partition_point(|cell| cell.start < removed.at);
        // (Not far past: a letter under hundreds of marks is its own story.)
        let letter = |cell: &&Cell| !is_mark(cell.c);
        let left = word[..after].iter().rev().take(8).find(letter);
        let right = word[after..].iter().take(8).find(letter);
        let (left, right) = match (left, right) {
            (Some(left), Some(right)) => (left.c, right.c),
            (Some(one), None) | (None, Some(one)) => (one.c, one.c),
            (None, None) => ('\u{301}', '\u{301}'),
        };
        // Bidi formatting belongs where the direction changes: between a
        // letter and a number, or between two alphabets.
        if is_bidi_formatting(removed.c)
            && !(is_alpha(left) && is_alpha(right) && script(left) == script(right))
        {
            continue;
        }
        named.push(removed.c);
        let here = match (spacing(left), spacing(right)) {
            (Spacing::Words, Spacing::Words) => Confidence::High,
            (Spacing::Unbroken, _) | (_, Spacing::Unbroken) => Confidence::Low,
            _ => Confidence::Medium,
        };
        confidence = confidence.max(Some(here));
    }
    if let Some(confidence) = confidence {
        let chars = named.into_iter();
        out.push(Why {
            label: "invisible",
            confidence,
            code: "invisible_inside_word",
            detail: format!("{} inside a word", show_all(chars)),
        });
    }
}

/// Invisible characters that are not inside a word: one finding for each run.
fn invisible_alone(removed: &[Removed], used: &[bool], out: &mut Vec<Finding>) {
    let mut i = 0;
    while i < removed.len() {
        if used[i] {
            i += 1;
            continue;
        }
        let start = i;
        let mut end = removed[i].at + removed[i].c.len_utf8();
        i += 1;
        while i < removed.len() && !used[i] && removed[i].at == end {
            end += removed[i].c.len_utf8();
            i += 1;
        }
        let run = &removed[start..i];
        // Ordinary where they stand alone: bidi formatting, and a byte order
        // mark at the very start.
        let told = |r: &&Removed| !(is_bidi_formatting(r.c) || (r.c == '\u{FEFF}' && r.at == 0));
        let count = run.iter().filter(told).count();
        if count == 0 {
            continue;
        }
        let chars = show_all(run.iter().filter(told).map(|r| r.c));
        let why = if run.iter().any(|r| is_override(r.c)) {
            Why {
                label: "invisible",
                confidence: Confidence::Medium,
                code: "bidi_override",
                detail: format!("{chars} reverses the order the text is shown in"),
            }
        } else if count >= 4 {
            Why {
                label: "invisible",
                confidence: Confidence::Medium,
                code: "invisible_run",
                detail: format!("{count} invisible characters in a row: {chars}"),
            }
        } else {
            Why {
                label: "invisible",
                confidence: Confidence::Low,
                code: "invisible_character",
                detail: format!("{chars} between words"),
            }
        };
        out.push(finish(String::new(), Span::new(run[0].at, end), vec![why]));
    }
}

// --- styled letters -------------------------------------------------------------

fn styled(text: &str, word: &[Cell], cjk: bool, out: &mut Vec<Why>) {
    // (flag, code, what it is called, how many letters it takes to be sure)
    const KINDS: [(u16, &str, &str, usize); 7] = [
        (WIDE, "fullwidth_letters", "fullwidth", 3),
        (FONT, "styled_letters", "styled", 3),
        (ENCLOSED, "enclosed_letters", "enclosed", 3),
        (SMALL_CAP, "small_capitals", "small capital", 3),
        (ODD_LATIN, "lookalike_latin_letters", "phonetic", usize::MAX),
        (OVERLAY, "strike_through", "struck-through", 3),
        (STACK, "stacked_marks", "mark-stacked", 2),
    ];
    // Letters in a styled form, counted once for each character of the
    // original: 🆓 is one, whatever it spells. Fullwidth letters are ordinary
    // in Chinese, Japanese and Korean text.
    let counted = |flags: u16| {
        let mut count = 0usize;
        let mut last = None;
        for cell in word {
            if cell.flags & flags != 0 && is_alpha(cell.c) && last != Some(cell.start) {
                count += 1;
                last = Some(cell.start);
            }
        }
        count
    };
    let fancy = counted(FONT | ENCLOSED | SMALL_CAP) + if cjk { 0 } else { counted(WIDE) };
    for (flag, code, name, enough) in KINDS {
        if !word.iter().any(|cell| cell.flags & flag != 0) {
            continue;
        }
        let sure = match flag {
            OVERLAY | STACK => counted(flag) >= enough,
            WIDE if cjk => false,
            ODD_LATIN => false,
            _ => fancy >= enough,
        };
        let chars = word
            .iter()
            .filter(|cell| cell.flags & flag != 0)
            .map(|cell| original(text, cell));
        let detail = match flag {
            OVERLAY => "letters with a strike-through or other overlay mark".to_string(),
            STACK => "letters under a stack of three or more marks".to_string(),
            _ => format!("{name} {} for plain letters", show_all(chars)),
        };
        out.push(Why {
            label: "styled",
            confidence: if sure {
                Confidence::Medium
            } else {
                Confidence::Low
            },
            code,
            detail,
        });
    }
}

// --- spaced-out letters ---------------------------------------------------------

/// Words of one letter: a run of them is a sentence, not a spelled-out word.
fn is_one_letter_word(c: char) -> bool {
    matches!(
        lower_one(c),
        'a' | 'e'
            | 'i'
            | 'o'
            | 'u'
            | 'y'
            | 'а'
            | 'б'
            | 'в'
            | 'ж'
            | 'з'
            | 'и'
            | 'й'
            | 'к'
            | 'о'
            | 'с'
            | 'у'
            | 'я'
            | 'і'
            | 'η'
            | 'ο'
            | 'ή'
    )
}

fn spaced(text: &str, word: &[Cell], out: &mut Vec<Why>) {
    let singles = || word.iter().filter(|cell| cell.flags & SPACED != 0).copied();
    let split = SplitWord::of(singles());
    if split.len < 2 {
        return;
    }
    // What stood between the letters in the original.
    let mut separators: Vec<char> = Vec::new();
    let mut all_space = true;
    let mut all_hyphen = true;
    let mut dotted: Vec<bool> = Vec::new();
    for (a, b) in singles().zip(singles().skip(1)) {
        let between = text.get(a.end..b.start).unwrap_or("");
        let gap: Vec<char> = between.chars().filter(|&c| is_split_separator(c)).collect();
        all_space &= gap.iter().all(|&c| is_space(c));
        all_hyphen &= gap == ['-'];
        dotted.push(
            gap.first() == Some(&'.') && gap.len() <= 2 && gap[1..].iter().all(|&c| c == ' '),
        );
        for c in gap {
            let c = if is_line_break(c) { '\n' } else { c };
            if separators.len() < 8 && !separators.contains(&c) {
                separators.push(c);
            }
        }
    }
    let punctuation: Vec<char> = separators
        .iter()
        .copied()
        .filter(|&c| !is_space(c))
        .collect();
    let all_dotted = dotted.iter().all(|&dotted| dotted);
    let dot_after = singles()
        .last()
        .and_then(|last| text.get(last.end..))
        .is_some_and(|rest| rest.starts_with('.'));
    let first_script = singles()
        .find(|cell| is_alpha(cell.c))
        .map_or(0, |cell| script(cell.c));
    let notes = singles().all(|cell| matches!(lower_one(cell.c), 'a'..='g'));

    let ordinary = split.len <= 3
        || !split.is_word()
        || is_abbreviation(&split, dotted.iter().copied(), dot_after)
        || (all_space && singles().all(|cell| is_one_letter_word(cell.c)))
        || (all_space && first_script == HANGUL)
        || (split.upper && !all_space && split.len <= 5)
        || (split.upper && (all_hyphen || all_dotted))
        || (split.upper && all_space && (split.len <= 4 || notes));
    let deliberate = punctuation.iter().any(|c| {
        matches!(
            c,
            '_' | '*' | '·' | '•' | '\u{2027}' | '\u{2219}' | '\u{22C5}'
        )
    }) || punctuation.len() >= 2
        || ((all_dotted || all_hyphen) && !split.upper && split.len >= 5);
    let confidence = if ordinary {
        Confidence::Low
    } else if deliberate {
        Confidence::High
    } else {
        Confidence::Medium
    };
    out.push(Why {
        label: "spaced",
        confidence,
        code: "spaced_letters",
        detail: format!(
            "{} single characters separated by {}",
            split.len,
            show_all(separators.into_iter())
        ),
    });
}

// --- mixed alphabets ------------------------------------------------------------

/// Russian and Ukrainian case endings, as people add them to a foreign name:
/// "в Zoomе", "без VPNа".
const ENDINGS: [&str; 20] = [
    "а", "у", "е", "ы", "и", "я", "ю", "і", "ом", "ов", "ам", "ах", "ой", "ем", "ка", "ки", "ку",
    "ке", "ів", "ами",
];

/// A capitalized Latin name of three or more letters with a Cyrillic ending.
fn is_name_with_ending(text: &str, word: &[Cell]) -> bool {
    let originals: Vec<char> = word.iter().map(|cell| original(text, cell)).collect();
    let Some(split) = originals.iter().position(|&c| script(c) == CYRILLIC) else {
        return false;
    };
    let (name, ending) = originals.split_at(split);
    let ending_cells = &word[split..];
    let ending: String = ending.iter().map(|&c| lower_one(c)).collect();
    name.len() >= 3
        && name.iter().all(|&c| is_alpha(c) && script(c) == LATIN)
        && word[0].flags & UPPER != 0
        && ending_cells.iter().all(|cell| cell.flags & UPPER == 0)
        && ENDINGS.contains(&ending.as_str())
}

fn mixed(text: &str, word: &[Cell], out: &mut Vec<Why>) {
    let folded = || {
        word.iter()
            .enumerate()
            .filter(|(_, cell)| cell.flags & MIXED != 0)
    };
    let Some((first, first_cell)) = folded().next() else {
        return;
    };
    let count = folded().count();
    let into = script(first_cell.c);
    let from = script(lower_one(original(text, first_cell)));
    // One Greek letter at the edge of a Latin word is a symbol: "cosα", "ρgh".
    let symbol = count == 1
        && from == GREEK
        && into == LATIN
        && (word[..first].iter().all(|cell| !is_alpha(cell.c))
            || word[first + 1..].iter().all(|cell| !is_alpha(cell.c)));
    let ordinary = symbol || (into == LATIN && is_name_with_ending(text, word));
    let chars = folded().map(|(_, cell)| original(text, cell));
    out.push(Why {
        label: "mixed_script",
        confidence: if ordinary {
            Confidence::Low
        } else {
            Confidence::High
        },
        code: "mixed_scripts",
        detail: format!(
            "{} {} inside a {} word",
            script_name(from),
            show_all(chars),
            script_name(into)
        ),
    });
}

// --- leetspeak ------------------------------------------------------------------

fn leet(text: &str, word: &[Cell], out: &mut Vec<Why>) {
    let read = || word.iter().filter(|cell| cell.flags & LEET != 0);
    if read().next().is_none() {
        return;
    }
    let strong = read().any(|cell| cell.flags & LEET_STRONG != 0);
    let mut pairs: Vec<String> = Vec::new();
    let mut more = 0usize;
    for cell in read() {
        let pair = format!("{} read as {}", show(original(text, cell)), cell.c);
        if pairs.contains(&pair) {
            continue;
        }
        if pairs.len() < 3 {
            pairs.push(pair);
        } else {
            more += 1;
        }
    }
    let mut detail = pairs.join(", ");
    if more > 0 {
        detail.push_str(&format!(" and {more} more"));
    }
    out.push(Why {
        label: "leet",
        confidence: if strong {
            Confidence::Medium
        } else {
            Confidence::Low
        },
        code: "leetspeak",
        detail,
    });
}

// --- putting it together --------------------------------------------------------

/// One finding from its reasons: the label is the surest reason's, and two
/// different tricks that are each likely make the finding sure.
fn finish(value: String, span: Span, mut reasons: Vec<Why>) -> Finding {
    reasons.sort_by(|a, b| {
        b.confidence
            .cmp(&a.confidence)
            .then(rank(a.label).cmp(&rank(b.label)))
    });
    let label = reasons.first().map_or("invisible", |why| why.label);
    let mut confidence = reasons
        .first()
        .map_or(Confidence::Low, |why| why.confidence);
    let likely = |why: &&Why| why.confidence >= Confidence::Medium;
    if reasons.iter().filter(likely).any(|why| why.label != label) {
        confidence = Confidence::High;
    }
    let mut finding = Finding::new(Kind::Disguise, label, value)
        .at(span)
        .confidence(confidence);
    for why in reasons {
        finding = finding.because(why.code, why.detail);
    }
    finding
}

/// The text hidden in a run of tag characters.
fn tags(run: &[Cell]) -> Finding {
    let value: String = run.iter().map(|cell| cell.c).collect();
    let mut count = 0usize;
    let mut last = None;
    for cell in run {
        if last != Some(cell.start) {
            count += 1;
            last = Some(cell.start);
        }
    }
    let why = Why {
        label: "tags",
        confidence: Confidence::High,
        code: "tag_characters",
        detail: format!(
            "{count} invisible tag characters (U+E0020 to U+E007E) spell out hidden text"
        ),
    };
    finish(value.trim().to_string(), span_of(run), vec![why])
}

pub(crate) fn findings(text: &str, options: &Options) -> Vec<Finding> {
    let trace = trace(text, options);
    let cells = &trace.cells;
    let removed = &trace.removed;
    let mut used = vec![false; removed.len()];
    let mut cjk: Option<bool> = None;
    let mut out = Vec::new();
    let mut i = 0;
    while i < cells.len() {
        let start = i;
        if cells[i].flags & TAG != 0 {
            while i < cells.len() && cells[i].flags & TAG != 0 {
                i += 1;
            }
            out.push(tags(&cells[start..i]));
            continue;
        }
        if !is_alnum(cells[i].c) {
            i += 1;
            continue;
        }
        // A word: letters and numbers, with the marks written on them.
        while i < cells.len()
            && (is_alnum(cells[i].c) || is_mark(cells[i].c))
            && cells[i].flags & TAG == 0
        {
            i += 1;
        }
        let word = &cells[start..i];
        let span = span_of(word);
        // Invisible characters strictly inside the word.
        let lo = removed.partition_point(|r| r.at <= span.start);
        let hi = removed.partition_point(|r| r.at < span.end).max(lo);
        let flags = word.iter().fold(0, |all, cell| all | cell.flags);
        if flags & TRICKS == 0 && lo == hi {
            continue;
        }
        let mut reasons = Vec::new();
        if lo < hi {
            used[lo..hi].iter_mut().for_each(|u| *u = true);
            invisible_inside(word, &removed[lo..hi], &mut reasons);
        }
        if flags & STYLED != 0 {
            let cjk = *cjk.get_or_insert_with(|| {
                text.chars()
                    .any(|c| matches!(script(c), HAN | HIRAGANA | KATAKANA | BOPOMOFO | HANGUL))
            });
            styled(text, word, cjk, &mut reasons);
        }
        if flags & SPACED != 0 {
            spaced(text, word, &mut reasons);
        }
        if flags & MIXED != 0 {
            mixed(text, word, &mut reasons);
        }
        if flags & LEET != 0 {
            leet(text, word, &mut reasons);
        }
        if reasons.is_empty() {
            continue;
        }
        let value: String = word.iter().map(|cell| cell.c).collect();
        out.push(finish(value, span, reasons));
    }
    // Tag characters that were not decoded count as invisible ones.
    debug_assert!(removed.iter().all(|r| is_ignorable(r.c) || is_tag(r.c)));
    invisible_alone(removed, &used, &mut out);
    out.sort_by_key(|finding| finding.span.map(|span| (span.start, span.end)));
    out
}
