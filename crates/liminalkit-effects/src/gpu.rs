//! The GPU statement of [`shade`](crate::shade): shader text, entry points,
//! and the numbers a host needs to bind it. **EXPERIMENTAL**.
//!
//! This crate draws every effect on the CPU, and has no GPU dependency; this
//! module adds none. What it holds is text and numbers: the reference shader
//! as a string ([`effects_wgsl`]), whose `Instance` struct is written from
//! [`Instance::LAYOUT`] so the shader's idea of the block and the bytes
//! [`Instance::to_bytes`] packs cannot part company, and the layout of the
//! buffers and uniforms around it. `liminalkit-gpu` is one host; a game that
//! already has a wgpu device can be another.
//!
//! The shader is [`shade::pixel`](crate::shade::pixel),
//! [`shade::pixel_over`](crate::shade::pixel_over), the distances and the
//! shadow of [`sdf`](crate::sdf), the shrinking, box passes and sampling of
//! [`blur`](crate::blur), and `paint::pack` written again in
//! WGSL, function for function and in the same order. It works in
//! sRGB-encoded, premultiplied colour and expects a UNORM target, so that a
//! blend on the GPU is the blend the CPU does. The CPU kernels stay the
//! specification: a host compares its GPU against
//! [`EffectFrame::composite`](crate::frame::EffectFrame), as `liminalkit-gpu`'s
//! parity test does.
//!
//! # What a host sets up
//!
//! * **Group 0:** binding 0 a read-only storage buffer of instances
//!   ([`INSTANCE_STRIDE`] bytes each, [`Instance::to_bytes`]), binding 1 a
//!   read-only storage buffer of clips, one `[left, top, right, bottom]` of
//!   `i32` per instance ([`CLIP_STRIDE`] bytes), binding 2 a uniform
//!   `[width, height, 0, 0]` of `f32`, the target's size ([`VIEW_SIZE`]
//!   bytes). Instances are read through `instance_index`, not a vertex
//!   buffer: twenty-two `vec4f` are more vertex attributes than a portable
//!   pipeline may have, and a storage buffer lets the fragment stage read the
//!   block whole.
//! * **Group 1** (backdrops and blur passes only): binding 0 a 2D texture of
//!   unfilterable float, binding 1 a uniform [`BlurRegion::uniform`] block
//!   ([`BLUR_UNIFORM_SIZE`] bytes), bound with a dynamic offset so one buffer
//!   holds every pass of a frame.
//! * **Instances:** [`VERTEX_INSTANCE`] with [`FRAGMENT_INSTANCE`],
//!   [`VERTICES_PER_INSTANCE`] vertices per instance, no vertex buffers,
//!   premultiplied blending (`One`, `OneMinusSrcAlpha`), no culling. The
//!   quad is cut to the instance's clip in the vertex stage, so consecutive
//!   instances draw in one call whatever their clips.
//! * **A backdrop:** what has been drawn so far, shrunk into cells by
//!   [`FRAGMENT_BLUR_SHRINK`] (reading the frame), blurred by
//!   [`FRAGMENT_BLUR_BOX`] along x then y, three times (reading the cells,
//!   ping-ponging between two `Rgba32Float` targets), all with
//!   [`VERTEX_FULL`] over a viewport of [`BlurRegion::cells`]; then the
//!   instance itself with [`VERTEX_INSTANCE`] and [`FRAGMENT_BACKDROP`],
//!   reading the blurred cells. [`backdrop_region`] says where the cells go.

//!
//! # Text
//!
//! Glyphs have a module of their own, [`text_wgsl`], so a host that draws no
//! text binds nothing for it. Its group 0: binding 0 a read-only storage
//! buffer of [`GlyphQuad`]s ([`GLYPH_STRIDE`] bytes each), binding 1 one of
//! [`TextRun`]s ([`RUN_STRIDE`] bytes), binding 2 the same view uniform,
//! binding 3 the frame's [`GlyphAtlas`](crate::glyph::GlyphAtlas) as a
//! single-channel UNORM texture, and binding 4 the frame's curves as a
//! single-channel UNORM texture [`CURVE_WIDTH`] texels wide with one row per
//! curve (at least one row, even when the frame has none). Both textures are
//! read with `textureLoad`: no sampler, no filtering. [`VERTEX_GLYPH`] with
//! [`FRAGMENT_GLYPH`] draws [`VERTICES_PER_INSTANCE`] vertices per quad with
//! the same premultiplied blending; consecutive text operations are
//! consecutive quads, so they draw in one call.

use crate::blur::{box_radius, factor_for};
use crate::glyph::{GlyphQuad, TextRun};
use crate::instance::Instance;

/// The shader's entry points.
pub const VERTEX_INSTANCE: &str = "vs_instance";
pub const FRAGMENT_INSTANCE: &str = "fs_instance";
pub const FRAGMENT_BACKDROP: &str = "fs_backdrop";
pub const VERTEX_FULL: &str = "vs_full";
pub const FRAGMENT_BLUR_SHRINK: &str = "fs_blur_shrink";
pub const FRAGMENT_BLUR_BOX: &str = "fs_blur_box";

