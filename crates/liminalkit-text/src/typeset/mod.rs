//! Typesetting: deciding where glyphs go, apart from how they are drawn.
//!
//! The rest of this crate turns a string straight into one bitmap. That is
//! the right unit for a label and the wrong one for everything that needs to
//! know more than a width: a caret, a paragraph, two sizes on one baseline, a
//! gradient through the letters, a GPU that wants glyphs rather than pixels.
//!
//! Here the work is split into layers, each cached on what it depends on and
//! nothing else:
//!
//! | Layer | Keyed by | Holds |
//! |---|---|---|
//! | shaping | text, style | glyphs, advances, clusters |
//! | layout | shaping, width, break mode, leading, alignment | lines, positions, caret stops |
//! | glyph coverage | glyph, size, subpixel phase, raster options | one mask |
//!
//! Measuring stops at the first layer and rasterizes nothing. A paint
//! ([`TextPaint`]) is applied when a layout is drawn and is in no key, so a
//! colour or gradient change costs no shaping and no rasterization.
//!
//! A [`Typesetter`] owns all three caches; a [`TextCache`](crate::TextCache)
//! owns a typesetter and shares its shaping layer, so an application has one
//! object to keep. Everything the typesetter keeps between frames is behind
//! [`Typesetter::stats`] and bounded by [`TypesetLimits`].
//!
//! # Paragraphs
//!
//! Where a line *may* end is a [`Segmenter`]'s business; which of those
//! places are taken is a [`BreakMode`]'s. `Greedy` fills each line.
//! `Balanced` evens a short text over the same number of lines. `Optimal`
//! weighs every way of breaking the paragraph and takes the least bad as a
//! whole, by the total-fit method of TeX (the 1979 rules: badness
//! `100 r^3`, demerits `(badness + penalty + 1)^2`, a penalty for a hyphen
//! and a larger one for two running).
//!
//! A word space is [`Glue`]: the face's own space, which may stretch by
//! half and shrink by a third, more readily after a sentence
//! ([`space_factor`]). [`LayoutOptions::with_justify`] shares each line's
//! slack among its spaces in proportion, so both edges are straight; the
//! last line keeps its own spacing.
//!
//! A line that ends at a soft hyphen, or at a hyphen point a segmenter
//! offers inside a word, is set with a hyphen ([`LayoutLine::hyphenated`]).
//! Nothing hyphenates words by itself yet.
//!
//! The numbers and rules are from Knuth, *TeX and METAFONT: New Directions
//! in Typesetting* (1979), and Barron and Rees, *Text Processing and
//! Typesetting with UNIX* (1987); each module says where.
//!
//! The string path ([`TextCache::draw`](crate::TextCache::draw)) is unchanged
//! and remains the default for static labels: one cached bitmap, one blit.
//! Text drawn through a layout is placed to a quarter of a pixel, so the two
//! paths can differ by that much in where a glyph's edge falls.

mod copy;
mod features;
mod glue;
mod glyphs;
mod hyphen;
mod line;
mod margin;
mod metrics;
mod optimal;
mod paint;
pub(crate) mod paragraph;
mod rich;

pub use copy::{
    decimal_split, is_capitals, leading, leading_for, optical_tracking, polish, space,
    TrackingCurve, CAPITAL_TRACKING,
};
pub use features::{Feature, FontFeatures};
pub use glue::{badness, space_factor, Glue, WordSpace};
pub use glyphs::{GlyphKey, GlyphMask, MaskVariant, DEFAULT_GLYPH_BUDGET, PHASES};
pub use hyphen::{Hyphenating, Hyphenator};
pub use line::{LayoutLine, LayoutOptions, PlacedGlyph, TextLayout};
pub use margin::protrusion;
pub use metrics::TextMetrics;
pub use paint::{FillMode, PaintPass, TextFill, TextOutline, TextPaint, TextShadow};
pub use paragraph::{break_lines, BreakMode, BreakOpportunity, DefaultSegmenter, Segmenter};
pub use rich::{RichGlyph, RichLayout, RichLine, TextSpan, HYPHEN_CLUSTER};

use crate::cache::Align;
use crate::font::{FaceId, FontSet, FontSetRef, TextStyle};
use crate::rendering::TextRendering;
use crate::text::{self, ShapedText};
use glyphs::GlyphCache;
use liminalkit_raster::gamma::{self, CoverageCurve};
use liminalkit_raster::{Painter, Rect};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// A style as a cache key: face, size to a tenth of a pixel and tracking to
/// a thousandth of an em in one word, features in the other.
pub(crate) type StyleKey = (u64, u32);

pub(crate) fn style_key(style: TextStyle) -> StyleKey {
    let size = (style.size * 10.0).round().max(0.0) as u64;
    let tracking = ((style.tracking * 1000.0).round() as i64 + (1 << 20)) as u64;
    (
        (u64::from(style.face.0) << 56) | (tracking << 24) | (size & 0x00ff_ffff),
        style.features.bits(),
    )
}

