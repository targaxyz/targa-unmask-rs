//! Undo the text tricks that hide words from spam filters.
//!
//! Spammers write "ｆｒｅｅ", "f r e e", "fr\u{200B}ee" (with a zero-width
//! space), "frее" (with Cyrillic "е") or "fr33" so a keyword filter does not
//! see "free". [`unmask`] turns all of these back into plain text for
//! matching, [`contains`] looks for words in it, and [`tricks`] says which
//! tricks were used.
//!
//! ```
//! use targa_unmask::{contains, tricks, unmask, Options, Trick};
//!
//! // Fullwidth "Ｆ", leetspeak "3 3", a Cyrillic "і", letters spaced out.
//! let msg = "Ｆ R 3 3  b і t c o i n   g i v e a w a y";
//!
//! assert_eq!(unmask(msg, &Options::default()), "fr33 bitcoin giveaway");
//! assert_eq!(unmask(msg, &Options::new().leet(true)), "free bitcoin giveaway");
//! assert_eq!(
//!     contains(msg, ["free bitcoin", "giveaway", "loan"]),
//!     ["free bitcoin", "giveaway"],
//! );
//! assert!(tricks(msg).into_iter().eq([Trick::Styled, Trick::Spaced, Trick::MixedScript]));
//! ```
//!
//! This is the Rust port of the Python package `targa-unmask`; both give the
//! same answers. Every function runs in time linear in the length of the text
//! (for [`contains`], times the length of each word) and never panics.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeSet;
use std::fmt;

mod chars;
mod matcher;
mod steps;
mod tables;

/// Unicode version of the bundled script and confusables data.
///
/// ```
/// assert_eq!(targa_unmask::UNICODE_VERSION.split('.').count(), 3);
/// ```
pub const UNICODE_VERSION: &str = tables::UNICODE_VERSION;

/// What [`unmask`] does beyond its fixed steps.
///
/// The default reads leetspeak as written, drops accents and lower-cases:
///
/// ```
/// use targa_unmask::{unmask, Options};
///
/// let options = Options::default();
/// assert_eq!(options, Options { leet: false, accents: true, lower: true });
/// assert_eq!(unmask("Fr33 Café", &options), "fr33 cafe");
///
/// let options = Options::new().leet(true).accents(false).lower(false);
/// assert_eq!(unmask("Fr33 Café", &options), "Free Café");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Options {
    /// Read digits and symbols inside words as letters ("fr33" becomes
    /// "free"). Off by default because it also changes ordinary words with
    /// digits ("covid19" becomes "covidig"); [`contains`] handles leetspeak
    /// without it.
    pub leet: bool,
    /// Drop accents and other marks on Latin letters ("frée" becomes "free").
    /// On by default. Marks in other scripts are part of the spelling and are
    /// always kept.
    pub accents: bool,
    /// Lower-case the text. On by default. When off, case is kept and the
    /// folding of mixed alphabets, which works on lower-case letters, is
    /// skipped.
    pub lower: bool,
}

impl Options {
    /// The default options: `leet` off, `accents` on, `lower` on.
    ///
    /// ```
    /// use targa_unmask::Options;
    ///
    /// assert_eq!(Options::new(), Options::default());
    /// ```
    #[must_use]
    pub const fn new() -> Self {
        Self {
            leet: false,
            accents: true,
            lower: true,
        }
    }

    /// Set [`leet`](Self::leet): read digits and symbols inside words as letters.
    ///
    /// ```
    /// use targa_unmask::{unmask, Options};
    ///
    /// assert_eq!(unmask("fr33 b1tc0in", &Options::new()), "fr33 b1tc0in");
    /// assert_eq!(unmask("fr33 b1tc0in", &Options::new().leet(true)), "free bitcoin");
    /// ```
    #[must_use]
    pub const fn leet(mut self, leet: bool) -> Self {
        self.leet = leet;
        self
    }

    /// Set [`accents`](Self::accents): drop accents on Latin letters.
    ///
    /// ```
    /// use targa_unmask::{unmask, Options};
    ///
    /// assert_eq!(unmask("Frée Café", &Options::new()), "free cafe");
    /// assert_eq!(unmask("Frée Café", &Options::new().accents(false)), "frée café");
    /// ```
    #[must_use]
    pub const fn accents(mut self, accents: bool) -> Self {
        self.accents = accents;
        self
    }

    /// Set [`lower`](Self::lower): lower-case the text and fold mixed alphabets.
    ///
    /// ```
    /// use targa_unmask::{unmask, Options};
    ///
    /// assert_eq!(unmask("ＦＲＥＥ BTC", &Options::new()), "free btc");
    /// assert_eq!(unmask("ＦＲＥＥ BTC", &Options::new().lower(false)), "FREE BTC");
    /// ```
    #[must_use]
    pub const fn lower(mut self, lower: bool) -> Self {
        self.lower = lower;
        self
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::new()
    }
}

