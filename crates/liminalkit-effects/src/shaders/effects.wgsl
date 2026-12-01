// liminalkit-effects: surfaces, shadows and backdrops, one pixel at a time.
//
// The `Instance` struct is prepended by `liminalkit_effects::gpu::effects_wgsl`
// from `Instance::LAYOUT`, the same table the Rust side packs its bytes from.
//
// Every function named `lk_<name>` here is `liminalkit_effects::shade::<name>`
// (or `sdf::<name>`, `blur::<name>`, `paint::pack`) written again, line for
// line, in the same order and with the same guards. Keep them so: the CPU
// kernels are the specification and a GPU frame is compared against them.
//
// Colour is sRGB-encoded and premultiplied throughout, and the target is a
// UNORM texture: blending happens on encoded values, as liminalkit does.
//
// Bindings
//   group 0  binding 0  instances, one `Instance` per drawn thing (storage)
//            binding 1  clips, one `vec4i` [left, top, right, bottom] each
//            binding 2  view: the target's size in pixels (uniform)
//   group 1  binding 0  blur_source: the texture a blur pass reads, and the
//                       blurred cells a backdrop samples (unfilterable float)
//            binding 1  blur: where the cells sit (uniform, dynamic offset)
//
// Draws
//   vs_instance + fs_instance  six vertices per instance, instance_index
//                              picks the block; surfaces and shadows
//   vs_instance + fs_backdrop  one backdrop instance over its blurred cells
//   vs_full + fs_blur_shrink   average the frame down into cells
//   vs_full + fs_blur_box      one box pass along `blur.axis`

struct View {
    // width, height, unused, unused
    size: vec4f,
};

struct Blur {
    // origin x, origin y (frame pixels), frame pixels per cell, box half-width
    area: vec4i,
    // cells across, cells down, frame width, frame height
    cells: vec4i,
    // the box pass's direction: (1, 0) along x, (0, 1) along y
    axis: vec4i,
};

@group(0) @binding(0) var<storage, read> instances: array<Instance>;
@group(0) @binding(1) var<storage, read> clips: array<vec4i>;
@group(0) @binding(2) var<uniform> view: View;
@group(1) @binding(0) var blur_source: texture_2d<f32>;
@group(1) @binding(1) var<uniform> blur: Blur;

// shade::LIGHT
const LK_LIGHT: vec2f = vec2f(-0.5, -0.8660254);
// sdf::SHADOW_SLICES
const LK_SHADOW_SLICES: i32 = 4;
const LK_TAU: f32 = 6.2831855;
const LK_FRAC_1_SQRT_2: f32 = 0.70710677;

// ---------------------------------------------------------------- instance

// Instance::kind: 0 surface, 1 shadow, 2 backdrop.
fn lk_kind(i: Instance) -> i32 {
    let kind = i32(i.extra.x);
    if (kind == 1 || kind == 2) {
        return kind;
    }
    return 0;
}

// Instance::reach
fn lk_reach(i: Instance) -> f32 {
    if (lk_kind(i) == 1) {
        return 3.0 * i.extra.z;
    }
    var border = 0.0;
    if (i.border_color.a > 0.0) {
        border = i.border.x * i.border.y;
    }
    var ring = 0.0;
    if (i.ring_color.a > 0.0 && i.ring.y > 0.0) {
        ring = i.ring.x + i.ring.y;
    }
    return max(max(border, ring), 0.0);
}

// Instance::pixel_bounds, as floats.
fn lk_pixel_bounds(i: Instance) -> vec4f {
    let reach = lk_reach(i) + 0.5;
    return vec4f(floor(i.rect.xy - vec2f(reach)), ceil(i.rect.zw + vec2f(reach)));
}

// Instance::is_empty
fn lk_is_empty(i: Instance) -> bool {
    return !(i.rect.z > i.rect.x && i.rect.w > i.rect.y && i.light.w > 0.0);
}

fn lk_stop(i: Instance, index: i32) -> vec4f {
    switch index {
        case 0: { return i.stop0; }
        case 1: { return i.stop1; }
        case 2: { return i.stop2; }
        default: { return i.stop3; }
    }
}

// ---------------------------------------------------------------- sdf