/// The text module's entry points.
pub const VERTEX_GLYPH: &str = "vs_glyph";
pub const FRAGMENT_GLYPH: &str = "fs_glyph";

/// Bytes per glyph in the quad buffer.
pub const GLYPH_STRIDE: u64 = GlyphQuad::SIZE as u64;
/// Bytes per run in the run buffer.
pub const RUN_STRIDE: u64 = TextRun::SIZE as u64;
/// Texels across the curves texture: one per coverage value.
pub const CURVE_WIDTH: u32 = 256;

/// Vertices drawn per instance: two triangles.
pub const VERTICES_PER_INSTANCE: u32 = 6;
/// Vertices of the [`VERTEX_FULL`] triangle.
pub const VERTICES_FULL: u32 = 3;

/// Bytes per instance in the instance buffer.
pub const INSTANCE_STRIDE: u64 = Instance::SIZE as u64;
/// Bytes per clip in the clip buffer: four `i32`.
pub const CLIP_STRIDE: u64 = 16;
/// Bytes of the view uniform: four `f32`.
pub const VIEW_SIZE: u64 = 16;
/// Bytes of the blur uniform: twelve `i32`.
pub const BLUR_UNIFORM_SIZE: u64 = 48;

/// How many box passes blur the cells: as [`crate::blur`] does.
pub const BOX_PASSES: usize = 3;

const BODY: &str = include_str!("shaders/effects.wgsl");

/// The `Instance` struct, written from [`Instance::LAYOUT`].
pub fn instance_struct() -> String {
    let mut out = String::from("struct Instance {\n");
    for (name, kind) in Instance::LAYOUT {
        out.push_str(&format!("    {name}: {kind},\n"));
    }
    out.push_str("};\n");
    out
}

const TEXT_BODY: &str = include_str!("shaders/text.wgsl");

/// A struct written from a block's layout table.
fn block_struct(name: &str, layout: &[(&str, &str)]) -> String {
    let mut out = format!("struct {name} {{\n");
    for (field, kind) in layout {
        out.push_str(&format!("    {field}: {kind},\n"));
    }
    out.push_str("};\n");
    out
}

/// The text module: the `GlyphQuad` and `TextRun` structs, written from
/// their layout tables, then the shader body.
pub fn text_wgsl() -> String {
    format!(
        "{}\n{}\n{TEXT_BODY}",
        block_struct("GlyphQuad", &GlyphQuad::LAYOUT),
        block_struct("TextRun", &TextRun::LAYOUT),
    )
}

/// The whole module: the instance struct, then the shader body.
pub fn effects_wgsl() -> String {
    format!("{}\n{BODY}", instance_struct())
}

/// Where a backdrop's blurred copy of the frame lies, and how it is made:
/// the region the CPU's `EffectPainter` captures for the same
/// instance, in the same numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlurRegion {
    /// The frame pixel at the region's top-left corner.
    pub origin: [i32; 2],
    /// Frame pixels per cell, along each axis.
    pub factor: i32,
    /// Half-width, in cells, of each box pass; 0 for no box passes.
    pub reach: i32,
    /// The size of the blurred copy, in cells.
    pub cells: [i32; 2],
}

/// Which way a box pass runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Along x.
    X,
    /// Along y.
    Y,
}

impl BlurRegion {
    /// The blur uniform for one pass over this region of a frame `frame`
    /// pixels in size. The shrinking pass and the backdrop itself ignore
    /// the axis.
    pub fn uniform(&self, frame: [u32; 2], axis: Axis) -> [u8; BLUR_UNIFORM_SIZE as usize] {
        let (dx, dy) = match axis {
            Axis::X => (1, 0),
            Axis::Y => (0, 1),
        };
        let values: [i32; 12] = [
            self.origin[0],
            self.origin[1],
            self.factor,
            self.reach,
            self.cells[0],
            self.cells[1],
            frame[0] as i32,
            frame[1] as i32,
            dx,
            dy,
            0,
            0,
        ];
        let mut bytes = [0_u8; BLUR_UNIFORM_SIZE as usize];
        for (chunk, value) in bytes.chunks_exact_mut(4).zip(values) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }
}

