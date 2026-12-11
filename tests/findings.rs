//! `findings` and the wider rules behind `Options::thorough`: what is
//! reported, how surely, and what is left alone.

use targa_unmask::{findings, findings_with, tricks, unmask, Confidence, Finding, Kind, Options};

use Confidence::{High, Low, Medium};

fn thorough(text: &str) -> String {
    unmask(text, &Options::thorough())
}

/// (label, value, confidence) of every finding.
fn brief(text: &str) -> Vec<(String, String, Confidence)> {
    findings(text)
        .into_iter()
        .map(|f| (f.label, f.value, f.confidence))
        .collect()
}

fn one(text: &str) -> Finding {
    let mut found = findings(text);
    assert_eq!(found.len(), 1, "{text:?}: {found:?}");
    found.remove(0)
}

fn codes(finding: &Finding) -> Vec<&str> {
    finding.reasons.iter().map(|r| r.code.as_str()).collect()
}

/// No finding at all, or nothing above low confidence.
fn quiet(text: &str) -> bool {
    findings(text).iter().all(|f| f.confidence == Low)
}

#[test]
fn a_finding_says_what_where_how_sure_and_why() {
    let text = "win a fr\u{435}e phone";
    let f = one(text);
    assert_eq!(f.kind, Kind::Disguise);
    assert_eq!(f.label, "mixed_script");
    assert_eq!(f.value, "free");
    assert_eq!(f.span.unwrap().slice(text), Some("fr\u{435}e"));
    assert_eq!(f.field, None);
    assert_eq!(f.confidence, High);
    assert_eq!(codes(&f), ["mixed_scripts"]);
    assert_eq!(
        f.reasons[0].detail,
        "Cyrillic е (U+0435) inside a Latin word"
    );
}

#[test]
fn plain_text_has_no_findings() {
    for text in [
        "",
        "free bitcoin",
        "Привет, мир",
        "Γειά σου κόσμε",
        "Բարև աշխարհ",
        "naïve café",
        "日本語のテキスト",
        "covid19 mp3 v1.2.3 $5 5pm 1st 100k",
    ] {
        assert_eq!(findings(text), [], "{text:?}");
    }
}

// --- labels and reason codes ------------------------------------------------------

#[test]
fn every_label_and_reason_code() {
    let cases: [(&str, &str, &str, &str, Confidence); 19] = [
        (
            "fr\u{200B}ee",
            "invisible",
            "invisible_inside_word",
            "free",
            High,
        ),
        (
            "f\u{AD}r\u{AD}e\u{AD}e",
            "invisible",
            "soft_hyphen",
            "free",
            High,
        ),
        ("free\u{200B} ", "invisible", "invisible_character", "", Low),
        ("a \u{202E}b", "invisible", "bidi_override", "", Medium),
        (
            "a \u{200B}\u{200B}\u{2060}\u{200B} b",
            "invisible",
            "invisible_run",
            "",
            Medium,
        ),
        ("ｆｒｅｅ", "styled", "fullwidth_letters", "free", Medium),
        ("𝐟𝐫𝐞𝐞", "styled", "styled_letters", "free", Medium),
        ("🅵🆁🅴🅴", "styled", "enclosed_letters", "free", Medium),
        ("ꜰʀᴇᴇ", "styled", "small_capitals", "free", Medium),
        ("pɑypɑl", "styled", "lookalike_latin_letters", "paypal", Low),
        (
            "f\u{336}r\u{336}e\u{336}e\u{336}",
            "styled",
            "strike_through",
            "free",
            Medium,
        ),
        (
            "f\u{300}\u{301}\u{302}r\u{300}\u{301}\u{302}ee",
            "styled",
            "stacked_marks",
            "free",
            Medium,
        ),
        ("f r e e", "spaced", "spaced_letters", "free", Medium),
        ("f_r_e_e", "spaced", "spaced_letters", "free", High),
        ("fr\u{435}e", "mixed_script", "mixed_scripts", "free", High),
        ("fr33", "leet", "leetspeak", "free", Low),
        ("g1v34w4y", "leet", "leetspeak", "giveaway", Medium),
        (
            "\u{E0066}\u{E0072}\u{E0065}\u{E0065}",
            "tags",
            "tag_characters",
            "free",
            High,
        ),
        (
            "б\u{336}о\u{336}н\u{336}у\u{336}с\u{336}",
            "styled",
            "strike_through",
            "бонус",
            Medium,
        ),
    ];
    for (text, label, code, value, confidence) in cases {
        let f = one(text);
        assert_eq!(
            (f.label.as_str(), codes(&f), f.value.as_str(), f.confidence),
            (label, vec![code], value, confidence),
            "{text:?}"
        );
        let span = f.span.unwrap();
        assert!(span.slice(text).is_some());
    }
}

