//! Text drawn from its outlines on the GPU, at whatever size and angle the
//! layer ends up on screen. **EXPERIMENTAL.**
//!
//! A layer is painted once into a texture and that texture is stretched over
//! a warp mesh. That is right for panels and pictures and wrong for text: on
//! a window that curves round a planet, peels off it or is seen at an angle,
//! every glyph was rasterized for a flat pixel grid it no longer sits on, and
//! the sampler can only blur it. Here the glyphs are not in the texture at
//! all. The same mesh is drawn a second time with a shader that works out,
//! for each screen pixel, how much of it each glyph's outline covers, so the
//! text is as sharp as the screen allows wherever the layer goes.
//!
//! The method is the Slug algorithm (Eric Lengyel, "GPU-Centered Font
//! Rendering Directly from Glyph Outlines", JCGT 2017; its patent was
//! dedicated to the public domain in March 2026). A glyph is its quadratic
//! Bézier curves, exactly as the font stores them. For a pixel, a horizontal
//! and a vertical ray are cast from its centre; each curve a ray crosses adds
//! or removes coverage according to which way it crosses and how far along
//! the ray, in pixels, the crossing lies. Curves are sorted into bands so
//! that a pixel only looks at the few that can reach its rays. This file is
//! written from the published description, not from the reference shaders.
//!
//! What to expect of it, measured against the exact-area rasterizer on the
//! test face: upright and level edges match; slanted and curved edges are up
//! to about a tenth of a pixel's coverage off, because coverage is measured
//! along two rays and not as an area; a glyph's total ink is within 6% at
//! 12 px and within half a percent at 48 px. Where a ray only just touches
//! the extreme point of a curve the result steps by a visible amount across
//! a line a few hundredths of a pixel wide. A layer shrunk to less than half
//! its size loses the outermost part of each glyph's soft edge, which is cut
//! one layer pixel beyond the ink. Hinting and stem darkening do not apply.
//! It is for text that is transformed; flat text at small sizes is better
//! served by the rasterizer.
//!
//! As everywhere in this crate, nothing here talks to a GPU. A
//! [`VectorText`] is numbers: one buffer of four-float words
//! ([`VectorText::data`]) and a small uniform ([`VectorText::uniform`]).
//! [`vector_wgsl`] is the shader that reads them, and
//! [`VectorText::sample`] is that shader's fragment stage written again in
//! Rust: the specification, tested here against the CPU's exact-area
//! rasterizer, and compared on a real GPU by `liminalkit-gpu`'s tests.
//!
//! # What a host sets up
//!
//! * **Vertex and index buffers:** the layer's own warp mesh, unchanged
//!   ([`crate::gpu::VERTEX_STRIDE`], locations 0 and 1: position in device
//!   pixels, texel in layer pixels).
//! * **Bind group 0:** binding 0 the uniform ([`UNIFORM_SIZE`] bytes),
//!   binding 1 a read-only storage buffer holding [`VectorText::data`]
//!   ([`WORD_SIZE`] bytes a word).
//! * **Pipeline:** [`VERTEX_ENTRY`] with [`FRAGMENT_ENTRY`], premultiplied
//!   blending, no depth, no culling, drawn after the layer's texture.
//!
//! A host that draws a layer's text this way leaves that text out of what it
//! paints into the layer, or it is drawn twice; the CPU compositor has no
//! vector path and wants it painted.

use std::collections::HashMap;

/// One quadratic Bézier curve: start, control and end point, in the glyph's
/// design units with y up. A straight edge is a curve whose control point is
/// its midpoint.
pub type Quadratic = [f32; 6];

/// One word of the data buffer: four floats. Indices and counts are stored
/// as floats too; they stay exact far past any size this buffer reaches.
pub type Word = [f32; 4];

/// Bytes per word of [`VectorText::data`].
pub const WORD_SIZE: u64 = 16;
/// Bytes of [`VectorText::uniform`].
pub const UNIFORM_SIZE: u64 = 48;
/// The shader's entry points.
pub const VERTEX_ENTRY: &str = "vs_vector";
pub const FRAGMENT_ENTRY: &str = "fs_vector";

