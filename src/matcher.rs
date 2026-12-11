//! Whole-word matching for `contains`, tolerant of leetspeak and look-alikes.

use crate::chars::{is_alnum, latin_letter};

/// What may stand in for each letter.
fn stand_ins(letter: char) -> &'static str {
    match letter {
        'a' => "4@",
        'b' => "8",
        'e' => "3€",
        'g' => "9",
        'i' => "1!|",
        'l' => "1|",
        'o' => "0",
        's' => "5$",
        't' => "7+",
        _ => "",
    }
}

/// One character of the unmasked word: itself, a stand-in, or a look-alike
/// letter of another alphabet.
fn reads_as(c: char, letter: char) -> bool {
    c == letter || stand_ins(letter).contains(c) || latin_letter(c) == Some(letter)
}

/// An unmasked word or phrase, ready to be looked for in unmasked text.
pub(crate) struct Pattern {
    /// The unmasked word. A space stands for any run of characters that are
    /// neither letters nor numbers, including none.
    key: Vec<char>,
}

impl Pattern {
    /// `None` when nothing is left of the word once it is unmasked.
    pub(crate) fn new(unmasked_word: &str) -> Option<Self> {
        let key: Vec<char> = unmasked_word.chars().collect();
        (!key.is_empty()).then_some(Self { key })
    }

    /// Whether the word occurs in `text` as a whole word.
    ///
    /// Follows every way the word could match at once, so the time is bounded
    /// by `text.len() * key.len()` whatever the input.
    pub(crate) fn is_in(&self, text: &[char]) -> bool {
        let key = &self.key;
        let len = key.len();
        // States are positions in the key: `current` holds the ones reached
        // before the character being read. `seen[s] == stamp` marks a member.
        let mut current: Vec<usize> = Vec::new();
        let mut next: Vec<usize> = Vec::new();
        let mut seen = vec![usize::MAX; len + 1];
        let add = |list: &mut Vec<usize>, seen: &mut [usize], stamp: usize, mut state: usize| {
            loop {
                if seen[state] == stamp {
                    return;
                }
                seen[state] = stamp;
                list.push(state);
                // A gap may be empty: being before it is also being after it.
                if state < len && key[state] == ' ' {
                    state += 1;
                } else {
                    return;
                }
            }
        };
        for (i, &c) in text.iter().enumerate() {
            let boundary = !is_alnum(c);
            // A match may start here if no letter or number comes before.
            if i == 0 || !is_alnum(text[i - 1]) {
                add(&mut current, &mut seen, 2 * i, 0);
            }
            next.clear();
            for &state in &current {
                if state == len {
                    if boundary {
                        return true;
                    }
                } else if key[state] == ' ' {
                    if boundary {
                        add(&mut next, &mut seen, 2 * i + 1, state);
                    }
                } else if reads_as(c, key[state]) {
                    add(&mut next, &mut seen, 2 * i + 1, state + 1);
                }
            }
            core::mem::swap(&mut current, &mut next);
        }
        current.contains(&len)
    }
}
