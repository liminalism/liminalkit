//! One frame's effects, recorded for a renderer other than the CPU kernels.
//!
//! On the software path an effect is painted into the frame the moment it
//! is asked for, so drawing order is simply the order of the calls. A GPU
//! draws effects itself and gets the rest of the frame — text, images,
//! everything `Painter` drew — as a texture, and one texture cannot be both
//! under one surface and over another.
//!
//! An [`EffectFrame`] keeps the order. Recording an instance first *lifts*
//! whatever has already been painted where the instance will go: those
//! pixels are copied out as a [tile](Op::Tile) and erased from the frame.
//! The renderer then draws the operations in order — tiles and instances —
//! and the frame itself, which by then holds only what was painted after
//! the last instance over each pixel, on top. The result is what painting
//! in order would have given.
//!
//! In the usual case nothing is lifted: a surface is asked for before its
//! label is drawn, onto ground that is still clear.
//!
//! Text can be recorded too ([`EffectFrame::record_text`]): its glyphs' masks
//! go into the frame's [`GlyphAtlas`] and a [text operation](Op::Text) says
//! where they are drawn, so a GPU draws the glyphs itself instead of being
//! handed their pixels. Text that is simply painted stays in the frame like
//! any other content.
//!
//! The frame being recorded into must be premultiplied
//! (`Painter::new_premultiplied`) and start clear, since "nothing painted
//! here yet" is a transparent pixel.

use crate::glyph::{Curve, GlyphAtlas, GlyphQuad, TextRun};
use crate::instance::Instance;

/// One thing to draw, in order.
// Nearly every operation is an instance, and they live in one `Vec`: boxing
// the large variant would allocate once per instance, every frame.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// An instance, drawn inside `clip` (`[left, top, right, bottom]`, in
    /// device pixels).
    Instance {
        /// What to draw.
        instance: Instance,
        /// Where drawing is confined to.
        clip: [i32; 4],
    },
    /// Pixels lifted from the frame: a `rect` (`[left, top, right,
    /// bottom]`) of premultiplied `0xAARRGGBB`, row-major, starting at
    /// `offset` in [`EffectFrame::pixels`].
    Tile {
        /// Where the pixels came from, and go back to.
        rect: [i32; 4],
        /// Where they start in the frame's pixel store.
        offset: usize,
    },
    /// Glyphs: `count` of [`EffectFrame::quads`] from `first`, all of run
    /// `run` in [`EffectFrame::runs`].
    Text {
        /// The run the glyphs belong to.
        run: u32,
        /// The first quad.
        first: u32,
        /// How many quads.
        count: u32,
    },
}

/// The effects of one frame, in drawing order, with the pixels they lifted.
/// Reuse one between frames: [`EffectFrame::clear`] keeps its allocations.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EffectFrame {
    /// What to draw, in order. The frame's own pixels go on top of all of it.
    pub ops: Vec<Op>,
    /// The pixels of every [`Op::Tile`].
    pub pixels: Vec<u32>,
    /// The runs of every [`Op::Text`].
    pub runs: Vec<TextRun>,
    /// The glyphs of every [`Op::Text`], in drawing order.
    pub quads: Vec<GlyphQuad>,
    /// The coverage curves the runs name, each stored once.
    pub curves: Vec<Curve>,
    /// The glyph masks the quads point into. Unlike everything else here it
    /// outlives the frame: [`EffectFrame::clear`] keeps its masks.
    pub atlas: GlyphAtlas,
}

impl EffectFrame {
    /// An empty frame.
    pub fn new() -> EffectFrame {
        EffectFrame::default()
    }

    /// Forget the last frame.
    pub fn clear(&mut self) {
        self.ops.clear();
        self.pixels.clear();
        self.runs.clear();
        self.quads.clear();
        self.curves.clear();
        self.atlas.begin_frame();
    }