#[test]
fn details_name_the_characters() {
    let detail = |text: &str| one(text).reasons[0].detail.clone();
    assert_eq!(
        detail("fr\u{200B}ee"),
        "zero-width space (U+200B) inside a word"
    );
    assert_eq!(
        detail("f\u{AD}r\u{AD}e\u{AD}e"),
        "3 soft hyphen (U+00AD) inside a word of 4 letters"
    );
    assert_eq!(
        detail("ｆｒｅｅ"),
        "fullwidth ｆ (U+FF46), ｒ (U+FF52), ｅ (U+FF45) for plain letters"
    );
    assert_eq!(
        detail("f.r-e_e"),
        "4 single characters separated by . (U+002E), - (U+002D), _ (U+005F)"
    );
    assert_eq!(
        detail("f\nr e e"),
        "4 single characters separated by line break (U+000A), space (U+0020)"
    );
    assert_eq!(detail("pαypal"), "Greek α (U+03B1) inside a Latin word");
    assert_eq!(detail("пpивет"), "Latin p (U+0070) inside a Cyrillic word");
    assert_eq!(
        detail("b1tc0in"),
        "1 (U+0031) read as i, 0 (U+0030) read as o"
    );
    assert_eq!(
        detail("x\u{E0066}\u{E0072}\u{E0065}\u{E0065}"),
        "4 invisible tag characters (U+E0020 to U+E007E) spell out hidden text"
    );
}

#[test]
fn several_tricks_in_one_word() {
    // The label is the surest trick; every trick is a reason.
    let f = one("b\u{200B}1tc\u{43E}in");
    assert_eq!(
        (f.label.as_str(), f.value.as_str()),
        ("invisible", "bitcoin")
    );
    assert_eq!(f.confidence, High);
    assert_eq!(
        codes(&f),
        ["invisible_inside_word", "mixed_scripts", "leetspeak"]
    );

    // Two tricks that are each only likely make the finding sure.
    let f = one("ｆ ｒ ｅ ｅ");
    assert_eq!((f.label.as_str(), f.confidence), ("styled", High));
    assert_eq!(codes(&f), ["fullwidth_letters", "spaced_letters"]);
    assert_eq!(one("ｆｒｅｅ").confidence, Medium);
    assert_eq!(one("f r e e").confidence, Medium);

    // A sure trick and a weak one: the sure one names the finding.
    let f = one("fr33d\u{43E}m");
    assert_eq!(
        (f.label.as_str(), f.value.as_str(), f.confidence),
        ("mixed_script", "freedom", High)
    );
}

#[test]
fn one_finding_for_each_word_in_order() {
    let text = "ｆｒｅｅ b1tc0in\u{200B} now, cl\u{456}ck h-e-r-e";
    assert_eq!(
        brief(text),
        [
            ("styled".into(), "free".into(), Medium),
            ("leet".into(), "bitcoin".into(), Low),
            ("invisible".into(), String::new(), Low),
            ("mixed_script".into(), "click".into(), High),
            ("spaced".into(), "here".into(), Medium),
        ]
    );
    let spans: Vec<_> = findings(text)
        .iter()
        .map(|f| f.span.unwrap().slice(text).unwrap().to_string())
        .collect();
    assert_eq!(
        spans,
        ["ｆｒｅｅ", "b1tc0in", "\u{200B}", "cl\u{456}ck", "h-e-r-e"]
    );
}

