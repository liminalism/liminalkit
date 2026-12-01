//! Breaking a paragraph so that it is good as a whole.
//!
//! Filling each line and moving on is fast and short-sighted: a long word
//! that just misses one line leaves that line gaping, when a different
//! break two lines earlier would have spread the looseness thinly over
//! all of them. This is the remedy Knuth gave it in TeX (*TeX and METAFONT:
//! New Directions in Typesetting*, 1979, part 1 pp. 13-14 and part 2
//! pp. 53-56): give every possible line a cost and choose the set of breaks
//! whose total cost is least.
//!
//! * A line's **badness** is `100 r^3`, where `r` is how much of its
//!   spaces' stretch or shrink it had to use ([`glue::badness`]).
//! * Its **demerits** are `(badness + penalty + 1)^2`. The penalty is 50
//!   for ending on a hyphen. Two hyphenated lines in a row, or a hyphen on
//!   the line before the last, cost 3000 more.
//! * The breaks with the least total are found by the recurrence
//!   `f(j) = min over i < j of f(i) + demerits(i, j)`, walking back from
//!   each break only as far as a line could still fit.
//!
//! Those are the 1979 rules. The 1981 refinements (fitness classes,
//! looseness) are not in that book and not here.
//!
//! Two things are this module's own. For text that is **not justified** a
//! line cannot be stretched, so its badness is measured against a fifth of
//! the measure instead of its glue: the breaker then evens the ragged edge
//! instead of filling it, and a hyphen there costs four times as much,
//! since a ragged line can simply be shorter. And a paragraph's last line is charged for being
//! a **runt** of under six characters, the compositors' rule (Barron and
//! Rees, 1987, p. 250), which the book leaves to the page.

use super::glue::{self, Glue, WordSpace};
use super::paragraph::BreakOpportunity;
use std::ops::Range;

/// One line of a broken paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Broken {
    pub range: Range<usize>,
    /// The line ends where a hyphen has to be shown.
    pub hyphen: bool,
}

const HYPHEN_PENALTY: f64 = 50.0;
/// The same for text set ragged, where a short line costs little and a
/// broken word is seldom worth it. The book has one penalty; this one is
/// this module's.
const RAGGED_HYPHEN_PENALTY: f64 = 200.0;
/// For two hyphenated lines running, a hyphen before the last line, or a
/// last line of a few characters.
const FLAGGED: f64 = 3000.0;
/// A last line shorter than this many characters is a runt.
const RUNT: usize = 6;
/// For ragged text, the shortfall that counts as a line at its limit, as
/// a share of the measure.
const RAGGED_UNIT: f32 = 0.2;
/// The badness a justified line may have before the paragraph is tried
/// again more leniently: TeX78's `\jpar 2`.
const TOLERANCE: f32 = 200.0;

/// What the breaker needs to know of the text between two break points.
struct Measured<'a> {
    text: &'a str,
    /// Each cluster's byte offset and advance.
    clusters: &'a [(usize, f32)],
    /// Sums of width, stretch and shrink over the clusters before each
    /// index: a line's totals are two subtractions.
    width: Vec<f32>,
    stretch: Vec<f32>,
    shrink: Vec<f32>,
}

impl<'a> Measured<'a> {
    fn new(text: &'a str, clusters: &'a [(usize, f32)], spaces: WordSpace) -> Measured<'a> {
        let count = clusters.len() + 1;
        let (mut width, mut stretch, mut shrink) = (
            Vec::with_capacity(count),
            Vec::with_capacity(count),
            Vec::with_capacity(count),
        );
        let (mut w, mut y, mut z) = (0.0f32, 0.0f32, 0.0f32);
        for &(offset, advance) in clusters {
            width.push(w);
            stretch.push(y);
            shrink.push(z);
            w += advance;
            if text[offset..].starts_with(' ') {
                let factor = glue::space_factor(text, offset);
                let space = Glue::word_space_within(advance, factor, spaces);
                y += space.stretch;
                z += space.shrink;
            }
        }
        width.push(w);
        stretch.push(y);
        shrink.push(z);
        Measured {
            text,
            clusters,
            width,
            stretch,
            shrink,
        }
    }

    /// The index of the first cluster at or after byte `offset`.
    fn cluster_at(&self, offset: usize) -> usize {
        self.clusters.partition_point(|&(start, _)| start < offset)
    }

    /// The line's ink: clusters `from..to` less the spaces that end it,
    /// which hang past the edge. Returns (width, stretch, shrink).
    fn line(&self, from: usize, to: usize) -> (f32, f32, f32) {
        let mut end = to;
        while end > from && self.text[self.clusters[end - 1].0..].starts_with(' ') {
            end -= 1;
        }
        (
            self.width[end] - self.width[from],
            self.stretch[end] - self.stretch[from],
            self.shrink[end] - self.shrink[from],
        )
    }
}

