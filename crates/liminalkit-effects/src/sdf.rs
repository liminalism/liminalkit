//! Distances to rounded rectangles, and the Gaussian shadow one casts.
//!
//! Everything a surface draws is a function of how far a pixel is from the
//! surface's edge: its coverage, its border, the light along its rim, its
//! focus ring. These are those distances. A rectangle here is
//! `[left, top, right, bottom]` and a point is `[x, y]`, in device pixels.

/// Signed distance from `p` to a rounded rectangle with one corner radius:
/// negative inside. The radius is cut to half the shorter side.
pub fn rounded_rect_distance(p: [f32; 2], rect: [f32; 4], corner: f32) -> f32 {
    rounded_rect_distance4(p, rect, [corner; 4])
}

/// Signed distance from `p` to a rounded rectangle whose corners have their
/// own radii, in the order top-left, top-right, bottom-right, bottom-left:
/// negative inside. Each radius is cut to half the shorter side.
pub fn rounded_rect_distance4(p: [f32; 2], rect: [f32; 4], radii: [f32; 4]) -> f32 {
    let half = [(rect[2] - rect[0]) / 2.0, (rect[3] - rect[1]) / 2.0];
    let from_centre = [
        p[0] - (rect[0] + rect[2]) / 2.0,
        p[1] - (rect[1] + rect[3]) / 2.0,
    ];
    let corner = corner_for(from_centre, radii)
        .min(half[0])
        .min(half[1])
        .max(0.0);
    let q = [
        from_centre[0].abs() - (half[0] - corner),
        from_centre[1].abs() - (half[1] - corner),
    ];
    let outside = [q[0].max(0.0), q[1].max(0.0)];
    (outside[0] * outside[0] + outside[1] * outside[1]).sqrt() + q[0].max(q[1]).min(0.0) - corner
}

/// The radius of the corner in the quadrant `from_centre` points into.
pub fn corner_for(from_centre: [f32; 2], radii: [f32; 4]) -> f32 {
    match (from_centre[0] < 0.0, from_centre[1] < 0.0) {
        (true, true) => radii[0],
        (false, true) => radii[1],
        (false, false) => radii[2],
        (true, false) => radii[3],
    }
}

