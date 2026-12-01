//! Putting typed copy into typographic form, and the fixed spaces.
//!
//! A keyboard has one quote mark, one dash and no ellipsis; type has two of
//! each quote, three dashes and the ellipsis. [`polish`] makes the
//! substitutions a compositor makes without being asked (Barron and Rees,
//! *Text Processing and Typesetting with UNIX*, 1987, pp. 249-250 and 263;
//! Knuth, *TeX and METAFONT*, 1979, part 2 pp. 5-6):
//!
//! * `"` and `'` become opening or closing quotes by what they stand
//!   against, and an apostrophe is a closing single quote;
//! * `--` becomes an en dash and `---` an em dash;
//! * a hyphen between two numbers becomes an en dash (`1998-2004`);
//! * `...` becomes an ellipsis;
//! * runs of spaces become one.
//!
//! It is something an application does to its own text once, before laying
//! it out; nothing in the toolkit applies it. It is for prose. Do not run
//! it over identifiers, code, file paths or anything a person will copy.

/// The fixed spaces of Unicode, by the names type gives them, and their
/// widths in ems.
pub mod space {
    /// As wide as the type is high: U+2003.
    pub const EM: char = '\u{2003}';
    /// Half an em: U+2002. The width of a figure in most faces.
    pub const EN: char = '\u{2002}';
    /// A third of an em, the "thick" space: U+2004.
    pub const THIRD: char = '\u{2004}';
    /// A quarter of an em, the "mid" space: U+2005.
    pub const QUARTER: char = '\u{2005}';
    /// A sixth of an em, the "thin" space of metal type: U+2006.
    pub const SIXTH: char = '\u{2006}';
    /// The width of a digit: U+2007. Pads a column of numbers.
    pub const FIGURE: char = '\u{2007}';
    /// The width of a full stop: U+2008.
    pub const PUNCTUATION: char = '\u{2008}';
    /// A fifth of an em or less: U+2009. Between a number and its unit.
    pub const THIN: char = '\u{2009}';
    /// The narrowest: U+200A.
    pub const HAIR: char = '\u{200A}';
    /// A word space no line breaks at: U+00A0.
    pub const NO_BREAK: char = '\u{00A0}';
}

/// `text` with typed punctuation replaced by its typographic forms:
/// straight quotes become opening or closing ones (an apostrophe is a
/// closing single quote), `--` an en dash, `---` an em dash, a hyphen
/// between two numbers an en dash, `...` an ellipsis, and runs of spaces
/// one space.
///
/// For prose, once, before it is laid out; nothing in the toolkit applies
/// it. Not for identifiers, code, paths or anything a person will copy.
pub fn polish(text: &str) -> String {
    let characters: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        let before = out.chars().next_back();
        let run = |wanted: char| {
            characters[index..]
                .iter()
                .take_while(|&&c| c == wanted)
                .count()
        };
        match character {
            '-' if run('-') >= 3 => {
                out.push('\u{2014}');
                index += 3;
                continue;
            }
            '-' if run('-') == 2 => {
                out.push('\u{2013}');
                index += 2;
                continue;
            }
            '-' if before.is_some_and(|c| c.is_ascii_digit())
                && characters
                    .get(index + 1)
                    .is_some_and(|c| c.is_ascii_digit()) =>
            {
                out.push('\u{2013}');
            }
            // Exactly three: more or fewer dots are someone's own.
            '.' => {
                let dots = run('.');
                if dots == 3 {
                    out.push('\u{2026}');
                } else {
                    out.extend(std::iter::repeat_n('.', dots));
                }
                index += dots;
                continue;
            }
            ' ' if before == Some(' ') => {}
            '"' => out.push(if opens(before) {
                '\u{201C}'
            } else {
                '\u{201D}'
            }),
            '\'' => out.push(if opens(before) {
                '\u{2018}'
            } else {
                '\u{2019}'
            }),
            other => out.push(other),
        }
        index += 1;
    }
    out
}

/// Whether a quote mark after `before` opens a quotation: at the start, and
/// after a space, an opening bracket, a dash or another opening quote.
fn opens(before: Option<char>) -> bool {
    match before {
        None => true,
        Some(c) => {
            c.is_whitespace()
                || matches!(
                    c,
                    '(' | '[' | '{' | '\u{2013}' | '\u{2014}' | '\u{201C}' | '\u{2018}'
                )
        }
    }
}

