//! What a surface is like, before it is placed anywhere.
//!
//! A [`SurfaceMaterial`] is a plain value: a fill, corners, a border,
//! shadows, and the strength of each effect. It is built with the methods
//! here, one per effect, and turned into [`Instance`]s for a rectangle with
//! [`SurfaceMaterial::instances`]. Nothing is kept between frames.
//!
//! # Units
//!
//! Lengths in a material (radii, widths, blurs, offsets) are logical
//! pixels. `instances` takes the display's scale factor and a rectangle in
//! device pixels, and returns instances in device pixels.

use crate::geom::{Argb, RectF};
use crate::instance::{edges, GradientMode, Instance, SweepMode};

/// A radius large enough to round any surface into a pill.
pub const PILL: f32 = 1.0e6;

/// A surface's fill: one colour, or up to four along a gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    /// The colours, in order. Only the first `count` are used.
    pub stops: [Argb; 4],
    /// How many of `stops` are used, 1 to 4.
    pub count: u8,
    /// How the colours are laid out.
    pub mode: GradientMode,
    /// Where a linear gradient runs to. Need not be unit length.
    pub direction: [f32; 2],
}

impl Fill {
    /// One colour.
    pub const fn solid(color: Argb) -> Fill {
        Fill {
            stops: [color; 4],
            count: 1,
            mode: GradientMode::Solid,
            direction: [0.0, 1.0],
        }
    }

    /// Two to four colours, evenly spaced, running toward `direction`
    /// (`[0.0, 1.0]` is top to bottom).
    pub fn linear(direction: [f32; 2], stops: &[Argb]) -> Fill {
        Fill::gradient(GradientMode::Linear, direction, stops)
    }

    /// Two to four colours, evenly spaced, from the centre outwards.
    pub fn radial(stops: &[Argb]) -> Fill {
        Fill::gradient(GradientMode::Radial, [0.0, 1.0], stops)
    }

    fn gradient(mode: GradientMode, direction: [f32; 2], stops: &[Argb]) -> Fill {
        let count = stops.len().clamp(1, 4);
        let last = stops.get(count - 1).copied().unwrap_or(Argb::WHITE);
        Fill {
            stops: std::array::from_fn(|index| stops.get(index).copied().unwrap_or(last)),
            count: count as u8,
            mode,
            direction,
        }
    }

    /// The first colour: the fill's colour when it is solid.
    pub fn color(&self) -> Argb {
        self.stops[0]
    }

    /// The same fill with every stop mapped through `change`.
    pub fn map(mut self, change: impl Fn(Argb) -> Argb) -> Fill {
        self.stops = self.stops.map(change);
        self
    }
}

/// Corner radii: top-left, top-right, bottom-right, bottom-left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners(pub [f32; 4]);

impl Corners {
    /// Square corners.
    pub const SQUARE: Corners = Corners([0.0; 4]);
    /// Fully rounded ends.
    pub const PILL: Corners = Corners([PILL; 4]);

    /// The same radius on every corner.
    pub const fn all(radius: f32) -> Corners {
        Corners([radius; 4])
    }

    /// Rounded on top, square below: the top of a sheet or a tab.
    pub const fn top(radius: f32) -> Corners {
        Corners([radius, radius, 0.0, 0.0])
    }

    /// Rounded below, square on top.
    pub const fn bottom(radius: f32) -> Corners {
        Corners([0.0, 0.0, radius, radius])
    }

    /// Rounded on the left, square on the right: the first of a row of
    /// joined segments.
    pub const fn left(radius: f32) -> Corners {
        Corners([radius, 0.0, 0.0, radius])
    }

    /// Rounded on the right, square on the left.
    pub const fn right(radius: f32) -> Corners {
        Corners([0.0, radius, radius, 0.0])
    }
}

/// Where a border sits against the surface's edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// Wholly inside the edge: the surface keeps its size.
    #[default]
    Inside,
    /// Astride the edge.
    Centre,
    /// Wholly outside the edge.
    Outside,
}

/// A line around a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    /// Its colour.
    pub color: Argb,
    /// Its thickness.
    pub width: f32,
    /// Where it sits against the edge.
    pub align: Align,
    /// Lightens its top and darkens its bottom by this fraction: a border
    /// that catches the light.
    pub gradient: f32,
}