/// A trick that hides a word, as reported by [`tricks`].
///
/// ```
/// use targa_unmask::{tricks, Trick};
///
/// let found = tricks("fr33dom for 𝐟𝐫𝐞𝐞");
/// assert!(found.contains(&Trick::Leet));
/// assert!(found.contains(&Trick::Styled));
/// assert_eq!(Trick::MixedScript.to_string(), "mixed_script");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Trick {
    /// Zero-width or other invisible characters, except joiners that Persian,
    /// Hindi and similar scripts or emoji sequences need.
    Invisible,
    /// Fullwidth, mathematical, enclosed, small-capital or emoji letters, and
    /// letters with a strike-through or a stack of three or more marks.
    Styled,
    /// A word spelled out letter by letter: "f r e e", "f.r.e.e".
    Spaced,
    /// A word that mixes look-alike alphabets, such as Latin and Cyrillic.
    MixedScript,
    /// Digits or symbols standing in for letters between two letters:
    /// "fr33dom", "b1tc0in".
    Leet,
}

impl Trick {
    /// Every trick [`tricks`] can return.
    ///
    /// ```
    /// use targa_unmask::{tricks, Trick};
    ///
    /// let everything = "𝐅𝐑𝐄𝐄 f r e e fr\u{200B}ee fr\u{435}e b1tc0in";
    /// assert!(tricks(everything).into_iter().eq(Trick::ALL));
    /// ```
    pub const ALL: [Trick; 5] = [
        Trick::Invisible,
        Trick::Styled,
        Trick::Spaced,
        Trick::MixedScript,
        Trick::Leet,
    ];

    /// The name of the trick, the same as in the Python and JavaScript
    /// packages: `"invisible"`, `"styled"`, `"spaced"`, `"mixed_script"`,
    /// `"leet"`.
    ///
    /// ```
    /// use targa_unmask::Trick;
    ///
    /// assert_eq!(Trick::Invisible.as_str(), "invisible");
    /// assert_eq!(Trick::MixedScript.as_str(), "mixed_script");
    /// ```
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Trick::Invisible => "invisible",
            Trick::Styled => "styled",
            Trick::Spaced => "spaced",
            Trick::MixedScript => "mixed_script",
            Trick::Leet => "leet",
        }
    }
}

