//! The scalar specification: what one pixel of an [`Instance`] is.
//!
//! [`pixel`] is the definition. The CPU kernels call it (with shortcuts
//! that must give the same answer), and the reference shader's `lk_surface`
//! is written to it line for line. Results are premultiplied
//! `[r, g, b, a]`, each 0 to 1, sRGB-encoded, never with a colour channel
//! above its alpha.
//!
//! A surface is built up in this order: the fill (solid or a gradient, laid
//! over the blurred backdrop if there is one); the body gradient and gloss;
//! the light along the inner edge; the inner shadow; the sweep and the
//! ripple; lighten, desaturate and grain; then the border over it, the
//! focus ring over that, and opacity over everything.

use crate::instance::{GradientMode, Instance, Kind, SweepMode};
use crate::sdf::{coverage, rounded_rect_distance4, shadow};

/// Where the light comes from: above and a little to the left, as a unit
/// vector pointing from the surface toward the light.
pub const LIGHT: [f32; 2] = [-0.5, -0.866_025_4];

/// One pixel of `instance` at `p`, the pixel's centre. A backdrop instance
/// is drawn as if nothing were behind it; use [`pixel_over`] for one.
pub fn pixel(p: [f32; 2], instance: &Instance) -> [f32; 4] {
    match instance.kind() {
        Kind::Shadow => shadow_pixel(p, instance),
        Kind::Surface | Kind::Backdrop => surface(p, instance, None),
    }
}

/// One pixel of a backdrop instance, given the blurred, premultiplied
/// `behind` it: what [`backdrop_sample_at`] says to sample.
pub fn pixel_over(p: [f32; 2], instance: &Instance, behind: [f32; 4]) -> [f32; 4] {
    surface(p, instance, Some(behind))
}

/// One pixel of a shadow instance.
pub fn shadow_pixel(p: [f32; 2], instance: &Instance) -> [f32; 4] {
    let color = instance.stops[0];
    let alpha =
        color[3] * instance.light[3] * shadow(p, instance.rect, instance.radii, instance.extra[2]);
    [color[0] * alpha, color[1] * alpha, color[2] * alpha, alpha]
}

/// Where a backdrop instance samples the blurred frame for the pixel at
/// `p`: `p` itself, moved inwards near the edge by the refraction.
pub fn backdrop_sample_at(p: [f32; 2], instance: &Instance) -> [f32; 2] {
    bent(p, instance, 0.0)
}

/// Where a backdrop that disperses samples the blurred frame for the red,
/// green and blue of the pixel at `p`, or `None` for one that does not.
///
/// Glass bends blue light more than red, so along a thick edge the three
/// colours come from three places and what is behind acquires a fringe.
/// Green goes where [`backdrop_sample_at`] says; red is bent less by the
/// dispersion and blue more.
pub fn backdrop_fringe_at(p: [f32; 2], instance: &Instance) -> Option<[[f32; 2]; 3]> {
    if instance.border[3] <= 0.0 {
        return None;
    }
    Some([-1.0, 0.0, 1.0].map(|channel| bent(p, instance, channel)))
}

/// One premultiplied sample from three taken at
/// [`backdrop_fringe_at`]'s places: the red of the first, the green of the
/// second, the blue of the third. The alpha is the greatest of the three,
/// so no channel exceeds it.
pub fn fringed(samples: [[f32; 4]; 3]) -> [f32; 4] {
    let [red, green, blue] = samples;
    [red[0], green[1], blue[2], red[3].max(green[3]).max(blue[3])]
}

/// `p` moved inwards near the edge: by the refraction, and by the
/// dispersion times `channel` (-1 red, 0 green, 1 blue) on top of it.
fn bent(p: [f32; 2], instance: &Instance, channel: f32) -> [f32; 2] {
    let (bend, spread) = (instance.tone[3], instance.border[3].max(0.0));
    let reach = bend + spread;
    if reach <= 0.0 {
        return p;
    }
    let d = rounded_rect_distance4(p, instance.rect, instance.radii);
    let near = (1.0 + d / (2.0 * reach)).clamp(0.0, 1.0);
    if near <= 0.0 {
        return p;
    }
    let n = normal(p, instance);
    let by = (bend + channel * spread) * near * near;
    [p[0] - n[0] * by, p[1] - n[1] * by]
}