    /// The quads of a text operation, or an empty slice for any other.
    pub fn text(&self, op: &Op) -> &[GlyphQuad] {
        let Op::Text { first, count, .. } = *op else {
            return &[];
        };
        self.quads
            .get(first as usize..(first + count) as usize)
            .unwrap_or(&[])
    }

    /// Whether nothing was recorded.
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// The pixels of a tile, row-major, or an empty slice for any other
    /// operation.
    pub fn tile(&self, op: &Op) -> &[u32] {
        let Op::Tile { rect, offset } = *op else {
            return &[];
        };
        let count = ((rect[2] - rect[0]).max(0) * (rect[3] - rect[1]).max(0)) as usize;
        self.pixels.get(offset..offset + count).unwrap_or(&[])
    }
}

#[cfg(feature = "raster")]
mod raster {
    use liminalkit_raster::{Painter, Rect, WindowBuffer};

    use super::{EffectFrame, Op};
    use crate::glyph::{self, Curve, GlyphQuad, TextRun};
    use crate::instance::{Instance, Kind};
    use crate::paint::EffectPainter;

    impl EffectFrame {
        /// Record `instance` in place of painting it, lifting whatever
        /// `painter` has already drawn where it will go.
        ///
        /// Returns `false`, having recorded nothing, when the painter's
        /// buffer is not premultiplied: there is then no way to tell
        /// painted pixels from clear ones, and the caller paints the
        /// instance instead.
        pub fn record(&mut self, painter: &mut Painter, instance: &Instance) -> bool {
            if !painter.is_premultiplied() {
                return false;
            }
            if instance.is_empty() {
                return true;
            }
            let clip = painter.clip();
            let bounds = instance.pixel_bounds();
            let area = Rect::new(
                bounds[0],
                bounds[1],
                bounds[2] - bounds[0],
                bounds[3] - bounds[1],
            )
            .intersect(clip);
            if area.is_empty() {
                return true;
            }
            // A backdrop blurs a copy of what is behind it that reaches a
            // little past its own bounds (a pixel, more when it refracts).
            // What is painted in that margin has to be on the frame when the
            // copy is taken, or the blur sees clear ground at its edge where
            // painting in order sees the page.
            let behind = match instance.kind() {
                Kind::Backdrop => {
                    let margin = instance.backdrop_margin();
                    Rect::new(
                        area.x - margin,
                        area.y - margin,
                        area.w + 2 * margin,
                        area.h + 2 * margin,
                    )
                    .intersect(painter.bounds())
                }
                Kind::Surface | Kind::Shadow => area,
            };
            self.lift(painter, behind);
            self.ops.push(Op::Instance {
                instance: *instance,
                clip: [clip.x, clip.y, clip.right(), clip.bottom()],
            });
            true
        }

        /// The row of `curve` in [`EffectFrame::curves`], adding it if it is new.
        /// A frame draws with a handful of curves, so the search is short.
        fn curve_row(&mut self, curve: &Curve) -> usize {
            if let Some(row) = self.curves.iter().position(|seen| seen == curve) {
                return row;
            }
            self.curves.push(*curve);
            self.curves.len() - 1
        }