/// Everything about a layout request except the text and the style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct LayoutKey {
    style: StyleKey,
    width: u32,
    mode: BreakMode,
    line_height: u32,
    align: u8,
    justify: bool,
    indent: u32,
    optical_margins: u32,
    letterspacing: u32,
    line_gap: u32,
    baseline_grid: u32,
    word_space: [u32; 2],
}

impl LayoutKey {
    fn new(style: TextStyle, options: &LayoutOptions) -> LayoutKey {
        // No float is NaN-keyed by accident: an absent width or leading is
        // all ones, which no real value's bits are.
        LayoutKey {
            style: style_key(style),
            width: options.width.map_or(u32::MAX, f32::to_bits),
            mode: options.mode,
            line_height: options.line_height.map_or(u32::MAX, f32::to_bits),
            align: match options.align {
                Align::Left => 0,
                Align::Centre => 1,
                Align::Right => 2,
            },
            justify: options.justify,
            indent: options.indent.to_bits(),
            optical_margins: options.optical_margins.to_bits(),
            letterspacing: options.letterspacing.to_bits(),
            line_gap: options.line_gap.map_or(u32::MAX, f32::to_bits),
            baseline_grid: options.baseline_grid.map_or(u32::MAX, f32::to_bits),
            word_space: [
                options.word_space.stretch.to_bits(),
                options.word_space.shrink.to_bits(),
            ],
        }
    }
}

/// How much a [`Typesetter`] may keep. Each cache is cleared whole when it
/// reaches its bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypesetLimits {
    /// Shaped strings.
    pub shaped: usize,
    /// Layouts.
    pub layouts: usize,
    /// Bytes of glyph coverage.
    pub glyph_bytes: usize,
}

impl Default for TypesetLimits {
    fn default() -> TypesetLimits {
        TypesetLimits {
            shaped: 4096,
            layouts: 1024,
            glyph_bytes: DEFAULT_GLYPH_BUDGET,
        }
    }
}

/// What a [`Typesetter`] is holding, for a statistics overlay or a test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TypesetStats {
    pub shaped: usize,
    pub layouts: usize,
    pub glyphs: usize,
    pub glyph_bytes: usize,
    /// Times a string had to be shaped.
    pub shapings: u64,
    /// Times a layout had to be built.
    pub layout_builds: u64,
    /// Wholesale clears of any of the three caches.
    pub evictions: u64,
}

/// One glyph mask placed on the pixel grid: what a renderer draws.
#[derive(Debug, Clone, Copy)]
pub struct PlacedMask<'a> {
    pub key: GlyphKey,
    pub mask: &'a GlyphMask,
    /// The mask's top-left pixel.
    pub x: i32,
    pub y: i32,
}

/// Shaping, layout and glyph coverage, cached in layers.
pub struct Typesetter {
    fonts: FontSetRef,
    limits: TypesetLimits,
    rendering: TextRendering,
    segmenter: Box<dyn Segmenter>,
    /// Nested by style so the inner map can look up an `Rc<str>` with `&str`.
    shaped: HashMap<StyleKey, HashMap<Rc<str>, Rc<ShapedText>>>,
    shaped_count: usize,
    layouts: HashMap<LayoutKey, HashMap<Rc<str>, Rc<TextLayout>>>,
    layout_count: usize,
    glyphs: GlyphCache,
    /// Coverage curves by gamma, contrast, and text and background
    /// lightness. A screen uses a handful; the map is cleared if it ever
    /// holds [`CURVE_LIMIT`]. Gamma and contrast are in the key so that
    /// switching the rendering between two roles costs nothing.
    curves: HashMap<(u32, u32, u8, u8), Box<CoverageCurve>>,
    /// Surfaces this frame's painter cannot read, with their colours: see
    /// [`note_ground`](Self::note_ground).
    grounds: Vec<(Rect, u32)>,
    shapings: u64,
    layout_builds: u64,
    evictions: u64,
}

/// More text-and-background pairs than any screen draws: 256 KiB of tables.
const CURVE_LIMIT: usize = 1024;

impl Typesetter {
    pub fn new(fonts: &'static FontSet) -> Typesetter {
        Typesetter::with_limits(fonts, TypesetLimits::default())
    }

    pub fn from_shared(fonts: Arc<FontSet>) -> Typesetter {
        Typesetter::from_shared_with_limits(fonts, TypesetLimits::default())
    }

    pub fn with_limits(fonts: &'static FontSet, limits: TypesetLimits) -> Typesetter {
        Typesetter::new_inner(FontSetRef::Static(fonts), limits)
    }

    pub fn from_shared_with_limits(fonts: Arc<FontSet>, limits: TypesetLimits) -> Typesetter {
        Typesetter::new_inner(FontSetRef::Shared(fonts), limits)
    }

    pub(crate) fn new_inner(fonts: FontSetRef, limits: TypesetLimits) -> Typesetter {
        Typesetter {
            fonts,
            limits,
            rendering: TextRendering::default(),
            segmenter: Box::new(DefaultSegmenter),
            shaped: HashMap::new(),
            shaped_count: 0,
            layouts: HashMap::new(),
            layout_count: 0,
            glyphs: GlyphCache::new(limits.glyph_bytes),
            curves: HashMap::new(),
            grounds: Vec::new(),
            shapings: 0,
            layout_builds: 0,
            evictions: 0,
        }
    }

