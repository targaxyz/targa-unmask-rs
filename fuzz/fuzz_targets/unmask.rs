//! Every entry point on arbitrary text: no panic, and the promises that hold
//! for any input.
//!
//!     cargo +nightly fuzz run unmask -- -max_total_time=60

#![no_main]

use libfuzzer_sys::fuzz_target;
use targa_unmask::{
    contains, findings, findings_with, tricks, unmask, unmask_mapped, Kind, Options, Trick,
};

fuzz_target!(|input: (&str, &str, u8)| {
    let (text, word, switches) = input;
    let on = |bit: u8| switches & (1 << bit) != 0;
    let original = Options::new().leet(on(0)).accents(on(1)).lower(on(2));
    let options = original
        .split_letters(on(3))
        .tags(on(4))
        .emoji_letters(on(5))
        .leet_in_context(on(6))
        .strike_through(on(7));

    let plain = unmask(text, &options);
    // Whitespace is collapsed: none at the ends, never two spaces in a row.
    assert_eq!(plain.trim(), plain);
    assert!(!plain.contains("  "));

    // The map gives the same text as `unmask`, by the original steps and by
    // the newer ones, and every span fits the original.
    for options in [&original, &options] {
        let mapped = unmask_mapped(text, options);
        assert_eq!(mapped.text, unmask(text, options), "{text:?} {options:?}");
        let len = mapped.text.len();
        let whole = mapped.original_span(0..len);
        assert!(whole.slice(text).is_some());
        let mut bounds: Vec<usize> = mapped.text.char_indices().map(|(i, _)| i).collect();
        bounds.push(len);
        for pair in bounds.windows(2) {
            for range in [pair[0]..pair[1], 0..pair[1], pair[0]..len, pair[0]..pair[0]] {
                let span = mapped.original_span(range.clone());
                assert!(
                    span.slice(text).is_some(),
                    "{span:?} of {range:?} in {text:?}"
                );
                assert!(whole.start <= span.start && span.end <= whole.end.max(span.start));
            }
        }
        // Any range at all, on a character boundary or not.
        let a = usize::from(switches) % (len + 2);
        let b = word.len() % (len + 3);
        assert!(mapped.original_span(a..b).slice(text).is_some());
    }

    // Findings: a span that fits, a value that is in the unmasked text, a
    // reason, in the order of the text.
    for (found, plain) in [
        (findings(text), unmask(text, &Options::thorough())),
        (findings_with(text, &options), plain.clone()),
    ] {
        for finding in &found {
            assert_eq!(finding.kind, Kind::Disguise);
            let span = finding.span.expect("a span");
            assert!(span.slice(text).is_some(), "{finding:?} in {text:?}");
            assert!(plain.contains(&finding.value), "{finding:?} in {text:?}");
            assert!(!finding.reasons.is_empty());
        }
        assert!(found.windows(2).all(|pair| pair[0].span <= pair[1].span));
    }
    if text.is_ascii() {
        assert!(findings(text)
            .iter()
            .all(|f| matches!(f.label.as_str(), "spaced" | "leet")));
    }

    let found = tricks(text);
    assert!(found.iter().all(|trick| Trick::ALL.contains(trick)));
    if text.is_ascii() {
        assert!(!found.contains(&Trick::Invisible));
        assert!(!found.contains(&Trick::Styled));
        assert!(!found.contains(&Trick::MixedScript));
    }

    // Words come back as passed, in order, and only if something is left of them.
    let words = [word, text, "free"];
    let hits = contains(text, words);
    let mut rest = words.iter();
    for hit in &hits {
        assert!(rest.any(|w| w == hit));
        assert!(!unmask(hit, &Options::default()).is_empty());
    }
    // A text contains itself when it starts and ends with a letter or number.
    let default = unmask(text, &Options::default());
    let edge = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    if edge(default.chars().next()) && edge(default.chars().last()) {
        assert!(hits.contains(&text), "{text:?} does not contain itself");
    }
});