/// The outward unit normal of the surface's edge nearest `p`: the gradient
/// of the distance, by central differences half a pixel either way.
pub fn normal(p: [f32; 2], instance: &Instance) -> [f32; 2] {
    let at = |dx: f32, dy: f32| {
        rounded_rect_distance4([p[0] + dx, p[1] + dy], instance.rect, instance.radii)
    };
    let g = [at(0.5, 0.0) - at(-0.5, 0.0), at(0.0, 0.5) - at(0.0, -0.5)];
    let length = (g[0] * g[0] + g[1] * g[1]).sqrt();
    if length < 1e-6 {
        return [0.0, 0.0];
    }
    [g[0] / length, g[1] / length]
}

/// The fill colour at `p`, straight: the solid colour or the gradient.
pub fn fill(p: [f32; 2], instance: &Instance) -> [f32; 4] {
    let mode = instance.gradient_mode();
    if mode == GradientMode::Solid {
        return instance.stops[0];
    }
    let rect = instance.rect;
    let half = [(rect[2] - rect[0]) / 2.0, (rect[3] - rect[1]) / 2.0];
    let from_centre = [
        p[0] - (rect[0] + rect[2]) / 2.0,
        p[1] - (rect[1] + rect[3]) / 2.0,
    ];
    let t = if mode == GradientMode::Linear {
        let direction = [instance.gradient[1], instance.gradient[2]];
        let extent = 2.0 * (direction[0].abs() * half[0] + direction[1].abs() * half[1]);
        let along = from_centre[0] * direction[0] + from_centre[1] * direction[1];
        along / extent.max(1e-6) + 0.5
    } else {
        let x = from_centre[0] / half[0].max(1e-6);
        let y = from_centre[1] / half[1].max(1e-6);
        (x * x + y * y).sqrt()
    };
    gradient_at(t.clamp(0.0, 1.0), instance)
}

/// The colour `t` of the way along the instance's stops.
pub fn gradient_at(t: f32, instance: &Instance) -> [f32; 4] {
    let count = (instance.gradient[3] as usize).clamp(1, 4);
    let mut color = instance.stops[0];
    for index in 1..count {
        let (from, to) = (instance.stop_at[index - 1], instance.stop_at[index]);
        let local = ((t - from) / (to - from).max(1e-6)).clamp(0.0, 1.0);
        color = mix4(color, instance.stops[index], local);
    }
    color
}