    /// The same typesetter, rendering with `rendering` instead of the default.
    pub fn with_rendering(mut self, rendering: TextRendering) -> Typesetter {
        self.set_rendering(rendering);
        self
    }

    pub fn fonts(&self) -> &FontSet {
        &self.fonts
    }

    pub fn rendering(&self) -> TextRendering {
        self.rendering
    }

    /// How glyphs are rasterized and blended from now on.
    ///
    /// Nothing is dropped: glyph masks are keyed by hinting and darkening
    /// and curves by gamma and contrast, and no option moves an advance, so
    /// shaping and layouts stand. Switching back and forth, as text roles
    /// with their own rendering do within one frame, is therefore free.
    pub fn set_rendering(&mut self, rendering: TextRendering) {
        self.rendering = rendering;
    }

    /// Where lines may break from now on. Cached layouts are dropped, since
    /// they were broken by the old rules.
    pub fn set_segmenter(&mut self, segmenter: Box<dyn Segmenter>) {
        self.segmenter = segmenter;
        self.layouts.clear();
        self.layout_count = 0;
    }

    pub fn stats(&self) -> TypesetStats {
        TypesetStats {
            shaped: self.shaped_count,
            layouts: self.layout_count,
            glyphs: self.glyphs.len(),
            glyph_bytes: self.glyphs.bytes(),
            shapings: self.shapings,
            layout_builds: self.layout_builds,
            evictions: self.evictions + self.glyphs.evictions(),
        }
    }

    /// `text` shaped with `style`, from the cache.
    pub fn shaped(&mut self, text: &str, style: TextStyle) -> Rc<ShapedText> {
        let key = style_key(style);
        if let Some(shaped) = self.shaped.get(&key).and_then(|bucket| bucket.get(text)) {
            return shaped.clone();
        }
        let shaped = Rc::new(text::shape(&self.fonts, style, text));
        self.shapings += 1;
        if self.shaped_count >= self.limits.shaped.max(1) {
            self.evictions += 1;
            self.shaped.clear();
            self.shaped_count = 0;
        }
        self.shaped
            .entry(key)
            .or_default()
            .insert(Rc::from(text), shaped.clone());
        self.shaped_count += 1;
        shaped
    }

    /// The pen's travel across `text`, in pixels. Shapes; rasterizes nothing.
    pub fn advance(&mut self, text: &str, style: TextStyle) -> f32 {
        self.shaped(text, style).width(style.size)
    }

    /// `text` laid out with `style` and `options`, from the cache.
    pub fn layout(
        &mut self,
        text: &str,
        style: TextStyle,
        options: &LayoutOptions,
    ) -> Rc<TextLayout> {
        let key = LayoutKey::new(style, options);
        if let Some(layout) = self.layouts.get(&key).and_then(|bucket| bucket.get(text)) {
            return layout.clone();
        }
        let layout = Rc::new(TextLayout::build(
            &self.fonts,
            style,
            text,
            options,
            self.segmenter.as_ref(),
        ));
        self.layout_builds += 1;
        if self.layout_count >= self.limits.layouts.max(1) {
            self.evictions += 1;
            self.layouts.clear();
            self.layout_count = 0;
        }
        self.layouts
            .entry(key)
            .or_default()
            .insert(Rc::from(text), layout.clone());
        self.layout_count += 1;
        layout
    }

    /// The width `characters` of running text take in `style`, in pixels:
    /// that many times the mean advance of the lowercase alphabet, which is
    /// how a compositor casts off copy (characters to the pica from the
    /// alphabet's length).
    ///
    /// For giving body text a comfortable measure: about 55 to 65
    /// characters to the line reads best, and a column of interface text
    /// that simply fills a wide window runs far past that.
    pub fn measure_for(&mut self, style: TextStyle, characters: f32) -> f32 {
        let alphabet = self.advance("abcdefghijklmnopqrstuvwxyz", style);
        alphabet / 26.0 * characters.max(0.0)
    }

    /// How far into `text` its decimal point stands, in pixels: the advance
    /// of what comes before [`decimal_split`]. A column of numbers is
    /// aligned by setting each so that this distance ends at one x; with
    /// tabular figures the digits then line up too. `None` for text with no
    /// digit in it.
    pub fn decimal_anchor(&mut self, text: &str, style: TextStyle) -> Option<f32> {
        let split = decimal_split(text)?;
        Some(self.advance(&text[..split], style))
    }

    /// One unwrapped, left-aligned line.
    pub fn line(&mut self, text: &str, style: TextStyle) -> Rc<TextLayout> {
        self.layout(text, style, &LayoutOptions::LINE)
    }

