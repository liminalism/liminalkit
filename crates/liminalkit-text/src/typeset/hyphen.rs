//! Finding where a word may be hyphenated.
//!
//! A justified column without hyphenation has to open its spaces wide
//! whenever a long word misses the line, and the narrower the column the
//! worse it gets. The remedy is as old as type: break the word. Where a word
//! may be broken is a fact about the language, and this module holds none
//! of it. It holds the method, Liang's (the one TeX has used since 1982),
//! and takes the language as data: a list of patterns such as `hy3ph` and
//! `1na`, in the format TeX's pattern files use.
//!
//! A pattern is letters with digits between them. Every pattern found in a
//! word, with a dot standing for each end of the word, lays its digits over
//! the gaps between the word's letters; where patterns disagree the larger
//! digit wins; and a gap whose final digit is odd is a place to break.
//! Patterns therefore both allow breaks and forbid them, and a few thousand
//! of them describe a language to within a percent or so. What they miss
//! goes in a list of exceptions, written with their hyphens (`as-so-ciate`).
//!
//! The typesetting books' rules are applied on top, whatever the patterns
//! say (Knuth 1979, appendix H; Barron and Rees 1987, p. 250; Kleper):
//!
//! * at least two letters stay before a break and three go after it;
//! * a word of fewer than five letters is not broken;
//! * a word with a capital is not broken: it is probably a name;
//! * a word that carries a soft hyphen is broken there and nowhere else.
//!
//! This crate ships no patterns. An application embeds the file for its
//! language (TeX's are freely redistributable, each under its own notice)
//! and builds a [`Hyphenator`] once; [`Hyphenating`] then offers the breaks
//! to any line breaker as a [`Segmenter`].

use super::paragraph::{BreakOpportunity, Segmenter};
use std::collections::HashMap;

/// A language's hyphenation, built from its patterns.
#[derive(Debug, Clone)]
pub struct Hyphenator {
    /// A pattern's letters to its digits: one more digit than letters, the
    /// first standing before the first letter.
    patterns: HashMap<Box<str>, Box<[u8]>>,
    /// A whole word to the letter counts its breaks follow.
    exceptions: HashMap<Box<str>, Vec<usize>>,
    /// The most letters any pattern has: no need to look for longer ones.
    longest: usize,
    /// Letters that must stay before a break, and go after it.
    pub left_min: usize,
    pub right_min: usize,
    /// Words shorter than this are left whole.
    pub shortest_word: usize,
}

