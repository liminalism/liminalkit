//! `liminalkit-game`'s vector text shader, which that crate cannot run: it
//! links no GPU. Here it is validated by naga, and drawn on a real adapter
//! and compared with [`VectorText::sample`], the Rust it was written from.
//!
//! The GPU test is `#[ignore]`d because it needs an adapter:
//! `cargo test -p liminalkit-gpu --test vector_text -- --ignored --nocapture`.

use liminalkit_game::geom::Argb;
use liminalkit_game::gpu::VERTEX_STRIDE;
use liminalkit_game::vector::{self, VectorText};
use liminalkit_gpu::wgpu;
use liminalkit_test_fonts::{set, LATIN};
use liminalkit_text::{TextCache, TextStyle};

const W: u32 = 360;
const H: u32 = 200;
/// The layer the text is set on.
const LAYER: [u32; 2] = [240, 64];

#[test]
fn the_vector_text_module_is_valid_wgsl() {
    let source = vector::vector_wgsl();
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::default(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    let entries: Vec<&str> = module
        .entry_points
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert!(entries.contains(&vector::VERTEX_ENTRY) && entries.contains(&vector::FRAGMENT_ENTRY));
    let (_, block) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("Vector"))
        .expect("the uniform struct");
    let naga::TypeInner::Struct { span, .. } = &block.inner else {
        panic!("Vector is a struct");
    };
    assert_eq!(u64::from(*span), vector::UNIFORM_SIZE);
}

/// A line of Latin and Thai, set with the toolkit's own typesetter.
fn text() -> VectorText {
    let mut cache = TextCache::new(set());
    let layout = cache
        .typesetter()
        .line("Hagfish & 8 น้ำ", TextStyle::new(LATIN, 30.0));
    let mut text = VectorText::new();
    text.push_layout(set(), &layout, [6.0, 10.0], Argb::WHITE);
    text.pack(LAYER);
    text
}

/// Where the layer is put on the target: screen = `linear` * uv + `offset`.
#[derive(Clone, Copy)]
struct Placement {
    name: &'static str,
    linear: [[f32; 2]; 2],
    offset: [f32; 2],
}

impl Placement {
    fn screen(&self, uv: [f32; 2]) -> [f32; 2] {
        let m = self.linear;
        [
            m[0][0] * uv[0] + m[0][1] * uv[1] + self.offset[0],
            m[1][0] * uv[0] + m[1][1] * uv[1] + self.offset[1],
        ]
    }

    /// The inverse map's linear part: layer pixels per screen pixel.
    fn inverse(&self) -> [[f32; 2]; 2] {
        let m = self.linear;
        let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
        [
            [m[1][1] / det, -m[0][1] / det],
            [-m[1][0] / det, m[0][0] / det],
        ]
    }

    fn layer(&self, screen: [f32; 2]) -> [f32; 2] {
        let i = self.inverse();
        let (x, y) = (screen[0] - self.offset[0], screen[1] - self.offset[1]);
        [i[0][0] * x + i[0][1] * y, i[1][0] * x + i[1][1] * y]
    }
}

fn rotated(name: &'static str, scale: f32, degrees: f32, offset: [f32; 2]) -> Placement {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Placement {
        name,
        linear: [[scale * cos, -scale * sin], [scale * sin, scale * cos]],
        offset,
    }
}

fn device() -> (wgpu::Device, wgpu::Queue, wgpu::AdapterInfo) {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(wgpu::util::initialize_adapter_from_env_or_default(
        &instance, None,
    ))
    .expect("an adapter: this test needs a GPU or a software one");
    let info = adapter.get_info();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("vector text"),
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .expect("a device");
    (device, queue, info)
}

/// What a host does with a layer's vector text: one pipeline, one bind
/// group, the layer's mesh.
struct Host {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    target: wgpu::Texture,
}