/// The most bands a glyph is cut into along each axis. More bands mean
/// fewer curves per pixel and a longer table; eight keeps a pixel of an
/// ordinary Latin or Thai glyph to two or three curves per ray.
const MAX_BANDS: usize = 8;
/// Layer pixels along each side of a cell of the grid that says which glyphs
/// are near a pixel.
const CELL: f32 = 32.0;

const BODY: &str = include_str!("shaders/vector_text.wgsl");

/// The shader module for vector text.
pub fn vector_wgsl() -> &'static str {
    BODY
}

/// Where one glyph's outline starts in the buffer, and its box.
#[derive(Debug, Clone, Copy)]
struct Outline {
    /// Index of the glyph's header word; `None` for a glyph with no curves.
    start: Option<u32>,
    /// `[min x, min y, max x, max y]` in design units.
    bounds: [f32; 4],
}

/// One glyph placed on the layer.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Instance {
    /// `[left, top, right, bottom]` in layer pixels, a pixel wider than the
    /// ink on every side.
    rect: [f32; 4],
    /// The pen's x and the baseline's y in layer pixels, layer pixels per
    /// design unit, and the outline's header index.
    place: [f32; 4],
    /// Premultiplied `[r, g, b, a]`.
    color: [f32; 4],
}

/// A layer's vector text: the outlines it uses and where each glyph goes.
///
/// Keep one per layer and refill it when the text changes:
/// [`clear`](Self::clear), [`push_glyph`](Self::push_glyph) (or
/// `push_layout` with the `surfaces` feature), then [`pack`](Self::pack).
/// [`revision`](Self::revision) changes exactly when the packed data does.
#[derive(Debug, Clone, Default)]
pub struct VectorText {
    /// Glyph outlines: headers, band tables and curves.
    outlines: Vec<Word>,
    known: HashMap<u64, Outline>,
    instances: Vec<Instance>,
    /// Everything, as the shader reads it; rebuilt by [`pack`](Self::pack).
    data: Vec<Word>,
    /// `[columns, rows, cell size, first cell word]`.
    grid: [f32; 4],
    /// Index of the first instance word.
    instances_start: f32,
    revision: u64,
}

impl VectorText {
    pub fn new() -> VectorText {
        VectorText::default()
    }

    /// Forget the glyphs placed, and the outlines with them.
    pub fn clear(&mut self) {
        self.outlines.clear();
        self.known.clear();
        self.instances.clear();
        self.data.clear();
        self.grid = [0.0; 4];
        self.instances_start = 0.0;
        self.revision += 1;
    }

