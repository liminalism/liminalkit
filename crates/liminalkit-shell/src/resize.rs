//! TemplarOS-style corner selection shared by desktop and in-app hosts.

use liminalkit_raster::Rect;

/// Logical width of the resize band before conversion to device pixels.
pub const RESIZE_MARGIN: i32 = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResizeCorner {
    NorthWest,
    NorthEast,
    SouthWest,
    SouthEast,
}

impl ResizeCorner {
    /// Select by quadrant. The exact midpoint goes east and south.
    /// Coordinates and rectangle must use the same units.
    pub fn at(rect: Rect, x: i32, y: i32) -> Self {
        let left = i64::from(x) < i64::from(rect.x) + i64::from(rect.w / 2);
        let top = i64::from(y) < i64::from(rect.y) + i64::from(rect.h / 2);
        match (left, top) {
            (true, true) => Self::NorthWest,
            (false, true) => Self::NorthEast,
            (true, false) => Self::SouthWest,
            (false, false) => Self::SouthEast,
        }
    }

    /// Select a corner in the band strictly outside the rectangle.
    pub fn exterior(rect: Rect, x: i32, y: i32, margin: i32) -> Option<Self> {
        let (left, top, right, bottom) = bounds(rect)?;
        let (px, py, band) = (i64::from(x), i64::from(y), i64::from(margin));
        let near = px >= left - band && px < right + band && py >= top - band && py < bottom + band;
        let inside = px >= left && px < right && py >= top && py < bottom;
        (near && !inside).then(|| Self::at(rect, x, y))
    }

    /// Select a corner just inside the rectangle when the host only receives
    /// pointer events within its client area.
    pub fn interior(rect: Rect, x: i32, y: i32, margin: i32) -> Option<Self> {
        let (left, top, right, bottom) = bounds(rect)?;
        let (px, py, band) = (i64::from(x), i64::from(y), i64::from(margin));
        let inside = px >= left && px < right && py >= top && py < bottom;
        let near =
            px - left < band || right - 1 - px < band || py - top < band || bottom - 1 - py < band;
        (inside && near).then(|| Self::at(rect, x, y))
    }

    /// Compute the proposed rectangle from the press rectangle and total
    /// pointer displacement, keeping the opposite corner stationary even when
    /// clamped to `(min_w, min_h)`.
    pub fn resize_rect(self, start: Rect, dx: i32, dy: i32, min_w: i32, min_h: i32) -> Rect {
        let min_w = i64::from(min_w.max(1));
        let min_h = i64::from(min_h.max(1));
        let start_x = i64::from(start.x);
        let start_y = i64::from(start.y);
        let start_w = i64::from(start.w.max(1));
        let start_h = i64::from(start.h.max(1));
        let right = start_x + start_w;
        let bottom = start_y + start_h;

        let (x, w) = match self {
            Self::NorthWest | Self::SouthWest => {
                let x = (start_x + i64::from(dx)).min(right - min_w);
                (x, right - x)
            }
            Self::NorthEast | Self::SouthEast => (start_x, (start_w + i64::from(dx)).max(min_w)),
        };
        let (y, h) = match self {
            Self::NorthWest | Self::NorthEast => {
                let y = (start_y + i64::from(dy)).min(bottom - min_h);
                (y, bottom - y)
            }
            Self::SouthWest | Self::SouthEast => (start_y, (start_h + i64::from(dy)).max(min_h)),
        };
        Rect::new(x as i32, y as i32, w as i32, h as i32)
    }
}

fn bounds(rect: Rect) -> Option<(i64, i64, i64, i64)> {
    let (left, top) = (i64::from(rect.x), i64::from(rect.y));
    (rect.w > 0 && rect.h > 0).then_some((
        left,
        top,
        left + i64::from(rect.w),
        top + i64::from(rect.h),
    ))
}

#[cfg(test)]
mod tests {
    use super::ResizeCorner::*;
    use super::*;
    use crate::Scale;

    #[test]
    fn all_half_sides_and_midpoints() {
        let rect = Rect::new(-100, -80, 401, 301);
        for (outside, inside, corner) in [
            ((99, -88), (99, -80), NorthWest),
            ((100, -88), (100, -80), NorthEast),
            ((99, 228), (99, 220), SouthWest),
            ((100, 228), (100, 220), SouthEast),
            ((-108, 69), (-100, 69), NorthWest),
            ((-108, 70), (-100, 70), SouthWest),
            ((308, 69), (300, 69), NorthEast),
            ((308, 70), (300, 70), SouthEast),
        ] {
            assert_eq!(
                ResizeCorner::exterior(rect, outside.0, outside.1, 8),
                Some(corner)
            );
            assert_eq!(
                ResizeCorner::interior(rect, inside.0, inside.1, 8),
                Some(corner)
            );
            assert_eq!(ResizeCorner::exterior(rect, inside.0, inside.1, 8), None);
        }
        assert_eq!(ResizeCorner::exterior(rect, -109, 70, 8), None);
        assert_eq!(ResizeCorner::exterior(rect, 309, 70, 8), None);
        assert_eq!(ResizeCorner::interior(rect, 100, 70, 8), None);
    }

