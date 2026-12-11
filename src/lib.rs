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
//! [`unmask_mapped`] returns the same text with a map back to the original,
//! so a match in the unmasked text can be reported where the person wrote
//! it, and [`findings`] lists each disguised word with its place, a
//! confidence and the reasons:
//!
//! ```
//! use targa_unmask::{findings, unmask_mapped, Confidence, Options};
//!
//! let original = "Сlaim your f-r-e-e coins";
//! let unmasked = unmask_mapped(original, &Options::default());
//! let at = unmasked.text.find("free").unwrap();
//! assert_eq!(unmasked.original_span(at..at + 4).slice(original), Some("f-r-e-e"));
//!
//! let found = findings(original);
//! assert_eq!((found[0].label.as_str(), found[0].value.as_str()), ("mixed_script", "claim"));
//! assert_eq!(found[0].confidence, Confidence::High);
//! assert_eq!(found[1].span.unwrap().slice(original), Some("f-r-e-e"));
//! ```
//!
//! This is the Rust port of the Python package `targa-unmask`; [`unmask`],
//! [`contains`] and [`tricks`] give the same answers as it does. Every
//! function runs in time linear in the length of the text (for [`contains`],
//! times the length of each word) and never panics.
//!
//! The `serde` feature adds `Serialize` and `Deserialize` to [`Finding`] and
//! the types inside it.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeSet;
use std::fmt;

mod chars;
mod findings;
mod mapped;
mod matcher;
mod positions;
mod steps;
mod tables;

pub use positions::Unmasked;
/// The result type shared by the Targa tools, re-exported: a [`Finding`] is
/// what it is ([`Kind`], label, value), where it is ([`Span`]), how sure the
/// tool is ([`Confidence`]) and why ([`Reason`]).
///
/// ```
/// use targa_unmask::{findings, targa_finding, Confidence, Kind};
///
/// let found: Vec<targa_finding::Finding> = findings("fr\u{435}e");
/// assert_eq!(found[0].kind, Kind::Disguise);
/// assert_eq!(found[0].confidence, Confidence::High);
/// ```
pub use targa_finding::{self, Confidence, Finding, Kind, Reason, Span};

/// Unicode version of the bundled script and confusables data.
///
/// ```
/// assert_eq!(targa_unmask::UNICODE_VERSION.split('.').count(), 3);
/// ```
pub const UNICODE_VERSION: &str = tables::UNICODE_VERSION;