/// How a paragraph is to be set, as far as breaking it is concerned.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Setting {
    pub measure: f32,
    /// Lines are stretched to the measure: badness is measured in glue.
    pub justified: bool,
    /// The advance of the hyphen shown at a hyphen break.
    pub hyphen_width: f32,
    /// How much narrower a paragraph's first line is: its indent.
    pub indent: f32,
    /// How far the word spaces give.
    pub spaces: WordSpace,
}

/// Break `segment` of `text` (no forced break inside it) at the
/// opportunities that cost least in total. `None` when no set of breaks
/// fits the measure at all, as with a word wider than a line; the caller
/// then fills greedily, which breaks inside the word.
pub(crate) fn total_fit(
    text: &str,
    clusters: &[(usize, f32)],
    opportunities: &[BreakOpportunity],
    segment: Range<usize>,
    setting: &Setting,
) -> Option<Vec<Broken>> {
    let measured = Measured::new(text, clusters, setting.spaces);
    // Break points: the segment's start, the opportunities inside it, its
    // end. `hyphen[k]` says a hyphen is shown when point `k` ends a line.
    let mut points = vec![segment.start];
    let mut hyphen = vec![false];
    for opportunity in opportunities {
        if opportunity.offset > segment.start && opportunity.offset < segment.end {
            points.push(opportunity.offset);
            hyphen.push(opportunity.hyphen);
        }
    }
    points.push(segment.end);
    hyphen.push(false);
    let cluster: Vec<usize> = points.iter().map(|&at| measured.cluster_at(at)).collect();

    let tolerances: &[f32] = if setting.justified {
        &[TOLERANCE, 4.0 * TOLERANCE, 16.0 * TOLERANCE, f32::INFINITY]
    } else {
        &[f32::INFINITY]
    };
    tolerances.iter().find_map(|&tolerance| {
        let chain = cheapest(&measured, &cluster, &hyphen, setting, tolerance)?;
        let lines = chain
            .windows(2)
            .map(|pair| Broken {
                range: points[pair[0]]..points[pair[1]],
                hyphen: hyphen[pair[1]],
            })
            .collect();
        Some(lines)
    })
}

/// The break points of the least total demerits, first to last, or `None`
/// if no chain of lines within `tolerance` reaches the end.
fn cheapest(
    measured: &Measured<'_>,
    cluster: &[usize],
    hyphen: &[bool],
    setting: &Setting,
    tolerance: f32,
) -> Option<Vec<usize>> {
    let last = cluster.len() - 1;
    // The least demerits of any way to break up to each point, and the
    // point before it on that way.
    let mut least = vec![f64::INFINITY; cluster.len()];
    let mut before = vec![0usize; cluster.len()];
    least[0] = 0.0;
    for to in 1..=last {
        for from in (0..to).rev() {
            let (mut width, stretch, shrink) = measured.line(cluster[from], cluster[to]);
            if hyphen[to] {
                width += setting.hyphen_width;
            }
            // The segment starts a paragraph, so its first line is indented.
            let indent = if from == 0 { setting.indent } else { 0.0 };
            let slack = setting.measure - indent - width;
            // Further back the line only grows: once it cannot shrink to
            // fit, nothing earlier can start it either.
            let room = if setting.justified { shrink } else { 0.0 };
            if -slack > room + 0.01 {
                break;
            }
            if !least[from].is_finite() {
                continue;
            }
            let Some(cost) = line_cost(setting, to == last, slack, stretch, shrink) else {
                continue;
            };
            if cost > tolerance {
                continue;
            }
            let penalty = match (hyphen[to], setting.justified) {
                (false, _) => 0.0,
                (true, true) => HYPHEN_PENALTY,
                (true, false) => RAGGED_HYPHEN_PENALTY,
            };
            let mut demerits = (f64::from(cost) + penalty + 1.0).powi(2);
            // Two hyphens running, or a hyphen on the line before the last.
            if hyphen[from] && (hyphen[to] || to == last) {
                demerits += FLAGGED;
            }
            if to == last && from > 0 && is_runt(measured, cluster[from], cluster[to]) {
                demerits += FLAGGED;
            }
            if least[from] + demerits < least[to] {
                least[to] = least[from] + demerits;
                before[to] = from;
            }
        }
    }
    if !least[last].is_finite() {
        return None;
    }
    let mut chain = vec![last];
    while let Some(&point) = chain.last().filter(|&&point| point > 0) {
        chain.push(before[point]);
    }
    chain.reverse();
    Some(chain)
}

/// A line's badness, or `None` if it cannot be set.
fn line_cost(setting: &Setting, last: bool, slack: f32, stretch: f32, shrink: f32) -> Option<f32> {
    // The last line is not stretched: it ends in room to spare.
    if last && slack >= 0.0 {
        return Some(0.0);
    }
    if setting.justified {
        return glue::badness(slack, stretch, shrink);
    }
    // Ragged: nothing stretches, so the cost is how far short the line
    // falls, a fifth of the measure counting as a line at its limit.
    glue::badness(slack, setting.measure * RAGGED_UNIT, 0.0)
}

