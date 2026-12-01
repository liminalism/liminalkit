// liminalkit-gpu: everything around the effects. The painted frame on top,
// the tiles an `EffectFrame` lifted out of it, and the copy to the window.
//
// Pixels are liminalkit's own: `0xAARRGGBB` words, premultiplied and
// sRGB-encoded (or XRGB with a zero top byte, from a frame with no effects).
// Read as little-endian bytes they are B, G, R, A, which is what a
// `Bgra8Unorm` texture holds; a tile's words are unpacked here by hand.
//
// Bindings
//   group 0  binding 0  frame_source: the painted frame, or the drawn frame
//                       being copied to the window (any float texture)
//   group 1  binding 0  tiles: one `Tile` per lifted rectangle (storage)
//            binding 1  tile_pixels: every tile's words, end to end (storage)
//            binding 2  view: the target's size in pixels (uniform)
//
// Draws
//   vs_full + fs_copy      the source as it is: the frame on top of the
//                          effects (premultiplied blending), or the drawn
//                          frame onto a premultiplied swapchain (none)
//   vs_full + fs_opaque    an XRGB frame onto the swapchain, alpha set to 1
//   vs_full + fs_straight  the drawn frame onto a straight-alpha swapchain
//   vs_tile + fs_tile      six vertices per tile, premultiplied blending

struct View {
    // width, height, unused, unused
    size: vec4f,
};

struct Tile {
    // left, top, right, bottom
    rect: vec4i,
    // where the tile's words start in `tile_pixels`; the rest unused
    offset: vec4u,
};

@group(0) @binding(0) var frame_source: texture_2d<f32>;
@group(1) @binding(0) var<storage, read> tiles: array<Tile>;
@group(1) @binding(1) var<storage, read> tile_pixels: array<u32>;
@group(1) @binding(2) var<uniform> view: View;

// One triangle over the whole viewport.
@vertex
fn vs_full(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32((vertex << 1u) & 2u), f32(vertex & 2u));
    return vec4f(corner * 2.0 - 1.0, 0.0, 1.0);
}

fn lk_source(position: vec4f) -> vec4f {
    return textureLoad(frame_source, vec2i(floor(position.xy)), 0);
}

@fragment
fn fs_copy(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return lk_source(position);
}

@fragment
fn fs_opaque(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return vec4f(lk_source(position).rgb, 1.0);
}

@fragment
fn fs_straight(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let p = lk_source(position);
    if (p.a <= 0.0) {
        return vec4f(0.0);
    }
    return vec4f(min(p.rgb / p.a, vec3f(1.0)), p.a);
}

struct TileOut {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) index: u32,
};

// The tile's rectangle, cut to the target.
@vertex
fn vs_tile(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> TileOut {
    let rect = vec4f(tiles[index].rect);
    let low = max(rect.xy, vec2f(0.0));
    let high = max(min(rect.zw, view.size.xy), low);
    let k = vertex % 6u;
    let corner = vec2<bool>(k == 1u || k == 4u || k == 5u, k == 2u || k == 3u || k == 5u);
    let at = select(low, high, corner);
    var out_vertex: TileOut;
    out_vertex.position = vec4f(
        at.x / view.size.x * 2.0 - 1.0,
        1.0 - at.y / view.size.y * 2.0,
        0.0,
        1.0,
    );
    out_vertex.index = index;
    return out_vertex;
}

// The tile's word for this pixel, as premultiplied [r, g, b, a].
@fragment
fn fs_tile(v: TileOut) -> @location(0) vec4f {
    let tile = tiles[v.index];
    let at = vec2i(floor(v.position.xy));
    let width = tile.rect.z - tile.rect.x;
    let word = tile.offset.x + u32((at.y - tile.rect.y) * width + (at.x - tile.rect.x));
    let pixel = tile_pixels[word];
    let channels = vec4u(pixel >> 16u, pixel >> 8u, pixel, pixel >> 24u) & vec4u(255u);
    return vec4f(channels) / 255.0;
}
