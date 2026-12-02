//! Breaking a paragraph into lines.
//!
//! Where a line *may* break is a question about language, and it is asked of
//! a [`Segmenter`]. Which of those places a line *does* break at is a
//! question about width, and it is answered here. Keeping the two apart is
//! what lets a Thai dictionary arrive later as a new segmenter and nothing
//! else.
//!
//! Two rules hold whatever the segmenter says:
//!
//! 1. **A break never falls before a combining mark.** A tone mark separated
//!    from its consonant lands on whatever starts the next line, which is not
//!    a typographic blemish: it changes the word.
//! 2. **A line too long for any offered break is broken anyway**, at the
//!    cluster that overflows. Thai written without spaces, a URL, a long
//!    number: none of them may run off the edge.

use super::features::Feature;
use super::glue::WordSpace;
use super::optimal::{self, Broken, Setting};
use crate::font::{self, FontSet, TextStyle};
use crate::text;
use std::ops::Range;

/// A place where a line may end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakOpportunity {
    /// The next line would start at this byte offset.
    pub offset: usize,
    /// The line must end here: a line feed.
    pub mandatory: bool,
    /// A hyphen is shown at the end of a line that ends here: a soft hyphen,
    /// or a point a hyphenator found inside a word. A line breaker that
    /// weighs its choices counts such a break as worse than one at a space.
    pub hyphen: bool,
}

impl BreakOpportunity {
    /// A line may end before byte `offset`.
    pub const fn after(offset: usize) -> BreakOpportunity {
        BreakOpportunity {
            offset,
            mandatory: false,
            hyphen: false,
        }
    }

    /// A line must end before byte `offset`.
    pub const fn mandatory(offset: usize) -> BreakOpportunity {
        BreakOpportunity {
            offset,
            mandatory: true,
            hyphen: false,
        }
    }

    /// A line may end before byte `offset`, inside a word, with a hyphen.
    pub const fn hyphen(offset: usize) -> BreakOpportunity {
        BreakOpportunity {
            offset,
            mandatory: false,
            hyphen: true,
        }
    }
}

/// Finds the places a line may break.
///
/// Implementations push opportunities in increasing offset order, each on a
/// character boundary. Offering too few is safe (rule 2 above still breaks an
/// overlong line); offering one inside a word is not, because it will be
/// used.
pub trait Segmenter {
    fn opportunities(&self, text: &str, out: &mut Vec<BreakOpportunity>);
}

/// The built-in rules:
///
/// * after a space, and at a ZERO WIDTH SPACE;
/// * at a SOFT HYPHEN, where a hyphen is then shown;
/// * after a hyphen or a dash that stands between letters or after a letter
///   (`well-known`, `1998–2004` is left whole, as is `-5`);
/// * always after a line feed.
///
/// A NO-BREAK SPACE is not a break. Words are not hyphenated unless they
/// carry soft hyphens: a hyphenator is another [`Segmenter`].
///
/// Thai gets no word boundaries from this, so an unspaced Thai line breaks
/// wherever it overflows, between syllables. A dictionary segmenter is the
/// fix, and this trait is where it plugs in.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultSegmenter;

impl Segmenter for DefaultSegmenter {
    fn opportunities(&self, text: &str, out: &mut Vec<BreakOpportunity>) {
        let mut previous: Option<char> = None;
        let mut characters = text.char_indices().peekable();
        while let Some((offset, character)) = characters.next() {
            let after = offset + character.len_utf8();
            let next = characters.peek().map(|&(_, next)| next);
            match character {
                '\n' => out.push(BreakOpportunity::mandatory(after)),
                ' ' | '\u{200B}' => out.push(BreakOpportunity::after(after)),
                '\u{00AD}' => out.push(BreakOpportunity::hyphen(after)),
                // A hyphen or dash inside a compound: the line may end after
                // it. Not before a digit or at the start of a word, where it
                // is a minus sign or a range.
                '-' | '\u{2010}' | '\u{2013}' | '\u{2014}'
                    if previous.is_some_and(char::is_alphabetic)
                        && next.is_some_and(char::is_alphabetic) =>
                {
                    out.push(BreakOpportunity::after(after));
                }
                _ => {}
            }
            previous = Some(character);
        }
    }
}

/// Spaces and nothing else: the rule [`crate::wrap`] has always had, kept so
/// its results do not change.
pub(crate) struct SpacesOnly;

