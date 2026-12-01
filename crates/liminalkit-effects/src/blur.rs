//! A blurred, shrunken copy of part of a frame: what a backdrop looks
//! through.
//!
//! Blurring at full size costs in proportion to the area times the radius.
//! A [`BlurBuffer`] instead averages the region down by a whole factor,
//! runs three box blurs over the small copy (which together are within a
//! few percent of a Gaussian), and is then read back with linear
//! interpolation. A wide blur hides the shrinking, so the wider the blur
//! the smaller the copy.

/// Passes of box blur: three is the usual stand-in for a Gaussian.
const PASSES: usize = 3;

/// A blurred copy of a region of a frame, at reduced size. Reuse one
/// between frames: it keeps its allocations.
#[derive(Clone, Debug, Default)]
pub struct BlurBuffer {
    /// Premultiplied `[r, g, b, a]` per cell, row-major.
    cells: Vec<[f32; 4]>,
    scratch: Vec<[f32; 4]>,
    width: usize,
    height: usize,
    /// Frame pixels per cell, along each axis.
    factor: usize,
    /// The frame pixel at the region's top-left corner.
    origin: [i32; 2],
}

/// How much to shrink by for a blur of `radius` pixels: 1 for a slight
/// blur, up to 8 for a wide one.
pub fn factor_for(radius: f32) -> usize {
    match radius {
        r if r < 4.0 => 1,
        r if r < 10.0 => 2,
        r if r < 24.0 => 4,
        _ => 8,
    }
}

/// The half-width, in cells, of each box pass that together blur by a
/// Gaussian of standard deviation `sigma` cells.
pub fn box_radius(sigma: f32) -> usize {
    // Three boxes of width w have variance 3 (w² − 1) / 12.
    let width = (4.0 * sigma * sigma + 1.0).sqrt();
    ((width - 1.0) / 2.0).round().max(0.0) as usize
}

impl BlurBuffer {
    /// An empty buffer.
    pub fn new() -> BlurBuffer {
        BlurBuffer::default()
    }

    /// Fill from a region of a frame, and blur it by `radius` frame pixels
    /// (a CSS blur radius: twice the standard deviation).
    ///
    /// The region starts at `origin` and is `size` frame pixels; `read`
    /// copies one row of it, given the frame's x, y and a slice to fill with
    /// `0xAARRGGBB` pixels. With `opaque` the top byte is ignored and every
    /// pixel counts as opaque: an XRGB frame.
    pub fn capture(
        &mut self,
        origin: [i32; 2],
        size: [usize; 2],
        radius: f32,
        opaque: bool,
        mut read: impl FnMut(i32, i32, &mut [u32]),
    ) {
        let factor = factor_for(radius);
        self.factor = factor;
        self.origin = origin;
        self.width = size[0].div_ceil(factor);
        self.height = size[1].div_ceil(factor);
        self.cells.clear();
        self.cells.resize(self.width * self.height, [0.0; 4]);
        if self.cells.is_empty() {
            return;
        }
        // Whole cells: the last row and column read past the region, where
        // `read` repeats the frame's edge.
        let mut row = vec![0_u32; self.width * factor];
        for cell_y in 0..self.height {
            let cells = &mut self.cells[cell_y * self.width..][..self.width];
            for sub in 0..factor {
                let y = origin[1] + (cell_y * factor + sub) as i32;
                read(origin[0], y, &mut row);
                for (cell, pixels) in cells.iter_mut().zip(row.chunks_exact(factor)) {
                    for &pixel in pixels {
                        add(cell, unpack(pixel, opaque));
                    }
                }
            }
            let weight = 1.0 / (factor * factor) as f32;
            for cell in cells.iter_mut() {
                *cell = cell.map(|c| c * weight);
            }
        }
        let sigma = radius / 2.0 / factor as f32;
        let reach = box_radius(sigma);
        if reach > 0 {
            for _ in 0..PASSES {
                self.box_pass(reach);
            }
        }
    }

    /// One box blur, along x then along y, of half-width `reach` cells.
    fn box_pass(&mut self, reach: usize) {
        let (width, height) = (self.width, self.height);
        self.scratch.clear();
        self.scratch.resize(width * height, [0.0; 4]);
        for y in 0..height {
            let from = &self.cells[y * width..][..width];
            let to = &mut self.scratch[y * width..][..width];
            box_line(|i| from[i], |i, value| to[i] = value, width, reach);
        }
        for x in 0..width {
            let (from, to) = (&self.scratch, &mut self.cells);
            box_line(
                |i| from[i * width + x],
                |i, value| to[i * width + x] = value,
                height,
                reach,
            );
        }
    }

    /// The blurred frame at frame position `p`, premultiplied: the four
    /// nearest cells, weighted. Outside the region it repeats the edge.
    pub fn sample(&self, p: [f32; 2]) -> [f32; 4] {
        if self.cells.is_empty() {
            return [0.0; 4];
        }
        let factor = self.factor as f32;
        // A cell's centre is at half a cell.
        let x = (p[0] - self.origin[0] as f32) / factor - 0.5;
        let y = (p[1] - self.origin[1] as f32) / factor - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let cell = |dx: i64, dy: i64| {
            let column = (x0 as i64 + dx).clamp(0, self.width as i64 - 1) as usize;
            let row = (y0 as i64 + dy).clamp(0, self.height as i64 - 1) as usize;
            self.cells[row * self.width + column]
        };
        let (a, b, c, d) = (cell(0, 0), cell(1, 0), cell(0, 1), cell(1, 1));
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            let bottom = c[i] + (d[i] - c[i]) * fx;
            top + (bottom - top) * fy
        })
    }

    /// Frame pixels per cell.
    pub fn factor(&self) -> usize {
        self.factor
    }
}

