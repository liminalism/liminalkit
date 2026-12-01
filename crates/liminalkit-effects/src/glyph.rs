//! Text for a renderer other than the CPU: glyph coverage in an atlas, and
//! the blocks that say where each glyph goes and how it is coloured.
//! **EXPERIMENTAL**.
//!
//! This crate knows nothing about fonts. A glyph arrives as a rectangle of
//! coverage bytes under a key that means something only to whoever made it
//! (the text crate's glyph cache, through the UI crate). What is defined here
//! is the part a GPU and the CPU have to agree on:
//!
//! * a [`GlyphAtlas`], one single-channel image that masks are packed into
//!   and kept in between frames;
//! * a [`GlyphQuad`] per glyph and a [`TextRun`] per run of them, as plain
//!   blocks with a layout table the shader's structs are written from;
//! * [`pixel`], the colour and alpha one covered pixel is blended with. It is
//!   the specification: [`EffectFrame::composite`](crate::frame::EffectFrame)
//!   draws with it, and `shaders/text.wgsl` is the same arithmetic.
//!
//! Coverage correction is one 256-entry curve per run, chosen on the CPU
//! (text lightness against the lightness of what is under it) and looked up
//! per pixel; nothing else corrects coverage, so nothing is corrected twice.

use std::collections::HashMap;

use crate::geom::Argb;
use crate::instance::GradientMode;
use crate::material::Fill;

/// A coverage remap: corrected coverage for each raw coverage byte.
pub type Curve = [u8; 256];

/// Where a mask sits in the atlas, in texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtlasSlot {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

/// A row of the atlas that masks of about one height are packed along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shelf {
    y: u32,
    height: u32,
    used: u32,
}

/// Glyph masks packed into one square, single-channel image.
///
/// Masks stay from frame to frame. When one does not fit,
/// [`get_or_insert`](Self::get_or_insert) says so and the caller paints that
/// text on the CPU instead; the atlas is then emptied at the next
/// [`begin_frame`](Self::begin_frame), never in the middle of a frame, since
/// quads already recorded point into it.
///
/// A renderer keeps its texture current by remembering two numbers, the
/// [`generation`](Self::generation) and [`version`](Self::version) it last
/// uploaded: see [`pending`](Self::pending).
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphAtlas {
    size: u32,
    pixels: Vec<u8>,
    slots: HashMap<[u32; 4], AtlasSlot>,
    shelves: Vec<Shelf>,
    generation: u64,
    base_version: u64,
    version: u64,
    /// `[left, top, right, bottom]` of everything inserted this frame.
    dirty: Option<[u32; 4]>,
    full: bool,
    overflows: u64,
}

impl Default for GlyphAtlas {
    fn default() -> GlyphAtlas {
        GlyphAtlas::new(GlyphAtlas::DEFAULT_SIZE)
    }
}

/// What a renderer has to upload to bring its texture up to date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtlasUpload {
    /// Nothing changed.
    Nothing,
    /// These texels changed: `[left, top, right, bottom]`.
    Region([u32; 4]),
    /// Everything may have changed: upload rows `0..rows`.
    Everything { rows: u32 },
}

impl GlyphAtlas {
    /// Texels along each side: four mebibytes, room for every glyph of
    /// several screens of text at ordinary sizes.
    pub const DEFAULT_SIZE: u32 = 2048;

    /// Shelf heights are rounded up to this, so glyphs a pixel apart in
    /// height share a shelf.
    const SHELF_STEP: u32 = 4;

    /// An empty atlas `size` texels square. Its image is allocated on the
    /// first insert, so a frame that records no text holds none.
    pub fn new(size: u32) -> GlyphAtlas {
        GlyphAtlas {
            size: size.clamp(64, 8192),
            pixels: Vec::new(),
            slots: HashMap::new(),
            shelves: Vec::new(),
            generation: 0,
            base_version: 0,
            version: 0,
            dirty: None,
            full: false,
            overflows: 0,
        }
    }

    /// Texels along each side.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// The image, row-major, `size * size` bytes, or empty before the first
    /// insert.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// How many masks are held.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Bumped each time the atlas is emptied.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Bumped by every insert.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Times a mask did not fit. Rising steadily means the atlas is too
    /// small for the screen.
    pub fn overflows(&self) -> u64 {
        self.overflows
    }

