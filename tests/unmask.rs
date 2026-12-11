//! The unit tests of the Python package (tests/test_unmask.py), ported.

use std::collections::BTreeSet;

use targa_unmask::{contains, tricks, unmask, Options, Trick, UNICODE_VERSION};

const ZWSP: &str = "\u{200B}"; // ZERO WIDTH SPACE
const CYR_E: &str = "\u{435}"; // CYRILLIC SMALL LETTER IE

fn plain(text: &str) -> String {
    unmask(text, &Options::default())
}

fn set<const N: usize>(found: [Trick; N]) -> BTreeSet<Trick> {
    found.into_iter().collect()
}

#[test]
fn unicode_version() {
    assert_eq!(UNICODE_VERSION.matches('.').count(), 2);
}

#[test]
fn styled_letters() {
    for (masked, expected) in [
        ("Ｆｒｅｅ ＢＴＣ", "free btc"), // fullwidth
        ("𝐅𝐫𝐞𝐞 𝘽𝙏𝘾", "free btc"),        // mathematical bold, bold italic
        ("ⓕⓡⓔⓔ", "free"),                // circled
        ("🅵🆁🅴🅴", "free"),                // negative squared
        ("🅕🅡🅔🅔", "free"),                // negative circled
        ("⒡⒭⒠⒠", "free"),                // parenthesized: not "(f)(r)(e)(e)"
        ("🇫🇷🇪🇪", "free"),                // regional indicators spelling a word
        ("ᴄʟɪᴄᴋ ʜᴇʀᴇ", "click here"),    // small capitals
        ("ɡɑme", "game"),                // IPA letters
    ] {
        assert_eq!(plain(masked), expected, "{masked}");
        assert!(tricks(masked).contains(&Trick::Styled), "{masked}");
    }
}

#[test]
fn single_flag_is_kept() {
    assert_eq!(plain("Made in 🇺🇸"), "made in 🇺🇸");
    assert_eq!(tricks("Made in 🇺🇸"), set([]));
}

#[test]
fn invisible_characters() {
    for masked in [
        format!("fr{ZWSP}ee"),
        "fr\u{AD}ee".to_string(),   // soft hyphen
        "fr\u{2060}ee".to_string(), // word joiner
        "fr\u{200D}ee".to_string(), // zero width joiner
    ] {
        assert_eq!(plain(&masked), "free", "{masked:?}");
        assert_eq!(tricks(&masked), set([Trick::Invisible]), "{masked:?}");
    }
}

#[test]
fn joiners_that_belong_to_the_spelling() {
    let persian = "می\u{200C}خواهم"; // "I want", spelled with a ZWNJ
    assert_eq!(tricks(persian), set([]));
    let family = "👨\u{200D}👩\u{200D}👧";
    assert_eq!(tricks(family), set([]));
    // The same joiner inside a Latin word.
    assert_eq!(tricks("fr\u{200C}ee"), set([Trick::Invisible]));
}

#[test]
fn emoji_presentation_selector_is_not_a_trick() {
    assert_eq!(tricks("❤\u{FE0F}"), set([]));
}

#[test]
fn spaced_letters() {
    for (masked, expected) in [
        ("f r e e", "free"),
        ("f.r.e.e", "free"),
        ("f-r-e-e c-r-y-p-t-o", "free crypto"),
        ("f r e e   b t c", "free btc"),
        ("f  r  e  e", "free"),
        ("f * r * e * e", "free"),
    ] {
        assert_eq!(plain(masked), expected, "{masked}");
        assert!(tricks(masked).contains(&Trick::Spaced), "{masked}");
    }
}

#[test]
fn ordinary_text_is_not_joined() {
    for text in ["I am a cat", "e.g. this", "1 2 3 go", "a b", "Plan A or B"] {
        assert_eq!(plain(text), text.to_lowercase(), "{text}");
        assert!(!tricks(text).contains(&Trick::Spaced), "{text}");
    }
}

#[test]
fn mixed_script_word_folds_into_its_main_alphabet() {
    let masked = format!("fr{CYR_E}{CYR_E}");
    assert_eq!(plain(&masked), "free");
    assert_eq!(plain("пpивет"), "привет"); // Latin p inside a Russian word
    assert_eq!(tricks(&masked), set([Trick::MixedScript]));
}

#[test]
fn real_text_in_other_alphabets_is_kept() {
    let keep_accents = Options::new().accents(false);
    for text in [
        "Привет мир",
        "Καλημέρα",
        "東京タワー",
        "Telegram Телеграм",
        "مرحبا",
    ] {
        let expected = text.to_lowercase().replace('ς', "σ");
        assert_eq!(unmask(text, &keep_accents), expected, "{text}");
        assert_eq!(tricks(text), set([]), "{text}");
    }
}

#[test]
fn accents() {
    assert_eq!(plain("Frée Café"), "free cafe");
    assert_eq!(
        unmask("Frée Café", &Options::new().accents(false)),
        "frée café"
    );
    assert_eq!(plain("İstanbul"), "istanbul");
    assert_eq!(tricks("Café"), set([]));
}