#[test]
fn findings_with_reports_what_the_options_undo() {
    // The original rule joins three letters; it is reported as weak.
    let found = findings_with("a b c", &Options::default());
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].value.as_str(), found[0].confidence), ("abc", Low));
    // Leetspeak is not undone by default, so it is not a finding.
    assert_eq!(findings_with("b1tc0in", &Options::default()), []);
    let found = findings_with("c0vid19", &Options::new().leet(true));
    assert_eq!(
        (found[0].label.as_str(), found[0].value.as_str()),
        ("leet", "covidig")
    );
    // The value is the word as `unmask` gives it for the same options.
    let options = Options::thorough().lower(false).accents(false);
    let found = findings_with("Ｆrée", &options);
    assert_eq!(found[0].value, "Frée");
    assert_eq!(unmask("Ｆrée", &options), "Frée");
}

// --- (a) letters split by any separator -------------------------------------------

#[test]
fn split_letters_are_joined() {
    for text in [
        "f r e e",
        "f.r.e.e",
        "f-r-e-e",
        "f_r_e_e",
        "f*r*e*e",
        "f·r·e·e",
        "f•r•e•e",
        "f|r|e|e",
        "f/r/e/e",
        "f\nr\ne\ne",
        "f\r\nr\r\ne\r\ne",
        "f\tr\te\te",
        "f\u{A0}r\u{A0}e\u{A0}e",
        "f  r  e  e",
        "f - r - e - e",
        "f . r . e . e",
        "f. r. e. e",
        "f.r-e_e",
        "f-r.e-e",
        "f r\te e",
        "F R E E",
        "F-R-E-E",
        "F_R_E_E",
        "f r 3 3",
    ] {
        assert_eq!(thorough(text), "free", "{text:?}");
        let f = one(text);
        assert_eq!(f.label, "spaced", "{text:?}");
        assert_eq!(f.span.unwrap().slice(text), Some(text));
    }
    // Words stay apart where the gap is wider or of another kind.
    assert_eq!(thorough("f r e e   b i t c o i n"), "free bitcoin");
    assert_eq!(thorough("f r e e\nc o i n s"), "free coins");
    assert_eq!(thorough("f\nr\ne\ne\n\nc\no\ni\nn\ns"), "free coins");
    assert_eq!(thorough("f.r.e.e c.o.i.n.s"), "free coins");
    assert_eq!(thorough("f-r-e-e - c-o-i-n-s"), "free - coins");
    assert_eq!(thorough("U.S.A. f r e e"), "u.s.a. free");
    assert_eq!(thorough("get f r e e coins now"), "get free coins now");
    assert_eq!(thorough("(f r e e)"), "(free)");
    // Other alphabets.
    assert_eq!(thorough("к а з и н о"), "казино");
    assert_eq!(thorough("加 微 信 领 红 包"), "加微信领红包");
}

