//! Drawing one frame, effects and all, into a texture.
//!
//! [`EffectRenderer`] holds to `EffectFrame::composite`: it draws the
//! frame's operations in order into a texture of its own, then the painted
//! buffer on top. It knows nothing of windows; [`crate::GpuPresenter`] copies
//! its texture to a swapchain, and a test reads it back.
//!
//! # How a frame is drawn
//!
//! The operations are turned into a short list of steps. Consecutive
//! surfaces and shadows are one draw (each instance's clip is applied in the
//! vertex stage, so a change of clip does not break the run); consecutive
//! tiles are one draw; each backdrop is its own step. The steps are drawn
//! into an `Rgba8Unorm` target, which holds what the CPU's buffer would: a
//! premultiplied, sRGB-encoded byte per channel, rounded after every blend.
//!
//! A backdrop needs what has been drawn so far, blurred. At a backdrop the
//! render pass ends; the target is read, a cell at a time, into a small
//! `Rgba32Float` texture (the shrinking of `BlurBuffer::capture`), three box
//! passes along x and along y run over it, ping-ponging with a second, and
//! a new pass on the target draws the backdrop over the blurred cells. That
//! is the CPU's own algorithm, pass for pass, rather than an approximation of
//! a Gaussian, so the two agree to rounding. It costs a pass per box per
//! axis, which for the radii a GUI uses is a few hundred thousand texel
//! reads; correct and clear first.
//!
//! The painted buffer is uploaded whole every frame. Dirty rectangles would
//! save bandwidth on a large window that changes little; this first version
//! does not track them.

use std::borrow::Cow;
use std::num::NonZeroU64;
use std::ops::Range;

use liminalkit_effects::frame::{EffectFrame, Op};
use liminalkit_effects::glyph::{AtlasUpload, GlyphAtlas};
use liminalkit_effects::gpu::{self as effects_gpu, Axis, BlurRegion};
use liminalkit_effects::instance::{Instance, Kind};
use liminalkit_raster::WindowBuffer;

/// The shader for everything around the effects: the painted buffer, the
/// tiles, the copy to a window.
pub const PRESENT_WGSL: &str = include_str!("shaders/present.wgsl");

/// What [`EffectRenderer`] draws into: a byte per channel, blended as
/// encoded values.
pub const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The painted buffer as a texture: `0xAARRGGBB` words read as bytes.
const CONTENT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// Glyph coverage and coverage curves: one byte a texel, read exactly.
const COVERAGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// The blurred cells: full float, as the CPU's `BlurBuffer` keeps them.
const CELL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

/// Bytes per tile record: a rectangle of `i32` and an offset of `u32`,
/// padded to two `vec4`.
const TILE_STRIDE: usize = 32;

/// Uniform passes per backdrop: the shrinking (and the backdrop itself),
/// then the box pass along x and along y.
const PASSES_PER_BACKDROP: usize = 3;

/// One step of a frame.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// Surfaces and shadows, by index into the instance buffer.
    Instances(Range<u32>),
    /// Tiles, by index into the tile buffer.
    Tiles(Range<u32>),
    /// Glyphs, by index into the quad buffer.
    Glyphs(Range<u32>),
    /// One backdrop: blur what is drawn, then draw it.
    Backdrop {
        index: u32,
        slot: u32,
        region: BlurRegion,
    },
}

/// A frame turned into steps and the bytes they read. Kept between frames
/// so that its vectors do not reallocate.
#[derive(Debug, Default)]
struct Plan {
    steps: Vec<Step>,
    instances: Vec<u8>,
    clips: Vec<u8>,
    tiles: Vec<u8>,
    blur: Vec<u8>,
    /// Every glyph quad of the frame, in the frame's order.
    quads: Vec<u8>,
    /// Every text run of the frame.
    runs: Vec<u8>,
    /// The most cells any backdrop needs, along each axis.
    cells: [u32; 2],
}

impl Plan {
    fn build(&mut self, frame: &EffectFrame, size: [u32; 2], slot_stride: usize, max_cells: i32) {
        self.steps.clear();
        self.instances.clear();
        self.clips.clear();
        self.tiles.clear();
        self.blur.clear();
        self.quads.clear();
        self.runs.clear();
        self.cells = [0, 0];
        for quad in &frame.quads {
            self.quads.extend_from_slice(&quad.to_bytes());
        }
        for run in &frame.runs {
            self.runs.extend_from_slice(&run.to_bytes());
        }
        for op in &frame.ops {
            match *op {
                Op::Instance { instance, clip } => {
                    self.push_instance(&instance, clip, size, slot_stride, max_cells)
                }
                Op::Tile { rect, offset } => self.push_tile(frame.tile(op), rect, offset),
                Op::Text { .. } => self.push_text(frame, op),
            }
        }
    }