    /// Rows of the image that hold anything.
    pub fn used_rows(&self) -> u32 {
        self.shelves
            .last()
            .map_or(0, |shelf| shelf.y + shelf.height)
    }

    /// Start a frame: forget last frame's dirty region, and empty the atlas
    /// if it overflowed.
    pub fn begin_frame(&mut self) {
        if self.full {
            self.clear();
        }
        self.base_version = self.version;
        self.dirty = None;
    }

    /// Empty the atlas and make it `size` texels square. Like
    /// [`clear`](Self::clear), this starts a new generation, so a renderer
    /// uploads the new image whole.
    pub fn resize(&mut self, size: u32) {
        self.size = size.clamp(64, 8192);
        self.pixels = Vec::new();
        self.clear();
    }

    /// Drop every mask. Slots handed out before are no longer valid.
    pub fn clear(&mut self) {
        self.slots.clear();
        self.shelves.clear();
        self.pixels.iter_mut().for_each(|texel| *texel = 0);
        self.generation += 1;
        self.version += 1;
        self.dirty = None;
        self.full = false;
    }

    /// What to upload, for a renderer whose texture was last brought up to
    /// date at `seen` (a generation and a version; `None` for never).
    ///
    /// A renderer that skipped a frame is not handed a region it cannot
    /// trust: anything other than "current" or "current as of this frame's
    /// start" is a full upload.
    pub fn pending(&self, seen: Option<(u64, u64)>) -> AtlasUpload {
        let everything = AtlasUpload::Everything {
            rows: self.used_rows(),
        };
        let Some((generation, version)) = seen else {
            return everything;
        };
        if generation != self.generation {
            return everything;
        }
        if version == self.version {
            return AtlasUpload::Nothing;
        }
        match self.dirty {
            Some(region) if version == self.base_version => AtlasUpload::Region(region),
            _ => everything,
        }
    }

    /// The slot filed under `key`, if any.
    pub fn get(&self, key: [u32; 4]) -> Option<AtlasSlot> {
        self.slots.get(&key).copied()
    }

    /// The slot for `key`, packing `coverage` (`width * height` bytes,
    /// row-major) on first sight. `None` when it does not fit; the caller
    /// then draws that text another way.
    pub fn get_or_insert(
        &mut self,
        key: [u32; 4],
        width: u32,
        height: u32,
        coverage: &[u8],
    ) -> Option<AtlasSlot> {
        if let Some(slot) = self.slots.get(&key) {
            return Some(*slot);
        }
        if width == 0 || height == 0 || coverage.len() < (width * height) as usize {
            return None;
        }
        let Some((x, y)) = self.allocate(width, height) else {
            self.full = true;
            self.overflows += 1;
            return None;
        };
        if self.pixels.is_empty() {
            self.pixels = vec![0; (self.size * self.size) as usize];
        }
        for row in 0..height {
            let from = (row * width) as usize;
            let to = ((y + row) * self.size + x) as usize;
            self.pixels[to..to + width as usize]
                .copy_from_slice(&coverage[from..from + width as usize]);
        }
        let slot = AtlasSlot {
            x: x as u16,
            y: y as u16,
            w: width as u16,
            h: height as u16,
        };
        self.slots.insert(key, slot);
        self.version += 1;
        let region = [x, y, x + width, y + height];
        self.dirty = Some(match self.dirty {
            None => region,
            Some(seen) => [
                seen[0].min(region[0]),
                seen[1].min(region[1]),
                seen[2].max(region[2]),
                seen[3].max(region[3]),
            ],
        });
        Some(slot)
    }

    /// Room for a mask: on the lowest shelf tall enough and not much taller,
    /// else on a new shelf.
    fn allocate(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if width > self.size || height > self.size {
            return None;
        }
        let tall = height.div_ceil(Self::SHELF_STEP) * Self::SHELF_STEP;
        let size = self.size;
        let fits = self
            .shelves
            .iter_mut()
            .find(|shelf| shelf.height == tall && shelf.used + width <= size);
        if let Some(shelf) = fits {
            let at = (shelf.used, shelf.y);
            shelf.used += width;
            return Some(at);
        }
        let y = self.used_rows();
        if y + tall > self.size {
            return None;
        }
        self.shelves.push(Shelf {
            y,
            height: tall,
            used: width,
        });
        Some((0, y))
    }
}