fn surface(p: [f32; 2], i: &Instance, behind: Option<[f32; 4]>) -> [f32; 4] {
    let d = rounded_rect_distance4(p, i.rect, i.radii);
    if d > i.reach() + 0.5 {
        return [0.0; 4];
    }
    let height = (i.rect[3] - i.rect[1]).max(1e-6);
    let y = ((p[1] - i.rect[1]) / height).clamp(0.0, 1.0);
    // Down the surface as the light sees it: 0 at the lit end.
    let lit = if i.light[2] >= 0.5 { 1.0 - y } else { y };

    let filled = fill(p, i);
    let mut rgb = [filled[0], filled[1], filled[2]];
    let mut alpha = filled[3];
    if let Some(behind) = behind {
        // The fill over what is behind, both premultiplied, then back to
        // straight colour for the steps below.
        let seen = saturate(behind, i.extra[3]);
        let under = 1.0 - alpha;
        let out_alpha = alpha + seen[3] * under;
        if out_alpha > 0.0 {
            rgb = std::array::from_fn(|c| (rgb[c] * alpha + seen[c] * under) / out_alpha);
        }
        alpha = out_alpha;
    }

    // Body gradient: brighter at the lit end, darker at the other.
    if i.light[0] != 0.0 {
        let k = 1.0 + i.light[0] * (1.0 - 2.0 * lit);
        rgb = rgb.map(|c| c * k);
    }
    // Gloss: the lit half, whitened.
    if i.light[1] > 0.0 {
        rgb = toward_white(rgb, i.light[1] * (1.0 - smoothstep(0.3, 0.7, lit)));
    }

    // Light along the inner edge.
    let rim_width = i.edge[2];
    if d <= 0.0 && rim_width > 0.0 {
        let rim = (1.0 + d / rim_width).clamp(0.0, 1.0);
        if rim > 0.0 {
            rgb = toward_white(rgb, rim * (1.0 - lit) * i.edge[0]);
            let keep = 1.0 - rim * lit * i.edge[1];
            rgb = rgb.map(|c| c * keep);
            if i.edge[3] > 0.0 {
                let n = normal(p, i);
                let facing = (n[0] * LIGHT[0] + n[1] * LIGHT[1]).max(0.0);
                rgb = toward_white(rgb, rim * facing * facing * i.edge[3]);
            }
        }
    }

    // Inner shadow: the edge's own shadow, cast inwards.
    if i.inner_color[3] > 0.0 {
        let from = [p[0] - i.inner[0], p[1] - i.inner[1]];
        let depth = rounded_rect_distance4(from, i.rect, i.radii) + i.inner[3];
        let fall = (1.0 + depth / i.inner[2].max(1e-3)).clamp(0.0, 1.0);
        (rgb, alpha) = tint(rgb, alpha, i.inner_color, fall * fall);
    }

    // Sweep: a band or stripes across the surface.
    if i.sweep_color[3] > 0.0 {
        let along = i.sweep[0] * p[0] + i.sweep[1] * p[1] - i.sweep[2];
        let width = i.sweep[3].max(1e-3);
        let amount = if i.sweep_mode() == SweepMode::Stripes {
            // A stripe `width` wide, then a gap as wide; how far inside the
            // stripe this pixel is gives its edge one pixel of softness.
            let phase = along / (2.0 * width);
            let phase = phase - phase.floor();
            let inside = (0.25 - (phase - 0.25).abs()) * 2.0 * width;
            (0.5 + inside).clamp(0.0, 1.0)
        } else {
            let across = along / width;
            let bell = (1.0 - across * across).max(0.0);
            bell * bell
        };
        (rgb, alpha) = tint(rgb, alpha, i.sweep_color, amount);
    }

    // Ripple: a disc spreading from a point.
    if i.ripple_color[3] > 0.0 {
        let (dx, dy) = (p[0] - i.ripple[0], p[1] - i.ripple[1]);
        let from_centre = (dx * dx + dy * dy).sqrt();
        let amount = ((i.ripple[2] - from_centre) / i.ripple[3].max(1e-3) + 0.5).clamp(0.0, 1.0);
        (rgb, alpha) = tint(rgb, alpha, i.ripple_color, amount);
    }

    if i.tone[0] > 0.0 {
        rgb = toward_white(rgb, i.tone[0]);
    } else if i.tone[0] < 0.0 {
        let keep = (1.0 + i.tone[0]).max(0.0);
        rgb = rgb.map(|c| c * keep);
    }
    if i.tone[1] > 0.0 {
        let grey = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
        rgb = rgb.map(|c| c + (grey - c) * i.tone[1].min(1.0));
    }
    if i.tone[2] > 0.0 {
        let noise = (grain(p) - 0.5) * i.tone[2];
        rgb = rgb.map(|c| c + noise);
    }

    let alpha = alpha.clamp(0.0, 1.0) * coverage(d);
    let rgb = rgb.map(|c| c.clamp(0.0, 1.0));
    let mut out = [rgb[0] * alpha, rgb[1] * alpha, rgb[2] * alpha, alpha];

    // The border, over the fill.
    if i.border_color[3] > 0.0 && i.border[0] > 0.0 {
        let outer = i.border[0] * i.border[1];
        let inner = outer - i.border[0];
        let band = (coverage(d - outer) - coverage(d - inner)).max(0.0);
        let k = 1.0 + i.border[2] * (1.0 - 2.0 * y);
        let color = [
            (i.border_color[0] * k).clamp(0.0, 1.0),
            (i.border_color[1] * k).clamp(0.0, 1.0),
            (i.border_color[2] * k).clamp(0.0, 1.0),
            i.border_color[3],
        ];
        out = over(color, band, out);
    }

    // The focus ring, over everything.
    if i.ring_color[3] > 0.0 && i.ring[1] > 0.0 {
        let band = (coverage(d - i.ring[0] - i.ring[1]) - coverage(d - i.ring[0])).max(0.0);
        out = over(i.ring_color, band, out);
    }

    out.map(|c| c * i.light[3])
}

