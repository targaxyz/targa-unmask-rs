# Changelog

All notable changes to this crate are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Versions 0.1.x
followed the Python package `targa-unmask` this crate is ported from.

## [Unreleased]

## [0.2.1] - 2026-12-11

### Changed

- Test corpora now use fictional or unassigned phone ranges, example domains,
  sample mailboxes and demo handles, so no test entry can point at a real
  person or account. Their shared home is
  [targa-testdata](https://github.com/targaxyz/targa-testdata). No change to
  the library.

## [0.2.0] - 2026-12-11

`unmask`, `contains` and `tricks` give the same answers as in 0.1.1; the
recorded answers in `tests/vectors.json` still pass unchanged.

### Added

- `unmask_mapped(text, &Options) -> Unmasked`: the same text as `unmask`
  with a map back to the original. `Unmasked::original_span(range)` turns a
  byte range of the unmasked text into the byte range of the original it
  came from, through multi-byte characters, removed characters, characters
  that expand and characters that combine.
- `findings(text)` and `findings_with(text, &Options)`: one `Finding` for
  each disguised word, with the trick as its label, the plain word, its span
  in the original, a confidence and reasons with stable codes. `Finding`,
  `Kind`, `Confidence`, `Span` and `Reason` come from the `targa-finding`
  crate and are re-exported.
- `Options::split_letters`: letters split by any mix of separators, one per
  line included, without joining lists, initials, abbreviations or
  one-letter words.
- `Options::tags`: text hidden in Unicode tag characters is decoded;
  subdivision flags are left alone.
- `Options::emoji_letters`: lone regional-indicator letters, squared emoji
  words (🆓), circled digits without a plain form, and ⭕ ❌ 💲 © ® between
  letters.
- `Options::leet_in_context`: leetspeak read only where the context shows
  it, never in plain numbers, prices, dates or versions.
- `Options::strike_through`: a strike-through is dropped in every script.
- `Options::thorough()`: the defaults plus the five switches above.
- `serde` feature: `Serialize` and `Deserialize` for the finding types.
- `tests/innocent.json` (457 ordinary lines, none with a medium or high
  finding) and `tests/disguised.json` (472 disguised lines, 93.4% caught,
  76.9% at medium or high), replayed by the tests and written by
  `scripts/make_corpora.py`.

### Changed

- `Options` has five new public fields, all off by default. Code that
  builds it with a struct literal needs `..Options::new()`; the builder
  methods and `Options::default()` work as before.
- New dependency: `targa-finding`.

## [0.1.1] - 2026-12-11

### Added

- First release: a port of the Python package `targa-unmask` 0.1.1 with the
  same answers, checked by replaying the answers recorded from Python
  (`tests/vectors.json`).
- `unmask(text, &Options)`: plain text for matching, with invisible
  characters, styled letters, accents on Latin letters, spaced-out letters
  and mixed alphabets undone; leetspeak with `Options::leet`.
- `contains(text, words)`: the words or phrases found as whole words,
  tolerant of every trick including leetspeak and look-alike letters.
- `tricks(text)`: the set of `Trick`s a text uses.
- `UNICODE_VERSION`: version of the bundled Unicode data (18.0.0).
- Linear time on any input and no panics: hand-written scanners instead of
  regular expressions, a test with pathological inputs and a fuzz target.

[Unreleased]: https://github.com/targaxyz/targa-unmask-rs/compare/v0.2.1...HEAD
[0.2.1]: https://github.com/targaxyz/targa-unmask-rs/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/targaxyz/targa-unmask-rs/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/targaxyz/targa-unmask-rs/releases/tag/v0.1.1