impl Host {
    fn new(device: wgpu::Device, queue: wgpu::Queue) -> Host {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vector text"),
            source: wgpu::ShaderSource::Wgsl(vector::vector_wgsl().into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(0, wgpu::BufferBindingType::Uniform),
                entry(1, wgpu::BufferBindingType::Storage { read_only: true }),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vector text"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vector::VERTEX_ENTRY),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: VERTEX_STRIDE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2],
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(vector::FRAGMENT_ENTRY),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("target"),
            size: wgpu::Extent3d {
                width: W,
                height: H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Host {
            device,
            queue,
            pipeline,
            layout,
            target,
        }
    }

    fn buffer(&self, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: bytes.len().next_multiple_of(4) as u64,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, bytes);
        buffer
    }

    /// Draw the layer as one quad placed by `placement`; return the alpha
    /// of every target pixel.
    fn draw(&self, text: &VectorText, placement: &Placement) -> Vec<u8> {
        let (w, h) = (LAYER[0] as f32, LAYER[1] as f32);
        // The layer mesh's vertex: position, texel, four unused floats.
        let vertices: Vec<f32> = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
            .into_iter()
            .flat_map(|uv| {
                let at = placement.screen(uv);
                [at[0], at[1], uv[0], uv[1], 0.0, 0.0, 0.0, 0.0]
            })
            .collect();
        let floats = |values: &[f32]| -> Vec<u8> {
            values
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect()
        };
        let vertex_buffer = self.buffer(&floats(&vertices), wgpu::BufferUsages::VERTEX);
        let indices: Vec<u8> = [0u32, 1, 2, 0, 2, 3]
            .iter()
            .flat_map(|index| index.to_le_bytes())
            .collect();
        let index_buffer = self.buffer(&indices, wgpu::BufferUsages::INDEX);
        let uniform = self.buffer(
            &text.uniform([W as f32, H as f32], 1.0),
            wgpu::BufferUsages::UNIFORM,
        );
        let words = self.buffer(
            &floats(text.data().as_flattened()),
            wgpu::BufferUsages::STORAGE,
        );
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: words.as_entire_binding(),
                },
            ],
        });

        let view = self
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..6, 0, 0..1);
        }
        let row = (W * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row) * u64::from(H),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(H),
                },
            },
            wgpu::Extent3d {
                width: W,
                height: H,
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
            .expect("poll");
        receiver.recv().expect("mapped").expect("mapped");
        let mapped = staging.get_mapped_range(..).expect("range");
        mapped
            .chunks_exact(row as usize)
            .flat_map(|line| line[..(W * 4) as usize].chunks_exact(4).map(|rgba| rgba[3]))
            .collect()
    }
}

/// The shader on a real adapter against `VectorText::sample`, for a layer
/// drawn flat at its own size, enlarged and turned, and shrunk. The GPU
/// takes the footprint from screen-space derivatives, which for these affine
/// placements is the inverse map's row sums exactly.
#[test]
#[ignore = "needs a GPU adapter"]
fn the_shader_draws_what_the_rust_reference_says() {
    let text = text();
    assert!(text.len() >= 10);
    let (device, queue, info) = device();
    println!(
        "adapter: {} ({:?}, {:?})",
        info.name, info.backend, info.device_type
    );
    let host = Host::new(device, queue);
    let placements = [
        Placement {
            name: "flat, at its own size",
            linear: [[1.0, 0.0], [0.0, 1.0]],
            offset: [20.0, 30.0],
        },
        rotated(
            "enlarged 1.4x and turned 17 degrees",
            1.4,
            17.0,
            [40.0, 10.0],
        ),
        rotated(
            "shrunk to 0.6x and turned -8 degrees",
            0.6,
            -8.0,
            [30.0, 80.0],
        ),
    ];
    for placement in placements {
        let got = host.draw(&text, &placement);
        let inverse = placement.inverse();
        let footprint = [
            inverse[0][0].abs() + inverse[0][1].abs(),
            inverse[1][0].abs() + inverse[1][1].abs(),
        ];
        let (mut worst, mut at, mut lit, mut compared) = (0u8, (0, 0), 0usize, 0usize);
        let mut apart = 0usize;
        for y in 0..H {
            for x in 0..W {
                let uv = placement.layer([x as f32 + 0.5, y as f32 + 0.5]);
                // Well inside the quad: its own edge is the rasterizer's
                // business, not the shader's.
                let inside = uv[0] > 2.0
                    && uv[1] > 2.0
                    && uv[0] < LAYER[0] as f32 - 2.0
                    && uv[1] < LAYER[1] as f32 - 2.0;
                if !inside {
                    continue;
                }
                let want = (text.sample(uv, footprint)[3] * 255.0).round() as u8;
                let have = got[(y * W + x) as usize];
                compared += 1;
                lit += usize::from(have > 128);
                apart += usize::from(have.abs_diff(want) > 3);
                if have.abs_diff(want) > worst {
                    worst = have.abs_diff(want);
                    at = (x, y);
                }
            }
        }
        println!(
            "{:<40} {apart} of {compared} pixels more than 3 apart, the worst {worst} at {at:?}; {lit} inked",
            placement.name
        );
        assert!(lit > 300, "{}: the text was drawn", placement.name);
        // Float arithmetic in another order moves a result by a level or
        // two. A pixel can be further out only where the method itself
        // jumps: a ray touching a curve at its very extreme sees a sliver
        // the neighbouring position does not, and the GPU's interpolated
        // position can fall on the other side of that line. Such pixels are
        // a few in tens of thousands.
        assert!(
            apart * 2000 <= compared,
            "{}: {apart} of {compared} pixels differ by more than 3",
            placement.name
        );
    }
}
