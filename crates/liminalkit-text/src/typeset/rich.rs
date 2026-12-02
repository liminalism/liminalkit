//! Multi-run rich paragraph layout: styled spans sharing one line breaker,
//! justification, optical margins, baseline pitch and caret model.

use super::features::Feature;
use super::glue::{self, Glue, WordSpace};
use super::line::LayoutOptions;
use super::margin::protrusion;
use super::optimal::{Broken, Setting};
use super::paragraph::{self, BreakMode, Segmenter};
use crate::cache::Align;
use crate::font::{self, FaceId, FontSet, TextStyle};
use crate::text;
use std::collections::BTreeMap;
use std::ops::Range;

/// Cluster value assigned to an inserted hyphen at a hyphenated line break.
pub const HYPHEN_CLUSTER: usize = usize::MAX;

/// One styled run inside a rich paragraph.
#[derive(Debug, Clone, PartialEq)]
pub struct TextSpan {
    /// Byte range into the paragraph's text. Spans should be sorted and non-overlapping.
    pub range: Range<usize>,
    /// Face, size, tracking and OpenType features for this run.
    pub style: TextStyle,
    /// Vertical shift above the baseline in pixels (positive = superscript).
    pub rise: f32,
    /// Opaque caller tag (e.g. ink color or inline link index), preserved on glyphs.
    pub tag: u32,
}

impl TextSpan {
    pub const fn new(range: Range<usize>, style: TextStyle) -> TextSpan {
        TextSpan {
            range,
            style,
            rise: 0.0,
            tag: 0,
        }
    }

    pub const fn with_rise(mut self, rise: f32) -> TextSpan {
        self.rise = rise;
        self
    }

    pub const fn with_tag(mut self, tag: u32) -> TextSpan {
        self.tag = tag;
        self
    }
}

/// One placed glyph in a [`RichLayout`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RichGlyph {
    pub face: FaceId,
    pub glyph: u16,
    /// Pixel size of this glyph's run.
    pub size: f32,
    /// Pen position plus glyph x-offset, in pixels from the layout's left edge.
    pub x: f32,
    /// Horizontal offset from the pen, in pixels.
    pub x_offset: f32,
    /// Vertical offset above the baseline, in pixels (marks + span rise).
    pub y_offset: f32,
    /// Baseline row, in whole pixels from the layout's top.
    pub baseline: f32,
    /// Height above the baseline in font design units (for [`GlyphKey`](super::GlyphKey)).
    pub rise: f32,
    /// Advance in pixels (after justification).
    pub advance: f32,
    /// Byte offset in the paragraph's text, or [`HYPHEN_CLUSTER`] for a break hyphen.
    pub cluster: usize,
    /// Opaque caller tag copied from the owning [`TextSpan`].
    pub tag: u32,
}

/// One line of a [`RichLayout`].
#[derive(Debug, Clone, PartialEq)]
pub struct RichLine {
    pub text: Range<usize>,
    pub glyphs: Range<usize>,
    pub x: f32,
    pub baseline: f32,
    pub ascent: f32,
    pub descent: f32,
    pub width: f32,
    pub hang: (f32, f32),
    pub hyphenated: bool,
    pub stops: Vec<(usize, f32)>,
}

/// A multi-span paragraph laid out into lines with full typesetting rules.
#[derive(Debug, Clone, PartialEq)]
pub struct RichLayout {
    pub glyphs: Vec<RichGlyph>,
    pub lines: Vec<RichLine>,
    pub width: f32,
    pub measure: f32,
    pub height: f32,
    pub line_height: f32,
}

