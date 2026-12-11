# Changelog

All notable changes to this crate are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). The version number
follows the Python package `targa-unmask` it is ported from.

## [Unreleased]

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

[Unreleased]: https://github.com/targaxyz/targa-unmask-rs/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/targaxyz/targa-unmask-rs/releases/tag/v0.1.1