/// `color` at `amount` of its alpha, over premultiplied `under`.
fn over(color: [f32; 4], amount: f32, under: [f32; 4]) -> [f32; 4] {
    let alpha = color[3] * amount;
    let keep = 1.0 - alpha;
    [
        color[0] * alpha + under[0] * keep,
        color[1] * alpha + under[1] * keep,
        color[2] * alpha + under[2] * keep,
        alpha + under[3] * keep,
    ]
}

/// Move straight `rgb` toward `color` by `amount` of its alpha, and let it
/// fill in where the surface was translucent.
fn tint(rgb: [f32; 3], alpha: f32, color: [f32; 4], amount: f32) -> ([f32; 3], f32) {
    let by = (color[3] * amount).clamp(0.0, 1.0);
    let mixed = std::array::from_fn(|c| rgb[c] + (color[c] - rgb[c]) * by);
    (mixed, alpha + (1.0 - alpha) * by)
}

fn toward_white(rgb: [f32; 3], amount: f32) -> [f32; 3] {
    rgb.map(|c| c + (1.0 - c) * amount)
}

fn mix4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t)
}

/// Hermite interpolation: 0 at or below `from`, 1 at or above `to`.
pub fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Scale the saturation of a premultiplied colour: 0 is grey, 1 unchanged.
/// Channels stay within the colour's alpha.
pub fn saturate(color: [f32; 4], saturation: f32) -> [f32; 4] {
    if saturation == 1.0 {
        return color;
    }
    let grey = 0.299 * color[0] + 0.587 * color[1] + 0.114 * color[2];
    // A blurred sample of clear ground can come back a hair below zero,
    // and `clamp` panics on an upper bound under its lower one.
    let top = color[3].max(0.0);
    let channel = |c: f32| (grey + (c - grey) * saturation).clamp(0.0, top);
    [
        channel(color[0]),
        channel(color[1]),
        channel(color[2]),
        color[3],
    ]
}