    #[test]
    fn documented_example_and_anchored_min_clamp() {
        // Client x = 100..499, y = 80..379; midpoint at (300, 230).
        let client = Rect::new(100, 80, 400, 300);
        assert_eq!(ResizeCorner::exterior(client, 97, 229, 8), Some(NorthWest));
        assert_eq!(ResizeCorner::exterior(client, 97, 230, 8), Some(SouthWest));

        let dragged = NorthWest.resize_rect(client, -40, -20, 120, 80);
        assert_eq!(dragged, Rect::new(60, 60, 440, 320));
        assert_eq!((dragged.right(), dragged.bottom()), (500, 380));

        // Pushing past the minimum clamps the moving edges and preserves the anchor.
        let clamped_nw = NorthWest.resize_rect(client, 500, 500, 120, 80);
        assert_eq!(clamped_nw, Rect::new(380, 300, 120, 80));
        assert_eq!((clamped_nw.right(), clamped_nw.bottom()), (500, 380));

        let clamped_ne = NorthEast.resize_rect(client, -500, 500, 120, 80);
        assert_eq!(clamped_ne, Rect::new(100, 300, 120, 80));
        assert_eq!((clamped_ne.x, clamped_ne.bottom()), (100, 380));

        let clamped_sw = SouthWest.resize_rect(client, 500, -500, 120, 80);
        assert_eq!(clamped_sw, Rect::new(380, 80, 120, 80));
        assert_eq!((clamped_sw.right(), clamped_sw.y), (500, 80));

        let clamped_se = SouthEast.resize_rect(client, -500, -500, 120, 80);
        assert_eq!(clamped_se, Rect::new(100, 80, 120, 80));
        assert_eq!((clamped_se.x, clamped_se.y), (100, 80));
    }

    #[test]
    fn exterior_corners_tiny_clients_and_zero_margin() {
        let rect = Rect::new(100, 80, 400, 300);
        // Four exterior corner squares at the outermost pixel of the 8px band.
        for (x, y, expected) in [
            (92, 72, NorthWest),
            (507, 72, NorthEast),
            (92, 387, SouthWest),
            (507, 387, SouthEast),
        ] {
            assert_eq!(ResizeCorner::exterior(rect, x, y, 8), Some(expected));
        }
        // One pixel past each corner is outside the band.
        for (x, y) in [(91, 72), (508, 72), (92, 388), (508, 388)] {
            assert_eq!(ResizeCorner::exterior(rect, x, y, 8), None);
        }
        // Zero/negative margin selects nothing.
        assert_eq!(ResizeCorner::exterior(rect, 99, 80, 0), None);
        assert_eq!(ResizeCorner::interior(rect, 100, 80, 0), None);

        // Tiny and odd-sized clients: 1x1, 2x2, 3x3.
        let one = Rect::new(10, 20, 1, 1);
        assert_eq!(ResizeCorner::exterior(one, 9, 19, 8), Some(NorthWest));
        assert_eq!(ResizeCorner::exterior(one, 10, 19, 8), Some(NorthEast));
        assert_eq!(ResizeCorner::exterior(one, 9, 20, 8), Some(SouthWest));
        assert_eq!(ResizeCorner::exterior(one, 11, 20, 8), Some(SouthEast));
        assert_eq!(ResizeCorner::interior(one, 10, 20, 8), Some(SouthEast));

        let two = Rect::new(10, 20, 2, 2);
        assert_eq!(ResizeCorner::interior(two, 10, 20, 8), Some(NorthWest));
        assert_eq!(ResizeCorner::interior(two, 11, 20, 8), Some(NorthEast));
        assert_eq!(ResizeCorner::interior(two, 10, 21, 8), Some(SouthWest));
        assert_eq!(ResizeCorner::interior(two, 11, 21, 8), Some(SouthEast));

        let three = Rect::new(10, 20, 3, 3);
        assert_eq!(ResizeCorner::interior(three, 10, 20, 1), Some(NorthWest));
        assert_eq!(ResizeCorner::interior(three, 11, 21, 1), None);
        assert_eq!(ResizeCorner::interior(three, 12, 22, 1), Some(SouthEast));
    }

    #[test]
    fn scaled_bands_and_monitor_seam() {
        // 100%, 125% and 200% scale factors map 8 logical px to 8, 10 and 16 px.
        for (factor, expected_band) in [(1.0_f32, 8), (1.25_f32, 10), (2.0_f32, 16)] {
            let band = Scale(factor).px(RESIZE_MARGIN);
            assert_eq!(band, expected_band);
            let rect = Rect::new(-160, 40, 320, 200); // straddles x = 0 monitor seam
            assert_eq!(
                ResizeCorner::exterior(rect, -160 - band, 139, band),
                Some(NorthWest)
            );
            assert_eq!(
                ResizeCorner::exterior(rect, -160 - band - 1, 139, band),
                None
            );
            assert_eq!(
                ResizeCorner::exterior(rect, -1, 40 - band, band),
                Some(NorthWest)
            );
            assert_eq!(
                ResizeCorner::exterior(rect, 0, 40 - band, band),
                Some(NorthEast)
            );
            assert_eq!(
                ResizeCorner::exterior(rect, 160 + band - 1, 140, band),
                Some(SouthEast)
            );
            assert_eq!(ResizeCorner::exterior(rect, 160 + band, 140, band), None);
        }

        // Window flush against the monitor seam at x = 0 on the right monitor;
        // its left exterior band reaches into the left monitor (negative x).
        let flush = Rect::new(0, 100, 400, 300);
        assert_eq!(ResizeCorner::exterior(flush, -1, 249, 8), Some(NorthWest));
        assert_eq!(ResizeCorner::exterior(flush, -8, 250, 8), Some(SouthWest));
        assert_eq!(ResizeCorner::exterior(flush, -9, 250, 8), None);
    }
}