/// Where a number splits for a column aligned on the decimal point: the
/// byte offset of the point, or of the end of the last digit when there is
/// none. `None` for text with no digit, which a column centres or sets left.
///
/// The point is the last full stop or comma with a digit straight after it,
/// unless it is plainly separating thousands: the same mark occurs more
/// than once (`1,234,567`), or it is a lone comma between digits with
/// exactly three after it (`1,234`). So `1,234.50` splits at the stop,
/// `1.234,50` at the comma, and `3,5` at the comma.
pub fn decimal_split(text: &str) -> Option<usize> {
    let end = text.rfind(|c: char| c.is_ascii_digit())? + 1;
    let digit_at = |at: usize| text[at..].starts_with(|c: char| c.is_ascii_digit());
    let separators: Vec<(usize, char)> = text[..end]
        .char_indices()
        .filter(|&(at, c)| matches!(c, '.' | ',') && digit_at(at + 1))
        .collect();
    let Some(&(at, mark)) = separators.last() else {
        return Some(end);
    };
    let repeated = separators.iter().filter(|&&(_, c)| c == mark).count() > 1;
    let lone_group = separators.len() == 1
        && mark == ','
        && end == at + 4
        && text[..at].ends_with(|c: char| c.is_ascii_digit());
    if repeated || lone_group {
        return Some(end);
    }
    Some(at)
}

/// Letter-spacing as it changes with the size of the type: a table of
/// sizes and the tracking each wants, read off in between.
///
/// One design drawn at every size is too tight when small and too loose
/// when large. A face cut for one size knows that already; a face scaled
/// from one outline has to be told. Sizes are in logical pixels, tracking
/// in ems.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackingCurve {
    points: &'static [(f32, f32)],
}

impl TrackingCurve {
    /// For text read on a screen: opened up below 12 pixels, drawn
    /// together above, level from 17.
    ///
    /// The numbers are the tracking Apple publishes for its system face, SF
    /// Pro, from 6 to 17 points (Human Interface Guidelines, Typography,
    /// "Tracking values", as read in December 2026; a point there is a
    /// logical pixel). Beyond 17 that table follows SF Pro's change to its
    /// display design, which is about that face and not about size, so the
    /// curve is held level instead. They were drawn for a face with SF's
    /// proportions; another sans is served by their shape more than by
    /// their last digit.
    pub const SCREEN: TrackingCurve = TrackingCurve::new(&[
        (6.0, 0.041),
        (7.0, 0.034),
        (8.0, 0.026),
        (9.0, 0.019),
        (10.0, 0.012),
        (11.0, 0.006),
        (12.0, 0.0),
        (13.0, -0.006),
        (14.0, -0.011),
        (15.0, -0.016),
        (16.0, -0.020),
        (17.0, -0.026),
    ]);

    /// For small type only, by the measure of a face cut in several sizes:
    /// nothing at 10 point (13.33 pixels) and above, growing to an eighth
    /// of an em at 5 point.
    ///
    /// A face cut for small sizes is not its 10-point design shrunk: its
    /// letters are wider and set further apart. Computer Modern at 5 point
    /// is a quarter wider in its unit than half of the 10 point (Knuth,
    /// *TeX and METAFONT*, 1979, part 3 appendix E: `pu` 25/72 against
    /// 20/72). A face with one design for all sizes can be given the
    /// spacing part of that: about a quarter of a letter's width, taking a
    /// lowercase letter as half an em.
    pub const SMALL_PRINT: TrackingCurve =
        TrackingCurve::new(&[(5.0 / 0.75, 0.125), (10.0 / 0.75, 0.0)]);

    /// A curve through `points`: pairs of a size in logical pixels and a
    /// tracking in ems, in order of size. Below the first size and above
    /// the last, the tracking stays at theirs.
    pub const fn new(points: &'static [(f32, f32)]) -> TrackingCurve {
        TrackingCurve { points }
    }

    /// The tracking, in ems, for type of `size_px` logical pixels.
    pub fn at(&self, size_px: f32) -> f32 {
        let (Some(first), Some(last)) = (self.points.first(), self.points.last()) else {
            return 0.0;
        };
        if size_px <= first.0 {
            return first.1;
        }
        let above = self.points.partition_point(|point| point.0 < size_px);
        let Some(next) = self.points.get(above) else {
            return last.1;
        };
        let before = self.points[above - 1];
        let along = (size_px - before.0) / (next.0 - before.0).max(f32::EPSILON);
        before.1 + (next.1 - before.1) * along
    }
}