        /// Record glyphs in place of painting them.
        ///
        /// `quads` point into this frame's [atlas](EffectFrame::atlas), where
        /// the caller has already put their masks; `run` says how they are
        /// filled, and `curve` how their coverage is corrected (`None` for
        /// not at all). The run's clip is taken from the painter.
        ///
        /// As with [`record`](Self::record), whatever is already painted
        /// under the glyphs is lifted first, so text drawn over painted
        /// ground stays over it. Returns `false`, having recorded nothing,
        /// when the painter's buffer is not premultiplied; the caller then
        /// paints the text.
        pub fn record_text(
            &mut self,
            painter: &mut Painter,
            run: &TextRun,
            curve: Option<&Curve>,
            quads: &[GlyphQuad],
        ) -> bool {
            if !painter.is_premultiplied() {
                return false;
            }
            let Some(first) = quads.first() else {
                return true;
            };
            let bounds = quads.iter().fold(first.rect, |seen, quad| {
                [
                    seen[0].min(quad.rect[0]),
                    seen[1].min(quad.rect[1]),
                    seen[2].max(quad.rect[2]),
                    seen[3].max(quad.rect[3]),
                ]
            });
            let clip = painter.clip();
            let area = Rect::new(
                bounds[0] as i32,
                bounds[1] as i32,
                (bounds[2] - bounds[0]) as i32,
                (bounds[3] - bounds[1]) as i32,
            )
            .intersect(clip);
            if area.is_empty() {
                return true;
            }
            self.lift(painter, area);

            let mut run = *run;
            run.clip = [clip.x, clip.y, clip.right(), clip.bottom()].map(|edge| edge as f32);
            run.params[1] = match curve {
                Some(curve) => self.curve_row(curve) as f32,
                None => -1.0,
            };
            let index = self.runs.len() as u32;
            self.runs.push(run);
            let start = self.quads.len() as u32;
            self.quads.extend(quads.iter().map(|quad| GlyphQuad {
                atlas: [quad.atlas[0], quad.atlas[1], index as f32, 0.0],
                ..*quad
            }));
            self.ops.push(Op::Text {
                run: index,
                first: start,
                count: quads.len() as u32,
            });
            true
        }

        /// Draw one recorded text operation: every covered pixel of every
        /// quad, through [`glyph::pixel`].
        fn composite_text(&self, op: &Op, painter: &mut Painter) {
            let Op::Text { run, .. } = *op else {
                return;
            };
            let Some(run) = self.runs.get(run as usize) else {
                return;
            };
            let curve = run.curve_row().and_then(|row| self.curves.get(row));
            let size = self.atlas.size() as usize;
            let texels = self.atlas.pixels();
            let clip = run.clip.map(|edge| edge as i32);
            painter.push_clip(Rect::new(
                clip[0],
                clip[1],
                clip[2] - clip[0],
                clip[3] - clip[1],
            ));
            for quad in self.text(op) {
                let (left, top) = (quad.rect[0] as i32, quad.rect[1] as i32);
                let width = (quad.rect[2] - quad.rect[0]) as usize;
                let height = (quad.rect[3] - quad.rect[1]) as usize;
                let (u, v) = (quad.atlas[0] as usize, quad.atlas[1] as usize);
                for row in 0..height {
                    let start = (v + row) * size + u;
                    let Some(coverage) = texels.get(start..start + width) else {
                        continue;
                    };
                    let y = top + row as i32;
                    for (column, &coverage) in coverage.iter().enumerate() {
                        if coverage == 0 {
                            continue;
                        }
                        let x = left + column as i32;
                        let (rgb, alpha) = glyph::pixel(run, curve, [x, y], coverage);
                        painter.blend(x, y, rgb, alpha);
                    }
                }
            }
            painter.pop_clip();
        }

        /// Move what is painted in `area` out of the frame and into a tile.
        /// Nothing painted there, nothing recorded.
        fn lift(&mut self, painter: &mut Painter, area: Rect) {
            let (width, height) = (area.w as usize, area.h as usize);
            let offset = self.pixels.len();
            self.pixels.resize(offset + width * height, 0);
            let mut painted = false;
            for (row, out) in self.pixels[offset..].chunks_exact_mut(width).enumerate() {
                painter.read_row(area.x, area.y + row as i32, out);
                painted |= out.iter().any(|pixel| *pixel != 0);
            }
            if !painted {
                self.pixels.truncate(offset);
                return;
            }
            painter.erase_rect(area);
            self.ops.push(Op::Tile {
                rect: [area.x, area.y, area.right(), area.bottom()],
                offset,
            });
        }

