//! Inputs built to make a careless implementation slow or make it panic:
//! very long runs of separators, combining marks, invisible characters and
//! half-finished matches. Each must be handled in time linear in its length.

use std::time::{Duration, Instant};

use targa_unmask::{contains, tricks, unmask, Options};

/// Characters per input. A quadratic step would need about 10^11 operations.
const N: usize = 300_000;
/// Far more than a linear pass needs (well under a second), far less than a
/// quadratic one would take.
const BUDGET: Duration = Duration::from_secs(10);

const WORDS: [&str; 6] = [
    "free",
    "free bitcoin",
    "a a a a a a a a a a a a a a a a",
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab",
    "a b a b a b a b a b a b a b a b c",
    "s $ s $ s $ s $ s $ s $ s $ s $ x",
];

fn inputs() -> Vec<(&'static str, String)> {
    let cycle = |unit: &str| unit.chars().cycle().take(N).collect::<String>();
    vec![
        ("spaces", " ".repeat(N)),
        ("separators", cycle(".-_*·•|/\\~+ ")),
        ("separators after a letter", format!("a{}b", "-".repeat(N))),
        ("spaced letters", cycle("a b ")),
        ("spaced letters, long separators", cycle("a - b - ")),
        ("spaced letters, changing separators", cycle("a.b-c d_e*")),
        ("spaced digits", cycle("1 2 ")),
        (
            "spaced run that ends inside a word",
            format!("{}bc", cycle("a ")),
        ),
        ("letters", "a".repeat(N)),
        ("almost the word", cycle("fre ")),
        ("stand-ins", cycle("$5s ")),
        ("stand-ins and gaps", cycle("s$ $s ")),
        ("combining marks", "\u{301}".repeat(N)),
        ("marks on one letter", format!("a{}", "\u{301}".repeat(N))),
        ("marks out of order", cycle("\u{301}\u{316}\u{334}\u{20DD}")),
        (
            "marks on a Greek letter",
            format!("α{}", cycle("\u{301}\u{316}")),
        ),
        ("zalgo", cycle("a\u{301}\u{316}\u{334}")),
        ("zero-width spaces", "\u{200B}".repeat(N)),
        ("joiners", "\u{200D}".repeat(N)),
        (
            "joiners after a letter",
            format!("a{}", cycle("\u{200C}\u{200D}")),
        ),
        (
            "joiners and marks",
            format!("م{}", cycle("\u{200C}\u{64E}\u{200D}")),
        ),
        ("emoji joiners", cycle("👨\u{200D}")),
        ("variation selectors", cycle("❤\u{FE0F}\u{E0101}")),
        ("bidi controls", cycle("\u{202E}\u{202D}\u{2066}\u{2069}")),
        ("braille blanks", "\u{2800}".repeat(N)),
        ("regional indicators", "🇫".repeat(N)),
        ("enclosed letters", cycle("🅵⒡ⓕ🄵")),
        ("fullwidth", cycle("ｆｒｅｅ　")),
        ("ligatures that expand", "\u{FDFA}".repeat(N / 10)),
        ("mixed alphabets", cycle("aаαaа")),
        ("mixed alphabets, short words", cycle("aа ")),
        ("leet", cycle("a1")),
        ("leet symbols", cycle("@$!|€")),
        ("sigmas", cycle("Σς'")),
        ("dotted capital i", "İ".repeat(N)),
        ("hangul", cycle("한\u{1100}\u{1161}\u{11A8}")),
        (
            "everything",
            cycle("Ｆ R 3 3\u{200B}  b і t c o i n 🅵\u{336} f.r.e.e "),
        ),
    ]
}

#[test]
fn long_inputs_are_handled_in_linear_time() {
    let all = [
        Options::new(),
        Options::new().leet(true),
        Options::new().accents(false),
        Options::new().lower(false),
    ];
    for (name, text) in inputs() {
        let start = Instant::now();
        for options in &all {
            let _ = unmask(&text, options);
        }
        let _ = tricks(&text);
        let _ = contains(&text, WORDS);
        let took = start.elapsed();
        assert!(took < BUDGET, "{name}: {took:?} for {} bytes", text.len());
    }
}

#[test]
fn long_words_are_handled_in_linear_time() {
    // The word list is input too: a long phrase against a long text.
    let text = "a ".repeat(2_000);
    let phrase = format!("{}b", "a ".repeat(2_000));
    let start = Instant::now();
    assert!(contains(&text, [phrase.as_str()]).is_empty());
    assert_eq!(contains(&text, [text.as_str()]), [text.as_str()]);
    let took = start.elapsed();
    assert!(took < BUDGET, "{took:?}");
}

#[test]
fn every_character_alone_and_in_pairs_with_a_letter() {
    // No panic, whatever the character: unassigned, private use, the last one.
    let options = Options::new().leet(true);
    let mut text = String::new();
    for c in (0..=0x10FFFF).filter_map(char::from_u32) {
        for shape in [[Some(c), None, None], [Some('a'), Some(c), Some('b')]] {
            text.clear();
            text.extend(shape.into_iter().flatten());
            let _ = unmask(&text, &options);
            let _ = tricks(&text);
        }
    }
    let all: String = (0..=0x10FFFF).filter_map(char::from_u32).collect();
    let _ = unmask(&all, &options);
    let _ = tricks(&all);
    let _ = contains(&all, [all.as_str(), "free"]);
}