/// How much of a one-pixel-wide edge at signed distance `d` is covered: 1
/// half a pixel inside, 0 half a pixel outside.
pub fn coverage(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// The error function, to about 5e-4: enough for a shadow, whose alpha is
/// stored in a byte.
pub fn erf(x: f32) -> f32 {
    let a = x.abs();
    let poly = 1.0 + (0.278_393 + (0.230_389 + 0.078_108 * a * a) * a) * a;
    let poly = poly * poly;
    x.signum() * (1.0 - 1.0 / (poly * poly))
}

/// How many slices [`shadow`] cuts the rectangle into.
pub const SHADOW_SLICES: usize = 4;

/// The opacity, 0 to 1, of the Gaussian shadow of a rounded rectangle at
/// `p`: the rectangle blurred with a Gaussian of standard deviation `sigma`.
///
/// The blur along x has a closed form for each row of the rectangle; the
/// blur along y is summed over [`SHADOW_SLICES`] slices of that. With
/// `sigma` at or near zero this is the rectangle's own coverage.
pub fn shadow(p: [f32; 2], rect: [f32; 4], radii: [f32; 4], sigma: f32) -> f32 {
    if sigma < 0.05 {
        return coverage(rounded_rect_distance4(p, rect, radii));
    }
    let half = [(rect[2] - rect[0]) / 2.0, (rect[3] - rect[1]) / 2.0];
    if half[0] <= 0.0 || half[1] <= 0.0 {
        return 0.0;
    }
    let from_centre = [
        p[0] - (rect[0] + rect[2]) / 2.0,
        p[1] - (rect[1] + rect[3]) / 2.0,
    ];
    // The part of the kernel, centred on this pixel, that the rectangle's
    // rows can fall under: three deviations either way.
    let low = from_centre[1] - half[1];
    let high = from_centre[1] + half[1];
    let start = (-3.0 * sigma).clamp(low, high);
    let end = (3.0 * sigma).clamp(low, high);
    let step = (end - start) / SHADOW_SLICES as f32;
    let mut y = start + step * 0.5;
    let mut sum = 0.0;
    for _ in 0..SHADOW_SLICES {
        let row = [from_centre[0], from_centre[1] - y];
        sum += shadow_row(row, half, radii, sigma) * gaussian(y, sigma) * step;
        y += step;
    }
    sum.clamp(0.0, 1.0)
}

/// The Gaussian density at `x`.
fn gaussian(x: f32, sigma: f32) -> f32 {
    (-(x * x) / (2.0 * sigma * sigma)).exp() / ((std::f32::consts::TAU).sqrt() * sigma)
}

/// The blur along x of one row of the rectangle, `from_centre[1]` below its
/// centre, seen from `from_centre[0]` to the right of it.
fn shadow_row(from_centre: [f32; 2], half: [f32; 2], radii: [f32; 4], sigma: f32) -> f32 {
    let corner = corner_for(from_centre, radii)
        .min(half[0])
        .min(half[1])
        .max(0.0);
    // Where this row meets the rounded corner, the row is shorter.
    let into_corner = (half[1] - corner - from_centre[1].abs()).min(0.0);
    let reach = half[0] - corner
        + (corner * corner - into_corner * into_corner)
            .max(0.0)
            .sqrt();
    let scale = std::f32::consts::FRAC_1_SQRT_2 / sigma;
    let left = 0.5 + 0.5 * erf((from_centre[0] - reach) * scale);
    let right = 0.5 + 0.5 * erf((from_centre[0] + reach) * scale);
    right - left
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECT: [f32; 4] = [10.0, 10.0, 110.0, 60.0];

    #[test]
    fn distance_is_negative_inside_and_exact_on_straight_edges() {
        assert_eq!(rounded_rect_distance(RECT_CENTRE, RECT, 8.0), -25.0);
        assert_eq!(rounded_rect_distance([60.0, 10.0], RECT, 8.0), 0.0);
        assert_eq!(rounded_rect_distance([60.0, 4.0], RECT, 8.0), 6.0);
        assert_eq!(rounded_rect_distance([115.0, 35.0], RECT, 8.0), 5.0);
    }

    const RECT_CENTRE: [f32; 2] = [60.0, 35.0];

    #[test]
    fn each_corner_takes_its_own_radius() {
        let radii = [0.0, 20.0, 0.0, 20.0];
        // A square corner contains its own tip; a round one does not.
        let tip = |x: f32, y: f32| rounded_rect_distance4([x, y], RECT, radii);
        assert!(tip(10.5, 10.5) < 0.0, "top left is square");
        assert!(tip(109.5, 10.5) > 0.0, "top right is round");
        assert!(tip(109.5, 59.5) < 0.0, "bottom right is square");
        assert!(tip(10.5, 59.5) > 0.0, "bottom left is round");
    }

    #[test]
    fn a_radius_larger_than_the_shape_makes_a_pill() {
        let d = rounded_rect_distance([10.0, 35.0], RECT, 1000.0);
        assert!(d.abs() < 1e-4, "the end of the pill touches the rect: {d}");
        assert!(rounded_rect_distance([12.0, 12.0], RECT, 1000.0) > 0.0);
    }

    #[test]
    fn erf_is_odd_and_close() {
        for (x, want) in [(0.0, 0.0), (0.5, 0.520_5), (1.0, 0.842_7), (2.0, 0.995_3)] {
            assert!((erf(x) - want).abs() < 1e-3, "erf({x}) = {}", erf(x));
            assert!((erf(-x) + want).abs() < 1e-3);
        }
    }

    #[test]
    fn a_shadow_is_full_deep_inside_half_on_an_edge_and_gone_far_away() {
        let radii = [6.0; 4];
        let sigma = 4.0;
        assert!(shadow(RECT_CENTRE, RECT, radii, sigma) > 0.99);
        let on_edge = shadow([60.0, 10.0], RECT, radii, sigma);
        assert!((on_edge - 0.5).abs() < 0.03, "{on_edge}");
        assert!(shadow([60.0, 10.0 - 4.0 * sigma], RECT, radii, sigma) < 0.01);
    }

    #[test]
    fn a_shadow_falls_off_steadily_and_is_thinner_at_a_corner() {
        let radii = [6.0; 4];
        let mut last = 1.0;
        for step in 0..30 {
            let now = shadow([60.0, 20.0 - step as f32], RECT, radii, 5.0);
            assert!(now <= last + 1e-3, "rises at step {step}: {last} -> {now}");
            last = now;
        }
        let edge = shadow([60.0, 7.0], RECT, radii, 5.0);
        let corner = shadow([7.0, 7.0], RECT, radii, 5.0);
        assert!(corner < edge * 0.7, "corner {corner} against edge {edge}");
    }

    #[test]
    fn a_shadow_with_no_blur_is_the_shape() {
        let radii = [0.0; 4];
        assert_eq!(shadow([60.0, 35.0], RECT, radii, 0.0), 1.0);
        assert_eq!(shadow([5.0, 35.0], RECT, radii, 0.0), 0.0);
    }

    #[test]
    fn the_whole_shadow_weighs_what_the_shape_does() {
        // Blurring moves coverage around; it does not make or lose any.
        let radii = [0.0; 4];
        let mut total = 0.0;
        for y in -30..100 {
            for x in -30..150 {
                total += shadow([x as f32 + 0.5, y as f32 + 0.5], RECT, radii, 6.0);
            }
        }
        let area = 100.0 * 50.0;
        assert!((total - area).abs() / area < 0.02, "{total} against {area}");
    }
}