impl Border {
    /// A border inside the edge.
    pub const fn new(color: Argb, width: f32) -> Border {
        Border {
            color,
            width,
            align: Align::Inside,
            gradient: 0.0,
        }
    }
}

/// A shadow: the surface's shape, moved, grown and blurred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// Its colour; the alpha is its strength.
    pub color: Argb,
    /// How far it is moved.
    pub offset: [f32; 2],
    /// How soft it is: the blur's radius, twice its standard deviation, as
    /// in CSS.
    pub blur: f32,
    /// How much larger than the surface it is before blurring.
    pub spread: f32,
}

impl Shadow {
    /// A black shadow below the surface.
    pub const fn drop(offset_y: f32, blur: f32, opacity: u8) -> Shadow {
        Shadow {
            color: Argb::BLACK.with_alpha(opacity),
            offset: [0.0, offset_y],
            blur,
            spread: 0.0,
        }
    }

    /// The same shadow at `by` of its strength.
    pub fn scaled(mut self, by: f32) -> Shadow {
        let alpha = f32::from(self.color.alpha()) * by.clamp(0.0, 1.0);
        self.color = self.color.with_alpha(alpha.round() as u8);
        self
    }
}

/// A line around a surface, standing off its edge: keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// Its colour.
    pub color: Argb,
    /// The gap between the surface's edge and the ring.
    pub offset: f32,
    /// Its thickness.
    pub width: f32,
}

/// A band or stripes crossing a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    /// Its colour; the alpha is its strength.
    pub color: Argb,
    /// One soft band, or repeating stripes.
    pub mode: SweepMode,
    /// The direction it travels, as a vector. Need not be unit length.
    pub direction: [f32; 2],
    /// Where it is: 0 before the surface, 1 past it. For stripes, how many
    /// stripe-and-gap periods they have moved.
    pub position: f32,
    /// Half the band's width, or one stripe's width.
    pub width: f32,
}

/// A disc spreading inside a surface from where it was pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ripple {
    /// Its colour; the alpha is its strength.
    pub color: Argb,
    /// Its centre, in device pixels from the surface's top-left corner.
    pub centre: [f32; 2],
    /// How far it has spread, 0 to 1 of the way to covering the surface.
    pub progress: f32,
}

/// A material the operating system provides, asked for by name. Whether it
/// is honoured depends on the system and the presenter; a surface that asks
/// for one still carries its drawn form, which is used when it is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NativeMaterial {
    /// Draw the surface; ask the system for nothing.
    #[default]
    None,
    /// The window's own background material.
    Window,
    /// A sidebar's.
    Sidebar,
    /// A title bar's or toolbar's.
    Toolbar,
    /// A menu's.
    Menu,
    /// A popover's or floating panel's.
    Popover,
    /// A heads-up panel's: dark and strongly blurred.
    Hud,
    /// Glass: Liquid Glass where the system has it, the nearest blurred
    /// material where it does not.
    Glass,
}

/// What shows through a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    /// How much what is behind is blurred.
    pub blur: f32,
    /// Its saturation: 1 leaves colours alone, above 1 makes them more vivid.
    pub saturation: f32,
    /// How many pixels the edge bends what is behind it. 0 is flat glass.
    pub refraction: f32,
    /// How many pixels further the edge bends blue than red: the colour
    /// fringe of thick glass. 0 bends every colour alike.
    pub dispersion: f32,
    /// A system material to use in place of the drawn blur, where there is
    /// one.
    pub native: NativeMaterial,
}

