//! The CPU kernels: instances painted through a [`Painter`].
//!
//! [`EffectPainter::paint`] draws one [`Instance`]; [`EffectPainter::material`]
//! draws a whole [`SurfaceMaterial`]. Every pixel they write is
//! [`shade::pixel`] of that pixel's centre, rounded to
//! bytes; the shortcuts here only avoid working out a value that is known
//! to repeat along a row, or that an opaque surface is about to cover.
//!
//! Like everything in liminalkit, drawing goes through the painter's clip,
//! and into either kind of buffer: XRGB, or premultiplied ARGB.

use liminalkit_raster::{Painter, Rect};

use crate::blur::BlurBuffer;
use crate::geom::RectF;
use crate::instance::{GradientMode, Instance, Kind};
use crate::material::SurfaceMaterial;
use crate::shade;

/// Draws instances and materials. It owns only scratch memory, kept so that
/// drawing does not allocate once warm; one per thread that draws is enough.
#[derive(Debug, Default)]
pub struct EffectPainter {
    row: Vec<u32>,
    blur: BlurBuffer,
}

impl EffectPainter {
    /// A painter with no scratch memory yet.
    pub fn new() -> EffectPainter {
        EffectPainter::default()
    }

    /// Draw `material` in `rect` (device pixels) at scale factor `scale`:
    /// its shadows, then the surface.
    pub fn material(
        &mut self,
        painter: &mut Painter,
        rect: Rect,
        material: &SurfaceMaterial,
        scale: f32,
    ) {
        let rect = RectF::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32);
        let instances = material.instances(rect, scale);
        let Some(surface) = instances.surface() else {
            return;
        };
        // What the surface will certainly cover need not be shadowed first.
        let hidden = opaque_core(surface);
        for instance in instances.as_slice() {
            let skip = if instance.kind() == Kind::Shadow {
                hidden
            } else {
                None
            };
            self.paint_except(painter, instance, skip);
        }
    }

    /// Draw one instance.
    pub fn paint(&mut self, painter: &mut Painter, instance: &Instance) {
        self.paint_except(painter, instance, None);
    }

    fn paint_except(&mut self, painter: &mut Painter, instance: &Instance, skip: Option<Rect>) {
        if instance.is_empty() {
            return;
        }
        let bounds = instance.pixel_bounds();
        let area = Rect::new(
            bounds[0],
            bounds[1],
            (bounds[2] - bounds[0]).max(0),
            (bounds[3] - bounds[1]).max(0),
        )
        .intersect(painter.clip());
        if area.is_empty() {
            return;
        }
        if instance.kind() == Kind::Backdrop {
            self.capture_behind(painter, instance, area);
        }
        let constant = row_constant_columns(instance);
        let blur = &self.blur;
        let row = &mut self.row;
        for y in area.y..area.bottom() {
            let centre_y = y as f32 + 0.5;
            let value_at = |x: i32| {
                let p = [x as f32 + 0.5, centre_y];
                let shaded = match instance.kind() {
                    Kind::Backdrop => {
                        let behind = match shade::backdrop_fringe_at(p, instance) {
                            None => blur.sample(shade::backdrop_sample_at(p, instance)),
                            Some(at) => shade::fringed(at.map(|at| blur.sample(at))),
                        };
                        shade::pixel_over(p, instance, behind)
                    }
                    Kind::Surface | Kind::Shadow => shade::pixel(p, instance),
                };
                pack(shaded)
            };
            // Columns where the value depends on the row alone.
            let same = constant
                .filter(|_| in_constant_rows(instance, y))
                .map(|(from, to)| (from.max(area.x), to.min(area.right())))
                .filter(|(from, to)| to > from);
            let repeated = same.map(|(from, _)| value_at(from));
            // Columns an opaque surface is about to paint over.
            let covered = skip
                .filter(|skip| y >= skip.y && y < skip.bottom())
                .map(|skip| (skip.x, skip.right()));

            row.clear();
            for x in area.x..area.right() {
                let inside = |span: Option<(i32, i32)>| span.is_some_and(|(a, b)| x >= a && x < b);
                let value = if inside(covered) {
                    0
                } else if inside(same) {
                    repeated.unwrap_or(0)
                } else {
                    value_at(x)
                };
                row.push(value);
            }
            painter.over_row(area.x, y, row);
        }
    }

    /// Fill the blur buffer with the frame behind a backdrop instance.
    fn capture_behind(&mut self, painter: &Painter, instance: &Instance, area: Rect) {
        let radius = instance.extra[2];
        // Refraction reads further in; the blur needs no margin, since the
        // buffer repeats its edge and the frame's.
        let margin = instance.backdrop_margin();
        let origin = [area.x - margin, area.y - margin];
        let size = [
            (area.w + 2 * margin) as usize,
            (area.h + 2 * margin) as usize,
        ];
        let opaque = !painter.is_premultiplied();
        self.blur
            .capture(origin, size, radius, opaque, |x, y, out| {
                painter.read_row(x, y, out);
            });
    }
}