    /// A layout's measurements, ink bounds included. Reads each glyph's
    /// outline box, so it costs more than reading the layout's own fields;
    /// use those when the ink is not needed.
    pub fn metrics(&self, layout: &TextLayout) -> TextMetrics {
        let mut ink: Option<[f32; 4]> = None;
        for glyph in &layout.glyphs {
            let face = self.fonts.face(glyph.face);
            let Some(bounds) = face.outline(glyph.glyph).and_then(|o| o.bounds()) else {
                continue;
            };
            let scale = layout.style.size / face.units_per_em();
            let y = glyph.baseline - glyph.rise * scale;
            let glyph_box = [
                glyph.x + bounds[0] * scale,
                y - bounds[3] * scale,
                glyph.x + bounds[2] * scale,
                y - bounds[1] * scale,
            ];
            ink = Some(match ink {
                None => glyph_box,
                Some(seen) => [
                    seen[0].min(glyph_box[0]),
                    seen[1].min(glyph_box[1]),
                    seen[2].max(glyph_box[2]),
                    seen[3].max(glyph_box[3]),
                ],
            });
        }
        layout.metrics_with(ink.unwrap_or([0.0; 4]))
    }

    /// The coverage curve for text of lightness `text` over a background of
    /// lightness `background` (both from [`gamma::luma`]), or `None` when
    /// coverage is drawn uncorrected.
    fn curve(&mut self, text: u8, background: u8) -> Option<CoverageCurve> {
        if !self.rendering.corrects_coverage() {
            return None;
        }
        let TextRendering {
            gamma, contrast, ..
        } = self.rendering;
        if self.curves.len() >= CURVE_LIMIT {
            self.curves.clear();
        }
        Some(
            **self
                .curves
                .entry((gamma.to_bits(), contrast.to_bits(), text, background))
                .or_insert_with(|| Box::new(gamma::curve(text, background, gamma, contrast))),
        )
    }

    /// Say that `rect` of this frame is covered by a surface of colour
    /// `rgb` that the painter will not show: one recorded for a GPU to draw,
    /// which leaves the painted frame clear there. Text drawn over it, by
    /// the string cache or through a layout, is then blended for that colour
    /// and not for an unknown one. Later notes lie over earlier ones.
    ///
    /// The notes are a frame's: [`clear_grounds`](Self::clear_grounds)
    /// forgets them, and whoever records the surfaces calls both.
    pub fn note_ground(&mut self, rect: Rect, rgb: u32) {
        self.grounds.push((rect, rgb));
    }

    /// Forget every noted ground: the start of a frame.
    pub fn clear_grounds(&mut self) {
        self.grounds.clear();
    }