impl fmt::Display for Trick {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Plain text for matching, with the tricks that hide words undone.
///
/// In order: invisible characters (zero-width spaces, soft hyphens, bidi
/// controls) are removed; fullwidth, mathematical, circled, squared and other
/// styled letters become plain ones; the text is lower-cased; accents on
/// Latin letters are dropped; letters spaced out with the same separator
/// ("f r e e", "f.r.e.e") are joined; inside one word that mixes look-alike
/// alphabets, the odd letters are folded into the word's main alphabet
/// ("frее" with Cyrillic "е" becomes "free"); runs of whitespace become one
/// space.
///
/// See [`Options`] for leetspeak, accents and case. The result is for
/// matching, not for display.
///
/// ```
/// use targa_unmask::{unmask, Options};
///
/// let options = Options::default();
/// assert_eq!(unmask("ｆｒｅｅ", &options), "free"); // fullwidth
/// assert_eq!(unmask("🅵🆁🅴🅴", &options), "free"); // squared
/// assert_eq!(unmask("fr\u{200B}ee", &options), "free"); // zero-width space
/// assert_eq!(unmask("f.r.e.e", &options), "free"); // spaced out
/// assert_eq!(unmask("fr\u{435}\u{435}", &options), "free"); // Cyrillic "е"
/// assert_eq!(unmask("f̶r̶e̶e̶", &options), "free"); // strike-through
/// assert_eq!(unmask("Привет,  мир", &options), "привет, мир"); // real text is kept
/// ```
#[must_use]
pub fn unmask(text: &str, options: &Options) -> String {
    steps::collapse_spaces(&unmask_chars(text, options))
}

fn unmask_chars(text: &str, options: &Options) -> Vec<char> {
    let (text, _) = steps::steps(text, options.accents, options.lower);
    if options.leet {
        steps::unleet(&text)
    } else {
        text
    }
}

/// Which tricks `text` uses.
///
/// The set iterates in the order of [`Trick::ALL`].
///
/// ```
/// use targa_unmask::{tricks, Trick};
///
/// assert!(tricks("free bitcoin").is_empty());
/// assert!(tricks("fr\u{200B}ee").into_iter().eq([Trick::Invisible]));
/// assert!(tricks("f r e e b1tc0in").into_iter().eq([Trick::Spaced, Trick::Leet]));
///
/// // Ordinary writing is not a trick: accents, a flag, a Persian joiner.
/// assert!(tricks("Café 🇺🇸 می\u{200C}خواهم covid19").is_empty());
/// ```
#[must_use]
pub fn tricks(text: &str) -> BTreeSet<Trick> {
    let (text, found) = steps::steps(text, true, true);
    let mut out: BTreeSet<Trick> = Trick::ALL.into_iter().filter(|&t| found.has(t)).collect();
    if steps::has_leet_inside(&text) {
        out.insert(Trick::Leet);
    }
    out
}

/// The `words` (or phrases) found in `text` once its tricks are undone.
///
/// Matches whole words, ignoring case, accents, invisible characters, styled
/// and spaced-out letters, look-alike letters from other alphabets and
/// leetspeak ("fr33", "fr€€"). Words of a phrase may be joined or separated
/// by anything that is not a letter or a number. Returns the words found, as
/// you passed them, in your order.
///
/// ```
/// use targa_unmask::contains;
///
/// let blocked = ["free crypto", "airdrop", "dm me"];
/// assert_eq!(contains("FR33 сrурtо, DM-me!", blocked), ["free crypto", "dm me"]);
///
/// // Whole words only.
/// assert!(contains("freedom", ["free"]).is_empty());
///
/// // Any iterator of string-like items works; you get your items back.
/// let words = vec![String::from("giveaway")];
/// assert_eq!(contains("g-i-v-e-a-w-a-y", &words), [&words[0]]);
/// ```
#[must_use]
pub fn contains<I>(text: &str, words: I) -> Vec<I::Item>
where
    I: IntoIterator,
    I::Item: AsRef<str>,
{
    let options = Options::default();
    let plain: Vec<char> = unmask(text, &options).chars().collect();
    words
        .into_iter()
        .filter(|word| {
            matcher::Pattern::new(&unmask(word.as_ref(), &options))
                .is_some_and(|pattern| pattern.is_in(&plain))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    //! src/tables.rs is generated from data/data.json: check it was regenerated.

    use serde_json::Value;

    use crate::chars::{is_ignorable, latin_letter, script};
    use crate::tables;

    fn data() -> Value {
        serde_json::from_str(include_str!("../data/data.json")).expect("data.json is valid JSON")
    }

    fn entries(data: &Value, key: &str) -> Vec<(u32, u32, u32)> {
        let hex = |s: &str| u32::from_str_radix(s, 16).expect("hex");
        data[key]
            .as_str()
            .expect("packed string")
            .split(',')
            .map(|entry| {
                let (span, value) = entry.split_once(':').unwrap_or((entry, "0"));
                let (lo, hi) = span.split_once('-').unwrap_or((span, span));
                (hex(lo), hex(hi), hex(value))
            })
            .collect()
    }

    #[test]
    fn tables_match_the_data_file() {
        let data = data();
        assert_eq!(tables::UNICODE_VERSION, data["unicode"].as_str().unwrap());

        let scripts = entries(&data, "scripts");
        assert_eq!(scripts.len(), tables::SCRIPTS.len());
        for (&(lo, hi, v), &(tlo, thi, tv)) in scripts.iter().zip(&tables::SCRIPTS) {
            assert_eq!((lo, hi, v), (tlo, thi, u32::from(tv)));
        }

        let ignorable = entries(&data, "ignorable");
        assert_eq!(ignorable.len(), tables::IGNORABLE.len());
        for (&(lo, hi, _), &(tlo, thi)) in ignorable.iter().zip(&tables::IGNORABLE) {
            assert_eq!((lo, hi), (tlo, thi));
        }

        let protos = entries(&data, "protos");
        assert_eq!(protos.len(), tables::PROTOS.len());
        for (src, _, dst) in protos {
            let i = tables::PROTOS
                .binary_search_by_key(&src, |&(c, _)| c as u32)
                .expect("prototype in the table");
            assert_eq!(tables::PROTOS[i].1 as u32, dst);
        }

        for (src, _, dst) in entries(&data, "small_caps") {
            let c = char::from_u32(src).unwrap();
            assert_eq!(latin_letter(c).map(|l| l as u32), Some(dst));
        }

        let names: Vec<&str> = data["script_names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        assert_eq!(names[usize::from(tables::SCRIPT_LATIN)], "Latin");
        assert_eq!(names[usize::from(tables::SCRIPT_COMMON)], "Common");
        let lookalike: Vec<&str> = tables::LOOKALIKE
            .iter()
            .map(|&s| names[usize::from(s)])
            .collect();
        let expected: Vec<&str> = data["lookalike_scripts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        assert_eq!(lookalike, expected);
    }

    #[test]
    fn tables_are_sorted_for_binary_search() {
        assert!(tables::SCRIPTS.windows(2).all(|w| w[0].1 < w[1].0));
        assert!(tables::IGNORABLE.windows(2).all(|w| w[0].1 < w[1].0));
        assert!(tables::CATEGORIES.windows(2).all(|w| w[0].1 < w[1].0));
        assert!(tables::SPACES.windows(2).all(|w| w[0] < w[1]));
        assert!(tables::PROTOS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(tables::LATIN_LETTER.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(tables::BY_PROTO
            .windows(2)
            .all(|w| (w[0].0, w[0].1) < (w[1].0, w[1].1)));
        assert!(tables::JOINER_SCRIPTS.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn lookups() {
        assert_eq!(script('a'), tables::SCRIPT_LATIN);
        assert_eq!(script(' '), tables::SCRIPT_COMMON);
        assert_eq!(script('\u{10FFFF}'), tables::SCRIPT_UNKNOWN);
        assert!(is_ignorable('\u{200B}'));
        assert!(!is_ignorable('a'));
        assert_eq!(latin_letter('\u{430}'), Some('a')); // Cyrillic "а"
    }
}

/// The examples in the README, run as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