/// How far in from the edge a surface's edge effects reach: beyond this,
/// only the fill and the effects that cover the whole surface remain.
fn edge_depth(instance: &Instance) -> f32 {
    let half = ((instance.rect[2] - instance.rect[0]) / 2.0)
        .min((instance.rect[3] - instance.rect[1]) / 2.0);
    let corner = instance
        .radii
        .iter()
        .fold(0.0_f32, |most, r| most.max(*r))
        .min(half);
    let rim = if instance.edge[0] > 0.0 || instance.edge[1] > 0.0 || instance.edge[3] > 0.0 {
        instance.edge[2]
    } else {
        0.0
    };
    let border = if instance.border_color[3] > 0.0 {
        instance.border[0] * (1.0 - instance.border[1])
    } else {
        0.0
    };
    let inner = if instance.inner_color[3] > 0.0 {
        instance.inner[0].abs()
            + instance.inner[1].abs()
            + instance.inner[2]
            + instance.inner[3].max(0.0)
    } else {
        0.0
    };
    let ring = if instance.ring_color[3] > 0.0 {
        -instance.ring[0]
    } else {
        0.0
    };
    corner.max(rim).max(border).max(inner).max(ring) + 1.0
}

/// The columns `[from, to)` in which this instance's value is the same
/// along a row, or `None` if there are none worth the shortcut.
fn row_constant_columns(instance: &Instance) -> Option<(i32, i32)> {
    let depth = match instance.kind() {
        Kind::Backdrop => return None,
        // Four deviations in, the blur along x has all of the shape under
        // it: what is left depends on y alone.
        Kind::Shadow => {
            let corner = instance.radii.iter().fold(0.0_f32, |most, r| most.max(*r));
            4.0 * instance.extra[2] + corner + 1.0
        }
        Kind::Surface => {
            let varies_along_x = match instance.gradient_mode() {
                GradientMode::Solid => false,
                GradientMode::Linear => instance.gradient[1] != 0.0,
                GradientMode::Radial => true,
            };
            let per_pixel = instance.sweep_color[3] > 0.0
                || instance.ripple_color[3] > 0.0
                || instance.tone[2] > 0.0;
            if varies_along_x || per_pixel {
                return None;
            }
            edge_depth(instance)
        }
    };
    let from = (instance.rect[0] + depth).ceil() as i32;
    let to = (instance.rect[2] - depth).floor() as i32;
    (to - from >= 8).then_some((from, to))
}

/// Whether row `y` is one where [`row_constant_columns`] holds: for a
/// surface, the rows clear of its top and bottom edge effects.
fn in_constant_rows(instance: &Instance, y: i32) -> bool {
    if instance.kind() == Kind::Shadow {
        return true;
    }
    let depth = edge_depth(instance);
    let centre = y as f32 + 0.5;
    centre >= instance.rect[1] + depth && centre <= instance.rect[3] - depth
}