    /// The colour of the topmost noted ground under the middle of `area`.
    fn noted_ground(&self, area: Rect) -> Option<u32> {
        let (x, y) = (area.x + area.w / 2, area.y + area.h / 2);
        self.grounds
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains(x, y))
            .map(|&(_, rgb)| rgb)
    }

    /// The lightness of what is under text drawn at `area`, if it can be
    /// known.
    ///
    /// The background is read where it can be: the median lightness of the
    /// opaque pixels at the area's corners. Where none can be read (clipped,
    /// or a layer still transparent because a GPU draws what is under it)
    /// `ground`, the colour the caller knows is there, stands in, and
    /// failing that a ground [noted](Self::note_ground) there. `None` when
    /// there is none of these, or when coverage is drawn uncorrected.
    ///
    /// Read it once for a whole paint, before any of its layers is drawn:
    /// a layer changes the pixels the next would read, and on a recorded
    /// frame it lifts them out altogether.
    pub fn background_over(
        &self,
        painter: &Painter<'_>,
        area: Rect,
        ground: Option<u32>,
    ) -> Option<u8> {
        if !self.rendering.corrects_coverage() {
            return None;
        }
        let gamma = self.rendering.gamma;
        backdrop_luma(painter, area, gamma).or_else(|| {
            ground
                .or_else(|| self.noted_ground(area))
                .map(|ground| gamma::luma(ground, gamma))
        })
    }

    /// The curve for text in `rgb` over a background of lightness
    /// `background` (from [`background_over`](Self::background_over)). With
    /// no background known, the text colour's opposite stands in, as in
    /// Skia.
    pub fn curve_against(&mut self, rgb: u32, background: Option<u8>) -> Option<CoverageCurve> {
        if !self.rendering.corrects_coverage() {
            return None;
        }
        let text = gamma::luma(rgb, self.rendering.gamma);
        self.curve(text, background.unwrap_or_else(|| gamma::opposite(text)))
    }

    /// The curve for text in `rgb` over whatever is at `area`: the two
    /// steps above in one, for the string cache.
    pub(crate) fn curve_over(
        &mut self,
        painter: &Painter<'_>,
        rgb: u32,
        area: Rect,
        ground: Option<u32>,
    ) -> Option<CoverageCurve> {
        let background = self.background_over(painter, area, ground);
        self.curve_against(rgb, background)
    }

    /// Every glyph of `layout` as a mask on the pixel grid, in drawing order.
    ///
    /// `origin` is the layout's top-left in device pixels: x is kept to a
    /// quarter of a pixel, y is rounded so baselines stay on whole rows.
    /// This is the one place positions are quantised, and both the CPU
    /// painter and a GPU recorder go through it, so they cannot disagree
    /// about where a glyph is.
    pub fn place(
        &mut self,
        layout: &TextLayout,
        origin: [f32; 2],
        variant: MaskVariant,
        mut each: impl FnMut(PlacedMask<'_>),
    ) {
        let size = layout.style.size;
        let top = origin[1].round() as i32;
        for glyph in &layout.glyphs {
            let (x, phase) = glyphs::quantise(origin[0] + glyph.x);
            let key = GlyphKey::new(
                glyph.face,
                glyph.glyph,
                size,
                phase,
                glyph.rise,
                &self.rendering,
                variant,
            );
            let mask = self.glyphs.mask(&self.fonts, key, size);
            if mask.is_empty() {
                continue;
            }
            each(PlacedMask {
                key,
                mask,
                x: x + mask.left,
                y: top + glyph.baseline as i32 + mask.top,
            });
        }
    }

    /// One glyph's mask, rasterized on first use: for a caller that wants
    /// to look at coverage itself. `size_px` is the size `key` was made for.
    pub fn mask(&mut self, key: GlyphKey, size_px: f32) -> &GlyphMask {
        self.glyphs.mask(&self.fonts, key, size_px)
    }

    /// Lay out multi-span rich text using this typesetter's fonts and segmenter.
    pub fn layout_spans(
        &self,
        text: &str,
        spans: &[TextSpan],
        options: &LayoutOptions,
    ) -> RichLayout {
        RichLayout::build(&self.fonts, text, spans, options, self.segmenter.as_ref())
    }

    /// Draw a single positioned glyph with the typesetter's cached mask,
    /// hinting, stem darkening, and optional coverage curve.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_glyph(
        &mut self,
        painter: &mut Painter<'_>,
        face: FaceId,
        glyph: u16,
        size_px: f32,
        x: f32,
        baseline_y: i32,
        rise_units: f32,
        rgb: u32,
        curve: Option<&CoverageCurve>,
    ) {
        let (whole_x, phase) = glyphs::quantise(x);
        let key = GlyphKey::new(
            face,
            glyph,
            size_px,
            phase,
            rise_units,
            &self.rendering,
            MaskVariant::Plain,
        );
        let mask = self.glyphs.mask(&self.fonts, key, size_px);
        if mask.is_empty() {
            return;
        }
        let placed = PlacedMask {
            key,
            mask,
            x: whole_x + mask.left,
            y: baseline_y + mask.top,
        };
        blend_solid(painter, &placed, rgb, curve);
    }

    /// Draw a [`RichLayout`] at `origin`, picking each glyph's ink color from
    /// its [`RichGlyph::tag`].
    pub fn draw_rich(
        &mut self,
        painter: &mut Painter<'_>,
        layout: &RichLayout,
        origin: [f32; 2],
        mut color_for_tag: impl FnMut(u32) -> u32,
        ground: Option<u32>,
    ) {
        if layout.glyphs.is_empty() {
            return;
        }
        let top = origin[1].round();
        let span = [
            origin[0],
            top,
            origin[0] + layout.measure.max(layout.width),
            top + layout.height,
        ];
        let area = Typesetter::paint_area(span);
        let background = self.background_over(painter, area, ground);
        let top_i = top as i32;
        for glyph in &layout.glyphs {
            let rgb = color_for_tag(glyph.tag);
            let curve = self.curve_against(rgb, background);
            self.draw_glyph(
                painter,
                glyph.face,
                glyph.glyph,
                glyph.size,
                origin[0] + glyph.x,
                top_i + glyph.baseline as i32,
                glyph.rise,
                rgb,
                curve.as_ref(),
            );
        }
    }

    /// The box a paint's gradient spans and its curve is chosen over: the
    /// layout's measure by its height, at `origin`, as
    /// `[left, top, right, bottom]`.
    pub fn paint_box(layout: &TextLayout, origin: [f32; 2]) -> [f32; 4] {
        let top = origin[1].round();
        [
            origin[0],
            top,
            origin[0] + layout.measure.max(layout.width),
            top + layout.height,
        ]
    }

    /// The whole pixels a [`paint_box`](Self::paint_box) touches: where the
    /// background is read for the coverage curve.
    pub fn paint_area(span: [f32; 4]) -> Rect {
        Rect::new(
            span[0].floor() as i32,
            span[1] as i32,
            (span[2].ceil() - span[0].floor()).max(1.0) as i32,
            (span[3] - span[1]).max(1.0) as i32,
        )
    }

    /// Draw `layout` with `paint`, its top-left at `origin`.
    ///
    /// `ground` is the colour under the text when the painter cannot read it
    /// (see [`background_over`](Self::background_over)); pass `None` over ordinary
    /// painted pixels.
    pub fn draw(
        &mut self,
        painter: &mut Painter<'_>,
        layout: &TextLayout,
        origin: [f32; 2],
        paint: &TextPaint,
        ground: Option<u32>,
    ) {
        let area = Typesetter::paint_area(Typesetter::paint_box(layout, origin));
        let background = self.background_over(painter, area, ground);
        for pass in paint.passes() {
            self.draw_pass(painter, layout, origin, &pass, background);
        }
    }

    /// Draw one layer of a paint (see [`TextPaint::passes`]) over a
    /// background of lightness `background`, read once for the whole paint
    /// with [`background_over`](Self::background_over). [`draw`] calls this
    /// for each layer; a caller that sends some layers elsewhere, to a GPU
    /// say, calls it for the rest.
    ///
    /// [`draw`]: Self::draw
    pub fn draw_pass(
        &mut self,
        painter: &mut Painter<'_>,
        layout: &TextLayout,
        origin: [f32; 2],
        pass: &PaintPass,
        background: Option<u8>,
    ) {
        if layout.glyphs.is_empty() {
            return;
        }
        let opacity = pass.opacity;
        let origin = [origin[0] + pass.offset[0], origin[1] + pass.offset[1]];
        let span = Typesetter::paint_box(layout, origin);
        let rgb = pass.fill.mean_rgb();
        let curve = self.curve_against(rgb, background);
        let plain = pass.fill.is_opaque_solid() && opacity >= 1.0;
        let fill = pass.fill;
        self.place(layout, origin, pass.variant, |placed| {
            if plain {
                blend_solid(painter, &placed, rgb, curve.as_ref());
            } else {
                blend_filled(painter, &placed, &fill, span, opacity, curve.as_ref());
            }
        });
    }
}

