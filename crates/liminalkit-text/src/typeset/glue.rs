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

/// Stretch as a share of a space's natural width.
const STRETCH: f32 = 0.5;
/// Shrink as a share of a space's natural width.
const SHRINK: f32 = 1.0 / 3.0;

impl Glue {
    /// The glue of a word space `natural` pixels wide whose
    /// [space factor](space_factor) is `factor`.
    pub fn word_space(natural: f32, factor: f32) -> Glue {
        let factor = factor.max(1.0);
        Glue {
            natural,
            stretch: natural * STRETCH * factor,
            shrink: natural * SHRINK / factor,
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