impl Segmenter for SpacesOnly {
    fn opportunities(&self, text: &str, out: &mut Vec<BreakOpportunity>) {
        out.extend(
            text.match_indices(' ')
                .map(|(offset, _)| BreakOpportunity::after(offset + 1)),
        );
    }
}

/// How the breaks are chosen among the opportunities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BreakMode {
    /// Fill each line, then start the next. Fast, and right for ordinary
    /// interface text.
    #[default]
    Greedy,
    /// The same number of lines as `Greedy`, set as narrow as that number
    /// allows, so a heading does not leave one word alone on its last line.
    Balanced,
    /// The breaks that are best for the paragraph as a whole: no line much
    /// looser than its neighbours, hyphens only where they pay, no stub of
    /// a last line. The total-fit method of TeX; see
    /// [the module](super#paragraphs). For running text, and what justified
    /// text needs to look even.
    Optimal,
}

/// Break `text` into lines no wider than `max_width_px`, as byte ranges.
///
/// A space that ends a line stays in that line's range and hangs past the
/// edge, as does a line feed. An empty string is one empty line, not zero:
/// it still occupies a row.
///
/// The lines are chosen for text set ragged. A layout that justifies its
/// lines breaks them for that itself
/// ([`LayoutOptions::with_justify`](super::LayoutOptions::with_justify)).
pub fn break_lines(
    set: &FontSet,
    style: TextStyle,
    text: &str,
    max_width_px: f32,
    mode: BreakMode,
    segmenter: &dyn Segmenter,
) -> Vec<Range<usize>> {
    let how = Breaking {
        mode,
        justified: false,
        indent: 0.0,
        spaces: WordSpace::CLOSE,
    };
    break_text(set, style, text, max_width_px, &how, segmenter)
        .into_iter()
        .map(|line| line.range)
        .collect()
}

/// How a layout wants its text broken.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Breaking {
    pub mode: BreakMode,
    /// The lines will be stretched to the measure.
    pub justified: bool,
    /// How much narrower each paragraph's first line is.
    pub indent: f32,
    /// How far the word spaces give.
    pub spaces: WordSpace,
}

/// [`break_lines`], saying which lines end where a hyphen is to be shown,
/// and breaking as `how` asks.
pub(crate) fn break_text(
    set: &FontSet,
    style: TextStyle,
    text: &str,
    max_width_px: f32,
    how: &Breaking,
    segmenter: &dyn Segmenter,
) -> Vec<Broken> {
    let Breaking {
        mode,
        justified,
        indent,
        spaces,
    } = *how;
    if text.is_empty() {
        return vec![Broken {
            range: Range { start: 0, end: 0 },
            hyphen: false,
        }];
    }
    // Shape once and take per-cluster advances from that. Measuring every
    // prefix by reshaping is quadratic: a paragraph of forty words was
    // costing a millisecond a frame per paragraph.
    let mut clusters = text::shape(set, style, text).cluster_advances(style.size);
    zero_line_feeds(text, &mut clusters);
    let mut opportunities = Vec::new();
    segmenter.opportunities(text, &mut opportunities);
    // A break offered inside a cluster is inside a ligature (the `ff` of
    // "dif-ference"): the cluster's one advance cannot be shared between
    // two lines. Measure such text with its ligatures apart, which is how
    // the two halves will be set.
    let inside_a_cluster = opportunities.iter().any(|o| {
        o.offset < text.len() && clusters.binary_search_by_key(&o.offset, |c| c.0).is_err()
    });
    if inside_a_cluster {
        let apart = TextStyle {
            features: style.features.without(Feature::Ligatures),
            ..style
        };
        clusters = text::shape(set, apart, text).cluster_advances(style.size);
        zero_line_feeds(text, &mut clusters);
    }
    let flagged = |ranges: Vec<Range<usize>>| -> Vec<Broken> {
        ranges
            .into_iter()
            .map(|range| Broken {
                // In a filled line the hyphen hangs past the edge: the line
                // was measured without it.
                hyphen: opportunities
                    .iter()
                    .any(|o| o.hyphen && o.offset == range.end),
                range,
            })
            .collect()
    };

    let greedy = fill(text, &clusters, &opportunities, max_width_px, indent);
    match mode {
        BreakMode::Greedy => flagged(greedy),
        BreakMode::Balanced if greedy.len() < 2 => flagged(greedy),
        BreakMode::Balanced => flagged(balance(
            text,
            &clusters,
            &opportunities,
            (max_width_px, indent),
            greedy,
        )),
        BreakMode::Optimal => {
            let hyphen_width = text::shape(set, style, "-").width(style.size);
            let setting = Setting {
                measure: max_width_px,
                justified,
                hyphen_width,
                indent,
                spaces,
            };
            optimal_lines(text, &clusters, &opportunities, &setting)
                .unwrap_or_else(|| flagged(greedy))
        }
    }
}