impl Hyphenator {
    /// A hyphenator from `patterns` (one to a line or separated by spaces,
    /// as in a TeX pattern file's body) and `exceptions` (words written
    /// with their hyphens). Lines starting with `%` are comments.
    pub fn from_patterns(patterns: &str, exceptions: &str) -> Hyphenator {
        let words = |text: &'_ str| -> Vec<String> {
            text.lines()
                .filter(|line| !line.trim_start().starts_with('%'))
                .flat_map(str::split_whitespace)
                .map(str::to_lowercase)
                .collect()
        };
        let mut table = HashMap::new();
        let mut longest = 0;
        for pattern in words(patterns) {
            let mut letters = String::new();
            let mut digits = vec![0u8];
            for character in pattern.chars() {
                match character.to_digit(10) {
                    Some(digit) => *digits.last_mut().expect("never empty") = digit as u8,
                    None => {
                        letters.push(character);
                        digits.push(0);
                    }
                }
            }
            longest = longest.max(letters.chars().count());
            table.insert(letters.into_boxed_str(), digits.into_boxed_slice());
        }
        let mut listed = HashMap::new();
        for exception in words(exceptions) {
            let mut breaks = Vec::new();
            let mut letters = 0;
            for character in exception.chars() {
                if character == '-' {
                    breaks.push(letters);
                } else {
                    letters += 1;
                }
            }
            listed.insert(exception.replace('-', "").into_boxed_str(), breaks);
        }
        Hyphenator {
            patterns: table,
            exceptions: listed,
            longest,
            left_min: 2,
            right_min: 3,
            shortest_word: 5,
        }
    }

    /// How many patterns it holds.
    pub fn len(&self) -> usize {
        self.patterns.len()
    }

    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    /// Where `word` may be broken, as byte offsets into it: a hyphen goes
    /// before each. Empty for a word that is too short, has a capital or
    /// anything that is not a letter, or simply has no break.
    pub fn breaks(&self, word: &str) -> Vec<usize> {
        let letters: Vec<(usize, char)> = word.char_indices().collect();
        let count = letters.len();
        let plain = letters
            .iter()
            .all(|&(_, c)| c.is_alphabetic() && !c.is_uppercase());
        if count < self.shortest_word || !plain {
            return Vec::new();
        }
        let after: Vec<usize> = match self.exceptions.get(word) {
            Some(listed) => listed.clone(),
            None => self.pattern_breaks(&letters),
        };
        after
            .into_iter()
            .filter(|&n| n >= self.left_min && count - n >= self.right_min)
            .map(|n| letters[n].0)
            .collect()
    }

    /// The letter counts after which the patterns allow a break.
    fn pattern_breaks(&self, letters: &[(usize, char)]) -> Vec<usize> {
        // The word between two dots, and a digit for every gap, the ends
        // included: `levels[k]` stands before character `k` of the dotted
        // word.
        let dotted: Vec<char> = std::iter::once('.')
            .chain(letters.iter().map(|&(_, c)| c))
            .chain(std::iter::once('.'))
            .collect();
        let mut levels = vec![0u8; dotted.len() + 1];
        let mut piece = String::new();
        for start in 0..dotted.len() {
            piece.clear();
            for (length, character) in dotted[start..].iter().take(self.longest).enumerate() {
                piece.push(*character);
                let Some(digits) = self.patterns.get(piece.as_str()) else {
                    continue;
                };
                debug_assert_eq!(digits.len(), length + 2);
                for (offset, &digit) in digits.iter().enumerate() {
                    let level = &mut levels[start + offset];
                    *level = (*level).max(digit);
                }
            }
        }
        // Gap `k` of the dotted word is after `k - 1` letters of the word.
        (1..letters.len())
            .filter(|&n| levels[n + 1] % 2 == 1)
            .collect()
    }
}

/// A [`Segmenter`] that adds a language's hyphen points to another's
/// breaks. A line broken at one of them is set with a hyphen, and a line
/// breaker that weighs its choices ([`BreakMode::Optimal`]) takes one only
/// where it is worth its penalty.
///
/// [`BreakMode::Optimal`]: super::BreakMode::Optimal
pub struct Hyphenating<S> {
    pub inner: S,
    pub hyphenator: Hyphenator,
}

impl<S: Segmenter> Segmenter for Hyphenating<S> {
    fn opportunities(&self, text: &str, out: &mut Vec<BreakOpportunity>) {
        let first = out.len();
        self.inner.opportunities(text, out);
        let mut added = Vec::new();
        let mut start = None;
        // Each run of letters is a word; a soft hyphen is part of the word
        // it is in, and settles that word's breaks by itself.
        let ends = text
            .char_indices()
            .chain(std::iter::once((text.len(), ' ')));
        for (offset, character) in ends {
            let in_word = character.is_alphabetic() || character == '\u{00AD}';
            match (start, in_word) {
                (None, true) => start = Some(offset),
                (Some(from), false) => {
                    start = None;
                    let word = &text[from..offset];
                    if word.contains('\u{00AD}') {
                        continue;
                    }
                    added.extend(
                        self.hyphenator
                            .breaks(word)
                            .into_iter()
                            .map(|at| BreakOpportunity::hyphen(from + at)),
                    );
                }
                _ => {}
            }
        }
        if added.is_empty() {
            return;
        }
        // Both lists are in order; so must the whole be.
        out.extend(added);
        out[first..].sort_by_key(|opportunity| opportunity.offset);
    }
}

#[cfg(test)]
mod tests {
    use super::super::paragraph::DefaultSegmenter;
    use super::*;