/// Letter-spacing, in ems, that small type wants: none at 10 point and
/// above, growing as the size falls. [`TrackingCurve::SMALL_PRINT`] by
/// another name. `size_px` is in logical pixels (a point is 4/3 of one).
pub fn optical_tracking(size_px: f32) -> f32 {
    TrackingCurve::SMALL_PRINT.at(size_px)
}

/// The letter-spacing, in ems, for a line set all in capitals or small
/// capitals: "the normal value for letterspacing these sequences of small
/// or full caps is 5% to 10% of the type size" (Bringhurst, *The Elements
/// of Typographic Style*, 2nd ed. 1996, section 2.1.6, p. 30). This is
/// near the low end, for labels in an interface; a title can take the
/// whole range. Lowercase is not letterspaced (the same book, 2.1.7).
pub const CAPITAL_TRACKING: f32 = 0.06;

/// Whether `text` is set all in capitals: it has at least two letters that
/// have a case, and none of them is lowercase. Figures, spaces and
/// punctuation do not count either way, and a script without case (Thai)
/// is never capitals.
pub fn is_capitals(text: &str) -> bool {
    let mut capitals = 0;
    for character in text.chars() {
        if character.is_lowercase() {
            return false;
        }
        if character.is_uppercase() {
            capitals += 1;
        }
    }
    capitals >= 2
}

/// The distance between baselines for type of `size_px` logical pixels, by
/// the compositors' rule: the size and a fifth, and never less than the
/// size and two points for type of 10 point and over, one point under
/// (Barron and Rees 1987, p. 246; Kleper; Knuth's 10 on 12 and 9 on 11).
/// This is close setting, for running text; interface text usually wants
/// more air than print.
pub fn leading(size_px: f32) -> f32 {
    let points = size_px * 0.75;
    let least = if points >= 10.0 { 2.0 } else { 1.0 };
    (size_px * 1.2).max(size_px + least / 0.75)
}

