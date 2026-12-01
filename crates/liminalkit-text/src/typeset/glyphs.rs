//! Coverage masks for single glyphs, kept between frames.
//!
//! The string cache holds one bitmap per string, which is ideal for a label
//! that never changes and wasteful for a counter: `100,001` and `100,002`
//! share six glyphs and nothing in that cache. Here the unit is the glyph,
//! at one of four horizontal subpixel positions, so text can start at a
//! fractional x (smooth scrolling, exact centring) without a mask per
//! position, and a GPU atlas has something of a fixed, reusable size to
//! hold.
//!
//! The mask comes from the same outline code as the string rasterizer
//! (`text::glyph_polylines`), so a glyph has one shape whichever
//! path draws it.

use crate::font::{FaceId, FontSet};
use crate::rendering::{Hinting, TextRendering, VerticalGrid};
use crate::text::{glyph_polylines, GlyphPlacement};
use liminalkit_raster::kernel::{CoverageBitmap, FillRule, RasterKernel};
use std::collections::HashMap;

/// Horizontal subpixel positions a glyph is rasterized at: quarters of a
/// pixel. Layout keeps full precision; only the final placement is rounded
/// to one of these.
pub const PHASES: u8 = 4;

/// Which form of a glyph's mask is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaskVariant {
    /// The glyph itself.
    Plain,
    /// Blurred, for a shadow or glow. The radius is in quarter pixels.
    Blurred(u16),
    /// Grown outwards, for an outline. The reach is in quarter pixels.
    Dilated(u16),
}

impl MaskVariant {
    /// A blur of `radius` pixels, or the plain mask when that rounds to none.
    pub fn blurred(radius: f32) -> MaskVariant {
        match quarter_pixels(radius) {
            0 => MaskVariant::Plain,
            quarters => MaskVariant::Blurred(quarters),
        }
    }

    /// A mask reaching `width` pixels beyond the glyph's edge.
    pub fn dilated(width: f32) -> MaskVariant {
        match quarter_pixels(width) {
            0 => MaskVariant::Plain,
            quarters => MaskVariant::Dilated(quarters),
        }
    }
}

fn quarter_pixels(pixels: f32) -> u16 {
    (pixels.max(0.0) * 4.0).round().min(1024.0) as u16
}

/// Everything that decides what a glyph's mask looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    pub face: FaceId,
    pub glyph: u16,
    /// Pixel size in tenths, as the string cache keys it.
    pub size: u32,
    /// 0 to [`PHASES`]` - 1`: the pen's fractional x in quarter pixels.
    pub phase: u8,
    pub hinting: Hinting,
    /// Stem darkening in 1/1024 px.
    pub darkening: u16,
    /// The glyph's height above the baseline in design units, as bits. A
    /// mark's mask depends on it: unhinted it sets the fractional row, and
    /// hinted the grid stretches the offset together with the outline.
    pub rise: u32,
    pub variant: MaskVariant,
}

impl GlyphKey {
    /// The key for `glyph` of `face` at `size_px`, drawn with `rendering`.
    pub fn new(
        face: FaceId,
        glyph: u16,
        size_px: f32,
        phase: u8,
        rise: f32,
        rendering: &TextRendering,
        variant: MaskVariant,
    ) -> GlyphKey {
        GlyphKey {
            face,
            glyph,
            size: (size_px * 10.0).round().max(0.0) as u32,
            phase: phase % PHASES,
            hinting: rendering.hinting,
            darkening: (rendering.darkening_px(size_px) * 1024.0).round() as u16,
            // -0.0 and 0.0 are one position.
            rise: (rise + 0.0).to_bits(),
            variant,
        }
    }

    /// The key as four words with no meaning to anyone else: what a glyph
    /// atlas outside this crate files the mask under.
    pub fn pack(&self) -> [u32; 4] {
        let (tag, amount) = match self.variant {
            MaskVariant::Plain => (0u32, 0u16),
            MaskVariant::Blurred(quarters) => (1, quarters),
            MaskVariant::Dilated(quarters) => (2, quarters),
        };
        let hinting = match self.hinting {
            Hinting::None => 0u32,
            Hinting::Vertical => 1,
        };
        [
            u32::from(self.face.0) << 16 | u32::from(self.glyph),
            (self.size & 0x00ff_ffff) << 8 | u32::from(self.phase) << 6 | hinting << 5 | tag << 3,
            u32::from(self.darkening) << 16 | u32::from(amount),
            self.rise,
        ]
    }
}

/// One glyph's coverage and where it sits.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphMask {
    pub bitmap: CoverageBitmap,
    /// From the pen's whole-pixel x to the bitmap's left column.
    pub left: i32,
    /// From the baseline row to the bitmap's top row (negative is above).
    pub top: i32,
}

