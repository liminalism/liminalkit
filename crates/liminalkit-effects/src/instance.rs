//! One drawn thing, as numbers: the block a CPU kernel or a shader reads.
//!
//! A [`SurfaceMaterial`](crate::material::SurfaceMaterial) says what a
//! surface is like; an [`Instance`] is that, placed: a rectangle, its
//! corners, its colours and the strength of each effect, all as `[f32; 4]`
//! fields in one fixed order. The CPU kernels and the reference shader read
//! the same block, and [`crate::shade`] says what each field does.
//!
//! Lengths are device pixels, colours are straight `[r, g, b, a]`, each 0 to
//! 1 and sRGB-encoded, as everywhere in liminalkit.

use crate::geom::RectF;

/// What an [`Instance`] draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A filled, lit, bordered rounded rectangle.
    Surface,
    /// The Gaussian shadow of a rounded rectangle, in `stops[0]`'s colour.
    Shadow,
    /// A surface whose fill is laid over a blurred copy of what is behind it.
    Backdrop,
}

/// How a surface's fill varies across it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GradientMode {
    /// One colour, `stops[0]`.
    Solid,
    /// Along a direction, edge to edge.
    Linear,
    /// Outwards from the centre to the edges.
    Radial,
}

/// How a [sweep](Instance::sweep) is shaped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepMode {
    /// One soft band: a shimmer crossing the surface.
    Band,
    /// Repeating hard-edged stripes: an indeterminate progress bar.
    Stripes,
}

/// One surface, shadow or backdrop, placed and resolved.
///
/// Fields a kind does not use are ignored. [`Instance::SURFACE`] is a plain
/// opaque white surface with every effect off; build from it with struct
/// update syntax, or get instances from a material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    /// `[left, top, right, bottom]`.
    pub rect: [f32; 4],
    /// Corner radii: top-left, top-right, bottom-right, bottom-left.
    pub radii: [f32; 4],
    /// Up to four fill colours. A shadow is `stops[0]`.
    pub stops: [[f32; 4]; 4],
    /// Where each stop sits along the gradient, 0 to 1, rising.
    pub stop_at: [f32; 4],
    /// `[mode, direction x, direction y, stops in use]`; see
    /// [`Instance::with_gradient`].
    pub gradient: [f32; 4],
    /// `[highlight, shade, rim width, specular]`: light along the inner
    /// edge. The highlight whitens the lit side, the shade darkens the far
    /// side, both fading over `rim width` pixels from the edge; specular
    /// adds a highlight where the edge faces the light.
    pub edge: [f32; 4],
    /// `[body gradient, gloss, sunk, opacity]`. The body gradient brightens
    /// the lit end and darkens the other by that fraction; gloss whitens the
    /// lit half; `sunk` at 1 lights from below, for a pressed or inset
    /// surface; opacity scales everything.
    pub light: [f32; 4],
    /// `[lighten, desaturate, grain, refraction]`. Lighten moves toward
    /// white when positive and toward black when negative; grain is the
    /// amplitude of per-pixel noise; refraction, for a backdrop, is how many
    /// pixels the edge bends what is behind it.
    pub tone: [f32; 4],
    /// The border's colour.
    pub border_color: [f32; 4],
    /// `[width, align, gradient, dispersion]`. Align 0 puts the border
    /// inside the edge, 1 outside, 0.5 astride it; gradient lightens its top
    /// and darkens its bottom by that fraction. Dispersion is a backdrop's:
    /// how many pixels further the edge bends blue than red, which is the
    /// colour fringe of thick glass. (It rides in the border's spare slot.)
    pub border: [f32; 4],
    /// The inner shadow's colour.
    pub inner_color: [f32; 4],
    /// `[offset x, offset y, blur, spread]` of the inner shadow.
    pub inner: [f32; 4],
    /// The focus ring's colour.
    pub ring_color: [f32; 4],
    /// `[offset, width, unused, unused]`: a ring `width` thick, starting
    /// `offset` outside the edge.
    pub ring: [f32; 4],
    /// The colour of the sweep.
    pub sweep_color: [f32; 4],
    /// `[normal x, normal y, offset, width]`: a band (or stripes) across the
    /// surface, at `normal · p = offset`, `width` to either side.
    pub sweep: [f32; 4],
    /// The colour of the ripple.
    pub ripple_color: [f32; 4],
    /// `[centre x, centre y, radius, softness]`: a disc inside the surface.
    pub ripple: [f32; 4],
    /// `[kind, sweep mode, blur, saturation]`. Blur is a shadow's standard
    /// deviation or a backdrop's blur radius; saturation is a backdrop's,
    /// 1 leaving colours alone.
    pub extra: [f32; 4],
}

