//! The GPU against the CPU: a frame drawn by [`EffectRenderer`] on a real
//! adapter, read back, and compared with [`EffectFrame::composite`].
//!
//! `#[ignore]`d because it needs a GPU (or a software adapter such as
//! WARP or lavapipe): `cargo test -p liminalkit-gpu -- --ignored --nocapture`
//! prints the largest difference found in each group of effects.
//!
//! Tolerances, per channel, in levels of 255:
//!
//! * **Surfaces, shadows and state effects: 2.** The shader is the scalar
//!   specification written again, its output is rounded to bytes as the CPU
//!   rounds it, and the blend into an 8-bit target rounds as the CPU's
//!   integer blend does. What is left is float arithmetic done in another
//!   order (fused multiply-adds, a different `exp` and `sqrt`) flipping a
//!   rounding, once in the fill and once more where a border or ring is laid
//!   over it.
//! * **Backdrops: 3.** The blur is the CPU's own algorithm, pass for pass,
//!   but the box passes add up their window afresh for every cell where the
//!   CPU keeps a running sum, and a backdrop's fill is laid over a sample of
//!   that: one more rounding's worth of room.

use liminalkit_effects::catalog::{Effect, Group};
use liminalkit_effects::frame::EffectFrame;
use liminalkit_effects::geom::{Argb, RectF};
use liminalkit_effects::material::SurfaceMaterial;
use liminalkit_effects::paint::EffectPainter;
use liminalkit_effects::theme::MaterialTheme;
use liminalkit_gpu::{wgpu, EffectRenderer};
use liminalkit_raster::{Painter, Rect, WindowBuffer};

const W: u32 = 720;
const H: u32 = 520;

/// Where the gallery's cells start, below the small screen.
const GRID_TOP: f32 = 140.0;
const CELL: [f32; 2] = [112.0, 40.0];
/// Room between cells for shadows and rings.
const GAP: [f32; 2] = [28.0, 28.0];
const COLUMNS: usize = 5;

/// What a region of the frame is, for the report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Screen,
    Effect(Effect),
    /// Backdrops off the frame's edge and under a clip.
    Edges,
}

