//! Unmasked text that knows where each of its characters came from.

use core::ops::Range;

use targa_finding::Span;

use crate::mapped::Cell;

/// Unmasked text together with a map back to the original, as returned by
/// [`unmask_mapped`](crate::unmask_mapped).
///
/// Run your own matcher (a word list, a phone-number or link finder) on
/// [`text`](Self::text), then ask [`original_span`](Self::original_span)
/// where a match sits in what the person actually wrote.
///
/// ```
/// use targa_unmask::{unmask_mapped, Options};
///
/// let original = "Get ｆ.ｒ.ｅ.ｅ coins";
/// let unmasked = unmask_mapped(original, &Options::default());
/// assert_eq!(unmasked.text, "get free coins");
///
/// let at = unmasked.text.find("free").unwrap();
/// let span = unmasked.original_span(at..at + 4);
/// assert_eq!(span.slice(original), Some("ｆ.ｒ.ｅ.ｅ"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmasked {
    /// The unmasked text: the same string [`unmask`](crate::unmask) returns
    /// for the same options.
    ///
    /// The map belongs to this exact string. If you change it, the positions
    /// [`original_span`](Self::original_span) returns no longer mean anything.
    pub text: String,
    /// For each character of `text`: its first byte in `text`, then the bytes
    /// of the original it stands for.
    map: Vec<(usize, usize, usize)>,
    /// Length of `text` when the map was made.
    len: usize,
}

impl Unmasked {
    pub(crate) fn new(cells: &[Cell]) -> Self {
        let mut text = String::with_capacity(cells.len());
        let mut map = Vec::with_capacity(cells.len());
        for cell in cells {
            map.push((text.len(), cell.start, cell.end));
            text.push(cell.c);
        }
        let len = text.len();
        Unmasked { text, map, len }
    }

    /// The bytes of the original text that a byte range of
    /// [`text`](Self::text) came from.
    ///
    /// The span starts at the first original character behind the range and
    /// ends after the last one, so it also covers what was removed between
    /// them: separators inside a spaced-out word, zero-width characters,
    /// strike-through marks. It always falls on character boundaries of the
    /// original, whatever the range: a range that cuts a character in half
    /// counts the whole character, and a range past the end is cut short. An
    /// empty range gives an empty span at the matching place, and so does a
    /// space that unmasking added to set hidden tag text or an emoji word
    /// apart from its neighbours.
    ///
    /// One character of the original may become several ("ﬁ" becomes "fi")
    /// and several may become one ("e" and a combining accent); either way
    /// the span covers every original character involved.
    ///
    /// ```
    /// use targa_unmask::{unmask_mapped, Options, Span};
    ///
    /// // A zero-width space, a ligature and a Cyrillic "е".
    /// let original = "pro\u{200B}ﬁt is fr\u{435}e";
    /// let unmasked = unmask_mapped(original, &Options::default());
    /// assert_eq!(unmasked.text, "profit is free");
    ///
    /// assert_eq!(unmasked.original_span(0..6).slice(original), Some("pro\u{200B}ﬁt"));
    /// // "f" alone is half of the ligature: the span covers the ligature.
    /// assert_eq!(unmasked.original_span(3..4).slice(original), Some("ﬁ"));
    /// assert_eq!(unmasked.original_span(10..14).slice(original), Some("fr\u{435}e"));
    ///
    /// // Never panics: out-of-range input is cut to the text.
    /// assert_eq!(unmasked.original_span(10..999).slice(original), Some("fr\u{435}e"));
    /// assert_eq!(unmasked.original_span(999..999), Span::new(original.len(), original.len()));
    /// ```
    #[must_use]
    pub fn original_span(&self, range: Range<usize>) -> Span {
        let start = range.start.min(self.len);
        let end = range.end.min(self.len).max(start);
        // The character `start` is in, and the first one at or after `end`.
        let first = self
            .map
            .partition_point(|&(at, _, _)| at <= start)
            .saturating_sub(1);
        let last = self.map.partition_point(|&(at, _, _)| at < end);
        if start == end {
            let at = match self.map.get(first) {
                Some(&(_, from, _)) if start < self.len => from,
                _ => self.map.last().map_or(0, |&(_, _, to)| to),
            };
            return Span::new(at, at);
        }
        // Combining marks can change places, so look at every character.
        let chars = self.map.get(first..last).unwrap_or(&[]);
        let from = chars.iter().map(|&(_, from, _)| from).min().unwrap_or(0);
        let to = chars.iter().map(|&(_, _, to)| to).max().unwrap_or(from);
        Span::new(from, to)
    }

    /// The unmasked text, dropping the map.
    ///
    /// ```
    /// use targa_unmask::{unmask, unmask_mapped, Options};
    ///
    /// let options = Options::default();
    /// assert_eq!(unmask_mapped("F R E E", &options).into_text(), unmask("F R E E", &options));
    /// ```
    #[must_use]
    pub fn into_text(self) -> String {
        self.text
    }
}
