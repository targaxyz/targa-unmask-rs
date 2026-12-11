//! `unmask_mapped`: the same text as `unmask`, and spans that point at the
//! right bytes of the original.

use serde_json::Value;
use targa_unmask::{findings, findings_with, unmask, unmask_mapped, Options, Span, Unmasked};

fn original<'a>(text: &'a str, unmasked: &Unmasked, needle: &str) -> &'a str {
    let at = unmasked
        .text
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} not in {:?}", unmasked.text));
    unmasked
        .original_span(at..at + needle.len())
        .slice(text)
        .expect("a span on character boundaries")
}

fn all_options() -> [Options; 8] {
    [
        Options::new(),
        Options::new().leet(true),
        Options::new().accents(false),
        Options::new().lower(false),
        Options::new().leet(true).accents(false).lower(false),
        Options::thorough(),
        Options::thorough().leet(true).accents(false),
        Options::thorough().lower(false),
    ]
}

#[test]
fn same_text_as_unmask_for_every_vector() {
    let v: Value = serde_json::from_str(include_str!("vectors.json")).unwrap();
    let rows = v["rows"].as_array().unwrap();
    assert!(rows.len() >= 150);
    for row in rows {
        let s = row["s"].as_str().unwrap();
        for (field, options) in [
            ("plain", Options::new()),
            ("leet", Options::new().leet(true)),
            ("accents", Options::new().accents(false)),
            ("case", Options::new().lower(false)),
        ] {
            let mapped = unmask_mapped(s, &options);
            assert_eq!(
                mapped.text,
                row[field].as_str().unwrap(),
                "{field} of {s:?}"
            );
            assert_eq!(mapped.text, unmask(s, &options));
            check_spans(s, &mapped);
        }
    }
}

/// What holds for the map of any text.
fn check_spans(text: &str, unmasked: &Unmasked) {
    let plain = &unmasked.text;
    let whole = unmasked.original_span(0..plain.len());
    assert!(whole.slice(text).is_some(), "{whole:?} in {text:?}");
    let bounds: Vec<usize> = plain
        .char_indices()
        .map(|(i, _)| i)
        .chain([plain.len()])
        .collect();
    // Every character on its own, every prefix and every suffix.
    for (k, &at) in bounds.iter().enumerate() {
        let next = bounds.get(k + 1).copied().unwrap_or(at);
        for range in [at..next, 0..at, at..plain.len(), at..at] {
            let span = unmasked.original_span(range.clone());
            assert!(
                span.slice(text).is_some(),
                "{span:?} of {range:?} in {text:?}"
            );
            assert!(whole.start <= span.start && span.end <= whole.end.max(span.start));
            // (A space that unmasking added, to set hidden text or an emoji
            // word apart, stands for no bytes: its span is empty.)
            assert!(span.is_empty() || !range.is_empty());
        }
    }
    // Ranges that fit no character boundary, or nothing at all.
    for (start, end) in [
        (1, 2),
        (0, usize::MAX),
        (usize::MAX, 0),
        (plain.len(), plain.len() + 9),
    ] {
        let span = unmasked.original_span(start..end);
        assert!(span.slice(text).is_some());
    }
}

#[test]
fn multi_byte_characters() {
    let text = "日本語 ｆｒｅｅ 😀 Ｍoney";
    let unmasked = unmask_mapped(text, &Options::default());
    assert_eq!(unmasked.text, "日本語 free 😀 money");
    assert_eq!(original(text, &unmasked, "free"), "ｆｒｅｅ");
    assert_eq!(original(text, &unmasked, "😀"), "😀");
    assert_eq!(original(text, &unmasked, "money"), "Ｍoney");
    assert_eq!(original(text, &unmasked, "本"), "本");
    assert_eq!(
        unmasked.original_span(0..unmasked.text.len()),
        Span::new(0, text.len())
    );
}