// sdf::corner_for
fn lk_corner_for(from_centre: vec2f, radii: vec4f) -> f32 {
    if (from_centre.y < 0.0) {
        return select(radii.y, radii.x, from_centre.x < 0.0);
    }
    return select(radii.z, radii.w, from_centre.x < 0.0);
}

// sdf::rounded_rect_distance4
fn lk_distance(p: vec2f, rect: vec4f, radii: vec4f) -> f32 {
    let half_size = (rect.zw - rect.xy) / 2.0;
    let from_centre = p - (rect.xy + rect.zw) / 2.0;
    let corner = max(min(min(lk_corner_for(from_centre, radii), half_size.x), half_size.y), 0.0);
    let q = abs(from_centre) - (half_size - vec2f(corner));
    let outside = max(q, vec2f(0.0));
    return sqrt(outside.x * outside.x + outside.y * outside.y) + min(max(q.x, q.y), 0.0) - corner;
}

// sdf::coverage
fn lk_coverage(d: f32) -> f32 {
    return clamp(0.5 - d, 0.0, 1.0);
}

// sdf::erf
fn lk_erf(x: f32) -> f32 {
    let a = abs(x);
    var poly = 1.0 + (0.278393 + (0.230389 + 0.078108 * a * a) * a) * a;
    poly = poly * poly;
    return select(1.0, -1.0, x < 0.0) * (1.0 - 1.0 / (poly * poly));
}

// sdf::gaussian
fn lk_gaussian(x: f32, sigma: f32) -> f32 {
    return exp(-(x * x) / (2.0 * sigma * sigma)) / (sqrt(LK_TAU) * sigma);
}

// sdf::shadow_row
fn lk_shadow_row(from_centre: vec2f, half_size: vec2f, radii: vec4f, sigma: f32) -> f32 {
    let corner = max(min(min(lk_corner_for(from_centre, radii), half_size.x), half_size.y), 0.0);
    let into_corner = min(half_size.y - corner - abs(from_centre.y), 0.0);
    let reach = half_size.x - corner + sqrt(max(corner * corner - into_corner * into_corner, 0.0));
    let scale = LK_FRAC_1_SQRT_2 / sigma;
    let left = 0.5 + 0.5 * lk_erf((from_centre.x - reach) * scale);
    let right = 0.5 + 0.5 * lk_erf((from_centre.x + reach) * scale);
    return right - left;
}

// sdf::shadow
fn lk_shadow(p: vec2f, rect: vec4f, radii: vec4f, sigma: f32) -> f32 {
    if (sigma < 0.05) {
        return lk_coverage(lk_distance(p, rect, radii));
    }
    let half_size = (rect.zw - rect.xy) / 2.0;
    if (half_size.x <= 0.0 || half_size.y <= 0.0) {
        return 0.0;
    }
    let from_centre = p - (rect.xy + rect.zw) / 2.0;
    // The part of the kernel, centred on this pixel, that the rectangle's
    // rows can fall under: three deviations either way.
    let low = from_centre.y - half_size.y;
    let high = from_centre.y + half_size.y;
    let start = clamp(-3.0 * sigma, low, high);
    let end = clamp(3.0 * sigma, low, high);
    let stride = (end - start) / f32(LK_SHADOW_SLICES);
    var y = start + stride * 0.5;
    var sum = 0.0;
    for (var slice = 0; slice < LK_SHADOW_SLICES; slice++) {
        let row = vec2f(from_centre.x, from_centre.y - y);
        sum += lk_shadow_row(row, half_size, radii, sigma) * lk_gaussian(y, sigma) * stride;
        y += stride;
    }
    return clamp(sum, 0.0, 1.0);
}

// ---------------------------------------------------------------- shade