#[test]
fn ordinary_single_letters_are_not_joined() {
    for text in [
        // Lists and the alphabet.
        "a b c",
        "a b c d",
        "x y z",
        "pick a b c or d",
        "a\nb\nc\nd",
        "a.b.c.d",
        "a_b_c_d",
        // Initials and abbreviations.
        "j. r. r. tolkien",
        "j.r.r. tolkien",
        "u.s.a.",
        "u.s.a",
        "n.a.s.a.",
        "a.s.a.p.",
        "a.k.a.",
        "e.g.",
        "i.e. this",
        "r.s.v.p. by monday",
        // One-letter words: three in a row.
        "и я в кино",
        "a y o",
        "e a o",
        // No vowel: initials, days, sizes.
        "m t w t f",
        "s m l xl",
        "r g b w",
        "b t c",
        // A stutter, repeated letters.
        "b-b-b-b-but",
        "x x x x",
        // Arithmetic and choices.
        "a*x+b*y",
        "y = m x + b",
        "let x = y * 2 + z / 3",
        "2 x 2 x 2 x 2",
        "1 2 3 4 5",
        // Apostrophes and hyphens.
        "l'a d'i",
        "don't e a t",
        "x-ray e-mail t-shirt",
        // Two letters, three letters.
        "s e x",
        "o k",
    ] {
        assert_eq!(thorough(text), text.replace('\n', " "), "{text:?}");
        assert_eq!(findings(text), [], "{text:?}");
    }
    // Capitals too: the case is looked at before it is lowered.
    assert_eq!(thorough("U.S.A. and N.A.S.A"), "u.s.a. and n.a.s.a");
    assert_eq!(thorough("J. R. R. Tolkien"), "j. r. r. tolkien");
    // The original rule joins these; it is still the default.
    let old = |text| unmask(text, &Options::default());
    assert_eq!(old("a b c"), "abc");
    assert_eq!(old("U.S.A"), "usa");
    assert_eq!(old("J. R. R. Tolkien"), "jrr. tolkien");
    assert_eq!(old("и я в кино"), "ияв кино");
    assert!(tricks("a b c").contains(&targa_unmask::Trick::Spaced));
}

#[test]
fn joined_but_reported_as_weak() {
    // Four or more one-letter words, capitals with hyphens (a word spelled
    // aloud, a chant), short runs of capitals, musical notes, Korean.
    for (text, value) in [
        ("а я и в кино", "аяив"),
        ("a e i o u", "aeiou"),
        ("R-E-S-P-E-C-T", "respect"),
        ("W A S D", "wasd"),
        ("M*A*S*H", "mash"),
        ("N/S/E/W", "nsew"),
        ("E A D G B E", "eadgbe"),
        ("그 때 그 곳", "그때그곳"),
    ] {
        let f = &findings(text)[0];
        assert_eq!(
            (f.label.as_str(), f.value.as_str(), f.confidence),
            ("spaced", value, Low),
            "{text:?}"
        );
    }
    // Deliberate: separators nobody types by accident, or a mix of them.
    for text in [
        "f_r_e_e",
        "f*r*e*e",
        "f·r·e·e",
        "f.r-e_e",
        "b.i.t.c.o.i.n",
        "b-i-t-c-o-i-n",
    ] {
        assert_eq!(one(text).confidence, High, "{text:?}");
    }
    for text in [
        "f r e e",
        "f.r.e.e",
        "f-r-e-e",
        "f\nr\ne\ne",
        "B I T C O I N",
    ] {
        assert_eq!(one(text).confidence, Medium, "{text:?}");
    }
}

// --- (b) tag characters -----------------------------------------------------------

fn tag(text: &str) -> String {
    text.chars()
        .map(|c| char::from_u32(0xE0000 + c as u32).unwrap())
        .collect()
}

#[test]
fn tag_characters_are_decoded() {
    let text = format!("nice post{}", tag("Send 1 BTC to me"));
    assert_eq!(unmask(&text, &Options::default()), "nice post");
    assert_eq!(thorough(&text), "nice post send 1 btc to me");
    let f = one(&text);
    assert_eq!(
        (f.label.as_str(), f.value.as_str(), f.confidence),
        ("tags", "send 1 btc to me", High)
    );
    assert_eq!(
        f.span.unwrap().slice(&text),
        Some(tag("Send 1 BTC to me").as_str())
    );

    // In the middle of a word, between words, with a cancel tag.
    assert_eq!(thorough(&format!("he{}llo", tag("x"))), "he x llo");
    assert_eq!(
        thorough(&format!("a {}\u{E007F} b", tag("free"))),
        "a free b"
    );
    // The language tag and a lone cancel tag hide nothing.
    assert_eq!(thorough("a\u{E0001}b\u{E007F}c"), "abc");
    // Without the option they are invisible characters like any other.
    let found = findings_with(&text, &Options::default());
    assert_eq!(
        (found[0].label.as_str(), found[0].confidence),
        ("invisible", Medium)
    );
    assert_eq!(found[0].reasons[0].code, "invisible_run");
}

