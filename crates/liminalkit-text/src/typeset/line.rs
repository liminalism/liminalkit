//! Where every glyph of a piece of text goes.
//!
//! A [`TextLayout`] is the typesetter's whole answer: lines, glyph positions
//! at full precision, caret stops and vertical metrics. It holds no pixels
//! and no colour, so the CPU painter and a GPU can both draw from it and
//! agree on every position, and changing how text is painted never touches
//! it.

use super::glue::{self, Glue, WordSpace};
use super::margin::protrusion;
use super::metrics::TextMetrics;
use super::optimal::Broken;
use super::paragraph::{break_text, BreakMode, Breaking, Segmenter};
use crate::cache::Align;
use crate::font::{self, FaceId, FontSet, TextStyle};
use crate::text;
use std::ops::Range;

/// One glyph, placed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedGlyph {
    pub face: FaceId,
    pub glyph: u16,
    /// Pen position plus the glyph's own offset, in pixels from the layout's
    /// left edge. Fractional: it is quantised only when the glyph is drawn.
    pub x: f32,
    /// The glyph's baseline, in whole pixels from the layout's top.
    pub baseline: f32,
    /// Height above the baseline in font design units: where a mark attaches.
    pub rise: f32,
    /// Byte offset in the laid-out text of the character this came from.
    pub cluster: usize,
}

/// One line of a layout.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutLine {
    /// The line's bytes in the laid-out text, hanging space and line feed
    /// included.
    pub text: Range<usize>,
    /// Its glyphs in [`TextLayout::glyphs`].
    pub glyphs: Range<usize>,
    /// Where the line starts, in pixels from the layout's left edge: the
    /// alignment offset.
    pub x: f32,
    /// The baseline, in whole pixels from the layout's top.
    pub baseline: f32,
    /// The pen's travel across the line: trailing spaces excluded, and the
    /// tracking after its last letter. For a justified line, the measure
    /// (and what hangs outside it).
    pub width: f32,
    /// How far the line's first and last marks hang outside the text's
    /// edges, in pixels: `x` is that much left of the edge, and `x + width`
    /// that much right of it. Zero without
    /// [optical margins](LayoutOptions::with_optical_margins).
    pub hang: (f32, f32),
    /// The line ends inside a word, and a hyphen is set at its end.
    pub hyphenated: bool,
    /// Caret stops: a byte offset and the pen's x before that byte, from the
    /// line's start, in logical order, ending with the end of the line.
    stops: Vec<(usize, f32)>,
}

/// How a layout is made from a string. Made from [`LINE`](Self::LINE) or
/// [`wrapped`](Self::wrapped) and the `with_` methods.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct LayoutOptions {
    /// Wrap to this many pixels. `None` lays out one line per line feed.
    pub width: Option<f32>,
    pub mode: BreakMode,
    /// Distance between baselines in pixels. `None` uses the faces' own
    /// ascent plus descent, each rounded up.
    pub line_height: Option<f32>,
    /// How lines sit within `width` (or within the widest line).
    pub align: Align,
    /// Stretch or shrink each line's word spaces so that it fills `width`:
    /// both edges straight. A paragraph's last line, and a line that ends
    /// at a line feed, are left as they are. Needs `width`; `align` then
    /// places only the lines left unjustified.
    ///
    /// A line with few spaces and much room to fill is set loose, as a
    /// compositor would set it: without hyphenation a narrow measure has
    /// such lines, and [`BreakMode::Optimal`] is what keeps them few.
    pub justify: bool,
    /// How far each paragraph's first line starts in from the edge, in
    /// pixels: the text's first line, and each line after a line feed. The
    /// compositors' indent is one em (the type size), a little more on a
    /// wide measure, and none under a heading. Left-aligned and justified
    /// text only.
    pub indent: f32,
    /// Optical margins: how much of [`protrusion`]'s hang to give the marks
    /// at each line's ends, from 0 (none, the default) to 1. A hung mark
    /// stands outside the layout's box, to the left of 0 or the right of
    /// the measure, by a fraction of its own width: leave it that room.
    /// Lines are broken as if nothing hung, so a justified line with a hung
    /// mark is set slightly looser. Not applied to right-to-left lines.
    pub optical_margins: f32,
    /// The most space, in ems, that justification may put between the
    /// letters of a line, and only once the line's word spaces have
    /// stretched as far as they go: a line that fits by its spaces gets
    /// none. 0, the default, never letterspaces. With it, a line with no
    /// space in it (Thai) can be justified at all.
    pub letterspacing: f32,
    /// The least clear distance, in pixels, between the ink of one line and
    /// the ink of the next. A line whose marks or descenders would come
    /// closer is moved down, that line only. `None`, the default, sets
    /// every line at the same pitch.
    pub line_gap: Option<f32>,
    /// Put every baseline on a multiple of this many pixels from the
    /// layout's top, so that columns set to the same grid line up whatever
    /// their type sizes.
    pub baseline_grid: Option<f32>,
    /// How far a justified line's word spaces may stretch and shrink:
    /// [`WordSpace::CLOSE`] by default. Used by justification and by
    /// [`BreakMode::Optimal`] when it weighs a line.
    pub word_space: WordSpace,
}

impl Default for LayoutOptions {
    fn default() -> LayoutOptions {
        LayoutOptions::LINE
    }
}