/// What a surface is like. See the [module](self) for units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceMaterial {
    /// The fill.
    pub fill: Fill,
    /// The corner radii.
    pub corners: Corners,
    /// The border, if any.
    pub border: Option<Border>,
    /// Shadows under the surface, drawn in order.
    pub shadows: [Option<Shadow>; 3],
    /// A shadow cast inwards from the edge.
    pub inner_shadow: Option<Shadow>,
    /// Brightens the lit end and darkens the other by this fraction.
    pub gradient: f32,
    /// Whitens the lit half by this much.
    pub gloss: f32,
    /// Whitens the inner edge on the lit side by this much.
    pub edge_highlight: f32,
    /// Darkens the inner edge on the far side by this much.
    pub edge_shade: f32,
    /// How far in from the edge the highlight and shade reach.
    pub rim_width: f32,
    /// A highlight where the edge faces the light.
    pub specular: f32,
    /// Lit from below: a pressed or recessed surface.
    pub sunk: bool,
    /// Toward white when positive, toward black when negative.
    pub lighten: f32,
    /// 0 leaves colours alone, 1 is grey.
    pub desaturate: f32,
    /// The amplitude of per-pixel noise, which hides banding in gradients.
    pub grain: f32,
    /// Scales everything, shadows included.
    pub opacity: f32,
    /// A focus ring, if any.
    pub ring: Option<Ring>,
    /// A band or stripes across the surface, if any.
    pub sweep: Option<Sweep>,
    /// A ripple inside the surface, if any.
    pub ripple: Option<Ripple>,
    /// What shows through the surface, if anything.
    pub backdrop: Option<Backdrop>,
    /// Moves the surface, but not its shadows: a pressed button sinks.
    pub offset: [f32; 2],
}

impl SurfaceMaterial {
    /// A flat, square, opaque surface of one colour.
    pub const fn new(color: Argb) -> SurfaceMaterial {
        SurfaceMaterial {
            fill: Fill::solid(color),
            corners: Corners::SQUARE,
            border: None,
            shadows: [None; 3],
            inner_shadow: None,
            gradient: 0.0,
            gloss: 0.0,
            edge_highlight: 0.0,
            edge_shade: 0.0,
            rim_width: 1.5,
            specular: 0.0,
            sunk: false,
            lighten: 0.0,
            desaturate: 0.0,
            grain: 0.0,
            opacity: 1.0,
            ring: None,
            sweep: None,
            ripple: None,
            backdrop: None,
            offset: [0.0, 0.0],
        }
    }

    // ---- Surface -------------------------------------------------------

    /// Round every corner by `radius`.
    pub fn rounded(mut self, radius: f32) -> Self {
        self.corners = Corners::all(radius);
        self
    }

    /// Set each corner's radius.
    pub fn corners(mut self, corners: Corners) -> Self {
        self.corners = corners;
        self
    }

    /// Fill with a gradient or another colour.
    pub fn fill(mut self, fill: Fill) -> Self {
        self.fill = fill;
        self
    }

    /// Draw a border.
    pub fn border(mut self, border: Border) -> Self {
        self.border = Some(border);
        self
    }

    /// Raise the surface: a soft gradient, a lit upper edge, a shaded lower
    /// one, and a contact shadow. `depth` is 0 (flat) to 1.
    pub fn raised(mut self, depth: f32) -> Self {
        let depth = depth.clamp(0.0, 1.0);
        self.sunk = false;
        self.gradient = 0.07 * depth;
        self.edge_highlight = 0.45 * depth;
        self.edge_shade = 0.22 * depth;
        self.shadows[0] = Some(Shadow::drop(0.5, 1.5, 46).scaled(depth));
        self
    }

    /// Sink the surface into what it lies on: lit from below, with the
    /// upper edge in shadow. `depth` is 0 (flat) to 1.
    pub fn sunken(mut self, depth: f32) -> Self {
        let depth = depth.clamp(0.0, 1.0);
        self.sunk = true;
        self.gradient = 0.05 * depth;
        self.edge_highlight = 0.25 * depth;
        self.edge_shade = 0.0;
        self.inner_shadow = Some(Shadow::drop(1.0, 3.0, 64).scaled(depth));
        self.shadows = [None; 3];
        self
    }

    /// A recessed field: a faint shadow under its upper edge, for text
    /// fields, search fields and the track of a segmented control.
    pub fn inset(mut self, depth: f32) -> Self {
        let depth = depth.clamp(0.0, 1.0);
        self.inner_shadow = Some(Shadow::drop(1.0, 2.0, 38).scaled(depth));
        self
    }