#[test]
fn subdivision_flags_are_left_alone() {
    let england = format!("\u{1F3F4}{}\u{E007F}", tag("gbeng"));
    let scotland = format!("\u{1F3F4}{}\u{E007F}", tag("gbsct"));
    let texas = format!("\u{1F3F4}{}\u{E007F}", tag("ustx"));
    for flag in [&england, &scotland, &texas] {
        let text = format!("go {flag} go");
        assert_eq!(thorough(&text), "go \u{1F3F4} go");
        assert_eq!(findings(&text), [], "{text:?}");
        assert_eq!(findings_with(&text, &Options::default()), []);
    }
    // Not a flag: no black flag before, no cancel tag after, capitals.
    for text in [
        format!("x{}\u{E007F}", tag("gbeng")),
        format!("\u{1F3F4}{}", tag("gbeng")),
        format!("\u{1F3F4}{}\u{E007F}", tag("FREE")),
        format!("\u{1F3F4}{}\u{E007F}", tag("free money")),
    ] {
        assert_eq!(one(&text).label, "tags", "{text:?}");
    }
}

// --- (c) more fancy letters -------------------------------------------------------

#[test]
fn emoji_and_enclosed_letters() {
    // Already covered by the original steps.
    let old = |text| unmask(text, &Options::default());
    assert_eq!(
        old("ⓕⓡⓔⓔ 🅕🅡🅔🅔 🄵🅁🄴🄴 🅵🆁🅴🅴 ⒡⒭⒠⒠ 🇫🇷🇪🇪"),
        "free free free free free free"
    );
    assert_eq!(
        old("ｆｒｅｅ 𝐟𝐫𝐞𝐞 𝒻𝓇ℯℯ 𝔣𝔯𝔢𝔢 𝕗𝕣𝕖𝕖 ᶠʳᵉᵉ ꜰʀᴇᴇ"),
        "free free free free free free free"
    );
    // New with the option.
    assert_eq!(
        thorough("🆓 🆒 🆕 🆗 🆘 🆙 🆚 🆔 🆎 🆑 🆖"),
        "free cool new ok sos up vs id ab cl ng"
    );
    assert_eq!(thorough("🆓bitcoin"), "free bitcoin");
    assert_eq!(thorough("🇫 🇷 🇪 🇪"), "free");
    assert_eq!(thorough("🇫\u{200B}🇷\u{200B}🇪"), "fre");
    assert_eq!(thorough("🇽"), "x");
    assert_eq!(thorough("❶ ➁ ➌ ⓿ ⓫ ⓵ 🔟"), "1 2 3 0 11 1 10");
    assert_eq!(
        thorough("s❌x p⭕rn ca💲h ©ash p®ofit"),
        "sxx porn cash ©ash profit"
    );
    // Flags, and symbols that are not between two letters, stay.
    assert_eq!(
        thorough("🇺🇸 🇬🇧🇫🇷 ⭕ ❌ © 2026 Acme®"),
        "🇺🇸 🇬🇧🇫🇷 ⭕ ❌ © 2026 acme®"
    );
    assert_eq!(findings("🇺🇸 🇬🇧🇫🇷 ⭕ ❌ © 2026 Acme®"), []);
    // An emoji word is one character: weak on its own.
    assert_eq!(one("🆓").confidence, Low);
    assert_eq!(one("🅰").confidence, Low);
    assert_eq!(one("🅵🆁🅴🅴").confidence, Medium);
    // Fullwidth letters are ordinary in Chinese, Japanese and Korean text.
    assert_eq!(one("ＡＢＣ株式会社").confidence, Low);
    assert_eq!(one("ＡＢＣ company").confidence, Medium);
    assert!(quiet("１２３ ｘ ２"));
}

// --- (d) leetspeak in context -----------------------------------------------------