impl Instance {
    /// A plain opaque white surface with every effect off.
    pub const SURFACE: Instance = Instance {
        rect: [0.0; 4],
        radii: [0.0; 4],
        stops: [[1.0; 4]; 4],
        stop_at: [0.0, 1.0, 1.0, 1.0],
        gradient: [0.0, 0.0, 1.0, 1.0],
        edge: [0.0, 0.0, 1.5, 0.0],
        light: [0.0, 0.0, 0.0, 1.0],
        tone: [0.0; 4],
        border_color: [0.0; 4],
        border: [0.0; 4],
        inner_color: [0.0; 4],
        inner: [0.0; 4],
        ring_color: [0.0; 4],
        ring: [0.0; 4],
        sweep_color: [0.0; 4],
        sweep: [1.0, 0.0, 0.0, 1.0],
        ripple_color: [0.0; 4],
        ripple: [0.0, 0.0, 0.0, 1.0],
        extra: [0.0, 0.0, 0.0, 1.0],
    };

    /// Floats in the block.
    pub const FLOATS: usize = Self::LAYOUT.len() * 4;

    /// Bytes in the block.
    pub const SIZE: usize = Self::FLOATS * 4;

    /// The block's fields in order, with their shader types: the one list
    /// the packing and the shader's struct are both written from.
    pub const LAYOUT: [(&'static str, &'static str); 22] = [
        ("rect", "vec4f"),
        ("radii", "vec4f"),
        ("stop0", "vec4f"),
        ("stop1", "vec4f"),
        ("stop2", "vec4f"),
        ("stop3", "vec4f"),
        ("stop_at", "vec4f"),
        ("gradient", "vec4f"),
        ("edge", "vec4f"),
        ("light", "vec4f"),
        ("tone", "vec4f"),
        ("border_color", "vec4f"),
        ("border", "vec4f"),
        ("inner_color", "vec4f"),
        ("inner", "vec4f"),
        ("ring_color", "vec4f"),
        ("ring", "vec4f"),
        ("sweep_color", "vec4f"),
        ("sweep", "vec4f"),
        ("ripple_color", "vec4f"),
        ("ripple", "vec4f"),
        ("extra", "vec4f"),
    ];

    fn fields(&self) -> [[f32; 4]; 22] {
        [
            self.rect,
            self.radii,
            self.stops[0],
            self.stops[1],
            self.stops[2],
            self.stops[3],
            self.stop_at,
            self.gradient,
            self.edge,
            self.light,
            self.tone,
            self.border_color,
            self.border,
            self.inner_color,
            self.inner,
            self.ring_color,
            self.ring,
            self.sweep_color,
            self.sweep,
            self.ripple_color,
            self.ripple,
            self.extra,
        ]
    }

    /// The block as floats, in [`Instance::LAYOUT`] order.
    pub fn to_floats(&self) -> [f32; Instance::FLOATS] {
        let mut out = [0.0; Instance::FLOATS];
        for (out, value) in out.iter_mut().zip(self.fields().iter().flatten()) {
            *out = *value;
        }
        out
    }