/// Draw the scene, handing every material's instances to `surface`.
/// Returns the regions each part may paint in.
fn scene(
    painter: &mut Painter,
    mut surface: impl FnMut(&mut Painter, Rect, &SurfaceMaterial),
) -> Vec<(Part, Rect)> {
    let mut parts = Vec::new();
    // The `screen` of liminalkit-effects' frame tests: a page, a card with
    // text, a translucent panel over both, text on the panel.
    painter.fill_rect(Rect::new(0, 0, 160, 110), 0xE6E8EC);
    let card = SurfaceMaterial::new(Argb::WHITE)
        .rounded(8.0)
        .elevation(2.0);
    surface(painter, Rect::new(16, 14, 100, 60), &card);
    painter.fill_rect(Rect::new(26, 26, 60, 6), 0x203040);
    painter.fill_rect(Rect::new(26, 40, 40, 6), 0x8090A0);
    let panel = SurfaceMaterial::new(Argb::rgb(0x2F6FDE).with_alpha(170))
        .rounded(10.0)
        .elevation(3.0);
    surface(painter, Rect::new(70, 44, 76, 52), &panel);
    painter.fill_rect(Rect::new(82, 58, 40, 6), 0xFFFFFF);
    parts.push((Part::Screen, Rect::new(0, 0, 200, 130)));

    // The gallery: a striped page, so that a backdrop has something to
    // blur, and one sample of every effect on it.
    painter.fill_rect(
        Rect::new(0, GRID_TOP as i32 - 20, W as i32, H as i32),
        0xF2F2F2,
    );
    for bar in 0..(W as i32 / 24) {
        painter.fill_rect(
            Rect::new(bar * 24, GRID_TOP as i32 - 20, 10, H as i32),
            0x203040,
        );
    }
    painter.fill_rect(Rect::new(0, H as i32 - 60, W as i32, 14), 0xD04020);
    let theme = MaterialTheme::LIGHT;
    for (index, effect) in Effect::ALL.into_iter().enumerate() {
        let (column, row) = (index % COLUMNS, index / COLUMNS);
        let cell = RectF::new(
            GAP[0] + column as f32 * (CELL[0] + GAP[0]),
            GRID_TOP + row as f32 * (CELL[1] + GAP[1]),
            CELL[0],
            CELL[1],
        );
        let sample = effect.sample(&theme, cell, 0.5);
        let rect = Rect::new(
            sample.rect.x as i32,
            sample.rect.y as i32,
            sample.rect.w as i32,
            sample.rect.h as i32,
        );
        surface(painter, rect, &sample.material);
        // A caption-sized mark on top, as a label would be.
        painter.fill_rect(Rect::new(rect.x + 8, rect.y + 8, 24, 4), 0x101418);
        let reach = 40;
        parts.push((
            Part::Effect(effect),
            Rect::new(
                cell.x as i32 - reach,
                cell.y as i32 - reach,
                CELL[0] as i32 + 2 * reach,
                CELL[1] as i32 + 2 * reach,
            ),
        ));
    }

    // Backdrops where a blur is easiest to get wrong: hanging off the
    // frame's corner, so that the copy repeats the frame's edge, and cut by
    // a clip that is not the frame.
    let corner = SurfaceMaterial::new(Argb::WHITE.with_alpha(60))
        .rounded(12.0)
        .backdrop_blur(20.0)
        .refraction(6.0)
        .dispersion(2.0);
    surface(
        painter,
        Rect::new(W as i32 - 70, H as i32 - 50, 120, 90),
        &corner,
    );
    let clipped = SurfaceMaterial::new(Argb::rgb(0x2F6FDE).with_alpha(90))
        .rounded(6.0)
        .backdrop_blur(9.0);
    painter.push_clip(Rect::new(560, 380, 60, 30));
    surface(painter, Rect::new(540, 370, 100, 50), &clipped);
    painter.pop_clip();
    parts.push((
        Part::Edges,
        Rect::new(500, 340, W as i32 - 500, H as i32 - 340),
    ));
    parts
}

fn instances(rect: Rect, material: &SurfaceMaterial) -> liminalkit_effects::material::Instances {
    let rect = RectF::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32);
    material.instances(rect, 1.0)
}

fn device() -> (wgpu::Device, wgpu::Queue, wgpu::AdapterInfo) {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    // `WGPU_BACKEND`, `WGPU_ADAPTER_NAME` and `WGPU_POWER_PREF` choose.
    let adapter = pollster::block_on(wgpu::util::initialize_adapter_from_env_or_default(
        &instance, None,
    ))
    .expect("an adapter: this test needs a GPU or a software one");
    let info = adapter.get_info();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("parity"),
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .expect("a device");
    (device, queue, info)
}

fn group_of(part: Part) -> &'static str {
    match part {
        Part::Screen => "screen (surfaces, shadows, tiles)",
        Part::Edges => "backdrop at the frame edge / clipped",
        Part::Effect(effect) => match effect.group() {
            Group::Surface => "surface",
            Group::Shadow => "shadow",
            Group::State => "state",
            Group::Backdrop => "backdrop",
        },
    }
}

fn tolerance(part: Part) -> u32 {
    match part {
        Part::Effect(effect) if effect.group() == Group::Backdrop => 3,
        Part::Edges => 3,
        _ => 2,
    }
}

/// The largest difference of any channel between two pixels, in levels.
fn difference(a: u32, b: u32) -> u32 {
    [24, 16, 8, 0]
        .into_iter()
        .map(|shift| ((a >> shift) & 0xff).abs_diff((b >> shift) & 0xff))
        .max()
        .unwrap_or(0)
}

/// The largest difference inside `rect` (cut to the frame), and where.
fn worst_in(got: &[u32], want: &[u32], rect: Rect) -> (u32, (u32, u32)) {
    let mut worst = (0, (0, 0));
    for y in rect.y.max(0)..rect.bottom().min(H as i32) {
        for x in rect.x.max(0)..rect.right().min(W as i32) {
            let index = (y as u32 * W + x as u32) as usize;
            let diff = difference(got[index], want[index]);
            if diff > worst.0 {
                worst = (diff, (x as u32, y as u32));
            }
        }
    }
    worst
}