impl RichLayout {
    /// Lay out `text` with styled `spans` under `options` and `segmenter`.
    pub fn build(
        set: &FontSet,
        text: &str,
        spans: &[TextSpan],
        options: &LayoutOptions,
        segmenter: &dyn Segmenter,
    ) -> RichLayout {
        if spans.is_empty() {
            return RichLayout {
                glyphs: Vec::new(),
                lines: Vec::new(),
                width: 0.0,
                measure: options.width.unwrap_or(0.0),
                height: 0.0,
                line_height: options.line_height.unwrap_or(1.0).max(1.0),
            };
        }

        // Baseline vertical metrics from the first span's family (and any taller span).
        let (ascent, descent) = spans.iter().fold((0.0f32, 0.0f32), |acc, span| {
            set.family(span.style.face).fold(acc, |acc, face| {
                let scale = span.style.size / face.units_per_em();
                (
                    acc.0.max(face.ascender() * scale + span.rise.max(0.0)),
                    acc.1.max(-face.descender() * scale + (-span.rise).max(0.0)),
                )
            })
        });
        let natural = ascent.ceil() + descent.ceil();
        let line_height = options.line_height.unwrap_or(natural).max(1.0);
        let first_baseline = ((line_height - ascent - descent) / 2.0 + ascent).round();

        let justify = options.justify && options.width.is_some();
        let indent = match options.align {
            Align::Left => options.indent.max(0.0),
            Align::Centre | Align::Right => 0.0,
        };

        let broken = break_spans(
            set,
            text,
            spans,
            options.width.unwrap_or(f32::INFINITY),
            options.mode,
            justify,
            indent,
            options.word_space,
            segmenter,
        );

        let mut glyphs = Vec::new();
        let mut lines = Vec::with_capacity(broken.len());
        let last = broken.len().saturating_sub(1);
        let mut starts_paragraph = true;
        let grid = options.baseline_grid.filter(|&unit| unit >= 1.0);
        let on_grid = |y: f32| match grid {
            Some(unit) => (y / unit - 1e-3).ceil() * unit,
            None => y,
        };
        let mut baseline = on_grid(first_baseline);
        let mut ink_below: Option<(f32, f32)> = None;

        for (row, line) in broken.into_iter().enumerate() {
            let mut set_line = set_rich_line(set, text, spans, &line, &mut glyphs);
            let placed = &mut glyphs[set_line.glyphs.clone()];
            let ink = options
                .line_gap
                .and_then(|_| rich_ink_extent(set, placed));
            if row > 0 {
                let mut pitch = line_height;
                if let (Some(gap), Some((_, below)), Some((above, _))) =
                    (options.line_gap, ink_below, ink)
                {
                    pitch = pitch.max((below + above + gap).ceil());
                }
                baseline += on_grid(pitch);
            }
            ink_below = ink;
            set_line.baseline = baseline;
            for glyph in placed.iter_mut() {
                glyph.baseline = baseline;
            }

            let hang = if reads_left_to_right(placed) {
                set_line.hang
            } else {
                (0.0, 0.0)
            };
            set_line.hang = (
                hang.0 * options.optical_margins,
                hang.1 * options.optical_margins,
            );
            let inset = if starts_paragraph { indent } else { 0.0 };
            set_line.x = inset - set_line.hang.0;
            starts_paragraph = text[line.range.clone()].ends_with('\n');
            let ends_paragraph = row == last || text[line.range.clone()].ends_with('\n');

            let measure = options
                .width
                .map(|width| width - inset + set_line.hang.0 + set_line.hang.1);
            let fill =
                measure.filter(|&measure| justify && (!ends_paragraph || set_line.width > measure));
            if let Some(measure) = fill {
                let base_size = spans[0].style.size;
                let give = (options.word_space, options.letterspacing * base_size);
                justify_rich_line(text, &mut set_line, &mut glyphs, measure, give);
            }
            lines.push(set_line);
        }

        let width = lines.iter().map(|line| line.width).fold(0.0, f32::max);
        let measure = options.width.unwrap_or(width);
        for line in &mut lines {
            let (left, right) = line.hang;
            line.x = match options.align {
                Align::Left => line.x,
                Align::Centre => (measure - line.width + right - left) / 2.0,
                Align::Right => measure - line.width + right,
            };
            for glyph in &mut glyphs[line.glyphs.clone()] {
                glyph.x += line.x;
            }
        }
        let height = lines
            .last()
            .map_or(0.0, |line| line.baseline + line_height - first_baseline);

        RichLayout {
            glyphs,
            lines,
            width,
            measure,
            height,
            line_height,
        }
    }

