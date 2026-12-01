//! How set text is coloured.
//!
//! A glyph's coverage is a mask, and a paint is what shows through it. The
//! four descriptions stay apart on purpose:
//!
//! * [`TextStyle`](crate::TextStyle) says which font and how it is set;
//! * [`TextRendering`](crate::TextRendering) says how outlines become
//!   coverage;
//! * [`TextLayout`](super::TextLayout) says where the glyphs are;
//! * [`TextPaint`] says what colour the coverage is given.
//!
//! So changing a paint reshapes nothing and rasterizes nothing.
//!
//! Colours are straight `0xAARRGGBB`, sRGB-encoded. The fill has the same
//! shape as the effects crate's surface fill (up to four evenly spaced
//! stops, linear or radial) so one converts to the other field by field;
//! this crate does not depend on that one.

use super::glyphs::MaskVariant;

/// How a fill's colours are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FillMode {
    #[default]
    Solid,
    Linear,
    Radial,
}

/// What shows through the glyphs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextFill {
    /// Straight `0xAARRGGBB` colours, in order. Only the first `count` count.
    pub stops: [u32; 4],
    /// How many of `stops` are used, 1 to 4.
    pub count: u8,
    pub mode: FillMode,
    /// Where a linear gradient runs to; `[0.0, 1.0]` is top to bottom. Need
    /// not be unit length.
    pub direction: [f32; 2],
}

impl TextFill {
    /// One opaque `0xRRGGBB` colour.
    pub const fn solid(rgb: u32) -> TextFill {
        TextFill::solid_argb(0xff00_0000 | rgb)
    }

    /// One `0xAARRGGBB` colour.
    pub const fn solid_argb(argb: u32) -> TextFill {
        TextFill {
            stops: [argb; 4],
            count: 1,
            mode: FillMode::Solid,
            direction: [0.0, 1.0],
        }
    }

    /// Two to four `0xAARRGGBB` colours, evenly spaced, running toward
    /// `direction` across the text's box.
    pub fn linear(direction: [f32; 2], stops: &[u32]) -> TextFill {
        TextFill::gradient(FillMode::Linear, direction, stops)
    }

    /// Two to four `0xAARRGGBB` colours from the centre of the text's box
    /// outwards.
    pub fn radial(stops: &[u32]) -> TextFill {
        TextFill::gradient(FillMode::Radial, [0.0, 1.0], stops)
    }

    fn gradient(mode: FillMode, direction: [f32; 2], stops: &[u32]) -> TextFill {
        let count = stops.len().clamp(1, 4);
        let last = stops.get(count - 1).copied().unwrap_or(0xffff_ffff);
        TextFill {
            stops: std::array::from_fn(|index| stops.get(index).copied().unwrap_or(last)),
            count: count as u8,
            mode,
            direction,
        }
    }

    /// Whether every pixel gets the same opaque colour, so the row blender
    /// can be used.
    pub fn is_opaque_solid(&self) -> bool {
        self.mode == FillMode::Solid && self.stops[0] >> 24 == 0xff
    }

    /// The fill's average colour as `0xRRGGBB`: what its lightness is taken
    /// from when a coverage curve is chosen for the whole run.
    pub fn mean_rgb(&self) -> u32 {
        let count = usize::from(self.count.clamp(1, 4));
        if self.mode == FillMode::Solid {
            return self.stops[0] & 0x00ff_ffff;
        }
        let mut sum = [0u32; 3];
        for stop in &self.stops[..count] {
            for (channel, total) in sum.iter_mut().enumerate() {
                *total += (stop >> (16 - 8 * channel)) & 0xff;
            }
        }
        let mean = sum.map(|total| (total + count as u32 / 2) / count as u32);
        mean[0] << 16 | mean[1] << 8 | mean[2]
    }

