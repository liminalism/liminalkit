// liminalkit-effects: glyphs from a coverage atlas, one pixel at a time.
//
// The `GlyphQuad` and `TextRun` structs are prepended by
// `liminalkit_effects::gpu::text_wgsl` from their `LAYOUT` tables, the same
// tables the Rust side packs its bytes from.
//
// `lk_text_fill` is `glyph::TextRun::fill_at` and `fs_glyph` is
// `glyph::pixel`, written again in the same order. Keep them so: the Rust
// functions are the specification and a GPU frame is compared against them.
//
// Colour is sRGB-encoded and the output premultiplied, onto a UNORM target,
// so the blend is the one the CPU does. Coverage is corrected by one lookup
// in the run's curve and by nothing else.
//
// Bindings
//   group 0  binding 0  quads, one `GlyphQuad` per glyph (storage)
//            binding 1  runs, one `TextRun` per run (storage)
//            binding 2  view: the target's size in pixels (uniform)
//            binding 3  atlas: glyph coverage, one channel (unfilterable)
//            binding 4  curves: 256 texels wide, one row per curve
//
// Draw
//   vs_glyph + fs_glyph  six vertices per quad, instance_index picks it

struct View {
    // width, height, unused, unused
    size: vec4f,
};

@group(0) @binding(0) var<storage, read> quads: array<GlyphQuad>;
@group(0) @binding(1) var<storage, read> runs: array<TextRun>;
@group(0) @binding(2) var<uniform> view: View;
@group(0) @binding(3) var atlas: texture_2d<f32>;
@group(0) @binding(4) var curves: texture_2d<f32>;

struct GlyphOut {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) index: u32,
};

// Two triangles: which corners of the quad vertex `vertex` is at.
fn lk_text_corner(vertex: u32) -> vec2<bool> {
    let k = vertex % 6u;
    return vec2<bool>(k == 1u || k == 4u || k == 5u, k == 2u || k == 3u || k == 5u);
}

fn lk_text_stop(run: TextRun, index: i32) -> vec4f {
    switch index {
        case 0: { return run.stop0; }
        case 1: { return run.stop1; }
        case 2: { return run.stop2; }
        default: { return run.stop3; }
    }
}

// glyph::TextRun::fill_at
fn lk_text_fill(p: vec2f, run: TextRun) -> vec4f {
    let mode = run.gradient.x;
    if (mode < 0.5) {
        return run.stop0;
    }
    let half_size = (run.fill_rect.zw - run.fill_rect.xy) / 2.0;
    let from_centre = p - (run.fill_rect.xy + run.fill_rect.zw) / 2.0;
    var t: f32;
    if (mode < 1.5) {
        let direction = run.gradient.yz;
        let extent = 2.0 * (abs(direction.x) * half_size.x + abs(direction.y) * half_size.y);
        let along = from_centre.x * direction.x + from_centre.y * direction.y;
        t = along / max(extent, 1e-6) + 0.5;
    } else {
        let x = from_centre.x / max(half_size.x, 1e-6);
        let y = from_centre.y / max(half_size.y, 1e-6);
        t = sqrt(x * x + y * y);
    }
    t = clamp(t, 0.0, 1.0);
    let count = clamp(i32(run.gradient.w), 1, 4);
    let last = f32(max(count - 1, 1));
    var color = run.stop0;
    for (var index = 1; index < count; index++) {
        let from_at = f32(index - 1) / last;
        let to_at = f32(index) / last;
        let local = clamp((t - from_at) / max(to_at - from_at, 1e-6), 0.0, 1.0);
        color = color + (lk_text_stop(run, index) - color) * local;
    }
    return color;
}

// One quad per glyph, cut to its run's clip. Both are whole pixels, so
// cutting the quad confines drawing exactly as a scissor rectangle would,
// and glyphs of runs with different clips can share a draw.
@vertex
fn vs_glyph(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> GlyphOut {
    let quad = quads[index];
    let run = runs[u32(quad.atlas.z)];
    let low = max(quad.rect.xy, run.clip.xy);
    let high = max(min(quad.rect.zw, run.clip.zw), low);
    let at = select(low, high, lk_text_corner(vertex));
    var out_vertex: GlyphOut;
    out_vertex.position = vec4f(
        at.x / view.size.x * 2.0 - 1.0,
        1.0 - at.y / view.size.y * 2.0,
        0.0,
        1.0,
    );
    out_vertex.index = index;
    return out_vertex;
}

// glyph::pixel. The fragment's position is the pixel's centre.
@fragment
fn fs_glyph(v: GlyphOut) -> @location(0) vec4f {
    let quad = quads[v.index];
    let run = runs[u32(quad.atlas.z)];
    let pixel = floor(v.position.xy);
    let texel = vec2i(pixel - quad.rect.xy + quad.atlas.xy);
    var coverage = i32(textureLoad(atlas, texel, 0).r * 255.0 + 0.5);
    let row = i32(run.params.y);
    if (run.params.y >= 0.0) {
        coverage = i32(textureLoad(curves, vec2i(coverage, row), 0).r * 255.0 + 0.5);
    }
    let color = lk_text_fill(pixel + vec2f(0.5), run);
    let rgb = floor(clamp(color.rgb, vec3f(0.0), vec3f(1.0)) * 255.0 + 0.5) / 255.0;
    let opacity = clamp(run.params.x, 0.0, 1.0);
    let alpha = clamp(floor(f32(coverage) * color.a * opacity + 0.5), 0.0, 255.0) / 255.0;
    return vec4f(rgb * alpha, alpha);
}