    /// The line a byte offset falls in.
    pub fn line_of(&self, byte: usize) -> usize {
        self.lines
            .partition_point(|line| line.text.start <= byte)
            .saturating_sub(1)
    }

    /// Caret `(line_index, x_px)` for `byte`.
    pub fn caret(&self, byte: usize) -> (usize, f32) {
        let index = self.line_of(byte);
        let Some(line) = self.lines.get(index) else {
            return (0, 0.0);
        };
        let stop = line
            .stops
            .partition_point(|&(offset, _)| offset <= byte)
            .saturating_sub(1);
        (
            index,
            line.x + line.stops.get(stop).map_or(0.0, |stop| stop.1),
        )
    }

    /// Byte offset nearest to `(x, y)` in pixels from the layout's top-left.
    pub fn byte_at(&self, x: f32, y: f32) -> usize {
        let Some(last) = self.lines.len().checked_sub(1) else {
            return 0;
        };
        let top = self.lines[0].baseline;
        let row = self.lines[1..]
            .partition_point(|line| line.baseline - top <= y)
            .min(last);
        let line = &self.lines[row];
        let x = x - line.x;
        let mut nearest = (f32::INFINITY, line.text.start);
        for &(offset, stop) in &line.stops {
            let distance = (stop - x).abs();
            if distance < nearest.0 {
                nearest = (distance, offset);
            }
        }
        nearest.1
    }
}

#[allow(clippy::too_many_arguments)]
fn break_spans(
    set: &FontSet,
    text: &str,
    spans: &[TextSpan],
    max_width_px: f32,
    mode: BreakMode,
    justified: bool,
    indent: f32,
    spaces: WordSpace,
    segmenter: &dyn Segmenter,
) -> Vec<Broken> {
    if text.is_empty() {
        return vec![Broken {
            range: 0..0,
            hyphen: false,
        }];
    }
    let mut clusters = measure_span_clusters(set, text, spans, false);
    paragraph::zero_line_feeds(text, &mut clusters);
    let mut opportunities = Vec::new();
    segmenter.opportunities(text, &mut opportunities);

    let inside_a_cluster = opportunities.iter().any(|o| {
        o.offset < text.len() && clusters.binary_search_by_key(&o.offset, |c| c.0).is_err()
    });
    if inside_a_cluster {
        clusters = measure_span_clusters(set, text, spans, true);
        paragraph::zero_line_feeds(text, &mut clusters);
    }

    let flagged = |ranges: Vec<Range<usize>>| -> Vec<Broken> {
        ranges
            .into_iter()
            .map(|range| Broken {
                hyphen: opportunities
                    .iter()
                    .any(|o| o.hyphen && o.offset == range.end),
                range,
            })
            .collect()
    };

    let greedy = paragraph::fill(text, &clusters, &opportunities, max_width_px, indent);
    match mode {
        BreakMode::Greedy => flagged(greedy),
        BreakMode::Balanced if greedy.len() < 2 => flagged(greedy),
        BreakMode::Balanced => flagged(paragraph::balance(
            text,
            &clusters,
            &opportunities,
            (max_width_px, indent),
            greedy,
        )),
        BreakMode::Optimal => {
            let base_style = spans[0].style;
            let hyphen_width = text::shape(set, base_style, "-").width(base_style.size);
            let setting = Setting {
                measure: max_width_px,
                justified,
                hyphen_width,
                indent,
                spaces,
            };
            paragraph::optimal_lines(text, &clusters, &opportunities, &setting)
                .unwrap_or_else(|| flagged(greedy))
        }
    }
}

