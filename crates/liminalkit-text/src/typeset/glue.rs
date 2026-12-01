//! Word spaces as glue: a natural width, and how far it may stretch and
//! shrink.
//!
//! The model is TeX's (Knuth, *TeX and METAFONT: New Directions in
//! Typesetting*, 1979, part 2 chapter 12). A space is not a fixed gap but a
//! triple: the width that looks best, the most that may be added before the
//! line looks loose, and the most that may be taken away before words run
//! together. A justified line shares its slack among its spaces in
//! proportion to their stretch, and how hard it had to pull is the line's
//! *badness*, which is what an optimising line breaker minimises.
//!
//! The numbers follow the same book and the compositors' rules it agrees
//! with (Barron and Rees, *Text Processing and Typesetting with UNIX*, 1987,
//! p. 250: an ideal word space of a quarter em, never under a sixth, never
//! over a half). A face's own space is taken as the natural width; it may
//! stretch by half of itself and shrink by a third, which for a quarter-em
//! space is that range.
//!
//! After a sentence's end the space is no wider, but it is readier to
//! stretch and less ready to shrink: TeX's *space factor*. That puts the
//! extra room of a loose line where a reader expects a pause.

/// One stretchable space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glue {
    /// The width that looks best: the face's own space.
    pub natural: f32,
    /// The most that may be added before the line looks loose.
    pub stretch: f32,
    /// The most that may be removed before words run together.
    pub shrink: f32,
}

/// How far a word space may stretch and shrink, as shares of the face's own
/// space: the limits a justified line is set within, and what its looseness
/// is measured against when a paragraph's breaks are chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WordSpace {
    /// The most a space may grow by, as a share of itself.
    pub stretch: f32,
    /// The most it may close by.
    pub shrink: f32,
}

impl WordSpace {
    /// Half as wide again, or a third narrower: 67% to 150% of the face's
    /// space. TeX's and the compositors' range (Knuth 1979; Barron and Rees
    /// 1987, p. 250: a quarter em, never under a sixth, never over a half).
    /// Lines may be set tight, which keeps more words on a line and fewer
    /// hyphens.
    pub const CLOSE: WordSpace = WordSpace {
        stretch: 0.5,
        shrink: 1.0 / 3.0,
    };

    /// 85% to 125% of the face's space: "Minimum 85 percent / Optimum 100
    /// percent / Maximum 125 percent" (Felici, *The Complete Manual of
    /// Typography*, 2nd ed. 2012, p. 148). Spaces stay nearer their drawn
    /// width and more alike from line to line; the price is more hyphens,
    /// and on a narrow measure more lines that cannot be kept within it.
    pub const EVEN: WordSpace = WordSpace {
        stretch: 0.25,
        shrink: 0.15,
    };
}

impl Default for WordSpace {
    fn default() -> WordSpace {
        WordSpace::CLOSE
    }
}

impl Glue {
    /// The glue of a word space `natural` pixels wide whose
    /// [space factor](space_factor) is `factor`, within
    /// [`WordSpace::CLOSE`].
    pub fn word_space(natural: f32, factor: f32) -> Glue {
        Glue::word_space_within(natural, factor, WordSpace::CLOSE)
    }

    /// [`word_space`](Self::word_space) within other limits.
    pub fn word_space_within(natural: f32, factor: f32, limits: WordSpace) -> Glue {
        let factor = factor.max(1.0);
        Glue {
            natural,
            stretch: natural * limits.stretch * factor,
            shrink: natural * limits.shrink / factor,
        }
    }
}

/// How ready the space at byte `space` of `text` is to stretch, from what
/// stands before it: 3 after a full stop, question or exclamation mark, 2
/// after a colon, 1.5 after a semicolon, 1.25 after a comma, 1 otherwise.
///
/// Closing quotes and brackets are looked through, so `end.") Next` counts
/// as a sentence end. A full stop after a capital letter does not: that is
/// an initial (`P. A. M. Dirac`), not the end of a sentence.
pub fn space_factor(text: &str, space: usize) -> f32 {
    let mut before = text[..space].chars().rev().peekable();
    while before
        .next_if(|c| matches!(c, ')' | ']' | '\'' | '"' | '\u{2019}' | '\u{201D}'))
        .is_some()
    {}
    match before.next() {
        Some('.' | '?' | '!') => match before.next() {
            Some(letter) if letter.is_uppercase() => 1.0,
            _ => 3.0,
        },
        Some(':') => 2.0,
        Some(';') => 1.5,
        Some(',') => 1.25,
        _ => 1.0,
    }
}

/// How bad a line is that had to change its spaces by `slack` pixels
/// (positive: stretched) with `stretch` and `shrink` available: TeX's
/// `100 r^3`, where `r` is the share of the available change used. 100 is a
/// line pulled exactly to its limit; `None` is a line that cannot be set at
/// all, because it would have to shrink further than its spaces allow.
pub fn badness(slack: f32, stretch: f32, shrink: f32) -> Option<f32> {
    if slack >= 0.0 {
        let ratio = slack / stretch.max(1e-4);
        return Some((100.0 * ratio * ratio * ratio).min(1.0e7));
    }
    if -slack > shrink + 0.01 {
        return None;
    }
    let ratio = -slack / shrink.max(1e-4);
    Some(100.0 * ratio * ratio * ratio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quarter_em_space_ranges_from_a_sixth_to_three_eighths() {
        let glue = Glue::word_space(0.25, 1.0);
        assert!((glue.natural - glue.shrink - 1.0 / 6.0).abs() < 1e-6);
        assert!((glue.natural + glue.stretch - 0.375).abs() < 1e-6);
    }

    #[test]
    fn the_space_after_a_sentence_stretches_three_times_as_readily() {
        let text = "End. Next, then; so: yes? P. A. Dirac said \"no.\" Fine";
        let factor = |needle: &str| {
            let at = text.find(needle).unwrap() + needle.len();
            assert_eq!(&text[at..at + 1], " ");
            space_factor(text, at)
        };
        assert_eq!(factor("End."), 3.0);
        assert_eq!(factor("Next,"), 1.25);
        assert_eq!(factor("then;"), 1.5);
        assert_eq!(factor("so:"), 2.0);
        assert_eq!(factor("yes?"), 3.0);
        assert_eq!(factor("P."), 1.0, "an initial");
        assert_eq!(factor("A."), 1.0);
        assert_eq!(factor("Dirac"), 1.0);
        assert_eq!(factor("\"no.\""), 3.0, "through the closing quote");
        let after = Glue::word_space(6.0, 3.0);
        assert_eq!(
            (after.natural, after.stretch, after.shrink),
            (6.0, 9.0, 2.0 / 3.0)
        );
    }

    #[test]
    fn badness_is_a_hundred_at_the_limit_and_eight_hundred_at_twice_it() {
        // The book's own figures (part 2, p. 55).
        assert_eq!(badness(3.0, 3.0, 1.0), Some(100.0));
        assert_eq!(badness(6.0, 3.0, 1.0), Some(800.0));
        assert_eq!(badness(-1.0, 3.0, 1.0), Some(100.0));
        assert_eq!(badness(-1.5, 3.0, 1.0), None, "cannot shrink that far");
        assert_eq!(badness(0.0, 3.0, 1.0), Some(0.0));
    }
}