    fn push_instance(
        &mut self,
        instance: &Instance,
        clip: [i32; 4],
        size: [u32; 2],
        slot_stride: usize,
        max_cells: i32,
    ) {
        let index = (self.instances.len() / Instance::SIZE) as u32;
        self.instances.extend_from_slice(&instance.to_bytes());
        for value in clip {
            self.clips.extend_from_slice(&value.to_le_bytes());
        }
        if instance.kind() != Kind::Backdrop {
            self.extend_run(index, Run::Instances);
            return;
        }
        let Some(mut region) = effects_gpu::backdrop_region(instance, clip, size) else {
            return;
        };
        // Past the largest texture the device makes, the copy is cut short
        // and repeats its edge: wrong, but drawn.
        region.cells = region.cells.map(|cells| cells.min(max_cells));
        let slot = (self.blur.len() / (slot_stride * PASSES_PER_BACKDROP)) as u32;
        for axis in [Axis::X, Axis::X, Axis::Y] {
            let start = self.blur.len();
            self.blur.extend_from_slice(&region.uniform(size, axis));
            self.blur.resize(start + slot_stride, 0);
        }
        self.cells = [
            self.cells[0].max(region.cells[0] as u32),
            self.cells[1].max(region.cells[1] as u32),
        ];
        self.steps.push(Step::Backdrop {
            index,
            slot,
            region,
        });
    }

    fn push_tile(&mut self, pixels: &[u32], rect: [i32; 4], offset: usize) {
        let (width, height) = (rect[2] - rect[0], rect[3] - rect[1]);
        if width <= 0 || height <= 0 || pixels.len() != (width * height) as usize {
            return;
        }
        let Ok(offset) = u32::try_from(offset) else {
            return;
        };
        let index = (self.tiles.len() / TILE_STRIDE) as u32;
        for value in rect {
            self.tiles.extend_from_slice(&value.to_le_bytes());
        }
        for value in [offset, 0, 0, 0] {
            self.tiles.extend_from_slice(&value.to_le_bytes());
        }
        self.extend_run(index, Run::Tiles);
    }

    /// The quads of one text operation. Operations recorded one after the
    /// other are consecutive quads, so they become one step and one draw,
    /// whatever their runs and clips.
    fn push_text(&mut self, frame: &EffectFrame, op: &Op) {
        let Op::Text { run, first, count } = *op else {
            return;
        };
        // An operation naming quads or a run the frame does not have is
        // skipped, not read past the end.
        if count == 0 || frame.text(op).is_empty() || run as usize >= frame.runs.len() {
            return;
        }
        if let Some(Step::Glyphs(range)) = self.steps.last_mut() {
            if range.end == first {
                range.end += count;
                return;
            }
        }
        self.steps.push(Step::Glyphs(first..first + count));
    }

    /// Add item `index` to the run of its kind the steps end with, or start
    /// a run with it.
    fn extend_run(&mut self, index: u32, run: Run) {
        let last = match (self.steps.last_mut(), run) {
            (Some(Step::Instances(range)), Run::Instances) => Some(range),
            (Some(Step::Tiles(range)), Run::Tiles) => Some(range),
            _ => None,
        };
        if let Some(range) = last.filter(|range| range.end == index) {
            range.end += 1;
            return;
        }
        self.steps.push(match run {
            Run::Instances => Step::Instances(index..index + 1),
            Run::Tiles => Step::Tiles(index..index + 1),
        });
    }
}

/// The two kinds of step that run together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Run {
    Instances,
    Tiles,
}

/// A texture with its view and size.
#[derive(Debug)]
struct Target {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: [u32; 2],
}

impl Target {
    fn new(
        device: &wgpu::Device,
        label: &str,
        size: [u32; 2],
        format: wgpu::TextureFormat,
        usage: wgpu::TextureUsages,
    ) -> Target {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Target {
            texture,
            view,
            size,
        }
    }
}

/// The bind groups of one frame.
struct Groups {
    instances: wgpu::BindGroup,
    tiles: wgpu::BindGroup,
    /// Quads, runs, the atlas and the curves; `None` in a frame without text.
    text: Option<wgpu::BindGroup>,
    content: wgpu::BindGroup,
    /// The blur reading the target: the shrinking pass.
    frame: wgpu::BindGroup,
    /// The blur reading the first cell texture: the x pass, and backdrops.
    cells_a: wgpu::BindGroup,
    /// The blur reading the second: the y pass.
    cells_b: wgpu::BindGroup,
}