// shade::smoothstep
fn lk_smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = clamp((x - low) / (high - low), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// shade::toward_white
fn lk_toward_white(rgb: vec3f, amount: f32) -> vec3f {
    return rgb + (vec3f(1.0) - rgb) * amount;
}

// shade::over
fn lk_over(color: vec4f, amount: f32, under: vec4f) -> vec4f {
    let alpha = color.a * amount;
    let keep = 1.0 - alpha;
    return vec4f(color.rgb * alpha + under.rgb * keep, alpha + under.a * keep);
}

// shade::tint, returning the colour and the alpha together.
fn lk_tint(rgb: vec3f, alpha: f32, color: vec4f, amount: f32) -> vec4f {
    let by = clamp(color.a * amount, 0.0, 1.0);
    let mixed = rgb + (color.rgb - rgb) * by;
    return vec4f(mixed, alpha + (1.0 - alpha) * by);
}

// shade::saturate
fn lk_saturate(color: vec4f, saturation: f32) -> vec4f {
    if (saturation == 1.0) {
        return color;
    }
    let grey = 0.299 * color.r + 0.587 * color.g + 0.114 * color.b;
    let top = max(color.a, 0.0);
    let rgb = clamp(vec3f(grey) + (color.rgb - vec3f(grey)) * saturation, vec3f(0.0), vec3f(top));
    return vec4f(rgb, color.a);
}

// shade::grain: integer arithmetic on the pixel's coordinates, so every
// renderer gives every pixel the same value.
fn lk_grain(p: vec2f) -> f32 {
    let x = u32(i32(floor(p.x)));
    let y = u32(i32(floor(p.y)));
    var h = (x * 0x9E3779B1u) ^ (y * 0x85EBCA77u);
    h ^= h >> 15u;
    h = h * 0x2C1B3C6Du;
    h ^= h >> 12u;
    h = h * 0x297A2D39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / 16777216.0;
}

// shade::normal
fn lk_normal(p: vec2f, i: Instance) -> vec2f {
    let g = vec2f(
        lk_distance(p + vec2f(0.5, 0.0), i.rect, i.radii) - lk_distance(p + vec2f(-0.5, 0.0), i.rect, i.radii),
        lk_distance(p + vec2f(0.0, 0.5), i.rect, i.radii) - lk_distance(p + vec2f(0.0, -0.5), i.rect, i.radii),
    );
    let size = sqrt(g.x * g.x + g.y * g.y);
    if (size < 1e-6) {
        return vec2f(0.0);
    }
    return g / size;
}

// shade::gradient_at
fn lk_gradient_at(t: f32, i: Instance) -> vec4f {
    let count = clamp(i32(i.gradient.w), 1, 4);
    var color = i.stop0;
    for (var index = 1; index < count; index++) {
        let from_at = i.stop_at[index - 1];
        let to_at = i.stop_at[index];
        let local = clamp((t - from_at) / max(to_at - from_at, 1e-6), 0.0, 1.0);
        color = color + (lk_stop(i, index) - color) * local;
    }
    return color;
}

// shade::fill
fn lk_fill(p: vec2f, i: Instance) -> vec4f {
    let mode = i32(i.gradient.x);
    if (mode != 1 && mode != 2) {
        return i.stop0;
    }
    let half_size = (i.rect.zw - i.rect.xy) / 2.0;
    let from_centre = p - (i.rect.xy + i.rect.zw) / 2.0;
    var t: f32;
    if (mode == 1) {
        let direction = i.gradient.yz;
        let extent = 2.0 * (abs(direction.x) * half_size.x + abs(direction.y) * half_size.y);
        let along = from_centre.x * direction.x + from_centre.y * direction.y;
        t = along / max(extent, 1e-6) + 0.5;
    } else {
        let x = from_centre.x / max(half_size.x, 1e-6);
        let y = from_centre.y / max(half_size.y, 1e-6);
        t = sqrt(x * x + y * y);
    }
    return lk_gradient_at(clamp(t, 0.0, 1.0), i);
}

// shade::bent
fn lk_bent(p: vec2f, i: Instance, channel: f32) -> vec2f {
    let bend = i.tone.w;
    let spread = max(i.border.w, 0.0);
    let reach = bend + spread;
    if (reach <= 0.0) {
        return p;
    }
    let d = lk_distance(p, i.rect, i.radii);
    let near = clamp(1.0 + d / (2.0 * reach), 0.0, 1.0);
    if (near <= 0.0) {
        return p;
    }
    let n = lk_normal(p, i);
    let by = (bend + channel * spread) * near * near;
    return p - n * by;
}

// shade::backdrop_sample_at
fn lk_backdrop_sample_at(p: vec2f, i: Instance) -> vec2f {
    return lk_bent(p, i, 0.0);
}

// shade::shadow_pixel
fn lk_shadow_pixel(p: vec2f, i: Instance) -> vec4f {
    let color = i.stop0;
    let alpha = color.a * i.light.w * lk_shadow(p, i.rect, i.radii, i.extra.z);
    return vec4f(color.rgb * alpha, alpha);
}

// The light along the inner edge, from shade::surface.
fn lk_rim(p: vec2f, i: Instance, d: f32, lit: f32, rgb_in: vec3f) -> vec3f {
    let rim_width = i.edge.z;
    if (!(d <= 0.0 && rim_width > 0.0)) {
        return rgb_in;
    }
    let rim = clamp(1.0 + d / rim_width, 0.0, 1.0);
    if (!(rim > 0.0)) {
        return rgb_in;
    }
    var rgb = lk_toward_white(rgb_in, rim * (1.0 - lit) * i.edge.x);
    let keep = 1.0 - rim * lit * i.edge.y;
    rgb = rgb * keep;
    if (i.edge.w > 0.0) {
        let n = lk_normal(p, i);
        let facing = max(n.x * LK_LIGHT.x + n.y * LK_LIGHT.y, 0.0);
        rgb = lk_toward_white(rgb, rim * facing * facing * i.edge.w);
    }
    return rgb;
}

// How much of the sweep's colour a pixel takes, from shade::surface.
fn lk_sweep_amount(p: vec2f, i: Instance) -> f32 {
    let along = i.sweep.x * p.x + i.sweep.y * p.y - i.sweep.z;
    let width = max(i.sweep.w, 1e-3);
    if (i.extra.y >= 0.5) {
        // A stripe `width` wide, then a gap as wide; how far inside the
        // stripe this pixel is gives its edge one pixel of softness.
        let phase = along / (2.0 * width);
        let wrapped = phase - floor(phase);
        let inside = (0.25 - abs(wrapped - 0.25)) * 2.0 * width;
        return clamp(0.5 + inside, 0.0, 1.0);
    }
    let across = along / width;
    let bell = max(1.0 - across * across, 0.0);
    return bell * bell;
}

// shade::surface. `has_behind` stands for the Rust `Option`.
fn lk_surface(p: vec2f, i: Instance, behind: vec4f, has_behind: bool) -> vec4f {
    let d = lk_distance(p, i.rect, i.radii);
    if (d > lk_reach(i) + 0.5) {
        return vec4f(0.0);
    }
    let height = max(i.rect.w - i.rect.y, 1e-6);
    let y = clamp((p.y - i.rect.y) / height, 0.0, 1.0);
    // Down the surface as the light sees it: 0 at the lit end.
    let lit = select(y, 1.0 - y, i.light.z >= 0.5);

    let filled = lk_fill(p, i);
    var rgb = filled.rgb;
    var alpha = filled.a;
    if (has_behind) {
        // The fill over what is behind, both premultiplied, then back to
        // straight colour for the steps below.
        let seen = lk_saturate(behind, i.extra.w);
        let under = 1.0 - alpha;
        let out_alpha = alpha + seen.a * under;
        if (out_alpha > 0.0) {
            rgb = (rgb * alpha + seen.rgb * under) / out_alpha;
        }
        alpha = out_alpha;
    }

    // Body gradient: brighter at the lit end, darker at the other.
    if (i.light.x != 0.0) {
        rgb = rgb * (1.0 + i.light.x * (1.0 - 2.0 * lit));
    }
    // Gloss: the lit half, whitened.
    if (i.light.y > 0.0) {
        rgb = lk_toward_white(rgb, i.light.y * (1.0 - lk_smoothstep(0.3, 0.7, lit)));
    }

    rgb = lk_rim(p, i, d, lit, rgb);

    // Inner shadow: the edge's own shadow, cast inwards.
    if (i.inner_color.a > 0.0) {
        let cast_from = p - i.inner.xy;
        let depth = lk_distance(cast_from, i.rect, i.radii) + i.inner.w;
        let fall = clamp(1.0 + depth / max(i.inner.z, 1e-3), 0.0, 1.0);
        let tinted = lk_tint(rgb, alpha, i.inner_color, fall * fall);
        rgb = tinted.rgb;
        alpha = tinted.a;
    }

    // Sweep: a band or stripes across the surface.
    if (i.sweep_color.a > 0.0) {
        let tinted = lk_tint(rgb, alpha, i.sweep_color, lk_sweep_amount(p, i));
        rgb = tinted.rgb;
        alpha = tinted.a;
    }

    // Ripple: a disc spreading from a point.
    if (i.ripple_color.a > 0.0) {
        let offset = p - i.ripple.xy;
        let from_centre = sqrt(offset.x * offset.x + offset.y * offset.y);
        let amount = clamp((i.ripple.z - from_centre) / max(i.ripple.w, 1e-3) + 0.5, 0.0, 1.0);
        let tinted = lk_tint(rgb, alpha, i.ripple_color, amount);
        rgb = tinted.rgb;
        alpha = tinted.a;
    }

    if (i.tone.x > 0.0) {
        rgb = lk_toward_white(rgb, i.tone.x);
    } else if (i.tone.x < 0.0) {
        rgb = rgb * max(1.0 + i.tone.x, 0.0);
    }
    if (i.tone.y > 0.0) {
        let grey = 0.299 * rgb.r + 0.587 * rgb.g + 0.114 * rgb.b;
        rgb = rgb + (vec3f(grey) - rgb) * min(i.tone.y, 1.0);
    }
    if (i.tone.z > 0.0) {
        let noise = (lk_grain(p) - 0.5) * i.tone.z;
        rgb = rgb + vec3f(noise);
    }

    let covered = clamp(alpha, 0.0, 1.0) * lk_coverage(d);
    var result = vec4f(clamp(rgb, vec3f(0.0), vec3f(1.0)) * covered, covered);

    // The border, over the fill.
    if (i.border_color.a > 0.0 && i.border.x > 0.0) {
        let outer = i.border.x * i.border.y;
        let inner_edge = outer - i.border.x;
        let band = max(lk_coverage(d - outer) - lk_coverage(d - inner_edge), 0.0);
        let k = 1.0 + i.border.z * (1.0 - 2.0 * y);
        let color = vec4f(clamp(i.border_color.rgb * k, vec3f(0.0), vec3f(1.0)), i.border_color.a);
        result = lk_over(color, band, result);
    }

    // The focus ring, over everything.
    if (i.ring_color.a > 0.0 && i.ring.y > 0.0) {
        let band = max(lk_coverage(d - i.ring.x - i.ring.y) - lk_coverage(d - i.ring.x), 0.0);
        result = lk_over(i.ring_color, band, result);
    }

    return result * i.light.w;
}

// shade::pixel
fn lk_pixel(p: vec2f, i: Instance) -> vec4f {
    if (lk_kind(i) == 1) {
        return lk_shadow_pixel(p, i);
    }
    return lk_surface(p, i, vec4f(0.0), false);
}

// shade::pixel_over
fn lk_pixel_over(p: vec2f, i: Instance, behind: vec4f) -> vec4f {
    return lk_surface(p, i, behind, true);
}

// paint::pack, kept as floats: each channel rounded to the nearest byte and
// held within alpha, so that what is blended is what the CPU blends.
fn lk_pack(c: vec4f) -> vec4f {
    let bytes = floor(clamp(c, vec4f(0.0), vec4f(1.0)) * 255.0 + 0.5);
    if (bytes.a == 0.0) {
        return vec4f(0.0);
    }
    return vec4f(min(bytes.rgb, vec3f(bytes.a)), bytes.a) / 255.0;
}

// ---------------------------------------------------------------- blur

// One cell of the blurred copy; outside the copy it repeats the edge.
fn lk_cell(x: i32, y: i32) -> vec4f {
    let at = clamp(vec2i(x, y), vec2i(0), blur.cells.xy - vec2i(1));
    return textureLoad(blur_source, at, 0);
}

// BlurBuffer::sample: the four nearest cells, weighted.
fn lk_blur_sample(p: vec2f) -> vec4f {
    if (blur.cells.x <= 0 || blur.cells.y <= 0) {
        return vec4f(0.0);
    }
    let factor = f32(blur.area.z);
    // A cell's centre is at half a cell.
    let x = (p.x - f32(blur.area.x)) / factor - 0.5;
    let y = (p.y - f32(blur.area.y)) / factor - 0.5;
    let x0 = floor(x);
    let y0 = floor(y);
    let fx = x - x0;
    let fy = y - y0;
    let column = i32(x0);
    let row = i32(y0);
    let a = lk_cell(column, row);
    let b = lk_cell(column + 1, row);
    let c = lk_cell(column, row + 1);
    let d = lk_cell(column + 1, row + 1);
    let top = a + (b - a) * fx;
    let bottom = c + (d - c) * fx;
    return top + (bottom - top) * fy;
}

// ---------------------------------------------------------------- stages

struct InstanceOut {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) index: u32,
};