#[test]
fn leetspeak_is_read_in_context() {
    for (text, plain) in [
        ("fr33", "free"),
        ("FR33", "free"),
        ("Fr33dom", "freedom"),
        ("b1tc0in", "bitcoin"),
        ("h4ck3r5", "hackers"),
        ("pa$$word", "password"),
        ("c@sh", "cash"),
        ("b!tcoin", "bitcoin"),
        ("fr€€", "free"),
        ("1nv3st", "invest"),
        ("s3x", "sex"),
        ("n00b l33t pr0n", "noob leet pron"),
    ] {
        assert_eq!(thorough(text), plain, "{text:?}");
        assert!(findings(text).iter().all(|f| f.label == "leet"));
        assert!(!findings(text).is_empty());
    }
}

#[test]
fn numbers_are_not_leetspeak() {
    for text in [
        // Plain numbers, prices, dates, versions, times, measures.
        "100 1,000 3.14 0.5",
        "$5 $100 5€ €50 £3 100usd 5usd",
        "2026-12-11 12/11/2026 11dec 11th 1st 3rd",
        "v1.2.3 v10 1.0b1 rc1 2.0.0-rc1",
        "5pm 10am 3h 24h 10kg 5km 4k 3d 1080p 10x",
        // Words that end or start with a number.
        "covid19 mp3 web3 gpt4 win11 ps5 top10 area51 iphone15",
        "4chan 9gag 8ball 3d 5star 1password 0day",
        // Numbers with three digits, or a digit that stands for no letter.
        "rtx4090ti a380s h264 x86 base64url sha256sum utf8mb4 b2b p2p",
        // Hexadecimal.
        "c0ffee deadb33f 3fa85f6 0x1f4a9",
        // Mixed case: names and ids.
        "Web3Auth iPhone4S dQw4w9WgXcQ",
        // Links, addresses.
        "bob@example.com https://b1t.ly/x0y www.fr33.example",
        // Everyday names, a season and an episode.
        "w3c i18n l10n a11y h1n1 log4j s01e05",
        // Stand-ins for consonants only.
        "md5sum win7pro",
        // Other alphabets: three o'clock.
        "午後3時 в5часов",
    ] {
        assert_eq!(thorough(text), text.to_lowercase(), "{text:?}");
        assert_eq!(findings(text), [], "{text:?}");
    }
    // `leet(true)` still reads every stand-in, as before.
    assert_eq!(
        unmask("covid19 v1.2.3", &Options::new().leet(true)),
        "covidig vi.2.3"
    );
    assert_eq!(
        unmask("covid19 v1.2.3", &Options::thorough().leet(true)),
        "covidig vi.2.3"
    );
}

#[test]
fn leetspeak_is_sure_only_with_three_stand_ins() {
    assert_eq!(one("fr33").confidence, Low);
    assert_eq!(one("m0ney").confidence, Low);
    assert_eq!(one("b1tc0in").confidence, Low);
    assert_eq!(one("@p4tr1ck_0").confidence, Low);
    assert_eq!(one("g1v34w4y").confidence, Medium);
    assert_eq!(one("b1tc01n5").confidence, Low); // two places: "1" and "01"
    assert_eq!(one("1nv3s7m3n7").confidence, Medium);
    // A user name, a file name, code: never more than weak.
    assert_eq!(one("@g1v34w4y").confidence, Low);
    assert_eq!(one("g1v34w4y.txt").confidence, Low);
    assert_eq!(one("#g1v34w4y").confidence, Low);
}

// --- (e) each alphabet stays as written -------------------------------------------

