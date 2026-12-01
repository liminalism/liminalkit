// liminalkit-game: a layer's text drawn from its glyph outlines.
//
// The layer's warp mesh is drawn again with this shader. For each screen
// pixel it finds the glyphs near that point of the layer and works out how
// much of the pixel each outline covers, so text is sharp at any size and
// angle the layer is seen at. The method is the Slug algorithm.
//
// `lk_vector_sample` is `liminalkit_game::vector::VectorText::sample`, and
// the functions it calls are that file's functions of the same names,
// written again in the same order. Keep them so: the Rust is the
// specification.
//
// Bindings
//   group 0  binding 0  vector: target size, opacity, where things are
//            binding 1  words: outlines, instances and the cell grid, as
//                       `VectorText::pack` lays them out (storage)
//
// Vertex input is the layer mesh's: position in device pixels at location 0,
// the layer texel at location 1. Blend: premultiplied. No depth, no culling.

struct Vector {
    // target width, target height, opacity, first instance word
    view: vec4f,
    // columns, rows, cell size in layer pixels, first cell word
    grid: vec4f,
    unused: vec4f,
};

@group(0) @binding(0) var<uniform> vector: Vector;
@group(0) @binding(1) var<storage, read> words: array<vec4f>;

struct VectorIn {
    @location(0) pos: vec2f,
    @location(1) uv: vec2f,
};

struct VectorOut {
    @builtin(position) clip: vec4f,
    @location(0) @interpolate(linear) uv: vec2f,
};

@vertex
fn vs_vector(v: VectorIn) -> VectorOut {
    var o: VectorOut;
    o.clip = vec4f(
        v.pos.x / vector.view.x * 2.0 - 1.0,
        1.0 - v.pos.y / vector.view.y * 2.0,
        0.0,
        1.0,
    );
    o.uv = v.uv;
    return o;
}

// vector::crossings: which roots are real crossings, from three signs.
fn lk_crossings(y0: f32, y1: f32, y2: f32) -> u32 {
    let shift = select(0u, 2u, y0 > 0.0) + select(0u, 4u, y1 > 0.0) + select(0u, 8u, y2 > 0.0);
    return (0x2E74u >> shift) & 3u;
}

// vector::roots: the larger root from the sum, the other from the product,
// so that a nearly straight curve does not cancel itself into noise.
fn lk_roots(y0: f32, y1: f32, y2: f32) -> vec2f {
    let a = y0 - 2.0 * y1 + y2;
    let b = y0 - y1;
    let discriminant = sqrt(max(b * b - a * y0, 0.0));
    var q = b - discriminant;
    if (b >= 0.0) {
        q = b + discriminant;
    }
    if (q == 0.0) {
        return vec2f(0.0);
    }
    let from_product = y0 / q;
    var from_sum = from_product;
    if (a != 0.0) {
        from_sum = q / a;
    }
    if (b >= 0.0) {
        return vec2f(from_product, from_sum);
    }
    return vec2f(from_sum, from_product);
}

// The curve's point relative to the pixel, with the ray along +x.
fn lk_local(p: vec2f, point: vec2f, turned: bool) -> vec2f {
    let d = p - point;
    if (turned) {
        return vec2f(d.y, -d.x);
    }
    return d;
}

// vector::ray_coverage: (winding sum, weight).
fn lk_ray_coverage(band: vec4f, point: vec2f, per_unit: f32, turned: bool) -> vec2f {
    let first = u32(band.x);
    let count = u32(band.y);
    var coverage = 0.0;
    var weight = 0.0;
    for (var k = 0u; k < count; k++) {
        let a = words[first + 2u * k];
        let b = words[first + 2u * k + 1u];
        let p0 = lk_local(a.xy, point, turned);
        let p1 = lk_local(a.zw, point, turned);
        let p2 = lk_local(b.xy, point, turned);
        if (max(max(p0.x, p1.x), p2.x) * per_unit < -0.5) {
            break;
        }
        let code = lk_crossings(p0.y, p1.y, p2.y);
        if (code == 0u) {
            continue;
        }
        let t = lk_roots(p0.y, p1.y, p2.y);
        let quadratic = p0.x - 2.0 * p1.x + p2.x;
        let linear = p0.x - p1.x;
        if ((code & 1u) != 0u) {
            let x = ((quadratic * t.x - 2.0 * linear) * t.x + p0.x) * per_unit;
            coverage += clamp(x + 0.5, 0.0, 1.0);
            weight = max(weight, clamp(1.0 - abs(x) * 2.0, 0.0, 1.0));
        }
        if (code > 1u) {
            let x = ((quadratic * t.y - 2.0 * linear) * t.y + p0.x) * per_unit;
            coverage -= clamp(x + 0.5, 0.0, 1.0);
            weight = max(weight, clamp(1.0 - abs(x) * 2.0, 0.0, 1.0));
        }
    }
    return vec2f(coverage, weight);
}

// vector::glyph_coverage with vector::combine.
fn lk_glyph_coverage(glyph: u32, point: vec2f, per_unit: vec2f) -> f32 {
    let bounds = words[glyph];
    let table = words[glyph + 1u];
    let bands = table.z;
    let across = clamp(
        floor((point.y - bounds.y) / max(bounds.w - bounds.y, 1e-6) * bands),
        0.0,
        bands - 1.0,
    );
    let h = lk_ray_coverage(words[u32(table.x + across)], point, per_unit.x, false);
    let along = clamp(
        floor((point.x - bounds.x) / max(bounds.z - bounds.x, 1e-6) * bands),
        0.0,
        bands - 1.0,
    );
    let v = lk_ray_coverage(words[u32(table.y + along)], point, per_unit.y, true);
    let weighted = abs(h.x * h.y + v.x * v.y) / max(h.y + v.y, 1.0 / 65536.0);
    return clamp(max(weighted, min(abs(h.x), abs(v.x))), 0.0, 1.0);
}

// vector::VectorText::sample. `footprint` is the layer pixels one screen
// pixel spans along each layer axis.
fn lk_vector_sample(uv: vec2f, footprint: vec2f) -> vec4f {
    let columns = vector.grid.x;
    let rows = vector.grid.y;
    if (columns < 1.0 || rows < 1.0) {
        return vec4f(0.0);
    }
    let column = clamp(floor(uv.x / vector.grid.z), 0.0, columns - 1.0);
    let row = clamp(floor(uv.y / vector.grid.z), 0.0, rows - 1.0);
    let entry = words[u32(vector.grid.w + row * columns + column)];
    let list = u32(entry.x);
    let count = u32(entry.y);
    var color = vec4f(0.0);
    for (var k = 0u; k < count; k++) {
        let index = words[list + k].x;
        let at = u32(vector.view.w + index * 3.0);
        let rect = words[at];
        let place = words[at + 1u];
        let ink = words[at + 2u];
        if (uv.x < rect.x || uv.y < rect.y || uv.x >= rect.z || uv.y >= rect.w) {
            continue;
        }
        let scale = place.z;
        let point = vec2f((uv.x - place.x) / scale, (place.y - uv.y) / scale);
        let per_unit = vec2f(scale) / max(footprint, vec2f(1e-6));
        let coverage = lk_glyph_coverage(u32(place.w), point, per_unit);
        color += ink * coverage * (1.0 - color.a);
    }
    return color;
}

@fragment
fn fs_vector(v: VectorOut) -> @location(0) vec4f {
    // Taken here, outside any branch or loop, as derivatives must be.
    let footprint = abs(dpdx(v.uv)) + abs(dpdy(v.uv));
    return lk_vector_sample(v.uv, footprint) * vector.view.z;
}