/// The region a backdrop instance drawn inside `clip` (`[left, top, right,
/// bottom]`) on a frame `frame` pixels in size blurs, or `None` when it
/// draws nothing there.
///
/// The CPU paints the whole pixels the instance's bounds touch, inside the
/// clip and the frame, and blurs that area with a margin for refraction to
/// read into; this is that area, and the shrink factor and box half-width
/// [`crate::blur`] picks for the instance's radius.
pub fn backdrop_region(instance: &Instance, clip: [i32; 4], frame: [u32; 2]) -> Option<BlurRegion> {
    if instance.is_empty() {
        return None;
    }
    let bounds = instance.pixel_bounds();
    let left = bounds[0].max(clip[0]).max(0);
    let top = bounds[1].max(clip[1]).max(0);
    let right = bounds[2].min(clip[2]).min(frame[0] as i32);
    let bottom = bounds[3].min(clip[3]).min(frame[1] as i32);
    if right <= left || bottom <= top {
        return None;
    }
    // As `EffectPainter::capture_behind`: refraction reads further in.
    let margin = instance.backdrop_margin();
    let size = [right - left + 2 * margin, bottom - top + 2 * margin];
    let radius = instance.extra[2];
    let factor = factor_for(radius);
    let sigma = radius / 2.0 / factor as f32;
    let factor = factor as i32;
    Some(BlurRegion {
        origin: [left - margin, top - margin],
        factor,
        reach: box_radius(sigma) as i32,
        cells: [
            (size[0] + factor - 1) / factor,
            (size[1] + factor - 1) / factor,
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::RectF;

    #[test]
    fn the_shader_struct_is_the_layout_and_the_block_is_its_size() {
        let text = instance_struct();
        let fields: Vec<&str> = text
            .lines()
            .filter_map(|line| line.trim().strip_suffix(": vec4f,"))
            .collect();
        let names: Vec<&str> = Instance::LAYOUT.iter().map(|(n, _)| *n).collect();
        assert_eq!(fields, names);
        assert_eq!(INSTANCE_STRIDE as usize, names.len() * 16);
    }

    #[test]
    fn the_module_has_its_stages_and_reads_every_field() {
        let module = effects_wgsl();
        assert!(module.starts_with("struct Instance {"));
        for entry in [
            VERTEX_INSTANCE,
            FRAGMENT_INSTANCE,
            FRAGMENT_BACKDROP,
            VERTEX_FULL,
            FRAGMENT_BLUR_SHRINK,
            FRAGMENT_BLUR_BOX,
        ] {
            assert!(module.contains(&format!("fn {entry}(")), "{entry}");
        }
        for (name, _) in Instance::LAYOUT {
            assert!(module.contains(&format!("i.{name}")), "{name} is unused");
        }
    }

    #[test]
    fn the_text_module_has_its_structs_and_reads_every_field() {
        let module = text_wgsl();
        assert!(module.starts_with("struct GlyphQuad {"));
        assert!(module.contains("struct TextRun {"));
        for entry in [VERTEX_GLYPH, FRAGMENT_GLYPH] {
            assert!(module.contains(&format!("fn {entry}(")), "{entry}");
        }
        for (name, _) in GlyphQuad::LAYOUT {
            assert!(module.contains(&format!("quad.{name}")), "{name} is unused");
        }
        for (name, _) in TextRun::LAYOUT {
            assert!(module.contains(&format!("run.{name}")), "{name} is unused");
        }
        assert_eq!(GLYPH_STRIDE, 32);
        assert_eq!(RUN_STRIDE, 128);
    }

    #[test]
    fn a_backdrop_region_is_what_the_cpu_captures() {
        let glass = Instance::surface(RectF::new(10.0, 20.0, 100.0, 40.0), 8.0, [1.0; 4])
            .with_backdrop(16.0, 1.0);
        let region = backdrop_region(&glass, [0, 0, 400, 300], [400, 300]).expect("drawn");
        // Bounds 9..111 by 19..61, one pixel of margin, shrunk by 4.
        assert_eq!(region.origin, [8, 18]);
        assert_eq!(region.factor, 4);
        assert_eq!(region.cells, [26, 11]);
        assert_eq!(region.reach, box_radius(16.0 / 2.0 / 4.0) as i32);
        // Clipped, refracting, and wholly outside.
        let lens = Instance {
            tone: [0.0, 0.0, 0.0, 6.0],
            ..glass
        };
        let clipped = backdrop_region(&lens, [50, 0, 400, 300], [400, 300]).expect("drawn");
        assert_eq!(clipped.origin, [50 - 7, 19 - 7]);
        assert_eq!(
            backdrop_region(&glass, [200, 0, 400, 300], [400, 300]),
            None
        );
        assert_eq!(
            backdrop_region(&glass.faded(0.0), [0, 0, 400, 300], [400, 300]),
            None
        );
    }

    #[test]
    fn the_blur_uniform_is_twelve_little_endian_integers() {
        let region = BlurRegion {
            origin: [-3, 4],
            factor: 2,
            reach: 5,
            cells: [6, 7],
        };
        let bytes = region.uniform([640, 480], Axis::Y);
        let at = |k: usize| i32::from_le_bytes(bytes[k * 4..k * 4 + 4].try_into().unwrap());
        assert_eq!(
            (0..12).map(at).collect::<Vec<_>>(),
            [-3, 4, 2, 5, 6, 7, 640, 480, 0, 1, 0, 0]
        );
    }
}