/// A box blur of half-width `reach` along one line of `len` cells, with the
/// ends repeated: a running sum, so the cost does not grow with `reach`.
fn box_line(
    get: impl Fn(usize) -> [f32; 4],
    mut set: impl FnMut(usize, [f32; 4]),
    len: usize,
    reach: usize,
) {
    if len == 0 {
        return;
    }
    let at = |index: isize| get(index.clamp(0, len as isize - 1) as usize);
    let reach = reach as isize;
    let weight = 1.0 / (2 * reach + 1) as f32;
    let mut sum = [0.0_f32; 4];
    for index in -reach..=reach {
        add(&mut sum, at(index));
    }
    for index in 0..len as isize {
        set(index as usize, sum.map(|c| c * weight));
        let (leaving, entering) = (at(index - reach), at(index + reach + 1));
        for channel in 0..4 {
            sum[channel] += entering[channel] - leaving[channel];
        }
    }
}

fn add(to: &mut [f32; 4], value: [f32; 4]) {
    for (to, value) in to.iter_mut().zip(value) {
        *to += value;
    }
}

/// A stored pixel as premultiplied `[r, g, b, a]`, each 0 to 1.
fn unpack(pixel: u32, opaque: bool) -> [f32; 4] {
    let channel = |shift: u32| ((pixel >> shift) & 0xff) as f32 / 255.0;
    let alpha = if opaque { 1.0 } else { channel(24) };
    [channel(16), channel(8), channel(0), alpha]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame that is white right of `edge` and black left of it.
    fn step(edge: i32) -> impl FnMut(i32, i32, &mut [u32]) {
        move |x, _, out| {
            for (i, out) in out.iter_mut().enumerate() {
                *out = if x + i as i32 >= edge { 0xffffff } else { 0 };
            }
        }
    }

    #[test]
    fn a_flat_frame_stays_flat_at_every_factor() {
        for radius in [0.0, 3.0, 8.0, 20.0, 60.0] {
            let mut blur = BlurBuffer::new();
            blur.capture([5, 5], [40, 30], radius, true, |_, _, out| {
                out.fill(0x336699);
            });
            let got = blur.sample([20.0, 20.0]);
            let want = [0.2, 0.4, 0.6, 1.0];
            for (got, want) in got.iter().zip(want) {
                assert!((got - want).abs() < 1e-4, "radius {radius}: {got}");
            }
        }
    }

    #[test]
    fn no_radius_is_a_copy() {
        let mut blur = BlurBuffer::new();
        blur.capture([0, 0], [20, 4], 0.0, true, step(10));
        assert_eq!(blur.factor(), 1);
        assert_eq!(blur.sample([9.5, 2.0])[0], 0.0);
        assert_eq!(blur.sample([10.5, 2.0])[0], 1.0);
    }

    #[test]
    fn a_step_blurs_to_half_on_the_step_and_spreads_about_as_far_as_asked() {
        for radius in [6.0_f32, 16.0, 40.0] {
            let mut blur = BlurBuffer::new();
            blur.capture([0, 0], [400, 16], radius, true, step(200));
            let at = |x: f32| blur.sample([x, 8.0])[0];
            assert!((at(200.0) - 0.5).abs() < 0.03, "{radius}: {}", at(200.0));
            let sigma = radius / 2.0;
            // One deviation out a Gaussian step is at 0.84; allow for the
            // boxes and the shrinking.
            let one = at(200.0 + sigma);
            assert!((one - 0.84).abs() < 0.09, "radius {radius}: {one}");
            assert!(at(200.0 + 4.0 * sigma) > 0.99);
            assert!(at(200.0 - 4.0 * sigma) < 0.01);
        }
    }

    #[test]
    fn alpha_is_read_unless_the_frame_is_opaque() {
        let half = 0x8080_8080_u32;
        let mut blur = BlurBuffer::new();
        blur.capture([0, 0], [8, 8], 0.0, false, |_, _, out| out.fill(half));
        assert!((blur.sample([4.0, 4.0])[3] - 128.0 / 255.0).abs() < 1e-5);
        blur.capture([0, 0], [8, 8], 0.0, true, |_, _, out| out.fill(half));
        assert_eq!(blur.sample([4.0, 4.0])[3], 1.0);
    }

    #[test]
    fn an_empty_region_samples_as_nothing() {
        let mut blur = BlurBuffer::new();
        blur.capture([0, 0], [0, 10], 8.0, true, |_, _, _| {});
        assert_eq!(blur.sample([1.0, 1.0]), [0.0; 4]);
    }

    #[test]
    fn box_radii_follow_the_deviation() {
        assert_eq!(box_radius(0.0), 0);
        assert_eq!(box_radius(1.0), 1);
        assert_eq!(box_radius(3.0), 3);
        assert_eq!(box_radius(10.0), 10);
    }
}
