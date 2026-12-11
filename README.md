# targa-unmask

[![CI](https://github.com/targaxyz/targa-unmask-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/targaxyz/targa-unmask-rs/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/targa-unmask.svg)](https://crates.io/crates/targa-unmask)
[![docs.rs](https://docs.rs/targa-unmask/badge.svg)](https://docs.rs/targa-unmask)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

Undo the text tricks that hide words from a spam filter, in Rust.

## Install

```sh
cargo add targa-unmask
```

Rust 1.71 or later. No `unsafe`, two small dependencies. The optional
`serde` feature adds `Serialize` and `Deserialize` to the finding types.

## Example

```rust
use targa_unmask::{contains, tricks, unmask, Options, Trick};

// Fullwidth "Ｆ", leetspeak "3 3", a Cyrillic "і", letters spaced out.
let msg = "Ｆ R 3 3  b і t c o i n   g i v e a w a y";

assert_eq!(unmask(msg, &Options::default()), "fr33 bitcoin giveaway");
assert_eq!(unmask(msg, &Options::new().leet(true)), "free bitcoin giveaway");

// Which of your words are in it, whatever they are wrapped in.
assert_eq!(
    contains(msg, ["free bitcoin", "giveaway", "loan"]),
    ["free bitcoin", "giveaway"],
);

// Which tricks it used: a signal of its own.
assert!(tricks(msg).into_iter().eq([Trick::Styled, Trick::Spaced, Trick::MixedScript]));
```

It works on any text: chat messages, comments, user names, reviews, forum
posts, e-mail subjects. You choose the words and what to do with a match.

Two more things it can tell you: where each unmasked word sits in the
original ([Positions](#positions)), and which words are disguised, how surely
and why ([Findings](#findings-and-confidence)).

```rust
use targa_unmask::{findings, unmask_mapped, Confidence, Options};

let original = "Сlaim your f-r-e-e coins";

// Search the unmasked text, report the place in what was written.
let unmasked = unmask_mapped(original, &Options::default());
let at = unmasked.text.find("free").unwrap();
assert_eq!(unmasked.original_span(at..at + 4).slice(original), Some("f-r-e-e"));

// Or ask what is disguised.
let found = findings(original);
assert_eq!(found[0].value, "claim"); // a Cyrillic "С"
assert_eq!(found[0].confidence, Confidence::High);
assert_eq!(found[1].value, "free");
assert_eq!(found[1].span.unwrap().slice(original), Some("f-r-e-e"));
```

## What it undoes

People write "ｆｒｅｅ", "f r e e", "fr​ee" (with a zero-width space inside),
"frее" (with a Cyrillic "е"), "🅵🆁🅴🅴" or "fr33" so a keyword filter never
sees "free". `unmask` turns these back into plain text, in this order:

- **Invisible characters**: zero-width spaces and joiners, soft hyphens,
  bidi controls and other characters that render as nothing are removed.
  Joiners that Persian, Hindi and similar scripts or emoji sequences need are
  not counted as tricks.
- **Styled letters**: fullwidth, mathematical bold and italic, circled,
  squared, parenthesized, small capitals and emoji letters become plain.
- **Accents and strike-through**: "frée", "f̶r̶e̶e̶" and stacked marks on
  Latin letters are dropped.
- **Spaced-out letters**: "f r e e", "f.r.e.e", "f-r-e-e" are joined.
- **Mixed alphabets**: in a word that mixes look-alike alphabets, the odd
  letters are folded into the word's main one ("frее" becomes "free",
  "пpивет" with a Latin "p" becomes "привет").
- **Leetspeak**: digits and symbols standing in for letters ("fr33",
  "b1tc0in"), when you ask for it.

Real text in other alphabets stays as it is: "Привет мир" is still
"привет мир", not "privet mir".

```rust
use targa_unmask::{unmask, Options};

let plain = |text| unmask(text, &Options::default());
assert_eq!(plain("fr\u{200B}ee"), "free"); // zero-width space
assert_eq!(plain("🅵🆁🅴🅴 ⓑⓣⓒ"), "free btc"); // squared, circled
assert_eq!(plain("f̶r̶e̶e̶ Café"), "free cafe"); // strike-through, accent
assert_eq!(plain("f.r.e.e c-r-y-p-t-o"), "free crypto"); // spaced out
assert_eq!(plain("fr\u{435}\u{435}"), "free"); // Cyrillic "е"
assert_eq!(plain("Привет,   мир"), "привет, мир"); // real Russian is kept
```

| Function | What it returns |
|---|---|
| `unmask(text, &Options) -> String` | Plain lower-case text for matching, with the tricks undone and whitespace collapsed. Not for display. |
| `contains(text, words) -> Vec<_>` | The words or phrases from `words` found in `text` as whole words, tolerant of every trick above. In your order, the items you passed. |
| `tricks(text) -> BTreeSet<Trick>` | The tricks used: `Invisible`, `Styled`, `Spaced`, `MixedScript`, `Leet`. |
| `unmask_mapped(text, &Options) -> Unmasked` | The same text as `unmask`, in `Unmasked::text`, with a map back to the original: `original_span(range)`. |
| `findings(text) -> Vec<Finding>` | Each disguised word: the trick, the plain word, its place in the original, a confidence and the reasons. |
| `findings_with(text, &Options) -> Vec<Finding>` | The same for your own options. |
| `Trick::ALL`, `Trick::as_str()` | All tricks, and their names as in the Python and JavaScript packages (`"mixed_script"`). |
| `UNICODE_VERSION` | Version of the bundled script and confusables data. |

Every function takes time linear in the length of the text (`contains`:
times the length of each word; a long run of combining marks on one letter
is sorted, as Unicode normalization requires) and never panics, whatever the
input. There
is no regular-expression engine inside; the scanners are written by hand, and
a fuzz target (`fuzz/`) and a test with pathological inputs keep it that way.

## Positions

`unmask` returns a new string, so a match in it does not say where the word
is in the message. `unmask_mapped` returns the same string together with a
map: give `original_span` a byte range of the unmasked text and it returns
the byte range of the original that it came from, as a `Span`.

```rust
use targa_unmask::{unmask_mapped, Options};

// A zero-width space, a ligature, a Cyrillic "е", letters spaced out.
let original = "pro\u{200B}ﬁt is fr\u{435}e: c a l l  n o w";
let unmasked = unmask_mapped(original, &Options::default());
assert_eq!(unmasked.text, "profit is free: call now");

let span_of = |word: &str| {
    let at = unmasked.text.find(word).unwrap();
    unmasked.original_span(at..at + word.len()).slice(original).unwrap()
};
assert_eq!(span_of("profit"), "pro\u{200B}ﬁt");
assert_eq!(span_of("free"), "fr\u{435}e");
assert_eq!(span_of("call now"), "c a l l  n o w");
```

- Offsets are UTF-8 bytes on both sides, and the span always falls on
  character boundaries of the original. `Span::chars` and `Span::utf16`
  convert it for Python and JavaScript callers.
- The span runs from the first original character behind the range to the
  last, so it covers what was removed in between: the separators of a
  spaced-out word, zero-width characters, strike-through marks. Characters
  removed at the edge of a word (a trailing zero-width space) are left out;
  a dropped accent stays with its letter.
- One character that became several ("ﬁ" to "fi", "🆓" to "free") is behind
  each of them, and several that became one ("e" and a combining accent) are
  behind that one.
- It never panics: a range past the end is cut short, a range that cuts a
  character in half counts the whole character.

This is what lets a phone-number, e-mail or link finder run on unmasked text
and still point at what the person wrote.

## Findings and confidence

`findings(text)` returns one `Finding` for each disguised word, in the order
of the text. `Finding` is the result type shared by the Targa tools
([`targa-finding`](https://github.com/targaxyz/targa-rs), re-exported here),
so findings from several tools can go in one list.

| Field | What it holds |
|---|---|
| `kind` | `Kind::Disguise`, always. |
| `label` | The trick: `invisible`, `styled`, `spaced`, `mixed_script`, `leet` (as `Trick::as_str`), or `tags` for text hidden in Unicode tag characters. With several tricks in one word, the one the tool is surest of. |
| `value` | The plain word, as it stands in the unmasked text. Empty for invisible characters that stand between words. |
| `span` | The bytes of the original the word takes up. |
| `confidence` | `High`: honest text almost never looks like this. `Medium`: likely, but honest text can look like this. `Low`: could well be innocent. |
| `reasons` | One for each trick in the word: a stable `code` and a sentence that names the characters, such as "Cyrillic а (U+0430) inside a Latin word". |

```rust
use targa_unmask::{findings, Confidence};

let found = findings("fr\u{200B}ee b1tc0in");
assert_eq!(found[0].label, "invisible");
assert_eq!(found[0].confidence, Confidence::High);
assert_eq!(found[0].reasons[0].code, "invisible_inside_word");
assert_eq!(found[0].reasons[0].detail, "zero-width space (U+200B) inside a word");
assert_eq!((found[1].label.as_str(), found[1].value.as_str()), ("leet", "bitcoin"));
assert_eq!(found[1].confidence, Confidence::Low);
```

Act on `High`, look at `Medium`, and use `Low` as one hint among others. How
the confidence is chosen:

| Label | Reason codes | High | Medium | Low |
|---|---|---|---|---|
| `invisible` | `invisible_inside_word`, `soft_hyphen`, `invisible_character`, `invisible_run`, `bidi_override` | A zero-width or other invisible character between two letters or digits of a word written with spaces (Latin, Cyrillic, Greek, Armenian, Georgian, Hebrew); soft hyphens after nearly every letter | The same inside an Arabic, Indic or Korean word; four or more invisible characters in a row; a right-to-left override | A zero-width space in Thai, Khmer, Chinese or Japanese (a line-break hint); a soft hyphen every few letters; a stray one at the edge of a word |
| `styled` | `fullwidth_letters`, `styled_letters`, `enclosed_letters`, `small_capitals`, `lookalike_latin_letters`, `strike_through`, `stacked_marks` | Only together with another trick | Three or more styled letters in a word; three or more struck-through letters; two or more letters under a stack of marks | One or two styled letters ("5ᵗʰ", "ℝ", "🅿️", "🆗"); fullwidth letters in Chinese, Japanese or Korean text; phonetic letters |
| `spaced` | `spaced_letters` | Separators nobody types by accident (`_`, `*`, `·`, `•`), a mix of separators, five or more lower-case letters with dots or hyphens | Other spelled-out words: "f r e e", "f.r.e.e", "f-r-e-e", one letter on each line | Capitals with hyphens or dots ("R-E-S-P-E-C-T", "S.H.I.E.L.D."), up to four capitals with spaces or five with punctuation, musical notes, four or more one-letter words, Korean syllables |
| `mixed_script` | `mixed_scripts` | A look-alike letter of another alphabet inside a word: Latin with Cyrillic, Greek, Armenian, and the other way round | | One Greek letter at the edge of a Latin word ("cosα"); a capitalized Latin name with a Russian case ending ("в Zoomе") |
| `leet` | `leetspeak` | Only together with another trick | Three or more stand-ins between letters in a word that still reads like one ("g1v34w4y") | Fewer ("fr33", "b1tc0in"), and anything in a user name, file name or code |
| `tags` | `tag_characters` | Always: text in tag characters is hidden on purpose | | |

Two different tricks in one word that are each at least `Medium` make the
finding `High` ("ｆ ｒ ｅ ｅ": fullwidth and spaced out).

Not reported at all, because it is ordinary writing: accents, joiners that
Persian, Hindi and similar scripts or emoji sequences need, variation
selectors, emoji flags including England, Scotland and Wales, bidi marks and
isolates around names and numbers, a byte order mark at the start, ligatures,
"№", "™", circled numbers, ordinals ("1ª"), and whole words in one alphabet.

`findings` uses `Options::thorough()`. `findings_with(text, &options)`
reports what `unmask` undoes with your options instead; each `value` is the
word as `unmask(text, &options)` gives it.

### Measured

Two corpora are replayed by the tests (`tests/corpora.rs`). Both are plain
JSON, so other ports of the package can replay them.

- `tests/innocent.json`: 457 ordinary lines in more than 70 languages and 29
  scripts, with emoji, names and initials, prices, dates, versions, code,
  links, hashtags and user names. **0 lines** have a `Medium` or `High`
  finding; 45 (9.8%) have `Low` findings only. The test fails on any
  `Medium` or `High`.
- `tests/disguised.json`: 472 disguised lines with the plain word and the
  label expected. **93.4%** are caught with the right word and label, and
  **76.9%** at `Medium` or `High`. The corpus keeps the forms that are
  missed (see [Limits](#limits)); the test guards against the rates falling.

`scripts/make_corpora.py` writes both files. The corpora are kept in [targa-testdata](https://github.com/targaxyz/targa-testdata), which holds the same files for every port of the tools; `tests/` carries a byte-for-byte copy.

## Wider coverage

Five switches widen what `unmask` and `unmask_mapped` undo. They are off by
default, so `unmask` gives the answers it always gave;
`Options::thorough()` turns them all on, and `findings` uses it.

```rust
use targa_unmask::{unmask, Options};

let thorough = |text| unmask(text, &Options::thorough());

// Letters split by any mix of separators, one per line too.
assert_eq!(thorough("f.r-e_e and c\na\ns\nh"), "free and cash");
// But not lists, initials, abbreviations or one-letter words.
assert_eq!(thorough("a b c, J. R. R. Tolkien, U.S.A., и я в"), "a b c, j. r. r. tolkien, u.s.a., и я в");

// Hidden text in Unicode tag characters; the flag of England stays a flag.
assert_eq!(thorough("hi\u{E0066}\u{E0072}\u{E0065}\u{E0065}"), "hi free");

// Emoji words and lone regional-indicator letters; flags stay flags.
assert_eq!(thorough("🆓 🇫 🇷 🇪 🇪 🇺🇸🇬🇧"), "free free 🇺🇸🇬🇧");

// Leetspeak where the context shows it, never in numbers.
assert_eq!(thorough("fr33 b1tc0in, covid19 v1.2.3 5pm $100"), "free bitcoin, covid19 v1.2.3 5pm $100");

// A strike-through in any script.
assert_eq!(thorough("б\u{336}о\u{336}н\u{336}у\u{336}с\u{336}"), "бонус");
```

| Option | What it adds |
|---|---|
| `split_letters` | Joins **four or more** single letters or digits (at least half of them letters) separated by any mix of separators of one kind: all whitespace (spaces, tabs, line breaks), all punctuation (`. - _ * · • \| / \ ~ +` and dashes), or punctuation with whitespace ("f - r - e - e"). A wider stretch of whitespace, or a space after dotted letters, starts a new word. Left alone: three letters or fewer ("a b c", "и я в"), consecutive letters of the alphabet ("a b c d"), one letter repeated ("b-b-b-b"), Latin, Greek or Cyrillic letters with no vowel among them ("M T W T F"), up to four letters with a dot after each or in capitals with dots between ("a.s.a.p.", "U.S.A.", "N.A.S.A", "J. R. R. Tolkien"), operators that change from gap to gap ("a*x+b*y") and a letter next to an apostrophe. Without the option the original rule applies: three or more with the same separator, which also joins "a b c" and "U.S.A". |
| `tags` | Decodes Unicode tag characters (U+E0020 to U+E007E), invisible copies of ASCII used to smuggle hidden text, and keeps the hidden text apart from the words around it. The tags of a subdivision flag (🏴 with England, Scotland, Wales and the like) are left alone. |
| `emoji_letters` | A single regional-indicator letter becomes its letter, and a run of them is left alone only when it shows as flags; squared words become words (🆓 "free", 🆒 "cool", 🆕 "new", 🆗 "ok", 🆘, 🆙, 🆚, 🆔, 🆎, 🆑, 🆖); circled digits without a plain form in Unicode become digits (❶, ➀, ➊, ⓫, ⓵, 🔟); ⭕, ❌, 💲, © and ® between two letters become "o", "x", "s", "c", "r". Fullwidth, mathematical, circled, squared, parenthesized, superscript, small-capital and regional-indicator letters were already covered. |
| `leet_in_context` | Reads a word as leetspeak when a digit or symbol stands between two of its Latin letters ("b1tc0in", "pa$$word") or it ends in a doubled "3", "0" or "€" ("fr33"). Everything else stays: plain numbers, prices, dates, versions and times, words that only end or start with a number ("covid19", "mp3", "4chan"), numbers of three or more digits or with a digit that stands for no letter ("rtx4090ti", "h264"), a "5", "7", "8" or "9" alone between letters ("md5sum"), hexadecimal ("c0ffee"), mixed case ("Web3Auth"), links and e-mail addresses, words of other alphabets ("午後3時") and a short list of everyday names ("w3c", "i18n", "h1n1"). If `leet` is also on, `leet` wins. |
| `strike_through` | Drops a strike-through or other overlay mark on letters of every script, not only on Latin ones. |

Each alphabet stays as written, with or without these options: a word wholly
in Cyrillic, Greek or Armenian is never folded, even when all its letters
look Latin ("сосна"). Only a word that mixes alphabets is folded, into the
alphabet most of its letters are in, and only that is reported as
`mixed_script`.

## Options

`Options::default()` is `leet: false, accents: true, lower: true` with the
five switches above off. Set fields directly or chain
`Options::new().leet(true)`. `Options` has gained fields in 0.2: write a
struct literal as `Options { leet: true, ..Options::new() }`.

| Option | Default | What it does |
|---|---|---|
| `leet` | `false` | Read digits and symbols inside words as letters: "fr33" becomes "free". Off by default because it also changes ordinary words with digits ("covid19" becomes "covidig"). |
| `accents` | `true` | Drop accents and other marks on Latin letters. `false` keeps them. |
| `lower` | `true` | Lower-case the text. `false` keeps case and skips the folding of mixed alphabets, which works on lower-case letters. |

`contains` does not need `leet`: it lets "3" stand for "e" while matching
each word, so "fr33" matches "free" and "covid19" stays as it is.

```rust
use targa_unmask::{contains, unmask, Options};

assert_eq!(unmask("FR33 Café", &Options::new().leet(true)), "free cafe");
assert_eq!(unmask("FR33 Café", &Options::new().accents(false)), "fr33 café");
assert_eq!(unmask("FR33 Café", &Options::new().lower(false)), "FR33 Cafe");
assert_eq!(contains("fr33 covid19", ["free", "covid19"]), ["free", "covid19"]);
```

## Limits

- It undoes tricks; it does not decide what is spam. You choose the words
  and what to do with a match. Use `tricks` to send a message for review
  rather than to remove it on its own.
- The output is for matching. It drops case and accents and may change
  ordinary text: "U S A" becomes "usa", two flags side by side such as
  "🇺🇸🇬🇧" become "usgb" (a single flag is kept).
- Mixed-alphabet folding works inside one word. A word written entirely in
  another alphabet ("сrурtо", all Cyrillic) is left as it is by `unmask`,
  because real Russian, Greek or Armenian text must stay intact; `contains`
  still matches it against a Latin word.
- Only Latin, Cyrillic, Greek, Armenian, Cherokee and Lisu letters are
  folded, using Unicode's confusables data. Look-alikes from other scripts,
  pictures of text and words split across several messages are out of scope.
- Accents are dropped only on Latin letters. Marks in other scripts are part
  of the spelling and are kept.
- Spaced-out letters are joined when three or more single characters are
  separated by the same separator and at least two of them are letters.
  With `split_letters` it takes four, so "s e x" and "b t c" stay apart;
  neither rule joins a word split into pieces ("fr ee", "bit coin"), letters
  separated by commas, or dotted letters that end in a dot ("f.r.e.e.").
- Leetspeak covers the common substitutions (0 o, 1 i, 3 e, 4 a, 5 s, 7 t,
  8 b, 9 g, @ a, $ s, ! i, | l, € e), not every variant. In context
  (`leet_in_context`) a stand-in only at the start or the end of a word
  ("1nvest", "fre3"), a lone "5", "7", "8" or "9" ("lo7tery") and a mixed-case
  word ("fR33") are left as written; `contains` still matches them.
- Findings come without a dictionary, so a finding says a word is written
  in a disguised way, not that the word is bad. Leetspeak in a user name
  ("p4tr1ck"), letter-spaced headings ("S A L E") and bold mathematical
  letters used for emphasis are reported like any other; that is why most of
  them are `Low` or `Medium`.
- Not reported: accents used as a disguise ("frée"), because that is how
  French is written; a word wholly in look-alike letters of one alphabet;
  flags that happen to spell a word (🇫🇷🇪🇪 shows as two flags); upside-down
  letters, Braille and other look-alikes outside the alphabets above.
- An accident looks like a trick: a Latin "c" typed in a Russian word (the
  two share a key) is reported as `mixed_script` with `High` confidence.
- The map of `unmask_mapped` belongs to the string it came with; a space
  that unmasking added (around hidden tag text or an emoji word) maps to an
  empty span.
- `contains` unmasks each word on every call. For a long word list and many
  messages, keep the list short or call `unmask` once and match its output
  yourself.

### Same answers as the Python package

This crate is a port of the Python package
[targa-unmask](https://github.com/targaxyz/targa-unmask-py) 0.1.1, and
`unmask`, `contains` and `tricks` give the same answers with the original
options: the tests replay the answers recorded from Python
(`tests/vectors.json`). Positions, findings and the five newer options were
added here first; `tests/innocent.json` and `tests/disguised.json` are there
for the other packages to replay. The one place they can differ is characters newer
than the Unicode version of the Python that runs the package: Python reads
normalization, general categories and lower-casing from the interpreter,
while this crate uses the `unicode-normalization` crate, general categories
bundled in `src/tables.rs` (Unicode 16.0.0) and the lower-casing of the Rust
standard library. For such a character, for example a letter added in
Unicode 17, the styled-letter step may fold it here and leave it alone there.

## Compared with decancer and rustrict

- [decancer](https://crates.io/crates/decancer) turns confusable and styled
  characters into plain ones and covers many more characters and scripts
  than this crate. By default it also turns real Cyrillic, Greek and other
  non-Latin text into Latin look-alikes; its `retain_*` options keep the
  scripts you name. Its result is a `CuredString` that you compare with
  `contains`, `find` or `censor`, with leetspeak matched during comparison.
  Choose it when you want the widest homoglyph coverage or bindings for
  other languages.
- [rustrict](https://crates.io/crates/rustrict) is a profanity filter: it
  ships its own word list with severities, censors text and resists evasion
  by spacing, accents, confusable characters and repeated letters, with care
  for false positives. Its own README lists it as mostly English. Choose it
  when you want a ready-made filter for bad language.
- targa-unmask ships no word list and makes no decision. It keeps real text
  in other alphabets intact, folding look-alike letters only inside a word
  that mixes alphabets, joins spaced-out letters, tells you which tricks a
  text used, and gives the same answers as its Python and JavaScript
  packages, so one word list behaves the same on every platform. It also
  maps the unmasked text back to the original and reports each disguised
  word with a confidence and reasons.

No speed comparison is made here: none was measured.

## Dependencies

- [`unicode-normalization`](https://crates.io/crates/unicode-normalization):
  the NFKC, NFD and NFC forms, which turn styled letters into plain ones and
  separate accents from letters. The Rust standard library has no
  normalization.

- [`targa-finding`](https://github.com/targaxyz/targa-rs): the `Finding`
  type shared by the Targa tools. It has no dependencies of its own; with
  the `serde` feature it pulls in `serde`.

Those are the only two. Scripts, default-ignorable characters, confusables and
general categories are bundled as static tables. `serde_json` is used by the
tests only, to read `tests/vectors.json` and `data/data.json`.

## How the data is updated

`data/data.json` is a copy of the file the Python package builds from the
Unicode Character Database and UTS #39 confusables, **Unicode version
18.0.0** (scripts, default-ignorable code points, single-letter confusable
prototypes and Latin small capitals), © Unicode, Inc., used under the Unicode
License v3 ([LICENSE-UNICODE](LICENSE-UNICODE)). `src/tables.rs` is generated
from it, together with the general categories of the Python that runs the
script, and is compiled into the crate.

To refresh both after the Python package updates its data:

```sh
python3 scripts/update_data.py ../targa-unmask   # copy data.json, rewrite src/tables.rs
cargo test                                       # the tables match the data, the vectors still pass
```

`tests/vectors.json` is a copy of `test/vectors.json` from
[targa-unmask-js](https://github.com/targaxyz/targa-unmask-js), written by
its `scripts/make-vectors.py` from the Python package.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo +1.71 test --locked --all-features               # the oldest supported Rust
cargo +nightly fuzz run unmask -- -max_total_time=60   # needs cargo-fuzz
python3 scripts/make_corpora.py                        # rewrite the two corpora
```

## Licence

MIT, see [LICENSE](LICENSE). Unicode data under the Unicode License v3, see
[LICENSE-UNICODE](LICENSE-UNICODE).

Built and used by Targa (https://targa.dev)