/// One glyph: where it goes on the frame and where its mask is in the atlas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphQuad {
    /// `[left, top, right, bottom]` in whole device pixels.
    pub rect: [f32; 4],
    /// `[u, v, run, 0]`: the mask's top-left texel, and the index of the
    /// quad's [`TextRun`]. [`EffectFrame::record_text`] fills in the run.
    ///
    /// [`EffectFrame::record_text`]: crate::frame::EffectFrame
    pub atlas: [f32; 4],
}

impl GlyphQuad {
    /// Bytes in the block.
    pub const SIZE: usize = Self::LAYOUT.len() * 16;

    /// The block's fields in order, with their shader types.
    pub const LAYOUT: [(&'static str, &'static str); 2] = [("rect", "vec4f"), ("atlas", "vec4f")];

    /// The quad for a mask in `slot` whose top-left pixel is `(x, y)`.
    pub fn new(x: i32, y: i32, slot: AtlasSlot) -> GlyphQuad {
        GlyphQuad {
            rect: [
                x as f32,
                y as f32,
                (x + i32::from(slot.w)) as f32,
                (y + i32::from(slot.h)) as f32,
            ],
            atlas: [f32::from(slot.x), f32::from(slot.y), 0.0, 0.0],
        }
    }

    /// The block as little-endian bytes, in [`GlyphQuad::LAYOUT`] order.
    pub fn to_bytes(&self) -> [u8; GlyphQuad::SIZE] {
        let mut bytes = [0_u8; GlyphQuad::SIZE];
        let floats = self.rect.iter().chain(&self.atlas);
        for (chunk, value) in bytes.chunks_exact_mut(4).zip(floats) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }
}

/// What a run of glyphs shares: where it may draw and how it is coloured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextRun {
    /// `[left, top, right, bottom]`: drawing is confined to this.
    /// [`EffectFrame::record_text`] sets it from the painter's clip.
    ///
    /// [`EffectFrame::record_text`]: crate::frame::EffectFrame
    pub clip: [f32; 4],
    /// `[left, top, right, bottom]` of the box the fill spans: the whole
    /// text, so a gradient runs across the line and not across each glyph.
    pub fill_rect: [f32; 4],
    /// The fill's colours, straight `[r, g, b, a]`, each 0 to 1.
    pub stops: [[f32; 4]; 4],
    /// `[mode, direction x, direction y, count]`, as an
    /// [`Instance`](crate::instance::Instance) has it.
    pub gradient: [f32; 4],
    /// `[opacity, curve row, 0, 0]`. The row indexes the frame's curves; a
    /// negative row means coverage is used as it is.
    pub params: [f32; 4],
}

impl TextRun {
    /// Bytes in the block.
    pub const SIZE: usize = Self::LAYOUT.len() * 16;

    /// The block's fields in order, with their shader types.
    pub const LAYOUT: [(&'static str, &'static str); 8] = [
        ("clip", "vec4f"),
        ("fill_rect", "vec4f"),
        ("stop0", "vec4f"),
        ("stop1", "vec4f"),
        ("stop2", "vec4f"),
        ("stop3", "vec4f"),
        ("gradient", "vec4f"),
        ("params", "vec4f"),
    ];

    /// A run filled with `fill` across `fill_rect`, at `opacity`.
    pub fn new(fill: &Fill, fill_rect: [f32; 4], opacity: f32) -> TextRun {
        let mode = match fill.mode {
            GradientMode::Solid => 0.0,
            GradientMode::Linear => 1.0,
            GradientMode::Radial => 2.0,
        };
        TextRun {
            clip: [0.0; 4],
            fill_rect,
            stops: fill.stops.map(Argb::to_f32),
            gradient: [
                mode,
                fill.direction[0],
                fill.direction[1],
                f32::from(fill.count.clamp(1, 4)),
            ],
            params: [opacity.clamp(0.0, 1.0), -1.0, 0.0, 0.0],
        }
    }

    fn fields(&self) -> [[f32; 4]; 8] {
        [
            self.clip,
            self.fill_rect,
            self.stops[0],
            self.stops[1],
            self.stops[2],
            self.stops[3],
            self.gradient,
            self.params,
        ]
    }