#[test]
fn removed_characters() {
    // Invisible characters, separators inside a spaced-out word, marks.
    let text = "a fr\u{200B}e\u{200D}e, f . r . e . e and f\u{336}r\u{336}e\u{336}e\u{336}!";
    let unmasked = unmask_mapped(text, &Options::default());
    assert_eq!(unmasked.text, "a free, free and free!");
    assert_eq!(original(text, &unmasked, "free,"), "fr\u{200B}e\u{200D}e,");
    assert_eq!(original(text, &unmasked, " free "), " f . r . e . e ");
    // The strike-through after the last letter belongs to the word.
    assert_eq!(
        original(text, &unmasked, "free!"),
        "f\u{336}r\u{336}e\u{336}e\u{336}!"
    );
    // One letter of the spaced-out word: just that letter.
    let at = unmasked.text.find(" free ").unwrap() + 2;
    assert_eq!(unmasked.original_span(at..at + 1).slice(text), Some("r"));

    // Invisible characters at the edge of a word are not part of it.
    let text = "\u{200B}free\u{200B} \u{FEFF}";
    let unmasked = unmask_mapped(text, &Options::default());
    assert_eq!(unmasked.text, "free");
    assert_eq!(unmasked.original_span(0..4).slice(text), Some("free"));

    // Whitespace: a run becomes one space that stands for the whole run.
    let text = "  a \t\n b  ";
    let unmasked = unmask_mapped(text, &Options::default());
    assert_eq!(unmasked.text, "a b");
    assert_eq!(unmasked.original_span(1..2).slice(text), Some(" \t\n "));
    assert_eq!(unmasked.original_span(0..3).slice(text), Some("a \t\n b"));
}

#[test]
fn one_character_becomes_several() {
    let text = "ﬁne ǆem \u{FDFA} İ 🆓";
    let unmasked = unmask_mapped(text, &Options::thorough());
    assert_eq!(unmasked.text, "fine dzem صلى الله عليه وسلم i free");
    assert_eq!(original(text, &unmasked, "fi"), "ﬁ");
    assert_eq!(original(text, &unmasked, "i"), "ﬁ");
    assert_eq!(original(text, &unmasked, "dz"), "ǆ");
    assert_eq!(original(text, &unmasked, "z"), "ǆ");
    assert_eq!(original(text, &unmasked, "الله"), "\u{FDFA}");
    assert_eq!(original(text, &unmasked, " i "), " İ ");
    assert_eq!(original(text, &unmasked, "re"), "🆓");
}

#[test]
fn several_characters_become_one() {
    // A letter and its combining accent, kept and composed.
    let text = "cafe\u{301} αʹ \u{1112}\u{1161}\u{11AB}";
    let unmasked = unmask_mapped(text, &Options::new().accents(false));
    assert_eq!(unmasked.text, "café αʹ 한");
    assert_eq!(original(text, &unmasked, "é"), "e\u{301}");
    assert_eq!(original(text, &unmasked, "한"), "\u{1112}\u{1161}\u{11AB}");

    // Dropped: the accent's bytes stay with its letter.
    let unmasked = unmask_mapped(text, &Options::new());
    assert_eq!(unmasked.text, "cafe αʹ 한");
    assert_eq!(original(text, &unmasked, "e "), "e\u{301} ");
    assert_eq!(original(text, &unmasked, "cafe"), "cafe\u{301}");

    // Marks that change places when they are put in canonical order.
    let text = "α\u{301}\u{316}β";
    let unmasked = unmask_mapped(text, &Options::new());
    assert_eq!(unmasked.text, "ά\u{316}β");
    assert_eq!(original(text, &unmasked, "ά"), "α\u{301}");
    assert_eq!(original(text, &unmasked, "\u{316}"), "\u{316}");
    assert_eq!(original(text, &unmasked, "ά\u{316}"), "α\u{301}\u{316}");
}

#[test]
fn hidden_tag_text_points_at_the_tags() {
    let text = "hi\u{E0066}\u{E0072}\u{E0065}\u{E0065} there";
    let unmasked = unmask_mapped(text, &Options::thorough());
    assert_eq!(unmasked.text, "hi free there");
    assert_eq!(
        original(text, &unmasked, "free"),
        "\u{E0066}\u{E0072}\u{E0065}\u{E0065}"
    );
    assert_eq!(original(text, &unmasked, "there"), "there");
}