    /// No glyph with an outline has been placed.
    pub fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }

    /// How many glyphs are placed.
    pub fn len(&self) -> usize {
        self.instances.len()
    }

    /// Changes exactly when [`data`](Self::data) does.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Place one glyph.
    ///
    /// `key` names the outline (a face and a glyph id, say); `curves` is
    /// asked for it only the first time a key is seen. `pen` is the pen's x
    /// and the baseline's y in layer pixels, `scale` layer pixels per design
    /// unit, `color` premultiplied.
    pub fn push_glyph(
        &mut self,
        key: u64,
        curves: impl FnOnce() -> Vec<Quadratic>,
        pen: [f32; 2],
        scale: f32,
        color: [f32; 4],
    ) {
        let outline = match self.known.get(&key) {
            Some(outline) => *outline,
            None => {
                let outline = append_outline(&mut self.outlines, &curves());
                self.known.insert(key, outline);
                outline
            }
        };
        let Some(start) = outline.start else {
            return;
        };
        let [min_x, min_y, max_x, max_y] = outline.bounds;
        self.instances.push(Instance {
            rect: [
                (pen[0] + min_x * scale).floor() - 1.0,
                (pen[1] - max_y * scale).floor() - 1.0,
                (pen[0] + max_x * scale).ceil() + 1.0,
                (pen[1] - min_y * scale).ceil() + 1.0,
            ],
            place: [pen[0], pen[1], scale, start as f32],
            color,
        });
        self.revision += 1;
    }

    /// Lay the buffer out for a layer `size` pixels across and down: the
    /// outlines, then the instances, then a grid of cells each listing the
    /// glyphs that reach into it. Call after the last `push_glyph`.
    pub fn pack(&mut self, size: [u32; 2]) {
        self.data.clear();
        self.data.extend_from_slice(&self.outlines);
        self.instances_start = self.data.len() as f32;
        for instance in &self.instances {
            self.data
                .extend_from_slice(&[instance.rect, instance.place, instance.color]);
        }

        let columns = ((size[0] as f32 / CELL).ceil() as usize).max(1);
        let rows = ((size[1] as f32 / CELL).ceil() as usize).max(1);
        let mut cells: Vec<Vec<f32>> = vec![Vec::new(); columns * rows];
        for (index, instance) in self.instances.iter().enumerate() {
            let cell_of =
                |edge: f32, count: usize| ((edge / CELL).floor().max(0.0) as usize).min(count - 1);
            let [left, top, right, bottom] = instance.rect;
            for row in cell_of(top, rows)..=cell_of(bottom, rows) {
                for column in cell_of(left, columns)..=cell_of(right, columns) {
                    cells[row * columns + column].push(index as f32);
                }
            }
        }
        let first_cell = self.data.len();
        self.grid = [columns as f32, rows as f32, CELL, first_cell as f32];
        let mut list = first_cell + cells.len();
        for cell in &cells {
            self.data.push([list as f32, cell.len() as f32, 0.0, 0.0]);
            list += cell.len();
        }
        for cell in &cells {
            self.data
                .extend(cell.iter().map(|&index| [index, 0.0, 0.0, 0.0]));
        }
        // A storage buffer may not be empty.
        if self.data.is_empty() {
            self.data.push([0.0; 4]);
        }
        self.revision += 1;
    }

    /// The buffer the shader reads, as [`pack`](Self::pack) left it.
    pub fn data(&self) -> &[Word] {
        &self.data
    }

    /// The uniform block for drawing onto a target `target` pixels in size
    /// at `opacity`: little-endian floats, in the shader's `Vector` order.
    pub fn uniform(&self, target: [f32; 2], opacity: f32) -> [u8; UNIFORM_SIZE as usize] {
        let values = [
            target[0],
            target[1],
            opacity.clamp(0.0, 1.0),
            self.instances_start,
            self.grid[0],
            self.grid[1],
            self.grid[2],
            self.grid[3],
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        let mut bytes = [0u8; UNIFORM_SIZE as usize];
        for (chunk, value) in bytes.chunks_exact_mut(4).zip(values) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    /// What the fragment stage returns at layer position `uv` (pixels, y
    /// down), premultiplied, before opacity.
    ///
    /// `footprint` is how many layer pixels one screen pixel spans along
    /// each layer axis: `abs(dpdx(uv)) + abs(dpdy(uv))` in the shader, and
    /// `[1.0, 1.0]` for a layer drawn flat at its own size. This is the
    /// specification the shader is held to; it reads the packed buffer word
    /// for word as the shader does.
    pub fn sample(&self, uv: [f32; 2], footprint: [f32; 2]) -> [f32; 4] {
        let data = &self.data;
        let [columns, rows, cell, first_cell] = self.grid;
        if columns < 1.0 || rows < 1.0 {
            return [0.0; 4];
        }
        let column = (uv[0] / cell).floor().clamp(0.0, columns - 1.0);
        let row = (uv[1] / cell).floor().clamp(0.0, rows - 1.0);
        let entry = data[(first_cell + row * columns + column) as usize];
        let mut out = [0.0f32; 4];
        for k in 0..entry[1] as usize {
            let index = data[entry[0] as usize + k][0];
            let at = (self.instances_start + index * 3.0) as usize;
            let (rect, place, color) = (data[at], data[at + 1], data[at + 2]);
            if uv[0] < rect[0] || uv[1] < rect[1] || uv[0] >= rect[2] || uv[1] >= rect[3] {
                continue;
            }
            let scale = place[2];
            let point = [(uv[0] - place[0]) / scale, (place[1] - uv[1]) / scale];
            let per_unit = [
                scale / footprint[0].max(1e-6),
                scale / footprint[1].max(1e-6),
            ];
            let coverage = glyph_coverage(data, place[3] as usize, point, per_unit);
            let under = 1.0 - out[3];
            for (channel, value) in out.iter_mut().zip(color) {
                *channel += value * coverage * under;
            }
        }
        out
    }
}

/// Append one glyph's header, band tables and curves; return where it starts.
///
/// Layout, from the header word `g`:
///
/// * `g`: `[min x, min y, max x, max y]`;
/// * `g + 1`: `[first horizontal band, first vertical band, bands, 0]`;
/// * a band word: `[first curve word, curves, 0, 0]`;
/// * a curve: two words, `[x0, y0, x1, y1]` and `[x2, y2, 0, 0]`.
///
/// A horizontal band lists the curves a horizontal ray through it can cross,
/// sorted by their greatest x, largest first, so that a pixel stops at the
/// first curve lying wholly to its left; a vertical band likewise by y.
/// Curves are written once per band they appear in, which keeps each band a
/// straight run of the buffer.
fn append_outline(words: &mut Vec<Word>, curves: &[Quadratic]) -> Outline {
    let Some(first) = curves.first() else {
        return Outline {
            start: None,
            bounds: [0.0; 4],
        };
    };
    let mut bounds = [first[0], first[1], first[0], first[1]];
    for curve in curves {
        for point in curve.chunks_exact(2) {
            bounds[0] = bounds[0].min(point[0]);
            bounds[1] = bounds[1].min(point[1]);
            bounds[2] = bounds[2].max(point[0]);
            bounds[3] = bounds[3].max(point[1]);
        }
    }
    let bands = (curves.len() / 2).clamp(1, MAX_BANDS);
    let start = words.len();
    words.push(bounds);
    words.push([0.0; 4]);
    let first_band = words.len();
    words.resize(first_band + 2 * bands, [0.0; 4]);

    // Axis 0: horizontal bands, cut along y (coordinate 1), sorted by x.
    for axis in 0..2 {
        let (along, across) = (1 - axis, axis);
        let low = bounds[along];
        let height = (bounds[along + 2] - low).max(1e-6);
        for band in 0..bands {
            let from = low + height * band as f32 / bands as f32;
            let to = low + height * (band + 1) as f32 / bands as f32;
            let span = |curve: &Quadratic, coordinate: usize| {
                let values = [
                    curve[coordinate],
                    curve[coordinate + 2],
                    curve[coordinate + 4],
                ];
                (
                    values.iter().cloned().fold(f32::MAX, f32::min),
                    values.iter().cloned().fold(f32::MIN, f32::max),
                )
            };
            let mut members: Vec<&Quadratic> = curves
                .iter()
                .filter(|curve| {
                    let (least, most) = span(curve, along);
                    most >= from && least <= to
                })
                .collect();
            members.sort_by(|a, b| span(b, across).1.total_cmp(&span(a, across).1));
            words[first_band + axis * bands + band] =
                [words.len() as f32, members.len() as f32, 0.0, 0.0];
            for curve in members {
                words.push([curve[0], curve[1], curve[2], curve[3]]);
                words.push([curve[4], curve[5], 0.0, 0.0]);
            }
        }
    }
    words[start + 1] = [
        first_band as f32,
        (first_band + bands) as f32,
        bands as f32,
        0.0,
    ];
    Outline {
        start: Some(start as u32),
        bounds,
    }
}

/// How much of a pixel centred at `point` (design units) the glyph whose
/// header is at `glyph` covers, with `per_unit` screen pixels to a design
/// unit along each axis.
fn glyph_coverage(data: &[Word], glyph: usize, point: [f32; 2], per_unit: [f32; 2]) -> f32 {
    let bounds = data[glyph];
    let [first_horizontal, first_vertical, bands, _] = data[glyph + 1];
    let band_of = |value: f32, low: f32, high: f32| {
        ((value - low) / (high - low).max(1e-6) * bands)
            .floor()
            .clamp(0.0, bands - 1.0)
    };
    // The horizontal ray: curves as they are.
    let band = first_horizontal + band_of(point[1], bounds[1], bounds[3]);
    let horizontal = ray_coverage(data, data[band as usize], point, per_unit[0], false);
    // The vertical ray: the same sum with the plane turned a quarter turn,
    // so that up becomes along the ray.
    let band = first_vertical + band_of(point[0], bounds[0], bounds[2]);
    let vertical = ray_coverage(data, data[band as usize], point, per_unit[1], true);
    combine(horizontal, vertical)
}

/// The two rays' answers as one coverage.
///
/// Each ray anti-aliases only edges it crosses near the pixel, and says how
/// near with its weight; where neither is near an edge both agree on inside
/// or outside, and the lesser of the two guards against a ray that grazed a
/// vertex.
fn combine(horizontal: (f32, f32), vertical: (f32, f32)) -> f32 {
    let ((x, x_weight), (y, y_weight)) = (horizontal, vertical);
    let weighted = (x * x_weight + y * y_weight).abs() / (x_weight + y_weight).max(1.0 / 65536.0);
    weighted.max(x.abs().min(y.abs())).clamp(0.0, 1.0)
}

/// One ray's winding sum over a band's curves, and its weight: how close to
/// the pixel's centre the nearest crossing was, 0 at half a pixel or more.
fn ray_coverage(
    data: &[Word],
    band: Word,
    point: [f32; 2],
    per_unit: f32,
    turned: bool,
) -> (f32, f32) {
    let (first, count) = (band[0] as usize, band[1] as usize);
    let mut coverage = 0.0f32;
    let mut weight = 0.0f32;
    for k in 0..count {
        let (a, b) = (data[first + 2 * k], data[first + 2 * k + 1]);
        // The curve relative to the pixel, the ray along +x.
        let local = |x: f32, y: f32| {
            let (x, y) = (x - point[0], y - point[1]);
            if turned {
                [y, -x]
            } else {
                [x, y]
            }
        };
        let (p0, p1, p2) = (local(a[0], a[1]), local(a[2], a[3]), local(b[0], b[1]));
        // Sorted by greatest reach along the ray: nothing further on can
        // reach the pixel either.
        if p0[0].max(p1[0]).max(p2[0]) * per_unit < -0.5 {
            break;
        }
        let (first_root, second_root) = crossings(p0[1], p1[1], p2[1]);
        if !first_root && !second_root {
            continue;
        }
        let (t1, t2) = roots(p0[1], p1[1], p2[1]);
        let along = |t: f32| {
            let quadratic = p0[0] - 2.0 * p1[0] + p2[0];
            let linear = p0[0] - p1[0];
            ((quadratic * t - 2.0 * linear) * t + p0[0]) * per_unit
        };
        if first_root {
            let x = along(t1);
            coverage += (x + 0.5).clamp(0.0, 1.0);
            weight = weight.max((1.0 - x.abs() * 2.0).clamp(0.0, 1.0));
        }
        if second_root {
            let x = along(t2);
            coverage -= (x + 0.5).clamp(0.0, 1.0);
            weight = weight.max((1.0 - x.abs() * 2.0).clamp(0.0, 1.0));
        }
    }
    (coverage, weight)
}

/// Which of a curve's two roots are real crossings of the ray's line, from
/// the signs of its three control ordinates alone: `(first, second)`.
///
/// The eight sign patterns fit in one 16-bit table, two bits each. Deciding
/// it this way, rather than by testing whether a root lies in 0..1, is what
/// makes the method robust: a root computed a hair outside the range by
/// rounding cannot be dropped or counted twice.
fn crossings(y0: f32, y1: f32, y2: f32) -> (bool, bool) {
    let shift = u32::from(y0 > 0.0) * 2 + u32::from(y1 > 0.0) * 4 + u32::from(y2 > 0.0) * 8;
    let code = (0x2E74u32 >> shift) & 3;
    (code & 1 != 0, code > 1)
}

/// Where `y(t) = 0` for the curve with control ordinates `y0, y1, y2`: the
/// roots `(b - d) / a` and `(b + d) / a` of `a t^2 - 2 b t + y0`, in that
/// order.
///
/// Computed the way that survives a nearly straight curve. The textbook
/// form subtracts two nearly equal numbers when `a` is small beside `b`,
/// and in design units (a thousand to the em) a gently bowed stem is
/// exactly that: the root came out as noise and left specks beside the
/// glyph. Here the root of larger magnitude is taken from the sum, where
/// nothing cancels, and the other from the roots' product, `y0 / a`.
fn roots(y0: f32, y1: f32, y2: f32) -> (f32, f32) {
    let a = y0 - 2.0 * y1 + y2;
    let b = y0 - y1;
    let discriminant = (b * b - a * y0).max(0.0).sqrt();
    let q = if b >= 0.0 {
        b + discriminant
    } else {
        b - discriminant
    };
    // A level curve touching the line: no crossing to place.
    if q == 0.0 {
        return (0.0, 0.0);
    }
    let from_product = y0 / q;
    // A straight edge has the one root, used for both.
    let from_sum = if a == 0.0 { from_product } else { q / a };
    if b >= 0.0 {
        (from_product, from_sum)
    } else {
        (from_sum, from_product)
    }
}

#[cfg(feature = "surfaces")]
mod layout {
    use super::VectorText;
    use crate::geom::Argb;
    use liminalkit_text::typeset::TextLayout;
    use liminalkit_text::FontSet;

    impl VectorText {
        /// Place every glyph of `layout`, its top-left at `origin` in layer
        /// pixels, in `color`.
        ///
        /// Positions are the layout's own, unrounded: there is no pixel grid
        /// to round to until the layer is on screen. Hinting and stem
        /// darkening do not apply; the outline is drawn as the font has it.
        pub fn push_layout(
            &mut self,
            fonts: &FontSet,
            layout: &TextLayout,
            origin: [f32; 2],
            color: Argb,
        ) {
            let color = color.premultiplied();
            for glyph in &layout.glyphs {
                let face = fonts.face(glyph.face);
                let scale = layout.style.size / face.units_per_em();
                let key = u64::from(glyph.face.0) << 16 | u64::from(glyph.glyph);
                self.push_glyph(
                    key,
                    || face.quadratics(glyph.glyph),
                    [
                        origin[0] + glyph.x,
                        origin[1] + glyph.baseline - glyph.rise * scale,
                    ],
                    scale,
                    color,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square from (100, 100) to (900, 900), clockwise with y up.
    fn square() -> Vec<Quadratic> {
        let corners = [
            [100.0, 100.0],
            [100.0, 900.0],
            [900.0, 900.0],
            [900.0, 100.0],
        ];
        (0..4)
            .map(|index| {
                let (a, b): ([f32; 2], [f32; 2]) = (corners[index], corners[(index + 1) % 4]);
                [
                    a[0],
                    a[1],
                    (a[0] + b[0]) / 2.0,
                    (a[1] + b[1]) / 2.0,
                    b[0],
                    b[1],
                ]
            })
            .collect()
    }

    fn one(pen: [f32; 2], scale: f32) -> VectorText {
        let mut text = VectorText::new();
        text.push_glyph(1, square, pen, scale, [1.0; 4]);
        text.pack([64, 64]);
        text
    }

    #[test]
    fn a_square_covers_its_inside_and_half_of_an_edge_pixel() {
        // 0.02 px a unit: the square is 16 px, from x 12 to 28, y 12 to 28.
        let text = one([10.0, 30.0], 0.02);
        let at = |x: f32, y: f32| text.sample([x, y], [1.0, 1.0])[3];
        assert!((at(20.5, 20.5) - 1.0).abs() < 1e-4, "inside");
        assert_eq!(at(5.5, 20.5), 0.0, "outside");
        assert_eq!(at(40.5, 40.5), 0.0, "outside the glyph's rectangle");
        // A pixel whose centre is on the edge is half covered.
        assert!((at(12.0, 20.5) - 0.5).abs() < 1e-3);
        assert!((at(20.5, 28.0) - 0.5).abs() < 1e-3);
        // A quarter of a pixel inside the edge: three quarters covered.
        assert!((at(12.25, 20.5) - 0.75).abs() < 1e-3);
    }

    #[test]
    fn a_larger_footprint_softens_the_edge_as_a_minified_layer_needs() {
        let text = one([10.0, 30.0], 0.02);
        // One screen pixel spans four layer pixels, so one layer pixel
        // inside the edge is a quarter of a screen pixel: three quarters
        // covered, where the layer at its own size is fully inside.
        let soft = text.sample([13.0, 20.5], [4.0, 4.0])[3];
        assert!((soft - 0.75).abs() < 1e-3, "{soft}");
        let sharp = text.sample([13.0, 20.5], [1.0, 1.0])[3];
        assert!((sharp - 1.0).abs() < 1e-4);
    }

    #[test]
    fn an_outline_is_stored_once_however_often_its_glyph_is_placed() {
        let mut text = VectorText::new();
        let mut asked = 0;
        for index in 0..5 {
            text.push_glyph(
                7,
                || {
                    asked += 1;
                    square()
                },
                [10.0 + index as f32 * 20.0, 30.0],
                0.02,
                [1.0; 4],
            );
        }
        assert_eq!((asked, text.len()), (1, 5));
        let before = text.revision();
        text.pack([128, 64]);
        assert!(text.revision() > before);
        // An empty outline places nothing.
        text.push_glyph(8, Vec::new, [0.0, 0.0], 1.0, [1.0; 4]);
        assert_eq!(text.len(), 5);
    }

    #[test]
    fn overlapping_glyphs_composite_and_the_uniform_packs_in_order() {
        let mut text = VectorText::new();
        text.push_glyph(1, square, [10.0, 30.0], 0.02, [0.5, 0.0, 0.0, 0.5]);
        text.push_glyph(1, square, [10.0, 30.0], 0.02, [0.0, 0.0, 1.0, 1.0]);
        text.pack([64, 64]);
        assert_eq!(text.sample([20.5, 20.5], [1.0, 1.0]), [0.5, 0.0, 0.5, 1.0]);
        let bytes = text.uniform([640.0, 480.0], 2.0);
        let at = |k: usize| f32::from_le_bytes(bytes[k * 4..k * 4 + 4].try_into().unwrap());
        assert_eq!([at(0), at(1), at(2)], [640.0, 480.0, 1.0]);
        assert_eq!([at(4), at(5), at(6)], [2.0, 2.0, CELL]);
        assert!(at(3) > 0.0 && at(7) > at(3));
    }

    #[test]
    fn the_shader_has_its_stages_and_reads_the_buffer() {
        let module = vector_wgsl();
        for entry in [VERTEX_ENTRY, FRAGMENT_ENTRY] {
            assert!(module.contains(&format!("fn {entry}(")), "{entry}");
        }
        assert!(module.contains("0x2E74u"));
    }

    #[cfg(feature = "surfaces")]
    mod glyphs {
        use super::super::VectorText;
        use crate::geom::Argb;
        use liminalkit_test_fonts::{set, LATIN};
        use liminalkit_text::typeset::{GlyphKey, MaskVariant};
        use liminalkit_text::{TextCache, TextRendering, TextStyle};

        /// The outline method against the exact-area rasterizer for one
        /// glyph: (mean difference in coverage over the mask, greatest
        /// difference, outline ink over exact ink).
        fn against_the_rasterizer(character: char, size: f32) -> (f32, f32, f32) {
            let fonts = set();
            let face = fonts.face(LATIN);
            let glyph = face.glyph_for(character).unwrap();
            let mut cache = TextCache::new(fonts);
            let rendering = TextRendering::UNCORRECTED;
            let key = GlyphKey::new(LATIN, glyph, size, 0, 0.0, &rendering, MaskVariant::Plain);
            let mask = cache.typesetter().mask(key, size).clone();

            let mut text = VectorText::new();
            let pen = [8.0, 40.0];
            text.push_glyph(
                1,
                || face.quadratics(glyph),
                pen,
                size / face.units_per_em(),
                [1.0; 4],
            );
            text.pack([96, 64]);

            let (mut total, mut worst) = (0.0f32, 0.0f32);
            let (mut ink, mut exact_ink) = (0.0f32, 0.0f32);
            for row in 0..mask.bitmap.height {
                for column in 0..mask.bitmap.width {
                    let exact = f32::from(mask.bitmap.get(column, row)) / 255.0;
                    let uv = [
                        pen[0] + (mask.left + column as i32) as f32 + 0.5,
                        pen[1] + (mask.top + row as i32) as f32 + 0.5,
                    ];
                    let outline = text.sample(uv, [1.0, 1.0])[3];
                    let difference = (outline - exact).abs();
                    total += difference;
                    worst = worst.max(difference);
                    ink += outline;
                    exact_ink += exact;
                }
            }
            let pixels = (mask.bitmap.width * mask.bitmap.height).max(1) as f32;
            (total / pixels, worst, ink / exact_ink.max(1e-6))
        }

        #[test]
        fn outlines_agree_with_the_exact_area_rasterizer() {
            // The method measures coverage along two rays, not as an area,
            // so it is exact on upright and level edges and a little off on
            // slanted and curved ones (up to about a tenth of a pixel's
            // coverage on a 45 degree edge). What must hold: straight glyphs
            // match closely, every glyph carries the same weight of ink, and
            // no pixel is far out.
            for character in ['H', 'o', 'a', 'g', 'S', '8', '&'] {
                for size in [12.0, 20.0, 48.0] {
                    let (mean, worst, ink) = against_the_rasterizer(character, size);
                    println!("{character} at {size}: mean {mean:.4} worst {worst:.3} ink {ink:.3}");
                    let straight = character == 'H';
                    assert!(
                        mean < if straight { 0.01 } else { 0.06 },
                        "{character} at {size}: mean {mean}"
                    );
                    assert!(worst < 0.4, "{character} at {size}: worst {worst}");
                    assert!((ink - 1.0).abs() < 0.06, "{character} at {size}: ink {ink}");
                }
            }
        }

        /// Nowhere well clear of a glyph is inked and nowhere well inside
        /// one is empty, with the layer enlarged by an awkward factor so
        /// that sample points fall anywhere on the curves. Nearly straight
        /// stems (the arms of y, v, k, W) once left specks beside the glyph
        /// and holes in it, when the root of an almost linear curve was
        /// computed by a subtraction that cancelled.
        #[test]
        fn no_specks_beside_a_glyph_and_no_holes_in_it() {
            const ZOOM: f32 = 2.6;
            let fonts = set();
            let face = fonts.face(LATIN);
            let size = 15.0;
            let mut cache = TextCache::new(fonts);
            let rendering = TextRendering::UNCORRECTED;
            for character in "yvkWxAZ47".chars() {
                let glyph = face.glyph_for(character).unwrap();
                let key = GlyphKey::new(
                    LATIN,
                    glyph,
                    size * ZOOM,
                    0,
                    0.0,
                    &rendering,
                    MaskVariant::Plain,
                );
                let mask = cache.typesetter().mask(key, size * ZOOM).clone();
                for pen_x in [8.0, 8.37, 8.71] {
                    let pen = [pen_x, 40.0];
                    let mut text = VectorText::new();
                    text.push_glyph(
                        1,
                        || face.quadratics(glyph),
                        pen,
                        size / face.units_per_em(),
                        [1.0; 4],
                    );
                    text.pack([96, 64]);
                    let (width, height) = (mask.bitmap.width, mask.bitmap.height);
                    for row in 1..height - 1 {
                        for column in 1..width - 1 {
                            // The exact coverage here and all around it.
                            let around = (0..9)
                                .map(|k| mask.bitmap.get(column + k % 3 - 1, row + k / 3 - 1));
                            let (least, most) = around
                                .fold((255, 0), |(least, most), c| (least.min(c), most.max(c)));
                            // The enlarged pixel's centre, back on the layer.
                            let uv = [
                                pen[0] + ((mask.left + column as i32) as f32 + 0.5) / ZOOM,
                                pen[1] + ((mask.top + row as i32) as f32 + 0.5) / ZOOM,
                            ];
                            let outline = text.sample(uv, [1.0 / ZOOM; 2])[3];
                            if most == 0 {
                                assert!(
                                    outline < 0.02,
                                    "{character}: a speck of {outline} at {uv:?}"
                                );
                            }
                            if least == 255 {
                                assert!(
                                    outline > 0.98,
                                    "{character}: a hole of {outline} at {uv:?}"
                                );
                            }
                        }
                    }
                }
            }
        }

        #[test]
        fn a_layout_places_one_glyph_per_inked_glyph() {
            let mut cache = TextCache::new(set());
            let layout = cache
                .typesetter()
                .line("Hi there", TextStyle::new(LATIN, 20.0));
            let mut text = VectorText::new();
            text.push_layout(set(), &layout, [4.0, 4.0], Argb::WHITE);
            text.pack([128, 40]);
            // Seven letters; the space has no outline.
            assert_eq!(text.len(), 7);
            let lit = (0..128 * 40)
                .filter(|index| {
                    let uv = [(index % 128) as f32 + 0.5, (index / 128) as f32 + 0.5];
                    text.sample(uv, [1.0, 1.0])[3] > 0.5
                })
                .count();
            assert!(lit > 150, "{lit} pixels of ink");
        }
    }
}