        /// Draw the recorded frame on the CPU: every operation in order,
        /// then `content` (the frame that was recorded from) on top. This is
        /// what a GPU renderer of an `EffectFrame` is held to, and what a
        /// host falls back to when it has no GPU after all.
        pub fn composite(
            &self,
            content: &WindowBuffer,
            painter: &mut Painter,
            effects: &mut EffectPainter,
        ) {
            for op in &self.ops {
                match *op {
                    Op::Instance { instance, clip } => {
                        painter.push_clip(Rect::new(
                            clip[0],
                            clip[1],
                            clip[2] - clip[0],
                            clip[3] - clip[1],
                        ));
                        effects.paint(painter, &instance);
                        painter.pop_clip();
                    }
                    Op::Tile { rect, .. } => {
                        let width = (rect[2] - rect[0]).max(1) as usize;
                        for (row, pixels) in self.tile(op).chunks_exact(width).enumerate() {
                            painter.over_row(rect[0], rect[1] + row as i32, pixels);
                        }
                    }
                    Op::Text { .. } => self.composite_text(op, painter),
                }
            }
            let width = content.width.max(1) as usize;
            for (row, pixels) in content.pixels.chunks_exact(width).enumerate() {
                painter.over_row(0, row as i32, pixels);
            }
        }
    }
}

#[cfg(all(test, feature = "raster"))]
mod tests {
    use super::*;
    use crate::geom::{Argb, RectF};
    use crate::material::SurfaceMaterial;
    use crate::paint::EffectPainter;
    use liminalkit_raster::{Painter, Rect, WindowBuffer};

    const W: u32 = 160;
    const H: u32 = 110;

    /// A small screen: a page with a card on it, text on the card, a
    /// translucent panel over both, and text on the panel. `surface` draws
    /// each material; everything else goes straight to the painter.
    fn screen(
        painter: &mut Painter,
        mut surface: impl FnMut(&mut Painter, Rect, &SurfaceMaterial),
    ) {
        painter.fill_rect(Rect::new(0, 0, W as i32, H as i32), 0xE6E8EC);
        let card = SurfaceMaterial::new(Argb::WHITE)
            .rounded(8.0)
            .elevation(2.0);
        surface(painter, Rect::new(16, 14, 100, 60), &card);
        painter.fill_rect(Rect::new(26, 26, 60, 6), 0x203040);
        painter.fill_rect(Rect::new(26, 40, 40, 6), 0x8090A0);
        let panel = SurfaceMaterial::new(Argb::rgb(0x2F6FDE).with_alpha(170))
            .rounded(10.0)
            .elevation(3.0);
        surface(painter, Rect::new(70, 44, 76, 52), &panel);
        painter.fill_rect(Rect::new(82, 58, 40, 6), 0xFFFFFF);
    }