/// A line feed ends the line; whatever box the face has for it must not
/// count toward the width.
pub(crate) fn zero_line_feeds(text: &str, clusters: &mut [(usize, f32)]) {
    for (offset, advance) in clusters {
        if text[*offset..].starts_with(['\n', '\r']) {
            *advance = 0.0;
        }
    }
}

/// Balanced: the narrowest width that still needs no more lines than
/// `greedy` has. The line count is monotone in the width, so a bisection
/// finds it; fourteen steps bring a 4000 px measure to a quarter of a pixel.
pub(crate) fn balance(
    text: &str,
    clusters: &[(usize, f32)],
    opportunities: &[BreakOpportunity],
    (max_width_px, indent): (f32, f32),
    greedy: Vec<Range<usize>>,
) -> Vec<Range<usize>> {
    let total: f32 = clusters.iter().map(|(_, advance)| advance).sum();
    let mut narrow = total / greedy.len() as f32;
    let mut wide = max_width_px;
    let mut best = greedy;
    for _ in 0..14 {
        if wide - narrow < 0.25 {
            break;
        }
        let middle = (narrow + wide) / 2.0;
        let lines = fill(text, clusters, opportunities, middle, indent);
        if lines.len() <= best.len() {
            best = lines;
            wide = middle;
        } else {
            narrow = middle;
        }
    }
    best
}

/// The paragraph broken for least total cost: each stretch between forced
/// breaks on its own. `None` if any stretch cannot be fitted without
/// breaking inside a word, which only filling does.
pub(crate) fn optimal_lines(
    text: &str,
    clusters: &[(usize, f32)],
    opportunities: &[BreakOpportunity],
    setting: &Setting,
) -> Option<Vec<Broken>> {
    let mut lines = Vec::new();
    let mut start = 0;
    let forced = opportunities
        .iter()
        .filter(|o| o.mandatory)
        .map(|o| o.offset)
        .chain([text.len()]);
    for end in forced {
        // The text ends with a forced break: one more line, empty.
        if end == start && end == text.len() {
            lines.push(Broken {
                range: start..end,
                hyphen: false,
            });
            break;
        }
        if end <= start {
            continue;
        }
        let segment = start..end;
        lines.extend(optimal::total_fit(
            text,
            clusters,
            opportunities,
            segment,
            setting,
        )?);
        start = end;
    }
    Some(lines)
}

/// Whether a break at byte `at` would part characters that are written as
/// one unit, which no line may do whatever else is true.
///
/// A combining mark belongs to the base before it. In Thai, so do the vowels
/// written after a consonant (ะ า ำ), the repeat and abbreviation signs (ๆ ฯ),
/// and the vowels written before one (เ แ โ ใ ไ) belong to the consonant that
/// follows. This is spelling, not vocabulary: it keeps a syllable's pieces
/// together and says nothing about where words end.
fn splits_a_syllable(text: &str, at: usize) -> bool {
    let after = text[at..].chars().next();
    let before = text[..at].chars().next_back();
    after.is_some_and(|character| {
        font::is_thai_combining(character)
            || matches!(
                character,
                '\u{0E2F}' | '\u{0E30}' | '\u{0E32}' | '\u{0E33}' | '\u{0E45}' | '\u{0E46}'
            )
    }) || before.is_some_and(|character| ('\u{0E40}'..='\u{0E44}').contains(&character))
}