    /// The block as little-endian bytes, in [`Instance::LAYOUT`] order.
    pub fn to_bytes(&self) -> [u8; Instance::SIZE] {
        let mut bytes = [0_u8; Instance::SIZE];
        for (chunk, value) in bytes.chunks_exact_mut(4).zip(self.to_floats()) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    /// A plain surface covering `rect` with one corner radius.
    pub fn surface(rect: RectF, radius: f32, color: [f32; 4]) -> Instance {
        Instance {
            rect: edges(rect),
            radii: [radius; 4],
            stops: [color; 4],
            ..Instance::SURFACE
        }
    }

    /// The shadow of the rounded rectangle `rect`, blurred by `sigma`.
    pub fn shadow(rect: RectF, radii: [f32; 4], color: [f32; 4], sigma: f32) -> Instance {
        Instance {
            rect: edges(rect),
            radii,
            stops: [color; 4],
            extra: [1.0, 0.0, sigma.max(0.0), 1.0],
            ..Instance::SURFACE
        }
    }

    /// What this instance draws.
    /// How far outside its own bounds a backdrop reads what is behind it:
    /// as far as its edge bends the light, and a pixel for the blur's edge.
    pub fn backdrop_margin(&self) -> i32 {
        (self.tone[3] + self.border[3]).ceil() as i32 + 1
    }

    pub fn kind(&self) -> Kind {
        match self.extra[0] as i32 {
            1 => Kind::Shadow,
            2 => Kind::Backdrop,
            _ => Kind::Surface,
        }
    }

    /// Make this a backdrop: its fill is laid over a copy of what is behind
    /// it, blurred by `blur` pixels and with its saturation scaled.
    pub fn with_backdrop(mut self, blur: f32, saturation: f32) -> Instance {
        self.extra[0] = 2.0;
        self.extra[2] = blur.max(0.0);
        self.extra[3] = saturation.max(0.0);
        self
    }

    /// Fill with `stops` (two to four colours, evenly spaced) in `mode`.
    /// `direction` is where a linear gradient runs to; it need not be unit
    /// length, and a radial gradient ignores it.
    pub fn with_gradient(
        mut self,
        mode: GradientMode,
        direction: [f32; 2],
        stops: &[[f32; 4]],
    ) -> Instance {
        let count = stops.len().clamp(1, 4);
        for (index, slot) in self.stops.iter_mut().enumerate() {
            *slot = stops[index.min(count - 1)];
        }
        let last = (count - 1).max(1) as f32;
        self.stop_at = std::array::from_fn(|index| (index as f32 / last).min(1.0));
        let length = (direction[0] * direction[0] + direction[1] * direction[1]).sqrt();
        let unit = if length > 0.0 {
            [direction[0] / length, direction[1] / length]
        } else {
            [0.0, 1.0]
        };
        let mode = match mode {
            GradientMode::Solid => 0.0,
            GradientMode::Linear => 1.0,
            GradientMode::Radial => 2.0,
        };
        self.gradient = [mode, unit[0], unit[1], count as f32];
        self
    }

    /// How the fill varies.
    pub fn gradient_mode(&self) -> GradientMode {
        match self.gradient[0] as i32 {
            1 => GradientMode::Linear,
            2 => GradientMode::Radial,
            _ => GradientMode::Solid,
        }
    }

    /// How the sweep is shaped.
    pub fn sweep_mode(&self) -> SweepMode {
        if self.extra[1] >= 0.5 {
            SweepMode::Stripes
        } else {
            SweepMode::Band
        }
    }

    /// The same instance moved by `(dx, dy)`.
    pub fn translated(mut self, dx: f32, dy: f32) -> Instance {
        self.rect = [
            self.rect[0] + dx,
            self.rect[1] + dy,
            self.rect[2] + dx,
            self.rect[3] + dy,
        ];
        self.ripple[0] += dx;
        self.ripple[1] += dy;
        self.sweep[2] += self.sweep[0] * dx + self.sweep[1] * dy;
        self
    }

    /// The same instance with everything it draws scaled in opacity.
    pub fn faded(mut self, opacity: f32) -> Instance {
        self.light[3] *= opacity.clamp(0.0, 1.0);
        self
    }

    /// How far outside its rectangle this instance paints.
    pub fn reach(&self) -> f32 {
        if self.kind() == Kind::Shadow {
            return 3.0 * self.extra[2];
        }
        let border = if self.border_color[3] > 0.0 {
            self.border[0] * self.border[1]
        } else {
            0.0
        };
        let ring = if self.ring_color[3] > 0.0 && self.ring[1] > 0.0 {
            self.ring[0] + self.ring[1]
        } else {
            0.0
        };
        border.max(ring).max(0.0)
    }

    /// The rectangle outside which this instance paints nothing, as
    /// `[left, top, right, bottom]`.
    pub fn bounds(&self) -> [f32; 4] {
        let reach = self.reach() + 0.5;
        [
            self.rect[0] - reach,
            self.rect[1] - reach,
            self.rect[2] + reach,
            self.rect[3] + reach,
        ]
    }

    /// The whole pixels [`Instance::bounds`] touches, as
    /// `[left, top, right, bottom]`.
    pub fn pixel_bounds(&self) -> [i32; 4] {
        let bounds = self.bounds();
        [
            bounds[0].floor() as i32,
            bounds[1].floor() as i32,
            bounds[2].ceil() as i32,
            bounds[3].ceil() as i32,
        ]
    }

    /// Whether nothing would be painted: no area, or no opacity.
    pub fn is_empty(&self) -> bool {
        !(self.rect[2] > self.rect[0] && self.rect[3] > self.rect[1] && self.light[3] > 0.0)
    }
}

/// `[left, top, right, bottom]` of a rectangle.
pub fn edges(rect: RectF) -> [f32; 4] {
    [rect.x, rect.y, rect.right(), rect.bottom()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_packs_in_layout_order() {
        let instance = Instance {
            rect: [1.0, 2.0, 3.0, 4.0],
            extra: [5.0, 6.0, 7.0, 8.0],
            ..Instance::SURFACE
        };
        let floats = instance.to_floats();
        assert_eq!(floats.len(), Instance::LAYOUT.len() * 4);
        assert_eq!(floats[..4], [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(floats[Instance::FLOATS - 4..], [5.0, 6.0, 7.0, 8.0]);
        assert_eq!(Instance::LAYOUT[21].0, "extra");
        let bytes = instance.to_bytes();
        assert_eq!(bytes[..4], 1.0_f32.to_le_bytes());
        assert_eq!(bytes.len(), Instance::SIZE);
    }

    #[test]
    fn gradient_stops_are_spread_evenly_and_the_direction_is_made_unit() {
        let red = [1.0, 0.0, 0.0, 1.0];
        let blue = [0.0, 0.0, 1.0, 1.0];
        let white = [1.0; 4];
        let three =
            Instance::SURFACE.with_gradient(GradientMode::Linear, [0.0, 5.0], &[red, white, blue]);
        assert_eq!(three.stop_at, [0.0, 0.5, 1.0, 1.0]);
        assert_eq!(three.gradient, [1.0, 0.0, 1.0, 3.0]);
        assert_eq!(three.stops[3], blue, "unused stops repeat the last");
        let none = Instance::SURFACE.with_gradient(GradientMode::Linear, [0.0, 0.0], &[red]);
        assert_eq!(none.gradient, [1.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn bounds_grow_with_what_is_drawn_outside_the_edge() {
        let rect = RectF::new(10.0, 10.0, 20.0, 20.0);
        let plain = Instance::surface(rect, 4.0, [1.0; 4]);
        assert_eq!(plain.bounds(), [9.5, 9.5, 30.5, 30.5]);
        let ringed = Instance {
            ring_color: [0.0, 0.0, 1.0, 1.0],
            ring: [2.0, 3.0, 0.0, 0.0],
            ..plain
        };
        assert_eq!(ringed.reach(), 5.0);
        let shadow = Instance::shadow(rect, [4.0; 4], [0.0, 0.0, 0.0, 0.5], 4.0);
        assert_eq!(shadow.kind(), Kind::Shadow);
        assert_eq!(shadow.reach(), 12.0);
    }

    #[test]
    fn moving_an_instance_moves_what_is_pinned_to_it() {
        let moved = Instance {
            ripple: [5.0, 5.0, 3.0, 1.0],
            sweep: [1.0, 0.0, 10.0, 4.0],
            ..Instance::surface(RectF::new(0.0, 0.0, 10.0, 10.0), 0.0, [1.0; 4])
        }
        .translated(2.0, 3.0);
        assert_eq!(moved.rect, [2.0, 3.0, 12.0, 13.0]);
        assert_eq!(moved.ripple[..2], [7.0, 8.0]);
        assert_eq!(moved.sweep[2], 12.0);
    }
}