    /// A tinted material: `tint` at `strength` over the fill, with a border
    /// of the same tint. For status labels and booking blocks, whose text
    /// stays sharp on a quiet ground.
    pub fn tinted(mut self, tint: Argb, strength: f32) -> Self {
        let strength = strength.clamp(0.0, 1.0);
        self.fill = self.fill.map(|base| mix(base, tint, strength));
        let line = (f32::from(tint.alpha()) * (0.25 + 0.5 * strength)).round() as u8;
        self.border = Some(Border::new(tint.with_alpha(line), 1.0));
        self
    }

    /// A highlight along the part of the edge that faces the light.
    pub fn specular(mut self, amount: f32) -> Self {
        self.specular = amount.clamp(0.0, 1.0);
        self.rim_width = self.rim_width.max(3.0);
        self
    }

    /// Whiten the lit half, as a glossy surface reflects the sky.
    pub fn gloss(mut self, amount: f32) -> Self {
        self.gloss = amount.clamp(0.0, 1.0);
        self
    }

    /// Per-pixel noise of this amplitude: at about 0.01 it hides the bands
    /// of a slow gradient.
    pub fn grain(mut self, amount: f32) -> Self {
        self.grain = amount.max(0.0);
        self
    }

    // ---- Shadow --------------------------------------------------------