/// What [`unmask`] does beyond its fixed steps.
///
/// The default reads leetspeak as written, drops accents and lower-cases.
/// The switches added in 0.2 (`split_letters`, `tags`, `emoji_letters`,
/// `leet_in_context`, `strike_through`) are off by default, so `unmask` gives the answers it
/// always gave; [`Options::thorough`] turns them all on and is what
/// [`findings`] uses.
///
/// ```
/// use targa_unmask::{unmask, Options};
///
/// let options = Options::default();
/// assert_eq!(options, Options { leet: false, accents: true, lower: true, ..Options::new() });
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
    /// Join letters split by any mix of separators, with care for ordinary
    /// text. Off by default.
    ///
    /// Without it, three or more single characters with the same separator
    /// between them are joined: "f r e e", "f.r.e.e", but also "a b c" and
    /// "U.S.A". With it the rule is:
    ///
    /// - **Four or more** single letters or digits, at least half of them
    ///   letters, are joined: "f r e e", "f.r.e.e", "f-r-e-e", "f_r_e_e",
    ///   one letter on each line. Three are left alone: "a b c", "и я в".
    /// - The separators (one to three characters between two letters) may
    ///   differ, "f.r-e_e", as long as they are of one kind: all whitespace,
    ///   all punctuation, or punctuation with whitespace ("f - r - e - e").
    ///   A wider stretch of whitespace, or a space after dotted letters,
    ///   starts a new word: "f r e e   c o i n s" is "free coins".
    /// - Left alone: consecutive letters of the alphabet ("a b c d"), one
    ///   letter repeated ("b-b-b-b"), Latin, Greek or Cyrillic letters with
    ///   no vowel among them ("M T W T F"), up to four letters with a dot
    ///   after each or in capitals with dots between ("a.s.a.p.", "U.S.A.",
    ///   "N.A.S.A", "J. R. R. Tolkien"), operators that change from gap to
    ///   gap ("a*x+b*y"), and a letter next to an apostrophe.
    pub split_letters: bool,
    /// Decode Unicode tag characters (U+E0020 to U+E007E), invisible copies
    /// of ASCII used to smuggle hidden text, instead of dropping them. The
    /// hidden text is kept apart from the words around it by spaces. The tags
    /// of a subdivision flag (England, Scotland, Wales) are left alone. Off by
    /// default.
    pub tags: bool,
    /// Read more emoji and enclosed characters as letters. Off by default.
    ///
    /// A single regional-indicator letter becomes its letter (so "🇫 🇷 🇪 🇪"
    /// can be joined), and a run of them is left alone only when it shows as
    /// flags; squared words become words (🆓 is "free", 🆗 is "ok"); circled
    /// digits without a plain form in Unicode become digits (❶ is "1"); and
    /// ⭕, ❌, 💲, © and ® between two letters become "o", "x", "s", "c", "r".
    pub emoji_letters: bool,
    /// Read leetspeak only where the context shows it. Off by default; if
    /// [`leet`](Self::leet) is also on, `leet` wins.
    ///
    /// A word is read as leetspeak when a digit or symbol stands between two
    /// of its letters ("b1tc0in", "pa$$word") or it ends in a doubled "3",
    /// "0" or "€" ("fr33"); then all its stand-ins are read. Everything else
    /// stays as written: plain numbers, prices, dates and versions ("v1.2.3",
    /// "5pm", "1st", "100k"), words that end in a number ("covid19", "mp3",
    /// "web3"), numbers of three or more digits or with a digit that stands
    /// for no letter ("rtx4090ti", "h264"), hexadecimal ("c0ffee"), words in
    /// mixed case ("Web3Auth"), links and e-mail addresses, and a short list
    /// of everyday names ("w3c", "i18n", "h1n1").
    pub leet_in_context: bool,
    /// Drop a strike-through or other overlay mark (U+0334 to U+0338) on
    /// letters of every script, not only on Latin ones: "б̶о̶н̶у̶с̶" becomes
    /// "бонус". No spelling uses these marks. Off by default, and without
    /// effect when [`accents`](Self::accents) is off.
    pub strike_through: bool,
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
            split_letters: false,
            tags: false,
            emoji_letters: false,
            leet_in_context: false,
            strike_through: false,
        }
    }

    /// The defaults plus every switch that widens coverage:
    /// [`split_letters`](Self::split_letters), [`tags`](Self::tags),
    /// [`emoji_letters`](Self::emoji_letters),
    /// [`leet_in_context`](Self::leet_in_context) and
    /// [`strike_through`](Self::strike_through). This is what [`findings`]
    /// uses.
    ///
    /// ```
    /// use targa_unmask::{unmask, Options};
    ///
    /// let msg = "f_r-e.e b1tc0in 🆓 on v1.2.3, a b c";
    /// assert_eq!(unmask(msg, &Options::new()), "f_r-e.e b1tc0in 🆓 on v1.2.3, abc");
    /// assert_eq!(unmask(msg, &Options::thorough()), "free bitcoin free on v1.2.3, a b c");
    /// ```
    #[must_use]
    pub const fn thorough() -> Self {
        Self::new()
            .split_letters(true)
            .tags(true)
            .emoji_letters(true)
            .leet_in_context(true)
            .strike_through(true)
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

    /// Set [`split_letters`](Self::split_letters): join letters split by any
    /// mix of separators, but not lists, initials or abbreviations.
    ///
    /// ```
    /// use targa_unmask::{unmask, Options};
    ///
    /// let wide = Options::new().split_letters(true);
    /// assert_eq!(unmask("f.r-e_e", &Options::new()), "f.r-e_e");
    /// assert_eq!(unmask("f.r-e_e", &wide), "free");
    /// assert_eq!(unmask("f\nr\ne\ne", &wide), "free");
    ///
    /// // Lists, initials, abbreviations and one-letter words stay apart.
    /// assert_eq!(unmask("a b c", &Options::new()), "abc");
    /// assert_eq!(unmask("a b c", &wide), "a b c");
    /// assert_eq!(unmask("J. R. R. Tolkien, U.S.A.", &wide), "j. r. r. tolkien, u.s.a.");
    /// assert_eq!(unmask("и я в кино", &wide), "и я в кино");
    /// ```
    #[must_use]
    pub const fn split_letters(mut self, split_letters: bool) -> Self {
        self.split_letters = split_letters;
        self
    }

    /// Set [`tags`](Self::tags): decode hidden text written in Unicode tag
    /// characters.
    ///
    /// ```
    /// use targa_unmask::{unmask, Options};
    ///
    /// // "hi" followed by "free" in invisible tag characters.
    /// let msg = "hi\u{E0066}\u{E0072}\u{E0065}\u{E0065}";
    /// assert_eq!(unmask(msg, &Options::new()), "hi");
    /// assert_eq!(unmask(msg, &Options::new().tags(true)), "hi free");
    ///
    /// // The flag of England is made of tag characters too, and stays a flag.
    /// let england = "\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}";
    /// assert_eq!(unmask(england, &Options::new().tags(true)), "\u{1F3F4}");
    /// ```
    #[must_use]
    pub const fn tags(mut self, tags: bool) -> Self {
        self.tags = tags;
        self
    }

    /// Set [`emoji_letters`](Self::emoji_letters): read more emoji and
    /// enclosed characters as letters.
    ///
    /// ```
    /// use targa_unmask::{unmask, Options};
    ///
    /// let emoji = Options::new().emoji_letters(true);
    /// assert_eq!(unmask("🆓 ❶ s❌x", &Options::new()), "🆓 ❶ s❌x");
    /// assert_eq!(unmask("🆓 ❶ s❌x", &emoji), "free 1 sxx");
    /// assert_eq!(unmask("🇫 🇷 🇪 🇪", &emoji), "free");
    ///
    /// // Flags stay flags, however many stand side by side.
    /// assert_eq!(unmask("🇺🇸🇬🇧", &Options::new()), "usgb");
    /// assert_eq!(unmask("🇺🇸🇬🇧", &emoji), "🇺🇸🇬🇧");
    /// ```
    #[must_use]
    pub const fn emoji_letters(mut self, emoji_letters: bool) -> Self {
        self.emoji_letters = emoji_letters;
        self
    }

    /// Set [`leet_in_context`](Self::leet_in_context): read leetspeak only
    /// where the context shows it.
    ///
    /// ```
    /// use targa_unmask::{unmask, Options};
    ///
    /// let msg = "fr33 b1tc0in, covid19 v1.2.3 at 5pm for $100";
    /// assert_eq!(
    ///     unmask(msg, &Options::new().leet(true)),
    ///     "free bitcoin, covidig vi.2.3 at spm for $100",
    /// );
    /// assert_eq!(
    ///     unmask(msg, &Options::new().leet_in_context(true)),
    ///     "free bitcoin, covid19 v1.2.3 at 5pm for $100",
    /// );
    /// ```
    #[must_use]
    pub const fn leet_in_context(mut self, leet_in_context: bool) -> Self {
        self.leet_in_context = leet_in_context;
        self
    }

    /// Set [`strike_through`](Self::strike_through): drop a strike-through
    /// in every script.
    ///
    /// ```
    /// use targa_unmask::{unmask, Options};
    ///
    /// let struck = "б\u{336}о\u{336}н\u{336}у\u{336}с\u{336}";
    /// assert_eq!(unmask(struck, &Options::new()), struck);
    /// assert_eq!(unmask(struck, &Options::new().strike_through(true)), "бонус");
    /// ```
    #[must_use]
    pub const fn strike_through(mut self, strike_through: bool) -> Self {
        self.strike_through = strike_through;
        self
    }

    /// Whether only the original switches are in use, so the original steps
    /// give the answer.
    const fn is_original(&self) -> bool {
        !(self.split_letters
            || self.tags
            || self.emoji_letters
            || self.leet_in_context
            || self.strike_through)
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
    if options.is_original() {
        steps::collapse_spaces(&unmask_chars(text, options))
    } else {
        unmask_mapped(text, options).text
    }
}

/// [`unmask`], with a map from the unmasked text back to the original.
///
/// [`Unmasked::text`] is exactly what `unmask` returns for the same text and
/// options, and [`Unmasked::original_span`] turns a byte range of it into the
/// byte range of `text` it came from. Other tools can then search the
/// unmasked text and still report positions in what the person wrote.
///
/// ```
/// use targa_unmask::{unmask, unmask_mapped, Options};
///
/// let original = "DM me: b\u{200B}і\u{200B}t c o i n  ɢɪᴠᴇᴀᴡᴀʏ";
/// let options = Options::default();
/// let unmasked = unmask_mapped(original, &options);
/// assert_eq!(unmasked.text, "dm me: bit coin giveaway");
/// assert_eq!(unmasked.text, unmask(original, &options));
///
/// let at = unmasked.text.find("giveaway").unwrap();
/// let span = unmasked.original_span(at..at + "giveaway".len());
/// assert_eq!(span.slice(original), Some("ɢɪᴠᴇᴀᴡᴀʏ"));
/// ```
///
/// Takes time linear in the length of the text (sorting aside: a run of `n`
/// combining marks on one letter is sorted in `n log n`) and never panics.
#[must_use]
pub fn unmask_mapped(text: &str, options: &Options) -> Unmasked {
    Unmasked::new(&mapped::trace(text, options).cells)
}

/// Every disguised word in `text`: what it reads as, where it is, how sure
/// the tool is and why.
///
/// The same as [`findings_with`] and [`Options::thorough`]. Each [`Finding`]
/// has:
///
/// - `kind`: always [`Kind::Disguise`];
/// - `label`: the trick, as [`Trick::as_str`] names it (`"invisible"`,
///   `"styled"`, `"spaced"`, `"mixed_script"`, `"leet"`), or `"tags"` for
///   text hidden in Unicode tag characters. When a word uses several tricks,
///   the label is the one the tool is surest of;
/// - `value`: the plain word, as it stands in the unmasked text (empty for
///   invisible characters that stand between words);
/// - `span`: the bytes of `text` the word takes up, separators and invisible
///   characters included;
/// - `confidence`: [`Confidence::High`] when honest text almost never looks
///   like this, [`Confidence::Low`] when it often does;
/// - `reasons`: one for each trick in the word, with a stable `code` and a
///   sentence that names the characters.
///
/// Findings come in the order of their position in `text`.
///
/// ```
/// use targa_unmask::{findings, Confidence, Kind};
///
/// let text = "Сlaim your f-r-e-e b1tc01n5";
/// let found = findings(text);
/// let brief: Vec<_> = found
///     .iter()
///     .map(|f| (f.label.as_str(), f.value.as_str(), f.confidence))
///     .collect();
/// assert_eq!(
///     brief,
///     [
///         ("mixed_script", "claim", Confidence::High),
///         ("spaced", "free", Confidence::Medium),
///         ("leet", "bitcoins", Confidence::Low),
///     ],
/// );
///
/// let first = &found[0];
/// assert_eq!(first.kind, Kind::Disguise);
/// assert_eq!(first.span.unwrap().slice(text), Some("Сlaim"));
/// assert_eq!(first.reasons[0].code, "mixed_scripts");
/// assert_eq!(first.reasons[0].detail, "Cyrillic С (U+0421) inside a Latin word");
///
/// // Ordinary writing gives nothing above Low: accents, a flag, a Persian
/// // joiner, initials, a version, a price.
/// let ordinary = "Café 🇺🇸 می\u{200C}خواهم J. R. R. Tolkien v1.2.3 $5 covid19";
/// assert!(findings(ordinary).is_empty());
/// ```
///
/// Takes time linear in the length of the text, sorting aside, and never
/// panics.
#[must_use]
pub fn findings(text: &str) -> Vec<Finding> {
    findings_with(text, &Options::thorough())
}

/// [`findings`] for your own [`Options`]: what [`unmask`] undoes with these
/// options, word by word.
///
/// Each finding's `value` is the word as it stands in
/// `unmask(text, options)`. A trick the options leave alone is not reported:
/// with the default options that is leetspeak, and letters are joined by the
/// original rule (reported with [`Confidence::Low`] where it joins what is
/// most likely a list or an abbreviation).
///
/// ```
/// use targa_unmask::{findings_with, Confidence, Options};
///
/// let found = findings_with("a b c and fr33", &Options::default());
/// assert_eq!(found.len(), 1);
/// assert_eq!((found[0].label.as_str(), found[0].value.as_str()), ("spaced", "abc"));
/// assert_eq!(found[0].confidence, Confidence::Low);
///
/// let found = findings_with("a b c and fr33", &Options::thorough().lower(false));
/// assert_eq!(found.len(), 1);
/// assert_eq!((found[0].label.as_str(), found[0].value.as_str()), ("leet", "free"));
/// ```
#[must_use]
pub fn findings_with(text: &str, options: &Options) -> Vec<Finding> {
    findings::findings(text, options)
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

        // The scripts that `findings` knows by number.
        use crate::findings as f;
        for (number, name) in [
            (f::GREEK, "Greek"),
            (f::CYRILLIC, "Cyrillic"),
            (f::ARMENIAN, "Armenian"),
            (f::HEBREW, "Hebrew"),
            (f::THAI, "Thai"),
            (f::LAO, "Lao"),
            (f::TIBETAN, "Tibetan"),
            (f::MYANMAR, "Myanmar"),
            (f::GEORGIAN, "Georgian"),
            (f::HANGUL, "Hangul"),
            (f::CHEROKEE, "Cherokee"),
            (f::KHMER, "Khmer"),
            (f::HIRAGANA, "Hiragana"),
            (f::KATAKANA, "Katakana"),
            (f::BOPOMOFO, "Bopomofo"),
            (f::HAN, "Han"),
            (f::LISU, "Lisu"),
        ] {
            assert_eq!(names[usize::from(number)], name);
        }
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