    /// The straight colour at pixel centre `p`, for a fill spanning `rect`
    /// (`[left, top, right, bottom]`): `[r, g, b, a]`, each 0 to 1.
    ///
    /// The same arithmetic as the effects crate's surface fill, so text and
    /// the surface under it can share a gradient.
    pub fn at(&self, p: [f32; 2], rect: [f32; 4]) -> [f32; 4] {
        if self.mode == FillMode::Solid {
            return unpack(self.stops[0]);
        }
        let half = [(rect[2] - rect[0]) / 2.0, (rect[3] - rect[1]) / 2.0];
        let from_centre = [
            p[0] - (rect[0] + rect[2]) / 2.0,
            p[1] - (rect[1] + rect[3]) / 2.0,
        ];
        let t = if self.mode == FillMode::Linear {
            let direction = self.direction;
            let extent = 2.0 * (direction[0].abs() * half[0] + direction[1].abs() * half[1]);
            let along = from_centre[0] * direction[0] + from_centre[1] * direction[1];
            along / extent.max(1e-6) + 0.5
        } else {
            let x = from_centre[0] / half[0].max(1e-6);
            let y = from_centre[1] / half[1].max(1e-6);
            (x * x + y * y).sqrt()
        };
        self.along(t.clamp(0.0, 1.0))
    }

    /// The colour `t` of the way along the stops.
    fn along(&self, t: f32) -> [f32; 4] {
        let count = usize::from(self.count.clamp(1, 4));
        let mut color = unpack(self.stops[0]);
        let last = (count - 1).max(1) as f32;
        for index in 1..count {
            let (from, to) = ((index - 1) as f32 / last, index as f32 / last);
            let local = ((t - from) / (to - from).max(1e-6)).clamp(0.0, 1.0);
            let next = unpack(self.stops[index]);
            color = std::array::from_fn(|c| color[c] + (next[c] - color[c]) * local);
        }
        color
    }
}

/// `0xAARRGGBB` as straight `[r, g, b, a]`, each 0 to 1.
fn unpack(argb: u32) -> [f32; 4] {
    [16, 8, 0, 24].map(|shift| ((argb >> shift) & 0xff) as f32 / 255.0)
}

/// A soft copy of the text drawn underneath it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextShadow {
    /// Straight `0xAARRGGBB`.
    pub color: u32,
    /// Where the shadow falls, in pixels.
    pub offset: [f32; 2],
    /// Blur radius in pixels; 0 is a hard copy.
    pub blur: f32,
}

impl TextShadow {
    /// A short, soft, dark shadow straight down: enough to lift a label off
    /// a busy ground.
    pub const CONTACT: TextShadow = TextShadow {
        color: 0x8000_0000,
        offset: [0.0, 1.0],
        blur: 1.5,
    };
}

/// A line drawn around the glyphs, underneath the fill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextOutline {
    /// Straight `0xAARRGGBB`.
    pub color: u32,
    /// How far the line reaches beyond the glyph's edge, in pixels.
    pub width: f32,
}

/// How a layout is coloured when it is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextPaint {
    pub fill: TextFill,
    /// 0 to 1, over the fill, shadow and outline alike.
    pub opacity: f32,
    pub shadow: Option<TextShadow>,
    pub outline: Option<TextOutline>,
}

impl TextPaint {
    /// One opaque `0xRRGGBB` colour and nothing else: what a label is.
    pub const fn solid(rgb: u32) -> TextPaint {
        TextPaint {
            fill: TextFill::solid(rgb),
            opacity: 1.0,
            shadow: None,
            outline: None,
        }
    }

    pub const fn filled(fill: TextFill) -> TextPaint {
        TextPaint {
            fill,
            opacity: 1.0,
            shadow: None,
            outline: None,
        }
    }

    pub const fn with_opacity(self, opacity: f32) -> TextPaint {
        TextPaint { opacity, ..self }
    }

    pub const fn with_shadow(self, shadow: TextShadow) -> TextPaint {
        TextPaint {
            shadow: Some(shadow),
            ..self
        }
    }