/// Noise for the pixel containing `p`, 0 to 1: the same value for the same
/// pixel on every frame and on every renderer, since it is integer
/// arithmetic on the pixel's coordinates.
pub fn grain(p: [f32; 2]) -> f32 {
    let x = p[0].floor() as i32 as u32;
    let y = p[1].floor() as i32 as u32;
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::RectF;

    const WHITE: [f32; 4] = [1.0; 4];
    const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
    const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

    fn card() -> Instance {
        Instance::surface(
            RectF::new(10.0, 10.0, 100.0, 40.0),
            8.0,
            [0.5, 0.5, 0.5, 1.0],
        )
    }

    fn close(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
    }

    #[test]
    fn a_plain_surface_is_its_colour_inside_and_nothing_outside() {
        let card = card();
        assert!(close(pixel([60.0, 30.0], &card), [0.5, 0.5, 0.5, 1.0]));
        assert_eq!(pixel([5.0, 30.0], &card), [0.0; 4]);
        // Half a pixel of the edge pixel is covered.
        let edge = pixel([60.0, 10.0], &card);
        assert!(close(edge, [0.25, 0.25, 0.25, 0.5]), "{edge:?}");
    }

    #[test]
    fn no_channel_exceeds_alpha_whatever_is_switched_on() {
        let busy = Instance {
            edge: [0.6, 0.4, 3.0, 0.8],
            light: [0.2, 0.3, 0.0, 0.7],
            tone: [0.2, 0.3, 0.2, 0.0],
            border_color: [0.9, 0.9, 1.0, 0.8],
            border: [2.0, 0.5, 0.3, 0.0],
            inner_color: [0.0, 0.0, 0.0, 0.5],
            inner: [0.0, 2.0, 4.0, 0.0],
            ring_color: [0.2, 0.4, 1.0, 0.9],
            ring: [2.0, 2.0, 0.0, 0.0],
            sweep_color: [1.0, 1.0, 1.0, 0.5],
            sweep: [1.0, 0.0, 60.0, 20.0],
            ripple_color: [1.0, 1.0, 1.0, 0.3],
            ripple: [60.0, 30.0, 15.0, 2.0],
            ..card()
        };
        for y in 0..60 {
            for x in 0..120 {
                let p = pixel([x as f32 + 0.5, y as f32 + 0.5], &busy);
                assert!(p[3] <= 0.7 + 1e-5, "opacity bounds alpha at ({x},{y})");
                for c in &p[..3] {
                    assert!(*c >= 0.0 && *c <= p[3] + 1e-5, "({x},{y}): {p:?}");
                }
            }
        }
    }

    #[test]
    fn a_linear_gradient_runs_edge_to_edge_through_its_stops() {
        let card = card().with_gradient(GradientMode::Linear, [1.0, 0.0], &[RED, WHITE, BLUE]);
        assert!(close(fill([10.0, 30.0], &card), RED));
        assert!(close(fill([60.0, 30.0], &card), WHITE));
        assert!(close(fill([110.0, 30.0], &card), BLUE));
        let quarter = fill([35.0, 30.0], &card);
        assert!(close(quarter, [1.0, 0.5, 0.5, 1.0]), "{quarter:?}");
        // A diagonal reaches its ends at opposite corners.
        let diagonal = card.with_gradient(GradientMode::Linear, [1.0, 1.0], &[RED, BLUE]);
        assert!(close(fill([10.0, 10.0], &diagonal), RED));
        assert!(close(fill([110.0, 50.0], &diagonal), BLUE));
    }

    #[test]
    fn a_radial_gradient_starts_at_the_centre() {
        let card = card().with_gradient(GradientMode::Radial, [0.0, 0.0], &[WHITE, BLUE]);
        assert!(close(fill([60.0, 30.0], &card), WHITE));
        assert!(close(fill([110.0, 30.0], &card), BLUE));
        assert!(close(fill([60.0, 50.0], &card), BLUE));
    }

    #[test]
    fn a_raised_surface_is_lighter_above_and_a_sunk_one_below() {
        let raised = Instance {
            light: [0.1, 0.0, 0.0, 1.0],
            ..card()
        };
        let top = pixel([60.0, 14.0], &raised)[0];
        let bottom = pixel([60.0, 46.0], &raised)[0];
        assert!(top > 0.5 && bottom < 0.5, "{top} {bottom}");
        let sunk = Instance {
            light: [0.1, 0.0, 1.0, 1.0],
            ..card()
        };
        assert!(pixel([60.0, 14.0], &sunk)[0] < pixel([60.0, 46.0], &sunk)[0]);
    }

    #[test]
    fn the_rim_is_lit_on_top_shaded_below_and_only_near_the_edge() {
        let lit = Instance {
            edge: [0.5, 0.5, 2.0, 0.0],
            ..card()
        };
        let plain = card();
        assert!(pixel([60.0, 10.8], &lit)[0] > pixel([60.0, 10.8], &plain)[0] + 0.05);
        assert!(pixel([60.0, 49.2], &lit)[0] < pixel([60.0, 49.2], &plain)[0] - 0.05);
        assert!(close(
            pixel([60.0, 30.0], &lit),
            pixel([60.0, 30.0], &plain)
        ));
    }

    #[test]
    fn the_specular_edge_shows_where_the_edge_faces_the_light() {
        let shiny = Instance {
            edge: [0.0, 0.0, 3.0, 1.0],
            ..card()
        };
        let top = pixel([60.0, 10.8], &shiny)[0];
        let bottom = pixel([60.0, 49.2], &shiny)[0];
        assert!(top > 0.6, "the top edge faces the light: {top}");
        assert!((bottom - 0.5).abs() < 1e-3, "the bottom does not: {bottom}");
        assert_eq!(normal([60.0, 10.8], &shiny), [0.0, -1.0]);
    }

    #[test]
    fn a_border_sits_where_its_alignment_puts_it() {
        let bordered = |align: f32| Instance {
            border_color: BLUE,
            border: [2.0, align, 0.0, 0.0],
            ..card()
        };
        // One pixel outside the top edge, and one inside it.
        let (outside, inside) = ([60.0, 9.0], [60.0, 11.0]);
        assert_eq!(pixel(outside, &bordered(0.0)), [0.0; 4]);
        assert!(close(pixel(inside, &bordered(0.0)), BLUE));
        assert!(close(pixel(outside, &bordered(1.0)), BLUE));
        assert!(close(pixel(inside, &bordered(1.0)), [0.5, 0.5, 0.5, 1.0]));
        // Three pixels in, the inner border has ended.
        assert!(close(
            pixel([60.0, 13.0], &bordered(0.0)),
            [0.5, 0.5, 0.5, 1.0]
        ));
    }

    #[test]
    fn a_focus_ring_stands_off_the_edge() {
        let ringed = Instance {
            ring_color: BLUE,
            ring: [2.0, 2.0, 0.0, 0.0],
            ..card()
        };
        assert_eq!(pixel([60.0, 9.0], &ringed), [0.0; 4], "the gap");
        assert!(close(pixel([60.0, 7.0], &ringed), BLUE), "the ring");
        assert_eq!(pixel([60.0, 4.0], &ringed), [0.0; 4], "beyond it");
    }

    #[test]
    fn an_inner_shadow_darkens_the_edge_it_is_cast_from() {
        let inset = Instance {
            inner_color: [0.0, 0.0, 0.0, 0.5],
            inner: [0.0, 2.0, 4.0, 0.0],
            ..card()
        };
        let top = pixel([60.0, 11.0], &inset)[0];
        let bottom = pixel([60.0, 48.0], &inset)[0];
        assert!(top < 0.4, "{top}");
        assert!((bottom - 0.5).abs() < 1e-3, "{bottom}");
    }

    #[test]
    fn stripes_alternate_and_a_band_peaks_on_its_line() {
        let striped = Instance {
            sweep_color: WHITE,
            sweep: [1.0, 0.0, 0.0, 10.0],
            extra: [0.0, 1.0, 0.0, 1.0],
            ..card()
        };
        assert!(close(pixel([25.0, 30.0], &striped), WHITE), "in a stripe");
        assert!(close(pixel([35.0, 30.0], &striped), [0.5, 0.5, 0.5, 1.0]));
        let band = Instance {
            sweep_color: WHITE,
            sweep: [1.0, 0.0, 60.0, 10.0],
            ..card()
        };
        assert!(close(pixel([60.0, 30.0], &band), WHITE));
        assert!(close(pixel([75.0, 30.0], &band), [0.5, 0.5, 0.5, 1.0]));
    }

    #[test]
    fn a_ripple_stays_inside_the_surface() {
        let rippled = Instance {
            ripple_color: WHITE,
            ripple: [12.0, 12.0, 30.0, 1.0],
            ..card()
        };
        assert!(close(pixel([20.0, 20.0], &rippled), WHITE));
        assert_eq!(pixel([5.0, 5.0], &rippled), [0.0; 4]);
    }

    #[test]
    fn tone_lightens_darkens_and_greys() {
        let toned = |tone: [f32; 4]| Instance {
            tone,
            stops: [[1.0, 0.0, 0.0, 1.0]; 4],
            ..card()
        };
        let at = [60.0, 30.0];
        assert!(close(
            pixel(at, &toned([0.5, 0.0, 0.0, 0.0])),
            [1.0, 0.5, 0.5, 1.0]
        ));
        assert!(close(
            pixel(at, &toned([-0.5, 0.0, 0.0, 0.0])),
            [0.5, 0.0, 0.0, 1.0]
        ));
        let grey = pixel(at, &toned([0.0, 1.0, 0.0, 0.0]));
        assert!(close(grey, [0.299, 0.299, 0.299, 1.0]), "{grey:?}");
    }

    #[test]
    fn grain_is_steady_per_pixel_and_spread_out() {
        assert_eq!(grain([3.2, 7.9]), grain([3.7, 7.1]));
        let mut sum = 0.0;
        for y in 0..64 {
            for x in 0..64 {
                let value = grain([x as f32, y as f32]);
                assert!((0.0..1.0).contains(&value));
                sum += value;
            }
        }
        let mean = sum / 4096.0;
        assert!((mean - 0.5).abs() < 0.02, "{mean}");
    }

    #[test]
    fn a_backdrop_shows_what_is_behind_through_a_translucent_fill() {
        let glass = Instance {
            stops: [[1.0, 1.0, 1.0, 0.5]; 4],
            ..card()
        }
        .with_backdrop(8.0, 1.0);
        let behind = [0.0, 0.0, 1.0, 1.0];
        let seen = pixel_over([60.0, 30.0], &glass, behind);
        assert!(close(seen, [0.5, 0.5, 1.0, 1.0]), "{seen:?}");
        // With nothing behind, it is the translucent fill alone.
        let alone = pixel_over([60.0, 30.0], &glass, [0.0; 4]);
        assert!(close(alone, [0.5, 0.5, 0.5, 0.5]), "{alone:?}");
        // Saturation 0 greys what is behind before the fill goes over it.
        let grey = pixel_over([60.0, 30.0], &glass.with_backdrop(8.0, 0.0), behind);
        assert!((grey[0] - grey[2]).abs() < 0.5 && grey[0] > 0.5, "{grey:?}");
    }

    #[test]
    fn refraction_samples_further_in_near_the_edge_only() {
        let lens = Instance {
            tone: [0.0, 0.0, 0.0, 6.0],
            ..card()
        }
        .with_backdrop(4.0, 1.0);
        assert_eq!(backdrop_sample_at([60.0, 30.0], &lens), [60.0, 30.0]);
        let near_top = backdrop_sample_at([60.0, 11.0], &lens);
        assert!(near_top[1] > 14.0 && near_top[0] == 60.0, "{near_top:?}");
    }

    #[test]
    fn dispersion_bends_blue_further_than_red_and_only_near_the_edge() {
        let lens = Instance {
            tone: [0.0, 0.0, 0.0, 6.0],
            ..card()
        }
        .with_backdrop(4.0, 1.0);
        assert_eq!(
            backdrop_fringe_at([60.0, 11.0], &lens),
            None,
            "none asked for"
        );
        let prism = Instance {
            border: [0.0, 0.0, 0.0, 2.0],
            ..lens
        };
        let [red, green, blue] = backdrop_fringe_at([60.0, 11.0], &prism).unwrap();
        // Near the top edge all three move down, blue the furthest.
        assert!(
            red[1] < green[1] && green[1] < blue[1],
            "{red:?} {green:?} {blue:?}"
        );
        assert_eq!(green, backdrop_sample_at([60.0, 11.0], &prism));
        let middle = backdrop_fringe_at([60.0, 30.0], &prism).unwrap();
        assert_eq!(middle, [[60.0, 30.0]; 3], "flat in the middle");
        assert_eq!(prism.backdrop_margin(), 9);
        // Each colour is taken from its own sample.
        let picked = fringed([
            [0.1, 0.9, 0.9, 0.5],
            [0.9, 0.2, 0.9, 1.0],
            [0.9, 0.9, 0.3, 0.7],
        ]);
        assert_eq!(picked, [0.1, 0.2, 0.3, 1.0]);
    }

    #[test]
    fn a_shadow_pixel_is_its_colour_at_the_shadow_s_strength() {
        let shadow = Instance::shadow(
            RectF::new(10.0, 10.0, 100.0, 40.0),
            [8.0; 4],
            [0.0, 0.0, 0.0, 0.4],
            4.0,
        );
        let centre = pixel([60.0, 30.0], &shadow);
        assert!(
            (centre[3] - 0.4).abs() < 0.01 && centre[0] == 0.0,
            "{centre:?}"
        );
        assert!(pixel([60.0, 2.0], &shadow)[3] < 0.05);
    }
}