// Two triangles: which corners of the quad vertex `vertex` is at.
fn lk_quad_corner(vertex: u32) -> vec2<bool> {
    let k = vertex % 6u;
    return vec2<bool>(k == 1u || k == 4u || k == 5u, k == 2u || k == 3u || k == 5u);
}

// One quad per instance: the whole pixels its bounds touch, cut to its clip.
// The clip is whole pixels too, so cutting the quad confines drawing exactly
// as a scissor rectangle would, and instances with different clips can share
// a draw.
@vertex
fn vs_instance(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> InstanceOut {
    let i = instances[index];
    let clip = vec4f(clips[index]);
    let bounds = lk_pixel_bounds(i);
    let low = max(bounds.xy, clip.xy);
    var high = max(min(bounds.zw, clip.zw), low);
    if (lk_is_empty(i)) {
        high = low;
    }
    let at = select(low, high, lk_quad_corner(vertex));
    var out_vertex: InstanceOut;
    out_vertex.position = vec4f(
        at.x / view.size.x * 2.0 - 1.0,
        1.0 - at.y / view.size.y * 2.0,
        0.0,
        1.0,
    );
    out_vertex.index = index;
    return out_vertex;
}

// A surface or a shadow. The fragment's position is the pixel's centre.
@fragment
fn fs_instance(v: InstanceOut) -> @location(0) vec4f {
    return lk_pack(lk_pixel(v.position.xy, instances[v.index]));
}

// A backdrop, over the blurred cells bound to group 1.
@fragment
fn fs_backdrop(v: InstanceOut) -> @location(0) vec4f {
    let i = instances[v.index];
    let p = v.position.xy;
    var behind = lk_blur_sample(lk_backdrop_sample_at(p, i));
    // shade::backdrop_fringe_at and shade::fringed: red bent less than
    // green, blue more, each colour from its own place.
    if (i.border.w > 0.0) {
        let red = lk_blur_sample(lk_bent(p, i, -1.0));
        let blue = lk_blur_sample(lk_bent(p, i, 1.0));
        behind = vec4f(red.r, behind.g, blue.b, max(max(red.a, behind.a), blue.a));
    }
    return lk_pack(lk_pixel_over(p, i, behind));
}

// One triangle over the whole viewport.
@vertex
fn vs_full(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32((vertex << 1u) & 2u), f32(vertex & 2u));
    return vec4f(corner * 2.0 - 1.0, 0.0, 1.0);
}

// BlurBuffer::capture's shrinking: each cell the average of the frame
// pixels under it, the frame's edge repeated past it.
@fragment
fn fs_blur_shrink(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let cell = vec2i(floor(position.xy));
    let factor = blur.area.z;
    let last = blur.cells.zw - vec2i(1);
    var sum = vec4f(0.0);
    for (var sub_y = 0; sub_y < factor; sub_y++) {
        for (var sub_x = 0; sub_x < factor; sub_x++) {
            let at = blur.area.xy + cell * factor + vec2i(sub_x, sub_y);
            sum += textureLoad(blur_source, clamp(at, vec2i(0), last), 0);
        }
    }
    return sum * (1.0 / f32(factor * factor));
}

// blur::box_line: a box of half-width `blur.area.w` cells along `blur.axis`,
// the ends repeated.
@fragment
fn fs_blur_box(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let cell = vec2i(floor(position.xy));
    let reach = blur.area.w;
    let last = blur.cells.xy - vec2i(1);
    var sum = vec4f(0.0);
    for (var k = -reach; k <= reach; k++) {
        sum += textureLoad(blur_source, clamp(cell + blur.axis.xy * k, vec2i(0), last), 0);
    }
    return sum * (1.0 / f32(2 * reach + 1));
}