impl GlyphMask {
    fn empty() -> GlyphMask {
        GlyphMask {
            bitmap: CoverageBitmap {
                width: 0,
                height: 0,
                pixels: Vec::new(),
            },
            left: 0,
            top: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.bitmap.width == 0 || self.bitmap.height == 0
    }
}

/// A pen x split into its whole pixel and its phase, rounding to the nearest
/// quarter.
pub(crate) fn quantise(x: f32) -> (i32, u8) {
    let quarters = (x * f32::from(PHASES)).round() as i64;
    let whole = quarters.div_euclid(i64::from(PHASES));
    let phase = quarters.rem_euclid(i64::from(PHASES));
    (whole as i32, phase as u8)
}

/// Glyph masks by [`GlyphKey`], bounded by bytes of coverage. Reached
/// through the [`Typesetter`](super::Typesetter) that owns it.
pub(crate) struct GlyphCache {
    masks: HashMap<GlyphKey, GlyphMask>,
    bytes: usize,
    budget: usize,
    evictions: u64,
    kernel: RasterKernel,
    points: Vec<[f32; 2]>,
    subpaths: Vec<(usize, usize)>,
}

/// Coverage for every glyph of several screens of text at UI sizes.
pub const DEFAULT_GLYPH_BUDGET: usize = 8 * 1024 * 1024;

impl GlyphCache {
    pub fn new(budget: usize) -> GlyphCache {
        GlyphCache {
            masks: HashMap::new(),
            bytes: 0,
            budget: budget.max(1),
            evictions: 0,
            kernel: RasterKernel::new(),
            points: Vec::new(),
            subpaths: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.masks.len()
    }

    /// Bytes of coverage held.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Wholesale clears so far. Rising every frame means the budget is too
    /// small for the screen.
    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    pub fn clear(&mut self) {
        self.masks.clear();
        self.bytes = 0;
    }

    /// The mask for `key`, rasterized on first use.
    ///
    /// `size_px` is the exact size the key was made from; the key rounds it
    /// and the outline does not.
    pub fn mask(&mut self, fonts: &FontSet, key: GlyphKey, size_px: f32) -> &GlyphMask {
        if !self.masks.contains_key(&key) {
            let mask = self.rasterize(fonts, key, size_px);
            let bytes = mask.bitmap.pixels.len();
            if !self.masks.is_empty() && self.bytes.saturating_add(bytes) > self.budget {
                // Wholesale, as the string cache does and for its reason:
                // the working set is screen-sized, and an LRU would write to
                // the cache on every hit.
                self.evictions += 1;
                self.clear();
            }
            self.bytes += bytes;
            self.masks.insert(key, mask);
        }
        &self.masks[&key]
    }

    fn rasterize(&mut self, fonts: &FontSet, key: GlyphKey, size_px: f32) -> GlyphMask {
        let plain = GlyphKey {
            variant: MaskVariant::Plain,
            ..key
        };
        match key.variant {
            MaskVariant::Plain => self.outline_mask(fonts, key, size_px),
            MaskVariant::Blurred(quarters) => {
                let source = self.mask(fonts, plain, size_px).clone();
                blur(&source, f32::from(quarters) / 4.0)
            }
            MaskVariant::Dilated(quarters) => {
                let source = self.mask(fonts, plain, size_px).clone();
                dilate(&source, f32::from(quarters) / 4.0)
            }
        }
    }

    fn outline_mask(&mut self, fonts: &FontSet, key: GlyphKey, size_px: f32) -> GlyphMask {
        let face = fonts.face(key.face);
        let scale = size_px / face.units_per_em();
        let grid = match key.hinting {
            Hinting::None => None,
            Hinting::Vertical => VerticalGrid::new(face, scale),
        };
        let placement = GlyphPlacement {
            x: f32::from(key.phase) / f32::from(PHASES),
            baseline_y: 0.0,
            rise: f32::from_bits(key.rise),
            scale,
            grid: grid.as_ref(),
            darkening: f32::from(key.darkening) / 1024.0,
        };
        let outlined = glyph_polylines(
            face,
            key.glyph,
            &placement,
            &mut self.points,
            &mut self.subpaths,
        );
        if !outlined || self.subpaths.is_empty() {
            return GlyphMask::empty();
        }

        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for point in &self.points {
            bounds[0] = bounds[0].min(point[0]);
            bounds[1] = bounds[1].min(point[1]);
            bounds[2] = bounds[2].max(point[0]);
            bounds[3] = bounds[3].max(point[1]);
        }
        // One pixel of margin, so an anti-aliased edge is never cut by the
        // bitmap's own boundary.
        let left = bounds[0].floor() as i32 - 1;
        let top = bounds[1].floor() as i32 - 1;
        let width = (bounds[2].ceil() as i32 + 1 - left).max(1) as usize;
        let height = (bounds[3].ceil() as i32 + 1 - top).max(1) as usize;
        for point in &mut self.points {
            point[0] -= left as f32;
            point[1] -= top as f32;
        }

        let mut bitmap = CoverageBitmap::new(width, height);
        self.kernel.fill(
            &self.points,
            &self.subpaths,
            width,
            height,
            FillRule::NonZero,
            |row, x0, x1, coverage| {
                bitmap.blend_max_row(x0, row, &coverage[x0..=x1]);
            },
        );
        GlyphMask { bitmap, left, top }
    }
}

/// A mask grown by `margin` pixels on every side, its coverage copied in.
fn padded(source: &GlyphMask, margin: usize) -> GlyphMask {
    let width = source.bitmap.width + 2 * margin;
    let height = source.bitmap.height + 2 * margin;
    let mut bitmap = CoverageBitmap::new(width, height);
    for row in 0..source.bitmap.height {
        let from = row * source.bitmap.width;
        let to = (row + margin) * width + margin;
        bitmap.pixels[to..to + source.bitmap.width]
            .copy_from_slice(&source.bitmap.pixels[from..from + source.bitmap.width]);
    }
    GlyphMask {
        bitmap,
        left: source.left - margin as i32,
        top: source.top - margin as i32,
    }
}

/// Three box passes each way: close to a Gaussian of the same reach, and
/// what the effects crate's shadows use.
fn blur(source: &GlyphMask, radius: f32) -> GlyphMask {
    if source.is_empty() {
        return source.clone();
    }
    let reach = (radius / 2.0).round().max(1.0) as usize;
    let mut mask = padded(source, reach * 3);
    let (width, height) = (mask.bitmap.width, mask.bitmap.height);
    let mut scratch = vec![0u8; width.max(height)];
    let mut column = vec![0u8; height];
    for _ in 0..3 {
        for row in 0..height {
            let line = &mut mask.bitmap.pixels[row * width..(row + 1) * width];
            box_pass(line, &mut scratch[..width], reach);
        }
        for x in 0..width {
            for (row, value) in column.iter_mut().enumerate() {
                *value = mask.bitmap.pixels[row * width + x];
            }
            box_pass(&mut column, &mut scratch[..height], reach);
            for (row, value) in column.iter().enumerate() {
                mask.bitmap.pixels[row * width + x] = *value;
            }
        }
    }
    mask
}

/// One box blur of half-width `reach` along a line, in place.
fn box_pass(line: &mut [u8], scratch: &mut [u8], reach: usize) {
    let window = (2 * reach + 1) as u32;
    let mut sum = 0u32;
    for index in 0..line.len() + reach {
        if index < line.len() {
            sum += u32::from(line[index]);
        }
        if index >= window as usize {
            sum -= u32::from(line[index - window as usize]);
        }
        if index >= reach {
            scratch[index - reach] = ((sum + window / 2) / window) as u8;
        }
    }
    line.copy_from_slice(scratch);
}

/// Every pixel takes the greatest coverage within `reach` pixels of it, with
/// the last half pixel of the disc fading so the grown edge stays smooth.
fn dilate(source: &GlyphMask, reach: f32) -> GlyphMask {
    if source.is_empty() {
        return source.clone();
    }
    let margin = reach.ceil() as usize + 1;
    let grown = padded(source, margin);
    let (width, height) = (grown.bitmap.width, grown.bitmap.height);
    let span = margin as i32;
    let mut disc: Vec<(i32, i32, f32)> = Vec::new();
    for dy in -span..=span {
        for dx in -span..=span {
            let distance = ((dx * dx + dy * dy) as f32).sqrt();
            let weight = (reach + 0.5 - distance).clamp(0.0, 1.0);
            if weight > 0.0 {
                disc.push((dx, dy, weight));
            }
        }
    }
    let mut out = CoverageBitmap::new(width, height);
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let mut most = 0.0f32;
            for &(dx, dy, weight) in &disc {
                let (sx, sy) = (x + dx, y + dy);
                if sx < 0 || sy < 0 || sx >= width as i32 || sy >= height as i32 {
                    continue;
                }
                let value = f32::from(grown.bitmap.pixels[sy as usize * width + sx as usize]);
                most = most.max(value * weight);
            }
            out.pixels[y as usize * width + x as usize] = most.round() as u8;
        }
    }
    GlyphMask {
        bitmap: out,
        left: grown.left,
        top: grown.top,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::test_fonts::{latin, set, LATIN};

    fn key(character: char, phase: u8, variant: MaskVariant) -> GlyphKey {
        GlyphKey::new(
            LATIN,
            latin().glyph_for(character).unwrap(),
            20.0,
            phase,
            0.0,
            &TextRendering::DEFAULT,
            variant,
        )
    }

    fn ink(mask: &GlyphMask) -> u32 {
        mask.bitmap.pixels.iter().map(|&c| u32::from(c)).sum()
    }

    #[test]
    fn quantising_rounds_to_the_nearest_quarter() {
        assert_eq!(quantise(3.0), (3, 0));
        assert_eq!(quantise(3.3), (3, 1));
        assert_eq!(quantise(3.9), (4, 0));
        assert_eq!(quantise(-0.25), (-1, 3));
    }

    #[test]
    fn a_glyph_is_rasterized_once_per_phase() {
        let mut cache = GlyphCache::new(DEFAULT_GLYPH_BUDGET);
        let first = cache
            .mask(set(), key('a', 0, MaskVariant::Plain), 20.0)
            .clone();
        cache.mask(set(), key('a', 0, MaskVariant::Plain), 20.0);
        assert_eq!(cache.len(), 1);
        let shifted = cache
            .mask(set(), key('a', 2, MaskVariant::Plain), 20.0)
            .clone();
        assert_eq!(cache.len(), 2);
        assert_ne!(first.bitmap.pixels, shifted.bitmap.pixels);
        // Half a pixel to the right moves ink, it does not add any.
        let (a, b) = (ink(&first) as f32, ink(&shifted) as f32);
        assert!((a - b).abs() / a < 0.02, "{a} against {b}");
    }

    #[test]
    fn a_space_has_an_empty_mask() {
        let mut cache = GlyphCache::new(DEFAULT_GLYPH_BUDGET);
        assert!(cache
            .mask(set(), key(' ', 0, MaskVariant::Plain), 20.0)
            .is_empty());
        assert_eq!(cache.bytes(), 0);
    }

    #[test]
    fn a_blurred_mask_keeps_its_ink_and_spreads_it() {
        let mut cache = GlyphCache::new(DEFAULT_GLYPH_BUDGET);
        let plain = cache
            .mask(set(), key('o', 0, MaskVariant::Plain), 20.0)
            .clone();
        let soft = cache
            .mask(set(), key('o', 0, MaskVariant::blurred(3.0)), 20.0)
            .clone();
        assert!(soft.bitmap.width > plain.bitmap.width);
        assert!(soft.left < plain.left && soft.top < plain.top);
        let (a, b) = (ink(&plain) as f32, ink(&soft) as f32);
        assert!((a - b).abs() / a < 0.1, "{a} against {b}");
        assert!(soft.bitmap.pixels.iter().max() < plain.bitmap.pixels.iter().max());
    }

    #[test]
    fn a_dilated_mask_covers_the_glyph_and_more() {
        let mut cache = GlyphCache::new(DEFAULT_GLYPH_BUDGET);
        let plain = cache
            .mask(set(), key('o', 0, MaskVariant::Plain), 20.0)
            .clone();
        let grown = cache
            .mask(set(), key('o', 0, MaskVariant::dilated(1.0)), 20.0)
            .clone();
        assert!(ink(&grown) > ink(&plain));
        let (dx, dy) = (
            (plain.left - grown.left) as usize,
            (plain.top - grown.top) as usize,
        );
        for y in 0..plain.bitmap.height {
            for x in 0..plain.bitmap.width {
                assert!(grown.bitmap.get(x + dx, y + dy) >= plain.bitmap.get(x, y));
            }
        }
    }

    #[test]
    fn the_cache_is_bounded_by_bytes() {
        let mut cache = GlyphCache::new(2_000);
        for character in 'a'..='z' {
            cache.mask(set(), key(character, 0, MaskVariant::Plain), 20.0);
        }
        assert!(cache.bytes() <= 2_000);
        assert!(cache.evictions() > 0);
    }

    #[test]
    fn packed_keys_tell_variants_and_phases_apart() {
        let packed: Vec<[u32; 4]> = [
            key('a', 0, MaskVariant::Plain),
            key('a', 1, MaskVariant::Plain),
            key('a', 0, MaskVariant::blurred(1.0)),
            key('a', 0, MaskVariant::dilated(1.0)),
            key('b', 0, MaskVariant::Plain),
        ]
        .iter()
        .map(GlyphKey::pack)
        .collect();
        for (index, one) in packed.iter().enumerate() {
            for other in &packed[index + 1..] {
                assert_ne!(one, other);
            }
        }
    }
}