/// The median lightness of the opaque pixels at the corners of `area`, or
/// `None` if none of them can be read.
pub(crate) fn backdrop_luma(painter: &Painter<'_>, area: Rect, gamma: f32) -> Option<u8> {
    let mut corners = [0u8; 4];
    let mut count = 0;
    // Corners are nearly always one colour; convert each colour once.
    let mut last: Option<(u32, u8)> = None;
    for (x, y) in [
        (area.x, area.y),
        (area.right() - 1, area.y),
        (area.x, area.bottom() - 1),
        (area.right() - 1, area.bottom() - 1),
    ] {
        let Some(pixel) = painter.backdrop(x, y) else {
            continue;
        };
        let luma = match last {
            Some((seen, luma)) if seen == pixel => luma,
            _ => gamma::luma(pixel, gamma),
        };
        last = Some((pixel, luma));
        corners[count] = luma;
        count += 1;
    }
    let corners = &mut corners[..count];
    corners.sort_unstable();
    match count {
        0 => None,
        _ if count % 2 == 1 => Some(corners[count / 2]),
        _ => Some(((u16::from(corners[count / 2 - 1]) + u16::from(corners[count / 2])) / 2) as u8),
    }
}

/// One opaque colour through a mask: a row at a time.
fn blend_solid(
    painter: &mut Painter<'_>,
    placed: &PlacedMask<'_>,
    rgb: u32,
    curve: Option<&CoverageCurve>,
) {
    let bitmap = &placed.mask.bitmap;
    for row in 0..bitmap.height {
        let start = row * bitmap.width;
        let coverage = &bitmap.pixels[start..start + bitmap.width];
        let y = placed.y + row as i32;
        match curve {
            Some(curve) => painter.blend_coverage_row_mapped(placed.x, y, rgb, coverage, curve),
            None => painter.blend_coverage_row(placed.x, y, rgb, coverage),
        }
    }
}

/// A gradient, a translucent colour or a faded paint through a mask: the
/// fill is evaluated at each covered pixel's centre.
fn blend_filled(
    painter: &mut Painter<'_>,
    placed: &PlacedMask<'_>,
    fill: &TextFill,
    span: [f32; 4],
    opacity: f32,
    curve: Option<&CoverageCurve>,
) {
    let bitmap = &placed.mask.bitmap;
    for row in 0..bitmap.height {
        let y = placed.y + row as i32;
        for column in 0..bitmap.width {
            let coverage = bitmap.pixels[row * bitmap.width + column];
            if coverage == 0 {
                continue;
            }
            let x = placed.x + column as i32;
            let (rgb, alpha) = filled_pixel(fill, span, opacity, curve, [x, y], coverage);
            painter.blend(x, y, rgb, alpha);
        }
    }
}

