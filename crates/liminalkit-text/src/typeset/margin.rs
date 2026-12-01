//! Optical margins: the marks that hang past the edge of a column.
//!
//! A column's edge is straight when its letters line up, not when its
//! boxes do. A full stop, a hyphen or a quotation mark at the end of a line
//! is mostly white, and set flush it makes the edge look dented; hung
//! partly or wholly outside the measure, the edge reads as straight.
//! [`protrusion`] says how much of each such mark hangs.

/// How much of `character` stands outside the text's edge when it begins a
/// line (the first number) or ends one (the second), as a fraction of its
/// own width. Zero for letters, figures and spaces.
///
/// The marks and their order of size follow the compositors' practice of
/// hanging punctuation: light marks most, tall ones least. The fractions
/// themselves are this crate's; [`LayoutOptions::with_optical_margins`]
/// scales them.
///
/// [`LayoutOptions::with_optical_margins`]: super::LayoutOptions::with_optical_margins
pub fn protrusion(character: char) -> (f32, f32) {
    match character {
        '.' | ',' => (0.0, 0.7),
        '-' | '\u{2010}' | '\u{2011}' => (0.0, 0.7),
        '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' => (0.7, 0.7),
        '"' | '\u{201C}' | '\u{201D}' | '\u{201E}' => (0.5, 0.5),
        ':' | ';' => (0.0, 0.5),
        '\u{2013}' => (0.2, 0.3),
        '\u{2014}' => (0.15, 0.2),
        '!' | '?' => (0.0, 0.2),
        '(' | '[' => (0.1, 0.0),
        ')' | ']' => (0.0, 0.1),
        _ => (0.0, 0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::protrusion;

    #[test]
    fn light_marks_hang_and_letters_do_not() {
        assert_eq!(protrusion('a'), (0.0, 0.0));
        assert_eq!(protrusion(' '), (0.0, 0.0));
        assert_eq!(protrusion('7'), (0.0, 0.0));
        assert!(protrusion('.').1 > protrusion('!').1);
        assert!(protrusion('\u{201C}').0 > 0.0);
        for mark in ".,-'\":;!?()\u{2013}\u{2014}".chars() {
            let (left, right) = protrusion(mark);
            assert!((0.0..=1.0).contains(&left) && (0.0..=1.0).contains(&right));
        }
    }
}