fn measure_span_clusters(
    set: &FontSet,
    text: &str,
    spans: &[TextSpan],
    disable_ligatures: bool,
) -> Vec<(usize, f32)> {
    let mut clusters: BTreeMap<usize, f32> = BTreeMap::new();
    for span in spans {
        let start = span.range.start.min(text.len());
        let end = span.range.end.min(text.len());
        if start >= end {
            continue;
        }
        let mut style = span.style;
        if disable_ligatures {
            style.features = style.features.without(Feature::Ligatures);
        }
        let shaped = text::shape(set, style, &text[start..end]);
        for (local_offset, advance) in shaped.cluster_advances(style.size) {
            *clusters.entry(start + local_offset).or_insert(0.0) += advance;
        }
    }
    clusters.into_iter().collect()
}

fn set_rich_line(
    set: &FontSet,
    text: &str,
    spans: &[TextSpan],
    line: &Broken,
    glyphs: &mut Vec<RichGlyph>,
) -> RichLine {
    let range = line.range.clone();
    let shown_end = range.start + text[range.clone()].trim_end_matches(['\n', '\r']).len();
    let first_glyph = glyphs.len();

    let mut pen = 0.0f32;
    let mut stops = Vec::new();
    let mut travelled = 0.0f32;
    let mut trailing = 0.0f32;
    let mut first: Option<(char, f32, f32)> = None;
    let mut final_mark: Option<(char, f32, f32)> = None;
    let mut line_ascent = 0.0f32;
    let mut line_descent = 0.0f32;
    let mut last_span_style = spans[0].style;
    let mut last_span_rise = spans[0].rise;
    let mut last_span_tag = spans[0].tag;

    for span in spans {
        let piece_start = span.range.start.max(range.start);
        let piece_end = span.range.end.min(shown_end);
        if piece_start >= piece_end {
            continue;
        }
        last_span_style = span.style;
        last_span_rise = span.rise;
        last_span_tag = span.tag;

        let piece = &text[piece_start..piece_end];
        let shaped = text::shape(set, span.style, piece);
        let size = span.style.size;
        let tracking = shaped.tracking * size;

        line_ascent = line_ascent.max(shaped.ascent(size) + span.rise.max(0.0));
        line_descent = line_descent.max(shaped.descent(size) + (-span.rise).max(0.0));

        for run in &shaped.runs {
            let scale = run.scale(size);
            let span_rise_units = if scale > 0.0 { span.rise / scale } else { 0.0 };
            for glyph in &run.glyphs {
                let extra = if run.face.is_mark(glyph.glyph) {
                    0.0
                } else {
                    tracking
                };
                let advance = glyph.x_advance * scale + extra;
                let x_offset = glyph.x_offset * scale;
                let y_offset = glyph.y_offset * scale + span.rise;
                glyphs.push(RichGlyph {
                    face: run.id,
                    glyph: glyph.glyph,
                    size,
                    x: pen + x_offset,
                    x_offset,
                    y_offset,
                    baseline: 0.0,
                    rise: glyph.y_offset + span_rise_units,
                    advance,
                    cluster: piece_start + glyph.cluster.min(piece.len()),
                    tag: span.tag,
                });
                pen += advance;
            }
        }

        for (local_offset, advance) in shaped.cluster_advances(size) {
            let offset = piece_start + local_offset;
            let character = text[offset..].chars().next().unwrap_or(' ');
            first = first.or(Some((character, advance, tracking)));
            if character != ' ' {
                final_mark = Some((character, advance, tracking));
            }
            let combining = text[offset..].chars().next().is_some_and(|character| {
                font::is_thai_combining(character)
                    || ('\u{0300}'..='\u{036F}').contains(&character)
            });
            if !combining || stops.is_empty() {
                stops.push((offset, travelled));
            }
            travelled += advance;
            if text[offset..].starts_with(' ') {
                trailing += advance;
            } else {
                trailing = 0.0;
            }
        }
    }

    if line.hyphen {
        let shaped = text::shape(set, last_span_style, "-");
        let size = last_span_style.size;
        let tracking = shaped.tracking * size;
        let mut hyphen_advance = 0.0f32;
        for run in &shaped.runs {
            let scale = run.scale(size);
            let span_rise_units = if scale > 0.0 {
                last_span_rise / scale
            } else {
                0.0
            };
            for glyph in &run.glyphs {
                let advance = glyph.x_advance * scale;
                let x_offset = glyph.x_offset * scale;
                let y_offset = glyph.y_offset * scale + last_span_rise;
                glyphs.push(RichGlyph {
                    face: run.id,
                    glyph: glyph.glyph,
                    size,
                    x: pen + x_offset,
                    x_offset,
                    y_offset,
                    baseline: 0.0,
                    rise: glyph.y_offset + span_rise_units,
                    advance,
                    cluster: HYPHEN_CLUSTER,
                    tag: last_span_tag,
                });
                pen += advance;
                hyphen_advance += advance;
            }
        }
        travelled += hyphen_advance;
        trailing = 0.0;
        final_mark = Some(('-', hyphen_advance, tracking));
    }

    stops.push((shown_end, travelled));

    let last_tracking = final_mark.map_or(0.0, |(_, _, t)| t);
    let width = (travelled - trailing - last_tracking).max(0.0);
    let hang_left = first.map_or(0.0, |(mark, advance, tracking)| {
        protrusion(mark).0 * (advance - tracking).max(0.0)
    });
    let hang_right = final_mark.map_or(0.0, |(mark, advance, tracking)| {
        protrusion(mark).1 * (advance - tracking).max(0.0)
    });

    RichLine {
        text: range,
        glyphs: first_glyph..glyphs.len(),
        x: 0.0,
        baseline: 0.0,
        ascent: line_ascent,
        descent: line_descent,
        width,
        hang: (hang_left, hang_right),
        hyphenated: line.hyphen,
        stops,
    }
}