/// The distance between baselines for running text of `size_px`, with
/// lowercase letters `x_height_px` high, set to a line `measure_px` long:
/// the size, and more lead the longer the line.
///
/// "To calculate how much extra lead to add, simply divide the measure (in
/// picas) by the size of the type (in points)", to the nearest half point:
/// 11 point over 24 picas is set 11 on 13, over 30 picas 11 on 13.5
/// (Felici, *The Complete Manual of Typography*, 2nd ed. 2012, p. 123). A
/// pica is 12 points, so the extra lead in points is the measure in ems
/// over 12, whatever the size. Hochuli says the same without a number:
/// "the longer the line, the more linespacing it needs" (*Detail in
/// Typography*, 2008, p. 47).
///
/// Both add that a face that is large on its body needs more, and neither
/// says how much. This adds what the x-height is over 48% of the size by,
/// up to a tenth of the size: that amount is this crate's.
///
/// Sizes are logical pixels (a point is 4/3 of one). The half-point
/// rounding is left out: round to whole device pixels instead. On a short
/// measure this is tighter than [`leading`], as Felici means it to be; an
/// interface that wants air takes the larger of the two.
pub fn leading_for(size_px: f32, x_height_px: f32, measure_px: f32) -> f32 {
    /// Points to a pica, and pixels to a point.
    const PICA: f32 = 12.0;
    const POINT: f32 = 4.0 / 3.0;
    /// An x-height that asks for nothing extra, as a share of the size.
    const ORDINARY_X_HEIGHT: f32 = 0.48;
    if size_px <= 0.0 {
        return 0.0;
    }
    let ems = (measure_px / size_px).max(0.0);
    let for_measure = ems / PICA * POINT;
    let for_x_height = (x_height_px / size_px - ORDINARY_X_HEIGHT).clamp(0.0, 0.1) * size_px;
    size_px + for_measure + for_x_height
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_and_large_faces_are_led_more() {
        // Felici's own examples, in points: 11 over 24 picas is 11 on 13
        // (13.18 before his rounding), over 30 picas 11 on 13.5 (13.73).
        let points = |size: f32, picas: f32| {
            leading_for(size / 0.75, size / 0.75 * 0.45, picas * 12.0 / 0.75) * 0.75
        };
        assert!((points(11.0, 24.0) - 13.18).abs() < 0.01);
        assert!((points(11.0, 30.0) - 13.73).abs() < 0.01);
        // An x-height of 54% of the size: 6% of the size more.
        let plain = leading_for(16.0, 7.0, 480.0);
        assert!((leading_for(16.0, 8.64, 480.0) - (plain + 0.96)).abs() < 1e-3);
        // Never under the size, and nothing for nothing.
        assert_eq!(leading_for(16.0, 5.0, 0.0), 16.0);
        assert_eq!(leading_for(0.0, 0.0, 100.0), 0.0);
        assert!(leading_for(16.0, 7.0, 900.0) > leading_for(16.0, 7.0, 500.0));
    }

    #[test]
    fn quotes_turn_by_what_they_stand_against() {
        assert_eq!(
            polish("\"It's 'fine',\" she said."),
            "\u{201C}It\u{2019}s \u{2018}fine\u{2019},\u{201D} she said."
        );
        assert_eq!(polish("(\"quoted\")"), "(\u{201C}quoted\u{201D})");
        assert_eq!(
            polish("the '90s"),
            "the \u{2018}90s",
            "an honest limit: no dictionary"
        );
    }

    #[test]
    fn dashes_ellipses_ranges_and_spaces() {
        assert_eq!(
            polish("pages 10-12, 1998--2004"),
            "pages 10\u{2013}12, 1998\u{2013}2004"
        );
        assert_eq!(polish("wait---what..."), "wait\u{2014}what\u{2026}");
        assert_eq!(
            polish("well-known a-1 -5"),
            "well-known a-1 -5",
            "hyphens stay"
        );
        assert_eq!(polish("too   many  spaces"), "too many spaces");
        assert_eq!(polish("...."), "....", "four dots are someone's own");
        assert_eq!(polish(""), "");
    }

    #[test]
    fn a_number_splits_at_its_decimal_point() {
        fn split(text: &str) -> Option<(&str, &str)> {
            decimal_split(text).map(|at| text.split_at(at))
        }
        assert_eq!(split("1,234.50"), Some(("1,234", ".50")));
        assert_eq!(split("1.234,50"), Some(("1.234", ",50")));
        assert_eq!(split("฿25,653.00"), Some(("฿25,653", ".00")));
        assert_eq!(split("1,234"), Some(("1,234", "")));
        assert_eq!(split("1,234,567"), Some(("1,234,567", "")));
        assert_eq!(split("42"), Some(("42", "")));
        assert_eq!(split("0.5 kg"), Some(("0", ".5 kg")));
        assert_eq!(split("3,5"), Some(("3", ",5")));
        assert_eq!(split("n/a"), None);
    }

    #[test]
    fn screen_tracking_opens_small_type_and_closes_large() {
        let screen = TrackingCurve::SCREEN;
        assert_eq!(screen.at(12.0), 0.0);
        assert_eq!(screen.at(6.0), 0.041);
        assert_eq!(screen.at(3.0), 0.041, "held below the table");
        assert_eq!(screen.at(17.0), -0.026);
        assert_eq!(screen.at(40.0), -0.026, "and above it");
        assert!(
            (screen.at(9.5) - 0.0155).abs() < 1e-5,
            "read off in between"
        );
        // Never looser as the type grows.
        let sizes: Vec<f32> = (10..80).map(|step| step as f32 * 0.5).collect();
        assert!(sizes
            .windows(2)
            .all(|pair| screen.at(pair[1]) <= screen.at(pair[0])));
    }

    #[test]
    fn capitals_are_told_from_mixed_case() {
        assert!(is_capitals("TOTAL"));
        assert!(is_capitals("VAT 7%"));
        assert!(is_capitals("ÉTÉ"));
        assert!(!is_capitals("Total"));
        assert!(!is_capitals("A"), "one letter is not a setting");
        assert!(!is_capitals("42.00"));
        assert!(!is_capitals("ยอดรวม"));
        assert!(!is_capitals(""));
    }

    #[test]
    fn small_type_is_spaced_out_and_leading_follows_the_size() {
        assert_eq!(optical_tracking(16.0), 0.0);
        assert_eq!(optical_tracking(13.34), 0.0, "ten point");
        assert!((optical_tracking(10.0) - 0.0625).abs() < 1e-4, "7.5 point");
        assert!((optical_tracking(6.667) - 0.125).abs() < 1e-3, "5 point");
        assert_eq!(optical_tracking(2.0), 0.125, "and no more below it");
        assert_eq!(TrackingCurve::new(&[]).at(12.0), 0.0);
        // 10 on 12 and 9 on 10.8 (a fifth beats the one point).
        assert!((leading(13.333) - 16.0).abs() < 0.01);
        assert!((leading(12.0) - 14.4).abs() < 0.01);
        assert!((leading(40.0) - 48.0).abs() < 0.01);
    }
}