    /// A shadow under the surface, replacing any set before.
    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.shadows = [Some(shadow), None, None];
        self
    }

    /// A tight, dark shadow where the surface meets what it lies on.
    pub fn contact_shadow(mut self, strength: f32) -> Self {
        self.shadows[0] = Some(Shadow::drop(0.5, 1.5, 56).scaled(strength));
        self
    }

    /// A shadow cast inwards from the edge.
    pub fn inner_shadow(mut self, shadow: Shadow) -> Self {
        self.inner_shadow = Some(shadow);
        self
    }

    /// A halo of `color` around the surface, `radius` wide.
    pub fn glow(mut self, color: Argb, radius: f32) -> Self {
        self.shadows[2] = Some(Shadow {
            color,
            offset: [0.0, 0.0],
            blur: radius,
            spread: radius * 0.25,
        });
        self
    }

    /// Lift the surface off the page: a wide, faint ambient shadow and a
    /// sharper one below it. `level` 1 is a card, 3 a menu, 5 a dialog.
    pub fn elevation(mut self, level: f32) -> Self {
        let level = level.max(0.0);
        if level == 0.0 {
            self.shadows[0] = None;
            self.shadows[1] = None;
            return self;
        }
        self.shadows[0] = Some(Shadow::drop(0.0, 1.0 + 3.0 * level, 26));
        self.shadows[1] = Some(Shadow::drop(1.0 * level, 3.0 * level, 44));
        self
    }

    // ---- State ---------------------------------------------------------

    /// A focus ring of `color`, at `amount` (0 to 1) of its full strength.
    pub fn focus_ring(mut self, color: Argb, amount: f32) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        if amount > 0.0 {
            let alpha = (f32::from(color.alpha()) * amount).round() as u8;
            self.ring = Some(Ring {
                color: color.with_alpha(alpha),
                offset: 1.0,
                width: 2.0,
            });
        }
        self
    }

    /// The pointer is over the surface, `amount` 0 to 1: it brightens.
    pub fn hovered(mut self, amount: f32) -> Self {
        self.lighten += 0.06 * amount.clamp(0.0, 1.0);
        self
    }

    /// The surface is pressed, `amount` 0 to 1: its depth flattens, its
    /// shadows shrink, and it sinks by up to a pixel.
    pub fn pressed(mut self, amount: f32) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        let keep = 1.0 - 0.7 * amount;
        self.gradient *= keep;
        self.edge_highlight *= keep;
        self.edge_shade *= keep;
        self.shadows = self.shadows.map(|s| s.map(|s| s.scaled(keep)));
        self.lighten -= 0.05 * amount;
        self.offset[1] += amount;
        self
    }

    /// A ripple spreading from where the surface was pressed.
    pub fn ripple(mut self, ripple: Ripple) -> Self {
        self.ripple = Some(ripple);
        self
    }

    /// The surface cannot be used, `amount` 0 to 1: it greys and fades.
    pub fn disabled(mut self, amount: f32) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        self.desaturate = self.desaturate.max(0.7 * amount);
        self.opacity *= 1.0 - 0.5 * amount;
        self
    }

    /// A band of light crossing the surface, for content still loading.
    /// `phase` is 0 to 1 across one pass.
    pub fn shimmer(mut self, phase: f32) -> Self {
        self.sweep = Some(Sweep {
            color: Argb::WHITE.with_alpha(120),
            mode: SweepMode::Band,
            direction: [1.0, 0.35],
            position: phase,
            width: 40.0,
        });
        self
    }

    /// Slanted stripes moving along the surface: progress of unknown length.
    /// `phase` is how many stripe periods they have moved.
    pub fn stripes(mut self, color: Argb, phase: f32) -> Self {
        self.sweep = Some(Sweep {
            color,
            mode: SweepMode::Stripes,
            direction: [1.0, -1.0],
            position: phase,
            width: 6.0,
        });
        self
    }

    /// One pulse of a halo of `color`, to draw the eye once. `phase` is 0
    /// (starting, tight and strong) to 1 (gone, wide and faint).
    pub fn pulse(mut self, color: Argb, phase: f32) -> Self {
        let phase = phase.clamp(0.0, 1.0);
        let alpha = (f32::from(color.alpha()) * (1.0 - phase)).round() as u8;
        self.shadows[2] = Some(Shadow {
            color: color.with_alpha(alpha),
            offset: [0.0, 0.0],
            blur: 2.0 + 6.0 * phase,
            spread: 8.0 * phase,
        });
        self
    }

    // ---- Backdrop ------------------------------------------------------

    /// Show what is behind the surface, blurred by `radius`. The fill goes
    /// over it, so give the fill some transparency.
    pub fn backdrop_blur(mut self, radius: f32) -> Self {
        let backdrop = self.backdrop.get_or_insert(Backdrop {
            blur: 0.0,
            saturation: 1.0,
            refraction: 0.0,
            dispersion: 0.0,
            native: NativeMaterial::None,
        });
        backdrop.blur = radius.max(0.0);
        self
    }

    /// Frosted glass: what is behind, blurred, more vivid by `saturation`,
    /// under `tint`.
    pub fn frosted(mut self, tint: Argb, saturation: f32) -> Self {
        self = self.backdrop_blur(24.0);
        self.fill = Fill::solid(tint);
        if let Some(backdrop) = &mut self.backdrop {
            backdrop.saturation = saturation.max(0.0);
        }
        self
    }

    /// Bend what is behind by `pixels` along the edge, as thick glass does.
    pub fn refraction(mut self, pixels: f32) -> Self {
        self = self.backdrop_blur(self.backdrop.map_or(6.0, |b| b.blur));
        if let Some(backdrop) = &mut self.backdrop {
            backdrop.refraction = pixels.max(0.0);
        }
        self
    }

    /// Split what the edge bends into its colours by `pixels`: blue bent
    /// that much further than red, as a prism does. A pixel or two on top
    /// of some [`refraction`](Self::refraction) is the fringe that makes
    /// glass read as thick.
    pub fn dispersion(mut self, pixels: f32) -> Self {
        self = self.backdrop_blur(self.backdrop.map_or(6.0, |b| b.blur));
        if let Some(backdrop) = &mut self.backdrop {
            backdrop.dispersion = pixels.max(0.0);
        }
        self
    }

    /// Ask for a system material in place of the drawn backdrop, where the
    /// system and the presenter can give one.
    pub fn native(mut self, material: NativeMaterial) -> Self {
        self = self.backdrop_blur(self.backdrop.map_or(24.0, |b| b.blur));
        if let Some(backdrop) = &mut self.backdrop {
            backdrop.native = material;
        }
        self
    }

    /// A scrim: black at `opacity` over everything, behind a dialog.
    pub fn scrim(opacity: f32) -> SurfaceMaterial {
        let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        SurfaceMaterial::new(Argb::BLACK.with_alpha(alpha))
    }

    /// A fade to `color` at one edge of a scrolling region, so content
    /// slides under it and not off a cliff. The rectangle it is drawn in is
    /// the fading strip; `toward` is the direction in which it becomes
    /// solid (`[0.0, -1.0]` for a strip at the top).
    pub fn edge_fade(color: Argb, toward: [f32; 2]) -> SurfaceMaterial {
        let clear = color.with_alpha(0);
        SurfaceMaterial::new(color).fill(Fill::linear(toward, &[clear, color]))
    }

    /// Scale everything the material draws in opacity.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity *= opacity.clamp(0.0, 1.0);
        self
    }

    // ---- Placing -------------------------------------------------------

    /// The instances that draw this material in `rect` (device pixels) on a
    /// display with scale factor `scale`: its shadows, then the surface.
    pub fn instances(&self, rect: RectF, scale: f32) -> Instances {
        let mut out = Instances::default();
        if rect.is_empty() || self.opacity <= 0.0 {
            return out;
        }
        let scale = if scale > 0.0 { scale } else { 1.0 };
        let radii = self.corners.0.map(|r| r * scale);
        for shadow in self.shadows.iter().flatten() {
            if shadow.color.alpha() == 0 {
                continue;
            }
            let grown = rect
                .inflate(shadow.spread * scale)
                .translate(shadow.offset[0] * scale, shadow.offset[1] * scale);
            if grown.is_empty() {
                continue;
            }
            let radii = radii.map(|r| (r + shadow.spread * scale).max(0.0));
            let sigma = shadow.blur * scale / 2.0;
            let instance = Instance::shadow(grown, radii, shadow.color.to_f32(), sigma);
            out.push(instance.faded(self.opacity));
        }
        out.push(self.surface_instance(rect, scale, radii));
        out
    }

    fn surface_instance(&self, rect: RectF, scale: f32, radii: [f32; 4]) -> Instance {
        let placed = rect.translate(self.offset[0] * scale, self.offset[1] * scale);
        let stops: Vec<[f32; 4]> = self.fill.stops[..usize::from(self.fill.count.clamp(1, 4))]
            .iter()
            .map(|stop| stop.to_f32())
            .collect();
        let mut instance = Instance {
            rect: edges(placed),
            radii,
            edge: [
                self.edge_highlight,
                self.edge_shade,
                self.rim_width * scale,
                self.specular,
            ],
            light: [
                self.gradient,
                self.gloss,
                if self.sunk { 1.0 } else { 0.0 },
                self.opacity,
            ],
            tone: [self.lighten, self.desaturate, self.grain, 0.0],
            ..Instance::SURFACE
        }
        .with_gradient(self.fill.mode, self.fill.direction, &stops);

        if let Some(border) = self.border {
            let align = match border.align {
                Align::Inside => 0.0,
                Align::Centre => 0.5,
                Align::Outside => 1.0,
            };
            instance.border_color = border.color.to_f32();
            instance.border = [border.width * scale, align, border.gradient, 0.0];
        }
        if let Some(inner) = self.inner_shadow {
            instance.inner_color = inner.color.to_f32();
            instance.inner = [
                inner.offset[0] * scale,
                inner.offset[1] * scale,
                inner.blur * scale,
                inner.spread * scale,
            ];
        }
        if let Some(ring) = self.ring {
            instance.ring_color = ring.color.to_f32();
            instance.ring = [ring.offset * scale, ring.width * scale, 0.0, 0.0];
        }
        if let Some(sweep) = self.sweep {
            place_sweep(&mut instance, sweep, placed, scale);
        }
        if let Some(ripple) = self.ripple {
            // Far enough to cover the surface from any point inside it.
            let reach = (placed.w * placed.w + placed.h * placed.h).sqrt();
            instance.ripple_color = ripple.color.to_f32();
            instance.ripple = [
                placed.x + ripple.centre[0],
                placed.y + ripple.centre[1],
                reach * ripple.progress.clamp(0.0, 1.0),
                (reach * 0.08).max(1.0),
            ];
        }
        if let Some(backdrop) = self.backdrop {
            instance = instance.with_backdrop(backdrop.blur * scale, backdrop.saturation);
            instance.tone[3] = backdrop.refraction * scale;
            instance.border[3] = backdrop.dispersion * scale;
        }
        instance
    }
}