    pub const fn with_outline(self, outline: TextOutline) -> TextPaint {
        TextPaint {
            outline: Some(outline),
            ..self
        }
    }
}

/// One layer of a paint, bottom first: the shadow, the outline, the fill.
/// Each is a solid or graded colour through one form of the glyphs' masks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaintPass {
    pub fill: TextFill,
    pub opacity: f32,
    /// Which form of each glyph's mask the layer is drawn through.
    pub variant: MaskVariant,
    /// How far the layer is moved from the text, in pixels.
    pub offset: [f32; 2],
}

impl TextPaint {
    /// The paint's layers in drawing order. Every renderer of text draws
    /// these and nothing else, which is what keeps them alike.
    pub fn passes(&self) -> impl Iterator<Item = PaintPass> {
        let opacity = self.opacity.clamp(0.0, 1.0);
        let shadow = self.shadow.map(|shadow| PaintPass {
            fill: TextFill::solid_argb(shadow.color),
            opacity,
            variant: MaskVariant::blurred(shadow.blur),
            offset: shadow.offset,
        });
        let outline = self.outline.map(|outline| PaintPass {
            fill: TextFill::solid_argb(outline.color),
            opacity,
            variant: MaskVariant::dilated(outline.width),
            offset: [0.0, 0.0],
        });
        let fill = PaintPass {
            fill: self.fill,
            opacity,
            variant: MaskVariant::Plain,
            offset: [0.0, 0.0],
        };
        [shadow, outline, Some(fill)]
            .into_iter()
            .flatten()
            .filter(|pass| pass.opacity > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paint_is_its_shadow_then_its_outline_then_its_fill() {
        let paint = TextPaint::solid(0xffffff)
            .with_shadow(TextShadow::CONTACT)
            .with_outline(TextOutline {
                color: 0xff00_0000,
                width: 1.0,
            });
        let variants: Vec<MaskVariant> = paint.passes().map(|pass| pass.variant).collect();
        assert_eq!(
            variants,
            [
                MaskVariant::Blurred(6),
                MaskVariant::Dilated(4),
                MaskVariant::Plain
            ]
        );
        assert_eq!(paint.passes().next().unwrap().offset, [0.0, 1.0]);
        assert_eq!(TextPaint::solid(0).passes().count(), 1);
        assert_eq!(TextPaint::solid(0).with_opacity(0.0).passes().count(), 0);
    }

    #[test]
    fn a_linear_fill_runs_from_its_first_stop_to_its_last() {
        let fill = TextFill::linear([0.0, 1.0], &[0xffff_0000, 0xff00_00ff]);
        let rect = [10.0, 20.0, 110.0, 60.0];
        let top = fill.at([60.0, 20.0], rect);
        let bottom = fill.at([60.0, 60.0], rect);
        let middle = fill.at([60.0, 40.0], rect);
        assert_eq!(top, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(bottom, [0.0, 0.0, 1.0, 1.0]);
        assert!((middle[0] - 0.5).abs() < 1e-6 && (middle[2] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn three_stops_are_evenly_spaced() {
        let fill = TextFill::linear([1.0, 0.0], &[0xff00_0000, 0xffff_ffff, 0xff00_0000]);
        let rect = [0.0, 0.0, 100.0, 10.0];
        assert_eq!(fill.at([50.0, 5.0], rect), [1.0; 4]);
        assert!((fill.at([25.0, 5.0], rect)[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_mean_of_a_gradient_is_between_its_stops() {
        let fill = TextFill::linear([0.0, 1.0], &[0xff00_0000, 0xffff_ffff]);
        assert_eq!(fill.mean_rgb(), 0x0080_8080);
        assert_eq!(TextFill::solid(0x12_3456).mean_rgb(), 0x12_3456);
        assert!(TextFill::solid(0).is_opaque_solid());
        assert!(!TextFill::solid_argb(0x8000_0000).is_opaque_solid());
    }
}