#[test]
#[ignore = "needs a GPU adapter"]
fn gallery_parity() {
    // Recorded, as an application with a GPU presenter records it.
    let mut content = WindowBuffer::new(W, H);
    let mut frame = EffectFrame::new();
    let parts = scene(
        &mut Painter::new_premultiplied(&mut content),
        |painter, rect, material| {
            for instance in instances(rect, material).as_slice() {
                assert!(frame.record(painter, instance));
            }
        },
    );

    // The CPU's composite: the reference.
    let mut want = WindowBuffer::new(W, H);
    frame.composite(
        &content,
        &mut Painter::new_premultiplied(&mut want),
        &mut EffectPainter::new(),
    );

    // The GPU's.
    let (device, queue, info) = device();
    let mut renderer = EffectRenderer::new(&device, &queue);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    renderer.encode(&mut encoder, &content, &frame);
    queue.submit([encoder.finish()]);
    let got = renderer.read_back().expect("read back");

    println!(
        "adapter: {} ({:?}, {:?})",
        info.name, info.backend, info.device_type
    );
    let tiles = frame
        .ops
        .iter()
        .filter(|op| matches!(op, liminalkit_effects::frame::Op::Tile { .. }))
        .count();
    println!("{} operations, {tiles} of them tiles", frame.ops.len());

    // The largest difference in each part, and where; and on the page,
    // where no part reaches.
    let worst: Vec<(Part, u32, (u32, u32))> = parts
        .iter()
        .map(|(part, rect)| {
            let (diff, at) = worst_in(&got, &want.pixels, *rect);
            (*part, diff, at)
        })
        .collect();
    let page = (0..H as i32)
        .flat_map(|y| (0..W as i32).map(move |x| (x, y)))
        .filter(|&(x, y)| !parts.iter().any(|(_, rect)| rect.contains(x, y)))
        .map(|(x, y)| {
            let index = (y as u32 * W + x as u32) as usize;
            difference(got[index], want.pixels[index])
        })
        .max()
        .unwrap_or(0);

    let mut by_group: Vec<(&str, u32)> = Vec::new();
    for (part, diff, _) in &worst {
        let name = group_of(*part);
        match by_group.iter_mut().find(|(group, _)| *group == name) {
            Some(entry) => entry.1 = entry.1.max(*diff),
            None => by_group.push((name, *diff)),
        }
    }
    for (group, diff) in &by_group {
        println!("{group:<36} max difference {diff}");
    }
    println!(
        "{:<36} max difference {page}",
        "page (nothing drawn by effects)"
    );
    for (part, diff, at) in &worst {
        println!("  {part:?}: {diff} at {at:?}");
    }

    // Not vacuous: every part drew something the painted buffer alone lacks.
    for (part, rect) in &parts {
        let drawn = (rect.y.max(0)..rect.bottom().min(H as i32)).any(|y| {
            (rect.x.max(0)..rect.right().min(W as i32)).any(|x| {
                let index = (y as u32 * W + x as u32) as usize;
                got[index] != content.pixels[index]
            })
        });
        assert!(drawn, "{part:?} drew nothing");
    }

    let failures: Vec<String> = worst
        .iter()
        .filter(|(part, diff, _)| *diff > tolerance(*part))
        .map(|(part, diff, (x, y))| {
            let index = (y * W + x) as usize;
            format!(
                "{part:?}: {diff} at ({x}, {y}): gpu {:#010x}, cpu {:#010x}",
                got[index], want.pixels[index]
            )
        })
        .collect();
    assert!(page == 0, "the page differs by {page}");
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A coverage mask that takes every value: a ramp across, fading down, so
/// the curve lookup and the rounding of alpha are tried at all 256 levels.
fn ramp(width: u32, height: u32) -> Vec<u8> {
    (0..width * height)
        .map(|index| {
            let (x, y) = (index % width, index / width);
            let across = x * 255 / (width - 1);
            (across * (height - y) / height) as u8
        })
        .collect()
}

/// A disc with a soft edge: the shape of a glyph's coverage.
fn disc(size: u32) -> Vec<u8> {
    let centre = (size as f32 - 1.0) / 2.0;
    (0..size * size)
        .map(|index| {
            let (x, y) = ((index % size) as f32, (index / size) as f32);
            let distance = ((x - centre).powi(2) + (y - centre).powi(2)).sqrt();
            ((centre - distance + 0.5).clamp(0.0, 1.0) * 255.0) as u8
        })
        .collect()
}

/// Text drawn by the GPU from the atlas against the CPU's composite of the
/// same frame. The masks are synthetic (this crate knows no fonts): what is
/// under test is the atlas upload, the curve lookup, the fill and the blend,
/// over painted ground, over a recorded surface, under a backdrop, clipped,
/// and on clear ground. Tolerance 1 where only the blend's rounding can
/// differ, 2 over a surface the GPU also drew, 3 under the backdrop as for
/// any backdrop.
#[test]
#[ignore = "needs a GPU adapter"]
fn text_parity() {
    use liminalkit_effects::glyph::{GlyphQuad, TextRun};
    use liminalkit_effects::material::Fill;

    const TW: u32 = 320;
    const TH: u32 = 200;
    let mut content = WindowBuffer::new(TW, TH);
    let mut frame = EffectFrame::new();
    let mut curve = [0u8; 256];
    for (index, value) in curve.iter_mut().enumerate() {
        *value = (255.0 * (index as f32 / 255.0).powf(0.7)).round() as u8;
    }
    let ramp_slot = frame
        .atlas
        .get_or_insert([1, 0, 0, 0], 64, 16, &ramp(64, 16))
        .expect("fits");
    let disc_slot = frame
        .atlas
        .get_or_insert([2, 0, 0, 0], 15, 15, &disc(15))
        .expect("fits");
    let row = |x: i32, y: i32| -> Vec<GlyphQuad> {
        let mut quads = vec![GlyphQuad::new(x, y, ramp_slot)];
        quads.extend((0..4).map(|index| GlyphQuad::new(x + 70 + index * 17, y, disc_slot)));
        quads
    };
    let solid = TextRun::new(&Fill::solid(Argb::rgb(0x101820)), [0.0; 4], 1.0);
    let light = TextRun::new(&Fill::solid(Argb::rgb(0xF4F6FA)), [0.0; 4], 1.0);
    let gradient = |x: f32, y: f32| {
        TextRun::new(
            &Fill::linear(
                [0.3, 1.0],
                &[
                    Argb::rgb(0xD0102A),
                    Argb::rgb(0xF0C020),
                    Argb::rgb(0x1030C0),
                ],
            ),
            [x, y, x + 140.0, y + 16.0],
            0.85,
        )
    };
    let card = SurfaceMaterial::new(Argb::rgb(0x24364C)).rounded(8.0);
    let glass = SurfaceMaterial::new(Argb::WHITE.with_alpha(70))
        .rounded(10.0)
        .backdrop_blur(8.0);
    {
        let mut painter = Painter::new_premultiplied(&mut content);
        // Painted ground on the left; the right is left clear.
        painter.fill_rect(Rect::new(0, 0, 170, TH as i32), 0xE6E8EC);
        // 1. Over painted ground: uncorrected, then through the curve.
        assert!(frame.record_text(&mut painter, &solid, None, &row(10, 10)));
        assert!(frame.record_text(&mut painter, &solid, Some(&curve), &row(10, 30)));
        // 2. A gradient at part opacity over a recorded surface.
        for instance in instances(Rect::new(4, 54, 162, 60), &card).as_slice() {
            assert!(frame.record(&mut painter, instance));
        }
        assert!(frame.record_text(&mut painter, &light, Some(&curve), &row(10, 60)));
        assert!(frame.record_text(
            &mut painter,
            &gradient(10.0, 84.0),
            Some(&curve),
            &row(10, 84)
        ));
        // 3. Clipped through the middle of its glyphs.
        painter.push_clip(Rect::new(30, 126, 90, 9));
        assert!(frame.record_text(&mut painter, &solid, Some(&curve), &row(10, 122)));
        painter.pop_clip();
        // 4. Under a backdrop that blurs it.
        assert!(frame.record_text(&mut painter, &solid, None, &row(10, 150)));
        for instance in instances(Rect::new(50, 140, 100, 40), &glass).as_slice() {
            assert!(frame.record(&mut painter, instance));
        }
        // 5. On clear ground, with nothing behind it.
        assert!(frame.record_text(&mut painter, &gradient(175.0, 20.0), None, &row(175, 20)));
    }

    let mut want = WindowBuffer::new(TW, TH);
    frame.composite(
        &content,
        &mut Painter::new_premultiplied(&mut want),
        &mut EffectPainter::new(),
    );

    let (device, queue, info) = device();
    let mut renderer = EffectRenderer::new(&device, &queue);
    let draw = |renderer: &mut EffectRenderer, content: &WindowBuffer, frame: &EffectFrame| {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        renderer.encode(&mut encoder, content, frame);
        queue.submit([encoder.finish()]);
        renderer.read_back().expect("read back")
    };
    let got = draw(&mut renderer, &content, &frame);
    println!(
        "adapter: {} ({:?}, {:?})",
        info.name, info.backend, info.device_type
    );

    let parts = [
        (
            "painted ground, plain and curved",
            Rect::new(0, 0, 170, 52),
            1,
        ),
        ("gradient over a surface", Rect::new(0, 52, 170, 66), 2),
        ("clipped", Rect::new(0, 118, 170, 20), 1),
        ("under a backdrop", Rect::new(0, 138, 170, 62), 3),
        ("clear ground", Rect::new(170, 0, 150, 200), 1),
    ];
    let mut failures = Vec::new();
    for (name, rect, tolerance) in parts {
        let mut worst = (0, (0, 0));
        let mut drawn = false;
        for y in rect.y..rect.bottom() {
            for x in rect.x..rect.right() {
                let index = (y as u32 * TW + x as u32) as usize;
                let diff = difference(got[index], want.pixels[index]);
                if diff > worst.0 {
                    worst = (diff, (x, y));
                }
                drawn |= got[index] != content.pixels[index];
            }
        }
        let (diff, at) = worst;
        println!("{name:<36} max difference {diff} at {at:?}");
        if diff > tolerance {
            let index = (at.1 as u32 * TW + at.0 as u32) as usize;
            failures.push(format!(
                "{name}: {diff} at {at:?}: gpu {:#010x}, cpu {:#010x}",
                got[index], want.pixels[index]
            ));
        }
        // Not vacuous: the glyphs are in the frame the GPU drew and not in
        // the painted buffer, which holds no text at all.
        assert!(drawn, "{name} drew nothing");
    }
    assert!(failures.is_empty(), "{failures:#?}");

    // A second frame that adds one mask uploads only that region, and the
    // glyphs already in the texture still draw.
    frame.clear();
    content.pixels.fill(0);
    let extra = frame
        .atlas
        .get_or_insert([3, 0, 0, 0], 15, 15, &disc(15))
        .expect("fits");
    {
        let mut painter = Painter::new_premultiplied(&mut content);
        let quads = [
            GlyphQuad::new(230, 100, disc_slot),
            GlyphQuad::new(250, 100, extra),
        ];
        assert!(frame.record_text(&mut painter, &solid, None, &quads));
    }
    let mut want = WindowBuffer::new(TW, TH);
    frame.composite(
        &content,
        &mut Painter::new_premultiplied(&mut want),
        &mut EffectPainter::new(),
    );
    let got = draw(&mut renderer, &content, &frame);
    let second = got
        .iter()
        .zip(&want.pixels)
        .map(|(got, want)| difference(*got, *want))
        .max()
        .unwrap_or(0);
    println!(
        "{:<36} max difference {second}",
        "second frame, one new mask"
    );
    assert!(want.pixels.iter().any(|pixel| *pixel != 0));
    assert!(second <= 1, "the second frame differs by {second}");
}