/// The colour and alpha one covered pixel of filled text is blended with.
///
/// The effects crate's glyph kernel (`glyph::pixel`) and its shader compute
/// the same two numbers; the UI crate's tests hold the two together.
fn filled_pixel(
    fill: &TextFill,
    span: [f32; 4],
    opacity: f32,
    curve: Option<&CoverageCurve>,
    pixel: [i32; 2],
    coverage: u8,
) -> (u32, u8) {
    let corrected = curve.map_or(coverage, |curve| curve[usize::from(coverage)]);
    let color = fill.at([pixel[0] as f32 + 0.5, pixel[1] as f32 + 0.5], span);
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u32;
    let rgb = byte(color[0]) << 16 | byte(color[1]) << 8 | byte(color[2]);
    let alpha = f32::from(corrected) * color[3] * opacity.clamp(0.0, 1.0);
    (rgb, alpha.round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::test_fonts::{set, style};
    use liminalkit_raster::WindowBuffer;

    fn ink(buffer: &WindowBuffer) -> usize {
        buffer.pixels.iter().filter(|&&pixel| pixel != 0).count()
    }

    #[test]
    fn measuring_shapes_once_and_rasterizes_nothing() {
        let mut typesetter = Typesetter::new(set());
        let first = typesetter.advance("ผัดกะเพรา", style(24.0));
        let again = typesetter.advance("ผัดกะเพรา", style(24.0));
        assert_eq!(first, again);
        let stats = typesetter.stats();
        assert_eq!((stats.shapings, stats.shaped), (1, 1));
        assert_eq!((stats.glyphs, stats.glyph_bytes), (0, 0));
    }

    #[test]
    fn a_counter_reuses_its_glyphs() {
        let mut typesetter = Typesetter::new(set());
        let mut buffer = WindowBuffer::new(200, 40);
        let mut painter = Painter::new(&mut buffer);
        let paint = TextPaint::solid(0x00ff_ffff);
        let mut seen = 0;
        for value in ["100,001", "100,002", "100,003", "100,004"] {
            let layout = typesetter.line(value, style(20.0));
            typesetter.draw(&mut painter, &layout, [4.0, 4.0], &paint, None);
            seen = typesetter.stats().glyphs;
        }
        // 1, 0, the comma and four last digits, each at few phases: far
        // fewer masks than four strings of seven glyphs.
        assert!(seen < 20, "{seen} masks");
        assert!(ink(&buffer) > 0);
    }

    #[test]
    fn changing_the_paint_reshapes_and_rasterizes_nothing() {
        let mut typesetter = Typesetter::new(set());
        let mut buffer = WindowBuffer::new(240, 60);
        let mut painter = Painter::new(&mut buffer);
        let layout = typesetter.line("Reports", style(28.0));
        typesetter.draw(
            &mut painter,
            &layout,
            [8.0, 8.0],
            &TextPaint::solid(0xffffff),
            None,
        );
        let before = typesetter.stats();
        let gradient = TextPaint::filled(TextFill::linear([0.0, 1.0], &[0xffff_8800, 0xff00_88ff]))
            .with_opacity(0.8);
        let layout = typesetter.line("Reports", style(28.0));
        typesetter.draw(&mut painter, &layout, [8.0, 8.0], &gradient, None);
        assert_eq!(typesetter.stats(), before);
    }

    #[test]
    fn a_layout_at_a_whole_pixel_matches_the_string_rasterizer() {
        // The same outlines through two paths: per glyph at phase 0, and the
        // whole string at once. Glyphs inside the string sit at fractional
        // pens the glyph path rounds to quarters, so the comparison is of
        // total ink, which a sub-pixel shift preserves.
        let text = "Hxo";
        let mut typesetter = Typesetter::new(set()).with_rendering(TextRendering::UNCORRECTED);
        let mut glyph_buffer = WindowBuffer::new(120, 50);
        let mut painter = Painter::new(&mut glyph_buffer);
        let layout = typesetter.line(text, style(24.0));
        typesetter.draw(
            &mut painter,
            &layout,
            [5.0, 5.0],
            &TextPaint::solid(0xffffff),
            None,
        );

        let rendered = text::render(set(), style(24.0), text);
        let glyph_ink: u64 = glyph_buffer
            .pixels
            .iter()
            .map(|p| u64::from(p & 0xff))
            .sum();
        let string_ink: u64 = rendered.bitmap.pixels.iter().map(|&c| u64::from(c)).sum();
        let difference = glyph_ink.abs_diff(string_ink) as f64 / string_ink as f64;
        assert!(difference < 0.02, "{glyph_ink} against {string_ink}");
    }

    #[test]
    fn a_shadow_and_an_outline_add_ink_around_the_text() {
        let mut typesetter = Typesetter::new(set());
        let layout = typesetter.line("Map", style(24.0));
        let draw = |typesetter: &mut Typesetter, paint: &TextPaint| {
            let mut buffer = WindowBuffer::new(120, 50);
            let mut painter = Painter::new(&mut buffer);
            typesetter.draw(&mut painter, &layout, [10.0, 8.0], paint, None);
            ink(&buffer)
        };
        let plain = draw(&mut typesetter, &TextPaint::solid(0xffffff));
        let shadowed = draw(
            &mut typesetter,
            &TextPaint::solid(0xffffff).with_shadow(TextShadow {
                color: 0xff40_4040,
                offset: [2.0, 2.0],
                blur: 2.0,
            }),
        );
        let outlined = draw(
            &mut typesetter,
            &TextPaint::solid(0xffffff).with_outline(TextOutline {
                color: 0xff20_2020,
                width: 1.5,
            }),
        );
        assert!(shadowed > plain);
        assert!(outlined > plain);
    }

    #[test]
    fn metrics_report_ink_that_leaves_the_advance() {
        let mut typesetter = Typesetter::new(set());
        let layout = typesetter.line("Hg", style(30.0));
        let metrics = typesetter.metrics(&layout);
        assert_eq!(metrics.baseline, layout.baseline());
        assert!(metrics.ink_bounds[1] < metrics.baseline);
        assert!(metrics.ink_bounds[3] > metrics.baseline, "g descends");
        let cap = metrics.cap_height.unwrap();
        assert!((metrics.baseline - metrics.ink_bounds[1] - cap).abs() < 1.0);
    }

    #[test]
    fn switching_the_rendering_keeps_every_cache() {
        let mut typesetter = Typesetter::new(set());
        let mut buffer = WindowBuffer::new(200, 50);
        let mut painter = Painter::new(&mut buffer);
        let paint = TextPaint::solid(0xffffff);
        let hinted = TextRendering::DEFAULT
            .with_gamma(2.2, 0.0)
            .with_hinting(crate::Hinting::Vertical);
        let layout = typesetter.line("Settings", style(15.0));
        typesetter.draw(&mut painter, &layout, [4.0, 4.0], &paint, None);
        let plain = typesetter.stats();
        typesetter.set_rendering(hinted);
        typesetter.draw(&mut painter, &layout, [4.0, 24.0], &paint, None);
        let both = typesetter.stats();
        assert!(both.glyphs > plain.glyphs, "hinted masks are their own");
        // Back and forth again: nothing new is shaped, laid out or rasterized.
        for rendering in [TextRendering::DEFAULT, hinted, TextRendering::DEFAULT] {
            typesetter.set_rendering(rendering);
            typesetter.draw(&mut painter, &layout, [4.0, 4.0], &paint, None);
        }
        assert_eq!(typesetter.stats(), both);
        assert_eq!(typesetter.curves.len(), 2);
    }

    #[test]
    fn a_noted_ground_stands_in_where_the_frame_cannot_be_read() {
        let mut typesetter = Typesetter::new(set());
        // A premultiplied frame that is still clear: nothing to read.
        let mut buffer = WindowBuffer::new(60, 40);
        let painter = Painter::new_premultiplied(&mut buffer);
        let area = Rect::new(10, 10, 20, 10);
        assert_eq!(typesetter.background_over(&painter, area, None), None);
        typesetter.note_ground(Rect::new(0, 0, 60, 40), 0x202020);
        typesetter.note_ground(Rect::new(5, 5, 30, 20), 0xf0f0f0);
        let noted = typesetter.background_over(&painter, area, None);
        assert_eq!(noted, Some(gamma::luma(0xf0f0f0, 1.8)), "the topmost");
        let told = typesetter.background_over(&painter, area, Some(0x808080));
        assert_eq!(
            told,
            Some(gamma::luma(0x808080, 1.8)),
            "the caller knows best"
        );
        let elsewhere = typesetter.background_over(&painter, Rect::new(40, 30, 10, 6), None);
        assert_eq!(elsewhere, Some(gamma::luma(0x202020, 1.8)));
        typesetter.clear_grounds();
        assert_eq!(typesetter.background_over(&painter, area, None), None);
    }

    #[test]
    fn a_measure_in_characters_is_about_that_many_letters_wide() {
        let mut typesetter = Typesetter::new(set());
        let measure = typesetter.measure_for(style(16.0), 60.0);
        let text = "the quick brown fox jumps over the lazy dog and runs off again";
        let sixty: String = text.chars().take(60).collect();
        let set_width = typesetter.advance(&sixty, style(16.0));
        // Real text has spaces and favours narrow letters, so it runs a
        // little under the alphabet's mean.
        assert!(
            set_width < measure && set_width > measure * 0.8,
            "{set_width} in {measure}"
        );
        assert_eq!(typesetter.measure_for(style(16.0), 0.0), 0.0);
    }

    #[test]
    fn numbers_set_to_one_anchor_line_up_on_their_points() {
        let mut typesetter = Typesetter::new(set());
        let tabular = style(16.0).with_features(FontFeatures::TABULAR);
        let numbers = ["1,290.00", "25,653.5", "890", "0.125"];
        // Each number's left edge when its point is put at x = 100.
        let lefts: Vec<f32> = numbers
            .iter()
            .map(|number| 100.0 - typesetter.decimal_anchor(number, tabular).unwrap())
            .collect();
        for (number, left) in numbers.iter().zip(&lefts) {
            let split = decimal_split(number).unwrap();
            let whole = typesetter.advance(&number[..split], tabular);
            assert!((left + whole - 100.0).abs() < 1e-3, "{number}");
        }
        assert!(lefts[1] < lefts[0] && lefts[0] < lefts[2] && lefts[2] < lefts[3]);
        assert_eq!(typesetter.decimal_anchor("n/a", tabular), None);
    }

    #[test]
    fn the_layout_cache_is_keyed_by_width_and_mode() {
        let mut typesetter = Typesetter::new(set());
        let text = "one two three four five six";
        typesetter.layout(text, style(20.0), &LayoutOptions::wrapped(100.0));
        typesetter.layout(text, style(20.0), &LayoutOptions::wrapped(100.0));
        assert_eq!(typesetter.stats().layout_builds, 1);
        typesetter.layout(text, style(20.0), &LayoutOptions::wrapped(120.0));
        typesetter.layout(
            text,
            style(20.0),
            &LayoutOptions::wrapped(100.0).with_mode(BreakMode::Balanced),
        );
        assert_eq!(typesetter.stats().layout_builds, 3);
    }
}