#[test]
fn empty_and_blank_text() {
    for text in ["", " ", "\u{200B}", "\u{301}", "\u{E0020}"] {
        for options in all_options() {
            let unmasked = unmask_mapped(text, &options);
            assert_eq!(unmasked.text, unmask(text, &options));
            check_spans(text, &unmasked);
            assert!(unmasked.original_span(0..0).is_empty());
        }
    }
}

/// A small generator, so the test needs no dependency and always runs the
/// same texts.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n
    }
}

/// Characters that exercise every step: letters of several alphabets,
/// stand-ins, separators, invisible characters, marks that reorder and
/// compose, characters that expand, tags, emoji.
const ALPHABET: &str = "aaeefrFRIoxyz013345789 \t\n   ..--__**··||//\\~+,;:'’!@$€#=()\
    \u{200B}\u{200C}\u{200D}\u{2060}\u{AD}\u{FEFF}\u{200E}\u{202E}\u{2068}\u{2069}\u{34F}\u{3164}\u{180E}\
    \u{FE0F}\u{E0101}\u{2800}\u{A0}\u{3000}\u{2028}\
    \u{300}\u{301}\u{316}\u{323}\u{334}\u{336}\u{338}\u{20DD}\u{20E3}\u{5B0}\u{5BC}\u{E38}\u{E47}\u{64E}\u{651}\u{345}\u{F71}\u{F72}\
    éÉàñçßẞİıǆǅﬁﬃſµΩKÅªº²①❶ⓐⒶ🅐🅰🄰⒜🆓🆗🔟ℹⅣ½№™©®⭕❌💲\
    ｆｒｅｅＦ１ａ𝐟𝐫𝐞𝓮𝔽ᴀʙꜰɪɑəᵃᵇˢᵗ\
    аеорсухіАЕёйΑαάεοσςΣωιν᾿ΐͅաօհ\
    אבשمیکهلاक्षরয়กรนเ한\u{1100}\u{1161}\u{11A8}\u{1112}\u{11AB}日本語アｱﾞ・\
    \u{9C7}\u{9BE}\u{958}\u{F73}\u{FDFA}\
    \u{E0020}\u{E0066}\u{E0072}\u{E0065}\u{E007F}\u{E0001}\u{1F3F4}\
    🇫🇷🇪🇺🇸🇽👨👩😀❤👍🏽";

#[test]
fn random_texts_map_like_unmask() {
    let alphabet: Vec<char> = ALPHABET.chars().collect();
    let mut random = Random(0x7A26_A001);
    let mut text = String::new();
    for round in 0..60_000 {
        text.clear();
        let len = 1 + random.below(if round % 10 == 0 { 40 } else { 12 });
        // Mostly a few characters over and over: runs and patterns.
        let few: Vec<char> = (0..1 + random.below(5))
            .map(|_| alphabet[random.below(alphabet.len())])
            .collect();
        for _ in 0..len {
            text.push(if random.below(4) == 0 {
                alphabet[random.below(alphabet.len())]
            } else {
                few[random.below(few.len())]
            });
        }
        let options = all_options()[round % 8];
        let unmasked = unmask_mapped(&text, &options);
        assert_eq!(
            unmasked.text,
            unmask(&text, &options),
            "{text:?} with {options:?}"
        );
        check_spans(&text, &unmasked);
        // The options added later change nothing unless they are switched on.
        let original_only = Options {
            leet: options.leet,
            accents: options.accents,
            lower: options.lower,
            ..Options::new()
        };
        if original_only == options {
            // `unmask` took the original steps: the two ways agree.
            assert_eq!(unmask_mapped(&text, &original_only).text, unmasked.text);
        }
        for found in [findings(&text), findings_with(&text, &options)] {
            for f in &found {
                let span = f.span.expect("a span");
                assert!(span.slice(&text).is_some(), "{f:?} in {text:?}");
                assert!(!f.reasons.is_empty());
            }
        }
        let plain = unmask(&text, &options);
        for f in findings_with(&text, &options) {
            assert!(
                plain.contains(&f.value),
                "{f:?}: not in {plain:?} from {text:?}"
            );
        }
    }
}
