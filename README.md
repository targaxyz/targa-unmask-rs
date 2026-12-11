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

Rust 1.71 or later. No `unsafe`, one dependency.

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
| `Trick::ALL`, `Trick::as_str()` | All tricks, and their names as in the Python and JavaScript packages (`"mixed_script"`). |
| `UNICODE_VERSION` | Version of the bundled script and confusables data. |

Every function takes time linear in the length of the text (`contains`:
times the length of each word) and never panics, whatever the input. There
is no regular-expression engine inside; the scanners are written by hand, and
a fuzz target (`fuzz/`) and a test with pathological inputs keep it that way.

## Options

`Options::default()` is `leet: false, accents: true, lower: true`. Set fields
directly or chain `Options::new().leet(true)`.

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
- Leetspeak covers the common substitutions (0 o, 1 i, 3 e, 4 a, 5 s, 7 t,
  8 b, 9 g, @ a, $ s, ! i, | l, € e), not every variant.
- `contains` unmasks each word on every call. For a long word list and many
  messages, keep the list short or call `unmask` once and match its output
  yourself.

### Same answers as the Python package

This crate is a port of the Python package
[targa-unmask](https://github.com/targaxyz/targa-unmask) and gives the same
answers: the tests replay the answers recorded from Python
(`tests/vectors.json`). The one place they can differ is characters newer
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
  packages, so one word list behaves the same on every platform.

No speed comparison is made here: none was measured.

## Dependencies

- [`unicode-normalization`](https://crates.io/crates/unicode-normalization):
  the NFKC, NFD and NFC forms, which turn styled letters into plain ones and
  separate accents from letters. The Rust standard library has no
  normalization.

That is the only one. Scripts, default-ignorable characters, confusables and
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
cargo clippy --all-targets -- -D warnings
cargo test
cargo +nightly fuzz run unmask -- -max_total_time=60   # needs cargo-fuzz
```

## Licence

MIT, see [LICENSE](LICENSE). Unicode data under the Unicode License v3, see
[LICENSE-UNICODE](LICENSE-UNICODE).

Built and used by Targa (https://targa.dev)
