//! Every entry point on arbitrary text: no panic, and the promises that hold
//! for any input.
//!
//!     cargo +nightly fuzz run unmask -- -max_total_time=60

#![no_main]

use libfuzzer_sys::fuzz_target;
use targa_unmask::{contains, tricks, unmask, Options, Trick};

fuzz_target!(|input: (&str, &str, bool, bool, bool)| {
    let (text, word, leet, accents, lower) = input;
    let options = Options::new().leet(leet).accents(accents).lower(lower);

    let plain = unmask(text, &options);
    // Whitespace is collapsed: none at the ends, never two spaces in a row.
    assert_eq!(plain.trim(), plain);
    assert!(!plain.contains("  "));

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