    /// The block as little-endian bytes, in [`TextRun::LAYOUT`] order.
    pub fn to_bytes(&self) -> [u8; TextRun::SIZE] {
        let mut bytes = [0_u8; TextRun::SIZE];
        let fields = self.fields();
        for (chunk, value) in bytes.chunks_exact_mut(4).zip(fields.iter().flatten()) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    /// The run's curve row, if it has one.
    pub fn curve_row(&self) -> Option<usize> {
        (self.params[1] >= 0.0).then_some(self.params[1] as usize)
    }

    /// The fill's straight colour at pixel centre `p`: evenly spaced stops
    /// along the direction (linear) or out from the centre (radial) of
    /// `fill_rect`, mixed channel by channel in encoded sRGB, as
    /// [`shade::fill`](crate::shade::fill) mixes a surface's.
    pub fn fill_at(&self, p: [f32; 2]) -> [f32; 4] {
        let mode = self.gradient[0];
        if mode < 0.5 {
            return self.stops[0];
        }
        let rect = self.fill_rect;
        let half = [(rect[2] - rect[0]) / 2.0, (rect[3] - rect[1]) / 2.0];
        let from_centre = [
            p[0] - (rect[0] + rect[2]) / 2.0,
            p[1] - (rect[1] + rect[3]) / 2.0,
        ];
        let t = if mode < 1.5 {
            let direction = [self.gradient[1], self.gradient[2]];
            let extent = 2.0 * (direction[0].abs() * half[0] + direction[1].abs() * half[1]);
            let along = from_centre[0] * direction[0] + from_centre[1] * direction[1];
            along / extent.max(1e-6) + 0.5
        } else {
            let x = from_centre[0] / half[0].max(1e-6);
            let y = from_centre[1] / half[1].max(1e-6);
            (x * x + y * y).sqrt()
        };
        let t = t.clamp(0.0, 1.0);
        let count = (self.gradient[3] as usize).clamp(1, 4);
        let last = (count - 1).max(1) as f32;
        let mut color = self.stops[0];
        for index in 1..count {
            let (from, to) = ((index - 1) as f32 / last, index as f32 / last);
            let local = ((t - from) / (to - from).max(1e-6)).clamp(0.0, 1.0);
            let next = self.stops[index];
            color = std::array::from_fn(|c| color[c] + (next[c] - color[c]) * local);
        }
        color
    }
}

/// What one covered pixel of a run is blended with: an `0xRRGGBB` colour and
/// an alpha, for a source-over blend onto premultiplied pixels.
///
/// `coverage` is the atlas texel, `curve` the run's coverage curve. The
/// colour is the fill at the pixel's centre, rounded to bytes; the alpha is
/// the corrected coverage times the fill's alpha times the run's opacity,
/// rounded once. This is the specification for GPU text.
pub fn pixel(run: &TextRun, curve: Option<&Curve>, pixel: [i32; 2], coverage: u8) -> (u32, u8) {
    let corrected = curve.map_or(coverage, |curve| curve[usize::from(coverage)]);
    let color = run.fill_at([pixel[0] as f32 + 0.5, pixel[1] as f32 + 0.5]);
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u32;
    let rgb = byte(color[0]) << 16 | byte(color[1]) << 8 | byte(color[2]);
    let alpha = f32::from(corrected) * color[3] * run.params[0].clamp(0.0, 1.0);
    (rgb, alpha.round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u32) -> [u32; 4] {
        [n, 0, 0, 0]
    }

    #[test]
    fn masks_are_packed_without_overlap_and_found_again() {
        let mut atlas = GlyphAtlas::new(64);
        let mut slots = Vec::new();
        for n in 0..20u32 {
            let (w, h) = (5 + n % 4, 7 + n % 3);
            let coverage = vec![(n + 1) as u8; (w * h) as usize];
            slots.push(atlas.get_or_insert(key(n), w, h, &coverage).expect("fits"));
        }
        assert_eq!(atlas.len(), 20);
        for (n, slot) in slots.iter().enumerate() {
            assert_eq!(atlas.get(key(n as u32)), Some(*slot));
            for row in 0..u32::from(slot.h) {
                for column in 0..u32::from(slot.w) {
                    let at = (u32::from(slot.y) + row) * 64 + u32::from(slot.x) + column;
                    assert_eq!(atlas.pixels()[at as usize], (n + 1) as u8, "mask {n}");
                }
            }
        }
        // Asking again packs nothing new.
        let version = atlas.version();
        atlas.get_or_insert(key(3), 6, 7, &[0; 42]);
        assert_eq!(atlas.version(), version);
    }

    #[test]
    fn an_atlas_that_overflows_is_emptied_at_the_next_frame_not_before() {
        let mut atlas = GlyphAtlas::new(64);
        let block = vec![255u8; 32 * 32];
        for n in 0..4 {
            assert!(atlas.get_or_insert(key(n), 32, 32, &block).is_some());
        }
        assert!(atlas.get_or_insert(key(9), 32, 32, &block).is_none());
        assert_eq!(atlas.overflows(), 1);
        // Slots recorded this frame still read their own texels.
        assert_eq!(atlas.len(), 4);
        let generation = atlas.generation();
        atlas.begin_frame();
        assert!(atlas.is_empty());
        assert_eq!(atlas.generation(), generation + 1);
        assert!(atlas.get_or_insert(key(9), 32, 32, &block).is_some());
    }

    #[test]
    fn a_renderer_uploads_only_what_it_has_not_seen() {
        let mut atlas = GlyphAtlas::new(64);
        assert_eq!(atlas.pending(None), AtlasUpload::Everything { rows: 0 });
        atlas.begin_frame();
        atlas.get_or_insert(key(1), 8, 8, &[1; 64]);
        let seen = (atlas.generation(), atlas.version());
        assert_eq!(atlas.pending(Some(seen)), AtlasUpload::Nothing);

        atlas.begin_frame();
        atlas.get_or_insert(key(2), 8, 8, &[2; 64]);
        assert_eq!(
            atlas.pending(Some(seen)),
            AtlasUpload::Region([8, 0, 16, 8])
        );
        // A renderer that missed that frame cannot trust the next region.
        atlas.begin_frame();
        atlas.get_or_insert(key(3), 8, 8, &[3; 64]);
        assert_eq!(
            atlas.pending(Some(seen)),
            AtlasUpload::Everything { rows: 8 }
        );
        atlas.clear();
        let current = (atlas.generation() - 1, atlas.version());
        assert!(matches!(
            atlas.pending(Some(current)),
            AtlasUpload::Everything { .. }
        ));
    }

    #[test]
    fn the_blocks_pack_in_layout_order() {
        let quad = GlyphQuad {
            rect: [1.0, 2.0, 3.0, 4.0],
            atlas: [5.0, 6.0, 7.0, 0.0],
        };
        let bytes = quad.to_bytes();
        assert_eq!(bytes.len(), 32);
        assert_eq!(f32::from_le_bytes(bytes[20..24].try_into().unwrap()), 6.0);

        let fill = Fill::linear([0.0, 1.0], &[Argb::rgb(0xFF0000), Argb::rgb(0x0000FF)]);
        let run = TextRun::new(&fill, [0.0, 0.0, 10.0, 10.0], 0.5);
        let bytes = run.to_bytes();
        assert_eq!(bytes.len(), TextRun::LAYOUT.len() * 16);
        let at = |k: usize| f32::from_le_bytes(bytes[k * 4..k * 4 + 4].try_into().unwrap());
        assert_eq!([at(8), at(9), at(10), at(11)], [1.0, 0.0, 0.0, 1.0]);
        assert_eq!([at(24), at(27)], [1.0, 2.0]);
        assert_eq!([at(28), at(29)], [0.5, -1.0]);
    }

    #[test]
    fn a_pixel_is_the_fill_through_corrected_coverage() {
        let fill = Fill::linear([0.0, 1.0], &[Argb::rgb(0xFF0000), Argb::rgb(0x0000FF)]);
        let run = TextRun::new(&fill, [0.0, 0.0, 10.0, 10.0], 0.5);
        // Halfway down: half red, half blue.
        let (rgb, alpha) = pixel(&run, None, [3, 4], 200);
        assert_eq!(rgb & 0x00ff00, 0);
        assert!((rgb >> 16).abs_diff(rgb & 0xff) <= 26, "{rgb:#x}");
        assert_eq!(alpha, 100);
        let mut curve = [0u8; 256];
        curve[200] = 240;
        assert_eq!(pixel(&run, Some(&curve), [3, 4], 200).1, 120);
        let solid = TextRun::new(&Fill::solid(Argb(0x80FF_FFFF)), [0.0; 4], 1.0);
        assert_eq!(pixel(&solid, None, [0, 0], 255), (0xFF_FFFF, 128));
    }
}
