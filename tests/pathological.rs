//! Inputs built to make a careless implementation slow or make it panic:
//! very long runs of separators, combining marks, invisible characters and
//! half-finished matches. Each must be handled in time linear in its length.

use std::time::{Duration, Instant};

use targa_unmask::{contains, findings, findings_with, tricks, unmask, unmask_mapped, Options};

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
        (
            "tag characters",
            cycle("\u{E0066}\u{E0072}\u{E0065}\u{E0065}"),
        ),
        ("tag characters and letters", cycle("a\u{E0066}")),
        ("flag tags", cycle("\u{1F3F4}\u{E0067}\u{E0062}\u{E007F}")),
        ("cancel tags", "\u{E007F}".repeat(N)),
        ("squared words", "🆓".repeat(N / 4)),
        ("lone regional indicators", cycle("🇫 ")),
        ("split letters, mixed separators", cycle("a.b-c_d·")),
        ("split letters, one per line", cycle("a\nb\r\n")),
        (
            "split letters, every gap of another kind",
            cycle("a b.c d-e "),
        ),
        ("split letters, growing gaps", cycle("a b  c   d    ")),
        ("split letters and apostrophes", cycle("a'b c ")),
        (
            "the alphabet, spaced",
            cycle("a b c d e f g h i j k l m n o p q r s t u v w x y z "),
        ),
        ("one letter, spaced", cycle("x x ")),
        ("dotted letters", cycle("a.s.a.p. U.S.A. ")),
        ("operators", cycle("a*x+b*y ")),
        ("leet in context", cycle("b1tc0in fr33 mp3 v1.2.3 ")),
        ("one long leet word", cycle("a1b0")),
        ("one long link", format!("https://{}", cycle("a1/b0."))),
        ("soft hyphens in a word", cycle("ab\u{AD}")),
        ("zero-width spaces in a word", cycle("a\u{200B}")),
        (
            "invisible characters between words",
            cycle(" \u{200B}\u{2060}"),
        ),
        ("struck-through Cyrillic", cycle("б\u{336}")),
        (
            "marks on a Thai letter",
            format!("ก{}", cycle("\u{E38}\u{E47}")),
        ),
        (
            "marks and zero-width spaces on a Thai letter",
            format!("ก{}ก", cycle("\u{E38}\u{200B}")),
        ),
        (
            "marks and zero-width spaces on a Latin letter",
            format!("a{}b", cycle("\u{301}\u{200B}")),
        ),
        ("mixed words", cycle("frе\u{435} ")),
        ("a Latin name with endings", cycle("Zoomе ")),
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
        Options::thorough(),
        Options::thorough().leet(true).accents(false).lower(false),
    ];
    for (name, text) in inputs() {
        let start = Instant::now();
        for options in &all {
            let plain = unmask(&text, options);
            let mapped = unmask_mapped(&text, options);
            assert_eq!(mapped.text, plain, "{name}");
            // One span for each end of the text and one for all of it.
            let whole = mapped.original_span(0..plain.len());
            assert!(whole.slice(&text).is_some(), "{name}");
            let _ = mapped.original_span(plain.len() / 2..plain.len());
        }
        let _ = findings_with(&text, &all[0]);
        for finding in findings(&text) {
            assert!(finding.span.is_some_and(|span| span.slice(&text).is_some()));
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
    let thorough = Options::thorough();
    let mut text = String::new();
    for c in (0..=0x10FFFF).filter_map(char::from_u32) {
        for shape in [[Some(c), None, None], [Some('a'), Some(c), Some('b')]] {
            text.clear();
            text.extend(shape.into_iter().flatten());
            let plain = unmask(&text, &options);
            let _ = tricks(&text);
            // The map gives the same text, and spans that fit the original.
            let mapped = unmask_mapped(&text, &options);
            assert_eq!(mapped.text, plain, "{text:?}");
            let span = mapped.original_span(0..plain.len());
            assert!(span.slice(&text).is_some(), "{text:?}");
            let _ = unmask(&text, &thorough);
            for finding in findings(&text) {
                assert!(finding.span.is_some_and(|span| span.slice(&text).is_some()));
            }
        }
    }
    let all: String = (0..=0x10FFFF).filter_map(char::from_u32).collect();
    let _ = unmask(&all, &options);
    let _ = tricks(&all);
    let _ = contains(&all, [all.as_str(), "free"]);
    assert_eq!(unmask_mapped(&all, &options).text, unmask(&all, &options));
    let _ = unmask_mapped(&all, &thorough);
    let _ = findings(&all);
}

#[test]
fn long_texts_with_many_findings_are_handled_in_linear_time() {
    // Every word a finding, with every kind of reason.
    let unit = "fr\u{200B}ee b1tc0in1n fr\u{435}e f_r_e_e ｆｒｅｅ \u{E0066}\u{E0072} \u{200B} ";
    let text = unit.repeat(N / unit.chars().count());
    let start = Instant::now();
    let found = findings(&text);
    assert!(found.len() >= 7 * (N / unit.chars().count()));
    // Asking for the span of every word, one after the other.
    let mapped = unmask_mapped(&text, &Options::thorough());
    let mut at = 0;
    for word in mapped.text.split(' ') {
        let span = mapped.original_span(at..at + word.len());
        assert!(span.slice(&text).is_some());
        at += word.len() + 1;
    }
    let took = start.elapsed();
    assert!(took < BUDGET, "{took:?}");
}