/// Greedy filling over prepared clusters and opportunities. A paragraph's
/// first line (the text's, and each after a forced break) is `indent`
/// narrower.
pub(crate) fn fill(
    text: &str,
    clusters: &[(usize, f32)],
    opportunities: &[BreakOpportunity],
    max_width_px: f32,
    indent: f32,
) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut line_start = 0usize;
    let mut used = 0.0f32;
    // The room the current line has.
    let mut room = max_width_px - indent;
    // The latest usable opportunity on the current line.
    let mut last_break: Option<usize> = None;
    let mut next_opportunity = 0usize;
    let mut ended_on_mandatory = false;
    let mut index = 0usize;

    while index < clusters.len() {
        let (offset, advance) = clusters[index];
        let cluster_end = clusters
            .get(index + 1)
            .map_or(text.len(), |&(next, _)| next);
        // A space is offered as a break as soon as it is reached, so that a
        // space which itself overflows hangs instead of starting a line.
        let hanging = text[offset..].starts_with(' ');

        while let Some(&opportunity) = opportunities.get(next_opportunity) {
            let before_cluster = opportunity.offset <= offset;
            let after_space = hanging && opportunity.offset == cluster_end;
            if !before_cluster && !after_space {
                break;
            }
            next_opportunity += 1;
            if opportunity.offset <= line_start {
                continue;
            }
            if opportunity.mandatory && before_cluster {
                lines.push(line_start..opportunity.offset);
                line_start = opportunity.offset;
                used = 0.0;
                room = max_width_px - indent;
                last_break = None;
                continue;
            }
            // A space that opens the line is not a place to end it.
            if after_space && offset <= line_start {
                continue;
            }
            last_break = Some(opportunity.offset);
        }
        if used + advance > room && offset > line_start {
            let mut split = match last_break {
                Some(candidate) if candidate > line_start => candidate,
                _ => offset,
            };
            // Rule 1: walk back to where a syllable may be left.
            while split > line_start && splits_a_syllable(text, split) {
                split -= text[..split]
                    .chars()
                    .next_back()
                    .map(char::len_utf8)
                    .unwrap_or(1);
            }
            if split <= line_start {
                split = offset;
            }
            lines.push(line_start..split);
            line_start = split;
            last_break = None;
            // Re-measure from the new start.
            index = clusters.partition_point(|&(start, _)| start < split);
            next_opportunity = opportunities.partition_point(|o| o.offset <= split);
            used = 0.0;
            room = max_width_px;
            continue;
        }
        used += advance;
        index += 1;
    }

    // A line feed at the very end still ends a line, and opens an empty one.
    for opportunity in &opportunities[next_opportunity.min(opportunities.len())..] {
        if opportunity.mandatory && opportunity.offset > line_start {
            lines.push(line_start..opportunity.offset);
            line_start = opportunity.offset;
            ended_on_mandatory = true;
        }
    }

    if line_start < text.len() || lines.is_empty() || ended_on_mandatory {
        lines.push(line_start..text.len());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::test_fonts::{set, style};

    fn lines(text: &str, width: f32, mode: BreakMode) -> Vec<&str> {
        break_lines(set(), style(20.0), text, width, mode, &DefaultSegmenter)
            .into_iter()
            .map(|range| &text[range])
            .collect()
    }

    #[test]
    fn a_compound_may_break_after_its_hyphen_and_a_minus_may_not() {
        let offers = |text: &str| {
            let mut out = Vec::new();
            DefaultSegmenter.opportunities(text, &mut out);
            out.into_iter()
                .map(|o| (o.offset, o.hyphen))
                .collect::<Vec<_>>()
        };
        assert_eq!(offers("well-known"), [(5, false)]);
        assert_eq!(offers("-5 and 3-4"), [(3, false), (7, false)]);
        assert_eq!(offers("co\u{00AD}op"), [(4, true)]);
    }

    #[test]
    fn every_mode_agrees_on_forced_breaks() {
        for mode in [BreakMode::Greedy, BreakMode::Balanced, BreakMode::Optimal] {
            assert_eq!(
                lines("one\ntwo", 10_000.0, mode),
                ["one\n", "two"],
                "{mode:?}"
            );
            assert_eq!(lines("one\n", 10_000.0, mode), ["one\n", ""], "{mode:?}");
            assert_eq!(
                lines("\n\nx", 10_000.0, mode),
                ["\n", "\n", "x"],
                "{mode:?}"
            );
        }
    }

    #[test]
    fn optimal_falls_back_to_filling_for_a_word_too_long_for_the_line() {
        let text = "a pneumonoultramicroscopicsilicovolcanoconiosis b";
        let broken = lines(text, 60.0, BreakMode::Optimal);
        assert_eq!(broken.concat(), text);
        assert!(broken.len() > 3);
    }

    #[test]
    fn a_line_feed_always_ends_a_line() {
        assert_eq!(
            lines("one\ntwo", 10_000.0, BreakMode::Greedy),
            vec!["one\n", "two"]
        );
        assert_eq!(
            lines("one\n", 10_000.0, BreakMode::Greedy),
            vec!["one\n", ""]
        );
        assert_eq!(
            lines("\n\nx", 10_000.0, BreakMode::Greedy),
            vec!["\n", "\n", "x"]
        );
    }

    #[test]
    fn a_no_break_space_keeps_its_words_together() {
        let width = text::shape(set(), style(20.0), "abcdefghij 100")
            .width(20.0)
            .ceil();
        assert_eq!(
            lines("abcdefghij 100 baht", width, BreakMode::Greedy),
            vec!["abcdefghij 100 ", "baht"]
        );
        assert_eq!(
            lines("abcdefghij 100\u{00A0}baht", width, BreakMode::Greedy),
            vec!["abcdefghij ", "100\u{00A0}baht"]
        );
    }

    #[test]
    fn a_zero_width_space_offers_a_break_and_draws_nothing() {
        let plain = text::shape(set(), style(20.0), "สวัสดีครับ").width(20.0);
        let marked = text::shape(set(), style(20.0), "สวัสดี\u{200B}ครับ").width(20.0);
        assert_eq!(plain, marked);
        let broken = lines("สวัสดี\u{200B}ครับ", plain - 1.0, BreakMode::Greedy);
        assert_eq!(broken, vec!["สวัสดี\u{200B}", "ครับ"]);
    }

    #[test]
    fn no_mode_starts_a_line_with_a_combining_mark() {
        let text = "น้ำปลาที่ดีที่สุดในร้านนี้ น้ำตาลปี๊บ และพริกขี้หนูสวน";
        for mode in [BreakMode::Greedy, BreakMode::Balanced] {
            for width in [30.0, 55.0, 90.0, 140.0] {
                for line in lines(text, width, mode) {
                    let first = line.chars().next();
                    assert!(
                        !first.is_some_and(font::is_thai_combining),
                        "{mode:?} at {width}: {line:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn no_line_parts_a_thai_vowel_from_its_consonant() {
        let text = "เงินมัดจำที่รับวันนี้จะถูกหักจากค่าบริการเมื่อลูกค้ามาใช้บริการแล้วโทรมาใหม่ไปเลย";
        for mode in [BreakMode::Greedy, BreakMode::Balanced] {
            for width in [24.0, 40.0, 61.0, 77.0, 103.0, 150.0] {
                let broken = lines(text, width, mode);
                assert_eq!(broken.concat(), text);
                for (index, line) in broken.iter().enumerate() {
                    let first = line.chars().next().unwrap();
                    let last = line.chars().next_back().unwrap();
                    assert!(
                        !matches!(first, 'ะ' | 'า' | 'ำ' | 'ๆ' | 'ฯ'),
                        "{mode:?} at {width}: {line:?} starts with a following vowel"
                    );
                    assert!(
                        index + 1 == broken.len() || !('เ'..='ไ').contains(&last),
                        "{mode:?} at {width}: {line:?} ends with a leading vowel"
                    );
                }
            }
        }
    }

    #[test]
    fn balancing_keeps_the_line_count_and_evens_the_lines() {
        let text = "Review the payments for the selected period before export";
        let width = |line: &str| text::shape(set(), style(20.0), line.trim_end()).width(20.0);
        let full = width(text);
        let measure = full * 0.8;
        let greedy = lines(text, measure, BreakMode::Greedy);
        let balanced = lines(text, measure, BreakMode::Balanced);
        assert_eq!(greedy.len(), 2);
        assert_eq!(balanced.len(), greedy.len());
        assert_eq!(balanced.concat(), text);
        let spread = |lines: &[&str]| {
            let widths: Vec<f32> = lines.iter().map(|line| width(line)).collect();
            widths.iter().cloned().fold(0.0, f32::max)
                - widths.iter().cloned().fold(f32::MAX, f32::min)
        };
        assert!(spread(&balanced) < spread(&greedy));
        assert!(balanced.iter().all(|line| width(line) <= measure));
    }

    #[test]
    fn every_byte_lands_in_exactly_one_line() {
        let text = "ผัดกะเพรา หมูสับ ไข่ดาว\nพิเศษ extra rice 2 x 45.00";
        for mode in [BreakMode::Greedy, BreakMode::Balanced] {
            for width in [1.0, 40.0, 80.0, 200.0] {
                assert_eq!(lines(text, width, mode).concat(), text);
            }
        }
    }
}