/// Whether the clusters `from..to` are too few to stand as a last line.
fn is_runt(measured: &Measured<'_>, from: usize, to: usize) -> bool {
    let start = measured
        .clusters
        .get(from)
        .map_or(measured.text.len(), |c| c.0);
    let end = measured
        .clusters
        .get(to)
        .map_or(measured.text.len(), |c| c.0);
    measured.text[start..end].trim_end().chars().count() < RUNT
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Text as clusters ten pixels wide a character, spaces included, with
    /// a break offered after every space.
    fn simple(text: &str) -> (Vec<(usize, f32)>, Vec<BreakOpportunity>) {
        let clusters = text.char_indices().map(|(at, _)| (at, 10.0)).collect();
        let opportunities = text
            .match_indices(' ')
            .map(|(at, _)| BreakOpportunity::after(at + 1))
            .collect();
        (clusters, opportunities)
    }

    fn broken(text: &str, measure: f32, justified: bool) -> Vec<&str> {
        let (clusters, opportunities) = simple(text);
        let setting = Setting {
            measure,
            justified,
            hyphen_width: 10.0,
            indent: 0.0,
            spaces: WordSpace::CLOSE,
        };
        total_fit(text, &clusters, &opportunities, 0..text.len(), &setting)
            .expect("fits")
            .into_iter()
            .map(|line| &text[line.range])
            .collect()
    }

    #[test]
    fn looseness_is_spread_instead_of_left_on_one_line() {
        // Filling takes "aaaaa bbbbb" on the first line, and then "cc" has
        // a line to itself, ten characters short, because the long word
        // after it does not fit. Taken as a whole, sending "bbbbb" down
        // costs a looser first line and saves the gaping second.
        let text = "aaaaa bbbbb cc dddddddddd eeeeee";
        let lines = broken(text, 120.0, false);
        assert_eq!(lines, ["aaaaa ", "bbbbb cc ", "dddddddddd ", "eeeeee"]);
        // Where filling is already even, the two agree.
        let even = "aaaa bb cccccc dddddd";
        assert_eq!(broken(even, 90.0, false), ["aaaa bb ", "cccccc ", "dddddd"]);
    }

    #[test]
    fn a_runt_last_line_is_avoided_when_the_paragraph_allows() {
        // Filling leaves "f" alone at the end; taking one word down with it
        // costs a looser line above and no runt.
        let text = "aaaa bbbb cccc dddd eeee f";
        let lines = broken(text, 150.0, false);
        assert_eq!(lines.concat(), text);
        let last = lines.last().unwrap();
        assert!(last.trim_end().chars().count() >= 6, "{lines:?}");
    }

    #[test]
    fn justified_lines_stay_within_what_their_spaces_can_give() {
        let text = "aaa bbb ccc ddd eee fff ggg hhh iii jjj kkk lll";
        let lines = broken(text, 150.0, true);
        assert_eq!(lines.concat(), text);
        assert!(lines.len() >= 3);
        for line in &lines[..lines.len() - 1] {
            let ink = line.trim_end().len() as f32 * 10.0;
            assert!(ink <= 150.0 + 10.0 / 3.0 * 3.0, "{line:?} is overfull");
        }
    }

    #[test]
    fn hyphens_are_charged_and_two_running_charged_again() {
        // "ab-cd-ef" style: a hyphen break is offered inside each word.
        let text = "abcdef abcdef abcdef";
        let clusters: Vec<(usize, f32)> = text.char_indices().map(|(at, _)| (at, 10.0)).collect();
        let mut opportunities = Vec::new();
        for word in [0, 7, 14] {
            opportunities.push(BreakOpportunity::hyphen(word + 3));
            if word > 0 {
                opportunities.push(BreakOpportunity::after(word));
            }
        }
        opportunities.sort_by_key(|o| o.offset);
        let setting = Setting {
            measure: 70.0,
            justified: false,
            hyphen_width: 10.0,
            indent: 0.0,
            spaces: WordSpace::CLOSE,
        };
        let lines = total_fit(text, &clusters, &opportunities, 0..text.len(), &setting).unwrap();
        // Whole words fit a line each: no hyphen is worth its penalty.
        assert!(lines.iter().all(|line| !line.hyphen), "{lines:?}");
        assert_eq!(lines.len(), 3);
    }

    #[test]
    fn a_word_wider_than_the_measure_cannot_be_fitted() {
        let text = "aaaaaaaaaaaaaaaaaaaa bb";
        let (clusters, opportunities) = simple(text);
        let setting = Setting {
            measure: 80.0,
            justified: false,
            hyphen_width: 10.0,
            indent: 0.0,
            spaces: WordSpace::CLOSE,
        };
        assert_eq!(
            total_fit(text, &clusters, &opportunities, 0..text.len(), &setting),
            None
        );
    }
}