/// Draws an [`EffectFrame`] and the buffer it was recorded from into a
/// texture: the GPU form of `EffectFrame::composite`. **EXPERIMENTAL**.
///
/// A host with a wgpu device of its own can use this directly: call
/// [`EffectRenderer::encode`] with an encoder, submit it, and the frame is in
/// [`EffectRenderer::target`] ([`TARGET_FORMAT`], premultiplied).
pub struct EffectRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    instance_pipeline: wgpu::RenderPipeline,
    backdrop_pipeline: wgpu::RenderPipeline,
    shrink_pipeline: wgpu::RenderPipeline,
    box_pipeline: wgpu::RenderPipeline,
    tile_pipeline: wgpu::RenderPipeline,
    content_pipeline: wgpu::RenderPipeline,
    glyph_pipeline: wgpu::RenderPipeline,
    text_layout: wgpu::BindGroupLayout,
    quad_buffer: wgpu::Buffer,
    run_buffer: wgpu::Buffer,
    /// The frame's glyph atlas as a texture, made when text is first drawn.
    atlas: Option<Target>,
    /// The atlas generation and version the texture holds.
    atlas_seen: Option<(u64, u64)>,
    /// The frame's coverage curves, one per row.
    curves: Option<Target>,
    instances_layout: wgpu::BindGroupLayout,
    blur_layout: wgpu::BindGroupLayout,
    source_layout: wgpu::BindGroupLayout,
    tiles_layout: wgpu::BindGroupLayout,
    instance_buffer: wgpu::Buffer,
    clip_buffer: wgpu::Buffer,
    view_buffer: wgpu::Buffer,
    tile_buffer: wgpu::Buffer,
    tile_pixel_buffer: wgpu::Buffer,
    blur_buffer: wgpu::Buffer,
    target: Option<Target>,
    content: Option<Target>,
    cells: Option<(Target, Target)>,
    plan: Plan,
    /// Bytes between one blur uniform and the next: the device's offset
    /// alignment.
    slot_stride: usize,
    max_dimension: u32,
    /// The buffer as bytes, where the platform's byte order needs a copy.
    scratch: Vec<u8>,
}

impl std::fmt::Debug for EffectRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EffectRenderer")
            .field("size", &self.target.as_ref().map(|target| target.size))
            .finish_non_exhaustive()
    }
}