/// Put a sweep on `instance`, placed on `rect`.
fn place_sweep(instance: &mut Instance, sweep: Sweep, rect: RectF, scale: f32) {
    let length =
        (sweep.direction[0] * sweep.direction[0] + sweep.direction[1] * sweep.direction[1]).sqrt();
    let n = if length > 0.0 {
        [sweep.direction[0] / length, sweep.direction[1] / length]
    } else {
        [1.0, 0.0]
    };
    let width = (sweep.width * scale).max(1e-3);
    // The surface's extent along the direction of travel, from its centre.
    let centre = rect.centre();
    let half = (n[0].abs() * rect.w + n[1].abs() * rect.h) / 2.0;
    let middle = n[0] * centre[0] + n[1] * centre[1];
    let (mode, offset) = match sweep.mode {
        // A band starts wholly before the surface and ends wholly past it.
        SweepMode::Band => {
            let from = middle - half - width;
            (0.0, from + (2.0 * (half + width)) * sweep.position)
        }
        SweepMode::Stripes => (1.0, middle - half + 2.0 * width * sweep.position),
    };
    instance.sweep_color = sweep.color.to_f32();
    instance.sweep = [n[0], n[1], offset, width];
    instance.extra[1] = mode;
}

/// `to` at `t` over `from`, per channel on the encoded bytes; `from`'s
/// alpha is kept.
fn mix(from: Argb, to: Argb, t: f32) -> Argb {
    let (a, b) = (from.to_f32(), to.to_f32());
    let t = t * b[3];
    Argb::from_f32([
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3],
    ])
}