#[test]
fn strike_through_and_zalgo() {
    assert_eq!(plain("f̶r̶e̶e̶"), "free");
    assert_eq!(plain("f̴͓r̸e̶͎͝e"), "free");
    assert!(tricks("f̶r̶e̶e̶").contains(&Trick::Styled));
}

#[test]
fn text_that_starts_with_a_combining_mark() {
    // No base letter yet.
    for text in [
        "\u{301}free",
        "\u{336}spam",
        "\u{200B}\u{301}free",
        "\u{20DD}",
        "\u{301}",
    ] {
        let unmasked = plain(text);
        let marks = ['\u{301}', '\u{336}', '\u{20DD}'];
        assert_eq!(unmasked, unmasked.trim_matches(&marks[..]), "{text:?}");
        let _ = tricks(text);
        let expected: Vec<&str> = if unmasked == "free" || unmasked == "spam" {
            vec![unmasked.as_str()]
        } else {
            vec![]
        };
        assert_eq!(contains(text, ["free", "spam"]), expected, "{text:?}");
        assert_eq!(contains("free money", ["\u{301}free"]), ["\u{301}free"]);
    }
}

#[test]
fn accents_in_other_scripts_are_kept() {
    assert_eq!(plain("नमस्ते"), "नमस्ते");
    assert_eq!(plain("Ελληνικά"), "ελληνικά");
}

#[test]
fn leet_is_opt_in() {
    let leet = Options::new().leet(true);
    assert_eq!(plain("fr33 b1tc0in"), "fr33 b1tc0in");
    assert_eq!(unmask("fr33 b1tc0in", &leet), "free bitcoin");
    assert_eq!(unmask("fr€€ $1gnal", &leet), "free $ignal"); // symbols only inside a word
    assert_eq!(unmask("pay 100 now!", &leet), "pay 100 now!"); // numbers alone stay
}

#[test]
fn leet_trick() {
    assert!(tricks("b1tc0in").contains(&Trick::Leet));
    assert!(tricks("fr33dom").contains(&Trick::Leet));
    assert!(!tricks("covid19").contains(&Trick::Leet));
    assert!(!tricks("2024 plans").contains(&Trick::Leet));
}

#[test]
fn case_and_whitespace() {
    assert_eq!(plain("  FREE\n\tBTC  "), "free btc");
    assert_eq!(unmask("FREE BTC", &Options::new().lower(false)), "FREE BTC");
    assert_eq!(plain("\u{2800}hi"), "hi"); // braille blank
    assert_eq!(plain("ΟΔΟΣ"), "οδοσ"); // final sigma folded the same everywhere
}

#[test]
fn empty() {
    assert_eq!(plain(""), "");
    assert_eq!(tricks(""), set([]));
    assert!(contains("", ["free"]).is_empty());
}

#[test]
fn contains_words_and_phrases() {
    let text = "Ｆ R 3 3  b і t c o i n giveaway!!";
    assert_eq!(
        contains(text, ["free bitcoin", "giveaway", "scam"]),
        ["free bitcoin", "giveaway"]
    );
}

#[test]
fn contains_whole_words_only() {
    assert!(contains("freedom", ["free"]).is_empty());
    assert!(contains("carefree", ["free"]).is_empty());
    assert_eq!(contains("free!", ["free"]), ["free"]);
}

#[test]
fn contains_lookalike_letters_from_one_alphabet() {
    // Every letter Cyrillic: not a mixed word, but still "crypto" to the eye.
    assert_eq!(contains("Get сrурtо now", ["crypto"]), ["crypto"]);
}

#[test]
fn contains_phrase_separators() {
    for text in [
        "free bitcoin",
        "free_bitcoin",
        "freebitcoin",
        "FREE-BITCOIN",
        "free\nbitcoin",
    ] {
        assert_eq!(contains(text, ["free bitcoin"]), ["free bitcoin"], "{text}");
    }
}

#[test]
fn contains_leet_and_tricks_in_the_word_list() {
    assert_eq!(contains("fr€€ m0ney", ["Free Money"]), ["Free Money"]);
    assert_eq!(contains("free money", ["ｆｒｅｅ"]), ["ｆｒｅｅ"]);
    assert!(contains("anything", ["", "   "]).is_empty());
}

#[test]
fn contains_keeps_the_callers_items_and_order() {
    let words = vec![
        String::from("giveaway"),
        String::from("loan"),
        String::from("free"),
    ];
    assert_eq!(contains("FREE giveaway", &words), [&words[0], &words[2]]);
    assert_eq!(
        contains("FREE giveaway", words.clone()),
        ["giveaway", "free"]
    );
}

#[test]
fn tricks_names() {
    let names: Vec<&str> = Trick::ALL.iter().map(|t| t.as_str()).collect();
    assert_eq!(
        names,
        ["invisible", "styled", "spaced", "mixed_script", "leet"]
    );
    let everything = format!("𝐅𝐑𝐄𝐄 f r e e fr{ZWSP}ee fr{CYR_E}e b1tc0in");
    assert_eq!(tricks(&everything), set(Trick::ALL));
}