impl EffectRenderer {
    /// Build the pipelines on `device`. Creating them can raise wgpu
    /// validation errors (an adapter without storage buffers in the vertex
    /// stage, for one); a caller that wants to recover wraps this in an
    /// error scope, as [`crate::GpuPresenter`] does.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> EffectRenderer {
        let effects = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("liminalkit effects"),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(effects_gpu::effects_wgsl())),
        });
        let present = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("liminalkit present"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(PRESENT_WGSL)),
        });
        let text = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("liminalkit text"),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(effects_gpu::text_wgsl())),
        });
        let text_layout = layout(
            device,
            "liminalkit text",
            &[
                storage(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                storage(1, wgpu::ShaderStages::VERTEX_FRAGMENT),
                uniform(2, wgpu::ShaderStages::VERTEX, false, effects_gpu::VIEW_SIZE),
                texture(3),
                texture(4),
            ],
        );
        let instances_layout = layout(
            device,
            "liminalkit instances",
            &[
                storage(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                storage(1, wgpu::ShaderStages::VERTEX),
                uniform(
                    2,
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                    false,
                    effects_gpu::VIEW_SIZE,
                ),
            ],
        );
        let blur_layout = layout(
            device,
            "liminalkit blur",
            &[
                texture(0),
                uniform(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    true,
                    effects_gpu::BLUR_UNIFORM_SIZE,
                ),
            ],
        );
        let source_layout = source_layout(device);
        let tiles_layout = layout(
            device,
            "liminalkit tiles",
            &[
                storage(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                storage(1, wgpu::ShaderStages::FRAGMENT),
                uniform(2, wgpu::ShaderStages::VERTEX, false, effects_gpu::VIEW_SIZE),
            ],
        );
        let pipeline_layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let instances_only = pipeline_layout(&[Some(&instances_layout)]);
        let with_blur = pipeline_layout(&[Some(&instances_layout), Some(&blur_layout)]);
        let blur_only = pipeline_layout(&[None, Some(&blur_layout)]);
        let source_only = pipeline_layout(&[Some(&source_layout)]);
        let tiles_only = pipeline_layout(&[None, Some(&tiles_layout)]);
        let text_only = pipeline_layout(&[Some(&text_layout)]);
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let stage = |layout, module, vertex, fragment, format, blend| Stage {
            layout,
            module,
            vertex,
            fragment,
            format,
            blend,
        };

        let limits = device.limits();
        let alignment = limits.min_uniform_buffer_offset_alignment as usize;
        let slot_stride = (effects_gpu::BLUR_UNIFORM_SIZE as usize).div_ceil(alignment) * alignment;
        EffectRenderer {
            instance_pipeline: pipeline(
                device,
                "liminalkit instances",
                stage(
                    &instances_only,
                    &effects,
                    effects_gpu::VERTEX_INSTANCE,
                    effects_gpu::FRAGMENT_INSTANCE,
                    TARGET_FORMAT,
                    over,
                ),
            ),
            backdrop_pipeline: pipeline(
                device,
                "liminalkit backdrop",
                stage(
                    &with_blur,
                    &effects,
                    effects_gpu::VERTEX_INSTANCE,
                    effects_gpu::FRAGMENT_BACKDROP,
                    TARGET_FORMAT,
                    over,
                ),
            ),
            shrink_pipeline: pipeline(
                device,
                "liminalkit blur shrink",
                stage(
                    &blur_only,
                    &effects,
                    effects_gpu::VERTEX_FULL,
                    effects_gpu::FRAGMENT_BLUR_SHRINK,
                    CELL_FORMAT,
                    None,
                ),
            ),
            box_pipeline: pipeline(
                device,
                "liminalkit blur box",
                stage(
                    &blur_only,
                    &effects,
                    effects_gpu::VERTEX_FULL,
                    effects_gpu::FRAGMENT_BLUR_BOX,
                    CELL_FORMAT,
                    None,
                ),
            ),
            tile_pipeline: pipeline(
                device,
                "liminalkit tiles",
                stage(
                    &tiles_only,
                    &present,
                    "vs_tile",
                    "fs_tile",
                    TARGET_FORMAT,
                    over,
                ),
            ),
            content_pipeline: pipeline(
                device,
                "liminalkit content",
                stage(
                    &source_only,
                    &present,
                    "vs_full",
                    "fs_copy",
                    TARGET_FORMAT,
                    over,
                ),
            ),
            glyph_pipeline: pipeline(
                device,
                "liminalkit glyphs",
                stage(
                    &text_only,
                    &text,
                    effects_gpu::VERTEX_GLYPH,
                    effects_gpu::FRAGMENT_GLYPH,
                    TARGET_FORMAT,
                    over,
                ),
            ),
            text_layout,
            quad_buffer: storage_buffer(device, "liminalkit glyph quads", 0),
            run_buffer: storage_buffer(device, "liminalkit text runs", 0),
            atlas: None,
            atlas_seen: None,
            curves: None,
            instance_buffer: storage_buffer(device, "liminalkit instances", 0),
            clip_buffer: storage_buffer(device, "liminalkit clips", 0),
            tile_buffer: storage_buffer(device, "liminalkit tiles", 0),
            tile_pixel_buffer: storage_buffer(device, "liminalkit tile pixels", 0),
            view_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("liminalkit view"),
                size: effects_gpu::VIEW_SIZE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            blur_buffer: uniform_buffer(device, slot_stride as u64 * PASSES_PER_BACKDROP as u64),
            instances_layout,
            blur_layout,
            source_layout,
            tiles_layout,
            target: None,
            content: None,
            cells: None,
            plan: Plan::default(),
            slot_stride,
            max_dimension: limits.max_texture_dimension_2d,
            scratch: Vec::new(),
            device: device.clone(),
            queue: queue.clone(),
        }
    }

    /// Record the drawing of `frame` and then `buffer` on top into
    /// [`EffectRenderer::target`], cleared first. `buffer` is premultiplied
    /// ARGB, as an application recording effects paints it; uploads go
    /// through the queue, so submit `encoder` on the same queue afterwards.
    pub fn encode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        buffer: &WindowBuffer,
        frame: &EffectFrame,
    ) {
        let size = [buffer.width, buffer.height];
        if size[0] == 0 || size[1] == 0 {
            return;
        }
        self.upload_content(buffer);
        let target_usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC;
        if self.target.as_ref().map(|target| target.size) != Some(size) {
            self.target = Some(Target::new(
                &self.device,
                "liminalkit frame",
                size,
                TARGET_FORMAT,
                target_usage,
            ));
        }
        let mut plan = std::mem::take(&mut self.plan);
        plan.build(frame, size, self.slot_stride, self.max_dimension as i32);
        self.upload(&plan, frame, size);
        if !plan.quads.is_empty() {
            self.upload_text(&plan, frame);
        }
        self.ensure_cells(plan.cells);
        let groups = self.groups(!plan.quads.is_empty());
        self.encode_steps(encoder, &plan.steps, &groups);
        self.plan = plan;
    }

    /// The drawn frame, after [`EffectRenderer::encode`]: [`TARGET_FORMAT`],
    /// premultiplied, sRGB-encoded. `None` before the first frame.
    pub fn target(&self) -> Option<&wgpu::Texture> {
        self.target.as_ref().map(|target| &target.texture)
    }

    pub(crate) fn target_view(&self) -> Option<&wgpu::TextureView> {
        self.target.as_ref().map(|target| &target.view)
    }

    /// Copy `buffer` into the content texture and return its view.
    pub(crate) fn upload_content(&mut self, buffer: &WindowBuffer) -> &wgpu::TextureView {
        let size = [buffer.width, buffer.height];
        if self.content.as_ref().map(|content| content.size) != Some(size) {
            self.content = Some(Target::new(
                &self.device,
                "liminalkit painted frame",
                size,
                CONTENT_FORMAT,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            ));
        }
        let content = self.content.as_ref().expect("made above");
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &content.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixel_bytes(&buffer.pixels, &mut self.scratch),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 4),
                rows_per_image: Some(size[1]),
            },
            wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
        );
        &content.view
    }

    /// Read the drawn frame back as `0xAARRGGBB` words, row-major. Blocks
    /// until the GPU is done: for tests and screenshots, not for every frame.
    pub fn read_back(&self) -> Result<Vec<u32>, String> {
        let target = self.target.as_ref().ok_or("nothing drawn yet")?;
        let [width, height] = target.size;
        let row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("liminalkit read back"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            target.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        staging.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| error.to_string())?;
        receiver
            .recv()
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
        let mapped = staging
            .get_mapped_range(..)
            .map_err(|error| error.to_string())?;
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for line in mapped.chunks_exact(row as usize) {
            for rgba in line[..(width * 4) as usize].chunks_exact(4) {
                let [r, g, b, a] = [rgba[0], rgba[1], rgba[2], rgba[3]].map(u32::from);
                pixels.push((a << 24) | (r << 16) | (g << 8) | b);
            }
        }
        Ok(pixels)
    }

    fn upload(&mut self, plan: &Plan, frame: &EffectFrame, size: [u32; 2]) {
        let device = &self.device;
        grow_storage(device, &mut self.instance_buffer, plan.instances.len());
        grow_storage(device, &mut self.clip_buffer, plan.clips.len());
        grow_storage(device, &mut self.tile_buffer, plan.tiles.len());
        let tile_pixels = if plan.tiles.is_empty() {
            &[][..]
        } else {
            pixel_bytes(&frame.pixels, &mut self.scratch)
        };
        grow_storage(device, &mut self.tile_pixel_buffer, tile_pixels.len());
        if plan.blur.len() as u64 > self.blur_buffer.size() {
            self.blur_buffer = uniform_buffer(device, (plan.blur.len() as u64).next_power_of_two());
        }
        let queue = &self.queue;
        queue.write_buffer(&self.instance_buffer, 0, &plan.instances);
        queue.write_buffer(&self.clip_buffer, 0, &plan.clips);
        queue.write_buffer(&self.tile_buffer, 0, &plan.tiles);
        queue.write_buffer(&self.tile_pixel_buffer, 0, tile_pixels);
        queue.write_buffer(&self.blur_buffer, 0, &plan.blur);
        let view: Vec<u8> = [size[0] as f32, size[1] as f32, 0.0, 0.0]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        queue.write_buffer(&self.view_buffer, 0, &view);
    }

    /// Bring the quad and run buffers, the atlas texture and the curves
    /// texture up to date with a frame that draws text.
    fn upload_text(&mut self, plan: &Plan, frame: &EffectFrame) {
        grow_storage(&self.device, &mut self.quad_buffer, plan.quads.len());
        grow_storage(&self.device, &mut self.run_buffer, plan.runs.len());
        self.queue.write_buffer(&self.quad_buffer, 0, &plan.quads);
        self.queue.write_buffer(&self.run_buffer, 0, &plan.runs);
        self.upload_atlas(&frame.atlas);
        self.upload_curves(&frame.curves);
    }

    /// Upload what the atlas texture lacks: nothing, the region this frame
    /// added, or everything (a first frame, an emptied atlas, a frame this
    /// renderer did not see).
    fn upload_atlas(&mut self, atlas: &GlyphAtlas) {
        let size = atlas.size().min(self.max_dimension);
        if self.atlas.as_ref().map(|target| target.size) != Some([size, size]) {
            self.atlas = Some(Target::new(
                &self.device,
                "liminalkit glyph atlas",
                [size, size],
                COVERAGE_FORMAT,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            ));
            self.atlas_seen = None;
        }
        let region = match atlas.pending(self.atlas_seen) {
            AtlasUpload::Nothing => None,
            AtlasUpload::Region(region) => Some(region),
            AtlasUpload::Everything { rows } => Some([0, 0, atlas.size(), rows]),
        };
        self.atlas_seen = Some((atlas.generation(), atlas.version()));
        let Some([left, top, right, bottom]) = region else {
            return;
        };
        // An atlas wider than the device's largest texture is cut short:
        // glyphs packed past the edge are not drawn.
        let (right, bottom) = (right.min(size), bottom.min(size));
        if right <= left || bottom <= top {
            return;
        }
        let stride = atlas.size();
        let from = (top * stride + left) as usize;
        let to = ((bottom - 1) * stride + right) as usize;
        let Some(texels) = atlas.pixels().get(from..to) else {
            return;
        };
        let target = self.atlas.as_ref().expect("made above");
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &target.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: left,
                    y: top,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: right - left,
                height: bottom - top,
                depth_or_array_layers: 1,
            },
        );
    }

    /// The frame's curves, one row each. They are few and change with what
    /// is on screen, so all of them are written every frame.
    fn upload_curves(&mut self, curves: &[[u8; 256]]) {
        let rows = (curves.len() as u32).clamp(1, self.max_dimension);
        let have = self.curves.as_ref().map_or(0, |target| target.size[1]);
        if have < rows {
            self.curves = Some(Target::new(
                &self.device,
                "liminalkit coverage curves",
                [effects_gpu::CURVE_WIDTH, rows.next_power_of_two()],
                COVERAGE_FORMAT,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            ));
        }
        let Some(written) = curves.get(..(rows as usize).min(curves.len())) else {
            return;
        };
        if written.is_empty() {
            return;
        }
        let target = self.curves.as_ref().expect("made above");
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &target.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            written.as_flattened(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(effects_gpu::CURVE_WIDTH),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: effects_gpu::CURVE_WIDTH,
                height: written.len() as u32,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Make the two cell textures at least `cells` in size.
    fn ensure_cells(&mut self, cells: [u32; 2]) {
        if cells[0] == 0 || cells[1] == 0 {
            return;
        }
        let have = self.cells.as_ref().map_or([0, 0], |(a, _)| a.size);
        if have[0] >= cells[0] && have[1] >= cells[1] {
            return;
        }
        let size = [have[0].max(cells[0]), have[1].max(cells[1])];
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let make = |label| Target::new(&self.device, label, size, CELL_FORMAT, usage);
        self.cells = Some((make("liminalkit blur a"), make("liminalkit blur b")));
    }

    fn groups(&mut self, with_text: bool) -> Groups {
        if self.cells.is_none() {
            self.ensure_cells([1, 1]);
        }
        let device = &self.device;
        let view_entry = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let group = |label, layout, entries: &[wgpu::BindGroupEntry<'_>]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries,
            })
        };
        let blur_entry = wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.blur_buffer,
                offset: 0,
                size: NonZeroU64::new(effects_gpu::BLUR_UNIFORM_SIZE),
            }),
        };
        let target = &self.target.as_ref().expect("made before groups").view;
        let content = &self.content.as_ref().expect("made before groups").view;
        let (cells_a, cells_b) = self.cells.as_ref().expect("made above");
        let blur = |label, view| {
            group(
                label,
                &self.blur_layout,
                &[view_entry(0, view), blur_entry.clone()],
            )
        };
        let text = match (with_text, &self.atlas, &self.curves) {
            (true, Some(atlas), Some(curves)) => Some(group(
                "liminalkit text",
                &self.text_layout,
                &[
                    entry(0, &self.quad_buffer),
                    entry(1, &self.run_buffer),
                    entry(2, &self.view_buffer),
                    view_entry(3, &atlas.view),
                    view_entry(4, &curves.view),
                ],
            )),
            _ => None,
        };
        Groups {
            text,
            instances: group(
                "liminalkit instances",
                &self.instances_layout,
                &[
                    entry(0, &self.instance_buffer),
                    entry(1, &self.clip_buffer),
                    entry(2, &self.view_buffer),
                ],
            ),
            tiles: group(
                "liminalkit tiles",
                &self.tiles_layout,
                &[
                    entry(0, &self.tile_buffer),
                    entry(1, &self.tile_pixel_buffer),
                    entry(2, &self.view_buffer),
                ],
            ),
            content: group(
                "liminalkit painted frame",
                &self.source_layout,
                &[view_entry(0, content)],
            ),
            frame: blur("liminalkit blur from frame", target),
            cells_a: blur("liminalkit blur a", &cells_a.view),
            cells_b: blur("liminalkit blur b", &cells_b.view),
        }
    }

    /// Draw the steps, ending a pass at every backdrop to blur what is
    /// drawn so far.
    fn encode_steps(&self, encoder: &mut wgpu::CommandEncoder, steps: &[Step], groups: &Groups) {
        let mut clear = true;
        let mut start = 0;
        for (at, step) in steps.iter().enumerate() {
            let Step::Backdrop { slot, region, .. } = step else {
                continue;
            };
            self.draw_pass(encoder, &steps[start..at], clear, false, groups);
            clear = false;
            self.encode_blur(encoder, *slot, region, groups);
            start = at;
        }
        self.draw_pass(encoder, &steps[start..], clear, true, groups);
    }

    fn draw_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        steps: &[Step],
        clear: bool,
        with_content: bool,
        groups: &Groups,
    ) {
        let target = &self.target.as_ref().expect("made before drawing").view;
        let load = if clear {
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
        } else {
            wgpu::LoadOp::Load
        };
        let mut pass = begin(encoder, "liminalkit frame", target, load);
        for step in steps {
            match step {
                Step::Instances(range) => {
                    pass.set_pipeline(&self.instance_pipeline);
                    pass.set_bind_group(0, &groups.instances, &[]);
                    pass.draw(0..effects_gpu::VERTICES_PER_INSTANCE, range.clone());
                }
                Step::Tiles(range) => {
                    pass.set_pipeline(&self.tile_pipeline);
                    pass.set_bind_group(1, &groups.tiles, &[]);
                    pass.draw(0..effects_gpu::VERTICES_PER_INSTANCE, range.clone());
                }
                Step::Glyphs(range) => {
                    let Some(text) = &groups.text else {
                        continue;
                    };
                    pass.set_pipeline(&self.glyph_pipeline);
                    pass.set_bind_group(0, text, &[]);
                    pass.draw(0..effects_gpu::VERTICES_PER_INSTANCE, range.clone());
                }
                Step::Backdrop { index, slot, .. } => {
                    pass.set_pipeline(&self.backdrop_pipeline);
                    pass.set_bind_group(0, &groups.instances, &[]);
                    pass.set_bind_group(1, &groups.cells_a, &[self.slot_offset(*slot, 0)]);
                    pass.draw(0..effects_gpu::VERTICES_PER_INSTANCE, *index..*index + 1);
                }
            }
        }
        if with_content {
            pass.set_pipeline(&self.content_pipeline);
            pass.set_bind_group(0, &groups.content, &[]);
            pass.draw(0..effects_gpu::VERTICES_FULL, 0..1);
        }
    }

    /// Shrink what is drawn into the first cell texture, then box-blur it
    /// there, as `BlurBuffer::capture` does.
    fn encode_blur(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        slot: u32,
        region: &BlurRegion,
        groups: &Groups,
    ) {
        let (cells_a, cells_b) = self.cells.as_ref().expect("made before drawing");
        let size = [region.cells[0] as f32, region.cells[1] as f32];
        let pass = |encoder: &mut wgpu::CommandEncoder, pipeline, into: &Target, group, offset| {
            let mut pass = begin(
                encoder,
                "liminalkit blur",
                &into.view,
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            );
            pass.set_viewport(0.0, 0.0, size[0], size[1], 0.0, 1.0);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, group, &[offset]);
            pass.draw(0..effects_gpu::VERTICES_FULL, 0..1);
        };
        pass(
            encoder,
            &self.shrink_pipeline,
            cells_a,
            &groups.frame,
            self.slot_offset(slot, 0),
        );
        if region.reach == 0 {
            return;
        }
        for _ in 0..effects_gpu::BOX_PASSES {
            pass(
                encoder,
                &self.box_pipeline,
                cells_b,
                &groups.cells_a,
                self.slot_offset(slot, 1),
            );
            pass(
                encoder,
                &self.box_pipeline,
                cells_a,
                &groups.cells_b,
                self.slot_offset(slot, 2),
            );
        }
    }

    /// The dynamic offset of one pass's blur uniform.
    fn slot_offset(&self, slot: u32, pass: usize) -> u32 {
        ((slot as usize * PASSES_PER_BACKDROP + pass) * self.slot_stride) as u32
    }
}