    fn instances(rect: Rect, material: &SurfaceMaterial) -> crate::material::Instances {
        let rect = RectF::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32);
        material.instances(rect, 1.0)
    }

    #[test]
    fn a_recorded_frame_composites_to_what_painting_in_order_gives() {
        // Painted directly, in order.
        let mut direct = WindowBuffer::new(W, H);
        let mut effects = EffectPainter::new();
        screen(
            &mut Painter::new_premultiplied(&mut direct),
            |painter, rect, material| {
                for instance in instances(rect, material).as_slice() {
                    effects.paint(painter, instance);
                }
            },
        );

        // Recorded, then composited.
        let mut content = WindowBuffer::new(W, H);
        let mut frame = EffectFrame::new();
        screen(
            &mut Painter::new_premultiplied(&mut content),
            |painter, rect, material| {
                for instance in instances(rect, material).as_slice() {
                    assert!(frame.record(painter, instance));
                }
            },
        );
        let mut composed = WindowBuffer::new(W, H);
        frame.composite(
            &content,
            &mut Painter::new_premultiplied(&mut composed),
            &mut effects,
        );

        // The same picture, to within the rounding of one extra blend.
        for (index, (got, want)) in composed.pixels.iter().zip(&direct.pixels).enumerate() {
            for shift in [24, 16, 8, 0] {
                let (got, want) = ((got >> shift) & 0xff, (want >> shift) & 0xff);
                assert!(
                    got.abs_diff(want) <= 1,
                    "pixel {index}: {got:#x} against {want:#x}"
                );
            }
        }
        let tiles = frame
            .ops
            .iter()
            .filter(|op| matches!(op, Op::Tile { .. }))
            .count();
        assert!(
            tiles >= 2,
            "the page and the card's text were lifted: {tiles}"
        );
    }

    #[test]
    fn a_recorded_backdrop_blurs_what_is_painted_just_outside_it() {
        // Bars painted across the frame, and a glass panel over the middle
        // of them: its blur reads a pixel past its own edge, where the bars
        // carry on.
        let glass = SurfaceMaterial::new(Argb::WHITE.with_alpha(60))
            .rounded(6.0)
            .backdrop_blur(10.0);
        let at = Rect::new(40, 30, 80, 40);
        let ground = |painter: &mut Painter| {
            for bar in 0..(W as i32 / 16) {
                painter.fill_rect(Rect::new(bar * 16, 0, 9, H as i32), 0x2040C0);
            }
            painter.fill_rect(Rect::new(0, 60, W as i32, 12), 0xD04020);
        };
        let mut direct = WindowBuffer::new(W, H);
        let mut effects = EffectPainter::new();
        {
            let mut painter = Painter::new_premultiplied(&mut direct);
            ground(&mut painter);
            for instance in instances(at, &glass).as_slice() {
                effects.paint(&mut painter, instance);
            }
        }
        let mut content = WindowBuffer::new(W, H);
        let mut frame = EffectFrame::new();
        {
            let mut painter = Painter::new_premultiplied(&mut content);
            ground(&mut painter);
            for instance in instances(at, &glass).as_slice() {
                assert!(frame.record(&mut painter, instance));
            }
        }
        let mut composed = WindowBuffer::new(W, H);
        frame.composite(
            &content,
            &mut Painter::new_premultiplied(&mut composed),
            &mut effects,
        );
        let mut worst = 0;
        for (got, want) in composed.pixels.iter().zip(&direct.pixels) {
            for shift in [24, 16, 8, 0] {
                worst = worst.max(((got >> shift) & 0xff).abs_diff((want >> shift) & 0xff));
            }
        }
        assert!(worst <= 2, "recorded and painted differ by {worst}");
    }

    #[test]
    fn nothing_is_lifted_from_clear_ground() {
        let mut content = WindowBuffer::new(W, H);
        let mut painter = Painter::new_premultiplied(&mut content);
        let mut frame = EffectFrame::new();
        let button = SurfaceMaterial::new(Argb::WHITE).rounded(6.0).raised(1.0);
        for instance in instances(Rect::new(20, 20, 80, 30), &button).as_slice() {
            frame.record(&mut painter, instance);
        }
        painter.fill_rect(Rect::new(30, 30, 40, 6), 0x000000);
        assert_eq!(frame.ops.len(), 2, "a shadow and a surface, no tile");
        assert!(frame.pixels.is_empty());
        assert_eq!(
            content.pixels[(32 * W + 40) as usize],
            0xFF00_0000,
            "the label stays"
        );
    }

    #[test]
    fn recording_respects_the_clip_and_refuses_an_xrgb_frame() {
        let mut content = WindowBuffer::new(W, H);
        let mut painter = Painter::new_premultiplied(&mut content);
        let mut frame = EffectFrame::new();
        let surface = Instance::surface(RectF::new(10.0, 10.0, 50.0, 30.0), 4.0, [1.0; 4]);
        painter.push_clip(Rect::new(100, 0, 60, 110));
        assert!(frame.record(&mut painter, &surface));
        painter.pop_clip();
        assert!(frame.is_empty(), "wholly outside the clip");
        painter.push_clip(Rect::new(0, 0, 30, 110));
        frame.record(&mut painter, &surface);
        painter.pop_clip();
        assert_eq!(
            frame.ops,
            [Op::Instance {
                instance: surface,
                clip: [0, 0, 30, 110]
            }]
        );

        let mut opaque = WindowBuffer::new(W, H);
        let mut frame = EffectFrame::new();
        assert!(!frame.record(&mut Painter::new(&mut opaque), &surface));
        assert!(frame.is_empty());
    }

    /// A blocky "glyph": a filled disc of coverage with a soft edge.
    fn disc(size: u32) -> Vec<u8> {
        let centre = (size as f32 - 1.0) / 2.0;
        (0..size * size)
            .map(|index| {
                let (x, y) = ((index % size) as f32, (index / size) as f32);
                let distance = ((x - centre).powi(2) + (y - centre).powi(2)).sqrt();
                ((centre - distance + 0.5).clamp(0.0, 1.0) * 255.0) as u8
            })
            .collect()
    }

    /// Three discs in a row from `x`, as quads into `frame`'s atlas.
    fn glyphs(frame: &mut EffectFrame, x: i32, y: i32) -> Vec<crate::glyph::GlyphQuad> {
        let slot = frame
            .atlas
            .get_or_insert([12, 0, 0, 0], 12, 12, &disc(12))
            .expect("fits");
        (0..3)
            .map(|index| crate::glyph::GlyphQuad::new(x + index * 14, y, slot))
            .collect()
    }

    /// The same three discs painted straight through the specification.
    fn paint_glyphs(
        painter: &mut Painter,
        run: &crate::glyph::TextRun,
        curve: Option<&crate::glyph::Curve>,
        x: i32,
        y: i32,
    ) {
        let mask = disc(12);
        for index in 0..3 {
            for (texel, &coverage) in mask.iter().enumerate() {
                if coverage == 0 {
                    continue;
                }
                let px = x + index * 14 + (texel % 12) as i32;
                let py = y + (texel / 12) as i32;
                let (rgb, alpha) = crate::glyph::pixel(run, curve, [px, py], coverage);
                painter.blend(px, py, rgb, alpha);
            }
        }
    }

    #[test]
    fn recorded_text_composites_to_what_painting_in_order_gives() {
        use crate::glyph::TextRun;
        use crate::material::Fill;

        let card = SurfaceMaterial::new(Argb::WHITE).rounded(8.0);
        let glass = SurfaceMaterial::new(Argb::rgb(0x2F6FDE).with_alpha(150)).rounded(6.0);
        let fill = Fill::linear([0.0, 1.0], &[Argb::rgb(0xD0102A), Argb::rgb(0x1030C0)]);
        let gradient = TextRun::new(&fill, [24.0, 22.0, 66.0, 34.0], 0.9);
        let solid = TextRun::new(&Fill::solid(Argb::rgb(0x101820)), [0.0; 4], 1.0);
        let mut curve = [0u8; 256];
        for (index, value) in curve.iter_mut().enumerate() {
            *value = ((index * index) / 255) as u8;
        }
        let card_at = Rect::new(16, 14, 100, 60);
        let glass_at = Rect::new(50, 26, 60, 40);

        // Painted directly, in order: ground, text on the ground, a card,
        // text on the card, glass over part of that text.
        let mut direct = WindowBuffer::new(W, H);
        let mut effects = EffectPainter::new();
        {
            let mut painter = Painter::new_premultiplied(&mut direct);
            painter.fill_rect(Rect::new(0, 0, W as i32, H as i32), 0xE6E8EC);
            paint_glyphs(&mut painter, &solid, None, 100, 90);
            for instance in instances(card_at, &card).as_slice() {
                effects.paint(&mut painter, instance);
            }
            paint_glyphs(&mut painter, &gradient, Some(&curve), 24, 22);
            for instance in instances(glass_at, &glass).as_slice() {
                effects.paint(&mut painter, instance);
            }
        }

        // Recorded, then composited.
        let mut content = WindowBuffer::new(W, H);
        let mut frame = EffectFrame::new();
        {
            let mut painter = Painter::new_premultiplied(&mut content);
            painter.fill_rect(Rect::new(0, 0, W as i32, H as i32), 0xE6E8EC);
            let quads = glyphs(&mut frame, 100, 90);
            assert!(frame.record_text(&mut painter, &solid, None, &quads));
            for instance in instances(card_at, &card).as_slice() {
                assert!(frame.record(&mut painter, instance));
            }
            let quads = glyphs(&mut frame, 24, 22);
            assert!(frame.record_text(&mut painter, &gradient, Some(&curve), &quads));
            for instance in instances(glass_at, &glass).as_slice() {
                assert!(frame.record(&mut painter, instance));
            }
        }
        let mut composed = WindowBuffer::new(W, H);
        frame.composite(
            &content,
            &mut Painter::new_premultiplied(&mut composed),
            &mut effects,
        );

        for (index, (got, want)) in composed.pixels.iter().zip(&direct.pixels).enumerate() {
            for shift in [24, 16, 8, 0] {
                let (got, want) = ((got >> shift) & 0xff, (want >> shift) & 0xff);
                assert!(
                    got.abs_diff(want) <= 1,
                    "pixel {index}: {got:#x} against {want:#x}"
                );
            }
        }
        let texts = frame
            .ops
            .iter()
            .filter(|op| matches!(op, Op::Text { .. }))
            .count();
        assert_eq!(texts, 2);
        assert_eq!(frame.curves.len(), 1, "one curve, stored once");
        assert_eq!(frame.quads[3].atlas[2], 1.0, "the second run's quads");
    }

    #[test]
    fn recorded_text_keeps_the_clip_and_its_masks_outlive_the_frame() {
        use crate::glyph::TextRun;
        use crate::material::Fill;

        let run = TextRun::new(&Fill::solid(Argb::BLACK), [0.0; 4], 1.0);
        let mut content = WindowBuffer::new(W, H);
        let mut painter = Painter::new_premultiplied(&mut content);
        let mut frame = EffectFrame::new();
        let quads = glyphs(&mut frame, 10, 10);
        painter.push_clip(Rect::new(0, 0, 30, 110));
        assert!(frame.record_text(&mut painter, &run, None, &quads));
        painter.pop_clip();
        assert_eq!(frame.runs[0].clip, [0.0, 0.0, 30.0, 110.0]);
        assert_eq!(frame.runs[0].curve_row(), None);
        painter.push_clip(Rect::new(100, 0, 60, 110));
        assert!(frame.record_text(&mut painter, &run, None, &quads));
        painter.pop_clip();
        assert_eq!(frame.runs.len(), 1, "wholly outside the clip");

        let mut opaque = WindowBuffer::new(W, H);
        assert!(!frame.record_text(&mut Painter::new(&mut opaque), &run, None, &quads));

        let version = frame.atlas.version();
        frame.clear();
        assert!(frame.is_empty() && frame.runs.is_empty() && frame.quads.is_empty());
        assert_eq!(frame.atlas.len(), 1);
        assert_eq!(frame.atlas.version(), version);
    }

    #[test]
    fn clearing_forgets_the_frame_and_a_tile_reads_its_own_pixels() {
        let mut frame = EffectFrame {
            ops: vec![Op::Tile {
                rect: [0, 0, 2, 2],
                offset: 1,
            }],
            pixels: vec![9, 1, 2, 3, 4],
            ..EffectFrame::default()
        };
        assert_eq!(frame.tile(&frame.ops[0]), [1, 2, 3, 4]);
        frame.clear();
        assert!(frame.is_empty() && frame.pixels.is_empty());
    }
}