/// The part of a surface that is certainly opaque once drawn: its
/// rectangle, less the corners and the antialiased edge.
fn opaque_core(surface: &Instance) -> Option<Rect> {
    let count = (surface.gradient[3] as usize).clamp(1, 4);
    let solid = surface.kind() == Kind::Surface
        && surface.light[3] >= 1.0
        && surface.stops[..count].iter().all(|stop| stop[3] >= 1.0);
    if !solid {
        return None;
    }
    let corner = surface.radii.iter().fold(0.0_f32, |most, r| most.max(*r)) + 1.0;
    let left = (surface.rect[0] + corner).ceil() as i32;
    let top = (surface.rect[1] + corner).ceil() as i32;
    let right = (surface.rect[2] - corner).floor() as i32;
    let bottom = (surface.rect[3] - corner).floor() as i32;
    (right > left && bottom > top).then(|| Rect::new(left, top, right - left, bottom - top))
}

/// Premultiplied `[r, g, b, a]` floats as a premultiplied `0xAARRGGBB`
/// pixel, each channel rounded to the nearest byte and held within alpha.
pub fn pack(p: [f32; 4]) -> u32 {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    let alpha = byte(p[3]);
    if alpha == 0 {
        return 0;
    }
    let channel = |c: f32| byte(c).min(alpha);
    (alpha << 24) | (channel(p[0]) << 16) | (channel(p[1]) << 8) | channel(p[2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Argb;
    use crate::material::{Border, Shadow};
    use liminalkit_raster::WindowBuffer;

    const W: u32 = 160;
    const H: u32 = 100;

    fn frame(ground: u32) -> WindowBuffer {
        let mut buffer = WindowBuffer::new(W, H);
        Painter::new(&mut buffer).clear(ground);
        buffer
    }

    fn at(buffer: &WindowBuffer, x: u32, y: u32) -> u32 {
        buffer.pixels[(y * W + x) as usize]
    }

    /// The same instance, every pixel worked out from the specification
    /// with no shortcut.
    fn reference(ground: u32, instance: &Instance) -> WindowBuffer {
        let mut buffer = frame(ground);
        let mut painter = Painter::new(&mut buffer);
        for y in 0..H as i32 {
            let row: Vec<u32> = (0..W as i32)
                .map(|x| pack(shade::pixel([x as f32 + 0.5, y as f32 + 0.5], instance)))
                .collect();
            painter.over_row(0, y, &row);
        }
        buffer
    }

    #[test]
    fn a_plain_surface_fills_its_rectangle_and_nothing_else() {
        let mut buffer = frame(0x000000);
        let mut painter = Painter::new(&mut buffer);
        let material = SurfaceMaterial::new(Argb::rgb(0x4080C0)).rounded(8.0);
        EffectPainter::new().material(&mut painter, Rect::new(20, 20, 100, 50), &material, 1.0);
        assert_eq!(at(&buffer, 70, 45), 0x4080C0);
        assert_eq!(at(&buffer, 70, 20), 0x4080C0, "a straight edge is whole");
        assert_eq!(at(&buffer, 20, 20), 0x000000, "the corner tip is cut");
        assert_eq!(at(&buffer, 19, 45), 0x000000);
        assert_eq!(at(&buffer, 70, 70), 0x000000);
    }

    #[test]
    fn the_shortcuts_give_exactly_what_the_specification_does() {
        let rect = RectF::new(14.0, 12.0, 130.0, 70.0);
        let raised = SurfaceMaterial::new(Argb::rgb(0x3A7BD5))
            .rounded(10.0)
            .raised(1.0)
            .border(Border::new(Argb::rgb(0x1B4F9C), 1.0))
            .inset(1.0)
            .focus_ring(Argb::rgb(0x66AAFF), 1.0);
        let shadowed = SurfaceMaterial::new(Argb::WHITE)
            .rounded(6.0)
            .elevation(3.0);
        let mut drawn = 0;
        for material in [raised, shadowed] {
            for instance in material.instances(rect, 1.0).as_slice() {
                let mut buffer = frame(0xE8E8E8);
                let mut painter = Painter::new(&mut buffer);
                EffectPainter::new().paint(&mut painter, instance);
                let want = reference(0xE8E8E8, instance);
                assert!(
                    row_constant_columns(instance).is_some(),
                    "the shortcut is taken"
                );
                assert_eq!(buffer.pixels, want.pixels, "{:?}", instance.kind());
                drawn += 1;
            }
        }
        assert_eq!(drawn, 5, "three surfaces' worth: 2 + 3 instances");
    }

    #[test]
    fn a_shadow_shows_around_an_opaque_surface_and_is_skipped_under_it() {
        let material = SurfaceMaterial::new(Argb::WHITE)
            .rounded(6.0)
            .shadow(Shadow::drop(4.0, 12.0, 120));
        let rect = Rect::new(30, 20, 100, 50);
        let mut buffer = frame(0xFFFFFF);
        let mut painter = Painter::new(&mut buffer);
        EffectPainter::new().material(&mut painter, rect, &material, 1.0);
        assert_eq!(at(&buffer, 80, 45), 0xFFFFFF, "the surface");
        let below = at(&buffer, 80, 74) & 0xff;
        assert!(below < 0xF0, "shadow below the surface: {below:#x}");
        let above = at(&buffer, 80, 17) & 0xff;
        assert!(above > below, "less of it above: {above:#x} {below:#x}");
        // And the result is the same as drawing every shadow pixel.
        let mut whole = frame(0xFFFFFF);
        let mut painter = Painter::new(&mut whole);
        let mut effects = EffectPainter::new();
        let rect_f = RectF::new(30.0, 20.0, 100.0, 50.0);
        for instance in material.instances(rect_f, 1.0).as_slice() {
            effects.paint(&mut painter, instance);
        }
        assert_eq!(buffer.pixels, whole.pixels);
    }

    #[test]
    fn drawing_stays_inside_the_clip() {
        let mut buffer = frame(0x000000);
        let mut painter = Painter::new(&mut buffer);
        painter.push_clip(Rect::new(0, 0, 60, 100));
        let material = SurfaceMaterial::new(Argb::WHITE).elevation(4.0);
        EffectPainter::new().material(&mut painter, Rect::new(20, 20, 100, 50), &material, 1.0);
        painter.pop_clip();
        assert_eq!(at(&buffer, 59, 45), 0xFFFFFF);
        for y in 0..H {
            for x in 60..W {
                assert_eq!(at(&buffer, x, y), 0, "({x},{y}) is outside the clip");
            }
        }
    }

    #[test]
    fn a_translucent_surface_lands_in_a_premultiplied_buffer_with_its_alpha() {
        let mut buffer = WindowBuffer::new(W, H);
        let mut painter = Painter::new_premultiplied(&mut buffer);
        let material = SurfaceMaterial::new(Argb::WHITE.with_alpha(128));
        EffectPainter::new().material(&mut painter, Rect::new(20, 20, 100, 50), &material, 1.0);
        assert_eq!(at(&buffer, 70, 45), 0x8080_8080);
        assert_eq!(at(&buffer, 5, 5), 0, "untouched ground stays clear");
    }

    #[test]
    fn a_backdrop_blurs_what_is_behind_it_and_leaves_the_rest_sharp() {
        // Black on the left, white on the right, split at x = 80.
        let mut buffer = frame(0x000000);
        let mut painter = Painter::new(&mut buffer);
        painter.fill_rect(Rect::new(80, 0, 80, 100), 0xFFFFFF);
        let glass = SurfaceMaterial::new(Argb::WHITE.with_alpha(0)).backdrop_blur(16.0);
        EffectPainter::new().material(&mut painter, Rect::new(40, 30, 80, 40), &glass, 1.0);
        // Inside the glass the split is soft; outside it is as it was.
        let inside = |x: u32| at(&buffer, x, 50) & 0xff;
        assert!((inside(80) as i32 - 128).abs() < 24, "{}", inside(80));
        assert!(inside(74) > 0x10 && inside(74) < inside(86));
        assert_eq!(at(&buffer, 79, 10), 0x000000);
        assert_eq!(at(&buffer, 80, 10), 0xFFFFFF);
    }

    #[test]
    fn packing_rounds_and_keeps_colour_within_alpha() {
        assert_eq!(pack([0.0; 4]), 0);
        assert_eq!(pack([1.0; 4]), 0xFFFF_FFFF);
        assert_eq!(pack([0.5, 0.25, 0.0, 0.5]), 0x8080_4000);
        assert_eq!(pack([0.9, 0.0, 0.0, 0.5]), 0x8080_0000, "held to alpha");
        assert_eq!(pack([0.5, 0.5, 0.5, 0.001]), 0, "no alpha, no pixel");
    }
}