/// What a render pipeline is made of, less its name.
pub(crate) struct Stage<'a> {
    pub layout: &'a wgpu::PipelineLayout,
    pub module: &'a wgpu::ShaderModule,
    pub vertex: &'a str,
    pub fragment: &'a str,
    pub format: wgpu::TextureFormat,
    pub blend: Option<wgpu::BlendState>,
}

/// A pipeline drawing triangle lists with no vertex buffers, no depth and
/// no culling into one target.
pub(crate) fn pipeline(
    device: &wgpu::Device,
    label: &str,
    stage: Stage<'_>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(stage.layout),
        vertex: wgpu::VertexState {
            module: stage.module,
            entry_point: Some(stage.vertex),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: stage.module,
            entry_point: Some(stage.fragment),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: stage.format,
                blend: stage.blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// The layout of a bind group holding one texture at binding 0.
pub(crate) fn source_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    layout(device, "liminalkit source", &[texture(0)])
}

/// A render pass into one target, storing what it draws.
pub(crate) fn begin<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

fn layout(
    device: &wgpu::Device,
    label: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries,
    })
}

fn storage(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn uniform(
    binding: u32,
    visibility: wgpu::ShaderStages,
    dynamic: bool,
    size: u64,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: NonZeroU64::new(size),
        },
        count: None,
    }
}