impl LayoutOptions {
    /// One unwrapped, left-aligned line.
    pub const LINE: LayoutOptions = LayoutOptions {
        width: None,
        mode: BreakMode::Greedy,
        line_height: None,
        align: Align::Left,
        justify: false,
        indent: 0.0,
        optical_margins: 0.0,
        letterspacing: 0.0,
        line_gap: None,
        baseline_grid: None,
        word_space: WordSpace::CLOSE,
    };

    /// Wrapped to `width` pixels.
    pub const fn wrapped(width: f32) -> LayoutOptions {
        LayoutOptions {
            width: Some(width),
            ..LayoutOptions::LINE
        }
    }

    pub const fn with_mode(self, mode: BreakMode) -> LayoutOptions {
        LayoutOptions { mode, ..self }
    }

    pub const fn with_line_height(self, pixels: f32) -> LayoutOptions {
        LayoutOptions {
            line_height: Some(pixels),
            ..self
        }
    }

    pub const fn with_align(self, align: Align) -> LayoutOptions {
        LayoutOptions { align, ..self }
    }

    pub const fn with_justify(self, justify: bool) -> LayoutOptions {
        LayoutOptions { justify, ..self }
    }

    pub const fn with_indent(self, pixels: f32) -> LayoutOptions {
        LayoutOptions {
            indent: pixels,
            ..self
        }
    }

    /// Hang punctuation at the lines' ends: 1 for the full
    /// [`protrusion`], 0 for none. See
    /// [`optical_margins`](Self::optical_margins).
    pub const fn with_optical_margins(self, amount: f32) -> LayoutOptions {
        LayoutOptions {
            optical_margins: amount.clamp(0.0, 1.0),
            ..self
        }
    }

    /// Let justification letterspace by up to `ems` as a last resort. See
    /// [`letterspacing`](Self::letterspacing).
    pub const fn with_letterspacing(self, ems: f32) -> LayoutOptions {
        LayoutOptions {
            letterspacing: ems.max(0.0),
            ..self
        }
    }

    /// Keep the ink of consecutive lines at least `pixels` apart. See
    /// [`line_gap`](Self::line_gap).
    pub const fn with_line_gap(self, pixels: f32) -> LayoutOptions {
        LayoutOptions {
            line_gap: Some(pixels),
            ..self
        }
    }

    /// Justify within other word-space limits, [`WordSpace::EVEN`] say.
    pub const fn with_word_space(self, limits: WordSpace) -> LayoutOptions {
        LayoutOptions {
            word_space: limits,
            ..self
        }
    }

    /// Set baselines on a grid of `pixels`. See
    /// [`baseline_grid`](Self::baseline_grid).
    pub const fn with_baseline_grid(self, pixels: f32) -> LayoutOptions {
        LayoutOptions {
            baseline_grid: Some(pixels),
            ..self
        }
    }
}

/// Text set into lines: glyph positions, caret stops and metrics.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLayout {
    pub style: TextStyle,
    pub glyphs: Vec<PlacedGlyph>,
    pub lines: Vec<LayoutLine>,
    /// The widest line, trailing spaces excluded.
    pub width: f32,
    /// The width lines were aligned within: the wrap width, or `width`.
    pub measure: f32,
    /// Lines times line height, and whatever a
    /// [line gap](LayoutOptions::line_gap) or a
    /// [baseline grid](LayoutOptions::baseline_grid) added.
    pub height: f32,
    /// Baseline to the top of the faces' line box, in pixels. The maximum
    /// over the style's face and its fallbacks, so it does not depend on
    /// which of them a string happens to use.
    pub ascent: f32,
    /// Baseline down to the bottom of the line box, in pixels.
    pub descent: f32,
    /// Distance between baselines, where nothing moved a line further.
    pub line_height: f32,
    /// Height of a flat capital, in pixels, if the style's face has one.
    pub cap_height: Option<f32>,
    /// Height of a flat lowercase letter, in pixels.
    pub x_height: Option<f32>,
}