#[test]
fn words_in_one_alphabet_stay_as_written() {
    // Real words, and whole words of look-alike letters, are not folded: by
    // `unmask` as before, and by the wider options.
    for text in [
        "привет мир",
        "сосна, сор, рост", // all Cyrillic, all letters that look Latin
        "γεια σου κοσμε",
        "ορια", // all Greek, all letters that look Latin
        "հայերեն",
        "русский и english рядом",
    ] {
        assert_eq!(unmask(text, &Options::default()), text);
        assert_eq!(thorough(text), text);
        assert_eq!(findings(text), [], "{text:?}");
        assert!(tricks(text).is_empty());
    }
    // Only a word that mixes alphabets is folded, into its own main one.
    assert_eq!(thorough("fr\u{435}e"), "free");
    assert_eq!(thorough("пpивет"), "привет");
    assert_eq!(thorough("pαypal"), "paypal");
    assert_eq!(one("пpивет").value, "привет");
    assert_eq!(one("пpивет").confidence, High);
}

#[test]
fn ordinary_mixing_is_weak() {
    // A Greek letter as a symbol at the edge of a Latin word.
    assert_eq!(one("cosα").confidence, Low);
    assert_eq!(one("ρgh").confidence, Low);
    // A capitalized Latin name with a Russian case ending.
    assert_eq!(one("в Zoomе").confidence, Low);
    assert_eq!(one("без Telegramа").confidence, Low);
    // Not those: a Greek letter inside, a lower-case word, another ending.
    assert_eq!(one("pαypal").confidence, High);
    assert_eq!(one("fre\u{435}").confidence, High);
    assert_eq!(one("Binanсе").confidence, High);
    // Letters that do not look like one another are not folded at all.
    assert_eq!(findings("μm kΩ Δt sinθ"), []);
}

// --- invisible characters ---------------------------------------------------------

#[test]
fn ordinary_invisible_characters_are_quiet() {
    for text in [
        // Joiners that scripts and emoji need.
        "می\u{200C}خواهم",
        "क्\u{200D}ष",
        "👨\u{200D}👩\u{200D}👧",
        "❤\u{FE0F} 1\u{FE0F}\u{20E3}",
        // Bidi formatting around names and numbers, a byte order mark.
        "\u{2068}Anna\u{2069} joined",
        "قيمة\u{200E}500\u{200F}.",
        "שלום\u{200F}!",
        "\u{FEFF}start",
    ] {
        assert_eq!(findings(text), [], "{text:?}");
    }
    for text in [
        // A zero-width space as a line-break hint in Thai, Khmer, Japanese.
        "กรุงเทพ\u{200B}มหานคร",
        "東京\u{200B}タワー",
        // Soft hyphens where a long word may break.
        "inter\u{AD}nation\u{AD}al",
        // A stray zero-width space at the end of a word.
        "free\u{200B} offer",
    ] {
        let found = findings(text);
        assert!(!found.is_empty() && quiet(text), "{text:?}: {found:?}");
    }
}

#[test]
fn invisible_characters_inside_a_word_are_sure() {
    for text in [
        "fr\u{200B}ee",
        "fr\u{200C}ee",
        "fr\u{200D}ee",
        "fr\u{2060}ee",
        "fr\u{FEFF}ee",
        "fr\u{200E}ee",
        "fr\u{202C}ee",
        "бес\u{200B}платно",
        "555\u{200B}0100",
        "f\u{AD}r\u{AD}e\u{AD}e",
    ] {
        let f = one(text);
        assert_eq!(
            (f.label.as_str(), f.confidence),
            ("invisible", High),
            "{text:?}"
        );
        assert_eq!(f.span.unwrap().slice(text), Some(text));
    }
    // In Arabic or Hindi, a zero-width space inside a word is likely a trick.
    assert_eq!(one("كاز\u{200B}ينو").confidence, Medium);
}

#[cfg(feature = "serde")]
#[test]
fn findings_serialize() {
    let found = findings("fr\u{435}e");
    let json = serde_json::to_string(&found).unwrap();
    assert_eq!(
        json,
        r#"[{"kind":"disguise","label":"mixed_script","value":"free","span":{"start":0,"end":5},"confidence":"high","reasons":[{"code":"mixed_scripts","detail":"Cyrillic е (U+0435) inside a Latin word"}]}]"#
    );
    let back: Vec<Finding> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, found);
}