/// The instances one material draws: up to three shadows and a surface, in
/// drawing order.
#[derive(Clone, Copy, Debug)]
pub struct Instances {
    items: [Instance; 4],
    len: usize,
}

impl Default for Instances {
    fn default() -> Self {
        Instances {
            items: [Instance::SURFACE; 4],
            len: 0,
        }
    }
}

impl Instances {
    fn push(&mut self, instance: Instance) {
        if self.len < self.items.len() && !instance.is_empty() {
            self.items[self.len] = instance;
            self.len += 1;
        }
    }

    /// The instances, in drawing order.
    pub fn as_slice(&self) -> &[Instance] {
        &self.items[..self.len]
    }

    /// The surface itself: the last instance, if anything is drawn.
    pub fn surface(&self) -> Option<&Instance> {
        self.as_slice().last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::Kind;

    const RECT: RectF = RectF::new(20.0, 20.0, 100.0, 40.0);

    #[test]
    fn a_plain_material_is_one_surface_instance() {
        let made = SurfaceMaterial::new(Argb::rgb(0x336699))
            .rounded(6.0)
            .instances(RECT, 2.0);
        assert_eq!(made.as_slice().len(), 1);
        let surface = made.surface().unwrap();
        assert_eq!(surface.kind(), Kind::Surface);
        assert_eq!(surface.rect, [20.0, 20.0, 120.0, 60.0]);
        assert_eq!(
            surface.radii, [12.0; 4],
            "radii are scaled, the rect is not"
        );
        assert_eq!(surface.stops[0], Argb::rgb(0x336699).to_f32());
    }

    #[test]
    fn shadows_come_first_grown_and_moved_and_follow_the_opacity() {
        let made = SurfaceMaterial::new(Argb::WHITE)
            .rounded(4.0)
            .shadow(Shadow {
                color: Argb::BLACK.with_alpha(128),
                offset: [0.0, 3.0],
                blur: 8.0,
                spread: 2.0,
            })
            .opacity(0.5)
            .instances(RECT, 1.0);
        let [shadow, surface] = made.as_slice() else {
            panic!("a shadow and a surface: {made:?}");
        };
        assert_eq!(shadow.kind(), Kind::Shadow);
        assert_eq!(shadow.rect, [18.0, 21.0, 122.0, 65.0]);
        assert_eq!(shadow.radii, [6.0; 4]);
        assert_eq!(shadow.extra[2], 4.0, "sigma is half the blur radius");
        assert_eq!((shadow.light[3], surface.light[3]), (0.5, 0.5));
    }

    #[test]
    fn nothing_is_made_for_no_area_or_no_opacity() {
        let material = SurfaceMaterial::new(Argb::WHITE).elevation(2.0);
        assert!(material
            .instances(RectF::new(0.0, 0.0, 0.0, 10.0), 1.0)
            .as_slice()
            .is_empty());
        assert!(material
            .opacity(0.0)
            .instances(RECT, 1.0)
            .as_slice()
            .is_empty());
        assert_eq!(material.instances(RECT, 1.0).as_slice().len(), 3);
    }

    #[test]
    fn pressing_flattens_sinks_and_keeps_the_shadow_in_place() {
        let rest = SurfaceMaterial::new(Argb::rgb(0x808080)).raised(1.0);
        let down = rest.pressed(1.0);
        assert!(down.edge_highlight < rest.edge_highlight * 0.5);
        let (rest, down) = (rest.instances(RECT, 2.0), down.instances(RECT, 2.0));
        assert_eq!(down.surface().unwrap().rect[1], 22.0, "one logical pixel");
        assert_eq!(down.as_slice()[0].rect, rest.as_slice()[0].rect);
        assert!(down.as_slice()[0].stops[0][3] < rest.as_slice()[0].stops[0][3]);
    }

    #[test]
    fn a_tint_colours_the_fill_and_the_border() {
        let green = Argb::rgb(0x00A040);
        let label = SurfaceMaterial::new(Argb::WHITE).tinted(green, 0.2);
        let fill = label.fill.color().to_f32();
        assert!(fill[1] > fill[0] && fill[0] > 0.7, "{fill:?}");
        assert_eq!(label.border.unwrap().color.0 & 0xFF_FFFF, 0x00A040);
        assert!(label.border.unwrap().color.alpha() < 128);
    }

    #[test]
    fn a_band_starts_before_the_surface_and_ends_past_it() {
        let at = |phase: f32| {
            let made = SurfaceMaterial::new(Argb::WHITE)
                .shimmer(phase)
                .instances(RECT, 1.0);
            let s = made.surface().unwrap().sweep;
            // Where the band's centre line crosses the surface's middle row.
            (s[2] - s[1] * 40.0) / s[0]
        };
        assert!(at(0.0) < 20.0 - 40.0, "{}", at(0.0));
        assert!(at(1.0) > 120.0 + 40.0, "{}", at(1.0));
        assert!((at(0.5) - 70.0).abs() < 1.0, "{}", at(0.5));
    }

    #[test]
    fn a_ripple_reaches_every_corner_when_finished() {
        let made = SurfaceMaterial::new(Argb::WHITE)
            .ripple(Ripple {
                color: Argb::WHITE.with_alpha(60),
                centre: [0.0, 0.0],
                progress: 1.0,
            })
            .instances(RECT, 1.0);
        let ripple = made.surface().unwrap().ripple;
        assert_eq!(ripple[..2], [20.0, 20.0]);
        assert!(ripple[2] >= (100.0_f32 * 100.0 + 40.0 * 40.0).sqrt());
    }

    #[test]
    fn a_backdrop_material_makes_a_backdrop_instance() {
        let glass = SurfaceMaterial::new(Argb::WHITE)
            .frosted(Argb::WHITE.with_alpha(150), 1.4)
            .refraction(4.0)
            .native(NativeMaterial::Sidebar);
        assert_eq!(glass.backdrop.unwrap().native, NativeMaterial::Sidebar);
        let made = glass.instances(RECT, 2.0);
        let surface = made.surface().unwrap();
        assert_eq!(surface.kind(), Kind::Backdrop);
        assert_eq!((surface.extra[2], surface.extra[3]), (48.0, 1.4));
        assert_eq!(surface.tone[3], 8.0);
    }

    #[test]
    fn an_edge_fade_is_clear_at_one_end_and_solid_at_the_other() {
        let fade = SurfaceMaterial::edge_fade(Argb::rgb(0x102030), [0.0, -1.0]);
        assert_eq!(fade.fill.stops[0].alpha(), 0);
        assert_eq!(fade.fill.stops[1], Argb::rgb(0x102030));
        assert_eq!(fade.fill.direction, [0.0, -1.0]);
    }
}