fn rich_ink_extent(set: &FontSet, glyphs: &[RichGlyph]) -> Option<(f32, f32)> {
    let mut extent: Option<(f32, f32)> = None;
    for glyph in glyphs {
        let face = set.face(glyph.face);
        let Some(bounds) = face
            .outline(glyph.glyph)
            .and_then(|outline| outline.bounds())
        else {
            continue;
        };
        let scale = glyph.size / face.units_per_em();
        let above = (glyph.rise + bounds[3]) * scale;
        let below = -(glyph.rise + bounds[1]) * scale;
        let (seen_above, seen_below) = extent.unwrap_or((above, below));
        extent = Some((seen_above.max(above), seen_below.max(below)));
    }
    extent
}

fn reads_left_to_right(glyphs: &[RichGlyph]) -> bool {
    let mut prev: Option<usize> = None;
    for g in glyphs {
        if g.cluster == HYPHEN_CLUSTER {
            continue;
        }
        if let Some(p) = prev {
            if g.cluster < p {
                return false;
            }
        }
        prev = Some(g.cluster);
    }
    true
}

fn justify_rich_line(
    text: &str,
    line: &mut RichLine,
    glyphs: &mut [RichGlyph],
    measure: f32,
    (limits, letter_cap): (WordSpace, f32),
) {
    let slack = measure - line.width;
    let glyphs = &mut glyphs[line.glyphs.clone()];
    if !reads_left_to_right(glyphs) {
        return;
    }
    let shown = text[line.text.clone()].trim_end_matches([' ', '\n', '\r']);
    let lead = shown.len() - shown.trim_start_matches(' ').len();
    let interior = line.text.start + lead..line.text.start + shown.len();
    let mut spaces: Vec<(usize, Glue)> = Vec::new();
    for (stop, next) in line.stops.iter().zip(line.stops.iter().skip(1)) {
        let offset = stop.0;
        if interior.contains(&offset) && text[offset..].starts_with(' ') {
            let factor = glue::space_factor(text, offset);
            let space = Glue::word_space_within(next.1 - stop.1, factor, limits);
            spaces.push((offset, space));
        }
    }
    let give: f32 = spaces
        .iter()
        .map(|(_, space)| {
            if slack >= 0.0 {
                space.stretch
            } else {
                space.shrink
            }
        })
        .sum();
    let gaps: Vec<usize> = line
        .stops
        .iter()
        .map(|stop| stop.0)
        .filter(|&offset| offset > interior.start && offset < interior.end)
        .collect();
    let by_letters = if letter_cap > 0.0 && slack > give {
        (slack - give).min(letter_cap * gaps.len() as f32)
    } else {
        0.0
    };
    let by_spaces = slack - by_letters;
    if (give <= 0.0 && by_spaces.abs() > 0.01) || -slack > give + 0.01 {
        return;
    }
    let mut moved = 0.0f32;
    let mut delta_at_space: Vec<(usize, f32)> = Vec::with_capacity(spaces.len());
    let shifts: Vec<(usize, f32)> = spaces
        .iter()
        .map(|&(offset, space)| {
            let own = if slack >= 0.0 {
                space.stretch
            } else {
                space.shrink
            };
            let delta = if give > 0.0 {
                by_spaces * own / give
            } else {
                0.0
            };
            delta_at_space.push((offset, delta));
            moved += delta;
            (offset, moved)
        })
        .collect();
    let per_gap = by_letters / gaps.len().max(1) as f32;
    let shift_at = |byte: usize| {
        let passed = shifts.partition_point(|&(offset, _)| offset < byte);
        let spaces = passed.checked_sub(1).map_or(0.0, |index| shifts[index].1);
        spaces + per_gap * gaps.partition_point(|&offset| offset <= byte) as f32
    };
    for glyph in glyphs.iter_mut() {
        let cluster = if glyph.cluster == HYPHEN_CLUSTER {
            interior.end
        } else {
            glyph.cluster
        };
        glyph.x += shift_at(cluster);
        if let Ok(idx) = delta_at_space.binary_search_by_key(&cluster, |&(off, _)| off) {
            glyph.advance += delta_at_space[idx].1;
        }
        if per_gap != 0.0
            && cluster >= interior.start
            && cluster < interior.end
            && gaps.binary_search(&cluster).is_ok()
        {
            glyph.advance += per_gap;
        }
    }
    for stop in &mut line.stops {
        stop.1 += shift_at(stop.0);
    }
    line.width = measure;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::test_fonts::{set, style};
    use crate::typeset::DefaultSegmenter;

    #[test]
    fn multi_span_paragraph_breaks_justifies_and_preserves_tags() {
        let text = "Hello bold world and a longer sentence that wraps across two or more lines cleanly.";
        let spans = [
            TextSpan::new(0..6, style(16.0)).with_tag(1),
            TextSpan::new(6..10, style(18.0)).with_tag(2),
            TextSpan::new(10..text.len(), style(16.0)).with_tag(3),
        ];
        let options = LayoutOptions::wrapped(200.0)
            .with_mode(BreakMode::Optimal)
            .with_justify(true)
            .with_optical_margins(1.0);
        let layout = RichLayout::build(set(), text, &spans, &options, &DefaultSegmenter);
        assert!(layout.lines.len() >= 2);
        assert!(layout.glyphs.iter().any(|g| g.tag == 1));
        assert!(layout.glyphs.iter().any(|g| g.tag == 2));
        assert!(layout.glyphs.iter().any(|g| g.tag == 3));
        // Justified interior line fills the measure.
        assert!((layout.lines[0].width - 200.0).abs() < 2.0);
    }
}