fn texture(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn entry(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: buffer.as_entire_binding(),
    }
}

/// A storage buffer of at least `bytes` (and never empty: a binding needs
/// something to bind).
fn storage_buffer(device: &wgpu::Device, label: &str, bytes: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (bytes.max(256) as u64).next_power_of_two(),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn uniform_buffer(device: &wgpu::Device, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("liminalkit blur passes"),
        size: bytes,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Replace `buffer` with a larger one if `bytes` do not fit.
fn grow_storage(device: &wgpu::Device, buffer: &mut wgpu::Buffer, bytes: usize) {
    if bytes as u64 <= buffer.size() {
        return;
    }
    let label = "liminalkit storage";
    *buffer = storage_buffer(device, label, bytes);
}

/// `0xAARRGGBB` words as their little-endian bytes: B, G, R, A.
#[cfg(target_endian = "little")]
fn pixel_bytes<'a>(pixels: &'a [u32], _scratch: &'a mut Vec<u8>) -> &'a [u8] {
    bytemuck::cast_slice(pixels)
}

/// `0xAARRGGBB` words as their little-endian bytes: B, G, R, A.
#[cfg(not(target_endian = "little"))]
fn pixel_bytes<'a>(pixels: &'a [u32], scratch: &'a mut Vec<u8>) -> &'a [u8] {
    scratch.clear();
    scratch.extend(pixels.iter().flat_map(|pixel| pixel.to_le_bytes()));
    scratch
}

#[cfg(test)]
mod tests {
    use super::*;
    use liminalkit_effects::geom::RectF;

    fn surface(x: f32) -> Instance {
        Instance::surface(RectF::new(x, 10.0, 40.0, 20.0), 4.0, [1.0; 4])
    }

    #[test]
    fn runs_of_instances_and_tiles_are_one_step_each_and_a_backdrop_its_own() {
        let glass = surface(60.0).with_backdrop(8.0, 1.0);
        let frame = EffectFrame {
            ops: vec![
                Op::Tile {
                    rect: [0, 0, 2, 2],
                    offset: 0,
                },
                Op::Tile {
                    rect: [4, 4, 5, 5],
                    offset: 4,
                },
                Op::Instance {
                    instance: surface(10.0),
                    clip: [0, 0, 200, 100],
                },
                Op::Instance {
                    instance: surface(20.0),
                    clip: [0, 0, 50, 100],
                },
                Op::Instance {
                    instance: glass,
                    clip: [0, 0, 200, 100],
                },
                Op::Instance {
                    instance: surface(30.0),
                    clip: [0, 0, 200, 100],
                },
                // Its pixels are missing: skipped, not read past the end.
                Op::Tile {
                    rect: [0, 0, 10, 10],
                    offset: 4,
                },
            ],
            pixels: vec![1, 2, 3, 4, 5],
            ..EffectFrame::default()
        };
        let mut plan = Plan::default();
        plan.build(&frame, [200, 100], 256, 8192);
        let region = effects_gpu::backdrop_region(&glass, [0, 0, 200, 100], [200, 100]).unwrap();
        assert_eq!(
            plan.steps,
            [
                Step::Tiles(0..2),
                Step::Instances(0..2),
                Step::Backdrop {
                    index: 2,
                    slot: 0,
                    region
                },
                Step::Instances(3..4),
            ]
        );
        assert_eq!(plan.instances.len(), 4 * Instance::SIZE);
        assert_eq!(plan.clips.len(), 4 * 16);
        assert_eq!(plan.tiles.len(), 2 * TILE_STRIDE);
        assert_eq!(plan.blur.len(), 3 * 256);
        assert_eq!(plan.cells, region.cells.map(|c| c as u32));
    }

    #[test]
    fn a_backdrop_that_draws_nothing_is_not_blurred() {
        let glass = surface(10.0).with_backdrop(8.0, 1.0);
        let frame = EffectFrame {
            ops: vec![Op::Instance {
                instance: glass,
                clip: [100, 0, 200, 100],
            }],
            ..EffectFrame::default()
        };
        let mut plan = Plan::default();
        plan.build(&frame, [200, 100], 256, 8192);
        assert!(plan.steps.is_empty() && plan.blur.is_empty());
    }

    #[test]
    fn text_recorded_in_a_row_is_one_step_and_an_instance_between_splits_it() {
        use liminalkit_effects::geom::Argb;
        use liminalkit_effects::glyph::{AtlasSlot, GlyphQuad, TextRun};
        use liminalkit_effects::material::Fill;

        let slot = AtlasSlot {
            x: 0,
            y: 0,
            w: 8,
            h: 8,
        };
        let text = |run, first, count| Op::Text { run, first, count };
        let frame = EffectFrame {
            ops: vec![
                text(0, 0, 3),
                text(1, 3, 2),
                Op::Instance {
                    instance: surface(10.0),
                    clip: [0, 0, 200, 100],
                },
                text(1, 5, 1),
                // Quads the frame does not have, and a run it does not have.
                text(1, 6, 9),
                text(7, 0, 1),
            ],
            runs: vec![TextRun::new(&Fill::solid(Argb::BLACK), [0.0; 4], 1.0); 2],
            quads: vec![GlyphQuad::new(0, 0, slot); 6],
            ..EffectFrame::default()
        };
        let mut plan = Plan::default();
        plan.build(&frame, [200, 100], 256, 8192);
        assert_eq!(
            plan.steps,
            [
                Step::Glyphs(0..5),
                Step::Instances(0..1),
                Step::Glyphs(5..6),
            ]
        );
        assert_eq!(plan.quads.len(), 6 * effects_gpu::GLYPH_STRIDE as usize);
        assert_eq!(plan.runs.len(), 2 * effects_gpu::RUN_STRIDE as usize);
    }
}