    /// A handful of Liang's English patterns: enough for the words below.
    const PATTERNS: &str = "% a comment\nhy3ph he2n hena4 hen5at 1na n2at 1tio 2io o2n\n\
        1ci 2c1it 1er1 4m1p pu2t 3pute 1ta 5tab 2ab ab3l b1le";

    fn hyphenator() -> Hyphenator {
        Hyphenator::from_patterns(PATTERNS, "ta-ble as-so-ciate")
    }

    fn hyphenated(word: &str) -> String {
        let breaks = hyphenator().breaks(word);
        let mut out = String::new();
        for (offset, character) in word.char_indices() {
            if breaks.contains(&offset) {
                out.push('-');
            }
            out.push(character);
        }
        out
    }

    #[test]
    fn patterns_overlay_their_digits_and_odd_ones_break() {
        // The classic: hy3ph, he2n, hena4, hen5at, 1na, n2at, 1tio, 2io, o2n.
        assert_eq!(hyphenated("hyphenation"), "hy-phen-ation");
    }

    #[test]
    fn two_letters_stay_and_three_go_whatever_the_patterns_say() {
        // "1er1" would break before and after "er" at the very end.
        assert_eq!(hyphenated("computer"), "com-puter");
        let mut loose = hyphenator();
        loose.right_min = 2;
        assert!(
            loose.breaks("computer").contains(&6),
            "com-put-er allowed then"
        );
    }

    #[test]
    fn exceptions_capitals_and_short_words() {
        assert_eq!(hyphenated("associate"), "as-so-ciate", "as the list says");
        assert_eq!(hyphenated("table"), "ta-ble");
        assert_eq!(
            hyphenated("Hyphenation"),
            "Hyphenation",
            "a name is left whole"
        );
        assert_eq!(hyphenated("tabs"), "tabs", "too short");
        assert_eq!(hyphenated("hyphen8tion"), "hyphen8tion", "not a word");
        assert_eq!((hyphenator().len(), hyphenator().is_empty()), (20, false));
    }

    /// TeX's American English patterns, from the unpublished fixtures
    /// crate's files: the method against real data.
    #[test]
    fn the_american_english_patterns_hyphenate_as_tex_does() {
        let english = Hyphenator::from_patterns(
            include_str!("../../../liminalkit-test-fonts/hyphenation/hyph-en-us.pat.txt"),
            include_str!("../../../liminalkit-test-fonts/hyphenation/hyph-en-us.hyp.txt"),
        );
        assert!(english.len() > 4000);
        let set = |word: &str| {
            let breaks = english.breaks(word);
            let mut out = String::new();
            for (offset, character) in word.char_indices() {
                if breaks.contains(&offset) {
                    out.push('-');
                }
                out.push(character);
            }
            out
        };
        // As TeX sets them (\showhyphens), with two letters kept before a
        // break and three after.
        for expected in [
            "hy-phen-ation",
            "com-puter",
            "al-go-rithm",
            "type-set-ting",
            "ap-point-ment",
            "de-posit",
            "re-port",
            "as-so-ciate",
            "ta-ble",
            // Listed as an exception with no break: the noun and the verb
            // divide differently.
            "project",
            "through",
            "strength",
        ] {
            assert_eq!(set(&expected.replace('-', "")), expected);
        }
    }

    #[test]
    fn a_hyphenating_segmenter_adds_hyphen_points_in_order() {
        let segmenter = Hyphenating {
            inner: DefaultSegmenter,
            hyphenator: hyphenator(),
        };
        let text = "a hyphenation of extra\u{AD}ordinary table";
        let mut found = Vec::new();
        segmenter.opportunities(text, &mut found);
        assert!(found.windows(2).all(|pair| pair[0].offset < pair[1].offset));
        let hyphens: Vec<&str> = found
            .iter()
            .filter(|o| o.hyphen)
            .map(|o| &text[..o.offset])
            .collect();
        // hy-phen-ation; the soft hyphen, and nothing else in its word;
        // ta-ble.
        assert_eq!(
            hyphens,
            [
                "a hy",
                "a hyphen",
                "a hyphenation of extra\u{AD}",
                "a hyphenation of extra\u{AD}ordinary ta"
            ]
        );
    }
}