impl TextLayout {
    /// Lay `text` out. Line breaks come from `segmenter` when
    /// `options.width` is set, and from line feeds alone otherwise.
    pub fn build(
        set: &FontSet,
        style: TextStyle,
        text: &str,
        options: &LayoutOptions,
        segmenter: &dyn Segmenter,
    ) -> TextLayout {
        let size = style.size;
        let primary = set.face(style.face);
        let to_pixels = size / primary.units_per_em();
        let (ascent, descent) = set.family(style.face).fold((0.0f32, 0.0f32), |acc, face| {
            let scale = size / face.units_per_em();
            (
                acc.0.max(face.ascender() * scale),
                acc.1.max(-face.descender() * scale),
            )
        });
        let natural = ascent.ceil() + descent.ceil();
        let line_height = options.line_height.unwrap_or(natural).max(1.0);
        // Extra leading goes half above and half below; the baseline itself
        // is a whole pixel row so that text is sharp vertically.
        let first_baseline = ((line_height - ascent - descent) / 2.0 + ascent).round();

        let justify = options.justify && options.width.is_some();
        // An indent is the start of a line: there is none to give a line
        // that is centred or set to the right.
        let indent = match options.align {
            Align::Left => options.indent.max(0.0),
            Align::Centre | Align::Right => 0.0,
        };
        let how = Breaking {
            mode: options.mode,
            justified: justify,
            indent,
            spaces: options.word_space,
        };
        let broken = break_text(
            set,
            style,
            text,
            options.width.unwrap_or(f32::INFINITY),
            &how,
            segmenter,
        );

        let mut glyphs = Vec::new();
        let mut lines: Vec<LayoutLine> = Vec::with_capacity(broken.len());
        let last = broken.len().saturating_sub(1);
        let mut starts_paragraph = true;
        let pitch = Pitch::new(options, line_height);
        let mut baseline = pitch.on_grid(first_baseline);
        let mut ink_below = None;
        for (row, line) in broken.into_iter().enumerate() {
            let mut set_line = set_line(set, style, text, &line, &mut glyphs);
            let placed = &mut glyphs[set_line.glyphs.clone()];
            let ink = pitch.guarded().then(|| ink_extent(set, size, placed));
            if row > 0 {
                baseline += pitch.between(ink_below.flatten(), ink.flatten());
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
            // The last line and a line ended by a line feed keep their
            // natural spaces, unless they were let run over the measure on
            // the strength of their shrink: then they are drawn in to it.
            let measure = options
                .width
                .map(|width| width - inset + set_line.hang.0 + set_line.hang.1);
            let fill =
                measure.filter(|&measure| justify && (!ends_paragraph || set_line.width > measure));
            if let Some(measure) = fill {
                let give = (options.word_space, options.letterspacing * size);
                justify_line(text, &mut set_line, &mut glyphs, measure, give);
            }
            lines.push(set_line);
        }

        let width = lines.iter().map(|line| line.width).fold(0.0, f32::max);
        let measure = options.width.unwrap_or(width);
        for line in &mut lines {
            // A hung mark stays outside whichever edge the line is set to.
            let (left, right) = line.hang;
            line.x = match options.align {
                // Where its indent put it.
                Align::Left => line.x,
                Align::Centre => (measure - line.width + right - left) / 2.0,
                Align::Right => measure - line.width + right,
            };
            for glyph in &mut glyphs[line.glyphs.clone()] {
                glyph.x += line.x;
            }
        }
        // The last line's own depth below its baseline, as the first has
        // its height above.
        let height = lines
            .last()
            .map_or(0.0, |line| line.baseline + line_height - first_baseline);

        TextLayout {
            style,
            glyphs,
            height,
            lines,
            width,
            measure,
            ascent,
            descent,
            line_height,
            cap_height: primary.cap_height().map(|height| height * to_pixels),
            x_height: primary.x_height().map(|height| height * to_pixels),
        }
    }

    /// The first line's baseline, in whole pixels from the top.
    pub fn baseline(&self) -> f32 {
        self.lines.first().map_or(0.0, |line| line.baseline)
    }

    /// The line a byte offset falls in.
    pub fn line_of(&self, byte: usize) -> usize {
        self.lines
            .partition_point(|line| line.text.start <= byte)
            .saturating_sub(1)
    }

    /// Where a caret before `byte` stands: the line, and x in pixels from the
    /// layout's left edge.
    ///
    /// The position is the pen's logical travel, which is the visual position
    /// for left-to-right text. In a right-to-left run it is not; a visual
    /// caret for those is not built yet.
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

    /// The byte offset whose caret is nearest to a point, in pixels from the
    /// layout's top-left. Always a cluster boundary, so a click never lands
    /// between a consonant and its tone mark.
    pub fn byte_at(&self, x: f32, y: f32) -> usize {
        let Some(last) = self.lines.len().checked_sub(1) else {
            return 0;
        };
        // A line's band starts where the first line's would, were it there.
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

    /// The layout's measurements. `ink` is the box the glyph outlines
    /// actually cover, which the caller's glyph source reports per glyph;
    /// see [`Typesetter::metrics`](super::Typesetter::metrics).
    pub(crate) fn metrics_with(&self, ink: [f32; 4]) -> TextMetrics {
        TextMetrics {
            advance: self.width,
            ascent: self.ascent,
            descent: self.descent,
            cap_height: self.cap_height,
            x_height: self.x_height,
            baseline: self.baseline(),
            ink_bounds: ink,
        }
    }
}

/// How far apart consecutive baselines go.
struct Pitch {
    line_height: f32,
    gap: Option<f32>,
    grid: Option<f32>,
}

impl Pitch {
    fn new(options: &LayoutOptions, line_height: f32) -> Pitch {
        Pitch {
            line_height,
            gap: options.line_gap,
            grid: options.baseline_grid.filter(|&unit| unit >= 1.0),
        }
    }

    /// Whether lines are kept apart by their ink, which then has to be
    /// measured.
    fn guarded(&self) -> bool {
        self.gap.is_some()
    }

    /// `y` moved down to the grid, if there is one.
    fn on_grid(&self, y: f32) -> f32 {
        match self.grid {
            Some(unit) => (y / unit - 1e-3).ceil() * unit,
            None => y,
        }
    }

    /// From one baseline to the next: the line height, more where the ink
    /// below the upper line (`above_gap`) and above the lower one would
    /// come closer than the gap, and a whole number of grid units.
    fn between(&self, upper: Option<(f32, f32)>, lower: Option<(f32, f32)>) -> f32 {
        let mut pitch = self.line_height;
        if let (Some(gap), Some((_, below)), Some((above, _))) = (self.gap, upper, lower) {
            pitch = pitch.max((below + above + gap).ceil());
        }
        self.on_grid(pitch)
    }
}

/// How far a line's ink reaches above and below its baseline, in pixels, or
/// `None` for a line that draws nothing.
fn ink_extent(set: &FontSet, size: f32, glyphs: &[PlacedGlyph]) -> Option<(f32, f32)> {
    let mut extent: Option<(f32, f32)> = None;
    for glyph in glyphs {
        let face = set.face(glyph.face);
        let Some(bounds) = face
            .outline(glyph.glyph)
            .and_then(|outline| outline.bounds())
        else {
            continue;
        };
        let scale = size / face.units_per_em();
        let above = (glyph.rise + bounds[3]) * scale;
        let below = -(glyph.rise + bounds[1]) * scale;
        let (seen_above, seen_below) = extent.unwrap_or((above, below));
        extent = Some((seen_above.max(above), seen_below.max(below)));
    }
    extent
}

/// Whether a line's glyphs run in reading order from left to right: false
/// for a line with a right-to-left run in it.
fn reads_left_to_right(glyphs: &[PlacedGlyph]) -> bool {
    glyphs
        .windows(2)
        .all(|pair| pair[1].cluster >= pair[0].cluster)
}

/// Spread `line` to `measure` by its word spaces, each in proportion to its
/// own stretch (or shrink), moving its glyphs and caret stops with them.
///
/// The spaces give within `limits`. Where the line wants more than their
/// stretch and `letter_cap` (the most to add between two letters, in
/// pixels) is not zero, the excess goes
/// between the letters, up to that cap each; what is still left goes back
/// to the spaces. A line that its spaces can fill is never letterspaced.
///
/// Left alone when it has nothing to give: no interior space (and no
/// letterspacing that would cover the whole gap), spaces that would have to
/// close further than they shrink, or glyphs not in reading order from left
/// to right (a right-to-left run), where "the spaces before this glyph" is
/// not what moves it.
fn justify_line(
    text: &str,
    line: &mut LayoutLine,
    glyphs: &mut [PlacedGlyph],
    measure: f32,
    (limits, letter_cap): (WordSpace, f32),
) {
    let slack = measure - line.width;
    let glyphs = &mut glyphs[line.glyphs.clone()];
    if !reads_left_to_right(glyphs) {
        return;
    }
    // The line's interior: not the spaces it starts or ends with.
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
    // The places between two letters: every caret stop inside the line.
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
    // How far everything after each space moves.
    let mut moved = 0.0f32;
    let shifts: Vec<(usize, f32)> = spaces
        .iter()
        .map(|&(offset, space)| {
            let own = if slack >= 0.0 {
                space.stretch
            } else {
                space.shrink
            };
            moved += by_spaces * own / give;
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
        glyph.x += shift_at(glyph.cluster);
    }
    for stop in &mut line.stops {
        stop.1 += shift_at(stop.0);
    }
    line.width = measure;
}

/// Shape one line and append its glyphs.
fn set_line(
    set: &FontSet,
    style: TextStyle,
    text: &str,
    line: &Broken,
    glyphs: &mut Vec<PlacedGlyph>,
) -> LayoutLine {
    let range = line.range.clone();
    let shown_end = range.start + text[range.clone()].trim_end_matches(['\n', '\r']).len();
    let shown = &text[range.start..shown_end];
    // A line that ends inside a word shows a hyphen the text does not hold.
    let hyphenated;
    let shaped = if line.hyphen {
        hyphenated = format!("{shown}-");
        text::shape(set, style, &hyphenated)
    } else {
        text::shape(set, style, shown)
    };
    let size = style.size;
    let tracking = shaped.tracking * size;

    let first_glyph = glyphs.len();
    let mut pen = 0.0f32;
    for run in &shaped.runs {
        let scale = run.scale(size);
        for glyph in &run.glyphs {
            glyphs.push(PlacedGlyph {
                face: run.id,
                glyph: glyph.glyph,
                x: pen + glyph.x_offset * scale,
                // Set once the line's place is known.
                baseline: 0.0,
                rise: glyph.y_offset,
                // The hyphen at the end belongs to the line's last byte.
                cluster: range.start + glyph.cluster.min(shown.len()),
            });
            pen += glyph.x_advance * scale;
            if !run.face.is_mark(glyph.glyph) {
                pen += tracking;
            }
        }
    }

    let mut stops = Vec::new();
    let mut travelled = 0.0f32;
    let mut trailing = 0.0f32;
    // The first and last things on the line and their widths: what may
    // hang in the margin.
    let mut first: Option<(char, f32)> = None;
    let mut final_mark: Option<(char, f32)> = None;
    for (offset, advance) in shaped.cluster_advances(size) {
        // The hyphen set at the line's end is no place for a caret.
        if offset >= shown.len() {
            travelled += advance;
            trailing = 0.0;
            final_mark = Some(('-', advance));
            continue;
        }
        let character = shown[offset..].chars().next().unwrap_or(' ');
        first = first.or(Some((character, advance)));
        if character != ' ' {
            final_mark = Some((character, advance));
        }
        // A combining mark belongs to the base before it: no caret stands
        // between the two.
        let combining = shown[offset..].chars().next().is_some_and(|character| {
            font::is_thai_combining(character) || ('\u{0300}'..='\u{036F}').contains(&character)
        });
        if !combining || stops.is_empty() {
            stops.push((range.start + offset, travelled));
        }
        travelled += advance;
        // Spaces at the end of a line hang: they are not part of its width.
        if shown[offset..].starts_with(' ') {
            trailing += advance;
        } else {
            trailing = 0.0;
        }
    }
    stops.push((shown_end, travelled));

    // Tracking is space between letters: the share after the last letter
    // is not part of the line.
    let width = if final_mark.is_some() {
        travelled - trailing - tracking
    } else {
        travelled - trailing
    };
    let hang_left = first.map_or(0.0, |(mark, advance)| {
        protrusion(mark).0 * (advance - tracking)
    });
    let hang_right = final_mark.map_or(0.0, |(mark, advance)| {
        protrusion(mark).1 * (advance - tracking)
    });
    LayoutLine {
        text: range,
        glyphs: first_glyph..glyphs.len(),
        x: 0.0,
        baseline: 0.0,
        width,
        // At full strength; the layout scales it by its options.
        hang: (hang_left, hang_right),
        hyphenated: line.hyphen,
        stops,
    }
}

#[cfg(test)]
mod tests {
    use super::super::paragraph::DefaultSegmenter;
    use super::*;
    use crate::font::test_fonts::{set, style};

    fn line(text: &str) -> TextLayout {
        TextLayout::build(
            set(),
            style(20.0),
            text,
            &LayoutOptions::LINE,
            &DefaultSegmenter,
        )
    }

    #[test]
    fn a_line_is_as_wide_as_the_shaped_string() {
        let text = "ผัดกะเพรา 45.00";
        let layout = line(text);
        let shaped = text::shape(set(), style(20.0), text).width(20.0);
        assert_eq!(layout.lines.len(), 1);
        assert!((layout.width - shaped).abs() < 1e-3);
        assert_eq!(layout.baseline().fract(), 0.0);
        assert!(layout.cap_height.is_some_and(|height| height > 0.0));
    }

    #[test]
    fn carets_and_hit_tests_agree_on_cluster_boundaries() {
        let text = "น้ำ abc";
        let layout = line(text);
        for (offset, _) in text.char_indices().chain([(text.len(), ' ')]) {
            let (_, x) = layout.caret(offset);
            let found = layout.byte_at(x, 5.0);
            // A byte inside a cluster reports the cluster's start.
            assert!(found <= offset, "{offset} -> {found}");
            assert_eq!(layout.caret(found).1, x);
        }
        // The tone mark is not a caret stop of its own.
        let mark = text.char_indices().nth(1).unwrap().0;
        assert_eq!(layout.caret(mark).1, layout.caret(0).1);
    }

    #[test]
    fn carets_grow_along_a_line_and_restart_on_the_next() {
        let text = "one two three four five six seven";
        let layout = TextLayout::build(
            set(),
            style(20.0),
            text,
            &LayoutOptions::wrapped(120.0),
            &DefaultSegmenter,
        );
        assert!(layout.lines.len() > 1);
        let second = layout.lines[1].text.start;
        assert_eq!(layout.caret(second), (1, 0.0));
        assert!(layout.caret(second - 1).1 > 0.0);
        assert_eq!(layout.byte_at(0.0, layout.line_height * 1.5), second);
        assert_eq!(
            layout.height,
            layout.lines.len() as f32 * layout.line_height
        );
    }

    #[test]
    fn alignment_moves_glyphs_and_carets_together() {
        let options = LayoutOptions::wrapped(300.0).with_align(Align::Right);
        let layout = TextLayout::build(set(), style(20.0), "abc", &options, &DefaultSegmenter);
        let line = &layout.lines[0];
        assert!((line.x - (300.0 - line.width)).abs() < 1e-3);
        assert!((layout.glyphs[0].x - line.x).abs() < 1.0);
        assert!((layout.caret(0).1 - line.x).abs() < 1e-3);
    }

    const RUNNING: &str = "Deposits taken today are held against the visit and shown on \
the day's report. When the client comes in, the deposit is taken off the bill; if \
she does not, it is kept. Either way the drawer and the report agree.";

    #[test]
    fn justified_lines_fill_the_measure_and_the_last_does_not() {
        let measure = 260.0;
        let options = LayoutOptions::wrapped(measure)
            .with_mode(BreakMode::Optimal)
            .with_justify(true);
        let layout = TextLayout::build(set(), style(16.0), RUNNING, &options, &DefaultSegmenter);
        assert!(layout.lines.len() >= 4);
        let (last, body) = layout.lines.split_last().unwrap();
        for line in body {
            assert_eq!(line.width, measure, "{:?}", &RUNNING[line.text.clone()]);
            // The last letter ends at the measure: its pen plus its advance.
            // (The space the line ends with hangs beyond it.)
            let glyph = *layout.glyphs[line.glyphs.clone()]
                .iter()
                .rfind(|glyph| !RUNNING[glyph.cluster..].starts_with(' '))
                .unwrap();
            let face = set().face(glyph.face);
            let advance = face.advance(glyph.glyph) * 16.0 / face.units_per_em();
            assert!(
                (glyph.x + advance - measure).abs() < 0.05,
                "{}",
                glyph.x + advance
            );
            // Glyphs still run left to right, and so do the carets.
            let pens: Vec<f32> = layout.glyphs[line.glyphs.clone()]
                .iter()
                .map(|g| g.x)
                .collect();
            assert!(pens.windows(2).all(|pair| pair[1] >= pair[0]));
            let carets: Vec<f32> = line.stops.iter().map(|stop| stop.1).collect();
            assert!(carets.windows(2).all(|pair| pair[1] >= pair[0]));
        }
        assert!(last.width < measure, "the last line keeps its own spaces");
        // A click on a justified line still finds the cluster under it.
        let line = &layout.lines[1];
        let (offset, x) = line.stops[line.stops.len() / 2];
        assert_eq!(layout.byte_at(x + 0.1, layout.line_height * 1.5), offset);
    }

    #[test]
    fn justifying_moves_no_line_break_away_from_the_text() {
        for mode in [BreakMode::Greedy, BreakMode::Balanced, BreakMode::Optimal] {
            for justify in [false, true] {
                let options = LayoutOptions::wrapped(220.0)
                    .with_mode(mode)
                    .with_justify(justify);
                let layout =
                    TextLayout::build(set(), style(16.0), RUNNING, &options, &DefaultSegmenter);
                let joined: String = layout
                    .lines
                    .iter()
                    .map(|line| &RUNNING[line.text.clone()])
                    .collect();
                assert_eq!(joined, RUNNING, "{mode:?}, justify {justify}");
                // Nothing is squeezed past what its spaces allow: no line is
                // wider than the measure.
                assert!(layout.lines.iter().all(|line| line.width <= 220.5));
            }
        }
    }

    #[test]
    fn a_paragraph_s_first_line_is_indented_and_the_rest_are_not() {
        let text = "one two three four five six seven\neight nine ten eleven twelve";
        let options = LayoutOptions::wrapped(120.0).with_indent(20.0);
        let layout = TextLayout::build(set(), style(16.0), text, &options, &DefaultSegmenter);
        let starts: Vec<bool> = layout
            .lines
            .iter()
            .enumerate()
            .map(|(row, _)| row == 0 || text[layout.lines[row - 1].text.clone()].ends_with('\n'))
            .collect();
        assert!(starts.iter().filter(|start| **start).count() == 2);
        for (line, start) in layout.lines.iter().zip(&starts) {
            let inset = if *start { 20.0 } else { 0.0 };
            assert_eq!(line.x, inset);
            assert_eq!(layout.glyphs[line.glyphs.start].x, inset);
            assert!(
                line.x + line.width <= 120.0 + 0.5,
                "the indent is inside the measure"
            );
        }
        // Justified, an indented line still ends at the measure.
        let justified = options.with_justify(true).with_mode(BreakMode::Optimal);
        let layout = TextLayout::build(set(), style(16.0), text, &justified, &DefaultSegmenter);
        let first = &layout.lines[0];
        assert_eq!((first.x, first.x + first.width), (20.0, 120.0));
        // Centred text has no indent.
        let centred = options.with_align(Align::Centre);
        let layout = TextLayout::build(set(), style(16.0), "abc", &centred, &DefaultSegmenter);
        assert!((layout.lines[0].x - (120.0 - layout.lines[0].width) / 2.0).abs() < 1e-3);
    }

    #[test]
    fn a_line_broken_at_a_soft_hyphen_shows_a_hyphen() {
        let text = "extra\u{00AD}ordinary circum\u{00AD}stances";
        let whole = line(text);
        assert_eq!(whole.lines.len(), 1);
        assert!(!whole.lines[0].hyphenated);
        // Unbroken, the soft hyphens draw nothing.
        let plain = line("extraordinary circumstances");
        assert_eq!(whole.glyphs.len(), plain.glyphs.len());
        assert!((whole.width - plain.width).abs() < 1e-3);

        let narrow = TextLayout::build(
            set(),
            style(20.0),
            text,
            &LayoutOptions::wrapped(70.0),
            &DefaultSegmenter,
        );
        let first = &narrow.lines[0];
        assert!(first.hyphenated);
        assert_eq!(&text[first.text.clone()], "extra\u{00AD}");
        let hyphen = set().face(crate::FaceId(0)).glyph_for('-').unwrap();
        assert_eq!(narrow.glyphs[first.glyphs.end - 1].glyph, hyphen);
        assert_eq!(first.glyphs.len(), "extra-".len());
        // The caret after the line's text stands before the hyphen.
        let (_, end) = narrow.caret(first.text.end - 1);
        assert!(end < first.width);
    }

    #[test]
    fn features_that_change_advances_change_the_layout() {
        use crate::typeset::FontFeatures;
        if !set().face(crate::FaceId(0)).has_feature(b"tnum") {
            return;
        }
        let tabular = style(20.0).with_features(FontFeatures::TABULAR);
        let width = |text: &str| {
            TextLayout::build(
                set(),
                tabular,
                text,
                &LayoutOptions::LINE,
                &DefaultSegmenter,
            )
            .width
        };
        assert_eq!(width("111111"), width("888888"));
    }
}

#[cfg(test)]
mod hyphenated {
    use super::*;
    use crate::font::test_fonts::{set, style};
    use crate::typeset::{DefaultSegmenter, Hyphenating, Hyphenator};

    const TEXT: &str = "Deposits taken today are held against the visit and shown on the day's report. When the client comes in, the deposit is taken off the bill; if she does not, it is kept, and the appointment is marked as a no-show. Either way the drawer and the report agree, and the difference is explained automatically.";

    fn english() -> Hyphenating<DefaultSegmenter> {
        Hyphenating {
            inner: DefaultSegmenter,
            hyphenator: Hyphenator::from_patterns(
                include_str!("../../../liminalkit-test-fonts/hyphenation/hyph-en-us.pat.txt"),
                include_str!("../../../liminalkit-test-fonts/hyphenation/hyph-en-us.hyp.txt"),
            ),
        }
    }

    /// Every line as it is really set, whatever was offered as a break: a
    /// hyphen point inside the `ff` ligature of "difference" once had its
    /// two halves measured as one cluster and let a line run 6 px over.
    #[test]
    fn no_line_of_a_hyphenated_paragraph_runs_over_the_measure() {
        let segmenter = english();
        for measure in [150.0, 180.0, 220.0, 260.0, 300.0] {
            for (mode, justify) in [
                (BreakMode::Greedy, false),
                (BreakMode::Optimal, false),
                (BreakMode::Optimal, true),
            ] {
                let options = LayoutOptions::wrapped(measure)
                    .with_mode(mode)
                    .with_justify(justify)
                    .with_indent(14.0);
                let layout = TextLayout::build(set(), style(14.0), TEXT, &options, &segmenter);
                let hyphen = set().face(crate::FaceId(0));
                let hang =
                    hyphen.advance(hyphen.glyph_for('-').unwrap()) * 14.0 / hyphen.units_per_em();
                for line in &layout.lines {
                    // A filled line's hyphen hangs past the edge; a weighed
                    // one is inside it.
                    let over = if mode == BreakMode::Greedy && line.hyphenated {
                        hang
                    } else {
                        0.0
                    };
                    assert!(
                        line.x + line.width <= measure + over + 0.5,
                        "{mode:?} justify {justify} at {measure}: {:?} is {} wide",
                        &TEXT[line.text.clone()],
                        line.x + line.width
                    );
                }
            }
        }
    }

    #[test]
    fn justified_text_takes_hyphens_and_ragged_text_seldom_does() {
        let segmenter = english();
        let count = |justify: bool| {
            let options = LayoutOptions::wrapped(180.0)
                .with_mode(BreakMode::Optimal)
                .with_justify(justify);
            TextLayout::build(set(), style(14.0), TEXT, &options, &segmenter)
                .lines
                .iter()
                .filter(|line| line.hyphenated)
                .count()
        };
        assert!(count(true) >= 1, "a narrow justified column needs them");
        assert!(count(false) <= count(true));
    }

    mod spacing {
        use super::*;

        fn build(text: &str, options: LayoutOptions) -> TextLayout {
            TextLayout::build(set(), style(20.0), text, &options, &DefaultSegmenter)
        }

        const RUNNING: &str = "Deposits taken today are held against the visit and shown on the day's report. When the client comes in, the deposit is taken off the bill; if she does not, it is kept. Either way the drawer and the report agree.";

        #[test]
        fn a_tracked_line_ends_at_its_last_letter() {
            let mut tracked = style(20.0);
            tracked.tracking = 0.1;
            let text = "TOTAL";
            let layout = TextLayout::build(
                set(),
                tracked,
                text,
                &LayoutOptions::wrapped(300.0).with_align(Align::Right),
                &DefaultSegmenter,
            );
            let shaped = text::shape(set(), tracked, text).width(20.0);
            assert!((layout.width - (shaped - 2.0)).abs() < 1e-3);
            assert!((layout.lines[0].x + layout.width - 300.0).abs() < 1e-3);
        }

        #[test]
        fn a_hung_quote_leaves_the_letters_on_the_edge() {
            let text = "\u{201C}Quoted,\u{201D} she said.";
            let plain = build(text, LayoutOptions::wrapped(400.0));
            let hung = build(
                text,
                LayoutOptions::wrapped(400.0).with_optical_margins(1.0),
            );
            let quote = plain.glyphs[1].x - plain.glyphs[0].x;
            assert_eq!(plain.lines[0].hang, (0.0, 0.0));
            assert!((hung.lines[0].hang.0 - quote * 0.5).abs() < 1e-3);
            assert!(
                (hung.lines[0].x + quote * 0.5).abs() < 1e-3,
                "left of the edge"
            );
            // The Q stands half a quote's width nearer the edge.
            assert!((hung.glyphs[1].x - quote * 0.5).abs() < 1e-3);
            assert_eq!(hung.width, plain.width, "the line is no longer");

            let right = LayoutOptions::wrapped(400.0).with_align(Align::Right);
            let hung = build(text, right.with_optical_margins(1.0));
            let line = &hung.lines[0];
            assert!(line.hang.1 > 0.0, "the full stop hangs");
            assert!((line.x + line.width - (400.0 + line.hang.1)).abs() < 1e-3);
            let half = build(text, right.with_optical_margins(0.5));
            assert!((half.lines[0].hang.1 - line.hang.1 / 2.0).abs() < 1e-3);
        }

        #[test]
        fn a_justified_line_fills_to_its_hung_mark() {
            let options = LayoutOptions::wrapped(230.0)
                .with_justify(true)
                .with_optical_margins(1.0);
            let layout = build(RUNNING, options);
            let hung: Vec<&LayoutLine> = layout.lines[..layout.lines.len() - 1]
                .iter()
                .filter(|line| line.hang.1 > 0.0)
                .collect();
            assert!(!hung.is_empty(), "some line ends in a comma or a stop");
            for line in hung {
                assert!((line.x + line.width - (230.0 + line.hang.1)).abs() < 0.01);
            }
        }

        const THAI: &str = "เงินมัดจำที่รับวันนี้จะถูกหักจากค่าบริการเมื่อลูกค้ามาใช้บริการ";

        #[test]
        fn letterspacing_fills_a_line_with_no_spaces() {
            let justified = LayoutOptions::wrapped(200.0).with_justify(true);
            let plain = build(THAI, justified);
            assert!(plain.lines.len() > 1);
            assert!(plain.lines[0].width < 199.0, "nothing to stretch");
            let spaced = build(THAI, justified.with_letterspacing(1.0));
            assert!((spaced.lines[0].width - 200.0).abs() < 0.01);
            // No mark has left its consonant.
            for (before, after) in plain.glyphs.iter().zip(&spaced.glyphs) {
                assert_eq!(before.glyph, after.glyph);
            }
            let marks_moved = spaced.glyphs.windows(2).any(|pair| {
                set().face(pair[1].face).is_mark(pair[1].glyph) && pair[1].x - pair[0].x > 20.0
            });
            assert!(!marks_moved);
            // A cap too small to fill the line leaves it alone.
            let capped = build(THAI, justified.with_letterspacing(0.001));
            assert_eq!(capped.lines[0].width, plain.lines[0].width);
        }

        #[test]
        fn letterspacing_is_the_last_resort_and_capped() {
            let justified = LayoutOptions::wrapped(150.0).with_justify(true);
            let plain = build(RUNNING, justified);
            let spaced = build(RUNNING, justified.with_letterspacing(0.03));
            assert_eq!(plain.lines.len(), spaced.lines.len());
            let (mut same, mut eased) = (0, 0);
            for (before, after) in plain.lines.iter().zip(&spaced.lines) {
                let (before, after) = (
                    &plain.glyphs[before.glyphs.clone()],
                    &spaced.glyphs[after.glyphs.clone()],
                );
                if before == after {
                    same += 1;
                    continue;
                }
                eased += 1;
                // Two letters of one word: no further apart than the cap.
                let grew = (after[1].x - after[0].x) - (before[1].x - before[0].x);
                assert!(grew > 0.0 && grew <= 0.03 * 20.0 + 1e-3, "{grew}");
            }
            assert!(same > 0, "a line its spaces can fill is not letterspaced");
            assert!(eased > 0, "a loose line is");
        }

        #[test]
        fn a_line_with_tall_marks_is_moved_clear_and_no_other() {
            let text = "aaa\nก\u{0E35}\u{0E49}\naaa";
            let tight = LayoutOptions::LINE.with_line_height(20.0);
            let plain = build(text, tight);
            let pitches = |layout: &TextLayout| -> Vec<f32> {
                layout
                    .lines
                    .windows(2)
                    .map(|pair| pair[1].baseline - pair[0].baseline)
                    .collect()
            };
            assert_eq!(pitches(&plain), vec![20.0, 20.0]);
            let guarded = build(text, tight.with_line_gap(2.0));
            let moved = pitches(&guarded);
            assert!(moved[0] > 20.0, "the stacked marks need room: {moved:?}");
            assert_eq!(moved[1], 20.0);
            assert_eq!(guarded.height, plain.height + moved[0] - 20.0);
            assert_eq!(
                guarded.glyphs.last().unwrap().baseline,
                guarded.lines[2].baseline
            );
            // A click finds the line it lands on.
            let third = guarded.lines[2].text.start;
            assert_eq!(guarded.byte_at(0.0, guarded.lines[2].baseline - 2.0), third);
        }

        /// The narrowest and widest interior word space of the justified
        /// lines, as shares of the face's own space.
        fn space_range(layout: &TextLayout, text: &str) -> (f32, f32) {
            let natural = text::shape(set(), style(20.0), " ").width(20.0);
            let mut range = (f32::INFINITY, 0.0f32);
            for line in &layout.lines[..layout.lines.len() - 1] {
                let shown = text[line.text.clone()].trim_end();
                for (at, _) in shown.match_indices(' ') {
                    let byte = line.text.start + at;
                    let width = layout.caret(byte + 1).1 - layout.caret(byte).1;
                    range = (range.0.min(width / natural), range.1.max(width / natural));
                }
            }
            range
        }

        #[test]
        fn even_limits_keep_spaces_from_closing_up() {
            let options = LayoutOptions::wrapped(330.0)
                .with_mode(BreakMode::Optimal)
                .with_justify(true);
            let close = build(RUNNING, options);
            let even = build(RUNNING, options.with_word_space(WordSpace::EVEN));
            assert_eq!(options.word_space, WordSpace::CLOSE);
            let (tightest, _) = space_range(&even, RUNNING);
            assert!(tightest >= 0.85 - 1e-3, "{tightest}");
            let (close_tightest, _) = space_range(&close, RUNNING);
            assert!(close_tightest >= 2.0 / 3.0 - 1e-3, "{close_tightest}");
            for layout in [&close, &even] {
                for line in &layout.lines[..layout.lines.len() - 1] {
                    assert!((line.width - 330.0).abs() < 0.01);
                }
            }
        }

        #[test]
        fn baselines_sit_on_the_grid() {
            let options = LayoutOptions::LINE.with_line_height(22.0);
            let layout = build("one\ntwo\nthree", options.with_baseline_grid(8.0));
            for line in &layout.lines {
                assert_eq!(line.baseline % 8.0, 0.0, "{}", line.baseline);
            }
            assert_eq!(layout.lines[1].baseline - layout.lines[0].baseline, 24.0);
            let free = build("one\ntwo\nthree", options);
            assert!(layout.lines[0].baseline >= free.lines[0].baseline);
            assert!(layout.lines[0].baseline - free.lines[0].baseline < 8.0);
        }
    }
}
